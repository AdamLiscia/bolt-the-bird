//! Part 3, family "Reanimation spells" (lane PB): "Return target creature card from your
//! graveyard to the battlefield" and its variants (~/bolt-handoff/merger/phase2/part3.json).
//! The card is the spell's target, so the caster chooses it (CR 601.2c); the engine never does.
//! Card text: assets/CMD_oracle.json. Tests: tests/pg_p3_reanimate.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

/// "target creature card from your graveyard"
const YOUR_CREATURE_CARD: Filter = graveyard_cards(true, Controller::You);

const RETURN: &str = "Return target creature card from your graveyard to the battlefield.";

/// "Return target creature card from your graveyard to the battlefield" with `counters` +1/+1
/// counters and `keywords` (keyword counters, CR 122.1b: kept as keywords while it's there).
fn return_with(d: &mut CardDef, counters: i32, keywords: Keywords) {
    let back = Effect::ReturnWith {
        slot: Some(0),
        counters,
        subtype: None,
        keywords,
    };
    spell(d, vec![YOUR_CREATURE_CARD], vec![back]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Rise Again" => s(&[RETURN], |d, _| spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::Reanimate(0)])),
        "Breath of Life" => s(&[RETURN], |d, _| spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::Reanimate(0)])),
        "Unburial Rites" => s(&[RETURN, "Flashback {3}{W}"], |d, _| {
            spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::Reanimate(0)]);
            d.flashback = ManaCost::parse("{3}{W}");
        }),
        "Late to Dinner" => s(&["Return target creature card from your graveyard to the battlefield. Create a Food token."], |d, t| {
            let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
            spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::Reanimate(0), food]);
        }),
        "Evil Reawakened" => s(
            &["Return target creature card from your graveyard to the battlefield with two additional +1/+1 counters on it."],
            |d, _| return_with(d, 2, Keywords::NONE),
        ),
        "Unbreakable Bond" => s(
            &["Return target creature card from your graveyard to the battlefield with a lifelink counter on it."],
            |d, _| return_with(d, 0, Keywords::LIFELINK),
        ),
        // ---- with the lane's core pieces (game/lp_pb.rs) ----
        "Persist" => s(
            &["Return target nonlegendary creature card from your graveyard to the battlefield with a -1/-1 counter on it."],
            |d, _| {
                let card = Filter { nonlegendary: true, ..YOUR_CREATURE_CARD };
                spell(d, vec![card], vec![Effect::LaneLpPb(LpPbEffect::ReanimateWithMinusCounter(0))]);
            },
        ),
        "Defy Death" => s(
            &["Return target creature card from your graveyard to the battlefield. If it's an Angel, put two +1/+1 counters on it."],
            |d, _| {
                let back = LpPbEffect::ReanimateIfSubtype { slot: 0, subtype: "Angel", counters: 2, tokens: None };
                spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::LaneLpPb(back)]);
            },
        ),
        "Return Upon the Tide" => s(
            &[
                "Return target creature card from your graveyard to the battlefield. If it's an Elf, create two 1/1 green Elf Warrior creature tokens.",
                "Foretell {3}{B}",
            ],
            |d, t| {
                let back = LpPbEffect::ReanimateIfSubtype { slot: 0, subtype: "Elf", counters: 0, tokens: Some((t.elf_warrior, 2)) };
                spell(d, vec![YOUR_CREATURE_CARD], vec![Effect::LaneLpPb(back)]);
                // Foretell (CR 702.143), as Behold the Multiverse.
                d.mana_ext.foretell = ManaCost::parse("{3}{B}");
                let n = activated(d, "{2}", false, vec![], vec![]);
                d.activated[n].foretell = true;
                d.activated[n].your_turn_only = true;
            },
        ),
        _ => None,
    }
}

pub const PG_P3_REANIMATE_SCRIPTED: &[&str] = &[
    "Rise Again",
    "Breath of Life",
    "Unburial Rites",
    "Late to Dinner",
    "Evil Reawakened",
    "Unbreakable Bond",
    "Persist",
    "Defy Death",
    "Return Upon the Tide",
];
