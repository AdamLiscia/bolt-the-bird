//! Part 3, Mac lane PA: the missing cards of Adam's Marisi (NL 132, Marisi, Breaker of the Coil):
//! goad, combat restrictions and attack triggers. Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_p3_marisi.rs. Engine pieces: bolt-core/src/game/lp_pa.rs.

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "target enchantment that player controls": an opponent's (the damaged one, with more than two
/// players).
const THAT_PLAYERS_ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    controller: Controller::Opponent,
    lppa_about_controls: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ajani, Mentor of Heroes" => s(
            &[
                "+1: Distribute three +1/+1 counters among one, two, or three target creatures you control.",
                "+1: Look at the top four cards of your library. You may reveal an Aura, creature, or planeswalker card from among them and put it into your hand. Put the rest on the bottom of your library in any order.",
                "\u{2212}8: You gain 100 life.",
            ],
            |d, _| {
                let mut three = Ability::new(vec![YOUR_CREATURE; 3], vec![Effect::DividedCounters]);
                three.min_targets = Some(1);
                three.divide = 3;
                loyalty(d, 1, three);
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::LpPaAuraCreatureOrPlaneswalker,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::LpGuBottomAnyOrder,
                };
                loyalty(d, 1, Ability::new(vec![], vec![look]));
                loyalty(d, -8, Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 100 }]));
            },
        ),
        "Baeloth Barrityl, Entertainer" => s(
            &[
                "Creatures your opponents control with power less than Baeloth Barrityl's power are goaded.",
                "Whenever a goaded attacking or blocking creature dies, you create a Treasure token.",
                "Choose a Background",
            ],
            |d, t| {
                // "Choose a Background" is deck construction (a second commander).
                d.lp_pa.goads_lesser_power_opponents = true;
                d.lp_pa.goaded_combat_dies_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
            },
        ),
        "Bedlam" => s(&["Creatures can't block."], |d, _| {
            static_on(d, Scope::LpVEachCreature, false, Keywords::CANT_BLOCK)
        }),
        "Bothersome Quasit" => s(
            &[
                "Goaded creatures your opponents control can't block.",
                "Whenever you cast a noncreature spell, goad target creature an opponent controls.",
            ],
            |d, _| {
                d.lp_pa.goaded_opponents_cant_block = true;
                on(d, When::YouCastNoncreature, vec![OPP_CREATURE], vec![Effect::Goad(0)]);
            },
        ),
        "Gahiji, Honored One" => s(
            &["Whenever a creature attacks one of your opponents or a planeswalker an opponent controls, that creature gets +2/+0 until end of turn."],
            |d, _| {
                d.lp_pa.creature_attacks_your_opponent_trigger = Some(d.triggers.len());
                let it = Filter { triggering: true, ..CREATURE };
                on(d, When::Never, vec![it], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
            },
        ),
        "Geode Rager" => s(
            &["Landfall \u{2014} Whenever a land you control enters, goad each creature target player controls."],
            |d, _| on(d, When::LandYouControlEnters, vec![Filter::PLAYER], vec![lane(LpPaEffect::GoadAllOfSlotPlayer(0))]),
        ),
        "Kutzil, Malamet Exemplar" => s(
            &[
                "Your opponents can't cast spells during your turn.",
                "Whenever one or more creatures you control each with power greater than its base power deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.opponents_cant_cast_your_turn = true;
                d.lp_pa.pumped_creatures_hit_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        "Mirri, Weatherlight Duelist" => s(
            &[
                "Whenever Mirri attacks, each opponent can't block with more than one creature this combat.",
                "As long as Mirri is tapped, no more than one creature can attack you each combat.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![lane(LpPaEffect::OpponentsBlockWithOneThisCombat)]);
                d.lp_pa.one_attacker_at_you_while_tapped = true;
            },
        ),
        "Soltari Visionary" => s(
            &["Whenever this creature deals damage to a player, destroy target enchantment that player controls."],
            |d, _| {
                // Only an opponent: it can't damage you (shadow, attacking).
                on(d, When::DealsDamageToOpponent, vec![THAT_PLAYERS_ENCHANTMENT], vec![Effect::Destroy(0)]);
            },
        ),
        "Odric, Master Tactician" => s(
            &["Whenever Odric and at least three other creatures attack, you choose which creatures block this combat and how those creatures block."],
            |d, _| {
                d.lp_pa.chooses_blocks_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::YouChooseBlocksThisCombat)]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_marisi.rs`). Komainu Battle Armor is in
/// pg_p3_reconfig.rs. Covered by lane PC: Naya Charm.
pub const PG_P3_MARISI_SCRIPTED: &[&str] = &[
    "Ajani, Mentor of Heroes",
    "Baeloth Barrityl, Entertainer",
    "Bedlam",
    "Bothersome Quasit",
    "Gahiji, Honored One",
    "Geode Rager",
    "Kutzil, Malamet Exemplar",
    "Mirri, Weatherlight Duelist",
    "Odric, Master Tactician",
    "Soltari Visionary",
];
