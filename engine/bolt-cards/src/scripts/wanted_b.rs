//! Wanted cards, lane B: Time's Magda deck (handoff/wanted/lane_b.txt), card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/wanted_b.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpVEffect;

/// "target permanent": any permanent, lands included.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "{T}: Add {C}."
fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

/// "Prowess": whenever you cast a noncreature spell, +1/+1 until end of turn (pg_grow_r10_pa.rs).
fn prowess(d: &mut CardDef) {
    on(
        d,
        When::YouCastNoncreature,
        vec![],
        vec![Effect::PumpSelf {
            power: 1,
            toughness: 1,
        }],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Temple of the False God's land count, as an "Activate only if" (`lpa_only_if`, Arch of
        // Orazca's field) on a Monument-style "{cost}, {T}, Sacrifice" ability.
        "Cryptic Caves" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}, Sacrifice this land: Draw a card. Activate only if you control five or more lands.",
            ],
            |d, _| {
                colorless(d);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].lpa_only_if = Some(Condition::ControlLandsAtLeast(5));
            },
        ),
        // Ward—Pay 2 life as Zul Ashur; prowess as Stormcatch Mentor.
        "Dwarven Forge-Chanter" => s(&["Ward—Pay 2 life.", "Prowess"], |d, _| {
            d.ward_life = Some(2);
            prowess(d);
        }),
        // Trample comes from the oracle's keywords. "That creature's controller" as Massacre Wurm's
        // "that player" (`about`, game/mp_pd.rs): the dead creature's controller in multiplayer.
        "Gimli, Counter of Kills" => s(
            &["Whenever a creature an opponent controls dies, Gimli deals 1 damage to that creature's controller."],
            |d, _| {
                on(
                    d,
                    When::OpponentCreatureDies,
                    vec![],
                    vec![damage(1, Recipient::OpponentThatPlayer)],
                );
            },
        ),
        // Heliod's Pilgrim's optional tutor, for a Goblin card.
        "Goblin Matron" => s(
            &["When this creature enters, you may search your library for a Goblin card, reveal that card, put it into your hand, then shuffle."],
            |d, _| may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Goblin"), SearchTo::Hand)]),
        ),
        // Forsaken Miner's "can't block"; the Adventure as Bramble Familiar's (`omen` + `adventure`).
        "Rimrock Knight // Boulder Rush" => s(
            &[
                "This creature can't block.",
                "Omen: Target creature gets +2/+0 until end of turn.",
            ],
            |d, _| {
                d.cant_block = true;
                omen(
                    d,
                    Ability::new(
                        vec![CREATURE],
                        vec![Effect::Pump {
                            slot: 0,
                            power: 2,
                            toughness: 0,
                        }],
                    ),
                );
                d.adventure = true;
            },
        ),
        // Wipe Away's split second; Shock's 2 damage to any target.
        "Sudden Shock" => s(
            &["Split second", "Sudden Shock deals 2 damage to any target."],
            |d, _| {
                d.split_second = true;
                spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
            },
        ),
        // "Becomes a God in addition to its other types" as Olivia Voldaren's "becomes a Vampire"
        // (for as long as it stays); the indestructible counter as Claim the Kingdom's.
        "Tyrite Sanctum" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}: Target legendary creature becomes a God in addition to its other types. Put a +1/+1 counter on it.",
                "{4}, {T}, Sacrifice this land: Put an indestructible counter on target God.",
            ],
            |d, _| {
                colorless(d);
                let legendary = Filter {
                    legendary_only: true,
                    ..CREATURE
                };
                activated(
                    d,
                    "{2}",
                    true,
                    vec![legendary],
                    vec![
                        Effect::LaneLpV(LpVEffect::SlotBecomesSubtypes(0, &["God"])),
                        Effect::Counters { slot: 0, n: 1 },
                    ],
                );
                let god = Filter {
                    subtype: Some("God"),
                    ..PERMANENT
                };
                let indestructible = Effect::KeywordCounter {
                    slot: 0,
                    keywords: Keywords::INDESTRUCTIBLE,
                };
                let n = activated(d, "{4}", true, vec![god], vec![indestructible]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // "Exile a creature card from your graveyard" in the cost as Throne of Death's (the player
        // names the card with `Action::ActivateWith`).
        "Vault Robber" => s(
            &["{1}, {T}, Exile a creature card from your graveyard: Create a Treasure token."],
            |d, t| {
                let treasure = Effect::CreateToken {
                    who: Who::You,
                    def: t.treasure,
                    n: 1,
                };
                let n = activated(d, "{1}", true, vec![], vec![treasure]);
                d.activated[n].exile_creature_card = true;
            },
        ),
        // Haste comes from the oracle's keywords. Involuntary Employment's threaten, on any target
        // permanent.
        "Zealous Conscripts" => s(
            &["When this creature enters, gain control of target permanent until end of turn. Untap that permanent. It gains haste until end of turn."],
            |d, _| {
                on(
                    d,
                    When::Enters,
                    vec![PERMANENT],
                    vec![
                        Effect::GainControlUntilEot(0),
                        Effect::UntapTarget(0),
                        Effect::Grant {
                            slot: 0,
                            keywords: Keywords::HASTE,
                        },
                    ],
                );
            },
        ),
        _ => None,
    }
}

pub const WANTED_B_SCRIPTED: &[&str] = &[
    "Cryptic Caves",
    "Dwarven Forge-Chanter",
    "Gimli, Counter of Kills",
    "Goblin Matron",
    "Rimrock Knight // Boulder Rush",
    "Sudden Shock",
    "Tyrite Sanctum",
    "Vault Robber",
    "Zealous Conscripts",
];
