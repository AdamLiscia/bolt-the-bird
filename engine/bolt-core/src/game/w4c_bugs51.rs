//! Push 4 core, lane bugs51: two targets controlled by different players, as the spell or ability
//! resolves (Run Away Together, Modify Memory, Kitsune, Dragon's Daughter; `Filter::lp_pd_pair` 3).
//!
//! Choosing them is lane PD's (game/lp_pd.rs, `Game::lppd_pair_ok`): the first needs some partner,
//! the second must have another controller. On resolution they are held against each other instead
//! (Run Away Together's rulings of 2022-06-10):
//! - Controlled by the same player now: both are illegal, so nothing happens.
//! - One of them illegal: the other still is legal if their controllers differ. For one that left the
//!   battlefield that's who controlled it last (CR 608.2b, 113.7a).
//!
//! The rest of the engine asks only about spells and abilities with such a pair, so any other game
//! runs as before.

use super::*;

/// `Filter::lp_pd_pair`'s low bits for "controlled by different players".
const APART: u8 = 3;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs51State {
    /// Targets of such a pair that left the battlefield while it was on the stack: (the object, its
    /// zone-change count there, who controlled it).
    left: Vec<(ObjId, u32, PlayerId)>,
}

impl Game {
    /// Whether `item`'s first two targets are to have different controllers.
    fn w4b51_apart(&self, item: &StackItem) -> bool {
        item.targets.len() >= 2
            && self
                .ability_of(item)
                .targets
                .get(1)
                .is_some_and(|f| f.lp_pd_pair & 0x0f == APART)
    }

    /// `id` leaves the battlefield, where `controller` controlled it.
    pub(super) fn w4b51_leaves(&mut self, id: ObjId, controller: PlayerId) {
        let me = (id, self.obj(id).zcc);
        let watched = |g: &Game, (x, zcc): (ObjId, u32)| {
            let casting = g.choosing.as_ref().map(|c| &c.item);
            g.items
                .iter()
                .chain(casting)
                .any(|i| i.targets.iter().take(2).any(|&t| t == Chosen::Object(x, zcc)) && g.w4b51_apart(i))
        };
        if watched(self, me) {
            let mut left = std::mem::take(&mut self.w4b51.left);
            left.retain(|e| watched(self, (e.0, e.1)));
            left.push((me.0, me.1, controller));
            self.w4b51.left = left;
        }
    }

    /// On resolution: whether targets 0 and 1 of `item` have different controllers, if `slot` is one
    /// of such a pair. `None` for any other target.
    pub(super) fn w4b51_still_apart(&self, item: &StackItem, slot: usize) -> Option<bool> {
        if slot > 1 || !self.w4b51_apart(item) {
            return None;
        }
        let whose = |t: Chosen| match t {
            Chosen::Object(x, zcc) if self.obj(x).zcc == zcc => Some(self.obj(x).controller),
            Chosen::Object(x, zcc) => self
                .w4b51
                .left
                .iter()
                .find(|e| (e.0, e.1) == (x, zcc))
                .map(|e| e.2),
            Chosen::Player(_) => None,
        };
        let (a, b) = (whose(item.targets[0]), whose(item.targets[1]));
        Some(a.is_none() || a != b)
    }
}
