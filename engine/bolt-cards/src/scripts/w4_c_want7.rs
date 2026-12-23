//! Push 4 core, lane want7: fourteen cards, with what was missing in bolt-core game/w4c_want7.rs. Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want7.rs.
use super::*;
use bolt_core::W4cWant7Effect as Fx;
use bolt_core::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cDAbilities, W3cDAbilityCost,
    W3cDAmount, W3cHCount, W3cHEffect, W3cHKinds, W3cObjs, W3cRider, W3cTokens,
};

const fn lane(e: Fx) -> Effect {
    Effect::LaneW4cWant7(e)
}

/// The lane's pieces of `d`, with its hooks on.
fn ext(d: &mut CardDef) -> &mut bolt_core::W4cWant7Ext {
    let x = &mut d.mana_ext.w4c_want7;
    x.on = true;
    x
}

fn colorless() -> Option<ManaSource> {
    Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    })
}

/// Station (CR 702.184), as Evendo, Waking Haven's and Debris Field Crusher's: tap another creature you
/// control, charge counters equal to its power.
fn station(d: &mut CardDef) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
}

/// "N+ | [these] have [keywords]."
fn at_charge(d: &mut CardDef, n: i32, scope: Scope, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.condition = Some(StaticCondition::KindCountersAtLeast(n));
}

/// "Except it's legendary."
fn legendary(d: &mut CardDef) {
    d.types.legendary = true;
}

#[rustfmt::skip]
pub(super) fn script(name: &str) -> Option<Script> {
    match name {
        "Adagia, Windswept Bastion" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "Station",
                "12+ | {3}{W}, {T}: Create a token that's a copy of target artifact or enchantment you control, except it's legendary. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                station(d);
                let yours = Filter { controller: Controller::You, ..ARTIFACT_OR_ENCHANTMENT };
                let copy = W3cTokens { rider: Some(W3cRider(legendary)), ..W3cTokens::of(W3cObjs::Slot(0)) };
                let n = activated(d, "{3}{W}", true, vec![yours], vec![
                    lane(Fx::AuraCopyNeedsHost),
                    copy.effect(),
                    lane(Fx::AttachAuraCopies),
                ]);
                d.activated[n].sorcery = true;
                d.activated[n].min_kind_counters = 12;
            },
        ),
        "Adaptive Automaton" => s(
            &[
                "As this creature enters, choose a creature type.",
                "This creature is the chosen type in addition to its other types.",
                "Other creatures you control of the chosen type get +1/+1.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                ext(d).is_chosen_type = true;
                static_on(d, Scope::LpUOtherYourCreaturesOfChosenType, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness) = (1, 1);
            },
        ),
        "Dark Fortress" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {B} or {R}. Activate only if this land entered this turn or if you control a basic land.",
            ],
            |d, _| {
                d.mana = colorless();
                ext(d).colors_if_entered_or_basic = Some([false, false, true, true, false]);
            },
        ),
        "Fomori Vault" => s(
            &[
                "{T}: Add {C}.",
                "{3}, {T}, Discard a card: Look at the top X cards of your library, where X is the number of artifacts you control. Put one of those cards into your hand and the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.mana = colorless();
                ext(d);
                let n = activated(d, "{3}", true, vec![], vec![lane(Fx::LookTopPerArtifact)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Hydra's Growth" => s(
            &[
                "Enchant creature",
                "When this Aura enters, put a +1/+1 counter on enchanted creature.",
                "At the beginning of your upkeep, double the number of +1/+1 counters on enchanted creature.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::Enters, vec![], vec![Effect::CountersOnAttached(1)]);
                // To double them is to put that many more on it (CR 701.10e).
                let double = W3cAEffect::Run(N::It(Stat::PlusCounters), Do::Counters(On::Host)).effect();
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![double]);
            },
        ),
        "Iron Spider, Stark Upgrade" => s(
            &[
                "{T}: Put a +1/+1 counter on each artifact creature and/or Vehicle you control.",
                "{2}, Remove two +1/+1 counters from among artifacts you control: Draw a card.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![lane(Fx::CountersArtifactCreaturesAndVehicles)]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                ext(d).plus_counters_from_artifacts = Some((n, 2));
            },
        ),
        "Kid Loki" => s(
            &[
                "Each creature you control that you've put one or more +1/+1 counters on this turn has hexproof.",
                "Whenever you draw your second card each turn, put a +1/+1 counter on Kid Loki.",
            ],
            |d, _| {
                ext(d).hexproof_if_you_put_counters = true;
                on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Mutagen Man, Living Ooze" => s(
            &[
                "Activated abilities of artifact tokens you control cost {1} less to activate.",
                "When Mutagen Man enters, create X Mutagen tokens.",
            ],
            |d, t| {
                let less = W3cDAbilityCost::less(W3cDAbilities::OfYourArtifactTokens, W3cDAmount::Flat(1));
                d.mana_ext.w3c_d.ability_costs.push(less);
                ext(d).enters_trigger_x = true;
                on(d, When::Enters, vec![], vec![Effect::CreateTokensX { def: t.grown("mutagen") }]);
            },
        ),
        "Power Depot" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast artifact spells or activate abilities of artifacts.",
                "Modular 1",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = colorless();
                ext(d).any_color_for_artifacts = true;
                // Modular (CR 702.43a), as Arcbound Ravager's; its counters are remembered (game/w3c_h.rs).
                d.lp_pb.w3c_h.on = true;
                d.enters_counters = Some((1, Condition::Always));
                const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
                let share = W3cHEffect::With { count: W3cHCount::OnSource(W3cHKinds::PLUS), e: &SHARE };
                let machine = Filter { artifact_cards: true, ..CREATURE };
                may(d, When::ThisPutIntoGraveyardFromBattlefield, vec![machine], vec![Effect::LaneW3cH(share)]);
            },
        ),
        "PuPu UFO" => s(
            &[
                "{T}: You may put a land card from your hand onto the battlefield.",
                "{3}: Until end of turn, this creature's base power becomes equal to the number of Towns you control.",
            ],
            |d, _| {
                ext(d);
                activated(d, "", true, vec![], vec![Effect::MayPutLandFromHand]);
                activated(d, "{3}", false, vec![], vec![lane(Fx::BasePowerPerSubtype("Town"))]);
            },
        ),
        "Resonating Lute" => s(
            &[
                "Lands you control have \"{T}: Add two mana of any one color. Spend this mana only to cast instant and sorcery spells.\"",
                "{T}: Draw a card. Activate only if you have seven or more cards in your hand.",
            ],
            |d, _| {
                ext(d);
                d.lands_you_control_have = vec![Activated {
                    tap: true,
                    ability: Ability::new(vec![], vec![lane(Fx::AddOneColorForSpells(2))]),
                    ..Activated::default()
                }];
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].min_cards_in_hand = 7;
            },
        ),
        "Season of Growth" => s(
            &[
                "Whenever a creature you control enters, scry 1.",
                "Whenever you cast a spell that targets a creature you control, draw a card.",
            ],
            |d, _| {
                ext(d);
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::Scry { n: 1 }]);
                on(d, When::W4cYouCastSpellTargetingYourCreature, vec![], vec![draw(1)]);
            },
        ),
        "Secluded Starforge" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Tap X untapped artifacts you control: Target creature gets +X/+0 until end of turn. Activate only as a sorcery.",
                "{5}, {T}: Create a 2/2 colorless Robot artifact creature token.",
            ],
            |d, t| {
                d.mana = colorless();
                let pump = Do::Pump { on: On::Slot(0), power: 1, toughness: 0 };
                let n = activated(d, "{2}", true, vec![CREATURE], vec![W3cAEffect::Run(N::X, pump).effect()]);
                d.activated[n].sorcery = true;
                ext(d).taps_x_artifacts = Some(n);
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_2_2_artifact"), n: 1 };
                activated(d, "{5}", true, vec![], vec![robot]);
            },
        ),
        "The Seriema" => s(
            &[
                "When The Seriema enters, search your library for a legendary creature card, reveal it, put it into your hand, then shuffle.",
                "Station",
                "7+ | Flying",
                "Other tapped legendary creatures you control have indestructible.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPdLegendaryCreature, SearchTo::Hand)]);
                station(d);
                d.station_creature_at = 7;
                // Both are printed in the 7+ box.
                at_charge(d, 7, Scope::This, Keywords::FLYING);
                at_charge(d, 7, Scope::W4cOtherYourTappedLegendaryCreatures, Keywords::INDESTRUCTIBLE);
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT7_SCRIPTED: &[&str] = &[
    "Adagia, Windswept Bastion",
    "Adaptive Automaton",
    "Dark Fortress",
    "Fomori Vault",
    "Hydra's Growth",
    "Iron Spider, Stark Upgrade",
    "Kid Loki",
    "Mutagen Man, Living Ooze",
    "Power Depot",
    "PuPu UFO",
    "Resonating Lute",
    "Season of Growth",
    "Secluded Starforge",
    "The Seriema",
];
