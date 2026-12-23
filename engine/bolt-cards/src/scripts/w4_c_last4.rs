//! Cards push 4, core lane last4: the last cards some precon decks lack, parked by lane becomes2 for
//! other lanes' pieces.
//! Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests: tests/w4_c_last4.rs.

use super::*;
use bolt_core::effect::{W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds};
use bolt_core::{
    W4cActcostPart, W4cActcostVerb, W4cActcostWhat, W4cBecomes2Static, W4cLast4Effect, W4cRestrictRule,
    W4cRestrictWhen, W4cRestrictWhich, W4cRestrictWho, W4cRestrictWhom, W4cRestrictWhose, W4C_LAST4_CELL,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Its own islandwalk is a keyword, so it can attack.
        "Stormtide Leviathan" => s(
            &[
                "All lands are Islands in addition to their other types.",
                "Creatures without flying or islandwalk can't attack.",
            ],
            |d, _| {
                d.zones.w4c_becomes2.static_ = Some(W4cBecomes2Static::LandsAreIslands);
                let without = W4cRestrictWhich::WithNone(Keywords::FLYING.with(Keywords::ISLANDWALK));
                let these = W4cRestrictWho::that(W4cRestrictWhose::Anyone, without);
                let rule = W4cRestrictRule::CantAttack(these, W4cRestrictWhom::Anyone);
                d.mana_ext
                    .w4c_restrict
                    .rules
                    .push((W4cRestrictWhen::Always, rule));
            },
        ),
        "Sephiroth, Fallen Hero" => s(
            &[
                "Jenova Cells — Whenever Sephiroth attacks, you may put a cell counter on target creature. Until end of turn, each modified creature you control has base power and toughness 7/5.",
                "The Reunion — {3}, Sacrifice a modified creature: Return this card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w4c_counters2.on = true; // the cell counter is a named kind
                const CELL: &[Effect] = &[Effect::LaneW3cH(W3cHEffect::Put {
                    on: W3cHFrom::Slot(0),
                    kind: W3cHKinds::One(W4C_LAST4_CELL),
                    n: 1,
                })];
                // The rest happens whether or not the counter is put.
                let may = Effect::LaneW3cH(W3cHEffect::May {
                    count: W3cHCount::Fixed(1),
                    at_least: 1,
                    then: CELL,
                });
                let base = Effect::LaneW4cLast4(W4cLast4Effect::ModifiedHaveBase {
                    power: 7,
                    toughness: 5,
                });
                on(d, When::Attacks, vec![CREATURE], vec![may, base]);
                const MODIFIED: W4cActcostWhat = W4cActcostWhat {
                    modified: true,
                    ..W4cActcostWhat::CREATURE
                };
                const COST: &[W4cActcostPart] = &[W4cActcostPart {
                    n: 1,
                    more: 0,
                    ways: &[(W4cActcostVerb::Sacrifice, MODIFIED)],
                }];
                let n = activated(d, "{3}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].w4c_actcost.parts = COST;
                d.activated[n].from_graveyard = true;
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts, for the tests.
pub const W4_C_LAST4_SCRIPTED: &[&str] = &["Stormtide Leviathan", "Sephiroth, Fallen Hero"];
