//! Push 4 core, lane dmgchange. What it adds to the pieces it builds on:
//!
//! - Damage changes: sources and recipients of `DmgMod` (game/w4c_dmgmod.rs) for a Room's right door, a
//!   chosen player, and all your permanents of a type.
//! - "That ability triggers an additional time" for damage: `W4cCtypeDoubler`
//!   (game/w4c_ctype.rs). Which triggers some damage caused is noted as it's dealt
//!   ([`Game::w4dc_damaged`], [`Game::w4dc_step`], [`Game::w4dc_hits`]), with the doublers there then;
//!   loss of life, counters and lifelink that come with the damage are other events and don't count.
//! - Melee granted to your other creatures of a type, a sweep that exiles what it kills, an exchange of
//!   power until end of combat, and discards of land or nonland cards.
use super::w4c_ctype::W4cCtypeDoubler;
use super::*;

/// This lane's effects ([`Effect::LaneW4cDmgchange`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgchangeEffect {
    /// The source deals N damage to each creature with flying (Tornado Elemental).
    DamageEachFlier(i32),
    /// The source deals N damage to each creature; one dealt damage this way that would die this turn is
    /// exiled instead (Gallifrey Falls).
    DamageEachCreatureExileIfDies(i32),
    /// The targets phase out (No More), together.
    PhaseOutTargets,
    /// Melee (CR 702.121a) of the attacking creature that has it from the source.
    GrantedMelee,
    /// The source and the creature in the slot exchange powers until end of combat (Serene Master).
    ExchangePowerUntilEndOfCombat(u8),
    /// After `T8Effect::DiscardOneRemembered`: "When you discard a nonland card this way", the source's
    /// trigger with this number, its amount that card's mana value (Fiery Encore).
    ReflexiveNonlandManaValue(usize),
    /// "You may discard any number of land cards. Put that many +1/+1 counters on this creature and draw
    /// that many cards." (Nantuko Cultivator)
    DiscardLandsForCountersAndCards,
}

/// This lane's questions (`LpPbWhy::W4cDmgchangePick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgchangeAsk {
    /// `Discard` a land card, one at a time (they're all discarded together); `No`: no more.
    DiscardLands,
}

/// An exchanged power (CR 701.12, layer 7b), until the combat ends.
#[derive(Clone, Copy, Debug)]
pub(super) struct SetPower {
    id: ObjId,
    zcc: u32,
    power: i32,
    /// How many effects had set its base power and toughness then: a later one applies instead (CR
    /// 613.7).
    set_before: usize,
}

/// Lane dmgchange's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDmgchangeState {
    /// How many triggers were waiting before the ones being caused now.
    from: usize,
    pub(super) powers: Vec<SetPower>,
    /// The cards chosen so far for [`W4cDmgchangeAsk`].
    chosen: Vec<ObjId>,
}

impl Game {
    // ---- "that ability triggers an additional time", for damage ----

    /// The triggers waiting from here on are the ones the damage causes.
    #[inline]
    pub(super) fn w4dc_from(&mut self) {
        self.w4dc.from = self.triggered.len();
    }

    /// How many permanents `p` controls that double this.
    fn w4dc_doublers(&self, p: PlayerId, k: W4cCtypeDoubler) -> usize {
        self.permanents(p)
            .filter(|&d| self.def_of(d).lp_pb.w4c_ctype.doubles == Some(k) && !self.lost_abilities(d))
            .count()
    }

    /// Trigger number `i` of those waiting triggers `n` more times (`Game::w4cct_double` does it).
    fn w4dc_again(&mut self, i: usize, n: usize) {
        if n > 0 {
            self.w4cct.again.push((i, n));
        }
    }

    /// The controller of the permanent whose own ability `t` is, if that's `t`'s controller too.
    fn w4dc_ability_controller(&self, t: &StackItem) -> Option<PlayerId> {
        let x = self.w4cct_ability_of(t)?;
        let o = self.obj(x);
        (o.zone == Zone::Battlefield && o.controller == t.controller).then_some(t.controller)
    }

    /// The triggers waiting since [`Game::w4dc_from`] were caused by `source` dealing this damage.
    pub(super) fn w4dc_damaged(&mut self, source: ObjId, target: Target, amount: i32) {
        if !self.w4cct.on || amount <= 0 || self.w4dc.from >= self.triggered.len() {
            return;
        }
        let (mut hitter, mut hurt) = (None, None);
        match target {
            Target::Player(_) if self.in_combat_damage && self.types_of(source).creature => {
                hitter = Some(self.obj(source).controller);
            }
            Target::Object(id) if self.types_of(id).creature => hurt = Some(self.obj(id).controller),
            _ => return,
        }
        for i in self.w4dc.from..self.triggered.len() {
            let c = self.w4dc_ability_controller(&self.triggered[i]);
            let mut n = 0;
            if c.is_some() && c == hitter {
                n = self.w4dc_doublers(c.unwrap_or(0), W4cCtypeDoubler::YourCreatureHitsPlayer);
            }
            if c.is_some() && c == hurt {
                n = self.w4dc_doublers(c.unwrap_or(0), W4cCtypeDoubler::YourCreatureDealtDamage);
            }
            self.w4dc_again(i, n);
        }
    }

    /// The triggers waiting since [`Game::w4dc_from`] were caused by all the combat damage that `by`
    /// dealt this step (`None`: the creature each one's source is attached to); `players`: damage to a
    /// player causes them too.
    pub(super) fn w4dc_step(&mut self, by: Option<ObjId>, players: bool, events_before: usize) {
        if !self.w4cct.on {
            return;
        }
        for i in self.w4dc.from..self.triggered.len() {
            let t = &self.triggered[i];
            let host = by.or_else(|| self.obj(t.source).attached_to.map(|a| a.0));
            let (Some(c), Some(a)) = (self.w4dc_ability_controller(t), host) else {
                continue;
            };
            let (mut hit, mut hurt) = (false, false);
            for e in &self.events[events_before..] {
                match *e {
                    Event::Damage {
                        source,
                        target,
                        amount,
                    } if source == a && amount > 0 => match target {
                        Target::Player(_) => hit = true,
                        Target::Object(id) => {
                            hurt |= self.types_of(id).creature && self.obj(id).controller == c;
                        }
                    },
                    _ => {}
                }
            }
            let mut n = 0;
            if hit && players && self.types_of(a).creature && self.obj(a).controller == c {
                n += self.w4dc_doublers(c, W4cCtypeDoubler::YourCreatureHitsPlayer);
            }
            if hurt {
                n += self.w4dc_doublers(c, W4cCtypeDoubler::YourCreatureDealtDamage);
            }
            self.w4dc_again(i, n);
        }
    }

    /// The triggers waiting since `from` were caused by the active player's attackers dealing combat
    /// damage to players this step.
    pub(super) fn w4dc_hits(&mut self, from: usize) {
        let p = self.active;
        if !self.w4cct.on || from >= self.triggered.len() {
            return;
        }
        let n = self.w4dc_doublers(p, W4cCtypeDoubler::YourCreatureHitsPlayer);
        if n == 0 {
            return;
        }
        for i in from..self.triggered.len() {
            let t = &self.triggered[i];
            let own = self.w4dc_ability_controller(t) == Some(p);
            if own || (t.controller == p && self.w4dc_granted_hit(t)) {
                self.w4dc_again(i, n);
            }
        }
    }

    /// Whether `t` is an ability that the creature which hit a player has from an effect or from
    /// another permanent.
    fn w4dc_granted_hit(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        self.granted_combat_damage
            .iter()
            .any(|e| e.2 == t.source && e.3 == n && e.4 == self.turn)
            || (n == 0
                && self
                    .creatures(t.controller)
                    .any(|a| self.bello_for(a) == Some(t.source)))
    }

    // ---- damage changes ----

    /// The player chosen as `x` entered (`LpPdExt::enter_mode_opponent_chosen`).
    pub(super) fn w4dc_chosen_player(&self, x: ObjId) -> Option<PlayerId> {
        let you = self.obj(x).controller;
        match self.obj(x).chosen_mode? {
            1 => Some(you),
            _ => self
                .mppd_chosen_opponent(x)
                .or_else(|| (self.n_players() == 2).then(|| self.next_seat(you))),
        }
    }

    // ---- melee for others ----

    /// Whether `x`'s trigger condition `when` is one it grants the attacking creature `c`.
    pub(super) fn w4dc_grants(&self, when: When, x: ObjId, c: ObjId) -> bool {
        matches!(when, When::W4cYourOtherSubtypeAttacksGranted(sub)
            if self.obj(x).controller == self.obj(c).controller && self.has_subtype(c, sub))
    }

    // ---- an exchanged power ----

    fn w4dc_times_set(&self, id: ObjId) -> usize {
        self.type_changes(id).filter(|c| c.base_pt.is_some()).count()
    }

    /// The power an exchange gave `id`, unless something set it since.
    pub(super) fn w4dc_power(&self, id: ObjId) -> Option<i32> {
        if self.w4dc.powers.is_empty() {
            return None;
        }
        let o = self.obj(id);
        let e = self
            .w4dc
            .powers
            .iter()
            .rev()
            .find(|e| e.id == id && e.zcc == o.zcc)?;
        (o.zone == Zone::Battlefield && self.w4dc_times_set(id) <= e.set_before).then_some(e.power)
    }

    // ---- effects ----

    pub(super) fn w4dc_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDmgchangeEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cDmgchangeEffect::DamageEachFlier(n) => {
                self.w4dc_sweep(src, n, |g, x| g.keywords(x).has(Keywords::FLYING));
            }
            W4cDmgchangeEffect::DamageEachCreatureExileIfDies(n) => {
                let before = self.events.len();
                self.w4dc_sweep(src, n, |_, _| true);
                let hit: Vec<ObjId> = self.events[before..]
                    .iter()
                    .filter_map(|e| match *e {
                        Event::Damage {
                            source,
                            target: Target::Object(x),
                            amount,
                        } if source == src && amount > 0 => Some(x),
                        _ => None,
                    })
                    .collect();
                for x in hit {
                    if self.types_of(x).creature {
                        let zcc = self.obj(x).zcc;
                        self.obj_mut(x).exile_if_dies = Some((zcc, self.turn));
                    }
                }
            }
            W4cDmgchangeEffect::PhaseOutTargets => {
                for k in 0..item.targets.len() {
                    if let Some(x) = Game::slot_object(item, legal, k as u8) {
                        // Something attached to an earlier one went with it.
                        if self.battlefield.contains(&x) {
                            let q = self.obj(x).controller;
                            self.phase_out(x, q);
                        }
                    }
                }
            }
            W4cDmgchangeEffect::GrantedMelee => {
                // `amount` is the creature's zone-change count as it attacked.
                let Some(x) = item.extra.filter(|&x| self.obj(x).zcc as i32 == item.amount) else {
                    return;
                };
                let n = self.mppd_players_attacked(|g, a| g.obj(a).controller == p).len() as i32;
                if n > 0 && self.obj(x).zone == Zone::Battlefield {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: n,
                        toughness: n,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cDmgchangeEffect::ExchangePowerUntilEndOfCombat(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let there = |id: ObjId| self.obj(id).zone == Zone::Battlefield;
                if self.combat.is_none() || !self.still_same_source(item) || !there(src) || !there(x) {
                    return; // no exchange unless both can (CR 701.12a)
                }
                let (a, b) = (self.power(src), self.power(x));
                for (id, power) in [(src, b), (x, a)] {
                    let e = SetPower {
                        id,
                        zcc: self.obj(id).zcc,
                        power,
                        set_before: self.w4dc_times_set(id),
                    };
                    self.w4dc.powers.push(e);
                }
            }
            W4cDmgchangeEffect::ReflexiveNonlandManaValue(n) => {
                let Some(c) = self.t8.last_discarded.take() else {
                    return; // nothing was discarded this way
                };
                if self.def_of(c).types.land {
                    return;
                }
                let amount = self.w4c_dmgmod_mana_value(c) as i32;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    amount,
                    ..Game::casting(src, p)
                });
                self.w4cct_apart(src, n); // reflexive
            }
            W4cDmgchangeEffect::DiscardLandsForCountersAndCards => {
                self.w4dc.chosen.clear();
                self.w4dc_ask(p, src);
            }
        }
    }

    fn w4dc_sweep(&mut self, src: ObjId, n: i32, f: impl Fn(&Game, ObjId) -> bool) {
        let each: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature && f(self, x))
            .collect();
        for x in each {
            self.deal_damage(src, Target::Object(x), n);
        }
    }

    // ---- questions ----

    /// Asks for a land card to discard, or goes on if there's none left.
    fn w4dc_ask(&mut self, p: PlayerId, source: ObjId) {
        if self.w4dc_legal(p).len() < 2 {
            return self.w4dc_discard(p, source);
        }
        let why = LpPbWhy::W4cDmgchangePick(W4cDmgchangeAsk::DiscardLands);
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why,
            },
        );
    }

    pub(super) fn w4dc_legal(&self, p: PlayerId) -> Vec<Action> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|c| self.def_of(*c).types.land && !self.w4dc.chosen.contains(c))
            .map(Action::Discard)
            .chain(std::iter::once(Action::No))
            .collect()
    }

    pub(super) fn w4dc_decide(&mut self, source: ObjId, p: PlayerId, a: Action) {
        if let Action::Discard(c) = a {
            self.w4dc.chosen.push(c);
            self.w4dc_ask(p, source);
        } else {
            self.w4dc_discard(p, source);
        }
    }

    /// The chosen land cards are discarded; then the counters and the cards.
    fn w4dc_discard(&mut self, p: PlayerId, source: ObjId) {
        let cards = std::mem::take(&mut self.w4dc.chosen);
        for &c in &cards {
            self.move_to(c, Zone::Graveyard);
        }
        let item = self.resolving.as_ref().map(|r| r.item.clone());
        let same = item.is_some_and(|i| self.still_same_source(&i));
        if !cards.is_empty() && same && self.obj(source).zone == Zone::Battlefield {
            self.add_counters(source, cards.len() as i32);
        }
        for _ in &cards {
            self.draw(p);
        }
    }
}
