//! Cards push 4, lane small2: cards finished by this lane's small pieces (bolt-core
//! game/w4c_small2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_small2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{
    W3cDAmount, W3cDCount, W3cHCount, W3cHEffect, W4cSmall2Effect, W4cSmall2Targets, W4cSmall2When,
};

fn small2(e: W4cSmall2Effect) -> Effect {
    Effect::LaneW4cSmall2(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- targets ----
        "Groundskeeper" => s(&["{1}{G}: Return target basic land card from your graveyard to your hand."], |d, _| {
            let land = Filter {
                w4c_small2: W4cSmall2Targets::BasicLand,
                ..graveyard_cards(false, Controller::You)
            };
            activated(d, "{1}{G}", false, vec![land], vec![Effect::Bounce(0)]);
        }),
        "Ghost of Ramirez DePietro" => s(
            &[
                "Ghost of Ramirez DePietro can't be blocked by creatures with toughness 3 or greater.",
                "Whenever Ghost of Ramirez DePietro deals combat damage to a player, choose up to one target card in a graveyard that was discarded or put there from a library this turn. Put that card into its owner's hand.",
                "Partner",
            ],
            |d, _| {
                d.lp_pb.w4c_small2.on = true; // discards are remembered from the start of the game
                d.lp_pb.w4c_small2.no_blockers_with_toughness_at_least = Some(3);
                let card = Filter {
                    w4c_small2: W4cSmall2Targets::DiscardedOrFromLibraryThisTurn,
                    ..graveyard_cards(false, Controller::Any)
                };
                d.triggers.push(Trigger {
                    when: When::DealsCombatDamageToPlayer,
                    ability: up_to(vec![card], vec![Effect::Bounce(0)]),
                });
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Endless Detour" => s(
            &["The owner of target spell, nonland permanent, or card in a graveyard puts it on their choice of the top or bottom of their library."],
            |d, _| {
                let any = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    spells: true,
                    graveyard: Some(false),
                    w4c_small2: W4cSmall2Targets::OrAnyGraveyardCard,
                    ..Filter::ANY
                };
                spell(d, vec![any], vec![small2(W4cSmall2Effect::OwnerPutsOnTopOrBottom(0))]);
            },
        ),
        // ---- choices ----
        "Survivor's Med Kit" => s(
            &[
                "{1}, {T}: Choose one that hasn't been chosen —",
                "• Stimpak — Draw a card.",
                "• Fancy Lads Snack Cakes — Create a Food token.",
                "• RadAway — Target player loses all rad counters. Sacrifice this artifact.",
            ],
            |d, t| {
                // One activated ability for each mode; each can be chosen once by this object.
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let player = Filter { players: true, creatures: false, planeswalkers: false, ..Filter::ANY };
                let rad = vec![small2(W4cSmall2Effect::LosesAllRad(0)), Effect::SacrificeSource];
                for (targets, effects) in [(vec![], vec![draw(1)]), (vec![], vec![food]), (vec![player], rad)] {
                    let n = activated(d, "{1}", true, targets, effects);
                    d.activated[n].w4c_small2.unchosen_mode = true;
                }
            },
        ),
        "Shifting Ceratops" => s(
            &[
                "This spell can't be countered.",
                "Protection from blue",
                "{G}: This creature gains your choice of reach, trample, or haste until end of turn.",
            ],
            |d, _| {
                d.uncounterable = true;
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, true, false, false, false];
                let gains = W4cSmall2Effect::GainsOneOf(&[Keywords::REACH, Keywords::TRAMPLE, Keywords::HASTE]);
                activated(d, "{G}", false, vec![], vec![small2(gains)]);
            },
        ),
        "Zimone's Hypothesis" => s(
            &["You may put a +1/+1 counter on a creature. Then choose odd or even. Return each creature with power of the chosen quality to its owner's hand."],
            |d, _| {
                let effects = vec![
                    small2(W4cSmall2Effect::MayPutCounterOnCreature),
                    small2(W4cSmall2Effect::BounceByPower),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Twins of Discord" => s(
            &[
                "Whenever you attack, choose odd or even. Creatures with mana value of that quality can't block this turn.",
                "Each other colorless creature you control has bloodthirst 2.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![small2(W4cSmall2Effect::CantBlockByManaValue)]);
                d.lp_pb.w4c_small2.others_colorless_bloodthirst = 2;
            },
        ),
        // ---- sacrifices ----
        "Spirit-Sister's Call" => s(
            &["At the beginning of your end step, choose target permanent card in your graveyard. You may sacrifice a permanent that shares a card type with the chosen card. If you do, return the chosen card from your graveyard to the battlefield and it gains \"If this permanent would leave the battlefield, exile it instead of putting it anywhere else.\""],
            |d, _| {
                d.lp_pb.w4c_small2.on = true;
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let back = small2(W4cSmall2Effect::MaySacrificeToReturn(0));
                on(d, When::EndStep { your_turn_only: true }, vec![card], vec![back]);
            },
        ),
        // ---- attachments ----
        "Siona, Captain of the Pyleas" => s(
            &[
                "When Siona enters, look at the top seven cards of your library. You may reveal an Aura card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Whenever an Aura you control becomes attached to a creature you control, create a 1/1 white Human Soldier creature token.",
            ],
            |d, t| {
                let look = Effect::LookAtTop {
                    n: 7,
                    pick: Pick::SubtypesAny(&["Aura"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("human_soldier_1_1_white"), n: 1 };
                on(d, When::W4cSmall2(W4cSmall2When::YourAuraAttachedToYourCreature), vec![], vec![soldier]);
            },
        ),
        "Warbriar Blessing" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, enchanted creature fights up to one target creature you don't control.",
                "Enchanted creature gets +0/+2.",
            ],
            |d, _| {
                d.lp_pb.w4c_small2.on = true;
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                let fight = up_to(vec![OPP_CREATURE], vec![small2(W4cSmall2Effect::EnchantedFights(0))]);
                d.triggers.push(Trigger { when: When::Enters, ability: fight });
                attached(d, false, 0, 2, Keywords::NONE);
            },
        ),
        // ---- energy ----
        "Izzet Generatorium" => s(
            &[
                "If you would get one or more {E} , you get that many plus one {E} instead.",
                "{T}: Draw a card. Activate only if you've paid or lost four or more {E} this turn.",
            ],
            |d, _| {
                d.lp_pb.w4c_small2.energy_plus_one = true;
                let n = activated(d, "", true, vec![], vec![draw(1)]);
                d.activated[n].w4c_small2.min_energy_spent = 4;
            },
        ),
        "Blaster Hulk" => s(
            &[
                "This spell costs {1} less to cast for each {E}  you've paid or lost this turn.",
                "Whenever this creature attacks, you get {E}{E}, then you may pay eight {E}. When you do, this creature deals 8 damage divided as you choose among up to eight targets.",
            ],
            |d, _| {
                d.lp_pb.w4c_small2.on = true;
                d.lp_pb.w3c_h.on = true;
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::W4cSmall2EnergySpentThisTurn, 1));
                let pay = Effect::LaneW3cH(W3cHEffect::MayPayEnergy {
                    n: W3cHCount::Fixed(8),
                    then: &[Effect::Reflexive(1)],
                });
                on(d, When::Attacks, vec![], vec![Effect::Energy(2), pay]);
                let mut eight = up_to(vec![Filter::ANY; 8], vec![Effect::DividedDamage]);
                eight.divide = 8;
                d.triggers.push(Trigger { when: When::Never, ability: eight });
            },
        ),
        // ---- entering ----
        "Celes, Rune Knight" => s(
            &[
                "When Celes enters, discard any number of cards, then draw that many cards plus one.",
                "Whenever one or more other creatures you control enter, if one or more of them entered from a graveyard or was cast from a graveyard, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                // "That many plus one": that many, then one more.
                on(d, When::Enters, vec![], vec![Effect::DiscardUpToThenDrawThatMany(u8::MAX), draw(1)]);
                let when = When::W4cSmall2(W4cSmall2When::OtherCreaturesEnterOneFromGraveyard);
                on(d, when, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        _ => None,
    }
}

/// This lane's cards; every one has a behaviour test in tests/w4_c_small2.rs.
pub const W4_C_SMALL2_SCRIPTED: &[&str] = &[
    "Groundskeeper",
    "Ghost of Ramirez DePietro",
    "Endless Detour",
    "Survivor's Med Kit",
    "Shifting Ceratops",
    "Zimone's Hypothesis",
    "Twins of Discord",
    "Spirit-Sister's Call",
    "Siona, Captain of the Pyleas",
    "Warbriar Blessing",
    "Izzet Generatorium",
    "Blaster Hulk",
    "Celes, Rune Knight",
];
