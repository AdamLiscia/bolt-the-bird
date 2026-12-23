//! Cards push 4 core, lane dmgchange: damage changes, "that ability triggers an additional time" for
//! damage and attacks, exchanged power, discards of land or nonland cards (bolt-core
//! game/w4c_dmgchange.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_dmgchange.rs.

use super::*;
use bolt_core::game::w4c_dmgchange::W4cDmgchangeEffect as Dc;
use bolt_core::game::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource};
use bolt_core::{LpPbEffect, T8Effect, W3cDAmount, W3cDCond, W4cCtypeDoubler};

static SAWHORN: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::W4cDmgchangeChosenPlayerOrTheirs,
    kind: DmgKind::Any,
    change: DmgChange::Times(2),
}];
static TORTURE_PIT: &[DmgMod] = &[DmgMod {
    source: DmgSource::W4cDmgchangeYoursRightDoor,
    to: DmgRecipient::W4cDmgchangeOpponent,
    kind: DmgKind::Noncombat,
    change: DmgChange::Plus(2),
}];
static DROGSKOL: &[DmgMod] = &[DmgMod {
    source: DmgSource::Any,
    to: DmgRecipient::W4cDmgchangeYours("Spirit"),
    kind: DmgKind::Noncombat,
    change: DmgChange::PreventAll,
}];

const fn dc(e: Dc) -> Effect {
    Effect::LaneW4cDmgchange(e)
}

/// Melee (CR 702.121a).
fn melee(d: &mut CardDef) {
    on(
        d,
        When::Attacks,
        vec![],
        vec![Effect::LaneLpPb(LpPbEffect::GrowMelee)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Drogskol Reinforcements" => s(
            &[
                "Melee",
                "Other Spirits you control have melee.",
                "Prevent all noncombat damage that would be dealt to Spirits you control.",
            ],
            |d, _| {
                melee(d);
                let when = When::W4cYourOtherSubtypeAttacksGranted("Spirit");
                on(d, when, vec![], vec![dc(Dc::GrantedMelee)]);
                d.zones.w4c_dmgmod.mods = DROGSKOL;
            },
        ),
        "Felix Five-Boots" => s(
            &[
                "Menace, ward {2}",
                "If a creature you control dealing combat damage to a player causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::YourCreatureHitsPlayer);
            },
        ),
        "Fiery Encore" => s(
            &[
                "Discard a card, then draw a card. When you discard a nonland card this way, Fiery Encore deals damage equal to that card's mana value to target creature or planeswalker.",
                "Storm",
            ],
            |d, _| {
                on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
                let n = d.triggers.len();
                on(d, When::Never, vec![CREATURE_OR_PLANESWALKER], vec![Effect::DamageAmountTo(0)]);
                let effects = vec![
                    Effect::LaneT8(T8Effect::DiscardOneRemembered),
                    draw(1),
                    dc(Dc::ReflexiveNonlandManaValue(n)),
                ];
                spell(d, vec![], effects);
            },
        ),
        "Gallifrey Falls // No More" => s(
            &[
                "Gallifrey Falls deals 4 damage to each creature. If a creature dealt damage this way would die this turn, exile it instead.",
                "Fuse",
                "Split: Any number of target creatures you control phase out.",
                "Split: Fuse",
            ],
            |d, _| {
                // "Any number": as Sweet-Gum Recluse, a slot for each up to 12.
                let falls = dc(Dc::DamageEachCreatureExileIfDies(4));
                let out = |effects| up_to(vec![YOUR_CREATURE; 12], effects);
                spell(d, vec![], vec![falls]);
                omen(d, out(vec![dc(Dc::PhaseOutTargets)]));
                d.lp_pc.fuse = true; // as Wear // Tear
                d.kicker = ManaCost::parse("{2}{W}");
                d.kicked_spell = Some(out(vec![falls, dc(Dc::PhaseOutTargets)]));
            },
        ),
        "Nantuko Cultivator" => s(
            &["When this creature enters, you may discard any number of land cards. Put that many +1/+1 counters on this creature and draw that many cards."],
            |d, _| on(d, When::Enters, vec![], vec![dc(Dc::DiscardLandsForCountersAndCards)]),
        ),
        "Sawhorn Nemesis" => s(
            &[
                "As this creature enters, choose a player.",
                "If a source would deal damage to the chosen player or a permanent they control, it deals double that damage instead.",
            ],
            |d, _| {
                d.enter_modes = true; // as Sewer Nemesis
                d.lp_pd.enter_mode_opponent_chosen = true;
                d.zones.w4c_dmgmod.mods = SAWHORN;
            },
        ),
        "Serene Master" => s(
            &["Whenever this creature blocks, exchange its power and the power of target creature it's blocking until end of combat."],
            |d, _| {
                let blocked = Filter { grpc_blocked_by_source: true, ..CREATURE };
                on(d, When::Blocks, vec![blocked], vec![dc(Dc::ExchangePowerUntilEndOfCombat(0))]);
            },
        ),
        // A Room (CR 709.5): the right door's static applies only while it's unlocked.
        "Spiked Corridor // Torture Pit" => s(
            &[
                "When you unlock this door, create three 1/1 red Devil creature tokens with \"When this token dies, it deals 1 damage to any target.\"",
                "Split: If a source you control would deal noncombat damage to an opponent, it deals that much damage plus 2 instead.",
            ],
            |d, t| {
                d.zones.room = true;
                omen(d, Ability::new(vec![], vec![]));
                let def = t.grown("devil_1_1_red_dies_damage");
                let devils = Effect::CreateToken { who: Who::You, def, n: 3 };
                on(d, When::UnlockThisDoor(0), vec![], vec![devils]);
                d.zones.w4c_dmgmod.mods = TORTURE_PIT;
            },
        ),
        "Tornado Elemental" => s(
            &[
                "When this creature enters, it deals 6 damage to each creature with flying.",
                "You may have this creature assign its combat damage as though it weren't blocked.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![dc(Dc::DamageEachFlier(6))]);
                d.zones.w4c_dmgmod.this_may_assign_as_unblocked = true;
            },
        ),
        "Wayta, Trainer Prodigy" => s(
            &[
                "{2}{G}, {T}: Target creature you control fights another target creature. This ability costs {2} less to activate if it targets two creatures you control.",
                "If a creature you control being dealt damage causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| {
                let fight = vec![Effect::FightBetween { a: 0, b: 1 }];
                let n = activated(d, "{2}{G}", true, vec![YOUR_CREATURE, CREATURE], fight);
                d.activated[n].w3c_d_less = Some(W3cDAmount::If(W3cDCond::TargetsTwoYourCreatures, 2));
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::YourCreatureDealtDamage);
            },
        ),
        "Wulfgar of Icewind Dale" => s(
            &[
                "Melee",
                "If a creature you control attacking causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| {
                melee(d);
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::YourCreatureAttacking);
            },
        ),
        _ => None,
    }
}

pub const W4_C_DMGCHANGE_SCRIPTED: &[&str] = &[
    "Drogskol Reinforcements",
    "Felix Five-Boots",
    "Fiery Encore",
    "Gallifrey Falls // No More",
    "Nantuko Cultivator",
    "Sawhorn Nemesis",
    "Serene Master",
    "Spiked Corridor // Torture Pit",
    "Tornado Elemental",
    "Wayta, Trainer Prodigy",
    "Wulfgar of Icewind Dale",
];
