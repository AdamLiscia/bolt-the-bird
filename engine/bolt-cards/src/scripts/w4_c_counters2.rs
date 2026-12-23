//! Cards push 4, core lane counters2: whoever puts counters, charge counters by name, and lane H's last
//! cards (bolt-core game/w4c_counters2.rs and game/w3c_h.rs). Card text: assets/CMD_oracle_ext.json.
//! Tests: tests/w4_c_counters2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{GrowPdEffect, LpNEffect, LpPaEffect, LpVEffect, LpWEffect, T8Effect};
use bolt_core::{
    W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet, W3cHWhen,
};

const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };

const fn h(e: Op) -> Effect {
    Effect::LaneW3cH(e)
}

/// `e` with its amount the count.
const fn with(count: Count, e: &'static Effect) -> Effect {
    h(Op::With { count, e })
}

const fn put_self(kind: Kinds) -> Effect {
    h(Op::Put {
        on: At::Source,
        kind,
        n: 1,
    })
}

/// Turns the lane's hooks on: every card here does.
fn lane(d: &mut CardDef) {
    d.lp_pb.w3c_h.on = true;
}

/// "Remove [n] [kind] counters from this" as (part of) the cost of ability `n`.
fn remove(d: &mut CardDef, ability: usize, kind: Kinds, n: u8) {
    d.activated[ability].w3c_h.remove = Some((kind, n));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Marcus, Mutant Mayor" => s(
            &[
                "Whenever a creature you control deals combat damage to a player, draw a card if that creature has a +1/+1 counter on it. If it doesn't, put a +1/+1 counter on it.",
            ],
            |d, _| {
                lane(d);
                const GROW_IT: &[Effect] = &[h(Op::Put { on: At::EventObject, kind: Kinds::PLUS, n: 1 })];
                let hit = Op::If { count: Count::OnEventObject(Kinds::PLUS), at_least: 1, then: &[DRAW], otherwise: GROW_IT };
                on(d, When::W3cH(W3cHWhen::YourCreatureHitsPlayer), vec![], vec![h(hit)]);
            },
        ),
        "Geometric Nexus" => s(
            &[
                "Whenever a player casts an instant or sorcery spell, put a number of charge counters on this artifact equal to that spell's mana value.",
                "{6}, {T}, Remove all charge counters from this artifact: Create a 0/0 green and blue Fractal creature token. Put X +1/+1 counters on it, where X is the number of charge counters removed this way.",
            ],
            |d, t| {
                lane(d);
                const CHARGE: Effect = put_self(Kinds::OWN);
                on(d, When::W3cH(W3cHWhen::PlayerCastsInstantOrSorcery), vec![], vec![with(Count::EventAmount, &CHARGE)]);
                let fractal = h(Op::TokenWithCounters { def: t.grown("fractal"), count: Count::X });
                let n = activated(d, "{6}", true, vec![], vec![fractal]);
                d.activated[n].w3c_h.remove_all = Some(Kinds::OWN);
            },
        ),
        "Trenzalore Clocktower" => s(
            &[
                "{T}: Add {U}. Put a time counter on Trenzalore Clocktower.",
                "{1}{U}, {T}, Remove twelve time counters from Trenzalore Clocktower and exile it: Shuffle your graveyard and hand into your library, then draw seven cards. Activate only if you control a Time Lord.",
            ],
            |d, _| {
                lane(d);
                activated(d, "", true, vec![], vec![Effect::AddMana { color: Color::Blue, n: 1 }, put_self(Kinds::TIME)]);
                let n = activated(d, "{1}{U}", true, vec![], vec![h(Op::ShuffleHandAndGraveyardThenDraw(7))]);
                remove(d, n, Kinds::TIME, 12);
                d.activated[n].exile_self = true;
                // The type line is split at spaces, so the creature type "Time Lord" is held as "Time" and "Lord".
                d.activated[n].lpa_only_if = Some(Condition::ControlSubtypeAtLeast("Time", 1));
            },
        ),
        "Lavabrink Floodgates" => s(
            &[
                "{T}: Add {R}{R}.",
                "At the beginning of each player's upkeep, that player may put a doom counter on this artifact or remove a doom counter from it. Then if it has three or more doom counters on it, sacrifice this artifact. When you do, it deals 6 damage to each creature.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.mana_amount = 2;
                const BREAK: &[Effect] = &[h(Op::SacrificeSourceThen(1))];
                let check = h(Op::If { count: Count::OnSource(Kinds::OWN), at_least: 3, then: BREAK, otherwise: &[] });
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![h(Op::ActiveMayPutOrRemoveOwn), check]);
                on(d, When::Never, vec![], vec![damage(6, Recipient::EachCreature { without_flying: false })]); // trigger 1: "when you do"
            },
        ),
        "Puca's Covenant" => s(
            &[
                "Whenever a creature you control with a counter on it dies, you may return another target permanent card with mana value less than or equal to the number of counters on that creature from your graveyard to your hand. Do this only once each turn.",
            ],
            |d, _| {
                lane(d);
                let died = W3cHWhen::CreatureDiesWith { whose: Controller::You, nontoken: false, kinds: Kinds::Any };
                let card = Filter {
                    permanent_cards: true,
                    mana_value_at_most_x: true,
                    w3ch_not_event: true,
                    ..graveyard_cards(false, Controller::You)
                };
                const THEN: &[Effect] = &[Effect::MarkDoneThisTurn, Effect::Bounce(0)];
                let ask = h(Op::May { count: Count::Fixed(1), at_least: 1, then: THEN });
                on(d, When::W3cH(died), vec![card], vec![Effect::StopIfDoneThisTurn, ask]);
            },
        ),
        "Era of Innovation" => s(
            &[
                "Whenever an artifact or Artificer you control enters, you may pay {1}. If you do, you get {E}{E} .",
                "Pay six {E}, Sacrifice this enchantment: Draw three cards.",
            ],
            |d, _| {
                lane(d);
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::W3cH(W3cHWhen::ArtifactOrArtificerYouControlEnters), vec![], vec![pay, Effect::Energy(2)]);
                let n = activated(d, "", false, vec![], vec![Effect::Draw { who: Who::You, n: 3 }]);
                d.activated[n].lppa_energy = 6;
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Mizzix of the Izmagnus" => s(
            &[
                "Whenever you cast an instant or sorcery spell with mana value greater than the number of experience counters you have, you get an experience counter.",
                "Instant and sorcery spells you cast cost {1} less to cast for each experience counter you have.",
            ],
            |d, _| {
                lane(d);
                on(d, When::W3cH(W3cHWhen::YouCastInstantOrSorceryPastExperience), vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter)]);
                d.lp_pb.w3c_h.instant_sorcery_less_per_experience = true;
            },
        ),
        "Behemoth of Vault 0" => s(
            &[
                "When this creature enters, you get {E}{E}{E}{E} .",
                "When this creature dies, you may pay an amount of {E} equal to target nonland permanent's mana value. When you do, destroy that permanent.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![Effect::Energy(4)]);
                const WHEN_YOU_DO: &[Effect] = &[h(Op::ReflexiveAbout { slot: 0, trigger: 2 })];
                let pay = h(Op::MayPayEnergy { n: Count::ManaValueOfSlot(0), then: WHEN_YOU_DO });
                on(d, When::Dies, vec![Filter { controller: Controller::Any, ..OPP_NONLAND }], vec![pay]);
                on(d, When::Never, vec![], vec![h(Op::DestroyEventObject)]); // trigger 2
            },
        ),
        "Gatewatch Beacon" => s(
            &[
                "This artifact enters with three loyalty counters on it.",
                "{T}: Add {W}.",
                "Whenever a planeswalker you control enters, if this artifact has loyalty counters on it, you may move a loyalty counter from this artifact onto that planeswalker.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource::of(&[Color::White]));
                d.zones.enters_with_kind_counters = 3;
                let walker = Filter { any_permanent: true, triggering: true, ..Filter::ANY };
                const MOVE: &[Effect] = &[h(Op::MoveOneFromSource { kind: Kinds::OWN, to: 0, becomes: Kinds::LOYALTY })];
                let ask = h(Op::May { count: Count::OnSource(Kinds::OWN), at_least: 1, then: MOVE });
                let loaded = Condition::W3cHAtLeast(Count::OnSource(Kinds::OWN), 1);
                conditional(d, When::W3cH(W3cHWhen::PlaneswalkerYouControlEnters), loaded, vec![walker], vec![ask]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNTERS2_SCRIPTED: &[&str] = &[
    "Marcus, Mutant Mayor",
    "Geometric Nexus",
    "Trenzalore Clocktower",
    "Lavabrink Floodgates",
    "Puca's Covenant",
    "Era of Innovation",
    "Mizzix of the Izmagnus",
    "Behemoth of Vault 0",
    "Gatewatch Beacon",
];
