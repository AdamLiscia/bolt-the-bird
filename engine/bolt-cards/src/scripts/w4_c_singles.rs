//! Push 4 core, lane SINGLES: precon cards that each missed one piece. Engine in
//! bolt-core/src/game/w4c_singles.rs, tests in tests/w4_c_singles.rs.

use super::*;
use bolt_core::{G5Effect, LpPbEffect};
use bolt_core::{W4cSinglesEffect as Op, W4cSinglesKind as Kind};

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cSingles(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Thirst for Meaning" => s(
            &["Draw three cards. Then discard two cards unless you discard an enchantment card."],
            |d, _| spell(d, vec![], vec![draw(3), op(Op::DiscardTwoUnless(Kind::Enchantment))]),
        ),
        "Alpharael, Dreaming Acolyte" => s(
            &[
                "When Alpharael enters, draw two cards. Then discard two cards unless you discard an artifact card.",
                "During your turn, Alpharael has deathtouch.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(2), op(Op::DiscardTwoUnless(Kind::Artifact))]);
                static_on(d, Scope::This, true, Keywords::DEATHTOUCH);
            },
        ),
        "Summary Dismissal" => s(&["Exile all other spells and counter all abilities."], |d, _| {
            spell(d, vec![], vec![op(Op::ExileSpellsCounterAbilities)])
        }),
        "Reverse the Polarity" => s(
            &[
                "Choose one —",
                "• Counter all other spells.",
                "• Switch each creature's power and toughness until end of turn.",
                "• Creatures can't be blocked this turn.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![op(Op::CounterOtherSpells)]),
                        Ability::new(vec![], vec![op(Op::SwitchAllCreatures)]),
                        Ability::new(vec![], vec![Effect::CreaturesUnblockableThisTurn]),
                    ],
                );
            },
        ),
        "Oblivion Sower" => s(
            &[
                "When you cast this spell, target opponent exiles the top four cards of their library, then you may put any number of land cards that player owns from exile onto the battlefield under your control.",
            ],
            |d, _| on(d, When::CastThisSpell, vec![OPPONENT], vec![op(Op::ExileTopThenLands { slot: 0, n: 4 })]),
        ),
        "Feasting Hobbit" => s(
            &["Devour Food 3", "Creatures with power less than this creature's power can't block it."],
            |d, _| {
                d.mana_ext.devour = 3;
                d.lp_pb.w4c_singles.devour_foods = true;
                d.not_blocked_by_lesser_power = true;
            },
        ),
        // "Any number of targets" as Morningtide's Light (cap 12).
        "Inversion Behemoth" => s(
            &[
                "At the beginning of combat on your turn, switch the power and toughness of each of any number of target creatures until end of turn.",
            ],
            |d, _| {
                const UP_TO: u8 = 12;
                let effects = (0..UP_TO).map(|k| op(Op::SwitchPt(k))).collect();
                let ability = up_to(vec![CREATURE; UP_TO as usize], effects);
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
            },
        ),
        "Aquamoeba" => s(
            &["Discard a card: Switch this creature's power and toughness until end of turn."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![op(Op::SwitchSource)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        // As Raging Ravine; the gained ability works only while it's a creature from its own.
        "Wandering Fumarole" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U} or {R}.",
                "{2}{U}{R}: Until end of turn, this land becomes a 1/4 blue and red Elemental creature with \"{0}: Switch this creature's power and toughness until end of turn.\" It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 1,
                    toughness: 4,
                    subtypes: &["Elemental"],
                    keywords: Keywords::NONE,
                    colors: Some([false, true, false, true, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{2}{U}{R}", false, vec![], vec![animate]);
                let n = activated(d, "{0}", false, vec![], vec![op(Op::SwitchSource)]);
                d.activated[n].lpa_only_if = Some(Condition::AnimatedByOwnAbility);
            },
        ),
        "Chandra, Awakened Inferno" => s(
            &[
                "This spell can't be countered.",
                "+2: Each opponent gets an emblem with \"At the beginning of your upkeep, this emblem deals 1 damage to you.\"",
                "−3: Chandra deals 3 damage to each non-Elemental creature.",
                "−X: Chandra deals X damage to target creature or planeswalker. If a permanent dealt damage this way would die this turn, exile it instead.",
            ],
            |d, _| {
                d.uncounterable = true;
                on(d, When::Never, vec![], vec![damage(1, Recipient::You)]); // trigger 0: the emblem's
                loyalty(d, 2, Ability::new(vec![], vec![op(Op::EachOpponentUpkeepEmblem(0))]));
                let burn = Effect::LaneLpPb(LpPbEffect::G5(G5Effect::DamageEachCreatureExceptSubtype(3, "Elemental")));
                loyalty(d, -3, Ability::new(vec![], vec![burn]));
                let x = Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![op(Op::DamageXExileIfDies(0))]);
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, x);
            },
        ),
        // ---- Parked: each waits for a lane that isn't merged here ----
        // Tokens: core-w4-tokens ("horror_2_2_black_enchantment").
        // "Phenomenon Investigators" => s(
        //     &[
        //         "As this creature enters, choose Believe or Doubt.",
        //         "• Believe — Whenever a nontoken creature you control dies, create a 2/2 black Horror enchantment creature token.",
        //         "• Doubt — At the beginning of your end step, you may return a nonland permanent you own to your hand. If you do, draw a card.",
        //     ],
        //     |d, t| {
        //         d.enter_modes = true;
        //         let horror = Effect::CreateToken { who: Who::You, def: t.grown("horror_2_2_black_enchantment"), n: 1 };
        //         let any = W3cWhich { other: false, ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE }; // itself too
        //         conditional(d, When::W3cC(W3cWhen::Dies(any)), Condition::ChosenMode(0), vec![], vec![horror]);
        //         let back = vec![op(Op::MayReturnOwnedNonlandDraw)];
        //         conditional(d, When::EndStep { your_turn_only: true }, Condition::ChosenMode(1), vec![], back);
        //     },
        // ),
        // Tokens: core-w4-tokens ("vampire_demon_4_3_white_black_flying").
        // "Promise of Aclazotz // Foul Rebirth" => s(
        //     &[
        //         "At the beginning of your end step, you may sacrifice a non-Demon creature. If you do, populate.",
        //         "Omen: Sacrifice a non-Demon creature. If you do, create a 4/3 white and black Vampire Demon creature token with flying.",
        //     ],
        //     |d, t| {
        //         let end = When::EndStep { your_turn_only: true };
        //         on(d, end, vec![], vec![op(Op::SacrificeNonDemon { may: true }), Effect::Populate]);
        //         let demon = Effect::CreateToken { who: Who::You, def: t.grown("vampire_demon_4_3_white_black_flying"), n: 1 };
        //         omen(d, Ability::new(vec![], vec![op(Op::SacrificeNonDemon { may: false }), demon]));
        //     },
        // ),
        // Tokens: "ox_2_4_white", on core-w3-j, core-w3-m and core-w3-w.
        // "Liberated Livestock" => s(
        //     &["When this creature dies, create a 1/1 white Cat creature token with lifelink, a 1/1 white Bird creature token with flying, and a 2/4 white Ox creature token. For each of those tokens, you may put an Aura card from your hand and/or graveyard onto the battlefield attached to it."],
        //     |d, t| {
        //         let made = |key| op(Op::TokenForAuras(t.grown(key)));
        //         let effects = vec![made("cat_1_1_white_lifelink"), made("bird_1_1_white_flying"), made("ox_2_4_white"), op(Op::AurasForTokens)];
        //         on(d, When::Dies, vec![], effects);
        //     },
        // ),
        // Tokens: core-w4-tokens ("aetherborn_x_black"); and core-w4-doublers, which puts every gain of
        // {E} through `w4c_doublers_get_energy`: `Game::w4c_singles_energy` belongs in there, once.
        // "Aether Refinery" => s(
        //     &[
        //         "If you would get one or more {E} , you get twice that many {E} instead.",
        //         "{T}: You get {E}, then you may pay one or more {E}. If you do, create an X/X black Aetherborn creature token, where X is the amount of {E} paid this way.",
        //     ],
        //     |d, t| {
        //         d.lp_pb.w3c_h.on = true;
        //         d.lp_pb.w4c_singles.energy_doubled = true;
        //         let pay = Effect::LaneW3cH(W3cHEffect::MayPayAnyEnergy { then: &[] });
        //         let token = op(Op::TokenXxEnergyPaid(t.grown("aetherborn_x_black")));
        //         activated(d, "", true, vec![], vec![Effect::Energy(1), pay, token]);
        //     },
        // ),
        // Type: core-w4-type (`W4cTypeEffect::ReturnAs`).
        // "The Master, Transcendent" => s(
        //     &[
        //         "When The Master enters, target player gets two rad counters.",
        //         "{T}: Put target creature card in a graveyard that was milled this turn onto the battlefield under your control. It's a green Mutant with base power and toughness 3/3.",
        //     ],
        //     |d, _| {
        //         let who = Who::TargetPlayer(0);
        //         let rad = Effect::LaneLpN(LpNEffect::GetRad { who, each_player: false, n: 2, trigger: 1 });
        //         on(d, When::Enters, vec![Filter::PLAYER], vec![rad]);
        //         on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
        //         let how = W4cBecome {
        //             only_creature_type: Some("Mutant"),
        //             colors: Some([false, false, false, false, true]),
        //             base_pt: Some(W4cPt::Fixed(3, 3)),
        //             ..W4cBecome::default()
        //         };
        //         let milled = Filter { w3ce: W3cECards::MilledThisTurn, ..graveyard_cards(true, Controller::Any) };
        //         let back = Effect::LaneW4cType(W4cTypeEffect::ReturnAs { slot: 0, how });
        //         activated(d, "", true, vec![milled], vec![back]);
        //     },
        // ),
        // Restrict: core-w4-restrict, plus a `W4cRestrictWhom` for "you" alone (its `You` also covers
        // your planeswalkers, which this creature may attack).
        // "Fealty to the Realm" => s(
        //     &[
        //         "Enchant creature",
        //         "When this Aura enters, you become the monarch.",
        //         "The monarch controls enchanted creature.",
        //         "Enchanted creature attacks each combat if able and can't attack you.",
        //     ],
        //     |d, _| {
        //         d.aura = true;
        //         d.spell = Some(Ability::new(vec![CREATURE], vec![]));
        //         on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
        //         d.lp_pb.w4c_singles.monarch_controls_enchanted = true;
        //         // rule(d, Rule::MustAttack(These::all(Whose::Attached), Goal::Any));
        //         // rule(d, Rule::CantAttack(These::all(Whose::Attached), Whom::<you alone>));
        //     },
        // ),
        _ => None,
    }
}

pub const W4_C_SINGLES_SCRIPTED: &[&str] = &[
    "Thirst for Meaning",
    "Alpharael, Dreaming Acolyte",
    "Summary Dismissal",
    "Reverse the Polarity",
    "Oblivion Sower",
    "Feasting Hobbit",
    "Inversion Behemoth",
    "Aquamoeba",
    "Wandering Fumarole",
    "Chandra, Awakened Inferno",
];
