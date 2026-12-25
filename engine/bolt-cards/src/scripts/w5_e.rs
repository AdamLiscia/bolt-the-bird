//! Cards push 5, lane E: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_e.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cIf};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{LpPaEffect, LpPdEffect, W3cEEffect, W3cHCount, W4cP910Effect as P9Effect};
use bolt_core::{W3cDAmount, W3cDEffect, W3cDSpells, W3cHEffect, W3cHFrom, W3cHKinds, W3cHSet};
use bolt_core::{W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const YOUR_LAND: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    lands: true,
    controller: Controller::You,
    ..Filter::ANY
};

/// A branch's effects, kept for the life of the card pool (`W3cBEffect` is `Copy`).
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

fn cond(c: W3cBCond) -> &'static W3cBCond {
    Box::leak(Box::new(c))
}

/// "If `c`, `then`. Otherwise, `otherwise`." (game/w3c_b.rs)
fn when(c: W3cBCond, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: cond(c),
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

/// "`who` may `act`. If they do, `then`. If they don't, `otherwise`." (game/w3c_b.rs)
fn may_act(who: W3cBWho, act: W3cBAct, then: Vec<Effect>, otherwise: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::May {
        who,
        act,
        then: fx(then),
        otherwise: fx(otherwise),
    })
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

/// Earthbend `n` on target slot `slot`; `earthbend_return` must be called once after the card's other
/// triggers (as Badgermole).
fn earthbend(slot: u8, n: u8) -> Effect {
    Effect::LaneLpPa(LpPaEffect::Earthbend { slot, n })
}

/// Earthbend's "When it dies or is exiled, return it to the battlefield tapped" (as Badgermole).
fn earthbend_return(d: &mut CardDef) {
    d.lp_pa.earthbend_return_trigger = Some(d.triggers.len());
    on(
        d,
        When::Never,
        vec![],
        vec![Effect::LaneLpPa(LpPaEffect::ReturnExtraTapped)],
    );
}

/// "Station" (CR 702.184): the player names the creature to tap; an artifact creature at `at` or more
/// charge counters (as w3_s10's).
fn station(d: &mut CardDef, at: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::KindCountersSelfAmount]);
    d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
    d.activated[n].sorcery = true;
    d.activated[n].amount_from_victim_power = true;
    d.station_creature_at = at;
}

/// "At the beginning of your end step, if you gained life this turn, create a Blood token."
fn blood_end_step(d: &mut CardDef, t: &Tokens) {
    let end = When::EndStep { your_turn_only: true };
    conditional(
        d,
        end,
        Condition::YouGainedLifeThisTurn,
        vec![],
        vec![token(t.blood, 1)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Ward—discard as Scavenger Regent; "unless" as a lane-B branch, checked on resolution.
        "Tragedy Feaster" => s(
            &[
                "Ward—Discard a card.",
                "Infusion — At the beginning of your end step, sacrifice a permanent unless you gained life this turn.",
            ],
            |d, _| {
                d.ward_discard = true;
                let gained = cond(W3cBCond::Holds(Condition::YouGainedLifeThisTurn));
                let sac = Effect::SacrificePermanents { who: Who::You, n: 1 };
                let unless = when(W3cBCond::Not(gained), vec![sac], vec![]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![unless]);
            },
        ),
        "Exdeath, Void Warlock // Neo Exdeath, Dimension's End" => s(
            &[
                "When Exdeath enters, you gain 3 life.",
                "At the beginning of your end step, if there are six or more permanent cards in your graveyard, transform Exdeath.",
                "Back: Neo Exdeath's power is equal to the number of permanent cards in your graveyard.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![gain(3)]);
                let six = Condition::W3cC(W3cIf::PermanentCardsInYourGraveyard(6));
                conditional(d, When::EndStep { your_turn_only: true }, six, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Neo Exdeath");
                let permanent = What {
                    land: true,
                    creature: true,
                    artifact: true,
                    enchantment: true,
                    planeswalker: true,
                    battle: true,
                    ..What::ANY
                };
                b.subsystems.w3c_a.cda = Some((Some(N::Cards(W::You, permanent)), None));
            },
        ),
        // As Riveteers Charm's first mode.
        "Break Under Pressure" => s(
            &["Target opponent sacrifices a creature or planeswalker with the greatest mana value among creatures and planeswalkers they control. You gain 2 life."],
            |d, _| {
                let sacrifice = Effect::LaneW3cE(W3cEEffect::SacrificesGreatestMv { slot: 0 });
                spell(d, vec![OPPONENT], vec![sacrifice, gain(2)]);
            },
        ),
        // Date Night as Tectonic Giant's mode; "one or two target creatures" as Opera Love Song.
        "Heroes' Hangout" => s(
            &[
                "Choose one —",
                "• Date Night — Exile the top two cards of your library. Choose one of them. Until the end of your next turn, you may play that card.",
                "• Patrol Night — One or two target creatures each get +1/+0 and gain first strike until end of turn.",
            ],
            |d, _| {
                let date = Effect::LaneW4cP910(P9Effect::ExileTopChooseOneUntilEndOfYourNextTurn(2));
                let pump = |slot| Effect::Pump { slot, power: 1, toughness: 0 };
                let strike = |slot| Effect::Grant { slot, keywords: Keywords::FIRST_STRIKE };
                let mut two = Ability::new(vec![CREATURE, CREATURE], vec![pump(0), strike(0), pump(1), strike(1)]);
                two.min_targets = Some(1);
                modes(d, vec![Ability::new(vec![], vec![date]), two]);
            },
        ),
        // As Diresight (surveil orders the kept cards: game/w3c_k.rs).
        "Risky Research" => s(&["Surveil 2, then draw two cards. You lose 2 life."], |d, _| {
            spell(d, vec![], vec![Effect::Surveil { n: 2 }, draw(2), Effect::LoseLife { who: Who::You, n: 2 }])
        }),
        // The token as Arnim Zola's; the count as its activation condition.
        "HYDRA Troopers" => s(
            &["When this creature enters, create a tapped 2/1 black Villain creature token with menace if there are two or more creature cards in your graveyard. Otherwise, mill two cards."],
            |d, t| {
                let villain = Effect::LaneLpPd(LpPdEffect::CreateTapped { def: t.grown("villain_2_1_black_menace") });
                let two = W3cBCond::Holds(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(2));
                let mill = Effect::Mill { who: Who::You, n: 2 };
                on(d, When::Enters, vec![], vec![when(two, vec![villain], vec![mill])]);
            },
        ),
        "Thoughtweft Charge" => s(
            &["Target creature gets +3/+3 until end of turn. If a creature entered the battlefield under your control this turn, draw a card."],
            |d, _| {
                let entered = Condition::W3cHAtLeast(W3cHCount::CreaturesEnteredUnderYouThisTurn, 1);
                let pump = Effect::Pump { slot: 0, power: 3, toughness: 3 };
                spell(d, vec![CREATURE], vec![pump, when(W3cBCond::Holds(entered), vec![draw(1)], vec![])]);
            },
        ),
        // "Sacrifice two Blood tokens" as Savvy Hunter's two Foods (Blood is only ever a token).
        "Restless Bloodseeker // Bloodsoaked Reveler" => s(
            &[
                "At the beginning of your end step, if you gained life this turn, create a Blood token.",
                "Sacrifice two Blood tokens: Transform this creature. Activate only as a sorcery.",
                "Back: At the beginning of your end step, if you gained life this turn, create a Blood token.",
                "Back: {4}{B}: Each opponent loses 2 life and you gain 2 life.",
            ],
            |d, t| {
                blood_end_step(d, t);
                let n = activated(d, "", false, vec![], vec![Effect::TransformSelf]);
                d.activated[n].sacrifice_subtype = Some("Blood");
                d.activated[n].sacrifice_subtype_count = 2;
                d.activated[n].sorcery = true;
                let b = d.back.as_mut().expect("Bloodsoaked Reveler");
                blood_end_step(b, t);
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 2 }, gain(2)];
                activated(b, "{4}{B}", false, vec![], drain);
            },
        ),
        "Toph, the Blind Bandit" => s(
            &["When Toph enters, earthbend 2.", "Toph's power is equal to the number of +1/+1 counters on lands you control."],
            |d, _| {
                on(d, When::Enters, vec![YOUR_LAND], vec![earthbend(0, 2)]);
                earthbend_return(d);
                d.subsystems.w3c_a.cda = Some((Some(N::Total(Stat::PlusCounters, W::You, What::LAND)), None));
            },
        ),
        // "Unless its controller pays" as Erratic Portal, with the "If they do" as its branch.
        "Divert Disaster" => s(
            &["Counter target spell unless its controller pays {2}. If they do, you create a Lander token."],
            |d, t| {
                let two = W3cBAct::PayMana(ManaCost::parse("{2}").expect("a mana cost"));
                let unless = may_act(W3cBWho::ControllerOfSlot(0), two, vec![token(t.lander, 1)], vec![Effect::Counter(0)]);
                spell(d, vec![SPELL], vec![unless]);
            },
        ),
        "Warmaker Gunship" => s(
            &[
                "When this Spacecraft enters, it deals damage equal to the number of artifacts you control to target creature an opponent controls.",
                "Station",
                "6+ | Flying",
            ],
            |d, _| {
                let hit = W3cAEffect::Run(N::Permanents(W::You, What::ARTIFACT), Do::Damage(To::Slot(0))).effect();
                on(d, When::Enters, vec![OPP_CREATURE], vec![hit]);
                station(d, 6);
                d.keywords = d.keywords.with(Keywords::FLYING);
            },
        ),
        // Lane p2's "gain [ability]" until end of turn, as Strength of Will.
        "Root Manipulation" => s(
            &["Until end of turn, creatures you control get +2/+2 and gain menace and \"Whenever this creature attacks, you gain 1 life.\""],
            |d, _| {
                let to = W4cP2To::Each(W4cP2Who::YOUR_CREATURES);
                let pump = Effect::LaneW4cP2(W4cP2Effect::Pump { to, power: 2, toughness: 2, keywords: Keywords::MENACE });
                let life = W4cP2Gives::trigger(When::Attacks, vec![], vec![gain(1)]);
                d.mana_ext.w4c_p2.gifts.push(("Root Manipulation", life));
                let give = Effect::LaneW4cP2(W4cP2Effect::Give { to, gift: "Root Manipulation", until: W4cP2Until::EndOfTurn });
                spell(d, vec![], vec![pump, give]);
            },
        ),
        // Lane A's counters on each creature, the group fixed as it starts (CR 611.2c).
        "Darkness Descends" => s(&["Put two -1/-1 counters on each creature."], |d, _| {
            let each = W3cAEffect::Run(N::Fixed(2), Do::MinusCounters(On::Each(W::Everyone, What::CREATURE))).effect();
            spell(d, vec![], vec![each]);
        }),
        // Per opponent, up to one target, as Havoc Eater; X counted for each as lane A's.
        "Hapatra, the Desert Fang" => s(
            &["When Hapatra enters, for each opponent, put X -1/-1 counters on up to one target creature that player controls, where X is the greatest mana value among cards in your graveyard."],
            |d, _| {
                let x = N::GreatestCard(Stat::ManaValue, W::You, What::ANY);
                let put = per_slot(OPP_CREATURE, |k| W3cAEffect::Run(x, Do::MinusCounters(On::Slot(k))).effect());
                let targets = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(targets, put) });
            },
        ),
        // Stun as Baloth Prime; "during your turn" as Skilled Battlecarver.
        "Tonberry" => s(
            &[
                "This creature enters tapped with a stun counter on it.",
                "Chef's Knife — During your turn, this creature has first strike and deathtouch.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana_ext.w4c_p910.enters_with_stun = 1;
                static_on(d, Scope::This, true, Keywords::FIRST_STRIKE.with(Keywords::DEATHTOUCH));
            },
        ),
        // As Reaping Willow; the kind removed is the player's (`Decision::W3cPRemoveCounter`).
        "Loch Mare" => s(
            &[
                "This creature enters with three -1/-1 counters on it.",
                "{1}{U}, Remove a counter from this creature: Draw a card.",
                "{2}{U}, Remove two counters from this creature: Tap target creature. Put a stun counter on it.",
            ],
            |d, _| {
                d.mana_ext.enters_with_minus_counters = 3;
                let n = activated(d, "{1}{U}", false, vec![], vec![draw(1)]);
                d.activated[n].remove_counters_self = 1;
                let n = activated(d, "{2}{U}", false, vec![CREATURE], vec![Effect::TapAndStun(0)]);
                d.activated[n].remove_counters_self = 2;
            },
        ),
        // Chapter II as Rowan's turn-long reduction (lane D); "if you do" as a lane-B choice.
        "Armor Wars" => s(
            &[
                "I — You may draw a card for each artifact you control. If you do, each opponent draws a card.",
                "II — Artifact spells you cast this turn cost {1} less to cast.",
                "III — This Saga deals X damage to target opponent, where X is the greatest mana value among artifacts you control.",
            ],
            |d, _| {
                let yours = W3cAEffect::Run(N::Permanents(W::You, What::ARTIFACT), Do::Draw(W::You)).effect();
                let theirs = Effect::Draw { who: Who::EachOpponent, n: 1 };
                let one = may_act(W3cBWho::You, W3cBAct::Choose, vec![yours, theirs], vec![]);
                chapter(d, 1, Ability::new(vec![], vec![one]));
                let less = W3cDEffect::SpellsThisTurnLess {
                    spells: W3cDSpells::Artifact,
                    amount: W3cDAmount::Flat(1),
                    next: false,
                    fixed: true,
                };
                chapter(d, 2, Ability::new(vec![], vec![Effect::LaneW3cD(less)]));
                let x = N::Greatest(Stat::ManaValue, W::You, What::ARTIFACT);
                let hit = W3cAEffect::Run(x, Do::Damage(To::Slot(0))).effect();
                chapter(d, 3, Ability::new(vec![OPPONENT], vec![hit]));
            },
        ),
        // The threshold check is a lane-B branch after the surveil, as the trigger resolves.
        "Eye of Jace" => s(
            &["At the beginning of your upkeep, surveil 1. Then if there are seven or more cards in your graveyard, sacrifice this artifact, it deals 2 damage to each opponent, and you gain 2 life."],
            |d, _| {
                let then = vec![Effect::SacrificeSource, damage(2, Recipient::EachOpponent), gain(2)];
                let seven = when(W3cBCond::Holds(Condition::Threshold), then, vec![]);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }, seven]);
            },
        ),
        // Lane H's "remove a counter from" one of a set, the player's choice, then "if you do".
        "Mister Hyde, Monster Within" => s(
            &[
                "At the beginning of your upkeep, choose one —",
                "• Put a +1/+1 counter on Mister Hyde.",
                "• Remove a counter from a creature you control. If you do, draw a card.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let yours: &'static Filter = Box::leak(Box::new(YOUR_CREATURE));
                let remove = Effect::LaneW3cH(W3cHEffect::Remove {
                    from: W3cHFrom::Among(W3cHSet::Filter(yours)),
                    kinds: W3cHKinds::Any,
                    n: 1,
                    up_to: false,
                });
                let then = Effect::LaneW3cH(W3cHEffect::If {
                    count: W3cHCount::Removed,
                    at_least: 1,
                    then: fx(vec![draw(1)]),
                    otherwise: &[],
                });
                let grow = Effect::LaneW3cH(W3cHEffect::Put { on: W3cHFrom::Source, kind: W3cHKinds::PLUS, n: 1 });
                let modes = vec![Ability::new(vec![], vec![grow]), Ability::new(vec![], vec![remove, then])];
                on_modal(d, When::Upkeep { your_turn_only: true }, None, modes);
            },
        ),
        // Persist as Cauldron of Souls' gift; "any number" of counters as lane H's up-to removal.
        "Rhys, the Evermore" => s(
            &[
                "When Rhys enters, another target creature you control gains persist until end of turn.",
                "{W}, {T}: Remove any number of counters from target creature you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let persist = W4cP2Gives::trigger(When::Dies, vec![], vec![Effect::Persist]);
                d.mana_ext.w4c_p2.gifts.push(("Rhys, the Evermore", persist));
                let to = W4cP2To::Slot(0);
                let gains = Effect::LaneW4cP2(W4cP2Effect::Give { to, gift: "Rhys, the Evermore", until: W4cP2Until::EndOfTurn });
                on(d, When::Enters, vec![Filter { other: true, ..YOUR_CREATURE }], vec![gains]);
                // Cap: 255 counters (lane H's count is a u8), far beyond any board.
                let strip = Effect::LaneW3cH(W3cHEffect::Remove { from: W3cHFrom::Slot(0), kinds: W3cHKinds::Any, n: u8::MAX, up_to: true });
                let n = activated(d, "{W}", true, vec![YOUR_CREATURE], vec![strip]);
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W5_E_SCRIPTED: &[&str] = &[
    "Tragedy Feaster",
    "Exdeath, Void Warlock // Neo Exdeath, Dimension's End",
    "Break Under Pressure",
    "Heroes' Hangout",
    "Risky Research",
    "HYDRA Troopers",
    "Thoughtweft Charge",
    "Restless Bloodseeker // Bloodsoaked Reveler",
    "Toph, the Blind Bandit",
    "Divert Disaster",
    "Warmaker Gunship",
    "Root Manipulation",
    "Darkness Descends",
    "Hapatra, the Desert Fang",
    "Tonberry",
    "Loch Mare",
    "Armor Wars",
    "Eye of Jace",
    "Mister Hyde, Monster Within",
    "Rhys, the Evermore",
];
