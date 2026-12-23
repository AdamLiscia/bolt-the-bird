//! Cards push 3, lane L1. Scripts in src/scripts/w3_l1.rs. Helpers copied from
//! tests/w2_l8.rs.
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
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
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
            for _ in 0..k {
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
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

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Picks a card when a pick is offered (else the first legal action).
fn take(g: &Game) -> Action {
    let l = g.legal_actions();
    l.iter()
        .copied()
        .find(|a| matches!(a, Action::Pick(_)))
        .unwrap_or(l[0])
}

#[test]
fn every_lane_w3_l1_card_is_supported() {
    // Parked (each needs a bolt-core piece or a new token): see the lane report.
    for name in bolt_cards::scripts::W3_L1_SCRIPTED {
        supported(name);
    }
}

#[test]
fn archetype_of_imagination_gives_yours_flying_and_takes_theirs() {
    let mut g = game2();
    put(&mut g, 0, "Archetype of Imagination");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let bird = put(&mut g, 1, "Birds of Paradise");
    assert!(g.keywords(mine).has(Keywords::FLYING));
    assert!(!g.keywords(bird).has(Keywords::FLYING), "not even printed flying");
}

#[test]
fn spirit_of_the_hearth_gives_you_hexproof() {
    let mut g = game2();
    put(&mut g, 1, "Spirit of the Hearth");
    let c = put(&mut g, 0, "Tormod's Crypt");
    act(&mut g, Action::Activate(c, 0));
    let l = g.legal_actions();
    assert!(l.contains(&Action::Target(Target::Player(0))));
    assert!(!l.contains(&Action::Target(Target::Player(1))), "hexproof player");
}

#[test]
fn bloodcrusher_of_khorne_gives_other_creatures_trample() {
    let mut g = game2();
    let b = put(&mut g, 0, "Bloodcrusher of Khorne");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(g.keywords(bear).has(Keywords::TRAMPLE));
    assert!(!g.keywords(theirs).has(Keywords::TRAMPLE));
}

#[test]
fn wistful_selkie_draws_on_entering() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Wistful Selkie");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n, "-1 cast, +1 drawn");
}

#[test]
fn branchloft_pathway_taps_for_green_or_plays_as_boulderloft() {
    let mut g = game2();
    let d = &g.defs[cid("Branchloft Pathway")];
    assert!(d.modal_back);
    let p = put(&mut g, 0, "Branchloft Pathway");
    g.manual_mana[0] = true;
    act(&mut g, Action::TapForMana(p, 4));
    assert!(g.players[0].pool[0].colors[4]);
}

#[test]
fn decaying_time_loop_wheels_your_hand_and_retraces() {
    let mut g = game2();
    hand(&mut g, 0, "Grizzly Bears");
    hand(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Decaying Time Loop");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), n - 1, "two discarded, two drawn");
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    let land = hand(&mut g, 0, "Mountain");
    act(&mut g, Action::CastWith(c, land));
    settle(&mut g);
    assert_eq!(
        g.obj(land).zone,
        Zone::Graveyard,
        "the land discarded for retrace"
    );
    assert_eq!(g.obj(c).zone, Zone::Graveyard, "retraced: back to the graveyard");
}

#[test]
fn scute_mob_grows_with_five_lands() {
    let mut g = game_with(2, 0);
    let m = put(&mut g, 0, "Scute Mob");
    for _ in 0..4 {
        put(&mut g, 0, "Forest");
    }
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.power(m), 1, "four lands");
    put(&mut g, 0, "Forest");
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.power(m), 5);
}

#[test]
fn eccentric_farmer_mills_and_may_return_a_land() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Eccentric Farmer");
    let n = hand_len(&g, 0);
    cast_with(&mut g, c, take);
    assert_eq!(
        g.players[0].graveyard.len(),
        2,
        "three Plains milled, one returned"
    );
    assert_eq!(hand_len(&g, 0), n, "-1 cast, +1 land");
}

#[test]
fn ayula_grows_a_bear_or_has_one_fight() {
    let mut g = game2();
    put(&mut g, 0, "Ayula, Queen Among Bears");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, |g: &Game| {
        let l = g.legal_actions();
        for a in [Action::Mode(0), Action::Target(Target::Object(b))] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.power(b), 4, "two counters on the new Bear");
    let theirs = put(&mut g, 1, "Birds of Paradise");
    let b2 = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b2, |g: &Game| {
        let l = g.legal_actions();
        for a in [
            Action::Mode(1),
            Action::Target(Target::Object(b)),
            Action::Target(Target::Object(theirs)),
        ] {
            if l.contains(&a) {
                return a;
            }
        }
        l[0]
    });
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "fought by the 4/4 Bear");
    assert_eq!(g.obj(b).zone, Zone::Battlefield);
}
