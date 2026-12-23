//! Push 4 core, lane bugs24, at two and four seats: effects that looked only at seats 0 and 1, and
//! "exile it, then return it" under its owner's or your control as the card says.
//! Helpers copied from tests/w4_c_bugs19.rs.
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
    Action, CardDef, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone,
};
use common::{act, obj};
use std::sync::Arc;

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
fn game_of(defs: Arc<Vec<CardDef>>, n: usize, k: usize) -> Game {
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

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Picks or targets the cards of `want`, each once and in this order, then stops.
fn take(want: &[ObjId]) -> impl FnMut(&Game) -> Action {
    let mut left = want.to_vec();
    move |g: &Game| {
        let l = g.legal_actions();
        for i in 0..left.len() {
            for a in [Action::Pick(left[i]), Action::Target(obj(left[i]))] {
                if l.contains(&a) {
                    left.remove(i);
                    return a;
                }
            }
        }
        no_or_first(g)
    }
}

/// Seat 0 casts `name` and everything resolves.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    run(g, f);
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// `owner`'s card on the battlefield under seat 0's control.
fn stolen(g: &mut Game, owner: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = 0;
    id
}

/// Passes to the next turn, answering targets and decisions with `f`.
fn to_next_turn(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.turn == 3 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

/// Where `id` is and who controls it.
fn place(g: &Game, id: ObjId) -> (Zone, usize) {
    (g.obj(id).zone, g.obj(id).controller)
}

// ---- every graveyard, every player's creatures ----

#[test]
fn rise_of_the_dark_realms_takes_the_creatures_of_every_graveyard() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mut creatures = Vec::new();
        let mut rest = Vec::new();
        for p in 0..n {
            creatures.push(graveyard(&mut g, p, "Grizzly Bears"));
            rest.push(graveyard(&mut g, p, "Sol Ring"));
        }
        cast(&mut g, "Rise of the Dark Realms", first);
        for (p, &c) in creatures.iter().enumerate() {
            assert_eq!(place(&g, c), (Zone::Battlefield, 0), "seat {p}'s, of {n}");
        }
        for &c in &rest {
            assert_eq!(g.obj(c).zone, Zone::Graveyard, "not a creature card");
        }
    }
}

#[test]
fn raise_the_past_still_takes_only_yours() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let cards: Vec<ObjId> = (0..n).map(|p| graveyard(&mut g, p, "Grizzly Bears")).collect();
        cast(&mut g, "Raise the Past", first);
        for (p, &c) in cards.iter().enumerate() {
            let zone = if p == 0 {
                Zone::Battlefield
            } else {
                Zone::Graveyard
            };
            assert_eq!(g.obj(c).zone, zone, "seat {p}'s, of {n}");
        }
    }
}

#[test]
fn open_the_vaults_returns_every_players_cards_to_their_owners() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let mut back = Vec::new();
        for p in 0..n {
            back.push((p, graveyard(&mut g, p, "Sol Ring")));
            back.push((p, graveyard(&mut g, p, "Impact Tremors")));
        }
        let bears = graveyard(&mut g, n / 2, "Grizzly Bears");
        cast(&mut g, "Open the Vaults", first);
        for (p, c) in back {
            assert_eq!(place(&g, c), (Zone::Battlefield, p), "seat {p}'s, of {n}");
        }
        assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    }
}

#[test]
fn each_creature_on_the_battlefield_counts_for_the_cost() {
    // Blasphemous Act, {8}{R}, with five lands: castable from the fourth creature on. Vanquish the
    // Horde, {6}{W}{W}, from the third.
    for n in [2, 4] {
        for (name, needed) in [("Blasphemous Act", 4), ("Vanquish the Horde", 3)] {
            supported(name);
            let mut g = game_with(n, 1);
            // One color of land only: {W}{W} needs a second Plains.
            let lands = named(&g, 0, "Island");
            for l in lands {
                g.objects[l.0 as usize].tapped = true;
            }
            put(&mut g, 0, "Plains");
            let spell = hand(&mut g, 0, name);
            for k in 0..needed {
                assert!(
                    !can(&g, Action::Cast(spell)),
                    "{name} with {k} creatures at {n} seats"
                );
                put(&mut g, if k % 2 == 0 { n - 1 } else { n / 2 }, "Grizzly Bears");
            }
            assert!(can(&g, Action::Cast(spell)), "{name} with {needed} at {n} seats");
        }
    }
}

// ---- "under its owner's control", "under your control" ----

#[test]
fn a_spell_returns_a_creature_you_took_under_whose_control_it_says() {
    for n in [2, 4] {
        let q = n / 2;
        for (name, to) in [
            ("Displace", q),
            ("Ephemerate", q),
            ("Blur", q),
            ("Acrobatic Maneuver", q),
            ("Ghostly Flicker", 0),
            ("Cloudshift", 0),
        ] {
            let mut g = game_n(n);
            let theirs = stolen(&mut g, q, "Grizzly Bears");
            let mine = put(&mut g, 0, "Savannah Lions");
            let was = [g.obj(theirs).zcc, g.obj(mine).zcc];
            cast(&mut g, name, take(&[theirs, mine]));
            assert_eq!(place(&g, theirs), (Zone::Battlefield, to), "{name} at {n} seats");
            assert_eq!(g.obj(theirs).zcc, was[0] + 2, "{name}: exiled and returned");
            assert_eq!(place(&g, mine), (Zone::Battlefield, 0), "{name}");
            let two = name == "Displace" || name == "Ghostly Flicker";
            assert_eq!(g.obj(mine).zcc, was[1] + if two { 2 } else { 0 }, "{name}");
        }
    }
}

#[test]
fn a_trigger_returns_a_creature_you_took_under_whose_control_it_says() {
    for n in [2, 4] {
        let q = n / 2;
        for (name, to) in [
            ("Teleportation Circle", q),
            ("The Mind Stone", q),
            ("Conjurer's Closet", 0),
        ] {
            supported(name);
            let mut g = game_n(n);
            let source = put(&mut g, 0, name);
            if name == "The Mind Stone" {
                act(&mut g, Action::Activate(source, 0)); // harness it
                settle(&mut g);
            }
            let theirs = stolen(&mut g, q, "Grizzly Bears");
            let was = g.obj(theirs).zcc;
            let mut want = take(&[theirs]);
            to_next_turn(
                &mut g,
                |g| {
                    if can(g, Action::Yes) {
                        Action::Yes
                    } else {
                        want(g)
                    }
                },
            );
            assert_eq!(place(&g, theirs), (Zone::Battlefield, to), "{name} at {n} seats");
            assert_eq!(g.obj(theirs).zcc, was + 2, "{name}: exiled and returned");
        }
        let mut g = game_n(n);
        put(&mut g, 0, "Displacer Kitten");
        let theirs = stolen(&mut g, q, "Grizzly Bears");
        cast(&mut g, "Opt", take(&[theirs]));
        assert_eq!(place(&g, theirs), (Zone::Battlefield, q), "Displacer Kitten");
    }
}

#[test]
fn argent_sphinx_returns_under_the_control_of_whoever_activated_it() {
    for n in [2, 4] {
        let mut g = game_n(n);
        let sphinx = stolen(&mut g, n / 2, "Argent Sphinx");
        for _ in 0..3 {
            put(&mut g, 0, "Sol Ring");
        }
        act(&mut g, Action::Activate(sphinx, 0));
        settle(&mut g);
        assert_eq!(g.obj(sphinx).zone, Zone::Exile);
        to_next_turn(&mut g, first);
        assert_eq!(place(&g, sphinx), (Zone::Battlefield, 0), "{n} seats");
    }
}

#[test]
fn a_permanent_you_own_is_yours_whoever_controls_it() {
    // Charming Prince and Venser, the Sojourner.
    for n in [2, 4] {
        let q = n / 2;
        for venser in [false, true] {
            let mut g = game_n(n);
            let taken = put(&mut g, 0, "Grizzly Bears");
            g.objects[taken.0 as usize].controller = q;
            let mine = put(&mut g, 0, "Savannah Lions");
            let theirs = stolen(&mut g, q, "Llanowar Elves");
            if venser {
                let v = put(&mut g, 0, "Venser, the Sojourner");
                g.objects[v.0 as usize].loyalty = 3;
                act(&mut g, Action::Loyalty(v, 0));
            } else {
                let prince = hand(&mut g, 0, "Charming Prince");
                act(&mut g, Action::Cast(prince));
                advance(&mut g, |g| can(g, Action::Mode(2)));
                act(&mut g, Action::Mode(2));
            }
            let offered = object_targets(&g);
            assert!(offered.contains(&taken) && offered.contains(&mine), "{n} seats");
            assert!(!offered.contains(&theirs), "{n} seats: not one you own");
            act(&mut g, Action::Target(obj(taken)));
            settle(&mut g);
            assert_eq!(g.obj(taken).zone, Zone::Exile);
            to_next_turn(&mut g, first);
            assert_eq!(place(&g, taken), (Zone::Battlefield, 0), "{n} seats");
        }
    }
}
