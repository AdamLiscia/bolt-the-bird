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
"Bounty Agent" => s(&["{T}, Sacrifice this creature: Destroy target legendary permanent that's an artifact, creature, or enchantment."], |d, _| {
    let legend = Filter { legendary_only: true, ..ART_ENCH };
    let n = activated(d, "", true, vec![legend], vec![Effect::Destroy(0)]);
    d.activated[n].sacrifice_self = true;
}),
"Triskelion" => s(&["This creature enters with three +1/+1 counters on it.", "Remove a +1/+1 counter from this creature: It deals 1 damage to any target."], |d, _| {
    d.enters_counters = Some((3, Condition::Always));
    let n = activated(d, "", false, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
    d.activated[n].remove_plus_counters = 1;
}),
"Mnemonic Wall" => s(&["When this creature enters, you may return target instant or sorcery card from your graveyard to your hand."], |d, _| {
    let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
    may(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
}),
"Floriferous Vinewall" => s(&["When this creature enters, look at the top six cards of your library. You may reveal a land card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."], |d, _| {
    let look = Effect::LookAtTop { n: 6, pick: Pick::Land, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
    on(d, When::Enters, vec![], vec![look]);
}),
"Skinthinner" => s(&["Morph {3}{B}{B}", "When this creature is turned face up, destroy target nonblack creature. It can't be regenerated."], |d, _| {
    d.morph = ManaCost::parse("{3}{B}{B}");
    let nonblack = Filter { not_color: Some(2), ..CREATURE };
    on(d, When::TurnedFaceUp, vec![nonblack], vec![Effect::DestroyNoRegen(0)]);
}),
"Riptide Survivor" => s(&["Morph {1}{U}{U}", "When this creature is turned face up, discard two cards, then draw three cards."], |d, _| {
    d.morph = ManaCost::parse("{1}{U}{U}");
    on(d, When::TurnedFaceUp, vec![], vec![discard(2), draw(3)]);
}),
// Bestow (CR 702.103) as Springheart Nantuko's: `CastAlternative`, targeting a creature.
"Boon Satyr" => s(&["Bestow {3}{G}{G}", "Enchanted creature gets +4/+2."], |d, _| {
    d.alt_cost = Some((ManaCost::parse("{3}{G}{G}").expect("cost"), 0));
    d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
    d.mana_ext.bestow = true;
    attached(d, false, 4, 2, Keywords::NONE);
}),
"Maestros Charm" => s(&["Choose one —", "• Look at the top five cards of your library. Put one of those cards into your hand and the rest into your graveyard.", "• Each opponent loses 3 life and you gain 3 life.", "• Maestros Charm deals 5 damage to target creature or planeswalker."], |d, _| {
    let look = Effect::LookAtTop { n: 5, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
    let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, Effect::GainLife { who: Who::You, n: 3 }];
    d.modes = vec![
        Ability::new(vec![], vec![look]),
        Ability::new(vec![], drain),
        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0))]),
    ];
}),
"Sanctuary Lockdown" => s(&["Humans you control get +1/+1.", "{2}, Tap two untapped Humans you control: Tap target creature an opponent controls."], |d, _| {
    lord(d, "Human");
    let n = activated(d, "{2}", false, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
    d.activated[n].tap_named_permanent = Some(Filter { subtype: Some("Human"), ..YOUR_CREATURE });
    d.activated[n].tap_named_count = 2;
}),
"Selesnya Eulogist" => s(&["{2}{G}: Exile target creature card from a graveyard, then populate."], |d, _| {
    let card = graveyard_cards(true, Controller::Any);
    activated(d, "{2}{G}", false, vec![card], vec![Effect::Exile(0), Effect::Populate]);
}),
"Cage of Hands" => s(&["Enchant creature", "Enchanted creature can't attack or block.", "{1}{W}: Return this Aura to its owner's hand."], |d, _| {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    d.zones.enchanted_cant_attack_or_block = true;
    attached(d, false, 0, 0, Keywords::NONE); // an empty static: the flag is read from static sources
    activated(d, "{1}{W}", false, vec![], vec![Effect::BounceSelf]);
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
    "Bounty Agent",
    "Triskelion",
    "Mnemonic Wall",
    "Floriferous Vinewall",
    "Skinthinner",
    "Riptide Survivor",
    "Boon Satyr",
    "Maestros Charm",
    "Sanctuary Lockdown",
    "Selesnya Eulogist",
    "Cage of Hands",
];
