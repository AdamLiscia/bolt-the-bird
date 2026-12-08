//! Part 3 (lane PD) final sweep: scripts/pg_p3_final.rs. Two- and four-seat tests (seat 0 active).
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

fn cast(g: &mut Game, c: ObjId, targets: &[Target]) {
    act(g, Action::Cast(c));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn activate(g: &mut Game, id: ObjId, n: usize, targets: &[Target]) {
    act(g, Action::Activate(id, n));
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g, &mut first);
}

fn controller(g: &Game, id: ObjId) -> usize {
    g.obj(id).controller
}

fn treasures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.is_token(c) && g.def_of(c).name == "Treasure")
        .collect()
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

const BATCH1: [&str; 10] = [
    "Life's Legacy",
    "Nasty End",
    "Kitchen Finks",
    "Woodfall Primus",
    "Bloodflow Connoisseur",
    "Slate of Ancestry",
    "Fiend Hunter",
    "Leonin Relic-Warder",
    "Rocco, Cabaretti Caterer",
    "Samwise the Stouthearted",
];

#[test]
fn batch_one_is_supported() {
    for n in BATCH1 {
        supported(n);
    }
}

/// Casts `c` sacrificing player 0's only creature, answering every choice with the first legal one.
fn cast_first(g: &mut Game, c: ObjId) {
    let victim = g.creatures(0).next().expect("a creature to sacrifice");
    act(g, Action::CastWith(c, victim));
    settle(g, &mut first);
}

#[test]
fn lifes_legacy_draws_the_sacrificed_power_and_nasty_end_counts_legendary() {
    for seats in [2, 4] {
        let mut g = table(seats);
        put(&mut g, 0, "Serra Angel"); // 4 power
        let h = g.players[0].hand.len();
        let l = hand(&mut g, 0, "Life's Legacy");
        cast_first(&mut g, l);
        assert_eq!(g.players[0].hand.len(), h + 4, "{seats} seats");
        let mut g = table(seats);
        put(&mut g, 0, "Ragavan, Nimble Pilferer");
        let h = g.players[0].hand.len();
        let e = hand(&mut g, 0, "Nasty End");
        cast_first(&mut g, e);
        assert_eq!(g.players[0].hand.len(), h + 3, "legendary: three");
        let mut g = table(seats);
        put(&mut g, 0, "Grizzly Bears");
        let h = g.players[0].hand.len();
        let e = hand(&mut g, 0, "Nasty End");
        cast_first(&mut g, e);
        assert_eq!(g.players[0].hand.len(), h + 2);
    }
}

#[test]
fn kitchen_finks_gains_and_persists_once() {
    let mut g = table(2);
    let f = hand(&mut g, 0, "Kitchen Finks");
    let life = g.players[0].life;
    cast(&mut g, f, &[]);
    assert_eq!(g.players[0].life, life + 2);
    let mut g = table(2);
    let f = put(&mut g, 0, "Kitchen Finks");
    // Persist: a -1/-1 counter the first time, not the second.
    g.move_card(f, Zone::Graveyard);
    settle(&mut g, &mut first);
    let back: Vec<ObjId> = g
        .permanents(0)
        .filter(|&x| g.def_of(x).name == "Kitchen Finks")
        .collect();
    assert_eq!(back.len(), 1, "returned with persist");
    assert_eq!(g.obj(back[0]).counters, -1);
    g.move_card(back[0], Zone::Graveyard);
    settle(&mut g, &mut first);
    assert_eq!(
        g.permanents(0)
            .filter(|&x| g.def_of(x).name == "Kitchen Finks")
            .count(),
        0
    );
}

#[test]
fn woodfall_primus_destroys_a_noncreature_permanent() {
    let mut g = table(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let bears = put(&mut g, 2, "Grizzly Bears");
    let p = hand(&mut g, 0, "Woodfall Primus");
    act(&mut g, Action::Cast(p));
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        assert!(
            !legal.contains(&Action::Target(Target::Object(bears))),
            "noncreature only"
        );
        if legal.contains(&Action::Target(Target::Object(ring))) {
            Action::Target(Target::Object(ring))
        } else {
            legal[0]
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn bloodflow_connoisseur_and_slate_of_ancestry() {
    let mut g = table(2);
    let b = put(&mut g, 0, "Bloodflow Connoisseur");
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(b, 0, bears));
    settle(&mut g, &mut first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).counters, 1);
    let mut g = table(2);
    let s = put(&mut g, 0, "Slate of Ancestry");
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Serra Angel");
    hand(&mut g, 0, "Grizzly Bears");
    let n = g
        .def_of(s)
        .activated
        .iter()
        .position(|a| !a.ability.effects.is_empty())
        .unwrap();
    let go = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(x, k) | Action::ActivateWith(x, k, _) if x == s && k == n))
        .expect("Slate can activate");
    act(&mut g, go);
    settle(&mut g, &mut first);
    assert_eq!(g.players[0].hand.len(), 2, "hand discarded, a card per creature");
}

#[test]
fn fiend_hunter_and_relic_warder_return_what_they_exiled() {
    for seats in [2, 4] {
        let mut g = table(seats);
        let angel = put(&mut g, seats - 1, "Serra Angel");
        let ring = put(&mut g, 1, "Sol Ring");
        let fh = hand(&mut g, 0, "Fiend Hunter");
        act(&mut g, Action::Cast(fh));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Target(Target::Object(angel))) {
                Action::Target(Target::Object(angel))
            } else if legal.contains(&Action::Yes) {
                Action::Yes
            } else {
                legal[0]
            }
        });
        assert_eq!(g.obj(angel).zone, Zone::Exile, "{seats} seats");
        g.move_card(fh, Zone::Graveyard);
        settle(&mut g, &mut first);
        let back = g
            .battlefield
            .iter()
            .any(|&x| g.def_of(x).name == "Serra Angel" && g.obj(x).owner == seats - 1);
        assert!(back, "returned when Fiend Hunter left");
        let rw = hand(&mut g, 0, "Leonin Relic-Warder");
        act(&mut g, Action::Cast(rw));
        settle(&mut g, &mut |g: &Game| {
            let legal = g.legal_actions();
            if legal.contains(&Action::Target(Target::Object(ring))) {
                Action::Target(Target::Object(ring))
            } else if legal.contains(&Action::Yes) {
                Action::Yes
            } else {
                legal[0]
            }
        });
        assert_eq!(g.obj(ring).zone, Zone::Exile);
    }
}

/// Old wording: if Fiend Hunter leaves before its enters ability resolves, the creature is exiled
/// for good.
#[test]
fn fiend_hunter_gone_first_exiles_for_good() {
    let mut g = table(2);
    let angel = put(&mut g, 1, "Serra Angel");
    let fh = hand(&mut g, 0, "Fiend Hunter");
    act(&mut g, Action::Cast(fh));
    // Resolve the creature spell; stop when the trigger asks for its target.
    advance(&mut g, |g| g.pending == Pending::ChooseTarget(0));
    act(&mut g, Action::Target(Target::Object(angel)));
    g.move_card(fh, Zone::Graveyard);
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        if legal.contains(&Action::Yes) {
            Action::Yes
        } else {
            legal[0]
        }
    });
    assert_eq!(g.obj(angel).zone, Zone::Exile);
}

#[test]
fn rocco_searches_up_to_x_only_when_cast() {
    let mut g = table(2);
    let big = g.add_card(0, cid("Serra Angel"), Zone::Library); // mana value 5
    let small = g.add_card(0, cid("Grizzly Bears"), Zone::Library); // 2
    let r = hand(&mut g, 0, "Rocco, Cabaretti Caterer");
    act(&mut g, Action::CastX(r, 2));
    let mut offered_big = false;
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        offered_big |= legal.contains(&Action::Pick(big));
        if legal.contains(&Action::Pick(small)) {
            Action::Pick(small)
        } else if legal.contains(&Action::Yes) {
            Action::Yes
        } else {
            legal[0]
        }
    });
    assert!(!offered_big, "mana value X or less");
    assert_eq!(g.obj(small).zone, Zone::Battlefield);
}

#[test]
fn samwise_returns_a_permanent_card_that_died_this_turn() {
    let mut g = table(2);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let old = g.add_card(0, cid("Sol Ring"), Zone::Graveyard);
    g.move_card(bears, Zone::Graveyard);
    settle(&mut g, &mut first);
    let s = hand(&mut g, 0, "Samwise the Stouthearted");
    act(&mut g, Action::Cast(s));
    let mut offered_old = false;
    settle(&mut g, &mut |g: &Game| {
        let legal = g.legal_actions();
        offered_old |= legal.contains(&Action::Target(Target::Object(old)));
        if legal.contains(&Action::Target(Target::Object(bears))) {
            Action::Target(Target::Object(bears))
        } else {
            legal[0]
        }
    });
    assert!(
        !offered_old,
        "only cards put there from the battlefield this turn"
    );
    assert_eq!(g.obj(bears).zone, Zone::Hand);
}
