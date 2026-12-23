//! Cards push 3, Standard lane S14: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s14.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpBEffect, LpPaEffect, LpPbEffect, LpSEffect, TriggerDoubler};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn pa(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// "+P/+T until end of turn" for the creature in slot 0.
fn pump(power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot: 0,
        power,
        toughness,
    }
}

fn grant(keywords: Keywords) -> Effect {
    Effect::Grant { slot: 0, keywords }
}

/// A triggered ability with "up to" targets.
fn on_up_to(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: up_to(targets, effects),
    });
}

fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

fn crew(d: &mut CardDef, power: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[n].crew = power;
}

/// Station (CR 702.184), as trc_ta's: an artifact creature at `at`+ charge counters.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

fn aura(d: &mut CardDef, on: Filter) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![on], vec![]));
}

/// Job select's trigger (as Black Mage's Rod): a Hero token with this attached to it.
fn job_select(d: &mut CardDef, t: &Tokens, subtype: &'static str) {
    on(
        d,
        When::Enters,
        vec![],
        vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))],
    );
    d.lp_b.equipped_subtype = Some(subtype);
}

/// "This gets +P/+T for each ..." (or its * power and toughness), on the source.
fn self_scale(d: &mut CardDef, scale: Scale, power: i32, toughness: i32) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
    st.scale = Some(scale);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Counters removed as Reaping Willow's.
        "Gnarlbark Elm" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "{2}{B}, Remove two counters from this creature: Target creature gets -2/-2 until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 2;
                let n = activated(d, "{2}{B}", false, vec![CREATURE], vec![pump(-2, -2)]);
                d.activated[n].remove_counters_self = 2;
                d.activated[n].sorcery = true;
            },
        ),
        "Appeal to Eirdu" => s(
            &["Convoke", "One or two target creatures each get +2/+1 until end of turn."],
            |d, _| {
                d.mana_ext.convoke = true;
                let mut a = Ability::new(
                    vec![CREATURE, CREATURE],
                    vec![pump(2, 1), Effect::Pump { slot: 1, power: 2, toughness: 1 }],
                );
                a.min_targets = Some(1);
                d.spell = Some(a);
            },
        ),
        "Timid Shieldbearer" => s(&["{4}{W}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            activated(d, "{4}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        "Summit Sentinel" => s(&["When this creature dies, draw a card."], |d, _| {
            on(d, When::Dies, vec![], vec![draw(1)]);
        }),
        "Heirloom Auntie" => s(
            &[
                "This creature enters with two -1/-1 counters on it.",
                "Whenever another creature you control dies, surveil 1, then remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 2;
                on(
                    d,
                    When::AnotherCreatureYouControlDies,
                    vec![],
                    vec![Effect::Surveil { n: 1 }, pa(LpPaEffect::RemoveMinusCounterSelf)],
                );
            },
        ),
        "Flame-Chain Mauler" => s(&["{1}{R}: This creature gets +1/+0 and gains menace until end of turn."], |d, _| {
            let effects = vec![Effect::PumpSelf { power: 1, toughness: 0 }, Effect::GrantSelf { keywords: Keywords::MENACE }];
            activated(d, "{1}{R}", false, vec![], effects);
        }),
        "Lys Alana Informant" => s(&["When this creature enters or dies, surveil 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
            on(d, When::Dies, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Flaring Cinder" => s(
            &["When this creature enters and whenever you cast a spell with mana value 4 or greater, you may discard a card. If you do, draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDraw]);
                on(d, When::LpPbYouCastMvAtLeast(4), vec![], vec![Effect::MayDiscardToDraw]);
            },
        ),
        // Sanctum of All's doubler, with no minimum. Katara has no triggered ability of her own.
        "Katara, the Fearless" => s(
            &["If a triggered ability of an Ally you control triggers, that ability triggers an additional time."],
            |d, _| d.doubles_triggers_of = Some(TriggerDoubler::LpPbOtherSubtypeWhileAtLeast("Ally", 0)),
        ),
        // As Primal Beyond's mana.
        "Jasmine Dragon Tea Shop" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast an Ally spell or activate an ability of an Ally source.",
                "{5}, {T}: Create a 1/1 white Ally creature token.",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.lp_pb.any_color_for_subtype = Some("Ally");
                activated(d, "{5}", true, vec![], vec![token(t.grown("ally_1_1_white"), 1)]);
            },
        ),
        "Earth Kingdom Protectors" => s(
            &["Sacrifice this creature: Another target Ally you control gains indestructible until end of turn."],
            |d, _| {
                let ally = Filter { other: true, subtype: Some("Ally"), ..PERMANENT.controlled_by(Controller::You) };
                let n = activated(d, "", false, vec![ally], vec![grant(Keywords::INDESTRUCTIBLE)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Iroh's Demonstration" => s(
            &[
                "Choose one —",
                "• Iroh's Demonstration deals 1 damage to each creature your opponents control.",
                "• Iroh's Demonstration deals 4 damage to target creature.",
            ],
            |d, _| {
                let each = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![each]),
                        Ability::new(vec![CREATURE], vec![damage(4, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        // The fire counters are its own kind; an artifact creature at three, as station's threshold.
        "War Balloon" => s(
            &[
                "{1}: Put a fire counter on this Vehicle.",
                "As long as this Vehicle has three or more fire counters on it, it's an artifact creature.",
                "Crew 3",
            ],
            |d, _| {
                activated(d, "{1}", false, vec![], vec![Effect::KindCounterSelf(1)]);
                d.station_creature_at = 3;
                crew(d, 3);
            },
        ),
        "Haru, Hidden Talent" => s(&["Whenever another Ally you control enters, earthbend 1."], |d, _| {
            let bend = pa(LpPaEffect::Earthbend { slot: 0, n: 1 });
            on(d, When::AnotherYouControlEntersWithSubtype("Ally"), vec![YOUR_LAND], vec![bend]);
            d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
            on(d, When::Never, vec![], vec![pa(LpPaEffect::ReturnExtraTapped)]);
        }),
        "True Ancestry" => s(
            &["Return up to one target permanent card from your graveyard to your hand.", "Create a Clue token."],
            |d, t| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                d.spell = Some(up_to(vec![card], vec![Effect::Bounce(0), token(t.clue, 1)]));
            },
        ),
        "Guru Pathik" => s(
            &[
                "When Guru Pathik enters, look at the top five cards of your library. You may reveal a Lesson, Saga, or Shrine card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Whenever you cast a Lesson, Saga, or Shrine spell, put a +1/+1 counter on another target creature you control.",
            ],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 5,
                    pick: Pick::SubtypesAny(&["Lesson", "Saga", "Shrine"]),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
                // No card has two of these types.
                for sub in ["Lesson", "Saga", "Shrine"] {
                    let another = Filter { other: true, ..YOUR_CREATURE };
                    on(d, When::YouCastSubtype(sub), vec![another], vec![Effect::Counters { slot: 0, n: 1 }]);
                }
            },
        ),
        // Its power as Zurgo's Vanguard's.
        "Suki, Kyoshi Warrior" => s(
            &[
                "Suki's power is equal to the number of creatures you control.",
                "Whenever Suki attacks, create a 1/1 white Ally creature token that's tapped and attacking.",
            ],
            |d, t| {
                self_scale(d, Scale::PerCreatureYouControl, 1, 0);
                let ally = Effect::CreateTokensTappedAndAttacking { def: t.grown("ally_1_1_white"), n: 1 };
                on(d, When::Attacks, vec![], vec![ally]);
            },
        ),
        "Kyoshi Warriors" => s(&["When this creature enters, create a 1/1 white Ally creature token."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.grown("ally_1_1_white"), 1)]);
        }),
        "Otter-Penguin" => s(
            &["Whenever you draw your second card each turn, this creature gets +1/+2 until end of turn and can't be blocked this turn."],
            |d, _| {
                let effects = vec![
                    Effect::PumpSelf { power: 1, toughness: 2 },
                    Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE },
                ];
                on(d, When::YouDrawSecond, vec![], effects);
            },
        ),
        "Corrupt Court Official" => s(&["When this creature enters, target opponent discards a card."], |d, _| {
            on(d, When::Enters, vec![OPPONENT], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        "How to Start a Riot" => s(
            &[
                "Target creature gains menace until end of turn.",
                "Creatures target player controls get +2/+0 until end of turn.",
            ],
            |d, _| {
                let effects = vec![
                    grant(Keywords::MENACE),
                    Effect::PumpAll { who: Who::TargetPlayer(1), power: 2, toughness: 0 },
                ];
                spell(d, vec![CREATURE, Filter::PLAYER], effects);
            },
        ),
        // As Ainok Wayfarer.
        "Ostrich-Horse" => s(
            &["When this creature enters, mill three cards. You may put a land card from among them into your hand. If you don't, put a +1/+1 counter on this creature."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Land,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardElseCounter,
                };
                on(d, When::Enters, vec![], vec![look]);
            },
        ),
        "Earth Kingdom Soldier" => s(
            &["When this creature enters, put a +1/+1 counter on each of up to two target creatures you control."],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                on_up_to(d, When::Enters, vec![YOUR_CREATURE; 2], effects);
            },
        ),
        "Barrels of Blasting Jelly" => s(
            &[
                "{1}: Add one mana of any color. Activate only once each turn.",
                "{5}, {T}, Sacrifice this artifact: It deals 5 damage to target creature.",
            ],
            |d, _| {
                d.filter_mana = Some([true; 5]);
                let n = activated(d, "{5}", true, vec![CREATURE], vec![damage(5, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Omashu City" => s(
            &["This land enters tapped.", "{T}: Add {R} or {G}.", "{4}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                tapped_dual(d, Color::Red, Color::Green);
                let n = activated(d, "{4}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Hide on the Ceiling" => s(
            &["Exile X target artifacts and/or creatures. Return the exiled cards to the battlefield under their owners' control at the beginning of the next end step."],
            |d, _| {
                // "X target": a slot per possible target, exactly X of them filled (as Rot-Curse
                // Rakshasa).
                let any = Filter { artifacts: true, ..CREATURE };
                let mut a = Ability::new(vec![any; 20], (0..20).map(Effect::Flicker).collect());
                a.min_targets = Some(0);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Spider-Woman, Stunning Savior" => s(
            &["Venom Blast — Artifacts and creatures your opponents control enter tapped."],
            |d, _| {
                d.opponents_creatures_enter_tapped = true;
                d.mana_ext.opponents_artifacts_enter_tapped = true;
            },
        ),
        "Spider-Byte, Web Warden" => s(
            &["When Spider-Byte enters, return up to one target nonland permanent to its owner's hand."],
            |d, _| on_up_to(d, When::Enters, vec![NONLAND], vec![Effect::Bounce(0)]),
        ),
        "Molten Man, Inferno Incarnate" => s(
            &[
                "When Molten Man enters, search your library for a basic Mountain card, put it onto the battlefield tapped, then shuffle.",
                "Molten Man gets +1/+1 for each Mountain you control.",
                "When Molten Man leaves the battlefield, sacrifice a land.",
            ],
            |d, _| {
                let mountain = SearchFor::LandTypes { types: land_types(&["Mountain"]), basic: true };
                on(d, When::Enters, vec![], vec![search(mountain, SearchTo::Battlefield { tapped: true })]);
                self_scale(d, Scale::PerYouControlSubtype("Mountain"), 1, 1);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::SacrificeLands(1)]);
            },
        ),
        "Scarlet Spider, Kaine" => s(
            &[
                "When Scarlet Spider enters, you may discard a card. If you do, put a +1/+1 counter on him.",
                "Mayhem {B/R}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardThen, Effect::CountersSelf { n: 1 }]);
                d.lp_pb.mayhem = ManaCost::parse("{B/R}");
            },
        ),
        "Living Brain, Mechanical Marvel" => s(
            &["At the beginning of combat on your turn, target non-Equipment artifact you control becomes an artifact creature with base power and toughness 3/3 until end of turn. Untap it."],
            |d, _| {
                let artifact = Filter { not_subtype: Some("Equipment"), ..ARTIFACT.controlled_by(Controller::You) };
                let become_creature = Effect::SlotBecomesCreatureUntilEot {
                    slot: 0,
                    power: 3,
                    toughness: 3,
                    subtype: "",
                    keywords: Keywords::NONE,
                };
                on(d, When::BeginCombatYourTurn, vec![artifact], vec![become_creature, Effect::UntapTarget(0)]);
            },
        ),
        "Spectacular Tactics" => s(
            &[
                "Choose one —",
                "• Put a +1/+1 counter on target creature you control. It gains hexproof until end of turn.",
                "• Destroy target creature with power 4 or greater.",
            ],
            |d, _| {
                let big = Filter { creature_min_power: Some(4), ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, grant(Keywords::HEXPROOF)]),
                        Ability::new(vec![big], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Doc Ock's Henchmen" => s(&["Whenever this creature attacks, it connives."], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::ConniveSelf]);
        }),
        "Merciless Enforcers" => s(&["{3}{B}: This creature deals 1 damage to each opponent."], |d, _| {
            activated(d, "{3}{B}", false, vec![], vec![damage(1, Recipient::EachOpponent)]);
        }),
        "Electro's Bolt" => s(&["Electro's Bolt deals 4 damage to target creature.", "Mayhem {1}{R}"], |d, _| {
            spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
            d.lp_pb.mayhem = ManaCost::parse("{1}{R}");
        }),
        "Guy in the Chair" => s(
            &[
                "{T}: Add one mana of any color.",
                "Web Support — {2}{G}, {T}: Put a +1/+1 counter on target Spider. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let spider = Filter { subtype: Some("Spider"), ..PERMANENT };
                let n = activated(d, "{2}{G}", true, vec![spider], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sorcery = true;
            },
        ),
        "Gallant Citizen" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Suburban Sanctuary" => s(
            &["This land enters tapped.", "{T}: Add {G} or {W}.", "{4}, {T}: Surveil 1."],
            |d, _| {
                tapped_dual(d, Color::Green, Color::White);
                activated(d, "{4}", true, vec![], vec![Effect::Surveil { n: 1 }]);
            },
        ),
        "Dawnsire, Sunstar Dreadnought" => s(
            &[
                "Station",
                "10+ | Whenever you attack, Dawnsire deals 100 damage to up to one target creature or planeswalker.",
                "20+ | Flying",
            ],
            |d, _| {
                station(d, 20);
                let ability = Ability {
                    condition: Some(Condition::SourceKindCountersAtLeast(10)),
                    ..up_to(vec![CREATURE_OR_PLANESWALKER], vec![damage(100, Recipient::Target(0))])
                };
                d.triggers.push(Trigger { when: When::YouAttack, ability });
                // It isn't a creature below 20, so flying shows only from there (as Starship
                // Enterprise's).
                static_on(d, Scope::This, false, Keywords::FLYING);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::KindCountersAtLeast(20));
            },
        ),
        "Hardlight Containment" => s(
            &[
                "Enchant artifact you control",
                "When this Aura enters, exile target creature an opponent controls until this Aura leaves the battlefield.",
                "Enchanted permanent has ward {1}.",
            ],
            |d, _| {
                aura(d, ARTIFACT.controlled_by(Controller::You));
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
                d.enchanted_ward = ManaCost::parse("{1}");
            },
        ),
        "Sunset Saboteur" => s(
            &[
                "Ward—Discard a card.",
                "Whenever this creature attacks, put a +1/+1 counter on target creature an opponent controls.",
            ],
            |d, _| {
                d.ward_discard = true;
                on(d, When::Attacks, vec![OPP_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "Extinguisher Battleship" => s(
            &[
                "When this Spacecraft enters, destroy target noncreature permanent. Then this Spacecraft deals 4 damage to each creature.",
                "Station",
                "5+ | Flying, trample",
            ],
            |d, _| {
                let noncreature = Filter { noncreature: true, ..PERMANENT };
                let sweep = damage(4, Recipient::EachCreature { without_flying: false });
                on(d, When::Enters, vec![noncreature], vec![Effect::Destroy(0), sweep]);
                station(d, 5);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::TRAMPLE);
            },
        ),
        "Sunstar Lightsmith" => s(
            &["Whenever you cast your second spell each turn, put a +1/+1 counter on this creature and draw a card."],
            |d, _| on(d, When::YouCastSecondSpell, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]),
        ),
        "Uthros Psionicist" => s(&["The second spell you cast each turn costs {2} less to cast."], |d, _| {
            d.second_spell_discount = 2;
        }),
        // Sacrificing the Evangel itself triggers it too, but by then it can't get the counter.
        "Lightless Evangel" => s(
            &["Whenever you sacrifice another creature or artifact, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::YouSacrificeArtifactOrCreature, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Vote Out" => s(&["Convoke", "Destroy target creature."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
        }),
        "Memorial Team Leader" => s(
            &["During your turn, other creatures you control get +1/+0.", "Warp {1}{R}"],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, true, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                d.warp = ManaCost::parse("{1}{R}");
            },
        ),
        "Harmonious Grovestrider" => s(
            &[
                "Ward {2}",
                "Harmonious Grovestrider's power and toughness are each equal to the number of lands you control.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                d.pt_lands = true;
            },
        ),
        // The granted ability as Fake Your Own Death's.
        "Perigee Beckoner" => s(
            &[
                "When this creature enters, until end of turn, another target creature you control gets +2/+0 and gains \"When this creature dies, return it to the battlefield tapped under its owner's control.\"",
                "Warp {1}{B}",
            ],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![pump(2, 0), Effect::GrantDiesTrigger { slot: 0, trigger: 1 }];
                on(d, When::Enters, vec![another], effects);
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReturnTapped(0)]);
                d.warp = ManaCost::parse("{1}{B}");
            },
        ),
        "Rig for War" => s(
            &["Target creature gets +3/+0 and gains reach and first strike until end of turn."],
            |d, _| {
                let k = Keywords::REACH.with(Keywords::FIRST_STRIKE);
                spell(d, vec![CREATURE], vec![pump(3, 0), grant(k)]);
            },
        ),
        "Germinating Wurm" => s(&["When this creature enters, you gain 2 life.", "Warp {1}{G}"], |d, _| {
            on(d, When::Enters, vec![], vec![gain(2)]);
            d.warp = ManaCost::parse("{1}{G}");
        }),
        "Chrome Companion" => s(
            &[
                "Whenever this creature becomes tapped, you gain 1 life.",
                "{2}, {T}: Put target card from a graveyard on the bottom of its owner's library.",
            ],
            |d, _| {
                on(d, When::BecomesTapped, vec![], vec![gain(1)]);
                activated(d, "{2}", true, vec![graveyard_cards(false, Controller::Any)], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        "Jecht, Reluctant Guardian // Braska's Final Aeon" => s(
            &[
                "Whenever Jecht deals combat damage to a player, you may exile it, then return it to the battlefield transformed under its owner's control.",
                "Back: I, II — Jecht Beam — Each opponent discards a card and you draw a card.",
                "Back: III — Ultimate Jecht Shot — Each opponent sacrifices two creatures of their choice.",
            ],
            |d, _| {
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::ExileSelfReturn { transformed: true }]);
                let b = d.back.as_mut().expect("Braska's Final Aeon");
                for n in [1, 2] {
                    chapter(b, n, Ability::new(vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }, draw(1)]));
                }
                chapter(b, 3, Ability::new(vec![], vec![Effect::SacrificeCreatures { who: Who::EachOpponent, n: 2 }]));
            },
        ),
        "Sazh Katzroy" => s(
            &[
                "When Sazh Katzroy enters, you may search your library for a Bird or basic land card, reveal it, put it into your hand, then shuffle.",
                "Whenever Sazh Katzroy attacks, put a +1/+1 counter on target creature, then double the number of +1/+1 counters on that creature.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::LpPaBasicLandOr("Bird"), SearchTo::Hand)]);
                on(d, When::Attacks, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]);
            },
        ),
        "Excalibur II" => s(
            &[
                "Whenever you gain life, put a charge counter on Excalibur II.",
                "Equipped creature gets +1/+1 for each charge counter on Excalibur II.",
                "Equip {3}",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::KindCounterSelf(1)]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerKindCounter);
                equip(d, "{3}");
            },
        ),
        "Ultimecia, Temporal Threat" => s(
            &[
                "When Ultimecia enters, tap all creatures your opponents control.",
                "Whenever a creature you control deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::GrowPc(GrowPcEffect::TapOpponentsCreatures)]);
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        // "Only once each turn" as Deep Gnome Terramancer's: a later trigger does nothing.
        "G'raha Tia" => s(
            &["The Allagan Eye — Whenever one or more other creatures and/or artifacts you control die, draw a card. This ability triggers only once each turn."],
            |d, _| {
                let when = When::AnotherCreatureOrArtifactYouControlToGraveyardFromBattlefield;
                on(d, when, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]);
            },
        ),
        // The mana spent travels with the trigger; a cheaper spell's trigger does nothing.
        "Prompto Argentum" => s(
            &["Selfie Shot — Whenever you cast a noncreature spell, if at least four mana was spent to cast it, create a Treasure token."],
            |d, t| {
                let effects = vec![pa(LpPaEffect::StopUnlessAmountAtLeast(4)), token(t.treasure, 1)];
                on(d, When::YouCastNoncreatureManaSpent, vec![], effects);
            },
        ),
        // The payment and reflexive trigger as the Go-Shintai's; the attaching as Hammer of Nazahn's.
        "Weapons Vendor" => s(
            &[
                "When this creature enters, draw a card.",
                "At the beginning of combat on your turn, if you control an Equipment, you may pay {1}. When you do, attach target Equipment you control to target creature you control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let one = ManaCost::parse("{1}").expect("a mana cost");
                conditional(
                    d,
                    When::BeginCombatYourTurn,
                    Condition::ControlSubtypeAtLeast("Equipment", 1),
                    vec![],
                    vec![Effect::MayPay(one), Effect::Reflexive(2)],
                );
                let equipment = Filter { subtype: Some("Equipment"), ..PERMANENT.controlled_by(Controller::You) };
                let attach = Effect::LaneLpS(LpSEffect::AttachSlotTo { what: 0, to: 1 });
                on(d, When::Never, vec![equipment, YOUR_CREATURE], vec![attach]);
            },
        ),
        "Qiqirn Merchant" => s(
            &[
                "{1}, {T}: Draw a card, then discard a card.",
                "{7}, {T}, Sacrifice this creature: Draw three cards. This ability costs {1} less to activate for each Town you control.",
            ],
            |d, _| {
                activated(d, "{1}", true, vec![], vec![draw(1), discard(1)]);
                let n = activated(d, "{7}", true, vec![], vec![draw(3)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lppb_less_per_subtype = Some("Town");
            },
        ),
        "Fight On!" => s(&["Return up to two target creature cards from your graveyard to your hand."], |d, _| {
            let card = graveyard_cards(true, Controller::You);
            d.spell = Some(up_to(vec![card; 2], vec![Effect::Bounce(0), Effect::Bounce(1)]));
        }),
        "Mysidian Elder" => s(
            &["When this creature enters, create a 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\""],
            |d, t| on(d, When::Enters, vec![], vec![token(t.wizard_ping, 1)]),
        ),
        "Bard's Bow" => s(
            &[
                "Job select",
                "Equipped creature gets +2/+2, has reach, and is a Bard in addition to its other types.",
                "Perseus's Bow — Equip {6}",
            ],
            |d, t| {
                job_select(d, t, "Bard");
                attached(d, false, 2, 2, Keywords::REACH);
                equip(d, "{6}");
            },
        ),
        "Summon: Fat Chocobo" => s(
            &[
                "I — Wark — Create a 2/2 green Bird creature token with \"Whenever a land you control enters, this token gets +1/+0 until end of turn.\"",
                "II, III, IV — Kerplunk — Creatures you control gain trample until end of turn.",
            ],
            |d, t| {
                chapter(d, 1, Ability::new(vec![], vec![token(t.bird_landfall, 1)]));
                for n in [2, 3, 4] {
                    let all = Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE };
                    chapter(d, n, Ability::new(vec![], vec![all]));
                }
            },
        ),
        "Monk's Fist" => s(
            &[
                "Job select",
                "Equipped creature gets +1/+0 and is a Monk in addition to its other types.",
                "Equip {2}",
            ],
            |d, t| {
                job_select(d, t, "Monk");
                attached(d, false, 1, 0, Keywords::NONE);
                equip(d, "{2}");
            },
        ),
        "Insomnia, Crown City" => s(&["This land enters tapped.", "{T}: Add {W} or {B}."], |d, _| {
            tapped_dual(d, Color::White, Color::Black);
        }),
        "Fang Guardian" => s(
            &["When this creature enters, another target creature or Vehicle you control gets +2/+2 until end of turn."],
            |d, _| {
                let target = Filter { artifacts: true, grpc_creature_or_vehicle: true, other: true, ..YOUR_CREATURE };
                on(d, When::Enters, vec![target], vec![pump(2, 2)]);
            },
        ),
        "Apocalypse Runner" => s(
            &[
                "{T}: Target creature you control with power 2 or less gains lifelink until end of turn and can't be blocked this turn.",
                "Crew 3",
            ],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), ..YOUR_CREATURE };
                activated(d, "", true, vec![small], vec![grant(Keywords::LIFELINK.with(Keywords::UNBLOCKABLE))]);
                crew(d, 3);
            },
        ),
        "Country Roads" => s(
            &[
                "This land enters tapped unless you control a Mount or Vehicle.",
                "{T}: Add {W}.",
                "{1}{W}, {T}, Sacrifice this land: Create a 1/1 colorless Pilot creature token with \"This token saddles Mounts and crews Vehicles as though its power were 2 greater.\" Activate only as a sorcery.",
            ],
            |d, t| {
                d.enters_tapped_unless = Some(["Mount", "Vehicle"]);
                d.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(d, "{1}{W}", true, vec![], vec![token(t.pilot, 1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Spotcycle Scouter" => s(&["When this Vehicle enters, scry 2.", "Crew 1"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
            crew(d, 1);
        }),
        "Howler's Heavy" => s(
            &[
                "Cycling {1}{U}",
                "When you cycle this card, target creature or Vehicle an opponent controls gets -3/-0 until end of turn.",
            ],
            |d, _| {
                cycling(d, "{1}{U}");
                let target = Filter { artifacts: true, grpc_creature_or_vehicle: true, ..OPP_CREATURE };
                on(d, When::YouCycleThis, vec![target], vec![pump(-3, 0)]);
            },
        ),
        "Trip Up" => s(
            &[
                "Target nonland permanent's owner puts it on their choice of the top or bottom of their library.",
                "Cycling {2}",
            ],
            |d, _| {
                spell(d, vec![NONLAND], vec![Effect::Tuck(0)]);
                cycling(d, "{2}");
            },
        ),
        // It's an artifact itself: "this creature or another artifact" is every artifact you control.
        "Pactdoll Terror" => s(
            &["Whenever this creature or another artifact you control enters, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let effects = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)];
                on(d, When::ArtifactYouControlEnters, vec![], effects);
            },
        ),
        "Clamorous Ironclad" => s(&["Crew 3", "Cycling {R}"], |d, _| {
            crew(d, 3);
            cycling(d, "{R}");
        }),
        "Pedal to the Metal" => s(
            &["Target creature gets +X/+0 and gains first strike until end of turn."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::PumpXAndGrant { slot: 0, keywords: Keywords::FIRST_STRIKE }]),
        ),
        "Aetherjacket" => s(
            &["{2}, {T}, Sacrifice this creature: Destroy another target artifact. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{2}", true, vec![Filter { other: true, ..ARTIFACT }], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Wreck Remover" => s(
            &[
                "Whenever this creature enters or attacks, exile up to one target card from a graveyard. You gain 1 life.",
                "Cycling {2}",
            ],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    on_up_to(d, when, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0), gain(1)]);
                }
                cycling(d, "{2}");
            },
        ),
        "Ayli, Eternal Pilgrim" => s(
            &[
                "{1}, Sacrifice another creature: You gain life equal to the sacrificed creature's toughness.",
                "{1}{W}{B}, Sacrifice another creature: Exile target nonland permanent. Activate only if you have at least 10 life more than your starting life total.",
            ],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::GainLifeAmount]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_toughness = true;
                let n = activated(d, "{1}{W}{B}", false, vec![NONLAND], vec![Effect::Exile(0)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].lpa_only_if = Some(Condition::LifeAtLeastStartingPlus(10));
            },
        ),
        "Kalastria Highborn" => s(
            &["Whenever this creature or another Vampire you control dies, you may pay {B}. If you do, target player loses 2 life and you gain 2 life."],
            |d, _| {
                let b = ManaCost::parse("{B}").expect("a mana cost");
                let effects = vec![Effect::MayPay(b), Effect::LoseLife { who: Who::TargetPlayer(0), n: 2 }, gain(2)];
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Vampire"), vec![Filter::PLAYER], effects);
            },
        ),
        "Exclusion Mage" => s(
            &["When this creature enters, return target creature an opponent controls to its owner's hand."],
            |d, _| on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Bounce(0)]),
        ),
        "Dawnwing Marshal" => s(&["{4}{W}: Creatures you control get +1/+1 until end of turn."], |d, _| {
            activated(d, "{4}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
        }),
        "Gatekeeper of Malakir" => s(
            &["Kicker {B}", "When this creature enters, if it was kicked, target player sacrifices a creature of their choice."],
            |d, _| {
                d.kicker = ManaCost::parse("{B}");
                let edict = Effect::SacrificeCreatures { who: Who::TargetPlayer(0), n: 1 };
                on_if(d, Condition::Kicked, vec![Filter::PLAYER], vec![edict]);
            },
        ),
        "Pacifism" => s(&["Enchant creature", "Enchanted creature can't attack or block."], |d, _| {
            aura(d, CREATURE);
            // An empty static: only a permanent with one is searched for the restriction below.
            attached(d, false, 0, 0, Keywords::NONE);
            d.zones.enchanted_cant_attack_or_block = true;
        }),
        "Suspicious Shambler" => s(
            &["{4}{B}{B}, Exile this card from your graveyard: Create two 2/2 black Zombie creature tokens. Activate only as a sorcery."],
            |d, t| {
                let n = activated(d, "{4}{B}{B}", false, vec![], vec![token(t.zombie, 2)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Goblin Firebomb" => s(&["{7}, {T}, Sacrifice this artifact: Destroy target permanent."], |d, _| {
            let n = activated(d, "{7}", true, vec![PERMANENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Hakoda, Selfless Commander" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast Ally spells from the top of your library.",
                "Sacrifice Hakoda: Creatures you control get +0/+5 and gain indestructible until end of turn.",
            ],
            |d, _| {
                d.top_spells_subtype = Some("Ally");
                let effects = vec![
                    Effect::PumpAll { who: Who::You, power: 0, toughness: 5 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE },
                ];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // A mana ability; the delayed copy as Galvanic Iteration's.
        "Ether" => s(
            &["{T}, Exile this artifact: Add {U}. When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy."],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                let blue = Effect::AddMana { color: Color::Blue, n: 1 };
                let n = activated(d, "", true, vec![], vec![blue, Effect::CopyNextInstantOrSorceryThisTurn(0)]);
                d.activated[n].exile_self = true;
            },
        ),
        // Melding is Vanille's ability.
        "Fang, Fearless l'Cie" => s(
            &["Whenever one or more cards leave your graveyard, you draw a card and you lose 1 life. This ability triggers only once each turn."],
            |d, _| {
                let effects = vec![Effect::OnlyOnceEachTurn, draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                on(d, When::CardsLeaveYourGraveyard, vec![], effects);
            },
        ),
        "Feldon's Cane" => s(&["{T}, Exile this artifact: Shuffle your graveyard into your library."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::OwnerShufflesGraveyardIntoLibrary]);
            d.activated[n].exile_self = true;
        }),
        "Honored Knight-Captain" => s(
            &[
                "When this creature enters, create a 1/1 white Human Soldier creature token.",
                "{4}{W}{W}, Sacrifice this creature: Search your library for an Equipment card, put it onto the battlefield, then shuffle.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![token(t.grown("human_soldier_1_1_white"), 1)]);
                let find = search(SearchFor::Subtype("Equipment"), SearchTo::Battlefield { tapped: false });
                let n = activated(d, "{4}{W}{W}", false, vec![], vec![find]);
                d.activated[n].sacrifice_self = true;
            },
        ),
"News Helicopter" => s(&["When this creature enters, create a 1/1 green and white Human Citizen creature token."], |d, t| {
on(d, When::Enters, vec![], vec![token(t.grown("human_citizen_1_1_green_white"), 1)]);
}),
"Auxiliary Boosters" => s(&["When this Equipment enters, create a 2/2 colorless Robot artifact creature token and attach this Equipment to it.", "Equipped creature gets +1/+2 and has flying.", "Equip {3}"], |d, t| {
on(d, When::Enters, vec![], vec![token(t.grown("robot_2_2_artifact"), 1), Effect::AttachToCreated]);
attached(d, false, 1, 2, Keywords::FLYING);
equip(d, "{3}");
}),
"Sourbread Auntie" => s(&["When this creature enters, you may blight 2. If you do, create two 1/1 black and red Goblin creature tokens."], |d, t| {
on(d, When::Enters, vec![], vec![Effect::MayBlightThen(2), token(t.grown("goblin_1_1_black_red"), 2)]);
}),
        _ => None,
    }
}

pub const W3_S14_SCRIPTED: &[&str] = &[
    "Gnarlbark Elm",
    "Appeal to Eirdu",
    "Timid Shieldbearer",
    "Summit Sentinel",
    "Heirloom Auntie",
    "Flame-Chain Mauler",
    "Lys Alana Informant",
    "Flaring Cinder",
    "Katara, the Fearless",
    "Jasmine Dragon Tea Shop",
    "Earth Kingdom Protectors",
    "Iroh's Demonstration",
    "War Balloon",
    "Haru, Hidden Talent",
    "True Ancestry",
    "Guru Pathik",
    "Suki, Kyoshi Warrior",
    "Kyoshi Warriors",
    "Otter-Penguin",
    "Corrupt Court Official",
    "How to Start a Riot",
    "Ostrich-Horse",
    "Earth Kingdom Soldier",
    "Barrels of Blasting Jelly",
    "Omashu City",
    "Hide on the Ceiling",
    "Spider-Woman, Stunning Savior",
    "Spider-Byte, Web Warden",
    "Molten Man, Inferno Incarnate",
    "Scarlet Spider, Kaine",
    "Living Brain, Mechanical Marvel",
    "Spectacular Tactics",
    "Doc Ock's Henchmen",
    "Merciless Enforcers",
    "Electro's Bolt",
    "Guy in the Chair",
    "Gallant Citizen",
    "Suburban Sanctuary",
    "Dawnsire, Sunstar Dreadnought",
    "Hardlight Containment",
    "Sunset Saboteur",
    "Extinguisher Battleship",
    "Sunstar Lightsmith",
    "Uthros Psionicist",
    "Lightless Evangel",
    "Vote Out",
    "Memorial Team Leader",
    "Harmonious Grovestrider",
    "Perigee Beckoner",
    "Rig for War",
    "Germinating Wurm",
    "Chrome Companion",
    "Jecht, Reluctant Guardian // Braska's Final Aeon",
    "Sazh Katzroy",
    "Excalibur II",
    "Ultimecia, Temporal Threat",
    "G'raha Tia",
    "Prompto Argentum",
    "Weapons Vendor",
    "Qiqirn Merchant",
    "Fight On!",
    "Mysidian Elder",
    "Bard's Bow",
    "Summon: Fat Chocobo",
    "Monk's Fist",
    "Insomnia, Crown City",
    "Fang Guardian",
    "Apocalypse Runner",
    "Country Roads",
    "Spotcycle Scouter",
    "Howler's Heavy",
    "Trip Up",
    "Pactdoll Terror",
    "Clamorous Ironclad",
    "Pedal to the Metal",
    "Aetherjacket",
    "Wreck Remover",
    "Ayli, Eternal Pilgrim",
    "Kalastria Highborn",
    "Exclusion Mage",
    "Dawnwing Marshal",
    "Gatekeeper of Malakir",
    "Pacifism",
    "Suspicious Shambler",
    "Goblin Firebomb",
    "Hakoda, Selfless Commander",
    "Ether",
    "Fang, Fearless l'Cie",
    "Feldon's Cane",
    "Honored Knight-Captain",
    "News Helicopter",
    "Auxiliary Boosters",
    "Sourbread Auntie",
];
