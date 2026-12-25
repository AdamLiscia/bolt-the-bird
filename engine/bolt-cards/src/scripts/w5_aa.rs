//! Cards push 5, lane AA: the next most-used Commander cards (pool round 5), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_aa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// "Enchant creature" and the Aura's static (as w5_y's).
fn aura_creature(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
    attached(d, false, power, toughness, keywords);
}

/// A static on `scope`: +`power`/+`toughness` and `keywords`.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let s = d.statics.last_mut().expect("the static");
    s.power = power;
    s.toughness = toughness;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- batch 1 ----
        // As Ephemeral Shields (w3_l7) without convoke.
        "Withstand Death" => s(&["Target creature gains indestructible until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![grant(0, Keywords::INDESTRUCTIBLE)]);
        }),
        // Spawn as Skittering Invasion's (w3_l15).
        "Kozilek's Predator" => s(
            &["When this creature enters, create two 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let spawn = Effect::CreateToken { who: Who::You, def: t.eldrazi_spawn, n: 2 };
                on(d, When::Enters, vec![], vec![spawn]);
            },
        ),
        // "This creature or another Ally" as Seascape Aerialist (nl_na); the counters as Avenger of Zendikar's.
        "Kazuul Warlord" => s(
            &["Whenever this creature or another Ally you control enters, you may put a +1/+1 counter on each Ally creature you control."],
            |d, _| may(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![Effect::CountersOnYourSubtype("Ally")]),
        ),
        "Spidersilk Armor" => s(&["Creatures you control get +0/+1 and have reach."], |d, _| {
            anthem(d, Scope::YourCreatures, 0, 1, Keywords::REACH);
        }),
        // As Frantic Confrontation (w5_n).
        "Lunar Frenzy" => s(
            &["Target creature you control gets +X/+0 and gains first strike and trample until end of turn."],
            |d, _| {
                let pump = run(N::X, Do::Pump { on: On::Slot(0), power: 1, toughness: 0 });
                spell(d, vec![YOUR_CREATURE], vec![pump, grant(0, Keywords::FIRST_STRIKE.with(Keywords::TRAMPLE))]);
            },
        ),
        // As Darigaaz's Caldera (pg_d2).
        "Treva's Ruins" => s(
            &[
                "When this land enters, sacrifice it unless you return a non-Lair land you control to its owner's hand.",
                "{T}: Add {G}, {W}, or {U}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::ReturnNonSubtypeLandOrSacrificeSelf("Lair")]);
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White, Color::Blue]));
            },
        ),
        "Asha's Favor" => s(
            &["Enchant creature", "Enchanted creature has flying, first strike, and vigilance."],
            |d, _| {
                let k = Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::VIGILANCE);
                aura_creature(d, 0, 0, k);
            },
        ),
        "Fear" => s(&["Enchant creature", "Enchanted creature has fear."], |d, _| {
            aura_creature(d, 0, 0, Keywords::FEAR);
        }),
        // As Angelic Gift (week_wa).
        "Grisly Transformation" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature has intimidate."],
            |d, _| {
                aura_creature(d, 0, 0, Keywords::INTIMIDATE);
                on(d, When::Enters, vec![], vec![draw(1)]);
            },
        ),
        // As Treachery / Corrupted Conscience (pg_lp_q).
        "Mind Control" => s(&["Enchant creature", "You control enchanted creature."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            d.controls_enchanted = true;
        }),
        // As Elvish Mystic (pg_b).
        "Leaf Gilder" => s(&["{T}: Add {G}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Green]))),
        // ---- batch 2 ----
        // As Drix Fatemaker's static (w3_s11).
        "Crowned Ceratok" => s(&["Each creature you control with a +1/+1 counter on it has trample."], |d, _| {
            static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
        }),
        // Two slots with the same filter can't take the same creature (CR 115.3).
        "Dual Shot" => s(&["Dual Shot deals 1 damage to each of up to two target creatures."], |d, _| {
            let effects = vec![damage(1, Recipient::Target(0)), damage(1, Recipient::Target(1))];
            d.spell = Some(up_to(vec![CREATURE, CREATURE], effects));
        }),
        // Battalion as Frontline Medic's (w3_c_f).
        "Falcon, Joaquin Torres" => s(
            &["Battalion — Whenever Falcon and at least two other creatures attack, put a +1/+1 counter on him and scry 1."],
            |d, _| on(d, When::W3cFBattalion, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::Scry { n: 1 }]),
        ),
        "Urban Daggertooth" => s(
            &["Enrage — Whenever this creature is dealt damage, proliferate."],
            |d, _| on(d, When::DealtDamage, vec![], vec![Effect::Proliferate]),
        ),
        // As Diregraf Colossus's enters-with counters (w3_c_a).
        "Golgari Raiders" => s(
            &["Undergrowth — This creature enters with a +1/+1 counter on it for each creature card in your graveyard."],
            |d, _| d.subsystems.w3c_a.enters_counters = Some(N::Cards(W::You, What::CREATURE)),
        ),
        "Lionheart Glimmer" => s(
            &["Ward {2}", "Whenever you attack, creatures you control get +1/+1 until end of turn."],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                on(d, When::YouAttack, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
            },
        ),
        // As Dirgur Island Dragon's omen (scripts.rs).
        "Plunge into Winter" => s(&["Tap up to one target creature. Scry 1, then draw a card."], |d, _| {
            d.spell = Some(up_to(vec![CREATURE], vec![Effect::Tap(0), Effect::Scry { n: 1 }, draw(1)]));
        }),
        // The Pest as Beledros Witherbloom's (blc_b); the graveyard mode as Unite the Coalition's (w3_d3).
        "Callous Bloodmage" => s(
            &[
                "When this creature enters, choose one —",
                "• Create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
                "• You draw a card and you lose 1 life.",
                "• Exile target player's graveyard.",
            ],
            |d, t| {
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                let exile = Effect::ExileGraveyard { who: Who::TargetPlayer(0) };
                let modes = vec![
                    Ability::new(vec![], vec![pest]),
                    Ability::new(vec![], vec![draw(1), lose]),
                    Ability::new(vec![Filter::PLAYER], vec![exile]),
                ];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        // As Gnawing Vermin's (w5_s).
        "Desperate Bloodseeker" => s(&["When this creature enters, target player mills two cards."], |d, _| {
            on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
        }),
        // Foretell as w3_d3's.
        "Dwarven Reinforcements" => s(
            &["Create two 2/1 red Dwarf Berserker creature tokens.", "Foretell {1}{R}"],
            |d, t| {
                let def = t.grown("dwarf_berserker_2_1_red");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
                d.mana_ext.foretell = ManaCost::parse("{1}{R}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        _ => None,
    }
}

pub const W5_AA_SCRIPTED: &[&str] = &[
    "Withstand Death",
    "Kozilek's Predator",
    "Kazuul Warlord",
    "Spidersilk Armor",
    "Lunar Frenzy",
    "Treva's Ruins",
    "Asha's Favor",
    "Fear",
    "Grisly Transformation",
    "Mind Control",
    "Leaf Gilder",
    "Crowned Ceratok",
    "Dual Shot",
    "Falcon, Joaquin Torres",
    "Urban Daggertooth",
    "Golgari Raiders",
    "Lionheart Glimmer",
    "Plunge into Winter",
    "Callous Bloodmage",
    "Desperate Bloodseeker",
    "Dwarven Reinforcements",
];
