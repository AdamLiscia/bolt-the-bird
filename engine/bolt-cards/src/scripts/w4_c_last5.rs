//! Cards push 4, lane last5: cards that were the last one a precon deck lacked, from pieces of lanes
//! phases, tokens and eachpick. Finished scripts from lane counters.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_last5.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cATo as To, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{LpPaEffect, W4cPhasesAmount, W4cPhasesEffect};

/// Count on resolution, then do it.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Silverblade Paladin" => s(
            &["Soulbond", "As long as this creature is paired with another creature, both creatures have double strike."],
            |d, _| {
                // Soulbond as Druid's Familiar's (w4_c_phases.rs).
                may(d, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
                let it = Filter { triggering: true, ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::SoulbondPairWith(0)]);
                d.mana_ext.w4c_phases.card = true;
                static_on(d, Scope::W4cPhasesSoulbondPair, false, Keywords::DOUBLE_STRIKE);
            },
        ),
        "Chandra, Flamecaller" => s(
            &[
                "+1: Create two 3/1 red Elemental creature tokens with haste. Exile them at the beginning of the next end step.",
                "0: Discard all the cards in your hand, then draw that many cards plus one.",
                "−X: Chandra deals X damage to each creature.",
            ],
            |d, t| {
                d.mana_ext.w4c_phases.card = true;
                // Trigger 0: "Exile them".
                on(d, When::Never, vec![], vec![Effect::LaneW4cPhases(W4cPhasesEffect::ExileNotedTokens)]);
                let two = W4cPhasesEffect::TokensExiledNextEnd {
                    def: t.grown("elemental_3_1_red_haste"),
                    n: W4cPhasesAmount::Fixed(2),
                    xx: None,
                    trigger: 0,
                };
                loyalty(d, 1, Ability::new(vec![], vec![Effect::LaneW4cPhases(two)]));
                let away = Effect::LaneLpPa(LpPaEffect::HandAwayDrawThatMany { shuffle: false, each: false });
                loyalty(d, 0, Ability::new(vec![], vec![away, draw(1)]));
                let burn = run(N::X, Do::Damage(To::Objects(On::Each(W::Everyone, What::CREATURE))));
                loyalty(d, bolt_core::card::LOYALTY_MINUS_X, Ability::new(vec![], vec![burn]));
            },
        ),
        "Promise of Power" => s(
            &[
                "Choose one —",
                "• You draw five cards and you lose 5 life.",
                "• Create an X/X black Demon creature token with flying, where X is the number of cards in your hand.",
                "Entwine {4}",
            ],
            |d, t| {
                let cards = [draw(5), Effect::LoseLife { who: Who::You, n: 5 }];
                let demon = run(N::Hand(W::You), Do::TokenXx { def: t.grown("demon_x_black_flying") });
                modes(
                    d,
                    vec![
                        Ability::new(vec![], cards.to_vec()),
                        Ability::new(vec![], vec![demon]),
                        Ability::new(vec![], vec![cards[0], cards[1], demon]), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{4}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_LAST5_SCRIPTED: &[&str] = &["Silverblade Paladin", "Chandra, Flamecaller", "Promise of Power"];
