//! Cards push 4, core lane costs3: three cards lane costs2 wrote, now that lanes actcost2 and addcost
//! are merged (bolt-core game/w4c_actcost2.rs, game/w4c_addcost.rs, game/w4c_costs2.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_costs3.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAStat as Stat, W3cAWho as W};
use bolt_core::game::w4c_costs2::W4cCosts2Effect;
use bolt_core::{
    w4c_actcost2_x, W4cActcost2X, W4cActcostPart as Part, W4cActcostVerb as Verb, W4cActcostWhat as What,
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Korozda Guildmage" => s(
            &[
                "{1}{B}{G}: Target creature gets +1/+1 and gains intimidate until end of turn.",
                "{2}{B}{G}, Sacrifice a nontoken creature: Create X 1/1 green Saproling creature tokens, where X is the sacrificed creature's toughness.",
            ],
            |d, t| {
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
                let intimidate = Effect::Grant { slot: 0, keywords: Keywords::INTIMIDATE };
                activated(d, "{1}{B}{G}", false, vec![CREATURE], vec![pump, intimidate]);
                const NONTOKEN: What = What { nontoken: true, ..What::CREATURE };
                const PARTS: &[Part] = &[Part { n: 1, more: 0, ways: &[(Verb::Sacrifice, NONTOKEN)] }];
                let make = Do::Tokens { who: W::You, def: t.saproling };
                let saprolings = W3cAEffect::Run(N::Extra(Stat::Toughness), make).effect();
                let n = activated(d, "{2}{B}{G}", false, vec![], vec![saprolings]);
                d.activated[n].w4c_actcost.parts = PARTS;
                d.activated[n].w4c_actcost2.paid_in_extra = true;
            },
        ),
        "Taigam, Sidisi's Hand" => s(
            &[
                "Skip your draw step.",
                "At the beginning of your upkeep, look at the top three cards of your library. Put one of them into your hand and the rest into your graveyard.",
                "{B}, {T}, Exile X cards from your graveyard: Target creature gets -X/-X until end of turn.",
            ],
            |d, _| {
                d.skip_draw_step = true;
                let rest_to = LookRest::GraveyardTakeOne;
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![look]);
                const PARTS: &[Part] = &w4c_actcost2_x(&[(Verb::ExileFromGraveyard, What::ANY)]);
                let n = activated(d, "{B}", true, vec![CREATURE], vec![Effect::PumpMinusXMinusX(0)]);
                d.activated[n].w4c_actcost.parts = PARTS;
                d.activated[n].w4c_actcost2.x = Some(W4cActcost2X { least: 0, objects: true });
            },
        ),
        // "Any number of targets" is ten at most.
        "Fireball" => s(
            &[
                "This spell costs {1} more to cast for each target beyond the first.",
                "Fireball deals X damage divided evenly, rounded down, among any number of targets.",
            ],
            |d, _| {
                let divided = Effect::LaneW4cCosts2(W4cCosts2Effect::XDamageDividedEvenly);
                let mut a = Ability::new(vec![Filter::ANY; 10], vec![divided]);
                a.min_targets = Some(0);
                d.spell = Some(a);
                d.mana_ext.w4c_addcost.strive = ManaCost::parse("{1}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_COSTS3_SCRIPTED: &[&str] = &["Korozda Guildmage", "Taigam, Sidisi's Hand", "Fireball"];
