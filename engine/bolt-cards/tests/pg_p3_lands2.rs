//! Part 3, Mac lane PA: small mana families (Talismans, temples, snarls, karoos). Engine pieces:
//! nothing (pure scripts).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn game4() -> Game {
    game_n(4)
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Resolves everything, picking `c` whenever it's offered (else the first answer).
#[test]
fn every_part3_lands2_card_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_LANDS2_SCRIPTED {
        supported(name);
    }
}

/// The colors (WUBRG) and colorless mana `c`'s mana ability can make.
fn mana_colors(g: &Game, c: ObjId) -> ([bool; 5], bool) {
    let m = g.def_of(c).mana.expect("a mana source");
    (m.colors, m.colorless)
}

#[test]
fn talisman_of_creativity_taps_for_c_or_painful_u_r() {
    let mut g = game2();
    let t = put(&mut g, 0, "Talisman of Creativity");
    assert_eq!(mana_colors(&g, t), ([false, true, false, true, false], true));
    assert!(g.def_of(t).pain_colored);
}

#[test]
fn temples_enter_tapped_and_scry_1() {
    for (name, colors) in [
        ("Temple of Deceit", [false, true, true, false, false]),
        ("Temple of Malice", [false, false, true, true, false]),
        ("New Benalia", [true, false, false, false, false]),
    ] {
        let mut g = game2();
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        let mut scried = false;
        run(&mut g, |g| {
            scried |= matches!(g.decision, Some(Decision::Scry { .. }));
            first(g)
        });
        assert!(scried && g.obj(l).tapped, "{name}");
        assert_eq!(mana_colors(&g, l).0, colors, "{name}");
    }
}

#[test]
fn snarls_enter_untapped_only_with_a_reveal() {
    for (name, reveal, colors) in [
        ("Frostboil Snarl", "Island", [false, true, false, true, false]),
        (
            "Secluded Glen",
            "Mocking Sprite",
            [false, true, true, false, false],
        ),
        (
            "Ancient Amphitheater",
            "Elfsworn Giant",
            [true, false, false, true, false],
        ),
        (
            "Gilt-Leaf Palace",
            "Llanowar Elves",
            [false, false, true, false, true],
        ),
        (
            "Auntie's Hovel",
            "Goblin Bushwhacker",
            [false, false, true, true, false],
        ),
        (
            "Wanderwine Hub",
            "Brineborn Cutthroat",
            [true, true, false, false, false],
        ),
        (
            "Flamekin Village",
            "Smokebraider",
            [false, false, false, true, false],
        ),
    ] {
        for with in [false, true] {
            let mut g = game2();
            if with {
                hand(&mut g, 0, reveal);
            }
            let l = hand(&mut g, 0, name);
            act(&mut g, Action::PlayLand(l));
            run(&mut g, yes_or_first);
            assert_eq!(g.obj(l).tapped, !with, "{name}, revealing {reveal}: {with}");
            assert_eq!(mana_colors(&g, l).0, colors, "{name}");
        }
    }
}

#[test]
fn flamekin_village_grants_haste() {
    let mut g = game2();
    let v = put(&mut g, 0, "Flamekin Village");
    let c = g.add_card(0, cid("Serra Angel"), Zone::Battlefield); // summoning sick
    act(&mut g, Action::Activate(v, 0));
    act(&mut g, Action::Target(obj(c)));
    settle(&mut g);
    assert!(g.keywords(c).has(Keywords::HASTE));
}

#[test]
fn karoos_return_a_land_and_tap_for_two() {
    for name in ["Azorius Chancery", "Selesnya Sanctuary", "Guildless Commons"] {
        let mut g = game2();
        let (lands, h) = (
            g.permanents(0).filter(|&x| g.types_of(x).land).count(),
            g.players[0].hand.len(),
        );
        let l = hand(&mut g, 0, name);
        act(&mut g, Action::PlayLand(l));
        run(&mut g, |g| {
            let la = g.legal_actions();
            la.iter()
                .copied()
                .find(|a| matches!(a, Action::Pick(x) if *x != l))
                .unwrap_or(la[0])
        });
        assert!(g.obj(l).tapped, "{name}");
        assert_eq!(
            g.permanents(0).filter(|&x| g.types_of(x).land).count(),
            lands,
            "{name}: one back"
        );
        assert_eq!(g.players[0].hand.len(), h + 1, "{name}");
    }
    let mut g = game2();
    let c = put(&mut g, 0, "Guildless Commons");
    assert_eq!(g.def_of(c).mana_amount, 2);
    let a = put(&mut g, 0, "Azorius Chancery");
    assert!(g.def_of(a).paid_mana.is_some());
}
