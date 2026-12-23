//! Cards push 4, core lane fill6: what six deck cards needed beyond other lanes' pieces. Scripts in
//! bolt-cards/src/scripts/w4_c_fill6.rs, tests in bolt-cards/tests/w4_c_fill6.rs.
//!
//! - [`W4cFill6Cost::remove_x`]: "Remove X counters from an artifact or creature you control" (Moxite
//!   Refinery). The player announces X (`Action::ActivateX`), names one permanent with that many
//!   counters, then their kinds one by one if it has several, through lane H's counter choice
//!   (`W3cHOp::LaneW4cFill6Cost`). They come off as the ability's costs are paid.
//! - [`W4cFill6Cost::mana_creatures_first`]: with "untap a tapped creature you control" in a cost, a
//!   creature may be tapped for that cost's mana and then untapped for it (CR 601.2g, 602.2b), so
//!   creatures' mana is offered by hand even with automatic payment (Halo Fountain).
//! - `W4cManaRider::LaneW4cFill6Copy` and [`W4cFill6Effect::CopySpent`]: "When you spend this mana to
//!   cast a spell or activate an ability, copy that spell or ability" (Sunken Palace). Mana abilities
//!   can't be copied, so nothing triggers for them.
//!
//! The hooks read a field that is empty on every other card, or sit behind [`W4cFill6State::on`].

use super::*;
use crate::effect::W4cManaRider;

/// The rest of an activated ability's cost (`Activated::w4c_fill6`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cFill6Cost {
    /// "Remove X counters from an artifact or creature you control", of any kinds. Nothing else in
    /// the cost may be picked.
    pub remove_x: bool,
    /// Creatures' mana is offered by hand while this ability's source is untapped.
    pub mana_creatures_first: bool,
}

/// This lane's effects ([`Effect::LaneW4cFill6`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill6Effect {
    /// "Copy that spell or ability. You may choose new targets for the copy", even if it has left the
    /// stack. The trigger's amount numbers it in [`W4cFill6State`].
    CopySpent,
}

/// The counters an activation takes: (source, ability, permanent, its zcc, the kinds).
#[derive(Clone, Debug)]
struct Taking {
    source: ObjId,
    n: usize,
    from: ObjId,
    zcc: u32,
    kinds: Vec<(u8, i32)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFill6State {
    /// A card with this lane's mana rider or `mana_creatures_first` was added to the game.
    pub on: bool,
    taking: Option<Taking>,
    /// An ability that isn't a mana ability or a special action is being paid for: its source.
    paying: Option<ObjId>,
    /// Rider mana spent on that ability (`None`) or on a spell being cast: (the mana's source, who
    /// spent it, the spell), one per mana.
    spent: Vec<(ObjId, PlayerId, Option<ObjId>)>,
    /// What the waiting triggers are about, as it was cast or activated.
    copied: Vec<(i32, StackItem)>,
    last: i32,
}

/// When the counters come off, next to the mana.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Order {
    ManaFirst,
    CountersFirst,
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses them (`Game::note_def_gates`).
    pub(super) fn w4c_fill6_note_def(&mut self, def: usize) {
        if self.w4c_fill6.on {
            return;
        }
        let d = &self.defs[def];
        let copies = d.triggers.iter().any(|t| {
            t.ability
                .effects
                .iter()
                .any(|e| matches!(e, Effect::LaneW4cFill6(_)))
        });
        self.w4c_fill6.on = copies || d.activated.iter().any(|a| a.w4c_fill6.mana_creatures_first);
        if copies {
            self.w4c2.on = true; // the copies are placed by game/w4c_c2.rs
        }
    }

    // ---- "Remove X counters from an artifact or creature you control" ----

    /// Pays the mana of ability `n` of `id` on a copy of the game: false if it can't be.
    fn w4c_fill6_mana(&mut self, p: PlayerId, id: ObjId, n: usize) -> bool {
        let a = self.activated_of(id, n).clone();
        let (mana, exclude, source, life) = self.activation_bill(p, id, &a, None, 0, None);
        if !self.can_pay_for(p, &mana, exclude, PayFor::Ability(source)) {
            return false;
        }
        self.pay_mana_for(p, &mana, exclude, PayFor::Ability(source));
        self.pay_failed.is_none() && self.players[p].life >= life + a.life
    }

    /// How `kinds` can come off `from` for ability `n` of `id`, its mana paid too. A mana ability
    /// comes before every cost (CR 601.2g), so a permanent sacrificed for mana has no counters to
    /// take, and one whose mana needs its counters makes it while it has them.
    fn w4c_fill6_order(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        from: ObjId,
        kinds: &[(u8, i32)],
    ) -> Option<Order> {
        let there = |g: &Game| g.obj(from).zone == Zone::Battlefield && g.obj(from).zcc == self.obj(from).zcc;
        let has = |g: &Game| {
            let on = g.w3ch_counters(from);
            kinds
                .iter()
                .all(|k| on.iter().any(|&(c, m)| c == k.0 && m >= k.1))
        };
        if !there(self) || !has(self) {
            return None;
        }
        let mut g = self.clone();
        if g.w4c_fill6_mana(p, id, n) && there(&g) && has(&g) {
            return Some(Order::ManaFirst);
        }
        // The automatic payment used them up, or would have to: without them it pays otherwise.
        let mut g = self.clone();
        for &(k, m) in kinds {
            g.w3ch_remove(from, k, m);
        }
        (g.w4c_fill6_mana(p, id, n) && there(&g)).then_some(Order::CountersFirst)
    }

    /// Whether `x` counters can come off `from` with `taken` among them.
    fn w4c_fill6_can_take(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        from: ObjId,
        x: i32,
        taken: &[(u8, i32)],
    ) -> bool {
        let mut left = self.w3ch_counters(from);
        for &(k, m) in taken {
            match left.iter_mut().find(|e| e.0 == k) {
                Some(e) if e.1 >= m => e.1 -= m,
                _ => return false,
            }
        }
        let need = x - taken.iter().map(|e| e.1).sum::<i32>();
        if need < 0 || left.iter().map(|e| e.1).sum::<i32>() < need {
            return false;
        }
        // Fewer of a kind that makes mana never pays for more: each kind first, then the others in
        // order, is enough to try.
        (0..left.len().max(1)).any(|first| {
            let mut kinds: Vec<(u8, i32)> = taken.to_vec();
            let mut need = need;
            for i in 0..left.len() {
                let (k, m) = left[(first + i) % left.len()];
                let m = m.min(need);
                if m > 0 {
                    need -= m;
                    w4c_fill6_add(&mut kinds, k, m);
                }
            }
            self.w4c_fill6_order(p, id, n, from, &kinds).is_some()
        })
    }

    /// The artifacts and creatures `p` controls that `x` counters can come off, for this cost.
    fn w4c_fill6_from(&self, p: PlayerId, id: ObjId, n: usize, x: i32) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&f| self.types_of(f).artifact || self.types_of(f).creature)
            .filter(|&f| self.w4c_fill6_can_take(p, id, n, f, x, &[]))
            .collect()
    }

    /// Every X ability `n` of `id` can be activated with, the rest of it being fine.
    pub(super) fn w4c_fill6_offers(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        let nothing = self
            .permanents(p)
            .all(|f| !(self.types_of(f).artifact || self.types_of(f).creature));
        if nothing {
            return Vec::new(); // even no counters come from one
        }
        let most = self
            .permanents(p)
            .filter(|&f| self.types_of(f).artifact || self.types_of(f).creature)
            .map(|f| self.w3ch_counters(f).iter().map(|e| e.1).sum::<i32>())
            .max()
            .unwrap_or(0)
            .clamp(0, 99);
        // X comes from one permanent, so a smaller one is payable whenever a larger one is.
        let most = (1..=most)
            .rev()
            .find(|&x| !self.w4c_fill6_from(p, id, n, x).is_empty())
            .unwrap_or(0);
        (0..=most as u8)
            .map(|x| Action::ActivateX {
                id,
                n,
                victim: None,
                x,
            })
            .collect()
    }

    /// Ability `n` of `id` is activated with this X: what the counters come from is chosen first.
    pub(super) fn w4c_fill6_begin(&mut self, p: PlayerId, id: ObjId, n: usize, x: u8) {
        self.w4c_fill6.taking = None;
        if x == 0 {
            return self.activate_x(p, id, n, None, 0);
        }
        let from = self.w4c_fill6_from(p, id, n, i32::from(x));
        self.w3ch_take_x(p, id, n, x, from); // game/w3c_h.rs
    }

    #[allow(clippy::too_many_arguments)]
    /// `Game::w3ch_offer`: whether a counter of kind `k` can be the next one taken off `from`.
    pub(super) fn w4c_fill6_kind_ok(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        x: u8,
        from: ObjId,
        k: u8,
        chosen: &[(ObjId, u8, i32)],
    ) -> bool {
        let mut taken: Vec<(u8, i32)> = Vec::new();
        for &(y, c, m) in chosen {
            if y != from {
                return false; // all from the same one
            }
            w4c_fill6_add(&mut taken, c, m);
        }
        w4c_fill6_add(&mut taken, k, 1);
        self.w4c_fill6_can_take(p, id, n, from, i32::from(x), &taken)
    }

    /// `Game::w3ch_done`: the counters are chosen, and the activation goes on.
    pub(super) fn w4c_fill6_chosen(
        &mut self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        x: u8,
        chosen: &[(ObjId, u8, i32)],
    ) {
        let Some(&(from, _, _)) = chosen.first() else {
            return self.give_priority(p); // nothing to take them from: not activated
        };
        let mut kinds = Vec::new();
        for &(_, k, m) in chosen {
            w4c_fill6_add(&mut kinds, k, m);
        }
        let zcc = self.obj(from).zcc;
        self.w4c_fill6.taking = Some(Taking {
            source: id,
            n,
            from,
            zcc,
            kinds,
        });
        self.activate_x(p, id, n, None, x);
    }

    /// `Game::pay_activation`, before the mana: takes the counters now if they'd be gone after it.
    pub(super) fn w4c_fill6_before_mana(&mut self, p: PlayerId, id: ObjId, n: usize) {
        let Some(t) = self.w4c_fill6.taking.clone() else {
            return;
        };
        if (t.source, t.n) == (id, n)
            && self.w4c_fill6_order(p, id, n, t.from, &t.kinds) == Some(Order::CountersFirst)
        {
            self.w4c_fill6_take(id, n);
        }
    }

    /// `Game::pay_activation`, after the mana: takes them, unless that's done.
    pub(super) fn w4c_fill6_take(&mut self, id: ObjId, n: usize) {
        let Some(t) = self.w4c_fill6.taking.take() else {
            return;
        };
        if (t.source, t.n) != (id, n) {
            return;
        }
        let there = self.obj(t.from).zone == Zone::Battlefield && self.obj(t.from).zcc == t.zcc;
        let mut all = there;
        for (k, m) in t.kinds {
            all = all && self.w3ch_remove(t.from, k, m) == m;
        }
        if !all {
            // `apply` rolls the activation back.
            self.pay_failed = Some(format!("the counters for ability {n} of {id:?}"));
        }
    }

    // ---- creatures' mana before they're untapped ----

    /// `Game::loop_mana_moves`: `p`'s creatures' mana while such an ability of an untapped source is
    /// there to use it.
    pub(super) fn w4c_fill6_creature_mana(&self, p: PlayerId) -> Vec<Action> {
        let wanted = self.permanents(p).any(|x| {
            !self.obj(x).tapped
                && !self.lost_abilities(x)
                && self
                    .def_of(x)
                    .activated
                    .iter()
                    .any(|a| a.w4c_fill6.mana_creatures_first)
        });
        if !wanted {
            return Vec::new();
        }
        let mut v = self.mana_moves(p);
        v.retain(|a| matches!(*a, Action::TapForMana(x, _) if self.types_of(x).creature));
        v
    }

    // ---- "When you spend this mana to ... activate an ability" ----

    /// `Game::pay_activation`, `w3cd_pay_loyalty_tax`: an ability of `id` is about to be paid for
    /// (`Some`), or has been.
    pub(super) fn w4c_fill6_paying(&mut self, id: Option<ObjId>) {
        self.w4c_fill6.paying = id;
        if id.is_some() {
            self.w4c_fill6.spent.retain(|e| e.2.is_some());
        }
    }

    /// Whether what's paid for with `PayFor::Ability` now is an ability the rider copies.
    pub(super) fn w4c_fill6_pays_ability(&self) -> bool {
        self.w4c_fill6.paying.is_some()
    }

    /// `Game::w4cmana_plan`: `u` is this lane's rider mana, and spent on `spell` it would copy nothing.
    pub(super) fn w4c_fill6_holds(&self, p: PlayerId, u: &w4c_mana::W4cManaUnit, spell: PayFor) -> bool {
        let rider = W4cManaRider::LaneW4cFill6Copy;
        u.player == p && u.rider == Some(rider) && self.w4cmana_rider_applies(p, rider, spell).is_none()
    }

    /// One rider mana from `source` was spent on `spell`.
    pub(super) fn w4c_fill6_spent(&mut self, p: PlayerId, source: ObjId, spell: PayFor) {
        let card = match spell {
            PayFor::Spell(c) | PayFor::OmenSpell(c) => Some(c),
            _ => None,
        };
        self.w4c_fill6.spent.push((source, p, card));
    }

    /// `item` was cast, or activated and just put onto the stack: if rider mana paid for it, its
    /// triggers (one per mana, CR 106.6a).
    pub(super) fn w4c_fill6_paid_for(&mut self, item: &StackItem) {
        let card = match item.kind {
            StackKind::Spell => Some(item.source),
            StackKind::Activated(_) | StackKind::Loyalty(_) => None,
            _ => return,
        };
        if self.w4c_fill6.spent.is_empty() {
            return;
        }
        let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4c_fill6.spent)
            .into_iter()
            .partition(|e| e.2 == card);
        self.w4c_fill6.spent = rest;
        // Older ones no trigger is waiting for.
        let mut copied = std::mem::take(&mut self.w4c_fill6.copied);
        copied.retain(|c| {
            let resolving = self.resolving.as_ref().map(|r| &r.item);
            let mut waiting = self.items.iter().chain(&self.triggered).chain(resolving);
            waiting.any(|i| matches!(i.kind, StackKind::Trigger(_)) && i.amount == c.0)
        });
        self.w4c_fill6.copied = copied;
        for (source, p, _) in mine {
            let n = self
                .def_of(source)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbManaSpent);
            let Some(n) = n else { continue };
            self.w4c_fill6.last += 1;
            let amount = self.w4c_fill6.last;
            self.w4c_fill6.copied.push((amount, item.clone()));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                amount,
                ..Game::casting(source, p)
            });
        }
    }

    pub(super) fn w4c_fill6_effect(&mut self, item: &StackItem, e: W4cFill6Effect) {
        let p = item.controller;
        match e {
            W4cFill6Effect::CopySpent => {
                let about = self.w4c_fill6.copied.iter().find(|c| c.0 == item.amount);
                let Some((_, was)) = about.cloned() else {
                    return;
                };
                // As it is on the stack, or as it was put there (CR 608.2h).
                let same = |i: &&StackItem| {
                    i.kind == was.kind
                        && i.source == was.source
                        && i.x == was.x
                        && (was.source_zcc.is_none() || i.source_zcc == was.source_zcc)
                };
                let it = self.items.iter().rev().find(same).cloned().unwrap_or(was);
                if it.kind == StackKind::Spell {
                    self.w4c2_copy_spell(p, &it, None);
                } else {
                    self.w4c2_copy_ability(p, &it, 1);
                }
            }
        }
    }
}

/// `m` more of kind `k`.
fn w4c_fill6_add(kinds: &mut Vec<(u8, i32)>, k: u8, m: i32) {
    match kinds.iter_mut().find(|e| e.0 == k) {
        Some(e) => e.1 += m,
        None => kinds.push((k, m)),
    }
}
