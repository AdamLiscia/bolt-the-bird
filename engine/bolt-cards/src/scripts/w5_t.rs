//! Cards push 5, lane T (tokens): cards parked for a missing token, with their tokens grown, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_t.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::W3cACount;
use bolt_core::game::w3c_a::{W3cADo, W3cAEffect, W3cAOn, W3cAWhat, W3cAWho};
use bolt_core::{
    LpPbEffect, MpPaEffect, W3cFEffect, W4cP910Effect, W4cP910When as P9When, W4cTrigcondEffect,
    W4cTrigcondWhen,
};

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
        // The Shrine count as Honden of Life's Web's.
        "Crescent Island Temple" => s(
            &[
                "When Crescent Island Temple enters, for each Shrine you control, create a 1/1 red Monk creature token with prowess.",
                "Whenever another Shrine you control enters, create a 1/1 red Monk creature token with prowess.",
            ],
            |d, t| {
                let def = t.grown("monk_1_1_red_prowess");
                let each = Effect::LaneLpPb(LpPbEffect::CreateTokensPerSubtype { def, sub: "Shrine" });
                on(d, When::Enters, vec![], vec![each]);
                on(d, When::AnotherYouControlEntersWithAnySubtype(&["Shrine"]), vec![], vec![one(def)]);
            },
        ),
        // The exile as Crib Swap's, the encore as w3_c_f's.
        "Amphin Mutineer" => s(
            &[
                "When this creature enters, exile up to one target non-Salamander creature. That creature's controller creates a 4/3 blue Salamander Warrior creature token.",
                "Encore {4}{U}{U}",
            ],
            |d, t| {
                let other = Filter { not_subtype: Some("Salamander"), ..CREATURE };
                let def = t.grown("salamander_warrior_4_3_blue");
                let token = Effect::CreateToken { who: Who::ControllerOf(0), def, n: 1 };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Exile(0), token]) });
                renew(d, "{4}{U}{U}", vec![], vec![Effect::LaneW3cF(W3cFEffect::Encore)]);
            },
        ),
        // The upkeep as Smothering Abomination's.
        "Abhorrent Overlord" => s(
            &[
                "When this creature enters, create a number of 1/1 black Harpy creature tokens with flying equal to your devotion to black.",
                "At the beginning of your upkeep, sacrifice a creature.",
            ],
            |d, t| {
                let def = t.grown("harpy_1_1_black_flying");
                let devotion = W3cACount::Devotion([false, false, true, false, false]);
                let harpies = W3cAEffect::Run(devotion, W3cADo::Tokens { who: W3cAWho::You, def }).effect();
                on(d, When::Enters, vec![], vec![harpies]);
                let sacrifice = Effect::SacrificeCreatures { who: Who::You, n: 1 };
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![sacrifice]);
            },
        ),
        "Ultron, Unlimited" => s(
            &[
                "Whenever Ultron attacks, he connives.",
                "Whenever a creature you control connives, you may pay {1}. If you do, create a 2/2 colorless Robot Villain artifact creature token.",
            ],
            |d, t| {
                on(d, When::Attacks, vec![], vec![Effect::ConniveSelf]);
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let robot = one(t.grown("robot_villain_2_2_artifact"));
                on(d, When::W3cFYourCreatureConnives, vec![], vec![pay, robot]);
            },
        ),
        "Voice of Resurgence" => s(
            &["Whenever an opponent casts a spell during your turn and when this creature dies, create a green and white Elemental creature token with \"This token's power and toughness are each equal to the number of creatures you control.\""],
            |d, t| {
                let def = t.grown("elemental_green_white_your_creatures");
                conditional(d, When::OpponentCasts, Condition::YourTurn, vec![], vec![one(def)]);
                on(d, When::Dies, vec![], vec![one(def)]);
            },
        ),
        "Vernal Sovereign" => s(
            &["Whenever this creature enters or attacks, create a green and white Elemental creature token with \"This token's power and toughness are each equal to the number of creatures you control.\""],
            |d, t| {
                let def = t.grown("elemental_green_white_your_creatures");
                on(d, When::Enters, vec![], vec![one(def)]);
                on(d, When::Attacks, vec![], vec![one(def)]);
            },
        ),
        // The trigger as Weapons Manufacturing's on core-w4-tokens; crew as w3_c_f's.
        "The Prydwen, Steel Flagship" => s(
            &[
                "Whenever another nontoken artifact you control enters, create a 2/2 white Human Knight creature token with \"This token gets +2/+2 as long as an artifact entered the battlefield under your control this turn.\"",
                "Crew 2",
            ],
            |d, t| {
                d.lp_pb.on_nontoken_artifact = true;
                // +0/+0: with the Knights' condition on the ship too, the game notes artifacts that
                // enter before the first Knight exists (`Game::w3cf_note_def`).
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::W3cFArtifactEntered);
                let knight = one(t.grown("human_knight_2_2_white_artifact_entered"));
                on(d, When::LpPbAnotherNontokenArtifactEnters, vec![], vec![knight]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        // The attacking token as Mardu Ascendancy's (you choose what it attacks, CR 508.4).
        "Fire Navy Trebuchet" => s(
            &[
                "Whenever you attack, create a 2/1 colorless Construct artifact creature token with flying named Ballistic Boulder that's tapped and attacking. Sacrifice that token at the beginning of the next end step.",
            ],
            |d, t| {
                let boulder = W4cP910Effect::TokenAttackingYourChoice { def: t.grown("ballistic_boulder") };
                on(d, When::YouAttack, vec![], vec![Effect::LaneW4cP910(boulder), Effect::SacrificeCreatedAtEnd]);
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
    "Crescent Island Temple",
    "Amphin Mutineer",
    "Abhorrent Overlord",
    "Ultron, Unlimited",
    "Voice of Resurgence",
    "Vernal Sovereign",
    "The Prydwen, Steel Flagship",
    "Fire Navy Trebuchet",
];
