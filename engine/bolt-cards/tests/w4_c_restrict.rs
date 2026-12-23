//! Cards push 4, engine lane restrict. Scripts in src/scripts/w4_c_restrict.rs. Helpers from
//! handoff/push4/test_helpers.rs.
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

// ---------------------------------------------------------------- attacking

#[test]
fn ensnaring_bridge() {
    let (mut g, v) = table(2, &[(0, BEAR), (0, BIG), (1, "Ensnaring Bridge"), (1, BEAR)]);
    g.players[1].hand.clear();
    hand(&mut g, 1, "Plains");
    hand(&mut g, 1, "Plains");
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[0]) && !can(&l, v[1]));
    declare(&mut g, &[Action::Attack(v[0])]);
    // Its controller's own creatures too, counting that player's hand: 3 cards after the draw.
    let l = attacks_on(&mut g, 4, 1);
    assert!(can(&l, v[3]));
}

#[test]
fn kulrath_knight() {
    let (mut g, v) = table(4, &[(0, "Kulrath Knight"), (2, BEAR), (2, BIG), (0, BEAR)]);
    for c in [v[1], v[3]] {
        g.objects[c.0 as usize].counters = 1;
    }
    // Seat 2's creature with a counter can't block; the other can. Yours isn't affected.
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[3]));
    declare(&mut g, &[at(v[3], 2)]);
    let l = blocks_of(&mut g, 2);
    assert!(l.contains(&block(v[2], v[3])) && !l.contains(&block(v[1], v[3])));
    act(&mut g, Action::FinishBlocks);
    let l = attacks_on(&mut g, 5, 2);
    assert!(can(&l, v[2]) && !can(&l, v[1]));
}

#[test]
fn eriette_of_the_charmed_apple() {
    // Seat 2's Aura on seat 0's creature: it can't attack seat 2.
    let (mut g, v) = table(
        4,
        &[
            (0, BEAR),
            (2, "Eriette of the Charmed Apple"),
            (2, "Pacifism"),
            (0, BEAR),
        ],
    );
    let zcc = g.obj(v[0]).zcc;
    g.objects[v[2].0 as usize].def = cid("Ethereal Armor");
    g.objects[v[2].0 as usize].attached_to = Some((v[0], zcc));
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(whom(&l, v[0]), [1, 3]);
    assert_eq!(whom(&l, v[3]), [1, 2, 3]);
    // Seat 2's end step: each opponent loses 1, seat 2 gains 1.
    turn_of(&mut g, 5, 2);
    let before = life(&g);
    turn_of(&mut g, 6, 3);
    let after = life(&g);
    assert_eq!(
        after,
        [before[0] - 1, before[1] - 1, before[2] + 1, before[3] - 1]
    );
}

#[test]
fn rhonas_the_indomitable() {
    let (mut g, v) = table(2, &[(0, "Rhonas the Indomitable"), (0, BEAR), (1, BEAR)]);
    // The ability makes the Bears 4/2 with trample: now Rhonas can attack.
    act(&mut g, Action::Activate(v[0], 0));
    assert!(!object_targets(&g).contains(&v[0]));
    run(&mut g, pick(vec![obj(v[1])]));
    assert_eq!(g.power(v[1]), 4);
    assert!(g.keywords(v[1]).has(Keywords::TRAMPLE));
    let l = attacks_on(&mut g, 3, 0);
    assert!(can(&l, v[0]));

    let (mut g, v) = table(2, &[(0, "Rhonas the Indomitable"), (0, BEAR), (1, BEAR)]);
    let l = attacks_on(&mut g, 3, 0);
    assert!(!can(&l, v[0]) && can(&l, v[1]));
    act(&mut g, Action::FinishAttacks);
    attacks_on(&mut g, 4, 1);
    declare(&mut g, &[Action::Attack(v[2])]);
    let l = blocks_of(&mut g, 0);
    assert!(l.contains(&block(v[1], v[2])) && !l.contains(&block(v[0], v[2])));
}

#[test]
fn tiger_dillo() {
    let (mut g, v) = table(2, &[(0, "Tiger-Dillo"), (0, BEAR)]);
    assert!(!can(&attacks_on(&mut g, 3, 0), v[0]));
    let (mut g, v) = table(2, &[(0, "Tiger-Dillo"), (0, BIG)]);
    assert!(can(&attacks_on(&mut g, 3, 0), v[0]));
}

#[test]
fn technodrome() {
    let (mut g, v) = table(2, &[(0, "Technodrome"), (0, "Sol Ring"), (0, BEAR)]);
    let cards = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(v[0], 0, v[1]));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    assert_eq!(g.obj(v[1]).zone, Zone::Graveyard);
    assert_eq!(g.power(v[0]), 4);
    assert!(!can(&attacks_on(&mut g, 3, 0), v[0]));
    // Power 6: it can attack.
    act(&mut g, Action::FinishAttacks);
    g.objects[v[0].0 as usize].counters = 3;
    assert!(can(&attacks_on(&mut g, 5, 0), v[0]));
}

#[test]
fn the_lion_turtle() {
    for lessons in [2, 3] {
        let (mut g, v) = table(2, &[(0, BEAR)]);
        let c = cast_new(&mut g, "The Lion-Turtle", first);
        assert_eq!(g.players[0].life, 43);
        for _ in 0..lessons {
            graveyard(&mut g, 0, "Accumulate Wisdom");
        }
        act(&mut g, Action::PassPriority);
        let l = attacks_on(&mut g, 5, 0);
        assert!(can(&l, v[0]));
        assert_eq!(can(&l, c), lessons == 3);
    }
}

#[test]
fn pet_sehlat() {
    let (mut g, v) = table(2, &[(0, "Pet Sehlat"), (0, BEAR)]);
    let l = attacks_on(&mut g, 3, 0);
    assert!(!can(&l, v[0]) && can(&l, v[1]));
    act(&mut g, Action::Attack(v[1]));
    declare(&mut g, &[Action::Attack(v[0])]);
    assert_eq!(g.combat.as_ref().unwrap().attackers, [v[1], v[0]]);
}

#[test]
fn weathered_sentinels() {
    // Seat 2 attacks seat 0 on turn 5; on turn 7 the Sentinels can attack seat 2 and nobody else.
    let (mut g, v) = table(4, &[(0, "Weathered Sentinels"), (0, BEAR), (2, BEAR)]);
    assert!(!can(&attacks_on(&mut g, 3, 0), v[0]));
    act(&mut g, Action::FinishAttacks);
    attacks_on(&mut g, 5, 2);
    declare(&mut g, &[at(v[2], 0)]);
    let l = attacks_on(&mut g, 7, 0);
    assert_eq!(whom(&l, v[0]), [2]);
    assert_eq!(whom(&l, v[1]), [1, 2, 3]);
    declare(&mut g, &[at(v[0], 2)]);
    run(&mut g, first);
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (5, 8));
    assert!(g.keywords(v[0]).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn avatar_of_slaughter() {
    let (mut g, v) = table(2, &[(1, "Avatar of Slaughter"), (0, BEAR)]);
    assert!(g.keywords(v[1]).has(Keywords::DOUBLE_STRIKE));
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(l, [Action::Attack(v[1])]);
    declare(&mut g, &[Action::Attack(v[1])]);
    act(&mut g, Action::PassPriority);
    let l = attacks_on(&mut g, 4, 1);
    assert!(!l.contains(&Action::FinishAttacks));
}

#[test]
fn galactus_devourer_of_worlds() {
    let (mut g, v) = table(4, &[(0, "Galactus, Devourer of Worlds"), (3, "Sol Ring")]);
    g.players[2].life = 41;
    assert_eq!(attacks_on(&mut g, 3, 0), [at(v[0], 2)]);
    // Entering: exile target permanent.
    let mut g = multi(4);
    let ring = put(&mut g, 3, "Sol Ring");
    let c = hand(&mut g, 0, "Galactus, Devourer of Worlds");
    cast_with(&mut g, c, pick(vec![obj(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(g.obj(v[1]).zone, Zone::Battlefield);
}

#[test]
fn gideon_jura() {
    let (mut g, v) = table(4, &[(0, "Gideon Jura"), (2, BEAR), (1, BEAR)]);
    g.objects[v[0].0 as usize].loyalty = 6;
    let loyal = |n: usize| Action::Loyalty(v[0], n);
    // +2 at seat 2: on seat 2's next turn its creature has to attack Gideon; seat 1's doesn't.
    act(&mut g, loyal(0));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(v[0]).loyalty, 8);
    assert!(attacks_on(&mut g, 4, 1).contains(&Action::FinishAttacks));
    assert_eq!(attacks_on(&mut g, 5, 2), [Action::AttackPlaneswalker(v[1], v[0])]);
    declare(&mut g, &[Action::AttackPlaneswalker(v[1], v[0])]);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(v[0]).loyalty, 6);
    // -2: destroy target tapped creature.
    g.objects[v[1].0 as usize].tapped = true;
    act(&mut g, loyal(1));
    assert_eq!(object_targets(&g), [v[1]]);
    run(&mut g, pick(vec![obj(v[1])]));
    assert_eq!((g.obj(v[1]).zone, g.obj(v[0]).loyalty), (Zone::Graveyard, 4));
    // 0 next turn: a 6/6 that attacks, and damage to him is prevented.
    turn_of(&mut g, 11, 0);
    act(&mut g, loyal(2));
    settle(&mut g);
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (6, 6));
    assert!(g.types_of(v[0]).planeswalker);
    assert!(can(&attacks_on(&mut g, 11, 0), v[0]));
    declare(&mut g, &[at(v[0], 1)]);
    blocks_of(&mut g, 1);
    act(&mut g, block(v[2], v[0]));
    act(&mut g, Action::FinishBlocks);
    turn_of(&mut g, 12, 1);
    assert_eq!((g.obj(v[2]).zone, g.obj(v[0]).loyalty), (Zone::Graveyard, 4));
}

#[test]
fn kardur_doomscourge() {
    let (mut g, v) = table(4, &[(2, BEAR), (0, BEAR), (3, BIG)]);
    let k = cast_new(&mut g, "Kardur, Doomscourge", first);
    // Your own creatures don't have to attack.
    assert!(attacks_on(&mut g, 3, 0).contains(&Action::FinishAttacks));
    // Seat 2's has to attack someone else.
    let l = attacks_on(&mut g, 5, 2);
    assert_eq!(l, [at(v[0], 3), at(v[0], 1)]);
    declare(&mut g, &[at(v[0], 3)]);
    // It dies attacking: each of your opponents loses 1 and you gain 1.
    let before = life(&g);
    blocks_of(&mut g, 3);
    act(&mut g, block(v[2], v[0]));
    act(&mut g, Action::FinishBlocks);
    on_until(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(
        life(&g),
        [before[0] + 1, before[1] - 1, before[2] - 1, before[3] - 1]
    );
    // From your next turn on it's over.
    assert_eq!(g.obj(k).zone, Zone::Battlefield);
    on_until(&mut g, |g| {
        g.turn == 7 && g.pending == Pending::DeclareAttackers(0)
    });
    let l = attacks_on(&mut g, 10, 3);
    assert!(l.contains(&Action::FinishAttacks) && l.contains(&at(v[2], 0)));
}

#[test]
fn maximum_carnage() {
    let (mut g, v) = table(4, &[(0, BEAR), (2, BEAR)]);
    let saga = cast_new(&mut g, "Maximum Carnage", first);
    let l = attacks_on(&mut g, 3, 0);
    assert_eq!(l, [at(v[0], 1), at(v[0], 2), at(v[0], 3)]);
    declare(&mut g, &[at(v[0], 1)]);
    assert_eq!(whom(&attacks_on(&mut g, 5, 2), v[1]), [3, 1]);
    declare(&mut g, &[at(v[1], 3)]);
    // II adds {R}{R}{R}, III deals 5 to each opponent.
    turn_of(&mut g, 7, 0);
    assert_eq!(
        g.players[0].pool,
        vec![bolt_core::ManaSource::of(&[bolt_core::Color::Red]); 3]
    );
    let before = life(&g);
    turn_of(&mut g, 11, 0);
    settle(&mut g);
    assert_eq!(life(&g), [before[0], before[1] - 5, before[2] - 5, before[3] - 5]);
    assert_eq!(g.obj(saga).zone, Zone::Graveyard);
}

#[test]
fn possession_engine() {
    let (mut g, v) = table(4, &[(2, BIG), (0, BEAR)]);
    let c = cast_new(&mut g, "Possession Engine", pick(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).controller, 0);
    let l = attacks_on(&mut g, 7, 0);
    assert!(can(&l, v[1]) && !can(&l, v[0]));
    // The Engine leaves: the creature goes back, free to attack.
    act(&mut g, Action::FinishAttacks);
    g.objects[c.0 as usize].damage = 0;
    let kill = hand(&mut g, 0, "Disenchant");
    turn_of(&mut g, 11, 0);
    cast_with(&mut g, kill, pick(vec![obj(c)]));
    assert_eq!(g.obj(v[0]).controller, 2);
    assert!(can(&attacks_on(&mut g, 13, 2), v[0]));
}

#[test]
fn endbringer() {
    let (mut g, v) = table(
        4,
        &[(0, "Endbringer"), (2, BEAR), (0, "Sol Ring"), (0, "Sol Ring")],
    );
    activate(&mut g, v[0], 0, vec![Target::Player(2)]);
    assert_eq!(g.players[2].life, 39);
    assert!(g.obj(v[0]).tapped);
    // It untaps in seat 1's untap step, then stops seat 2's Bears during seat 2's turn.
    turn_of(&mut g, 4, 1);
    assert!(!g.obj(v[0]).tapped);
    on_until(&mut g, |g| {
        (g.turn, g.step, g.pending) == (5, Step::Main1, Pending::Priority(0))
    });
    activate(&mut g, v[0], 1, vec![obj(v[1])]);
    on_until(&mut g, |g| {
        assert_ne!(g.pending, Pending::DeclareAttackers(2));
        g.step == Step::Main2
    });
    // {C}{C}: draw a card.
    turn_of(&mut g, 7, 0);
    let cards = g.players[0].hand.len();
    activate(&mut g, v[0], 2, vec![]);
    assert_eq!(g.players[0].hand.len(), cards + 1);
}

// ---------------------------------------------------------------- blocking

#[test]
fn brave_the_sands() {
    let (mut g, v) = table(2, &[(0, BEAR), (0, BEAR), (1, "Brave the Sands"), (1, BIG)]);
    assert!(g.keywords(v[3]).has(Keywords::VIGILANCE));
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0]), Action::Attack(v[1])]);
    blocks_of(&mut g, 1);
    act(&mut g, block(v[3], v[0]));
    act(&mut g, block(v[3], v[1]));
    act(&mut g, Action::FinishBlocks);
    // CR 510.1d: its controller divides the 6 damage.
    on_until(&mut g, |g| g.pending == Pending::Decide(1));
    assert_eq!(g.legal_actions(), (0..=6).map(Action::Amount).collect::<Vec<_>>());
    act(&mut g, Action::Amount(6));
    on_until(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard);
    assert_eq!(g.obj(v[1]).zone, Zone::Battlefield);
}

#[test]
fn brutal_hordechief() {
    let (mut g, v) = table(4, &[(0, "Brutal Hordechief"), (0, BEAR), (2, BEAR), (1, BEAR)]);
    activate(&mut g, v[0], 0, vec![]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 1), at(v[1], 2)]);
    run(&mut g, first);
    // Each attacker's own defending player loses 1.
    assert_eq!(life(&g), [42, 39, 39, 40]);
    // Seat 0 declares both players' blocks, and each creature has to block.
    on_until(&mut g, |g| g.pending == Pending::DeclareBlockers(0));
    assert_eq!(g.legal_actions(), [block(v[3], v[0])]);
    act(&mut g, block(v[3], v[0]));
    act(&mut g, Action::FinishBlocks);
    assert_eq!(g.pending, Pending::DeclareBlockers(0));
    assert_eq!(g.legal_actions(), [block(v[2], v[1])]);
}

#[test]
fn treeshaker_chimera() {
    let (mut g, v) = table(2, &[(0, "Treeshaker Chimera"), (0, BEAR), (1, BIG), (1, BEAR)]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0]), Action::Attack(v[1])]);
    let l = blocks_of(&mut g, 1);
    assert!(!l.contains(&Action::FinishBlocks));
    act(&mut g, block(v[2], v[0]));
    act(&mut g, block(v[3], v[0]));
    let cards = g.players[0].hand.len();
    act(&mut g, Action::FinishBlocks);
    on_until(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(g.obj(v[0]).zone, Zone::Graveyard); // 8 damage on 5 toughness
    assert_eq!(g.players[0].hand.len(), cards + 3);
}

#[test]
fn tromokratis() {
    // Seat 2 has two creatures and seat 1 one: only seat 2's count.
    let (mut g, v) = table(4, &[(0, "Tromokratis"), (2, BEAR), (2, BEAR), (1, BEAR)]);
    assert!(g.keywords(v[0]).has(Keywords::HEXPROOF));
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[0], 2)]);
    assert!(!g.keywords(v[0]).has(Keywords::HEXPROOF));
    let l = blocks_of(&mut g, 2);
    assert!(l.contains(&Action::FinishBlocks));
    act(&mut g, block(v[1], v[0]));
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, block(v[2], v[0]));
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
}

#[test]
fn forgotten_creation() {
    let (mut g, v) = table(2, &[(0, "Forgotten Creation"), (1, BIG), (1, BEAR)]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0])]);
    let l = blocks_of(&mut g, 1);
    assert!(l.contains(&block(v[2], v[0])) && !l.contains(&block(v[1], v[0])));
    act(&mut g, Action::FinishBlocks);
    // Your upkeep: discard the hand, then draw that many.
    on_until(&mut g, |g| g.turn == 5 && g.pending == Pending::Decide(0));
    let old = g.players[0].hand.clone();
    assert!(!old.is_empty());
    act(&mut g, Action::Yes);
    settle(&mut g);
    assert!(old.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(g.players[0].hand.len(), old.len());
}

#[test]
fn behind_the_scenes() {
    let (mut g, v) = table(
        2,
        &[
            (0, "Behind the Scenes"),
            (0, BEAR),
            (1, BIG),
            (1, "Sundial, Dawn Tyrant"),
        ],
    );
    let l = |g: &mut Game| {
        attacks_on(g, 3, 0);
        declare(g, &[Action::Attack(v[1])]);
        blocks_of(g, 1)
    };
    activate(&mut g, v[0], 0, vec![]);
    assert_eq!((g.power(v[1]), g.toughness(v[1])), (3, 3));
    let l = l(&mut g);
    assert!(l.contains(&block(v[3], v[1])) && !l.contains(&block(v[2], v[1])));
}

#[test]
fn herald_of_hoofbeats() {
    let (mut g, v) = table(
        2,
        &[
            (0, "Herald of Hoofbeats"),
            (0, "Knight Exemplar"),
            (0, BEAR),
            (1, BIG),
        ],
    );
    attacks_on(&mut g, 3, 0);
    declare(
        &mut g,
        &[Action::Attack(v[0]), Action::Attack(v[1]), Action::Attack(v[2])],
    );
    assert_eq!(blocks_of(&mut g, 1), [block(v[3], v[2]), Action::FinishBlocks]);
}

/// One of `attacker`'s two possible blockers is used: the other can't join.
fn only_one_blocker(name: &str, attacker: &str) {
    let mut board = vec![(0, attacker), (1, BEAR), (1, BEAR)];
    if name != attacker {
        board.push((0, name));
    }
    let (mut g, v) = table(2, &board);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0])]);
    blocks_of(&mut g, 1);
    act(&mut g, block(v[1], v[0]));
    assert_eq!(
        g.legal_actions(),
        [Action::ResetBlocks, Action::FinishBlocks],
        "{name}"
    );
}

#[test]
fn challenger_troll() {
    only_one_blocker("Challenger Troll", BIG);
    only_one_blocker("Challenger Troll", "Challenger Troll");
    // Power 2: any number.
    let (mut g, v) = table(2, &[(0, "Challenger Troll"), (0, BEAR), (1, BEAR), (1, BEAR)]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[1])]);
    blocks_of(&mut g, 1);
    act(&mut g, block(v[2], v[1]));
    assert!(g.legal_actions().contains(&block(v[3], v[1])));
}

#[test]
fn flopsie_bumis_buddy() {
    let (mut g, v) = table(2, &[(0, BEAR), (1, BEAR)]);
    let c = cast_new(&mut g, "Flopsie, Bumi's Buddy", first);
    assert_eq!((g.power(v[0]), g.power(c), g.power(v[1])), (3, 5, 2));
    only_one_blocker("Flopsie, Bumi's Buddy", BIG);
}

#[test]
fn rocksteady_crash_courser() {
    only_one_blocker("Rocksteady, Crash Courser", "Rocksteady, Crash Courser");
    let mut g = game2();
    let c = hand(&mut g, 0, "Rocksteady, Crash Courser");
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) if *x == c))
        .expect("forestcycling");
    act(&mut g, a);
    run(&mut g, |g| {
        let l = g.legal_actions();
        let want = Action::Pick(forest);
        if l.contains(&want) {
            want
        } else {
            l[0]
        }
    });
    assert_eq!((g.obj(c).zone, g.obj(forest).zone), (Zone::Graveyard, Zone::Hand));
}

/// `a` attacks, and of a power 2 and a power 6 creature only the first can block it.
fn only_the_small_one_blocks(g: &mut Game, a: ObjId) {
    let small = put(g, 1, BEAR);
    let big = put(g, 1, BIG);
    attacks_on(g, 3, 0);
    declare(g, &[Action::Attack(a)]);
    assert_eq!(blocks_of(g, 1), [block(small, a), Action::FinishBlocks]);
    assert!(g.apply(block(big, a)).is_err());
}

#[test]
fn april_oneil_kunoichi_trainee() {
    let (mut g, v) = table(2, &[(0, "April O'Neil, Kunoichi Trainee")]);
    only_the_small_one_blocks(&mut g, v[0]);
    let mut g = game2();
    let c = hand(&mut g, 0, "April O'Neil, Kunoichi Trainee");
    act(&mut g, Action::Cast(c));
    on_until(&mut g, |g| matches!(g.pending, Pending::Decide(0))); // scry 2
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
}

#[test]
fn cheeky_house_mouse() {
    let (mut g, v) = table(2, &[(0, BEAR)]);
    let c = hand(&mut g, 0, "Cheeky House-Mouse // Squeak By");
    act(&mut g, Action::CastOmen(c));
    run(&mut g, pick(vec![obj(v[0])]));
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (3, 3));
    assert_eq!(g.obj(c).zone, Zone::Exile); // on an adventure (CR 715.4)
    only_the_small_one_blocks(&mut g, v[0]);
}

#[test]
fn brazen_borrower() {
    // Petty Theft at seat 2's permanent; then the creature, which blocks only fliers.
    let (mut g, v) = table(
        4,
        &[(2, "Sol Ring"), (0, "Sol Ring"), (2, BEAR), (2, "Serra Angel")],
    );
    let c = hand(&mut g, 0, "Brazen Borrower // Petty Theft");
    act(&mut g, Action::CastOmen(c));
    let l = object_targets(&g);
    assert!(l.contains(&v[0]) && !l.contains(&v[1]));
    run(&mut g, pick(vec![obj(v[0])]));
    assert_eq!((g.obj(v[0]).zone, g.obj(c).zone), (Zone::Hand, Zone::Exile));
    let b = put(&mut g, 0, "Brazen Borrower // Petty Theft");
    attacks_on(&mut g, 5, 2);
    declare(&mut g, &[at(v[2], 0), at(v[3], 0)]);
    assert_eq!(blocks_of(&mut g, 0), [block(b, v[3]), Action::FinishBlocks]);
}

#[test]
fn gingerbrute() {
    let (mut g, v) = table(2, &[(0, "Gingerbrute"), (1, BEAR), (1, "Goblin Smuggler")]);
    activate(&mut g, v[0], 0, vec![]);
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[0])]);
    assert_eq!(blocks_of(&mut g, 1), [block(v[2], v[0]), Action::FinishBlocks]);
    act(&mut g, Action::FinishBlocks);
    turn_of(&mut g, 5, 0);
    let before = g.players[0].life;
    activate(&mut g, v[0], 1, vec![]);
    assert_eq!(
        (g.players[0].life, g.obj(v[0]).zone),
        (before + 3, Zone::Graveyard)
    );
}

#[test]
fn june_bounty_hunter() {
    for draws in [1, 2] {
        let (mut g, v) = table(2, &[(0, "June, Bounty Hunter"), (0, BEAR), (1, BEAR)]);
        g.draws_this_turn[0] = draws;
        // The sacrifice is chosen as the ability is activated.
        act(&mut g, Action::ActivateWith(v[0], 0, v[1]));
        settle(&mut g);
        assert_eq!(g.obj(v[1]).zone, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1);
        attacks_on(&mut g, 3, 0);
        declare(&mut g, &[Action::Attack(v[0])]);
        if draws == 1 {
            assert!(blocks_of(&mut g, 1).contains(&block(v[2], v[0])));
        } else {
            on_until(&mut g, |g| {
                assert!(!matches!(g.pending, Pending::DeclareBlockers(_)));
                g.step == Step::Main2
            });
            assert_eq!(g.players[1].life, 38);
        }
    }
}

#[test]
fn wall_crawl() {
    let (mut g, v) = table(2, &[(0, BEAR), (1, BEAR), (1, "Wall of Omens")]);
    cast_new(&mut g, "Wall Crawl", first);
    let spider = tokens(&g, 0, "Spider")[0];
    assert_eq!(g.players[0].life, 41);
    assert_eq!((g.power(spider), g.toughness(spider)), (3, 2));
    assert_eq!(g.power(v[0]), 2);
    attacks_on(&mut g, 5, 0);
    declare(&mut g, &[Action::Attack(spider), Action::Attack(v[0])]);
    let l = blocks_of(&mut g, 1);
    assert!(l.contains(&block(v[1], spider)) && !l.contains(&block(v[2], spider)));
    assert!(l.contains(&block(v[2], v[0])));
}

#[test]
fn wrecking_ball_arm() {
    let (mut g, v) = table(
        2,
        &[
            (0, "Wrecking Ball Arm"),
            (0, BEAR),
            (0, "Yargle, Goliath of Otaria"),
            (1, BEAR),
            (1, BIG),
        ],
    );
    // {3}: legendary creatures only.
    act(&mut g, Action::Activate(v[0], 0));
    assert_eq!(object_targets(&g), [v[2]]);
    run(&mut g, pick(vec![obj(v[2])]));
    assert_eq!((g.power(v[2]), g.toughness(v[2])), (7, 7));
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[Action::Attack(v[2]), Action::Attack(v[1])]);
    let l = blocks_of(&mut g, 1);
    assert!(l.contains(&block(v[4], v[2])) && !l.contains(&block(v[3], v[2])));
    assert!(l.contains(&block(v[3], v[1])));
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

/// Live cards that change attacks, blocks or combat damage, with creatures to use them on.
const LIVE: [&[&str]; 5] = [
    &["Ghostly Prison", "Juggernaut", "Serra Angel", BEAR],
    &["Silent Arbiter", "Crawlspace", BIG, "Goblin Smuggler"],
    &[
        "Questing Beast",
        "Stormkeld Vanguard // Bear Down",
        "Wall of Omens",
        BEAR,
    ],
    &[
        "Archangel of Tithes",
        "Anzrag, the Quake-Mole",
        "Marisi, Breaker of the Coil",
        BEAR,
    ],
    &["Pathrazer of Ulamog", "Propaganda", "Jace Beleren", BEAR],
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
fn every_lane_w4_c_restrict_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_RESTRICT_SCRIPTED {
        supported(name);
    }
    // Parked:
    // Everybody Lives!: [needs:cost] "Players can't lose life" also stops paying life (CR 119.4b, 119.8): every
    // life cost and life payment would have to check it.
    // Master Warcraft: [needs:choice] another player chooses which creatures attack while the active player
    // chooses what each attacks and pays its costs.
    // Lovestruck Beast // Heart's Desire: [needs:token=1/1 white Human creature] the shared Human token has no
    // colour. The attack restriction is ready (W4cRestrictHolds::ControlOneOne).
    // Combat Calligrapher: [needs:other] the trigger "whenever a player attacks one of your opponents".
    // Cadric, Soul Kindler: [needs:copy] a trigger on a nontoken legendary permanent entering that makes a
    // hasty token copy, sacrificed at the next end step (its legend-rule line is in the lane's second part).
}

// ---------------------------------------------------------------- casting, drawing and the rest

/// Whether some action offered now casts `c`.
fn castable(g: &Game, c: ObjId) -> bool {
    g.legal_actions().into_iter().any(|a| {
        matches!(
            a,
            Action::Cast(x) | Action::CastKicked(x) | Action::CastFlashback(x) | Action::CastOmen(x) if x == c
        )
    })
}

/// Seat `p` has priority in the first main phase of turn `turn` (seat `q`'s).
fn priority_on(g: &mut Game, turn: u32, p: usize) {
    on_until(g, |g| {
        assert!(g.turn <= turn);
        g.turn == turn && g.step == Step::Main1 && g.pending == Pending::Priority(p)
    });
}

#[test]
fn spirit_of_the_labyrinth() {
    let (mut g, _) = table(4, &[(0, "Spirit of the Labyrinth")]);
    let before: Vec<usize> = (0..4).map(|p| g.players[p].hand.len()).collect();
    g.draws_this_turn = [0; MAX_SEATS];
    cast_new(&mut g, "Divination", first);
    assert_eq!(g.players[0].hand.len(), before[0] + 1);
    // Each player still draws for the turn.
    turn_of(&mut g, 5, 2);
    assert_eq!(g.players[2].hand.len(), before[2] + 1);
    let c = hand(&mut g, 2, "Opt");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[2].hand.len(), before[2] + 1);
}

#[test]
fn angelic_arbiter() {
    // Seat 2 casts a spell, so its creatures can't attack; on its next turn it attacks, so it can't
    // cast. Seat 0 isn't an opponent of its own Arbiter.
    let (mut g, v) = table(4, &[(0, "Angelic Arbiter"), (2, BEAR), (0, BEAR)]);
    let mine = hand(&mut g, 0, "Opt");
    attacks_on(&mut g, 3, 0);
    declare(&mut g, &[at(v[2], 1)]);
    on_until(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(castable(&g, mine));
    let c = hand(&mut g, 2, "Opt");
    let d = hand(&mut g, 2, "Opt");
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    on_until(&mut g, |g| {
        assert_ne!(g.pending, Pending::DeclareAttackers(2));
        g.turn == 6
    });
    attacks_on(&mut g, 9, 2);
    declare(&mut g, &[at(v[1], 3)]);
    on_until(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(2)
    });
    assert!(!castable(&g, d));
    on_until(&mut g, |g| g.turn == 10 && g.pending == Pending::Priority(2));
    assert!(castable(&g, d));
}

#[test]
fn exclusion_ritual() {
    let (mut g, v) = table(2, &[(1, BEAR), (1, "Forest")]);
    let ritual = hand(&mut g, 0, "Exclusion Ritual");
    act(&mut g, Action::Cast(ritual));
    on_until(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert!(!object_targets(&g).contains(&v[1]));
    run(&mut g, pick(vec![obj(v[0])]));
    assert_eq!(g.obj(v[0]).zone, Zone::Exile);
    let bear = hand(&mut g, 1, BEAR);
    let other = hand(&mut g, 1, "Sol Ring");
    turn_of(&mut g, 4, 1);
    assert!(!castable(&g, bear) && castable(&g, other));
    // The Ritual leaves: the name is free again.
    let kill = hand(&mut g, 1, "Disenchant");
    cast_with(&mut g, kill, pick(vec![obj(ritual)]));
    assert!(castable(&g, bear));
}

#[test]
fn kunoros_hound_of_athreos() {
    let (mut g, _) = table(2, &[(1, "Kunoros, Hound of Athreos")]);
    let dead = graveyard(&mut g, 0, BEAR);
    let flash = graveyard(&mut g, 0, "Think Twice");
    assert!(!castable(&g, flash));
    cast_new(&mut g, "Zombify", pick(vec![obj(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Graveyard);
    // Without Kunoros both work.
    let (mut g, _) = table(2, &[]);
    let dead = graveyard(&mut g, 0, BEAR);
    let flash = graveyard(&mut g, 0, "Think Twice");
    assert!(castable(&g, flash));
    cast_new(&mut g, "Zombify", pick(vec![obj(dead)]));
    assert_eq!(g.obj(dead).zone, Zone::Battlefield);
}

#[test]
fn vines_of_vastwood() {
    let (mut g, v) = table(4, &[(0, BEAR), (0, BEAR)]);
    let c = hand(&mut g, 0, "Vines of Vastwood");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, pick(vec![obj(v[0])]));
    assert_eq!((g.power(v[0]), g.toughness(v[0])), (6, 6));
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    let mine = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(mine));
    assert!(object_targets(&g).contains(&v[0]));
    run(&mut g, pick(vec![Target::Player(1)]));
    priority_on(&mut g, 3, 2);
    act(&mut g, Action::Cast(bolt));
    let l = object_targets(&g);
    assert!(!l.contains(&v[0]) && l.contains(&v[1]));
    run(&mut g, pick(vec![Target::Player(1)]));
    // This turn only, and unkicked it only protects.
    let bolt = hand(&mut g, 2, "Lightning Bolt");
    turn_of(&mut g, 5, 2);
    act(&mut g, Action::Cast(bolt));
    assert!(object_targets(&g).contains(&v[0]));
    let (mut g, v) = table(2, &[(0, BEAR)]);
    cast_new(&mut g, "Vines of Vastwood", pick(vec![obj(v[0])]));
    assert_eq!(g.power(v[0]), 2);
}

#[test]
fn mornsong_aria() {
    let (mut g, _) = table(4, &[(0, "Mornsong Aria")]);
    let want = g.add_card(2, cid("Sol Ring"), Zone::Library);
    let (cards, total) = (g.players[2].hand.len(), g.players[2].library.len());
    on_until(&mut g, |g| g.turn == 5 && g.pending == Pending::Decide(2));
    // Seat 2 lost 3 life, drew nothing, and finds its own card.
    assert_eq!(g.players[2].life, 37);
    assert_eq!(g.players[2].hand.len(), cards);
    act(&mut g, Action::Pick(want));
    assert_eq!(
        (g.obj(want).zone, g.players[2].library.len()),
        (Zone::Hand, total - 1)
    );
    assert_eq!((g.players[0].life, g.players[1].life), (40, 37));
    turn_of(&mut g, 5, 2);
    let me = g.players[2].hand.len();
    let c = hand(&mut g, 2, "Divination");
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[2].hand.len(), me);
}

#[test]
fn conquerors_flail() {
    let (mut g, v) = table(4, &[(0, "Conqueror's Flail"), (0, BEAR)]);
    let opt = hand(&mut g, 2, "Opt");
    let mine = hand(&mut g, 0, "Opt");
    priority_on(&mut g, 3, 2);
    assert!(castable(&g, opt)); // not attached yet
    turn_of(&mut g, 7, 0);
    activate(&mut g, v[0], 0, vec![obj(v[1])]);
    // Basic lands are colourless, so only the Bears' green counts.
    assert_eq!((g.power(v[1]), g.toughness(v[1])), (3, 3));
    assert!(castable(&g, mine));
    priority_on(&mut g, 7, 2);
    assert!(!castable(&g, opt));
    turn_of(&mut g, 9, 2);
    assert!(castable(&g, opt));
}
