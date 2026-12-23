//! Push 4 core, lane bugs93: what lanes doublers, counters3 and kwcounters2 left out when a player puts counters.
//! "Double the number of each kind of counter" (Vorel, Deepglow Skate) sees every kind; fate, -0/-1 and corpse
//! counters ask Vorinclex, Monstrous Raider (twice as many of yours, half of an opponent's, rounded down) and
//! Doubling Season (if an effect puts them, not a cost).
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
    g.multi_combat = n > 2;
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

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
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

const VORINCLEX: &str = "Vorinclex, Monstrous Raider";
const SEASON: &str = "Doubling Season";

/// `f` at two and four seats: without Vorinclex, with player 0's, and with an opponent's. It gets the game,
/// the opponent (seat 1 of 2, seat 2 of 4) and how many counters land when player 0 puts that many.
fn tables(mut f: impl FnMut(&mut Game, usize, &dyn Fn(i32) -> i32)) {
    for n in [2, 4] {
        for owner in [None, Some(0), Some(n / 2)] {
            let mut g = game_n(n);
            if let Some(q) = owner {
                put(&mut g, q, VORINCLEX);
            }
            let times = move |k: i32| match owner {
                None => k,
                Some(0) => 2 * k,
                _ => k / 2,
            };
            f(&mut g, n / 2, &times);
        }
    }
}

/// Resolves everything, choosing `at` whenever it's offered as a target, else the first legal answer.
fn settle_at(g: &mut Game, at: Target) {
    run(g, |g| {
        let l = g.legal_actions();
        let a = Action::Target(at);
        if l.contains(&a) {
            a
        } else {
            l[0]
        }
    });
}

fn cast(g: &mut Game, name: &str) -> ObjId {
    supported(name);
    let c = hand(g, 0, name);
    act(g, Action::Cast(c));
    c
}

/// Player 0 casts `name`; everything it targets is `at`.
fn cast_at(g: &mut Game, name: &str, at: Target) -> ObjId {
    let c = cast(g, name);
    settle_at(g, at);
    c
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

// ---------------------------------------------------------------- double each kind of counter

#[test]
fn vorel_doubles_every_kind() {
    tables(|g, _, times| {
        let relic = put(g, 0, "Coalition Relic");
        let o = &mut g.objects[relic.0 as usize];
        o.kind_counters = 3;
        o.stun = 2;
        o.incubation = 1;
        o.slime = 3;
        o.quest = 1;
        o.time_counters = 2;
        o.shield_counters = 2;
        let vorel = put(g, 0, "Vorel of the Hull Clade");
        act(g, Action::Activate(vorel, 0));
        settle_at(g, Target::Object(relic));
        let o = g.obj(relic);
        assert_eq!(o.kind_counters, 3 + times(3));
        assert_eq!(o.stun, 2 + times(2));
        assert_eq!(o.incubation, 1 + times(1));
        assert_eq!(o.slime, 3 + times(3));
        assert_eq!(o.quest, 1 + times(1));
        assert_eq!(o.time_counters as i32, 2 + times(2));
        assert_eq!(o.shield_counters as i32, 2 + times(2));
    });
}

fn made(g: &Game, sub: &str) -> usize {
    g.permanents(0)
        .filter(|&x| g.is_token(x) && g.has_subtype(x, sub))
        .count()
}

/// Lore counters are a kind too, and each chapter they reach triggers (CR 715.2b).
#[test]
fn deepglow_skate_doubles_lore_counters() {
    tables(|g, _, times| {
        let oath = put(g, 0, "Oath of Eorl");
        g.objects[oath.0 as usize].lore = 1;
        cast_at(g, "Deepglow Skate", Target::Object(oath));
        assert_eq!(made(g, "Soldier"), 0, "chapter I was before");
        assert_eq!(made(g, "Knight"), if times(1) >= 1 { 2 } else { 0 }, "chapter II");
        if times(1) == 2 {
            assert_eq!(zone(g, oath), Zone::Graveyard, "after chapter III");
        } else {
            assert_eq!(g.obj(oath).lore as i32, 1 + times(1));
        }
    });
}

// ---------------------------------------------------------------- fate, -0/-1 and corpse counters

#[test]
fn oblivion_stones_fate_counter() {
    tables(|g, far, times| {
        let ring = put(g, far, "Sol Ring");
        let stone = put(g, 0, "Oblivion Stone");
        act(g, Action::Activate(stone, 0));
        settle_at(g, Target::Object(ring));
        assert_eq!(g.lppc_has_fate(ring), times(1) > 0);
    });
}

/// Wall of Roots' counter is a cost: Vorinclex sees it, Doubling Season doesn't. The mana comes all the same.
#[test]
fn wall_of_roots_pays_with_its_counter() {
    tables(|g, _, times| {
        put(g, 0, SEASON);
        let wall = put(g, 0, "Wall of Roots");
        let before = g.toughness(wall);
        act(g, Action::Activate(wall, 0));
        settle(g);
        assert_eq!(g.toughness(wall), before - times(1));
        assert_eq!(g.players[0].pool.len(), 1);
    });
}

/// Shield Sphere's counter comes from a triggered ability, so Doubling Season sees it.
#[test]
fn shield_sphere_with_doublers() {
    for n in [2, 4] {
        let far = n / 2;
        for (vorinclex, season, less) in [
            (None, false, 1),
            (None, true, 2),
            (Some(far), false, 2),
            (Some(far), true, 4),
            (Some(0), false, 0),
            (Some(0), true, 1),
        ] {
            let mut g = game_n(n);
            if let Some(q) = vorinclex {
                put(&mut g, q, VORINCLEX);
            }
            if season {
                put(&mut g, far, SEASON);
            }
            let elves = put(&mut g, 0, "Llanowar Elves"); // 1 damage: the Sphere lives
            let sphere = put(&mut g, far, "Shield Sphere");
            advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
            let attack = if n == 2 {
                Action::Attack(elves)
            } else {
                Action::AttackPlayer(elves, far)
            };
            act(&mut g, attack);
            act(&mut g, Action::FinishAttacks);
            advance(&mut g, |g| g.pending == Pending::DeclareBlockers(far));
            act(
                &mut g,
                Action::Block {
                    blocker: sphere,
                    attacker: elves,
                },
            );
            act(&mut g, Action::FinishBlocks);
            advance(&mut g, |g| g.step == Step::Main2);
            assert_eq!(g.toughness(sphere), 6 - less, "{n} seats {vorinclex:?} {season}");
        }
    }
}

/// Without its corpse counter the creature is still exiled if it would leave.
#[test]
fn from_the_catacombs_with_vorinclex() {
    tables(|g, _, times| {
        let bear = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
        cast_at(g, "From the Catacombs", Target::Object(bear));
        assert_eq!(zone(g, bear), Zone::Battlefield);
        assert_eq!(g.obj(bear).corpse_counter, times(1) > 0);
        cast_at(g, "Murder", Target::Object(bear));
        assert_eq!(zone(g, bear), Zone::Exile);
    });
}
