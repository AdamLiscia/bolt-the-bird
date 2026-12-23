//! Push 4 core, lane bugs62.
//!
//! CR 113.7a: "Once activated or triggered, an ability exists on the stack independently of its source." A
//! trigger is known by its number in its source's definition, and that's another definition once the source
//! has turned to its other face, become a copy of something else, or left as a back face. So just before any
//! of that, the triggers of its on the stack or waiting to go there are kept as they are, under lane bugs34's
//! numbers (`Game::w4cb62_changes`). A source that doesn't change keeps everything as it was.
//!
//! CR 701.27g: "If an activated or triggered ability of a permanent that isn't a delayed triggered ability of
//! that permanent tries to transform it, the permanent does so only if it hasn't transformed or converted
//! since the ability was put onto the stack." With the triggers mixed up, the second "transform this" was
//! mostly the other face's ability by then; now that it's itself, it has to be told not to.
//!
//! And a target that's one of two identical abilities of one source (CR 608.2b: "A target that's no longer in
//! the zone it was in when it was targeted is illegal"): `W3cPState::abilities` keeps where the entry is now,
//! so the other one is never taken for it.

use super::w4c_bugs43::trigger_of;
use super::w4c_bugs52::inside;
use super::*;

/// Numbers below this are places in a definition's list; the lanes' own start here (game/w4c_bugs34.rs).
const LISTED: usize = 1 << 20;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs62State {
    /// The triggers kept here: (the source, the number there, the number each is kept under).
    kept: Vec<(ObjId, usize, usize)>,
    /// Triggers those name inside another effect, as in `W4cBugs52State::named`: (the source, the number the
    /// trigger is kept under, the number it names, the number that one is kept under).
    named: Vec<(ObjId, usize, usize, usize)>,
    /// The entries of `Game::items` whose source has transformed since they were put there.
    turned: Vec<usize>,
    /// Whether what's resolving was one of them.
    pub(super) now: bool,
}

/// What is about to happen to a source of triggers.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum W4cBugs62Change {
    /// It turns to its other face, where it is.
    Turns,
    /// It gets another definition: it becomes a copy or stops being one, or is another face as it enters or
    /// is cast.
    Becomes,
    /// It has left and is front face up again. Its waiting triggers are `move_to`'s to sort out.
    Leaves,
}

fn listed(i: &StackItem) -> Option<usize> {
    match i.kind {
        StackKind::Trigger(n) if n < LISTED => Some(n),
        _ => None,
    }
}

/// The triggers named inside the effects of `a`, at any depth.
fn named_inside(a: &Ability) -> Vec<usize> {
    let tops = a.effects.iter().chain(a.modes.iter().flat_map(|m| &m.effects));
    let mut todo: Vec<Effect> = tops.flat_map(inside).flatten().copied().collect();
    let mut all = Vec::new();
    while let Some(mut e) = todo.pop() {
        todo.extend(inside(&e).into_iter().flatten().copied());
        all.extend(trigger_of(&mut e).map(|n| *n).filter(|n| *n < LISTED));
    }
    all
}

impl Game {
    /// `id` is about to change: its triggers stay what they are.
    pub(super) fn w4cb62_changes(&mut self, id: ObjId, how: W4cBugs62Change) {
        if how == W4cBugs62Change::Turns {
            for i in 0..self.items.len() {
                if self.items[i].source == id && !self.w4cb62.turned.contains(&i) {
                    self.w4cb62.turned.push(i);
                }
            }
            self.w4cb62.now |= self.resolving.as_ref().is_some_and(|r| r.item.source == id);
        }
        self.w4cb62_keep_activated(id);
        let waiting = how != W4cBugs62Change::Leaves;
        let mut new: Vec<(usize, Option<u32>, usize)> = Vec::new();
        for i in self.w4cb62_entries(id, waiting) {
            let Some(n) = listed(&i) else { continue };
            if new.iter().any(|e| (e.0, e.1) == (n, i.source_zcc)) {
                continue;
            }
            let whole = StackItem {
                mode: None,
                ..i.clone()
            };
            let mut a = self.ability_of(&whole).clone();
            let names = self.w4cb62_names(id, i.source_zcc, &mut a);
            let k = self.w4cb34_keep(a);
            new.push((n, i.source_zcc, k));
            self.w4cb62.kept.retain(|e| (e.0, e.2) != (id, k));
            self.w4cb62.kept.push((id, n, k));
            self.w4cb62.named.retain(|e| (e.0, e.1) != (id, k));
            let names = names.into_iter().map(|(n, to)| (id, k, n, to));
            self.w4cb62.named.extend(names);
            // The tokens a "one or more tokens enter" trigger is for.
            let batches = self.token_enter_batches.iter().filter(|b| b.0 == id && b.1 == n);
            let batches: Vec<TokenBatch> = batches.map(|b| (id, k, b.2, b.3.clone())).collect();
            self.token_enter_batches.extend(batches);
        }
        let all = self
            .items
            .iter_mut()
            .chain(&mut self.pending_copies)
            .chain(self.choosing.as_mut().map(|c| &mut c.item))
            .chain(self.mode_pending.as_mut().map(|m| &mut m.0))
            .chain(self.resolving.as_mut().map(|r| &mut r.item))
            .chain(self.w3cp.abilities.iter_mut().map(|e| &mut e.0))
            .chain(self.triggered.iter_mut().filter(|_| waiting));
        for i in all.filter(|i| i.source == id) {
            let Some(n) = listed(i) else { continue };
            if let Some(e) = new.iter().find(|e| (e.0, e.1) == (n, i.source_zcc)) {
                i.kind = StackKind::Trigger(e.2);
            }
        }
        if waiting {
            // Nothing goes by these any more; its next triggers of those numbers are others.
            self.trigger_snapshots.retain(|e| e.0 != id || e.2 >= LISTED);
            self.w4cb52.named.retain(|e| e.0 != id);
        }
    }

    /// The entries of `id`'s that go by a number.
    fn w4cb62_entries(&self, id: ObjId, waiting: bool) -> Vec<StackItem> {
        self.items
            .iter()
            .chain(&self.pending_copies)
            .chain(self.choosing.as_ref().map(|c| &c.item))
            .chain(self.mode_pending.as_ref().map(|m| &m.0))
            .chain(self.resolving.as_ref().map(|r| &r.item))
            .chain(self.triggered.iter().filter(|_| waiting))
            .filter(|i| i.source == id)
            .cloned()
            .collect()
    }

    /// The triggers that `a`, an ability of `id` as it is now, names are kept with it. Those named inside
    /// another effect, which can't be changed there, are returned: (the number, the number it's kept under).
    fn w4cb62_names(&mut self, id: ObjId, zcc: Option<u32>, a: &mut Ability) -> Vec<(usize, usize)> {
        let modes = a.modes.iter_mut().flat_map(|m| &mut m.effects);
        for n in a.effects.iter_mut().chain(modes).filter_map(trigger_of) {
            let t = self.def_of(id).triggers.get(*n).filter(|_| *n < LISTED);
            if let Some(t) = t.map(|t| t.ability.clone()) {
                *n = self.w4cb34_keep(t);
            }
        }
        let mut names = Vec::new();
        for n in named_inside(a) {
            // (Kept already for a copy's trigger, as it went on the stack.)
            let mut was = self.w4cb52.named.iter();
            let was = was.find(|e| e.0 == id && Some(e.1) == zcc && e.2 == n);
            let to = was.map(|e| e.3);
            let now = self.def_of(id).triggers.get(n).map(|t| t.ability.clone());
            if let Some(to) = to.or_else(|| now.map(|t| self.w4cb34_keep(t))) {
                names.push((n, to));
            }
        }
        names
    }

    /// The same for the activated abilities of `id` on the stack that are its definition's own.
    fn w4cb62_keep_activated(&mut self, id: ObjId) {
        for i in 0..self.items.len() {
            if self.items[i].source != id {
                continue;
            }
            match self.items[i].kind {
                StackKind::Activated(n) => {
                    let mut all = self.activated_snapshots.iter();
                    let Some(at) = all.rposition(|e| e.0 == id && e.1 == n) else {
                        continue;
                    };
                    let mut a = self.activated_snapshots[at].2.ability.clone();
                    let own = self.def_of(id).activated.get(n);
                    if own.is_some_and(|o| o.ability == a) {
                        self.w4cb62_names(id, None, &mut a);
                        self.activated_snapshots[at].2.ability = a;
                    }
                }
                StackKind::Loyalty(n) => {
                    let mut all = self.loyalty_snapshots.iter();
                    let Some(at) = all.rposition(|e| e.0 == id && e.1 == n) else {
                        continue;
                    };
                    let mut a = self.loyalty_snapshots[at].2.clone();
                    let own = self.def_of(id).loyalty_abilities.get(n);
                    if own.is_some_and(|o| o.1 == a) {
                        self.w4cb62_names(id, None, &mut a);
                        self.loyalty_snapshots[at].2 = a;
                    }
                }
                _ => {}
            }
        }
    }

    /// `Game::w4cb52_queued` for a trigger kept here. `None`: it isn't one that names any.
    pub(super) fn w4cb62_queued(&self, effects: &'static [Effect]) -> Option<Vec<Effect>> {
        let item = &self.resolving.as_ref()?.item;
        let StackKind::Trigger(k) = item.kind else {
            return None;
        };
        let named = &self.w4cb62.named;
        if !named.iter().any(|e| (e.0, e.1) == (item.source, k)) {
            return None;
        }
        let mut all = effects.to_vec();
        for n in all.iter_mut().filter_map(trigger_of) {
            let to = named.iter().find(|e| (e.0, e.1, e.2) == (item.source, k, *n));
            if let Some(e) = to {
                *n = e.3;
            }
        }
        Some(all)
    }

    /// The number trigger `n` of `id` had in its definition: for "only once each turn".
    pub(super) fn w4cb62_number(&self, id: ObjId, n: usize) -> usize {
        let mut kept = self.w4cb62.kept.iter();
        kept.find(|e| (e.0, e.2) == (id, n)).map_or(n, |e| e.1)
    }

    // ---- entries of the stack ----

    /// Whether what's resolving is an ability of `id`'s that may not transform it any more (CR 701.27g).
    pub(super) fn w4cb62_turned(&self, id: ObjId) -> bool {
        self.w4cb62.now && self.resolving.as_ref().is_some_and(|r| r.item.source == id)
    }

    /// The top of the stack, which was `items[items.len()]`, was taken off to resolve.
    pub(super) fn w4cb62_popped(&mut self) {
        let i = self.items.len();
        self.w4cb62.now = self.w4cb62.turned.contains(&i);
        self.w4cb62_left(i);
    }

    /// `items[i]` leaves the stack: those above it move down.
    pub(super) fn w4cb62_left(&mut self, i: usize) {
        self.w4cb62.turned.retain(|k| *k != i);
        for k in &mut self.w4cb62.turned {
            *k -= usize::from(*k > i);
        }
        for (_, at) in &mut self.w3cp.abilities {
            if *at == i {
                *at = usize::MAX; // gone
            } else if *at != usize::MAX {
                *at -= usize::from(*at > i);
            }
        }
    }

    /// Whether `items[n]` is a target already: then it isn't the same choice as an identical one beside it.
    pub(super) fn w4cb62_targeted(&self, n: usize) -> bool {
        let choosing = self.choosing.as_ref().map(|c| &c.item);
        let mut all = self.items.iter().chain(&self.pending_copies).chain(choosing);
        all.any(|i| {
            let mut picked = (0..i.targets.len()).filter_map(|s| self.w3cp_picked(i, s));
            picked.any(|e| e.1 == n)
        })
    }
}
