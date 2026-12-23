//! Cards push 4, engine lane "skipslots": cards with several different "up to one target" words.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_skipslots.rs. Engine pieces: lane targets'
//! `W4cTargetsRule::skippable` (`No` goes on to the next word) and bolt-core game/w4c_skipslots.rs.

use super::*;

use bolt_core::{W3cECards, W4cSkipslotsEffect, W4cTargetsRule};

fn fx(e: W4cSkipslotsEffect) -> Effect {
    Effect::LaneW4cSkipslots(e)
}

/// "Up to one target A, up to one target B, ...": each word can be skipped by itself.
fn each_up_to_one(words: &[Filter], effects: Vec<Effect>) -> Ability {
    let w4c = W4cTargetsRule {
        skippable: true,
        ..W4cTargetsRule::NONE
    };
    up_to(words.iter().map(|&f| Filter { w4c, ..f }).collect(), effects)
}

/// "target [such a] card" in your graveyard.
fn your_card(w3ce: W3cECards) -> Filter {
    Filter {
        w3ce,
        ..graveyard_cards(false, Controller::You)
    }
}

/// No permanent at all: a base for one kind.
const NONE: Filter = Filter {
    artifacts: false,
    ..ARTIFACT
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Reconstruct History" => s(
            &[
                "Return up to one target artifact card, up to one target enchantment card, up to one target instant card, up to one target sorcery card, and up to one target planeswalker card from your graveyard to your hand.",
                "Exile Reconstruct History.",
            ],
            |d, _| {
                let words = [
                    W3cECards::Artifact,
                    W3cECards::Enchantment,
                    W3cECards::Instant,
                    W3cECards::Sorcery,
                    W3cECards::Planeswalker,
                ];
                let effects = vec![fx(W4cSkipslotsEffect::ReturnTargetsToHand), Effect::ExileSourceSpell];
                d.spell = Some(each_up_to_one(&words.map(your_card), effects));
            },
        ),
        "Chaotic Transformation" => s(
            &[
                "Exile up to one target artifact, up to one target creature, up to one target enchantment, up to one target planeswalker, and/or up to one target land. For each permanent exiled this way, its controller reveals cards from the top of their library until they reveal a card that shares a card type with it, puts that card onto the battlefield, then shuffles.",
            ],
            |d, _| {
                let words = [
                    ARTIFACT,
                    CREATURE,
                    Filter { enchantments: true, ..NONE },
                    Filter { planeswalkers: true, ..NONE },
                    Filter { lands: true, ..NONE },
                ];
                let effects = vec![fx(W4cSkipslotsEffect::ExileTargetsRevealSharing)];
                d.spell = Some(each_up_to_one(&words, effects));
            },
        ),
        "Don & Leo, Problem Solvers" => s(
            &[
                "At the beginning of your end step, exile up to one target artifact you control and up to one target creature you control. Then return them to the battlefield under their owners' control.",
            ],
            |d, _| {
                let words = [ARTIFACT.controlled_by(Controller::You), YOUR_CREATURE];
                let effects = vec![fx(W4cSkipslotsEffect::BlinkTargetsToOwners)];
                d.triggers.push(Trigger {
                    when: When::EndStep { your_turn_only: true },
                    ability: each_up_to_one(&words, effects),
                });
            },
        ),
        "The Spot, Living Portal" => s(
            &[
                "When The Spot enters, exile up to one target nonland permanent and up to one target nonland permanent card from a graveyard.",
                "When The Spot dies, put him on the bottom of his owner's library. If you do, return the exiled cards to their owners' hands.",
            ],
            |d, _| {
                let words = [
                    OPP_NONLAND.controlled_by(Controller::Any),
                    Filter { nonland_permanents: true, ..graveyard_cards(false, Controller::Any) },
                ];
                let effects = vec![fx(W4cSkipslotsEffect::ExileTargetsWithSource)];
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: each_up_to_one(&words, effects),
                });
                on(d, When::Dies, vec![], vec![fx(W4cSkipslotsEffect::BottomSourceReturnExiled)]);
            },
        ),
        "Rise from the Wreck" => s(
            &[
                "Return up to one target creature card, up to one target Mount card, up to one target Vehicle card, and up to one target creature card with no abilities from your graveyard to your hand.",
            ],
            |d, _| {
                let words = [
                    W3cECards::Creature,
                    W3cECards::Subtype("Mount"),
                    W3cECards::Subtype("Vehicle"),
                    W3cECards::CreatureWithoutAbilities, // lane ruxa
                ];
                let effects = vec![fx(W4cSkipslotsEffect::ReturnTargetsToHand)];
                d.spell = Some(each_up_to_one(&words.map(your_card), effects));
            },
        ),
        "Fang-Druid Summoner" => s(
            &[
                "When this creature enters, you may search your library and/or graveyard for a creature card with no abilities, reveal it, and put it into your hand. If you search your library this way, shuffle.",
            ],
            |d, _| {
                let what = W3cECards::CreatureWithoutAbilities; // lane ruxa
                let search = fx(W4cSkipslotsEffect::SearchLibraryOrGraveyardToHand(what));
                may(d, When::Enters, vec![], vec![search]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_SKIPSLOTS_SCRIPTED: &[&str] = &[
    "Reconstruct History",
    "Chaotic Transformation",
    "Don & Leo, Problem Solvers",
    "The Spot, Living Portal",
    "Rise from the Wreck",
    "Fang-Druid Summoner",
];
