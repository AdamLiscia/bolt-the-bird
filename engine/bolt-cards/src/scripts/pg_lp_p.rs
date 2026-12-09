//! Playgroup decks, Mac lane P: Phenax, God of Deception's mill deck (NL 65), this lane's half.
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_p.rs.
//! Engine pieces: bolt-core/src/game/lp_p.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPEffect;

fn lpp(e: LpPEffect) -> Effect {
    Effect::LaneLpP(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Body Double" => s(
            &["You may have this creature enter as a copy of any creature card in a graveyard."],
            |d, _| d.lp_p.enters_as_copy_of_graveyard_creature = true,
        ),
        "Bonehoard" => s(
            &[
                "Living weapon",
                "Equipped creature gets +X/+X, where X is the number of creature cards in all graveyards.",
                "Equip {2}",
            ],
            |d, t| {
                // Living weapon (CR 702.92): a 0/0 black Phyrexian Germ, then attach to it.
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerCreatureCardInAllGraveyards);
                equip(d, "{2}");
            },
        ),
        "Breach the Multiverse" => s(
            &["Each player mills ten cards. For each player, choose a creature or planeswalker card in that player's graveyard. Put those cards onto the battlefield under your control. Then each creature you control becomes a Phyrexian in addition to its other types."],
            |d, _| spell(d, vec![], vec![lpp(LpPEffect::BreachTheMultiverse)]),
        ),
        "Captain N'ghathrod" => s(
            &[
                "Horrors you control have menace.",
                "Whenever a Horror you control deals combat damage to a player, that player mills that many cards.",
                "At the beginning of your end step, choose target artifact or creature card in an opponent's graveyard that was put there from their library this turn. Put it onto the battlefield under your control.",
            ],
            |d, _| {
                // The Captain is a Horror itself: the other Horrors, and this one.
                static_on(d, Scope::OtherYourSubtype("Horror"), false, Keywords::MENACE);
                static_on(d, Scope::This, false, Keywords::MENACE);
                let mill = lpp(LpPEffect::OpponentMillsAmount);
                on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Horror"), vec![], vec![mill]);
                let milled = Filter { milled_artifact_or_creature_this_turn: true, ..graveyard_cards(false, Controller::Opponent) };
                on(d, When::EndStep { your_turn_only: true }, vec![milled], vec![Effect::Reanimate(0)]);
            },
        ),
        "Charix, the Raging Isle" => s(
            &[
                "Spells your opponents cast that target Charix cost {2} more to cast.",
                "{3}: Charix gets +X/-X until end of turn, where X is the number of Islands you control.",
            ],
            |d, _| {
                d.lp_p.targeted_tax = 2;
                activated(d, "{3}", false, vec![], vec![lpp(LpPEffect::PlusXMinusXPerIsland)]);
            },
        ),
        "Cruel Somnophage // Can't Wake Up" => s(
            &[
                "Cruel Somnophage's power and toughness are each equal to the number of creature cards in all graveyards.",
                "Omen: Target player mills four cards.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::PerCreatureCardInAllGraveyards));
                omen(d, Ability::new(vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 4 }]));
                d.adventure = true;
            },
        ),
        "Deepmuck Desperado" => s(
            &["Whenever you commit a crime, each opponent mills three cards. This ability triggers only once each turn."],
            |d, _| {
                let mill = Effect::Mill { who: Who::EachOpponent, n: 3 };
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![mill]);
            },
        ),
        "Diluvian Primordial" => s(
            &["When this creature enters, for each opponent, you may cast up to one target instant or sorcery card from that player's graveyard without paying its mana cost. If a spell cast this way would be put into a graveyard, exile it instead."],
            |d, _| {
                // Per opponent, up to one target (lane PD's per-player slots; one in a 1v1 game).
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Opponent) };
                let effects = per_slot(card, |k| lpp(LpPEffect::MayCastSlotFreeExiledAfter(k)));
                let cast = up_to(per_player(card, bolt_core::LpPdSlot::EachUpTo), effects);
                d.triggers.push(Trigger { when: When::Enters, ability: cast });
            },
        ),
        "Dimir Doppelganger" => s(
            &["{1}{U}{B}: Exile target creature card from a graveyard. This creature becomes a copy of that card, except it has this ability."],
            |d, _| {
                let card = graveyard_cards(true, Controller::Any);
                let become_copy = lpp(LpPEffect::ExileSlotBecomeCopy(0));
                activated(d, "{1}{U}{B}", false, vec![card], vec![become_copy]);
                // The same ability again, which only a copy has (it keeps it): "except it has this
                // ability" (as Likeness Looter).
                let n = activated(d, "{1}{U}{B}", false, vec![card], vec![become_copy]);
                d.activated[n].copy_only = true;
                d.copy_keeps_abilities = true;
            },
        ),
        "Duskmantle Guildmage" => s(
            &[
                "{1}{U}{B}: Whenever a card is put into an opponent's graveyard from anywhere this turn, that player loses 1 life.",
                "{2}{U}{B}: Target player mills two cards.",
            ],
            |d, _| {
                activated(d, "{1}{U}{B}", false, vec![], vec![lpp(LpPEffect::CardsToOpponentsGraveyardDrainThisTurn)]);
                activated(d, "{2}{U}{B}", false, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        "Eater of the Dead" => s(
            &["{0}: If this creature is tapped, exile target creature card from a graveyard and untap this creature."],
            |d, _| {
                let card = graveyard_cards(true, Controller::Any);
                activated(d, "{0}", false, vec![card], vec![lpp(LpPEffect::IfTappedExileSlotAndUntap(0))]);
            },
        ),
        "Extract from Darkness" => s(
            &["Each player mills two cards. Then you put a creature card from a graveyard onto the battlefield under your control."],
            |d, _| spell(d, vec![], vec![lpp(LpPEffect::ExtractFromDarkness)]),
        ),
        "Fleet Swallower" => s(
            &["Whenever this creature attacks, target player mills half their library, rounded up."],
            |d, _| {
                let mill = lpp(LpPEffect::MillHalfLibraryRoundedUp(Who::TargetPlayer(0)));
                on(d, When::Attacks, vec![Filter::PLAYER], vec![mill]);
            },
        ),
        "King Macar, the Gold-Cursed" => s(
            &["Inspired \u{2014} Whenever King Macar becomes untapped, you may exile target creature. If you do, create a Gold token."],
            |d, t| {
                let gold = Effect::CreateToken { who: Who::You, def: t.gold, n: 1 };
                may(d, When::BecomesUntapped, vec![CREATURE], vec![Effect::Exile(0), gold]);
            },
        ),
        "Lazav, Dimir Mastermind" => s(
            &["Whenever a creature card is put into an opponent's graveyard from anywhere, you may have Lazav become a copy of that card, except its name is Lazav, Dimir Mastermind, it's legendary in addition to its other types, and it has hexproof and this ability."],
            |d, _| {
                // The trigger is fired from the card itself (game/lp_p.rs), so a copy keeps it; the
                // name and legendary are `copy_keeps_name`, hexproof is granted as it becomes one.
                d.lp_p.lazav = true;
                d.copy_keeps_name = true;
            },
        ),
        "Maddening Cacophony" => s(
            &[
                "Kicker {3}{U}",
                "Each opponent mills eight cards. If this spell was kicked, instead each opponent mills half their library, rounded up.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{3}{U}");
                spell(d, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 8 }]);
                let half = lpp(LpPEffect::MillHalfLibraryRoundedUp(Who::EachOpponent));
                d.kicked_spell = Some(Ability::new(vec![], vec![half]));
            },
        ),
        _ => None,
    }
}

pub const PG_LP_P_SCRIPTED: &[&str] = &[
    "Body Double",
    "Bonehoard",
    "Breach the Multiverse",
    "Captain N'ghathrod",
    "Charix, the Raging Isle",
    "Cruel Somnophage // Can't Wake Up",
    "Deepmuck Desperado",
    "Diluvian Primordial",
    "Dimir Doppelganger",
    "Duskmantle Guildmage",
    "Eater of the Dead",
    "Extract from Darkness",
    "Fleet Swallower",
    "King Macar, the Gold-Cursed",
    "Lazav, Dimir Mastermind",
    "Maddening Cacophony",
];
