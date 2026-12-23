//! Cards push 4, engine lane "tokpieces": cards whose tokens need an engine piece of their own
//! (bolt-core game/w4c_tokpieces.rs), and others those pieces cover.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_tokpieces.rs.

use super::*;

use bolt_core::{W4cRally, W4cTokEffect, W4cTokExt};

/// "Up to X target creatures": this many optional slots (at most X are chosen).
const UP_TO: usize = 12;

static ALL_ATTACK: W4cTokExt = W4cTokExt {
    rally: Some(W4cRally::All),
    crews_plus: 0,
    wants: "",
};

static ENCHANTED_PLAYERS_ATTACK: W4cTokExt = W4cTokExt {
    rally: Some(W4cRally::EnchantedPlayers),
    crews_plus: 0,
    wants: "",
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Old One Eye: ready once merged: lane tokens3 (its token, "tyranid_5_5_green"). Then add the
        // name to the list below and to the supported test, with a test that it enters with the token
        // (the graveyard trigger's own tests are in bolt-core game/w4c_tokpieces.rs):
        // "Old One Eye" => s(
        //     &[
        //         "Other creatures you control have trample.",
        //         "When Old One Eye enters, create a 5/5 green Tyranid creature token.",
        //         "Fast Healing — At the beginning of your first main phase, you may discard two cards. If you do, return this card from your graveyard to your hand.",
        //     ],
        //     |d, t| {
        //         static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
        //         let tyranid = Effect::CreateToken { who: Who::You, def: t.grown("tyranid_5_5_green"), n: 1 };
        //         on(d, When::Enters, vec![], vec![tyranid]);
        //         let heal = Effect::LaneW3cB(bolt_core::W3cBEffect::May {
        //             who: bolt_core::W3cBWho::You,
        //             act: bolt_core::W3cBAct::Discard(2),
        //             then: &[Effect::ReturnSelfToHand],
        //             otherwise: &[],
        //         });
        //         on(d, When::W4cTokFirstMainFromGraveyard, vec![], vec![heal]);
        //     },
        // ),
        "Goblin Spymaster" => s(
            &["At the beginning of each opponent's end step, that player creates a 1/1 red Goblin creature token with \"Creatures you control attack each combat if able.\""],
            |d, t| {
                let def = t.grown("goblin_1_1_red_attack_each_combat");
                let goblin = Effect::CreateToken { who: Who::ActivePlayer, def, n: 1 };
                let each_end = When::EndStep { your_turn_only: false };
                conditional(d, each_end, Condition::NotYourTurn, vec![], vec![goblin]);
            },
        ),
        "Rekindling Phoenix" => s(
            &["When this creature dies, create a 0/1 red Elemental creature token with \"At the beginning of your upkeep, sacrifice this token and return target card named Rekindling Phoenix from your graveyard to the battlefield. It gains haste until end of turn.\""],
            |d, t| {
                let def = t.grown("elemental_0_1_red_returns_rekindling_phoenix");
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        "Prodigy's Prototype" => s(
            &[
                "Whenever one or more Vehicles you control attack, create a 1/1 colorless Pilot creature token with \"This token crews Vehicles as though its power were 2 greater.\"",
                "Crew 2",
            ],
            |d, t| {
                let pilot = Effect::CreateToken { who: Who::You, def: t.grown("pilot_1_1_colorless_crews"), n: 1 };
                on(d, When::LpUYourSubtypeAttackCount("Vehicle"), vec![], vec![pilot]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // Two known limits. At most 12 targets are offered, even with a larger X (`UP_TO`; the engine's
        // "up to X" pattern). And a target that this sorcery may target but a red Aura can't enchant
        // (protection from enchantments, say) still gets its token, which then goes to the graveyard as
        // a state-based action; by CR 303.4 it wouldn't be created.
        "Smoke Spirits' Aid" => s(
            &["For each of up to X target creatures, create a red Aura enchantment token named Smoke Blessing attached to that creature. Those tokens have enchant creature and \"When enchanted creature dies, it deals 1 damage to its controller and you create a Treasure token.\""],
            |d, t| {
                let creature = Filter { up_to_x: true, ..CREATURE };
                let bless = W4cTokEffect::AuraOnEachTarget { def: t.grown("smoke_blessing") };
                d.spell = Some(up_to(vec![creature; UP_TO], vec![Effect::LaneW4cTok(bless)]));
            },
        ),
        "Thantis, the Warweaver" => s(
            &[
                "All creatures attack each combat if able.",
                "Whenever a creature attacks you or a planeswalker you control, put a +1/+1 counter on Thantis.",
            ],
            |d, _| {
                d.mana_ext.w4c_tok = Some(&ALL_ATTACK);
                on(d, When::LpNCreatureAttacksYou, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Curse of the Nightly Hunt" => s(
            &["Enchant player", "Creatures enchanted player controls attack each combat if able."],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                d.mana_ext.w4c_tok = Some(&ENCHANTED_PLAYERS_ATTACK);
            },
        ),
        _ => None,
    }
}

pub const W4_C_TOKPIECES_SCRIPTED: &[&str] = &[
    "Goblin Spymaster",
    "Rekindling Phoenix",
    "Prodigy's Prototype",
    "Smoke Spirits' Aid",
    "Thantis, the Warweaver",
    "Curse of the Nightly Hunt",
];
