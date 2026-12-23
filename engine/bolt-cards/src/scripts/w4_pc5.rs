//! Cards push 4, lane PC5: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc5.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGCard, W3cGEffect, W3cGModes, W3cGPool};
use bolt_core::{
    W3cBAct, W3cBEffect, W3cBWho, W3cEFrom, W3cEWay, W3cFEffect, W3cHCount, W3cHEffect, W3cHFrom, W3cHKinds,
    W3cHSet,
};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Put a counter of this kind on the target (lane H).
fn put_counter(kind: W3cHKinds) -> Effect {
    Effect::LaneW3cH(W3cHEffect::Put {
        on: W3cHFrom::Slot(0),
        kind,
        n: 1,
    })
}

fn token(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// You choose on resolution, with nothing to pay (lane B): `yes`, or else `no`. The two lists are kept
/// for the life of the card pool, which is built once.
fn choose(yes: Vec<Effect>, no: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who: W3cBWho::You,
        act: W3cBAct::Choose,
        then: yes.leak(),
        otherwise: no.leak(),
    })
}

const ANOTHER_WITH_PLUS: Filter = Filter {
    other: true,
    w3ch_counter: Some(W3cHKinds::PLUS),
    ..YOUR_CREATURE
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines: &'static [&'static str], build: fn(&mut CardDef, &Tokens)| Some(Script { lines, build });
    match name {
        // "Another" and "two other": this creature can't pay either cost with itself. The player picks
        // every creature sacrificed (`sacrifice_two_others` would leave the second to a victim named
        // first; this is Priest of Forgotten Gods' cost).
        // Cap, as for every `sacrifice_n_creatures` cost: the creatures are sacrificed before the
        // target is chosen and the mana is paid (CR 601.2c, 601.2h: the target comes first), so they
        // can't be chosen as the target.
        "Eater of Hope" => s(
            &[
                "{B}, Sacrifice another creature: Regenerate this creature.",
                "{2}{B}, Sacrifice two other creatures: Destroy target creature.",
            ],
            |d, _| {
                let n = activated(d, "{B}", false, vec![], vec![Effect::RegenerateSelf]);
                d.activated[n].sacrifice_other_creature = true;
                let n = activated(d, "{2}{B}", false, vec![CREATURE], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_n_creatures = 2;
                d.activated[n].lppa_sacrifice_others = true;
            },
        ),
        "Thunderwolf Cavalry" => s(
            &["Crushing Teeth — Whenever this creature deals combat damage to a player, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                let others = On::Each(W::You, What::CREATURE.other());
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![run(N::Fixed(1), Do::Counters(others))]);
            },
        ),
        // The mode is chosen as it's activated (CR 700.2): one ability per mode, each with the whole
        // cost. Charge counters are the artifact's own kind.
        "Power Conduit" => s(
            &[
                "{T}, Remove a counter from a permanent you control: Choose one —",
                "• Put a charge counter on target artifact.",
                "• Put a +1/+1 counter on target creature.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                for (target, kind) in [(ARTIFACT, W3cHKinds::OWN), (CREATURE, W3cHKinds::PLUS)] {
                    let n = activated(d, "", true, vec![target], vec![put_counter(kind)]);
                    d.activated[n].w3c_h.from_any_permanent = true;
                }
            },
        ),
        "Waste Management" => s(
            &[
                "Kicker {3}{B}",
                "Exile up to two target cards from a single graveyard. If this spell was kicked, instead exile target player's graveyard. Create a 2/2 black Rogue creature token for each creature card exiled this way.",
            ],
            |d, t| {
                d.kicker = ManaCost::parse("{3}{B}");
                let rogue: &'static [Effect] =
                    Box::leak(vec![Effect::CreateToken { who: Who::You, def: t.rogue_2, n: 1 }].into_boxed_slice());
                let card = graveyard_cards(false, Controller::Any);
                // Each Rogue is made just before its card is exiled, while the slot still names a legal
                // target. Nothing can happen in between.
                let mut effects = Vec::new();
                for k in 0..2 {
                    effects.push(Effect::LaneW3cG(W3cGEffect::IfSlotCreatureCard(k, rogue, &[])));
                    effects.push(Effect::Exile(k));
                }
                let mut two = up_to(vec![card; 2], effects);
                two.same_graveyard = true;
                d.spell = Some(two);
                let all = W3cAEffect::ExileCards(W::Slot(0), What::ANY).effect();
                let rogues = run(N::ThisWay(W::Everyone, What::CREATURE), Do::Tokens { who: W::You, def: t.rogue_2 });
                d.kicked_spell = Some(Ability::new(vec![Filter::PLAYER], vec![all, rogues]));
            },
        ),
        "Their Number Is Legion" => s(
            &[
                "Create X tapped 2/2 black Necron Warrior artifact creature tokens, then you gain life equal to the number of artifacts you control. Exile Their Number Is Legion.",
                "You may cast this card from your graveyard.",
            ],
            |d, t| {
                let warriors = run(N::X, Do::TokensTapped { def: t.necron_warrior });
                let life = run(N::Permanents(W::You, What::ARTIFACT), Do::GainLife(W::You));
                spell(d, vec![], vec![warriors, life, Effect::ExileSourceSpell]);
                d.zones.w3c_e.ways = vec![W3cEWay { from: W3cEFrom::ThisCard, ..W3cEWay::NONE }];
            },
        ),
        "Heron's Grace Champion" => s(
            &["When this creature enters, other Humans you control get +1/+1 and gain lifelink until end of turn."],
            |d, _| {
                const HUMANS: On = On::Each(W::You, What { subtypes: &["Human"], ..What::CREATURE.other() });
                let pump = run(N::Fixed(1), Do::Pump { on: HUMANS, power: 1, toughness: 1 });
                on(d, When::Enters, vec![], vec![pump, W3cAEffect::Grant(HUMANS, Keywords::LIFELINK).effect()]);
            },
        ),
        // "Return a creature card": not targeted, and not optional.
        "Tomb Fortress" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "{2}{B}{B}{B}, {T}, Exile this land: Mill four cards, then return a creature card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let choose = W3cGEffect::Choose { pool: W3cGPool::YourGraveyard(W3cGCard::Creature), at: 0, optional: false };
                let effects = vec![
                    Effect::Mill { who: Who::You, n: 4 },
                    Effect::LaneW3cG(choose),
                    Effect::Reanimate(0),
                ];
                let n = activated(d, "{2}{B}{B}{B}", true, vec![], effects);
                d.activated[n].exile_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Zegana, Utopian Speaker" => s(
            &[
                "When Zegana enters, if you control another creature with a +1/+1 counter on it, draw a card.",
                "{4}{G}{U}: Adapt 4.",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let another = Condition::W3cHAtLeast(W3cHCount::Size(W3cHSet::Filter(&ANOTHER_WITH_PLUS)), 1);
                conditional(d, When::Enters, another, vec![], vec![draw(1)]);
                activated(d, "{4}{G}{U}", false, vec![], vec![Effect::AdaptSelf(4)]);
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        "Alistair, the Brigadier" => s(
            &[
                "Whenever you cast a historic spell, create a 1/1 white Soldier creature token.",
                "Whenever Alistair attacks, you may pay {8}. If you do, creatures you control get +X/+X until end of turn, where X is the number of historic permanents you control.",
            ],
            |d, t| {
                on(d, When::LpPcYouCastHistoric, vec![], vec![token(t.soldier)]);
                let historic = What { historic: true, ..What::ANY };
                let pump = Do::Pump { on: On::Each(W::You, What::CREATURE), power: 1, toughness: 1 };
                let pay = Effect::MayPay(ManaCost::parse("{8}").expect("cost"));
                on(d, When::Attacks, vec![], vec![pay, run(N::Permanents(W::You, historic), pump)]);
            },
        ),
        "Cult of Skaro" => s(
            &[
                "Whenever Cult of Skaro attacks, choose one at random —",
                "• Thay — Put a +1/+1 counter on each artifact creature you control.",
                "• Caan — Draw two cards.",
                "• Sec — Create a 3/3 black Dalek artifact creature token with menace.",
                "• Jast — Each opponent loses 4 life.",
            ],
            |d, t| {
                let artifact_creatures = What { artifact_creature: true, ..What::ANY };
                let thay = run(N::Fixed(1), Do::Counters(On::Each(W::You, artifact_creatures)));
                let dalek = token(t.grown("dalek_3_3_black_artifact_menace"));
                let jast = Effect::LoseLife { who: Who::EachOpponent, n: 4 };
                let modes = [thay, draw(2), dalek, jast].map(|e| Ability::new(vec![], vec![e]));
                on_modal(d, When::Attacks, None, modes.to_vec());
                d.lp_pb.w3c_g.modes = W3cGModes::Random;
            },
        ),
        "Lavaclaw Reaches" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B} or {R}.",
                "{1}{B}{R}: Until end of turn, this land becomes a 2/2 black and red Elemental creature with \"{X}: This creature gets +X/+0 until end of turn.\" It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 2,
                    subtypes: &["Elemental"],
                    keywords: Keywords::NONE,
                    colors: Some([false, false, true, true, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{B}{R}", false, vec![], vec![animate]);
                // The ability it gains: only while it's a creature from the ability above.
                let grow = Do::Pump { on: On::Source, power: 1, toughness: 0 };
                let n = activated(d, "{X}", false, vec![], vec![run(N::X, grow)]);
                d.activated[n].lpa_only_if = Some(Condition::AnimatedByOwnAbility);
            },
        ),
        "Madame Vastra" => s(
            &[
                "Partner with Jenny Flint",
                "Madame Vastra must be blocked if able.",
                "Whenever a creature dealt damage by Madame Vastra this turn dies, create a Clue token and a Food token.",
            ],
            |d, t| {
                let fetch = W3cFEffect::PartnerWith { slot: 0, name: &["Jenny Flint"] };
                on(d, When::Enters, vec![Filter::PLAYER], vec![Effect::LaneW3cF(fetch)]);
                // "Must be blocked if able" matters only while she's attacking: set as she attacks.
                on(d, When::Attacks, vec![], vec![Effect::MustBeBlockedThisTurnSelf]);
                d.lp_q.tracks_creatures_damaged = true;
                on(d, When::LpQCreatureDealtDamageByThisDies, vec![], vec![token(t.clue), token(t.food)]);
            },
        ),
        "The Night of the Doctor" => s(
            &[
                "I — Destroy all creatures.",
                "II — Return target legendary creature card from your graveyard to the battlefield. Put your choice of a first strike, vigilance, or lifelink counter on it.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                chapter(d, 1, Ability::new(vec![], vec![Effect::DestroyAllCreatures]));
                const KINDS: &[W3cHKinds] = &[
                    W3cHKinds::Keyword(Keywords::FIRST_STRIKE),
                    W3cHKinds::Keyword(Keywords::VIGILANCE),
                    W3cHKinds::Keyword(Keywords::LIFELINK),
                ];
                let counter = Effect::LaneW3cH(W3cHEffect::PutChoice { on: W3cHFrom::Slot(0), kinds: KINDS });
                let legend = Filter { legendary_only: true, ..graveyard_cards(true, Controller::You) };
                chapter(d, 2, Ability::new(vec![legend], vec![Effect::Reanimate(0), counter]));
            },
        ),
        // The token is chosen on resolution, not as the ability goes on the stack: Clue or not, then
        // Food or Treasure.
        "The Third Doctor" => s(
            &[
                "The Third Doctor gets +1/+1 for each noncreature token you control.",
                "When The Third Doctor enters, create your choice of a Clue token, a Food token, or a Treasure token.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let noncreature_tokens = What { token: true, noncreature: true, ..What::ANY };
                let grows = d.statics.last_mut().expect("just added");
                (grows.power, grows.toughness) = (1, 1);
                grows.scale = Some(N::Permanents(W::You, noncreature_tokens).scale());
                let food_or_treasure = choose(vec![token(t.food)], vec![token(t.treasure)]);
                on(d, When::Enters, vec![], vec![choose(vec![token(t.clue)], vec![food_or_treasure])]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC5_SCRIPTED: &[&str] = &[
    "Eater of Hope",
    "Thunderwolf Cavalry",
    "Power Conduit",
    "Waste Management",
    "Their Number Is Legion",
    "Heron's Grace Champion",
    "Tomb Fortress",
    "Zegana, Utopian Speaker",
    "Alistair, the Brigadier",
    "Cult of Skaro",
    "Lavaclaw Reaches",
    "Madame Vastra",
    "The Night of the Doctor",
    "The Third Doctor",
];
