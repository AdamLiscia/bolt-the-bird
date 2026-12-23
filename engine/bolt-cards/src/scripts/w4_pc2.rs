//! Cards push 4, lane PC2: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGCard, W3cGEffect, W3cGNum, W3cGPool};
use bolt_core::{
    LpHEffect, LpPaEffect, W3cEEffect, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho, W3cFEffect,
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet,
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

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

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
        "Ceaseless Conflict" => s(
            &["Destroy all creatures. Then create a 3/2 red and white Spirit creature token for each nontoken creature you controlled that was destroyed this way."],
            |d, t| {
                let destroy = W3cAEffect::Destroy(On::Each(W::Everyone, What::CREATURE)).effect();
                let yours = N::ThisWay(W::You, What { nontoken: true, ..What::CREATURE });
                let spirits = Do::Tokens { who: W::You, def: t.grown("spirit_3_2_red_white") };
                spell(d, vec![], vec![destroy, count(yours, spirits)]);
            },
        ),
        // Replicate as Pyromatics', the return as Necrogen Communion's.
        "Changing Loyalty" => s(
            &[
                "Replicate {2}",
                "Enchant creature",
                "When enchanted creature dies, return it to the battlefield under your control.",
            ],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{2}");
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellPerReplicate]);
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraUnderYourControl)]);
            },
        ),
        "Expansion Algorithm" => s(&["Proliferate X times."], |d, _| {
            spell(d, vec![], vec![count(N::X, Do::Proliferate)]);
        }),
        "Kirol, History Buff" => s(&["Whenever one or more cards leave your graveyard, Kirol becomes prepared."], |d, _| {
            on(d, When::CardsLeaveYourGraveyard, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
            let pack = vec![
                Effect::Mill { who: Who::You, n: 1 },
                Effect::Counters { slot: 0, n: 2 },
                Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
            ];
            d.prepare.card = true;
            d.omen = Some(bolt_core::Omen {
                name: "Pack a Punch".into(),
                cost: ManaCost::parse("{1}{R}{W}").expect("cost"),
                instant: false,
                spell: Ability::new(vec![CREATURE], pack),
            });
        }),
        // Charge counters are its own kind (`Object::kind_counters`).
        "Mana Bloom" => s(
            &[
                "This enchantment enters with X charge counters on it.",
                "Remove a charge counter from this enchantment: Add one mana of any color. Activate only once each turn.",
                "At the beginning of your upkeep, if this enchantment has no charge counters on it, return it to its owner's hand.",
            ],
            |d, _| {
                lane_h(d);
                d.mana_ext.enters_with_x_kind_counters = true;
                let n = activated(d, "", false, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].remove_kind_counters = 1;
                d.activated[n].once_each_turn = true;
                let none = Condition::W3cHLessThan(Count::OnSource(Kinds::OWN), 1);
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, none, vec![], vec![Effect::BounceSelf]);
            },
        ),
        "Mistveil Plains" => s(
            &[
                "This land enters tapped.",
                "{W}, {T}: Put target card from your graveyard on the bottom of your library. Activate only if you control two or more white permanents.",
            ],
            |d, _| {
                lane_h(d);
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                const WHITE: Filter = Filter { color: Some(0), controller: Controller::You, ..PERMANENT };
                let any = graveyard_cards(false, Controller::You);
                let n = activated(d, "{W}", true, vec![any], vec![Effect::ToLibrary(0, false)]);
                let two = Condition::W3cHAtLeast(Count::Size(W3cHSet::Filter(&WHITE)), 2);
                d.activated[n].lpa_only_if = Some(two);
            },
        ),
        "Pest Rescuer" => s(
            &[
                "At the beginning of each upkeep, if you don't control a Pest creature token, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
                "If you would gain life, you gain that much life plus 1 instead.",
            ],
            |d, t| {
                lane_h(d);
                const PESTS: Filter = Filter { tokens_only: true, subtype: Some("Pest"), ..YOUR_CREATURE };
                let none = Condition::W3cHLessThan(Count::Size(W3cHSet::Filter(&PESTS)), 1);
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                conditional(d, When::Upkeep { your_turn_only: false }, none, vec![], vec![pest]);
                d.lp_a.life_gain_plus_one = true;
            },
        ),
        // The number of tokens is one X, set before they're all created together.
        "Prismari Pianist" => s(
            &["Whenever you cast an instant or sorcery spell, create a 1/1 blue and red Elemental creature token. If that spell's mana value is 5 or greater, create three of those tokens instead."],
            |d, t| {
                const THREE: &[Effect] = &[Effect::LaneW3cG(W3cGEffect::SetX(W3cGNum::N(3)))];
                let one = Effect::LaneW3cG(W3cGEffect::SetX(W3cGNum::N(1)));
                let instead = Effect::LaneW3cG(W3cGEffect::IfSpellMvAtLeast(5, THREE));
                let tokens = Effect::CreateTokensX { def: t.grown("elemental_1_1_blue_red") };
                let cast = When::W3cC(W3cWhen::YouCast(W3cCast::of(W3cKind::InstantOrSorcery)));
                on(d, cast, vec![], vec![one, instead, tokens]);
            },
        ),
        "Ribtruss Roaster" => s(
            &[
                "Devour 1",
                "At the beginning of your end step, create a number of 1/1 black and green Pest creature tokens equal to the number of +1/+1 counters on this creature. They have \"When this token dies, you gain 1 life.\"",
            ],
            |d, t| {
                d.mana_ext.devour = 1;
                let pests = count(N::Source(Stat::PlusCounters), Do::Tokens { who: W::You, def: t.pest });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![pests]);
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
        // "Choose two" as one mode for each pair, in printed order (CR 700.2). Every pair has two
        // targets, so the land card chosen on resolution goes in slot 2.
        "Witherbloom Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Target player mills three cards, then you return a land card from your graveyard to your hand.",
                "\u{2022} Destroy target noncreature, nonland permanent with mana value 2 or less.",
                "\u{2022} Target creature gets -3/-1 until end of turn.",
                "\u{2022} Target opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                let part = |m: usize, at: u8| -> (Filter, Vec<Effect>) {
                    match m {
                        0 => {
                            let pool = W3cGPool::YourGraveyard(W3cGCard::Land);
                            let land = Effect::LaneW3cG(W3cGEffect::Choose { pool, at: 2, optional: false });
                            let mill = count(N::Fixed(3), Do::Mill(W::Slot(at)));
                            (Filter::PLAYER, vec![mill, land, Effect::Bounce(2)])
                        }
                        1 => {
                            let small = Filter {
                                controller: Controller::Any,
                                noncreature: true,
                                max_mana_value: Some(2),
                                ..OPP_NONLAND
                            };
                            (small, vec![Effect::Destroy(at)])
                        }
                        2 => (CREATURE, vec![Effect::Pump { slot: at, power: -3, toughness: -1 }]),
                        _ => {
                            let lose = Effect::LoseLife { who: Who::TargetPlayer(at), n: 2 };
                            (OPPONENT, vec![lose, Effect::GainLife { who: Who::You, n: 2 }])
                        }
                    }
                };
                for a in 0..4 {
                    for b in a + 1..4 {
                        let ((one, mut effects), (two, more)) = (part(a, 0), part(b, 1));
                        effects.extend(more);
                        d.modes.push(Ability::new(vec![one, two], effects));
                    }
                }
            },
        ),
        _ => None,
    }
}

pub const W4_PC2_SCRIPTED: &[&str] = &[
    "Alpha Deathclaw",
    "Ceaseless Conflict",
    "Changing Loyalty",
    "Connive // Concoct",
    "Dream-Thief's Bandana",
    "Drown in Dreams",
    "Expansion Algorithm",
    "Jolted Awake",
    "Kirol, History Buff",
    "Mana Bloom",
    "Mistveil Plains",
    "Pest Rescuer",
    "Prismari Pianist",
    "Radical Idea",
    "Ribtruss Roaster",
    "T-45 Power Armor",
    "Turntimber Sower",
    "Vile Redeemer",
    "Witherbloom Command",
];
