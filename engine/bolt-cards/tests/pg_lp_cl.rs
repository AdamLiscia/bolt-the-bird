//! Mac lane CL, Cloud Strife's (NL 398) parked cards: ninjutsu (Yuffie, Materia Hunter), Fighter
//! Class's "blocks it this combat if able", and The Aetherspark (engine pieces in game/lp_cl.rs).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Event, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// A Commander game on the CMD pool (99 Plains each), at player 0's first main phase on turn 3,
/// five of each basic for both players.
fn table() -> Game {
    let plains = vec![cid("Plains"); 99];
    let mut g = Game::new_commander(
        set("CMD").unwrap().defs.clone(),
        [&plains, &plains],
        [cid("Bello, Bard of the Brambles"), cid("Ms. Bumbleflower")],
        7,
        0,
    );
    g.auto_pass = false;
    for p in 0..2 {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..5 {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

/// A creature that has been under `p`'s control since the start of the turn.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

/// A planeswalker on the battlefield with its printed loyalty.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let w = put(g, p, name);
    g.objects[w.0 as usize].loyalty = loyalty;
    w
}

fn attach(g: &mut Game, e: ObjId, to: ObjId) {
    let z = g.obj(to).zcc;
    g.objects[e.0 as usize].attached_to = Some((to, z));
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn attackers(g: &Game) -> Vec<ObjId> {
    g.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone())
}

/// Passes (no attacks, no blocks, the first legal answer to anything else) until `done`.
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    while !done(g) {
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *g
                .legal_actions()
                .first()
                .unwrap_or_else(|| panic!("{:?}", g.pending)),
        };
        act(g, a);
    }
}

/// Player `p` (the active player) declares these attackers at the player, then finishes.
fn attack_with(g: &mut Game, p: usize, attackers: &[ObjId]) {
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// To the defending player's block declaration.
fn to_blocks(g: &mut Game, defender: usize) {
    advance(g, |g| g.pending == Pending::DeclareBlockers(defender));
}

/// Past the block declaration, to the active player's priority in the declare blockers step.
fn after_blocks(g: &mut Game) {
    let p = g.active;
    advance(g, |g| {
        g.step == Step::DeclareBlockers && g.pending == Pending::Priority(p)
    });
}

/// The ninjutsu activations offered for `card` now: the attacker each would return.
fn ninjutsu_returns(g: &Game, card: ObjId) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(c, 0, v) if c == card => Some(v),
            _ => None,
        })
        .collect()
}

#[test]
fn every_lane_lp_cl_card_is_supported() {
    let s = set("CMD").unwrap();
    let missing: Vec<&str> = bolt_cards::scripts::PG_LP_CL_SCRIPTED
        .iter()
        .copied()
        .filter(|&n| !s.supported[cid(n)])
        .collect();
    assert!(missing.is_empty(), "unsupported: {missing:?}");
}

// ---- Ninjutsu: Yuffie, Materia Hunter ----

#[test]
fn ninjutsu_returns_an_unblocked_attacker_and_the_ninja_deals_its_damage() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
    assert!(ninjutsu_returns(&g, yuffie).is_empty(), "not in the main phase");
    attack_with(&mut g, 0, &[bears]);
    assert_eq!(g.step, Step::DeclareAttackers);
    assert!(
        ninjutsu_returns(&g, yuffie).is_empty(),
        "not before blockers are declared"
    );
    after_blocks(&mut g);
    assert_eq!(ninjutsu_returns(&g, yuffie), vec![bears]);
    let life = g.players[1].life;
    act(&mut g, Action::ActivateWith(yuffie, 0, bears));
    assert_eq!(g.obj(bears).zone, Zone::Hand, "returned as the cost");
    assert_eq!(g.obj(yuffie).zone, Zone::Hand, "still in hand until it resolves");
    resolve_all(&mut g, &[]); // no noncreature artifact: the enters trigger has no target
    assert_eq!(g.obj(yuffie).zone, Zone::Battlefield);
    assert!(g.obj(yuffie).tapped, "tapped and attacking");
    assert_eq!(attackers(&g), vec![yuffie]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.players[1].life, life - 3, "Yuffie's combat damage");
}

#[test]
fn ninjutsu_needs_an_unblocked_attacker() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let llanowar = ready(&mut g, 0, "Llanowar Elves");
    let wall = ready(&mut g, 1, "Colossal Dreadmaw");
    let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
    attack_with(&mut g, 0, &[bears, llanowar]);
    to_blocks(&mut g, 1);
    act(
        &mut g,
        Action::Block {
            blocker: wall,
            attacker: bears,
        },
    );
    act(&mut g, Action::FinishBlocks);
    assert_eq!(
        ninjutsu_returns(&g, yuffie),
        vec![llanowar],
        "only the unblocked one"
    );
    // With every attacker blocked, there's nothing to return.
    let mut h = table();
    let bears = ready(&mut h, 0, "Grizzly Bears");
    let wall = ready(&mut h, 1, "Colossal Dreadmaw");
    let yuffie = hand(&mut h, 0, "Yuffie, Materia Hunter");
    attack_with(&mut h, 0, &[bears]);
    to_blocks(&mut h, 1);
    act(
        &mut h,
        Action::Block {
            blocker: wall,
            attacker: bears,
        },
    );
    act(&mut h, Action::FinishBlocks);
    assert_eq!(h.step, Step::DeclareBlockers);
    assert!(ninjutsu_returns(&h, yuffie).is_empty());
    // A blocked attacker stays blocked after its blocker leaves (CR 509.1h).
    h.objects[wall.0 as usize].zone = Zone::Exile;
    assert!(ninjutsu_returns(&h, yuffie).is_empty());
}

#[test]
fn the_ninja_attacks_the_planeswalker_the_returned_creature_attacked() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let jace = walker(&mut g, 1, "Jace Beleren", 5);
    let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::AttackPlaneswalker(bears, jace));
    act(&mut g, Action::FinishAttacks);
    after_blocks(&mut g);
    let life = g.players[1].life;
    act(&mut g, Action::ActivateWith(yuffie, 0, bears));
    resolve_all(&mut g, &[]);
    let c = g.combat.as_ref().unwrap();
    assert!(c.at_planeswalker.contains(&(yuffie, jace)));
    assert!(!c.at_planeswalker.iter().any(|&(a, _)| a == bears));
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(jace).loyalty, 2, "3 damage to Jace");
    assert_eq!(g.players[1].life, life);
}

#[test]
fn a_ninja_put_onto_the_battlefield_attacking_doesnt_trigger_attack_abilities() {
    let mut g = table();
    let class = put(&mut g, 0, "Fighter Class");
    g.objects[class.0 as usize].class_level = 3;
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
    attack_with(&mut g, 0, &[bears]);
    resolve_all(&mut g, &[Action::No]); // Fighter Class's trigger for the bears: no target
    after_blocks(&mut g);
    let mut events = act(&mut g, Action::ActivateWith(yuffie, 0, bears));
    while !g.items.is_empty() {
        events.extend(act(&mut g, Action::PassPriority));
    }
    assert_eq!(attackers(&g), vec![yuffie]);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::Triggered { source } if *source == class)),
        "CR 508.4: it was never declared as an attacker"
    );
}

#[test]
fn yuffie_steals_a_noncreature_artifact_and_may_attach_an_equipment() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let boots = put(&mut g, 0, "Swiftfoot Boots");
    let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
    act(&mut g, Action::Cast(yuffie));
    while g.decision.is_none() {
        let a = match g.pending {
            Pending::ChooseTarget(_) => Action::Target(obj(ring)),
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.obj(ring).controller, 0, "gained control first");
    assert_eq!(decision(&g), Decision::LpClAttachEquipment { to: yuffie });
    let mut answers = g.legal_actions();
    answers.sort_by_key(|a| format!("{a:?}"));
    assert_eq!(
        answers,
        vec![Action::No, Action::Pick(boots)],
        "you may; the Equipment you control"
    );
    act(&mut g, Action::Pick(boots));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(boots).attached_to, Some((yuffie, g.obj(yuffie).zcc)));
    assert!(g.keywords(yuffie).has(Keywords::HASTE), "Swiftfoot Boots");
    let mut h = table();
    let ring = put(&mut h, 1, "Sol Ring");
    let yuffie = hand(&mut h, 0, "Yuffie, Materia Hunter");
    play(&mut h, yuffie, false, &[], &[Action::Target(obj(ring))]);
    assert_eq!(h.obj(ring).controller, 0);
    assert!(h.decision.is_none(), "no Equipment: nothing to ask");
}

#[test]
fn yuffie_control_ends_when_she_leaves() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let yuffie = hand(&mut g, 0, "Yuffie, Materia Hunter");
    play(&mut g, yuffie, false, &[], &[Action::Target(obj(ring))]);
    assert_eq!(g.obj(ring).controller, 0);
    let wrath = hand(&mut g, 0, "Wrath of God");
    play(&mut g, wrath, false, &[], &[]);
    assert_eq!(g.obj(yuffie).zone, Zone::Graveyard);
    assert_eq!(g.obj(ring).controller, 1, "for as long as you control Yuffie");
}

// ---- Fighter Class ----

#[test]
fn fighter_class_searches_for_an_equipment() {
    let mut g = table();
    let boots = g.add_card(0, cid("Swiftfoot Boots"), Zone::Library);
    let class = hand(&mut g, 0, "Fighter Class");
    play(&mut g, class, false, &[], &[Action::Pick(boots)]);
    assert_eq!(g.obj(boots).zone, Zone::Hand);
    assert_eq!(g.class_level(class), 1);
}

#[test]
fn fighter_class_level_two_makes_equip_cost_two_less() {
    let mut g = table();
    let class = put(&mut g, 0, "Fighter Class");
    let collar = put(&mut g, 0, "Basilisk Collar"); // equip {2}
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let lands: Vec<ObjId> = g.permanents(0).filter(|&x| g.types_of(x).land).collect();
    // {1}{R}{W}: Level 2, as a sorcery.
    assert!(g.legal_actions().contains(&Action::Activate(class, 0)));
    assert!(
        !g.legal_actions().contains(&Action::Activate(class, 1)),
        "level 3 only from 2"
    );
    act(&mut g, Action::Activate(class, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.class_level(class), 2);
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    let equip = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(c, _) if *c == collar))
        .expect("equip {2} costs {0} at level 2");
    act(&mut g, equip);
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(collar).attached_to, Some((bears, g.obj(bears).zcc)));
    // At level 1, no discount.
    let mut h = table();
    put(&mut h, 0, "Fighter Class");
    let collar = put(&mut h, 0, "Basilisk Collar");
    ready(&mut h, 0, "Grizzly Bears");
    let lands: Vec<ObjId> = h.permanents(0).filter(|&x| h.types_of(x).land).collect();
    for l in lands {
        h.objects[l.0 as usize].tapped = true;
    }
    assert!(!h
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::Activate(c, _) if *c == collar)));
}

/// Fighter Class at level 3 for player 0, `bears` attacking, and the trigger targeting `target`.
fn forced_block(g: &mut Game, attacker: ObjId, target: ObjId) {
    let class = put(g, 0, "Fighter Class");
    g.objects[class.0 as usize].class_level = 3;
    attack_with(g, 0, &[attacker]);
    resolve_all(g, &[Action::Target(obj(target))]);
    to_blocks(g, 1);
}

#[test]
fn fighter_class_level_three_forces_the_target_to_block() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let angel = ready(&mut g, 1, "Serra Angel");
    let other = ready(&mut g, 1, "Llanowar Elves");
    forced_block(&mut g, bears, angel);
    assert!(
        !g.legal_actions().contains(&Action::FinishBlocks),
        "the angel must block"
    );
    // Blocking with another creature instead doesn't obey the requirement.
    act(
        &mut g,
        Action::Block {
            blocker: other,
            attacker: bears,
        },
    );
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, Action::ResetBlocks);
    act(
        &mut g,
        Action::Block {
            blocker: angel,
            attacker: bears,
        },
    );
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "blocked by the 4/4");
}

#[test]
fn fighter_class_level_three_up_to_one_target() {
    let mut g = table();
    let class = put(&mut g, 0, "Fighter Class");
    g.objects[class.0 as usize].class_level = 3;
    let bears = ready(&mut g, 0, "Grizzly Bears");
    ready(&mut g, 1, "Serra Angel");
    attack_with(&mut g, 0, &[bears]);
    resolve_all(&mut g, &[Action::No]);
    to_blocks(&mut g, 1);
    assert!(
        g.legal_actions().contains(&Action::FinishBlocks),
        "no target, no requirement"
    );
    // Below level 3 it doesn't trigger at all.
    let mut h = table();
    let class = put(&mut h, 0, "Fighter Class");
    h.objects[class.0 as usize].class_level = 2;
    let bears = ready(&mut h, 0, "Grizzly Bears");
    attack_with(&mut h, 0, &[bears]);
    assert!(h.items.is_empty());
}

#[test]
fn fighter_class_requirement_lapses_when_the_target_cant_block() {
    // Tapped: it can't block, so the requirement doesn't apply.
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let angel = ready(&mut g, 1, "Serra Angel");
    let elves = ready(&mut g, 1, "Llanowar Elves");
    g.objects[angel.0 as usize].tapped = true;
    forced_block(&mut g, bears, angel);
    assert!(
        g.legal_actions().contains(&Action::FinishBlocks),
        "no blocks needed"
    );
    assert!(g.legal_actions().contains(&Action::Block {
        blocker: elves,
        attacker: bears
    }));
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "unblocked");
    // A flying attacker and a target without flying or reach.
    let mut h = table();
    let flyer = ready(&mut h, 0, "Serra Angel");
    let bears = ready(&mut h, 1, "Grizzly Bears");
    let wings = ready(&mut h, 1, "Serra Angel");
    forced_block(&mut h, flyer, bears);
    assert!(
        h.legal_actions().contains(&Action::FinishBlocks),
        "the bears can't block a flyer"
    );
    assert!(h.legal_actions().contains(&Action::Block {
        blocker: wings,
        attacker: flyer
    }));
    act(&mut h, Action::FinishBlocks);
}

#[test]
fn fighter_class_requirements_are_maximised() {
    // Two attackers, each with the same creature told to block it: it can obey only one, and
    // either will do (CR 509.1c).
    let mut g = table();
    let class = put(&mut g, 0, "Fighter Class");
    g.objects[class.0 as usize].class_level = 3;
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let angel = ready(&mut g, 1, "Serra Angel");
    attack_with(&mut g, 0, &[bears, elves]);
    resolve_all(&mut g, &[Action::Target(obj(angel)), Action::Target(obj(angel))]);
    to_blocks(&mut g, 1);
    assert!(!g.legal_actions().contains(&Action::FinishBlocks));
    act(
        &mut g,
        Action::Block {
            blocker: angel,
            attacker: elves,
        },
    );
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
    act(&mut g, Action::ResetBlocks);
    act(
        &mut g,
        Action::Block {
            blocker: angel,
            attacker: bears,
        },
    );
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
}

#[test]
fn fighter_class_requirement_ends_with_the_combat() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let wall = ready(&mut g, 1, "Colossal Dreadmaw");
    forced_block(&mut g, bears, wall);
    act(
        &mut g,
        Action::Block {
            blocker: wall,
            attacker: bears,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    // Next turn (the Class back at level 2, so no new requirement), no block is required.
    let class = g
        .permanents(0)
        .find(|&x| g.def_of(x).name == "Fighter Class")
        .unwrap();
    g.objects[class.0 as usize].class_level = 2;
    let elves = ready(&mut g, 0, "Llanowar Elves");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    attack_with(&mut g, 0, &[elves]);
    to_blocks(&mut g, 1);
    assert!(g.legal_actions().contains(&Action::FinishBlocks));
}

// ---- The Aetherspark ----

#[test]
fn the_aetherspark_cant_be_attacked_while_attached() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let spark = walker(&mut g, 1, "The Aetherspark", 4);
    let theirs = ready(&mut g, 1, "Llanowar Elves");
    attach(&mut g, spark, theirs);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(g.legal_actions().contains(&Action::Attack(bears)));
    assert!(!g
        .legal_actions()
        .contains(&Action::AttackPlaneswalker(bears, spark)));
    let mut h = table();
    let bears = ready(&mut h, 0, "Grizzly Bears");
    let spark = walker(&mut h, 1, "The Aetherspark", 4);
    advance(&mut h, |g| g.pending == Pending::DeclareAttackers(0));
    assert!(
        h.legal_actions()
            .contains(&Action::AttackPlaneswalker(bears, spark)),
        "unattached"
    );
    act(&mut h, Action::AttackPlaneswalker(bears, spark));
    act(&mut h, Action::FinishAttacks);
    advance(&mut h, |g| g.step == Step::Main2);
    assert_eq!(h.obj(spark).loyalty, 2);
}

#[test]
fn the_aetherspark_plus_one_attaches_and_adds_a_counter() {
    let mut g = table();
    let spark = walker(&mut g, 0, "The Aetherspark", 4);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Loyalty(spark, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(spark).loyalty, 5);
    assert_eq!(g.obj(spark).attached_to, Some((bears, g.obj(bears).zcc)));
    assert_eq!((g.power(bears), g.toughness(bears)), (3, 3));
    // Up to one: no target, just the loyalty.
    let mut h = table();
    let spark = walker(&mut h, 0, "The Aetherspark", 4);
    ready(&mut h, 0, "Grizzly Bears");
    act(&mut h, Action::Loyalty(spark, 0));
    act(&mut h, Action::No);
    resolve_all(&mut h, &[]);
    assert_eq!(h.obj(spark).loyalty, 5);
    assert_eq!(h.obj(spark).attached_to, None);
}

#[test]
fn the_aetherspark_gains_loyalty_from_combat_damage_on_your_turn_only() {
    let mut g = table();
    let spark = walker(&mut g, 0, "The Aetherspark", 4);
    let bears = ready(&mut g, 0, "Grizzly Bears");
    attach(&mut g, spark, bears);
    attack_with(&mut g, 0, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(g.obj(spark).loyalty, 6, "2 combat damage: 2 loyalty counters");
    // On the opponent's turn, blocking: no counters.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    g.objects[bears.0 as usize].tapped = false;
    let elves = ready(&mut g, 1, "Llanowar Elves");
    attack_with(&mut g, 1, &[elves]);
    to_blocks(&mut g, 0);
    act(
        &mut g,
        Action::Block {
            blocker: bears,
            attacker: elves,
        },
    );
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        g.obj(elves).zone,
        Zone::Graveyard,
        "the bears dealt combat damage"
    );
    assert_eq!(g.obj(spark).loyalty, 6, "not during your turn");
    // Unattached, its creature's damage gives nothing.
    let mut h = table();
    let spark = walker(&mut h, 0, "The Aetherspark", 4);
    let bears = ready(&mut h, 0, "Grizzly Bears");
    attack_with(&mut h, 0, &[bears]);
    advance(&mut h, |g| g.step == Step::Main2);
    assert_eq!(h.obj(spark).loyalty, 4);
}

#[test]
fn the_aetherspark_minus_five_draws_two() {
    let mut g = table();
    let spark = walker(&mut g, 0, "The Aetherspark", 6);
    let n = g.players[0].hand.len();
    act(&mut g, Action::Loyalty(spark, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), n + 2);
    assert_eq!(g.obj(spark).loyalty, 1);
}

#[test]
fn the_aetherspark_minus_ten_adds_ten_mana_of_one_color() {
    let mut g = table();
    let spark = walker(&mut g, 0, "The Aetherspark", 10);
    assert!(g.legal_actions().contains(&Action::Loyalty(spark, 2)));
    act(&mut g, Action::Loyalty(spark, 2));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::PassPriority);
    assert!(matches!(decision(&g), Decision::ManaOfOneColor { n: 10, .. }));
    act(&mut g, Action::Mode(3)); // red
    assert_eq!(g.players[0].pool.len(), 10);
    assert_eq!(g.obj(spark).zone, Zone::Graveyard, "0 loyalty");
    let mut h = table();
    let spark = walker(&mut h, 0, "The Aetherspark", 9);
    assert!(
        !h.legal_actions().contains(&Action::Loyalty(spark, 2)),
        "needs 10"
    );
}
