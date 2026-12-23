//! Cards push 3, Standard lane S11: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s11.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpBEffect, LpNEffect, LpPaEffect, LpPcEffect, LpPdSlot, S13Effect};

/// "Artifact or creature", anyone's.
const ARTIFACT_OR_CREATURE: Filter = Filter {
    artifacts: true,
    ..Filter::CREATURE
};

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn cost(c: &str) -> ManaCost {
    ManaCost::parse(c).expect("cost")
}

/// Look at the top `n` cards; you may put one matching `pick` into `to`, the rest on the bottom in a random order.
fn dig(n: u8, pick: Pick, to: LookTo) -> Effect {
    Effect::LookAtTop {
        n,
        pick,
        chosen_to: to,
        rest_to: LookRest::BottomRandom,
    }
}

/// "Exhaust — [cost]: [effects]".
fn exhaust(d: &mut CardDef, c: &str, effects: Vec<Effect>) {
    let n = activated(d, c, false, vec![], effects);
    d.activated[n].exhaust = true;
}

/// Job select, and "is a [sub] in addition to its other types" (Black Mage's Rod).
fn job(d: &mut CardDef, hero: usize, sub: &'static str, power: i32, toughness: i32, equip_cost: &str) {
    on(
        d,
        When::Enters,
        vec![],
        vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(hero))],
    );
    attached(d, false, power, toughness, Keywords::NONE);
    d.lp_b.equipped_subtype = Some(sub);
    equip(d, equip_cost);
}

/// Earthbend `n` on target slot `slot`; `earthbend_return` must be called once after the card's other triggers.
fn earthbend(slot: u8, n: u8) -> Effect {
    Effect::LaneLpPa(LpPaEffect::Earthbend { slot, n })
}

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped" (as Badgermole Cub).
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(
        d,
        When::Never,
        vec![],
        vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)],
    );
}

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

const ANY_CREATURE: Pick = Pick::CreaturePowerAtMost(i32::MAX);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
"Dundoolin Weaver" => s(&["When this creature enters, if you control three or more creatures, return target permanent card from your graveyard to your hand."], |d, _| {
let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
conditional(d, When::Enters, Condition::LpJControlCreaturesAtLeast(3), vec![card], vec![Effect::Bounce(0)]);
}),
"Eclipsed Boggart" => s(&["When this creature enters, look at the top four cards of your library. You may reveal a Goblin, Swamp, or Mountain card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."], |d, _| {
on(d, When::Enters, vec![], vec![dig(4, Pick::SubtypesAny(&["Goblin", "Swamp", "Mountain"]), LookTo::Hand)]);
}),
"Voracious Tome-Skimmer" => s(&["Whenever you cast a spell during an opponent's turn, you may pay 1 life. If you do, draw a card."], |d, _| {
on(d, When::YouCastOnOpponentsTurn, vec![], vec![Effect::MayPayLife(1), draw(1)]);
}),
"Shore Lurker" => s(&["When this creature enters, surveil 1."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
}),
"Kulrath Mystic" => s(&["Whenever you cast a spell with mana value 4 or greater, this creature gets +2/+0 and gains vigilance until end of turn."], |d, _| {
let fx = vec![Effect::PumpSelf { power: 2, toughness: 0 }, Effect::GrantSelf { keywords: Keywords::VIGILANCE }];
on(d, When::LpPbYouCastMvAtLeast(4), vec![], fx);
}),
"Blighted Blackthorn" => s(&["Whenever this creature enters or attacks, you may blight 2. If you do, you draw a card and lose 1 life."], |d, _| {
for when in [When::Enters, When::Attacks] {
    on(d, when, vec![], vec![Effect::MayBlightThen(2), draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
}
}),
"Tweeze" => s(&["Tweeze deals 3 damage to any target. You may discard a card. If you do, draw a card."], |d, _| {
spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), Effect::MayDiscardToDraw]);
}),
"Stoic Grove-Guide" => s(&["{1}{B/G}, Exile this card from your graveyard: Create a 2/2 black and green Elf creature token. Activate only as a sorcery."], |d, t| {
renew(d, "{1}{B/G}", vec![], vec![token(t.elf_black_green, 1)]);
}),
"Appa, Loyal Sky Bison" => s(&["Whenever Appa enters or attacks, choose one —", "• Target creature you control gains flying until end of turn.", "• Airbend another target nonland permanent you control."], |d, _| {
let mine = Filter { controller: Controller::You, other: true, ..OPP_NONLAND };
for when in [When::Enters, When::Attacks] {
    let fly = Effect::Grant { slot: 0, keywords: Keywords::FLYING };
    let m = vec![
        Ability::new(vec![YOUR_CREATURE], vec![fly]),
        Ability::new(vec![mine], vec![Effect::LaneLpPc(LpPcEffect::AirbendSlot(0))]),
    ];
    on_modal(d, when, None, m);
}
}),
"Master Piandao" => s(&["Whenever Master Piandao attacks, look at the top four cards of your library. You may reveal an Ally, Equipment, or Lesson card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."], |d, _| {
on(d, When::Attacks, vec![], vec![dig(4, Pick::SubtypesAny(&["Ally", "Equipment", "Lesson"]), LookTo::Hand)]);
}),
// The delayed trigger as End-Blaze Epiphany's; it targets the land as it goes on the stack.
"Fatal Fissure" => s(&["Choose target creature. When that creature dies this turn, you earthbend 4."], |d, _| {
spell(d, vec![CREATURE], vec![Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: 0 }]);
on(d, When::Never, vec![YOUR_LAND], vec![earthbend(0, 4)]);
earthbend_return(d);
}),
"Ozai's Cruelty" => s(&["Ozai's Cruelty deals 2 damage to target player. That player discards two cards."], |d, _| {
let fx = vec![damage(2, Recipient::Target(0)), Effect::Discard { who: Who::TargetPlayer(0), n: 2 }];
spell(d, vec![Filter::PLAYER], fx);
}),
// Firebending 2 as Ozai, the Phoenix King's. Zhao himself has left as he's sacrificed, so "another" holds.
"Zhao, Ruthless Admiral" => s(&["Firebending 2", "Whenever you sacrifice another permanent, creatures you control get +1/+0 until end of turn."], |d, _| {
on(d, When::Attacks, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }]);
on(d, When::YouSacrifice, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
}),
"Curious Farm Animals" => s(&["When this creature dies, you gain 3 life.", "{2}, Sacrifice this creature: Destroy up to one target artifact or enchantment."], |d, _| {
on(d, When::Dies, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
let n = activated(d, "{2}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
d.activated[n].sacrifice_self = true;
d.activated[n].ability.min_targets = Some(0);
}),
"Water Tribe Captain" => s(&["{5}: Creatures you control get +1/+1 until end of turn."], |d, _| {
activated(d, "{5}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
}),
"It'll Quench Ya!" => s(&["Counter target spell unless its controller pays {2}."], |d, _| {
spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 2, 2)]);
}),
"Merchant of Many Hats" => s(&["{2}{B}: Return this card from your graveyard to your hand."], |d, _| {
let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
d.activated[n].from_graveyard = true;
}),
"Badgermole" => s(&["When this creature enters, earthbend 2.", "Creatures you control with +1/+1 counters on them have trample."], |d, _| {
on(d, When::Enters, vec![YOUR_LAND], vec![earthbend(0, 2)]);
earthbend_return(d);
static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
}),
"Pretending Poxbearers" => s(&["When this creature dies, create a 1/1 white Ally creature token."], |d, t| {
on(d, When::Dies, vec![], vec![token(t.grown("ally_1_1_white"), 1)]);
}),
"Kyoshi Village" => s(&["This land enters tapped.", "{T}: Add {G} or {W}.", "{4}, {T}, Sacrifice this land: Draw a card."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
d.activated[n].sacrifice_self = true;
}),
"Web of Life and Destiny" => s(&["Convoke", "At the beginning of combat on your turn, look at the top five cards of your library. You may put a creature card from among them onto the battlefield. Put the rest on the bottom of your library in a random order."], |d, _| {
d.mana_ext.convoke = true;
on(d, When::BeginCombatYourTurn, vec![], vec![dig(5, ANY_CREATURE, LookTo::Battlefield)]);
}),
"Spectacular Spider-Man" => s(&["{1}: Spectacular Spider-Man gains flying until end of turn.", "{1}, Sacrifice Spectacular Spider-Man: Creatures you control gain hexproof and indestructible until end of turn."], |d, _| {
activated(d, "{1}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::FLYING }]);
let keywords = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
let n = activated(d, "{1}", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords }]);
d.activated[n].sacrifice_self = true;
}),
"Agent Venom" => s(&["Whenever another nontoken creature you control dies, you draw a card and lose 1 life."], |d, _| {
let fx = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
on(d, When::AnotherNontokenCreatureYouControlDies, vec![], fx);
}),
"City Pigeon" => s(&["When this creature leaves the battlefield, create a Food token."], |d, t| {
on(d, When::LeavesBattlefield, vec![], vec![token(t.food, 1)]);
}),
"Whoosh!" => s(&["Kicker {1}{U}", "Return target nonland permanent to its owner's hand. If this spell was kicked, draw a card."], |d, _| {
d.kicker = ManaCost::parse("{1}{U}");
let f = Filter { controller: Controller::Any, ..OPP_NONLAND };
spell(d, vec![f], vec![Effect::Bounce(0)]);
d.kicked_spell = Some(Ability::new(vec![f], vec![Effect::Bounce(0), draw(1)]));
}),
"Venomized Cat" => s(&["When this creature enters, mill two cards."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
}),
"Ominous Asylum" => s(&["This land enters tapped.", "{T}: Add {B} or {R}.", "{4}, {T}: Surveil 1."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
activated(d, "{4}", true, vec![], vec![Effect::Surveil { n: 1 }]);
}),
"The Spot's Portal" => s(&["Put target creature on the bottom of its owner's library. You lose 2 life unless you control a Villain."], |d, _| {
let fx = vec![Effect::ToLibrary(0, false), Effect::StopUnlessCondition, Effect::LoseLife { who: Who::You, n: 2 }];
let mut a = Ability::new(vec![CREATURE], fx);
a.condition = Some(Condition::ControlNoSubtype("Villain"));
d.spell = Some(a);
}),
"Amazing Acrobatics" => s(&["Choose one or both —", "• Counter target spell.", "• Tap one or two target creatures."], |d, _| {
let tap = |a: u8| vec![Effect::Tap(a), Effect::Tap(a + 1)];
let mut one_or_two = Ability::new(vec![CREATURE; 2], tap(0));
one_or_two.min_targets = Some(1);
let mut both = Ability::new(vec![SPELL, CREATURE, CREATURE], [vec![Effect::Counter(0)], tap(1)].concat());
both.min_targets = Some(2);
modes(d, vec![Ability::new(vec![SPELL], vec![Effect::Counter(0)]), one_or_two, both]);
}),
"Biotech Specialist" => s(&["When this creature enters, create a Lander token.", "Whenever you sacrifice an artifact, this creature deals 2 damage to target opponent."], |d, t| {
on(d, When::Enters, vec![], vec![token(t.lander, 1)]);
let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
on(d, When::YouSacrificeArtifact, vec![opp], vec![damage(2, Recipient::Target(0))]);
}),
"Dauntless Scrapbot" => s(&["When this creature enters, exile each opponent's graveyard. Create a Lander token."], |d, t| {
on(d, When::Enters, vec![], vec![Effect::ExileGraveyard { who: Who::EachOpponent }, token(t.lander, 1)]);
}),
"Zealous Display" => s(&["Creatures you control get +2/+0 until end of turn. If it's not your turn, untap those creatures."], |d, _| {
let pump = Effect::PumpAll { who: Who::You, power: 2, toughness: 0 };
let mut a = Ability::new(vec![], vec![pump, Effect::StopUnlessCondition, Effect::UntapCreaturesYouControl]);
a.condition = Some(Condition::NotYourTurn);
d.spell = Some(a);
}),
"Lost in Space" => s(&["Target artifact or creature's owner puts it on their choice of the top or bottom of their library. Surveil 1."], |d, _| {
spell(d, vec![ARTIFACT_OR_CREATURE], vec![Effect::Tuck(0), Effect::Surveil { n: 1 }]);
}),
"Beamsaw Prospector" => s(&["When this creature dies, create a Lander token."], |d, t| {
on(d, When::Dies, vec![], vec![token(t.lander, 1)]);
}),
"Drix Fatemaker" => s(&["When this creature enters, put a +1/+1 counter on target creature.", "Each creature you control with a +1/+1 counter on it has trample.", "Warp {1}{G}"], |d, _| {
on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
d.warp = ManaCost::parse("{1}{G}");
}),
"Shattered Wings" => s(&["Destroy target artifact, enchantment, or creature with flying. Surveil 1."], |d, _| {
let f = Filter { creature_needs_flying: true, ..ART_ENCH };
spell(d, vec![f], vec![Effect::Destroy(0), Effect::Surveil { n: 1 }]);
}),
"Susurian Voidborn" => s(&["Whenever this creature or another creature or artifact you control dies, target opponent loses 1 life and you gain 1 life.", "Warp {B}"], |d, _| {
let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
let fx = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
on(d, When::ThisOrAnotherCreatureOrArtifactYouControlDies, vec![opp], fx);
d.warp = ManaCost::parse("{B}");
}),
"Eumidian Terrabotanist" => s(&["Landfall — Whenever a land you control enters, you gain 1 life."], |d, _| {
on(d, When::LandYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
}),
"Drill Too Deep" => s(&["Choose one —", "• Put five charge counters on target Spacecraft or Planet you control.", "• Destroy target artifact."], |d, _| {
let f = Filter { any_permanent: true, subtypes_any: &["Spacecraft", "Planet"], ..YOUR_CREATURE };
let charge = vec![Effect::LaneLpPb(bolt_core::LpPbEffect::G9(bolt_core::G9Effect::KindCountersOn(0, 5)))];
modes(d, vec![Ability::new(vec![f], charge), Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)])]);
}),
"The Crystal's Chosen" => s(&["Create four 1/1 colorless Hero creature tokens. Then put a +1/+1 counter on each creature you control."], |d, t| {
spell(d, vec![], vec![token(t.hero, 4), Effect::CountersAll { who: Who::You, n: 1 }]);
}),
// Tiered: one mode for each tier, each with its additional cost.
"Fire Magic" => s(&["Tiered", "• Fire — {0} — Fire Magic deals 1 damage to each creature.", "• Fira — {2} — Fire Magic deals 2 damage to each creature.", "• Firaga — {5} — Fire Magic deals 3 damage to each creature."], |d, _| {
let burn = |n: i32| Ability::new(vec![], vec![damage(n, Recipient::EachCreature { without_flying: false })]);
modes(d, vec![burn(1), burn(2), burn(3)]);
d.mode_costs = vec![cost("{0}"), cost("{2}"), cost("{5}")];
}),
"Rydia's Return" => s(&["Choose one —", "• Creatures you control get +3/+3 until end of turn.", "• Return up to two target permanent cards from your graveyard to your hand."], |d, _| {
let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
let back = up_to(vec![card; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]);
let pump = Effect::PumpAll { who: Who::You, power: 3, toughness: 3 };
modes(d, vec![Ability::new(vec![], vec![pump]), back]);
}),
"Locke Cole" => s(&["Whenever Locke Cole deals combat damage to a player, draw a card, then discard a card."], |d, _| {
on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1), discard(1)]);
}),
"Paladin's Arms" => s(&["Job select", "Equipped creature gets +2/+1, has ward {1}, and is a Knight in addition to its other types.", "Lightbringer and Hero's Shield — Equip {4}"], |d, t| {
job(d, t.hero, "Knight", 2, 1, "{4}");
d.enchanted_ward = Some(cost("{1}"));
}),
"Warrior's Sword" => s(&["Job select", "Equipped creature gets +3/+2 and is a Warrior in addition to its other types.", "Equip {5}"], |d, t| {
job(d, t.hero, "Warrior", 3, 2, "{5}");
}),
"Dreams of Laguna" => s(&["Surveil 1, then draw a card.", "Flashback {3}{U}"], |d, _| {
spell(d, vec![], vec![Effect::Surveil { n: 1 }, draw(1)]);
d.flashback = ManaCost::parse("{3}{U}");
}),
"Stuck in Summoner's Sanctum" => s(&["Enchant artifact or creature", "When this Aura enters, tap enchanted permanent.", "Enchanted permanent doesn't untap during its controller's untap step and its activated abilities can't be activated."], |d, _| {
d.aura = true;
d.spell = Some(Ability::new(vec![ARTIFACT_OR_CREATURE], vec![]));
on(d, When::Enters, vec![], vec![Effect::TapAttached]);
d.enchanted_doesnt_untap = true;
d.enchanted_stops_activations = true;
}),
"Resentful Revelation" => s(&["Look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard.", "Flashback {6}{B}"], |d, _| {
let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
spell(d, vec![], vec![look]);
d.flashback = ManaCost::parse("{6}{B}");
}),
"Hill Gigas" => s(&["Mountaincycling {2}"], |d, _| {
let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::Subtype("Mountain"), SearchTo::Hand)]);
d.activated[n].from_hand_discard = true;
}),
"Gohn, Town of Ruin" => s(&["This land enters tapped.", "{T}: Add {B} or {G}."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
}),
"Windurst, Federation Center" => s(&["This land enters tapped.", "{T}: Add {G} or {W}."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
}),
"Pacesetter Paragon" => s(&["Exhaust — {2}{R}: Put a +1/+1 counter on this creature. It gains double strike until end of turn."], |d, _| {
exhaust(d, "{2}{R}", vec![Effect::CountersSelf { n: 1 }, Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }]);
}),
"Skystreak Engineer" => s(&["Exhaust — {4}{U}: Put two +1/+1 counters on this creature."], |d, _| {
exhaust(d, "{4}{U}", vec![Effect::CountersSelf { n: 2 }]);
}),
"Stampeding Scurryfoot" => s(&["Exhaust — {3}{G}: Put a +1/+1 counter on this creature. Create a 3/3 green Elephant creature token."], |d, t| {
exhaust(d, "{3}{G}", vec![Effect::CountersSelf { n: 1 }, token(t.grown("elephant_3_3_green"), 1)]);
}),
"Plow Through" => s(&["Choose one —", "• Target creature you control fights target creature an opponent controls.", "• Destroy target Vehicle."], |d, _| {
let vehicle = Filter { any_permanent: true, subtype: Some("Vehicle"), ..CREATURE };
let fight = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
modes(d, vec![fight, Ability::new(vec![vehicle], vec![Effect::Destroy(0)])]);
}),
"Gearseeker Serpent" => s(&["Affinity for artifacts", "{5}{U}: This creature can't be blocked this turn."], |d, _| {
d.reduction = Some(Reduction::PerArtifactYouControl);
activated(d, "{5}{U}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
}),
"Grim Javelineer" => s(&["Whenever you attack, target attacking creature gets +1/+0 until end of turn. When that creature dies this turn, surveil 1."], |d, _| {
let attacker = Filter { attacking: true, ..CREATURE };
let fx = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: 1 }];
on(d, When::YouAttack, vec![attacker], fx);
on(d, When::Never, vec![], vec![Effect::Surveil { n: 1 }]); // trigger 1: "when that creature dies this turn"
}),
"Syphon Fuel" => s(&["Target creature gets -6/-6 until end of turn. You gain 2 life."], |d, _| {
let fx = vec![Effect::Pump { slot: 0, power: -6, toughness: -6 }, Effect::GainLife { who: Who::You, n: 2 }];
spell(d, vec![CREATURE], fx);
}),
"Bestow Greatness" => s(&["Target creature gets +4/+4 and gains trample until end of turn."], |d, _| {
let fx = vec![Effect::Pump { slot: 0, power: 4, toughness: 4 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
spell(d, vec![CREATURE], fx);
}),
"Ball Lightning" => s(&["At the beginning of the end step, sacrifice this creature."], |d, _| {
on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::SacrificeSource]);
}),
"Leonin Vanguard" => s(&["At the beginning of combat on your turn, if you control three or more creatures, this creature gets +1/+1 until end of turn and you gain 1 life."], |d, _| {
let fx = vec![Effect::PumpSelf { power: 1, toughness: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
conditional(d, When::BeginCombatYourTurn, Condition::LpJControlCreaturesAtLeast(3), vec![], fx);
}),
"Goblin Oriflamme" => s(&["Attacking creatures you control get +1/+0."], |d, _| {
static_on(d, Scope::YourAttackingCreatures, false, Keywords::NONE);
d.statics.last_mut().expect("just added").power = 1;
}),
"Giant Cindermaw" => s(&["Players can't gain life."], |d, _| {
d.lp_pb.players_cant_gain_life = true;
}),
"Herald of Faith" => s(&["Whenever this creature attacks, you gain 2 life."], |d, _| {
on(d, When::Attacks, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
}),
"Goblin Smuggler" => s(&["{T}: Another target creature with power 2 or less can't be blocked this turn."], |d, _| {
let small = Filter { other: true, creature_max_power: Some(2), ..CREATURE };
activated(d, "", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
}),
"Dive Down" => s(&["Target creature you control gets +0/+3 and gains hexproof until end of turn."], |d, _| {
let fx = vec![Effect::Pump { slot: 0, power: 0, toughness: 3 }, Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }];
spell(d, vec![YOUR_CREATURE], fx);
}),
"Vampire Interloper" => s(&["This creature can't block."], |d, _| {
d.cant_block = true;
}),
// Station as Evendo, Waking Haven's.
"Susur Secundi, Void Altar" => s(&["This land enters tapped.", "{T}: Add {B}.", "Station", "12+ | {1}{B}, {T}, Pay 2 life, Sacrifice a creature: Draw cards equal to the sacrificed creature's power. Activate only as a sorcery."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::Black]));
let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
d.activated[n].sorcery = true;
d.activated[n].amount_from_victim_power = true;
let n = activated(d, "{1}{B}", true, vec![], vec![Effect::DrawAmount]);
let a = &mut d.activated[n];
a.min_kind_counters = 12;
a.life = 2;
a.sacrifice_creature = true;
a.amount_from_victim_power = true;
a.sorcery = true;
}),
"Singularity Rupture" => s(&["Destroy all creatures, then any number of target players each mill half their library, rounded down."], |d, _| {
let half = |k| Effect::LaneLpN(LpNEffect::MillHalfLibrary { who: Who::TargetPlayer(k), round_up: false });
let mut fx = vec![Effect::DestroyAllCreatures];
fx.extend(per_slot(Filter::PLAYER, half));
let mut a = Ability::new(per_player(Filter::PLAYER, LpPdSlot::EachUpTo), fx);
a.min_targets = Some(0);
d.spell = Some(a);
}),
"Doc Ock's Tentacles" => s(&["Whenever a creature you control with mana value 5 or greater enters, you may attach this Equipment to it.", "Equipped creature gets +4/+4.", "Equip {5}"], |d, _| {
let it = Filter { triggering: true, min_mana_value: Some(5), ..YOUR_CREATURE };
may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::Attach { slot: 0 }]);
attached(d, false, 4, 4, Keywords::NONE);
equip(d, "{5}");
}),
"Scout the City" => s(&["Choose one —", "• Look Around — Mill three cards. You may put a permanent card from among them into your hand. You gain 3 life.", "• Bring Down — Destroy target creature with flying."], |d, _| {
let look = vec![Effect::LaneS13(S13Effect::MillMayReturnPermanent(3)), Effect::GainLife { who: Who::You, n: 3 }];
let flier = Filter { creature_needs_flying: true, ..CREATURE };
modes(d, vec![Ability::new(vec![], look), Ability::new(vec![flier], vec![Effect::Destroy(0)])]);
}),
"Gravpack Monoist" => s(&["When this creature dies, create a tapped 2/2 colorless Robot artifact creature token."], |d, t| {
on(d, When::Dies, vec![], vec![Effect::CreateTokensTapped { def: t.grown("robot_2_2_artifact"), n: 1 }]);
}),
"Elder Auntie" => s(&["When this creature enters, create a 1/1 black and red Goblin creature token."], |d, t| {
on(d, When::Enters, vec![], vec![token(t.grown("goblin_1_1_black_red"), 1)]);
}),
"Boggart Mischief" => s(&["When this enchantment enters, you may blight 1. If you do, create two 1/1 black and red Goblin creature tokens.", "Whenever a Goblin creature you control dies, each opponent loses 1 life and you gain 1 life."], |d, t| {
on(d, When::Enters, vec![], vec![Effect::MayBlightThen(1), token(t.grown("goblin_1_1_black_red"), 2)]);
let lose = Effect::LoseLife { who: Who::EachOpponent, n: 1 };
on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Goblin"), vec![], vec![lose, Effect::GainLife { who: Who::You, n: 1 }]);
}),
// The player names both artifacts, as Kuldotha Forgemaster's three. A lost flip's 0 damage does nothing.
"The Gold Saucer" => s(&["{T}: Add {C}.", "{2}, {T}: Flip a coin. If you win the flip, create a Treasure token.", "{3}, {T}, Sacrifice two artifacts: Draw a card."], |d, t| {
d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
let flip = Effect::Subsystem(bolt_core::SubsystemEffect::FlipCoinLoseDamageYouElseContinue(0));
activated(d, "{2}", true, vec![], vec![flip, token(t.treasure, 1)]);
let n = activated(d, "{3}", true, vec![], vec![draw(1)]);
d.lp_gu.named_cost = Some((n, bolt_core::LpGuCost::SacrificeArtifacts(2)));
}),
        _ => None,
    }
}

pub const W3_S11_SCRIPTED: &[&str] = &[
    "Dundoolin Weaver",
    "Eclipsed Boggart",
    "Voracious Tome-Skimmer",
    "Shore Lurker",
    "Kulrath Mystic",
    "Blighted Blackthorn",
    "Tweeze",
    "Stoic Grove-Guide",
    "Appa, Loyal Sky Bison",
    "Master Piandao",
    "Fatal Fissure",
    "Ozai's Cruelty",
    "Zhao, Ruthless Admiral",
    "Curious Farm Animals",
    "Water Tribe Captain",
    "It'll Quench Ya!",
    "Merchant of Many Hats",
    "Badgermole",
    "Pretending Poxbearers",
    "Kyoshi Village",
    "Web of Life and Destiny",
    "Spectacular Spider-Man",
    "Agent Venom",
    "City Pigeon",
    "Whoosh!",
    "Venomized Cat",
    "Ominous Asylum",
    "The Spot's Portal",
    "Amazing Acrobatics",
    "Biotech Specialist",
    "Dauntless Scrapbot",
    "Zealous Display",
    "Lost in Space",
    "Beamsaw Prospector",
    "Drix Fatemaker",
    "Shattered Wings",
    "Susurian Voidborn",
    "Eumidian Terrabotanist",
    "Drill Too Deep",
    "The Crystal's Chosen",
    "Fire Magic",
    "Rydia's Return",
    "Locke Cole",
    "Paladin's Arms",
    "Warrior's Sword",
    "Dreams of Laguna",
    "Stuck in Summoner's Sanctum",
    "Resentful Revelation",
    "Hill Gigas",
    "Gohn, Town of Ruin",
    "Windurst, Federation Center",
    "Pacesetter Paragon",
    "Skystreak Engineer",
    "Stampeding Scurryfoot",
    "Plow Through",
    "Gearseeker Serpent",
    "Grim Javelineer",
    "Syphon Fuel",
    "Bestow Greatness",
    "Ball Lightning",
    "Leonin Vanguard",
    "Goblin Oriflamme",
    "Giant Cindermaw",
    "Herald of Faith",
    "Goblin Smuggler",
    "Dive Down",
    "Vampire Interloper",
    "Susur Secundi, Void Altar",
    "Singularity Rupture",
    "Doc Ock's Tentacles",
    "Scout the City",
    "Gravpack Monoist",
    "Elder Auntie",
    "Boggart Mischief",
    "The Gold Saucer",
];
