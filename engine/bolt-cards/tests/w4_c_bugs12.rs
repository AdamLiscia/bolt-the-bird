//! Push 4, lane bugs12: rules fixes. Helpers copied from handoff/push4/test_helpers.rs.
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

/// A seat that isn't next to seat 0: the only opponent, or seat 2 of four.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Seat `p` attacks seat `q` with `c` at its next declare attackers step.
fn attack(g: &mut Game, p: usize, q: usize, c: ObjId) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    let a = if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    };
    act(g, a);
    act(g, Action::FinishAttacks);
}

/// Attaches `aura` to `to`.
fn attach(g: &mut Game, aura: ObjId, to: ObjId) {
    g.objects[aura.0 as usize].attached_to = Some((to, g.obj(to).zcc));
}

// ---------------------------------------------------------------- 1. Verity Circle

#[test]
fn verity_circle_sees_a_creature_tapped_by_an_ability_as_attackers_are_declared() {
    for n in [2, 4] {
        let mut g = multi(n);
        let circle = put(&mut g, 0, "Verity Circle");
        let attacker = put(&mut g, 1, "Grizzly Bears");
        let other = put(&mut g, 1, "Grizzly Bears");
        turn_of(&mut g, 4, 1);
        let before = g.players[0].hand.len();
        attack(&mut g, 1, 0, attacker);
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        assert_eq!(g.step, Step::DeclareAttackers);
        assert!(g.obj(attacker).tapped);
        assert_eq!(g.players[0].hand.len(), before, "declared as an attacker");
        act(&mut g, Action::Activate(circle, 0));
        run(&mut g, |g: &Game| {
            let target = Action::Target(Target::Object(other));
            if g.legal_actions().contains(&target) {
                target
            } else {
                yes_or_first(g)
            }
        });
        assert!(g.obj(other).tapped);
        assert_eq!(g.players[0].hand.len(), before + 1, "tapped by an ability");
    }
}

#[test]
#[ignore = "needs core-w4-bugs13"]
fn verity_circle_sees_the_myr_that_myr_battlesphere_taps() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = far(n);
        put(&mut g, q, "Verity Circle");
        let myr = put(&mut g, 0, "Changeling Outcast"); // a Myr
        let sphere = put(&mut g, 0, "Myr Battlesphere");
        let before = g.players[q].hand.len();
        attack(&mut g, 0, q, sphere);
        run(&mut g, |g: &Game| {
            let pick = Action::Pick(myr);
            if g.legal_actions().contains(&pick) {
                pick
            } else {
                yes_or_first(g)
            }
        });
        assert!(g.obj(myr).tapped);
        assert_eq!(
            g.players[q].hand.len(),
            before + 1,
            "the Myr, not the Battlesphere"
        );
    }
}

// ---------------------------------------------------------------- 4. Alhammarret's Archive with dredge

/// Seat 0 casts Thought Scour at seat 1 with an Archive out and Life from the Loam in the graveyard.
/// `answers`: whether to dredge each time it's asked. Returns (times asked, cards gained in hand).
fn scour_with_archive(n: usize, answers: &[bool]) -> (usize, usize) {
    let mut g = multi(n);
    put(&mut g, 0, "Alhammarret's Archive");
    let loam = graveyard(&mut g, 0, "Life from the Loam");
    let before = g.players[0].hand.len();
    let scour = hand(&mut g, 0, "Thought Scour");
    let mut asked = 0;
    cast_with(&mut g, scour, |g: &Game| {
        if matches!(g.decision, Some(Decision::Dredge { .. })) {
            asked += 1;
            if answers.get(asked - 1) == Some(&true) {
                Action::Pick(loam)
            } else {
                Action::No
            }
        } else {
            pick(vec![Target::Player(1)])(g)
        }
    });
    (asked, g.players[0].hand.len() - before)
}

/// CR 614.5: each of the Archive's two draws may be dredged instead, but isn't doubled again.
#[test]
fn alhammarrets_archive_doubles_once_when_dredge_is_declined() {
    for n in [2, 4] {
        assert_eq!(
            scour_with_archive(n, &[]),
            (3, 2),
            "the draw, then each of the two"
        );
    }
}

#[test]
fn alhammarrets_archive_doubles_once_when_one_of_its_draws_is_dredged() {
    for n in [2, 4] {
        // The Loam comes back instead of the first of the two; the other is one card, not two.
        assert_eq!(scour_with_archive(n, &[false, true]), (2, 2));
        // Dredged before the Archive could apply: no draw is left.
        assert_eq!(scour_with_archive(n, &[true]), (1, 1));
    }
}

#[test]
fn alhammarrets_archive_doubles_each_of_two_draws() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Alhammarret's Archive");
        graveyard(&mut g, 0, "Life from the Loam");
        let before = g.players[0].hand.len();
        for want in [4, 8] {
            let divination = hand(&mut g, 0, "Divination");
            cast_with(&mut g, divination, no_or_first);
            assert_eq!(g.players[0].hand.len(), before + want, "declined every time");
        }
    }
}

// ---------------------------------------------------------------- 5. Token copies: "those tokens plus ..."

/// Seat 0's tokens as it copies its Grizzly Bears, once or (kicked) five times:
/// (Bears, Squirrels, Foods).
fn copied(n: usize, kicked: bool, with: &[&str]) -> (usize, usize, usize) {
    let mut g = multi(n);
    for name in with {
        put(&mut g, 0, name);
    }
    put(&mut g, n - 1, "Peregrin Took"); // another player's doesn't apply
    let bears = put(&mut g, 0, "Grizzly Bears");
    let rite = hand(&mut g, 0, "Rite of Replication");
    let cast = if kicked {
        Action::CastKicked(rite)
    } else {
        Action::Cast(rite)
    };
    act(&mut g, cast);
    run(&mut g, pick(vec![Target::Object(bears)]));
    for q in 1..n {
        assert!(tokens(&g, q, "Food").is_empty() && tokens(&g, q, "Squirrel").is_empty());
    }
    let count = |name| tokens(&g, 0, name).len();
    (count("Grizzly Bears"), count("Squirrel"), count("Food"))
}

#[test]
fn token_copies_come_with_chatterfangs_and_peregrin_tooks_extras() {
    let both = ["Chatterfang, Squirrel General", "Peregrin Took"];
    for n in [2, 4] {
        assert_eq!(copied(n, false, &[]), (1, 0, 0));
        assert_eq!(copied(n, false, &both), (1, 1, 1));
        // One event: a Squirrel for each of the five, but one Food.
        assert_eq!(copied(n, true, &both), (5, 5, 1));
    }
}

#[test]
fn a_doubler_doesnt_double_chatterfangs_squirrels_twice_for_token_copies() {
    let with = ["Chatterfang, Squirrel General", "Parallel Lives"];
    for n in [2, 4] {
        assert_eq!(copied(n, false, &with), (2, 2, 0));
    }
}

#[test]
fn a_token_copy_of_peregrin_took_adds_nothing_to_its_own_creation() {
    for n in [2, 4] {
        let mut g = multi(n);
        let took = put(&mut g, n - 1, "Peregrin Took");
        let rite = hand(&mut g, 0, "Rite of Replication");
        cast_with(&mut g, rite, pick(vec![Target::Object(took)]));
        assert_eq!(tokens(&g, 0, "Peregrin Took").len(), 1);
        assert!(tokens(&g, 0, "Food").is_empty());
    }
}

// ---------------------------------------------------------------- 6. Surveil (already right: lane K)

/// CR 701.25a: the kept cards go back on top in any order. Fixed by lane K before this lane.
#[test]
fn surveil_asks_for_the_order_of_the_kept_cards() {
    for n in [2, 4] {
        for swap in [false, true] {
            let mut g = multi(n);
            let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
            let ring = g.add_card(0, cid("Sol Ring"), Zone::Library);
            let elves = g.add_card(0, cid("Llanowar Elves"), Zone::Library); // the top card
            let gaze = hand(&mut g, 0, "Otherworldly Gaze");
            act(&mut g, Action::Cast(gaze));
            advance(&mut g, |g| matches!(g.decision, Some(Decision::Surveil { .. })));
            for a in [Action::No, Action::Yes, Action::No] {
                act(&mut g, a); // the Ring to the graveyard
            }
            assert!(
                matches!(g.decision, Some(Decision::ScryOrder { .. })),
                "{:?}",
                g.decision
            );
            let (top, next) = if swap { (bears, elves) } else { (elves, bears) };
            act(&mut g, Action::Pick(top));
            settle(&mut g);
            assert_eq!(g.obj(ring).zone, Zone::Graveyard);
            assert!(g.players[0].library.ends_with(&[next, top]));
        }
    }
}
