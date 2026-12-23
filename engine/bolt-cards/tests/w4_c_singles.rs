//! Push 4 core, lane SINGLES. Scripts in src/scripts/w4_c_singles.rs, engine in bolt-core/src/game/w4c_singles.rs.
//! Helpers copied from tests/w3_s18.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

// ---------------------------------------------------------------- finality counters (CR 122.1h)

fn finality(g: &Game, id: ObjId) -> bool {
    g.obj(id).finality
}

/// Bounces `id` with Unsummon and casts it again.
fn bounce_and_recast(g: &mut Game, id: ObjId) {
    let u = hand(g, 0, "Unsummon");
    cast_with(g, u, pick(t(id)));
    assert_eq!(g.obj(id).zone, Zone::Hand);
    cast_with(g, id, first);
    assert_eq!(g.obj(id).zone, Zone::Battlefield);
}

/// Seat 0's end step with Scavenger's Talent at level 3 and three Mind Stones, with `card` in the
/// graveyard; the stones are sacrificed and it returns.
fn talent_returns(card: &str) -> (Game, ObjId) {
    let mut g = game_n(4);
    let talent = put(&mut g, 0, "Scavenger's Talent");
    g.objects[talent.0 as usize].class_level = 3;
    for _ in 0..3 {
        put(&mut g, 0, "Mind Stone");
    }
    let c = graveyard(&mut g, 0, card);
    advance(&mut g, |g| matches!(g.decision, Some(Decision::LpPbAsk { .. })));
    run(&mut g, |g| {
        let mine = picks(g);
        mine.iter()
            .copied()
            .find(|&x| x == c || g.def_of(x).name == "Mind Stone")
            .map_or_else(|| first(g), Action::Pick)
    });
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert!(finality(&g, c));
    (g, c)
}

#[test]
fn a_noncreature_permanent_with_a_finality_counter_is_exiled() {
    // An artifact, destroyed; and beside it the same card without a counter.
    let mut g = game_n(4);
    for with in [true, false] {
        let ring = put(&mut g, 2, "Sol Ring");
        g.objects[ring.0 as usize].finality = with;
        disenchant(&mut g, ring);
        let zone = if with { Zone::Exile } else { Zone::Graveyard };
        assert_eq!(g.obj(ring).zone, zone);
        assert_eq!(g.players[2].graveyard.contains(&ring), !with);
    }
    // A creature as before, and it isn't "dies".
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[bears.0 as usize].finality = true;
    kill(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn a_god_returned_by_scavengers_talent_is_exiled_while_it_is_no_creature() {
    let (mut g, god) = talent_returns("Erebos, God of the Dead");
    assert!(!g.types_of(god).creature, "too little devotion to black");
    // The next time it's sacrificed itself, with two Mind Stones.
    for _ in 0..2 {
        put(&mut g, 0, "Mind Stone");
    }
    graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 7, 0);
    advance(&mut g, |g| {
        g.turn == 7 && matches!(g.decision, Some(Decision::LpPbAsk { .. }))
    });
    act(&mut g, Action::Pick(god));
    assert_eq!(g.obj(god).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn a_card_scavengers_talent_returned_has_no_finality_counter_when_cast_again() {
    let (mut g, bears) = talent_returns("Grizzly Bears");
    turn_of(&mut g, 7, 0);
    bounce_and_recast(&mut g, bears);
    assert!(!finality(&g, bears));
    kill(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

#[test]
fn a_card_meathook_massacre_returned_has_no_finality_counter_when_cast_again() {
    let mut g = game2();
    put(&mut g, 0, "Meathook Massacre II");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, yes_and(t(bears)));
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(finality(&g, bears));
    bounce_and_recast(&mut g, bears);
    assert!(!finality(&g, bears));
}

#[test]
fn a_countered_graveyard_cast_leaves_no_finality_counter_for_the_next_one() {
    let mut g = game2();
    let vet = graveyard(&mut g, 0, "Hundred-Battle Veteran");
    let no = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::CastFromGraveyard(vet));
    cast_with(&mut g, no, pick(t(vet)));
    assert_eq!(g.obj(vet).zone, Zone::Graveyard);
    assert!(!g.obj(vet).enters_with_finality);
    // And one that resolves still gets it.
    act(&mut g, Action::CastFromGraveyard(vet));
    settle(&mut g);
    assert_eq!(g.obj(vet).zone, Zone::Battlefield);
    assert!(finality(&g, vet) && !g.obj(vet).enters_with_finality);
}
