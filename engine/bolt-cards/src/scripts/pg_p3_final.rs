//! Part 3 (lane PD): the final sweep of in-pool cards (f3's list, 2026-12-08). Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_p3_final.rs. Engine pieces: bolt-core/src/game/lp_pd.rs.

use super::*;
use bolt_core::{EntryDoubler, LpPdEffect, Suppression};

fn lane(e: LpPdEffect) -> Effect {
    Effect::LaneLpPd(e)
}

const PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Life's Legacy" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Draw cards equal to the sacrificed creature's power.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![lane(LpPdEffect::DrawSacrificedPower)]);
            },
        ),
        "Nasty End" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Draw two cards. If the sacrificed creature was legendary, draw three cards instead.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![lane(LpPdEffect::DrawTwoThreeIfSacrificedLegendary)]);
            },
        ),
        "Kitchen Finks" => s(&["When this creature enters, you gain 2 life.", "Persist"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        "Woodfall Primus" => s(
            &["When this creature enters, destroy target noncreature permanent.", "Persist"],
            |d, _| {
                let noncreature = Filter { noncreature: true, ..PERMANENT };
                on(d, When::Enters, vec![noncreature], vec![Effect::Destroy(0)]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Bloodflow Connoisseur" => s(&["Sacrifice a creature: Put a +1/+1 counter on this creature."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Slate of Ancestry" => s(
            &["{4}, {T}, Discard your hand: Draw a card for each creature you control."],
            |d, _| {
                let n = activated(d, "{4}", true, vec![], vec![Effect::DrawPerCreatureYouControl]);
                d.activated[n].discard_hand = true;
            },
        ),
        "Fiend Hunter" => s(
            &[
                "When this creature enters, you may exile another target creature.",
                "When this creature leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                may(d, When::Enters, vec![other], vec![lane(LpPdEffect::ExileReturnWhenLeaves(0))]);
            },
        ),
        "Leonin Relic-Warder" => s(
            &[
                "When this creature enters, you may exile target artifact or enchantment.",
                "When this creature leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                may(d, When::Enters, vec![ARTIFACT_OR_ENCHANTMENT], vec![lane(LpPdEffect::ExileReturnWhenLeaves(0))]);
            },
        ),
        "Rocco, Cabaretti Caterer" => s(
            &["When Rocco enters, if you cast it, you may search your library for a creature card with mana value X or less, put it onto the battlefield, then shuffle."],
            |d, _| {
                // X as Rocco was cast (CR 107.3m), not the trigger's.
                let find = lane(LpPdEffect::SearchCreatureMvAtMostSourceX);
                let mut ability = Ability::new(vec![], vec![find]).optional();
                ability.condition = Some(Condition::CastIt);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Samwise the Stouthearted" => s(
            &["When Samwise enters, choose up to one target permanent card in your graveyard that was put there from the battlefield this turn. Return it to your hand. Then the Ring tempts you."],
            |d, _| {
                let f = Filter { permanent_cards: true, from_battlefield_this_turn: true, ..graveyard_cards(false, Controller::You) };
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![f], vec![Effect::Bounce(0), tempts]) });
            },
        ),
        "Torpor Orb" => s(&["Creatures entering don't cause abilities to trigger."], |d, _| {
            d.suppresses_triggers = Some(Suppression::CreaturesEntering);
        }),
        "Leonin Arbiter" => s(
            &["Players can't search libraries. Any player may pay {2} for that player to ignore this effect until end of turn."],
            |d, _| d.lp_pd.leonin_arbiter = true,
        ),
        "Sanctum Prelate" => s(
            &[
                "As this creature enters, choose a number.",
                "Noncreature spells with mana value equal to the chosen number can't be cast.",
            ],
            |d, _| {
                // The numbers offered: 0 to 10 (a spell above mana value 10 is rare enough).
                d.choose_number = Some((0, 10));
                d.lp_pd.sanctum_prelate = true;
            },
        ),
        "Kataki, War's Wage" => s(
            &["All artifacts have \"At the beginning of your upkeep, sacrifice this artifact unless you pay {1}.\""],
            |d, _| {
                // Each upkeep, the active player's artifacts ask in turn (Decision::PayUpkeep).
                let each = When::Upkeep { your_turn_only: false };
                on(d, each, vec![], vec![lane(LpPdEffect::KatakiUpkeep)]);
            },
        ),
        "Shield Sphere" => s(&["Whenever this creature blocks, put a -0/-1 counter on it."], |d, _| {
            on(d, When::Blocks, vec![], vec![lane(LpPdEffect::MinusToughnessCounterSelf)]);
        }),
        "Gandalf the White" => s(
            &[
                "You may cast legendary spells and artifact spells as though they had flash.",
                "If a legendary permanent or an artifact entering or leaving the battlefield causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| {
                d.lp_pd.gandalf = true;
                d.entering_triggers_again = Some(EntryDoubler::LegendaryOrArtifact);
            },
        ),
        "Tenuous Truce" => s(
            &[
                "Enchant opponent",
                "At the beginning of enchanted opponent's end step, you and that player each draw a card.",
                "When you attack enchanted opponent or a planeswalker they control or when they attack you or a planeswalker you control, sacrifice this Aura.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![]);
                let end = When::EndStep { your_turn_only: false };
                let draw = lane(LpPdEffect::YouAndEnchantedPlayerDraw);
                conditional(d, end, Condition::LpPdEnchantedPlayersTurn, vec![], vec![draw]);
                // Put on the stack by the engine when attackers are declared (lp_pd.rs).
                d.lp_pd.tenuous_truce = true;
                on(d, When::Never, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Ratadrabik of Urborg" => s(
            &[
                "Vigilance, ward {2}",
                "Other Zombies you control have vigilance.",
                "Whenever another legendary creature you control dies, create a token that's a copy of that creature, except it's not legendary and it's a 2/2 black Zombie in addition to its other colors and types.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                lord(d, "Zombie");
                let zombies = d.statics.last_mut().expect("the Zombie static");
                (zombies.power, zombies.toughness, zombies.keywords) = (0, 0, Keywords::VIGILANCE);
                // Put on the stack by the engine as the creature dies, the creature as `extra`.
                d.lp_pd.ratadrabik = true;
                on(d, When::Never, vec![], vec![lane(LpPdEffect::RatadrabikCopy)]);
            },
        ),
        "War of the Last Alliance" => s(
            &[
                "I, II \u{2014} Search your library for a legendary creature card, reveal it, put it into your hand, then shuffle.",
                "III \u{2014} Creatures you control gain double strike until end of turn. The Ring tempts you.",
            ],
            |d, _| {
                for n in [1, 2] {
                    let tutor = search(SearchFor::LpPdLegendaryCreature, SearchTo::Hand);
                    chapter(d, n, Ability::new(vec![], vec![tutor]));
                }
                let double = Effect::GrantAll { who: Who::You, keywords: Keywords::DOUBLE_STRIKE };
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                chapter(d, 3, Ability::new(vec![], vec![double, tempts]));
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts (one lane per card: `scripts::tests`).
pub const PG_P3_FINAL_SCRIPTED: &[&str] = &[
    "Life's Legacy",
    "Nasty End",
    "Kitchen Finks",
    "Woodfall Primus",
    "Bloodflow Connoisseur",
    "Slate of Ancestry",
    "Fiend Hunter",
    "Leonin Relic-Warder",
    "Rocco, Cabaretti Caterer",
    "Samwise the Stouthearted",
    "Torpor Orb",
    "Leonin Arbiter",
    "Sanctum Prelate",
    "Kataki, War's Wage",
    "Shield Sphere",
    "Gandalf the White",
    "Tenuous Truce",
    "Ratadrabik of Urborg",
    "War of the Last Alliance",
];
