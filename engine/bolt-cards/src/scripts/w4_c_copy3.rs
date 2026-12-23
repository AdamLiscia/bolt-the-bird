//! Cards push 4, core lane copy3: delayed copies, copied enters triggers, replicate by tapping or for
//! the spell's mana cost, and the Kenriths (game/w4c_copy3.rs in bolt-core). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_copy3.rs.

use super::*;
use bolt_core::card::W3cEnter;
use bolt_core::effect::{
    EmblemKind, SubsystemEffect, W3cCEffect, W3cFEffect, W3cObjs, W4cC2Effect, W4cCopy3Effect, W4cCopy3Next,
    W4cCopy3When,
};
use bolt_core::LpPbEffect;

const fn fx(e: W4cCopy3Effect) -> Effect {
    Effect::LaneW4cCopy3(e)
}

const COPY_THAT_ABILITY: Effect = Effect::LaneW4cC2(W4cC2Effect::CopyThatAbility);
const COPY_THAT_SPELL: Effect = Effect::LaneW4cC2(W4cC2Effect::CopyThatSpell { gains: None });

/// "Partner with [name]".
fn partner_with(d: &mut CardDef, name: &'static [&'static str]) {
    let search = Effect::LaneW3cF(W3cFEffect::PartnerWith { slot: 0, name });
    on(d, When::Enters, vec![Filter::PLAYER], vec![search]);
}

/// "Target player gets an emblem with [`when`, `effect`]."
fn emblem_for_target(d: &mut CardDef, cost: i32, when: W4cCopy3When, effect: Effect) {
    let trigger = d.triggers.len();
    on(d, When::Never, vec![], vec![effect]);
    let when = When::W4cCopy3(when);
    let kind = EmblemKind::Triggered { when, trigger };
    let emblem = Effect::Subsystem(SubsystemEffect::EmblemForTarget { slot: 0, kind });
    loyalty(d, cost, Ability::new(vec![Filter::PLAYER], vec![emblem]));
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Magus Lucea Kane" => s(
            &[
                "Spiritual Leader — At the beginning of combat on your turn, put a +1/+1 counter on target creature.",
                "Psychic Stimulus — {T}: Add {C}{C}. When you next cast a spell with {X} in its mana cost or activate an ability with {X} in its activation cost this turn, copy that spell or ability. You may choose new targets for the copy.",
            ],
            |d, _| {
                on(d, When::BeginCombatYourTurn, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.mana_amount = 2;
                d.gr_pc.w4c_copy3.mana_copies_next_x = true;
            },
        ),
        "Repeated Reverberation" => s(
            &["When you next cast an instant spell, cast a sorcery spell, or activate a loyalty ability this turn, copy that spell or ability twice. You may choose new targets for the copies."],
            |d, _| {
                let what = W4cCopy3Next::InstantSorceryOrLoyalty;
                spell(d, vec![], vec![fx(W4cCopy3Effect::CopyNext { what, times: 2 })]);
            },
        ),
        "Aboleth Spawn" => s(
            &[
                "Ward {2}",
                "Probing Telepathy — Whenever a creature entering under an opponent's control causes a triggered ability of that creature to trigger, you may copy that ability. You may choose new targets for the copy.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let copy = vec![
                    fx(W4cCopy3Effect::IfThatAbilityWasPutOnTheStack),
                    Effect::LaneLpPb(LpPbEffect::YouMay),
                    COPY_THAT_ABILITY,
                ];
                on(d, When::W4cCopy3(W4cCopy3When::OpponentsEnteringCreatureTriggers), vec![], copy);
            },
        ),
        "Mocking Doppelganger" => s(
            &[
                "You may have this creature enter as a copy of a creature an opponent controls, except it has \"Other creatures with the same name as this creature are goaded.\"",
            ],
            |d, _| {
                let copy = W3cEnter::creature(|d| d.gr_pc.w4c_copy3.goads_same_name = true);
                d.gr_pc.w3c_c.enter = Some(W3cEnter { yours: Some(false), ..copy });
                d.gr_pc.w4c_copy3.enters_goading = true;
            },
        ),
        "Psionic Ritual" => s(
            &[
                "Replicate—Tap an untapped Horror you control.",
                "Exile target instant or sorcery card from a graveyard and copy it. You may cast the copy without paying its mana cost.",
                "Exile Psionic Ritual.",
            ],
            |d, _| {
                d.gr_pc.w4c_copy3.replicate_tapping = Some("Horror");
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::Any) };
                let exile = W3cCEffect::Exile { what: W3cObjs::Slot(0), stop: false };
                let cast = W3cCEffect::CastCopies { of: W3cObjs::Found, caster: false };
                let effects = vec![Effect::LaneW3cC(exile), Effect::LaneW3cC(cast), fx(W4cCopy3Effect::ExileThisSpell)];
                spell(d, vec![card], effects);
            },
        ),
        "Djinn Illuminatus" => s(
            &[
                "Each instant and sorcery spell you cast has replicate. The replicate cost is equal to its mana cost.",
            ],
            |d, _| {
                d.gr_pc.w4c_copy3.grants_replicate_mana_cost = true;
            },
        ),
        "Rowan Kenrith" => s(
            &[
                "+2: During target player's next turn, each creature that player controls attacks if able.",
                "−2: Rowan Kenrith deals 3 damage to each tapped creature target player controls.",
                "−8: Target player gets an emblem with \"Whenever you activate an ability that isn't a mana ability, copy it. You may choose new targets for the copy.\"",
                "Partner with Will Kenrith",
                "Rowan Kenrith can be your commander.",
            ],
            |d, _| {
                let attacks = fx(W4cCopy3Effect::AttacksDuringNextTurn(0));
                loyalty(d, 2, Ability::new(vec![Filter::PLAYER], vec![attacks]));
                let burn = fx(W4cCopy3Effect::DamageTappedCreatures { slot: 0, n: 3 });
                loyalty(d, -2, Ability::new(vec![Filter::PLAYER], vec![burn]));
                emblem_for_target(d, -8, W4cCopy3When::EmblemActivate, COPY_THAT_ABILITY);
                partner_with(d, &["Will Kenrith"]);
            },
        ),
        "Will Kenrith" => s(
            &[
                "+2: Until your next turn, up to two target creatures each have base power and toughness 0/3 and lose all abilities.",
                "−2: Target player draws two cards. Until your next turn, instant, sorcery, and planeswalker spells that player casts cost {2} less to cast.",
                "−8: Target player gets an emblem with \"Whenever you cast an instant or sorcery spell, copy it. You may choose new targets for the copy.\"",
                "Partner with Rowan Kenrith",
                "Will Kenrith can be your commander.",
            ],
            |d, _| {
                let shrink = |slot| fx(W4cCopy3Effect::LosesAbilitiesUntilYourNextTurn { slot, power: 0, toughness: 3 });
                loyalty(d, 2, up_to(vec![CREATURE, CREATURE], vec![shrink(0), shrink(1)]));
                let two = Effect::Draw { who: Who::TargetPlayer(0), n: 2 };
                let less = fx(W4cCopy3Effect::SpellsCostLessUntilYourNextTurn { slot: 0, less: 2 });
                loyalty(d, -2, Ability::new(vec![Filter::PLAYER], vec![two, less]));
                emblem_for_target(d, -8, W4cCopy3When::EmblemCastInstantOrSorcery, COPY_THAT_SPELL);
                partner_with(d, &["Rowan Kenrith"]);
            },
        ),
        _ => None,
    }
}

/// Every card scripted here.
pub const W4_C_COPY3_SCRIPTED: &[&str] = &[
    "Magus Lucea Kane",
    "Repeated Reverberation",
    "Aboleth Spawn",
    "Mocking Doppelganger",
    "Psionic Ritual",
    "Djinn Illuminatus",
    "Rowan Kenrith",
    "Will Kenrith",
];
