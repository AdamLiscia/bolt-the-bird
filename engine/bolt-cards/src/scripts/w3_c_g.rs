//! Cards push 3, lane C_G: coin flips, dice, random picks and clash, on bolt-core's
//! `game/w3c_g.rs`. Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_g.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_g::{
    Fx, W3cGAgain, W3cGCard, W3cGCond, W3cGEffect as G, W3cGModes, W3cGNum, W3cGPlus, W3cGPool, W3cGWhen,
};

fn g(e: G) -> Effect {
    Effect::LaneW3cG(e)
}

/// An outcome's effects. The card pools are built once per process (`bolt_cards::set`), so this
/// leaks a few small lists, once.
fn fx(v: Vec<Effect>) -> Fx {
    Box::leak(v.into_boxed_slice())
}

/// A results table: the lowest total each row covers and what happens.
fn table(sides: u32, plus: W3cGPlus, rows: Vec<(u32, Vec<Effect>)>) -> Effect {
    let rows: Vec<(u32, Fx)> = rows.into_iter().map(|(n, v)| (n, fx(v))).collect();
    g(G::RollTable {
        sides,
        plus,
        rows: Box::leak(rows.into_boxed_slice()),
    })
}

fn pick(pool: W3cGPool, n: u8, at: u8) -> Effect {
    g(G::PickRandom { pool, n, at })
}

/// "Choose an opponent at random. This creature attacks that player this combat if able."
fn attacks_random_opponent() -> Vec<Effect> {
    vec![pick(W3cGPool::Opponents, 1, 0), g(G::AttacksSlotPlayer(0))]
}

const PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn partner_with(d: &mut CardDef, name: &'static [&'static str]) {
    let search = Effect::SlotPlayerSearches {
        slot: 0,
        what: SearchFor::Named(name),
        to: SearchTo::Hand,
    };
    on(d, When::Enters, vec![Filter::PLAYER], vec![search]);
}

const COMBAT: When = When::BeginCombatYourTurn;
const UPKEEP: When = When::Upkeep { your_turn_only: true };

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
"Boompile" => s(&["{T}: Flip a coin. If you win the flip, destroy all nonland permanents."], |d, _| {
activated(d, "", true, vec![], vec![g(G::Flip { win: fx(vec![g(G::DestroyAllNonland)]), lose: &[] })]);
}),
"Stitch in Time" => s(&["Flip a coin. If you win the flip, take an extra turn after this one."], |d, _| {
spell(d, vec![], vec![g(G::Flip { win: &[Effect::ExtraTurn], lose: &[] })]);
}),
"Chance Encounter" => s(&["Whenever you win a coin flip, put a luck counter on this enchantment.",
"At the beginning of your upkeep, if this enchantment has ten or more luck counters on it, you win the game."], |d, _| {
on(d, When::W3cG(W3cGWhen::YouWinFlip), vec![], vec![Effect::KindCounterSelf(1)]);
conditional(d, UPKEEP, Condition::SourceKindCountersAtLeast(10), vec![], vec![Effect::WinTheGame]);
}),
"Okaun, Eye of Chaos" => s(&["Partner with Zndrsplt, Eye of Wisdom",
"At the beginning of combat on your turn, flip a coin until you lose a flip.",
"Whenever a player wins a coin flip, double Okaun's power and toughness until end of turn."], |d, _| {
partner_with(d, &["Zndrsplt, Eye of Wisdom"]);
on(d, COMBAT, vec![], vec![g(G::FlipUntilLose { may_stop: false, then: &[] })]);
on(d, When::W3cG(W3cGWhen::PlayerWinsFlip), vec![], vec![g(G::DoublePtSelf)]);
}),
"Zndrsplt, Eye of Wisdom" => s(&["Partner with Okaun, Eye of Chaos",
"At the beginning of combat on your turn, flip a coin until you lose a flip.",
"Whenever a player wins a coin flip, draw a card."], |d, _| {
partner_with(d, &["Okaun, Eye of Chaos"]);
on(d, COMBAT, vec![], vec![g(G::FlipUntilLose { may_stop: false, then: &[] })]);
on(d, When::W3cG(W3cGWhen::PlayerWinsFlip), vec![], vec![draw(1)]);
}),
"Goblin Archaeologist" => s(&["{R}, {T}: Flip a coin. If you win the flip, destroy target artifact and untap this creature. If you lose the flip, sacrifice this creature."], |d, _| {
let flip = G::Flip { win: &[Effect::Destroy(0), Effect::UntapSelf], lose: &[Effect::SacrificeSource] };
activated(d, "{R}", true, vec![ARTIFACT], vec![g(flip)]);
}),
"Fiery Gambit" => s(&["Flip a coin until you lose a flip or choose to stop flipping. If you lose a flip, Fiery Gambit has no effect. If you win one or more flips, Fiery Gambit deals 3 damage to target creature. If you win two or more flips, Fiery Gambit deals 6 damage to each opponent. If you win three or more flips, draw nine cards and untap all lands you control."], |d, _| {
let three = fx(vec![damage(3, Recipient::Target(0))]);
let six = fx(vec![damage(6, Recipient::EachOpponent)]);
let nine = fx(vec![draw(9), Effect::UntapLandsYouControl]);
let then = fx(vec![g(G::IfAmountAtLeast(1, three)), g(G::IfAmountAtLeast(2, six)), g(G::IfAmountAtLeast(3, nine))]);
spell(d, vec![CREATURE], vec![g(G::FlipUntilLose { may_stop: true, then })]);
}),
"Squee's Revenge" => s(&["Choose a number. Flip a coin that many times or until you lose a flip, whichever comes first. If you win all the flips, draw two cards for each flip."], |d, _| {
let two = fx(vec![draw(2)]);
spell(d, vec![], vec![g(G::FlipChosenNumber { then: fx(vec![g(G::PerAmount(two))]) })]);
}),
"Krark, the Thumbless" => s(&["Whenever you cast an instant or sorcery spell, flip a coin. If you lose the flip, return that spell to its owner's hand. If you win the flip, copy that spell, and you may choose new targets for the copy.",
"Partner"], |d, _| {
let lose = fx(vec![g(G::ReturnTriggeringSpellToHand)]);
on(d, When::YouCastInstantOrSorcery, vec![], vec![g(G::Flip { win: &[Effect::CopyExtraSpell], lose })]);
}),
"Planar Chaos" => s(&["At the beginning of your upkeep, flip a coin. If you lose the flip, sacrifice this enchantment.",
"Whenever a player casts a spell, that player flips a coin. If they lose the flip, counter that spell."], |d, _| {
on(d, UPKEEP, vec![], vec![g(G::Flip { win: &[], lose: &[Effect::SacrificeSource] })]);
for (when, who) in [(When::YouCast, Who::You), (When::OpponentCasts, Who::ThatPlayer)] {
    on(d, when, vec![], vec![g(G::PlayerFlips { who, win: &[], lose: &[Effect::CounterExtra] })]);
}
}),
"Krark's Thumb" => s(&["If you would flip a coin, instead flip two coins and ignore one."], |d, _| {
d.lp_pb.w3c_g.two_coins = true;
}),
"Mutalith Vortex Beast" => s(&["Warp Vortex — When this creature enters, flip a coin for each opponent you have. For each flip you win, draw a card. For each flip you lose, this creature deals 3 damage to that player."], |d, _| {
let win = fx(vec![draw(1)]);
let lose = fx(vec![damage(3, Recipient::OpponentThatPlayer)]);
on(d, When::Enters, vec![], vec![g(G::FlipForEachOpponent { win, lose })]);
}),
"Crooked Scales" => s(&["{4}, {T}: Flip a coin. If you win the flip, destroy target creature an opponent controls. If you lose the flip, destroy target creature you control unless you pay {3} and repeat this process."], |d, _| {
activated(d, "{4}", true, vec![OPP_CREATURE, YOUR_CREATURE], vec![g(G::CrookedScales)]);
}),
"Negative Zone Portal" => s(&["{2}, {T}: Exile target card from an opponent's graveyard. If it's a creature card, draw a card.",
"At the beginning of your upkeep, if there are four or more creature cards exiled with this artifact, flip a coin. If you lose the flip, sacrifice this artifact and return a card exiled with it at random to its owner's hand."], |d, _| {
let creature = G::IfSlotCreatureCard(0, fx(vec![draw(1)]), &[]);
activated(d, "{2}", true, vec![graveyard_cards(false, Controller::Opponent)], vec![Effect::ExileCardWithSource(0), g(creature)]);
let four = Condition::W3cG(W3cGCond::CreatureCardsExiledWithSource(4));
let lose = fx(vec![Effect::SacrificeSource, g(G::RandomExiledWithSourceToHand)]);
conditional(d, UPKEEP, four, vec![], vec![g(G::Flip { win: &[], lose })]);
}),
"Chaos Channeler" => s(&["Wild Magic Surge — Whenever this creature attacks, roll a d20.",
"1—9 | Exile the top card of your library. You may play it this turn.",
"10—19 | Exile the top two cards of your library. You may play them this turn.",
"20 | Exile the top three cards of your library. You may play them this turn."], |d, _| {
let n = |n: u8| vec![Effect::ExileTopToPlayThisTurn(n)];
on(d, When::Attacks, vec![], vec![table(20, W3cGPlus::Nothing, vec![(1, n(1)), (10, n(2)), (20, n(3))])]);
}),
"Earth-Cult Elemental" => s(&["Siege Monster — When this creature enters, roll a d20.",
"1—9 | Each player sacrifices a permanent of their choice.",
"10—19 | Each opponent sacrifices a permanent of their choice.",
"20 | Each opponent sacrifices two permanents of their choice."], |d, _| {
let sacrifice = |who: Who, n: u8| Effect::SacrificePermanents { who, n };
let rows = vec![
    (1, vec![sacrifice(Who::ActivePlayer, 1), sacrifice(Who::NonActivePlayers, 1)]),
    (10, vec![sacrifice(Who::EachOpponent, 1)]),
    (20, vec![sacrifice(Who::EachOpponent, 2)]),
];
on(d, When::Enters, vec![], vec![table(20, W3cGPlus::Nothing, rows)]);
}),
"Netherese Puzzle-Ward" => s(&["Focus Beam — At the beginning of your upkeep, roll a d4. Scry X, where X is the result.",
"Perfect Illumination — Whenever you roll a die's highest natural result, draw a card."], |d, _| {
on(d, UPKEEP, vec![], vec![g(G::Roll { n: 1, sides: 4, then: fx(vec![g(G::Scry(W3cGNum::X))]) })]);
on(d, When::W3cG(W3cGWhen::YouRollHighest), vec![], vec![draw(1)]);
}),
"Barbarian Class" => s(&["If you would roll one or more dice, instead roll that many dice plus one and ignore the lowest roll.",
"{1}{R}: Level 2",
"Whenever you roll one or more dice, target creature you control gets +2/+0 and gains menace until end of turn.",
"{2}{R}: Level 3",
"Creatures you control have haste."], |d, _| {
d.lp_pb.w3c_g.extra_die = true;
for (level, cost) in [(2, "{1}{R}"), (3, "{2}{R}")] {
    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
    d.activated[n].sorcery = true;
    d.activated[n].level_up_to = level;
}
let pump = vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::MENACE }];
conditional(d, When::W3cG(W3cGWhen::YouRollDice), Condition::ClassLevelAtLeast(2), vec![YOUR_CREATURE], pump);
static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
d.statics.last_mut().expect("just added").condition = Some(StaticCondition::ClassLevelAtLeast(3));
}),
"Revivify" => s(&["Roll a d20 and add the number of creature cards in your graveyard that were put there from the battlefield this turn.",
"1—14 | Return all creature cards in your graveyard that were put there from the battlefield this turn to your hand.",
"15+ | Return those cards from your graveyard to the battlefield."], |d, _| {
let back = |battlefield: bool| vec![g(G::ReturnCreaturesDiedThisTurn { battlefield })];
spell(d, vec![], vec![table(20, W3cGPlus::CreaturesDiedToYourGraveyard, vec![(1, back(false)), (15, back(true))])]);
}),
"Diviner's Portent" => s(&["Roll a d20 and add the number of cards in your hand.",
"1—14 | Draw X cards.",
"15+ | Scry X, then draw X cards."], |d, _| {
let rows = vec![(1, vec![Effect::DrawX]), (15, vec![g(G::Scry(W3cGNum::X)), Effect::DrawX])];
spell(d, vec![], vec![table(20, W3cGPlus::CardsInHand, rows)]);
}),
"Song of Inspiration" => s(&["Choose up to two target permanent cards in your graveyard. Roll a d20 and add the total mana value of those cards.",
"1—14 | Return those cards to your hand.",
"15+ | Return those cards to your hand. You gain life equal to their total mana value."], |d, _| {
let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
let back = |gain: bool| vec![g(G::ReturnTargetsToHand { gain })];
let rows = vec![(1, back(false)), (15, back(true))];
d.spell = Some(up_to(vec![card, card], vec![table(20, W3cGPlus::TargetsManaValue, rows)]));
}),
"Maddening Hex" => s(&["Enchant player",
"Whenever enchanted player casts a noncreature spell, roll a d6. This Aura deals damage to that player equal to the result. Then attach this Aura to another one of your opponents chosen at random."], |d, _| {
d.aura = true;
spell(d, vec![Filter::PLAYER], vec![]);
let roll = G::Roll { n: 1, sides: 6, then: fx(vec![g(G::HexThenMove)]) };
on(d, When::W3cG(W3cGWhen::EnchantedPlayerCastsNoncreature), vec![], vec![g(roll)]);
}),
"Arcane Endeavor" => s(&["Roll two d8 and choose one result. Draw cards equal to that result. Then you may cast an instant or sorcery spell with mana value less than or equal to the other result from your hand without paying its mana cost."], |d, _| {
let cast = G::MayCastFromHandFree { max: W3cGNum::Amount, instant_or_sorcery: true };
spell(d, vec![], vec![g(G::RollTwoChoose { sides: 8, then: fx(vec![Effect::DrawX, g(cast)]) })]);
}),
"Grave Endeavor" => s(&["Roll two d10 and choose one result. Return a creature card from your graveyard to the battlefield with a number of +1/+1 counters on it equal to that result. Then each opponent loses X life and you gain X life, where X is the other result."], |d, _| {
let then = fx(vec![
    g(G::Choose { pool: W3cGPool::YourGraveyard(W3cGCard::Creature), at: 0, optional: false }),
    g(G::ReanimateWithXCounters(0)),
    Effect::LoseLifeAmount(Who::EachOpponent),
    Effect::GainLifeAmount,
]);
spell(d, vec![], vec![g(G::RollTwoChoose { sides: 10, then })]);
}),
"Wild Endeavor" => s(&["Roll two d4 and choose one result. Create a number of 3/3 green Beast creature tokens equal to that result. Then search your library for a number of basic land cards equal to the other result, put them onto the battlefield tapped, then shuffle."], |d, t| {
let beasts = Effect::CreateTokensX { def: t.grown("beast_3_3_green") };
spell(d, vec![], vec![g(G::RollTwoChoose { sides: 4, then: fx(vec![beasts, g(G::BasicsTapped(W3cGNum::Amount))]) })]);
}),
"Valiant Endeavor" => s(&["Roll two d6 and choose one result. Destroy each creature with power greater than or equal to that result. Then create a number of 2/2 white Knight creature tokens with vigilance equal to the other result."], |d, t| {
let knights = Effect::CreateTokensAmount { def: t.grown("knight_2_2_white_vigilance") };
spell(d, vec![], vec![g(G::RollTwoChoose { sides: 6, then: fx(vec![g(G::DestroyCreaturesPowerAtLeastX), knights]) })]);
}),
"Bag of Tricks" => s(&["{4}{G}, {T}: Roll a d8. Reveal cards from the top of your library until you reveal a creature card with mana value equal to the result. Put that card onto the battlefield and the rest on the bottom of your library in a random order."], |d, _| {
let roll = G::Roll { n: 1, sides: 8, then: fx(vec![g(G::RevealUntilCreatureMvX)]) };
activated(d, "{4}{G}", true, vec![], vec![g(roll)]);
}),
"Chaos Dragon" => s(&["This creature attacks each combat if able.",
"At the beginning of combat on your turn, each player rolls a d20. If one or more opponents had the highest result, this creature can't attack those players or planeswalkers they control this combat."], |d, _| {
d.must_attack = true;
on(d, COMBAT, vec![], vec![g(G::EachRollsHighestNotAttacked)]);
}),
"Fractured Powerstone" => s(&["{T}: Add {C}.",
"{T}: Roll the planar die. Activate only as a sorcery."], |d, _| {
d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
let n = activated(d, "", true, vec![], vec![g(G::PlanarDie)]);
d.activated[n].sorcery = true;
}),
"Luck Bobblehead" => s(&["{T}: Add one mana of any color.",
"{1}, {T}: Roll X six-sided dice, where X is the number of Bobbleheads you control. Create a tapped Treasure token for each even result. If you rolled 6 exactly seven times, you win the game."], |d, t| {
d.mana = Some(ManaSource::of(&Color::ALL));
activated(d, "{1}", true, vec![], vec![g(G::LuckDice { def: t.treasure })]);
}),
"Lash Out" => s(&["Lash Out deals 3 damage to target creature. Clash with an opponent. If you win, Lash Out deals 3 damage to that creature's controller."], |d, _| {
let win = fx(vec![g(G::DamageSlotController { slot: 0, n: 3 })]);
spell(d, vec![CREATURE], vec![damage(3, Recipient::Target(0)), g(G::Clash { defending: false, win })]);
}),
"Pollen Lullaby" => s(&["Prevent all combat damage that would be dealt this turn. Clash with an opponent. If you win, creatures that player controls don't untap during the player's next untap step."], |d, _| {
let win = fx(vec![g(G::ThatPlayersCreaturesStayTapped)]);
spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn, g(G::Clash { defending: false, win })]);
}),
"Whirlpool Whelm" => s(&["Clash with an opponent, then return target creature to its owner's hand. If you win, you may put that creature on top of its owner's library instead."], |d, _| {
let win = fx(vec![g(G::MayTopInstead(0))]);
spell(d, vec![CREATURE], vec![g(G::Clash { defending: false, win }), Effect::Bounce(0)]);
}),
"Hoarder's Greed" => s(&["You lose 2 life and draw two cards, then clash with an opponent. If you win, repeat this process."], |d, _| {
static AGAIN: [Effect; 3] = [
    Effect::LoseLife { who: Who::You, n: 2 },
    Effect::Draw { who: Who::You, n: 2 },
    Effect::LaneW3cG(G::ClashRepeat { defending: false, again: W3cGAgain(&AGAIN) }),
];
spell(d, vec![], AGAIN.to_vec());
}),
"Marvo, Deep Operative" => s(&["Whenever Marvo attacks, clash with defending player.",
"Whenever you win a clash, draw a card. Then you may cast a spell from your hand with mana value 8 or less without paying its mana cost."], |d, _| {
on(d, When::Attacks, vec![], vec![g(G::Clash { defending: true, win: &[] })]);
let cast = G::MayCastFromHandFree { max: W3cGNum::N(8), instant_or_sorcery: false };
on(d, When::W3cG(W3cGWhen::YouWinClash), vec![], vec![draw(1), g(cast)]);
}),
"Territorial Hellkite" => s(&["At the beginning of combat on your turn, choose an opponent at random that this creature didn't attack during your last combat. This creature attacks that player this combat if able. If you can't choose an opponent this way, tap this creature."], |d, _| {
d.lp_pb.w3c_g.remembers_attacks = true;
on(d, COMBAT, vec![], vec![g(G::AttacksRandomNotLastCombat)]);
}),
"Ruhan of the Fomori" => s(&["At the beginning of combat on your turn, choose an opponent at random. Ruhan attacks that player this combat if able."], |d, _| {
on(d, COMBAT, vec![], attacks_random_opponent());
}),
"Raving Dead" => s(&["At the beginning of combat on your turn, choose an opponent at random. This creature attacks that player this combat if able.",
"Whenever this creature deals combat damage to a player, that player loses half their life, rounded down."], |d, _| {
on(d, COMBAT, vec![], attacks_random_opponent());
on(d, When::DealsCombatDamageToPlayer, vec![], vec![g(G::DamagedPlayerLosesHalf { up: false })]);
}),
"Knight Rampager" => s(&["Frenzied Rampage — At the beginning of combat on your turn, choose an opponent at random. This creature attacks that player this combat if able.",
"When this creature dies, it deals 4 damage to target opponent chosen at random."], |d, _| {
on(d, COMBAT, vec![], attacks_random_opponent());
on(d, When::Dies, vec![OPPONENT], vec![damage(4, Recipient::Target(0))]);
d.lp_pb.w3c_g.random_targets = &[1];
}),
"Ursine Monstrosity" => s(&["At the beginning of combat on your turn, mill a card and choose an opponent at random. This creature attacks that player this combat if able. Until end of turn, this creature gains indestructible and gets +1/+1 for each card type among cards in your graveyard."], |d, _| {
let mut effects = vec![Effect::Mill { who: Who::You, n: 1 }];
effects.extend(attacks_random_opponent());
effects.push(Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE });
effects.push(g(G::PumpSelfPerCardTypeInGraveyard));
on(d, COMBAT, vec![], effects);
}),
"Deadbridge Chant" => s(&["When this enchantment enters, mill ten cards.",
"At the beginning of your upkeep, choose a card at random in your graveyard. If it's a creature card, put it onto the battlefield. Otherwise, put it into your hand."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 10 }]);
let put = G::IfSlotCreatureCard(0, &[Effect::Reanimate(0)], &[Effect::Bounce(0)]);
on(d, UPKEEP, vec![], vec![pick(W3cGPool::YourGraveyard(W3cGCard::Any), 1, 0), g(put)]);
}),
"Moldgraf Monstrosity" => s(&["When this creature dies, exile it, then return two creature cards at random from your graveyard to the battlefield."], |d, _| {
let two = pick(W3cGPool::YourGraveyard(W3cGCard::Creature), 2, 0);
on(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyard, two, Effect::Reanimate(0), Effect::Reanimate(1)]);
}),
"Haunted Fengraf" => s(&["{T}: Add {C}.",
"{3}, {T}, Sacrifice this land: Return a creature card at random from your graveyard to your hand."], |d, _| {
d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
let one = pick(W3cGPool::YourGraveyard(W3cGCard::Creature), 1, 0);
let n = activated(d, "{3}", true, vec![], vec![one, Effect::Bounce(0)]);
d.activated[n].sacrifice_self = true;
}),
"Tariel, Reckoner of Souls" => s(&["{T}: Choose a creature card at random from target opponent's graveyard. Put that card onto the battlefield under your control."], |d, _| {
let one = pick(W3cGPool::SlotGraveyard(0, W3cGCard::Creature), 1, 1);
activated(d, "", true, vec![OPPONENT], vec![one, Effect::Reanimate(1)]);
}),
"Surreal Memoir" => s(&["Return an instant card at random from your graveyard to your hand.",
"Rebound"], |d, _| {
let one = pick(W3cGPool::YourGraveyard(W3cGCard::Instant), 1, 0);
spell(d, vec![], vec![one, Effect::Bounce(0), Effect::Rebound]);
}),
"Sinister Waltz" => s(&["Choose three target creature cards in your graveyard. Return two of them at random to the battlefield and put the other on the bottom of your library."], |d, _| {
let card = graveyard_cards(true, Controller::You);
let effects = vec![
    pick(W3cGPool::Targets, 2, 3),
    g(G::UnpickedToBottom { targets: 3 }),
    Effect::Reanimate(3),
    Effect::Reanimate(4),
];
spell(d, vec![card, card, card], effects);
}),
"Tomb Tyrant" => s(&["Other Zombies you control get +1/+1.",
"{2}{B}, {T}, Sacrifice a creature: Return a Zombie creature card at random from your graveyard to the battlefield. Activate only during your turn and only if there are at least three Zombie creature cards in your graveyard."], |d, _| {
lord(d, "Zombie");
let one = pick(W3cGPool::YourGraveyard(W3cGCard::CreatureOf("Zombie")), 1, 0);
let n = activated(d, "{2}{B}", true, vec![], vec![one, Effect::Reanimate(0)]);
d.activated[n].sacrifice_creature = true;
d.activated[n].your_turn_only = true;
d.lp_pb.w3c_g.activate_only_if = Some((n, W3cGCond::CreatureCardsInGraveyardOf("Zombie", 3)));
}),
"Crystalline Giant" => s(&["At the beginning of combat on your turn, choose a kind of counter at random that this creature doesn't have on it from among flying, first strike, deathtouch, hexproof, lifelink, menace, reach, trample, vigilance, and +1/+1. Put a counter of that kind on this creature."], |d, _| {
on(d, COMBAT, vec![], vec![g(G::RandomKindOfCounter)]);
}),
"Alexander, Ship's Fool" => s(&["{T}: Each player reveals the top card of their library, then draws a card. Alexander deals X damage to a random opponent, where X is the greatest mana value among cards revealed this way."], |d, _| {
activated(d, "", true, vec![], vec![g(G::EachRevealsDrawsRandomOpponentDamage)]);
}),
"Zaffai, Thunder Conductor" => s(&["Magecraft — Whenever you cast or copy an instant or sorcery spell, scry 1. If that spell's mana value is 5 or greater, create a 4/4 blue and red Elemental creature token. If that spell's mana value is 10 or greater, Zaffai deals 10 damage to an opponent chosen at random."], |d, t| {
let token = Effect::CreateToken { who: Who::You, def: t.grown("elemental_4_4_blue_red"), n: 1 };
let ten = fx(vec![pick(W3cGPool::Opponents, 1, 0), damage(10, Recipient::Target(0))]);
let effects = vec![Effect::Scry { n: 1 }, g(G::IfSpellMvAtLeast(5, fx(vec![token]))), g(G::IfSpellMvAtLeast(10, ten))];
on(d, When::YouCastOrCopyInstantOrSorcery, vec![], effects);
}),
"Witch Hunt" => s(&["Players can't gain life.",
"At the beginning of your upkeep, this enchantment deals 4 damage to you.",
"At the beginning of your end step, target opponent chosen at random gains control of this enchantment."], |d, _| {
d.lp_pb.players_cant_gain_life = true;
on(d, UPKEEP, vec![], vec![damage(4, Recipient::You)]);
on(d, When::EndStep { your_turn_only: true }, vec![OPPONENT], vec![Effect::OpponentGainsControlOfSource]);
d.lp_pb.w3c_g.random_targets = &[1];
}),
"The Nipton Lottery" => s(&["Choose a creature at random. You gain control of that creature until end of turn. Untap it. It gains haste until end of turn. Then destroy all other creatures."], |d, _| {
let effects = vec![
    pick(W3cGPool::Creatures, 1, 0),
    Effect::GainControlUntilEot(0),
    Effect::UntapTarget(0),
    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
    g(G::DestroyCreaturesExcept(0)),
];
spell(d, vec![], effects);
}),
"Typhoid Mary, Fractured" => s(&["Whenever Typhoid Mary attacks, choose one at random. If you discarded a card this turn, you choose one instead.",
"• Mary — Create a Treasure token.",
"• Typhoid Mary — Draw a card.",
"• Bloody Mary — Each opponent loses 2 life and you gain 2 life."], |d, t| {
let mode = |effects: Vec<Effect>| Ability::new(vec![], effects);
let modes = vec![
    mode(vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]),
    mode(vec![draw(1)]),
    mode(vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }]),
];
on_modal(d, When::Attacks, None, modes);
d.lp_pb.w3c_g.modes = W3cGModes::RandomUnlessDiscarded;
}),
"Umaro, Raging Yeti" => s(&["At the beginning of combat on your turn, choose one at random —",
"• Other creatures you control get +3/+0 and gain trample until end of turn.",
"• Discard your hand, then draw four cards.",
"• Umaro deals 5 damage to any target."], |d, _| {
let modes = vec![
    Ability::new(vec![], vec![Effect::PumpOthersAndGrant { power: 3, toughness: 0, keywords: Keywords::TRAMPLE }]),
    Ability::new(vec![], vec![Effect::YouDiscardHand, draw(4)]),
    Ability::new(vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]),
];
on_modal(d, COMBAT, None, modes);
d.lp_pb.w3c_g.modes = W3cGModes::Random;
}),
"Tibalt's Trickery" => s(&["Counter target spell. Choose 1, 2, or 3 at random. Its controller mills that many cards, then exiles cards from the top of their library until they exile a nonland card with a different name than that spell. They may cast that card without paying its mana cost. Then they put the exiled cards on the bottom of their library in a random order."], |d, _| {
spell(d, vec![SPELL], vec![g(G::Trickery)]);
}),
"Capricious Efreet" => s(&["At the beginning of your upkeep, choose target nonland permanent you control and up to two target nonland permanents you don't control. Destroy one of them at random."], |d, _| {
let yours = Filter { controller: Controller::You, ..OPP_NONLAND };
let mut a = Ability::new(vec![yours, OPP_NONLAND, OPP_NONLAND], vec![pick(W3cGPool::Targets, 1, 3), Effect::Destroy(3)]);
a.min_targets = Some(1);
d.triggers.push(Trigger { when: UPKEEP, ability: a });
}),
"Chaos Defiler" => s(&["Battle Cannon — When this creature enters or dies, for each opponent, choose a nonland permanent that player controls. Destroy one of them chosen at random."], |d, _| {
for when in [When::Enters, When::Dies] {
    let choose = g(G::ChooseNonlandOfEachOpponent { done: 0 });
    on(d, when, vec![], vec![choose, pick(W3cGPool::Targets, 1, 8), Effect::Destroy(8)]);
}
}),
"Ral Zarek" => s(&["+1: Tap target permanent, then untap another target permanent.",
"−2: Ral Zarek deals 3 damage to any target.",
"−7: Flip five coins. Take an extra turn after this one for each coin that comes up heads."], |d, _| {
let first = Filter { lp_pd_pair: 0x16, ..PERMANENT };
let second = Filter { lp_pd_pair: 0x06, ..PERMANENT };
loyalty(d, 1, Ability::new(vec![first, second], vec![Effect::Tap(0), Effect::UntapTarget(1)]));
loyalty(d, -2, Ability::new(vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]));
let turns = fx(vec![g(G::PerAmount(&[Effect::ExtraTurn]))]);
loyalty(d, -7, Ability::new(vec![], vec![g(G::FlipHeads { n: 5, then: turns })]));
}),
"Tavern Scoundrel" => s(&["Whenever you win a coin flip, create two Treasure tokens.",
"{1}, {T}, Sacrifice another permanent: Flip a coin."], |d, t| {
on(d, When::W3cG(W3cGWhen::YouWinFlip), vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
let n = activated(d, "{1}", true, vec![], vec![g(G::Flip { win: &[], lose: &[] })]);
d.activated[n].sacrifice_artifact_or_creature = true;
d.activated[n].lppa_sacrifice_any_permanent = true;
d.activated[n].sacrifice_another = true;
}),
"Wildfire Devils" => s(&["When this creature enters and at the beginning of your upkeep, choose a player at random. That player exiles an instant or sorcery card from their graveyard. Copy that card. You may cast the copy without paying its mana cost."], |d, _| {
for when in [When::Enters, UPKEEP] {
    let theirs = W3cGPool::SlotGraveyard(0, W3cGCard::InstantOrSorcery);
    let choose = g(G::SlotPlayerChooses { slot: 0, pool: theirs, at: 1 });
    on(d, when, vec![], vec![pick(W3cGPool::Players, 1, 0), choose, Effect::ExileCastCopyFree(1)]);
}
}),
"Sin, Spira's Punishment" => s(&["Whenever Sin enters or attacks, exile a permanent card from your graveyard at random, then create a tapped token that's a copy of that card. If the exiled card is a land card, repeat this process."], |d, _| {
for when in [When::Enters, When::Attacks] {
    on(d, when, vec![], vec![g(G::ExileRandomPermanentTokenCopy)]);
}
}),
"Journey to the Lost City" => s(&["At the beginning of your upkeep, exile the top four cards of your library, then roll a d20.",
"1—9 | You may put a land card from among those cards onto the battlefield.",
"10—19 | Create a 2/2 green Wolf creature token, then put a +1/+1 counter on it for each creature card among those cards.",
"20 | Put all permanent cards exiled with this enchantment onto the battlefield, then sacrifice it."], |d, t| {
let land = g(G::Choose { pool: W3cGPool::ExiledSlots(4, W3cGCard::Land), at: 4, optional: true });
let rows = vec![
    (1, vec![land, g(G::ExiledSlotOntoBattlefield(4))]),
    (10, vec![g(G::TokenWithCounterPerCreatureSlot { def: t.wolf_green, n: 4 })]),
    (20, vec![g(G::ExiledWithSourceOntoBattlefield), Effect::SacrificeSource]),
];
on(d, UPKEEP, vec![], vec![g(G::ExileTopWithSource(4)), table(20, W3cGPlus::Nothing, rows)]);
}),
"Truth or Consequences" => s(&["Secret council — Each player secretly votes for truth or consequences, then those votes are revealed. You draw cards equal to the number of truth votes. Then choose an opponent at random. Truth or Consequences deals 3 damage to that player for each consequences vote."], |d, _| {
spell(d, vec![], vec![g(G::TruthOrConsequences { asked: 0 })]);
}),
"Neverwinter Hydra" => s(&["As this creature enters, roll X d6. It enters with a number of +1/+1 counters on it equal to the total of those results.",
"Ward {4}"], |d, _| {
d.ward = ManaCost::parse("{4}");
d.lp_pb.w3c_g.enters_with_x_dice = 6;
}),
"Danse Macabre" => s(&["Each player sacrifices a nontoken creature of their choice. Roll a d20 and add the toughness of the creature you sacrificed this way.",
"1—14 | Return a creature card put into a graveyard this way to the battlefield under your control.",
"15+ | Return up to two creature cards put into graveyards this way to the battlefield under your control."], |d, _| {
let choose = |at: u8, optional: bool| {
    g(G::Choose { pool: W3cGPool::GraveyardSlots(4, W3cGCard::Creature), at, optional })
};
let rows = vec![
    (1, vec![choose(4, false), Effect::Reanimate(4)]),
    (15, vec![choose(4, true), choose(5, true), Effect::Reanimate(4), Effect::Reanimate(5)]),
];
let each = g(G::EachSacrificesNontokenCreature { asked: 0 });
spell(d, vec![], vec![each, table(20, W3cGPlus::Amount, rows)]);
}),
_ => None,
}
}

pub const W3_C_G_SCRIPTED: &[&str] = &[
    "Boompile",
    "Stitch in Time",
    "Chance Encounter",
    "Okaun, Eye of Chaos",
    "Zndrsplt, Eye of Wisdom",
    "Goblin Archaeologist",
    "Fiery Gambit",
    "Squee's Revenge",
    "Krark, the Thumbless",
    "Planar Chaos",
    "Krark's Thumb",
    "Mutalith Vortex Beast",
    "Crooked Scales",
    "Negative Zone Portal",
    "Chaos Channeler",
    "Earth-Cult Elemental",
    "Netherese Puzzle-Ward",
    "Barbarian Class",
    "Revivify",
    "Diviner's Portent",
    "Song of Inspiration",
    "Maddening Hex",
    "Arcane Endeavor",
    "Grave Endeavor",
    "Wild Endeavor",
    "Valiant Endeavor",
    "Bag of Tricks",
    "Chaos Dragon",
    "Fractured Powerstone",
    "Luck Bobblehead",
    "Lash Out",
    "Pollen Lullaby",
    "Whirlpool Whelm",
    "Hoarder's Greed",
    "Marvo, Deep Operative",
    "Territorial Hellkite",
    "Ruhan of the Fomori",
    "Raving Dead",
    "Knight Rampager",
    "Ursine Monstrosity",
    "Deadbridge Chant",
    "Moldgraf Monstrosity",
    "Haunted Fengraf",
    "Tariel, Reckoner of Souls",
    "Surreal Memoir",
    "Sinister Waltz",
    "Tomb Tyrant",
    "Crystalline Giant",
    "Alexander, Ship's Fool",
    "Zaffai, Thunder Conductor",
    "Witch Hunt",
    "The Nipton Lottery",
    "Typhoid Mary, Fractured",
    "Umaro, Raging Yeti",
    "Tibalt's Trickery",
    "Capricious Efreet",
    "Chaos Defiler",
    "Ral Zarek",
    "Tavern Scoundrel",
    "Wildfire Devils",
    "Sin, Spira's Punishment",
    "Journey to the Lost City",
    "Truth or Consequences",
    "Neverwinter Hydra",
    "Danse Macabre",
];

// Parked, with what each still needs:
// Parked, one line per card:
// The Gold Saucer: [needs:cost] sacrifice two artifacts in an activation cost
// Component Pouch: [needs:cost][needs:counters] component counters removed for two mana of different colors
// Clay Golem: [needs:cost] roll a d8 as part of the monstrosity cost
// Scattering Stroke: [needs:choice] delayed trigger at your next main phase, "you may add" that much {C} (only a mandatory one exists)
// Setzer, Wandering Gambler: [needs:token=The Blackjack, legendary 3/3 colorless Vehicle artifact with flying and crew 2] everything else exists
// Goblin Kaboomist: [needs:token=colorless artifact named Land Mine, "{R}, Sacrifice this token: This token deals 2 damage to target attacking creature without flying."] everything else exists
// Vrondiss, Rage of Ancients: [needs:token=5/4 red and green Dragon Spirit, "When this token deals damage, sacrifice it."] the rest is a roll
// Zurzoth, Chaos Rider: [needs:token=1/1 red Devil, "When this token dies, it deals 1 damage to any target."][needs:multiplayer] you and the players your Devils attacked
// Mr. House, President and CEO: [needs:token=3/3 colorless Robot artifact creature] result tables exist
// Cult of Skaro: [needs:token=3/3 black Dalek artifact creature with menace] the random mode exists
// Ral Zarek, Guest Lecturer: [needs:other][needs:multiplayer] surveil 2; any number of target players; skip the next X turns
// Ichor Elixir: [needs:other] replacement: roll one more planar die and ignore one
// Ebony Fly: [needs:branch] you may have the source become an X/X Insect artifact creature with flying until end of turn, X the roll
// Bag of Devouring: [needs:zone-cast] exile another artifact or creature you sacrificed with the source, by what it was on the battlefield
// Sword of Hours: [needs:keyword-trigger] trigger: equipped creature deals combat damage (to anything), with the amount
// Strax, Sontaran Nurse: [needs:random][needs:keyword-trigger] reflexive fight with a creature a random player controls; trigger for each creature dealt damage
// Karplusan Minotaur: [needs:cost][needs:choice] cumulative upkeep that flips coins; a target of an opponent's choice
// Mogg Assassin: [needs:choice] an opponent chooses the second target
// Impulsive Maneuvers: [needs:other] double or prevent a creature's next combat damage this turn
// Frenetic Sliver: [needs:other] all Slivers have an activated ability that flips a coin
// Plasma Caster: [needs:other] choose a creature blocking the equipped creature
// Wondrous Crucible: [needs:other] permanents you control have ward {2}; the random copy exists
// Summon: Magus Sisters: [needs:random] a Saga chapter whose mode is chosen at random
// Explosion of Riches: [needs:random] a trigger for each card drawn this way, each with its own random target
// Gorex, the Tombshell: [needs:cost] exile any number of creature cards from your graveyard as you cast it, {2} less for each
// Kefka, Dancing Mad: [needs:zone-cast] after you cast any number of spells from the random exiled cards, each owner loses life equal to its mana value
// The Ruinous Powers: [needs:zone-cast] play a random opponent's exiled card with mana of any color; its owner loses life as you cast it
// Planeswalker's Mischief: [needs:zone-cast] cast a card exiled at random from a hand, else back to that hand at the end step
// River Song's Diary: [needs:zone-cast] exile spells cast from hand as they resolve; cast a random one free
// Power Pack: [needs:random][needs:zone-cast] delayed trigger to cast the random card next upkeep
// Whims of the Fates: [needs:random][needs:multiplayer] each player separates permanents into three piles
// Mysterious Stranger: [needs:multiplayer] a target from each graveyard that has an instant or sorcery card
// Alpharael, Dreaming Acolyte: [needs:branch] discard two cards unless you discard an artifact card
// Berserker's Frenzy: [needs:choice] any number of creatures block if able; you choose how they block
