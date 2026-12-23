//! Cards push 3, Standard lane S13: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s13.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpPaEffect, LpPbEffect, S13Effect};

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
        "Canyon Crawler" => s(&["When this creature enters, create a Food token.", "Swampcycling {2}"], |d, t| {
on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::LandTypes { types: land_types(&["Swamp"]), basic: false }, SearchTo::Hand)]);
d.activated[n].from_hand_discard = true;
}),
        "Firebending Lesson" => s(&["Kicker {4}", "Firebending Lesson deals 2 damage to target creature. If this spell was kicked, it deals 5 damage to that creature instead."], |d, _| {
d.kicker = ManaCost::parse("{4}");
spell(d, vec![CREATURE], vec![Effect::Damage { amount: 2, kicked: Some(5), to: Recipient::Target(0) }]);
}),
        "Cat-Owl" => s(&["Whenever this creature attacks, untap target artifact or creature."], |d, _| {
on(d, When::Attacks, vec![Filter { artifacts: true, ..CREATURE }], vec![Effect::UntapTarget(0)]);
}),
        "Wandering Musicians" => s(&["Whenever this creature attacks, creatures you control get +1/+0 until end of turn."], |d, _| {
on(d, When::Attacks, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
}),
        "North Pole Gates" => s(&["This land enters tapped.", "{T}: Add {W} or {U}.", "{4}, {T}, Sacrifice this land: Draw a card."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
d.activated[n].sacrifice_self = true;
}),
        // The hand size and the draw as The Ten Rings'.
        "Doctor Octopus, Master Planner" => s(&["Other Villains you control get +2/+2.", "Your maximum hand size is eight.", "At the beginning of your end step, if you have fewer than eight cards in hand, draw cards equal to the difference."], |d, _| {
lord(d, "Villain");
let s = d.statics.last_mut().expect("just added");
(s.power, s.toughness) = (2, 2);
d.max_hand_size = 8;
on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::DrawUpToHandSize(8)]);
}),
        "The Death of Gwen Stacy" => s(&["I — Destroy target creature.", "II — Each player may discard a card. Each player who doesn't loses 3 life.", "III — Exile any number of target players' graveyards."], |d, _| {
chapter(d, 1, Ability::new(vec![CREATURE], vec![Effect::Destroy(0)]));
let lose = Effect::EachPlayerLosesUnless { life: 3, sacrifice: false };
chapter(d, 2, Ability::new(vec![], vec![lose]));
let players = per_player(Filter::PLAYER, bolt_core::LpPdSlot::EachUpTo);
let exile = per_slot(Filter::PLAYER, |k| Effect::ExileGraveyard { who: Who::TargetPlayer(k) });
chapter(d, 3, up_to(players, exile));
}),
        // The amounts are fixed as each trigger fires: Spiders attacking, damage dealt.
        "Spinneret and Spiderling" => s(&["Whenever you attack with two or more Spiders, put a +1/+1 counter on Spinneret and Spiderling.", "Whenever Spinneret and Spiderling deals 4 or more damage, exile the top card of your library. Until the end of your next turn, you may play that card."], |d, _| {
let two = vec![Effect::LaneLpPa(LpPaEffect::StopUnlessAmountAtLeast(2)), Effect::CountersSelf { n: 1 }];
on(d, When::LpUYourSubtypeAttackCount("Spider"), vec![], two);
let four = vec![Effect::LaneLpPa(LpPaEffect::StopUnlessAmountAtLeast(4)), Effect::ExileTopToPlayAll(1)];
on(d, When::DealsDamageAmount, vec![], four);
}),
        "Hobgoblin, Mantled Marauder" => s(&["Whenever you discard a card, Hobgoblin gets +2/+0 until end of turn."], |d, _| {
on(d, When::YouDiscard, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]);
}),
        "Wraith, Vicious Vigilante" => s(&["Fear Gas — Wraith can't be blocked."], |d, _| {
static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
}),
        "Inner Demons Gangsters" => s(&["Discard a card: This creature gets +1/+0 and gains menace until end of turn. Activate only as a sorcery."], |d, _| {
let effects = vec![Effect::PumpSelf { power: 1, toughness: 0 }, Effect::GrantSelf { keywords: Keywords::MENACE }];
let n = activated(d, "", false, vec![], effects);
d.activated[n].discard_any_card = true;
d.activated[n].sorcery = true;
}),
        "Angry Rabble" => s(&["Whenever you cast a spell with mana value 4 or greater, this creature deals 1 damage to each opponent.", "{5}{R}: Put two +1/+1 counters on this creature. Activate only as a sorcery."], |d, _| {
on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![damage(1, Recipient::EachOpponent)]);
let n = activated(d, "{5}{R}", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
d.activated[n].sorcery = true;
}),
        "Spider-Rex, Daring Dino" => s(&["Ward {2}"], |d, _| {
d.ward = ManaCost::parse("{2}");
}),
        "Sinister Hideout" => s(&["This land enters tapped.", "{T}: Add {U} or {B}.", "{4}, {T}: Surveil 1."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
activated(d, "{4}", true, vec![], vec![Effect::Surveil { n: 1 }]);
}),
        "Honor" => s(&["Put a +1/+1 counter on target creature.", "Draw a card."], |d, _| {
spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, draw(1)]);
}),
        "Sunstar Expansionist" => s(&["When this creature enters, if an opponent controls more lands than you, create a Lander token.", "Landfall — Whenever a land you control enters, this creature gets +1/+0 until end of turn."], |d, t| {
on_if(d, Condition::OpponentControlsMoreLands, vec![], vec![Effect::CreateToken { who: Who::You, def: t.lander, n: 1 }]);
on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
}),
        "Glacier Godmaw" => s(&["When this creature enters, create a Lander token.", "Landfall — Whenever a land you control enters, creatures you control get +1/+1 and gain vigilance and haste until end of turn."], |d, t| {
on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.lander, n: 1 }]);
let effects = vec![
    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
    Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE.with(Keywords::HASTE) },
];
on(d, When::LandYouControlEnters, vec![], effects);
}),
        "Seedship Agrarian" => s(&["Whenever this creature becomes tapped, create a Lander token.", "Landfall — Whenever a land you control enters, put a +1/+1 counter on this creature."], |d, t| {
on(d, When::BecomesTapped, vec![], vec![Effect::CreateToken { who: Who::You, def: t.lander, n: 1 }]);
on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
}),
        "The Spirit Oasis" => s(&["When The Spirit Oasis enters, draw a card for each Shrine you control.", "Whenever another Shrine you control enters, draw a card."], |d, _| {
let each = LpPbEffect::PerSubtypeYouControl { sub: "Shrine", mult: 1, e: &Effect::Draw { who: Who::You, n: 0 } };
on(d, When::Enters, vec![], vec![Effect::LaneLpPb(each)]);
on(d, When::AnotherYouControlEntersWithAnySubtype(&["Shrine"]), vec![], vec![draw(1)]);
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
    "Canyon Crawler",
    "Firebending Lesson",
    "Cat-Owl",
    "Wandering Musicians",
    "North Pole Gates",
    "Doctor Octopus, Master Planner",
    "The Death of Gwen Stacy",
    "Spinneret and Spiderling",
    "Hobgoblin, Mantled Marauder",
    "Wraith, Vicious Vigilante",
    "Inner Demons Gangsters",
    "Angry Rabble",
    "Spider-Rex, Daring Dino",
    "Sinister Hideout",
    "Honor",
    "Sunstar Expansionist",
    "Glacier Godmaw",
    "Seedship Agrarian",
    "The Spirit Oasis",
];
