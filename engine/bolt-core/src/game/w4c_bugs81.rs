//! Push 4, lane bugs81: commander damage is the damage dealt, not the life lost.
use super::*;

impl Game {
    /// The damage `source` has dealt to player `q` since event `from`: after doubling and
    /// prevention, whatever it did to their life total (CR 120.3, 120.4). The same function as lane
    /// bugs's (game/w4c_bugs.rs), under its name so that the call merges by itself: keep one of them.
    pub(super) fn w4bugs_damage_dealt(&self, from: usize, source: ObjId, q: PlayerId) -> i32 {
        let dealt = |e: &Event| match *e {
            Event::Damage {
                source: s,
                target: Target::Player(p),
                amount,
            } if s == source && p == q => amount.max(0),
            _ => 0,
        };
        self.events[from..].iter().map(dealt).sum()
    }
}
