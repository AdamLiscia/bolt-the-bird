//! Cards push 4, core lane cmdr3: precon commanders (game/w4c_cmdr3.rs in bolt-core).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_cmdr3.rs.

use bolt_core::effect::W3cKEffect;
use bolt_core::{
    GrowPcEffect, GrowPdEffect, LpPaEffect, W3cDAbilities, W3cDAbilityCost, W3cDAmount, W3cDCount,
    W3cDEffect, W3cDPermanents, W3cDSpells, W3cHCount, W3cHEffect, W3cHKinds, W4cBatchGroup,
    W4cBatchWhen, W4cCmdr3Effect, W4cCmdr3Ext, W4cCmdr3When, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who,
    W4cP1Whose,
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
        "Saheeli, the Gifted" => s(
            &[
                "+1: Create a 1/1 colorless Servo artifact creature token.",
                "+1: The next spell you cast this turn has affinity for artifacts.",
                "−7: For each artifact you control, create a token that's a copy of it. Those tokens gain haste. Exile those tokens at the beginning of the next end step.",
                "Saheeli, the Gifted can be your commander.",
            ],
            |d, t| {
                let servo = Effect::CreateToken { who: Who::You, def: t.servo, n: 1 };
                loyalty(d, 1, Ability::new(vec![], vec![servo]));
                let artifacts = W3cDCount::YouControl(W3cDPermanents::Artifacts);
                let affinity = Effect::LaneW3cD(W3cDEffect::SpellsThisTurnLess {
                    spells: W3cDSpells::Any,
                    amount: W3cDAmount::Per(artifacts, 1),
                    next: true,
                    fixed: false,
                });
                loyalty(d, 1, Ability::new(vec![], vec![affinity]));
                loyalty(d, -7, Ability::new(vec![], vec![lane(W4cCmdr3Effect::CopyEachArtifactUntilEndStep)]));
                // "can be your commander": a deck-building permission (bolt-cards `can_be_commander`).
            },
        ),
        "Abaddon the Despoiler" => s(
            &["Mark of Chaos Ascendant — During your turn, spells you cast from your hand with mana value X or less have cascade, where X is the total amount of life your opponents have lost this turn."],
            |d, _| {
                on(d, When::Never, vec![], vec![lane(W4cCmdr3Effect::CascadeByAmount)]);
                let n = d.triggers.len() - 1;
                ext(d).cascade_trigger = Some(n);
            },
        ),
        "Perrie, the Pulverizer" => s(
            &[
                "When Perrie enters, put a shield counter on target creature.",
                "Whenever Perrie attacks, target creature you control gains trample and gets +X/+X until end of turn, where X is the number of different kinds of counters among permanents you control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::LaneW3cK(W3cKEffect::ShieldCounterOnSlot(0))]);
                let trample = Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE };
                let pump = lane(W4cCmdr3Effect::PumpByCounterKinds { slot: 0 });
                on(d, When::Attacks, vec![YOUR_CREATURE], vec![trample, pump]);
            },
        ),
        "Kathril, Aspect Warper" => s(
            &["When Kathril enters, put a flying counter on any creature you control if a creature card in your graveyard has flying. Repeat this process for first strike, double strike, deathtouch, hexproof, indestructible, lifelink, menace, reach, trample, and vigilance. Then put a +1/+1 counter on Kathril for each counter put on a creature this way."],
            |d, _| on(d, When::Enters, vec![], vec![lane(W4cCmdr3Effect::KeywordCountersFromGraveyard)]),
        ),
        "Marath, Will of the Wild" => s(
            &[
                "Marath enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it.",
                "{X}, Remove X +1/+1 counters from Marath: Choose one —",
                "• Put X +1/+1 counters on target creature. X can't be 0.",
                "• Marath deals X damage to any target. X can't be 0.",
                "• Create an X/X green Elemental creature token. X can't be 0.",
            ],
            |d, t| {
                ext(d).enters_with_mana_spent = true;
                d.lp_pb.w3c_h.on = true; // its costs are lane H's (game/w3c_h.rs)
                let by_x = |e| Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::X, e });
                let def = t.grown("elemental_x_x_green");
                // The mode is chosen with the action: one ability each.
                let modes = [
                    (vec![CREATURE], by_x(&Effect::Counters { slot: 0, n: 1 })),
                    (vec![Filter::ANY], by_x(&Effect::Damage { amount: 1, kicked: None, to: Recipient::Target(0) })),
                    (vec![], Effect::LaneLpPa(LpPaEffect::CreateTokenXxX { def })),
                ];
                for (targets, e) in modes {
                    let n = activated(d, "{X}", false, targets, vec![e]);
                    d.activated[n].w3c_h.remove_x = Some(W3cHKinds::PLUS);
                }
            },
        ),
        "Aminatou, Veil Piercer" => s(
            &[
                "At the beginning of your upkeep, surveil 2.",
                "Each enchantment card in your hand has miracle. Its miracle cost is equal to its mana cost reduced by {4}.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 2 }]);
                on(d, When::Never, vec![], vec![lane(W4cCmdr3Effect::MiracleWindow)]);
                let n = d.triggers.len() - 1;
                ext(d).miracle_trigger = Some(n);
            },
        ),
        _ => None,
    }
}

fn lane(e: W4cCmdr3Effect) -> Effect {
    Effect::LaneW4cCmdr3(e)
}

/// The card's lane cmdr3 pieces.
fn ext(d: &mut CardDef) -> &mut W4cCmdr3Ext {
    d.mana_ext.w4c_cmdr3.get_or_insert_with(Default::default)
}

pub const W4_C_CMDR3_SCRIPTED: &[&str] = &[
    "Olivia, Opulent Outlaw",
    "Yasmin Khan",
    "Sam, Loyal Attendant",
    "Millicent, Restless Revenant",
    "Daxos the Returned",
    "Saheeli, the Gifted",
    "Abaddon the Despoiler",
    "Perrie, the Pulverizer",
    "Kathril, Aspect Warper",
    "Marath, Will of the Wild",
    "Aminatou, Veil Piercer",
];
