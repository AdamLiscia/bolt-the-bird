//! Push 4 core, lane enters, second part: more cards whose trigger tests the permanent that enters
//! (game/w4c_enters.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_enters2.rs.

use super::*;
use bolt_core::{G9Effect, LpPbEffect, W3cEEffect, W3cEMana, W3cEN, W3cEPlay, W3cEUntil, W3cEWho};
use bolt_core::{W4cEntersEffect, W4cEntersFrom, W4cEntersSelf, W4cEntersTest, W4cEntersWhose};

const ANOTHER: W4cEntersTest = W4cEntersTest::ANOTHER;

static RESTLESS_DEAD: W4cEntersTest = W4cEntersTest {
    whose: W4cEntersWhose::EnchantedPlayer,
    land: true,
    ..ANOTHER
};
static SPYDER: W4cEntersTest = W4cEntersTest {
    nontoken: true,
    artifact_creature_or_vehicle: true,
    ..ANOTHER
};
/// "When this creature enters from a graveyard": this creature alone.
static SELF_FROM_GRAVEYARD: W4cEntersTest = W4cEntersTest {
    this: W4cEntersSelf::Only,
    from: W4cEntersFrom::AnyGraveyard,
    ..ANOTHER
};
static SYNTHESIZER: W4cEntersTest = W4cEntersTest {
    artifact: true,
    mana_value_at_least: Some(3),
    ..ANOTHER
};
static SWAMP: W4cEntersTest = W4cEntersTest {
    subtypes: &["Swamp"],
    ..ANOTHER
};
static PICARD: W4cEntersTest = W4cEntersTest {
    historic: true,
    mana_value_at_least: Some(3),
    ..ANOTHER
};

/// "Whenever a nonland permanent an opponent owns enters under your control": the source itself too, if
/// an opponent owns it.
static BRAINSTEALER: W4cEntersTest = W4cEntersTest {
    this: W4cEntersSelf::IfItFits,
    nonland: true,
    opponent_owns: true,
    ..ANOTHER
};

const NONLAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    nonland_permanents: true,
    ..Filter::ANY
};
const SPACECRAFT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    subtype: Some("Spacecraft"),
    ..Filter::ANY
};

/// "Up to ..." triggered ability.
fn on_up_to(d: &mut CardDef, when: When, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when,
        ability: up_to(targets, effects),
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The token is Jadar's.
        "Curse of the Restless Dead" => s(
            &[
                "Enchant player",
                "Whenever a land enchanted player controls enters, you create a 2/2 black Zombie creature token with decayed.",
            ],
            |d, t| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie_decayed, n: 1 };
                on(d, When::W4cEnters(&RESTLESS_DEAD), vec![], vec![zombie]);
            },
        ),
        "Canoptek Spyder" => s(
            &["Fabricator Claw Array \u{2014} Whenever another nontoken artifact creature or Vehicle you control enters, draw a card."],
            |d, _| on(d, When::W4cEnters(&SPYDER), vec![], vec![draw(1)]),
        ),
        // Unearth as Priest of Fell Rites'.
        "Canoptek Tomb Sentinel" => s(
            &[
                "Exile Cannon \u{2014} When this creature enters from a graveyard, exile up to one target nonland permanent.",
                "Unearth {7}",
            ],
            |d, _| {
                on_up_to(d, When::W4cEnters(&SELF_FROM_GRAVEYARD), vec![NONLAND], vec![Effect::Exile(0)]);
                let n = activated(d, "{7}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        // The token is Urza's Saga's.
        "Simulacrum Synthesizer" => s(
            &[
                "When this artifact enters, scry 2.",
                "Whenever another artifact you control with mana value 3 or greater enters, create a 0/0 colorless Construct artifact creature token with \"This token gets +1/+1 for each artifact you control.\"",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Scry { n: 2 }]);
                let construct = Effect::CreateToken { who: Who::You, def: t.saga_construct, n: 1 };
                on(d, When::W4cEnters(&SYNTHESIZER), vec![], vec![construct]);
            },
        ),
        "Dread Presence" => s(
            &[
                "Whenever a Swamp you control enters, choose one \u{2014}",
                "\u{2022} You draw a card and you lose 1 life.",
                "\u{2022} This creature deals 2 damage to any target and you gain 2 life.",
            ],
            |d, _| {
                let card = vec![draw(1), Effect::LoseLife { who: Who::You, n: 1 }];
                let hit = vec![damage(2, Recipient::Target(0)), Effect::GainLife { who: Who::You, n: 2 }];
                let modes = vec![Ability::new(vec![], card), Ability::new(vec![Filter::ANY], hit)];
                on_modal(d, When::W4cEnters(&SWAMP), None, modes);
            },
        ),
        // The charge counters are Warp Core's.
        "Jean-Luc Picard, Luminary" => s(
            &[
                "Whenever another historic permanent you control with mana value 3 or greater enters, draw a card.",
                "Seek out \u{2014} Whenever you draw your second card each turn, put a +1/+1 counter on up to one other target creature and two charge counters on up to one target Spacecraft.",
            ],
            |d, _| {
                on(d, When::W4cEnters(&PICARD), vec![], vec![draw(1)]);
                let other = Filter { other: true, ..CREATURE };
                let effects = vec![
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::LaneLpPb(LpPbEffect::G9(G9Effect::KindCountersOn(1, 2))),
                ];
                on_up_to(d, When::YouDrawSecond, vec![other, SPACECRAFT], effects);
            },
        ),
        // Flying is a keyword of its card row; unearth as Canoptek Tomb Sentinel's.
        "Triarch Praetorian" => s(
            &[
                "Dynastic Codes \u{2014} When this creature enters from a graveyard, you draw two cards and you lose 2 life.",
                "Unearth {4}{B}",
            ],
            |d, _| {
                let effects = vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }];
                on(d, When::W4cEnters(&SELF_FROM_GRAVEYARD), vec![], effects);
                let n = activated(d, "{4}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Brainstealer Dragon" => s(
            &[
                "At the beginning of your end step, exile the top card of each opponent's library. You may play those cards for as long as they remain exiled. If you cast a spell this way, you may spend mana as though it were mana of any color to cast it.",
                "Whenever a nonland permanent an opponent owns enters the battlefield under your control, they lose life equal to its mana value.",
            ],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::EachOpponent),
                    n: W3cEN::Fixed(1),
                    play: Some(W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::AnyColor)),
                    link: false,
                    face_down: false,
                });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![exile]);
                let that = Filter { triggering: true, ..Filter::ANY }; // the permanent, not a target
                let lose = Effect::LaneW4cEnters(W4cEntersEffect::OwnerLosesManaValue);
                on(d, When::W4cEnters(&BRAINSTEALER), vec![that], vec![lose]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_ENTERS2_SCRIPTED: &[&str] = &[
    "Curse of the Restless Dead",
    "Canoptek Spyder",
    "Canoptek Tomb Sentinel",
    "Simulacrum Synthesizer",
    "Dread Presence",
    "Jean-Luc Picard, Luminary",
    "Triarch Praetorian",
    "Brainstealer Dragon",
];
