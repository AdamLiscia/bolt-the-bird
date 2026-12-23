//! Push 4, lane bugs14: explore, mill and surveil, Saga chapters, free casts, Tree of Perdition,
//! the second main phase. Code in bolt-core's game/w4c_bugs14.rs.
//! Helpers copied from handoff/push4/test_helpers.rs.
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
use common::act;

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

// ---- helpers of this lane ----

/// A card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Seat 0 attacks `q` with `a` alone.
fn attack(g: &mut Game, a: ObjId, q: usize) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
    let one = if g.n_players() > 2 {
        Action::AttackPlayer(a, q)
    } else {
        Action::Attack(a)
    };
    act(g, one);
    act(g, Action::FinishAttacks);
}

/// The seat that isn't next to seat 0 when there is one.
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Goes on until something is on the stack, targeting `x` when asked for a target.
fn until_stack(g: &mut Game, x: ObjId) {
    let mut guard = 0;
    while g.items.is_empty() {
        guard += 1;
        assert!(guard < 200, "nothing went on the stack: {:?}", g.pending);
        let at = Action::Target(Target::Object(x));
        let a = match g.pending {
            Pending::ChooseTarget(_) if can(g, at) => at,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// How seat 0 may cast `c` from its graveyard with a permission (Raul), if it may.
fn way(g: &Game, c: ObjId) -> Option<Action> {
    g.legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::CastFromGraveyardAs(x, k) if x == c && k >= bolt_core::W3CE_WAY))
}

// ---- 1. Explore ----
//
// CR 701.44a: "Certain spells and abilities instruct a permanent to explore. To do so, that
// permanent's controller reveals the top card of their library. If a land card is revealed this way,
// that player puts that card into their hand. Otherwise, that player puts a +1/+1 counter on the
// exploring permanent and may put the revealed card into their graveyard."
// CR 701.17a: "For a player to mill a number of cards, that player puts that many cards from the top
// of their library into their graveyard." Exploring says "put", not "mill": it doesn't mill.
// CR 701.44b: "A permanent 'explores' after the process described in rule 701.44a is complete, even
// if some or all of those actions were impossible."
// CR 701.44c: "If a permanent is no longer on the battlefield as an effect instructs it to explore,
// its last known information is used to determine which object explored and who controlled it."

/// Every script that explores.
const EXPLORERS: [&str; 6] = [
    "Map",
    "Path of Discovery",
    "Captain Kathryn Janeway",
    "Francisco, Fowl Marauder",
    "Lieutenant Hikaru Sulu",
    "Seasoned Dungeoneer",
];

/// Puts seat 0's "[it] explores" from `name` on the stack; returns the creature that will explore.
fn exploring(g: &mut Game, name: &str) -> ObjId {
    let q = far(g.n_players());
    let x = match name {
        "Map" => {
            let elf = put(g, 0, "Llanowar Elves");
            let defs = set("CMD").unwrap().defs.clone();
            let map = defs.iter().position(|d| d.token && d.name == "Map").expect("Map");
            let map = g.add_card(0, map, Zone::Battlefield);
            act(g, Action::Activate(map, 0));
            elf
        }
        "Path of Discovery" | "Captain Kathryn Janeway" => {
            put(g, 0, name);
            let elf = hand(g, 0, "Llanowar Elves");
            act(g, Action::Cast(elf));
            while zone(g, elf) != Zone::Battlefield {
                act(g, Action::PassPriority);
            }
            elf
        }
        _ => {
            let x = put(g, 0, name);
            attack(g, x, q);
            x
        }
    };
    until_stack(g, x);
    assert_eq!(g.items.len(), 1, "{name}");
    x
}

/// Resolves the stack with `answer` to the yes or no questions; returns how many there were.
fn answered(g: &mut Game, answer: Action) -> usize {
    let mut asked = 0;
    run(g, |g| {
        if can(g, answer) {
            asked += 1;
            return answer;
        }
        first(g)
    });
    asked
}

#[test]
fn exploring_puts_the_card_into_the_graveyard_once_or_leaves_it() {
    for n in [2, 4] {
        for name in EXPLORERS {
            for (answer, to) in [(Action::Yes, Zone::Graveyard), (Action::No, Zone::Library)] {
                let mut g = multi(n);
                let x = exploring(&mut g, name);
                let below = library(&mut g, 0, "Shivan Dragon");
                let top = library(&mut g, 0, "Shivan Dragon");
                let (cards, hand) = (g.players[0].library.len(), g.players[0].hand.len());
                assert_eq!(answered(&mut g, answer), 1, "{name}, {n} seats: one question");
                assert_eq!(zone(&g, top), to, "{name}, {n} seats, {answer:?}");
                assert_eq!(zone(&g, below), Zone::Library, "{name}: only the top card");
                let gone = usize::from(answer == Action::Yes);
                assert_eq!(g.players[0].library.len(), cards - gone, "{name}");
                assert_eq!(g.players[0].hand.len(), hand, "{name}");
                assert_eq!(g.obj(x).counters, 1, "{name}");
            }
        }
    }
}

#[test]
fn exploring_puts_a_land_into_the_hand() {
    for n in [2, 4] {
        for name in EXPLORERS {
            let mut g = multi(n);
            let x = exploring(&mut g, name);
            let top = library(&mut g, 0, "Forest");
            let below = g.players[0].library.len() - 1;
            assert_eq!(answered(&mut g, Action::Yes), 0, "{name}: nothing to ask");
            assert_eq!(zone(&g, top), Zone::Hand, "{name}");
            assert_eq!(g.players[0].library.len(), below, "{name}");
            assert_eq!(g.obj(x).counters, 0, "{name}");
        }
    }
}

/// Seat 0's cards that trigger when cards are milled.
fn mill_watchers(g: &mut Game) -> ObjId {
    put(g, 0, "Zellix, Sanity Flayer");
    put(g, 0, "Screeching Scorchbeast");
    put(g, 0, "Mirelurk Queen")
}

/// Whether they triggered: a Horror, Zombie Mutants, and a card and a counter for the Queen.
fn milled(g: &Game, queen: ObjId) -> bool {
    let horrors = tokens(g, 0, "Horror").len();
    let mutants = tokens(g, 0, "Zombie Mutant").len();
    let grown = g.obj(queen).counters;
    let all = horrors > 0 && mutants > 0 && grown > 0;
    assert!(
        all || (horrors, mutants, grown) == (0, 0, 0),
        "{horrors} {mutants} {grown}"
    );
    all
}

#[test]
fn exploring_isnt_milling() {
    for n in [2, 4] {
        for name in EXPLORERS {
            let mut g = multi(n);
            let queen = mill_watchers(&mut g);
            exploring(&mut g, name);
            let top = library(&mut g, 0, "Shivan Dragon");
            answered(&mut g, Action::Yes);
            assert_eq!(zone(&g, top), Zone::Graveyard, "{name}");
            assert!(!milled(&g, queen), "{name}");
        }
    }
}

#[test]
fn a_creature_that_left_still_explores() {
    for n in [2, 4] {
        for name in EXPLORERS {
            for (answer, to) in [(Action::Yes, Zone::Graveyard), (Action::No, Zone::Library)] {
                let mut g = multi(n);
                let x = exploring(&mut g, name);
                // Another player kills it in response.
                let q = far(n);
                while g.pending != Pending::Priority(q) {
                    act(&mut g, Action::PassPriority);
                }
                let murder = hand(&mut g, q, "Murder");
                act(&mut g, Action::Cast(murder));
                act(&mut g, Action::Target(Target::Object(x)));
                while zone(&g, murder) == Zone::Stack {
                    act(&mut g, Action::PassPriority);
                }
                assert_ne!(zone(&g, x), Zone::Battlefield, "{name}");
                let top = library(&mut g, 0, "Shivan Dragon");
                let mut land = g.clone();
                let asked = answered(&mut g, answer);
                // A target that's gone: the ability doesn't resolve at all (CR 608.2b).
                let targeted = matches!(name, "Map" | "Seasoned Dungeoneer");
                assert_eq!(asked, usize::from(!targeted), "{name}, {n} seats");
                assert_eq!(zone(&g, top), if targeted { Zone::Library } else { to }, "{name}");
                assert_eq!(g.obj(x).counters, 0, "{name}: no counter anywhere");
                // A land still goes to the hand.
                let forest = library(&mut land, 0, "Forest");
                assert_eq!(answered(&mut land, answer), 0, "{name}");
                let to = if targeted { Zone::Library } else { Zone::Hand };
                assert_eq!(zone(&land, forest), to, "{name}");
            }
        }
    }
}

#[test]
fn exploring_with_an_empty_library_gives_the_counter() {
    for name in EXPLORERS {
        let mut g = multi(2);
        let x = exploring(&mut g, name);
        g.players[0].library.clear();
        assert_eq!(answered(&mut g, Action::Yes), 0, "{name}");
        assert_eq!(g.obj(x).counters, 1, "{name}");
    }
}

// ---- 6. Surveil isn't milling ----
//
// CR 701.25a: "To 'surveil N' means to look at the top N cards of your library, then put any number
// of them into your graveyard and the rest on top of your library in any order." It says "put", not
// "mill" (CR 701.17a), so "whenever ... milled" doesn't trigger; "whenever ... put into your
// graveyard from your library" does, however the card got there.

/// Seat 0 plays Undercity Sewers and surveils `card` into the graveyard.
fn surveil(g: &mut Game, card: &str) -> ObjId {
    let sewers = hand(g, 0, "Undercity Sewers");
    let top = library(g, 0, card);
    act(g, Action::PlayLand(sewers));
    let mut asked = 0;
    run(g, |g| {
        asked += usize::from(matches!(g.decision, Some(Decision::Surveil { .. })));
        yes_or_first(g)
    });
    assert_eq!(asked, 1, "surveil 1");
    top
}

/// Seat 0 mills two nonland cards, both creatures.
fn scour(g: &mut Game) {
    let scour = hand(g, 0, "Thought Scour");
    for _ in 0..2 {
        library(g, 0, "Shivan Dragon");
    }
    cast_with(g, scour, |g| {
        let me = Action::Target(Target::Player(0));
        if can(g, me) {
            me
        } else {
            yes_or_first(g)
        }
    });
}

#[test]
fn mirelurk_queen_sees_a_mill_and_not_a_surveil() {
    for n in [2, 4] {
        let mut g = multi(n);
        let queen = put(&mut g, 0, "Mirelurk Queen");
        let top = surveil(&mut g, "Shivan Dragon");
        assert_eq!(zone(&g, top), Zone::Graveyard);
        assert_eq!(g.obj(queen).counters, 0, "{n} seats: surveilled, not milled");
        // The surveil didn't use up the once each turn either.
        scour(&mut g);
        assert_eq!(g.obj(queen).counters, 1, "{n} seats: milled");
    }
}

#[test]
fn screeching_scorchbeast_sees_a_mill_and_not_a_surveil() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Screeching Scorchbeast");
        let top = surveil(&mut g, "Shivan Dragon");
        assert_eq!(zone(&g, top), Zone::Graveyard);
        assert!(tokens(&g, 0, "Zombie Mutant").is_empty(), "{n} seats");
        scour(&mut g);
        assert_eq!(
            tokens(&g, 0, "Zombie Mutant").len(),
            2,
            "{n} seats: the two milled"
        );
    }
}

#[test]
fn zellix_sees_a_mill_and_not_a_surveil() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Zellix, Sanity Flayer");
        let top = surveil(&mut g, "Shivan Dragon");
        assert_eq!(zone(&g, top), Zone::Graveyard);
        assert!(tokens(&g, 0, "Horror").is_empty(), "{n} seats");
        scour(&mut g);
        assert_eq!(tokens(&g, 0, "Horror").len(), 1, "{n} seats: one player milled");
    }
}

#[test]
fn raul_casts_a_milled_card_and_not_a_surveilled_one() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Raul, Trouble Shooter");
        let top = surveil(&mut g, "Shivan Dragon");
        assert_eq!(zone(&g, top), Zone::Graveyard);
        assert_eq!(way(&g, top), None, "{n} seats: surveilled this turn");
        scour(&mut g);
        assert_eq!(way(&g, top), None, "{n} seats: still not milled");
        let milled = g.players[0].graveyard.iter().filter(|&&c| way(&g, c).is_some());
        assert_eq!(milled.count(), 2, "{n} seats: the two milled Dragons");
    }
}

#[test]
fn put_into_your_graveyard_from_your_library_sees_surveil_and_explore() {
    for n in [2, 4] {
        // Unshakable Tail: creature cards.
        let mut g = multi(n);
        put(&mut g, 0, "Unshakable Tail");
        surveil(&mut g, "Shivan Dragon");
        assert_eq!(tokens(&g, 0, "Clue").len(), 1, "{n} seats: surveil");
        for name in EXPLORERS {
            let mut g = multi(n);
            put(&mut g, 0, "Unshakable Tail");
            exploring(&mut g, name);
            library(&mut g, 0, "Shivan Dragon");
            answered(&mut g, Action::Yes);
            assert_eq!(tokens(&g, 0, "Clue").len(), 1, "{n} seats: {name}");
        }
        // Colossal Grave-Reaver: one of the creature cards onto the battlefield.
        for explore in [false, true] {
            let mut g = multi(n);
            put(&mut g, 0, "Colossal Grave-Reaver");
            let top = if explore {
                exploring(&mut g, "Captain Kathryn Janeway");
                let top = library(&mut g, 0, "Shivan Dragon");
                run(&mut g, |g| {
                    if can(g, Action::Pick(top)) {
                        Action::Pick(top)
                    } else {
                        yes_or_first(g)
                    }
                });
                top
            } else {
                let sewers = hand(&mut g, 0, "Undercity Sewers");
                let top = library(&mut g, 0, "Shivan Dragon");
                act(&mut g, Action::PlayLand(sewers));
                run(&mut g, |g| {
                    if can(g, Action::Pick(top)) {
                        Action::Pick(top)
                    } else {
                        yes_or_first(g)
                    }
                });
                top
            };
            assert_eq!(zone(&g, top), Zone::Battlefield, "{n} seats, explore {explore}");
        }
        // Hedge Shredder: a land card (exploring never puts a land into the graveyard).
        let mut g = multi(n);
        put(&mut g, 0, "Hedge Shredder");
        let forest = surveil(&mut g, "Forest");
        assert_eq!(zone(&g, forest), Zone::Battlefield, "{n} seats");
        assert!(g.obj(forest).tapped);
    }
}

// ---- 2. Saga chapters and "a permanent entering causes" ----
//
// CR 715.2b (714.2b in older editions): "{rN}-[Effect]" means "When one or more lore counters are
// put onto this Saga, if the number of lore counters on it was less than N and became at least N,
// [effect]." A lore counter causes the trigger, not the Saga entering.

/// How many of `x`'s triggers are on the stack once they've all been put there.
fn triggers_of(g: &mut Game, x: ObjId) -> usize {
    advance(g, |g| {
        zone(g, x) == Zone::Battlefield && !g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    g.items.iter().filter(|i| i.source == x).count()
}

#[test]
fn entering_doublers_dont_double_a_chapter() {
    for n in [2, 4] {
        for (doubler, saga) in [
            ("Yarok, the Desecrated", "Binding the Old Gods"),
            ("Elesh Norn, Mother of Machines", "Binding the Old Gods"),
            ("Starfield Vocalist", "Binding the Old Gods"),
            ("Panharmonicon", "Summon: G.F. Ifrit"),
            ("Ancient Greenwarden", "Urza's Saga"),
        ] {
            let mut g = multi(n);
            put(&mut g, 0, doubler);
            let q = far(n);
            let theirs = [put(&mut g, q, "Shivan Dragon"), put(&mut g, q, "Shivan Dragon")];
            let card = hand(&mut g, 0, saga);
            let play = if saga == "Urza's Saga" {
                Action::PlayLand(card)
            } else {
                Action::Cast(card)
            };
            act(&mut g, play);
            assert_eq!(triggers_of(&mut g, card), 1, "{doubler}, {saga}, {n} seats");
            settle(&mut g);
            assert_eq!(g.obj(card).lore, 1, "{saga}");
            let left = theirs
                .iter()
                .filter(|&&x| zone(&g, x) == Zone::Battlefield)
                .count();
            let killed = usize::from(saga == "Binding the Old Gods");
            assert_eq!(left, 2 - killed, "{doubler}, {saga}, {n} seats");
        }
    }
}

#[test]
fn entering_doublers_still_double_an_enters_trigger() {
    for n in [2, 4] {
        for doubler in [
            "Yarok, the Desecrated",
            "Elesh Norn, Mother of Machines",
            "Starfield Vocalist",
            "Panharmonicon",
        ] {
            let mut g = multi(n);
            put(&mut g, 0, doubler);
            let drifter = hand(&mut g, 0, "Mulldrifter");
            act(&mut g, Action::Cast(drifter));
            assert_eq!(triggers_of(&mut g, drifter), 2, "{doubler}, {n} seats");
        }
    }
}

#[test]
fn a_doubler_of_every_trigger_doubles_a_chapter() {
    // Wizard's Staff: "If a triggered ability of equipped creature triggers, that ability triggers
    // an additional time." Any trigger, so a chapter of a Saga creature too.
    for n in [2, 4] {
        for staff in [false, true] {
            let mut g = multi(n);
            let ifrit = put(&mut g, 0, "Summon: G.F. Ifrit");
            if staff {
                let e = put(&mut g, 0, "Wizard's Staff");
                g.objects[e.0 as usize].attached_to = Some((ifrit, g.obj(ifrit).zcc));
            }
            let lore = g.obj(ifrit).lore;
            advance(&mut g, |g| g.obj(ifrit).lore > lore);
            assert_eq!(triggers_of(&mut g, ifrit), 1 + usize::from(staff), "{n} seats");
        }
    }
}

// ---- 3. Cast without paying its mana cost ----
//
// CR 107.3b: cast "while paying neither its mana cost nor an alternative cost that includes X, then
// the only legal choice for X is 0." CR 118.9a: "Only one alternative cost can be applied to any one
// spell as it's being cast", and "without paying its mana cost" is one (CR 118.9). Additional costs
// are still paid (CR 118.9d). A prototyped cast isn't an alternative cost (CR 719.3a).

/// Seat 0's lands and mana left.
fn mana(g: &Game) -> usize {
    let lands = g
        .permanents(0)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped);
    lands.count() + g.players[0].pool.len()
}

/// Electrodominance with X = 6 on another player, resolved up to its "you may cast a spell with
/// mana value X or less from your hand without paying its mana cost".
fn free_window(g: &mut Game) {
    let c = hand(g, 0, "Electrodominance");
    let q = far(g.n_players());
    act(g, Action::CastX(c, 6));
    act(g, Action::Target(Target::Player(q)));
    while g.pending != Pending::FreeCast(0) {
        act(g, Action::PassPriority);
    }
}

/// The values of X offered for `c`.
fn xs(g: &Game, c: ObjId) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::CastX(x, n) if x == c => Some(n),
            _ => None,
        })
        .collect()
}

#[test]
fn a_spell_cast_free_has_x_zero() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, far(n), "Shivan Dragon");
        let ballista = hand(&mut g, 0, "Walking Ballista");
        let command = hand(&mut g, 0, "Kozilek's Command");
        let grind = hand(&mut g, 0, "Mind Grind");
        free_window(&mut g);
        assert_eq!(xs(&g, ballista), vec![0], "{n} seats");
        assert_eq!(xs(&g, grind), Vec::<u8>::new(), "X can't be 0: not castable free");
        // A modal X spell asks for X once a mode is chosen.
        let modal = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(*a, Action::CastModal(c, _) if c == command))
            .expect("Kozilek's Command");
        let left = mana(&g);
        act(&mut g, modal);
        assert!(matches!(g.decision, Some(Decision::ChooseCastX { .. })));
        assert_eq!(g.legal_actions(), vec![Action::Amount(0)], "{n} seats");
        settle(&mut g);
        assert_eq!(mana(&g), left, "free");
    }
}

#[test]
fn a_spell_cast_free_has_no_alternative_cost() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, far(n), "Shivan Dragon"); // a nonland, nonblack target
        let cards = ["Cyclonic Rift", "Mulldrifter", "Snuff Out"].map(|c| hand(&mut g, 0, c));
        // Overload (scripted as a kicker of the difference), evoke, 4 life: offered normally.
        let other = |c| [Action::CastAlternative(c), Action::CastKicked(c)];
        for c in cards {
            assert!(other(c).iter().any(|&a| can(&g, a)), "{}", g.def_of(c).name);
        }
        free_window(&mut g);
        for c in cards {
            assert!(can(&g, Action::Cast(c)), "{}, {n} seats", g.def_of(c).name);
            assert!(
                !other(c).iter().any(|&a| can(&g, a)),
                "{}, {n} seats",
                g.def_of(c).name
            );
        }
        let left = mana(&g);
        act(&mut g, Action::Cast(cards[1]));
        settle(&mut g);
        assert_eq!(zone(&g, cards[1]), Zone::Battlefield, "not evoked");
        assert_eq!(mana(&g), left, "free");
    }
}

#[test]
fn a_spell_cast_free_may_pay_additional_costs() {
    for n in [2, 4] {
        // Kicker {5}.
        let mut g = multi(n);
        let dragon = put(&mut g, far(n), "Shivan Dragon");
        let rite = hand(&mut g, 0, "Rite of Replication");
        free_window(&mut g);
        assert!(can(&g, Action::Cast(rite)));
        let left = mana(&g);
        act(&mut g, Action::CastKicked(rite));
        run(&mut g, pick(vec![Target::Object(dragon)]));
        assert_eq!(mana(&g), left - 5, "{n} seats: only the kicker");
        assert_eq!(named(&g, 0, "Shivan Dragon").len(), 5);
        // Multikicker {2}, twice.
        let mut g = multi(n);
        let chalice = hand(&mut g, 0, "Everflowing Chalice");
        free_window(&mut g);
        let left = mana(&g);
        act(&mut g, Action::CastX(chalice, 2));
        settle(&mut g);
        assert_eq!(zone(&g, chalice), Zone::Battlefield);
        assert_eq!(mana(&g), left - 4, "{n} seats: only the kicks");
        // "As an additional cost to cast this spell, pay X life": that X isn't in the mana cost.
        let mut g = multi(n);
        let elf = put(&mut g, 0, "Llanowar Elves");
        let dragon = put(&mut g, far(n), "Shivan Dragon");
        let deluge = hand(&mut g, 0, "Toxic Deluge");
        free_window(&mut g);
        let (left, before) = (mana(&g), g.players[0].life);
        act(&mut g, Action::CastX(deluge, 3));
        settle(&mut g);
        assert_eq!(mana(&g), left, "{n} seats: no mana");
        assert_eq!(g.players[0].life, before - 3);
        assert_eq!(zone(&g, elf), Zone::Graveyard);
        assert_eq!(zone(&g, dragon), Zone::Battlefield, "5/5");
    }
}

#[test]
fn a_spell_cast_free_may_be_prototyped() {
    for n in [2, 4] {
        for (small, size) in [(true, (1, 3)), (false, (3, 6))] {
            let mut g = multi(n);
            let golem = hand(&mut g, 0, "Cradle Clearcutter");
            free_window(&mut g);
            let left = mana(&g);
            let a = if small {
                Action::CastAlternative(golem)
            } else {
                Action::Cast(golem)
            };
            act(&mut g, a);
            settle(&mut g);
            assert_eq!((g.power(golem), g.toughness(golem)), size, "{n} seats");
            assert_eq!(mana(&g), left, "{n} seats: free");
        }
    }
}

#[test]
fn a_permission_to_cast_free_still_lets_you_pay() {
    // Omniscience: "You may cast spells from your hand without paying their mana costs." Paying
    // stays possible, with any X and any alternative cost.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Omniscience");
        let ballista = hand(&mut g, 0, "Walking Ballista");
        let drifter = hand(&mut g, 0, "Mulldrifter");
        let rift = hand(&mut g, 0, "Cyclonic Rift");
        put(&mut g, far(n), "Shivan Dragon");
        assert!(can(&g, Action::CastAlternative(drifter)));
        assert!(xs(&g, ballista).contains(&0));
        let left = mana(&g);
        act(&mut g, Action::CastX(ballista, 3));
        settle(&mut g);
        assert_eq!((g.obj(ballista).counters, mana(&g)), (3, left - 6), "{n} seats");
        // Overload is paid in full: {6}{U}, not only the difference.
        let left = mana(&g);
        act(&mut g, Action::CastKicked(rift));
        settle(&mut g);
        assert_eq!(mana(&g), left - 7, "{n} seats");
    }
}

// ---- 4. Tree of Perdition ----
//
// CR 119.7: "If an effect says that a player can't gain life, that player can't make an exchange such
// that the player's life total would become higher; in that case, the exchange won't happen."
// CR 701.12a: "if the entire exchange can't be completed, no part of the exchange occurs."

/// Activates Tree of Perdition targeting `q`, who has `life`; its ability is on the stack.
fn perdition(g: &mut Game, q: usize, life: i32) -> ObjId {
    let tree = put(g, 0, "Tree of Perdition");
    g.players[q].life = life;
    act(g, Action::Activate(tree, 0));
    act(g, Action::Target(Target::Player(q)));
    tree
}

#[test]
fn tree_of_perdition_gives_no_life_to_a_player_who_cant_gain_it() {
    for n in [2, 4] {
        let q = far(n);
        // (the lock, who controls it, whether it stops the target from gaining life)
        for (lock, who, locked) in [
            ("Giant Cindermaw", 0, true),
            ("Leyline of Punishment", q, true),
            ("Archfiend of Despair", 0, true),
            ("Archfiend of Despair", q, false),
        ] {
            let mut g = multi(n);
            put(&mut g, who, lock);
            let tree = perdition(&mut g, q, 5);
            settle(&mut g);
            let (life, toughness) = if locked { (5, 13) } else { (13, 5) };
            assert_eq!(g.players[q].life, life, "{lock} of seat {who}, {n} seats");
            assert_eq!(g.toughness(tree), toughness, "{lock} of seat {who}, {n} seats");
            // Losing life by the exchange stays possible.
            let mut g = multi(n);
            put(&mut g, who, lock);
            let tree = perdition(&mut g, q, 30);
            settle(&mut g);
            assert_eq!(
                (g.players[q].life, g.toughness(tree)),
                (13, 30),
                "{lock}, {n} seats"
            );
        }
    }
}

#[test]
fn tree_of_perdition_blinked_in_response_exchanges_nothing() {
    // It's a new object (CR 400.7): "this creature's toughness" isn't the new one's.
    for n in [2, 4] {
        for blink in [false, true] {
            let q = far(n);
            let mut g = multi(n);
            let tree = perdition(&mut g, q, 30);
            if blink {
                let c = hand(&mut g, 0, "Cloudshift");
                act(&mut g, Action::Cast(c));
                act(&mut g, Action::Target(Target::Object(tree)));
            }
            settle(&mut g);
            assert_eq!(zone(&g, tree), Zone::Battlefield);
            let want = if blink { (30, 13) } else { (13, 30) };
            assert_eq!((g.players[q].life, g.toughness(tree)), want, "{n} seats, {blink}");
        }
    }
}

// ---- 5. "Your second main phase" ----
//
// CR 505.1b: "Phrases such as 'first main phase,' 'second main phase,' and so on count the number of
// main phases that have occurred only in the current turn unless that text specifies otherwise." So
// a third main phase isn't the second. "Each of your postcombat main phases" is every one after the
// first (CR 505.1a).

/// Plays out seat 0's turn, attacking once with Vampire Nighthawk (2 life gained) and casting
/// Relentless Assault ("After this main phase, there is an additional combat phase followed by an
/// additional main phase") in `when`. How often `card`'s trigger went on the stack.
fn triggers_this_turn(g: &mut Game, card: ObjId, when: Option<Step>) -> usize {
    let hawk = put(g, 0, "Vampire Nighthawk");
    let assault = hand(g, 0, "Relentless Assault");
    let hit = if g.n_players() > 2 {
        Action::AttackPlayer(hawk, 2)
    } else {
        Action::Attack(hawk)
    };
    let (mut cast, mut attacked, mut seen, mut on) = (false, false, 0, 0);
    let (turn, mut guard) = (g.turn, 0);
    while g.turn == turn {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let now = g.items.iter().filter(|i| i.source == card).count();
        seen += now.saturating_sub(on);
        on = now;
        let a = match g.pending {
            Pending::Priority(0) if !cast && Some(g.step) == when && g.items.is_empty() => {
                cast = true;
                Action::Cast(assault)
            }
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(0) if !attacked => {
                attacked = true;
                hit
            }
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => first(g),
        };
        act(g, a);
    }
    assert_eq!(cast, when.is_some());
    assert!(attacked);
    seen
}

#[test]
fn the_second_main_phase_comes_once_a_turn() {
    for n in [2, 4] {
        for name in [
            "Ninja Pizza",
            "Kona, Rescue Beastie",
            "Michelangelo, the Heart",
            "Scheming Silvertongue // Sign in Blood",
        ] {
            // Main1: main, combat, second main, combat, third main. Main2: main, combat, second
            // main, combat, third main.
            for when in [None, Some(Step::Main1), Some(Step::Main2)] {
                let mut g = multi(n);
                let card = put(&mut g, 0, name);
                g.objects[card.0 as usize].tapped = true; // Kona: "if Kona is tapped"
                assert_eq!(
                    triggers_this_turn(&mut g, card, when),
                    1,
                    "{name}, {n} seats, {when:?}"
                );
            }
        }
    }
}

#[test]
fn the_second_main_phase_is_the_additional_one_before_the_regular_combat() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Ninja Pizza");
        let assault = hand(&mut g, 0, "Relentless Assault");
        act(&mut g, Action::Cast(assault));
        settle(&mut g);
        assert!(tokens(&g, 0, "Food").is_empty(), "the first main phase");
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
        });
        assert_eq!(tokens(&g, 0, "Food").len(), 1, "{n} seats: the second one");
        advance(&mut g, |g| g.step == Step::BeginCombat);
        advance(&mut g, |g| g.step == Step::End);
        assert_eq!(tokens(&g, 0, "Food").len(), 1, "{n} seats: not the third one");
    }
}

#[test]
fn each_postcombat_main_phase_still_counts_every_one() {
    for n in [2, 4] {
        for (when, times) in [(None, 1), (Some(Step::Main1), 2), (Some(Step::Main2), 2)] {
            let mut g = multi(n);
            let neheb = put(&mut g, 0, "Neheb, the Eternal");
            assert_eq!(
                triggers_this_turn(&mut g, neheb, when),
                times,
                "{n} seats, {when:?}"
            );
        }
    }
}
