//! Push 4 core, lane bugs57: shuffling a face-down pile (Ghastly Conscription).
//!
//! CR 701.24a: "To shuffle a library or a face-down pile of cards, randomize the cards within it so that
//! no player knows their order." Every player is given the ids of the objects they can see, and a card
//! keeps its id in every zone, so the shuffle also mixes which card is behind which id, as
//! `Game::determinize` does.
use super::*;

/// Lane bugs57's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs57State {
    /// Cards that changed places in a pile: the id, its zone-change count in the pile, and which card it
    /// was, for a delayed trigger of that card (`Game::ability_of`).
    was: Vec<(ObjId, u32, usize)>,
}

impl Game {
    /// Shuffles `pile`, cards in exile about to be manifested. Cards of one owner also change places
    /// behind their ids. Two owners' cards can be told apart anyway, and a commander is known by its id
    /// (its damage and tax are counted for it), so it stays.
    pub(super) fn w4c_bugs57_shuffle_pile(&mut self, pile: &mut [ObjId]) {
        self.rng.shuffle(pile);
        for owner in 0..self.n_players() {
            let mixed: Vec<ObjId> = pile
                .iter()
                .copied()
                .filter(|&c| {
                    let o = self.obj(c);
                    o.owner == owner
                        && o.zone == Zone::Exile
                        && o.printed_def.is_none()
                        && !self.is_token(c)
                        && !self.is_commander(c)
                })
                .collect();
            if mixed.len() < 2 {
                continue;
            }
            self.w4c_bugs57_keep_triggers(&mixed);
            let mut defs: Vec<usize> = mixed.iter().map(|&c| self.obj(c).def).collect();
            self.rng.shuffle(&mut defs);
            for (c, def) in mixed.into_iter().zip(defs) {
                let (zcc, was) = (self.obj(c).zcc, self.obj(c).def);
                self.w4cbugs57.was.retain(|e| e.0 != c);
                self.w4cbugs57.was.push((c, zcc, was));
                self.obj_mut(c).def = def;
            }
        }
    }

    /// An ability on the stack exists independently of its source (CR 113.7a): triggers of `cards` that
    /// are on it, or waiting to be, keep theirs. (An activated ability's is always kept.)
    fn w4c_bugs57_keep_triggers(&mut self, cards: &[ObjId]) {
        for i in 0..self.triggered.len() {
            let (src, zcc) = (self.triggered[i].source, self.triggered[i].source_zcc);
            if zcc.is_none() && cards.contains(&src) {
                // It's from this object or an earlier one, not from the one it becomes (CR 400.7).
                self.triggered[i].source_zcc = Some(self.obj(src).zcc);
            }
        }
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        let mut kept: Vec<(ObjId, u32, usize, Ability)> = Vec::new();
        for item in self.items.iter().chain(&self.triggered).chain(resolving) {
            let (StackKind::Trigger(n), Some(zcc)) = (item.kind, item.source_zcc) else {
                continue;
            };
            if cards.contains(&item.source) {
                let whole = StackItem {
                    mode: None,
                    ..item.clone()
                };
                kept.push((item.source, zcc, n, self.ability_of(&whole).clone()));
            }
        }
        self.trigger_snapshots.extend(kept);
    }

    /// The card whose triggers `id`'s are if its present face has none: a card manifested from a mixed
    /// pile, while it's face down, has none of its own, so it's what it was before.
    pub(super) fn w4c_bugs57_printed(&self, id: ObjId) -> usize {
        let o = self.obj(id);
        let was = self.w4cbugs57.was.iter().find(|e| e.0 == id);
        match was {
            Some(&(_, zcc, def)) if o.face_down && o.zcc == zcc + 1 => def,
            _ => o.def,
        }
    }
}
