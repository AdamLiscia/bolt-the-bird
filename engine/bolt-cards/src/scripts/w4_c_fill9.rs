//! Cards push 4, core lane fill9: "a counter of that kind" (bolt-core game/w4c_fill9.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill9.rs.

use super::*;
use bolt_core::{
    W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W4cFill9Effect as Do, W4C_COUNTERS2_BRIBERY,
};

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

const fn f9(e: Do) -> Effect {
    Effect::LaneW4cFill9(e)
}

/// Turns the hooks of game/w4c_fill9.rs on, and those of the named kinds (game/w4c_counters2.rs).
fn fill9(d: &mut CardDef) {
    d.lp_pb.w4c_fill9.on = true;
    d.lp_pb.w4c_counters2.on = true;
}

/// "Target permanent you control".
const YOUR_PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Gwafa Hazid, Profiteer" => s(
            &[
                "{W}{U}, {T}: Put a bribery counter on target creature you don't control. Its controller draws a card.",
                "Creatures with bribery counters on them can't attack or block.",
            ],
            |d, _| {
                fill9(d);
                let bribe = Op::Put { on: At::Slot(0), kind: Kinds::One(W4C_COUNTERS2_BRIBERY), n: 1 };
                let draws = Effect::Draw { who: Who::ControllerOf(0), n: 1 };
                activated(d, "{W}{U}", true, vec![OPP_CREATURE], vec![Effect::LaneW3cH(bribe), draws]);
                d.lp_pb.w4c_fill9.bribed_stay_home = true;
            },
        ),
        "Aven Courier" => s(
            &[
                "Flying",
                "Whenever this creature attacks, choose a counter on a permanent you control. Put a counter of that kind on target permanent you control if it doesn't have a counter of that kind on it.",
            ],
            |d, _| {
                fill9(d);
                on(d, When::Attacks, vec![YOUR_PERMANENT], vec![f9(Do::CopyOnto { slot: 0 })]);
            },
        ),
        "Bribe Taker" => s(
            &[
                "Trample",
                "When this creature enters, for each kind of counter on permanents you control, you may put your choice of a +1/+1 counter or a counter of that kind on this creature.",
            ],
            |d, _| {
                fill9(d);
                on(d, When::Enters, vec![], vec![f9(Do::PlusOrThatKindForEach)]);
            },
        ),
        "Contractual Safeguard" => s(
            &[
                "Addendum — If you cast this spell during your main phase, put a shield counter on a creature you control.",
                "Choose a kind of counter on a creature you control. Put a counter of that kind on each other creature you control.",
            ],
            |d, _| {
                fill9(d);
                let shield = f9(Do::AddendumPutOnYourCreature(Kinds::SHIELD));
                spell(d, vec![], vec![shield, f9(Do::SpreadToOthers)]);
            },
        ),
        "Agent's Toolkit" => s(
            &[
                "This artifact enters with a +1/+1 counter, a flying counter, a deathtouch counter, and a shield counter on it.",
                "Whenever a creature you control enters, you may move a counter from this artifact onto that creature.",
                "{2}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                fill9(d);
                const EACH: &[Kinds] = &[
                    Kinds::PLUS,
                    Kinds::Keyword(Keywords::FLYING),
                    Kinds::Keyword(Keywords::DEATHTOUCH),
                    Kinds::SHIELD,
                ];
                d.lp_pb.w4c_fill9.enters_with_each = EACH;
                // Moving a counter onto itself would do nothing, so "another" creature is enough.
                let it = Filter { triggering: true, ..CREATURE };
                let give = f9(Do::MayMoveOneOnto { slot: 0 });
                on(d, When::AnotherCreatureYouControlEnters, vec![it], vec![give]);
                let n = activated(d, "{2}", false, vec![], vec![DRAW]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL9_SCRIPTED: &[&str] = &[
    "Gwafa Hazid, Profiteer",
    "Aven Courier",
    "Bribe Taker",
    "Contractual Safeguard",
    "Agent's Toolkit",
];
