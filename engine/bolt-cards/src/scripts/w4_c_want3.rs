//! Push 4 core, lane want3: new cards on bolt-core/src/game/w4c_want3.rs.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want3.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w4c_want3::{amount_to_player, W4cWant3Effect as Op, W4cWant3Ext};

fn op(e: Op) -> Effect {
    Effect::LaneW4cWant3(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "The Darkness Crystal" => s(
            &[
                "Black spells you cast cost {1} less to cast.",
                "If a nontoken creature an opponent controls would die, instead exile it and you gain 2 life.",
                "{4}{B}{B}, {T}: Put target creature card exiled with The Darkness Crystal onto the battlefield tapped under your control with two additional +1/+1 counters on it.",
            ],
            |d, _| {
                d.mana_ext.colored_spell_discount = Some(([false, false, true, false, false], 1));
                d.lp_pb.w4c_want3 = W4cWant3Ext { on: true, exiles_dying_gain: Some(2), ..W4cWant3Ext::default() };
                let exiled = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    w4c_want3_exiled_with: true,
                    ..Filter::ANY
                };
                let back = op(Op::ExiledCardEntersTapped { slot: 0, counters: 2 });
                activated(d, "{4}{B}{B}", true, vec![exiled], vec![back]);
            },
        ),
        "Electro, Assaulting Battery" => s(
            &[
                "You don't lose unspent red mana as steps and phases end.",
                "Whenever you cast an instant or sorcery spell, add {R}.",
                "When Electro leaves the battlefield, you may pay {X}. When you do, he deals X damage to target player.",
            ],
            |d, _| {
                d.lp_pb.w4c_want3 = W4cWant3Ext { on: true, keeps_red_mana: true, ..W4cWant3Ext::default() };
                let red = Effect::AddMana { color: Color::Red, n: 1 };
                on(d, When::YouCastInstantOrSorcery, vec![], vec![red]);
                let reflexive = d.triggers.len() + 1;
                on(d, When::LeavesBattlefield, vec![], vec![op(Op::MayPayXWhenYouDo(reflexive))]);
                d.triggers.push(Trigger { when: When::Never, ability: amount_to_player() });
            },
        ),
        "Summon: Knights of Round" => s(
            &[
                "I, II, III, IV — Create three 2/2 white Knight creature tokens.",
                "V — Ultimate End — Other creatures you control get +2/+2 until end of turn. Put an indestructible counter on each of them.",
            ],
            |d, t| {
                let knights = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white"), n: 3 };
                for n in 1..=4 {
                    chapter(d, n, Ability::new(vec![], vec![knights]));
                }
                let end = Op::OthersGetAndCounter { power: 2, toughness: 2, counter: Keywords::INDESTRUCTIBLE };
                chapter(d, 5, Ability::new(vec![], vec![op(end)]));
            },
        ),
        "Azog, Moria's Ruin" => s(
            &["When Azog enters, destroy up to one other target creature. Its controller amasses Goblins X, where X is that creature's power. If you controlled that creature, draw a card."],
            |d, t| {
                let another = Filter { other: true, ..CREATURE };
                let kill = Op::DestroyAndAmass { slot: 0, subtype: "Goblin", def: t.grown("goblin_army") };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![another], vec![op(kill)]) });
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT3_SCRIPTED: &[&str] = &[
    "The Darkness Crystal",
    "Electro, Assaulting Battery",
    "Summon: Knights of Round",
    "Azog, Moria's Ruin",
];
