//! Star Trek precons (trc), lane TB: the unsupported cards of Klingon Fury (Worf, Defiant
//! Commander) and We Are the Borg (The Borg Queen), plus lane TA's token-only parks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/trc_tb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpJEffect, LpPbEffect};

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
            d.mana_ext.w4c_bugs18.leaves_at_once = true;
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
        // Hexproof during your turn as Duelist of Deep Faith's first strike: on the Spacecraft
        // itself (a creature or not) and on creatures you control.
        "K'Vort-Class Raider" => s(
            &[
                "During your turn, this Spacecraft and creatures you control have hexproof.",
                "Station",
                "4+ | Flying, menace, haste",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::HEXPROOF);
                static_on(d, Scope::YourCreatures, true, Keywords::HEXPROOF);
                station(d, 4);
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::MENACE).with(Keywords::HASTE);
            },
        ),
        // "One or two targets": two slots, at least one filled.
        "K't'inga-Class Battle Cruiser" => s(
            &[
                "Whenever this Spacecraft enters or attacks, one or two target Klingons and/or Warriors you control gain flying until end of turn.",
                "Station",
                "4+ | Flying",
            ],
            |d, _| {
                let kw = Filter { subtypes_any: KLINGON_OR_WARRIOR, ..YOUR_CREATURE };
                for when in [When::Enters, When::Attacks] {
                    let fx = vec![
                        Effect::Grant { slot: 0, keywords: Keywords::FLYING },
                        Effect::Grant { slot: 1, keywords: Keywords::FLYING },
                    ];
                    let mut a = Ability::new(vec![kw; 2], fx);
                    a.min_targets = Some(1);
                    d.triggers.push(Trigger { when, ability: a });
                }
                station(d, 4);
                d.keywords = d.keywords.with(Keywords::FLYING);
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
        // The discount as Etherium Sculptor's; the cast trigger is printed in the 7+ box, as Uthros
        // Research Craft's 3+ trigger.
        "Type-03 Borg Vessel" => s(
            &[
                "Artifact spells you cast cost {1} less to cast.",
                "Station",
                "7+ | Flying",
                "Whenever you cast a spell, create a 1/1 colorless Borg artifact creature token.",
            ],
            |d, t| {
                d.lp_gu.artifact_spell_discount = 1;
                station(d, 7);
                d.keywords = d.keywords.with(Keywords::FLYING);
                let borg = Effect::CreateToken { who: Who::You, def: t.grown("borg_1_1_artifact"), n: 1 };
                let mut a = Ability::new(vec![], vec![borg]);
                a.condition = Some(Condition::SourceKindCountersAtLeast(7));
                d.triggers.push(Trigger { when: When::YouCast, ability: a });
            },
        ),
        // Charge counters are its own kind (`Object::kind_counters`), as Assemble the Legion's muster
        // counters.
        "Maturation Chamber" => s(
            &[
                "Whenever you cast an artifact spell, put a charge counter on this artifact.",
                "{4}, {T}: Create a 1/1 colorless Borg artifact creature token for each charge counter on this artifact. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::YouCastArtifact, vec![], vec![Effect::KindCounterSelf(1)]);
                let borg = Effect::LaneLpJ(LpJEffect::CreateTokensPerKindCounter { def: t.grown("borg_1_1_artifact") });
                let n = activated(d, "{4}", true, vec![], vec![borg]);
                d.activated[n].sorcery = true;
            },
        ),
        // Charge counters as the card's own kind (`ZonesExt::enters_with_kind_counters`); the cost
        // removes any counter (`remove_counters_self`, as Glen Elendra Guardian's). The mode is chosen
        // as it's activated (CR 700.2): one ability per mode, each with the whole cost.
        "Reconnaissance Partition" => s(
            &[
                "This creature enters with two charge counters on it.",
                "{T}, Remove a counter from this creature: Choose one \u{2014}",
                "\u{2022} Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "\u{2022} Draw a card.",
            ],
            |d, _| {
                d.zones.enters_with_kind_counters = 2;
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                for effect in [land, draw(1)] {
                    let n = activated(d, "", true, vec![], vec![effect]);
                    d.activated[n].remove_counters_self = 1;
                }
            },
        ),
        // Hedron Archive's {C}{C}; "any number of target players": one optional slot per seat.
        "Stonespeaker Crystal" => s(
            &[
                "{T}: Add {C}{C}.",
                "{2}, {T}, Sacrifice this artifact: Exile any number of target players' graveyards. Draw a card.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 2;
                let seats = bolt_core::game::MAX_SEATS as u8;
                let mut fx: Vec<Effect> = (0..seats).map(|i| Effect::ExileGraveyard { who: Who::TargetPlayer(i) }).collect();
                fx.push(draw(1));
                let n = activated(d, "{2}", true, vec![Filter::PLAYER; seats as usize], fx);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].sacrifice_self = true;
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
        // The attack trigger is printed in the 6+ box; "up to seven" as seven optional slots.
        "Shuttlecraft Galileo" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, create a 1/1 red Officer creature token.",
                "Station",
                "6+ | Flying",
                "Whenever Shuttlecraft Galileo attacks, up to seven target attacking creatures gain flying until end of turn.",
            ],
            |d, t| {
                let tok = Effect::CreateToken { who: Who::You, def: t.grown("officer_1_1_red"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![tok]);
                station(d, 6);
                d.keywords = d.keywords.with(Keywords::FLYING);
                let attacker = Filter { attacking: true, ..CREATURE };
                let fx = (0..7).map(|i| Effect::Grant { slot: i, keywords: Keywords::FLYING }).collect();
                let mut a = up_to(vec![attacker; 7], fx);
                a.condition = Some(Condition::SourceKindCountersAtLeast(6));
                d.triggers.push(Trigger { when: When::Attacks, ability: a });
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
    "K'Vort-Class Raider",
    "K't'inga-Class Battle Cruiser",
    "Type-03 Borg Vessel",
    "Maturation Chamber",
    "Shuttlecraft Galileo",
    "Reconnaissance Partition",
    "Stonespeaker Crystal",
];
