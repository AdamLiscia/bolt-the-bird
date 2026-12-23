//! Cards push 3, desktop lane D4: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPaEffect, LpPbEffect, LpPdCheck, LpPdEffect};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

fn token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Spearbreaker Behemoth" => s(
            &["{1}: Target creature with power 5 or greater gains indestructible until end of turn."],
            |d, _| {
                let big = Filter { creature_min_power: Some(5), ..CREATURE };
                activated(d, "{1}", false, vec![big], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
            },
        ),
        "Pridemalkin" => s(
            &[
                "When this creature enters, put a +1/+1 counter on target creature you control.",
                "Each creature you control with a +1/+1 counter on it has trample.",
            ],
            |d, _| {
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                static_on(d, Scope::YourCreaturesWithCounters, false, Keywords::TRAMPLE);
            },
        ),
        "Flayed One" => s(&["Flesh Flayer — When this creature enters, mill three cards."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
        }),
        // As Seismic Rupture.
        "Rolling Temblor" => s(
            &["Rolling Temblor deals 2 damage to each creature without flying.", "Flashback {4}{R}{R}"],
            |d, _| {
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: true })]);
                d.flashback = ManaCost::parse("{4}{R}{R}");
            },
        ),
        "Hall of Oracles" => s(
            &[
                "{T}: Add {C}.",
                "{1}, {T}: Add one mana of any color.",
                "{T}: Put a +1/+1 counter on target creature. Activate only as a sorcery and only if you've cast an instant or sorcery spell this turn.",
            ],
            |d, _| {
                colorless(d);
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
                let n = activated(d, "", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                d.activated[n].sorcery = true;
                d.activated[n].lpa_only_if = Some(Condition::InstantsSorceriesCastThisTurnAtLeast(1));
            },
        ),
        "Soaring Seacliff" => s(
            &[
                "This land enters tapped.",
                "When this land enters, target creature gains flying until end of turn.",
                "{T}: Add {U}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::FLYING }]);
                d.mana = Some(ManaSource::of(&[Color::Blue]));
            },
        ),
        "Withered Wretch" => s(&["{1}: Exile target card from a graveyard."], |d, _| {
            activated(d, "{1}", false, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
        }),
        // The mill as Nemesis of Reason's, for the player it hit.
        "Merfolk Windrobber" => s(
            &[
                "Whenever this creature deals combat damage to a player, that player mills a card.",
                "Sacrifice this creature: Draw a card. Activate only if an opponent has eight or more cards in their graveyard.",
            ],
            |d, _| {
                let mill = Effect::Mill { who: Who::OpponentThatPlayer, n: 1 };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![mill]);
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].opponent_min_graveyard = 8;
            },
        ),
        "Endless Cockroaches" => s(&["When this creature dies, return it to its owner's hand."], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::ReturnSelfToHand]);
        }),
        "Dunes of the Dead" => s(
            &[
                "{T}: Add {C}.",
                "When this land is put into a graveyard from the battlefield, create a 2/2 black Zombie creature token.",
            ],
            |d, t| {
                colorless(d);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![token(t.zombie, 1)]);
            },
        ),
        // Itself (a Sliver) and the others, as Thrumming Hivepool's.
        "Venom Sliver" => s(&["Sliver creatures you control have deathtouch."], |d, _| {
            static_on(d, Scope::This, false, Keywords::DEATHTOUCH);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::DEATHTOUCH);
        }),
        "Maverick Thopterist" => s(
            &[
                "Improvise",
                "When this creature enters, create two 1/1 colorless Thopter artifact creature tokens with flying.",
            ],
            |d, t| {
                d.mana_ext.improvise = true;
                on(d, When::Enters, vec![], vec![token(t.thopter, 2)]);
            },
        ),
        "Sliver Hivelord" => s(&["Sliver creatures you control have indestructible."], |d, _| {
            static_on(d, Scope::This, false, Keywords::INDESTRUCTIBLE);
            static_on(d, Scope::OtherYourSubtype("Sliver"), false, Keywords::INDESTRUCTIBLE);
        }),
        // The anthem's scope as Cyberdrive Awakener's, unearth as First-Sphere Gargantua's.
        "Skorpekh Lord" => s(
            &[
                "Command Protocols — Other artifact creatures you control get +1/+0 and have menace.",
                "Unearth {2}{B}",
            ],
            |d, _| {
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::MENACE);
                d.statics.last_mut().expect("just added").power = 1;
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Stingerfling Spider" => s(
            &["When this creature enters, you may destroy target creature with flying."],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                may(d, When::Enters, vec![flier], vec![Effect::Destroy(0)]);
            },
        ),
        "Bretagard Stronghold" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G}.",
                "{G}{W}{W}, {T}, Sacrifice this land: Put a +1/+1 counter on each of up to two target creatures you control. They gain vigilance and lifelink until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green]));
                let keywords = Keywords::VIGILANCE.with(Keywords::LIFELINK);
                let effects = vec![
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::Counters { slot: 1, n: 1 },
                    Effect::Grant { slot: 0, keywords },
                    Effect::Grant { slot: 1, keywords },
                ];
                let n = activated(d, "{G}{W}{W}", true, vec![], vec![]);
                d.activated[n].ability = up_to(vec![YOUR_CREATURE, YOUR_CREATURE], effects);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Voidslime's target, its spells instants and sorceries only.
        "Sister of Silence" => s(
            &["Psychic Abomination — When this creature enters, counter target instant spell, sorcery spell, activated ability, or triggered ability."],
            |d, _| {
                let f = Filter { abilities: true, spell_instant_or_sorcery: true, ..SPELL };
                on(d, When::Enters, vec![f], vec![Effect::CounterSpellOrAbility(0)]);
            },
        ),
        "Combine Chrysalis" => s(
            &[
                "Creature tokens you control have flying.",
                "{2}{G}{U}, {T}, Sacrifice a token: Create a 4/4 green Beast creature token. Activate only as a sorcery.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatureTokens, false, Keywords::FLYING);
                let n = activated(d, "{2}{G}{U}", true, vec![], vec![token(t.grown("beast_4_4_green"), 1)]);
                d.activated[n].sacrifice_token = true;
                d.activated[n].sorcery = true;
            },
        ),
        // As Ral, Storm Conduit's −2.
        "Tzaangor Shaman" => s(
            &["Sorcerous Elixir — Whenever this creature deals combat damage to a player, copy the next instant or sorcery spell you cast this turn when you cast it. You may choose new targets for the copy."],
            |d, _| {
                let n = d.triggers.len() + 1;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(n)]);
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
            },
        ),
        // Strive as Solidarity of Heroes': one mode per number of targets, up to five.
        "Consign to Dust" => s(
            &[
                "Strive — This spell costs {2}{G} more to cast for each target beyond the first.",
                "Destroy any number of target artifacts and/or enchantments.",
            ],
            |d, _| {
                d.mana_ext.w4c_bugs18.leaves_at_once = true;
                d.modes = (1..=5u8)
                    .map(|k| Ability::new(vec![ARTIFACT_OR_ENCHANTMENT; k as usize], (0..k).map(Effect::Destroy).collect()))
                    .collect();
                d.mode_costs = ["{0}", "{2}{G}", "{4}{G}{G}", "{6}{G}{G}{G}", "{8}{G}{G}{G}{G}"]
                    .map(|c| ManaCost::parse(c).expect("cost"))
                    .to_vec();
            },
        ),
        "Bandit's Haul" => s(
            &[
                "Whenever you commit a crime, put a loot counter on this artifact. This ability triggers only once each turn.",
                "{T}: Add one mana of any color.",
                "{2}, {T}, Remove two loot counters from this artifact: Draw a card.",
            ],
            |d, _| {
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![Effect::KindCounterSelf(1)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 2;
            },
        ),
        // The second trigger as Zodiark's ("another creature": Thraximundar sacrificed gets no counter
        // either way, since he's gone).
        "Thraximundar" => s(
            &[
                "Whenever Thraximundar attacks, defending player sacrifices a creature of their choice.",
                "Whenever a player sacrifices a creature, you may put a +1/+1 counter on Thraximundar.",
            ],
            |d, _| {
                on(d, When::Attacks, vec![], vec![Effect::SacrificeCreatures { who: Who::DefendingPlayer, n: 1 }]);
                d.gr_pc.round7_state = true; // turns on the hook that fires the next trigger
                may(d, When::GrPcPlayerSacrificesAnotherCreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Schema Thief" => s(
            &["Whenever this creature deals combat damage to a player, create a token that's a copy of target artifact that player controls."],
            |d, _| {
                let theirs = Filter { mp_that_player: true, controller: Controller::Opponent, ..ARTIFACT };
                let copy = Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: false };
                on(d, When::DealsCombatDamageToPlayer, vec![theirs], vec![copy]);
            },
        ),
        "Plan for All Outcomes" => s(
            &[
                "When this enchantment enters, the owner of up to one other target nonland permanent puts it on their choice of the top or bottom of their library.",
                "Whenever you cast your first noncreature spell each turn, empower Jace 1.",
            ],
            |d, t| {
                let other = Filter { other: true, controller: Controller::Any, ..OPP_NONLAND };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Tuck(0)]) });
                let jace = Effect::LaneLpPb(LpPbEffect::G13(bolt_core::G13Effect::EmpowerJace { n: 1, def: t.grown("jace_empower") }));
                on(d, When::YouCastFirstNoncreature, vec![], vec![jace]);
            },
        ),
        // Crew as Great Gilded Boat's, lent to each Vehicle as The Odd Acorn Gang lends to Squirrels.
        "Kotori, Pilot Prodigy" => s(
            &[
                "Vehicles you control have crew 2.",
                "At the beginning of combat on your turn, target artifact creature you control gains lifelink and vigilance until end of turn.",
            ],
            |d, _| {
                let crew = Activated { crew: 2, ability: Ability::new(vec![], vec![Effect::CrewedSelf]), ..Activated::default() };
                d.subtype_you_control_has = Some(("Vehicle", vec![crew]));
                let yours = Filter { artifact_cards: true, ..YOUR_CREATURE };
                let keywords = Keywords::LIFELINK.with(Keywords::VIGILANCE);
                on(d, When::BeginCombatYourTurn, vec![yours], vec![Effect::Grant { slot: 0, keywords }]);
            },
        ),
        // Two different players (as Wheel and Deal's targets).
        "Cybernetica Datasmith" => s(
            &[
                "Protection from Robots",
                "Field Reprogramming \u{2014} {U}, {T}: Target player draws a card. Another target player creates a 4/4 colorless Robot artifact creature token with \"This token can't block.\"",
            ],
            |d, t| {
                d.protection_from_subtype = Some("Robot");
                d.lp_pb.distinct_player_targets = true;
                let robot = t.grown("robot_4_4_artifact_cant_block");
                let effects = vec![
                    Effect::Draw { who: Who::TargetPlayer(0), n: 1 },
                    Effect::CreateToken { who: Who::TargetPlayer(1), def: robot, n: 1 },
                ];
                activated(d, "{U}", true, vec![Filter::PLAYER, Filter::PLAYER], effects);
            },
        ),
        _ => None,
    }
}

pub const W3_D4_SCRIPTED: &[&str] = &[
    "Spearbreaker Behemoth",
    "Pridemalkin",
    "Flayed One",
    "Rolling Temblor",
    "Hall of Oracles",
    "Soaring Seacliff",
    "Withered Wretch",
    "Merfolk Windrobber",
    "Endless Cockroaches",
    "Dunes of the Dead",
    "Venom Sliver",
    "Maverick Thopterist",
    "Sliver Hivelord",
    "Skorpekh Lord",
    "Stingerfling Spider",
    "Bretagard Stronghold",
    "Sister of Silence",
    "Combine Chrysalis",
    "Tzaangor Shaman",
    "Consign to Dust",
    "Bandit's Haul",
    "Thraximundar",
    "Schema Thief",
    "Plan for All Outcomes",
    "Kotori, Pilot Prodigy",
    "Cybernetica Datasmith",
];
