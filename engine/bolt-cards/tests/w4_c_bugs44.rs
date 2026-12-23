//! Cards push 4 core, lane bugs44: lane p1's triggers of a melded permanent that leaves the
//! battlefield (engine: `Game::w4cp1_melded` in bolt-core/src/game/w4c_p1.rs).
//! Helpers copied from tests/w4_c_p1.rs.
#![allow(dead_code, unused_imports)]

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

/// Answers with the first of `want` that's legal, else the first legal action.
fn prefer(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn aim(x: ObjId) -> Action {
    Action::Target(obj(x))
}

fn seat(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// Seat 0 casts `name` from hand (targets and choices from `want`), and everything resolves.
fn cast(g: &mut Game, name: &str, want: Vec<Action>) -> ObjId {
    let c = hand(g, 0, name);
    cast_with(g, c, prefer(want));
    c
}

/// Seat 0 kills `c` with Murder; the triggers' choices come from `want`.
fn murder(g: &mut Game, c: ObjId, want: Vec<Action>) {
    let mut w = vec![aim(c)];
    w.extend(want);
    cast(g, "Murder", w);
}

/// Every creature dies at once.
fn wrath(g: &mut Game, want: Vec<Action>) {
    cast(g, "Day of Judgment", want);
}

/// A creature token of the pool's named `name`.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == name && d.types.creature)
        .unwrap_or_else(|| panic!("no {name} token"));
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

// ---- this lane's tests ----

const BRISELA: &str = "Brisela, Voice of Nightmares";

/// Seat 0's Gisela and Bruna meld at the end of turn 3; then on to seat 0's next first main phase.
/// Returns Brisela and both cards.
fn brisela(g: &mut Game) -> (ObjId, [ObjId; 2]) {
    let cards = [
        put(g, 0, "Gisela, the Broken Blade"),
        put(g, 0, "Bruna, the Fading Light"),
    ];
    let next = 3 + g.n_players() as u32;
    turn_of(g, next, 0);
    let b = named(g, 0, BRISELA);
    assert_eq!(b.len(), 1, "melded");
    (b[0], cards)
}

fn both_in(g: &Game, cards: [ObjId; 2], z: Zone) {
    for (c, name) in cards
        .into_iter()
        .zip(["Gisela, the Broken Blade", "Bruna, the Fading Light"])
    {
        assert_eq!((zone(g, c), g.def_of(c).name.as_str()), (z, name));
    }
}

/// Mirrorform: each nonland permanent of seat 0 becomes a copy of seat 1's Headless Rider.
fn all_riders(g: &mut Game) {
    let rider = put(g, 1, "Headless Rider");
    cast(g, "Mirrorform", vec![aim(rider)]);
}

#[test]
fn the_cards_used_here_are_supported() {
    for name in [
        "Gisela, the Broken Blade",
        "Bruna, the Fading Light",
        BRISELA,
        "Rabid Attack",
        "Headless Rider",
        "Mirrorform",
        "Teysa Karlov",
        "Swords to Plowshares",
        "Murder",
        "Day of Judgment",
    ] {
        supported(name);
    }
}

#[test]
fn brisela_dies_with_a_gained_trigger() {
    // Rabid Attack: "When this creature dies, draw a card." (CR 603.10a: she's looked back at.)
    for n in [2, 4] {
        let mut g = multi(n);
        let (b, cards) = brisela(&mut g);
        cast(&mut g, "Rabid Attack", vec![aim(b), Action::No]);
        let before = hand_len(&g, 0);
        murder(&mut g, b, vec![]);
        both_in(&g, cards, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), before + 1, "exactly one card, {n} seats");
    }
}

#[test]
fn two_gained_triggers_and_teysa() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (b, cards) = brisela(&mut g);
        put(&mut g, 0, "Teysa Karlov");
        cast(&mut g, "Rabid Attack", vec![aim(b), Action::No]);
        cast(&mut g, "Rabid Attack", vec![aim(b), Action::No]);
        let before = hand_len(&g, 0);
        murder(&mut g, b, vec![]);
        both_in(&g, cards, Zone::Graveyard);
        assert_eq!(hand_len(&g, 0), before + 4, "two, each once more, {n} seats");
    }
}

#[test]
fn brisela_exiled_didnt_die() {
    for n in [2, 4] {
        let mut g = multi(n);
        let (b, cards) = brisela(&mut g);
        cast(&mut g, "Rabid Attack", vec![aim(b), Action::No]);
        let before = hand_len(&g, 0);
        cast(&mut g, "Swords to Plowshares", vec![aim(b)]);
        both_in(&g, cards, Zone::Exile);
        assert_eq!(hand_len(&g, 0), before, "{n} seats");
    }
}

#[test]
fn a_melded_permanent_that_is_a_copy_dies() {
    // It's a melded permanent and a copy at once: it's dropped from both lists as it leaves.
    for n in [2, 4] {
        let mut g = multi(n);
        let (b, cards) = brisela(&mut g);
        all_riders(&mut g);
        assert_eq!(g.def_of(b).name, "Headless Rider");
        murder(&mut g, b, vec![]);
        both_in(&g, cards, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Zombie").len(), 1, "{n} seats");
    }
}

#[test]
fn a_melded_copy_and_others_die_together() {
    // One that dies before it, and one after: its trigger for the first waits as it leaves itself.
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Grizzly Bears");
        let (b, cards) = brisela(&mut g);
        all_riders(&mut g);
        put(&mut g, 0, "Headless Rider");
        assert_eq!(named(&g, 0, "Headless Rider").len(), 3);
        assert!(named(&g, 0, "Headless Rider").contains(&b));
        wrath(&mut g, vec![]);
        both_in(&g, cards, Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Zombie").len(), 9, "three see three, {n} seats");
        assert_eq!(tokens(&g, 1, "Zombie").len(), 1, "{n} seats");
    }
}

#[test]
fn a_trigger_printed_on_the_melded_card() {
    // No melded card of the pool has a trigger of lane p1, so Brisela gets Headless Rider's here:
    // these have their place in her definition as their number, not one of the lane's own.
    for n in [2, 4] {
        let mut g = multi(n);
        let printed = g.defs[cid("Headless Rider")].triggers.clone();
        std::sync::Arc::make_mut(&mut g.defs)[cid(BRISELA)].triggers = printed;
        put(&mut g, 0, "Headless Rider");
        let (_, cards) = brisela(&mut g);
        put(&mut g, 0, "Headless Rider");
        wrath(&mut g, vec![]);
        both_in(&g, cards, Zone::Graveyard);
        // Each Rider sees both Riders; Brisela sees them and herself, though she's no Zombie.
        assert_eq!(tokens(&g, 0, "Zombie").len(), 2 + 2 + 3, "{n} seats");
    }
}

#[test]
fn brisela_without_the_lanes_triggers_is_the_same() {
    // A lane card in a hand turns the lane on; nothing else changes as she dies.
    for n in [2, 4] {
        let end = |lane: bool| {
            let mut g = multi(n);
            let (b, cards) = brisela(&mut g);
            hand(&mut g, 0, if lane { "Headless Rider" } else { "Grizzly Bears" });
            murder(&mut g, b, vec![]);
            both_in(&g, cards, Zone::Graveyard);
            (
                life(&g),
                hand_len(&g, 0),
                g.battlefield.clone(),
                g.legal_actions().len(),
            )
        };
        assert_eq!(end(true), end(false), "{n} seats");
    }
}
