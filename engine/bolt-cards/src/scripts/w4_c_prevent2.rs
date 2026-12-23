//! Push 4 core piece prevent2: more damage prevention, redirection for a turn, and a permanent's
//! protection from your opponents (bolt-core/src/game/w4c_prevent2.rs; statics in w4c_dmgmod.rs). Card
//! text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_prevent2.rs.

use super::*;
use bolt_core::game::w3c_a::{W3cACount as N, W3cAWhat as What, W3cAWho as W};
use bolt_core::game::w3c_g::W3cGEffect;
use bolt_core::game::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource};
use bolt_core::game::w4c_prevent::{W4cPreventEffect, W4cPreventFrom, W4cPreventShield, W4cPreventTo};
use bolt_core::game::w4c_prevent2::W4cPrevent2Effect as Prevent;
use bolt_core::{LpPdEffect, W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEN, W3cEPool, W3cEThen, W3cEWho};

static SANWELL: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::W4cPrevent2ThisWhileYourArtifactCreatureAttacks,
    kind: DmgKind::Any,
    change: DmgChange::PreventAll,
}];
static HERB: &[DmgMod] = &[DmgMod {
    source: DmgSource::W4cPrevent2Opponents,
    to: DmgRecipient::W4cPrevent2You,
    kind: DmgKind::Any,
    change: DmgChange::W4cPrevent2Some(1),
}];
static THUNDERSTAFF: &[DmgMod] = &[DmgMod {
    source: DmgSource::W4cPrevent2CreatureWhileThisUntapped,
    to: DmgRecipient::W4cPrevent2You,
    kind: DmgKind::Combat,
    change: DmgChange::W4cPrevent2Some(1),
}];
static FLAMECALLER: &[DmgMod] = &[DmgMod {
    source: DmgSource::W4cPrevent2YoursOfSubtypes(&["Lizard", "Mouse", "Otter", "Raccoon"]),
    to: DmgRecipient::Anyone,
    kind: DmgKind::Any,
    change: DmgChange::Plus(1),
}];
static ANTI_VENOM: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::This,
    kind: DmgKind::Any,
    change: DmgChange::PreventAddCounters,
}];
static DELIVERANCE: W4cPreventShield = W4cPreventShield {
    from: W4cPreventFrom::Any,
    to: W4cPreventTo::You,
    combat_only: true,
    you_gain_that_much: false,
};

const INSTANT_OR_SORCERY: Filter = Filter {
    spell_instant_or_sorcery: true,
    ..SPELL
};
const YOUR_PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    controller: Controller::You,
    ..Filter::ANY
};

const fn prevent(e: Prevent) -> Effect {
    Effect::LaneW4cPrevent2(e)
}

/// "Choose two —": the pairs of `parts`, in the order printed. A part gets the number of its first slot.
fn pairs(parts: &[&dyn Fn(u8) -> (Vec<Filter>, Vec<Effect>)]) -> Vec<Ability> {
    let mut all = Vec::new();
    for (i, a) in parts.iter().enumerate() {
        for b in &parts[i + 1..] {
            let (mut targets, mut effects) = a(0);
            let (more, then) = b(targets.len() as u8);
            targets.extend(more);
            effects.extend(then);
            all.push(Ability::new(targets, effects));
        }
    }
    all
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The damage part as Phantom Nishoba's (game/w3c_h.rs).
        "Unbreathing Horde" => s(
            &[
                "This creature enters with a +1/+1 counter on it for each other Zombie you control and each Zombie card in your graveyard.",
                "If this creature would be dealt damage, prevent that damage and remove a +1/+1 counter from it.",
            ],
            |d, _| {
                const ZOMBIES: What = What::sub(&["Zombie"]);
                const OTHERS: What = What { other: true, ..ZOMBIES };
                static BOTH: &[N] = &[N::Permanents(W::You, OTHERS), N::Cards(W::You, ZOMBIES)];
                d.subsystems.w3c_a.enters_counters = Some(N::Sum(BOTH));
                d.zones.w4c_prevent2.counts_itself_in_graveyard = true;
                d.zones.w4c_prevent2.phantom_if_unpreventable = true;
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.phantom = true;
            },
        ),
        "Sanwell, Avenger Ace" => s(
            &[
                "As long as an artifact creature you control is attacking, prevent all damage that would be dealt to Sanwell.",
                "Whenever Sanwell becomes tapped, exile the top six cards of your library. You may cast a Vehicle or artifact creature spell from among them. Then put the rest on the bottom of your library in a random order.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = SANWELL;
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(6),
                    play: None,
                    link: false,
                    face_down: false,
                });
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::JustExiled,
                    cards: W3cECards::VehicleOrArtifactCreature,
                    mv: W3cEMv::Any,
                    one: true,
                    free: false,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: true,
                    then: W3cEThen::Nothing,
                });
                on(d, When::BecomesTapped, vec![], vec![exile, cast]);
            },
        ),
        "Angel of Salvation" => s(
            &[
                "Flash; convoke",
                "When this creature enters, prevent the next 5 damage that would be dealt this turn to any number of targets, divided as you choose.",
            ],
            |d, _| {
                d.mana_ext.convoke = true;
                // "Any number": up to five targets, each given at least 1 (as Violent Eruption).
                let mut divided = up_to(vec![Filter::ANY; 5], vec![prevent(Prevent::NextDivided)]);
                divided.divide = 5;
                d.triggers.push(Trigger { when: When::Enters, ability: divided });
            },
        ),
        "Dromoka's Command" => s(
            &[
                "Choose two —",
                "• Prevent all damage target instant or sorcery spell would deal this turn.",
                "• Target player sacrifices an enchantment of their choice.",
                "• Put a +1/+1 counter on target creature.",
                "• Target creature you control fights target creature you don't control.",
            ],
            |d, _| {
                d.modes = pairs(&[
                    &|at| (vec![INSTANT_OR_SORCERY], vec![prevent(Prevent::SpellDealsNone(at))]),
                    &|at| (vec![Filter::PLAYER], vec![prevent(Prevent::PlayerSacrificesEnchantment(at))]),
                    &|at| (vec![CREATURE], vec![Effect::Counters { slot: at, n: 1 }]),
                    &|at| (vec![YOUR_CREATURE, OPP_CREATURE], vec![Effect::FightBetween { a: at, b: at + 1 }]),
                ]);
            },
        ),
        "Heart-Shaped Herb" => s(
            &[
                "If a source an opponent controls would deal damage to you, prevent 1 of that damage.",
                "{2}, {T}, Sacrifice this artifact: You may sacrifice a creature. If you do, return that card to the battlefield under its owner's control with three +1/+1 counters on it and you become the monarch.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = HERB;
                // "Another": other than the artifact itself, which is gone.
                let back = prevent(Prevent::ReturnSacrificedWithCounters(3));
                let effects = vec![Effect::MaySacrificeAnother, back, Effect::BecomeMonarch];
                let n = activated(d, "{2}", true, vec![], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Heroic Sacrifice" => s(
            &["Choose target creature you control. Until end of turn, all damage that would be dealt to you and creatures you control is dealt to the chosen creature instead . When that creature dies this turn, put its counters on up to one target creature you control and draw a card."],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![prevent(Prevent::RedirectToSlot { slot: 0, dies: 0 })]);
                let ability = up_to(vec![YOUR_CREATURE], vec![prevent(Prevent::PutItsCountersOn(0)), draw(1)]);
                d.triggers.push(Trigger { when: When::Never, ability }); // trigger 0
            },
        ),
        "Cliffside Rescuer" => s(
            &["{T}, Sacrifice this creature: Target permanent you control gains protection from each of your opponents until end of turn."],
            |d, _| {
                let effects = vec![prevent(Prevent::ProtectFromOpponents(0))];
                let n = activated(d, "", true, vec![YOUR_PERMANENT], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Druid's Deliverance" => s(
            &["Prevent all combat damage that would be dealt to you this turn. Populate."],
            |d, _| {
                let shield = Effect::LaneW4cPrevent(W4cPreventEffect::ThisTurn(&DELIVERANCE));
                spell(d, vec![], vec![shield, Effect::Populate]);
            },
        ),
        "Impulsive Maneuvers" => s(
            &["Whenever a creature attacks, flip a coin. If you win the flip, the next time that creature would deal combat damage this turn, it deals double that damage instead. If you lose the flip, the next time that creature would deal combat damage this turn, prevent that damage."],
            |d, _| {
                const WIN: &[Effect] = &[prevent(Prevent::NextCombatDamage { double: true })];
                const LOSE: &[Effect] = &[prevent(Prevent::NextCombatDamage { double: false })];
                let flip = Effect::LaneW3cG(W3cGEffect::Flip { win: WIN, lose: LOSE });
                on(d, When::W4cPrevent2CreatureAttacks, vec![], vec![flip]);
            },
        ),
        // ----- More cards on the same pieces -----
        "Trained Pronghorn" => s(
            &["Discard a card: Prevent all damage that would be dealt to this creature this turn."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![prevent(Prevent::ShieldSource)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Gatta and Luzzu" => s(
            &["When Gatta and Luzzu enters, choose target creature you control. If damage would be dealt to that creature this turn, prevent that damage and put that many +1/+1 counters on it."],
            |d, _| on(d, When::Enters, vec![YOUR_CREATURE], vec![prevent(Prevent::ShieldSlotAddCounters(0))]),
        ),
        "Mutational Advantage" => s(
            &["Permanents you control with counters on them gain hexproof and indestructible until end of turn. Prevent all damage that would be dealt to those permanents this turn. Proliferate."],
            |d, _| spell(d, vec![], vec![prevent(Prevent::GuardYourPermanentsWithCounters), Effect::Proliferate]),
        ),
        "Thunderstaff" => s(
            &[
                "As long as this artifact is untapped, if a creature would deal combat damage to you, prevent 1 of that damage.",
                "{2}, {T}: Attacking creatures get +1/+0 until end of turn.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = THUNDERSTAFF;
                activated(d, "{2}", true, vec![], vec![Effect::LaneLpPd(LpPdEffect::PumpAllAttackers(1))]);
            },
        ),
        "Valley Flamecaller" => s(
            &["If a Lizard, Mouse, Otter, or Raccoon you control would deal damage to a permanent or player, it deals that much damage plus 1 instead."],
            |d, _| d.zones.w4c_dmgmod.mods = FLAMECALLER,
        ),
        "Anti-Venom, Horrifying Healer" => s(
            &[
                "When Anti-Venom enters, if he was cast, return target creature card from your graveyard to the battlefield.",
                "If damage would be dealt to Anti-Venom, prevent that damage and put that many +1/+1 counters on him.",
            ],
            |d, _| {
                d.zones.w4c_dmgmod.mods = ANTI_VENOM;
                let card = graveyard_cards(true, Controller::You);
                on_if(d, Condition::CastIt, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        // Pariah's redirection.
        "With Great Power . . ." => s(
            &[
                "Enchant creature you control",
                "Enchanted creature gets +2/+2 for each Aura and Equipment attached to it.",
                "All damage that would be dealt to you is dealt to enchanted creature instead.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                attached(d, false, 2, 2, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(Scale::PerAuraOrEquipmentAttachedToIt);
                d.zones.damage_to_you_to_enchanted = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_PREVENT2_SCRIPTED: &[&str] = &[
    "Unbreathing Horde",
    "Sanwell, Avenger Ace",
    "Angel of Salvation",
    "Dromoka's Command",
    "Heart-Shaped Herb",
    "Heroic Sacrifice",
    "Cliffside Rescuer",
    "Druid's Deliverance",
    "Impulsive Maneuvers",
    "Trained Pronghorn",
    "Gatta and Luzzu",
    "Mutational Advantage",
    "Thunderstaff",
    "Valley Flamecaller",
    "Anti-Venom, Horrifying Healer",
    "With Great Power . . .",
];
