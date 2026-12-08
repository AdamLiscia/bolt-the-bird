//! Playgroup deck, Mac lane PC: the missing cards of DonSpider's Hoo'se Turn is it? (NL 487).
//! Conventions: docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_pc.rs.
//! Engine pieces: bolt-core/src/game/lp_pc.rs.
//!
//! Parked (not scripted): Airbender Ascension and Avatar's Wrath (airbend, CR 701.65: exile, and
//! its owner may cast it for {2} from exile while it stays there; a new cast permission and
//! alternative cost from exile for any player's card, plus Avatar's Wrath's "can't cast spells from
//! anywhere other than their hands" until your next turn).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPcEffect;

fn lane(e: LpPcEffect) -> Effect {
    Effect::LaneLpPc(e)
}

/// "target creature you control" / "target artifact, creature, or enchantment you control"
const YOUR_ART_CREATURE_ENCH: Filter = Filter {
    controller: Controller::You,
    ..ART_ENCH
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- blinks ----
        "Acrobatic Maneuver" => s(
            &[
                "Exile target creature you control, then return that card to the battlefield under its owner's control.",
                "Draw a card.",
            ],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0), draw(1)]),
        ),
        "Cloudshift" => s(
            &["Exile target creature you control, then return that card to the battlefield under your control."],
            |d, _| spell(d, vec![YOUR_CREATURE], vec![Effect::BlinkSlot(0)]),
        ),
        "Flicker of Fate" => s(
            &["Exile target creature or enchantment, then return it to the battlefield under its owner's control."],
            |d, _| {
                let f = Filter { players: false, creatures: true, enchantments: true, ..Filter::ANY };
                spell(d, vec![f], vec![Effect::BlinkSlotToOwner(0)]);
            },
        ),
        "Personify" => s(
            &[
                "Exile target creature you control, then return that card to the battlefield under its owner's control. Create a 1/1 colorless Shapeshifter creature token with changeling.",
            ],
            |d, t| {
                let token = Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_1, n: 1 };
                spell(d, vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0), token]);
            },
        ),
        "Scrollshift" => s(
            &[
                "Exile up to one target artifact, creature, or enchantment you control, then return it to the battlefield under its owner's control.",
                "Draw a card.",
            ],
            |d, _| d.spell = Some(up_to(vec![YOUR_ART_CREATURE_ENCH], vec![Effect::BlinkSlotToOwner(0), draw(1)])),
        ),
        "Ghostway" => s(
            &["Exile each creature you control. Return those cards to the battlefield under their owner's control at the beginning of the next end step."],
            |d, _| spell(d, vec![], vec![lane(LpPcEffect::ExileYourCreaturesReturnAtEnd)]),
        ),
        "Far Traveler" => s(
            &["Commander creatures you own have \"At the beginning of your end step, exile up to one target tapped creature you control, then return it to the battlefield under its owner's control.\""],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..YOUR_CREATURE };
                on(d, When::EndStep { your_turn_only: true }, vec![tapped], vec![Effect::BlinkSlotToOwner(0)]);
                d.triggers.last_mut().expect("the trigger").ability.min_targets = Some(0);
                d.subsystems.commanders_have_trigger = Some(d.triggers.len() - 1);
            },
        ),
        "Parting Gust" => s(
            &[
                "Gift a tapped Fish",
                "Exile target nontoken creature. If the gift wasn't promised, return that card to the battlefield under its owner's control with a +1/+1 counter on it at the beginning of the next end step.",
            ],
            |d, t| {
                d.kicker = Some(ManaCost::default()); // the gift is promised: cast kicked
                let nontoken = Filter { nontoken: true, ..CREATURE };
                spell(d, vec![nontoken], vec![Effect::ExileReturnNextEndStepWithCounter(0)]);
                d.kicked_spell = Some(Ability::new(vec![nontoken], vec![Effect::GiftTappedToken(t.fish), Effect::Exile(0)]));
            },
        ),
        // ---- graveyard ----
        "Helping Hand" => s(&["Return target creature card with mana value 3 or less from your graveyard to the battlefield tapped."], |d, _| {
            let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
            spell(d, vec![card], vec![Effect::ReanimateTapped(0)]);
        }),
        "Egon, God of Death // Throne of Death" => s(
            &[
                "At the beginning of your upkeep, exile two cards from your graveyard. If you can't, sacrifice Egon and draw a card.",
                "Back: At the beginning of your upkeep, mill a card.",
                "Back: {2}{B}, {T}, Exile a creature card from your graveyard: Draw a card.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lane(LpPcEffect::ExileTwoFromGraveyardElseSacrificeDraw)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Throne of Death");
                on(b, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 1 }]);
                let n = activated(b, "{2}{B}", true, vec![], vec![draw(1)]);
                b.activated[n].exile_creature_card = true;
            },
        ),
        // ---- creatures ----
        "Claim Jumper" => s(
            &["When this creature enters, if an opponent controls more lands than you, you may search your library for a Plains card and put it onto the battlefield tapped. Then if an opponent controls more lands than you, repeat this process once. If you search your library this way, shuffle."],
            |d, _| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
                let fetch = || search(plains, SearchTo::Battlefield { tapped: true });
                conditional(
                    d,
                    When::Enters,
                    Condition::OpponentControlsMoreLands,
                    vec![],
                    vec![fetch(), Effect::StopUnlessCondition, fetch()],
                );
            },
        ),
        "Desecration Demon" => s(
            &["At the beginning of each combat, any opponent may sacrifice a creature of their choice. If a player does, tap this creature and put a +1/+1 counter on it."],
            |d, _| on(d, When::BeginCombatEachTurn, vec![], vec![lane(LpPcEffect::AnyOpponentMaySacrifice(0))]),
        ),
        "Haliya, Guided by Light" => s(
            &[
                "Whenever Haliya or another creature or artifact you control enters, you gain 1 life.",
                "At the beginning of your end step, draw a card if you've gained 3 or more life this turn.",
                "Warp {W}",
            ],
            |d, _| {
                let gain = || Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::Enters, vec![], vec![gain()]);
                on(d, When::AnotherCreatureOrArtifactYouControlEnters, vec![], vec![gain()]);
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                conditional(d, When::EndStep { your_turn_only: true }, gained, vec![], vec![draw(1)]);
                d.warp = ManaCost::parse("{W}");
            },
        ),
        "Hunted Bonebrute" => s(
            &[
                "When this creature enters, target opponent creates two 1/1 white Dog creature tokens.",
                "When this creature dies, each opponent loses 3 life.",
                "Disguise {1}{B}",
            ],
            |d, t| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let dogs = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.dog_white, n: 2 };
                on(d, When::Enters, vec![opponent], vec![dogs]);
                on(d, When::Dies, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }]);
                d.morph = ManaCost::parse("{1}{B}"); // disguise: cast face down as morph does
                d.lp_pc.disguise = true; // ... with ward {2} while face down
            },
        ),
        "Lupine Prototype" => s(&["This creature can't attack or block unless a player has no cards in hand."], |d, _| {
            d.lp_pc.fights_only_if_a_hand_is_empty = true;
        }),
        "Relic Golem" => s(
            &[
                "This creature can't attack or block unless an opponent has eight or more cards in their graveyard.",
                "{2}, {T}: Target player mills two cards.",
            ],
            |d, _| {
                d.lp_pc.fights_only_if_opponent_graveyard_at_least = 8;
                activated(d, "{2}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
            },
        ),
        "Nyxathid" => s(
            &["As this creature enters, choose an opponent.", "This creature gets -1/-1 for each card in the chosen player's hand."],
            |d, _| d.lp_pc.minus_per_card_in_chosen_opponents_hand = true,
        ),
        "Phyrexian Soulgorger" => s(&["Cumulative upkeep—Sacrifice a creature."], |d, _| {
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lane(LpPcEffect::CumulativeUpkeepSacrificeCreature)]);
        }),
        "Shakedown Heavy" => s(
            &["Whenever this creature attacks, defending player may have you draw a card. If they do, untap this creature and remove it from combat."],
            |d, _| on(d, When::Attacks, vec![], vec![lane(LpPcEffect::DefendingPlayerMayHaveYouDraw)]),
        ),
        "Traxos, Scourge of Kroog" => s(
            &[
                "Traxos enters tapped and doesn't untap during your untap step.",
                "Whenever you cast a historic spell, untap Traxos.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.doesnt_untap = true;
                on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Waning Wurm" => s(&["Vanishing 2"], |d, _| {
            d.vanishing = 2;
            on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
        }),
        "Woolly Razorback" => s(
            &[
                "This creature enters with three ice counters on it.",
                "As long as this creature has an ice counter on it, prevent all combat damage it would deal and it has defender.",
                "Whenever this creature blocks, remove an ice counter from it.",
            ],
            |d, _| {
                d.zones.enters_with_kind_counters = 3;
                d.lp_pc.defender_no_combat_damage_while_kind_counters = true;
                on(d, When::Blocks, vec![], vec![lane(LpPcEffect::RemoveKindCounterSelf)]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_PC_SCRIPTED: &[&str] = &[
    "Acrobatic Maneuver",
    "Cloudshift",
    "Flicker of Fate",
    "Personify",
    "Scrollshift",
    "Ghostway",
    "Far Traveler",
    "Parting Gust",
    "Helping Hand",
    "Egon, God of Death // Throne of Death",
    "Claim Jumper",
    "Desecration Demon",
    "Haliya, Guided by Light",
    "Hunted Bonebrute",
    "Lupine Prototype",
    "Relic Golem",
    "Nyxathid",
    "Phyrexian Soulgorger",
    "Shakedown Heavy",
    "Traxos, Scourge of Kroog",
    "Waning Wurm",
    "Woolly Razorback",
];
