//! Push 4 core, lane bugs78: exploring isn't milling (CR 701.44a, 701.17a), and what an attacker was attacking
//! before it left combat (CR 508.5). Each test at 2 and 4 seats.
#![allow(dead_code)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, ObjId, Pending, Step, Target, Zone};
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

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Passes until seat `p` has priority, in this same step.
fn priority(g: &mut Game, p: usize) {
    let step = (g.turn, g.step);
    while g.pending != Pending::Priority(p) {
        assert!(matches!(g.pending, Pending::Priority(_)), "{:?}", g.pending);
        act(g, Action::PassPriority);
        assert_eq!((g.turn, g.step), step, "the step ended first");
    }
}

fn o(x: ObjId) -> Target {
    Target::Object(x)
}

/// Declares each attacker against its seat, leaving the triggers to resolve.
fn declare(g: &mut Game, attackers: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Seat `p` casts `name` at `at`, leaving everything on the stack.
fn aim(g: &mut Game, p: usize, name: &str, at: ObjId) {
    let c = hand(g, p, name);
    priority(g, p);
    act(g, Action::Cast(c));
    act(g, Action::Target(o(at)));
}

// ----- Exploring -----

/// A card on top of seat `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Seat 0 casts a Grizzly Bears, and everything resolves: `bin` answers whether an explored card goes to the
/// graveyard. Returns the Bears and how often that was asked.
fn bears_explore(g: &mut Game, bin: bool) -> (ObjId, usize) {
    let bears = hand(g, 0, "Grizzly Bears");
    act(g, Action::Cast(bears));
    let mut asked = 0;
    run(g, |g| {
        if g.decision == Some(Decision::May) {
            asked += 1;
            return if bin { Action::Yes } else { Action::No };
        }
        first(g)
    });
    (bears, asked)
}

/// CR 701.44a: "that player ... may put the revealed card into their graveyard". That isn't milling it (CR
/// 701.17a): no "whenever one or more nonland cards are milled", and Bruvac doesn't double it.
#[test]
fn an_explored_card_is_not_milled() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n - 1;
        put(&mut g, 0, "Path of Discovery");
        let queen = put(&mut g, 0, "Mirelurk Queen");
        put(&mut g, q, "Bruvac the Grandiloquent");
        let below = top(&mut g, 0, "Sol Ring");
        let bolt = top(&mut g, 0, "Lightning Bolt");
        let cards = hand_size(&g, 0);

        let mut keep = g.clone();
        let (bears, asked) = bears_explore(&mut keep, false);
        assert_eq!(
            (asked, counters(&keep, bears), zone(&keep, bolt)),
            (1, 1, Zone::Library)
        );
        assert_eq!(keep.players[0].library.last(), Some(&bolt), "back on top");

        let (bears, asked) = bears_explore(&mut g, true);
        assert_eq!(
            (asked, counters(&g, bears), zone(&g, bolt)),
            (1, 1, Zone::Graveyard)
        );
        assert_eq!(zone(&g, below), Zone::Library, "one card");
        assert_eq!((counters(&g, queen), hand_size(&g, 0)), (0, cards), "not milled");
        // A mill still counts.
        let ring = top(&mut g, q, "Sol Ring");
        let scour = hand(&mut g, 0, "Thought Scour");
        act(&mut g, Action::Cast(scour));
        act(&mut g, Action::Target(Target::Player(q)));
        run(&mut g, yes_or_first);
        assert_eq!((zone(&g, ring), counters(&g, queen)), (Zone::Graveyard, 1));
    }
}

/// The card did go from the library to the graveyard: "whenever one or more creature cards are put into your
/// graveyard from your library" (Unshakable Tail). It wasn't "milled this turn" (Raul, Trouble Shooter).
#[test]
fn an_explored_card_was_put_there_from_the_library() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Path of Discovery");
        put(&mut g, 0, "Unshakable Tail");
        let raul = put(&mut g, 0, "Raul, Trouble Shooter");
        let lions = top(&mut g, 0, "Savannah Lions");
        bears_explore(&mut g, true);
        assert_eq!(zone(&g, lions), Zone::Graveyard);
        assert_eq!(tokens(&g, 0, "Clue").len(), 1);
        let offered = |g: &Game, c: ObjId| {
            g.legal_actions()
                .iter()
                .any(|a| matches!(*a, Action::CastFromGraveyardAs(x, _) if x == c))
        };
        assert!(!offered(&g, lions), "not milled");
        let elves = top(&mut g, 0, "Llanowar Elves");
        act(&mut g, Action::Activate(raul, 0));
        run(&mut g, first);
        assert!(offered(&g, elves) && !offered(&g, lions));
    }
}

/// A land goes to hand: no counter and no question.
#[test]
fn an_explored_land_goes_to_hand() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Path of Discovery");
        let island = top(&mut g, 0, "Island");
        let (bears, asked) = bears_explore(&mut g, true);
        assert_eq!((asked, counters(&g, bears), zone(&g, island)), (0, 0, Zone::Hand));
        assert_eq!(g.players[0].graveyard.len(), 0);
    }
}

/// The other cards that explore: their revealed card goes to the graveyard too, if its owner says so.
#[test]
fn every_explore_can_put_the_card_into_the_graveyard() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Captain Kathryn Janeway");
        let ring = top(&mut g, 0, "Sol Ring");
        let (bears, asked) = bears_explore(&mut g, true);
        assert_eq!(
            (asked, counters(&g, bears), zone(&g, ring)),
            (1, 1, Zone::Graveyard)
        );

        let mut g = multi(n);
        let sulu = put(&mut g, 0, "Lieutenant Hikaru Sulu");
        let ring = top(&mut g, 0, "Sol Ring");
        declare(&mut g, &[(sulu, n - 1)]);
        run(&mut g, yes_or_first);
        assert_eq!((counters(&g, sulu), zone(&g, ring)), (1, Zone::Graveyard));

        // A Map token: "Target creature you control explores."
        let mut g = multi(n);
        let land = put(&mut g, 0, "Restless Anchorage");
        let bears = put(&mut g, 0, "Grizzly Bears");
        act(&mut g, Action::Activate(land, 0));
        run(&mut g, first);
        declare(&mut g, &[(land, n - 1)]);
        run(&mut g, first);
        advance(&mut g, |g| {
            g.step == Step::Main2 && g.pending == Pending::Priority(0)
        });
        let ring = top(&mut g, 0, "Sol Ring");
        let map = tokens(&g, 0, "Map")[0];
        act(&mut g, Action::Activate(map, 0));
        act(&mut g, Action::Target(o(bears)));
        run(&mut g, yes_or_first);
        assert_eq!((counters(&g, bears), zone(&g, ring)), (1, Zone::Graveyard));
    }
}
