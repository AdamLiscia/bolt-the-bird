//! Cards push 3, desktop lane D9: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d9.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
"Woodland Chasm" => s(&["This land enters tapped."], |d, _| {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
}),
"Carnage Altar" => s(&["{3}, Sacrifice a creature: Draw a card."], |d, _| {
    let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
    d.activated[n].sacrifice_creature = true;
}),
// Its first ability is ward {2} written out (CR 702.21a).
"Frost Titan" => s(&["Whenever this creature becomes the target of a spell or ability an opponent controls, counter that spell or ability unless its controller pays {2}.", "Whenever this creature enters or attacks, tap target permanent. It doesn't untap during its controller's next untap step."], |d, _| {
    d.ward = ManaCost::parse("{2}");
    let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
    on(d, When::Enters, vec![permanent], vec![Effect::TapFreeze(0)]);
    on(d, When::Attacks, vec![permanent], vec![Effect::TapFreeze(0)]);
}),
// "Partner—Character select" is deck building only (CR 702.124).
"April O'Neil, Live on the Scene" => s(&["Whenever a Mutant, Ninja, or Turtle you control enters, investigate.", "Partner—Character select"], |d, t| {
    let clue = Effect::Investigate { def: t.clue, n: 1 };
    on(d, When::AnotherYouControlEntersWithAnySubtype(&["Mutant", "Ninja", "Turtle"]), vec![], vec![clue]);
}),
"Mirror of Galadriel" => s(&["{5}, {T}: Scry 1, then draw a card. This ability costs {1} less to activate for each legendary creature you control."], |d, _| {
    let n = activated(d, "{5}", true, vec![], vec![Effect::Scry { n: 1 }, draw(1)]);
    d.activated[n].less_per_legendary_creature = true;
}),
"Notion Rain" => s(&["Surveil 2, then draw two cards. Notion Rain deals 2 damage to you."], |d, _| {
    spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(2), damage(2, Recipient::You)]);
}),

        _ => None,
    }
}

/// Every card this lane scripts (one name per line).
pub const W3_D9_SCRIPTED: &[&str] = &[
    "Woodland Chasm",
    "Carnage Altar",
    "Frost Titan",
    "April O'Neil, Live on the Scene",
    "Mirror of Galadriel",
    "Notion Rain",
];
