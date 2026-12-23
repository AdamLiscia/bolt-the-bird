//! Cards push 3, 4-player sweep X2 (lanes D9-D16): finished cards whose text depends on the players,
//! at 4 seats, aimed at seat 2 (not adjacent to seat 0). Helpers copied from tests/w3_d15.rs.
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

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| hand_len(g, p)).collect()
}

fn graves(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].graveyard.len()).collect()
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn seat(p: usize) -> Target {
    Target::Player(p)
}

fn on_obj(x: ObjId) -> Target {
    Target::Object(x)
}

/// One creature `name` for every seat.
fn one_each(g: &mut Game, name: &str) -> Vec<ObjId> {
    (0..g.n_players()).map(|p| put(g, p, name)).collect()
}

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(p)) => Some(p),
            _ => None,
        })
        .collect()
}

/// As `advance`, answering everything but priority, attacks and blocks with `f`.
fn advance_with(g: &mut Game, done: impl Fn(&Game) -> bool, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Declares these attacks (creature, the seat it attacks) in this turn's combat.
fn swing(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attacks {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
}

fn to_main2(g: &mut Game, f: impl FnMut(&Game) -> Action) {
    advance_with(
        g,
        |g| g.step == Step::Main2 && g.items.is_empty() && g.pending == Pending::Priority(0),
        f,
    );
}

/// Plays on, seat by seat, to the first main phase of turn `turn` (seat 0's turn 3 is followed by
/// seat 1's turn 4, seat 2's 5, seat 3's 6 and seat 0's 7).
fn play_to_turn(g: &mut Game, turn: u32) {
    advance(g, |g| {
        g.turn == turn
            && g.step == Step::Main1
            && g.items.is_empty()
            && g.pending == Pending::Priority((turn as usize - 3) % 4)
    });
}

/// Passes until seat `p` has priority.
fn priority_to(g: &mut Game, p: usize) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
}

/// Picks or discards one of `cards` when offered, takes the first target of `want`, else the first
/// legal answer. Records who was asked to pick or discard.
fn choosing<'a>(
    want: Vec<Target>,
    cards: Vec<ObjId>,
    asked: &'a mut Vec<usize>,
) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        if let Pending::Decide(p) = g.pending {
            let mine = cards
                .iter()
                .flat_map(|&c| [Action::Pick(c), Action::Discard(c)])
                .find(|a| l.contains(a));
            if let Some(a) = mine {
                asked.push(p);
                return a;
            }
        }
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

// --- D9 ---

#[test]
fn maestros_charm_4p_drains_every_opponent_of_its_caster() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Maestros Charm");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(life(&g), [43, 37, 37, 37]);
    // Cast by seat 2 on seat 0's turn: its own opponents.
    let c = hand(&mut g, 2, "Maestros Charm");
    priority_to(&mut g, 2);
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    assert_eq!(life(&g), [40, 34, 40, 34]);
    // 5 damage to seat 2's creature only.
    let bears = one_each(&mut g, "Grizzly Bears");
    let c = hand(&mut g, 0, "Maestros Charm");
    priority_to(&mut g, 0);
    act(&mut g, Action::CastModal(c, 2));
    act(&mut g, Action::Target(on_obj(bears[2])));
    settle(&mut g);
    for p in 0..4 {
        let alive = g.obj(bears[p]).zone == Zone::Battlefield;
        assert_eq!(alive, p != 2, "seat {p}");
    }
    assert_eq!(life(&g), [40, 34, 40, 34]);
}

#[test]
fn conclave_evangelist_4p_may_leave_the_other_opponents_alone() {
    // Taking every token is covered by conclave_evangelists_myriad_attacks_each_other_opponent.
    let mut g = multi(4);
    let c = put(&mut g, 0, "Conclave Evangelist");
    swing(&mut g, &[(c, 2)]);
    to_main2(&mut g, no_or_first);
    assert_eq!(life(&g), [40, 40, 36, 40]);
    assert_eq!(tokens(&g, 0, "Conclave Evangelist").len(), 1, "one hit");
    for p in 1..4 {
        assert!(tokens(&g, p, "Conclave Evangelist").is_empty());
    }
}

#[test]
fn channeled_force_4p_seat_2_draws_and_seat_3s_creature_burns() {
    let mut g = multi(4);
    let bears = one_each(&mut g, "Grizzly Bears");
    let c = hand(&mut g, 0, "Channeled Force");
    for _ in 0..3 {
        hand(&mut g, 0, "Sol Ring");
    }
    let h = hands(&g);
    act(&mut g, Action::CastX(c, 2));
    run(&mut g, |g| {
        let l = g.legal_actions();
        if player_targets(g).contains(&2) {
            assert_eq!(player_targets(g), [0, 1, 2, 3]);
            Action::Target(seat(2))
        } else if l.contains(&Action::Target(on_obj(bears[3]))) {
            Action::Target(on_obj(bears[3]))
        } else {
            l[0]
        }
    });
    assert_eq!(hands(&g), [h[0] - 3, h[1], h[2] + 2, h[3]]);
    for p in 0..4 {
        assert_eq!(g.obj(bears[p]).zone == Zone::Battlefield, p != 3, "seat {p}");
    }
    assert_eq!(life(&g), [40; 4]);
}

// --- D10 ---

#[test]
fn bottomless_pool_4p_bounces_to_the_owner_not_the_controller() {
    let mut g = multi(4);
    let bears = one_each(&mut g, "Grizzly Bears");
    // Seat 3's Angel, controlled by seat 2.
    let angel = put(&mut g, 3, "Serra Angel");
    g.objects[angel.0 as usize].controller = 2;
    let room = hand(&mut g, 0, "Bottomless Pool // Locker Room");
    let h = hands(&g);
    cast_with(&mut g, room, pick(vec![on_obj(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    assert_eq!(hands(&g), [h[0] - 1, h[1], h[2], h[3] + 1]);
    assert!(bears.iter().all(|&b| g.obj(b).zone == Zone::Battlefield));
}

#[test]
fn locker_room_4p_draws_once_for_each_player_hit() {
    // (attacked seats, cards): CR 603.2c, once per player dealt damage.
    for (seats, cards) in [(vec![2, 2], 1), (vec![2, 3], 2), (vec![1, 2, 3, 3], 3)] {
        let mut g = multi(4);
        let room = hand(&mut g, 0, "Bottomless Pool // Locker Room");
        act(&mut g, Action::CastOmen(room));
        settle(&mut g);
        let attacks: Vec<(ObjId, usize)> = seats
            .iter()
            .map(|&q| (put(&mut g, 0, "Grizzly Bears"), q))
            .collect();
        let h = hands(&g);
        swing(&mut g, &attacks);
        to_main2(&mut g, first);
        for q in 1..4 {
            let hits = seats.iter().filter(|&&s| s == q).count() as i32;
            assert_eq!(life(&g)[q], 40 - 2 * hits, "seat {q} of {seats:?}");
        }
        assert_eq!(hands(&g), [h[0] + cards, h[1], h[2], h[3]], "{seats:?}");
        // Another player's creatures don't draw for seat 0.
        play_to_turn(&mut g, 5);
        let theirs = put(&mut g, 2, "Grizzly Bears");
        let h = hands(&g);
        swing(&mut g, &[(theirs, 1)]);
        advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
        assert_eq!(hands(&g), h);
    }
}

// --- D11 ---

#[test]
fn memory_worm_4p_hits_and_rummages_only_seat_2() {
    let mut g = multi(4);
    let w = put(&mut g, 0, "Memory Worm");
    let theirs: Vec<ObjId> = (0..4).map(|p| hand(&mut g, p, "Grizzly Bears")).collect();
    let top = *g.players[2].library.last().unwrap();
    let gaze = graveyard(&mut g, 0, "Otherworldly Gaze");
    let h = hands(&g);
    let libs: Vec<usize> = (1..4).map(|p| g.players[p].library.len()).collect();
    act(&mut g, Action::CastFlashback(gaze));
    let mut asked = vec![];
    run(&mut g, choosing(vec![seat(2)], theirs.clone(), &mut asked));
    assert_eq!(asked, [2], "seat 2 chooses its discard");
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(hands(&g), h);
    assert_eq!(g.obj(top).zone, Zone::Hand);
    for p in 0..4 {
        let want = if p == 2 { Zone::Graveyard } else { Zone::Hand };
        assert_eq!(g.obj(theirs[p]).zone, want, "seat {p}");
    }
    let after: Vec<usize> = (1..4).map(|p| g.players[p].library.len()).collect();
    assert_eq!(after, [libs[0], libs[1] - 1, libs[2]]);
    assert_eq!(g.obj(w).counters, 1);
    // Another player's flashback isn't yours.
    let gaze = graveyard(&mut g, 2, "Otherworldly Gaze");
    priority_to(&mut g, 2);
    act(&mut g, Action::CastFlashback(gaze));
    settle(&mut g);
    assert_eq!(g.obj(w).counters, 1);
    assert_eq!(life(&g), [40, 40, 38, 40]);
}

#[test]
fn open_into_wonder_4p_draws_for_a_hit_on_each_seat() {
    let mut g = multi(4);
    one_each(&mut g, "Grizzly Bears");
    let xs: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Runeclaw Bear")).collect();
    let o = hand(&mut g, 0, "Open into Wonder");
    act(&mut g, Action::CastX(o, 2));
    act(&mut g, Action::Target(on_obj(xs[0])));
    act(&mut g, Action::Target(on_obj(xs[1])));
    settle(&mut g);
    let h = hands(&g);
    // Two go at seat 2 (one of them unenchanted), one at seat 3.
    swing(&mut g, &[(xs[0], 2), (xs[1], 3), (xs[2], 2)]);
    let mut blockers = vec![];
    while g.step != Step::Main2 {
        if let Pending::DeclareBlockers(p) = g.pending {
            blockers.push(p);
            for a in g.legal_actions() {
                if let Action::Block { attacker, .. } = a {
                    assert_eq!(attacker, xs[2], "the other two can't be blocked");
                }
            }
            act(&mut g, Action::FinishBlocks);
        } else {
            act(&mut g, Action::PassPriority);
        }
    }
    assert_eq!(blockers, [2], "seat 3 has nothing it could block");
    assert_eq!(life(&g), [40, 40, 36, 38]);
    assert_eq!(hands(&g), [h[0] + 2, h[1], h[2], h[3]]);
    // Gone next turn round.
    play_to_turn(&mut g, 7);
    assert!(!g.keywords(xs[0]).has(Keywords::UNBLOCKABLE));
    let h = hands(&g);
    swing(&mut g, &[(xs[0], 2)]);
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 40, 34, 38]);
    assert_eq!(hands(&g), h);
}

#[test]
fn moira_4p_returns_only_your_creature_that_died_this_turn() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Moira, Urborg Haunt");
    let bears = one_each(&mut g, "Grizzly Bears");
    for p in [0, 1, 2] {
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        cast_with(&mut g, bolt, pick(vec![on_obj(bears[p])]));
    }
    swing(&mut g, &[(m, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.pending, Pending::ChooseTarget(0));
    assert_eq!(object_targets(&g), [bears[0]], "not another graveyard's");
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 40, 37, 40]);
    assert_eq!(g.obj(bears[0]).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears[0]).controller, 0);
    for p in [1, 2] {
        assert_eq!(g.obj(bears[p]).zone, Zone::Graveyard);
    }
    // It dies again on seat 3's turn: by seat 0's next turn it's no longer "this turn".
    play_to_turn(&mut g, 6);
    let bolt = hand(&mut g, 3, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![on_obj(bears[0])]));
    assert_eq!(g.obj(bears[0]).zone, Zone::Graveyard);
    play_to_turn(&mut g, 7);
    swing(&mut g, &[(m, 2)]);
    to_main2(&mut g, first);
    assert_eq!(life(&g)[2], 34);
    assert_eq!(g.obj(bears[0]).zone, Zone::Graveyard);
}

#[test]
fn hideous_taskmaster_4p_borrows_from_each_opponent_and_annihilates_the_attacked_one() {
    let mut g = multi(4);
    let bears = one_each(&mut g, "Grizzly Bears");
    let spare: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Runeclaw Bear")).collect();
    let t = hand(&mut g, 0, "Hideous Taskmaster");
    // One from seat 2 and one from seat 3, "up to one": none from seat 1.
    act(&mut g, Action::Cast(t));
    run(&mut g, |g| {
        let l = g.legal_actions();
        let offered = object_targets(g);
        assert!(!offered.contains(&bears[0]), "an opponent's");
        // A seat with a target already chosen offers nothing more (seat 2 is chosen first).
        if !offered.contains(&bears[2]) {
            assert!(!offered.contains(&spare[1]), "one creature a seat");
        }
        for q in [2, 3] {
            if offered.contains(&bears[q]) {
                return Action::Target(on_obj(bears[q]));
            }
        }
        *l.iter()
            .find(|a| !matches!(a, Action::Target(_)))
            .unwrap_or(&l[0])
    });
    let controllers: Vec<usize> = bears.iter().map(|&b| g.obj(b).controller).collect();
    assert_eq!(controllers, [0, 1, 0, 0]);
    for (i, &x) in spare.iter().enumerate() {
        assert_eq!(g.obj(x).controller, i + 1);
    }
    let count = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.permanents(p).count()).collect() };
    let before = count(&g);
    // Seat 3's creature attacks seat 2, seat 2's attacks seat 3, the Taskmaster seat 2.
    swing(&mut g, &[(bears[3], 2), (bears[2], 3), (t, 2)]);
    let mut asked = vec![];
    run(&mut g, |g| {
        if let Pending::Decide(p) = g.pending {
            asked.push(p);
        }
        first(g)
    });
    assert_eq!(
        count(&g),
        [before[0], before[1], before[2] - 2, before[3] - 1],
        "each attacker's defending player sacrifices one"
    );
    assert!(asked.iter().all(|p| [2, 3].contains(p)), "{asked:?}");
    play_to_turn(&mut g, 4);
    let controllers: Vec<usize> = bears.iter().map(|&b| g.obj(b).controller).collect();
    assert_eq!(controllers, [0, 1, 2, 3], "until end of turn");
    assert!(!g.keywords(bears[2]).has(Keywords::HASTE));
}

#[test]
fn hunted_troll_4p_gives_seat_2_the_faeries() {
    let mut g = multi(4);
    let t = hand(&mut g, 0, "Hunted Troll");
    cast_with(&mut g, t, |g| {
        assert_eq!(player_targets(g), [1, 2, 3], "target opponent");
        Action::Target(seat(2))
    });
    let n: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Faerie").len()).collect();
    assert_eq!(n, [0, 0, 4, 0]);
    for f in tokens(&g, 2, "Faerie") {
        assert_eq!(pt(&g, f), (1, 1));
        assert!(g.keywords(f).has(Keywords::FLYING));
        assert_eq!(g.obj(f).owner, 2);
    }
}

// --- D12 ---

#[test]
fn atalan_jackal_4p_fetches_for_you_when_it_hits_seat_2() {
    let lands = |g: &Game| -> Vec<usize> {
        (0..4)
            .map(|p| g.permanents(p).filter(|&x| g.types_of(x).land).count())
            .collect()
    };
    for take in [true, false] {
        let mut g = multi(4);
        let j = put(&mut g, 0, "Atalan Jackal");
        let before = lands(&g);
        swing(&mut g, &[(j, 2)]);
        let mut asked = vec![];
        to_main2(&mut g, |g| {
            if let Pending::Decide(p) = g.pending {
                asked.push(p);
            }
            if take {
                yes_or_first(g)
            } else {
                no_or_first(g)
            }
        });
        assert!(!asked.is_empty() && asked.iter().all(|&p| p == 0), "{asked:?}");
        assert_eq!(life(&g), [40, 40, 38, 40]);
        let n = usize::from(take);
        assert_eq!(lands(&g), [before[0] + n, before[1], before[2], before[3]]);
    }
}

#[test]
fn mask_of_riddles_4p_only_seat_2_blocks_and_only_you_draw() {
    let mut g = multi(4);
    let m = put(&mut g, 0, "Mask of Riddles");
    let a = put(&mut g, 0, "Grizzly Bears");
    let greens = one_each(&mut g, "Runeclaw Bear");
    let blacks = one_each(&mut g, "Typhoid Rats");
    act(&mut g, Action::Activate(m, 0));
    run(&mut g, pick(vec![on_obj(a)]));
    swing(&mut g, &[(a, 2)]);
    let mut asked = vec![];
    let h = hands(&g);
    while g.step != Step::Main2 {
        let act_now = match g.pending {
            Pending::DeclareBlockers(p) => {
                asked.push(p);
                let blocks: Vec<ObjId> = g
                    .legal_actions()
                    .into_iter()
                    .filter_map(|x| match x {
                        Action::Block { blocker, .. } => Some(blocker),
                        _ => None,
                    })
                    .collect();
                assert_eq!(blocks, [blacks[2]], "not green {:?}", greens[2]);
                Action::FinishBlocks
            }
            Pending::Priority(_) => Action::PassPriority,
            Pending::Decide(p) => {
                assert_eq!(p, 0, "you may draw");
                yes_or_first(&g)
            }
            _ => first(&g),
        };
        act(&mut g, act_now);
    }
    assert_eq!(asked, [2]);
    assert_eq!(life(&g), [40, 40, 38, 40]);
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
}

#[test]
fn sure_footed_infiltrator_4p_slips_past_seat_2_and_draws() {
    let mut g = multi(4);
    let i = put(&mut g, 0, "Sure-Footed Infiltrator");
    let rogues = one_each(&mut g, "Pulse Tracker");
    for p in 1..4 {
        assert!(
            !can(&g, Action::ActivateWith(i, 0, rogues[p])),
            "seat {p}'s Rogue"
        );
    }
    act(&mut g, Action::ActivateWith(i, 0, rogues[0]));
    settle(&mut g);
    let h = hands(&g);
    let power = g.power(i);
    swing(&mut g, &[(i, 2)]);
    while g.step != Step::Main2 {
        assert!(
            !matches!(g.pending, Pending::DeclareBlockers(_)),
            "can't be blocked"
        );
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(&g)
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), [40, 40, 40 - power, 40]);
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
    // "This turn": blockable again on seat 0's next turn.
    play_to_turn(&mut g, 7);
    assert!(!g.keywords(i).has(Keywords::UNBLOCKABLE));
}

// --- D13 ---

#[test]
fn colossal_whale_4p_islandwalks_only_past_an_island_owner_and_returns_its_catch() {
    // The attack trigger's targets are covered by colossal_whale_takes_only_the_defending_players.
    for islands in [true, false] {
        let mut g = multi(4);
        let w = put(&mut g, 0, "Colossal Whale");
        let bears = one_each(&mut g, "Grizzly Bears");
        let spare = put(&mut g, 2, "Runeclaw Bear");
        // Either only seat 2 has Islands, or everyone else has.
        for p in 0..4 {
            if (p == 2) != islands {
                for x in named(&g, p, "Island") {
                    g.players[p].graveyard.push(x);
                    g.battlefield.retain(|&y| y != x);
                    g.objects[x.0 as usize].zone = Zone::Graveyard;
                }
            }
        }
        swing(&mut g, &[(w, 2)]);
        run(&mut g, |g| {
            let t = Action::Target(on_obj(bears[2]));
            if can(g, t) {
                t
            } else {
                yes_or_first(g)
            }
        });
        assert_eq!(g.obj(bears[2]).zone, Zone::Exile);
        let mut blockable = false;
        while g.step != Step::Main2 {
            if g.pending == Pending::DeclareBlockers(2) {
                blockable |= can(
                    &g,
                    Action::Block {
                        blocker: spare,
                        attacker: w,
                    },
                );
                act(&mut g, Action::FinishBlocks);
            } else {
                act(&mut g, Action::PassPriority);
            }
        }
        assert_eq!(blockable, !islands, "defending player's Islands count");
        assert_eq!(life(&g), [40, 40, 35, 40]);
        // Still gone a full round later; back under seat 2 when the Whale dies.
        play_to_turn(&mut g, 7);
        assert_eq!(g.obj(bears[2]).zone, Zone::Exile);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![on_obj(w)]));
        assert_eq!(g.obj(bears[2]).zone, Zone::Battlefield);
        assert_eq!(g.obj(bears[2]).controller, 2);
    }
}

// --- D14 ---

/// Plays `land` from seat 0 and aims its enters trigger at seat 2.
fn pings_seat_2(land: &str) {
    let mut g = multi(4);
    let l = hand(&mut g, 0, land);
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        assert_eq!(player_targets(g), [1, 2, 3], "target opponent");
        Action::Target(seat(2))
    });
    assert_eq!(life(&g), [40, 40, 39, 40]);
}

#[test]
fn bristling_backwoods_4p_pings_only_seat_2() {
    pings_seat_2("Bristling Backwoods");
}

#[test]
fn vibranium_strike_gauntlets_4p_draw_for_you_on_a_hit_at_seat_2() {
    let mut g = multi(4);
    let bears = one_each(&mut g, "Grizzly Bears");
    let c = hand(&mut g, 0, "Vibranium Strike Gauntlets");
    cast_with(&mut g, c, |g| {
        assert_eq!(object_targets(g), [bears[0]], "a creature you control");
        first(g)
    });
    let all: Vec<(i32, i32)> = bears.iter().map(|&b| pt(&g, b)).collect();
    assert_eq!(all, [(5, 2), (2, 2), (2, 2), (2, 2)]);
    let h = hands(&g);
    swing(&mut g, &[(bears[0], 2)]);
    to_main2(&mut g, first);
    assert_eq!(life(&g), [40, 40, 35, 40]);
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
}

// --- D15 ---

#[test]
fn here_comes_a_new_hero_4p_seat_2_draws_and_you_copy_seat_3s_creature() {
    let mut g = multi(4);
    let bear = put(&mut g, 3, "Grizzly Bears");
    let c = hand(&mut g, 0, "Here Comes a New Hero!");
    let h = hands(&g);
    act(&mut g, Action::CastX(c, 2));
    assert_eq!(player_targets(&g), [0, 1, 2, 3]);
    act(&mut g, Action::Target(seat(2)));
    act(&mut g, Action::Target(on_obj(bear)));
    settle(&mut g);
    assert_eq!(hands(&g), [h[0] - 1, h[1], h[2] + 2, h[3]]);
    let n: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Grizzly Bears").len()).collect();
    assert_eq!(n, [1, 0, 0, 0]);
}

#[test]
fn capricious_sliver_4p_exiles_your_top_card_for_each_sliver_that_connects() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Capricious Sliver");
    let b = put(&mut g, 0, "Blade Sliver");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Blade Sliver");
    let libs = |g: &Game| -> Vec<usize> { (0..4).map(|p| g.players[p].library.len()).collect() };
    let before = libs(&g);
    let top: Vec<ObjId> = g.players[0].library.iter().rev().take(2).copied().collect();
    swing(&mut g, &[(c, 2), (b, 3), (bear, 1)]);
    to_main2(&mut g, first);
    assert!(life(&g)[1..].iter().all(|&l| l < 40));
    assert_eq!(libs(&g), [before[0] - 2, before[1], before[2], before[3]]);
    for &x in &top {
        assert_eq!(g.obj(x).zone, Zone::Exile);
        assert!(can(&g, Action::PlayLand(x)));
    }
    // "This turn" only, and only for you; seat 2's own Sliver doesn't have the ability.
    play_to_turn(&mut g, 5);
    assert!(!can(&g, Action::PlayLand(top[0])));
    let before = libs(&g);
    swing(&mut g, &[(theirs, 0)]);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(libs(&g), before);
    play_to_turn(&mut g, 7);
    assert!(top.iter().all(|&x| !can(&g, Action::PlayLand(x))));
}

#[test]
fn abraded_bluffs_4p_pings_only_seat_2() {
    pings_seat_2("Abraded Bluffs");
}

#[test]
fn rix_maadi_4p_every_player_discards_a_card_of_their_choice() {
    let mut g = multi(4);
    let r = put(&mut g, 0, "Rix Maadi, Dungeon Palace");
    let chosen: Vec<ObjId> = (0..4).map(|p| hand(&mut g, p, "Grizzly Bears")).collect();
    for p in 0..4 {
        hand(&mut g, p, "Sol Ring");
    }
    let (h, gy) = (hands(&g), graves(&g));
    act(&mut g, Action::Activate(r, 0));
    let mut asked = vec![];
    run(&mut g, choosing(vec![], chosen.clone(), &mut asked));
    assert_eq!(asked, [0, 1, 2, 3], "in turn order (CR 101.4)");
    for p in 0..4 {
        assert_eq!(hand_len(&g, p), h[p] - 1, "seat {p}");
        assert_eq!(graves(&g)[p], gy[p] + 1, "seat {p}");
        assert_eq!(g.obj(chosen[p]).zone, Zone::Graveyard, "seat {p}");
    }
}

#[test]
fn auron_4p_exiles_only_the_defending_players_creature() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Auron, Venerated Guardian");
    let bears = one_each(&mut g, "Grizzly Bears");
    swing(&mut g, &[(a, 2)]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(object_targets(&g), [bears[2]], "defending player's");
    run(&mut g, pick(vec![on_obj(bears[2])]));
    for p in 0..4 {
        assert_eq!(g.obj(bears[p]).zone == Zone::Battlefield, p != 2, "seat {p}");
    }
    to_main2(&mut g, first);
    // Exiled right round the table, then back to seat 2.
    play_to_turn(&mut g, 7);
    assert_eq!(g.obj(bears[2]).zone, Zone::Exile);
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![on_obj(a)]));
    assert_eq!(g.obj(bears[2]).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears[2]).controller, 2);
}

#[test]
fn voldaren_pariah_4p_only_seat_2_sacrifices_three_of_its_choice() {
    let mut g = multi(4);
    let v = put(&mut g, 0, "Voldaren Pariah");
    let food: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let mut theirs = vec![vec![]; 4];
    for p in 1..4 {
        theirs[p] = (0..5).map(|_| put(&mut g, p, "Grizzly Bears")).collect();
    }
    let give: Vec<ObjId> = [4, 2, 1].map(|i| theirs[2][i]).to_vec();
    act(&mut g, Action::Activate(v, 0));
    let mut asked = vec![];
    let mut offered = vec![];
    run(&mut g, |g| {
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.extend(player_targets(g));
        }
        let mut all = food.clone();
        all.extend(&give);
        choosing(vec![seat(2)], all, &mut asked)(g)
    });
    assert_eq!(offered, [1, 2, 3], "target opponent");
    assert_eq!(g.def_of(v).name, "Abolisher of Bloodlines");
    assert!(asked.iter().filter(|&&p| p == 2).count() == 3, "{asked:?}");
    assert!(!asked.contains(&1) && !asked.contains(&3), "{asked:?}");
    for p in 1..4 {
        for &x in &theirs[p] {
            let gone = give.contains(&x);
            assert_eq!(g.obj(x).zone == Zone::Graveyard, gone, "seat {p}");
        }
    }
}

#[test]
fn pilfered_plans_4p_mills_only_seat_2_and_you_draw() {
    let mut g = multi(4);
    let c = hand(&mut g, 0, "Pilfered Plans");
    let (h, gy) = (hands(&g), graves(&g));
    cast_with(&mut g, c, |g| {
        assert_eq!(player_targets(g), [0, 1, 2, 3], "target player");
        Action::Target(seat(2))
    });
    assert_eq!(hands(&g), [h[0] + 1, h[1], h[2], h[3]]);
    assert_eq!(graves(&g), [gy[0] + 1, gy[1], gy[2] + 2, gy[3]]);
}

// --- D16 ---

#[test]
fn spiteful_sliver_4p_its_controller_aims_the_damage() {
    let mut g = multi(4);
    let mine = put(&mut g, 0, "Spiteful Sliver");
    let bears = put(&mut g, 3, "Grizzly Bears");
    let walker = put(&mut g, 3, "Vivien on the Hunt");
    g.objects[walker.0 as usize].loyalty = 7; // put straight in, it has none
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    priority_to(&mut g, 1);
    let mut seen = vec![];
    // Seat 1 bolts seat 0's Sliver; seat 0 sends 3 at seat 2.
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(on_obj(mine)));
    run(&mut g, |g| {
        assert_eq!(g.pending, Pending::ChooseTarget(0), "the Sliver's controller");
        seen = player_targets(g);
        assert!(object_targets(g).contains(&walker) && !object_targets(g).contains(&bears));
        Action::Target(seat(2))
    });
    assert_eq!(seen, [0, 1, 2, 3], "target player");
    assert_eq!(life(&g), [40, 40, 37, 40]);
    // Seat 2's Slivers don't have seat 0's ability, only their own controller's.
    let mut g = multi(4);
    put(&mut g, 0, "Spiteful Sliver");
    let theirs = put(&mut g, 2, "Blade Sliver");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![on_obj(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(life(&g), [40; 4]);
}

#[test]
fn volcanic_fallout_4p_hits_every_player_and_creature() {
    let mut g = multi(4);
    let bears = one_each(&mut g, "Grizzly Bears");
    let angels = one_each(&mut g, "Serra Angel");
    let c = hand(&mut g, 0, "Volcanic Fallout");
    let counter = hand(&mut g, 2, "Counterspell");
    act(&mut g, Action::Cast(c));
    priority_to(&mut g, 2);
    act(&mut g, Action::Cast(counter));
    settle(&mut g);
    assert_eq!(life(&g), [38; 4]);
    for p in 0..4 {
        assert_eq!(g.obj(bears[p]).zone, Zone::Graveyard, "seat {p}");
        assert_eq!(g.obj(angels[p]).damage, 2, "seat {p}");
    }
}

#[test]
fn taste_of_death_4p_every_player_chooses_three() {
    let mut g = multi(4);
    let mut give = vec![];
    let mut keep = vec![];
    for p in 0..4 {
        keep.push(put(&mut g, p, "Grizzly Bears"));
        for _ in 0..3 {
            give.push(put(&mut g, p, "Grizzly Bears"));
        }
        keep.push(put(&mut g, p, "Grizzly Bears"));
    }
    let c = hand(&mut g, 0, "Taste of Death");
    let mut asked = vec![];
    cast_with(&mut g, c, choosing(vec![], give.clone(), &mut asked));
    assert_eq!(
        asked,
        [0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3],
        "each its own, in turn order"
    );
    assert!(give.iter().all(|&x| g.obj(x).zone == Zone::Graveyard));
    assert!(keep.iter().all(|&x| g.obj(x).zone == Zone::Battlefield));
    let food: Vec<usize> = (0..4).map(|p| tokens(&g, p, "Food").len()).collect();
    assert_eq!(food, [3, 0, 0, 0]);
}

#[test]
fn advanced_reconstruction_4p_burns_each_opponent_only_on_your_turns_and_graveyard() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Advanced Reconstruction");
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(life(&g), [40; 4]);
    // The other seats' turns: nothing milled, nothing exiled, nothing burnt.
    let lib = g.players[0].library.len();
    play_to_turn(&mut g, 4);
    let gy = graves(&g)[0]; // after seat 0's discard to hand size
    for turn in 4..7 {
        play_to_turn(&mut g, turn);
        assert_eq!(
            (graves(&g)[0], g.players[0].library.len()),
            (gy, lib),
            "turn {turn}"
        );
    }
    assert_eq!(life(&g), [40; 4]);
    // Seat 0's: mill one, exile one at random, 2 damage to each opponent.
    play_to_turn(&mut g, 7);
    assert_eq!(life(&g), [40, 38, 38, 38]);
    assert_eq!(g.players[0].library.len(), lib - 2, "milled one, drew one");
    assert_eq!(graves(&g)[0], gy);
    // Level 3, then seat 2 flashes back a card: not your graveyard, and no discount for seat 2.
    act(&mut g, Action::Activate(c, 1));
    settle(&mut g);
    let tapped = |g: &Game, p: usize| g.permanents(p).filter(|&x| g.obj(x).tapped).count();
    let gaze = graveyard(&mut g, 2, "Otherworldly Gaze");
    let t = tapped(&g, 2);
    priority_to(&mut g, 2);
    act(&mut g, Action::CastFlashback(gaze));
    settle(&mut g);
    assert_eq!(tapped(&g, 2), t + 2, "{{1}}{{U}}");
    assert_eq!(life(&g), [40, 38, 38, 38]);
    // Yours: 2 more to each opponent, and it costs {2} less.
    let gaze = graveyard(&mut g, 0, "Otherworldly Gaze");
    let t = tapped(&g, 0);
    priority_to(&mut g, 0);
    act(&mut g, Action::CastFlashback(gaze));
    settle(&mut g);
    assert_eq!(tapped(&g, 0), t + 1, "{{U}}");
    assert_eq!(life(&g), [40, 36, 36, 36]);
}
