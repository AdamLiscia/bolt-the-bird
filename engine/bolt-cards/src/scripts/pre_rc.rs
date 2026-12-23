//! NL Commander precons, lane RC: the commanders of precons the live engine can't play because the
//! commander is unsupported (round 9 list), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/pre_rc.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

/// A static "+P/+T and keywords" for `scope`, as pg_lp_u's anthem.
fn anthem(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, scope, false, keywords);
    let st = d.statics.last_mut().expect("just added");
    st.power = power;
    st.toughness = toughness;
}

/// A tapped dual land.
fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Emmara, Soul of the Accord" => s(
            &["Whenever Emmara becomes tapped, create a 1/1 white Soldier creature token with lifelink."],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 1 };
                on(d, When::BecomesTapped, vec![], vec![soldier]);
            },
        ),
        // One trigger per attacking creature, as Search the Premises.
        "Isperia, Supreme Judge" => s(
            &["Whenever a creature attacks you or a planeswalker you control, you may draw a card."],
            |d, _| may(d, When::LpNCreatureAttacksYou, vec![], vec![draw(1)]),
        ),
        "Temmet, Naktamun's Will" => s(
            &[
                "Whenever you attack, draw a card, then discard a card.",
                "Whenever you draw a card, Zombies you control get +1/+1 until end of turn.",
            ],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![draw(1), Effect::Discard { who: Who::You, n: 1 }]);
                let pump = Effect::PumpYourSubtypeEot { sub: "Zombie", power: 1, toughness: 1 };
                on(d, When::YouDraw, vec![], vec![pump]);
            },
        ),
        // The victim's power is the item's amount, as Altar of Dementia.
        "Ghoulcaller Gisa" => s(
            &["{B}, {T}, Sacrifice another creature: Create X 2/2 black Zombie creature tokens, where X is the sacrificed creature's power."],
            |d, t| {
                let n = activated(d, "{B}", true, vec![], vec![Effect::CreateTokensAmount { def: t.zombie }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        // ---- the four decks' missing cards ----
        "Collective Blessing" => s(&["Creatures you control get +3/+3."], |d, _| {
            anthem(d, Scope::YourCreatures, 3, 3, Keywords::NONE)
        }),
        "Dictate of Heliod" => s(&["Creatures you control get +2/+2."], |d, _| {
            anthem(d, Scope::YourCreatures, 2, 2, Keywords::NONE)
        }),
        "True Conviction" => s(&["Creatures you control have double strike and lifelink."], |d, _| {
            anthem(d, Scope::YourCreatures, 0, 0, Keywords::DOUBLE_STRIKE.with(Keywords::LIFELINK))
        }),
        // An enchantment: "creatures you control with flying" are all the others.
        "Favorable Winds" => s(&["Creatures you control with flying get +1/+1."], |d, _| {
            anthem(d, Scope::OtherYourFliers, 1, 1, Keywords::NONE)
        }),
        "Thunderclap Wyvern" => s(&["Other creatures you control with flying get +1/+1."], |d, _| {
            anthem(d, Scope::OtherYourFliers, 1, 1, Keywords::NONE)
        }),
        // An enchantment: "Zombies you control" are all the others.
        "Liliana's Mastery" => s(
            &[
                "Zombies you control get +1/+1.",
                "When this enchantment enters, create two 2/2 black Zombie creature tokens.",
            ],
            |d, t| {
                anthem(d, Scope::OtherYourSubtype("Zombie"), 1, 1, Keywords::NONE);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 2 }]);
            },
        ),
        "Skyscanner" => s(&["When this creature enters, draw a card."], |d, _| on(d, When::Enters, vec![], vec![draw(1)])),
        "Jade Mage" => s(&["{2}{G}: Create a 1/1 green Saproling creature token."], |d, t| {
            activated(d, "{2}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
        }),
        "Elfhame Palace" => s(&["This land enters tapped.", "{T}: Add {G} or {W}."], |d, _| {
            tapped_dual(d, Color::Green, Color::White)
        }),
        "Tranquil Expanse" => s(&["This land enters tapped.", "{T}: Add {G} or {W}."], |d, _| {
            tapped_dual(d, Color::Green, Color::White)
        }),
        "Coastal Tower" => s(&["This land enters tapped.", "{T}: Add {W} or {U}."], |d, _| {
            tapped_dual(d, Color::White, Color::Blue)
        }),
        "Champion of the Perished" => s(
            &["Whenever another Zombie you control enters, put a +1/+1 counter on this creature."],
            |d, _| on(d, When::AnotherYouControlEntersWithSubtype("Zombie"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Wayward Servant" => s(
            &["Whenever another Zombie you control enters, each opponent loses 1 life and you gain 1 life."],
            |d, _| {
                let drain = vec![
                    Effect::LoseLife { who: Who::EachOpponent, n: 1 },
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::AnotherYouControlEntersWithSubtype("Zombie"), vec![], drain);
            },
        ),
        // An enchantment: "a nontoken creature you control" is always another.
        "Open the Graves" => s(
            &["Whenever a nontoken creature you control dies, create a 2/2 black Zombie creature token."],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![zombie]);
            },
        ),
        "Mire Triton" => s(
            &["When this creature enters, mill two cards and you gain 2 life."],
            |d, _| {
                let effects = vec![Effect::Mill { who: Who::You, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Absorb" => s(&["Counter target spell. You gain 3 life."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::GainLife { who: Who::You, n: 3 }])
        }),
        "Infernal Idol" => s(&["{T}: Add {B}.", "{1}{B}{B}, {T}, Sacrifice this artifact: You draw two cards and lose 2 life."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Black]));
            let n = activated(d, "{1}{B}{B}", true, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Remorseful Cleric" => s(&["Sacrifice this creature: Exile target player's graveyard."], |d, _| {
            let n = activated(d, "", false, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Moorland Haunt" => s(
            &["{T}: Add {C}.", "{W}{U}, {T}, Exile a creature card from your graveyard: Create a 1/1 white Spirit creature token with flying."],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{W}{U}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
                d.activated[n].exile_creature_card = true;
            },
        ),
        // "One or both": each mode alone, or both together (CR 700.2), as Overwhelming Surge.
        "Crush Contraband" => s(
            &["Choose one or both \u{2014}", "\u{2022} Exile target artifact.", "\u{2022} Exile target enchantment."],
            |d, _| {
                let enchantment = Filter { artifacts: false, enchantments: true, ..ARTIFACT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Exile(0)]),
                        Ability::new(vec![enchantment], vec![Effect::Exile(0)]),
                        Ability::new(vec![ARTIFACT, enchantment], vec![Effect::Exile(0), Effect::Exile(1)]),
                    ],
                )
            },
        ),
        "Overwhelming Instinct" => s(&["Whenever you attack with three or more creatures, draw a card."], |d, _| {
            on(d, When::YouAttackWithAtLeast(3), vec![], vec![draw(1)])
        }),
        // Lieutenant as Loyal Subordinate's.
        "Loyal Guardian" => s(
            &["Lieutenant \u{2014} At the beginning of combat on your turn, if you control your commander, put a +1/+1 counter on each creature you control."],
            |d, _| conditional(d, When::BeginCombatYourTurn, Condition::ControlCommander, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
        ),
        "Warden of Evos Isle" => s(&["Creature spells with flying you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.flying_creature_spell_discount = 1;
        }),
        // Swampcycling as Troll of Khazad-dum's.
        "Twisted Abomination" => s(&["{B}: Regenerate this creature.", "Swampcycling {2}"], |d, _| {
            activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::Subtype("Swamp"), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Moan of the Unhallowed" => s(&["Create two 2/2 black Zombie creature tokens.", "Flashback {5}{B}{B}"], |d, t| {
            d.flashback = ManaCost::parse("{5}{B}{B}");
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.zombie, n: 2 }]);
        }),
        "Scatter the Seeds" => s(&["Convoke", "Create three 1/1 green Saproling creature tokens."], |d, t| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 3 }]);
        }),
        "Cemetery Reaper" => s(
            &["Other Zombie creatures you control get +1/+1.", "{2}{B}, {T}: Exile target creature card from a graveyard. Create a 2/2 black Zombie creature token."],
            |d, t| {
                lord(d, "Zombie");
                let card = graveyard_cards(true, Controller::Any);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                activated(d, "{2}{B}", true, vec![card], vec![Effect::Exile(0), zombie]);
            },
        ),
        "Devouring Light" => s(&["Convoke", "Exile target attacking or blocking creature."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![Filter { lpo_attacking_or_blocking: true, ..CREATURE }], vec![Effect::Exile(0)]);
        }),
        // Banishing Light's exile, as Grasp of Fate's.
        "Conclave Tribunal" => s(
            &["Convoke", "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."],
            |d, _| {
                d.mana_ext.convoke = true;
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Rootborn Defenses" => s(
            &["Populate. Creatures you control gain indestructible until end of turn."],
            |d, _| {
                let indestructible = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
                spell(d, vec![], vec![Effect::Populate, indestructible]);
            },
        ),
        // An enchantment: "a creature you control" is always another.
        "Valor in Akros" => s(
            &["Whenever a creature you control enters, creatures you control get +1/+1 until end of turn."],
            |d, _| on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]),
        ),
        "Accursed Duneyard" => s(
            &["{T}: Add {C}.", "{2}, {T}: Regenerate target Shade, Skeleton, Specter, Spirit, Vampire, Wraith, or Zombie."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let kinds = &["Shade", "Skeleton", "Specter", "Spirit", "Vampire", "Wraith", "Zombie"];
                let target = Filter { subtypes_any: kinds, ..CREATURE };
                activated(d, "{2}", true, vec![target], vec![Effect::Regenerate(0)]);
            },
        ),
        // "Another Zombie you control dies" as Tegwyll's (The Great Goblin's lane PB trigger).
        "Plague Belcher" => s(
            &[
                "When this creature enters, put two -1/-1 counters on target creature you control.",
                "Whenever another Zombie you control dies, each opponent loses 1 life.",
            ],
            |d, _| {
                let yours = Filter { controller: Controller::You, ..CREATURE };
                on(d, When::Enters, vec![yours], vec![Effect::LaneLpPa(LpPaEffect::MinusCounters { slot: 0, n: 2 })]);
                d.lp_pb.another_dies_subtypes = Some(&["Zombie"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }]);
            },
        ),
        // It has flying: "this or another creature you control with flying" is any such creature.
        "Archon of Redemption" => s(
            &["Whenever this creature or another creature you control with flying enters, you may gain life equal to that creature's power."],
            |d, _| {
                let it = Filter { triggering: true, ..CREATURE };
                may(d, When::CreatureWithFlyingYouControlEnters, vec![it], vec![Effect::GainLifeSlotPower(0)]);
            },
        ),
        "Binding Mummy" => s(
            &["Whenever another Zombie you control enters, you may tap target artifact or creature."],
            |d, _| {
                let target = Filter { creatures: true, ..ARTIFACT };
                may(d, When::AnotherYouControlEntersWithSubtype("Zombie"), vec![target], vec![Effect::Tap(0)]);
            },
        ),
        "Eternal Taskmaster" => s(
            &[
                "This creature enters tapped.",
                "Whenever this creature attacks, you may pay {2}{B}. If you do, return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let card = graveyard_cards(true, Controller::You);
                let pay = Effect::MayPay(ManaCost::parse("{2}{B}").expect("cost"));
                on(d, When::Attacks, vec![card], vec![pay, Effect::Bounce(0)]);
            },
        ),
        // Printed a Zombie: "Zombie creatures you control" are it and the other Zombies.
        "Undead Warchief" => s(
            &["Zombie spells you cast cost {1} less to cast.", "Zombie creatures you control get +2/+1."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Zombie", 1));
                anthem(d, Scope::This, 2, 1, Keywords::NONE);
                anthem(d, Scope::OtherYourSubtype("Zombie"), 2, 1, Keywords::NONE);
            },
        ),
        "Trostani Discordant" => s(
            &[
                "Other creatures you control get +1/+1.",
                "When Trostani enters, create two 1/1 white Soldier creature tokens with lifelink.",
                "At the beginning of your end step, each player gains control of all creatures they own.",
            ],
            |d, t| {
                anthem(d, Scope::OtherYourCreatures, 1, 1, Keywords::NONE);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 2 }]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::CreaturesToOwners]);
            },
        ),
        // Plainscycling as Troll of Khazad-dum's Swampcycling; Eternalize as pg_b's and pg_t7's.
        "Timeless Dragon" => s(&["Plainscycling {2}", "Eternalize {2}{W}{W}"], |d, _| {
            let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::Subtype("Plains"), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
            renew(d, "{2}{W}{W}", vec![], vec![Effect::EternalizeSelf]);
        }),
        "Lazotep Chancellor" => s(
            &["Whenever you discard a card, you may pay {1}. If you do, amass Zombies 2."],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let amass = Effect::Amass { subtype: "Zombie", n: 2, def: t.grown("zombie_army") };
                on(d, When::YouDiscard, vec![], vec![pay, amass]);
            },
        ),
        // As Volrath's Stronghold, for Zombie cards (Kindred ones included).
        "Unholy Grotto" => s(&["{T}: Add {C}.", "{B}, {T}: Put target Zombie card from your graveyard on top of your library."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(false, Controller::You) };
            activated(d, "{B}", true, vec![zombie], vec![Effect::ToLibrary(0, true)]);
        }),
        "Liliana's Reaver" => s(
            &["Whenever this creature deals combat damage to a player, that player discards a card and you create a tapped 2/2 black Zombie creature token."],
            |d, t| {
                let discard = Effect::Discard { who: Who::OpponentThatPlayer, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![discard, Effect::LaneLpPa(LpPaEffect::TokenTapped(t.zombie))]);
            },
        ),
        // Gift a card on an instant, as Wear Down (blc_c): "kicked" for nothing to promise it.
        "Consumed by Greed" => s(
            &[
                "Gift a card",
                "Target opponent sacrifices a creature with the greatest power among creatures they control. If the gift was promised, return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                d.kicker = Some(ManaCost::default());
                let sac = Effect::SacrificeGreatestPower(Who::TargetPlayer(0));
                spell(d, vec![opponent], vec![sac]);
                let card = graveyard_cards(true, Controller::You);
                d.kicked_spell = Some(Ability::new(vec![opponent, card], vec![Effect::GiftCard, sac, Effect::Bounce(1)]));
            },
        ),
        // Riddlekeeper's trigger: its `about` (more than two players) is the attacker's controller,
        // "that creature's controller" (game/lp_n.rs); two players, the one opponent.
        "Marchesa's Decree" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "Whenever a creature attacks you or a planeswalker you control, that creature's controller loses 1 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                on(d, When::LpNCreatureAttacksYou, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 1 }]);
            },
        ),
        // Aftermath as Claim // Fame's (week_wa).
        "Never // Return" => s(
            &[
                "Destroy target creature or planeswalker.",
                "Split: Aftermath",
                "Split: Exile target card from a graveyard. Create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0)]);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                omen(d, Ability::new(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0), zombie]));
                d.aftermath = true;
            },
        ),
        // The fliers as Henrika's "creatures you control with flying" pump.
        "Rally of Wings" => s(
            &["Untap all creatures you control. Creatures you control with flying get +2/+2 until end of turn."],
            |d, _| {
                let pump = Effect::PumpYoursWithAnyKeyword { keywords: Keywords::FLYING, power: 2, toughness: 2 };
                spell(d, vec![], vec![Effect::UntapCreaturesYouControl, pump]);
            },
        ),
        _ => None,
    }
}

pub const PRE_RC_SCRIPTED: &[&str] = &[
    "Emmara, Soul of the Accord",
    "Isperia, Supreme Judge",
    "Temmet, Naktamun's Will",
    "Ghoulcaller Gisa",
    "Collective Blessing",
    "Dictate of Heliod",
    "True Conviction",
    "Favorable Winds",
    "Thunderclap Wyvern",
    "Liliana's Mastery",
    "Skyscanner",
    "Jade Mage",
    "Elfhame Palace",
    "Tranquil Expanse",
    "Coastal Tower",
    "Champion of the Perished",
    "Wayward Servant",
    "Open the Graves",
    "Mire Triton",
    "Absorb",
    "Infernal Idol",
    "Remorseful Cleric",
    "Moorland Haunt",
    "Crush Contraband",
    "Overwhelming Instinct",
    "Loyal Guardian",
    "Warden of Evos Isle",
    "Twisted Abomination",
    "Moan of the Unhallowed",
    "Scatter the Seeds",
    "Cemetery Reaper",
    "Devouring Light",
    "Conclave Tribunal",
    "Rootborn Defenses",
    "Valor in Akros",
    "Accursed Duneyard",
    "Plague Belcher",
    "Archon of Redemption",
    "Binding Mummy",
    "Eternal Taskmaster",
    "Undead Warchief",
    "Trostani Discordant",
    "Timeless Dragon",
    "Lazotep Chancellor",
    "Unholy Grotto",
    "Liliana's Reaver",
    "Consumed by Greed",
    "Marchesa's Decree",
    "Never // Return",
    "Rally of Wings",
];
