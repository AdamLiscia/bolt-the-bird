//! Push 4 core, lane everyone: "each player" and "each opponent" in turn order (CR 101.4), and what players
//! who have left did this turn (CR 800.4), with live lane A cards (game/w3c_a.rs). Helpers copied from
//! tests/w3_c_a.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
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

/// Passes until attackers are declared, then attacks `q` with `attackers` and resolves the attack
/// triggers with `f`. Still in the declare attackers step.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &x in attackers {
        let a = if g.multi_combat {
            Action::AttackPlayer(x, q)
        } else {
            Action::Attack(x)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn to_main2(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2 && g.items.is_empty());
}

fn cast_x(g: &mut Game, card: ObjId, x: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, x));
    run(g, f);
}

/// Activates `id`'s ability `n`, answering with `f`, and resolves it.
fn activate(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn put_n(g: &mut Game, p: usize, name: &str, n: usize) -> Vec<ObjId> {
    (0..n).map(|_| put(g, p, name)).collect()
}

fn graveyard_n(g: &mut Game, p: usize, name: &str, n: usize) {
    for _ in 0..n {
        graveyard(g, p, name);
    }
}

fn hn(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.objects[x.0 as usize].counters
}

/// Casts `name` from player 0's hand with `f` answering; the card.
fn play(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

/// Every seat's life moved by this much from 40.
fn moved(g: &Game) -> Vec<i32> {
    life(g).into_iter().map(|l| l - 40).collect()
}

const SEAT2: Target = Target::Player(2);

/// Plays on to player 0's next turn, past its upkeep.
fn upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        g.turn == turn && matches!(g.step, Step::Draw | Step::Main1)
    });
    assert_eq!(g.active, 0);
}

/// Plays on to player 0's next turn: whether something is asked during its upkeep. Stops there, or at
/// its first main phase.
fn asked_in_upkeep(g: &mut Game) -> bool {
    let turn = g.turn + g.n_players() as u32;
    let asked = |g: &Game| g.step == Step::Upkeep && matches!(g.pending, Pending::Decide(_));
    advance(g, |g| g.turn == turn && (asked(g) || g.step == Step::Main1));
    asked(g)
}

fn end_step(g: &mut Game) {
    advance(g, |g| g.step == Step::End);
    settle(g);
}

fn begin_combat(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    while g.step != Step::BeginCombat {
        act(g, Action::PassPriority);
    }
    run(g, f);
}

/// Plays on to seat `q`'s turn `turn`, until player 0 has priority in its first main phase.
fn zero_acts_on(g: &mut Game, turn: u32, q: usize) {
    turn_of(g, turn, q);
    zero_acts(g);
}

fn zero_acts(g: &mut Game) {
    while g.pending != Pending::Priority(0) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// The players who lose life as player 0's `x` uses its first ability, in that order.
fn losers(g: &mut Game, x: ObjId) -> Vec<usize> {
    let mut events = act(g, Action::Activate(x, 0));
    while !g.items.is_empty() {
        events.extend(act(g, Action::PassPriority));
    }
    let lost = |e: &Event| match *e {
        Event::LifeLost { player, .. } => Some(player),
        _ => None,
    };
    events.iter().filter_map(lost).collect()
}

/// Four seats, `k` of each basic land. Deaths are recorded only in a game with a card that counts them.
fn deaths(k: usize) -> Game {
    let mut g = game_with(4, k);
    graveyard(&mut g, 0, "Spoils of Blood");
    g
}

/// The size of the Horror player 0 makes now with Spoils of Blood: the creatures that died this turn. A
/// 0/0 is put into the graveyard at once.
fn died(g: &mut Game) -> i32 {
    play(g, "Spoils of Blood", first);
    tokens(g, 0, "Horror").first().map_or(0, |&t| pt(g, t).0)
}

fn murder(g: &mut Game, x: ObjId) {
    play(g, "Murder", pick(vec![Target::Object(x)]));
    assert_eq!(zone(g, x), Zone::Graveyard);
}

/// A Grizzly Bears `owner` owns and `controller` controls.
fn lent(g: &mut Game, owner: usize, controller: usize) -> ObjId {
    let x = put(g, owner, "Grizzly Bears");
    g.objects[x.0 as usize].controller = controller;
    x
}

// ---- Turn order (CR 101.4) ----

#[test]
fn each_player_goes_in_turn_order_from_the_active_player() {
    for (n, want) in [(2, vec![1, 0]), (4, vec![1, 2, 3, 0])] {
        let mut g = game_n(n);
        let shepherd = put(&mut g, 0, "Shepherd of Rot");
        zero_acts_on(&mut g, 4, 1);
        assert_eq!(losers(&mut g, shepherd), want, "{n} seats");
    }
}

#[test]
fn each_player_on_your_own_turn_is_as_before() {
    for (n, want) in [(2, vec![0, 1]), (4, vec![0, 1, 2, 3])] {
        let mut g = game_n(n);
        let shepherd = put(&mut g, 0, "Shepherd of Rot");
        assert_eq!(losers(&mut g, shepherd), want, "{n} seats");
    }
}

#[test]
fn each_opponent_goes_in_turn_order_from_the_active_player() {
    let mut g = game_n(4);
    let pile = put(&mut g, 0, "Blight Pile");
    zero_acts_on(&mut g, 5, 2);
    assert_eq!(losers(&mut g, pile), vec![2, 3, 1]);
    let mut g = game_n(2);
    let pile = put(&mut g, 0, "Blight Pile");
    zero_acts_on(&mut g, 4, 1);
    assert_eq!(losers(&mut g, pile), vec![1]);
}

#[test]
fn an_active_player_who_left_is_skipped() {
    let mut g = game_n(4);
    let shepherd = put(&mut g, 0, "Shepherd of Rot");
    turn_of(&mut g, 4, 1);
    g.concede(1);
    zero_acts(&mut g);
    assert_eq!((g.turn, g.active), (4, 1), "still that turn");
    assert_eq!(losers(&mut g, shepherd), vec![2, 3, 0]);
}

// ---- What happened this turn, and players who have left (CR 800.4) ----

#[test]
fn a_creature_that_died_before_its_player_left_counts() {
    let mut g = deaths(5);
    let bear = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, bear);
    g.concede(2);
    assert_eq!(zone(&g, bear), Zone::Left);
    assert_eq!(died(&mut g), 1);
}

#[test]
fn a_creature_that_left_with_its_player_hasnt_died() {
    let mut g = deaths(5);
    // One that did die: the count finds that one alone.
    let dead = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, dead);
    put(&mut g, 0, "Blood Artist");
    let bear = put(&mut g, 2, "Grizzly Bears");
    let before = life(&g);
    g.concede(2);
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Left);
    assert_eq!(life(&g), before, "nothing died");
    assert!(g.players[2].graveyard.is_empty());
    assert_eq!(died(&mut g), 1);
}

#[test]
fn a_borrowed_creature_that_died_counts_whoever_leaves() {
    for gone in [1, 2] {
        let mut g = deaths(10);
        let (bear, own) = (lent(&mut g, 1, 2), put(&mut g, gone, "Grizzly Bears"));
        murder(&mut g, bear);
        murder(&mut g, own);
        g.concede(gone);
        let there = if gone == 1 { Zone::Left } else { Zone::Graveyard };
        assert_eq!(zone(&g, bear), there, "player {gone} left");
        assert_eq!(died(&mut g), 2, "player {gone} left");
    }
}

#[test]
fn a_borrowed_creature_doesnt_die_as_a_player_leaves() {
    // Its owner: it leaves with them. Its controller: it goes back to its owner.
    for (gone, there) in [(1, Zone::Left), (2, Zone::Battlefield)] {
        let mut g = deaths(5);
        // One that did die: the count finds that one alone.
        let dead = put(&mut g, gone, "Grizzly Bears");
        murder(&mut g, dead);
        let bear = lent(&mut g, 1, 2);
        g.concede(gone);
        assert_eq!(zone(&g, bear), there, "player {gone} left");
        assert_eq!(died(&mut g), 1, "player {gone} left");
    }
}

#[test]
fn the_other_counts_of_the_dead_agree() {
    let mut g = deaths(5);
    let bear = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, bear);
    g.concede(2);
    let immortal = play(&mut g, "Sautekh Immortal", first);
    assert_eq!(counters(&g, immortal), 1);

    let mut g = deaths(10);
    let (bear, other) = (put(&mut g, 2, "Grizzly Bears"), put(&mut g, 1, "Grizzly Bears"));
    murder(&mut g, bear);
    g.concede(2);
    let n = g.players[0].library.len();
    play(&mut g, "Deadly Embrace", pick(vec![Target::Object(other)]));
    assert_eq!(n - g.players[0].library.len(), 2);
}

/// The count sees that it died; nothing can reach the card. Live cards that return what died this turn
/// look in their controller's own graveyard.
#[test]
fn the_card_of_a_departed_player_cant_be_returned() {
    let mut g = deaths(10);
    let (mine, theirs) = (put(&mut g, 0, "Grizzly Bears"), lent(&mut g, 2, 0));
    let own = put(&mut g, 2, "Grizzly Bears");
    murder(&mut g, mine);
    murder(&mut g, theirs);
    murder(&mut g, own); // the one a count of only those still here would miss
    g.concede(2);
    assert_eq!(zone(&g, theirs), Zone::Left);
    let mut offered = Vec::new();
    play(&mut g, "Samwise the Stouthearted", |g| {
        offered.extend(object_targets(g));
        pick(vec![Target::Object(mine)])(g)
    });
    assert!(
        offered.contains(&mine) && !offered.contains(&theirs),
        "{offered:?}"
    );
    assert_eq!([zone(&g, mine), zone(&g, theirs)], [Zone::Hand, Zone::Left]);
    assert_eq!(died(&mut g), 3);
}

/// "Each opponent loses life equal to the life that player lost this turn. You gain life equal to the life
/// lost this way": who has left loses none now, so none of theirs is gained.
#[test]
fn gul_dukat_gains_nothing_for_a_departed_opponent() {
    let mut g = game_n(4);
    put(&mut g, 0, "Gul Dukat, Colonial Prefect");
    play(&mut g, "Lightning Bolt", pick(vec![SEAT2]));
    play(&mut g, "Lightning Bolt", pick(vec![Target::Player(3)]));
    g.concede(2);
    end_step(&mut g);
    let l = moved(&g);
    assert_eq!((l[0], l[1], l[3]), (3, 0, -6));
}
