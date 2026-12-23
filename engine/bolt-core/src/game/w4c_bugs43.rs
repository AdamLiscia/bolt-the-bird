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
//!
//! And Grip of Chaos: "reselect its target at random. (Select from among all legal targets.)" See
//! `w4cb43_random_targets`.

use super::w4c_fromexile::W4cFromexileEffect;
use super::*;
use crate::effect::{
    GrowPcEffect, GrowPdEffect, LpNEffect, LpPaEffect, LpPcEffect, SubsystemEffect, T8Effect, W3cHEffect,
};

/// The number in the source's definition of the trigger `e` makes happen later, if it does that. (Not
/// here: Zenos's, which happens only while he is still there, and those only spells have.)
pub(super) fn trigger_of(e: &mut Effect) -> Option<&mut usize> {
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
        | Effect::GrowPd(
            GrowPdEffect::SlotCombatDamageTrigger { trigger: n, .. }
            | GrowPdEffect::FaramirChoose { trigger: n },
        )
        | Effect::GrowPc(
            GrowPcEffect::PumpPerDiscardDrawOnHit { trigger: n, .. }
            | GrowPcEffect::MayDiscardReflexive { trigger: n },
        )
        | Effect::LaneLpN(LpNEffect::GetRad { trigger: n, .. })
        | Effect::LaneLpPc(LpPcEffect::AttackerGetsTwiceRad { rad: n })
        | Effect::LaneW3cH(W3cHEffect::AtEndOfCombat(n))
        // Lane fromexile's (game/w4c_fromexile.rs), added by lane bugs63.
        | Effect::LaneW4cFromexile(
            W4cFromexileEffect::ExileTopMayPlay { then: Some(n) }
            | W4cFromexileEffect::AmassCounters { then: n, .. }
            | W4cFromexileEffect::ExileSelfUntilSlotLeaves { then: n, .. },
        ) => Some(n),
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

    // ---- Grip of Chaos ----

    /// The slot of `item`'s target, if it has a single one. "That creature" isn't a target (CR 115.10a:
    /// "Unless that object or player is identified by the word 'target' ... it's not a target").
    pub(super) fn w4cb43_single_target(&self, item: &StackItem) -> Option<usize> {
        let filters = &self.ability_of(item).targets;
        let target = |s: &usize| filters.get(*s).is_none_or(|f| !f.triggering);
        let mut slots = (0..item.targets.len()).filter(target);
        slots.next().filter(|_| slots.next().is_none())
    }

    /// What `t`, legal for `items[i]` with its slot filter `f`, stands for as its random new target: with
    /// abilities among its targets, each entry of `items` that `t` names is one of its own. Never `items[i]`
    /// itself (CR 115.5: "A spell or ability on the stack is an illegal target for itself").
    pub(super) fn w4cb43_random_targets(
        &self,
        i: usize,
        f: &Filter,
        t: Target,
    ) -> Vec<(Target, Option<usize>)> {
        let item = &self.items[i];
        let Target::Object(x) = t else {
            return vec![(t, None)];
        };
        if f.abilities && !self.w3cp_abilities_of(x).is_empty() {
            let mut g = self.clone();
            let mut fits = |n: usize| {
                g.w3cp.viewed = Some((x, n));
                g.slot_ok(item, f, t)
            };
            let all = self.w3cp_ability_options(f, item.controller, x).into_iter();
            return all.filter(|&n| n != i && fits(n)).map(|n| (t, Some(n))).collect();
        }
        if x == item.source && matches!(item.kind, StackKind::Spell | StackKind::SpellCopy) {
            return Vec::new();
        }
        vec![(t, None)]
    }

    /// The target in `slot` of `items[i]` becomes `chosen`, the entry `n` of `items` if there's one. False:
    /// it had that one already.
    pub(super) fn w4cb43_retarget(
        &mut self,
        i: usize,
        slot: usize,
        chosen: Chosen,
        n: Option<usize>,
    ) -> bool {
        let item = &self.items[i];
        if chosen == item.targets[slot] {
            let same = match (n, chosen) {
                (Some(_), Chosen::Object(x, _)) => n == self.w4cb26_in_slot(item, slot as u8, x),
                _ => self.w3cp_picked(item, slot).is_none(), // (not an ability of it that's gone)
            };
            if same {
                return false;
            }
        }
        let abilities = self
            .ability_of(item)
            .targets
            .get(slot)
            .is_some_and(|f| f.abilities);
        self.items[i].targets[slot] = chosen;
        if abilities {
            self.w4cb26_record(i, slot, n); // game/w4c_bugs26.rs
        }
        true
    }
}
