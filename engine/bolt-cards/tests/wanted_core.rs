//! 12-14 wanted batch, core group (f3): Oko, Thief of Crowns and Pernicious Deed. Helpers copied from
//! tests/unban_1214.rs.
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

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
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

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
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

/// Taps all of `p`'s lands except `keep` of the land named `name`.
fn only_lands(g: &mut Game, p: usize, name: &str, keep: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    let mut kept = 0;
    for x in lands {
        if g.def_of(x).name == name && kept < keep {
            kept += 1;
            continue;
        }
        g.objects[x.0 as usize].tapped = true;
    }
}

fn pool_can(g: &Game, p: usize, color: usize) -> usize {
    g.players[p].pool.iter().filter(|m| m.colors[color]).count()
}

#[test]
fn the_core_group_is_supported() {
    for &name in bolt_cards::scripts::WANTED_CORE_SCRIPTED {
        supported(name);
    }
}

fn oko(g: &mut Game) -> ObjId {
    let oko = put(g, 0, "Oko, Thief of Crowns");
    g.objects[oko.0 as usize].loyalty = 4; // a planeswalker put straight in has none (CR 306.5b)
    oko
}

#[test]
fn oko_plus_two_makes_a_food() {
    let mut g = game2();
    let o = oko(&mut g);
    act(&mut g, Action::Loyalty(o, 0));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Food"), 1);
    assert_eq!(g.obj(o).loyalty, 6);
}

#[test]
fn oko_plus_one_turns_an_opponents_sol_ring_into_a_vanilla_green_elk() {
    let mut g = game4();
    let o = oko(&mut g);
    let ring = put(&mut g, 2, "Sol Ring");
    act(&mut g, Action::Loyalty(o, 1));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    let t = g.types_of(ring);
    assert!(
        t.creature && !t.artifact,
        "a creature, no longer an artifact (CR 205.1b)"
    );
    assert_eq!((g.power(ring), g.toughness(ring)), (3, 3));
    assert_eq!(g.colors_of(ring), [false, false, false, false, true], "green");
    assert!(g.has_subtype(ring, "Elk"));
    assert!(!g.has_subtype(ring, "Human"), "no other creature types");
    assert_eq!(g.obj(ring).controller, 2, "control doesn't change");
    assert_eq!(g.obj(o).loyalty, 5);
}

#[test]
fn oko_plus_one_on_a_creature_drops_its_types_and_abilities() {
    let mut g = game2();
    let o = oko(&mut g);
    let elves = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Loyalty(o, 1));
    run(&mut g, pick(vec![Target::Object(elves)]));
    assert!(
        g.has_subtype(elves, "Elk") && !g.has_subtype(elves, "Elf"),
        "an Elk, not an Elf"
    );
    assert_eq!((g.power(elves), g.toughness(elves)), (3, 3));
    g.objects[elves.0 as usize].since_turn = 0;
    g.objects[elves.0 as usize].tapped = false;
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.pending == Pending::Priority(1) && g.step == Step::Main1
    });
    assert!(
        !g.legal_actions().contains(&Action::Activate(elves, 0)),
        "its mana ability is gone"
    );
}

#[test]
fn oko_minus_five_swaps_only_with_power_three_or_less() {
    let mut g = game2();
    let o = oko(&mut g);
    g.objects[o.0 as usize].loyalty = 6;
    let food = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    act(&mut g, Action::Loyalty(o, 2));
    let mut offered = vec![];
    let mut answers = vec![Target::Object(food), Target::Object(bears)].into_iter();
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if matches!(g.pending, Pending::ChooseTarget(_)) {
            offered.push(l.clone());
            if let Some(t) = answers.next() {
                return Action::Target(t);
            }
        }
        l[0]
    });
    assert!(
        !offered[1].contains(&Action::Target(Target::Object(big))),
        "power 6 isn't offered"
    );
    assert_eq!(g.obj(bears).controller, 0, "you get the Bears");
    assert_eq!(g.obj(food).controller, 1, "they get your artifact");
    assert_eq!(g.obj(big).controller, 1);
    assert_eq!(g.obj(o).loyalty, 1);
}

#[test]
fn pernicious_deed_destroys_artifacts_creatures_enchantments_up_to_x() {
    let mut g = game4();
    let deed = put(&mut g, 0, "Pernicious Deed");
    let ring = put(&mut g, 1, "Sol Ring"); // MV 1 artifact
    let bears = put(&mut g, 2, "Grizzly Bears"); // MV 2 creature
    let seal = put(&mut g, 3, "Seal of Primordium"); // MV 2 enchantment
    let big = put(&mut g, 1, "Colossal Dreadmaw"); // MV 6
    let elves = put(&mut g, 0, "Llanowar Elves"); // yours too
    let forest = named(&g, 1, "Forest")[0];
    let x2 = Action::ActivateX {
        id: deed,
        n: 0,
        victim: None,
        x: 2,
    };
    assert!(g.legal_actions().contains(&x2), "X is the player's choice");
    act(&mut g, x2);
    settle(&mut g);
    assert_eq!(g.obj(deed).zone, Zone::Graveyard, "sacrificed as a cost");
    for c in [ring, bears, seal, elves] {
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "{}", g.def_of(c).name);
    }
    assert_eq!(g.obj(big).zone, Zone::Battlefield, "MV 6 stays");
    assert_eq!(g.obj(forest).zone, Zone::Battlefield, "lands stay");
}
