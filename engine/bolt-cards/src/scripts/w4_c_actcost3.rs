//! Cards push 4, core lane actcost3: precon cards with this lane's costs (bolt-core
//! game/w4c_actcost.rs, w4c_actcost2.rs and w4c_actcost3.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_actcost3.rs.

use super::*;
use bolt_core::effect::{W3cObjs, W3cRider, W3cTokens};
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};
use bolt_core::{
    w4c_actcost2_x, W4cActcost2X, W4cActcostEffect as Op, W4cActcostPart as Part, W4cActcostPrice as Price,
    W4cActcostThen as Then, W4cActcostVerb as Verb, W4cActcostWhat as What,
};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cActcost(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

const fn make(def: usize) -> Effect {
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

/// The cost's X is how many of its objects are paid.
const OBJECTS: Option<W4cActcost2X> = Some(W4cActcost2X {
    least: 0,
    objects: true,
});

/// "Except it's an artifact in addition to its other types."
fn artifact_too(d: &mut CardDef) {
    d.types.artifact = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Gix, Yawgmoth Praetor" => s(
            &[
                "Whenever a creature deals combat damage to one of your opponents, its controller may pay 1 life. If they do, they draw a card.",
                "{4}{B}{B}{B}, Discard X cards: Exile the top X cards of target opponent's library. You may play lands and cast spells from among cards exiled this way without paying their mana costs.",
            ],
            |d, _| {
                let pay = |yours| vec![op(Op::ControllerMayPayLifeToDraw { yours })];
                on(d, When::YourCreatureDealsCombatDamageToPlayer, vec![], pay(true));
                // More than two players: someone else's creature hitting one of your opponents.
                on(d, When::MpPbOtherCreatureHitsYourOpponent, vec![], pay(false));
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::Discard, What::ANY)]);
                let play = op(Op::ExileTopXPlayFree { slot: 0 });
                let n = costing(d, "{4}{B}{B}{B}", false, PARTS, vec![OPPONENT], vec![play]);
                d.activated[n].w4c_actcost2.x = OBJECTS;
            },
        ),
        "Tawnos, Solemn Survivor" => s(
            &[
                "{2}, {T}: Create a token that's a copy of up to one target artifact token you control. Mill two cards.",
                "{1}{W}{U}{B}, {T}, Sacrifice two artifact tokens, Exile an artifact or creature card from your graveyard: Create a token that's a copy of the exiled card, except it's an artifact in addition to its other types. Activate only as a sorcery.",
            ],
            |d, _| {
                let token = Filter { tokens_only: true, ..ARTIFACT }.controlled_by(Controller::You);
                let copy = W3cTokens::of(W3cObjs::Slot(0)).effect();
                let mill = Effect::Mill { who: Who::You, n: 2 };
                let n = activated(d, "{2}", true, vec![token], vec![copy, mill]);
                d.activated[n].ability.min_targets = Some(0);
                const TOKEN: What = What { token: true, ..What::ARTIFACT };
                const CARD: What = What { artifact: true, ..What::CREATURE };
                const PARTS: &[Part] = &[
                    Part { n: 2, more: 0, ways: &[(Verb::Sacrifice, TOKEN)] },
                    Part { n: 1, more: 0, ways: &[(Verb::ExileFromGraveyard, CARD)] },
                ];
                let copy =
                    W3cTokens { rider: Some(W3cRider(artifact_too)), ..W3cTokens::of(W3cObjs::Extra) };
                let n = costing(d, "{1}{W}{U}{B}", true, PARTS, vec![], vec![copy.effect()]);
                d.activated[n].w4c_actcost2.last_paid_in_extra = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Belisarius Cawl" => s(
            &[
                "Ultima Founding \u{2014} {T}, Tap two untapped artifacts you control: Create a 2/2 white Astartes Warrior creature token with vigilance.",
                "Master of Machines \u{2014} {T}, Tap X untapped creatures you control: Look at the top X cards of your library. You may reveal an artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
            ],
            |d, t| {
                const TWO: &[Part] = &[Part { n: 2, more: 0, ways: &[(Verb::Tap, What::ARTIFACT)] }];
                let warrior = t.grown("astartes_warrior_2_2_white_vigilance");
                costing(d, "", true, TWO, vec![], vec![make(warrior)]);
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::Tap, What::CREATURE)]);
                let look = op(Op::LookAtTopX(Pick::LpGuArtifact));
                let n = costing(d, "", true, PARTS, vec![], vec![look]);
                d.activated[n].w4c_actcost2.x = OBJECTS;
            },
        ),
        "Necron Overlord" => s(
            &["Relentless March \u{2014} {X}, {T}, Tap X untapped artifacts you control: Target opponent loses X life."],
            |d, _| {
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::Tap, What::ARTIFACT)]);
                let drain = run(N::X, Do::LoseLife(W::Slot(0)));
                let n = costing(d, "{X}", true, PARTS, vec![OPPONENT], vec![drain]);
                d.activated[n].w4c_actcost2.x = OBJECTS;
            },
        ),
        "Gluttonous Troll" => s(
            &[
                "When this creature enters, create a number of Food tokens equal to the number of opponents you have.",
                "{1}{G}, Sacrifice another nonland permanent: This creature gets +2/+2 until end of turn.",
            ],
            |d, t| {
                let food = run(N::OpponentCount, Do::Tokens { who: W::You, def: t.food });
                on(d, When::Enters, vec![], vec![food]);
                const OTHER: What = What { nonland: true, other: true, ..What::ANY };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, OTHER)] }];
                let grow = Effect::PumpSelf { power: 2, toughness: 2 };
                costing(d, "{1}{G}", false, PARTS, vec![], vec![grow]);
            },
        ),
        "Kitt Kanto, Mayhem Diva" => s(
            &[
                "When Kitt Kanto enters, create a 1/1 green and white Citizen creature token.",
                "At the beginning of combat on each player's turn, you may tap two untapped creatures you control. When you do, target creature that player controls gets +2/+2 and gains trample until end of turn. Goad that creature.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.citizen)]);
                const PRICE: Price = Price {
                    parts: &[Part { n: 2, more: 0, ways: &[(Verb::Tap, What::CREATURE)] }],
                    ..Price::FREE
                };
                let pay = op(Op::MayPay { price: &PRICE, then: Then::ReflexiveAboutActive(2), otherwise: &[] });
                on(d, When::BeginCombatEachTurn, vec![], vec![pay]);
                // Trigger 2: "when you do", about the player whose turn it is.
                let theirs = Filter { lppa_about_controls: true, ..CREATURE };
                let effects = vec![
                    Effect::Pump { slot: 0, power: 2, toughness: 2 },
                    Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE },
                    Effect::Goad(0),
                ];
                on(d, When::Never, vec![theirs], effects);
            },
        ),
        _ => None,
    }
}

pub const W4_C_ACTCOST3_SCRIPTED: &[&str] = &[
    "Belisarius Cawl",
    "Gix, Yawgmoth Praetor",
    "Gluttonous Troll",
    "Kitt Kanto, Mayhem Diva",
    "Necron Overlord",
    "Tawnos, Solemn Survivor",
];
