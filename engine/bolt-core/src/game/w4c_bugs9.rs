//! Push 4 core, lane bugs9: storm's count, cards exiled with a permanent, conspire on every cast.

use super::*;

/// Lane bugs9's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs9State {
    /// The cast starting now has had its chance to conspire.
    pub conspire_settled: bool,
}

impl Game {
    /// Spells cast this turn before the one just cast, by every player, also one who has left the
    /// game since (CR 702.40a).
    pub(super) fn w4c_bugs9_earlier_spells(&self) -> i32 {
        self.spells_cast.iter().sum::<u32>().saturating_sub(1) as i32
    }

    /// `card` was just exiled with the item's source (CR 607.2a), for good: unlike `Game::links`,
    /// nothing brings it back when the source leaves the battlefield.
    pub(super) fn w4c_bugs9_exiled_with(&mut self, item: &StackItem, card: ObjId) {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        let entry = (item.source, zcc, card, self.obj(card).zcc);
        self.exiled_with.push(entry);
    }

    /// The cards still exiled with `source`, the object with this zone-change count.
    pub(super) fn w4c_bugs9_cards_exiled_with(&self, source: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|&&(s, z, c, cz)| {
                (s, z) == (source, zcc) && self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz
            })
            .map(|e| e.2)
            .collect()
    }

    /// A cast of a card with conspire that no `Action::CastWith` was offered for (another cost,
    /// another zone, a free cast): asks for the creatures, since conspire is an additional cost of
    /// any cast (CR 702.78a). `No` casts it without. True: the answer casts it.
    pub(super) fn w4c_bugs9_asks_conspire(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        // (`extra` is what marks the spell as conspired: a cast that uses it already can't be.)
        if std::mem::take(&mut self.w4c_bugs9.conspire_settled)
            || !self.s16_conspires(card)
            || mode.extra.is_some()
            || self.w4c_bugs9_conspire_options(p, card, mode, &[]).is_empty()
        {
            return false;
        }
        self.ask(
            p,
            Decision::PayWithObjects {
                source: card,
                cost: s16::ObjectsCost::W4cBugs9Conspire(mode),
                chosen: Vec::new(),
                need: 2,
            },
        );
        true
    }

    /// The creatures `p` could tap next to conspire `card` cast in `mode`: untapped, sharing a color
    /// with it, leaving its cost payable and, for the first, leaving a second to tap.
    pub(super) fn w4c_bugs9_conspire_options(
        &self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        let colors = self.colors_of(card);
        let sources = self.untapped_sources(p);
        let payable = |tapped: &[ObjId]| {
            if !sources.iter().any(|s| tapped.contains(&s.0)) {
                return true;
            }
            let mut g = self.clone();
            for &t in tapped {
                g.obj_mut(t).tapped = true;
            }
            g.mode_affordable(p, card, mode)
        };
        let shares: Vec<ObjId> = self
            .creatures(p)
            .filter(|&c| c != card && !chosen.contains(&c) && !self.obj(c).tapped)
            .filter(|&c| (0..5).any(|k| colors[k] && self.colors_of(c)[k]))
            .collect();
        let fits = |&c: &ObjId| match chosen.first() {
            Some(&first) => payable(&[first, c]),
            None => shares.iter().any(|&d| d != c && payable(&[c, d])),
        };
        shares.iter().copied().filter(fits).collect()
    }

    /// Answers `w4c_bugs9_asks_conspire`: two picks tap them and conspire; `No` casts without.
    pub(super) fn w4c_bugs9_conspire_answered(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        mut chosen: Vec<ObjId>,
        a: Action,
    ) {
        let mut mode = mode;
        if let Action::Pick(x) = a {
            chosen.push(x);
            if chosen.len() < 2 {
                self.ask(
                    p,
                    Decision::PayWithObjects {
                        source: card,
                        cost: s16::ObjectsCost::W4cBugs9Conspire(mode),
                        chosen,
                        need: 2,
                    },
                );
                return;
            }
            for &c in &chosen {
                self.become_tapped(c);
            }
            mode.extra = Some(chosen[0]);
        }
        self.w4c_bugs9.conspire_settled = true;
        self.cast(p, card, mode);
    }
}
