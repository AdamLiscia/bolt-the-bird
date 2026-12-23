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
"Sentinel Sliver" => s(&["Sliver creatures you control have vigilance."], |d, _| {
    static_on(d, Scope::This, false, Keywords::VIGILANCE);
    static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::VIGILANCE);
}),
"Wydwen, the Biting Gale" => s(&["{U}{B}, Pay 1 life: Return Wydwen to its owner's hand."], |d, _| {
    let n = activated(d, "{U}{B}", false, vec![], vec![Effect::BounceSelf]);
    d.activated[n].life = 1;
}),
"Embodiment of Insight" => s(&["Land creatures you control have vigilance.", "Landfall — Whenever a land you control enters, you may have target land you control become a 3/3 Elemental creature with haste until end of turn. It's still a land."], |d, _| {
    static_on(d, Scope::YourLandCreatures, false, Keywords::VIGILANCE);
    let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
    let become_ = Effect::SlotBecomesCreatureUntilEot { slot: 0, power: 3, toughness: 3, subtype: "Elemental", keywords: Keywords::HASTE };
    may(d, When::LandYouControlEnters, vec![land], vec![become_]);
}),
"Laser Screwdriver" => s(&["{T}: Add one mana of any color.", "{1}, {T}: Tap target artifact.", "{2}, {T}: Surveil 1.", "{3}, {T}: Goad target creature."], |d, _| {
    d.mana = Some(ManaSource::of(&Color::ALL));
    activated(d, "{1}", true, vec![ARTIFACT], vec![Effect::Tap(0)]);
    activated(d, "{2}", true, vec![], vec![Effect::Surveil { n: 1 }]);
    activated(d, "{3}", true, vec![CREATURE], vec![Effect::Goad(0)]);
}),
"Conclave Evangelist" => s(&["Myriad", "Whenever this creature deals combat damage to a player, create a token that's a copy of this creature."], |d, _| {
    d.mana_ext.myriad = 1;
    let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
    on(d, When::DealsCombatDamageToPlayer, vec![], vec![copy]);
}),
"Gryff's Boon" => s(&["Enchant creature", "Enchanted creature gets +1/+0 and has flying.", "{3}{W}: Return this card from your graveyard to the battlefield attached to target creature. Activate only as a sorcery."], |d, _| {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, 1, 0, Keywords::FLYING);
    let n = activated(d, "{3}{W}", false, vec![CREATURE], vec![Effect::ReturnSelfFromGraveyard, Effect::Attach { slot: 0 }]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}),
"Cosmic Crucible" => s(&["At the beginning of your first main phase, add four mana in any combination of colors.", "Whenever you cast a noncreature spell, you may copy it. You may choose new targets for the copy. Do this only once each turn."], |d, _| {
    // Each is one mana of any color in the pool: together, any combination.
    on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::AddManaAnyColor; 4]);
    let copy = vec![Effect::StopIfDoneThisTurn, Effect::MayContinue, Effect::MarkDoneThisTurn, Effect::CopyExtraSpell];
    on(d, When::YouCastNoncreatureMvAtLeast(0), vec![], copy);
}),
"Svyelun of Sea and Sky" => s(&["Svyelun has indestructible as long as you control at least two other Merfolk.", "Whenever Svyelun attacks, draw a card.", "Other Merfolk you control have ward {1}."], |d, _| {
    static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
    // Two others and itself.
    d.statics.last_mut().expect("just pushed").condition = Some(StaticCondition::LpPbControlSubtypeAtLeast("Merfolk", 3));
    on(d, When::Attacks, vec![], vec![draw(1)]);
    d.lp_pa.others_subtype_ward = Some(("Merfolk", 1));
}),
"Redcap Gutter-Dweller" => s(&["When this creature enters, create two 1/1 black Rat creature tokens with \"This token can't block.\"", "At the beginning of your upkeep, you may sacrifice another creature. If you do, put a +1/+1 counter on this creature and exile the top card of your library. You may play that card this turn."], |d, t| {
    on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.rat_cant_block, n: 2 }]);
    let effects = vec![Effect::MaySacrificeAnother, Effect::CountersSelf { n: 1 }, Effect::ExileTopToPlayThisTurn(1)];
    on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
}),
// X is chosen as it's cast, as Firestorm's; the second target is optional.
"Channeled Force" => s(&["As an additional cost to cast this spell, discard X cards.", "Target player draws X cards. Channeled Force deals X damage to up to one target creature or planeswalker."], |d, _| {
    d.gr_pc.x_is_discard_count = true;
    let mut a = Ability::new(vec![Filter::PLAYER, CREATURE_OR_PLANESWALKER], vec![Effect::DrawXTarget(0), Effect::DamageX { to: Recipient::Target(1) }]);
    a.min_targets = Some(1);
    d.spell = Some(a);
}),
"Surgehacker Mech" => s(&["When this Vehicle enters, it deals damage equal to twice the number of Vehicles you control to target creature or planeswalker an opponent controls.", "Crew 4"], |d, _| {
    let theirs = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
    let hit = LpPbEffect::PerSubtypeYouControl { sub: "Vehicle", mult: 2, e: &Effect::DamageX { to: Recipient::Target(0) } };
    on(d, When::Enters, vec![theirs], vec![Effect::LaneLpPb(hit)]);
    let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[n].crew = 4;
}),
"Hoverguard Sweepers" => s(&["When this creature enters, you may return up to two target creatures to their owners' hands."], |d, _| {
    let bounce = vec![Effect::Bounce(0), Effect::Bounce(1)];
    d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE; 2], bounce) });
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
    "Sentinel Sliver",
    "Wydwen, the Biting Gale",
    "Embodiment of Insight",
    "Laser Screwdriver",
    "Conclave Evangelist",
    "Gryff's Boon",
    "Cosmic Crucible",
    "Svyelun of Sea and Sky",
    "Redcap Gutter-Dweller",
    "Channeled Force",
    "Surgehacker Mech",
    "Hoverguard Sweepers",
];
