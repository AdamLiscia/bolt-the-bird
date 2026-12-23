//! Cards push 4, core lane fill8: five cards other lanes had left.
//!
//! - Hatchery Sliver: replicate (CR 702.56), printed and given ("Each Sliver spell you cast has
//!   replicate. The replicate cost is equal to its mana cost."). How often each replicate cost is
//!   paid is asked as the spell is cast, however it's cast (`Decision::ChooseKickCount`), once per
//!   instance: "each is paid separately and triggers based on the payments made for it" (CR 702.56b).
//!   An instance that was paid for gives the spell its own "when you cast this spell" ability
//!   (game/w4c_p2.rs); the copies are game/w3c_c.rs' (`W3cCEffect::CopySpell`).
//! - Aragorn, King of Gondor: "creatures can't block this turn" changes no characteristics, so it's a
//!   rule for the turn, for creatures that come later too (CR 611.2c).
//! - Defenders of Humanity: the X of the spell for the enters ability (CR 107.3m), also once the
//!   enchantment has left (it can be exiled for its other ability in response).
//! - Ace, Fearless Rebel: the reflexive trigger remembers the player Ace attacked (CR 508.5, 603.12)
//!   and which object Ace was; the sacrifice is lane C2's.
//! - Firja's Retribution has no piece here (game/w4c_p2.rs).

use super::*;
use crate::effect::W3cCEffect;

/// A card's lane fill8 pieces (see [`crate::card::ManaExt::w4c_fill8`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cFill8Ext {
    /// "Replicate [cost]" (CR 702.56a).
    pub replicate: Option<ManaCost>,
    /// "Each Sliver spell you cast has replicate. The replicate cost is equal to its mana cost."
    pub slivers_have_replicate: bool,
    /// Its X is read by [`W4cFill8Effect::CreateTokensEnteredX`], also after it has left.
    pub remembers_x: bool,
}

/// Lane fill8's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill8Effect {
    /// Replicate's "copy it for each time its replicate cost was paid", for the spell's instance of
    /// this number.
    ReplicateCopies(u8),
    /// "If you're the monarch, creatures can't block this turn."
    IfMonarchNoBlocks,
    /// "Create X [tokens]", X the spell's that became the source.
    CreateTokensEnteredX { def: usize },
    /// "When you do, ...": the source's trigger of this number, about the player it attacked.
    WhenYouDo(usize),
    /// "Put a +1/+1 counter on [the source], then it fights [the creature in `slot`, if any]."
    CounterThenFight { slot: u8 },
}

/// One instance of replicate on a spell being cast.
#[derive(Clone, Debug)]
struct Replicate {
    /// What gives it, and the object that was: `None` if it's the spell's own.
    from: Option<(ObjId, u32)>,
    cost: ManaCost,
    times: u8,
}

/// A spell with replicate as its costs are chosen, until it's cast.
#[derive(Clone, Debug)]
struct Casting {
    card: ObjId,
    /// Its zone-change count where it was cast from.
    zcc: u32,
    mode: CastMode,
    /// What casts it goes straight to `Game::cast_now`.
    now: bool,
    replicates: Vec<Replicate>,
    /// The instance asked about now; all of them are answered at the end.
    at: usize,
}

/// Lane fill8's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFill8State {
    /// A card with a [`W4cFill8Ext`] piece is or was in this game (`Game::note_def_gates`).
    pub on: bool,
    casting: Option<Casting>,
    /// Paid replicate costs this turn: (spell, its zone-change count on the stack, instance, times,
    /// turn).
    paid: Vec<(ObjId, u32, u8, u8, u32)>,
    /// The turn in which creatures can't block (0: none).
    pub no_blocks_turn: u32,
    /// The X of a permanent that has left the battlefield: (it, its zone-change count there, X).
    left_x: Vec<(ObjId, u32, u8)>,
}

impl Game {
    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn fill8_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut on, mut replicate) = (false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let ext = &f.mana_ext.w4c_fill8;
            on |= *ext != W4cFill8Ext::default();
            replicate |= ext.replicate.is_some() || ext.slivers_have_replicate;
        }
        self.fill8.on |= on;
        self.w4cp2.on |= replicate; // it gives the spell its trigger (`Game::fill8_spell_cast`)
    }

    // ---- replicate ----

    /// The instances of replicate `card` has as `p` casts it in `mode`.
    fn fill8_replicates(&self, p: PlayerId, card: ObjId, mode: CastMode) -> Vec<Replicate> {
        let d = self.def_of(card);
        // Another half's text, or a face-down spell's none.
        if mode.mode == Some(OMEN_MODE) || (mode.alt && d.morph.is_some()) {
            return Vec::new();
        }
        let mut v = Vec::new();
        if let Some(cost) = d.mana_ext.w4c_fill8.replicate {
            v.push(Replicate {
                from: None,
                cost,
                times: 0,
            });
        }
        // No mana cost can't be paid (CR 118.6).
        if d.zones.no_mana_cost || !self.has_subtype(card, "Sliver") {
            return v;
        }
        let cost = d.cost.with_x(if d.cost.x > 0 { mode.x } else { 0 });
        for x in self.permanents(p) {
            if self.def_of(x).mana_ext.w4c_fill8.slivers_have_replicate && !self.lost_abilities(x) {
                v.push(Replicate {
                    from: Some((x, self.obj(x).zcc)),
                    cost,
                    times: 0,
                });
            }
        }
        v
    }

    /// `p` casts `card`: whether a question about a replicate cost comes first. `now`: as
    /// `Game::cast_now` begins.
    pub(super) fn fill8_asks_replicate(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        now: bool,
    ) -> bool {
        let zcc = self.obj(card).zcc;
        let answered = |c: &Casting| c.card == card && c.zcc == zcc && c.at == c.replicates.len();
        if self.fill8.casting.as_ref().is_some_and(answered) {
            return false;
        }
        self.fill8.casting = None;
        let replicates = self.fill8_replicates(p, card, mode);
        if replicates.is_empty() {
            return false;
        }
        self.fill8.casting = Some(Casting {
            card,
            zcc,
            mode,
            now,
            replicates,
            at: 0,
        });
        self.fill8_ask_next(p)
    }

    /// Asks how often the next replicate cost that can be paid is paid. False: none is left to ask.
    fn fill8_ask_next(&mut self, p: PlayerId) -> bool {
        while let Some(c) = &self.fill8.casting {
            if c.at == c.replicates.len() {
                break;
            }
            let (card, mode, at) = (c.card, c.mode, c.at);
            let mut g = self.clone();
            let mut max = 0;
            for n in 1..=30 {
                if let Some(c) = &mut g.fill8.casting {
                    c.replicates[at].times = n;
                }
                if !g.mode_affordable(p, card, mode) {
                    break;
                }
                max = n;
            }
            if max > 0 {
                self.ask(p, Decision::ChooseKickCount { card, mode, max });
                return true;
            }
            if let Some(c) = &mut self.fill8.casting {
                c.at += 1;
            }
        }
        false
    }

    /// `Decision::ChooseKickCount` answered `a`: whether it was about a replicate cost.
    pub(super) fn fill8_replicate_answered(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        let (Decision::ChooseKickCount { card, .. }, Action::Amount(k)) = (d, a) else {
            return false;
        };
        let Some(c) = &mut self.fill8.casting else {
            return false;
        };
        if c.card != *card || c.at == c.replicates.len() {
            return false;
        }
        c.replicates[c.at].times = k;
        c.at += 1;
        let (card, mode, now) = (c.card, c.mode, c.now);
        if self.fill8_ask_next(p) {
            return true;
        }
        if now {
            self.cast_now(p, card, mode);
        } else {
            self.cast(p, card, mode);
        }
        true
    }

    /// `cost` with the replicate costs chosen for `card`, which is being cast.
    pub(super) fn fill8_with_replicate(&self, card: ObjId, cost: ManaCost) -> ManaCost {
        let mut cost = cost;
        let zcc = self.obj(card).zcc;
        if let Some(c) = &self.fill8.casting {
            if c.card == card && (zcc == c.zcc || zcc == c.zcc + 1) {
                for r in &c.replicates {
                    for _ in 0..r.times {
                        cost = add_costs(&cost, &r.cost);
                    }
                }
            }
        }
        cost
    }

    /// `item` was cast: "When you cast this spell, if a replicate cost was paid for it" (CR 702.56a),
    /// one trigger for each instance paid for. An instance something gave is lost with it.
    pub(super) fn fill8_spell_cast(&mut self, item: &StackItem) {
        if self.fill8.casting.as_ref().is_none_or(|c| c.card != item.source) {
            return;
        }
        let Some(c) = self.fill8.casting.take() else {
            return;
        };
        let (p, card, turn) = (item.controller, item.source, self.turn);
        let zcc = self.obj(card).zcc;
        self.fill8.paid.retain(|e| e.4 == turn);
        let mut triggers = Vec::new();
        for (k, r) in c.replicates.iter().enumerate() {
            let has = r.from.is_none_or(|(x, z)| {
                let o = self.obj(x);
                o.zone == Zone::Battlefield && o.zcc == z && o.controller == p && !self.lost_abilities(x)
            });
            if r.times > 0 && has {
                let k = k as u8;
                self.fill8.paid.push((card, zcc, k, r.times, turn));
                triggers.push(Effect::LaneW4cFill8(W4cFill8Effect::ReplicateCopies(k)));
            }
        }
        if triggers.is_empty() {
            return;
        }
        if self.types_of(card).is_permanent() {
            // As it was cast, for the copies (an instant's or sorcery's is kept anyway).
            self.cast_snapshots.push(item.clone());
        }
        self.w4cp2_give_spell_cast_triggers(p, card, triggers);
    }

    // ---- blocking ----

    /// "Creatures can't block this turn." (Aragorn, King of Gondor)
    pub(super) fn fill8_no_blocks(&self) -> bool {
        self.fill8.no_blocks_turn == self.turn
    }

    // ---- X ----

    /// `id` is leaving the battlefield.
    pub(super) fn fill8_leaving(&mut self, id: ObjId) {
        let (x, zcc) = (self.obj(id).x, self.obj(id).zcc);
        if x > 0 && self.def_of(id).mana_ext.w4c_fill8.remembers_x {
            self.fill8.left_x.push((id, zcc, x));
        }
    }

    /// `c` was declared an attacker, and its "whenever this attacks" triggers are those since `before`: one
    /// with [`W4cFill8Effect::WhenYouDo`] is about the player it attacks, whatever becomes of either
    /// (CR 508.5). Two players: `about` stays None, it's the opponent.
    pub(super) fn fill8_attacks(&mut self, before: usize, c: ObjId) {
        if self.n_players() == 2 {
            return;
        }
        let q = self.defending_player(c);
        for i in before..self.triggered.len() {
            let effects = &self.ability_of(&self.triggered[i]).effects;
            let asks = |e: &Effect| matches!(e, Effect::LaneW4cFill8(W4cFill8Effect::WhenYouDo(_)));
            if effects.iter().any(asks) {
                self.triggered[i].about = Some(q);
            }
        }
    }

    /// The X of `item`'s source as it entered.
    fn fill8_entered_x(&self, item: &StackItem) -> u8 {
        let o = self.obj(item.source);
        if o.zone == Zone::Battlefield && self.still_same_source(item) {
            return o.x;
        }
        // A trigger put on the stack after its source had left has the next count.
        let zcc = item.source_zcc.unwrap_or(o.zcc);
        self.fill8
            .left_x
            .iter()
            .rev()
            .find(|e| e.0 == item.source && (e.1 == zcc || e.1 + 1 == zcc))
            .map_or(0, |e| e.2)
    }

    // ---- effects ----

    pub(super) fn fill8_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFill8Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cFill8Effect::ReplicateCopies(k) => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let n = self
                    .fill8
                    .paid
                    .iter()
                    .rev()
                    .find(|e| (e.0, e.1, e.2) == (src, zcc, k))
                    .map_or(0, |e| e.3);
                let copy = W3cCEffect::CopySpell {
                    of: crate::effect::W3cSpell::This,
                    n: crate::effect::W3cTimes::N(n),
                    rider: None,
                    gains: None,
                };
                self.run_effect(item, legal, Effect::LaneW3cC(copy));
            }
            W4cFill8Effect::IfMonarchNoBlocks => {
                if self.monarch.is_some_and(|(q, _)| q == p) {
                    self.fill8.on = true;
                    self.fill8.no_blocks_turn = self.turn;
                }
            }
            W4cFill8Effect::CreateTokensEnteredX { def } => {
                for _ in 0..self.fill8_entered_x(item) {
                    self.create_token(p, def);
                }
            }
            W4cFill8Effect::WhenYouDo(n) => {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    source_zcc: item.source_zcc,
                    about: item.about, // the player it attacked (`Game::fill8_attacks`)
                    ..Game::casting(src, p)
                });
            }
            W4cFill8Effect::CounterThenFight { slot } => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                self.add_counters(src, 1);
                // CR 701.14b: neither fights if one is no longer a creature on the battlefield.
                let them = Game::slot_object(item, legal, slot);
                let fights = |x: ObjId| self.obj(x).zone == Zone::Battlefield && self.types_of(x).creature;
                if them.is_some_and(fights) && fights(src) {
                    self.run_effect(item, legal, Effect::Fight(slot));
                }
            }
        }
    }
}
