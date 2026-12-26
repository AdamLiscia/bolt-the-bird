//! Cards push 5, core lane cnt1: the cards its counts unlock (bolt-core game/w5c_cnt1.rs), with the
//! count users that already exist (lane A's `Run`, meta5's branches, look-at-top and "if" checks,
//! std1's tokens with counters, lane small's count conditions): federation, parley, differently
//! named lands, a cast spell's X, the most cards in hand or drawn, mana spent, discarded card
//! types. Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_cnt1.rs
//! (cards) and tests/w5_core_cnt1.rs (the pieces).
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    W5cCnt1Count as C, W5cCnt1Effect, W5cCnt1If, W5cMeta5Cond, W5cMeta5Effect, W5cMeta5If, W5cMeta5Reveal,
    W5cMeta5Target, W5cSmallCond, W5cStd1Count, W5cStd1Effect,
};

/// Federation: the creature types among non-Borg creatures you control.
const FEDERATION: N = N::W5cCnt1(C::Federation);

/// "The number of differently named lands you control."
const NAMED_LANDS: N = N::DistinctNames(W::You, What::LAND);

/// Converge: the colors of mana spent to cast this spell (or this permanent).
const CONVERGE: N = N::W5cStd1(W5cStd1Count::ConvergeSource);

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn leak<T>(x: T) -> &'static T {
    Box::leak(Box::new(x))
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn keep(n: N) -> Effect {
    W3cAEffect::Keep(n).effect()
}

fn lane(e: W5cCnt1Effect) -> Effect {
    Effect::LaneW5cCnt1(e)
}

/// "If `cond`, `then`. Otherwise, `otherwise`." (meta5's branch).
fn branch(cond: W5cMeta5Cond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW5cMeta5(W5cMeta5Effect::If {
        cond: leak(cond),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "Look at the top X cards of your library. Put one of them into your hand and the rest on the
/// bottom of your library in a random order." (or `rest` for the others).
fn look_top(count: N, rest: LookRest) -> Effect {
    Effect::LaneW5cMeta5(W5cMeta5Effect::LookAtTop {
        count: leak(count),
        pick: Pick::Any,
        to: LookTo::Hand,
        rest,
    })
}

/// An intervening "if": the count is at least `n`.
fn at_least(count: N, n: i32) -> Condition {
    Condition::W5cMeta5(W5cMeta5If::CountAtLeast(leak(count), n))
}

/// "Create `n` [token]s. Put X +1/+1 counters on each of them", X `count` as it resolves.
fn tokens_with_counters(def: usize, n: u8, count: N) -> Effect {
    Effect::LaneW5cStd1(W5cStd1Effect::TokensWithCounters {
        def,
        n,
        count: leak(count),
    })
}

/// "Whenever you cast a spell with {X} in its mana cost" (the spell in `extra`; with
/// `W5cCnt1Ext::cast_x`, its X in the trigger's own X).
fn cast_x_spell(d: &mut CardDef) -> When {
    d.lp_pb.w5c_cnt1.cast_x = true;
    When::W3cC(W3cWhen::YouCast(W3cCast {
        has_x: true,
        ..W3cCast::of(W3cKind::Any)
    }))
}

/// A `Scope::This` static: +`power`/+`toughness` for each `count`.
fn scaled_static(d: &mut CardDef, scope: Scope, count: N, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.scale, s.power, s.toughness) = (Some(count.scale()), power, toughness);
}

/// Foretell (CR 702.143), as lane D1's: "During your turn, you may pay {2} and exile this card from
/// your hand face down. Cast it on a later turn for its foretell cost."
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "Look at the top `n` cards of your library. You may reveal a legendary creature card from among
/// them and put it into your hand. Put the rest on the bottom of your library in a random order."
fn look_legendary(n: Option<u8>) -> Effect {
    let (pick, to, rest) = (
        Pick::W5cCnt1LegendaryCreature,
        LookTo::Hand,
        LookRest::BottomRandom,
    );
    match n {
        Some(n) => Effect::LookAtTop {
            n,
            pick,
            chosen_to: to,
            rest_to: rest,
        },
        None => Effect::LaneW5cMeta5(W5cMeta5Effect::LookAtTop {
            count: leak(N::X),
            pick,
            to,
            rest,
        }),
    }
}

/// "Legendary creatures you control."
const LEGENDARY_CREATURES: N = N::Permanents(
    W::You,
    What {
        creature: true,
        legendary: true,
        ..What::ANY
    },
);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- federation ----
        // "Three or more cards this way": the cards really drawn (an empty library draws fewer),
        // as the difference in cards drawn this turn before and after.
        "Sarek, Federation Ambassador" => s(
            &["Federation — At the beginning of combat on your turn, draw a card for every five creature types among non-Borg creatures you control. If you draw three or more cards this way, put two +1/+1 counters on each creature you control."],
            |d, _| {
                let drawn = N::Drawn(W::You);
                let draws = N::W5cMeta5(bolt_core::W5cMeta5Count::PerEvery(5, leak(FEDERATION)));
                let counters = run(N::Fixed(2), Do::Counters(On::Each(W::You, What::CREATURE)));
                let three = W5cMeta5Cond::CountAtLeast(leak(N::Minus(leak(drawn), leak(N::Kept))), 3);
                let effects = vec![keep(drawn), run(draws, Do::Draw(W::You)), branch(three, vec![counters], vec![])];
                on(d, When::BeginCombatYourTurn, vec![], effects);
            },
        ),
        "Hoshi Sato, Exolinguist" => s(
            &["Federation — When Hoshi Sato enters, look at the top X cards of your library, where X is the number of creature types among non-Borg creatures you control. Put one of them into your hand and the rest on the bottom of your library in a random order."],
            |d, _| on(d, When::Enters, vec![], vec![look_top(FEDERATION, LookRest::W5cMeta5BottomRandomTakeOne)]),
        ),
        "Saavik, Stoic Student" => s(
            &["Federation — When Saavik enters, she deals X damage to target attacking or blocking creature an opponent controls, where X is the number of creature types among non-Borg creatures you control."],
            |d, _| {
                let target = Filter { lpo_attacking_or_blocking: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![target], vec![run(FEDERATION, Do::Damage(To::Slot(0)))]);
            },
        ),
        // ---- differently named lands ----
        "Seven of Nine, Unassimilated" => s(
            &[
                "At the beginning of your first main phase, draw a card. Then discard a card unless you control five or more differently named lands.",
                "{6}{U}: Seven of Nine's base power and toughness become 7/9. Activate only if you control seven or more differently named lands.",
            ],
            |d, _| {
                let five = W5cMeta5Cond::CountAtLeast(leak(NAMED_LANDS), 5);
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![draw(1), branch(five, vec![], vec![discard(1)])]);
                let n = activated(d, "{6}{U}", false, vec![], vec![lane(W5cCnt1Effect::BasePtSelfForGood(7, 9))]);
                d.activated[n].lpa_only_if = Some(at_least(NAMED_LANDS, 7));
            },
        ),
        "Branching Timeline" => s(
            &["Strange new worlds — Reveal the top X cards of your library, where X is the number of differently named lands you control. Put all permanent cards revealed this way onto the battlefield tapped and the rest on the bottom of your library in a random order."],
            |d, _| spell(d, vec![], vec![lane(W5cCnt1Effect::RevealTopPermanentsTapped(leak(NAMED_LANDS)))]),
        ),
        // ---- counters, mana values ----
        // The counters as it resolves; as it last existed if it's gone (lane A's `Source`).
        "Necroplasm" => s(
            &[
                "At the beginning of your upkeep, put a +1/+1 counter on this creature.",
                "At the beginning of your end step, destroy each creature with mana value equal to the number of +1/+1 counters on this creature.",
                "Dredge 2",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let mv = leak(N::Source(Stat::PlusCounters));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![lane(W5cCnt1Effect::DestroyCreaturesMvEquals(mv))]);
                d.zones.lpg_dredge = 2;
            },
        ),
        // ---- parley ----
        // Both counts are taken before anyone draws: the revealed cards are the top cards then.
        "Phabine, Boss's Confidant" => s(
            &[
                "Creature tokens you control have haste.",
                "Parley — At the beginning of combat on your turn, each player reveals the top card of their library. For each land card revealed this way, you create a 1/1 green and white Citizen creature token. Then creatures you control get +1/+1 until end of turn for each nonland card revealed this way. Then each player draws a card.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::HASTE);
                let lands = N::W5cCnt1(C::TopOfLibraries { land: true });
                let nonlands = N::W5cCnt1(C::TopOfLibraries { land: false });
                let pump = Do::Pump { on: On::Each(W::You, What::CREATURE), power: 1, toughness: 1 };
                let effects = vec![
                    keep(nonlands),
                    run(lands, Do::Tokens { who: W::You, def: t.citizen }),
                    run(N::Kept, pump),
                    run(N::Fixed(1), Do::Draw(W::Everyone)),
                ];
                on(d, When::BeginCombatYourTurn, vec![], effects);
            },
        ),
        "Ambassador K'Ehleyr" => s(
            &["Parley — At the beginning of combat on your turn, each player reveals the top card of their library, then draws a card. For each nonland card revealed this way, put a +1/+1 counter on Ambassador K'Ehleyr."],
            |d, _| {
                let nonlands = N::W5cCnt1(C::TopOfLibraries { land: false });
                let effects = vec![
                    keep(nonlands),
                    run(N::Fixed(1), Do::Draw(W::Everyone)),
                    run(N::Kept, Do::Counters(On::Source)),
                ];
                on(d, When::BeginCombatYourTurn, vec![], effects);
            },
        ),
        // ---- a cast spell's X ----
        "Zaxara, the Exemplary" => s(
            &[
                "{T}: Add two mana of any one color.",
                "Whenever you cast a spell with {X} in its mana cost, create a 0/0 green Hydra creature token, then put X +1/+1 counters on it.",
            ],
            |d, t| {
                // As Gilded Lotus: two of any one color.
                d.mana = Some(ManaSource { colors: [true; 5], colorless: false });
                d.mana_amount = 2;
                let when = cast_x_spell(d);
                on(d, when, vec![], vec![tokens_with_counters(t.hydra_x, 1, N::X)]);
            },
        ),
        "Geometer's Arthropod" => s(
            &["Whenever you cast a spell with {X} in its mana cost, look at the top X cards of your library. Put one of them into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                let when = cast_x_spell(d);
                on(d, when, vec![], vec![look_top(N::X, LookRest::W5cMeta5BottomRandomTakeOne)]);
            },
        ),
        // The spell's (or copy's) mana value, X included while it's on the stack.
        "Deekah, Fractal Theorist" => s(
            &[
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is that spell's mana value.",
                "{3}{U}: Target creature token can't be blocked this turn.",
            ],
            |d, t| {
                let fractal = t.grown("fractal");
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![tokens_with_counters(fractal, 1, N::Extra(Stat::ManaValue))]);
                let token = Filter { tokens_only: true, ..CREATURE };
                activated(d, "{3}{U}", false, vec![token], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // ---- the Nth resolution ----
        "Rumor Gatherer" => s(
            &["Alliance — Whenever another creature you control enters, scry 1. If this is the second time this ability has resolved this turn, draw a card instead."],
            |d, _| {
                let nth = W5cCnt1Effect::NthElse {
                    key: 0,
                    nth: 2,
                    then: vec![draw(1)].leak(),
                    otherwise: vec![Effect::Scry { n: 1 }].leak(),
                };
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![lane(nth)]);
            },
        ),
        // ---- last-known X (core lane cond's) ----
        "Ajani's Anguish" => s(
            &[
                "When this enchantment enters, it deals X damage to any target.",
                "Creatures you control have trample.",
            ],
            |d, _| {
                d.lp_pb.w5c_cond.enters_x_last_known = true;
                on(d, When::Enters, vec![Filter::ANY], vec![run(N::X, Do::Damage(To::Slot(0)))]);
                static_on(d, Scope::YourCreatures, false, Keywords::TRAMPLE);
            },
        ),
        // ---- counted win conditions ----
        "Liliana's Contract" => s(
            &[
                "When this enchantment enters, you draw four cards and you lose 4 life.",
                "At the beginning of your upkeep, if you control four or more Demons with different names, you win the game.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(4), Effect::LoseLife { who: Who::You, n: 4 }]);
                let demons = N::DistinctNames(W::You, What::sub(&["Demon"]));
                conditional(d, When::Upkeep { your_turn_only: true }, at_least(demons, 4), vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Biovisionary" => s(
            &["At the beginning of the end step, if you control four or more creatures named Biovisionary, you win the game."],
            |d, _| {
                let named = N::Permanents(W::You, What { creature: true, named: Some("Biovisionary"), ..What::ANY });
                conditional(d, When::EndStep { your_turn_only: false }, at_least(named, 4), vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Happily Ever After" => s(
            &[
                "When this enchantment enters, each player gains 5 life and draws a card.",
                "At the beginning of your upkeep, if there are five colors among permanents you control, there are six or more card types among permanents you control and/or cards in your graveyard, and your life total is greater than or equal to your starting life total, you win the game.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![run(N::Fixed(5), Do::GainLife(W::Everyone)), run(N::Fixed(1), Do::Draw(W::Everyone))]);
                // Life at least the starting life: life + 1 - starting life is 1 or more (a negative
                // life total counts as 0 there, which is below any starting life too).
                let life = N::Minus(leak(N::Sum(leak([N::LifeTotal(W::You), N::Fixed(1)]))), leak(N::W5cCnt1(C::StartingLife)));
                let all: &'static [(&'static N, i32)] = leak([
                    (leak(N::ColorsAmong(W::You, What::ANY)), 5),
                    (leak(N::W5cCnt1(C::CardTypesYourPermanentsAndGraveyard)), 6),
                    (leak(life), 1),
                ]);
                let cond = Condition::W5cCnt1(W5cCnt1If::AllAtLeast(all));
                conditional(d, When::Upkeep { your_turn_only: true }, cond, vec![], vec![Effect::WinTheGame]);
            },
        ),
        // ---- graveyards, hands, draws ----
        "Master's Councillors" => s(
            &[
                "This creature gets +2/+0 for each graveyard with seven or more cards in it.",
                "Whenever you draw your second card each turn, target player mills three cards.",
            ],
            |d, _| {
                scaled_static(d, Scope::This, N::W5cCnt1(C::GraveyardsWithAtLeast(7)), 2, 0);
                on(d, When::YouDrawSecond, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            },
        ),
        "Thought Sponge" => s(
            &[
                "This creature enters with a number of +1/+1 counters on it equal to the greatest number of cards an opponent has drawn this turn.",
                "When this creature dies, draw cards equal to its power.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(N::W5cCnt1(C::GreatestDrawnByAnOpponent));
                on(d, When::Dies, vec![], vec![run(N::Source(Stat::Power), Do::Draw(W::You))]);
            },
        ),
        // Each player's difference is taken before anyone draws (lane A's `Each`).
        "Tales of the Ancestors" => s(
            &["Each player with fewer cards in hand than the player with the most cards in hand draws cards equal to the difference.", "Foretell {1}{U}"],
            |d, _| {
                let difference = N::Minus(leak(N::W5cCnt1(C::GreatestHand)), leak(N::Hand(W::Each)));
                spell(d, vec![], vec![run(difference, Do::Draw(W::Everyone))]);
                foretell(d, "{1}{U}");
            },
        ),
        // ---- creatures you control ----
        "Archpriest of Iona" => s(
            &[
                "Archpriest of Iona's power is equal to the number of creatures in your party.",
                "At the beginning of combat on your turn, if you have a full party, target creature gets +1/+1 and gains flying until end of turn.",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(N::Party), None));
                let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::FLYING }];
                conditional(d, When::BeginCombatYourTurn, at_least(N::Party, 4), vec![CREATURE], effects);
            },
        ),
        "Stirring Honormancer" => s(
            &["When this creature enters, look at the top X cards of your library, where X is the number of creatures you control. Put one of those cards into your hand and the rest into your graveyard."],
            |d, _| on(d, When::Enters, vec![], vec![look_top(N::Permanents(W::You, What::CREATURE), LookRest::GraveyardTakeOne)]),
        ),
        "Heroes' Podium" => s(
            &[
                "Each legendary creature you control gets +1/+1 for each other legendary creature you control.",
                "{X}, {T}: Look at the top X cards of your library. You may reveal a legendary creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                // "Each other": the creature it applies to is one of them.
                let others = N::Minus(leak(LEGENDARY_CREATURES), leak(N::Fixed(1)));
                scaled_static(d, Scope::W5cCnt1YourLegendaryCreatures, others, 1, 1);
                activated(d, "{X}", true, vec![], vec![look_legendary(None)]);
            },
        ),
        "Gyome, Master Chef" => s(
            &[
                "At the beginning of your end step, create a number of Food tokens equal to the number of nontoken creatures you had enter the battlefield under your control this turn.",
                "{1}, Sacrifice a Food: Target creature gains indestructible until end of turn. Tap it.",
            ],
            |d, t| {
                let entered = N::W5cCnt1(C::NontokenCreaturesEntered);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![run(entered, Do::Tokens { who: W::You, def: t.food })]);
                let effects = vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }, Effect::Tap(0)];
                let n = activated(d, "{1}", false, vec![CREATURE], effects);
                d.activated[n].sacrifice_subtype = Some("Food");
            },
        ),
        "Shaile, Dean of Radiance" => s(
            &[
                "{T}: Put a +1/+1 counter on each creature that entered the battlefield under your control this turn.",
                "Back: {T}: Put a +1/+1 counter on another target creature, then Embrose deals 2 damage to that creature.",
                "Back: Whenever a creature you control with a +1/+1 counter on it dies, draw a card.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![lane(W5cCnt1Effect::CounterOnEachEnteredUnderYou)]);
                let b = d.back.as_mut().expect("Embrose, Dean of Shadow");
                let another = Filter { other: true, ..CREATURE };
                let effects = vec![
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::Damage { amount: 2, kicked: None, to: Recipient::Target(0) },
                ];
                activated(b, "", true, vec![another], effects);
                b.lp_pa.counter_creature_dies_trigger = Some(b.triggers.len());
                on(b, When::Never, vec![], vec![draw(1)]);
            },
        ),
        // ---- converge ----
        "Sundering Archaic" => s(
            &[
                "Converge — When this creature enters, exile target nonland permanent an opponent controls with mana value less than or equal to the number of colors of mana spent to cast this creature.",
                "{2}: Put target card from a graveyard on the bottom of its owner's library.",
            ],
            |d, _| {
                let target = Filter { w5c_meta5: W5cMeta5Target::MvAtMost(leak(CONVERGE)), ..OPP_NONLAND };
                on(d, When::Enters, vec![target], vec![Effect::Exile(0)]);
                activated(d, "{2}", false, vec![graveyard_cards(false, Controller::Any)], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        // "If you draw one or more cards this way": the cards really drawn.
        "Transcendent Archaic" => s(
            &["Converge — When this creature enters, you may draw X cards, where X is the number of colors of mana spent to cast this spell. If you draw one or more cards this way, discard two cards."],
            |d, _| {
                let drawn = N::Drawn(W::You);
                let one = W5cMeta5Cond::CountAtLeast(leak(N::Minus(leak(drawn), leak(N::Kept))), 1);
                let effects = vec![keep(drawn), run(CONVERGE, Do::Draw(W::You)), branch(one, vec![discard(2)], vec![])];
                may(d, When::Enters, vec![], effects);
            },
        ),
        // ---- the cast spell's mana value ----
        "Hammerhead Tyrant" => s(
            &["Whenever you cast a spell, return up to one target nonland permanent an opponent controls with mana value less than or equal to that spell's mana value to its owner's hand."],
            |d, _| {
                let target = Filter { w5c_meta5: W5cMeta5Target::MvAtMost(leak(N::Extra(Stat::ManaValue))), ..OPP_NONLAND };
                let when = When::W3cC(W3cWhen::YouCast(W3cCast::of(W3cKind::Any)));
                d.triggers.push(Trigger { when, ability: up_to(vec![target], vec![Effect::Bounce(0)]) });
            },
        ),
        // ---- mana spent, cast from a graveyard ----
        "Molten Note" => s(
            &[
                "Molten Note deals damage to target creature equal to the amount of mana spent to cast this spell. Untap all creatures you control.",
                "Flashback {6}{R}{W}",
            ],
            |d, _| {
                let spent = N::W5cCnt1(C::ManaSpentSource);
                spell(d, vec![CREATURE], vec![run(spent, Do::Damage(To::Slot(0))), Effect::UntapCreaturesYouControl]);
                d.flashback = ManaCost::parse("{6}{R}{W}");
            },
        ),
        "Recursive Recruitment" => s(
            &[
                "Create two 2/2 colorless Wizard Soldier creature tokens named Cadet. If this spell was cast from a graveyard, put a +1/+1 counter on each of them for every three cards in your graveyard.",
                "Flashback {6}{U}{B}",
            ],
            |d, t| {
                let every_three = N::W5cMeta5(bolt_core::W5cMeta5Count::PerEvery(3, leak(N::Cards(W::You, What::ANY))));
                let count = N::W5cCnt1(C::IfSourceCastFromGraveyard(leak(every_three)));
                spell(d, vec![], vec![tokens_with_counters(t.grown("cadet"), 2, count)]);
                d.flashback = ManaCost::parse("{6}{U}{B}");
            },
        ),
        // ---- discarded this way ----
        "Occult Epiphany" => s(
            &["Draw X cards, then discard X cards. Create a 1/1 white Spirit creature token with flying for each card type among cards discarded this way."],
            |d, t| {
                d.lp_pb.w5c_cnt1.tracks_discards = true;
                let types = N::W5cCnt1(C::DiscardedTypes);
                let effects = vec![run(N::X, Do::Draw(W::You)), run(N::X, Do::Discard(W::You)), run(types, Do::Tokens { who: W::You, def: t.spirit })];
                spell(d, vec![], effects);
            },
        ),
        "Spellbound Dragon" => s(
            &["Whenever this creature attacks, draw a card, then discard a card. This creature gets +X/+0 until end of turn, where X is the discarded card's mana value."],
            |d, _| {
                d.lp_pb.w5c_cnt1.tracks_discards = true;
                let pump = Do::Pump { on: On::Source, power: 1, toughness: 0 };
                on(d, When::Attacks, vec![], vec![draw(1), discard(1), run(N::W5cCnt1(C::DiscardedMv), pump)]);
            },
        ),
        // ---- reveal ----
        "Audacious Reshapers" => s(
            &["{T}, Sacrifice an artifact: Reveal cards from the top of your library until you reveal an artifact card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. This creature deals damage to you equal to the number of cards revealed this way."],
            |d, _| {
                let reveal = Effect::LaneW5cMeta5(W5cMeta5Effect::RevealUntil(W5cMeta5Reveal::ArtifactToBattlefield));
                let n = activated(d, "", true, vec![], vec![reveal]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Keen Duelist" => s(
            &["At the beginning of your upkeep, you and target opponent each reveal the top card of your library. You each lose life equal to the mana value of the card revealed by the other player. You each put the card you revealed into your hand."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![OPPONENT], vec![lane(W5cCnt1Effect::KeenDuelist(0))]),
        ),
        _ => None,
    }
}

pub const W5_CNT1_SCRIPTED: &[&str] = &[
    "Sarek, Federation Ambassador",
    "Hoshi Sato, Exolinguist",
    "Saavik, Stoic Student",
    "Seven of Nine, Unassimilated",
    "Branching Timeline",
    "Necroplasm",
    "Phabine, Boss's Confidant",
    "Ambassador K'Ehleyr",
    "Zaxara, the Exemplary",
    "Geometer's Arthropod",
    "Deekah, Fractal Theorist",
    "Rumor Gatherer",
    "Ajani's Anguish",
    "Liliana's Contract",
    "Biovisionary",
    "Happily Ever After",
    "Master's Councillors",
    "Thought Sponge",
    "Tales of the Ancestors",
    "Archpriest of Iona",
    "Stirring Honormancer",
    "Heroes' Podium",
    "Gyome, Master Chef",
    "Shaile, Dean of Radiance",
    "Sundering Archaic",
    "Transcendent Archaic",
    "Hammerhead Tyrant",
    "Molten Note",
    "Recursive Recruitment",
    "Occult Epiphany",
    "Spellbound Dragon",
    "Audacious Reshapers",
    "Keen Duelist",
];
