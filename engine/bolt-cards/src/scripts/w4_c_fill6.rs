//! Cards push 4, core lane fill6: six deck cards on other lanes' pieces (bolt-core game/w4c_actcost.rs,
//! game/w4c_mana.rs, game/w3c_d.rs) and its own (game/w4c_fill6.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_fill6.rs.

use super::*;
use bolt_core::effect::{W3cBEffect, W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds};
use bolt_core::{
    W3cDAmount, W3cDCount, W4cActcostPart as Part, W4cActcostVerb as Verb, W4cActcostWhat as What,
    W4cFill6Effect, W4cManaCount, W4cManaEffect, W4cManaRider,
};

const fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// `activated`, with these objects in the cost.
fn costing(
    d: &mut CardDef,
    cost: &str,
    tap: bool,
    parts: &'static [Part],
    targets: Vec<Filter>,
    effects: Vec<Effect>,
) -> usize {
    let n = activated(d, cost, tap, targets, effects);
    d.activated[n].w4c_actcost.parts = parts;
    n
}

/// `N` different objects, each paid this way.
const fn part(n: u8, ways: &'static [(Verb, What)]) -> Part {
    Part { n, more: 0, ways }
}

/// "Untap N tapped creatures you control."
const UNTAP: &[(Verb, What)] = &[(Verb::Untap, What::CREATURE)];

#[rustfmt::skip]
pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Thopter Foundry" => s(
            &["{1}, Sacrifice a nontoken artifact: Create a 1/1 blue Thopter artifact creature token with flying. You gain 1 life."],
            |d, t| {
                const WHAT: What = What { nontoken: true, ..What::ARTIFACT };
                const PARTS: &[Part] = &[part(1, &[(Verb::Sacrifice, WHAT)])];
                let thopter = token(t.grown("thopter_1_1_blue_artifact_flying"));
                costing(d, "{1}", false, PARTS, vec![], vec![thopter, gain(1)]);
            },
        ),
        "Halo Fountain" => s(
            &[
                "{W}, {T}, Untap a tapped creature you control: Create a 1/1 green and white Citizen creature token.",
                "{W}{W}, {T}, Untap two tapped creatures you control: Draw a card.",
                "{W}{W}{W}{W}{W}, {T}, Untap fifteen tapped creatures you control: You win the game.",
            ],
            |d, t| {
                const ONE: &[Part] = &[part(1, UNTAP)];
                const TWO: &[Part] = &[part(2, UNTAP)];
                const FIFTEEN: &[Part] = &[part(15, UNTAP)];
                costing(d, "{W}", true, ONE, vec![], vec![token(t.citizen)]);
                costing(d, "{W}{W}", true, TWO, vec![], vec![draw(1)]);
                costing(d, "{W}{W}{W}{W}{W}", true, FIFTEEN, vec![], vec![Effect::WinTheGame]);
                for a in &mut d.activated {
                    a.w4c_fill6.mana_creatures_first = true;
                }
            },
        ),
        "Metalwork Colossus" => s(
            &[
                "This spell costs {X} less to cast, where X is the total mana value of noncreature artifacts you control.",
                "Sacrifice two artifacts: Return this card from your graveyard to your hand.",
            ],
            |d, _| {
                let x = W3cDCount::LaneW4cFill6ManaValueOfYourNoncreatureArtifacts;
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(x, 1));
                const PARTS: &[Part] = &[part(2, &[(Verb::Sacrifice, What::ARTIFACT)])];
                let n = costing(d, "", false, PARTS, vec![], vec![Effect::ReturnSelfToHand]);
                d.activated[n].from_graveyard = true;
            },
        ),
        "Glass-Cast Heart" => s(
            &[
                "Whenever one or more Vampires you control attack, create a Blood token.",
                "{B}, {T}, Pay 1 life: Create a 1/1 white and black Vampire creature token with lifelink.",
                "{B}{B}, {T}, Sacrifice this artifact and thirteen Blood tokens: Each opponent loses 13 life and you gain 13 life.",
            ],
            |d, t| {
                on(d, When::LpUYourSubtypeAttackCount("Vampire"), vec![], vec![token(t.blood)]);
                let vampire = token(t.grown("vampire_1_1_white_black_lifelink"));
                let n = activated(d, "{B}", true, vec![], vec![vampire]);
                d.activated[n].life = 1;
                const BLOOD: What = What { subtypes: &["Blood"], ..What::TOKEN };
                const PARTS: &[Part] = &[part(13, &[(Verb::Sacrifice, BLOOD)])];
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 13 }, gain(13)];
                let n = costing(d, "{B}{B}", true, PARTS, vec![], drain);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Moxite Refinery" => s(
            &[
                "{2}, {T}, Remove X counters from an artifact or creature you control: Choose one. Activate only as a sorcery.",
                "• Put X charge counters on target artifact.",
                "• Put X +1/+1 counters on target creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true; // its own counters
                const PUT: Effect = Effect::LaneW3cH(W3cHEffect::Put { on: W3cHFrom::Slot(0), kind: W3cHKinds::OWN, n: 1 });
                let charge = Effect::LaneW3cH(W3cHEffect::With { count: W3cHCount::X, e: &PUT });
                let plus = Effect::LaneW3cB(W3cBEffect::CountersX(0));
                // Its two modes, each with the cost (CR 602.2b: the mode is chosen as it's activated).
                for (target, effect) in [(ARTIFACT, charge), (CREATURE, plus)] {
                    let n = activated(d, "{2}", true, vec![target], vec![effect]);
                    d.activated[n].sorcery = true;
                    d.activated[n].w4c_fill6.remove_x = true;
                }
            },
        ),
        "Sunken Palace" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "{1}{U}, {T}, Exile seven cards from your graveyard: Add {U}. When you spend this mana to cast a spell or activate an ability, copy that spell or ability. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                const PARTS: &[Part] = &[part(7, &[(Verb::ExileFromGraveyard, What::ANY)])];
                let add = Effect::LaneW4cMana(W4cManaEffect::Add {
                    mana: ManaSource::of(&[Color::Blue]),
                    n: W4cManaCount::Fixed(1),
                    use_: None,
                    rider: Some(W4cManaRider::LaneW4cFill6Copy),
                });
                costing(d, "{1}{U}", true, PARTS, vec![], vec![add]);
                on(d, When::LpPbManaSpent, vec![], vec![Effect::LaneW4cFill6(W4cFill6Effect::CopySpent)]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_FILL6_SCRIPTED: &[&str] = &[
    "Glass-Cast Heart",
    "Halo Fountain",
    "Metalwork Colossus",
    "Moxite Refinery",
    "Sunken Palace",
    "Thopter Foundry",
];
