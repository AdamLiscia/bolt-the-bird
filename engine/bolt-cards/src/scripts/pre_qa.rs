//! NL Commander precons, lane QA: the unsupported cards of Corrupting Influence (onc), Temur Roar
//! (tdc), World Shaper (eoc), Sultai Arisen (tdc) and Breed Lethality (c16), card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/pre_qa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpAEffect;
use bolt_core::LpPbEffect;

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// Outlast {cost} (CR 702.107): {cost}, {T}: put a +1/+1 counter on this creature, as a sorcery.
fn outlast(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, true, vec![], vec![Effect::CountersSelf { n: 1 }]);
    d.activated[n].sorcery = true;
}

/// Vivid lands, as week_wa's: enters tapped with two charge counters; {T}: its color; {T}, remove a
/// charge counter: any color.
fn vivid(d: &mut CardDef, c: Color) {
    d.enters_tapped = true;
    d.zones.enters_with_kind_counters = 2;
    d.mana = Some(ManaSource::of(&Color::ALL));
    d.mana_ext.colored_removes_kind_counter = true;
    d.gr_pd.charge_free_color = Some(c as u8);
}

fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// Karoo lands, as lane A's Karoo: enters tapped, bounce an untapped `sub` or sacrifice it, {T}: {C}
/// plus `c`.
fn karoo(d: &mut CardDef, sub: &'static str, c: Color) {
    d.enters_tapped = true;
    on(
        d,
        When::Enters,
        vec![],
        vec![Effect::LaneLpA(LpAEffect::ReturnUntappedSubtypeOrSacrifice(sub))],
    );
    let colorless = ManaSource {
        colorless: true,
        ..ManaSource::default()
    };
    d.paid_mana = Some((ManaCost::default(), [colorless, ManaSource::of(&[c])]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Breed Lethality ----
        "Darksteel Ingot" => s(&["{T}: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Abzan Falconer" => s(
            &[
                "Outlast {W}",
                "Each creature you control with a +1/+1 counter on it has flying.",
            ],
            |d, _| {
                outlast(d, "{W}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::FLYING);
            },
        ),
        "Tuskguard Captain" => s(
            &[
                "Outlast {G}",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                outlast(d, "{G}");
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        // ---- Corrupting Influence ----
        "Blight Mamba" => s(&["Infect", "{1}{G}: Regenerate this creature."], |d, _| {
            d.infect = true;
            activated(d, "{1}{G}", false, vec![], vec![Effect::RegenerateSelf]);
        }),
        "Ichorclaw Myr" => s(
            &[
                "Infect",
                "Whenever this creature becomes blocked, it gets +2/+2 until end of turn.",
            ],
            |d, _| {
                d.infect = true;
                on(
                    d,
                    When::BecomesBlocked,
                    vec![],
                    vec![Effect::PumpSelf {
                        power: 2,
                        toughness: 2,
                    }],
                );
            },
        ),
        "Venomous Brutalizer" => s(
            &[
                "Toxic 3",
                "When this creature enters, you may pay {1}{G}. If you do, proliferate.",
            ],
            |d, _| {
                d.toxic = 3;
                let cost = ManaCost::parse("{1}{G}").expect("a mana cost");
                on(
                    d,
                    When::Enters,
                    vec![],
                    vec![Effect::MayPay(cost), Effect::Proliferate],
                );
            },
        ),
        "Caress of Phyrexia" => s(
            &["Target player draws three cards, loses 3 life, and gets three poison counters."],
            |d, _| {
                let p = Who::TargetPlayer(0);
                spell(
                    d,
                    vec![Filter::PLAYER],
                    vec![
                        Effect::Draw { who: p, n: 3 },
                        Effect::LoseLife { who: p, n: 3 },
                        Effect::PoisonCounters { who: p, n: 3 },
                    ],
                );
            },
        ),
        "Vulturous Zombie" => s(
            &["Whenever a card is put into an opponent's graveyard from anywhere, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::CardToOpponentsGraveyard, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Ikra Shidiqi, the Usurper" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, you gain life equal to that creature's toughness.",
                "Partner",
            ],
            |d, _| {
                let it = Filter { triggering: true, ..YOUR_CREATURE };
                on(d, When::YourCreatureDealsCombatDamageToPlayerIt, vec![it], vec![Effect::GainLifeSlotToughness(0)]);
                // "Partner" is deck building only (CR 702.124).
            },
        ),
        "Spitting Image" => s(&["Create a token that's a copy of target creature.", "Retrace"], |d, _| {
            let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
            spell(d, vec![CREATURE], vec![copy]);
            d.mana_ext.retrace = true;
        }),
        "Festercreep" => s(
            &[
                "This creature enters with a +1/+1 counter on it.",
                "{1}{B}, Remove a +1/+1 counter from this creature: All other creatures get -1/-1 until end of turn.",
            ],
            |d, _| {
                d.enters_counters = Some((1, Condition::Always));
                let shrink = Effect::PumpEachOtherCreature { power: -1, toughness: -1 };
                let n = activated(d, "{1}{B}", false, vec![], vec![shrink]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // Strive as Twinflame: one mode per number of targets (1 to 5), each {1}{G} more per extra.
        "Solidarity of Heroes" => s(
            &[
                "Strive \u{2014} This spell costs {1}{G} more to cast for each target beyond the first.",
                "Choose any number of target creatures. Double the number of +1/+1 counters on each of them.",
            ],
            |d, _| {
                d.modes = (1..=5u8)
                    .map(|k| Ability::new(vec![CREATURE; k as usize], (0..k).map(Effect::DoubleCounters).collect()))
                    .collect();
                d.mode_costs = ["{0}", "{1}{G}", "{2}{G}{G}", "{3}{G}{G}{G}", "{4}{G}{G}{G}{G}"]
                    .map(|c| ManaCost::parse(c).expect("cost"))
                    .to_vec();
            },
        ),
        // Storage counters are the land's own kind, as Crucible of the Spirit Dragon; X from 1 to
        // 10, one ability each, each {U} or {B} the player's choice when spent.
        "Dreadship Reef" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{1}, Remove X storage counters from this land: Add X mana in any combination of {U} and/or {B}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                for x in 1..=10usize {
                    let n = activated(d, "{1}", false, vec![], vec![Effect::AddManaEither(Color::Blue, Color::Black); x]);
                    d.activated[n].remove_kind_counters = x as i32;
                }
            },
        ),
        // ---- Round 3: lands ----
        "Vivid Crag" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {R}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::Red),
        ),
        "Vivid Marsh" => s(
            &[
                "This land enters tapped with two charge counters on it.",
                "{T}: Add {B}.",
                "{T}, Remove a charge counter from this land: Add one mana of any color.",
            ],
            |d, _| vivid(d, Color::Black),
        ),
        "Silverquill Campus" => s(&["This land enters tapped.", "{T}: Add {W} or {B}.", "{4}, {T}: Scry 1."], |d, _| {
            tapped_dual(d, Color::White, Color::Black);
            activated(d, "{4}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Woodland Stream" => s(&["This land enters tapped.", "{T}: Add {G} or {U}."], |d, _| {
            tapped_dual(d, Color::Green, Color::Blue);
        }),
        "Memorial to Genius" => s(
            &["This land enters tapped.", "{T}: Add {U}.", "{4}{U}, {T}, Sacrifice this land: Draw two cards."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let n = activated(d, "{4}{U}", true, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Mortuary Mire" => s(
            &[
                "This land enters tapped.",
                "When this land enters, you may put target creature card from your graveyard on top of your library.",
                "{T}: Add {B}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
            },
        ),
        "Shivan Gorge" => s(&["{T}: Add {C}.", "{2}{R}, {T}: Shivan Gorge deals 1 damage to each opponent."], |d, _| {
            colorless(d);
            activated(d, "{2}{R}", true, vec![], vec![damage(1, Recipient::EachOpponent)]);
        }),
        // ---- Round 3: artifacts and spells ----
        "Unstable Obelisk" => s(&["{T}: Add {C}.", "{7}, {T}, Sacrifice this artifact: Destroy target permanent."], |d, _| {
            colorless(d);
            let n = activated(d, "{7}", true, vec![PERMANENT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Dreamstone Hedron" => s(&["{T}: Add {C}{C}{C}.", "{3}, {T}, Sacrifice this artifact: Draw three cards."], |d, _| {
            colorless(d);
            d.mana_amount = 3;
            let n = activated(d, "{3}", true, vec![], vec![draw(3)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Fireshrieker" => s(&["Equipped creature has double strike.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::DOUBLE_STRIKE);
            equip(d, "{2}");
        }),
        // Living weapon as Kaldra Compleat; the half-life trigger as Quietus Spike.
        "Scytheclaw" => s(
            &[
                "Living weapon",
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature deals combat damage to a player, that player loses half their life, rounded up.",
                "Equip {3}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                let half = Effect::LaneLpPb(LpPbEffect::GrowLoseHalfLife(Who::OpponentThatPlayer));
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![half]);
                equip(d, "{3}");
            },
        ),
        "Blood Pact" => s(&["Target player draws two cards and loses 2 life."], |d, _| {
            let p = Who::TargetPlayer(0);
            spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: p, n: 2 }, Effect::LoseLife { who: p, n: 2 }]);
        }),
        // Every nonempty set of the three modes, one mode each (bit i: mode i), as Casualties of War.
        "Rain of Thorns" => s(
            &["Choose one or more \u{2014}", "\u{2022} Destroy target artifact.", "\u{2022} Destroy target enchantment.", "\u{2022} Destroy target land."],
            |d, _| {
                let none = Filter { players: false, creatures: false, planeswalkers: false, ..Filter::ANY };
                let kinds = [ARTIFACT, Filter { enchantments: true, ..none }, Filter { lands: true, ..none }];
                let sets = (1u32..8).map(|m| {
                    let chosen: Vec<Filter> = (0..3).filter(|i| m & (1 << i) != 0).map(|i| kinds[i]).collect();
                    let effects = (0..chosen.len() as u8).map(Effect::Destroy).collect();
                    Ability::new(chosen, effects)
                });
                modes(d, sets.collect());
            },
        ),
        "Throes of Chaos" => s(&["Cascade", "Retrace"], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            // The spell itself does nothing on resolution.
            spell(d, vec![], vec![]);
            d.mana_ext.retrace = true;
        }),
        "Bituminous Blast" => s(&["Cascade", "Bituminous Blast deals 4 damage to target creature."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
        }),
        // ---- Round 3: creatures ----
        "Broodmate Dragon" => s(&["When this creature enters, create a 4/4 red Dragon creature token with flying."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dragon, n: 1 }]);
        }),
        "Phyrexian Rager" => s(&["When this creature enters, you draw a card and you lose 1 life."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        "Phyrexian Gargantua" => s(&["When this creature enters, you draw two cards and you lose 2 life."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
        }),
        // Unearth as Perennial Behemoth.
        "First-Sphere Gargantua" => s(&["When this creature enters, you draw a card and you lose 1 life.", "Unearth {2}{B}"], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            let n = activated(d, "{2}{B}", false, vec![], vec![Effect::Unearth]);
            d.activated[n].from_graveyard = true;
            d.activated[n].sorcery = true;
        }),
        "Graveshifter" => s(
            &["Changeling", "When this creature enters, you may return target creature card from your graveyard to your hand."],
            |d, _| {
                d.changeling = true;
                may(d, When::Enters, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            },
        ),
        "Master Splicer" => s(
            &["When this creature enters, create a 3/3 colorless Phyrexian Golem artifact creature token.", "Golems you control get +1/+1."],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.golem, n: 1 }]);
                // Master Splicer is no Golem, so "other" changes nothing.
                lord(d, "Golem");
            },
        ),
        "Suspicious Bookcase" => s(&["{3}, {T}: Target creature can't be blocked this turn."], |d, _| {
            activated(d, "{3}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
        }),
        // ---- Round 3: more ----
        "Coral Atoll" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you return an untapped Island you control to its owner's hand.",
                "{T}: Add {C}{U}.",
            ],
            |d, _| karoo(d, "Island", Color::Blue),
        ),
        "Jungle Basin" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you return an untapped Forest you control to its owner's hand.",
                "{T}: Add {C}{G}.",
            ],
            |d, _| karoo(d, "Forest", Color::Green),
        ),
        "Sporemound" => s(&["Landfall \u{2014} Whenever a land you control enters, create a 1/1 green Saproling creature token."], |d, t| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
        }),
        "Seer's Sundial" => s(&["Landfall \u{2014} Whenever a land you control enters, you may pay {2}. If you do, draw a card."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::MayPay(ManaCost::parse("{2}").expect("cost")), draw(1)]);
        }),
        // Quest counters are its own kind, as Khalni Heart Expedition.
        "Ior Ruin Expedition" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, you may put a quest counter on this enchantment.",
                "Remove three quest counters from this enchantment and sacrifice it: Draw two cards.",
            ],
            |d, _| {
                may(d, When::LandYouControlEnters, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", false, vec![], vec![draw(2)]);
                d.activated[n].remove_kind_counters = 3;
                d.activated[n].sacrifice_self = true;
            },
        ),
        // "That player": the entering permanent's controller (`StackItem::about`, game/seats.rs).
        "Blood Seeker" => s(&["Whenever a creature an opponent controls enters, you may have that player lose 1 life."], |d, _| {
            may(d, When::CreatureOpponentControlsEnters, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 1 }]);
        }),
        "Nightshade Harvester" => s(
            &["Whenever a land an opponent controls enters, that player loses 1 life. Put a +1/+1 counter on this creature."],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::OpponentThatPlayer, n: 1 };
                on(d, When::LandOpponentControlsEnters, vec![], vec![lose, Effect::CountersSelf { n: 1 }]);
            },
        ),
        // Ascend and the blessing gate as Arch of Orazca.
        "Orazca Relic" => s(
            &[
                "Ascend",
                "{T}: Add {C}.",
                "{T}, Sacrifice this artifact: You gain 3 life and draw a card. Activate only if you have the city's blessing.",
            ],
            |d, _| {
                d.ascend = true;
                colorless(d);
                let n = activated(d, "", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lpa_only_if = Some(Condition::YouHaveCitysBlessing);
            },
        ),
        "Hex" => s(&["Destroy six target creatures."], |d, _| {
            d.mana_ext.w4c_bugs18.leaves_at_once = true;
            spell(d, vec![CREATURE; 6], (0..6).map(Effect::Destroy).collect());
        }),
        "Peel from Reality" => s(
            &["Return target creature you control and target creature you don't control to their owners' hands."],
            |d, _| {
                d.mana_ext.w4c_bugs18.leaves_at_once = true;
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bounce(0), Effect::Bounce(1)]);
            },
        ),
        "Spatial Contortion" => s(&["Target creature gets +3/-3 until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: -3 }]);
        }),
        // The kicked-only draw as an intervening "if" on the spell (`StopUnlessCondition`).
        "Into the Roil" => s(
            &["Kicker {1}{U}", "Return target nonland permanent to its owner's hand. If this spell was kicked, draw a card."],
            |d, _| {
                d.kicker = ManaCost::parse("{1}{U}");
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                let mut a = Ability::new(vec![nonland], vec![Effect::Bounce(0), Effect::StopUnlessCondition, draw(1)]);
                a.condition = Some(Condition::Kicked);
                d.spell = Some(a);
            },
        ),
        "Earthquake" => s(&["Earthquake deals X damage to each creature without flying and each player."], |d, _| {
            let creatures = Effect::DamageX { to: Recipient::EachCreature { without_flying: true } };
            spell(d, vec![], vec![creatures, Effect::DamageX { to: Recipient::EachPlayer }]);
        }),
        // Dash as week_wa's.
        "Kolaghan, the Storm's Fury" => s(
            &["Whenever a Dragon you control attacks, creatures you control get +1/+0 until end of turn.", "Dash {3}{B}{R}"],
            |d, _| {
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                on(d, When::SubtypeYouControlAttacks("Dragon"), vec![], vec![pump]);
                d.alt_cost = Some((ManaCost::parse("{3}{B}{R}").expect("cost"), 0));
                d.mana_ext.dash = true;
            },
        ),
        "Ojutai, Soul of Winter" => s(
            &["Whenever a Dragon you control attacks, tap target nonland permanent an opponent controls. That permanent doesn't untap during its controller's next untap step."],
            |d, _| on(d, When::SubtypeYouControlAttacks("Dragon"), vec![OPP_NONLAND], vec![Effect::TapFreeze(0)]),
        ),
        "Simic Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Target creature gets +3/+3 until end of turn.",
                "\u{2022} Permanents you control gain hexproof until end of turn.",
                "\u{2022} Return target creature to its owner's hand.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Pump { slot: 0, power: 3, toughness: 3 }]),
                        Ability::new(vec![], vec![Effect::GrantAllPermanentsYouControl(Keywords::HEXPROOF)]),
                        Ability::new(vec![CREATURE], vec![Effect::Bounce(0)]),
                    ],
                );
            },
        ),
        // The sacrifice cost as Flesh-Eater Imp.
        "Phyrexian Ghoul" => s(&["Sacrifice a creature: This creature gets +2/+2 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            d.activated[n].sacrifice_creature = true;
        }),
        "Yavimaya Elder" => s(
            &[
                "When this creature dies, you may search your library for up to two basic land cards, reveal them, put them into your hand, then shuffle.",
                "{2}, Sacrifice this creature: Draw a card.",
            ],
            |d, _| {
                let two = Effect::Search { what: SearchFor::BasicLand, to: SearchTo::Hand, n: 2, kicked_n: None };
                may(d, When::Dies, vec![], vec![two]);
                let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Molimo, Maro-Sorcerer" => s(&["Molimo's power and toughness are each equal to the number of lands you control."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::PerLandYouControl));
        }),
        "Sharktocrab" => s(
            &[
                "{2}{G}{U}: Adapt 1.",
                "Whenever one or more +1/+1 counters are put on this creature, tap target creature an opponent controls. That creature doesn't untap during its controller's next untap step.",
            ],
            |d, _| {
                activated(d, "{2}{G}{U}", false, vec![], vec![Effect::AdaptSelf(1)]);
                on(d, When::PlusCountersPutOnThis, vec![OPP_CREATURE], vec![Effect::TapFreeze(0)]);
            },
        ),
        "Soul of New Phyrexia" => s(
            &[
                "{5}: Permanents you control gain indestructible until end of turn.",
                "{5}, Exile this card from your graveyard: Permanents you control gain indestructible until end of turn.",
            ],
            |d, _| {
                let all = Effect::GrantAllPermanentsYouControl(Keywords::INDESTRUCTIBLE);
                activated(d, "{5}", false, vec![], vec![all]);
                let n = activated(d, "{5}", false, vec![], vec![all]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // Storage counters are the land's own kind, as Crucible of the Spirit Dragon; "any number"
        // from 1 to 10, one ability each.
        "Mage-Ring Network" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{T}, Remove any number of storage counters from this land: Add {C} for each storage counter removed this way.",
            ],
            |d, _| {
                colorless(d);
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                for x in 1..=10u8 {
                    let n = activated(d, "", true, vec![], vec![Effect::AddColorless(x)]);
                    d.activated[n].remove_kind_counters = x as i32;
                }
            },
        ),
        // The triggering spell is the trigger's `extra` (as Passionate Archaeologist).
        "Kaervek the Merciless" => s(
            &["Whenever an opponent casts a spell, Kaervek deals damage equal to that spell's mana value to any target."],
            |d, _| on(d, When::OpponentCasts, vec![Filter::ANY], vec![Effect::DamageEqualExtrasManaValue(0)]),
        ),
        "Loyal Apprentice" => s(
            &["Lieutenant \u{2014} At the beginning of combat on your turn, if you control your commander, create a 1/1 colorless Thopter artifact creature token with flying. That token gains haste until end of turn."],
            |d, t| {
                let thopter = Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 };
                conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![], vec![thopter, Effect::GrantCreated(Keywords::HASTE)]);
            },
        ),
        "Mirrorpool" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {C}.",
                "{2}{C}, {T}, Sacrifice this land: Copy target instant or sorcery spell you control. You may choose new targets for the copy.",
                "{4}{C}, {T}, Sacrifice this land: Create a token that's a copy of target creature you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                colorless(d);
                let yours = Filter { spell_instant_or_sorcery: true, controller: Controller::You, ..SPELL };
                let n = activated(d, "{2}{C}", true, vec![yours], vec![Effect::CopyTargetSpellYouControl { slot: 0, permanent: false }]);
                d.activated[n].sacrifice_self = true;
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                let n = activated(d, "{4}{C}", true, vec![YOUR_CREATURE], vec![copy]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Teneb, the Harvester" => s(
            &["Whenever Teneb deals combat damage to a player, you may pay {2}{B}. If you do, put target creature card from a graveyard onto the battlefield under your control."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{2}{B}").expect("cost"));
                on(d, When::DealsCombatDamageToPlayer, vec![graveyard_cards(true, Controller::Any)], vec![pay, Effect::Reanimate(0)]);
            },
        ),
        "Dark-Dweller Oracle" => s(
            &["{1}, Sacrifice a creature: Exile the top card of your library. You may play that card this turn."],
            |d, _| {
                let n = activated(d, "{1}", false, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                d.activated[n].sacrifice_creature = true;
            },
        ),
        _ => None,
    }
}

pub const PRE_QA_SCRIPTED: &[&str] = &[
    "Darksteel Ingot",
    "Abzan Falconer",
    "Tuskguard Captain",
    "Blight Mamba",
    "Ichorclaw Myr",
    "Venomous Brutalizer",
    "Caress of Phyrexia",
    "Vulturous Zombie",
    "Ikra Shidiqi, the Usurper",
    "Spitting Image",
    "Festercreep",
    "Solidarity of Heroes",
    "Dreadship Reef",
    "Vivid Crag",
    "Vivid Marsh",
    "Silverquill Campus",
    "Woodland Stream",
    "Memorial to Genius",
    "Mortuary Mire",
    "Shivan Gorge",
    "Unstable Obelisk",
    "Dreamstone Hedron",
    "Fireshrieker",
    "Scytheclaw",
    "Blood Pact",
    "Rain of Thorns",
    "Throes of Chaos",
    "Bituminous Blast",
    "Broodmate Dragon",
    "Phyrexian Rager",
    "Phyrexian Gargantua",
    "First-Sphere Gargantua",
    "Graveshifter",
    "Master Splicer",
    "Suspicious Bookcase",
    "Coral Atoll",
    "Jungle Basin",
    "Sporemound",
    "Seer's Sundial",
    "Ior Ruin Expedition",
    "Blood Seeker",
    "Nightshade Harvester",
    "Orazca Relic",
    "Hex",
    "Peel from Reality",
    "Spatial Contortion",
    "Into the Roil",
    "Earthquake",
    "Kolaghan, the Storm's Fury",
    "Ojutai, Soul of Winter",
    "Simic Charm",
    "Phyrexian Ghoul",
    "Yavimaya Elder",
    "Molimo, Maro-Sorcerer",
    "Sharktocrab",
    "Soul of New Phyrexia",
    "Mage-Ring Network",
    "Kaervek the Merciless",
    "Loyal Apprentice",
    "Mirrorpool",
    "Teneb, the Harvester",
    "Dark-Dweller Oracle",
];
