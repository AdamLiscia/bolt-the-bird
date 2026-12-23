//! pool-grow round 5 (pb, all of grow_rounds.json[4].out_of_pool): cards grown into the CMD pool past
//! its tokens (assets/CMD_oracle_ext.json). Engine pieces in game/grow5.rs (`G5Effect`); tests in
//! tests/pg_grow_r5_pb.rs (2 and 4 seats).
#![allow(unused_imports)]

use super::*;
use bolt_core::{G5Effect, G5Hook, LpPbEffect, RestrictedManaUse, S13Effect};

fn g5(e: G5Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G5(e))
}

const CREATURE_OR_PLANESWALKER: Filter = Filter {
    players: false,
    ..Filter::ANY
};
const PLAYER_OR_PLANESWALKER: Filter = Filter {
    creatures: false,
    ..Filter::ANY
};
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};
const ARTIFACT_OR_ENCHANTMENT_: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    enchantments: true,
    ..Filter::ANY
};

fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Alrund's Epiphany" => s(
            &[
                "Create two 1/1 blue Bird creature tokens with flying. Take an extra turn after this one. Exile Alrund's Epiphany.",
                "Foretell {4}{U}{U}",
            ],
            |d, t| {
                let birds = Effect::CreateToken {
                    who: Who::You,
                    def: t.grown("bird_1_1_blue_flying"),
                    n: 2,
                };
                spell(d, vec![], vec![birds, Effect::ExtraTurn, Effect::ExileSourceSpell]);
                foretell(d, "{4}{U}{U}");
            },
        ),
        "Capture of Jingzhou" => s(&["Take an extra turn after this one."], |d, _| {
            spell(d, vec![], vec![Effect::ExtraTurn])
        }),
        "City of Traitors" => s(&["When you play another land, sacrifice this land.", "{T}: Add {C}{C}."], |d, _| {
            // Trigger 0, put on the stack by `Game::g5_land_played` (game/grow5.rs).
            on(d, When::Never, vec![], vec![Effect::SacrificeSource]);
            d.lp_pb.g5_on_other_land_played = Some(0);
            d.mana = Some(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
            d.mana_amount = 2;
        }),
        "Emergence Zone" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: You may cast spells this turn as though they had flash."],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                let n = activated(d, "{1}", true, vec![], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::FlashThisTurn)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Erode" => s(
            &["Destroy target creature or planeswalker. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::DestroyControllerMayFetchBasicTapped(0)]),
        ),
        "Kiora, Behemoth Beckoner" => s(
            &["Whenever a creature you control with power 4 or greater enters, draw a card.", "\u{2212}1: Untap target permanent."],
            |d, _| {
                on(d, When::YourCreatureEntersWithPowerAtLeast(4), vec![], vec![draw(1)]);
                loyalty(d, -1, Ability::new(vec![PERMANENT], vec![Effect::UntapTarget(0)]));
            },
        ),
        "Klauth's Will" => s(
            &[
                "Choose one. If you control a commander as you cast this spell, you may choose both instead.",
                "\u{2022} Breathe Flame \u{2014} Klauth's Will deals X damage to each creature without flying.",
                "\u{2022} Smash Relics \u{2014} Destroy up to X target artifacts and/or enchantments.",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs18.leaves_at_once = true;
                // "Up to X targets" as Kozilek's Command: twelve optional slots, at most X chosen.
                const UP_TO: u8 = 12;
                let relic = Filter {
                    up_to_x: true,
                    ..ARTIFACT_OR_ENCHANTMENT_
                };
                let flame = Effect::DamageX {
                    to: Recipient::EachCreature { without_flying: true },
                };
                let smash = || -> Ability {
                    let mut a = Ability::new(vec![relic; UP_TO as usize], (0..UP_TO).map(Effect::Destroy).collect());
                    a.min_targets = Some(0);
                    a
                };
                let mut both = smash();
                both.effects.insert(0, flame);
                d.modes = vec![Ability::new(vec![], vec![flame]), smash(), both];
                d.last_mode_needs_commander = true;
            },
        ),
        "Lay Down Arms" => s(
            &["Exile target creature with mana value less than or equal to the number of Plains you control. Its controller gains 3 life."],
            |d, _| {
                let creature = Filter {
                    g5_mv_at_most_plains: true,
                    ..CREATURE
                };
                let gain = Effect::GainLife {
                    who: Who::ControllerOf(0),
                    n: 3,
                };
                spell(d, vec![creature], vec![Effect::Exile(0), gain]);
            },
        ),
        "Merchant Scroll" => s(
            &["Search your library for a blue instant card, reveal that card, put it into your hand, then shuffle."],
            |d, _| spell(d, vec![], vec![search(SearchFor::G5BlueInstant, SearchTo::Hand)]),
        ),
        "Nexus of Fate" => s(
            &[
                "Take an extra turn after this one.",
                "If Nexus of Fate would be put into a graveyard from anywhere, reveal Nexus of Fate and shuffle it into its owner's library instead.",
            ],
            |d, _| {
                spell(d, vec![], vec![Effect::ExtraTurn]);
                d.shuffle_instead_of_graveyard = true; // CR 614.1a
            },
        ),
        "Orim's Chant" => s(
            &["Kicker {W}", "Target player can't cast spells this turn. If this spell was kicked, creatures can't attack this turn."],
            |d, _| {
                d.kicker = ManaCost::parse("{W}");
                spell(d, vec![Filter::PLAYER], vec![g5(G5Effect::CantCastKickedNoAttacks(0))]);
            },
        ),
        "Primevals' Glorious Rebirth" => s(
            &["Return all legendary permanent cards from your graveyard to the battlefield."],
            // A legendary sorcery (CR 205.4e) needs a legendary creature or planeswalker to cast.
            |d, _| spell(d, vec![], vec![g5(G5Effect::ReturnLegendaryPermanents)]),
        ),
        "Resculpt" => s(
            &["Exile target artifact or creature. Its controller creates a 4/4 blue and red Elemental creature token."],
            |d, t| {
                let token = Effect::CreateToken {
                    who: Who::ControllerOf(0),
                    def: t.grown("elemental_4_4_blue_red"),
                    n: 1,
                };
                spell(d, vec![ARTIFACT_OR_CREATURE], vec![Effect::Exile(0), token]);
            },
        ),
        "Sarkhan, Dragonsoul" => s(
            &[
                "+2: Sarkhan deals 1 damage to each opponent and each creature your opponents control.",
                "\u{2212}3: Sarkhan deals 4 damage to target player or planeswalker.",
                "\u{2212}9: Search your library for any number of Dragon creature cards, put them onto the battlefield, then shuffle.",
            ],
            |d, _| {
                let ping = Effect::DamageEachOpponentAndTheirs {
                    amount: 1,
                    player: true,
                    planeswalkers: false,
                };
                loyalty(d, 2, Ability::new(vec![], vec![ping]));
                loyalty(d, -3, Ability::new(vec![PLAYER_OR_PLANESWALKER], vec![damage(4, Recipient::Target(0))]));
                loyalty(d, -9, Ability::new(vec![], vec![g5(G5Effect::SubtypeCreaturesToBattlefield("Dragon"))]));
            },
        ),
        "Sarkhan Unbroken" => s(
            &[
                "+1: Draw a card, then add one mana of any color.",
                "\u{2212}2: Create a 4/4 red Dragon creature token with flying.",
                "\u{2212}8: Search your library for any number of Dragon creature cards, put them onto the battlefield, then shuffle.",
            ],
            |d, t| {
                loyalty(d, 1, Ability::new(vec![], vec![draw(1), Effect::AddManaAnyColor]));
                let dragon = Effect::CreateToken {
                    who: Who::You,
                    def: t.dragon,
                    n: 1,
                };
                loyalty(d, -2, Ability::new(vec![], vec![dragon]));
                loyalty(d, -8, Ability::new(vec![], vec![g5(G5Effect::SubtypeCreaturesToBattlefield("Dragon"))]));
            },
        ),
        "Serenity" => s(
            &["At the beginning of your upkeep, destroy all artifacts and enchantments. They can't be regenerated."],
            |d, _| {
                let all = g5(G5Effect::DestroyArtifactsEnchantmentsNoRegen);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![all]);
            },
        ),
        "Stubborn Denial" => s(
            &[
                "Counter target noncreature spell unless its controller pays {1}.",
                "Ferocious \u{2014} If you control a creature with power 4 or greater, counter that spell instead.",
            ],
            |d, _| {
                let noncreature = Filter {
                    spell_creature: Some(false),
                    ..SPELL
                };
                spell(d, vec![noncreature], vec![g5(G5Effect::StubbornDenial(0))]);
            },
        ),
        "Temporal Trespass" => s(&["Delve", "Take an extra turn after this one. Exile Temporal Trespass."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![], vec![Effect::ExtraTurn, Effect::ExileSourceSpell]);
        }),
        "Timeless Lotus" => s(&["Timeless Lotus enters tapped.", "{T}: Add {W}{U}{B}{R}{G}."], |d, _| {
            d.enters_tapped = true;
            let wubrg = Color::ALL.into_iter().map(|color| Effect::AddMana { color, n: 1 }).collect();
            activated(d, "", true, vec![], wubrg);
        }),
        "Up the Beanstalk" => s(
            &["When this enchantment enters and whenever you cast a spell with mana value 5 or greater, draw a card."],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                on(d, When::LpPbYouCastMvAtLeast(5), vec![], vec![draw(1)]);
            },
        ),
        "Aetherspouts" => s(
            &["For each attacking creature, its owner puts it on their choice of the top or bottom of their library."],
            |d, _| spell(d, vec![], vec![g5(G5Effect::AttackersTopOrBottom)]),
        ),
        "Angelic Skirmisher" => s(
            &["At the beginning of each combat, choose first strike, vigilance, or lifelink. Creatures you control gain that ability until end of turn."],
            |d, _| {
                let modes = [Keywords::FIRST_STRIKE, Keywords::VIGILANCE, Keywords::LIFELINK]
                    .map(|keywords| Ability::new(vec![], vec![Effect::GrantAll { who: Who::You, keywords }]))
                    .to_vec();
                on_modal(d, When::BeginCombatEachTurn, None, modes);
            },
        ),
        "Battle Angels of Tyr" => s(
            &[
                "Flying, myriad",
                "Whenever this creature deals combat damage to a player, draw a card if that player has more cards in hand than each other player. Then you create a Treasure token if that player controls more lands than each other player. Then you gain 3 life if that player has more life than each other player.",
            ],
            |d, t| {
                // Myriad (CR 702.116): copies attack each other opponent (none with two players).
                d.mana_ext.myriad = 1;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![g5(G5Effect::BattleAngels(t.treasure))]);
            },
        ),
        "Dragon Arch" => s(&["{2}, {T}: You may put a multicolored creature card from your hand onto the battlefield."], |d, _| {
            activated(d, "{2}", true, vec![], vec![g5(G5Effect::MayPutMulticoloredCreatureFromHand)]);
        }),
        "Dragonlord Kolaghan" => s(
            &[
                "Other creatures you control have haste.",
                "Whenever an opponent casts a creature or planeswalker spell with the same name as a card in their graveyard, that player loses 10 life.",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::HASTE);
                // Trigger 0, put on the stack by `Game::g5_spell_cast` (game/grow5.rs).
                on(d, When::Never, vec![], vec![g5(G5Effect::AboutPlayerLosesLife(10))]);
                d.lp_pb.g5_hook = Some((G5Hook::OpponentCastsGraveyardName, 0));
            },
        ),
        "Gandalf the Grey" => s(
            &[
                "Whenever you cast an instant or sorcery spell, choose one that hasn't been chosen \u{2014}",
                "\u{2022} You may tap or untap target permanent.",
                "\u{2022} Gandalf deals 3 damage to each opponent.",
                "\u{2022} Copy target instant or sorcery spell you control. You may choose new targets for the copy.",
                "\u{2022} Put Gandalf on top of its owner's library.",
            ],
            |d, _| {
                // As Henrika: each mode once for this object; back on the battlefield, it's a new one.
                let yours = Filter {
                    controller: Controller::You,
                    spell_instant_or_sorcery: true,
                    ..SPELL
                };
                let modes = vec![
                    Ability::new(vec![PERMANENT], vec![Effect::TapOrUntap(0)]),
                    Ability::new(vec![], vec![damage(3, Recipient::EachOpponent)]),
                    Ability::new(vec![yours], vec![Effect::CopyTargetSpellYouControl { slot: 0, permanent: false }]),
                    Ability::new(vec![], vec![g5(G5Effect::SourceOnTopOfLibrary)]),
                ];
                on_modal(d, When::YouCastInstantOrSorcery, None, modes);
                d.modes_once_ever = true;
            },
        ),
        "Horizon of Progress" => s(
            &[
                "{T}, Pay 1 life: Add one mana of any type that a land you control could produce.",
                "{3}, {T}: You may put a land card from your hand onto the battlefield tapped.",
                "{1}, {T}, Sacrifice this land: Draw a card.",
            ],
            |d, _| {
                // One ability per type (WUBRG, then {C}), each offered while a land could make it
                // (as Incubation Druid, CR 106.7).
                for t in 0..6 {
                    let n = activated(d, "", true, vec![], vec![Effect::LaneS13(S13Effect::AddLandType(t))]);
                    d.activated[n].life = 1;
                }
                activated(d, "{3}", true, vec![], vec![Effect::MayPutLandFromHandTapped]);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Imoti, Celebrant of Bounty" => s(&["Cascade", "Spells you cast with mana value 6 or greater have cascade."], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            // Trigger 1, put on the stack by `Game::g5_spell_cast` with the spell as `extra`
            // (CR 702.85a: the spell's own cascade trigger).
            on(d, When::Never, vec![], vec![Effect::Cascade]);
            d.lp_pb.g5_hook = Some((G5Hook::YourSpellMvSixCascade, 1));
        }),
        "Intuition" => s(
            &["Search your library for three cards and reveal them. Target opponent chooses one. Put that card into your hand and the rest into your graveyard. Then shuffle."],
            |d, _| {
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                spell(d, vec![opponent], vec![g5(G5Effect::Intuition(0))]);
            },
        ),
        "Kyodai, Soul of Kamigawa" => s(
            &[
                "When Kyodai enters, another target permanent gains indestructible for as long as you control Kyodai.",
                "{W}{U}{B}{R}{G}: Kyodai gets +5/+5 until end of turn.",
            ],
            |d, _| {
                let another = Filter { other: true, ..PERMANENT };
                on(d, When::Enters, vec![another], vec![g5(G5Effect::IndestructibleWhileYouControlSource(0))]);
                activated(d, "{W}{U}{B}{R}{G}", false, vec![], vec![Effect::PumpSelf { power: 5, toughness: 5 }]);
            },
        ),
        "Majestic Genesis" => s(
            &["Reveal the top X cards of your library, where X is the greatest mana value of a commander you own on the battlefield or in the command zone. You may put any number of permanent cards from among them onto the battlefield. Put the rest on the bottom of your library in a random order."],
            |d, _| spell(d, vec![], vec![g5(G5Effect::MajesticGenesis)]),
        ),
        "Show and Tell" => s(
            &["Each player may put an artifact, creature, enchantment, or land card from their hand onto the battlefield."],
            |d, _| spell(d, vec![], vec![g5(G5Effect::ShowAndTell)]),
        ),
        "Sivitri, Dragon Master" => s(
            &[
                "+1: Until your next turn, creatures can't attack you or planeswalkers you control unless their controller pays 2 life for each of those creatures.",
                "\u{2212}3: Search your library for a Dragon card, reveal it, put it into your hand, then shuffle.",
                "\u{2212}7: Destroy all non-Dragon creatures.",
                "Sivitri, Dragon Master can be your commander.",
            ],
            |d, _| {
                // "Can be your commander" (CR 903.3d) is deck construction: nothing in play.
                loyalty(d, 1, Ability::new(vec![], vec![g5(G5Effect::LifeAttackTaxUntilYourNextTurn)]));
                loyalty(d, -3, Ability::new(vec![], vec![search(SearchFor::Subtype("Dragon"), SearchTo::Hand)]));
                loyalty(d, -7, Ability::new(vec![], vec![Effect::DestroyAllCreaturesExceptSubtype("Dragon")]));
            },
        ),
        "Smaug the Impenetrable" => s(&["Whenever Smaug is dealt noncombat damage, create that many Treasure tokens."], |d, t| {
            // Trigger 0, put on the stack by `Game::g5_damaged` with the damage as its amount.
            on(d, When::Never, vec![], vec![Effect::CreateTokensAmount { def: t.treasure }]);
            d.lp_pb.g5_hook = Some((G5Hook::NoncombatDamaged, 0));
        }),
        "Steely Resolve" => s(
            &["As this enchantment enters, choose a creature type.", "Creatures of the chosen type have shroud."],
            |d, _| {
                d.choose_creature_type = true;
                static_on(d, Scope::G5CreaturesOfChosenType, false, Keywords::SHROUD);
            },
        ),
        "Sylvia Brightspear" => s(
            &["Partner with Khorvath Brightflame", "Dragons your team controls have double strike."],
            |d, _| {
                // Partner with: "When this creature enters, target player may put Khorvath into
                // their hand from their library" (you, in a two-player game).
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Khorvath Brightflame"]), SearchTo::Hand)]);
                // Your team is you (no team formats); Sylvia isn't a Dragon.
                static_on(d, Scope::OtherYourSubtype("Dragon"), false, Keywords::DOUBLE_STRIKE);
            },
        ),
        "Zurgo and Ojutai" => s(
            &[
                "Zurgo and Ojutai has hexproof as long as it entered this turn.",
                "Whenever one or more Dragons you control deal combat damage to a player or battle, look at the top three cards of your library. Put one of them into your hand and the rest on the bottom of your library in any order. You may return one of those Dragons to its owner's hand.",
            ],
            |d, _| {
                d.lp_pb.g5_hexproof_entered_turn = true; // game/grow5.rs
                let look = Effect::LookAtTop {
                    n: 3,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomAnyOrderTakeOne,
                };
                let when = When::YourSubtypeDealCombatDamageToPlayer("Dragon");
                on(d, when, vec![], vec![look, g5(G5Effect::MayBounceDragonThatHit)]);
            },
        ),
        "Angel's Grace" => s(
            &[
                "Split second",
                "You can't lose the game this turn and your opponents can't win the game this turn. Until end of turn, damage that would reduce your life total to less than 1 reduces it to 1 instead.",
            ],
            |d, _| {
                d.split_second = true; // CR 702.61
                spell(d, vec![], vec![g5(G5Effect::AngelsGrace)]);
            },
        ),
        "Archangel of Strife" => s(
            &[
                "As this creature enters, each player chooses war or peace.",
                "Creatures controlled by players who chose war get +3/+0.",
                "Creatures controlled by players who chose peace get +0/+3.",
            ],
            |d, _| {
                // The choices (CR 614.12) are made as it enters, in APNAP order, before anyone gets
                // priority; the bonuses are `Game::g5_strife` (game/grow5.rs).
                on(d, When::Enters, vec![], vec![g5(G5Effect::WarOrPeace)]);
            },
        ),
        "Crucible of the Spirit Dragon" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Put a storage counter on this land.",
                "{T}, Remove X storage counters from this land: Add X mana in any combination of colors. Spend this mana only to cast Dragon spells or activate abilities of Dragons.",
            ],
            |d, _| {
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
                // Storage counters are the land's own kind (`kind_counters`), as Mage-Ring Network.
                activated(d, "{1}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                // X from 1 to 8: one ability each, offered while that many counters are there.
                for x in 1..=8u8 {
                    let add = Effect::AddRestrictedMana {
                        n: x,
                        use_: RestrictedManaUse::DragonSpellOrAbility,
                    };
                    let n = activated(d, "", true, vec![], vec![add]);
                    d.activated[n].remove_kind_counters = x as i32;
                }
            },
        ),
        "Desolation of Smaug" => s(
            &[
                "Desolation of Smaug deals 3 damage to each non-Dragon creature.",
                "Add four mana in any combination of colors. Spend this mana only to cast Dragon spells.",
            ],
            |d, _| {
                let burn = g5(G5Effect::DamageEachCreatureExceptSubtype(3, "Dragon"));
                let mana = Effect::AddRestrictedMana {
                    n: 4,
                    use_: RestrictedManaUse::DragonSpell,
                };
                spell(d, vec![], vec![burn, mana]);
            },
        ),
        "Flare of Fortitude" => s(
            &[
                "You may sacrifice a nontoken white creature rather than pay this spell's mana cost.",
                "Until end of turn, your life total can't change, and permanents you control gain hexproof and indestructible.",
            ],
            |d, _| {
                d.mana_ext.alt_sacrifice_nontoken_color = Some(0); // as Flare of Malice
                let grant = Effect::GrantAllPermanentsYouControl(Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE));
                spell(d, vec![], vec![g5(G5Effect::LifeLockedThisTurn), grant]);
            },
        ),
        "Helga, Skittish Seer" => s(
            &[
                "Whenever you cast a creature spell with mana value 4 or greater, you draw a card, gain 1 life, and put a +1/+1 counter on Helga.",
                "{T}: Add X mana of any one color, where X is Helga's power. Spend this mana only to cast creature spells with mana value 4 or greater or creature spells with {X} in their mana costs.",
            ],
            |d, _| {
                // Trigger 0, put on the stack by `Game::g5_spell_cast` (game/grow5.rs).
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::Never, vec![], vec![draw(1), gain, Effect::CountersSelf { n: 1 }]);
                d.lp_pb.g5_hook = Some((G5Hook::YouCastCreatureMvFour, 0));
                // One ability per color, as Somberwald Sage's.
                for k in 0..5u8 {
                    let add = g5(G5Effect::AddSourcePowerRestricted(k, RestrictedManaUse::CreatureMvFourOrX));
                    activated(d, "", true, vec![], vec![add]);
                }
            },
        ),
        "Leyline of the Guildpact" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "Each nonland permanent you control is all colors.",
                "Lands you control are every basic land type in addition to their other types.",
            ],
            |d, _| {
                d.leyline = true;
                d.lp_pb.g5_nonland_all_colors = true; // `Game::colors_of` (game/grow5.rs)
                d.lands_every_basic_type = true;
            },
        ),
        "Lorehold, the Historian" => s(
            &[
                "Each instant and sorcery card in your hand has miracle {2}.",
                "At the beginning of each opponent's upkeep, you may discard a card. If you do, draw a card.",
            ],
            |d, _| {
                // Trigger 0: a revealed card's miracle trigger (CR 702.94a), the card as `extra`,
                // put on the stack by `Game::lpns_miracle_answer` (game/lp_ns.rs).
                on(d, When::Never, vec![], vec![g5(G5Effect::MiracleCastWindowExtra)]);
                d.lp_pb.g5_miracle_grant = Some(0);
                // An opponent's upkeep is one that isn't yours.
                let upkeep = When::Upkeep { your_turn_only: false };
                conditional(d, upkeep, Condition::NotYourTurn, vec![], vec![Effect::MayDiscardToDraw]);
            },
        ),
        "Patriarch's Bidding" => s(
            &["Each player chooses a creature type. Each player returns all creature cards of a type chosen this way from their graveyard to the battlefield."],
            |d, _| spell(d, vec![], vec![g5(G5Effect::PatriarchsBidding)]),
        ),
        "Leyline of Mutation" => s(
            &[
                "If this card is in your opening hand, you may begin the game with it on the battlefield.",
                "You may pay {W}{U}{B}{R}{G} rather than pay the mana cost for spells you cast.",
            ],
            |d, _| {
                d.leyline = true;
                // An alternative cost (CR 118.9) for spells cast from your hand that have none of
                // their own: `Game::g5_grant_cost` (game/grow5.rs).
                d.lp_pb.g5_alt_wubrg = true;
            },
        ),
        "Lightstall Inquisitor" => s(
            &["When this creature enters, each opponent exiles a card from their hand and may play that card for as long as it remains exiled. Each spell cast this way costs {1} more to cast. Each land played this way enters tapped."],
            |d, _| on(d, When::Enters, vec![], vec![g5(G5Effect::InquisitorExile)]),
        ),
        "Tannuk, Steadfast Second" => s(
            &["Other creatures you control have haste.", "Artifact cards and red creature cards in your hand have warp {2}{R}."],
            |d, _| {
                static_on(d, Scope::OtherYourCreatures, false, Keywords::HASTE);
                d.lp_pb.g5_warp_grant = true; // warp (CR 702.185): `Game::g5_grant_cost`
            },
        ),
        _ => None,
    }
}

/// The cards scripted here.
pub const PG_GROW_R5_PB_SCRIPTED: &[&str] = &[
    "Aetherspouts",
    "Alrund's Epiphany",
    "Angel's Grace",
    "Angelic Skirmisher",
    "Archangel of Strife",
    "Battle Angels of Tyr",
    "Capture of Jingzhou",
    "City of Traitors",
    "Crucible of the Spirit Dragon",
    "Desolation of Smaug",
    "Dragon Arch",
    "Dragonlord Kolaghan",
    "Emergence Zone",
    "Erode",
    "Flare of Fortitude",
    "Gandalf the Grey",
    "Helga, Skittish Seer",
    "Horizon of Progress",
    "Imoti, Celebrant of Bounty",
    "Intuition",
    "Kiora, Behemoth Beckoner",
    "Klauth's Will",
    "Kyodai, Soul of Kamigawa",
    "Lay Down Arms",
    "Leyline of Mutation",
    "Leyline of the Guildpact",
    "Lightstall Inquisitor",
    "Lorehold, the Historian",
    "Majestic Genesis",
    "Merchant Scroll",
    "Nexus of Fate",
    "Orim's Chant",
    "Patriarch's Bidding",
    "Primevals' Glorious Rebirth",
    "Resculpt",
    "Sarkhan Unbroken",
    "Sarkhan, Dragonsoul",
    "Serenity",
    "Show and Tell",
    "Sivitri, Dragon Master",
    "Smaug the Impenetrable",
    "Steely Resolve",
    "Stubborn Denial",
    "Sylvia Brightspear",
    "Tannuk, Steadfast Second",
    "Temporal Trespass",
    "Timeless Lotus",
    "Up the Beanstalk",
    "Zurgo and Ojutai",
];
