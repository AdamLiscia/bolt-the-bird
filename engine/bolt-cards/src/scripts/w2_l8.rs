//! Cards push 2, lane L8: NL precon and league-deck cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l8.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Turbulent Fen (pg_grow_r6_pc).
        "Turbulent Shore" => s(&["This land enters tapped unless your opponents control eight or more lands."], |d, _| {
            d.gr_pc.enters_tapped_unless_opponents_lands = 8;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
        }),
        "Manalith" => s(&["{T}: Add one mana of any color."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        // As Concordant Crossroads.
        "Mass Hysteria" => s(&["All creatures have haste."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
            static_on(d, Scope::OpponentsCreatures, false, Keywords::HASTE);
        }),
        "Triton Shorestalker" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        // As Nihil Spellbomb's first ability.
        "Tormod's Crypt" => s(&["{T}, Sacrifice this artifact: Exile target player's graveyard."], |d, _| {
            let n = activated(d, "", true, vec![Filter::PLAYER], vec![Effect::ExileGraveyard { who: Who::TargetPlayer(0) }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Goblin Rally" => s(&["Create four 1/1 red Goblin creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("goblin_1_1_red"), n: 4 }]);
        }),
        // As Starstorm.
        "Savage Twister" => s(&["Savage Twister deals X damage to each creature."], |d, _| {
            spell(d, vec![], vec![Effect::DamageX { to: Recipient::EachCreature { without_flying: false } }]);
        }),
        // As Lofty Dreams, without convoke and the draw.
        "Spectral Flight" => s(&["Enchant creature", "Enchanted creature gets +2/+2 and has flying."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 2, Keywords::FLYING);
        }),
        // Kodama's Reach's search, as a sacrifice ability.
        "Troop of Ponies" => s(
            &["{2}, {T}, Sacrifice this creature: Search your library for up to two basic land cards, reveal them, put one onto the battlefield tapped and the other into your hand, then shuffle."],
            |d, _| {
                let effects = vec![
                    search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true }),
                    search(SearchFor::BasicLand, SearchTo::Hand),
                ];
                let n = activated(d, "{2}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Thirsting Roots" => s(
            &[
                "Choose one —",
                "• Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
                "• Proliferate.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]),
                        Ability::new(vec![], vec![Effect::Proliferate]),
                    ],
                );
            },
        ),
        "Warg Tactics" => s(
            &[
                "Choose one —",
                "• Destroy target creature with flying.",
                "• Put a +1/+1 counter on target creature you control. It gains trample and hexproof until end of turn.",
            ],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![flier], vec![Effect::Destroy(0)]),
                        Ability::new(
                            vec![YOUR_CREATURE],
                            vec![
                                Effect::Counters { slot: 0, n: 1 },
                                Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE.with(Keywords::HEXPROOF) },
                            ],
                        ),
                    ],
                );
            },
        ),
        // The sacrifice as Skirk Prospector's (any Goblin, itself included).
        "Goblin Trashmaster" => s(&["Other Goblins you control get +1/+1.", "Sacrifice a Goblin: Destroy target artifact."], |d, _| {
            lord(d, "Goblin");
            let n = activated(d, "", false, vec![ARTIFACT], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        "Pia and Kiran Nalaar" => s(
            &[
                "When Pia and Kiran Nalaar enters, create two 1/1 colorless Thopter artifact creature tokens with flying.",
                "{2}{R}, Sacrifice an artifact: Pia and Kiran Nalaar deals 2 damage to any target.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 2 }]);
                let n = activated(d, "{2}{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Confusticate and Bebother" => s(
            &["Choose one —", "• Counter target spell unless its controller pays {4}.", "• Draw two cards, then discard a card."],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![SPELL], vec![Effect::CounterUnlessPays(0, 4, 4)]),
                        Ability::new(vec![], vec![draw(2), discard(1)]),
                    ],
                );
            },
        ),
        // As Witch's Mark's first sentence.
        "Abandon Attachments" => s(&["You may discard a card. If you do, draw two cards."], |d, _| {
            spell(d, vec![], vec![Effect::MayDiscardToDrawN(2)]);
        }),
        "Hallowed Spiritkeeper" => s(
            &["When this creature dies, create X 1/1 white Spirit creature tokens with flying, where X is the number of creature cards in your graveyard."],
            |d, t| {
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPerGraveyardCreature { def: t.spirit, tapped: false }]);
            },
        ),
        "Sunrise Sovereign" => s(&["Other Giant creatures you control get +2/+2 and have trample."], |d, _| {
            lord(d, "Giant");
            let st = d.statics.last_mut().expect("the Giant static");
            st.power = 2;
            st.toughness = 2;
            st.keywords = Keywords::TRAMPLE;
        }),
        // As Titanoth Rex.
        "Void Beckoner" => s(
            &["Cycling {2}{B}", "When you cycle this card, put a deathtouch counter on target creature you control."],
            |d, _| {
                let n = activated(d, "{2}{B}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
                let counter = Effect::KeywordCounter { slot: 0, keywords: Keywords::DEATHTOUCH };
                on(d, When::YouCycleThis, vec![YOUR_CREATURE], vec![counter]);
            },
        ),
        "Captain Lannery Storm" => s(
            &[
                "Whenever Captain Lannery Storm attacks, create a Treasure token.",
                "Whenever you sacrifice a Treasure, Captain Lannery Storm gets +1/+0 until end of turn.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                on(d, When::YouSacrificeSubtype("Treasure"), vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        "Foundry Street Denizen" => s(
            &["Whenever another red creature you control enters, this creature gets +1/+0 until end of turn."],
            |d, _| {
                on(d, When::AnotherCreatureYouControlEntersWithColor(Color::Red as usize), vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        "Angelfire Ignition" => s(
            &[
                "Put two +1/+1 counters on target creature. It gains vigilance, trample, lifelink, indestructible, and haste until end of turn.",
                "Flashback {2}{R}{W}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{2}{R}{W}");
                let k = Keywords::VIGILANCE
                    .with(Keywords::TRAMPLE)
                    .with(Keywords::LIFELINK)
                    .with(Keywords::INDESTRUCTIBLE)
                    .with(Keywords::HASTE);
                spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: k }]);
            },
        ),
        "Weathered Wayfarer" => s(
            &["{W}, {T}: Search your library for a land card, reveal it, put it into your hand, then shuffle. Activate only if an opponent controls more lands than you."],
            |d, _| {
                let n = activated(d, "{W}", true, vec![], vec![search(SearchFor::Land, SearchTo::Hand)]);
                d.activated[n].lpa_only_if = Some(Condition::OpponentControlsMoreLands);
            },
        ),
        // As Dryad of the Ilysian Grove's second ability.
        "Prismatic Omen" => s(&["Lands you control are every basic land type in addition to their other types."], |d, _| {
            d.lands_every_basic_type = true;
        }),
        // As Sharding Sphinx's trigger, drawing instead.
        "Research Thief" => s(&["Whenever an artifact creature you control deals combat damage to a player, draw a card."], |d, _| {
            on(d, When::YourArtifactCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        // Curry Favor's drain as Sanctum of Stone Fangs' (pg_p3_church), counting Knights.
        "Smitten Swordmaster // Curry Favor" => s(
            &["Omen: You gain X life and each opponent loses X life, where X is the number of Knights you control."],
            |d, _| {
                const DRAIN: &Effect = &Effect::LaneLpPb(LpPbEffect::EachOpponentLosesXYouGainX);
                let knights = Effect::LaneLpPb(LpPbEffect::PerSubtypeYouControl { sub: "Knight", mult: 1, e: DRAIN });
                omen(d, Ability::new(vec![], vec![knights]));
                d.adventure = true;
            },
        ),
        // Partner with as Pippin, Warden of Isengard's (you're the target player, a cap listed in
        // the report); the sacrifice as Dockside Chef's.
        "Laurine, the Diversion" => s(
            &["Partner with Kamber, the Plunderer", "{2}, Sacrifice an artifact or creature: Goad target creature."],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Kamber, the Plunderer"]), SearchTo::Hand)]);
                let n = activated(d, "{2}", false, vec![CREATURE], vec![Effect::Goad(0)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
            },
        ),
        "Nath of the Gilt-Leaf" => s(
            &[
                "At the beginning of your upkeep, you may have target opponent discard a card at random.",
                "Whenever an opponent discards a card, you may create a 1/1 green Elf Warrior creature token.",
            ],
            |d, t| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let random = Effect::DiscardAtRandom { who: Who::TargetPlayer(0), n: 1 };
                may(d, When::Upkeep { your_turn_only: true }, vec![opponent], vec![random]);
                may(d, When::OpponentDiscards, vec![], vec![Effect::CreateToken { who: Who::You, def: t.elf_warrior, n: 1 }]);
            },
        ),
        // The tuck as Jade-Cast Sentinel's, up to one target.
        "Conjurer's Bauble" => s(
            &["{T}, Sacrifice this artifact: Put up to one target card from your graveyard on the bottom of your library. Draw a card."],
            |d, _| {
                let card = graveyard_cards(false, Controller::You);
                let n = activated(d, "", true, vec![card], vec![Effect::ToLibrary(0, false), draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        _ => None,
    }
}

pub const W2_L8_SCRIPTED: &[&str] = &[
    "Turbulent Shore",
    "Manalith",
    "Mass Hysteria",
    "Triton Shorestalker",
    "Tormod's Crypt",
    "Goblin Rally",
    "Savage Twister",
    "Spectral Flight",
    "Troop of Ponies",
    "Thirsting Roots",
    "Warg Tactics",
    "Goblin Trashmaster",
    "Pia and Kiran Nalaar",
    "Confusticate and Bebother",
    "Abandon Attachments",
    "Hallowed Spiritkeeper",
    "Sunrise Sovereign",
    "Void Beckoner",
    "Captain Lannery Storm",
    "Foundry Street Denizen",
    "Angelfire Ignition",
    "Weathered Wayfarer",
    "Prismatic Omen",
    "Research Thief",
    "Smitten Swordmaster // Curry Favor",
    "Laurine, the Diversion",
    "Nath of the Gilt-Leaf",
    "Conjurer's Bauble",
];
