//! Push 4, lane bugs16: helpers for rules fixes.
use super::*;

impl Game {
    /// A filter for something a cost or effect chooses without targeting it: shroud, hexproof and
    /// the like only stop targeting (CR 702.18a, 702.11b).
    pub(super) fn w4bugs16_untargeted(f: Filter) -> Filter {
        Filter {
            triggering: true,
            ..f
        }
    }
}
