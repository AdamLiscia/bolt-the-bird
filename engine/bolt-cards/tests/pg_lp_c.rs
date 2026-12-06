//! Mac lane C, Dakkon Blackblade (NL 475): one behaviour test per card, plus the edges of the
//! engine pieces in game/lp_c.rs (Delay's suspend, Sevinne's copy only from a graveyard, Notion
//! Thief's draw-step exception and two Thieves, the static locks ending with their source).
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

fn untap_lands(g: &mut Game, p: usize) {
    let lands: Vec<ObjId> = g.permanents(p).filter(|&x| g.types_of(x).land).collect();
    for l in lands {
        g.objects[l.0 as usize].tapped = false;
    }
}

fn decision(g: &Game) -> Decision {
    match (&g.pending, &g.decision) {
        (Pending::Decide(_), Some(d)) => d.clone(),
        _ => panic!("no decision pending: {:?}", g.pending),
    }
}

fn picks(g: &Game) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = g
        .legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect();
    v.sort();
    v
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort();
    v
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

/// Whether some legal action activates an ability of `id`.
fn can_activate(g: &Game, id: ObjId) -> bool {
    g.legal_actions().into_iter().any(|a| match a {
        Action::Activate(x, _) | Action::ActivateWith(x, _, _) => x == id,
        Action::ActivateX { id: x, .. } => x == id,
        _ => false,
    })
}

#[test]
fn every_lane_lp_c_card_is_supported() {
    for &name in bolt_cards::scripts::PG_LP_C_SCRIPTED {
        supported(name);
    }
}

// ---- Aether Spellbomb ----

#[test]
fn aether_spellbomb_bounces_a_creature_or_draws_sacrificing_itself() {
    let mut g = table();
    let bomb = put(&mut g, 0, "Aether Spellbomb");
    let bears = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(bomb, 0));
    act(&mut g, Action::Target(obj(bears)));
    assert_eq!(g.obj(bomb).zone, Zone::Graveyard, "sacrificed as a cost");
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert!(g.players[1].hand.contains(&bears), "to its owner's hand");

    let bomb = put(&mut g, 0, "Aether Spellbomb");
    let before = g.players[0].hand.len();
    act(&mut g, Action::Activate(bomb, 1));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bomb).zone, Zone::Graveyard);
    assert_eq!(g.players[0].hand.len(), before + 1, "drew a card");
}

// ---- Back to Basics ----

#[test]
fn back_to_basics_keeps_nonbasic_lands_tapped_through_their_untap_step() {
    let mut g = table();
    put(&mut g, 1, "Back to Basics");
    let tower = put(&mut g, 0, "Command Tower");
    let island = put(&mut g, 0, "Island");
    g.objects[tower.0 as usize].tapped = true;
    g.objects[island.0 as usize].tapped = true;
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(g.obj(tower).tapped, "a nonbasic land doesn't untap");
    assert!(!g.obj(island).tapped, "a basic land untaps");
}

#[test]
fn back_to_basics_gone_lets_nonbasic_lands_untap_again() {
    let mut g = table();
    let b2b = put(&mut g, 1, "Back to Basics");
    let tower = put(&mut g, 0, "Command Tower");
    g.objects[tower.0 as usize].tapped = true;
    g.move_card(b2b, Zone::Graveyard);
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert!(!g.obj(tower).tapped);
}

// ---- Baleful Strix ----

#[test]
fn baleful_strix_draws_as_it_enters_and_has_flying_and_deathtouch() {
    let mut g = table();
    let strix = hand(&mut g, 0, "Baleful Strix");
    let before = g.players[0].hand.len();
    play(&mut g, strix, false, &[], &[]);
    assert_eq!(g.obj(strix).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), before, "cast it (-1), drew one (+1)");
    let k = g.keywords(strix);
    assert!(k.has(Keywords::FLYING) && k.has(Keywords::DEATHTOUCH));
}

// ---- Cursed Totem ----

#[test]
fn cursed_totem_stops_creatures_activated_abilities_but_not_artifacts() {
    let mut g = table();
    let dragon = put(&mut g, 0, "Shivan Dragon");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let stone = put(&mut g, 0, "Mind Stone");
    assert!(can_activate(&g, dragon), "the pump is offered without the Totem");
    assert!(g.mana_sources(0).iter().any(|&(x, _)| x == elves));
    let totem = put(&mut g, 1, "Cursed Totem");
    assert!(
        !can_activate(&g, dragon),
        "a creature's ability can't be activated"
    );
    assert!(
        !g.mana_sources(0).iter().any(|&(x, _)| x == elves),
        "mana abilities of creatures included"
    );
    assert!(can_activate(&g, stone), "an artifact's ability still can");
    assert!(g.mana_sources(0).iter().any(|&(x, _)| x == stone));
    g.move_card(totem, Zone::Graveyard);
    assert!(can_activate(&g, dragon), "back once the Totem is gone");
}

// ---- Delay ----

#[test]
fn delay_exiles_the_spell_suspended_and_it_is_cast_free_three_upkeeps_later() {
    let mut g = table();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let delay = hand(&mut g, 1, "Delay");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    act(&mut g, Action::Cast(delay));
    act(&mut g, Action::Target(obj(bears)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Exile, "exiled instead of the graveyard");
    assert_eq!(g.obj(bears).time_counters, 3);
    assert_eq!(g.obj(delay).zone, Zone::Graveyard);
    // Its owner's upkeeps: 3 -> 2 (turn 5), 1 (turn 7), 0 (turn 9): then cast it free.
    advance(&mut g, |g| g.turn == 5 && g.step == Step::Main1);
    assert_eq!(g.obj(bears).time_counters, 2);
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Main1);
    assert_eq!(g.obj(bears).time_counters, 1);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    assert_eq!(g.turn, 9);
    assert!(g.legal_actions().contains(&Action::Cast(bears)));
    act(&mut g, Action::Cast(bears));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert!(
        g.keywords(bears).has(Keywords::HASTE),
        "a creature cast from suspend has haste"
    );
}

// ---- Dress Down ----

#[test]
fn dress_down_draws_strips_creatures_abilities_and_is_sacrificed_at_end_step() {
    let mut g = table();
    let dragon = put(&mut g, 1, "Shivan Dragon");
    let dress = hand(&mut g, 0, "Dress Down");
    let before = g.players[0].hand.len();
    play(&mut g, dress, false, &[], &[]);
    assert_eq!(g.obj(dress).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), before, "cast it (-1), drew one (+1)");
    assert!(!g.keywords(dragon).has(Keywords::FLYING), "lost flying");
    // An entering creature's enters trigger doesn't trigger.
    let visionary = hand(&mut g, 0, "Elvish Visionary");
    let before = g.players[0].hand.len();
    play(&mut g, visionary, false, &[], &[]);
    assert_eq!(g.obj(visionary).zone, Zone::Battlefield);
    assert_eq!(g.players[0].hand.len(), before - 1, "no card drawn");
    // Creatures' activated abilities are gone too.
    let mine = put(&mut g, 0, "Shivan Dragon");
    assert!(!can_activate(&g, mine));
    advance(&mut g, |g| {
        g.step == Step::End && g.items.is_empty() && g.obj(dress).zone != Zone::Battlefield
    });
    assert_eq!(g.obj(dress).zone, Zone::Graveyard, "sacrificed at the end step");
    assert!(g.keywords(dragon).has(Keywords::FLYING), "flying is back");
}

#[test]
fn dress_down_has_flash() {
    let mut g = table();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let dress = hand(&mut g, 1, "Dress Down");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert!(
        g.legal_actions().contains(&Action::Cast(dress)),
        "castable on an opponent's turn"
    );
}

// ---- Notion Thief ----

#[test]
fn notion_thief_takes_an_opponents_extra_draws() {
    let mut g = table();
    put(&mut g, 1, "Notion Thief");
    let whisper = hand(&mut g, 0, "Night's Whisper");
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    play(&mut g, whisper, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), mine - 1, "skipped both draws");
    assert_eq!(
        g.players[1].hand.len(),
        theirs + 2,
        "the Thief's controller drew instead"
    );
}

#[test]
fn notion_thief_spares_the_first_draw_of_the_draw_step() {
    let mut g = table();
    put(&mut g, 0, "Notion Thief");
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Upkeep);
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert_eq!(
        g.players[1].hand.len(),
        theirs + 1,
        "the draw step's draw is theirs"
    );
    assert_eq!(g.players[0].hand.len(), mine);
}

#[test]
fn notion_thief_does_not_take_its_controllers_own_draws() {
    let mut g = table();
    put(&mut g, 0, "Notion Thief");
    let whisper = hand(&mut g, 0, "Night's Whisper");
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    play(&mut g, whisper, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), mine + 1);
    assert_eq!(g.players[1].hand.len(), theirs);
}

#[test]
fn two_notion_thieves_give_the_draw_back_to_the_drawer() {
    // CR 614.5: each Thief replaces the draw once; the second hands it back and the first can't
    // apply again, so the original player draws.
    let mut g = table();
    put(&mut g, 0, "Notion Thief");
    put(&mut g, 1, "Notion Thief");
    let whisper = hand(&mut g, 0, "Night's Whisper");
    let (mine, theirs) = (g.players[0].hand.len(), g.players[1].hand.len());
    play(&mut g, whisper, false, &[], &[]);
    assert_eq!(g.players[0].hand.len(), mine + 1);
    assert_eq!(g.players[1].hand.len(), theirs);
}

// ---- Ranger-Captain of Eos ----

#[test]
fn ranger_captain_finds_a_one_drop_creature() {
    let mut g = table();
    let elves = library(&mut g, 0, "Llanowar Elves");
    library(&mut g, 0, "Grizzly Bears");
    library(&mut g, 0, "Opt");
    let rc = hand(&mut g, 0, "Ranger-Captain of Eos");
    act(&mut g, Action::Cast(rc));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(decision(&g), Decision::May, "the search is optional");
    act(&mut g, Action::Yes);
    let offered = picks(&g);
    assert!(offered.contains(&elves));
    assert!(
        offered
            .iter()
            .all(|&x| g.types_of(x).creature && g.def_of(x).cost.mana_value() <= 1),
        "creature cards with mana value 1 or less only"
    );
    resolve_all(&mut g, &[Action::Pick(elves)]);
    assert_eq!(g.obj(elves).zone, Zone::Hand);
}

#[test]
fn ranger_captain_sacrificed_stops_opponents_noncreature_spells_this_turn() {
    let mut g = table();
    let rc = put(&mut g, 0, "Ranger-Captain of Eos");
    let opt = hand(&mut g, 1, "Opt");
    let thief = hand(&mut g, 1, "Notion Thief");
    // Control: with a spell on the stack, the opponent could respond with Opt.
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert!(g.legal_actions().contains(&Action::Cast(opt)));
    act(&mut g, Action::PassPriority);
    assert!(g.items.is_empty());
    act(&mut g, Action::Activate(rc, 0));
    assert_eq!(g.obj(rc).zone, Zone::Graveyard, "sacrificed as the cost");
    resolve_all(&mut g, &[]);
    let bears = hand(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.pending, Pending::Priority(1));
    let legal = g.legal_actions();
    assert!(
        !legal.contains(&Action::Cast(opt)),
        "no noncreature spells this turn"
    );
    assert!(legal.contains(&Action::Cast(thief)), "creature spells are fine");
    // The caster isn't locked: next turn the opponent may cast it again.
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(g.legal_actions().contains(&Action::Cast(opt)));
}

// ---- Sevinne's Reclamation ----

#[test]
fn sevinnes_reclamation_from_hand_returns_one_permanent_and_no_copy() {
    let mut g = table();
    let ring = grave(&mut g, 0, "Sol Ring");
    let stone = grave(&mut g, 0, "Mind Stone");
    let sev = hand(&mut g, 0, "Sevinne's Reclamation");
    play(&mut g, sev, false, &[obj(ring)], &[]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(
        g.obj(stone).zone,
        Zone::Graveyard,
        "not cast from a graveyard: no copy"
    );
    assert_eq!(g.obj(sev).zone, Zone::Graveyard);
}

#[test]
fn sevinnes_reclamation_flashback_may_copy_for_a_second_permanent() {
    let mut g = table();
    let ring = grave(&mut g, 0, "Sol Ring");
    let stone = grave(&mut g, 0, "Mind Stone");
    let dragon = grave(&mut g, 0, "Shivan Dragon");
    let sev = grave(&mut g, 0, "Sevinne's Reclamation");
    act(&mut g, Action::CastFlashback(sev));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(dragon))),
        "mana value 3 or less only"
    );
    act(&mut g, Action::Target(obj(ring)));
    advance(&mut g, |g| !matches!(g.pending, Pending::Priority(_)));
    assert_eq!(
        decision(&g),
        Decision::May,
        "cast from a graveyard: you may copy it"
    );
    act(&mut g, Action::Yes);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert!(
        matches!(g.pending, Pending::ChooseTarget(0)),
        "a new target for the copy"
    );
    assert!(!g.legal_actions().contains(&Action::Target(obj(dragon))));
    act(&mut g, Action::Target(obj(stone)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(stone).zone, Zone::Battlefield, "the copy returned it");
    assert_eq!(g.obj(sev).zone, Zone::Exile, "flashback exiles it");
    assert_eq!(g.obj(dragon).zone, Zone::Graveyard);
}

#[test]
fn sevinnes_reclamation_flashback_copy_is_optional() {
    let mut g = table();
    let ring = grave(&mut g, 0, "Sol Ring");
    let stone = grave(&mut g, 0, "Mind Stone");
    let sev = grave(&mut g, 0, "Sevinne's Reclamation");
    act(&mut g, Action::CastFlashback(sev));
    act(&mut g, Action::Target(obj(ring)));
    resolve_all(&mut g, &[Action::No]);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!(g.obj(stone).zone, Zone::Graveyard);
    assert_eq!(g.obj(sev).zone, Zone::Exile);
}

// ---- Snapcaster Mage ----

#[test]
fn snapcaster_mage_gives_an_instant_flashback_for_its_mana_cost() {
    let mut g = table();
    let bolt = grave(&mut g, 0, "Lightning Bolt");
    let snap = hand(&mut g, 0, "Snapcaster Mage");
    assert!(!g.legal_actions().contains(&Action::CastFlashback(bolt)));
    play(&mut g, snap, false, &[], &[Action::Target(obj(bolt))]);
    assert!(g.legal_actions().contains(&Action::CastFlashback(bolt)));
    let life = g.players[1].life;
    act(&mut g, Action::CastFlashback(bolt));
    act(&mut g, Action::Target(Target::Player(1)));
    resolve_all(&mut g, &[]);
    assert_eq!(g.players[1].life, life - 3);
    assert_eq!(g.obj(bolt).zone, Zone::Exile, "exiled after its flashback cast");
}

#[test]
fn snapcaster_mage_has_flash() {
    let mut g = table();
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let snap = hand(&mut g, 1, "Snapcaster Mage");
    act(&mut g, Action::Cast(bears));
    act(&mut g, Action::PassPriority);
    assert!(g.legal_actions().contains(&Action::Cast(snap)));
}

// ---- Spellseeker ----

#[test]
fn spellseeker_finds_an_instant_or_sorcery_with_mana_value_two_or_less() {
    let mut g = table();
    let opt = library(&mut g, 0, "Opt");
    let whisper = library(&mut g, 0, "Night's Whisper");
    let cultivate = library(&mut g, 0, "Cultivate");
    let bears = library(&mut g, 0, "Grizzly Bears");
    let seeker = hand(&mut g, 0, "Spellseeker");
    act(&mut g, Action::Cast(seeker));
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(decision(&g), Decision::May);
    act(&mut g, Action::Yes);
    let offered = picks(&g);
    assert!(offered.contains(&opt) && offered.contains(&whisper));
    assert!(!offered.contains(&cultivate), "mana value 3");
    assert!(!offered.contains(&bears), "not an instant or sorcery");
    resolve_all(&mut g, &[Action::Pick(whisper)]);
    assert_eq!(g.obj(whisper).zone, Zone::Hand);
}

// ---- March of Swirling Mist ----

fn phased_out(g: &Game, x: ObjId) -> bool {
    g.phased_out.iter().any(|e| e.0 == x)
}

/// Targets `targets` for the spell being cast, then stops choosing (the "up to" slots).
fn target_then_stop(g: &mut Game, targets: &[ObjId]) {
    for &t in targets {
        act(g, Action::Target(obj(t)));
    }
    if matches!(g.pending, Pending::ChooseTarget(_)) && g.legal_actions().contains(&Action::No) {
        act(g, Action::No);
    }
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

#[test]
fn march_of_swirling_mist_phases_out_up_to_x_creatures_until_their_untap_step() {
    let mut g = table();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = put(&mut g, 1, "Grizzly Bears");
    let march = hand(&mut g, 0, "March of Swirling Mist");
    act(&mut g, Action::CastX(march, 2));
    act(&mut g, Action::Target(obj(a)));
    act(&mut g, Action::Target(obj(b)));
    assert!(
        !g.legal_actions().contains(&Action::Target(obj(c))),
        "no more than X targets"
    );
    target_then_stop(&mut g, &[]);
    resolve_all(&mut g, &[]);
    assert_eq!(tapped_lands(&g, 0), 3, "X + U with X = 2, no blue cards to exile");
    assert!(phased_out(&g, a) && phased_out(&g, b));
    assert!(!phased_out(&g, c));
    advance(&mut g, |g| g.turn == 4 && g.step == Step::Main1);
    assert!(
        !phased_out(&g, a) && !phased_out(&g, b),
        "phased in at their controller's untap step"
    );
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
}

#[test]
fn march_of_swirling_mist_exiles_blue_cards_for_two_less_each() {
    let mut g = table();
    let a = put(&mut g, 1, "Grizzly Bears");
    let b = put(&mut g, 1, "Grizzly Bears");
    let opt1 = hand(&mut g, 0, "Opt");
    let opt2 = hand(&mut g, 0, "Opt");
    let bolt = hand(&mut g, 0, "Lightning Bolt"); // red: not offered
    let march = hand(&mut g, 0, "March of Swirling Mist");
    // 25 lands: X up to 24 from mana alone, 28 with both Opts exiled.
    let legal = g.legal_actions();
    assert!(legal.contains(&Action::CastX(march, 28)));
    assert!(!legal.contains(&Action::CastX(march, 29)));
    act(&mut g, Action::CastX(march, 4));
    assert!(matches!(
        decision(&g),
        Decision::ExileBlueCardsForCost { card, .. } if card == march
    ));
    assert_eq!(picks(&g), sorted(vec![opt1, opt2]), "blue cards only");
    assert!(g.legal_actions().contains(&Action::No), "exiling is optional");
    act(&mut g, Action::Pick(opt1));
    assert_eq!(picks(&g), vec![opt2]);
    act(&mut g, Action::Pick(opt2));
    target_then_stop(&mut g, &[a, b]);
    resolve_all(&mut g, &[]);
    assert_eq!(g.obj(opt1).zone, Zone::Exile);
    assert_eq!(g.obj(opt2).zone, Zone::Exile);
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
    assert_eq!(tapped_lands(&g, 0), 1, "4 + U less 4: only U paid");
    assert!(phased_out(&g, a) && phased_out(&g, b));
}

#[test]
fn march_of_swirling_mist_needs_the_blue_cards_it_is_priced_with() {
    // X beyond the mana: stopping early isn't offered while the rest can't be paid.
    let mut g = table();
    let opt1 = hand(&mut g, 0, "Opt");
    hand(&mut g, 0, "Opt");
    let march = hand(&mut g, 0, "March of Swirling Mist");
    act(&mut g, Action::CastX(march, 26));
    assert!(!g.legal_actions().contains(&Action::No), "26 + U with 25 lands");
    act(&mut g, Action::Pick(opt1));
    assert!(g.legal_actions().contains(&Action::No), "24 + U now");
}
