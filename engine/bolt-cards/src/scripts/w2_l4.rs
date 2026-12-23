//! Cards push 2, lane L4: missing cards of NL precons and league decks, card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l4.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Sword of Vengeance" => s(
            &["Equipped creature gets +2/+0 and has first strike, vigilance, trample, and haste.", "Equip {3}"],
            |d, _| {
                let kw = Keywords::FIRST_STRIKE.with(Keywords::VIGILANCE).with(Keywords::TRAMPLE).with(Keywords::HASTE);
                attached(d, false, 2, 0, kw);
                equip(d, "{3}");
            },
        ),
        // Echo as Deranged Hermit (pg_lp_j).
        "Mogg War Marshal" => s(
            &["Echo {1}{R}", "When this creature enters or dies, create a 1/1 red Goblin creature token."],
            |d, t| {
                let echo = ManaCost::parse("{1}{R}").expect("cost");
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Echo(echo)]);
                let goblin = Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 1 };
                on(d, When::Enters, vec![], vec![goblin]);
                on(d, When::Dies, vec![], vec![goblin]);
            },
        ),
        // Formidable as Shaman of Forgotten Ways (pg_lp_j); regenerate as Troll Ascetic.
        "Dragon-Scarred Bear" => s(
            &["Formidable \u{2014} {1}{G}: Regenerate this creature. Activate only if creatures you control have total power 8 or greater."],
            |d, _| {
                let n = activated(d, "{1}{G}", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].lpj_min_total_power = 8;
            },
        ),
        "Goblin Motivator" => s(&["{T}: Target creature gains haste until end of turn."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
        }),
        // As Spawnwrithe (pre_ra).
        "Giant Adephage" => s(
            &["Whenever this creature deals combat damage to a player, create a token that's a copy of this creature."],
            |d, _| {
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![copy]);
            },
        ),
        "Reverse Engineer" => s(&["Improvise", "Draw three cards."], |d, _| {
            d.mana_ext.improvise = true;
            spell(d, vec![], vec![draw(3)]);
        }),
        // As Morcant's Loyalist's "another target" graveyard card (`other`).
        "Myr Retriever" => s(
            &["When this creature dies, return another target artifact card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { artifact_cards: true, other: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Junk Diver" => s(
            &["When this creature dies, return another target artifact card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { artifact_cards: true, other: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Dies, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        // As Ashen Rider's "target permanent".
        "Argentum Armor" => s(
            &["Equipped creature gets +6/+6.", "Whenever equipped creature attacks, destroy target permanent.", "Equip {6}"],
            |d, _| {
                attached(d, false, 6, 6, Keywords::NONE);
                let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                on(d, When::EquippedAttacks, vec![any], vec![Effect::Destroy(0)]);
                equip(d, "{6}");
            },
        ),
        // As Indomitable Archangel's metalcraft condition (pg_lp_gu).
        "Jor Kadeen, the Prevailer" => s(
            &["Metalcraft \u{2014} Creatures you control get +3/+0 as long as you control three or more artifacts."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 3;
                st.condition = Some(StaticCondition::ControlArtifactsAtLeast(3));
            },
        ),
        // Crew as Hamster wagon (blc_b); "enters or attacks" as Ashen Rider's two triggers.
        "Skysovereign, Consul Flagship" => s(
            &[
                "Whenever Skysovereign enters or attacks, it deals 3 damage to target creature or planeswalker an opponent controls.",
                "Crew 3",
            ],
            |d, _| {
                let theirs = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![theirs], vec![damage(3, Recipient::Target(0))]);
                on(d, When::Attacks, vec![theirs], vec![damage(3, Recipient::Target(0))]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
            },
        ),
        // As Murder of Crows' optional loot.
        "Riddlesmith" => s(&["Whenever you cast an artifact spell, you may draw a card. If you do, discard a card."], |d, _| {
            may(d, When::YouCastArtifact, vec![], vec![draw(1), discard(1)])
        }),
        // As Night Market's chosen-color mana.
        "Coldsteel Heart" => s(
            &["This artifact enters tapped.", "As this artifact enters, choose a color.", "{T}: Add one mana of the chosen color."],
            |d, _| {
                d.enters_tapped = true;
                d.choose_color = true;
                d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
                d.mana_of_chosen_color = true;
            },
        ),
        // As Rancor, drawing instead (pg_grow_r8_pd).
        "Audacity" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+0 and has trample.",
                "When this Aura is put into a graveyard from the battlefield, draw a card.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 2, 0, Keywords::TRAMPLE);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![draw(1)]);
            },
        ),
        "Aether Tunnel" => s(&["Enchant creature", "Enchanted creature gets +1/+0 and can't be blocked."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 1, 0, Keywords::UNBLOCKABLE);
        }),
        // The Goblin sacrifice as Siege-Gang Commander's.
        "Goblin Sledder" => s(&["Sacrifice a Goblin: Target creature gets +1/+1 until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Pump { slot: 0, power: 1, toughness: 1 }]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        "Memorial to Glory" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {W}.",
                "{3}{W}, {T}, Sacrifice this land: Create two 1/1 white Soldier creature tokens.",
            ],
            |d, t| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::White]));
                let n = activated(d, "{3}{W}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.soldier, n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // `OtherYourSubtype` (the lord itself, a Human Wizard, isn't an Illusion).
        "Lord of the Unreal" => s(&["Illusion creatures you control get +1/+1 and have hexproof."], |d, _| {
            lord(d, "Illusion");
            d.statics.last_mut().expect("just added").keywords = Keywords::HEXPROOF;
        }),
        // As Sunder Shaman's ("that player": `mp_that_player`), with myriad as Caller of the Pack.
        "Scion of Calamity" => s(
            &["Myriad", "Whenever this creature deals combat damage to a player, destroy target artifact or enchantment that player controls."],
            |d, _| {
                d.mana_ext.myriad = 1;
                let f = Filter { controller: Controller::Opponent, mp_that_player: true, ..ARTIFACT_OR_ENCHANTMENT };
                on(d, When::DealsCombatDamageToPlayer, vec![f], vec![Effect::Destroy(0)]);
            },
        ),
        // As the other Turbulent lands (pg_grow_r6_pc).
        "Turbulent Wetlands" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            d.gr_pc.enters_tapped_unless_opponents_lands = 8;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Black]));
        }),
        "Turbulent Crater" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            d.gr_pc.enters_tapped_unless_opponents_lands = 8;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
        }),
        // As Ajani's Pridemate; the sacrifice reads its last-known power (`LoseLifeSourcePower`).
        "Wall of Limbs" => s(
            &[
                "Whenever you gain life, put a +1/+1 counter on this creature.",
                "{5}{B}{B}, Sacrifice this creature: Target player loses X life, where X is this creature's power.",
            ],
            |d, _| {
                on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let n = activated(d, "{5}{B}{B}", false, vec![Filter::PLAYER], vec![Effect::LoseLifeSourcePower(Who::TargetPlayer(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The counter mode as Psychic Rebuttal's "spell that targets you" (`grpd_targets_you`).
        "Dawn Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Prevent all combat damage that would be dealt this turn.",
                "\u{2022} Regenerate target creature.",
                "\u{2022} Counter target spell that targets you.",
            ],
            |d, _| {
                let at_you = Filter { grpd_targets_you: true, ..SPELL };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::PreventAllCombatDamageThisTurn]),
                        Ability::new(vec![CREATURE], vec![Effect::Regenerate(0)]),
                        Ability::new(vec![at_you], vec![Effect::Counter(0)]),
                    ],
                );
            },
        ),
        // Quest counters as Bloodchief Ascension's (`QuestCounterSelf`, `QuestCountersAtLeast`).
        "Quest for the Goblin Lord" => s(
            &[
                "Whenever a Goblin you control enters, you may put a quest counter on this enchantment.",
                "As long as this enchantment has five or more quest counters on it, creatures you control get +2/+0.",
            ],
            |d, _| {
                may(d, When::SubtypeYouControlEnters("Goblin"), vec![], vec![Effect::QuestCounterSelf]);
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 2;
                st.condition = Some(StaticCondition::QuestCountersAtLeast(5));
            },
        ),
        // As Invocation of the Founders' copy, from any zone.
        "Swarm Intelligence" => s(
            &["Whenever you cast an instant or sorcery spell, you may copy that spell. You may choose new targets for the copy."],
            |d, _| may(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::CopySpellNewTargets]),
        ),
        // Shuffled away as Green Sun's Zenith (`shuffle_on_resolve`).
        "Beacon of Unrest" => s(
            &["Put target artifact or creature card from a graveyard onto the battlefield under your control. Shuffle Beacon of Unrest into its owner's library."],
            |d, _| {
                let card = Filter { artifact_or_creature_card: true, ..graveyard_cards(false, Controller::Any) };
                spell(d, vec![card], vec![Effect::Reanimate(0)]);
                d.shuffle_on_resolve = true;
            },
        ),
        // As Archangel of Thune's counters and Ulvenwald Mysteries' death trigger (an enchantment:
        // "another" nontoken creature is every one).
        "Abzan Ascendancy" => s(
            &[
                "When this enchantment enters, put a +1/+1 counter on each creature you control.",
                "Whenever a nontoken creature you control dies, create a 1/1 white Spirit creature token with flying.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                let spirit = Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![spirit]);
            },
        ),
        // Madness as pg_d1's helper; the exile as Khans' (blc_b).
        "Stromkirk Occultist" => s(
            &[
                "Whenever this creature deals combat damage to a player, exile the top card of your library. Until end of turn, you may play that card.",
                "Madness {1}{R}",
            ],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::ExileTopChooseOneToPlay { n: 1, this_turn: true }]);
                d.mana_ext.madness = Some(ManaCost::parse("{1}{R}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        // The optional toggle as week_wa's Merfolk trigger (`TapOrUntap` under `may`).
        "Sewer-veillance Cam" => s(
            &[
                "When this artifact enters or leaves the battlefield, you may tap or untap target creature.",
                "{3}{U}, Sacrifice this artifact: Draw two cards.",
            ],
            |d, _| {
                may(d, When::Enters, vec![CREATURE], vec![Effect::TapOrUntap(0)]);
                may(d, When::LeavesBattlefield, vec![CREATURE], vec![Effect::TapOrUntap(0)]);
                let n = activated(d, "{3}{U}", false, vec![], vec![draw(2)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Cycling and its trigger as Titanoth Rex (pg_s13).
        "Slice and Dice" => s(
            &[
                "Slice and Dice deals 4 damage to each creature.",
                "Cycling {2}{R}",
                "When you cycle this card, you may have it deal 1 damage to each creature.",
            ],
            |d, _| {
                spell(d, vec![], vec![damage(4, Recipient::EachCreature { without_flying: false })]);
                let n = activated(d, "{2}{R}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
                may(d, When::YouCycleThis, vec![], vec![damage(1, Recipient::EachCreature { without_flying: false })]);
            },
        ),
        _ => None,
    }
}

pub const W2_L4_SCRIPTED: &[&str] = &[
    "Sword of Vengeance",
    "Mogg War Marshal",
    "Goblin Motivator",
    "Giant Adephage",
    "Reverse Engineer",
    "Myr Retriever",
    "Junk Diver",
    "Argentum Armor",
    "Jor Kadeen, the Prevailer",
    "Skysovereign, Consul Flagship",
    "Riddlesmith",
    "Coldsteel Heart",
    "Audacity",
    "Aether Tunnel",
    "Goblin Sledder",
    "Memorial to Glory",
    "Lord of the Unreal",
    "Scion of Calamity",
    "Turbulent Wetlands",
    "Turbulent Crater",
    "Wall of Limbs",
    "Dawn Charm",
    "Quest for the Goblin Lord",
    "Swarm Intelligence",
    "Beacon of Unrest",
    "Abzan Ascendancy",
    "Stromkirk Occultist",
    "Sewer-veillance Cam",
    "Slice and Dice",
    "Dragon-Scarred Bear",
];
