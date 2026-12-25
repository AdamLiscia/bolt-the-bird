//! Cards push 5, lane Q: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_q.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{Fx, W3cGEffect as G, W3cGPlus};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] get +power/+toughness for each ...", continuously, as w3_c_a's.
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Target creature gains flying until end of turn. Draw a card." (Leap, Cloak of Feathers).
fn fly_and_draw(d: &mut CardDef) {
    let fly = Effect::Grant {
        slot: 0,
        keywords: Keywords::FLYING,
    };
    spell(d, vec![CREATURE], vec![fly, draw(1)]);
}

/// "Madness {cost}", as w3_d2's Dark Withering.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Leap" => s(&["Target creature gains flying until end of turn.", "Draw a card."], |d, _| fly_and_draw(d)),
        "Cloak of Feathers" => s(&["Target creature gains flying until end of turn.", "Draw a card."], |d, _| {
            fly_and_draw(d)
        }),
        // The attacking-or-blocking filter as Sudden Strike's.
        "Hamato Ninpō" => s(&["Hamato Ninpō deals 4 damage to target attacking or blocking creature."], |d, _| {
            let target = Filter {
                lpo_attacking_or_blocking: true,
                ..CREATURE
            };
            spell(d, vec![target], vec![damage(4, Recipient::Target(0))]);
        }),
        "Flensermite" => s(&["Infect"], |d, _| d.infect = true),
        "Razor Swine" => s(&["Infect"], |d, _| d.infect = true),
        "Necropede" => s(&["Infect", "When this creature dies, you may put a -1/-1 counter on target creature."], |d, _| {
            d.infect = true;
            may(d, When::Dies, vec![CREATURE], vec![Effect::MinusCounter(0)]);
        }),
        "Wily Goblin" => s(&["When this creature enters, create a Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![token(t.treasure)]);
        }),
        // As w3_d2's Painted Bluffs.
        "Shimmering Grotto" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color."], |d, _| {
            colorless(d);
            let any = ManaSource::of(&Color::ALL);
            d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
        }),
        // As Thalia, Guardian of Thraben.
        "Thorn of Amethyst" => s(&["Noncreature spells cost {1} more to cast."], |d, _| {
            d.mana_ext.noncreature_spell_tax = 1;
        }),
        // You first, then each opponent (as Mindwrack Harpy).
        "Koma's Faithful" => s(&["When this creature dies, each player mills three cards."], |d, _| {
            let mill = vec![Effect::Mill { who: Who::You, n: 3 }, Effect::Mill { who: Who::EachOpponent, n: 3 }];
            on(d, When::Dies, vec![], mill);
        }),
        "Terminal Agony" => s(&["Destroy target creature.", "Madness {B}{R}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Destroy(0)]);
            madness(d, "{B}{R}");
        }),
        // As World Map's first ability.
        "Renegade Map" => s(
            &[
                "This artifact enters tapped.",
                "{T}, Sacrifice this artifact: Search your library for a basic land card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let n = activated(d, "", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Spirit Mantle.
        "Holy Mantle" => s(&["Enchant creature", "Enchanted creature gets +2/+2 and has protection from creatures."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 2, 2, Keywords::NONE);
            d.attached_type_protection = 1 << 1;
        }),
        // As Snapping Voidcraw.
        "Prophet of Distortion" => s(&["Devoid", "{3}{C}: Draw a card."], |d, _| {
            d.colors = [false; 5]; // Devoid (CR 702.114a)
            activated(d, "{3}{C}", false, vec![], vec![draw(1)]);
        }),
        "Scale the Heights" => s(
            &[
                "Put a +1/+1 counter on up to one target creature. You gain 2 life. You may play an additional land this turn.",
                "Draw a card.",
            ],
            |d, _| {
                let e = vec![Effect::Counters { slot: 0, n: 1 }, gain(2), Effect::ExtraLandThisTurn, draw(1)];
                d.spell = Some(up_to(vec![CREATURE], e));
            },
        ),
        "Teferi's Tutelage" => s(
            &[
                "When this enchantment enters, draw a card, then discard a card.",
                "Whenever you draw a card, target opponent mills two cards.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
                let mill = Effect::Mill {
                    who: Who::TargetPlayer(0),
                    n: 2,
                };
                on(d, When::YouDraw, vec![OPPONENT], vec![mill]);
            },
        ),
        "Black Cat" => s(&["When this creature dies, target opponent discards a card at random."], |d, _| {
            let e = Effect::DiscardAtRandom {
                who: Who::TargetPlayer(0),
                n: 1,
            };
            on(d, When::Dies, vec![OPPONENT], vec![e]);
        }),
        "Aragorn and Arwen, Wed" => s(
            &["Whenever Aragorn and Arwen enters or attacks, put a +1/+1 counter on each other creature you control. You gain 1 life for each other creature you control."],
            |d, _| {
                for when in [When::Enters, When::Attacks] {
                    let others = What::CREATURE.other();
                    let e = vec![run(N::Fixed(1), Do::Counters(On::Each(W::You, others))), run(N::Permanents(W::You, others), Do::GainLife(W::You))];
                    on(d, when, vec![], e);
                }
            },
        ),
        "Ill-Gotten Inheritance" => s(
            &[
                "At the beginning of your upkeep, this enchantment deals 1 damage to each opponent and you gain 1 life.",
                "{5}{B}, Sacrifice this enchantment: It deals 4 damage to target opponent and you gain 4 life.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![damage(1, Recipient::EachOpponent), gain(1)]);
                let n = activated(d, "{5}{B}", false, vec![OPPONENT], vec![damage(4, Recipient::Target(0)), gain(4)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As For Mirrodin!'s equipment and Hylda's adventure.
        "Horn of Valhalla // Ysgard's Call" => s(
            &[
                "Equipped creature gets +1/+1 for each creature you control.",
                "Equip {3}",
                "Omen: Create X 1/1 white Soldier creature tokens.",
            ],
            |d, t| {
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerCreatureYouControl);
                equip(d, "{3}");
                omen(d, Ability::new(vec![], vec![Effect::CreateTokensX { def: t.grown("soldier_1_1_white") }]));
                d.adventure = true;
            },
        ),
        "Walker of the Wastes" => s(&["This creature gets +1/+1 for each land you control named Wastes."], |d, _| {
            let wastes = What { named: Some("Wastes"), ..What::LAND };
            per(d, Scope::This, 1, 1, N::Permanents(W::You, wastes));
        }),
        // The back as Ondu Skyruins.
        "Zof Consumption // Zof Bloodbog" => s(
            &["Each opponent loses 4 life and you gain 4 life.", "Back: This land enters tapped.", "Back: {T}: Add {B}."],
            |d, _| {
                spell(d, vec![], vec![Effect::LoseLife { who: Who::EachOpponent, n: 4 }, gain(4)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Zof Bloodbog");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::Black]));
            },
        ),
        "Valiant Veteran" => s(
            &[
                "Other Soldiers you control get +1/+1.",
                "{3}{W}{W}, Exile this card from your graveyard: Put a +1/+1 counter on each Soldier you control.",
            ],
            |d, _| {
                lord(d, "Soldier");
                let e = run(N::Fixed(1), Do::Counters(On::Each(W::You, What::sub(&["Soldier"]))));
                let n = activated(d, "{3}{W}{W}", false, vec![], vec![e]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        "Honor of the Pure" => s(&["White creatures you control get +1/+1."], |d, _| {
            static_on(d, Scope::LpPaYourCreaturesOfColor(0), false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (1, 1);
        }),
        // You first, then each opponent.
        "Howling Golem" => s(&["Whenever this creature attacks or blocks, each player draws a card."], |d, _| {
            for when in [When::Attacks, When::Blocks] {
                on(d, when, vec![], vec![draw(1), Effect::Draw { who: Who::EachOpponent, n: 1 }]);
            }
        }),
        "Generous Visitor" => s(&["Whenever you cast an enchantment spell, put a +1/+1 counter on target creature."], |d, _| {
            on(d, When::YouCastEnchantment, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        // As Ultimecia, Temporal Threat.
        "Subjugator Angel" => s(&["When this creature enters, tap all creatures your opponents control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GrowPc(bolt_core::GrowPcEffect::TapOpponentsCreatures)]);
        }),
        "Deepchannel Mentor" => s(&["Blue creatures you control can't be blocked."], |d, _| {
            static_on(d, Scope::LpPaYourCreaturesOfColor(1), false, Keywords::UNBLOCKABLE);
        }),
        "Frogmite" => s(&["Affinity for artifacts"], |d, _| d.reduction = Some(Reduction::PerArtifactYouControl)),
        "Myr Enforcer" => s(&["Affinity for artifacts"], |d, _| d.reduction = Some(Reduction::PerArtifactYouControl)),
        "Thraben Inspector" => s(&["When this creature enters, investigate."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Bond of Discipline" => s(
            &["Tap all creatures your opponents control. Creatures you control gain lifelink until end of turn."],
            |d, _| {
                let tap = Effect::GrowPc(bolt_core::GrowPcEffect::TapOpponentsCreatures);
                spell(d, vec![], vec![tap, Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK }]);
            },
        ),
        "Dissolve" => s(&["Counter target spell. Scry 1."], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0), Effect::Scry { n: 1 }]);
        }),
        "Silver Raven" => s(&["When this creature enters, scry 1."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Pygmy Kavu" => s(&["When this creature enters, draw a card for each black creature your opponents control."], |d, _| {
            let black = What { color: Some(2), ..What::CREATURE };
            on(d, When::Enters, vec![], vec![run(N::Permanents(W::Opponents, black), Do::Draw(W::You))]);
        }),
        // Chroma counts the green mana symbols in your permanents' costs: devotion to green.
        "Primalcrux" => s(
            &["Chroma — This creature's power and toughness are each equal to the number of green mana symbols in the mana costs of permanents you control."],
            |d, _| {
                let n = N::Devotion([false, false, false, false, true]);
                d.subsystems.w3c_a.cda = Some((Some(n), Some(n)));
            },
        ),
        "Fungal Sprouting" => s(
            &["Create X 1/1 green Saproling creature tokens, where X is the greatest power among creatures you control."],
            |d, t| {
                let n = N::Greatest(Stat::Power, W::You, What::CREATURE);
                spell(d, vec![], vec![run(n, Do::Tokens { who: W::You, def: t.grown("saproling_1_1_green") })]);
            },
        ),
        "Drown in Filth" => s(
            &["Choose target creature. Mill four cards, then that creature gets -1/-1 until end of turn for each land card in your graveyard."],
            |d, _| {
                let shrink = run(N::Cards(W::You, What::LAND), Do::Pump { on: On::Slot(0), power: -1, toughness: -1 });
                spell(d, vec![CREATURE], vec![Effect::Mill { who: Who::You, n: 4 }, shrink]);
            },
        ),
        // As w3_d12's look (any order on the bottom).
        "Peer Through Depths" => s(
            &["Look at the top five cards of your library. You may reveal an instant or sorcery card from among them and put it into your hand. Put the rest on the bottom of your library in any order."],
            |d, _| {
                let rest_to = LookRest::LpGuBottomAnyOrder;
                let look = Effect::LookAtTop { n: 5, pick: Pick::InstantOrSorcery, chosen_to: LookTo::Hand, rest_to };
                spell(d, vec![], vec![look]);
            },
        ),
        // The power as it last existed (CR 608.2h); its controller as it was destroyed.
        "Grisly Spectacle" => s(
            &["Destroy target nonartifact creature. Its controller mills cards equal to that creature's power."],
            |d, _| {
                let target = Filter { nonartifact: true, ..CREATURE };
                let destroy = W3cAEffect::Destroy(On::Slot(0)).effect();
                spell(d, vec![target], vec![destroy, run(N::Slot(0, Stat::Power), Do::Mill(W::Slot(0)))]);
            },
        ),
        "Team Transmitter" => s(&["Whenever a Hero you control enters, you gain 1 life.", "{T}: Add one mana of any color."], |d, _| {
            on(d, When::AnotherYouControlEntersWithSubtype("Hero"), vec![], vec![gain(1)]);
            d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Mouse Trapper" => s(
            &["Valiant — Whenever this creature becomes the target of a spell or ability you control for the first time each turn, tap target creature an opponent controls."],
            |d, _| on(d, When::W3cFValiant, vec![OPP_CREATURE], vec![Effect::Tap(0)]),
        ),
        // As Falcon's Wing Harness.
        "Mechanical Glider" => s(
            &["When this Equipment enters, attach it to target creature you control.", "Equipped creature has flying.", "Equip {2}"],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
                attached(d, false, 0, 0, Keywords::FLYING);
                equip(d, "{2}");
            },
        ),
        "Trail of Evidence" => s(&["Whenever you cast an instant or sorcery spell, investigate."], |d, t| {
            on(d, When::YouCastInstantOrSorcery, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Yotian Dissident" => s(&["Whenever an artifact you control enters, put a +1/+1 counter on target creature you control."], |d, _| {
            on(d, When::ArtifactYouControlEnters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Skyreaping" => s(&["Skyreaping deals damage to each creature with flying equal to your devotion to green."], |d, _| {
            let fliers = What { keywords: Some(Keywords::FLYING), ..What::CREATURE };
            let n = N::Devotion([false, false, false, false, true]);
            spell(d, vec![], vec![run(n, Do::Damage(To::Objects(On::Each(W::Everyone, fliers))))]);
        }),
        // As Goblin Chirurgeon's cost.
        "Arms Dealer" => s(&["{1}{R}, Sacrifice a Goblin: This creature deals 4 damage to target creature."], |d, _| {
            let n = activated(d, "{1}{R}", false, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        "Death Cultist" => s(&["Sacrifice this creature: Target player loses 1 life and you gain 1 life."], |d, _| {
            let lose = Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 };
            let n = activated(d, "", false, vec![Filter::PLAYER], vec![lose, gain(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Boots of Speed" => s(&["Equipped creature gets +1/+0 and has haste.", "Equip {1}"], |d, _| {
            attached(d, false, 1, 0, Keywords::HASTE);
            equip(d, "{1}");
        }),
        "Sorin's Thirst" => s(&["Sorin's Thirst deals 2 damage to target creature and you gain 2 life."], |d, _| {
            spell(d, vec![CREATURE], vec![damage(2, Recipient::Target(0)), gain(2)]);
        }),
        // As Purify the Grave.
        "Cremate" => s(&["Exile target card from a graveyard.", "Draw a card."], |d, _| {
            spell(d, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0), draw(1)]);
        }),
        "Malcator's Watcher" => s(&["When this creature dies, draw a card."], |d, _| on(d, When::Dies, vec![], vec![draw(1)])),
        "Flick a Coin" => s(
            &["Flick a Coin deals 1 damage to any target. You create a Treasure token.", "Draw a card."],
            |d, t| spell(d, vec![Filter::ANY], vec![damage(1, Recipient::Target(0)), token(t.treasure), draw(1)]),
        ),
        "Gorgon Flail" => s(&["Equipped creature gets +1/+1 and has deathtouch.", "Equip {2}"], |d, _| {
            attached(d, false, 1, 1, Keywords::DEATHTOUCH);
            equip(d, "{2}");
        }),
        "Inspiring Veteran" => s(&["Other Knights you control get +1/+1."], |d, _| lord(d, "Knight")),
        // As Nazgûl's.
        "Uruk-hai Berserker" => s(&["When this creature enters, the Ring tempts you."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts)]);
        }),
        "The Black Breath" => s(&["Creatures your opponents control get -1/-1 until end of turn. The Ring tempts you."], |d, _| {
            let shrink = Effect::PumpAll { who: Who::EachOpponent, power: -1, toughness: -1 };
            spell(d, vec![], vec![shrink, Effect::Subsystem(bolt_core::effect::SubsystemEffect::RingTempts)]);
        }),
        "Scatter Arc" => s(&["Counter target noncreature spell.", "Draw a card."], |d, _| {
            let noncreature = Filter { spell_creature: Some(false), ..SPELL };
            spell(d, vec![noncreature], vec![Effect::Counter(0), draw(1)]);
        }),
        "Stony Strength" => s(&["Put a +1/+1 counter on target creature you control. Untap that creature."], |d, _| {
            spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::UntapTarget(0)]);
        }),
        "Sandstorm Verge" => s(&["{T}: Add {C}.", "{3}, {T}: Target creature can't block this turn. Activate only as a sorcery."], |d, _| {
            colorless(d);
            let n = activated(d, "{3}", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
            d.activated[n].sorcery = true;
        }),
        "Mardu Banner" => s(&["{T}: Add {R}, {W}, or {B}.", "{R}{W}{B}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::Red, Color::White, Color::Black]));
            let n = activated(d, "{R}{W}{B}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        "Need for Speed" => s(&["Sacrifice a land: Target creature gains haste until end of turn."], |d, _| {
            let n = activated(d, "", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            d.activated[n].sacrifice_land = true;
        }),
        "Cloak of the Bat" => s(&["Equipped creature has flying and haste.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::FLYING.with(Keywords::HASTE));
            equip(d, "{2}");
        }),
        "Aegis of the Gods" => s(&["You have hexproof."], |d, _| d.player_hexproof = true),
        "Boggart Birth Rite" => s(&["Return target Goblin card from your graveyard to your hand."], |d, _| {
            let goblin = Filter { subtype: Some("Goblin"), ..graveyard_cards(false, Controller::You) };
            spell(d, vec![goblin], vec![Effect::Bounce(0)]);
        }),
        // The target filter as Shrieking Sprite's (w3_s9), without "other".
        "Vedalken Mastermind" => s(&["{U}, {T}: Return target permanent you control to its owner's hand."], |d, _| {
            let yours = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                controller: Controller::You,
                ..Filter::ANY
            };
            activated(d, "{U}", true, vec![yours], vec![Effect::Bounce(0)]);
        }),
        "Basri's Solidarity" => s(&["Put a +1/+1 counter on each creature you control."], |d, _| {
            spell(d, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
        }),
        "Savor" => s(&["Target creature gets -2/-2 until end of turn. Create a Food token."], |d, t| {
            spell(d, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }, token(t.food)]);
        }),
        "Huatli's Raptor" => s(&["When this creature enters, proliferate."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Proliferate]);
        }),
        "Armor of Shadows" => s(&["Until end of turn, target creature gets +1/+0 and gains indestructible."], |d, _| {
            let e = vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }, Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }];
            spell(d, vec![CREATURE], e);
        }),
        "Pyrite Spellbomb" => s(&["{R}, Sacrifice this artifact: It deals 2 damage to any target.", "{1}, Sacrifice this artifact: Draw a card."], |d, _| {
            let n = activated(d, "{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            d.activated[n].sacrifice_self = true;
            let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        // The discard trigger as Liliana's Caress's, with "that player" the discarding opponent.
        "Fell Specter" => s(
            &["When this creature enters, target opponent discards a card.", "Whenever an opponent discards a card, that player loses 2 life."],
            |d, _| {
                on(d, When::Enters, vec![OPPONENT], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 1 }]);
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::Any) };
                on(d, When::OpponentDiscards, vec![that], vec![Effect::LoseLife { who: Who::ThatPlayer, n: 2 }]);
            },
        ),
        "Vicious Rumors" => s(
            &["Vicious Rumors deals 1 damage to each opponent. Each opponent discards a card, then mills a card. You gain 1 life."],
            |d, _| {
                let e = vec![
                    damage(1, Recipient::EachOpponent),
                    Effect::Discard { who: Who::EachOpponent, n: 1 },
                    Effect::Mill { who: Who::EachOpponent, n: 1 },
                    gain(1),
                ];
                spell(d, vec![], e);
            },
        ),
        // As Eel Umbra.
        "Boar Umbra" => s(&["Enchant creature", "Enchanted creature gets +3/+3.", "Umbra armor"], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 3, 3, Keywords::NONE);
            d.umbra_armor = true;
        }),
        "Gold Rush" => s(
            &["Create a Treasure token. Until end of turn, up to one target creature gets +2/+2 for each Treasure you control."],
            |d, t| {
                let pump = run(N::Permanents(W::You, What::sub(&["Treasure"])), Do::Pump { on: On::Slot(0), power: 2, toughness: 2 });
                d.spell = Some(up_to(vec![CREATURE], vec![token(t.treasure), pump]));
            },
        ),
        "Essence Harvest" => s(
            &["Target player loses X life and you gain X life, where X is the greatest power among creatures you control."],
            |d, _| {
                let keep = W3cAEffect::Keep(N::Greatest(Stat::Power, W::You, What::CREATURE)).effect();
                let e = vec![keep, run(N::Kept, Do::LoseLife(W::Slot(0))), run(N::Kept, Do::GainLife(W::You))];
                spell(d, vec![Filter::PLAYER], e);
            },
        ),
        "Foresee" => s(&["Scry 4, then draw two cards."], |d, _| spell(d, vec![], vec![Effect::Scry { n: 4 }, draw(2)])),
        "Vivisurgeon's Insight" => s(&["Draw three cards. Proliferate."], |d, _| spell(d, vec![], vec![draw(3), Effect::Proliferate])),
        "Jhoira's Toolbox" => s(&["{2}: Regenerate target artifact creature."], |d, _| {
            let target = Filter { artifact_cards: true, ..CREATURE };
            activated(d, "{2}", false, vec![target], vec![Effect::Regenerate(0)]);
        }),
        "Madcap Skills" => s(&["Enchant creature", "Enchanted creature gets +3/+0 and has menace."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 3, 0, Keywords::MENACE);
        }),
        "War Report" => s(
            &["You gain life equal to the number of creatures on the battlefield plus the number of artifacts on the battlefield."],
            |d, _| {
                const BOTH: [N; 2] = [N::Permanents(W::Everyone, What::CREATURE), N::Permanents(W::Everyone, What::ARTIFACT)];
                spell(d, vec![], vec![run(N::Sum(&BOTH), Do::GainLife(W::You))]);
            },
        ),
        "Vinelasher Kudzu" => s(&["Landfall — Whenever a land you control enters, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Blue Sun's Zenith.
        "Braingeyser" => s(&["Target player draws X cards."], |d, _| spell(d, vec![Filter::PLAYER], vec![Effect::DrawXTarget(0)])),
        "Shivan Branch-Burner" => s(&["Convoke"], |d, _| d.mana_ext.convoke = true),
        "Heroes' Reunion" => s(&["Target player gains 7 life."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::GainLife { who: Who::TargetPlayer(0), n: 7 }]);
        }),
        // The regeneration as pre_ra's "another target Elf".
        "Mad Auntie" => s(&["Other Goblin creatures you control get +1/+1.", "{T}: Regenerate another target Goblin."], |d, _| {
            lord(d, "Goblin");
            let goblin = Filter { subtype: Some("Goblin"), other: true, ..CREATURE };
            activated(d, "", true, vec![goblin], vec![Effect::Regenerate(0)]);
        }),
        "Flying Crane Technique" => s(
            &["Untap all creatures you control. They gain flying and double strike until end of turn."],
            |d, _| {
                let k = Keywords::FLYING.with(Keywords::DOUBLE_STRIKE);
                spell(d, vec![], vec![Effect::UntapCreaturesYouControl, Effect::GrantAll { who: Who::You, keywords: k }]);
            },
        ),
        // As Eidolon of Rhetoric.
        "Arcane Laboratory" => s(&["Each player can't cast more than one spell each turn."], |d, _| {
            d.lp_pb.one_spell_each_turn = true;
        }),
        "Beacon of Tomorrows" => s(
            &["Target player takes an extra turn after this one. Shuffle Beacon of Tomorrows into its owner's library."],
            |d, _| {
                spell(d, vec![Filter::PLAYER], vec![Effect::ExtraTurnFor(0)]);
                d.shuffle_on_resolve = true;
            },
        ),
        "Respite" => s(
            &["Prevent all combat damage that would be dealt this turn. You gain 1 life for each attacking creature."],
            |d, _| {
                let attackers = What { attacking: true, ..What::CREATURE };
                let e = vec![Effect::PreventAllCombatDamageThisTurn, run(N::Permanents(W::Everyone, attackers), Do::GainLife(W::You))];
                spell(d, vec![], e);
            },
        ),
        "Chain Devil" => s(
            &["Animate Chains — When this creature enters, each player sacrifices a nontoken creature of their choice."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::EachPlayerSacrificesNontokenCreature]),
        ),
        "Icewind Stalwart" => s(
            &["Protection Fighting Style — When this creature enters, exile up to one target non-Warrior creature you control, then return it to the battlefield under its owner's control."],
            |d, _| {
                let target = Filter { not_subtype: Some("Warrior"), ..YOUR_CREATURE };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![target], vec![Effect::BlinkSlotToOwner(0)]) });
            },
        ),
        // As Sakura-Tribe Scout.
        "Scaled Herbalist" => s(&["{T}: You may put a land card from your hand onto the battlefield."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::MayPutLandFromHand]);
        }),
        // The Phyrexian pip as Solphim's.
        "Moltensteel Dragon" => s(&["{R/P}: This creature gets +1/+0 until end of turn."], |d, _| {
            let n = activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            d.activated[n].phyrexian = [0, 0, 0, 1, 0];
        }),
        "Dreamdrinker Vampire" => s(
            &["{1}{B}: Adapt 1.", "Whenever one or more +1/+1 counters are put on this creature, it gains menace until end of turn."],
            |d, _| {
                activated(d, "{1}{B}", false, vec![], vec![Effect::AdaptSelf(1)]);
                on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::GrantSelf { keywords: Keywords::MENACE }]);
            },
        ),
        // Suspend as Glimpse of Tomorrow's.
        "Mox Tantalite" => s(&["Suspend 3—{0}", "{T}: Add one mana of any color."], |d, _| {
            d.zones.no_mana_cost = true;
            d.mana = Some(ManaSource::of(&Color::ALL));
            let n = activated(d, "{0}", false, vec![], vec![Effect::SuspendSource(3)]);
            d.activated[n].plot = true;
            d.activated[n].sorcery = true;
        }),
        // As Semester's End (a creature gets the +1/+1 counter).
        "Long Road Home" => s(
            &["Exile target creature. At the beginning of the next end step, return that card to the battlefield under its owner's control with a +1/+1 counter on it."],
            |d, _| spell(d, vec![CREATURE], vec![Effect::ExileReturnNextEndStepWithCounter(0)]),
        ),
        "Hopeless Nightmare" => s(
            &[
                "When this enchantment enters, each opponent discards a card and loses 2 life.",
                "When this enchantment is put into a graveyard from the battlefield, scry 2.",
                "{2}{B}: Sacrifice this enchantment.",
            ],
            |d, _| {
                let e = vec![Effect::Discard { who: Who::EachOpponent, n: 1 }, Effect::LoseLife { who: Who::EachOpponent, n: 2 }];
                on(d, When::Enters, vec![], e);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::Scry { n: 2 }]);
                activated(d, "{2}{B}", false, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Loam Lion" => s(&["This creature gets +1/+2 as long as you control a Forest."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            (st.power, st.toughness) = (1, 2);
            st.condition = Some(StaticCondition::LpPbControlSubtype("Forest"));
        }),
        // The damage as w2_l3's per-Goblin damage.
        "Munitions Expert" => s(
            &["When this creature enters, you may have it deal damage to target creature or planeswalker equal to the number of Goblins you control."],
            |d, _| {
                let e = Effect::LaneLpPa(bolt_core::LpPaEffect::DamageSlotPerSubtypeYouControl { slot: 0, sub: "Goblin" });
                let target = Filter { players: false, ..CREATURE_OR_PLANESWALKER };
                may(d, When::Enters, vec![target], vec![e]);
            },
        ),
        "Heartless Pillage" => s(
            &["Target opponent discards two cards.", "Raid — If you attacked this turn, create a Treasure token."],
            |d, t| {
                let e = vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }, Effect::StopUnlessCondition, token(t.treasure)];
                let mut a = Ability::new(vec![OPPONENT], e);
                a.condition = Some(Condition::Attacked);
                d.spell = Some(a);
            },
        ),
        "Undertaker" => s(&["{B}, {T}, Discard a card: Return target creature card from your graveyard to your hand."], |d, _| {
            let n = activated(d, "{B}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            d.activated[n].discard_any_card = true;
        }),
        // As Kenrith's Transformation.
        "Frogify" => s(
            &["Enchant creature", "Enchanted creature loses all abilities and is a blue Frog creature with base power and toughness 1/1."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Frog");
                d.enchanted_card_types_become = Some(Types { creature: true, ..Types::default() });
                d.statics.push(Static {
                    scope: Scope::Attached,
                    lose_abilities: true,
                    base_pt: Some((1, 1)),
                    set_colors: Some([false, true, false, false, false]),
                    subtype: None,
                    protection: [false; 5],
                    scale: None,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    becomes_land: false,
                });
            },
        ),
        "Samut, Tyrant Smasher" => s(
            &["Creatures you control have haste.", "−1: Target creature gets +2/+1 and gains haste until end of turn. Scry 1."],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                let e = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                    Effect::Scry { n: 1 },
                ];
                loyalty(d, -1, Ability::new(vec![CREATURE], e));
            },
        ),
        // The enchanted player's upkeep as Tenuous Truce's end step.
        "Curse of the Bloody Tome" => s(
            &["Enchant player", "At the beginning of enchanted player's upkeep, that player mills two cards."],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let mill = Effect::Mill { who: Who::ActivePlayer, n: 2 };
                conditional(d, When::Upkeep { your_turn_only: false }, Condition::LpPdEnchantedPlayersTurn, vec![], vec![mill]);
            },
        ),
        // Entwine as Tooth and Nail's.
        "Gravedig" => s(
            &[
                "Choose one —",
                "• Target player creates a 2/2 black Zombie creature token.",
                "• Return target creature card from your graveyard to your hand.",
                "Entwine {2}",
            ],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.zombie, n: 1 };
                let card = graveyard_cards(true, Controller::You);
                modes(
                    d,
                    vec![
                        Ability::new(vec![Filter::PLAYER], vec![zombie]),
                        Ability::new(vec![card], vec![Effect::Bounce(0)]),
                        Ability::new(vec![Filter::PLAYER, card], vec![zombie, Effect::Bounce(1)]),
                    ],
                );
                d.entwine = ManaCost::parse("{2}");
            },
        ),
        // Ninjutsu as w4_c_zonecast2's; "that player" as Heavy Power Hammer's.
        "Throat Slitter" => s(
            &["Ninjutsu {2}{B}", "Whenever this creature deals combat damage to a player, destroy target nonblack creature that player controls."],
            |d, _| {
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu)]);
                d.activated[n].lpcl_ninjutsu = true;
                let theirs = Filter {
                    controller: Controller::Opponent,
                    mp_that_player: true,
                    not_color: Some(Color::Black as u8),
                    ..CREATURE
                };
                on(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // The d20 table as Chaos Channeler's.
        "Hoarding Ogre" => s(
            &[
                "Whenever this creature attacks, roll a d20.",
                "1—9 | Create a Treasure token.",
                "10—19 | Create two Treasure tokens.",
                "20 | Create three Treasure tokens.",
            ],
            |d, t| {
                let n = |n: u8| vec![Effect::CreateToken { who: Who::You, def: t.treasure, n }];
                let rows: Vec<(u32, Vec<Effect>)> = vec![(1, n(1)), (10, n(2)), (20, n(3))];
                let rows: Vec<(u32, Fx)> = rows.into_iter().map(|(k, v)| (k, &*Box::leak(v.into_boxed_slice()))).collect();
                let roll = Effect::LaneW3cG(G::RollTable { sides: 20, plus: W3cGPlus::Nothing, rows: Box::leak(rows.into_boxed_slice()) });
                on(d, When::Attacks, vec![], vec![roll]);
            },
        ),
        _ => None,
    }
}

pub const W5_Q_SCRIPTED: &[&str] = &[
    "Leap",
    "Cloak of Feathers",
    "Hamato Ninpō",
    "Flensermite",
    "Razor Swine",
    "Necropede",
    "Wily Goblin",
    "Shimmering Grotto",
    "Thorn of Amethyst",
    "Koma's Faithful",
    "Terminal Agony",
    "Renegade Map",
    "Holy Mantle",
    "Prophet of Distortion",
    "Scale the Heights",
    "Teferi's Tutelage",
    "Black Cat",
    "Aragorn and Arwen, Wed",
    "Ill-Gotten Inheritance",
    "Horn of Valhalla // Ysgard's Call",
    "Walker of the Wastes",
    "Zof Consumption // Zof Bloodbog",
    "Valiant Veteran",
    "Honor of the Pure",
    "Howling Golem",
    "Generous Visitor",
    "Subjugator Angel",
    "Deepchannel Mentor",
    "Frogmite",
    "Myr Enforcer",
    "Thraben Inspector",
    "Bond of Discipline",
    "Dissolve",
    "Silver Raven",
    "Pygmy Kavu",
    "Primalcrux",
    "Fungal Sprouting",
    "Drown in Filth",
    "Peer Through Depths",
    "Grisly Spectacle",
    "Team Transmitter",
    "Mouse Trapper",
    "Mechanical Glider",
    "Trail of Evidence",
    "Yotian Dissident",
    "Skyreaping",
    "Arms Dealer",
    "Death Cultist",
    "Boots of Speed",
    "Sorin's Thirst",
    "Cremate",
    "Malcator's Watcher",
    "Flick a Coin",
    "Gorgon Flail",
    "Inspiring Veteran",
    "Uruk-hai Berserker",
    "The Black Breath",
    "Scatter Arc",
    "Stony Strength",
    "Sandstorm Verge",
    "Mardu Banner",
    "Need for Speed",
    "Cloak of the Bat",
    "Aegis of the Gods",
    "Boggart Birth Rite",
    "Vedalken Mastermind",
    "Basri's Solidarity",
    "Savor",
    "Huatli's Raptor",
    "Armor of Shadows",
    "Pyrite Spellbomb",
    "Fell Specter",
    "Vicious Rumors",
    "Boar Umbra",
    "Gold Rush",
    "Essence Harvest",
    "Foresee",
    "Vivisurgeon's Insight",
    "Jhoira's Toolbox",
    "Madcap Skills",
    "War Report",
    "Vinelasher Kudzu",
    "Braingeyser",
    "Shivan Branch-Burner",
    "Heroes' Reunion",
    "Mad Auntie",
    "Flying Crane Technique",
    "Arcane Laboratory",
    "Beacon of Tomorrows",
    "Respite",
    "Chain Devil",
    "Icewind Stalwart",
    "Scaled Herbalist",
    "Moltensteel Dragon",
    "Dreamdrinker Vampire",
    "Mox Tantalite",
    "Long Road Home",
    "Hopeless Nightmare",
    "Loam Lion",
    "Munitions Expert",
    "Heartless Pillage",
    "Undertaker",
    "Frogify",
    "Samut, Tyrant Smasher",
    "Curse of the Bloody Tome",
    "Gravedig",
    "Throat Slitter",
    "Hoarding Ogre",
];
