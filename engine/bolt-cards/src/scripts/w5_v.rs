//! Cards push 5, lane V: the next most-used Commander cards (pool round 3), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_v.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
};
use bolt_core::LpPdCheck;

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "Target ... another target": the pair only differs (as Ral Zarek's, w3_c_g).
const FIRST_OF_TWO: u8 = 0x16;
const SECOND_OF_TWO: u8 = 0x06;

/// "Unearth {cost}" (as Perennial Behemoth, pg_b).
fn unearth(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![Effect::Unearth]);
    d.activated[n].from_graveyard = true;
    d.activated[n].sorcery = true;
}

/// "Creatures ... get +P/+T" (as w3_l7's anthem).
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32) {
    static_on(d, scope, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "Two or more other creatures": three or more creatures with this one (as w3_s11's).
        "Platoon Dispenser" => s(
            &[
                "At the beginning of your end step, if you control two or more other creatures, draw a card.",
                "{3}{W}: Create a 1/1 colorless Soldier artifact creature token.",
                "Unearth {2}{W}{W}",
            ],
            |d, t| {
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::LpJControlCreaturesAtLeast(3), vec![], vec![draw(1)]);
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier_artifact, n: 1 };
                activated(d, "{3}{W}", false, vec![], vec![soldier]);
                unearth(d, "{2}{W}{W}");
            },
        ),
        // The life loss reads the controller before the bounce moves the card (as Inevitable Defeat).
        "Vapor Snag" => s(&["Return target creature to its owner's hand. Its controller loses 1 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::ControllerOf(0), n: 1 };
            spell(d, vec![CREATURE], vec![lose, Effect::Bounce(0)]);
        }),
        "Hurricane" => s(&["Hurricane deals X damage to each creature with flying and each player."], |d, _| {
            spell(d, vec![], vec![Effect::DamageX { to: Recipient::FliersAndEachPlayer }]);
        }),
        "Pressure Point" => s(&["Tap target creature.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Tap(0), draw(1)]);
        }),
        "Knights of Dol Amroth" => s(
            &["Whenever you draw your second card each turn, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Sunbeam Spellbomb" => s(
            &["{W}, Sacrifice this artifact: You gain 5 life.", "{1}, Sacrifice this artifact: Draw a card."],
            |d, _| {
                let n = activated(d, "{W}", false, vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Fall of the Hammer (w3_c_a), the second a creature, planeswalker or battle (Shatter the Source).
        "Cosmic Hunger" => s(
            &["Target creature you control deals damage equal to its power to another target creature, planeswalker, or battle."],
            |d, _| {
                let first = Filter { lp_pd_pair: FIRST_OF_TWO, ..YOUR_CREATURE };
                let second = Filter {
                    lp_pd_pair: SECOND_OF_TWO,
                    lp_pd_check: LpPdCheck::OrBattle,
                    ..CREATURE_OR_PLANESWALKER
                };
                spell(d, vec![first, second], vec![run(N::It(Stat::Power), Do::DamageBy(On::Slot(0), To::Slot(1)))]);
            },
        ),
        "Go Forth" => s(
            &[
                "Choose one —",
                "• Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "• Target creature gets +2/+2 until end of turn.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]),
                    ],
                )
            },
        ),
        // "Target Wolf or Werewolf": any permanent with either type (as Ezekiel Sims's Spider).
        "Howling Moon" => s(
            &[
                "At the beginning of combat on your turn, target Wolf or Werewolf you control gets +2/+2 until end of turn.",
                "Whenever an opponent casts their second spell each turn, create a 2/2 green Wolf creature token.",
            ],
            |d, t| {
                let wolf = Filter { creatures: false, any_permanent: true, subtypes_any: &["Wolf", "Werewolf"], ..YOUR_CREATURE };
                on(d, When::BeginCombatYourTurn, vec![wolf], vec![Effect::Pump { slot: 0, power: 2, toughness: 2 }]);
                let token = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                on(d, When::OpponentCastsSecondSpell, vec![], vec![token]);
            },
        ),
        // Two mana of any colours as Thornvault Forager's; the draw as Chromatic Star's.
        "Terrarion" => s(
            &[
                "This artifact enters tapped.",
                "{2}, {T}, Sacrifice this artifact: Add two mana in any combination of colors.",
                "When this artifact is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "{2}", true, vec![], vec![Effect::AddManaAnyColor, Effect::AddManaAnyColor]);
                d.activated[n].sacrifice_self = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        "Dune Mover" => s(
            &[
                "Toxic 1",
                "When this creature enters, you may search your library for a basic land card, reveal it, then shuffle and put that card on top.",
            ],
            |d, _| {
                d.toxic = 1;
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Top)]);
            },
        ),
        // "Soldier creatures you control": this Soldier and the others (as Megantic Sliver's lord).
        "Daru Warchief" => s(
            &["Soldier spells you cast cost {1} less to cast.", "Soldier creatures you control get +1/+2."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Soldier", 1));
                anthem(d, Scope::This, 1, 2);
                anthem(d, Scope::OtherYourSubtype("Soldier"), 1, 2);
            },
        ),
        _ => None,
    }
}

pub const W5_V_SCRIPTED: &[&str] = &[
    "Platoon Dispenser",
    "Vapor Snag",
    "Hurricane",
    "Pressure Point",
    "Knights of Dol Amroth",
    "Sunbeam Spellbomb",
    "Cosmic Hunger",
    "Go Forth",
    "Howling Moon",
    "Terrarion",
    "Dune Mover",
    "Daru Warchief",
];
