//! The backstop against unbounded recursion through `Game::has_subtype` (lane BR).
//!
//! A creature's subtypes can depend on static abilities (layer 4), and a static's scope or condition
//! can read subtypes. `has_subtype` only evaluates the statics that give the asked subtype, so the
//! ordinary layer-4 <- layer-6 loops can't form (CR 613.8: an ability that doesn't change
//! subtypes doesn't take part). Two subtype-giving statics that read each other's subtypes still
//! would: no dependency order untangles them, and before this the worker's stack overflowed
//! (SIGSEGV, seeds 55411018 and 60003000).
//!
//! So `has_subtype` counts how deeply it is nested on this thread. Past [`LIMIT`] it answers from
//! printed and base characteristics (`has_base_subtype`) instead of recursing, and keeps answering
//! that way until the outermost `has_subtype` returns: a loop usually branches (Sting asks "Goblin"
//! and "Orc" at every level), so a depth limit alone would trade the stack overflow for a 2^64
//! hang. A finite query never nests anywhere near that deep, so no answer changes outside a loop
//! that used to crash. The count lives in a thread-local (as `source_memo`'s memo does), so `Game`
//! and its clones stay plain.

use std::cell::Cell;

/// The deepest `has_subtype` nests on one thread before it stops reading statics. Real boards
/// nest a few levels; each level is a handful of frames, so this fits easily in a 2 MB stack.
pub(super) const LIMIT: u32 = 64;

/// The tripped flag, in [`STATE`] beside the depth (one thread-local read per call).
const TRIPPED: u32 = 1 << 31;

thread_local! {
    /// The nesting depth, with [`TRIPPED`] set once the limit is hit under the current outermost
    /// level (cleared when that level is left).
    static STATE: Cell<u32> = const { Cell::new(0) };
    static TRIPS: Cell<u64> = const { Cell::new(0) };
}

/// One level of `has_subtype` nesting, left (on unwind too) when dropped.
pub(super) struct Level;

impl Level {
    /// Enters a level; None when that would pass [`LIMIT`] (one trip counted), or when the limit
    /// was already hit under the current outermost level.
    #[inline]
    pub(super) fn enter() -> Option<Level> {
        STATE.with(|st| {
            let v = st.get();
            if v < LIMIT {
                st.set(v + 1);
                return Some(Level);
            }
            if v & TRIPPED == 0 {
                st.set(v | TRIPPED);
                TRIPS.with(|t| t.set(t.get() + 1));
            }
            None
        })
    }
}

impl Drop for Level {
    #[inline]
    fn drop(&mut self) {
        STATE.with(|st| {
            // The depth is never 0 under a live Level. Back at the outermost level's caller, the
            // next query starts afresh.
            let v = st.get() - 1;
            st.set(if v & !TRIPPED == 0 { 0 } else { v });
        });
    }
}

/// How many times this thread's `has_subtype` hit [`LIMIT`] (tests and diagnostics).
pub(super) fn trips() -> u64 {
    TRIPS.with(Cell::get)
}
