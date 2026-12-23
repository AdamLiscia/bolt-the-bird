//! NL Commander precons, lane SA: the unsupported cards of Political Puppets (cmd) and the other
//! lane-SA decks, card-only (no engine-core changes). Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/pre_sa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpHEffect;

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// A tapped dual land, as week_wb's.
fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

/// Cycling, as pg_c's.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Political Puppets (cmd) ----
        "Flametongue Kavu" => s(&["When this creature enters, it deals 4 damage to target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![damage(4, Recipient::Target(0))]);
        }),
        // As Oblivion Ring (lane H's exile and return), creatures only.
        "Journey to Nowhere" => s(
            &[
                "When this enchantment enters, exile target creature.",
                "When this enchantment leaves the battlefield, return the exiled card to the battlefield under its owner's control.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![Effect::LaneLpH(LpHEffect::ORingExile(0))]);
                on(d, When::LeavesBattlefield, vec![], vec![Effect::LaneLpH(LpHEffect::ORingReturn)]);
            },
        ),
        // You first, then each opponent (APNAP), as pg_d2's "each player draws".
        "Vision Skeins" => s(&["Each player draws two cards."], |d, _| {
            spell(d, vec![], vec![Effect::Draw { who: Who::You, n: 2 }, Effect::Draw { who: Who::EachOpponent, n: 2 }]);
        }),
        // A permanent of your choice, as annihilator's.
        "Perilous Research" => s(&["Draw two cards, then sacrifice a permanent."], |d, _| {
            spell(d, vec![], vec![draw(2), Effect::SacrificePermanents { who: Who::You, n: 1 }]);
        }),
        "False Prophet" => s(&["When this creature dies, exile all creatures."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::ExileAllOfType(1)]);
        }),
        // "That many" as Balefire Dragon's amount.
        "Rapacious One" => s(
            &["Whenever this creature deals combat damage to a player, create that many 0/1 colorless Eldrazi Spawn creature tokens. They have \"Sacrifice this token: Add {C}.\""],
            |d, t| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensAmount { def: t.eldrazi_spawn }]),
        ),
        "Breath of Darigaaz" => s(
            &[
                "Kicker {2}",
                "Breath of Darigaaz deals 1 damage to each creature without flying and each player. If this spell was kicked, it deals 4 damage to each creature without flying and each player instead.",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs4.damage_at_once = true;
                d.kicker = ManaCost::parse("{2}");
                spell(
                    d,
                    vec![],
                    vec![
                        Effect::Damage { amount: 1, kicked: Some(4), to: Recipient::EachCreature { without_flying: true } },
                        Effect::Damage { amount: 1, kicked: Some(4), to: Recipient::EachPlayer },
                    ],
                );
            },
        ),
        // Altar of Dementia's victim power as the amount, All Will Be One's amount damage to a player or object.
        "Brion Stoutarm" => s(
            &["{R}, {T}, Sacrifice another creature: Brion Stoutarm deals damage equal to the sacrificed creature's power to target player or planeswalker."],
            |d, _| {
                let player_or_pw = Filter { creatures: false, ..Filter::ANY };
                let n = activated(d, "{R}", true, vec![player_or_pw], vec![Effect::DamageAmountToAny(0)]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        // Zealous Conscripts' threaten on any permanent, optional ("you may ... If you do").
        "Dominus of Fealty" => s(
            &["At the beginning of your upkeep, you may gain control of target permanent until end of turn. If you do, untap it and it gains haste until end of turn."],
            |d, _| {
                let effects = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::HASTE },
                ];
                may(d, When::Upkeep { your_turn_only: true }, vec![PERMANENT], effects);
            },
        ),
        // ---- Mardu Surge (tdc) ----
        "Beetleback Chief" => s(&["When this creature enters, create two 1/1 red Goblin creature tokens."], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.goblin, n: 2 }]);
        }),
        "Shadow Summoning" => s(&["Create two tapped 1/1 white Spirit creature tokens with flying."], |d, t| {
            spell(d, vec![], vec![Effect::CreateTokensTapped { def: t.spirit, n: 2 }]);
        }),
        // ---- Virtue and Valor (woc) ----
        "Vitu-Ghazi, the City-Tree" => s(
            &["{T}: Add {C}.", "{2}{G}{W}, {T}: Create a 1/1 green Saproling creature token."],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{2}{G}{W}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 }]);
            },
        ),
        // ---- Lorehold Legacies (c21) ----
        // As Cathar Commando, with a tap.
        "Dispeller's Capsule" => s(
            &["{2}{W}, {T}, Sacrifice this artifact: Destroy target artifact or enchantment."],
            |d, _| {
                let n = activated(d, "{2}{W}", true, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Buried Ruin's return, optional.
        "Sanctum Gargoyle" => s(
            &["When this creature enters, you may return target artifact card from your graveyard to your hand."],
            |d, _| {
                let artifact_card = Filter { artifact_cards: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Enters, vec![artifact_card], vec![Effect::Bounce(0)]);
            },
        ),
        // Ashling's optional loot.
        "Quicksmith Genius" => s(
            &["Whenever an artifact you control enters, you may discard a card. If you do, draw a card."],
            |d, _| on(d, When::ArtifactYouControlEnters, vec![], vec![Effect::MayDiscardToDraw]),
        ),
        // ---- Veloci-Ramp-Tor (lcc) ----
        "Raging Regisaur" => s(&["Whenever this creature attacks, it deals 1 damage to any target."], |d, _| {
            on(d, When::Attacks, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Majestic Heliopterus" => s(
            &["Whenever this creature attacks, another target Dinosaur you control gains flying until end of turn."],
            |d, _| {
                let dino = Filter { subtype: Some("Dinosaur"), other: true, controller: Controller::You, ..CREATURE };
                on(d, When::Attacks, vec![dino], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
            },
        ),
        // ---- Enduring Enchantments (cmm) ----
        // You first, then each opponent.
        "Mindwrack Harpy" => s(&["At the beginning of combat on your turn, each player mills three cards."], |d, _| {
            on(d, When::BeginCombatYourTurn, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, Effect::Mill { who: Who::EachOpponent, n: 3 }]);
        }),
        // ---- Campuses (as Quandrix Campus) and other lands ----
        "Witherbloom Campus" => s(&["This land enters tapped.", "{T}: Add {B} or {G}.", "{4}, {T}: Scry 1."], |d, _| {
            tapped_dual(d, Color::Black, Color::Green);
            activated(d, "{4}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Lorehold Campus" => s(&["This land enters tapped.", "{T}: Add {R} or {W}.", "{4}, {T}: Scry 1."], |d, _| {
            tapped_dual(d, Color::Red, Color::White);
            activated(d, "{4}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Titan's Grave" => s(&["This land enters tapped.", "{T}: Add {B} or {G}.", "{2}{B}{G}, {T}: Surveil 1."], |d, _| {
            tapped_dual(d, Color::Black, Color::Green);
            activated(d, "{2}{B}{G}", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        // A landscape's fetch with a {1} cost (types W U B R G).
        "Naya Panorama" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Search your library for a basic Mountain, Forest, or Plains card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let what = SearchFor::LandTypes { types: [true, false, false, true, true], basic: true };
                let n = activated(d, "{1}", true, vec![], vec![search(what, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- Enduring Enchantments (cmm) ----
        "Font of Fertility" => s(
            &["{1}{G}, Sacrifice this enchantment: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let n = activated(d, "{1}{G}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Omen of the Hunt" => s(
            &[
                "When this enchantment enters, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "{2}{G}, Sacrifice this enchantment: Scry 2.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
                let n = activated(d, "{2}{G}", false, vec![], vec![Effect::Scry { n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Omen of the Sun" => s(
            &[
                "When this enchantment enters, create two 1/1 white Human Soldier creature tokens and you gain 2 life.",
                "{2}{W}, Sacrifice this enchantment: Scry 2.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.human_soldier, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }]);
                let n = activated(d, "{2}{W}", false, vec![], vec![Effect::Scry { n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As pg_b's exile-until-leaves on an opponent's nonland permanent.
        "Cast Out" => s(
            &[
                "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield.",
                "Cycling {W}",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                cycling(d, "{W}");
            },
        ),
        // ---- Explorers of the Deep (lcc) ----
        "Herald of Secret Streams" => s(&["Creatures you control with +1/+1 counters on them can't be blocked."], |d, _| {
            static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::UNBLOCKABLE);
        }),
        // ---- Witherbloom Pestilence (soc) ----
        // The return as Reassembling Skeleton's.
        "Teacher's Pest" => s(
            &["Whenever this creature attacks, you gain 1 life.", "{B}{G}: Return this card from your graveyard to the battlefield tapped."],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                let n = activated(d, "{B}{G}", false, vec![], vec![Effect::ReturnSelfTapped]);
                d.activated[n].from_graveyard = true;
            },
        ),
        // ---- Cabaretti Cacophony (ncc) ----
        // The tap cost as Whirler Rogue's (the enchantment isn't a creature, so not among them).
        "Prosperous Partnership" => s(
            &[
                "When this enchantment enters, create two 1/1 green and white Citizen creature tokens.",
                "Tap three untapped creatures you control: Create a Treasure token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.citizen, n: 2 }]);
                let n = activated(d, "", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 3;
            },
        ),
        // Coordinated Maneuver's first mode; Frontline Rush's tokens.
        "Cabaretti Charm" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Cabaretti Charm deals damage equal to the number of creatures you control to target creature or planeswalker.",
                "\u{2022} Creatures you control get +1/+1 and gain trample until end of turn.",
                "\u{2022} Create two 1/1 green and white Citizen creature tokens.",
            ],
            |d, t| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::DamagePerCreatures(0)]),
                        Ability::new(
                            vec![],
                            vec![
                                Effect::PumpAll { who: Who::You, power: 1, toughness: 1 },
                                Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE },
                            ],
                        ),
                        Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.citizen, n: 2 }]),
                    ],
                )
            },
        ),
        "March of the Multitudes" => s(&["Convoke", "Create X 1/1 white Soldier creature tokens with lifelink."], |d, t| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![Effect::CreateTokensX { def: t.soldier_lifelink }]);
        }),
        // ---- Lorehold Legacies (c21) ----
        // "Sacrifice an artifact" as Goblin Engineer's cost (`ActivateWith`).
        "Pia Nalaar" => s(
            &[
                "When Pia Nalaar enters, create a 1/1 colorless Thopter artifact creature token with flying.",
                "{1}{R}: Target artifact creature gets +1/+0 until end of turn.",
                "{1}, Sacrifice an artifact: Target creature can't block this turn.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
                let artifact_creature = Filter { artifact_cards: true, ..CREATURE };
                activated(d, "{1}{R}", false, vec![artifact_creature], vec![Effect::Pump { slot: 0, power: 1, toughness: 0 }]);
                let n = activated(d, "{1}", false, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        // Enrage as the trigger's "is dealt damage"; the fetch optional.
        "Ranging Raptors" => s(
            &["Enrage \u{2014} Whenever this creature is dealt damage, you may search your library for a basic land card, put it onto the battlefield tapped, then shuffle."],
            |d, _| may(d, When::DealtDamage, vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]),
        ),
        // ---- Explorers of the Deep (lcc) ----
        // The tap costs as Whirler Rogue's; only the first excludes Kumena itself.
        "Kumena, Tyrant of Orazca" => s(
            &[
                "Tap another untapped Merfolk you control: Kumena can't be blocked this turn.",
                "Tap three untapped Merfolk you control: Draw a card.",
                "Tap five untapped Merfolk you control: Put a +1/+1 counter on each Merfolk you control.",
            ],
            |d, _| {
                let merfolk = Filter { subtype: Some("Merfolk"), ..YOUR_CREATURE };
                for (count, effect, includes_source) in [
                    (1, Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }, false),
                    (3, draw(1), true),
                    (5, Effect::CountersOnYourSubtype("Merfolk"), true),
                ] {
                    let n = activated(d, "", false, vec![], vec![effect]);
                    d.activated[n].tap_named_permanent = Some(merfolk);
                    d.activated[n].tap_named_count = count;
                    d.activated[n].tap_named_includes_source = includes_source;
                }
            },
        ),
        // ---- Lane RD: lane SA's token parks ----
        "Regisaur Alpha" => s(
            &[
                "Other Dinosaurs you control have haste.",
                "When this creature enters, create a 3/3 green Dinosaur creature token with trample.",
            ],
            |d, t| {
                static_on(d, Scope::OtherYourSubtype("Dinosaur"), false, Keywords::HASTE);
                let dino = t.grown("dinosaur_3_3_green_trample");
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: dino, n: 1 }]);
            },
        ),
        "Thundering Spineback" => s(
            &[
                "Other Dinosaurs you control get +1/+1.",
                "{5}{G}: Create a 3/3 green Dinosaur creature token with trample.",
            ],
            |d, t| {
                lord(d, "Dinosaur");
                let dino = t.grown("dinosaur_3_3_green_trample");
                activated(d, "{5}{G}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: dino, n: 1 }]);
            },
        ),
        "Release the Dogs" => s(&["Create four 1/1 white Dog creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.dog_white, n: 4 }]);
        }),
        // As Dawn of Hope.
        "Trudge Garden" => s(
            &["Whenever you gain life, you may pay {2}. If you do, create a 4/4 green Fungus Beast creature token with trample."],
            |d, t| {
                let beast = t.grown("fungus_beast_4_4_green_trample");
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::YouGainLife, vec![], vec![pay, Effect::CreateToken { who: Who::You, def: beast, n: 1 }]);
            },
        ),
        "Triplicate Titan" => s(
            &["When this creature dies, create a 3/3 colorless Golem artifact creature token with flying, a 3/3 colorless Golem artifact creature token with vigilance, and a 3/3 colorless Golem artifact creature token with trample."],
            |d, t| {
                let golems = ["golem_3_3_artifact_flying", "golem_3_3_artifact_vigilance", "golem_3_3_artifact_trample"]
                    .map(|k| Effect::CreateToken { who: Who::You, def: t.grown(k), n: 1 });
                on(d, When::Dies, vec![], golems.to_vec());
            },
        ),
        _ => None,
    }
}

pub const PRE_SA_SCRIPTED: &[&str] = &[
    "Flametongue Kavu",
    "Journey to Nowhere",
    "Vision Skeins",
    "Perilous Research",
    "False Prophet",
    "Rapacious One",
    "Breath of Darigaaz",
    "Brion Stoutarm",
    "Dominus of Fealty",
    "Beetleback Chief",
    "Shadow Summoning",
    "Vitu-Ghazi, the City-Tree",
    "Dispeller's Capsule",
    "Sanctum Gargoyle",
    "Quicksmith Genius",
    "Raging Regisaur",
    "Majestic Heliopterus",
    "Mindwrack Harpy",
    "Witherbloom Campus",
    "Lorehold Campus",
    "Titan's Grave",
    "Naya Panorama",
    "Font of Fertility",
    "Omen of the Hunt",
    "Omen of the Sun",
    "Cast Out",
    "Herald of Secret Streams",
    "Teacher's Pest",
    "Prosperous Partnership",
    "Cabaretti Charm",
    "March of the Multitudes",
    "Pia Nalaar",
    "Ranging Raptors",
    "Kumena, Tyrant of Orazca",
    "Regisaur Alpha",
    "Thundering Spineback",
    "Release the Dogs",
    "Trudge Garden",
    "Triplicate Titan",
];
