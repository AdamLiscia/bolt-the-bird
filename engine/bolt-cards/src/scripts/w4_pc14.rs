//! Cards push 4, lane PC14: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc14.rs, which also lists what's parked and why.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGEffect, W3cGNum};
use bolt_core::{W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds};

const FLIER: Filter = Filter {
    creature_needs_flying: true,
    ..CREATURE
};

/// Counts, then does it (game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// A counter operation (game/w3c_h.rs).
const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

/// The effects of a branch, kept for the life of the card pool.
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The channel ability as Roaring Earth's (pg_d1.rs).
        "Arashi, the Sky Asunder" => s(
            &[
                "{X}{G}, {T}: Arashi deals X damage to target creature with flying.",
                "Channel — {X}{G}{G}, Discard this card: It deals X damage to each creature with flying.",
            ],
            |d, _| {
                activated(d, "{X}{G}", true, vec![FLIER], vec![run(N::X, Do::Damage(To::Slot(0)))]);
                let fliers = On::Each(W::Everyone, What { keywords: Some(Keywords::FLYING), ..What::CREATURE });
                let n = activated(d, "{X}{G}{G}", false, vec![], vec![run(N::X, Do::Damage(To::Objects(fliers)))]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Dire Tactics" => s(
            &["Exile target creature. If you don't control a Human, you lose life equal to that creature's toughness."],
            |d, _| {
                // Asked once the creature is gone: exiling your only Human costs you life.
                static NO_HUMAN: W3cBCond = W3cBCond::Holds(Condition::ControlNoSubtype("Human"));
                let lose = run(N::Slot(0, Stat::Toughness), Do::LoseLife(W::You));
                let unless = Effect::LaneW3cB(W3cBEffect::If { cond: &NO_HUMAN, then: fx(vec![lose]), otherwise: &[] });
                spell(d, vec![CREATURE], vec![Effect::Exile(0), unless]);
            },
        ),
        "Essence Pulse" => s(
            &["You gain 2 life. Each creature gets -X/-X until end of turn, where X is the amount of life you gained this turn."],
            |d, _| {
                let shrink = Do::Pump { on: On::Each(W::Everyone, What::CREATURE), power: -1, toughness: -1 };
                spell(d, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }, run(N::LifeGained(W::You), shrink)]);
            },
        ),
        "Novijen, Heart of Progress" => s(
            &["{T}: Add {C}.", "{G}{U}, {T}: Put a +1/+1 counter on each creature that entered this turn."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let new = On::Each(W::Everyone, What { entered_this_turn: true, ..What::CREATURE });
                activated(d, "{G}{U}", true, vec![], vec![run(N::Fixed(1), Do::Counters(new))]);
            },
        ),
        "Paradox Zone" => s(
            &[
                "This enchantment enters with a growth counter on it.",
                "At the beginning of your end step, double the number of growth counters on this enchantment. Then create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is the number of growth counters on this enchantment.",
            ],
            |d, t| {
                d.zones.enters_with_kind_counters = 1;
                const GROWTH: Count = Count::OnSource(Kinds::OWN);
                let double = h(Op::With { count: GROWTH, e: &Effect::KindCountersSelfAmount });
                let def = t.grown("fractal");
                let grown = fx(vec![Effect::CreateTokenWithCountersAmount { def }]);
                let token = h(Op::If {
                    count: GROWTH,
                    at_least: 1,
                    then: fx(vec![h(Op::With { count: GROWTH, e: &grown[0] })]),
                    otherwise: fx(vec![Effect::CreateToken { who: Who::You, def, n: 1 }]),
                });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![double, token]);
            },
        ),
        "Sun Droplet" => s(
            &[
                "Whenever you're dealt damage, put that many charge counters on this artifact.",
                "At the beginning of each upkeep, you may remove a charge counter from this artifact. If you do, you gain 1 life.",
            ],
            |d, _| {
                on(d, When::LpOYoureDealtDamage, vec![], vec![Effect::KindCountersSelfAmount]);
                // The life only for a counter really removed: the artifact may have left.
                static HEAL: [Effect; 2] = [
                    h(Op::Remove { from: At::Source, kinds: Kinds::OWN, n: 1, up_to: false }),
                    h(Op::With { count: Count::Removed, e: &Effect::GainLife { who: Who::You, n: 1 } }),
                ];
                let may = h(Op::May { count: Count::OnSource(Kinds::OWN), at_least: 1, then: &HEAL });
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![may]);
            },
        ),
        // The additional cost as Thunderherd Migration's (pg_p4_inpool.rs), the free cast as Arcane
        // Endeavor's (w3_c_g.rs).
        "Surtland Elementalist" => s(
            &[
                "As an additional cost to cast this spell, reveal a Giant card from your hand or pay {2}.",
                "Whenever this creature attacks, you may cast an instant or sorcery spell from your hand without paying its mana cost.",
            ],
            |d, _| {
                d.behold = Behold::OrPay(ManaCost { generic: 2, ..ManaCost::default() });
                d.mana_ext.behold_subtype = Some("Giant");
                d.lp_pd.behold_reveal_only = true;
                let free = W3cGEffect::MayCastFromHandFree { max: W3cGNum::N(u8::MAX), instant_or_sorcery: true };
                on(d, When::Attacks, vec![], vec![Effect::LaneW3cG(free)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC14_SCRIPTED: &[&str] = &[
    "Arashi, the Sky Asunder",
    "Dire Tactics",
    "Essence Pulse",
    "Novijen, Heart of Progress",
    "Paradox Zone",
    "Sun Droplet",
    "Surtland Elementalist",
];
