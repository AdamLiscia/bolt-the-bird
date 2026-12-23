//! Cards push 4, engine lane "blockedby": a creature that lost its abilities also lost "can't be
//! blocked by", "can't block" and "can't attack or block unless" (CR 613.1f), and a third attack on
//! Crawlspace's controller is refused, not only left out of the legal actions (CR 508.1c).
//! Helpers copied from tests/w3_c_b.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

/// Kills `victim` with player 0's Murder, answering everything after with `f`.
fn murder(g: &mut Game, victim: ObjId, f: impl FnMut(&Game) -> Action) {
    let m = hand(g, 0, "Murder");
    act(g, Action::Cast(m));
    act(g, Action::Target(Target::Object(victim)));
    run(g, f);
}

/// Answers `Yes` to the first `yes` questions asked, then `No` (else the first legal action).
fn answers(yes: usize) -> impl FnMut(&Game) -> Action {
    let mut asked = 0;
    move |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Yes) || l.contains(&Action::No) {
            asked += 1;
            if asked <= yes && l.contains(&Action::Yes) {
                return Action::Yes;
            }
            if l.contains(&Action::No) {
                return Action::No;
            }
        }
        l[0]
    }
}

/// Starts seat `q`'s turn `turn` and passes until the first trigger of its upkeep is choosing a
/// target or the upkeep's stack resolves to `Main1`.
fn to_upkeep_target(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        matches!(g.pending, Pending::ChooseTarget(_)) || (g.step == Step::Main1 && g.items.is_empty())
    });
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A Commander game with only these lands per player (none of the five-of-each).
fn bare(n: usize, lands: &[&str]) -> Game {
    let mut g = game_with(n, 0);
    for p in 0..n {
        for l in lands {
            put(&mut g, p, l);
        }
    }
    g
}

/// `n` players without lands (few permanents, so no city's blessing), each with a card in hand.
fn empty(n: usize) -> Game {
    let mut g = bare(n, &[]);
    g.multi_combat = n > 2;
    for p in 0..n {
        hand(&mut g, p, "Plains");
    }
    g
}

/// The seat attacked: 1 of 2, or 2 of 4 (not next to seat 0).
fn attacked(n: usize) -> usize {
    n / 2
}

fn at(g: &Game, c: ObjId, q: usize) -> Action {
    if g.multi_combat {
        Action::AttackPlayer(c, q)
    } else {
        Action::Attack(c)
    }
}

fn to_attacks(g: &mut Game) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(0));
}

/// Seat 0 attacks `q` with `attacker`; whether `blocker` may block it. `q` needs another creature
/// that can, or no blocks would be asked for.
fn may_block(g: &mut Game, attacker: ObjId, q: usize, blocker: ObjId) -> bool {
    to_attacks(g);
    let a = at(g, attacker, q);
    act(g, a);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
    g.legal_actions().contains(&Action::Block { blocker, attacker })
}

/// (Attacker, a creature it can't be blocked by.)
const EVASIVE: &[(&str, &str)] = &[
    ("Stromkirk Noble", "Avacyn's Pilgrim"),
    ("Juggernaut", "Wall of Omens"),
    ("Formation Breaker", "Avacyn's Pilgrim"),
    ("Steel Leaf Champion", "Savannah Lions"),
    ("Questing Beast", "Savannah Lions"),
];

#[test]
fn an_attacker_without_abilities_can_be_blocked_by_anything() {
    for n in [2, 4] {
        for &(attacker, blocker) in EVASIVE {
            for lost in [false, true] {
                let mut g = empty(n);
                let q = attacked(n);
                let a = put(&mut g, 0, attacker);
                let b = put(&mut g, q, blocker);
                put(&mut g, q, "Serra Angel");
                if lost {
                    put(&mut g, 0, "Dress Down");
                }
                let may = may_block(&mut g, a, q, b);
                assert_eq!(
                    may, lost,
                    "{attacker} by {blocker}, {n} seats, abilities lost: {lost}"
                );
            }
        }
    }
}

#[test]
fn only_the_transformed_juggernaut_can_be_blocked_by_walls() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let elk = put(&mut g, 0, "Juggernaut");
        let other = put(&mut g, 0, "Juggernaut");
        let wall = put(&mut g, q, "Wall of Omens");
        put(&mut g, q, "Serra Angel");
        let aura = hand(&mut g, 0, "Kenrith's Transformation");
        cast_with(&mut g, aura, pick(vec![Target::Object(elk)]));
        to_attacks(&mut g);
        for c in [elk, other] {
            let a = at(&g, c, q);
            act(&mut g, a);
        }
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        let l = g.legal_actions();
        let blocks = |attacker| {
            l.contains(&Action::Block {
                blocker: wall,
                attacker,
            })
        };
        assert!(blocks(elk) && !blocks(other), "{n} seats: {l:?}");
    }
}

/// "Can't attack or block unless ...", the condition not met in `empty`.
const HELD_BACK: &[&str] = &[
    "Wayward Swordtooth",
    "Bontu the Glorified",
    "Topiary Stomper",
    "Lupine Prototype",
    "Relic Golem",
    "The Ancient One",
];

#[test]
fn a_blocker_without_abilities_can_block() {
    for n in [2, 4] {
        for &blocker in ["Carrion Feeder", "Bloodghast"].iter().chain(HELD_BACK) {
            for lost in [false, true] {
                let mut g = empty(n);
                let q = attacked(n);
                let a = put(&mut g, 0, "Grizzly Bears");
                let b = put(&mut g, q, blocker);
                put(&mut g, q, "Serra Angel");
                if lost {
                    put(&mut g, 0, "Dress Down");
                }
                let may = may_block(&mut g, a, q, b);
                assert_eq!(may, lost, "{blocker}, {n} seats, abilities lost: {lost}");
            }
        }
    }
}

#[test]
fn a_creature_without_its_restriction_can_attack() {
    for n in [2, 4] {
        for &attacker in HELD_BACK {
            for lost in [false, true] {
                let mut g = empty(n);
                let q = attacked(n);
                let a = put(&mut g, 0, attacker);
                put(&mut g, 0, "Grizzly Bears"); // something can always attack
                if lost {
                    put(&mut g, q, "Dress Down");
                }
                to_attacks(&mut g);
                let may = g.legal_actions().contains(&at(&g, a, q));
                assert_eq!(may, lost, "{attacker}, {n} seats, abilities lost: {lost}");
            }
        }
    }
}

#[test]
fn crawlspace_refuses_a_third_attacker_at_two_seats() {
    let mut g = game2();
    put(&mut g, 1, "Crawlspace");
    let ugin = put(&mut g, 1, "Ugin, the Ineffable");
    g.objects[ugin.0 as usize].loyalty = 4;
    let lions: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Savannah Lions")).collect();
    to_attacks(&mut g);
    act(&mut g, Action::Attack(lions[0]));
    act(&mut g, Action::Attack(lions[1]));
    let third = Action::Attack(lions[2]);
    assert!(!g.legal_actions().contains(&third));
    assert!(g.apply(third).is_err(), "refused, not only left out");
    assert!(!g.obj(lions[2]).tapped);
    assert_eq!(g.combat.as_ref().unwrap().attackers, lions[..2]);
    // Their planeswalker isn't "you".
    act(&mut g, Action::AttackPlaneswalker(lions[2], ugin));
    assert_eq!(g.combat.as_ref().unwrap().attackers, lions);
}

#[test]
fn crawlspace_refuses_a_third_attacker_only_at_its_controller() {
    let mut g = multi(4);
    put(&mut g, 2, "Crawlspace");
    let lions: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, "Savannah Lions")).collect();
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(lions[0], 2));
    act(&mut g, Action::AttackPlayer(lions[1], 2));
    assert!(g.apply(Action::AttackPlayer(lions[2], 2)).is_err());
    act(&mut g, Action::AttackPlayer(lions[2], 1));
    act(&mut g, Action::AttackPlayer(lions[3], 1));
    assert_eq!(g.combat.as_ref().unwrap().attackers, lions);
}

#[test]
fn without_crawlspace_a_third_attacker_is_accepted() {
    let mut g = game2();
    let lions: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Savannah Lions")).collect();
    to_attacks(&mut g);
    for &c in &lions {
        act(&mut g, Action::Attack(c));
    }
    assert_eq!(g.combat.as_ref().unwrap().attackers, lions);
}
