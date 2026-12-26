//! Cards push 5, lane scope: the cards core lane scope's pieces unlock (bolt-core
//! game/w5c_scope.rs): lords over anyone's creatures by color or subtype, "other [color]
//! creatures you control", nontoken / commander / attacking / tapped-legendary scopes, mountainwalk,
//! flash for a kind of spell, can't be blocked by greater power, monstrosity N.
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_scope.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cKEffect};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{W4cP910What, W4cP910When, W5cFlashFor, W5cScopeEffect, W5cScopeOf as Of, W5cWhose};

const WHITE: u8 = 1;
const BLUE: u8 = 2;
const BLACK: u8 = 4;
const RED: u8 = 8;
const GREEN: u8 = 16;

/// Creatures you control.
const YOURS: Of = Of::YOUR_CREATURES;
/// Every creature, anyone's.
const ALL: Of = Of::CREATURES;
/// "All Sliver creatures".
const SLIVERS: &[Of] = &[Of {
    subtypes: &["Sliver"],
    ..ALL
}];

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

/// Count on resolution, then do it (push 3 core lane A, game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// A static over the permanents in any of `of` (each once): +`power`/+`toughness` and `keywords`.
fn anthem(d: &mut CardDef, of: &'static [Of], power: i32, toughness: i32, keywords: Keywords) {
    static_on(d, Scope::W5cScope(of), false, keywords);
    let st = d.statics.last_mut().expect("just added");
    (st.power, st.toughness) = (power, toughness);
}

/// "`cost`: Monstrosity `n`." (CR 701.37).
fn monstrosity(d: &mut CardDef, cost: &str, n: u8) {
    let e = Effect::LaneW5cScope(W5cScopeEffect::Monstrosity { n, count: None });
    activated(d, cost, false, vec![], vec![e]);
}

/// "You may cast `kind` spells as though they had flash."
fn flash_for(d: &mut CardDef, kind: W5cFlashFor) {
    d.lp_pb.w5c_scope.flash = Some(kind);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- commander creatures ----
        "Bastion Protector" => s(
            &["Commander creatures you control get +2/+2 and have indestructible."],
            |d, _| anthem(d, &[Of { commander: true, ..YOURS }], 2, 2, Keywords::INDESTRUCTIBLE),
        ),
        // "Commanders you control" are permanents of any type (a planeswalker commander too).
        "Guardian Augmenter" => s(
            &["Commander creatures you control get +2/+2.", "Commanders you control have hexproof."],
            |d, _| {
                anthem(d, &[Of { commander: true, ..YOURS }], 2, 2, Keywords::NONE);
                let commanders = &[Of { permanents: true, commander: true, ..YOURS }];
                anthem(d, commanders, 0, 0, Keywords::HEXPROOF);
            },
        ),
        "Bloodsworn Steward" => s(
            &["Commander creatures you control get +2/+2 and have haste."],
            |d, _| anthem(d, &[Of { commander: true, ..YOURS }], 2, 2, Keywords::HASTE),
        ),
        // ---- the Lieges: "other [color] creatures you control", one static per color ----
        "Creakwood Liege" => s(
            &[
                "Other black creatures you control get +1/+1.",
                "Other green creatures you control get +1/+1.",
                "At the beginning of your upkeep, you may create a 1/1 black and green Worm creature token.",
            ],
            |d, t| {
                anthem(d, &[Of { colors: BLACK, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                anthem(d, &[Of { colors: GREEN, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                let worm = Effect::CreateToken { who: Who::You, def: t.worm_black_green, n: 1 };
                may(d, When::Upkeep { your_turn_only: true }, vec![], vec![worm]);
            },
        ),
        "Murkfiend Liege" => s(
            &[
                "Other green creatures you control get +1/+1.",
                "Other blue creatures you control get +1/+1.",
                "Untap all green and/or blue creatures you control during each other player's untap step.",
            ],
            |d, _| {
                anthem(d, &[Of { colors: GREEN, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                anthem(d, &[Of { colors: BLUE, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                d.lp_pb.w5c_scope.untap_on_others = Some(&[Of { colors: GREEN | BLUE, ..YOURS }]);
            },
        ),
        "Balefire Liege" => s(
            &[
                "Other red creatures you control get +1/+1.",
                "Other white creatures you control get +1/+1.",
                "Whenever you cast a red spell, this creature deals 3 damage to target player or planeswalker.",
                "Whenever you cast a white spell, you gain 3 life.",
            ],
            |d, _| {
                anthem(d, &[Of { colors: RED, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                anthem(d, &[Of { colors: WHITE, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                let hit = damage(3, Recipient::Target(0));
                on(d, When::YouCastColor(Color::Red as usize), vec![PLAYER_OR_PLANESWALKER], vec![hit]);
                let gain = Effect::GainLife { who: Who::You, n: 3 };
                on(d, When::YouCastColor(Color::White as usize), vec![], vec![gain]);
            },
        ),
        // "Destroy target creature if it's tapped": any creature may be targeted; it's checked as the
        // trigger resolves.
        "Deathbringer Liege" => s(
            &[
                "Other white creatures you control get +1/+1.",
                "Other black creatures you control get +1/+1.",
                "Whenever you cast a white spell, you may tap target creature.",
                "Whenever you cast a black spell, you may destroy target creature if it's tapped.",
            ],
            |d, _| {
                anthem(d, &[Of { colors: WHITE, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                anthem(d, &[Of { colors: BLACK, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                // Simultaneous triggers stack in definition order, the last on top: the black (destroy)
                // trigger is defined first so that, for a white-and-black spell, the tap resolves
                // first and the destroy then sees the creature tapped.
                let destroy = Effect::LaneW5cScope(W5cScopeEffect::DestroyTappedSlot(0));
                may(d, When::YouCastColor(Color::Black as usize), vec![CREATURE], vec![destroy]);
                may(d, When::YouCastColor(Color::White as usize), vec![CREATURE], vec![Effect::Tap(0)]);
            },
        ),
        "Glen Elendra Liege" => s(
            &["Other blue creatures you control get +1/+1.", "Other black creatures you control get +1/+1."],
            |d, _| {
                anthem(d, &[Of { colors: BLUE, other: true, ..YOURS }], 1, 1, Keywords::NONE);
                anthem(d, &[Of { colors: BLACK, other: true, ..YOURS }], 1, 1, Keywords::NONE);
            },
        ),
        // ---- nontoken creatures you control ----
        "Thraben Watcher" => s(
            &["Other nontoken creatures you control get +1/+1 and have vigilance."],
            |d, _| anthem(d, &[Of { nontoken: true, other: true, ..YOURS }], 1, 1, Keywords::VIGILANCE),
        ),
        "Always Watching" => s(
            &["Nontoken creatures you control get +1/+1 and have vigilance."],
            |d, _| anthem(d, &[Of { nontoken: true, ..YOURS }], 1, 1, Keywords::VIGILANCE),
        ),
        // ---- lords over anyone's creatures ----
        "Bad Moon" => s(&["Black creatures get +1/+1."], |d, _| {
            anthem(d, &[Of { colors: BLACK, ..ALL }], 1, 1, Keywords::NONE)
        }),
        "Celestial Crusader" => s(&["Split second", "Other white creatures get +1/+1."], |d, _| {
            d.split_second = true;
            anthem(d, &[Of { colors: WHITE, other: true, ..ALL }], 1, 1, Keywords::NONE);
        }),
        "Field Marshal" => s(
            &["Other Soldier creatures get +1/+1 and have first strike."],
            |d, _| anthem(d, &[Of { subtypes: &["Soldier"], other: true, ..ALL }], 1, 1, Keywords::FIRST_STRIKE),
        ),
        "Lord of the Undead" => s(
            &[
                "Other Zombie creatures get +1/+1.",
                "{1}{B}, {T}: Return target Zombie card from your graveyard to your hand.",
            ],
            |d, _| {
                anthem(d, &[Of { subtypes: &["Zombie"], other: true, ..ALL }], 1, 1, Keywords::NONE);
                let zombie = Filter { subtype: Some("Zombie"), ..graveyard_cards(false, Controller::You) };
                activated(d, "{1}{B}", true, vec![zombie], vec![Effect::Bounce(0)]);
            },
        ),
        "Elvish Champion" => s(
            &["Other Elf creatures get +1/+1 and have forestwalk."],
            |d, _| anthem(d, &[Of { subtypes: &["Elf"], other: true, ..ALL }], 1, 1, Keywords::FORESTWALK),
        ),
        // Mountainwalk has no keyword: core lane scope's `landwalk` over the same creatures.
        "Goblin King" => s(&["Other Goblins get +1/+1 and have mountainwalk."], |d, _| {
            const GOBLINS: &[Of] = &[Of { subtypes: &["Goblin"], other: true, ..ALL }];
            anthem(d, GOBLINS, 1, 1, Keywords::NONE);
            d.lp_pb.w5c_scope.landwalk = Some((GOBLINS, "Mountain"));
        }),
        // One static over both parts, so a Zombie Skeleton gets +1/+1 once.
        "Death Baron" => s(
            &["Skeletons you control and other Zombies you control get +1/+1 and have deathtouch."],
            |d, _| {
                let of = &[Of { subtypes: &["Skeleton"], ..YOURS }, Of { subtypes: &["Zombie"], other: true, ..YOURS }];
                anthem(d, of, 1, 1, Keywords::DEATHTOUCH);
            },
        ),
        "Spider-Ham, Peter Porker" => s(
            &[
                "When Spider-Ham enters, create a Food token.",
                "Animal May-Ham \u{2014} Other Spiders, Boars, Bats, Bears, Birds, Cats, Dogs, Frogs, Jackals, Lizards, Mice, Otters, Rabbits, Raccoons, Rats, Squirrels, Turtles, and Wolves you control get +1/+1.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
                let animals = &[Of {
                    subtypes: &[
                        "Spider", "Boar", "Bat", "Bear", "Bird", "Cat", "Dog", "Frog", "Jackal", "Lizard", "Mouse",
                        "Otter", "Rabbit", "Raccoon", "Rat", "Squirrel", "Turtle", "Wolf",
                    ],
                    other: true,
                    ..YOURS
                }];
                anthem(d, animals, 1, 1, Keywords::NONE);
            },
        ),
        "Ultron, Machine Overlord" => s(&["Other Robots and Constructs you control get +2/+2."], |d, _| {
            anthem(d, &[Of { subtypes: &["Robot", "Construct"], other: true, ..YOURS }], 2, 2, Keywords::NONE)
        }),
        // ---- attacking, tapped legendary ----
        "Crossway Troublemakers" => s(
            &[
                "Attacking Vampires you control have deathtouch and lifelink.",
                "Whenever a Vampire you control dies, you may pay 2 life. If you do, draw a card.",
            ],
            |d, _| {
                let attacking = &[Of { subtypes: &["Vampire"], attacking: true, ..YOURS }];
                anthem(d, attacking, 0, 0, Keywords::DEATHTOUCH.with(Keywords::LIFELINK));
                // It's a Vampire: its own death is one of them.
                let when = When::ThisOrAnotherYouControlDiesWithSubtype("Vampire");
                on(d, when, vec![], vec![Effect::MayPayLife(2), draw(1)]);
            },
        ),
        "Blight Mound" => s(
            &[
                "Attacking Pests you control get +1/+0 and have menace.",
                "Whenever a nontoken creature you control dies, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
            ],
            |d, t| {
                anthem(d, &[Of { subtypes: &["Pest"], attacking: true, ..YOURS }], 1, 0, Keywords::MENACE);
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![pest]);
            },
        ),
        // The exile and the creature check as Ignis Scientia's (w5_f).
        "Feral Appetite" => s(
            &[
                "Attacking Pests you control get +1/+0 and have deathtouch.",
                "{1}{G}: Exile target card from a graveyard. If a creature card is exiled this way, create a 1/1 black and green Pest creature token with \"When this token dies, you gain 1 life.\"",
            ],
            |d, t| {
                anthem(d, &[Of { subtypes: &["Pest"], attacking: true, ..YOURS }], 1, 0, Keywords::DEATHTOUCH);
                let pest = Effect::CreateToken { who: Who::You, def: t.pest, n: 1 };
                let exile = Effect::LaneW3cB(W3cBEffect::If {
                    cond: &W3cBCond::SlotIsCreature(0),
                    then: vec![Effect::Exile(0), pest].leak(),
                    otherwise: vec![Effect::Exile(0)].leak(),
                });
                activated(d, "{1}{G}", false, vec![graveyard_cards(false, Controller::Any)], vec![exile]);
            },
        ),
        // Its own leaving isn't an Elf dying (it's no creature): the trigger is the others'.
        "Elderfang Venom" => s(
            &[
                "Attacking Elves you control have deathtouch.",
                "Whenever an Elf you control dies, each opponent loses 1 life and you gain 1 life.",
            ],
            |d, _| {
                anthem(d, &[Of { subtypes: &["Elf"], attacking: true, ..YOURS }], 0, 0, Keywords::DEATHTOUCH);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::ThisOrAnotherYouControlDiesWithSubtype("Elf"), vec![], drain);
            },
        ),
        // Station as lane SA's (Sarcophagus); both 7+ abilities need seven charge counters.
        "The Seriema" => s(
            &[
                "When The Seriema enters, search your library for a legendary creature card, reveal it, put it into your hand, then shuffle.",
                "Station",
                "7+ | Flying",
                "Other tapped legendary creatures you control have indestructible.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![search(SearchFor::LpPdLegendaryCreature, SearchTo::Hand)]);
                let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].sorcery = true;
                d.activated[n].amount_from_victim_power = true;
                d.station_creature_at = 7;
                d.keywords = d.keywords.with(Keywords::FLYING);
                let of = &[Of { legendary: true, tapped: true, other: true, ..YOURS }];
                // A plain static, not a station ability (no "7+ |" on its line).
                anthem(d, of, 0, 0, Keywords::INDESTRUCTIBLE);
            },
        ),
        // ---- permanents ----
        "Marwyn, the Preserver" => s(
            &[
                "Lands you control have hexproof.",
                "{2}: Return target land card from your graveyard to your hand.",
            ],
            |d, _| {
                anthem(d, &[Of { permanents: true, land: true, ..YOURS }], 0, 0, Keywords::HEXPROOF);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                activated(d, "{2}", false, vec![land], vec![Effect::Bounce(0)]);
            },
        ),
        "Fountain Watch" => s(&["Artifacts and enchantments you control have shroud."], |d, _| {
            let of = &[Of { permanents: true, artifact: true, enchantment: true, ..YOURS }];
            anthem(d, of, 0, 0, Keywords::SHROUD);
        }),
        // ---- flash for a kind of spell ----
        "Shimmer Myr" => s(&["You may cast artifact spells as though they had flash."], |d, _| {
            flash_for(d, W5cFlashFor::Artifact)
        }),
        "Raff Capashen, Ship's Mage" => s(&["You may cast historic spells as though they had flash."], |d, _| {
            flash_for(d, W5cFlashFor::Historic)
        }),
        "Quick Sliver" => s(&["Any player may cast Sliver spells as though they had flash."], |d, _| {
            flash_for(d, W5cFlashFor::Subtype("Sliver"));
            d.lp_pb.w5c_scope.flash_any_player = true;
        }),
        "Hypersonic Dragon" => s(&["You may cast sorcery spells as though they had flash."], |d, _| {
            flash_for(d, W5cFlashFor::Sorcery)
        }),
        "Wizards of Thay" => s(
            &[
                "Myriad",
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "You may cast sorcery spells as though they had flash.",
            ],
            |d, _| {
                d.mana_ext.myriad = 1;
                d.mana_ext.instant_sorcery_discount = 1;
                flash_for(d, W5cFlashFor::Sorcery);
            },
        ),
        // "target Spirit": a Spirit permanent of any card type.
        "Rattlechains" => s(
            &[
                "When this creature enters, target Spirit gains hexproof until end of turn.",
                "You may cast Spirit spells as though they had flash.",
            ],
            |d, _| {
                let spirit = Filter { subtype: Some("Spirit"), ..PERMANENT };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF };
                on(d, When::Enters, vec![spirit], vec![grant]);
                flash_for(d, W5cFlashFor::Subtype("Spirit"));
            },
        ),
        "Singer of Swift Rivers" => s(
            &[
                "When this creature enters, put a shield counter on another target creature you control.",
                "You may cast Merfolk spells as though they had flash.",
            ],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let shield = Effect::LaneW3cK(W3cKEffect::ShieldCounterOnSlot(0));
                on(d, When::Enters, vec![another], vec![shield]);
                flash_for(d, W5cFlashFor::Subtype("Merfolk"));
            },
        ),
        // ---- monstrosity N ----
        "Giggling Skitterspike" => s(
            &[
                "Whenever this creature attacks, blocks, or becomes the target of a spell, it deals damage equal to its power to each opponent.",
                "{5}: Monstrosity 5.",
            ],
            |d, _| {
                for when in [When::Attacks, When::Blocks, When::BecomesTargetOfSpell] {
                    let hit = run(N::Source(Stat::Power), Do::Damage(To::Players(W::Opponents)));
                    on(d, when, vec![], vec![hit]);
                }
                monstrosity(d, "{5}", 5);
            },
        ),
        "Fleecemane Lion" => s(
            &[
                "{3}{G}{W}: Monstrosity 1.",
                "As long as this creature is monstrous, it has hexproof and indestructible.",
            ],
            |d, _| {
                monstrosity(d, "{3}{G}{W}", 1);
                static_on(d, Scope::This, false, Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE));
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W5cScopeMonstrous);
            },
        ),
        "Alpha Deathclaw" => s(
            &[
                "When this creature enters or becomes monstrous, destroy target permanent.",
                "{5}{B}{G}: Monstrosity 4.",
            ],
            |d, _| {
                for when in [When::Enters, When::LpHBecomesMonstrous] {
                    on(d, when, vec![PERMANENT], vec![Effect::Destroy(0)]);
                }
                monstrosity(d, "{5}{B}{G}", 4);
            },
        ),
        // "that player's hand": each opponent's own hand size, counted for them.
        "Stormbreath Dragon" => s(
            &[
                "Flying, haste, protection from white",
                "{5}{R}{R}: Monstrosity 3.",
                "When this creature becomes monstrous, it deals damage to each opponent equal to the number of cards in that player's hand.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::HASTE);
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [true, false, false, false, false];
                monstrosity(d, "{5}{R}{R}", 3);
                let hit = run(N::Hand(W::Each), Do::Damage(To::Players(W::Opponents)));
                on(d, When::LpHBecomesMonstrous, vec![], vec![hit]);
            },
        ),
        "Arbor Colossus" => s(
            &[
                "{3}{G}{G}{G}: Monstrosity 3.",
                "When this creature becomes monstrous, destroy target creature with flying an opponent controls.",
            ],
            |d, _| {
                monstrosity(d, "{3}{G}{G}{G}", 3);
                let flier = Filter { creature_needs_flying: true, ..OPP_CREATURE };
                on(d, When::LpHBecomesMonstrous, vec![flier], vec![Effect::Destroy(0)]);
            },
        ),
        // X: every counter of every kind on creatures you control, Seymour's own included, as the
        // ability resolves.
        "Maester Seymour" => s(
            &[
                "At the beginning of combat on your turn, put a number of +1/+1 counters equal to Maester Seymour's power on another target creature you control.",
                "{3}{G}{G}: Monstrosity X, where X is the number of counters among creatures you control.",
            ],
            |d, _| {
                let another = Filter { other: true, ..YOUR_CREATURE };
                let grow = run(N::Source(Stat::Power), Do::Counters(On::Slot(0)));
                on(d, When::BeginCombatYourTurn, vec![another], vec![grow]);
                let x = &N::Total(Stat::AnyCounters, W::You, What { creature: true, ..What::ANY });
                let e = Effect::LaneW5cScope(W5cScopeEffect::Monstrosity { n: 0, count: Some(x) });
                activated(d, "{3}{G}{G}", false, vec![], vec![e]);
            },
        ),
        // ---- can't be blocked by creatures with greater power ----
        "Ant-Man, Elusive Avenger" => s(
            &[
                "Ant-Man can't be blocked by creatures with greater power.",
                "Whenever Ant-Man deals combat damage to a player, create that many Treasure tokens.",
            ],
            |d, t| {
                d.lp_pb.w5c_scope.not_blocked_by_greater_power = true;
                let treasures = run(N::Amount, Do::Tokens { who: W::You, def: t.treasure });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![treasures]);
            },
        ),
        "Prehistoric Pet" => s(
            &[
                "This creature can't be blocked by creatures with greater power.",
                "{1}{W}, {T}: Return another target creature you control to its owner's hand. Activate only during your turn.",
            ],
            |d, _| {
                d.lp_pb.w5c_scope.not_blocked_by_greater_power = true;
                let another = Filter { other: true, ..YOUR_CREATURE };
                let n = activated(d, "{1}{W}", true, vec![another], vec![Effect::Bounce(0)]);
                d.activated[n].your_turn_only = true;
            },
        ),
        // ---- skulk ----
        "Vampire Cutthroat" => s(&["Skulk"], |d, _| d.lp_pb.w5c_scope.not_blocked_by_greater_power = true),
        "Behind the Scenes" => s(
            &[
                "Creatures you control have skulk.",
                "{4}{W}: Creatures you control get +1/+1 until end of turn.",
            ],
            |d, _| {
                d.lp_pb.w5c_scope.skulk = Some(&[YOURS]);
                activated(d, "{4}{W}", false, vec![], vec![Effect::PumpAll { who: Who::You, power: 1, toughness: 1 }]);
            },
        ),
        // ---- commanders you control (any permanent) ----
        // "Partner" is deck building only (CR 702.124), as Rograkh's.
        "Falthis, Shadowcat Familiar" => s(&["Commanders you control have menace and deathtouch.", "Partner"], |d, _| {
            let commanders = &[Of { permanents: true, commander: true, ..YOURS }];
            anthem(d, commanders, 0, 0, Keywords::MENACE.with(Keywords::DEATHTOUCH));
        }),
        // ---- "All Sliver creatures": anyone's, changelings included ----
        "Muscle Sliver" => s(&["All Sliver creatures get +1/+1."], |d, _| anthem(d, SLIVERS, 1, 1, Keywords::NONE)),
        "Heart Sliver" => s(&["All Sliver creatures have haste."], |d, _| anthem(d, SLIVERS, 0, 0, Keywords::HASTE)),
        "Battering Sliver" | "Horned Sliver" => s(&["All Sliver creatures have trample."], |d, _| {
            anthem(d, SLIVERS, 0, 0, Keywords::TRAMPLE)
        }),
        "Shadow Sliver" => s(&["All Sliver creatures have shadow."], |d, _| anthem(d, SLIVERS, 0, 0, Keywords::SHADOW)),
        "Spinneret Sliver" => s(&["All Sliver creatures have reach."], |d, _| anthem(d, SLIVERS, 0, 0, Keywords::REACH)),
        // ---- attacks alone ----
        // Lane p910's "a creature you control attacks alone" puts the attacker in slot 0 / extra.
        "Altar of the Goyf" => s(
            &[
                "Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of card types among cards in all graveyards.",
                "Lhurgoyf creatures you control have trample.",
            ],
            |d, _| {
                let alone = When::W4cP910(W4cP910When::AttacksAlone { what: W4cP910What::Any, or_this: false });
                let pump = run(N::CardTypesInGraveyards(W::Everyone), Do::Pump { on: On::Extra, power: 1, toughness: 1 });
                on(d, alone, vec![], vec![pump]);
                anthem(d, &[Of { subtypes: &["Lhurgoyf"], ..YOURS }], 0, 0, Keywords::TRAMPLE);
            },
        ),
        _ => None,
    }
}

pub const W5_SCOPE_SCRIPTED: &[&str] = &[
    "Bastion Protector",
    "Guardian Augmenter",
    "Bloodsworn Steward",
    "Creakwood Liege",
    "Murkfiend Liege",
    "Balefire Liege",
    "Deathbringer Liege",
    "Glen Elendra Liege",
    "Thraben Watcher",
    "Always Watching",
    "Bad Moon",
    "Celestial Crusader",
    "Field Marshal",
    "Lord of the Undead",
    "Elvish Champion",
    "Goblin King",
    "Death Baron",
    "Spider-Ham, Peter Porker",
    "Ultron, Machine Overlord",
    "Crossway Troublemakers",
    "Blight Mound",
    "Feral Appetite",
    "Elderfang Venom",
    "The Seriema",
    "Marwyn, the Preserver",
    "Fountain Watch",
    "Shimmer Myr",
    "Raff Capashen, Ship's Mage",
    "Quick Sliver",
    "Hypersonic Dragon",
    "Wizards of Thay",
    "Rattlechains",
    "Singer of Swift Rivers",
    "Giggling Skitterspike",
    "Fleecemane Lion",
    "Alpha Deathclaw",
    "Stormbreath Dragon",
    "Arbor Colossus",
    "Maester Seymour",
    "Ant-Man, Elusive Avenger",
    "Prehistoric Pet",
    "Altar of the Goyf",
    "Vampire Cutthroat",
    "Behind the Scenes",
    "Falthis, Shadowcat Familiar",
    "Muscle Sliver",
    "Heart Sliver",
    "Battering Sliver",
    "Horned Sliver",
    "Shadow Sliver",
    "Spinneret Sliver",
];
