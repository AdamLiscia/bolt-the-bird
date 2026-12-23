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
        self.w4ob_targets(p, c, mode.x, a).saturating_sub(1).min(MOST) as u8
    }

    /// Whether `c`, cast in `mode` with this X, has X different legal targets if it needs that many
    /// ("X target creatures", "each of X targets"; CR 115.3, 601.2c).
    pub(super) fn w4ob_x_in_range(&self, p: PlayerId, c: ObjId, mode: CastMode, x: u8) -> bool {
        let spell = self.def_of(c).spell.as_ref();
        let exact = spell.filter(|a| a.targets_exactly_x && mode.mode.is_none());
        exact.is_none_or(|a| usize::from(x) <= self.w4ob_targets(p, c, x, a))
    }

    /// How many different targets `a`, whose slots are all one target word, can have for `c`.
    fn w4ob_targets(&self, p: PlayerId, c: ObjId, x: u8, a: &Ability) -> usize {
        let item = StackItem {
            x,
            ..Game::casting(c, p)
        };
        let legal = a.targets.first().map_or(0, |f| {
            let all = self.candidates(f, p);
            all.into_iter().filter(|&t| self.slot_ok(&item, f, t)).count()
        });
        legal.min(a.targets.len())
    }

    /// A copy may have fewer legal targets left than the spell had. It isn't cast, so that doesn't
    /// stop it (CR 707.10c): the choice ends when none is left.
    pub(super) fn w4ob_copy_out_of_targets(item: &StackItem, options: &[Target]) -> bool {
        item.kind == StackKind::SpellCopy && options.is_empty()
    }
}
