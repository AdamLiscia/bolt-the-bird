//! Push 5 core, lane cost1: activation costs paid with objects, sneak on permanents, "Kicker—
//! Sacrifice an artifact or creature" and the lane's counts (bolt-core game/w5c_cost1.rs), each
//! tested on a made-up card that opts in. The real cards are in tests/w5_cost1.rs. Helpers copied
//! from tests/w5_core_cond.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::card::ExtraCost;
use bolt_core::effect::{Condition, Filter, Trigger, When, Who};
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ManaCost, ObjId,
    Pending, Step, Target, Types, W3cDAmount, W3cDCount, W5cCost1Act, W5cCost1Count, W5cCost1Do,
    W5cCost1From, W5cCost1If, W5cCost1Kind, Zone,
};
use common::act;

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    put_def(g, p, cid(name))
}

/// A permanent for `p`, there since before this turn (no summoning sickness, didn't enter now).
fn put_def(g: &mut Game, p: usize, def: usize) -> ObjId {
    let id = g.add_card(p, def, Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    g.objects[id.0 as usize].entered_turn = 0;
    id
}

/// Adds a made-up card to the game's definitions; its index.
fn made_up(g: &mut Game, d: CardDef) -> usize {
    let mut all = g.defs.to_vec();
    all.push(d);
    g.defs = std::sync::Arc::new(all);
    g.defs.len() - 1
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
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

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

/// A made-up enchantment with one activated ability: `{mana}, [cost]: You gain 1 life.`
fn engine(mana: &str, cost: W5cCost1Act) -> CardDef {
    let mut d = CardDef::creature("Test Engine", "{0}", 0, 0, Keywords::NONE);
    d.types = Types {
        enchantment: true,
        ..Types::default()
    };
    d.activated.push(Activated {
        mana: ManaCost::parse(mana).expect("cost"),
        ability: Ability::new(vec![], vec![gain(1)]),
        w5c_cost1: Some(cost),
        ..Activated::default()
    });
    d
}

fn with_victims(g: &Game, id: ObjId) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(s, 0, v) if s == id => Some(v),
            _ => None,
        })
        .collect()
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_the_lanes_cards() {
    let mut g = game_with(2, 1);
    assert!(!g.w5ccost1.on);
    put(&mut g, 0, "Grizzly Bears");
    assert!(!g.w5ccost1.on);
    let mut g = game_with(2, 1);
    g.add_card(0, cid("Spark Reaper"), Zone::Hand);
    assert!(g.w5ccost1.on);
}

// ---- activation costs ----

/// "Sacrifice another creature or planeswalker": one way per creature or planeswalker other than
/// the source, the named one sacrificed after the mana.
#[test]
fn a_sacrifice_cost_offers_each_matching_permanent() {
    let mut g = game_with(2, 1);
    let cost = W5cCost1Act::new(
        W5cCost1Do::Sacrifice,
        W5cCost1From::OtherPermanents,
        W5cCost1Kind::CreatureOrPlaneswalker,
        1,
    );
    let mut d = engine("{1}", cost);
    d.types.creature = true;
    d.power = 1;
    d.toughness = 1;
    let def = made_up(&mut g, d);
    let src = put_def(&mut g, 0, def);
    assert!(with_victims(&g, src).is_empty(), "nothing else to sacrifice");
    assert!(!can(&g, Action::Activate(src, 0)));
    let bear = put(&mut g, 0, "Grizzly Bears");
    let walker = put(&mut g, 0, "Ajani, Caller of the Pride");
    put(&mut g, 0, "Sol Ring");
    let mut v = with_victims(&g, src);
    v.sort();
    let mut want = vec![bear, walker];
    want.sort();
    assert_eq!(
        v, want,
        "creatures and planeswalkers, not the source or an artifact"
    );
    act(&mut g, Action::ActivateWith(src, 0, walker));
    run(&mut g, first);
    assert_eq!(zone(&g, walker), Zone::Graveyard);
    assert_eq!(zone(&g, bear), Zone::Battlefield);
    assert_eq!(g.players[0].life, 41);
}

/// "Untap two tapped creatures you control": the first named, the second picked; `No` pays nothing.
#[test]
fn a_two_object_cost_picks_the_second_and_can_be_cancelled() {
    let mut g = game_with(2, 1);
    let cost = W5cCost1Act::new(
        W5cCost1Do::Untap,
        W5cCost1From::Permanents,
        W5cCost1Kind::TappedCreature,
        2,
    );
    let def = made_up(&mut g, engine("{0}", cost));
    let src = put_def(&mut g, 0, def);
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[a.0 as usize].tapped = true;
    assert!(with_victims(&g, src).is_empty(), "only one tapped creature");
    g.objects[b.0 as usize].tapped = true;
    assert_eq!(with_victims(&g, src).len(), 2);
    act(&mut g, Action::ActivateWith(src, 0, a));
    assert!(matches!(g.decision, Some(Decision::PayWithObjects { .. })));
    act(&mut g, Action::No);
    assert!(
        g.objects[a.0 as usize].tapped && g.objects[b.0 as usize].tapped,
        "nothing paid"
    );
    assert!(g.items.is_empty());
    act(&mut g, Action::ActivateWith(src, 0, a));
    assert_eq!(g.legal_actions(), vec![Action::Pick(b), Action::No]);
    act(&mut g, Action::Pick(b));
    run(&mut g, first);
    assert!(!g.objects[a.0 as usize].tapped && !g.objects[b.0 as usize].tapped);
    assert_eq!(g.players[0].life, 41);
}

/// "Exile two creature cards from a single graveyard": the first only from a graveyard holding two,
/// the second from the same graveyard.
#[test]
fn a_single_graveyard_cost_keeps_to_one_graveyard() {
    let mut g = game_with(4, 1);
    let cost = W5cCost1Act::new(
        W5cCost1Do::Exile,
        W5cCost1From::SingleGraveyard,
        W5cCost1Kind::Creature,
        2,
    );
    let def = made_up(&mut g, engine("{0}", cost));
    let src = put_def(&mut g, 0, def);
    let lone = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    let a = g.add_card(2, cid("Grizzly Bears"), Zone::Graveyard);
    let b = g.add_card(2, cid("Grizzly Bears"), Zone::Graveyard);
    g.add_card(2, cid("Lightning Bolt"), Zone::Graveyard);
    let mut v = with_victims(&g, src);
    v.sort();
    assert_eq!(v, vec![a, b], "seat 1's lone creature card can't start it");
    g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    act(&mut g, Action::ActivateWith(src, 0, a));
    assert_eq!(
        g.legal_actions(),
        vec![Action::Pick(b), Action::No],
        "seat 2's graveyard only"
    );
    act(&mut g, Action::Pick(b));
    run(&mut g, first);
    assert_eq!(
        (zone(&g, a), zone(&g, b), zone(&g, lone)),
        (Zone::Exile, Zone::Exile, Zone::Graveyard)
    );
}

/// "Put this card from your graveyard on the bottom of your library": activated from the graveyard.
#[test]
fn a_bottom_self_cost_works_from_the_graveyard() {
    let mut g = game_with(2, 1);
    let cost = W5cCost1Act::new(W5cCost1Do::Bottom, W5cCost1From::This, W5cCost1Kind::Any, 1);
    let mut d = engine("{1}", cost);
    d.activated[0].from_graveyard = true;
    let def = made_up(&mut g, d);
    let src = g.add_card(0, def, Zone::Graveyard);
    act(&mut g, Action::Activate(src, 0));
    run(&mut g, first);
    assert_eq!(zone(&g, src), Zone::Library);
    assert_eq!(g.players[0].library.first(), Some(&src), "the bottom");
    assert_eq!(g.players[0].life, 41);
}

/// A Treasure sacrificed for the cost can't also pay the mana; a land can tap first and then go.
#[test]
fn a_sacrificed_treasure_cant_also_pay_the_mana() {
    let mut g = game_with(2, 0);
    let cost = W5cCost1Act::new(
        W5cCost1Do::Sacrifice,
        W5cCost1From::Permanents,
        W5cCost1Kind::ArtifactOrLand,
        1,
    );
    let def = made_up(&mut g, engine("{1}", cost));
    let src = put_def(&mut g, 0, def);
    let tdef = g
        .defs
        .iter()
        .position(|d| d.token && d.name == "Treasure")
        .expect("Treasure token");
    let treasure = g.add_card(0, tdef, Zone::Battlefield);
    assert!(
        with_victims(&g, src).is_empty(),
        "the Treasure alone can't be both"
    );
    let land = put(&mut g, 0, "Wastes");
    let mut v = with_victims(&g, src);
    v.sort();
    let mut want = vec![treasure, land];
    want.sort();
    assert_eq!(v, want);
    act(&mut g, Action::ActivateWith(src, 0, land));
    run(&mut g, first);
    assert_eq!(
        zone(&g, land),
        Zone::Graveyard,
        "tapped for the mana, then sacrificed"
    );
    assert_eq!(zone(&g, treasure), Zone::Battlefield);
}

// ---- kicker ----

#[test]
fn kicker_sacrifice_an_artifact_or_creature() {
    let mut g = game_with(2, 1);
    let mut d = CardDef::spell("Test Jolt", "{0}", true, Ability::new(vec![], vec![gain(1)]));
    d.extra_cost = Some(ExtraCost::W5cCost1KickerSacrificeArtifactOrCreature);
    d.kicked_spell = Some(Ability::new(vec![], vec![gain(5)]));
    let def = made_up(&mut g, d);
    let ring = put(&mut g, 0, "Sol Ring");
    let bear = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Ajani, Caller of the Pride");
    let c = g.add_card(0, def, Zone::Hand);
    assert!(can(&g, Action::Cast(c)));
    assert!(can(&g, Action::CastWith(c, ring)) && can(&g, Action::CastWith(c, bear)));
    let walkers: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).planeswalker).collect();
    assert!(!can(&g, Action::CastWith(c, walkers[0])));
    act(&mut g, Action::CastWith(c, ring));
    run(&mut g, first);
    assert_eq!(zone(&g, ring), Zone::Graveyard);
    assert_eq!(g.players[0].life, 45, "kicked");
    let c = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(c));
    run(&mut g, first);
    assert_eq!(g.players[0].life, 46, "unkicked");
}

// ---- sneak on a permanent ----

/// Passes until player 0 has priority in the declare blockers step, `attacker` attacking seat `q`.
fn sneak_window(g: &mut Game, attacker: ObjId, q: usize) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 100);
        act(g, Action::PassPriority);
    }
    let at = Action::AttackPlayer(attacker, q);
    act(g, if can(g, at) { at } else { Action::Attack(attacker) });
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while !(g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn ninja(g: &mut Game) -> usize {
    let mut d = CardDef::creature("Test Ninja", "{5}", 3, 3, Keywords::NONE);
    d.lp_pb.sneak = ManaCost::parse("{1}");
    d.lp_pb.w5c_cost1.sneak_enters_attacking = true;
    let mut a = Ability::new(vec![], vec![gain(2)]);
    a.condition = Some(Condition::W5cCost1(W5cCost1If::SneakCostPaid));
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: a,
    });
    made_up(g, d)
}

/// Cast for its sneak cost, the permanent enters tapped and attacking the player the returned
/// creature attacked (seat 2 of four), and "if its sneak cost was paid" holds for it.
#[test]
fn a_sneaked_permanent_enters_tapped_and_attacking_that_player() {
    let mut g = game_with(4, 1);
    let def = ninja(&mut g);
    let scout = put(&mut g, 0, "Grizzly Bears");
    let card = g.add_card(0, def, Zone::Hand);
    sneak_window(&mut g, scout, 2);
    assert!(can(&g, Action::CastWith(card, scout)));
    act(&mut g, Action::CastWith(card, scout));
    run(&mut g, first);
    assert_eq!(zone(&g, scout), Zone::Hand);
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert!(g.objects[card.0 as usize].tapped);
    let combat = g.combat.as_ref().expect("combat");
    assert!(combat.attackers.contains(&card));
    assert!(combat.attacked.contains(&(card, 2)));
    assert_eq!(g.players[0].life, 42, "its sneak cost was paid");
    let life2 = g.players[2].life;
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 100);
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(
        g.players[2].life,
        life2 - 3,
        "it dealt its combat damage to seat 2"
    );
}

/// Cast for its mana cost, the same card enters untapped, not attacking, and the condition fails.
#[test]
fn a_permanent_cast_normally_doesnt_attack() {
    let mut g = game_with(2, 2);
    let def = ninja(&mut g);
    let card = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(card));
    run(&mut g, first);
    assert_eq!(zone(&g, card), Zone::Battlefield);
    assert!(!g.objects[card.0 as usize].tapped);
    assert_eq!(g.players[0].life, 40);
}

// ---- counts ----

/// `count` for player 0, read by a made-up "You gain life equal to [count]" spell.
fn count_of(g: &mut Game, count: W3cACount) -> i32 {
    let gain = bolt_core::game::w3c_a::W3cAEffect::Run(
        count,
        bolt_core::game::w3c_a::W3cADo::GainLife(W3cAWho::You),
    );
    let def = made_up(
        g,
        CardDef::spell(
            "Test Tally",
            "{0}",
            true,
            Ability::new(vec![], vec![gain.effect()]),
        ),
    );
    let before = g.players[0].life;
    let c = g.add_card(0, def, Zone::Hand);
    act(g, Action::Cast(c));
    run(g, first);
    g.players[0].life - before
}

#[test]
fn creature_types_among_your_creatures_and_a_cap() {
    static TYPES: W3cACount = W3cACount::W5cCost1(W5cCost1Count::CreatureTypesAmongYourCreatures);
    static CAPPED: W3cACount = W3cACount::W5cCost1(W5cCost1Count::AtMost(&TYPES, 2));
    let mut g = game_with(2, 0);
    let mut d = CardDef::spell("Test Muster", "{6}", false, Ability::new(vec![], vec![gain(1)]));
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cPost1(&CAPPED), 1));
    let def = made_up(&mut g, d);
    for _ in 0..4 {
        put(&mut g, 0, "Wastes");
    }
    let c = g.add_card(0, def, Zone::Hand);
    assert!(!can(&g, Action::Cast(c)));
    put(&mut g, 0, "Grizzly Bears"); // Bear
    put(&mut g, 0, "Grizzly Bears"); // Bear again: one type
    assert!(!can(&g, Action::Cast(c)));
    put(&mut g, 0, "Llanowar Elves"); // Elf Druid: three types, capped at two
    assert!(can(&g, Action::Cast(c)));
    let mut h = game_with(2, 0);
    assert_eq!(count_of(&mut h, TYPES), 0);
    put(&mut h, 0, "Llanowar Elves");
    assert_eq!(count_of(&mut h, TYPES), 2);
    put(&mut h, 0, "Changeling Outcast");
    assert_eq!(
        count_of(&mut h, TYPES),
        bolt_core::game::w5c_cost1::ALL_CREATURE_TYPES
    );
}

#[test]
fn a_card_left_your_graveyard_this_turn() {
    static LEFT: W3cACount = W3cACount::W5cCost1(W5cCost1Count::CardLeftYourGraveyardThisTurn);
    let mut g = game_with(2, 0);
    assert_eq!(count_of(&mut g, LEFT), 0);
    g.graveyard_left_this_turn[1] = true;
    assert_eq!(count_of(&mut g, LEFT), 0, "seat 1's graveyard");
    g.graveyard_left_this_turn[0] = true;
    assert_eq!(count_of(&mut g, LEFT), 1);
}
