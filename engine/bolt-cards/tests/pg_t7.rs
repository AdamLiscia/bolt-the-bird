//! Lane T (scripts/pg_t7.rs): Patient Zero's poison half, and the rules pieces under it: poison
//! counters (CR 122.1f) and the ten-counter loss (CR 704.5c), infect (CR 702.90), toxic printed and
//! granted (CR 702.164), corrupted, "whenever you proliferate" (CR 701.27) and hybrid Phyrexian
//! mana (CR 107.4g).
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, play, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// A Commander game on the CMD pool (99 Plains each), Bello vs. Ms. Bumbleflower, at player 0's first
/// main phase on turn 3, with 5 of each basic for both players.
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
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Battlefield)
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// Player `p`'s turn `turn`: to their declare-attackers step, attacks with `attackers`.
fn attack_on(g: &mut Game, turn: u32, p: usize, attackers: &[ObjId]) {
    g.start_turn(turn, p);
    advance(g, |g| g.pending == Pending::DeclareAttackers(p));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

/// To the end of combat: no blocks, passing priority; anything else is answered from `answers`.
fn finish_combat(g: &mut Game, answers: &[Action]) {
    let mut answers = answers.iter();
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => *answers
                .next()
                .unwrap_or_else(|| panic!("no answer for {:?}", g.legal_actions())),
        };
        act(g, a);
    }
    assert!(answers.next().is_none(), "unused answers");
}

/// Proliferate choosing only the opponent (player 1): `Mode(1)`, then done.
const PROLIFERATE_OPPONENT: [Action; 2] = [Action::Mode(1), Action::Yes];

#[test]
fn every_lane_t_card_is_supported() {
    for &name in bolt_cards::scripts::PG_T7_SCRIPTED {
        supported(name);
    }
}

// ---- The rules pieces ----

#[test]
fn ten_poison_counters_lose_the_game() {
    let mut g = table();
    g.players[1].poison = 9;
    let c = hand(&mut g, 0, "Prologue to Phyresis");
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[1].poison, 10);
    assert!(g.players[1].lost, "CR 704.5c");
    assert!(!g.players[0].lost);
}

#[test]
fn infect_damage_is_minus_counters_on_creatures_and_poison_on_players() {
    let mut g = table();
    let agent = put(&mut g, 0, "Blighted Agent");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let bite = hand(&mut g, 0, "Infectious Bite");
    play(&mut g, bite, false, &[obj(agent), obj(bears)], &[]);
    assert_eq!(g.obj(bears).counters, -1, "one -1/-1 counter (CR 702.90c)");
    assert_eq!(g.obj(bears).damage, 0, "no damage marked");
    assert_eq!((g.power(bears), g.toughness(bears)), (1, 1));
    assert_eq!(g.players[1].poison, 1, "Infectious Bite's own counter");
    // To a player: poison counters, not life loss (CR 702.90b).
    attack_on(&mut g, 5, 0, &[agent]);
    finish_combat(&mut g, &[]);
    assert_eq!(g.players[1].poison, 2);
    assert_eq!(g.players[1].life, 40);
}

#[test]
fn granted_toxic_adds_to_printed_toxic_and_ends_with_the_turn() {
    let mut g = table();
    let skrelv = put(&mut g, 0, "Skrelv, Defector Mite");
    let contaminator = put(&mut g, 0, "Bloated Contaminator");
    assert_eq!(g.toxic_of(contaminator), 1);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    act(&mut g, Action::Activate(skrelv, 0));
    // Lane EC: {W/P} paid with mana.
    resolve_all(
        &mut g,
        &[
            Action::Target(obj(contaminator)),
            Action::Amount(0),
            Action::Mode(2),
        ],
    );
    assert_eq!(g.toxic_of(contaminator), 2, "toxic 1 printed + toxic 1 granted");
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.toxic_of(contaminator), 1, "until end of turn");
}

#[test]
fn hybrid_phyrexian_pip_is_paid_with_mana_or_two_life_and_compleated_counts_it() {
    let mut g = table();
    let ajani = hand(&mut g, 0, "Ajani, Sleeper Agent");
    assert_eq!(g.def_of(ajani).cost.mana_value(), 4);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Cast(ajani)) && legal.contains(&Action::CastAlternative(ajani)));
    act(&mut g, Action::CastAlternative(ajani));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 38, "2 life for {{G/W/P}}");
    assert_eq!(g.obj(ajani).loyalty, 2, "compleated: two fewer loyalty counters");
    let untapped = g
        .permanents(0)
        .filter(|&x| g.def_of(x).types.land && !g.obj(x).tapped)
        .count();
    assert_eq!(untapped, 22, "{{1}}{{G}}{{W}}: three lands");

    let mut g = table();
    let ajani = hand(&mut g, 0, "Ajani, Sleeper Agent");
    act(&mut g, Action::Cast(ajani));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[0].life, 40);
    assert_eq!(g.obj(ajani).loyalty, 4, "paid with mana: all of them");
}

// ---- The cards ----

#[test]
fn ajani_sleeper_agent_reveals_distributes_and_his_emblem_poisons() {
    let mut g = table();
    let ajani = put(&mut g, 0, "Ajani, Sleeper Agent");
    g.objects[ajani.0 as usize].loyalty = 10;
    // +1: a planeswalker card on top goes to hand.
    let top = g.add_card(0, cid("Ajani, Sleeper Agent"), Zone::Library);
    act(&mut g, Action::Loyalty(ajani, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(top).zone, Zone::Hand);
    // A land: you may put it on the bottom (`No`).
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    act(&mut g, Action::Loyalty(ajani, 0));
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.players[0].library.first(), Some(&land), "on the bottom");
    // -3: two counters on one creature, one on another; both gain vigilance.
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let lions = put(&mut g, 0, "Savannah Lions");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Loyalty(ajani, 1));
    act(&mut g, Action::Target(obj(lions)));
    act(&mut g, Action::Target(obj(bears)));
    act(&mut g, Action::No); // no third target
    act(&mut g, Action::Amount(2));
    resolve_all(&mut g, &[]);
    assert_eq!((g.obj(lions).counters, g.obj(bears).counters), (2, 1));
    assert!(g.keywords(lions).has(Keywords::VIGILANCE) && g.keywords(bears).has(Keywords::VIGILANCE));
    // -6: the emblem; a creature spell gives the target opponent two poison counters.
    g.start_turn(9, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    act(&mut g, Action::Loyalty(ajani, 2));
    resolve_all(&mut g, &[]);
    assert_eq!(g.emblems.len(), 1);
    let elves = hand(&mut g, 0, "Llanowar Elves");
    play(&mut g, elves, false, &[], &[Action::Target(Target::Player(1))]);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn blighted_agent_cant_be_blocked_and_poisons() {
    let mut g = table();
    let agent = put(&mut g, 0, "Blighted Agent");
    let bears = put(&mut g, 1, "Grizzly Bears");
    attack_on(&mut g, 5, 0, &[agent]);
    advance(&mut g, |g| {
        g.pending == Pending::DeclareBlockers(1) || g.step == Step::Main2
    });
    if g.pending == Pending::DeclareBlockers(1) {
        assert!(!g.legal_actions().contains(&Action::Block {
            blocker: bears,
            attacker: agent
        }));
    }
    finish_combat(&mut g, &[]);
    assert_eq!((g.players[1].poison, g.players[1].life), (1, 40));
}

#[test]
fn bloated_contaminator_is_toxic_and_proliferates_on_combat_damage() {
    let mut g = table();
    let c = put(&mut g, 0, "Bloated Contaminator");
    attack_on(&mut g, 5, 0, &[c]);
    finish_combat(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].life, 36);
    assert_eq!(g.players[1].poison, 2, "toxic 1, then proliferate");
}

#[test]
fn cankerbloom_sacrifices_for_one_mode() {
    let mut g = table();
    let bloom = put(&mut g, 0, "Cankerbloom");
    let signet = put(&mut g, 1, "Arcane Signet");
    act(&mut g, Action::Activate(bloom, 0));
    resolve_all(&mut g, &[Action::Target(obj(signet))]);
    assert_eq!(g.obj(signet).zone, Zone::Graveyard);
    assert_eq!(g.obj(bloom).zone, Zone::Graveyard, "sacrificed");
    // The enchantment mode can't target an artifact; proliferate.
    let bloom = put(&mut g, 0, "Cankerbloom");
    let prison = put(&mut g, 1, "Ghostly Prison");
    act(&mut g, Action::Activate(bloom, 1));
    resolve_all(&mut g, &[Action::Target(obj(prison))]);
    assert_eq!(g.obj(prison).zone, Zone::Graveyard);
    let bloom = put(&mut g, 0, "Cankerbloom");
    g.players[1].poison = 1;
    act(&mut g, Action::Activate(bloom, 2));
    resolve_all(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn contaminant_grafter_proliferates_once_per_combat_and_is_corrupted_at_end_step() {
    let mut g = table();
    let grafter = put(&mut g, 0, "Contaminant Grafter");
    let lions = put(&mut g, 0, "Savannah Lions");
    attack_on(&mut g, 5, 0, &[grafter, lions]);
    // Toxic 1 from the Grafter: 1, then one proliferate for both creatures: 2.
    finish_combat(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 2);
    // Two poison counters: not corrupted, no trigger at the end step.
    let cards = g.players[0].hand.len();
    advance(&mut g, |g| g.step == Step::End);
    assert!(g.items.is_empty() && g.triggered.is_empty());
    assert_eq!(g.players[0].hand.len(), cards);
    // Three: draw, then may put a land from hand onto the battlefield.
    g.players[1].poison = 3;
    g.start_turn(7, 0);
    advance(&mut g, |g| g.step == Step::Main2);
    let forest = hand(&mut g, 0, "Forest");
    let cards = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Pick(forest));
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), cards, "one drawn, the Forest put down");
}

#[test]
fn ezuri_pays_to_proliferate_twice_and_draws_each_time() {
    let mut g = table();
    g.players[1].poison = 1;
    let ezuri = hand(&mut g, 0, "Ezuri, Stalker of Spheres");
    let cards = g.players[0].hand.len();
    let mut answers = vec![Action::Yes];
    answers.extend(PROLIFERATE_OPPONENT);
    answers.extend(PROLIFERATE_OPPONENT);
    play(&mut g, ezuri, false, &[], &answers);
    assert_eq!(g.players[1].poison, 3);
    assert_eq!(
        g.players[0].hand.len(),
        cards - 1 + 2,
        "a card for each proliferate"
    );
    // Declined: no proliferate, no card.
    let mut g = table();
    let ezuri = hand(&mut g, 0, "Ezuri, Stalker of Spheres");
    let cards = g.players[0].hand.len();
    play(&mut g, ezuri, false, &[], &[Action::No]);
    assert_eq!(g.players[0].hand.len(), cards - 1);
}

#[test]
fn ichor_rats_poisons_each_player() {
    let mut g = table();
    let rats = hand(&mut g, 0, "Ichor Rats");
    play(&mut g, rats, false, &[], &[]);
    assert_eq!((g.players[0].poison, g.players[1].poison), (1, 1));
}

#[test]
fn infectious_bite_bites_and_poisons() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let bite = hand(&mut g, 0, "Infectious Bite");
    play(&mut g, bite, false, &[obj(lions), obj(elves)], &[]);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard, "2 damage");
    assert_eq!(g.obj(lions).damage, 0, "one-sided");
    assert_eq!(g.players[1].poison, 1);
}

#[test]
fn infectious_inquiry_draws_two_costs_two_life_and_poisons() {
    let mut g = table();
    let c = hand(&mut g, 0, "Infectious Inquiry");
    let cards = g.players[0].hand.len();
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), cards - 1 + 2);
    assert_eq!(g.players[0].life, 38);
    assert_eq!(g.players[1].poison, 1);
}

#[test]
fn metastatic_evangel_proliferates_for_another_nontoken_creature() {
    let mut g = table();
    put(&mut g, 0, "Metastatic Evangel");
    g.players[1].poison = 1;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn norns_decree_poisons_attackers_and_rewards_attacking_the_poisoned() {
    let mut g = table();
    put(&mut g, 0, "Norn's Decree");
    let mine = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let theirs2 = put(&mut g, 1, "Savannah Lions");
    // I attack an unpoisoned opponent: no card.
    attack_on(&mut g, 5, 0, &[mine]);
    let cards = g.players[0].hand.len();
    finish_combat(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), cards);
    // Their two creatures hit me: one poison counter for them, once.
    attack_on(&mut g, 6, 1, &[theirs, theirs2]);
    finish_combat(&mut g, &[]);
    assert_eq!(g.players[1].poison, 1);
    // Now they're poisoned: my attack draws me a card.
    attack_on(&mut g, 7, 0, &[mine]);
    let cards = g.players[0].hand.len();
    finish_combat(&mut g, &[]);
    assert_eq!(g.players[0].hand.len(), cards + 1);
    // And when I'm poisoned, their attack draws them one.
    g.players[0].poison = 1;
    attack_on(&mut g, 8, 1, &[theirs]);
    let cards = g.players[1].hand.len();
    finish_combat(&mut g, &[]);
    assert_eq!(g.players[1].hand.len(), cards + 1);
}

#[test]
fn phyresis_outbreak_shrinks_by_their_poison() {
    let mut g = table();
    g.players[1].poison = 1;
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let lions = put(&mut g, 0, "Savannah Lions");
    let c = hand(&mut g, 0, "Phyresis Outbreak");
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[1].poison, 2);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "-2/-2");
    assert_eq!((g.power(angel), g.toughness(angel)), (2, 2));
    assert_eq!(g.power(lions), 2, "only theirs");
}

#[test]
fn phyrexian_swarmlord_makes_an_infect_insect_per_poison_counter() {
    let mut g = table();
    put(&mut g, 0, "Phyrexian Swarmlord");
    g.players[1].poison = 3;
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let insects = tokens(&g, 0, "Phyrexian Insect");
    assert_eq!(insects.len(), 3);
    assert!(g.def_of(insects[0]).infect);
    assert_eq!((g.power(insects[0]), g.toughness(insects[0])), (1, 1));
    assert_eq!(g.colors_of(insects[0]), [false, false, false, false, true]);
}

#[test]
fn plague_stinger_flies_and_poisons() {
    let mut g = table();
    let s = put(&mut g, 0, "Plague Stinger");
    assert!(g.keywords(s).has(Keywords::FLYING));
    attack_on(&mut g, 5, 0, &[s]);
    finish_combat(&mut g, &[]);
    assert_eq!((g.players[1].poison, g.players[1].life), (1, 40));
}

#[test]
fn prologue_to_phyresis_poisons_and_draws() {
    let mut g = table();
    let c = hand(&mut g, 0, "Prologue to Phyresis");
    let cards = g.players[0].hand.len();
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[1].poison, 1);
    assert_eq!(g.players[0].hand.len(), cards);
}

#[test]
fn skithiryx_gains_haste_and_regenerates() {
    let mut g = table();
    let s = put(&mut g, 0, "Skithiryx, the Blight Dragon");
    assert!(g.keywords(s).has(Keywords::FLYING));
    act(&mut g, Action::Activate(s, 0));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(s).has(Keywords::HASTE));
    act(&mut g, Action::Activate(s, 1));
    resolve_all(&mut g, &[]);
    assert!(g.obj(s).regen_shields.1 > 0, "a shield");
}

#[test]
fn skrelvs_hive_makes_mites_and_corrupted_gives_toxic_creatures_lifelink() {
    let mut g = table();
    put(&mut g, 0, "Skrelv's Hive");
    let lions = put(&mut g, 0, "Savannah Lions");
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.players[0].life, 39);
    let mites = tokens(&g, 0, "Phyrexian Mite");
    assert_eq!(mites.len(), 1);
    let mite = mites[0];
    assert!(g.types_of(mite).artifact && g.def_of(mite).cant_block);
    assert_eq!(g.toxic_of(mite), 1);
    assert_eq!(g.colors_of(mite), [false; 5]);
    g.players[1].poison = 2;
    assert!(!g.keywords(mite).has(Keywords::LIFELINK), "not corrupted yet");
    g.players[1].poison = 3;
    assert!(g.keywords(mite).has(Keywords::LIFELINK));
    assert!(!g.keywords(lions).has(Keywords::LIFELINK), "no toxic");
}

#[test]
fn skrelv_cant_block_and_grants_toxic_hexproof_and_evasion_from_a_color() {
    let mut g = table();
    let skrelv = put(&mut g, 0, "Skrelv, Defector Mite");
    let lions = put(&mut g, 0, "Savannah Lions");
    let merchant = put(&mut g, 1, "Gray Merchant of Asphodel"); // black
    let bears = put(&mut g, 1, "Grizzly Bears"); // green
    assert!(g.def_of(skrelv).cant_block);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    let legal_targets = {
        act(&mut g, Action::Activate(skrelv, 0));
        g.legal_actions()
    };
    assert!(
        !legal_targets.contains(&Action::Target(obj(skrelv))),
        "another creature"
    );
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[Action::Amount(0), Action::Mode(2)]); // {W/P} with mana (lane EC); black
    assert_eq!(g.toxic_of(lions), 1);
    assert!(
        g.protection_grants.iter().all(|e| e.0 != lions),
        "hexproof, not protection"
    );
    assert!(g.hexproof_from_colors_eot.iter().any(|e| e.0 == lions && e.3[2]));
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    act(&mut g, Action::Attack(lions));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| g.pending == Pending::DeclareBlockers(1));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Block {
            blocker: merchant,
            attacker: lions
        }),
        "black can't block it"
    );
    assert!(legal.contains(&Action::Block {
        blocker: bears,
        attacker: lions
    }));
    finish_combat(&mut g, &[]);
    assert_eq!((g.players[1].life, g.players[1].poison), (38, 1), "toxic 1");
}

#[test]
fn venerated_rotpriest_poisons_when_your_creature_is_targeted_by_a_spell() {
    let mut g = table();
    put(&mut g, 0, "Venerated Rotpriest");
    let lions = put(&mut g, 0, "Savannah Lions");
    let growth = hand(&mut g, 0, "Giant Growth");
    play(
        &mut g,
        growth,
        false,
        &[obj(lions)],
        &[Action::Target(Target::Player(1))],
    );
    assert_eq!(g.players[1].poison, 1);
    // An opponent's spell counts too.
    g.start_turn(6, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    let shock = hand(&mut g, 1, "Lightning Bolt");
    act(&mut g, Action::Cast(shock));
    act(&mut g, Action::Target(obj(lions)));
    resolve_all(&mut g, &[Action::Target(Target::Player(1))]);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn viral_drake_proliferates() {
    let mut g = table();
    let drake = put(&mut g, 0, "Viral Drake");
    assert!(g.keywords(drake).has(Keywords::FLYING));
    g.players[1].poison = 2;
    act(&mut g, Action::Activate(drake, 0));
    resolve_all(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 3);
}

#[test]
fn viridian_corrupter_destroys_an_artifact() {
    let mut g = table();
    let signet = put(&mut g, 1, "Arcane Signet");
    let c = hand(&mut g, 0, "Viridian Corrupter");
    play(&mut g, c, false, &[], &[Action::Target(obj(signet))]);
    assert_eq!(g.obj(signet).zone, Zone::Graveyard);
    assert!(g.def_of(c).infect);
}

#[test]
fn voidwing_hybrid_returns_to_hand_when_you_proliferate() {
    let mut g = table();
    let hybrid = g.add_card(0, cid("Voidwing Hybrid"), Zone::Graveyard);
    let drake = put(&mut g, 0, "Viral Drake");
    // Nothing has counters: still a proliferate.
    act(&mut g, Action::Activate(drake, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(hybrid).zone, Zone::Hand);
    // An opponent's proliferate doesn't bring it back.
    let mut g = table();
    let hybrid = g.add_card(0, cid("Voidwing Hybrid"), Zone::Graveyard);
    let drake = put(&mut g, 1, "Viral Drake");
    g.start_turn(6, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    act(&mut g, Action::Activate(drake, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(hybrid).zone, Zone::Graveyard);
}

#[test]
fn vraskas_fall_makes_them_sacrifice_and_poisons() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let lions = put(&mut g, 1, "Savannah Lions");
    let c = hand(&mut g, 0, "Vraska's Fall");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| g.pending == Pending::Decide(1));
    assert!(g.legal_actions().contains(&Action::Pick(bears)), "their choice");
    act(&mut g, Action::Pick(lions));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(lions).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.players[1].poison, 1);
}

// ---- Lane S's half (proliferate), taken over 2026-12-01 ----

/// Passes to an empty stack, answering every proliferate with "the opponent" and any other
/// decision with its first legal answer.
fn resolve_proliferating_opponent(g: &mut Game) {
    while !g.items.is_empty() || matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_)) {
        let a = match (&g.pending, &g.decision) {
            (Pending::Decide(_), Some(bolt_core::Decision::Proliferate { players, .. })) => {
                if players[1] {
                    Action::Yes
                } else {
                    Action::Mode(1)
                }
            }
            (Pending::ChooseTarget(_) | Pending::Decide(_), _) => g.legal_actions()[0],
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

#[test]
fn vorinclex_doubles_your_counters_and_halves_theirs() {
    let mut g = table();
    put(&mut g, 0, "Vorinclex, Monstrous Raider");
    // Poison counters you give: doubled.
    let c = hand(&mut g, 0, "Prologue to Phyresis");
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[1].poison, 2);
    // Proliferate: two more of each kind.
    let plan = hand(&mut g, 0, "Contentious Plan");
    play(&mut g, plan, false, &[], &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 4);
    // +1/+1 counters, and a planeswalker's loyalty as it enters and from a plus ability.
    let lions = put(&mut g, 0, "Savannah Lions");
    let ajani = hand(&mut g, 0, "Ajani, Sleeper Agent");
    play(&mut g, ajani, false, &[], &[]);
    assert_eq!(g.obj(ajani).loyalty, 8);
    act(&mut g, Action::Loyalty(ajani, 1)); // -3: not a counter put on
    act(&mut g, Action::Target(obj(lions)));
    act(&mut g, Action::No);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ajani).loyalty, 5);
    assert_eq!(g.obj(lions).counters, 6, "three +1/+1 counters, doubled");
    // An opponent's Vorinclex halves what you'd put, rounded down.
    let mut g = table();
    put(&mut g, 1, "Vorinclex, Monstrous Raider");
    let c = hand(&mut g, 0, "Prologue to Phyresis");
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[1].poison, 0, "half of one, rounded down");
    let c = hand(&mut g, 0, "Ichor Rats");
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[0].poison, 0);
}

#[test]
fn vorinclex_doubles_toxic_and_infect_poison() {
    let mut g = table();
    put(&mut g, 0, "Vorinclex, Monstrous Raider");
    let stinger = put(&mut g, 0, "Plague Stinger");
    let observer = put(&mut g, 0, "Tainted Observer");
    attack_on(&mut g, 5, 0, &[stinger, observer]);
    finish_combat(&mut g, &[]);
    assert_eq!(g.players[1].poison, 4, "infect 1 and toxic 1, each doubled");
}

#[test]
fn astral_cornucopia_enters_with_x_charge_counters_and_taps_for_that_much() {
    let mut g = table();
    let c = hand(&mut g, 0, "Astral Cornucopia");
    act(&mut g, Action::CastX(c, 2));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(c).kind_counters, 2);
    let from_it = g.mana_sources(0).iter().filter(|e| e.0 == c).count();
    assert_eq!(from_it, 2, "one mana per charge counter");
}

#[test]
fn contagion_engine_shrinks_a_players_creatures_and_proliferates_twice() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let elves = put(&mut g, 1, "Llanowar Elves");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let e = hand(&mut g, 0, "Contagion Engine");
    play(&mut g, e, false, &[], &[Action::Target(Target::Player(1))]);
    assert_eq!(g.obj(bears).counters, -1);
    assert_eq!(g.obj(elves).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).counters, 0, "only theirs");
    g.players[1].poison = 1;
    act(&mut g, Action::Activate(e, 0));
    let mut answers = PROLIFERATE_OPPONENT.to_vec();
    answers.extend(PROLIFERATE_OPPONENT);
    resolve_all(&mut g, &answers);
    assert_eq!(g.players[1].poison, 3);
}

#[test]
fn contentious_plan_proliferates_and_draws() {
    let mut g = table();
    g.players[1].poison = 2;
    let c = hand(&mut g, 0, "Contentious Plan");
    let cards = g.players[0].hand.len();
    play(&mut g, c, false, &[], &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 3);
    assert_eq!(g.players[0].hand.len(), cards);
}

#[test]
fn dreamtide_whale_vanishes_and_proliferates_on_a_second_spell() {
    let mut g = table();
    let whale = hand(&mut g, 0, "Dreamtide Whale");
    play(&mut g, whale, false, &[], &[]);
    assert_eq!(g.obj(whale).time_counters, 2, "vanishing 2");
    let a = hand(&mut g, 0, "Prologue to Phyresis");
    // The second spell this turn (the Whale was the first): its trigger resolves first; only the
    // Whale has counters, and nothing is chosen.
    play(&mut g, a, false, &[], &[Action::Yes]);
    assert_eq!(
        g.players[1].poison, 1,
        "the trigger resolved first, with nothing to proliferate"
    );
    let b = hand(&mut g, 0, "Prologue to Phyresis");
    play(&mut g, b, false, &[], &[]);
    assert_eq!(g.players[1].poison, 2, "a third spell: no trigger");
    // Next turn's upkeep removes a time counter.
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.obj(whale).time_counters, 1);
}

#[test]
fn evolution_sage_proliferates_on_landfall() {
    let mut g = table();
    put(&mut g, 0, "Evolution Sage");
    g.players[1].poison = 1;
    let f = hand(&mut g, 0, "Forest");
    act(&mut g, Action::PlayLand(f));
    resolve_all(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn experimental_augury_looks_at_three_and_proliferates() {
    let mut g = table();
    g.players[1].poison = 1;
    let c = hand(&mut g, 0, "Experimental Augury");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::Cast(c));
    resolve_proliferating_opponent(&mut g);
    assert_eq!(g.players[0].hand.len(), cards, "one card kept");
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn flux_channeler_proliferates_on_noncreature_spells() {
    let mut g = table();
    put(&mut g, 0, "Flux Channeler");
    g.players[1].poison = 1;
    let c = hand(&mut g, 0, "Prologue to Phyresis");
    play(&mut g, c, false, &[], &PROLIFERATE_OPPONENT);
    assert_eq!(
        g.players[1].poison, 3,
        "proliferate, then the spell's own counter"
    );
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(g.players[1].poison, 3, "a creature spell doesn't");
}

#[test]
fn radstorm_copies_for_storm() {
    let mut g = table();
    g.players[1].poison = 1;
    let first = hand(&mut g, 0, "Prologue to Phyresis");
    play(&mut g, first, false, &[], &[]);
    let r = hand(&mut g, 0, "Radstorm");
    act(&mut g, Action::Cast(r));
    resolve_proliferating_opponent(&mut g);
    assert_eq!(
        g.players[1].poison, 4,
        "1 + Prologue's 1 + the copy's and the original's proliferate"
    );
}

#[test]
fn sword_of_truth_and_justice_pumps_protects_and_grows_then_proliferates() {
    let mut g = table();
    let lions = put(&mut g, 0, "Savannah Lions");
    let other = put(&mut g, 0, "Grizzly Bears");
    let sword = put(&mut g, 0, "Sword of Truth and Justice");
    g.players[1].poison = 1;
    act(&mut g, Action::Activate(sword, 0));
    resolve_all(&mut g, &[Action::Target(obj(lions))]);
    assert_eq!((g.power(lions), g.toughness(lions)), (4, 3));
    let theirs = put(&mut g, 1, "Savannah Lions"); // white
    attack_on(&mut g, 5, 0, &[lions]);
    advance(&mut g, |g| {
        g.pending == Pending::DeclareBlockers(1) || g.step == Step::CombatDamage || g.step == Step::Main2
    });
    if g.pending == Pending::DeclareBlockers(1) {
        assert!(
            !g.legal_actions().contains(&Action::Block {
                blocker: theirs,
                attacker: lions
            }),
            "protection from white"
        );
    }
    let mut asked = Vec::new();
    while g.step != Step::Main2 {
        let a = match (&g.pending, &g.decision) {
            (Pending::DeclareBlockers(_), _) => Action::FinishBlocks,
            (Pending::Decide(_), Some(d)) => {
                asked.push(format!("{d:?}"));
                match d {
                    bolt_core::Decision::DistributeCounters { .. } => Action::Pick(other),
                    bolt_core::Decision::Proliferate { players, .. } if !players[1] => Action::Mode(1),
                    _ => Action::Yes,
                }
            }
            _ => Action::PassPriority,
        };
        act(&mut g, a);
    }
    assert_eq!(g.players[1].life, 36, "{asked:?}");
    assert_eq!(
        g.obj(other).counters,
        1,
        "a +1/+1 counter on a creature you control: {asked:?}"
    );
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn tainted_observer_pays_two_to_proliferate_when_another_creature_enters() {
    let mut g = table();
    let o = put(&mut g, 0, "Tainted Observer");
    assert_eq!(g.toxic_of(o), 1);
    g.players[1].poison = 1;
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let mut answers = vec![Action::Yes];
    answers.extend(PROLIFERATE_OPPONENT);
    play(&mut g, bears, false, &[], &answers);
    assert_eq!(g.players[1].poison, 2);
    let elves = hand(&mut g, 0, "Llanowar Elves");
    play(&mut g, elves, false, &[], &[Action::No]);
    assert_eq!(g.players[1].poison, 2, "declined");
}

#[test]
fn tezzerets_gambit_draws_two_then_proliferates_with_life_for_its_phyrexian_pip() {
    let mut g = table();
    g.players[1].poison = 1;
    let c = hand(&mut g, 0, "Tezzeret's Gambit");
    let cards = g.players[0].hand.len();
    act(&mut g, Action::CastAlternative(c));
    resolve_all(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.players[0].life, 38);
    assert_eq!(g.players[0].hand.len(), cards - 1 + 2);
    assert_eq!(g.players[1].poison, 2);
}

#[test]
fn thrummingbird_proliferates_on_combat_damage() {
    let mut g = table();
    let bird = put(&mut g, 0, "Thrummingbird");
    g.players[1].poison = 1;
    attack_on(&mut g, 5, 0, &[bird]);
    finish_combat(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!((g.players[1].poison, g.players[1].life), (2, 39));
}

#[test]
fn unnatural_restoration_returns_a_permanent_card_and_proliferates() {
    let mut g = table();
    g.players[1].poison = 1;
    let dead = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let spell_card = g.add_card(0, cid("Prologue to Phyresis"), Zone::Graveyard);
    let c = hand(&mut g, 0, "Unnatural Restoration");
    act(&mut g, Action::Cast(c));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(spell_card))),
        "a permanent card"
    );
    act(&mut g, Action::Target(obj(dead)));
    resolve_all(&mut g, &PROLIFERATE_OPPONENT);
    assert_eq!(g.obj(dead).zone, Zone::Hand);
    assert_eq!(g.players[1].poison, 2);
}

// ---- Round 8: Heliod, God of the Sun (Kenrith's sideboard) and The Mimeoplasm, lane T's half ----

/// Player 0's main phase 1 on turn `turn`.
fn main_of(g: &mut Game, turn: u32) {
    g.start_turn(turn, 0);
    advance(g, |g| g.step == Step::Main1 && g.pending == Pending::Priority(0));
}

#[test]
fn heliod_god_of_the_sun_needs_devotion_grants_vigilance_and_makes_clerics() {
    let mut g = table();
    let heliod = put(&mut g, 0, "Heliod, God of the Sun");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(heliod).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.types_of(heliod).creature, "devotion to white 1");
    put(&mut g, 0, "Indomitable Ancients");
    assert!(!g.types_of(heliod).creature, "devotion 3");
    put(&mut g, 0, "Indomitable Ancients");
    assert!(g.types_of(heliod).creature, "devotion 5");
    assert_eq!((g.power(heliod), g.toughness(heliod)), (5, 6));
    assert!(
        g.keywords(bears).has(Keywords::VIGILANCE),
        "other creatures you control"
    );
    assert!(!g.keywords(heliod).has(Keywords::VIGILANCE), "not Heliod itself");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));

    act(&mut g, Action::Activate(heliod, 0));
    resolve_all(&mut g, &[]);
    let cleric = tokens(&g, 0, "Cleric");
    assert_eq!(cleric.len(), 1);
    let c = cleric[0];
    assert_eq!((g.power(c), g.toughness(c)), (2, 1));
    let d = g.def_of(c);
    assert!(d.types.creature && d.types.enchantment);
    assert_eq!(d.colors, [true, false, false, false, false]);
    assert!(d.subtypes.iter().any(|s| s == "Cleric"));
    assert!(g.keywords(c).has(Keywords::VIGILANCE));
    assert_eq!(g.obj(c).def, set("CMD").unwrap().oracle.len() + 154, "token 154");
}

#[test]
fn formidable_speaker_may_discard_to_tutor_a_creature_and_untaps_another_permanent() {
    let mut g = table();
    let target = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    g.players[0].library.rotate_right(1); // not the top card
    let junk = hand(&mut g, 0, "Plains");
    let s = hand(&mut g, 0, "Formidable Speaker");
    act(&mut g, Action::Cast(s));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    act(&mut g, Action::Discard(junk));
    assert!(g.legal_actions().iter().all(|a| *a != Action::Pick(junk)));
    resolve_all(&mut g, &[Action::Pick(target)]);
    assert_eq!(g.obj(junk).zone, Zone::Graveyard);
    assert_eq!(g.obj(target).zone, Zone::Hand);

    // Declining: no discard, no search.
    let s2 = hand(&mut g, 0, "Formidable Speaker");
    let keep = hand(&mut g, 0, "Island");
    play(&mut g, s2, false, &[], &[Action::No]);
    assert_eq!(g.obj(keep).zone, Zone::Hand);

    // {1}, {T}: untap another target permanent.
    main_of(&mut g, 5);
    let land = g.permanents(0).find(|&x| g.def_of(x).name == "Forest").unwrap();
    g.objects[land.0 as usize].tapped = true;
    act(&mut g, Action::Activate(s, 0));
    resolve_all(&mut g, &[Action::Target(obj(land))]);
    assert!(g.obj(s).tapped);
    assert!(!g.obj(land).tapped);
}

#[test]
fn six_mills_three_on_attack_and_may_take_a_land() {
    let mut g = table();
    let six = put(&mut g, 0, "Six");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
    assert!(g.keywords(six).has(Keywords::REACH));
    attack_on(&mut g, 5, 0, &[six]);
    // The draw step drew `lions`; the top three are now `forest`, `bears` and a Plains.
    assert_eq!(g.obj(lions).zone, Zone::Hand);
    assert!(
        !g.legal_actions().contains(&Action::Pick(bears)),
        "a land card only"
    );
    finish_combat(&mut g, &[Action::Pick(forest)]);
    assert_eq!(g.obj(forest).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.players[0].graveyard.len(), 2);

    // Or none.
    let mut g = table();
    let six = put(&mut g, 0, "Six");
    attack_on(&mut g, 5, 0, &[six]);
    finish_combat(&mut g, &[Action::No]);
    assert_eq!(g.players[0].graveyard.len(), 3);
}

#[test]
fn six_gives_nonland_permanent_cards_in_your_graveyard_retrace_during_your_turn() {
    let mut g = table();
    let six = put(&mut g, 0, "Six");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let land_card = g.add_card(0, cid("Forest"), Zone::Graveyard);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    let theirs = g.add_card(1, cid("Grizzly Bears"), Zone::Graveyard);
    let land = hand(&mut g, 0, "Mountain");
    let spell = hand(&mut g, 0, "Savannah Lions");
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::CastWith(bears, land)));
    assert!(
        !legal.contains(&Action::CastWith(bears, spell)),
        "discard a land card"
    );
    for c in [land_card, bolt, theirs] {
        assert!(
            !legal
                .iter()
                .any(|a| matches!(a, Action::CastWith(x, _) if *x == c)),
            "{c:?}"
        );
    }
    act(&mut g, Action::CastWith(bears, land));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(land).zone, Zone::Graveyard, "discarded");

    // Not during an opponent's turn (a flash creature, so timing isn't what stops it).
    let mut g = table();
    put(&mut g, 0, "Six");
    let flash = g.add_card(0, cid("Spectral Sailor"), Zone::Graveyard);
    hand(&mut g, 0, "Island");
    assert!(g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::CastWith(x, _) if *x == flash)));
    g.start_turn(4, 1);
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.pending == Pending::Priority(1)
    });
    act(&mut g, Action::PassPriority);
    if g.pending == Pending::Priority(0) {
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::CastWith(x, _) if *x == flash)));
    }
    // Without Six, nothing.
    let mut g = table();
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    hand(&mut g, 0, "Forest");
    assert!(!g
        .legal_actions()
        .iter()
        .any(|a| matches!(a, Action::CastWith(x, _) if *x == bears)));
    let _ = six;
}

#[test]
fn the_ancient_one_descends_eight_and_mills_by_the_discarded_cards_mana_value() {
    let mut g = table();
    let one = put(&mut g, 0, "The Ancient One");
    let graveyard: Vec<ObjId> = Vec::new();
    g.start_turn(5, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    keep_only(&mut g, &graveyard);
    assert!(
        !g.legal_actions().contains(&Action::Attack(one)),
        "no permanent cards in the graveyard"
    );
    let mut g = table();
    let one = put(&mut g, 0, "The Ancient One");
    let mut graveyard: Vec<ObjId> = (0..7)
        .map(|_| g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard))
        .collect();
    graveyard.push(g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard)); // not a permanent card
    g.start_turn(5, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    keep_only(&mut g, &graveyard);
    assert!(!g.legal_actions().contains(&Action::Attack(one)), "seven");
    let mut g = table();
    let one = put(&mut g, 0, "The Ancient One");
    let graveyard: Vec<ObjId> = (0..8)
        .map(|_| g.add_card(0, cid("Forest"), Zone::Graveyard))
        .collect();
    g.start_turn(5, 0);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(0));
    keep_only(&mut g, &graveyard);
    assert!(g.legal_actions().contains(&Action::Attack(one)), "eight");

    // Nor block.
    let mut g = table();
    let one = put(&mut g, 0, "The Ancient One");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(6, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    keep_only(&mut g, &[]);
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    let block = Action::Block {
        blocker: one,
        attacker: bears,
    };
    assert!(
        !matches!(g.pending, Pending::DeclareBlockers(0)) || !g.legal_actions().contains(&block),
        "seven or fewer: no block"
    );
    // With eight, it blocks.
    let mut g = table();
    let one = put(&mut g, 0, "The Ancient One");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.start_turn(6, 1);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(1));
    let graveyard: Vec<ObjId> = (0..8)
        .map(|_| g.add_card(0, cid("Forest"), Zone::Graveyard))
        .collect();
    keep_only(&mut g, &graveyard);
    act(&mut g, Action::Attack(bears));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareBlockers(0)));
    assert!(g.legal_actions().contains(&Action::Block {
        blocker: one,
        attacker: bears
    }));

    // {2}{U}{B}: draw, discard; the target player mills the discarded card's mana value.
    let mut g = table();
    let one = put(&mut g, 0, "The Ancient One");
    let ancients = g.add_card(0, cid("Indomitable Ancients"), Zone::Library); // mana value 4
    let before = g.players[1].graveyard.len();
    act(&mut g, Action::Activate(one, 0));
    resolve_all(
        &mut g,
        &[Action::Discard(ancients), Action::Target(Target::Player(1))],
    );
    assert_eq!(g.obj(ancients).zone, Zone::Graveyard);
    assert_eq!(g.players[1].graveyard.len(), before + 4);
    // A land: mana value 0, nothing milled (the trigger still targets).
    let land = g.add_card(0, cid("Forest"), Zone::Library);
    act(&mut g, Action::Activate(one, 0));
    resolve_all(
        &mut g,
        &[Action::Discard(land), Action::Target(Target::Player(1))],
    );
    assert_eq!(g.players[1].graveyard.len(), before + 4);
}

/// Player 0's graveyard holds exactly `cards` (the opening hand's cleanup discards are moved out).
fn keep_only(g: &mut Game, cards: &[ObjId]) {
    for c in g.players[0].graveyard.clone() {
        if !cards.contains(&c) {
            g.players[0].graveyard.retain(|&x| x != c);
            g.objects[c.0 as usize].zone = Zone::Exile;
        }
    }
}

#[test]
fn angel_of_suffering_turns_damage_to_you_into_milling_twice_as_many() {
    let mut g = table();
    put(&mut g, 0, "Angel of Suffering");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let library = g.players[0].library.len();
    play(&mut g, bolt, false, &[Target::Player(0)], &[]);
    assert_eq!(g.players[0].life, 40, "prevented");
    assert_eq!(g.players[0].library.len(), library - 6, "twice 3");
    // The opponent isn't protected.
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[Target::Player(1)], &[]);
    assert_eq!(g.players[1].life, 37);
}

#[test]
fn champion_of_wits_may_draw_its_power_then_discards_two_and_eternalizes() {
    let mut g = table();
    let c = hand(&mut g, 0, "Champion of Wits");
    act(&mut g, Action::Cast(c));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    let before = g.players[0].hand.len();
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].hand.len(), before + 2, "power 2");
    let (a, b) = (g.players[0].hand[0], g.players[0].hand[1]);
    resolve_all(&mut g, &[Action::Discard(a), Action::Discard(b)]);
    assert_eq!(g.players[0].hand.len(), before);
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    // Declined: nothing.
    let c2 = hand(&mut g, 0, "Champion of Wits");
    let before = g.players[0].hand.len();
    play(&mut g, c2, false, &[], &[Action::No]);
    assert_eq!(g.players[0].hand.len(), before - 1);

    // Eternalize {5}{U}{U}, as a sorcery: a 4/4 black Zombie token copy, and it draws four.
    let mut g = table();
    let dead = g.add_card(0, cid("Champion of Wits"), Zone::Graveyard);
    act(&mut g, Action::Activate(dead, 0));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    assert_eq!(g.obj(dead).zone, Zone::Exile);
    let before = g.players[0].hand.len();
    act(&mut g, Action::Yes);
    assert_eq!(g.players[0].hand.len(), before + 4, "the token's power");
    let (a, b) = (g.players[0].hand[0], g.players[0].hand[1]);
    resolve_all(&mut g, &[Action::Discard(a), Action::Discard(b)]);
    let token = tokens(&g, 0, "Champion of Wits")[0];
    assert_eq!((g.power(token), g.toughness(token)), (4, 4));
    assert_eq!(g.colors_of(token), [false, false, true, false, false]);
    assert!(g.has_subtype(token, "Zombie"));
}

#[test]
fn colossal_skyturtle_channels_for_regrowth_or_a_bounce() {
    let mut g = table();
    let turtle = hand(&mut g, 0, "Colossal Skyturtle");
    let card = g.add_card(0, cid("Lightning Bolt"), Zone::Graveyard);
    act(&mut g, Action::Activate(turtle, 0));
    resolve_all(&mut g, &[Action::Target(obj(card))]);
    assert_eq!(g.obj(turtle).zone, Zone::Graveyard, "discarded");
    assert_eq!(g.obj(card).zone, Zone::Hand);

    let turtle = hand(&mut g, 0, "Colossal Skyturtle");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(turtle, 1));
    resolve_all(&mut g, &[Action::Target(obj(bears))]);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(bears).owner, 1);

    let t = put(&mut g, 0, "Colossal Skyturtle");
    assert!(g.keywords(t).has(Keywords::FLYING));
    assert_eq!(g.def_of(t).ward, bolt_core::ManaCost::parse("{2}"));
}

#[test]
fn dreamborn_muse_mills_each_upkeeping_player_by_their_hand() {
    let mut g = table();
    put(&mut g, 0, "Dreamborn Muse");
    for _ in 0..3 {
        hand(&mut g, 1, "Island");
    }
    let (h, gy) = (g.players[1].hand.len(), g.players[1].graveyard.len());
    assert!(h >= 3);
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Main1);
    assert_eq!(g.players[1].graveyard.len(), gy + h, "their hand size");
    // Your own upkeep too.
    let (h, gy) = (g.players[0].hand.len(), g.players[0].graveyard.len());
    let mut g2 = g.clone();
    g2.start_turn(5, 0);
    advance(&mut g2, |g| g.step == Step::Main1);
    assert!(g2.players[0].graveyard.len() >= gy + h.min(7));
}

#[test]
fn likeness_looter_loots_and_becomes_a_copy_with_flying_and_the_ability() {
    let mut g = table();
    let looter = put(&mut g, 0, "Likeness Looter");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard);
    let ancients = g.add_card(0, cid("Indomitable Ancients"), Zone::Graveyard);
    main_of(&mut g, 5);
    // {T}: draw, then discard.
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(looter, 0));
    let drawn_then = |g: &Game| g.players[0].hand[0];
    let pick = drawn_then(&g);
    resolve_all(&mut g, &[Action::Discard(pick)]);
    assert_eq!(g.players[0].hand.len(), before);
    // {X}: X must be the card's mana value.
    let x = |x| Action::ActivateX {
        id: looter,
        n: 1,
        victim: None,
        x,
    };
    act(&mut g, x(2));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(ancients))),
        "mana value 4"
    );
    resolve_all(&mut g, &[Action::Target(obj(bears))]);
    assert_eq!(g.def_of(looter).name, "Grizzly Bears");
    assert!(g.keywords(looter).has(Keywords::FLYING), "except it has flying");
    assert_eq!((g.power(looter), g.toughness(looter)), (2, 2));
    // ... and this ability (the loot is gone): copy the Ancients next.
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Activate(looter, 0)));
    let again = legal
        .iter()
        .copied()
        .find(|a| matches!(a, Action::ActivateX { id, x: 4, .. } if *id == looter))
        .expect("the kept ability");
    act(&mut g, again);
    resolve_all(&mut g, &[Action::Target(obj(ancients))]);
    assert_eq!(g.def_of(looter).name, "Indomitable Ancients");
    assert!(g.keywords(looter).has(Keywords::FLYING));
}

#[test]
fn nuclear_fallout_shrinks_twice_x_and_gives_rad_counters_that_mill() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let ancients = put(&mut g, 0, "Indomitable Ancients");
    let fallout = hand(&mut g, 0, "Nuclear Fallout");
    act(&mut g, Action::CastX(fallout, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "2/2 gets -2/-2");
    assert_eq!((g.power(ancients), g.toughness(ancients)), (0, 8));
    assert_eq!(g.t8.rad[0].0, 1);
    assert_eq!(g.t8.rad[1].0, 1);
    // Player 1's precombat main: mill 1; a nonland card costs a life and the counter.
    g.start_turn(4, 1);
    advance(&mut g, |g| g.step == Step::Upkeep || g.step == Step::Draw);
    let spell = g.add_card(1, cid("Lightning Bolt"), Zone::Library);
    let gy = g.players[1].graveyard.len();
    let life = g.players[1].life;
    advance(&mut g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    assert!(g.obj(spell).zone == Zone::Graveyard || g.obj(spell).zone == Zone::Hand);
    if g.obj(spell).zone == Zone::Hand {
        // The draw step drew it: the rad mill took the next card, a Plains.
        assert_eq!((g.players[1].life, g.t8.rad[1].0), (life, 1));
    } else {
        assert_eq!((g.players[1].life, g.t8.rad[1].0), (life - 1, 0));
    }
    assert_eq!(g.players[1].graveyard.len(), gy + 1);
}

#[test]
fn nuclear_fallout_rad_mill_of_a_land_keeps_the_counter() {
    let mut g = table();
    let fallout = hand(&mut g, 0, "Nuclear Fallout");
    act(&mut g, Action::CastX(fallout, 2));
    resolve_all(&mut g, &[]);
    g.start_turn(5, 0);
    advance(&mut g, |g| g.step == Step::Draw);
    advance(&mut g, |g| g.step == Step::Main1);
    let life = g.players[0].life;
    let top: Vec<ObjId> = g.players[0].library.iter().rev().take(2).copied().collect();
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library); // on top: milled first
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert_eq!(g.obj(top[0]).zone, Zone::Graveyard, "a Plains");
    assert_eq!(g.players[0].life, life - 1, "one nonland card");
    assert_eq!(g.t8.rad[0].0, 1, "one counter removed");
}

#[test]
fn smugglers_surprise_mills_and_takes_puts_creatures_and_protects_the_big_ones() {
    // + {2}: mill four, up to two creature and/or land cards from among them to hand.
    let mut g = table();
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let forest = g.add_card(0, cid("Forest"), Zone::Library);
    let old = g.add_card(0, cid("Grizzly Bears"), Zone::Graveyard); // not milled: can't be taken
    let ss = hand(&mut g, 0, "Smuggler's Surprise");
    act(&mut g, Action::CastModal(ss, 0));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
    let legal = g.legal_actions();
    assert!(!legal.contains(&Action::Pick(old)) && !legal.contains(&Action::Pick(bolt)));
    assert!(legal.contains(&Action::No));
    resolve_all(&mut g, &[Action::Pick(bears), Action::Pick(forest)]);
    assert_eq!((g.obj(bears).zone, g.obj(forest).zone), (Zone::Hand, Zone::Hand));
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert!(g.t8.to_hand_only.is_none());

    // + {4}{G} and + {1}: two creatures from hand, then the big ones gain hexproof and indestructible.
    let mut g = table();
    let a = hand(&mut g, 0, "Indomitable Ancients");
    let b = hand(&mut g, 0, "Grizzly Bears");
    let ss = hand(&mut g, 0, "Smuggler's Surprise");
    act(&mut g, Action::CastModal(ss, 5));
    resolve_all(&mut g, &[Action::Pick(a), Action::Pick(b)]);
    assert_eq!(
        (g.obj(a).zone, g.obj(b).zone),
        (Zone::Battlefield, Zone::Battlefield)
    );
    // The Ancients are power 2: neither is big enough.
    assert!(!g.keywords(a).has(Keywords::HEXPROOF));
    let big = put(&mut g, 0, "Colossal Skyturtle");
    let ss = hand(&mut g, 0, "Smuggler's Surprise");
    act(&mut g, Action::CastModal(ss, 2));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(big).has(Keywords::HEXPROOF) && g.keywords(big).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(b).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn ukkima_is_unblockable_and_hits_and_drains_by_its_power_when_it_leaves() {
    let mut g = table();
    let u = hand(&mut g, 0, "Ukkima, Stalking Shadow");
    play(&mut g, u, false, &[], &[Action::No]); // Partner with: may search for Cazur
    assert!(g.keywords(u).has(Keywords::UNBLOCKABLE));
    let turtle = hand(&mut g, 0, "Colossal Skyturtle");
    act(&mut g, Action::Activate(turtle, 1));
    resolve_all(
        &mut g,
        &[Action::Target(obj(u)), Action::Target(Target::Player(1))],
    );
    assert_eq!(g.obj(u).zone, Zone::Hand);
    assert_eq!(g.players[1].life, 38);
    assert_eq!(g.players[0].life, 42);
}

/// 12-03 (practice game g_30e15a46c0bb): poison never showed in the game log. Every poison counter
/// is now an `Event::PoisonGained`; infect combat damage to a player is poison and no life loss,
/// toxic combat damage is both.
#[test]
fn infect_combat_damage_is_poison_only_and_toxic_is_life_loss_and_poison_both_logged() {
    use bolt_core::Event;
    // finish_combat, keeping the events `act` returns.
    let combat = |g: &mut Game, answers: &[Action]| -> Vec<Event> {
        let mut answers = answers.iter();
        let mut ev = Vec::new();
        while g.step != Step::Main2 {
            let a = match g.pending {
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                Pending::Priority(_) => Action::PassPriority,
                _ => *answers.next().expect("an answer"),
            };
            ev.extend(act(g, a));
        }
        ev
    };
    let poison_events = |ev: &[Event]| -> Vec<(usize, i32, Option<ObjId>)> {
        ev.iter()
            .filter_map(|e| match *e {
                Event::PoisonGained {
                    player,
                    amount,
                    source,
                } => Some((player, amount, source)),
                _ => None,
            })
            .collect()
    };
    let lost = |ev: &[Event]| -> i32 {
        ev.iter()
            .map(|e| match *e {
                Event::LifeLost { player: 1, amount } => amount,
                _ => 0,
            })
            .sum()
    };
    // Infect: 1 poison, no life lost, no LifeLost event.
    let mut g = table();
    let agent = put(&mut g, 0, "Blighted Agent");
    attack_on(&mut g, 5, 0, &[agent]);
    let ev = combat(&mut g, &[]);
    assert_eq!((g.players[1].life, g.players[1].poison), (40, 1), "CR 702.90b");
    assert_eq!(lost(&ev), 0);
    assert_eq!(poison_events(&ev), vec![(1, 1, Some(agent))]);
    // Toxic 1 on a 1-power creature: 1 life lost and 1 poison, both logged.
    let mut g = table();
    let priest = put(&mut g, 0, "Venerated Rotpriest");
    attack_on(&mut g, 5, 0, &[priest]);
    let ev = combat(&mut g, &[]);
    assert_eq!((g.players[1].life, g.players[1].poison), (39, 1), "CR 702.164c");
    assert_eq!(lost(&ev), 1);
    assert_eq!(poison_events(&ev), vec![(1, 1, Some(priest))]);
    // Proliferate is logged too: toxic 1, then one more from Bloated Contaminator's trigger.
    let mut g = table();
    let c = put(&mut g, 0, "Bloated Contaminator");
    attack_on(&mut g, 5, 0, &[c]);
    let ev = combat(&mut g, &PROLIFERATE_OPPONENT);
    let got = poison_events(&ev);
    assert_eq!(got.iter().map(|x| x.1).sum::<i32>(), g.players[1].poison);
    assert_eq!(got.len(), 2, "{got:?}");
}
