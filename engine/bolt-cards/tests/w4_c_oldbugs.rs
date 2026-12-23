//! Push 4, lane oldbugs: possible mistakes in live cards that were noticed while reading. Each test was
//! written before its fix. Helpers copied from tests/w3_c_g.rs; coins are forced through the game's
//! seed (`force`).
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_g::W3cGAsk;
use bolt_core::game::MAX_SEATS;
use bolt_core::rng::Rng;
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

/// Makes the game's next random numbers `below(n) == want`, in order: a seed that gives them is
/// searched for, so every outcome is tested on purpose.
fn force(g: &mut Game, draws: &[(usize, usize)]) {
    let seed = (0..20_000_000u64)
        .find(|&s| {
            let mut r = Rng::new(s);
            draws.iter().all(|&(n, want)| r.below(n) == want)
        })
        .expect("a seed for these draws");
    g.w3cg_seed(seed);
}

const WIN: (usize, usize) = (2, 0);
const LOSE: (usize, usize) = (2, 1);

fn die(sides: usize, result: usize) -> (usize, usize) {
    (sides, result - 1)
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// Plays on to seat `q`'s upkeep on `turn`, before anything of it resolves.
fn to_upkeep(g: &mut Game, turn: u32, q: usize) {
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Upkeep)
    });
}

/// Seat `q`'s upkeep on `turn` with the draws forced, everything resolved with `f`.
fn upkeep(g: &mut Game, turn: u32, q: usize, draws: &[(usize, usize)], f: impl FnMut(&Game) -> Action) {
    to_upkeep(g, turn, q);
    force(g, draws);
    run(g, f);
}

/// From the main phase to the beginning of combat, its triggers resolved with the draws forced.
fn combat(g: &mut Game, draws: &[(usize, usize)], f: impl FnMut(&Game) -> Action) {
    force(g, draws);
    let mut guard = 0;
    while g.step != Step::BeginCombat {
        guard += 1;
        assert!(guard < 50, "{:?}", g.step);
        act(g, Action::PassPriority);
    }
    run(g, f);
}

/// Then to the declaration of attackers, if there is one: what it offers.
fn to_attacks(g: &mut Game) -> Vec<Action> {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) && g.step != Step::Main2 && g.step != Step::End {
        guard += 1;
        assert!(guard < 50, "{:?}", g.step);
        act(g, Action::PassPriority);
    }
    match g.pending {
        Pending::DeclareAttackers(_) => g.legal_actions(),
        _ => Vec::new(),
    }
}

/// `c` attacks `q` (in a two-player game, the opponent) and its attack triggers resolve.
fn attack(g: &mut Game, c: ObjId, q: usize, draws: &[(usize, usize)], f: impl FnMut(&Game) -> Action) {
    let l = to_attacks(g);
    let two = Action::Attack(c);
    let a = if l.contains(&two) {
        two
    } else {
        Action::AttackPlayer(c, q)
    };
    act(g, a);
    force(g, draws);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(g, Action::FinishAttacks);
    }
    run(g, f);
}

/// Casts `card` at `targets` with the draws forced, the rest answered with the first legal action.
fn cast_forced(g: &mut Game, card: ObjId, draws: &[(usize, usize)], targets: Vec<Target>) {
    force(g, draws);
    cast_with(g, card, pick(targets));
}

fn activate_forced(g: &mut Game, x: ObjId, n: usize, draws: &[(usize, usize)], targets: Vec<Target>) {
    force(g, draws);
    act(g, Action::Activate(x, n));
    run(g, pick(targets));
}

/// Whether the bots' encoder knows this action (~/bolt-w3-tools-d5d8/known_actions.txt), of the
/// ones this lane's questions may offer.
fn known(a: &Action) -> bool {
    matches!(
        a,
        Action::Yes
            | Action::No
            | Action::Pick(_)
            | Action::Mode(_)
            | Action::Amount(_)
            | Action::ChoosePlayer(_)
    )
}

/// The pending lane G question, after checking what it offers.
fn asked(g: &Game) -> W3cGAsk {
    assert!(matches!(g.pending, Pending::Decide(_)), "{:?}", g.pending);
    let l = g.legal_actions();
    assert!(!l.is_empty());
    assert!(l.iter().all(known), "{l:?}");
    match &g.decision {
        Some(Decision::LaneW3cG(k)) => k.clone(),
        d => panic!("{d:?}"),
    }
}

/// Passes priority until a decision is asked.
fn until_asked(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// The seats offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn hit(g: &mut Game, q: usize) {
    act(g, Action::Target(Target::Player(q)));
}

// ---- 1. "another target": one player can't be chosen twice (CR 115.3, 601.2c) ----

#[test]
fn comet_storm_hits_another_player_for_each_kick() {
    let mut g = multi(4);
    let storm = hand(&mut g, 0, "Comet Storm");
    act(&mut g, Action::CastX(storm, 2));
    act(&mut g, Action::Amount(1));
    assert_eq!(player_targets(&g), vec![0, 1, 2, 3]);
    hit(&mut g, 1);
    assert_eq!(player_targets(&g), vec![0, 2, 3], "another target");
    hit(&mut g, 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 40, 38]);
}

#[test]
fn comet_storm_is_kicked_no_more_than_there_are_other_targets() {
    // CR 601.2c: a target for each kick has to be there to be chosen.
    for n in [2, 4] {
        let mut g = multi(n);
        let storm = hand(&mut g, 0, "Comet Storm");
        act(&mut g, Action::CastX(storm, 1));
        let kicks: Vec<Action> = (0..n as u8).map(Action::Amount).collect();
        assert_eq!(g.legal_actions(), kicks, "{n} players and no creature");
        act(&mut g, Action::Amount(n as u8 - 1));
        for q in 0..n {
            hit(&mut g, q);
        }
        settle(&mut g);
        assert_eq!(life(&g), vec![39; n]);
    }
    // A creature is one more target.
    let mut g = multi(4);
    put(&mut g, 2, "Grizzly Bears");
    let storm = hand(&mut g, 0, "Comet Storm");
    act(&mut g, Action::CastX(storm, 1));
    assert_eq!(g.legal_actions().len(), 5, "none to four kicks");
}

#[test]
fn boulder_dash_hits_any_other_target() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Boulder Dash");
    act(&mut g, Action::Cast(c));
    hit(&mut g, 2);
    assert_eq!(player_targets(&g), vec![0, 1, 3]);
    hit(&mut g, 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 40, 38, 39]);
}

#[test]
fn prismari_charm_pings_two_different_players() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Prismari Charm");
    act(&mut g, Action::CastModal(c, 1));
    hit(&mut g, 2);
    assert_eq!(player_targets(&g), vec![0, 1, 3]);
    hit(&mut g, 1);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 39, 39, 40]);
}

#[test]
fn jayas_immolating_inferno_burns_three_different_players() {
    let mut g = multi(4);
    put(&mut g, 0, "Captain Sisay"); // a legendary sorcery
    let c = hand(&mut g, 0, "Jaya's Immolating Inferno");
    act(&mut g, Action::CastX(c, 3));
    hit(&mut g, 1);
    assert_eq!(player_targets(&g), vec![0, 2, 3]);
    hit(&mut g, 2);
    assert_eq!(player_targets(&g), vec![0, 3]);
    hit(&mut g, 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 37, 37, 37]);
}

#[test]
fn drakuseth_burns_two_other_targets() {
    let mut g = multi(4);
    let d = put(&mut g, 0, "Drakuseth, Maw of Flames");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(d, 1));
    act(&mut g, Action::FinishAttacks);
    assert!(matches!(g.pending, Pending::ChooseTarget(_)), "{:?}", g.pending);
    hit(&mut g, 1);
    assert_eq!(player_targets(&g), vec![0, 2, 3]);
    hit(&mut g, 2);
    assert_eq!(player_targets(&g), vec![0, 3]);
    hit(&mut g, 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 36, 37, 37]);
}

/// The values of X that `c` can be cast with now.
fn xs(g: &Game, c: ObjId) -> Vec<u8> {
    let legal = g.legal_actions().into_iter();
    legal
        .filter_map(|a| match a {
            Action::CastX(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

/// Passes or gives the first answer until a target is to be chosen.
fn until_target(g: &mut Game) {
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = match g.pending {
            Pending::Decide(_) => first(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

#[test]
fn firestorm_hits_each_player_once() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Firestorm");
    for _ in 0..6 {
        hand(&mut g, 0, "Grizzly Bears");
    }
    assert_eq!(xs(&g, c), vec![0, 1, 2, 3, 4], "four players and no creature");
    act(&mut g, Action::CastX(c, 2));
    until_target(&mut g);
    hit(&mut g, 1);
    assert_eq!(player_targets(&g), vec![0, 2, 3]);
    hit(&mut g, 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 38, 40, 38]);
}

#[test]
fn meteor_blast_hits_each_player_once() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Meteor Blast");
    assert_eq!(xs(&g, c), vec![0, 1, 2, 3, 4], "four players and no creature");
    act(&mut g, Action::CastX(c, 3));
    hit(&mut g, 1);
    assert_eq!(player_targets(&g), vec![0, 2, 3]);
    hit(&mut g, 2);
    assert_eq!(player_targets(&g), vec![0, 3]);
    hit(&mut g, 3);
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 36, 36, 36]);
}

#[test]
fn x_targets_are_exactly_x() {
    // CR 601.2c: X can't be more than there are legal targets, and none is chosen for X = 0.
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = hand(&mut g, 0, "Dregs of Sorrow");
    assert_eq!(xs(&g, c), vec![0, 1], "one nonblack creature");
    act(&mut g, Action::CastX(c, 0));
    assert!(object_targets(&g).is_empty());
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
}

/// Comet Storm (X = 1) with this many kicks, at these players and then `more`.
fn storm(g: &mut Game, kicks: u8, players: &[usize], more: Option<ObjId>) -> ObjId {
    for _ in 0..4 {
        put(g, 0, "Mountain");
    }
    let storm = hand(g, 0, "Comet Storm");
    act(g, Action::CastX(storm, 1));
    act(g, Action::Amount(kicks));
    for &q in players {
        hit(g, q);
    }
    if let Some(x) = more {
        act(g, Action::Target(Target::Object(x)));
    }
    storm
}

/// Seat 0 copies the spell `c`; the copy's first target is to be chosen.
fn copy_of(g: &mut Game, c: ObjId) {
    let r = hand(g, 0, "Reverberate");
    act(g, Action::Cast(r));
    act(g, Action::Target(Target::Object(c)));
    until_target(g);
}

#[test]
fn a_copy_of_comet_storm_hits_different_players_too() {
    let mut g = multi(4);
    let c = storm(&mut g, 1, &[1, 2], None);
    copy_of(&mut g, c);
    assert_eq!(player_targets(&g), vec![0, 1, 2, 3]);
    hit(&mut g, 3);
    assert_eq!(player_targets(&g), vec![0, 1, 2]);
    hit(&mut g, 0);
    settle(&mut g);
    assert_eq!(life(&g), vec![39; 4]);
}

#[test]
fn a_copy_of_comet_storm_can_run_out_of_targets() {
    let mut g = multi(4);
    let bear = put(&mut g, 2, "Grizzly Bears");
    let c = storm(&mut g, 4, &[0, 1, 2, 3], Some(bear));
    let murder = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(murder));
    act(&mut g, Action::Target(Target::Object(bear)));
    while zone(&g, bear) == Zone::Battlefield {
        act(&mut g, Action::PassPriority);
    }
    copy_of(&mut g, c);
    for q in 0..4 {
        hit(&mut g, q);
    }
    assert_eq!(g.legal_actions(), vec![Action::No], "no fifth target is left");
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(life(&g), vec![38; 4]);
}

// ---- 10. Risky Move's flip is a coin flip like any other (CR 705) ----

/// Answers Risky Move: `bear` is the creature, seat 2 the opponent if asked; the winning coin is
/// kept. Adds the seats asked which coin to keep to `kept`.
fn risky(bear: Option<ObjId>, kept: &mut Vec<usize>) -> impl FnMut(&Game) -> Action + '_ {
    move |g: &Game| {
        let l = g.legal_actions();
        if let (Pending::Decide(p), Some(Decision::LaneW3cG(W3cGAsk::KeepCoin))) = (&g.pending, &g.decision) {
            kept.push(*p);
            return Action::Yes;
        }
        let creature = bear.map(Action::Pick).filter(|a| l.contains(a));
        let seat = Some(Action::ChoosePlayer(2)).filter(|a| l.contains(a));
        creature.or(seat).unwrap_or(l[0])
    }
}

#[test]
fn risky_move_asks_krarks_thumb_which_coin_to_keep() {
    for n in [2, 4] {
        let mut g = multi(n);
        let rm = put(&mut g, 0, "Risky Move");
        put(&mut g, 1, "Krark's Thumb");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let mut kept = Vec::new();
        upkeep(&mut g, 4, 1, &[LOSE, WIN], risky(Some(bear), &mut kept));
        assert_eq!(kept, vec![1], "{n} seats: Risky Move's new controller flips");
        assert_eq!(g.obj(rm).controller, 1);
        assert_eq!(g.obj(bear).controller, 1, "the flip was won");
        // Both coins lost: nothing to choose between.
        let mut g = multi(n);
        put(&mut g, 0, "Risky Move");
        put(&mut g, 1, "Krark's Thumb");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let mut kept = Vec::new();
        upkeep(&mut g, 4, 1, &[LOSE, LOSE], risky(Some(bear), &mut kept));
        assert!(kept.is_empty());
        assert_eq!(g.obj(bear).controller, if n == 2 { 0 } else { 2 });
        assert!(g.items.is_empty() && matches!(g.pending, Pending::Priority(1)));
    }
}

#[test]
fn risky_moves_flip_is_seen_by_the_cards_that_watch_flips() {
    // With a creature to risk and without: the coin is flipped either way.
    for creature in [true, false] {
        for (coin, won) in [(WIN, 1), (LOSE, 0)] {
            let mut g = multi(4);
            put(&mut g, 0, "Risky Move");
            let bear = creature.then(|| put(&mut g, 1, "Grizzly Bears"));
            let mine = put(&mut g, 1, "Chance Encounter");
            let theirs = put(&mut g, 0, "Chance Encounter");
            put(&mut g, 3, "Zndrsplt, Eye of Wisdom");
            let n = hand_len(&g, 3);
            let mut kept = Vec::new();
            upkeep(&mut g, 4, 1, &[coin], risky(bear, &mut kept));
            assert_eq!(g.obj(mine).kind_counters, won, "whenever you win a coin flip");
            assert_eq!(g.obj(theirs).kind_counters, 0, "another player's flip");
            assert_eq!(hand_len(&g, 3), n + won as usize, "whenever a player wins one");
            if let Some(bear) = bear {
                assert_eq!(g.obj(bear).controller, if won == 1 { 1 } else { 2 });
            }
        }
    }
}

#[test]
fn risky_move_flips_as_before_without_such_cards() {
    for (coin, keeps) in [(WIN, true), (LOSE, false)] {
        let mut g = multi(4);
        put(&mut g, 0, "Risky Move");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let mut kept = Vec::new();
        upkeep(&mut g, 4, 1, &[coin], risky(Some(bear), &mut kept));
        assert_eq!(g.obj(bear).controller, if keeps { 1 } else { 2 });
        assert!(g.w3cg.last.is_empty(), "the old path");
    }
}

// ---- 12. "Remove two charge counters": only charge counters pay (CR 118.3, 122.1) ----

#[test]
fn spawning_pit_spends_charge_counters_only() {
    let mut g = game2();
    let pit = put(&mut g, 0, "Spawning Pit");
    g.objects[pit.0 as usize].kind_counters = 1;
    g.objects[pit.0 as usize].counters = 1;
    let spawn = Action::Activate(pit, 1);
    assert!(!g.legal_actions().contains(&spawn), "one charge counter");
    g.objects[pit.0 as usize].kind_counters = 2;
    g.objects[pit.0 as usize].counters = 3;
    assert!(g.legal_actions().contains(&spawn));
    act(&mut g, spawn);
    settle(&mut g);
    assert_eq!((g.obj(pit).kind_counters, g.obj(pit).counters), (0, 3));
    assert_eq!(tokens(&g, 0, "Spawn").len(), 1);
}

#[test]
fn rimefire_torque_spends_charge_counters_only() {
    let mut g = game2();
    let t = put(&mut g, 0, "Rimefire Torque");
    g.objects[t.0 as usize].kind_counters = 2;
    g.objects[t.0 as usize].counters = 1;
    let copy = Action::Activate(t, 0);
    assert!(!g.legal_actions().contains(&copy), "two charge counters");
    g.objects[t.0 as usize].kind_counters = 3;
    g.objects[t.0 as usize].counters = 4;
    assert!(g.legal_actions().contains(&copy));
    act(&mut g, copy);
    settle(&mut g);
    assert_eq!((g.obj(t).kind_counters, g.obj(t).counters), (0, 4));
}
