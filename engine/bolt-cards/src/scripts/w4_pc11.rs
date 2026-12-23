//! Cards push 4, lane PC11: Commander precon cards that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_pc11.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGEffect, W3cGNum};
use bolt_core::{
    W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEN, W3cEPlay, W3cEPool, W3cEThen, W3cEUntil, W3cEWho,
};
use bolt_core::{W3cHEffect as Op, W3cHFrom as At, W3cHKinds as Kinds, W3cHSet};

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn tokens(n: N, def: usize) -> Effect {
    run(n, Do::Tokens { who: W::You, def })
}

const ONE: N = N::Fixed(1);
const YOUR_CREATURES_WITHOUT_FLYING: Filter = Filter {
    creature_without_flying: true,
    ..YOUR_CREATURE
};
const ARTIFACT_SUBTYPES: [&str; 18] = [
    "Attraction",
    "Blood",
    "Clue",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Treasure",
    "Vehicle",
];

/// Machine God's Effigy: "except it's an artifact and it has '{T}: Add {U}.'" Artifact is its only
/// card type, so it keeps only artifact types (CR 205.1b); the supertypes stay.
fn effigy(d: &mut CardDef) {
    let t = &mut d.types;
    t.artifact = true;
    (t.creature, t.land, t.enchantment, t.planeswalker, t.battle) = (false, false, false, false, false);
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    if d.subtypes.iter().any(|s| basics.contains(&s.as_str())) {
        d.mana = None; // Dryad Arbor: the mana ability came with the land type (CR 305.6)
    }
    d.subtypes.retain(|s| ARTIFACT_SUBTYPES.contains(&s.as_str()));
    d.changeling = false;
    if d.mana.is_none() {
        d.mana = Some(ManaSource::of(&[Color::Blue]));
    } else {
        // Beside the copied mana ability, which may make more than one mana.
        activated(
            d,
            "",
            true,
            vec![],
            vec![Effect::AddMana {
                color: Color::Blue,
                n: 1,
            }],
        );
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The dig as Dazzling Sphinx's.
        "Gríma, Saruman's Footman" => s(
            &[
                "Gríma can't be blocked.",
                "Whenever Gríma deals combat damage to a player, that player exiles cards from the top of their library until they exile an instant or sorcery card. You may cast that card without paying its mana cost. Then that player puts the exiled cards that weren't cast this way on the bottom of their library in a random order.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                let cards = W3cECards::InstantOrSorcery;
                let exile = Effect::LaneW3cE(W3cEEffect::ExileUntil { who: W3cEWho::DamagedPlayer, cards });
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards,
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: true,
                    then: W3cEThen::Nothing,
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile, cast]);
            },
        ),
        "Legolas Greenleaf" => s(
            &[
                "Legolas can't be blocked by creatures with power 2 or less.",
                "Whenever another legendary creature you control enters, put a +1/+1 counter on Legolas.",
                "Whenever Legolas deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.not_blocked_by_power_at_most = Some(2);
                let legend = W3cWhich { other: true, legendary: true, yours: Some(true), ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::Enters(legend)), vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Song of Eärendil" => s(
            &[
                "I — Scry 2, then draw two cards.",
                "II — Create a Treasure token and a 2/2 blue Bird creature token with flying.",
                "III — Put a flying counter on each creature you control without flying.",
            ],
            |d, t| {
                d.lp_pb.w3c_h.on = true;
                chapter(d, 1, Ability::new(vec![], vec![Effect::Scry { n: 2 }, draw(2)]));
                let bird = t.grown("bird_2_2_blue_flying");
                chapter(d, 2, Ability::new(vec![], vec![tokens(ONE, t.treasure), tokens(ONE, bird)]));
                let flying = Effect::LaneW3cH(Op::Put {
                    on: At::Among(W3cHSet::Filter(&YOUR_CREATURES_WITHOUT_FLYING)),
                    kind: Kinds::Keyword(Keywords::FLYING),
                    n: 1,
                });
                chapter(d, 3, Ability::new(vec![], vec![flying]));
            },
        ),
        "Nesting Dovehawk" => s(
            &[
                "At the beginning of combat on your turn, populate.",
                "Whenever a creature token you control enters, put a +1/+1 counter on this creature.",
            ],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::Populate]);
                on(d, When::W3cFCreatureTokenYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Vodalian Wave-Knight" => s(
            &["Whenever you draw a card, put a +1/+1 counter on each other Merfolk and/or Knight you control."],
            |d, _| {
                let others = On::Each(W::You, What::sub(&["Merfolk", "Knight"]).other());
                on(d, When::YouDraw, vec![], vec![run(ONE, Do::Counters(others))]);
            },
        ),
        // The first as Glittering Stockpile's; its counters are last-known once it's sacrificed.
        "Vulshok Factory" => s(
            &[
                "{T}: Add {R}. Put a charge counter on this artifact.",
                "{2}{R}, {T}, Sacrifice this artifact: Create an X/X colorless Golem artifact creature token with haste, where X is the number of charge counters on Vulshok Factory. Activate only as a sorcery.",
            ],
            |d, t| {
                let red = Effect::AddMana { color: Color::Red, n: 1 };
                activated(d, "", true, vec![], vec![red, Effect::KindCounterSelf(1)]);
                let golem = Do::TokenXx { def: t.grown("golem_x_artifact_haste") };
                let n = activated(d, "{2}{R}", true, vec![], vec![run(N::Source(Stat::KindCounters), golem)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // X becomes the damage dealt, then that many are exiled. Spells only, so no lands.
        "Dream Pillager" => s(
            &["Whenever this creature deals combat damage to a player, exile that many cards from the top of your library. Until end of turn, you may cast spells from among those exiled cards."],
            |d, _| {
                let that_many = Effect::LaneW3cG(W3cGEffect::SetX(W3cGNum::Amount));
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::X,
                    play: Some(W3cEPlay::cast(W3cEUntil::EndOfTurn)),
                    link: false,
                    face_down: false,
                });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![that_many, exile]);
            },
        ),
        // Each pair of modes is one mode, the optional "up to X" targets last (Kozilek's Command).
        "Profane Command" => s(
            &[
                "Choose two —",
                "• Target player loses X life.",
                "• Return target creature card with mana value X or less from your graveyard to the battlefield.",
                "• Target creature gets -X/-X until end of turn.",
                "• Up to X target creatures gain fear until end of turn.",
            ],
            |d, _| {
                const UP_TO: u8 = 12;
                let card = Filter { mana_value_at_most_x: true, ..graveyard_cards(true, Controller::You) };
                let scared = Filter { up_to_x: true, ..CREATURE };
                let fear = |slot| Effect::Grant { slot, keywords: Keywords::FEAR };
                let part = |i: usize, slot: u8| -> (Vec<Filter>, Vec<Effect>) {
                    match i {
                        0 => (vec![Filter::PLAYER], vec![run(N::X, Do::LoseLife(W::Slot(slot)))]),
                        1 => (vec![card], vec![Effect::Reanimate(slot)]),
                        2 => (vec![CREATURE], vec![Effect::PumpMinusXMinusX(slot)]),
                        _ => (vec![scared; UP_TO as usize], (slot..slot + UP_TO).map(fear).collect()),
                    }
                };
                let mut pairs = Vec::new();
                for a in 0..4 {
                    for b in a + 1..4 {
                        let (mut targets, mut effects) = part(a, 0);
                        let required = if b == 3 { targets.len() } else { targets.len() + 1 };
                        let (more, then) = part(b, targets.len() as u8);
                        targets.extend(more);
                        effects.extend(then);
                        let mut pair = Ability::new(targets, effects);
                        pair.min_targets = Some(required);
                        pairs.push(pair);
                    }
                }
                modes(d, pairs);
            },
        ),
        // "Defending player" of the reflexive trigger as Auron's.
        "Armix, Filigree Thrasher" => s(
            &["Whenever Armix attacks, you may discard a card. When you do, target creature defending player controls gets -X/-X until end of turn, where X is the number of artifacts you control plus the number of artifact cards in your graveyard.", "Partner"],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::MayDiscardThen, Effect::Reflexive(1)]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                const X: N = N::Sum(&[N::Permanents(W::You, What::ARTIFACT), N::Cards(W::You, What::ARTIFACT)]);
                let shrink = Do::Pump { on: On::Slot(0), power: -1, toughness: -1 };
                on(d, When::Never, vec![theirs], vec![run(X, shrink)]);
            },
        ),
        // The modes as Cankerbloom's: one ability each, with the whole cost.
        // Its trigger doesn't see what dies together with it. Lane p1 (W4cP1When) has dies triggers that do:
        // move it there once p1 is merged.
        "Farid, Enterprising Salvager" => s(
            &[
                "Whenever a nontoken artifact you control is put into a graveyard from the battlefield, create a colorless artifact token named Scrap.",
                "{1}{R}, Sacrifice an artifact: Choose one —",
                "• Put a +1/+1 counter on Farid. It gains menace until end of turn.",
                "• Goad target creature.",
                "• Discard a card, then draw a card.",
            ],
            |d, t| {
                let artifact = W3cWhich {
                    creature: false,
                    artifact: true,
                    nontoken: true,
                    yours: Some(true),
                    ..W3cWhich::CREATURE
                };
                on(d, When::W3cC(W3cWhen::Dies(artifact)), vec![], vec![tokens(ONE, t.grown("scrap"))]);
                let menace = Effect::GrantSelf { keywords: Keywords::MENACE };
                for (targets, effects) in [
                    (vec![], vec![Effect::CountersSelf { n: 1 }, menace]),
                    (vec![CREATURE], vec![Effect::Goad(0)]),
                    (vec![], vec![discard(1), draw(1)]),
                ] {
                    let n = activated(d, "{1}{R}", false, targets, effects);
                    d.activated[n].sacrifice_artifact = true;
                }
            },
        ),
        "Machine God's Effigy" => s(
            &[
                "You may have this artifact enter as a copy of any creature on the battlefield, except it's an artifact and it has \"{T}: Add {U}.\"",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                d.gr_pc.w3c_c.enter = Some(W3cEnter::creature(effigy));
            },
        ),
        // Its trigger doesn't see what dies together with it. Lane p1 (W4cP1When) has dies triggers that do:
        // move it there once p1 is merged.
        "Thopter Shop" => s(
            &[
                "Whenever one or more artifact creatures you control die, draw a card. This ability triggers only once each turn.",
                "{2}{W}, {T}: Create a 1/1 colorless Thopter artifact creature token with flying.",
            ],
            |d, t| {
                let yours = W3cWhich { artifact: true, yours: Some(true), ..W3cWhich::CREATURE };
                // One trigger for each that died; only the turn's first does anything.
                let effects = vec![Effect::OnlyOnceEachTurn, draw(1)];
                on(d, When::W3cC(W3cWhen::Dies(yours)), vec![], effects);
                activated(d, "{2}{W}", true, vec![], vec![tokens(ONE, t.thopter)]);
            },
        ),
        "Birth of the Imperium" => s(
            &[
                "I — Create a 2/2 white Astartes Warrior creature token with vigilance for each opponent you have.",
                "II — Each opponent sacrifices a creature of their choice.",
                "III — Draw two cards for each opponent who controls fewer creatures than you.",
            ],
            |d, t| {
                let warrior = t.grown("astartes_warrior_2_2_white_vigilance");
                chapter(d, 1, Ability::new(vec![], vec![tokens(N::OpponentCount, warrior)]));
                let sacrifice = Effect::SacrificeCreatures { who: Who::EachOpponent, n: 1 };
                chapter(d, 2, Ability::new(vec![], vec![sacrifice]));
                const FEWER: N = N::OpponentsControllingFewer(What::CREATURE);
                chapter(d, 3, Ability::new(vec![], vec![run(N::Times(2, &FEWER), Do::Draw(W::You))]));
            },
        ),
        // Its controller is read before it leaves the stack, as Undermine's.
        "Deny the Witch" => s(
            &["Counter target spell, activated ability, or triggered ability. Its controller loses life equal to the number of creatures you control."],
            |d, _| {
                let lose = run(N::Permanents(W::You, What::CREATURE), Do::LoseLife(W::Slot(0)));
                spell(d, vec![Filter { abilities: true, ..SPELL }], vec![lose, Effect::CounterSpellOrAbility(0)]);
            },
        ),
        _ => None,
    }
}

pub const W4_PC11_SCRIPTED: &[&str] = &[
    "Gríma, Saruman's Footman",
    "Legolas Greenleaf",
    "Song of Eärendil",
    "Nesting Dovehawk",
    "Vodalian Wave-Knight",
    "Vulshok Factory",
    "Dream Pillager",
    "Profane Command",
    "Armix, Filigree Thrasher",
    "Farid, Enterprising Salvager",
    "Machine God's Effigy",
    "Thopter Shop",
    "Birth of the Imperium",
    "Deny the Witch",
];
