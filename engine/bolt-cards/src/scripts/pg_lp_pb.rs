//! Playgroup decks, Mac lane PB: the missing cards of DonSpider's The Lich King (NL 138) and
//! Spr3adsh33t's Wheel of Snakes (NL 82). Conventions: docs/lane-brief.md. Card text:
//! assets/CMD_oracle.json. Tests: tests/pg_lp_pb.rs. Engine pieces: bolt-core/src/game/lp_pb.rs.
//! "That player" in a trigger about another player (who drew, discarded, cast) is
//! `CardDef::mp_pb.that_player` (game/mp_pb.rs), so each card is right at any number of seats.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

fn lane(e: LpPbEffect) -> Effect {
    Effect::LaneLpPb(e)
}

/// "Each player draws a card."
fn each_player_draws() -> Vec<Effect> {
    vec![
        Effect::Draw {
            who: Who::ActivePlayer,
            n: 1,
        },
        Effect::Draw {
            who: Who::NonActivePlayers,
            n: 1,
        },
    ]
}

/// "Cycling {cost}": "{cost}, Discard this card: Draw a card." from your hand.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "Whenever an opponent draws a card, ... deals `n` damage to that player."
fn ping_drawing_opponent(d: &mut CardDef, n: i32) {
    on(
        d,
        When::OpponentDraws,
        vec![],
        vec![damage(n, Recipient::EachOpponent)],
    );
    d.mp_pb.that_player = true; // "that player": the opponent who drew
}

/// "target player or planeswalker"
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- DonSpider's The Lich King (NL 138) ----
        "Magus of the Wheel" => s(
            &["{1}{R}, {T}, Sacrifice this creature: Each player discards their hand, then draws seven cards."],
            |d, _| {
                let n = activated(d, "{1}{R}", true, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Reforge the Soul" => s(
            &["Each player discards their hand, then draws seven cards.", "Miracle {1}{R}"],
            |d, _| {
                spell(d, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)]);
                // CR 702.94: the reveal and the cast are the owner's choices (game/lp_ns.rs).
                d.lp_ns.miracle = ManaCost::parse("{1}{R}");
                on(d, When::LpNsMiracle, vec![], vec![Effect::LaneLpNs(bolt_core::LpNsEffect::MiracleCastWindow)]);
            },
        ),
        "Windfall" => s(
            &["Each player discards their hand, then draws cards equal to the greatest number of cards a player discarded this way."],
            |d, _| spell(d, vec![], vec![lane(LpPbEffect::DiscardHandsDrawGreatest)]),
        ),
        "Jace's Archivist" => s(
            &["{U}, {T}: Each player discards their hand, then draws cards equal to the greatest number of cards a player discarded this way."],
            |d, _| {
                activated(d, "{U}", true, vec![], vec![lane(LpPbEffect::DiscardHandsDrawGreatest)]);
            },
        ),
        "Megrim" => s(&["Whenever an opponent discards a card, this enchantment deals 2 damage to that player."], |d, _| {
            // Slot 0 is the discarded card (not a target).
            let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
            on(d, When::OpponentDiscards, vec![that], vec![damage(2, Recipient::EachOpponent)]);
            d.mp_pb.that_player = true; // the opponent who discarded
        }),
        "Nekusar, the Mindrazer" => s(
            &[
                "At the beginning of each player's draw step, that player draws an additional card.",
                "Whenever an opponent draws a card, Nekusar deals 1 damage to that player.",
            ],
            |d, _| {
                on(d, When::EachDrawStep, vec![], vec![Effect::ActivePlayerDraws(1)]);
                ping_drawing_opponent(d, 1);
            },
        ),
        "Spiteful Visions" => s(
            &[
                "At the beginning of each player's draw step, that player draws an additional card.",
                "Whenever a player draws a card, this enchantment deals 1 damage to that player.",
            ],
            |d, _| {
                on(d, When::EachDrawStep, vec![], vec![Effect::ActivePlayerDraws(1)]);
                on(d, When::YouDraw, vec![], vec![damage(1, Recipient::You)]);
                ping_drawing_opponent(d, 1);
            },
        ),
        "Phyrexian Tyranny" => s(
            &["Whenever a player draws a card, that player loses 2 life unless they pay {2}."],
            |d, _| {
                on(d, When::YouDraw, vec![], vec![lane(LpPbEffect::LoseTwoUnlessPayTwo { you: true })]);
                on(d, When::OpponentDraws, vec![], vec![lane(LpPbEffect::LoseTwoUnlessPayTwo { you: false })]);
            },
        ),
        "Kederekt Parasite" => s(
            &["Whenever an opponent draws a card, if you control a red permanent, you may have this creature deal 1 damage to that player."],
            |d, _| {
                let ping = vec![lane(LpPbEffect::YouMay), damage(1, Recipient::EachOpponent)];
                conditional(d, When::OpponentDraws, Condition::LpPbControlRedPermanent, vec![], ping);
                d.mp_pb.that_player = true; // the opponent who drew
            },
        ),
        "Niv-Mizzet, the Firemind" => s(
            &["Whenever you draw a card, Niv-Mizzet deals 1 damage to any target.", "{T}: Draw a card."],
            |d, _| {
                on(d, When::YouDraw, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
                activated(d, "", true, vec![], vec![draw(1)]);
            },
        ),
        "The Locust God" => s(
            &[
                "Whenever you draw a card, create a 1/1 blue and red Insect creature token with flying and haste.",
                "{2}{U}{R}: Draw a card, then discard a card.",
                "When The Locust God dies, return it to its owner's hand at the beginning of the next end step.",
            ],
            |d, t| {
                on(d, When::YouDraw, vec![], vec![Effect::CreateToken { who: Who::You, def: t.insect_ur_flying_haste, n: 1 }]);
                activated(d, "{2}{U}{R}", false, vec![], vec![draw(1), discard(1)]);
                on(d, When::Dies, vec![], vec![Effect::ReturnSelfFromGraveyardToHandAtNextEnd]);
            },
        ),
        "Waste Not" => s(
            &[
                "Whenever an opponent discards a creature card, create a 2/2 black Zombie creature token.",
                "Whenever an opponent discards a land card, add {B}{B}.",
                "Whenever an opponent discards a noncreature, nonland card, draw a card.",
            ],
            |d, t| {
                // One trigger for each discard; the discarded card (slot 0) picks which of the
                // three it is, as exactly one of them triggers.
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::OpponentDiscards, vec![that], vec![lane(LpPbEffect::WasteNot { zombie: t.zombie })]);
            },
        ),
        "Iron Maiden" => s(
            &["At the beginning of each opponent's upkeep, this artifact deals X damage to that player, where X is the number of cards in their hand minus 4."],
            |d, _| {
                let maiden = vec![lane(LpPbEffect::DamageActivePlayerHandMinusFour)];
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::NotYourTurn, vec![], maiden);
            },
        ),
        "Molten Psyche" => s(
            &[
                "Each player shuffles the cards from their hand into their library, then draws that many cards.",
                "Metalcraft — If you control three or more artifacts, Molten Psyche deals damage to each opponent equal to the number of cards that player has drawn this turn.",
            ],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![lane(LpPbEffect::ShuffleHandsDrawThatMany), lane(LpPbEffect::MetalcraftDamagePerCardsDrawn)],
                )
            },
        ),
        "Nightscape Familiar" => s(
            &["Blue spells and red spells you cast cost {1} less to cast.", "{1}{B}: Regenerate this creature."],
            |d, _| {
                d.lp_pb.blue_red_spell_discount = 1;
                activated(d, "{1}{B}", false, vec![], vec![Effect::RegenerateSelf]);
            },
        ),
        "Phyresis" => s(&["Enchant creature", "Enchanted creature has infect."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            d.lp_q.enchanted_has_infect = true;
        }),
        "Reality Shift" => s(
            &["Exile target creature. Its controller manifests the top card of their library."],
            |d, _| spell(d, vec![CREATURE], vec![lane(LpPbEffect::ExileThenControllerManifests(0))]),
        ),
        "Nicol Bolas, Planeswalker" => s(
            &[
                "+3: Destroy target noncreature permanent.",
                "−2: Gain control of target creature.",
                "−9: Nicol Bolas deals 7 damage to target player or planeswalker. That player or that planeswalker's controller discards seven cards, then sacrifices seven permanents of their choice.",
            ],
            |d, _| {
                let noncreature = Filter { noncreature: true, ..PERMANENT };
                loyalty(d, 3, Ability::new(vec![noncreature], vec![Effect::Destroy(0)]));
                loyalty(d, -2, Ability::new(vec![CREATURE], vec![Effect::GainControlBecomesSubtypes(0, &[])]));
                loyalty(d, -9, Ability::new(vec![PLAYER_OR_PLANESWALKER], vec![lane(LpPbEffect::BolasUltimate(0))]));
            },
        ),
        "Hour of Devastation" => s(
            &["All creatures lose indestructible until end of turn. Hour of Devastation deals 5 damage to each creature and each non-Bolas planeswalker."],
            |d, _| spell(d, vec![], vec![lane(LpPbEffect::HourOfDevastation)]),
        ),
        "Incendiary Command" => s(
            &[
                "Choose two —",
                "• Incendiary Command deals 4 damage to target player or planeswalker.",
                "• Incendiary Command deals 2 damage to each creature.",
                "• Destroy target nonbasic land.",
                "• Each player discards all the cards in their hand, then draws that many cards.",
            ],
            |d, _| {
                // The two modes chosen, as one mode for each pair, in printed order (CR 700.2).
                let nonbasic = Filter { players: false, creatures: false, planeswalkers: false, lands: true, nonbasic: true, ..Filter::ANY };
                let part = |m: usize, at: u8| -> (Vec<Filter>, Vec<Effect>) {
                    match m {
                        0 => (vec![PLAYER_OR_PLANESWALKER], vec![damage(4, Recipient::Target(at))]),
                        1 => (vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]),
                        2 => (vec![nonbasic], vec![Effect::Destroy(at)]),
                        _ => (vec![], vec![lane(LpPbEffect::DiscardHandsDrawThatMany)]),
                    }
                };
                let mut pairs = Vec::new();
                for (a, b) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
                    let (mut targets, mut effects) = part(a, 0);
                    let (t2, e2) = part(b, targets.len() as u8);
                    targets.extend(t2);
                    effects.extend(e2);
                    pairs.push(Ability::new(targets, effects));
                }
                modes(d, pairs);
            },
        ),
        "Folio of Fancies" => s(
            &[
                "Players have no maximum hand size.",
                "{X}{X}, {T}: Each player draws X cards.",
                "{2}{U}, {T}: Each opponent mills cards equal to the number of cards in their hand.",
            ],
            |d, _| {
                d.lp_pb.players_no_max_hand_size = true;
                activated(d, "{X}{X}", true, vec![], vec![Effect::EachPlayerDrawsX]);
                activated(d, "{2}{U}", true, vec![], vec![lane(LpPbEffect::EachOpponentMillsHandSize)]);
            },
        ),
        "Vial Smasher the Fierce" => s(
            &["Whenever you cast your first spell each turn, choose an opponent at random. Vial Smasher deals damage equal to that spell's mana value to that player or a planeswalker that player controls.", "Partner"],
            |d, _| {
                on(d, When::LpPbYouCastFirstSpellEachTurn, vec![], vec![lane(LpPbEffect::VialSmasher)]);
            },
        ),
        "Solphim, Mayhem Dominus" => s(
            &[
                "If a source you control would deal noncombat damage to an opponent or a permanent an opponent controls, it deals double that damage to that player or permanent instead.",
                "{1}{R/P}{R/P}, Discard two cards: Put an indestructible counter on Solphim.",
            ],
            |d, _| {
                d.lp_pb.doubles_noncombat_damage_to_opponents = true;
                let counter = Effect::KeywordCounterSelf(Keywords::INDESTRUCTIBLE);
                let n = activated(d, "{1}{R}{R}", false, vec![], vec![counter]);
                d.activated[n].phyrexian = [0, 0, 0, 2, 0]; // {R/P}{R/P}
                d.activated[n].discard_cards = 2;
            },
        ),
        // ---- Spr3adsh33t's Wheel of Snakes (NL 82) ----
        "Kami of the Crescent Moon" => s(
            &["At the beginning of each player's draw step, that player draws an additional card."],
            |d, _| on(d, When::EachDrawStep, vec![], vec![Effect::ActivePlayerDraws(1)]),
        ),
        "Prosperity" => s(&["Each player draws X cards."], |d, _| spell(d, vec![], vec![Effect::EachPlayerDrawsX])),
        "Jace Beleren" => s(
            &["+2: Each player draws a card.", "−1: Target player draws a card.", "−10: Target player mills twenty cards."],
            |d, _| {
                loyalty(d, 2, Ability::new(vec![], each_player_draws()));
                let draw_one = Effect::Draw { who: Who::TargetPlayer(0), n: 1 };
                loyalty(d, -1, Ability::new(vec![Filter::PLAYER], vec![draw_one]));
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 20 };
                loyalty(d, -10, Ability::new(vec![Filter::PLAYER], vec![mill]));
            },
        ),
        "Echo of Eons" => s(
            &["Each player shuffles their hand and graveyard into their library, then draws seven cards.", "Flashback {2}{U}"],
            |d, _| {
                spell(d, vec![], vec![lane(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven)]);
                d.flashback = ManaCost::parse("{2}{U}");
            },
        ),
        "Day's Undoing" => s(
            &["Each player shuffles their hand and graveyard into their library, then draws seven cards. If it's your turn, end the turn."],
            |d, _| {
                let effects = vec![lane(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven), lane(LpPbEffect::EndTheTurnIfYours)];
                spell(d, vec![], effects);
            },
        ),
        "Commit // Memory" => s(
            &[
                "Put target spell or nonland permanent into its owner's library second from the top.",
                "Split: Aftermath",
                "Split: Each player shuffles their hand and graveyard into their library, then draws seven cards.",
            ],
            |d, _| {
                spell(d, vec![Filter { spells: true, ..NONLAND_PERMANENT }], vec![lane(LpPbEffect::SecondFromTop(0))]);
                omen(d, Ability::new(vec![], vec![lane(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven)]));
                d.aftermath = true;
            },
        ),
        "Forced Fruition" => s(&["Whenever an opponent casts a spell, that player draws seven cards."], |d, _| {
            on(d, When::OpponentCasts, vec![], vec![lane(LpPbEffect::ThatPlayerDrawsSeven)]);
        }),
        "Fevered Visions" => s(
            &["At the beginning of each player's end step, that player draws a card. If the player is your opponent and has four or more cards in hand, this enchantment deals 2 damage to that player."],
            |d, _| on(d, When::EndStep { your_turn_only: false }, vec![], vec![lane(LpPbEffect::FeveredVisions)]),
        ),
        "Witty Roastmaster" => s(
            &["Alliance — Whenever another creature you control enters, this creature deals 1 damage to each opponent."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]),
        ),
        "Throne of the God-Pharaoh" => s(
            &["At the beginning of your end step, each opponent loses life equal to the number of tapped creatures you control."],
            |d, _| {
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![lane(LpPbEffect::EachOpponentLosesPerTappedCreature)]);
            },
        ),
        "Seshiro the Anointed" => s(
            &[
                "Other Snake creatures you control get +2/+2.",
                "Whenever a Snake you control deals combat damage to a player, you may draw a card.",
            ],
            |d, _| {
                lord(d, "Snake");
                let s = d.statics.last_mut().expect("just added");
                s.power = 2;
                s.toughness = 2;
                may(d, When::YourSubtypeDealCombatDamageToPlayer("Snake"), vec![], vec![draw(1)]);
            },
        ),
        "Sosuke, Son of Seshiro" => s(
            &[
                "Other Snake creatures you control get +1/+0.",
                "Whenever a Warrior you control deals combat damage to a creature, destroy that creature at end of combat.",
            ],
            |d, _| {
                lord(d, "Snake");
                d.statics.last_mut().expect("just added").toughness = 0;
                // The delayed trigger (CR 603.7), put on the stack at end of combat (game/lp_pb.rs);
                // "that creature" isn't targeted.
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::Never, vec![that], vec![Effect::Destroy(0)]);
                d.lp_pb.warrior_hits_destroy_trigger = Some(d.triggers.len() - 1);
            },
        ),
        "Biomass Mutation" => s(
            &["Creatures you control have base power and toughness X/X until end of turn."],
            |d, _| spell(d, vec![], vec![lane(LpPbEffect::YourCreaturesBaseXEot)]),
        ),
        "Xyris, the Writhing Storm" => s(
            &[
                "Whenever an opponent draws a card except the first one they draw in each of their draw steps, create a 1/1 green Snake creature token.",
                "Whenever Xyris deals combat damage to a player, you and that player each draw that many cards.",
            ],
            |d, t| {
                on(d, When::OpponentDrawsExceptFirstInDrawStep, vec![], vec![Effect::CreateToken { who: Who::You, def: t.snake_green, n: 1 }]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![lane(LpPbEffect::YouAndDamagedPlayerDrawAmount)]);
            },
        ),
        "Wheel of Fate" => s(
            &["Suspend 4—{1}{R}", "Each player discards their hand, then draws seven cards."],
            |d, _| {
                d.zones.no_mana_cost = true;
                spell(d, vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)]);
                // Suspend: from your hand any time you could cast it (a sorcery), exiled as the cost.
                let n = activated(d, "{1}{R}", false, vec![], vec![Effect::SuspendSource(4)]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Ominous Seas" => s(
            &[
                "Whenever you draw a card, put a foreshadow counter on this enchantment.",
                "Remove eight foreshadow counters from this enchantment: Create an 8/8 blue Kraken creature token.",
                "Cycling {2}",
            ],
            |d, t| {
                on(d, When::YouDraw, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.kraken_8, n: 1 }]);
                d.activated[n].remove_kind_counters = 8;
                cycling(d, "{2}");
            },
        ),
        "Roar of Resistance" => s(
            &[
                "Creature tokens you control have haste.",
                "Whenever one or more creatures attack, you may pay {1}{R}. If you do, creatures attacking your opponents and/or planeswalkers they control get +2/+0 until end of turn.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::HASTE);
                let pay = Effect::MayPay(ManaCost::parse("{1}{R}").expect("cost"));
                on(d, When::LpPbCreaturesAttack, vec![], vec![pay, lane(LpPbEffect::AttackersAtYourOpponentsGetTwo)]);
            },
        ),
        "Wheel and Deal" => s(
            &["Any number of target opponents each discard their hands, then draw seven cards.", "Draw a card."],
            |d, _| {
                // "Any number of target opponents": a slot for each other seat, each optional.
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let seats = bolt_core::game::MAX_SEATS - 1;
                let mut effects: Vec<Effect> = (0..seats as u8).map(|n| lane(LpPbEffect::SlotPlayerWheels(n))).collect();
                effects.push(draw(1));
                let mut ability = up_to(vec![opponent; seats], effects);
                ability.min_targets = Some(0);
                d.spell = Some(ability);
                d.lp_pb.distinct_player_targets = true;
            },
        ),
        _ => None,
    }
}

pub const PG_LP_PB_SCRIPTED: &[&str] = &[
    // DonSpider's The Lich King (NL 138)
    "Magus of the Wheel",
    "Reforge the Soul",
    "Windfall",
    "Jace's Archivist",
    "Megrim",
    "Nekusar, the Mindrazer",
    "Spiteful Visions",
    "Phyrexian Tyranny",
    "Kederekt Parasite",
    "Niv-Mizzet, the Firemind",
    "The Locust God",
    "Waste Not",
    "Iron Maiden",
    "Molten Psyche",
    "Nightscape Familiar",
    "Phyresis",
    "Reality Shift",
    "Nicol Bolas, Planeswalker",
    "Hour of Devastation",
    "Incendiary Command",
    "Folio of Fancies",
    "Vial Smasher the Fierce",
    "Solphim, Mayhem Dominus",
    // Spr3adsh33t's Wheel of Snakes (NL 82)
    "Kami of the Crescent Moon",
    "Prosperity",
    "Jace Beleren",
    "Echo of Eons",
    "Day's Undoing",
    "Commit // Memory",
    "Forced Fruition",
    "Fevered Visions",
    "Witty Roastmaster",
    "Throne of the God-Pharaoh",
    "Seshiro the Anointed",
    "Sosuke, Son of Seshiro",
    "Biomass Mutation",
    "Xyris, the Writhing Storm",
    "Wheel of Fate",
    "Ominous Seas",
    "Roar of Resistance",
    "Wheel and Deal",
];
