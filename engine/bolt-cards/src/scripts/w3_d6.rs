//! Cards push 3, desktop lane D6: card-only scripts (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w3_d6.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPdCheck;

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// Station (CR 702.184) as trc_tb's: the player names the other creature to tap; its power in
/// charge counters, only as a sorcery. An artifact creature at `at`+.
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The copy as Esika's Chariot's; the trigger as Thopter Spy Network's.
        "Jurati, Cordial Queen" => s(
            &["Whenever one or more artifact creatures you control deal combat damage to a player, create a token that's a copy of target artifact token you control."],
            |d, _| {
                let token = Filter { tokens_only: true, controller: Controller::You, ..ARTIFACT };
                let copy = Effect::CopyToken { slot: Some(0), haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::YourArtifactCreaturesDealCombatDamageToPlayer, vec![token], vec![copy]);
            },
        ),
        "Stone Idol Generator" => s(
            &[
                "Whenever a creature you control attacks, you get {E} .",
                "{T}, Pay six {E}: Create a 6/12 colorless Construct artifact creature token with trample. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::CreatureYouControlAttacks, vec![], vec![Effect::Energy(1)]);
                let idol = Effect::CreateToken { who: Who::You, def: t.construct_6_12, n: 1 };
                let n = activated(d, "", true, vec![], vec![idol]);
                d.activated[n].lppa_energy = 6;
                d.activated[n].sorcery = true;
            },
        ),
        "Starlit Sanctum" => s(
            &[
                "{T}: Add {C}.",
                "{W}, {T}, Sacrifice a Cleric creature: You gain life equal to the sacrificed creature's toughness.",
                "{B}, {T}, Sacrifice a Cleric creature: Target player loses life equal to the sacrificed creature's power.",
            ],
            |d, _| {
                colorless(d);
                let n = activated(d, "{W}", true, vec![], vec![Effect::GainLifeAmount]);
                d.activated[n].sacrifice_subtype = Some("Cleric");
                d.activated[n].amount_from_victim_toughness = true;
                let player = Filter { creatures: false, planeswalkers: false, ..Filter::ANY };
                let lose = Effect::LoseLifeAmount(Who::TargetPlayer(0));
                let n = activated(d, "{B}", true, vec![player], vec![lose]);
                d.activated[n].sacrifice_subtype = Some("Cleric");
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        "Sunspear Shikari" => s(&["As long as this creature is equipped, it has first strike and lifelink."], |d, _| {
            static_on(d, Scope::This, false, Keywords::FIRST_STRIKE.with(Keywords::LIFELINK));
            d.statics.last_mut().expect("just added").condition = Some(StaticCondition::LpFSourceEquipped);
        }),
        "Shatter the Source" => s(
            &[
                "Convoke",
                "Choose one —",
                "• Shatter the Source deals 6 damage to target creature, planeswalker, or battle.",
                "• Destroy target artifact.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                let what = Filter { lp_pd_check: LpPdCheck::OrBattle, ..CREATURE_OR_PLANESWALKER };
                modes(
                    d,
                    vec![
                        Ability::new(vec![what], vec![damage(6, Recipient::Target(0))]),
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Invisible Stalker" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        // Dash as lane d1's: the dash cost as the alternative cost.
        "Riders of Rohan" => s(
            &[
                "When this creature enters, create two 2/2 red Human Knight creature tokens with trample and haste.",
                "Dash {4}{R}{W}",
            ],
            |d, t| {
                let knights = Effect::CreateToken { who: Who::You, def: t.human_knight_2_trample_haste, n: 2 };
                on(d, When::Enters, vec![], vec![knights]);
                d.alt_cost = Some((ManaCost::parse("{4}{R}{W}").expect("cost"), 0));
                d.mana_ext.dash = true;
            },
        ),
        "Imperial Hellkite" => s(
            &[
                "Morph {6}{R}{R}",
                "When this creature is turned face up, you may search your library for a Dragon card, reveal it, put it into your hand, then shuffle.",
            ],
            |d, _| {
                d.morph = ManaCost::parse("{6}{R}{R}");
                may(d, When::TurnedFaceUp, vec![], vec![search(SearchFor::Subtype("Dragon"), SearchTo::Hand)]);
            },
        ),
        "Master of Pearls" => s(
            &["Morph {3}{W}{W}", "When this creature is turned face up, creatures you control get +2/+2 until end of turn."],
            |d, _| {
                d.morph = ManaCost::parse("{3}{W}{W}");
                on(d, When::TurnedFaceUp, vec![], vec![Effect::PumpAll { who: Who::You, power: 2, toughness: 2 }]);
            },
        ),
        "Warped Landscape" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                colorless(d);
                let fetch = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                let n = activated(d, "{2}", true, vec![], vec![fetch]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Nylea's Colossus" => s(
            &["Constellation — Whenever this creature or another enchantment you control enters, double target creature's power and toughness until end of turn."],
            |d, _| on(d, When::EnchantmentYouControlEnters, vec![CREATURE], vec![Effect::DoublePowerToughness(0)]),
        ),
        // Yawgmoth's Will as an activated ability.
        "Magus of the Will" => s(
            &["{2}{B}, {T}, Exile this creature: Until end of turn, you may play lands and cast spells from your graveyard. If a card would be put into your graveyard from anywhere this turn, exile that card instead."],
            |d, _| {
                let n = activated(d, "{2}{B}", true, vec![], vec![Effect::PlayFromYourGraveyardThisTurn]);
                d.activated[n].exile_self = true;
            },
        ),
        "Maelstrom Nexus" => s(&["The first spell you cast each turn has cascade."], |d, _| {
            on(d, When::LpPbYouCastFirstSpellEachTurn, vec![], vec![Effect::Cascade]);
        }),
        // The timing as Norwood Priestess's.
        "Hua Tuo, Honored Physician" => s(
            &["{T}: Put target creature card from your graveyard on top of your library. Activate only during your turn, before attackers are declared."],
            |d, _| {
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "", true, vec![card], vec![Effect::ToLibrary(0, true)]);
                d.activated[n].your_turn_only = true;
                d.gr_pc.activate_before_attackers = true;
            },
        ),
        "Boon Reflection" => s(&["If you would gain life, you gain twice that much life instead."], |d, _| {
            d.life_gain_doubled = true;
        }),
        // Madness as lane d1's.
        "Asylum Visitor" => s(
            &[
                "At the beginning of each player's upkeep, if that player has no cards in hand, you draw a card and you lose 1 life.",
                "Madness {1}{B}",
            ],
            |d, _| {
                let each = When::Upkeep { your_turn_only: false };
                let effects = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                conditional(d, each, Condition::LpPbActivePlayerHandEmpty, vec![], effects);
                d.mana_ext.madness = ManaCost::parse("{1}{B}");
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        "Hidden Volcano" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R}.",
                "{4}{R}, {T}, Sacrifice this land: Discover 4. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let n = activated(d, "{4}{R}", true, vec![], vec![Effect::Discover(4)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Maelstrom Archangel" => s(
            &["Whenever this creature deals combat damage to a player, you may cast a spell from your hand without paying its mana cost."],
            |d, _| {
                let free = Effect::MayCastFromHandFree { max_mv: u32::MAX };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![free]);
            },
        ),
        "Herald of Slaanesh" => s(
            &["Locus of Slaanesh — Demon spells you cast cost {2} less to cast.", "Other Demons you control have haste."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Demon", 2));
                static_on(d, Scope::OtherYourSubtype("Demon"), false, Keywords::HASTE);
            },
        ),
        "Crash of Rhino Beetles" => s(&["This creature gets +10/+10 as long as you control ten or more lands."], |d, _| {
            static_on(d, Scope::This, false, Keywords::NONE);
            let s = d.statics.last_mut().expect("just added");
            s.condition = Some(StaticCondition::ControlLandsAtLeast(10));
            s.power = 10;
            s.toughness = 10;
        }),
        // Station as Sledge-Class Seedship's: its own keywords matter only while it's a creature.
        "I.K.S. Negh'Var, Imperial Flagship" => s(
            &["Klingons and Warriors you control have vigilance.", "Station", "10+ | Flying, vigilance"],
            |d, _| {
                static_on(d, Scope::OtherYourSubtype("Klingon"), false, Keywords::VIGILANCE);
                static_on(d, Scope::OtherYourSubtype("Warrior"), false, Keywords::VIGILANCE);
                station(d, 10);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
            },
        ),
        // The slots are two of one "target" word: different permanents (CR 115.3).
        "Volcanic Salvo" => s(
            &[
                "This spell costs {X} less to cast, where X is the total power of creatures you control.",
                "Volcanic Salvo deals 6 damage to each of up to two target creatures and/or planeswalkers.",
            ],
            |d, _| {
                d.reduction = Some(Reduction::TotalPowerOfYourCreatures);
                let each = vec![damage(6, Recipient::Target(0)), damage(6, Recipient::Target(1))];
                d.spell = Some(up_to(vec![CREATURE_OR_PLANESWALKER; 2], each));
            },
        ),
        "Viridian Shaman" => s(&["When this creature enters, destroy target artifact."], |d, _| {
            on(d, When::Enters, vec![ARTIFACT], vec![Effect::Destroy(0)]);
        }),
        // The tap cost as Sigil Tracer's: the player picks both Humans, the Chaplain not among them
        // (its own {T} taps it).
        "Devout Chaplain" => s(&["{T}, Tap two untapped Humans you control: Exile target artifact or enchantment."], |d, _| {
            let n = activated(d, "", true, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Exile(0)]);
            d.activated[n].tap_named_permanent = Some(Filter { subtype: Some("Human"), ..YOUR_CREATURE });
            d.activated[n].tap_named_count = 2;
        }),
        _ => None,
    }
}

pub const W3_D6_SCRIPTED: &[&str] = &[
    "Jurati, Cordial Queen",
    "Stone Idol Generator",
    "Starlit Sanctum",
    "Sunspear Shikari",
    "Shatter the Source",
    "Invisible Stalker",
    "Riders of Rohan",
    "Imperial Hellkite",
    "Master of Pearls",
    "Warped Landscape",
    "Nylea's Colossus",
    "Magus of the Will",
    "Maelstrom Nexus",
    "Hua Tuo, Honored Physician",
    "Boon Reflection",
    "Asylum Visitor",
    "Hidden Volcano",
    "Maelstrom Archangel",
    "Herald of Slaanesh",
    "Crash of Rhino Beetles",
    "I.K.S. Negh'Var, Imperial Flagship",
    "Volcanic Salvo",
    "Viridian Shaman",
    "Devout Chaplain",
];
