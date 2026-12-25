//! Cards push 5, lane SD: post-rotation Standard cards (newest sets first), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_sd.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{LpPbEffect, W4cP910What as P9What, W4cP910When as P9When};

/// "the greatest power among creatures you control", as it resolves.
const GREATEST_POWER: N = N::Greatest(Stat::Power, W::You, What::CREATURE);

/// Enchantments this resolution destroyed (anyone's).
const ENCHANTMENTS_DESTROYED: N = N::ThisWay(W::Everyone, What::ENCHANTMENT);

/// "each other nonland permanent that entered this turn".
const OTHER_NONLAND_ENTERED: What = What {
    nonland: true,
    entered_this_turn: true,
    other: true,
    ..What::ANY
};

/// Count on resolution, then do it (w3_c_a's).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// You create `n` of this token.
fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// Disappear (as w3_c_f's revolt): "At the beginning of your end step, if a permanent left the
/// battlefield under your control this turn, `effects`."
fn disappear(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    on(d, When::EndStep { your_turn_only: true }, targets, effects);
    d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFRevolt);
}

/// "Sneak {cost}" on an instant or sorcery (as Leonardo's Technique).
fn sneak(d: &mut CardDef, cost: &str) {
    d.lp_pb.sneak = ManaCost::parse(cost);
}

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "Choose two" of `n` modes (as w3_s2's): every pair, in order, targets numbered across both.
fn choose_two(n: usize, part: impl Fn(usize, u8) -> (Vec<Filter>, Vec<Effect>)) -> Vec<Ability> {
    let mut pairs = Vec::new();
    for a in 0..n {
        for b in a + 1..n {
            let (mut targets, mut effects) = part(a, 0);
            let (t2, e2) = part(b, targets.len() as u8);
            targets.extend(t2);
            effects.extend(e2);
            pairs.push(Ability::new(targets, effects));
        }
    }
    pairs
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- priority: Standard meta decks ----
        "Sapling Nursery" => s(
            &[
                "Affinity for Forests",
                "Landfall — Whenever a land you control enters, create a 3/4 green Treefolk creature token with reach.",
                "{1}{G}, Exile this enchantment: Treefolk and Forests you control gain indestructible until end of turn.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerYouControl("Forest"));
                on(d, When::LandYouControlEnters, vec![], vec![make(t.treefolk_reach_3_4, 1)]);
                let ours = On::Each(W::You, What::sub(&["Treefolk", "Forest"]));
                let n = activated(d, "{1}{G}", false, vec![], vec![W3cAEffect::Grant(ours, Keywords::INDESTRUCTIBLE).effect()]);
                d.activated[n].exile_self = true;
            },
        ),
        // Cap (as Leader's Talent's intervening "if"): a creature that left with only -1/-1, stun or
        // keyword counters still triggers, and makes no token. The amount is the +1/+1 counters it
        // had as it left (as The Ozolith's).
        "The Ooze" => s(
            &[
                "Whenever a creature you control with a +1/+1 counter on it leaves the battlefield, create a Mutagen token for each +1/+1 counter on it.",
                "{T}: Exile target card from a graveyard. Create a Mutagen token.",
            ],
            |d, t| {
                let mutagen = t.grown("mutagen");
                on(d, When::CreatureYouControlLeavesBattlefield, vec![], vec![run(N::Amount, Do::Tokens { who: W::You, def: mutagen })]);
                d.lp_pa.leaves_if_had_counter = true;
                activated(d, "", true, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0), make(mutagen, 1)]);
            },
        ),
        // Choose two of four (as Brigid's Command). Player slots never share a target word, so two
        // plain player filters may name the same player (CR 115.3). The Elemental filter reads
        // printed subtypes (cap: a changeling isn't offered).
        "Ashling's Command" => s(
            &[
                "Choose two —",
                "• Create a token that's a copy of target Elemental you control.",
                "• Target player draws two cards.",
                "• Ashling's Command deals 2 damage to each creature target player controls.",
                "• Target player creates two Treasure tokens.",
            ],
            |d, t| {
                let elemental = Filter { subtype: Some("Elemental"), controller: Controller::You, ..PERMANENT };
                let treasure = t.treasure;
                let pairs = choose_two(4, |m, at| match m {
                    0 => (vec![elemental], vec![Effect::CopyToken { slot: Some(at), haste_and_sacrifice: false, extra_subtype: None }]),
                    1 => (vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(at), n: 2 }]),
                    2 => {
                        let each = To::Objects(On::Each(W::Slot(at), What::CREATURE));
                        (vec![Filter::PLAYER], vec![run(N::Fixed(2), Do::Damage(each))])
                    }
                    _ => (vec![Filter::PLAYER], vec![Effect::CreateToken { who: Who::TargetPlayer(at), def: treasure, n: 2 }]),
                });
                modes(d, pairs);
            },
        ),
        "Donatello's Technique" => s(&["Sneak {U}", "Draw two cards."], |d, _| {
            sneak(d, "{U}");
            spell(d, vec![], vec![draw(2)]);
        }),
        "Jennika's Technique" => s(&["Sneak {R}", "Jennika's Technique deals 2 damage to each creature."], |d, _| {
            sneak(d, "{R}");
            spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
        }),
        "Insectoid Exterminator" => s(
            &["Disappear — At the beginning of your end step, if a permanent left the battlefield under your control this turn, scry 1."],
            |d, _| disappear(d, vec![], vec![Effect::Scry { n: 1 }]),
        ),
        "Michelangelo, Game Master" => s(
            &["Disappear — At the beginning of your end step, if a permanent left the battlefield under your control this turn, put a +1/+1 counter on Michelangelo."],
            |d, _| disappear(d, vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        "Lord Dregg, Insect Invader" => s(
            &[
                "Disappear — At the beginning of your end step, if a permanent left the battlefield under your control this turn, create a 1/1 black Insect Warrior creature token with flying.",
                "{3}{G}, Sacrifice a token: Draw a card.",
            ],
            |d, t| {
                disappear(d, vec![], vec![make(t.grown("insect_warrior_1_1_black_flying"), 1)]);
                let n = activated(d, "{3}{G}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_token = true;
            },
        ),
        "Foot Mystic" => s(
            &["Disappear — When this creature enters, if a permanent left the battlefield under your control this turn, create a 1/1 black Ninja creature token."],
            |d, t| {
                on(d, When::Enters, vec![], vec![make(t.grown("ninja_1_1_black"), 1)]);
                d.triggers.last_mut().expect("just added").ability.condition = Some(Condition::W3cFRevolt);
            },
        ),
        // Optional blight as Requiting Hex's: naming a creature to blight casts the last mode.
        "Burning Curiosity" => s(
            &[
                "As an additional cost to cast this spell, you may blight 1.",
                "Exile the top two cards of your library. If this spell's additional cost was paid, exile the top three cards instead. Until the end of your next turn, you may play those cards.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::BlightOrPay(1, ManaCost::default()));
                d.mana_ext.blight_chooses_last_mode = true;
                let one = Effect::LaneLpPb(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None });
                modes(d, vec![Ability::new(vec![], vec![one; 2]), Ability::new(vec![], vec![one; 3])]);
            },
        ),
        "Shredder's Technique" => s(
            &["Sneak {B}", "Destroy target creature or enchantment. If an enchantment was destroyed this way, you lose 2 life."],
            |d, _| {
                sneak(d, "{B}");
                let f = Filter { enchantments: true, ..CREATURE };
                let destroy = W3cAEffect::Destroy(On::Slot(0)).effect();
                spell(d, vec![f], vec![destroy, run(N::Times(2, &ENCHANTMENTS_DESTROYED), Do::LoseLife(W::You))]);
            },
        ),
        // "One or both": each mode alone, or both together (as Overwhelming Surge). The power is read
        // as the damage is dealt, after the blink.
        "Go Ninja Go" => s(
            &[
                "Choose one or both —",
                "• Exile target creature you control, then return it to the battlefield under its owner's control.",
                "• Go Ninja Go deals damage equal to the greatest power among creatures you control to target creature an opponent controls.",
            ],
            |d, _| {
                let hit = |slot| run(GREATEST_POWER, Do::Damage(To::Slot(slot)));
                modes(
                    d,
                    vec![
                        Ability::new(vec![YOUR_CREATURE], vec![Effect::BlinkSlotToOwner(0)]),
                        Ability::new(vec![OPP_CREATURE], vec![hit(0)]),
                        Ability::new(vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::BlinkSlotToOwner(0), hit(1)]),
                    ],
                );
            },
        ),
        // Every such permanent has mana value at most 1000: "return each".
        "Renet, Temporal Apprentice" => s(
            &["When Renet enters, return each other nonland permanent that entered this turn to its owner's hand."],
            |d, _| {
                let back = run(N::Fixed(1000), Do::ReturnToHandAtMost(Stat::ManaValue, W::Everyone, OTHER_NONLAND_ENTERED));
                on(d, When::Enters, vec![], vec![back]);
            },
        ),
        // The attacker is the trigger's object; X is counted as it resolves.
        "Thoughtweft Imbuer" => s(
            &["Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of Kithkin you control."],
            |d, _| {
                let alone = When::W4cP910(P9When::AttacksAlone { what: P9What::Any, or_this: false });
                let kithkin = N::Permanents(W::You, What::sub(&["Kithkin"]));
                on(d, alone, vec![], vec![run(kithkin, Do::Pump { on: On::Extra, power: 1, toughness: 1 })]);
            },
        ),
        // The owner chooses, as Trickster's Stratagem (w3_c_f); convoke as Chord of Calling's.
        "Temporal Cleansing" => s(
            &["Convoke", "The owner of target nonland permanent puts it into their library second from the top or on the bottom."],
            |d, _| {
                d.mana_ext.convoke = true;
                let f = Filter { controller: Controller::Any, ..OPP_NONLAND };
                spell(d, vec![f], vec![Effect::LaneW3cF(bolt_core::W3cFEffect::OwnerPutsSecondOrBottom { slot: 0 })]);
            },
        ),
        _ => None,
    }
}

pub const W5_SD_SCRIPTED: &[&str] = &[
    "Sapling Nursery",
    "The Ooze",
    "Ashling's Command",
    "Donatello's Technique",
    "Jennika's Technique",
    "Insectoid Exterminator",
    "Michelangelo, Game Master",
    "Lord Dregg, Insect Invader",
    "Foot Mystic",
    "Burning Curiosity",
    "Shredder's Technique",
    "Go Ninja Go",
    "Renet, Temporal Apprentice",
    "Thoughtweft Imbuer",
    "Temporal Cleansing",
];
