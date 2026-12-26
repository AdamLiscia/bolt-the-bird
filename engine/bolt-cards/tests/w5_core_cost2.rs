//! Push 5 core, lane cost2: waterbend (on an activated ability and as a spell's additional cost),
//! "cast using web-slinging", sneak on a permanent spell, lane D cost conditions, core lane meta4
//! object kinds, sacrifice and exile activation costs, and returning with a counter (bolt-core
//! game/w5c_cost2.rs), each tested on a made-up card that opts in. The real cards are in
//! tests/w5_cost2.rs. Helpers copied from tests/w5_core_post1.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCond, W3cDCount};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, Activated, CardDef, CommanderOptions, Condition, Decision, Effect, Filter, Game,
    Keywords, ManaCost, ObjId, Pending, Step, Target, Trigger, W5cCost2Card, W5cCost2Check, W5cCost2Cond,
    W5cCost2Effect, W5cCost2If, W5cCost2Kind, W5cCost2Sac, W5cCost2Waterbend, W5cM4Act, W5cM4Cost, W5cM4Kind,
    W5cM4Need, W5cM4Way, W5cM4What, When, Who, Zone,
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

fn legal(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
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

fn settle(g: &mut Game) {
    run(g, first);
}

/// Answers targets with the first offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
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

/// Passes to the declare-attackers step of this turn (or its second main phase, when nothing can
/// attack and the step offers no declaration).
fn to_attacks(g: &mut Game) {
    advance(g, |g| {
        matches!(g.pending, Pending::DeclareAttackers(_)) || g.step == Step::Main2
    });
}

fn may_attack(g: &Game, a: ObjId) -> bool {
    g.legal_actions()
        .iter()
        .any(|x| matches!(*x, Action::Attack(c) | Action::AttackPlayer(c, _) if c == a))
}

/// Player 0 casts Lightning Bolt at `t` and resolves it (and any triggers).
fn bolt(g: &mut Game, t: Target) {
    let b = g.add_card(0, cid("Lightning Bolt"), Zone::Hand);
    act(g, Action::Cast(b));
    run(g, pick(vec![t]));
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn tapped(g: &Game, x: ObjId) -> bool {
    g.objects[x.0 as usize].tapped
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.objects[x.0 as usize].zone
}

fn hand_size(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn asks_waterbend(g: &Game) -> bool {
    matches!(
        g.decision,
        Some(Decision::PayWithObjects {
            cost: bolt_core::game::s16::ObjectsCost::W5cCost2Waterbend,
            ..
        })
    )
}

fn draw(n: u8) -> Effect {
    Effect::Draw { who: Who::You, n }
}

fn activated(cost: &str, tap: bool, targets: Vec<Filter>, effects: Vec<Effect>) -> Activated {
    Activated {
        mana: ManaCost::parse(cost).unwrap(),
        tap,
        ability: Ability::new(targets, effects),
        ..Activated::default()
    }
}

/// A 1/1 with "Waterbend {3}: Draw a card." (`tap`: "Waterbend {3}, {T}: ...").
fn waterbender(g: &mut Game, tap: bool) -> usize {
    let mut d = CardDef::creature("Test Waterbender", "{1}", 1, 1, Keywords::NONE);
    let mut a = activated("{3}", tap, vec![], vec![draw(1)]);
    a.w5c_cost2.waterbend = true;
    d.activated.push(a);
    made_up(g, d)
}

fn sorcery(name: &str, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) -> CardDef {
    CardDef::spell(name, cost, false, Ability::new(targets, effects))
}

// ---- the gate ----

#[test]
fn the_gate_stays_off_without_lane_cards() {
    let mut g = game_with(2, 1);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Llanowar Elves");
    assert!(!g.w5cc2.on);
    let w = waterbender(&mut g, false);
    put_def(&mut g, 0, w);
    assert!(g.w5cc2.on);
}

// ---- waterbend on an activated ability ----

#[test]
fn waterbend_taps_the_picked_helpers_then_mana_pays_the_rest() {
    let mut g = game_with(2, 0);
    let island = put(&mut g, 0, "Island");
    let w = waterbender(&mut g, false);
    let w = put_def(&mut g, 0, w);
    let b1 = put(&mut g, 0, "Grizzly Bears");
    let relic = put(&mut g, 0, "Darksteel Relic");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let h = hand_size(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    assert!(asks_waterbend(&g));
    assert!(legal(&g, Action::Pick(b1)) && legal(&g, Action::Pick(relic)));
    assert!(
        legal(&g, Action::Pick(w)),
        "no {{T}} in the cost: the source can help"
    );
    assert!(!legal(&g, Action::Pick(island)), "lands don't help");
    assert!(!legal(&g, Action::Pick(theirs)), "only yours");
    assert!(!legal(&g, Action::Yes), "one Island can't pay {{3}}");
    act(&mut g, Action::Pick(b1));
    assert!(!legal(&g, Action::Yes), "one Island can't pay the {{2}} left");
    act(&mut g, Action::Pick(relic));
    assert!(legal(&g, Action::Yes), "the Island pays the {{1}} left");
    act(&mut g, Action::Yes);
    assert!(tapped(&g, b1) && tapped(&g, relic) && tapped(&g, island));
    assert!(!tapped(&g, w) && !tapped(&g, theirs));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h + 1);
}

#[test]
fn waterbend_stops_asking_once_every_generic_is_paid() {
    let mut g = game_with(2, 0);
    let w = waterbender(&mut g, false);
    let w = put_def(&mut g, 0, w);
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    assert!(legal(&g, Action::Activate(w, 0)), "three helpers pay {{3}}");
    let h = hand_size(&g, 0);
    act(&mut g, Action::Activate(w, 0));
    for &b in &bears {
        act(&mut g, Action::Pick(b));
    }
    assert!(!asks_waterbend(&g), "{{3}} paid: activated");
    assert!(bears.iter().all(|&b| tapped(&g, b)) && !tapped(&g, w));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h + 1);
}

#[test]
fn waterbend_no_activates_nothing_and_mana_alone_still_works() {
    let mut g = game_with(2, 3);
    let w = waterbender(&mut g, false);
    let w = put_def(&mut g, 0, w);
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    assert!(legal(&g, Action::Yes), "lands can pay it all");
    act(&mut g, Action::No);
    assert!(g.items.is_empty() && g.pending == Pending::Priority(0));
    assert!(!tapped(&g, b) && g.permanents(0).all(|x| !tapped(&g, x)));
    act(&mut g, Action::Activate(w, 0));
    act(&mut g, Action::Yes);
    assert!(!tapped(&g, b));
    assert_eq!(
        g.permanents(0).filter(|&x| tapped(&g, x)).count(),
        3,
        "three lands"
    );
}

#[test]
fn waterbend_with_tap_in_the_cost_cant_use_the_source() {
    let mut g = game_with(2, 0);
    let w = waterbender(&mut g, true);
    let w = put_def(&mut g, 0, w);
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    assert!(!legal(&g, Action::Activate(w, 0)), "two helpers, {{3}}");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(legal(&g, Action::Activate(w, 0)));
    act(&mut g, Action::Activate(w, 0));
    assert!(!legal(&g, Action::Pick(w)));
    act(&mut g, Action::Pick(b));
    assert!(!legal(&g, Action::Pick(w)));
}

// ---- waterbend as a spell's additional cost ----

#[test]
fn a_required_waterbend_adds_to_the_spell_and_helpers_pay_it() {
    let mut g = game_with(2, 0);
    let island = put(&mut g, 0, "Island");
    let mut d = sorcery("Test Flow", "{U}", vec![], vec![draw(2)]);
    d.lp_pb.w5c_cost2.waterbend = Some(W5cCost2Waterbend {
        n: 2,
        optional: false,
    });
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let b1 = put(&mut g, 0, "Grizzly Bears");
    assert!(
        !legal(&g, Action::Cast(c)),
        "{{U}} + {{2}}: one Island and one helper"
    );
    let b2 = put(&mut g, 0, "Ornithopter");
    assert!(legal(&g, Action::Cast(c)));
    let h = hand_size(&g, 0);
    act(&mut g, Action::Cast(c));
    assert!(asks_waterbend(&g));
    act(&mut g, Action::Pick(b1));
    act(&mut g, Action::Pick(b2));
    assert!(tapped(&g, b1) && tapped(&g, b2) && tapped(&g, island));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h - 1 + 2);
}

#[test]
fn an_optional_waterbend_is_the_kicked_cast() {
    let mut g = game_with(2, 1);
    let mut d = sorcery("Test Tide", "{U}", vec![], vec![draw(1)]);
    d.lp_pb.w5c_cost2.waterbend = Some(W5cCost2Waterbend { n: 3, optional: true });
    d.kicked_spell = Some(Ability::new(vec![], vec![draw(3)]));
    let def = made_up(&mut g, d);
    let c = g.add_card(0, def, Zone::Hand);
    let c2 = g.add_card(0, def, Zone::Hand);
    // Plain: {U}, nothing asked.
    let h = hand_size(&g, 0);
    act(&mut g, Action::Cast(c));
    assert!(!asks_waterbend(&g));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h - 1 + 1);
    // Paid: {U} + {3}, two creatures helping and the rest from lands.
    put(&mut g, 0, "Island");
    let b1 = put(&mut g, 0, "Grizzly Bears");
    let b2 = put(&mut g, 0, "Grizzly Bears");
    assert!(legal(&g, Action::CastKicked(c2)));
    let h = hand_size(&g, 0);
    act(&mut g, Action::CastKicked(c2));
    act(&mut g, Action::Pick(b1));
    act(&mut g, Action::Pick(b2));
    assert!(
        !asks_waterbend(&g),
        "no helper left to pick: the lands pay the rest"
    );
    assert!(tapped(&g, b1) && tapped(&g, b2));
    settle(&mut g);
    assert_eq!(hand_size(&g, 0), h - 1 + 3);
}

// ---- cast using web-slinging ----

#[test]
fn cast_using_web_slinging_is_remembered_for_its_enters_trigger() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Webber", "{4}{G}", 2, 2, Keywords::NONE);
    d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost {
        way: W5cM4Way::Alternative {
            mana: ManaCost::parse("{G}").unwrap(),
            your_turn: false,
        },
        what: W5cM4What::Permanent(W5cM4Kind::TappedCreature),
        act: W5cM4Act::ReturnToHand,
        need: W5cM4Need::Count(1),
    });
    d.lp_pb.w5c_cost2.web_cast_matters = true;
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: Ability {
            condition: Some(Condition::W5cCost2(W5cCost2If::CastUsingWebSlinging)),
            ..Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 5 }])
        },
    });
    let def = made_up(&mut g, d);
    let plain = g.add_card(0, def, Zone::Hand);
    act(&mut g, Action::Cast(plain));
    settle(&mut g);
    assert_eq!(g.players[0].life, 40, "cast for its mana cost");
    let bears = put(&mut g, 0, "Grizzly Bears");
    g.objects[bears.0 as usize].tapped = true;
    let web = g.add_card(0, def, Zone::Hand);
    // Lands for {G}: the first cast used five of ten.
    assert!(legal(&g, Action::CastWith(web, bears)));
    act(&mut g, Action::CastWith(web, bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Hand);
    assert_eq!(g.players[0].life, 45);
}

// ---- sneak on a permanent spell ----

#[test]
fn a_sneaked_creature_enters_tapped_and_attacking_the_same_player_four_seats() {
    let mut g = game_with(4, 2);
    let mut d = CardDef::creature("Test Sneaker", "{5}", 3, 3, Keywords::NONE);
    d.lp_pb.sneak = ManaCost::parse("{1}");
    d.lp_pb.w5c_cost2.sneak_enters_attacking = true;
    let def = made_up(&mut g, d);
    let s = g.add_card(0, def, Zone::Hand);
    let elf = put(&mut g, 0, "Llanowar Elves");
    to_attacks(&mut g);
    act(&mut g, Action::AttackPlayer(elf, 2));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(0) && g.items.is_empty()
    });
    assert!(legal(&g, Action::CastWith(s, elf)));
    act(&mut g, Action::CastWith(s, elf));
    settle(&mut g);
    assert_eq!(zone(&g, elf), Zone::Hand);
    assert_eq!(zone(&g, s), Zone::Battlefield);
    assert!(tapped(&g, s));
    advance(&mut g, |g| g.step == Step::Main2);
    let life: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
    assert_eq!(life, vec![40, 40, 37, 40], "it attacked seat 2, as the elf did");
}

// ---- lane D cost conditions ----

#[test]
fn cost_conditions_your_turn_targets_and_an_opponents_lands() {
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Island");
    // "This spell costs {1} less to cast during your turn." (an instant)
    let mut d = CardDef::spell("Test Quick", "{1}{U}", true, Ability::new(vec![], vec![draw(1)]));
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::W5cCost2(W5cCost2Cond::YourTurn), 1));
    let quick = made_up(&mut g, d);
    let q = g.add_card(0, quick, Zone::Hand);
    assert!(legal(&g, Action::Cast(q)));
    advance(&mut g, |g| g.active == 1 && g.pending == Pending::Priority(0));
    assert!(!legal(&g, Action::Cast(q)), "not your turn: {{1}}{{U}}");

    // "... costs {1} less if it targets a creature with flying."
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Swamp");
    let mut d = sorcery(
        "Test Snare",
        "{1}{B}",
        vec![Filter::CREATURE],
        vec![Effect::Destroy(0)],
    );
    let check = W5cCost2Cond::Targets(W5cCost2Check::CreatureWithFlying);
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::W5cCost2(check), 1));
    let snare = made_up(&mut g, d);
    let s = g.add_card(0, snare, Zone::Hand);
    put(&mut g, 2, "Grizzly Bears");
    assert!(!legal(&g, Action::Cast(s)), "no flier to target");
    let angel = put(&mut g, 2, "Serra Angel");
    assert!(legal(&g, Action::Cast(s)));
    act(&mut g, Action::Cast(s));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(zone(&g, angel), Zone::Graveyard);

    // "... if an opponent controls four or more nonbasic lands": one opponent, not added up.
    let mut g = game_with(4, 0);
    let cond = W5cCost2Cond::AnOpponentControlsAtLeast(
        W3cAWhat {
            land: true,
            nonbasic: true,
            ..W3cAWhat::ANY
        },
        4,
    );
    let mut d = sorcery("Test Tax", "{4}{U}", vec![], vec![draw(1)]);
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(W3cDCond::W5cCost2(cond), 4));
    let tax = made_up(&mut g, d);
    let t = g.add_card(0, tax, Zone::Hand);
    put(&mut g, 0, "Island");
    for p in [1, 3] {
        put(&mut g, p, "Command Tower");
        put(&mut g, p, "Reliquary Tower");
    }
    put(&mut g, 2, "Command Tower");
    put(&mut g, 2, "Island");
    assert!(!legal(&g, Action::Cast(t)), "2 + 2 nonbasic, 1 + a basic");
    put(&mut g, 2, "Reliquary Tower");
    put(&mut g, 2, "Ancient Den");
    assert!(!legal(&g, Action::Cast(t)), "three for seat 2");
    put(&mut g, 2, "Command Tower");
    assert!(legal(&g, Action::Cast(t)), "four for seat 2");
}

#[test]
fn cost_condition_attacked_with_a_subtype_this_turn() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Ship", "{1}", 1, 1, Keywords::NONE);
    d.subtypes = vec!["Spacecraft".to_string()];
    let ship = made_up(&mut g, d);
    let mut d = CardDef::creature("Test Gunner", "{1}", 1, 1, Keywords::NONE);
    let mut a = activated("{3}", false, vec![], vec![draw(1)]);
    let cond = W3cDCond::W5cCost2(W5cCost2Cond::AttackedWithThisTurn("Spacecraft"));
    a.w3c_d_less = Some(W3cDAmount::If(cond, 2));
    d.activated.push(a);
    let gunner = made_up(&mut g, d);
    let gun = put_def(&mut g, 0, gunner);
    put(&mut g, 0, "Island");
    let s = put_def(&mut g, 0, ship);
    let elf = put(&mut g, 0, "Llanowar Elves");
    assert!(!legal(&g, Action::Activate(gun, 0)));
    to_attacks(&mut g);
    act(&mut g, Action::Attack(elf));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(
        !legal(&g, Action::Activate(gun, 0)),
        "an Elf attacked, not a Spacecraft"
    );
    let _ = s;
    // Next turn of seat 0: attack with the Spacecraft.
    advance(&mut g, |g| g.active == 0 && g.step == Step::Main1 && g.turn > 3);
    to_attacks(&mut g);
    act(&mut g, Action::Attack(s));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.pending == Pending::Priority(0)
    });
    assert!(
        legal(&g, Action::Activate(gun, 0)),
        "{{3}} less {{2}}: one Island"
    );
}

// ---- core lane meta4's object kinds ----

#[test]
fn object_kinds_a_land_a_legendary_creature_a_nonland_permanent() {
    let mut g = game_with(2, 2);
    let cost = |what| W5cM4Cost {
        way: W5cM4Way::Additional,
        what,
        act: W5cM4Act::Discard,
        need: W5cM4Need::Count(1),
    };
    let mut d = sorcery("Test Insight", "{R}", vec![], vec![draw(2)]);
    d.lp_pb.w5c_meta4.cost = Some(cost(W5cM4What::HandCard(W5cM4Kind::W5cCost2(W5cCost2Kind::Land))));
    let insight = made_up(&mut g, d);
    let c = g.add_card(0, insight, Zone::Hand);
    let land = hand(&mut g, 0, "Island");
    let spell = hand(&mut g, 0, "Divination");
    assert!(legal(&g, Action::CastWith(c, land)));
    assert!(!legal(&g, Action::CastWith(c, spell)));
    let mut d = sorcery("Test Offering", "{W}", vec![], vec![draw(1)]);
    let mut k = cost(W5cM4What::Permanent(W5cM4Kind::W5cCost2(
        W5cCost2Kind::LegendaryCreature,
    )));
    k.act = W5cM4Act::Sacrifice;
    d.lp_pb.w5c_meta4.cost = Some(k);
    let offering = made_up(&mut g, d);
    let o = g.add_card(0, offering, Zone::Hand);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let dog = put(&mut g, 0, "Isamaru, Hound of Konda");
    assert!(!legal(&g, Action::CastWith(o, bears)));
    assert!(legal(&g, Action::CastWith(o, dog)));
    let mut d = sorcery("Test Rite", "{W}", vec![], vec![draw(1)]);
    let mut k = cost(W5cM4What::Permanent(W5cM4Kind::W5cCost2(
        W5cCost2Kind::NonlandPermanent,
    )));
    k.act = W5cM4Act::Sacrifice;
    d.lp_pb.w5c_meta4.cost = Some(k);
    let rite = made_up(&mut g, d);
    let r = g.add_card(0, rite, Zone::Hand);
    let island = g.permanents(0).find(|&x| g.has_subtype(x, "Island")).unwrap();
    let relic = put(&mut g, 0, "Darksteel Relic");
    assert!(!legal(&g, Action::CastWith(r, island)));
    assert!(legal(&g, Action::CastWith(r, relic)) && legal(&g, Action::CastWith(r, bears)));
}

// ---- activation costs ----

#[test]
fn sacrifice_costs_name_only_the_right_permanents() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Recycler", "{1}", 1, 1, Keywords::NONE);
    for sac in [
        W5cCost2Sac::AnotherCreatureOrToken,
        W5cCost2Sac::AnotherArtifactOrLand,
        W5cCost2Sac::ArtifactCreature,
        W5cCost2Sac::AnotherEnchantment,
    ] {
        let mut a = activated("{1}", false, vec![], vec![draw(1)]);
        a.w5c_cost2.sacrifice = Some(sac);
        d.activated.push(a);
    }
    d.types.artifact = true;
    let def = made_up(&mut g, d);
    let me = put_def(&mut g, 0, def);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let thopter = put(&mut g, 0, "Ornithopter");
    let relic = put(&mut g, 0, "Darksteel Relic");
    let anthem = put(&mut g, 0, "Glorious Anthem");
    let land = g.permanents(0).find(|&x| g.has_subtype(x, "Island")).unwrap();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let ok = |g: &Game, n: usize, x: ObjId| legal(g, Action::ActivateWith(me, n, x));
    assert!(ok(&g, 0, bears) && ok(&g, 0, thopter) && !ok(&g, 0, me) && !ok(&g, 0, relic));
    assert!(ok(&g, 1, relic) && ok(&g, 1, land) && ok(&g, 1, thopter) && !ok(&g, 1, bears) && !ok(&g, 1, me));
    assert!(ok(&g, 2, thopter) && ok(&g, 2, me) && !ok(&g, 2, bears) && !ok(&g, 2, relic));
    assert!(ok(&g, 3, anthem) && !ok(&g, 3, relic));
    assert!(!ok(&g, 0, theirs));
    assert!(
        !legal(&g, Action::Activate(me, 0)),
        "named with ActivateWith only"
    );
    let h = hand_size(&g, 0);
    act(&mut g, Action::ActivateWith(me, 1, land));
    settle(&mut g);
    assert_eq!(zone(&g, land), Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), h + 1);
}

#[test]
fn exile_costs_name_only_cards_of_the_kind() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Harvester", "{1}", 1, 1, Keywords::NONE);
    for kind in [W5cCost2Card::Artifact, W5cCost2Card::ArtifactOrCreature] {
        let mut a = activated("{1}", false, vec![], vec![draw(1)]);
        a.exile_graveyard_card = true;
        a.w5c_cost2.exile_card = Some(kind);
        d.activated.push(a);
    }
    let def = made_up(&mut g, d);
    let me = put_def(&mut g, 0, def);
    let relic = g.add_card(0, cid("Darksteel Relic"), Zone::Graveyard);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    let ok = |g: &Game, n: usize, x: ObjId| legal(g, Action::ActivateWith(me, n, x));
    assert!(ok(&g, 0, relic) && !ok(&g, 0, bears) && !ok(&g, 0, bolt));
    assert!(ok(&g, 1, relic) && ok(&g, 1, bears) && !ok(&g, 1, bolt));
    act(&mut g, Action::ActivateWith(me, 1, bears));
    settle(&mut g);
    assert_eq!(zone(&g, bears), Zone::Exile);
    assert_eq!(zone(&g, relic), Zone::Graveyard);
}

// ---- returning with a counter ----

#[test]
fn return_from_graveyard_with_a_counter_enters_with_it() {
    let mut g = game_with(2, 2);
    let mut d = CardDef::creature("Test Revenant", "{1}", 2, 1, Keywords::NONE);
    let mut a = activated(
        "{2}",
        false,
        vec![],
        vec![Effect::LaneW5cCost2(
            W5cCost2Effect::ReturnSelfFromGraveyardWithCounter,
        )],
    );
    a.from_graveyard = true;
    d.activated.push(a);
    let def = made_up(&mut g, d);
    let r = g.add_card(0, def, Zone::Graveyard);
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(zone(&g, r), Zone::Battlefield);
    assert_eq!(g.objects[r.0 as usize].counters, 1);
    assert_eq!(g.power(r), 3);
}

#[test]
fn no_to_waterbend_in_a_free_cast_window_keeps_the_window_open() {
    let mut g = game_with(2, 1);
    let expertise = sorcery(
        "Test Expertise",
        "{G}",
        vec![],
        vec![Effect::MayCastFromHandFree { max_mv: 5 }],
    );
    let expertise = made_up(&mut g, expertise);
    let mut d = sorcery("Test Flow", "{U}", vec![], vec![draw(1)]);
    d.lp_pb.w5c_cost2.waterbend = Some(W5cCost2Waterbend {
        n: 1,
        optional: false,
    });
    let flow = made_up(&mut g, d);
    let f = g.add_card(0, flow, Zone::Hand);
    let b = put(&mut g, 0, "Grizzly Bears");
    let e = g.add_card(0, expertise, Zone::Hand);
    act(&mut g, Action::Cast(e));
    while g.pending != Pending::FreeCast(0) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::Cast(f));
    assert!(asks_waterbend(&g));
    act(&mut g, Action::No);
    assert_eq!(g.pending, Pending::FreeCast(0), "the window stays open");
    assert!(legal(&g, Action::Cast(f)));
    let h = hand_size(&g, 0);
    act(&mut g, Action::Cast(f));
    act(&mut g, Action::Pick(b));
    settle(&mut g);
    assert!(tapped(&g, b));
    assert_eq!(zone(&g, f), Zone::Graveyard);
    assert_eq!(hand_size(&g, 0), h - 1 + 1);
}

#[test]
fn a_helper_is_one_whose_mana_cant_pay_not_the_needed_colors_source() {
    // Llanowar Elves makes the {G}; Beastcaller Savant's mana pays creature spells only, so it
    // helps with the waterbend. Tapping the Elves to help would leave the {G} unpaid.
    let mut g = game_with(2, 0);
    let mut d = sorcery("Test Growth", "{G}", vec![], vec![draw(1)]);
    d.lp_pb.w5c_cost2.waterbend = Some(W5cCost2Waterbend {
        n: 1,
        optional: false,
    });
    let growth = made_up(&mut g, d);
    let c = g.add_card(0, growth, Zone::Hand);
    let elves = put(&mut g, 0, "Llanowar Elves");
    let savant = put(&mut g, 0, "Beastcaller Savant");
    assert!(legal(&g, Action::Cast(c)));
    act(&mut g, Action::Cast(c));
    assert!(asks_waterbend(&g));
    assert!(legal(&g, Action::Pick(savant)));
    assert!(!legal(&g, Action::Pick(elves)), "its {{G}} is needed");
    act(&mut g, Action::Pick(savant));
    settle(&mut g);
    assert!(tapped(&g, savant) && tapped(&g, elves));
    assert_eq!(zone(&g, c), Zone::Graveyard);
}

#[test]
fn a_sacrifice_cost_offers_only_victims_it_is_still_affordable_with() {
    let mut g = game_with(2, 0);
    let mut d = CardDef::creature("Test Grinder", "{1}", 1, 1, Keywords::NONE);
    let mut a = activated("{2}", false, vec![], vec![draw(1)]);
    a.w5c_cost2.sacrifice = Some(W5cCost2Sac::AnotherCreatureOrToken);
    d.activated.push(a);
    let def = made_up(&mut g, d);
    let me = put_def(&mut g, 0, def);
    put(&mut g, 0, "Forest");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(
        legal(&g, Action::ActivateWith(me, 0, bears)),
        "the Forest and the Elves pay {{2}}"
    );
    assert!(
        !legal(&g, Action::ActivateWith(me, 0, elves)),
        "the Elves can't pay once sacrificed"
    );
}
