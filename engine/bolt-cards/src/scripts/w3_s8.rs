//! Cards push 3, Standard lane S8: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s8.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbManaUse, S13Effect, Suppression};

fn g13(e: bolt_core::G13Effect) -> Effect {
    Effect::LaneLpPb(bolt_core::LpPbEffect::G13(e))
}

/// Station (CR 702.184), as Hearthhull's (trc_ta).
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// "[Basic / Plains / ...] landcycling {cost}".
fn landcycling(d: &mut CardDef, cost: &str, what: SearchFor) {
    let n = activated(d, cost, false, vec![], vec![search(what, SearchTo::Hand)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

/// Prepare (game/prepare.rs): the spell half, cast as a copy while prepared.
fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

fn you_gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "Target opponent".
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
/// "Target nonland permanent".
const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
// The granted trigger, once for each artifact creature you control (as Sharding Sphinx).
"Antagonist Incorporator" => s(&["Artifact creatures you control have \"Whenever this creature deals combat damage to a player, you may pay {1}. If you do, create a 1/1 colorless Borg artifact creature token.\""], |d, t| {
let borg = Effect::CreateToken { who: Who::You, def: t.grown("borg_1_1_artifact"), n: 1 };
let one = ManaCost::parse("{1}").expect("cost");
on(d, When::YourArtifactCreatureDealsCombatDamageToPlayer, vec![], vec![Effect::MayPay(one), borg]);
}),
"Grand Nagus Zek" => s(&["Grand Nagus Zek gets +1/+1 for each Treasure you control.", "Whenever another creature dies, create a Treasure token. This ability triggers only once each turn."], |d, t| {
static_on(d, Scope::This, false, Keywords::NONE);
let st = d.statics.last_mut().expect("just added");
st.power = 1;
st.toughness = 1;
st.scale = Some(Scale::PerYouControlSubtype("Treasure"));
on(d, When::OtherCreaturesDieOnceEachTurn, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
}),
"U.S.S. Discovery, at Black Alert" => s(&["Whenever U.S.S. Discovery enters or attacks, discover 5.", "Station", "6+ | Flying"], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Discover(5)]);
on(d, When::Attacks, vec![], vec![Effect::Discover(5)]);
station(d, 6);
d.keywords = d.keywords.with(Keywords::FLYING);
}),
"Commander Raffi Musiker" => s(&["When Commander Musiker enters, choose one —", "• Exile up to one target card from a graveyard. You gain 2 life.", "• Investigate. You lose 2 life."], |d, t| {
on_modal(d, When::Enters, None, vec![
    up_to(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0), you_gain(2)]),
    Ability::new(vec![], vec![Effect::Investigate { def: t.clue, n: 1 }, Effect::LoseLife { who: Who::You, n: 2 }]),
]);
}),
"Resistance Is Futile" => s(&["Choose one —", "• Destroy target nonartifact creature.", "• Return target artifact creature card with mana value 3 or less from your graveyard to the battlefield."], |d, _| {
let artifact_card = Filter { artifact_cards: true, max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
modes(d, vec![
    Ability::new(vec![Filter { nonartifact: true, ..CREATURE }], vec![Effect::Destroy(0)]),
    Ability::new(vec![artifact_card], vec![Effect::Reanimate(0)]),
]);
}),
"Red Alert!" => s(&["This spell costs {2} less to cast if a creature is attacking you.", "Creatures you control get +2/+0 until end of turn."], |d, _| {
d.reduction = Some(Reduction::LpPdIfCreatureAttackingYou(2));
spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 0 }]);
}),
"Phlox, Unorthodox Doctor" => s(&["Whenever a creature you control with a counter on it deals combat damage to a player, draw a card."], |d, _| {
on(d, When::YourCreatureWithCounterDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
}),
"Isolinear Processor" => s(&["{T}: Add {C}. Spend this mana only to cast an artifact spell or activate an ability of an artifact source.", "{2}, {T}: Draw a card, then discard a card."], |d, _| {
d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
d.lp_pb.mana_only_for = Some(LpPbManaUse::ArtifactSpellsOrAbilities);
activated(d, "{2}", true, vec![], vec![draw(1), discard(1)]);
}),
"Cloistered Telepath" => s(&["When this creature enters, draw a card, then discard a card."], |d, _| {
on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
}),
"Battle-Scarred Survivalist" => s(&["Whenever another creature dies, put a +1/+1 counter on this creature. This ability triggers only once each turn."], |d, _| {
on(d, When::OtherCreaturesDieOnceEachTurn, vec![], vec![Effect::CountersSelf { n: 1 }]);
}),
// Its trigger always resolves in the turn it died, so rechecking the turn changes nothing.
"Starfleet Security" => s(&["When this creature dies during your turn, investigate."], |d, t| {
conditional(d, When::Dies, Condition::YourTurn, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
}),
"Class-F Shuttlecraft" => s(&["{T}: Add one mana of any color.", "Station", "6+ | Flying, vigilance"], |d, _| {
d.mana = Some(ManaSource::of(&Color::ALL));
station(d, 6);
d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
}),
"Ferenginar" => s(&["This land enters tapped.", "When this land enters, you gain 1 life.", "{T}: Add {B} or {G}."], |d, _| {
gain_land(d, Color::Black, Color::Green);
}),
"Simulacrum Shaper" => s(&["When this creature enters, you may search your library for a basic land card, put that card onto the battlefield tapped, then shuffle.", "When this creature dies, draw a card."], |d, _| {
may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
on(d, When::Dies, vec![], vec![draw(1)]);
}),
"Stinging Vitriol" => s(&["Stinging Vitriol deals 2 damage to target opponent. That player reveals their hand. You choose a nonland card from it. They discard that card."], |d, _| {
spell(d, vec![OPPONENT], vec![damage(2, Recipient::Target(0)), Effect::ChooseDiscard { slot: 0 }]);
}),
"Lyra, Archangel of Dawn" => s(&["Whenever you gain life, put a +1/+1 counter on each Angel you control."], |d, _| {
on(d, When::YouGainLife, vec![], vec![Effect::CountersOnYourSubtype("Angel")]);
}),
"Karn, Argent Defender" => s(&["Artifacts and creatures entering the battlefield don't cause abilities to trigger."], |d, _| {
d.suppresses_triggers = Some(Suppression::ArtifactsOrCreaturesEntering);
}),
// Becoming prepared while already prepared does nothing, so the "if" needs no check of its own.
"Stingerquill Voxmancer // Vicious Verse" => s(&["At the beginning of your upkeep, if this creature isn't prepared, it becomes prepared."], |d, _| {
prepare(d, "Vicious Verse", "{B/R}", Ability::new(vec![OPPONENT], vec![damage(1, Recipient::Target(0))]));
on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
}),
// As Kyodai's per-opponent slots: up to one target creature for each opponent.
"Hapatra, the Desert Frost" => s(&["When Hapatra enters, for each opponent, tap up to one target creature that player controls. Put a stun counter on each of those creatures.", "{2}{U}: Untap target creature."], |d, _| {
let slots = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
d.triggers.push(Trigger { when: When::Enters, ability: up_to(slots, per_slot(OPP_CREATURE, Effect::TapAndStun)) });
activated(d, "{2}{U}", false, vec![CREATURE], vec![Effect::UntapTarget(0)]);
}),
"Blossom-Blessed Angel // Seed Suture" => s(&["This creature enters prepared."], |d, _| {
let seed = Ability::new(vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, you_gain(1)]);
prepare(d, "Seed Suture", "{G/W}", seed);
d.prepare.enters_prepared = true;
}),
"Last Gasp" => s(&["Target creature gets -3/-3 until end of turn."], |d, _| {
spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -3, toughness: -3 }]);
}),
"Artifist Acumen" => s(&["Creatures you control gain first strike until end of turn.", "Draw a card."], |d, _| {
spell(d, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::FIRST_STRIKE }, draw(1)]);
}),
"Skilled Battlecarver" => s(&["During your turn, this creature has first strike.", "{1}{R}: This creature gets +1/+0 until end of turn."], |d, _| {
static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
activated(d, "{1}{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
}),
"Something Worth Saving" => s(&["Mill four cards. You may put a permanent card from among them into your hand. You gain 1 life."], |d, _| {
spell(d, vec![], vec![Effect::LaneS13(S13Effect::MillMayReturnPermanent(4)), you_gain(1)]);
}),
"Keeper of the Quiet Hour" => s(&["When this creature enters, empower Jace 2."], |d, t| {
on(d, When::Enters, vec![], vec![g13(bolt_core::G13Effect::EmpowerJace { n: 2, def: t.grown("jace_empower") })]);
}),
"Ravenhill Flock" => s(&["Whenever you draw a card, put a +1/+1 counter on this creature."], |d, _| {
on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
}),
"Old Thrush" => s(&["When this creature enters, you gain 2 life. You may search your library for a basic land card, reveal it, then shuffle and put that card on top."], |d, _| {
on(d, When::Enters, vec![], vec![you_gain(2), Effect::MayContinue, search(SearchFor::BasicLand, SearchTo::Top)]);
}),
"Thorin's Last Stand" => s(&["Choose one —", "• Creatures you control get +2/+1 until end of turn.", "• Destroy target artifact or enchantment. You gain 2 life."], |d, _| {
modes(d, vec![
    Ability::new(vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 1 }]),
    Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), you_gain(2)]),
]);
}),
"Crude Bent Blade" => s(&["When this Equipment enters, target opponent sacrifices a creature of their choice.", "Equipped creature gets +2/+1.", "Equip {2}"], |d, _| {
on(d, When::Enters, vec![OPPONENT], vec![Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 }]);
attached(d, false, 2, 1, Keywords::NONE);
equip(d, "{2}");
}),
"Stony-Voiced Goblins" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
}),
"Smaug, the Great Calamity // Spew Flame" => s(&["Omen: Spew Flame deals 5 damage to target creature."], |d, _| {
omen(d, Ability::new(vec![CREATURE], vec![damage(5, Recipient::Target(0))]));
d.adventure = true;
}),
// "One or both": each mode alone, or both together, as Crush Contraband.
"Epic Fight" => s(&["Choose one or both —", "• Double target creature's power and toughness until end of turn.", "• Target creature you control fights target creature an opponent controls."], |d, _| {
modes(d, vec![
    Ability::new(vec![CREATURE], vec![Effect::DoublePowerToughness(0)]),
    Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]),
    Ability::new(
        vec![CREATURE, YOUR_CREATURE, OPP_CREATURE],
        vec![Effect::DoublePowerToughness(0), Effect::FightBetween { a: 1, b: 2 }],
    ),
]);
}),
"Kree Commandos" => s(&["Prowess"], |d, _| {
on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
}),
"Giant-Sized Flying Ant" => s(&["When this creature enters, choose one —", "• Tap target nonland permanent.", "• Untap target nonland permanent."], |d, _| {
on_modal(d, When::Enters, None, vec![
    Ability::new(vec![NONLAND], vec![Effect::Tap(0)]),
    Ability::new(vec![NONLAND], vec![Effect::UntapTarget(0)]),
]);
}),
"Decoy Ploy" => s(&["Choose one or both —", "• Return target Villain card from your graveyard to your hand.", "• Return target Hero card from your graveyard to your hand."], |d, _| {
let villain = Filter { subtype: Some("Villain"), ..graveyard_cards(false, Controller::You) };
let hero = Filter { subtype: Some("Hero"), ..graveyard_cards(false, Controller::You) };
modes(d, vec![
    Ability::new(vec![villain], vec![Effect::Bounce(0)]),
    Ability::new(vec![hero], vec![Effect::Bounce(0)]),
    Ability::new(vec![villain, hero], vec![Effect::Bounce(0), Effect::Bounce(1)]),
]);
}),
"Roxxon Brutes" => s(&["Whenever you draw your second card each turn, put a +1/+1 counter on target creature.", "Basic landcycling {2}"], |d, _| {
on(d, When::YouDrawSecond, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
landcycling(d, "{2}", SearchFor::BasicLand);
}),
// "Target creature" and "target land you control" are separate targets, so one land creature may be both (CR 601.2c).
"Genesis Effect" => s(&["Genesis Effect deals 6 damage to target creature. Destroy target land you control. Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\""], |d, t| {
let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
let planet = Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 };
spell(d, vec![CREATURE, land], vec![damage(6, Recipient::Target(0)), Effect::Destroy(1), planet]);
}),
// As Ichormoon Gauntlet. MaySacrificeAnother leaves out the planeswalker itself, which matters only if it's a creature.
"Way of the Deathbringer" => s(&["When Way of the Deathbringer enters, empower Jace 5.", "Planeswalkers you control have \"[−2]: You may sacrifice a creature. If you do, create a 4/4 green Beast creature token with trample.\""], |d, t| {
on(d, When::Enters, vec![], vec![g13(bolt_core::G13Effect::EmpowerJace { n: 5, def: t.grown("jace_empower") })]);
let beast = Effect::CreateToken { who: Who::You, def: t.grown("beast_4_4_green_trample"), n: 1 };
d.your_planeswalkers_have_loyalty = vec![(-2, Ability::new(vec![], vec![Effect::MaySacrificeAnother, beast]))];
}),
"Black Panther, Vanguard" => s(&["Whenever another nontoken Hero you control enters, choose one —", "• Create a 1/1 white Soldier creature token.", "• Creatures you control get +1/+1 until end of turn."], |d, t| {
on_modal(d, When::AnotherNontokenPermanentYouControlEntersWithSubtype("Hero"), None, vec![
    Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("soldier_1_1_white"), n: 1 }]),
    Ability::new(vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]),
]);
}),
_ => None,
}
}

pub const W3_S8_SCRIPTED: &[&str] = &[
    "Antagonist Incorporator",
    "Grand Nagus Zek",
    "U.S.S. Discovery, at Black Alert",
    "Commander Raffi Musiker",
    "Resistance Is Futile",
    "Red Alert!",
    "Phlox, Unorthodox Doctor",
    "Isolinear Processor",
    "Cloistered Telepath",
    "Battle-Scarred Survivalist",
    "Starfleet Security",
    "Class-F Shuttlecraft",
    "Ferenginar",
    "Simulacrum Shaper",
    "Stinging Vitriol",
    "Lyra, Archangel of Dawn",
    "Karn, Argent Defender",
    "Stingerquill Voxmancer // Vicious Verse",
    "Hapatra, the Desert Frost",
    "Blossom-Blessed Angel // Seed Suture",
    "Last Gasp",
    "Artifist Acumen",
    "Skilled Battlecarver",
    "Something Worth Saving",
    "Keeper of the Quiet Hour",
    "Ravenhill Flock",
    "Old Thrush",
    "Thorin's Last Stand",
    "Crude Bent Blade",
    "Stony-Voiced Goblins",
    "Smaug, the Great Calamity // Spew Flame",
    "Epic Fight",
    "Kree Commandos",
    "Giant-Sized Flying Ant",
    "Decoy Ploy",
    "Roxxon Brutes",
    "Genesis Effect",
    "Way of the Deathbringer",
    "Black Panther, Vanguard",
];
