//! Cards push 3, lane C_D: cards unlocked by this lane's piece: cost reductions and discounts
//! (bolt-core game/w3c_d.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_d.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    LpJEffect, W3cDAmount, W3cDCond, W3cDCount, W3cDEffect, W3cDPermanents, W3cDSpellCost, W3cDSpells,
    W3cDWhose,
};

/// "This spell costs {n} less to cast if ..."
fn less_if(d: &mut CardDef, n: u8, cond: W3cDCond) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(cond, n));
}

/// "This spell costs {n} less to cast for each ..."
fn less_per(d: &mut CardDef, n: u8, count: W3cDCount) {
    d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(count, n));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "This spell costs {N} less to cast ..." ----
        "Eris, Roar of the Storm" => s(
            &[
                "This spell costs {2} less to cast for each different mana value among instant and sorcery cards in your graveyard.",
                "Flying, prowess",
                "Whenever you cast your second spell each turn, create a 4/4 red Dragon Elemental creature token with flying and prowess.",
            ],
            |d, t| {
                less_per(d, 2, W3cDCount::InstantSorceryManaValuesInYourGraveyard);
                d.keywords = d.keywords.with(Keywords::FLYING);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                let def = t.grown("dragon_elemental_4_4_red_flying_prowess");
                on(d, When::YouCastSecondSpell, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        "Octavia, Living Thesis" => s(
            &[
                "This spell costs {8} less to cast if you have eight or more instant and/or sorcery cards in your graveyard.",
                "Ward {8}",
                "Magecraft — Whenever you cast or copy an instant or sorcery spell, target creature has base power and toughness 8/8 until end of turn.",
            ],
            |d, _| {
                less_if(d, 8, W3cDCond::InstantsSorceriesInYourGraveyard(8));
                d.ward = ManaCost::parse("{8}");
                let big = Effect::BasePtEot { slot: 0, power: 8, toughness: 8 };
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![CREATURE], vec![big]);
            },
        ),
        "Bitter Downfall" => s(
            &[
                "This spell costs {3} less to cast if it targets a creature that was dealt damage this turn.",
                "Destroy target creature. Its controller loses 2 life.",
            ],
            |d, _| {
                less_if(d, 3, W3cDCond::TargetsDamagedCreature);
                spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::LoseLife { who: Who::ControllerOf(0), n: 2 }]);
            },
        ),
        "Seeds of Renewal" => s(
            &["Undaunted", "Return up to two target cards from your graveyard to your hand. Exile Seeds of Renewal."],
            |d, _| {
                less_per(d, 1, W3cDCount::Opponents);
                let f = graveyard_cards(false, Controller::You);
                d.spell = Some(up_to(vec![f, f], vec![Effect::Bounce(0), Effect::Bounce(1), Effect::ExileSourceSpell]));
            },
        ),
        "Coastal Breach" => s(&["Undaunted", "Return all nonland permanents to their owners' hands."], |d, _| {
            less_per(d, 1, W3cDCount::Opponents);
            spell(d, vec![], vec![Effect::BounceAllExceptLandsAndSubtypes(&[])]);
        }),
        "Avatar of Woe" => s(
            &[
                "If there are ten or more creature cards total in all graveyards, this spell costs {6} less to cast.",
                "{T}: Destroy target creature. It can't be regenerated.",
            ],
            |d, _| {
                less_if(d, 6, W3cDCond::CreatureCardsInAllGraveyards(10));
                activated(d, "", true, vec![CREATURE], vec![Effect::DestroyNoRegen(0)]);
            },
        ),
        "Winged Words" => s(
            &["This spell costs {1} less to cast if you control a creature with flying.", "Draw two cards."],
            |d, _| {
                less_if(d, 1, W3cDCond::CreatureWithFlying);
                spell(d, vec![], vec![draw(2)]);
            },
        ),
        "Bolt Bend" => s(
            &[
                "This spell costs {3} less to cast if you control a creature with power 4 or greater.",
                "Change the target of target spell or ability with a single target.",
            ],
            |d, _| {
                less_if(d, 3, W3cDCond::CreatureWithPower(4));
                let one = Filter { single_target: true, abilities: true, ..SPELL };
                spell(d, vec![one], vec![Effect::ChangeTheTarget(0)]);
            },
        ),
        "Walking Skyscraper" => s(
            &[
                "This spell costs {1} less to cast for each modified creature you control.",
                "This creature has hexproof as long as it's untapped.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::YouControl(W3cDPermanents::ModifiedCreatures));
                d.lp_pd.hexproof_while_untapped = true;
            },
        ),
        "Lumbering Megasloth" => s(
            &[
                "This spell costs {1} less to cast for each counter among players and permanents.",
                "This creature enters tapped.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::CountersAmongPlayersAndPermanents);
                d.enters_tapped = true;
            },
        ),
        "Fast Forward" => s(
            &[
                "This spell costs {1} less to cast for each opponent you attacked this turn.",
                "Goad all creatures your opponents control.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::OpponentsYouAttackedThisTurn);
                spell(d, vec![], vec![Effect::LaneLpJ(LpJEffect::GoadEachCreatureOpponentsControl)]);
            },
        ),
        "Game Over" => s(
            &[
                "This spell costs {2} less to cast if a player's life total is less than or equal to half their starting life total.",
                "Destroy all creatures.",
            ],
            |d, _| {
                less_if(d, 2, W3cDCond::PlayerAtHalfLife);
                spell(d, vec![], vec![Effect::DestroyAllCreatures]);
            },
        ),
        "Tomik, Wielder of Law" => s(
            &[
                "Affinity for planeswalkers",
                "Whenever an opponent attacks with creatures, if two or more of those creatures are attacking you and/or planeswalkers you control, that opponent loses 3 life and you draw a card.",
            ],
            |d, _| {
                less_per(d, 1, W3cDCount::YouControl(W3cDPermanents::Planeswalkers));
                let lose = Effect::LoseLife { who: Who::ActivePlayer, n: 3 };
                on(d, When::OpponentAttacksWithAtLeastTwo, vec![], vec![lose, draw(1)]);
            },
        ),
        _ => None,
    }
}

pub const W3_C_D_SCRIPTED: &[&str] = &[
    "Eris, Roar of the Storm",
    "Octavia, Living Thesis",
    "Bitter Downfall",
    "Seeds of Renewal",
    "Coastal Breach",
    "Avatar of Woe",
    "Winged Words",
    "Bolt Bend",
    "Walking Skyscraper",
    "Lumbering Megasloth",
    "Fast Forward",
    "Game Over",
    "Tomik, Wielder of Law",
];
