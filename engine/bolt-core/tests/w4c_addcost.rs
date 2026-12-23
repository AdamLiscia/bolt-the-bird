//! Cards push 4, core lane addcost: extra and alternative casting costs (src/game/w4c_addcost.rs;
//! CR 118.8, 118.9, 601.2b, 601.2f-h). The cards' own tests, and random games showing existing
//! cards unchanged at every hook, are in bolt-cards/tests/w4_c_addcost.rs.

use std::sync::Arc;

use bolt_core::game::LpPbWhy;
use bolt_core::{
    Ability, Action, CardDef, Color, Decision, Effect, Filter, Game, Keywords, ManaCost, ManaSource, ObjId,
    Pending, Step, Target, W4cAddcostAsk, W4cAdditional, W4cObjects, W4cPay, W4cPermanents, Who, Zone,
};

const MOUNTAIN: usize = 0;
const BEAR: usize = 1; // 2/2 {1}{R}
const ELF: usize = 2; // 1/1 {R}, taps for {R}
const TREASURE: usize = 3; // artifact, sacrificed for mana
const CARD: usize = 4; // {1}{R} sorcery, draw a card: the spell under test
const PLAIN: usize = 5; // the same with no cost of this lane
const ZAP: usize = 6; // {R} instant, destroy target creature

fn defs(change: impl FnOnce(&mut CardDef)) -> Arc<Vec<CardDef>> {
    let k = Keywords::NONE;
    let draw = || Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]);
    let mut elf = CardDef::creature("Elf", "{R}", 1, 1, k);
    elf.mana = Some(ManaSource::of(&[Color::Red]));
    let mut treasure = CardDef::creature("Treasure", "{0}", 0, 1, k);
    treasure.types.creature = false;
    treasure.types.artifact = true;
    treasure.mana = Some(ManaSource::of(&[Color::Red]));
    treasure.sac_for_mana = true;
    let mut card = CardDef::spell("Card", "{1}{R}", false, draw());
    change(&mut card);
    let kill = Ability::new(vec![Filter::CREATURE], vec![Effect::Destroy(0)]);
    Arc::new(vec![
        CardDef::basic_land("Mountain", Color::Red),
        CardDef::creature("Bear", "{1}{R}", 2, 2, k),
        elf,
        treasure,
        card,
        CardDef::spell("Plain", "{1}{R}", false, draw()),
        CardDef::spell("Zap", "{R}", true, kill),
    ])
}

/// Player 0's main phase on turn 3 with `lands` Mountains.
fn game(defs: Arc<Vec<CardDef>>, lands: usize) -> Game {
    let mut g = Game::empty(defs, 1, 0);
    g.auto_pass = false;
    for p in 0..2 {
        for _ in 0..20 {
            g.add_card(p, MOUNTAIN, Zone::Library);
        }
    }
    for _ in 0..lands {
        g.add_card(0, MOUNTAIN, Zone::Battlefield);
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g.cast_guard = false; // a cast offered and not payable panics
    g
}

fn act(g: &mut Game, a: Action) {
    g.apply(a)
        .unwrap_or_else(|e| panic!("{e}; legal: {:?}", g.legal_actions()));
}

fn put(g: &mut Game, def: usize) -> ObjId {
    g.add_card(0, def, Zone::Battlefield)
}

/// Player 0's casts of `card`.
fn casts(g: &Game, card: ObjId) -> Vec<Action> {
    g.legal_actions()
        .into_iter()
        .filter(|a| matches!(*a, Action::Cast(c) | Action::CastWith(c, _) | Action::CastX(c, _) if c == card))
        .collect()
}

fn asked(g: &Game) -> Option<W4cAddcostAsk> {
    match &g.decision {
        Some(Decision::LpPbAsk {
            why: LpPbWhy::W4cAddcostPick(k),
            ..
        }) => Some(*k),
        _ => None,
    }
}

fn must(pay: W4cPay, n: u8) -> impl FnOnce(&mut CardDef) {
    move |d| d.mana_ext.w4c_addcost.additional = W4cAdditional::Must(W4cObjects::new(pay, n))
}

const TAP: W4cPay = W4cPay::Tap(W4cPermanents::Creature);
const SACRIFICE: W4cPay = W4cPay::Sacrifice(W4cPermanents::ArtifactOrCreature);

#[test]
fn a_creature_tapped_for_the_cost_makes_no_mana_for_it() {
    let mut g = game(defs(must(TAP, 1)), 1);
    let card = g.add_card(0, CARD, Zone::Hand);
    let elf = put(&mut g, ELF);
    assert_eq!(casts(&g, card), [], "{{1}}{{R}} needs the Elf's mana");
    let bear = put(&mut g, BEAR);
    assert_eq!(casts(&g, card), [Action::CastWith(card, bear)]);
    act(&mut g, Action::CastWith(card, bear));
    assert!(g.obj(bear).tapped && g.obj(elf).tapped);
}

#[test]
fn a_treasure_sacrificed_for_the_cost_makes_no_mana_for_it() {
    let mut g = game(defs(must(SACRIFICE, 1)), 1);
    let card = g.add_card(0, CARD, Zone::Hand);
    let treasure = put(&mut g, TREASURE);
    assert_eq!(casts(&g, card), []);
    put(&mut g, MOUNTAIN);
    assert_eq!(casts(&g, card), [Action::CastWith(card, treasure)]);
    act(&mut g, Action::CastWith(card, treasure));
    assert_eq!(g.obj(treasure).zone, Zone::Graveyard);
    // A creature that taps for mana can do both: mana first, then the sacrifice (CR 601.2g-h).
    let mut g = game(defs(must(SACRIFICE, 1)), 1);
    let card = g.add_card(0, CARD, Zone::Hand);
    let elf = put(&mut g, ELF);
    act(&mut g, Action::CastWith(card, elf));
    assert_eq!(g.obj(elf).zone, Zone::Graveyard);
}

#[test]
fn only_picks_that_leave_the_cost_payable_are_offered() {
    // Two to tap, {1}{R} from one Mountain and an Elf: the Elf can't be one of the two.
    let mut g = game(defs(must(TAP, 2)), 1);
    let card = g.add_card(0, CARD, Zone::Hand);
    let elf = put(&mut g, ELF);
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, BEAR)).collect();
    assert!(!casts(&g, card).contains(&Action::CastWith(card, elf)));
    act(&mut g, Action::CastWith(card, bears[1]));
    assert_eq!(asked(&g), Some(W4cAddcostAsk::Tap));
    assert_eq!(
        g.legal_actions(),
        [Action::Pick(bears[0]), Action::Pick(bears[2])]
    );
    act(&mut g, Action::Pick(bears[2]));
    assert!(g.obj(bears[1]).tapped && g.obj(bears[2]).tapped && !g.obj(bears[0]).tapped);
    assert!(matches!(g.pending, Pending::Priority(0)));
}

#[test]
fn the_last_objects_needed_are_not_asked_for() {
    let mut g = game(defs(must(SACRIFICE, 2)), 2);
    let card = g.add_card(0, CARD, Zone::Hand);
    let a = put(&mut g, BEAR);
    assert_eq!(casts(&g, card), [], "one of two");
    let b = put(&mut g, BEAR);
    act(&mut g, Action::CastWith(card, a));
    assert_eq!((asked(&g), g.obj(b).zone), (None, Zone::Graveyard));
}

#[test]
fn a_kicker_of_x_is_paid_on_top() {
    let mut g = game(defs(|d| d.mana_ext.w4c_addcost.kicker_x = true), 4);
    let card = g.add_card(0, CARD, Zone::Hand);
    assert_eq!(
        casts(&g, card),
        [Action::Cast(card), Action::CastX(card, 1), Action::CastX(card, 2)]
    );
    act(&mut g, Action::CastX(card, 2));
    assert!(g.obj(card).kicked);
    assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 4);
}

#[test]
fn strive_offers_only_targets_you_can_pay_for() {
    let strive = |d: &mut CardDef| {
        let mut a = Ability::new(vec![Filter::CREATURE; 4], (0..4).map(Effect::Destroy).collect());
        a.min_targets = Some(0);
        d.spell = Some(a);
        d.mana_ext.w4c_addcost.strive = ManaCost::parse("{1}");
    };
    let mut g = game(defs(strive), 3);
    let card = g.add_card(0, CARD, Zone::Hand);
    let bears: Vec<ObjId> = (0..3).map(|_| put(&mut g, BEAR)).collect();
    act(&mut g, Action::Cast(card));
    act(&mut g, Action::Target(Target::Object(bears[0])));
    act(&mut g, Action::Target(Target::Object(bears[1])));
    assert_eq!(
        g.legal_actions(),
        [Action::No],
        "{{1}}{{R}} and {{1}} is all there is"
    );
    act(&mut g, Action::No);
    assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 3);
}

#[test]
fn flash_for_more_only_when_it_is_needed() {
    let flash = |d: &mut CardDef| d.mana_ext.w4c_addcost.flash_more = ManaCost::parse("{2}");
    let mut g = game(defs(flash), 5);
    let card = g.add_card(0, CARD, Zone::Hand);
    let zap = g.add_card(0, ZAP, Zone::Hand);
    let bear = put(&mut g, BEAR);
    let kicked = Action::CastKicked(card);
    assert!(!g.legal_actions().contains(&kicked) && casts(&g, card) == [Action::Cast(card)]);
    act(&mut g, Action::Cast(zap));
    act(&mut g, Action::Target(Target::Object(bear)));
    assert!(g.legal_actions().contains(&kicked) && casts(&g, card).is_empty());
    act(&mut g, kicked);
    assert_eq!(g.permanents(0).filter(|&x| g.obj(x).tapped).count(), 5);
    assert!(!g.obj(card).kicked, "no kicker was paid");
}

/// The hooks are on in a game with a card of this lane, and change nothing for a card without one.
#[test]
fn a_card_without_a_cost_of_this_lane_is_unchanged() {
    let mut on = game(defs(must(TAP, 1)), 3);
    let mut off = on.clone();
    assert!(!on.w4ac.on);
    on.add_card(1, CARD, Zone::Exile);
    off.add_card(1, PLAIN, Zone::Exile);
    assert!(on.w4ac.on && !off.w4ac.on);
    for g in [&mut on, &mut off] {
        for def in [PLAIN, BEAR, ZAP, PLAIN] {
            g.add_card(0, def, Zone::Hand);
        }
        put(g, ELF);
        put(g, TREASURE);
        put(g, BEAR);
    }
    let mut r = 0x2545_F491_4F6C_DD1Du64;
    for step in 0..300 {
        let l = on.legal_actions();
        assert_eq!(l, off.legal_actions(), "step {step}");
        if l.is_empty() {
            break;
        }
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        let a = l[(r >> 8) as usize % l.len()];
        act(&mut on, a);
        act(&mut off, a);
        assert_eq!(on.pending, off.pending, "step {step}: {a:?}");
    }
}
