//! Cards push 5, lane TK: the last grown token slots and the cards they unlock, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_tk.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The Drone's "can block only creatures with flying" is core lane small's `block_only_fliers`;
        // warp as Exalted Sunborn's.
        "Pinnacle Emissary" => s(
            &[
                "Whenever you cast an artifact spell, create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\"",
                "Warp {U/R}",
            ],
            |d, t| {
                let def = t.grown("drone_1_1_artifact_flying_blocks_fliers");
                on(d, When::YouCastArtifact, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                d.warp = ManaCost::parse("{U/R}");
            },
        ),
        // The second spell as Brimstone Roundup's flurry.
        "Station Monitor" => s(
            &["Whenever you cast your second spell each turn, create a 1/1 colorless Drone artifact creature token with flying and \"This token can block only creatures with flying.\""],
            |d, t| {
                let def = t.grown("drone_1_1_artifact_flying_blocks_fliers");
                flurry(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
            },
        ),
        // Spree as Return the Favor's: a mode for each combination, with its total extra cost.
        "Phantom Interference" => s(
            &[
                "Spree",
                "+ {3} \u{2014} Create a 2/2 white Spirit creature token with flying.",
                "+ {1} \u{2014} Counter target spell unless its controller pays {2}.",
            ],
            |d, t| {
                let spirit = Effect::CreateToken { who: Who::You, def: t.grown("spirit_2_2_white_flying"), n: 1 };
                let counter = Effect::CounterUnlessPays(0, 2, 2);
                d.modes = vec![
                    Ability::new(vec![], vec![spirit]),
                    Ability::new(vec![SPELL], vec![counter]),
                    Ability::new(vec![SPELL], vec![spirit, counter]),
                ];
                d.mode_costs = ["{3}", "{1}", "{4}"].map(|c| ManaCost::parse(c).expect("cost")).to_vec();
            },
        ),
        // Target opponent as Hunted Lammasu's; "can't be blocked by Oxen" as Stromkirk Noble's Humans.
        "Ox Drover" => s(
            &[
                "This creature can't be blocked by Oxen.",
                "Whenever this creature enters or attacks, target opponent creates a 2/4 white Ox creature token and you draw a card.",
            ],
            |d, t| {
                d.not_blocked_by = Some("Ox");
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                let ox = t.grown("ox_2_4_white");
                for when in [When::Enters, When::Attacks] {
                    let effects = vec![Effect::CreateToken { who: Who::TargetPlayer(0), def: ox, n: 1 }, draw(1)];
                    on(d, when, vec![opp], effects);
                }
            },
        ),
        // Charge counters as Tumble Magnet's; "its controller" as Pongify's and Beast Within's.
        "Transmogrifying Wand" => s(
            &[
                "This artifact enters with three charge counters on it.",
                "{1}, {T}, Remove a charge counter from this artifact: Destroy target creature. Its controller creates a 2/4 white Ox creature token. Activate only as a sorcery.",
            ],
            |d, t| {
                d.zones.enters_with_kind_counters = 3;
                let ox = Effect::CreateToken { who: Who::ControllerOf(0), def: t.grown("ox_2_4_white"), n: 1 };
                let n = activated(d, "{1}", true, vec![CREATURE], vec![Effect::Destroy(0), ox]);
                d.activated[n].remove_kind_counters = 1;
                d.activated[n].sorcery = true;
            },
        ),
        // The chapters as Befriending the Moths'; chapter II as Tersa Lightshatter's ("up to two"
        // includes none, so it's the "may"); the back's copy as Tempestra's (haste for as long as the
        // token lasts). A copy made during an end step lasts until the next turn's end step (the
        // engine sacrifices these once, as the end step begins), which is the rule.
        "Fable of the Mirror-Breaker // Reflection of Kiki-Jiki" => s(
            &[
                "I \u{2014} Create a 2/2 red Goblin Shaman creature token with \"Whenever this token attacks, create a Treasure token.\"",
                "II \u{2014} You may discard up to two cards. If you do, draw that many cards.",
                "III \u{2014} Exile this Saga, then return it to the battlefield transformed under your control.",
                "Back: {1}, {T}: Create a token that's a copy of another target nonlegendary creature you control, except it has haste. Sacrifice it at the beginning of the next end step.",
            ],
            |d, t| {
                let goblin = Effect::CreateToken { who: Who::You, def: t.grown("goblin_shaman_2_2_red_treasure"), n: 1 };
                chapter(d, 1, Ability::new(vec![], vec![goblin]));
                chapter(d, 2, Ability::new(vec![], vec![Effect::DiscardUpToThenDrawThatMany(2)]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::ExileSelfReturn { transformed: true }]));
                let b = d.back.as_mut().expect("Reflection of Kiki-Jiki");
                let another = Filter { nonlegendary: true, other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false },
                    Effect::LaneS15(bolt_core::S15Effect::GrantCreatedPermanently(Keywords::HASTE)),
                    Effect::SacrificeCreatedAtEnd,
                ];
                activated(b, "{1}", true, vec![another], effects);
            },
        ),
        _ => None,
    }
}

pub const W5_TK_SCRIPTED: &[&str] = &[
    "Pinnacle Emissary",
    "Station Monitor",
    "Phantom Interference",
    "Ox Drover",
    "Transmogrifying Wand",
    "Fable of the Mirror-Breaker // Reflection of Kiki-Jiki",
];
