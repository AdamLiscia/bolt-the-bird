//! Pool-grow round 2 (lane PC): the 55 cards of `grow_rounds.json[1]`. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r2_pc.rs. Engine pieces: bolt-core/src/game/gr_pc.rs
//! (each behind the per-game `GrowPcState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::GrowPcEffect;

fn gr(e: GrowPcEffect) -> Effect {
    Effect::GrowPc(e)
}

fn plain(scope: Scope) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

/// "This land enters tapped. When this land enters, surveil 1." with its two basic land types.
fn surveil_land(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
    d.mana = Some(ManaSource::of(&[a, b]));
}

const SURVEIL_LAND: &[&str] = &["This land enters tapped.", "When this land enters, surveil 1."];

/// A Verge: "{T}: Add {a}." and "{T}: Add {b}. Activate only if you control a [x] or a [y]."
fn verge(d: &mut CardDef, a: Color, b: Color, types: [&'static str; 2]) {
    d.mana = Some(ManaSource::of(&[a]));
    d.extra_color_if_you_control = Some((b, types));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- lands ----
        "Branchloft Pathway // Boulderloft Pathway" => s(&["{T}: Add {G}.", "Back: {T}: Add {W}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.modal_back = true;
            d.back.as_mut().expect("Boulderloft Pathway").mana = Some(ManaSource::of(&[Color::White]));
        }),
        "Commercial District" => s(SURVEIL_LAND, |d, _| surveil_land(d, Color::Red, Color::Green)),
        "Elegant Parlor" => s(SURVEIL_LAND, |d, _| surveil_land(d, Color::Red, Color::White)),
        "Lush Portico" => s(SURVEIL_LAND, |d, _| surveil_land(d, Color::Green, Color::White)),
        "Riverpyre Verge" => s(
            &["{T}: Add {R}.", "{T}: Add {U}. Activate only if you control an Island or a Mountain."],
            |d, _| verge(d, Color::Red, Color::Blue, ["Island", "Mountain"]),
        ),
        "Sunbillow Verge" => s(
            &["{T}: Add {W}.", "{T}: Add {R}. Activate only if you control a Mountain or a Plains."],
            |d, _| verge(d, Color::White, Color::Red, ["Mountain", "Plains"]),
        ),
        "Willowrush Verge" => s(
            &["{T}: Add {U}.", "{T}: Add {G}. Activate only if you control a Forest or an Island."],
            |d, _| verge(d, Color::Blue, Color::Green, ["Forest", "Island"]),
        ),
        "Skarrg, the Rage Pits" => s(
            &["{T}: Add {C}.", "{R}{G}, {T}: Target creature gets +1/+1 and gains trample until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let effects = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                ];
                activated(d, "{R}{G}", true, vec![CREATURE], effects);
            },
        ),
        // ---- spells ----
        "Call to Mind" => s(&["Return target instant or sorcery card from your graveyard to your hand."], |d, _| {
            let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::Bounce(0)]);
        }),
        "To Arms!" => s(&["Untap all creatures you control.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::UntapCreaturesYouControl, draw(1)]);
        }),
        "Chain Reaction" => s(
            &["Chain Reaction deals X damage to each creature, where X is the number of creatures on the battlefield."],
            |d, _| spell(d, vec![], vec![gr(GrowPcEffect::DamageEachCreaturePerCreature)]),
        ),
        "Winds of Change" => s(
            &["Each player shuffles the cards from their hand into their library, then draws that many cards."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpPb(bolt_core::LpPbEffect::ShuffleHandsDrawThatMany)]),
        ),
        "Tainted Strike" => s(&["Target creature gets +1/+0 and gains infect until end of turn."], |d, _| {
            spell(
                d,
                vec![CREATURE],
                vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, gr(GrowPcEffect::GainsInfectEot(0))],
            );
        }),
        "Cryptic Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Counter target spell.",
                "\u{2022} Return target permanent to its owner's hand.",
                "\u{2022} Tap all creatures your opponents control.",
                "\u{2022} Draw a card.",
            ],
            |d, _| {
                // The two modes chosen, as one mode for each pair (CR 700.2), in printed order.
                let permanent = Filter { players: false, any_permanent: true, ..Filter::ANY };
                let part = |i: usize, slot: u8| -> (Option<Filter>, Effect) {
                    match i {
                        0 => (Some(SPELL), Effect::Counter(slot)),
                        1 => (Some(permanent), Effect::Bounce(slot)),
                        2 => (None, gr(GrowPcEffect::TapOpponentsCreatures)),
                        _ => (None, draw(1)),
                    }
                };
                let mut pairs = Vec::new();
                for i in 0..4 {
                    for j in i + 1..4 {
                        let (mut targets, mut effects) = (Vec::new(), Vec::new());
                        for k in [i, j] {
                            let (f, e) = part(k, targets.len() as u8);
                            targets.extend(f);
                            effects.push(e);
                        }
                        pairs.push(Ability::new(targets, effects));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Collective Resistance" => s(
            &[
                "Escalate {G}",
                "Choose one or more \u{2014}",
                "\u{2022} Destroy target artifact.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Target creature gains hexproof and indestructible until end of turn.",
            ],
            |d, _| {
                // Escalate (CR 702.120): {G} more for each mode beyond the first, as Collective
                // Defiance's per-combination costs.
                let art = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, ..Filter::ANY };
                let ench = Filter { players: false, creatures: false, planeswalkers: false, enchantments: true, ..Filter::ANY };
                type Mode = (Filter, fn(u8) -> Effect);
                let all: [Mode; 3] = [
                    (art, Effect::Destroy),
                    (ench, Effect::Destroy),
                    (CREATURE, |slot| Effect::Grant { slot, keywords: Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE) }),
                ];
                let mut list = Vec::new();
                let mut costs = Vec::new();
                for set in [&[0][..], &[1], &[2], &[0, 1], &[0, 2], &[1, 2], &[0, 1, 2]] {
                    let (mut targets, mut effects) = (Vec::new(), Vec::new());
                    for &k in set {
                        let slot = targets.len() as u8;
                        targets.push(all[k].0);
                        effects.push((all[k].1)(slot));
                    }
                    list.push(Ability::new(targets, effects));
                    costs.push(["{0}", "{G}", "{G}{G}"][set.len() - 1]);
                }
                modes(d, list);
                d.mode_costs = costs.into_iter().map(|c| ManaCost::parse(c).expect("cost")).collect();
            },
        ),
        // ---- permanents ----
        "Warleader's Call" => s(
            &[
                "Creatures you control get +1/+1.",
                "Whenever a creature you control enters, this enchantment deals 1 damage to each opponent.",
            ],
            |d, _| {
                d.statics.push(Static { power: 1, toughness: 1, ..plain(Scope::YourCreatures) });
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Brokers Ascendancy" => s(
            &["At the beginning of your end step, put a +1/+1 counter on each creature you control and a loyalty counter on each planeswalker you control."],
            |d, _| {
                let effects = vec![
                    Effect::CountersAll { who: Who::You, n: 1 },
                    gr(GrowPcEffect::LoyaltyEachPlaneswalkerYouControl),
                ];
                on(d, When::EndStep { your_turn_only: true }, vec![], effects);
            },
        ),
        "Sangromancer" => s(
            &[
                "Whenever a creature an opponent controls dies, you may gain 3 life.",
                "Whenever an opponent discards a card, you may gain 3 life.",
            ],
            |d, _| {
                may(d, When::OpponentCreatureDies, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
                // Slot 0 is the discarded card (not a target), as Megrim's.
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                may(d, When::OpponentDiscards, vec![that], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            },
        ),
        "Tinder Wall" => s(
            &[
                "Sacrifice this creature: Add {R}{R}.",
                "{R}, Sacrifice this creature: It deals 2 damage to target creature it's blocking.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.mana_amount = 2;
                d.sac_for_mana = true;
                d.mana_ext.sac_mana_no_tap = true;
                let blocked = Filter { grpc_blocked_by_source: true, ..CREATURE };
                let n = activated(d, "{R}", false, vec![blocked], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Mox Opal" => s(
            &["Metalcraft \u{2014} {T}: Add one mana of any color. Activate only if you control three or more artifacts."],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.gr_pc.mana_only_with_artifacts = 3;
            },
        ),
        "Leyline of Punishment" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "Players can't gain life.",
                "Damage can't be prevented.",
            ],
            |d, _| {
                d.leyline = true;
                d.lp_pb.players_cant_gain_life = true;
                d.gr_pc.damage_cant_be_prevented = true;
            },
        ),
        "Sandwurm Convergence" => s(
            &[
                "Creatures with flying can't attack you or planeswalkers you control.",
                "At the beginning of your end step, create a 5/5 green Wurm creature token.",
            ],
            |d, t| {
                d.gr_pc.flyers_cant_attack_you = true;
                let wurm = Effect::CreateToken { who: Who::You, def: t.grown("wurm_5_no_trample"), n: 1 };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![wurm]);
            },
        ),
        "Overlord of the Boilerbilges" => s(
            &[
                "Impending 4\u{2014}{2}{R}{R}",
                "Whenever this permanent enters or attacks, it deals 4 damage to any target.",
            ],
            |d, _| {
                // As Overlord of the Hauntwoods (lane PA's impending, CR 702.176).
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    mana: ManaCost::parse("{2}{R}{R}").expect("cost"),
                    ..Default::default()
                });
                d.lp_pa.impending = 4;
                let mut ability =
                    Ability::new(vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::RemoveTimeCounterSelf)]);
                ability.condition = Some(Condition::LpPaSourceHasTimeCounter);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
                }
            },
        ),
        "Maelstrom Wanderer" => s(&["Creatures you control have haste.", "Cascade, cascade"], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
            for _ in 0..2 {
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            }
        }),
        "Vishgraz, the Doomhive" => s(
            &[
                "Menace, toxic 1",
                "When Vishgraz enters, create three 1/1 colorless Phyrexian Mite artifact creature tokens with toxic 1 and \"This token can't block.\"",
                "Vishgraz gets +1/+1 for each poison counter your opponents have.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::MENACE);
                d.toxic = 1;
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.phyrexian_mite, n: 3 }]);
                d.gr_pc.pt_per_opponents_poison = true;
            },
        ),
        "Slash, Reptile Rampager" => s(
            &[
                "Alliance \u{2014} Whenever another creature you control enters, Slash deals 2 damage to each opponent.",
                "Whenever Slash attacks, create a 2/2 red Mutant creature token.",
            ],
            |d, t| {
                on(d, When::AnotherCreatureYouControlEnters, vec![], vec![damage(2, Recipient::EachOpponent)]);
                on(d, When::Attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("mutant"), n: 1 }]);
            },
        ),
        "Additive Evolution" => s(
            &[
                "When this enchantment enters, create a 0/0 green and blue Fractal creature token. Put three +1/+1 counters on it.",
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature you control. It gains vigilance until end of turn.",
            ],
            |d, t| {
                let fractal = gr(GrowPcEffect::TokenWithCounters { def: t.grown("fractal"), n: 3 });
                on(d, When::Enters, vec![], vec![fractal]);
                let effects =
                    vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                on(d, When::BeginCombatYourTurn, vec![YOUR_CREATURE], effects);
            },
        ),
        "Obelisk of Urd" => s(
            &[
                "Convoke",
                "As this artifact enters, choose a creature type.",
                "Creatures you control of the chosen type get +2/+2.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                d.choose_creature_type = true;
                d.statics.push(Static { power: 2, toughness: 2, ..plain(Scope::YourCreaturesOfChosenType) });
            },
        ),
        "Stranglehold" => s(
            &[
                "Your opponents can't search libraries.",
                "If an opponent would begin an extra turn, that player skips that turn instead.",
            ],
            |d, _| {
                d.gr_pc.opponents_cant_search = true;
                d.lp_o.opponents_skip_extra_turns = true;
            },
        ),
        "Hexing Squelcher" => s(
            &[
                "This spell can't be countered.",
                "Ward\u{2014}Pay 2 life.",
                "Spells you control can't be countered.",
                "Other creatures you control have \"Ward\u{2014}Pay 2 life.\"",
            ],
            |d, _| {
                d.uncounterable = true;
                d.ward_life = Some(2);
                d.zones.your_spells_uncounterable = true;
                d.gr_pc.others_ward_life = 2;
            },
        ),
        "Frenzied Baloth" => s(
            &[
                "This spell can't be countered.",
                "Creature spells you control can't be countered.",
                "Combat damage can't be prevented.",
            ],
            |d, _| {
                d.uncounterable = true;
                d.your_creature_spells_uncounterable = true;
                d.gr_pc.combat_damage_cant_be_prevented = true;
            },
        ),
        "Destiny Spinner" => s(
            &[
                "Creature and enchantment spells you control can't be countered.",
                "{3}{G}: Target land you control becomes an X/X Elemental creature with trample and haste until end of turn, where X is the number of enchantments you control. It's still a land.",
            ],
            |d, _| {
                d.your_creature_spells_uncounterable = true;
                d.gr_pc.your_enchantment_spells_uncounterable = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY }
                    .controlled_by(Controller::You);
                activated(d, "{3}{G}", false, vec![land], vec![gr(GrowPcEffect::LandBecomesElementalPerEnchantment(0))]);
            },
        ),
        "Eshki, Temur's Roar" => s(
            &["Whenever you cast a creature spell, put a +1/+1 counter on Eshki. If that spell's power is 4 or greater, draw a card. If that spell's power is 6 or greater, Eshki deals damage equal to Eshki's power to each opponent."],
            |d, _| on(d, When::YouCastCreature, vec![], vec![gr(GrowPcEffect::EshkiCast)]),
        ),
        "Raph & Mikey, Troublemakers" => s(
            &["Whenever Raph & Mikey attack, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield tapped and attacking and the rest on the bottom of your library in a random order."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::TRAMPLE).with(Keywords::HASTE);
                on(d, When::Attacks, vec![], vec![gr(GrowPcEffect::RevealUntilOntoBattlefield { creature: true })]);
            },
        ),
        "The Regalia" => s(
            &[
                "Whenever The Regalia attacks, reveal cards from the top of your library until you reveal a land card. Put that card onto the battlefield tapped and the rest on the bottom of your library in a random order.",
                "Crew 1",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![gr(GrowPcEffect::RevealUntilOntoBattlefield { creature: false })]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        "Monstrous Vortex" => s(
            &["Whenever you cast a creature spell with power 5 or greater, discover X, where X is that spell's mana value."],
            |d, _| {
                let effects = vec![gr(GrowPcEffect::DiscoverSpellManaValue)];
                conditional(d, When::YouCastCreature, Condition::CastPowerBetween(5, i32::MAX), vec![], effects);
            },
        ),
        "Mana Sculpt" => s(
            &["Counter target spell. If you control a Wizard, add an amount of {C} equal to the amount of mana spent to cast that spell at the beginning of your next main phase."],
            |d, _| spell(d, vec![SPELL], vec![gr(GrowPcEffect::CounterThenSpentIfWizard(0))]),
        ),
        "Timeless Witness" => s(
            &[
                "When this creature enters, return target card from your graveyard to your hand.",
                "Eternalize {5}{G}{G}",
            ],
            |d, _| {
                let card = graveyard_cards(false, Controller::You);
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                renew(d, "{5}{G}{G}", vec![], vec![Effect::EternalizeSelf]);
            },
        ),
        "Slumbering Trudge" => s(
            &["This creature enters with a number of stun counters on it equal to three minus X. If X is 2 or less, it enters tapped."],
            |d, _| d.gr_pc.enters_stunned_three_minus_x = true,
        ),
        // ---- batch 2: the medium pieces ----
        "Belladonna Took" => s(
            &["Whenever a token you control enters, you gain 1 life if this is the first time this ability has resolved this turn. If it's the second time, draw a card. If it's the third time, put a +1/+1 counter on each creature you control."],
            |d, _| on(d, When::TokenYouControlEnters, vec![], vec![gr(GrowPcEffect::BelladonnaResolution)]),
        ),
        "Brokers Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Proliferate.",
                "\u{2022} Target creature phases out.",
                "\u{2022} Counter target activated or triggered ability.",
            ],
            |d, _| {
                // Every multiset of three modes is one mode (10), as Verdant Confluence. A mode chosen
                // twice has two "target" words, so it may target the same object twice (CR 115.3).
                let ability = Filter { spells: false, abilities: true, ..SPELL };
                let mut sets = Vec::new();
                for a in 0..3 {
                    for b in a..3 {
                        for c in b..3 {
                            let (mut targets, mut effects) = (Vec::new(), Vec::new());
                            for i in [a, b, c] {
                                let slot = targets.len() as u8;
                                match i {
                                    0 => effects.push(Effect::Proliferate),
                                    1 => {
                                        targets.push(CREATURE);
                                        effects.push(Effect::PhaseOutSlot(slot));
                                    }
                                    _ => {
                                        targets.push(ability);
                                        effects.push(Effect::CounterSpellOrAbility(slot));
                                    }
                                }
                            }
                            sets.push(Ability::new(targets, effects));
                        }
                    }
                }
                modes(d, sets);
            },
        ),
        "Dictate of the Twin Gods" => s(
            &["If a source would deal damage to a permanent or player, it deals double that damage to that permanent or player instead."],
            |d, _| d.gr_pc.doubles_all_damage = true,
        ),
        "Doors of Durin" => s(
            &["Whenever you attack, scry 2, then you may reveal the top card of your library. If a creature card is revealed this way, put it onto the battlefield tapped and attacking. Until your next turn, it gains trample if you control a Dwarf and hexproof if you control an Elf."],
            |d, _| {
                let effects = vec![Effect::Scry { n: 2 }, Effect::MayContinue, gr(GrowPcEffect::DoorsOfDurinReveal)];
                on(d, When::YouAttack, vec![], effects);
            },
        ),
        "Fynn, the Fangbearer" => s(
            &["Whenever a creature you control with deathtouch deals combat damage to a player, that player gets two poison counters."],
            |d, _| {
                // The trigger condition ("with deathtouch") is checked as the damage is dealt.
                d.gr_pc.deathtouch_hits_poison = true;
                on(d, When::YourCreatureDealsCombatDamageToPlayerIt, vec![], vec![gr(GrowPcEffect::FynnPoison)]);
            },
        ),
        "Groundchuck & Dirtbag" => s(&["Whenever you tap a land for mana, add {G}."], |d, _| {
            d.gr_pc.lands_tap_add_green = true;
        }),
        "Kindred Charge" => s(
            &["Choose a creature type. For each creature you control of the chosen type, create a token that's a copy of that creature. Those tokens gain haste. Exile them at the beginning of the next end step."],
            |d, _| spell(d, vec![], vec![gr(GrowPcEffect::ChooseTypeThen { kind: 0, def: 0 })]),
        ),
        "Orcrist, Goblin-cleaver" => s(
            &[
                "Equipped creature gets +2/+2 and has trample.",
                "Whenever equipped creature deals combat damage to a player, choose a creature type. Create a Treasure token for each creature you control of that type.",
                "Equip {3}",
            ],
            |d, t| {
                attached(d, false, 2, 2, Keywords::TRAMPLE);
                let e = gr(GrowPcEffect::ChooseTypeThen { kind: 1, def: t.treasure });
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![e]);
                equip(d, "{3}");
            },
        ),
        "March of the World Ooze" => s(
            &[
                "Creatures you control have base power and toughness 6/6 and are Oozes in addition to their other types.",
                "Whenever an opponent casts a spell, if it's not their turn, you create a 3/3 green Elephant creature token.",
            ],
            |d, t| {
                d.gr_pc.your_creatures_base_six = true;
                d.statics.push(Static { subtype: Some("Ooze"), ..plain(Scope::YourCreatures) });
                on(d, When::OpponentCasts, vec![], vec![gr(GrowPcEffect::TokenIfCastOffTurn { def: t.elephant_3 })]);
            },
        ),
        "Rhino's Rampage" => s(
            &["Target creature you control gets +1/+0 until end of turn. It fights target creature an opponent controls. When excess damage is dealt to the creature an opponent controls this way, destroy up to one target noncreature artifact with mana value 3 or less."],
            |d, _| {
                let effects = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, gr(GrowPcEffect::FightReflexiveOnExcess(0))];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], effects);
                // The reflexive trigger (CR 603.12), trigger 0.
                let art = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    artifacts: true,
                    noncreature: true,
                    max_mana_value: Some(3),
                    ..Filter::ANY
                };
                let mut ability = Ability::new(vec![art], vec![Effect::Destroy(0)]);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Never, ability });
            },
        ),
        "The Unagi of Kyoshi Island" => s(
            &[
                "Ward\u{2014}Waterbend {4}.",
                "Whenever an opponent draws their second card each turn, you draw two cards.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{4}");
                d.gr_pc.ward_waterbend = true;
                on(d, When::OpponentDrawsSecond, vec![], vec![draw(2)]);
            },
        ),
        "Valgavoth, Harrower of Souls" => s(
            &[
                "Ward\u{2014}Pay 2 life.",
                "Whenever an opponent loses life for the first time during each of their turns, put a +1/+1 counter on Valgavoth and draw a card.",
            ],
            |d, _| {
                d.ward_life = Some(2);
                on(d, When::Never, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]);
                d.gr_pc.first_life_loss_on_their_turn_trigger = d.triggers.len() as u8;
            },
        ),
        "Vernal Equinox" => s(&["Any player may cast creature and enchantment spells as though they had flash."], |d, _| {
            d.gr_pc.creature_enchantment_flash_for_all = true;
        }),
        // ---- batch 3: the large pieces ----
        "Everything Comes to Dust" => s(
            &[
                "Convoke",
                "Exile all creatures except those that share a creature type with a creature that convoked this spell, all artifacts, and all enchantments.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                d.gr_pc.remembers_convokers = true;
                spell(d, vec![], vec![gr(GrowPcEffect::ExileAllButConvokersKin)]);
            },
        ),
        "Winnowing" => s(
            &[
                "Convoke",
                "For each player, you choose a creature that player controls. Then each player sacrifices all other creatures they control that don't share a creature type with the chosen creature they control.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                spell(d, vec![], vec![gr(GrowPcEffect::Winnowing)]);
            },
        ),
        "Dazzling Theater // Prop Room" => s(
            &[
                "Creature spells you cast have convoke.",
                "Split: Untap each creature you control during each other player's untap step.",
            ],
            |d, _| {
                // A Room (CR 709.5): each door's static applies only while it's unlocked.
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                d.gr_pc.room_creature_spells_convoke = true;
                d.gr_pc.room_untap_on_others_untap = true;
            },
        ),
        _ => None,
    }
}

pub const PG_GROW_R2_PC_SCRIPTED: &[&str] = &[
    "Branchloft Pathway // Boulderloft Pathway",
    "Commercial District",
    "Elegant Parlor",
    "Lush Portico",
    "Riverpyre Verge",
    "Sunbillow Verge",
    "Willowrush Verge",
    "Skarrg, the Rage Pits",
    "Call to Mind",
    "To Arms!",
    "Chain Reaction",
    "Winds of Change",
    "Tainted Strike",
    "Cryptic Command",
    "Collective Resistance",
    "Warleader's Call",
    "Brokers Ascendancy",
    "Sangromancer",
    "Tinder Wall",
    "Mox Opal",
    "Leyline of Punishment",
    "Sandwurm Convergence",
    "Overlord of the Boilerbilges",
    "Maelstrom Wanderer",
    "Vishgraz, the Doomhive",
    "Slash, Reptile Rampager",
    "Additive Evolution",
    "Obelisk of Urd",
    "Stranglehold",
    "Hexing Squelcher",
    "Frenzied Baloth",
    "Destiny Spinner",
    "Eshki, Temur's Roar",
    "Raph & Mikey, Troublemakers",
    "The Regalia",
    "Monstrous Vortex",
    "Mana Sculpt",
    "Timeless Witness",
    "Slumbering Trudge",
    "Belladonna Took",
    "Brokers Confluence",
    "Dictate of the Twin Gods",
    "Doors of Durin",
    "Fynn, the Fangbearer",
    "Groundchuck & Dirtbag",
    "Kindred Charge",
    "Orcrist, Goblin-cleaver",
    "March of the World Ooze",
    "Rhino's Rampage",
    "The Unagi of Kyoshi Island",
    "Valgavoth, Harrower of Souls",
    "Vernal Equinox",
    "Everything Comes to Dust",
    "Winnowing",
    "Dazzling Theater // Prop Room",
];
