//! Cards push 4, core lane copy5: the last copy cards of the preconstructed decks (game/w4c_copy5.rs in
//! bolt-core). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_copy5.rs.

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    W3cCEffect, W3cObjs, W3cRider, W3cSpell, W3cThen, W3cTimes, W3cTokens, W4cC2Effect, W4cC2Only, W4cC2When,
    W4cCopy3Effect, W4cCopy5Effect, W4cCopy5When,
};

const fn fx(e: W4cCopy5Effect) -> Effect {
    Effect::LaneW4cCopy5(e)
}

const SPELL_CARD: Filter = Filter {
    spell_instant_or_sorcery: true,
    ..SPELL
};

/// "It's an artifact and it loses all other card types", with the subtypes of those types (CR 205.1a);
/// the supertypes stay.
fn only_artifact(d: &mut CardDef) {
    const ARTIFACT_TYPES: [&str; 14] = [
        "Blood",
        "Clue",
        "Equipment",
        "Food",
        "Fortification",
        "Gold",
        "Incubator",
        "Junk",
        "Lander",
        "Map",
        "Powerstone",
        "Spacecraft",
        "Treasure",
        "Vehicle",
    ];
    d.types = Types {
        artifact: true,
        legendary: d.types.legendary,
        snow: d.types.snow,
        ..Types::default()
    };
    d.changeling = false;
    d.subtypes.retain(|s| ARTIFACT_TYPES.contains(&s.as_str()));
}

/// "It's a colorless Eldrazi creature": those types and that color only; the supertypes stay.
fn colorless_eldrazi(d: &mut CardDef) {
    d.types = Types {
        creature: true,
        legendary: d.types.legendary,
        snow: d.types.snow,
        ..Types::default()
    };
    d.changeling = false;
    d.subtypes = vec!["Eldrazi".to_string()];
    d.colors = [false; 5];
}

/// "It has \"{X}: This creature has base power and toughness X/X.\""
fn gigantoplasm(d: &mut CardDef) {
    activated(
        d,
        "{X}",
        false,
        vec![],
        vec![fx(W4cCopy5Effect::BasePowerToughnessX)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Mirari" => s(
            &["Whenever you cast an instant or sorcery spell, you may pay {3}. If you do, copy that spell. You may choose new targets for the copy."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{3}").expect("cost"));
                let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatSpell { gains: None });
                on(d, When::W4cC2(W4cC2When::YouCastInstantOrSorcery), vec![], vec![pay, copy]);
            },
        ),
        "Uyo, Silent Prophet" => s(
            &["{2}, Return two lands you control to their owner's hand: Copy target instant or sorcery spell. You may choose new targets for the copy."],
            |d, _| {
                let n = activated(d, "{2}", false, vec![SPELL_CARD], vec![Effect::CopyTargetSpell(0)]);
                d.activated[n].return_land = true;
                d.activated[n].return_lands = 2;
            },
        ),
        "Prototype Portal" => s(
            &[
                "Imprint — When this artifact enters, you may exile an artifact card from your hand.",
                "{X}, {T}: Create a token that's a copy of the exiled card. X is the mana value of that card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![fx(W4cCopy5Effect::MayImprintArtifact)]);
                let n = activated(d, "", true, vec![], vec![fx(W4cCopy5Effect::CopyExiledCard)]);
                d.activated[n].exiled_card_x = true;
            },
        ),
        "Gigantoplasm" => s(
            &["You may have this creature enter as a copy of any creature on the battlefield, except it has \"{X}: This creature has base power and toughness X/X.\""],
            |d, _| d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(gigantoplasm)),
        ),
        "Skull Storm" => s(
            &[
                "When you cast this spell, copy it for each time you've cast your commander from the command zone this game.",
                "Each opponent sacrifices a creature of their choice. Each opponent who can't loses half their life, rounded up.",
            ],
            |d, _| {
                let copies = W3cCEffect::CopySpell {
                    of: W3cSpell::This,
                    n: W3cTimes::CommanderCasts,
                    rider: None,
                    gains: None,
                };
                on(d, When::YouCastThis, vec![], vec![Effect::LaneW3cC(copies)]);
                let effects = vec![
                    fx(W4cCopy5Effect::NoteWhoCantSacrificeCreature),
                    Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 },
                    fx(W4cCopy5Effect::TheyLoseHalfTheirLife),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Spelltwine" => s(
            &["Exile target instant or sorcery card from your graveyard and target instant or sorcery card from an opponent's graveyard. Copy those cards. Cast the copies if able without paying their mana costs. Exile Spelltwine."],
            |d, _| {
                let card = |whose| Filter { instant_or_sorcery: true, ..graveyard_cards(false, whose) };
                let targets = vec![card(Controller::You), card(Controller::Opponent)];
                spell(d, targets, vec![fx(W4cCopy5Effect::ExileTargetsCastCopies), Effect::LaneW4cCopy3(W4cCopy3Effect::ExileThisSpell)]);
            },
        ),
        "Nemesis Trap" => s(
            &[
                "If a white creature is attacking, you may pay {B}{B} rather than pay this spell's mana cost.",
                "Exile target attacking creature. Create a token that's a copy of that creature. Exile it at the beginning of the next end step.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{B}{B}").expect("cost"), 0));
                d.gr_pc.w4c_copy5.alt_cost_if_white_attacks = true;
                let attacker = Filter { attacking: true, ..CREATURE };
                let exile = W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: false };
                let token = W3cTokens { lki: true, then: W3cThen::ExileAtEnd, ..W3cTokens::of(W3cObjs::Slot(0)) };
                spell(d, vec![attacker], vec![Effect::LaneW3cC(exile), token.effect()]);
            },
        ),
        "Espers to Magicite" => s(
            &["Exile each opponent's graveyard. When you do, choose up to one target creature card exiled this way. Create a token that's a copy of that card, except it's an artifact and it loses all other card types."],
            |d, _| {
                spell(d, vec![], vec![fx(W4cCopy5Effect::ExileOpponentsGraveyardsThen(0))]);
                let exiled = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    w4c_c2: W4cC2Only::ExiledThisWay,
                    ..Filter::ANY
                };
                let token = W3cTokens { rider: Some(W3cRider(only_artifact)), ..W3cTokens::of(W3cObjs::Slot(0)) };
                d.triggers.push(Trigger { when: When::Never, ability: up_to(vec![exiled], vec![token.effect()]) });
            },
        ),
        "Benthic Anomaly" => s(
            &[
                "Devoid",
                "When you cast this spell, for each opponent, choose a creature that player controls. Create a token that's a copy of one of those creatures, except its power is equal to the total power of those creatures, its toughness is equal to the total toughness of those creatures, and it's a colorless Eldrazi creature.",
            ],
            |d, _| {
                d.colors = [false; 5]; // devoid (CR 702.114a)
                let copy = fx(W4cCopy5Effect::CopyOneOfEachOpponents(W3cRider(colorless_eldrazi)));
                on(d, When::YouCastThis, vec![], vec![copy]);
            },
        ),
        "Melek, Izzet Paragon" => s(
            &[
                "Play with the top card of your library revealed.",
                "You may cast instant and sorcery spells from the top of your library.",
                "Whenever you cast an instant or sorcery spell from your library, copy it. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.gr_pc.w4c_copy5.top_revealed = true;
                d.gr_pc.w4c_copy5.casts_top_instants_and_sorceries = true;
                let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatSpell { gains: None });
                on(d, When::W4cCopy5(W4cCopy5When::CastInstantOrSorceryFromLibrary), vec![], vec![copy]);
            },
        ),
        "Leori, Sparktouched Hunter" => s(
            &["Whenever Leori deals combat damage to a player, choose a planeswalker type. Until end of turn, whenever you activate an ability of a planeswalker of that type, copy that ability. You may choose new targets for the copies."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![fx(W4cCopy5Effect::ChoosePlaneswalkerType)]);
            },
        ),
        _ => None,
    }
}

/// Every card scripted here.
pub const W4_C_COPY5_SCRIPTED: &[&str] = &[
    "Mirari",
    "Uyo, Silent Prophet",
    "Prototype Portal",
    "Gigantoplasm",
    "Skull Storm",
    "Spelltwine",
    "Nemesis Trap",
    "Espers to Magicite",
    "Benthic Anomaly",
    "Melek, Izzet Paragon",
    "Leori, Sparktouched Hunter",
];
