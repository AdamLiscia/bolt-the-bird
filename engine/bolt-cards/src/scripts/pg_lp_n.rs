//! Playgroup decks, Mac lane N: Phenax, God of Deception (NL 65, mill), lane N's half.
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_n.rs.
//! Engine pieces: bolt-core/src/game/lp_n.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpNEffect, T8Effect};

/// "<scope> gets +X/+X" scaled by `scale` (power and toughness each `power`/`toughness` per count).
fn scaled(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, scale: Scale) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(scale));
}

fn lpn(e: LpNEffect) -> Effect {
    Effect::LaneLpN(e)
}

const OPP_PLAYER: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Memory Plunder" => s(
            &["You may cast target instant or sorcery card from an opponent's graveyard without paying its mana cost."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Opponent) };
                spell(d, vec![card], vec![lpn(LpNEffect::CastSlotFree(0))]);
            },
        ),
        "Mind Grind" => s(
            &["Each opponent reveals cards from the top of their library until they reveal X land cards, then puts all cards revealed this way into their graveyard. X can't be 0."],
            |d, _| {
                spell(d, vec![], vec![lpn(LpNEffect::OpponentsRevealUntilXLandsToGraveyard)]);
                d.zones.lpn_x_cant_be_zero = true;
            },
        ),
        "Mindcrank" => s(
            &["Whenever an opponent loses life, that player mills that many cards."],
            |d, _| on(d, When::OpponentLosesLife, vec![], vec![lpn(LpNEffect::OpponentMillsAmount)]),
        ),
        "Mirelurk Queen" => s(
            &[
                "When this creature enters, target player gets two rad counters.",
                "Whenever one or more nonland cards are milled, draw a card, then put a +1/+1 counter on this creature. This ability triggers only once each turn.",
            ],
            |d, _| {
                // Trigger 0 enters, 1 the mill trigger, 2 the rad trigger (as Nuclear Fallout's).
                let rad = lpn(LpNEffect::GetRad { who: Who::TargetPlayer(0), each_player: false, n: 2, trigger: 2 });
                on(d, When::Enters, vec![Filter::PLAYER], vec![rad]);
                let grow = vec![draw(1), Effect::CountersSelf { n: 1 }];
                on(d, When::LpNNonlandCardsMilledOnceEachTurn, vec![], grow);
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Mortivore" => s(
            &[
                "Mortivore's power and toughness are each equal to the number of creature cards in all graveyards.",
                "{B}: Regenerate this creature.",
            ],
            |d, _| {
                scaled(d, Scope::This, 1, 1, Scale::LpNCreatureCardsInAllGraveyards);
                activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Nighthowler" => s(
            &[
                "Bestow {2}{B}{B}",
                "This creature and enchanted creature each get +X/+X, where X is the number of creature cards in all graveyards.",
            ],
            |d, _| {
                // Bestow (CR 702.103), as Springheart Nantuko's.
                d.alt_cost = Some((ManaCost::parse("{2}{B}{B}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![Filter::CREATURE], vec![]));
                d.mana_ext.bestow = true;
                scaled(d, Scope::This, 1, 1, Scale::LpNCreatureCardsInAllGraveyards);
                scaled(d, Scope::Attached, 1, 1, Scale::LpNCreatureCardsInAllGraveyards);
            },
        ),
        "Phenax, God of Deception" => s(
            &[
                "As long as your devotion to blue and black is less than seven, Phenax isn't a creature.",
                "Creatures you control have \"{T}: Target player mills X cards, where X is this creature's toughness.\"",
            ],
            |d, _| {
                d.creature_unless_devotion = Some(([false, true, true, false, false], 7));
                let mill = vec![lpn(LpNEffect::TargetMillsSourceToughness(0))];
                let a = Activated { tap: true, ability: Ability::new(vec![Filter::PLAYER], mill), ..Activated::default() };
                d.zones.lpn_creatures_you_control_have = vec![a];
            },
        ),
        "Riddlekeeper" => s(
            &["Whenever a creature attacks you or a planeswalker you control, that creature's controller mills two cards."],
            |d, _| {
                // The attacker's controller is the active player.
                let mill = Effect::Mill { who: Who::ActivePlayer, n: 2 };
                on(d, When::LpNCreatureAttacksYou, vec![], vec![mill]);
            },
        ),
        "Screeching Scorchbeast" => s(
            &[
                "Whenever this creature attacks, each player gets two rad counters.",
                "Whenever one or more nonland cards are milled, you may create that many 2/2 black Zombie Mutant creature tokens. Do this only once each turn.",
            ],
            |d, t| {
                // Trigger 0 attacks, 1 the mill trigger, 2 the rad trigger (as Nuclear Fallout's).
                let rad = lpn(LpNEffect::GetRad { who: Who::You, each_player: true, n: 2, trigger: 2 });
                on(d, When::Attacks, vec![], vec![rad]);
                let tokens = lpn(LpNEffect::CreateAmountTokensOnceEachTurn { def: t.zombie_mutant });
                may(d, When::LpNNonlandCardsMilled, vec![], vec![tokens]);
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Sepulchral Primordial" => s(
            &["When this creature enters, for each opponent, you may put up to one target creature card from that player's graveyard onto the battlefield under your control."],
            |d, _| {
                // Per opponent, up to one target (lane PD's per-player slots; one in a 1v1 game).
                let card = graveyard_cards(true, Controller::Opponent);
                let ability = up_to(per_player(card, bolt_core::LpPdSlot::EachUpTo), per_slot(card, Effect::Reanimate));
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Sewer Nemesis" => s(
            &[
                "As this creature enters, choose a player.",
                "Sewer Nemesis's power and toughness are each equal to the number of cards in the chosen player's graveyard.",
                "Whenever the chosen player casts a spell, that player mills a card.",
            ],
            |d, _| {
                // 1v1: the chosen player is your opponent (mode 0) or you (mode 1), as Saskia's
                // `Decision::ChooseEnterMode`.
                // More than two players: after "an opponent", which one (game/mp_pd.rs).
                d.enter_modes = true;
                d.lp_pd.enter_mode_opponent_chosen = true;
                scaled(d, Scope::This, 1, 1, Scale::LpNCardsInChosenPlayersGraveyard);
                let opp = vec![Effect::LaneMpPd(bolt_core::MpPdEffect::ChosenOpponentCasterMills)];
                conditional(d, When::OpponentCasts, Condition::ChosenMode(0), vec![], opp);
                let you = vec![Effect::Mill { who: Who::You, n: 1 }];
                conditional(d, When::YouCast, Condition::ChosenMode(1), vec![], you);
            },
        ),
        "Terisian Mindbreaker" => s(
            &[
                "Whenever this creature attacks, defending player mills half their library, rounded up.",
                "Unearth {1}{U}{U}{U}",
            ],
            |d, _| {
                // The defending player (more than two players: game/mp_pd.rs).
                let mill = lpn(LpNEffect::MillHalfLibrary { who: Who::OpponentThatPlayer, round_up: true });
                on(d, When::Attacks, vec![], vec![mill]);
                let n = activated(d, "{1}{U}{U}{U}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Traumatize" => s(&["Target player mills half their library, rounded down."], |d, _| {
            let mill = lpn(LpNEffect::MillHalfLibrary { who: Who::TargetPlayer(0), round_up: false });
            spell(d, vec![Filter::PLAYER], vec![mill]);
        }),
        "Tree of Perdition" => s(
            &["{T}: Exchange target opponent's life total with this creature's toughness."],
            |d, _| {
                activated(d, "", true, vec![OPP_PLAYER], vec![lpn(LpNEffect::ExchangeLifeWithSourceToughness(0))]);
            },
        ),
        "Uchuulon" => s(
            &[
                "Uchuulon's power is equal to the number of Crabs, Oozes, and/or Horrors you control.",
                "Horrific Symbiosis \u{2014} At the beginning of your end step, exile up to one target creature card from an opponent's graveyard. If you do, create a token that's a copy of this creature.",
            ],
            |d, _| {
                scaled(d, Scope::This, 1, 0, Scale::LpNCrabsOozesHorrorsYouControl);
                let card = graveyard_cards(true, Controller::Opponent);
                let copy = vec![lpn(LpNEffect::ExileSlotThenCopySource(0))];
                let when = When::EndStep { your_turn_only: true };
                d.triggers.push(Trigger { when, ability: up_to(vec![card], copy) });
            },
        ),
        "Visions of Beyond" => s(
            &["Draw a card. If a graveyard has twenty or more cards in it, draw three cards instead."],
            |d, _| spell(d, vec![], vec![lpn(LpNEffect::DrawOneOrThreeIfAGraveyardHasTwenty)]),
        ),
        "Zellix, Sanity Flayer" => s(
            &[
                "Hive Mind \u{2014} Whenever a player mills one or more creature cards, you create a 1/1 black Horror creature token.",
                "{1}, {T}: Target player mills three cards.",
                "Choose a Background",
            ],
            |d, t| {
                // "Choose a Background" is a deck-building rule (`commander_deck_problems_for`).
                let horror = Effect::CreateToken { who: Who::You, def: t.horror_black, n: 1 };
                on(d, When::LpNPlayerMillsCreatureCards, vec![], vec![horror]);
                activated(d, "{1}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_N_SCRIPTED: &[&str] = &[
    "Memory Plunder",
    "Mind Grind",
    "Mindcrank",
    "Mirelurk Queen",
    "Mortivore",
    "Nighthowler",
    "Phenax, God of Deception",
    "Riddlekeeper",
    "Screeching Scorchbeast",
    "Sepulchral Primordial",
    "Sewer Nemesis",
    "Terisian Mindbreaker",
    "Traumatize",
    "Tree of Perdition",
    "Uchuulon",
    "Visions of Beyond",
    "Zellix, Sanity Flayer",
];
