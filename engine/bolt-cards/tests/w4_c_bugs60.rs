//! Cards push 4, lane bugs60: a permanent that left and came back is a new object (CR 400.7) for "once
//! each turn", for what it exiled and for the player it chose. Engine: bolt-core
//! game/w4c_bugs60.rs. Helpers copied from tests/w4_c_bugs28.rs.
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
    Action, CommanderOptions, Decision, Event, Game, Keywords, ObjId, Pending, PlayerId, SecretChoice, Step,
    Target, Zone,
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
    game_of(set("CMD").unwrap().defs.clone(), n, k)
}

/// `game_with` on the cards `defs`, the CMD pool's with some changed.
fn game_of(defs: std::sync::Arc<Vec<bolt_core::card::CardDef>>, n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 7, 0);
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

/// What exiles the permanent and returns it at once.
#[derive(Clone, Copy, PartialEq)]
enum Blink {
    Scrollshift,
    /// Lands: with a Plains as its other target.
    GhostlyFlicker,
    /// Planeswalkers: Displacer Kitten's trigger.
    Kitten,
}

/// Activates the ability of `id` that isn't a mana ability.
fn activate(g: &mut Game, id: ObjId) {
    let l = g.legal_actions();
    let a = l
        .iter()
        .copied()
        .find(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if x == id))
        .unwrap_or_else(|| panic!("{} can't be activated: {l:?}", g.def_of(id).name));
    act(g, a);
}

fn play_land(g: &mut Game, name: &str) {
    let c = hand(g, 0, name);
    act(g, Action::PlayLand(c));
}

fn on_stack(g: &Game, id: ObjId) -> usize {
    g.items.iter().filter(|i| i.source == id).count()
}

/// Until an ability of `id` is on the stack and seat 0 has priority.
fn until_there(g: &mut Game, id: ObjId) {
    let mut guard = 0;
    while on_stack(g, id) == 0 || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "{}: {:?}", g.def_of(id).name, g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Exiles `id` and returns it, with what's on the stack still there. It's tapped or not as before.
fn blink(g: &mut Game, id: ObjId, how: Blink) {
    let (zcc, tapped) = (g.obj(id).zcc, g.obj(id).tapped);
    let below = g.items.len();
    let mut want = vec![Target::Object(id)];
    if how == Blink::GhostlyFlicker {
        want.extend(named(g, 0, "Plains").into_iter().map(Target::Object));
    }
    if how == Blink::Kitten {
        put(g, 0, "Displacer Kitten");
    }
    let name = if how == Blink::GhostlyFlicker {
        "Ghostly Flicker"
    } else {
        "Scrollshift"
    };
    supported(name);
    let c = hand(g, 0, name);
    let mut f = pick(want);
    act(g, Action::Cast(c));
    let mut guard = 0;
    while g.items.len() > below || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    assert_eq!(g.obj(id).zone, Zone::Battlefield);
    assert_ne!(g.obj(id).zcc, zcc, "a new object");
    g.objects[id.0 as usize].tapped = tapped;
}

/// Seat 0 casts `name` and it resolves, with what was on the stack still there.
fn respond(g: &mut Game, name: &str, mut f: impl FnMut(&Game) -> Action) {
    supported(name);
    let below = g.items.len();
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    let mut guard = 0;
    while g.obj(c).zone != Zone::Graveyard || !matches!(g.pending, Pending::Priority(_)) {
        guard += 1;
        assert!(guard < 100, "{:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    assert!(g.items.len() >= below, "what was there is still to resolve");
}

/// Seat 0 casts the permanent `name` and it resolves; its trigger for entering is on the stack.
fn enter(g: &mut Game, name: &str, mut f: impl FnMut(&Game) -> Action) -> ObjId {
    let id = hand(g, 0, name);
    act(g, Action::Cast(id));
    let mut guard = 0;
    while g.obj(id).zone != Zone::Battlefield || on_stack(g, id) == 0 || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "{name}: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    id
}

/// Answers targets and picks with the first of `want` that's offered, else yes, else as little as
/// possible.
fn aim(want: Vec<ObjId>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .flat_map(|&x| [Action::Target(Target::Object(x)), Action::Pick(x)])
            .chain([Action::Yes, Action::No, Action::PassPriority])
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

/// Resolves everything, with "yes" wherever it's offered: how often that was.
fn offers(g: &mut Game) -> usize {
    let mut n = 0;
    let mut f = aim(vec![]);
    run(g, |g| {
        let a = f(g);
        n += usize::from(a == Action::Yes);
        a
    });
    n
}

/// Seat 0 casts `name` and what it triggers for `id` is on the stack.
fn cast_until_there(g: &mut Game, name: &str, id: ObjId, mut f: impl FnMut(&Game) -> Action) {
    supported(name);
    let (c, before) = (hand(g, 0, name), on_stack(g, id));
    act(g, Action::Cast(c));
    let mut guard = 0;
    while on_stack(g, id) == before || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 100, "{name}: {:?}", g.pending);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

// ---------------------------------------------------------------- 1. once each turn

/// Seat 0 gains 2 life: `Swords to Plowshares` on a Grizzly Bears of its own.
fn gain_two(g: &mut Game, watcher: ObjId) {
    let bear = put(g, 0, "Grizzly Bears");
    cast_until_there(g, "Swords to Plowshares", watcher, aim(vec![bear]));
}

#[test]
fn a_blinked_nykthos_paragon_has_its_own_once() {
    supported("Nykthos Paragon");
    for n in [2, 4] {
        // Used, then blinked: the new one can.
        let mut g = multi(n);
        let paragon = put(&mut g, 0, "Nykthos Paragon");
        let elf = put(&mut g, 0, "Llanowar Elves");
        gain_two(&mut g, paragon);
        assert_eq!(offers(&mut g), 1, "{n} seats");
        assert_eq!(g.obj(elf).counters, 2);
        gain_two(&mut g, paragon);
        settle_yes(&mut g);
        assert_eq!(g.obj(elf).counters, 2, "once each turn");
        blink(&mut g, paragon, Blink::Scrollshift);
        gain_two(&mut g, paragon);
        settle_yes(&mut g);
        assert_eq!(g.obj(elf).counters, 4, "{n} seats: another object, another once");

        // Blinked in response: the old one's trigger isn't the new one's once.
        let mut g = multi(n);
        let paragon = put(&mut g, 0, "Nykthos Paragon");
        let elf = put(&mut g, 0, "Llanowar Elves");
        gain_two(&mut g, paragon);
        blink(&mut g, paragon, Blink::Scrollshift);
        settle_yes(&mut g);
        assert_eq!(g.obj(elf).counters, 2);
        gain_two(&mut g, paragon);
        settle_yes(&mut g);
        assert_eq!(g.obj(elf).counters, 4, "{n} seats");
    }
}

#[test]
fn a_nykthos_paragon_that_left_has_used_its_once() {
    for n in [2, 4] {
        for reply in ["Murder", "Scrollshift"] {
            let mut g = multi(n);
            let paragon = put(&mut g, 0, "Nykthos Paragon");
            let elf = put(&mut g, 0, "Llanowar Elves");
            gain_two(&mut g, paragon);
            gain_two(&mut g, paragon);
            assert_eq!(on_stack(&g, paragon), 2);
            let mut yes = aim(vec![]);
            while on_stack(&g, paragon) > 1 || g.pending != Pending::Priority(0) {
                let a = match g.pending {
                    Pending::Priority(_) => Action::PassPriority,
                    _ => yes(&g),
                };
                act(&mut g, a);
            }
            assert_eq!(g.obj(elf).counters, 2);
            respond(&mut g, reply, aim(vec![paragon]));
            settle_yes(&mut g);
            assert_eq!(g.obj(elf).counters, 2, "{n} seats, {reply}: the old one did it");
        }
    }
}

fn settle_yes(g: &mut Game) {
    run(g, aim(vec![]));
}

#[test]
fn a_blinked_ondu_spiritdancer_copies_again() {
    supported("Ondu Spiritdancer");
    for n in [2, 4] {
        for in_response in [false, true] {
            let mut g = multi(n);
            let kor = put(&mut g, 0, "Ondu Spiritdancer");
            let count = |g: &Game| tokens(g, 0, "Propaganda").len();
            cast_until_there(&mut g, "Propaganda", kor, aim(vec![]));
            if in_response {
                blink(&mut g, kor, Blink::Scrollshift);
            }
            settle_yes(&mut g);
            // The new one also sees the old one's token enter, and copies that: its own once.
            assert_eq!(count(&g), 1 + usize::from(in_response), "{n} seats");
            if !in_response {
                blink(&mut g, kor, Blink::Scrollshift);
            }
            cast_until_there(&mut g, "Propaganda", kor, aim(vec![]));
            settle_yes(&mut g);
            assert_eq!(count(&g), 2, "{n} seats, in response {in_response}");
        }
    }
}

#[test]
fn a_blinked_baron_strucker_offers_again() {
    supported("Baron Strucker, HYDRA Overlord");
    for n in [2, 4] {
        for in_response in [false, true] {
            let mut g = multi(n);
            let baron = put(&mut g, 0, "Baron Strucker, HYDRA Overlord");
            cast_until_there(&mut g, "Agents of HYDRA", baron, aim(vec![]));
            if in_response {
                blink(&mut g, baron, Blink::Scrollshift);
            }
            assert_eq!(offers(&mut g), 1, "{n} seats");
            if !in_response {
                blink(&mut g, baron, Blink::Scrollshift);
            }
            cast_until_there(&mut g, "Agents of HYDRA", baron, aim(vec![]));
            assert_eq!(offers(&mut g), 1, "{n} seats, in response {in_response}");
            cast_until_there(&mut g, "Agents of HYDRA", baron, aim(vec![]));
            assert_eq!(offers(&mut g), 0, "{n} seats: once each turn");
        }
    }
}

#[test]
fn a_blinked_deep_gnome_terramancer_searches_again() {
    // `Effect::OnlyOnceEachTurn` after a "you may" (lane bugs55).
    supported("Deep Gnome Terramancer");
    for n in [2, 4] {
        let mut g = multi(n);
        let gnome = put(&mut g, 0, "Deep Gnome Terramancer");
        turn_of(&mut g, 4, 1);
        for blinked in [true, false] {
            let growth = hand(&mut g, 1, "Rampant Growth");
            act(&mut g, Action::Cast(growth));
            until_there(&mut g, gnome);
            if blinked {
                blink(&mut g, gnome, Blink::Scrollshift);
            }
            assert_eq!(offers(&mut g), 1, "{n} seats, blinked {blinked}");
        }
    }
}

#[test]
fn a_blinked_morbid_opportunist_triggers_again() {
    supported("Morbid Opportunist");
    for n in [2, 4] {
        let mut g = multi(n);
        let human = put(&mut g, 0, "Morbid Opportunist");
        let kill = |g: &mut Game| {
            let bear = put(g, 1, "Grizzly Bears");
            respond(g, "Lightning Bolt", aim(vec![bear]));
            let there = on_stack(g, human);
            settle(g);
            there
        };
        assert_eq!((kill(&mut g), kill(&mut g)), (1, 0), "{n} seats");
        blink(&mut g, human, Blink::Scrollshift);
        assert_eq!((kill(&mut g), kill(&mut g)), (1, 0), "{n} seats");
    }
}

#[test]
fn a_blinked_quirion_ranger_can_be_activated_again() {
    // CR 602.5b: "... the restriction continues to apply to that object even if its controller changes."
    supported("Quirion Ranger");
    for n in [2, 4] {
        let mut g = multi(n);
        let elf = put(&mut g, 0, "Quirion Ranger");
        let can = |g: &Game| {
            let l = g.legal_actions();
            l.iter()
                .any(|a| matches!(*a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if x == elf))
        };
        activate(&mut g, elf);
        settle(&mut g);
        assert!(!can(&g), "once each turn");
        blink(&mut g, elf, Blink::Scrollshift);
        assert!(can(&g), "{n} seats");
    }
}

#[test]
fn a_blinked_monument_to_endurance_has_all_its_modes() {
    supported("Monument to Endurance");
    for n in [2, 4] {
        let mut g = multi(n);
        let monument = put(&mut g, 0, "Monument to Endurance");
        // Discards a card to Thrill of Possibility: how many modes are offered.
        let modes = |g: &mut Game| {
            hand(g, 0, "Plains");
            let thrill = hand(g, 0, "Thrill of Possibility");
            let l = g.legal_actions();
            let cast = l
                .iter()
                .copied()
                .find(|a| matches!(*a, Action::Cast(c) | Action::CastWith(c, _) if c == thrill));
            act(g, cast.expect("castable"));
            let mut most = 0;
            run(g, |g| {
                let l = g.legal_actions();
                if matches!(l[0], Action::Mode(_)) {
                    most = most.max(l.len());
                }
                l[0]
            });
            most
        };
        assert_eq!((modes(&mut g), modes(&mut g)), (3, 2), "{n} seats");
        blink(&mut g, monument, Blink::Scrollshift);
        assert_eq!(modes(&mut g), 3, "{n} seats");
    }
}

// ---------------------------------------------------------------- 2. the second time it has resolved

/// Jake Sisko: "Whenever a land you control enters, you gain 1 life. If this is the second time this
/// ability has resolved this turn, investigate." The times of the object it came from count, whether
/// that is there, only gone, or back as a new object with times of its own.
#[test]
fn the_second_resolution_is_the_old_objects() {
    supported("Jake Sisko, War Correspondent");
    for n in [2, 4] {
        for reply in ["", "Murder", "Scrollshift"] {
            let mut g = multi(n);
            let jake = put(&mut g, 0, "Jake Sisko, War Correspondent");
            let plains = named(&g, 0, "Plains");
            cast_until_there(&mut g, "Ghostly Flicker", jake, aim(plains[..2].to_vec()));
            assert_eq!(on_stack(&g, jake), 2, "two lands entered");
            while on_stack(&g, jake) > 1 || g.pending != Pending::Priority(0) {
                act(&mut g, Action::PassPriority);
            }
            if !reply.is_empty() {
                respond(&mut g, reply, aim(vec![jake]));
            }
            settle(&mut g);
            assert_eq!(life(&g)[0], 42);
            assert_eq!(tokens(&g, 0, "Clue").len(), 1, "{n} seats, {reply:?}");
            if reply == "Scrollshift" {
                for clues in [1, 2] {
                    let land = put_land(&mut g);
                    assert_eq!(on_stack(&g, jake), 1, "{land:?}");
                    settle(&mut g);
                    assert_eq!(
                        tokens(&g, 0, "Clue").len(),
                        clues,
                        "{n} seats: the new one's own times"
                    );
                }
            }
        }
    }
}

/// Seat 0's Rampant Growth puts a land onto the battlefield; what that triggers is on the stack.
fn put_land(g: &mut Game) -> ObjId {
    let growth = hand(g, 0, "Rampant Growth");
    act(g, Action::Cast(growth));
    while g.obj(growth).zone != Zone::Graveyard || g.pending != Pending::Priority(0) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    growth
}

// ---------------------------------------------------------------- 3. the cards it exiled

/// (card, what removes it, where the exiled card goes back to)
const EXILERS: [(&str, &str, Zone); 3] = [
    ("Oblivion Ring", "Disenchant", Zone::Battlefield),
    ("Fiend Hunter", "Murder", Zone::Battlefield),
    ("Angel of Serenity", "Murder", Zone::Hand),
];

/// CR 607.2a: "The second ability refers only to cards in the exile zone that were put there as a result
/// of an instruction to exile them in the first ability." The old object's ability exiles for good:
/// that object's second ability has triggered already.
#[test]
fn what_an_exiler_blinked_in_response_exiles_isnt_the_new_ones() {
    for n in [2, 4] {
        for (name, kill, back) in EXILERS {
            supported(name);
            let mut g = multi(n);
            let bear = put(&mut g, n - 1, "Grizzly Bears");
            let elf = put(&mut g, n - 1, "Llanowar Elves");
            let id = enter(&mut g, name, aim(vec![bear]));
            respond(&mut g, "Scrollshift", aim(vec![id, elf]));
            run(&mut g, aim(vec![elf]));
            assert_eq!(g.obj(bear).zone, Zone::Exile, "{n} seats: {name}");
            assert_eq!(g.obj(elf).zone, Zone::Exile, "{n} seats: {name}");
            respond(&mut g, kill, aim(vec![id]));
            settle(&mut g);
            assert_eq!(g.obj(elf).zone, back, "{n} seats: {name} returns what it exiled");
            assert_eq!(
                g.obj(bear).zone,
                Zone::Exile,
                "{n} seats: {name}, not the old one's"
            );
        }
    }
}

/// The ability for leaving returns the old one's card, also with the new one there already.
#[test]
fn a_blinked_exiler_returns_the_first_card() {
    for n in [2, 4] {
        for (name, _, back) in EXILERS {
            let mut g = multi(n);
            let bear = put(&mut g, n - 1, "Grizzly Bears");
            let elf = put(&mut g, n - 1, "Llanowar Elves");
            let id = enter(&mut g, name, aim(vec![bear]));
            run(&mut g, aim(vec![bear]));
            assert_eq!(g.obj(bear).zone, Zone::Exile, "{n} seats: {name}");
            respond(&mut g, "Scrollshift", aim(vec![id, elf]));
            run(&mut g, aim(vec![elf]));
            assert_eq!(g.obj(bear).zone, back, "{n} seats: {name}");
            assert_eq!(g.obj(elf).zone, Zone::Exile, "{n} seats: {name}");
        }
    }
}

/// "One mana of any of the exiled cards' colors": the new land's are those it exiled itself.
#[test]
fn a_blinked_pit_of_offerings_has_only_its_own_colors() {
    supported("Pit of Offerings");
    for n in [2, 4] {
        for blinked in [false, true] {
            let mut g = multi(n);
            let bolt = graveyard(&mut g, 1, "Lightning Bolt");
            let pit = hand(&mut g, 0, "Pit of Offerings");
            act(&mut g, Action::PlayLand(pit));
            let mut f = aim(vec![bolt]);
            while on_stack(&g, pit) == 0 || g.pending != Pending::Priority(0) {
                let a = f(&g);
                act(&mut g, a);
            }
            if blinked {
                let plains = named(&g, 0, "Plains")[0];
                respond(&mut g, "Ghostly Flicker", aim(vec![pit, plains]));
            }
            run(&mut g, aim(vec![bolt]));
            assert_eq!(g.obj(bolt).zone, Zone::Exile);
            g.objects[pit.0 as usize].tapped = false;
            let sources = g.mana_sources(0);
            let red = sources.iter().any(|(x, m)| *x == pit && m.colors[3]);
            assert_eq!(red, !blinked, "{n} seats");
        }
    }
}

// ---------------------------------------------------------------- 4. the player it chose

/// Seat 0's Stalking Leonin with seat `chosen` chosen; seat 1's Grizzly Bears attacks seat 0, and the
/// Leonin's ability is on the stack, aimed at it.
fn leonin(n: usize, chosen: usize) -> (Game, ObjId, ObjId) {
    supported("Stalking Leonin");
    let mut g = multi(n);
    let id = hand(&mut g, 0, "Stalking Leonin");
    cast_with(&mut g, id, choose(chosen));
    let bear = put(&mut g, 1, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    let a = if g.multi_combat {
        Action::AttackPlayer(bear, 0)
    } else {
        Action::Attack(bear)
    };
    act(&mut g, a);
    if matches!(g.pending, Pending::DeclareAttackers(_)) {
        act(&mut g, Action::FinishAttacks);
    }
    advance(&mut g, |g| g.pending == Pending::Priority(0));
    assert_eq!(g.step, Step::DeclareAttackers);
    act(&mut g, Action::Activate(id, 0));
    let mut f = aim(vec![bear]);
    while matches!(g.pending, Pending::ChooseTarget(_)) {
        let a = f(&g);
        act(&mut g, a);
    }
    assert_eq!(on_stack(&g, id), 1);
    (g, id, bear)
}

/// Seat `q` wherever a player is chosen, else the first legal action.
fn choose(q: usize) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        let a = Action::ChoosePlayer(q);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    }
}

/// CR 607.2d: "The second ability refers only to a choice made as a result of the first ability." It's
/// the choice of the object the ability came from, whatever has become of that.
#[test]
fn stalking_leonins_ability_knows_the_chosen_player_once_it_has_left() {
    for n in [2, 4] {
        for chosen in 1..n {
            for reply in ["", "Murder", "Scrollshift"] {
                let (mut g, id, bear) = leonin(n, chosen);
                // The new one chooses someone else.
                let other = if chosen == 1 { n - 1 } else { 1 };
                if !reply.is_empty() {
                    let (mut target, mut player) = (aim(vec![id]), choose(other));
                    respond(&mut g, reply, |g| {
                        if g.legal_actions().contains(&Action::ChoosePlayer(other)) {
                            player(g)
                        } else {
                            target(g)
                        }
                    });
                }
                run(&mut g, choose(other));
                let want = if chosen == 1 {
                    Zone::Exile
                } else {
                    Zone::Battlefield
                };
                assert_eq!(
                    g.obj(bear).zone,
                    want,
                    "{n} seats, seat {chosen} chosen, {reply:?}"
                );
            }
        }
    }
}

// ---------------------------------------------------------------- 5. other things noted for a turn

#[test]
fn a_blinked_planeswalker_can_use_a_loyalty_ability_again() {
    supported("Ajani, Caller of the Pride");
    for n in [2, 4] {
        let mut g = multi(n);
        let ajani = put(&mut g, 0, "Ajani, Caller of the Pride");
        g.objects[ajani.0 as usize].loyalty = 4;
        let plus = Action::Loyalty(ajani, 0);
        act(&mut g, plus);
        settle(&mut g);
        assert!(!g.legal_actions().contains(&plus), "once each turn");
        blink(&mut g, ajani, Blink::Kitten);
        settle(&mut g);
        assert_eq!(g.obj(ajani).loyalty, 4, "{n} seats");
        assert!(
            g.legal_actions().contains(&plus),
            "{n} seats: another planeswalker"
        );
        act(&mut g, plus);
        settle(&mut g);
        assert!(!g.legal_actions().contains(&plus), "{n} seats: once for that one");
    }
}

#[test]
fn a_blinked_exemplar_of_light_draws_again() {
    supported("Exemplar of Light");
    for n in [2, 4] {
        let mut g = multi(n);
        let angel = put(&mut g, 0, "Exemplar of Light");
        let drawn = |g: &mut Game| {
            let before = g.players[0].hand.len();
            gain_two(g, angel);
            settle(g);
            g.players[0].hand.len() - before
        };
        assert_eq!((drawn(&mut g), drawn(&mut g)), (1, 0), "{n} seats");
        blink(&mut g, angel, Blink::Scrollshift);
        assert_eq!((drawn(&mut g), drawn(&mut g)), (1, 0), "{n} seats");
    }
}

#[test]
fn a_blinked_devotee_makes_its_mana_again() {
    supported("Mardu Devotee");
    for n in [2, 4] {
        let mut g = game_with(n, 0);
        for _ in 0..8 {
            put(&mut g, 0, "Plains");
        }
        let devotee = put(&mut g, 0, "Mardu Devotee");
        let bolts: Vec<ObjId> = (0..2).map(|_| hand(&mut g, 0, "Lightning Bolt")).collect();
        let them = || pick(vec![Target::Player(1)]);
        cast_with(&mut g, bolts[0], them());
        let next = Action::Cast(bolts[1]);
        assert!(!g.legal_actions().contains(&next), "{n} seats: once each turn");
        blink(&mut g, devotee, Blink::Scrollshift);
        settle(&mut g);
        assert!(g.legal_actions().contains(&next), "{n} seats");
        cast_with(&mut g, bolts[1], them());
        assert_eq!(life(&g)[1], 34, "{n} seats");
    }
}

/// `Effect::StopIfDoneThisTurn`, `Effect::MarkDoneThisTurn`: "Do this only once each turn."
#[test]
fn a_terrasymbiosis_blinked_in_response_has_its_own_once() {
    supported("Terrasymbiosis");
    for n in [2, 4] {
        let mut g = multi(n);
        let web = put(&mut g, 0, "Terrasymbiosis");
        let mikaeus = put(&mut g, 0, "Mikaeus, the Lunarch");
        g.objects[mikaeus.0 as usize].counters = 1;
        for (blinked, want) in [(true, 1), (false, 1), (false, 0)] {
            g.objects[mikaeus.0 as usize].tapped = false;
            activate(&mut g, mikaeus); // a +1/+1 counter on Mikaeus
            until_there(&mut g, web);
            if blinked {
                blink(&mut g, web, Blink::Scrollshift);
            }
            assert_eq!(offers(&mut g), want, "{n} seats, blinked {blinked}");
        }
    }
}
