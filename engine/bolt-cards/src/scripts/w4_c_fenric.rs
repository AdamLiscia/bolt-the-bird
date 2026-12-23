//! Push 4 core piece fenric: The Curse of Fenric (bolt-core/src/game/w4c_fenric.rs, whose tests play
//! all three chapters at four seats). Card text: assets/CMD_oracle_ext.json.

use super::*;

// The Curse of Fenric: ready once merged: lane tokens (core-w4-tokens has its token,
// "mutant_3_3_green_deathtouch"). Then `script` is this, and the name goes in the list below:
//
// pub fn script(name: &str) -> Option<Script> {
//     use bolt_core::game::w4c_fenric::W4cFenricEffect as Op;
//     let s = |lines, build| Some(Script { lines, build });
//     match name {
//         "The Curse of Fenric" => s(
//             &[
//                 "I \u{2014} For each player, destroy up to one target creature that player controls. For each creature destroyed this way, its controller creates a 3/3 green Mutant creature token with deathtouch.",
//                 "II \u{2014} Target nontoken creature becomes a 6/6 legendary Horror creature named Fenric and loses all abilities.",
//                 "III \u{2014} Target Mutant fights another target creature named Fenric.",
//             ],
//             |d, t| {
//                 let token = t.grown("mutant_3_3_green_deathtouch");
//                 let each = per_player(CREATURE, bolt_core::LpPdSlot::EachUpTo);
//                 chapter(d, 1, up_to(each, vec![Effect::LaneW4cFenric(Op::DestroyForTokens { token })]));
//                 let nontoken = Filter { nontoken: true, ..CREATURE };
//                 let fenric = Effect::LaneW4cFenric(Op::BecomeFenric { slot: 0 });
//                 chapter(d, 2, Ability::new(vec![nontoken], vec![fenric]));
//                 // The two of a pair (`Filter::lp_pd_pair`): the second isn't the first.
//                 let mutant = Filter { subtype: Some("Mutant"), lp_pd_pair: 0x12, ..CREATURE };
//                 let named = Filter { w3cc: bolt_core::effect::W3cOnly::W4cFenric, lp_pd_pair: 0x02, ..CREATURE };
//                 chapter(d, 3, Ability::new(vec![mutant, named], vec![Effect::FightBetween { a: 0, b: 1 }]));
//             },
//         ),
//         _ => None,
//     }
// }
//
// Its test, for tests/w4_c_fenric.rs, with the helpers of tests/w3_c_d.rs:
//
// #[test]
// fn the_curse_of_fenric_plays_its_three_chapters() {
//     supported("The Curse of Fenric");
//     let mut g = game_n(4);
//     let bears = put(&mut g, 2, "Grizzly Bears");
//     let elves = put(&mut g, 3, "Llanowar Elves");
//     let c = hand(&mut g, 0, "The Curse of Fenric");
//     let kill = Action::Target(obj(bears));
//     cast_with(&mut g, c, |g| if can(g, kill) { kill } else { no_or_first(g) });
//     assert_eq!(g.obj(bears).zone, Zone::Graveyard);
//     let mutant = tokens(&g, 2, "Mutant")[0];
//     assert!(g.keywords(mutant).has(Keywords::DEATHTOUCH) && g.power(mutant) == 3);
//     turn_of(&mut g, 0);
//     assert_eq!((g.name_of(elves), g.power(elves)), ("Fenric", 6));
//     turn_of(&mut g, 0);
//     assert_eq!(g.obj(elves).zone, Zone::Graveyard);
//     assert_eq!(g.obj(c).zone, Zone::Graveyard);
//     assert!(tokens(&g, 2, "Mutant").is_empty());
// }
pub fn script(_name: &str) -> Option<Script> {
    None
}

pub const W4_C_FENRIC_SCRIPTED: &[&str] = &[];
