//! Cards push 4, core lane rest1: the last parked cards of the lanes count2, count3, count4 and
//! castx, on the lanes they were waiting for and game/w4c_rest1.rs. Card text:
//! assets/CMD_oracle*.json. Tests: tests/w4_c_rest1.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};
use bolt_core::game::w3c_b::{W3cBCond, W3cBEffect};
use bolt_core::game::w4c_count3::W4cCount3Effect;
use bolt_core::game::w4c_p1::W4cP1Effect;
use bolt_core::game::w4c_p3::W4cP3Effect;
use bolt_core::game::w4c_rest1::{W4cRest1Effect as E, W4cRest1Ext};
use bolt_core::game::w4c_sunburst::W4cSunburstEffect;
use bolt_core::game::w4c_targets::W4cTargetsRule;
use bolt_core::{
    W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4Look, W4cP4Match, W4cP4Rest, W4cP4Take,
    W4cP4To, W4cP4Who,
};

const fn fx(e: E) -> Effect {
    Effect::LaneW4cRest1(e)
}

fn ext(d: &mut CardDef, e: W4cRest1Ext) {
    d.subsystems.w4c_rest1 = Some(Box::new(e));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Mana spent (lane sunburst) ----
        "Radiant Flames" => s(
            &["Converge — Radiant Flames deals X damage to each creature, where X is the number of colors of mana spent to cast this spell."],
            |d, _| {
                d.zones.w4c_sunburst.converge = true; // the caster chooses the colors
                let burn = Effect::LaneW4cSunburst(W4cSunburstEffect::DamageEachCreaturePerColor);
                spell(d, vec![], vec![burn]);
            },
        ),
        "Kurbis, Harvest Celebrant" => s(
            &[
                "Kurbis enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast it.",
                "Remove a +1/+1 counter from Kurbis: Prevent all damage that would be dealt this turn to another target creature with a +1/+1 counter on it.",
            ],
            |d, _| {
                d.zones.w4c_sunburst.counts_mana_spent = true;
                ext(d, W4cRest1Ext { plus_counters_for_mana_spent: true, ..W4cRest1Ext::default() });
                let another = Filter { other: true, plus_counter: true, ..CREATURE };
                let shield = Effect::PreventNextDamageToTargetThisTurn { slot: 0, n: i32::MAX };
                let n = activated(d, "", false, vec![another], vec![shield]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        "Cataclysmic Prospecting" => s(
            &["Cataclysmic Prospecting deals X damage to each creature. For each mana from a Desert spent to cast this spell, create a tapped Treasure token."],
            |d, t| {
                d.zones.w4c_sunburst.counts_desert_mana = true;
                let burn = Effect::DamageX { to: Recipient::EachCreature { without_flying: false } };
                spell(d, vec![], vec![burn, fx(E::TappedTokenPerDesertMana { def: t.treasure })]);
            },
        ),
        // ---- X as it enters (lane castx) ----
        "Knickknack Ouphe" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature enters, reveal the top X cards of your library. You may put any number of Aura cards with mana value X or less from among them onto the battlefield. Then put all cards revealed this way that weren't put onto the battlefield on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                const SMALL_AURA: W4cP4Match =
                    W4cP4Match::All(&[W4cP4Match::Subtype("Aura"), W4cP4Match::ManaValueAtMost(W4cP4Count::X)]);
                const TAKES: &[W4cP4Take] =
                    &[W4cP4Take::new(W4cP4HowMany::AnyNumber, SMALL_AURA, W4cP4To::Battlefield)];
                const LOOK: &W4cP4Look = &W4cP4Look {
                    who: W4cP4Who::You,
                    from: W4cP4From::Top(W4cP4Count::X),
                    how: W4cP4How::Reveal,
                    takes: TAKES,
                    rest: W4cP4Rest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))]);
            },
        ),
        "The Goose Mother" => s(
            &[
                "The Goose Mother enters with X +1/+1 counters on it.",
                "When The Goose Mother enters, create half X Food tokens, rounded up.",
                "Whenever The Goose Mother attacks, you may sacrifice a Food. If you do, draw a card.",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                let food = Do::Tokens { who: W::You, def: t.food };
                on(d, When::Enters, vec![], vec![W3cAEffect::Run(N::HalfUp(&N::X), food).effect()]);
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                let eat = Effect::LaneW4cP1(W4cP1Effect::MaySacrificeSubtype("Food", DRAW));
                on(d, When::Attacks, vec![], vec![eat]);
            },
        ),
        "Kinetic Ooze" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature enters, destroy up to one target artifact or enchantment with mana value X or less. If X is 5 or more, you draw a card. If X is 10 or more, double the number of +1/+1 counters on any number of other target creatures.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                // `No` on the first target goes on to the creatures (lane targets).
                // "Other target creatures": read as other than this creature. That's our reading, not an
                // official ruling; an artifact creature chosen first can be chosen again here.
                let small = Filter {
                    mana_value_at_most_x: true,
                    w4c: W4cTargetsRule { skippable: true, ..W4cTargetsRule::NONE },
                    ..ARTIFACT_OR_ENCHANTMENT
                };
                let other = Filter { other: true, ..CREATURE };
                let mut targets = vec![small];
                targets.extend(vec![other; 30]); // "any number"
                let draws = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &W3cBCond::Holds(Condition::XAtLeast(5)),
                    then: &[Effect::Draw { who: Who::You, n: 1 }],
                    otherwise: &[],
                });
                let double = fx(E::DoublePlusCounters { from: 1, min_x: 10 });
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(targets, vec![Effect::Destroy(0), draws, double]),
                });
            },
        ),
        // ---- Choices, life totals, a planeswalker's back face ----
        "Genesis of the Daleks" => s(
            &[
                "I, II, III — Create a 3/3 black Dalek artifact creature token with menace for each lore counter on Genesis of the Daleks.",
                "IV — Target opponent faces a villainous choice — Destroy all Dalek creatures and each of your opponents loses life equal to the total power of Daleks that died this turn, or destroy all non-Dalek creatures.",
            ],
            |d, t| {
                let notes = W4cRest1Ext { notes_deaths_of: Some("Dalek"), notes_lore: true, ..W4cRest1Ext::default() };
                ext(d, notes);
                let def = t.grown("dalek_3_3_black_artifact_menace");
                for n in 1..=3 {
                    chapter(d, n, Ability::new(vec![], vec![fx(E::TokenPerLoreCounter { def })]));
                }
                const DALEKS: &[Effect] = &[fx(E::DestroyCreaturesOf("Dalek")), fx(E::OpponentsLosePowerDied("Dalek"))];
                const OTHERS: &[Effect] = &[Effect::DestroyAllCreaturesExceptSubtype("Dalek")];
                const CHOICE: &W4cP3Effect = &W4cP3Effect::Villainous { a: DALEKS, b: OTHERS };
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let choice = fx(E::TargetFacesChoice { slot: 0, choice: CHOICE });
                chapter(d, 4, Ability::new(vec![opponent], vec![choice]));
            },
        ),
        "Profane Transfusion" => s(
            &["Two target players exchange life totals. You create an X/X colorless Horror artifact creature token, where X is the difference between those players' life totals."],
            |d, t| {
                d.lp_pb.distinct_player_targets = true;
                let def = t.grown("horror_x_artifact_not_phyrexian");
                let effects = vec![
                    W4cCount3Effect::ExchangeLife { a: 0, b: 1 }.effect(),
                    W4cCount3Effect::TokenLifeDifference { a: 0, b: 1, def }.effect(),
                ];
                spell(d, vec![Filter::PLAYER, Filter::PLAYER], effects);
            },
        ),
        "Nicol Bolas, the Ravager" => s(
            &[
                "When Nicol Bolas enters, each opponent discards a card.",
                "{4}{U}{B}{R}: Exile Nicol Bolas, then return him to the battlefield transformed under his owner's control. Activate only as a sorcery.",
                "Back: +2: Draw two cards.",
                "Back: \u{2212}3: Nicol Bolas deals 10 damage to target creature or planeswalker.",
                "Back: \u{2212}4: Put target creature or planeswalker card from a graveyard onto the battlefield under your control.",
                "Back: \u{2212}12: Exile all but the bottom card of target player's library.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
                let flip = Effect::ExileSelfReturn { transformed: true };
                let n = activated(d, "{4}{U}{B}{R}", false, vec![], vec![flip]);
                d.activated[n].sorcery = true;
                let b = d.back.as_mut().expect("Nicol Bolas, the Arisen");
                loyalty(b, 2, Ability::new(vec![], vec![draw(2)]));
                let hit = damage(10, Recipient::Target(0));
                loyalty(b, -3, Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![hit]));
                let card = Filter {
                    w4c: W4cTargetsRule { creature_or_planeswalker_card: true, ..W4cTargetsRule::NONE },
                    ..graveyard_cards(false, Controller::Any)
                };
                loyalty(b, -4, Ability::new(vec![card], vec![Effect::Reanimate(0)]));
                let mill = W4cCount3Effect::ExileAllButBottom(0).effect();
                loyalty(b, -12, Ability::new(vec![Filter::PLAYER], vec![mill]));
            },
        ),
        _ => None,
    }
}

pub const W4_C_REST1_SCRIPTED: &[&str] = &[
    "Radiant Flames",
    "Kurbis, Harvest Celebrant",
    "Cataclysmic Prospecting",
    "Knickknack Ouphe",
    "The Goose Mother",
    "Kinetic Ooze",
    "Genesis of the Daleks",
    "Profane Transfusion",
    "Nicol Bolas, the Ravager",
];
