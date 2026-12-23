//! Playgroup decks, Mac lane PA: the missing cards of Grande's Maralen, Fae Ascendant (NL 553) and
//! DonSpider's Lasagna Fritters (NL 343). Card text: assets/CMD_oracle.json. Tests:
//! tests/pg_lp_pa.rs. Engine pieces: bolt-core/src/game/lp_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

fn lane(e: LpPaEffect) -> Effect {
    Effect::LaneLpPa(e)
}

/// "target opponent"
const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "target enchantment"
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

fn mill(n: u8) -> Effect {
    Effect::Mill { who: Who::You, n }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Grande: Maralen, Fae Ascendant (NL 553) ----
        "Assert Perfection" => s(
            &["Target creature you control gets +1/+0 until end of turn. It deals damage equal to its power to up to one target creature an opponent controls."],
            |d, _| {
                let mut a = Ability::new(
                    vec![YOUR_CREATURE, OPP_CREATURE],
                    vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Bite { from: 0, to: 1 }],
                );
                a.min_targets = Some(1); // the second target is "up to one"
                d.spell = Some(a);
            },
        ),
        "Aurora Awakener" => s(
            &[
                "Vivid \u{2014} When this creature enters, reveal cards from the top of your library until you reveal X permanent cards, where X is the number of colors among permanents you control. Put any number of those permanent cards onto the battlefield, then put the rest of the revealed cards on the bottom of your library in a random order.",
            ],
            |d, _| on(d, When::Enters, vec![], vec![lane(LpPaEffect::VividRevealPermanents)]),
        ),
        "Blight Rot" => s(&["Put four -1/-1 counters on target creature."], |d, _| {
            spell(d, vec![CREATURE], vec![lane(LpPaEffect::MinusCounters { slot: 0, n: 4 })])
        }),
        "Champions of the Perfect" => s(
            &[
                "As an additional cost to cast this spell, behold an Elf and exile it.",
                "Whenever you cast a creature spell, draw a card.",
                "When this creature leaves the battlefield, return the exiled card to its owner's hand.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::LpPaBeholdAndExile("Elf"));
                on(d, When::YouCastCreature, vec![], vec![draw(1)]);
                on(d, When::LeavesBattlefield, vec![], vec![lane(LpPaEffect::ReturnBeheldCardToHand)]);
            },
        ),
        "Chomping Changeling" => s(
            &["Changeling", "When this creature enters, destroy up to one target artifact or enchantment."],
            |d, _| {
                d.changeling = true;
                let ability = up_to(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Creakwood Safewright" => s(
            &[
                "This creature enters with three -1/-1 counters on it.",
                "At the beginning of your end step, if there is an Elf card in your graveyard and this creature has a -1/-1 counter on it, remove a -1/-1 counter from this creature.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 3;
                let when = When::EndStep { your_turn_only: true };
                let remove = lane(LpPaEffect::RemoveMinusCounterSelf);
                conditional(d, when, Condition::LpPaElfCardAndSourceMinusCounter, vec![], vec![remove]);
            },
        ),
        "Dawnhand Eulogist" => s(
            &[
                "When this creature enters, mill three cards. Then if there is an Elf card in your graveyard, each opponent loses 2 life and you gain 2 life.",
            ],
            |d, _| {
                let effects = vec![
                    mill(3),
                    lane(LpPaEffect::StopUnlessElfCardInYourGraveyard),
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                    Effect::GainLife { who: Who::You, n: 2 },
                ];
                on(d, When::Enters, vec![], effects);
            },
        ),
        "Eclipsed Realms" => s(
            &[
                "As this land enters, choose Elemental, Elf, Faerie, Giant, Goblin, Kithkin, Merfolk, or Treefolk.",
                "{T}: Add {C}.",
                "{T}: Add one mana of any color. Spend this mana only to cast a spell of the chosen type or activate an ability of a source of the chosen type.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                d.creature_type_choices =
                    &["Elemental", "Elf", "Faerie", "Giant", "Goblin", "Kithkin", "Merfolk", "Treefolk"];
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.any_color_for_chosen_type = true;
                d.lp_pa.chosen_type_any_spell_or_source = true;
            },
        ),
        "Harmonized Crescendo" => s(
            &["Convoke", "Choose a creature type. Draw a card for each permanent you control of that type."],
            |d, _| {
                d.mana_ext.convoke = true;
                d.lp_pa.draw_per_chosen_type = true;
                spell(d, vec![], vec![lane(LpPaEffect::ChooseTypeDrawPerPermanent)]);
            },
        ),
        "Iron-Shield Elf" => s(&["Discard a card: This creature gains indestructible until end of turn. Tap it."], |d, _| {
            let effects = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf];
            let n = activated(d, "", false, vec![], effects);
            d.activated[n].discard_cost = true;
        }),
        "Lluwen, Imperfect Naturalist" => s(
            &[
                "When Lluwen enters, mill four cards, then you may put a creature or land card from among the milled cards on top of your library.",
                "{2}{B/G}{B/G}{B/G}, {T}, Discard a land card: Create a 1/1 black and green Worm creature token for each land card in your graveyard.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![lane(LpPaEffect::MillMayTopCreatureOrLand(4))]);
                let worms = lane(LpPaEffect::TokensPerLandCardInYourGraveyard(t.worm_black_green));
                let n = activated(d, "{2}{B/G}{B/G}{B/G}", true, vec![], vec![worms]);
                d.activated[n].discard_land_card = true;
            },
        ),
        "Maralen, Fae Ascendant" => s(
            &[
                "Whenever Maralen or another Elf or Faerie you control enters, exile the top two cards of target opponent's library.",
                "Once each turn, you may cast a spell with mana value less than or equal to the number of Elves and Faeries you control from among cards exiled with Maralen this turn without paying its mana cost.",
            ],
            |d, _| {
                d.lp_pa.maralen = true;
                let exile = lane(LpPaEffect::MaralenExileTopTwo { slot: 0 });
                on(d, When::Enters, vec![OPPONENT], vec![exile]);
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Elf", "Faerie"]), vec![OPPONENT], vec![exile]);
            },
        ),
        "Moonglove Extractor" => s(&["Whenever this creature attacks, you draw a card and lose 1 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        "Morcant's Eyes" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "{4}{G}{G}, Sacrifice this enchantment: Create X 2/2 black and green Elf creature tokens, where X is the number of Elf cards in your graveyard. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                let elves = lane(LpPaEffect::TokensPerSubtypeCardInYourGraveyard("Elf", t.elf_black_green));
                let n = activated(d, "{4}{G}{G}", false, vec![], vec![elves]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Rimefire Torque" => s(
            &[
                "As this artifact enters, choose a creature type.",
                "Whenever a permanent you control of the chosen type enters, put a charge counter on this artifact.",
                "{T}, Remove three charge counters from this artifact: When you next cast an instant or sorcery spell this turn, copy it. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                on(d, When::PermanentYouControlOfChosenTypeEnters, vec![], vec![Effect::KindCounterSelf(1)]);
                // The delayed trigger (Ral, Storm Conduit's): trigger 1 copies the spell in `extra`.
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                let n = activated(d, "", true, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(1)]);
                d.activated[n].remove_counters_self = 3;
            },
        ),
        "Scarblade Scout" => s(&["When this creature enters, mill two cards."], |d, _| {
            on(d, When::Enters, vec![], vec![mill(2)]);
        }),
        "Trystan, Callous Cultivator // Trystan, Penitent Culler" => s(
            &[
                "Whenever this creature enters or transforms into Trystan, Callous Cultivator, mill three cards. Then if there is an Elf card in your graveyard, you gain 2 life.",
                "At the beginning of your first main phase, you may pay {B}. If you do, transform Trystan.",
                "Back: Whenever this creature transforms into Trystan, Penitent Culler, mill three cards, then you may exile an Elf card from your graveyard. If you do, each opponent loses 2 life.",
                "Back: At the beginning of your first main phase, you may pay {G}. If you do, transform Trystan.",
            ],
            |d, _| {
                for when in [When::Enters, When::TransformsIntoThisFace] {
                    let gain = Effect::GainLife { who: Who::You, n: 2 };
                    on(d, when, vec![], vec![mill(3), lane(LpPaEffect::StopUnlessElfCardInYourGraveyard), gain]);
                }
                let pay_b = Effect::MayPay(ManaCost::parse("{B}").expect("cost"));
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![pay_b, Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Trystan, Penitent Culler");
                b.lp_pa.exile_elf_card = true;
                let drain = vec![
                    mill(3),
                    lane(LpPaEffect::MayExileElfCardFromYourGraveyard),
                    Effect::LoseLife { who: Who::EachOpponent, n: 2 },
                ];
                on(b, When::TransformsIntoThisFace, vec![], drain);
                let pay_g = Effect::MayPay(ManaCost::parse("{G}").expect("cost"));
                on(b, When::FirstMainPhaseYourTurn, vec![], vec![pay_g, Effect::TransformSelf]);
            },
        ),
        "Unforgiving Aim" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Destroy target creature with flying.",
                "\u{2022} Destroy target enchantment.",
                "\u{2022} Create a 2/2 black and green Elf creature token.",
            ],
            |d, t| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_black_green, n: 1 }]),
                    ],
                );
            },
        ),
        // ---- DonSpider: Lasagna Fritters (NL 343) ----
        "Aspect of Mongoose" => s(
            &[
                "Enchant creature",
                "Enchanted creature has shroud.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                aura_on_creature(d);
                attached(d, false, 0, 0, Keywords::SHROUD);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Canoptek Scarab Swarm" => s(
            &["Feeder Mandibles \u{2014} When this creature enters, exile target player's graveyard. For each artifact or land card exiled this way, create a 1/1 colorless Insect artifact creature token with flying."],
            |d, t| {
                let e = LpPaEffect::ExileGraveyardTokensPerArtifactOrLand { slot: 0, def: t.insect_artifact_flying };
                on(d, When::Enters, vec![Filter::PLAYER], vec![lane(e)]);
            },
        ),
        "Dockside Chef" => s(&["{1}{B}, Sacrifice an artifact or creature: Draw a card."], |d, _| {
            let n = activated(d, "{1}{B}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_artifact_or_creature = true;
        }),
        "Fortitude" => s(
            &[
                "Enchant creature",
                "Sacrifice a Forest: Regenerate enchanted creature.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                aura_on_creature(d);
                let n = activated(d, "", false, vec![], vec![Effect::RegenerateAttached]);
                d.activated[n].sacrifice_subtype = Some("Forest");
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Gloomshrieker" => s(
            &[
                "When this creature enters, return target permanent card from your graveyard to your hand.",
                "If this creature would die, exile it instead.",
            ],
            |d, _| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                d.lp_pa.exile_if_would_die = true;
            },
        ),
        "Kaya's Ghostform" => s(
            &[
                "Enchant creature or planeswalker you control",
                "When enchanted permanent dies or is put into exile, return that card to the battlefield under your control.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_PLANESWALKER.controlled_by(Controller::You)], vec![]));
                d.lp_pa.ghostform_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraUnderYourControl)]);
            },
        ),
        "Liquimetal Coating" => s(
            &["{T}: Target permanent becomes an artifact in addition to its other types until end of turn."],
            |d, _| {
                let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                activated(d, "", true, vec![any], vec![lane(LpPaEffect::SlotBecomesArtifactEot(0))]);
            },
        ),
        "Liquimetal Torque" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Target nonland permanent becomes an artifact in addition to its other types until end of turn.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let nonland = Filter { controller: Controller::Any, ..OPP_NONLAND };
                activated(d, "", true, vec![nonland], vec![lane(LpPaEffect::SlotBecomesArtifactEot(0))]);
            },
        ),
        "Not Dead After All" => s(
            &["Until end of turn, target creature you control gains \"When this creature dies, return it to the battlefield tapped under its owner's control, then create a Wicked Role token attached to it.\""],
            |d, t| {
                spell(d, vec![YOUR_CREATURE], vec![lane(LpPaEffect::GrantReturnWithWickedRole(0))]);
                d.lp_pa.not_dead_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![lane(LpPaEffect::ReturnExtraTappedWithRole(t.wicked_role))]);
            },
        ),
        "Rancor" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+0 and has trample.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                aura_on_creature(d);
                attached(d, false, 2, 0, Keywords::TRAMPLE);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Rendmaw, Creaking Nest" => s(
            &["When Rendmaw enters and whenever you play a card with two or more card types, each player creates a tapped 2/2 black Bird creature token with flying. The tokens are goaded for the rest of the game."],
            |d, t| {
                let birds = lane(LpPaEffect::EachPlayerTappedTokenGoadedForever(t.bird_black_flying_2));
                on(d, When::Enters, vec![], vec![birds]);
                d.lp_pa.play_two_types_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![birds]);
            },
        ),
        "Revive the Shire" => s(
            &["Return target permanent card from your graveyard to your hand. Create a Food token."],
            |d, t| {
                let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                spell(d, vec![card], vec![Effect::Bounce(0), food]);
            },
        ),
        "Sting, the Glinting Dagger" => s(
            &[
                "Equipped creature gets +1/+1 and has haste.",
                "At the beginning of each combat, untap equipped creature.",
                "Equipped creature has first strike as long as it's blocking or blocked by a Goblin or Orc.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::HASTE);
                on(d, When::BeginCombatEachTurn, vec![], vec![Effect::UntapAttached]);
                attached(d, false, 0, 0, Keywords::FIRST_STRIKE);
                let s = d.statics.last_mut().expect("just added");
                s.condition = Some(StaticCondition::LpPaAttachedBlockingOrBlockedBySubtype(&["Goblin", "Orc"]));
                equip(d, "{2}");
            },
        ),
        "Thornbite Staff" => s(
            &[
                "Equipped creature has \"{2}, {T}: This creature deals 1 damage to any target\" and \"Whenever a creature dies, untap this creature.\"",
                "Whenever a Shaman creature enters, you may attach this Equipment to it.",
                "Equip {4}",
            ],
            |d, _| {
                let n = activated(d, "{2}", false, vec![Filter::ANY], vec![lane(LpPaEffect::ExtraDealsDamageToSlot { slot: 0, n: 1 })]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
                d.mana_ext.w4c_bugs4.creature_has_triggers = true;
                on(d, When::AnotherCreatureDies, vec![], vec![Effect::UntapAttached]);
                let shaman = Filter { triggering: true, controller: Controller::Any, subtype: Some("Shaman"), ..CREATURE };
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    may(d, when, vec![shaman], vec![Effect::Attach { slot: 0 }]);
                }
                equip(d, "{4}");
            },
        ),
        "Overlord of the Hauntwoods" => s(
            &[
                "Impending 4\u{2014}{1}{G}{G}",
                "Whenever this permanent enters or attacks, create a tapped colorless land token named Everywhere that is every basic land type.",
            ],
            |d, t| {
                d.mana_ext.alt_cost_ext = Some(bolt_core::card::AltCostExt {
                    mana: ManaCost::parse("{1}{G}{G}").expect("cost"),
                    ..Default::default()
                });
                d.lp_pa.impending = 4;
                let mut ability = Ability::new(vec![], vec![lane(LpPaEffect::RemoveTimeCounterSelf)]);
                ability.condition = Some(Condition::LpPaSourceHasTimeCounter);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: true }, ability });
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![lane(LpPaEffect::TokenTapped(t.everywhere))]);
                }
            },
        ),
        "Yedora, Grave Gardener" => s(
            &["Whenever another nontoken creature you control dies, you may return it to the battlefield face down under its owner's control. It's a Forest land."],
            |d, _| {
                let it = Filter { triggering: true, ..graveyard_cards(true, Controller::You) };
                may(d, When::AnotherNontokenCreatureYouControlDies, vec![it], vec![lane(LpPaEffect::ReturnSlotFaceDownForest(0))]);
            },
        ),
        "Tree of Tales" => s(&["{T}: Add {G}."], |d, _| d.mana = Some(ManaSource::of(&[Color::Green]))),
        "Baba Lysaga, Night Witch" => s(
            &["{T}, Sacrifice up to three permanents: If there were three or more card types among the sacrificed permanents, each opponent loses 3 life, you gain 3 life, and you draw three cards."],
            |d, _| {
                let effects = vec![
                    Effect::LaneLpPa(LpPaEffect::StopUnlessAmountAtLeast(3)),
                    Effect::LoseLife { who: Who::EachOpponent, n: 3 },
                    Effect::GainLife { who: Who::You, n: 3 },
                    draw(3),
                ];
                let n = activated(d, "", true, vec![], effects);
                d.activated[n].lppa_sacrifice_up_to = 3;
            },
        ),
        "Biotransference" => s(
            &[
                "Creatures you control are artifacts in addition to their other types. The same is true for creature spells you control and creature cards you own that aren't on the battlefield.",
                "Whenever you cast an artifact spell, you lose 1 life and create a 2/2 black Necron Warrior artifact creature token.",
            ],
            |d, t| {
                d.lp_pa.creatures_are_artifacts = true;
                let necron = Effect::CreateToken { who: Who::You, def: t.necron_warrior, n: 1 };
                on(d, When::YouCastArtifact, vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }, necron]);
            },
        ),
        "Tomb of Urami" => s(
            &[
                "{T}: Add {B}. Tomb of Urami deals 1 damage to you if you don't control an Ogre.",
                "{2}{B}{B}, {T}, Sacrifice all lands you control: Create Urami, a legendary 5/5 black Demon Spirit creature token with flying.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&[Color::Black]));
                d.mana_tap_damage = 1;
                d.lp_pa.tap_damage_unless_subtype = Some("Ogre");
                let urami = Effect::CreateToken { who: Who::You, def: t.urami, n: 1 };
                let n = activated(d, "{2}{B}{B}", true, vec![], vec![urami]);
                d.activated[n].lppa_sacrifice_all_lands = true;
            },
        ),
        // ---- Copy / become a copy (CR 707.2) ----
        "Brudiclad, Telchor Engineer" => s(
            &[
                "Creature tokens you control have haste.",
                "At the beginning of combat on your turn, create a 2/1 blue Phyrexian Myr artifact creature token. Then you may choose a token you control. If you do, each other token you control becomes a copy of that token.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::HASTE);
                let myr = Effect::CreateToken { who: Who::You, def: t.phyrexian_myr, n: 1 };
                on(d, When::BeginCombatYourTurn, vec![], vec![myr, lane(LpPaEffect::OtherTokensMayBecomeCopyOfChosen)]);
            },
        ),
        "Sarkhan, Soul Aflame" => s(
            &[
                "Dragon spells you cast cost {1} less to cast.",
                "Whenever a Dragon you control enters, you may have Sarkhan become a copy of it until end of turn, except its name is Sarkhan, Soul Aflame and it's legendary in addition to its other types.",
            ],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Dragon", 1));
                d.copy_keeps_name = true;
                let it = Filter { triggering: true, ..Filter::ANY };
                let ability = Ability::new(vec![it], vec![lane(LpPaEffect::BecomeCopyOfSlotUntilEotKeepName(0))]).optional();
                d.triggers.push(Trigger { when: When::SubtypeYouControlEnters("Dragon"), ability });
            },
        ),
        "Perplexing Chimera" => s(
            &["Whenever an opponent casts a spell, you may exchange control of this creature and that spell. If you do, you may choose new targets for the spell."],
            |d, _| {
                let ability = Ability::new(vec![], vec![lane(LpPaEffect::ExchangeControlWithSpell)]).optional();
                d.triggers.push(Trigger { when: When::OpponentCasts, ability });
            },
        ),
        // ---- Phasing (CR 702.26) ----
        "Ripples of Potential" => s(
            &["Proliferate, then choose any number of permanents you control that had a counter put on them this way. Those permanents phase out."],
            |d, _| {
                // Phased-out statics: lane PC's bugs-2p fix (not merged yet) makes a phased-out
                // permanent's statics stop applying; this card relies on the engine's phasing.
                let effects = vec![lane(LpPaEffect::NoteProliferated), Effect::Proliferate, lane(LpPaEffect::PhaseOutChosenProliferated)];
                spell(d, vec![], effects);
            },
        ),
        _ => None,
    }
}

/// "Enchant creature": an Aura spell targeting a creature.
fn aura_on_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

/// Every card this lane scripts.
pub const PG_LP_PA_SCRIPTED: &[&str] = &[
    "Assert Perfection",
    "Aurora Awakener",
    "Blight Rot",
    "Champions of the Perfect",
    "Chomping Changeling",
    "Creakwood Safewright",
    "Dawnhand Eulogist",
    "Eclipsed Realms",
    "Harmonized Crescendo",
    "Iron-Shield Elf",
    "Lluwen, Imperfect Naturalist",
    "Maralen, Fae Ascendant",
    "Moonglove Extractor",
    "Morcant's Eyes",
    "Rimefire Torque",
    "Scarblade Scout",
    "Trystan, Callous Cultivator // Trystan, Penitent Culler",
    "Unforgiving Aim",
    // DonSpider: Lasagna Fritters (NL 343)
    "Aspect of Mongoose",
    "Canoptek Scarab Swarm",
    "Dockside Chef",
    "Fortitude",
    "Gloomshrieker",
    "Kaya's Ghostform",
    "Liquimetal Coating",
    "Liquimetal Torque",
    "Not Dead After All",
    "Rancor",
    "Rendmaw, Creaking Nest",
    "Revive the Shire",
    "Sting, the Glinting Dagger",
    "Thornbite Staff",
    "Tree of Tales",
    "Overlord of the Hauntwoods",
    "Yedora, Grave Gardener",
    "Baba Lysaga, Night Witch",
    "Biotransference",
    "Tomb of Urami",
    "Brudiclad, Telchor Engineer",
    "Sarkhan, Soul Aflame",
    "Perplexing Chimera",
    "Ripples of Potential",
];
