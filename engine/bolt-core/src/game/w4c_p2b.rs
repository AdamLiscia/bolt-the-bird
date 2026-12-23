//! Push 4 core, lane p2b: cards that need only what lane p2 gives ([`crate::W4cP2Grant`], game/w4c_p2.rs)
//! and other lanes' triggers.
//!
//! Lanes p1 and atktrig look at their triggers only once a card in the game has one. A trigger that a
//! card gives to others isn't among its own, so it's looked for here.

use super::*;
use crate::W4cP2Gives;

/// How a permanent entered, while the triggers of its entering were looked for.
#[derive(Clone, Debug)]
pub(super) struct W4cP2bEntered {
    id: ObjId,
    zcc: u32,
    from: Zone,
    last: PlayerId,
    /// The "when this enters" abilities it had then, by trigger number.
    had: Vec<usize>,
}

impl Game {
    /// The numbers of the "when this enters" abilities `x` has now (one that was given and lost is
    /// [`When::Never`], and keeps its number).
    fn w4cp2b_enters(&self, x: ObjId) -> Vec<usize> {
        let triggers = self.def_of(x).triggers.iter().enumerate();
        triggers
            .filter(|(_, t)| t.when == When::Enters)
            .map(|(n, _)| n)
            .collect()
    }

    /// `zone_triggers`' hook: the triggers of `id`'s entering are being looked for.
    pub(super) fn w4cp2b_note_entered(&mut self, id: ObjId, from: Zone, last: PlayerId) {
        let new = W4cP2bEntered {
            id,
            zcc: self.obj(id).zcc,
            from,
            last,
            had: self.w4cp2b_enters(id),
        };
        let mut entered = std::mem::take(&mut self.w4cp2.entered);
        entered.retain(|e| {
            let o = self.obj(e.id);
            e.id != id && o.zone == Zone::Battlefield && o.zcc == e.zcc
        });
        entered.push(new);
        self.w4cp2.entered = entered;
    }

    /// `cards` entered at the same time, but were moved one by one. A "when this enters" ability that
    /// one was given only by a later one (two Slivers) triggers too: "all permanents on the battlefield
    /// (including the newcomers) are checked for any enters-the-battlefield triggers that match the
    /// event" (CR 603.6a). Each ability is taken once, however often this is called.
    pub(super) fn w4cp2b_given_as_they_entered(&mut self, cards: &[ObjId]) {
        for &x in cards {
            let (zone, zcc) = (self.obj(x).zone, self.obj(x).zcc);
            let place = self.w4cp2.entered.iter().position(|e| e.id == x && e.zcc == zcc);
            let (Zone::Battlefield, Some(place)) = (zone, place) else {
                continue;
            };
            let now = self.w4cp2b_enters(x);
            let e = &mut self.w4cp2.entered[place];
            let new: Vec<usize> = now.into_iter().filter(|n| !e.had.contains(n)).collect();
            if new.is_empty() {
                continue;
            }
            e.had.extend(&new);
            let (from, last) = (e.from, e.last);
            // Found on a copy of the game in which it enters with all of them there, so that what
            // stops or repeats such triggers does so here too.
            let mut g = self.clone();
            g.lpjn.not_created = true; // Jinnie Fay has been asked about it
            let known = g.triggered.len();
            g.zone_triggers(x, from, Zone::Battlefield, last);
            let its =
                |t: &&StackItem| t.source == x && matches!(t.kind, StackKind::Trigger(n) if new.contains(&n));
            let found = g.triggered.iter().skip(known).filter(its).cloned();
            self.triggered.extend(found);
        }
    }

    /// Whether `item` is a triggered ability its source was given, and the source has left and come
    /// back since: a new object (CR 400.7). Constricting Sliver's exile then doesn't happen, since "until
    /// this creature leaves the battlefield" is already over (CR 610.3b).
    pub(super) fn w4cp2b_new_object(&self, item: &StackItem) -> bool {
        let StackKind::Trigger(n) = item.kind else {
            return false;
        };
        self.w4cp2.on && n >= self.w4cp2_base(item.source).triggers.len() && !self.still_same_source(item)
    }

    /// Card `def` is in the game (`Game::note_def_gates`): switches on the lanes whose triggers it gives.
    pub(super) fn w4cp2b_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut attacks, mut dies) = (false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let ext = &f.mana_ext.w4c_p2;
            let given = ext.grants.iter().map(|g| &g.gives);
            for g in given.chain(ext.gifts.iter().map(|g| &g.1)) {
                if let W4cP2Gives::Trigger(t) = &**g {
                    attacks |= matches!(t.when, When::W4cAtktrig(_));
                    dies |= matches!(t.when, When::LaneW4cP1(_));
                }
            }
        }
        self.w4cat.on |= attacks;
        self.w4p1.on |= dies;
    }
}
