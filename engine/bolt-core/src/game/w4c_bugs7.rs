//! Push 4, lane bugs7: a choice never shows the order of a library.
use super::*;

impl Game {
    /// `Decision::NameCardInLibrary`'s answers: one card for each name in `p`'s library, by name,
    /// and `No` for a name that isn't there. No search and no shuffle comes with it, so nothing may
    /// depend on where the cards are (CR 401.2): the lowest id, given before the first shuffle,
    /// stands for its name.
    pub(super) fn w4bugs7_library_names(&self, p: PlayerId) -> Vec<Action> {
        let mut cards = self.players[p].library.clone();
        cards.sort_by_key(|&c| (self.def_of(c).name.as_str(), c.0));
        cards.dedup_by_key(|c| self.def_of(*c).name.as_str());
        let names = cards.into_iter().map(Action::Pick);
        names.chain(std::iter::once(Action::No)).collect()
    }

    /// "Search your library and/or graveyard ... If you search your library this way, shuffle": the
    /// shuffle comes once the search is answered (CR 701.23), before the rest of the effect. Done
    /// first, the cards offered would show the order that stays.
    pub(super) fn w4bugs7_shuffle_next(&mut self, p: PlayerId) {
        match self.resolving.as_mut() {
            Some(r) => r
                .remaining
                .push_front(Effect::LaneLpPb(crate::effect::LpPbEffect::ShuffleYourLibrary)),
            None => self.shuffle_library(p),
        }
    }
}
