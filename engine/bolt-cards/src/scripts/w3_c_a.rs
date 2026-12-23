//! Cards push 3, lane C_A: cards that count ("equal to the number of", "for each", "X is ..."),
//! unlocked by game/w3c_a.rs, whose docs say when each count is taken.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_a.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::Scale;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{LpNEffect, T8Effect};

// Looked like counting, but parked:
// Kalemne, Disciple of Iroas: [needs:keyword-trigger] trigger: you cast a creature spell with mana value 5 or greater
// Ezuri, Claw of Progress: [needs:keyword-trigger] trigger: a creature you control with power 2 or less enters
// Death's Presence: [needs:keyword-trigger] "a creature you control dies" doesn't say which one died
// Mana Cannons: [needs:keyword-trigger] "you cast a multicolored spell" doesn't say which spell
// Crystal, Inhuman Princess: [needs:keyword-trigger] "you cast a noncreature spell" doesn't say which spell
// Rug of Smothering: [needs:keyword-trigger] "a player casts a spell" doesn't say which player at 3+ seats
// Wingmantle Chaplain: [needs:keyword-trigger] trigger: another creature you control with defender enters
// Arni, Renowned Champion: [needs:keyword-trigger] the creature that entered, by last-known power once it left: the
// engine drops an ability whose "that creature" slot is gone (`fizzled` in game.rs)
// Hamletback Goliath: [needs:keyword-trigger] trigger: another creature enters, anyone's
// Altar of the Goyf: [needs:keyword-trigger] trigger: a creature you control attacks alone
// Heartfire Hero: [needs:keyword-trigger] valiant
// Whiplash, Vengeful Engineer: [needs:branch] intervening "if he's equipped" on an attack trigger
// Dire Tactics: [needs:branch] "if you don't control a Human"
// Avenge: [needs:cost] costs {2} less if a player attacked you during their last turn
// Multani, Yavimaya's Avatar: [needs:cost] return two lands you control to hand
// Vish Kal, Blood Arbiter: [needs:cost] remove all +1/+1 counters, counted as the cost is paid
// Bishop of Binding: [needs:count] a number of the card exiled with the source
// Drach'Nyen: [needs:count] a number of the card exiled with the source
// Phyrexian Ingester: [needs:count] a number of the card exiled with the source
// Sierra, Nuka's Biggest Fan: [needs:counters] quest counters aren't kept as last-known information
// Myojin of Blooming Dawn: [needs:counters] enters with an indestructible counter if cast from hand
// Astarion's Thirst: [needs:choice] "a commander creature you control" chosen on resolution, untargeted
// The Third Doctor: [needs:choice] "your choice of a Clue token, a Food token, or a Treasure token"
// Hobgoblin Bandit Lord: [needs:count] Goblins that entered under your control this turn, gone or not
// Mage Slayer: [needs:multiplayer] damage by the equipped creature to what it attacks, last-known if it died
// Unquenchable Fury: [needs:multiplayer] as Mage Slayer, with the defending player's hand
// Promise of Power: [needs:token=X/X black Demon creature with flying] entwine
// Formless Genesis: [needs:token=X/X colorless Shapeshifter creature with changeling and deathtouch] retrace
// Curse of the Swine: [needs:token=2/2 green Boar creature] exile X targets
// Kessig Cagebreakers: [needs:multiplayer][needs:choice] with three or more players you choose which player each
// tapped and attacking Wolf attacks; the engine picks one
// Wingmate Roc: [needs:token=3/4 white Bird creature with flying] raid

/// Count on resolution, then do it.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Count once on resolution; the effects after it read `N::Kept`.
fn keep(n: N) -> Effect {
    W3cAEffect::Keep(n).effect()
}

fn mana(n: N, kind: Mana) -> Effect {
    W3cAEffect::Mana(n, kind).effect()
}

fn a(e: W3cAEffect) -> Effect {
    e.effect()
}

/// "[scope] get +power/+toughness for each ...", continuously.
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(Scale::W3cA(n)));
}

/// "you draw X cards and you lose X life": one X.
fn draw_and_lose(n: N) -> Vec<Effect> {
    vec![
        keep(n),
        run(N::Kept, Do::Draw(W::You)),
        run(N::Kept, Do::LoseLife(W::You)),
    ]
}

/// "each opponent loses X life and you gain X life": one X.
fn drain(n: N) -> Vec<Effect> {
    vec![
        keep(n),
        run(N::Kept, Do::LoseLife(W::Opponents)),
        run(N::Kept, Do::GainLife(W::You)),
    ]
}

/// "[on] get +power/+toughness until end of turn for each".
fn pump(n: N, on: On, power: i32, toughness: i32) -> Effect {
    run(n, Do::Pump { on, power, toughness })
}

fn tokens(n: N, def: usize) -> Effect {
    run(n, Do::Tokens { who: W::You, def })
}

/// "Foretell {cost}", as pg_d2's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "Put a +1/+1 counter on target ...".
fn plus(slot: u8) -> Effect {
    run(ONE, Do::Counters(On::Slot(slot)))
}

/// "Plot {cost}", as pg_c's.
fn plot(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![]);
    d.activated[n].plot = true;
    d.activated[n].sorcery = true;
}

const ONE: N = N::Fixed(1);
const PERMANENTS: What = What {
    land: true,
    creature: true,
    artifact: true,
    enchantment: true,
    planeswalker: true,
    battle: true,
    ..What::ANY
};
const BEGIN: When = When::BeginCombatYourTurn;
const YOUR_UPKEEP: When = When::Upkeep { your_turn_only: true };
const YOUR_END: When = When::EndStep { your_turn_only: true };
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const YOUR_CREATURES: N = N::Permanents(W::You, What::CREATURE);
const CREATURES_IN_YARD: N = N::Cards(W::You, What::CREATURE);
const YOUR_LANDS: N = N::Permanents(W::You, What::LAND);
const TOKENS_ARE_NOT_CARDS: What = What {
    nontoken: true,
    ..What::CREATURE
};
/// The first target of "target ... another target": the second differs (`Filter::lp_pd_pair`).
const FIRST: u8 = 0x12;
const SECOND: u8 = 0x02;

/// "deals X damage to [slot 0] and you gain X life, where X is the number of Swamps you control".
fn swamps() -> Vec<Effect> {
    let x = N::Permanents(W::You, What::sub(&["Swamp"]));
    vec![
        keep(x),
        run(N::Kept, Do::Damage(To::Slot(0))),
        run(N::Kept, Do::GainLife(W::You)),
    ]
}

fn crew(d: &mut CardDef, n: i32) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n as _;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Continuous: static bonuses ----
        "Empyrial Plate" => s(&["Equipped creature gets +1/+1 for each card in your hand.", "Equip {2}"], |d, _| {
            per(d, Scope::Attached, 1, 1, N::Hand(W::You));
            equip(d, "{2}");
        }),
        "Borderland Behemoth" => s(&["This creature gets +4/+4 for each other Giant you control."], |d, _| per(d, Scope::This, 4, 4, N::Permanents(W::You, What::sub(&["Giant"]).other()))),
        "High Sentinels of Arashin" => s(&["This creature gets +1/+1 for each other creature you control with a +1/+1 counter on it.", "{3}{W}: Put a +1/+1 counter on target creature."], |d, _| {
            let others = What { plus_counter: true, ..What::CREATURE.other() };
            per(d, Scope::This, 1, 1, N::Permanents(W::You, others));
            activated(d, "{3}{W}", false, vec![CREATURE], vec![plus(0)]);
        }),
        "Clamavus" => s(&["Proclamator Hailer — Each creature you control gets +1/+1 for each +1/+1 counter on it."], |d, _| per(d, Scope::YourCreatures, 1, 1, N::It(Stat::PlusCounters))),
        "Knight of New Alara" => s(&["Each other multicolored creature you control gets +1/+1 for each of its colors."], |d, _| per(d, Scope::OtherYourCreatures, 1, 1, N::It(Stat::ColorsIfMulticolored))),
        "Kyler, Sigardian Emissary" => s(&["Whenever another Human you control enters, put a +1/+1 counter on Kyler.", "Other Humans you control get +1/+1 for each counter on Kyler."], |d, _| {
            on(d, When::AnotherYouControlEntersWithSubtype("Human"), vec![], vec![Effect::CountersSelf { n: 1 }]);
            per(d, Scope::OtherYourSubtype("Human"), 1, 1, N::Source(Stat::AnyCounters));
        }),
        // ---- Continuous: `*` power and toughness ----
        "Uurg, Spawn of Turg" => s(&["Uurg's power is equal to the number of land cards in your graveyard.", "At the beginning of your upkeep, surveil 1.", "{B}{G}, Sacrifice a land: You gain 2 life."], |d, _| {
            d.subsystems.w3c_a.cda = Some((Some(N::Cards(W::You, What::LAND)), None));
            on(d, YOUR_UPKEEP, vec![], vec![Effect::Surveil { n: 1 }]);
            let n = activated(d, "{B}{G}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            d.activated[n].sacrifice_land = true;
        }),
        "Syr Elenora, the Discerning" => s(&["Syr Elenora's power is equal to the number of cards in your hand.", "When Syr Elenora enters, draw a card.", "Spells your opponents cast that target Syr Elenora cost {2} more to cast."], |d, _| {
            d.subsystems.w3c_a.cda = Some((Some(N::Hand(W::You)), None));
            on(d, When::Enters, vec![], vec![draw(1)]);
            d.lp_p.targeted_tax = 2;
        }),
        "Abomination of Llanowar" => s(&["Vigilance; menace", "Abomination of Llanowar's power and toughness are each equal to the number of Elves you control plus the number of Elf cards in your graveyard."], |d, _| {
            d.keywords = d.keywords.with(Keywords::VIGILANCE).with(Keywords::MENACE);
            const ELVES: N = N::Sum(&[
                N::Permanents(W::You, What::sub(&["Elf"])),
                N::Cards(W::You, What::sub(&["Elf"])),
            ]);
            d.subsystems.w3c_a.cda = Some((Some(ELVES), Some(ELVES)));
        }),
        "Splinterfright" => s(&["Splinterfright's power and toughness are each equal to the number of creature cards in your graveyard.", "At the beginning of your upkeep, mill two cards."], |d, _| {
            d.subsystems.w3c_a.cda = Some((Some(CREATURES_IN_YARD), Some(CREATURES_IN_YARD)));
            on(d, YOUR_UPKEEP, vec![], vec![run(N::Fixed(2), Do::Mill(W::You))]);
        }),
        "Daxos, Blessed by the Sun" => s(&["Daxos's toughness is equal to your devotion to white.", "Whenever another creature you control enters or dies, you gain 1 life."], |d, _| {
            d.subsystems.w3c_a.cda = Some((None, Some(N::Devotion([true, false, false, false, false]))));
            for when in [When::AnotherCreatureYouControlEnters, When::AnotherCreatureYouControlDies] {
                on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        "Crackling Drake" => s(&["Crackling Drake's power is equal to the total number of instant and sorcery cards you own in exile and in your graveyard.", "When this creature enters, draw a card."], |d, _| {
            const SPELLS: What = What { instant: true, sorcery: true, ..What::ANY };
            const OWNED: N = N::Sum(&[N::ExiledCards(W::You, SPELLS), N::Cards(W::You, SPELLS)]);
            d.subsystems.w3c_a.cda = Some((Some(OWNED), None));
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        // ---- As it enters ----
        "Inferno Project" => s(&["This creature enters with X +1/+1 counters on it, where X is the total mana value of instant and sorcery cards in your graveyard."], |d, _| {
            let spells = What { instant: true, sorcery: true, ..What::ANY };
            d.subsystems.w3c_a.enters_counters = Some(N::TotalCards(Stat::ManaValue, W::You, spells));
        }),
        "Ascendant Acolyte" => s(&["This creature enters with a +1/+1 counter on it for each +1/+1 counter among other creatures you control.", "At the beginning of your upkeep, double the number of +1/+1 counters on this creature."], |d, _| {
            d.subsystems.w3c_a.enters_counters = Some(N::Total(Stat::PlusCounters, W::You, What::CREATURE.other()));
            on(d, YOUR_UPKEEP, vec![], vec![Effect::DoubleCountersSelf]);
        }),
        "Gorma, the Gullet" => s(&["Whenever another creature you control dies, put a +1/+1 counter on Gorma.", "Nontoken creatures you control enter with an additional +1/+1 counter on them for each creature that died under your control this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
            // "Nontoken creatures you control enter with": Gorma itself too, as it enters.
            let died = N::CreaturesDied(W::You, false);
            d.subsystems.w3c_a.enters_counters = Some(died);
            d.subsystems.w3c_a.others_enter_counters = Some((TOKENS_ARE_NOT_CARDS, died));
        }),
        // ---- When it enters ----
        "Moldgraf Millipede" => s(&["When this creature enters, mill three cards, then put a +1/+1 counter on this creature for each creature card in your graveyard."], |d, _| {
            let counters = run(CREATURES_IN_YARD, Do::Counters(On::Source));
            on(d, When::Enters, vec![], vec![run(N::Fixed(3), Do::Mill(W::You)), counters]);
        }),
        "Siegfried, Famed Swordsman" => s(&["When Siegfried enters, mill three cards. Then put X +1/+1 counters on Siegfried, where X is twice the number of creature cards in your graveyard."], |d, _| {
            let counters = run(N::Times(2, &CREATURES_IN_YARD), Do::Counters(On::Source));
            on(d, When::Enters, vec![], vec![run(N::Fixed(3), Do::Mill(W::You)), counters]);
        }),
        "General Leo Cristophe" => s(&["When General Leo Cristophe enters, return up to one target creature card with mana value 3 or less from your graveyard to the battlefield. Then put a +1/+1 counter on General Leo Cristophe for each creature you control."], |d, _| {
            let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
            let counters = run(YOUR_CREATURES, Do::Counters(On::Source));
            d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![card], vec![Effect::Reanimate(0), counters]) });
        }),
        "Shimmercreep" => s(&["Vivid — When this creature enters, each opponent loses X life and you gain X life, where X is the number of colors among permanents you control."], |d, _| on(d, When::Enters, vec![], drain(N::ColorsAmong(W::You, What::ANY)))),
        "Scourge of Fleets" => s(&["When this creature enters, return each creature your opponents control with toughness X or less to its owner's hand, where X is the number of Islands you control."], |d, _| {
            let bounce = Do::ReturnToHandAtMost(Stat::Toughness, W::Opponents, What::CREATURE);
            on(d, When::Enters, vec![], vec![run(N::Permanents(W::You, What::sub(&["Island"])), bounce)]);
        }),
        "Armorcraft Judge" => s(&["When this creature enters, draw a card for each creature you control with a +1/+1 counter on it."], |d, _| {
            let grown = What { plus_counter: true, ..What::CREATURE };
            on(d, When::Enters, vec![], vec![run(N::Permanents(W::You, grown), Do::Draw(W::You))]);
        }),
        "Thundercloud Shaman" => s(&["When this creature enters, it deals damage equal to the number of Giants you control to each non-Giant creature."], |d, _| {
            // One count of Giants for all of them, taken before any damage.
            let others = What { not_subtypes: &["Giant"], ..What::CREATURE };
            let hit = Do::Damage(To::Objects(On::Each(W::Everyone, others)));
            on(d, When::Enters, vec![], vec![run(N::Permanents(W::You, What::sub(&["Giant"])), hit)]);
        }),
        "Lotleth Giant" => s(&["Undergrowth — When this creature enters, it deals 1 damage to target opponent for each creature card in your graveyard."], |d, _| {
            on(d, When::Enters, vec![OPPONENT], vec![run(CREATURES_IN_YARD, Do::Damage(To::Slot(0)))]);
        }),
        "Malakir Blood-Priest" => s(&["When this creature enters, each opponent loses X life and you gain X life, where X is the number of creatures in your party."], |d, _| on(d, When::Enters, vec![], drain(N::Party))),
        "Malanthrope" => s(&["Scavenge the Dead — When this creature enters, exile target player's graveyard. Put a +1/+1 counter on this creature for each creature card exiled this way."], |d, _| {
            let counters = run(N::ThisWay(W::Everyone, What::CREATURE), Do::Counters(On::Source));
            on(d, When::Enters, vec![Filter::PLAYER], vec![a(W3cAEffect::ExileCards(W::Slot(0), What::ANY)), counters]);
        }),
        "Grey Host Reinforcements" => s(&["Flying, ward {3}", "When this creature enters, exile target player's graveyard. Put a number of +1/+1 counters on this creature equal to the number of creature cards exiled this way."], |d, _| {
            d.ward = ManaCost::parse("{3}");
            let counters = run(N::ThisWay(W::Everyone, What::CREATURE), Do::Counters(On::Source));
            on(d, When::Enters, vec![Filter::PLAYER], vec![a(W3cAEffect::ExileCards(W::Slot(0), What::ANY)), counters]);
        }),
        "Caller of the Claw" => s(&["When this creature enters, create a 2/2 green Bear creature token for each nontoken creature put into your graveyard from the battlefield this turn."], |d, t| {
            d.subsystems.w3c_a.counts_deaths = true;
            on(d, When::Enters, vec![], vec![tokens(N::CreaturesPutIntoGraveyard(W::You), t.bear)]);
        }),
        "Ob Nixilis, the Ascended" => s(&["When Ob Nixilis enters, destroy all tapped creatures your opponents control. You gain 1 life for each creature destroyed this way.", "At the beginning of each end step, if you gained life this turn, create a 4/4 white Angel creature token with flying."], |d, t| {
            let tapped = What { tapped: true, ..What::CREATURE };
            let gain = run(N::ThisWay(W::Everyone, What::ANY), Do::GainLife(W::You));
            on(d, When::Enters, vec![], vec![a(W3cAEffect::Destroy(On::Each(W::Opponents, tapped))), gain]);
            let angel = Effect::CreateToken { who: Who::You, def: t.angel_4, n: 1 };
            conditional(d, When::EndStep { your_turn_only: false }, Condition::YouGainedLifeThisTurn, vec![], vec![angel]);
        }),
        "Aetherwind Basker" => s(&["Whenever this creature enters or attacks, you get {E}  for each creature you control.", "Pay {E}: This creature gets +1/+1 until end of turn."], |d, _| {
            for when in [When::Enters, When::Attacks] {
                on(d, when, vec![], vec![run(YOUR_CREATURES, Do::Energy)]);
            }
            let n = activated(d, "", false, vec![], vec![pump(ONE, On::Source, 1, 1)]);
            d.activated[n].lppa_energy = 1;
        }),
        // ---- When it dies: last-known information ----
        "Dusk Urchins" => s(&["Whenever this creature attacks or blocks, put a -1/-1 counter on it.", "When this creature dies, draw a card for each -1/-1 counter on it."], |d, _| {
            for when in [When::Attacks, When::Blocks] {
                on(d, when, vec![], vec![run(N::Fixed(1), Do::MinusCounters(On::Source))]);
            }
            on(d, When::Dies, vec![], vec![run(N::Source(Stat::MinusCounters), Do::Draw(W::You))]);
        }),
        // ---- Attacks ----
        "Commissar Severina Raine" => s(&["Leading from the Front — Whenever Commissar Severina Raine attacks, each opponent loses X life, where X is the number of other attacking creatures.", "Summary Execution — {2}, Sacrifice another creature: You gain 2 life and draw a card."], |d, _| {
            let others = What { attacking: true, ..What::CREATURE.other() };
            on(d, When::Attacks, vec![], vec![run(N::Permanents(W::Everyone, others), Do::LoseLife(W::Opponents))]);
            let n = activated(d, "{2}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, draw(1)]);
            d.activated[n].sacrifice_other_creature = true;
        }),
        "Blossoming Bogbeast" => s(&["Whenever this creature attacks, you gain 2 life. Then creatures you control gain trample and get +X/+X until end of turn, where X is the amount of life you gained this turn."], |d, _| {
            let yours = On::Each(W::You, What::CREATURE);
            let gained = N::LifeGained(W::You);
            on(d, When::Attacks, vec![], vec![
                Effect::GainLife { who: Who::You, n: 2 },
                a(W3cAEffect::Grant(yours, Keywords::TRAMPLE)),
                pump(gained, yours, 1, 1),
            ]);
        }),
        "Wyleth, Soul of Steel" => s(&["Whenever Wyleth attacks, draw a card for each Aura and Equipment attached to it."], |d, _| {
            let worn = N::AttachedToSource(What::sub(&["Aura", "Equipment"]));
            on(d, When::Attacks, vec![], vec![run(worn, Do::Draw(W::You))]);
        }),
        "Arabella, Abandoned Doll" => s(&["Whenever Arabella attacks, it deals X damage to each opponent and you gain X life, where X is the number of creatures you control with power 2 or less."], |d, _| {
            let small = What { max_power: Some(2), ..What::CREATURE };
            on(d, When::Attacks, vec![], vec![
                keep(N::Permanents(W::You, small)),
                run(N::Kept, Do::Damage(To::Players(W::Opponents))),
                run(N::Kept, Do::GainLife(W::You)),
            ]);
        }),
        "Terra Ravager" => s(&["Whenever this creature attacks, it gets +X/+0 until end of turn, where X is the number of lands defending player controls."], |d, _| {
            on(d, When::Attacks, vec![], vec![pump(N::Permanents(W::About, What::LAND), On::Source, 1, 0)]);
        }),
        "Thundering Raiju" => s(&["Whenever this creature attacks, put a +1/+1 counter on target creature you control. Then this creature deals X damage to each opponent, where X is the number of modified creatures you control other than this creature."], |d, _| {
            let modified = What { modified: true, ..What::CREATURE.other() };
            let hit = run(N::Permanents(W::You, modified), Do::Damage(To::Players(W::Opponents)));
            on(d, When::Attacks, vec![YOUR_CREATURE], vec![plus(0), hit]);
        }),
        "Korok, Liberated Rage" => s(&["Battlefront — Whenever Korok attacks, creatures you control get +X/+X until end of turn, where X is the number of opponents you attacked this turn."], |d, _| {
            on(d, When::Attacks, vec![], vec![pump(N::OpponentsAttacked, On::Each(W::You, What::CREATURE), 1, 1)]);
        }),
        "Kurn, Son of Mogh" => s(&["Battlefront — Whenever Kurn attacks, you draw X cards and lose X life, where X is the number of opponents you attacked this turn."], |d, _| on(d, When::Attacks, vec![], draw_and_lose(N::OpponentsAttacked))),
        "Orcish Siegemaster" => s(&["Other Orcs and Goblins you control have trample.", "Whenever this creature attacks, it gets +X/+0 until end of turn, where X is the greatest power among creatures you control."], |d, _| {
            for sub in ["Orc", "Goblin"] {
                static_on(d, Scope::OtherYourSubtype(sub), false, Keywords::TRAMPLE);
            }
            let x = N::Greatest(Stat::Power, W::You, What::CREATURE);
            on(d, When::Attacks, vec![], vec![pump(x, On::Source, 1, 0)]);
        }),
        // ---- Steps ----
        "Defiling Daemogoth" => s(&["Whenever a creature you control deals combat damage to a player, you gain 1 life.", "At the beginning of your end step, each opponent loses X life, where X is the amount of life you gained this turn."], |d, _| {
            on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            on(d, YOUR_END, vec![], vec![run(N::LifeGained(W::You), Do::LoseLife(W::Opponents))]);
        }),
        "Kemba, Kha Regent" => s(&["At the beginning of your upkeep, create a 2/2 white Cat creature token for each Equipment attached to Kemba."], |d, t| {
            let worn = N::AttachedToSource(What::sub(&["Equipment"]));
            on(d, YOUR_UPKEEP, vec![], vec![tokens(worn, t.grown("cat_2_2_white"))]);
        }),
        "Wolfcaller's Howl" => s(&["At the beginning of your upkeep, create X 2/2 green Wolf creature tokens, where X is the number of your opponents with four or more cards in hand."], |d, t| {
            on(d, YOUR_UPKEEP, vec![], vec![tokens(N::OpponentsWithHandAtLeast(4), t.wolf_green)]);
        }),
        "Priest of the Blessed Graf" => s(&["At the beginning of your end step, create X 1/1 white Spirit creature tokens with flying, where X is the number of opponents who control more lands than you."], |d, t| {
            on(d, YOUR_END, vec![], vec![tokens(N::OpponentsControllingMore(What::LAND), t.spirit)]);
        }),
        "Oath of Jace" => s(&["When Oath of Jace enters, draw three cards, then discard two cards.", "At the beginning of your upkeep, scry X, where X is the number of planeswalkers you control."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(3), discard(2)]);
            on(d, YOUR_UPKEEP, vec![], vec![run(N::Permanents(W::You, What::PLANESWALKER), Do::Scry)]);
        }),
        "Heidegger, Shinra Executive" => s(&["At the beginning of combat on your turn, target creature you control gets +X/+0 until end of turn, where X is the number of Soldiers you control.", "At the beginning of your end step, create a number of 1/1 white Soldier creature tokens equal to the number of opponents who control more creatures than you."], |d, t| {
            on(d, BEGIN, vec![YOUR_CREATURE], vec![pump(N::Permanents(W::You, What::sub(&["Soldier"])), On::Slot(0), 1, 0)]);
            on(d, YOUR_END, vec![], vec![tokens(N::OpponentsControllingMore(What::CREATURE), t.soldier)]);
        }),
        "War Machine, Legacy of Iron" => s(&["At the beginning of combat on your turn, another target creature you control gets +X/+0 until end of turn, where X is War Machine's power."], |d, _| {
            let other = Filter { other: true, ..YOUR_CREATURE };
            on(d, BEGIN, vec![other], vec![pump(N::Source(Stat::Power), On::Slot(0), 1, 0)]);
        }),
        "Brambleguard Captain" => s(&["At the beginning of combat on your turn, target creature you control gets +X/+0 until end of turn, where X is this creature's power."], |d, _| {
            on(d, BEGIN, vec![YOUR_CREATURE], vec![pump(N::Source(Stat::Power), On::Slot(0), 1, 0)]);
        }),
        // ---- Other triggers ----
        "Erratic Cyclops" => s(&["Whenever you cast an instant or sorcery spell, this creature gets +X/+0 until end of turn, where X is that spell's mana value."], |d, _| {
            on(d, When::YouCastInstantOrSorceryWithMv, vec![], vec![pump(N::Amount, On::Source, 1, 0)]);
        }),
        "Kresh the Bloodbraided" => s(&["Whenever another creature dies, you may put X +1/+1 counters on Kresh, where X is that creature's power."], |d, _| {
            // The creature that died: its power as it last existed.
            may(d, When::AnotherCreatureDiesIt, vec![], vec![run(N::Extra(Stat::Power), Do::Counters(On::Source))]);
        }),
        "Ondu Cleric" => s(&["Whenever this creature or another Ally you control enters, you may gain life equal to the number of Allies you control."], |d, _| {
            let allies = N::Permanents(W::You, What::sub(&["Ally"]));
            for when in [When::Enters, When::AnotherYouControlEntersWithSubtype("Ally")] {
                may(d, when, vec![], vec![run(allies, Do::GainLife(W::You))]);
            }
        }),
        // ---- Activated ----
        "Sea Gate Loremaster" => s(&["{T}: Draw a card for each Ally you control."], |d, _| {
            activated(d, "", true, vec![], vec![run(N::Permanents(W::You, What::sub(&["Ally"])), Do::Draw(W::You))]);
        }),
        "Blight Pile" => s(&["{2}{B}, {T}: Each opponent loses X life, where X is the number of creatures with defender you control."], |d, _| {
            let walls = What { keywords: Some(Keywords::DEFENDER), ..What::CREATURE };
            activated(d, "{2}{B}", true, vec![], vec![run(N::Permanents(W::You, walls), Do::LoseLife(W::Opponents))]);
        }),
        "Bosh, Iron Golem" => s(&["{3}{R}, Sacrifice an artifact: Bosh deals damage equal to the sacrificed artifact's mana value to any target."], |d, _| {
            let n = activated(d, "{3}{R}", false, vec![Filter::ANY], vec![run(N::Extra(Stat::ManaValue), Do::Damage(To::Slot(0)))]);
            d.activated[n].sacrifice_artifact = true;
            d.activated[n].victim_in_extra = true;
        }),
        "Bighorner Rancher" => s(&["{T}: Add an amount of {G} equal to the greatest power among creatures you control.", "Sacrifice this creature: You gain life equal to the greatest toughness among other creatures you control."], |d, _| {
            activated(d, "", true, vec![], vec![mana(N::Greatest(Stat::Power, W::You, What::CREATURE), Mana::Color(4))]);
            let x = N::Greatest(Stat::Toughness, W::You, What::CREATURE.other());
            let n = activated(d, "", false, vec![], vec![run(x, Do::GainLife(W::You))]);
            d.activated[n].sacrifice_self = true;
        }),
        "Falkenrath Exterminator" => s(&["Whenever this creature deals combat damage to a player, put a +1/+1 counter on it.", "{2}{R}: This creature deals damage to target creature equal to the number of +1/+1 counters on this creature."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CountersSelf { n: 1 }]);
            activated(d, "{2}{R}", false, vec![CREATURE], vec![run(N::Source(Stat::PlusCounters), Do::Damage(To::Slot(0)))]);
        }),
        "Heroes' Bane" => s(&["This creature enters with four +1/+1 counters on it.", "{2}{G}{G}: Put X +1/+1 counters on this creature, where X is its power."], |d, _| {
            d.enters_counters = Some((4, Condition::Always));
            activated(d, "{2}{G}{G}", false, vec![], vec![run(N::Source(Stat::Power), Do::Counters(On::Source))]);
        }),
        "Pia, Determined Rebuilder" => s(&["When Pia enters, create a 1/1 colorless Thopter artifact creature token with flying.", "{5}{R}: Target creature gets +X/+0 until end of turn, where X is the number of artifacts you control."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(ONE, t.thopter)]);
            activated(d, "{5}{R}", false, vec![CREATURE], vec![pump(N::Permanents(W::You, What::ARTIFACT), On::Slot(0), 1, 0)]);
        }),
        "Cloudpost" => s(&["This land enters tapped.", "{T}: Add {C} for each Locus on the battlefield."], |d, _| {
            d.enters_tapped = true;
            activated(d, "", true, vec![], vec![mana(N::Permanents(W::Everyone, What::sub(&["Locus"])), Mana::Colorless)]);
        }),
        // ---- Spells ----
        "Mana Geyser" => s(&["Add {R} for each tapped land your opponents control."], |d, _| {
            let tapped = What { tapped: true, ..What::LAND };
            spell(d, vec![], vec![mana(N::Permanents(W::Opponents, tapped), Mana::Color(3))]);
        }),
        "Battle Hymn" => s(&["Add {R} for each creature you control."], |d, _| spell(d, vec![], vec![mana(YOUR_CREATURES, Mana::Color(3))])),
        "One with the Machine" => s(&["Draw cards equal to the greatest mana value among artifacts you control."], |d, _| {
            spell(d, vec![], vec![run(N::Greatest(Stat::ManaValue, W::You, What::ARTIFACT), Do::Draw(W::You))]);
        }),
        "Deluge of Doom" => s(&["All creatures get -X/-X until end of turn, where X is the number of card types among cards in your graveyard."], |d, _| {
            let all = On::Each(W::Everyone, What::CREATURE);
            spell(d, vec![], vec![pump(N::CardTypesInGraveyards(W::You), all, -1, -1)]);
        }),
        "Elemental Spectacle" => s(&["Vivid — Create a number of 5/5 red and green Elemental creature tokens equal to the number of colors among permanents you control. Then you gain life equal to the number of creatures you control."], |d, t| {
            spell(d, vec![], vec![
                tokens(N::ColorsAmong(W::You, What::ANY), t.grown("elemental_5_5_red_green")),
                run(YOUR_CREATURES, Do::GainLife(W::You)),
            ]);
        }),
        "Crypt Incursion" => s(&["Exile all creature cards from target player's graveyard. You gain 3 life for each card exiled this way."], |d, _| {
            const EXILED: N = N::ThisWay(W::Everyone, What::ANY);
            spell(d, vec![Filter::PLAYER], vec![
                a(W3cAEffect::ExileCards(W::Slot(0), What::CREATURE)),
                run(N::Times(3, &EXILED), Do::GainLife(W::You)),
            ]);
        }),
        "Grim Flowering" => s(&["Draw a card for each creature card in your graveyard."], |d, _| spell(d, vec![], vec![run(CREATURES_IN_YARD, Do::Draw(W::You))])),
        "Momentous Fall" => s(&["As an additional cost to cast this spell, sacrifice a creature.", "You draw cards equal to the sacrificed creature's power, then you gain life equal to its toughness."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
            spell(d, vec![], vec![
                run(N::Extra(Stat::Power), Do::Draw(W::You)),
                run(N::Extra(Stat::Toughness), Do::GainLife(W::You)),
            ]);
        }),
        // "That spell's mana value": as it was on the stack, X included, so counted before it leaves.
        "Access Denied" => s(&["Counter target spell. Create X 1/1 colorless Thopter artifact creature tokens with flying, where X is that spell's mana value."], |d, t| {
            spell(d, vec![SPELL], vec![keep(N::Slot(0, Stat::ManaValue)), Effect::Counter(0), tokens(N::Kept, t.thopter)]);
        }),
        "Spell Swindle" => s(&["Counter target spell. Create X Treasure tokens, where X is that spell's mana value."], |d, t| {
            spell(d, vec![SPELL], vec![keep(N::Slot(0, Stat::ManaValue)), Effect::Counter(0), tokens(N::Kept, t.treasure)]);
        }),
        "Electrosiphon" => s(&["Counter target spell. You get an amount of {E}  equal to its mana value."], |d, _| {
            spell(d, vec![SPELL], vec![keep(N::Slot(0, Stat::ManaValue)), Effect::Counter(0), run(N::Kept, Do::Energy)]);
        }),
        "Mass Appeal" => s(&["Draw a card for each Human you control."], |d, _| {
            spell(d, vec![], vec![run(N::Permanents(W::You, What::sub(&["Human"])), Do::Draw(W::You))]);
        }),
        "Soul's Majesty" => s(&["Draw cards equal to the power of target creature you control."], |d, _| {
            spell(d, vec![YOUR_CREATURE], vec![run(N::Slot(0, Stat::Power), Do::Draw(W::You))]);
        }),
        "Incite Rebellion" => s(&["For each player, Incite Rebellion deals damage to that player and each creature that player controls equal to the number of creatures they control."], |d, _| {
            // Each player's own count, all taken before any damage (one damage event).
            let theirs = N::Permanents(W::Each, What::CREATURE);
            spell(d, vec![], vec![run(theirs, Do::Damage(To::EachPlayerAndTheir(W::Everyone, What::CREATURE)))]);
        }),
        "Fall of the Hammer" => s(&["Target creature you control deals damage equal to its power to another target creature."], |d, _| {
            let first = Filter { lp_pd_pair: FIRST, ..YOUR_CREATURE };
            let second = Filter { lp_pd_pair: SECOND, ..CREATURE };
            spell(d, vec![first, second], vec![run(N::It(Stat::Power), Do::DamageBy(On::Slot(0), To::Slot(1)))]);
        }),
        "Massive Raid" => s(&["Massive Raid deals damage to any target equal to the number of creatures you control."], |d, _| spell(d, vec![Filter::ANY], vec![run(YOUR_CREATURES, Do::Damage(To::Slot(0)))])),
        "Ground Assault" => s(&["Ground Assault deals damage to target creature equal to the number of lands you control."], |d, _| spell(d, vec![CREATURE], vec![run(YOUR_LANDS, Do::Damage(To::Slot(0)))])),
        "Fists of Flame" => s(&["Draw a card. Until end of turn, target creature gains trample and gets +1/+0 for each card you've drawn this turn."], |d, _| {
            spell(d, vec![CREATURE], vec![
                draw(1),
                a(W3cAEffect::Grant(On::Slot(0), Keywords::TRAMPLE)),
                pump(N::Drawn(W::You), On::Slot(0), 1, 0),
            ]);
        }),
        "Curious Herd" => s(&["Choose target opponent. You create X 3/3 green Beast creature tokens, where X is the number of artifacts that player controls."], |d, t| {
            spell(d, vec![OPPONENT], vec![tokens(N::Permanents(W::Slot(0), What::ARTIFACT), t.grown("beast_3_3_green"))]);
        }),
        "Flame On!" => s(&["Put X +1/+1 counters on target creature, where X is the number of noncreature, nonland cards in your graveyard. It gains flying until end of turn.", "Rebound"], |d, _| {
            let spells = What { noncreature: true, nonland: true, ..What::ANY };
            spell(d, vec![CREATURE], vec![
                run(N::Cards(W::You, spells), Do::Counters(On::Slot(0))),
                a(W3cAEffect::Grant(On::Slot(0), Keywords::FLYING)),
                Effect::Rebound,
            ]);
        }),
        "Ugin's Insight" => s(&["Scry X, where X is the greatest mana value among permanents you control, then draw three cards."], |d, _| {
            spell(d, vec![], vec![run(N::Greatest(Stat::ManaValue, W::You, What::ANY), Do::Scry), draw(3)]);
        }),
        "Body Count" => s(&["Spectacle {B}", "Draw a card for each creature that died under your control this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            spell(d, vec![], vec![run(N::CreaturesDied(W::You, false), Do::Draw(W::You))]);
            d.alt_cost = Some((ManaCost::parse("{B}").expect("cost"), 0));
            d.mana_ext.spectacle = true;
        }),
        "Recurring Insight" => s(&["Draw cards equal to the number of cards in target opponent's hand.", "Rebound"], |d, _| {
            spell(d, vec![OPPONENT], vec![run(N::Hand(W::Slot(0)), Do::Draw(W::You)), Effect::Rebound]);
        }),
        "Spectral Deluge" => s(&["Return each creature your opponents control with toughness X or less to its owner's hand, where X is the number of Islands you control.", "Foretell {1}{U}{U}"], |d, _| {
            let bounce = Do::ReturnToHandAtMost(Stat::Toughness, W::Opponents, What::CREATURE);
            spell(d, vec![], vec![run(N::Permanents(W::You, What::sub(&["Island"])), bounce)]);
            foretell(d, "{1}{U}{U}");
        }),
        "Commander's Insight" => s(&["Target player draws X cards plus an additional card for each time they've cast a commander from the command zone this game."], |d, _| {
            const DRAWN: N = N::Sum(&[N::X, N::CommanderCasts(W::Slot(0))]);
            spell(d, vec![Filter::PLAYER], vec![run(DRAWN, Do::Draw(W::Slot(0)))]);
        }),
        "Terisiare's Devastation" => s(&["You lose X life and create X tapped Powerstone tokens. Then all creatures get -1/-1 until end of turn for each artifact you control."], |d, t| {
            spell(d, vec![], vec![
                run(N::X, Do::LoseLife(W::You)),
                run(N::X, Do::TokensTapped { def: t.powerstone }),
                pump(N::Permanents(W::You, What::ARTIFACT), On::Each(W::Everyone, What::CREATURE), -1, -1),
            ]);
        }),
        "Nova Flame" => s(&["Put X +1/+1 counters on target creature you control. It deals damage equal to its power to each other creature."], |d, _| {
            let hit = Do::DamageBy(On::Slot(0), To::Objects(On::EachBut(0, W::Everyone, What::CREATURE)));
            spell(d, vec![YOUR_CREATURE], vec![
                run(N::X, Do::Counters(On::Slot(0))),
                run(N::Slot(0, Stat::Power), hit),
            ]);
        }),
        // ---- League cards ----
        "Endless Ranks of the Dead" => s(&["At the beginning of your upkeep, create X 2/2 black Zombie creature tokens, where X is half the number of Zombies you control, rounded down."], |d, t| {
            const ZOMBIES: N = N::Permanents(W::You, What::sub(&["Zombie"]));
            on(d, YOUR_UPKEEP, vec![], vec![tokens(N::HalfDown(&ZOMBIES), t.zombie)]);
        }),
        "Diregraf Colossus" => s(&["This creature enters with a +1/+1 counter on it for each Zombie card in your graveyard.", "Whenever you cast a Zombie spell, create a tapped 2/2 black Zombie creature token."], |d, t| {
            d.subsystems.w3c_a.enters_counters = Some(N::Cards(W::You, What::sub(&["Zombie"])));
            let zombie = run(ONE, Do::TokensTapped { def: t.zombie });
            on(d, When::YouCastSubtype("Zombie"), vec![], vec![zombie]);
        }),
        "Olivia's Wrath" => s(&["Each non-Vampire creature gets -X/-X until end of turn, where X is the number of Vampires you control."], |d, _| {
            let others = What { not_subtypes: &["Vampire"], ..What::CREATURE };
            let x = N::Permanents(W::You, What::sub(&["Vampire"]));
            spell(d, vec![], vec![pump(x, On::Each(W::Everyone, others), -1, -1)]);
        }),
        "Within Range" => s(&["When this enchantment enters, create two 1/1 red Warrior creature tokens.", "Whenever you attack, each opponent loses life equal to the number of creatures attacking them."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(N::Fixed(2), t.warrior)]);
            on(d, When::YouAttack, vec![], vec![run(N::AttackersOf(W::Each), Do::LoseLife(W::Opponents))]);
        }),
        "Keep Watch" => s(&["Draw a card for each attacking creature."], |d, _| {
            let attacking = What { attacking: true, ..What::CREATURE };
            spell(d, vec![], vec![run(N::Permanents(W::Everyone, attacking), Do::Draw(W::You))]);
        }),
        "Goblin Piledriver" => s(&["Protection from blue", "Whenever this creature attacks, it gets +2/+0 until end of turn for each other attacking Goblin."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, true, false, false, false];
            let others = What { attacking: true, ..What::sub(&["Goblin"]).other() };
            on(d, When::Attacks, vec![], vec![pump(N::Permanents(W::Everyone, others), On::Source, 2, 0)]);
        }),
        "Walking Archive" => s(&["This creature enters with a +1/+1 counter on it.", "At the beginning of each player's upkeep, that player draws a card for each +1/+1 counter on this creature.", "{2}{W}{U}: Put a +1/+1 counter on this creature."], |d, _| {
            d.enters_counters = Some((1, Condition::Always));
            let draws = run(N::Source(Stat::PlusCounters), Do::Draw(W::Active));
            on(d, When::Upkeep { your_turn_only: false }, vec![], vec![draws]);
            activated(d, "{2}{W}{U}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Aerith Gainsborough" => s(&["Whenever you gain life, put a +1/+1 counter on Aerith Gainsborough.", "When Aerith Gainsborough dies, put X +1/+1 counters on each legendary creature you control, where X is the number of +1/+1 counters on Aerith Gainsborough."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
            let legends = On::Each(W::You, What { legendary: true, ..What::CREATURE });
            on(d, When::Dies, vec![], vec![run(N::Source(Stat::PlusCounters), Do::Counters(legends))]);
        }),
        "Dancing from Dark to Dawn" => s(&["Whenever you cast a creature spell, put X +1/+1 counters on target creature you control, where X is that spell's mana value.", "Landfall — Whenever a land you control enters, create a 2/2 green Bear creature token."], |d, t| {
            let counters = run(N::Extra(Stat::ManaValue), Do::Counters(On::Slot(0)));
            on(d, When::YouCastCreature, vec![YOUR_CREATURE], vec![counters]);
            on(d, When::LandYouControlEnters, vec![], vec![tokens(ONE, t.bear)]);
        }),
        "Mercadia's Downfall" => s(&["Each attacking creature gets +1/+0 until end of turn for each nonbasic land defending player controls."], |d, _| {
            let attackers = On::Each(W::Everyone, What { attacking: true, ..What::CREATURE });
            let lands = N::Permanents(W::DefendingIt, What { nonbasic: true, ..What::LAND });
            spell(d, vec![], vec![pump(lands, attackers, 1, 0)]);
        }),
        "Crowded Crypt" => s(&["{T}: Add {B}.", "Whenever a creature you control dies, put a corpse counter on this artifact.", "{4}{B}{B}, {T}, Sacrifice this artifact: Create a 2/2 black Zombie creature token with decayed for each corpse counter on this artifact."], |d, t| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            on(d, When::CreatureYouControlDies, vec![], vec![Effect::KindCounterSelf(1)]);
            let n = activated(d, "{4}{B}{B}", true, vec![], vec![tokens(N::Source(Stat::KindCounters), t.zombie_decayed)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Volcanic Torrent" => s(&["Cascade", "Volcanic Torrent deals X damage to each creature and planeswalker your opponents control, where X is the number of spells you've cast this turn."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            let theirs = On::Each(W::Opponents, What { planeswalker: true, ..What::CREATURE });
            spell(d, vec![], vec![run(N::SpellsCast(W::You), Do::Damage(To::Objects(theirs)))]);
        }),
        "Lock and Load" => s(&["Draw a card, then draw a card for each other instant and sorcery spell you've cast this turn.", "Plot {3}{U}"], |d, _| {
            spell(d, vec![], vec![draw(1), run(N::OtherInstantsSorceriesCast, Do::Draw(W::You))]);
            plot(d, "{3}{U}");
        }),
        "Pyretic Charge" => s(&["Discard your hand, then draw four cards. For each card discarded this way, creatures you control get +1/+0 until end of turn.", "Plot {3}{R}"], |d, _| {
            let all = On::Each(W::You, What::CREATURE);
            spell(d, vec![], vec![keep(N::Hand(W::You)), Effect::YouDiscardHand, draw(4), pump(N::Kept, all, 1, 0)]);
            plot(d, "{3}{R}");
        }),
        "Gempalm Incinerator" => s(&["Cycling {1}{R}", "When you cycle this card, you may have it deal X damage to target creature, where X is the number of Goblins on the battlefield."], |d, _| {
            let n = activated(d, "{1}{R}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            let goblins = N::Permanents(W::Everyone, What::sub(&["Goblin"]));
            may(d, When::YouCycleThis, vec![CREATURE], vec![run(goblins, Do::Damage(To::Slot(0)))]);
        }),
        "Descent into Avernus" => s(&["At the beginning of your upkeep, put two descent counters on this enchantment. Then each player creates X Treasure tokens and this enchantment deals X damage to each player, where X is the number of descent counters on this enchantment."], |d, t| {
            let x = N::Source(Stat::KindCounters);
            on(d, YOUR_UPKEEP, vec![], vec![
                Effect::KindCounterSelf(2),
                run(x, Do::Tokens { who: W::Everyone, def: t.treasure }),
                run(x, Do::Damage(To::Players(W::Everyone))),
            ]);
        }),
        "Syphon Soul" => s(&["Syphon Soul deals 2 damage to each other player. You gain life equal to the damage dealt this way."], |d, _| {
            spell(d, vec![], vec![
                run(N::Fixed(2), Do::Damage(To::Players(W::Opponents))),
                run(N::DamageDealtThisWay, Do::GainLife(W::You)),
            ]);
        }),
        "Creeping Bloodsucker" => s(&["At the beginning of your upkeep, this creature deals 1 damage to each opponent. You gain life equal to the damage dealt this way."], |d, _| {
            on(d, YOUR_UPKEEP, vec![], vec![
                run(ONE, Do::Damage(To::Players(W::Opponents))),
                run(N::DamageDealtThisWay, Do::GainLife(W::You)),
            ]);
        }),
        "Glittering Stockpile" => s(&["{T}: Add {R}. Put a stash counter on this artifact.", "{T}, Sacrifice this artifact: Add X mana of any one color, where X is the number of stash counters on this artifact."], |d, _| {
            activated(d, "", true, vec![], vec![mana(ONE, Mana::Color(3)), Effect::KindCounterSelf(1)]);
            let n = activated(d, "", true, vec![], vec![mana(N::Source(Stat::KindCounters), Mana::OneColor)]);
            d.activated[n].sacrifice_self = true;
        }),
        // ---- More ----
        "Tromell, Seymour's Butler" => s(&["Each other nontoken creature you control enters with an additional +1/+1 counter on it.", "{1}, {T}: Proliferate X times, where X is the number of nontoken creatures you control that entered this turn."], |d, _| {
            d.subsystems.w3c_a.others_enter_counters = Some((TOKENS_ARE_NOT_CARDS, ONE));
            let new = What { entered_this_turn: true, ..TOKENS_ARE_NOT_CARDS };
            activated(d, "{1}", true, vec![], vec![run(N::Permanents(W::You, new), Do::Proliferate)]);
        }),
        "Karn, Gilded Guardian" => s(&["When Karn enters, draw a card for each color among other artifacts you control."], |d, _| {
            let colors = N::ColorsAmong(W::You, What::ARTIFACT.other());
            on(d, When::Enters, vec![], vec![run(colors, Do::Draw(W::You))]);
        }),
        "Goblin Razerunners" => s(&["{1}{R}, Sacrifice a land: Put a +1/+1 counter on this creature.", "At the beginning of your end step, you may have this creature deal damage equal to the number of +1/+1 counters on it to target player or planeswalker."], |d, _| {
            let n = activated(d, "{1}{R}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_land = true;
            let target = Filter { planeswalkers: true, ..Filter::PLAYER };
            may(d, YOUR_END, vec![target], vec![run(N::Source(Stat::PlusCounters), Do::Damage(To::Slot(0)))]);
        }),
        "Haldir, Lórien Lieutenant" => s(&["Haldir enters with X +1/+1 counters on it.", "{5}{G}: Until end of turn, other Elves you control gain vigilance and get +1/+1 for each +1/+1 counter on Haldir."], |d, _| {
            d.enters_with_x_counters = true;
            let elves = On::Each(W::You, What { creature: true, ..What::sub(&["Elf"]).other() });
            activated(d, "{5}{G}", false, vec![], vec![
                a(W3cAEffect::Grant(elves, Keywords::VIGILANCE)),
                pump(N::Source(Stat::PlusCounters), elves, 1, 1),
            ]);
        }),
        "Lena, Selfless Champion" => s(&["When Lena enters, create a 1/1 white Soldier creature token for each nontoken creature you control.", "Sacrifice Lena: Creatures you control with power less than Lena's power gain indestructible until end of turn."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(N::Permanents(W::You, TOKENS_ARE_NOT_CARDS), t.soldier)]);
            // Lena is the cost: her power as she last existed.
            let weaker = On::EachBelow(W::You, What::CREATURE, Stat::Power, &N::Source(Stat::Power));
            let n = activated(d, "", false, vec![], vec![a(W3cAEffect::Grant(weaker, Keywords::INDESTRUCTIBLE))]);
            d.activated[n].sacrifice_self = true;
        }),
        "Improvised Arsenal" => s(&["Equipped creature gets +1/+0 for each artifact you control.", "{4}{R}: Create a token that's a copy of this Equipment.", "Equip {R}"], |d, _| {
            per(d, Scope::Attached, 1, 0, N::Permanents(W::You, What::ARTIFACT));
            let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
            activated(d, "{4}{R}", false, vec![], vec![copy]);
            equip(d, "{R}");
        }),
        "Deadly Tempest" => s(&["Destroy all creatures. Each player loses life equal to the number of creatures they controlled that were destroyed this way."], |d, _| {
            spell(d, vec![], vec![
                a(W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE))),
                run(N::ThisWay(W::Each, What::ANY), Do::LoseLife(W::Everyone)),
            ]);
        }),
        "The Swarmlord" => s(&["Rapid Regeneration — The Swarmlord enters with two +1/+1 counters on it for each time you've cast your commander from the command zone this game.", "Xenos Cunning — Whenever a creature you control with a counter on it dies, draw a card."], |d, _| {
            d.subsystems.w3c_a.enters_counters = Some(N::Times(2, &N::CommanderCasts(W::You)));
            on(d, When::CreatureYouControlWithCountersDies, vec![], vec![draw(1)]);
        }),
        "Noxious Gearhulk" => s(&["When this creature enters, you may destroy another target creature. If a creature is destroyed this way, you gain life equal to its toughness."], |d, _| {
            let other = Filter { other: true, ..CREATURE };
            let gain = run(N::ThisWayTotal(Stat::Toughness, W::Everyone), Do::GainLife(W::You));
            may(d, When::Enters, vec![other], vec![a(W3cAEffect::Destroy(On::Slot(0))), gain]);
        }),
        "Spoils of Blood" => s(&["Create an X/X black Horror creature token, where X is the number of creatures that died this turn."], |d, t| {
            d.subsystems.w3c_a.counts_deaths = true;
            // "An X/X black Horror": with nothing dead a 0/0.
            spell(d, vec![], vec![run(N::CreaturesDied(W::Everyone, false), Do::TokenXx { def: t.horror_black })]);
        }),
        "Flaming Tyrannosaurus" => s(&["Paradox — Whenever you cast a spell from anywhere other than your hand, this creature deals 3 damage to any target. Then put a +1/+1 counter on this creature.", "When this creature dies, it deals damage equal to its power to each opponent."], |d, _| {
            let hit = run(N::Fixed(3), Do::Damage(To::Slot(0)));
            on(d, When::LpPbYouCastNotFromHand, vec![Filter::ANY], vec![hit, Effect::CountersSelf { n: 1 }]);
            on(d, When::Dies, vec![], vec![run(N::Source(Stat::Power), Do::Damage(To::Players(W::Opponents)))]);
        }),
        "Syphon Mind" => s(&["Each other player discards a card. You draw a card for each card discarded this way."], |d, _| {
            // Everyone with a card discards one, so the count is known before the choices.
            spell(d, vec![], vec![
                keep(N::OpponentsWithHandAtLeast(1)),
                Effect::Discard { who: Who::EachOpponent, n: 1 },
                run(N::Kept, Do::Draw(W::You)),
            ]);
        }),
        "Vault 12: The Necropolis" => s(&["I — Each player gets three rad counters.", "II — Create X 2/2 black Zombie Mutant creature tokens, where X is the total number of rad counters among players.", "III — Put two +1/+1 counters on each creature you control that's a Zombie or Mutant."], |d, t| {
            // Trigger 3 is the rad trigger, as Screeching Scorchbeast's.
            let rad = LpNEffect::GetRad { who: Who::You, each_player: true, n: 3, trigger: 3 };
            chapter(d, 1, Ability::new(vec![], vec![Effect::LaneLpN(rad)]));
            chapter(d, 2, Ability::new(vec![], vec![tokens(N::RadCounters(W::Everyone), t.zombie_mutant)]));
            let mutants = On::Each(W::You, What { creature: true, ..What::sub(&["Zombie", "Mutant"]) });
            chapter(d, 3, Ability::new(vec![], vec![run(N::Fixed(2), Do::Counters(mutants))]));
            on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
        }),
        "Thraben Charm" => s(&["Choose one —", "• Thraben Charm deals damage equal to twice the number of creatures you control to target creature.", "• Destroy target enchantment.", "• Exile any number of target players' graveyards."], |d, _| {
            const TWICE: N = N::Times(2, &YOUR_CREATURES);
            let seats = bolt_core::game::MAX_SEATS as u8;
            let yards = (0..seats).map(|i| Effect::ExileGraveyard { who: Who::TargetPlayer(i) }).collect();
            let enchantment = Filter { artifacts: false, ..ART_ENCH };
            modes(d, vec![
                Ability::new(vec![CREATURE], vec![run(TWICE, Do::Damage(To::Slot(0)))]),
                Ability::new(vec![enchantment], vec![Effect::Destroy(0)]),
                up_to(vec![Filter::PLAYER; seats as usize], yards),
            ]);
        }),
        // ---- Batch 5: continuous ----
        "Tempest Djinn" => s(&["This creature gets +1/+0 for each basic Island you control."], |d, _| {
            per(d, Scope::This, 1, 0, N::Permanents(W::You, What { basic: true, ..What::sub(&["Island"]) }));
        }),
        "Wight of Precinct Six" => s(&["This creature gets +1/+1 for each creature card in your opponents' graveyards."], |d, _| per(d, Scope::This, 1, 1, N::Cards(W::Opponents, What::CREATURE))),
        "The Last Ride" => s(&["The Last Ride gets -X/-X, where X is your life total.", "{2}{B}, Pay 2 life: Draw a card.", "Crew 2"], |d, _| {
            per(d, Scope::This, -1, -1, N::LifeTotal(W::You));
            let n = activated(d, "{2}{B}", false, vec![], vec![draw(1)]);
            d.activated[n].life = 2;
            crew(d, 2);
        }),
        "Emissary Escort" => s(&["This creature gets +X/+0, where X is the greatest mana value among other artifacts you control."], |d, _| {
            per(d, Scope::This, 1, 0, N::Greatest(Stat::ManaValue, W::You, What::ARTIFACT.other()));
        }),
        "Commander's Insignia" => s(&["Creatures you control get +1/+1 for each time you've cast your commander from the command zone this game."], |d, _| per(d, Scope::YourCreatures, 1, 1, N::CommanderCasts(W::You))),
        "Seven Dwarves" => s(&["This creature gets +1/+1 for each other creature named Seven Dwarves you control.", "A deck can have up to seven cards named Seven Dwarves."], |d, _| {
            let others = What { named: Some("Seven Dwarves"), ..What::CREATURE.other() };
            per(d, Scope::This, 1, 1, N::Permanents(W::You, others));
        }),
        "Xande, Dark Mage" => s(&["Xande gets +1/+1 for each noncreature, nonland card in your graveyard."], |d, _| {
            let spells = What { noncreature: true, nonland: true, ..What::ANY };
            per(d, Scope::This, 1, 1, N::Cards(W::You, spells));
        }),
        "Academy Instructor" => s(&["This creature gets +1/+0 for each Officer token you control.", "Whenever you cast a noncreature spell, create a 1/1 red Officer creature token."], |d, t| {
            per(d, Scope::This, 1, 0, N::Permanents(W::You, What { token: true, ..What::sub(&["Officer"]) }));
            on(d, When::YouCastNoncreature, vec![], vec![tokens(ONE, t.grown("officer_1_1_red"))]);
        }),
        // ---- `*` ----
        "Collective Drone" => s(&["Collective Drone's power is equal to the number of artifact creatures you control."], |d, _| {
            let n = N::Permanents(W::You, What { artifact_creature: true, ..What::ANY });
            d.subsystems.w3c_a.cda = Some((Some(n), None));
        }),
        "Wilderness Elemental" => s(&["Wilderness Elemental's power is equal to the number of nonbasic lands your opponents control."], |d, _| {
            let n = N::Permanents(W::Opponents, What { nonbasic: true, ..What::LAND });
            d.subsystems.w3c_a.cda = Some((Some(n), None));
        }),
        "Drove of Elves" => s(&["Drove of Elves's power and toughness are each equal to the number of green permanents you control."], |d, _| {
            let n = N::Permanents(W::You, What { color: Some(4), ..What::ANY });
            d.subsystems.w3c_a.cda = Some((Some(n), Some(n)));
        }),
        "Kraven, Proud Predator" => s(&["Top of the Food Chain — Kraven's power is equal to the greatest mana value among permanents you control."], |d, _| {
            d.subsystems.w3c_a.cda = Some((Some(N::Greatest(Stat::ManaValue, W::You, What::ANY)), None));
        }),
        "Soulless One" => s(&["Soulless One's power and toughness are each equal to the number of Zombies on the battlefield plus the number of Zombie cards in all graveyards."], |d, _| {
            const ZOMBIES: N = N::Sum(&[
                N::Permanents(W::Everyone, What::sub(&["Zombie"])),
                N::Cards(W::Everyone, What::sub(&["Zombie"])),
            ]);
            d.subsystems.w3c_a.cda = Some((Some(ZOMBIES), Some(ZOMBIES)));
        }),
        "Rubblehulk" => s(&["Rubblehulk's power and toughness are each equal to the number of lands you control.", "Bloodrush — {1}{R}{G}, Discard this card: Target attacking creature gets +X/+X until end of turn, where X is the number of lands you control."], |d, _| {
            d.subsystems.w3c_a.cda = Some((Some(YOUR_LANDS), Some(YOUR_LANDS)));
            let attacker = Filter { attacking: true, ..CREATURE };
            let n = activated(d, "{1}{R}{G}", false, vec![attacker], vec![pump(YOUR_LANDS, On::Slot(0), 1, 1)]);
            d.activated[n].from_hand_discard = true;
        }),
        // ---- As it enters ----
        "Luxknight Breacher" => s(&["This creature enters with a +1/+1 counter on it for each other creature and/or artifact you control."], |d, _| {
            let others = What { artifact: true, ..What::CREATURE.other() };
            d.subsystems.w3c_a.enters_counters = Some(N::Permanents(W::You, others));
        }),
        "Sautekh Immortal" => s(&["Elite Troops — This creature enters with a +1/+1 counter on it for each creature that died this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            d.subsystems.w3c_a.enters_counters = Some(N::CreaturesDied(W::Everyone, false));
        }),
        "Marketback Walker" => s(&["This creature enters with X +1/+1 counters on it.", "{4}: Put a +1/+1 counter on this creature.", "When this creature dies, draw a card for each +1/+1 counter on it."], |d, _| {
            d.enters_with_x_counters = true;
            activated(d, "{4}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            on(d, When::Dies, vec![], vec![run(N::Source(Stat::PlusCounters), Do::Draw(W::You))]);
        }),
        // ---- When it enters ----
        "Aven Gagglemaster" => s(&["When this creature enters, you gain 2 life for each creature you control with flying."], |d, _| {
            const FLIERS: N = N::Permanents(W::You, What { keywords: Some(Keywords::FLYING), ..What::CREATURE });
            on(d, When::Enters, vec![], vec![run(N::Times(2, &FLIERS), Do::GainLife(W::You))]);
        }),
        "Earthshaker Dreadmaw" => s(&["When this creature enters, draw a card for each other Dinosaur you control."], |d, _| {
            let others = N::Permanents(W::You, What::sub(&["Dinosaur"]).other());
            on(d, When::Enters, vec![], vec![run(others, Do::Draw(W::You))]);
        }),
        "Shaman of the Pack" => s(&["When this creature enters, target opponent loses life equal to the number of Elves you control."], |d, _| {
            let elves = N::Permanents(W::You, What::sub(&["Elf"]));
            on(d, When::Enters, vec![OPPONENT], vec![run(elves, Do::LoseLife(W::Slot(0)))]);
        }),
        "Voice of Many" => s(&["When this creature enters, draw a card for each opponent who controls fewer creatures than you."], |d, _| {
            on(d, When::Enters, vec![], vec![run(N::OpponentsControllingFewer(What::CREATURE), Do::Draw(W::You))]);
        }),
        "Luminollusk" => s(&["Vivid — When this creature enters, you gain life equal to the number of colors among permanents you control."], |d, _| {
            on(d, When::Enters, vec![], vec![run(N::ColorsAmong(W::You, What::ANY), Do::GainLife(W::You))]);
        }),
        "Liliana's Standard Bearer" => s(&["When this creature enters, draw X cards, where X is the number of creatures that died under your control this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            on(d, When::Enters, vec![], vec![run(N::CreaturesDied(W::You, false), Do::Draw(W::You))]);
        }),
        "Whiptongue Hydra" => s(&["When this creature enters, destroy all creatures with flying. Put a +1/+1 counter on this creature for each creature destroyed this way."], |d, _| {
            let fliers = What { keywords: Some(Keywords::FLYING), ..What::CREATURE };
            let counters = run(N::ThisWay(W::Everyone, What::ANY), Do::Counters(On::Source));
            on(d, When::Enters, vec![], vec![a(W3cAEffect::Destroy(On::Each(W::Everyone, fliers))), counters]);
        }),
        // The card's number doesn't change zone to zone; kept before it moves.
        "Razor Hippogriff" => s(&["When this creature enters, return target artifact card from your graveyard to your hand. You gain life equal to that card's mana value."], |d, _| {
            let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
            let gain = run(N::Kept, Do::GainLife(W::You));
            on(d, When::Enters, vec![card], vec![keep(N::Slot(0, Stat::ManaValue)), Effect::Bounce(0), gain]);
        }),
        "Sister Hospitaller" => s(&["Medicus Ministorum — When this creature enters, return target creature card from your graveyard to the battlefield. You gain life equal to its mana value."], |d, _| {
            let card = graveyard_cards(true, Controller::You);
            let gain = run(N::Kept, Do::GainLife(W::You));
            on(d, When::Enters, vec![card], vec![keep(N::Slot(0, Stat::ManaValue)), Effect::Reanimate(0), gain]);
        }),
        "Explosive Prodigy" => s(&["Vivid — When this creature enters, it deals X damage to target creature an opponent controls, where X is the number of colors among permanents you control."], |d, _| {
            let hit = run(N::ColorsAmong(W::You, What::ANY), Do::Damage(To::Slot(0)));
            on(d, When::Enters, vec![OPP_CREATURE], vec![hit]);
        }),
        "Prophet of the Scarab" => s(&["When this creature enters, draw cards equal to the number of Zombies you control or the number of Zombie cards in your graveyard, whichever is greater."], |d, _| {
            const MORE: N = N::Max(&[
                N::Permanents(W::You, What::sub(&["Zombie"])),
                N::Cards(W::You, What::sub(&["Zombie"])),
            ]);
            on(d, When::Enters, vec![], vec![run(MORE, Do::Draw(W::You))]);
        }),
        "Memnarch, the Warden" => s(&["When Memnarch enters, create two 1/1 colorless Myr artifact creature tokens.", "Whenever Memnarch attacks, draw a card for each artifact you control."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(N::Fixed(2), t.myr)]);
            on(d, When::Attacks, vec![], vec![run(N::Permanents(W::You, What::ARTIFACT), Do::Draw(W::You))]);
        }),
        "Inspired Sphinx" => s(&["When this creature enters, draw cards equal to the number of opponents you have.", "{3}{U}: Create a 1/1 colorless Thopter artifact creature token with flying."], |d, t| {
            on(d, When::Enters, vec![], vec![run(N::OpponentCount, Do::Draw(W::You))]);
            activated(d, "{3}{U}", false, vec![], vec![tokens(ONE, t.thopter)]);
        }),
        // ---- Attacks and combat damage ----
        "Rampaging Brontodon" => s(&["Whenever this creature attacks, it gets +1/+1 until end of turn for each land you control."], |d, _| on(d, When::Attacks, vec![], vec![pump(YOUR_LANDS, On::Source, 1, 1)])),
        "Eagle of the Great Shelf" => s(&["Whenever this creature attacks, it gets +1/+1 until end of turn for each other creature you control."], |d, _| {
            on(d, When::Attacks, vec![], vec![pump(N::Permanents(W::You, What::CREATURE.other()), On::Source, 1, 1)]);
        }),
        "Spider-Mobile" => s(&["Whenever this Vehicle attacks or blocks, it gets +1/+1 until end of turn for each Spider you control.", "Crew 2"], |d, _| {
            for when in [When::Attacks, When::Blocks] {
                on(d, when, vec![], vec![pump(N::Permanents(W::You, What::sub(&["Spider"])), On::Source, 1, 1)]);
            }
            crew(d, 2);
        }),
        "Firebird, Blazing Ranger" => s(&["Whenever Firebird attacks, other attacking creatures get +X/+0 until end of turn, where X is Firebird's power."], |d, _| {
            let others = On::Each(W::Everyone, What { attacking: true, ..What::CREATURE.other() });
            on(d, When::Attacks, vec![], vec![pump(N::Source(Stat::Power), others, 1, 0)]);
        }),
        "Wild Beastmaster" => s(&["Whenever this creature attacks, each other creature you control gets +X/+X until end of turn, where X is this creature's power."], |d, _| {
            let others = On::Each(W::You, What::CREATURE.other());
            on(d, When::Attacks, vec![], vec![pump(N::Source(Stat::Power), others, 1, 1)]);
        }),
        "Captain America, Wings of Freedom" => s(&["Flying, first strike, ward {1}", "Whenever Captain America attacks, each other Hero you control gets +X/+X until end of turn, where X is Captain America's toughness."], |d, _| {
            d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::FIRST_STRIKE);
            d.ward = ManaCost::parse("{1}");
            let heroes = On::Each(W::You, What { creature: true, ..What::sub(&["Hero"]).other() });
            on(d, When::Attacks, vec![], vec![pump(N::Source(Stat::Toughness), heroes, 1, 1)]);
        }),
        "Barret Wallace" => s(&["Whenever Barret Wallace attacks, it deals damage equal to the number of equipped creatures you control to defending player."], |d, _| {
            let equipped = N::Permanents(W::You, What { equipped: true, ..What::CREATURE });
            on(d, When::Attacks, vec![], vec![run(equipped, Do::Damage(To::Players(W::About)))]);
        }),
        "Ancestor Dragon" => s(&["Whenever one or more creatures you control attack, you gain 1 life for each attacking creature."], |d, _| {
            let attacking = N::Permanents(W::You, What { attacking: true, ..What::CREATURE });
            on(d, When::YouAttack, vec![], vec![run(attacking, Do::GainLife(W::You))]);
        }),
        "Diviner Spirit" => s(&["Whenever this creature deals combat damage to a player, you and that player each draw that many cards."], |d, _| {
            let both = vec![run(N::Amount, Do::Draw(W::You)), run(N::Amount, Do::Draw(W::About))];
            on(d, When::DealsCombatDamageToPlayer, vec![], both);
        }),
        // ---- Other triggers ----
        "Cradle of Vitality" => s(&["Whenever you gain life, you may pay {1}{W}. If you do, put a +1/+1 counter on target creature for each 1 life you gained."], |d, _| {
            let pay = Effect::MayPay(ManaCost::parse("{1}{W}").expect("cost"));
            on(d, When::YouGainLife, vec![CREATURE], vec![pay, run(N::Amount, Do::Counters(On::Slot(0)))]);
        }),
        "Hope Estheim" => s(&["At the beginning of your end step, each opponent mills X cards, where X is the amount of life you gained this turn."], |d, _| on(d, YOUR_END, vec![], vec![run(N::LifeGained(W::You), Do::Mill(W::Opponents))])),
        "Priest of the Crossing" => s(&["At the beginning of each end step, put X +1/+1 counters on each creature you control, where X is the number of creatures that died under your control this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            let counters = run(N::CreaturesDied(W::You, false), Do::Counters(On::Each(W::You, What::CREATURE)));
            on(d, When::EndStep { your_turn_only: false }, vec![], vec![counters]);
        }),
        "Corpse Augur" => s(&["When this creature dies, you draw X cards and you lose X life, where X is the number of creature cards in target player's graveyard."], |d, _| {
            on(d, When::Dies, vec![Filter::PLAYER], draw_and_lose(N::Cards(W::Slot(0), What::CREATURE)));
        }),
        "Bloodtracker" => s(&["{B}, Pay 2 life: Put a +1/+1 counter on this creature.", "When this creature leaves the battlefield, draw a card for each +1/+1 counter on it."], |d, _| {
            let n = activated(d, "{B}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].life = 2;
            on(d, When::LeavesBattlefield, vec![], vec![run(N::Source(Stat::PlusCounters), Do::Draw(W::You))]);
        }),
        "Gempalm Polluter" => s(&["Cycling {B}{B}", "When you cycle this card, you may have target player lose life equal to the number of Zombies on the battlefield."], |d, _| {
            let n = activated(d, "{B}{B}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
            let zombies = N::Permanents(W::Everyone, What::sub(&["Zombie"]));
            may(d, When::YouCycleThis, vec![Filter::PLAYER], vec![run(zombies, Do::LoseLife(W::Slot(0)))]);
        }),
        // ---- Activated ----
        "Shepherd of Rot" => s(&["{T}: Each player loses 1 life for each Zombie on the battlefield."], |d, _| {
            let zombies = N::Permanents(W::Everyone, What::sub(&["Zombie"]));
            activated(d, "", true, vec![], vec![run(zombies, Do::LoseLife(W::Everyone))]);
        }),
        "Immaculate Magistrate" => s(&["{T}: Put a +1/+1 counter on target creature for each Elf you control."], |d, _| {
            let elves = N::Permanents(W::You, What::sub(&["Elf"]));
            activated(d, "", true, vec![CREATURE], vec![run(elves, Do::Counters(On::Slot(0)))]);
        }),
        "Timberwatch Elf" => s(&["{T}: Target creature gets +X/+X until end of turn, where X is the number of Elves on the battlefield."], |d, _| {
            let elves = N::Permanents(W::Everyone, What::sub(&["Elf"]));
            activated(d, "", true, vec![CREATURE], vec![pump(elves, On::Slot(0), 1, 1)]);
        }),
        "Insight Engine" => s(&["{2}, {T}: Put a charge counter on this artifact, then draw a card for each charge counter on it."], |d, _| {
            let draws = run(N::Source(Stat::KindCounters), Do::Draw(W::You));
            activated(d, "{2}", true, vec![], vec![Effect::KindCounterSelf(1), draws]);
        }),
        "Gran Pulse Ochu" => s(&["{8}: Until end of turn, this creature gets +1/+1 for each permanent card in your graveyard."], |d, _| {
            activated(d, "{8}", false, vec![], vec![pump(N::Cards(W::You, PERMANENTS), On::Source, 1, 1)]);
        }),
        "Hoard-Smelter Dragon" => s(&["{3}{R}: Destroy target artifact. This creature gets +X/+0 until end of turn, where X is that artifact's mana value."], |d, _| {
            activated(d, "{3}{R}", false, vec![ARTIFACT], vec![
                keep(N::Slot(0, Stat::ManaValue)),
                Effect::Destroy(0),
                pump(N::Kept, On::Source, 1, 0),
            ]);
        }),
        "Hellkite Igniter" => s(&["{1}{R}: This creature gets +X/+0 until end of turn, where X is the number of artifacts you control."], |d, _| {
            activated(d, "{1}{R}", false, vec![], vec![pump(N::Permanents(W::You, What::ARTIFACT), On::Source, 1, 0)]);
        }),
        "Chameleon Colossus" => s(&["Changeling", "Protection from black", "{2}{G}{G}: This creature gets +X/+X until end of turn, where X is its power."], |d, _| {
            d.changeling = true;
            static_on(d, Scope::This, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").protection = [false, false, true, false, false];
            activated(d, "{2}{G}{G}", false, vec![], vec![pump(N::Source(Stat::Power), On::Source, 1, 1)]);
        }),
        "Mercurial Chemister" => s(&["{U}, {T}: Draw two cards.", "{R}, {T}, Discard a card: This creature deals damage to target creature equal to the discarded card's mana value."], |d, _| {
            activated(d, "{U}", true, vec![], vec![draw(2)]);
            let hit = run(N::Extra(Stat::ManaValue), Do::Damage(To::Slot(0)));
            let n = activated(d, "{R}", true, vec![CREATURE], vec![hit]);
            d.activated[n].discard_any_card = true;
            d.activated[n].victim_in_extra = true;
        }),
        "Empowered Autogenerator" => s(&["This artifact enters tapped.", "{T}: Put a charge counter on this artifact. Add X mana of any one color, where X is the number of charge counters on this artifact."], |d, _| {
            d.enters_tapped = true;
            let add = mana(N::Source(Stat::KindCounters), Mana::OneColor);
            activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1), add]);
        }),
        // ---- Spells ----
        "Borrowing 100,000 Arrows" => s(&["Draw a card for each tapped creature target opponent controls."], |d, _| {
            let tapped = What { tapped: true, ..What::CREATURE };
            spell(d, vec![OPPONENT], vec![run(N::Permanents(W::Slot(0), tapped), Do::Draw(W::You))]);
        }),
        "Congregate" => s(&["Target player gains 2 life for each creature on the battlefield."], |d, _| {
            const ALL: N = N::Permanents(W::Everyone, What::CREATURE);
            spell(d, vec![Filter::PLAYER], vec![run(N::Times(2, &ALL), Do::GainLife(W::Slot(0)))]);
        }),
        "Golden Ratio" => s(&["Draw a card for each different power among creatures you control."], |d, _| {
            spell(d, vec![], vec![run(N::Distinct(Stat::Power, W::You, What::CREATURE), Do::Draw(W::You))]);
        }),
        "Rush of Knowledge" => s(&["Draw cards equal to the greatest mana value among permanents you control."], |d, _| {
            spell(d, vec![], vec![run(N::Greatest(Stat::ManaValue, W::You, What::ANY), Do::Draw(W::You))]);
        }),
        "Traverse Eternity" => s(&["Draw cards equal to the greatest mana value among historic permanents you control."], |d, _| {
            let historic = What { historic: true, ..What::ANY };
            spell(d, vec![], vec![run(N::Greatest(Stat::ManaValue, W::You, historic), Do::Draw(W::You))]);
        }),
        "Crash the Party" => s(&["Create a tapped 4/4 green Rhino Warrior creature token for each tapped creature you control."], |d, t| {
            let rhinos = Do::TokensTapped { def: t.grown("rhino_warrior_4_4_green") };
            spell(d, vec![], vec![run(N::Permanents(W::You, What { tapped: true, ..What::CREATURE }), rhinos)]);
        }),
        "Deploy to the Front" => s(&["Create X 1/1 white Soldier creature tokens, where X is the number of creatures on the battlefield."], |d, t| {
            spell(d, vec![], vec![tokens(N::Permanents(W::Everyone, What::CREATURE), t.soldier)]);
        }),
        "Villainous Wrath" => s(&["Target opponent loses life equal to the number of creatures they control. Then destroy all creatures."], |d, _| {
            spell(d, vec![OPPONENT], vec![
                run(N::Permanents(W::Slot(0), What::CREATURE), Do::LoseLife(W::Slot(0))),
                a(W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE))),
            ]);
        }),
        "Kaya's Wrath" => s(&["Destroy all creatures. You gain life equal to the number of creatures you controlled that were destroyed this way."], |d, _| {
            spell(d, vec![], vec![
                a(W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE))),
                run(N::ThisWay(W::You, What::ANY), Do::GainLife(W::You)),
            ]);
        }),
        "Deadly Embrace" => s(&["Destroy target creature an opponent controls. Then draw a card for each creature that died this turn."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            spell(d, vec![OPP_CREATURE], vec![Effect::Destroy(0), run(N::CreaturesDied(W::Everyone, false), Do::Draw(W::You))]);
        }),
        "Battle of Wolf 359" => s(&["All nonartifact creatures get -X/-X until end of turn, where X is the number of artifact creatures you control."], |d, _| {
            let others = On::Each(W::Everyone, What { nonartifact: true, ..What::CREATURE });
            let x = N::Permanents(W::You, What { artifact_creature: true, ..What::ANY });
            spell(d, vec![], vec![pump(x, others, -1, -1)]);
        }),
        "Parting Thoughts" => s(&["Destroy target creature. You draw X cards and you lose X life, where X is the number of counters on that creature."], |d, _| {
            let mut fx = vec![keep(N::Slot(0, Stat::AnyCounters)), Effect::Destroy(0)];
            fx.extend([run(N::Kept, Do::Draw(W::You)), run(N::Kept, Do::LoseLife(W::You))]);
            spell(d, vec![CREATURE], fx);
        }),
        "Tendrils of Corruption" => s(&["Tendrils of Corruption deals X damage to target creature and you gain X life, where X is the number of Swamps you control."], |d, _| spell(d, vec![CREATURE], swamps())),
        "Consuming Corruption" => s(&["Consuming Corruption deals X damage to target creature or planeswalker and you gain X life, where X is the number of Swamps you control."], |d, _| spell(d, vec![CREATURE_OR_PLANESWALKER], swamps())),
        "Road Rage" => s(&["Road Rage deals X damage to target creature or planeswalker, where X is 2 plus the number of Mounts and Vehicles you control."], |d, _| {
            const X: N = N::Sum(&[N::Fixed(2), N::Permanents(W::You, What::sub(&["Mount", "Vehicle"]))]);
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![run(X, Do::Damage(To::Slot(0)))]);
        }),
        "Slash of Light" => s(&["Slash of Light deals damage equal to the number of creatures you control plus the number of Equipment you control to target creature."], |d, _| {
            const X: N = N::Sum(&[YOUR_CREATURES, N::Permanents(W::You, What::sub(&["Equipment"]))]);
            spell(d, vec![CREATURE], vec![run(X, Do::Damage(To::Slot(0)))]);
        }),
        "Camaraderie" => s(&["You gain X life and draw X cards, where X is the number of creatures you control. Creatures you control get +1/+1 until end of turn."], |d, _| {
            spell(d, vec![], vec![
                keep(YOUR_CREATURES),
                run(N::Kept, Do::GainLife(W::You)),
                run(N::Kept, Do::Draw(W::You)),
                pump(ONE, On::Each(W::You, What::CREATURE), 1, 1),
            ]);
        }),
        "Become the Avalanche" => s(&["Draw a card for each creature you control with power 4 or greater. Then creatures you control get +X/+X until end of turn, where X is the number of cards in your hand."], |d, _| {
            let big = What { min_power: Some(4), ..What::CREATURE };
            spell(d, vec![], vec![
                run(N::Permanents(W::You, big), Do::Draw(W::You)),
                pump(N::Hand(W::You), On::Each(W::You, What::CREATURE), 1, 1),
            ]);
        }),
        "Ruinous Intrusion" => s(&["Exile target artifact or enchantment. Put X +1/+1 counters on target creature you control, where X is the mana value of the permanent exiled this way."], |d, _| {
            spell(d, vec![ART_ENCH, YOUR_CREATURE], vec![
                keep(N::Slot(0, Stat::ManaValue)),
                a(W3cAEffect::Exile(On::Slot(0))),
                run(N::Kept, Do::Counters(On::Slot(1))),
            ]);
        }),
        "Ancestral Anger" => s(&["Target creature gains trample and gets +X/+0 until end of turn, where X is 1 plus the number of cards named Ancestral Anger in your graveyard.", "Draw a card."], |d, _| {
            const X: N = N::Sum(&[ONE, N::Cards(W::You, What { named: Some("Ancestral Anger"), ..What::ANY })]);
            spell(d, vec![CREATURE], vec![
                a(W3cAEffect::Grant(On::Slot(0), Keywords::TRAMPLE)),
                pump(X, On::Slot(0), 1, 0),
                draw(1),
            ]);
        }),
        "Space-Time Anomaly" => s(&["Target player mills cards equal to your life total."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![run(N::LifeTotal(W::You), Do::Mill(W::Slot(0)))]);
        }),
        // ---- Batch 6 ----
        "Glister Bairn" => s(&["Vivid — At the beginning of combat on your turn, another target creature you control gets +X/+X until end of turn, where X is the number of colors among permanents you control."], |d, _| {
            let other = Filter { other: true, ..YOUR_CREATURE };
            on(d, BEGIN, vec![other], vec![pump(N::ColorsAmong(W::You, What::ANY), On::Slot(0), 1, 1)]);
        }),
        "Collision Course" => s(&["Choose one —", "• Collision Course deals X damage to target creature, where X is the number of permanents you control that are creatures and/or Vehicles.", "• Destroy target artifact."], |d, _| {
            // Creatures and/or Vehicles: a Vehicle that is a creature counts once.
            const X: N = N::Sum(&[
                YOUR_CREATURES,
                N::Permanents(W::You, What { noncreature: true, ..What::sub(&["Vehicle"]) }),
            ]);
            modes(d, vec![
                Ability::new(vec![CREATURE], vec![run(X, Do::Damage(To::Slot(0)))]),
                Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
            ]);
        }),
        "Savanti Romero, Time's Exile" => s(&["At the beginning of combat on your turn, put a +1/+1 counter on Savanti Romero. Then you draw X cards and lose X life, where X is the number of counters on Savanti Romero."], |d, _| {
            let mut fx = vec![Effect::CountersSelf { n: 1 }];
            fx.extend(draw_and_lose(N::Source(Stat::AnyCounters)));
            on(d, BEGIN, vec![], fx);
        }),
        "Jirina Kudro" => s(&["When Jirina Kudro enters, create a 1/1 white Human Soldier creature token for each time you've cast a commander from the command zone this game.", "Other Humans you control get +2/+0."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(N::CommanderCasts(W::You), t.human_soldier)]);
            per(d, Scope::OtherYourSubtype("Human"), 2, 0, ONE);
        }),
        "Cloud of Darkness" => s(&["Particle Beam — When Cloud of Darkness enters, target creature an opponent controls gets -X/-X until end of turn, where X is the number of permanent cards in your graveyard."], |d, _| {
            let shrink = pump(N::Cards(W::You, PERMANENTS), On::Slot(0), -1, -1);
            on(d, When::Enters, vec![OPP_CREATURE], vec![shrink]);
        }),
        "Gul Dukat, Colonial Prefect" => s(&["At the beginning of each end step, each opponent loses life equal to the life that player lost this turn. You gain life equal to the life lost this way."], |d, _| {
            on(d, When::EndStep { your_turn_only: false }, vec![], vec![
                keep(N::LifeLost(W::Opponents)),
                run(N::LifeLost(W::Each), Do::LoseLife(W::Opponents)),
                run(N::Kept, Do::GainLife(W::You)),
            ]);
        }),
        "Borrowed Knowledge" => s(&["Choose one —", "• Discard your hand, then draw cards equal to the number of cards in target opponent's hand.", "• Discard your hand, then draw cards equal to the number of cards discarded this way."], |d, _| {
            let redraw = vec![keep(N::Hand(W::You)), Effect::YouDiscardHand, run(N::Kept, Do::Draw(W::You))];
            let match_theirs = vec![Effect::YouDiscardHand, run(N::Hand(W::Slot(0)), Do::Draw(W::You))];
            modes(d, vec![Ability::new(vec![OPPONENT], match_theirs), Ability::new(vec![], redraw)]);
        }),
        "Monoist Circuit-Feeder" => s(&["When this creature enters, until end of turn, target creature you control gets +X/+0 and target creature an opponent controls gets -0/-X, where X is the number of artifacts you control."], |d, _| {
            on(d, When::Enters, vec![YOUR_CREATURE, OPP_CREATURE], vec![
                keep(N::Permanents(W::You, What::ARTIFACT)),
                pump(N::Kept, On::Slot(0), 1, 0),
                pump(N::Kept, On::Slot(1), 0, -1),
            ]);
        }),
        "Volcanic Vision" => s(&["Return target instant or sorcery card from your graveyard to your hand. Volcanic Vision deals damage equal to that card's mana value to each creature your opponents control. Exile Volcanic Vision."], |d, _| {
            let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
            let theirs = To::Objects(On::Each(W::Opponents, What::CREATURE));
            spell(d, vec![card], vec![
                keep(N::Slot(0, Stat::ManaValue)),
                Effect::Bounce(0),
                run(N::Kept, Do::Damage(theirs)),
                Effect::ExileSourceSpell,
            ]);
        }),
        "Necromancer's Covenant" => s(&["When this enchantment enters, exile all creature cards from target player's graveyard, then create a 2/2 black Zombie creature token for each card exiled this way.", "Zombies you control have lifelink."], |d, t| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![
                a(W3cAEffect::ExileCards(W::Slot(0), What::CREATURE)),
                tokens(N::ThisWay(W::Everyone, What::ANY), t.zombie),
            ]);
            static_on(d, Scope::OtherYourSubtype("Zombie"), false, Keywords::LIFELINK);
        }),
        "Haunt the Network" => s(&["Choose target opponent. Create two 1/1 colorless Thopter artifact creature tokens with flying. Then the chosen player loses X life and you gain X life, where X is the number of artifacts you control."], |d, t| {
            let mut fx = vec![tokens(N::Fixed(2), t.thopter), keep(N::Permanents(W::You, What::ARTIFACT))];
            fx.extend([run(N::Kept, Do::LoseLife(W::Slot(0))), run(N::Kept, Do::GainLife(W::You))]);
            spell(d, vec![OPPONENT], fx);
        }),
        "Carrion Grub" => s(&["This creature gets +X/+0, where X is the greatest power among creature cards in your graveyard.", "When this creature enters, mill four cards."], |d, _| {
            per(d, Scope::This, 1, 0, N::GreatestCard(Stat::Power, W::You, What::CREATURE));
            on(d, When::Enters, vec![], vec![run(N::Fixed(4), Do::Mill(W::You))]);
        }),
        "Sally Pride, Lioness Leader" => s(&["When Sally Pride enters, create X 2/2 red Mutant creature tokens, where X is the number of nontoken creatures you control.", "Whenever Sally Pride attacks, put a +1/+1 counter on each creature you control."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(N::Permanents(W::You, TOKENS_ARE_NOT_CARDS), t.grown("mutant"))]);
            on(d, When::Attacks, vec![], vec![run(ONE, Do::Counters(On::Each(W::You, What::CREATURE)))]);
        }),
        "Evangel of Heliod" => s(&["When this creature enters, create a number of 1/1 white Soldier creature tokens equal to your devotion to white."], |d, t| {
            on(d, When::Enters, vec![], vec![tokens(N::Devotion([true, false, false, false, false]), t.soldier)]);
        }),
        "Boon of the Spirit Realm" => s(&["Constellation — Whenever this enchantment or another enchantment you control enters, put a blessing counter on this enchantment.", "Creatures you control get +1/+1 for each blessing counter on this enchantment."], |d, _| {
            on(d, When::EnchantmentYouControlEnters, vec![], vec![Effect::KindCounterSelf(1)]);
            per(d, Scope::YourCreatures, 1, 1, N::Source(Stat::KindCounters));
        }),
        "Faerie Bladecrafter" => s(&["Whenever one or more Faeries you control deal combat damage to a player, put a +1/+1 counter on this creature.", "When this creature dies, each opponent loses X life and you gain X life, where X is its power."], |d, _| {
            on(d, When::YourSubtypeDealCombatDamageToPlayer("Faerie"), vec![], vec![Effect::CountersSelf { n: 1 }]);
            on(d, When::Dies, vec![], drain(N::Source(Stat::Power)));
        }),
        "Willowdusk, Essence Seer" => s(&["{1}, {T}: Choose another target creature. Put a number of +1/+1 counters on it equal to the amount of life you gained this turn or the amount of life you lost this turn, whichever is greater. Activate only as a sorcery."], |d, _| {
            const X: N = N::Max(&[N::LifeGained(W::You), N::LifeLost(W::You)]);
            let other = Filter { other: true, ..CREATURE };
            let n = activated(d, "{1}", true, vec![other], vec![run(X, Do::Counters(On::Slot(0)))]);
            d.activated[n].sorcery = true;
        }),
        "Graveblade Marauder" => s(&["Whenever this creature deals combat damage to a player, that player loses life equal to the number of creature cards in your graveyard."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(CREATURES_IN_YARD, Do::LoseLife(W::About))]);
        }),
        "Ooze Patrol" => s(&["When this creature enters, mill two cards, then put a +1/+1 counter on this creature for each artifact and/or creature card in your graveyard."], |d, _| {
            let cards = N::Cards(W::You, What { artifact: true, ..What::CREATURE });
            on(d, When::Enters, vec![], vec![run(N::Fixed(2), Do::Mill(W::You)), run(cards, Do::Counters(On::Source))]);
        }),
        "Sickbay" => s(&["Whenever a creature you control enters, you gain 1 life.", "At the beginning of combat on your turn, put X +1/+1 counters on target creature you control, where X is one plus the amount of life you gained this turn."], |d, _| {
            const X: N = N::Sum(&[ONE, N::LifeGained(W::You)]);
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            on(d, BEGIN, vec![YOUR_CREATURE], vec![run(X, Do::Counters(On::Slot(0)))]);
        }),
        "Bone Devourer" => s(&["This creature enters with a number of +1/+1 counters on it equal to the number of creatures that died this turn.", "When this creature dies, you draw X cards and you lose X life, where X is the number of +1/+1 counters on it."], |d, _| {
            d.subsystems.w3c_a.counts_deaths = true;
            d.subsystems.w3c_a.enters_counters = Some(N::CreaturesDied(W::Everyone, false));
            on(d, When::Dies, vec![], draw_and_lose(N::Source(Stat::PlusCounters)));
        }),
        "Pummeler for Hire" => s(&["Ward {2}", "When this creature enters, you gain X life, where X is the greatest power among Giants you control."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            let giants = N::Greatest(Stat::Power, W::You, What::sub(&["Giant"]));
            on(d, When::Enters, vec![], vec![run(giants, Do::GainLife(W::You))]);
        }),
        "Gloom Ripper" => s(&["When this creature enters, target creature you control gets +X/+0 until end of turn and up to one target creature an opponent controls gets -0/-X until end of turn, where X is the number of Elves you control plus the number of Elf cards in your graveyard."], |d, _| {
            const ELVES: N = N::Sum(&[
                N::Permanents(W::You, What::sub(&["Elf"])),
                N::Cards(W::You, What::sub(&["Elf"])),
            ]);
            let fx = vec![keep(ELVES), pump(N::Kept, On::Slot(0), 1, 0), pump(N::Kept, On::Slot(1), 0, -1)];
            let mut ability = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], fx);
            ability.min_targets = Some(1);
            d.triggers.push(Trigger { when: When::Enters, ability });
        }),
        "Dark Salvation" => s(&["Target player creates X 2/2 black Zombie creature tokens, then up to one target creature gets -1/-1 until end of turn for each Zombie that player controls."], |d, t| {
            let zombies = run(N::X, Do::Tokens { who: W::Slot(0), def: t.zombie });
            let shrink = pump(N::Permanents(W::Slot(0), What::sub(&["Zombie"])), On::Slot(1), -1, -1);
            let mut ability = Ability::new(vec![Filter::PLAYER, CREATURE], vec![zombies, shrink]);
            ability.min_targets = Some(1);
            d.spell = Some(ability);
        }),
        "Threefold Thunderhulk" => s(&["This creature enters with three +1/+1 counters on it.", "Whenever this creature enters or attacks, create a number of 1/1 colorless Gnome artifact creature tokens equal to its power.", "{2}, Sacrifice another artifact: Put a +1/+1 counter on this creature."], |d, t| {
            d.enters_counters = Some((3, Condition::Always));
            for when in [When::Enters, When::Attacks] {
                on(d, when, vec![], vec![tokens(N::Source(Stat::Power), t.gnome)]);
            }
            let n = activated(d, "{2}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_artifact = true;
            d.activated[n].sacrifice_another = true;
        }),
        "Rhys the Exiled" => s(&["Whenever Rhys attacks, you gain 1 life for each Elf you control.", "{B}, Sacrifice an Elf: Regenerate Rhys."], |d, _| {
            on(d, When::Attacks, vec![], vec![run(N::Permanents(W::You, What::sub(&["Elf"])), Do::GainLife(W::You))]);
            let n = activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
            d.activated[n].sacrifice_subtype = Some("Elf");
        }),
        "Planet Killer" => s(&["This creature attacks each combat if able.", "Whenever this creature deals combat damage to a player, put a +1/+1 counter on it for each land that player controls."], |d, _| {
            d.must_attack = true;
            let counters = run(N::Permanents(W::About, What::LAND), Do::Counters(On::Source));
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![counters]);
        }),
        "The Traveler" => s(&["Strange new worlds — The Traveler's power is equal to the number of differently named lands you control."], |d, _| {
            d.subsystems.w3c_a.cda = Some((Some(N::DistinctNames(W::You, What::LAND)), None));
        }),
        "All-Fates Scroll" => s(&["{T}: Add one mana of any color.", "{7}, {T}, Sacrifice this artifact: Draw X cards, where X is the number of differently named lands you control."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            let n = activated(d, "{7}", true, vec![], vec![run(N::DistinctNames(W::You, What::LAND), Do::Draw(W::You))]);
            d.activated[n].sacrifice_self = true;
        }),
        "Pah-Wraith" => s(&["Strange new worlds — Whenever this creature attacks, creatures you control get +X/+0 until end of turn, where X is the number of differently named lands you control."], |d, _| {
            let yours = On::Each(W::You, What::CREATURE);
            on(d, When::Attacks, vec![], vec![pump(N::DistinctNames(W::You, What::LAND), yours, 1, 0)]);
        }),
        "Christine Chapel, Combat Medic" => s(&["Strange new worlds — When Christine Chapel enters, you gain life equal to the number of differently named lands you control.", "Whenever you gain life, put two +1/+1 counters on Christine Chapel."], |d, _| {
            on(d, When::Enters, vec![], vec![run(N::DistinctNames(W::You, What::LAND), Do::GainLife(W::You))]);
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 2 }]);
        }),
        _ => None,
    }
}

pub const W3_C_A_SCRIPTED: &[&str] = &[
    "Empyrial Plate",
    "Borderland Behemoth",
    "High Sentinels of Arashin",
    "Clamavus",
    "Knight of New Alara",
    "Kyler, Sigardian Emissary",
    "Uurg, Spawn of Turg",
    "Syr Elenora, the Discerning",
    "Abomination of Llanowar",
    "Splinterfright",
    "Daxos, Blessed by the Sun",
    "Crackling Drake",
    "Inferno Project",
    "Ascendant Acolyte",
    "Gorma, the Gullet",
    "Moldgraf Millipede",
    "Siegfried, Famed Swordsman",
    "General Leo Cristophe",
    "Shimmercreep",
    "Scourge of Fleets",
    "Armorcraft Judge",
    "Thundercloud Shaman",
    "Lotleth Giant",
    "Malakir Blood-Priest",
    "Malanthrope",
    "Grey Host Reinforcements",
    "Caller of the Claw",
    "Ob Nixilis, the Ascended",
    "Aetherwind Basker",
    "Dusk Urchins",
    "Commissar Severina Raine",
    "Blossoming Bogbeast",
    "Wyleth, Soul of Steel",
    "Arabella, Abandoned Doll",
    "Terra Ravager",
    "Thundering Raiju",
    "Korok, Liberated Rage",
    "Kurn, Son of Mogh",
    "Orcish Siegemaster",
    "Defiling Daemogoth",
    "Kemba, Kha Regent",
    "Wolfcaller's Howl",
    "Priest of the Blessed Graf",
    "Oath of Jace",
    "Heidegger, Shinra Executive",
    "War Machine, Legacy of Iron",
    "Brambleguard Captain",
    "Erratic Cyclops",
    "Kresh the Bloodbraided",
    "Ondu Cleric",
    "Sea Gate Loremaster",
    "Blight Pile",
    "Bosh, Iron Golem",
    "Bighorner Rancher",
    "Falkenrath Exterminator",
    "Heroes' Bane",
    "Pia, Determined Rebuilder",
    "Cloudpost",
    "Mana Geyser",
    "Battle Hymn",
    "One with the Machine",
    "Deluge of Doom",
    "Elemental Spectacle",
    "Crypt Incursion",
    "Grim Flowering",
    "Momentous Fall",
    "Access Denied",
    "Spell Swindle",
    "Electrosiphon",
    "Mass Appeal",
    "Soul's Majesty",
    "Incite Rebellion",
    "Fall of the Hammer",
    "Massive Raid",
    "Ground Assault",
    "Fists of Flame",
    "Curious Herd",
    "Flame On!",
    "Ugin's Insight",
    "Body Count",
    "Recurring Insight",
    "Spectral Deluge",
    "Commander's Insight",
    "Terisiare's Devastation",
    "Nova Flame",
    "Endless Ranks of the Dead",
    "Diregraf Colossus",
    "Olivia's Wrath",
    "Within Range",
    "Keep Watch",
    "Goblin Piledriver",
    "Walking Archive",
    "Aerith Gainsborough",
    "Dancing from Dark to Dawn",
    "Mercadia's Downfall",
    "Crowded Crypt",
    "Volcanic Torrent",
    "Lock and Load",
    "Pyretic Charge",
    "Gempalm Incinerator",
    "Descent into Avernus",
    "Syphon Soul",
    "Creeping Bloodsucker",
    "Glittering Stockpile",
    "Tromell, Seymour's Butler",
    "Karn, Gilded Guardian",
    "Goblin Razerunners",
    "Haldir, Lórien Lieutenant",
    "Lena, Selfless Champion",
    "Improvised Arsenal",
    "Deadly Tempest",
    "The Swarmlord",
    "Noxious Gearhulk",
    "Spoils of Blood",
    "Flaming Tyrannosaurus",
    "Syphon Mind",
    "Vault 12: The Necropolis",
    "Thraben Charm",
    "Tempest Djinn",
    "Wight of Precinct Six",
    "The Last Ride",
    "Emissary Escort",
    "Commander's Insignia",
    "Seven Dwarves",
    "Xande, Dark Mage",
    "Academy Instructor",
    "Collective Drone",
    "Wilderness Elemental",
    "Drove of Elves",
    "Kraven, Proud Predator",
    "Soulless One",
    "Rubblehulk",
    "Luxknight Breacher",
    "Sautekh Immortal",
    "Marketback Walker",
    "Aven Gagglemaster",
    "Earthshaker Dreadmaw",
    "Shaman of the Pack",
    "Voice of Many",
    "Luminollusk",
    "Liliana's Standard Bearer",
    "Whiptongue Hydra",
    "Razor Hippogriff",
    "Sister Hospitaller",
    "Explosive Prodigy",
    "Prophet of the Scarab",
    "Memnarch, the Warden",
    "Inspired Sphinx",
    "Rampaging Brontodon",
    "Eagle of the Great Shelf",
    "Spider-Mobile",
    "Firebird, Blazing Ranger",
    "Wild Beastmaster",
    "Captain America, Wings of Freedom",
    "Barret Wallace",
    "Ancestor Dragon",
    "Diviner Spirit",
    "Cradle of Vitality",
    "Hope Estheim",
    "Priest of the Crossing",
    "Corpse Augur",
    "Bloodtracker",
    "Gempalm Polluter",
    "Shepherd of Rot",
    "Immaculate Magistrate",
    "Timberwatch Elf",
    "Insight Engine",
    "Gran Pulse Ochu",
    "Hoard-Smelter Dragon",
    "Hellkite Igniter",
    "Chameleon Colossus",
    "Mercurial Chemister",
    "Empowered Autogenerator",
    "Borrowing 100,000 Arrows",
    "Congregate",
    "Golden Ratio",
    "Rush of Knowledge",
    "Traverse Eternity",
    "Crash the Party",
    "Deploy to the Front",
    "Villainous Wrath",
    "Kaya's Wrath",
    "Deadly Embrace",
    "Battle of Wolf 359",
    "Parting Thoughts",
    "Tendrils of Corruption",
    "Consuming Corruption",
    "Road Rage",
    "Slash of Light",
    "Camaraderie",
    "Become the Avalanche",
    "Ruinous Intrusion",
    "Ancestral Anger",
    "Space-Time Anomaly",
    "Glister Bairn",
    "Collision Course",
    "Savanti Romero, Time's Exile",
    "Jirina Kudro",
    "Cloud of Darkness",
    "Gul Dukat, Colonial Prefect",
    "Borrowed Knowledge",
    "Monoist Circuit-Feeder",
    "Volcanic Vision",
    "Necromancer's Covenant",
    "Haunt the Network",
    "Carrion Grub",
    "Sally Pride, Lioness Leader",
    "Evangel of Heliod",
    "Boon of the Spirit Realm",
    "Faerie Bladecrafter",
    "Willowdusk, Essence Seer",
    "Graveblade Marauder",
    "Ooze Patrol",
    "Sickbay",
    "Bone Devourer",
    "Pummeler for Hire",
    "Gloom Ripper",
    "Dark Salvation",
    "Threefold Thunderhulk",
    "Rhys the Exiled",
    "Planet Killer",
    "The Traveler",
    "All-Fates Scroll",
    "Pah-Wraith",
    "Christine Chapel, Combat Medic",
];
