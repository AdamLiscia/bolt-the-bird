//! Cards push 4, core lane targets2: target tests (`Filter::w4c_p11`) and counters distributed among
//! targets or by choice. Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_targets2.rs.
//! Engine pieces: bolt-core/src/game/w4c_targets.rs (lane targets) and w4c_p11.rs (lane p11).
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cADo as Do, W3cAEffect, W3cAWho as W};
use bolt_core::game::w3c_e::W3cECards;
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::W4cP11Check as C;
use bolt_core::{
    LpNEffect, T8Effect, W4cTargetsAmong, W4cTargetsCount, W4cTargetsDivide, W4cTargetsEffect,
    W4cTargetsNumber, W4cTargetsRule,
};
use bolt_core::{
    W4cP4Count, W4cP4Effect, W4cP4From, W4cP4How, W4cP4HowMany, W4cP4Look, W4cP4Match as M, W4cP4Rest,
    W4cP4Take, W4cP4To, W4cP4Who,
};

/// "Any number of" and "up to X": this many slots, more than a game is likely to have targets for.
const MANY: u8 = 20;

/// "X target ...": the largest X a cost with {X} offers.
const MOST_X: u8 = 30;

const NO_RULE: W4cTargetsRule = W4cTargetsRule::NONE;

const X_TARGETS: W4cTargetsRule = W4cTargetsRule {
    exactly_x: true,
    ..NO_RULE
};

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn fx(e: W4cTargetsEffect) -> Effect {
    Effect::LaneW4cTargets(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// `f`, with these restrictions too.
const fn also(f: Filter, checks: &'static [C]) -> Filter {
    Filter { w4c_p11: checks, ..f }
}

fn with(f: Filter, w4c: W4cTargetsRule) -> Filter {
    Filter { w4c, ..f }
}

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn when(d: &mut CardDef, when: When, ability: Ability) {
    d.triggers.push(Trigger { when, ability });
}

/// "distribute [so many] +1/+1 counters among any number of target [f]".
fn distribute(f: Filter, divide: W4cTargetsDivide) -> Ability {
    let f = with(f, W4cTargetsRule { divide, ..NO_RULE });
    up_to(vec![f; MANY as usize], vec![Effect::DividedCounters])
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Target tests ----
        "Krile Baldesion" => s(
            &["Trace Aether — Whenever you cast a noncreature spell, you may return target creature card with mana value equal to that spell's mana value from your graveyard to your hand. Do this only once each turn."],
            |d, _| {
                let card = also(graveyard_cards(true, Controller::You), &[C::ManaValueEqualsAmount]);
                let effects =
                    vec![Effect::StopIfDoneThisTurn, Effect::MayContinue, Effect::MarkDoneThisTurn, Effect::Bounce(0)];
                on(d, When::YouCastNoncreature, vec![card], effects);
            },
        ),
        "Tato Farmer" => s(
            &[
                "Landfall — Whenever a land you control enters, you may get two rad counters.",
                "{T}: Put target land card in a graveyard that was milled this turn onto the battlefield tapped under your control.",
            ],
            |d, _| {
                let rad = Effect::LaneLpN(LpNEffect::GetRad { who: Who::You, each_player: false, n: 2, trigger: 1 });
                may(d, When::LandYouControlEnters, vec![], vec![rad]);
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
                let any = graveyard_cards(false, Controller::Any);
                let land = Filter { w3ce: W3cECards::MilledThisTurn, ..also(any, &[C::Land]) };
                activated(d, "", true, vec![land], vec![Effect::ReanimateTapped(0)]);
            },
        ),
        "Plasma Caster" => s(
            &[
                "Equipped creature gets +1/+1.",
                "Whenever equipped creature attacks, you get {E}{E} .",
                "Pay {E}{E}: Choose target creature that's blocking equipped creature. Flip a coin. If you win the flip, exile the chosen creature. Otherwise, this Equipment deals 1 damage to it.",
                "Equip {2}",
            ],
            |d, _| {
                attached(d, false, 1, 1, Keywords::NONE);
                on(d, When::EquippedAttacks, vec![], vec![Effect::Energy(2)]);
                const WIN: &[Effect] = &[Effect::Exile(0)];
                const LOSE: &[Effect] = &[Effect::Damage { amount: 1, kicked: None, to: Recipient::Target(0) }];
                let flip = Effect::LaneW3cG(W3cGEffect::Flip { win: WIN, lose: LOSE });
                let n = activated(d, "", false, vec![also(CREATURE, &[C::BlockingEquipped])], vec![flip]);
                d.activated[n].lppa_energy = 2;
                equip(d, "{2}");
            },
        ),
        "Heliod's Intervention" => s(
            &["Choose one —", "• Destroy X target artifacts and/or enchantments.", "• Target player gains twice X life."],
            |d, _| {
                let mut destroy = Ability::new(
                    vec![with(ARTIFACT_OR_ENCHANTMENT, X_TARGETS); MOST_X as usize],
                    (0..MOST_X).map(Effect::Destroy).collect(),
                );
                destroy.min_targets = Some(0);
                const TWICE_X: N = N::Times(2, &N::X);
                let gain = Ability::new(vec![Filter::PLAYER], vec![run(TWICE_X, Do::GainLife(W::Slot(0)))]);
                modes(d, vec![destroy, gain]);
            },
        ),
        "Midnight Arsonist" => s(
            &["When this creature enters, destroy up to X target artifacts without mana abilities, where X is the number of Vampires you control."],
            |d, _| {
                let at_most = W4cTargetsCount::YouControl("Vampire");
                let artifact = with(also(ARTIFACT, &[C::NoManaAbilities]), W4cTargetsRule { at_most, ..NO_RULE });
                let ability = up_to(vec![artifact; MANY as usize], (0..MANY).map(Effect::Destroy).collect());
                when(d, When::Enters, ability);
            },
        ),
        "Dimension X Pizzasaur" => s(
            &[
                "When this creature enters, put two +1/+1 counters on target creature. When you do, destroy up to one target creature with mana value less than or equal to the number of counters among permanents you control.",
                "{2}, {T}, Sacrifice this creature: You gain 3 life and each opponent loses 3 life.",
            ],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![fx(W4cTargetsEffect::CountersThen { slot: 0, n: 2, trigger: 1 })]);
                let small = also(CREATURE, &[C::ManaValueAtMostYourCounters]);
                when(d, When::Never, up_to(vec![small], vec![Effect::Destroy(0)]));
                let lose = run(N::Fixed(3), Do::LoseLife(W::Opponents));
                let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }, lose]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Fiery Justice" => s(
            &["Fiery Justice deals 5 damage divided as you choose among any number of targets. Target opponent gains 5 life."],
            |d, _| {
                // The opponent is chosen first (the order targets are chosen in doesn't matter, CR
                // 601.2c), and may be dealt damage too (CR 115.3).
                let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
                let any = with(Filter::ANY, W4cTargetsRule { divide: W4cTargetsDivide::Fixed(5), ..NO_RULE });
                let mut targets = vec![opponent];
                targets.extend([any; 5]);
                let gain = Effect::GainLife { who: Who::TargetPlayer(0), n: 5 };
                let mut ability = Ability::new(targets, vec![fx(W4cTargetsEffect::DividedDamageFrom(1)), gain]);
                ability.min_targets = Some(1);
                d.spell = Some(ability);
            },
        ),
        "Spurnmage Advocate" => s(
            &["{T}: Return two target cards from an opponent's graveyard to their hand. Destroy target attacking creature."],
            |d, _| {
                let card = also(graveyard_cards(false, Controller::Opponent), &[C::SameGraveyard]);
                let attacker = Filter { attacking: true, ..CREATURE };
                let effects = vec![Effect::Bounce(0), Effect::Bounce(1), Effect::Destroy(2)];
                activated(d, "", true, vec![card, card, attacker], effects);
            },
        ),
        "Witch's Clinic" => s(&["{T}: Add {C}.", "{2}, {T}: Target commander gains lifelink until end of turn."], |d, _| {
            colorless(d);
            let lifelink = Effect::Grant { slot: 0, keywords: Keywords::LIFELINK };
            activated(d, "{2}", true, vec![also(PERMANENT, &[C::Commander])], vec![lifelink]);
        }),
        "Forge of Heroes" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Choose target commander that entered this turn. Put a +1/+1 counter on it if it's a creature and a loyalty counter on it if it's a planeswalker.",
            ],
            |d, _| {
                colorless(d);
                let commander = also(PERMANENT, &[C::Commander, C::EnteredThisTurn]);
                activated(d, "", true, vec![commander], vec![fx(W4cTargetsEffect::CounterByType(0))]);
            },
        ),
        "Suffer the Past" => s(
            &["Exile X target cards from target player's graveyard. For each card exiled this way, that player loses 1 life and you gain 1 life."],
            |d, _| {
                let card = also(graveyard_cards(false, Controller::Any), &[C::GraveyardOf(0)]);
                let mut targets = vec![Filter::PLAYER];
                targets.extend([with(card, X_TARGETS); MOST_X as usize]);
                let mut ability = Ability::new(targets, vec![fx(W4cTargetsEffect::ExileCardsDrain { player: 0, first: 1 })]);
                ability.min_targets = Some(1);
                d.spell = Some(ability);
            },
        ),
        "Curse of the Swine" => s(
            &["Exile X target creatures. For each creature exiled this way, its controller creates a 2/2 green Boar creature token."],
            |d, t| {
                let effect = fx(W4cTargetsEffect::ExileTargetsTokenEach(t.grown("boar_2_2_green")));
                let mut ability = Ability::new(vec![with(CREATURE, X_TARGETS); MOST_X as usize], vec![effect]);
                ability.min_targets = Some(0);
                d.spell = Some(ability);
            },
        ),
        "Guff Rewrites History" => s(
            &["For each player, choose target nonenchantment, nonland permanent that player controls. Those permanents' owners shuffle them into their libraries. Each player who controlled one of those permanents exiles cards from the top of their library until they exile a nonland card, then puts the rest on the bottom of their library in a random order. Each player may cast the nonland card they exiled without paying its mana cost."],
            |d, _| {
                // One target per player who has one, as Blatant Thievery.
                let f = also(PERMANENT, &[C::Not(&C::Enchantment), C::Not(&C::Land)]);
                let effect = fx(W4cTargetsEffect::ShuffleAwayThenFreeCasts);
                let mut ability = Ability::new(per_player(f, bolt_core::LpPdSlot::Each), vec![effect]);
                ability.min_targets = Some(1);
                d.spell = Some(ability);
            },
        ),
        // Lane p4's look, with looks2's total mana value: X is the sacrificed artifact's.
        "Smelting Vat" => s(
            &["{1}, {T}, Sacrifice another artifact: Reveal the top eight cards of your library. Put up to two noncreature artifact cards with total mana value less than or equal to the sacrificed artifact's mana value from among them onto the battlefield and the rest on the bottom of your library in a random order."],
            |d, _| {
                const SMALL: M = M::All(&[M::Artifact, M::Not(&M::Creature), M::ManaValueAtMost(W4cP4Count::X)]);
                const TWO: W4cP4HowMany = W4cP4HowMany::UpToTotalManaValue(2, W4cP4Count::X);
                const LOOK: &W4cP4Look = &W4cP4Look {
                    who: W4cP4Who::You,
                    from: W4cP4From::Top(W4cP4Count::Fixed(8)),
                    how: W4cP4How::Reveal,
                    takes: &[W4cP4Take::new(TWO, SMALL, W4cP4To::Battlefield)],
                    rest: W4cP4Rest::BottomRandom,
                };
                let n = activated(d, "{1}", true, vec![], vec![Effect::LaneW4cP4(W4cP4Effect::Look(LOOK))]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
                d.activated[n].x_from_victim_mana_value = true;
            },
        ),
        // ---- Distributed counters ----
        "Elusive Otter // Grove's Bounty" => s(
            &[
                "Prowess",
                "Creatures with power less than this creature's power can't block it.",
                "Omen: Distribute X +1/+1 counters among any number of target creatures you control.",
            ],
            |d, _| {
                on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
                d.not_blocked_by_lesser_power = true;
                omen(d, distribute(YOUR_CREATURE, W4cTargetsDivide::X));
                d.adventure = true;
            },
        ),
        "Numa, Joraga Chieftain" => s(
            &[
                "At the beginning of combat on your turn, you may pay {X}{X}. When you do, distribute X +1/+1 counters among any number of target Elves.",
                "Partner",
            ],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![], vec![fx(W4cTargetsEffect::MayPayTwiceXThen(1))]);
                let elf = Filter { subtype: Some("Elf"), ..PERMANENT };
                when(d, When::Never, distribute(elf, W4cTargetsDivide::X));
            },
        ),
        "Stumpsquall Hydra" => s(
            &["When this creature enters, distribute X +1/+1 counters among it and any number of commanders."],
            |d, _| {
                let (among, n) = (W4cTargetsAmong::SourceAndCommanders, W4cTargetsNumber::X);
                on(d, When::Enters, vec![], vec![fx(W4cTargetsEffect::Distribute { among, n, may: false })]);
            },
        ),
        "Vastwood Hydra" => s(
            &[
                "This creature enters with X +1/+1 counters on it.",
                "When this creature dies, you may distribute a number of +1/+1 counters equal to the number of +1/+1 counters on this creature among any number of creatures you control.",
            ],
            |d, _| {
                d.enters_with_x_counters = true;
                let (among, n) = (W4cTargetsAmong::YourCreatures, W4cTargetsNumber::LastPlusCountersOnSource);
                on(d, When::Dies, vec![], vec![fx(W4cTargetsEffect::Distribute { among, n, may: true })]);
            },
        ),
        "Lathiel, the Bounteous Dawn" => s(
            &["At the beginning of each end step, if you gained life this turn, distribute up to that many +1/+1 counters among any number of other target creatures."],
            |d, _| {
                let mut ability = distribute(Filter { other: true, ..CREATURE }, W4cTargetsDivide::UpToLifeGained);
                ability.condition = Some(Condition::YouGainedLifeThisTurn);
                when(d, When::EndStep { your_turn_only: false }, ability);
            },
        ),
        "Yannik, Scavenging Sentinel" => s(
            &[
                "Partner with Nikara, Lair Scavenger",
                "When Yannik enters, exile another creature you control until Yannik leaves the battlefield. When you do, distribute X +1/+1 counters among any number of target creatures, where X is the exiled creature's power.",
            ],
            |d, _| {
                // Partner with as Timin, Youthful Geist's: the target player searches their own library.
                let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Nikara, Lair Scavenger"]), to: SearchTo::Hand };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                on(d, When::Enters, vec![], vec![fx(W4cTargetsEffect::ExileAnotherUntilLeavesThen(2))]);
                when(d, When::Never, distribute(CREATURE, W4cTargetsDivide::Amount));
            },
        ),
        _ => None,
    }
}

pub const W4_C_TARGETS2_SCRIPTED: &[&str] = &[
    "Krile Baldesion",
    "Tato Farmer",
    "Plasma Caster",
    "Heliod's Intervention",
    "Midnight Arsonist",
    "Dimension X Pizzasaur",
    "Fiery Justice",
    "Spurnmage Advocate",
    "Witch's Clinic",
    "Forge of Heroes",
    "Suffer the Past",
    "Smelting Vat",
    "Curse of the Swine",
    "Guff Rewrites History",
    "Elusive Otter // Grove's Bounty",
    "Numa, Joraga Chieftain",
    "Stumpsquall Hydra",
    "Vastwood Hydra",
    "Lathiel, the Bounteous Dawn",
    "Yannik, Scavenging Sentinel",
];
