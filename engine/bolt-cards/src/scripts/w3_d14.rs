//! Cards push 3, desktop lane D14: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d14.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::GrowPcEffect;

/// "Target permanent".
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn plain_static(scope: Scope) -> Static {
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

/// Madness (CR 702.35), as lane d1's: discarded, it's exiled and may be cast for `cost`.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Deranged Hermit's Squirrels: every Sliver, whoever controls it, itself included.
        "Sinew Sliver" => s(&["All Sliver creatures get +1/+1."], |d, _| {
            d.statics.push(Static {
                power: 1,
                toughness: 1,
                ..plain_static(Scope::LpJSubtypeCreatures("Sliver"))
            });
        }),
        "Root Out" => s(&["Destroy target artifact or enchantment.", "Investigate."], |d, t| {
            let effects = vec![Effect::Destroy(0), Effect::Investigate { def: t.clue, n: 1 }];
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], effects);
        }),
        "Grixis Charm" => s(
            &[
                "Choose one —",
                "• Return target permanent to its owner's hand.",
                "• Target creature gets -4/-4 until end of turn.",
                "• Creatures you control get +2/+0 until end of turn.",
            ],
            |d, _| {
                let shrink = Effect::Pump {
                    slot: 0,
                    power: -4,
                    toughness: -4,
                };
                let rally = Effect::PumpAll {
                    who: Who::You,
                    power: 2,
                    toughness: 0,
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![PERMANENT], vec![Effect::Bounce(0)]),
                        Ability::new(vec![CREATURE], vec![shrink]),
                        Ability::new(vec![], vec![rally]),
                    ],
                );
            },
        ),
        "Sinister Sabotage" => s(&["Counter target spell.", "Surveil 1."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::Surveil { n: 1 }]);
        }),
        "Goblin Burrows" => s(
            &["{T}: Add {C}.", "{1}{R}, {T}: Target Goblin creature gets +2/+0 until end of turn."],
            |d, _| {
                colorless(d);
                let goblin = Filter {
                    subtype: Some("Goblin"),
                    ..CREATURE
                };
                let pump = Effect::Pump {
                    slot: 0,
                    power: 2,
                    toughness: 0,
                };
                activated(d, "{1}{R}", true, vec![goblin], vec![pump]);
            },
        ),
        "Alchemist's Greeting" => s(
            &["Alchemist's Greeting deals 4 damage to target creature.", "Madness {1}{R}"],
            |d, _| {
                spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
                madness(d, "{1}{R}");
            },
        ),
        "Akiri, Line-Slinger" => s(&["Akiri gets +1/+0 for each artifact you control.", "Partner"], |d, _| {
            // "Partner" is deck building only (CR 702.124).
            d.statics.push(Static {
                power: 1,
                scale: Some(Scale::PerArtifactYouControl),
                ..plain_static(Scope::This)
            });
        }),
        // As Lithoform Engine and Stifle.
        "Adric, Mathematical Genius" => s(
            &[
                "{2}{U}, {T}: Copy target activated or triggered ability you control. You may choose new targets for the copy.",
                "Ultimate Sacrifice — {1}{U}, Sacrifice Adric: Counter target activated or triggered ability.",
                "Doctor's companion",
            ],
            |d, _| {
                let any = Filter {
                    spells: false,
                    abilities: true,
                    ..SPELL
                };
                let yours = Filter {
                    controller: Controller::You,
                    ..any
                };
                activated(d, "{2}{U}", true, vec![yours], vec![Effect::CopyTargetAbilityYouControl(0)]);
                let n = activated(d, "{1}{U}", false, vec![any], vec![Effect::CounterSpellOrAbility(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Bristling Backwoods" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {R} or {G}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opponent], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
            },
        ),
        "Spawnbed Protector" => s(
            &["At the beginning of your end step, return up to one target Eldrazi creature card from your graveyard to your hand. Create two 1/1 colorless Eldrazi Scion creature tokens with \"Sacrifice this token: Add {C}.\""],
            |d, t| {
                let eldrazi = Filter {
                    subtype: Some("Eldrazi"),
                    ..graveyard_cards(true, Controller::You)
                };
                let scions = Effect::CreateToken {
                    who: Who::You,
                    def: t.eldrazi_scion,
                    n: 2,
                };
                d.triggers.push(Trigger {
                    when: When::EndStep { your_turn_only: true },
                    ability: up_to(vec![eldrazi], vec![Effect::Bounce(0), scions]),
                });
            },
        ),
        // As Skyclave Pick-Axe and Mask of Memory.
        "Vibranium Strike Gauntlets" => s(
            &[
                "When this Equipment enters, attach it to target creature you control.",
                "Equipped creature gets +3/+0 and has trample and \"Whenever this creature deals combat damage to a player, draw a card.\"",
                "Equip {3}",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs4.creature_has_triggers = true;
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 3, 0, Keywords::TRAMPLE);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
                equip(d, "{3}");
            },
        ),
        // Ward as Giant Ankheg's; suspend as Glimpse of Tomorrow's.
        "Star Whale" => s(
            &["Other creatures you control have ward {2}.", "Suspend 6—{1}{U}"],
            |d, _| {
                d.lp_pb.g9_others_ward = 2;
                let n = activated(d, "{1}{U}", false, vec![], vec![Effect::SuspendSource(6)]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Jamie McCrimmon" => s(
            &[
                "Whenever you cast a historic spell, Jamie McCrimmon gets +X/+X until end of turn, where X is that spell's mana value.",
                "Doctor's companion",
            ],
            |d, _| {
                let grow = Effect::PumpSelfByExtraMv(Keywords::NONE);
                on(d, When::LpPcYouCastHistoric, vec![], vec![grow]);
            },
        ),
        // The reveal as Raph & Mikey's.
        "Fireflux Squad" => s(
            &["Whenever this creature attacks, you may exile another target attacking creature you control. If you do, reveal cards from the top of your library until you reveal a creature card. Put that card onto the battlefield tapped and attacking and the rest on the bottom of your library in a random order."],
            |d, _| {
                let other = Filter {
                    other: true,
                    attacking: true,
                    ..YOUR_CREATURE
                };
                let reveal = Effect::GrowPc(GrowPcEffect::RevealUntilOntoBattlefield { creature: true });
                may(d, When::Attacks, vec![other], vec![Effect::Exile(0), reveal]);
            },
        ),
        "Itzquinth, Firstborn of Gishath" => s(
            &["When Itzquinth enters, you may pay {2}. When you do, target Dinosaur you control deals damage equal to its power to another target creature."],
            |d, _| {
                let two = ManaCost::parse("{2}").expect("cost");
                on(d, When::Enters, vec![], vec![Effect::MayPay(two), Effect::Reflexive(1)]);
                // "Another": paired targets are never the same object; the relation (2, both are
                // creatures) always holds between two creatures.
                let dinosaur = Filter {
                    subtype: Some("Dinosaur"),
                    lp_pd_pair: 0x12,
                    ..YOUR_CREATURE
                };
                let another = Filter {
                    lp_pd_pair: 0x02,
                    ..CREATURE
                };
                on(d, When::Never, vec![dinosaur, another], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        // The +1/+1 counters it has, or last had if it's gone (CreateTokensPerLastCounters).
        "Royal Talon Fighter Jet" => s(
            &[
                "This Vehicle enters with X +1/+1 counters on it.",
                "Whenever this Vehicle enters or attacks, create a number of 1/1 white Soldier creature tokens equal to the number of +1/+1 counters on it.",
                "Crew 2",
            ],
            |d, t| {
                d.enters_with_x_counters = true;
                let soldiers = vec![Effect::CreateTokensPerLastCounters { def: t.grown("soldier_1_1_white") }];
                on(d, When::Enters, vec![], soldiers.clone());
                on(d, When::Attacks, vec![], soldiers);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // Entwine as Goblin War Party's (w2_l1).
        "One Dozen Eyes" => s(
            &[
                "Choose one —",
                "• Create a 5/5 green Beast creature token.",
                "• Create five 1/1 green Insect creature tokens.",
                "Entwine {G}{G}{G}",
            ],
            |d, t| {
                let beast = Effect::CreateToken { who: Who::You, def: t.grown("beast_5_5_green"), n: 1 };
                let insects = Effect::CreateToken { who: Who::You, def: t.grown("insect_1_1_green"), n: 5 };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![beast]),
                        Ability::new(vec![], vec![insects]),
                        Ability::new(vec![], vec![beast, insects]), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{G}{G}{G}");
            },
        ),
        _ => None,
    }
}

pub const W3_D14_SCRIPTED: &[&str] = &[
    "Sinew Sliver",
    "Root Out",
    "Grixis Charm",
    "Sinister Sabotage",
    "Goblin Burrows",
    "Alchemist's Greeting",
    "Akiri, Line-Slinger",
    "Adric, Mathematical Genius",
    "Bristling Backwoods",
    "Spawnbed Protector",
    "Vibranium Strike Gauntlets",
    "Star Whale",
    "Jamie McCrimmon",
    "Fireflux Squad",
    "Itzquinth, Firstborn of Gishath",
    "Royal Talon Fighter Jet",
    "One Dozen Eyes",
];
