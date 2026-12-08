//! Converge counts the colors of mana actually spent (`Game::colors_spent`, `mana::spent_colors`):
//! two-seat tests (seat 0 active, commander Bello: red and green).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, PlayerPurpose, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each) with `seats` players, at seat 0's first main
/// phase on turn 3; every seat has five of each basic.
fn table(seats: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let names = [
        "Bello, Bard of the Brambles",
        "Ms. Bumbleflower",
        "Glarb, Calamity's Augur",
        "Kaalia of the Vast",
    ];
    let cmds: Vec<usize> = names[..seats].iter().map(|n| cid(n)).collect();
    let mut g = if seats == 2 {
        Game::new_commander(
            set("CMD").unwrap().defs.clone(),
            [&plains, &plains],
            [cmds[0], cmds[1]],
            7,
            0,
        )
    } else {
        let decks: Vec<&[usize]> = vec![&plains; seats];
        let cm: Vec<&[usize]> = cmds.iter().map(std::slice::from_ref).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; bolt_core::game::MAX_SEATS],
        };
        Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cm, options, 7, 0)
    };
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn first(g: &Game) -> Action {
    *g.legal_actions()
        .first()
        .unwrap_or_else(|| panic!("{:?}", g.pending))
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    for _ in 0..5000 {
        if done(g) {
            return;
        }
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("never done: {:?} {:?}", g.pending, g.decision);
}

/// Passes priority until the stack is empty, answering questions with `f`.
fn settle(g: &mut Game, f: &mut dyn FnMut(&Game) -> Action) {
    for _ in 0..500 {
        let asking = matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_));
        if g.items.is_empty() && g.triggered.is_empty() && !asking {
            return;
        }
        let a = if asking { f(g) } else { Action::PassPriority };
        act(g, a);
    }
    panic!("didn't settle: {:?} {:?}", g.pending, g.decision);
}

/// Seat 0 with only `keep` (lands or mana rocks, by name) untapped; `extra` put onto the battlefield
/// untapped first.
fn only(g: &mut Game, extra: &[&str], keep: &[&str]) {
    for &n in extra {
        put(g, 0, n);
    }
    let mut keep: Vec<&str> = keep.to_vec();
    let ours: Vec<ObjId> = g.permanents(0).collect();
    for x in ours {
        let name = g.def_of(x).name.clone();
        if let Some(i) = keep.iter().position(|&k| k == name.as_str()) {
            keep.remove(i);
        } else if g.def_of(x).mana.is_some() || g.types_of(x).land || g.types_of(x).artifact {
            g.objects[x.0 as usize].tapped = true;
        }
    }
    assert!(keep.is_empty(), "missing: {keep:?}");
}

/// Casts `name` from seat 0's hand (as `a`, given the card) and returns it, still on the stack.
fn cast_as(g: &mut Game, name: &str, a: impl Fn(ObjId) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    act(g, a(c));
    c
}

const W: u8 = 1;
const U: u8 = 2;
const B: u8 = 4;
const R: u8 = 8;
const G: u8 = 16;

#[test]
fn arcane_signet_paying_the_only_colored_mana_is_one_color() {
    let mut g = table(2);
    only(&mut g, &["Arcane Signet", "Wastes"], &["Arcane Signet", "Wastes"]);
    let bears = cast_as(&mut g, "Grizzly Bears", Action::Cast);
    assert_eq!(
        g.colors_spent(bears),
        G,
        "Signet could make red too: it made green"
    );
}

#[test]
fn command_tower_paying_the_only_colored_mana_is_one_color() {
    let mut g = table(2);
    only(&mut g, &["Command Tower", "Wastes"], &["Command Tower", "Wastes"]);
    let bears = cast_as(&mut g, "Grizzly Bears", Action::Cast);
    assert_eq!(g.colors_spent(bears), G);
}

#[test]
fn white_blue_and_black_from_basics_are_three_colors() {
    let mut g = table(2);
    only(&mut g, &[], &["Plains", "Island", "Swamp"]);
    let c = cast_as(&mut g, "Raffine, Scheming Seer", Action::Cast);
    assert_eq!(g.colors_spent(c), W | U | B);
}

#[test]
fn a_hybrid_pip_is_the_color_that_paid_it() {
    for (land, color) in [("Swamp", B), ("Forest", G)] {
        let mut g = table(2);
        only(&mut g, &[], &[land]);
        let c = cast_as(&mut g, "Ravenous Squirrel", Action::Cast);
        assert_eq!(g.colors_spent(c), color, "{land}");
    }
}

#[test]
fn an_x_cost_counts_the_mana_paying_x() {
    // Biomass Mutation {X}{G/U}{G/U}, X = 2: Forest and Island pay the hybrid pips, Plains and
    // Swamp pay X.
    let mut g = table(2);
    only(&mut g, &[], &["Forest", "Island", "Plains", "Swamp"]);
    let c = cast_as(&mut g, "Biomass Mutation", |c| Action::CastX(c, 2));
    assert_eq!(g.colors_spent(c), W | U | B | G);
    // A Wastes paying X makes no color.
    let mut g = table(2);
    only(&mut g, &["Wastes"], &["Forest", "Island", "Wastes"]);
    let c = cast_as(&mut g, "Biomass Mutation", |c| Action::CastX(c, 1));
    assert_eq!(g.colors_spent(c), U | G);
}

#[test]
fn command_tower_paying_generic_makes_a_new_color() {
    // {1}{G}: the Forest pays {G}; Command Tower makes red for the {1} (the player's choice).
    let mut g = table(2);
    only(&mut g, &["Command Tower"], &["Command Tower", "Forest"]);
    let bears = cast_as(&mut g, "Grizzly Bears", Action::Cast);
    assert_eq!(g.colors_spent(bears), R | G);
}

#[test]
fn bring_to_light_searches_by_the_colors_actually_spent() {
    // {3}{G}{U} from Command Tower (green: Bello's identity is red and green), an Island and three
    // Wastes: two colors, so Grizzly Bears (2) but not Kitchen Finks (3). Counting what Command
    // Tower could have made would allow red too.
    let mut g = table(2);
    let finks = g.add_card(0, cid("Kitchen Finks"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    only(
        &mut g,
        &["Command Tower", "Wastes", "Wastes", "Wastes"],
        &["Command Tower", "Island", "Wastes", "Wastes", "Wastes"],
    );
    let btl = cast_as(&mut g, "Bring to Light", Action::Cast);
    assert_eq!(g.colors_spent(btl), U | G);
    let mut offered = (false, false);
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        if matches!(g.decision, Some(Decision::Search { .. })) {
            offered = (
                legal.contains(&Action::Pick(finks)),
                legal.contains(&Action::Pick(bears)),
            );
            return Action::Pick(bears);
        }
        legal[0]
    });
    assert_eq!(offered, (false, true), "converge 2");
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.pending, Pending::FreeCast(0));
}
