//! Cards push 3, Standard lane S1: card-only scripts (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G13Effect, G5Effect, GrowPcEffect, GrowPdEffect, LpPaEffect, LpPbEffect, S13Effect};

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn g13(e: G13Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G13(e))
}

/// "Empower Jace N" (as Jace's Machinations, pg_grow_r13_pb).
fn empower_jace(t: &Tokens, n: u8) -> Effect {
    g13(G13Effect::EmpowerJace {
        n,
        def: t.grown("jace_empower"),
    })
}

/// "Basic landcycling {N}" (as Ash Barrens).
fn basic_landcycling(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![search(SearchFor::BasicLand, SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
}

/// "Exile the top card of your library. Until the end of your next turn, you may play it": your own
/// next turn with any number of players (`ExileTopToPlayAll` counts two turns ahead).
fn exile_top_until_next_turn() -> Effect {
    Effect::LaneLpPb(LpPbEffect::ExileTopPlayableUntilYourNextTurn {
        creature_subtype: None,
    })
}

/// "{1}, {T}: Add one mana of any color." (as Talon Gates of Madara, pg_grow_r13_pb).
fn any_color_for_one(d: &mut CardDef) {
    let cost = ManaCost::parse("{1}").expect("a mana cost");
    d.paid_mana = Some((cost, [ManaSource::of(&Color::ALL), ManaSource::default()]));
}

/// "that creature": the object that caused the trigger.
const THAT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

/// `n` `def` tokens for you.
fn make_token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- trk ----
        // One "or another" trigger is its own enters trigger plus the "another creature" one.
        "Captain Kathryn Janeway" => s(
            &[
                "You may play an additional land on each of your turns.",
                "Whenever Captain Janeway or another creature you control enters, that creature explores.",
            ],
            |d, _| {
                d.extra_land_drops = 1;
                on(d, When::Enters, vec![THAT], vec![Effect::Explore(0)]);
                on(d, When::AnotherCreatureYouControlEnters, vec![THAT], vec![Effect::Explore(0)]);
            },
        ),
        "Troubling Tribbles" => s(
            &["This creature can't block.", "At the beginning of your upkeep, create a token that's a copy of this creature."],
            |d, _| {
                d.cant_block = true;
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![copy]);
            },
        ),
        // The first mode as Stifle.
        "Subcommander T'Pol" => s(
            &[
                "When Subcommander T'Pol enters, choose one —",
                "• Counter target activated or triggered ability.",
                "• Tap up to one target artifact or creature. Put a stun counter on it.",
            ],
            |d, _| {
                let ability = Filter { abilities: true, spells: false, ..SPELL };
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![ability], vec![Effect::CounterSpellOrAbility(0)]),
                        up_to(vec![Filter { artifacts: true, ..CREATURE }], vec![Effect::TapAndStun(0)]),
                    ],
                );
            },
        ),
        "Encounter the Unknown" => s(
            &[
                "Choose one —",
                "• Come in Peace — Exile the top two cards of your library. Until the end of your next turn, you may play those cards.",
                "• Shoot to Kill — Encounter the Unknown deals 2 damage to each creature and each player.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![exile_top_until_next_turn(), exile_top_until_next_turn()]),
                        Ability::new(
                            vec![],
                            vec![damage(2, Recipient::EachCreature { without_flying: false }), damage(2, Recipient::EachPlayer)],
                        ),
                    ],
                );
            },
        ),
        "Federation Outpost" => s(
            &[
                "This land enters tapped unless you control two or more other lands.",
                "When this land enters untapped, choose one —",
                "• You gain 2 life.",
                "• Surveil 1.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                d.mana_ext.enters_tapped_unless_other_lands = 2;
                d.mana = Some(ManaSource::of(&[Color::White]));
                on_modal(
                    d,
                    When::EntersUntapped,
                    None,
                    vec![
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]),
                        Ability::new(vec![], vec![Effect::Surveil { n: 1 }]),
                    ],
                );
            },
        ),
        "Test of Conviction" => s(
            &[
                "Choose one —",
                "• Battle Stations — Put a +1/+1 counter on each creature you control.",
                "• Begin Negotiations — Target opponent draws a card. You draw two cards.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
                        Ability::new(vec![opponent], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }, draw(2)]),
                    ],
                );
            },
        ),
        "D'Ghor Bloodletter" => s(
            &[
                "When this creature enters, choose one —",
                "• All other creatures get -1/-1 until end of turn.",
                "• Each player sacrifices a creature of their choice.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![], vec![lane(LpPaEffect::OtherCreaturesGetUntilEot(-1, -1))]),
                        Ability::new(vec![], vec![Effect::GrowPd(GrowPdEffect::EachPlayerSacrificesCreatureTogether)]),
                    ],
                );
            },
        ),
        "Storied Veteran" => s(
            &[
                "This creature can't block.",
                "You may cast this card from your graveyard. If you do, it enters with a finality counter on it.",
            ],
            |d, _| {
                d.cant_block = true;
                d.cast_from_graveyard_finality = true;
            },
        ),
        "Test of Courage" => s(
            &[
                "Choose one —",
                "• Alter the Past — Exile target card from a graveyard. You gain 2 life.",
                "• Obliterate the Transwarp Network — Destroy target artifact or enchantment with mana value 3 or less.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(3), ..ARTIFACT_OR_ENCHANTMENT };
                modes(
                    d,
                    vec![
                        Ability::new(
                            vec![graveyard_cards(false, Controller::Any)],
                            vec![Effect::Exile(0), Effect::GainLife { who: Who::You, n: 2 }],
                        ),
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "The Duras Sisters" => s(
            &["When The Duras Sisters die, create a 2/1 red Klingon Warrior creature token with haste."],
            |d, t| {
                let token = Effect::CreateToken { who: Who::You, def: t.grown("klingon_warrior_2_1_red_haste"), n: 1 };
                on(d, When::Dies, vec![], vec![token]);
            },
        ),
        "Andromedan Automatons" => s(
            &["When this creature enters, you may search your library for any number of cards named Andromedan Automatons, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let named = SearchFor::Named(&["Andromedan Automatons"]);
                let all = Effect::Search { what: named, to: SearchTo::Hand, n: u8::MAX, kicked_n: None };
                may(d, When::Enters, vec![], vec![all]);
            },
        ),
        "Consider the Prime Directive" => s(
            &[
                "Choose one —",
                "• Interfere — Counter target spell unless its controller pays {3}.",
                "• Observe — Tap up to one target creature and put a stun counter on it. Draw a card.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]),
                        up_to(vec![CREATURE], vec![Effect::TapAndStun(0), draw(1)]),
                    ],
                );
            },
        ),
        "Horta" => s(&["Basic landcycling {2}"], |d, _| basic_landcycling(d, "{2}")),
        "Tal Shiar Analyst" => s(
            &["{T}: This creature deals 1 damage to each opponent.", "Whenever you cast a noncreature spell, untap this creature."],
            |d, _| {
                activated(d, "", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::UntapSelf]);
            },
        ),
        "Cybernetic Specialist" => s(
            &["When this creature enters, surveil 1.", "{1}, {T}: Put target card from your graveyard on the bottom of your library."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                activated(d, "{1}", true, vec![graveyard_cards(false, Controller::You)], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        "Orion" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {R} or {G}."], |d, _| gain_land(d, Color::Red, Color::Green)),
        // ---- fra ----
        "Denzilore Fatehold" => s(
            &["Whenever you scry or surveil, put a +1/+1 counter on each creature you control."],
            |d, _| {
                on(d, When::YouScryOrSurveil, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        "Lich's Relic" => s(
            &[
                "When this Equipment enters, you may pay {2}. When you do, for each opponent, destroy up to one target creature or planeswalker that player controls.",
                "Equipped creature gets +2/+1.",
                "Equip {2}",
            ],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::Enters, vec![], vec![pay, Effect::Reflexive(1)]);
                let theirs = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
                let ability = up_to(per_player(theirs, bolt_core::LpPdSlot::EachUpTo), per_slot(theirs, Effect::Destroy));
                d.triggers.push(Trigger { when: When::Never, ability });
                attached(d, false, 2, 1, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        "Generous Revival" => s(
            &[
                "Return target creature card with mana value 3 or less from your graveyard to the battlefield with an additional +1/+1 counter on it.",
                "Flashback {4}{W}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{4}{W}");
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                let back = Effect::ReturnWith { slot: Some(0), counters: 1, subtype: None, keywords: Keywords::NONE };
                spell(d, vec![card], vec![back]);
            },
        ),
        "Multiply by Zero" => s(&["Target creature has base power and toughness 0/0 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::BasePtEot { slot: 0, power: 0, toughness: 0 }]);
        }),
        "Konstrari Charm" => s(
            &[
                "Choose one —",
                "• Konstrari Charm deals 6 damage to target creature with flying.",
                "• Put two +1/+1 counters on target creature. It gains trample until end of turn.",
                "• Add {C}{C}{C}.",
            ],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![damage(6, Recipient::Target(0))]),
                        Ability::new(
                            vec![CREATURE],
                            vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }],
                        ),
                        Ability::new(vec![], vec![Effect::AddColorless(3)]),
                    ],
                );
            },
        ),
        "Theorix Charm" => s(
            &[
                "Choose one —",
                "• Counter target noncreature spell unless its controller pays {2}.",
                "• Target creature gets -2/-2 until end of turn.",
                "• Mill three cards, then draw a card.",
            ],
            |d, _| {
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![noncreature], vec![Effect::CounterUnlessPays(0, 2, 2)]),
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]),
                        Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 3 }, draw(1)]),
                    ],
                );
            },
        ),
        "Proft, Consulting Detective" => s(
            &["Whenever you scry or surveil, you may pay {2}. If you do, put a +1/+1 counter on Proft and draw a card."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::YouScryOrSurveil, vec![], vec![pay, Effect::CountersSelf { n: 1 }, draw(1)]);
            },
        ),
        "Gallia, Tragic Host" => s(
            &["{4}{B}, Exile another creature card from your graveyard: Return this card from your graveyard to the battlefield tapped with a +1/+1 counter on her."],
            |d, _| {
                let n = activated(d, "{4}{B}", false, vec![], vec![Effect::ReturnSelfTapped, Effect::CountersSelf { n: 1 }]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_creature_card = true;
            },
        ),
        "Way of the Necromancer" => s(
            &[
                "When Way of the Necromancer enters, empower Jace 2.",
                "Whenever a creature you control dies, put a loyalty counter on each planeswalker you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![empower_jace(t, 2)]);
                let loyalty = Effect::GrowPc(GrowPcEffect::LoyaltyEachPlaneswalkerYouControl);
                on(d, When::CreatureYouControlDies, vec![], vec![loyalty]);
            },
        ),
        "Ghalta the Unstoppable" => s(
            &[
                "This spell costs {X} less to cast, where X is the greatest power among creatures you control.",
                "Other creatures you control have trample.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::GreatestPowerAmongYourCreatures);
                static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
            },
        ),
        "Campus Crier" => s(&["{1}, Exile this card from your graveyard: Empower Jace 2."], |d, t| {
            let n = activated(d, "{1}", false, vec![], vec![empower_jace(t, 2)]);
            d.activated[n].from_graveyard = true;
            d.activated[n].exile_self = true;
        }),
        "Unflinching Hortimancer" => s(&["Ward {1}", "Whenever you gain life, put a +1/+1 counter on this creature."], |d, _| {
            d.ward = ManaCost::parse("{1}");
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Rampart Hunter" => s(
            &["When this creature enters, target creature gets +2/+2 and gains deathtouch until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH },
                ];
                on(d, When::Enters, vec![CREATURE], effects);
            },
        ),
        "Awaken the Inferno" => s(
            &[
                "Awaken the Inferno deals 6 damage to target creature or planeswalker an opponent controls. Put a +1/+1 counter on up to one target creature you control.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                let theirs = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
                let mut a = Ability::new(
                    vec![theirs, YOUR_CREATURE],
                    vec![damage(6, Recipient::Target(0)), Effect::Counters { slot: 1, n: 1 }],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
                basic_landcycling(d, "{2}");
            },
        ),
        "Tether Technician" => s(
            &["When this creature enters, you may discard a card. When you do, this creature deals 2 damage to any target."],
            |d, _| {
                d.gr_pc.round11 = true; // turns on the discard's own answer (any card, lands too)
                on(d, When::Enters, vec![], vec![Effect::GrowPc(GrowPcEffect::MayDiscardReflexive { trigger: 1 })]);
                on(d, When::Never, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        "Sureshot Sower" => s(&["{3}{G}, Discard this card: Destroy target creature with flying."], |d, _| {
            let flier = Filter { creature_needs_flying: true, ..CREATURE };
            let n = activated(d, "{3}{G}", false, vec![flier], vec![Effect::Destroy(0)]);
            d.activated[n].from_hand_discard = true;
        }),
        // As Necrogen Communion, returning it tapped to its owner.
        "Ferocity of the Hunt" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+0 and has deathtouch.",
                "When enchanted creature dies, return that card to the battlefield tapped under its owner's control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 1, 0, Keywords::DEATHTOUCH);
                d.lp_pa.ghostform_trigger = Some(0);
                d.lp_pa.ghostform_dies_only = true;
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraTapped)]);
            },
        ),
        // ---- hob ----
        "Snowslope Hunter" => s(
            &["Sacrifice another creature or artifact: Exile the top card of your library. You may play it until the end of your next turn. Activate only during your turn and only once each turn."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![exile_top_until_next_turn()]);
                let a = &mut d.activated[n];
                a.sacrifice_artifact_or_creature = true;
                a.sacrifice_another = true;
                a.your_turn_only = true;
                a.once_each_turn = true;
            },
        ),
        "Dwarven Provisioner" => s(&["{3}{W}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            activated(d, "{3}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        "Velvetwing Butterflies // Gaze in Wonder" => s(&["Omen: Tap one or two target creatures."], |d, _| {
            let mut tap = Ability::new(vec![CREATURE, CREATURE], vec![Effect::Tap(0), Effect::Tap(1)]);
            tap.min_targets = Some(1);
            omen(d, tap);
            d.adventure = true;
        }),
        "Front Porch Sentries" => s(
            &["When this creature dies, target creature an opponent controls gets -1/-1 until end of turn."],
            |d, _| on(d, When::Dies, vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }]),
        ),
        "Dori, Bearer of Friends" => s(&["When Dori enters, create a Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        "Smaug's Fury" => s(&["Target creature gets +3/+0 and gains reach and first strike until end of turn."], |d, _| {
            let effects = vec![
                Effect::Pump { slot: 0, power: 3, toughness: 0 },
                Effect::Grant { slot: 0, keywords: Keywords::REACH.with(Keywords::FIRST_STRIKE) },
            ];
            spell(d, vec![CREATURE], effects);
        }),
        // The paid mana ability as Talon Gates of Madara's.
        "Giant's Boulder" => s(
            &[
                "When this artifact enters, scry 2.",
                "{1}, {T}: Add one mana of any color.",
                "{7}, {T}, Sacrifice this artifact: Destroy target permanent.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                any_color_for_one(d);
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let n = activated(d, "{7}", true, vec![permanent], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- msh ----
        "M.O.D.O.K." => s(
            &[
                "Mental Organism — Pay 3 life: M.O.D.O.K. connives. Activate only during your turn.",
                "Designed Only for Killing — Creatures your opponents control get -1/-1.",
            ],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::ConniveSelf]);
                d.activated[n].life = 3;
                d.activated[n].your_turn_only = true;
                static_on(d, Scope::OpponentsCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = -1;
                st.toughness = -1;
            },
        ),
        "Agent Phil Coulson" => s(&["{T}: Put a +1/+1 counter on each other Hero you control."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::CountersOnOtherYourSubtype("Hero")]);
        }),
        "Avengers: Under Siege" => s(
            &[
                "I — Create two 2/1 black Villain creature tokens with menace.",
                "II — This Saga deals 2 damage to each non-Villain creature and each opponent.",
                "III — Create a Treasure token for each Villain you control.",
            ],
            |d, t| {
                let villains = Effect::CreateToken { who: Who::You, def: t.grown("villain_2_1_black_menace"), n: 2 };
                chapter(d, 1, Ability::new(vec![], vec![villains]));
                let burn = Effect::LaneLpPb(LpPbEffect::G5(G5Effect::DamageEachCreatureExceptSubtype(2, "Villain")));
                chapter(d, 2, Ability::new(vec![], vec![burn, damage(2, Recipient::EachOpponent)]));
                let treasures = Effect::CreateTokensPerYouControl { def: t.treasure, sub: "Villain" };
                chapter(d, 3, Ability::new(vec![], vec![treasures]));
            },
        ),
        "Arc Reactor" => s(&["Improvise", "This artifact enters tapped.", "{T}: Add {C}{C}{C}."], |d, _| {
            d.mana_ext.improvise = true;
            d.enters_tapped = true;
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            d.mana_amount = 3;
        }),
        "Night Nurse, Healer of Heroes" => s(
            &["When Night Nurse enters, choose target permanent card in your graveyard that was put there from anywhere this turn. Return it to your hand."],
            |d, _| {
                let card = Filter { permanent_cards: true, put_there_this_turn: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Yellowjacket, Heartless Marauder" => s(
            &["Whenever another Villain you control enters, Yellowjacket gets +1/+0 and gains lifelink until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::PumpSelf { power: 1, toughness: 0 },
                    Effect::GrantSelf { keywords: Keywords::LIFELINK },
                ];
                on(d, When::AnotherYouControlEntersWithSubtype("Villain"), vec![], effects);
            },
        ),
        "Misty Knight, Hero for Hire" => s(&["{2}, {T}, Discard a card: Draw a card for each card you've discarded this turn."], |d, _| {
            let n = activated(d, "{2}", true, vec![], vec![Effect::DrawPerCardYouDiscardedThisTurn]);
            d.activated[n].discard_cost = true;
        }),
        "The Thing, Ben Grimm" => s(
            &["Whenever one or more Heroes you control deal damage to a player, put two +1/+1 counters on The Thing."],
            |d, _| on(d, When::YourSubtypeDealDamageToPlayer("Hero"), vec![], vec![Effect::CountersSelf { n: 2 }]),
        ),
        "Agent of Atlas" => s(&["Prowess"], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
        }),
        "A.I.M. Scientists" => s(&["When this creature enters, it connives.", "Basic landcycling {2}"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::ConniveSelf]);
            basic_landcycling(d, "{2}");
        }),
        "Hour of Defeat" => s(&["Destroy target creature. Surveil 1."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0), Effect::Surveil { n: 1 }]);
        }),
        "Stolen Stark Tech" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains indestructible until end of turn.",
                "Equipped creature gets +1/+0.",
                "Equip {1}",
            ],
            |d, _| {
                let effects = vec![Effect::Attach { slot: 0 }, Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }];
                on(d, When::Enters, vec![YOUR_CREATURE], effects);
                attached(d, false, 1, 0, Keywords::NONE);
                equip(d, "{1}");
            },
        ),
        "Rapid Rescue" => s(
            &["Mill two cards. You may put a permanent card from among the milled cards into your hand. You gain 2 life."],
            |d, _| {
                let mill = Effect::LaneS13(S13Effect::MillMayReturnPermanent(2));
                spell(d, vec![], vec![mill, Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Dependable Quinjet" => s(&["{T}: Add one mana of any color.", "Crew 4"], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 4;
        }),
        "Surveillance Room" => s(
            &["When this land enters, surveil 1.", "{T}: Add {C}.", "{1}, {T}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                any_color_for_one(d);
            },
        ),
        // ---- sos ----
        "Splatter Technique" => s(
            &[
                "Choose one —",
                "• Draw four cards.",
                "• Splatter Technique deals 4 damage to each creature and planeswalker.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![draw(4)]),
                        Ability::new(vec![], vec![damage(4, Recipient::EachCreatureAndPlaneswalker)]),
                    ],
                );
            },
        ),
        "Chelonian Tackle" => s(
            &["Target creature you control gets +0/+10 until end of turn. Then it fights up to one target creature an opponent controls."],
            |d, _| {
                let effects = vec![Effect::Pump { slot: 0, power: 0, toughness: 10 }, Effect::FightBetween { a: 0, b: 1 }];
                let mut a = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], effects);
                a.min_targets = Some(1); // the second target is "up to one"
                d.spell = Some(a);
            },
        ),
        "Strixhaven Skycoach" => s(
            &[
                "When this Vehicle enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "Crew 2",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Honorbound Page // Forum's Favor" => s(&["This creature enters prepared."], |d, _| {
            d.prepare.card = true;
            d.prepare.enters_prepared = true;
            let effects = vec![
                Effect::Pump { slot: 0, power: 1, toughness: 0 },
                Effect::Grant { slot: 0, keywords: Keywords::FLYING },
            ];
            d.omen = Some(bolt_core::Omen {
                name: "Forum's Favor".into(),
                cost: ManaCost::parse("{W}").expect("cost"),
                instant: false,
                spell: Ability::new(vec![CREATURE], effects),
            });
        }),
        "Chase Inspiration" => s(&["Target creature you control gets +0/+3 and gains hexproof until end of turn."], |d, _| {
            let effects = vec![
                Effect::Pump { slot: 0, power: 0, toughness: 3 },
                Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
            ];
            spell(d, vec![YOUR_CREATURE], effects);
        }),
        "Send in the Pest" => s(
            &["Each opponent discards a card. You create a 1/1 black and green Pest creature token with \"Whenever this token attacks, you gain 1 life.\""],
            |d, t| {
                let pest = Effect::CreateToken { who: Who::You, def: t.grown("pest_bg_attack_life"), n: 1 };
                spell(d, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }, pest]);
            },
        ),
        "Bogwater Lumaret" => s(&["Whenever this creature or another creature you control enters, you gain 1 life."], |d, _| {
            for when in [When::Enters, When::AnotherCreatureYouControlEnters] {
                on(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        "Pterafractyl" => s(
            &["This creature enters with X +1/+1 counters on it.", "When this creature enters, you gain 2 life."],
            |d, _| {
                d.enters_with_x_counters = true;
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Mage Tower Referee" => s(&["Whenever you cast a multicolored spell, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouCastMulticolored, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // ---- tmt ----
        "Does Machines" => s(
            &[
                "When this Class enters, mill two cards, draw two cards, then discard two cards.",
                "{1}{U}: Level 2",
                "When this Class becomes level 2, return up to two target artifact cards from your graveyard to your hand.",
                "{4}{U}: Level 3",
                "At the beginning of combat on your turn, put three +1/+1 counters on target artifact you control. If it isn't a creature, it becomes a 0/0 Robot creature in addition to its other types.",
            ],
            |d, _| {
                let dig = vec![Effect::Mill { who: Who::You, n: 2 }, draw(2), Effect::Discard { who: Who::You, n: 2 }];
                on(d, When::Enters, vec![], dig);
                for (level, cost) in [(2, "{1}{U}"), (3, "{4}{U}")] {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                let back = up_to(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                d.triggers.push(Trigger { when: When::ClassBecomesLevel(2), ability: back });
                let yours = Filter { controller: Controller::You, ..ARTIFACT };
                let mut robot = Ability::new(vec![yours], vec![Effect::GrowPd(GrowPdEffect::ThreeCountersRobot(0))]);
                robot.condition = Some(Condition::ClassLevelAtLeast(3));
                d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability: robot });
            },
        ),
        "Chrome Dome" => s(
            &[
                "Other artifact creatures you control get +1/+0.",
                "{5}: Create a token that's a copy of another target artifact you control. That token gains haste. Sacrifice it at the beginning of the next end step.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
                let yours = Filter { controller: Controller::You, other: true, ..ARTIFACT };
                let haste = Effect::LaneW4cBugs17(bolt_core::W4cBugs17Effect::CreatedGain(Keywords::HASTE));
                activated(d, "{5}", false, vec![yours], vec![copy, haste, Effect::SacrificeCreatedAtEnd]);
            },
        ),
        "Venus, Torn Between Worlds" => s(
            &[
                "Whenever Venus is dealt damage, put that many +1/+1 counters on her.",
                "Whenever a creature you control with a counter on it deals combat damage to a player, you may pay {U}. If you do, draw a card.",
            ],
            |d, _| {
                on(d, When::DealtDamage, vec![], vec![Effect::CountersSelfAmount]);
                let pay = Effect::MayPay(ManaCost::parse("{U}").expect("a mana cost"));
                on(d, When::YourCreatureWithCounterDealsCombatDamageToPlayer, vec![], vec![pay, draw(1)]);
            },
        ),
        "East Wind Avatar" => s(
            &["Alliance — Whenever another creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        // Bebop is no Rhino, so "other Rhinos" is every one.
        "Bebop, Warthog Warrior" => s(&["Rhinos you control have menace.", "Swampcycling {2}"], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Rhino"), false, Keywords::MENACE);
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::Subtype("Swamp"), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Tunnel Rats" => s(&["{4}{B}: Return this card from your graveyard to the battlefield tapped."], |d, _| {
            let n = activated(d, "{4}{B}", false, vec![], vec![Effect::ReturnSelfTapped]);
            d.activated[n].from_graveyard = true;
        }),
        "Raphael, Tough Turtle" => s(
            &["Alliance — Whenever another creature you control enters, Raphael deals 1 damage to target opponent."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::AnotherCreatureYouControlEnters, vec![opponent], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        // ---- ecl ----
        "Kinsbaile Aspirant" => s(
            &[
                "As an additional cost to cast this spell, behold a Kithkin or pay {2}.",
                "Whenever another creature you control enters, this creature gets +1/+1 until end of turn.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 2, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Kithkin");
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        // ---- Token sweep Y3 ----
        // The land as Springbloom Druid's; the taps as Clock of Omens'.
        "Tenured Tethermage" => s(
            &[
                "When this creature enters, you may sacrifice a land. If you do, create two tapped Heartwood tokens.",
                "Tap two untapped artifacts you control: Put two +1/+1 counters on this creature.",
            ],
            |d, t| {
                let two = Effect::CreateTokensTapped { def: t.grown("heartwood"), n: 2 };
                on(d, When::Enters, vec![], vec![Effect::MaySacrificeLand, two]);
                let n = activated(d, "", false, vec![], vec![Effect::CountersSelf { n: 2 }]);
                d.activated[n].tap_named_permanent = Some(ARTIFACT.controlled_by(Controller::You));
                d.activated[n].tap_named_count = 2;
                d.activated[n].tap_named_includes_source = true; // if it has become an artifact
            },
        ),
        "Way of the Wildspeaker" => s(
            &[
                "When Way of the Wildspeaker enters, empower Jace 7.",
                "Planeswalkers you control have \"[−4]: Create a 4/4 green Beast creature token with trample.\"",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![empower_jace(t, 7)]);
                let beast = make_token(t.grown("beast_4_4_green_trample"), 1);
                d.your_planeswalkers_have_loyalty = vec![(-4, Ability::new(vec![], vec![beast]))];
            },
        ),
        "Crustacean Commando" => s(&["When this creature enters, create a Mutagen token."], |d, t| {
            on(d, When::Enters, vec![], vec![make_token(t.grown("mutagen"), 1)]);
        }),
        "Mechanized Ninja Cavalry" => s(
            &["When this creature enters, create a 1/1 colorless Robot artifact creature token."],
            |d, t| on(d, When::Enters, vec![], vec![make_token(t.grown("robot_1_1_artifact"), 1)]),
        ),
        "Hologram Stalker" => s(
&["When this creature enters, return target permanent card from your graveyard to your hand.", "Whenever a card leaves your graveyard, create a 3/3 colorless Illusion artifact creature token. This ability triggers only once each turn."],
|d, t| {
let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
let illusion = make_token(t.grown("illusion_3_3_artifact"), 1);
on(d, When::CardsLeaveYourGraveyard, vec![], vec![Effect::OnlyOnceEachTurn, illusion]);
},
),
        "Stone-Giant of High Pass" => s(
&["Whenever this creature enters or attacks, create a 3/1 colorless Wall artifact creature token with defender named Stone Boulder.", "{2}{R}, Sacrifice an artifact: This creature deals 4 damage to any target."],
|d, t| {
for when in [When::Enters, When::Attacks] {
on(d, when, vec![], vec![make_token(t.grown("stone_boulder"), 1)]);
}
let n = activated(d, "{2}{R}", false, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
d.activated[n].sacrifice_artifact = true;
},
),
        "Super-Skrull" => s(
&["{2}{W}: Create a 0/4 colorless Wall creature token with defender.", "{3}{G}: Super-Skrull gets +4/+4 until end of turn.", "{4}{R}: Super-Skrull deals 4 damage to target creature.", "{5}{U}: Target player draws four cards."],
|d, t| {
activated(d, "{2}{W}", false, vec![], vec![make_token(t.grown("wall_0_4_defender"), 1)]);
activated(d, "{3}{G}", false, vec![], vec![Effect::PumpSelf { power: 4, toughness: 4 }]);
activated(d, "{4}{R}", false, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
let four = Effect::Draw { who: Who::TargetPlayer(0), n: 4 };
activated(d, "{5}{U}", false, vec![Filter::PLAYER], vec![four]);
},
),
        "Garrison Excavator" => s(
&["Whenever one or more cards leave your graveyard, create a 2/2 red and white Spirit creature token."],
|d, t| on(d, When::CardsLeaveYourGraveyard, vec![], vec![make_token(t.grown("spirit_2_2_red_white"), 1)]),
),
        _ => None,
    }
}

pub const W3_S1_SCRIPTED: &[&str] = &[
    "Captain Kathryn Janeway",
    "Troubling Tribbles",
    "Subcommander T'Pol",
    "Encounter the Unknown",
    "Federation Outpost",
    "Test of Conviction",
    "D'Ghor Bloodletter",
    "Storied Veteran",
    "Test of Courage",
    "The Duras Sisters",
    "Andromedan Automatons",
    "Consider the Prime Directive",
    "Horta",
    "Tal Shiar Analyst",
    "Cybernetic Specialist",
    "Orion",
    "Denzilore Fatehold",
    "Lich's Relic",
    "Generous Revival",
    "Multiply by Zero",
    "Konstrari Charm",
    "Theorix Charm",
    "Proft, Consulting Detective",
    "Gallia, Tragic Host",
    "Way of the Necromancer",
    "Ghalta the Unstoppable",
    "Campus Crier",
    "Unflinching Hortimancer",
    "Rampart Hunter",
    "Awaken the Inferno",
    "Tether Technician",
    "Sureshot Sower",
    "Ferocity of the Hunt",
    "Snowslope Hunter",
    "Dwarven Provisioner",
    "Velvetwing Butterflies // Gaze in Wonder",
    "Front Porch Sentries",
    "Dori, Bearer of Friends",
    "Smaug's Fury",
    "Giant's Boulder",
    "M.O.D.O.K.",
    "Agent Phil Coulson",
    "Avengers: Under Siege",
    "Arc Reactor",
    "Night Nurse, Healer of Heroes",
    "Yellowjacket, Heartless Marauder",
    "Misty Knight, Hero for Hire",
    "The Thing, Ben Grimm",
    "Agent of Atlas",
    "A.I.M. Scientists",
    "Hour of Defeat",
    "Stolen Stark Tech",
    "Rapid Rescue",
    "Dependable Quinjet",
    "Surveillance Room",
    "Splatter Technique",
    "Chelonian Tackle",
    "Strixhaven Skycoach",
    "Honorbound Page // Forum's Favor",
    "Chase Inspiration",
    "Send in the Pest",
    "Bogwater Lumaret",
    "Pterafractyl",
    "Mage Tower Referee",
    "Does Machines",
    "Chrome Dome",
    "Venus, Torn Between Worlds",
    "East Wind Avatar",
    "Bebop, Warthog Warrior",
    "Tunnel Rats",
    "Raphael, Tough Turtle",
    "Kinsbaile Aspirant",
    "Tenured Tethermage",
    "Way of the Wildspeaker",
    "Crustacean Commando",
    "Mechanized Ninja Cavalry",
    "Hologram Stalker",
    "Stone-Giant of High Pass",
    "Super-Skrull",
    "Garrison Excavator",
];
