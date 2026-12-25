//! Cards push 5, lane T (tokens): cards parked for a missing token, with their tokens grown, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_t.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::W3cACount;
use bolt_core::game::w3c_a::{W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{
    LpBEffect, LpPbEffect, MpPaEffect, W3cBAct, W3cBCond, W3cBEffect, W3cBWho, W3cFEffect, W3cHCount,
    W3cHEffect, W4cMassAct, W4cMassEffect, W4cMassKind, W4cMassTest, W4cMassWho, W4cP910Effect,
    W4cP910When as P9When, W4cTrigcondEffect, W4cTrigcondWhen,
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

/// "If `cond`, `then`", checked as it resolves (w3_c_b's `when`).
fn when(cond: W3cBCond, then: Vec<Effect>) -> Effect {
    Effect::LaneW3cB(W3cBEffect::If {
        cond: Box::leak(Box::new(cond)),
        then: then.leak(),
        otherwise: &[],
    })
}

/// Your creatures with this subtype, other than the source.
const fn others_of(subtypes: &'static [&'static str]) -> W3cAOn {
    W3cAOn::Each(
        W3cAWho::You,
        W3cAWhat {
            creature: true,
            other: true,
            ..W3cAWhat::sub(subtypes)
        },
    )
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
        "Court of Embereth" => s(
            &[
                "When this enchantment enters, you become the monarch.",
                "At the beginning of your upkeep, create a 3/1 red Knight creature token. Then if you're the monarch, this enchantment deals X damage to each opponent, where X is the number of creatures you control.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::BecomeMonarch]);
                let creatures = W3cACount::Permanents(W3cAWho::You, W3cAWhat::CREATURE);
                let hit = W3cAEffect::Run(creatures, W3cADo::Damage(W3cATo::Players(W3cAWho::Opponents))).effect();
                let effects = vec![one(t.grown("knight_3_1_red")), when(W3cBCond::YouAreMonarch, vec![hit])];
                on(d, When::Upkeep { your_turn_only: true }, vec![], effects);
            },
        ),
        // X tokens as Farmer Cotton's.
        "Triceraton Commander" => s(
            &[
                "When this creature enters, create X 2/2 white Dinosaur Soldier creature tokens.",
                "Whenever this creature attacks, Dinosaurs you control other than this creature get +1/+1 and gain flying until end of turn.",
            ],
            |d, t| {
                let dinos = Effect::LaneLpB(LpBEffect::CreateTokensSourceX(t.grown("dinosaur_soldier_2_2_white")));
                on(d, When::Enters, vec![], vec![dinos]);
                let pump = W3cADo::Pump { on: others_of(&["Dinosaur"]), power: 1, toughness: 1 };
                let fly = W3cAEffect::Grant(others_of(&["Dinosaur"]), Keywords::FLYING).effect();
                on(d, When::Attacks, vec![], vec![W3cAEffect::Run(W3cACount::Fixed(1), pump).effect(), fly]);
            },
        ),
        "Advent of the Wurm" => s(&["Create a 5/5 green Wurm creature token with trample."], |d, t| {
            spell(d, vec![], vec![one(t.grown("wurm_5_5_green_trample"))]);
        }),
        "Lich Lord of Unx" => s(
            &[
                "{U}{B}, {T}: Create a 1/1 blue and black Zombie Wizard creature token.",
                "{U}{U}{B}{B}: Target player loses X life and mills X cards, where X is the number of Zombies you control.",
            ],
            |d, t| {
                activated(d, "{U}{B}", true, vec![], vec![one(t.grown("zombie_wizard_1_1_blue_black"))]);
                let zombies = W3cACount::Permanents(W3cAWho::You, W3cAWhat { creature: true, ..W3cAWhat::sub(&["Zombie"]) });
                let lose = W3cAEffect::Run(zombies, W3cADo::LoseLife(W3cAWho::Slot(0))).effect();
                let mill = W3cAEffect::Run(zombies, W3cADo::Mill(W3cAWho::Slot(0))).effect();
                activated(d, "{U}{U}{B}{B}", false, vec![Filter::PLAYER], vec![lose, mill]);
            },
        ),
        "Nuisance Engine" => s(&["{2}, {T}: Create a 0/1 colorless Pest artifact creature token."], |d, t| {
            activated(d, "{2}", true, vec![], vec![one(t.grown("pest_0_1_artifact"))]);
        }),
        "Wurmcoil Larva" => s(
            &["When this creature dies, create a 1/2 black Phyrexian Wurm artifact creature token with deathtouch and a 2/1 black Phyrexian Wurm artifact creature token with lifelink."],
            |d, t| {
                let a = one(t.grown("phyrexian_wurm_1_2_black_artifact_deathtouch"));
                let b = one(t.grown("phyrexian_wurm_2_1_black_artifact_lifelink"));
                on(d, When::Dies, vec![], vec![a, b]);
            },
        ),
        // As Servo Schematic.
        "Nimblewright Schematic" => s(
            &["When this artifact enters or is put into a graveyard from the battlefield, create a 1/1 colorless Construct artifact creature token."],
            |d, t| {
                let construct = one(t.grown("construct_1_1_artifact"));
                on(d, When::Enters, vec![], vec![construct]);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![construct]);
            },
        ),
        "Totentanz, Swarm Piper" => s(
            &[
                "Whenever Totentanz or another nontoken creature you control dies, create a 1/1 black Rat creature token with \"This token can't block.\"",
                "{1}{B}: Target attacking Rat you control gains deathtouch until end of turn.",
            ],
            |d, t| {
                let rat = one(t.grown("rat_1_1_black_cant_block"));
                on(d, When::Dies, vec![], vec![rat]);
                on(d, When::AnotherNontokenCreatureYouControlDies, vec![], vec![rat]);
                let attacking_rat = Filter { attacking: true, subtype: Some("Rat"), ..YOUR_CREATURE };
                let touch = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH };
                activated(d, "{1}{B}", false, vec![attacking_rat], vec![touch]);
            },
        ),
        "Voracious Vermin" => s(
            &[
                "When this creature enters, create a 1/1 black Rat creature token with \"This token can't block.\"",
                "Whenever another creature you control dies, put a +1/+1 counter on this creature.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.grown("rat_1_1_black_cant_block"))]);
                on(d, When::AnotherCreatureYouControlDies, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        // The anthem as Goblin Oriflamme's; red spells as Runaway Steam-Kin's.
        "Iron Man, Tony Stark" => s(
            &[
                "Attacking creatures you control get +1/+0.",
                "Whenever you cast a red spell, create a 2/1 colorless Robot Hero artifact creature token with flying.",
            ],
            |d, t| {
                static_on(d, Scope::YourAttackingCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                on(d, When::YouCastColor(3), vec![], vec![one(t.grown("robot_hero_2_1_artifact_flying"))]);
            },
        ),
        // Chapter I as Render Speechless's; four chapters as Summon: G.F. Ifrit.
        // ---- No new token ----
        "Stern Lesson" => s(
            &["Draw two cards, then discard a card. Create a tapped Powerstone token."],
            |d, t| {
                let stone = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::TokensTapped { def: t.powerstone }).effect();
                spell(d, vec![], vec![draw(2), discard(1), stone]);
            },
        ),
        "Blot Out the Sky" => s(
            &["Create X tapped 2/1 white and black Inkling creature tokens with flying. If X is 6 or more, destroy all noncreature, nonland permanents."],
            |d, t| {
                let inklings = W3cAEffect::Run(W3cACount::X, W3cADo::TokensTapped { def: t.inkling }).effect();
                let rest = W3cAWhat { noncreature: true, nonland: true, ..W3cAWhat::ANY };
                let wipe = W3cAEffect::Destroy(W3cAOn::Each(W3cAWho::Everyone, rest)).effect();
                spell(d, vec![], vec![inklings, when(W3cBCond::Holds(Condition::XAtLeast(6)), vec![wipe])]);
            },
        ),
        "Return of the Mole Man" => s(
            &[
                "Landfall — Whenever a land you control enters, you may mill two cards.",
                "{5}{G}, Sacrifice this enchantment: Create X 1/1 green Minion creature tokens named Moloid, where X is the number of permanent cards in your graveyard. The tokens have \"Whenever this token attacks, you may mill a card.\" Activate only as a sorcery.",
            ],
            |d, t| {
                may(d, When::LandYouControlEnters, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                let permanent = W3cAWhat {
                    land: true,
                    creature: true,
                    artifact: true,
                    enchantment: true,
                    planeswalker: true,
                    battle: true,
                    ..W3cAWhat::ANY
                };
                let count = W3cACount::Cards(W3cAWho::You, permanent);
                let moloids = W3cAEffect::Run(count, W3cADo::Tokens { who: W3cAWho::You, def: t.grown("moloid") }).effect();
                let n = activated(d, "{5}{G}", false, vec![], vec![moloids]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // ---- round 4 ----
        "Torens, Fist of the Angels" => s(
            &[
                "Training",
                "Whenever you cast a creature spell, create a 1/1 green and white Human Soldier creature token with training.",
            ],
            |d, t| {
                on(d, When::W3cFTraining, vec![], vec![Effect::CountersSelf { n: 1 }]);
                on(d, When::YouCastCreature, vec![], vec![one(t.grown("human_soldier_1_1_green_white_training"))]);
            },
        ),
        "Baron Bertram Graywater" => s(
            &[
                "Whenever one or more tokens you control enter, create a 1/1 black Vampire Rogue creature token with lifelink. This ability triggers only once each turn.",
                "{1}{B}, Sacrifice another creature or artifact: Draw a card.",
            ],
            |d, t| {
                let rogue = one(t.grown("vampire_rogue_1_1_black_lifelink"));
                on(d, When::OneOrMoreTokensYouControlEnterOnceEachTurn, vec![], vec![rogue]);
                let n = activated(d, "{1}{B}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                d.activated[n].sacrifice_another = true;
            },
        ),
        "Llanowar Mentor" => s(
            &["{G}, {T}, Discard a card: Create a 1/1 green Elf Druid creature token named Llanowar Elves. It has \"{T}: Add {G}.\""],
            |d, t| {
                let n = activated(d, "{G}", true, vec![], vec![one(t.grown("llanowar_elves"))]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Kura, the Boundless Sky" => s(
            &[
                "When Kura dies, choose one \u{2014}",
                "\u{2022} Search your library for up to three land cards, reveal them, put them into your hand, then shuffle.",
                "\u{2022} Create an X/X green Spirit creature token, where X is the number of lands you control.",
            ],
            |d, t| {
                let lands = Effect::Search { what: SearchFor::Land, to: SearchTo::Hand, n: 3, kicked_n: None };
                let yours = W3cACount::Permanents(W3cAWho::You, W3cAWhat::LAND);
                let spirit = W3cAEffect::Run(yours, W3cADo::TokenXx { def: t.grown("spirit_x_x_green") }).effect();
                on_modal(d, When::Dies, None, vec![Ability::new(vec![], vec![lands]), Ability::new(vec![], vec![spirit])]);
            },
        ),
        // ---- Token lane T2 (round 2 of the token asks) ----
        // The devotion count as Abhorrent Overlord's; the protection as Goblin Piledriver's.
        "Master of Waves" => s(
            &[
                "Protection from red",
                "Elemental creatures you control get +1/+1.",
                "When this creature enters, create a number of 1/0 blue Elemental creature tokens equal to your devotion to blue.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").protection = [false, false, false, true, false];
                // Master of Waves is a Merfolk Wizard: "other" leaves out nothing it would get.
                static_on(d, Scope::OtherYourSubtype("Elemental"), false, Keywords::NONE);
                let lord = d.statics.last_mut().expect("just added");
                (lord.power, lord.toughness) = (1, 1);
                let def = t.grown("elemental_1_0_blue");
                let devotion = W3cACount::Devotion([false, true, false, false, false]);
                let tokens = W3cAEffect::Run(devotion, W3cADo::Tokens { who: W3cAWho::You, def }).effect();
                on(d, When::Enters, vec![], vec![tokens]);
            },
        ),
        // X times, one X/X Ooze each (the spell's X both times).
        "Gelatinous Genesis" => s(&["Create X X/X green Ooze creature tokens."], |d, t| {
            let ooze = W3cAEffect::Run(W3cACount::X, W3cADo::TokenXx { def: t.grown("ooze_x_x_green") }).effect();
            let each = W3cHEffect::Repeat { count: W3cHCount::X, e: Box::leak(Box::new(ooze)) };
            spell(d, vec![], vec![Effect::LaneW3cH(each)]);
        }),
        "Rakka Mar" => s(&["{R}, {T}: Create a 3/1 red Elemental creature token with haste."], |d, t| {
            activated(d, "{R}", true, vec![], vec![one(t.grown("elemental_3_1_red_haste"))]);
        }),
        // Outlaws (CR 700.12) as five lords, one per type; haste twice is haste.
        "Hellspur Posse Boss" => s(
            &[
                "Other outlaws you control have haste.",
                "When this creature enters, create two 1/1 red Mercenary creature tokens with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\"",
            ],
            |d, t| {
                for outlaw in ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"] {
                    static_on(d, Scope::OtherYourSubtype(outlaw), false, Keywords::HASTE);
                }
                let mercs = Effect::CreateToken { who: Who::You, def: t.grown("mercenary_1_1_red_pump"), n: 2 };
                on(d, When::Enters, vec![], vec![mercs]);
            },
        ),
        "Sprouting Renewal" => s(
            &[
                "Convoke",
                "Choose one \u{2014}",
                "\u{2022} Create a 2/2 green and white Elf Knight creature token with vigilance.",
                "\u{2022} Destroy target artifact or enchantment.",
            ],
            |d, t| {
                d.mana_ext.convoke = true;
                let knight = Ability::new(vec![], vec![one(t.grown("elf_knight_2_2_green_white_vigilance"))]);
                modes(d, vec![knight, Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)])]);
            },
        ),
        // The pay as Ultron's; create-then-attach as Dwarven Shortsword's.
        "Dwarven Hammer" => s(
            &[
                "When this Equipment enters, you may pay {2}. If you do, create a 2/1 red Dwarf Berserker creature token, then attach this Equipment to it.",
                "Equipped creature gets +3/+0 and has trample.",
                "Equip {3}",
            ],
            |d, t| {
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                let dwarf = one(t.grown("dwarf_berserker_2_1_red"));
                on(d, When::Enters, vec![], vec![pay, dwarf, Effect::AttachToCreated]);
                attached(d, false, 3, 0, Keywords::TRAMPLE);
                equip(d, "{3}");
            },
        ),
        // The granted ability as Viridian Longbow's, sacrificing the Equipment itself.
        "Citizen's Crowbar" => s(
            &[
                "When this Equipment enters, create a 1/1 green and white Citizen creature token, then attach this Equipment to it.",
                "Equipped creature gets +1/+1 and has \"{W}, {T}, Sacrifice Citizen's Crowbar: Destroy target artifact or enchantment.\"",
                "Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.citizen), Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                let n = activated(d, "{W}", false, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                d.activated[n].granted_to_attached = true;
                d.activated[n].tap_attached = true;
                d.activated[n].sacrifice_self = true;
                equip(d, "{2}");
            },
        ),
        "Nezumi Linkbreaker" => s(
            &["When this creature dies, create a 1/1 red Mercenary creature token with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\""],
            |d, t| on(d, When::Dies, vec![], vec![one(t.grown("mercenary_1_1_red_pump"))]),
        ),
        "Prickly Pair" => s(
            &["When this creature enters, create a 1/1 red Mercenary creature token with \"{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.\""],
            |d, t| on(d, When::Enters, vec![], vec![one(t.grown("mercenary_1_1_red_pump"))]),
        ),
        "Zuko, Avatar Hunter" => s(
            &["Whenever you cast a red spell, create a 2/2 red Soldier creature token."],
            |d, t| on(d, When::YouCastColor(3), vec![], vec![one(t.grown("soldier_2_2_red"))]),
        ),
        // The adventure as w3_s2's; "When you do" as the Go-Shintai's reflexive trigger (CR 603.12).
        "Flaxen Intruder // Welcome Home" => s(
            &[
                "Whenever this creature deals combat damage to a player, you may sacrifice it. When you do, destroy target artifact or enchantment.",
                "Omen: Create three 2/2 green Bear creature tokens.",
            ],
            |d, t| {
                let then: &'static [Effect] = &[Effect::Reflexive(1)];
                let sac = W3cBEffect::May { who: W3cBWho::You, act: W3cBAct::SacrificeSource, then, otherwise: &[] };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::LaneW3cB(sac)]);
                on(d, When::Never, vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]); // trigger 1
                let bears = Effect::CreateToken { who: Who::You, def: t.bear, n: 3 };
                omen(d, Ability::new(vec![], vec![bears]));
                d.adventure = true;
            },
        ),
        // Eerie as pg_b's: the engine has no Rooms, so none is ever unlocked.
        "Gremlin Tamer" => s(
            &["Eerie \u{2014} Whenever an enchantment you control enters and whenever you fully unlock a Room, create a 1/1 red Gremlin creature token."],
            |d, t| on(d, When::EnchantmentYouControlEnters, vec![], vec![one(t.grown("gremlin_1_1_red"))]),
        ),
        "Stonybrook Schoolmaster" => s(
            &["Whenever this creature becomes tapped, you may create a 1/1 blue Merfolk Wizard creature token."],
            |d, t| may(d, When::BecomesTapped, vec![], vec![one(t.grown("merfolk_wizard_1_1_blue"))]),
        ),
        // The count reads the graveyard as it resolves: the sacrificed Broodspinner is there.
        "Broodspinner" => s(
            &[
                "When this creature enters, surveil 2.",
                "{4}{B}{G}, {T}, Sacrifice this creature: Create a number of 1/1 black and green Insect creature tokens with flying equal to the number of card types among cards in your graveyard.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
                let def = t.grown("insect_1_1_black_green_flying");
                let types = W3cACount::CardTypesInGraveyards(W3cAWho::You);
                let insects = W3cAEffect::Run(types, W3cADo::Tokens { who: W3cAWho::You, def }).effect();
                let n = activated(d, "{4}{B}{G}", true, vec![], vec![insects]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // The modes as Pip-Boy 3000's.
        "The Spear of Leonidas" => s(
            &[
                "Whenever equipped creature attacks, choose one \u{2014}",
                "\u{2022} Bull Rush \u{2014} It gains double strike until end of turn.",
                "\u{2022} Summon \u{2014} Create Phobos, a legendary 3/2 red Horse creature token.",
                "\u{2022} Revelation \u{2014} Discard two cards, then draw two cards.",
                "Equip {2}",
            ],
            |d, t| {
                let modes = vec![
                    Ability::new(vec![], vec![Effect::GrantAttached(Keywords::DOUBLE_STRIKE)]),
                    Ability::new(vec![], vec![one(t.grown("phobos"))]),
                    Ability::new(vec![], vec![discard(2), draw(2)]),
                ];
                on_modal(d, When::EquippedAttacks, None, modes);
                equip(d, "{2}");
            },
        ),
        "Lita, Mechanical Engineer" => s(
            &[
                "At the beginning of your end step, untap each other artifact creature you control.",
                "{3}{W}, {T}: Create a 5/5 colorless Vehicle artifact token named Zeppelin with flying and crew 3.",
            ],
            |d, t| {
                let tests: &'static [W4cMassTest] = &[
                    W4cMassTest::OneOf(&[W4cMassKind::Creature]),
                    W4cMassTest::OneOf(&[W4cMassKind::Artifact]),
                    W4cMassTest::NotSource,
                ];
                let untap = W4cMassEffect::All { who: W4cMassWho::You, tests, acts: &[W4cMassAct::Untap] };
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![Effect::LaneW4cMass(untap)]);
                activated(d, "{3}{W}", true, vec![], vec![one(t.grown("zeppelin"))]);
            },
        ),
        // Chapter I's "reveal" isn't modelled.
        "The Birth of Meletis" => s(
            &[
                "I \u{2014} Search your library for a basic Plains card, reveal it, put it into your hand, then shuffle.",
                "II \u{2014} Create a 0/4 colorless Wall artifact creature token with defender.",
                "III \u{2014} You gain 2 life.",
            ],
            |d, t| {
                let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: true };
                chapter(d, 1, Ability::new(vec![], vec![search(plains, SearchTo::Hand)]));
                chapter(d, 2, Ability::new(vec![], vec![one(t.grown("wall_0_4_artifact_defender"))]));
                chapter(d, 3, Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]));
            },
        ),
        // ---- Token lane T3 (round 3 of the token asks) ----
        "Ashnod, Flesh Mechanist" => s(
            &[
                "Whenever Ashnod attacks, you may sacrifice another creature. If you do, create a tapped Powerstone token.",
                "{5}, Exile a creature card from your graveyard: Create a tapped 3/3 colorless Zombie artifact creature token.",
            ],
            |d, t| {
                let stone = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::TokensTapped { def: t.powerstone }).effect();
                on(d, When::Attacks, vec![], vec![Effect::MaySacrificeAnother, stone]);
                let zombie = t.grown("zombie_3_3_artifact");
                let tapped = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::TokensTapped { def: zombie }).effect();
                let n = activated(d, "{5}", false, vec![], vec![tapped]);
                d.activated[n].exile_creature_card = true;
            },
        ),
        "Distract the Guards" => s(
            &["Freerunning {1}{W}", "Create three 1/1 white Human Rogue creature tokens."],
            |d, t| {
                d.mana_ext.freerunning = ManaCost::parse("{1}{W}");
                let def = t.grown("human_rogue_1_1_white");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 3 }]);
            },
        ),
        "Quest for the Gravelord" => s(
            &[
                "Whenever a creature dies, you may put a quest counter on this enchantment.",
                "Remove three quest counters from this enchantment and sacrifice it: Create a 5/5 black Zombie Giant creature token.",
            ],
            |d, t| {
                // Quest counters are the enchantment's own kind (`kind_counters`), as Hoofprints of the
                // Stag's. A noncreature: "another creature" is every creature (Goblin Sharpshooter's).
                may(d, When::AnotherCreatureDies, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", false, vec![], vec![one(t.grown("zombie_giant_5_5_black"))]);
                d.activated[n].remove_kind_counters = 3;
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Drider" => s(
            &[
                "Whenever this creature deals combat damage to a player, create a 2/1 black Spider creature token with reach and menace.",
            ],
            |d, t| {
                let spider = one(t.grown("spider_2_1_black_reach_menace"));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![spider]);
            },
        ),
        "Akroan Crusader" => s(
            &["Heroic \u{2014} Whenever you cast a spell that targets this creature, create a 1/1 red Soldier creature token with haste."],
            |d, t| {
                on(d, When::YouCastSpellTargetingThis, vec![], vec![one(t.grown("soldier_1_1_red_haste"))]);
            },
        ),
        "Sliversmith" => s(
            &["{1}, {T}, Discard a card: Create a 1/1 colorless Sliver artifact creature token named Metallic Sliver."],
            |d, t| {
                let n = activated(d, "{1}", true, vec![], vec![one(t.grown("metallic_sliver"))]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Forbidden Friendship" => s(
            &["Create a 1/1 red Dinosaur creature token with haste and a 1/1 white Human Soldier creature token."],
            |d, t| {
                let dino = one(t.grown("dinosaur_1_1_red_haste"));
                spell(d, vec![], vec![dino, one(t.grown("human_soldier_1_1_white"))]);
            },
        ),
        "Hellion Crucible" => s(
            &[
                "{T}: Add {C}.",
                "{1}{R}, {T}: Put a pressure counter on this land.",
                "{1}{R}, {T}, Remove two pressure counters from this land and sacrifice it: Create a 4/4 red Hellion creature token with haste.",
            ],
            |d, t| {
                // Pressure counters are the land's own kind (`kind_counters`).
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "{1}{R}", true, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "{1}{R}", true, vec![], vec![one(t.grown("hellion_4_4_red_haste"))]);
                d.activated[n].remove_kind_counters = 2;
                d.activated[n].sacrifice_self = true;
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
    "Court of Embereth",
    "Triceraton Commander",
    "Advent of the Wurm",
    "Lich Lord of Unx",
    "Nuisance Engine",
    "Wurmcoil Larva",
    "Nimblewright Schematic",
    "Totentanz, Swarm Piper",
    "Voracious Vermin",
    "Iron Man, Tony Stark",
    "Stern Lesson",
    "Blot Out the Sky",
    "Return of the Mole Man",
    "Torens, Fist of the Angels",
    "Baron Bertram Graywater",
    "Llanowar Mentor",
    "Kura, the Boundless Sky",
    "Master of Waves",
    "Gelatinous Genesis",
    "Rakka Mar",
    "Hellspur Posse Boss",
    "Sprouting Renewal",
    "Dwarven Hammer",
    "Citizen's Crowbar",
    "Nezumi Linkbreaker",
    "Prickly Pair",
    "Zuko, Avatar Hunter",
    "Flaxen Intruder // Welcome Home",
    "Gremlin Tamer",
    "Stonybrook Schoolmaster",
    "Broodspinner",
    "The Spear of Leonidas",
    "Lita, Mechanical Engineer",
    "The Birth of Meletis",
    "Ashnod, Flesh Mechanist",
    "Distract the Guards",
    "Quest for the Gravelord",
    "Drider",
    "Akroan Crusader",
    "Sliversmith",
    "Forbidden Friendship",
    "Hellion Crucible",
];
