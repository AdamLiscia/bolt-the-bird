//! Part 3, family "Gain lands" (lane PB). Scripts in src/scripts/pg_p3_gainlands.rs.
#![allow(dead_code, unused_imports, clippy::needless_range_loop)]

mod common;

use bolt_cards::set;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ManaSource, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

#[test]
fn every_lane_lp_pb_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_PB_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

/// A Commander game on the CMD pool (99 Plains each, 40 life) with `seats` seats, at seat 0's
/// first main phase on turn 3. Every seat has 5 of each basic land.
fn game_lands(seats: usize, lands: bool) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = vec![&plains; seats];
    let (a, b) = ([cid("Bello, Bard of the Brambles")], [cid("Ms. Bumbleflower")]);
    let cms: Vec<&[usize]> = (0..seats)
        .map(|i| if i % 2 == 0 { &a[..] } else { &b[..] })
        .collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; bolt_core::game::MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cms, options, 7, 0);
    g.auto_pass = false;
    g.multi_combat = seats > 2;
    for p in 0..seats {
        if !lands {
            continue;
        }
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    to_main1(&mut g, 3, 0);
    g
}

fn game(seats: usize) -> Game {
    game_lands(seats, true)
}

/// No lands: only the permanents a test puts in make mana.
fn bare(seats: usize) -> Game {
    game_lands(seats, false)
}

fn game4() -> Game {
    game(4)
}

fn to_main1(g: &mut Game, turn: u32, active: usize) {
    g.start_turn(turn, active);
    while g.step != Step::Main1 || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
        step(g);
    }
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    g.players.iter().take(g.n_players()).map(|p| p.life).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    g.players
        .iter()
        .take(g.n_players())
        .map(|p| p.hand.len())
        .collect()
}

fn named(g: &Game, q: usize, name: &str) -> usize {
    g.permanents(q).filter(|&x| g.def_of(x).name == name).count()
}

fn player(q: usize) -> Target {
    Target::Player(q)
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => *g
            .legal_actions()
            .first()
            .unwrap_or_else(|| panic!("nothing legal at {:?} {:?} {:?}", g.pending, g.step, g.decision)),
    };
    act(g, a);
}

/// Resolves everything; each decision or target answered by `answer(seat, legal)` (None: the first
/// legal answer). Returns the seats asked, in order.
fn settle_with(g: &mut Game, mut answer: impl FnMut(&Game, usize) -> Option<Action>) -> Vec<usize> {
    let mut asked = Vec::new();
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(g.pending, Pending::Decide(_) | Pending::ChooseTarget(_))
    {
        match g.pending {
            Pending::Decide(p) | Pending::ChooseTarget(p) => {
                asked.push(p);
                let a = answer(g, p).unwrap_or_else(|| g.legal_actions()[0]);
                act(g, a);
            }
            _ => step(g),
        }
    }
    asked
}

fn settle(g: &mut Game) -> Vec<usize> {
    settle_with(g, |_, _| None)
}

/// Acts with `a` and `targets`, then resolves everything (first legal answers).
fn play(g: &mut Game, a: Action, targets: &[Target]) -> Vec<usize> {
    act(g, a);
    for &t in targets {
        act(g, Action::Target(t));
    }
    settle(g)
}

fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) || !g.items.is_empty() {
        step(g);
    }
}

/// Seat `q`'s permanent named `name`.
fn find(g: &Game, q: usize, name: &str) -> ObjId {
    g.permanents(q)
        .find(|&x| g.def_of(x).name == name)
        .unwrap_or_else(|| panic!("seat {q} has no {name}"))
}

/// The mana `id` offers the payer: one entry per mana.
fn mana_of(g: &Game, id: ObjId) -> Vec<ManaSource> {
    g.mana_sources(g.obj(id).controller)
        .into_iter()
        .filter(|&(x, _)| x == id)
        .map(|(_, m)| m)
        .collect()
}

fn of(colors: &[usize]) -> ManaSource {
    let mut m = ManaSource::default();
    for &c in colors {
        m.colors[c] = true;
    }
    m
}

const W: usize = 0;
const U: usize = 1;
const B: usize = 2;
const R: usize = 3;
const G: usize = 4;
const C: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};
const ANY: ManaSource = ManaSource {
    colors: [true; 5],
    colorless: false,
};

#[test]
fn every_gain_land_is_supported() {
    for &name in bolt_cards::scripts::PG_P3_GAINLANDS_SCRIPTED {
        assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
    }
}

#[test]
fn refuges_enter_tapped_gain_one_and_tap_for_two_colors() {
    let cases: &[(&str, [usize; 2])] = &[
        ("Akoum Refuge", [B, R]),
        ("Jwar Isle Refuge", [U, B]),
        ("Sejiri Refuge", [W, U]),
        ("Kazandu Refuge", [R, G]),
        ("Graypelt Refuge", [W, G]),
        ("Illegitimate Business", [B, G]),
        ("TCRI Building", [U, R]),
        ("Mutant Town", [U, G]),
        ("Hell's Kitchen", [B, R]),
        ("Foot Headquarters", [W, B]),
        ("Fisk Tower", [W, B]),
        ("Vulcan", [W, U]),
        ("Subterranean Cavern", [B, G]),
        ("Stark Industries", [U, R]),
        ("Risa", [W, G]),
        ("Pym Technologies", [U, G]),
        ("Earth, Sector 001", [U, G]),
        ("Avengers Hangar", [W, U]),
    ];
    for (name, colors) in cases {
        let mut g = bare(2);
        let l = hand(&mut g, 0, name);
        let life = g.players[0].life;
        play(&mut g, Action::PlayLand(l), &[]);
        assert!(g.obj(l).tapped, "{name}: enters tapped");
        assert_eq!(g.players[0].life, life + 1, "{name}");
        g.objects[l.0 as usize].tapped = false;
        assert_eq!(mana_of(&g, l), vec![of(colors)], "{name}");
    }
}

#[test]
fn crypt_of_the_eternals_untapped_with_a_filter() {
    let mut g = bare(2);
    let c = hand(&mut g, 0, "Crypt of the Eternals");
    let life = g.players[0].life;
    play(&mut g, Action::PlayLand(c), &[]);
    assert!(!g.obj(c).tapped);
    assert_eq!(g.players[0].life, life + 1);
    assert_eq!(mana_of(&g, c), vec![C]);
    put(&mut g, 0, "Wastes");
    let before = g.players[0].pool.len();
    act(&mut g, Action::Activate(c, 1)); // {1}, {T}: Add {B}
    settle(&mut g);
    assert_eq!(&g.players[0].pool[before..], &[of(&[B])]);
}

#[test]
fn glimmerpost_counts_every_locus() {
    let mut g = bare(2);
    let a = hand(&mut g, 0, "Glimmerpost");
    let life = g.players[0].life;
    play(&mut g, Action::PlayLand(a), &[]);
    assert_eq!(g.players[0].life, life + 1, "itself");
    assert_eq!(mana_of(&g, a), vec![C]);
    put(&mut g, 1, "Glimmerpost");
    to_main1(&mut g, 5, 0);
    let b = hand(&mut g, 0, "Glimmerpost");
    let life = g.players[0].life;
    play(&mut g, Action::PlayLand(b), &[]);
    assert_eq!(g.players[0].life, life + 3, "anyone's Locus");
}
