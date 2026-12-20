//! NL Commander precons, lane SB: the unsupported cards of Subjective Reality (c18) and the other
//! lane-SB decks whose commanders need core (see tests/pre_sb.rs), card-only (no engine-core
//! changes). Card text: assets/CMD_oracle_ext.json / CMD_oracle.json. Tests: tests/pre_sb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpClEffect, LpNsEffect};

const NONLAND_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};
const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// "This land enters tapped." / "{T}: Add {a} or {b}." (the common taplands)
fn tapland(d: &mut CardDef, colors: &[Color]) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(colors));
}

/// "Miracle {cost}" (CR 702.94), as Reforge the Soul.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    on(
        d,
        When::LpNsMiracle,
        vec![],
        vec![Effect::LaneLpNs(LpNsEffect::MiracleCastWindow)],
    );
}

/// "Ninjutsu {cost}" (CR 702.49), as Yuffie.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)],
    );
    d.activated[n].lpcl_ninjutsu = true;
}

/// "Evoke {cost}", as Spitebellows.
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

/// "Cycling {cost}", as blc_b's.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Subjective Reality (c18) ----
        "Meandering River" => s(&["This land enters tapped.", "{T}: Add {W} or {U}."], |d, _| {
            tapland(d, &[Color::White, Color::Blue])
        }),
        "Submerged Boneyard" => s(&["This land enters tapped.", "{T}: Add {U} or {B}."], |d, _| {
            tapland(d, &[Color::Blue, Color::Black])
        }),
        "Halimar Depths" => s(
            &[
                "This land enters tapped.",
                "When this land enters, look at the top three cards of your library, then put them back in any order.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                tapland(d, &[Color::Blue]);
                on(d, When::Enters, vec![], vec![Effect::LookTopReorder(3)]);
            },
        ),
        "Sphinx of Jwar Isle" => s(&["You may look at the top card of your library any time."], |_, _| {
            // Looking at the top card is information only: no rules effect (as Glarb).
        }),
        "Crystal Ball" => s(&["{1}, {T}: Scry 2."], |d, _| {
            activated(d, "{1}", true, vec![], vec![Effect::Scry { n: 2 }]);
        }),
        "Seer's Lantern" => s(&["{T}: Add {C}.", "{2}, {T}: Scry 1."], |d, _| {
            d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
            activated(d, "{2}", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Sigiled Starfish" => s(&["{T}: Scry 1."], |d, _| {
            activated(d, "", true, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Akroma's Vengeance" => s(&["Destroy all artifacts, creatures, and enchantments.", "Cycling {3}"], |d, _| {
            let all = Effect::DestroyAllMatching {
                artifacts: true,
                enchantments: true,
                creature_mv: (0, u8::MAX),
            };
            spell(d, vec![], vec![all]);
            cycling(d, "{3}");
        }),
        "Esper Charm" => s(
            &[
                "Choose one —",
                "• Destroy target enchantment.",
                "• Draw two cards.",
                "• Target player discards two cards.",
            ],
            |d, _| {
                modes(
                    d,
                    vec![
                        Ability::new(vec![ENCHANTMENT], vec![Effect::Destroy(0)]),
                        Ability::new(vec![], vec![draw(2)]),
                        Ability::new(vec![Filter::PLAYER], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }]),
                    ],
                );
            },
        ),
        "Ninja of the Deep Hours" => s(
            &["Ninjutsu {1}{U}", "Whenever this creature deals combat damage to a player, you may draw a card."],
            |d, _| {
                ninjutsu(d, "{1}{U}");
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Night Incarnate" => s(
            &["When this creature leaves the battlefield, all creatures get -3/-3 until end of turn.", "Evoke {3}{B}"],
            |d, _| {
                let all = vec![
                    Effect::PumpAll { who: Who::You, power: -3, toughness: -3 },
                    Effect::PumpAll { who: Who::EachOpponent, power: -3, toughness: -3 },
                ];
                on(d, When::LeavesBattlefield, vec![], all);
                evoke(d, "{3}{B}");
            },
        ),
        "Enigma Sphinx" => s(
            &[
                "When this creature is put into your graveyard from the battlefield, put it into your library third from the top.",
                "Cascade",
            ],
            |d, _| {
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::SourceThirdFromTop]);
                on(d, When::CastThisSpell, vec![], vec![Effect::Cascade]);
            },
        ),
        "Banishing Stroke" => s(
            &["Put target artifact, creature, or enchantment on the bottom of its owner's library.", "Miracle {W}"],
            |d, _| {
                spell(d, vec![ART_ENCH], vec![Effect::ToLibrary(0, false)]);
                miracle(d, "{W}");
            },
        ),
        "High Priest of Penance" => s(
            &["Whenever this creature is dealt damage, you may destroy target nonland permanent."],
            |d, _| may(d, When::DealtDamage, vec![NONLAND_PERMANENT], vec![Effect::Destroy(0)]),
        ),
        _ => None,
    }
}

pub const PRE_SB_SCRIPTED: &[&str] = &[
    "Meandering River",
    "Submerged Boneyard",
    "Halimar Depths",
    "Sphinx of Jwar Isle",
    "Crystal Ball",
    "Seer's Lantern",
    "Sigiled Starfish",
    "Akroma's Vengeance",
    "Esper Charm",
    "Ninja of the Deep Hours",
    "Night Incarnate",
    "Enigma Sphinx",
    "Banishing Stroke",
    "High Priest of Penance",
];
