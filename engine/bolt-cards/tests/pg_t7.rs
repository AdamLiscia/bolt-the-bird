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
    resolve_all(&mut g, &[Action::Target(obj(contaminator)), Action::Mode(2)]);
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
    resolve_all(&mut g, &[Action::Mode(2)]); // black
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
