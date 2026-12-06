//! Mac lane P, Phenax mill (NL 65), this lane's half: one behaviour test (or more) per card, the
//! engine pieces in game/lp_p.rs.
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

/// A permanent that has been under its controller's control since their turn began.
fn ready(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = put(g, p, name);
    g.objects[c.0 as usize].since_turn = 0;
    c
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn grave(g: &mut Game, p: usize, name: &str) -> ObjId {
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

fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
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

/// Player 0 declares `attackers` (no blocks).
fn declare(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn untapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && !g.obj(x).tapped)
        .count()
}

fn pt(g: &Game, c: ObjId) -> (i32, i32) {
    (g.power(c), g.toughness(c))
}

fn lib(g: &Game, p: usize) -> usize {
    g.players[p].library.len()
}

#[test]
fn every_lane_lp_p_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_P_SCRIPTED {
        supported(name);
    }
}

// ---- Body Double ----

#[test]
fn body_double_enters_as_a_copy_of_a_creature_card_in_a_graveyard() {
    let mut g = table();
    let dragon = grave(&mut g, 1, "Shivan Dragon");
    let bears = grave(&mut g, 0, "Grizzly Bears");
    grave(&mut g, 1, "Lightning Bolt");
    let bd = hand(&mut g, 0, "Body Double");
    act(&mut g, Action::Cast(bd));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(decision(&g), Decision::EnterAsCopy { card: bd });
    let mut offered = picks(&g);
    offered.sort();
    let mut want = vec![bears, dragon];
    want.sort();
    assert_eq!(offered, want, "creature cards in any graveyard");
    assert!(g.legal_actions().contains(&Action::No));
    act(&mut g, Action::Pick(dragon));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bd).zone, Zone::Battlefield);
    assert_eq!(g.name_of(bd), "Shivan Dragon");
    assert_eq!(pt(&g, bd), (5, 5));
    assert!(g.keywords(bd).has(Keywords::FLYING));
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard, "the card stays where it is");
}

#[test]
fn body_double_declined_or_with_nothing_to_copy_is_a_zero_zero() {
    let mut g = table();
    grave(&mut g, 1, "Shivan Dragon");
    let bd = hand(&mut g, 0, "Body Double");
    play(&mut g, bd, false, &[], &[Action::No]);
    assert_eq!(g.obj(bd).zone, Zone::Graveyard, "a 0/0");
    let mut g = table();
    let bd = hand(&mut g, 0, "Body Double");
    play(&mut g, bd, false, &[], &[]);
    assert_eq!(g.obj(bd).zone, Zone::Graveyard, "nothing asked, a 0/0");
}

// ---- Bonehoard ----

#[test]
fn bonehoard_makes_a_germ_that_grows_with_creature_cards_in_all_graveyards() {
    let mut g = table();
    grave(&mut g, 0, "Grizzly Bears");
    grave(&mut g, 1, "Shivan Dragon");
    grave(&mut g, 1, "Lightning Bolt");
    let bh = hand(&mut g, 0, "Bonehoard");
    play(&mut g, bh, false, &[], &[]);
    let germ = common::token_of(&g, 0, "Phyrexian Germ");
    assert_eq!(g.obj(bh).attached_to.map(|x| x.0), Some(germ));
    assert_eq!(pt(&g, germ), (2, 2), "two creature cards, the Bolt doesn't count");
    grave(&mut g, 1, "Savannah Lions");
    assert_eq!(pt(&g, germ), (3, 3));
    // Equip {2} moves it.
    let bears = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(bh, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, bears), (5, 5));
}

// ---- Breach the Multiverse ----

#[test]
fn breach_the_multiverse_mills_ten_each_and_steals_one_from_each_graveyard() {
    let mut g = table();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let jace = library(&mut g, 1, "Jace, the Mind Sculptor");
    let dragon = library(&mut g, 1, "Shivan Dragon");
    let mine = put(&mut g, 0, "Savannah Lions");
    let theirs = put(&mut g, 1, "Savannah Lions");
    let (l0, l1) = (lib(&g, 0), lib(&g, 1));
    let breach = hand(&mut g, 0, "Breach the Multiverse");
    act(&mut g, Action::Cast(breach));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(lib(&g, 0), l0 - 10);
    assert_eq!(lib(&g, 1), l1 - 10);
    assert_eq!(picks(&g), vec![bears], "your graveyard first");
    act(&mut g, Action::Pick(bears));
    let mut offered = picks(&g);
    offered.sort();
    let mut want = vec![jace, dragon];
    want.sort();
    assert_eq!(offered, want, "a creature or planeswalker card");
    act(&mut g, Action::Pick(jace));
    resolve_all(&mut g, &[]);
    for c in [bears, jace] {
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        assert_eq!(g.obj(c).controller, 0);
    }
    assert_eq!(g.obj(jace).owner, 1);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert!(g.has_subtype(bears, "Phyrexian") && g.has_subtype(mine, "Phyrexian"));
    assert!(!g.has_subtype(theirs, "Phyrexian"), "only creatures you control");
}

#[test]
fn breach_the_multiverse_skips_a_graveyard_with_nothing_to_choose() {
    let mut g = table();
    let dragon = library(&mut g, 1, "Shivan Dragon");
    let breach = hand(&mut g, 0, "Breach the Multiverse");
    play(&mut g, breach, false, &[], &[Action::Pick(dragon)]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.obj(dragon).controller, 0);
    assert!(g.has_subtype(dragon, "Phyrexian"));
}

// ---- Captain N'ghathrod ----

#[test]
fn captain_nghathrod_gives_horrors_menace_and_mills_by_combat_damage() {
    let mut g = table();
    let cap = ready(&mut g, 0, "Captain N'ghathrod");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(cap).has(Keywords::MENACE));
    assert!(!g.keywords(bears).has(Keywords::MENACE), "not a Horror");
    let before = lib(&g, 1);
    declare(&mut g, &[cap]);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(lib(&g, 1), before - 3, "mills that many (3)");
}

#[test]
fn captain_nghathrod_steals_an_artifact_or_creature_card_milled_this_turn() {
    let mut g = table();
    let cap = ready(&mut g, 0, "Captain N'ghathrod");
    let discarded = grave(&mut g, 1, "Savannah Lions"); // in the graveyard, not milled this turn
    let bears = library(&mut g, 1, "Grizzly Bears");
    let bolt = library(&mut g, 1, "Lightning Bolt");
    library(&mut g, 1, "Plains");
    declare(&mut g, &[cap]);
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(g.step, Step::End);
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::Target(obj(bears))));
    assert!(!legal.contains(&Action::Target(obj(bolt))), "an instant");
    assert!(
        !legal.contains(&Action::Target(obj(discarded))),
        "not put there from the library this turn"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0);
}

// ---- Charix, the Raging Isle ----

#[test]
fn charix_taxes_opponents_spells_targeting_it_and_pumps_per_island() {
    let mut g = table();
    let charix = put(&mut g, 0, "Charix, the Raging Isle");
    assert_eq!(pt(&g, charix), (0, 17));
    act(&mut g, Action::Activate(charix, 0));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, charix), (5, 12), "five Islands");
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let before = untapped_lands(&g, 1);
    let blade = hand(&mut g, 1, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(charix)));
    assert_eq!(before - untapped_lands(&g, 1), 4, "{{1}}{{B}} and {{2}} more");
    // Your own spells aren't taxed.
    let mut g = table();
    let charix = put(&mut g, 0, "Charix, the Raging Isle");
    let before = untapped_lands(&g, 0);
    let blade = hand(&mut g, 0, "Doom Blade");
    act(&mut g, Action::Cast(blade));
    act(&mut g, Action::Target(obj(charix)));
    assert_eq!(before - untapped_lands(&g, 0), 2);
}

// ---- Cruel Somnophage // Can't Wake Up ----

#[test]
fn cruel_somnophage_counts_creature_cards_and_cant_wake_up_mills_four() {
    let mut g = table();
    let card = hand(&mut g, 0, "Cruel Somnophage // Can't Wake Up");
    let before = lib(&g, 1);
    act(&mut g, Action::CastOmen(card));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(lib(&g, 1), before - 4);
    assert_eq!(g.obj(card).zone, Zone::Exile, "on an adventure");
    grave(&mut g, 0, "Grizzly Bears");
    grave(&mut g, 1, "Shivan Dragon");
    grave(&mut g, 1, "Lightning Bolt");
    assert!(g.legal_actions().contains(&Action::Cast(card)));
    play(&mut g, card, false, &[], &[]);
    assert_eq!(g.obj(card).zone, Zone::Battlefield);
    assert_eq!(pt(&g, card), (2, 2));
    grave(&mut g, 1, "Savannah Lions");
    assert_eq!(pt(&g, card), (3, 3));
}

// ---- Deepmuck Desperado ----

#[test]
fn deepmuck_desperado_mills_three_on_your_first_crime_each_turn() {
    let mut g = table();
    put(&mut g, 0, "Deepmuck Desperado");
    let before = lib(&g, 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[Target::Player(1)], &[]);
    assert_eq!(lib(&g, 1), before - 3);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[Target::Player(1)], &[]);
    assert_eq!(lib(&g, 1), before - 3, "only once each turn");
    // Targeting only yourself is no crime.
    let mut g = table();
    put(&mut g, 0, "Deepmuck Desperado");
    let before = lib(&g, 1);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    play(&mut g, bolt, false, &[Target::Player(0)], &[]);
    assert_eq!(lib(&g, 1), before);
}

// ---- Diluvian Primordial ----

#[test]
fn diluvian_primordial_casts_an_opponents_instant_free_and_exiles_it() {
    let mut g = table();
    let bolt = grave(&mut g, 1, "Lightning Bolt");
    let dp = hand(&mut g, 0, "Diluvian Primordial");
    play(&mut g, dp, false, &[], &[Action::Target(obj(bolt))]);
    assert_eq!(g.obj(dp).zone, Zone::Battlefield);
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert!(g.legal_actions().contains(&Action::Cast(bolt)));
    let lands = untapped_lands(&g, 0);
    let life = g.players[1].life;
    play(&mut g, bolt, false, &[Target::Player(1)], &[]);
    assert_eq!(untapped_lands(&g, 0), lands, "without paying its mana cost");
    assert_eq!(g.players[1].life, life - 3);
    assert_eq!(
        g.obj(bolt).zone,
        Zone::Exile,
        "exiled instead of going to a graveyard"
    );
    assert_eq!(g.obj(bolt).owner, 1);
}

#[test]
fn diluvian_primordial_may_cast_nothing() {
    let mut g = table();
    let bolt = grave(&mut g, 1, "Lightning Bolt");
    let dp = hand(&mut g, 0, "Diluvian Primordial");
    play(&mut g, dp, false, &[], &[Action::Target(obj(bolt))]);
    assert_eq!(g.pending, Pending::FreeCast(0));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.obj(bolt).zone, Zone::Graveyard);
    assert!(!g.legal_actions().contains(&Action::Cast(bolt)));
}

// ---- Dimir Doppelganger ----

#[test]
fn dimir_doppelganger_exiles_a_creature_card_and_becomes_it_keeping_the_ability() {
    let mut g = table();
    let dragon = grave(&mut g, 1, "Shivan Dragon");
    let bears = grave(&mut g, 0, "Grizzly Bears");
    let dd = put(&mut g, 0, "Dimir Doppelganger");
    act(&mut g, Action::Activate(dd, 0));
    act(&mut g, Action::Target(obj(dragon)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Exile);
    assert_eq!(g.name_of(dd), "Shivan Dragon");
    assert_eq!(pt(&g, dd), (5, 5));
    assert!(g.keywords(dd).has(Keywords::FLYING));
    // "except it has this ability": as a Shivan Dragon it can do it again.
    let again = g
        .legal_actions()
        .into_iter()
        .rfind(|a| matches!(a, Action::Activate(x, _) if *x == dd))
        .expect("the kept ability");
    act(&mut g, again);
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert_eq!(g.name_of(dd), "Grizzly Bears");
    assert_eq!(pt(&g, dd), (2, 2));
}

// ---- Duskmantle Guildmage ----

#[test]
fn duskmantle_guildmage_mills_two_and_drains_for_each_card_this_turn() {
    let mut g = table();
    let gm = put(&mut g, 0, "Duskmantle Guildmage");
    let (life, before) = (g.players[1].life, lib(&g, 1));
    act(&mut g, Action::Activate(gm, 1));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(lib(&g, 1), before - 2);
    assert_eq!(g.players[1].life, life, "no drain yet");
    act(&mut g, Action::Activate(gm, 0));
    resolve_all(&mut g, &[]);
    act(&mut g, Action::Activate(gm, 1));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(lib(&g, 1), before - 4);
    assert_eq!(g.players[1].life, life - 2, "1 life for each card");
    // Your own cards going to your graveyard don't drain anyone.
    let my_life = g.players[0].life;
    act(&mut g, Action::Activate(gm, 1));
    act(&mut g, Action::Target(Target::Player(0)));
    resolve_all(&mut g, &[]);
    assert_eq!((g.players[0].life, g.players[1].life), (my_life, life - 2));
    // It lasts this turn only.
    advance(&mut g, |g| g.active == 1 && g.step == Step::Main1);
    let opp_life = g.players[1].life;
    let bolt = hand(&mut g, 1, "Lightning Bolt");
    play(&mut g, bolt, false, &[Target::Player(0)], &[]);
    assert_eq!(g.players[1].life, opp_life);
}

// ---- Eater of the Dead ----

#[test]
fn eater_of_the_dead_exiles_a_creature_card_and_untaps_only_while_tapped() {
    let mut g = table();
    let eater = put(&mut g, 0, "Eater of the Dead");
    let bears = grave(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(eater, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "untapped: nothing happens");
    g.objects[eater.0 as usize].tapped = true;
    act(&mut g, Action::Activate(eater, 0));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    assert!(!g.obj(eater).tapped);
}

// ---- Extract from Darkness ----

#[test]
fn extract_from_darkness_mills_two_each_then_takes_a_creature_card_from_any_graveyard() {
    let mut g = table();
    let bears = library(&mut g, 0, "Grizzly Bears");
    let dragon = library(&mut g, 1, "Shivan Dragon");
    let (l0, l1) = (lib(&g, 0), lib(&g, 1));
    let ex = hand(&mut g, 0, "Extract from Darkness");
    act(&mut g, Action::Cast(ex));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!((lib(&g, 0), lib(&g, 1)), (l0 - 2, l1 - 2));
    let mut offered = picks(&g);
    offered.sort();
    let mut want = vec![bears, dragon];
    want.sort();
    assert_eq!(offered, want);
    act(&mut g, Action::Pick(dragon));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(dragon).zone, Zone::Battlefield);
    assert_eq!(g.obj(dragon).controller, 0);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
}

// ---- Fleet Swallower ----

#[test]
fn fleet_swallower_mills_half_the_targets_library_rounded_up() {
    let mut g = table();
    let fs = ready(&mut g, 0, "Fleet Swallower");
    if lib(&g, 1).is_multiple_of(2) {
        library(&mut g, 1, "Plains"); // an odd count, to see the rounding
    }
    let before = lib(&g, 1);
    declare(&mut g, &[fs]);
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(Target::Player(1)));
    advance(&mut g, |g| g.step == Step::Main2 && g.items.is_empty());
    assert_eq!(lib(&g, 1), before - before.div_ceil(2));
}

// ---- King Macar, the Gold-Cursed ----

#[test]
fn king_macar_exiles_a_creature_and_makes_gold_when_it_untaps() {
    let mut g = table();
    let macar = ready(&mut g, 0, "King Macar, the Gold-Cursed");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[macar.0 as usize].tapped = true;
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    assert_eq!(
        (g.active, g.step),
        (0, Step::Upkeep),
        "untapped in your untap step"
    );
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[Action::Yes]);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    let gold = common::token_of(&g, 0, "Gold");
    assert!(g.types_of(gold).artifact && !g.types_of(gold).creature);
}

#[test]
fn king_macar_declined_exiles_nothing_and_makes_no_gold() {
    let mut g = table();
    let macar = ready(&mut g, 0, "King Macar, the Gold-Cursed");
    let bears = put(&mut g, 1, "Grizzly Bears");
    g.objects[macar.0 as usize].tapped = true;
    advance(&mut g, |g| matches!(g.pending, Pending::ChooseTarget(_)));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(!g.permanents(0).any(|x| g.def_of(x).name == "Gold"));
}

// ---- Lazav, Dimir Mastermind ----

#[test]
fn lazav_becomes_a_copy_of_creature_cards_going_to_an_opponents_graveyard() {
    let mut g = table();
    let lazav = put(&mut g, 0, "Lazav, Dimir Mastermind");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let blade = hand(&mut g, 0, "Doom Blade");
    play(&mut g, blade, false, &[obj(dragon)], &[Action::Yes]);
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
    assert_eq!(g.name_of(lazav), "Lazav, Dimir Mastermind");
    assert_eq!(pt(&g, lazav), (5, 5));
    assert!(g.keywords(lazav).has(Keywords::FLYING));
    assert!(g.keywords(lazav).has(Keywords::HEXPROOF));
    assert!(g.types_of(lazav).legendary);
    // It has this ability as a copy too.
    let murder = hand(&mut g, 0, "Doom Blade");
    play(&mut g, murder, false, &[obj(bears)], &[Action::Yes]);
    assert_eq!(pt(&g, lazav), (2, 2));
    assert_eq!(g.name_of(lazav), "Lazav, Dimir Mastermind");
    assert!(g.keywords(lazav).has(Keywords::HEXPROOF));
    assert!(!g.keywords(lazav).has(Keywords::FLYING));
}

#[test]
fn lazav_may_decline_and_ignores_your_own_graveyard_and_noncreatures() {
    let mut g = table();
    let lazav = put(&mut g, 0, "Lazav, Dimir Mastermind");
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let blade = hand(&mut g, 0, "Doom Blade");
    play(&mut g, blade, false, &[obj(dragon)], &[Action::No]);
    assert_eq!(pt(&g, lazav), (3, 3));
    let mine = put(&mut g, 0, "Grizzly Bears");
    let murder = hand(&mut g, 0, "Doom Blade");
    play(&mut g, murder, false, &[obj(mine)], &[]);
    assert_eq!(pt(&g, lazav), (3, 3), "your own graveyard");
    let gm = put(&mut g, 0, "Duskmantle Guildmage");
    act(&mut g, Action::Activate(gm, 1));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(pt(&g, lazav), (3, 3), "Plains aren't creature cards");
}

// ---- Maddening Cacophony ----

#[test]
fn maddening_cacophony_mills_eight_or_kicked_half_rounded_up() {
    let mut g = table();
    let before = lib(&g, 1);
    let mc = hand(&mut g, 0, "Maddening Cacophony");
    play(&mut g, mc, false, &[], &[]);
    assert_eq!(lib(&g, 1), before - 8);
    let mut g = table();
    if lib(&g, 1).is_multiple_of(2) {
        library(&mut g, 1, "Plains");
    }
    let before = lib(&g, 1);
    let mc = hand(&mut g, 0, "Maddening Cacophony");
    play(&mut g, mc, true, &[], &[]);
    assert_eq!(lib(&g, 1), before - before.div_ceil(2));
}
