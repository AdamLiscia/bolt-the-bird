//! Cards push 4, core lane counters3: entering with counters others give, state triggers on counters
//! and "for each kind of counter" (bolt-core game/w4c_counters3.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_counters3.rs.

use super::*;
use bolt_core::{
    LpNEffect, T8Effect, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W4cCounters3Effect as Do,
    W4cCounters3When as State,
};

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

const fn c3(e: Do) -> Effect {
    Effect::LaneW4cCounters3(e)
}

/// Turns the hooks of game/w4c_counters3.rs on.
fn counters3(d: &mut CardDef) {
    d.lp_pb.w4c_counters3.on = true;
}

/// "Target permanent or player".
const PERMANENT_OR_PLAYER: Filter = Filter {
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Dark Depths" => s(
            &[
                "Dark Depths enters with ten ice counters on it.",
                "{3}: Remove an ice counter from Dark Depths.",
                "When Dark Depths has no ice counters on it, sacrifice it. If you do, create Marit Lage, a legendary 20/20 black Avatar creature token with flying and indestructible.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.enters_with = Some((Kinds::OWN, 10));
                let melt = Op::Remove { from: At::Source, kinds: Kinds::OWN, n: 1, up_to: false };
                activated(d, "{3}", false, vec![], vec![h(melt)]);
                let wake = Do::SacrificeSourceThenToken { def: t.grown("marit_lage") };
                on(d, When::W4cCounters3(State::HasNoOwnCounters), vec![], vec![c3(wake)]);
            },
        ),
        "Investigator's Journal" => s(
            &[
                "This artifact enters with a number of suspect counters on it equal to the greatest number of creatures a player controls.",
                "{2}, {T}, Remove a suspect counter from this artifact: Draw a card.",
                "{2}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w4c_counters3.enters_with_greatest_creatures = true;
                let n = activated(d, "{2}", true, vec![], vec![DRAW]);
                d.activated[n].w3c_h.remove = Some((Kinds::OWN, 1));
                let n = activated(d, "{2}", false, vec![], vec![DRAW]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Strong, the Brutish Thespian" => s(
            &[
                "Ward {2}",
                "Enrage — Whenever Strong is dealt damage, you get three rad counters and put three +1/+1 counters on Strong.",
                "You gain life rather than lose life from radiation.",
            ],
            |d, _| {
                counters3(d);
                d.ward = ManaCost::parse("{2}");
                d.lp_pb.w4c_counters3.radiation_heals = true;
                // Trigger 1 is the rad trigger, as Screeching Scorchbeast's.
                let rad = LpNEffect::GetRad { who: Who::You, each_player: false, n: 3, trigger: 1 };
                let grow = h(Op::Put { on: At::Source, kind: Kinds::PLUS, n: 3 });
                on(d, When::DealtDamage, vec![], vec![Effect::LaneLpN(rad), grow]);
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Bloatfly Swarm" => s(
            &[
                "This creature enters with five +1/+1 counters on it.",
                "If damage would be dealt to this creature while it has a +1/+1 counter on it, prevent that damage, remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1 counter removed this way.",
            ],
            |d, _| {
                counters3(d);
                d.enters_counters = Some((5, Condition::Always));
                d.lp_pb.w4c_counters3.damage_becomes_rad = true;
                // The rad trigger each player with rad counters gets (this card is its source).
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        "Curator Beastie" => s(
            &[
                "Colorless creatures you control enter with two additional +1/+1 counters on them.",
                "Whenever this creature enters or attacks, manifest dread.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters3.colorless_enter_plus = 2;
                on(d, When::Enters, vec![], vec![c3(Do::ManifestDread)]);
                on(d, When::Attacks, vec![], vec![c3(Do::ManifestDread)]);
            },
        ),
        "Dearly Departed" => s(
            &[
                "As long as this creature is in your graveyard, each Human creature you control enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                counters3(d);
                d.lp_pb.w4c_counters3.graveyard_enter_plus = Some("Human");
            },
        ),
        "Skyship Plunderer" => s(
            &[
                "Whenever this creature deals combat damage to a player, for each kind of counter on target permanent or player, give that permanent or player another counter of that kind.",
            ],
            |d, _| {
                let another = c3(Do::AnotherOfEachKind { slot: 0 });
                on(d, When::DealsCombatDamageToPlayer, vec![PERMANENT_OR_PLAYER], vec![another]);
            },
        ),
        "Exotic Pets" => s(
            &["Create two 1/1 blue Fish creature tokens with \"This token can't be blocked.\" Then for each kind of counter among creatures you control, put a counter of that kind on either of those tokens."],
            |d, t| {
                let def = t.grown("fish_1_1_blue_unblockable");
                spell(d, vec![], vec![c3(Do::TwoTokensShareKinds { def })]);
            },
        ),
        "Assemble the Entmoot" => s(
            &[
                "Creatures you control have reach.",
                "Sacrifice this enchantment: Create three tapped X/X green Treefolk creature tokens, where X is the amount of life you gained this turn. Put a reach counter on each of them.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatures, false, Keywords::REACH);
                let def = t.grown("treefolk_x_x_green");
                let trees = Do::ThreeTappedLifeGainedTokens { def, counter: Keywords::REACH };
                let n = activated(d, "", false, vec![], vec![c3(trees)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNTERS3_SCRIPTED: &[&str] = &[
    "Dark Depths",
    "Investigator's Journal",
    "Strong, the Brutish Thespian",
    "Bloatfly Swarm",
    "Curator Beastie",
    "Dearly Departed",
    "Skyship Plunderer",
    "Exotic Pets",
    "Assemble the Entmoot",
];
