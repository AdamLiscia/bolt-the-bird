//! NL Commander precons, lane RC: the commanders of precons the live engine can't play because the
//! commander is unsupported (round 9 list), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pre_rc.rs.
#![allow(unused_imports)]

use super::*;

/// A static "+P/+T and keywords" for `scope`, as pg_lp_u's anthem.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// A tapped dual land.
fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Emmara, Soul of the Accord" => s(
            &["Whenever Emmara becomes tapped, create a 1/1 white Soldier creature token with lifelink."],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 1 };
                on(d, When::BecomesTapped, vec![], vec![soldier]);
            },
        ),
        // One trigger per attacking creature, as Search the Premises.
        "Isperia, Supreme Judge" => s(
            &["Whenever a creature attacks you or a planeswalker you control, you may draw a card."],
            |d, _| may(d, When::LpNCreatureAttacksYou, vec![], vec![draw(1)]),
        ),
        "Temmet, Naktamun's Will" => s(
            &[
                "Whenever you attack, draw a card, then discard a card.",
                "Whenever you draw a card, Zombies you control get +1/+1 until end of turn.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
                let pump = Effect::PumpYourSubtypeEot { sub: "Zombie", power: 1, toughness: 1 };
                on(d, When::YouDraw, vec![], vec![pump]);
            },
        ),
        // The victim's power is the item's amount, as Altar of Dementia.
        "Ghoulcaller Gisa" => s(
            &["{B}, {T}, Sacrifice another creature: Create X 2/2 black Zombie creature tokens, where X is the sacrificed creature's power."],
            |d, t| {
                let n = activated(d, "{B}", true, vec![], vec![Effect::CreateTokensAmount { def: t.zombie }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        // ---- the four decks' missing cards ----
        "Collective Blessing" => s(&["Creatures you control get +3/+3."], |d, _| {
            anthem(d, Scope::YourCreatures, 3, 3, Keywords::NONE)
        }),
        "Dictate of Heliod" => s(&["Creatures you control get +2/+2."], |d, _| {
            anthem(d, Scope::YourCreatures, 2, 2, Keywords::NONE)
        }),
        "True Conviction" => s(&["Creatures you control have double strike and lifelink."], |d, _| {
            anthem(d, Scope::YourCreatures, 0, 0, Keywords::DOUBLE_STRIKE.with(Keywords::LIFELINK))
        }),
        // An enchantment: "creatures you control with flying" are all the others.
        "Favorable Winds" => s(&["Creatures you control with flying get +1/+1."], |d, _| {
            anthem(d, Scope::OtherYourFliers, 1, 1, Keywords::NONE)
        }),
        "Thunderclap Wyvern" => s(&["Other creatures you control with flying get +1/+1."], |d, _| {
            anthem(d, Scope::OtherYourFliers, 1, 1, Keywords::NONE)
        }),
        // An enchantment: "Zombies you control" are all the others.
        "Liliana's Mastery" => s(
            &[
                "Zombies you control get +1/+1.",
                "When this enchantment enters, create two 2/2 black Zombie creature tokens.",
            ],
            |d, t| {
                anthem(d, Scope::OtherYourSubtype("Zombie"), 1, 1, Keywords::NONE);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 2 }]);
            },
        ),
        "Skyscanner" => s(&["When this creature enters, draw a card."], |d, _| on(d, When::Enters, vec![], vec![draw(1)])),
        "Jade Mage" => s(&["{2}{G}: Create a 1/1 green Saproling creature token."], |d, t| {
            activated(d, "{2}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
        }),
        "Elfhame Palace" => s(&["This land enters tapped.", "{T}: Add {G} or {W}."], |d, _| {
            tapped_dual(d, Color::Green, Color::White)
        }),
        "Tranquil Expanse" => s(&["This land enters tapped.", "{T}: Add {G} or {W}."], |d, _| {
            tapped_dual(d, Color::Green, Color::White)
        }),
        "Coastal Tower" => s(&["This land enters tapped.", "{T}: Add {W} or {U}."], |d, _| {
            tapped_dual(d, Color::White, Color::Blue)
        }),
        "Champion of the Perished" => s(
            &["Whenever another Zombie you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::AnotherYouControlEntersWithSubtype("Zombie"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Wayward Servant" => s(
            &["Whenever another Zombie you control enters, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![
                    Effect::LoseLife { who: Who::EachOpponent, n: 1 },
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::AnotherYouControlEntersWithSubtype("Zombie"), vec![], drain);
            },
        ),
        // An enchantment: "a nontoken creature you control" is always another.
        "Open the Graves" => s(
            &["Whenever a nontoken creature you control dies, create a 2/2 black Zombie creature token."],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![zombie]);
            },
        ),
        "Mire Triton" => s(
            &["When this creature enters, mill two cards and you gain 2 life."],
            |d, _| {
                let effects = vec![Effect::Mill { who: Who::You, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Absorb" => s(&["Counter target spell. You gain 3 life."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::GainLife { who: Who::You, n: 3 }])
        }),
        "Infernal Idol" => s(&["{T}: Add {B}.", "{1}{B}{B}, {T}, Sacrifice this artifact: You draw two cards and lose 2 life."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            let n = activated(d, "{1}{B}{B}", true, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        _ => None,
    }
}

pub const PRE_RC_SCRIPTED: &[&str] = &[
    "Emmara, Soul of the Accord",
    "Isperia, Supreme Judge",
    "Temmet, Naktamun's Will",
    "Ghoulcaller Gisa",
    "Collective Blessing",
    "Dictate of Heliod",
    "True Conviction",
    "Favorable Winds",
    "Thunderclap Wyvern",
    "Liliana's Mastery",
    "Skyscanner",
    "Jade Mage",
    "Elfhame Palace",
    "Tranquil Expanse",
    "Coastal Tower",
    "Champion of the Perished",
    "Wayward Servant",
    "Open the Graves",
    "Mire Triton",
    "Absorb",
    "Infernal Idol",
];
