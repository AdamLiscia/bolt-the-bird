//! Push 4 core, lane LAST6: Access Maze's "Once during each of your turns, you may cast a spell from
//! your hand by paying life equal to its mana value rather than paying its mana cost."
//!
//! It is one of game/w3c_e.rs's ways to cast a card, with `W3cEFrom::W4cLast6YourHand`: offered as
//! `Action::CastFromGraveyardAs(card, W3CE_WAY + k)` for the card in hand, then its caster picks how to
//! cast it (a mode, a kicker, an Adventure or split half, a back face, ...) in a cast window with only
//! that card.
//!
//! - The life is an alternative cost, so no other one applies (CR 118.9a) and X is 0 (CR 107.3b).
//!   Additional costs and cost changes still count (CR 118.9d).
//! - The life is the mana value of what is cast: the half or face, or both halves of a fused spell. A
//!   card without a mana cost costs 0 life (CR 118.6a, 202.3a).
//! - Timing is the spell's own (CR 601.3).
//!
//! Nothing here runs in a game without such a way: every hook asks `w3ce.on` first.

use super::w3c_e::W3cEWay;
use super::*;
use crate::card::ExtraCost;

impl Game {
    /// The mana value of `card` cast in this mode, its faces and halves told apart; X is 0.
    fn w4c_last6_mana_value(&self, card: ObjId, mode: Option<u8>, kicked: bool) -> i32 {
        let d = self.def_of(card);
        let half = match (&d.omen, mode) {
            (Some(o), Some(OMEN_MODE)) => o.cost,
            _ => d.subsystems.left_cost.unwrap_or(d.cost),
        };
        let mut n = half.mana_value();
        if let (true, true, Some(right)) = (d.lp_pc.fuse, kicked, d.kicker) {
            n += right.mana_value();
        }
        n as i32
    }

    /// `card` is being cast this way in `mode`: its mana cost isn't paid.
    pub(super) fn w4c_last6_no_mana_cost(&self, card: ObjId, mode: CastMode) -> bool {
        !mode.alt && !mode.flashback && self.w3ce_w4c_last6(card)
    }

    /// `card` is being cast this way with both halves fused: neither half's mana is paid.
    pub(super) fn w4c_last6_fused(&self, card: ObjId) -> bool {
        self.def_of(card).lp_pc.fuse && self.w3ce_w4c_last6(card)
    }

    /// Whether `p` can pay the life for `card` in `mode`, and the life its additional costs take.
    fn w4c_last6_life_ok(&self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(card);
        let mut more = 0;
        if d.mana_ext.pay_x_life {
            more += mode.x as i32;
        }
        if let (Some(ExtraCost::DiscardOrPayLife(n)), None) = (&d.extra_cost, mode.extra) {
            more += *n;
        }
        let n = self.w4c_last6_mana_value(card, mode.mode, mode.kicked);
        // CR 119.4, 119.8.
        n == 0 || (self.players[p].life >= n + more && !self.life_locked(p))
    }

    /// How the casting action `a` casts its card, if it can go with this way: no other alternative
    /// cost, and no {X} above 0.
    fn w4c_last6_mode(&self, p: PlayerId, a: Action) -> Option<(ObjId, CastMode)> {
        let c = match a {
            Action::CastOmen(c) => {
                let mode = CastMode {
                    mode: Some(OMEN_MODE),
                    ..CastMode::default()
                };
                return Some((c, mode));
            }
            Action::CastModal(c, 1) if self.casts_back_face(c) => return None, // listed by itself
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastModal(c, _)
            | Action::CastX(c, _) => c,
            _ => return None,
        };
        let d = self.def_of(c);
        let modes = self.s16_with_conspire(p, c, self.cast_modes(p, c, false));
        let mode = modes.into_iter().find(|m| m.0 == a)?.1;
        let pitched = mode.extra.is_some()
            && (d.pitch_not_your_turn.is_some()
                || d.mana_ext.pitch_with_life.is_some()
                || d.gr_pc.pitch_blue > 0
                || d.mana_ext.alt_sacrifice_nontoken_color.is_some());
        (!mode.alt && !pitched && (mode.x == 0 || d.cost.x == 0)).then_some((c, mode))
    }

    /// The nonland back face of a modal double-faced card in hand: `back_face_castable` but for its
    /// mana, which isn't paid.
    fn w4c_last6_back_face(&self, p: PlayerId, card: ObjId) -> bool {
        if !self.casts_back_face(card) || self.cast_zone_blocked(p, Zone::Hand) {
            return false;
        }
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let mut g = self.clone();
        let any = ManaSource::of(&crate::Color::ALL);
        g.players[p].pool.extend(std::iter::repeat_n(any, 30));
        if !g.back_face_castable(p, card, sorcery_timing || self.flash_all(p)) {
            return false;
        }
        let mut g = self.clone();
        g.obj_mut(card).transformed = true;
        let mode = CastMode::default();
        g.mode_can_target(p, card, mode)
            && g.mode_affordable(p, card, mode)
            && g.w4c_last6_life_ok(p, card, mode)
    }

    /// The ways to cast these cards from `p`'s hand for life now.
    fn w4c_last6_casts(&self, p: PlayerId, way: W3cEWay, cards: &[ObjId]) -> Vec<Action> {
        // The cards' own timing, targets and other costs, priced this way, on a copy.
        let mut g = self.w3ce_w4c_last6_trial(way, cards);
        for &c in cards {
            if g.def_of(c).zones.no_mana_cost {
                g.obj_mut(c).cast_free = true; // CR 118.6a: castable for an alternative cost
            }
        }
        let mut v: Vec<Action> = Vec::new();
        for a in g.priority_actions(p) {
            let Some((c, mode)) = g.w4c_last6_mode(p, a) else {
                continue;
            };
            if cards.contains(&c) && !v.contains(&a) && g.w4c_last6_life_ok(p, c, mode) {
                v.push(a);
            }
        }
        for &c in cards {
            if g.w4c_last6_back_face(p, c) {
                v.push(Action::CastModal(c, 1));
            }
        }
        v
    }

    /// The cards in `p`'s hand they can cast this way now.
    pub(super) fn w4c_last6_castable(&self, p: PlayerId, way: W3cEWay) -> Vec<ObjId> {
        let hand = self.players[p].hand.clone();
        let casts = self.w4c_last6_casts(p, way, &hand);
        let casts_it = |c: ObjId| {
            casts.iter().any(|a| match *a {
                Action::Cast(x)
                | Action::CastKicked(x)
                | Action::CastWith(x, _)
                | Action::CastModal(x, _)
                | Action::CastX(x, _)
                | Action::CastOmen(x) => x == c,
                _ => false,
            })
        };
        hand.into_iter().filter(|&c| casts_it(c)).collect()
    }

    /// The casts in the window opened for a card cast this way; `None` for any other window.
    pub(super) fn w4c_last6_window(&self, p: PlayerId) -> Option<Vec<Action>> {
        let (way, card) = self.w3ce_w4c_last6_using()?;
        if self.obj(card).zone != Zone::Hand {
            return Some(Vec::new());
        }
        Some(self.w4c_last6_casts(p, way, &[card]))
    }

    /// The spell's mana is paid: now the life, if it's cast this way. `false` if it can't be paid
    /// (another life cost took it): `apply` rolls the cast back.
    pub(super) fn w4c_last6_pay(&mut self, p: PlayerId, item: &StackItem) -> bool {
        if !self.w3ce_w4c_last6(item.source) {
            return true;
        }
        let n = self.w4c_last6_mana_value(item.source, item.mode, item.kicked);
        let short = n > 0 && (self.players[p].life < n || self.life_locked(p));
        if short && self.cast_snapshot.is_some() {
            self.pay_failed = Some(format!("{n} life for {}", self.def_of(item.source).name));
            return false;
        }
        if n > 0 {
            self.pay_life(p, n);
        }
        true
    }
}
