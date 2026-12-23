//! Cards push 3, Standard lane S6 (handoff/push3/std_s6.json). Tests: tests/w3_s6.rs.

use super::*;
use bolt_core::{G13Effect, LpPaEffect, LpPbEffect};

/// Prepare (game/prepare.rs): the spell half, cast as a copy while prepared.
fn prepare(d: &mut CardDef, name: &str, cost: &str, instant: bool, spell: Ability) {
    d.prepare.card = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant,
        spell,
    });
}

/// "Crew N".
fn crew(d: &mut CardDef, n: u8) {
    let i = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[i].crew = n;
}

/// "[Type] landcycling {cost}".
fn landcycling(d: &mut CardDef, cost: &str, what: SearchFor) {
    let i = activated(d, cost, false, vec![], vec![search(what, SearchTo::Hand)]);
    d.activated[i].from_hand_discard = true;
}

/// "Enchant creature".
fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

/// `n` `def` tokens for you.
fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines: &'static [&'static str], build: fn(&mut CardDef, &Tokens)| Some(Script { lines, build });
    match name {
        "Crystalline Entity" => s(&["When this creature enters, if you cast it, destroy all nonartifact creatures."], |d, _| {
            on_if(d, Condition::CastIt, vec![], vec![Effect::DestroyAllNonartifactCreatures]);
        }),
        "Blastoneuron" => s(
            &[
                "When this creature enters, exile target creature card with mana value 3 or less from your graveyard. Create a token that's a copy of it. That token gains haste. Sacrifice it at the beginning of the next end step.",
                "Whenever one or more cards leave your graveyard, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                let card = Filter { max_mana_value: Some(3), ..graveyard_cards(true, Controller::You) };
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
                let haste = Effect::LaneW4cBugs17(bolt_core::W4cBugs17Effect::CreatedGain(Keywords::HASTE));
                on(d, When::Enters, vec![card], vec![Effect::Exile(0), copy, haste, Effect::SacrificeCreatedAtEnd]);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)];
                on(d, When::CardsLeaveYourGraveyard, vec![], drain);
            },
        ),
        "The Naked Time" => s(
            &[
                "I — Search your library for a basic Mountain card, put it onto the battlefield tapped, then shuffle.",
                "II — Whenever a creature you control enters this turn, put a +1/+1 counter on it and it gains haste until end of turn.",
                "III — Sacrifice a land.",
            ],
            |d, _| {
                let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: true };
                chapter(d, 1, Ability::new(vec![], vec![search(mountain, SearchTo::Battlefield { tapped: true })]));
                let delayed = Effect::DelayedThisTurn { when: When::CreatureYouControlEntersThisTurn, trigger: 3 };
                chapter(d, 2, Ability::new(vec![], vec![delayed]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::SacrificeLands(1)]));
                // Trigger 3: put on the stack only by chapter II.
                let it = Filter { triggering: true, ..CREATURE };
                let grow = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::HASTE }];
                on(d, When::Never, vec![it], grow);
            },
        ),
        "Amok Time" => s(
            &[
                "I — Target creature you control fights up to one target creature an opponent controls.",
                "II — You gain 3 life.",
                "III — Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                let mut fight = Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
                fight.min_targets = Some(1);
                chapter(d, 1, fight);
                chapter(d, 2, Ability::new(vec![], vec![gain(3)]));
                chapter(d, 3, Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]));
            },
        ),
        "Dal R'El, Augment Orphan" => s(
            &["Landfall — Whenever a land you control enters, add {R} or {G}.", "{3}, Sacrifice a land: Draw a card."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::AddManaEither(Color::Red, Color::Green)]);
                let n = activated(d, "{3}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        "Free Borg Revolutionaries" => s(
            &["When this creature enters, creatures you control get +1/+1 until end of turn.", "Basic landcycling {2}"],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
                landcycling(d, "{2}", SearchFor::BasicLand);
            },
        ),
        "Vexing Drone" => s(&["When this creature enters, tap target creature an opponent controls."], |d, _| {
            on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Tap(0)]);
        }),
        "Interstellar Effigy" => s(
            &["When this creature enters, return target creature an opponent controls to its owner's hand."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Bounce(0)]),
        ),
        "Assault Drone" => s(&["Artifact creatures you control get +1/+0."], |d, _| {
            static_on(d, Scope::YourArtifactCreatures, false, Keywords::NONE);
            d.statics.last_mut().expect("just pushed").power = 1;
        }),
        "Captain's Tutelage" => s(
            &[
                "Enchant creature",
                "When this Aura enters, enchanted creature gains first strike until end of turn.",
                "Enchanted creature gets +2/+0.",
            ],
            |d, _| {
                enchant_creature(d);
                on(d, When::Enters, vec![], vec![Effect::GrantAttached(Keywords::FIRST_STRIKE)]);
                attached(d, false, 2, 0, Keywords::NONE);
            },
        ),
        "Savvy Profiteer" => s(&["{T}: Add {R}.", "{3}, {T}: Create a Treasure token."], |d, t| {
            d.mana = Some(ManaSource::of(&[Color::Red]));
            activated(d, "{3}", true, vec![], vec![make(t.treasure, 1)]);
        }),
        "Xenobotanist" => s(&["{T}: Add one mana of any color."], |d, _| d.mana = Some(ManaSource::of(&Color::ALL))),
        "Bajor" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {R} or {W}."], |d, _| gain_land(d, Color::Red, Color::White)),
        "Tarmogoyf" => s(
            &["Tarmogoyf's power is equal to the number of card types among cards in all graveyards and its toughness is equal to that number plus 1."],
            |d, _| {
                d.toughness = 1; // "*/1+*" (the loader reads "1+*" as 0)
                d.gr_pd.pt_card_types_in_graveyards = true; // game/gr_pd12.rs, Barrowgoyf's
            },
        ),
        "Kindred Judgment" => s(
            &["Choose a creature type. Destroy all creatures that aren't of the chosen type."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpPb(LpPbEffect::G13(G13Effect::KindredDominance))]),
        ),
        "Curse-Marred Demon" => s(
            &["When this creature enters, search your library for a card, put it into your hand, shuffle, then discard a card at random."],
            |d, _| {
                let e = vec![search(SearchFor::Any, SearchTo::Hand), Effect::DiscardAtRandom { who: Who::You, n: 1 }];
                on(d, When::Enters, vec![], e);
            },
        ),
        "Perfected Theory" => s(
            &[
                "Choose one —",
                "• Target creature has base power and toughness 1/1 until end of turn.",
                "• Target creature has base power and toughness 4/5 until end of turn.",
            ],
            |d, _| {
                let set = |power, toughness| Ability::new(vec![CREATURE], vec![Effect::BasePtEot { slot: 0, power, toughness }]);
                modes(d, vec![set(1, 1), set(4, 5)]);
            },
        ),
        "Fulminous Forte" => s(
            &[
                "Choose one —",
                "• Fulminous Forte deals 1 damage to each creature and planeswalker your opponents control.",
                "• Fulminous Forte deals 5 damage to target creature or planeswalker.",
            ],
            |d, _| {
                let sweep = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: true };
                let bolt = damage(5, Recipient::Target(0));
                modes(d, vec![Ability::new(vec![], vec![sweep]), Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![bolt])]);
            },
        ),
        "Saheeli, Consul of Oversight" => s(
            &["Whenever you scry or surveil, create a 1/1 colorless Thopter artifact creature token with flying. This ability triggers only once each turn."],
            |d, t| on(d, When::YouScryOrSurveil, vec![], vec![Effect::OnlyOnceEachTurn, make(t.thopter, 1)]),
        ),
        "Arni, Humble Scribe" => s(
            &["Whenever another nontoken creature you control enters, untap Arni.", "{T}: Draw a card, then discard a card."],
            |d, _| {
                on(d, When::AnotherNontokenCreatureYouControlEnters, vec![], vec![Effect::UntapSelf]);
                activated(d, "", true, vec![], vec![draw(1), discard(1)]);
            },
        ),
        "Yargle, Goliath of Otaria" => s(&[], |_, _| {}), // no rules text
        "Kiora of Fire and Ashes" => s(
            &[
                "When Kiora enters, create a 5/5 red Dragon creature token with flying.",
                "{8}: Create a 5/5 red Dragon creature token with flying.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.red_dragon_5, 1)]);
                activated(d, "{8}", false, vec![], vec![make(t.red_dragon_5, 1)]);
            },
        ),
        "Winter, Team Player" => s(
            &["Convoke", "Whenever you cast a noncreature spell, creatures you control get +1/+0 until end of turn."],
            |d, _| {
                d.mana_ext.convoke = true;
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 0 }]);
            },
        ),
        "Mabel, Valley Hero" => s(
            &["Whenever Mabel or another creature you control enters, put a +1/+1 counter on target creature that entered this turn."],
            |d, _| {
                let fresh = Filter { entered_this_turn: true, ..CREATURE };
                on(d, When::Enters, vec![fresh], vec![Effect::Counters { slot: 0, n: 1 }]);
                on(d, When::AnotherCreatureYouControlEnters, vec![fresh], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Predictive Preparations" => s(
            &["Put a +1/+1 counter on each of one or two target creatures.", "Flashback {3}{W}"],
            |d, _| {
                let counters = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                let mut a = Ability::new(vec![CREATURE; 2], counters);
                a.min_targets = Some(1);
                d.spell = Some(a);
                d.flashback = ManaCost::parse("{3}{W}");
            },
        ),
        "Mindseeker Oculus" => s(&["When this creature enters, empower Jace 4."], |d, t| {
            let jace = G13Effect::EmpowerJace { n: 4, def: t.grown("jace_empower") };
            on(d, When::Enters, vec![], vec![Effect::LaneLpPb(LpPbEffect::G13(jace))]);
        }),
        "Cast Away Doubt" => s(&["Draw two cards. Cast Away Doubt deals 2 damage to each player."], |d, _| {
            spell(d, vec![], vec![draw(2), damage(2, Recipient::EachPlayer)]);
        }),
        "Theoretical Necromancer" => s(
            &["{3}{B}, Exile this card from your graveyard: Return another target creature card from your graveyard to your hand."],
            |d, _| {
                let another = Filter { other: true, ..graveyard_cards(true, Controller::You) };
                let n = activated(d, "{3}{B}", false, vec![another], vec![Effect::Bounce(0)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Charge the Sanctum" => s(
            &[
                "Choose one —",
                "• Creatures you control get +2/+0 until end of turn.",
                "• Target creature gets +2/+0 and gains first strike until end of turn. Put a +1/+1 counter on it.",
            ],
            |d, _| {
                let one = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                    Effect::Counters { slot: 0, n: 1 },
                ];
                let all = Effect::PumpAll { who: Who::You, power: 2, toughness: 0 };
                modes(d, vec![Ability::new(vec![], vec![all]), Ability::new(vec![CREATURE], one)]);
            },
        ),
        "Gnashing of Teeth" => s(
            &[
                "Choose one —",
                "• Target creature gets -5/-5 until end of turn. If that creature would die this turn, exile it instead.",
                "• Creatures target player controls get -1/-1 until end of turn.",
            ],
            |d, _| {
                let one = vec![Effect::ExileIfDiesThisTurn(0), Effect::Pump { slot: 0, power: -5, toughness: -5 }];
                let all = Effect::PumpAll { who: Who::TargetPlayer(0), power: -1, toughness: -1 };
                modes(d, vec![Ability::new(vec![CREATURE], one), Ability::new(vec![Filter::PLAYER], vec![all])]);
            },
        ),
        "Gandalf, Spark Starter" => s(
            &["When Gandalf enters, he deals 3 damage divided as you choose among one, two, or three targets."],
            |d, _| {
                let mut a = Ability::new(vec![Filter::ANY; 3], vec![Effect::DividedDamage]);
                a.min_targets = Some(1);
                a.divide = 3;
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        "Dwarven Mattock" => s(
            &[
                "When this Equipment enters, attach it to target Dwarf you control.",
                "Equipped creature gets +2/+2 and has ward {1}.",
                "Equip {3}",
            ],
            |d, _| {
                let dwarf = Filter { subtype: Some("Dwarf"), ..YOUR_CREATURE };
                on(d, When::Enters, vec![dwarf], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 2, 2, Keywords::NONE);
                d.enchanted_ward = Some(ManaCost::parse("{1}").expect("cost"));
                equip(d, "{3}");
            },
        ),
        "Reverent Howl" => s(
            &[
                "Choose one —",
                "• Target player draws two cards and loses 2 life.",
                "• Target creature gets +2/+2 and gains lifelink until end of turn.",
            ],
            |d, _| {
                let who = Who::TargetPlayer(0);
                let pump = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::LIFELINK },
                ];
                let sign = vec![Effect::Draw { who, n: 2 }, Effect::LoseLife { who, n: 2 }];
                modes(d, vec![Ability::new(vec![Filter::PLAYER], sign), Ability::new(vec![CREATURE], pump)]);
            },
        ),
        "Pinecone Strike" => s(
            &[
                "Choose one or both —",
                "• Pinecone Strike deals 3 damage to target creature. If that creature would die this turn, exile it instead.",
                "• Destroy target artifact token.",
            ],
            |d, _| {
                let token = Filter { tokens_only: true, ..ARTIFACT };
                let burn = [Effect::ExileIfDiesThisTurn(0), damage(3, Recipient::Target(0))];
                let mut both = burn.to_vec();
                both.push(Effect::Destroy(1));
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], burn.to_vec()),
                        Ability::new(vec![token], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE, token], both),
                    ],
                );
            },
        ),
        "Mirkwood" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B} or {G}.",
                "{2}{B}{G}, {T}, Sacrifice this land: Put two +1/+1 counters on target Bear, Spider, or Wolf you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Green]));
                let beast = Filter { subtypes_any: &["Bear", "Spider", "Wolf"], ..YOUR_CREATURE };
                let n = activated(d, "{2}{B}{G}", true, vec![beast], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Super Villain Lockup" => s(
            &["When this enchantment enters, exile target tapped creature an opponent controls until this enchantment leaves the battlefield."],
            |d, _| {
                let tapped = Filter { tapped_only: true, ..OPP_CREATURE };
                on(d, When::Enters, vec![tapped], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Crossbones, Malicious Mercenary" => s(
            &["Whenever another Villain you control enters, put a +1/+1 counter on Crossbones. He deals 2 damage to each opponent. This ability triggers only once each turn."],
            |d, _| {
                let e = vec![Effect::OnlyOnceEachTurn, Effect::CountersSelf { n: 1 }, damage(2, Recipient::EachOpponent)];
                on(d, When::AnotherYouControlEntersWithSubtype("Villain"), vec![], e);
            },
        ),
        "Wakandan Drone Flock" => s(&["When this creature enters, scry 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Frozen in Ice" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature.",
                "Enchanted creature loses all abilities and can't become untapped.",
            ],
            |d, _| {
                enchant_creature(d);
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                attached(d, false, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just pushed").lose_abilities = true;
                d.enchanted_cant_become_untapped = true;
            },
        ),
        "Agents of HYDRA" => s(&["When this creature dies, create a 2/1 black Villain creature token with menace."], |d, t| {
            on(d, When::Dies, vec![], vec![make(t.grown("villain_2_1_black_menace"), 1)]);
        }),
        "Project Deathlok Soldier" => s(&["{2}{B}: Return this card from your graveyard to your hand."], |d, _| {
            let n = activated(d, "{2}{B}", false, vec![], vec![Effect::ReturnSelfToHand]);
            d.activated[n].from_graveyard = true;
        }),
        "Stark Industries Executive" => s(&["{2}, {T}: Create a Treasure token."], |d, t| {
            activated(d, "{2}", true, vec![], vec![make(t.treasure, 1)]);
        }),
        "Asgardian Citadel" => s(&[GAIN_LAND[0], GAIN_LAND[1], "{T}: Add {R} or {W}."], |d, _| {
            gain_land(d, Color::Red, Color::White);
        }),
        "Decorum Dissertation" => s(&["Target player draws two cards and loses 2 life.", "Paradigm"], |d, _| {
            let who = Who::TargetPlayer(0);
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who, n: 2 }, Effect::LoseLife { who, n: 2 }]);
            d.paradigm = true;
        }),
        "Skycoach Conductor // All Aboard" => s(&["This creature enters prepared."], |d, _| {
            let f = Filter { not_subtype: Some("Pilot"), ..YOUR_CREATURE };
            prepare(d, "All Aboard", "{U}", true, Ability::new(vec![f], vec![Effect::BlinkSlotToOwner(0)]));
            d.prepare.enters_prepared = true;
        }),
        "Maelstrom Artisan // Rocket Volley" => s(&["This creature enters prepared."], |d, _| {
            let f = Filter { players: false, creatures: false, planeswalkers: false, lands: true, nonbasic: true, ..Filter::ANY };
            prepare(d, "Rocket Volley", "{1}{R}", false, Ability::new(vec![f], vec![Effect::Destroy(0)]));
            d.prepare.enters_prepared = true;
        }),
        "Foolish Fate" => s(
            &[
                "Destroy target creature.",
                "Infusion — If you gained life this turn, that creature's controller loses 3 life.",
            ],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::ControllerOf(0), n: 3 };
                let mut a = Ability::new(vec![CREATURE], vec![Effect::Destroy(0), Effect::StopUnlessCondition, lose]);
                a.condition = Some(Condition::YouGainedLifeThisTurn);
                d.spell = Some(a);
            },
        ),
        "Blazing Firesinger // Seething Song" => s(&["This creature enters prepared."], |d, _| {
            let mana = Effect::AddMana { color: Color::Red, n: 5 };
            prepare(d, "Seething Song", "{2}{R}", true, Ability::new(vec![], vec![mana]));
            d.prepare.enters_prepared = true;
        }),
        "Pestbrood Sloth" => s(
            &["When this creature dies, create two 1/1 black and green Pest creature tokens with \"Whenever this token attacks, you gain 1 life.\""],
            |d, t| on(d, When::Dies, vec![], vec![make(t.grown("pest_bg_attack_life"), 2)]),
        ),
        "Cuboid Colony" => s(&["Increment"], |d, _| on(d, When::YouCast, vec![], vec![Effect::IncrementSelf])),
        "Tam, Observant Sequencer // Deep Sight" => s(
            &["Landfall — Whenever a land you control enters, Tam becomes prepared."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
                prepare(d, "Deep Sight", "{G}{U}", false, Ability::new(vec![], vec![draw(1), gain(1)]));
            },
        ),
        "Dig Site Inventory" => s(
            &[
                "Put a +1/+1 counter on target creature you control. It gains vigilance until end of turn.",
                "Flashback {W}",
            ],
            |d, _| {
                let e = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE }];
                spell(d, vec![YOUR_CREATURE], e);
                d.flashback = ManaCost::parse("{W}");
            },
        ),
        "Shattered Acolyte" => s(&["{1}, Sacrifice this creature: Destroy target artifact or enchantment."], |d, _| {
            let n = activated(d, "{1}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Masterful Flourish" => s(
            &["Target creature you control gets +1/+0 and gains indestructible until end of turn."],
            |d, _| {
                let e = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE },
                ];
                spell(d, vec![YOUR_CREATURE], e);
            },
        ),
        "Goblin Glasswright // Craft with Pride" => s(&["This creature enters prepared."], |d, t| {
            prepare(d, "Craft with Pride", "{R}", false, Ability::new(vec![], vec![make(t.treasure, 1)]));
            d.prepare.enters_prepared = true;
        }),
        "Zealous Lorecaster" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Shopkeeper's Bane" => s(&["Whenever this creature attacks, you gain 2 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![gain(2)]);
        }),
        "Cool but Rude" => s(
            &[
                "Whenever you attack, you may discard a card. If you do, draw a card.",
                "{1}{R}: Level 2",
                "Whenever you discard a card, this Class deals 2 damage to each opponent.",
                "{1}{R}: Level 3",
                "When this Class becomes level 3, search your library for a card, put it into your hand, shuffle, then discard a card at random.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::MayDiscardToDraw]);
                for level in [2, 3] {
                    let n = activated(d, "{1}{R}", false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                let burn = vec![damage(2, Recipient::EachOpponent)];
                conditional(d, When::YouDiscard, Condition::ClassLevelAtLeast(2), vec![], burn);
                let tutor = vec![search(SearchFor::Any, SearchTo::Hand), Effect::DiscardAtRandom { who: Who::You, n: 1 }];
                on(d, When::ClassBecomesLevel(3), vec![], tutor);
            },
        ),
        "Raph & Leo, Sibling Rivals" => s(
            &["Whenever Raph & Leo attack, if it's the first combat phase of the turn, untap one or two target attacking creatures. After this phase, there is an additional combat phase."],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let e = vec![Effect::UntapTarget(0), Effect::UntapTarget(1), Effect::AdditionalCombatAfterThisPhase];
                let mut a = Ability::new(vec![attacker; 2], e);
                a.min_targets = Some(1);
                a.condition = Some(Condition::FirstCombatOfTurn);
                d.triggers.push(Trigger { when: When::Attacks, ability: a });
            },
        ),
        "Dimensional Exile" => s(
            &[
                "Enchant basic land you control",
                "When this Aura enters, exile target creature an opponent controls until this Aura leaves the battlefield.",
            ],
            |d, _| {
                d.aura = true;
                let land = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    basic_only: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Bespoke Bō" => s(
            &[
                "When this Equipment enters, return up to one other target nonland permanent to its owner's hand.",
                "Equipped creature gets +2/+1 and has vigilance.",
                "Equip {3}",
            ],
            |d, _| {
                let other = Filter { controller: Controller::Any, other: true, ..OPP_NONLAND };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
                attached(d, false, 2, 1, Keywords::VIGILANCE);
                equip(d, "{3}");
            },
        ),
        "Dream Beavers" => s(
            &["When this creature enters, each opponent loses 1 life and you gain 1 life. Scry 1."],
            |d, _| {
                let e = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1), Effect::Scry { n: 1 }];
                on(d, When::Enters, vec![], e);
            },
        ),
        "Turtle Blimp" => s(&["When this Vehicle enters, create a 2/2 red Mutant creature token.", "Crew 2"], |d, t| {
            on(d, When::Enters, vec![], vec![make(t.grown("mutant"), 1)]);
            crew(d, 2);
        }),
        "Stockman, Mad Fly-entist" => s(
            &["When Stockman enters, draw a card, then discard a card.", "Islandcycling {2}"],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
                landcycling(d, "{2}", SearchFor::LandTypes { types: land_types(&["Island"]), basic: false });
            },
        ),
        "Shredder's Revenge" => s(
            &[
                "Choose one —",
                "• Target player discards two cards.",
                "• Target player draws two cards and loses 2 life.",
            ],
            |d, _| {
                let who = Who::TargetPlayer(0);
                let sign = vec![Effect::Draw { who, n: 2 }, Effect::LoseLife { who, n: 2 }];
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter::PLAYER], vec![Effect::Discard { who, n: 2 }]),
                        Ability::new(vec![Filter::PLAYER], sign),
                    ],
                );
            },
        ),
        "Mutant Town Musicians" => s(
            &["Alliance — Whenever another creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]),
        ),
        "Foot Elite" => s(
            &["Whenever this creature attacks, another target creature you control gets +1/+0 and gains indestructible until end of turn."],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let e = vec![
                    Effect::Pump { slot: 0, power: 1, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE },
                ];
                on(d, When::Attacks, vec![another], e);
            },
        ),
        "Encumbered Reejerey" => s(
            &[
                "This creature enters with three -1/-1 counters on it.",
                "Whenever this creature becomes tapped while it has a -1/-1 counter on it, remove a -1/-1 counter from it.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 3;
                on(d, When::BecomesTapped, vec![], vec![Effect::LaneLpPa(LpPaEffect::RemoveMinusCounterSelf)]);
            },
        ),
        "Spatial Anomaly" => s(
            &[
                "{T}: Add {C}.",
                "{4}{R}, {T}, Sacrifice this land: It deals 2 damage to target creature. Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let planet = Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 };
                let n = activated(d, "{4}{R}", true, vec![CREATURE], vec![damage(2, Recipient::Target(0)), planet]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Craftwork Crusher" => s(
            &[
                "When this creature enters, choose two —",
                "• This creature deals 4 damage to target creature or planeswalker.",
                "• Create a 2/2 colorless Wizard Soldier creature token named Cadet.",
                "• Draw a card.",
            ],
            |d, t| {
                // Each pair of modes is one mode, done in printed order; with nothing to target,
                // only the last pair can be chosen (CR 700.2b).
                let hit = || damage(4, Recipient::Target(0));
                let cadet = t.grown("cadet");
                let mut a = Ability::new(vec![], vec![]);
                a.modes = vec![
                    Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![hit(), make(cadet, 1)]),
                    Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![hit(), draw(1)]),
                    Ability::new(vec![], vec![make(cadet, 1), draw(1)]),
                ];
                d.triggers.push(Trigger { when: When::Enters, ability: a });
            },
        ),
        "Heartstring Puller" => s(
            &["When this creature enters, create a 2/2 colorless Wizard Soldier creature token named Cadet."],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("cadet"), 1)]);
            },
        ),
        "Long Lake Nuisance" => s(&["When this creature enters, recruit."], |d, t| {
            let recruit = bolt_core::GrowPdEffect::Recruit { def: t.grown("human_soldier_1_1_white") };
            on(d, When::Enters, vec![], vec![Effect::GrowPd(recruit)]);
        }),
        "S.H.I.E.L.D. Helicarrier" => s(
            &["When this Vehicle enters, create two 1/1 white Soldier creature tokens.", "Crew 6"],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("soldier_1_1_white"), 2)]);
                crew(d, 6);
            },
        ),
        "Slithering Cryptid" => s(&["When this creature enters, create a Mutagen token."], |d, t| {
            on(d, When::Enters, vec![], vec![make(t.grown("mutagen"), 1)]);
        }),
        "Moon Girl and Devil Dinosaur" => s(
            &[
                "Whenever you draw your second card each turn, until end of turn, Moon Girl and Devil Dinosaur's base power and toughness become 6/6 and they gain trample.",
                "Whenever an artifact you control enters, draw a card. This ability triggers only once each turn.",
            ],
            |d, _| {
                // Already a Dinosaur, so the added subtype changes nothing.
                let big = Effect::BecomeCreatureUntilEot { power: 6, toughness: 6, subtype: "Dinosaur", keywords: Keywords::TRAMPLE };
                on(d, When::YouDrawSecond, vec![], vec![big]);
                on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]);
            },
        ),
        "Moment of Reckoning" => s(
            &[
                "Choose up to four. You may choose the same mode more than once.",
                "• Destroy target nonland permanent.",
                "• Return target nonland permanent card from your graveyard to the battlefield.",
            ],
            |d, _| {
                // Every multiset of modes is one mode (as Season of the Burrow's), the empty one
                // last. Neighbouring slots alternate `other` (a no-op for a sorcery's targets), so a
                // mode chosen twice may name the same object (`Game::same_word_slots`).
                let nonland = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    nonland_permanents: true,
                    ..Filter::ANY
                };
                let card = Filter { permanent_cards: true, nonland_cards: true, ..graveyard_cards(false, Controller::You) };
                let mut sets = Vec::new();
                for total in [4u8, 3, 2, 1, 0] {
                    for destroys in (0..=total).rev() {
                        let mut targets = Vec::new();
                        let mut effects = Vec::new();
                        for slot in 0..total {
                            let kills = slot < destroys;
                            targets.push(Filter { other: slot % 2 == 1, ..if kills { nonland } else { card } });
                            effects.push(if kills { Effect::Destroy(slot) } else { Effect::Reanimate(slot) });
                        }
                        sets.push(Ability::new(targets, effects));
                    }
                }
                modes(d, sets);
            },
        ),
        _ => None,
    }
}

/// The cards this file scripts (one script per card: see `scripts::SCRIPT_FILES`).
pub const W3_S6_SCRIPTED: &[&str] = &[
    "Crystalline Entity",
    "Blastoneuron",
    "The Naked Time",
    "Amok Time",
    "Dal R'El, Augment Orphan",
    "Free Borg Revolutionaries",
    "Vexing Drone",
    "Interstellar Effigy",
    "Assault Drone",
    "Captain's Tutelage",
    "Savvy Profiteer",
    "Xenobotanist",
    "Bajor",
    "Tarmogoyf",
    "Kindred Judgment",
    "Curse-Marred Demon",
    "Perfected Theory",
    "Fulminous Forte",
    "Saheeli, Consul of Oversight",
    "Arni, Humble Scribe",
    "Yargle, Goliath of Otaria",
    "Kiora of Fire and Ashes",
    "Winter, Team Player",
    "Mabel, Valley Hero",
    "Predictive Preparations",
    "Mindseeker Oculus",
    "Cast Away Doubt",
    "Theoretical Necromancer",
    "Charge the Sanctum",
    "Gnashing of Teeth",
    "Gandalf, Spark Starter",
    "Dwarven Mattock",
    "Reverent Howl",
    "Pinecone Strike",
    "Mirkwood",
    "Super Villain Lockup",
    "Crossbones, Malicious Mercenary",
    "Wakandan Drone Flock",
    "Frozen in Ice",
    "Agents of HYDRA",
    "Project Deathlok Soldier",
    "Stark Industries Executive",
    "Asgardian Citadel",
    "Decorum Dissertation",
    "Skycoach Conductor // All Aboard",
    "Maelstrom Artisan // Rocket Volley",
    "Foolish Fate",
    "Blazing Firesinger // Seething Song",
    "Pestbrood Sloth",
    "Cuboid Colony",
    "Tam, Observant Sequencer // Deep Sight",
    "Dig Site Inventory",
    "Shattered Acolyte",
    "Masterful Flourish",
    "Goblin Glasswright // Craft with Pride",
    "Zealous Lorecaster",
    "Shopkeeper's Bane",
    "Cool but Rude",
    "Raph & Leo, Sibling Rivals",
    "Dimensional Exile",
    "Bespoke Bō",
    "Dream Beavers",
    "Turtle Blimp",
    "Stockman, Mad Fly-entist",
    "Shredder's Revenge",
    "Mutant Town Musicians",
    "Foot Elite",
    "Encumbered Reejerey",
    "Spatial Anomaly",
    "Craftwork Crusher",
    "Heartstring Puller",
    "Long Lake Nuisance",
    "S.H.I.E.L.D. Helicarrier",
    "Slithering Cryptid",
    "Moon Girl and Devil Dinosaur",
    "Moment of Reckoning",
];
