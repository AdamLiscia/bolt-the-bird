//! Cards push 4, core lane kwcounters2: every kind of counter counts where a card says "a counter".
//!
//! A cost, a move or a count that names no kind takes any (CR 122.1). Keyword, finality, decayed and
//! corpse counters (game/w4c_kwcounters.rs) and the named kinds (game/w4c_counters2.rs,
//! game/w4c_fill9.rs) are counters too, for:
//!
//! - Nesting Grounds and Ichormoon Gauntlet (`Decision::MoveCounterKind`, `Decision::ChooseCounterKind`);
//! - costs that remove any counters (Glen Elendra Guardian, Tekuthal) and spells cast by removing them
//!   (Quilled Greatwurm, Dawnhand Dissident);
//! - The Ozolith and Twitching Doll.
//!
//! No question is new. Where lane fill9's hooks are on (`W4cFill9State::on`), a kind a card's own text
//! names keeps its name on the permanent it goes to. Tests: bolt-cards tests/w4_c_kwcounters2.rs.

use super::w4c_fill9::W4cFill9Kind;
use super::*;

/// This lane's effects (`Effect::LaneW4cKwcounters2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cKwcounters2Effect {
    /// "Put those counters on" the source: those of the creature whose leaving it triggered for
    /// (`W3cHWhen::CreatureYouControlLeavesWithCounters`).
    PutThoseOnSource,
    /// "Move all counters from" the source "onto" the slot.
    MoveAllFromSource { slot: u8 },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cKwcounters2State {
    /// The counters that creatures had as they left the battlefield, for the triggers that put them
    /// somewhere: a trigger's `StackItem::amount` is its place here. Emptied once nothing waits.
    pub left: Vec<Vec<(W4cFill9Kind, i32)>>,
}

impl Game {
    /// Every kind of counter on `x` with how many: `Game::w3ch_counters`', and with lane fill9's hooks
    /// on their names and a battle's defense counters.
    pub(super) fn w4c_kwcounters2_counted(&self, x: ObjId) -> Vec<(W4cFill9Kind, i32)> {
        if self.w4cf9.on {
            return self.w4c_fill9_counted(x);
        }
        let on = self.w3ch_counters(x).into_iter();
        on.map(|(k, n)| ((k, String::new()), n)).collect()
    }

    /// Those kinds' numbers.
    pub(super) fn w4c_kwcounters2_kinds(&self, x: ObjId) -> Vec<u8> {
        let counted = self.w4c_kwcounters2_counted(x);
        counted.into_iter().map(|((k, _), _)| k).collect()
    }

    /// How many counters are on `x` of the kinds `Object` has no number of its own for.
    pub(super) fn w4c_kwcounters2_rest(&self, x: ObjId) -> i32 {
        let marks = w4c_kwcounters::total(&self.obj(x).marks());
        if !self.w4cc2.on {
            return marks;
        }
        let named = self.w4c_counters2_named_kinds(x).into_iter();
        marks + named.map(|k| self.w4c_counters2_named(x, k)).sum::<i32>()
    }

    /// Whether `x` has a quest, own-kind, slime, time, shield, lore, corpse, defense or named counter:
    /// `Game::has_counter`'s other kinds. (Its card's own types: statics ask this.)
    pub(super) fn w4c_kwcounters2_other(&self, x: ObjId) -> bool {
        let o = self.obj(x);
        o.quest > 0
            || o.kind_counters > 0
            || o.slime > 0
            || o.time_counters > 0
            || o.shield_counters > 0
            || o.lore > 0
            || o.corpse_counter
            || (o.defense > 0 && self.def_of(x).types.battle)
            || (self.w4cc2.on && !self.w4c_counters2_named_kinds(x).is_empty())
    }

    /// The kind of counter a cost that removes any takes from `x` if there's nothing to choose, and
    /// the first one offered if there is: of +1/+1 or -1/-1, its own kind, stun and revival the one
    /// with the most, then any other, and loyalty last.
    pub(super) fn w4c_kwcounters2_first(&self, x: ObjId) -> Option<u8> {
        let on = self.w3ch_counters(x);
        let count = |k: u8| on.iter().find(|e| e.0 == k).map_or(0, |e| e.1);
        let pt = if count(1) > 0 { 1 } else { 0 };
        [pt, 9, 2, 5]
            .into_iter()
            .rev()
            .filter(|&k| count(k) > 0)
            .max_by_key(|&k| count(k))
            .or_else(|| on.iter().map(|e| e.0).find(|&k| k != 13))
            .or_else(|| on.first().map(|e| e.0))
    }

    /// `p` puts one more counter of kind `k`, which `x` has, on `x` ("an additional counter of that
    /// kind").
    pub(super) fn w4c_kwcounters2_one_more(&mut self, p: PlayerId, x: ObjId, k: u8) {
        if self.w4cf9.on {
            let on = self.w4c_fill9_counted(x);
            if let Some((kind, _)) = on.iter().find(|e| e.0 .0 == k) {
                self.w4c_fill9_put_n(p, x, kind, 1);
            }
            return;
        }
        let n = self.w4c_doublers_add_kind(p, x, k);
        if n > 0 {
            self.counters_placed(p, n);
            self.counter_put_on(x);
        }
    }

    /// `p` moves up to `n` counters of a kind from `a` onto `b`, keeping its name.
    fn w4c_kwcounters2_move(&mut self, p: PlayerId, a: ObjId, b: ObjId, kind: &W4cFill9Kind, n: i32) {
        // CR 122.5: the same object, or one that can't have the counter: it isn't moved.
        if a == b || self.obj(a).zone != Zone::Battlefield || !self.w3ch_can_take(b, kind.0) {
            return;
        }
        let n = self.w4c_fill9_take(a, kind.0, n);
        if n > 0 {
            self.w4c_fill9_put_n(p, b, kind, n);
        }
    }

    /// `Game::move_counter_kind` with lane fill9's hooks on.
    pub(super) fn w4c_kwcounters2_move_one(&mut self, p: PlayerId, a: ObjId, b: ObjId, k: u8) {
        let on = self.w4c_fill9_counted(a);
        if let Some((kind, _)) = on.iter().find(|e| e.0 .0 == k) {
            self.w4c_kwcounters2_move(p, a, b, kind, 1);
        }
    }

    /// Keeps the counters a creature left with for a trigger; its `StackItem::amount`.
    pub(super) fn w4c_kwcounters2_keep(&mut self, on: Vec<(W4cFill9Kind, i32)>) -> i32 {
        self.w4ckw2.left.push(on);
        self.w4ckw2.left.len() as i32 - 1
    }

    /// Something is leaving the battlefield: what was kept goes if no trigger could still read it.
    pub(super) fn w4c_kwcounters2_forget(&mut self) {
        if !self.w4ckw2.left.is_empty()
            && self.triggered.is_empty()
            && self.items.is_empty()
            && self.resolving.is_none()
            && self.choosing.is_none()
        {
            self.w4ckw2.left.clear();
        }
    }

    pub(super) fn w4c_kwcounters2_effect(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        e: W4cKwcounters2Effect,
    ) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cKwcounters2Effect::PutThoseOnSource => {
                let o = self.obj(src);
                if o.zone != Zone::Battlefield || item.source_zcc.is_some_and(|z| z != o.zcc) {
                    return;
                }
                let kept = self.w4ckw2.left.get(item.amount.max(0) as usize);
                for (kind, n) in kept.cloned().unwrap_or_default() {
                    self.w4c_fill9_put_n(p, src, &kind, n);
                }
            }
            W4cKwcounters2Effect::MoveAllFromSource { slot } => {
                if let Some(to) = Game::slot_object(item, legal, slot) {
                    for (kind, n) in self.w4c_fill9_counted(src) {
                        self.w4c_kwcounters2_move(p, src, to, &kind, n);
                    }
                }
            }
        }
    }
}
