//! Cards push 4, core lane cmdr3: precon commanders (game/w4c_cmdr3.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cmdr3.rs.

use bolt_core::{
    GrowPcEffect, GrowPdEffect, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCount, W3cDPermanents,
    W4cBatchGroup, W4cBatchWhen, W4cCmdr3When, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose,
};

use super::*;

const OUTLAWS: W4cBatchWhen = W4cBatchWhen::one_or_more(W4cBatchGroup {
    subtypes: &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"],
    ..W4cBatchGroup::YOURS
});
/// "Another nontoken Spirit you control": Millicent is one herself, unless she's a token or no longer
/// a Spirit, which `W4cCmdr3When::HitsAPlayerNotAsNontoken` covers.
const NONTOKEN_SPIRIT: W4cBatchWhen = W4cBatchWhen::each(W4cBatchGroup {
    subtypes: &["Spirit"],
    token: Some(false),
    ..W4cBatchGroup::YOURS
});

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Olivia, Opulent Outlaw" => s(
            &[
                "Whenever one or more outlaws you control deal combat damage to a player, create a Treasure token.",
                "{3}, Sacrifice two Treasures: Put two +1/+1 counters on each creature you control. Activate only as a sorcery.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::W4cBatch(&OUTLAWS), vec![], vec![treasure]);
                let n = activated(d, "{3}", false, vec![], vec![Effect::CountersAll { who: Who::You, n: 2 }]);
                d.activated[n].sacrifice_subtype = Some("Treasure");
                d.activated[n].sacrifice_subtype_count = 2;
                d.activated[n].sorcery = true;
            },
        ),
        "Yasmin Khan" => s(
            &["{T}: Exile the top card of your library. Until your next end step, you may play it.", "Doctor's companion"],
            |d, _| {
                // "Doctor's companion" is a deck-building rule (CR 702.124m), nothing in play.
                let top = Effect::GrowPc(GrowPcEffect::ExileTopPlayableUntilNextEndStep);
                activated(d, "", true, vec![], vec![top]);
            },
        ),
        "Sam, Loyal Attendant" => s(
            &[
                "Partner with Frodo, Adventurous Hobbit",
                "At the beginning of combat on your turn, create a Food token.",
                "Activated abilities of Foods you control cost {1} less to activate.",
            ],
            |d, t| {
                // Partner with (CR 702.124j): the target player searches their own library.
                let find = Effect::SlotPlayerSearches {
                    slot: 0,
                    what: SearchFor::Named(&["Frodo, Adventurous Hobbit"]),
                    to: SearchTo::Hand,
                };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                on(d, When::BeginCombatYourTurn, vec![], vec![food]);
                let foods = W3cDAbilities::W4cCmdr3OfSubtype("Food");
                let less = W3cDAbilityCost::less(foods, W3cDAmount::Flat(1));
                d.mana_ext.w3c_d.ability_costs.push(less);
            },
        ),
        "Millicent, Restless Revenant" => s(
            &[
                "Affinity for Spirits",
                "Whenever Millicent or another nontoken Spirit you control dies or deals combat damage to a player, create a 1/1 white Spirit creature token with flying.",
            ],
            |d, t| {
                let spirits = W3cDCount::YouControl(W3cDPermanents::Subtype("Spirit"));
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(spirits, 1));
                let made = || vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }];
                let dies = W4cP1When::new(
                    W4cP1Event::Dies,
                    W4cP1Who::ThisOrAnother,
                    W4cP1Whose::You,
                    &[W4cP1Was::Subtype("Spirit"), W4cP1Was::Nontoken],
                );
                on(d, When::LaneW4cP1(dies), vec![], made());
                on(d, When::W4cBatch(&NONTOKEN_SPIRIT), vec![], made());
                let as_token = W4cCmdr3When::HitsAPlayerNotAsNontoken("Spirit");
                on(d, When::W4cCmdr3(as_token), vec![], made());
            },
        ),
        "Daxos the Returned" => s(
            &[
                "Whenever you cast an enchantment spell, you get an experience counter.",
                "{1}{W}{B}: Create a white and black Spirit enchantment creature token. It has \"This creature's power and toughness are each equal to the number of experience counters you have.\"",
            ],
            |d, t| {
                on(d, When::YouCastEnchantment, vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter)]);
                let def = t.grown("spirit_white_black_experience");
                activated(d, "{1}{W}{B}", false, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_CMDR3_SCRIPTED: &[&str] = &[
    "Olivia, Opulent Outlaw",
    "Yasmin Khan",
    "Sam, Loyal Attendant",
    "Millicent, Restless Revenant",
    "Daxos the Returned",
];
