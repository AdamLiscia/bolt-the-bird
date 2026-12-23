//! Cards push 4, core lane kwcounters: how many keyword, finality, decayed and corpse counters are on an
//! object.
//!
//! CR 122.1b: "A keyword counter on a permanent or on a card in a zone other than the battlefield
//! causes that object to gain that keyword." Whether an object has at least one is what it always
//! was: `Object::keyword_counters`, `finality`, `decayed` and `corpse_counter`. Everything that asks
//! only that reads those, and the seat view (bolt-py) is as before. [`Object::more_marks`] holds how
//! many there are past the first, so "has the keyword" is "one or more", and code that sets or clears
//! a flag by itself puts one or removes them all.
//!
//! The numbers are `Game::w3ch_counters`': 20 finality, 21 decayed, 22 corpse, 32 and up the keywords'
//! places in `Keywords::ALL`. Tests: bolt-cards tests/w4_c_kwcounters.rs.

use super::*;

const FINALITY: u8 = 20;
const DECAYED: u8 = 21;
const CORPSE: u8 = 22;
const KEYWORD: u8 = 32;

fn keyword(k: u8) -> Option<Keywords> {
    let i = k.checked_sub(KEYWORD)?;
    Keywords::ALL.get(usize::from(i)).map(|e| e.0)
}

/// How many of kind `k` `more` holds past the first.
fn past_first(more: &[(u8, i32)], k: u8) -> i32 {
    more.iter().find(|e| e.0 == k).map_or(0, |e| e.1)
}

impl Object {
    fn has_mark(&self, k: u8) -> bool {
        match k {
            FINALITY => self.finality,
            DECAYED => self.decayed,
            CORPSE => self.corpse_counter,
            _ => keyword(k).is_some_and(|w| self.keyword_counters.has(w)),
        }
    }

    /// How many counters of this kind are on it.
    pub(super) fn mark_count(&self, k: u8) -> i32 {
        if self.has_mark(k) {
            1 + past_first(&self.more_marks, k)
        } else {
            0
        }
    }

    /// Every such kind on it, with how many.
    pub(super) fn marks(&self) -> Vec<(u8, i32)> {
        let mut v: Vec<(u8, i32)> = Vec::new();
        if self.finality || self.decayed || self.corpse_counter {
            v.extend([FINALITY, DECAYED, CORPSE].map(|k| (k, self.mark_count(k))));
            v.retain(|e| e.1 > 0);
        }
        if self.keyword_counters != Keywords::NONE {
            let kinds = w4c_counters3::keyword_kinds(self.keyword_counters);
            v.extend(kinds.into_iter().map(|k| (k, self.mark_count(k))));
        }
        v
    }

    /// Makes it exactly `n` counters of this kind.
    pub(super) fn set_marks(&mut self, k: u8, n: i32) {
        let some = n > 0;
        match k {
            FINALITY => self.finality = some,
            DECAYED => self.decayed = some,
            CORPSE => self.corpse_counter = some,
            _ => {
                let Some(w) = keyword(k) else {
                    return;
                };
                self.keyword_counters = if some {
                    self.keyword_counters.with(w)
                } else {
                    Keywords::ALL
                        .iter()
                        .filter(|(x, _)| *x != w && self.keyword_counters.has(*x))
                        .fold(Keywords::NONE, |a, (x, _)| a.with(*x))
                };
            }
        }
        self.more_marks.retain(|e| e.0 != k);
        if n > 1 {
            self.more_marks.push((k, n - 1));
        }
    }

    /// Removes them all.
    pub(super) fn clear_marks(&mut self) {
        self.keyword_counters = Keywords::NONE;
        self.finality = false;
        self.decayed = false;
        self.corpse_counter = false;
        self.more_marks.clear();
    }

    /// How many keyword counters it had as it last left the battlefield (`Object::last_counters`).
    pub(super) fn last_keyword_marks(&self) -> Vec<(u8, i32)> {
        w4c_counters3::keyword_kinds(self.last_counters.2)
            .into_iter()
            .map(|k| (k, 1 + past_first(&self.last_more_marks, k)))
            .collect()
    }
}

impl Game {
    /// `by` puts counters of these kinds on `id` by an effect, all at once, each kind so many: how many
    /// that are in all, after the doublers and halvers. Reports nothing.
    pub(super) fn w4c_kwcounters_mark(&mut self, by: PlayerId, id: ObjId, kinds: &[(u8, i32)]) -> i32 {
        if self.obj(id).zone != Zone::Battlefield || self.cant_have_counters(id) {
            return 0;
        }
        let mut put = 0;
        for &(k, n) in kinds {
            // Half of one is none (an opponent's Vorinclex, Monstrous Raider).
            let n = self.w4c_doublers_effect_puts(by, id, n).max(0);
            if n > 0 {
                let o = self.obj_mut(id);
                o.set_marks(k, o.mark_count(k).saturating_add(n));
                put += n;
            }
        }
        put
    }
}

/// How many counters `marks` are in all.
pub(super) fn total(marks: &[(u8, i32)]) -> i32 {
    marks.iter().fold(0, |a, e| a.saturating_add(e.1))
}
