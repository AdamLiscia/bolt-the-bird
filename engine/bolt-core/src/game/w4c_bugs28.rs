//! Push 4, lane bugs28: "this creature" is the object an ability came from (CR 400.7, 113.7a).
//!
//! A permanent that leaves and comes back is a new object, which what the old one's abilities still
//! do to "this creature" can't find. One check, before an effect runs (`Game::run_effect`), covers
//! the effects in `w4bugs28_only_for_its_source`.
use super::*;
use crate::effect::{
    G13Effect, G5Effect, GrowPcEffect, GrowPdEffect, LpAEffect, LpClEffect, LpFEffect, LpGEffect, LpHEffect,
    LpPEffect, LpPaEffect, LpPbEffect, LpPcEffect, LpPdEffect, LpQEffect, LpSEffect, LpUEffect, MpPbEffect,
    S13Effect, SubsystemEffect, T8Effect, W3cFEffect, W3cKEffect,
};

/// Effects that do nothing but something to the permanent their ability came from. Not in the list,
/// for a reason:
/// - `CountersSelf`, `ExileSelfReturn`, `FlickerSelf`: they check it themselves.
/// - `TransformSelf`: lane actcost2 (it also counts how often the permanent has transformed since).
/// - `ReturnSelfToHand`, `ReturnSelfTapped`, `ReturnSelfFromGraveyard`, `Undying` and the like: they
///   find the card in the zone it went to (CR 400.7j); lane bugs5 checks those.
/// - `Evolve`: lane bugs5, with the sizes it compares.
/// - `SacrificeIfEvoked`, `SacrificeSourceWhenTargeted`: about how that very object was cast or
///   targeted; they know it by its zone-change count.
/// - damage by the source, `DrawIfCounterElseCounterSelf`, `ExertSelfUntapOthers`,
///   `SacrificeCreatureElseSource` and others that do more than change the source: the rest of the
///   effect happens without it, or uses what it last was (CR 608.2h). They ask
///   `Game::w4bugs28_source_there`, or `Game::w4bugs39_source_power` and the like (lane bugs39).
///
/// Two kinds need no exception, as `Game::w4bugs28_mark` asks once, as the ability starts to resolve:
/// - an ability that moves its own source finds it again (CR 400.7j): Gallia returns with her counter.
/// - a delayed "sacrifice it" records its source as it goes on the stack, not as it was set up:
///   which object it is about is for what set it up to remember.
///
/// Crewing and saddling (`CrewedSelf`, `BecomeSaddled`) are effects like the rest: a Vehicle or
/// Mount that comes back is neither.
fn w4bugs28_only_for_its_source(e: &Effect) -> bool {
    matches!(
        e,
        Effect::PumpSelf { .. }
            | Effect::GrantSelf { .. }
            | Effect::CrewedSelf
            | Effect::UntapSelf
            | Effect::Attach { .. }
            | Effect::SacrificeSource
            | Effect::BounceSelf
            | Effect::BecomeCreatureUntilEotWith { .. }
            | Effect::ClassLevelUp(_)
            | Effect::RegenerateSelf
            | Effect::CountersSelfAmount
            | Effect::TapSelf
            | Effect::AdaptSelf(_)
            | Effect::DoubleCountersSelf
            | Effect::LoyaltySelf(_)
            // The smaller ones.
            | Effect::AdvanceStage { .. }
            | Effect::AttachToCreated
            | Effect::AttackDespiteDefenderSelf
            | Effect::BaitCounterSelf
            | Effect::BecomeCopyOfSlotUntilEot(_)
            | Effect::BecomeCreatureSelf { .. }
            | Effect::BecomeCreatureUntilEot { .. }
            | Effect::BecomeSaddled
            | Effect::BecomeSubtype(_)
            | Effect::BecomeSubtypeUntilEot { .. }
            | Effect::CounterSelfIfAmountAbovePower
            | Effect::CountersSelfPerOtherWithSubtypes(_)
            | Effect::CumulativeUpkeep(_)
            | Effect::CumulativeUpkeepAddMana(_)
            | Effect::CumulativeUpkeepGainLand
            | Effect::DoublePowerSelf
            | Effect::IncrementSelf
            | Effect::KeywordCounterSelf(_)
            | Effect::KindCounterSelf(_)
            | Effect::KindCountersSelfAmount
            | Effect::MustBeBlockedThisTurnSelf
            | Effect::OpponentGainsControlOfSource
            | Effect::PumpSelfByExtraMv(_)
            | Effect::PumpSelfGreatestArtifactManaValue
            | Effect::QuestCounterSelf
            | Effect::SacrificeSourceUnlessEscaped // the new one has its own trigger
            | Effect::SolveCase
            | Effect::SoulCounterSelf
            | Effect::SourceAssignsNoCombatDamage
            | Effect::SourceBecomesCreature { .. }
            | Effect::SourceGainsInfectUntilEot
            | Effect::StunSelf(_)
            | Effect::SubtypeUntilEotSelf(_)
            | Effect::VanishingTick
            // Lane bugs39: all of it is about the source.
            | Effect::ChangeATargetToSource(_)
            | Effect::IncubationAmount
            | Effect::LandmarkTransformTreasures { .. }
            | Effect::MoveAllCountersFromSourceTo(_)
            | Effect::RemoveBaitForToken { .. } // "if you do"
            | Effect::ReturnSelfToHandAtNextEnd
            | Effect::SoulbondPairOnEnter
            | Effect::SoulbondPairWith(_)
            | Effect::AttachAurasToSource
            | Effect::ExchangeControlWithSlotOrSacrifice(_) // nothing to exchange, nor to sacrifice
            | Effect::MayMoveCountersFromSource
            | Effect::ReturnNonSubtypeLandOrSacrificeSelf(_)
            | Effect::SacrificeEnchantedMoveAura // "if you do": see `Game::w4bugs28_skips`
            | Effect::SourceBecomesCopyOfSlot { .. }
    ) || w4bugs30_lane_only_for_its_source(e)
}

/// The same for the effects in the lanes' own files. Not in this list either: those that do more
/// than change the source (they ask `Game::w4bugs28_source_there` for that part), those that look
/// up what it is or last was, and those that find the card in the zone it went to.
fn w4bugs30_lane_only_for_its_source(e: &Effect) -> bool {
    match e {
        Effect::Subsystem(e) => matches!(
            e,
            SubsystemEffect::AttachToYourCommander | SubsystemEffect::GainChapterAbilities(_)
        ),
        Effect::GrowPc(e) => matches!(
            e,
            GrowPcEffect::PrepareSourceWhenSlotHitsPlayer(_) | GrowPcEffect::StormdrakeExchange(_) // "if you do"
        ),
        Effect::GrowPd(e) => matches!(
            e,
            GrowPdEffect::CumulativeUpkeepBlackAndLife
                | GrowPdEffect::PumpSelfBySacrificedPower
                // "You may pay {E} and return this to hand. If you do": it can't be returned.
                | GrowPdEffect::ReanimatePayingEnergy(_)
                | GrowPdEffect::ThoughtLashUpkeep
        ),
        Effect::LaneLpA(e) => matches!(e, LpAEffect::ReturnUntappedSubtypeOrSacrifice(_)),
        Effect::LaneLpCl(e) => matches!(
            e,
            LpClEffect::LoyaltyCountersAmount | LpClEffect::MayAttachEquipmentToSource
        ),
        Effect::LaneLpF(e) => matches!(e, LpFEffect::AttachSlotToSource(_)),
        Effect::LaneLpG(e) => matches!(e, LpGEffect::CumulativeUpkeepPayLife(_)),
        Effect::LaneLpH(e) => matches!(
            e,
            LpHEffect::MonstrosityX | LpHEffect::TwoCountersPerRemovedAtNextEndStep
        ),
        Effect::LaneLpP(e) => matches!(e, LpPEffect::LazavBecomesCopy | LpPEffect::PlusXMinusXPerIsland),
        Effect::LaneLpPa(e) => matches!(
            e,
            LpPaEffect::BecomeCopyOfSlotUntilEotKeepName(_)
                | LpPaEffect::BecomePrepared
                | LpPaEffect::ExchangeControlWithSpell
                // "For as long as this creature remains": over before it starts (CR 611.2b).
                | LpPaEffect::GainControlWhileSourceOnBattlefield(_)
                | LpPaEffect::ReconfigureAttach(_)
                | LpPaEffect::ReconfigureUnattach
                | LpPaEffect::RemoveMinusCounterSelf
                | LpPaEffect::RemoveTimeCounterSelf
                | LpPaEffect::SacrificeSourceUnlessPay(_)
        ),
        Effect::LaneLpPb(e) => matches!(
            e,
            LpPbEffect::GrowMelee
                | LpPbEffect::Harness
                | LpPbEffect::G13(G13Effect::KindCountersSelfX)
                // "For as long as you control Kyodai": over before it starts (CR 611.2b).
                | LpPbEffect::G5(G5Effect::IndestructibleWhileYouControlSource(_))
        ),
        Effect::LaneLpPc(e) => matches!(e, LpPcEffect::RemoveKindCounterSelf | LpPcEffect::RiskyMoveUpkeep),
        Effect::LaneLpPd(e) => matches!(
            e,
            // Its reward is for the opponent gaining control of it ("when they do").
            LpPdEffect::GiveSourceDrawTwoQuest(_)
                | LpPdEffect::MinusToughnessCounterSelf
                | LpPdEffect::RemoveCounter
                | LpPdEffect::SacrificeUnlessPay(_)
                | LpPdEffect::SourceToControllerOf(_)
                | LpPdEffect::SourceToPlayerOnRight
                | LpPdEffect::SourceToTargetWithCounter(_)
        ),
        Effect::LaneLpQ(e) => matches!(e, LpQEffect::RemoveKindCountersAddAnyColor),
        Effect::LaneLpS(e) => matches!(e, LpSEffect::RemoveKindCounterThenDestroyIfNone),
        Effect::LaneLpU(e) => matches!(
            e,
            LpUEffect::BecomeCopyOfSlotUntilEotArtifact(_) | LpUEffect::CountersSelfPerExtraColors
        ),
        Effect::LaneS13(e) => matches!(e, S13Effect::MoveOnePlusCounterFromSourceTo(_)),
        Effect::LaneT8(e) => matches!(e, T8Effect::BecomeCopyOfSlotWithFlying(_)),
        Effect::LaneW3cF(e) => matches!(e, W3cFEffect::PumpSelfPerDefendersLand),
        Effect::LaneW3cK(e) => matches!(e, W3cKEffect::AttachAnyNumberToSource),
        Effect::MpPb(e) => matches!(e, MpPbEffect::ChooseOpponentForSource),
        _ => false,
    }
}

/// Lane bugs39: what a permanent last was, beside `Object::last_power` and the like, for its old
/// abilities once its card is back as another object (CR 400.7, 608.2h).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4Bugs39Last {
    /// `attached_to` as it left the battlefield.
    pub host: Option<(ObjId, u32)>,
    /// `linked_card` until it entered again.
    pub linked: Option<ObjId>,
    /// `resolved_this_turn` until it entered again.
    pub resolved: (u32, u32),
    /// `tapped` as it left the battlefield.
    pub tapped: bool,
    /// `once_each_turn` until it entered again (lane bugs60).
    pub once: u32,
    /// Its zone-change count as it entered: the object it is since (lane bugs60).
    pub entered: u32,
}

impl Game {
    /// `id` is about to change zones: its abilities that have triggered but aren't on the stack yet
    /// are this object's, not those of the one it becomes (CR 603.2, 400.7). What triggers because
    /// it leaves the battlefield comes later: it's noted as the card where that went, so it finds it
    /// there (CR 603.10a, 400.7d), but not once that has moved on, as when a blink returns it at once.
    pub(super) fn w4bugs30_note_sources(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        for t in &mut self.triggered {
            if t.source == id && t.source_zcc.is_none() {
                t.source_zcc = Some(zcc);
            }
        }
    }

    /// `item` starts to resolve: whether its source has become another object since it went on the
    /// stack. A spell is its own source, on the stack until it has resolved.
    pub(super) fn w4bugs28_mark(&mut self, item: &StackItem) {
        self.w4bugs28_new_source =
            !matches!(item.kind, StackKind::Spell | StackKind::SpellCopy) && !self.still_same_source(item);
    }

    /// Whether the source of `item`, which is resolving, was already another object as it started
    /// to: an effect about "this permanent" does nothing. For any effect to ask that isn't in the
    /// list above.
    pub(super) fn w4bugs28_source_is_new(&self, item: &StackItem) -> bool {
        self.w4bugs28_new_source && !self.still_same_source(item)
    }

    /// Whether the source of `item` is on the battlefield, and the object it was: for the part of an
    /// effect that's about its source, when there's more to it.
    pub(super) fn w4bugs28_source_there(&self, item: &StackItem) -> bool {
        self.obj(item.source).zone == Zone::Battlefield && !self.w4bugs28_source_is_new(item)
    }

    /// Whether `id` is the source of the ability that's resolving but another object than it was: for
    /// the answer to a question the ability asked.
    pub(super) fn w4bugs39_is_new_source(&self, id: ObjId) -> bool {
        self.resolving
            .as_ref()
            .is_some_and(|r| r.item.source == id && self.w4bugs28_source_is_new(&r.item))
    }

    /// The power of the source of `item`, or what it last was: once it has left, also if the card is
    /// back as another object (CR 608.2h, 400.7). `Object::last_power` and the like are set only as
    /// a permanent leaves, so they're still the old object's then.
    pub(super) fn w4bugs39_source_power(&self, item: &StackItem) -> i32 {
        if self.w4bugs28_source_there(item) {
            self.power(item.source)
        } else {
            self.obj(item.source).last_power
        }
    }

    /// The same for its toughness.
    pub(super) fn w4bugs39_source_toughness(&self, item: &StackItem) -> i32 {
        if self.w4bugs28_source_there(item) {
            self.toughness(item.source)
        } else {
            self.obj(item.source).last_toughness
        }
    }

    /// The same for its +1/+1 counters (less than 0: -1/-1 counters).
    pub(super) fn w4bugs39_source_counters(&self, item: &StackItem) -> i32 {
        let o = self.obj(item.source);
        if self.w4bugs28_source_there(item) {
            o.counters
        } else {
            o.last_counters.0
        }
    }

    /// The same for what it's attached to ("enchanted creature").
    pub(super) fn w4bugs39_source_host(&self, item: &StackItem) -> Option<(ObjId, u32)> {
        let o = self.obj(item.source);
        if self.w4bugs28_source_there(item) {
            o.attached_to
        } else {
            o.w4bugs39_last.host
        }
    }

    /// The ability `item` of its source resolves once more this turn: how many times it has now, for
    /// "if this is the first time this ability has resolved this turn". Each object that a card
    /// becomes counts its own (CR 400.7).
    pub(super) fn w4bugs39_resolutions(&mut self, item: &StackItem) -> u32 {
        let (turn, new) = (self.turn, self.w4bugs60_is_back(item)); // not only gone (lane bugs60)
        let o = self.obj_mut(item.source);
        let count = if new {
            &mut o.w4bugs39_last.resolved
        } else {
            &mut o.resolved_this_turn
        };
        if count.0 != turn {
            *count = (turn, 0);
        }
        count.1 = count.1.saturating_add(1);
        count.1
    }

    /// "The exiled card" of the source of `item` (CR 607.2a): the one that object exiled. A card that
    /// has left keeps it until it's back.
    pub(super) fn w4bugs39_linked_card(&self, item: &StackItem) -> Option<ObjId> {
        let o = self.obj(item.source);
        if self.w4bugs28_source_is_new(item) && self.w4bugs60_is_back(item) {
            o.w4bugs39_last.linked
        } else {
            o.linked_card
        }
    }

    /// Whether effect `e` of `item` does nothing because its source has become another object.
    pub(super) fn w4bugs28_skips(&mut self, item: &StackItem, e: &Effect) -> bool {
        if !self.w4bugs28_source_is_new(item) || !w4bugs28_only_for_its_source(e) {
            return false;
        }
        if *e == Effect::SacrificeSource && self.ability_of(item).optional {
            // "You may sacrifice this enchantment. If you do, ..." (Angelic Renewal): you didn't.
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.clear();
            }
        }
        if *e == Effect::SacrificeEnchantedMoveAura {
            // "... and attach this Aura to a creature you control. If you do": it can't be.
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.clear();
            }
        }
        if *e == Effect::BecomeSaddled {
            self.saddle_extra.retain(|x| x.0 != item.source); // they saddled what it was
        }
        true
    }
}
