//! Cards push 4 core, lane dmgchange: damage changes, "that ability triggers an additional time" for
//! damage and attacks, exchanged power, discards of land or nonland cards (bolt-core
//! game/w4c_dmgchange.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_dmgchange.rs.

use super::*;
use bolt_core::effect::{W3cObjs, W3cTokens};
use bolt_core::game::w4c_dmgchange::W4cDmgchangeEffect as Dc;
use bolt_core::game::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource};
use bolt_core::{
    LpPaEffect, LpPbEffect, T8Effect, W3cDAmount, W3cDCond, W3cDEffect, W3cDSpells, W4cCtypeDoubler,
    W4cP3Effect, W4cP3From, W4cP3Pick, W4cP3Then, W4cP3What, W4cP3Who, W4cTargetsCount, W4cTargetsRule,
};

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

static RAPHAEL: &[DmgMod] = &[DmgMod {
    source: DmgSource::W4cDmgchangeYourCreatureWithCounter,
    to: DmgRecipient::Anyone,
    kind: DmgKind::Any,
    change: DmgChange::Times(2),
}];

/// "Any number of" and "up to that many": this many slots.
const MANY: u8 = 30;

type Fx = &'static [Effect];

const fn human(slot: u8) -> Effect {
    Effect::LaneLpPa(LpPaEffect::BecomeCreatureForm {
        slot,
        subtype: "Human",
        pt: (1, 1),
        colors: [true, false, false, false, false],
    })
}

const fn copy_of(slot: u8) -> Effect {
    W3cTokens::of(W3cObjs::Slot(slot)).effect()
}

/// Hunted by The Family: the two options for each slot.
const HUNTED: &[(Fx, Fx)] = &[
    (&[human(0)], &[copy_of(0)]),
    (&[human(1)], &[copy_of(1)]),
    (&[human(2)], &[copy_of(2)]),
    (&[human(3)], &[copy_of(3)]),
];

/// "That player sacrifices a creature of their choice."
const SACRIFICE: Fx = &[Effect::LaneW4cP3(W4cP3Effect::Pick(W4cP3Pick {
    who: W4cP3Who::ThatPlayer,
    by_you: false,
    from: W4cP3From::Controls(W4cP3What::Creature),
    may: false,
    distinct: false,
    then: W4cP3Then::Sacrifice,
}))];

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
        "Ensnared by the Mara" => s(
            &["Each opponent faces a villainous choice \u{2014} They exile cards from the top of their library until they exile a nonland card, then you may cast that card without paying its mana cost, or that player exiles the top four cards of their library and Ensnared by the Mara deals damage equal to the total mana value of those exiled cards to that player."],
            |d, _| {
                const CAST: Fx = &[dc(Dc::TheyExileUntilNonlandYouMayCast)];
                const HIT: Fx = &[dc(Dc::TheyExileTopAndTakeTotal(4))];
                spell(d, vec![], vec![dc(Dc::EachOpponentVillainous { a: CAST, b: HIT, token: 0 })]);
            },
        ),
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
        "Fatespinner" => s(
            &["At the beginning of each opponent's upkeep, that player chooses draw step, main phase, or combat phase. The player skips each instance of the chosen step or phase this turn."],
            |d, _| {
                let upkeep = When::Upkeep { your_turn_only: false };
                conditional(d, upkeep, Condition::NotYourTurn, vec![], vec![dc(Dc::ActivePlayerChoosesSkip)]);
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
                // "Any number": up to 30 (handoff/push4/limits_dmgchange.txt).
                let falls = dc(Dc::DamageEachCreatureExileIfDies(4));
                let out = |effects| up_to(vec![YOUR_CREATURE; MANY as usize], effects);
                spell(d, vec![], vec![falls]);
                omen(d, out(vec![dc(Dc::PhaseOutTargets)]));
                d.lp_pc.fuse = true; // as Wear // Tear
                d.kicker = ManaCost::parse("{2}{W}");
                d.kicked_spell = Some(out(vec![falls, dc(Dc::PhaseOutTargets)]));
            },
        ),
        "Hunted by The Family" => s(
            &["Choose up to four target creatures you don't control. For each of them, that creature's controller faces a villainous choice \u{2014} That creature becomes a 1/1 white Human creature and loses all abilities, or you create a token that's a copy of it."],
            |d, _| {
                let theirs = CREATURE.controlled_by(Controller::Opponent);
                d.spell = Some(up_to(vec![theirs; 4], vec![dc(Dc::EachTargetVillainous(HUNTED))]));
            },
        ),
        "Loamcrafter Faun" => s(
            &["When this creature enters, you may discard one or more land cards. When you do, return up to that many target nonland permanent cards from your graveyard to your hand."],
            |d, _| {
                on(d, When::Enters, vec![], vec![dc(Dc::DiscardLandsThen(1))]);
                let rule = W4cTargetsRule { at_most: W4cTargetsCount::Amount, ..W4cTargetsRule::NONE };
                let card = Filter {
                    permanent_cards: true,
                    nonland_cards: true,
                    w4c: rule,
                    ..graveyard_cards(false, Controller::You)
                };
                let back = up_to(vec![card; MANY as usize], (0..MANY).map(Effect::Bounce).collect());
                d.triggers.push(Trigger { when: When::Never, ability: back });
            },
        ),
        "Mandate of Peace" => s(
            &[
                "Cast this spell only during combat.",
                "Your opponents can't cast spells this turn.",
                "End the combat phase.",
            ],
            |d, _| {
                d.lp_pd.cast_only_during_combat = true;
                spell(d, vec![], vec![Effect::OpponentsCantCastThisTurn, dc(Dc::EndCombatPhase)]);
            },
        ),
        "Merciful Mandate" => s(
            &["Untap all creatures you control. If it's a combat phase, you may end the combat phase."],
            |d, _| spell(d, vec![], vec![Effect::UntapCreaturesYouControl, dc(Dc::MayEndCombatPhase)]),
        ),
        "Nantuko Cultivator" => s(
            &["When this creature enters, you may discard any number of land cards. Put that many +1/+1 counters on this creature and draw that many cards."],
            |d, _| on(d, When::Enters, vec![], vec![dc(Dc::DiscardLandsForCountersAndCards)]),
        ),
        // "Partner\u{2014}Character select" is deck building only (CR 702.124).
        "Panoptic Projektor" => s(
            &[
                "{T}: The next face-down creature spell you cast this turn costs {3} less to cast.",
                "If turning a face-down permanent face up causes a triggered ability of a permanent you control to trigger, that ability triggers an additional time.",
            ],
            |d, _| {
                let less = W3cDEffect::SpellsThisTurnLess {
                    spells: W3cDSpells::FaceDownCreature,
                    amount: W3cDAmount::Flat(3),
                    next: true,
                    fixed: true,
                };
                activated(d, "", true, vec![], vec![Effect::LaneW3cD(less)]);
                d.lp_pb.w4c_ctype.doubles = Some(W4cCtypeDoubler::TurnedFaceUp);
            },
        ),
        "Raphael, the Muscle" => s(
            &[
                "Double all damage that creatures you control with counters on them would deal.",
                "When Raphael enters, create a Mutagen token.",
                "Partner\u{2014}Character select",
            ],
            |d, t| {
                d.zones.w4c_dmgmod.mods = RAPHAEL;
                let mutagen = Effect::CreateToken { who: Who::You, def: t.grown("mutagen"), n: 1 };
                on(d, When::Enters, vec![], vec![mutagen]);
            },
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
        "The Dalek Emperor" => s(
            &[
                "Affinity for Daleks",
                "Other Daleks you control have haste.",
                "At the beginning of combat on your turn, each opponent faces a villainous choice \u{2014} That player sacrifices a creature of their choice, or you create a 3/3 black Dalek artifact creature token with menace.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerYouControl("Dalek"));
                static_on(d, Scope::OtherYourSubtype("Dalek"), false, Keywords::HASTE);
                const TOKEN: Fx = &[dc(Dc::VillainToken)];
                let token = t.grown("dalek_3_3_black_artifact_menace");
                let choice = dc(Dc::EachOpponentVillainous { a: SACRIFICE, b: TOKEN, token });
                on(d, When::BeginCombatYourTurn, vec![], vec![choice]);
            },
        ),
        "The Ninth Doctor" => s(
            &["Into the TARDIS \u{2014} Whenever The Ninth Doctor becomes untapped during your untap step, you get an additional upkeep step after this step."],
            |d, _| on(d, When::W4cBecomesUntappedInYourUntapStep, vec![], vec![dc(Dc::AdditionalUpkeep)]),
        ),
        "The Valeyard" => s(
            &[
                "If an opponent would face a villainous choice, they face that choice an additional time.",
                "While voting, you may vote an additional time.",
            ],
            |d, _| {
                d.lp_pb.w4c_dmgchange.villainous_again = true;
                d.lp_pb.w4c_dmgchange.additional_vote = true;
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
                let rule = W4cTargetsRule { other_than: Some(0), ..W4cTargetsRule::NONE };
                let another = Filter { w4c: rule, ..CREATURE };
                let fight = vec![Effect::FightBetween { a: 0, b: 1 }];
                let n = activated(d, "{2}{G}", true, vec![YOUR_CREATURE, another], fight);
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
    "Ensnared by the Mara",
    "Fatespinner",
    "Felix Five-Boots",
    "Fiery Encore",
    "Gallifrey Falls // No More",
    "Hunted by The Family",
    "Loamcrafter Faun",
    "Mandate of Peace",
    "Merciful Mandate",
    "Nantuko Cultivator",
    "Panoptic Projektor",
    "Raphael, the Muscle",
    "Sawhorn Nemesis",
    "Serene Master",
    "Spiked Corridor // Torture Pit",
    "The Dalek Emperor",
    "The Ninth Doctor",
    "The Valeyard",
    "Tornado Elemental",
    "Wayta, Trainer Prodigy",
    "Wulfgar of Icewind Dale",
];
