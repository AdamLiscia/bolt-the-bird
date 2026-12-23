//! Cards push 4, core lane gaps7: "a player chooses one or more targets" and changing them by a reveal
//! (Psychic Battle), permanents that enter the way another is (Archelos, Lagoon Mystic), and "any time
//! you could activate a mana ability, you may pay 1 life" (Channel, from Yavimaya Bloomsage).
//! Scripts in bolt-cards/src/scripts/w4_c_gaps7.rs, tests in bolt-cards/tests/w4_c_gaps7.rs.
//!
//! Every hook in the rest of the engine sits behind a gate of [`W4cGaps7State`], set only when a card
//! using it is added to the game (or Channel resolves), so any other game runs exactly as before.
//!
//! # Rules
//! - Copying a spell doesn't choose targets, choosing new ones for the copy does (CR 707.10c), as does
//!   changing the targets of a spell or ability (CR 115.7). Targets picked at random or by the effect
//!   that makes a copy are chosen by nobody.
//! - "Enters tapped" and "enters untapped" are replacement effects; with one of each, the entering
//!   permanent's controller chooses the order, so which it is (CR 616.1). A permanent an effect puts
//!   onto the battlefield tapped has no such replacement effect: "enters untapped" wins (ruling on
//!   Archelos). Neither applies to what enters together with Archelos.
//! - Channel's payment is a special thing done whenever a mana ability could be activated, also while
//!   paying a cost (CR 605.3a): `Action::TapForMana(the Channel, 5)` whenever its player has priority,
//!   and while paying, for what their mana can't (as the engine pays K'rrik's {B}: mana first).

use super::*;

/// This lane's fields on a definition (`LpPbExt::w4c_gaps7`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cGaps7Ext {
    /// "As long as this is tapped, other permanents enter tapped. As long as this is untapped, other
    /// permanents enter untapped."
    pub others_enter_as_this_is: bool,
}

/// This lane's triggers (`When::W4cGaps7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps7When {
    /// "Whenever a player chooses one or more targets": the amount names the entry in
    /// [`W4cGaps7State::chosen`].
    PlayerChoosesTargets,
}

/// This lane's effects (`Effect::LaneW4cGaps7`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps7Effect {
    /// "Each player reveals the top card of their library. The player who reveals the card with the
    /// greatest mana value may change the target or targets."
    RevealToChangeTargets,
    /// "Until end of turn, any time you could activate a mana ability, you may pay 1 life. If you do,
    /// add {C}."
    LifeForMana,
    /// "Then if that creature [slot] has power N or greater, this creature becomes prepared."
    PreparedIfPower { slot: u8, at_least: i32 },
}

/// What `LpPbWhy::W4cGaps7Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps7Ask {
    /// `Yes`: `source` enters untapped; `No`: it enters tapped.
    EntersUntapped,
}

/// A spell or ability a player chose targets for.
#[derive(Clone, Debug)]
pub struct W4cGaps7Chosen {
    pub id: u32,
    /// As it was then, with its targets as they are now.
    pub item: StackItem,
}

/// A permanent that has just entered.
#[derive(Clone, Copy, Debug)]
pub struct W4cGaps7Entering {
    pub id: ObjId,
    pub zcc: u32,
    /// A replacement effect has it enter tapped; one has it enter untapped.
    pub taps: bool,
    pub untaps: bool,
    /// Whether it enters tapped is still being asked (a shock land, Vesuva).
    pub asked: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cGaps7State {
    /// A Psychic Battle was added to the game.
    pub battle: bool,
    /// What players chose targets for, while anything is on the stack.
    pub chosen: Vec<W4cGaps7Chosen>,
    pub next_id: u32,
    /// Triggers waiting for those now being put on the stack.
    pub due: Vec<StackItem>,
    /// The entry whose targets are being changed now: one choice, however many of them change.
    pub changing: Option<u32>,
    /// Psychic Battle is changing them: "Changing targets this way doesn't trigger abilities of
    /// permanents named Psychic Battle."
    pub by_battle: bool,
    /// Library cards revealed to everyone: (card, its zone-change count). Forgotten at a shuffle.
    pub revealed: Vec<(ObjId, u32)>,
    /// An Archelos was added to the game.
    pub archelos: bool,
    pub entering: Vec<W4cGaps7Entering>,
    /// An effect puts this permanent onto the battlefield tapped.
    pub put_tapped: Option<ObjId>,
    /// Permanents whose controller chooses whether they enter tapped.
    pub choices: Vec<(ObjId, u32)>,
    /// Who gets priority after that.
    pub then: PlayerId,
    /// Channels that resolved: (player, the spell, turn).
    pub channels: Vec<(PlayerId, ObjId, u32)>,
}

const COLORLESS: ManaSource = ManaSource {
    colors: [false; 5],
    colorless: true,
};

impl Game {
    pub(super) fn w4g7_note_def(&mut self, def: usize) {
        const WHEN: When = When::W4cGaps7(W4cGaps7When::PlayerChoosesTargets);
        let d = &self.defs[def];
        self.w4g7.battle |= d.triggers.iter().any(|t| t.when == WHEN);
        self.w4g7.archelos |= d.lp_pb.w4c_gaps7.others_enter_as_this_is;
    }

    /// State-based actions, triggers and priority are next.
    pub(super) fn w4g7_before_priority(&mut self) {
        self.w4g7_settle();
        self.w4g7.changing = None;
        self.w4g7.by_battle = false;
        if self.items.is_empty() && self.triggered.is_empty() && self.w4g7.due.is_empty() {
            self.w4g7.chosen.clear();
        }
    }

    // ---- Psychic Battle ----

    /// Which entry of `items` the one named `id` is, if it's still there.
    fn w4g7_entry(&self, id: u32) -> Option<usize> {
        let same = |a: &StackItem, b: &StackItem| (a.source, a.kind, a.mode) == (b.source, b.kind, b.mode);
        let all = &self.w4g7.chosen;
        let me = &all.iter().find(|e| e.id == id)?.item;
        let like_me: Vec<usize> = (0..self.items.len())
            .filter(|&i| same(&self.items[i], me))
            .collect();
        // Several activations of one ability: told apart by their targets, then by their order.
        let exact: Vec<usize> = like_me
            .iter()
            .copied()
            .filter(|&i| self.items[i].targets == me.targets)
            .collect();
        let from = if exact.is_empty() { like_me } else { exact };
        let below = all
            .iter()
            .filter(|e| e.id < id && same(&e.item, me) && e.item.targets == me.targets)
            .count();
        from.get(below).or(from.last()).copied()
    }

    fn w4g7_note_chosen(&mut self, item: &StackItem) -> u32 {
        self.w4g7.next_id += 1;
        let id = self.w4g7.next_id;
        let item = item.clone();
        self.w4g7.chosen.push(W4cGaps7Chosen { id, item });
        id
    }

    /// Each Psychic Battle triggers for entry `id`.
    fn w4g7_battles(&mut self, id: u32) {
        const WHEN: When = When::W4cGaps7(W4cGaps7When::PlayerChoosesTargets);
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) {
                continue;
            }
            let triggers = &self.def_of(x).triggers;
            let mine: Vec<usize> = (0..triggers.len())
                .filter(|&n| triggers[n].when == WHEN)
                .collect();
            let p = self.obj(x).controller;
            for n in mine {
                self.w4g7.due.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount: id as i32,
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// `item`, going on the stack, had its targets chosen by a player.
    pub(super) fn w4g7_targets_chosen(&mut self, item: &StackItem) {
        let n = item.targets.len();
        // "That creature" in a trigger's slot isn't a target.
        let filters = &self.ability_of(item).targets;
        if !filters.iter().take(n).any(|f| !f.triggering) {
            return;
        }
        let id = self.w4g7_note_chosen(item);
        self.w4g7_battles(id);
    }

    /// A player has just given `items[i]` a new target.
    pub(super) fn w4g7_target_changed(&mut self, i: usize) {
        let known = self
            .w4g7
            .changing
            .or_else(|| {
                let ids: Vec<u32> = self.w4g7.chosen.iter().map(|e| e.id).collect();
                ids.into_iter()
                    .find(|&id| self.w4g7_entry_before(id, i) == Some(i))
            })
            .filter(|&id| self.w4g7.chosen.iter().any(|e| e.id == id));
        let id = known.unwrap_or_else(|| {
            let item = self.items[i].clone();
            self.w4g7_note_chosen(&item)
        });
        let targets = self.items[i].targets.clone();
        if let Some(e) = self.w4g7.chosen.iter_mut().find(|e| e.id == id) {
            e.item.targets = targets;
        }
        if !self.w4g7.by_battle && self.w4g7.changing != Some(id) {
            self.w4g7_battles(id);
        }
        self.w4g7.changing = Some(id);
    }

    /// `w4g7_entry` for an entry whose targets may just have changed at `i`: that one no longer has
    /// the targets it was noted with, so an exact match elsewhere is a different entry's.
    fn w4g7_entry_before(&self, id: u32, i: usize) -> Option<usize> {
        let me = &self.w4g7.chosen.iter().find(|e| e.id == id)?.item;
        let it = &self.items[i];
        let elsewhere = self.w4g7_entry(id).filter(|&n| n != i);
        let exact = elsewhere.is_some_and(|n| self.items[n].targets == me.targets);
        let alike = (it.source, it.kind, it.mode) == (me.source, me.kind, me.mode);
        (alike && !exact).then_some(i)
    }

    /// The triggers that waited, once every other one is on the stack. True if there were any.
    pub(super) fn w4g7_release_due(&mut self) -> bool {
        let due = std::mem::take(&mut self.w4g7.due);
        let any = !due.is_empty();
        self.triggered.extend(due);
        any
    }

    /// The mana value of a card in a library: both halves of a split card or Room (CR 709.4, 709.5).
    fn w4g7_library_mv(&self, c: ObjId) -> u32 {
        let d = self.def_of(c);
        let right = d.omen.as_ref().filter(|_| d.zones.room);
        d.cost.mana_value() + right.map_or(0, |o| o.cost.mana_value())
    }

    fn w4g7_reveal_to_change(&mut self, item: &StackItem) {
        let mut shown: Vec<(PlayerId, u32)> = Vec::new();
        for q in self.apnap().collect::<Vec<_>>() {
            if let Some(&c) = self.players[q].library.last() {
                shown.push((q, self.w4g7_library_mv(c)));
                let e = (c, self.obj(c).zcc);
                self.w4g7.revealed.retain(|x| x.0 != c);
                self.w4g7.revealed.push(e);
            }
        }
        let greatest = shown.iter().map(|e| e.1).max();
        let mut first = shown.iter().filter(|e| Some(e.1) == greatest);
        let (Some(&(q, _)), None) = (first.next(), first.next()) else {
            return; // tied, or nobody has a card
        };
        let id = item.amount as u32;
        if let Some(i) = self.w4g7_entry(id) {
            self.w4g7.changing = Some(id);
            self.w4g7.by_battle = true;
            self.ask_new_target(q, i, 0);
        }
    }

    /// Whether the entry Psychic Battle changes is an ability: it can target its own source, which a
    /// spell on the stack can't (CR 115.5).
    pub(super) fn w4g7_own_source(&self, item: &StackItem) -> bool {
        self.w4g7.by_battle && !matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
    }

    /// The library cards everyone knows (`Game::determinize` leaves them as they are).
    pub fn w4g7_revealed(&self) -> Vec<ObjId> {
        let there = |&&(c, zcc): &&(ObjId, u32)| (self.obj(c).zone, self.obj(c).zcc) == (Zone::Library, zcc);
        self.w4g7.revealed.iter().filter(there).map(|e| e.0).collect()
    }

    /// `p`'s library was shuffled.
    pub(super) fn w4g7_shuffled(&mut self, p: PlayerId) {
        let objects = &self.objects;
        self.w4g7.revealed.retain(|e| objects[e.0 .0 as usize].owner != p);
    }

    // ---- Archelos ----

    /// `id` is about to enter: if an effect puts it there tapped, that's no replacement effect.
    pub(super) fn w4g7_enters(&mut self, id: ObjId) {
        let list = &mut self.grpd.enter_tapped;
        self.w4g7.put_tapped = list.contains(&id).then_some(id);
        list.retain(|&x| x != id);
    }

    /// `id` has entered, tapped only if a replacement effect says so; `untaps`: another says untapped.
    pub(super) fn w4g7_entered(&mut self, id: ObjId, untaps: bool) {
        let put = self.w4g7.put_tapped.take() == Some(id);
        let zcc = self.obj(id).zcc;
        let taps = self.obj(id).tapped;
        let asked = self.obj(id).shock_pending || self.obj(id).land_copy_pending;
        let mut e = W4cGaps7Entering {
            id,
            zcc,
            taps,
            untaps,
            asked,
        };
        for &a in &self.battlefield {
            let o = self.obj(a);
            let together = self.w4g7.entering.iter().any(|x| (x.id, x.zcc) == (a, o.zcc));
            if a != id
                && !together
                && self.def_of(a).lp_pb.w4c_gaps7.others_enter_as_this_is
                && !self.lost_abilities(a)
            {
                e.taps |= o.tapped;
                e.untaps |= !o.tapped;
            }
        }
        self.obj_mut(id).tapped = e.taps || (put && !e.untaps);
        self.w4g7.entering.push(e);
    }

    /// What entered is there now: whatever put it onto the battlefield tapped has done so. What enters
    /// from now on enters later.
    pub(super) fn w4g7_settle(&mut self) {
        for e in std::mem::take(&mut self.w4g7.entering) {
            let o = self.obj_mut(e.id);
            if o.zone != Zone::Battlefield || o.zcc != e.zcc {
                continue;
            }
            if o.shock_pending || o.land_copy_pending {
                self.w4g7.entering.push(e);
                continue;
            }
            let taps = e.taps || (e.asked && o.tapped);
            match (taps, e.untaps) {
                (true, true) => self.w4g7.choices.push((e.id, e.zcc)),
                (true, false) => o.tapped = true,
                (false, true) => o.tapped = false,
                (false, false) => {}
            }
        }
    }

    /// Asks the controller of the next permanent that enters both ways. True if it asked.
    pub(super) fn w4g7_ask_entering(&mut self, then: PlayerId) -> bool {
        while !self.w4g7.choices.is_empty() {
            let (source, zcc) = self.w4g7.choices.remove(0);
            let o = self.obj(source);
            if o.zone != Zone::Battlefield || o.zcc != zcc {
                continue;
            }
            let player = o.controller;
            self.w4g7.then = then;
            let why = LpPbWhy::W4cGaps7Pick(W4cGaps7Ask::EntersUntapped);
            self.ask(player, Decision::LpPbAsk { source, player, why });
            if self.decision.is_some() {
                return true;
            }
        }
        false
    }

    /// `LpPbWhy::W4cGaps7Pick`'s answer.
    pub(super) fn w4g7_answer(&mut self, source: ObjId, a: Action) {
        self.obj_mut(source).tapped = a != Action::Yes;
        self.give_priority(self.w4g7.then);
    }

    // ---- Channel ----

    /// The Channel that lets `p` pay life for mana now.
    fn w4g7_channel(&self, p: PlayerId) -> Option<ObjId> {
        let mine = |e: &&(PlayerId, ObjId, u32)| e.0 == p && e.2 == self.turn;
        self.w4g7.channels.iter().find(mine).map(|e| e.1)
    }

    pub(super) fn w4g7_channel_move(&self, p: PlayerId) -> Option<Action> {
        let c = self.w4g7_channel(p)?;
        (self.players[p].life > 0 && !self.life_locked(p)).then_some(Action::TapForMana(c, 5))
    }

    /// `Action::TapForMana(id, _)`, if `id` is that Channel. True if so.
    pub(super) fn w4g7_channel_taken(&mut self, p: PlayerId, id: ObjId) -> bool {
        if self.w4g7_channel(p) != Some(id) {
            return false;
        }
        self.pay_life(p, 1);
        self.players[p].pool.push(COLORLESS);
        self.pending = Pending::Priority(p);
        self.give_priority(p); // state-based actions first (CR 117.5)
        true
    }

    /// The least life that pays for `cost` with `p`'s mana, 0 if the mana is enough; `None` if no
    /// amount does, or there's no Channel.
    fn w4g7_channel_life(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Option<u32> {
        self.w4g7_channel(p)?;
        let mut g = self.clone();
        g.w4g7.channels.clear();
        if g.can_pay_for(p, cost, exclude, spell) {
            return Some(0);
        }
        if self.life_locked(p) {
            return None;
        }
        let most = (self.players[p].life.max(0) as u32).min(cost.mana_value());
        let floating = g.players[p].pool.len();
        g.players[p]
            .pool
            .extend(std::iter::repeat_n(COLORLESS, most as usize));
        if !g.can_pay_for(p, cost, exclude, spell) {
            return None;
        }
        g.players[p].pool.truncate(floating);
        (1..=most).find(|_| {
            g.players[p].pool.push(COLORLESS);
            g.can_pay_for(p, cost, exclude, spell)
        })
    }

    pub(super) fn w4g7_channel_can_pay(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> bool {
        self.w4g7_channel_life(p, cost, exclude, spell).is_some()
    }

    /// `cost` is about to be paid: life first for what `p`'s mana can't pay, 1 at a time.
    pub(super) fn w4g7_channel_pay(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) {
        for _ in 0..self.w4g7_channel_life(p, cost, exclude, spell).unwrap_or(0) {
            self.pay_life(p, 1);
            self.players[p].pool.push(COLORLESS);
        }
    }

    /// How much larger X can be for it.
    pub(super) fn w4g7_channel_x(&self, p: PlayerId) -> usize {
        self.w4g7_channel_move(p)
            .map_or(0, |_| self.players[p].life.max(0) as usize)
    }

    // ---- effects ----

    pub(super) fn w4g7_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps7Effect) {
        match e {
            W4cGaps7Effect::RevealToChangeTargets => self.w4g7_reveal_to_change(item),
            W4cGaps7Effect::LifeForMana => {
                let (p, turn) = (item.controller, self.turn);
                self.w4g7.channels.retain(|e| e.2 == turn && e.0 != p);
                self.w4g7.channels.push((p, item.source, turn));
            }
            W4cGaps7Effect::PreparedIfPower { slot, at_least } => {
                let strong = Game::slot_object(item, legal, slot).is_some_and(|c| self.power(c) >= at_least);
                if strong && self.still_same_source(item) {
                    self.become_prepared(item.source);
                }
            }
        }
    }
}
