//! Cards push 4, engine lane rest2: cards of several precon decks that waited for lanes type, scope,
//! p11, p1 and p2 (engine: bolt-core game/w4c_rest2.rs, game/w4c_type.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_rest2.rs.

use super::*;
use bolt_core::effect::LpPaEffect;
use bolt_core::W4cP11Check::{AnyOf, Land, Subtype};
use bolt_core::{
    P5Is, P5Static, W4cBecome, W4cP1Event, W4cP1Was, W4cP1When, W4cP1Who, W4cP1Whose, W4cP2Gives, W4cP2Who,
    W4cPt, W4cRest2Effect, W4cScopeEffect, W4cTypeDoes, W4cTypeEffect, W4cTypeOf, W4cTypeStatic, W4cTypeWho,
};

const fn rest2(e: W4cRest2Effect) -> Effect {
    Effect::LaneW4cRest2(e)
}

/// "[Group] get +P/+0 and have [keywords]."
fn group(d: &mut CardDef, who: &'static [P5Is], power: i32, keywords: Keywords) {
    static_on(d, Scope::W4cP5(P5Static::of(who)), false, keywords);
    d.statics.last_mut().expect("just added").power = power;
}

/// A continuous type-changing effect, listed by a static that says nothing itself.
fn continuous(d: &mut CardDef, of: W4cTypeOf, how: W4cBecome) {
    static_on(d, Scope::This, false, Keywords::NONE);
    d.mana_ext.w4c_type.statics.push(W4cTypeStatic {
        of,
        enchantments: 0,
        does: W4cTypeDoes::Become(how),
    });
}

/// "Any number of target ...": more slots than permanents a real game has (as lane p11's).
const ANY_NUMBER: usize = 100;
const WHITE: u8 = 0;

/// CR 700.12.
const OUTLAW: P5Is = P5Is::Any(&[
    P5Is::Subtype("Assassin"),
    P5Is::Subtype("Mercenary"),
    P5Is::Subtype("Pirate"),
    P5Is::Subtype("Rogue"),
    P5Is::Subtype("Warlock"),
]);

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Kirri, Talented Sprout" => s(
            &[
                "Other Plants and Treefolk you control get +2/+0.",
                "At the beginning of each of your postcombat main phases, return target Plant, Treefolk, or land card from your graveyard to your hand.",
            ],
            |d, _| {
                let plants = &[
                    P5Is::You,
                    P5Is::Other,
                    P5Is::Any(&[P5Is::Subtype("Plant"), P5Is::Subtype("Treefolk")]),
                ];
                group(d, plants, 2, Keywords::NONE);
                let card = Filter {
                    w4c_p11: &[AnyOf(&[Subtype("Plant"), Subtype("Treefolk"), Land])],
                    ..graveyard_cards(false, Controller::You)
                };
                on(d, When::PostcombatMainYourTurn, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Rienne, Angel of Rebirth" => s(
            &[
                "Other multicolored creatures you control get +1/+0.",
                "Whenever another multicolored creature you control dies, return it to its owner's hand at the beginning of the next end step.",
            ],
            |d, _| {
                group(
                    d,
                    &[P5Is::You, P5Is::Other, P5Is::Creature, P5Is::Multicolored],
                    1,
                    Keywords::NONE,
                );
                let was = &[W4cP1Was::Creature, W4cP1Was::Multicolored];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Another, W4cP1Whose::You, was);
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                let back = Effect::LaneLpPa(LpPaEffect::ReturnSlotToHandAtNextEnd(0));
                on(d, When::LaneW4cP1(dies), vec![that], vec![back]);
            },
        ),
        "Vihaan, Goldwaker" => s(
            &[
                "Other outlaws you control have vigilance and haste.",
                "At the beginning of combat on your turn, you may have Treasures you control become 3/3 Construct Assassin artifact creatures in addition to their other types until end of turn.",
            ],
            |d, _| {
                let keywords = Keywords::VIGILANCE.with(Keywords::HASTE);
                group(d, &[P5Is::You, P5Is::Other, OUTLAW], 0, keywords);
                let how = W4cBecome {
                    creature: true,
                    artifact: true,
                    subtypes: &["Construct", "Assassin"],
                    base_pt: Some(W4cPt::Fixed(3, 3)),
                    ..W4cBecome::default()
                };
                // Vihaan as a Treasure (Minimus Containment) has lost this ability.
                let become_ = Effect::LaneW4cType(W4cTypeEffect::Become {
                    who: W4cTypeWho::OtherYours("Treasure"),
                    how,
                    for_good: false,
                });
                may(d, When::BeginCombatYourTurn, vec![], vec![become_]);
            },
        ),
        "The Bears of Littjara" => s(
            &[
                "I — Create a 2/2 blue Shapeshifter creature token with changeling.",
                "II — Any number of target Shapeshifter creatures you control have base power and toughness 4/4.",
                "III — Choose up to one target creature or planeswalker. Each creature with power 4 or greater you control deals damage equal to its power to that permanent.",
            ],
            |d, t| {
                let token = Effect::CreateToken { who: Who::You, def: t.shapeshifter_changeling_blue, n: 1 };
                chapter(d, 1, Ability::new(vec![], vec![token]));
                let shifter = Filter { w4c_p11: &[Subtype("Shapeshifter")], ..YOUR_CREATURE };
                let how = W4cBecome { base_pt: Some(W4cPt::Fixed(4, 4)), ..W4cBecome::default() };
                let four = rest2(W4cRest2Effect::TargetsBecome(how));
                chapter(d, 2, up_to(vec![shifter; ANY_NUMBER], vec![four]));
                let bite = rest2(W4cRest2Effect::EachStrongDamages { slot: 0, power: 4 });
                chapter(d, 3, up_to(vec![CREATURE_OR_PLANESWALKER], vec![bite]));
            },
        ),
        "Dune Chanter" => s(
            &[
                "Lands you control and land cards you own that aren't on the battlefield are Deserts in addition to their other types.",
                "Lands you control have \"{T}: Add one mana of any color.\"",
                "{T}: Mill two cards. You gain 1 life for each land card milled this way.",
            ],
            |d, _| {
                let deserts = W4cBecome { subtypes: &["Desert"], ..W4cBecome::default() };
                continuous(d, W4cTypeOf::YourLandsAnywhere, deserts);
                d.mana_ext.lands_tap_any_color = true; // as Joiner Adept
                activated(d, "", true, vec![], vec![rest2(W4cRest2Effect::MillGainPerLand(2))]);
            },
        ),
        "Exterminatus" => s(
            &[
                "Nonland permanents your opponents control lose indestructible until end of turn.",
                "Destroy all nonland permanents.",
            ],
            |d, _| {
                let lose = rest2(W4cRest2Effect::OpponentsNonlandsLose(Keywords::INDESTRUCTIBLE));
                spell(d, vec![], vec![lose, rest2(W4cRest2Effect::DestroyNonlands)]);
            },
        ),
        "Eight-and-a-Half-Tails" => s(
            &[
                "{1}{W}: Target permanent you control gains protection from white until end of turn.",
                "{1}: Target spell or permanent becomes white until end of turn.",
            ],
            |d, _| {
                let yours = Filter { controller: Controller::You, ..PERMANENT };
                let shield = rest2(W4cRest2Effect::ProtectionFromColor { slot: 0, color: WHITE });
                activated(d, "{1}{W}", false, vec![yours], vec![shield]);
                let any = Filter { spells: true, ..PERMANENT };
                let white = rest2(W4cRest2Effect::BecomesColor { slot: 0, color: WHITE });
                activated(d, "{1}", false, vec![any], vec![white]);
            },
        ),
        "Curse of Conformity" => s(
            &[
                "Enchant player",
                "Nonlegendary creatures enchanted player controls have base power and toughness 3/3 and lose all creature types.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let how = W4cBecome {
                    base_pt: Some(W4cPt::Fixed(3, 3)),
                    no_creature_types: true,
                    ..W4cBecome::default()
                };
                continuous(d, W4cTypeOf::EnchantedPlayersNonlegendaryCreatures, how);
            },
        ),
        "Extraction Integrant" => s(
            &["Artifact creatures you control have menace and \"Whenever a creature blocks this creature, that creature gets -1/-1 until end of turn.\""],
            |d, _| {
                group(d, &[P5Is::You, P5Is::Artifact, P5Is::Creature], 0, Keywords::MENACE);
                // The blocker is the trigger's `extra`, as an attacker is for this effect of lane scope.
                let shrink = Effect::LaneW4cScope(W4cScopeEffect::PumpAttacker { power: -1, toughness: -1 });
                let gives = W4cP2Gives::trigger(When::W4cRest2CreatureBlocksThis, vec![], vec![shrink]);
                let who = W4cP2Who { artifact: true, ..W4cP2Who::YOUR_CREATURES };
                d.mana_ext.w4c_p2.grant(who, gives);
            },
        ),
        "Tyranid Prime" => s(
            &["Evolve", "Synapse Creature — Other creatures you control have evolve."],
            |d, _| {
                // As Gyre Sage's.
                let that = Filter { triggering: true, ..Filter::CREATURE };
                let evolve = vec![Effect::Evolve(0)];
                on(d, When::AnotherCreatureYouControlEnters, vec![that], evolve.clone());
                let gives = W4cP2Gives::trigger(When::AnotherCreatureYouControlEnters, vec![that], evolve);
                d.mana_ext.w4c_p2.grant(W4cP2Who::YOUR_OTHER_CREATURES, gives);
            },
        ),
        _ => None,
    }
}

/// Every card this lane scripts.
pub const W4_C_REST2_SCRIPTED: &[&str] = &[
    "Kirri, Talented Sprout",
    "Rienne, Angel of Rebirth",
    "Vihaan, Goldwaker",
    "The Bears of Littjara",
    "Dune Chanter",
    "Exterminatus",
    "Eight-and-a-Half-Tails",
    "Curse of Conformity",
    "Extraction Integrant",
    "Tyranid Prime",
];
