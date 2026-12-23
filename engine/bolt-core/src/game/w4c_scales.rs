//! Core lane scales: all the +1/+1 counters a permanent enters with are one event (CR 122.6, 614.1c),
//! so each counter replacement applies once, to their total (CR 614.5), however many effects give
//! them: the permanent's own (bloodthirst, devour, riot, unleash, "enters with"), the effect that
//! put it there (undying, Evil Reawakened, Planar Incision) and other permanents' (Grumgully,
//! Metallic Mimic, Master Biomancer).
//!
//! Some of those are worked out before the permanent is on the battlefield and some after, a few
//! only once a player has answered (riot, unleash, devour, a clone's choice). So the entry keeps a
//! running total: each call works the replacements out again for everything so far and puts only
//! what's missing. No question is asked earlier or later than it was.
//!
//! A new counter modifier belongs in `Game::plus_counter_replacements` (game/lp_hs.rs) and nowhere
//! else: it's applied to the total here, and to counters put on later, from that one place.
//!
//! "That many plus one" then counts once, and Vorinclex's halving rounds down once. The doublers
//! gave the same number either way. A call for a counter put on the permanent later, not as it
//! enters (`Game::add_counters`), never comes here: that's an event of its own.
//!
//! "Whenever one or more counters are put on" triggers once for the entry, with the total
//! ([`Game::w4c_one_counters_trigger`]).

use super::*;

/// The +1/+1 counters one permanent is entering with, so far.
#[derive(Clone, Debug)]
pub struct EnterCounters {
    pub id: ObjId,
    /// Its zone-change count: when it comes back it's a new object (CR 400.7), with a new entry.
    pub zcc: u32,
    /// What the enter-with effects give, before replacements.
    pub raw: i32,
    /// What it was given, after them.
    pub given: i32,
    /// `Game::triggered`'s length before the counters put last.
    from: usize,
    /// The "one or more counters" triggers this entry made, as they wait in `Game::triggered`.
    made: Vec<StackItem>,
}

/// "Whenever [one or more counters are put on ...]": one trigger for each event, however many
/// counters. Not here: a trigger for each counter (Fathom Mage), those that trigger once a turn, and
/// Generous Patron, whose controller never puts the counters another player's creature enters with
/// (CR 122.6a).
fn one_or_more(when: When) -> bool {
    matches!(
        when,
        When::YouPutCounters // All Will Be One
            | When::PlusCountersOnYourCreature // Simic Ascendancy, Shalai and Hallar
            | When::CountersOnAnotherNonHydraYouControl // Wildwood Scourge
            | When::LpPbCountersOnSubtype // The Great Goblin
            | When::PlusCountersPutOnThis // Herd Baloth, Scurry Oak ...
            | When::W3cH(crate::W3cHWhen::YouPutPlusCountersOnYourCreature) // Terrasymbiosis
    )
}

impl Game {
    /// `n` more +1/+1 counters for the entry of `id`: how many to put on it now, so that it has
    /// what the replacements make of the entry's whole total. Its controller puts them there: none
    /// of these effects names a player (CR 122.6a).
    pub(super) fn w4c_enter_counters(&mut self, id: ObjId, n: i32) -> i32 {
        let zcc = self.obj(id).zcc;
        let at = self.lphs.entries.iter().position(|e| e.id == id && e.zcc == zcc);
        let at = at.unwrap_or_else(|| {
            self.lphs.entries.push(EnterCounters {
                id,
                zcc,
                raw: 0,
                given: 0,
                from: 0,
                made: Vec::new(),
            });
            self.lphs.entries.len() - 1
        });
        let e = &self.lphs.entries[at];
        let (raw, given) = (e.raw + n, e.given);
        let total = self.plus_counter_replacements(id, raw, self.obj(id).controller, true);
        let now = (total - given).max(0);
        let from = self.triggered.len();
        let e = &mut self.lphs.entries[at];
        (e.raw, e.given, e.from) = (raw, given + now, from);
        now
    }

    /// The triggers for the counters just put on `id`, which is entering, were made. If the entry
    /// had counters before, that's still the same event (CR 122.6, 603.2c): a "one or more
    /// counters" trigger already waiting for this entry gets the new amount added, and the new one
    /// isn't kept. The first can't be on the stack yet: triggers go there only in
    /// `put_triggers_on_stack`, whose one caller is `give_priority` (CR 603.3), after its riot and
    /// devour questions; unleash and a clone's choice are asked before it, as the spell finishes
    /// resolving. (If that changes, `counters_from_two_sources_trigger_once_with_the_total` fails.)
    /// Conditions are checked there too, so with every counter on.
    pub(super) fn w4c_one_counters_trigger(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let Some(at) = self.lphs.entries.iter().position(|e| e.id == id && e.zcc == zcc) else {
            return;
        };
        let from = self.lphs.entries[at].from.min(self.triggered.len());
        let mut made = std::mem::take(&mut self.lphs.entries[at].made);
        let before = made.len(); // from this entry's earlier counters
        let mut used = vec![false; before];
        for t in self.triggered.split_off(from) {
            if !self.w4c_counters_trigger(&t) {
                self.triggered.push(t);
                continue;
            }
            // The same ability of the same source. Two that are equal are interchangeable.
            let same = (0..before).find(|&k| {
                let m = &made[k];
                !used[k] && (m.source, m.controller, &m.kind) == (t.source, t.controller, &t.kind)
            });
            let waiting = same.and_then(|k| self.triggered.iter().rposition(|w| *w == made[k]));
            if let (Some(k), Some(w)) = (same, waiting) {
                used[k] = true;
                self.triggered[w].amount += t.amount;
                made[k].amount += t.amount;
            } else {
                made.push(t.clone());
                self.triggered.push(t);
            }
        }
        self.lphs.entries[at].made = made;
    }

    /// Whether `t` is a "one or more counters are put on" trigger.
    fn w4c_counters_trigger(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        let d = self.def_of(t.source);
        d.triggers.get(n).is_some_and(|tr| one_or_more(tr.when))
    }

    /// Every permanent that entered has all its counters, the questions about them answered (just
    /// before a player gets priority): counters from here on are other events, so nothing is kept.
    pub(super) fn w4c_entries_over(&mut self) {
        self.lphs.entries.clear();
    }
}
