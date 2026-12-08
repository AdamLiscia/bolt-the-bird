//! Lane PB: the wide sweep (f3, 2026-12-08): in-pool cards missing from the most NL decks. Engine
//! pieces in game/lp_pb.rs; tests in tests/pg_p3_wide.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rest in Peace" => s(
            &[
                "When this enchantment enters, exile all graveyards.",
                "If a card or token would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                let all = vec![
                    Effect::ExileGraveyard { who: Who::You },
                    Effect::ExileGraveyard {
                        who: Who::EachOpponent,
                    },
                ];
                on(d, When::Enters, vec![], all);
                d.lp_pb.all_graveyard_exiled = true;
            },
        ),
        "Leyline of the Void" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "If a card would be put into an opponent's graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.leyline = true;
                d.lp_pb.opponents_cards_exiled = true;
            },
        ),
        "Rule of Law" => s(
            &["Each player can't cast more than one spell each turn."],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
            },
        ),
        "Archon of Emeria" => s(
            &[
                "Each player can't cast more than one spell each turn.",
                "Nonbasic lands your opponents control enter tapped.",
            ],
            |d, _| {
                d.lp_pb.one_spell_each_turn = true;
                d.lp_pb.opponents_nonbasics_enter_tapped = true;
            },
        ),
        "Deafening Silence" => s(
            &["Each player can't cast more than one noncreature spell each turn."],
            |d, _| {
                d.lp_pb.one_noncreature_spell_each_turn = true;
            },
        ),
        "Monumental Henge" => s(
            &[
                "This land enters tapped unless you control a Plains.",
                "{T}: Add {W}.",
                "{2}{W}{W}, {T}: Look at the top five cards of your library. You may reveal a historic card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.enters_tapped_unless = Some(["Plains", "Plains"]);
                d.mana = Some(ManaSource::of(&[Color::White]));
                let look = Effect::LookAtTop { n: 5, pick: Pick::LpPbHistoric, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                activated(d, "{2}{W}{W}", true, vec![], vec![look]);
            },
        ),
        "Fire Nation Palace" => s(
            &[
                "This land enters tapped unless you control a basic land.",
                "{T}: Add {R}.",
                "{1}{R}, {T}: Target creature you control gains firebending 4 until end of turn.",
            ],
            |d, _| {
                d.enters_tapped_unless_basics = 1;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                // Trigger 0: firebending 4, "Whenever it attacks, add {R}{R}{R}{R}" (the mana empties
                // with the pool, as Ozai's firebending does).
                on(d, When::LpPbGrantedOnly, vec![], vec![Effect::AddMana { color: Color::Red, n: 4 }]);
                activated(d, "{1}{R}", true, vec![YOUR_CREATURE], vec![Effect::GrantAttackTrigger { slot: 0, trigger: 0 }]);
            },
        ),
        "Grafdigger's Cage" => s(
            &[
                "Creature cards in graveyards and libraries can't enter the battlefield.",
                "Players can't cast spells from graveyards or libraries.",
            ],
            |d, _| d.lp_pb.graveyard_library_cage = true,
        ),
        "Rundvelt Hordemaster" => s(
            &[
                "Other Goblins you control get +1/+1.",
                "Whenever this creature or another Goblin you control dies, exile the top card of your library. If it's a Goblin creature card, you may cast that card until the end of your next turn.",
            ],
            |d, _| {
                lord(d, "Goblin");
                let exile = lane(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: Some("Goblin") });
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Goblin"), vec![], vec![exile]);
            },
        ),
        "Scouring Swarm" => s(
            &[
                "Whenever you sacrifice a land, create a tapped token that's a copy of this creature if seven or more land cards are in your graveyard. Otherwise, create a tapped 1/1 black Insect creature token with flying.",
            ],
            |d, t| {
                on(d, When::YouSacrificeLand, vec![], vec![lane(LpPbEffect::SwarmToken { insect: t.insect })]);
            },
        ),
        _ => None,
    }
}

pub const PG_P3_WIDE_SCRIPTED: &[&str] = &[
    "Rest in Peace",
    "Leyline of the Void",
    "Rule of Law",
    "Archon of Emeria",
    "Deafening Silence",
];
