//! Cards push 4, core lane gaps4. Scripts in src/scripts/w4_c_gaps4.rs, engine piece in
//! bolt-core/src/game/w4c_gaps4.rs. Helpers copied from tests/w4_c_eachpick.rs.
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
    Action, CommanderOptions, Decision, Game, Keywords, LpPbWhy, ObjId, Pending, Step, Target, W4cGaps4Ask,
    Zone,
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
    game_seed(n, k, 7)
}

/// `game_with`, with this seed.
fn game_seed(n: usize, k: usize, seed: u64) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, seed, 0);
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

/// Takes each of `want` that is offered, in order, then stops choosing.
fn only(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&x| Action::Target(Target::Object(x)))
            .find(|a| l.contains(a))
            .unwrap_or_else(|| if l.contains(&Action::No) { Action::No } else { l[0] })
    }
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

/// `answer` when it's legal, else what `f` says.
fn or_else(answer: Action, f: impl Fn(&Game) -> Action) -> impl FnMut(&Game) -> Action {
    move |g: &Game| if can(g, answer) { answer } else { f(g) }
}

/// Seat 0 controls `c`, which seat `p` owns.
fn stolen(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].controller = 0;
    c
}

/// Seat 0's creatures attack seat `q`; what triggers on that resolves, answered by `f`.
fn attack(g: &mut Game, who: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

/// The rest of combat with these blocks (blocker, attacker), to the second main phase.
fn to_main2(g: &mut Game, blocks: &[(ObjId, ObjId)], mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 || !matches!(g.pending, Pending::Priority(_)) || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 1000, "stuck at {:?} {:?}", g.pending, g.step);
        let block = blocks
            .iter()
            .map(|&(blocker, attacker)| Action::Block { blocker, attacker })
            .find(|&a| can(g, a));
        let a = match g.pending {
            Pending::DeclareBlockers(_) => block.unwrap_or(Action::FinishBlocks),
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Everyone passes until seat `q` has priority, in the same step.
fn priority_to(g: &mut Game, q: usize) {
    let step = g.step;
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
        assert_eq!(g.step, step, "seat {q} never had priority");
    }
}

fn untap(g: &mut Game, c: ObjId) {
    g.objects[c.0 as usize].tapped = false;
}

fn tap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.def_of(x).types.land).collect();
    for x in lands {
        g.objects[x.0 as usize].tapped = true;
    }
}

fn murder(g: &mut Game, c: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, only(vec![c]));
}

/// The player asked now, if a decision is waiting.
fn asked(g: &Game) -> Option<usize> {
    match g.pending {
        Pending::Decide(q) => Some(q),
        _ => None,
    }
}

/// Picks what's listed for the player asked, in order; else the first legal answer. Notes who was
/// asked.
fn picks<'a>(want: &'a [ObjId], order: &'a mut Vec<usize>) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = want.iter().map(|&c| Action::Pick(c)).find(|a| l.contains(a));
        if let (Some(q), Some(_)) = (asked(g), a) {
            order.push(q);
        }
        a.unwrap_or(l[0])
    }
}

/// The creatures seat `p` controls.
fn creatures(g: &Game, p: usize) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).types.creature).collect()
}

/// Seat 0's next upkeep, with its trigger waiting to resolve.
fn next_upkeep(g: &mut Game) {
    let turn = g.turn + g.n_players() as u32;
    advance(g, |g| {
        (g.turn, g.step) == (turn, Step::Upkeep) && !g.items.is_empty()
    });
}

fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn all_seats(n: usize) -> Vec<usize> {
    (0..n).collect()
}

/// This lane's question, if one is waiting.
fn question(g: &Game) -> Option<W4cGaps4Ask> {
    match g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cGaps4Pick(k),
            ..
        }) => Some(k),
        _ => None,
    }
}

/// The objects offered by a question.
fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes, and answers anything else with `f`, until this lane asks `ask`.
fn until_asked(g: &mut Game, ask: W4cGaps4Ask, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while question(g) != Some(ask) {
        guard += 1;
        assert!(
            guard < 200,
            "never asked {ask:?}: {:?} {:?}",
            g.pending,
            g.decision
        );
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Everyone passes until `c` is in zone `to`; the rest of the stack stays.
fn pass_until_in(g: &mut Game, c: ObjId, to: Zone) {
    let mut guard = 0;
    while zone(g, c) != to {
        guard += 1;
        assert!(guard < 50, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

/// Seat `q` controls `c`, which seat `p` owns.
fn lent(g: &mut Game, p: usize, q: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].controller = q;
    c
}

#[test]
fn every_lane_gaps4_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_GAPS4_SCRIPTED {
        supported(name);
    }
}

// ---------------------------------------------------------------- Eye of Doom
//
// Known limit: proliferate (CR 701.34a) doesn't see doom counters, nor does anything else that counts
// or moves counters. They are kept in the lane's state, as Oblivion Stone's fate counters are. Lane
// bugs2's `Object::kind_counters` (4c6be501) don't fit: that's one number for the kind of counter the
// permanent's own card uses (a doom counter on an artifact with charge counters would be a charge counter), and
// merging that lane conflicts in five files. Doom needs a kind of its own in `Game::counter_kinds_on`.

#[test]
fn eye_of_doom_dooms_what_each_player_chooses_and_destroys_it_all() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let colossus = put(&mut g, n - 1, "Darksteel Colossus");
        let eye = hand(&mut g, 0, "Eye of Doom");
        let mut order = Vec::new();
        cast_with(&mut g, eye, |g| {
            let q = asked(g).expect("asked");
            assert_eq!(question(g), Some(W4cGaps4Ask::Doom));
            assert_eq!(offered(g).len(), n + 2, "every nonland permanent, no land");
            order.push(q);
            // Two players may choose the same one; the last seat chooses its indestructible one.
            Action::Pick(if q == n - 1 { colossus } else { bears[1] })
        });
        assert_eq!(order, all_seats(n));
        let doomed: Vec<ObjId> = g
            .battlefield
            .iter()
            .copied()
            .filter(|&x| g.w4c_gaps4_doomed(x))
            .collect();
        assert_eq!(doomed.len(), 2);
        assert!(doomed.contains(&bears[1]) && doomed.contains(&colossus));

        act(&mut g, Action::Activate(eye, 0));
        assert_eq!(zone(&g, eye), Zone::Graveyard, "sacrificed as a cost");
        settle(&mut g);
        for p in 0..n {
            let want = if p == 1 {
                Zone::Graveyard
            } else {
                Zone::Battlefield
            };
            assert_eq!(zone(&g, bears[p]), want, "seat {p}'s Bears");
        }
        assert_eq!(zone(&g, colossus), Zone::Battlefield, "indestructible");
    }
}

#[test]
fn eye_of_doom_forgets_a_permanent_that_left_and_came_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let bear = put(&mut g, q, "Grizzly Bears");
        let stays = put(&mut g, q, "Grizzly Bears");
        let eye = hand(&mut g, 0, "Eye of Doom");
        cast_with(&mut g, eye, |g| {
            Action::Pick(if asked(g) == Some(0) { stays } else { bear })
        });
        assert!(g.w4c_gaps4_doomed(bear) && g.w4c_gaps4_doomed(stays));
        let back = hand(&mut g, 0, "Unsummon");
        cast_with(&mut g, back, only(vec![bear]));
        assert_eq!(zone(&g, bear), Zone::Hand);
        assert!(!g.w4c_gaps4_doomed(bear));
        let turn = g.turn + q as u32;
        turn_of(&mut g, turn, q);
        cast_with(&mut g, bear, first);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
        assert!(!g.w4c_gaps4_doomed(bear), "a new object (CR 400.7)");
        priority_to(&mut g, 0);
        act(&mut g, Action::Activate(eye, 0));
        settle(&mut g);
        assert_eq!(zone(&g, stays), Zone::Graveyard);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
    }
}

/// "Each player chooses ... and puts a doom counter on it": the player who chose puts the counter.
#[test]
fn eye_of_doom_counters_are_put_by_the_player_who_chose() {
    for n in [2, 4] {
        let q = n / 2;
        for own in [true, false] {
            let mut g = multi(n);
            let bears = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears")];
            put(&mut g, 0, "Mikey & Leo, Chaos & Order");
            put(&mut g, q, "Mikey & Leo, Chaos & Order");
            let eye = hand(&mut g, 0, "Eye of Doom");
            let before = [g.players[0].hand.len() - 1, g.players[q].hand.len()];
            // Only seat `q` chooses a creature: its own, or seat 0's.
            let pick = if own { bears[1] } else { bears[0] };
            cast_with(&mut g, eye, |g| match question(g) {
                Some(W4cGaps4Ask::Doom) => Action::Pick(if asked(g) == Some(q) { pick } else { eye }),
                _ => first(g),
            });
            assert!(g.w4c_gaps4_doomed(pick));
            let drawn = [
                g.players[0].hand.len() - before[0],
                g.players[q].hand.len() - before[1],
            ];
            // "Whenever you put a counter on a creature you control, draw a card."
            assert_eq!(drawn, [0, usize::from(own)], "{n} seats, its own creature: {own}");
        }
    }
}

#[test]
fn eye_of_doom_cant_doom_what_cant_have_counters() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let bind = hand(&mut g, 0, "Blossombind");
        cast_with(&mut g, bind, only(vec![bear]));
        assert_eq!(zone(&g, bind), Zone::Battlefield);
        let eye = hand(&mut g, 0, "Eye of Doom");
        cast_with(&mut g, eye, |g| match question(g) {
            Some(W4cGaps4Ask::Doom) => Action::Pick(bear),
            _ => first(g),
        });
        assert!(!g.w4c_gaps4_doomed(bear), "it can't have counters put on it");
        act(&mut g, Action::Activate(eye, 0));
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Battlefield);
    }
}

#[test]
fn eye_of_doom_counters_are_doubled_and_halved() {
    for n in [2, 4] {
        let q = n / 2;
        // Doubling Season: two on a permanent seat 0 controls, whoever puts them.
        let mut g = multi(n);
        put(&mut g, 0, "Doubling Season");
        put(&mut g, q, "All Will Be One");
        let eye = hand(&mut g, 0, "Eye of Doom");
        let before = life(&g);
        let mut burns = 0;
        cast_with(&mut g, eye, |g| match question(g) {
            Some(W4cGaps4Ask::Doom) => Action::Pick(eye),
            _ => {
                assert_eq!(g.pending, Pending::ChooseTarget(q));
                burns += 1;
                Action::Target(Target::Player(0))
            }
        });
        assert_eq!(burns, 1, "only for the counters seat {q} put");
        assert_eq!(life(&g)[0], before[0] - 2, "that much damage");

        // Vorinclex, Monstrous Raider: half of one, rounded down, for seat 0's opponents.
        let mut g = multi(n);
        put(&mut g, 0, "Vorinclex, Monstrous Raider");
        let bear = put(&mut g, q, "Grizzly Bears");
        let eye = hand(&mut g, 0, "Eye of Doom");
        cast_with(&mut g, eye, |g| match question(g) {
            Some(W4cGaps4Ask::Doom) => Action::Pick(if asked(g) == Some(0) { eye } else { bear }),
            _ => first(g),
        });
        assert!(g.w4c_gaps4_doomed(eye), "seat 0's own is doubled");
        assert!(!g.w4c_gaps4_doomed(bear), "nothing is left of an opponent's one");
    }
}

#[test]
fn eye_of_doom_goes_on_when_a_player_leaves_before_choosing() {
    let mut g = multi(4);
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let eye = hand(&mut g, 0, "Eye of Doom");
    act(&mut g, Action::Cast(eye));
    let mut order = Vec::new();
    let mut guard = 0;
    while order.len() < 4 {
        guard += 1;
        assert!(guard < 100, "stuck at {:?}", g.pending);
        match asked(&g) {
            Some(2) => {
                order.push(2);
                g.concede(2);
            }
            Some(q) => {
                order.push(q);
                act(&mut g, Action::Pick(bears[q]));
            }
            None => act(&mut g, Action::PassPriority),
        }
    }
    settle(&mut g);
    assert_eq!(order, [0, 1, 2, 3]);
    for q in [0, 1, 3] {
        assert!(g.w4c_gaps4_doomed(bears[q]), "seat {q}'s choice");
    }
}

// ---------------------------------------------------------------- Magus of the Abyss

#[test]
fn magus_of_the_abyss_lets_the_active_player_choose_among_theirs() {
    for n in [2, 4] {
        let q = n / 2; // seat 1 of two, seat 2 of four
        let mut g = multi(n);
        put(&mut g, 0, "Magus of the Abyss");
        put(&mut g, 0, "Grizzly Bears");
        let bears = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears")];
        let memnite = put(&mut g, q, "Memnite");
        advance(&mut g, |g| g.active == q && g.pending == Pending::ChooseTarget(q));
        assert_eq!(g.step, Step::Upkeep);
        let offered = object_targets(&g);
        assert_eq!(offered.len(), 2, "no artifact creature, nobody else's");
        assert!(offered.contains(&bears[0]) && offered.contains(&bears[1]));
        act(&mut g, Action::Target(Target::Object(bears[1])));
        settle(&mut g);
        assert_eq!(zone(&g, bears[0]), Zone::Battlefield);
        assert_eq!(zone(&g, bears[1]), Zone::Graveyard);
        assert_eq!(zone(&g, memnite), Zone::Battlefield);
    }
}

#[test]
fn magus_of_the_abyss_takes_its_own_controllers_creature_too() {
    for n in [2, 4] {
        let mut g = multi(n);
        let magus = put(&mut g, 0, "Magus of the Abyss");
        for q in 1..n {
            put(&mut g, q, "Memnite"); // an artifact creature: no target in that player's upkeep
        }
        advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
        assert_eq!((g.active, g.pending), (0, Pending::ChooseTarget(0)));
        assert_eq!(object_targets(&g), [magus]);
        settle(&mut g);
        assert_eq!(zone(&g, magus), Zone::Graveyard);
    }
}

#[test]
fn magus_of_the_abyss_ignores_regeneration() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = multi(n);
        put(&mut g, 0, "Magus of the Abyss");
        let magmarch = put(&mut g, q, "Exterminator Magmarch");
        // An artifact creature isn't a target; as seat q's only other creature the Bears are.
        let bear = put(&mut g, q, "Grizzly Bears");
        advance(&mut g, |g| g.active == q && g.pending == Pending::ChooseTarget(q));
        assert_eq!(object_targets(&g), [bear]);
        let turn = g.turn;
        g.objects[bear.0 as usize].regen_shields = (turn, 1);
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert_eq!(zone(&g, magmarch), Zone::Battlefield);
    }
}

/// The only creature the active player could choose belongs to a player who leaves: the ability is
/// removed (CR 603.3d), and the game goes on.
#[test]
fn magus_of_the_abyss_goes_on_when_the_only_target_leaves_with_its_owner() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Abyss");
    let bear = lent(&mut g, 3, 2, "Grizzly Bears");
    advance(&mut g, |g| g.active == 2 && g.pending == Pending::ChooseTarget(2));
    assert_eq!(object_targets(&g), [bear]);
    g.concede(3);
    assert_eq!(g.pending, Pending::Priority(2));
    assert!(g.items.is_empty());
    let turn = g.turn;
    turn_of(&mut g, turn, 2);
    assert_eq!(zone(&g, magus), Zone::Battlefield);
}

// ---------------------------------------------------------------- Whims of the Fates

#[test]
fn whims_of_the_fates_takes_one_whole_pile_of_each_player() {
    for n in [2, 4] {
        let mut g = game_with(n, 2); // ten lands each
        for p in 0..n {
            put(&mut g, p, "Grizzly Bears");
        }
        let before: Vec<Vec<ObjId>> = (0..n).map(|p| g.permanents(p).collect()).collect();
        let whims = hand(&mut g, 0, "Whims of the Fates");
        let mut piles: Vec<[Vec<ObjId>; 3]> = vec![Default::default(); n];
        let mut order = Vec::new();
        cast_with(&mut g, whims, |g| {
            let (q, k) = (asked(g).expect("asked"), question(g));
            let Some(W4cGaps4Ask::Pile(x)) = k else {
                panic!("{k:?}")
            };
            assert_eq!(g.obj(x).controller, q);
            if order.last() != Some(&q) {
                order.push(q);
                // The first one is in a pile already, and one empty pile is like another.
                assert_eq!(g.legal_actions(), [Action::Mode(0), Action::Mode(1)]);
            }
            let l = g.legal_actions();
            let done: usize = piles[q].iter().map(Vec::len).sum();
            let k = ((done + 1) % 3).min(l.len() - 1);
            piles[q][k].push(x);
            Action::Mode(k as u8)
        });
        assert_eq!(order, all_seats(n));
        for p in 0..n {
            let asked: usize = piles[p].iter().map(Vec::len).sum();
            assert_eq!(asked, before[p].len() - 1, "every one but the first is asked for");
            let first = before[p]
                .iter()
                .find(|x| !piles[p].iter().any(|v| v.contains(x)))
                .expect("not asked");
            piles[p][0].push(*first);
            let gone = |v: &Vec<ObjId>| v.iter().filter(|&&x| zone(&g, x) == Zone::Graveyard).count();
            let whole = piles[p].iter().filter(|v| gone(v) == v.len()).count();
            let kept = piles[p].iter().filter(|v| gone(v) == 0).count();
            assert_eq!((whole, kept), (1, 2), "seat {p}: one pile, all of it");
        }
    }
}

#[test]
fn whims_of_the_fates_can_leave_piles_empty() {
    for n in [2, 4] {
        // Everything in one pile: all of it or nothing, and over many games both happen.
        let (mut all, mut nothing) = (0, 0);
        for seed in 0..12 {
            let mut g = game_seed(n, 2, seed);
            let before: Vec<usize> = (0..n).map(|p| g.permanents(p).count()).collect();
            let whims = hand(&mut g, 0, "Whims of the Fates");
            cast_with(&mut g, whims, first);
            for p in 0..n {
                match g.permanents(p).count() {
                    0 => all += 1,
                    left => {
                        assert_eq!(left, before[p], "seat {p} kept a part");
                        nothing += 1;
                    }
                }
            }
        }
        assert!(all > 0 && nothing > 0, "{n} seats: {all} gone, {nothing} kept");
    }
}

/// Four seats, seat 0 with the lands for Whims of the Fates and a Mayhem Devil, seat 2 with two
/// Bears; seat `who` leaves when seat 2 is asked for its first pile. Each player puts everything
/// into one pile. `f` sees the player asked at each question. Returns the game and how often the
/// Devil triggered.
fn whims_with_a_leaver(
    seed: u64,
    who: usize,
    setup: impl Fn(&mut Game),
    mut f: impl FnMut(usize),
) -> (Game, usize) {
    let mut g = game_seed(4, 0, seed);
    for _ in 0..6 {
        put(&mut g, 0, "Mountain");
    }
    put(&mut g, 0, "Mayhem Devil");
    for _ in 0..2 {
        put(&mut g, 2, "Grizzly Bears");
    }
    setup(&mut g);
    let whims = hand(&mut g, 0, "Whims of the Fates");
    act(&mut g, Action::Cast(whims));
    let (mut left, mut triggers, mut guard) = (false, 0, 0);
    while zone(&g, whims) == Zone::Stack || !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_))
    {
        guard += 1;
        assert!(guard < 300, "stuck at {:?} {:?}", g.pending, g.decision);
        if let (Some(W4cGaps4Ask::Pile(_)), Some(q)) = (question(&g), asked(&g)) {
            if q == 2 && !left {
                left = true;
                g.concede(who);
                continue;
            }
            f(q);
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::ChooseTarget(_) => {
                triggers += 1;
                Action::Target(Target::Player(0))
            }
            _ => first(&g),
        };
        act(&mut g, a);
    }
    assert!(left, "seat 2 was asked");
    (g, triggers)
}

#[test]
fn whims_of_the_fates_doesnt_sacrifice_what_left_with_its_owner() {
    let mut seen = 0;
    for seed in 0..40 {
        let setup = |g: &mut Game| {
            lent(g, 3, 1, "Grizzly Bears");
            put(g, 1, "Serra Angel");
        };
        let (g, triggers) = whims_with_a_leaver(seed, 3, setup, |_| {});
        if named(&g, 0, "Mayhem Devil").is_empty() {
            continue; // sacrificed too
        }
        // Seat 1's pile has only the Angel now, seat 2's its two Bears.
        let kept = [creatures(&g, 1).len(), creatures(&g, 2).len()];
        assert!(kept[0] < 2 && (kept[1] == 0 || kept[1] == 2), "{kept:?}");
        assert_eq!(
            triggers,
            3 - kept[0] - kept[1],
            "one for each permanent sacrificed"
        );
        seen += usize::from(kept[0] == 0);
    }
    assert!(seen > 0, "seat 1 never lost its pile while the Devil was there");
}

#[test]
fn whims_of_the_fates_asks_for_what_came_back_to_its_owner() {
    // Seat 1 controls seat 3's Bears, puts it into a pile and leaves: seat 3 controls it now, and
    // "each player separates all permanents they control".
    let setup = |g: &mut Game| {
        lent(g, 3, 1, "Grizzly Bears");
        put(g, 1, "Serra Angel");
        put(g, 3, "Sol Ring");
    };
    let mut asked = Vec::new();
    let (g, _) = whims_with_a_leaver(7, 1, setup, |q| asked.push(q));
    let third = asked.iter().filter(|&&q| q == 3).count();
    assert_eq!(third, 1, "seat 3 is asked for one of its two: {asked:?}");
    let left = g.permanents(3).count();
    assert!(left == 0 || left == 2, "one pile, all of it or nothing: {left}");
}

// ---------------------------------------------------------------- Magus of the Arena

#[test]
fn magus_of_the_arena_fights_a_creature_an_opponent_chooses() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = multi(n);
        let magus = put(&mut g, 0, "Magus of the Arena");
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let angel = put(&mut g, q, "Serra Angel");
        let bear = put(&mut g, q, "Grizzly Bears");
        if n == 4 {
            put(&mut g, 3, "Grizzly Bears"); // seat 1 has no creature: it can't be chosen
        }
        act(&mut g, Action::Activate(magus, 0));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        act(&mut g, Action::Target(Target::Object(mine)));
        if n == 4 {
            assert_eq!(asked(&g), Some(0));
            assert_eq!(question(&g), Some(W4cGaps4Ask::ChoosingOpponent));
            let who = [Action::ChoosePlayer(2), Action::ChoosePlayer(3)];
            assert_eq!(g.legal_actions(), who);
            act(&mut g, Action::ChoosePlayer(2));
        }
        assert_eq!(g.pending, Pending::ChooseTarget(q), "that opponent chooses");
        let offered = object_targets(&g);
        assert!(offered.len() == 2 && offered.contains(&angel) && offered.contains(&bear));
        assert!(!g.obj(magus).tapped, "costs come after the targets");
        act(&mut g, Action::Target(Target::Object(angel)));
        assert!(g.obj(magus).tapped);
        assert_eq!(g.pending, Pending::Priority(0));
        settle(&mut g);
        assert!(g.obj(mine).tapped);
        assert_eq!(zone(&g, angel), Zone::Graveyard, "6 damage");
        assert_eq!(zone(&g, mine), Zone::Battlefield, "4 damage to a 6/6");
        assert_eq!(zone(&g, bear), Zone::Battlefield);
    }
}

#[test]
fn magus_of_the_arena_without_a_second_creature_only_taps() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let magus = put(&mut g, 0, "Magus of the Arena");
        assert!(!can(&g, Action::Activate(magus, 0)), "no opponent has a creature");
        let mine = put(&mut g, 0, "Colossal Dreadmaw");
        let bear = put(&mut g, q, "Grizzly Bears");
        act(&mut g, Action::Activate(magus, 0));
        act(&mut g, Action::Target(Target::Object(mine)));
        // The only opponent with a creature: nobody is asked who.
        assert_eq!(g.pending, Pending::ChooseTarget(q));
        act(&mut g, Action::Target(Target::Object(bear)));
        murder(&mut g, bear); // in response
        settle(&mut g);
        assert_eq!(zone(&g, bear), Zone::Graveyard);
        assert!(g.obj(mine).tapped, "the legal target is tapped");
        assert_eq!(zone(&g, mine), Zone::Battlefield);
    }
}

#[test]
fn magus_of_the_arena_another_opponent_chooses_when_the_first_leaves() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Arena");
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    for q in [2, 3] {
        put(&mut g, q, "Grizzly Bears");
    }
    act(&mut g, Action::Activate(magus, 0));
    act(&mut g, Action::Target(Target::Object(mine)));
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(g.pending, Pending::ChooseTarget(2));
    g.concede(2);
    assert_eq!(g.pending, Pending::ChooseTarget(3), "the only one left who can");
    let bears = object_targets(&g);
    assert_eq!(bears.len(), 1);
    g.concede(3);
    assert_eq!(g.pending, Pending::Priority(0), "nobody can: taken back");
    assert!(!g.obj(magus).tapped, "nothing was paid");
}

/// The question "which opponent" waits while one of them leaves.
#[test]
fn magus_of_the_arena_goes_on_when_an_opponent_on_offer_leaves() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Arena");
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let bear = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Grizzly Bears");
    act(&mut g, Action::Activate(magus, 0));
    act(&mut g, Action::Target(Target::Object(mine)));
    assert_eq!(question(&g), Some(W4cGaps4Ask::ChoosingOpponent));
    g.concede(3);
    assert_eq!(g.pending, Pending::ChooseTarget(2), "the only one left who can");
    assert_eq!(g.decision, None);
    assert_eq!(object_targets(&g), [bear]);
    act(&mut g, Action::Target(Target::Object(bear)));
    assert!(g.obj(magus).tapped);
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

/// The creature chosen first leaves with its owner: the ability is taken back, nothing is paid.
#[test]
fn magus_of_the_arena_is_taken_back_when_its_first_target_leaves() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Arena");
    let mine = lent(&mut g, 3, 0, "Colossal Dreadmaw");
    for q in [1, 2] {
        put(&mut g, q, "Grizzly Bears");
    }
    act(&mut g, Action::Activate(magus, 0));
    act(&mut g, Action::Target(Target::Object(mine)));
    assert_eq!(question(&g), Some(W4cGaps4Ask::ChoosingOpponent));
    g.concede(3);
    assert_eq!(g.pending, Pending::Priority(0));
    assert_eq!(g.decision, None);
    assert!(g.choosing.is_none() && g.items.is_empty() && !g.obj(magus).tapped);
    assert!(
        can(&g, Action::Activate(magus, 0)),
        "again, with the Magus itself"
    );
}

/// While you choose your own creature, the only opponent with a creature leaves.
#[test]
fn magus_of_the_arena_is_taken_back_when_nobody_can_choose_any_more() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Arena");
    put(&mut g, 3, "Grizzly Bears");
    act(&mut g, Action::Activate(magus, 0));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    g.concede(3);
    act(&mut g, Action::Target(Target::Object(magus)));
    assert_eq!(g.pending, Pending::Priority(0));
    assert!(g.choosing.is_none() && g.items.is_empty() && !g.obj(magus).tapped);
}

/// The opponent chosen is still there, but the creature they'd have chosen left with its owner.
#[test]
fn magus_of_the_arena_another_opponent_chooses_when_the_first_has_no_creature_left() {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Arena");
    let bear = put(&mut g, 1, "Grizzly Bears");
    lent(&mut g, 3, 2, "Grizzly Bears");
    act(&mut g, Action::Activate(magus, 0));
    act(&mut g, Action::Target(Target::Object(magus)));
    act(&mut g, Action::ChoosePlayer(2));
    assert_eq!(g.pending, Pending::ChooseTarget(2));
    g.concede(3);
    assert_eq!(g.pending, Pending::ChooseTarget(1));
    assert_eq!(object_targets(&g), [bear]);
}

/// Magus of the Arena's ability on the stack (seat 2 chose its Bears), those Bears destroyed in
/// response, and Lithoform Engine's copy of the ability choosing its first target. Seat 3 has a
/// creature too. Returns the game, the Dreadmaw that fights and seat 3's creature.
fn arena_copied() -> (Game, ObjId, ObjId) {
    let mut g = multi(4);
    let magus = put(&mut g, 0, "Magus of the Arena");
    let engine = put(&mut g, 0, "Lithoform Engine");
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let second = put(&mut g, 2, "Grizzly Bears");
    let third = put(&mut g, 3, "Grizzly Bears");
    act(&mut g, Action::Activate(magus, 0));
    act(&mut g, Action::Target(Target::Object(mine)));
    act(&mut g, Action::ChoosePlayer(2));
    act(&mut g, Action::Target(Target::Object(second)));
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(second)));
    pass_until_in(&mut g, second, Zone::Graveyard);
    assert_eq!(g.items.len(), 1, "the ability waits");
    act(&mut g, Action::Activate(engine, 0));
    act(&mut g, Action::Target(Target::Object(magus)));
    let mut guard = 0;
    while g.pending != Pending::ChooseTarget(0) {
        guard += 1;
        assert!(guard < 50, "no new targets for the copy: {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    (g, mine, third)
}

/// CR 707.10c: the copy's controller may choose new targets, so another opponent too.
#[test]
fn magus_of_the_arena_a_copy_may_go_to_another_opponent() {
    let (mut g, mine, third) = arena_copied();
    act(&mut g, Action::Target(Target::Object(mine)));
    assert_eq!(
        g.pending,
        Pending::ChooseTarget(3),
        "the only one with a creature"
    );
    act(&mut g, Action::Target(Target::Object(third)));
    assert_eq!(g.items.len(), 2, "the ability and its copy");
    settle(&mut g);
    assert_eq!(zone(&g, third), Zone::Graveyard);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

/// With nobody left who could choose, the copy keeps the targets it has.
#[test]
fn magus_of_the_arena_a_copy_keeps_its_targets_when_the_chooser_leaves() {
    let (mut g, mine, _) = arena_copied();
    act(&mut g, Action::Target(Target::Object(mine)));
    assert_eq!(g.pending, Pending::ChooseTarget(3));
    g.concede(3);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    assert!(g.choosing.is_none());
    assert_eq!(g.items.len(), 2, "the ability and its copy");
    assert_eq!(g.items[0].targets, g.items[1].targets);
    settle(&mut g);
    assert!(g.obj(mine).tapped, "the target that's still legal");
}

// ---------------------------------------------------------------- Naya Soulbeast

#[test]
fn naya_soulbeast_counts_every_revealed_mana_value() {
    for n in [2, 4] {
        let mut g = multi(n);
        // 6 for each seat but the last, whose top card is a land.
        for p in 0..n - 1 {
            library(&mut g, p, "Colossal Dreadmaw");
        }
        let beast = hand(&mut g, 0, "Naya Soulbeast");
        let sizes: Vec<usize> = (0..n).map(|p| g.players[p].library.len()).collect();
        cast_with(&mut g, beast, first);
        let x = 6 * (n as i32 - 1);
        assert_eq!(pt(&g, beast), (x, x));
        for p in 0..n {
            assert_eq!(g.players[p].library.len(), sizes[p], "only revealed");
        }
    }
}

#[test]
fn naya_soulbeast_counts_a_land_as_nothing() {
    for n in [2, 4] {
        // Only the last seat's top card isn't a land.
        let mut g = multi(n);
        library(&mut g, n - 1, "Grizzly Bears");
        let beast = hand(&mut g, 0, "Naya Soulbeast");
        cast_with(&mut g, beast, first);
        assert_eq!(zone(&g, beast), Zone::Battlefield);
        assert_eq!(pt(&g, beast), (2, 2));
    }
}

// ---------------------------------------------------------------- From the Ashes

#[test]
fn from_the_ashes_trades_nonbasics_for_basics() {
    for n in [2, 4] {
        let last = n - 1;
        let mut g = multi(n);
        let mut doomed = Vec::new();
        for p in 0..n {
            doomed.push(put(&mut g, p, "Command Tower"));
        }
        doomed.push(put(&mut g, last, "Evolving Wilds"));
        let citadel = put(&mut g, 0, "Darksteel Citadel");
        let lands = |g: &Game| -> Vec<usize> { (0..n).map(|p| g.permanents(p).count()).collect() };
        let before = lands(&g);
        let ashes = hand(&mut g, 0, "From the Ashes");
        let mut order = Vec::new();
        cast_with(&mut g, ashes, |g| match question(g) {
            Some(W4cGaps4Ask::SearchBasics(k)) => {
                let q = asked(g).expect("asked");
                order.push((q, k));
                // Seat 0 doesn't search.
                if q == 0 {
                    Action::No
                } else {
                    Action::Yes
                }
            }
            _ => first(g),
        });
        let want: Vec<(usize, u8)> = (0..n).map(|q| (q, if q == last { 2 } else { 1 })).collect();
        assert_eq!(order, want, "in turn order, one for each land destroyed");
        for &x in &doomed {
            assert_eq!(zone(&g, x), Zone::Graveyard);
        }
        assert_eq!(
            zone(&g, citadel),
            Zone::Battlefield,
            "indestructible: not destroyed, no search"
        );
        let mut after = before.clone();
        after[0] -= 1;
        assert_eq!(lands(&g), after, "everyone else has as many as before");
        for p in 1..n {
            let turn = g.turn;
            let mut new = g.permanents(p).filter(|&x| g.obj(x).since_turn == turn);
            assert!(new.all(|x| !g.obj(x).tapped), "they enter untapped");
        }
    }
}

// ---------------------------------------------------------------- Wing Shards

#[test]
fn wing_shards_takes_an_attacker_of_that_players_choice() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = multi(n);
        let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let home = put(&mut g, 0, "Serra Angel");
        let shards = hand(&mut g, q, "Wing Shards");
        attack(&mut g, &bears, q, first);
        priority_to(&mut g, q);
        act(&mut g, Action::Cast(shards));
        run(&mut g, |g| match question(g) {
            Some(W4cGaps4Ask::Attacker) => {
                assert_eq!(asked(g), Some(0));
                let l = offered(g);
                assert!(l.len() == 3 && !l.contains(&home), "attacking creatures only");
                Action::Pick(bears[2])
            }
            _ => Action::Target(Target::Player(0)),
        });
        assert_eq!(zone(&g, bears[2]), Zone::Graveyard);
        assert_eq!(creatures(&g, 0).len(), 3);
        assert_eq!(zone(&g, home), Zone::Battlefield);
    }
}

#[test]
fn wing_shards_storms_for_every_spell_before_it() {
    for n in [2, 4] {
        let q = n / 2;
        let mut g = multi(n);
        let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
        let memnite = hand(&mut g, 0, "Memnite");
        cast_with(&mut g, memnite, first);
        let opt = hand(&mut g, q, "Opt");
        let shards = hand(&mut g, q, "Wing Shards");
        attack(&mut g, &bears, q, first);
        priority_to(&mut g, q);
        cast_with(&mut g, opt, first);
        priority_to(&mut g, q);
        let mut choices = 0;
        cast_with(&mut g, shards, |g| match question(g) {
            Some(W4cGaps4Ask::Attacker) => {
                choices += 1;
                first(g)
            }
            _ => Action::Target(Target::Player(0)),
        });
        // Two copies and the spell itself; with one attacker left there's nothing to choose.
        assert_eq!(choices, 2);
        for &b in &bears {
            assert_eq!(zone(&g, b), Zone::Graveyard);
        }
        assert_eq!(zone(&g, memnite), Zone::Battlefield, "not attacking");
    }
}

/// Seat 0 attacks seat 2 with `own` Bears of its own and `borrowed` ones of seat 3's; seat 2 casts
/// Wing Shards on seat 0, and as seat 0 is asked, seat 3 leaves. Seat 1 has a Mayhem Devil. Returns
/// the game and seat 0's own Bears.
fn wing_shards_with_a_leaver(own: usize, borrowed: usize) -> (Game, Vec<ObjId>) {
    let mut g = multi(4);
    put(&mut g, 1, "Mayhem Devil");
    let own: Vec<ObjId> = (0..own).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let mut all = own.clone();
    all.extend((0..borrowed).map(|_| lent(&mut g, 3, 0, "Grizzly Bears")));
    let shards = hand(&mut g, 2, "Wing Shards");
    attack(&mut g, &all, 2, first);
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(shards));
    until_asked(&mut g, W4cGaps4Ask::Attacker, |_| {
        Action::Target(Target::Player(0))
    });
    assert_eq!(offered(&g).len(), all.len());
    g.concede(3);
    (g, own)
}

#[test]
fn wing_shards_doesnt_offer_an_attacker_that_left_with_its_owner() {
    let (mut g, own) = wing_shards_with_a_leaver(2, 1);
    assert_eq!(question(&g), Some(W4cGaps4Ask::Attacker));
    assert_eq!(offered(&g), own);
    let mut triggers = 0;
    run(&mut g, |g| {
        triggers += usize::from(g.pending == Pending::ChooseTarget(1));
        first(g)
    });
    assert_eq!(triggers, 1, "one creature was sacrificed");
}

#[test]
fn wing_shards_goes_on_when_every_attacker_left() {
    let (mut g, _) = wing_shards_with_a_leaver(0, 2);
    assert_eq!(question(&g), None);
    assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
    run(&mut g, |g| panic!("nothing was sacrificed, but {:?}", g.pending));
}

// ---------------------------------------------------------------- Exterminator Magmarch

#[test]
fn exterminator_magmarch_copies_for_another_opponent() {
    let mut g = multi(4);
    put(&mut g, 0, "Exterminator Magmarch");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let second = put(&mut g, 1, "Serra Angel");
    let ring = put(&mut g, 2, "Sol Ring");
    let m = hand(&mut g, 0, "Murder");
    let mut choices = 0;
    cast_with(&mut g, m, |g| match question(g) {
        Some(W4cGaps4Ask::CopyTarget) => {
            choices += 1;
            assert_eq!(asked(g), Some(0));
            let l = offered(g);
            // Not the first opponent's others, not your own, not what Murder can't target.
            assert!(l.len() == 2 && l.contains(&bears[2]) && l.contains(&bears[3]));
            Action::Pick(bears[3])
        }
        _ => Action::Target(Target::Object(bears[1])),
    });
    assert_eq!(choices, 1);
    let gone: Vec<bool> = bears.iter().map(|&b| zone(&g, b) == Zone::Graveyard).collect();
    assert_eq!(gone, [false, true, false, true]);
    assert_eq!(zone(&g, second), Zone::Battlefield);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
}

/// Players leave while you choose the permanent for the copy.
#[test]
fn exterminator_magmarch_goes_on_when_the_permanents_on_offer_leave() {
    for leavers in [1, 2] {
        let mut g = multi(4);
        put(&mut g, 0, "Exterminator Magmarch");
        let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        until_asked(&mut g, W4cGaps4Ask::CopyTarget, |_| {
            Action::Target(Target::Object(bears[1]))
        });
        g.concede(3);
        assert_eq!(question(&g), Some(W4cGaps4Ask::CopyTarget));
        assert_eq!(offered(&g), [bears[2]]);
        if leavers == 2 {
            g.concede(2);
            assert_eq!(question(&g), None, "nothing is left for a copy");
            assert_eq!(g.items.len(), 1, "only the spell");
        }
        settle(&mut g);
        assert_eq!(zone(&g, bears[1]), Zone::Graveyard);
        if leavers == 1 {
            assert_eq!(zone(&g, bears[2]), Zone::Graveyard, "the copy");
        }
        assert_eq!(zone(&g, bears[0]), Zone::Battlefield);
    }
}

/// "If another opponent controls one or more nonland permanents that spell could target": asked
/// again as the ability resolves (CR 603.4).
#[test]
fn exterminator_magmarch_checks_the_other_opponents_permanents_again() {
    let mut g = multi(4);
    put(&mut g, 0, "Exterminator Magmarch");
    let bears: Vec<ObjId> = (0..3).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(bears[1])));
    assert_eq!(g.items.len(), 2, "the spell and the trigger");
    let back = hand(&mut g, 2, "Unsummon");
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(back));
    act(&mut g, Action::Target(Target::Object(bears[2])));
    pass_until_in(&mut g, bears[2], Zone::Hand);
    assert_eq!(g.items.len(), 2, "both still wait");
    run(&mut g, |g| {
        panic!("nothing to choose, but {:?} {:?}", g.pending, g.decision)
    });
    assert_eq!(zone(&g, bears[0]), Zone::Battlefield);
    assert_eq!(zone(&g, bears[1]), Zone::Graveyard, "the spell itself");
}

/// The spell is countered with the trigger on the stack: it's copied all the same. CR 608.2h: "If the
/// effect requires information from a specific object, including the source of the ability itself, the
/// effect uses the current information of that object if it's in the public zone it was expected to be
/// in; if it's no longer in that zone, or if the effect has moved it from a public zone to a hidden
/// zone, the effect uses the object's last known information." CR 707.10: "A copy of a spell or
/// ability copies both the characteristics of the spell or ability and all decisions made for it,
/// including modes, targets, the value of X, and additional or alternative costs." The decisions are
/// kept as the spell was cast; the only ones that can change on the stack are its targets, and the
/// copy gets its own.
#[test]
fn exterminator_magmarch_copies_a_spell_that_was_countered() {
    let mut g = multi(4);
    put(&mut g, 0, "Exterminator Magmarch");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let m = hand(&mut g, 0, "Murder");
    let counter = hand(&mut g, 0, "Counterspell");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(bears[1])));
    assert_eq!(g.items.len(), 2, "the spell and the trigger");
    act(&mut g, Action::Cast(counter));
    let mut countered = false;
    run(&mut g, |g| match question(g) {
        Some(W4cGaps4Ask::CopyTarget) => {
            countered = zone(g, m) == Zone::Graveyard;
            Action::Pick(bears[2])
        }
        _ => Action::Target(Target::Object(m)),
    });
    assert!(countered, "Murder had left the stack before the trigger resolved");
    let gone: Vec<bool> = bears.iter().map(|&b| zone(&g, b) == Zone::Graveyard).collect();
    assert_eq!(gone, [false, false, true, false], "only the copy did something");
}

#[test]
fn exterminator_magmarch_needs_another_opponents_permanent() {
    // Seats 1 and 2 have only lands: no copy, no question.
    let mut g = multi(4);
    put(&mut g, 0, "Exterminator Magmarch");
    let bear = put(&mut g, 3, "Grizzly Bears");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    act(&mut g, Action::Target(Target::Object(bear)));
    assert_eq!(g.items.len() + g.triggered.len(), 1, "only the spell");
    settle(&mut g);
    assert_eq!(zone(&g, bear), Zone::Graveyard);
}

#[test]
fn exterminator_magmarch_ignores_other_targets_than_an_opponents_permanent() {
    for n in [2, 4] {
        // Your own permanent, or a player, isn't "a permanent an opponent controls".
        let mut g = multi(n);
        put(&mut g, 0, "Exterminator Magmarch");
        let own = put(&mut g, 0, "Grizzly Bears");
        for p in 1..n {
            put(&mut g, p, "Grizzly Bears");
        }
        for t in [Target::Object(own), Target::Player(1)] {
            let shock = hand(&mut g, 0, "Shock");
            act(&mut g, Action::Cast(shock));
            act(&mut g, Action::Target(t));
            assert_eq!(g.items.len() + g.triggered.len(), 1, "only the spell");
            settle(&mut g);
        }
    }
}

#[test]
fn exterminator_magmarch_regenerates() {
    for n in [2, 4] {
        let mut g = multi(n);
        let magmarch = put(&mut g, 0, "Exterminator Magmarch");
        act(&mut g, Action::Activate(magmarch, 0));
        settle(&mut g);
        murder(&mut g, magmarch);
        assert_eq!(zone(&g, magmarch), Zone::Battlefield);
        assert!(g.obj(magmarch).tapped);
        murder(&mut g, magmarch);
        assert_eq!(zone(&g, magmarch), Zone::Graveyard, "one shield, once");
    }
}

// ---------------------------------------------------------------- other cards

/// A game without these cards never touches the lane's state, and its targets are chosen by whoever
/// controls the spell or ability.
#[test]
fn other_games_stay_as_they_were() {
    for n in [2, 4] {
        let mut g = multi(n);
        let empty = format!("{:?}", g.w4c_gaps4);
        let bear = put(&mut g, n - 1, "Grizzly Bears");
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        act(&mut g, Action::Target(Target::Object(bear)));
        settle(&mut g);
        turn_of(&mut g, 4, 1);
        assert_eq!(format!("{:?}", g.w4c_gaps4), empty);
    }
}
