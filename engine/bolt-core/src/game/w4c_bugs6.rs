//! Cards push 4, core lane bugs6: permanents sacrificed in one event see each other and themselves
//! (CR 603.10a, 701.21a). The event is `W4cB10State::together` (game/w4c_bugs10.rs).
//! Tests in bolt-cards/tests/w4_c_bugs6.rs.

use super::*;

/// Lane bugs6's state.
#[derive(Clone, Debug, Default)]
pub struct W4cB6State {
    /// Permanents already sacrificed for an effect whose other picks are still to come: they are
    /// announced as one event once the last is picked (`Game::w4cb6_announce_picked`).
    picked: Vec<(ObjId, PlayerId)>,
    /// Plumb the Forbidden: the other creatures sacrificed with `CastMode::extra` for the spell being
    /// cast.
    pub with_extra: Vec<ObjId>,
}

impl Game {
    /// `p` sacrifices `c`, one of those an effect takes: it leaves now, and is announced with the rest
    /// before the resolution goes on.
    pub(super) fn w4cb6_pick(&mut self, c: ObjId, p: PlayerId) {
        self.move_to(c, Zone::Graveyard);
        self.w4cb6.picked.push((c, p));
    }

    /// Announces what was picked with `w4cb6_pick`, if anything was.
    pub(super) fn w4cb6_announce_picked(&mut self) {
        if !self.w4cb6.picked.is_empty() {
            let event = std::mem::take(&mut self.w4cb6.picked);
            self.w4cb10_announce(event);
        }
    }

    /// Those of `cards` still on the battlefield are sacrificed at once.
    pub(super) fn w4cb6_sacrifice_there(&mut self, cards: impl IntoIterator<Item = ObjId>) {
        let there: Vec<ObjId> = cards
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Battlefield)
            .collect();
        self.w4cb10_sacrifice_all(&there);
    }

    /// The triggers `hit` picks of the permanents sacrificed in the same event as `id` (sacrificed by
    /// `p`), `id` included, as (permanent, trigger, who sacrificed it): leaving looks back in time (CR
    /// 603.10a). `hit` gets the `When`, who sacrificed that permanent, and whether it's `id` itself
    /// ("another" says no). Those still on the battlefield are `Game::fire`'s.
    pub(super) fn w4cb6_hearers(
        &self,
        id: ObjId,
        p: PlayerId,
        hit: impl Fn(When, PlayerId, bool) -> bool,
    ) -> Vec<(ObjId, usize, PlayerId)> {
        let alone = [(id, p)];
        let event = match self.w4cb10.together.as_slice() {
            [] => &alone[..],
            all => all,
        };
        let mut found = Vec::new();
        for &(x, q) in event {
            if self.obj(x).zone == Zone::Battlefield {
                continue; // back already, as a new object
            }
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if hit(t.when, q, x == id) {
                    found.push((x, n, q));
                }
            }
        }
        found
    }

    /// Those of `w4cb6_hearers` trigger.
    pub(super) fn w4cb6_fire(&mut self, id: ObjId, p: PlayerId, hit: impl Fn(When, PlayerId, bool) -> bool) {
        for (x, n, q) in self.w4cb6_hearers(id, p, hit) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, q)
            });
        }
    }
}
