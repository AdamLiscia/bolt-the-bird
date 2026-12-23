//! Push 4 core, lane bugs41: a Saga that has lost its abilities (Urza's Saga under Blood Moon, CR
//! 305.7; a Saga creature under Dress Down).
//!
//! - It enters without a lore counter: that comes from an intrinsic ability (CR 715.3a). "Urza's Saga
//!   will now enter with zero lore counters instead of one while Blood Moon is on the battlefield."
//!   (Secrets of Strixhaven Update Bulletin, Wizards of the Coast, April 15, 2026)
//! - Its controller puts none on it as their precombat main phase begins, and it isn't sacrificed:
//!   both are only for a Saga "with one or more chapter abilities" (CR 715.3c, 715.4).
//! - A lore counter an effect puts on it triggers no chapter.

use super::*;

impl Game {
    /// Whether `id` is a Saga that has its intrinsic and chapter abilities.
    pub(super) fn w4bugs41_works(&self, id: ObjId) -> bool {
        self.is_saga(id) && !self.lost_abilities(id)
    }
}
