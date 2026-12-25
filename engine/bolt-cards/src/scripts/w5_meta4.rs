//! Cards push 5, lane meta4: the Standard and Modern meta cards core lane meta4's pieces unlock
//! (bolt-core game/w5c_meta4.rs): costs paid with objects (additional, "or pay", collect evidence,
//! alternative and flashback costs), March for white and black, Trinisphere, and lane D cost counts.
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_meta4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_d::{W3cDAmount, W3cDCond, W3cDCount, W3cDSpellCost, W3cDSpells};
use bolt_core::{G13Effect, LpPaEffect, LpPbEffect};
use bolt_core::{
    W5cM4Act, W5cM4Cond, W5cM4Cost, W5cM4Count, W5cM4Effect, W5cM4Kind, W5cM4Need, W5cM4Way, W5cM4What,
};

fn mana(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("a mana cost")
}

fn cost(d: &mut CardDef, way: W5cM4Way, what: W5cM4What, act: W5cM4Act, need: W5cM4Need) {
    d.lp_pb.w5c_meta4.cost = Some(W5cM4Cost { way, what, act, need });
}

/// One object.
const ONE: W5cM4Need = W5cM4Need::Count(1);

/// "This spell costs {n} less to cast for each ..." (lane D).
fn less_per(d: &mut CardDef, count: W5cM4Count, n: u8) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W5cMeta4(count), n));
}

fn cycling(d: &mut CardDef, c: &str) {
    let n = activated(d, c, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Deadly Precision" => s(
            &[
                "As an additional cost to cast this spell, pay {4} or sacrifice an artifact or creature.",
                "Destroy target creature.",
            ],
            |d, _| {
                let what = W5cM4What::Permanent(W5cM4Kind::ArtifactOrCreature);
                cost(d, W5cM4Way::OrPay(mana("{4}")), what, W5cM4Act::Sacrifice, ONE);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            },
        ),
        "Stir Up Trouble" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature or pay {4}.",
                "Destroy target creature.",
            ],
            |d, _| {
                let what = W5cM4What::Permanent(W5cM4Kind::ArtifactOrCreature);
                cost(d, W5cM4Way::OrPay(mana("{4}")), what, W5cM4Act::Sacrifice, ONE);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            },
        ),
        "Lightning Axe" => s(
            &[
                "As an additional cost to cast this spell, discard a card or pay {5}.",
                "Lightning Axe deals 5 damage to target creature.",
            ],
            |d, _| {
                let what = W5cM4What::HandCard(W5cM4Kind::Any);
                cost(d, W5cM4Way::OrPay(mana("{5}")), what, W5cM4Act::Discard, ONE);
                spell(d, vec![CREATURE], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Countersculpt" => s(
            &[
                "As an additional cost to cast this spell, behold a Jace or pay {1}.",
                "Counter target spell. Empower Jace 1.",
            ],
            |d, t| {
                let what = W5cM4What::Behold(W5cM4Kind::Subtype("Jace"));
                cost(d, W5cM4Way::OrPay(mana("{1}")), what, W5cM4Act::Reveal, ONE);
                let def = t.grown("jace_empower");
                let empower = Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n: 1, def }));
                spell(d, vec![SPELL], vec![Effect::Counter(0), empower]);
            },
        ),
        "Lava Dart" => s(
            &["Lava Dart deals 1 damage to any target.", "Flashback—Sacrifice a Mountain."],
            |d, _| {
                d.flashback = Some(ManaCost::default());
                let what = W5cM4What::Permanent(W5cM4Kind::Subtype("Mountain"));
                cost(d, W5cM4Way::Flashback, what, W5cM4Act::Sacrifice, ONE);
                spell(d, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Twinned Vision" => s(
            &[
                "Draw a card. If this spell wasn't cast from your hand, draw two cards instead.",
                "Flashback—{1}{U/R}{U/R}, Discard a card.",
            ],
            |d, _| {
                d.flashback = Some(mana("{1}{U/R}{U/R}"));
                let what = W5cM4What::HandCard(W5cM4Kind::Any);
                cost(d, W5cM4Way::Flashback, what, W5cM4Act::Discard, ONE);
                let draw = Effect::LaneW5cMeta4(W5cM4Effect::DrawOneOrTwoIfNotCastFromHand);
                spell(d, vec![], vec![draw]);
            },
        ),
        "Mine Collapse" => s(
            &[
                "If it's your turn, you may sacrifice a Mountain rather than pay this spell's mana cost.",
                "Mine Collapse deals 5 damage to target creature or planeswalker.",
            ],
            |d, _| {
                let way = W5cM4Way::Alternative {
                    mana: ManaCost::default(),
                    your_turn: true,
                };
                let what = W5cM4What::Permanent(W5cM4Kind::Subtype("Mountain"));
                cost(d, way, what, W5cM4Act::Sacrifice, ONE);
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Familiar's Ruse" => s(
            &[
                "As an additional cost to cast this spell, return a creature you control to its owner's hand.",
                "Counter target spell.",
            ],
            |d, _| {
                let what = W5cM4What::Permanent(W5cM4Kind::Creature);
                cost(d, W5cM4Way::Additional, what, W5cM4Act::ReturnToHand, ONE);
                spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            },
        ),
        "Analyze the Pollen" => s(
            &[
                "As an additional cost to cast this spell, you may collect evidence 8.",
                "Search your library for a basic land card. If evidence was collected, instead search your library for a creature or land card. Reveal that card, put it into your hand, then shuffle.",
            ],
            |d, _| {
                // Collect evidence 8: exile cards with total mana value 8 or greater from your
                // graveyard. The cast that collects it is kicked (its `kicked_spell`). The reveal
                // isn't modelled.
                let what = W5cM4What::GraveyardCard(W5cM4Kind::Any);
                cost(d, W5cM4Way::May, what, W5cM4Act::Exile, W5cM4Need::TotalManaValue(8));
                spell(d, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.kicked_spell = Some(Ability::new(vec![], vec![search(SearchFor::CreatureOrLand, SearchTo::Hand)]));
            },
        ),
        "Allosaurus Rider" => s(
            &[
                "You may exile two green cards from your hand rather than pay this spell's mana cost.",
                "Allosaurus Rider's power and toughness are each equal to 1 plus the number of lands you control.",
            ],
            |d, _| {
                let way = W5cM4Way::Alternative {
                    mana: ManaCost::default(),
                    your_turn: false,
                };
                let what = W5cM4What::HandCard(W5cM4Kind::Color(4));
                cost(d, way, what, W5cM4Act::Exile, W5cM4Need::Count(2));
                d.power = 1;
                d.toughness = 1;
                d.pt_lands = true;
            },
        ),
        "March of Otherworldly Light" => s(
            &[
                "As an additional cost to cast this spell, you may exile any number of white cards from your hand. This spell costs {2} less to cast for each card exiled this way.",
                "Exile target artifact, creature, or enchantment with mana value X or less.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta4.march_color = Some(0);
                let target = Filter {
                    mana_value_at_most_x: true,
                    ..ART_ENCH
                };
                spell(d, vec![target], vec![Effect::Exile(0)]);
            },
        ),
        "March of Wretched Sorrow" => s(
            &[
                "As an additional cost to cast this spell, you may exile any number of black cards from your hand. This spell costs {2} less to cast for each card exiled this way.",
                "March of Wretched Sorrow deals X damage to target creature or planeswalker and you gain X life.",
            ],
            |d, _| {
                d.lp_pb.w5c_meta4.march_color = Some(2);
                let effects = vec![
                    Effect::DamageX { to: Recipient::Target(0) },
                    Effect::LaneLpPa(LpPaEffect::GainLifeX),
                ];
                spell(d, vec![CREATURE_OR_PLANESWALKER], effects);
            },
        ),
        "Trinisphere" => s(
            &["As long as this artifact is untapped, each spell that would cost less than three mana to cast costs three mana to cast."],
            |d, _| d.lp_pb.w5c_meta4.trinisphere = true,
        ),
        "Ravenous Cosmozoan" => s(
            &["This spell costs {1} less to cast for each noncreature, nonland card in your graveyard."],
            |d, _| less_per(d, W5cM4Count::NoncreatureNonlandCardsInYourGraveyard, 1),
        ),
        "Huskburster Swarm" => s(
            &["This spell costs {1} less to cast for each creature card you own in exile and in your graveyard."],
            |d, _| less_per(d, W5cM4Count::CreatureCardsYouOwnInExileAndGraveyard, 1),
        ),
        "Hollow One" => s(
            &[
                "This spell costs {2} less to cast for each card you've cycled or discarded this turn.",
                "Cycling {2}",
            ],
            |d, _| {
                less_per(d, W5cM4Count::CardsCycledOrDiscardedThisTurn, 2);
                cycling(d, "{2}");
            },
        ),
        "Gran-Gran" => s(
            &[
                "Whenever Gran-Gran becomes tapped, draw a card, then discard a card.",
                "Noncreature spells you cast cost {1} less to cast as long as there are three or more Lesson cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::BecomesTapped, vec![], vec![draw(1), discard(1)]);
                let three = W3cDCond::W5cMeta4(W5cM4Cond::SubtypeCardsInYourGraveyard("Lesson", 3));
                let less = W3cDSpellCost::less(W3cDSpells::Noncreature, W3cDAmount::If(three, 1));
                d.mana_ext.w3c_d.spell_costs.push(less);
            },
        ),
        _ => None,
    }
}

pub const W5_META4_SCRIPTED: &[&str] = &[
    "Deadly Precision",
    "Stir Up Trouble",
    "Lightning Axe",
    "Countersculpt",
    "Lava Dart",
    "Twinned Vision",
    "Mine Collapse",
    "Familiar's Ruse",
    "Analyze the Pollen",
    "Allosaurus Rider",
    "March of Otherworldly Light",
    "March of Wretched Sorrow",
    "Trinisphere",
    "Ravenous Cosmozoan",
    "Huskburster Swarm",
    "Hollow One",
    "Gran-Gran",
];
