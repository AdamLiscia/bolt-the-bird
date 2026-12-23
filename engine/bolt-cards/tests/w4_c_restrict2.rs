//! Cards push 4, engine lane restrict2. Scripts in src/scripts/w4_c_restrict2.rs. Helpers as in
//! w4_c_restrict.rs.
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

// ---------------------------------------------------------------- this lane's helpers

/// `n` seats with these permanents for each seat, at seat 0's first main phase.
fn table(n: usize, board: &[(usize, &str)]) -> (Game, Vec<ObjId>) {
    let mut g = multi(n);
    let ids = board.iter().map(|&(p, name)| put(&mut g, p, name)).collect();
    (g, ids)
}

/// Plays on until `done`, declaring as little as the rules allow.
fn on_until(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?} on turn {}", g.pending, g.turn);
        let l = g.legal_actions();
        let a = [
            Action::FinishAttacks,
            Action::FinishBlocks,
            Action::PassPriority,
            Action::No,
        ]
        .into_iter()
        .find(|a| l.contains(a))
        .unwrap_or(l[0]);
        act(g, a);
    }
}

/// Seat `p` declares attackers on turn `turn`.
fn attacks_on(g: &mut Game, turn: u32, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.turn <= turn, "seat {p} never declared attackers on turn {turn}");
        g.turn == turn && g.pending == Pending::DeclareAttackers(p)
    });
    g.legal_actions()
}

/// Seat `p` declares blockers now.
fn blocks_of(g: &mut Game, p: usize) -> Vec<Action> {
    on_until(g, |g| {
        assert!(g.combat.is_some(), "no blocks to declare");
        g.pending == Pending::DeclareBlockers(p)
    });
    g.legal_actions()
}

fn at(c: ObjId, q: usize) -> Action {
    Action::AttackPlayer(c, q)
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

fn declare(g: &mut Game, attacks: &[Action]) {
    for &a in attacks {
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn can(l: &[Action], c: ObjId) -> bool {
    l.iter().any(|a| match *a {
        Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => x == c,
        _ => false,
    })
}

/// The opponents of the attacker that `c` can attack.
fn whom(l: &[Action], c: ObjId) -> Vec<usize> {
    l.iter()
        .filter_map(|a| match *a {
            Action::AttackPlayer(x, q) if x == c => Some(q),
            _ => None,
        })
        .collect()
}

/// Casts `name` for seat 0 from hand, answering with `f`.
fn cast_new(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn activate(g: &mut Game, c: ObjId, n: usize, want: Vec<Target>) {
    act(g, Action::Activate(c, n));
    run(g, pick(want));
}

// Test creatures: vanilla bodies from the pool.
const BEAR: &str = "Grizzly Bears"; // 2/2
const BIG: &str = "Colossal Dreadmaw"; // 6/6 trample

const FLIER: &str = "Serra Angel"; // 4/4 flying, white
const HAWK: &str = "Suntail Hawk"; // 1/1 flying, white
const WALL: &str = "Wall of Omens"; // 0/4 defender

/// Answers the first target offered of `want`, else yes, else the first legal action.
fn aim(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .chain([Action::Yes])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn walker(g: &mut Game, p: usize) -> ObjId {
    let c = put(g, p, "Jace Beleren");
    g.objects[c.0 as usize].loyalty = 4;
    c
}

/// Plays to the second main phase; nobody may ever declare `b` blocking `a`.
fn never_blocks(g: &mut Game, b: ObjId, a: ObjId) {
    on_until(g, |g| {
        if matches!(g.pending, Pending::DeclareBlockers(_)) {
            assert!(!g.legal_actions().contains(&block(b, a)));
        }
        g.step == Step::Main2
    });
}

/// Passes until nothing is on the stack.
fn quiet(g: &mut Game) {
    on_until(g, |g| g.items.is_empty() && g.triggered.is_empty());
}

// ---------------------------------------------------------------- attacking

#[test]
fn silver_surfer_galactuss_herald() {
    let surfer = "Silver Surfer, Galactus's Herald";
    let mut g = multi(4);
    let galactus = g.add_card(0, cid("Galactus, Devourer of Worlds"), Zone::Library);
    cast_new(&mut g, surfer, |g| {
        let l = g.legal_actions();
        [Action::Yes, Action::Pick(galactus)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(galactus).zone, Zone::Hand);
    // It hits seat 1: seat 2's creature attacks seat 1, on seat 2's own turn too.
    let (mut g, v) = table(4, &[(0, surfer), (2, BIG)]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 1)]);
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, aim(vec![obj(v[1])]));
    let l = attacks_on(&mut g, 5, 2);
    assert_eq!(whom(&l, v[1]), [1]);
    assert!(!l.contains(&Action::FinishAttacks));
    // Seat 0's own creature: through the end of seat 0's next turn, and no longer.
    let (mut g, v) = table(4, &[(0, surfer), (0, BEAR)]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 1)]);
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    run(&mut g, aim(vec![obj(v[1])]));
    let l = attacks_on(&mut g, 7, 0);
    assert_eq!(whom(&l, v[1]), [1]);
    assert!(!l.contains(&Action::FinishAttacks));
    declare(&mut g, &[at(v[1], 1)]);
    let l = attacks_on(&mut g, 11, 0);
    assert_eq!(whom(&l, v[1]).len(), 3);
    assert!(l.contains(&Action::FinishAttacks));
}

#[test]
fn legion_warboss() {
    let (mut g, v) = table(4, &[(0, "Legion Warboss")]);
    let l = attacks_on(&mut g, 3, 0);
    let goblin = tokens(&g, 0, "Goblin");
    assert_eq!(goblin.len(), 1);
    assert_eq!(whom(&l, goblin[0]).len(), 3); // it has haste
    assert!(!l.contains(&Action::FinishAttacks));
    // Mentor: the token has less power than the Warboss.
    declare(&mut g, &[at(goblin[0], 2), at(v[0], 2)]);
    quiet(&mut g);
    assert_eq!(g.obj(goblin[0]).counters, 1);
    // The next turn only the new token has to attack.
    let l = attacks_on(&mut g, 7, 0);
    let new = tokens(&g, 0, "Goblin")
        .into_iter()
        .find(|x| *x != goblin[0])
        .unwrap();
    assert!(!l.contains(&Action::FinishAttacks));
    act(&mut g, at(new, 1));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
}

#[test]
fn seeker_of_slaanesh() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "Seeker of Slaanesh"), (1, BEAR), (1, BEAR)]);
        assert!(attacks_on(&mut g, 3, 0).contains(&Action::FinishAttacks)); // not its controller
        let l = attacks_on(&mut g, 4, 1);
        assert!(!l.contains(&Action::FinishAttacks) && can(&l, v[1]) && can(&l, v[2]));
        let first = if n == 2 { Action::Attack(v[2]) } else { at(v[2], 3) };
        act(&mut g, first);
        assert!(g.legal_actions().contains(&Action::FinishAttacks)); // one is enough
    }
}

#[test]
fn ravener() {
    let (mut g, v) = table(4, &[(0, BEAR), (0, BEAR)]);
    let before = g.players[0].hand.len();
    let c = hand(&mut g, 0, "Ravener");
    act(&mut g, Action::CastX(c, 5));
    run(&mut g, aim(vec![obj(v[0]), Target::Player(2)]));
    assert_eq!((g.power(c), g.toughness(c)), (5, 5));
    assert_eq!(g.players[0].hand.len(), before + 1); // ravenous, X is 5
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(whom(&l, v[0]), [2]);
    assert_eq!(whom(&l, v[1]).len(), 3);
    assert!(!l.contains(&Action::FinishAttacks));
    declare(&mut g, &[at(v[0], 2)]);
    assert!(attacks_on(&mut g, 7, 0).contains(&Action::FinishAttacks)); // this turn only
}

#[test]
fn dulcet_sirens() {
    let (mut g, v) = table(4, &[(0, "Dulcet Sirens"), (0, BEAR)]);
    assert!(g.def_of(v[0]).morph.is_some());
    activate(&mut g, v[0], 0, vec![obj(v[1]), Target::Player(3)]);
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(whom(&l, v[1]), [3]);
    assert!(!l.contains(&Action::FinishAttacks));
    declare(&mut g, &[at(v[1], 3)]);
    assert!(attacks_on(&mut g, 7, 0).contains(&Action::FinishAttacks));
}

#[test]
fn slipstream_eel() {
    // Only seat 2 has an Island.
    let mut g = game_with(4, 0);
    g.multi_combat = true;
    let eel = put(&mut g, 0, "Slipstream Eel");
    let bear = put(&mut g, 0, BEAR);
    put(&mut g, 2, "Island");
    let (theirs, other) = (walker(&mut g, 2), walker(&mut g, 1));
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(whom(&l, eel), [2]);
    assert_eq!(whom(&l, bear).len(), 3);
    assert!(l.contains(&Action::AttackPlaneswalker(eel, theirs)));
    assert!(!l.contains(&Action::AttackPlaneswalker(eel, other)));
    // Cycling {1}{U}.
    let mut g = game2();
    let c = hand(&mut g, 0, "Slipstream Eel");
    let before = g.players[0].hand.len();
    activate(&mut g, c, 0, vec![]);
    assert_eq!(
        (g.obj(c).zone, g.players[0].hand.len()),
        (Zone::Graveyard, before)
    );
}

#[test]
fn basandra_battle_seraph() {
    let (mut g, v) = table(4, &[(0, "Basandra, Battle Seraph"), (0, BEAR)]);
    let (mine, theirs) = (hand(&mut g, 0, "Opt"), hand(&mut g, 2, "Opt"));
    let casts = |g: &Game, c: ObjId| g.legal_actions().contains(&Action::Cast(c));
    assert!(casts(&g, mine));
    activate(&mut g, v[0], 0, vec![obj(v[1])]);
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[0]) && !l.contains(&Action::FinishAttacks));
    act(&mut g, at(v[1], 2));
    assert!(g.legal_actions().contains(&Action::FinishAttacks)); // Basandra herself is free
    act(&mut g, Action::FinishAttacks);
    on_until(&mut g, |g| {
        if g.step != Step::Main2 {
            assert!(!casts(g, mine) && !casts(g, theirs), "{:?}", g.step);
        }
        g.step == Step::Main2 && g.pending == Pending::Priority(2)
    });
    assert!(casts(&g, theirs));
}

#[test]
fn wakestone_gargoyle() {
    let (mut g, v) = table(4, &[(0, "Wakestone Gargoyle"), (0, WALL), (0, BEAR), (2, WALL)]);
    let jace = walker(&mut g, 1);
    let l = attacks_on(&mut g, 3, 0);
    assert!(!can(&l, v[0]) && !can(&l, v[1]) && can(&l, v[2]));
    turn_of(&mut g, 7, 0);
    activate(&mut g, v[0], 0, vec![]);
    let l = attacks_on(&mut g, 7, 0);
    assert_eq!((whom(&l, v[0]).len(), whom(&l, v[1]).len()), (3, 3));
    assert!(l.contains(&Action::AttackPlaneswalker(v[1], jace)));
    let l = attacks_on(&mut g, 11, 0);
    assert!(!can(&l, v[0]) && !can(&l, v[1])); // that turn only
}

#[test]
fn walking_bulwark() {
    let (mut g, v) = table(4, &[(0, "Walking Bulwark"), (0, BEAR)]);
    let wall = cast_new(&mut g, WALL, first); // summoning sick
    act(&mut g, Action::Activate(v[0], 0));
    let l = object_targets(&g);
    assert!(l.contains(&wall) && l.contains(&v[0]) && !l.contains(&v[1]));
    run(&mut g, aim(vec![obj(wall)]));
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, wall) && !can(&l, v[0]));
    declare(&mut g, &[at(wall, 2)]);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 40, 36, 40]); // toughness 4, power 0
    assert!(!can(&attacks_on(&mut g, 7, 0), wall));
}

// ---------------------------------------------------------------- blocking

#[test]
fn peema_aether_seer() {
    let (mut g, v) = table(4, &[(0, BIG), (2, BEAR), (2, BEAR)]);
    let peema = cast_new(&mut g, "Peema Aether-Seer", first);
    assert_eq!(g.players[0].energy, 6);
    activate(&mut g, peema, 0, vec![obj(v[1])]);
    assert_eq!(g.players[0].energy, 3);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(l.contains(&block(v[1], v[0])) && !l.contains(&Action::FinishBlocks));
    act(&mut g, block(v[1], v[0]));
    assert!(g.legal_actions().contains(&Action::FinishBlocks)); // the other one doesn't have to
}

#[test]
fn sidar_kondo_of_jamuraa() {
    let board = [(0, "Sidar Kondo of Jamuraa"), (0, BIG), (2, BEAR), (2, FLIER)];
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2), at(v[1], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[2], v[0])) && l.contains(&block(v[2], v[1]))); // power 2, and 6
    assert!(l.contains(&block(v[3], v[0])));
    act(&mut g, block(v[3], v[0]));
    act(&mut g, Action::FinishBlocks);
    quiet(&mut g);
    // Flanking, for the creature that blocked him.
    assert_eq!((g.power(v[3]), g.toughness(v[3])), (3, 3));
    assert_eq!((g.power(v[2]), g.toughness(v[2])), (2, 2));
}

#[test]
fn a_creature_with_flanking_isnt_flanked() {
    // Two Kondos of different players: the blocker has flanking too.
    let kondo = "Sidar Kondo of Jamuraa";
    let (mut g, v) = table(2, &[(0, kondo), (1, kondo)]);
    g.until_eot.push(bolt_core::game::Modifier {
        obj: v[1],
        zcc: g.obj(v[1]).zcc,
        power: 0,
        toughness: 0,
        keywords: Keywords::REACH,
        dies: None,
    });
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0])]);
    blocks_of(&mut g, 1);
    act(&mut g, block(v[1], v[0]));
    act(&mut g, Action::FinishBlocks);
    quiet(&mut g);
    assert_eq!((g.power(v[1]), g.toughness(v[1])), (2, 5));
}

#[test]
fn azure_fleet_admiral() {
    let mut g = multi(4);
    cast_new(&mut g, "Azure Fleet Admiral", first);
    assert_eq!(g.monarch.map(|m| m.0), Some(0));
    // Seat 2 is the monarch: its creatures can't block, until it isn't.
    let (mut g, v) = table(4, &[(0, "Azure Fleet Admiral"), (2, BEAR)]);
    g.monarch = Some((2, v[0]));
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    never_blocks(&mut g, v[1], v[0]);
    assert_eq!(g.monarch.map(|m| m.0), Some(0)); // combat damage to the monarch
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[0], 2)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[1], v[0])));
}

#[test]
fn departed_deckhand() {
    let board = [
        (0, "Departed Deckhand"),
        (0, BIG),
        (0, BEAR),
        (2, BEAR),
        (2, "Mausoleum Wanderer"),
    ];
    let (mut g, v) = table(4, &board);
    act(&mut g, Action::Activate(v[0], 0));
    let l = object_targets(&g);
    assert!(!l.contains(&v[0]) && l.contains(&v[1]) && !l.contains(&v[3])); // another, yours
    run(&mut g, aim(vec![obj(v[1])]));
    assert_eq!(g.obj(v[0]).zone, Zone::Battlefield);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2), at(v[1], 2), at(v[2], 2)]);
    let l = blocks_of(&mut g, 2);
    for a in [v[0], v[1]] {
        assert!(!l.contains(&block(v[3], a)) && l.contains(&block(v[4], a)));
    }
    assert!(l.contains(&block(v[3], v[2])));
    // The target of a spell: it's sacrificed.
    let (mut g, v) = table(2, &[(0, "Departed Deckhand")]);
    cast_new(&mut g, "Giant Growth", pick(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
}

#[test]
fn departed_deckhand_is_sacrificed_by_its_controller() {
    let ship = "Departed Deckhand";
    for n in [2, 4] {
        let q = n / 2;
        // A real sacrifice: "whenever a player sacrifices a permanent" sees it.
        let (mut g, v) = table(n, &[(0, ship), (q, "Mayhem Devil")]);
        let growth = hand(&mut g, 0, "Giant Growth");
        cast_with(&mut g, growth, aim(vec![obj(v[0]), Target::Player(0)]));
        assert_eq!((g.obj(v[0]).zone, life(&g)[0]), (Zone::Graveyard, 39));
        // Another player takes it with the trigger on the stack: seat 0 can't sacrifice it (CR
        // 701.21a).
        let (mut g, v) = table(n, &[(0, ship), (q, "Mayhem Devil")]);
        let growth = hand(&mut g, 0, "Giant Growth");
        act(&mut g, Action::Cast(growth));
        act(&mut g, Action::Target(obj(v[0])));
        assert_eq!(g.items.len(), 2);
        g.objects[v[0].0 as usize].controller = q;
        settle(&mut g);
        assert_eq!((g.obj(v[0]).zone, g.obj(v[0]).controller), (Zone::Battlefield, q));
        assert_eq!(life(&g), vec![40; n]);
        // The target of an ability: it stays.
        let (mut g, v) = table(n, &[(0, ship), (0, ship)]);
        activate(&mut g, v[0], 0, vec![obj(v[1])]);
        assert!(v.iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
    }
}

#[test]
fn silhana_ledgewalker() {
    let (mut g, v) = table(4, &[(0, "Silhana Ledgewalker"), (2, BEAR), (2, HAWK)]);
    assert!(g.keywords(v[0]).has(Keywords::HEXPROOF));
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[1], v[0])) && l.contains(&block(v[2], v[0])));
}

#[test]
fn frost_fair_lure_fish() {
    let (mut g, v) = table(4, &[(2, "Soul Warden"), (2, BEAR), (0, BEAR)]);
    let c = cast_new(&mut g, "Frost Fair Lure Fish", first);
    let fish = tokens(&g, 0, "Fish");
    let treasure = tokens(&g, 0, "Treasure");
    assert_eq!((fish.len(), treasure.len()), (2, 2));
    assert!(treasure.iter().all(|&x| g.obj(x).tapped));
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, c) && can(&l, fish[0]) && can(&l, fish[1])); // haste
    declare(&mut g, &[at(c, 2), at(fish[0], 2), at(v[2], 2)]);
    let l = blocks_of(&mut g, 2);
    for a in [c, fish[0]] {
        assert!(!l.contains(&block(v[0], a)) && l.contains(&block(v[1], a)));
    }
    assert!(l.contains(&block(v[0], v[2]))); // not a Fish
}

#[test]
fn frost_fair_lure_fish_is_foretold_and_cast_on_a_later_turn() {
    let ready = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
            .count()
    };
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Frost Fair Lure Fish");
        let all = ready(&g);
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!((g.obj(c).zone, ready(&g)), (Zone::Exile, all - 2)); // {2}
        assert!(!g.legal_actions().contains(&Action::Cast(c))); // not this turn (CR 702.143a)
        turn_of(&mut g, 3 + n as u32, 0);
        let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
        // {3}{U}{R}: five lands, one of them for {U} and one for {R}; not the printed {5}{U}{R}.
        let keep = |g: &mut Game, names: &[&str]| {
            for &x in &lands {
                g.objects[x.0 as usize].tapped = true;
            }
            for name in names {
                let mut free = lands.iter().filter(|x| g.def_of(**x).name == *name);
                let x = *free.find(|x| g.obj(**x).tapped).expect("a land");
                g.objects[x.0 as usize].tapped = false;
            }
        };
        for short in [
            ["Island", "Mountain", "Plains", "Plains"].as_slice(), // {4}
            ["Island", "Plains", "Plains", "Plains", "Plains"].as_slice(), // no {R}
            ["Mountain", "Plains", "Plains", "Plains", "Plains"].as_slice(), // no {U}
        ] {
            keep(&mut g, short);
            assert!(!g.legal_actions().contains(&Action::Cast(c)), "{short:?}");
        }
        keep(&mut g, &["Island", "Mountain", "Plains", "Plains", "Plains"]);
        cast_with(&mut g, c, first);
        assert_eq!((g.obj(c).zone, ready(&g)), (Zone::Battlefield, 0));
        assert_eq!(tokens(&g, 0, "Fish").len(), 2);
    }
}

#[test]
fn dauthi_horror() {
    let board = [
        (0, "Dauthi Horror"),
        (2, "Dauthi Voidwalker"),
        (2, "Soltari Foot Soldier"),
        (2, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(l.contains(&block(v[1], v[0]))); // black, with shadow
    assert!(!l.contains(&block(v[2], v[0]))); // white, with shadow
    assert!(!l.contains(&block(v[3], v[0]))); // no shadow
}

#[test]
fn hooded_horror() {
    // Seat 1 has three creatures, seat 2 two, seat 3 three.
    let mut board = vec![(0, "Hooded Horror"), (2, BEAR), (2, BEAR)];
    board.extend([(1, BEAR), (1, BEAR), (1, BEAR), (3, BEAR), (3, BEAR), (3, BEAR)]);
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[1], v[0])));
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[0], 1)]);
    never_blocks(&mut g, v[3], v[0]); // tied for the most
    assert_eq!(g.players[1].life, 36);
}

#[test]
fn razorjaw_oni() {
    let board = [
        (0, "Razorjaw Oni"),
        (0, BIG),
        (2, "Gravedigger"),
        (2, BEAR),
        (0, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[1], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[2], v[1])) && l.contains(&block(v[3], v[1])));
    // The Oni is black too.
    attacks_on(&mut g, 5, 2);
    declare(&mut g, &[at(v[3], 0)]);
    let l = blocks_of(&mut g, 0);
    assert!(!l.contains(&block(v[0], v[3])) && l.contains(&block(v[4], v[3])));
}

#[test]
fn order_chaos() {
    let (mut g, v) = table(4, &[(2, BIG), (2, BEAR), (0, BIG)]);
    attacks_on(&mut g, 5, 2);
    let c = hand(&mut g, 0, "Order // Chaos");
    declare(&mut g, &[at(v[0], 3)]);
    on_until(&mut g, |g| g.pending == Pending::Priority(0));
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), [v[0]]);
    run(&mut g, aim(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).zone, Zone::Exile);
    // Chaos, creatures that come later included.
    turn_of(&mut g, 7, 0);
    let c = hand(&mut g, 0, "Order // Chaos");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, first);
    let late = put(&mut g, 2, BEAR);
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[2], 2)]);
    on_until(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&block(late, v[2])) && !l.contains(&block(v[1], v[2])));
        g.step == Step::Main2
    });
    assert_eq!(g.players[2].life, 34);
    attacks_on(&mut g, 11, 0);
    declare(&mut g, &[at(v[2], 2)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[1], v[2])));
}

/// Casts Temur Charm in mode `m` for seat 0.
fn charm(g: &mut Game, m: u8, want: Vec<Target>) {
    let mut f = aim(want);
    cast_new(g, "Temur Charm", |g| {
        if g.legal_actions().contains(&Action::Mode(m)) {
            Action::Mode(m)
        } else {
            f(g)
        }
    });
}

#[test]
fn temur_charm() {
    // A 2/2 gets +1/+1 and fights a 2/2.
    let (mut g, v) = table(4, &[(0, BEAR), (2, BEAR), (2, FLIER), (0, BIG)]);
    charm(&mut g, 0, vec![obj(v[0]), obj(v[1])]);
    assert_eq!(
        (g.obj(v[0]).zone, g.obj(v[1]).zone),
        (Zone::Battlefield, Zone::Graveyard)
    );
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (3, 3));
    // Power 3 or less can't block, whenever it came.
    charm(&mut g, 2, vec![]);
    let late = put(&mut g, 2, BEAR);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[3], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(late, v[3])) && l.contains(&block(v[2], v[3])));
    // Counter target spell unless its controller pays {3}.
    let mut g = game2();
    let bear = hand(&mut g, 0, BEAR);
    act(&mut g, Action::Cast(bear));
    let c = hand(&mut g, 0, "Temur Charm");
    act(&mut g, Action::Cast(c));
    run(&mut g, |g| {
        let l = g.legal_actions();
        [Action::Mode(1), Action::Target(obj(bear)), Action::No]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    });
    assert_eq!(g.obj(bear).zone, Zone::Graveyard);
}

#[test]
fn stoneshock_giant() {
    let (mut g, v) = table(4, &[(0, "Stoneshock Giant"), (2, BEAR), (2, HAWK), (3, BEAR)]);
    activate(&mut g, v[0], 0, vec![]);
    assert_eq!(g.obj(v[0]).counters, 3);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[1], v[0])) && l.contains(&block(v[2], v[0])));
    act(&mut g, Action::FinishBlocks);
    // Monstrous already: nothing more happens, and the next turn they can block.
    turn_of(&mut g, 7, 0);
    activate(&mut g, v[0], 0, vec![]);
    assert_eq!(g.obj(v[0]).counters, 3);
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[0], 3)]);
    assert!(blocks_of(&mut g, 3).contains(&block(v[3], v[0])));
}

#[test]
fn grappling_hook() {
    let board = [(0, "Grappling Hook"), (0, BIG), (0, BEAR), (2, BEAR), (2, BEAR)];
    let (mut g, v) = table(4, &board);
    activate(&mut g, v[0], 0, vec![obj(v[1])]);
    assert!(g.keywords(v[1]).has(Keywords::DOUBLE_STRIKE));
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[1], 2), at(v[2], 2)]);
    run(&mut g, aim(vec![obj(v[3])]));
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&Action::FinishBlocks));
    assert!(l.contains(&block(v[3], v[1])));
    act(&mut g, block(v[3], v[1])); // it, not the other attacker
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, Action::FinishBlocks);
    // "You may": the next turn, no.
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[1], 2)]);
    run(&mut g, no_or_first);
    assert!(blocks_of(&mut g, 2).contains(&Action::FinishBlocks));
}

#[test]
fn fumiko_the_lowblood() {
    // Seat 0 attacks with Fumiko and a Bear; seat 2 blocks Fumiko: +2/+2 for the two attackers.
    let (mut g, v) = table(4, &[(0, "Fumiko the Lowblood"), (0, BEAR), (2, BEAR), (2, BEAR)]);
    assert!(attacks_on(&mut g, 3, 0).contains(&Action::FinishAttacks)); // her own side is free
    let base = (g.power(v[0]), g.toughness(v[0]));
    declare(&mut g, &[at(v[0], 2), at(v[1], 1)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[2], v[0])));
    act(&mut g, block(v[2], v[0]));
    act(&mut g, Action::FinishBlocks);
    assert_eq!((g.power(v[0]), g.toughness(v[0])), base); // the trigger waits on the stack
    on_until(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (base.0 + 2, base.1 + 2));
    // Seat 2's other Bear has to attack; Fumiko blocks it and gets +1/+1.
    let l = attacks_on(&mut g, 5, 2);
    assert!(!l.contains(&Action::FinishAttacks));
    assert_eq!((g.power(v[0]), g.toughness(v[0])), base);
    declare(&mut g, &[at(v[3], 0)]);
    blocks_of(&mut g, 0);
    act(&mut g, block(v[0], v[3]));
    act(&mut g, Action::FinishBlocks);
    on_until(&mut g, |g| g.items.is_empty() && g.triggered.is_empty());
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (base.0 + 1, base.1 + 1));
}

// ---------------------------------------------------------------- parked by the precon lanes for this one

#[test]
fn nick_valentine_private_eye() {
    let board = [
        (0, "Nick Valentine, Private Eye"),
        (2, BEAR),
        (2, "Memnite"),
        (0, "Memnite"),
        (0, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    let clues = |g: &Game| tokens(g, 0, "Clue").len();
    cast_new(&mut g, "Lightning Bolt", aim(vec![obj(v[4])]));
    assert_eq!(clues(&g), 0); // not an artifact
    cast_new(&mut g, "Lightning Bolt", aim(vec![obj(v[3])]));
    assert_eq!(clues(&g), 1);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[1], v[0])) && l.contains(&block(v[2], v[0])));
    on_until(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    cast_new(&mut g, "Lightning Bolt", aim(vec![obj(v[0])]));
    assert_eq!(clues(&g), 2); // his own death, once
}

#[test]
fn become_the_pilot() {
    // Seat 2's Dreadmaw, taken by seat 0: seat 1 can't block it, its owner can.
    let (mut g, v) = table(4, &[(2, BIG), (2, BEAR), (1, BEAR)]);
    let jace = walker(&mut g, 2);
    cast_new(&mut g, "Become the Pilot", aim(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).controller, 0);
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (8, 8));
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[0], 1)]);
    never_blocks(&mut g, v[2], v[0]);
    attacks_on(&mut g, 11, 0);
    declare(&mut g, &[at(v[0], 2)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[1], v[0])));
    attacks_on(&mut g, 15, 0);
    declare(&mut g, &[Action::AttackPlaneswalker(v[0], jace)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[1], v[0])));
}

#[test]
fn run_for_your_life() {
    let (mut g, v) = table(4, &[(2, BEAR), (2, "Seeker of Slaanesh"), (0, BIG)]);
    let bear = cast_new(&mut g, BEAR, first); // summoning sick
    cast_new(&mut g, "Run for Your Life", aim(vec![obj(bear), obj(v[2])]));
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, bear));
    declare(&mut g, &[at(bear, 2), at(v[2], 2)]);
    let l = blocks_of(&mut g, 2);
    for a in [bear, v[2]] {
        assert!(!l.contains(&block(v[0], a)) && l.contains(&block(v[1], a))); // the Seeker has haste
    }
    // Escape: {2}{U}{R} and four other cards.
    let mut g = game2();
    let c = graveyard(&mut g, 0, "Run for Your Life");
    for _ in 0..3 {
        graveyard(&mut g, 0, "Opt");
    }
    put(&mut g, 0, BEAR);
    assert!(!g.legal_actions().contains(&Action::CastAlternative(c)));
    graveyard(&mut g, 0, "Opt");
    assert!(g.legal_actions().contains(&Action::CastAlternative(c)));
}

#[test]
fn agility_bobblehead() {
    let board = [
        (0, "Agility Bobblehead"),
        (0, "Strength Bobblehead"),
        (2, BEAR),
        (0, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    let late: Vec<ObjId> = (0..3).map(|_| cast_new(&mut g, "Memnite", first)).collect();
    act(&mut g, Action::Activate(v[0], 0));
    assert!(!object_targets(&g).contains(&v[2])); // yours only
    let mut chosen = 0;
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = object_targets(&g).into_iter().find(|x| late.contains(x));
        match a {
            Some(x) => {
                chosen += 1;
                act(&mut g, Action::Target(obj(x)));
            }
            None => {
                let l = g.legal_actions();
                assert_eq!(l.len(), 1, "no third target: {l:?}");
                act(&mut g, l[0]);
            }
        }
    }
    assert_eq!(chosen, 2); // two Bobbleheads
    run(&mut g, first);
    let l = attacks_on(&mut g, 3, 0);
    let hasty: Vec<ObjId> = late.iter().copied().filter(|&x| can(&l, x)).collect();
    assert_eq!(hasty.len(), 2);
    declare(&mut g, &[at(hasty[0], 2), at(v[3], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[2], hasty[0])) && l.contains(&block(v[2], v[3])));
}

#[test]
fn hazezon_shaper_of_sand() {
    let board = [
        (0, "Hazezon, Shaper of Sand"),
        (2, "Desert"),
        (2, BEAR),
        (1, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    let desert = graveyard(&mut g, 0, "Desert");
    let plains = graveyard(&mut g, 0, "Plains");
    let l = g.legal_actions();
    assert!(l.contains(&Action::PlayLand(desert)) && !l.contains(&Action::PlayLand(plains)));
    act(&mut g, Action::PlayLand(desert));
    settle(&mut g);
    let sand = tokens(&g, 0, "Sand Warrior");
    assert_eq!(sand.len(), 2);
    assert_eq!(g.colors_of(sand[0]), [true, false, false, true, true]);
    // Seat 2 controls a Desert, seat 1 doesn't.
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    never_blocks(&mut g, v[2], v[0]);
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[0], 1)]);
    assert!(blocks_of(&mut g, 1).contains(&block(v[3], v[0])));
}

#[test]
fn maccready_lamplight_mayor() {
    let board = [
        (0, "MacCready, Lamplight Mayor"),
        (0, BEAR),
        (0, BIG),
        (2, BIG),
        (2, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    let jace = walker(&mut g, 0);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[1], 2), at(v[2], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[3], v[1])) && l.contains(&block(v[4], v[1]))); // skulk
    assert!(l.contains(&block(v[3], v[2])) && l.contains(&block(v[4], v[2]))); // power 6: none
    on_until(&mut g, |g| g.step == Step::Main2);
    let before = life(&g);
    // Seat 2's Dreadmaw attacks seat 0; its Bear is too small. Read before damage.
    attacks_on(&mut g, 5, 2);
    declare(&mut g, &[at(v[3], 0), at(v[4], 0)]);
    quiet(&mut g);
    let mut want = before.clone();
    want[0] += 2;
    want[2] -= 2;
    assert_eq!(life(&g), want);
    // Attacking seat 1, or seat 0's planeswalker, isn't attacking seat 0.
    for (turn, a) in [(9, at(v[3], 1)), (13, Action::AttackPlaneswalker(v[3], jace))] {
        attacks_on(&mut g, turn, 2);
        let before = life(&g);
        declare(&mut g, &[a]);
        quiet(&mut g);
        assert_eq!(life(&g), before);
    }
}

#[test]
fn the_motherlode_excavator() {
    let tower = "Reliquary Tower";
    let board = [
        (2, tower),
        (2, tower),
        (2, tower),
        (2, tower),
        (1, tower),
        (2, BEAR),
        (2, HAWK),
        (1, BEAR),
    ];
    let (mut g, v) = table(4, &board);
    let c = cast_new(&mut g, "The Motherlode, Excavator", aim(vec![Target::Player(2)]));
    assert_eq!(g.players[0].energy, 4);
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(c, 2)]);
    let mut seen = Vec::new();
    let mut f = aim(vec![obj(v[4]), obj(v[0])]);
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            seen = object_targets(g);
        }
        f(g)
    });
    seen.sort_unstable();
    assert_eq!(seen, v[..4]); // seat 2's nonbasic lands
    assert_eq!((g.players[0].energy, g.obj(v[0]).zone), (0, Zone::Graveyard));
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(v[5], c)) && l.contains(&block(v[6], c)));
    // Without the energy nothing happens, and the next turn the Bear can block.
    attacks_on(&mut g, 11, 0);
    declare(&mut g, &[at(c, 2)]);
    quiet(&mut g);
    assert!(blocks_of(&mut g, 2).contains(&block(v[5], c)));
}

/// Passes priority and answers the rest with `f` until `done`.
fn play_until(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn the_motherlode_remembers_the_defending_player_after_it_dies() {
    // CR 508.5: "defending player" stays the player it was attacking.
    let tower = "Reliquary Tower";
    // (seats, The Motherlode dies before the payment, it attacks a planeswalker)
    for (n, early, at_walker) in [
        (2, true, false),
        (2, false, false),
        (4, true, false),
        (4, false, false),
        (4, true, true),
        (4, false, true),
    ] {
        let q = n / 2; // the player attacked: not the next seat with four players
        let mut board = vec![
            (0, "The Motherlode, Excavator"),
            (0, BIG),
            (q, tower),
            (q, BEAR),
            (q, HAWK),
        ];
        board.extend((1..n).filter(|&p| p != q).map(|p| (p, tower)));
        let (mut g, v) = table(n, &board);
        let jace = walker(&mut g, q);
        let murder = hand(&mut g, 0, "Murder");
        g.players[0].energy = 4;
        attacks_on(&mut g, 3, 0);
        let to = |c| if n == 2 { Action::Attack(c) } else { at(c, q) };
        let first_attack = if at_walker {
            Action::AttackPlaneswalker(v[0], jace)
        } else {
            to(v[0])
        };
        declare(&mut g, &[first_attack, to(v[1])]);
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(g.items.len(), 1); // the attack trigger
        let kill = |g: &mut Game| {
            let below = g.items.len();
            act(g, Action::Cast(murder));
            let dead = |g: &Game| g.items.len() == below && g.obj(murder).zone == Zone::Graveyard;
            play_until(g, dead, pick(vec![obj(v[0])]));
            assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
        };
        if early {
            kill(&mut g);
        }
        play_until(
            &mut g,
            |g| g.players[0].energy == 0 && !g.items.is_empty() && g.pending == Pending::Priority(0),
            |g| {
                if matches!(g.pending, Pending::ChooseTarget(_)) {
                    assert_eq!(object_targets(g), [v[2]], "{n} seats"); // only seat q's
                }
                aim(vec![obj(v[2])])(g)
            },
        );
        if !early {
            kill(&mut g);
        }
        settle(&mut g);
        assert_eq!(g.obj(v[2]).zone, Zone::Graveyard, "{n} seats, early {early}");
        assert!(v[5..].iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
        let l = blocks_of(&mut g, q);
        assert!(!l.contains(&block(v[3], v[1])) && l.contains(&block(v[4], v[1])));
    }
}

#[test]
fn an_attack_trigger_without_that_when_you_do_stays_as_it_was() {
    // The Motherlode in the game: another creature's attack trigger remembers nobody.
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, "The Motherlode, Excavator"), (0, "Acolyte Hybrid")]);
        assert!(g.w4rs.on);
        attacks_on(&mut g, 3, 0);
        let all: Vec<Action> = v
            .iter()
            .map(|&c| if n == 2 { Action::Attack(c) } else { at(c, 2) })
            .collect();
        for &a in &all {
            act(&mut g, a);
        }
        let made: Vec<_> = g.triggered.iter().chain(&g.items).cloned().collect();
        let about = |c: ObjId| made.iter().find(|t| t.source == c).map(|t| t.about);
        assert_eq!(about(v[0]), Some(Some(n / 2)));
        assert_eq!(about(v[1]), Some(None));
    }
}

#[test]
fn assault_formation() {
    let (mut g, v) = table(4, &[(0, "Assault Formation"), (0, WALL), (0, BIG), (0, WALL)]);
    activate(&mut g, v[0], 0, vec![obj(v[1])]);
    activate(&mut g, v[0], 1, vec![]);
    assert_eq!((g.power(v[1]), g.toughness(v[1])), (0, 5));
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[1]) && !can(&l, v[3]));
    declare(&mut g, &[at(v[1], 2)]);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 40, 35, 40]);
}

#[test]
fn baldin_century_herdmaster() {
    let board = [
        (0, "Baldin, Century Herdmaster"),
        (0, HAWK),
        (2, FLIER),
        (2, WALL),
    ];
    let (mut g, v) = table(4, &board);
    let theirs = &v[2..];
    while g.players[0].hand.len() > 3 {
        g.players[0].hand.pop();
    }
    let x = g.players[0].hand.len() as i32;
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 1), at(v[1], 2)]);
    // Two targets, then stop.
    let mut want = vec![v[0], v[1]];
    run(&mut g, |g| {
        let l = g.legal_actions();
        while let Some(&t) = want.first() {
            want.remove(0);
            if l.contains(&Action::Target(obj(t))) {
                return Action::Target(obj(t));
            }
        }
        l.iter()
            .copied()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(l[0])
    });
    assert_eq!((g.toughness(v[0]), g.toughness(v[1])), (7 + x, 1 + x));
    assert_eq!(g.toughness(theirs[0]), 4);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 40 - 7 - x, 40 - 1 - x, 40]);
    // Not on seat 2's turn: the Angel deals 4, by power.
    let before = g.players[3].life;
    attacks_on(&mut g, 5, 2);
    declare(&mut g, &[at(theirs[0], 3)]);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[3].life, before - 4);
}

#[test]
fn bast_panther_goddess() {
    // Two creatures: she can't attack or block.
    let (mut g, v) = table(4, &[(0, "Bast, Panther Goddess"), (0, BEAR), (2, BEAR)]);
    let l = attacks_on(&mut g, 3, 0);
    assert!(!can(&l, v[0]) && can(&l, v[1]));
    attacks_on(&mut g, 5, 2);
    declare(&mut g, &[at(v[2], 0)]);
    let l = blocks_of(&mut g, 0);
    assert!(!l.contains(&block(v[0], v[2])) && l.contains(&block(v[1], v[2])));
    // Three: she can do both.
    let third = put(&mut g, 0, HAWK);
    attacks_on(&mut g, 9, 2);
    declare(&mut g, &[at(v[2], 0)]);
    assert!(blocks_of(&mut g, 0).contains(&block(v[0], v[2])));
    let l = attacks_on(&mut g, 11, 0);
    assert!(can(&l, v[0]) && can(&l, third));
    // X is the number of creatures seat 0 controls.
    declare(&mut g, &[at(v[1], 2)]);
    run(&mut g, aim(vec![obj(v[1])]));
    assert_eq!((g.power(v[1]), g.toughness(v[1])), (5, 5));
}

#[test]
fn pursued_whale() {
    let (mut g, v) = table(4, &[(2, BEAR), (0, BIG), (0, BEAR)]);
    let whale = cast_new(&mut g, "Pursued Whale", first);
    let pirates: Vec<ObjId> = (1..4)
        .map(|p| {
            let t = tokens(&g, p, "Pirate");
            assert_eq!(t.len(), 1, "seat {p}");
            t[0]
        })
        .collect();
    assert!(tokens(&g, 0, "Pirate").is_empty());
    assert_eq!((g.power(pirates[1]), g.toughness(pirates[1])), (1, 1));
    assert_eq!(g.colors_of(pirates[1]), [false, false, false, true, false]);
    // Seat 0's creatures are free; the Pirate can't block, the Bear can.
    let l = attacks_on(&mut g, 3, 0);
    assert!(l.contains(&Action::FinishAttacks));
    declare(&mut g, &[at(v[1], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(!l.contains(&block(pirates[1], v[1])) && l.contains(&block(v[0], v[1])));
    // On seat 2's turn both its creatures attack.
    let l = attacks_on(&mut g, 5, 2);
    assert!(!l.contains(&Action::FinishAttacks));
    act(&mut g, at(v[0], 3));
    assert!(!g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, at(pirates[1], 3));
    assert!(g.legal_actions().contains(&Action::FinishAttacks));
    act(&mut g, Action::FinishAttacks);
    // A Lightning Bolt from seat 2: {3} more for the Whale, and nothing more for the Dreadmaw.
    turn_of(&mut g, 9, 2);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let tapped = |g: &Game| g.permanents(2).filter(|&x| g.obj(x).tapped).count();
    let before = tapped(&g);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(whale)));
    assert_eq!(tapped(&g), before + 4);
    settle(&mut g);
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let before = tapped(&g);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(obj(v[1])));
    assert_eq!(tapped(&g), before + 1);
}

#[test]
fn doomed_artisan() {
    for n in [2, 4] {
        let (mut g, v) = table(n, &[(0, BEAR), (1, BEAR)]);
        let artisan = cast_new(&mut g, "Doomed Artisan", first);
        let sculptures = |g: &Game| tokens(g, 0, "Sculpture");
        assert!(sculptures(&g).is_empty());
        // Seat 1's turn: one was made at seat 0's end step. It can't block, the Bear can.
        attacks_on(&mut g, 4, 1);
        let one = sculptures(&g)[0];
        assert_eq!(sculptures(&g), [one]);
        assert_eq!((g.power(one), g.toughness(one)), (1, 1));
        assert_eq!(g.colors_of(one), [false; 5]);
        assert!(g.types_of(one).artifact && g.types_of(one).creature);
        let hit = if n == 2 { Action::Attack(v[1]) } else { at(v[1], 0) };
        declare(&mut g, &[hit]);
        let l = blocks_of(&mut g, 0);
        assert!(!l.contains(&block(one, v[1])) && l.contains(&block(v[0], v[1])));
        assert!(l.contains(&block(artisan, v[1])), "not a Sculpture");
        // It can't attack on seat 0's turn, a second one comes at its end, and both grow; no more than
        // that at the other seats' end steps.
        let l = attacks_on(&mut g, 3 + n as u32, 0);
        assert!(!can(&l, one) && can(&l, v[0]) && can(&l, artisan));
        let theirs = g.add_card(1, g.obj(one).def, Zone::Battlefield);
        let l = attacks_on(&mut g, 4 + n as u32, 1);
        assert_eq!(sculptures(&g).len(), 2);
        for x in sculptures(&g) {
            assert_eq!((g.power(x), g.toughness(x)), (2, 2), "yours only");
        }
        assert_eq!((g.power(theirs), g.toughness(theirs)), (1, 1));
        assert!(can(&l, theirs), "Sculptures you control");
        // Without the Artisan they can attack.
        turn_of(&mut g, 3 + 2 * n as u32, 0);
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![obj(artisan)]));
        assert_eq!(g.obj(artisan).zone, Zone::Graveyard);
        let l = attacks_on(&mut g, 3 + 2 * n as u32, 0);
        assert!(can(&l, one));
    }
}

// ---------------------------------------------------------------- the rest

#[test]
fn rikku_resourceful_guardian() {
    let (mut g, v) = table(
        4,
        &[
            (0, "Rikku, Resourceful Guardian"),
            (0, BEAR),
            (2, BEAR),
            (2, BEAR),
            (0, "Island"),
        ],
    );
    g.objects[v[2].0 as usize].counters = 1;
    act(&mut g, Action::Activate(v[0], 0));
    assert_eq!(object_targets(&g), [v[2], v[3]]); // first the opponent's creature
    run(&mut g, pick(vec![obj(v[2]), obj(v[1])]));
    assert_eq!((g.obj(v[2]).counters, g.obj(v[1]).counters), (0, 1));
    // The Bear got a counter from seat 0: seat 2 can't block it, though it can block Rikku.
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[1], 2)]);
    on_until(&mut g, |g| {
        if let Pending::DeclareBlockers(p) = g.pending {
            assert!(!g.legal_actions().contains(&block(v[3], v[1])), "seat {p} blocks");
        }
        g.step == Step::Main2
    });
    assert_eq!(g.players[2].life, 37);
    // This turn only.
    attacks_on(&mut g, 7, 0);
    declare(&mut g, &[at(v[1], 2)]);
    assert!(blocks_of(&mut g, 2).contains(&block(v[3], v[1])));
    // Two kinds of counters: the controller of the ability says which one moves.
    let (mut g, v) = table(
        2,
        &[
            (0, "Rikku, Resourceful Guardian"),
            (0, BEAR),
            (1, BEAR),
            (0, "Island"),
        ],
    );
    g.objects[v[2].0 as usize].counters = 1;
    g.objects[v[2].0 as usize].stun = 1;
    act(&mut g, Action::Activate(v[0], 0));
    let mut asked = 0;
    run(&mut g, |g| {
        if g.pending == Pending::Decide(0) {
            asked += 1;
            assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(2)]);
            return Action::Mode(2);
        }
        pick(vec![obj(v[2]), obj(v[1])])(g)
    });
    assert_eq!(asked, 1);
    assert_eq!((g.obj(v[2]).counters, g.obj(v[2]).stun), (1, 0));
    assert_eq!((g.obj(v[1]).counters, g.obj(v[1]).stun), (0, 1));
}

/// The kinds `W4cRestrictAsk::CounterToMove` adds to the counters every lane knows.
const VOW: u8 = 24;
const DUTY: u8 = 25;

#[test]
fn rikku_moves_a_vow_counter_and_the_vow_ends() {
    let rikku = "Rikku, Resourceful Guardian";
    for n in [2, 4] {
        let q = n / 2;
        let (mut g, v) = table(n, &[(0, rikku), (0, BEAR), (q, BEAR), (q, rikku)]);
        g.vows.push((v[2], g.obj(v[2]).zcc, 0)); // seat 0's Promise of Loyalty
        g.objects[v[2].0 as usize].counters = 1;
        assert!(g.vowed_against(v[2], 0));
        act(&mut g, Action::Activate(v[0], 0));
        let mut asked = 0;
        run(&mut g, |g| {
            if g.pending == Pending::Decide(0) {
                asked += 1;
                assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(VOW)]);
                return Action::Mode(VOW);
            }
            pick(vec![obj(v[2]), obj(v[1])])(g)
        });
        assert_eq!((asked, g.obj(v[2]).counters, g.obj(v[1]).counters), (1, 1, 0));
        // "Those creatures ... for as long as it has a vow counter": the Bear that lost it is free,
        // and the one that got it was never one of them.
        assert!((0..n).all(|p| !g.vowed_against(v[2], p) && !g.vowed_against(v[1], p)));
        // Seat 0 put a counter on its Bear: no opponent can block it.
        let hit = |c| if n == 2 { Action::Attack(c) } else { at(c, q) };
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[hit(v[1])]);
        never_blocks(&mut g, v[2], v[1]);
        // The moved counter is still one: seat q takes it back, with nothing to choose, and it binds
        // nobody.
        turn_of(&mut g, 3 + q as u32, q);
        act(&mut g, Action::Activate(v[3], 0));
        run(&mut g, |g| {
            assert!(!matches!(g.pending, Pending::Decide(_)), "one kind only");
            pick(vec![obj(v[1]), obj(v[2])])(g)
        });
        assert!((0..n).all(|p| !g.vowed_against(v[2], p)));
        let l = attacks_on(&mut g, 3 + q as u32, q);
        assert!(can(&l, v[2]) && (n == 2 || whom(&l, v[2]).contains(&0)));
    }
}

#[test]
fn rikku_moves_a_duty_counter_and_the_duty_ends() {
    for (n, moves) in [(2, false), (2, true), (4, false), (4, true)] {
        let q = n / 2;
        let (mut g, v) = table(n, &[(0, "Rikku, Resourceful Guardian"), (0, BEAR)]);
        let theirs = graveyard(&mut g, q, BEAR);
        cast_new(&mut g, "Immortal Obligation", pick(vec![obj(theirs)]));
        assert_eq!(
            (g.obj(theirs).zone, g.obj(theirs).controller),
            (Zone::Battlefield, q)
        );
        g.objects[theirs.0 as usize].counters = 1;
        if moves {
            act(&mut g, Action::Activate(v[0], 0));
            let mut asked = 0;
            run(&mut g, |g| {
                if g.pending == Pending::Decide(0) {
                    asked += 1;
                    assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(DUTY)]);
                    return Action::Mode(DUTY);
                }
                pick(vec![obj(theirs), obj(v[1])])(g)
            });
            assert_eq!(asked, 1);
        }
        // With its duty counter it can't attack seat 0; without it, it can.
        let l = attacks_on(&mut g, 3 + q as u32, q);
        let at_you = if n == 2 {
            can(&l, theirs)
        } else {
            whom(&l, theirs).contains(&0)
        };
        assert_eq!(at_you, moves, "{n} seats");
        assert!(l.contains(&Action::FinishAttacks) || !moves); // goaded only with the counter
    }
}

/// The one ability of `c` that can be activated now.
fn only_ability(g: &mut Game, c: ObjId) {
    let mine = |a: &Action| matches!(a, Action::Activate(x, _) if *x == c);
    let l: Vec<Action> = g.legal_actions().into_iter().filter(mine).collect();
    assert_eq!(l.len(), 1, "{l:?}");
    act(g, l[0]);
    settle(g);
}

#[test]
fn rikku_sees_a_creatures_own_counters() {
    // CR 122.6: a level counter is a counter.
    for n in [2, 4] {
        let q = n / 2;
        let board = [
            (0, "Rikku, Resourceful Guardian"),
            (0, "Guul Draz Assassin"),
            (0, BEAR),
            (q, BEAR),
        ];
        let (mut g, v) = table(n, &board);
        only_ability(&mut g, v[1]);
        assert_eq!(g.obj(v[1]).kind_counters, 1);
        let hit = |c| if n == 2 { Action::Attack(c) } else { at(c, q) };
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[hit(v[1]), hit(v[2])]);
        let l = blocks_of(&mut g, q);
        assert!(!l.contains(&block(v[3], v[1])) && l.contains(&block(v[3], v[2])));
    }
}

#[test]
fn whenever_counters_are_put_sees_level_ice_shield_duty_and_vow_counters() {
    let pink = "Danny Pink"; // "... on this creature for the first time each turn, draw a card."
    for n in [2, 4] {
        let q = n / 2;
        let cards = |g: &Game, p: usize| g.players[p].hand.len();
        // Level counters: the first one each turn draws.
        let (mut g, v) = table(n, &[(0, pink), (0, "Guul Draz Assassin"), (q, pink)]);
        let had = (cards(&g, 0), cards(&g, q));
        only_ability(&mut g, v[1]);
        only_ability(&mut g, v[1]);
        assert_eq!((cards(&g, 0), cards(&g, q)), (had.0 + 1, had.1));
        // A creature that enters with counters of its own kind (CR 122.6).
        cast_new(&mut g, "Woolly Razorback", first);
        assert_eq!(cards(&g, 0), had.0 + 2);
        // A shield counter on an opponent's creature: theirs as it gets it, and "a creature you
        // don't control" for the player who puts it there.
        let board = [(0, pink), (0, "Generous Patron"), (q, pink), (q, BEAR)];
        let (mut g, v) = table(n, &board);
        let had = (cards(&g, 0), cards(&g, q));
        cast_new(&mut g, "Shield Broker", pick(vec![obj(v[3])]));
        assert_eq!((g.obj(v[3]).shield_counters, g.obj(v[3]).controller), (1, 0));
        assert_eq!((cards(&g, 0), cards(&g, q)), (had.0 + 1, had.1 + 1));
        // A duty counter: Generous Patron again.
        let dead = graveyard(&mut g, q, BEAR);
        cast_new(&mut g, "Immortal Obligation", pick(vec![obj(dead)]));
        assert_eq!((cards(&g, 0), cards(&g, q)), (had.0 + 2, had.1 + 2));
        // Vow counters: each player puts one on their own creature, so not Generous Patron's.
        let (mut g, _) = table(n, &[(0, "Generous Patron"), (q, pink)]);
        let had = (cards(&g, 0), cards(&g, q));
        cast_new(&mut g, "Promise of Loyalty", first);
        assert_eq!(g.vows.len(), 2);
        assert_eq!((cards(&g, 0), cards(&g, q)), (had.0, had.1 + 1));
    }
}

#[test]
fn elspeth_resplendents_shield_counter_is_put_on_the_creature() {
    for n in [2, 4] {
        let (mut g, _) = table(n, &[(0, "Danny Pink")]);
        let elspeth = put(&mut g, 0, "Elspeth Resplendent");
        g.objects[elspeth.0 as usize].loyalty = 5;
        let bear = g.add_card(0, cid(BEAR), Zone::Library);
        let had = g.players[0].hand.len();
        act(&mut g, Action::Loyalty(elspeth, 4)); // -3, after four +1s
        run(&mut g, |g| {
            let l = g.legal_actions();
            let want = Action::Pick(bear);
            if l.contains(&want) {
                want
            } else {
                l[0]
            }
        });
        assert_eq!(
            (g.obj(bear).zone, g.obj(bear).shield_counters),
            (Zone::Battlefield, 1)
        );
        assert_eq!(g.players[0].hand.len(), had + 1);
    }
}

#[test]
fn council_of_reeds() {
    // Seat 2's two Kardurs aren't seat 0's creatures: one goes.
    let kardur = "Kardur, Doomscourge";
    let (mut g, _) = table(4, &[(0, "Council of Reeds"), (2, kardur), (2, kardur)]);
    let councils = |g: &Game| named(g, 0, "Council of Reeds").len();
    on_until(&mut g, |g| g.turn == 3 && g.step == Step::Main2);
    assert_eq!((councils(&g), named(&g, 2, kardur).len()), (1, 1));
    // A noncreature spell: a copy, and both stay. The copy has the ability too.
    for (turn, n) in [(7, 2), (11, 4)] {
        turn_of(&mut g, turn, 0);
        cast_new(&mut g, "Opt", first);
        on_until(&mut g, |g| g.turn == turn && g.step == Step::Main2);
        assert_eq!(councils(&g), n);
    }
}

#[test]
fn furygale_flocking() {
    let (mut g, _) = table(4, &[(0, BEAR)]);
    for _ in 0..10 {
        graveyard(&mut g, 0, "Opt"); // the spell costs {R}{R}, as paid by `cast_new`'s lands
    }
    cast_new(&mut g, "Furygale Flocking", first);
    let v = tokens(&g, 0, "Elemental");
    assert_eq!(v.len(), 6);
    assert!(v
        .iter()
        .all(|&x| (g.power(x), g.toughness(x)) == (3, 3) && g.keywords(x).has(Keywords::FLYING)));
    let l = attacks_on(&mut g, 3, 0);
    assert!(!l.contains(&Action::FinishAttacks));
    for (k, &x) in v.iter().enumerate() {
        assert_eq!(whom(&l, x), [k / 2 + 1]); // two for each opponent, in turn order
    }
    let all: Vec<Action> = v.iter().enumerate().map(|(k, &x)| at(x, k / 2 + 1)).collect();
    declare(&mut g, &all);
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 34, 34, 34]);
}

// ---------------------------------------------------------------- rules no card here has

#[test]
fn a_creature_that_cant_attack_its_owner_can_attack_their_planeswalkers() {
    // Alexios's restriction, on a Bear seat 2 owns and seat 0 controls.
    let (mut g, v) = table(4, &[(2, "Leonin Relic-Warder"), (0, BEAR)]);
    let d = &mut std::sync::Arc::make_mut(&mut g.defs)[cid("Leonin Relic-Warder")];
    let rule = bolt_core::W4cRestrictRule::CantAttackOwner(bolt_core::W4cRestrictWho::THIS);
    d.mana_ext
        .w4c_restrict
        .rules
        .push((bolt_core::W4cRestrictWhen::Always, rule));
    g.w4rs.on = true;
    g.objects[v[0].0 as usize].controller = 0;
    let (theirs, other) = (walker(&mut g, 2), walker(&mut g, 1));
    let l = attacks_on(&mut g, 3, 0);
    let mut q = whom(&l, v[0]);
    q.sort_unstable();
    assert_eq!(q, [1, 3]);
    for w in [theirs, other] {
        assert!(l.contains(&Action::AttackPlaneswalker(v[0], w)));
    }
    assert_eq!(whom(&l, v[1]).len(), 3);
}

#[test]
fn encore_still_holds_with_a_card_that_steers_attacks() {
    // Seat 1's Fumiko makes seat 0's creatures attack; the encored one attacks seat 3.
    let (mut g, v) = table(4, &[(1, "Fumiko the Lowblood"), (0, BEAR), (0, BEAR)]);
    g.w3cf.on = true;
    g.w3cf.encored.push(bolt_core::game::w3c_f::Encored {
        token: v[1],
        zcc: g.obj(v[1]).zcc,
        attacks: 3,
        turn: 3,
        batch: 0,
        card: v[1],
        controller: 0,
    });
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(whom(&l, v[1]), [3]);
    assert_eq!(whom(&l, v[2]).len(), 3);
}

// ---------------------------------------------------------------- cards already live

/// Plays the same random game with the lane's flag off and on (none of its cards is there): every
/// legal-action list has to match, in order, and so does every event.
fn same_with_the_flag_on(mut off: Game, seed: u64) -> (usize, usize) {
    let mut on = off.clone();
    on.w4rs.on = true;
    assert!(!off.w4rs.on);
    let mut rng = bolt_core::rng::Rng::new(seed);
    let (mut attacks, mut blocks) = (0, 0);
    for _ in 0..1200 {
        if off.result.is_some() {
            break;
        }
        let l = off.legal_actions();
        assert_eq!(
            l,
            on.legal_actions(),
            "seed {seed}, turn {}, {:?}",
            off.turn,
            off.pending
        );
        attacks += usize::from(matches!(off.pending, Pending::DeclareAttackers(_)));
        blocks += usize::from(matches!(off.pending, Pending::DeclareBlockers(_)));
        let a = l[rng.below(l.len())];
        assert_eq!(
            act(&mut off, a),
            act(&mut on, a),
            "seed {seed}, turn {}",
            off.turn
        );
    }
    (attacks, blocks)
}

/// Live cards at this lane's hooks: defender, toughness as damage, Equipment, blocks, counters.
const LIVE: [&[&str]; 4] = [
    &["Gravedigger", WALL, "Juggernaut", FLIER],
    &["Danny Pink", BEAR, BIG, HAWK],
    &[
        "Soltari Foot Soldier",
        "Dauthi Voidwalker",
        BEAR,
        "Silent Arbiter",
    ],
    &["Memnite", "Ghostly Prison", "Jace Beleren", BIG],
];

fn unchanged(n: usize) {
    let (mut attacks, mut blocks) = (0, 0);
    for seed in 0..10u64 {
        let mut g = multi(n);
        for p in 0..n {
            for name in LIVE[(p + seed as usize) % LIVE.len()] {
                let c = put(&mut g, p, name);
                if g.types_of(c).planeswalker {
                    g.objects[c.0 as usize].loyalty = 3;
                } else if g.types_of(c).creature {
                    let hook = put(&mut g, p, "Bonesplitter");
                    g.objects[hook.0 as usize].attached_to = Some((c, g.obj(c).zcc));
                }
            }
        }
        let got = same_with_the_flag_on(g, seed);
        attacks += got.0;
        blocks += got.1;
    }
    assert!(attacks > 50 && blocks > 20, "{attacks} attacks, {blocks} blocks");
}

#[test]
fn live_cards_are_unchanged_with_two_players() {
    unchanged(2);
}

#[test]
fn live_cards_are_unchanged_with_four_players() {
    unchanged(4);
}

#[test]
fn summon_yojimbo() {
    let board = [
        (2, BEAR),
        (2, "Sol Ring"),
        (2, BEAR),
        (1, BIG),
        (3, BIG),
        (0, BIG),
    ];
    let (mut g, v) = table(4, &board);
    g.objects[v[0].0 as usize].tapped = true;
    let c = hand(&mut g, 0, "Summon: Yojimbo");
    act(&mut g, Action::Cast(c));
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    let l = object_targets(&g);
    assert!(l.contains(&v[0]) && l.contains(&v[1]) && !l.contains(&v[2]) && !l.contains(&v[5]));
    run(&mut g, pick(vec![obj(v[1])]));
    assert_eq!(g.obj(v[1]).zone, Zone::Exile);
    assert!(attacks_on(&mut g, 5, 2).contains(&at(v[2], 0))); // no tax before chapter II
    turn_of(&mut g, 7, 0);
    // {2} for each creature attacking seat 0, nothing for one attacking seat 1.
    let lands =
        |g: &Game, p: usize| -> Vec<ObjId> { g.permanents(p).filter(|&x| g.types_of(x).land).collect() };
    assert!(attacks_on(&mut g, 9, 2).contains(&at(v[2], 0)));
    for x in lands(&g, 2) {
        g.objects[x.0 as usize].tapped = true;
    }
    assert_eq!(whom(&g.legal_actions(), v[2]), [3, 1]); // it can't pay now
    assert!(attacks_on(&mut g, 10, 3).contains(&at(v[4], 0)));
    let tapped = |g: &Game| lands(g, 3).into_iter().filter(|&x| g.obj(x).tapped).count();
    let before = tapped(&g);
    declare(&mut g, &[at(v[4], 0)]);
    assert_eq!(tapped(&g), before + 2);
    // III, then IV: seats 1 and 3 have a creature with power 4 or greater.
    turn_of(&mut g, 11, 0);
    turn_of(&mut g, 15, 0);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn summon_yojimbo_with_two_players() {
    let (mut g, v) = table(2, &[(1, BEAR), (1, BEAR), (1, BIG)]);
    g.objects[v[0].0 as usize].tapped = true;
    let c = cast_new(&mut g, "Summon: Yojimbo", pick(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).zone, Zone::Exile);
    turn_of(&mut g, 5, 0);
    assert!(can(&attacks_on(&mut g, 6, 1), v[1]));
    for x in g
        .permanents(1)
        .filter(|&x| g.types_of(x).land)
        .collect::<Vec<_>>()
    {
        g.objects[x.0 as usize].tapped = true;
    }
    assert!(!can(&g.legal_actions(), v[1])); // {2}, until seat 0's next turn
    turn_of(&mut g, 7, 0);
    turn_of(&mut g, 9, 0);
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
}

#[test]
fn every_lane_w4_c_restrict2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_RESTRICT2_SCRIPTED {
        supported(name);
    }
    // Parked:
    // Ace's Baseball Bat: [needs:other] "must be blocked by a Dalek if able": the block solver counts "blocked by
    // someone", not by one of a kind.
    // Plasma Caster: [needs:other] a target filter "creature that's blocking equipped creature", then a coin flip.
    // Ghost of Ramirez DePietro: [needs:other] a target "card in a graveyard that was discarded or put there from a
    // library this turn" (its evasion only needs a toughness test).
}
