//! Cards push 5, lane T (tokens): cards parked for a missing token, with their tokens grown, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_t.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{MpPaEffect, W3cFEffect, W4cP910When as P9When, W4cTrigcondEffect, W4cTrigcondWhen};

/// You create one `def` token.
fn one(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// "Squad {cost}" (CR 702.157), as w3_c_f's.
fn squad(d: &mut CardDef, cost: &str) {
    d.mana_ext.multikicker = ManaCost::parse(cost);
    d.mana_ext.w3c_f.squad = true;
    on(
        d,
        When::W3cFSquadEnters,
        vec![],
        vec![Effect::LaneW3cF(W3cFEffect::SquadCopies)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Tokens already grown (as push 3's token lanes T5 and Y4 scripted them) ----
        "Rinoa Heartilly" => s(
            &[
                "When Rinoa Heartilly enters, create Angelo, a legendary 1/1 green and white Dog creature token.",
                "Angelo Cannon — Whenever Rinoa Heartilly attacks, another target creature you control gets +1/+1 until end of turn for each creature you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.grown("angelo"))]);
                let other = Filter { other: true, ..YOUR_CREATURE };
                let pump = Effect::PumpPerCreatures { slot: 0, attacking: false };
                on(d, When::Attacks, vec![other], vec![pump]);
            },
        ),
        "Eager Glyphmage" => s(
            &["When this creature enters, create a 1/1 white and black Inkling creature token with flying."],
            |d, t| on(d, When::Enters, vec![], vec![one(t.grown("inkling_1_1_white_black_flying"))]),
        ),
        // With no target chosen the token still comes; with an illegal one nothing happens (CR 608.2b).
        "Mutant Chain Reaction" => s(
            &["Destroy up to one target artifact, enchantment, or creature with flying. Create a Mutagen token."],
            |d, t| {
                let f = Filter { creature_needs_flying: true, ..ART_ENCH };
                d.spell = Some(up_to(vec![f], vec![Effect::Destroy(0), one(t.grown("mutagen"))]));
            },
        ),
        "Eusocial Engineering" => s(
            &[
                "Landfall — Whenever a land you control enters, create a 2/2 colorless Robot artifact creature token.",
                "Warp {1}{G}",
            ],
            |d, t| {
                on(d, When::LandYouControlEnters, vec![], vec![one(t.grown("robot_2_2_artifact"))]);
                d.warp = ManaCost::parse("{1}{G}");
            },
        ),
        "Knight Luminary" => s(
            &["When this creature enters, create a 1/1 white Human Soldier creature token.", "Warp {1}{W}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.grown("human_soldier_1_1_white"))]);
                d.warp = ManaCost::parse("{1}{W}");
            },
        ),
        // The attack as Adeline's (one token per opponent, attacking that player).
        "Endless Foot Assault" => s(
            &[
                "Squad {1}{W}",
                "Whenever you attack, for each opponent, create a 1/1 black Ninja creature token that's tapped and attacking that player.",
            ],
            |d, t| {
                squad(d, "{1}{W}");
                let ninjas = MpPaEffect::TokenAttackingEachOpponent(t.grown("ninja_1_1_black"));
                on(d, When::YouAttack, vec![], vec![Effect::LaneMpPa(ninjas)]);
            },
        ),
        "Roadkill Rodney" => s(
            &["Squad {3}", "Whenever this creature deals combat damage to a player, create a Mutagen token."],
            |d, t| {
                squad(d, "{3}");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![one(t.grown("mutagen"))]);
            },
        ),
        // ---- Tokens grown by this lane ----
        "Wriggling Grub" => s(
            &["When this creature dies, create two 1/1 black and green Worm creature tokens."],
            |d, t| {
                let worms = Effect::CreateToken { who: Who::You, def: t.grown("worm_1_1_black_green"), n: 2 };
                on(d, When::Dies, vec![], vec![worms]);
            },
        ),
        // Every player's Serf tokens, not only yours.
        "Sengir Autocrat" => s(
            &[
                "When this creature enters, create three 0/1 black Serf creature tokens.",
                "When this creature leaves the battlefield, exile all Serf tokens.",
            ],
            |d, t| {
                let serfs = Effect::CreateToken { who: Who::You, def: t.grown("serf_0_1_black"), n: 3 };
                on(d, When::Enters, vec![], vec![serfs]);
                let all = W3cAWhat { token: true, ..W3cAWhat::sub(&["Serf"]) };
                let exile = W3cAEffect::Exile(W3cAOn::Each(W3cAWho::Everyone, all)).effect();
                on(d, When::LeavesBattlefield, vec![], vec![exile]);
            },
        ),
        // Flash from its oracle keywords.
        "Robotics Mastery" => s(
            &[
                "Enchant creature",
                "When this Aura enters, create two 1/1 colorless Robot artifact creature tokens with flying.",
                "Enchanted creature gets +2/+2.",
            ],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                let robots = Effect::CreateToken { who: Who::You, def: t.grown("robot_1_1_artifact_flying"), n: 2 };
                on(d, When::Enters, vec![], vec![robots]);
                attached(d, false, 2, 2, Keywords::NONE);
            },
        ),
        "Draconautics Engineer" => s(
            &[
                "Exhaust — {R}: Other creatures you control gain haste until end of turn. Put a +1/+1 counter on this creature.",
                "Exhaust — {3}{R}: Create a 4/4 red Dinosaur Dragon creature token with flying.",
            ],
            |d, t| {
                let haste = Effect::PumpOthersAndGrant { power: 0, toughness: 0, keywords: Keywords::HASTE };
                let n = activated(d, "{R}", false, vec![], vec![haste, Effect::CountersSelf { n: 1 }]);
                d.activated[n].exhaust = true;
                let dragon = one(t.grown("dinosaur_dragon_4_4_red_flying"));
                let n = activated(d, "{3}{R}", false, vec![], vec![dragon]);
                d.activated[n].exhaust = true;
            },
        ),
        "Wizened Mentor" => s(
            &[
                "Whenever an opponent activates an ability of a permanent that isn't a mana ability, you create a 1/1 white Zombie creature token. This ability triggers only once each turn.",
            ],
            |d, t| {
                let when = P9When::OpponentActivates { any_permanent: true, once_each_turn: true };
                on(d, When::W4cP910(when), vec![], vec![one(t.grown("zombie_1_1_white"))]);
            },
        ),
        "Namor, Atlantean King" => s(
            &[
                "Whenever you cast a noncreature spell, create a 1/1 blue Merfolk creature token.",
                "Whenever Namor attacks a player who has more life than you, other creatures you control attacking that player get +2/+0 until end of turn.",
            ],
            |d, t| {
                on(d, When::YouCastNoncreature, vec![], vec![one(t.grown("merfolk_1_1_blue"))]);
                let others = W4cTrigcondEffect::OthersAttackingThatPlayerGet { power: 2, toughness: 0 };
                let attacks = When::W4cTrigcond(W4cTrigcondWhen::ThisAttacksPlayerWithMoreLife);
                on(d, attacks, vec![], vec![Effect::LaneW4cTrigcond(others)]);
            },
        ),
        _ => None,
    }
}

pub const W5_T_SCRIPTED: &[&str] = &[
    "Rinoa Heartilly",
    "Eager Glyphmage",
    "Mutant Chain Reaction",
    "Eusocial Engineering",
    "Knight Luminary",
    "Endless Foot Assault",
    "Roadkill Rodney",
    "Wriggling Grub",
    "Sengir Autocrat",
    "Robotics Mastery",
    "Draconautics Engineer",
    "Wizened Mentor",
    "Namor, Atlantean King",
];
