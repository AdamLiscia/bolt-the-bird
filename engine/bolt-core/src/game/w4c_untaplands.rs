//! Push 4, lane untaplands: "untap up to N lands" (Palinchron, Frantic Search). The player picks the
//! lands, and other players' lands can be picked too.
//!
//! The question stays short: `Yes` untaps all the player's own tapped lands at once when they fit, and
//! of another player's basic lands that are all the same only one is offered. An untap loop is one
//! answer each time round (`Loops` replays a `Yes` as it is).

use super::*;

impl Game {
    /// Whether any land on the battlefield is tapped.
    pub(super) fn w4c_untaplands_any_tapped(&self) -> bool {
        self.seats().into_iter().any(|q| !self.tapped_lands(q).is_empty())
    }

    /// `Effect::UntapLands`: asks `p`, unless only their own lands are tapped and either all of them
    /// can untap or they're all alike. (With Mesmeric Orb a player may well want fewer: asked.)
    pub(super) fn w4c_untaplands(&mut self, p: PlayerId, n: u8) {
        let mine = self.tapped_lands(p);
        let only_mine = self
            .seats()
            .into_iter()
            .all(|q| q == p || self.tapped_lands(q).is_empty());
        let fits = mine.len() <= n as usize || mine.iter().all(|&l| self.w4c_untaplands_alike(mine[0], l));
        let untapping_matters = || {
            self.battlefield.iter().any(|&x| {
                let triggers = &self.def_of(x).triggers;
                triggers.iter().any(|t| t.when == When::PermanentBecomesUntapped)
            })
        };
        if only_mine && fits && !untapping_matters() {
            for l in mine.into_iter().take(n as usize) {
                self.untap_by_effect(l);
            }
        } else {
            self.ask_untap_lands(p, n);
        }
    }

    /// The answers to `Decision::UntapLandsUpTo`: `p`'s own lands first.
    pub(super) fn w4c_untaplands_options(&self, p: PlayerId, left: u8) -> Vec<Action> {
        let mut lands = self.tapped_lands(p);
        let mut v = Vec::new();
        if !lands.is_empty() && lands.len() <= left as usize {
            v.push(Action::Yes);
        }
        for q in self.seats().into_iter().filter(|&q| q != p) {
            let mut theirs: Vec<ObjId> = Vec::new();
            for l in self.tapped_lands(q) {
                if !theirs.iter().any(|&x| self.w4c_untaplands_alike(x, l)) {
                    theirs.push(l);
                }
            }
            lands.extend(theirs);
        }
        v.extend(lands.into_iter().map(Action::Pick));
        v.push(Action::No);
        v
    }

    /// `Yes`: all of `p`'s own tapped lands.
    pub(super) fn w4c_untaplands_all_yours(&mut self, p: PlayerId) {
        for l in self.tapped_lands(p) {
            self.untap_by_effect(l);
        }
    }

    /// Whether it makes no difference which of two tapped lands of one player untaps: the same basic
    /// land, nothing on either.
    fn w4c_untaplands_alike(&self, a: ObjId, b: ObjId) -> bool {
        a == b
            || (self.obj(a).def == self.obj(b).def
                && self.w4c_untaplands_plain(a)
                && self.w4c_untaplands_plain(b))
    }

    fn w4c_untaplands_plain(&self, l: ObjId) -> bool {
        let o = self.obj(l);
        self.def_of(l).types.basic
            && !self.types_of(l).creature
            && o.printed_def.is_none()
            && (o.counters, o.stun, o.kind_counters) == (0, 0, 0)
            && !o.skip_untap
            && self.type_changes(l).next().is_none()
            && !self
                .battlefield
                .iter()
                .any(|&x| self.obj(x).attached_to.is_some_and(|(h, _)| h == l))
    }
}
