//! Cards push 3, Standard lane S1: card-only scripts (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s1.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G13Effect, GrowPcEffect, GrowPdEffect, LpPaEffect, LpPbEffect};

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

/// "that creature": the object that caused the trigger.
const THAT: Filter = Filter {
    triggering: true,
    ..CREATURE
};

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
];
