//! Push 4 core, lane enters: cards whose trigger tests the permanent that enters (game/w4c_enters.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_enters.rs.

use super::*;
use bolt_core::{LpPaEffect, W4cEntersEffect, W4cEntersFrom, W4cEntersSelf, W4cEntersTest, W4cEntersWhose};

const ANOTHER: W4cEntersTest = W4cEntersTest::ANOTHER;
const ANOTHER_CREATURE: W4cEntersTest = W4cEntersTest {
    creature: true,
    ..ANOTHER
};

static MENTOR: W4cEntersTest = W4cEntersTest {
    power_at_most: Some(2),
    ..ANOTHER_CREATURE
};
static TOCASIA: W4cEntersTest = W4cEntersTest {
    this: W4cEntersSelf::IfItFits,
    mana_value_at_most: Some(3),
    grouped: true,
    once_each_turn: true,
    ..ANOTHER_CREATURE
};
static GIMLI: W4cEntersTest = W4cEntersTest {
    legendary: true,
    ..ANOTHER_CREATURE
};
static KELPIE: W4cEntersTest = W4cEntersTest {
    whose: W4cEntersWhose::Anyone,
    this: W4cEntersSelf::Always,
    from: W4cEntersFrom::AnyGraveyard,
    ..ANOTHER
};
static PRETENDER: W4cEntersTest = W4cEntersTest {
    chosen_type: true,
    ..ANOTHER_CREATURE
};
static GHOUL: W4cEntersTest = W4cEntersTest {
    whose: W4cEntersWhose::Anyone,
    this: W4cEntersSelf::Always,
    subtypes: &["Zombie"],
    ..ANOTHER
};
static SATORU: W4cEntersTest = W4cEntersTest {
    this: W4cEntersSelf::Always,
    nontoken: true,
    no_mana_spent: true,
    grouped: true,
    ..ANOTHER_CREATURE
};
static FLAYER: W4cEntersTest = W4cEntersTest {
    whose: W4cEntersWhose::Anyone,
    this: W4cEntersSelf::Always,
    from: W4cEntersFrom::YourGraveyard,
    ..ANOTHER_CREATURE
};
static TRESPASSER: W4cEntersTest = W4cEntersTest {
    whose: W4cEntersWhose::EnchantedPlayer,
    this: W4cEntersSelf::IfItFits,
    ..ANOTHER_CREATURE
};
static PYROGOYF: W4cEntersTest = W4cEntersTest {
    this: W4cEntersSelf::Always,
    subtypes: &["Lhurgoyf"],
    ..ANOTHER_CREATURE
};
static BELAKOR: W4cEntersTest = W4cEntersTest {
    subtypes: &["Demon"],
    ..ANOTHER
};

/// The permanent that entered (not a target).
const THAT: Filter = Filter {
    triggering: true,
    ..Filter::ANY
};

fn lane(e: W4cEntersEffect) -> Effect {
    Effect::LaneW4cEnters(e)
}

/// "That creature deals damage equal to its power to any target."
fn it_deals_its_power(d: &mut CardDef, test: &'static W4cEntersTest) {
    let hit = lane(W4cEntersEffect::EnteredDealsPower { to: 1 });
    on(d, When::W4cEnters(test), vec![THAT, Filter::ANY], vec![hit]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Mind's Eye's payment.
        "Mentor of the Meek" => s(
            &["Whenever another creature you control with power 2 or less enters, you may pay {1}. If you do, draw a card."],
            |d, _| {
                let one = ManaCost::parse("{1}").expect("a mana cost");
                on(d, When::W4cEnters(&MENTOR), vec![], vec![Effect::MayPay(one), draw(1)]);
            },
        ),
        "Tocasia's Welcome" => s(
            &["Whenever one or more creatures you control with mana value 3 or less enter, draw a card. This ability triggers only once each turn."],
            |d, _| on(d, When::W4cEnters(&TOCASIA), vec![], vec![draw(1)]),
        ),
        "Gimli of the Glittering Caves" => s(
            &[
                "Whenever another legendary creature you control enters, put a +1/+1 counter on Gimli.",
                "Whenever Gimli deals combat damage to a player, create a Treasure token.",
            ],
            |d, t| {
                on(d, When::W4cEnters(&GIMLI), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![treasure]);
            },
        ),
        "River Kelpie" => s(
            &[
                "Whenever this creature or another permanent enters from a graveyard, draw a card.",
                "Whenever a player casts a spell from a graveyard, draw a card.",
                "Persist",
            ],
            |d, _| {
                on(d, When::W4cEnters(&KELPIE), vec![], vec![draw(1)]);
                on(d, When::W4cEntersGraveyardSpell { yours: false }, vec![], vec![draw(1)]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Bloodline Pretender" => s(
            &[
                "Changeling",
                "As this creature enters, choose a creature type.",
                "Whenever another creature you control of the chosen type enters, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                d.changeling = true;
                d.choose_creature_type = true;
                on(d, When::W4cEnters(&PRETENDER), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Noxious Ghoul" => s(
            &["Whenever this creature or another Zombie enters, all non-Zombie creatures get -1/-1 until end of turn."],
            |d, _| {
                let shrink = W4cEntersEffect::PumpAllExceptSubtype { sub: "Zombie", power: -1, toughness: -1 };
                on(d, When::W4cEnters(&GHOUL), vec![], vec![lane(shrink)]);
            },
        ),
        "Satoru, the Infiltrator" => s(
            &["Whenever Satoru and/or one or more other nontoken creatures you control enter, if none of them were cast or no mana was spent to cast them, draw a card."],
            |d, _| on(d, When::W4cEnters(&SATORU), vec![], vec![draw(1)]),
        ),
        // Undying is a keyword (`Keywords::UNDYING`), read from the card's text.
        "Flayer of the Hatebound" => s(
            &["Whenever this creature or another creature enters from your graveyard, that creature deals damage equal to its power to any target."],
            |d, _| it_deals_its_power(d, &FLAYER),
        ),
        "Trespasser's Curse" => s(
            &[
                "Enchant player",
                "Whenever a creature enchanted player controls enters, that player loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let drain = vec![
                    Effect::LoseLife { who: Who::ThatPlayer, n: 1 },
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::W4cEnters(&TRESPASSER), vec![], drain);
            },
        ),
        // Juri's damage.
        "Éomer, King of Rohan" => s(
            &[
                "Éomer enters with a +1/+1 counter on it for each other Human you control.",
                "When Éomer enters, target player becomes the monarch. Éomer deals damage equal to its power to any target.",
            ],
            |d, _| {
                d.mana_ext.w4c_enters.counter_per_other = Some("Human");
                let effects = vec![
                    lane(W4cEntersEffect::TargetBecomesMonarch(0)),
                    Effect::LaneLpPa(LpPaEffect::DamageSourcePowerAnyTarget(1)),
                ];
                on(d, When::Enters, vec![Filter::PLAYER, Filter::ANY], effects);
            },
        ),
        "Denethor, Stone Seer" => s(
            &[
                "When Denethor enters, scry 2.",
                "{3}{R}, {T}, Sacrifice Denethor: Target player becomes the monarch. Denethor deals 3 damage to any target.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                let effects = vec![
                    lane(W4cEntersEffect::TargetBecomesMonarch(0)),
                    damage(3, Recipient::Target(1)),
                ];
                let n = activated(d, "{3}{R}", true, vec![Filter::PLAYER, Filter::ANY], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Barrowgoyf's power and toughness.
        "Pyrogoyf" => s(
            &[
                "Pyrogoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1.",
                "Whenever this creature or another Lhurgoyf creature you control enters, that creature deals damage equal to its power to any target.",
            ],
            |d, _| {
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                d.gr_pd.pt_card_types_in_graveyards = true;
                it_deals_its_power(d, &PYROGOYF);
            },
        ),
        "Be'lakor, the Dark Master" => s(
            &[
                "Prince of Chaos — When Be'lakor enters, you draw X cards and you lose X life, where X is the number of Demons you control.",
                "Lord of Torment — Whenever another Demon you control enters, it deals damage equal to its power to any target.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::DrawAndLosePerSubtypeYouControl("Demon")]);
                it_deals_its_power(d, &BELAKOR);
            },
        ),
        _ => None,
    }
}

pub const W4_C_ENTERS_SCRIPTED: &[&str] = &[
    "Mentor of the Meek",
    "Tocasia's Welcome",
    "Gimli of the Glittering Caves",
    "River Kelpie",
    "Bloodline Pretender",
    "Noxious Ghoul",
    "Satoru, the Infiltrator",
    "Flayer of the Hatebound",
    "Trespasser's Curse",
    "Éomer, King of Rohan",
    "Denethor, Stone Seer",
    "Pyrogoyf",
    "Be'lakor, the Dark Master",
];
