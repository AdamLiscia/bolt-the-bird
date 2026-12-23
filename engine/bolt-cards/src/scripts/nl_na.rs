//! NL league decks, lane NA: missing cards of near-playable Nerd Leagues Commander decks,
//! card-only (no engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/nl_na.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, Suppression};

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Owlbear" => s(&["Keen Senses — When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Gigantic Big Bear" => s(&["This spell can't be countered."], |d, _| d.uncounterable = true),
        "Steady Progress" => s(&["Proliferate.", "Draw a card."], |d, _| {
            spell(d, vec![], vec![Effect::Proliferate, draw(1)]);
        }),
        "Atomize" => s(&["Destroy target nonland permanent. Proliferate."], |d, _| {
            spell(d, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0), Effect::Proliferate]);
        }),
        // As Ram Through's bite (pg_grow_r3_pd), without its trample rider.
        "Quarrel" => s(
            &["Target creature you control deals damage equal to its power to target creature an opponent controls."],
            |d, _| {
                let theirs = Filter { controller: Controller::Opponent, ..CREATURE };
                spell(d, vec![YOUR_CREATURE, theirs], vec![Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        "Sandstone Oracle" => s(
            &["When this creature enters, choose an opponent. If that player has more cards in hand than you, draw cards equal to the difference."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::LaneLpPa(LpPaEffect::DrawUpToOpponentsHand)]),
        ),
        "Skyknight Vanguard" => s(
            &["Whenever this creature attacks, create a 1/1 white Soldier creature token that's tapped and attacking."],
            |d, t| on(d, When::Attacks, vec![], vec![Effect::CreateTokensTappedAndAttacking { def: t.soldier, n: 1 }]),
        ),
        // As Sheltering Landscape (pg_d1), with {1} in the cost.
        "Jund Panorama" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Search your library for a basic Swamp, Mountain, or Forest card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: land_types(&["Swamp", "Mountain", "Forest"]), basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The discard cost as Yawgmoth's (`discard_cost`, activated with `ActivateWith`).
        "Greenseeker" => s(
            &["{G}, {T}, Discard a card: Search your library for a basic land card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let n = activated(d, "{G}", true, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].discard_cost = true;
            },
        ),
        // "That player" is the damaged one (`Who::DefendingPlayer` in a combat damage trigger).
        "Demon of Loathing" => s(
            &["Whenever this creature deals combat damage to a player, that player sacrifices a creature of their choice."],
            |d, _| {
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::SacrificeCreatures { who: Who::DefendingPlayer, n: 1 }]);
            },
        ),
        // Keywords only (trample, hexproof).
        "Copper Host Crusher" => s(&[], |_, _| {}),
        // As Torpor Orb.
        "Tocatli Honor Guard" => s(&["Creatures entering don't cause abilities to trigger."], |d, _| {
            d.suppresses_triggers = Some(Suppression::CreaturesEntering);
        }),
        // As Berserkers' Onslaught.
        "Blade Historian" => s(&["Attacking creatures you control have double strike."], |d, _| {
            static_on(d, Scope::YourAttackingCreatures, false, Keywords::DOUBLE_STRIKE)
        }),
        "Friendly Teddy" => s(&["When this creature dies, each player draws a card."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Draw { who: Who::ActivePlayer, n: 1 }, Effect::Draw { who: Who::NonActivePlayers, n: 1 }]);
        }),
        "Long-Bodied Grey Dog" => s(&["When this creature enters, create a tapped Treasure token."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateTokensTapped { def: t.treasure, n: 1 }]);
        }),
        // Keywords only (deathtouch, lifelink).
        "Vampire of the Dire Moon" => s(&[], |_, _| {}),
        "Impervious Greatwurm" => s(&["Convoke"], |d, _| d.mana_ext.convoke = true),
        "Maelstrom Colossus" | "Annoyed Altisaur" => s(&["Cascade"], |d, _| {
            on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
        }),
        "Audacious Thief" => s(&["Whenever this creature attacks, you draw a card and you lose 1 life."], |d, _| {
            on(d, When::Attacks, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
        }),
        "Hinterland Sanctifier" => s(&["Whenever another creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "MJ, Rising Star" => s(&["Whenever you gain life, put a +1/+1 counter on MJ."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Trelasarra, Moon Dancer" => s(&["Whenever you gain life, put a +1/+1 counter on Trelasarra and scry 1."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }, Effect::Scry { n: 1 }]);
        }),
        // As Springleaf Drum / Jaspera Sentinel.
        "Loam Dryad" | "Saruli Caretaker" => s(&["{T}, Tap an untapped creature you control: Add one mana of any color."], |d, _| {
            let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
            d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
        }),
        "Holdout Settlement" | "Survivors' Encampment" => s(
            &["{T}: Add {C}.", "{T}, Tap an untapped creature you control: Add one mana of any color."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "", true, vec![], vec![Effect::AddManaAnyColor]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
            },
        ),
        // As Sakura-Tribe Scout.
        "Walking Atlas" => s(&["{T}: You may put a land card from your hand onto the battlefield."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::MayPutLandFromHand]);
        }),
        "Elvish Piper" => s(&["{G}, {T}: You may put a creature card from your hand onto the battlefield."], |d, _| {
            activated(d, "{G}", true, vec![], vec![Effect::MayPutCreatureFromHand]);
        }),
        "Enter the Enigma" => s(&["Target creature can't be blocked this turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }, draw(1)]);
        }),
        // As Massacre Wurm.
        "Assault Intercessor" => s(&["Chainsword — Whenever a creature an opponent controls dies, that player loses 2 life."], |d, _| {
            on(d, When::OpponentCreatureDies, vec![], vec![Effect::LoseLife { who: Who::OpponentThatPlayer, n: 2 }]);
        }),
        // The target as Jeskai Revelation's.
        "Venser, Shaper Savant" => s(&["When Venser enters, return target spell or permanent to its owner's hand."], |d, _| {
            let spell_or_permanent =
                Filter { players: false, creatures: false, planeswalkers: false, spells: true, any_permanent: true, ..Filter::ANY };
            on(d, When::Enters, vec![spell_or_permanent], vec![Effect::BounceSpellOrPermanent(0)]);
        }),
        // As Authority of the Consuls plus Archon of Emeria.
        "Thalia, Heretic Cathar" => s(&["Creatures and nonbasic lands your opponents control enter tapped."], |d, _| {
            d.opponents_creatures_enter_tapped = true;
            d.lp_pb.opponents_nonbasics_enter_tapped = true;
        }),
        // The mana ability as Skirk Prospector's.
        "Kykar, Wind's Fury" => s(
            &["Whenever you cast a noncreature spell, create a 1/1 white Spirit creature token with flying.", "Sacrifice a Spirit: Add {R}."],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]);
                d.activated[n].sacrifice_subtype = Some("Spirit");
            },
        ),
        // Your creatures only ever deal combat damage to opponents, so as Bident of Thassa.
        "Coastal Piracy" => s(&["Whenever a creature you control deals combat damage to an opponent, you may draw a card."], |d, _| {
            may(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], vec![draw(1)]);
        }),
        // As Haunted Mire.
        "Snowfield Sinkhole" => s(&["This land enters tapped."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Black]));
        }),
        // Choose a Background is a deck-building rule (`commander_deck_problems_for`), as pg_d4's.
        "Wilson, Refined Grizzly" => s(&["This spell can't be countered.", "Ward {2}", "Choose a Background"], |d, _| {
            d.uncounterable = true;
            d.ward = ManaCost::parse("{2}");
        }),
        // The target as Titania, Protector of Argoth's.
        "Erinis, Gloom Stalker" => s(
            &["Whenever Erinis attacks, return target land card from your graveyard to the battlefield.", "Choose a Background"],
            |d, _| {
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Attacks, vec![land], vec![Effect::Reanimate(0)]);
            },
        ),
        // "This creature or another Ally you control": it is an Ally itself.
        "Lantern Scout" => s(
            &["Rally — Whenever this creature or another Ally you control enters, creatures you control gain lifelink until end of turn."],
            |d, _| {
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK }]);
            },
        ),
        "Seascape Aerialist" => s(
            &["Whenever this creature or another Ally you control enters, you may have Ally creatures you control gain flying until end of turn."],
            |d, _| {
                let fly = Effect::GrantSubtypeYouControlEot { sub: "Ally", keywords: Keywords::FLYING };
                may(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![fly]);
            },
        ),
        // "Théoden or another Human you control": he is a Human himself.
        "Théoden, King of Rohan" => s(
            &["Whenever Théoden or another Human you control enters, target creature gains double strike until end of turn."],
            |d, _| {
                on(d, When::SubtypeYouControlEnters("Human"), vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
            },
        ),
        // "Partner" is deck building only (CR 702.124).
        "Bruse Tarl, Boorish Herder" => s(
            &["Whenever Bruse Tarl enters or attacks, target creature you control gains double strike and lifelink until end of turn.", "Partner"],
            |d, _| {
                let grant = vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE.with(Keywords::LIFELINK) }];
                on(d, When::Enters, vec![YOUR_CREATURE], grant.clone());
                on(d, When::Attacks, vec![YOUR_CREATURE], grant);
            },
        ),
        "Polluted Bonds" => s(&["Whenever a land an opponent controls enters, that player loses 2 life and you gain 2 life."], |d, _| {
            on(
                d,
                When::LandOpponentControlsEnters,
                vec![],
                vec![Effect::LoseLife { who: Who::ThatPlayer, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }],
            );
        }),
        "Primeval Herald" => s(
            &["Whenever this creature enters or attacks, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let find = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                may(d, When::Enters, vec![], vec![find]);
                may(d, When::Attacks, vec![], vec![find]);
            },
        ),
        // The graveyard ability as Renew's (`renew`).
        "Mother Bear" => s(
            &["{3}{G}{G}, Exile this card from your graveyard: Create two 2/2 green Bear creature tokens. Activate only as a sorcery."],
            |d, t| renew(d, "{3}{G}{G}", vec![], vec![Effect::CreateToken { who: Who::You, def: t.bear, n: 2 }]),
        ),
        // Modal enter trigger as Aether Channeler's.
        "Primaris Eliminator" => s(
            &[
                "When this creature enters, choose one —",
                "• Executioner Round — Destroy target creature.",
                "• Hyperfrag Round — Creatures target player controls get -2/-2 until end of turn.",
            ],
            |d, _| {
                on_modal(
                    d,
                    When::Enters,
                    None,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::Destroy(0)]),
                        Ability::new(vec![Filter::PLAYER], vec![Effect::PumpAll { who: Who::TargetPlayer(0), power: -2, toughness: -2 }]),
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const NL_NA_SCRIPTED: &[&str] = &[
    "Owlbear",
    "Gigantic Big Bear",
    "Steady Progress",
    "Atomize",
    "Quarrel",
    "Sandstone Oracle",
    "Skyknight Vanguard",
    "Jund Panorama",
    "Greenseeker",
    "Demon of Loathing",
    "Copper Host Crusher",
    "Tocatli Honor Guard",
    "Blade Historian",
    "Friendly Teddy",
    "Long-Bodied Grey Dog",
    "Vampire of the Dire Moon",
    "Impervious Greatwurm",
    "Maelstrom Colossus",
    "Annoyed Altisaur",
    "Audacious Thief",
    "Hinterland Sanctifier",
    "MJ, Rising Star",
    "Trelasarra, Moon Dancer",
    "Loam Dryad",
    "Saruli Caretaker",
    "Holdout Settlement",
    "Survivors' Encampment",
    "Walking Atlas",
    "Elvish Piper",
    "Enter the Enigma",
    "Assault Intercessor",
    "Venser, Shaper Savant",
    "Thalia, Heretic Cathar",
    "Kykar, Wind's Fury",
    "Coastal Piracy",
    "Snowfield Sinkhole",
    "Wilson, Refined Grizzly",
    "Erinis, Gloom Stalker",
    "Lantern Scout",
    "Seascape Aerialist",
    "Théoden, King of Rohan",
    "Bruse Tarl, Boorish Herder",
    "Polluted Bonds",
    "Primeval Herald",
    "Mother Bear",
    "Primaris Eliminator",
];
