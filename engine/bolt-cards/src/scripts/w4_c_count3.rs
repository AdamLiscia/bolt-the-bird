//! Cards push 4, core lane count3: life totals set or exchanged, the most lands, and the like, by
//! game/w4c_count3.rs. Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_count3.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W};
use bolt_core::game::w4c_count3::{
    W4cCount3Cond, W4cCount3Effect as E, W4cCount3Life as Life, W4cCount3Was as Was,
};
use bolt_core::LpPaEffect;

// Ready, waiting for another lane (claims kept):
// Profane Transfusion: [needs:token=X/X colorless Horror artifact creature] no branch has it
//   (`horror_x_artifact_colorless` is a Phyrexian Horror). The engine part is tested in game/w4c_count3.rs. Then:
//   d.lp_pb.distinct_player_targets = true;
//   let def = t.grown("<the token>");
//   let effects = vec![E::ExchangeLife { a: 0, b: 1 }.effect(), E::TokenLifeDifference { a: 0, b: 1, def }.effect()];
//   spell(d, vec![Filter::PLAYER, Filter::PLAYER], effects);
// Nicol Bolas, the Ravager: [needs:other] the back's "Put target creature or planeswalker card from a graveyard onto the
//   battlefield under your control": lane targets' `creature_or_planeswalker_card`. The rest is ready: `ExileSelfReturn`
//   transformed, and for −12 `E::ExileAllButBottom(0)` (tested in game/w4c_count3.rs).

const OPP_PLAYER: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

/// "[scope] get +1/+1 for each ...", continuously.
fn per(d: &mut CardDef, scope: Scope, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (1, 1, Some(n.scale()));
}

/// "Reconfigure [cost]" (CR 702.151), as in pg_p3_reconfig.rs.
fn reconfigure(d: &mut CardDef, cost: &str) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let attach = Effect::LaneLpPa(LpPaEffect::ReconfigureAttach(0));
    let n = activated(d, cost, false, vec![another], vec![attach]);
    d.activated[n].sorcery = true;
    let unattach = Effect::LaneLpPa(LpPaEffect::ReconfigureUnattach);
    let n = activated(d, cost, false, vec![], vec![unattach]);
    d.activated[n].sorcery = true;
    d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Arbiter of Knollridge" => s(
            &["When this creature enters, each player's life total becomes the highest life total among all players."],
            |d, _| {
                let level = E::LifeBecomes {
                    everyone: true,
                    to: Life::Highest,
                };
                on(d, When::Enters, vec![], vec![level.effect()]);
            },
        ),
        "Invincible Hymn" => s(
            &["Count the number of cards in your library. Your life total becomes that number."],
            |d, _| {
                let set = E::LifeBecomes {
                    everyone: false,
                    to: Life::YourLibrary,
                };
                spell(d, vec![], vec![set.effect()]);
            },
        ),
        "Liliana's Contract" => s(
            &[
                "When this enchantment enters, you draw four cards and you lose 4 life.",
                "At the beginning of your upkeep, if you control four or more Demons with different names, you win the game.",
            ],
            |d, _| {
                static DEMONS: W4cCount3Cond = W4cCount3Cond::DifferentNames { sub: "Demon", n: 4 };
                let lose = Effect::LoseLife { who: Who::You, n: 4 };
                on(d, When::Enters, vec![], vec![draw(4), lose]);
                let upkeep = When::Upkeep { your_turn_only: true };
                let four = Condition::LaneW4cCount3(&DEMONS);
                conditional(d, upkeep, four, vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Lion Sash" => s(
            &[
                "{W}: Exile target card from a graveyard. If it was a permanent card, put a +1/+1 counter on this permanent.",
                "Equipped creature gets +1/+1 for each +1/+1 counter on this Equipment.",
                "Reconfigure {2}",
            ],
            |d, _| {
                let exile = E::IfSlotWas {
                    slot: 0,
                    was: Was::PermanentCard,
                    first: &[Effect::Exile(0)],
                    then: &[Effect::CountersSelf { n: 1 }],
                };
                let card = graveyard_cards(false, Controller::Any);
                activated(d, "{W}", false, vec![card], vec![exile.effect()]);
                per(d, Scope::Attached, N::Source(Stat::PlusCounters));
                reconfigure(d, "{2}");
            },
        ),
        "Mister Negative" => s(
            &["Darkforce Inversion \u{2014} When Mister Negative enters, you may exchange life totals with target opponent. If you lost life this way, draw that many cards."],
            |d, _| {
                let swap = E::ExchangeLifeThenDrawLost(0).effect();
                may(d, When::Enters, vec![OPP_PLAYER], vec![swap]);
            },
        ),
        "Rescue, Pepper Potts" => s(
            &["When Rescue enters, return up to one other target artifact or creature you control to its owner's hand. If it was an artifact, put a +1/+1 counter on Rescue."],
            |d, _| {
                let other = Filter {
                    artifacts: true,
                    other: true,
                    ..YOUR_CREATURE
                };
                let bounce = E::IfSlotWas {
                    slot: 0,
                    was: Was::Artifact,
                    first: &[Effect::Bounce(0)],
                    then: &[Effect::CountersSelf { n: 1 }],
                };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![other], vec![bounce.effect()]),
                });
            },
        ),
        "Sisay, Weatherlight Captain" => s(
            &[
                "Sisay gets +1/+1 for each color among other legendary permanents you control.",
                "{W}{U}{B}{R}{G}: Search your library for a legendary permanent card with mana value less than Sisay's power, put that card onto the battlefield, then shuffle.",
            ],
            |d, _| {
                let legends = What {
                    legendary: true,
                    other: true,
                    ..What::ANY
                };
                per(d, Scope::This, N::ColorsAmong(W::You, legends));
                let search = E::SearchLegendaryPermanentBelowPower.effect();
                activated(d, "{W}{U}{B}{R}{G}", false, vec![], vec![search]);
            },
        ),
        "Tectonic Hellion" => s(
            &["Whenever this creature attacks, each player who controls the most lands sacrifices two lands of their choice."],
            |d, _| on(d, When::Attacks, vec![], vec![E::MostLandsSacrifice(2).effect()]),
        ),
        "The Endstone" => s(
            &[
                "Whenever you play a land or cast a spell, draw a card.",
                "At the beginning of your end step, your life total becomes half your starting life total, rounded up.",
            ],
            |d, _| {
                // A land is played only on its player's own turn (Burgeoning).
                conditional(d, When::PlayerPlaysLand, Condition::YourTurn, vec![], vec![draw(1)]);
                on(d, When::YouCast, vec![], vec![draw(1)]);
                let half = E::LifeBecomes {
                    everyone: false,
                    to: Life::HalfStartingUp,
                };
                let end = When::EndStep { your_turn_only: true };
                on(d, end, vec![], vec![half.effect()]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNT3_SCRIPTED: &[&str] = &[
    "Arbiter of Knollridge",
    "Invincible Hymn",
    "Liliana's Contract",
    "Lion Sash",
    "Mister Negative",
    "Rescue, Pepper Potts",
    "Sisay, Weatherlight Captain",
    "Tectonic Hellion",
    "The Endstone",
];
