//! Push 4 core, lane bugs20: melee (CR 702.121a) counts the opponents attacked as attackers were declared.
//! Code in bolt-core game/w4c_bugs20.rs. Helpers copied from tests/w4_c_delay.rs.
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

/// Seat 0's next attack: `attackers` at seat `q`, each blocked as in `blocks` (blocker, attacker), then
/// on to the second main phase. Triggers and decisions are answered with `f`.
fn fight(
    g: &mut Game,
    q: usize,
    attackers: &[ObjId],
    blocks: &[(ObjId, ObjId)],
    mut f: impl FnMut(&Game) -> Action,
) {
    declare(g, q, attackers);
    let mut left = blocks.to_vec();
    let mut guard = 0;
    while g.step != Step::Main2 || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => match left.pop() {
                Some((blocker, attacker)) => Action::Block { blocker, attacker },
                None => Action::FinishBlocks,
            },
            _ => f(g),
        };
        act(g, a);
    }
    assert!(left.is_empty(), "every block was made");
}

fn declare(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `p` casts Lightning Bolt at `t`: the active player, with an empty stack.
fn bolt(g: &mut Game, p: usize, t: Target) {
    let card = hand(g, p, "Lightning Bolt");
    cast_with(g, card, pick(vec![t]));
}

/// The life seat `p` loses to `f`.
fn lost(g: &mut Game, p: usize, f: impl FnOnce(&mut Game)) -> i32 {
    let before = g.players[p].life;
    f(g);
    before - g.players[p].life
}

fn equip_to(g: &mut Game, gear: ObjId, on: ObjId) {
    act(g, Action::Activate(gear, 0));
    run(g, pick(vec![obj(on)]));
    let zcc = g.obj(on).zcc;
    assert_eq!(g.obj(gear).attached_to, Some((on, zcc)));
}

fn alive(g: &Game, id: ObjId) -> bool {
    g.obj(id).zone == Zone::Battlefield
}

/// The change of each player's life by `f`.
fn change(g: &mut Game, f: impl FnOnce(&mut Game)) -> Vec<i32> {
    let before = life(g);
    f(g);
    life(g).iter().zip(before).map(|(a, b)| a - b).collect()
}

/// Puts the Aura or Equipment `name` of player `p` on `host`.
fn put_on(g: &mut Game, p: usize, name: &str, host: ObjId) -> ObjId {
    let x = put(g, p, name);
    let zcc = g.obj(host).zcc;
    g.objects[x.0 as usize].attached_to = Some((host, zcc));
    x
}

/// Passes until the stack's top entry has resolved, with triggers waiting for a target answered by `f`.
fn resolve_one(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let top = g.items.last().expect("something to resolve").clone();
    while g.items.contains(&top) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
    while !matches!(g.pending, Pending::Priority(_)) {
        let a = f(g);
        act(g, a);
    }
}

/// Gives player `q` priority now, in the active player's turn.
fn pass_to(g: &mut Game, q: usize) {
    advance(g, |g| g.pending == Pending::Priority(q));
}

/// A creature `owner` owns and `controller` controls.
fn stolen(g: &mut Game, owner: usize, controller: usize, name: &str) -> ObjId {
    let id = put(g, owner, name);
    g.objects[id.0 as usize].controller = controller;
    id
}

fn activate(g: &mut Game, x: ObjId, at: ObjId) {
    act(g, Action::Activate(x, 0));
    run(g, pick(vec![obj(at)]));
}

/// Attacks each of these players with these creatures; the triggers are left on the stack.
fn attack_each(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &(a, q) in attacks {
        let at = if g.multi_combat {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, at);
    }
    act(g, Action::FinishAttacks);
}

/// `card`, an instant of seat 0, resolves above the attack triggers; everything does then.
fn respond(g: &mut Game, name: &str, at: ObjId) {
    let card = hand(g, 0, name);
    act(g, Action::Cast(card));
    run(g, pick(vec![obj(at)]));
}

/// Every live card with melee, and its power.
const MELEE: [(&str, i32); 2] = [("Tifa, Martial Artist", 4), ("Ferocious Colonist", 0)];

#[test]
fn melee_counts_each_opponent_attacked_once() {
    for (name, power) in MELEE {
        for n in [2, 4] {
            let mut g = multi(n);
            let it = put(&mut g, 0, name);
            let others = [0; 2].map(|_| put(&mut g, 0, "Memnite"));
            let foes = if n == 2 { [1, 1] } else { [2, 3] };
            let attacks = [(it, foes[0]), (others[0], foes[0]), (others[1], foes[1])];
            attack_each(&mut g, &attacks);
            run(&mut g, first);
            let up = if n == 2 { 1 } else { 2 };
            assert_eq!(g.power(it), power + up, "{name}, {n} seats");
            assert_eq!(g.power(others[0]), 1);
        }
    }
}

#[test]
fn melee_counts_an_opponent_whose_attacker_is_gone() {
    for (name, power) in MELEE {
        // Seat 0 attacks seats 2 and 3; the one attacking seat 3 dies first.
        let mut g = multi(4);
        let it = put(&mut g, 0, name);
        let other = put(&mut g, 0, "Memnite");
        attack_each(&mut g, &[(it, 2), (other, 3)]);
        respond(&mut g, "Lightning Bolt", other);
        assert!(!alive(&g, other));
        assert_eq!(g.power(it), power + 2, "{name}");
        // With two players: it attacks a planeswalker, the other one the player.
        let mut g = game2();
        let it = put(&mut g, 0, name);
        let other = put(&mut g, 0, "Memnite");
        let jace = put(&mut g, 1, "Jace Beleren");
        g.objects[jace.0 as usize].loyalty = 3;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlaneswalker(it, jace));
        act(&mut g, Action::Attack(other));
        act(&mut g, Action::FinishAttacks);
        respond(&mut g, "Lightning Bolt", other);
        assert_eq!(g.power(it), power + 1, "{name}");
    }
}

#[test]
fn melee_counts_an_opponent_who_left_the_game() {
    for (name, power) in MELEE {
        let mut g = multi(4);
        let it = put(&mut g, 0, name);
        let other = put(&mut g, 0, "Memnite");
        attack_each(&mut g, &[(it, 3), (other, 2)]);
        g.concede(2);
        run(&mut g, first);
        assert_eq!(g.power(it), power + 2, "{name}");
    }
}

#[test]
fn melee_ignores_creatures_that_entered_attacking() {
    for (name, power) in MELEE {
        // Myriad's copies attack seats 1 and 3, whichever trigger resolves first.
        for melee_first in [false, true] {
            let mut g = multi(4);
            let (it, scurry);
            if melee_first {
                it = put(&mut g, 0, name);
                scurry = put(&mut g, 0, "Scurry of Squirrels");
            } else {
                scurry = put(&mut g, 0, "Scurry of Squirrels");
                it = put(&mut g, 0, name);
            }
            let attacks = [(it, 2), (scurry, 2)];
            if melee_first {
                attack_each(&mut g, &attacks);
            } else {
                attack_each(&mut g, &[attacks[1], attacks[0]]);
            }
            run(&mut g, yes_or_first);
            let copies = tokens(&g, 0, "Scurry of Squirrels");
            assert_eq!(copies.len(), 4, "myriad twice, for two other opponents");
            assert_eq!(g.power(it), power + 1, "{name}: only seat 2 was attacked");
        }
    }
}

#[test]
fn melee_ignores_attacked_planeswalkers() {
    for (name, power) in MELEE {
        for n in [2, 4] {
            let mut g = multi(n);
            let it = put(&mut g, 0, name);
            let jace = put(&mut g, n / 2, "Jace Beleren");
            g.objects[jace.0 as usize].loyalty = 3;
            advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
            act(&mut g, Action::AttackPlaneswalker(it, jace));
            act(&mut g, Action::FinishAttacks);
            run(&mut g, first);
            assert_eq!(g.power(it), power, "{name}, {n} seats");
        }
    }
}

#[test]
fn melee_doesnt_follow_a_blinked_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let it = put(&mut g, 0, "Tifa, Martial Artist");
        attack_each(&mut g, &[(it, n / 2)]);
        respond(&mut g, "Cloudshift", it);
        assert!(alive(&g, it));
        assert_eq!(g.power(it), 4, "it's a new object (CR 400.7)");
    }
}

// ---- 2: Fast Forward counts opponents who left ----

/// The lands seat 0 has tapped.
fn tapped_lands(g: &Game) -> usize {
    g.permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

#[test]
fn fast_forward_counts_an_attacked_opponent_who_left() {
    // {4}{R}, {1} less for each opponent attacked this turn.
    let mut g = game2();
    let one = put(&mut g, 0, "Memnite");
    fight(&mut g, 1, &[one], &[], first);
    let c = hand(&mut g, 0, "Fast Forward");
    cast_with(&mut g, c, first);
    assert_eq!(tapped_lands(&g), 4);
    for leaves in [false, true] {
        let mut g = multi(4);
        let [one, two] = [0; 2].map(|_| put(&mut g, 0, "Memnite"));
        attack_each(&mut g, &[(one, 2), (two, 3)]);
        advance(&mut g, |g| {
            g.step == Step::Main2 && matches!(g.pending, Pending::Priority(0))
        });
        if leaves {
            g.concede(2);
        }
        let c = hand(&mut g, 0, "Fast Forward");
        cast_with(&mut g, c, first);
        assert_eq!(tapped_lands(&g), 3, "seat 2 left: {leaves}");
    }
}

// ---- 3: an Equipment that's a creature isn't attached (CR 301.5c, 701.3b, 704.5p) ----

/// Seat 0 casts Rise and Shine on its artifact `x`.
fn rise(g: &mut Game, x: ObjId) {
    let c = hand(g, 0, "Rise and Shine");
    cast_with(g, c, pick(vec![obj(x)]));
    assert!(g.types_of(x).creature);
}

#[test]
fn an_equipment_that_becomes_a_creature_unattaches() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let q = n / 2;
        let bears = put(&mut g, 0, "Grizzly Bears");
        let theirs = put(&mut g, q, "Grizzly Bears");
        let mine = put_on(&mut g, 0, "Bonesplitter", bears);
        let other = put_on(&mut g, q, "Bonesplitter", theirs);
        let awakener = hand(&mut g, 0, "Cyberdrive Awakener");
        cast_with(&mut g, awakener, first);
        assert!(alive(&g, mine) && g.types_of(mine).creature);
        assert_eq!(g.obj(mine).attached_to, None);
        assert_eq!((g.power(bears), g.power(mine)), (2, 4));
        // Another player's stays as it was.
        assert!(g.obj(other).attached_to.is_some() && g.power(theirs) == 4);
        // Equipping with it does nothing while it's a creature.
        act(&mut g, Action::Activate(mine, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!((g.obj(mine).attached_to, g.power(bears)), (None, 2));
        // The next turn it's only an Equipment again.
        turn_of(&mut g, 3 + n as u32, 0);
        assert!(!g.types_of(mine).creature);
        equip_to(&mut g, mine, bears);
        assert_eq!(g.power(bears), 4);
    }
}

#[test]
fn an_equipment_thats_a_creature_for_good_never_equips() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let gear = put_on(&mut g, 0, "Bonesplitter", bears);
        rise(&mut g, gear);
        assert_eq!((g.obj(gear).attached_to, g.power(gear)), (None, 4));
        turn_of(&mut g, 3 + n as u32, 0);
        act(&mut g, Action::Activate(gear, 0));
        run(&mut g, pick(vec![obj(bears)]));
        assert_eq!((g.obj(gear).attached_to, g.power(bears)), (None, 2));
    }
}

#[test]
fn a_living_weapon_that_enters_as_a_creature_isnt_attached_to_its_germ() {
    // Displaced Dinosaurs makes Bonehoard a 7/7 as it enters.
    for dinosaurs in [false, true] {
        let mut g = game_with(2, 9);
        if dinosaurs {
            put(&mut g, 0, "Displaced Dinosaurs");
        }
        // The 0/0 Germ would die without a creature card to count.
        graveyard(&mut g, 0, "Grizzly Bears");
        let gear = hand(&mut g, 0, "Bonehoard");
        cast_with(&mut g, gear, first);
        assert!(alive(&g, gear));
        assert_eq!(g.types_of(gear).creature, dinosaurs);
        assert_eq!(g.obj(gear).attached_to.is_none(), dinosaurs);
        let germs = tokens(&g, 0, "Phyrexian Germ").len();
        assert_eq!(germs, usize::from(!dinosaurs), "a 0/0 without it");
    }
}

#[test]
fn an_equipment_with_reconfigure_still_attaches() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let armor = put(&mut g, 0, "Komainu Battle Armor");
        assert!(g.types_of(armor).creature);
        equip_to(&mut g, armor, bears);
        assert!(!g.types_of(armor).creature);
        // Animated while attached, it still isn't one (CR 702.151b).
        let awakener = hand(&mut g, 0, "Cyberdrive Awakener");
        cast_with(&mut g, awakener, first);
        assert!(!g.types_of(armor).creature && g.obj(armor).attached_to.is_some());
    }
}

#[test]
fn an_attached_equipment_that_becomes_a_copy_of_a_creature_unattaches() {
    for n in [2, 4] {
        let mut g = game_with(n, 9);
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = put(&mut g, 0, "Serra Angel");
        let gear = put_on(&mut g, 0, "Bonesplitter", bears);
        let saheeli = put(&mut g, 0, "Saheeli, Sublime Artificer");
        g.objects[saheeli.0 as usize].loyalty = 5;
        act(&mut g, Action::Loyalty(saheeli, 0));
        run(&mut g, pick(vec![obj(gear), obj(angel)]));
        assert!(g.types_of(gear).creature && !g.has_subtype(gear, "Equipment"));
        assert_eq!(
            (g.obj(gear).attached_to, g.power(gear), g.power(bears)),
            (None, 4, 2)
        );
    }
}
