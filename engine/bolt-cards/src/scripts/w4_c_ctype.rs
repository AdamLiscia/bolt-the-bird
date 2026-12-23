//! Cards push 4 core, lane ctype: choose a type or name then act, votes, triggers that happen an
//! additional time (bolt-core game/w4c_ctype.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_ctype.rs.

use super::*;
use bolt_core::{W4cCtypeDoubler, W4cCtypeEffect, W4cCtypeThen, W4cCtypeVote};

const fn ctype(e: W4cCtypeEffect) -> Effect {
    Effect::LaneW4cCtype(e)
}

const fn vote(v: W4cCtypeVote) -> Effect {
    ctype(W4cCtypeEffect::Vote(v))
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "And They Shall Know No Fear" => s(
            &[
                "Choose a creature type. Creatures you control of the chosen type get +1/+0 and gain indestructible until end of turn.",
            ],
            |d, _| {
                let then = W4cCtypeThen {
                    creatures: true,
                    power: 1,
                    toughness: 0,
                    keywords: Keywords::INDESTRUCTIBLE,
                };
                spell(d, vec![], vec![ctype(W4cCtypeEffect::ChooseType(then))]);
            },
        ),
        "Annie Joins Up" => s(
            &[
                "When Annie Joins Up enters, it deals 5 damage to target creature or planeswalker an opponent controls.",
                "If a triggered ability of a legendary creature you control triggers, that ability triggers an additional time.",
            ],
            |d, _| {
                let theirs = CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![theirs], vec![damage(5, Recipient::Target(0))]);
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::LegendaryCreature);
            },
        ),
        "Cloud Key" => s(
            &[
                "As this artifact enters, choose artifact, creature, enchantment, instant, or sorcery.",
                "Spells you cast of the chosen type cost {1} less to cast.",
            ],
            |d, _| d.lp_pb.w4c_ctype.card_type_discount = 1,
        ),
        "Council's Judgment" => s(
            &[
                "Will of the council \u{2014} Starting with you, each player votes for a nonland permanent you don't control. Exile each permanent with the most votes or tied for most votes.",
            ],
            |d, _| spell(d, vec![], vec![vote(W4cCtypeVote::PermanentToExile)]),
        ),
        "Elrond of the White Council" => s(
            &[
                "Secret council \u{2014} When Elrond enters, each player secretly votes for fellowship or aid, then those votes are revealed. For each fellowship vote, the voter chooses a creature they control. You gain control of each creature chosen this way, and they gain \"This creature can't attack its owner.\" Then for each aid vote, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| on(d, When::Enters, vec![], vec![vote(W4cCtypeVote::FellowshipOrAid)]),
        ),
        "Isshin, Two Heavens as One" => s(
            &[
                "If a creature attacking causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::CreatureAttacking),
        ),
        "Magister of Worth" => s(
            &[
                "Will of the council \u{2014} When this creature enters, starting with you, each player votes for grace or condemnation. If grace gets more votes, each player returns each creature card from their graveyard to the battlefield. If condemnation gets more votes or the vote is tied, destroy all creatures other than this creature.",
            ],
            |d, _| on(d, When::Enters, vec![], vec![vote(W4cCtypeVote::GraceOrCondemnation)]),
        ),
        "Petrified Hamlet" => s(
            &[
                "When this land enters, choose a land card name.",
                "Activated abilities of sources with the chosen name can't be activated unless they're mana abilities.",
                "Lands with the chosen name have \"{T}: Add {C}.\"",
                "{T}: Add {C}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![ctype(W4cCtypeEffect::NameLand)]);
                d.lp_pb.w4c_ctype.named_lands = true;
                d.mana = Some(ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                });
            },
        ),
        "Plea for Power" => s(
            &[
                "Will of the council \u{2014} Starting with you, each player votes for time or knowledge. If time gets more votes, take an extra turn after this one. If knowledge gets more votes or the vote is tied, draw three cards.",
            ],
            |d, _| spell(d, vec![], vec![vote(W4cCtypeVote::TimeOrKnowledge)]),
        ),
        "Selfless Safewright" => s(
            &[
                "Convoke",
                "When this creature enters, choose a creature type. Other permanents you control of that type gain hexproof and indestructible until end of turn.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                let then = W4cCtypeThen {
                    creatures: false,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE),
                };
                on(d, When::Enters, vec![], vec![ctype(W4cCtypeEffect::ChooseType(then))]);
            },
        ),
        "Splinter, Radical Rat" => s(
            &[
                "If a triggered ability of a Ninja creature you control triggers, that ability triggers an additional time.",
                "{1}{U}: Target Ninja can't be blocked this turn.",
            ],
            |d, _| {
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::SubtypeCreature("Ninja"));
                let ninja = Filter {
                    subtype: Some("Ninja"),
                    ..CREATURE
                };
                let unblockable = Effect::Grant {
                    slot: 0,
                    keywords: Keywords::UNBLOCKABLE,
                };
                activated(d, "{1}{U}", false, vec![ninja], vec![unblockable]);
            },
        ),
        "Split Decision" => s(
            &[
                "Will of the council \u{2014} Choose target instant or sorcery spell. Starting with you, each player votes for denial or duplication. If denial gets more votes, counter the spell. If duplication gets more votes or the vote is tied, copy the spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                let target = Filter {
                    spell_instant_or_sorcery: true,
                    ..SPELL
                };
                spell(d, vec![target], vec![vote(W4cCtypeVote::DenialOrDuplication)]);
            },
        ),
        "Trap the Trespassers" => s(
            &[
                "Secret council \u{2014} Each player secretly votes for a creature you don't control, then those votes are revealed. For each creature with one or more votes, put that many stun counters on it, then tap it.",
            ],
            |d, _| spell(d, vec![], vec![vote(W4cCtypeVote::CreatureToTrap)]),
        ),
        _ => None,
    }
}

pub const W4_C_CTYPE_SCRIPTED: &[&str] = &[
    "And They Shall Know No Fear",
    "Annie Joins Up",
    "Cloud Key",
    "Council's Judgment",
    "Elrond of the White Council",
    "Isshin, Two Heavens as One",
    "Magister of Worth",
    "Petrified Hamlet",
    "Plea for Power",
    "Selfless Safewright",
    "Splinter, Radical Rat",
    "Split Decision",
    "Trap the Trespassers",
];
