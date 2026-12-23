//! Push 4, core lane copy3: "when you next cast or activate ..., copy it", copies of what a creature
//! triggers as it enters, "[others] with the same name are goaded", emblems that copy, and what else
//! the Kenriths do.
//!
//! - **Copies** use lane C2's references (`w4c2_note`): "that spell" or "that ability" is the number in
//!   the trigger's `StackItem::amount`, and how many times it's copied is its `StackItem::x`.
//! - **Delayed triggers** ([`Next`]) and emblems make this lane's own triggers from
//!   `w4copy3_spell_cast` and `w4copy3_pushed`. A copy is neither cast nor activated, so it sets off
//!   none of them.
//! - **"Causes a triggered ability of that creature to trigger"**: the watcher triggers along with that
//!   ability, which has no targets yet, so its reference is renewed as it's put onto the stack. One
//!   that never gets there (its condition is false, it has no target) isn't copied.
//! - **Replicate** by tapping, or for the spell's own mana cost, is asked in game/w4c_copy2.rs.
//!
//! - **A copy of a planeswalker** that spends its last loyalty is its own card again before the ability
//!   resolves. The ability, and what an emblem gets from the copied card, are kept from when it was
//!   activated. This part is for every game with such a copy.
//!
//! Everything else here does nothing unless a card with this lane's pieces is in the game
//! ([`W4cCopy3State::on`]). Such a card turns the hooks of lanes C2 and copy2 on too.

use super::*;
use crate::effect::{W4cC2Effect, W4cCopy2Effect, W4cCopy3Effect, W4cCopy3Next, W4cCopy3When};

#[derive(Clone, Debug, Default)]
pub struct W4cCopy3State {
    /// A card in the game uses this lane's pieces: until then every hook does nothing.
    pub on: bool,
    /// "When you next ... this turn, copy that spell or ability."
    next: Vec<Next>,
    /// Triggered abilities with a reference (its number) that aren't on the stack yet, and the numbers
    /// of those that were put there.
    waiting: Vec<(i32, StackItem)>,
    placed: Vec<i32>,
    /// "Until your next turn": whose, the permanent, and what changed about it.
    changed: Vec<(PlayerId, ObjId, TypeChange)>,
    /// Whose instant, sorcery and planeswalker spells cost less, until whose next turn, and how much.
    discounts: Vec<(PlayerId, PlayerId, u8)>,
    /// Whose creatures attack if able during their next turn.
    must_attack: Vec<PlayerId>,
    /// Planeswalkers as they activated each of their loyalty abilities last.
    walkers: Vec<Walker>,
}

/// A planeswalker as it activated its loyalty ability number `n`: whether it was a copy, the number of the
/// (copied) card, and its triggered abilities, which its emblems have (`EmblemKind::Triggered`).
#[derive(Clone, Debug)]
struct Walker {
    id: ObjId,
    n: usize,
    copy: bool,
    def: usize,
    triggers: Vec<Trigger>,
    /// Which of them is its storm emblem's (Ral, Crackling Wit).
    storm: Option<usize>,
}

/// A delayed "when you next ... this turn".
#[derive(Clone, Copy, Debug)]
struct Next {
    p: PlayerId,
    turn: u32,
    source: ObjId,
    what: W4cCopy3Next,
    times: u8,
}

impl Game {
    pub(super) fn w4copy3_note_def(&mut self, def: usize) {
        if self.w4copy3.on {
            return;
        }
        let d = &self.defs[def];
        let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cCopy3(_)));
        let on = d.gr_pc.w4c_copy3 != crate::card::W4cCopy3Ext::default()
            || d.spell.as_ref().is_some_and(mine)
            || d.modes.iter().any(mine)
            || d.activated.iter().any(|a| mine(&a.ability))
            || d.loyalty_abilities.iter().any(|a| mine(&a.1))
            || d.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cCopy3(_)) || mine(&t.ability));
        if on {
            self.w4copy3.on = true;
            self.w4copy2.on = true; // its questions about replicate
            self.w4c2.on = true; // it places the copies
        }
    }

    // ----------------------------------------------------------------------- "when you next ..."

    /// `id` was tapped for mana, `colorless` or not (Magus Lucea Kane's own ability makes {C}{C}).
    pub(super) fn w4copy3_tapped_for_mana(&mut self, p: PlayerId, id: ObjId, colorless: bool) {
        if colorless && self.def_of(id).gr_pc.w4c_copy3.mana_copies_next_x && !self.lost_abilities(id) {
            self.w4copy3_note_next(p, id, W4cCopy3Next::XSpellOrAbility, 1);
        }
    }

    /// Its mana ability does more than add mana, so `p` may always use it, not only as the engine pays
    /// for something with it.
    pub(super) fn w4copy3_mana_moves(&self, p: PlayerId, v: &mut Vec<Action>) {
        let its = |a: &Action| match *a {
            Action::TapForMana(id, 5) => self.def_of(id).gr_pc.w4c_copy3.mana_copies_next_x,
            _ => false,
        };
        if !v.iter().any(its) && self.permanents(p).any(|x| its(&Action::TapForMana(x, 5))) {
            v.extend(self.mana_moves(p).into_iter().filter(its));
        }
    }

    fn w4copy3_note_next(&mut self, p: PlayerId, source: ObjId, what: W4cCopy3Next, times: u8) {
        let turn = self.turn;
        self.w4copy3.next.retain(|n| n.turn == turn);
        self.w4copy3.next.push(Next {
            p,
            turn,
            source,
            what,
            times,
        });
    }

    /// Those of `p`'s delayed triggers that `hit` picks, which are used up.
    fn w4copy3_take_next(&mut self, p: PlayerId, hit: impl Fn(W4cCopy3Next) -> bool) -> Vec<Next> {
        let turn = self.turn;
        let (now, later) = std::mem::take(&mut self.w4copy3.next)
            .into_iter()
            .filter(|n| n.turn == turn)
            .partition(|n| n.p == p && hit(n.what));
        self.w4copy3.next = later;
        now
    }

    // ------------------------------------------------------------------------ planeswalkers' emblems

    /// `id` activates its loyalty ability `n`: what its emblem would have is kept.
    pub(super) fn w4copy3_loyalty_activated(&mut self, id: ObjId, n: usize) {
        self.w4copy3.walkers.retain(|w| (w.id, w.n) != (id, n));
        let o = self.obj(id);
        let d = self.def_of(id);
        let walker = Walker {
            id,
            n,
            copy: o.printed_def.is_some() || o.w3cc.form > 0,
            def: o.def,
            triggers: d.triggers.clone(),
            storm: d.lp_pa.storm_emblem_trigger,
        };
        self.w4copy3.walkers.push(walker);
    }

    /// `card` as it activated the loyalty ability of its that resolves now.
    fn w4copy3_walker(&self, card: ObjId) -> Option<&Walker> {
        let item = &self.resolving.as_ref()?.item;
        let StackKind::Loyalty(n) = item.kind else {
            return None;
        };
        let its = |w: &&Walker| item.source == card && (w.id, w.n) == (card, n);
        self.w4copy3.walkers.iter().find(its)
    }

    /// While a loyalty ability of `card` resolves that it activated as a copy, or before it became one:
    /// the number and triggered abilities of the card it was then.
    pub(super) fn w4copy3_copied_walker(&self, card: ObjId) -> Option<(usize, Vec<Trigger>)> {
        let w = self.w4copy3_walker(card)?;
        let other = w.copy || self.obj(card).def != w.def || self.obj(card).w3cc.form > 0;
        other.then(|| (w.def, w.triggers.clone()))
    }

    /// `p` gets the storm emblem of `card` (Ral, Crackling Wit), an object of its own as in
    /// game/w4c_bugs21.rs: `card` may be or become another card's copy.
    pub(super) fn w4copy3_storm_emblem(&mut self, p: PlayerId, card: ObjId) {
        let (number, triggers, storm) = match self.w4copy3_walker(card) {
            Some(w) => (w.def, w.triggers.clone(), w.storm),
            None => {
                let d = self.def_of(card);
                let storm = d.lp_pa.storm_emblem_trigger;
                (self.obj(card).def, d.triggers.clone(), storm)
            }
        };
        let mut def = CardDef {
            triggers,
            ..CardDef::default()
        };
        def.lp_pa.storm_emblem_trigger = storm;
        let id = self.w4c_bugs21_emblem_object(p, number, def);
        self.lppa.storm_emblems.push((p, id));
    }

    /// `p`'s emblems with this trigger: the source of each one's ability (CR 113.7), and the trigger's
    /// number there.
    fn w4copy3_emblems(&self, p: PlayerId, when: W4cCopy3When) -> Vec<(ObjId, usize)> {
        let mine = |&(owner, kind, card): &(PlayerId, EmblemKind, ObjId)| match kind {
            EmblemKind::Triggered { when: w, trigger } if owner == p && w == When::W4cCopy3(when) => {
                Some((self.w4c_bugs21_emblem(owner, kind, card), trigger))
            }
            _ => None,
        };
        self.emblems.iter().filter_map(mine).collect()
    }

    /// `p` cast or activated `item`: the copies of it that trigger.
    fn w4copy3_copies(
        &mut self,
        p: PlayerId,
        item: &StackItem,
        next: Vec<Next>,
        emblems: Vec<(ObjId, usize)>,
        copy: Effect,
    ) {
        if next.is_empty() && emblems.is_empty() {
            return;
        }
        let that = self.w4c2_note(item.clone(), 0);
        for n in next {
            self.w4copy2_lane_trigger(n.source, p, copy, that, n.times);
        }
        for (emblem, trigger) in emblems {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(trigger),
                extra: Some(item.source),
                amount: that,
                ..Game::casting(emblem, p)
            });
        }
    }

    /// The mana cost of the spell `card` cast with this mode: of the half it's cast as.
    pub(super) fn w4copy3_mana_cost(&self, card: ObjId, mode: Option<u8>) -> Option<ManaCost> {
        let d = self.def_of(card);
        match (&d.omen, d.subsystems.left_cost) {
            (Some(o), _) if mode == Some(OMEN_MODE) => Some(o.cost),
            (_, Some(left)) => Some(left),
            _ => (!d.zones.no_mana_cost).then_some(d.cost),
        }
    }

    /// `item` was cast; it isn't on the stack yet.
    pub(super) fn w4copy3_spell_cast(&mut self, item: &StackItem) {
        let p = item.controller;
        let (instant, sorcery, _) = self.w4c2_spell_kind(item);
        let face_down = item.alt && self.def_of(item.source).morph.is_some(); // CR 702.37c: no mana cost
        let cost = self.w4copy3_mana_cost(item.source, item.mode);
        let has_x = !face_down && cost.is_some_and(|c| c.x > 0);
        let next = self.w4copy3_take_next(p, |what| match what {
            W4cCopy3Next::XSpellOrAbility => has_x,
            W4cCopy3Next::InstantSorceryOrLoyalty => instant || sorcery,
        });
        let emblems = if instant || sorcery {
            self.w4copy3_emblems(p, W4cCopy3When::EmblemCastInstantOrSorcery)
        } else {
            Vec::new()
        };
        let copy = Effect::LaneW4cCopy2(W4cCopy2Effect::CopyThatSpellX);
        self.w4copy3_copies(p, item, next, emblems, copy);
    }

    /// The top entry was just put onto the stack, before lanes C2 and copy2 see it.
    pub(super) fn w4copy3_pushed(&mut self) {
        let Some(item) = self.items.last().cloned() else {
            return;
        };
        let same = |w: &(i32, StackItem)| {
            (w.1.kind, w.1.source, w.1.controller) == (item.kind, item.source, item.controller)
        };
        if let Some(at) = self.w4copy3.waiting.iter().position(same) {
            let (n, _) = self.w4copy3.waiting.remove(at);
            self.w4c2_renote(n, &item); // with its targets
            self.w4copy3.placed.push(n);
        }
        let ability = self.w4c2_being_activated();
        let loyalty = self.w4copy2_being_activated();
        if !ability && !loyalty {
            return; // a spell, a trigger, or a copy
        }
        let has_x = match item.kind {
            StackKind::Activated(n) if self.activated_of(item.source, n).exiled_card_x => true, // Prototype Portal
            StackKind::Activated(n) => self.activated_of(item.source, n).mana.x > 0,
            _ => false, // −X isn't {X}
        };
        let p = item.controller;
        let next = self.w4copy3_take_next(p, |what| match what {
            W4cCopy3Next::XSpellOrAbility => has_x,
            W4cCopy3Next::InstantSorceryOrLoyalty => loyalty,
        });
        let emblems = self.w4copy3_emblems(p, W4cCopy3When::EmblemActivate);
        let copy = Effect::LaneW4cCopy3(W4cCopy3Effect::CopyThatAbilityX);
        self.w4copy3_copies(p, &item, next, emblems, copy);
    }

    // --------------------------------------------------------------- what a creature triggers

    /// `id` just entered, and the triggers from `before` on are what that caused.
    pub(super) fn w4copy3_entered(&mut self, before: usize, id: ObjId) {
        if self.triggered.len() <= before || !self.types_of(id).creature {
            return;
        }
        let p = self.obj(id).controller;
        let mut watchers: Vec<(ObjId, usize)> = Vec::new();
        for q in self.opponents(p) {
            for x in self.permanents(q) {
                if self.lost_abilities(x) || self.phased_out_now(x) {
                    continue;
                }
                for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                    if t.when == When::W4cCopy3(W4cCopy3When::OpponentsEnteringCreatureTriggers) {
                        watchers.push((x, n));
                    }
                }
            }
        }
        if watchers.is_empty() {
            return;
        }
        // A Saga's chapter abilities trigger from its lore counter.
        let chapter = |t: &StackItem| match t.kind {
            StackKind::Trigger(n) => {
                let when = self.def_of(id).triggers.get(n).map(|tr| tr.when);
                matches!(when, Some(When::Chapter(_)))
            }
            _ => false,
        };
        let its: Vec<StackItem> = self.triggered[before..]
            .iter()
            .filter(|t| t.source == id && t.controller == p && !chapter(t))
            .cloned()
            .collect();
        if self.items.is_empty() && before == 0 && self.w4copy3.placed.len() > 64 {
            self.w4copy3.waiting.clear();
            self.w4copy3.placed.clear();
        }
        if self.choosing.is_none() && self.mode_pending.is_none() {
            // Those that were never put onto the stack.
            let triggered = &self.triggered[..before];
            let same = |w: &StackItem, t: &StackItem| {
                (w.kind, w.source, w.controller) == (t.kind, t.source, t.controller)
            };
            self.w4copy3
                .waiting
                .retain(|w| triggered.iter().any(|t| same(&w.1, t)));
        }
        for t in its {
            let that = self.w4c2_note(t.clone(), 0);
            self.w4copy3.waiting.push((that, t));
            for &(x, n) in &watchers {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    amount: that,
                    source_zcc: Some(self.obj(x).zcc),
                    ..Game::casting(x, self.obj(x).controller)
                });
            }
        }
    }

    // --------------------------------------------------------------------------------- goaded

    /// The controllers of the creatures that goad `id`, each having "other creatures with the same name
    /// as this creature are goaded".
    pub(super) fn w4copy3_goaders(&self, id: ObjId) -> Vec<PlayerId> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || o.face_down || !self.types_of(id).creature {
            return Vec::new(); // face down it has no name
        }
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| x != id && self.def_of(x).gr_pc.w4c_copy3.goads_same_name)
            .filter(|&x| self.name_of(x) == self.name_of(id))
            .filter(|&x| !self.lost_abilities(x) && !self.phased_out_now(x))
            .map(|x| self.obj(x).controller)
            .collect()
    }

    // ---------------------------------------------------------------------- "until your next turn"

    /// `active`'s turn began, or would have if they hadn't left the game.
    pub(super) fn w4copy3_turn_began(&mut self, active: PlayerId) {
        let (over, on): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4copy3.changed)
            .into_iter()
            .partition(|c| c.0 == active);
        self.w4copy3.changed = on;
        for (_, id, change) in over {
            let changes = &mut self.obj_mut(id).type_changes;
            if let Some(n) = changes.iter().position(|c| *c == change) {
                changes.remove(n);
            }
        }
        self.w4copy3.discounts.retain(|d| d.1 != active);
        if self.w4copy3.must_attack.contains(&active) {
            self.w4copy3.must_attack.retain(|&q| q != active);
            self.must_attack_turn[active] = self.turn;
        }
    }

    /// How much less `p` pays for the spell `c`, cast with `mode`.
    pub(super) fn w4copy3_discount(&self, p: PlayerId, c: ObjId, mode: CastMode) -> usize {
        let less = self.w4copy3.discounts.iter().filter(|d| d.0 == p);
        let less: usize = less.map(|d| d.2 as usize).sum();
        if less == 0 || (mode.alt && self.def_of(c).morph.is_some()) {
            return 0; // face down it's a creature spell
        }
        let t = self.w3ck_cast_types(c, mode.mode);
        if t.instant || t.sorcery || t.planeswalker {
            less
        } else {
            0
        }
    }

    // ---------------------------------------------------------------------------------- effects

    pub(super) fn w4copy3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCopy3Effect) {
        let p = item.controller;
        let player = |slot: u8| match (item.targets.get(slot as usize), legal.get(slot as usize)) {
            (Some(&Chosen::Player(q)), Some(true)) => Some(q),
            _ => None,
        };
        match e {
            W4cCopy3Effect::CopyNext { what, times } => {
                self.w4copy3_note_next(p, item.source, what, times);
            }
            W4cCopy3Effect::CopyThatAbilityX => {
                for _ in 0..item.x {
                    self.w4c2_effect(item, legal, W4cC2Effect::CopyThatAbility);
                }
            }
            W4cCopy3Effect::IfThatAbilityWasPutOnTheStack => {
                if !self.w4copy3.placed.contains(&item.amount) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            W4cCopy3Effect::AttacksDuringNextTurn(slot) => {
                if let Some(q) = player(slot) {
                    self.w4copy3.must_attack.push(q);
                }
            }
            W4cCopy3Effect::DamageTappedCreatures { slot, n } => {
                let Some(q) = player(slot) else {
                    return;
                };
                let tapped: Vec<ObjId> = self
                    .creatures(q)
                    .filter(|&c| self.obj(c).tapped && !self.phased_out_now(c))
                    .collect();
                for c in tapped {
                    self.deal_damage(item.source, Target::Object(c), n as i32);
                }
            }
            W4cCopy3Effect::LosesAbilitiesUntilYourNextTurn {
                slot,
                power,
                toughness,
            } => {
                let there = |&c: &ObjId| self.obj(c).zone == Zone::Battlefield;
                if let Some(c) = Game::slot_object(item, legal, slot).filter(there) {
                    let change = TypeChange {
                        zcc: self.obj(c).zcc,
                        turn: u32::MAX,
                        base_pt: Some((power as i32, toughness as i32)),
                        lose_abilities: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                    self.w4copy3.changed.push((p, c, change));
                }
            }
            W4cCopy3Effect::SpellsCostLessUntilYourNextTurn { slot, less } => {
                if let Some(q) = player(slot) {
                    self.w4copy3.discounts.push((q, p, less));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_down_spell_has_no_x_in_its_mana_cost() {
        let mut hydra = CardDef::creature("Hydra", "{X}{G}{G}", 1, 1, Keywords::NONE);
        hydra.morph = ManaCost::parse("{X}{G}{G}");
        let plains = CardDef::basic_land("Plains", crate::Color::White);
        let deck = [0; 40];
        let decks: Vec<&[usize]> = vec![&deck; 4];
        let cmd: Vec<&[usize]> = vec![&[1]; 4];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(Arc::new(vec![plains, hydra]), &decks, &cmd, options, 1, 0);
        let card = g.add_card(2, 1, Zone::Hand);
        g.w4copy3_note_next(2, card, W4cCopy3Next::XSpellOrAbility, 1);
        // CR 702.37c: face down it has "no mana cost".
        let mut item = StackItem {
            alt: true,
            ..Game::casting(card, 2)
        };
        g.w4copy3_spell_cast(&item);
        assert_eq!((g.w4copy3.next.len(), g.triggered.len()), (1, 0));
        item.alt = false;
        g.w4copy3_spell_cast(&item);
        assert_eq!((g.w4copy3.next.len(), g.triggered.len()), (0, 1));
    }
}
