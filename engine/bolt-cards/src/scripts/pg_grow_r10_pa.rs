//! pool-grow round 10, lane PA: the cards grown into the CMD pool in round 10
//! (assets/CMD_oracle_ext.json; grow_rounds.json[9]). Tests: tests/pg_grow_r10_pa.rs. Engine
//! pieces: bolt-core/src/game/lp_pa.rs (`LpPaEffect`, `LpPaState`).
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, TriggerDoubler};

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const PERMANENT: Filter = Filter {
    any_permanent: true,
    ..NOTHING
};
const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

/// Prowess (CR 702.108): +1/+1 until end of turn whenever you cast a noncreature spell.
fn prowess(d: &mut CardDef) {
    on(
        d,
        When::YouCastNoncreature,
        vec![],
        vec![Effect::PumpSelf {
            power: 1,
            toughness: 1,
        }],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Bond Beetle" => s(&["When this creature enters, put a +1/+1 counter on target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Coruscation Mage" => s(
            &["Offspring {2}", "Whenever you cast a noncreature spell, this creature deals 1 damage to each opponent."],
            |d, _| {
                d.offspring = ManaCost::parse("{2}");
                on(d, When::YouCastNoncreature, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Goblin Electromancer" => s(&["Instant and sorcery spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.instant_sorcery_discount = 1;
        }),
        "Stormcatch Mentor" => s(
            &["Prowess", "Instant and sorcery spells you cast cost {1} less to cast."],
            |d, _| {
                prowess(d);
                d.mana_ext.instant_sorcery_discount = 1;
            },
        ),
        "Guttersnipe" => s(
            &["Whenever you cast an instant or sorcery spell, this creature deals 2 damage to each opponent."],
            |d, _| on(d, When::YouCastInstantOrSorcery, vec![], vec![damage(2, Recipient::EachOpponent)]),
        ),
        "Talrand, Sky Summoner" => s(
            &["Whenever you cast an instant or sorcery spell, create a 2/2 blue Drake creature token with flying."],
            |d, t| {
                let drake = Effect::CreateToken { who: Who::You, def: t.drake, n: 1 };
                on(d, When::YouCastInstantOrSorcery, vec![], vec![drake]);
            },
        ),
        "Monastery Mentor" => s(
            &["Prowess", "Whenever you cast a noncreature spell, create a 1/1 white Monk creature token with prowess."],
            |d, t| {
                prowess(d);
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.monk, n: 1 }]);
            },
        ),
        "Thought Scour" => s(&["Target player mills two cards.", "Draw a card."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }, draw(1)]);
        }),
        "Treasure Cruise" => s(&["Delve", "Draw three cards."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![], vec![draw(3)]);
        }),
        "Brainstone" => s(
            &["{2}, {T}, Sacrifice this artifact: Draw three cards, then put two cards from your hand on top of your library in any order."],
            |d, _| {
                let n = activated(d, "{2}", true, vec![], vec![Effect::DrawThenPutBack { draw: 3, back: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Universal Solvent" => s(&["{7}, {T}, Sacrifice this artifact: Destroy target permanent."], |d, _| {
            let n = activated(d, "{7}", true, vec![PERMANENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Impulse" => s(
            &["Look at the top four cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::BottomAnyOrderTakeOne };
                spell(d, vec![], vec![look]);
            },
        ),
        "Repeal" => s(&["Return target nonland permanent with mana value X to its owner's hand.", "Draw a card."], |d, _| {
            let f = Filter { mana_value_is_x: true, ..NONLAND_PERMANENT };
            spell(d, vec![f], vec![Effect::Bounce(0), draw(1)]);
        }),
        "Blue Sun's Zenith" => s(
            &["Target player draws X cards. Shuffle Blue Sun's Zenith into its owner's library."],
            |d, _| {
                spell(d, vec![Filter::PLAYER], vec![Effect::DrawXTarget(0)]);
                d.shuffle_on_resolve = true;
            },
        ),
        "Fiery Islet" => s(&["{T}, Pay 1 life: Add {U} or {R}.", "{1}, {T}, Sacrifice this land: Draw a card."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(Color::Blue, Color::Red)]);
            d.activated[n].life = 1;
            let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Riverglide Pathway // Lavaglide Pathway" => s(&["{T}: Add {U}.", "Back: {T}: Add {R}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Blue]));
            d.modal_back = true;
            d.back.as_mut().expect("Lavaglide Pathway").mana = Some(ManaSource::of(&[Color::Red]));
        }),
        "Mystical Dispute" => s(
            &["This spell costs {2} less to cast if it targets a blue spell.", "Counter target spell unless its controller pays {3}."],
            |d, _| {
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]);
                d.reduction = Some(Reduction::LpPaIfTargetsBlueSpell(2));
            },
        ),
        "Magic Damper" => s(
            &["Target creature you control gets +1/+1 and gains hexproof until end of turn. Untap it."],
            |d, _| {
                let e = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF },
                    Effect::UntapTarget(0),
                ];
                spell(d, vec![YOUR_CREATURE], e);
            },
        ),
        "Temur Battle Rage" => s(
            &[
                "Target creature gains double strike until end of turn.",
                "Ferocious — That creature also gains trample until end of turn if you control a creature with power 4 or greater.",
            ],
            |d, _| {
                let e = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE },
                    lane(LpPaEffect::GrantIfControlPowerAtLeast { slot: 0, power: 4, keywords: Keywords::TRAMPLE }),
                ];
                spell(d, vec![CREATURE], e);
            },
        ),
        "Enigma Drake" => s(
            &["Enigma Drake's power is equal to the number of instant and sorcery cards in your graveyard."],
            |d, _| instants_and_sorceries_power(d),
        ),
        "Haughty Djinn" => s(
            &[
                "Haughty Djinn's power is equal to the number of instant and sorcery cards in your graveyard.",
                "Instant and sorcery spells you cast cost {1} less to cast.",
            ],
            |d, _| {
                instants_and_sorceries_power(d);
                d.mana_ext.instant_sorcery_discount = 1;
            },
        ),
        "Thran Quarry" => s(
            &["At the beginning of the end step, if you control no creatures, sacrifice this land.", "{T}: Add one mana of any color."],
            |d, _| {
                let none = Condition::LpPaControlNoCreatures;
                conditional(d, When::EndStep { your_turn_only: false }, none, vec![], vec![Effect::SacrificeSource]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Sokenzan, Crucible of Defiance" => s(
            &[
                "{T}: Add {R}.",
                "Channel — {3}{R}, Discard this card: Create two 1/1 colorless Spirit creature tokens. They gain haste until end of turn. This ability costs {1} less to activate for each legendary creature you control.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let e = lane(LpPaEffect::TokensWithHasteEot { def: t.spirit_colorless, n: 2 });
                let n = activated(d, "{3}{R}", false, vec![], vec![e]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].less_per_legendary_creature = true;
            },
        ),
        "Tolarian Winds" => s(&["Discard all the cards in your hand, then draw that many cards."], |d, _| {
            spell(d, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false })]);
        }),
        "Whirlpool Rider" => s(
            &["When this creature enters, shuffle the cards from your hand into your library, then draw that many cards."],
            |d, _| on(d, When::Enters, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: false })]),
        ),
        "Whirlpool Warrior" => s(
            &[
                "When this creature enters, shuffle the cards from your hand into your library, then draw that many cards.",
                "{R}, Sacrifice this creature: Each player shuffles the cards from their hand into their library, then draws that many cards.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: false })]);
                let n = activated(d, "{R}", false, vec![], vec![lane(LpPaEffect::HandAwayDrawThatMany { shuffle: true, each: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Stock Up" => s(
            &["Look at the top five cards of your library. Put two of them into your hand and the rest on the bottom of your library in any order."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::LpPaBottomTakeTwo };
                spell(d, vec![], vec![look]);
            },
        ),
        "Pieces of the Puzzle" => s(
            &["Reveal the top five cards of your library. Put up to two instant and/or sorcery cards from among them into your hand and the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::InstantOrSorcery, chosen_to: LookTo::Hand, rest_to: LookRest::LpPaGraveyardUpToTwo };
                spell(d, vec![], vec![look]);
            },
        ),
        "Kiri-Onna" => s(
            &[
                "When this creature enters, return target creature to its owner's hand.",
                "Whenever you cast a Spirit or Arcane spell, you may return this creature to its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::Bounce(0)]);
                may(d, When::YouCastSubtype("Spirit"), vec![], vec![Effect::BounceSelf]);
                may(d, When::YouCastSubtype("Arcane"), vec![], vec![Effect::BounceSelf]);
            },
        ),
        "Banishing Knack" | "Retraction Helix" => s(
            &["Until end of turn, target creature gains \"{T}: Return target nonland permanent to its owner's hand.\""],
            |d, _| spell(d, vec![CREATURE], vec![lane(LpPaEffect::GrantBounceAbilityEot(0))]),
        ),
        "Baral, Chief of Compliance" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "Whenever a spell or ability you control counters a spell, you may draw a card. If you do, discard a card.",
            ],
            |d, _| {
                d.mana_ext.instant_sorcery_discount = 1;
                // By number (game/lp_pa.rs: `Effect::Counter` reports each spell countered).
                d.lp_pa.counters_a_spell_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::MayContinue, draw(1), discard(1)]);
            },
        ),
        "Barrin, Master Wizard" => s(&["{2}, Sacrifice a permanent: Return target creature to its owner's hand."], |d, _| {
            let n = activated(d, "{2}", false, vec![CREATURE], vec![Effect::Bounce(0)]);
            d.activated[n].sacrifice_artifact_or_creature = true;
            d.activated[n].lppa_sacrifice_any_permanent = true;
        }),
        "Cavalcade of Calamity" => s(
            &["Whenever a creature you control with power 1 or less attacks, this enchantment deals 1 damage to the player or planeswalker that creature is attacking."],
            |d, _| {
                d.lp_pa.small_attacker_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::DamageWhatExtraAttacks(1))]);
            },
        ),
        "Crackle with Power" => s(&["Crackle with Power deals five times X damage to each of up to X targets."], |d, _| {
            // "Up to X" (as Kozilek's Command): eight slots, no more than X of them filled.
            const UP_TO: usize = 8;
            let any = Filter { up_to_x: true, ..Filter::ANY };
            spell(d, vec![any; UP_TO], vec![lane(LpPaEffect::FiveXDamageToEachTarget)]);
            d.spell.as_mut().expect("just set").min_targets = Some(0);
        }),
        "Expansion // Explosion" => s(
            &[
                "Copy target instant or sorcery spell with mana value 4 or less. You may choose new targets for the copy.",
                "Split: Explosion deals X damage to any target. Target player draws X cards.",
            ],
            |d, _| {
                let small = Filter { spell_instant_or_sorcery: true, max_mana_value: Some(4), ..SPELL };
                spell(d, vec![small], vec![Effect::CopyTargetSpell(0)]);
                let explosion = vec![Effect::DamageX { to: Recipient::Target(0) }, Effect::DrawXTarget(1)];
                omen(d, Ability::new(vec![Filter::ANY, Filter::PLAYER], explosion));
            },
        ),
        "Generous Patron" => s(
            &[
                "When this creature enters, support 2.",
                "Whenever you put one or more counters on a creature you don't control, draw a card.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let support = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other, other], support) });
                // By number (game/lp_pa.rs).
                d.lp_pa.counters_on_others_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![draw(1)]);
            },
        ),
        "Izzet Charm" => s(
            &[
                "Choose one —",
                "• Counter target noncreature spell unless its controller pays {2}.",
                "• Izzet Charm deals 2 damage to target creature.",
                "• Draw two cards, then discard two cards.",
            ],
            |d, _| {
                let noncreature = Filter { spell_creature: Some(false), ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![noncreature], vec![Effect::CounterUnlessPays(0, 2, 2)]),
                        Ability::new(vec![CREATURE], vec![damage(2, Recipient::Target(0))]),
                        Ability::new(vec![], vec![draw(2), discard(2)]),
                    ],
                );
            },
        ),
        "Past in Flames" => s(
            &[
                "Each instant and sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost.",
                "Flashback {4}{R}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{4}{R}");
                spell(d, vec![], vec![lane(LpPaEffect::InstantsSorceriesGainFlashback)]);
            },
        ),
        "Phyrexian Revoker" => s(
            &[
                "As this creature enters, choose a nonland card name.",
                "Activated abilities of sources with the chosen name can't be activated.",
            ],
            |d, _| {
                // Approximation: the name is chosen by an enters trigger, among the nonland
                // permanents and commanders in the game (game/lp_pa.rs).
                d.lp_pa.revoker = true;
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::RevokerChooseName)]);
            },
        ),
        "Prismari Charm" => s(
            &[
                "Choose one —",
                "• Surveil 2, then draw a card.",
                "• Prismari Charm deals 1 damage to each of one or two targets.",
                "• Return target nonland permanent to its owner's hand.",
            ],
            |d, _| {
                let mut ping = up_to(
                    vec![Filter::ANY, Filter::ANY],
                    vec![damage(1, Recipient::Target(0)), damage(1, Recipient::Target(1))],
                );
                ping.min_targets = Some(1);
                d.lp_pb.distinct_player_targets = true; // one "target" word (CR 115.3)
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::Surveil { n: 2 }, draw(1)]),
                        ping,
                        Ability::new(vec![NONLAND_PERMANENT], vec![Effect::Bounce(0)]),
                    ],
                );
            },
        ),
        "Prismari Command" => s(
            &[
                "Choose two —",
                "• Prismari Command deals 2 damage to any target.",
                "• Target player draws two cards, then discards two cards.",
                "• Target player creates a Treasure token.",
                "• Destroy target artifact.",
            ],
            |d, t| {
                // The two modes chosen, as one mode for each pair (CR 700.2).
                let treasure = t.treasure;
                let part = |i: usize, slot: u8| -> (Filter, Vec<Effect>) {
                    match i {
                        0 => (Filter::ANY, vec![damage(2, Recipient::Target(slot))]),
                        1 => (
                            Filter::PLAYER,
                            vec![
                                Effect::Draw { who: Who::TargetPlayer(slot), n: 2 },
                                Effect::Discard { who: Who::TargetPlayer(slot), n: 2 },
                            ],
                        ),
                        2 => (Filter::PLAYER, vec![Effect::CreateToken { who: Who::TargetPlayer(slot), def: treasure, n: 1 }]),
                        _ => (ARTIFACT, vec![Effect::Destroy(slot)]),
                    }
                };
                let mut pairs = Vec::new();
                for i in 0..4 {
                    for j in i + 1..4 {
                        let ((fa, mut ea), (fb, eb)) = (part(i, 0), part(j, 1));
                        ea.extend(eb);
                        pairs.push(Ability::new(vec![fa, fb], ea));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Prismari, the Inspiration" => s(
            &["Ward\u{2014}Pay 5 life.", "Instant and sorcery spells you cast have storm."],
            |d, _| {
                d.ward_life = Some(5);
                // Storm, by number (game/lp_pa.rs): copies for each spell cast before it this turn.
                d.lp_pa.grants_storm_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::StormCopyExtra)]);
            },
        ),
        "Ral, Crackling Wit" => s(
            &[
                "Whenever you cast a noncreature spell, put a loyalty counter on Ral.",
                "+1: Create a 1/1 blue and red Otter creature token with prowess.",
                "\u{2212}3: Draw three cards, then discard two cards.",
                "\u{2212}10: Draw three cards. You get an emblem with \"Instant and sorcery spells you cast have storm.\"",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::LoyaltySelf(1)]);
                let otter = t.grown("otter_ur_prowess");
                loyalty(d, 1, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: otter, n: 1 }]));
                loyalty(d, -3, Ability::new(vec![], vec![draw(3), discard(2)]));
                loyalty(d, -10, Ability::new(vec![], vec![draw(3), lane(LpPaEffect::StormEmblem)]));
                // The emblem's storm, by number (game/lp_pa.rs).
                d.lp_pa.storm_emblem_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::StormCopyExtra)]);
            },
        ),
        "Samut, Tyrant of Naktamun" => s(&["Instant and sorcery spells you control have split second."], |d, _| {
            d.lp_pa.instants_sorceries_split_second = true;
        }),
        "Shark Typhoon" => s(
            &[
                "Whenever you cast a noncreature spell, create an X/X blue Shark creature token with flying, where X is that spell's mana value.",
                "Cycling {X}{1}{U}",
                "When you cycle this card, create an X/X blue Shark creature token with flying.",
            ],
            |d, t| {
                let shark = t.grown("shark_x_flying");
                on(d, When::YouCastNoncreatureMv, vec![], vec![Effect::CreateTokenXxAmount { def: shark }]);
                let n = activated(d, "{X}{1}{U}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
                on(d, When::YouCycleThis, vec![], vec![lane(LpPaEffect::CreateTokenXxX { def: shark })]);
            },
        ),
        "Sigil of Sleep" => s(
            &[
                "Enchant creature",
                "Whenever enchanted creature deals damage to a player, return target creature that player controls to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                // By number (game/lp_pa.rs); "that player" is the trigger's `about`.
                d.lp_pa.enchanted_damages_player_trigger = Some(d.triggers.len());
                let theirs = Filter { lppa_about_controls: true, ..CREATURE };
                on(d, When::Never, vec![theirs], vec![Effect::Bounce(0)]);
            },
        ),
        "Slithermuse" => s(
            &[
                "When this creature leaves the battlefield, choose an opponent. If that player has more cards in hand than you, draw cards equal to the difference.",
                "Evoke {3}{U}",
            ],
            |d, _| {
                on(d, When::LeavesBattlefield, vec![], vec![lane(LpPaEffect::DrawUpToOpponentsHand)]);
                d.alt_cost = Some((ManaCost::parse("{3}{U}").expect("cost"), 0));
                d.mana_ext.evoke = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        "Sokka, Tenacious Tactician" => s(
            &[
                "Menace, prowess",
                "Other Allies you control have menace and prowess.",
                "Whenever you cast a noncreature spell, create a 1/1 white Ally creature token.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::MENACE);
                static_on(d, Scope::OtherYourSubtype("Ally"), false, Keywords::MENACE);
                // Approximation: Sokka's prowess and the other Allies' granted prowess as one
                // trigger pumping each Ally you control (Sokka is an Ally).
                // The token trigger goes on the stack first, so the pump resolves before it (the new
                // Ally didn't see this spell).
                let ally = t.grown("ally_1_1_white");
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: ally, n: 1 }]);
                let prowess = Effect::PumpYourSubtypeEot { sub: "Ally", power: 1, toughness: 1 };
                on(d, When::YouCastNoncreature, vec![], vec![prowess]);
            },
        ),
        "Verity Circle" => s(
            &[
                "Whenever a creature an opponent controls becomes tapped, if it isn't being declared as an attacker, you may draw a card.",
                "{4}{U}: Tap target creature without flying.",
            ],
            |d, _| {
                // By number (game/lp_pa.rs).
                d.lp_pa.opponent_creature_tapped_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::MayContinue, draw(1)]);
                let grounded = Filter { creature_without_flying: true, ..CREATURE };
                activated(d, "{4}{U}", false, vec![grounded], vec![Effect::Tap(0)]);
            },
        ),
        "Vexing Shusher" => s(&["This spell can't be countered.", "{R/G}: Target spell can't be countered."], |d, _| {
            d.uncounterable = true;
            activated(d, "{R/G}", false, vec![SPELL], vec![lane(LpPaEffect::SpellUncounterable(0))]);
        }),
        "Veyran, Voice of Duality" => s(
            &[
                "Magecraft \u{2014} Whenever you cast or copy an instant or sorcery spell, Veyran gets +1/+1 until end of turn.",
                "If you casting or copying an instant or sorcery spell causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| {
                on(d, When::YouCastOrCopyInstantOrSorcery, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                d.doubles_triggers_of = Some(TriggerDoubler::LpPaInstantSorceryCastOrCopy);
                d.lp_pa.veyran = true;
            },
        ),
        "Wall of Roots" => s(&["Put a -0/-1 counter on this creature: Add {G}. Activate only once each turn."], |d, _| {
            // A mana ability (no target, adds mana): the counter goes on as it resolves, at once.
            let e = vec![Effect::LaneLpPd(bolt_core::LpPdEffect::MinusToughnessCounterSelf), Effect::AddMana { color: Color::Green, n: 1 }];
            let n = activated(d, "", false, vec![], e);
            d.activated[n].once_each_turn = true;
        }),
        _ => None,
    }
}

/// "~'s power is equal to the number of instant and sorcery cards in your graveyard." (CR 604.3)
fn instants_and_sorceries_power(d: &mut CardDef) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.scale) = (1, Some(Scale::LpPaInstantSorceryInYourGraveyard));
}

/// The round-10 cards lane PA scripts (`every_round_ten_card_of_lane_pa_is_supported`).
pub const PG_GROW_R10_PA_SCRIPTED: &[&str] = &[
    "Bond Beetle",
    "Coruscation Mage",
    "Goblin Electromancer",
    "Stormcatch Mentor",
    "Guttersnipe",
    "Talrand, Sky Summoner",
    "Monastery Mentor",
    "Thought Scour",
    "Treasure Cruise",
    "Brainstone",
    "Universal Solvent",
    "Impulse",
    "Repeal",
    "Blue Sun's Zenith",
    "Fiery Islet",
    "Riverglide Pathway // Lavaglide Pathway",
    "Mystical Dispute",
    "Magic Damper",
    "Temur Battle Rage",
    "Enigma Drake",
    "Haughty Djinn",
    "Thran Quarry",
    "Sokenzan, Crucible of Defiance",
    "Tolarian Winds",
    "Whirlpool Rider",
    "Whirlpool Warrior",
    "Stock Up",
    "Pieces of the Puzzle",
    "Kiri-Onna",
    "Banishing Knack",
    "Retraction Helix",
    "Baral, Chief of Compliance",
    "Barrin, Master Wizard",
    "Cavalcade of Calamity",
    "Crackle with Power",
    "Expansion // Explosion",
    "Generous Patron",
    "Izzet Charm",
    "Past in Flames",
    "Phyrexian Revoker",
    "Prismari Charm",
    "Prismari Command",
    "Prismari, the Inspiration",
    "Ral, Crackling Wit",
    "Samut, Tyrant of Naktamun",
    "Shark Typhoon",
    "Sigil of Sleep",
    "Slithermuse",
    "Sokka, Tenacious Tactician",
    "Verity Circle",
    "Vexing Shusher",
    "Veyran, Voice of Duality",
    "Wall of Roots",
];
