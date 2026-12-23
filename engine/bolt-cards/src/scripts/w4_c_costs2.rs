//! Push 4 core piece costs2: costs, colors spent and casting (bolt-core/src/game/w4c_costs2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_costs2.rs.

use super::*;
use bolt_core::game::w4c_costs2::{W4cCosts2Card as Card, W4cCosts2Effect as Op};
use bolt_core::{W3cDAmount, W3cDCond, W3cDCount, W3cDSpellCost, W3cDSpells, W3cDWhose};

const fn op(e: Op) -> Effect {
    Effect::LaneW4cCosts2(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // A land creature card sets off the first two.
        "Bone Miser" => s(
            &[
                "Whenever you discard a creature card, create a 2/2 black Zombie creature token.",
                "Whenever you discard a land card, add {B}{B}.",
                "Whenever you discard a noncreature, nonland card, draw a card.",
            ],
            |d, t| {
                let zombie = Effect::CreateToken { who: Who::You, def: t.zombie, n: 1 };
                let mana = Effect::AddMana { color: Color::Black, n: 2 };
                on(d, When::W4cCosts2YouDiscard(Card::Creature), vec![], vec![zombie]);
                on(d, When::W4cCosts2YouDiscard(Card::Land), vec![], vec![mana]);
                on(d, When::W4cCosts2YouDiscard(Card::NoncreatureNonland), vec![], vec![draw(1)]);
            },
        ),
        "Arcane Melee" => s(&["Instant and sorcery spells cost {2} less to cast."], |d, _| {
            let less = W3cDSpellCost::less(W3cDSpells::InstantOrSorcery, W3cDAmount::Flat(2));
            d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost { whose: W3cDWhose::Anyone, ..less });
        }),
        "Avatar of Fury" => s(
            &[
                "If an opponent controls seven or more lands, this spell costs {6} less to cast.",
                "{R}: This creature gets +1/+0 until end of turn.",
            ],
            |d, _| {
                let seven = W3cDCond::W4cCosts2OpponentControlsLands(7);
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::If(seven, 6));
                activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        "Monastery Siege" => s(
            &[
                "As this enchantment enters, choose Khans or Dragons.",
                "\u{2022} Khans \u{2014} At the beginning of your draw step, draw an additional card, then discard a card.",
                "\u{2022} Dragons \u{2014} Spells your opponents cast that target you or a permanent you control cost {2} more to cast.",
            ],
            |d, _| {
                d.enter_modes = true;
                let khans = Condition::Both(Box::new(Condition::ChosenMode(0)), Box::new(Condition::YourTurn));
                conditional(d, When::EachDrawStep, khans, vec![], vec![draw(1), discard(1)]);
                let theirs = W3cDSpells::W4cCosts2TargetsYouOrYoursInMode(1);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::opponents_more(theirs, W3cDAmount::Flat(2)));
            },
        ),
        "Myth Unbound" => s(
            &[
                "Your commander costs {1} less to cast for each time it's been cast from the command zone this game.",
                "Whenever your commander is put into the command zone from anywhere, draw a card.",
            ],
            |d, _| {
                d.zones.w4c_costs2.commander_less_per_cast = true;
                on(d, When::W4cCosts2YourCommanderToCommandZone, vec![], vec![draw(1)]);
            },
        ),
        "Seal of the Guildpact" => s(
            &[
                "As this artifact enters, choose two colors.",
                "Each spell you cast costs {1} less to cast for each of the chosen colors it is.",
            ],
            |d, _| {
                d.choose_color = true; // asked twice
                d.zones.w4c_costs2.two_colors_less = true;
            },
        ),
        "Firespout" => s(
            &["Firespout deals 3 damage to each creature without flying if {R} was spent to cast this spell and 3 damage to each creature with flying if {G} was spent to cast this spell."],
            |d, _| spell(d, vec![], vec![op(Op::Firespout)]),
        ),
        "Counterflux" => s(
            &[
                "This spell can't be countered.",
                "Counter target spell you don't control.",
                "Overload {1}{U}{U}{R}",
            ],
            |d, _| {
                d.uncounterable = true;
                spell(d, vec![SPELL.controlled_by(Controller::Opponent)], vec![Effect::Counter(0)]);
                d.alt_cost = Some((ManaCost::parse("{1}{U}{U}{R}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![], vec![op(Op::CounterEachSpellYouDontControl)]));
            },
        ),
        "Magus of the Vineyard" => s(
            &["At the beginning of each player's first main phase, that player adds {G}{G}."],
            |d, _| {
                let mana = op(Op::ActivePlayerAddsMana { color: Color::Green, n: 2 });
                on(d, When::W4cCosts2EachFirstMainPhase, vec![], vec![mana]);
            },
        ),
        "Taigam, Ojutai Master" => s(
            &[
                "Instant, sorcery, and Dragon spells you control can't be countered.",
                "Whenever you cast an instant or sorcery spell from your hand, if Taigam attacked this turn, that spell gains rebound.",
            ],
            |d, _| {
                d.zones.w4c_costs2.instants_sorceries_dragons_uncounterable = true;
                let when = When::W4cCosts2InstantOrSorceryFromHandAfterAttacking;
                on(d, when, vec![], vec![op(Op::ThatSpellGainsRebound)]);
            },
        ),
        "Divergent Transformations" => s(
            &[
                "Undaunted",
                "Exile two target creatures. For each of those creatures, its controller reveals cards from the top of their library until they reveal a creature card, puts that card onto the battlefield, then shuffles the rest into their library.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::Opponents, 1));
                spell(d, vec![CREATURE; 2], vec![op(Op::ExileTargetsForNextCreatures)]);
            },
        ),
        // Ready once merged: lane actcost2 (`W4cActcostWhat::nontoken`, `paid_in_extra`).
        // "Korozda Guildmage" => s(
        //     &[
        //         "{1}{B}{G}: Target creature gets +1/+1 and gains intimidate until end of turn.",
        //         "{2}{B}{G}, Sacrifice a nontoken creature: Create X 1/1 green Saproling creature tokens, where X is the sacrificed creature's toughness.",
        //     ],
        //     |d, t| {
        //         let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
        //         let intimidate = Effect::Grant { slot: 0, keywords: Keywords::INTIMIDATE };
        //         activated(d, "{1}{B}{G}", false, vec![CREATURE], vec![pump, intimidate]);
        //         const NONTOKEN: What = What { nontoken: true, ..What::CREATURE };
        //         const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, NONTOKEN)] }];
        //         let saprolings = run(N::Extra(Stat::Toughness), Do::Tokens { who: W::You, def: t.saproling });
        //         let n = costing(d, "{2}{B}{G}", false, PARTS, vec![], vec![saprolings]);
        //         d.activated[n].w4c_actcost2.paid_in_extra = true;
        //     },
        // ),
        // Ready once merged: lane actcost2 (`w4c_actcost2_x`, `W4cActcost2X`).
        // "Taigam, Sidisi's Hand" => s(
        //     &[
        //         "Skip your draw step.",
        //         "At the beginning of your upkeep, look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard.",
        //         "{B}, {T}, Exile X cards from your graveyard: Target creature gets -X/-X until end of turn.",
        //     ],
        //     |d, _| {
        //         d.skip_draw_step = true;
        //         let rest_to = LookRest::GraveyardTakeOne;
        //         let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to };
        //         on(d, When::Upkeep { your_turn_only: true }, vec![], vec![look]);
        //         const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::ExileFromGraveyard, What::ANY)]);
        //         let n = costing(d, "{B}", true, PARTS, vec![CREATURE], vec![Effect::PumpMinusXMinusX(0)]);
        //         d.activated[n].w4c_actcost2.x = OBJECTS;
        //     },
        // ),
        // Ready once merged: lane addcost (`strive`), and once it has a row in the CMD pool.
        // "Fireball" => s(
        //     &[
        //         "This spell costs {1} more to cast for each target beyond the first.",
        //         "Fireball deals X damage divided evenly, rounded down, among any number of targets.",
        //     ],
        //     |d, _| {
        //         let mut a = Ability::new(vec![Filter::ANY; 10], vec![op(Op::XDamageDividedEvenly)]);
        //         a.min_targets = Some(0);
        //         d.spell = Some(a);
        //         d.mana_ext.w4c_addcost.strive = ManaCost::parse("{1}");
        //     },
        // ),
        // Its test, for tests/w4_c_costs2.rs, which has these helpers:
        // #[test]
        // fn fireball_divides_x_evenly_rounded_down() {
        //     // (X, targets, damage to each). {1} more for each target beyond the first.
        //     for (x, k, each) in [(5u8, 1usize, 5), (5, 2, 2), (5, 3, 1), (2, 3, 0)] {
        //         let mut g = game_n(4);
        //         let card = hand(&mut g, 0, "Fireball");
        //         let targets: Vec<Target> = (1..=k).map(Target::Player).collect();
        //         let before = lands_untapped(&g, 0);
        //         cast_at(&mut g, Action::CastX(card, x), &targets);
        //         assert_eq!(before - lands_untapped(&g, 0), x as usize + 1 + (k - 1));
        //         settle(&mut g);
        //         for p in 0..4 {
        //             let hit = (1..=k).contains(&p);
        //             assert_eq!(g.players[p].life, 40 - if hit { each } else { 0 }, "X {x}, {k} targets, seat {p}");
        //         }
        //     }
        // }
        //
        // #[test]
        // fn fireball_divides_among_the_targets_still_legal() {
        //     let mut g = game_n(4);
        //     let bear = put(&mut g, 1, "Grizzly Bears");
        //     let card = hand(&mut g, 0, "Fireball");
        //     cast_at(&mut g, Action::CastX(card, 5), &[Target::Player(2), obj(bear)]);
        //     until_priority(&mut g, 1);
        //     let bolt = hand(&mut g, 1, "Lightning Bolt");
        //     cast_at(&mut g, Action::Cast(bolt), &[obj(bear)]);
        //     settle(&mut g);
        //     assert_eq!(zone(&g, bear), Zone::Graveyard);
        //     assert_eq!(life(&g), [40, 40, 35, 40], "all five to the one left");
        // }
        _ => None,
    }
}

pub const W4_C_COSTS2_SCRIPTED: &[&str] = &[
    "Bone Miser",
    "Arcane Melee",
    "Avatar of Fury",
    "Monastery Siege",
    "Myth Unbound",
    "Seal of the Guildpact",
    "Firespout",
    "Counterflux",
    "Magus of the Vineyard",
    "Taigam, Ojutai Master",
    "Divergent Transformations",
];
