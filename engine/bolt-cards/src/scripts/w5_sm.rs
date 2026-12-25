//! Cards push 5, lane SM: cards from current Standard meta decks, archetype by archetype, card-only (no engine-core
//! changes). Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_sm.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCEffect, W3cObjs, W3cRider, W3cTokens};
use bolt_core::game::w3c_c::{w3c_only_color, w3c_only_creature_type, w3c_set_pt};
use bolt_core::{LpPaEffect, W3cECards, W3cEEffect};

/// A target opponent.
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// Any nonland permanent.
const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The attack trigger as General Kreat's (w2_l6). Cap: "Lizards" is the printed subtype, so a
        // changeling attacking alone doesn't count. "Activate only if an opponent lost life this
        // turn" is Bloodtithe Collector's condition, checked on activation (lane A's only-if).
        "Hired Claw" => s(
            &[
                "Whenever you attack with one or more Lizards, this creature deals 1 damage to target opponent.",
                "{1}{R}: Put a +1/+1 counter on this creature. Activate only if an opponent lost life this turn and only once each turn.",
            ],
            |d, _| {
                on(d, When::YouAttackWithSubtype("Lizard"), vec![OPPONENT], vec![damage(1, Recipient::Target(0))]);
                let n = activated(d, "{1}{R}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].once_each_turn = true;
                d.activated[n].lpa_only_if = Some(Condition::OpponentLostLifeThisTurn);
            },
        ),
        // The Map tokens go to the destroyed permanent's last controller (`W3cAWho::Slot` reads the
        // controller recorded as it moved, not its owner after the move).
        "Get Lost" => s(
            &["Destroy target creature, enchantment, or planeswalker. Its controller creates two Map tokens."],
            |d, t| {
                use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAWho};
                let f = Filter { players: false, enchantments: true, ..Filter::ANY };
                let kill = W3cAEffect::Destroy(W3cAOn::Slot(0)).effect();
                let maps = W3cADo::Tokens { who: W3cAWho::Slot(0), def: t.grown("map") };
                spell(d, vec![f], vec![kill, W3cAEffect::Run(W3cACount::Fixed(2), maps).effect()]);
            },
        ),
        // As w3_l8's "return up to one other target permanent you control ... If you do": the
        // counter only when the optional target is chosen and still legal.
        "Nurturing Pixie" => s(
            &["When this creature enters, return up to one target non-Faerie, nonland permanent you control to its owner's hand. If a permanent was returned this way, put a +1/+1 counter on this creature."],
            |d, _| {
                let yours = Filter { not_subtype: Some("Faerie"), controller: Controller::You, ..NONLAND };
                may(d, When::Enters, vec![yours], vec![Effect::Bounce(0), Effect::CountersSelf { n: 1 }]);
            },
        ),
        // As Octopus Form (w3_s13).
        "Shore Up" => s(
            &["Target creature you control gets +1/+1 and gains hexproof until end of turn. Untap it."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                    Effect::UntapTarget(0),
                ];
                spell(d, vec![YOUR_CREATURE], effects);
            },
        ),
        // The look as w3_d3's.
        "Sleight of Hand" => s(
            &["Look at the top two cards of your library. Put one of them into your hand and the other on the bottom of your library."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                spell(d, vec![], vec![look]);
            },
        ),
        // The enters trigger as Shefet Archfiend's (w3_s10); the hand ability as Armus's (w3_s3).
        "Harvester of Misery" => s(
            &[
                "When this creature enters, other creatures get -2/-2 until end of turn.",
                "{1}{B}, Discard this card: Target creature gets -2/-2 until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpPa(LpPaEffect::OtherCreaturesGetUntilEot(-2, -2))]);
                let shrink = Effect::Pump { slot: 0, power: -2, toughness: -2 };
                let n = activated(d, "{1}{B}", false, vec![CREATURE], vec![shrink]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // The delayed trigger as Fatal Fissure's (w3_s11). Cap: manifest dread is Zimone's effect
        // (ManifestDreadFirstElseTurnFaceUp), which manifests on its first resolution for this card
        // each turn; a second one in the same turn would turn a permanent face up instead.
        "Turn Inside Out" => s(
            &["Target creature gets +3/+0 until end of turn. When it dies this turn, manifest dread."],
            |d, _| {
                let trigger = d.triggers.len();
                let watch = Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger };
                spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 0 }, watch]);
                on(d, When::Never, vec![], vec![Effect::ManifestDreadFirstElseTurnFaceUp]);
            },
        ),
        // The Case as Case of the Ransacked Lab (pg_d2). The solved ability grants the cast to each
        // creature card in your graveyard as it resolves (CR 611.2c), as w3_c_e's Way grants.
        "Case of the Uneaten Feast" => s(
            &[
                "Whenever a creature you control enters, you gain 1 life.",
                "To solve \u{2014} You've gained 5 or more life this turn.",
                "Solved \u{2014} Sacrifice this Case: Creature cards in your graveyard gain \"You may cast this card from your graveyard\" until end of turn.",
            ],
            |d, _| {
                // The Case isn't a creature, so "another creature" is every creature you control.
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let to_solve = Condition::Both(
                    Box::new(Condition::CaseUnsolved),
                    Box::new(Condition::LpALifeGainedThisTurnAtLeast(5)),
                );
                conditional(d, When::EndStep { your_turn_only: true }, to_solve, vec![], vec![Effect::SolveCase]);
                let grant = bolt_core::W3cEGrant::Way(bolt_core::W3cEWay::NONE);
                let permit = Effect::LaneW3cE(W3cEEffect::GrantYourGraveyard { cards: W3cECards::Creature, grant });
                let n = activated(d, "", false, vec![], vec![permit]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lpa_only_if = Some(Condition::CaseSolved);
            },
        ),
        // The static as Herald of Slaanesh's (Ardyn isn't a Demon, so "other" Demons are all of them;
        // the scope counts changelings, `w3ck_lord_subtype`). Starscourge as Hour of Eternity's exile-then-copy
        // (w3_c_c), stopping when nothing was exiled.
        "Ardyn, the Usurper" => s(
            &[
                "Demons you control have menace, lifelink, and haste.",
                "Starscourge \u{2014} At the beginning of combat on your turn, exile up to one target creature card from a graveyard. If you exiled a card this way, create a token that's a copy of that card, except it's a 5/5 black Demon.",
            ],
            |d, _| {
                let keywords = Keywords::MENACE.with(Keywords::LIFELINK).with(Keywords::HASTE);
                static_on(d, Scope::OtherYourSubtype("Demon"), false, keywords);
                let copy = W3cTokens { rider: Some(W3cRider(black_demon)), ..W3cTokens::of(W3cObjs::Found) };
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true });
                let card = graveyard_cards(true, Controller::Any);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: up_to(vec![card], vec![exile, copy.effect()]) });
            },
        ),
        // As Enduring Tenacity (pg_d2): the dies trigger fires only for a creature.
        "Enduring Curiosity" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, draw a card.",
                "When Enduring Curiosity dies, if it was a creature, return it to the battlefield under its owner's control. It's an enchantment.",
            ],
            |d, _| {
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfAsEnchantment]);
            },
        ),
        _ => None,
    }
}

/// Starscourge's copy: "except it's a 5/5 black Demon".
fn black_demon(d: &mut CardDef) {
    w3c_set_pt(d, 5, 5);
    w3c_only_color(d, Color::Black);
    w3c_only_creature_type(d, "Demon");
}

pub const W5_SM_SCRIPTED: &[&str] = &[
    "Hired Claw",
    "Get Lost",
    "Nurturing Pixie",
    "Shore Up",
    "Sleight of Hand",
    "Harvester of Misery",
    "Turn Inside Out",
    "Case of the Uneaten Feast",
    "Ardyn, the Usurper",
    "Enduring Curiosity",
];
