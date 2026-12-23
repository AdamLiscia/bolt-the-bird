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
];
