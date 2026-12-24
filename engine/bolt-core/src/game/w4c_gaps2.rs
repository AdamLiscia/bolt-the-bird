//! Push 4 core, lane gaps2: the last pieces of some precon cards: dying, sacrificing, drawing.
//!
//! - [`W4cGaps2When`]: a nonland permanent of yours is put into a graveyard (Martyr's Bond), a nonblack
//!   creature enters (Grave Peril), the creature an enchantment returned dies, or that enchantment
//!   leaves (Diabolic Servitude), a chosen creature dies this turn (Reincarnation).
//! - [`W4cGaps2Effect`]: what these and some others do. Players who sacrifice choose in APNAP order,
//!   then it all goes at the same time (CR 101.4, `Game::w4bugs18_leave_together`).
//! - [`W4cGaps2Ext::exiles_dying_for_counters`]: Ravenous Slime's replacement effect.
//!   Limit: against another card's replacement effect (Dauthi Voidwalker, Rest in Peace, Leyline of the
//!   Void) the engine chooses, and the Slime gets nothing; CR 616.1 gives the creature's controller
//!   that choice too.
//!
//! Every question is a `Decision::LpPbAsk` with `LpPbWhy::W4cGaps2`, answered with `Pick` or `No` (`No`
//! too if there's nothing left to pick).
//! [`W4cGaps2State::on`] is set by the first card definition that uses the lane: without one, no hook
//! here runs.

use super::w4c_bugs18::W4Bugs18Leave;
use super::*;

/// The lane's part of a card definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cGaps2Ext {
    /// This card uses the lane's hooks.
    pub on: bool,
    /// "If a creature an opponent controls would die, instead exile it and put a number of +1/+1
    /// counters equal to that creature's power on this creature." (Ravenous Slime)
    pub exiles_dying_for_counters: bool,
}

/// The lane's triggers ([`When::LaneW4cGaps2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps2When {
    /// "Whenever this or another nonland permanent you control is put into a graveyard from the
    /// battlefield". The trigger's amount is its card types ([`card_types`]).
    NonlandOfYoursToGraveyard,
    /// "When a nonblack creature enters": it's `extra`, the amount its zone change count.
    NonblackCreatureEnters,
    /// "When the creature put onto the battlefield with this dies": it's `extra`, the amount its zone
    /// change count as a card in the graveyard.
    ReturnedCreatureDies,
    /// "When this leaves the battlefield", with the creature put onto the battlefield with it, if
    /// that's still there, as `extra`.
    LeavesWithReturned,
    /// The first trigger of a spell that did [`W4cGaps2Effect::WatchDeath`]: that creature died. It's
    /// `extra`.
    WatchedDies,
}

/// The lane's effects ([`Effect::LaneW4cGaps2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps2Effect {
    /// "Draw X cards. If X is 10 or more, instead shuffle your graveyard into your library, draw X
    /// cards, untap up to five lands, and you have no maximum hand size for the rest of the game."
    FinaleOfRevelation,
    /// Shuffle your graveyard into your library.
    ShuffleGraveyard,
    /// Untap up to this many lands, anybody's.
    UntapLands(u8),
    /// "Each other player sacrifices a [type]", the types as [`card_types`]' bits.
    OthersSacrifice(u8),
    /// The same with the trigger's amount: "that shares a card type with it".
    OthersSacrificeSharing,
    /// "That player [dealt the combat damage] sacrifices a creature of their choice. If the player
    /// can't, you create [a token]."
    DamagedSacrificesElseToken { def: usize },
    /// "Sacrifice this. If you do, destroy that creature." (`NonblackCreatureEnters`'s)
    SacrificeThenDestroyExtra,
    /// "Choose target creature. When that creature dies this turn, ..." (`WatchedDies`)
    WatchDeath(u8),
    /// "Return a creature card from its owner's graveyard to the battlefield under the control of
    /// that creature's owner": your choice as it resolves, no target.
    ReincarnateForOwner,
    /// "Reveal cards from the top of your library until you reveal a creature card. Put that card
    /// into your hand and the rest into your graveyard."
    RevealUntilCreatureRestToGraveyard,
    /// Return the creature card in this slot from your graveyard to the battlefield; it's "the
    /// creature put onto the battlefield with this".
    ReturnLinked(u8),
    /// "Exile it and return this enchantment to its owner's hand." (`ReturnedCreatureDies`)
    ExileExtraReturnSource,
    /// "Exile the creature put onto the battlefield with this." (`LeavesWithReturned`)
    ExileReturned,
}

/// What `LpPbWhy::W4cGaps2` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps2Ask {
    /// `Pick` the permanent to sacrifice.
    Sacrifice,
    /// `Pick` a tapped land to untap, this many more at most, or `No`.
    UntapLand(u8),
    /// `Pick` a creature card in this player's graveyard.
    Reincarnate(PlayerId),
    /// `Pick` whose replacement effect exiled your creature: the first of `W4cGaps2State::asks`.
    ExiledBy,
}

/// Players sacrificing at the same time, still choosing.
#[derive(Clone, Debug, Default)]
pub struct W4cGaps2Sacrifice {
    pub source: Option<ObjId>,
    /// One permanent each, of one of these types.
    pub types: u8,
    pub left: Vec<PlayerId>,
    /// (permanent, who sacrifices it)
    pub chosen: Vec<(ObjId, PlayerId)>,
}

/// A creature that Ravenous Slime, or one of several, exiled instead of letting it die.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct W4cGaps2Exiled {
    /// The creature, and its zone-change count in exile.
    pub creature: (ObjId, u32),
    /// Its last controller, who chooses which effect applies (CR 616.1).
    pub chooser: PlayerId,
    /// The Slimes and Gisas it can be, with their zone-change counts.
    pub by: Vec<(ObjId, u32)>,
    /// The power it last had.
    pub power: i32,
}

/// The lane's state.
#[derive(Clone, Debug, Default)]
pub struct W4cGaps2State {
    pub on: bool,
    /// Permanents are leaving at the same time: Ravenous Slime's counters wait until they all have.
    pub hold: bool,
    /// The creatures exiled meanwhile.
    pub due: Vec<W4cGaps2Exiled>,
    /// With `hold`: (creature, its zone-change count, what can exile it), as they were before the
    /// first one left.
    #[allow(clippy::type_complexity)]
    pub noted: Vec<(ObjId, u32, Vec<(ObjId, u32)>)>,
    /// Those whose controller chooses between several effects, asked before anyone gets priority;
    /// then `then` does, which is set while a question is open.
    pub asks: Vec<W4cGaps2Exiled>,
    pub then: Option<PlayerId>,
    /// Who puts counters now, if that isn't the controller of what's resolving
    /// (`Game::counter_putter`).
    pub putter: Option<PlayerId>,
    pub sacrifice: Option<W4cGaps2Sacrifice>,
    /// (creature, its zone change count, the spell, its controller, the turn): `WatchDeath`.
    pub watched: Vec<(ObjId, u32, ObjId, PlayerId, u32)>,
    /// (enchantment, its zone change count, creature, its zone change count): `ReturnLinked`.
    pub returned: Vec<(ObjId, u32, ObjId, u32)>,
}

pub const CREATURE: u8 = 1;
pub const ARTIFACT: u8 = 2;
pub const ENCHANTMENT: u8 = 4;

/// Its card types (CR 205.2a), one bit each. Supertypes aren't card types.
pub fn card_types(t: Types) -> u8 {
    let all = [
        (t.creature, CREATURE),
        (t.artifact, ARTIFACT),
        (t.enchantment, ENCHANTMENT),
        (t.planeswalker, 8),
        (t.battle, 16),
        (t.land, 32),
    ];
    all.iter().filter(|e| e.0).map(|e| e.1).sum()
}

impl Game {
    pub(super) fn w4cg2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let faces = std::iter::once(d).chain(d.back.as_deref());
        self.w4cg2.on |= faces.into_iter().any(|f| f.lp_pb.w4c_gaps2.on);
    }

    fn w4cg2_ask(&mut self, source: ObjId, player: PlayerId, k: W4cGaps2Ask) {
        let why = LpPbWhy::W4cGaps2(k);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    pub(super) fn w4cg2_legal(&self, p: PlayerId, k: W4cGaps2Ask) -> Vec<Action> {
        let picks = |v: Vec<ObjId>| v.into_iter().map(Action::Pick);
        let v: Vec<Action> = match k {
            W4cGaps2Ask::Sacrifice => {
                let types = self.w4cg2.sacrifice.as_ref().map_or(0, |s| s.types);
                picks(self.w4cg2_sacrificeable(p, types)).collect()
            }
            W4cGaps2Ask::UntapLand(_) => picks(self.w4cg2_tapped_lands()).chain([Action::No]).collect(),
            W4cGaps2Ask::Reincarnate(owner) => picks(self.w4cg2_creature_cards(owner)).collect(),
            W4cGaps2Ask::ExiledBy => picks(self.w4cg2_exilers_left()).collect(),
        };
        if v.is_empty() {
            return vec![Action::No]; // they left with a player who conceded (CR 800.4a, 609.3)
        }
        v
    }

    pub(super) fn w4cg2_decide(&mut self, source: ObjId, p: PlayerId, k: W4cGaps2Ask, a: Action) {
        let Action::Pick(x) = a else {
            if k == W4cGaps2Ask::Sacrifice {
                self.w4cg2_sacrifice_next(); // nothing left to sacrifice: the others still do
            }
            return;
        };
        match k {
            W4cGaps2Ask::Sacrifice => {
                if let Some(s) = self.w4cg2.sacrifice.as_mut() {
                    s.chosen.push((x, p));
                }
                self.w4cg2_sacrifice_next();
            }
            W4cGaps2Ask::UntapLand(n) => {
                self.untap_by_effect(x);
                self.w4cg2_untap_lands(source, p, n - 1);
            }
            W4cGaps2Ask::Reincarnate(owner) => self.move_to_under(x, owner),
            W4cGaps2Ask::ExiledBy => {} // `w4cg2_exiled_answer`
        }
    }

    /// The player being asked left the game (CR 800.4a): the others still choose.
    pub(super) fn w4cg2_left(&mut self) {
        if self.w4cg2.sacrifice.is_some() {
            self.w4cg2_sacrifice_next();
        }
    }

    // ---- effects ----

    pub(super) fn w4cg2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps2Effect) {
        let (p, src) = (item.controller, item.source);
        let same_source =
            self.obj(src).zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
        // "That creature", if it's still that object.
        let extra = item
            .extra
            .filter(|&x| self.obj(x).zcc as i32 == item.amount)
            .map(|x| (x, self.obj(x).zone));
        match e {
            W4cGaps2Effect::FinaleOfRevelation => {
                let big = [
                    Effect::LaneW4cGaps2(W4cGaps2Effect::ShuffleGraveyard),
                    Effect::DrawX,
                    Effect::LaneW4cGaps2(W4cGaps2Effect::UntapLands(5)),
                    Effect::LaneW4cMass(crate::effect::W4cMassEffect::NoMaximumHandSize),
                ];
                let small = [Effect::DrawX];
                let next: &[Effect] = if item.x >= 10 { &big } else { &small };
                if let Some(r) = self.resolving.as_mut() {
                    for &e in next.iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W4cGaps2Effect::ShuffleGraveyard => {
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
            }
            W4cGaps2Effect::UntapLands(n) => self.w4cg2_untap_lands(src, p, n),
            W4cGaps2Effect::OthersSacrifice(types) => {
                let left = self.apnap().filter(|&q| q != p).collect();
                self.w4cg2_sacrifice(src, types, left);
            }
            W4cGaps2Effect::OthersSacrificeSharing => {
                let left = self.apnap().filter(|&q| q != p).collect();
                self.w4cg2_sacrifice(src, item.amount as u8, left);
            }
            W4cGaps2Effect::DamagedSacrificesElseToken { def } => {
                let q = self.damaged_player(item);
                if self.has_left(q) || self.w4cg2_sacrificeable(q, CREATURE).is_empty() {
                    self.create_token(p, def);
                } else {
                    self.w4cg2_sacrifice(src, CREATURE, vec![q]);
                }
            }
            W4cGaps2Effect::SacrificeThenDestroyExtra => {
                if !same_source || self.obj(src).controller != p || self.cant_be_sacrificed_by(src, p) {
                    return;
                }
                self.move_to(src, Zone::Graveyard);
                self.sacrificed(src, p);
                if let Some((x, Zone::Battlefield)) = extra {
                    self.destroy(x);
                }
            }
            W4cGaps2Effect::WatchDeath(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let turn = self.turn;
                    self.w4cg2.watched.retain(|e| e.4 == turn);
                    let entry = (c, self.obj(c).zcc, src, p, turn);
                    self.w4cg2.watched.push(entry);
                }
            }
            W4cGaps2Effect::ReincarnateForOwner => {
                let Some(owner) = item.extra.map(|x| self.obj(x).owner) else {
                    return;
                };
                if self.has_left(owner) {
                    return;
                }
                match self.w4cg2_creature_cards(owner).as_slice() {
                    [] => {}
                    &[only] => self.move_to_under(only, owner),
                    _ => self.w4cg2_ask(src, p, W4cGaps2Ask::Reincarnate(owner)),
                }
            }
            W4cGaps2Effect::RevealUntilCreatureRestToGraveyard => {
                let library: Vec<ObjId> = self.players[p].library.iter().rev().copied().collect();
                let creature = |&c: &ObjId| self.def_of(c).types.creature;
                let found = library.iter().position(creature);
                let revealed = &library[..found.unwrap_or(library.len())];
                if let Some(n) = found {
                    self.move_to(library[n], Zone::Hand);
                }
                for &c in revealed {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            W4cGaps2Effect::ReturnLinked(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to_under(c, p);
                if same_source && self.obj(c).zone == Zone::Battlefield {
                    let entry = (src, self.obj(src).zcc, c, self.obj(c).zcc);
                    self.w4cg2.returned.push(entry);
                }
            }
            W4cGaps2Effect::ExileExtraReturnSource => {
                if let Some((x, Zone::Graveyard)) = extra {
                    self.move_to(x, Zone::Exile);
                }
                if same_source {
                    self.move_to(src, Zone::Hand);
                }
            }
            W4cGaps2Effect::ExileReturned => {
                if let Some((x, Zone::Battlefield)) = extra {
                    self.move_to(x, Zone::Exile);
                }
            }
        }
    }

    fn w4cg2_tapped_lands(&self) -> Vec<ObjId> {
        self.seats()
            .flat_map(|q| self.permanents(q))
            .filter(|&x| self.types_of(x).land && self.obj(x).tapped)
            .collect()
    }

    fn w4cg2_untap_lands(&mut self, source: ObjId, p: PlayerId, n: u8) {
        if n > 0 && !self.w4cg2_tapped_lands().is_empty() {
            self.w4cg2_ask(source, p, W4cGaps2Ask::UntapLand(n));
        }
    }

    fn w4cg2_creature_cards(&self, owner: PlayerId) -> Vec<ObjId> {
        let cards = self.players[owner].graveyard.iter().copied();
        cards.filter(|&c| self.def_of(c).types.creature).collect()
    }

    fn w4cg2_sacrificeable(&self, p: PlayerId, types: u8) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| card_types(self.types_of(x)) & types != 0 && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The players in `left`, in that order, each choose a permanent of one of `types` to sacrifice.
    fn w4cg2_sacrifice(&mut self, source: ObjId, types: u8, left: Vec<PlayerId>) {
        self.w4cg2.sacrifice = Some(W4cGaps2Sacrifice {
            source: Some(source),
            types,
            left,
            chosen: Vec::new(),
        });
        self.w4cg2_sacrifice_next();
    }

    fn w4cg2_sacrifice_next(&mut self) {
        loop {
            let Some(s) = self.w4cg2.sacrifice.as_mut() else {
                return;
            };
            if s.left.is_empty() {
                break;
            }
            let (q, types, source) = (s.left.remove(0), s.types, s.source);
            if self.has_left(q) {
                continue;
            }
            let options = self.w4cg2_sacrificeable(q, types);
            if let (true, Some(source)) = (options.len() > 1, source) {
                return self.w4cg2_ask(source, q, W4cGaps2Ask::Sacrifice);
            }
            if let Some(s) = self.w4cg2.sacrifice.as_mut() {
                s.chosen.extend(options.into_iter().map(|x| (x, q)));
            }
        }
        let chosen = self.w4cg2.sacrifice.take().map_or(Vec::new(), |s| s.chosen);
        // One a player had stolen is its owner's again if they left since (CR 800.4a).
        let whose: Vec<(ObjId, PlayerId)> = chosen
            .into_iter()
            .filter(|&(x, q)| self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == q)
            .collect();
        let set = whose.iter().map(|e| e.0).collect();
        let gone = self.w4bugs18_leave_together(set, W4Bugs18Leave::To(Zone::Graveyard));
        for (x, q) in whose {
            if gone.contains(&x) {
                self.sacrificed(x, q);
            }
        }
    }

    // ---- triggers ----

    /// `x`, controlled by `p`, has these triggers of the lane: they go off.
    fn w4cg2_fire(&mut self, x: ObjId, p: PlayerId, when: W4cGaps2When, extra: Option<ObjId>, amount: i32) {
        if self.lost_abilities(x) {
            return;
        }
        let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
        for (n, w) in whens.into_iter().enumerate() {
            if w == When::LaneW4cGaps2(when) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra,
                    amount,
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// `id` went from `from` to `to`; `last` controlled it. Called with the other triggers for that.
    pub(super) fn w4cg2_moved(&mut self, id: ObjId, from: Zone, to: Zone, last: PlayerId) {
        let zcc = self.obj(id).zcc;
        if to == Zone::Battlefield && from != Zone::Battlefield {
            if self.types_of(id).creature && !self.colors_of(id)[2] {
                for q in self.apnap() {
                    for x in self.permanents(q).collect::<Vec<_>>() {
                        self.w4cg2_fire(x, q, W4cGaps2When::NonblackCreatureEnters, Some(id), zcc as i32);
                    }
                }
            }
            return;
        }
        if from != Zone::Battlefield || to == Zone::Battlefield {
            return;
        }
        let types = self.obj(id).w4bugs18_last_types; // as it last was on the battlefield
        if to == Zone::Graveyard && !types.land {
            let when = W4cGaps2When::NonlandOfYoursToGraveyard;
            let types = card_types(types) as i32;
            for x in self.permanents(last).collect::<Vec<_>>() {
                self.w4cg2_fire(x, last, when, None, types);
            }
            self.w4cg2_fire(id, last, when, None, types); // "this enchantment or another"
        }
        if to == Zone::Graveyard {
            let turn = self.turn;
            let died = |e: &(ObjId, u32, ObjId, PlayerId, u32)| e.0 == id && e.1 + 1 == zcc && e.4 == turn;
            let hits: Vec<_> = self.w4cg2.watched.iter().copied().filter(died).collect();
            self.w4cg2.watched.retain(|e| !died(e));
            for (_, _, spell, p, _) in hits {
                if self.has_left(p) {
                    continue; // CR 800.4d
                }
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(0),
                    extra: Some(id),
                    ..Game::casting(spell, p)
                });
            }
        }
        // Diabolic Servitude and its creature.
        let links = self.w4cg2.returned.clone();
        for &(ench, z, creature, cz) in &links {
            if creature == id && cz + 1 == zcc && to == Zone::Graveyard {
                let o = self.obj(ench);
                if o.zone == Zone::Battlefield && o.zcc == z {
                    let (p, when) = (o.controller, W4cGaps2When::ReturnedCreatureDies);
                    self.w4cg2_fire(ench, p, when, Some(id), zcc as i32);
                }
            }
        }
        let mine: Vec<(ObjId, u32)> = links
            .iter()
            .filter(|e| e.0 == id && e.1 + 1 == zcc)
            .map(|e| (e.2, e.3))
            .collect();
        let when = W4cGaps2When::LeavesWithReturned;
        if mine.is_empty() {
            self.w4cg2_fire(id, last, when, None, 0);
        }
        for (creature, cz) in mine {
            self.w4cg2_fire(id, last, when, Some(creature), cz as i32);
        }
        self.w4cg2
            .returned
            .retain(|e| !(e.0 == id && e.1 + 1 == zcc || e.2 == id && e.3 + 1 == zcc));
    }

    // ---- replacement ----

    /// `id` would die: the Ravenous Slimes of its controller's opponents that can exile it instead, and
    /// if there's one, their Gisas too (in `move_to` a Gisa alone is as before). The creature goes to
    /// exile by any of them.
    pub(super) fn w4cg2_exilers(&self, id: ObjId) -> Vec<(ObjId, u32)> {
        if self.w4cg2.hold {
            let zcc = self.obj(id).zcc;
            if let Some(e) = self.w4cg2.noted.iter().find(|e| (e.0, e.1) == (id, zcc)) {
                return e.2.clone();
            }
        }
        let all = self.w4cg2_exilers_now(id);
        if !all.iter().any(|&(x, _)| self.w4cg2_slime(x)) {
            return Vec::new();
        }
        all
    }

    fn w4cg2_slime(&self, x: ObjId) -> bool {
        self.def_of(x).lp_pb.w4c_gaps2.exiles_dying_for_counters
    }

    /// The Slimes and Gisas of its controller's opponents.
    fn w4cg2_exilers_now(&self, id: ObjId) -> Vec<(ObjId, u32)> {
        self.opponents_permanents(self.obj(id).controller)
            .filter(|&x| self.w4cg2_slime(x) || self.def_of(x).opponents_creatures_die_exiled)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| (x, self.obj(x).zcc))
            .collect()
    }

    /// `set` starts to leave at the same time: with a Slime on the battlefield, notes what can exile
    /// each creature, for a Slime or Gisa that goes before it. Returns what `w4cg2_release` needs.
    pub(super) fn w4cg2_hold(&mut self, set: &[ObjId]) -> bool {
        if self.w4cg2.on && !self.w4cg2.hold && self.battlefield.iter().any(|&x| self.w4cg2_slime(x)) {
            let mut noted = Vec::new();
            for &c in set {
                if self.obj(c).zone != Zone::Battlefield || !self.types_of(c).creature {
                    continue;
                }
                let mut by = self.w4cg2_exilers_now(c);
                if !by.iter().any(|&(x, _)| self.w4cg2_slime(x)) {
                    by.truncate(1); // only Gisas: the first, as in `move_to`
                }
                if !by.is_empty() {
                    noted.push((c, self.obj(c).zcc, by));
                }
            }
            self.w4cg2.noted = noted;
        }
        std::mem::replace(&mut self.w4cg2.hold, true)
    }

    /// They all have, and their last known power is known (CR 608.2h).
    pub(super) fn w4cg2_release(&mut self, held: bool) {
        self.w4cg2.hold = held;
        if !held {
            self.w4cg2.noted.clear();
            let mut due = std::mem::take(&mut self.w4cg2.due);
            if due.len() > 1 {
                // Several players choose in APNAP order (CR 616.1).
                let order: Vec<PlayerId> = self.apnap().collect();
                due.sort_by_key(|e| order.iter().position(|&q| q == e.chooser));
            }
            for mut e in due {
                e.power = self.obj(e.creature.0).last_power;
                self.w4cg2_apply(e);
            }
        }
    }

    /// `id`, last controlled by `chooser`, was exiled by one of `by`.
    pub(super) fn w4cg2_exiled(&mut self, id: ObjId, chooser: PlayerId, by: Vec<(ObjId, u32)>) {
        let o = self.obj(id);
        let e = W4cGaps2Exiled {
            creature: (id, o.zcc),
            chooser,
            by,
            power: o.last_power,
        };
        if self.w4cg2.hold {
            self.w4cg2.due.push(e);
        } else {
            self.w4cg2_apply(e);
        }
    }

    fn w4cg2_apply(&mut self, e: W4cGaps2Exiled) {
        match e.by.as_slice() {
            &[only] => self.w4cg2_exiled_with(&e, only),
            _ => self.w4cg2.asks.push(e),
        }
    }

    /// `by`'s effect is the one that exiled it: a Slime gets the counters, a Gisa remembers it.
    fn w4cg2_exiled_with(&mut self, e: &W4cGaps2Exiled, by: (ObjId, u32)) {
        let (x, zcc) = by;
        if self.def_of(x).opponents_creatures_die_exiled {
            let (c, z) = e.creature;
            if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == z {
                self.exiled_with.push((x, zcc, c, z));
            }
        } else if e.power > 0 && self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
            self.w4cg2.putter = Some(self.obj(x).controller);
            self.add_counters(x, e.power);
            self.w4cg2.putter = None;
        }
    }

    /// The answers to `W4cGaps2Ask::ExiledBy`: all of them, also one that left at the same time or
    /// since (CR 616.1), but not the ones of a player who left the game.
    fn w4cg2_exilers_left(&self) -> Vec<ObjId> {
        let by = self.w4cg2.asks.first().map_or(&[][..], |e| e.by.as_slice());
        by.iter()
            .map(|e| e.0)
            .filter(|&x| self.obj(x).zone != Zone::Left)
            .collect()
    }

    /// Whether the first question's answer changes anything: a Slime that's gone gets no counters. A
    /// Gisa that's gone may still have her ability on the stack.
    fn w4cg2_answer_matters(&self) -> bool {
        self.w4cg2.asks.first().is_some_and(|e| {
            e.by.iter().any(|&(x, z)| {
                let o = self.obj(x);
                o.zone == Zone::Battlefield && o.zcc == z
                    || o.zone != Zone::Left && self.def_of(x).opponents_creatures_die_exiled
            })
        })
    }

    /// Before `p` gets priority: asks the first of `asks`. If the player being asked just left the
    /// game, the one who was to get priority still is (CR 117.3b). True if asked, or if that player
    /// got it instead of `p`.
    pub(super) fn w4cg2_ask_before_priority(&mut self, p: PlayerId) -> bool {
        let waiting = self.w4cg2.then.take().filter(|&q| !self.has_left(q));
        let then = waiting.unwrap_or(p);
        while !self.is_over() && !self.w4cg2.asks.is_empty() {
            if !self.w4cg2_answer_matters() {
                self.w4cg2.asks.remove(0);
                continue;
            }
            let e = &self.w4cg2.asks[0];
            let (creature, mut q) = (e.creature.0, e.chooser);
            if self.has_left(q) {
                q = self.next_seat(q); // CR 800.4h
            }
            self.w4cg2.then = Some(then);
            self.w4cg2_ask(creature, q, W4cGaps2Ask::ExiledBy);
            return true;
        }
        if then != p && !self.is_over() {
            self.give_priority(then);
            return true;
        }
        false
    }

    /// The answer; then the game goes on where it was.
    pub(super) fn w4cg2_exiled_answer(&mut self, a: Action) {
        let e = self.w4cg2.asks.remove(0);
        if let Action::Pick(x) = a {
            if let Some(&by) = e.by.iter().find(|b| b.0 == x) {
                self.w4cg2_exiled_with(&e, by);
            }
        }
        let then = self.w4cg2.then.take().unwrap_or(self.active);
        self.give_priority(then);
    }
}
