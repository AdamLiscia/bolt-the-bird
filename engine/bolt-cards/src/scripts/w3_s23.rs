//! Cards push 3, Standard lane S23: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s23.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpPbEffect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Cryogen Relic" => s(&["When this artifact enters or leaves the battlefield, draw a card.", "{1}{U}, Sacrifice this artifact: Put a stun counter on up to one target tapped creature."], |d, _| {
on(d, When::Enters, vec![], vec![draw(1)]);
on(d, When::LeavesBattlefield, vec![], vec![draw(1)]);
// The target is already tapped (and must still be as it resolves), so only the counter is new.
let tapped = Filter { tapped_only: true, ..CREATURE };
let n = activated(d, "{1}{U}", false, vec![tapped], vec![Effect::TapAndStun(0)]);
d.activated[n].ability.min_targets = Some(0);
d.activated[n].sacrifice_self = true;
}),
        "Mechanozoa" => s(&["When this creature enters, tap target artifact or creature an opponent controls and put a stun counter on it.", "Warp {2}{U}"], |d, _| {
let target = Filter { artifacts: true, ..OPP_CREATURE };
on(d, When::Enters, vec![target], vec![Effect::TapAndStun(0)]);
d.warp = ManaCost::parse("{2}{U}");
}),
        "Red Tiger Mechan" => s(&["Warp {1}{R}"], |d, _| {
d.warp = ManaCost::parse("{1}{R}");
}),
        "Galactic Wayfarer" => s(&["When this creature enters, create a Lander token."], |d, t| {
on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.lander, n: 1 }]);
}),
        "Thawbringer" => s(&["When this creature enters or dies, surveil 1."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
on(d, When::Dies, vec![], vec![Effect::Surveil { n: 1 }]);
}),
        // The Saga back face as The True Scriptures'.
        "Jill, Shiva's Dominant // Shiva, Warden of Ice" => s(&["When Jill enters, return up to one other target nonland permanent to its owner's hand.", "{3}{U}{U}, {T}: Exile Jill, then return it to the battlefield transformed under its owner's control. Activate only as a sorcery.", "Back: I, II — Mesmerize — Target creature can't be blocked this turn.", "Back: III — Cold Snap — Tap all lands your opponents control. Exile Shiva, then return it to the battlefield ."], |d, _| {
let other = Filter { other: true, ..OPP_NONLAND.controlled_by(Controller::Any) };
d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
let n = activated(d, "{3}{U}{U}", true, vec![], vec![Effect::ExileSelfReturn { transformed: true }]);
d.activated[n].sorcery = true;
let b = d.back.as_mut().expect("Shiva, Warden of Ice");
for k in [1, 2] {
    let evade = Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE };
    chapter(b, k, Ability::new(vec![CREATURE], vec![evade]));
}
let snap = vec![Effect::TapOpponentsLands, Effect::ExileSelfReturn { transformed: false }];
chapter(b, 3, Ability::new(vec![], snap));
}),
        "Rosa, Resolute White Mage" => s(&["At the beginning of combat on your turn, put a +1/+1 counter on target creature you control. It gains lifelink until end of turn."], |d, _| {
let effects = vec![
    Effect::Counters { slot: 0, n: 1 },
    Effect::Grant { slot: 0, keywords: Keywords::LIFELINK },
];
on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], effects);
}),
        "Adelbert Steiner" => s(&["Adelbert Steiner gets +1/+1 for each Equipment you control."], |d, _| {
static_on(d, Scope::This, false, Keywords::NONE);
let s = d.statics.last_mut().expect("just added");
(s.power, s.toughness) = (1, 1);
s.scale = Some(Scale::PerYouControlSubtype("Equipment"));
}),
        // Job select as Black Mage's Rod's.
        "Dragoon's Lance" => s(&["Job select", "Equipped creature gets +1/+0 and is a Knight in addition to its other types.", "During your turn, equipped creature has flying.", "Gae Bolg — Equip {4}"], |d, t| {
on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))]);
attached(d, false, 1, 0, Keywords::NONE);
d.lp_b.equipped_subtype = Some("Knight");
attached(d, true, 0, 0, Keywords::FLYING);
equip(d, "{4}");
}),
        "Eject" => s(&["This spell can't be countered.", "Return target nonland permanent to its owner's hand.", "Draw a card."], |d, _| {
d.uncounterable = true;
spell(d, vec![OPP_NONLAND.controlled_by(Controller::Any)], vec![Effect::Bounce(0), draw(1)]);
}),
        // "One or two target creatures": two slots of one "target" word, at least one filled.
        "Opera Love Song" => s(&["Choose one —", "• Exile the top two cards of your library. You may play those cards until your next end step.", "• One or two target creatures each get +2/+0 until end of turn."], |d, _| {
let top = Effect::GrowPc(bolt_core::GrowPcEffect::ExileTopPlayableUntilNextEndStep);
let pump = |slot| Effect::Pump { slot, power: 2, toughness: 0 };
let mut two = Ability::new(vec![CREATURE, CREATURE], vec![pump(0), pump(1)]);
two.min_targets = Some(1);
modes(d, vec![Ability::new(vec![], vec![top, top]), two]);
}),
        "Lion Heart" => s(&["When this Equipment enters, it deals 2 damage to any target.", "Equipped creature gets +2/+1.", "Equip {2}"], |d, _| {
on(d, When::Enters, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
attached(d, false, 2, 1, Keywords::NONE);
equip(d, "{2}");
}),
        "Cloudbound Moogle" => s(&["When this creature enters, put a +1/+1 counter on target creature.", "Plainscycling {2}"], |d, _| {
on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false }, SearchTo::Hand)]);
d.activated[n].from_hand_discard = true;
d.activated[n].cycling = true;
}),
        // A Saga creature, as Summon: Bahamut.
        "Summon: Choco/Mog" => s(&["I, II, III, IV — Stampede! — Other creatures you control get +1/+0 until end of turn."], |d, _| {
for n in 1..=4 {
    let pump = Effect::PumpOthersAndGrant { power: 1, toughness: 0, keywords: Keywords::NONE };
    chapter(d, n, Ability::new(vec![], vec![pump]));
}
}),
        "Ahriman" => s(&["{3}, Sacrifice another creature or artifact: Draw a card."], |d, _| {
let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
d.activated[n].sacrifice_artifact_or_creature = true;
d.activated[n].sacrifice_another = true;
}),
        "Undercity Dire Rat" => s(&["Rat Tail — When this creature dies, create a Treasure token."], |d, t| {
on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
}),
        // As Fiery Annihilation.
        "Light of Judgment" => s(&["Light of Judgment deals 6 damage to target creature. Destroy up to one Equipment attached to that creature."], |d, _| {
let equipment = Filter { subtype: Some("Equipment"), attached_to_first_target: true, ..ARTIFACT };
let mut a = Ability::new(vec![CREATURE, equipment], vec![damage(6, Recipient::Target(0)), Effect::Destroy(1)]);
a.min_targets = Some(1);
d.spell = Some(a);
}),
        "Balamb T-Rexaur" => s(&["When this creature enters, you gain 3 life.", "Forestcycling {2}"], |d, _| {
on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::LandTypes { types: land_types(&["Forest"]), basic: false }, SearchTo::Hand)]);
d.activated[n].from_hand_discard = true;
d.activated[n].cycling = true;
}),
        "Loporrit Scout" => s(&["Whenever another creature you control enters, this creature gets +1/+1 until end of turn."], |d, _| {
on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
}),
        "Magic Pot" => s(&["When this creature dies, create a Treasure token.", "{2}, {T}: Exile target card from a graveyard."], |d, t| {
on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
activated(d, "{2}", true, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
}),
        "Guadosalam, Farplane Gateway" => s(&["This land enters tapped.", "{T}: Add {G} or {U}."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Blue, Color::Green]));
}),
        // Cycling for {X} as Shark Typhoon's.
        "Valor's Flagship" => s(&["Crew 3", "Cycling {X}{2}{W}", "When you cycle this card, create X 1/1 colorless Pilot creature tokens with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\""], |d, t| {
let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
d.activated[n].crew = 3;
let n = activated(d, "{X}{2}{W}", false, vec![], vec![draw(1)]);
d.activated[n].from_hand_discard = true;
d.activated[n].cycling = true;
on(d, When::YouCycleThis, vec![], vec![Effect::CreateTokensX { def: t.pilot }]);
}),
        "Mindspring Merfolk" => s(&["Exhaust — {X}{U}{U}, {T}: Draw X cards. Put a +1/+1 counter on each Merfolk creature you control."], |d, _| {
let effects = vec![Effect::DrawX, Effect::CountersOnYourSubtype("Merfolk")];
let n = activated(d, "{X}{U}{U}", true, vec![], effects);
d.activated[n].exhaust = true;
}),
        "Explosive Getaway" => s(&["Exile up to one target artifact or creature. Return it to the battlefield under its owner's control at the beginning of the next end step.", "Explosive Getaway deals 4 damage to each creature."], |d, _| {
let target = Filter { artifacts: true, ..CREATURE };
let blast = damage(4, Recipient::EachCreature { without_flying: false });
d.spell = Some(up_to(vec![target], vec![Effect::Flicker(0), blast]));
}),
        "Broadcast Rambler" => s(&["When this Vehicle enters, create a 1/1 colorless Thopter artifact creature token with flying.", "Crew 1"], |d, t| {
on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
d.activated[n].crew = 1;
}),
        // Three stun counters, one at a time, as Riverwheel Sweep.
        "Stall Out" => s(&["Tap target creature or Vehicle, then put three stun counters on it.", "Cycling {2}"], |d, _| {
let target = Filter { artifacts: true, grpc_creature_or_vehicle: true, ..CREATURE };
spell(d, vec![target], vec![Effect::TapAndStun(0), Effect::TapAndStun(0), Effect::TapAndStun(0)]);
let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
d.activated[n].from_hand_discard = true;
d.activated[n].cycling = true;
}),
        "Burner Rocket" => s(&["When this Vehicle enters, target creature you control gets +2/+0 and gains trample until end of turn.", "Crew 1"], |d, _| {
let effects = vec![
    Effect::Pump { slot: 0, power: 2, toughness: 0 },
    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
];
on(d, When::Enters, vec![YOUR_CREATURE], effects);
let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
d.activated[n].crew = 1;
}),
        "Mystic Archaeologist" => s(&["{3}{U}{U}: Draw two cards."], |d, _| {
activated(d, "{3}{U}{U}", false, vec![], vec![draw(2)]);
}),
        // As Darksteel Mutation.
        "Eaten by Piranhas" => s(&["Enchant creature", "Enchanted creature loses all abilities and is a black Skeleton creature with base power and toughness 1/1."], |d, _| {
d.aura = true;
d.spell = Some(Ability::new(vec![CREATURE], vec![]));
d.enchanted_creature_type_becomes = Some("Skeleton");
d.enchanted_card_types_become = Some(Types { creature: true, ..Types::default() });
attached(d, false, 0, 0, Keywords::NONE);
let s = d.statics.last_mut().expect("just added");
s.lose_abilities = true;
s.base_pt = Some((1, 1));
s.set_colors = Some([false, false, true, false, false]);
}),
        "Archway Angel" => s(&["When this creature enters, you gain 2 life for each Gate you control."], |d, _| {
let gain = LpPbEffect::PerSubtypeYouControl { sub: "Gate", mult: 2, e: &Effect::GainLife { who: Who::You, n: 0 } };
on(d, When::Enters, vec![], vec![Effect::LaneLpPb(gain)]);
}),
        // "A Gate you control": this creature is never a Gate, so "another" is the same.
        "Gateway Sneak" => s(&["Whenever a Gate you control enters, this creature can't be blocked this turn.", "Whenever this creature deals combat damage to a player, draw a card."], |d, _| {
on(d, When::AnotherYouControlEntersWithAnySubtype(&["Gate"]), vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
}),
        // As Galvanic Iteration's first line.
        "Teach by Example" => s(&["When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy."], |d, _| {
on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
spell(d, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(0)]);
}),
        "Bloodtithe Collector" => s(&["When this creature enters, if an opponent lost life this turn, each opponent discards a card."], |d, _| {
on_if(d, Condition::OpponentLostLifeThisTurn, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
}),
        "Moment of Triumph" => s(&["Target creature gets +2/+2 until end of turn. You gain 2 life."], |d, _| {
spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }, Effect::GainLife { who: Who::You, n: 2 }]);
}),
        "Skeleton Archer" => s(&["When this creature enters, it deals 1 damage to any target."], |d, _| {
on(d, When::Enters, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
}),
        "Wildheart Invoker" => s(&["{8}: Target creature gets +5/+5 and gains trample until end of turn."], |d, _| {
let effects = vec![
    Effect::Pump { slot: 0, power: 5, toughness: 5 },
    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
];
activated(d, "{8}", false, vec![CREATURE], effects);
}),
        _ => None,
    }
}

pub const W3_S23_SCRIPTED: &[&str] = &[
    "Cryogen Relic",
    "Mechanozoa",
    "Red Tiger Mechan",
    "Galactic Wayfarer",
    "Thawbringer",
    "Jill, Shiva's Dominant // Shiva, Warden of Ice",
    "Rosa, Resolute White Mage",
    "Adelbert Steiner",
    "Dragoon's Lance",
    "Eject",
    "Opera Love Song",
    "Lion Heart",
    "Cloudbound Moogle",
    "Summon: Choco/Mog",
    "Ahriman",
    "Undercity Dire Rat",
    "Light of Judgment",
    "Balamb T-Rexaur",
    "Loporrit Scout",
    "Magic Pot",
    "Guadosalam, Farplane Gateway",
    "Valor's Flagship",
    "Mindspring Merfolk",
    "Explosive Getaway",
    "Broadcast Rambler",
    "Stall Out",
    "Burner Rocket",
    "Mystic Archaeologist",
    "Eaten by Piranhas",
    "Archway Angel",
    "Gateway Sneak",
    "Teach by Example",
    "Bloodtithe Collector",
    "Moment of Triumph",
    "Skeleton Archer",
    "Wildheart Invoker",
];
