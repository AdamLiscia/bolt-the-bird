//! Cards push 4, lane U8: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u8.rs.
#![allow(unused_imports)]

use super::*;

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// "Zombies you control": any permanent with the subtype.
const YOUR_ZOMBIE: Filter = Filter {
    subtype: Some("Zombie"),
    artifacts: true,
    enchantments: true,
    lands: true,
    planeswalkers: true,
    ..YOUR_CREATURE
};

/// "Tap N untapped [filter] you control: ...", the source included, each one named by the player (as
/// Collation Trimatrix).
fn tap_named(d: &mut CardDef, what: Filter, count: u8, targets: Vec<Filter>, effects: Vec<Effect>) {
    let n = activated(d, "", false, targets, effects);
    d.activated[n].tap_named_permanent = Some(what);
    d.activated[n].tap_named_count = count;
    d.activated[n].tap_named_includes_source = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Cryptbreaker" => s(
            &[
                "{1}{B}, {T}, Discard a card: Create a 2/2 black Zombie creature token.",
                "Tap three untapped Zombies you control: You draw a card and lose 1 life.",
            ],
            |d, t| {
                let n = activated(d, "{1}{B}", true, vec![], vec![token(t.zombie, 1)]);
                d.activated[n].discard_any_card = true;
                tap_named(d, YOUR_ZOMBIE, 3, vec![], vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }]);
            },
        ),
        "Nullmage Shepherd" => s(
            &["Tap four untapped creatures you control: Destroy target artifact or enchantment."],
            |d, _| tap_named(d, YOUR_CREATURE, 4, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]),
        ),
        // As Taste of Death.
        "Necrotic Hex" => s(
            &["Each player sacrifices six creatures of their choice. You create six tapped 2/2 black Zombie creature tokens."],
            |d, t| {
                let mut effects = [Who::ActivePlayer, Who::NonActivePlayers].map(|who| Effect::SacrificeCreatures { who, n: 6 }).to_vec();
                effects.push(Effect::CreateTokensTapped { def: t.zombie, n: 6 });
                spell(d, vec![], effects);
            },
        ),
        "Determined Iteration" => s(
            &["At the beginning of combat on your turn, populate. The token created this way gains haste. Sacrifice it at the beginning of the next end step."],
            |d, t| {
                let effects = vec![
                    // Populating with no creature token creates nothing, and leaves the engine's "tokens just
                    // created" list as it was: making zero tokens empties it first, so no older token is
                    // given haste and sacrificed.
                    token(t.zombie, 0),
                    Effect::Populate,
                    Effect::GrantCreated(Keywords::HASTE),
                    Effect::SacrificeCreatedAtEnd,
                ];
                on(d, When::BeginCombatYourTurn, vec![], effects);
            },
        ),
        _ => None,
    }
}

pub const W4_U8_SCRIPTED: &[&str] = &[
    "Cryptbreaker",
    "Nullmage Shepherd",
    "Necrotic Hex",
    "Determined Iteration",
];
