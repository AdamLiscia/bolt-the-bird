//! Cards push 4, lane C_FILL8: five cards other lanes had left (bolt-core game/w4c_fill8.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill8.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{W4cC2Effect, W4cFill8Effect, W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who};

fn lane(e: W4cFill8Effect) -> Effect {
    Effect::LaneW4cFill8(e)
}

#[rustfmt::skip]
pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Both abilities are read as Sliver spells are cast.
        "Hatchery Sliver" => s(
            &["Replicate {1}{G}", "Each Sliver spell you cast has replicate. The replicate cost is equal to its mana cost."],
            |d, _| {
                d.mana_ext.w4c_fill8.replicate = ManaCost::parse("{1}{G}");
                d.mana_ext.w4c_fill8.slivers_have_replicate = true;
            },
        ),
        "Firja's Retribution" => s(
            &[
                "I — Create a 4/4 white Angel Warrior creature token with flying and vigilance.",
                "II — Until end of turn, Angels you control gain \"{T}: Destroy target creature with power less than this creature's power.\"",
                "III — Angels you control gain double strike until end of turn.",
            ],
            |d, t| {
                let def = t.grown("angel_warrior_4_4_white_flying_vigilance");
                chapter(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]));
                let to = W4cP2To::Each(W4cP2Who::yours("Angel"));
                let smaller = Filter { power_less_than_source: true, ..CREATURE };
                let destroy = W4cP2Gives::activated(Activated {
                    tap: true,
                    ability: Ability::new(vec![smaller], vec![Effect::Destroy(0)]),
                    ..Activated::default()
                });
                d.mana_ext.w4c_p2.gifts.push(("Firja's Retribution", destroy));
                let gain = W4cP2Effect::Give { to, gift: "Firja's Retribution", until: W4cP2Until::EndOfTurn };
                chapter(d, 2, Ability::new(vec![], vec![Effect::LaneW4cP2(gain)]));
                let double = W4cP2Effect::Pump { to, power: 0, toughness: 0, keywords: Keywords::DOUBLE_STRIKE };
                chapter(d, 3, Ability::new(vec![], vec![Effect::LaneW4cP2(double)]));
            },
        ),
        "Aragorn, King of Gondor" => s(
            &[
                "When Aragorn enters, you become the monarch.",
                "Whenever Aragorn attacks, up to one target creature can't block this turn. If you're the monarch, creatures can't block this turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let that = Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK };
                let ability = up_to(vec![CREATURE], vec![that, lane(W4cFill8Effect::IfMonarchNoBlocks)]);
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Defenders of Humanity" => s(
            &[
                "When this enchantment enters, create X 2/2 white Astartes Warrior creature tokens with vigilance.",
                "{X}{2}{W}, Exile this enchantment: Create X 2/2 white Astartes Warrior creature tokens with vigilance. Activate only if you control no creatures and only during your turn.",
            ],
            |d, t| {
                let def = t.grown("astartes_warrior_2_2_white_vigilance");
                d.mana_ext.w4c_fill8.remembers_x = true;
                on(d, When::Enters, vec![], vec![lane(W4cFill8Effect::CreateTokensEnteredX { def })]);
                let n = activated(d, "{X}{2}{W}", false, vec![], vec![Effect::CreateTokensX { def }]);
                d.activated[n].exile_self = true;
                d.activated[n].your_turn_only = true;
                d.activated[n].lpa_only_if = Some(Condition::LpPaControlNoCreatures);
            },
        ),
        // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
        "Ace, Fearless Rebel" => s(
            &[
                "Nitro-9 — Whenever Ace attacks, you may sacrifice an artifact. When you do, put a +1/+1 counter on Ace, then it fights up to one target creature defending player controls.",
                "Doctor's companion",
            ],
            |d, _| {
                let may = Effect::LaneW4cC2(W4cC2Effect::MaySacrificeArtifact);
                on(d, When::Attacks, vec![], vec![may, lane(W4cFill8Effect::WhenYouDo(1))]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                let ability = up_to(vec![theirs], vec![lane(W4cFill8Effect::CounterThenFight { slot: 0 })]);
                d.triggers.push(Trigger { when: When::Never, ability });
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL8_SCRIPTED: &[&str] = &[
    "Hatchery Sliver",
    "Firja's Retribution",
    "Aragorn, King of Gondor",
    "Defenders of Humanity",
    "Ace, Fearless Rebel",
];
