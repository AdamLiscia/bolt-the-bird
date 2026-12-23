//! Cards push 3, Standard lane S13: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s13.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpPbEffect, S13Effect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Shinestriker" => s(&["Vivid — When this creature enters, draw cards equal to the number of colors among permanents you control."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::LaneS13(S13Effect::DrawPerColorAmongYourPermanents)]);
}),
        // Behold as Lys Alana Dignitary's.
        "Soulbright Seeker" => s(&["As an additional cost to cast this spell, behold an Elemental or pay {2}.", "{R}: Target creature you control gains trample until end of turn. If this is the third time this ability has resolved this turn, add {R}{R}{R}{R}."], |d, _| {
d.behold = Behold::OrPay(ManaCost { generic: 2, ..ManaCost::default() });
d.mana_ext.behold_subtype = Some("Elemental");
let effects = vec![
    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
    Effect::StopUnlessNthResolutionThisTurn(3),
    Effect::AddMana { color: Color::Red, n: 4 },
];
activated(d, "{R}", false, vec![YOUR_CREATURE], effects);
}),
        "Eclipsed Merrow" => s(&["When this creature enters, look at the top four cards of your library. You may reveal a Merfolk, Plains, or Island card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."], |d, _| {
let look = Effect::LookAtTop {
    n: 4,
    pick: Pick::SubtypesAny(&["Merfolk", "Plains", "Island"]),
    chosen_to: LookTo::Hand,
    rest_to: LookRest::BottomRandom,
};
on(d, When::Enters, vec![], vec![look]);
}),
        "Rooftop Percher" => s(&["Changeling", "When this creature enters, exile up to two target cards from graveyards. You gain 3 life."], |d, _| {
d.changeling = true;
let card = graveyard_cards(false, Controller::Any);
let exile = up_to(vec![card, card], vec![Effect::Exile(0), Effect::Exile(1), Effect::GainLife { who: Who::You, n: 3 }]);
d.triggers.push(Trigger { when: When::Enters, ability: exile });
}),
        "Sun-Dappled Celebrant" => s(&["Convoke"], |d, _| {
d.mana_ext.convoke = true;
}),
        "Stratosoarer" => s(&["When this creature enters, target creature gains flying until end of turn.", "Basic landcycling {1}{U}"], |d, _| {
on(d, When::Enters, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
let n = activated(d, "{1}{U}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
d.activated[n].from_hand_discard = true;
}),
        "Dream Seizer" => s(&["When this creature enters, you may blight 1. If you do, each opponent discards a card."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::MayBlightThen(1), Effect::Discard { who: Who::EachOpponent, n: 1 }]);
}),
        "Feed the Flames" => s(&["Feed the Flames deals 5 damage to target creature. If that creature would die this turn, exile it instead."], |d, _| {
spell(d, vec![CREATURE], vec![damage(5, Recipient::Target(0)), Effect::ExileIfDiesThisTurn(0)]);
}),
        "Gilt-Leaf's Embrace" => s(&["Enchant creature", "When this Aura enters, enchanted creature gains trample and indestructible until end of turn.", "Enchanted creature gets +2/+0."], |d, _| {
d.aura = true;
d.spell = Some(Ability::new(vec![CREATURE], vec![]));
on(d, When::Enters, vec![], vec![Effect::GrantAttached(Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE))]);
attached(d, false, 2, 0, Keywords::NONE);
}),
        "Feisty Spikeling" => s(&["Changeling", "During your turn, this creature has first strike."], |d, _| {
d.changeling = true;
static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
}),
        "Earth Kingdom Jailer" => s(&["When this creature enters, exile up to one target artifact, creature, or enchantment an opponent controls with mana value 3 or greater until this creature leaves the battlefield."], |d, _| {
let target = Filter { min_mana_value: Some(3), ..ART_ENCH.controlled_by(Controller::Opponent) };
d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![target], vec![Effect::ExileUntilSourceLeaves(0)]) });
}),
        // Trigger 2 is the "when you do".
        "Ty Lee, Artful Acrobat" => s(&["Prowess", "Whenever Ty Lee attacks, you may pay {1}. When you do, target creature can't block this turn."], |d, _| {
on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
let one = ManaCost { generic: 1, ..ManaCost::default() };
on(d, When::Attacks, vec![], vec![Effect::MayPay(one), Effect::Reflexive(2)]);
on(d, When::Never, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
}),
        "Foggy Swamp Spirit Keeper" => s(&["Whenever you draw your second card each turn, create a 1/1 colorless Spirit creature token with \"This token can't block or be blocked by non-Spirit creatures.\""], |d, t| {
on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_koh, n: 1 }]);
}),
        "Trusty Boomerang" => s(&["Equipped creature has \"{1}, {T}: Tap target creature. Return Trusty Boomerang to its owner's hand.\"", "Equip {1}"], |d, _| {
let n = activated(d, "{1}", false, vec![CREATURE], vec![Effect::Tap(0), Effect::BounceSelf]);
d.activated[n].granted_to_attached = true;
d.activated[n].tap_attached = true; // {T}: the equipped creature taps
equip(d, "{1}");
}),
        "Jeong Jeong's Deserters" => s(&["When this creature enters, put a +1/+1 counter on target creature."], |d, _| {
on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
}),
        "Octopus Form" => s(&["Target creature you control gets +1/+1 and gains hexproof until end of turn. Untap it."], |d, _| {
let effects = vec![
    Effect::Pump { slot: 0, power: 1, toughness: 1 },
    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
    Effect::UntapTarget(0),
];
spell(d, vec![YOUR_CREATURE], effects);
}),
        _ => None,
    }
}

pub const W3_S13_SCRIPTED: &[&str] = &[
    "Shinestriker",
    "Soulbright Seeker",
    "Eclipsed Merrow",
    "Rooftop Percher",
    "Sun-Dappled Celebrant",
    "Stratosoarer",
    "Dream Seizer",
    "Feed the Flames",
    "Gilt-Leaf's Embrace",
    "Feisty Spikeling",
    "Earth Kingdom Jailer",
    "Ty Lee, Artful Acrobat",
    "Foggy Swamp Spirit Keeper",
    "Trusty Boomerang",
    "Jeong Jeong's Deserters",
    "Octopus Form",
];
