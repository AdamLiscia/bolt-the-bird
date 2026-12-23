//! Cards push 4, engine lane ones2: precon cards that each need one small piece. Scripts in
//! bolt-cards/src/scripts/w4_c_ones2.rs, tests in bolt-cards/tests/w4_c_ones2.rs.
//!
//! - Cards exiled by a permanent's enters trigger that its leaves trigger returns
//!   ([`W4cOnes2State::linked`]): champion (CR 702.72), Day of the Dragons.
//! - "When your commander deals combat damage to a player", "at the beginning of the monarch's end
//!   step" (Archivist of Gondor).
//! - Split second only if kicked (Molten Disaster).
//! - A few one-off effects ([`W4cOnes2Effect`]).
//!
//! Every hook in the rest of the engine sits behind [`W4cOnes2State::on`], set when a card with
//! [`W4cOnes2Ext::uses`] is added to the game, so any other game runs exactly as before. Questions are
//! `Decision::LpPbAsk` with `LpPbWhy::W4cOnes2Pick`.

use super::*;

/// This lane's static pieces of a card (`ManaExt::w4c_ones2`, boxed: every card definition has it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cOnes2Ext {
    /// The card uses this lane's hooks.
    pub uses: bool,
    /// "If this spell was kicked, it has split second." (Molten Disaster)
    pub kicked_split_second: bool,
    /// Kicker (CR 702.33a) on a card with {X}: `ManaExt::multikicker` is its cost, and the number of
    /// times is asked after X as for multikicker, but it's one at most.
    pub kicked_once_with_x: bool,
}

/// This lane's effects ([`Effect::LaneW4cOnes2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes2Effect {
    /// Champion a [subtype] (CR 702.72a): sacrifice the source unless you exile another permanent of
    /// this subtype you control.
    Champion(&'static str),
    /// "Exile all creatures you control. Then create that many [tokens]."
    ExileYourCreaturesCreateThatMany(usize),
    /// The cards the source exiled with one of the two above return to the battlefield, all at once:
    /// under your control, or each under its owner's.
    ReturnLinked { yours: bool },
    /// "Sacrifice all [subtype]s you control."
    SacrificeAllYours(&'static str),
    /// "Exile that player's graveyard": the owner of the card this slot targeted.
    ExileGraveyardOfOwner(u8),
    /// "Return all creatures blocking or blocked by target creature to their owner's hand."
    BounceBlockingOrBlockedBy(u8),
    /// "Return all nonland permanents to their owners' hands. If you return this many or more nontoken
    /// permanents you control this way, ..." (else the rest doesn't happen).
    BounceAllNonlandIfYoursAtLeast(u8),
    /// "You become the monarch" (once more: if there is no monarch, CR 603.4).
    BecomeMonarchIfNone,
    /// "You may put a creature card with this mana value or less from your hand onto the battlefield."
    MayPutCreatureFromHandMvAtMost(u8),
}

/// This lane's trigger events (`When::W4cOnes2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes2When {
    /// "When your commander deals combat damage to a player": a commander you own (CR 903.3),
    /// whoever controls it; once for each of them.
    YourCommanderHitsPlayer,
    /// "At the beginning of the monarch's end step".
    MonarchsEndStep,
}

/// This lane's questions (`LpPbWhy::W4cOnes2Pick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes2Ask {
    /// `Pick`: the permanent exiled for champion; `No`: the source is sacrificed.
    Champion(&'static str),
    /// `Pick`: the creature card put onto the battlefield; `No`: none.
    CreatureFromHandMvAtMost(u8),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cOnes2State {
    /// Whether any object of this game has been a card of this lane. Never cleared.
    pub on: bool,
    /// (the source, its zcc on the battlefield, a card it exiled, that card's zcc in exile).
    pub linked: Vec<(ObjId, u32, ObjId, u32)>,
}

impl Game {
    pub(super) fn w4c_ones2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4co2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_ones2.uses);
    }

    /// Hook of split second: whether this spell has it by being kicked.
    pub(super) fn w4c_ones2_split_second(&self, i: &StackItem) -> bool {
        i.kicked && self.def_of(i.source).mana_ext.w4c_ones2.kicked_split_second
    }

    /// Hook of the question how many times a spell with {X} is kicked: the most its text allows.
    pub(super) fn w4c_ones2_kick_limit(&self, c: ObjId) -> u8 {
        if self.def_of(c).mana_ext.w4c_ones2.kicked_once_with_x {
            1
        } else {
            u8::MAX
        }
    }

    /// Hook of its answer `k`: such a spell is a kicked one, as with any kicker.
    pub(super) fn w4c_ones2_kicked(&self, c: ObjId, mode: CastMode, k: u8) -> CastMode {
        let kicker = self.def_of(c).mana_ext.w4c_ones2.kicked_once_with_x;
        CastMode {
            kicked: mode.kicked || (kicker && k > 0),
            ..mode
        }
    }

    // ---- triggers ----

    /// `when` happened: each permanent with such a trigger whose controller `whose` says triggers.
    fn w4c_ones2_fire(&mut self, when: W4cOnes2When, whose: impl Fn(PlayerId) -> bool) {
        for x in self.battlefield.clone() {
            let p = self.obj(x).controller;
            if !whose(p) || self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[n].when != When::W4cOnes2(when) {
                    continue;
                }
                // "If there is no monarch" (CR 603.4).
                if when == W4cOnes2When::YourCommanderHitsPlayer && self.monarch.is_some() {
                    continue;
                }
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Hook of `Game::combat_damage`, after it's dealt: the commanders that dealt some to a player.
    pub(super) fn w4c_ones2_combat_damage(&mut self, events_before: usize) {
        let mut hit: Vec<ObjId> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage {
                source,
                target: Target::Player(_),
                amount,
            } = *e
            {
                if amount > 0 && self.is_commander(source) && !hit.contains(&source) {
                    hit.push(source);
                }
            }
        }
        for c in hit {
            let owner = self.obj(c).owner;
            self.w4c_ones2_fire(W4cOnes2When::YourCommanderHitsPlayer, |p| p == owner);
        }
    }

    /// Hook of the beginning of the end step.
    pub(super) fn w4c_ones2_end_step(&mut self) {
        if self.monarch.is_some_and(|(q, _)| q == self.active) {
            self.w4c_ones2_fire(W4cOnes2When::MonarchsEndStep, |_| true);
        }
    }

    // ---- effects ----

    /// The rest of the resolving ability doesn't happen.
    fn w4c_ones2_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    fn w4c_ones2_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cOnes2Ask) {
        let why = LpPbWhy::W4cOnes2Pick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// Exiles `x` for the source of `item`. Its leaves trigger returns the card, unless the source has
    /// left already: that trigger has had its turn, and the card stays exiled.
    fn w4c_ones2_exile_linked(&mut self, src: ObjId, szcc: u32, x: ObjId) {
        self.move_to(x, Zone::Exile);
        let there = self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == szcc;
        if there && self.obj(x).zone == Zone::Exile {
            self.w4co2.linked.push((src, szcc, x, self.obj(x).zcc));
        }
    }

    /// The other permanents of subtype `sub` that `p` controls (champion).
    fn w4c_ones2_others(&self, p: PlayerId, src: ObjId, sub: &str) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != src && self.has_subtype(x, sub))
            .collect()
    }

    /// The creature cards in `p`'s hand with mana value `mv` or less.
    fn w4c_ones2_hand_creatures(&self, p: PlayerId, mv: u8) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.def_of(c).types.creature && self.def_of(c).cost.mana_value() <= mv as u32)
            .collect()
    }

    fn w4c_ones2_sacrifice(&mut self, p: PlayerId, xs: Vec<ObjId>) {
        for &x in &xs {
            self.move_to(x, Zone::Graveyard);
        }
        for x in xs {
            self.sacrificed(x, p);
        }
    }

    pub(super) fn w4c_ones2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cOnes2Effect) {
        let (p, src) = (item.controller, item.source);
        let szcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match e {
            W4cOnes2Effect::Champion(sub) => {
                if self.w4c_ones2_others(p, src, sub).is_empty() {
                    self.w4c_ones2_unchampioned(p, src, szcc);
                } else {
                    self.w4c_ones2_ask(p, src, W4cOnes2Ask::Champion(sub));
                }
            }
            W4cOnes2Effect::ExileYourCreaturesCreateThatMany(def) => {
                let xs: Vec<ObjId> = self.creatures(p).collect();
                let mut n = 0;
                for x in xs {
                    self.w4c_ones2_exile_linked(src, szcc, x);
                    n += i32::from(self.obj(x).zone != Zone::Battlefield);
                }
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            W4cOnes2Effect::ReturnLinked { yours } => {
                // The source left: the object that exiled them had a lower zcc than the one now.
                let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4co2.linked)
                    .into_iter()
                    .partition(|l| l.0 == src && l.1 < szcc);
                self.w4co2.linked = rest;
                let cards: Vec<ObjId> = due
                    .into_iter()
                    .filter(|l| self.obj(l.2).zone == Zone::Exile && self.obj(l.2).zcc == l.3)
                    .map(|l| l.2)
                    .collect();
                for &c in &cards {
                    if yours {
                        self.move_to_under(c, p);
                    } else {
                        self.move_to(c, Zone::Battlefield);
                    }
                }
                self.entered_together(&cards); // CR 603.6a
            }
            W4cOnes2Effect::SacrificeAllYours(sub) => {
                let xs: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.has_subtype(x, sub) && !self.cant_be_sacrificed(x))
                    .collect();
                self.w4c_ones2_sacrifice(p, xs);
            }
            W4cOnes2Effect::ExileGraveyardOfOwner(n) => {
                if let Some(&Chosen::Object(c, _)) = item.targets.get(n as usize) {
                    let q = self.obj(c).owner;
                    for x in self.players[q].graveyard.clone() {
                        self.move_to(x, Zone::Exile);
                    }
                }
            }
            W4cOnes2Effect::BounceBlockingOrBlockedBy(n) => {
                let Some(t) = Game::slot_object(item, legal, n) else {
                    return;
                };
                let mut xs: Vec<ObjId> = Vec::new();
                for &(b, a) in self.combat.iter().flat_map(|c| &c.blocks) {
                    let other = if b == t { a } else { b };
                    if (a == t || b == t) && !xs.contains(&other) {
                        xs.push(other);
                    }
                }
                for x in xs {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Hand);
                    }
                }
            }
            W4cOnes2Effect::BounceAllNonlandIfYoursAtLeast(least) => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land)
                    .collect();
                let yours: Vec<ObjId> = all
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).controller == p && !self.is_token(x))
                    .collect();
                for &x in &all {
                    self.move_to(x, Zone::Hand);
                }
                let back = yours.iter().filter(|&&x| self.obj(x).zone == Zone::Hand);
                if back.count() < least as usize {
                    self.w4c_ones2_stop();
                }
            }
            W4cOnes2Effect::BecomeMonarchIfNone => {
                if self.monarch.is_none() {
                    self.monarch = Some((p, src));
                }
            }
            W4cOnes2Effect::MayPutCreatureFromHandMvAtMost(mv) => {
                if !self.w4c_ones2_hand_creatures(p, mv).is_empty() {
                    self.w4c_ones2_ask(p, src, W4cOnes2Ask::CreatureFromHandMvAtMost(mv));
                }
            }
        }
    }

    /// Nothing was exiled for champion: the source is sacrificed, if it's still there and still yours.
    fn w4c_ones2_unchampioned(&mut self, p: PlayerId, src: ObjId, szcc: u32) {
        let o = self.obj(src);
        if (o.zone, o.zcc, o.controller) == (Zone::Battlefield, szcc, p) && !self.cant_be_sacrificed(src) {
            self.w4c_ones2_sacrifice(p, vec![src]);
        }
    }

    // ---- questions ----

    pub(super) fn w4c_ones2_legal(&self, d: &Decision, player: PlayerId, ask: W4cOnes2Ask) -> Vec<Action> {
        let Decision::LpPbAsk { source, .. } = *d else {
            return Vec::new();
        };
        let picks = match ask {
            W4cOnes2Ask::Champion(sub) => self.w4c_ones2_others(player, source, sub),
            W4cOnes2Ask::CreatureFromHandMvAtMost(mv) => self.w4c_ones2_hand_creatures(player, mv),
        };
        picks.into_iter().map(Action::Pick).chain([Action::No]).collect()
    }

    pub(super) fn w4c_ones2_decide(&mut self, source: ObjId, player: PlayerId, ask: W4cOnes2Ask, a: Action) {
        let item_zcc = self.resolving.as_ref().and_then(|r| r.item.source_zcc);
        let szcc = item_zcc.unwrap_or(self.obj(source).zcc);
        match (ask, a) {
            (W4cOnes2Ask::Champion(_), Action::Pick(x)) => self.w4c_ones2_exile_linked(source, szcc, x),
            (W4cOnes2Ask::Champion(_), _) => self.w4c_ones2_unchampioned(player, source, szcc),
            (W4cOnes2Ask::CreatureFromHandMvAtMost(_), Action::Pick(c)) => {
                self.move_to_under(c, player);
            }
            (W4cOnes2Ask::CreatureFromHandMvAtMost(_), _) => {}
        }
    }
}
