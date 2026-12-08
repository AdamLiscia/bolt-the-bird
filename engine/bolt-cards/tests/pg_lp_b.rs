//! Mac lane B: DonSpider's Sythis (NL 2293), Y'shtola (NL 1367) and Baylen (NL 427) cards, with
//! the engine pieces in game/lp_b.rs. One behaviour test (or more) per card.
#![allow(dead_code, unused_imports)]

mod common;

use bolt_cards::set;
use bolt_core::{Action, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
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

/// Puts a creature onto the battlefield that has been there since before this turn (no summoning
/// sickness).
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

/// Adds a card on top of `p`'s library.
fn library(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&c| g.def_of(c).token && g.def_of(c).name == name)
        .collect()
}

/// Every legal action that uses `id` (casting, activating or tapping it for mana).
fn uses(g: &Game, id: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| match *a {
            Action::Activate(x, _) | Action::ActivateWith(x, _, _) | Action::TapForMana(x, _) => x == id,
            Action::ActivateX { .. } => format!("{a:?}").contains(&format!("{id:?}")),
            _ => false,
        })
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

/// Goes to player 0's declare attackers step and attacks with `attackers`.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

#[test]
fn every_lane_lp_b_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_B_SCRIPTED {
        supported(name);
    }
}

// ---- Bilbo's Gambit ----

#[test]
fn bilbos_gambit_returns_target_spell_to_its_owners_hand() {
    let mut g = table();
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    let gambit = hand(&mut g, 0, "Bilbo's Gambit");
    act(&mut g, Action::Cast(gambit));
    act(&mut g, Action::Target(obj(opt)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(opt).zone, Zone::Hand, "back to its owner's hand");
    assert_eq!(g.obj(gambit).zone, Zone::Graveyard);
    assert!(tokens(&g, 1, "Treasure").is_empty(), "no gift promised");
    assert!(
        g.legal_actions().contains(&Action::Cast(opt)),
        "spells can still be cast"
    );
}

#[test]
fn bilbos_gambit_with_the_gift_gives_a_treasure_and_stops_all_spells_this_turn() {
    let mut g = table();
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    let gambit = hand(&mut g, 0, "Bilbo's Gambit");
    act(&mut g, Action::CastKicked(gambit));
    act(&mut g, Action::Target(obj(opt)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(opt).zone, Zone::Hand);
    assert_eq!(
        tokens(&g, 1, "Treasure").len(),
        1,
        "the opponent gets the Treasure"
    );
    assert!(
        !g.legal_actions().contains(&Action::Cast(opt)),
        "you can't cast spells"
    );
    assert_eq!(g.no_more_spells_turn[..2], [g.turn; 2], "nor can your opponent");
}

// ---- Bruna, the Fading Light ----

#[test]
fn bruna_returns_an_angel_or_human_creature_card_as_it_is_cast() {
    let mut g = table();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let priest = graveyard(&mut g, 0, "Thalia, Guardian of Thraben"); // a Human
    let bruna = hand(&mut g, 0, "Bruna, the Fading Light");
    act(&mut g, Action::Cast(bruna));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(bears))),
        "a Bear isn't an Angel or Human"
    );
    resolve_all(&mut g, &[Action::Target(obj(priest)), Action::Yes]);
    assert_eq!(g.obj(priest).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(bruna).zone, Zone::Battlefield);
    assert!(g.keywords(bruna).has(Keywords::FLYING) && g.keywords(bruna).has(Keywords::VIGILANCE));
}

// ---- Champions from Beyond ----

#[test]
fn champions_from_beyond_makes_x_heroes() {
    let mut g = table();
    let c = hand(&mut g, 0, "Champions from Beyond");
    act(&mut g, Action::CastX(c, 3));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Hero").len(), 3);
}

#[test]
fn champions_from_beyond_light_party_scries_two_and_draws_with_four_attackers() {
    let mut g = table();
    put(&mut g, 0, "Champions from Beyond");
    let attackers: Vec<ObjId> = (0..4).map(|_| ready(&mut g, 0, "Grizzly Bears")).collect();
    let before = g.players[0].hand.len();
    attack(&mut g, &attackers);
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.players[0].hand.len(), before + 1, "drew a card");
    for &a in &attackers {
        assert_eq!(g.power(a), 2, "no full party with four");
    }
}

#[test]
fn champions_from_beyond_full_party_pumps_eight_attackers() {
    let mut g = table();
    put(&mut g, 0, "Champions from Beyond");
    let attackers: Vec<ObjId> = (0..8).map(|_| ready(&mut g, 0, "Grizzly Bears")).collect();
    let home = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &attackers);
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    for &a in &attackers {
        assert_eq!((g.power(a), g.toughness(a)), (6, 6), "those creatures get +4/+4");
    }
    assert_eq!(g.power(home), 2, "not the one that stayed home");
}

// ---- Containment Priest ----

#[test]
fn containment_priest_exiles_a_reanimated_creature() {
    let mut g = table();
    put(&mut g, 0, "Containment Priest");
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let reanimate = hand(&mut g, 0, "Reanimate");
    play(&mut g, reanimate, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Exile, "it wasn't cast: exiled instead");
}

#[test]
fn containment_priest_exiles_a_flickered_creature_but_not_a_cast_one_or_a_token() {
    let mut g = table();
    put(&mut g, 0, "Containment Priest");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let ephemerate = hand(&mut g, 0, "Ephemerate");
    play(&mut g, ephemerate, false, &[obj(elves)], &[]);
    assert_eq!(g.obj(elves).zone, Zone::Exile, "blinked: it stays exiled");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield, "a cast creature enters");
    let c = hand(&mut g, 0, "Champions from Beyond");
    act(&mut g, Action::CastX(c, 2));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Hero").len(), 2, "tokens enter");
}

#[test]
fn without_containment_priest_a_reanimated_creature_enters() {
    let mut g = table();
    let bears = graveyard(&mut g, 1, "Grizzly Bears");
    let reanimate = hand(&mut g, 0, "Reanimate");
    play(&mut g, reanimate, false, &[obj(bears)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
}

// ---- Gauntlets of Light ----

#[test]
fn gauntlets_of_light_deals_combat_damage_by_toughness_and_untaps() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let gauntlets = hand(&mut g, 0, "Gauntlets of Light");
    play(&mut g, gauntlets, false, &[obj(bears)], &[]);
    assert_eq!((g.power(bears), g.toughness(bears)), (2, 4));
    let life = g.players[1].life;
    attack(&mut g, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        g.players[1].life,
        life - 4,
        "combat damage equal to its toughness"
    );
    assert!(g.obj(bears).tapped);
    act(&mut g, Action::Activate(gauntlets, 0));
    resolve_all(&mut g, &[]);
    assert!(!g.obj(bears).tapped, "{{2}}{{W}}: Untap this creature.");
}

// ---- Linvala, Keeper of Silence ----

#[test]
fn linvala_stops_the_opponents_creatures_abilities_but_not_yours() {
    let mut g = table();
    let elves = ready(&mut g, 0, "Llanowar Elves");
    let mage = ready(&mut g, 0, "The Destined Black Mage");
    ready(&mut g, 0, "Grizzly Bears");
    assert!(!uses(&g, mage).is_empty(), "the Mage's ability can be activated");
    assert!(mana_sources(&g, 0).contains(&elves), "the Elves tap for mana");
    let linvala = put(&mut g, 1, "Linvala, Keeper of Silence");
    assert!(
        uses(&g, mage).is_empty(),
        "an opponent's Linvala stops your creature's abilities"
    );
    assert!(!mana_sources(&g, 0).contains(&elves), "mana abilities too");
    g.objects[linvala.0 as usize].controller = 0;
    assert!(!uses(&g, mage).is_empty(), "your own Linvala doesn't stop yours");
    assert!(mana_sources(&g, 0).contains(&elves));
}

fn mana_sources(g: &Game, p: usize) -> Vec<ObjId> {
    g.mana_sources(p).into_iter().map(|(x, _)| x).collect()
}

// ---- Seal of Cleansing ----

#[test]
fn seal_of_cleansing_sacrifices_to_destroy_an_artifact() {
    let mut g = table();
    let seal = put(&mut g, 0, "Seal of Cleansing");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(seal, 0));
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(seal).zone, Zone::Graveyard);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

// ---- Brainsurge ----

#[test]
fn brainsurge_draws_four_and_puts_two_back() {
    let mut g = table();
    for _ in 0..4 {
        library(&mut g, 0, "Opt");
    }
    let before_hand = g.players[0].hand.len();
    let before_lib = g.players[0].library.len();
    let b = hand(&mut g, 0, "Brainsurge");
    act(&mut g, Action::Cast(b));
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.players[0].hand.len(), before_hand + 4 - 2);
    assert_eq!(g.players[0].library.len(), before_lib - 4 + 2);
}

// ---- Read the Bones ----

#[test]
fn read_the_bones_scries_draws_two_and_loses_two_life() {
    let mut g = table();
    let before_hand = g.players[0].hand.len();
    let life = g.players[0].life;
    let r = hand(&mut g, 0, "Read the Bones");
    act(&mut g, Action::Cast(r));
    advance(&mut g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
    assert_eq!(g.players[0].hand.len(), before_hand + 2);
    assert_eq!(g.players[0].life, life - 2);
}

/// The CMD definition index of the token named `name`.
fn token_def(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .defs
        .iter()
        .position(|d| d.token && d.name == name)
        .unwrap_or_else(|| panic!("no {name} token"))
}

/// Puts a token of `name` onto the battlefield for `p`, there since before this turn.
fn put_token(g: &mut Game, p: usize, name: &str) -> ObjId {
    let t = g.add_card(p, token_def(name), Zone::Battlefield);
    g.objects[t.0 as usize].since_turn = 0;
    t
}

/// Passes priority until the stack is empty, answering anything else with its first legal
/// answer.
fn settle(g: &mut Game) {
    advance(g, |g| {
        g.items.is_empty() && matches!(g.pending, Pending::Priority(_))
    });
}

// ---- Black Mage's Rod ----

#[test]
fn black_mages_rod_job_select_equips_a_hero_wizard_that_pings_on_noncreature_spells() {
    let mut g = table();
    let rod = hand(&mut g, 0, "Black Mage's Rod");
    play(&mut g, rod, false, &[], &[]);
    let heroes = tokens(&g, 0, "Hero");
    assert_eq!(heroes.len(), 1, "job select makes a Hero");
    let hero = heroes[0];
    assert_eq!(
        g.obj(rod).attached_to,
        Some((hero, g.obj(hero).zcc)),
        "and attaches to it"
    );
    assert_eq!((g.power(hero), g.toughness(hero)), (2, 1), "+1/+0");
    assert!(g.has_subtype(hero, "Wizard"), "a Wizard in addition");
    assert!(g.has_subtype(hero, "Hero"));
    let life = g.players[1].life;
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(
        g.players[1].life,
        life - 1,
        "the equipped creature deals 1 to each opponent"
    );
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(g.players[1].life, life - 1, "not for a creature spell");
}

// ---- Chrome Host Seedshark ----

#[test]
fn chrome_host_seedshark_incubates_the_spells_mana_value() {
    let mut g = table();
    put(&mut g, 0, "Chrome Host Seedshark");
    let bones = hand(&mut g, 0, "Read the Bones");
    act(&mut g, Action::Cast(bones));
    settle(&mut g);
    let inc = tokens(&g, 0, "Incubator");
    assert_eq!(inc.len(), 1);
    let inc = inc[0];
    assert_eq!(g.obj(inc).counters, 3, "X is Read the Bones's mana value");
    assert!(!g.types_of(inc).creature, "an Incubator isn't a creature yet");
    act(&mut g, Action::Activate(inc, 0));
    settle(&mut g);
    assert!(
        g.types_of(inc).creature && g.types_of(inc).artifact,
        "a Phyrexian artifact creature"
    );
    assert!(g.has_subtype(inc, "Phyrexian"));
    assert_eq!(
        (g.power(inc), g.toughness(inc)),
        (3, 3),
        "0/0 with three +1/+1 counters"
    );
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(
        tokens(&g, 0, "Incubator").len(),
        0,
        "no incubate for a creature spell"
    );
}

// ---- Circle of Power ----

#[test]
fn circle_of_power_draws_makes_a_wizard_and_pumps_wizards() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let before = g.players[0].hand.len();
    let life = g.players[0].life;
    let c = hand(&mut g, 0, "Circle of Power");
    play(&mut g, c, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), before + 2);
    assert_eq!(g.players[0].life, life - 2);
    let w = tokens(&g, 0, "Wizard");
    assert_eq!(w.len(), 1);
    let w = w[0];
    assert_eq!(g.colors_of(w), [false, false, true, false, false], "black");
    assert_eq!((g.power(w), g.toughness(w)), (1, 1), "0/1 and +1/+0");
    assert!(g.keywords(w).has(Keywords::LIFELINK));
    assert_eq!(g.power(bears), 2, "not a Wizard");
    assert!(!g.keywords(bears).has(Keywords::LIFELINK));
}

// ---- Cornered by Black Mages ----

#[test]
fn cornered_by_black_mages_makes_the_opponent_sacrifice_and_its_wizard_pings() {
    let mut g = table();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Cornered by Black Mages");
    play(&mut g, c, false, &[Target::Player(1)], &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Wizard").len(), 1);
    let life = g.players[1].life;
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(g.players[1].life, life - 1, "the Wizard deals 1 to each opponent");
}

// ---- The Destined Black Mage ----

#[test]
fn the_destined_black_mage_pings_one_or_three_with_a_full_party() {
    let mut g = table();
    let mage = ready(&mut g, 0, "The Destined Black Mage");
    let life = g.players[1].life;
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(g.players[1].life, life - 1);
    put(&mut g, 0, "Containment Priest"); // Cleric
    put(&mut g, 0, "Merfolk Looter"); // Rogue
    put(&mut g, 0, "Elvish Warrior"); // Warrior; the Mage is the Wizard
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(g.players[1].life, life - 4, "a full party: 3 instead");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(mage, 0));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(mage))),
        "another target creature"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert!(g.keywords(bears).has(Keywords::DEATHTOUCH));
}

// ---- Transpose ----

#[test]
fn transpose_loots_loses_a_life_and_makes_a_wizard_from_hand_then_rebounds() {
    let mut g = table();
    library(&mut g, 0, "Opt");
    let life = g.players[0].life;
    let before = g.players[0].hand.len();
    let t = hand(&mut g, 0, "Transpose");
    act(&mut g, Action::Cast(t));
    settle(&mut g);
    assert_eq!(g.players[0].hand.len(), before, "drew one, discarded one");
    assert_eq!(g.players[0].graveyard.len(), 1);
    assert_eq!(g.players[0].life, life - 1);
    assert_eq!(tokens(&g, 0, "Wizard").len(), 1, "cast from hand: a Wizard");
    assert_eq!(g.obj(t).zone, Zone::Exile, "rebound");
}

// ---- Y'shtola Rhul ----

#[test]
fn yshtola_rhul_blinks_at_end_step_and_adds_one_more_end_step() {
    let mut g = table();
    put(&mut g, 0, "Y'shtola Rhul");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let zcc = g.obj(bears).zcc;
    let mut blinks = 0;
    while g.active == 0 {
        match g.pending {
            Pending::ChooseTarget(_) => {
                assert_eq!(g.step, Step::End);
                act(&mut g, Action::Target(obj(bears)));
                blinks += 1;
            }
            Pending::DeclareAttackers(_) => {
                act(&mut g, Action::FinishAttacks);
            }
            Pending::Priority(_) => {
                act(&mut g, Action::PassPriority);
            }
            _ => {
                let a = g.legal_actions()[0];
                act(&mut g, a);
            }
        }
    }
    assert_eq!(blinks, 2, "the first end step, then one additional end step");
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
    assert!(g.obj(bears).zcc > zcc, "it was exiled and returned");
}

// ---- Artifact Mutation ----

#[test]
fn artifact_mutation_destroys_an_artifact_and_makes_saprolings_for_its_mana_value() {
    let mut g = table();
    let stone = put(&mut g, 1, "Mind Stone");
    let m = hand(&mut g, 0, "Artifact Mutation");
    play(&mut g, m, false, &[obj(stone)], &[]);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Saproling").len(), 2, "Mind Stone's mana value");
}

// ---- Baylen, the Haymaker ----

#[test]
fn baylen_taps_tokens_to_draw_and_to_grow() {
    let mut g = table();
    let baylen = put(&mut g, 0, "Baylen, the Haymaker");
    let toks: Vec<ObjId> = (0..7).map(|_| put_token(&mut g, 0, "Food")).collect();
    let before = g.players[0].hand.len();
    act(&mut g, Action::ActivateWith(baylen, 1, toks[0]));
    resolve_all(&mut g, &[Action::Pick(toks[1]), Action::Pick(toks[2])]);
    assert_eq!(g.players[0].hand.len(), before + 1, "three tokens: draw");
    assert!(toks[..3].iter().all(|&t| g.obj(t).tapped));
    act(&mut g, Action::ActivateWith(baylen, 2, toks[3]));
    resolve_all(
        &mut g,
        &[
            Action::Pick(toks[4]),
            Action::Pick(toks[5]),
            Action::Pick(toks[6]),
        ],
    );
    assert_eq!(g.obj(baylen).counters, 3);
    assert!(g.keywords(baylen).has(Keywords::TRAMPLE));
    assert!(uses(&g, baylen).is_empty(), "no untapped tokens left");
}

#[test]
fn baylen_taps_two_tokens_for_mana() {
    let mut g = table();
    let baylen = put(&mut g, 0, "Baylen, the Haymaker");
    let a = put_token(&mut g, 0, "Food");
    let b = put_token(&mut g, 0, "Food");
    put(&mut g, 0, "Grizzly Bears"); // not a token
    assert!(uses(&g, baylen).contains(&Action::ActivateWith(baylen, 0, a)));
    assert!(
        !uses(&g, baylen)
            .iter()
            .any(|x| matches!(x, Action::ActivateWith(_, 1, _))),
        "three needed to draw"
    );
    let _ = b;
}

// ---- Farmer Cotton ----

#[test]
fn farmer_cotton_makes_x_halflings_and_x_food() {
    let mut g = table();
    let f = hand(&mut g, 0, "Farmer Cotton");
    act(&mut g, Action::CastX(f, 2));
    settle(&mut g);
    let halflings = tokens(&g, 0, "Halfling");
    assert_eq!(halflings.len(), 2);
    assert_eq!(g.colors_of(halflings[0]), [true, false, false, false, false]);
    assert_eq!(tokens(&g, 0, "Food").len(), 2);
}

// ---- Jolene, the Plunder Queen ----

#[test]
fn jolene_makes_treasures_when_you_attack_plus_one_and_eats_five() {
    let mut g = table();
    let jolene = put(&mut g, 0, "Jolene, the Plunder Queen");
    let bears = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[bears]);
    settle(&mut g);
    assert_eq!(
        tokens(&g, 0, "Treasure").len(),
        2,
        "a Treasure, plus an additional one"
    );
    for _ in 0..3 {
        put_token(&mut g, 0, "Treasure");
    }
    advance(&mut g, |g| {
        g.step == Step::Main2 && matches!(g.pending, Pending::Priority(0))
    });
    let t = tokens(&g, 0, "Treasure")[0];
    act(&mut g, Action::ActivateWith(jolene, 0, t));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 0, "five sacrificed");
    assert_eq!(g.obj(jolene).counters, 5);
}

// ---- Kher Keep ----

#[test]
fn kher_keep_makes_a_kobold() {
    let mut g = table();
    let keep = put(&mut g, 0, "Kher Keep");
    act(&mut g, Action::Activate(keep, 0));
    settle(&mut g);
    let k = tokens(&g, 0, "Kobolds of Kher Keep");
    assert_eq!(k.len(), 1);
    assert_eq!((g.power(k[0]), g.toughness(k[0])), (0, 1));
    assert_eq!(g.colors_of(k[0]), [false, false, false, true, false], "red");
    assert!(g.has_subtype(k[0], "Kobold"));
}

// ---- Springleaf Parade ----

#[test]
fn springleaf_parade_makes_changelings_and_creature_tokens_tap_for_any_color() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let hero = put_token(&mut g, 0, "Hero");
    assert!(!mana_sources(&g, 0).contains(&hero), "no mana ability yet");
    let p = hand(&mut g, 0, "Springleaf Parade");
    act(&mut g, Action::CastX(p, 2));
    settle(&mut g);
    let shapes = tokens(&g, 0, "Shapeshifter");
    assert_eq!(shapes.len(), 2);
    assert!(g.has_subtype(shapes[0], "Elf"), "changeling");
    let colors: Vec<[bool; 5]> = g
        .mana_sources(0)
        .into_iter()
        .filter(|&(x, _)| x == hero)
        .map(|(_, m)| m.colors)
        .collect();
    assert_eq!(
        colors,
        vec![[true; 5]],
        "a creature token taps for one mana of any color"
    );
    assert!(!mana_sources(&g, 0).contains(&shapes[0]), "summoning sick");
    assert!(
        !mana_sources(&g, 0).contains(&bears),
        "a nontoken creature doesn't"
    );
}

// ---- The Cabbage Merchant ----

#[test]
fn the_cabbage_merchant_makes_food_on_opponents_noncreature_spells_and_loses_it_to_combat_damage() {
    let mut g = table();
    put(&mut g, 1, "The Cabbage Merchant");
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    settle(&mut g);
    assert_eq!(
        tokens(&g, 1, "Food").len(),
        1,
        "an opponent cast a noncreature spell"
    );
    let bears = hand(&mut g, 0, "Grizzly Bears");
    play(&mut g, bears, false, &[], &[]);
    assert_eq!(tokens(&g, 1, "Food").len(), 1, "not for a creature spell");
    let attacker = ready(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[attacker]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(
        tokens(&g, 1, "Food").len(),
        0,
        "combat damage to it: sacrifice a Food"
    );
}

#[test]
fn the_cabbage_merchant_taps_two_foods_for_mana() {
    let mut g = table();
    let m = put(&mut g, 0, "The Cabbage Merchant");
    let a = put_token(&mut g, 0, "Food");
    assert!(uses(&g, m).is_empty(), "one Food isn't enough");
    let b = put_token(&mut g, 0, "Food");
    act(&mut g, Action::ActivateWith(m, 0, a));
    if matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::Pick(b));
    }
    assert!(g.obj(a).tapped && g.obj(b).tapped);
    assert_eq!(g.players[0].pool.len(), 1, "one mana of any color");
}

// ---- Wildfire Awakener ----

#[test]
fn wildfire_awakener_makes_x_elementals_that_ping_when_tapped() {
    let mut g = table();
    let w = hand(&mut g, 0, "Wildfire Awakener");
    act(&mut g, Action::CastX(w, 2));
    settle(&mut g);
    let els = tokens(&g, 0, "Elemental");
    assert_eq!(els.len(), 2);
    g.objects[els[0].0 as usize].since_turn = 0;
    let life = g.players[1].life;
    attack(&mut g, &[els[0]]);
    // The tapped trigger targets a player.
    while !(g.step == Step::Main2) {
        match g.pending {
            Pending::ChooseTarget(_) => {
                act(&mut g, Action::Target(Target::Player(1)));
            }
            _ => advance(&mut g, |g| {
                g.step == Step::Main2 || matches!(g.pending, Pending::ChooseTarget(_))
            }),
        }
    }
    assert_eq!(g.players[1].life, life - 2, "1 from the trigger, 1 combat damage");
}

// ---- Secret Arcade // Dusty Parlor ----

#[test]
fn secret_arcade_makes_your_nonland_permanents_and_permanent_spells_enchantments() {
    let mut g = table();
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let ring = put(&mut g, 0, "Sol Ring");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert!(!g.types_of(bears).enchantment);
    let room = hand(&mut g, 0, "Secret Arcade // Dusty Parlor");
    play(&mut g, room, false, &[], &[]);
    assert_eq!(g.obj(room).zone, Zone::Battlefield, "cast as its left door");
    assert!(
        g.types_of(bears).enchantment && g.types_of(bears).creature,
        "in addition"
    );
    assert!(g.types_of(ring).enchantment && g.types_of(ring).artifact);
    assert!(!g.types_of(theirs).enchantment, "only yours");
    let land = g.permanents(0).find(|&c| g.def_of(c).name == "Forest").unwrap();
    assert!(!g.types_of(land).enchantment, "nonland only");
    let elves = hand(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::Cast(elves));
    assert!(g.types_of(elves).enchantment, "a permanent spell you control");
    resolve_all(&mut g, &[]);
    let opt = hand(&mut g, 0, "Opt");
    act(&mut g, Action::Cast(opt));
    assert!(!g.types_of(opt).enchantment, "not an instant");
    settle(&mut g);
}

#[test]
fn dusty_parlor_counts_enchantment_spells_only_while_unlocked() {
    let mut g = table();
    for _ in 0..10 {
        put(&mut g, 0, "Plains");
    }
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let room = hand(&mut g, 0, "Secret Arcade // Dusty Parlor");
    act(&mut g, Action::CastOmen(room));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(room).zone, Zone::Battlefield, "cast as its right door");
    // Arcade locked: a creature spell isn't an enchantment spell, so Dusty Parlor doesn't trigger.
    let elves = hand(&mut g, 0, "Llanowar Elves");
    play(&mut g, elves, false, &[], &[]);
    assert_eq!(g.obj(bears).counters, 0);
    // An enchantment spell: counters equal to its mana value on up to one target creature.
    let seal = hand(&mut g, 0, "Seal of Cleansing");
    act(&mut g, Action::Cast(seal));
    resolve_all(&mut g, &[Action::Target(obj(bears))]);
    assert_eq!(g.obj(bears).counters, 2, "Seal of Cleansing's mana value");
    // Unlock Secret Arcade: now a creature spell is an enchantment spell too.
    act(&mut g, Action::Activate(room, bolt_core::ROOM_UNLOCK));
    resolve_all(&mut g, &[]);
    let more = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(more));
    resolve_all(&mut g, &[Action::Target(obj(bears))]);
    assert_eq!(
        g.obj(bears).counters,
        4,
        "Grizzly Bears, an enchantment spell, mana value 2"
    );
}

#[test]
fn secret_arcade_alone_doesnt_trigger_dusty_parlor() {
    let mut g = table();
    for _ in 0..10 {
        put(&mut g, 0, "Plains");
    }
    let bears = ready(&mut g, 0, "Grizzly Bears");
    let room = hand(&mut g, 0, "Secret Arcade // Dusty Parlor");
    play(&mut g, room, false, &[], &[]);
    let seal = hand(&mut g, 0, "Seal of Cleansing");
    play(&mut g, seal, false, &[], &[]);
    assert_eq!(g.obj(bears).counters, 0, "the right door is locked");
}

// ---- Season of the Burrow ----

/// Season of the Burrow's modes, one per multiset of {P} choices worth one to five: (rabbits,
/// exiles, returns) in the script's order.
fn season_mode(rabbits: u8, exiles: u8, returns: u8) -> u8 {
    let mut i = 0;
    for r in 0..=1u8 {
        for e in 0..=2u8 {
            for b in 0..=5u8 {
                let pips = b + 2 * e + 3 * r;
                if pips == 0 || pips > 5 {
                    continue;
                }
                if (b, e, r) == (rabbits, exiles, returns) {
                    return i;
                }
                i += 1;
            }
        }
    }
    panic!("not a mode");
}

#[test]
fn season_of_the_burrow_five_rabbits() {
    let mut g = table();
    let s = hand(&mut g, 0, "Season of the Burrow");
    act(&mut g, Action::CastModal(s, season_mode(5, 0, 0)));
    resolve_all(&mut g, &[]);
    assert_eq!(tokens(&g, 0, "Rabbit").len(), 5);
}

#[test]
fn season_of_the_burrow_exiles_twice_and_makes_a_rabbit() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let hand_before = g.players[1].hand.len();
    let s = hand(&mut g, 0, "Season of the Burrow");
    act(&mut g, Action::CastModal(s, season_mode(1, 2, 0)));
    act(&mut g, Action::Target(obj(ring)));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(
        g.players[1].hand.len(),
        hand_before + 2,
        "its controller draws, twice"
    );
    assert_eq!(tokens(&g, 0, "Rabbit").len(), 1);
}

#[test]
fn season_of_the_burrow_exiles_and_returns_a_permanent_card_with_an_indestructible_counter() {
    let mut g = table();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let dragon = graveyard(&mut g, 0, "Shivan Dragon");
    let s = hand(&mut g, 0, "Season of the Burrow");
    act(&mut g, Action::CastModal(s, season_mode(0, 1, 1)));
    act(&mut g, Action::Target(obj(ring)));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(dragon))),
        "mana value 3 or less"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(
        g.keywords(bears).has(Keywords::INDESTRUCTIBLE),
        "an indestructible counter"
    );
}
