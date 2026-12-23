//! Cards push 4, engine lane delay: cards that set up a delayed trigger which knows the creature,
//! player and amount it's about (bolt-core game/w4c_delay.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_delay.rs.

use super::*;
use bolt_core::effect::W3cIf;
use bolt_core::{MpPdEffect, W4cDelayBy, W4cDelayEffect, W4cDelayTo, W4cDelayUntil, W4cDelayWhen};

/// A lane delay effect; every card using one, or the lane's trigger, turns the lane on.
fn lane(d: &mut CardDef, e: W4cDelayEffect) -> Effect {
    d.mana_ext.w4c_delay.card = true;
    Effect::LaneW4cDelay(e)
}

/// The effect that sets up a delayed trigger lasting this turn, and that trigger.
fn this_turn(d: &mut CardDef, when: W4cDelayWhen, targets: Vec<Filter>, effects: Vec<Effect>) -> Effect {
    delayed(d, when, W4cDelayUntil::EndOfTurn, Ability::new(targets, effects))
}

fn delayed(d: &mut CardDef, when: W4cDelayWhen, until: W4cDelayUntil, ability: Ability) -> Effect {
    let trigger = d.triggers.len();
    d.triggers.push(Trigger {
        when: When::Never,
        ability,
    });
    lane(d, W4cDelayEffect::DelayedTrigger { when, until, trigger })
}

/// "That card": the one that died, in whichever graveyard it went to.
fn that_card() -> Filter {
    Filter {
        triggering: true,
        ..graveyard_cards(false, Controller::Any)
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- "When that creature dies this turn" ----
        "Cryptek" => s(
            &["{1}{B}, {T}: Choose another target artifact creature you control. When that creature dies this turn, return it to the battlefield tapped under your control."],
            |d, _| {
                let other = Filter { artifact_cards: true, other: true, ..YOUR_CREATURE };
                let e = this_turn(d, W4cDelayWhen::SlotDies(0), vec![that_card()], vec![Effect::ReanimateTapped(0)]);
                activated(d, "{1}{B}", true, vec![other], vec![e]);
            },
        ),
        "Adarkar Valkyrie" => s(
            &["{T}: When target creature other than this creature dies this turn, return that card to the battlefield under your control."],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                let e = this_turn(d, W4cDelayWhen::SlotDies(0), vec![that_card()], vec![Effect::Reanimate(0)]);
                activated(d, "", true, vec![other], vec![e]);
            },
        ),
        // ---- Combat damage for a while ----
        "Human Torch" => s(
            &[
                "At the beginning of combat on your turn, if you've cast a noncreature spell this turn, Human Torch gains flying, double strike, and haste until end of turn.",
                "Whenever Human Torch attacks, you may pay {R}{G}{W}{U}. If you do, until end of turn, whenever he deals combat damage to an opponent, he deals that much damage to each other opponent.",
            ],
            |d, _| {
                let keywords = Keywords::FLYING.with(Keywords::DOUBLE_STRIKE).with(Keywords::HASTE);
                conditional(
                    d,
                    When::BeginCombatYourTurn,
                    Condition::W3cC(W3cIf::CastNoncreatureThisTurn),
                    vec![],
                    vec![Effect::GrantSelf { keywords }],
                );
                let when = W4cDelayWhen::CombatDamage { by: W4cDelayBy::This, to: W4cDelayTo::Opponent };
                let rest = Effect::LaneMpPd(MpPdEffect::ThatMuchToEachOtherOpponent);
                let e = this_turn(d, when, vec![], vec![rest]);
                let pay = Effect::MayPay(ManaCost::parse("{R}{G}{W}{U}").expect("cost"));
                on(d, When::Attacks, vec![], vec![pay, e]);
            },
        ),
        "Right of Vengeance" => s(
            &["Until end of turn, whenever a creature deals combat damage to you, destroy that creature and create a 2/1 red Klingon Warrior creature token with haste."],
            |d, t| {
                // No slot for the creature: the token comes even if it's gone.
                let when = W4cDelayWhen::CombatDamage { by: W4cDelayBy::AnyCreature, to: W4cDelayTo::You };
                let destroy = lane(d, W4cDelayEffect::DestroyThatCreature);
                let token = Effect::CreateToken { who: Who::You, def: t.grown("klingon_warrior_2_1_red_haste"), n: 1 };
                let e = this_turn(d, when, vec![], vec![destroy, token]);
                spell(d, vec![], vec![e]);
            },
        ),
        "Predators' Hour" => s(
            &["Until end of turn, creatures you control gain menace and \"Whenever this creature deals combat damage to a player, exile the top card of that player's library face down. You may look at and play that card for as long as it remains exiled, and you may spend mana as though it were mana of any color to cast that spell.\""],
            |d, _| {
                // Looking at it is information only (as Ixhel's).
                let menace = Effect::GrantAll { who: Who::You, keywords: Keywords::MENACE };
                let grant = lane(d, W4cDelayEffect::DelayedGrantToYourCreatures { trigger: 0 });
                spell(d, vec![], vec![menace, grant]);
                let exile = lane(d, W4cDelayEffect::ExileTopOfThatPlayersLibraryToPlay);
                on(d, When::Never, vec![], vec![exile]);
            },
        ),
        // ---- Attacks and casts ----
        "Okoye, Mighty and Adored" => s(
            &[
                "When Okoye enters, you become the monarch.",
                "At the beginning of combat on your turn, put a +1/+1 counter on target creature. Whenever that creature attacks the monarch this turn, it gains double strike and trample until end of turn.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let it = Filter { triggering: true, ..CREATURE };
                let keywords = Keywords::DOUBLE_STRIKE.with(Keywords::TRAMPLE);
                let gains = vec![Effect::Grant { slot: 0, keywords }];
                let e = this_turn(d, W4cDelayWhen::SlotAttacksMonarch(0), vec![it], gains);
                on(d, When::BeginCombatYourTurn, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, e]);
            },
        ),
        "Ride the Avalanche" => s(
            &["The next spell you cast this turn can be cast as though it had flash. When you next cast a spell this turn, put X +1/+1 counters on up to one target creature, where X is the mana value of that spell."],
            |d, _| {
                let flash = lane(d, W4cDelayEffect::NextSpellHasFlash);
                // The amount is that spell's mana value as it was cast.
                let counters = up_to(vec![CREATURE], vec![Effect::CountersAmount(0)]);
                let next = delayed(d, W4cDelayWhen::YouNextCastSpell, W4cDelayUntil::EndOfTurn, counters);
                spell(d, vec![], vec![flash, next]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_DELAY_SCRIPTED: &[&str] = &[
    "Cryptek",
    "Adarkar Valkyrie",
    "Human Torch",
    "Right of Vengeance",
    "Predators' Hour",
    "Okoye, Mighty and Adored",
    "Ride the Avalanche",
];
