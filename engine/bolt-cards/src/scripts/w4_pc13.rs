//! Cards push 4, lane PC13: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc13.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect, W3cCEffect, W3cObjs, W3cOnly, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{LpGuCost, W3cFEffect};
use bolt_core::{
    W3cECards, W3cEEffect, W3cEFrom, W3cEMana, W3cEN, W3cEOnce, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho,
};
use bolt_core::{W3cHCount as Count, W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet};

/// Lane A: that many times, or for that much.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Lane B: "If [condition], [then]. Otherwise, [otherwise]."
fn if_else(cond: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// Lane E: exile the top `n` cards of each of these libraries; you may play or cast them.
fn exile_top(who: W3cEWho, n: u8, play: W3cEPlay) -> Effect {
    Effect::LaneW3cE(W3cEEffect::ExileTop {
        who,
        n: W3cEN::Fixed(n),
        play: Some(play),
        link: false,
        face_down: false,
    })
}

fn cost(s: &str) -> ManaCost {
    ManaCost::parse(s).expect("cost")
}

const CREATURES: What = What::CREATURE;
const EQUIPMENT: What = What {
    subtypes: &["Equipment"],
    ..What::ANY
};
/// "Other [red, green] creature": WUBRG 3 and 4.
const OTHER_RED: What = What {
    other: true,
    color: Some(3),
    ..CREATURES
};
const OTHER_GREEN: What = What {
    other: true,
    color: Some(4),
    ..CREATURES
};
const EQUIPPED_CREATURES: What = What {
    equipped: true,
    ..CREATURES
};
/// 1 if you control an equipped creature, else 0: the lesser of 1 and their number.
const ANY_EQUIPPED: N = N::Times(
    -1,
    &N::Max(&[
        N::Fixed(-1),
        N::Times(-1, &N::Permanents(W::You, EQUIPPED_CREATURES)),
    ]),
);

/// Enchanted: with an Aura attached (nothing is left out: the source isn't an Aura).
const YOUR_ENCHANTED_CREATURE: Filter = Filter {
    with_another_aura: true,
    ..YOUR_CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Dodgy Jalopy" => s(
            &[
                "Dodgy Jalopy's power is equal to the greatest mana value among creatures you control.",
                "Crew 3",
                "Scavenge {2}{G}",
            ],
            |d, _| {
                d.subsystems.w3c_a.cda = Some((Some(N::Greatest(Stat::ManaValue, W::You, CREATURES)), None));
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 3;
                let n = activated(d, "{2}{G}", false, vec![CREATURE], vec![Effect::LaneW3cE(W3cEEffect::Scavenge)]);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
                // Turns lane E on, which notes the card's power as the cost exiles it. The way itself
                // never applies: this card isn't an instant.
                d.zones.w3c_e.ways =
                    vec![W3cEWay { from: W3cEFrom::ThisCard, cards: W3cECards::Instant, ..W3cEWay::NONE }];
            },
        ),
        "Flawless Forgery" => s(
            &[
                "Casualty 3",
                "Exile target instant or sorcery card from an opponent's graveyard. Copy that card. You may cast the copy without paying its mana cost.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::Casualty(3));
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpellIfCasualty]);
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Opponent) };
                let forge = vec![
                    Effect::LaneW3cC(W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: true }),
                    Effect::LaneW3cC(W3cCEffect::CastCopies { of: W3cObjs::Found, caster: false }),
                ];
                spell(d, vec![card], forge);
            },
        ),
        "Mezzio Mugger" => s(
            &[
                "Whenever this creature attacks, exile the top card of each player's library. You may play those cards this turn, and you may spend mana as though it were mana of any color to cast those spells.",
                "Blitz {2}{R}",
            ],
            |d, _| {
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::AnyColor);
                on(d, When::Attacks, vec![], vec![exile_top(W3cEWho::EachPlayer, 1, play)]);
                on(d, When::Never, vec![], vec![draw(1)]); // blitz's "when this creature dies, draw a card"
                d.alt_cost = Some((cost("{2}{R}"), 0));
                d.blitz = Some(1);
            },
        ),
        "Oracle's Vault" => s(
            &[
                "{2}, {T}: Exile the top card of your library. Until end of turn, you may play that card. Put a brick counter on this artifact.",
                "{T}: Exile the top card of your library. Until end of turn, you may play that card without paying its mana cost. Activate only if there are three or more brick counters on this artifact.",
            ],
            |d, _| {
                let you = W3cEWho::Who(Who::You);
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn);
                activated(d, "{2}", true, vec![], vec![exile_top(you, 1, play), Effect::KindCounterSelf(1)]);
                let n = activated(d, "", true, vec![], vec![exile_top(you, 1, play.mana(W3cEMana::Free))]);
                d.activated[n].lpa_only_if = Some(Condition::SourceKindCountersAtLeast(3));
            },
        ),
        "Planar Outburst" => s(&["Destroy all nonland creatures.", "Awaken 4—{5}{W}{W}{W}"], |d, _| {
            const NONLAND_CREATURES: What = What { nonland: true, ..CREATURES };
            let destroy = W3cAEffect::Destroy(On::Each(W::Everyone, NONLAND_CREATURES)).effect();
            spell(d, vec![], vec![destroy]);
            // Awaken is cast as a {2}{W} kicker on {3}{W}{W}: the same total, {5}{W}{W}{W}.
            d.kicker = ManaCost::parse("{2}{W}");
            let land = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                lands: true,
                controller: Controller::You,
                ..Filter::ANY
            };
            d.kicked_spell = Some(Ability::new(vec![land], vec![destroy, Effect::Awaken { slot: 0, n: 4 }]));
        }),
        "Primal Empathy" => s(
            &["At the beginning of your upkeep, draw a card if you control a creature with the greatest power among creatures on the battlefield. Otherwise, put a +1/+1 counter on a creature you control."],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let grow = Op::PutOnChosen { set: W3cHSet::Filter(&YOUR_CREATURE), count: Count::Fixed(1) };
                let e = if_else(
                    W3cBCond::Holds(Condition::ControlGreatestPower),
                    vec![draw(1)],
                    vec![Effect::LaneW3cH(grow)],
                );
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![e]);
            },
        ),
        "Wingspan Mentor" => s(
            &[
                "When this creature enters, put a flying counter on target non-Human creature you control.",
                "{2}{U}, {T}: Put a +1/+1 counter on each creature you control with flying.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let nonhuman = Filter { not_subtype: Some("Human"), ..YOUR_CREATURE };
                let flying = Op::Put { on: At::Slot(0), kind: Kinds::Keyword(Keywords::FLYING), n: 1 };
                on(d, When::Enters, vec![nonhuman], vec![Effect::LaneW3cH(flying)]);
                const FLIERS: What = What { keywords: Some(Keywords::FLYING), ..CREATURES };
                let grow = run(N::Fixed(1), Do::Counters(On::Each(W::You, FLIERS)));
                activated(d, "{2}{U}", true, vec![], vec![grow]);
            },
        ),
        "Concord with the Kami" => s(
            &[
                "At the beginning of your end step, choose one or more —",
                "• Put a +1/+1 counter on target creature with a counter on it.",
                "• Draw a card if you control an enchanted creature.",
                "• Create a 1/1 colorless Spirit creature token if you control an equipped creature.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                let counted = Filter { w3cc: W3cOnly::WithACounter, ..CREATURE };
                let card = Effect::LaneW3cH(Op::If {
                    count: Count::Size(W3cHSet::Filter(&YOUR_ENCHANTED_CREATURE)),
                    at_least: 1,
                    then: vec![draw(1)].leak(),
                    otherwise: &[],
                });
                let spirit = run(ANY_EQUIPPED, Do::Tokens { who: W::You, def: t.spirit_colorless });
                let parts: [(Vec<Filter>, Effect); 3] = [
                    (vec![counted], Effect::Counters { slot: 0, n: 1 }),
                    (vec![], card),
                    (vec![], spirit),
                ];
                // "One or more": a mode for each nonempty set of the three (CR 700.2).
                let mut combos = Vec::new();
                for mask in 1..8u8 {
                    let (mut targets, mut effects) = (Vec::new(), Vec::new());
                    for (i, (f, e)) in parts.iter().enumerate() {
                        if mask & (1 << i) != 0 {
                            targets.extend(f.iter().copied());
                            effects.push(*e);
                        }
                    }
                    combos.push(Ability::new(targets, effects));
                }
                on_modal(d, When::EndStep { your_turn_only: true }, None, combos);
            },
        ),
        "Release to Memory" => s(
            &["Exile target opponent's graveyard. For each creature card exiled this way, create a 1/1 colorless Spirit creature token."],
            |d, t| {
                let opponent = Filter { controller: Controller::Opponent, ..Filter::PLAYER };
                let exile = W3cAEffect::ExileCards(W::Slot(0), What::ANY).effect();
                let spirits =
                    run(N::ThisWay(W::Everyone, CREATURES), Do::Tokens { who: W::You, def: t.spirit_colorless });
                spell(d, vec![opponent], vec![exile, spirits]);
            },
        ),
        "Ulasht, the Hate Seed" => s(
            &[
                "Ulasht enters with a +1/+1 counter on it for each other red creature you control and a +1/+1 counter on it for each other green creature you control.",
                "{1}, Remove a +1/+1 counter from Ulasht: Choose one —",
                "• Ulasht deals 1 damage to target creature.",
                "• Create a 1/1 green Saproling creature token.",
            ],
            |d, t| {
                const EACH: N =
                    N::Sum(&[N::Permanents(W::You, OTHER_RED), N::Permanents(W::You, OTHER_GREEN)]);
                d.subsystems.w3c_a.enters_counters = Some(EACH);
                // The mode is chosen as it's activated: one ability per mode (as Koma's modes).
                let saproling = Effect::CreateToken { who: Who::You, def: t.saproling, n: 1 };
                for (targets, e) in [(vec![CREATURE], damage(1, Recipient::Target(0))), (vec![], saproling)] {
                    let n = activated(d, "{1}", false, targets, vec![e]);
                    d.activated[n].remove_plus_counters = 1;
                }
            },
        ),
        "Rhoda, Geist Avenger" => s(
            &[
                "Partner with Timin, Youthful Geist",
                "Whenever a creature an opponent controls becomes tapped, if it isn't being declared as an attacker, put a +1/+1 counter on Rhoda.",
            ],
            |d, _| {
                let timin = W3cFEffect::PartnerWith { slot: 0, name: &["Timin, Youthful Geist"] };
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LaneW3cF(timin)]);
                // By number (game/lp_pa.rs), as Verity Circle's.
                d.lp_pa.opponent_creature_tapped_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Scion of Opulence" => s(
            &[
                "Whenever this creature or another nontoken Vampire you control dies, create a Treasure token.",
                "{R}, Sacrifice two artifacts: Exile the top card of your library. You may play that card this turn.",
            ],
            |d, t| {
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                let another = W3cWhich {
                    creature: false,
                    subtype: Some("Vampire"),
                    ..W3cWhich::YOUR_OTHER_NONTOKEN_CREATURE
                };
                on(d, When::Dies, vec![], vec![treasure]);
                on(d, When::W3cC(W3cWhen::Dies(another)), vec![], vec![treasure]);
                let n = activated(d, "{R}", false, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
                d.lp_gu.named_cost = Some((n, LpGuCost::SacrificeArtifacts(2)));
            },
        ),
        "Gisa and Geralf" => s(
            &[
                "When Gisa and Geralf enters, mill four cards.",
                "Once during each of your turns, you may cast a Zombie creature spell from your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 4 }]);
                let cards = W3cECards::CreatureOfSubtypes(&["Zombie"]);
                d.zones.w3c_e.ways = vec![W3cEWay { cards, once: W3cEOnce::EachYourTurn, ..W3cEWay::NONE }];
            },
        ),
        "Apex of Power" => s(
            &[
                "Exile the top seven cards of your library. Until end of turn, you may cast spells from among them.",
                "If this spell was cast from your hand, add ten mana of any one color.",
            ],
            |d, _| {
                let seven = exile_top(W3cEWho::Who(Who::You), 7, W3cEPlay::cast(W3cEUntil::EndOfTurn));
                let ten = W3cAEffect::Mana(N::Fixed(10), W3cAMana::OneColor).effect();
                let from_hand = if_else(W3cBCond::Holds(Condition::CastFromHand), vec![ten], vec![]);
                spell(d, vec![], vec![seven, from_hand]);
            },
        ),
        "Catti-brie of Mithral Hall" => s(
            &[
                "Whenever Catti-brie attacks, put a +1/+1 counter on it for each Equipment attached to it.",
                "{1}, Remove all +1/+1 counters from Catti-brie: It deals X damage to target attacking or blocking creature an opponent controls, where X is the number of counters removed this way.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let each = run(N::AttachedToSource(EQUIPMENT), Do::Counters(On::Source));
                on(d, When::Attacks, vec![], vec![each]);
                let fighting = Filter { lpo_attacking_or_blocking: true, ..OPP_CREATURE };
                let n = activated(d, "{1}", false, vec![fighting], vec![run(N::X, Do::Damage(To::Slot(0)))]);
                d.activated[n].w3c_h.remove_all = Some(Kinds::PLUS);
            },
        ),
        _ => None,
    }
}

pub const W4_PC13_SCRIPTED: &[&str] = &[
    "Apex of Power",
    "Catti-brie of Mithral Hall",
    "Concord with the Kami",
    "Dodgy Jalopy",
    "Flawless Forgery",
    "Gisa and Geralf",
    "Mezzio Mugger",
    "Oracle's Vault",
    "Planar Outburst",
    "Primal Empathy",
    "Release to Memory",
    "Rhoda, Geist Avenger",
    "Scion of Opulence",
    "Ulasht, the Hate Seed",
    "Wingspan Mentor",
];
