//! Push 4, lane oldbugs: helpers for rules fixes in live cards.
use super::*;

impl Game {
    /// The most times `c`, cast in `mode`, can be kicked for its targets: Comet Storm's "choose any
    /// target, then choose another target for each time this spell was kicked" needs that many
    /// different ones (CR 115.3, 601.2c). Up to 30 for any other spell.
    pub(super) fn w4ob_kick_limit(&self, p: PlayerId, c: ObjId, mode: CastMode) -> u8 {
        const MOST: usize = 30;
        let spell = self.def_of(c).spell.as_ref();
        let Some(a) = spell.filter(|a| a.targets_one_plus_kicks) else {
            return MOST as u8;
        };
        let item = StackItem {
            x: mode.x,
            ..Game::casting(c, p)
        };
        let legal = a.targets.first().map_or(0, |f| {
            let all = self.candidates(f, p);
            all.into_iter().filter(|&t| self.slot_ok(&item, f, t)).count()
        });
        legal.min(a.targets.len()).saturating_sub(1).min(MOST) as u8
    }
}
