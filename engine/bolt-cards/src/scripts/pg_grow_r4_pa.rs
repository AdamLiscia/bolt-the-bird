//! pool-grow round 4, lane PA: the cards grown into the CMD pool in round 4
//! (assets/CMD_oracle_ext.json; grow_rounds.json[3]). Tests: tests/pg_grow_r4_pa.rs. Engine
//! pieces: bolt-core/src/game/lp_pa.rs (`LpPaEffect`, `LpPaState`).
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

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

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Angel of Despair" => s(&["When this creature enters, destroy target permanent."], |d, _| {
            on(d, When::Enters, vec![PERMANENT], vec![Effect::Destroy(0)]);
        }),
        "Void Rend" => s(&["This spell can't be countered.", "Destroy target nonland permanent."], |d, _| {
            d.uncounterable = true;
            spell(d, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0)]);
        }),
        "Spellbook" => s(&["You have no maximum hand size."], |d, _| d.no_max_hand_size = true),
        "Dragonlord's Servant" => s(&["Dragon spells you cast cost {1} less to cast."], |d, _| {
            d.mana_ext.subtype_spell_discount = Some(("Dragon", 1));
        }),
        "Draconic Lore" => s(&["This spell costs {2} less to cast if you control a Dragon.", "Draw three cards."], |d, _| {
            d.reduction = Some(Reduction::IfYouControl("Dragon".into(), 2));
            spell(d, vec![], vec![draw(3)]);
        }),
        "Reprieve" => s(&["Return target spell to its owner's hand.", "Draw a card."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::BounceSpellOrPermanent(0), draw(1)]);
        }),
        "Kraum, Ludevic's Opus" => s(&["Whenever an opponent casts their second spell each turn, draw a card.", "Partner"], |d, _| {
            on(d, When::OpponentCastsSecondSpell, vec![], vec![draw(1)]);
            // "Partner" is deck building only (CR 702.124).
        }),
        "Two-Headed Hellkite" => s(&["Whenever this creature attacks, draw two cards."], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(2)]);
        }),
        "Sarkhan's Triumph" => s(&["Search your library for a Dragon creature card, reveal it, put it into your hand, then shuffle."], |d, _| {
            spell(d, vec![], vec![search(SearchFor::LpPaSubtypeCreature("Dragon"), SearchTo::Hand)]);
        }),
        "Flood of Recollection" => s(
            &["Return target instant or sorcery card from your graveyard to your hand. Exile Flood of Recollection."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Bounce(0), Effect::ExileSourceSpell]);
            },
        ),
        "Bitter Reunion" => s(
            &[
                "When this enchantment enters, you may discard a card. If you do, draw two cards.",
                "{1}, Sacrifice this enchantment: Creatures you control gain haste until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::MayDiscardToDrawN(2)]);
                let n = activated(d, "{1}", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::HASTE }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Relic of Sauron" => s(
            &["{T}: Add two mana in any combination of {U}, {B}, and/or {R}.", "{3}, {T}: Draw two cards, then discard a card."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black, Color::Red]));
                d.mana_amount = 2;
                activated(d, "{3}", true, vec![], vec![draw(2), discard(1)]);
            },
        ),
        "Bogardan Hellkite" => s(
            &["When this creature enters, it deals 5 damage divided as you choose among any number of targets."],
            |d, _| {
                // "Any number": up to five targets, each dealt at least 1 (as Chandra's -4).
                let mut divided = up_to(vec![Filter::ANY; 5], vec![Effect::DividedDamage]);
                divided.divide = 5;
                d.triggers.push(Trigger { when: When::Enters, ability: divided });
            },
        ),
        "Dragonlord Atarka" => s(
            &["When Dragonlord Atarka enters, it deals 5 damage divided as you choose among any number of target creatures and/or planeswalkers your opponents control."],
            |d, _| {
                let theirs = Filter { players: false, ..Filter::ANY.controlled_by(Controller::Opponent) };
                let mut divided = up_to(vec![theirs; 5], vec![Effect::DividedDamage]);
                divided.divide = 5;
                d.triggers.push(Trigger { when: When::Enters, ability: divided });
            },
        ),
        "Unclaimed Territory" => s(
            &[
                "As this land enters, choose a creature type.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a creature spell of the chosen type.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.any_color_for_chosen_type = true;
            },
        ),
        "Restoration Seminar" => s(
            &["Return target nonland permanent card from your graveyard to the battlefield.", "Paradigm"],
            |d, _| {
                let card = Filter { permanent_cards: true, nonland_cards: true, ..graveyard_cards(false, Controller::You) };
                spell(d, vec![card], vec![Effect::Reanimate(0)]);
                d.paradigm = true;
            },
        ),
        "Korlessa, Scale Singer" => s(
            &["You may look at the top card of your library any time.", "You may cast Dragon spells from the top of your library."],
            |d, _| d.top_spells_subtype = Some("Dragon"),
        ),
        "Ancient Silver Dragon" => s(
            &["Whenever this creature deals combat damage to a player, roll a d20. Draw cards equal to the result. You have no maximum hand size for the rest of the game."],
            |d, _| {
                // "For the rest of the game": an emblem's effect (it outlasts the Dragon).
                let effects = vec![lane(LpPaEffect::RollDieDraw(20)), Effect::Emblem(EmblemKind::NoMaxHandSize)];
                on(d, When::DealsCombatDamageToPlayer, vec![], effects);
            },
        ),
        "Painful Truths" => s(
            &["Converge \u{2014} You draw X cards and lose X life, where X is the number of colors of mana spent to cast this spell."],
            |d, _| spell(d, vec![], vec![lane(LpPaEffect::ConvergeDrawLose)]),
        ),
        "Thrakkus the Butcher" => s(
            &["Whenever Thrakkus attacks, double the power of each Dragon you control until end of turn."],
            |d, _| on(d, When::Attacks, vec![], vec![lane(LpPaEffect::DoublePowerOfYourSubtype("Dragon"))]),
        ),
        "Destructive Urge" => s(
            &["Enchant creature", "Whenever enchanted creature deals combat damage to a player, that player sacrifices a land of their choice."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], vec![Effect::SacrificeLandsBy(Who::DefendingPlayer, 1)]);
            },
        ),
        "Dolmen Gate" => s(&["Prevent all combat damage that would be dealt to attacking creatures you control."], |d, _| {
            d.lp_pa.prevent_combat_damage_to_your_attackers = true;
        }),
        "Energy Field" => s(
            &[
                "Prevent all damage that would be dealt to you by sources you don't control.",
                "When a card is put into your graveyard from anywhere, sacrifice this enchantment.",
            ],
            |d, _| {
                d.lp_pa.prevent_damage_to_you_from_others = true;
                d.lp_pa.card_to_your_graveyard_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Torbran, Thane of Red Fell" => s(
            &["If a red source you control would deal damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2 instead."],
            |d, _| d.lp_pa.red_damage_plus_two = true,
        ),
        "The Lord of Pain" => s(
            &[
                "Your opponents can't gain life.",
                "Whenever a player casts their first spell each turn, choose another target player. The Lord of Pain deals damage equal to that spell's mana value to the chosen player.",
            ],
            |d, _| {
                d.opponents_cant_gain_life = true;
                d.lp_pa.first_spell_each_turn_trigger = Some(d.triggers.len());
                let other = Filter { lppa_not_about: true, ..Filter::PLAYER };
                on(d, When::Never, vec![other], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "Lozhan, Dragons' Legacy" => s(
            &["Whenever you cast an Adventure or Dragon spell, Lozhan deals damage equal to that spell's mana value to any target that isn't a commander."],
            |d, _| {
                d.lp_pa.cast_adventure_or_subtype_trigger = Some(("Dragon", d.triggers.len()));
                let target = Filter { lppa_not_commander: true, ..Filter::ANY };
                on(d, When::Never, vec![target], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "Wrathful Red Dragon" => s(
            &["Whenever a Dragon you control is dealt damage, it deals that much damage to any target that isn't a Dragon."],
            |d, _| {
                d.lp_pa.subtype_dealt_damage_trigger = Some(("Dragon", d.triggers.len()));
                let target = Filter { not_subtype: Some("Dragon"), ..Filter::ANY };
                on(d, When::Never, vec![target], vec![lane(LpPaEffect::ExtraDealsAmountToSlot(0))]);
            },
        ),
        "Liesa, Forgotten Archangel" => s(
            &[
                "Whenever another nontoken creature you control dies, return that card to its owner's hand at the beginning of the next end step.",
                "If a creature an opponent controls would die, exile it instead.",
            ],
            |d, _| {
                let that = Filter { triggering: true, ..graveyard_cards(true, Controller::Any) };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![that], vec![lane(LpPaEffect::ReturnSlotToHandAtNextEnd(0))]);
                d.opponents_creatures_die_exiled = true;
            },
        ),
        "Renari, Merchant of Marvels" => s(
            &["You may cast Dragon spells and artifact spells as though they had flash.", "Choose a Background"],
            |d, _| {
                d.lp_pa.flash_subtype_and_artifacts = Some("Dragon");
                // "Choose a Background" is deck building only (CR 702.124c).
            },
        ),
        "Ureni of the Unwritten" => s(
            &["Whenever Ureni enters or attacks, look at the top eight cards of your library. You may put a Dragon creature card from among them onto the battlefield. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 8,
                    pick: Pick::LpPaSubtypeCreature("Dragon"),
                    chosen_to: LookTo::Battlefield,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
                on(d, When::Attacks, vec![], vec![look]);
            },
        ),
        "Demon of Dark Schemes" => s(
            &[
                "When this creature enters, all other creatures get -2/-2 until end of turn.",
                "Whenever another creature dies, you get {E} .",
                "{2}{B}, Pay {E}{E}{E}{E}: Put target creature card from a graveyard onto the battlefield tapped under your control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::OtherCreaturesGetUntilEot(-2, -2))]);
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::Energy(1)]);
                let card = graveyard_cards(true, Controller::Any);
                let n = activated(d, "{2}{B}", false, vec![card], vec![Effect::ReanimateTapped(0)]);
                d.activated[n].lppa_energy = 4;
            },
        ),
        "Spit Flame" => s(
            &[
                "Spit Flame deals 4 damage to target creature.",
                "Whenever a Dragon you control enters, you may pay {R}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
                // From the graveyard only (`LpPaState::graveyard_triggers`).
                d.lp_pa.graveyard_subtype_enters_trigger = Some(("Dragon", d.triggers.len()));
                let r = ManaCost::parse("{R}").expect("cost");
                on(d, When::Never, vec![], vec![Effect::MayPay(r), Effect::ReturnSelfToHand]);
            },
        ),
        "Narset's Reversal" => s(
            &["Copy target instant or sorcery spell, then return it to its owner's hand. You may choose new targets for the copy."],
            |d, _| {
                let it = Filter { spell_instant_or_sorcery: true, ..SPELL };
                spell(d, vec![it], vec![Effect::CopyTargetSpell(0), Effect::BounceSpellOrPermanent(0)]);
            },
        ),
        "Perplex" => s(&["Counter target spell unless its controller discards their hand.", "Transmute {1}{U}{B}"], |d, _| {
            spell(d, vec![SPELL], vec![lane(LpPaEffect::CounterUnlessControllerDiscardsHand(0))]);
            // Transmute (CR 702.53): discard it from your hand, as a sorcery, for a card with its mana value.
            let n = activated(d, "{1}{U}{B}", false, vec![], vec![search(SearchFor::ManaValue(3), SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].sorcery = true;
        }),
        "Obscura Storefront" => s(
            &["When this land enters, sacrifice it. When you do, search your library for a basic Plains, Island, or Swamp card, put it onto the battlefield tapped, then shuffle and you gain 1 life."],
            |d, _| {
                // "When you do": the search follows the sacrifice in the one ability.
                let what = SearchFor::LandTypes { types: [true, true, true, false, false], basic: true };
                let effects = vec![
                    Effect::SacrificeSource,
                    search(what, SearchTo::Battlefield { tapped: true }),
                    Effect::GainLife { who: Who::You, n: 1 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Victimize" => s(
            &["Choose two target creature cards in your graveyard. Sacrifice a creature. If you do, return the chosen cards to the battlefield tapped."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let effects = vec![lane(LpPaEffect::SacrificeCreatureIfYouDo), Effect::ReanimateTapped(0), Effect::ReanimateTapped(1)];
                spell(d, vec![card, card], effects);
            },
        ),
        "Entropic Battlecruiser" => s(
            &[
                "Station",
                "1+ | Whenever an opponent discards a card, they lose 3 life.",
                "8+ | Flying, deathtouch",
                "Whenever this Spacecraft attacks, each opponent discards a card. Each opponent who can't loses 3 life.",
            ],
            |d, _| {
                // Station: tap another creature you control (named as it's activated), its power in
                // charge counters, only as a sorcery (Hearthhull's).
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                let lose = Effect::LoseLife { who: Who::OpponentThatPlayer, n: 3 };
                conditional(d, When::OpponentDiscards, Condition::SourceKindCountersAtLeast(1), vec![], vec![lose]);
                d.station_creature_at = 8;
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::DEATHTOUCH);
                // "Who can't": an empty hand, checked before the discards.
                let attack = vec![lane(LpPaEffect::EachOpponentWithEmptyHandLoses(3)), Effect::Discard { who: Who::EachOpponent, n: 1 }];
                on(d, When::Attacks, vec![], attack);
            },
        ),
        "Frontier Siege" => s(
            &[
                "As this enchantment enters, choose Khans or Dragons.",
                "\u{2022} Khans \u{2014} At the beginning of each of your main phases, add {G}{G}.",
                "\u{2022} Dragons \u{2014} Whenever a creature you control with flying enters, you may have it fight target creature you don't control.",
            ],
            |d, _| {
                d.enter_modes = true;
                for when in [When::FirstMainPhaseYourTurn, When::PostcombatMainYourTurn] {
                    conditional(d, when, Condition::ChosenMode(0), vec![], vec![Effect::AddMana { color: Color::Green, n: 2 }]);
                }
                let it = Filter { triggering: true, ..CREATURE };
                let mut fight = Ability::new(vec![it, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]).optional();
                fight.condition = Some(Condition::ChosenMode(1));
                d.triggers.push(Trigger { when: When::CreatureWithFlyingYouControlEnters, ability: fight });
            },
        ),
        "Rith, Liberated Primeval" => s(
            &[
                "Flying, ward {2}",
                "Other Dragons you control have ward {2}.",
                "At the beginning of your end step, if a creature or planeswalker an opponent controlled was dealt excess damage this turn, create a 4/4 red Dragon creature token with flying.",
            ],
            |d, t| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{2}");
                d.lp_pa.others_subtype_ward = Some(("Dragon", 2));
                // Excess damage to creatures (CR 120.10), tracked while Rith is out; planeswalkers aren't.
                d.lp_pa.tracks_excess_damage = true;
                let dragon = Effect::CreateToken { who: Who::You, def: t.dragon, n: 1 };
                conditional(d, When::EndStep { your_turn_only: true }, Condition::LpPaOpponentDealtExcessThisTurn, vec![], vec![dragon]);
            },
        ),
        "Stasis" => s(
            &["Players skip their untap steps.", "At the beginning of your upkeep, sacrifice this enchantment unless you pay {U}."],
            |d, _| {
                d.lp_pa.players_skip_untap = true;
                let u = ManaCost::parse("{U}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lane(LpPaEffect::SacrificeSourceUnlessPay(u))]);
            },
        ),
        "Boseiju, Who Shelters All" => s(
            &[
                "Boseiju enters tapped.",
                "{T}, Pay 2 life: Add {C}. If that mana is spent on an instant or sorcery spell, that spell can't be countered.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_ext.mana_life_cost = 2;
                d.lp_pa.mana_uncounterable_instant_sorcery = true;
            },
        ),
        "Cascading Cataracts" => s(&["{T}: Add {C}.", "{5}, {T}: Add five mana in any combination of colors."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            // A mana ability activated at priority (as Krark-Clan Ironworks'): five mana, each of any
            // color as it's spent.
            activated(d, "{5}", true, vec![], vec![Effect::AddManaAnyColor; 5]);
        }),
        "Meteor Crater" => s(&["{T}: Choose a color of a permanent you control. Add one mana of that color."], |d, _| {
            d.mana = Some(ManaSource::default());
            d.lp_pa.color_of_your_permanents_mana = true;
        }),
        "The World Tree" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "As long as you control six or more lands, lands you control have \"{T}: Add one mana of any color.\"",
                "{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}, {T}, Sacrifice this land: Search your library for any number of God cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                d.lp_pa.lands_any_color_with_six_lands = true;
                let gods = lane(LpPaEffect::SearchSubtypeAnyNumberToBattlefield("God"));
                let n = activated(d, "{W}{W}{U}{U}{B}{B}{R}{R}{G}{G}", true, vec![], vec![gods]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Random Encounter" => s(
            &[
                "Shuffle your library, then mill four cards. Put each creature card milled this way onto the battlefield. They gain haste. At the beginning of the next end step, return those creatures to their owner's hand.",
                "Flashback {6}{R}{R}",
            ],
            |d, _| {
                spell(d, vec![], vec![lane(LpPaEffect::RandomEncounter)]);
                d.flashback = ManaCost::parse("{6}{R}{R}");
            },
        ),
        "Scion of Draco" => s(
            &[
                "Domain \u{2014} This spell costs {2} less to cast for each basic land type among lands you control.",
                "Each creature you control has vigilance if it's white, hexproof if it's blue, lifelink if it's black, first strike if it's red, and trample if it's green.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::LpPaDomain(2));
                d.lp_pa.color_keywords = true;
            },
        ),
        "Dragon's Fire" => s(
            &[
                "As an additional cost to cast this spell, you may reveal a Dragon card from your hand or choose a Dragon you control.",
                "Dragon's Fire deals 3 damage to target creature or planeswalker. If you revealed a Dragon card or chose a Dragon as you cast this spell, Dragon's Fire deals damage equal to the power of that card or creature instead.",
            ],
            |d, _| {
                // Revealing or choosing a Dragon (beholding one): cast naming it, as the spell's `extra`.
                d.extra_cost = Some(ExtraCost::LpPaMayBehold("Dragon"));
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![lane(LpPaEffect::DamageEqualToBeheldPower(0))]);
            },
        ),
        "Naktamun Lorespinner // Wheel of Fortune" => s(
            &["At the beginning of your upkeep, if a player has one or fewer cards in hand, this creature becomes prepared."],
            |d, _| {
                // Prepare (game/prepare.rs): its spell half, Wheel of Fortune, cast as a copy while prepared.
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Wheel of Fortune".into(),
                    cost: ManaCost::parse("{2}{R}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![], vec![Effect::EachPlayerDiscardsHandThenDraws(7)]),
                });
                let when = When::Upkeep { your_turn_only: true };
                conditional(d, when, Condition::LpPaAPlayerHandAtMost(1), vec![], vec![lane(LpPaEffect::BecomePrepared)]);
            },
        ),
        "Winter Orb" => s(
            &["As long as this artifact is untapped, players can't untap more than one land during their untap steps."],
            |d, _| d.lp_pa.untap_one_land_while_untapped = true,
        ),
        "Fist of Suns" => s(
            &["You may pay {W}{U}{B}{R}{G} rather than pay the mana cost for spells you cast."],
            |d, _| d.lp_pa.wubrg_rather_than_mana_cost = true,
        ),
        "Legion's Initiative" => s(
            &[
                "Red creatures you control get +1/+0.",
                "White creatures you control get +0/+1.",
                "{R}{W}, Exile this enchantment: Exile all creatures you control. At the beginning of the next combat, return those cards to the battlefield under their owner's control and those creatures gain haste until end of turn.",
            ],
            |d, _| {
                for (color, power, toughness) in [(3u8, 1, 0), (0u8, 0, 1)] {
                    lord(d, "");
                    let st = d.statics.last_mut().expect("just added");
                    st.scope = Scope::LpPaYourCreaturesOfColor(color);
                    st.power = power;
                    st.toughness = toughness;
                }
                let n = activated(d, "{R}{W}", false, vec![], vec![lane(LpPaEffect::ExileYourCreaturesUntilNextCombat)]);
                d.activated[n].exile_self = true;
            },
        ),
        "Rivaz of the Claw" => s(
            &[
                "{T}: Add two mana in any combination of colors. Spend this mana only to cast Dragon creature spells.",
                "Once during each of your turns, you may cast a Dragon creature spell from your graveyard.",
                "Whenever you cast a Dragon creature spell from your graveyard, it gains \"When this creature dies, exile it.\"",
            ],
            |d, _| {
                activated(
                    d,
                    "",
                    true,
                    vec![],
                    vec![Effect::AddRestrictedMana { n: 2, use_: bolt_core::RestrictedManaUse::DragonCreatureSpell }],
                );
                // The granted dies trigger, by number (game/lp_pa.rs); only for spells cast with
                // Rivaz's own permission.
                d.lp_pa.rivaz = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ExileExtraFromGraveyard)]);
            },
        ),
        _ => None,
    }
}

pub const PG_GROW_R4_PA_SCRIPTED: &[&str] = &[
    "Angel of Despair",
    "Void Rend",
    "Spellbook",
    "Dragonlord's Servant",
    "Draconic Lore",
    "Reprieve",
    "Kraum, Ludevic's Opus",
    "Two-Headed Hellkite",
    "Sarkhan's Triumph",
    "Flood of Recollection",
    "Bitter Reunion",
    "Relic of Sauron",
    "Bogardan Hellkite",
    "Dragonlord Atarka",
    "Unclaimed Territory",
    "Restoration Seminar",
    "Korlessa, Scale Singer",
    "Ancient Silver Dragon",
    "Painful Truths",
    "Thrakkus the Butcher",
    "Destructive Urge",
    "Dolmen Gate",
    "Energy Field",
    "Torbran, Thane of Red Fell",
    "The Lord of Pain",
    "Lozhan, Dragons' Legacy",
    "Wrathful Red Dragon",
    "Liesa, Forgotten Archangel",
    "Renari, Merchant of Marvels",
    "Ureni of the Unwritten",
    "Demon of Dark Schemes",
    "Spit Flame",
    "Narset's Reversal",
    "Perplex",
    "Obscura Storefront",
    "Victimize",
    "Entropic Battlecruiser",
    "Frontier Siege",
    "Rith, Liberated Primeval",
    "Stasis",
    "Boseiju, Who Shelters All",
    "Cascading Cataracts",
    "Meteor Crater",
    "The World Tree",
    "Random Encounter",
    "Scion of Draco",
    "Dragon's Fire",
    "Naktamun Lorespinner // Wheel of Fortune",
    "Winter Orb",
    "Fist of Suns",
    "Legion's Initiative",
    "Rivaz of the Claw",
];
