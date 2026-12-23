//! Push 4, lane bugs73: more of what leaves together sees each other leave. CR 603.10a: "Some zone-change
//! triggers look back in time. These are leaves-the-battlefield abilities, abilities that trigger when
//! a player sacrifices a permanent, ..." The one function for that is lane bugs18's
//! `Game::w4bugs18_leave_together` (game/w4c_bugs18.rs, game/w4c_mass.rs): a watcher that has left
//! takes over the triggers it has on a copy of the game where it's still there.
//!
//! - A trigger with an ability that the watcher's card doesn't have (`Game::trigger_snapshots`) brings
//!   that ability along. A lane that numbers such abilities itself has its counter in
//!   [`Game::w4bugs73_numbers`].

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
}
