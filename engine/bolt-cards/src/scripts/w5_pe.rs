//! Cards push 5, lane PE: Commander precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_pe.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho, W3cIf, W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cAStat, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::LpGuCost;
use bolt_core::W4cMassAct as Act;
use bolt_core::W4cMassEffect as Mass;
use bolt_core::W4cMassKind::Creature;
use bolt_core::W4cMassTest::{NamedLikeSlot, OneOf};
use bolt_core::W4cMassWho::Everyone;
use bolt_core::W4cP910When as P9When;

/// "Basic landcycling {2}", as Sylvan Reclamation's (w3_s3). The search's "reveal" isn't modelled.
fn basic_landcycling(d: &mut CardDef) {
    let n = activated(
        d,
        "{2}",
        false,
        vec![],
        vec![search(SearchFor::BasicLand, SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
}

/// "Suspend N—{cost}" (CR 702.62), as Rift Sower's (w3_d15).
fn suspend(d: &mut CardDef, n: u8, cost: &str) {
    let i = activated(d, cost, false, vec![], vec![Effect::SuspendSource(n)]);
    d.activated[i].plot = true;
    d.activated[i].sorcery = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // A modal "becomes tapped" trigger; Zimone's optional land drop, Brought Back's tapped return.
        "Scaretiller" => s(
            &[
                "Whenever this creature becomes tapped, choose one —",
                "• You may put a land card from your hand onto the battlefield tapped.",
                "• Return target land card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let from_hand = Ability::new(vec![], vec![Effect::MayPutLandFromHandTapped]);
                let from_yard = Ability::new(vec![land], vec![Effect::ReanimateTapped(0)]);
                on_modal(d, When::BecomesTapped, None, vec![from_hand, from_yard]);
            },
        ),
        // Tear Asunder's kicker; lane A's last-known mana value of the destroyed target. The two
        // targets are separate "target" words, so one artifact creature may be both (CR 115.3).
        "Orim's Thunder" => s(
            &[
                "Kicker {R}",
                "Destroy target artifact or enchantment. If this spell was kicked, it deals damage equal to that permanent's mana value to target creature.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{R}");
                let destroy = W3cAEffect::Destroy(W3cAOn::Slot(0)).effect();
                spell(d, vec![ARTIFACT_OR_ENCHANTMENT], vec![destroy]);
                let mv = W3cACount::Slot(0, W3cAStat::ManaValue);
                let burn = W3cAEffect::Run(mv, W3cADo::Damage(W3cATo::Slot(1))).effect();
                d.kicked_spell = Some(Ability::new(vec![ARTIFACT_OR_ENCHANTMENT, CREATURE], vec![destroy, burn]));
            },
        ),
        // Lane A: the hand counted once, then that many draws and that many discards (the player
        // picks). Cap: with fewer cards in the library than that, it still discards the full count
        // (the player has drawn from an empty library and loses at the next check anyway).
        "Ancient Excavation" => s(
            &[
                "Draw cards equal to the number of cards in your hand, then discard a card for each card drawn this way.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                let keep = W3cAEffect::Keep(W3cACount::Hand(W3cAWho::You)).effect();
                let draw = W3cAEffect::Run(W3cACount::Kept, W3cADo::Draw(W3cAWho::You)).effect();
                let discard = W3cAEffect::Run(W3cACount::Kept, W3cADo::Discard(W3cAWho::You)).effect();
                spell(d, vec![], vec![keep, draw, discard]);
                basic_landcycling(d);
            },
        ),
        // Bestow (CR 702.103) as Chromanticore's.
        "Celestial Archon" => s(
            &["Bestow {5}{W}{W}", "Enchanted creature gets +4/+4 and has flying and first strike."],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{5}{W}{W}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                attached(d, false, 4, 4, Keywords::FLYING.with(Keywords::FIRST_STRIKE));
            },
        ),
        // Lane mass's "the target, or a permanent with the same name" (Echoing Truth), creatures only.
        "Sever the Bloodline" => s(
            &["Exile target creature and all other creatures with the same name as that creature.", "Flashback {5}{B}{B}"],
            |d, _| {
                let same = Effect::LaneW4cMass(Mass::All {
                    who: Everyone,
                    tests: &[OneOf(&[Creature]), NamedLikeSlot(0)],
                    acts: &[Act::Exile],
                });
                spell(d, vec![CREATURE], vec![same]);
                d.flashback = ManaCost::parse("{5}{B}{B}");
            },
        ),
        // The Gold Saucer's two-artifact sacrifice (the player names both).
        "Sai, Master Thopterist" => s(
            &[
                "Whenever you cast an artifact spell, create a 1/1 colorless Thopter artifact creature token with flying.",
                "{1}{U}, Sacrifice two artifacts: Draw a card.",
            ],
            |d, t| {
                on(d, When::YouCastArtifact, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
                let n = activated(d, "{1}{U}", false, vec![], vec![draw(1)]);
                d.lp_gu.named_cost = Some((n, LpGuCost::SacrificeArtifacts(2)));
            },
        ),
        // The mode is chosen as it's activated (CR 700.2): one ability per mode, with the whole cost.
        "Phoenix Down" => s(
            &[
                "{1}{W}, {T}, Exile this artifact: Choose one —",
                "• Return target creature card with mana value 4 or less from your graveyard to the battlefield tapped.",
                "• Exile target Skeleton, Spirit, or Zombie.",
            ],
            |d, _| {
                let card = Filter { max_mana_value: Some(4), ..graveyard_cards(true, Controller::You) };
                let undead = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtypes_any: &["Skeleton", "Spirit", "Zombie"],
                    controller: Controller::Any,
                    ..Filter::ANY
                };
                for (targets, effect) in [(vec![card], Effect::ReanimateTapped(0)), (vec![undead], Effect::Exile(0))] {
                    let n = activated(d, "{1}{W}", true, targets, vec![effect]);
                    d.activated[n].exile_self = true;
                }
            },
        ),
        // Lane A's destroy, then the last-known power, toughness and controller of that creature.
        // Cap: lane A's sum counts a negative power as 0 (a -2/5 creature costs 5 life, not 3).
        "Phthisis" => s(
            &[
                "Destroy target creature. Its controller loses life equal to its power plus its toughness.",
                "Suspend 5—{1}{B}",
            ],
            |d, _| {
                let destroy = W3cAEffect::Destroy(W3cAOn::Slot(0)).effect();
                let total = W3cACount::Sum(&[W3cACount::Slot(0, W3cAStat::Power), W3cACount::Slot(0, W3cAStat::Toughness)]);
                let lose = W3cAEffect::Run(total, W3cADo::LoseLife(W3cAWho::Slot(0))).effect();
                spell(d, vec![CREATURE], vec![destroy, lose]);
                suspend(d, 5, "{1}{B}");
            },
        ),
        // ---- Round 2 ----
        // The Planechase vote as Path of the Animist's (no planar deck: it changes nothing, so it
        // isn't asked).
        "Path of the Enigma" => s(
            &[
                "Target player draws four cards.",
                "Will of the Planeswalkers \u{2014} Starting with you, each player votes for planeswalk or chaos. If planeswalk gets more votes, planeswalk. If chaos gets more votes or the vote is tied, chaos ensues.",
            ],
            |d, _| {
                spell(d, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 4 }]);
            },
        ),
        // Lane A: a counter on each other permanent you control with either subtype.
        "Vodalian Wave-Knight" => s(
            &["Whenever you draw a card, put a +1/+1 counter on each other Merfolk and/or Knight you control."],
            |d, _| {
                let them = W3cAOn::Each(W3cAWho::You, W3cAWhat { other: true, ..W3cAWhat::sub(&["Merfolk", "Knight"]) });
                let grow = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::Counters(them)).effect();
                on(d, When::YouDraw, vec![], vec![grow]);
            },
        ),
        // Lane A's pump of the other attacking fliers you control, fixed as it resolves.
        "Steel-Plume Marshal" => s(
            &["Whenever this creature attacks, other attacking creatures you control with flying get +2/+2 until end of turn."],
            |d, _| {
                let fliers = W3cAWhat { other: true, attacking: true, keywords: Some(Keywords::FLYING), ..W3cAWhat::CREATURE };
                let on_them = W3cAOn::Each(W3cAWho::You, fliers);
                let pump = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::Pump { on: on_them, power: 2, toughness: 2 }).effect();
                on(d, When::Attacks, vec![], vec![pump]);
            },
        ),
        // Lane C's "another legendary creature you control enters"; players-only combat damage.
        "Gimli of the Glittering Caves" => s(
            &[
                "Whenever another legendary creature you control enters, put a +1/+1 counter on Gimli.",
                "Whenever Gimli deals combat damage to a player, create a Treasure token.",
            ],
            |d, t| {
                let legend = W3cWhich { other: true, legendary: true, yours: Some(true), ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::Enters(legend)), vec![], vec![Effect::CountersSelf { n: 1 }]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![treasure]);
            },
        ),
        // ------------------------------------------------------------------ park harvest
        // Weirding Wood's granted two-mana ability (w3_d8).
        "New Horizons" => s(
            &[
                "Enchant land",
                "When this Aura enters, put a +1/+1 counter on target creature you control.",
                "Enchanted land has \"{T}: Add two mana of any one color.\"",
            ],
            |d, _| {
                d.aura = true;
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                d.spell = Some(Ability::new(vec![land], vec![]));
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::AddManaOneColor(2)]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
            },
        ),
        // Isolation Cell's opponent-casts-a-creature trigger (w4_c_p910).
        "Sam Kirk, Xenoanthropologist" => s(&["Whenever an opponent casts a creature spell, investigate."], |d, t| {
            let when = When::W4cP910(P9When::OpponentCastsCreatureSpell);
            on(d, when, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        // Surveil 2 orders the kept cards (core lane K); Squee's upkeep-in-graveyard trigger with
        // lane B's "you may pay 1 life. If you do".
        "Master of Death" => s(
            &[
                "When this creature enters, surveil 2.",
                "At the beginning of your upkeep, if this card is in your graveyard, you may pay 1 life. If you do, return it to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
                let pay = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::PayLife(1),
                    then: &[Effect::ReturnSelfToHand],
                    otherwise: &[],
                });
                on(d, When::LpAYourUpkeepInGraveyard, vec![], vec![pay]);
            },
        ),
        // Securitron Squadron's creature-token trigger (w3_c_f); Populate as Trostani's.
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
        // Lane P910's "whenever you sacrifice" once each turn; Jarad's sacrificed creature's power.
        "Dina, Essence Brewer" => s(
            &[
                "Whenever you sacrifice a creature, draw a card. This ability triggers only once each turn.",
                "{2}, {T}, Sacrifice another creature: You gain X life and put X +1/+1 counters on target creature you control, where X is the sacrificed creature's power.",
            ],
            |d, _| {
                let when = P9When::YouSacrifice { creature: true, subtypes: &[], once_each_turn: true };
                on(d, When::W4cP910(when), vec![], vec![draw(1)]);
                let fx = vec![Effect::GainLifeAmount, Effect::CountersAmount(0)];
                let n = activated(d, "{2}", true, vec![YOUR_CREATURE], fx);
                d.activated[n].sacrifice_other_creature = true;
                d.activated[n].amount_from_victim_power = true;
            },
        ),
        // Gray and Adira's noncreature-spell condition (w3_c_c); Trostani Discordant's end step.
        "Alicia Masters, Skilled Sculptor" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, create a Treasure token.",
                "Sense the Good \u{2014} At the beginning of your end step, each player gains control of all creatures they own.",
            ],
            |d, t| {
                let cast = Condition::W3cC(W3cIf::CastNoncreatureThisTurn);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                conditional(d, When::BeginCombatYourTurn, cast, vec![], vec![treasure]);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::CreaturesToOwners]);
            },
        ),
        // Lane P910's attacks-alone trigger, the attacker in slot 0; Sun Titan's return.
        "Squall, SeeD Mercenary" => s(
            &[
                "Rough Divide \u{2014} Whenever a creature you control attacks alone, it gains double strike until end of turn.",
                "Whenever Squall deals combat damage to a player, return target permanent card with mana value 3 or less from your graveyard to the battlefield.",
            ],
            |d, _| {
                let alone = When::W4cP910(P9When::AttacksAlone { what: bolt_core::W4cP910What::Any, or_this: false });
                let that = Filter { triggering: true, ..CREATURE };
                on(d, alone, vec![that], vec![Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE }]);
                let card = Filter { permanent_cards: true, max_mana_value: Some(3), ..graveyard_cards(false, Controller::You) };
                on(d, When::DealsCombatDamageToPlayer, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        _ => None,
    }
}

pub const W5_PE_SCRIPTED: &[&str] = &[
    "Scaretiller",
    "Orim's Thunder",
    "Ancient Excavation",
    "Celestial Archon",
    "Sever the Bloodline",
    "Sai, Master Thopterist",
    "Phoenix Down",
    "Phthisis",
    "Path of the Enigma",
    "Vodalian Wave-Knight",
    "Steel-Plume Marshal",
    "Gimli of the Glittering Caves",
    "New Horizons",
    "Sam Kirk, Xenoanthropologist",
    "Master of Death",
    "Nesting Dovehawk",
    "Dina, Essence Brewer",
    "Alicia Masters, Skilled Sculptor",
    "Squall, SeeD Mercenary",
];
