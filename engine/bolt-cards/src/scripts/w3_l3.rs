//! Cards push 3, lane L3: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPcEffect;

/// A static with no effect yet (as pg_d3's).
fn neutral_static() -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Spree as Three Steps Ahead's (pg_c): one mode per combination of the + modes.
        "Requisition Raid" => s(
            &[
                "Spree",
                "+ {1} \u{2014} Destroy target artifact.",
                "+ {1} \u{2014} Destroy target enchantment.",
                "+ {1} \u{2014} Put a +1/+1 counter on each creature target player controls.",
            ],
            |d, _| {
                let counters = |n| Effect::CountersAll { who: Who::TargetPlayer(n), n: 1 };
                let cost = |c: &str| ManaCost::parse(c).expect("cost");
                d.modes = vec![
                    Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                    Ability::new(vec![Filter::PLAYER], vec![counters(0)]),
                    Ability::new(vec![ARTIFACT, ENCHANTMENT], vec![Effect::Destroy(0), Effect::Destroy(1)]),
                    Ability::new(vec![ARTIFACT, Filter::PLAYER], vec![Effect::Destroy(0), counters(1)]),
                    Ability::new(vec![ENCHANTMENT, Filter::PLAYER], vec![Effect::Destroy(0), counters(1)]),
                    Ability::new(
                        vec![ARTIFACT, ENCHANTMENT, Filter::PLAYER],
                        vec![Effect::Destroy(0), Effect::Destroy(1), counters(2)],
                    ),
                ];
                d.mode_costs = ["{1}", "{1}", "{1}", "{2}", "{2}", "{2}", "{3}"].map(cost).to_vec();
            },
        ),
        // As Bear Umbra (pg_c), with Super State's base power and toughness (pg_d3).
        "Octopus Umbra" => s(
            &[
                "Enchant creature",
                "Enchanted creature has base power and toughness 8/8 and has \"Whenever this creature attacks, you may tap target creature with power 8 or less.\"",
                "Umbra armor",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs4.creature_has_triggers = true;
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.statics.push(Static { scope: Scope::Attached, base_pt: Some((8, 8)), ..neutral_static() });
                let eight = Filter { creature_max_power: Some(8), ..CREATURE };
                may(d, When::EquippedAttacks, vec![eight], vec![Effect::Tap(0)]);
                d.umbra_armor = true;
            },
        ),
        // Airbend as Airbender Ascension's (pg_p3_misc); "any number" as Morningtide's Light's
        // twelve slots of one target word.
        "Appa, Steadfast Guardian" => s(
            &[
                "When Appa enters, airbend any number of other target nonland permanents you control.",
                "Whenever you cast a spell from exile, create a 1/1 white Ally creature token.",
            ],
            |d, t| {
                const UP_TO: u8 = 12;
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    controller: Controller::You,
                    other: true,
                    ..Filter::ANY
                };
                let effects = (0..UP_TO).map(|k| Effect::LaneLpPc(LpPcEffect::AirbendSlot(k))).collect();
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![yours; UP_TO as usize], effects) });
                let ally = Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 };
                on(d, When::YouCastSpellFromExile, vec![], vec![ally]);
            },
        ),
        // Awaken as Scatter to the Winds' (pg_c): a {4} kicker on {1}{B}{B}.
        "Ruinous Path" => s(&["Destroy target creature or planeswalker.", "Awaken 4\u{2014}{5}{B}{B}"], |d, _| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]);
            d.kicker = ManaCost::parse("{4}");
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, controller: Controller::You, ..Filter::ANY };
            d.kicked_spell = Some(Ability::new(
                vec![CREATURE_OR_PLANESWALKER, land],
                vec![Effect::Destroy(0), Effect::Awaken { slot: 1, n: 4 }],
            ));
        }),
        "Tanglepool Bridge" => s(&["This land enters tapped.", "{T}: Add {G} or {U}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
        }),
        "Sagu Mauler" => s(&["Morph {3}{G}{U}"], |d, _| {
            d.morph = ManaCost::parse("{3}{G}{U}");
        }),
        "Armistice" => s(&["{3}{W}{W}: You draw a card and target opponent gains 3 life."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            activated(d, "{3}{W}{W}", false, vec![opponent], vec![draw(1), Effect::GainLife { who: Who::TargetPlayer(0), n: 3 }]);
        }),
        // As Cascading Cataracts (pg_grow_r4_pa): the {5} ability activated at priority.
        "Crystal Quarry" => s(&["{T}: Add {C}.", "{5}, {T}: Add {W}{U}{B}{R}{G}."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let wubrg = Color::ALL.iter().map(|&color| Effect::AddMana { color, n: 1 }).collect();
            activated(d, "{5}", true, vec![], wubrg);
        }),
        // As Drake Haven (pg_d2): cycling discards the card, one discard trigger.
        "Faith of the Devoted" => s(
            &["Whenever you cycle or discard a card, you may pay {1}. If you do, each opponent loses 2 life and you gain 2 life."],
            |d, _| {
                let one = ManaCost::parse("{1}").expect("a mana cost");
                let effects = vec![
                    Effect::MayPay(one),
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                on(d, When::YouDiscard, vec![], effects);
            },
        ),
        // Super State's base 9/9 (pg_d3); Equip Hero as Wizard's Staff's Equip Wizard (pg_d2).
        "Hulkbuster Armor" => s(
            &["Equipped creature has base power and toughness 9/9 and has flying.", "Equip Hero {3}", "Equip {6}"],
            |d, _| {
                d.statics.push(Static { scope: Scope::Attached, base_pt: Some((9, 9)), keywords: Keywords::FLYING, ..neutral_static() });
                let hero = Filter { subtype: Some("Hero"), ..YOUR_CREATURE };
                let n = activated(d, "{3}", false, vec![hero], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{6}");
            },
        ),
        // Disguise as lane PC's (pg_lp_pc): morph's face-down cast, with ward {2} face down.
        "Nervous Gardener" => s(
            &[
                "Disguise {G}",
                "When this creature is turned face up, search your library for a land card with a basic land type, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{G}");
                d.lp_pc.disguise = true;
                let what = SearchFor::LandTypes { types: [true; 5], basic: false };
                on(d, When::TurnedFaceUp, vec![], vec![search(what, SearchTo::Hand)]);
            },
        ),
        // The Odd Acorn Gang's grant (blc_b), with Rummaging Goblin's ability (w2_l6).
        "Hollowhead Sliver" => s(&["Sliver creatures you control have \"{T}, Discard a card: Draw a card.\""], |d, _| {
            let a = Activated { tap: true, discard_any_card: true, ability: Ability::new(vec![], vec![draw(1)]), ..Activated::default() };
            d.subtype_you_control_has = Some(("Sliver", vec![a]));
        }),
        _ => None,
    }
}

pub const W3_L3_SCRIPTED: &[&str] = &[
    "Requisition Raid",
    "Octopus Umbra",
    "Appa, Steadfast Guardian",
    "Ruinous Path",
    "Tanglepool Bridge",
    "Sagu Mauler",
    "Armistice",
    "Crystal Quarry",
    "Faith of the Devoted",
    "Hulkbuster Armor",
    "Nervous Gardener",
    "Hollowhead Sliver",
];
