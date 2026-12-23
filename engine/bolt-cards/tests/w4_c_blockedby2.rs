//! Cards push 4, engine lane "blockedby2": a creature that lost its abilities also lost "attacks
//! each combat if able", "can only attack alone", its other printed limits on attacking, "must be
//! blocked if able" and defender (CR 613.1f). What another effect makes it do still counts.
//! Helpers copied from tests/w4_c_blockedby.rs.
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

fn offered(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// "Attacks each combat if able."
const EAGER: &[&str] = &[
    "Juggernaut",
    "Flamewake Phoenix",
    "Toski, Bearer of Secrets",
    "Ruric Thar, the Unbowed",
    "Khârn the Betrayer",
    "Ulamog's Crusher",
    "Daring Fiendbonder",
    "Planet Killer",
    "Anje's Ravager",
];

#[test]
fn a_creature_without_abilities_need_not_attack() {
    for n in [2, 4] {
        for &name in EAGER {
            for lost in [false, true] {
                let mut g = empty(n);
                let q = attacked(n);
                let c = put(&mut g, 0, name);
                if lost {
                    put(&mut g, q, "Dress Down");
                }
                to_attacks(&mut g);
                assert!(offered(&g, at(&g, c, q)), "{name} may attack");
                let may_stay = offered(&g, Action::FinishAttacks);
                assert_eq!(may_stay, lost, "{name}, {n} seats, abilities lost: {lost}");
            }
        }
    }
}

#[test]
fn another_juggernaut_still_has_to_attack() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let elk = put(&mut g, 0, "Juggernaut");
        let other = put(&mut g, 0, "Juggernaut");
        let aura = hand(&mut g, 0, "Kenrith's Transformation");
        cast_with(&mut g, aura, pick(vec![Target::Object(elk)]));
        to_attacks(&mut g);
        assert!(!offered(&g, Action::FinishAttacks), "{n} seats");
        let a = at(&g, other, q);
        act(&mut g, a);
        assert!(offered(&g, at(&g, elk, q)));
        assert!(offered(&g, Action::FinishAttacks), "the Elk may stay, {n} seats");
    }
}

#[test]
fn a_goaded_creature_without_abilities_still_has_to_attack() {
    for n in [2, 4] {
        let mut g = empty(n);
        let q = attacked(n);
        let c = put(&mut g, 0, "Juggernaut");
        let zcc = g.obj(c).zcc;
        let aura = put(&mut g, q, "Martial Impetus"); // "is goaded"
        g.objects[aura.0 as usize].attached_to = Some((c, zcc));
        put(&mut g, q, "Dress Down");
        to_attacks(&mut g);
        assert!(!offered(&g, Action::FinishAttacks), "{n} seats");
        if n > 2 {
            assert!(offered(&g, at(&g, c, 1)));
            assert!(
                !offered(&g, at(&g, c, q)),
                "a player other than the one goading it"
            );
        }
    }
}

#[test]
fn master_of_cruelties_without_abilities_attacks_with_others() {
    for n in [2, 4] {
        for lost in [false, true] {
            for master_first in [false, true] {
                let mut g = empty(n);
                let q = attacked(n);
                let master = put(&mut g, 0, "Master of Cruelties");
                let lions = put(&mut g, 0, "Savannah Lions");
                if lost {
                    put(&mut g, q, "Dress Down");
                }
                let (one, two) = if master_first {
                    (master, lions)
                } else {
                    (lions, master)
                };
                to_attacks(&mut g);
                let a = at(&g, one, q);
                act(&mut g, a);
                let both = offered(&g, at(&g, two, q));
                assert_eq!(
                    both, lost,
                    "{n} seats, Master first: {master_first}, abilities lost: {lost}"
                );
            }
        }
    }
}

#[test]
fn printed_limits_on_attacking_go_with_the_abilities() {
    for n in [2, 4] {
        for name in [
            "Gadrak, the Crown-Scourge",
            "Mouser Mark III",
            "Medomai the Ageless",
            "Woolly Razorback",
        ] {
            for lost in [false, true] {
                let mut g = empty(n);
                let q = attacked(n);
                let c = put(&mut g, 0, name);
                put(&mut g, 0, "Savannah Lions"); // something can always attack
                if lost {
                    put(&mut g, q, "Dress Down");
                }
                to_attacks(&mut g);
                match name {
                    "Medomai the Ageless" => g.in_extra_turn = true,
                    "Woolly Razorback" => g.objects[c.0 as usize].kind_counters = 3, // ice
                    _ => {}
                }
                let may = offered(&g, at(&g, c, q));
                assert_eq!(may, lost, "{name}, {n} seats, abilities lost: {lost}");
            }
        }
    }
}

#[test]
fn port_razer_without_abilities_attacks_the_same_player_again() {
    for n in [2, 4] {
        for name in ["Port Razer", "Bloodthirster"] {
            let mut g = empty(n);
            let q = attacked(n);
            let c = put(&mut g, 0, name);
            to_attacks(&mut g);
            let a = at(&g, c, q);
            act(&mut g, a);
            act(&mut g, Action::FinishAttacks);
            put(&mut g, 0, "Savannah Lions"); // may attack in the additional combat
            advance(&mut g, |g| g.step == Step::CombatDamage);
            to_attacks(&mut g);
            assert!(!offered(&g, at(&g, c, q)), "{name} attacked them, {n} seats");
            if n > 2 {
                assert!(offered(&g, at(&g, c, 1)), "{name}, another player");
            }
            put(&mut g, q, "Dress Down");
            assert!(offered(&g, at(&g, c, q)), "{name} without abilities, {n} seats");
        }
    }
}

/// Seat 0 attacks `q` with `attacker`, up to `q`'s blocks.
fn to_blocks(g: &mut Game, attacker: ObjId, q: usize) {
    to_attacks(g);
    let a = at(g, attacker, q);
    act(g, a);
    advance(g, |g| g.pending == Pending::DeclareBlockers(q));
}

#[test]
fn vinebred_brawler_without_abilities_need_not_be_blocked() {
    for n in [2, 4] {
        let mut g = empty(n);
        let q = attacked(n);
        let brawler = put(&mut g, 0, "Vinebred Brawler");
        put(&mut g, q, "Serra Angel");
        to_blocks(&mut g, brawler, q);
        assert!(!offered(&g, Action::FinishBlocks), "must be blocked, {n} seats");
        put(&mut g, q, "Dress Down");
        assert!(offered(&g, Action::FinishBlocks), "{n} seats");
    }
}

#[test]
fn anzrags_resolved_ability_outlasts_its_abilities() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = attacked(n);
        let anzrag = put(&mut g, 0, "Anzrag, the Quake-Mole");
        put(&mut g, q, "Serra Angel");
        act(&mut g, Action::Activate(anzrag, 0));
        settle(&mut g);
        to_blocks(&mut g, anzrag, q);
        put(&mut g, q, "Dress Down");
        assert!(
            !offered(&g, Action::FinishBlocks),
            "still must be blocked, {n} seats"
        );
    }
}
