//! Push 4, lane bugs73: more of what leaves together sees each other leave. CR 603.10a: "Some zone-change
//! triggers look back in time. These are leaves-the-battlefield abilities, abilities that trigger when
//! a player sacrifices a permanent, ..." The one function for that is lane bugs18's
//! `Game::w4bugs18_leave_together` (game/w4c_bugs18.rs, game/w4c_mass.rs): a watcher that has left
//! takes over the triggers it has on a copy of the game where it's still there.
//!
//! - A trigger with an ability that the watcher's card doesn't have (`Game::trigger_snapshots`) brings
//!   that ability along. A lane that numbers such abilities itself has its counter in
//!   [`Game::w4bugs73_numbers`].
//! - A copy, a transformed card or a melded permanent is its own card again once it has left (CR 707.2,
//!   712.8a). Its waiting triggers keep the abilities they have ([`Game::w4bugs73_keep_own`]; they were
//!   dropped before), and it sees the others leave like any watcher
//!   ([`Game::w4bugs73_take_as_it_was`]).
//! - Lane p1's own destroying, `W3cCEffect::Exile`, Flickerform, "each player chooses a nonland permanent
//!   ... return the rest" and permanents returned as one cost go through that function too.

use super::*;

impl Game {
    /// The counters lanes number kept abilities with: the same number must not be given twice.
    fn w4bugs73_numbers(&mut self) -> [&mut usize; 3] {
        [
            &mut self.lpp.next_trigger,
            &mut self.w3cf.next_trigger,
            &mut self.w4p1.kept,
        ]
    }

    /// The next numbers here are at least those of `g`.
    pub(super) fn w4bugs73_numbers_from(&mut self, g: &mut Game) {
        for (mine, theirs) in self.w4bugs73_numbers().into_iter().zip(g.w4bugs73_numbers()) {
            *mine = (*mine).max(*theirs);
        }
    }

    /// The ability kept for `t`, as `Game::ability_of` finds it.
    fn w4bugs73_snapshot(&self, t: &StackItem) -> Option<&Ability> {
        let StackKind::Trigger(n) = t.kind else {
            return None;
        };
        self.trigger_snapshots
            .iter()
            .rev()
            .find(|e| e.0 == t.source && Some(e.1) == t.source_zcc && e.2 == n)
            .map(|e| &e.3)
    }

    /// `t` keeps `ability`, whatever its source's card says; its source is the object that is now.
    fn w4bugs73_keep(&mut self, t: &mut StackItem, ability: Ability) {
        let StackKind::Trigger(n) = t.kind else {
            return;
        };
        let zcc = self.obj(t.source).zcc;
        t.source_zcc = Some(zcc);
        if self.w4bugs73_snapshot(t) != Some(&ability) {
            self.trigger_snapshots.push((t.source, zcc, n, ability));
        }
    }

    /// The triggers since `before` that `gone` took over from `g`: the abilities they need.
    pub(super) fn w4bugs73_take_abilities(&mut self, g: &Game, gone: &[ObjId], before: usize) {
        let mut new = self.triggered.split_off(before);
        for t in new.iter_mut().filter(|t| gone.contains(&t.source)) {
            if let Some(a) = g.w4bugs73_snapshot(t).cloned() {
                self.w4bugs73_keep(t, a);
            }
        }
        self.triggered.append(&mut new);
    }

    /// Whether trigger `n` of `id` is one its lane keeps itself (lane p1, `w4cp1_leaving`).
    pub(super) fn w4bugs73_kept_by_its_lane(&self, id: ObjId, n: usize) -> bool {
        (w4c_p1::KEPT_TRIGGERS..w4c_p1::KEPT_TRIGGERS_END).contains(&n)
            || self
                .def_of(id)
                .triggers
                .get(n)
                .is_some_and(|t| matches!(t.when, When::LaneW4cP1(_)))
    }

    /// `id` has left the battlefield and is about to be another card than it was there: its waiting
    /// triggers keep the abilities they have now. A modal one can't yet (its modes are read off the
    /// card, `Decision::ChooseMode`).
    pub(super) fn w4bugs73_keep_own(&mut self, id: ObjId) {
        let mut waiting = std::mem::take(&mut self.triggered);
        for t in waiting
            .iter_mut()
            .filter(|t| t.source == id && t.source_zcc.is_none())
        {
            let StackKind::Trigger(n) = t.kind else {
                continue;
            };
            let ability = self.def_of(id).triggers.get(n).map(|x| x.ability.clone());
            if let Some(a) = ability.filter(|a| a.modes.is_empty() && !self.w4bugs73_kept_by_its_lane(id, n))
            {
                self.w4bugs73_keep(t, a);
            }
        }
        self.triggered = waiting;
    }

    /// `id` is its own card again: the triggers whose abilities weren't kept are dropped, they would
    /// point at the wrong ones.
    pub(super) fn w4bugs73_drop_own(&mut self, id: ObjId) {
        let mut waiting = std::mem::take(&mut self.triggered);
        waiting.retain(|t| {
            let StackKind::Trigger(n) = t.kind else {
                return true;
            };
            let by_lane = (w4c_p1::KEPT_TRIGGERS..w4c_p1::KEPT_TRIGGERS_END).contains(&n);
            t.source != id || (!by_lane && self.w4bugs73_snapshot(t).is_some())
        });
        self.triggered = waiting;
    }

    /// How many triggers are waiting, before `id` leaves. Those of a copy may be dropped or put back
    /// then, so they go last and aren't counted.
    pub(super) fn w4bugs73_own_last(&mut self, id: ObjId) -> usize {
        let o = self.obj(id);
        if o.printed_def.is_none() && !o.transformed && !self.lpx_is_melded(id) {
            return self.triggered.len();
        }
        let waiting = std::mem::take(&mut self.triggered);
        let (own, others): (Vec<_>, Vec<_>) = waiting.into_iter().partition(|t| t.source == id);
        let n = others.len();
        self.triggered = others;
        self.triggered.extend(own);
        n
    }

    /// `w4cmass_take_triggers` for `changed`, watchers that are other cards now that they have left:
    /// their triggers since `before` are those they have in `g`, each with its ability.
    pub(super) fn w4bugs73_take_as_it_was(&mut self, g: &Game, changed: &[ObjId], before: usize) {
        if changed.is_empty() {
            return;
        }
        // Not twice: a lane that looks back itself (lane p1) has kept its abilities here too. A
        // trigger of the card they are now is its own.
        let mut new = self.triggered.split_off(before);
        new.retain(|t| !(changed.contains(&t.source) && self.w4bugs73_snapshot(t).is_some()));
        self.triggered.append(&mut new);
        for i in 0..before {
            if changed.contains(&self.triggered[i].source) {
                self.triggered[i].amount = g.triggered[i].amount; // one more in the same batch
            }
        }
        for t in g.triggered[before..]
            .iter()
            .filter(|t| changed.contains(&t.source))
        {
            let ability = g.ability_of(t).clone();
            if ability.modes.is_empty() {
                let mut t = t.clone();
                self.w4bugs73_keep(&mut t, ability);
                self.triggered.push(t);
            }
        }
        for e in g.triggered_once_turn.iter().filter(|e| changed.contains(&e.0)) {
            if !self.triggered_once_turn.contains(e) {
                self.triggered_once_turn.push(*e);
            }
        }
        for &w in changed {
            let used = g.obj(w).once_each_turn;
            self.obj_mut(w).once_each_turn = used;
        }
    }
}
