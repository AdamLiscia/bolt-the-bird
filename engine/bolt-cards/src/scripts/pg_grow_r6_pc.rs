//! Pool-grow round 6 (lane PC): the 54 cards of `grow_rounds.json[5]`. Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pg_grow_r6_pc.rs. Engine pieces: bolt-core/src/game/gr_pc.rs
//! and game/gr_pc6.rs (each behind the per-game `GrowPcState::on` gate).
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPcEffect, LpJEffect, LpPaEffect, LpPbEffect};

fn gr(e: GrowPcEffect) -> Effect {
    Effect::GrowPc(e)
}

/// "This land enters tapped. When this land enters, surveil 1." with its two basic land types.
fn surveil_land(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
    d.mana = Some(ManaSource::of(&[a, b]));
}

const SURVEIL_LAND: &[&str] = &["This land enters tapped.", "When this land enters, surveil 1."];

/// Horizon lands: "{T}, Pay 1 life: Add {a} or {b}." and "{1}, {T}, Sacrifice this land: Draw a
/// card." (as Sunbaked Canyon: a mana ability activated at priority).
fn horizon(d: &mut CardDef, a: Color, b: Color) {
    let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(a, b)]);
    d.activated[n].life = 1;
    let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
    d.activated[n].sacrifice_self = true;
}

/// "This land enters tapped unless your opponents control eight or more lands."
fn turbulent(d: &mut CardDef, a: Color, b: Color) {
    d.gr_pc.enters_tapped_unless_opponents_lands = 8;
    d.mana = Some(ManaSource::of(&[a, b]));
}

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};

/// "Target instant or sorcery card from your graveyard".
const GRAVEYARD_INSTANT_OR_SORCERY: Filter = Filter {
    instant_or_sorcery: true,
    ..graveyard_cards(false, Controller::You)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- lands ----
        "Raucous Theater" => s(SURVEIL_LAND, |d, _| surveil_land(d, Color::Black, Color::Red)),
        "Thundering Falls" => s(SURVEIL_LAND, |d, _| surveil_land(d, Color::Blue, Color::Red)),
        "Horizon Canopy" => s(
            &["{T}, Pay 1 life: Add {G} or {W}.", "{1}, {T}, Sacrifice this land: Draw a card."],
            |d, _| horizon(d, Color::Green, Color::White),
        ),
        "Waterlogged Grove" => s(
            &["{T}, Pay 1 life: Add {G} or {U}.", "{1}, {T}, Sacrifice this land: Draw a card."],
            |d, _| horizon(d, Color::Green, Color::Blue),
        ),
        "Turbulent Fen" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            turbulent(d, Color::Black, Color::Green)
        }),
        "Turbulent Springs" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            turbulent(d, Color::Blue, Color::Red)
        }),
        "Eumidian Hatchery" => s(
            &[
                "{T}, Pay 1 life: Add {B}. Put a hatchling counter on this land.",
                "When this land is put into a graveyard from the battlefield, for each hatchling counter on it, create a 1/1 black Insect creature token with flying.",
            ],
            |d, t| {
                // Hatchling counters are its own kind (`Object::kind_counters`); the mana ability
                // is activated at priority, as Sunbaked Canyon.
                let n = activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Black, n: 1 }, Effect::KindCounterSelf(1)]);
                d.activated[n].life = 1;
                let tokens = Effect::LaneLpJ(LpJEffect::CreateTokensPerKindCounter { def: t.grown("insect_1_1_black_flying") });
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![tokens]);
            },
        ),
        "Evendo, Waking Haven" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "Station",
                "12+ | {G}, {T}: Add {G} for each creature you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                // Station (CR 702.184): tap another creature you control (`ActivateWith`), charge
                // counters equal to its power (the source's kind counters).
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                let n = activated(d, "{G}", true, vec![], vec![gr(GrowPcEffect::AddGreenPerCreatureYouControl)]);
                d.activated[n].min_kind_counters = 12;
            },
        ),
        "Pit of Offerings" => s(
            &[
                "This land enters tapped.",
                "When this land enters, exile up to three target cards from graveyards.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any of the exiled cards' colors.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                // One "target" word: three different cards (CR 115.3).
                let card = graveyard_cards(false, Controller::Any);
                let mut ability = Ability::new(vec![card, card, card], vec![gr(GrowPcEffect::PitExile)]);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Enters, ability });
                d.gr_pc.mana_of_exiled_colors = true;
            },
        ),
        // ---- mana ----
        "Manamorphose" => s(&["Add two mana in any combination of colors.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::AddManaAnyColor, Effect::AddManaAnyColor, draw(1)]);
        }),
        "Rite of Flame" => s(&["Add {R}{R}, then add {R} for each card named Rite of Flame in each graveyard."], |d, _| {
            spell(d, vec![], vec![Effect::AddMana { color: Color::Red, n: 2 }, gr(GrowPcEffect::RedPerNamesakeInGraveyards)]);
        }),
        "Infernal Plunge" => s(&["As an additional cost to cast this spell, sacrifice a creature.", "Add {R}{R}{R}."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
            spell(d, vec![], vec![Effect::AddMana { color: Color::Red, n: 3 }]);
        }),
        "Sacrifice" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Add an amount of {B} equal to the sacrificed creature's mana value.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![gr(GrowPcEffect::ManaPerSacrificedMv { red_too: false })]);
            },
        ),
        "Burnt Offering" => s(
            &[
                "As an additional cost to cast this spell, sacrifice a creature.",
                "Add X mana in any combination of {B} and/or {R}, where X is the sacrificed creature's mana value.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeCreature);
                spell(d, vec![], vec![gr(GrowPcEffect::ManaPerSacrificedMv { red_too: true })]);
            },
        ),
        "Simian Spirit Guide" => s(&["Exile this card from your hand: Add {R}."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]);
            d.activated[n].from_hand_exile = true;
        }),
        "Twitching Doll" => s(
            &[
                "{T}: Add one mana of any color. Put a nest counter on this creature.",
                "{T}, Sacrifice this creature: Create a 2/2 green Spider creature token with reach for each counter on this creature. Activate only as a sorcery.",
            ],
            |d, t| {
                // Nest counters are its own kind (`Object::kind_counters`); "each counter on this
                // creature" counts every kind on it, as it last existed (it's sacrificed as the cost).
                d.lp_pb.w3c_h.on = true; // keeps them (game/w3c_h.rs)
                activated(d, "", true, vec![], vec![Effect::AddManaAnyColor, Effect::KindCounterSelf(1)]);
                let n = activated(d, "", true, vec![], vec![gr(GrowPcEffect::TokensPerCounterOnSource { def: t.grown("spider_2_2_reach") })]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- instants and sorceries ----
        "Borne Upon a Wind" => s(&["You may cast spells this turn as though they had flash.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::FlashThisTurn), draw(1)]);
        }),
        "Claim the Firstborn" => s(
            &["Gain control of target creature with mana value 3 or less until end of turn. Untap that creature. It gains haste until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                spell(d, vec![Filter { max_mana_value: Some(3), ..CREATURE }], effects);
            },
        ),
        "Collective Unconscious" => s(&["Draw a card for each creature you control."], |d, _| {
            spell(d, vec![], vec![Effect::DrawPerCreatureYouControl]);
        }),
        "Daze" => s(
            &[
                "You may return an Island you control to its owner's hand rather than pay this spell's mana cost.",
                "Counter target spell unless its controller pays {1}.",
            ],
            |d, _| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    return_lands: 1,
                    return_subtype: Some("Island"),
                    ..Default::default()
                });
                spell(d, vec![SPELL], vec![Effect::CounterUnlessPays(0, 1, 1)]);
            },
        ),
        "Emerald Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Untap target permanent.",
                "\u{2022} Destroy target non-Aura enchantment.",
                "\u{2022} Target creature loses flying until end of turn.",
            ],
            |d, _| {
                let permanent = Filter { players: false, any_permanent: true, ..Filter::ANY };
                let non_aura = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    enchantments: true,
                    not_subtype: Some("Aura"),
                    ..Filter::ANY
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![permanent], vec![Effect::UntapTarget(0)]),
                        Ability::new(vec![non_aura], vec![Effect::Destroy(0)]),
                        Ability::new(vec![CREATURE], vec![gr(GrowPcEffect::LoseKeywordsEot { slot: 0, keywords: Keywords::FLYING })]),
                    ],
                );
            },
        ),
        "Witherbloom Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} You may sacrifice a permanent. If you do, draw two cards.",
                "\u{2022} You gain 5 life.",
                "\u{2022} Destroy target nonland permanent with mana value 2 or less.",
            ],
            |d, _| {
                let small = Filter { max_mana_value: Some(2), ..NONLAND_PERMANENT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![gr(GrowPcEffect::MaySacrificePermanent), draw(2)]),
                        Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 5 }]),
                        Ability::new(vec![small], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Snap" => s(&["Return target creature to its owner's hand. Untap up to two lands."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0), Effect::UntapLandsUpToChosen(2)]);
        }),
        "Snapback" => s(
            &[
                "You may exile a blue card from your hand rather than pay this spell's mana cost.",
                "Return target creature to its owner's hand.",
            ],
            |d, _| {
                d.mana_ext.pitch_with_life = Some((1, 0)); // blue, no life
                spell(d, vec![CREATURE], vec![Effect::Bounce(0)]);
            },
        ),
        "Strike It Rich" => s(&["Create a Treasure token.", "Flashback {2}{R}"], |d, t| {
            d.flashback = ManaCost::parse("{2}{R}");
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        "Timetwister" => s(&["Each player shuffles their hand and graveyard into their library, then draws seven cards."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPb(LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven)]);
        }),
        "Shallow Grave" => s(
            &["Return the top creature card of your graveyard to the battlefield. That creature gains haste until end of turn. Exile it at the beginning of the next end step."],
            |d, _| spell(d, vec![], vec![gr(GrowPcEffect::ShallowGrave)]),
        ),
        "Stinging Study" => s(
            &["You draw X cards and you lose X life, where X is the mana value of a commander you own on the battlefield or in the command zone."],
            |d, _| spell(d, vec![], vec![gr(GrowPcEffect::StingingStudy)]),
        ),
        "Animist's Awakening" => s(
            &[
                "Reveal the top X cards of your library. Put all land cards from among them onto the battlefield tapped and the rest on the bottom of your library in a random order.",
                "Spell mastery \u{2014} If there are two or more instant and/or sorcery cards in your graveyard, untap those lands.",
            ],
            |d, _| spell(d, vec![], vec![gr(GrowPcEffect::AnimistsAwakening)]),
        ),
        // ---- permanents ----
        "Agonasaur Rex" => s(
            &[
                "Cycling {2}{G}",
                "When you cycle this card, put two +1/+1 counters on up to one target creature or Vehicle. It gains trample and indestructible until end of turn.",
            ],
            |d, _| {
                let n = activated(d, "{2}{G}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                let target = Filter { artifacts: true, grpc_creature_or_vehicle: true, ..CREATURE };
                let effects = vec![
                    Effect::Counters { slot: 0, n: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE.with(Keywords::INDESTRUCTIBLE) },
                ];
                let mut ability = Ability::new(vec![target], effects);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::YouCycleThis, ability });
            },
        ),
        "Anticausal Vestige" => s(
            &[
                "When this creature leaves the battlefield, draw a card, then you may put a permanent card with mana value less than or equal to the number of lands you control from your hand onto the battlefield tapped.",
                "Warp {4}",
            ],
            |d, _| {
                on(d, When::LeavesBattlefield, vec![], vec![draw(1), gr(GrowPcEffect::PermanentFromHandMvAtMostLandsTapped)]);
                d.warp = ManaCost::parse("{4}");
            },
        ),
        "Archaeomancer" => s(&["When this creature enters, return target instant or sorcery card from your graveyard to your hand."], |d, _| {
            on(d, When::Enters, vec![GRAVEYARD_INSTANT_OR_SORCERY], vec![Effect::Bounce(0)]);
        }),
        "Scholar of the Ages" => s(
            &["When this creature enters, return up to two target instant and/or sorcery cards from your graveyard to your hand."],
            |d, _| {
                // One "target" word: two different cards (CR 115.3).
                let card = GRAVEYARD_INSTANT_OR_SORCERY;
                let mut ability = Ability::new(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                ability.min_targets = Some(0);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Archmage of Echoes" => s(
            &["Flying, ward {2}", "Whenever you cast a Faerie or Wizard permanent spell, copy it."],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                // The trigger condition is checked as the spell is cast (game/gr_pc6.rs).
                d.gr_pc.copies_faerie_or_wizard_permanent_spells = true;
                on(d, When::YouCast, vec![], vec![Effect::CopyExtraSpell]);
            },
        ),
        "Cauldron of Essence" => s(
            &[
                "Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.",
                "{1}{B}{G}, {T}, Sacrifice a creature: Return target creature card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::CreatureYouControlDies, vec![], drain);
                let n = activated(d, "{1}{B}{G}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Cavalier of Flame" => s(
            &[
                "{1}{R}: Creatures you control get +1/+0 and gain haste until end of turn.",
                "When this creature enters, discard any number of cards, then draw that many cards.",
                "When this creature dies, it deals X damage to each opponent and each planeswalker they control, where X is the number of land cards in your graveyard.",
            ],
            |d, _| {
                let pump = vec![
                    Effect::PumpAll { who: Who::You, power: 1, toughness: 0 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE },
                ];
                activated(d, "{1}{R}", false, vec![], pump);
                on(d, When::Enters, vec![], vec![Effect::DiscardUpToThenDrawThatMany(u8::MAX)]);
                on(d, When::Dies, vec![], vec![gr(GrowPcEffect::DamageOpponentsAndTheirPlaneswalkersPerLandCard)]);
            },
        ),
        "Eladamri, Lord of Leaves" => s(
            &[
                "Other Elf creatures have forestwalk.",
                "Other Elves have shroud.",
            ],
            |d, _| d.gr_pc.other_elves_forestwalk_shroud = true,
        ),
        "Midnight Guard" => s(&["Whenever another creature enters, untap this creature."], |d, _| {
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                on(d, when, vec![], vec![Effect::UntapSelf]);
            }
        }),
        "Sunstrike Legionnaire" => s(
            &[
                "This creature doesn't untap during your untap step.",
                "Whenever another creature enters, untap this creature.",
                "{T}: Tap target creature with mana value 3 or less.",
            ],
            |d, _| {
                d.doesnt_untap = true;
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    on(d, when, vec![], vec![Effect::UntapSelf]);
                }
                activated(d, "", true, vec![Filter { max_mana_value: Some(3), ..CREATURE }], vec![Effect::Tap(0)]);
            },
        ),
        "Mirri's Guile" => s(
            &["At the beginning of your upkeep, you may look at the top three cards of your library, then put them back in any order."],
            |d, _| may(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::LookTopReorder(3)]),
        ),
        "Norwood Priestess" => s(
            &["{T}: You may put a green creature card from your hand onto the battlefield. Activate only during your turn, before attackers are declared."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![gr(GrowPcEffect::GreenCreatureFromHand)]);
                d.activated[n].your_turn_only = true;
                d.gr_pc.activate_before_attackers = true;
            },
        ),
        "Ouroboroid" => s(
            &["At the beginning of combat on your turn, put X +1/+1 counters on each creature you control, where X is this creature's power."],
            |d, _| on(d, When::BeginCombatYourTurn, vec![], vec![gr(GrowPcEffect::CountersOnYourCreaturesSourcePower)]),
        ),
        "Outcaster Trailblazer" => s(
            &[
                "When this creature enters, add one mana of any color.",
                "Whenever another creature you control with power 4 or greater enters, draw a card.",
                "Plot {2}{G}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::AddManaAnyColor]);
                on(d, When::AnotherCreatureYouControlEntersWithPowerAtLeast(4), vec![], vec![draw(1)]);
                let n = activated(d, "{2}{G}", false, vec![], vec![]);
                d.activated[n].plot = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Presence of Gond" => s(&["Enchant creature", "Enchanted creature has \"{T}: Create a 1/1 green Elf Warrior creature token.\""], |d, t| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            let n = activated(d, "", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }]);
            d.activated[n].granted_to_attached = true;
            d.activated[n].tap_attached = true; // {T}: the enchanted creature taps
        }),
        "Recruiter of the Guard" => s(
            &["When this creature enters, you may search your library for a creature card with toughness 2 or less, reveal it, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::GrPcCreatureToughnessAtMost(2), SearchTo::Hand)]),
        ),
        "Skyshroud Poacher" => s(&["{3}, {T}: Search your library for an Elf permanent card, put it onto the battlefield, then shuffle."], |d, _| {
            activated(d, "{3}", true, vec![], vec![search(SearchFor::GrPcPermanentSubtype("Elf"), SearchTo::Battlefield { tapped: false })]);
        }),
        "Spitebellows" => s(&["When this creature leaves the battlefield, it deals 6 damage to target creature.", "Evoke {1}{R}{R}"], |d, _| {
            on(d, When::LeavesBattlefield, vec![CREATURE], vec![damage(6, Recipient::Target(0))]);
            d.alt_cost = Some((ManaCost::parse("{1}{R}{R}").expect("cost"), 0));
            d.mana_ext.evoke = true;
            on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
        }),
        "Thundermane Dragon" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast creature spells with power 4 or greater from the top of your library. If you cast a creature spell this way, it gains haste until end of turn.",
            ],
            |d, _| d.gr_pc.top_creatures_power_four_haste = true, // looking at the top card is information only
        ),
        "Growing Rites of Itlimoc // Itlimoc, Cradle of the Sun" => s(
            &[
                "When Growing Rites of Itlimoc enters, look at the top four cards of your library. You may reveal a creature card from among them and put it into your hand. Put the rest on the bottom of your library in any order.",
                "At the beginning of your end step, if you control four or more creatures, transform Growing Rites of Itlimoc.",
                "Back: {T}: Add {G}.",
                "Back: {T}: Add {G} for each creature you control.",
            ],
            |d, _| {
                // "Any order" on the bottom: a random order (hidden cards; it plays the same).
                let creature = Pick::CreatureManaValueAtMost(u32::MAX);
                let look = Effect::LookAtTop { n: 4, pick: creature, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::Enters, vec![], vec![look]);
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::LpJControlCreaturesAtLeast(4), vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Itlimoc, Cradle of the Sun");
                b.mana = Some(ManaSource::of(&[Color::Green]));
                activated(b, "", true, vec![], vec![gr(GrowPcEffect::AddGreenPerCreatureYouControl)]);
            },
        ),
        "Codie, Vociferous Codex" => s(
            &[
                "You can't cast permanent spells.",
                "{4}, {T}: Add {W}{U}{B}{R}{G}. When you next cast a spell this turn, exile cards from the top of your library until you exile an instant or sorcery card with lesser mana value. Until end of turn, you may cast that card without paying its mana cost. Put each other card exiled this way on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.gr_pc.cant_cast_permanent_spells = true;
                // A mana ability (CR 605.1a) that also sets up the delayed trigger (CR 603.7).
                let mut effects: Vec<Effect> = Color::ALL.iter().map(|&color| Effect::AddMana { color, n: 1 }).collect();
                effects.push(gr(GrowPcEffect::CodieNextSpell));
                activated(d, "{4}", true, vec![], effects);
                // The delayed trigger, put on the stack as that spell is cast (game/gr_pc6.rs).
                on(d, When::Never, vec![], vec![gr(GrowPcEffect::CodieExileUntilLesser)]);
            },
        ),
        "Eladamri, Korvecdal" => s(
            &[
                "You may look at the top card of your library any time.",
                "You may cast creature spells from the top of your library.",
                "{G}, {T}, Tap two untapped creatures you control: Reveal a card from your hand or the top card of your library. If you reveal a creature card this way, put it onto the battlefield. Activate only during your turn.",
            ],
            |d, _| {
                // Looking at the top card is information only.
                d.top_spells_creatures = true;
                let n = activated(d, "{G}", true, vec![], vec![gr(GrowPcEffect::RevealCreatureFromHandOrTop)]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 2;
                d.activated[n].your_turn_only = true;
            },
        ),
        "Finale of Promise" => s(
            &["You may cast up to one target instant card and/or up to one target sorcery card from your graveyard each with mana value X or less without paying their mana costs. If a spell cast this way would be put into your graveyard, exile it instead. If X is 10 or more, copy each of those spells twice. You may choose new targets for the copies."],
            |d, _| {
                // Two slots of one "target" word: different cards, and of different card types.
                let card = Filter { mana_value_at_most_x: true, grpc_other_spell_type: true, ..GRAVEYARD_INSTANT_OR_SORCERY };
                let mut ability = Ability::new(vec![card, card], vec![gr(GrowPcEffect::FinaleCast)]);
                ability.min_targets = Some(0);
                d.spell = Some(ability);
            },
        ),
        "Stensian Sanguinist // Exsanguinate" => s(
            &["Whenever you attack, target creature gains deathtouch until end of turn. Whenever that creature deals combat damage to a player this combat, this creature becomes prepared."],
            |d, _| {
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Exsanguinate".into(),
                    cost: ManaCost::parse("{X}{B}{B}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![Effect::DrainX]),
                });
                let effects = vec![
                    Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH },
                    gr(GrowPcEffect::PrepareSourceWhenSlotHitsPlayer(0)),
                ];
                on(d, When::YouAttack, vec![CREATURE], effects);
            },
        ),
        "Studious First-Year // Rampant Growth" => s(&["This creature enters prepared."], |d, _| {
            d.prepare.card = true;
            d.prepare.enters_prepared = true;
            d.omen = Some(bolt_core::Omen {
                name: "Rampant Growth".into(),
                cost: ManaCost::parse("{1}{G}").expect("cost"),
                instant: false,
                spell: Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]),
            });
        }),
        _ => None,
    }
}

/// The cards this file scripts (one script per card: see `scripts::SCRIPT_FILES`).
pub const PG_GROW_R6_PC_SCRIPTED: &[&str] = &[
    "Raucous Theater",
    "Thundering Falls",
    "Horizon Canopy",
    "Waterlogged Grove",
    "Turbulent Fen",
    "Turbulent Springs",
    "Eumidian Hatchery",
    "Evendo, Waking Haven",
    "Pit of Offerings",
    "Manamorphose",
    "Rite of Flame",
    "Infernal Plunge",
    "Sacrifice",
    "Burnt Offering",
    "Simian Spirit Guide",
    "Twitching Doll",
    "Borne Upon a Wind",
    "Claim the Firstborn",
    "Collective Unconscious",
    "Daze",
    "Emerald Charm",
    "Witherbloom Charm",
    "Snap",
    "Snapback",
    "Strike It Rich",
    "Timetwister",
    "Shallow Grave",
    "Stinging Study",
    "Animist's Awakening",
    "Agonasaur Rex",
    "Anticausal Vestige",
    "Archaeomancer",
    "Scholar of the Ages",
    "Archmage of Echoes",
    "Cauldron of Essence",
    "Cavalier of Flame",
    "Eladamri, Lord of Leaves",
    "Midnight Guard",
    "Sunstrike Legionnaire",
    "Mirri's Guile",
    "Norwood Priestess",
    "Ouroboroid",
    "Outcaster Trailblazer",
    "Presence of Gond",
    "Recruiter of the Guard",
    "Skyshroud Poacher",
    "Spitebellows",
    "Thundermane Dragon",
    "Growing Rites of Itlimoc // Itlimoc, Cradle of the Sun",
    "Codie, Vociferous Codex",
    "Eladamri, Korvecdal",
    "Finale of Promise",
    "Stensian Sanguinist // Exsanguinate",
    "Studious First-Year // Rampant Growth",
];
