//! Cards push 5, lane AD: the next most-used Commander cards (pool round 6), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ad.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::LpPaEffect;

/// Extort (CR 702.101), as week_wa's: "Whenever you cast a spell, you may pay {W/B}. If you do,
/// each opponent loses 1 life and you gain that much life."
fn extort(d: &mut CardDef) {
    let pay = Effect::MayPay(ManaCost::parse("{W/B}").expect("cost"));
    let drain = vec![
        pay,
        // More than two players: each opponent loses 1 and you gain the total (replaces the next
        // two effects, the two-player drain; game/mp_pb.rs).
        Effect::MpPb(bolt_core::MpPbEffect::ExtortDrain),
        Effect::LoseLife {
            who: Who::EachOpponent,
            n: 1,
        },
        Effect::GainLife { who: Who::You, n: 1 },
    ];
    on(d, When::YouCast, vec![], drain);
}

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Ingest as Ulamog's "defending player exiles": the player this creature damaged.
        "Benthic Infiltrator" => s(&["Devoid", "Ingest", "This creature can't be blocked."], |d, _| {
            d.colors = [false; 5];
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::DefendingPlayerExilesTop(1)]);
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Omenspeaker" => s(&["When this creature enters, scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Fade into Antiquity" => s(&["Exile target artifact or enchantment."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
        }),
        "Uktabi Orangutan" => s(&["When this creature enters, destroy target artifact."], |d, _| {
            on(d, When::Enters, vec![ARTIFACT], vec![Effect::Destroy(0)]);
        }),
        "Juvenile Gloomwidow" => s(&["Wither"], |d, _| {
            d.lp_r.wither = true;
        }),
        "Indatha Crystal" => s(&["{T}: Add {W}, {B}, or {G}.", "Cycling {2}"], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::White, Color::Black, Color::Green]));
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Orochi Sustainer" => s(&["{T}: Add {G}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
        }),
        "Faithful Watchdog" => s(&["This creature enters with three +1/+1 counters on it."], |d, _| {
            d.enters_counters = Some((3, Condition::Always));
        }),
        "Vulshok Sorcerer" => s(&["{T}: This creature deals 1 damage to any target."], |d, _| {
            activated(d, "", true, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Explosive Shot" => s(&["Explosive Shot deals 4 damage to target creature."], |d, _| {
            spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
        }),
        "Shatter" => s(&["Destroy target artifact."], |d, _| {
            spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]);
        }),
        "Alchemax Slayer-Bots" => s(
            &["When this creature enters, tap target creature an opponent controls and put a stun counter on it."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]),
        ),
        "Grey Havens Navigator" => s(&["When this creature enters, scry 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Inkfathom Infiltrator" => s(&["This creature can't block and can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::CANT_BLOCK.with(Keywords::UNBLOCKABLE));
        }),
        // As Exosuit Savior.
        "Stickytongue Sentinel" => s(
            &["When this creature enters, return up to one other target permanent you control to its owner's hand."],
            |d, _| {
                let yours = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    other: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                d.triggers.push(Trigger {
                    when: When::Enters,
                    ability: up_to(vec![yours], vec![Effect::Bounce(0)]),
                });
            },
        ),
        "Dragonborn Looter" => s(&["{1}, {T}: Draw a card, then discard a card."], |d, _| {
            activated(d, "{1}", true, vec![], vec![draw(1), discard(1)]);
        }),
        "Fire Nation's Conquest" => s(&["Creatures you control get +1/+0."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::NONE);
            d.statics.last_mut().expect("just added").power = 1;
        }),
        "Guardians of Akrasa" => s(&["Exalted"], |d, _| {
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
        }),
        "Syndicate Enforcer" => s(&["Extort"], |d, _| extort(d)),
        "Chosen by Heliod" => s(
            &["Enchant creature", "When this Aura enters, draw a card.", "Enchanted creature gets +0/+2."],
            |d, _| {
                enchant_creature(d);
                on(d, When::Enters, vec![], vec![draw(1)]);
                attached(d, false, 0, 2, Keywords::NONE);
            },
        ),
        "Blightsoil Druid" => s(&["{T}, Pay 1 life: Add {G}."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Green]));
            d.mana_ext.mana_life_cost = 1;
        }),
        "Unlucky Drop" => s(
            &["Target artifact or creature's owner puts it on their choice of the top or bottom of their library."],
            |d, _| spell(d, vec![ARTIFACT_OR_CREATURE], vec![Effect::Tuck(0)]),
        ),
        "Shattered Perception" => s(
            &["Discard all the cards in your hand, then draw that many cards.", "Flashback {5}{R}"],
            |d, _| {
                let wheel = LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false };
                spell(d, vec![], vec![Effect::LaneLpPa(wheel)]);
                d.flashback = ManaCost::parse("{5}{R}");
            },
        ),
        // Casualty as A Little Chat's.
        "Rob the Archives" => s(
            &["Casualty 1", "Exile the top two cards of your library. You may play those cards this turn."],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(1));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                spell(d, vec![], vec![Effect::ExileTopToPlayThisTurn(2)]);
            },
        ),
        "Furnace Hellkite" => s(
            &["Affinity for artifacts", "{R}: This creature gets +1/+0 until end of turn."],
            |d, _| {
                d.reduction = Some(Reduction::PerArtifactYouControl);
                activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        "Howl from Beyond" => s(&["Target creature gets +X/+0 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::PumpXAndGrant { slot: 0, keywords: Keywords::NONE }]);
        }),
        "Vivien's Grizzly" => s(
            &["{3}{G}: Look at the top card of your library. If it's a creature or planeswalker card, you may reveal it and put it into your hand. If you don't put the card into your hand, put it on the bottom of your library."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 1,
                    pick: Pick::CreatureOrPlaneswalker,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                activated(d, "{3}{G}", false, vec![], vec![look]);
            },
        ),
        "Fates' Reversal" => s(
            &["Return up to one target creature card from your graveyard to your hand. Venture into the dungeon."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let venture = Effect::Subsystem(bolt_core::SubsystemEffect::Venture);
                let mut a = up_to(vec![card], vec![Effect::Bounce(0), venture]);
                a.min_targets = Some(0);
                d.spell = Some(a);
            },
        ),
        "Falkenrath Celebrants" => s(&["When this creature enters, create two Blood tokens."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.blood, n: 2 }]);
        }),
        "Planar Portal" => s(
            &["{6}, {T}: Search your library for a card, put that card into your hand, then shuffle."],
            |d, _| {
                activated(d, "{6}", true, vec![], vec![search(SearchFor::Any, SearchTo::Hand)]);
            },
        ),
        // Cap (the existing effect's): "can't block" applies to the creatures without flying as it resolves, so a
        // creature that enters later, or loses flying later, this turn can still block.
        "Fire of Orthanc" => s(
            &["Destroy target artifact or land. Creatures without flying can't block this turn."],
            |d, _| {
                let f = Filter { players: false, creatures: false, planeswalkers: false, artifacts: true, lands: true, ..Filter::ANY };
                spell(d, vec![f], vec![Effect::Destroy(0), Effect::CreaturesWithoutFlyingCantBlockThisTurn]);
            },
        ),
        // The cost as Meloku the Clouded Mirror's.
        "Soratami Savant" => s(
            &["{3}, Return a land you control to its owner's hand: Counter target spell unless its controller pays {3}."],
            |d, _| {
                let n = activated(d, "{3}", false, vec![SPELL], vec![Effect::CounterUnlessPays(0, 3, 3)]);
                d.activated[n].return_land = true;
            },
        ),
        "Spiketail Hatchling" => s(
            &["Sacrifice this creature: Counter target spell unless its controller pays {1}."],
            |d, _| {
                let n = activated(d, "", false, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Snarling Wolf" => s(
            &["{1}{G}: This creature gets +2/+2 until end of turn. Activate only once each turn."],
            |d, _| {
                let n = activated(d, "{1}{G}", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
                d.activated[n].once_each_turn = true;
            },
        ),
        "Goblin Tomb Raider" => s(
            &["As long as you control an artifact, this creature gets +1/+0 and has haste."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::HASTE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.condition = Some(StaticCondition::ControlArtifactsAtLeast(1));
            },
        ),
        "Geology Enthusiast" => s(
            &[
                "At the beginning of your end step, create a tapped Powerstone token.",
                "{6}: Draw a card and put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                let stone = Effect::LaneLpPa(LpPaEffect::TokenTapped(t.powerstone));
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![stone]);
                activated(d, "{6}", false, vec![], vec![draw(1), Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Sentinel of the Nameless City" => s(
            &["Whenever this creature enters or attacks, create a Map token."],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("map"), n: 1 }]);
                }
            },
        ),
        "Krosan Wayfarer" => s(
            &["Sacrifice this creature: You may put a land card from your hand onto the battlefield."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![Effect::MayPutLandFromHand]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Teetering Peaks" => s(
            &["This land enters tapped.", "When this land enters, target creature gets +2/+0 until end of turn.", "{T}: Add {R}."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 2, toughness: 0 }]);
                d.mana = Some(ManaSource::of(&[Color::Red]));
            },
        ),
        "History of Benalia" => s(
            &[
                "I, II — Create a 2/2 white Knight creature token with vigilance.",
                "III — Knights you control get +2/+1 until end of turn.",
            ],
            |d, t| {
                for n in [1, 2] {
                    let knight = Effect::CreateToken { who: Who::You, def: t.grown("knight_2_2_white_vigilance"), n: 1 };
                    chapter(d, n, Ability::new(vec![], vec![knight]));
                }
                let pump = Effect::PumpYourSubtypeEot { sub: "Knight", power: 2, toughness: 1 };
                chapter(d, 3, Ability::new(vec![], vec![pump]));
            },
        ),
        // Spirit or Arcane as Double Down's outlaw spells: one trigger, and changeling spells are Spirits.
        "Kami of the Waning Moon" => s(
            &["Whenever you cast a Spirit or Arcane spell, target creature gains fear until end of turn."],
            |d, _| {
                let which = W3cCast { subtypes: &["Spirit", "Arcane"], ..W3cCast::of(W3cKind::Any) };
                let fear = Effect::Grant { slot: 0, keywords: Keywords::FEAR };
                on(d, When::W3cC(W3cWhen::YouCast(which)), vec![CREATURE], vec![fear]);
            },
        ),
        "Serene Steward" => s(
            &["Whenever you gain life, you may pay {W}. If you do, put a +1/+1 counter on target creature."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{W}").expect("cost"));
                on(d, When::YouGainLife, vec![CREATURE], vec![pay, Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Soul Channeling" => s(&["Enchant creature", "Pay 2 life: Regenerate enchanted creature."], |d, _| {
            enchant_creature(d);
            let n = activated(d, "", false, vec![], vec![Effect::RegenerateAttached]);
            d.activated[n].life = 2;
        }),
        // The sacrifice as Fanatical Devotion's: any creature (the Aura isn't one).
        "Dark Privilege" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1.", "Sacrifice a creature: Regenerate enchanted creature."],
            |d, _| {
                enchant_creature(d);
                attached(d, false, 1, 1, Keywords::NONE);
                let n = activated(d, "", false, vec![], vec![Effect::RegenerateAttached]);
                d.activated[n].sacrifice_other_creature = true;
            },
        ),
        "Solidarity" => s(&["Creatures you control get +0/+5 until end of turn."], |d, _| {
            spell(d, vec![], vec![Effect::PumpAll { who: Who::You, power: 0, toughness: 5 }]);
        }),
        // As Captain Kathryn Janeway's "that creature explores". Cap (Janeway's recipe): if the Scout has left the
        // battlefield before the trigger resolves, it doesn't explore (the rules still reveal, and a land goes to hand).
        "Cenote Scout" => s(&["When this creature enters, it explores."], |d, _| {
            let it = Filter { triggering: true, ..CREATURE };
            on(d, When::Enters, vec![it], vec![Effect::Explore(0)]);
        }),
        "Leshrac's Rite" => s(&["Enchant creature", "Enchanted creature has swampwalk."], |d, _| {
            enchant_creature(d);
            attached(d, false, 0, 0, Keywords::SWAMPWALK);
        }),
        "Mark of the Vampire" => s(&["Enchant creature", "Enchanted creature gets +2/+2 and has lifelink."], |d, _| {
            enchant_creature(d);
            attached(d, false, 2, 2, Keywords::LIFELINK);
        }),
        "Contraband Kingpin" => s(&["Whenever an artifact you control enters, scry 1."], |d, _| {
            on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        // "Another creature", anyone's: yours and your opponents'.
        "Wretched Anurid" => s(&["Whenever another creature enters, you lose 1 life."], |d, _| {
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                on(d, when, vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }]);
            }
        }),
        "Now for Wrath, Now for Ruin!" => s(
            &["Put a +1/+1 counter on each creature you control. They gain vigilance until end of turn. The Ring tempts you."],
            |d, _| {
                let effects = vec![
                    Effect::CountersAll { who: Who::You, n: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                    Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts),
                ];
                spell(d, vec![], effects);
            },
        ),
        // For Mirrodin! as Hexplate Wallbreaker's.
        "Hexgold Hoverwings" => s(
            &[
                "For Mirrodin!",
                "Equipped creature has flying.",
                "Creatures you control that are equipped get +1/+0.",
                "Equip {2}{W}",
            ],
            |d, t| {
                let rebel = Effect::CreateToken { who: Who::You, def: t.rebel, n: 1 };
                on(d, When::Enters, vec![], vec![rebel, Effect::AttachToCreated]);
                attached(d, false, 0, 0, Keywords::FLYING);
                static_on(d, Scope::LpFYourEquippedCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                equip(d, "{2}{W}");
            },
        ),
        // Adapt as Basking Broodscale's.
        "Knighted Myr" => s(
            &["{2}{W}: Adapt 1.", "Whenever one or more +1/+1 counters are put on this creature, it gains double strike until end of turn."],
            |d, _| {
                activated(d, "{2}{W}", false, vec![], vec![Effect::AdaptSelf(1)]);
                on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        "Imperial Oath" => s(&["Create three 2/2 white Samurai creature tokens with vigilance. Scry 3."], |d, t| {
            let samurai = Effect::CreateToken { who: Who::You, def: t.grown("samurai_2_2_white_vigilance"), n: 3 };
            spell(d, vec![], vec![samurai, Effect::Scry { n: 3 }]);
        }),
        "Kitesail" => s(&["Equipped creature gets +1/+0 and has flying.", "Equip {2}"], |d, _| {
            attached(d, false, 1, 0, Keywords::FLYING);
            equip(d, "{2}");
        }),
        "Drainpipe Vermin" => s(
            &["When this creature dies, you may pay {B}. If you do, target player discards a card."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{B}").expect("cost"));
                on(d, When::Dies, vec![Filter::PLAYER], vec![pay, Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]);
            },
        ),
        // The animation as Restless Anchorage's.
        "Selesnya Keyrune" => s(
            &["{T}: Add {G} or {W}.", "{G}{W}: This artifact becomes a 3/3 green and white Wolf artifact creature until end of turn."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 3,
                    toughness: 3,
                    subtypes: &["Wolf"],
                    keywords: Keywords::NONE,
                    colors: Some([true, false, false, false, true]),
                    artifact: true,
                    all_creature_types: false,
                };
                activated(d, "{G}{W}", false, vec![], vec![animate]);
            },
        ),
        "Fire Nation Archers" => s(
            &["{5}: This creature deals 2 damage to each opponent. Create a 2/2 red Soldier creature token."],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.grown("soldier_2_2_red"), n: 1 };
                activated(d, "{5}", false, vec![], vec![damage(2, Recipient::EachOpponent), soldier]);
            },
        ),
        // Living weapon as Kaldra Compleat's.
        "Colossal Dreadmask" => s(
            &["Living weapon", "Equipped creature gets +6/+6 and has trample.", "Equip {3}{G}{G}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 6, 6, Keywords::TRAMPLE);
                equip(d, "{3}{G}{G}");
            },
        ),
        "Hornswoggle" => s(&["Counter target creature spell. You create a Treasure token."], |d, t| {
            let creature_spell = Filter { spell_creature: Some(true), ..SPELL };
            let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
            spell(d, vec![creature_spell], vec![Effect::Counter(0), treasure]);
        }),
        "Selesnya Cluestone" => s(
            &["{T}: Add {G} or {W}.", "{G}{W}, {T}, Sacrifice this artifact: Draw a card."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
                let n = activated(d, "{G}{W}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Doom's Servo-Guards" => s(&["When this creature enters, you gain 2 life and mill two cards."], |d, _| {
            let effects = vec![Effect::GainLife { who: Who::You, n: 2 }, Effect::Mill { who: Who::You, n: 2 }];
            on(d, When::Enters, vec![], effects);
        }),
        "Rescue" => s(&["Return target permanent you control to its owner's hand."], |d, _| {
            let yours = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                controller: Controller::You,
                ..Filter::ANY
            };
            spell(d, vec![yours], vec![Effect::Bounce(0)]);
        }),
        "Sandstone Bridge" => s(
            &[
                "This land enters tapped.",
                "When this land enters, target creature gets +1/+1 and gains vigilance until end of turn.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let fx = vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                on(d, When::Enters, vec![CREATURE], fx);
                d.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        // Addendum as Unbreakable Formation's. Cap (that recipe): "your main phase" is checked as it resolves, not as
        // it was cast (the same in practice, except for a copy).
        "Arrester's Zeal" => s(
            &[
                "Target creature gets +2/+2 until end of turn.",
                "Addendum — If you cast this spell during your main phase, that creature gains flying until end of turn.",
            ],
            |d, _| {
                let mut a = Ability::new(
                    vec![CREATURE],
                    vec![
                        Effect::Pump { slot: 0, power: 2, toughness: 2 },
                        Effect::StopUnlessCondition,
                        Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                    ],
                );
                a.condition = Some(Condition::YourMainPhase);
                d.spell = Some(a);
            },
        ),
        // "Up to two target creatures" is one target word: the two identical slots can't pick the same creature.
        "Feeling of Dread" => s(&["Tap up to two target creatures.", "Flashback {1}{U}"], |d, _| {
            d.flashback = ManaCost::parse("{1}{U}");
            d.spell = Some(up_to(vec![CREATURE; 2], vec![Effect::Tap(0), Effect::Tap(1)]));
        }),
        // A Room (CR 709.5), as Bottomless Pool // Locker Room.
        "Grand Entryway // Elegant Rotunda" => s(
            &[
                "When you unlock this door, create a 1/1 white Glimmer enchantment creature token.",
                "Split: When you unlock this door, put a +1/+1 counter on each of up to two target creatures.",
            ],
            |d, t| {
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let glimmer = Effect::CreateToken { who: Who::You, def: t.glimmer, n: 1 };
                d.triggers.push(Trigger { when: When::UnlockThisDoor(0), ability: Ability::new(vec![], vec![glimmer]) });
                let counters = up_to(vec![CREATURE; 2], vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }]);
                d.triggers.push(Trigger { when: When::UnlockThisDoor(1), ability: counters });
            },
        ),
        "Aether Tradewinds" => s(
            &["Return target permanent you control and target permanent you don't control to their owners' hands."],
            |d, _| {
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let yours = Filter { controller: Controller::You, ..permanent };
                let theirs = Filter { controller: Controller::Opponent, ..permanent };
                spell(d, vec![yours, theirs], vec![Effect::Bounce(0), Effect::Bounce(1)]);
            },
        ),
        "Spiteful Prankster" => s(
            &[
                "During your turn, this creature has first strike.",
                "Whenever another creature dies, this creature deals 1 damage to target player or planeswalker.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE);
                let player_or_pw = Filter { creatures: false, ..Filter::ANY };
                on(d, When::AnotherCreatureDies, vec![player_or_pw], vec![damage(1, Recipient::Target(0))]);
            },
        ),
        "Teyo, the Shieldmage" => s(
            &["You have hexproof.", "\u{2212}2: Create a 0/3 white Wall creature token with defender."],
            |d, t| {
                d.player_hexproof = true;
                let wall = Effect::CreateToken { who: Who::You, def: t.grown("wall_0_3_white_defender"), n: 1 };
                loyalty(d, -2, Ability::new(vec![], vec![wall]));
            },
        ),
        "Fae Offering" => s(
            &["At the beginning of each end step, if you've cast both a creature spell and a noncreature spell this turn, create a Clue token, a Food token, and a Treasure token."],
            |d, t| {
                let make = |def| Effect::CreateToken { who: Who::You, def, n: 1 };
                let fx = vec![make(t.clue), make(t.food), make(t.treasure)];
                conditional(d, When::EndStep { your_turn_only: false }, Condition::CastCreatureAndNoncreatureThisTurn, vec![], fx);
            },
        ),
        // "That player": the player it damaged (Who::DefendingPlayer, as annihilator's).
        "Dimir Cutpurse" => s(
            &["Whenever this creature deals combat damage to a player, that player discards a card and you draw a card."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Discard { who: Who::DefendingPlayer, n: 1 }, draw(1)]);
            },
        ),
        // A characteristic-defining power as Pack Rat's (printed Rats only: changelings count by
        // `Scale::PerYouControlSubtype`'s own subtype check).
        "Swarm of Rats" => s(&["Swarm of Rats's power is equal to the number of Rats you control."], |d, _| {
            d.power = 0;
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 1;
            st.scale = Some(Scale::PerYouControlSubtype("Rat"));
        }),
        // As Noggle the Mind.
        "Ichthyomorphosis" => s(
            &["Enchant creature", "Enchanted creature loses all abilities and is a blue Fish with base power and toughness 0/1."],
            |d, _| {
                enchant_creature(d);
                d.enchanted_creature_type_becomes = Some("Fish");
                static_on(d, Scope::Attached, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.lose_abilities = true;
                st.base_pt = Some((0, 1));
                st.set_colors = Some([false, true, false, false, false]);
            },
        ),
        // The sacrifice as Dina, Soul Steeper's: another creature.
        "Novice Dissector" => s(
            &["{1}, Sacrifice another creature: Put a +1/+1 counter on target creature. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The animation as Restless Anchorage's.
        "Forbidding Watchtower" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{1}{W}: This land becomes a 1/5 white Soldier creature until end of turn. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 1,
                    toughness: 5,
                    subtypes: &["Soldier"],
                    keywords: Keywords::NONE,
                    colors: Some([true, false, false, false, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{W}", false, vec![], vec![animate]);
            },
        ),
        "Webweaver Changeling" => s(
            &["Changeling", "When this creature enters, if there are three or more creature cards in your graveyard, you gain 5 life."],
            |d, _| {
                d.changeling = true;
                let gain = vec![Effect::GainLife { who: Who::You, n: 5 }];
                conditional(d, When::Enters, Condition::GrPdCreatureCardsInYourGraveyardAtLeast(3), vec![], gain);
            },
        ),
        "Oasis" => s(&["{T}: Prevent the next 1 damage that would be dealt to target creature this turn."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::PreventNextDamageToTargetThisTurn { slot: 0, n: 1 }]);
        }),
        // Disguise as Hunted Bonebrute's.
        "Concealed Weapon" => s(
            &[
                "Equipped creature gets +3/+0.",
                "Disguise {2}{R}",
                "When this Equipment is turned face up, attach it to target creature you control.",
                "Equip {1}{R}",
            ],
            |d, _| {
                attached(d, false, 3, 0, Keywords::NONE);
                d.morph = ManaCost::parse("{2}{R}");
                d.lp_pc.disguise = true;
                on(d, When::TurnedFaceUp, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                equip(d, "{1}{R}");
            },
        ),
        // Graft as Plaxcaster Frogling's.
        "Sporeback Troll" => s(&["Graft 2", "{1}{G}: Regenerate target creature with a +1/+1 counter on it."], |d, _| {
            d.enters_counters = Some((2, Condition::Always));
            let it = Filter { triggering: true, ..CREATURE };
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                let move_one = Effect::LaneS13(bolt_core::S13Effect::MoveOnePlusCounterFromSourceTo(0));
                let mut a = Ability::new(vec![it], vec![move_one]).optional();
                a.condition = Some(Condition::SourceHasCounters);
                d.triggers.push(Trigger { when, ability: a });
            }
            let with_counter = Filter { plus_counter: true, ..CREATURE };
            activated(d, "{1}{G}", false, vec![with_counter], vec![Effect::Regenerate(0)]);
        }),
        // Suspend as Glimpse of Tomorrow's. Cap (Glimpse's recipe): suspending it is an activated ability that uses the
        // stack, not a special action.
        "Rift Bolt" => s(&["Rift Bolt deals 3 damage to any target.", "Suspend 1—{R}"], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            let n = activated(d, "{R}", false, vec![], vec![Effect::SuspendSource(1)]);
            d.activated[n].plot = true;
            d.activated[n].sorcery = true;
        }),
        "Blighted Burgeoning" => s(
            &[
                "Enchant land",
                "When this Aura enters, incubate 2.",
                "Whenever enchanted land is tapped for mana, its controller adds an additional one mana of any color.",
            ],
            |d, t| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                d.mana_ext.enchanted_land_extra_any = true;
                on(d, When::Enters, vec![], vec![Effect::LaneLpPa(LpPaEffect::IncubateN { def: t.incubator, n: 2 })]);
            },
        ),
        "Enslaved Dwarf" => s(
            &["{R}, Sacrifice this creature: Target black creature gets +1/+0 and gains first strike until end of turn."],
            |d, _| {
                let black = Filter { color: Some(Color::Black as u8), ..CREATURE };
                let fx = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE }];
                let n = activated(d, "{R}", false, vec![black], fx);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Spirit Bonds" => s(
            &[
                "Whenever a nontoken creature you control enters, you may pay {W}. If you do, create a 1/1 white Spirit creature token with flying.",
                "{1}{W}, Sacrifice a Spirit: Target non-Spirit creature gains indestructible until end of turn.",
            ],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{W}").expect("cost"));
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                // An enchantment: "another" excludes nothing.
                on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![pay, spirit]);
                let non_spirit = Filter { not_subtype: Some("Spirit"), ..CREATURE };
                let n = activated(d, "{1}{W}", false, vec![non_spirit], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
                d.activated[n].sacrifice_subtype = Some("Spirit");
            },
        ),
        // "Equip creature token" as Equip legendary creature's (pg_d3): an attach at sorcery speed.
        "Team Pennant" => s(
            &["Equipped creature gets +1/+1 and has vigilance and trample.", "Equip creature token {1}", "Equip {3}"],
            |d, _| {
                attached(d, false, 1, 1, Keywords::VIGILANCE.with(Keywords::TRAMPLE));
                let token = Filter { tokens_only: true, ..YOUR_CREATURE };
                let n = activated(d, "{1}", false, vec![token], vec![Effect::Attach { slot: 0 }]);
                d.activated[n].sorcery = true;
                equip(d, "{3}");
            },
        ),
        _ => None,
    }
}

pub const W5_AD_SCRIPTED: &[&str] = &[
    "Benthic Infiltrator",
    "Feeling of Dread",
    "Grand Entryway // Elegant Rotunda",
    "Omenspeaker",
    "Fade into Antiquity",
    "Uktabi Orangutan",
    "Juvenile Gloomwidow",
    "Indatha Crystal",
    "Orochi Sustainer",
    "Faithful Watchdog",
    "Vulshok Sorcerer",
    "Explosive Shot",
    "Shatter",
    "Alchemax Slayer-Bots",
    "Grey Havens Navigator",
    "Inkfathom Infiltrator",
    "Stickytongue Sentinel",
    "Dragonborn Looter",
    "Fire Nation's Conquest",
    "Guardians of Akrasa",
    "Syndicate Enforcer",
    "Chosen by Heliod",
    "Blightsoil Druid",
    "Unlucky Drop",
    "Shattered Perception",
    "Rob the Archives",
    "Furnace Hellkite",
    "Howl from Beyond",
    "Vivien's Grizzly",
    "Fates' Reversal",
    "Falkenrath Celebrants",
    "Planar Portal",
    "Fire of Orthanc",
    "Soratami Savant",
    "Spiketail Hatchling",
    "Snarling Wolf",
    "Goblin Tomb Raider",
    "Geology Enthusiast",
    "Sentinel of the Nameless City",
    "Krosan Wayfarer",
    "Teetering Peaks",
    "History of Benalia",
    "Kami of the Waning Moon",
    "Serene Steward",
    "Soul Channeling",
    "Dark Privilege",
    "Solidarity",
    "Cenote Scout",
    "Leshrac's Rite",
    "Mark of the Vampire",
    "Contraband Kingpin",
    "Wretched Anurid",
    "Now for Wrath, Now for Ruin!",
    "Hexgold Hoverwings",
    "Knighted Myr",
    "Imperial Oath",
    "Kitesail",
    "Drainpipe Vermin",
    "Selesnya Keyrune",
    "Fire Nation Archers",
    "Colossal Dreadmask",
    "Hornswoggle",
    "Selesnya Cluestone",
    "Doom's Servo-Guards",
    "Rescue",
    "Sandstone Bridge",
    "Arrester's Zeal",
    "Aether Tradewinds",
    "Spiteful Prankster",
    "Teyo, the Shieldmage",
    "Fae Offering",
    "Dimir Cutpurse",
    "Swarm of Rats",
    "Ichthyomorphosis",
    "Novice Dissector",
    "Forbidding Watchtower",
    "Webweaver Changeling",
    "Oasis",
    "Concealed Weapon",
    "Sporeback Troll",
    "Rift Bolt",
    "Blighted Burgeoning",
    "Enslaved Dwarf",
    "Spirit Bonds",
    "Team Pennant",
];
