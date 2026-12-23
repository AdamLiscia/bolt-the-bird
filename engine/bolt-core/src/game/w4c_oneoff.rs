//! Cards push 4, core lane oneoff: pieces a handful of cards need and nothing else has. Scripts in
//! bolt-cards/src/scripts/w4_c_oneoff.rs, tests in bolt-core/tests/w4c_oneoff.rs and
//! bolt-cards/tests/w4_c_oneoff.rs.
//!
//! - [`W4cOneoffCond`]: intervening "if"s.
//! - [`W4cOneoffWhen`]: trigger events.
//! - [`W4cOneoffActivated`]: "Activate no more than N times each turn."
//! - [`W4cOneoffEffect`]: effects.
//!
//! **Strict Proctor** ([`W4cOneoffWhen::EnteringCausesTrigger`]). When a permanent entering makes
//! abilities trigger, each waiting trigger is marked with the Proctors on the battlefield at that
//! moment (`Game::w4c_oneoff_entered`). As a marked trigger goes on the stack the mark comes off
//! and each of those Proctors triggers, about that stack entry (`Game::w4c_oneoff_pushed`). Those
//! triggers go on the stack after every trigger that was waiting (CR 603.3b), so they resolve first.
//! A Saga's chapter abilities are caused by its lore counter, not by its entering (CR 714.2b).
//!
//! Every hook returns at once unless a card with one of these pieces is in the game
//! ([`W4cOneoffState::on`], [`W4cOneoffState::proctor`]).

use super::*;

/// An intervening "if" clause (`Condition::W4cOneoffIf`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoffCond {
    /// "If you control N or more creatures named [name]" (Biovisionary).
    CreaturesNamedAtLeast(&'static str, u8),
    /// "If N or more cards are in your graveyard" (Sidequest: Card Collection).
    GraveyardCardsAtLeast(u8),
}

/// What a triggered ability waits for (`When::W4cOneoff`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoffWhen {
    /// "Whenever a land you control enters tapped" (Tiller Engine): the land is `extra` and its
    /// zone-change count `amount`, for [`W4cOneoffEffect::UntapEntered`].
    LandYouControlEntersTapped,
    /// "Whenever an opponent attacks, if they attacked you and/or a planeswalker you control"
    /// (Ever-Watching Threshold): once for each time attackers are declared.
    OpponentAttackedYouOrYourPlaneswalker,
    /// "Whenever enchanted player draws a card" (Curse of Fool's Wisdom), about that player.
    EnchantedPlayerDraws,
    /// "Whenever a permanent entering causes a triggered ability to trigger" (Strict Proctor), with
    /// [`W4cOneoffEffect::CounterTriggerUnlessPaysTwo`].
    EnteringCausesTrigger,
}

/// An activated ability's limits (`Activated::w4c_oneoff`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cOneoffActivated {
    /// "Activate no more than N times each turn" (CR 602.5b); 0: no limit.
    pub max_per_turn: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoffEffect {
    /// "Untap that land", for [`W4cOneoffWhen::LandYouControlEntersTapped`].
    UntapEntered,
    /// "Target player shuffles their graveyard into their library": the player in this slot.
    SlotShufflesGraveyard(u8),
    /// "Return to your hand all cards in your graveyard that were put there from the battlefield
    /// this turn."
    ReturnFromBattlefieldThisTurnToHand,
    /// "You and target opponent each reveal the top card of your library. You each lose life equal
    /// to the mana value of the card revealed by the other player. You each put the card you
    /// revealed into your hand."
    RevealTopsWithSlot(u8),
    /// "Draw a card if your life total is greater than or equal to the last noted life total."
    DrawIfLifeAtLeastNoted,
    /// "Note your life total."
    NoteLife,
    /// "Sacrifice an artifact or creature": the controller's choice.
    SacrificeArtifactOrCreature,
    /// Attaches every target Equipment to the source, whoever controls them (CR 301.5b).
    AttachTargetsToSource,
    /// "Redistribute any number of players' life totals": the controller picks whose total each
    /// player gets ([`W4cOneoffAsk::LifeTotalFor`]).
    RedistributeLife,
    /// "That player loses N life and you gain N life": the player the trigger is about.
    AboutLosesYouGain(u8),
    /// Strict Proctor: "counter that ability unless its controller pays {2}."
    CounterTriggerUnlessPaysTwo,
}

/// The questions this lane asks (`LpPbWhy::W4cOneoffPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoffAsk {
    /// Reverse the Sands, asked of its controller: `ChoosePlayer(q)` gives `receiver` the life
    /// total `q` had as the spell began to resolve.
    LifeTotalFor { receiver: PlayerId },
}

/// A Strict Proctor that saw a permanent enter: (it, its zone-change count, who controlled it,
/// which of its triggers).
type Proctor = (ObjId, u32, PlayerId, usize);

/// A trigger Strict Proctor triggered about, as it went on the stack.
#[derive(Clone, Debug)]
struct Watched {
    id: i32,
    at: usize,
    item: StackItem,
}

/// Reverse the Sands as it resolves.
#[derive(Clone, Debug)]
struct Sands {
    controller: PlayerId,
    source: ObjId,
    /// Players still to be given a total, the next one first.
    receivers: Vec<PlayerId>,
    /// Totals not given out yet: (whose it was, the total).
    left: Vec<(PlayerId, i32)>,
    given: Vec<(PlayerId, i32)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cOneoffState {
    /// A card with one of this lane's hooked pieces has been in the game.
    pub on: bool,
    /// A Strict Proctor has been in the game.
    pub proctor: bool,
    /// Noted life totals: (permanent, its zone-change count, the total).
    noted: Vec<(ObjId, u32, i32)>,
    /// Activations of limited abilities: (source, zone-change count, ability, turn, how many).
    activations: Vec<(ObjId, u32, usize, u32, u8)>,
    sands: Option<Sands>,
    /// The Proctors each marked trigger was seen by; a mark is an index into this.
    events: Vec<Vec<Proctor>>,
    /// The marked trigger being put on the stack: its event, source, kind and controller.
    in_flight: Option<(usize, ObjId, StackKind, PlayerId)>,
    watched: Vec<Watched>,
    next_watched: i32,
    /// Strict Proctor triggers waiting for the other triggers to be on the stack (CR 603.3b).
    queue: Vec<StackItem>,
    /// The `Watched::id` whose controller is being asked to pay {2}.
    paying: Option<i32>,
}

/// The first byte of a mark in a waiting trigger's `division`, which is otherwise empty until it
/// has gone on the stack.
const MARK: u8 = 0xC4;

const TWO: ManaCost = ManaCost {
    generic: 2,
    colored: [0; 5],
    hybrid: [0; 10],
    x: 0,
    twobrid: [0; 5],
    colorless: 0,
};

fn mark_of(t: &StackItem) -> Option<usize> {
    match t.division[..] {
        [MARK, hi, lo] => Some(hi as usize * 256 + lo as usize),
        _ => None,
    }
}

impl Game {
    pub(super) fn w4c_oneoff_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut on, mut proctor) = (false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            on |= f.activated.iter().any(|a| a.w4c_oneoff.max_per_turn > 0);
            for t in &f.triggers {
                on |= matches!(t.when, When::W4cOneoff(_))
                    || t.ability
                        .effects
                        .contains(&Effect::LaneW4cOneoff(W4cOneoffEffect::NoteLife));
                proctor |= t.when == When::W4cOneoff(W4cOneoffWhen::EnteringCausesTrigger);
            }
        }
        self.w4c_oneoff.on |= on;
        self.w4c_oneoff.proctor |= proctor;
    }

    pub(super) fn w4c_oneoff_condition(&self, c: W4cOneoffCond, p: PlayerId) -> bool {
        match c {
            W4cOneoffCond::CreaturesNamedAtLeast(name, n) => {
                self.creatures(p).filter(|&x| self.def_of(x).name == name).count() >= n as usize
            }
            W4cOneoffCond::GraveyardCardsAtLeast(n) => self.players[p].graveyard.len() >= n as usize,
        }
    }

    // ---- hooks -------------------------------------------------------------------------------

    /// `id` just entered; its triggers are `triggered[before..]` (end of `zone_triggers`).
    pub(super) fn w4c_oneoff_entered(&mut self, before: usize, id: ObjId) {
        if !self.w4c_oneoff.on {
            return;
        }
        // "As this enchantment enters, note your life total" (Sigarda's Splendor).
        let notes = self.def_of(id).triggers.iter().any(|t| {
            t.ability
                .effects
                .contains(&Effect::LaneW4cOneoff(W4cOneoffEffect::NoteLife))
        });
        if notes && !self.lost_abilities(id) {
            self.w4c_oneoff_note_life(id, self.obj(id).controller);
        }
        self.w4c_oneoff_mark(before, |g, t| {
            !matches!(t.kind, StackKind::Trigger(n)
                if matches!(g.def_of(t.source).triggers.get(n).map(|tr| tr.when), Some(When::Chapter(_))))
        });
    }

    /// Triggers caused by an entering that fire outside `zone_triggers` ("enters tapped", "if you
    /// cast it", offspring, a clone's copied "when this enters", Twilight Diviner returned with others),
    /// as triggers are about to go on the stack.
    pub(super) fn w4c_oneoff_mark_waiting(&mut self) {
        if !self.w4c_oneoff.proctor {
            return;
        }
        self.w4c_oneoff_mark(0, |g, t| match t.kind {
            StackKind::Offspring => true,
            StackKind::Trigger(n) => match g.def_of(t.source).triggers.get(n).map(|tr| tr.when) {
                // Pushed once the copy is chosen, after `zone_triggers`. Any other permanent's was
                // seen there, by the Proctors of that moment.
                Some(When::Enters | When::MpPbEnters) => {
                    let o = g.obj(t.source);
                    o.copy_exceptions || o.w3cc.mine
                }
                when => matches!(
                    when,
                    Some(
                        When::PermanentYouControlEntersTapped
                            | When::EntersUntapped
                            | When::CastCreatureYouControlEnters
                            | When::CastAuraYouControlEnters
                            | When::OtherCreaturesYouControlEnterFromGraveyardOnceEachTurn
                            | When::W4cOneoff(W4cOneoffWhen::LandYouControlEntersTapped)
                    )
                ),
            },
            _ => false,
        });
    }

    /// Marks the unmarked triggers from `before` on that `caused` picks with the Proctors on the
    /// battlefield now.
    fn w4c_oneoff_mark(&mut self, before: usize, caused: impl Fn(&Game, &StackItem) -> bool) {
        if !self.w4c_oneoff.proctor {
            return;
        }
        let picked: Vec<usize> = (before..self.triggered.len())
            .filter(|&i| {
                let t = &self.triggered[i];
                t.division.is_empty() && t.mode.is_none() && caused(self, t)
            })
            .collect();
        if picked.is_empty() {
            return;
        }
        let mut seen: Vec<Proctor> = Vec::new();
        for &x in &self.battlefield {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W4cOneoff(W4cOneoffWhen::EnteringCausesTrigger) && !self.lost_abilities(x)
                {
                    seen.push((x, self.obj(x).zcc, self.obj(x).controller, n));
                }
            }
        }
        if seen.is_empty() {
            return;
        }
        let marks_left = self.w4c_oneoff.in_flight.is_some()
            || self
                .triggered
                .iter()
                .chain(self.mode_pending.as_ref().map(|m| &m.0))
                .any(|t| mark_of(t).is_some());
        if !marks_left {
            self.w4c_oneoff.events.clear();
        }
        let e = self.w4c_oneoff.events.len();
        assert!(e < 65536, "too many waiting triggers");
        self.w4c_oneoff.events.push(seen);
        for i in picked {
            self.triggered[i].division = vec![MARK, (e / 256) as u8, (e % 256) as u8];
        }
    }

    /// The first waiting trigger is about to go on the stack: its mark comes off. A modal one keeps
    /// it until its mode has been chosen.
    pub(super) fn w4c_oneoff_unmark_next(&mut self) {
        if !self.w4c_oneoff.proctor {
            return;
        }
        self.w4c_oneoff.in_flight = None;
        let Some((e, t)) = self.triggered.first().and_then(|t| Some((mark_of(t)?, t))) else {
            return;
        };
        if t.mode.is_none() && !self.ability_of(t).modes.is_empty() {
            return;
        }
        self.w4c_oneoff.in_flight = Some((e, t.source, t.kind, t.controller));
        self.triggered[0].division.clear();
    }

    /// An entry just went on the stack: if it's the marked trigger, the Proctors trigger.
    pub(super) fn w4c_oneoff_pushed(&mut self) {
        let Some((e, source, kind, controller)) = self.w4c_oneoff.in_flight else {
            return;
        };
        let at = self.items.len() - 1;
        let item = self.items[at].clone();
        if (item.source, item.kind, item.controller) != (source, kind, controller) {
            return;
        }
        self.w4c_oneoff.in_flight = None;
        if at == 0 {
            self.w4c_oneoff.watched.clear(); // nothing older is on the stack
        }
        let id = self.w4c_oneoff.next_watched;
        self.w4c_oneoff.next_watched += 1;
        self.w4c_oneoff.watched.push(Watched { id, at, item });
        for (x, zcc, p, n) in self.w4c_oneoff.events[e].clone() {
            self.w4c_oneoff.queue.push(StackItem {
                kind: StackKind::Trigger(n),
                amount: id,
                source_zcc: Some(zcc),
                ..Game::casting(x, p)
            });
        }
    }

    /// Every waiting trigger is on the stack: Strict Proctor's go on next. False if there are none.
    pub(super) fn w4c_oneoff_put_queued(&mut self) -> bool {
        if self.w4c_oneoff.queue.is_empty() {
            return false;
        }
        self.triggered = std::mem::take(&mut self.w4c_oneoff.queue);
        true
    }

    /// `id` entered (it's from `entered_pending`) and that object is still on the battlefield.
    pub(super) fn w4c_oneoff_entered_tapped(&mut self, id: ObjId, zcc: u32) {
        let o = self.obj(id);
        if !self.w4c_oneoff.on || o.zone != Zone::Battlefield || o.zcc != zcc || !o.tapped {
            return;
        }
        if self.types_of(id).land {
            let before = self.triggered.len();
            self.fire(
                self.obj(id).controller,
                When::W4cOneoff(W4cOneoffWhen::LandYouControlEntersTapped),
                None,
            );
            for t in &mut self.triggered[before..] {
                (t.extra, t.amount) = (Some(id), zcc as i32);
            }
        }
    }

    /// Attackers were declared (CR 508.1).
    pub(super) fn w4c_oneoff_attacks_declared(&mut self) {
        if !self.w4c_oneoff.on {
            return;
        }
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let attacked: Vec<PlayerId> = c
            .attackers
            .iter()
            .filter_map(|&a| match c.at_planeswalker.iter().find(|w| w.0 == a) {
                // A battle is neither a player nor a planeswalker (CR 508.1b).
                Some(&(_, w)) => self.types_of(w).planeswalker.then(|| self.obj(w).controller),
                None => Some(self.defending_player(a)),
            })
            .collect();
        for q in self.opponents(self.active) {
            if attacked.contains(&q) {
                self.fire(
                    q,
                    When::W4cOneoff(W4cOneoffWhen::OpponentAttackedYouOrYourPlaneswalker),
                    None,
                );
            }
        }
    }

    /// `p` drew a card.
    pub(super) fn w4c_oneoff_drew(&mut self, p: PlayerId) {
        if !self.w4c_oneoff.on {
            return;
        }
        for x in self.battlefield.clone() {
            if self.obj(x).enchanted_player != Some(p) || self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[n].when == When::W4cOneoff(W4cOneoffWhen::EnchantedPlayerDraws) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        about: Some(p),
                        ..Game::casting(x, self.obj(x).controller)
                    });
                }
            }
        }
    }

    /// Whether ability `n` of `id` has been activated as often as it may be this turn.
    pub(super) fn w4c_oneoff_spent(&self, id: ObjId, n: usize) -> bool {
        if !self.w4c_oneoff.on {
            return false;
        }
        let max = self.activated_of(id, n).w4c_oneoff.max_per_turn;
        let key = (id, self.obj(id).zcc, n, self.turn);
        max > 0
            && self
                .w4c_oneoff
                .activations
                .iter()
                .any(|e| (e.0, e.1, e.2, e.3) == key && e.4 >= max)
    }

    /// Ability `n` of `id` is being activated.
    pub(super) fn w4c_oneoff_count(&mut self, id: ObjId, n: usize) {
        if !self.w4c_oneoff.on || self.activated_of(id, n).w4c_oneoff.max_per_turn == 0 {
            return;
        }
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        let v = &mut self.w4c_oneoff.activations;
        v.retain(|e| e.3 == turn);
        match v.iter_mut().find(|e| (e.0, e.1, e.2) == (id, zcc, n)) {
            Some(e) => e.4 = e.4.saturating_add(1),
            None => v.push((id, zcc, n, turn, 1)),
        }
    }

    /// The answer to Strict Proctor's {2} (`Decision::MayPay`). False: it isn't that question.
    pub(super) fn w4c_oneoff_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        if self.w4c_oneoff.paying.is_none() || !matches!(d, Decision::MayPay { .. }) {
            return false;
        }
        let id = self.w4c_oneoff.paying.take().expect("checked");
        if a == Action::Yes {
            self.pay_mana(p, &TWO, None);
        } else if let Some(at) = self.w4c_oneoff_find(id) {
            self.items.remove(at); // countered (CR 701.6a): an ability just leaves the stack
        }
        true
    }

    // ---- effects -----------------------------------------------------------------------------

    pub(super) fn w4c_oneoff_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cOneoffEffect) {
        let (p, src) = (item.controller, item.source);
        let still_here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
        match e {
            W4cOneoffEffect::UntapEntered => {
                if let Some(c) = item.extra {
                    let o = self.obj(c);
                    if o.zone == Zone::Battlefield && o.zcc as i32 == item.amount {
                        self.untap_by_effect(c);
                    }
                }
            }
            W4cOneoffEffect::SlotShufflesGraveyard(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    for c in self.players[q].graveyard.clone() {
                        self.move_to(c, Zone::Library);
                    }
                    self.shuffle_library(q); // even with an empty graveyard (CR 701.24d)
                }
            }
            W4cOneoffEffect::ReturnFromBattlefieldThisTurnToHand => {
                for c in self.players[p].graveyard.clone() {
                    let o = self.obj(c);
                    if o.graveyard_turn == self.turn && o.graveyard_from_battlefield {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W4cOneoffEffect::RevealTopsWithSlot(slot) => {
                let Some(&q) = self.players_for(item, legal, Who::TargetPlayer(slot)).first() else {
                    return;
                };
                let top = |x: PlayerId| self.players[x].library.last().copied();
                let (mine, theirs) = (top(p), top(q));
                let mana = |c: Option<ObjId>| c.map_or(0, |c| self.def_of(c).cost.mana_value() as i32);
                let losses = [(p, mana(theirs)), (q, mana(mine))];
                for (x, n) in losses {
                    if n > 0 {
                        self.lose_life(x, n);
                    }
                }
                for c in [mine, theirs].into_iter().flatten() {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Hand); // put there, not drawn
                    }
                }
            }
            W4cOneoffEffect::DrawIfLifeAtLeastNoted => {
                let life = self.players[p].life;
                let noted = self
                    .w4c_oneoff
                    .noted
                    .iter()
                    .find(|e| e.0 == src && Some(e.1) == item.source_zcc);
                if noted.is_some_and(|e| life >= e.2) {
                    self.draw(p);
                }
            }
            W4cOneoffEffect::NoteLife => {
                if still_here {
                    self.w4c_oneoff_note_life(src, p);
                }
            }
            W4cOneoffEffect::SacrificeArtifactOrCreature => {
                let cards: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| {
                        let t = self.types_of(x);
                        (t.artifact || t.creature) && !self.cant_be_sacrificed(x)
                    })
                    .collect();
                match cards[..] {
                    [] => {}
                    [only] => {
                        self.move_to(only, Zone::Graveyard);
                        self.sacrificed(only, p);
                    }
                    _ => self.ask(p, Decision::SacrificeOneOf { cards }),
                }
            }
            W4cOneoffEffect::AttachTargetsToSource => {
                if !still_here {
                    return;
                }
                let zcc = self.obj(src).zcc;
                for slot in 0..item.targets.len() {
                    let Some(x) = Game::slot_object(item, legal, slot as u8) else {
                        continue;
                    };
                    if self.lpf_can_attach(x, src, p) {
                        self.obj_mut(x).attached_to = Some((src, zcc));
                    }
                }
            }
            W4cOneoffEffect::RedistributeLife => {
                let players: Vec<PlayerId> = self.apnap().collect();
                self.w4c_oneoff.sands = Some(Sands {
                    controller: p,
                    source: src,
                    left: players.iter().map(|&q| (q, self.players[q].life)).collect(),
                    receivers: players,
                    given: Vec::new(),
                });
                self.w4c_oneoff_sands_next();
            }
            W4cOneoffEffect::AboutLosesYouGain(n) => {
                if let Some(q) = item.about {
                    self.lose_life(q, n as i32);
                    self.gain_life(p, n as i32);
                }
            }
            W4cOneoffEffect::CounterTriggerUnlessPaysTwo => {
                let Some(at) = self.w4c_oneoff_find(item.amount) else {
                    return; // it has already left the stack
                };
                let who = self.items[at].controller;
                if self.can_pay(who, &TWO, None) {
                    self.w4c_oneoff.paying = Some(item.amount);
                    self.ask(who, Decision::MayPay { cost: TWO });
                } else {
                    self.items.remove(at);
                }
            }
        }
    }

    fn w4c_oneoff_note_life(&mut self, id: ObjId, p: PlayerId) {
        let (zcc, life) = (self.obj(id).zcc, self.players[p].life);
        self.w4c_oneoff.noted.retain(|e| e.0 != id);
        self.w4c_oneoff.noted.push((id, zcc, life));
    }

    /// Where the stack entry a Proctor triggered about is now. Entries have no identity of their
    /// own: its first place is tried, then the entry that is the same but for its targets, which
    /// may have been changed.
    fn w4c_oneoff_find(&self, id: i32) -> Option<usize> {
        let w = self.w4c_oneoff.watched.iter().find(|w| w.id == id)?;
        let same = |t: &StackItem| {
            let key = |i: &StackItem| (i.source, i.source_zcc, i.controller, i.kind, i.mode);
            let about = |i: &StackItem| (i.extra, i.amount, i.about, i.x);
            key(t) == key(&w.item) && about(t) == about(&w.item)
        };
        if self.items.get(w.at).is_some_and(same) {
            return Some(w.at);
        }
        self.items.iter().position(same)
    }

    // ---- Reverse the Sands -------------------------------------------------------------------

    /// Whether `p`'s life total can become `to` (CR 119.7, 119.8).
    fn w4c_oneoff_life_can_be(&self, p: PlayerId, to: i32) -> bool {
        let now = self.players[p].life;
        if to == now {
            return true;
        }
        let no_gain = self.lppb_players_cant_gain_life()
            || self
                .opponents_permanents(p)
                .any(|x| self.def_of(x).opponents_cant_gain_life && !self.lost_abilities(x));
        !self.life_locked(p) && !(to > now && no_gain)
    }

    /// Whether every one of `receivers` can still be given one of the totals `left`.
    fn w4c_oneoff_sands_fits(&self, receivers: &[PlayerId], left: &[(PlayerId, i32)]) -> bool {
        let Some((&r, rest)) = receivers.split_first() else {
            return true;
        };
        (0..left.len()).any(|i| {
            let mut others = left.to_vec();
            let (_, n) = others.remove(i);
            self.w4c_oneoff_life_can_be(r, n) && self.w4c_oneoff_sands_fits(rest, &others)
        })
    }

    /// Whose totals the next player can be given: one for each different total, that player's own
    /// if it's among the equal ones.
    fn w4c_oneoff_sands_options(&self) -> Vec<PlayerId> {
        let Some(s) = self.w4c_oneoff.sands.as_ref() else {
            return Vec::new();
        };
        let Some((&r, rest)) = s.receivers.split_first() else {
            return Vec::new();
        };
        let mut v: Vec<(PlayerId, i32)> = Vec::new();
        let own = s.left.iter().filter(|e| e.0 == r);
        for &(q, n) in own.chain(s.left.iter().filter(|e| e.0 != r)) {
            let others: Vec<_> = s.left.iter().copied().filter(|e| e.0 != q).collect();
            if !v.iter().any(|e| e.1 == n)
                && self.w4c_oneoff_life_can_be(r, n)
                && self.w4c_oneoff_sands_fits(rest, &others)
            {
                v.push((q, n));
            }
        }
        v.sort_unstable();
        v.into_iter().map(|e| e.0).collect()
    }

    fn w4c_oneoff_sands_give(&mut self, q: PlayerId) {
        let Some(s) = self.w4c_oneoff.sands.as_mut() else {
            return;
        };
        if let Some(i) = s.left.iter().position(|e| e.0 == q) {
            let (_, n) = s.left.remove(i);
            let r = s.receivers.remove(0);
            s.given.push((r, n));
        }
    }

    /// Asks about the next player, or gives the totals once every player has one.
    fn w4c_oneoff_sands_next(&mut self) {
        loop {
            let options = self.w4c_oneoff_sands_options();
            match options[..] {
                [] => break,
                [only] => self.w4c_oneoff_sands_give(only),
                _ => {
                    let s = self.w4c_oneoff.sands.as_ref().expect("options");
                    let (source, player, receiver) = (s.source, s.controller, s.receivers[0]);
                    let why = LpPbWhy::W4cOneoffPick(W4cOneoffAsk::LifeTotalFor { receiver });
                    self.ask(player, Decision::LpPbAsk { source, player, why });
                    return;
                }
            }
        }
        let Some(s) = self.w4c_oneoff.sands.take() else {
            return;
        };
        // CR 119.5: a life total becomes a number by gaining or losing the difference. Every
        // difference is known before anyone gains or loses.
        let changes: Vec<(PlayerId, i32)> = s
            .given
            .iter()
            .map(|&(r, n)| (r, n - self.players[r].life))
            .collect();
        for (r, n) in changes {
            if n > 0 {
                self.gain_life(r, n);
            } else if n < 0 {
                self.lose_life(r, -n);
            }
        }
    }

    pub(super) fn w4c_oneoff_legal(&self, ask: W4cOneoffAsk) -> Vec<Action> {
        match ask {
            W4cOneoffAsk::LifeTotalFor { .. } => self
                .w4c_oneoff_sands_options()
                .into_iter()
                .map(Action::ChoosePlayer)
                .collect(),
        }
    }

    pub(super) fn w4c_oneoff_answer(&mut self, ask: W4cOneoffAsk, a: Action) {
        let W4cOneoffAsk::LifeTotalFor { .. } = ask;
        if let Action::ChoosePlayer(q) = a {
            self.w4c_oneoff_sands_give(q);
            self.w4c_oneoff_sands_next();
        }
    }
}
