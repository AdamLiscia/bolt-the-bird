//! Part 3, Mac lane PA: the wide sweep of unsupported CMD-pool cards (items 17-33, ranked by NL
//! decks missing them). Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_wide_pa.rs. Engine
//! pieces: bolt-core/src/game/lp_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Loreseeker's Stone" => s(
            &["{3}, {T}: Draw three cards. This ability costs {1} more to activate for each card in your hand."],
            |d, _| {
                let n = activated(d, "{3}", true, vec![], vec![draw(3)]);
                d.activated[n].lppa_more_per_card_in_hand = true;
            },
        ),
        "Gollum, Patient Plotter" => s(
            &[
                "When Gollum leaves the battlefield, the Ring tempts you.",
                "{B}, Sacrifice a creature: Return this card from your graveyard to your hand. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::LeavesBattlefield, vec![], vec![Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts)]);
                let n = activated(d, "{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
                let a = &mut d.activated[n];
                a.from_graveyard = true;
                a.sacrifice_creature = true;
                a.sorcery = true;
            },
        ),
        "Tithe Taker" => s(
            &[
                "During your turn, spells your opponents cast cost {1} more to cast and abilities your opponents activate cost {1} more to activate unless they're mana abilities.",
                "Afterlife 1",
            ],
            |d, t| {
                d.lp_pa.opp_tax_your_turn = 1;
                on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit_wb, n: 1 }]);
            },
        ),
        "Ba Sing Se" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {G}.",
                "{2}{G}, {T}: Earthbend 2. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped_unless_basics = 1;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let your_land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                let n = activated(d, "{2}{G}", true, vec![your_land], vec![lane(LpPaEffect::Earthbend { slot: 0, n: 2 })]);
                d.activated[n].sorcery = true;
                d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraTapped)]);
            },
        ),
        "Melira, Sylvok Outcast" => s(
            &[
                "You can't get poison counters.",
                "Creatures you control can't have -1/-1 counters put on them.",
                "Creatures your opponents control lose infect.",
            ],
            |d, _| d.lp_pa.melira = true,
        ),
        _ => None,
    }
}

/// Every card this module scripts (checked by `tests/pg_p3_wide_pa.rs`).
pub const PG_P3_WIDE_PA_SCRIPTED: &[&str] = &[
    "Loreseeker's Stone",
    "Gollum, Patient Plotter",
    "Tithe Taker",
    "Ba Sing Se",
    "Melira, Sylvok Outcast",
];
