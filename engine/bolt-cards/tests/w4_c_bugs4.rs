//! Push 4 core, lane bugs4: faults in live cards (bolt-core game/w4c_bugs4.rs), at two and four seats.
//! Helpers copied from tests/w4_c_delay.rs.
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

/// The Auras and Equipment that give the creature an attack trigger.
const ATTACK: [&str; 7] = [
    "Bear Umbra",
    "Octopus Umbra",
    "White Mage's Staff",
    "Sage's Nouliths",
    "Medic's Kitesail",
    "Web-Shooters",
    "Eldrazi Conscription",
];

/// Who controls the triggers of `gear` on the stack.
fn controllers(g: &Game, gear: ObjId) -> Vec<usize> {
    g.items
        .iter()
        .filter(|i| i.source == gear)
        .map(|i| i.controller)
        .collect()
}

/// Passes (no attacks or blocks) until something of `gear` is on the stack.
fn until_triggered(g: &mut Game, gear: ObjId) {
    advance(g, |g| g.items.iter().any(|i| i.source == gear));
}

/// Seat 0's Grizzly Bears with seat `q`'s Aura or Equipment `name` on them.
fn bears_with(g: &mut Game, q: usize, name: &str) -> (ObjId, ObjId) {
    let bears = put(g, 0, "Grizzly Bears");
    let gear = put_on(g, q, name, bears);
    (bears, gear)
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

// ---- 1: a triggered ability the creature has is its controller's (CR 603.3a) ----

#[test]
fn a_granted_attack_trigger_is_the_creatures_controllers() {
    for n in [2, 4] {
        for name in ATTACK {
            let mut g = multi(n);
            let q = n / 2;
            put(&mut g, q, "Grizzly Bears");
            let (bears, gear) = bears_with(&mut g, q, name);
            declare(&mut g, q, &[bears]);
            until_triggered(&mut g, gear);
            assert_eq!(controllers(&g, gear), [0], "{name} at {n} seats");
        }
    }
}

#[test]
fn white_mages_staff_and_medics_kitesail_give_the_attacker_life() {
    for n in [2, 4] {
        for name in ["White Mage's Staff", "Medic's Kitesail"] {
            let mut g = multi(n);
            let q = n / 2;
            let (bears, _) = bears_with(&mut g, q, name);
            let c = change(&mut g, |g| {
                declare(g, q, &[bears]);
                settle(g);
            });
            let mut want = vec![0; n];
            want[0] = 1;
            assert_eq!(c, want, "{name}");
        }
    }
}

#[test]
fn bear_umbra_untaps_the_attackers_lands() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let (bears, _) = bears_with(&mut g, q, "Bear Umbra");
        let (mine, theirs) = (named(&g, 0, "Forest")[0], named(&g, q, "Forest")[0]);
        for land in [mine, theirs] {
            g.objects[land.0 as usize].tapped = true;
        }
        declare(&mut g, q, &[bears]);
        settle(&mut g);
        assert!(!g.obj(mine).tapped && g.obj(theirs).tapped);
    }
}

#[test]
fn web_shooters_tap_a_creature_the_attackers_opponent_controls() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let theirs = put(&mut g, q, "Grizzly Bears");
        let (bears, _) = bears_with(&mut g, q, "Web-Shooters");
        declare(&mut g, q, &[bears]);
        assert_eq!(g.pending, Pending::ChooseTarget(0));
        assert_eq!(object_targets(&g), [theirs]);
    }
}

#[test]
fn eldrazi_conscriptions_annihilator_hits_the_defending_player() {
    // Attacking the Aura's own controller.
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let (bears, _) = bears_with(&mut g, q, "Eldrazi Conscription");
        let count = |g: &Game| -> Vec<usize> { (0..n).map(|p| g.permanents(p).count()).collect() };
        let before = count(&g);
        declare(&mut g, q, &[bears]);
        settle(&mut g);
        let lost: Vec<usize> = before.iter().zip(count(&g)).map(|(a, b)| a - b).collect();
        let mut want = vec![0; n];
        want[q] = 2;
        assert_eq!(lost, want);
    }
}

#[test]
fn a_granted_combat_damage_trigger_is_the_creatures_controllers() {
    for n in [2, 4] {
        for name in [
            "The Reaver Cleaver",
            "Thief's Knife",
            "Vibranium Strike Gauntlets",
        ] {
            let mut g = multi(n);
            let q = n / 2;
            let (bears, gear) = bears_with(&mut g, q, name);
            let (mine, theirs) = (hand_size(&g, 0), hand_size(&g, q));
            declare(&mut g, q, &[bears]);
            until_triggered(&mut g, gear);
            assert_eq!(controllers(&g, gear), [0], "{name} at {n} seats");
            settle(&mut g);
            if name == "The Reaver Cleaver" {
                assert_eq!(tokens(&g, 0, "Treasure").len(), 3);
                assert!(tokens(&g, q, "Treasure").is_empty());
            } else {
                assert_eq!((hand_size(&g, 0), hand_size(&g, q)), (mine + 1, theirs), "{name}");
            }
        }
    }
}

#[test]
fn kaldra_compleats_trigger_is_the_creatures_controllers() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let blocker = put(&mut g, q, "Grizzly Bears");
        let (bears, gear) = bears_with(&mut g, q, "Kaldra Compleat");
        declare(&mut g, q, &[bears]);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        act(
            &mut g,
            Action::Block {
                blocker,
                attacker: bears,
            },
        );
        until_triggered(&mut g, gear);
        assert_eq!(controllers(&g, gear), [0]);
    }
}

#[test]
fn well_resteds_trigger_is_the_creatures_controllers() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let (bears, gear) = bears_with(&mut g, q, "Well Rested");
        g.objects[bears.0 as usize].tapped = true;
        until_triggered(&mut g, gear);
        assert_eq!((g.turn, g.active), (3 + n as u32, 0));
        assert_eq!(controllers(&g, gear), [0]);
    }
}

#[test]
fn a_granted_cast_trigger_is_for_the_creatures_controllers_spells() {
    for n in [2, 4] {
        for name in ["Black Mage's Rod", "Red Mage's Rapier", "Wizard's Staff"] {
            let mut g = multi(n);
            let q = n / 2;
            let (_, gear) = bears_with(&mut g, q, name);
            // The creature's controller casts one.
            let opt = hand(&mut g, 0, "Opt");
            act(&mut g, Action::Cast(opt));
            // The Staff doubles the prowess it gives: "If a triggered ability of equipped creature
            // triggers, that ability triggers an additional time." CR 702.108a: "Prowess is a triggered
            // ability." CR 603.2d: "determine how many times it should trigger, then that ability
            // triggers that many times."
            let times = if name == "Wizard's Staff" { 2 } else { 1 };
            assert_eq!(controllers(&g, gear), vec![0; times], "{name} at {n} seats");
            let c = change(&mut g, settle);
            let mut want = vec![0; n];
            if name == "Black Mage's Rod" {
                want[1..].fill(-1);
            }
            assert_eq!(c, want, "{name}");
            // The Equipment's controller does: nothing.
            advance(&mut g, |g| g.pending == Pending::Priority(q));
            let opt = hand(&mut g, q, "Opt");
            act(&mut g, Action::Cast(opt));
            assert!(controllers(&g, gear).is_empty(), "{name}: seat {q} cast it");
        }
    }
}

#[test]
fn a_granted_trigger_with_one_controller_for_both_is_as_before() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let (bears, kite) = bears_with(&mut g, 0, "Medic's Kitesail");
        let rod = put_on(&mut g, 0, "Black Mage's Rod", bears);
        let opt = hand(&mut g, 0, "Opt");
        act(&mut g, Action::Cast(opt));
        assert_eq!(controllers(&g, rod), [0]);
        settle(&mut g);
        declare(&mut g, q, &[bears]);
        assert_eq!(controllers(&g, kite), [0]);
    }
}

#[test]
fn whenever_equipped_creature_attacks_stays_the_equipments() {
    // Moonsilver Spear's own ability, not the creature's.
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let (bears, _) = bears_with(&mut g, q, "Moonsilver Spear");
        declare(&mut g, q, &[bears]);
        settle(&mut g);
        assert_eq!(
            (tokens(&g, 0, "Angel").len(), tokens(&g, q, "Angel").len()),
            (0, 1)
        );
    }
}

// ---- 2: Captain America's Shield, "target creature defending player controls" ----

#[test]
fn captain_americas_shield_taps_what_the_defending_player_controls() {
    // Someone else's creature carries it, and attacks the Shield's controller.
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let theirs = put(&mut g, q, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        let (bears, _) = bears_with(&mut g, q, "Captain America's Shield");
        declare(&mut g, q, &[bears]);
        assert_eq!(object_targets(&g), [theirs], "{n} seats");
        run(&mut g, pick(vec![obj(theirs)]));
        assert!(g.obj(theirs).tapped);
    }
}

#[test]
fn captain_americas_shield_on_your_own_attacker() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let theirs = put(&mut g, q, "Grizzly Bears");
        if n > 2 {
            put(&mut g, 1, "Grizzly Bears");
        }
        put(&mut g, 0, "Grizzly Bears");
        let (bears, _) = bears_with(&mut g, 0, "Captain America's Shield");
        declare(&mut g, q, &[bears]);
        assert_eq!(object_targets(&g), [theirs], "{n} seats");
    }
}

// ---- 3: no fault: Master of Cruelties says "attacks a player and isn't blocked" ----

#[test]
fn master_of_cruelties_attacking_a_planeswalker_does_nothing_to_the_player() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let master = put(&mut g, 0, "Master of Cruelties");
        let oko = put(&mut g, q, "Oko, Thief of Crowns");
        g.objects[oko.0 as usize].loyalty = 4;
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
        act(&mut g, Action::AttackPlaneswalker(master, oko));
        act(&mut g, Action::FinishAttacks);
        advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
        assert_eq!(life(&g), vec![40; n]);
    }
}

/// Kaalia attacks seat `q` and puts Master of Cruelties onto the battlefield attacking.
fn kaalia_brings_master(g: &mut Game, q: usize) -> ObjId {
    let kaalia = put(g, 0, "Kaalia of the Vast");
    let master = hand(g, 0, "Master of Cruelties");
    declare(g, q, &[kaalia]);
    run(g, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(master)) {
            Action::Pick(master)
        } else {
            yes_or_first(g)
        }
    });
    let combat = g.combat.as_ref().expect("in combat");
    assert!(combat.attackers.contains(&master), "it entered attacking");
    master
}

#[test]
fn a_creature_that_entered_attacking_attacks_and_isnt_blocked() {
    // 3b: it was never declared as an attacker, and still triggers (CR 509.3g).
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let master = kaalia_brings_master(&mut g, q);
        until_triggered(&mut g, master);
        assert_eq!(controllers(&g, master), [0]);
        resolve_one(&mut g, first);
        let mut want = vec![40; n];
        want[q] = 1;
        assert_eq!(life(&g), want, "before combat damage");
    }
}

#[test]
fn a_creature_that_entered_attacking_and_is_blocked_doesnt() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let blocker = put(&mut g, q, "Grizzly Bears");
        let master = kaalia_brings_master(&mut g, q);
        advance(&mut g, |g| g.pending == Pending::DeclareBlockers(q));
        act(
            &mut g,
            Action::Block {
                blocker,
                attacker: master,
            },
        );
        advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
        let mut want = vec![40; n];
        want[q] = 38; // Kaalia's
        assert_eq!(life(&g), want);
    }
}

// ---- 4: a player's hexproof and protection as it resolves (CR 608.2b) ----

/// Seat 0 casts `spell` at `target`; seat `q` has priority with it on the stack.
fn cast_at(g: &mut Game, spell: &str, target: Target, q: usize) {
    let card = hand(g, 0, spell);
    act(g, Action::Cast(card));
    act(g, Action::Target(target));
    advance(g, |g| g.pending == Pending::Priority(q));
    assert!(g.items.iter().any(|i| i.source == card));
}

#[test]
fn veil_of_summer_in_response_makes_the_player_illegal() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        cast_at(&mut g, "Sign in Blood", Target::Player(q), q);
        let veil = hand(&mut g, q, "Veil of Summer");
        act(&mut g, Action::Cast(veil));
        resolve_one(&mut g, first);
        let before = hand_size(&g, q);
        let c = change(&mut g, settle);
        assert_eq!(c, vec![0; n], "Sign in Blood doesn't resolve");
        assert_eq!(hand_size(&g, q), before);
    }
}

#[test]
fn veil_of_summer_leaves_red_spells_and_other_players_alone() {
    let mut g = multi(4);
    cast_at(&mut g, "Lightning Bolt", Target::Player(2), 2);
    let veil = hand(&mut g, 2, "Veil of Summer");
    act(&mut g, Action::Cast(veil));
    assert_eq!(change(&mut g, settle), [0, 0, -3, 0]);
    let mut g = multi(4);
    cast_at(&mut g, "Sign in Blood", Target::Player(1), 2);
    let veil = hand(&mut g, 2, "Veil of Summer");
    act(&mut g, Action::Cast(veil));
    assert_eq!(change(&mut g, settle), [0, -2, 0, 0]);
}

#[test]
fn your_own_veil_of_summer_doesnt_stop_your_spell() {
    let mut g = game2();
    cast_at(&mut g, "Sign in Blood", Target::Player(0), 0);
    let veil = hand(&mut g, 0, "Veil of Summer");
    act(&mut g, Action::Cast(veil));
    assert_eq!(change(&mut g, settle), [-2, 0]);
}

#[test]
fn serras_emissary_arriving_in_response_makes_the_player_illegal() {
    for n in [2, 4] {
        // Card type 3 is instant: Thought Scour ("Target player mills two cards. Draw a card.") is one;
        // Sign in Blood, a sorcery, isn't.
        for (spell, milled, life_lost) in [("Thought Scour", 0, 0), ("Sign in Blood", 0, 2)] {
            let mut g = multi(n);
            let q = n / 2;
            cast_at(&mut g, spell, Target::Player(q), q);
            let emissary = put(&mut g, q, "Serra's Emissary");
            g.objects[emissary.0 as usize].chosen_card_type = Some(3);
            let (yard, mine) = (g.players[q].graveyard.len(), hand_size(&g, 0));
            let mut want = vec![0; n];
            want[q] = -life_lost;
            assert_eq!(change(&mut g, settle), want, "{spell} at {n} seats");
            assert_eq!(g.players[q].graveyard.len() - yard, milled, "{spell}");
            assert_eq!(
                hand_size(&g, 0),
                mine,
                "{spell} at {n} seats: nothing of it happens"
            );
        }
    }
}

// ---- 6: Twinflame Tyrant without its abilities ----

#[test]
fn twinflame_tyrant_that_lost_its_abilities_doubles_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let tyrant = put(&mut g, 0, "Twinflame Tyrant");
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 6);
        put_on(&mut g, q, "Frozen in Ice", tyrant);
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 3);
        // Another one still has it.
        put(&mut g, 0, "Twinflame Tyrant");
        assert_eq!(lost(&mut g, q, |g| bolt(g, 0, Target::Player(q))), 6);
    }
}

// ---- 5: shield counters (CR 122.1c, 615.12) ----

/// Seat `p`'s `name` with `n` shield counters.
fn shielded(g: &mut Game, p: usize, name: &str, n: u8) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].shield_counters = n;
    g.w4c_bugs4.shields = true; // as the engine does wherever it puts one
    id
}

/// The damage on `id` and its shield counters.
fn marks(g: &Game, id: ObjId) -> (i32, u8) {
    assert!(alive(g, id));
    (g.obj(id).damage, g.obj(id).shield_counters)
}

#[test]
fn a_shield_counter_prevents_damage_and_stops_destruction() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let angel = shielded(&mut g, q, "Serra Angel", 2);
        bolt(&mut g, 0, obj(angel));
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
        let blade = hand(&mut g, 0, "Doom Blade");
        cast_with(&mut g, blade, pick(vec![obj(angel)]));
        assert_eq!(marks(&g, angel), (0, 0));
        bolt(&mut g, 0, obj(angel));
        assert_eq!(marks(&g, angel), (3, 0), "nothing left to prevent it");
    }
}

/// Shield counters put by cards, not by the test: damage events are kept track of from then on.
#[test]
fn a_shield_counter_from_a_card_turns_the_damage_events_on() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let angel = put(&mut g, q, "Serra Angel");
        bolt(&mut g, 0, Target::Player(q));
        assert!(!g.w4c_bugs4.shields, "none so far");
        // Shield Broker: a shield counter on the Angel, and seat 0 controls it while it has one.
        cast_new(&mut g, "Shield Broker", pick(vec![obj(angel)]));
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
        assert!(g.w4c_bugs4.shields);
        bolt(&mut g, 0, obj(angel));
        assert_eq!(marks(&g, angel), (0, 0));
    }
}

#[test]
fn unpreventable_damage_is_dealt_and_a_shield_counter_goes() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        put(&mut g, 0, "Leyline of Punishment");
        let angel = shielded(&mut g, q, "Serra Angel", 3);
        bolt(&mut g, 0, obj(angel));
        assert_eq!(marks(&g, angel), (3, 2), "{n} seats");
        // Lethal damage destroys it as a state-based action, not an effect: a shield counter is no help.
        bolt(&mut g, 0, obj(angel));
        assert!(!alive(&g, angel));
    }
}

/// Seat 0's Bears, 5/5 with `shields` shield counters, attack seat `q` and are blocked by `blockers`.
fn shielded_attack(g: &mut Game, q: usize, shields: u8, blockers: &[ObjId]) -> (i32, u8) {
    let bears = shielded(g, 0, "Grizzly Bears", shields);
    g.objects[bears.0 as usize].counters = 3;
    let blocks: Vec<_> = blockers.iter().map(|&b| (b, bears)).collect();
    fight(g, q, &[bears], &blocks, first);
    marks(g, bears)
}

#[test]
fn damage_dealt_at_the_same_time_takes_one_shield_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let blockers = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears")];
        assert_eq!(shielded_attack(&mut g, q, 2, &blockers), (0, 1), "{n} seats");
        // The last one prevents all of it too.
        let mut g = multi(n);
        let blockers = [put(&mut g, q, "Grizzly Bears"), put(&mut g, q, "Grizzly Bears")];
        assert_eq!(shielded_attack(&mut g, q, 1, &blockers), (0, 0), "{n} seats");
    }
}

#[test]
fn first_strike_damage_and_regular_damage_take_a_shield_counter_each() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let quick = put(&mut g, q, "Grizzly Bears");
        g.objects[quick.0 as usize].keyword_counters = Keywords::FIRST_STRIKE;
        let blockers = [quick, put(&mut g, q, "Grizzly Bears")];
        assert_eq!(shielded_attack(&mut g, q, 3, &blockers), (0, 1), "{n} seats");
    }
}

#[test]
fn only_the_unpreventable_part_of_combat_damage_is_dealt_to_a_shielded_creature() {
    for n in [2, 4] {
        for malignus_first in [true, false] {
            let mut g = multi(n);
            let q = n / 2;
            for p in 0..n {
                g.players[p].life = 4; // Malignus is 2/2
            }
            let mut blockers = vec![put(&mut g, q, "Malignus"), put(&mut g, q, "Grizzly Bears")];
            if !malignus_first {
                blockers.reverse();
            }
            assert_eq!(shielded_attack(&mut g, q, 3, &blockers), (2, 2), "{n} seats");
        }
    }
}

#[test]
fn a_planeswalkers_shield_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let ajani = shielded(&mut g, q, "Ajani Goldmane", 2);
        g.objects[ajani.0 as usize].loyalty = 4;
        bolt(&mut g, 0, obj(ajani));
        assert_eq!((g.obj(ajani).loyalty, g.obj(ajani).shield_counters), (4, 1));
        put(&mut g, 0, "Leyline of Punishment");
        bolt(&mut g, 0, obj(ajani));
        assert_eq!(
            (g.obj(ajani).loyalty, g.obj(ajani).shield_counters),
            (1, 0),
            "{n} seats"
        );
    }
}

/// Casts `name` from seat 0's hand, answering with `f`.
fn cast_new(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) {
    let card = hand(g, 0, name);
    cast_with(g, card, f);
}

/// Seat `q` casts the instant `name` in seat 0's main phase, with an empty stack.
fn cast_by(g: &mut Game, q: usize, name: &str, f: impl FnMut(&Game) -> Action) {
    let card = hand(g, q, name);
    pass_to(g, q);
    cast_with(g, card, f);
    assert_eq!((g.active, g.step), (0, Step::Main1));
}

#[test]
fn two_creatures_that_each_deal_damage_take_one_shield_counter() {
    for name in ["Common Goal", "Allies at Last"] {
        for n in [2, 4] {
            let mut g = multi(n);
            let q = n / 2;
            let mine = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Savannah Lions")];
            let angel = shielded(&mut g, q, "Serra Angel", 2);
            cast_new(&mut g, name, pick(vec![obj(angel), obj(mine[0]), obj(mine[1])]));
            assert_eq!(marks(&g, angel), (0, 1), "{name}, {n} seats");
            // The last one stops both; then nothing is left.
            cast_new(&mut g, name, pick(vec![obj(angel), obj(mine[0]), obj(mine[1])]));
            assert_eq!(marks(&g, angel), (0, 0), "{name}, {n} seats");
            cast_new(&mut g, name, pick(vec![obj(angel), obj(mine[0]), obj(mine[1])]));
            assert!(!alive(&g, angel), "2 + 2 damage");
        }
    }
}

#[test]
fn each_creature_in_a_fight_loses_its_own_shield_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let bears = shielded(&mut g, 0, "Grizzly Bears", 2);
        let angel = shielded(&mut g, q, "Serra Angel", 2);
        cast_new(&mut g, "Clash of Titans", pick(vec![obj(bears), obj(angel)]));
        assert_eq!(
            (marks(&g, bears), marks(&g, angel)),
            ((0, 1), (0, 1)),
            "{n} seats"
        );
    }
}

#[test]
fn damage_from_several_creatures_redirected_to_one_takes_one_shield_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let angel = shielded(&mut g, q, "Serra Angel", 2);
        put_on(&mut g, q, "Pariah", angel);
        put(&mut g, q, "Grizzly Bears");
        put(&mut g, q, "Grizzly Bears");
        let charm = hand(&mut g, 0, "Rakdos Charm");
        let c = change(&mut g, |g| {
            act(g, Action::CastModal(charm, 2)); // each creature deals 1 damage to its controller
            settle(g);
        });
        assert_eq!(c, vec![0; n]);
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
    }
}

#[test]
fn damage_to_each_creature_and_each_player_is_dealt_at_the_same_time() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let angel = shielded(&mut g, q, "Serra Angel", 2);
        put_on(&mut g, q, "Pariah", angel);
        let c = change(&mut g, |g| cast_new(g, "Volcanic Fallout", first));
        let want: Vec<i32> = (0..n).map(|p| if p == q { 0 } else { -2 }).collect();
        assert_eq!(c, want);
        assert_eq!(
            marks(&g, angel),
            (0, 1),
            "its own 2 and its player's 2, {n} seats"
        );
    }
}

#[test]
fn damage_effects_one_after_the_other_take_a_shield_counter_each() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let angel = shielded(&mut g, q, "Serra Angel", 4);
        let c = hand(&mut g, 0, "Fiery Confluence");
        act(&mut g, Action::CastModal(c, 0)); // "deals 1 damage to each creature" three times
        settle(&mut g);
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
        // Two spells.
        let bolted = shielded(&mut g, q, "Serra Angel", 3);
        bolt(&mut g, 0, obj(bolted));
        bolt(&mut g, 0, obj(bolted));
        assert_eq!(marks(&g, bolted), (0, 1));
    }
}

#[test]
fn unpreventable_damage_from_several_creatures_is_all_dealt_for_one_shield_counter() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        put(&mut g, 0, "Leyline of Punishment");
        let elves = put(&mut g, 0, "Llanowar Elves");
        let bears = put(&mut g, 0, "Grizzly Bears");
        let angel = shielded(&mut g, q, "Serra Angel", 2);
        cast_new(
            &mut g,
            "Common Goal",
            pick(vec![obj(angel), obj(bears), obj(elves)]),
        );
        assert_eq!(marks(&g, angel), (3, 1), "{n} seats");
    }
}

#[test]
fn a_planeswalkers_damage_to_a_creature_and_a_player_is_dealt_at_the_same_time() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        cast_new(&mut g, "Way of the Warlord", first);
        let jace = tokens(&g, 0, "Jace")[0];
        let angel = shielded(&mut g, q, "Serra Angel", 2);
        cast_by(&mut g, q, "Gideon's Sacrifice", |g| {
            let l = g.legal_actions();
            let angel = Action::Pick(angel);
            if l.contains(&angel) {
                angel
            } else {
                l[0]
            }
        });
        act(&mut g, Action::Loyalty(jace, 2));
        let c = change(&mut g, |g| run(g, pick(vec![Target::Player(q), obj(angel)])));
        assert_eq!(c, vec![0; n]);
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
    }
}

#[test]
fn damage_dealt_after_a_choice_is_one_event_too() {
    for n in [2, 4] {
        // Reckless Endeavor asks which die is the damage; Gideon's Sacrifice gathers it on the Angel.
        let mut g = multi(n);
        let angel = shielded(&mut g, 0, "Serra Angel", 2);
        put(&mut g, 0, "Grizzly Bears");
        put(&mut g, 0, "Grizzly Bears");
        cast_new(&mut g, "Gideon's Sacrifice", |_| Action::Pick(angel));
        cast_new(&mut g, "Reckless Endeavor", first);
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
        assert_eq!(named(&g, 0, "Grizzly Bears").len(), 2);
    }
}

#[test]
fn damage_to_several_players_at_once_redirected_to_one_creature() {
    for name in ["Prisoner's Dilemma", "Wheel of Misfortune"] {
        let mut g = multi(4);
        let angel = shielded(&mut g, 2, "Serra Angel", 2);
        put_on(&mut g, 1, "Pariah", angel);
        put_on(&mut g, 2, "Pariah", angel);
        let c = change(&mut g, |g| {
            cast_new(g, name, |g| {
                let l = g.legal_actions();
                // Everyone chooses 1 (the Wheel) or silence.
                if l.contains(&Action::Amount(1)) {
                    Action::Amount(1)
                } else {
                    Action::Yes
                }
            });
        });
        assert_eq!((c[1], c[2]), (0, 0), "{name}");
        assert!(c[3] < 0, "{name}");
        assert_eq!(marks(&g, angel), (0, 1), "{name}");
    }
}

#[test]
fn damage_dealt_for_prevented_damage_is_a_later_event() {
    for n in [2, 4] {
        let mut g = multi(n);
        let q = n / 2;
        let angel = shielded(&mut g, 0, "Serra Angel", 3);
        put_on(&mut g, 0, "Pariah", angel);
        cast_by(&mut g, q, "Comeuppance", first);
        let c = change(&mut g, |g| cast_new(g, "Volcanic Fallout", first));
        // The Angel's 2 and seat 0's 2 at once; then Comeuppance's 2 to seat 0 for what it prevented.
        assert_eq!((c[0], c[q]), (0, 0), "{n} seats");
        assert_eq!(marks(&g, angel), (0, 1), "{n} seats");
    }
}

// ---- 7: "whenever you cast" on a creature without its abilities (CR 613.1f) ----

#[test]
fn a_creature_that_lost_its_abilities_has_no_prowess_or_cast_trigger() {
    for n in [2, 4] {
        // Prowess and "whenever you cast a noncreature spell"; "whenever you cast an Aura, Equipment,
        // or Vehicle spell".
        for (name, spell, count) in [
            ("Monastery Mentor", "Opt", 2),
            ("Sram, Senior Edificer", "Medic's Kitesail", 1),
        ] {
            let mut g = multi(n);
            let x = put(&mut g, 0, name);
            let card = hand(&mut g, 0, spell);
            act(&mut g, Action::Cast(card));
            assert_eq!(controllers(&g, x).len(), count, "{name}");
            settle(&mut g);
            put_on(&mut g, n / 2, "Frozen in Ice", x);
            let card = hand(&mut g, 0, spell);
            act(&mut g, Action::Cast(card));
            assert!(controllers(&g, x).is_empty(), "{name} at {n} seats");
        }
    }
}

// ---- 8: player hexproof, Doubling Season and Windcrag Siege without their abilities ----

#[test]
fn a_permanent_that_lost_its_abilities_gives_its_player_no_hexproof() {
    for n in [2, 4] {
        for name in [
            "Crystal Barricade",
            "Sigarda, Heron's Grace",
            "Spirit of the Hearth",
            "Metropolis Reformer",
            "Shalai, Voice of Plenty",
        ] {
            let mut g = multi(n);
            let q = n / 2;
            let x = put(&mut g, q, name);
            let card = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(card));
            assert!(
                !g.legal_actions().contains(&Action::Target(Target::Player(q))),
                "{name}"
            );
            run(&mut g, pick(vec![Target::Player(0)]));
            put_on(&mut g, 0, "Frozen in Ice", x);
            let card = hand(&mut g, 0, "Lightning Bolt");
            act(&mut g, Action::Cast(card));
            assert!(
                g.legal_actions().contains(&Action::Target(Target::Player(q))),
                "{name} at {n} seats"
            );
            assert_eq!(
                lost(&mut g, q, |g| run(g, pick(vec![Target::Player(q)]))),
                3,
                "{name}"
            );
        }
    }
}

#[test]
fn doubling_season_that_is_a_forest_doubles_nothing() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Monastery Mentor");
        let season = put(&mut g, 0, "Doubling Season");
        let opt = hand(&mut g, 0, "Opt");
        cast_with(&mut g, opt, first);
        assert_eq!(tokens(&g, 0, "Monk").len(), 2);
        put_on(&mut g, n / 2, "Song of the Dryads", season);
        let opt = hand(&mut g, 0, "Opt");
        cast_with(&mut g, opt, first);
        assert_eq!(tokens(&g, 0, "Monk").len(), 3, "{n} seats");
    }
}

/// The life seat 0 gains as `attacker` attacks seat `q` (Medic's Kitesail: 1 each time it triggers).
fn attack_gain(g: &mut Game, q: usize, attacker: ObjId) -> i32 {
    -lost(g, 0, |g| {
        declare(g, q, &[attacker]);
        settle(g);
    })
}

/// Seat `p`'s Windcrag Siege, Mardu.
fn mardu(g: &mut Game, p: usize) -> ObjId {
    let siege = put(g, p, "Windcrag Siege");
    g.objects[siege.0 as usize].chosen_mode = Some(0);
    siege
}

#[test]
fn windcrag_siege_that_is_a_forest_repeats_nothing() {
    for n in [2, 4] {
        for forest in [false, true] {
            let mut g = multi(n);
            let siege = mardu(&mut g, 0);
            if forest {
                put_on(&mut g, n / 2, "Song of the Dryads", siege);
            }
            let (bears, _) = bears_with(&mut g, 0, "Medic's Kitesail");
            let want = if forest { 1 } else { 2 };
            assert_eq!(attack_gain(&mut g, n / 2, bears), want, "{n} seats");
        }
    }
}

// ---- 9: "triggers an additional time" and a trigger the creature was given ----

/// Seat 0's `creature` with seat `q`'s or its own Medic's Kitesail, and the doubler `other` makes:
/// the life one attack gains seat 0.
fn doubled_gain(n: usize, creature: &str, own: bool, other: impl Fn(&mut Game)) -> i32 {
    let mut g = multi(n);
    let q = n / 2;
    let c = put(&mut g, 0, creature);
    put_on(&mut g, if own { 0 } else { q }, "Medic's Kitesail", c);
    other(&mut g);
    attack_gain(&mut g, q, c)
}

#[test]
fn windcrag_siege_repeats_a_trigger_your_creature_was_given() {
    for n in [2, 4] {
        for own in [true, false] {
            let gain = doubled_gain(n, "Grizzly Bears", own, |g| {
                mardu(g, 0);
            });
            assert_eq!(gain, 2, "{n} seats, own Kitesail: {own}");
            // Another player's Siege doesn't.
            let gain = doubled_gain(n, "Grizzly Bears", own, |g| {
                mardu(g, n / 2);
            });
            assert_eq!(gain, 1, "{n} seats, own Kitesail: {own}");
        }
    }
}

#[test]
fn windcrag_siege_repeats_the_trigger_another_players_grothama_gives() {
    for n in [2, 4] {
        for q in [0, n / 2] {
            let mut g = multi(n);
            let wurm = put(&mut g, q, "Grothama, All-Devouring");
            mardu(&mut g, 0);
            let bears = put(&mut g, 0, "Grizzly Bears");
            declare(&mut g, n / 2, &[bears]);
            assert_eq!(controllers(&g, wurm), [0, 0], "{n} seats, Grothama is seat {q}'s");
        }
    }
}

#[test]
fn windcrag_siege_repeats_your_auras_whenever_enchanted_creature_attacks() {
    // Martial Impetus's own ability: its controller's, and only their Siege repeats it.
    for n in [2, 4] {
        for (q, want) in [(0, vec![0, 0]), (n / 2, vec![n / 2])] {
            let mut g = multi(n);
            mardu(&mut g, 0);
            let (bears, impetus) = bears_with(&mut g, q, "Martial Impetus");
            declare(&mut g, 1, &[bears]); // not seat 2, which goads it
            assert_eq!(controllers(&g, impetus), want, "{n} seats, seat {q}'s Aura");
        }
    }
}

#[test]
fn trigger_doublers_look_at_the_creature_that_has_the_trigger() {
    let throne = |g: &mut Game| {
        let t = put(g, 0, "Roaming Throne");
        g.objects[t.0 as usize].chosen_type = Some("Bear".into());
    };
    let delney = |g: &mut Game| {
        put(g, 0, "Delney, Streetwise Lookout");
    };
    let prodigy = |g: &mut Game| {
        put(g, 0, "Harmonic Prodigy");
    };
    let echoes = |g: &mut Game| {
        put(g, 0, "Echoes of Eternity");
    };
    for n in [2, 4] {
        for own in [true, false] {
            let gain = |creature: &str, other: &dyn Fn(&mut Game)| doubled_gain(n, creature, own, other);
            // Roaming Throne: of the chosen type, or not.
            assert_eq!(gain("Grizzly Bears", &throne), 2, "{n} seats, own {own}");
            assert_eq!(gain("Llanowar Elves", &throne), 1, "{n} seats, own {own}");
            // Delney: power 2 (with the Kitesail), or 3.
            assert_eq!(gain("Llanowar Elves", &delney), 2, "{n} seats, own {own}");
            assert_eq!(gain("Grizzly Bears", &delney), 1, "{n} seats, own {own}");
            // Harmonic Prodigy: another Wizard, or no Wizard.
            assert_eq!(gain("Undead Augur", &prodigy), 2, "{n} seats, own {own}");
            assert_eq!(gain("Grizzly Bears", &prodigy), 1, "{n} seats, own {own}");
            // Echoes of Eternity: a colorless creature; not a green one with a colorless Equipment.
            assert_eq!(gain("Ornithopter", &echoes), 2, "{n} seats, own {own}");
            assert_eq!(gain("Llanowar Elves", &echoes), 1, "{n} seats, own {own}");
        }
    }
}

#[test]
fn another_players_delney_doesnt_double_your_creatures_trigger() {
    for n in [2, 4] {
        for own in [true, false] {
            let gain = doubled_gain(n, "Llanowar Elves", own, |g| {
                put(g, n / 2, "Delney, Streetwise Lookout");
            });
            assert_eq!(gain, 1, "{n} seats, own Kitesail: {own}");
        }
    }
}

#[test]
fn wizards_staff_doubles_the_equipped_creatures_triggers_whoever_controls_it() {
    for n in [2, 4] {
        for q in [0, n / 2] {
            let mut g = multi(n);
            let (bears, staff) = bears_with(&mut g, q, "Wizard's Staff");
            put_on(&mut g, n / 2, "Medic's Kitesail", bears);
            let opt = hand(&mut g, 0, "Opt");
            act(&mut g, Action::Cast(opt));
            assert_eq!(controllers(&g, staff), [0, 0], "{n} seats, seat {q}'s Staff");
            settle(&mut g);
            assert_eq!(g.toughness(bears), 4, "prowess twice");
            assert_eq!(
                attack_gain(&mut g, n / 2, bears),
                2,
                "{n} seats, seat {q}'s Staff"
            );
        }
    }
}

#[test]
fn delney_doubles_the_life_gain_trigger_light_of_promise_gives() {
    for n in [2, 4] {
        for q in [0, n / 2] {
            let mut g = multi(n);
            put(&mut g, 0, "Delney, Streetwise Lookout");
            let elves = put(&mut g, 0, "Llanowar Elves");
            put_on(&mut g, q, "Light of Promise", elves);
            let bears = put(&mut g, 0, "Grizzly Bears"); // power 3 with the Kitesail: one life
            put_on(&mut g, 0, "Medic's Kitesail", bears);
            assert_eq!(attack_gain(&mut g, n / 2, bears), 1);
            assert_eq!(g.obj(elves).counters, 2, "{n} seats, seat {q}'s Aura");
        }
    }
}

#[test]
fn delney_doubles_a_trigger_gained_until_end_of_turn() {
    // Subterfuge: "target creature gains flying and 'Whenever this creature deals combat damage to a
    // player, draw that many cards' until end of turn."
    for n in [2, 4] {
        for delney in [false, true] {
            let mut g = multi(n);
            let elves = put(&mut g, 0, "Llanowar Elves");
            let source = hand(&mut g, 0, "Subterfuge");
            cast_with(&mut g, source, pick(vec![obj(elves)]));
            if delney {
                put(&mut g, 0, "Delney, Streetwise Lookout");
            }
            let before = hand_size(&g, 0);
            fight(&mut g, n / 2, &[elves], &[], first);
            assert_eq!(hand_size(&g, 0) - before, if delney { 2 } else { 1 }, "{n} seats");
        }
    }
}

#[test]
fn cloud_doubles_the_triggers_of_equipment_attached_to_it_whoever_controls_it() {
    // "a triggered ability of Cloud or an Equipment attached to it": not only yours.
    for n in [2, 4] {
        for q in [0, n / 2] {
            let mut g = multi(n);
            let cloud = put(&mut g, 0, "Cloud, Midgar Mercenary");
            put_on(&mut g, q, "Moonsilver Spear", cloud);
            declare(&mut g, n / 2, &[cloud]);
            settle(&mut g);
            assert_eq!(tokens(&g, q, "Angel").len(), 2, "{n} seats, seat {q}'s Spear");
        }
    }
}
