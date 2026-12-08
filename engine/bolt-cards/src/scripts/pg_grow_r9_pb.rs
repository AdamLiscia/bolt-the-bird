//! pool-grow round 9 (pb, all of grow_rounds.json[8].out_of_pool): cards grown into the CMD pool past
//! its tokens (assets/CMD_oracle_ext.json). Engine pieces in game/grow9.rs (`G9Effect`, `G9Hook`);
//! tests in tests/pg_grow_r9_pb.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::{G9Effect, G9Hook, LpPbEffect};

fn g9(e: G9Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G9(e))
}

/// A `When::Never` trigger that game/grow9.rs puts on the stack on `hook`.
fn hooked(d: &mut CardDef, hook: G9Hook, targets: Vec<Filter>, effects: Vec<Effect>, optional: bool) {
    let n = d.triggers.len();
    let ability = Ability::new(targets, effects);
    d.triggers.push(Trigger {
        when: When::Never,
        ability: if optional { ability.optional() } else { ability },
    });
    d.lp_pb.g9_hook = Some((hook, n));
}

/// Station (CR 702.184): tap another creature you control, its power in charge counters, only as
/// a sorcery (Hearthhull's), and an artifact creature at `at`+.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

const OTHER_ARTIFACT: Filter = Filter {
    other: true,
    ..ARTIFACT
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Alibou, Ancient Witness" => s(
            &[
                "Other artifact creatures you control have haste.",
                "Whenever one or more artifact creatures you control attack, Alibou deals X damage to any target and you scry X, where X is the number of tapped artifacts you control.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::HASTE);
                hooked(d, G9Hook::ArtifactCreaturesAttack, vec![Filter::ANY], vec![g9(G9Effect::AlibouDamageScry(0))], false);
            },
        ),
        "Archetype of Aggression" => s(
            &[
                "Creatures you control have trample.",
                "Creatures your opponents control lose trample and can't have or gain trample.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::TRAMPLE);
                d.lp_pb.g9_opp_lose = Keywords::TRAMPLE; // `Game::g9_keywords`
            },
        ),
        "Archetype of Endurance" => s(
            &[
                "Creatures you control have hexproof.",
                "Creatures your opponents control lose hexproof and can't have or gain hexproof.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HEXPROOF);
                d.lp_pb.g9_opp_lose = Keywords::HEXPROOF;
            },
        ),
        "Augur of Autumn" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may play lands from the top of your library.",
                "Coven — As long as you control three or more creatures with different powers, you may cast creature spells from the top of your library.",
            ],
            |d, _| {
                d.lands_from_top = true; // looking at the top card is information only
                d.lp_pb.g9_coven_top_creatures = true; // `Game::g9_coven`
            },
        ),
        "Cactusfolk Sureshot" => s(
            &[
                "Ward {2}",
                "At the beginning of combat on your turn, other creatures you control with power 4 or greater gain trample and haste until end of turn.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let grant = g9(G9Effect::GrantOthersPowerAtLeast(4, Keywords::TRAMPLE.with(Keywords::HASTE)));
                on(d, When::BeginCombatYourTurn, vec![], vec![grant]);
            },
        ),
        "Craterclaw Colossus" => s(
            &["When this creature enters, creatures you control gain trample and get +X/+0 until end of turn, where X is the number of artifacts you control."],
            |d, _| on(d, When::Enters, vec![], vec![g9(G9Effect::PumpYoursPerArtifactGrant(Keywords::TRAMPLE))]),
        ),
        "Dispatch" => s(
            &["Tap target creature.", "Metalcraft — If you control three or more artifacts, exile that creature."],
            |d, _| {
                let mut a = Ability::new(vec![CREATURE], vec![Effect::Tap(0), Effect::StopUnlessCondition, Effect::Exile(0)]);
                a.condition = Some(Condition::ControlArtifactsAtLeast(3));
                d.spell = Some(a);
            },
        ),
        "Domri Rade" => s(
            &[
                "+1: Look at the top card of your library. If it's a creature card, you may reveal it and put it into your hand.",
                "−2: Target creature you control fights another target creature.",
                "−7: You get an emblem with \"Creatures you control have double strike, trample, hexproof, and haste.\"",
            ],
            |d, _| {
                // "you may": the player's choice (`Decision::May`), asked only for a creature card.
                let top = vec![g9(G9Effect::StopUnlessTopCreature), Effect::MayContinue, g9(G9Effect::TopToHand)];
                loyalty(d, 1, Ability::new(vec![], top));
                let other = Filter { other: true, ..CREATURE };
                loyalty(d, -2, Ability::new(vec![YOUR_CREATURE, other], vec![Effect::FightBetween { a: 0, b: 1 }]));
                loyalty(d, -7, Ability::new(vec![], vec![Effect::Emblem(EmblemKind::G9DomriRade)]));
            },
        ),
        "Draconic Visitor" => s(
            &["If one or more artifact tokens would be created under your control, that many 5/5 red Dragon creature tokens with flying are created instead."],
            |d, t| d.lp_pb.g9_artifact_tokens_instead = Some(t.red_dragon_5),
        ),
        "Fateful Discovery" => s(&["Whenever an artifact you control enters, draw a card."], |d, _| {
            on(d, When::ArtifactYouControlEnters, vec![], vec![draw(1)])
        }),
        "Garruk's Horde" => s(
            &[
                "Play with the top card of your library revealed.",
                "You may cast creature spells from the top of your library.",
            ],
            |d, _| d.top_spells_creatures = true, // revealing it is information only
        ),
        "Geist of Saint Thalia" => s(&["Noncreature spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.noncreature_spell_discount = 1
        }),
        "Giant Ankheg" => s(&["Ward {2}", "Other creatures you control have trample and ward {2}."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
            d.lp_pb.g9_others_ward = 2; // `Game::g9_granted_ward`
        }),
        "Grand Warlord Radha" => s(
            &["Whenever one or more creatures you control attack, add that much mana in any combination of {R} and/or {G}. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| on(d, When::YouAttack, vec![], vec![g9(G9Effect::RadhaMana)]),
        ),
        "Great Furnace" => s(&["{T}: Add {R}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Red]))),
        "Gruul Ragebeast" => s(
            &["Whenever this creature or another creature you control enters, that creature fights target creature an opponent controls."],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Fight(0)]);
                let that = Filter { triggering: true, ..CREATURE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        "Inspirit, Flagship Vessel" => s(
            &[
                "Station",
                "1+ | At the beginning of combat on your turn, put your choice of a +1/+1 counter or two charge counters on up to one other target artifact.",
                "8+ | Flying",
                "Other artifacts you control have hexproof and indestructible.",
            ],
            |d, _| {
                station(d, 8);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
                // "Up to one": the last mode is choosing none.
                on_modal(
                    d,
                    When::BeginCombatYourTurn,
                    Some(Condition::SourceKindCountersAtLeast(1)),
                    vec![
                        Ability::new(vec![OTHER_ARTIFACT], vec![Effect::Counters { slot: 0, n: 1 }]),
                        Ability::new(vec![OTHER_ARTIFACT], vec![g9(G9Effect::KindCountersOn(0, 2))]),
                        Ability::new(vec![], vec![]),
                    ],
                );
                // Printed in its 8+ box.
                static_on(d, Scope::G9OtherYourArtifacts, false, Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE));
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(8));
            },
        ),
        "Jeskai Ascendancy" => s(
            &[
                "Whenever you cast a noncreature spell, creatures you control get +1/+1 until end of turn. Untap those creatures.",
                "Whenever you cast a noncreature spell, you may draw a card. If you do, discard a card.",
            ],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                on(d, When::YouCastNoncreature, vec![], vec![pump, Effect::UntapCreaturesYouControl]);
                let discard = Effect::Discard { who: Who::You, n: 1 };
                may(d, When::YouCastNoncreature, vec![], vec![draw(1), discard]);
            },
        ),
        "Jhoira, Weatherlight Captain" => s(&["Whenever you cast a historic spell, draw a card."], |d, _| {
            on(d, When::LpPcYouCastHistoric, vec![], vec![draw(1)])
        }),
        "Khenra Charioteer" => s(&["Other creatures you control have trample."], |d, _| {
            static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE)
        }),
        "Magebane Lizard" => s(
            &["Whenever a player casts a noncreature spell, this creature deals damage to that player equal to the number of noncreature spells they've cast this turn."],
            |d, _| {
                let dmg = g9(G9Effect::DamageCaster { n: 0, per_noncreature: true });
                hooked(d, G9Hook::PlayerCastsNoncreature, vec![], vec![dmg], false);
            },
        ),
        "Magus of the Candelabra" => s(&["{X}, {T}: Untap X target lands."], |d, _| {
            // "X target lands", anyone's: a slot per possible target, exactly X of them filled
            // (as Decayed's renew).
            let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
            let n = activated(d, "{X}", true, vec![land; 20], (0..20).map(Effect::UntapTarget).collect());
            d.activated[n].ability.targets_exactly_x = true;
        }),
        "Mister Fantastic, Reed Richards" => s(&["Whenever one or more tokens you control enter, you may draw a card."], |d, _| {
            may(d, When::OneOrMoreTokensYouControlEnter, vec![], vec![draw(1)])
        }),
        "Nikya of the Old Ways" => s(
            &[
                "You can't cast noncreature spells.",
                "Whenever you tap a land for mana, add one mana of any type that land produced.",
            ],
            |d, _| {
                d.lp_pb.g9_cant_cast_noncreature = true;
                d.lands_add_same = true;
            },
        ),
        "Nullstone Gargoyle" => s(&["Whenever the first noncreature spell of a turn is cast, counter that spell."], |d, _| {
            hooked(d, G9Hook::FirstNoncreatureOfTurn, vec![], vec![g9(G9Effect::CounterExtraSpell)], false)
        }),
        "Ogre Battledriver" => s(
            &["Whenever another creature you control enters, that creature gets +2/+0 and gains haste until end of turn."],
            |d, _| {
                let that = Filter { triggering: true, ..CREATURE };
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                on(d, When::AnotherCreatureYouControlEnters, vec![that], vec![pump, haste]);
            },
        ),
        "Primordial Sage" => s(&["Whenever you cast a creature spell, you may draw a card."], |d, _| {
            may(d, When::YouCastCreature, vec![], vec![draw(1)])
        }),
        "Prowling Serpopard" => s(
            &["This spell can't be countered.", "Creature spells you control can't be countered."],
            |d, _| {
                d.uncounterable = true;
                d.your_creature_spells_uncounterable = true;
            },
        ),
        "Radagast of Rhosgobel" => s(
            &["The first creature spell you cast each turn costs {2} less to cast and can be cast as though it had flash."],
            |d, _| {
                d.mana_ext.first_creature_spell_discount = 2; // as Shadow in the Warp
                d.lp_pb.g9_first_creature_flash = true; // `Game::g9_flash`
            },
        ),
        "Runic Armasaur" => s(
            &["Whenever an opponent activates an ability of a creature or land that isn't a mana ability, you may draw a card."],
            |d, _| hooked(d, G9Hook::OpponentActivatesCreatureOrLand, vec![], vec![draw(1)], true),
        ),
        "Ruric Thar, the Unbowed" => s(
            &[
                "Ruric Thar attacks each combat if able.",
                "Whenever a player casts a noncreature spell, Ruric Thar deals 6 damage to that player.",
            ],
            |d, _| {
                d.must_attack = true;
                let dmg = g9(G9Effect::DamageCaster { n: 6, per_noncreature: false });
                hooked(d, G9Hook::PlayerCastsNoncreature, vec![], vec![dmg], false);
            },
        ),
        "Saheeli, Jewel of Avishkar" => s(
            &[
                "Thopters you control have haste.",
                "Whenever you cast a noncreature spell, create a 1/1 colorless Thopter artifact creature token with flying.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Thopter"), false, Keywords::HASTE); // she isn't one
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
            },
        ),
        "Samut, Hazoret's Champion" => s(&["Creatures you control have haste."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE)
        }),
        "Saryth, the Viper's Fang" => s(
            &[
                "Other tapped creatures you control have deathtouch.",
                "Other untapped creatures you control have hexproof.",
                "{1}, {T}: Untap another target creature or land you control.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourTappedCreatures, false, Keywords::DEATHTOUCH);
                static_on(d, Scope::G9OtherYourUntappedCreatures, false, Keywords::HEXPROOF);
                let f = Filter { other: true, lands: true, ..YOUR_CREATURE };
                activated(d, "{1}", true, vec![f], vec![Effect::UntapTarget(0)]);
            },
        ),
        "Savage Ventmaw" => s(
            &["Whenever this creature attacks, add {R}{R}{R}{G}{G}{G}. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| on(d, When::Attacks, vec![], vec![g9(G9Effect::VentmawMana)]),
        ),
        "Scytheclaw Raptor" => s(
            &["Whenever a player casts a spell, if it's not their turn, this creature deals 4 damage to them."],
            |d, _| {
                let dmg = g9(G9Effect::DamageCaster { n: 4, per_noncreature: false });
                hooked(d, G9Hook::PlayerCastsOffTurn, vec![], vec![dmg], false);
            },
        ),
        "Sink into Stupor // Soporific Springs" => s(
            &[
                "Return target spell or nonland permanent an opponent controls to its owner's hand.",
                "Back: As this land enters, you may pay 3 life. If you don't, it enters tapped.",
                "Back: {T}: Add {U}.",
            ],
            |d, _| {
                let f = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    spells: true,
                    nonland_permanents: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                spell(d, vec![f], vec![Effect::BounceSpellOrPermanent(0)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Soporific Springs");
                b.shock_land = true;
                b.zones.shock_life = 3;
                b.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Spellbreaker Behemoth" => s(
            &["This spell can't be countered.", "Creature spells you control with power 5 or greater can't be countered."],
            |d, _| {
                d.uncounterable = true;
                d.lp_pb.g9_power5_uncounterable = true;
            },
        ),
        "Sunder Shaman" => s(
            &[
                "This creature can't be blocked by more than one creature.",
                "Whenever this creature deals combat damage to a player, destroy target artifact or enchantment that player controls.",
            ],
            |d, _| {
                d.zones.lph_max_one_blocker = true;
                let f = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, When::DealsCombatDamageToPlayer, vec![f], vec![Effect::Destroy(0)]);
            },
        ),
        "Surrak and Goreclaw" => s(
            &[
                "Other creatures you control have trample.",
                "Whenever another nontoken creature you control enters, put a +1/+1 counter on it. It gains haste until end of turn.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::TRAMPLE);
                let it = Filter { triggering: true, ..CREATURE };
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                on(d, When::AnotherNontokenCreatureYouControlEnters, vec![it], vec![Effect::Counters { slot: 0, n: 1 }, haste]);
            },
        ),
        "Thoughtcast" => s(&["Affinity for artifacts", "Draw two cards."], |d, _| {
            d.reduction = Some(Reduction::PerArtifactYouControl);
            spell(d, vec![], vec![draw(2)]);
        }),
        "Topiary Stomper" => s(
            &[
                "When this creature enters, search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "This creature can't attack or block unless you control seven or more lands.",
            ],
            |d, _| {
                let land = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true }, n: 1, kicked_n: None };
                on(d, When::Enters, vec![], vec![land]);
                d.lp_pb.g9_fight_min_lands = 7; // `Game::g9_fights_ok`
            },
        ),
        "Uthros Research Craft" => s(
            &[
                "Station",
                "3+ | Whenever you cast an artifact spell, draw a card. Put a charge counter on this Spacecraft.",
                "12+ | Flying",
                "This Spacecraft gets +1/+0 for each artifact you control.",
            ],
            |d, _| {
                station(d, 12);
                d.keywords = d.keywords.with(Keywords::FLYING); // matters only as a creature
                let mut a = Ability::new(vec![], vec![draw(1), Effect::KindCounterSelf(1)]);
                a.condition = Some(Condition::SourceKindCountersAtLeast(3));
                d.triggers.push(Trigger { when: When::YouCastArtifact, ability: a });
                // Printed in its 12+ box; it only matters while it's a creature.
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.scale = Some(Scale::PerArtifactYouControl);
            },
        ),
        "Voyage Home" => s(&["Affinity for artifacts", "You draw three cards and gain 3 life."], |d, _| {
            d.reduction = Some(Reduction::PerArtifactYouControl);
            spell(d, vec![], vec![draw(3), Effect::GainLife { who: Who::You, n: 3 }]);
        }),
        "Vraska, Soul of Stone" => s(
            &[
                "Artifact creatures you control have vigilance.",
                "Whenever you cast a noncreature spell, create a 1/1 colorless Sculpture Treasure artifact creature token with \"{T}, Sacrifice this token: Add one mana of any color.\"",
            ],
            |d, t| {
                static_on(d, Scope::YourArtifactCreatures, false, Keywords::VIGILANCE);
                let def = t.grown("sculpture_treasure_1_1");
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        "Whirlwind of Thought" => s(&["Whenever you cast a noncreature spell, draw a card."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![draw(1)])
        }),
        "Yeva, Nature's Herald" => s(&["You may cast green creature spells as though they had flash."], |d, _| {
            d.lp_pb.g9_green_creature_flash = true // `Game::g9_flash`
        }),
        _ => None,
    }
}

/// The cards scripted here.
pub const PG_GROW_R9_PB_SCRIPTED: &[&str] = &[
    "Alibou, Ancient Witness",
    "Archetype of Aggression",
    "Archetype of Endurance",
    "Augur of Autumn",
    "Cactusfolk Sureshot",
    "Craterclaw Colossus",
    "Dispatch",
    "Domri Rade",
    "Draconic Visitor",
    "Fateful Discovery",
    "Garruk's Horde",
    "Geist of Saint Thalia",
    "Giant Ankheg",
    "Grand Warlord Radha",
    "Great Furnace",
    "Gruul Ragebeast",
    "Inspirit, Flagship Vessel",
    "Jeskai Ascendancy",
    "Jhoira, Weatherlight Captain",
    "Khenra Charioteer",
    "Magebane Lizard",
    "Magus of the Candelabra",
    "Mister Fantastic, Reed Richards",
    "Nikya of the Old Ways",
    "Nullstone Gargoyle",
    "Ogre Battledriver",
    "Primordial Sage",
    "Prowling Serpopard",
    "Radagast of Rhosgobel",
    "Runic Armasaur",
    "Ruric Thar, the Unbowed",
    "Saheeli, Jewel of Avishkar",
    "Samut, Hazoret's Champion",
    "Saryth, the Viper's Fang",
    "Savage Ventmaw",
    "Scytheclaw Raptor",
    "Sink into Stupor // Soporific Springs",
    "Spellbreaker Behemoth",
    "Sunder Shaman",
    "Surrak and Goreclaw",
    "Thoughtcast",
    "Topiary Stomper",
    "Uthros Research Craft",
    "Voyage Home",
    "Vraska, Soul of Stone",
    "Whirlwind of Thought",
    "Yeva, Nature's Herald",
];
