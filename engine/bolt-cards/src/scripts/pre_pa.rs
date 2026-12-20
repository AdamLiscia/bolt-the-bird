//! NL Commander precons, lane PA: the unsupported cards of Calling All Angels, Reign of Dragons,
//! Tramplesaurus Rex (fdc), Urza's Iron Alliance (brc) and 20 Ways to Win (sld), card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/pre_pa.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G5Effect, GrowPcEffect, LpPaEffect, LpPbEffect};

const CREATURE_OR_ENCHANTMENT: Filter = Filter {
    players: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

const ARTIFACT_OR_ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    enchantments: true,
    ..Filter::ANY
};

fn g5(e: G5Effect) -> Effect {
    Effect::LaneLpPb(LpPbEffect::G5(e))
}

/// "[Scope] get +P/+T", optionally scaled (Dungrove Elder: per Forest you control).
fn anthem(d: &mut CardDef, scope: Scope, p: i32, t: i32, scale: Option<Scale>) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale,
        scope,
        your_turn_only: false,
        condition: None,
        power: p,
        toughness: t,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Mana rocks and lands ----
        "Fire Diamond" => s(&["This artifact enters tapped.", "{T}: Add {R}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red]));
        }),
        "Radiant Fountain" => s(&["When this land enters, you gain 2 life.", "{T}: Add {C}."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
        }),
        // Indestructible is the keyword line.
        "Thornglint Bridge" => s(&["This land enters tapped.", "{T}: Add {G} or {W}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
        }),
        // ---- Tramplesaurus Rex ----
        // Trample and hexproof are the keyword line; uncounterable as Niv-Mizzet, Parun.
        "Carnage Tyrant" => s(&["This spell can't be countered."], |d, _| {
            d.uncounterable = true;
        }),
        // Questing Beast's evasion.
        "Steel Leaf Champion" => s(&["This creature can't be blocked by creatures with power 2 or less."], |d, _| {
            d.not_blocked_by_power_at_most = Some(2);
        }),
        "Regal Imperiosaur" => s(&["Other Dinosaurs you control get +1/+1."], |d, _| lord(d, "Dinosaur")),
        // Blanchwood Armor's per-Forest scale, on itself (Master of Etherium's shape).
        "Dungrove Elder" => s(
            &["Dungrove Elder's power and toughness are each equal to the number of Forests you control."],
            |d, _| anthem(d, Scope::This, 1, 1, Some(Scale::PerYouControlSubtype("Forest"))),
        ),
        // Illusory Ambusher's trigger, one card.
        "Ripjaw Raptor" => s(&["Enrage \u{2014} Whenever this creature is dealt damage, draw a card."], |d, _| {
            on(d, When::DealtDamage, vec![], vec![draw(1)]);
        }),
        // Garruk's Uprising's condition, on the upkeep (an intervening "if", CR 603.4).
        "Colossal Majesty" => s(
            &["At the beginning of your upkeep, if you control a creature with power 4 or greater, draw a card."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: true };
                conditional(d, upkeep, Condition::ControlPowerAtLeast(4), vec![], vec![draw(1)]);
            },
        ),
        // Black Market's first-main-phase trigger.
        "Hulking Raptor" => s(&["Ward {2}", "At the beginning of your first main phase, add {G}{G}."], |d, _| {
            d.ward = ManaCost::parse("{2}");
            on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::AddMana { color: Color::Green, n: 2 }]);
        }),
        // Pathbreaker Ibex's effect: X is the greatest power as it resolves.
        "Overwhelming Stampede" => s(
            &["Until end of turn, creatures you control gain trample and get +X/+X, where X is the greatest power among creatures you control."],
            |d, _| spell(d, vec![], vec![Effect::PumpAllGreatestPowerGrant(Keywords::TRAMPLE)]),
        ),
        // ---- Reign of Dragons ----
        // From an enchantment, "other" Dragons are all of them.
        "Crucible of Fire" => s(&["Dragon creatures you control get +3/+3."], |d, _| {
            anthem(d, Scope::OtherYourSubtype("Dragon"), 3, 3, None);
        }),
        "Terror of Mount Velus" => s(
            &["When this creature enters, creatures you control gain double strike until end of turn."],
            |d, _| {
                let grant = Effect::GrantAll { who: Who::You, keywords: Keywords::DOUBLE_STRIKE };
                on(d, When::Enters, vec![], vec![grant]);
            },
        ),
        // Desolation of Smaug's damage.
        "Breath Weapon" => s(&["Breath Weapon deals 2 damage to each non-Dragon creature."], |d, _| {
            spell(d, vec![], vec![g5(G5Effect::DamageEachCreatureExceptSubtype(2, "Dragon"))]);
        }),
        "Shivan Devastator" => s(&["This creature enters with X +1/+1 counters on it."], |d, _| {
            d.enters_with_x_counters = true;
        }),
        // Jeska's Will's exile, one card.
        "Count on Luck" => s(
            &["At the beginning of your upkeep, exile the top card of your library. You may play that card this turn."],
            |d, _| on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]),
        ),
        // ---- Urza's Iron Alliance ----
        // Master of Etherium's P/T; Toski's attack requirement. Indestructible is the keyword line.
        "Darksteel Juggernaut" => s(
            &[
                "Darksteel Juggernaut's power and toughness are each equal to the number of artifacts you control.",
                "This creature attacks each combat if able.",
            ],
            |d, _| {
                anthem(d, Scope::This, 1, 1, Some(Scale::PerArtifactYouControl));
                d.must_attack = true;
            },
        ),
        // ---- 20 Ways to Win (and Urza's Iron Alliance) ----
        "Sphinx's Revelation" => s(&["You gain X life and draw X cards."], |d, _| {
            spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::GainLifeX), Effect::DrawX]);
        }),
        // ---- Tramplesaurus Rex, batch 2 ----
        // "While you don't control another Dinosaur" as Thopter-alone's condition.
        "Pugnacious Hammerskull" => s(
            &["Whenever this creature attacks while you don't control another Dinosaur, put a stun counter on it."],
            |d, _| {
                let alone = Condition::ControlNoOtherSubtype("Dinosaur");
                conditional(d, When::Attacks, alone, vec![], vec![Effect::StunSelf(1)]);
            },
        ),
        // The Regalia's reveal, as it enters.
        "Clifftop Lookout" => s(
            &["When this creature enters, reveal cards from the top of your library until you reveal a land card. Put that card onto the battlefield tapped and the rest on the bottom of your library in a random order."],
            |d, _| {
                let reveal = Effect::GrowPc(GrowPcEffect::RevealUntilOntoBattlefield { creature: false });
                on(d, When::Enters, vec![], vec![reveal]);
            },
        ),
        // Gift a card on a permanent spell (CR 702.174): cast kicked for {0} to promise it; both
        // "when it enters" parts trigger only then.
        "Scrapshooter" => s(
            &[
                "Gift a card",
                "When this creature enters, if the gift was promised, destroy target artifact or enchantment an opponent controls.",
            ],
            |d, _| {
                d.mp_pc.role = bolt_core::MpPcRole::GiftOpponent; // multiplayer: game/mp_pc.rs
                d.kicker = ManaCost::parse("{0}");
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![Effect::GiftCard]);
                let theirs = ARTIFACT_OR_ENCHANTMENT.controlled_by(Controller::Opponent);
                conditional(d, When::Enters, Condition::Kicked, vec![theirs], vec![Effect::Destroy(0)]);
            },
        ),
        // ---- Calling All Angels, batch 2 ----
        // Thran Turbine's "you may return" upkeep, as Emeria's.
        "Reya Dawnbringer" => s(
            &["At the beginning of your upkeep, you may return target creature card from your graveyard to the battlefield."],
            |d, _| {
                let mut a = Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                a.optional = true;
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability: a });
            },
        ),
        // Crystal Barricade's player hexproof; the life as Illusory Ambusher's amount.
        "Metropolis Reformer" => s(
            &["You have hexproof.", "Whenever this creature is dealt damage, you gain that much life."],
            |d, _| {
                d.player_hexproof = true;
                on(d, When::DealtDamage, vec![], vec![Effect::GainLifeAmount]);
            },
        ),
        // The Clue goes to the destroyed permanent's controller, as Tear Asunder-style
        // `Who::ControllerOf` tokens.
        "Fateful Absence" => s(
            &["Destroy target creature or planeswalker. Its controller investigates."],
            |d, t| {
                let clue = Effect::CreateToken { who: Who::ControllerOf(0), def: t.clue, n: 1 };
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0), clue]);
            },
        ),
        // Banishing Light's exile, once per opponent: lane PD's per-player slots (one in 1v1),
        // each optional.
        "Grasp of Fate" => s(
            &["When this enchantment enters, for each opponent, exile up to one target nonland permanent that player controls until this enchantment leaves the battlefield."],
            |d, _| {
                let targets = per_player(OPP_NONLAND, bolt_core::LpPdSlot::EachUpTo);
                let effects = per_slot(OPP_NONLAND, Effect::ExileUntilSourceLeaves);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(targets, effects) });
            },
        ),
        // ---- 20 Ways to Win, batch 2 ----
        // Soul Warden's two triggers, optional.
        "Soul's Attendant" => s(&["Whenever another creature enters, you may gain 1 life."], |d, _| {
            for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                may(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            }
        }),
        // Animar's protection static (WUBRG order).
        "Auriok Champion" => s(
            &["Protection from black and from red", "Whenever another creature enters, you may gain 1 life."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, true, true, false];
                for when in [When::AnotherCreatureYouControlEnters, When::CreatureOpponentControlsEnters] {
                    may(d, when, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
                }
            },
        ),
        // Benevolent Bodyguard's protection, on a creature or enchantment you control.
        "Alseid of Life's Bounty" => s(
            &["{1}, Sacrifice this creature: Target creature or enchantment you control gains protection from the color of your choice until end of turn."],
            |d, _| {
                let yours = CREATURE_OR_ENCHANTMENT.controlled_by(Controller::You);
                let n = activated(d, "{1}", false, vec![yours], vec![Effect::ProtectionChosenColorEot(Some(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Noggle the Mind's shape: type, base 0/4, no abilities.
        "Lignify" => s(
            &["Enchant creature", "Enchanted creature is a Treefolk with base power and toughness 0/4 and loses all abilities."],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.enchanted_creature_type_becomes = Some("Treefolk");
                d.statics.push(Static {
                    subtype: None,
                    lose_abilities: true,
                    base_pt: Some((0, 4)),
                    protection: [false; 5],
                    scale: None,
                    scope: Scope::Attached,
                    your_turn_only: false,
                    condition: None,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::NONE,
                    set_colors: None,
                    becomes_land: false,
                });
            },
        ),
        _ => None,
    }
}

pub const PRE_PA_SCRIPTED: &[&str] = &[
    "Fire Diamond",
    "Radiant Fountain",
    "Thornglint Bridge",
    "Carnage Tyrant",
    "Steel Leaf Champion",
    "Regal Imperiosaur",
    "Dungrove Elder",
    "Ripjaw Raptor",
    "Colossal Majesty",
    "Hulking Raptor",
    "Overwhelming Stampede",
    "Crucible of Fire",
    "Terror of Mount Velus",
    "Breath Weapon",
    "Shivan Devastator",
    "Count on Luck",
    "Darksteel Juggernaut",
    "Sphinx's Revelation",
    "Pugnacious Hammerskull",
    "Clifftop Lookout",
    "Scrapshooter",
    "Reya Dawnbringer",
    "Metropolis Reformer",
    "Fateful Absence",
    "Soul's Attendant",
    "Auriok Champion",
    "Alseid of Life's Bounty",
    "Lignify",
    "Grasp of Fate",
];
