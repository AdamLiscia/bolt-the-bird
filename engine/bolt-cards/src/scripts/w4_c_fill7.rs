//! Push 4 core, lane fill7: cards whose pieces lanes cond and tokens made (engine:
//! bolt-core/src/game/w4c_fill7.rs, w4c_cond.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill7.rs.

use super::*;
use bolt_core::{LpPbEffect, LpPbManaUse, W4cFill7Effect};
use bolt_core::{W4cCond as If, W4cCondCount as Count, W4cCondWho as Whose};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Queen Marchesa" => s(
            &[
                "When Queen Marchesa enters, you become the monarch.",
                "At the beginning of your upkeep, if an opponent is the monarch, create a 1/1 black Assassin creature token with deathtouch and haste.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                const THEIRS: If = If::AnOpponentIsMonarch;
                let assassin = t.grown("assassin_1_1_black_deathtouch_haste");
                let token = Effect::CreateToken { who: Who::You, def: assassin, n: 1 };
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::W4cCond(&THEIRS), vec![], vec![token]);
            },
        ),
        "Ian the Reckless" => s(
            &["Whenever Ian the Reckless attacks, if it's modified, you may have it deal damage equal to its power to you and any target."],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                const MODIFIED: If = If::SourceModified;
                let may = Effect::LaneLpPb(LpPbEffect::YouMay);
                let burn = Effect::LaneW4cFill7(W4cFill7Effect::DealPowerToYouAndTarget);
                conditional(d, When::Attacks, Condition::W4cCond(&MODIFIED), vec![Filter::ANY], vec![may, burn]);
            },
        ),
        "Shelinda, Yevon Acolyte" => s(
            &["Whenever another creature you control enters, put a +1/+1 counter on that creature if its power is less than Shelinda's power. Otherwise, put a +1/+1 counter on Shelinda."],
            |d, _| {
                d.mana_ext.w4c_cond.card = true;
                let grow = Effect::LaneW4cFill7(W4cFill7Effect::CounterOnSmallerElseSource);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![grow]);
            },
        ),
        "Kolvori, God of Kinship" => s(
            &[
                "As long as you control three or more legendary creatures, Kolvori gets +4/+2 and has vigilance.",
                "{1}{G}, {T}: Look at the top six cards of your library. You may reveal a legendary creature card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Back: As The Ringhart Crest enters, choose a creature type.",
                "Back: {T}: Add {G}. Spend this mana only to cast a creature spell of the chosen type or a legendary creature spell.",
            ],
            |d, _| {
                const LEGENDS: If = If::AtLeast(Whose::You, Count::LegendaryCreatures, 3);
                static_on(d, Scope::This, false, Keywords::VIGILANCE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (4, 2);
                st.condition = Some(StaticCondition::W4cCond(&LEGENDS));
                let look = Effect::LookAtTop {
                    n: 6,
                    pick: Pick::W4cFill7LegendaryCreature,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                activated(d, "{1}{G}", true, vec![], vec![look]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("The Ringhart Crest");
                b.choose_creature_type = true;
                b.mana = Some(ManaSource { colors: [false, false, false, false, true], ..ManaSource::default() });
                b.lp_pb.mana_only_for = Some(LpPbManaUse::W4cFill7ChosenTypeOrLegendaryCreatureSpell);
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL7_SCRIPTED: &[&str] = &[
    "Queen Marchesa",
    "Ian the Reckless",
    "Shelinda, Yevon Acolyte",
    "Kolvori, God of Kinship",
];
