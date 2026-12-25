//! Cards push 5, lane F: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_f.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBCond, W3cBEffect};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cAStat as Stat, W3cATo as To,
    W3cAWhat as What, W3cAWho as W,
};
use bolt_core::W4cMassCmp::AtMost;
use bolt_core::W4cMassKind::Artifact;
use bolt_core::W4cMassTest::{ManaValue, OneOf};
use bolt_core::{
    LpFEffect, W4cMassAct, W4cMassEffect, W4cMassNum, W4cMassWho, W4cP2Effect, W4cP2Gives, W4cP2To,
    W4cP2Until, W4cP2Who, W4cP910When,
};
use std::sync::Arc;

/// Count on resolution, then do it (push 3 core lane A, game/w3c_a.rs).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "If `c`, `then`. Otherwise, `otherwise`." (push 3 core lane B, game/w3c_b.rs), checked as it resolves.
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(c)),
        then: then.leak(),
        otherwise: otherwise.leak(),
    })
}

/// "Repartee — Whenever you cast an instant or sorcery spell that targets a creature" (as lane p910's).
const REPARTEE: When = When::W4cP910(W4cP910When::YouCastSpellTargetingCreature);

const YOUR_EQUIPMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    subtype: Some("Equipment"),
    controller: Controller::You,
    ..Filter::ANY
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The kept cards go back in the order the player picks (game/w3c_k.rs).
        "Imperious Inkmage" => s(&["When this creature enters, surveil 2."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
        }),
        // A Saga creature, as Summon: Ixion (w3_d10); chapter III counts as Borrowing 100,000 Arrows (w3_c_a).
        "Summon: Shiva" => s(
            &[
                "I, II — Heavenly Strike — Tap target creature an opponent controls. Put a stun counter on it.",
                "III — Diamond Dust — Draw a card for each tapped creature your opponents control.",
            ],
            |d, _| {
                for n in [1, 2] {
                    chapter(d, n, Ability::new(vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]));
                }
                let tapped = What { tapped: true, ..What::CREATURE };
                let draw = run(N::Permanents(W::Opponents, tapped), Do::Draw(W::You));
                chapter(d, 3, Ability::new(vec![], vec![draw]));
            },
        ),
        "Kazuul's Toll Collector" => s(
            &["{0}: Attach target Equipment you control to this creature. Activate only as a sorcery."],
            |d, _| {
                let attach = Effect::LaneLpF(LpFEffect::AttachSlotToSource(0));
                let n = activated(d, "{0}", false, vec![YOUR_EQUIPMENT], vec![attach]);
                d.activated[n].sorcery = true;
            },
        ),
        "Cosmic Spider-Man" => s(
            &["At the beginning of combat on your turn, other Spiders you control gain flying, first strike, trample, lifelink, and haste until end of turn."],
            |d, _| {
                let spiders = What { creature: true, ..What::sub(&["Spider"]) }.other();
                let k = Keywords::FLYING
                    .with(Keywords::FIRST_STRIKE)
                    .with(Keywords::TRAMPLE)
                    .with(Keywords::LIFELINK)
                    .with(Keywords::HASTE);
                let grant = W3cAEffect::Grant(On::Each(W::You, spiders), k).effect();
                on(d, When::BeginCombatYourTurn, vec![], vec![grant]);
            },
        ),
        // "another": the trigger's slot is the artifact that entered, so the source entering does nothing
        // (as Machinesmith Automaton, w3_s4) and doesn't use up the once each turn.
        "Mechan Assembler" => s(
            &["Whenever another artifact you control enters, create a 2/2 colorless Robot artifact creature token. This ability triggers only once each turn."],
            |d, t| {
                let another = Filter { triggering: true, other: true, ..ARTIFACT };
                let robot = Effect::CreateToken { who: Who::You, def: t.grown("robot_2_2_artifact"), n: 1 };
                on(d, When::ArtifactYouControlEnters, vec![another], vec![Effect::OnlyOnceEachTurn, robot]);
            },
        ),
        "Visionary's Dance" => s(
            &[
                "Create two 3/3 blue and red Elemental creature tokens with flying.",
                "{2}, Discard this card: Look at the top two cards of your library. Put one of them into your hand and the other into your graveyard.",
            ],
            |d, t| {
                let def = t.grown("elemental_3_3_blue_red_flying");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 2 }]);
                let look = Effect::LookAtTop {
                    n: 2,
                    pick: Pick::Any,
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::GraveyardTakeOne,
                };
                let n = activated(d, "{2}", false, vec![], vec![look]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Conciliator's Duelist" => s(
            &[
                "When this creature enters, draw a card. Each player loses 1 life.",
                "Repartee — Whenever you cast an instant or sorcery spell that targets a creature, exile up to one target creature. Return that card to the battlefield under its owner's control at the beginning of the next end step.",
            ],
            |d, _| {
                let lose = |who| Effect::LoseLife { who, n: 1 };
                on(d, When::Enters, vec![], vec![draw(1), lose(Who::You), lose(Who::EachOpponent)]);
                let flicker = up_to(vec![CREATURE], vec![Effect::Flicker(0)]);
                d.triggers.push(Trigger { when: REPARTEE, ability: flicker });
            },
        ),
        "Combustion Technique" => s(
            &["Combustion Technique deals damage equal to 2 plus the number of Lesson cards in your graveyard to target creature. If that creature would die this turn, exile it instead."],
            |d, _| {
                const N2: N = N::Sum(&[N::Fixed(2), N::Cards(W::You, What::sub(&["Lesson"]))]);
                // The replacement first, as Narset's Rebuke: it applies to the death from this damage.
                spell(d, vec![CREATURE], vec![Effect::ExileIfDiesThisTurn(0), run(N2, Do::Damage(To::Slot(0)))]);
            },
        ),
        // The granted ability is the enchanted creature's (lane p2), so its controller discards.
        "Oblivion Crown" => s(
            &["Enchant creature", "Enchanted creature has \"Discard a card: This creature gets +1/+1 until end of turn.\""],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let pump = W4cP2Effect::Pump { to: W4cP2To::Source, power: 1, toughness: 1, keywords: Keywords::NONE };
                let mut a = Activated {
                    ability: Ability::new(vec![], vec![Effect::LaneW4cP2(pump)]),
                    ..Activated::default()
                };
                a.discard_any_card = true;
                d.mana_ext.w4c_p2.grant(W4cP2Who::ATTACHED, W4cP2Gives::activated(a));
            },
        ),
        "Leaves from the Vine" => s(
            &[
                "I — Mill three cards, then create a Food token.",
                "II — Put a +1/+1 counter on each of up to two target creatures you control.",
                "III — Draw a card if there's a creature or Lesson card in your graveyard.",
            ],
            |d, t| {
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                chapter(d, 1, Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 3 }, food]));
                // Two slots with one filter are never the same creature (as Summon: Ixion, w3_d10).
                let two = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Counters { slot: 1, n: 1 }];
                chapter(d, 2, up_to(vec![YOUR_CREATURE; 2], two));
                let lesson = when(W3cBCond::GraveyardSubtypeAtLeast { sub: "Lesson", n: 1 }, vec![draw(1)], vec![]);
                let creature = W3cBCond::Holds(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(1));
                chapter(d, 3, Ability::new(vec![], vec![when(creature, vec![draw(1)], vec![lesson])]));
            },
        ),
        "Yuriko, Hope from the Shadows" => s(
            &[
                "When Yuriko enters, choose one —",
                "• Target creature gets -X/-0 until end of turn, where X is the number of cards in your graveyard.",
                "• Surveil 2.",
            ],
            |d, _| {
                let slot = On::Slot(0);
                let shrink = run(N::Cards(W::You, What::ANY), Do::Pump { on: slot, power: -1, toughness: 0 });
                let modes = vec![Ability::new(vec![CREATURE], vec![shrink]), Ability::new(vec![], vec![Effect::Surveil { n: 2 }])];
                on_modal(d, When::Enters, None, modes);
            },
        ),
        // Exiling by mana value with core lane mass (w4_c_mass).
        "Ruinous Rampage" => s(
            &[
                "Choose one —",
                "• Ruinous Rampage deals 3 damage to each opponent.",
                "• Exile all artifacts with mana value 3 or less.",
            ],
            |d, _| {
                let small = W4cMassEffect::All {
                    who: W4cMassWho::Everyone,
                    tests: &[OneOf(&[Artifact]), ManaValue(AtMost, W4cMassNum::N(3))],
                    acts: &[W4cMassAct::Exile],
                };
                let burn = Ability::new(vec![], vec![damage(3, Recipient::EachOpponent)]);
                modes(d, vec![burn, Ability::new(vec![], vec![Effect::LaneW4cMass(small)])]);
            },
        ),
        "Southern Air Temple" => s(
            &[
                "When Southern Air Temple enters, put X +1/+1 counters on each creature you control, where X is the number of Shrines you control.",
                "Whenever another Shrine you control enters, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                let shrines = N::Permanents(W::You, What::sub(&["Shrine"]));
                on(d, When::Enters, vec![], vec![run(shrines, Do::Counters(On::Each(W::You, What::CREATURE)))]);
                let each = Effect::CountersAll { who: Who::You, n: 1 };
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Shrine"]), vec![], vec![each]);
            },
        ),
        // The mana is added as the trigger resolves (not a mana ability: it triggers on a step, CR 605.1b).
        "Jadzia Dax, Living Legacy" => s(
            &[
                "At the beginning of your first main phase, put a +1/+1 counter on Jadzia Dax, then add an amount of {G} equal to the number of counters on her.",
                "Transfer Symbiont — {2}{G}, Discard this card: Put two +1/+1 counters on target creature.",
            ],
            |d, _| {
                let add = W3cAEffect::Mana(N::Source(Stat::AnyCounters), Mana::Color(4)).effect();
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![Effect::CountersSelf { n: 1 }, add]);
                let n = activated(d, "{2}{G}", false, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Enter the Avatar State" => s(
            &["Until end of turn, target creature you control becomes an Avatar in addition to its other types and gains flying, first strike, lifelink, and hexproof."],
            |d, _| {
                d.mana_ext.w4c_p2.gifts.push(("Enter the Avatar State", Arc::new(W4cP2Gives::Subtype("Avatar"))));
                let avatar = Effect::LaneW4cP2(W4cP2Effect::Give {
                    to: W4cP2To::Slot(0),
                    gift: "Enter the Avatar State",
                    until: W4cP2Until::EndOfTurn,
                });
                let k = Keywords::FLYING.with(Keywords::FIRST_STRIKE).with(Keywords::LIFELINK).with(Keywords::HEXPROOF);
                let gains = Effect::LaneW4cP2(W4cP2Effect::Pump { to: W4cP2To::Slot(0), power: 0, toughness: 0, keywords: k });
                spell(d, vec![YOUR_CREATURE], vec![avatar, gains]);
            },
        ),
        "Ignis Scientia" => s(
            &[
                "When Ignis Scientia enters, look at the top six cards of your library. You may put a land card from among them onto the battlefield tapped. Put the rest on the bottom of your library in a random order.",
                "I've Come Up with a New Recipe! \u{2014} {1}{G}{U}, {T}: Exile target card from a graveyard. If a creature card was exiled this way, create a Food token.",
            ],
            |d, t| {
                let look = Effect::LookAtTop {
                    n: 6,
                    pick: Pick::Land,
                    chosen_to: LookTo::BattlefieldTapped,
                    rest_to: LookRest::BottomRandom,
                };
                on(d, When::Enters, vec![], vec![look]);
                let food = Effect::CreateToken { who: Who::You, def: t.food, n: 1 };
                let recipe = when(W3cBCond::SlotIsCreature(0), vec![Effect::Exile(0), food], vec![Effect::Exile(0)]);
                activated(d, "{1}{G}{U}", true, vec![graveyard_cards(false, Controller::Any)], vec![recipe]);
            },
        ),
        _ => None,
    }
}

pub const W5_F_SCRIPTED: &[&str] = &[
    "Imperious Inkmage",
    "Summon: Shiva",
    "Kazuul's Toll Collector",
    "Cosmic Spider-Man",
    "Mechan Assembler",
    "Visionary's Dance",
    "Conciliator's Duelist",
    "Combustion Technique",
    "Oblivion Crown",
    "Leaves from the Vine",
    "Yuriko, Hope from the Shadows",
    "Ruinous Rampage",
    "Southern Air Temple",
    "Jadzia Dax, Living Legacy",
    "Enter the Avatar State",
    "Ignis Scientia",
];
