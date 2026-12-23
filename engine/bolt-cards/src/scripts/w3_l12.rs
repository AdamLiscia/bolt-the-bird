//! Cards push 3, lane L12: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l12.rs.
#![allow(unused_imports)]

use super::*;

const PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

fn drain(n: i32) -> [Effect; 2] {
    [
        Effect::LoseLife {
            who: Who::EachOpponent,
            n,
        },
        Effect::GainLife { who: Who::You, n },
    ]
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Snowfield Sinkhole (nl_na).
        "Rimewood Falls" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
        }),
        // As Lush Oasis (pg_grow_r13_pb).
        "Creosote Heath" => s(
            &["This land enters tapped.", "When this land enters, it deals 1 damage to target opponent.", "{T}: Add {G} or {W}."],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
            },
        ),
        "Blighted Cataract" => s(&["{T}: Add {C}.", "{5}{U}, {T}, Sacrifice this land: Draw two cards."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let n = activated(d, "{5}{U}", true, vec![], vec![draw(2)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Spectral Procession" => s(&["Create three 1/1 white Spirit creature tokens with flying."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 3 }]);
        }),
        "Knight of Autumn" => s(
            &[
                "When this creature enters, choose one —",
                "• Put two +1/+1 counters on this creature.",
                "• Destroy target artifact or enchantment.",
                "• You gain 4 life.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::CountersSelf { n: 2 }]),
                        Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]),
                    ],
                );
            },
        ),
        // The discount as Case of the Ransacked Lab's (pg_d2).
        "Jace's Sanctum" => s(
            &["Instant and sorcery spells you cast cost {1} less to cast.", "Whenever you cast an instant or sorcery spell, scry 1."],
            |d, _| {
                d.mana_ext.instant_sorcery_discount = 1;
                on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::Scry { n: 1 }]);
            },
        ),
        // "One or both" as Soul Manipulation (w2_l6); the card filter as Whirler Virtuoso's.
        "Dawn to Dusk" => s(
            &["Choose one or both —", "• Return target enchantment card from your graveyard to your hand.", "• Destroy target enchantment."],
            |d, _| {
                let card = Filter { enchantment_cards: true, ..graveyard_cards(false, Controller::You) };
                modes(
                    d,
                    vec![
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![card, ENCHANTMENT], vec![Effect::Bounce(0), Effect::Destroy(1)]),
                    ],
                );
            },
        ),
        // As Elven Raft-Steerer (w2_l2).
        "Retreat to Hagra" => s(
            &[
                "Landfall — Whenever a land you control enters, choose one —",
                "• Target creature gets +1/+0 and gains deathtouch until end of turn.",
                "• Each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                let pump = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH }];
                on_modal(
                    d,
                    When::LandYouControlEnters,
                    None,
                    vec![Ability::new(vec![CREATURE], pump), Ability::new(vec![], drain(1).to_vec())],
                );
            },
        ),
        "Shalai and Hallar" => s(
            &["Whenever one or more +1/+1 counters are put on a creature you control, Shalai and Hallar deals that much damage to target opponent."],
            |d, _| {
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::PlusCountersOnYourCreature, vec![opp], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        // As Kor Sanctifiers (w2_l3); the target as pg_p3_final's noncreature permanent.
        "Mold Shambler" => s(
            &["Kicker {1}{G}", "When this creature enters, if it was kicked, destroy target noncreature permanent."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{G}");
                let noncreature = Filter { noncreature: true, ..PERMANENT };
                on_if(d, Condition::Kicked, vec![noncreature], vec![Effect::Destroy(0)]);
            },
        ),
        "Cryptothrall" => s(&["Protector — Other artifact creatures you control have hexproof."], |d, _| {
            static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::HEXPROOF);
        }),
        // Morph and the face-up trigger as Rattleclaw Mystic (pg_c); Kor Sanctifiers' target.
        "Nantuko Vigilante" => s(&["Morph {1}{G}", "When this creature is turned face up, destroy target artifact or enchantment."], |d, _| {
            d.morph = ManaCost::parse("{1}{G}");
            on(d, When::TurnedFaceUp, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
        }),
        // The trigger as Vega, the Watcher (w2_l2); "Doctor's companion" is a deck-building rule
        // (CR 702.124m), as Nardole's (pg_p3_mana).
        "Graham O'Brien" => s(
            &["Paradox — Whenever you cast a spell from anywhere other than your hand, create a Food token.", "Doctor's companion"],
            |d, t| {
                on(d, When::LpPbYouCastNotFromHand, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
            },
        ),
        // Lieutenant as pg_lp_u's (the granted trigger checked as it triggers and resolves); the
        // sacrifice as nl_na's.
        "Demon of Wailing Agonies" => s(
            &["Lieutenant — As long as you control your commander, this creature gets +2/+2 and has \"Whenever this creature deals combat damage to a player, that player sacrifices a creature of their choice.\""],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 2;
                st.toughness = 2;
                st.condition = Some(StaticCondition::LpJControlCommander);
                let sac = Effect::SacrificeCreatures { who: Who::DefendingPlayer, n: 1 };
                conditional(d, When::DealsCombatDamageToPlayer, Condition::ControlCommander, vec![], vec![sac]);
            },
        ),
        _ => None,
    }
}

pub const W3_L12_SCRIPTED: &[&str] = &[
    "Rimewood Falls",
    "Creosote Heath",
    "Blighted Cataract",
    "Spectral Procession",
    "Knight of Autumn",
    "Jace's Sanctum",
    "Dawn to Dusk",
    "Retreat to Hagra",
    "Shalai and Hallar",
    "Mold Shambler",
    "Cryptothrall",
    "Nantuko Vigilante",
    "Graham O'Brien",
    "Demon of Wailing Agonies",
];
