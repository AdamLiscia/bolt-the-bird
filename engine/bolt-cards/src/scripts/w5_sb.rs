//! Cards push 5, lane SB: post-rotation Standard cards (newest sets first), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_sb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cAEffect, W3cAMana, W3cAStat, W3cAWhat, W3cAWho};
use bolt_core::{LpPaEffect, W3cHCount, W3cHEffect, W3cHKinds, W4cTrigcondWhen};

/// Prepare (game/prepare.rs): the spell half, cast as a copy while prepared (as w3_s7's).
fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

/// "At the beginning of your upkeep, if this creature isn't prepared, it becomes prepared." (as
/// Stingerquill Voxmancer's: becoming prepared while prepared does nothing).
fn upkeep_prepared(d: &mut CardDef) {
    let prep = Effect::LaneLpPa(LpPaEffect::BecomePrepared);
    on(d, When::Upkeep { your_turn_only: true }, vec![], vec![prep]);
}

/// Omit Variables: "Mill three cards."
fn omit_variables() -> Ability {
    Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 3 }])
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Paradox Shaper // Omit Variables" => s(
            &[
                "At the beginning of your upkeep, if this creature isn't prepared, it becomes prepared.",
                "{2}: Put target card from your graveyard on the bottom of your library.",
            ],
            |d, _| {
                prepare(d, "Omit Variables", "{U/B}", omit_variables());
                upkeep_prepared(d);
                let card = graveyard_cards(false, Controller::You);
                activated(d, "{2}", false, vec![card], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        "Woodwork Prodigy // Soul Tether" => s(
            &["At the beginning of your upkeep, if this creature isn't prepared, it becomes prepared."],
            |d, t| {
                let wood = Effect::CreateToken { who: Who::You, def: t.grown("heartwood"), n: 1 };
                prepare(d, "Soul Tether", "{2}{R/G}", Ability::new(vec![], vec![wood]));
                upkeep_prepared(d);
            },
        ),
        "Theorix Metamage // Omit Variables" => s(
            &[
                "This creature enters prepared.",
                "Threshold — This creature gets +1/+0 and has flying as long as there are seven or more cards in your graveyard.",
            ],
            |d, _| {
                prepare(d, "Omit Variables", "{U/B}", omit_variables());
                d.prepare.enters_prepared = true;
                threshold(d, 1, 0, Keywords::FLYING);
            },
        ),
        "Vigorbloom Vanguard // Seed Suture" => s(
            &["This creature enters prepared.", "Each creature you control with a +1/+1 counter on it has vigilance."],
            |d, _| {
                let fx = vec![Effect::Counters { slot: 0, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                prepare(d, "Seed Suture", "{G/W}", Ability::new(vec![CREATURE], fx));
                d.prepare.enters_prepared = true;
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::VIGILANCE);
            },
        ),
        "Nighthowl Pursuer" => s(
            &["Ferocious — Whenever this creature attacks while you control a creature with power 4 or greater, this creature gets +2/+2 until end of turn."],
            |d, _| {
                let pump = Effect::PumpSelf { power: 2, toughness: 2 };
                conditional(d, When::Attacks, Condition::ControlPowerAtLeast(4), vec![], vec![pump]);
            },
        ),
        "The Chief Warg" => s(
            &["Ferocious — Whenever you attack while you control a creature with power 4 or greater, you draw a card and lose 1 life."],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::You, n: 1 };
                conditional(d, When::YouAttack, Condition::ControlPowerAtLeast(4), vec![], vec![draw(1), lose]);
            },
        ),
        // A mana ability: the color is asked as it resolves (as Glittering Stockpile's).
        "Loot, the Nexus" => s(
            &["{T}: Choose a color. Add one mana of that color for each different power among creatures you control."],
            |d, _| {
                let powers = N::Distinct(W3cAStat::Power, W3cAWho::You, W3cAWhat::CREATURE);
                activated(d, "", true, vec![], vec![W3cAEffect::Mana(powers, W3cAMana::OneColor).effect()]);
            },
        ),
        // Mode 1 returns the card as Investigative Journalism's (`Bounce` from a graveyard).
        "Fateshaper Aspirant" => s(
            &[
                "When this creature enters, choose one —",
                "• Return target legendary card from your graveyard to your hand.",
                "• Put a +1/+1 counter on target creature. It gains vigilance and indestructible until end of turn.",
            ],
            |d, _| {
                let legend = Filter { legendary_only: true, ..graveyard_cards(false, Controller::You) };
                let keep = Keywords::VIGILANCE.with(Keywords::INDESTRUCTIBLE);
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: keep }];
                let modes = vec![Ability::new(vec![legend], vec![Effect::Bounce(0)]), Ability::new(vec![CREATURE], grow)];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        // "Any number" is X, chosen from the +1/+1 counters there (as the storage lands' remove_x).
        "The Astonishing Ant-Man" => s(
            &[
                "Whenever you draw a card, put a +1/+1 counter on The Astonishing Ant-Man.",
                "{2}{G}, {T}, Remove any number of +1/+1 counters from The Astonishing Ant-Man: Create that many 1/1 green Insect creature tokens.",
            ],
            |d, t| {
                on(d, When::YouDraw, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let insects = W3cHEffect::Tokens { count: W3cHCount::X, def: t.grown("insect_1_1_green"), attacking: false };
                let n = activated(d, "{2}{G}", true, vec![], vec![Effect::LaneW3cH(insects)]);
                d.activated[n].w3c_h.remove_x = Some(W3cHKinds::PLUS);
            },
        ),
        // Attacking alone: you attack with exactly one creature.
        "Agent 13, Sharon Carter" => s(
            &["Whenever a creature you control attacks alone, investigate."],
            |d, t| {
                let alone = When::W4cTrigcond(W4cTrigcondWhen::YouAttackWithExactly(1));
                on(d, alone, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        "Elektra, Daughter of the Hand" => s(
            &["Sneak {1}{B}{B}", "When Elektra enters, destroy target creature an opponent controls with power 3 or less."],
            |d, _| {
                d.lp_pb.sneak = ManaCost::parse("{1}{B}{B}");
                let small = Filter { creature_max_power: Some(3), ..OPP_CREATURE };
                on(d, When::Enters, vec![small], vec![Effect::Destroy(0)]);
            },
        ),
        // The granted trigger as the Equipment's own (as Medic's Kitesail's); the choice is a mode.
        "Hunter's Axe" => s(
            &[
                "Equipped creature gets +2/+0 and has \"Whenever this creature attacks, it gains your choice of trample or deathtouch until end of turn.\"",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 2, 0, Keywords::NONE);
                let modes = vec![
                    Ability::new(vec![], vec![Effect::GrantAttached(Keywords::TRAMPLE)]),
                    Ability::new(vec![], vec![Effect::GrantAttached(Keywords::DEATHTOUCH)]),
                ];
                on_modal(d, When::EquippedAttacks, None, modes);
                equip(d, "{2}");
            },
        ),
        _ => None,
    }
}

pub const W5_SB_SCRIPTED: &[&str] = &[
    "Paradox Shaper // Omit Variables",
    "Woodwork Prodigy // Soul Tether",
    "Theorix Metamage // Omit Variables",
    "Vigorbloom Vanguard // Seed Suture",
    "Nighthowl Pursuer",
    "The Chief Warg",
    "Loot, the Nexus",
    "Fateshaper Aspirant",
    "The Astonishing Ant-Man",
    "Agent 13, Sharon Carter",
    "Elektra, Daughter of the Hand",
    "Hunter's Axe",
];
