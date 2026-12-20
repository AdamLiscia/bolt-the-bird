//! Star Trek precons (trc), lane TB: the unsupported cards of Klingon Fury (Worf, Defiant
//! Commander) and We Are the Borg (The Borg Queen), plus lane TA's token-only parks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/trc_tb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

const KLINGON_OR_WARRIOR: &[&str] = &["Klingon", "Warrior"];

/// "[Scope] get +P/+T" (Tempered Steel), with an optional condition (a station threshold).
fn anthem(d: &mut CardDef, scope: Scope, p: i32, t: i32, condition: Option<StaticCondition>) {
    d.statics.push(Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition,
        power: p,
        toughness: t,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    });
}

/// Station (CR 702.184) as Borg Scout Sphere: the player names the other creature to tap; its
/// power in charge counters, only as a sorcery. An artifact creature at `at`+.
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
        // ---- Klingon Fury ----
        // Melee (CR 702.121a) as pg_grow_r1_pb's: a "whenever this creature attacks" trigger.
        "Ferocious Colonist" => s(&["Melee"], |d, _| {
            on(d, When::Attacks, vec![], vec![Effect::LaneLpPb(LpPbEffect::GrowMelee)]);
        }),
        // Kicker as wanted_c's. "Other creatures you control": this one already has deathtouch, so
        // granting it to every creature you control is the same.
        "Blood-Sport Champion" => s(
            &[
                "Kicker {2}",
                "When this creature enters, if it was kicked, other creatures you control gain deathtouch until end of turn.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{2}");
                let grant = Effect::GrantAll { who: Who::You, keywords: Keywords::DEATHTOUCH };
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![grant]);
            },
        ),
        "Cha'DIch Investigator" => s(
            &["When this creature enters, create a 2/1 red Klingon Warrior creature token with haste."],
            |d, t| {
                let tok = Effect::CreateToken { who: Who::You, def: t.grown("klingon_warrior_2_1_red_haste"), n: 1 };
                on(d, When::Enters, vec![], vec![tok]);
            },
        ),
        // "Up to two" as Angel of the Ruins.
        "Chancellor Gorkon" => s(&["When Chancellor Gorkon dies, exile up to two target creatures."], |d, _| {
            d.triggers.push(Trigger {
                when: When::Dies,
                ability: up_to(vec![CREATURE; 2], vec![Effect::Exile(0), Effect::Exile(1)]),
            });
        }),
        // The discount as Bureau Headmaster's (`LpFExt::spell_discount_subtypes`: {1} less when the
        // spell has either subtype); the ping as Reckless Fireweaver's.
        "Gagh Slinger" => s(
            &[
                "Klingon spells and Warrior spells you cast cost {1} less to cast.",
                "Whenever another Klingon or Warrior you control enters, this creature deals 1 damage to each opponent.",
            ],
            |d, _| {
                d.lp_f.spell_discount_subtypes = KLINGON_OR_WARRIOR;
                on(
                    d,
                    When::AnotherYouControlEntersWithAnySubtype(KLINGON_OR_WARRIOR),
                    vec![],
                    vec![damage(1, Recipient::EachOpponent)],
                );
            },
        ),
        "Indelicate Healer" => s(
            &["Whenever this creature or another Klingon or Warrior you control enters, creatures you control gain lifelink until end of turn."],
            |d, _| {
                let grant = || vec![Effect::GrantAll { who: Who::You, keywords: Keywords::LIFELINK }];
                on(d, When::Enters, vec![], grant());
                on(d, When::AnotherYouControlEntersWithAnySubtype(KLINGON_OR_WARRIOR), vec![], grant());
            },
        ),
        // ---- We Are the Borg ----
        "Tempered Steel" => s(&["Artifact creatures you control get +2/+2."], |d, _| {
            anthem(d, Scope::YourArtifactCreatures, 2, 2, None);
        }),
        "Command Subadjunct" => s(&["Artifact creatures you control have vigilance."], |d, _| {
            static_on(d, Scope::YourArtifactCreatures, false, Keywords::VIGILANCE);
        }),
        // Indestructible itself is the keyword line.
        "Darksteel Plate" => s(&["Equipped creature has indestructible.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::INDESTRUCTIBLE);
            equip(d, "{2}");
        }),
        // The discard ability as Keening Stone's neighbours (`from_hand_discard`); "It" is the card.
        "Locutus, the One Who Speaks" => s(
            &[
                "Artifact creatures you control get +1/+1.",
                "{W}{B}, Discard this card: It deals 2 damage to target creature. You gain 2 life.",
            ],
            |d, _| {
                anthem(d, Scope::YourArtifactCreatures, 1, 1, None);
                let fx = vec![damage(2, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 2 }];
                let n = activated(d, "{W}{B}", false, vec![CREATURE], fx);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // "X is its power": last known, as Jacked Rabbit's `CreateTokensPower`.
        "Stratagem Emulator" => s(
            &["When this creature dies, create X 1/1 colorless Borg artifact creature tokens, where X is its power."],
            |d, t| {
                on(d, When::Dies, vec![], vec![Effect::CreateTokensPower { def: t.grown("borg_1_1_artifact") }]);
            },
        ),
        // Station as Borg Scout Sphere; both 7+ abilities (flying, the anthem) only from 7 counters.
        "Class-4 Tactical Cube" => s(
            &[
                "When this Spacecraft enters, create two 1/1 colorless Borg artifact creature tokens.",
                "Station",
                "7+ | Flying",
                "Artifact creatures you control get +1/+1.",
            ],
            |d, t| {
                let borg = Effect::CreateToken { who: Who::You, def: t.grown("borg_1_1_artifact"), n: 2 };
                on(d, When::Enters, vec![], vec![borg]);
                station(d, 7);
                d.keywords = d.keywords.with(Keywords::FLYING);
                anthem(d, Scope::YourArtifactCreatures, 1, 1, Some(StaticCondition::KindCountersAtLeast(7)));
            },
        ),
        // ---- Lane TA's token parks (Federation Fleet, Landing Party) ----
        "Worf, Son of Mogh" => s(
            &[
                "Other Officers you control get +1/+1.",
                "Seek out \u{2014} Whenever you draw your second card each turn, create a 1/1 red Officer creature token.",
            ],
            |d, t| {
                lord(d, "Officer");
                let tok = Effect::CreateToken { who: Who::You, def: t.grown("officer_1_1_red"), n: 1 };
                on(d, When::YouDrawSecond, vec![], vec![tok]);
            },
        ),
        "M'Ress, Crew Coordinator" => s(
            &["Landfall \u{2014} Whenever a land you control enters, create two 1/1 red Officer creature tokens."],
            |d, t| {
                let tok = Effect::CreateToken { who: Who::You, def: t.grown("officer_1_1_red"), n: 2 };
                on(d, When::LandYouControlEnters, vec![], vec![tok]);
            },
        ),
        "Tribble Cluster" => s(
            &[
                "At the beginning of combat on your turn, put a +1/+1 counter on this creature.",
                "When this creature dies, create X 1/1 white Tribble creature tokens with \"This token can't block,\" where X is this creature's power.",
            ],
            |d, t| {
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let tribbles = Effect::CreateTokensPower { def: t.grown("tribble_1_1_white_cant_block") };
                on(d, When::Dies, vec![], vec![tribbles]);
            },
        ),
        // "One or more Officers" as Broodcaller Scourge's Dragons; the cost taps any untapped
        // creature you control, Janeway included (`tap_named_includes_source`).
        "Captain Janeway, Endgame" => s(
            &[
                "Whenever one or more Officers you control deal combat damage to a player, you draw a card and create a 1/1 red Officer creature token.",
                "{2}, Tap an untapped creature you control: Captain Janeway can't be blocked this turn.",
            ],
            |d, t| {
                let tok = Effect::CreateToken { who: Who::You, def: t.grown("officer_1_1_red"), n: 1 };
                on(d, When::YourSubtypeDealCombatDamageToPlayer("Officer"), vec![], vec![draw(1), tok]);
                let n = activated(d, "{2}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        _ => None,
    }
}

pub const TRC_TB_SCRIPTED: &[&str] = &[
    "Ferocious Colonist",
    "Blood-Sport Champion",
    "Cha'DIch Investigator",
    "Chancellor Gorkon",
    "Gagh Slinger",
    "Indelicate Healer",
    "Tempered Steel",
    "Command Subadjunct",
    "Darksteel Plate",
    "Locutus, the One Who Speaks",
    "Stratagem Emulator",
    "Class-4 Tactical Cube",
    "Worf, Son of Mogh",
    "M'Ress, Crew Coordinator",
    "Tribble Cluster",
    "Captain Janeway, Endgame",
];
