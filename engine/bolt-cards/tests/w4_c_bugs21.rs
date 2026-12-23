//! Cards push 4, engine lane bugs21: three faults in older pieces. "Until your next turn" ends as that
//! player's next turn begins, whatever turns come before it (game/w4c_bugs21.rs); an emblem's ability
//! has the emblem as its source (CR 113.7, 114); the nonbasic land types are CR 205.3i's.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Target, Zone};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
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

fn at_object(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

fn at_player(q: usize) -> Action {
    Action::Target(Target::Player(q))
}

/// Wants these answers, the first that's legal; else the first legal action.
fn want(list: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        list.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

/// A planeswalker of seat 0's, ready to use its last ability.
fn walker(g: &mut Game, name: &str, loyalty: i32) -> ObjId {
    let x = put(g, 0, name);
    g.objects[x.0 as usize].loyalty = loyalty;
    x
}

// ---- 1. "Until your next turn" (`Effect::PumpUntilYourNextTurn`) ----

/// Seat 0's Jace gives the last seat's Serra Angel -3/-0 until seat 0's next turn.
fn weakened(n: usize) -> (Game, ObjId) {
    let mut g = multi(n);
    let angel = put(&mut g, n - 1, "Serra Angel");
    let jace = walker(&mut g, "Jace, the Perfected Mind", 5);
    act(&mut g, Action::Loyalty(jace, 0));
    run(&mut g, want(vec![at_object(angel)]));
    assert_eq!(pt(&g, angel), (1, 4), "{n} seats");
    (g, angel)
}

#[test]
fn until_your_next_turn_lasts_through_every_other_seats_turn() {
    for n in [2, 3, 4] {
        let (mut g, angel) = weakened(n);
        for q in 1..n {
            turn_of(&mut g, 3 + q as u32, q);
            assert_eq!(pt(&g, angel), (1, 4), "{n} seats, seat {q}'s turn");
        }
        turn_of(&mut g, 3 + n as u32, 0);
        assert_eq!(pt(&g, angel), (4, 4), "{n} seats, your next turn");
    }
}

#[test]
fn until_your_next_turn_ends_as_your_extra_turn_begins() {
    for n in [2, 4] {
        let (mut g, angel) = weakened(n);
        let again = hand(&mut g, 0, "Temporal Manipulation");
        act(&mut g, Action::Cast(again));
        settle(&mut g);
        turn_of(&mut g, 4, 0);
        assert_eq!(
            pt(&g, angel),
            (4, 4),
            "{n} seats: the extra turn is your next turn"
        );
    }
}

#[test]
fn until_the_next_turn_of_a_player_who_left_ends_when_it_would_have_begun() {
    // CR 800.4m.
    let (mut g, angel) = weakened(4);
    g.concede(0);
    for q in 1..4 {
        turn_of(&mut g, 3 + q as u32, q);
        assert_eq!(pt(&g, angel), (1, 4), "seat {q}'s turn");
    }
    turn_of(&mut g, 7, 1);
    assert_eq!(pt(&g, angel), (4, 4), "past the seat that left");
}

// ---- 2. An emblem's ability: its source is the emblem (CR 113.7, 114.3, 114.5) ----

/// Seat 0 with Chandra, Dressed to Kill's emblem; she used her last loyalty.
fn with_chandras_emblem(n: usize) -> Game {
    let mut g = multi(n);
    let chandra = walker(&mut g, "Chandra, Dressed to Kill", 7);
    act(&mut g, Action::Loyalty(chandra, 2));
    settle(&mut g);
    assert_eq!(g.obj(chandra).zone, Zone::Graveyard);
    g
}

/// Seat 0 casts Lightning Bolt at seat `q`; stops as the emblem's trigger asks for its target.
fn bolt_and_trigger(g: &mut Game, q: usize) {
    let bolt = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(bolt));
    act(g, at_player(q));
    let mut guard = 0;
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        guard += 1;
        assert!(guard < 50, "the emblem's trigger has a target");
        act(g, Action::PassPriority);
    }
}

#[test]
fn an_emblem_damages_a_creature_with_protection_from_its_planeswalkers_color() {
    for n in [2, 4] {
        let mut g = with_chandras_emblem(n);
        // Protection from red and from green.
        let sphinx = put(&mut g, n - 1, "Sphinx of the Steel Wind");
        let bolt = hand(&mut g, 0, "Lightning Bolt");
        act(&mut g, Action::Cast(bolt));
        assert!(!object_targets(&g).contains(&sphinx), "the Bolt is red");
        act(&mut g, at_player(n - 1));
        let mut guard = 0;
        while !matches!(g.pending, Pending::ChooseTarget(_)) {
            guard += 1;
            assert!(guard < 50, "the emblem's trigger has a target");
            act(&mut g, Action::PassPriority);
        }
        assert!(object_targets(&g).contains(&sphinx), "the emblem has no color");
        act(&mut g, at_object(sphinx));
        settle(&mut g);
        assert_eq!(g.obj(sphinx).damage, 1, "{n} seats");
        assert_eq!(g.check_invariants(), Ok(()));
    }
}

#[test]
fn an_emblem_isnt_a_red_source() {
    for n in [2, 4] {
        // "If a red source you control would deal damage to an opponent ..., it deals that much
        // damage plus 2 instead."
        let mut g = with_chandras_emblem(n);
        put(&mut g, 0, "Torbran, Thane of Red Fell");
        bolt_and_trigger(&mut g, n - 1);
        act(&mut g, at_player(n - 1));
        settle(&mut g);
        assert_eq!(life(&g)[n - 1], 40 - (3 + 2) - 1, "{n} seats");
    }
}

#[test]
fn an_emblem_is_its_owners_source_whoever_owns_the_planeswalker() {
    for n in [2, 4] {
        // The last seat's Chandra under seat 0's control: seat 0 gets the emblem (CR 114.2), and
        // damage its sources deal to opponents is doubled.
        let mut g = multi(n);
        let chandra = put(&mut g, n - 1, "Chandra, Dressed to Kill");
        g.objects[chandra.0 as usize].controller = 0;
        g.objects[chandra.0 as usize].loyalty = 7;
        act(&mut g, Action::Loyalty(chandra, 2));
        settle(&mut g);
        assert_eq!(
            (g.obj(chandra).zone, g.obj(chandra).controller),
            (Zone::Graveyard, n - 1)
        );
        put(&mut g, 0, "Twinflame Tyrant");
        bolt_and_trigger(&mut g, n - 1);
        act(&mut g, at_player(n - 1));
        settle(&mut g);
        assert_eq!(life(&g)[n - 1], 40 - 6 - 2, "{n} seats");
    }
}

#[test]
fn an_emblem_targets_past_protection_from_its_planeswalkers_color() {
    for n in [2, 4] {
        let mut g = multi(n);
        // Venser is white and blue.
        let venser = walker(&mut g, "Venser, the Sojourner", 8);
        act(&mut g, Action::Loyalty(venser, 2));
        settle(&mut g);
        let piledriver = put(&mut g, n - 1, "Goblin Piledriver"); // protection from blue
        bolt_and_trigger(&mut g, n - 1);
        assert!(object_targets(&g).contains(&piledriver), "{n} seats");
        act(&mut g, at_object(piledriver));
        settle(&mut g);
        assert_eq!(g.obj(piledriver).zone, Zone::Exile);
    }
}

#[test]
fn a_planeswalkers_own_ability_still_has_its_color() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Torbran, Thane of Red Fell");
        let chandra = walker(&mut g, "Chandra, Dressed to Kill", 3);
        act(&mut g, Action::Loyalty(chandra, 0));
        run(&mut g, want(vec![at_player(n - 1)]));
        assert_eq!(life(&g)[n - 1], 40 - (1 + 2), "{n} seats");
    }
}

// ---- 3. The nonbasic land types (CR 205.3i) ----

#[test]
fn the_nonbasic_land_types_are_those_of_the_rules() {
    // CR 205.3i (November 6, 2026): "The land types are Cave, Desert, Forest, Gate, Island, Lair,
    // Locus, Mine, Mountain, Plains, Planet, Power-Plant, Sphere, Swamp, Tower, Town, and Urza's. Of
    // that list, Forest, Island, Mountain, Plains, and Swamp are the basic land types."
    const ALL: &str = "Cave, Desert, Forest, Gate, Island, Lair, Locus, Mine, Mountain, Plains, Planet, \
                       Power-Plant, Sphere, Swamp, Tower, Town, Urza's";
    let basic = ["Forest", "Island", "Mountain", "Plains", "Swamp"];
    for n in [2, 4] {
        let mut g = multi(n);
        let nexus = put(&mut g, 0, "Planar Nexus");
        let changeling = put(&mut g, 0, "Universal Automaton");
        for ty in ALL.split(", ") {
            assert_eq!(g.has_subtype(nexus, ty), !basic.contains(&ty), "{ty}");
            assert!(!g.has_subtype(changeling, ty), "{ty} is no creature type");
        }
        assert!(!g.has_subtype(nexus, "Cloud"), "no land type");
    }
}
