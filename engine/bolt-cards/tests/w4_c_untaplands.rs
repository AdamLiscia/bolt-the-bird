//! Push 4 core, lane untaplands (game/w4c_untaplands.rs): "untap up to N lands". Helpers copied from
//! tests/w4_c_count4.rs.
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

const SEAT1: Target = Target::Player(1);

fn library(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

/// Answers `Action::Pick`/`Discard` of `want` when it's offered, targets of `targets` in that order of
/// preference, else the first legal action.
fn choose(targets: Vec<Target>, want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        assert!(!l.is_empty(), "{:?}", g.decision);
        let picks = want.iter().flat_map(|&c| [Action::Pick(c), Action::Discard(c)]);
        targets
            .iter()
            .map(|&t| Action::Target(t))
            .chain(picks)
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// The seven cards, and how many lands each untaps.
const CARDS: [(&str, u8); 7] = [
    ("Snap", 2),
    ("Frantic Search", 3),
    ("Treachery", 5),
    ("Rewind", 4),
    ("Peregrine Drake", 5),
    ("Cloud of Faeries", 2),
    ("Palinchron", 7),
];

/// Seat `p`'s lands named `name`.
fn lands(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    named(g, p, name)
}

fn tap(g: &mut Game, lands: &[ObjId]) {
    for &l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
}

fn is_tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn tapped(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && is_tapped(g, x))
        .collect()
}

/// How many more lands seat 0 may untap, if it's asked now.
fn asked(g: &Game) -> Option<u8> {
    match (&g.decision, g.pending) {
        (Some(Decision::UntapLandsUpTo { left, .. }), Pending::Decide(0)) => Some(*left),
        _ => None,
    }
}

/// Seat 0 casts `name` (at a creature or spell if it needs one); passes until it's asked about lands
/// or everything has resolved.
fn cast_until_asked(g: &mut Game, name: &str) {
    let bear = put(g, 1, "Grizzly Bears");
    let mut want = Target::Object(bear);
    if name == "Rewind" {
        let bolt = hand(g, 0, "Lightning Bolt");
        act(g, Action::Cast(bolt));
        act(g, Action::Target(Target::Player(1)));
        want = Target::Object(bolt);
    }
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    until_asked(g, want);
}

fn until_asked(g: &mut Game, want: Target) {
    let mut guard = 0;
    while asked(g).is_none() {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) => {
                let l = g.legal_actions();
                let t = Action::Target(want);
                if l.contains(&t) {
                    t
                } else {
                    l[0]
                }
            }
            _ if g.items.is_empty() && g.triggered.is_empty() => return,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

#[test]
fn each_card_untaps_the_lands_its_player_picks_anyones() {
    for n in [2, 4] {
        for (name, limit) in CARDS {
            let mut g = game_n(n);
            let theirs = lands(&g, n - 1, "Forest")[0];
            let other = lands(&g, n - 1, "Island")[0];
            tap(&mut g, &[theirs, other]);
            cast_until_asked(&mut g, name);
            assert_eq!(asked(&g), Some(limit), "{name}");
            let mine = tapped(&g, 0);
            let l = g.legal_actions();
            for &x in mine.iter().chain([&theirs, &other]) {
                assert!(l.contains(&Action::Pick(x)), "{name}");
            }
            act(&mut g, Action::Pick(theirs));
            assert_eq!(asked(&g), Some(limit - 1), "{name}");
            let last = *mine.last().unwrap();
            act(&mut g, Action::Pick(last));
            if limit > 2 {
                act(&mut g, Action::No);
            }
            assert_eq!(asked(&g), None, "{name}");
            settle(&mut g);
            assert!(!is_tapped(&g, theirs) && is_tapped(&g, other), "{name}");
            assert_eq!(tapped(&g, 0), mine[..mine.len() - 1], "{name}");
        }
    }
}

#[test]
fn no_more_than_its_number() {
    for (name, limit) in CARDS {
        let mut g = game_n(4);
        let all: Vec<ObjId> = tapped_all_basics(&mut g, 2);
        cast_until_asked(&mut g, name);
        for left in (1..=limit).rev() {
            assert_eq!(asked(&g), Some(left), "{name}");
            let pick = g.legal_actions().into_iter().find(|a| match *a {
                Action::Pick(x) => all.contains(&x),
                _ => false,
            });
            act(&mut g, pick.expect("another of seat 2's lands"));
        }
        assert_eq!(asked(&g), None, "{name}");
        assert_eq!(tapped(&g, 2).len(), all.len() - limit as usize, "{name}");
    }
}

/// Taps all lands of seat `p`.
fn tapped_all_basics(g: &mut Game, p: usize) -> Vec<ObjId> {
    let all: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    tap(g, &all);
    all
}

#[test]
fn yes_untaps_all_of_your_own_and_stops() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let theirs = lands(&g, n - 1, "Forest")[0];
        tap(&mut g, &[theirs]);
        cast_until_asked(&mut g, "Palinchron");
        assert_eq!(tapped(&g, 0).len(), 7);
        assert_eq!(g.legal_actions()[0], Action::Yes);
        act(&mut g, Action::Yes);
        assert_eq!(asked(&g), None);
        assert!(tapped(&g, 0).is_empty() && is_tapped(&g, theirs));
        // Not when they don't all fit.
        let mut g = game_n(n);
        let extra = lands(&g, 0, "Plains")[0];
        tap(&mut g, &[theirs, extra]);
        cast_until_asked(&mut g, "Palinchron");
        assert_eq!(tapped(&g, 0).len(), 8);
        assert!(!g.legal_actions().contains(&Action::Yes));
        // One of the seven spent on another player's land: the rest is one short again.
        act(&mut g, Action::Pick(extra));
        assert!(!g.legal_actions().contains(&Action::Yes), "seven left, six to go");
    }
}

/// Nobody else has a tapped land and all of yours untap: nothing is asked. With Mesmeric Orb each
/// one mills a card, so it is.
#[test]
fn it_asks_only_when_there_is_something_to_choose() {
    for n in [2, 4] {
        for name in ["Palinchron", "Rewind", "Peregrine Drake", "Cloud of Faeries"] {
            let mut g = game_n(n);
            cast_until_asked(&mut g, name);
            if name == "Rewind" {
                assert_eq!(asked(&g), Some(4), "five are tapped, with the Bolt's");
            } else {
                assert_eq!((asked(&g), tapped(&g, 0).len()), (None, 0), "{name}");
            }
        }
        let mut g = game_n(n);
        put(&mut g, n - 1, "Mesmeric Orb");
        cast_until_asked(&mut g, "Palinchron");
        assert_eq!(asked(&g), Some(7));
        act(&mut g, Action::No);
        assert_eq!(tapped(&g, 0).len(), 7);
        assert!(g.players[0].graveyard.is_empty());
    }
}

/// Seventy-five tapped lands of the others are fifteen choices: one of each player's basics.
#[test]
fn the_question_stays_short() {
    let mut g = game_n(4);
    for p in 1..4 {
        tapped_all_basics(&mut g, p);
    }
    let marked = lands(&g, 1, "Forest")[2];
    cast_until_asked(&mut g, "Palinchron");
    let l = g.legal_actions();
    assert_eq!(
        l.len(),
        1 + 7 + 3 * 5 + 1,
        "all of yours, each of them, theirs, no more"
    );
    // A land with something on it isn't like the others.
    g.objects[marked.0 as usize].stun = 1;
    let l = g.legal_actions();
    assert_eq!(l.len(), 1 + 7 + 3 * 5 + 1 + 1);
    assert!(l.contains(&Action::Pick(marked)));
}

/// Deadeye Navigator and Palinchron at 4 seats, the others' lands tapped: one answer about lands each
/// time round.
#[test]
fn a_palinchron_loop_is_one_answer_each_time() {
    let mut g = game_n(4);
    for p in 1..4 {
        tapped_all_basics(&mut g, p);
    }
    put(&mut g, 0, "Deadeye Navigator");
    let palinchron = play(&mut g, "Palinchron", yes_or_first);
    assert!(tapped(&g, 0).is_empty());
    for _ in 0..30 {
        let mut questions = 0;
        activate(&mut g, palinchron, 1, |g| {
            questions += u32::from(asked(g).is_some());
            yes_or_first(g)
        });
        assert_eq!(questions, 1);
        assert_eq!(zone(&g, palinchron), Zone::Battlefield);
        assert!(tapped(&g, 0).is_empty(), "the two lands it cost too");
    }
    assert_eq!(tapped(&g, 1).len(), 25);
}

#[test]
fn leaving_the_game_at_the_question_ends_it() {
    let mut g = game_n(4);
    let theirs = lands(&g, 2, "Forest")[0];
    tap(&mut g, &[theirs]);
    cast_until_asked(&mut g, "Palinchron");
    assert_eq!(asked(&g), Some(7));
    g.concede(0);
    settle(&mut g);
    assert!(!g.is_over() && g.decision.is_none());
    assert!(is_tapped(&g, theirs));
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

/// CR 122.1d: a land with stun counters loses one instead of untapping. It's one of the lands chosen,
/// and isn't chosen again.
#[test]
fn a_stunned_land_loses_one_stun_counter_and_is_not_offered_again() {
    for n in [2, 4] {
        for (name, limit) in CARDS {
            let mut g = game_n(n);
            let theirs = lands(&g, n - 1, "Forest")[0];
            tap(&mut g, &[theirs]);
            g.objects[theirs.0 as usize].stun = 2;
            cast_until_asked(&mut g, name);
            let mine = tapped(&g, 0)[0];
            g.objects[mine.0 as usize].stun = 2;
            let stun = |g: &Game, x: ObjId| (g.objects[x.0 as usize].stun, is_tapped(g, x));
            act(&mut g, Action::Pick(mine));
            assert_eq!(
                (stun(&g, mine), asked(&g)),
                ((1, true), Some(limit - 1)),
                "{name}"
            );
            assert!(!g.legal_actions().contains(&Action::Pick(mine)), "{name}");
            act(&mut g, Action::Pick(theirs));
            assert_eq!(stun(&g, theirs), (1, true), "{name}");
            if limit > 2 {
                let l = g.legal_actions();
                for x in [mine, theirs] {
                    assert!(!l.contains(&Action::Pick(x)), "{name}");
                }
                act(&mut g, Action::No);
            }
            assert_eq!((asked(&g), stun(&g, mine)), (None, (1, true)), "{name}");
        }
    }
}

#[test]
fn yes_after_a_stunned_land_is_the_others() {
    let mut g = game_n(4);
    let theirs = lands(&g, 3, "Forest")[0];
    tap(&mut g, &[theirs]);
    cast_until_asked(&mut g, "Palinchron");
    let mine = tapped(&g, 0)[0];
    g.objects[mine.0 as usize].stun = 2;
    act(&mut g, Action::Pick(mine));
    assert_eq!(asked(&g), Some(6), "the six others");
    act(&mut g, Action::Yes);
    assert_eq!((asked(&g), tapped(&g, 0)), (None, vec![mine]));
    assert_eq!(g.objects[mine.0 as usize].stun, 1);
}
