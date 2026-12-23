//! Push 4 core, lane GYRETURN (game/w4c_gyreturn.rs in bolt-core): special returns from the
//! graveyard, "one or more" combat damage triggers, cards exiled with a permanent.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_gyreturn.rs.

use super::*;
use bolt_core::effect::{W3cCEffect, W3cHaste, W3cObjs, W3cRider, W3cTokens, W3cWhen, W3cWhich};
use bolt_core::game::w3c_c::w3c_also;
use bolt_core::{LpClEffect, LpPaEffect, W3cECards, W4cGyreturnCards, W4cGyreturnEffect, W4cGyreturnWhen};

const fn lane(e: W4cGyreturnEffect) -> Effect {
    Effect::LaneW4cGyreturn(e)
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// Triggers up to one target.
fn on_up_to_one(d: &mut CardDef, when: When, target: Filter, effect: Effect) {
    let ability = up_to(vec![target], vec![effect]);
    d.triggers.push(Trigger { when, ability });
}

fn pay(cost: &str) -> Effect {
    Effect::MayPay(ManaCost::parse(cost).expect("cost"))
}

/// "[cost]: Return this card from your graveyard to the battlefield with a finality counter on it."
fn return_this(d: &mut CardDef, cost: &str, tapped: bool) -> usize {
    let back = lane(W4cGyreturnEffect::ReturnThisWithFinality { tapped });
    let n = activated(d, cost, false, vec![], vec![back]);
    d.activated[n].from_graveyard = true;
    n
}

/// Hofri's token: a Spirit too, and it returns the exiled card as it leaves.
fn hofri_token(d: &mut CardDef) {
    w3c_also(d, &["Spirit"]);
    let back = lane(W4cGyreturnEffect::ReturnLinkedToGraveyard);
    on(d, When::LeavesBattlefield, vec![], vec![back]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Excava, the Risen Past" => s(
            &["Whenever Excava attacks, return up to one target artifact, creature, or non-Aura enchantment card with mana value 3 or less from your graveyard to the battlefield with a finality counter on it. It's a 1/1 Spirit creature with flying in addition to its other types."],
            |d, _| {
                let card = Filter {
                    max_mana_value: Some(3),
                    w4c_gyreturn: W4cGyreturnCards::ArtifactCreatureOrNonAuraEnchantment,
                    ..graveyard_cards(false, Controller::You)
                };
                on_up_to_one(d, When::Attacks, card, lane(W4cGyreturnEffect::ReturnAsSpirit(0)));
            },
        ),
        "Forum Filibuster" => s(
            &["At the beginning of your upkeep, create a 2/1 white and black Inkling creature token with flying. When you do, return up to one target Aura or Equipment card from your graveyard to the battlefield attached to that token."],
            |d, t| {
                let make = vec![token(t.inkling), lane(W4cGyreturnEffect::WhenYouCreate(1))];
                on(d, When::Upkeep { your_turn_only: true }, vec![], make);
                let card = Filter {
                    w3ce: W3cECards::SubtypesAny(&["Aura", "Equipment"]),
                    ..graveyard_cards(false, Controller::You)
                };
                on_up_to_one(d, When::Never, card, lane(W4cGyreturnEffect::ReturnAttached(0)));
            },
        ),
        "Venerable Warsinger" => s(
            &["Whenever this creature deals combat damage to a player, you may return target creature card with mana value X or less from your graveyard to the battlefield, where X is the amount of damage this creature dealt to that player."],
            |d, _| {
                let when = When::W4cGyreturn(W4cGyreturnWhen::ThisWithDamageAsX);
                let card = Filter { mana_value_at_most_x: true, ..graveyard_cards(true, Controller::You) };
                may(d, when, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Inspired Skypainter" => s(
            &["When this creature enters and whenever one or more creature tokens you control deal combat damage to a player, this creature becomes prepared."],
            |d, _| {
                let copy = W3cTokens { haste: W3cHaste::UntilEndOfTurn, ..W3cTokens::of(W3cObjs::Slot(0)) };
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Maestro's Gift".into(),
                    cost: ManaCost::parse("{3}{U}{R}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![YOUR_CREATURE], vec![copy.effect()]),
                });
                let prepared = || vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
                on(d, When::Enters, vec![], prepared());
                on(d, When::W4cGyreturn(W4cGyreturnWhen::YourCreatureTokens), vec![], prepared());
            },
        ),
        "Primo, the Unbounded" => s(
            &[
                "Primo enters with twice X +1/+1 counters on it.",
                "Whenever one or more creatures you control with base power 0 deal combat damage to a player, create a 0/0 green and blue Fractal creature token. Put a number of +1/+1 counters on it equal to the damage dealt.",
            ],
            |d, t| {
                d.lp_pb.w4c_gyreturn.enters_with_twice_x_counters = true;
                let when = When::W4cGyreturn(W4cGyreturnWhen::YourBasePowerZeroCreatures);
                let fractal = W4cGyreturnEffect::TokenWithAmountCounters(t.grown("fractal"));
                on(d, when, vec![], vec![lane(fractal)]);
            },
        ),
        "Hofri Ghostforge" => s(
            &[
                "Spirits you control get +1/+1 and have trample and haste.",
                "Whenever another nontoken creature you control dies, exile it. If you do, create a token that's a copy of that creature, except it's a Spirit in addition to its other types and it has \"When this token leaves the battlefield, return the exiled card to its owner's graveyard.\"",
            ],
            |d, _| {
                // Hofri is a Dwarf Cleric: "other" Spirits are every Spirit.
                lord(d, "Spirit");
                d.statics.last_mut().expect("the lord").keywords = Keywords::TRAMPLE.with(Keywords::HASTE);
                let exile = Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Extra, stop: true });
                let copy = W3cTokens {
                    rider: Some(W3cRider(hofri_token)),
                    lki: true,
                    ..W3cTokens::of(W3cObjs::Found)
                };
                let effects = vec![exile, copy.effect(), lane(W4cGyreturnEffect::LinkTokens)];
                on(d, When::W3cC(W3cWhen::Dies(W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE)), vec![], effects);
            },
        ),
        "Quintorius, Loremaster" => s(
            &[
                "At the beginning of your end step, exile target noncreature, nonland card from your graveyard. Create a 3/2 red and white Spirit creature token.",
                "{1}{R}{W}, {T}, Sacrifice a Spirit: Choose target card exiled with Quintorius. You may cast that card this turn without paying its mana cost. If that spell would be put into a graveyard, put it on the bottom of its owner's library instead.",
            ],
            |d, t| {
                let card = Filter { noncreature_nonland: true, ..graveyard_cards(false, Controller::You) };
                let spirit = token(t.grown("spirit_3_2_red_white"));
                let exile = vec![lane(W4cGyreturnEffect::ExileWithSource(0)), spirit];
                on(d, When::EndStep { your_turn_only: true }, vec![card], exile);
                let exiled = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    w4c_gyreturn: W4cGyreturnCards::ExiledWithSource,
                    ..Filter::ANY
                };
                let cast = vec![lane(W4cGyreturnEffect::CastFreeThenBottom(0))];
                let n = activated(d, "{1}{R}{W}", true, vec![exiled], cast);
                d.activated[n].sacrifice_subtype = Some("Spirit");
            },
        ),
        // ---- Finality counters, with the piece Excava's return uses ----
        "Relentless X-ATM092" => s(
            &[
                "This creature can't be blocked except by three or more creatures.",
                "{8}: Return this card from your graveyard to the battlefield tapped with a finality counter on it.",
            ],
            |d, _| {
                d.mana_ext.min_blockers = 3;
                return_this(d, "{8}", true);
            },
        ),
        "From the Rubble" => s(
            &[
                "As this enchantment enters, choose a creature type.",
                "At the beginning of your end step, return target creature card of the chosen type from your graveyard to the battlefield with a finality counter on it.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                let card = Filter { of_source_chosen_type: true, ..graveyard_cards(true, Controller::You) };
                let back = W4cGyreturnEffect::ReturnWithFinality { slot: 0, attacking: false };
                on(d, When::EndStep { your_turn_only: true }, vec![card], vec![lane(back)]);
            },
        ),
        "Winter Soldier, Icy Assassin" => s(
            &[
                "Winter Soldier gets +2/+0 for each Equipment attached to him.",
                "{3}{W}{B}: Return this card from your graveyard to the battlefield with a finality counter on him. Then you may attach an Equipment you control to him.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (2, Some(Scale::LpFEquipmentAttachedToIt));
                let n = return_this(d, "{3}{W}{B}", false);
                let attach = Effect::LaneLpCl(LpClEffect::MayAttachEquipmentToSource);
                d.activated[n].ability.effects.push(attach);
            },
        ),
        "Gastal Thrillroller" => s(
            &[
                "When this Vehicle enters, it becomes an artifact creature until end of turn.",
                "Crew 2",
                "{2}{R}, Discard a card: Return this card from your graveyard to the battlefield with a finality counter on it. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::CrewedSelf]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
                let n = return_this(d, "{2}{R}", false);
                d.activated[n].discard_any_card = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Wolfbat" => s(
            &["Whenever you draw your second card each turn, you may pay {B}. If you do, return this card from your graveyard to the battlefield with a finality counter on it."],
            |d, _| {
                let back = lane(W4cGyreturnEffect::ReturnThisWithFinality { tapped: false });
                let when = When::W4cGyreturn(W4cGyreturnWhen::InGraveyardYouDrawSecond);
                on(d, when, vec![], vec![pay("{B}"), back]);
            },
        ),
        "Grim Reaper, Lethal Legionnaire" => s(
            &["Whenever Grim Reaper attacks, you may pay {3}{B}. When you do, return target creature card from your graveyard to the battlefield tapped and attacking with a finality counter on it."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![pay("{3}{B}"), Effect::Reflexive(1)]);
                let back = W4cGyreturnEffect::ReturnWithFinality { slot: 0, attacking: true };
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![lane(back)]);
            },
        ),
        // ---- Parked ----
        // Waits for lane bugs8 (core-w4-bugs8, `Game::w4c_bugs8_returns`): the choice of what each
        // returning Aura enchants, which `ReturnAllEnchantmentCardsFromGraveyard` makes there. Until
        // it's merged the Auras would stay behind. Then uncomment this, its line in
        // W4_C_GYRETURN_SCRIPTED and its test, and import LpPbEffect.
        // "Eiganjo Dynastorian" => s(
        //     &["Whenever you attack with two or more creatures, this creature becomes prepared."],
        //     |d, _| {
        //         let all = Effect::LaneLpPb(LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard);
        //         d.prepare.card = true;
        //         d.omen = Some(bolt_core::Omen {
        //             name: "Replenish".into(),
        //             cost: ManaCost::parse("{3}{W}").expect("cost"),
        //             instant: false,
        //             spell: Ability::new(vec![], vec![all]),
        //         });
        //         let prepared = vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)];
        //         on(d, When::YouAttackWithAtLeast(2), vec![], prepared);
        //     },
        // ),
        _ => None,
    }
}

pub const W4_C_GYRETURN_SCRIPTED: &[&str] = &[
    "Excava, the Risen Past",
    "Forum Filibuster",
    "Venerable Warsinger",
    "Inspired Skypainter",
    "Primo, the Unbounded",
    "Hofri Ghostforge",
    "Quintorius, Loremaster",
    "Relentless X-ATM092",
    "From the Rubble",
    "Winter Soldier, Icy Assassin",
    "Gastal Thrillroller",
    "Wolfbat",
    "Grim Reaper, Lethal Legionnaire",
    // "Eiganjo Dynastorian", (parked, above)
];
