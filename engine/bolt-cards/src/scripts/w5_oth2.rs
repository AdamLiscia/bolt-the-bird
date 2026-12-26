//! Cards push 5, round 2 lane oth2: parked demand cards that core lane oth2's pieces unlock
//! (bolt-core game/w5c_oth2.rs: evasion, damage doublers, "draw two instead", casting turns,
//! creature-or-X targets and a few effects), plus cards whose pieces already existed. Card text:
//! assets/CMD_oracle.json and assets/CMD_oracle_ext.json. Tests: tests/w5_oth2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAWhat, W3cAWho};
use bolt_core::{
    LpNEffect, LpPaEffect, T8Effect, W5cMeta5Cond, W5cMeta5Effect, W5cOth2Effect, W5cOth2Only, W5cOth2Sources,
};

fn lane(e: W5cOth2Effect) -> Effect {
    Effect::LaneW5cOth2(e)
}

/// "target creature or Spacecraft" (a Spacecraft is an artifact; one that isn't a creature yet).
const CREATURE_OR_SPACECRAFT: Filter = Filter {
    artifacts: true,
    w5c_oth2: W5cOth2Only::CreatureOrSubtype("Spacecraft"),
    ..CREATURE
};

/// "Enchant permanent": any permanent, and the Aura stays on any permanent.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    w5c_oth2: W5cOth2Only::AnyPermanent,
    ..Filter::ANY
};

const ARTIFACT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

/// A card in your graveyard that passes `only`.
const fn your_card(only: W5cOth2Only) -> Filter {
    Filter {
        w5c_oth2: only,
        ..graveyard_cards(false, Controller::You)
    }
}

/// Auras on the battlefield (anyone's).
static AURAS: W3cACount = W3cACount::Permanents(W3cAWho::Everyone, W3cAWhat::sub(&["Aura"]));

/// Wizards you control.
static WIZARDS: W3cACount = W3cACount::Permanents(W3cAWho::You, W3cAWhat::sub(&["Wizard"]));
static FOUR_WIZARDS: W5cMeta5Cond = W5cMeta5Cond::CountAtLeast(&WIZARDS, 4);

/// "Choose three. You may choose the same mode more than once.": every multiset of three of the
/// three modes is one mode (10), as Wretched Confluence (scripts/pre_rb.rs). `part(i, slot)` is mode
/// `i` on target slot `slot`; neighbouring slots alternate `other` (a no-op for a spell's targets)
/// so a mode chosen twice keeps two "target" words and may name the same object twice.
fn confluence(d: &mut CardDef, part: impl Fn(usize, u8, bool) -> (Filter, Vec<Effect>)) {
    let mut sets = Vec::new();
    for a in 0..3 {
        for b in a..3 {
            for c in b..3 {
                let mut targets = Vec::new();
                let mut effects = Vec::new();
                for (k, i) in [a, b, c].into_iter().enumerate() {
                    let (f, e) = part(i, k as u8, k % 2 == 1);
                    targets.push(f);
                    effects.extend(e);
                }
                sets.push(Ability::new(targets, effects));
            }
        }
    }
    modes(d, sets);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- evasion and targeting ----
        "Dauthi Horror" => s(&["This creature can't be blocked by white creatures."], |d, _| {
            d.lp_pb.w5c_oth2.unblockable_by_color = Some(0);
        }),
        // Reach doesn't let a creature block it (only flying does).
        "Silhana Ledgewalker" => s(&["This creature can't be blocked except by creatures with flying."], |d, _| {
            d.lp_pb.w5c_oth2.unblockable_except_flying = true;
        }),
        "Species 8472" => s(
            &[
                "Strange new worlds — When this creature enters, you gain life equal to the number of differently named lands you control.",
                "This creature can't be blocked by artifact creatures.",
                "This creature can't be the target of abilities from artifact sources your opponents control.",
            ],
            |d, _| {
                let lands = W3cACount::DistinctNames(W3cAWho::You, W3cAWhat::LAND);
                let gain = W3cAEffect::Run(lands, W3cADo::GainLife(W3cAWho::You)).effect();
                on(d, When::Enters, vec![], vec![gain]);
                d.lp_pb.w5c_oth2.unblockable_by_artifact_creatures = true;
                d.lp_pb.w5c_oth2.untargetable_by_opponents_artifact_abilities = true;
            },
        ),
        "Aura Gnarlid" => s(
            &[
                "Creatures with power less than this creature's power can't block it.",
                "This creature gets +1/+1 for each Aura on the battlefield.",
            ],
            |d, _| {
                d.not_blocked_by_lesser_power = true;
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(AURAS.scale()));
            },
        ),
        // ---- damage doublers ----
        "Angrath's Marauders" => s(
            &["If a source you control would deal damage to a permanent or player, it deals double that damage to that permanent or player instead."],
            |d, _| d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::All),
        ),
        "Collective Inferno" => s(
            &[
                "Convoke",
                "As this enchantment enters, choose a creature type.",
                "Double all damage that sources you control of the chosen type would deal.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                d.choose_creature_type = true;
                d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::ChosenType);
            },
        ),
        "Uncivil Unrest" => s(
            &[
                "Nontoken creatures you control have riot.",
                "If a creature you control with a +1/+1 counter on it would deal damage to a permanent or player, it deals double that damage instead.",
            ],
            |d, _| {
                d.your_nontoken_creatures_have_riot = true;
                d.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::CreatureWithPlusCounter);
            },
        ),
        // "Then if you control four or more Wizards" is checked as the trigger resolves, after the
        // token is made (lane meta5's branch).
        "Kuja, Genome Sorcerer // Trance Kuja, Fate Defied" => s(
            &[
                "At the beginning of your end step, create a tapped 0/1 black Wizard creature token with \"Whenever you cast a noncreature spell, this token deals 1 damage to each opponent.\" Then if you control four or more Wizards, transform Kuja.",
                "Back: Flare Star — If a Wizard you control would deal damage to a permanent or player, it deals double that damage instead.",
            ],
            |d, t| {
                let token = Effect::CreateTokensTapped { def: t.wizard_ping, n: 1 };
                let flip = Effect::LaneW5cMeta5(W5cMeta5Effect::If {
                    cond: &FOUR_WIZARDS,
                    then: &[Effect::TransformSelf],
                    otherwise: &[],
                });
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![token, flip]);
                let b = d.back.as_deref_mut().expect("Trance Kuja");
                b.lp_pb.w5c_oth2.doubles_damage = Some(W5cOth2Sources::Subtype("Wizard"));
            },
        ),
        // ---- delayed token removal ----
        "Old Hob, Alleycat Blues" => s(
            &[
                "At the beginning of combat on your turn, create a 2/2 red Mutant creature token. It gains haste until end of turn. Destroy it at the beginning of the next end step.",
                "{1}{W}: Target attacking creature token gains indestructible until end of turn.",
            ],
            |d, t| {
                let mutant = Effect::CreateToken { who: Who::You, def: t.grown("mutant"), n: 1 };
                let haste = Effect::GrantCreated(Keywords::HASTE);
                let doom = lane(W5cOth2Effect::DoomCreatedAtNextEnd);
                on(d, When::BeginCombatYourTurn, vec![], vec![mutant, haste, doom]);
                let token = Filter { tokens_only: true, attacking: true, ..CREATURE };
                activated(d, "{1}{W}", false, vec![token], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        "Kav Landseeker" => s(
            &["When this creature enters, create a Lander token. At the beginning of the end step on your next turn, sacrifice that token."],
            |d, t| {
                let lander = Effect::CreateToken { who: Who::You, def: t.lander, n: 1 };
                on(d, When::Enters, vec![], vec![lander, lane(W5cOth2Effect::SacrificeCreatedAtYourNextEnd)]);
            },
        ),
        // ---- creature-or-X targets ----
        "Gravkill" => s(&["Exile target creature or Spacecraft."], |d, _| {
            spell(d, vec![CREATURE_OR_SPACECRAFT], vec![Effect::Exile(0)]);
        }),
        "Embrace Oblivion" => s(
            &[
                "As an additional cost to cast this spell, sacrifice an artifact or creature.",
                "Destroy target creature or Spacecraft.",
            ],
            |d, _| {
                d.extra_cost = Some(ExtraCost::SacrificeArtifactOrCreature);
                spell(d, vec![CREATURE_OR_SPACECRAFT], vec![Effect::Destroy(0)]);
            },
        ),
        "70,000 Light-Years from Home" => s(
            &["Exile target creature or Spacecraft. Its controller may search their library for a basic land card, reveal it, put it into their hand, then shuffle."],
            |d, _| {
                spell(d, vec![CREATURE_OR_SPACECRAFT], vec![lane(W5cOth2Effect::ExileThenControllerMayFetchBasic(0))]);
            },
        ),
        // Two identical card slots are one "one or two targets" word (no card twice).
        "Archenemy's Charm" => s(
            &[
                "Choose one —",
                "\u{2022} Exile target creature or planeswalker.",
                "\u{2022} Return one or two target creature and/or planeswalker cards from your graveyard to your hand.",
                "\u{2022} Put two +1/+1 counters on target creature you control. It gains lifelink until end of turn.",
            ],
            |d, _| {
                let card = your_card(W5cOth2Only::CreatureOrPlaneswalker);
                let mut two = Ability::new(vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                two.min_targets = Some(1);
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE_OR_PLANESWALKER], vec![Effect::Exile(0)]),
                        two,
                        Ability::new(
                            vec![YOUR_CREATURE],
                            vec![Effect::Counters { slot: 0, n: 2 }, Effect::Grant { slot: 0, keywords: Keywords::LIFELINK }],
                        ),
                    ],
                );
            },
        ),
        "Broodheart Engine" => s(
            &[
                "At the beginning of your upkeep, surveil 1.",
                "{2}{B}{G}, {T}, Sacrifice this artifact: Return target creature or Vehicle card from your graveyard to the battlefield. Activate only as a sorcery.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
                let card = your_card(W5cOth2Only::CreatureOrSubtype("Vehicle"));
                let n = activated(d, "{2}{B}{G}", true, vec![card], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Tractor Beam" => s(
            &[
                "Enchant creature or Spacecraft",
                "When this Aura enters, tap enchanted permanent.",
                "You control enchanted permanent.",
                "Enchanted permanent doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE_OR_SPACECRAFT], vec![]));
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.controls_enchanted = true;
                d.enchanted_doesnt_untap = true;
            },
        ),
        // ---- effects ----
        "Gomazoa" => s(
            &["{T}: Put this creature and each creature it's blocking on top of their owners' libraries, then those players shuffle."],
            |d, _| {
                activated(d, "", true, vec![], vec![lane(W5cOth2Effect::TuckSelfAndBlocked)]);
            },
        ),
        "Duskmantle Seer" => s(
            &["At the beginning of your upkeep, each player reveals the top card of their library, loses life equal to that card's mana value, then puts it into their hand."],
            |d, _| {
                let each = lane(W5cOth2Effect::EachPlayerRevealsTopLosesManaValueToHand);
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![each]);
            },
        ),
        "Shields of Velis Vel" => s(
            &["Changeling", "Creatures target player controls get +0/+1 and gain all creature types until end of turn."],
            |d, _| {
                d.changeling = true;
                let pump = Effect::PumpAll { who: Who::TargetPlayer(0), power: 0, toughness: 1 };
                spell(d, vec![Filter::PLAYER], vec![pump, lane(W5cOth2Effect::AllCreatureTypesEot(Who::TargetPlayer(0)))]);
            },
        ),
        "Mr. Spock, Science Officer" => s(&["If you would draw a card, draw two cards instead."], |d, _| {
            d.lp_pb.w5c_oth2.draws_two_instead = true;
        }),
        "Serra Avenger" => s(&["You can't cast Serra Avenger during your first, second, or third turns of the game."], |d, _| {
            d.lp_pb.w5c_oth2.cant_cast_in_first_turns = 3;
        }),
        // ---- existing pieces ----
        // Lane post1's "can't attack or block unless" with the core's "another creature with power
        // 4 or greater" condition.
        "Rhonas the Indomitable" => s(
            &[
                "Rhonas can't attack or block unless you control another creature with power 4 or greater.",
                "{2}{G}: Another target creature gets +2/+0 and gains trample until end of turn.",
            ],
            |d, _| {
                d.lp_pb.w5c_post1.fights_only_if = Some(Condition::ControlAnotherPowerAtLeast(4));
                let another = Filter { other: true, ..CREATURE };
                let pump = Effect::Pump { slot: 0, power: 2, toughness: 0 };
                activated(d, "{2}{G}", false, vec![another], vec![pump, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }]);
            },
        ),
        // Lane cond's Aura flag and lane K's "can't attack or block".
        "Faith's Fetters" => s(
            &[
                "Enchant permanent",
                "When this Aura enters, you gain 4 life.",
                "Enchanted permanent can't attack or block, and its activated abilities can't be activated unless they're mana abilities.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![PERMANENT], vec![]));
                on(d, When::Enters, vec![], vec![Effect::GainLife { who: Who::You, n: 4 }]);
                d.zones.enchanted_cant_attack_or_block = true;
                d.lp_pb.w5c_cond.enchanted_stops_nonmana_activations = true;
            },
        ),
        // Rad counters as Screeching Scorchbeast's: trigger 0 is the rad trigger.
        "Megaton's Fate" => s(
            &[
                "Choose one —",
                "\u{2022} Disarm — Destroy target artifact. Create four Treasure tokens.",
                "\u{2022} Detonate — Megaton's Fate deals 8 damage to each creature. Each player gets four rad counters.",
            ],
            |d, t| {
                let treasures = Effect::CreateToken { who: Who::You, def: t.treasure, n: 4 };
                let rad = Effect::LaneLpN(LpNEffect::GetRad { who: Who::You, each_player: true, n: 4, trigger: 0 });
                let all = damage(8, Recipient::EachCreature { without_flying: false });
                modes(
                    d,
                    vec![
                        Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0), treasures]),
                        Ability::new(vec![], vec![all, rad]),
                    ],
                );
                on(d, When::Never, vec![], vec![Effect::LaneT8(T8Effect::RadMill)]);
            },
        ),
        // ---- repeated modes ----
        "Cabaretti Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Create a token that's a copy of target creature you control. It gains haste. Sacrifice it at the beginning of the next end step.",
                "\u{2022} Exile target artifact or enchantment.",
                "\u{2022} Creatures target player controls get +1/+1 and gain first strike until end of turn.",
            ],
            |d, _| {
                confluence(d, |i, slot, other| match i {
                    0 => (
                        Filter { other, ..YOUR_CREATURE },
                        vec![Effect::CopyToken { slot: Some(slot), haste_and_sacrifice: true, extra_subtype: None }],
                    ),
                    1 => (Filter { other, ..ARTIFACT_OR_ENCHANTMENT }, vec![Effect::Exile(slot)]),
                    _ => (
                        Filter { other, ..Filter::PLAYER },
                        vec![
                            Effect::PumpAll { who: Who::TargetPlayer(slot), power: 1, toughness: 1 },
                            Effect::GrantAll { who: Who::TargetPlayer(slot), keywords: Keywords::FIRST_STRIKE },
                        ],
                    ),
                });
            },
        ),
        "Maestros Confluence" => s(
            &[
                "Choose three. You may choose the same mode more than once.",
                "\u{2022} Return target monocolored instant or sorcery card from your graveyard to your hand.",
                "\u{2022} Target creature gets -3/-3 until end of turn.",
                "\u{2022} Goad each creature target player controls.",
            ],
            |d, _| {
                confluence(d, |i, slot, other| match i {
                    0 => (
                        Filter {
                            other,
                            instant_or_sorcery: true,
                            monocolored: true,
                            ..graveyard_cards(false, Controller::You)
                        },
                        vec![Effect::Bounce(slot)],
                    ),
                    1 => (Filter { other, ..CREATURE }, vec![Effect::Pump { slot, power: -3, toughness: -3 }]),
                    _ => (
                        Filter { other, ..Filter::PLAYER },
                        vec![Effect::LaneLpPa(LpPaEffect::GoadAllOfSlotPlayer(slot))],
                    ),
                });
            },
        ),
        _ => None,
    }
}

pub const W5_OTH2_SCRIPTED: &[&str] = &[
    "Dauthi Horror",
    "Silhana Ledgewalker",
    "Species 8472",
    "Aura Gnarlid",
    "Angrath's Marauders",
    "Collective Inferno",
    "Uncivil Unrest",
    "Kuja, Genome Sorcerer // Trance Kuja, Fate Defied",
    "Old Hob, Alleycat Blues",
    "Kav Landseeker",
    "Gravkill",
    "Embrace Oblivion",
    "70,000 Light-Years from Home",
    "Archenemy's Charm",
    "Broodheart Engine",
    "Tractor Beam",
    "Gomazoa",
    "Duskmantle Seer",
    "Shields of Velis Vel",
    "Mr. Spock, Science Officer",
    "Serra Avenger",
    "Rhonas the Indomitable",
    "Faith's Fetters",
    "Megaton's Fate",
    "Cabaretti Confluence",
    "Maestros Confluence",
];
