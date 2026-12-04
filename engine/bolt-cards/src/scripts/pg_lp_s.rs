//! Playgroup decks, Mac lane S: Light-Paws, Emperor's Voice (NL 160, aura voltron). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_s.rs. Engine pieces:
//! bolt-core/src/game/lp_s.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpSEffect;

/// A static ability that changes nothing until its fields are set.
fn plain_static(scope: Scope) -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

/// "Enchant <filter>": an Aura spell targeting what it will enchant.
fn aura(d: &mut CardDef, what: Filter) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![what], vec![]));
}

/// "Enchant creature" with "Enchanted creature gets +P/+T and has <keywords>."
fn aura_pump(d: &mut CardDef, power: i32, toughness: i32, keywords: Keywords) {
    aura(d, CREATURE);
    attached(d, false, power, toughness, keywords);
}

/// "Enchanted creature has protection from <colors>." (WUBRG indices)
fn aura_protection(d: &mut CardDef, colors: &[usize]) {
    aura(d, CREATURE);
    let mut s = plain_static(Scope::Attached);
    for &c in colors {
        s.protection[c] = true;
    }
    d.statics.push(s);
}

/// "{cost}: Attach this Aura to target <filter>."
fn attach_ability(d: &mut CardDef, cost: &str, to: Filter) {
    activated(d, cost, false, vec![to], vec![Effect::Attach { slot: 0 }]);
}

const OPP_CREATURE_OR_PLANESWALKER: Filter = Filter {
    players: false,
    controller: Controller::Opponent,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Battle Mastery" => s(&["Enchant creature", "Enchanted creature has double strike."], |d, _| {
            aura_pump(d, 0, 0, Keywords::DOUBLE_STRIKE)
        }),
        "Gift of Granite" => s(&["Enchant creature", "Enchanted creature gets +0/+2."], |d, _| {
            aura_pump(d, 0, 2, Keywords::NONE)
        }),
        "Indomitable Will" => s(&["Enchant creature", "Enchanted creature gets +1/+2."], |d, _| {
            aura_pump(d, 1, 2, Keywords::NONE)
        }),
        "Stoneskin" => s(&["Enchant creature", "Enchanted creature gets +0/+10."], |d, _| {
            aura_pump(d, 0, 10, Keywords::NONE)
        }),
        "Hyena Umbra" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1 and has first strike.", "Umbra armor"],
            |d, _| {
                aura_pump(d, 1, 1, Keywords::FIRST_STRIKE);
                d.umbra_armor = true;
            },
        ),
        "Felidar Umbra" => s(
            &[
                "Enchant creature",
                "Enchanted creature has lifelink.",
                "{1}{W}: Attach this Aura to target creature you control.",
                "Umbra armor",
            ],
            |d, _| {
                aura_pump(d, 0, 0, Keywords::LIFELINK);
                attach_ability(d, "{1}{W}", YOUR_CREATURE);
                d.umbra_armor = true;
            },
        ),
        "Military Discipline" => s(
            &[
                "Enchant creature",
                "When this Aura enters, enchanted creature gains first strike until end of turn.",
                "Enchanted creature gets +1/+0.",
            ],
            |d, _| {
                aura_pump(d, 1, 0, Keywords::NONE);
                on(d, When::Enters, vec![], vec![Effect::GrantAttached(Keywords::FIRST_STRIKE)]);
            },
        ),
        "Triclopean Sight" => s(
            &[
                "Enchant creature",
                "When this Aura enters, untap enchanted creature.",
                "Enchanted creature gets +1/+1 and has vigilance.",
            ],
            |d, _| {
                aura_pump(d, 1, 1, Keywords::VIGILANCE);
                on(d, When::Enters, vec![], vec![Effect::UntapAttached]);
            },
        ),
        "Sentinel's Mark" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +1/+2 and has vigilance.",
                "Addendum \u{2014} When this Aura enters, if you cast it during your main phase, enchanted creature gains lifelink until end of turn.",
            ],
            |d, _| {
                aura_pump(d, 1, 2, Keywords::VIGILANCE);
                // Cast during your main phase: it resolved, and so entered, in that main phase.
                let addendum = Condition::Both(Box::new(Condition::CastIt), Box::new(Condition::YourMainPhase));
                let lifelink = vec![Effect::GrantAttached(Keywords::LIFELINK)];
                conditional(d, When::Enters, addendum, vec![], lifelink);
            },
        ),
        "On Serra's Wings" => s(
            &[
                "Enchant creature",
                "Enchanted creature is legendary, gets +1/+1, and has flying, vigilance, and lifelink.",
            ],
            |d, _| {
                let k = Keywords::FLYING.with(Keywords::VIGILANCE).with(Keywords::LIFELINK);
                aura_pump(d, 1, 1, k);
                d.zones.enchanted_is_legendary = true;
            },
        ),
        "Guardian's Magemark" => s(
            &["Enchant creature", "Creatures you control that are enchanted get +1/+1."],
            |d, _| {
                aura(d, CREATURE);
                d.statics.push(Static { power: 1, toughness: 1, ..plain_static(Scope::YourEnchantedCreatures) });
            },
        ),
        "Armored Ascension" => s(
            &["Enchant creature", "Enchanted creature gets +1/+1 for each Plains you control and has flying."],
            |d, _| {
                // The scale multiplies only power and toughness: flying stays with no Plains.
                aura_pump(d, 1, 1, Keywords::FLYING);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerYouControlSubtype("Plains"));
            },
        ),
        "Cartouche of Solidarity" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, create a 1/1 white Warrior creature token with vigilance.",
                "Enchanted creature gets +1/+1 and has first strike.",
            ],
            |d, t| {
                aura(d, YOUR_CREATURE);
                attached(d, false, 1, 1, Keywords::FIRST_STRIKE);
                let warrior = Effect::CreateToken { who: Who::You, def: t.warrior_white, n: 1 };
                let vigilance = Effect::LaneS15(bolt_core::S15Effect::GrantCreatedPermanently(Keywords::VIGILANCE));
                on(d, When::Enters, vec![], vec![warrior, vigilance]);
            },
        ),
        "Indestructibility" => s(
            &["Enchant permanent", "Enchanted permanent has indestructible."],
            |d, _| {
                // Any permanent the Aura check (CR 303.4d) can hold: creatures, artifacts, lands and
                // planeswalkers. An enchantment or battle that's nothing else isn't offered.
                let permanent = Filter { players: false, artifacts: true, lands: true, ..Filter::ANY };
                aura(d, permanent);
                attached(d, false, 0, 0, Keywords::INDESTRUCTIBLE);
            },
        ),
        "Timely Ward" => s(
            &[
                "You may cast this spell as though it had flash if it targets a commander.",
                "Enchant creature",
                "Enchanted creature has indestructible.",
            ],
            |d, _| {
                aura(d, Filter { commander_unless_sorcery_timing: true, ..CREATURE });
                attached(d, false, 0, 0, Keywords::INDESTRUCTIBLE);
                d.zones.flash_if_targets_commander = true;
            },
        ),
        "Mask of Law and Grace" => s(
            &["Enchant creature", "Enchanted creature has protection from black and from red."],
            |d, _| aura_protection(d, &[2, 3]),
        ),
        "Shield of Duty and Reason" => s(
            &["Enchant creature", "Enchanted creature has protection from green and from blue."],
            |d, _| aura_protection(d, &[4, 1]),
        ),
        "Chains of Custody" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, exile target nonland permanent an opponent controls until this Aura leaves the battlefield.",
                "Enchanted creature has ward {2}.",
            ],
            |d, _| {
                aura(d, YOUR_CREATURE);
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                d.enchanted_ward = Some(ManaCost::parse("{2}").expect("cost"));
            },
        ),
        "Faith Unbroken" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, exile target creature an opponent controls until this Aura leaves the battlefield.",
                "Enchanted creature gets +2/+2.",
            ],
            |d, _| {
                aura(d, YOUR_CREATURE);
                attached(d, false, 2, 2, Keywords::NONE);
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Ossification" => s(
            &[
                "Enchant basic land you control",
                "When this Aura enters, exile target creature or planeswalker an opponent controls until this Aura leaves the battlefield.",
            ],
            |d, _| {
                let basic = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    basic_only: true,
                    controller: Controller::You,
                    ..Filter::ANY
                };
                aura(d, basic);
                let exile = vec![Effect::ExileUntilSourceLeaves(0)];
                on(d, When::Enters, vec![OPP_CREATURE_OR_PLANESWALKER], exile);
            },
        ),
        "Detainment Spell" => s(
            &[
                "Enchant creature",
                "Enchanted creature's activated abilities can't be activated.",
                "{1}{W}: Attach this Aura to target creature.",
            ],
            |d, _| {
                aura(d, CREATURE);
                d.enchanted_stops_activations = true;
                attach_ability(d, "{1}{W}", CREATURE);
            },
        ),
        "Heliod's Punishment" => s(
            &[
                "Enchant creature",
                "This Aura enters with four task counters on it.",
                "Enchanted creature can't attack or block. It loses all abilities and has \"{T}: Remove a task counter from Heliod's Punishment. Then if it has no task counters on it, destroy Heliod's Punishment.\"",
            ],
            |d, _| {
                aura(d, CREATURE);
                // Task counters are the Aura's own kind (`kind_counters`).
                d.zones.enters_with_kind_counters = 4;
                d.zones.enchanted_cant_attack_or_block = true;
                d.statics.push(Static { lose_abilities: true, ..plain_static(Scope::Attached) });
                let task = Effect::LaneLpS(LpSEffect::RemoveKindCounterThenDestroyIfNone);
                let n = activated(d, "", false, vec![], vec![task]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        "Reprobation" => s(
            &[
                "Enchant creature",
                "Enchanted creature loses all abilities and is a Coward creature with base power and toughness 0/1.",
            ],
            |d, _| {
                aura(d, CREATURE);
                d.enchanted_creature_type_becomes = Some("Coward");
                d.enchanted_card_types_become = Some(Types { creature: true, ..Types::default() });
                d.statics.push(Static { lose_abilities: true, base_pt: Some((0, 1)), ..plain_static(Scope::Attached) });
            },
        ),
        "Temporal Isolation" => s(
            &[
                "Enchant creature",
                "Enchanted creature has shadow.",
                "Prevent all damage that would be dealt by enchanted creature.",
            ],
            |d, _| {
                aura_pump(d, 0, 0, Keywords::SHADOW);
                d.zones.enchanted_deals_no_damage = true;
            },
        ),
        "Kor Spiritdancer" => s(
            &[
                "This creature gets +2/+2 for each Aura attached to it.",
                "Whenever you cast an Aura spell, you may draw a card.",
            ],
            |d, _| {
                d.statics.push(Static {
                    power: 2,
                    toughness: 2,
                    scale: Some(Scale::PerAuraAttachedToThis),
                    ..plain_static(Scope::This)
                });
                may(d, When::YouCastSubtype("Aura"), vec![], vec![draw(1)]);
            },
        ),
        "Sram, Senior Edificer" => s(
            &["Whenever you cast an Aura, Equipment, or Vehicle spell, draw a card."],
            |d, _| {
                // A spell is at most one of the three, so one trigger each draws once.
                for sub in ["Aura", "Equipment", "Vehicle"] {
                    on(d, When::YouCastSubtype(sub), vec![], vec![draw(1)]);
                }
            },
        ),
        "Sigarda's Aid" => s(
            &[
                "You may cast Aura and Equipment spells as though they had flash.",
                "Whenever an Equipment you control enters, you may attach it to target creature you control.",
            ],
            |d, _| {
                d.zones.aura_equipment_flash = true;
                let it = Filter { triggering: true, ..ARTIFACT };
                let attach = Effect::LaneLpS(LpSEffect::AttachSlotTo { what: 0, to: 1 });
                may(d, When::LpSEquipmentYouControlEnters, vec![it, YOUR_CREATURE], vec![attach]);
            },
        ),
        "Surge of Salvation" => s(
            &["You and permanents you control gain hexproof until end of turn. Prevent all damage that black and/or red sources would deal to creatures you control this turn."],
            |d, _| {
                let effects = vec![
                    Effect::YouGainHexproofEot,
                    Effect::GrantAllPermanentsYouControl(Keywords::HEXPROOF),
                    Effect::LaneLpS(LpSEffect::PreventBlackRedToYourCreaturesThisTurn),
                ];
                spell(d, vec![], effects);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_S_SCRIPTED: &[&str] = &[
    "Battle Mastery",
    "Gift of Granite",
    "Indomitable Will",
    "Stoneskin",
    "Hyena Umbra",
    "Felidar Umbra",
    "Military Discipline",
    "Triclopean Sight",
    "Sentinel's Mark",
    "On Serra's Wings",
    "Guardian's Magemark",
    "Armored Ascension",
    "Cartouche of Solidarity",
    "Indestructibility",
    "Timely Ward",
    "Mask of Law and Grace",
    "Shield of Duty and Reason",
    "Chains of Custody",
    "Faith Unbroken",
    "Ossification",
    "Detainment Spell",
    "Heliod's Punishment",
    "Reprobation",
    "Temporal Isolation",
    "Kor Spiritdancer",
    "Sram, Senior Edificer",
    "Sigarda's Aid",
    "Surge of Salvation",
];
