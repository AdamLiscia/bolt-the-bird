//! Cards push 4, lane PC2: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};
use bolt_core::{
    LpHEffect, LpPaEffect, W3cEEffect, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho, W3cFEffect,
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds,
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// A land card in your graveyard (a target).
const YOUR_GRAVEYARD_LAND: Filter = Filter {
    land_cards: true,
    ..graveyard_cards(false, Controller::You)
};

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

/// Turns lane H's hooks on: every card here with one of its effects does.
fn lane_h(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

/// Count on resolution, then do it.
fn count(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Both halves of the trigger; the second fires only as it first becomes monstrous.
        "Alpha Deathclaw" => s(
            &[
                "When this creature enters or becomes monstrous, destroy target permanent.",
                "{5}{B}{G}: Monstrosity 4.",
            ],
            |d, _| {
                lane_h(d);
                for when in [When::Enters, When::LpHBecomesMonstrous] {
                    on(d, when, vec![PERMANENT], vec![Effect::Destroy(0)]);
                }
                // "Monstrosity X" with X fixed at 4.
                const MONSTROSITY: Effect = Effect::LaneLpH(LpHEffect::MonstrosityX);
                let four = h(Op::With { count: Count::Fixed(4), e: &MONSTROSITY });
                activated(d, "{5}{B}{G}", false, vec![], vec![four]);
            },
        ),
        // The creature card is picked as it resolves (Incarnation Technique's), among those just
        // surveilled too.
        "Connive // Concoct" => s(
            &[
                "Gain control of target creature with power 2 or less.",
                "Split: Surveil 3, then return a creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                spell(d, vec![small], vec![Effect::LaneLpPa(LpPaEffect::GainControl(0))]);
                let back = Effect::LaneW3cF(W3cFEffect::ReturnACreatureCard);
                omen(d, Ability::new(vec![], vec![Effect::Surveil { n: 3 }, back]));
            },
        ),
        // As Klaw's (w3_c_e): looking at the card first tells you nothing the permission doesn't.
        "Dream-Thief's Bandana" => s(
            &[
                "Whenever equipped creature deals combat damage to a player, look at the top card of their library, then exile it face down. For as long as it remains exiled, you may play it, and mana of any type can be spent to cast that spell.",
                "Equip {1}",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType).face_down();
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::DamagedPlayer,
                    n: W3cEN::Fixed(1),
                    play: Some(play),
                    link: false,
                    face_down: false,
                });
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![exile]);
                equip(d, "{1}");
            },
        ),
        "Drown in Dreams" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "\u{2022} Target player draws X cards.",
                "\u{2022} Target player mills twice X cards.",
            ],
            |d, _| {
                let mill = |slot| count(N::Times(2, &N::X), Do::Mill(W::Slot(slot)));
                d.modes = vec![
                    Ability::new(vec![Filter::PLAYER], vec![Effect::DrawXTarget(0)]),
                    Ability::new(vec![Filter::PLAYER], vec![mill(0)]),
                    Ability::new(vec![Filter::PLAYER, Filter::PLAYER], vec![Effect::DrawXTarget(0), mill(1)]),
                ];
                d.last_mode_needs_commander = true;
            },
        ),
        // The payment as Confiscation Coup's (w3_c_h).
        "Jolted Awake" => s(
            &[
                "Choose up to one target artifact or creature card in your graveyard. You get {E}{E} . Then you may pay an amount of {E} equal to that card's mana value. If you do, return it from your graveyard to the battlefield.",
                "Cycling {2}",
            ],
            |d, _| {
                lane_h(d);
                let card = Filter { artifact_or_creature_card: true, ..graveyard_cards(false, Controller::You) };
                let pay = h(Op::MayPayEnergy { n: Count::ManaValueOfSlot(0), then: &[Effect::Reanimate(0)] });
                d.spell = Some(up_to(vec![card], vec![Effect::Energy(2), pay]));
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Radical Idea" => s(&["Draw a card.", "Jump-start"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            d.zones.w3c_e.ways = vec![W3cEWay::JUMP_START];
        }),
        "T-45 Power Armor" => s(
            &[
                "When this Equipment enters, you get {E}{E} .",
                "Equipped creature gets +3/+3 and doesn't untap during its controller's untap step.",
                "At the beginning of your upkeep, you may pay {E}. If you do, untap equipped creature, then put your choice of a menace, trample, or lifelink counter on it.",
                "Equip {3}",
            ],
            |d, _| {
                lane_h(d);
                on(d, When::Enters, vec![], vec![Effect::Energy(2)]);
                attached(d, false, 3, 3, Keywords::NONE);
                d.enchanted_doesnt_untap = true;
                const CHOICE: &[Kinds] = &[
                    Kinds::Keyword(Keywords::MENACE),
                    Kinds::Keyword(Keywords::TRAMPLE),
                    Kinds::Keyword(Keywords::LIFELINK),
                ];
                const THEN: &[Effect] = &[Effect::UntapAttached, h(Op::PutChoice { on: At::Attached, kinds: CHOICE })];
                let pay = h(Op::MayPayEnergy { n: Count::Fixed(1), then: THEN });
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![pay]);
                equip(d, "{3}");
            },
        ),
        // The trigger as The Gitrog Monster's; the player names the three creatures (this one can be
        // among them), as for Westvale Abbey's.
        "Turntimber Sower" => s(
            &[
                "Whenever one or more land cards are put into your graveyard from anywhere, create a 0/1 green Plant creature token.",
                "{G}, Sacrifice three creatures: Return target land card from your graveyard to your hand.",
            ],
            |d, t| {
                let plant = Effect::CreateToken { who: Who::You, def: t.plant, n: 1 };
                on(d, When::LandCardsToYourGraveyard, vec![], vec![plant]);
                let n = activated(d, "{G}", false, vec![YOUR_GRAVEYARD_LAND], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_n_creatures = 3;
            },
        ),
        "Vile Redeemer" => s(
            &[
                "Devoid",
                "When you cast this spell, you may pay {C}. If you do, create a 1/1 colorless Eldrazi Scion creature token for each nontoken creature that died under your control this turn. Those tokens have \"Sacrifice this token: Add {C}.\"",
            ],
            |d, t| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                d.subsystems.w3c_a.counts_deaths = true;
                let pay = Effect::MayPay(ManaCost::parse("{C}").expect("cost"));
                let scions = Do::Tokens { who: W::You, def: t.eldrazi_scion };
                on(d, When::YouCastThis, vec![], vec![pay, count(N::CreaturesDied(W::You, true), scions)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC2_SCRIPTED: &[&str] = &[
    "Alpha Deathclaw",
    "Connive // Concoct",
    "Dream-Thief's Bandana",
    "Drown in Dreams",
    "Jolted Awake",
    "Radical Idea",
    "T-45 Power Armor",
    "Turntimber Sower",
    "Vile Redeemer",
];
