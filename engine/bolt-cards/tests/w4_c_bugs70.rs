//! Push 4 core, lane bugs70: a control effect that lasts for good, over older ones that end
//! (bolt-core/src/game/w4c_bugs70.rs; CR 613.7, 611.2a, 800.4a), at two and four seats. Helpers copied from
//! w4_c_bugs64.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::{Chosen, StackItem, MAX_SEATS};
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
/// turn 3, every player with twelve of each basic land: enough for every spell a test casts in one
/// turn, however the generic mana is paid. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 12)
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

// ---- this lane's helpers ----

const BEAR: &str = "Grizzly Bears";
const ANGEL: &str = "Serra Angel";

fn at(g: &Game, x: ObjId) -> (Zone, usize) {
    (g.obj(x).zone, g.obj(x).controller)
}

/// Passes until `q` has priority with the stack as it is.
fn to_priority(g: &mut Game, q: usize) {
    let below = g.items.len();
    while g.pending != Pending::Priority(q) {
        act(g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), below, "something resolved");
}

/// `q` casts `name` at `x` (`cast` makes the action of the card), and only that resolves.
fn at_target(g: &mut Game, q: usize, name: &str, x: ObjId, cast: fn(ObjId) -> Action) {
    let c = hand(g, q, name);
    to_priority(g, q);
    let below = g.items.len();
    act(g, cast(c));
    if matches!(g.pending, Pending::ChooseTarget(_)) {
        act(g, Action::Target(obj(x)));
    }
    let mut guard = 0;
    while g.items.len() > below || !g.triggered.is_empty() {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `q`'s "until end of turn" control of `x`.
fn seize(g: &mut Game, q: usize, x: ObjId) {
    at_target(g, q, "Word of Seizing", x, Action::Cast);
    assert_eq!(at(g, x), (Zone::Battlefield, q));
}

/// `q`'s control of `x`, a bear, for good.
fn charm(g: &mut Game, q: usize, x: ObjId) {
    at_target(g, q, "Entrancing Melody", x, |c| Action::CastX(c, 2));
    assert_eq!(at(g, x), (Zone::Battlefield, q));
}

/// Until the turn after this one has reached its first main phase.
fn next_turn(g: &mut Game) {
    let turn = g.turn;
    advance(g, |g| {
        g.turn == turn + 1 && g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

/// `q` takes `x`, a creature, for good and at instant speed: Captivating Vampire.
fn vampires(g: &mut Game, q: usize, x: ObjId) {
    let lord = put(g, q, "Captivating Vampire");
    let five: Vec<ObjId> = (0..5).map(|_| put(g, q, "Vampire Nighthawk")).collect();
    to_priority(g, q);
    let below = g.items.len();
    act(g, Action::ActivateWith(lord, 0, five[0]));
    let mut next = five[1..].iter();
    let mut guard = 0;
    while g.items.len() > below || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(x)),
            Pending::Decide(_) => Action::Pick(*next.next().expect("another Vampire")),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
    assert!(five.iter().all(|&v| g.obj(v).tapped));
    assert_eq!(at(g, x), (Zone::Battlefield, q));
}

/// Seat 1's `x` under "until end of turn" effects, for seat 0 to take from the last one's player. At two
/// seats that's its owner again, taking it back from seat 0: only so does the wrong end show there.
/// Returns who has it now.
fn lent(g: &mut Game, x: ObjId) -> usize {
    if g.n_players() == 2 {
        seize(g, 0, x);
        seize(g, 1, x);
        1
    } else {
        seize(g, 3, x);
        3
    }
}

/// `x` is `q`'s now, and still a turn later.
fn stays(g: &mut Game, x: ObjId, q: usize, what: &str) {
    let n = g.n_players();
    assert_eq!(at(g, x), (Zone::Battlefield, q), "{what}, {n} seats");
    next_turn(g);
    assert_eq!(
        at(g, x),
        (Zone::Battlefield, q),
        "{what}, {n} seats, a turn later"
    );
}

/// Seat 0 casts `name` from hand, answering with `f`; everything resolves.
fn casts(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) {
    to_priority(g, 0);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
}

/// Destroys `x`.
fn destroy(g: &mut Game, name: &str, x: ObjId) {
    at_target(g, 0, name, x, Action::Cast);
    settle(g);
    assert_ne!(g.obj(x).zone, Zone::Battlefield, "{name}");
}

/// Seat 0's `a` attacks seat `q`, unblocked; until the second main phase.
fn attack(g: &mut Game, a: ObjId, q: usize) {
    while g.pending != Pending::DeclareAttackers(0) {
        act(g, Action::PassPriority);
    }
    let multi = g.multi_combat;
    act(
        g,
        if multi {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        },
    );
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(_))
    });
}

// ---- for good, over "until end of turn" ----

/// Captivating Vampire, for another player (four seats) and for the one who has it until end of turn.
#[test]
fn captivating_vampire_keeps_what_was_lent_until_end_of_turn() {
    for n in [2, 4] {
        for q in 0..n {
            let mut g = multi(n);
            let x = put(&mut g, 1, BEAR);
            seize(&mut g, 0, x);
            vampires(&mut g, q, x);
            stays(&mut g, x, q, "Captivating Vampire");
            assert!(g.has_subtype(x, "Vampire"));
        }
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        lent(&mut g, x);
        vampires(&mut g, 0, x);
        stays(&mut g, x, 0, "Captivating Vampire");
    }
}

/// Entrancing Melody on what its caster has until end of turn: it's theirs for good.
#[test]
fn a_second_effect_for_the_same_player_counts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        charm(&mut g, 0, x);
        stays(&mut g, x, 0, "Entrancing Melody");
    }
}

#[test]
fn karrthus_keeps_the_dragons_it_took() {
    for n in [2, 4] {
        for twice in [false, true] {
            let mut g = multi(n);
            let x = put(&mut g, 1, "Shivan Dragon");
            if twice {
                seize(&mut g, 0, x);
            } else {
                lent(&mut g, x);
            }
            casts(&mut g, "Karrthus, Tyrant of Jund", first);
            stays(&mut g, x, 0, "Karrthus");
        }
    }
}

#[test]
fn emrakul_keeps_the_creatures_it_took() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        let from = lent(&mut g, x);
        casts(
            &mut g,
            "Emrakul, the World Anew",
            pick(vec![Target::Player(from)]),
        );
        stays(&mut g, x, 0, "Emrakul");
    }
}

#[test]
fn blatant_thievery_keeps_what_it_took() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, "Sol Ring");
        lent(&mut g, x);
        casts(&mut g, "Blatant Thievery", pick(vec![obj(x)]));
        stays(&mut g, x, 0, "Blatant Thievery");
    }
}

#[test]
fn gilded_drakes_exchange_lasts() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        let from = lent(&mut g, x);
        casts(&mut g, "Gilded Drake", pick(vec![obj(x)]));
        let drake = named(&g, from, "Gilded Drake")[0];
        stays(&mut g, x, 0, "Gilded Drake");
        assert_eq!(at(&g, drake), (Zone::Battlefield, from));
    }
}

#[test]
fn expropriate_keeps_what_it_took() {
    for n in [2, 4] {
        for twice in [false, true] {
            let mut g = multi(n);
            let x = put(&mut g, 1, "Sol Ring");
            if twice {
                seize(&mut g, 0, x);
            } else {
                lent(&mut g, x);
            }
            casts(&mut g, "Expropriate", |g| match (&g.pending, &g.decision) {
                // Seat 1 votes money: a permanent it owns.
                (Pending::Decide(1), Some(Decision::ExpropriateVote { .. })) => Action::No,
                (_, Some(Decision::ExpropriateVote { .. })) => Action::Yes,
                (_, Some(Decision::ExpropriatePick { .. })) => Action::Pick(x),
                _ => first(g),
            });
            stays(&mut g, x, 0, "Expropriate");
        }
    }
}

/// "Each player gains control of all creatures they own": also of one its owner has only until end of turn.
#[test]
fn homeward_path_gives_creatures_back_for_good() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        charm(&mut g, 0, x);
        seize(&mut g, n - 1, x);
        let path = put(&mut g, 0, "Homeward Path");
        act(&mut g, Action::Activate(path, 0));
        settle(&mut g);
        stays(&mut g, x, 1, "Homeward Path");
    }
}

#[test]
fn wishclaw_talisman_stays_with_the_opponent() {
    for n in [2, 4] {
        let mut g = multi(n);
        // Whose it is: at two seats the opponent must be somebody it doesn't go back to anyway.
        let (owner, to) = if n == 2 { (0, 1) } else { (1, 2) };
        let x = put(&mut g, owner, "Wishclaw Talisman");
        g.objects[x.0 as usize].kind_counters = 3;
        if n == 2 {
            seize(&mut g, 1, x);
        }
        seize(&mut g, 0, x);
        act(&mut g, Action::Activate(x, 0));
        run(&mut g, |g| {
            let a = Action::ChoosePlayer(to);
            if g.legal_actions().contains(&a) {
                a
            } else {
                first(g)
            }
        });
        stays(&mut g, x, to, "Wishclaw Talisman");
    }
}

#[test]
fn hellkite_tyrant_and_coveted_jewel_keep_what_changed_hands_in_combat() {
    for n in [2, 4] {
        let mut g = multi(n);
        let kite = put(&mut g, 0, "Hellkite Tyrant");
        let x = put(&mut g, 1, "Sol Ring");
        let from = lent(&mut g, x);
        attack(&mut g, kite, from);
        stays(&mut g, x, 0, "Hellkite Tyrant");

        let mut g = multi(n);
        let bear = put(&mut g, 0, BEAR);
        let x = put(&mut g, 1, "Coveted Jewel");
        let from = lent(&mut g, x);
        attack(&mut g, bear, from);
        stays(&mut g, x, 0, "Coveted Jewel");
    }
}

/// Its upkeep takes a land for good that somebody has only until end of turn.
#[test]
fn herald_of_leshrac_keeps_the_land_it_took() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Herald of Leshrac");
        let x = put(&mut g, 1, "Swamp");
        g.start_turn(g.turn + n as u32, 0);
        while g.step != Step::Upkeep || g.items.is_empty() {
            assert!(g.step != Step::Main1, "no upkeep trigger");
            act(&mut g, Action::PassPriority);
        }
        lent(&mut g, x);
        run(&mut g, |g| {
            let a = Action::Pick(x);
            if g.legal_actions().contains(&a) {
                a
            } else {
                first(g)
            }
        });
        stays(&mut g, x, 0, "Herald of Leshrac");
    }
}

/// A newer "until end of turn" effect still ends, and it goes back to who has it for good.
#[test]
fn a_newer_temporary_effect_ends_over_a_lasting_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, n - 1, x);
        vampires(&mut g, 0, x);
        seize(&mut g, n - 1, x);
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{n} seats");
    }
}

/// Reins of Power's own effect is temporary: what its caster had only until end of turn is its owner's then.
#[test]
fn reins_of_power_does_not_make_an_older_loan_last() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        let mine = put(&mut g, 0, ANGEL);
        seize(&mut g, 0, x);
        let q = n / 2; // seat 1 or 2
        casts(&mut g, "Reins of Power", pick(vec![Target::Player(q)]));
        assert_eq!((at(&g, x).1, at(&g, mine).1), (q, q));
        next_turn(&mut g);
        assert_eq!((at(&g, x).1, at(&g, mine).1), (1, 0), "{n} seats");
    }
}

// ---- for good, over "for as long as" ----

/// Sower of Temptation and Shield Broker: their end, later, changes nothing.
#[test]
fn a_source_that_goes_away_takes_nothing_back() {
    for n in [2, 4] {
        for q in 0..n {
            let mut g = multi(n);
            let x = put(&mut g, 1, BEAR);
            casts(&mut g, "Sower of Temptation", pick(vec![obj(x)]));
            assert_eq!(at(&g, x), (Zone::Battlefield, 0));
            vampires(&mut g, q, x);
            let sower = named(&g, 0, "Sower of Temptation")[0];
            destroy(&mut g, "Lightning Bolt", sower);
            stays(&mut g, x, q, "Sower of Temptation");

            let mut g = multi(n);
            let x = put(&mut g, 1, BEAR);
            casts(&mut g, "Shield Broker", pick(vec![obj(x)]));
            assert_eq!(at(&g, x), (Zone::Battlefield, 0));
            vampires(&mut g, q, x);
            at_target(&mut g, 0, "Lightning Bolt", x, Action::Cast);
            assert_eq!(g.obj(x).shield_counters, 0, "used up");
            stays(&mut g, x, q, "Shield Broker");
        }
    }
}

/// Control Magic doesn't take it again while it's on it, nor give it back when it goes.
#[test]
fn an_older_aura_takes_nothing_back() {
    for n in [2, 4] {
        for q in 0..n {
            let mut g = multi(n);
            let x = put(&mut g, 1, BEAR);
            at_target(&mut g, 0, "Control Magic", x, Action::Cast);
            assert_eq!(at(&g, x), (Zone::Battlefield, 0));
            vampires(&mut g, q, x);
            settle(&mut g);
            stays(&mut g, x, q, "Control Magic");
            advance(&mut g, |g| {
                g.active == 0 && g.step == Step::Main1 && g.pending == Pending::Priority(0)
            });
            let aura = named(&g, 0, "Control Magic")[0];
            assert_eq!(at(&g, x), (Zone::Battlefield, q), "{n} seats");
            destroy(&mut g, "Disenchant", aura);
            stays(&mut g, x, q, "without Control Magic");
        }
    }
}

/// A newer Aura does take it, and it goes back to who had it for good.
#[test]
fn a_newer_aura_takes_it_and_gives_it_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        at_target(&mut g, 0, "Control Magic", x, Action::Cast);
        let q = n - 1;
        vampires(&mut g, q, x);
        let old = named(&g, 0, "Control Magic");
        at_target(&mut g, 0, "Control Magic", x, Action::Cast);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0));
        let new: Vec<ObjId> = named(&g, 0, "Control Magic")
            .into_iter()
            .filter(|a| !old.contains(a))
            .collect();
        destroy(&mut g, "Disenchant", new[0]);
        stays(&mut g, x, q, "the newer Control Magic is gone");
    }
}

/// Treasure Nabber's "until the end of your next turn" ends under Blatant Thievery's effect.
#[test]
fn treasure_nabbers_end_takes_nothing_back() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        let owner = if n == 2 { 0 } else { 1 };
        put(&mut g, q, "Treasure Nabber");
        let x = put(&mut g, owner, "Sol Ring");
        to_priority(&mut g, owner);
        g.manual_mana[owner] = true;
        act(&mut g, Action::TapForMana(x, 5));
        g.manual_mana[owner] = false;
        settle(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, q), "Treasure Nabber");
        casts(&mut g, "Blatant Thievery", pick(vec![obj(x)]));
        for _ in 0..=n {
            stays(&mut g, x, 0, "Treasure Nabber");
        }
    }
}

// ---- temporary effects among themselves ----

/// Seat 0, with priority, destroys its Sower of Temptation.
fn sower_dies(g: &mut Game) {
    let sower = named(g, 0, "Sower of Temptation")[0];
    destroy(g, "Lightning Bolt", sower);
}

/// Sower of Temptation on what its player has until end of turn: it's theirs as long as Sower is there.
#[test]
fn sower_of_temptation_outlasts_its_players_own_loan() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        casts(&mut g, "Sower of Temptation", pick(vec![obj(x)]));
        stays(&mut g, x, 0, "Sower of Temptation");
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        sower_dies(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats, without Sower");
        // Sower dies the same turn: the loan goes on until its own end.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        casts(&mut g, "Sower of Temptation", pick(vec![obj(x)]));
        sower_dies(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{n} seats, still lent");
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats");
    }
}

/// The other way round: the loan is the newer one, and Sower or the shield is gone before it ends.
#[test]
fn a_loan_outlasts_its_players_own_sower_or_broker() {
    for n in [2, 4] {
        for (name, other) in [("Sower of Temptation", false), ("Shield Broker", true)] {
            for gone in [false, true] {
                let mut g = multi(n);
                let x = put(&mut g, 1, BEAR);
                casts(&mut g, name, pick(vec![obj(x)]));
                seize(&mut g, 0, x);
                if gone {
                    let hit = if other { x } else { named(&g, 0, name)[0] };
                    at_target(&mut g, 0, "Lightning Bolt", hit, Action::Cast);
                    assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{name}, {n} seats, still lent");
                }
                next_turn(&mut g);
                let q = usize::from(gone);
                assert_eq!(
                    at(&g, x),
                    (Zone::Battlefield, q),
                    "{name}, {n} seats, gone: {gone}"
                );
            }
        }
    }
}

/// Roil Elemental, "for as long as you control this creature", on a loan.
#[test]
fn roil_elemental_outlasts_its_players_own_loan() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        let roil = put(&mut g, 0, "Roil Elemental");
        seize(&mut g, 0, x);
        let land = hand(&mut g, 0, "Forest");
        act(&mut g, Action::PlayLand(land));
        run(&mut g, |g| {
            let a = Action::Target(obj(x));
            if g.legal_actions().contains(&a) {
                a
            } else {
                yes_or_first(g)
            }
        });
        stays(&mut g, x, 0, "Roil Elemental");
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        destroy(&mut g, "Murder", roil);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats");
    }
}

/// Control Magic on a loan: the owner doesn't have it in between, so their untap step leaves it tapped.
#[test]
fn control_magic_takes_over_from_its_players_own_loan() {
    for n in [2, 4] {
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        at_target(&mut g, 0, "Control Magic", x, Action::Cast);
        g.objects[x.0 as usize].tapped = true;
        stays(&mut g, x, 0, "Control Magic");
        assert_eq!(g.active, 1);
        assert!(g.obj(x).tapped, "{n} seats: not seat 1's to untap");
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let aura = named(&g, 0, "Control Magic")[0];
        destroy(&mut g, "Disenchant", aura);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats");
    }
}

/// Different players: a loan that ends under Sower's newer effect gives nothing back, and Sower's end
/// under a newer loan doesn't either (CR 613.7).
#[test]
fn an_effect_that_ends_under_a_newer_one_changes_nothing() {
    for n in [2, 4] {
        // At two seats seat 0 lends it first, or seat 1's loan would be on its own creature.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        lent(&mut g, x);
        casts(&mut g, "Sower of Temptation", pick(vec![obj(x)]));
        stays(&mut g, x, 0, "a loan under Sower");
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        sower_dies(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats");

        let mut g = multi(n);
        let owner = if n == 2 { 0 } else { 1 };
        let x = put(&mut g, owner, BEAR);
        if n == 2 {
            seize(&mut g, 1, x);
        }
        casts(&mut g, "Sower of Temptation", pick(vec![obj(x)]));
        seize(&mut g, n - 1, x);
        sower_dies(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, n - 1), "{n} seats, the newer loan");
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, owner), "{n} seats, all over");
    }
}

/// Both of seat 0's effects end when they leave; when somebody else over them does, both go on.
#[test]
fn a_loan_and_a_sower_of_one_player_when_somebody_leaves() {
    for n in [3, 4] {
        let start = || {
            let mut g = multi(n);
            let x = put(&mut g, 1, BEAR);
            seize(&mut g, 0, x);
            casts(&mut g, "Sower of Temptation", pick(vec![obj(x)]));
            (g, x)
        };
        let (mut g, x) = start();
        g.concede(0);
        stays(&mut g, x, 1, "both the leaver's");
        for lasting in [false, true] {
            let (mut g, x) = start();
            if lasting {
                vampires(&mut g, 2, x);
            } else {
                seize(&mut g, 2, x);
            }
            g.concede(2);
            stays(&mut g, x, 0, "Sower goes on");
            advance(&mut g, |g| g.pending == Pending::Priority(0));
            sower_dies(&mut g);
            assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats, lasting: {lasting}");
        }
    }
}

// ---- the lasting effect's player leaves (CR 800.4a) ----

/// What was under it goes on until its own end.
#[test]
fn an_older_effect_applies_again_when_the_lasting_ones_player_leaves() {
    for n in [3, 4] {
        // This turn: seat 0 has it until end of turn.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        vampires(&mut g, 2, x);
        g.concede(2);
        assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{n} seats");
        next_turn(&mut g);
        assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{n} seats");
        // A turn later that effect is over.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        vampires(&mut g, 2, x);
        next_turn(&mut g);
        g.concede(2);
        stays(&mut g, x, 1, "after the loan");
        // Both effects are the leaver's.
        let mut g = multi(n);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        vampires(&mut g, 0, x);
        g.concede(0);
        stays(&mut g, x, 1, "both the leaver's");
    }
}

/// The same for an Aura, still there or not, and for Sower of Temptation.
#[test]
fn an_older_aura_or_source_applies_again_if_it_is_still_there() {
    for n in [3, 4] {
        for (name, kill) in [
            ("Control Magic", "Disenchant"),
            ("Sower of Temptation", "Lightning Bolt"),
        ] {
            for gone in [false, true] {
                let mut g = multi(n);
                let x = put(&mut g, 1, BEAR);
                casts(&mut g, name, pick(vec![obj(x)]));
                assert_eq!(at(&g, x), (Zone::Battlefield, 0), "{name}");
                let src = named(&g, 0, name)[0];
                vampires(&mut g, 2, x);
                if gone {
                    destroy(&mut g, kill, src);
                }
                g.concede(2);
                settle(&mut g);
                stays(&mut g, x, usize::from(gone), name);
                if !gone {
                    advance(&mut g, |g| g.active == 0 && g.pending == Pending::Priority(0));
                    destroy(&mut g, kill, src);
                    assert_eq!(at(&g, x), (Zone::Battlefield, 1), "{name}");
                }
            }
        }
    }
}

/// Two lasting effects over a loan: each goes on without the other, and the loan only without both.
#[test]
fn two_lasting_effects_over_a_loan() {
    let game = || {
        let mut g = multi(4);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        vampires(&mut g, 2, x);
        vampires(&mut g, 3, x);
        (g, x)
    };
    let (mut g, x) = game();
    g.concede(3);
    stays(&mut g, x, 2, "seat 3 left");
    let (mut g, x) = game();
    g.concede(2);
    stays(&mut g, x, 3, "seat 2 left");
    let (mut g, x) = game();
    g.concede(2);
    g.concede(3);
    assert_eq!(at(&g, x), (Zone::Battlefield, 0));
    next_turn(&mut g);
    assert_eq!(at(&g, x), (Zone::Battlefield, 1));
}

/// Seat 0 has it until end of turn and then for good, seat 2 until end of turn over both: whoever else
/// leaves, it's seat 0's again and stays so.
#[test]
fn a_loan_and_a_lasting_effect_of_one_player() {
    for leaver in [2, 3] {
        let mut g = multi(4);
        let x = put(&mut g, 1, BEAR);
        seize(&mut g, 0, x);
        vampires(&mut g, 0, x);
        seize(&mut g, 2, x);
        g.concede(leaver);
        if leaver == 3 {
            assert_eq!(at(&g, x), (Zone::Battlefield, 2));
            next_turn(&mut g);
        }
        stays(&mut g, x, 0, "seat 0's lasting effect");
    }
}
