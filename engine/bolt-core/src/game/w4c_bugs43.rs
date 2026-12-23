//! Push 4 core, lane bugs43.
//!
//! CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its source.
//! Destruction or removal of the source after that time won't affect the ability."
//!
//! A permanent that was a copy, turned to its back face or melded is its own card again once it leaves,
//! often before its ability resolves: a loyalty ability that took its last loyalty, a sacrifice as a cost.
//! So an activated ability is kept as it was activated (`Game::activated_snapshots`, and
//! `Game::loyalty_snapshots`, which held only granted ones), and the triggers it names by their number in
//! its source's definition (an emblem's, a delayed or reflexive one) are kept with it, under lane bugs34's
//! numbers (`Game::w4cb34_keep`).
//!
//! Those two lists hold the latest activation of each number. If an older one of that number is still on
//! the stack and was another ability (Mirage Mirror has been something else since), it gets a number of its
//! own there, from the same kept abilities.

use super::*;
use crate::effect::{GrowPdEffect, LpPaEffect, SubsystemEffect, T8Effect, W3cHEffect};

/// The number in the source's definition of the trigger `e` makes happen later, if it does that. (Not
/// here: the rad triggers and those whose number is a `u8`, which no activated ability of a permanent has.)
fn trigger_of(e: &mut Effect) -> Option<&mut usize> {
    match e {
        Effect::Reflexive(n)
        | Effect::DelayedOnAttackThisTurn(n)
        | Effect::DelayedOnNextAttackThisTurn(n)
        | Effect::CopyNextSpellThisTurn(n)
        | Effect::MayDiscardReflexiveIfNonland(n)
        | Effect::NextCreatureSpellThisTurn(n)
        | Effect::CopyNextInstantOrSorceryThisTurn(n)
        | Effect::GrantDiesTrigger { trigger: n, .. }
        | Effect::GrantDiesUnderYourControl { trigger: n, .. }
        | Effect::GrantCombatDamageTrigger { trigger: n, .. }
        | Effect::GrantTappedTrigger { trigger: n, .. }
        | Effect::GrantAttackTrigger { trigger: n, .. }
        | Effect::DelayedThisTurn { trigger: n, .. }
        | Effect::DelayedWhenSlotToYourGraveyardThisTurn { trigger: n, .. }
        | Effect::DelayedWhenSlotDiesThisTurn { trigger: n, .. }
        | Effect::DelayedAtYourNextUpkeep { trigger: n, .. }
        | Effect::PreventNextFromChosenSource { trigger: n, .. }
        | Effect::CopyHasteDiesDrawSacrifice { trigger: n, .. }
        | Effect::ExileTopFaceDownCreateLinkedToken { trigger: n, .. }
        | Effect::ExileTopPowerFourPlayableUntilNextEndStep { trigger: n, .. }
        | Effect::ChooseCreatureCombatDamageTrigger { trigger: n, .. }
        | Effect::LaneLpPa(LpPaEffect::Reflexive(n) | LpPaEffect::WatchCombatDamage { trigger: n })
        | Effect::LaneT8(T8Effect::ReflexiveWithDiscardedManaValue(n))
        | Effect::GrowPd(GrowPdEffect::SlotCombatDamageTrigger { trigger: n, .. })
        | Effect::LaneW3cH(W3cHEffect::AtEndOfCombat(n)) => Some(n),
        Effect::Emblem(kind) | Effect::Subsystem(SubsystemEffect::EmblemForTarget { kind, .. }) => match kind
        {
            EmblemKind::OnAnySpellCast { trigger }
            | EmblemKind::OnYourColorSpellCast { trigger, .. }
            | EmblemKind::Triggered { trigger, .. } => Some(trigger),
            _ => None,
        },
        _ => None,
    }
}

impl Game {
    /// Whether `id` will have another definition once it leaves the battlefield: it's a copy, turned to
    /// its back face or melded.
    fn w4cb43_not_its_card(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.printed_def.is_some() || o.w3cc.form > 0 || o.transformed || self.lpx_is_melded(id)
    }

    /// `a`, an ability of `id`, is being activated. `own`: it's from its definition, not granted by
    /// something else. Its triggers are kept with it if `id` won't always have them.
    pub(super) fn w4cb43_activating(&mut self, id: ObjId, own: bool, a: &mut Ability) {
        if !own || !self.w4cb43_not_its_card(id) {
            return;
        }
        for e in a
            .effects
            .iter_mut()
            .chain(a.modes.iter_mut().flat_map(|m| &mut m.effects))
        {
            let Some(n) = trigger_of(e) else { continue };
            let trigger = self.def_of(id).triggers.get(*n).map(|t| t.ability.clone());
            if let Some(t) = trigger {
                *n = self.w4cb34_keep(t);
            }
        }
    }

    /// `kind` of `id` is `new` from now on. What's on the stack under that number stays what it was.
    pub(super) fn w4cb43_keep_older(&mut self, id: ObjId, kind: StackKind, new: &Ability) {
        let older = |i: &StackItem| i.source == id && i.kind == kind;
        if !self.items.iter().chain(&self.pending_copies).any(older) {
            return;
        }
        let was = match kind {
            StackKind::Activated(n) => {
                let mut all = self.activated_snapshots.iter().rev();
                all.find(|e| e.0 == id && e.1 == n).map(|e| &e.2.ability)
            }
            StackKind::Loyalty(n) => {
                let mut all = self.loyalty_snapshots.iter().rev();
                all.find(|e| e.0 == id && e.1 == n).map(|e| &e.2)
            }
            _ => None,
        };
        let Some(was) = was.filter(|a| *a != new).cloned() else {
            return;
        };
        let n = self.w4cb34_keep(was);
        let own = match kind {
            StackKind::Loyalty(_) => StackKind::Loyalty(n),
            _ => StackKind::Activated(n),
        };
        // Those targeted are known by their entry (game/w3c_p.rs).
        let targeted = self.w3cp.abilities.iter_mut().map(|e| &mut e.0);
        let all = self
            .items
            .iter_mut()
            .chain(&mut self.pending_copies)
            .chain(targeted);
        for i in all.filter(|i| older(i)) {
            i.kind = own;
        }
    }

    /// The loyalty ability number `n` that `item`, on the stack, was activated as.
    pub(super) fn w4cb43_loyalty(&self, item: &StackItem, n: usize) -> Option<&Ability> {
        if let Some(a) = self.w4cb34_kept(n) {
            return Some(a);
        }
        item.source_zcc?; // not on the stack yet
        let mut all = self.loyalty_snapshots.iter().rev();
        all.find(|e| e.0 == item.source && e.1 == n).map(|e| &e.2)
    }
}
