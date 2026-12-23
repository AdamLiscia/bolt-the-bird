//! Push 4, lane untilnext2: "until your next turn" effects that store `Game::next_turn_of`, the number
//! your next turn was going to have. An extra turn, a reversed turn order or a player leaving
//! afterwards moves that turn. So the numbers are put right as each turn begins: what waits for the
//! player whose turn it is ends, and what waits for another player lasts through this turn at least.
//! The number is only the expected one until then.
//!
//! Most of these lists name the player. A locked life total, "can't attack" and "can't block" also
//! hold durations of this turn only, so [`W4cUntilnext2State`] says which wait for a next turn.
//! (Power and toughness: game/w4c_bugs21.rs. Cards to play: game/w4c_untilnext.rs.)
use super::*;

/// A creature, its zcc, the expected number of the player's next turn, the player.
pub type Waits = Vec<(ObjId, u32, u32, PlayerId)>;

/// Which durations wait for whose next turn.
#[derive(Clone, Debug, Default)]
pub struct W4cUntilnext2State {
    /// This player's `Game::life_locked_until` waits for their next turn.
    pub life_locks: Seats<bool>,
    /// The entries of `Game::cant_attack_until` that wait for a player's next turn.
    pub cant_attack: Waits,
    /// The same for `LpPdState::cant_block`.
    pub cant_block: Waits,
    /// Cards a player may play until their next end step: (the card, its zcc, the player).
    pub end_step_plays: Vec<(ObjId, u32, PlayerId)>,
}

impl Game {
    /// `active`'s turn begins (numbered by now).
    pub(super) fn w4c_untilnext2_turn_began(&mut self, active: PlayerId) {
        self.w4c_untilnext2_over(active);
        let turn = self.turn;
        // Everything left waits for another player. (`u32::MAX`: for the rest of the game.)
        let later = |until: &mut u32| *until = (turn + 1).max(*until);
        self.goaded.iter_mut().for_each(|e| later(&mut e.2));
        self.instant_sorcery_discount_until
            .iter_mut()
            .for_each(|e| later(&mut e.1));
        self.lppc.protected_from.iter_mut().for_each(|e| later(&mut e.2));
        self.lpo
            .cant_attack_until
            .iter_mut()
            .for_each(|e| later(&mut e.2));
        self.lppb.g5.life_tax.iter_mut().for_each(|e| later(&mut e.1));
        self.damage_to_you_prevented_until
            .iter_mut()
            .flatten()
            .for_each(later);
        self.player_protected_until.iter_mut().flatten().for_each(later);
        for p in self.seats() {
            if self.w4cuntilnext2.life_locks[p] {
                self.life_locked_until[p].iter_mut().for_each(later);
            }
        }
        // These hold this-turn entries too, which are over: only the waiting ones go on.
        if !self.w4cuntilnext2.cant_attack.is_empty() {
            let waits = &mut self.w4cuntilnext2.cant_attack;
            waits.iter_mut().for_each(|e| later(&mut e.2));
            self.cant_attack_until = waits.iter().map(|e| (e.0, e.1, e.2)).collect();
        }
        if !self.w4cuntilnext2.cant_block.is_empty() {
            let waits = &mut self.w4cuntilnext2.cant_block;
            waits.iter_mut().for_each(|e| later(&mut e.2));
            self.lppd.cant_block = waits.iter().map(|e| (e.0, e.1, e.2)).collect();
        }
        // The Second Doctor: "during their next turn", so exactly the turn with this number.
        self.lppd.cant_attack.retain(|e| e.2 >= turn);
        for e in &mut self.lppd.cant_attack {
            if e.0 == active {
                e.2 = turn;
            } else {
                later(&mut e.2);
            }
        }
        // Dragonhawk: at the beginning of that player's next end step.
        for e in &mut self.delayed_end_step_exiled {
            if e.2 == active {
                e.3 = turn;
            }
        }
    }

    /// `p`'s next turn begins, or would have if they hadn't left the game (CR 800.4m): what waited
    /// for it is over.
    pub(super) fn w4c_untilnext2_over(&mut self, p: PlayerId) {
        self.goaded.retain(|e| e.3 != p || e.2 == u32::MAX);
        self.instant_sorcery_discount_until.retain(|e| e.0 != p);
        self.lppc.protected_from.retain(|e| e.0 != p);
        self.lpo.cant_attack_until.retain(|e| e.1 != p);
        self.lppb.g5.life_tax.retain(|e| e.0 != p);
        self.damage_to_you_prevented_until[p] = None;
        self.player_protected_until[p] = None;
        if std::mem::take(&mut self.w4cuntilnext2.life_locks[p]) {
            self.life_locked_until[p] = None;
        }
        if self.w4cuntilnext2.cant_attack.iter().any(|e| e.3 == p) {
            self.w4cuntilnext2.cant_attack.retain(|e| e.3 != p);
            self.cant_attack_until.clear(); // those left are put back as the turn begins
        }
        if self.w4cuntilnext2.cant_block.iter().any(|e| e.3 == p) {
            self.w4cuntilnext2.cant_block.retain(|e| e.3 != p);
            self.lppd.cant_block.clear();
        }
    }

    /// `p` may play `c`, just exiled, until their next end step, in turn `until`
    /// (`next_end_step_turn`): this one's, or that of their next turn.
    pub(super) fn w4c_untilnext2_play(&mut self, c: ObjId, p: PlayerId, until: u32) {
        if until > self.turn {
            self.w4c_untilnext_play(c, p); // game/w4c_untilnext.rs
        } else {
            self.obj_mut(c).playable = Some((p, until));
        }
        let entry = (c, self.obj(c).zcc, p);
        self.w4cuntilnext2.end_step_plays.push(entry);
    }

    /// `active`'s end step begins, so what lasts until their next one expires (CR 500.4).
    pub(super) fn w4c_untilnext2_end_step(&mut self, active: PlayerId) {
        if self.w4cuntilnext2.end_step_plays.is_empty() {
            return;
        }
        let (over, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4cuntilnext2.end_step_plays)
            .into_iter()
            .partition(|e| e.2 == active);
        self.w4cuntilnext2.end_step_plays = wait;
        for (c, zcc, p) in over {
            let o = self.obj_mut(c);
            // Not a permission for as long as it stays exiled, from something else.
            if o.zcc == zcc && o.playable.is_some_and(|(q, until)| q == p && until != u32::MAX) {
                o.playable = None;
            }
        }
    }
}
