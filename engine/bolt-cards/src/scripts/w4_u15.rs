//! Cards push 4, lane U15: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u15.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpNEffect, T8Effect};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Inalla's five Wizards; any Zombie permanent, itself included (no {T}, so summoning sick ones too).
        "Gravespawn Sovereign" => s(
            &["Tap five untapped Zombies you control: Put target creature card from a graveyard onto the battlefield under your control."],
            |d, _| {
                let card = graveyard_cards(true, Controller::Any);
                let n = activated(d, "", false, vec![card], vec![Effect::Reanimate(0)]);
                let a = &mut d.activated[n];
                a.tap_named_permanent = Some(Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtype: Some("Zombie"),
                    controller: Controller::You,
                    ..Filter::ANY
                });
                a.tap_named_count = 5;
                a.tap_named_includes_source = true;
            },
        ),
        // The land look of w3_d5's Magecraft card, the rest in a random order.
        "Nessian Wanderer" => s(
            &["Constellation \u{2014} Whenever an enchantment you control enters, look at the top three cards of your library. You may reveal a land card from among them and put that card into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Land,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::EnchantmentYouControlEnters, vec![], vec![look]);
            },
        ),
        // The rad counters as Screeching Scorchbeast's (trigger 0: each player's rad trigger).
        "Megaton's Fate" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Disarm \u{2014} Destroy target artifact. Create four Treasure tokens.",
                "\u{2022} Detonate \u{2014} Megaton's Fate deals 8 damage to each creature. Each player gets four rad counters.",
            ],
            |d, t| {
                let treasures = Effect::CreateToken { who: Who::You, def: t.treasure, n: 4 };
                let rad = LpNEffect::GetRad { who: Who::You, each_player: true, n: 4, trigger: 0 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0), treasures]),
                        Ability::new(
                            vec![],
                            vec![damage(8, Recipient::EachCreature { without_flying: false }), Effect::LaneLpN(rad)],
                        ),
                    ],
                );
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        // Sunder Shaman's "that player controls", with the damage dealt as the amount.
        "Mordant Dragon" => s(
            &[
                "{1}{R}: This creature gets +1/+0 until end of turn.",
                "Whenever this creature deals combat damage to a player, you may have it deal that much damage to target creature that player controls.",
            ],
            |d, _| {
                activated(d, "{1}{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                let theirs = Filter { controller: Controller::Opponent, mp_that_player: true, ..CREATURE };
                may(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::DamageAmountTo(0)]);
            },
        ),
        // The planar vote as Path of the Ghosthunter's: no planar deck, so neither result does anything.
        "Path of the Enigma" => s(
            &[
                "Target player draws four cards.",
                "Will of the Planeswalkers \u{2014} Starting with you, each player votes for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or the vote is tied, chaos ensues.",
            ],
            |d, _| spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 4 }]),
        ),
        _ => None,
    }
}

pub const W4_U15_SCRIPTED: &[&str] = &[
    "Gravespawn Sovereign",
    "Nessian Wanderer",
    "Megaton's Fate",
    "Mordant Dragon",
    "Path of the Enigma",
];
