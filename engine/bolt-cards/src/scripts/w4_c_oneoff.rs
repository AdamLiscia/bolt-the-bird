//! Cards push 4, core lane oneoff: cards that needed an engine piece of their own
//! (bolt-core/src/game/w4c_oneoff.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_oneoff.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::{GrowPdEffect, W4cOneoffActivated, W4cOneoffCond, W4cOneoffEffect, W4cOneoffWhen};

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

fn oo(e: W4cOneoffEffect) -> Effect {
    Effect::LaneW4cOneoff(e)
}

/// Count on resolution, then do it.
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

pub(super) fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Strict Proctor" => s(
            &["Whenever a permanent entering causes a triggered ability to trigger, counter that ability unless its controller pays {2}."],
            |d, _| {
                let when = When::W4cOneoff(W4cOneoffWhen::EnteringCausesTrigger);
                on(d, when, vec![], vec![oo(W4cOneoffEffect::CounterTriggerUnlessPaysTwo)]);
            },
        ),
        "Keen Duelist" => s(
            &["At the beginning of your upkeep, you and target opponent each reveal the top card of your library. You each lose life equal to the mana value of the card revealed by the other player. You each put the card you revealed into your hand."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: true };
                on(d, upkeep, vec![OPPONENT], vec![oo(W4cOneoffEffect::RevealTopsWithSlot(0))]);
            },
        ),
        // The number is noted as it enters by the engine, for any permanent with `NoteLife`.
        "Sigarda's Splendor" => s(
            &[
                "As this enchantment enters, note your life total.",
                "At the beginning of your upkeep, draw a card if your life total is greater than or equal to the last noted life total for this enchantment. Then note your life total.",
                "Whenever you cast a white spell, you gain 1 life.",
            ],
            |d, _| {
                let note = vec![oo(W4cOneoffEffect::DrawIfLifeAtLeastNoted), oo(W4cOneoffEffect::NoteLife)];
                on(d, When::Upkeep { your_turn_only: true }, vec![], note);
                on(d, When::YouCastColor(0), vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Tiller Engine" => s(
            &[
                "Whenever a land you control enters tapped, choose one —",
                "• Untap that land.",
                "• Tap target nonland permanent an opponent controls.",
            ],
            |d, _| {
                let untap = Ability::new(vec![], vec![oo(W4cOneoffEffect::UntapEntered)]);
                let tap = Ability::new(vec![OPP_NONLAND], vec![Effect::Tap(0)]);
                on_modal(d, When::W4cOneoff(W4cOneoffWhen::LandYouControlEntersTapped), None, vec![untap, tap]);
            },
        ),
        "Reverse the Sands" => s(&["Redistribute any number of players' life totals."], |d, _| {
            spell(d, vec![], vec![oo(W4cOneoffEffect::RedistributeLife)]);
        }),
        "Armory Automaton" => s(
            &["Whenever this creature enters or attacks, you may attach any number of target Equipment to it."],
            |d, _| {
                let equipment = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    artifacts: true,
                    subtype: Some("Equipment"),
                    ..Filter::ANY
                };
                for when in [When::Enters, When::Attacks] {
                    // "Any number": more slots than there are ever Equipment on the battlefield.
                    let ability = up_to(vec![equipment; 30], vec![oo(W4cOneoffEffect::AttachTargetsToSource)]).optional();
                    d.triggers.push(Trigger { when, ability });
                }
            },
        ),
        "Joo Dee, One of Many" => s(
            &["{B}, {T}: Surveil 1. Create a token that's a copy of this creature, then sacrifice an artifact or creature. Activate only as a sorcery."],
            |d, _| {
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                let sacrifice = oo(W4cOneoffEffect::SacrificeArtifactOrCreature);
                let n = activated(d, "{B}", true, vec![], vec![Effect::Surveil { n: 1 }, copy, sacrifice]);
                d.activated[n].sorcery = true;
            },
        ),
        "Biovisionary" => s(
            &["At the beginning of the end step, if you control four or more creatures named Biovisionary, you win the game."],
            |d, _| {
                let four = Condition::W4cOneoffIf(W4cOneoffCond::CreaturesNamedAtLeast("Biovisionary", 4));
                conditional(d, When::EndStep { your_turn_only: false }, four, vec![], vec![Effect::WinTheGame]);
            },
        ),
        "Twilight Shepherd" => s(
            &[
                "When this creature enters, return to your hand all cards in your graveyard that were put there from the battlefield this turn.",
                "Persist",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![oo(W4cOneoffEffect::ReturnFromBattlefieldThisTurnToHand)]);
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        "Sidequest: Card Collection // Magicked Card" => s(
            &[
                "When this enchantment enters, draw three cards, then discard two cards.",
                "At the beginning of your end step, if eight or more cards are in your graveyard, transform this enchantment.",
                "Back: Crew 1",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(3), discard(2)]);
                let eight = Condition::W4cOneoffIf(W4cOneoffCond::GraveyardCardsAtLeast(8));
                conditional(d, When::EndStep { your_turn_only: true }, eight, vec![], vec![Effect::TransformSelf]);
                let b = d.back.as_mut().expect("Magicked Card");
                let n = activated(b, "", false, vec![], vec![Effect::CrewedSelf]);
                b.activated[n].crew = 1;
            },
        ),
        "Ever-Watching Threshold" => s(
            &["Whenever an opponent attacks, if they attacked you and/or a planeswalker you control, draw a card."],
            |d, _| {
                let when = When::W4cOneoff(W4cOneoffWhen::OpponentAttackedYouOrYourPlaneswalker);
                on(d, when, vec![], vec![draw(1)]);
            },
        ),
        "Learn from the Past" => s(&["Target player shuffles their graveyard into their library.", "Draw a card."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![oo(W4cOneoffEffect::SlotShufflesGraveyard(0)), draw(1)]);
        }),
        "Fire-Belly Changeling" => s(
            &["Changeling", "{R}: This creature gets +1/+0 until end of turn. Activate no more than twice each turn."],
            |d, _| {
                d.changeling = true;
                let n = activated(d, "{R}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
                d.activated[n].w4c_oneoff = W4cOneoffActivated { max_per_turn: 2 };
            },
        ),
        // Lane A's counts (game/w3c_a.rs).
        "Vault 75: Middle School" => s(
            &["I — Exile all creatures with power 4 or greater.", "II, III — Put a +1/+1 counter on each creature you control."],
            |d, _| {
                let big = What { min_power: Some(4), ..What::CREATURE };
                let exile = W3cAEffect::Exile(On::Each(W::Everyone, big)).effect();
                chapter(d, 1, Ability::new(vec![], vec![exile]));
                for n in [2, 3] {
                    chapter(d, n, Ability::new(vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]));
                }
            },
        ),
        "Necron Monolith" => s(
            &[
                "Eternity Gate — Whenever this Vehicle attacks, mill three cards. For each creature card milled this way, create a 2/2 black Necron Warrior artifact creature token.",
                "Crew 4",
            ],
            |d, t| {
                let warriors = run(N::ThisWay(W::You, What::CREATURE), Do::Tokens { who: W::You, def: t.necron_warrior });
                on(d, When::Attacks, vec![], vec![run(N::Fixed(3), Do::Mill(W::You)), warriors]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 4;
            },
        ),
        "Kelsien, the Plague" => s(
            &[
                "Kelsien gets +1/+1 for each experience counter you have.",
                "{T}: Kelsien deals 1 damage to target creature you don't control. When that creature dies this turn, you get an experience counter.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let s = d.statics.last_mut().expect("just added");
                (s.power, s.toughness, s.scale) = (1, 1, Some(N::Experience.scale()));
                on(d, When::Never, vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter)]); // trigger 0
                // Lethal damage kills after the resolution (CR 704.3): the delayed trigger is set in time.
                let watch = Effect::DelayedWhenSlotDiesThisTurn { slot: 0, trigger: 0 };
                let hit = Effect::Damage { amount: 1, kicked: None, to: Recipient::Target(0) };
                activated(d, "", true, vec![OPP_CREATURE], vec![hit, watch]);
            },
        ),
        "Curse of Fool's Wisdom" => s(
            &["Enchant player", "Whenever enchanted player draws a card, they lose 2 life and you gain 2 life.", "Madness {3}{B}"],
            |d, _| {
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                let when = When::W4cOneoff(W4cOneoffWhen::EnchantedPlayerDraws);
                on(d, when, vec![], vec![oo(W4cOneoffEffect::AboutLosesYouGain(2))]);
                d.mana_ext.madness = Some(ManaCost::parse("{3}{B}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_ONEOFF_SCRIPTED: &[&str] = &[
    "Strict Proctor",
    "Keen Duelist",
    "Sigarda's Splendor",
    "Tiller Engine",
    "Reverse the Sands",
    "Armory Automaton",
    "Joo Dee, One of Many",
    "Biovisionary",
    "Twilight Shepherd",
    "Sidequest: Card Collection // Magicked Card",
    "Ever-Watching Threshold",
    "Learn from the Past",
    "Fire-Belly Changeling",
    "Vault 75: Middle School",
    "Necron Monolith",
    "Kelsien, the Plague",
    "Curse of Fool's Wisdom",
];
