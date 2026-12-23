//! Cards push 3, lane L13: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l13.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Tiamat (pg_lp_u): a singleton deck's Auras all have different names.
        "Three Dreams" => s(
            &["Search your library for up to three Aura cards with different names, reveal them, put them into your hand, then shuffle."],
            |d, _| {
                let what = SearchFor::Subtype("Aura");
                spell(d, vec![], vec![Effect::Search { what, to: SearchTo::Hand, n: 3, kicked_n: None }]);
            },
        ),
        // As Birthing Pod, sacrificing another creature as Wight of the Reliquary.
        "Prime Speaker Vannifar" => s(
            &["{T}, Sacrifice another creature: Search your library for a creature card with mana value equal to 1 plus the sacrificed creature's mana value, put that card onto the battlefield, then shuffle. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::SearchCreatureBySacrificedMv { plus: 1, exact: true }]);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].victim_in_extra = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Aether Adept.
        "Mist Raven" => s(&["When this creature enters, return target creature to its owner's hand."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::Bounce(0)]);
        }),
        // "Put into your graveyard" as Nim Deathmantle's (a nontoken creature you control dying).
        "Field of Souls" => s(
            &["Whenever a nontoken creature is put into your graveyard from the battlefield, create a 1/1 white Spirit creature token with flying."],
            |d, t| {
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 1 }]);
            },
        ),
        // As Thornglint Bridge (indestructible is the keyword line).
        "Slagwoods Bridge" => s(&["This land enters tapped.", "{T}: Add {R} or {G}."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Red, Color::Green]));
        }),
        // As Titan's Grave.
        "Spectacle Summit" => s(&["This land enters tapped.", "{T}: Add {U} or {R}.", "{2}{U}{R}, {T}: Surveil 1."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::Blue, Color::Red]));
            activated(d, "{2}{U}{R}", true, vec![], vec![Effect::Surveil { n: 1 }]);
        }),
        "Ancestors' Aid" => s(
            &["Target creature gets +2/+0 and gains first strike until end of turn.", "Create a Treasure token."],
            |d, t| {
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 0 },
                    Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE },
                    Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 },
                ];
                spell(d, vec![CREATURE], effects);
            },
        ),
        // As Captain N'ghathrod's per-creature trigger (Zeriam is a Griffin too).
        "Zeriam, Golden Wind" => s(
            &["Whenever a Griffin you control deals combat damage to a player, create a 2/2 white Griffin creature token with flying."],
            |d, t| {
                let griffin = Effect::CreateToken { who: Who::You, def: t.griffin_flying, n: 1 };
                on(d, When::LpPYourSubtypeDealsCombatDamageToPlayer("Griffin"), vec![], vec![griffin]);
            },
        ),
        // Fuse as Wear // Tear: Flying Kick is the omen half, both halves the kicked spell
        // (Double Jump's half first). Kick's two targets can't overlap (yours, an opponent's).
        "Double Jump // Flying Kick" => s(
            &[
                "Put a flying counter on target creature you control. Until end of turn, it has base power and toughness 5/5.",
                "Fuse",
                "Split: Target creature you control deals damage equal to its power to target creature an opponent controls.",
                "Split: Fuse",
            ],
            |d, _| {
                let jump = |slot| [Effect::KeywordCounter { slot, keywords: Keywords::FLYING }, Effect::BasePtEot { slot, power: 5, toughness: 5 }];
                spell(d, vec![YOUR_CREATURE], jump(0).to_vec());
                omen(d, Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::Bite { from: 0, to: 1 }]));
                d.lp_pc.fuse = true;
                d.kicker = ManaCost::parse("{1}{R}");
                let mut both = jump(0).to_vec();
                both.push(Effect::Bite { from: 1, to: 2 });
                // Two "target" words: `other` (a no-op for a spell) keeps `Game::same_word_slots` from
                // joining slots 0 and 1, so both may name the same creature, as Mystic Confluence.
                let kicker = Filter { other: true, ..YOUR_CREATURE };
                d.kicked_spell = Some(Ability::new(vec![YOUR_CREATURE, kicker, OPP_CREATURE], both));
            },
        ),
        _ => None,
    }
}

pub const W3_L13_SCRIPTED: &[&str] = &[
    "Three Dreams",
    "Prime Speaker Vannifar",
    "Mist Raven",
    "Field of Souls",
    "Slagwoods Bridge",
    "Spectacle Summit",
    "Ancestors' Aid",
    "Zeriam, Golden Wind",
    "Double Jump // Flying Kick",
];
