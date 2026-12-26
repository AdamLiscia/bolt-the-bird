//! Cards push 5, lane attack: the cards core lane attack's pieces unlock (src/scripts/w5_attack.rs).
//! Helpers copied from handoff/push4/test_helpers.rs.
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
/// turn 3, every player with `k` of each basic land. Every priority stop is visible.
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
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn game_n(n: usize) -> Game {
    game_with(n, 5)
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

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn obj(x: ObjId) -> Target {
    Target::Object(x)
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

fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(p)) => Some(p),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 3000, "stuck at {:?}", g.pending);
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

/// Answers the first of `want` that's legal (targets, picks, modes, yes/no), else the first action.
fn pick(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter().copied().find(|a| l.contains(a)).unwrap_or(l[0])
    }
}

fn target(x: ObjId) -> Action {
    Action::Target(obj(x))
}

/// Declares `attackers` at player `q` (or at the only defender), then resolves the triggers.
fn attack_with(g: &mut Game, attackers: &[ObjId], q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    for &a in attackers {
        let l = g.legal_actions();
        let at = Action::AttackPlayer(a, q);
        act(g, if l.contains(&at) { at } else { Action::Attack(a) });
    }
    act(g, Action::FinishAttacks);
    run(g, &mut f);
}

/// Through combat (no blocks) to the second main phase, answering with `f`.
fn finish_combat(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !(g.step == Step::Main2
        && g.items.is_empty()
        && g.triggered.is_empty()
        && matches!(g.pending, Pending::Priority(_)))
    {
        guard += 1;
        assert!(guard < 400, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn activate(g: &mut Game, x: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(x, n));
    run(g, f);
}

fn surveil_cards(g: &Game) -> usize {
    match &g.decision {
        Some(Decision::Surveil { cards }) => cards.len(),
        _ => 0,
    }
}

/// Answers a sacrifice with `victim`, "may" with yes, a surveil with "keep", the rest with `first`.
fn sacrifice(victim: ObjId) -> impl FnMut(&Game) -> Action {
    move |g: &Game| match &g.decision {
        Some(Decision::May) | Some(Decision::MayPay { .. }) => Action::Yes,
        Some(Decision::SacrificeOneOf { .. }) => Action::Pick(victim),
        Some(Decision::Surveil { .. }) => Action::No,
        _ => first(g),
    }
}

// ---- graveyard card kinds ----

#[test]
fn hanna_returns_an_artifact_or_enchantment_card() {
    let mut g = game_n(2);
    let hanna = put(&mut g, 0, "Hanna, Ship's Navigator");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(hanna, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ring) && offered.contains(&anthem) && !offered.contains(&bear));
    run(&mut g, pick(vec![target(anthem)]));
    assert_eq!(zone(&g, anthem), Zone::Hand);
    assert!(g.obj(hanna).tapped);
}

#[test]
fn argivian_find_returns_an_artifact_or_enchantment_card() {
    let mut g = game_n(2);
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Argivian Find");
    act(&mut g, Action::Cast(c));
    assert_eq!(object_targets(&g), vec![ring]);
    assert!(!object_targets(&g).contains(&bear));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Hand);
}

#[test]
fn white_widow_counters_two_creatures_or_returns_a_card() {
    let mut g = game_n(2);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "White Widow, Free Agent");
    cast_with(&mut g, w, pick(vec![Action::Mode(0), target(a), target(b)]));
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (1, 1));
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let w2 = hand(&mut g, 0, "White Widow, Free Agent");
    cast_with(&mut g, w2, pick(vec![Action::Mode(1), target(ring)]));
    assert_eq!(zone(&g, ring), Zone::Hand);
}

/// Aimed at seat 2 of four: seat 2's permanent is destroyed and seat 2 gets the Golem.
#[test]
fn cavalier_of_dawn_destroys_and_gives_its_controller_a_golem_then_returns_a_card() {
    let mut g = game_n(4);
    let ring = put(&mut g, 2, "Sol Ring");
    let cav = hand(&mut g, 0, "Cavalier of Dawn");
    cast_with(&mut g, cav, pick(vec![target(ring)]));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(tokens(&g, 2, "Golem").len(), 1);
    assert!(tokens(&g, 0, "Golem").is_empty() && tokens(&g, 1, "Golem").is_empty());
    let golem = tokens(&g, 2, "Golem")[0];
    assert_eq!((g.power(golem), g.toughness(golem)), (3, 3));
    assert!(g.types_of(golem).artifact);
    let anthem = graveyard(&mut g, 0, "Glorious Anthem");
    let m = hand(&mut g, 0, "Murder");
    cast_with(&mut g, m, pick(vec![target(cav), target(anthem)]));
    assert_eq!(zone(&g, cav), Zone::Graveyard);
    assert_eq!(zone(&g, anthem), Zone::Hand);
}

/// Aimed at seat 2 of four; extort drains every opponent.
#[test]
fn treasury_thrull_may_return_a_card_as_it_attacks_and_extorts() {
    let mut g = game_n(4);
    let thrull = put(&mut g, 0, "Treasury Thrull");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let land = graveyard(&mut g, 0, "Forest");
    attack_with(&mut g, &[thrull], 2, |g| {
        let o = object_targets(g);
        if !o.is_empty() {
            assert!(!o.contains(&land));
            return target(bear);
        }
        yes_or_first(g)
    });
    assert_eq!(zone(&g, bear), Zone::Hand);
    finish_combat(&mut g, first);
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, yes_or_first);
    assert_eq!(life(&g), vec![43, 39, 35, 39]);
}

#[test]
fn emergency_weld_returns_an_artifact_or_creature_card_and_makes_a_soldier() {
    let mut g = game_n(2);
    let mem = graveyard(&mut g, 0, "Memnite");
    let land = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Emergency Weld");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&land));
    run(&mut g, pick(vec![target(mem)]));
    assert_eq!(zone(&g, mem), Zone::Hand);
    let soldier = tokens(&g, 0, "Soldier");
    assert_eq!(soldier.len(), 1);
    assert!(g.types_of(soldier[0]).artifact && g.power(soldier[0]) == 1);
}

#[test]
fn ragamuffin_raptor_returns_up_to_one_creature_or_food_card() {
    let mut g = game_n(2);
    let food = graveyard(&mut g, 0, "Lembas");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let r = hand(&mut g, 0, "Ragamuffin Raptor");
    let mut offered = Vec::new();
    cast_with(&mut g, r, |g| {
        let o = object_targets(g);
        if !o.is_empty() {
            offered = o;
            return target(food);
        }
        first(g)
    });
    assert!(offered.contains(&food) && !offered.contains(&ring));
    assert_eq!(zone(&g, food), Zone::Hand);
}

/// The Aura enters attached to the creature its owner picks; the Powerstone is tapped.
#[test]
fn repair_and_recharge_returns_an_aura_attached_and_makes_a_tapped_powerstone() {
    let mut g = game_n(2);
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let aura = graveyard(&mut g, 0, "Pacifism");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Repair and Recharge");
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&bear));
    run(&mut g, pick(vec![target(aura), Action::Pick(theirs)]));
    assert_eq!(zone(&g, aura), Zone::Battlefield);
    assert_eq!(g.obj(aura).attached_to.map(|a| a.0), Some(theirs));
    let stone = tokens(&g, 0, "Powerstone");
    assert_eq!(stone.len(), 1);
    assert!(g.obj(stone[0]).tapped);
}

/// Combat damage to seat 2 of four.
#[test]
fn harnessed_snubhorn_returns_a_card_to_the_battlefield_on_combat_damage() {
    let mut g = game_n(4);
    let s = put(&mut g, 0, "Harnessed Snubhorn");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    attack_with(&mut g, &[s], 2, first);
    finish_combat(&mut g, pick(vec![target(ring)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(zone(&g, ring), Zone::Battlefield);
    assert!(!g.obj(s).tapped, "vigilance");
}

#[test]
fn seedship_broodtender_mills_three_and_returns_a_creature_or_spacecraft() {
    let mut g = game_n(2);
    let lib = g.players[0].library.len();
    let b = hand(&mut g, 0, "Seedship Broodtender");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].library.len(), lib - 3);
    g.objects[b.0 as usize].since_turn = 0;
    let ship = graveyard(&mut g, 0, "Hearthhull, the Worldseed");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    act(&mut g, Action::Activate(b, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&ship) && !offered.contains(&ring));
    run(&mut g, pick(vec![target(ship)]));
    assert_eq!(zone(&g, ship), Zone::Battlefield);
    assert_eq!(zone(&g, b), Zone::Graveyard);
}

/// Each opponent of four sacrifices and discards; chapter III takes seat 2's creature card.
#[test]
fn the_eldest_reborn_takes_from_each_opponent_then_reanimates_from_any_graveyard() {
    let mut g = game_n(4);
    let bears: Vec<ObjId> = (1..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "The Eldest Reborn");
    cast_with(&mut g, s, first);
    for &b in &bears {
        assert_eq!(zone(&g, b), Zone::Graveyard);
    }
    assert_eq!(zone(&g, mine), Zone::Battlefield);
    // Chapter II on seat 0's next turn: each opponent discards one; you don't.
    advance(&mut g, |g| {
        g.turn == 7 && g.step == Step::Main1 && !g.items.is_empty()
    });
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    run(&mut g, first);
    let now: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    assert_eq!(now, vec![hands[0], hands[1] - 1, hands[2] - 1, hands[3] - 1]);
    // Chapter III: seat 2's creature card, under your control.
    let fire = graveyard(&mut g, 2, "Fire Elemental");
    advance(&mut g, |g| {
        g.turn == 11 && matches!(g.pending, Pending::ChooseTarget(_))
    });
    assert!(object_targets(&g).contains(&fire) && object_targets(&g).contains(&bears[0]));
    act(&mut g, target(fire));
    run(&mut g, first);
    assert_eq!(zone(&g, fire), Zone::Battlefield);
    assert_eq!(g.obj(fire).controller, 0);
}

#[test]
fn archenemys_charm_returns_one_or_two_cards_or_exiles_a_creature() {
    // Three casts of {B}{B}{B}: nine Swamps.
    let mut g = game_with(2, 9);
    let a = graveyard(&mut g, 0, "Grizzly Bears");
    let b = graveyard(&mut g, 0, "Liliana of the Veil");
    let land = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Archenemy's Charm");
    act(&mut g, Action::CastModal(c, 1));
    assert!(!object_targets(&g).contains(&land));
    run(&mut g, pick(vec![target(a), target(b)]));
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Hand, Zone::Hand));
    // One card is enough.
    let x = graveyard(&mut g, 0, "Fire Elemental");
    let c = hand(&mut g, 0, "Archenemy's Charm");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![target(x), Action::No]));
    assert_eq!(zone(&g, x), Zone::Hand);
    let walker = put(&mut g, 1, "Fire Elemental");
    let c = hand(&mut g, 0, "Archenemy's Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, pick(vec![target(walker)]));
    assert_eq!(zone(&g, walker), Zone::Exile);
}

#[test]
fn groundskeeper_returns_a_basic_land_card_only() {
    let mut g = game_n(2);
    let k = put(&mut g, 0, "Groundskeeper");
    let forest = graveyard(&mut g, 0, "Forest");
    let orchard = graveyard(&mut g, 0, "Exotic Orchard");
    act(&mut g, Action::Activate(k, 0));
    assert_eq!(object_targets(&g), vec![forest]);
    assert!(!object_targets(&g).contains(&orchard));
    run(&mut g, first);
    assert_eq!(zone(&g, forest), Zone::Hand);
}

#[test]
fn brotherhood_outcast_returns_an_equipment_or_shields_a_creature() {
    let mut g = game_n(2);
    let gear = graveyard(&mut g, 0, "Bonesplitter");
    let big = graveyard(&mut g, 0, "Sol Ring");
    let o = hand(&mut g, 0, "Brotherhood Outcast");
    let mut offered = Vec::new();
    cast_with(&mut g, o, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Mode(0)) {
            return Action::Mode(0);
        }
        let t = object_targets(g);
        if !t.is_empty() {
            offered = t;
            return target(gear);
        }
        first(g)
    });
    assert!(offered.contains(&gear) && !offered.contains(&big));
    assert_eq!(zone(&g, gear), Zone::Battlefield);
    let bear = put(&mut g, 1, "Grizzly Bears");
    let o2 = hand(&mut g, 0, "Brotherhood Outcast");
    cast_with(&mut g, o2, pick(vec![Action::Mode(1), target(bear)]));
    assert_eq!(g.obj(bear).shield_counters, 1);
}

#[test]
fn kirri_pumps_other_plants_and_treefolk_and_returns_a_card_after_combat() {
    let mut g = game_n(2);
    let kirri = put(&mut g, 0, "Kirri, Talented Sprout");
    let plant = put(&mut g, 0, "Sylvan Caryatid");
    let tree = put(&mut g, 0, "Scurry Oak");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Sylvan Caryatid");
    assert_eq!(g.power(kirri), 0);
    assert_eq!(g.power(plant), 2);
    assert_eq!(g.power(tree), 2 + cid_power(&g, tree));
    assert_eq!(g.power(bear), 2);
    assert_eq!(g.power(theirs), 0);
    let forest = graveyard(&mut g, 0, "Forest");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let mut offered = Vec::new();
    finish_combat(&mut g, |g| {
        let t = object_targets(g);
        if !t.is_empty() {
            offered = t;
            return target(forest);
        }
        first(g)
    });
    assert!(offered.contains(&forest) && !offered.contains(&ring));
    assert_eq!(zone(&g, forest), Zone::Hand);
}

/// The printed power of a permanent's card.
fn cid_power(g: &Game, x: ObjId) -> i32 {
    g.def_of(x).power
}

// ---- a must pick ----

#[test]
fn tomb_fortress_mills_four_and_must_return_a_creature_card() {
    let mut g = game_n(2);
    let t = put(&mut g, 0, "Tomb Fortress");
    let bear = graveyard(&mut g, 0, "Grizzly Bears");
    let lib = g.players[0].library.len();
    act(&mut g, Action::Activate(t, 0));
    let mut asked = false;
    run(&mut g, |g| {
        if let Some(Decision::LookPick { .. }) = g.decision {
            asked = true;
            assert_eq!(g.legal_actions(), vec![Action::Pick(bear)]);
        }
        first(g)
    });
    assert!(asked);
    assert_eq!(g.players[0].library.len(), lib - 4);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(zone(&g, t), Zone::Exile);
}

// ---- dealt damage this turn ----

/// At four seats: only seat 2, dealt damage this turn, is a player target.
#[test]
fn needle_drop_hits_only_what_was_dealt_damage_this_turn() {
    let mut g = game_n(4);
    let n = hand(&mut g, 0, "Needle Drop");
    let s = hand(&mut g, 0, "Shock");
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Action::Target(Target::Player(2))]));
    let hand_before = hand_len(&g, 0) - 1;
    act(&mut g, Action::Cast(n));
    assert_eq!(player_targets(&g), vec![2]);
    run(&mut g, pick(vec![Action::Target(Target::Player(2))]));
    assert_eq!(life(&g), vec![40, 40, 37, 40]);
    assert_eq!(hand_len(&g, 0), hand_before + 1);
}

/// A creature dealt damage this turn is a target; an undamaged one isn't.
#[test]
fn needle_drop_hits_a_damaged_creature() {
    let mut g = game_n(2);
    let n = hand(&mut g, 0, "Needle Drop");
    let hurt = put(&mut g, 1, "Fire Elemental");
    let fine = put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Shock");
    cast_with(&mut g, s, pick(vec![target(hurt)]));
    assert_eq!(g.obj(hurt).damage, 2);
    act(&mut g, Action::Cast(n));
    assert_eq!(object_targets(&g), vec![hurt]);
    assert!(!object_targets(&g).contains(&fine) && player_targets(&g).is_empty());
    run(&mut g, pick(vec![target(hurt)]));
    assert_eq!(g.obj(hurt).damage, 3);
}

/// At four seats: the opponents' creatures dealt damage this turn die; yours doesn't.
#[test]
fn swift_demise_destroys_each_opponents_creature_dealt_damage_this_turn() {
    let mut g = game_n(4);
    let d = hand(&mut g, 0, "Swift Demise");
    let hurt = put(&mut g, 2, "Fire Elemental");
    let fine = put(&mut g, 1, "Fire Elemental");
    let other = put(&mut g, 3, "Fire Elemental");
    let mine = put(&mut g, 0, "Fire Elemental");
    for t in [hurt, mine] {
        let s = hand(&mut g, 0, "Shock");
        cast_with(&mut g, s, pick(vec![target(t)]));
    }
    cast_with(&mut g, d, pick(vec![target(other)]));
    assert_eq!(zone(&g, hurt), Zone::Graveyard);
    assert_eq!(zone(&g, other), Zone::Graveyard);
    assert_eq!(zone(&g, fine), Zone::Battlefield);
    assert_eq!(zone(&g, mine), Zone::Battlefield);
}

// ---- you may sacrifice another creature or artifact ----

#[test]
fn namazu_trader_makes_a_treasure_then_trades_it_for_surveil_two() {
    let mut g = game_n(2);
    let n = hand(&mut g, 0, "Namazu Trader");
    cast_with(&mut g, n, first);
    assert_eq!(life(&g), vec![39, 40]);
    let t = tokens(&g, 0, "Treasure");
    assert_eq!(t.len(), 1);
    g.objects[n.0 as usize].since_turn = 0;
    let mut offered = Vec::new();
    let mut looked = 0;
    attack_with(&mut g, &[n], 1, |g| {
        looked = looked.max(surveil_cards(g));
        match &g.decision {
            Some(Decision::SacrificeOneOf { cards }) => {
                offered = cards.clone();
                Action::Pick(t[0])
            }
            _ => sacrifice(t[0])(g),
        }
    });
    assert!(!offered.contains(&n));
    assert!(tokens(&g, 0, "Treasure").is_empty());
    assert_eq!(looked, 2);
}

#[test]
fn beetle_headed_merchants_sacrifices_for_a_card_and_a_counter() {
    let mut g = game_n(2);
    let m = put(&mut g, 0, "Beetle-Headed Merchants");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[m], 1, sacrifice(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(g.obj(m).counters, 1);
}

#[test]
fn swarm_culler_sacrifices_as_it_becomes_tapped() {
    let mut g = game_n(2);
    let c = put(&mut g, 0, "Swarm Culler");
    let ring = put(&mut g, 0, "Sol Ring");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[c], 1, sacrifice(ring));
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
}

#[test]
fn comet_crawler_sacrifices_for_two_power() {
    let mut g = game_n(2);
    let c = put(&mut g, 0, "Comet Crawler");
    let bear = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[c], 1, sacrifice(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(g.power(c), 4);
    // Declining keeps it at 2 next time.
    let c2 = put(&mut g, 0, "Comet Crawler");
    assert_eq!(g.power(c2), 2);
}

#[test]
fn automated_warfare_system_sacrifices_for_a_card_or_not() {
    let mut g = game_n(2);
    let a = put(&mut g, 0, "Automated Warfare System");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[a], 1, no_or_first);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(hand_len(&g, 0), h);
    finish_combat(&mut g, first);
    let mut g = game_n(2);
    let a = put(&mut g, 0, "Automated Warfare System");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[a], 1, sacrifice(bear));
    assert_eq!(zone(&g, bear), Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), h + 1);
}

/// Three opponents: three Food. At the end step, {2} and a Food make a Rhino Warrior.
#[test]
fn killer_service_makes_food_per_opponent_and_trades_a_token_for_a_rhino() {
    let mut g = game_n(4);
    let k = hand(&mut g, 0, "Killer Service");
    cast_with(&mut g, k, first);
    let food = tokens(&g, 0, "Food");
    assert_eq!(food.len(), 3);
    let mut paid = false;
    advance(&mut g, |g| {
        g.step == Step::End && !g.triggered.is_empty() || g.step == Step::End && !g.items.is_empty()
    });
    run(&mut g, |g| match &g.decision {
        Some(Decision::MayPay { .. }) => {
            paid = true;
            Action::Yes
        }
        Some(Decision::SacrificeOneOf { cards }) => {
            assert!(cards.iter().all(|&x| g.is_token(x)));
            Action::Pick(food[0])
        }
        _ => first(g),
    });
    assert!(paid);
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
    let rhino = tokens(&g, 0, "Rhino Warrior");
    assert_eq!(rhino.len(), 1);
    assert_eq!((g.power(rhino[0]), g.toughness(rhino[0])), (4, 4));
}

/// Killer Service on the battlefield (no Food), its controller's lands tapped but `keep`, and the
/// end step's trigger resolved answering yes and the first token offered. Whether it was asked,
/// and the tokens offered.
fn killer_end_step(g: &mut Game, keep: usize) -> (bool, Vec<ObjId>) {
    put(g, 0, "Killer Service");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    for &x in lands.iter().skip(keep) {
        g.objects[x.0 as usize].tapped = true;
    }
    advance(g, |g| {
        g.step == Step::End && !(g.triggered.is_empty() && g.items.is_empty())
    });
    let (mut asked, mut offered) = (false, Vec::new());
    run(g, |g| match &g.decision {
        Some(Decision::MayPay { .. }) => {
            asked = true;
            Action::Yes
        }
        Some(Decision::SacrificeOneOf { cards }) => {
            offered = cards.clone();
            Action::Pick(cards[0])
        }
        _ => first(g),
    });
    (asked, offered)
}

fn treasure(g: &mut Game, p: usize) -> ObjId {
    let def = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .expect("Treasure");
    g.add_card(p, def, Zone::Battlefield)
}

/// No untapped land and two Treasures, no other token: the {2} would need both Treasures, so no
/// token is left to sacrifice. Not offered, and no Rhino.
#[test]
fn killer_service_cant_pay_with_the_token_it_sacrifices() {
    let mut g = game_n(2);
    let a = treasure(&mut g, 0);
    let b = treasure(&mut g, 0);
    let (asked, _) = killer_end_step(&mut g, 0);
    assert!(!asked);
    assert!(tokens(&g, 0, "Rhino Warrior").is_empty());
    assert_eq!((zone(&g, a), zone(&g, b)), (Zone::Battlefield, Zone::Battlefield));
}

/// No untapped land and one Food: {2} can't be paid. Not offered, and no Rhino.
#[test]
fn killer_service_isnt_offered_without_the_mana() {
    let mut g = game_n(2);
    let food = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Food")
        .expect("Food");
    let f = g.add_card(0, food, Zone::Battlefield);
    let (asked, _) = killer_end_step(&mut g, 0);
    assert!(!asked);
    assert!(tokens(&g, 0, "Rhino Warrior").is_empty());
    assert_eq!(zone(&g, f), Zone::Battlefield);
}

/// One untapped land and two Treasures: either Treasure can be sacrificed while the land and the
/// other pay {2}. The Rhino is made and both Treasures are gone.
#[test]
fn killer_service_sacrifices_one_treasure_and_pays_with_the_other() {
    let mut g = game_n(2);
    let a = treasure(&mut g, 0);
    let b = treasure(&mut g, 0);
    let (asked, offered) = killer_end_step(&mut g, 1);
    assert!(asked);
    assert_eq!(offered, vec![a, b]);
    assert!(tokens(&g, 0, "Treasure").is_empty());
    assert_eq!(tokens(&g, 0, "Rhino Warrior").len(), 1);
    assert!(g
        .permanents(0)
        .filter(|&x| g.types_of(x).land)
        .all(|x| g.obj(x).tapped));
}

// ---- surveil X ----

#[test]
fn cerebral_download_surveils_by_artifacts_then_draws_three() {
    let mut g = game_n(2);
    put(&mut g, 0, "Sol Ring");
    put(&mut g, 0, "Mind Stone");
    put(&mut g, 0, "Arcane Signet");
    let h = hand_len(&g, 0);
    let c = hand(&mut g, 0, "Cerebral Download");
    let mut looked = 0;
    cast_with(&mut g, c, |g| {
        looked = looked.max(surveil_cards(g));
        if surveil_cards(g) > 0 {
            Action::Yes
        } else {
            first(g)
        }
    });
    assert_eq!(looked, 3);
    assert_eq!(hand_len(&g, 0), h + 3);
}

#[test]
fn spider_man_noir_counters_the_lone_attacker_and_surveils_by_its_counters() {
    let mut g = game_n(2);
    put(&mut g, 0, "Spider-Man Noir");
    let bear = put(&mut g, 0, "Grizzly Bears");
    g.objects[bear.0 as usize].counters = 1;
    let mut looked = 0;
    attack_with(&mut g, &[bear], 1, |g| {
        looked = looked.max(surveil_cards(g));
        if surveil_cards(g) > 0 {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(g.obj(bear).counters, 2);
    assert_eq!(looked, 2);
}

#[test]
fn spider_man_noir_does_nothing_when_two_attack() {
    let mut g = game_n(2);
    put(&mut g, 0, "Spider-Man Noir");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    attack_with(&mut g, &[a, b], 1, first);
    assert_eq!((g.obj(a).counters, g.obj(b).counters), (0, 0));
}

#[test]
fn lydia_frye_surveils_by_tapped_assassins_and_evades_big_blockers() {
    let mut g = game_n(2);
    let lydia = put(&mut g, 0, "Lydia Frye");
    let other = put(&mut g, 0, "Guul Draz Assassin");
    let big = put(&mut g, 1, "Fire Elemental");
    let small = put(&mut g, 1, "Grizzly Bears");
    attack_with(&mut g, &[lydia, other], 1, first);
    assert!(g.obj(other).tapped);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 100);
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Block {
        blocker: big,
        attacker: lydia
    }));
    assert!(l.contains(&Action::Block {
        blocker: small,
        attacker: lydia
    }));
    act(&mut g, Action::FinishBlocks);
    let mut looked = 0;
    advance(&mut g, |g| {
        g.step == Step::End && (!g.triggered.is_empty() || !g.items.is_empty())
    });
    run(&mut g, |g| {
        looked = looked.max(surveil_cards(g));
        if surveil_cards(g) > 0 {
            Action::No
        } else {
            first(g)
        }
    });
    assert_eq!(
        looked, 2,
        "Lydia and the other Assassin, both tapped by attacking"
    );
}

// ---- combat ----

/// Blocked by a 5/4: the blocker survives the damage and is destroyed at end of combat (the Viper
/// dies to it first).
#[test]
fn ohran_viper_destroys_a_creature_it_damaged_at_end_of_combat() {
    let mut g = game_n(2);
    let viper = put(&mut g, 0, "Ohran Viper");
    let big = put(&mut g, 1, "Fire Elemental");
    attack_with(&mut g, &[viper], 1, first);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 100);
        act(&mut g, Action::PassPriority);
    }
    act(
        &mut g,
        Action::Block {
            blocker: big,
            attacker: viper,
        },
    );
    act(&mut g, Action::FinishBlocks);
    while g.step != Step::EndCombat {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        assert_eq!(zone(&g, big), Zone::Battlefield);
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    run(&mut g, first);
    assert_eq!(zone(&g, big), Zone::Graveyard);
}

/// Attacks with `viper`, blocked by `blockers` in order, to the end of combat step, then resolves
/// it. The most "destroy at end of combat" entries waiting at once, and whether every blocker was
/// still on the battlefield as the end of combat step began.
fn viper_combat(g: &mut Game, viper: ObjId, blockers: &[ObjId]) -> (usize, bool) {
    attack_with(g, &[viper], 1, first);
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        guard += 1;
        assert!(guard < 100);
        act(g, Action::PassPriority);
    }
    for &b in blockers {
        act(
            g,
            Action::Block {
                blocker: b,
                attacker: viper,
            },
        );
    }
    act(g, Action::FinishBlocks);
    let mut most = 0;
    while g.step != Step::EndCombat {
        guard += 1;
        assert!(guard < 300, "stuck at {:?}", g.pending);
        most = most.max(g.lppb.destroy_at_end_of_combat.len());
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    let alive = blockers.iter().all(|&b| zone(g, b) == Zone::Battlefield);
    run(g, first);
    (most, alive)
}

/// Blocked by two creatures, it damages both: one trigger for each, and each is destroyed at end
/// of combat (the indestructible one survives it).
#[test]
fn ohran_viper_blocked_by_two_triggers_once_for_each() {
    let mut g = game_n(2);
    let viper = put(&mut g, 0, "Ohran Viper");
    g.objects[viper.0 as usize].counters = 3; // 4/6: 1 to the Myr, 3 to the Elemental
    let myr = put(&mut g, 1, "Darksteel Myr");
    let big = put(&mut g, 1, "Fire Elemental");
    let (most, alive) = viper_combat(&mut g, viper, &[myr, big]);
    assert_eq!(most, 2);
    assert!(alive);
    assert_eq!(zone(&g, big), Zone::Graveyard);
    assert_eq!(zone(&g, myr), Zone::Battlefield);
    assert_eq!(zone(&g, viper), Zone::Battlefield);
}

/// Double strike: combat damage in both steps, one trigger each; destroyed once, at end of combat.
#[test]
fn ohran_viper_with_double_strike_triggers_in_both_damage_steps() {
    let mut g = game_n(2);
    let viper = put(&mut g, 0, "Ohran Viper");
    g.objects[viper.0 as usize].keyword_counters = Keywords::DOUBLE_STRIKE;
    let wall = put(&mut g, 1, "Wall of Omens");
    let (most, alive) = viper_combat(&mut g, viper, &[wall]);
    assert_eq!(most, 2);
    assert!(alive, "0/4, dealt 2");
    assert_eq!(zone(&g, wall), Zone::Graveyard);
}

/// First strike: its damage comes first; the blocker then kills it, and is still destroyed at end
/// of combat.
#[test]
fn ohran_viper_with_first_strike_still_destroys_after_it_dies() {
    let mut g = game_n(2);
    let viper = put(&mut g, 0, "Ohran Viper");
    g.objects[viper.0 as usize].keyword_counters = Keywords::FIRST_STRIKE;
    let big = put(&mut g, 1, "Fire Elemental");
    let (most, alive) = viper_combat(&mut g, viper, &[big]);
    assert_eq!(most, 1);
    assert!(alive);
    assert_eq!(zone(&g, viper), Zone::Graveyard);
    assert_eq!(zone(&g, big), Zone::Graveyard);
}

/// Unblocked at seat 2 of four: seat 2 takes the damage and you may draw.
#[test]
fn ohran_viper_may_draw_on_combat_damage_to_a_player() {
    let mut g = game_n(4);
    let viper = put(&mut g, 0, "Ohran Viper");
    let h = hand_len(&g, 0);
    attack_with(&mut g, &[viper], 2, first);
    finish_combat(&mut g, yes_or_first);
    assert_eq!(life(&g), vec![40, 40, 39, 40]);
    assert_eq!(hand_len(&g, 0), h + 1);
}

/// +X/+X with X the nonland permanents its controller controls, only attacking alone.
#[test]
fn idolized_pumps_a_lone_attacker_by_nonland_permanents() {
    let mut g = game_n(2);
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Sol Ring");
    let i = hand(&mut g, 0, "Idolized");
    cast_with(&mut g, i, pick(vec![target(bear)]));
    assert_eq!(g.obj(i).attached_to.map(|a| a.0), Some(bear));
    attack_with(&mut g, &[bear], 1, first);
    // Bears, Sol Ring, Idolized and the commander... only permanents on the battlefield count.
    let nonland = g.permanents(0).filter(|&x| !g.types_of(x).land).count() as i32;
    assert_eq!(nonland, 3);
    assert_eq!(g.power(bear), 2 + nonland);
}

// ---- the lane ----

#[test]
fn every_lane_w5_attack_card_is_supported() {
    for name in bolt_cards::scripts::W5_ATTACK_SCRIPTED {
        supported(name);
    }
    // Parked (still blocked):
    // Liberated Livestock: [needs:choice] for each created token, an Aura card from hand and/or graveyard attached to it (one pick per token, hand and graveyard together; AttachAura is Bruna's repeat-until-No with battlefield Auras).
    // Rescue Skiff: [needs:other] station's "10+ | Flying" threshold keyword (the station helper is lane E's, local).
    // Gut, True Soul Zealot: [needs:multiplayer] the Skeleton enters tapped and attacking: at 3+ seats its controller chooses whom it attacks (CR 508.4).
    // Crime // Punishment: [needs:other] an Aura card from an opponent's graveyard under your control (the attach choice is its owner's in lane T's piece).
    // General Traag, Heart of Stone: [needs:branch] "may sacrifice another artifact. When you do" is a reflexive trigger with a target.
}

/// Guard: only this lane's cards use the lane's pieces (spells, modes, triggers, activated
/// abilities, statics, either face).
#[test]
fn only_lane_w5_attack_cards_use_the_attack_pieces() {
    let pieces = [
        "LaneW5cAttack",
        "W5cAttackMust",
        "W5cAttack(",
        "w5c_attack: Cards",
        "w5c_attack: BasicLand",
        "w5c_attack: DealtDamageThisTurn",
    ];
    let mut users: Vec<String> = Vec::new();
    for d in set("CMD").unwrap().defs.iter() {
        let faces = std::iter::once(d).chain(d.back.as_deref());
        let text: String = faces
            .map(|f| {
                format!(
                    "{:?}{:?}{:?}{:?}{:?}{:?}",
                    f.spell, f.kicked_spell, f.triggers, f.activated, f.statics, f.modes
                )
            })
            .collect();
        if pieces.iter().any(|p| text.contains(p)) {
            users.push(d.name.clone());
        }
    }
    for name in &users {
        assert!(
            bolt_cards::scripts::W5_ATTACK_SCRIPTED.contains(&name.as_str()),
            "{name} uses lane attack's pieces outside lane attack"
        );
    }
    assert_eq!(
        users.len(),
        bolt_cards::scripts::W5_ATTACK_SCRIPTED.len() - guard_exempt()
    );
}

/// Lane cards that use none of the lane's own pieces (they borrow lane B's and small's only, or
/// nothing new): Idolized (core small3's granted trigger).
fn guard_exempt() -> usize {
    ["Idolized"].len()
}
