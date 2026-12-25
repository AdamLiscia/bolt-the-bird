//! Cards push 5, lane AG: the next most-used Commander cards (pool round 7), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ag.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassKind::Creature;
use bolt_core::W4cMassNum::N;
use bolt_core::W4cMassTest::{NotSource, OneOf};
use bolt_core::W4cMassWho::{Everyone, Opponents};
use bolt_core::{W4cMassTest, W4cMassWho};

/// "Target player or planeswalker".
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};

const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn all(who: W4cMassWho, tests: &'static [W4cMassTest], acts: &'static [Act]) -> Effect {
    Effect::LaneW4cMass(bolt_core::W4cMassEffect::All { who, tests, acts })
}

const CREATURES: W4cMassTest = OneOf(&[Creature]);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Ancient Grudge" => s(&["Destroy target artifact.", "Flashback {G}"], |d, _| {
            d.flashback = ManaCost::parse("{G}");
            spell(d, vec![ARTIFACT], vec![Effect::Destroy(0)]);
        }),
        "Magma Jet" => s(&["Magma Jet deals 2 damage to any target. Scry 2."], |d, _| {
            spell(
                d,
                vec![Filter::ANY],
                vec![damage(2, Recipient::Target(0)), Effect::Scry { n: 2 }],
            );
        }),
        "Siege Rhino" => s(
            &["When this creature enters, each opponent loses 3 life and you gain 3 life."],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 3 }, gain(3)];
                on(d, When::Enters, vec![], drain);
            },
        ),
        "Potion of Healing" => s(
            &[
                "When this artifact enters, draw a card.",
                "{W}, {T}, Sacrifice this artifact: You gain 3 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let n = activated(d, "{W}", true, vec![], vec![gain(3)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Natural End" => s(&["Destroy target artifact or enchantment. You gain 3 life."], |d, _| {
            spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0), gain(3)]);
        }),
        "Massive Might" => s(&["Target creature gets +2/+2 and gains trample until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 2), grant(0, Keywords::TRAMPLE)]);
        }),
        "Flamewave Invoker" => s(
            &["{7}{R}: This creature deals 5 damage to target player or planeswalker."],
            |d, _| {
                activated(d, "{7}{R}", false, vec![PLAYER_OR_PLANESWALKER], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Corpse Hauler" => s(
            &["{2}{B}, Sacrifice this creature: Return target creature card from your graveyard to your hand."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "{2}{B}", false, vec![card], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Vulshok Battlegear" => s(&["Equipped creature gets +3/+3.", "Equip {3}"], |d, _| {
            attached(d, false, 3, 3, Keywords::NONE);
            equip(d, "{3}");
        }),
        "Mana Prism" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color."], |d, _| {
            colorless(d);
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
        }),
        // As Arjun, the Shifting Flame.
        "Mindmoil" => s(
            &["Whenever you cast a spell, put the cards in your hand on the bottom of your library in any order, then draw that many cards."],
            |d, _| on(d, When::YouCast, vec![], vec![Effect::HandToBottomDrawThatMany(Who::You)]),
        ),
        // As Broodhatch Nantuko: "you may" as MayContinue, "that many" the damage dealt.
        "Saber Ants" => s(
            &["Whenever this creature is dealt damage, you may create that many 1/1 green Insect creature tokens."],
            |d, t| {
                let insects = Effect::CreateTokensAmount { def: t.grown("insect_1_1_green") };
                on(d, When::DealtDamage, vec![], vec![Effect::MayContinue, insects]);
            },
        ),
        // "Reveal" isn't modelled (as Environmental Scientist).
        "Farfinder" => s(
            &["When this creature enters, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
        ),
        "March of the Returned" => s(&["Return up to two target creature cards from your graveyard to your hand."], |d, _| {
            let card = graveyard_cards(true, Controller::You);
            d.spell = Some(up_to(vec![card; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]));
        }),
        "Knight of Dusk's Shadow" => s(
            &["Your opponents can't gain life.", "{1}{B}: This creature gets +1/+1 until end of turn."],
            |d, _| {
                d.opponents_cant_gain_life = true;
                activated(d, "{1}{B}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Inescapable Blaze" => s(
            &["This spell can't be countered.", "Inescapable Blaze deals 6 damage to any target."],
            |d, _| {
                d.uncounterable = true;
                spell(d, vec![Filter::ANY], vec![damage(6, Recipient::Target(0))]);
            },
        ),
        "Howling Banshee" => s(&["When this creature enters, each player loses 3 life."], |d, _| {
            let lose = |who| Effect::LoseLife { who, n: 3 };
            on(d, When::Enters, vec![], vec![lose(Who::You), lose(Who::EachOpponent)]);
        }),
        // "Target opponent or planeswalker" as two modes, as Scuttling Doom Engine.
        "Cinder Hellion" => s(
            &["When this creature enters, it deals 2 damage to target opponent or planeswalker."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let walker = Filter { players: false, creatures: false, ..Filter::ANY };
                let two = |f| Ability::new(vec![f], vec![damage(2, Recipient::Target(0))]);
                on_modal(d, When::Enters, None, vec![two(opponent), two(walker)]);
            },
        ),

        "Wee Dragonauts" => s(
            &["Whenever you cast an instant or sorcery spell, this creature gets +2/+0 until end of turn."],
            |d, _| on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::PumpSelf { power: 2, toughness: 0 }]),
        ),
        "Kill Shot" => s(&["Destroy target attacking creature."], |d, _| {
            let attacker = Filter { attacking: true, ..CREATURE };
            spell(d, vec![attacker], vec![Effect::Destroy(0)]);
        }),
        "Voyage's End" => s(&["Return target creature to its owner's hand. Scry 1."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0), Effect::Scry { n: 1 }]);
        }),
        // As Raging Swordtooth (w4_c_mass).
        "Chaos Maw" => s(&["When this creature enters, it deals 3 damage to each other creature."], |d, _| {
            on(d, When::Enters, vec![], vec![all(Everyone, &[CREATURES, NotSource], &[Act::Damage(N(3))])]);
        }),
        "Panicked Altisaur" => s(&["{T}: This creature deals 2 damage to each opponent."], |d, _| {
            activated(d, "", true, vec![], vec![damage(2, Recipient::EachOpponent)]);
        }),
        "Onyx Goblet" => s(&["{T}: Target player loses 1 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 };
            activated(d, "", true, vec![Filter::PLAYER], vec![lose]);
        }),
        "Thallid Soothsayer" => s(&["{2}, Sacrifice a creature: Draw a card."], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Elturgard Ranger" => s(&["When this creature enters, create a 2/2 green Wolf creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.wolf_green, 1)]);
        }),
        // As Enigma Sphinx's put-third-from-top, activated from the graveyard.
        "Bookwurm" => s(
            &[
                "When this creature enters, you gain 3 life and draw a card.",
                "{2}{G}: Put this card from your graveyard into your library third from the top.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![gain(3), draw(1)]);
                let n = activated(d, "{2}{G}", false, vec![], vec![Effect::SourceThirdFromTop]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Boros Elite" => s(
            &["Battalion — Whenever this creature and at least two other creatures attack, this creature gets +2/+2 until end of turn."],
            |d, _| on(d, When::W3cFBattalion, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]),
        ),
        "White Dragon" => s(
            &["Cold Breath — When this creature enters, tap target creature an opponent controls. That creature doesn't untap during its controller's next untap step."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapFreeze(0)]),
        ),
        "Windbrisk Raptor" => s(&["Attacking creatures you control have lifelink."], |d, _| {
            static_on(d, Scope::YourAttackingCreatures, false, Keywords::LIFELINK)
        }),
        // Its power as Esgaroth Garrison's.
        "Ironroot Warlord" => s(
            &[
                "Ironroot Warlord's power is equal to the number of creatures you control.",
                "{3}{G}{W}: Create a 1/1 white Soldier creature token.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.scale) = (1, Some(Scale::PerCreatureYouControl));
                activated(d, "{3}{G}{W}", false, vec![], vec![token(t.grown("soldier_1_1_white"), 1)]);
            },
        ),
        // "This creature or another Ally you control": it is an Ally itself (as Lantern Scout).
        "Ondu Champion" => s(
            &["Rally — Whenever this creature or another Ally you control enters, creatures you control gain trample until end of turn."],
            |d, _| {
                let trample = Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE };
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![trample]);
            },
        ),
        "Moonveil Dragon" => s(&["{R}: Each creature you control gets +1/+0 until end of turn."], |d, _| {
            activated(d, "{R}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
        }),
        "Steadfast Unicorn" => s(
            &["{3}{W}: Creatures you control get +1/+1 and gain vigilance until end of turn. Activate only during your turn."],
            |d, _| {
                let fx = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::VIGILANCE },
                ];
                let n = activated(d, "{3}{W}", false, vec![], fx);
                d.activated[n].your_turn_only = true;
            },
        ),
        // "It must survive the damage": the counters go on only while it's on the battlefield.
        "Siegehorn Ceratops" => s(
            &["Enrage — Whenever this creature is dealt damage, put two +1/+1 counters on it."],
            |d, _| on(d, When::DealtDamage, vec![], vec![Effect::CountersSelf { n: 2 }]),
        ),
        // As Yuffie's.
        "Ninja of the New Moon" => s(&["Ninjutsu {3}{B}"], |d, _| {
            let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
            let n = activated(d, "{3}{B}", false, vec![], vec![ninja]);
            d.activated[n].lpcl_ninjutsu = true;
        }),
        "Devils' Playground" => s(
            &["Create four 1/1 red Devil creature tokens. They have \"When this token dies, it deals 1 damage to any target.\""],
            |d, t| spell(d, vec![], vec![token(t.grown("devil_1_1_red_dies_damage"), 4)]),
        ),
        "Glitterfang" => s(&["At the beginning of the end step, return this creature to its owner's hand."], |d, _| {
            on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::BounceSelf]);
        }),

        "Leering Emblem" => s(
            &["Whenever you cast a spell, equipped creature gets +2/+2 until end of turn.", "Equip {2}"],
            |d, _| {
                on(d, When::YouCast, vec![], vec![Effect::PumpAttached { power: 2, toughness: 2 }]);
                equip(d, "{2}");
            },
        ),
        "Drake Umbra" => s(
            &["Enchant creature", "Enchanted creature gets +3/+3 and has flying.", "Umbra armor"],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 3, 3, Keywords::FLYING);
                d.umbra_armor = true;
            },
        ),
        // A noncreature artifact has no power or toughness to change, so the bonus is the same.
        "Akki War Paint" => s(
            &["Enchant artifact or creature", "As long as enchanted permanent is a creature, it gets +2/+1."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![ARTIFACT_OR_CREATURE], vec![]));
                attached(d, false, 2, 1, Keywords::NONE);
            },
        ),
        // As Norn's Inquisitor's incubate; the enchantment itself is never a Phyrexian creature.
        "Sculpted Perfection" => s(
            &["When this enchantment enters, incubate 2.", "Phyrexians you control get +1/+1."],
            |d, t| {
                let incubate = Effect::LaneLpPa(bolt_core::LpPaEffect::IncubateN { def: t.incubator, n: 2 });
                on(d, When::Enters, vec![], vec![incubate]);
                lord(d, "Phyrexian");
            },
        ),
        "Disruptive Student" => s(&["{T}: Counter target spell unless its controller pays {1}."], |d, _| {
            activated(d, "", true, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
        }),
        "Careening Mine Cart" => s(
            &["Whenever this Vehicle attacks, create a Treasure token.", "Crew 1"],
            |d, t| {
                on(d, When::Attacks, vec![], vec![token(t.treasure, 1)]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        // Afflict 2 as Neheb, the Eternal's afflict 3.
        "Eternal of Harsh Truths" => s(
            &["Afflict 2", "Whenever this creature attacks and isn't blocked, draw a card."],
            |d, _| {
                on(d, When::BecomesBlocked, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 2 }]);
                on(d, When::AttacksAndIsntBlocked, vec![], vec![draw(1)]);
            },
        ),
        "Turntimber Grove" => s(
            &[
                "This land enters tapped.",
                "When this land enters, target creature gets +1/+1 until end of turn.",
                "{T}: Add {G}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                on(d, When::Enters, vec![CREATURE], vec![pump(0, 1, 1)]);
            },
        ),
        "Overwhelmed Apprentice" => s(
            &["When this creature enters, each opponent mills two cards. Then you scry 2."],
            |d, _| {
                let mill = Effect::Mill { who: Who::EachOpponent, n: 2 };
                on(d, When::Enters, vec![], vec![mill, Effect::Scry { n: 2 }]);
            },
        ),
        // "One or more enchantments enter ... only once each turn": one trigger per enchantment, the
        // first each turn the only one that does anything (as Ingenious Smith's artifact half).
        "Elvish Archivist" => s(
            &[
                "Whenever one or more artifacts you control enter, put two +1/+1 counters on this creature. This ability triggers only once each turn.",
                "Whenever one or more enchantments you control enter, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                on(d, When::OneOrMoreArtifactsYouControlEnter, vec![], vec![Effect::OnlyOnceEachTurn, Effect::CountersSelf { n: 2 }]);
                on(d, When::EnchantmentYouControlEnters, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]);
            },
        ),
        // Pack tactics as Battle Cry Goblin's.
        "Hobgoblin Captain" => s(
            &["Pack tactics — Whenever this creature attacks, if you attacked with creatures with total power 6 or greater this combat, this creature gains first strike until end of turn."],
            |d, _| {
                let pack = Condition::W4cP910(bolt_core::W4cP910Condition::AttackedWithTotalPowerAtLeast(6));
                conditional(d, When::Attacks, pack, vec![], vec![Effect::GrantSelf { keywords: Keywords::FIRST_STRIKE }]);
            },
        ),
        // "This creature or another creature you control dies", as Vengeful Bloodwitch.
        "Odric's Outrider" => s(
            &["Whenever this creature or another creature you control dies, put a +1/+1 counter on target creature you control."],
            |d, _| on(d, When::CreatureYouControlDies, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        // The two targets can't be the same creature: one is yours, the other isn't.
        "Reckless Rage" => s(
            &["Reckless Rage deals 4 damage to target creature you don't control and 2 damage to target creature you control."],
            |d, _| {
                let hits = vec![damage(4, Recipient::Target(0)), damage(2, Recipient::Target(1))];
                spell(d, vec![OPP_CREATURE, YOUR_CREATURE], hits);
            },
        ),
        "Goblin Lore" => s(&["Draw four cards, then discard three cards at random."], |d, _| {
            spell(d, vec![], vec![draw(4), Effect::DiscardAtRandom { who: Who::You, n: 3 }]);
        }),
        _ => None,
    }
}

pub const W5_AG_SCRIPTED: &[&str] = &[
    "Ancient Grudge",
    "Magma Jet",
    "Siege Rhino",
    "Potion of Healing",
    "Natural End",
    "Massive Might",
    "Flamewave Invoker",
    "Corpse Hauler",
    "Vulshok Battlegear",
    "Mana Prism",
    "Mindmoil",
    "Saber Ants",
    "Farfinder",
    "March of the Returned",
    "Knight of Dusk's Shadow",
    "Inescapable Blaze",
    "Howling Banshee",
    "Cinder Hellion",
    "Wee Dragonauts",
    "Kill Shot",
    "Voyage's End",
    "Chaos Maw",
    "Panicked Altisaur",
    "Onyx Goblet",
    "Thallid Soothsayer",
    "Elturgard Ranger",
    "Bookwurm",
    "Boros Elite",
    "White Dragon",
    "Windbrisk Raptor",
    "Ironroot Warlord",
    "Ondu Champion",
    "Moonveil Dragon",
    "Steadfast Unicorn",
    "Siegehorn Ceratops",
    "Ninja of the New Moon",
    "Devils' Playground",
    "Glitterfang",
    "Leering Emblem",
    "Drake Umbra",
    "Akki War Paint",
    "Sculpted Perfection",
    "Disruptive Student",
    "Careening Mine Cart",
    "Eternal of Harsh Truths",
    "Turntimber Grove",
    "Overwhelmed Apprentice",
    "Elvish Archivist",
    "Hobgoblin Captain",
    "Odric's Outrider",
    "Reckless Rage",
    "Goblin Lore",
];
