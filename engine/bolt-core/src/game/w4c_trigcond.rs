//! Cards push 4, core lane trigcond: triggers that know which object or player caused them, or how
//! many, with attack, cast and commander conditions. Every hook sits behind `W4cTrigcondState::on`,
//! set by `Game::w4ctc_note_def` when a card with one of this lane's triggers is added to the game.
//!
//! **The record**, the same for every trigger here:
//! - `StackItem::extra`: the object that caused it, "it" / "that creature" / "that spell";
//! - `StackItem::amount`: that object's zone-change count, so "it" is only ever that object;
//! - `StackItem::about`: the player the event is about (attacked, attacking, casting, or the last
//!   controller of what died).
//!
//! "Those creatures" are read from [`W4cTrigcondState::attacks`], the latest declaration of
//! attackers: a trigger from a declaration resolves in that same combat.
//!
//! **History.** What became tapped, who dealt damage to what and what was cast this turn is recorded
//! from the start of the game, so events from before the watching card entered count.
//!
//! **Intervening "if" clauses** (CR 603.4) about the event itself ("if it's the first time", "if
//! [this] dealt damage to it this turn") can't stop being true, so they're checked as it triggers;
//! those about the game are a [`W4cTrigcondCondition`], checked again on resolution.

use super::*;

/// This lane's trigger events ([`When::W4cTrigcond`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrigcondWhen {
    /// "Whenever a creature you control becomes tapped during your turn, if it's the first time that
    /// creature has become tapped this turn".
    YourCreatureFirstTappedOnYourTurn,
    /// "Whenever equipped / enchanted creature becomes tapped", and with `or_damaged`, "or is dealt
    /// damage".
    AttachedTapped { or_damaged: bool },
    /// "Whenever a creature dealt damage by this creature this turn dies"; with `opponents`, "a
    /// creature an opponent controls". The source may leave in the same event (CR 603.10a).
    DamagedByThisDies { opponents: bool },
    /// "Whenever a creature (with flying) attacks you": you, not your planeswalkers or battles.
    AttacksYou { flying: bool },
    /// "Whenever one or more creatures attack you".
    AttackedYou,
    /// "Whenever you attack with exactly N creatures".
    YouAttackWithExactly(u8),
    /// "Whenever this attacks a player who has more life than you".
    ThisAttacksPlayerWithMoreLife,
    /// "Whenever you attack with your commander": the one you own, once for two partners.
    YouAttackWithYourCommander,
    /// "Whenever your commander enters": the one you own, whoever controls it.
    YourCommanderEnters,
    /// "Whenever a [subtype] you control becomes blocked".
    YoursBecomesBlocked(&'static str),
    /// "Whenever you cast your Nth [kind] spell each turn".
    YouCastNth { what: W4cTrigcondSpell, nth: u8 },
    /// Set up by another ability of the source; never triggers by itself.
    Delayed,
}

/// Which spells [`W4cTrigcondWhen::YouCastNth`] counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrigcondSpell {
    Noncreature,
    /// "Instant, sorcery, or [subtype] spell".
    InstantSorceryOr(&'static str),
}

/// This lane's conditions about the game ([`Condition::W4cTrigcond`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrigcondCondition {
    /// "If you control an artifact with mana value N or greater".
    ControlArtifactWithManaValue(u8),
}

/// This lane's effects ([`Effect::LaneW4cTrigcond`]). "It" is the object the trigger is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrigcondEffect {
    UntapIt,
    DestroyIt,
    /// Put N +1/+1 counters on it.
    CountersOnIt(u8),
    /// Put a +1/+1 counter on it for each creature blocking it.
    CounterOnItPerBlocker,
    /// It deals N damage to each opponent.
    ItDamagesEachOpponent(u8),
    /// The source deals damage equal to its power to it.
    ThisDamagesItByPower,
    /// The creature in the slot gains these and gets +X/+0 until end of turn, X the source's power.
    SlotGainsAndGetsThisPower {
        slot: u8,
        keywords: Keywords,
    },
    /// The source deals damage equal to its power to the creature in the slot; that creature deals
    /// damage equal to its power to the source.
    TradePowerWithSlot(u8),
    /// The creatures declared as attackers gain these until end of turn.
    AttackersGain(Keywords),
    /// Whenever one of those creatures deals combat damage to a player this combat, the source's
    /// trigger number `trigger`, about it.
    WatchAttackersHits {
        trigger: u8,
    },
    /// The creatures that attacked you get +P/+T until end of turn.
    YourAttackersGet {
        power: i32,
        toughness: i32,
    },
    /// Other creatures you control attacking the player it's about get +P/+T until end of turn.
    OthersAttackingThatPlayerGet {
        power: i32,
        toughness: i32,
    },
    /// Until your next turn, whenever a creature becomes tapped, the source's trigger number
    /// `trigger`, about it.
    WatchTapsUntilYourNextTurn {
        trigger: u8,
    },
    /// Lady Loki: exile that spell, then exile cards from the top of your library until you exile a
    /// nonland card; damage to each opponent equal to the difference of their mana values; you may
    /// cast that card without paying its mana cost.
    ExileItForNextNonland,
}

/// One creature declared as an attacker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cTrigcondAttack {
    pub creature: ObjId,
    pub zcc: u32,
    /// The player it attacks; none for a planeswalker or battle.
    pub player: Option<PlayerId>,
}

/// A spell cast this turn, as it was cast.
#[derive(Clone, Debug)]
pub struct W4cTrigcondCast {
    pub by: PlayerId,
    pub card: ObjId,
    pub zcc: u32,
    pub types: Types,
    /// Those of [`W4cTrigcondState::subtypes`] it had.
    pub subtypes: Vec<&'static str>,
    pub mana_value: u32,
}

/// "Whenever that creature deals combat damage to a player this combat".
#[derive(Clone, Debug)]
pub struct W4cTrigcondHit {
    creature: ObjId,
    zcc: u32,
    watch: W4cTrigcondKept,
    combat: (u32, u8),
}

/// A trigger that may still trigger once its source has left. The ability is kept as it was: a copy
/// that left is its own card again, without it.
#[derive(Clone, Debug)]
pub struct W4cTrigcondKept {
    source: ObjId,
    /// The source's zone-change count while it had the ability.
    zcc: u32,
    trigger: usize,
    controller: PlayerId,
    ability: Ability,
}

#[derive(Clone, Debug, Default)]
pub struct W4cTrigcondState {
    /// A card with one of this lane's triggers is in the game.
    pub on: bool,
    /// The turn `tapped`, `damaged` and `casts` are of.
    turn: u32,
    /// The permanents that became tapped this turn, with their zone-change counts.
    pub tapped: Vec<(ObjId, u32)>,
    /// (source, its zone-change count, what it dealt damage to, that one's) this turn.
    pub damaged: Vec<(ObjId, u32, ObjId, u32)>,
    pub casts: Vec<W4cTrigcondCast>,
    /// The subtypes the cast triggers in the game ask about.
    subtypes: Vec<&'static str>,
    /// The latest declaration of attackers.
    pub attacks: Vec<W4cTrigcondAttack>,
    /// The latest declaration of blockers: (blocker, its zone-change count, attacker).
    blocks: Vec<(ObjId, u32, ObjId)>,
    /// Watchers of [`W4cTrigcondWhen::DamagedByThisDies`] that left in the current event, with
    /// whether they watch only opponents' creatures.
    left: Vec<(W4cTrigcondKept, bool)>,
    hits: Vec<W4cTrigcondHit>,
    /// "Until your next turn, whenever a creature becomes tapped": until the controller's next turn
    /// begins, whatever turns are added or skipped before it.
    taps: Vec<W4cTrigcondKept>,
    /// Triggers of a copy that is leaving, while its other ones are dropped.
    kept: Vec<StackItem>,
}

/// An ability that watches: its source, that one's controller, the trigger's index, its event.
type Watcher = (ObjId, PlayerId, usize, W4cTrigcondWhen);

impl Game {
    pub(super) fn w4ctc_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let mut subs = Vec::new();
        let mut on = false;
        for t in d.triggers.iter().chain(d.back.iter().flat_map(|b| &b.triggers)) {
            if let When::W4cTrigcond(w) = t.when {
                on = true;
                if let W4cTrigcondWhen::YouCastNth {
                    what: W4cTrigcondSpell::InstantSorceryOr(s),
                    ..
                } = w
                {
                    subs.push(s);
                }
            }
        }
        self.w4ctc.on |= on;
        for s in subs {
            if !self.w4ctc.subtypes.contains(&s) {
                self.w4ctc.subtypes.push(s);
            }
        }
    }

    /// Every trigger of this lane on the battlefield.
    fn w4ctc_watchers(&self) -> Vec<Watcher> {
        let mut v = Vec::new();
        for q in self.seats() {
            for x in self.permanents(q) {
                let triggers = &self.def_of(x).triggers;
                if !triggers.iter().any(|t| matches!(t.when, When::W4cTrigcond(_))) || self.lost_abilities(x)
                {
                    continue;
                }
                for (n, t) in triggers.iter().enumerate() {
                    if let When::W4cTrigcond(w) = t.when {
                        v.push((x, q, n, w));
                    }
                }
            }
        }
        v
    }

    /// Trigger `n` of `x`, as it is now, for `p`.
    fn w4ctc_keep(&self, x: ObjId, p: PlayerId, n: usize) -> Option<W4cTrigcondKept> {
        let t = self.def_of(x).triggers.get(n)?;
        Some(W4cTrigcondKept {
            source: x,
            zcc: self.obj(x).zcc,
            trigger: n,
            controller: p,
            ability: t.ability.clone(),
        })
    }

    /// `x`'s trigger `n`, controlled by `p`, about the object `it` (as it is now) and the player
    /// `about`, if its intervening "if" holds.
    fn w4ctc_push(&mut self, x: ObjId, p: PlayerId, n: usize, it: Option<ObjId>, about: Option<PlayerId>) {
        if let Some(k) = self.w4ctc_keep(x, p, n) {
            self.w4ctc_push_kept(k, it, about);
        }
    }

    /// `w4ctc_push`, for an ability kept from before: its source may have left.
    fn w4ctc_push_kept(&mut self, k: W4cTrigcondKept, it: Option<ObjId>, about: Option<PlayerId>) {
        let (x, p, n) = (k.source, k.controller, k.trigger);
        if self.has_left(p) || !self.condition_holds(&k.ability, p, x) {
            return;
        }
        let mut source_zcc = None;
        if self.obj(x).zcc != k.zcc {
            source_zcc = Some(k.zcc);
            self.w4ctc_snapshot(x, k.zcc, n, k.ability);
        }
        let amount = it.map_or(0, |c| self.obj(c).zcc as i32);
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: it,
            amount,
            about,
            source_zcc,
            ..Game::casting(x, p)
        });
    }

    /// `Game::ability_of` finds trigger `n` of `x` as it was with this zone-change count.
    fn w4ctc_snapshot(&mut self, x: ObjId, zcc: u32, n: usize, ability: Ability) {
        self.trigger_snapshots
            .retain(|e| !(e.0 == x && e.1 == zcc && e.2 == n));
        self.trigger_snapshots.push((x, zcc, n, ability));
    }

    /// The copy `id` has left and is about to be its own card again, which drops its waiting
    /// triggers: this lane's are set apart, each with the ability it had.
    pub(super) fn w4ctc_copy_left(&mut self, id: ObjId) {
        if self.obj(id).printed_def.is_none() {
            return;
        }
        let zcc = self.obj(id).zcc.wrapping_sub(1); // as it was on the battlefield
        let later: Vec<(usize, Ability)> = self
            .def_of(id)
            .triggers
            .iter()
            .enumerate()
            .filter(|(_, t)| t.when == When::W4cTrigcond(W4cTrigcondWhen::Delayed))
            .map(|(n, t)| (n, t.ability.clone()))
            .collect();
        for (n, ability) in later {
            self.w4ctc_snapshot(id, zcc, n, ability); // for `w4ctc_delayed`
        }
        for mut t in std::mem::take(&mut self.triggered) {
            let mine = match t.kind {
                StackKind::Trigger(n) if t.source == id && t.source_zcc.is_none() => self
                    .def_of(id)
                    .triggers
                    .get(n)
                    .filter(|x| matches!(x.when, When::W4cTrigcond(_)))
                    .map(|x| (n, x.ability.clone())),
                _ => None,
            };
            if let Some((n, ability)) = mine {
                t.source_zcc = Some(zcc);
                self.w4ctc_snapshot(id, zcc, n, ability);
                self.w4ctc.kept.push(t);
            } else {
                self.triggered.push(t);
            }
        }
    }

    /// The source's trigger number `trigger`, for the ability `item` to set up. A copy's is the copied
    /// card's, even if it has left.
    fn w4ctc_delayed(&self, item: &StackItem, trigger: u8) -> Option<W4cTrigcondKept> {
        let (x, n) = (item.source, trigger as usize);
        let zcc = item.source_zcc.unwrap_or(self.obj(x).zcc);
        let kept = self
            .trigger_snapshots
            .iter()
            .rev()
            .find(|e| e.0 == x && e.1 == zcc && e.2 == n)
            .map(|e| e.3.clone());
        let ability = kept.or_else(|| self.def_of(x).triggers.get(n).map(|t| t.ability.clone()))?;
        Some(W4cTrigcondKept {
            source: x,
            zcc,
            trigger: n,
            controller: item.controller,
            ability,
        })
    }

    /// Those go on the stack with the others.
    pub(super) fn w4ctc_copy_left_triggers(&mut self) {
        let kept = std::mem::take(&mut self.w4ctc.kept);
        self.triggered.extend(kept);
    }

    /// Yesterday's history goes.
    fn w4ctc_today(&mut self) {
        if self.w4ctc.turn != self.turn {
            self.w4ctc.turn = self.turn;
            self.w4ctc.tapped.clear();
            self.w4ctc.damaged.clear();
            self.w4ctc.casts.clear();
            self.w4ctc.hits.clear();
        }
    }

    // ---- Tapping, damage and deaths ----

    /// The untapped permanent `id` became tapped (one that enters tapped didn't).
    pub(super) fn w4ctc_tapped(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        self.w4ctc_today();
        let me = (id, self.obj(id).zcc);
        let first = !self.w4ctc.tapped.contains(&me);
        if first {
            self.w4ctc.tapped.push(me);
        }
        if !self.types_of(id).creature {
            return;
        }
        let p = self.obj(id).controller;
        for (x, q, n, w) in self.w4ctc_watchers() {
            let fires = match w {
                W4cTrigcondWhen::YourCreatureFirstTappedOnYourTurn => first && q == p && q == self.active,
                W4cTrigcondWhen::AttachedTapped { .. } => self.obj(x).attached_to == Some(me),
                _ => false,
            };
            if fires {
                self.w4ctc_push(x, q, n, Some(id), Some(p));
            }
        }
        for k in self.w4ctc.taps.clone() {
            self.w4ctc_push_kept(k, Some(id), Some(p));
        }
    }

    /// `active`'s turn began: "until your next turn" ends. (Nothing of a player who left triggers.)
    pub(super) fn w4ctc_turn_began(&mut self, active: PlayerId) {
        self.w4ctc.taps.retain(|k| k.controller != active);
    }

    /// `source` dealt damage to `victim`, more than none.
    pub(super) fn w4ctc_damaged(&mut self, source: ObjId, victim: ObjId) {
        if self.obj(victim).zone != Zone::Battlefield {
            return;
        }
        self.w4ctc_today();
        let me = (victim, self.obj(victim).zcc);
        // An ability of a permanent that has left since is that one's, not the new object's (CR 400.7).
        let zcc = self
            .resolving
            .as_ref()
            .filter(|r| r.item.source == source)
            .and_then(|r| r.item.source_zcc)
            .unwrap_or(self.obj(source).zcc);
        let entry = (source, zcc, me.0, me.1);
        if !self.w4ctc.damaged.contains(&entry) {
            self.w4ctc.damaged.push(entry);
        }
        if !self.types_of(victim).creature {
            return;
        }
        let p = self.obj(victim).controller;
        for (x, q, n, w) in self.w4ctc_watchers() {
            if w == (W4cTrigcondWhen::AttachedTapped { or_damaged: true })
                && self.obj(x).attached_to == Some(me)
            {
                self.w4ctc_push(x, q, n, Some(victim), Some(p));
            }
        }
    }

    /// What comes next is another event than what came before.
    pub(super) fn w4ctc_new_event(&mut self) {
        self.w4ctc.left.clear();
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4ctc_leaving(&mut self, id: ObjId) {
        let watches: Vec<(usize, bool)> = self
            .def_of(id)
            .triggers
            .iter()
            .enumerate()
            .filter_map(|(n, t)| match t.when {
                When::W4cTrigcond(W4cTrigcondWhen::DamagedByThisDies { opponents }) => Some((n, opponents)),
                _ => None,
            })
            .collect();
        if watches.is_empty() || self.lost_abilities(id) {
            return;
        }
        let p = self.obj(id).controller;
        for (n, opponents) in watches {
            if let Some(k) = self.w4ctc_keep(id, p, n) {
                self.w4ctc.left.push((k, opponents));
            }
        }
    }

    /// The creature `id`, last controlled by `last`, just died.
    pub(super) fn w4ctc_creature_died(&mut self, id: ObjId, last: PlayerId) {
        self.w4ctc_today();
        let was = self.obj(id).zcc.wrapping_sub(1); // as it was on the battlefield
        let by: Vec<(ObjId, u32)> = self
            .w4ctc
            .damaged
            .iter()
            .filter(|e| e.2 == id && e.3 == was)
            .map(|e| (e.0, e.1))
            .collect();
        if by.is_empty() {
            return;
        }
        let mut who = Vec::new();
        for (x, q, n, w) in self.w4ctc_watchers() {
            if let W4cTrigcondWhen::DamagedByThisDies { opponents } = w {
                who.extend(self.w4ctc_keep(x, q, n).map(|k| (k, opponents)));
            }
        }
        who.extend(self.w4ctc.left.iter().cloned());
        for (k, opponents) in who {
            if by.contains(&(k.source, k.zcc)) && !(opponents && k.controller == last) {
                self.w4ctc_push_kept(k, Some(id), Some(last));
            }
        }
    }

    // ---- Combat ----

    /// All attackers were declared (at least one).
    pub(super) fn w4ctc_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        let attacks: Vec<W4cTrigcondAttack> = attackers
            .into_iter()
            .map(|a| W4cTrigcondAttack {
                creature: a,
                zcc: self.obj(a).zcc,
                player: self.lpo_attacked_player(a),
            })
            .collect();
        self.w4ctc.attacks = attacks.clone();
        self.w4ctc.blocks.clear();
        let active = self.active;
        for (x, q, n, w) in self.w4ctc_watchers() {
            match w {
                W4cTrigcondWhen::AttacksYou { flying } => {
                    for a in attacks.iter().filter(|a| a.player == Some(q)) {
                        if !flying || self.keywords(a.creature).has(Keywords::FLYING) {
                            self.w4ctc_push(x, q, n, Some(a.creature), Some(active));
                        }
                    }
                }
                W4cTrigcondWhen::AttackedYou => {
                    if attacks.iter().any(|a| a.player == Some(q)) {
                        self.w4ctc_push(x, q, n, None, Some(active));
                    }
                }
                W4cTrigcondWhen::YouAttackWithExactly(k) => {
                    if q == active && attacks.len() == k as usize {
                        self.w4ctc_push(x, q, n, None, None);
                    }
                }
                W4cTrigcondWhen::ThisAttacksPlayerWithMoreLife => {
                    let at = attacks.iter().find(|a| a.creature == x).and_then(|a| a.player);
                    if let Some(r) = at.filter(|&r| self.players[r].life > self.players[q].life) {
                        self.w4ctc_push(x, q, n, Some(x), Some(r));
                    }
                }
                W4cTrigcondWhen::YouAttackWithYourCommander => {
                    let mine = attacks
                        .iter()
                        .map(|a| a.creature)
                        .find(|&c| self.is_commander(c) && self.obj(c).owner == q);
                    if q == active && mine.is_some() {
                        self.w4ctc_push(x, q, n, mine, None);
                    }
                }
                _ => {}
            }
        }
    }

    /// Blockers were declared, by every defending player.
    pub(super) fn w4ctc_blocks_declared(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let blocked: Vec<ObjId> = c.attackers.iter().copied().filter(|&a| c.is_blocked(a)).collect();
        let blocks = c.blocks.iter().map(|&(b, a)| (b, self.obj(b).zcc, a)).collect();
        self.w4ctc.blocks = blocks;
        for (x, q, n, w) in self.w4ctc_watchers() {
            let W4cTrigcondWhen::YoursBecomesBlocked(sub) = w else {
                continue;
            };
            for &a in &blocked {
                if self.obj(a).controller == q && self.has_subtype(a, sub) {
                    self.w4ctc_push(x, q, n, Some(a), None);
                }
            }
        }
    }

    /// The attacker `a` dealt combat damage to a player.
    pub(super) fn w4ctc_hit_player(&mut self, a: ObjId) {
        let now = (self.turn, self.combats_this_turn);
        let zcc = self.obj(a).zcc;
        for h in self.w4ctc.hits.clone() {
            if h.creature == a && h.zcc == zcc && h.combat == now {
                self.w4ctc_push_kept(h.watch, Some(a), None);
            }
        }
    }

    // ---- Commanders and spells ----

    /// `id` just entered the battlefield.
    pub(super) fn w4ctc_entered(&mut self, id: ObjId) {
        if !self.is_commander(id) {
            return;
        }
        let owner = self.obj(id).owner;
        for (x, q, n, w) in self.w4ctc_watchers() {
            if w == W4cTrigcondWhen::YourCommanderEnters && q == owner {
                self.w4ctc_push(x, q, n, Some(id), None);
            }
        }
    }

    /// `cards` entered at the same time, moved one by one in this order: each watcher among them also
    /// sees the commanders moved before it (CR 603.6a).
    pub(super) fn w4ctc_entered_together(&mut self, cards: &[ObjId]) {
        for (x, q, n, w) in self.w4ctc_watchers() {
            let at = cards.iter().position(|&c| c == x);
            let (W4cTrigcondWhen::YourCommanderEnters, Some(i)) = (w, at) else {
                continue;
            };
            for &c in &cards[..i] {
                let o = self.obj(c);
                if o.zone == Zone::Battlefield && o.owner == q && self.is_commander(c) {
                    self.w4ctc_push(x, q, n, Some(c), None);
                }
            }
        }
    }

    /// `item` was cast (CR 601.2i), not copied.
    pub(super) fn w4ctc_cast(&mut self, item: &StackItem) {
        self.w4ctc_today();
        let (card, by) = (item.source, item.controller);
        let d = self.def_of(card);
        let omen = d
            .omen
            .as_ref()
            .filter(|_| item.mode == Some(OMEN_MODE) && !d.subsystems.split_card);
        let small = d.mana_ext.prototype.filter(|_| item.alt);
        // The cost of what was cast, the X chosen counted (CR 202.3e).
        let cost = match (omen, small) {
            (Some(o), _) => o.cost,
            (_, Some((cost, ..))) => cost,
            _ => self.cast_mana_cost(item),
        };
        // An Omen or Adventure half has none of the creature's types.
        let whole = omen.is_none() || d.zones.room;
        let subtypes = self.w4ctc.subtypes.iter().copied();
        let cast = W4cTrigcondCast {
            by,
            card,
            zcc: self.obj(card).zcc,
            types: self.w3ck_cast_types(card, item.mode),
            subtypes: subtypes.filter(|s| whole && self.has_subtype(card, s)).collect(),
            mana_value: cost.mana_value() + u32::from(cost.x) * u32::from(item.x),
        };
        self.w4ctc.casts.push(cast.clone());
        for (x, q, n, w) in self.w4ctc_watchers() {
            let W4cTrigcondWhen::YouCastNth { what, nth } = w else {
                continue;
            };
            let count = |c: &&W4cTrigcondCast| c.by == by && Game::w4ctc_is(c, what);
            if q == by
                && Game::w4ctc_is(&cast, what)
                && self.w4ctc.casts.iter().filter(count).count() == nth as usize
            {
                self.w4ctc_push(x, q, n, Some(card), Some(by));
            }
        }
    }

    fn w4ctc_is(c: &W4cTrigcondCast, what: W4cTrigcondSpell) -> bool {
        match what {
            W4cTrigcondSpell::Noncreature => !c.types.creature,
            W4cTrigcondSpell::InstantSorceryOr(s) => {
                c.types.instant || c.types.sorcery || c.subtypes.contains(&s)
            }
        }
    }

    // ---- Conditions and effects ----

    pub(super) fn w4ctc_condition(&self, c: W4cTrigcondCondition, p: PlayerId) -> bool {
        match c {
            W4cTrigcondCondition::ControlArtifactWithManaValue(n) => self
                .permanents(p)
                .any(|x| self.types_of(x).artifact && self.def_of(x).cost.mana_value() >= u32::from(n)),
        }
    }

    /// The object the trigger is about, while it's still that object on the battlefield.
    fn w4ctc_it(&self, item: &StackItem) -> Option<ObjId> {
        item.extra.filter(|&c| {
            let o = self.obj(c);
            o.zone == Zone::Battlefield && o.zcc as i32 == item.amount
        })
    }

    /// The source's power, as it last existed if it left (CR 608.2h); a negative one counts as 0
    /// (CR 107.1b).
    fn w4ctc_power(&self, item: &StackItem) -> i32 {
        let src = item.source;
        let n = if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
            self.power(src)
        } else {
            self.obj(src).last_power
        };
        n.max(0)
    }

    fn w4ctc_until_eot(&mut self, c: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }

    /// The creatures of the latest declaration that `f` takes and that are still on the battlefield.
    fn w4ctc_declared(&self, f: impl Fn(&W4cTrigcondAttack) -> bool) -> Vec<ObjId> {
        self.w4ctc
            .attacks
            .iter()
            .filter(|a| {
                let o = self.obj(a.creature);
                f(a) && o.zone == Zone::Battlefield && o.zcc == a.zcc
            })
            .map(|a| a.creature)
            .collect()
    }

    pub(super) fn w4ctc_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTrigcondEffect) {
        let (p, src) = (item.controller, item.source);
        let it = self.w4ctc_it(item);
        match e {
            W4cTrigcondEffect::UntapIt => {
                if let Some(c) = it {
                    self.untap_by_effect(c);
                }
            }
            W4cTrigcondEffect::DestroyIt => {
                if let Some(c) = it {
                    self.destroy(c);
                }
            }
            W4cTrigcondEffect::CountersOnIt(n) => {
                if let Some(c) = it {
                    self.add_counters(c, i32::from(n));
                }
            }
            W4cTrigcondEffect::CounterOnItPerBlocker => {
                let Some(c) = it else { return };
                // Not `blocks`: one turned face up as a noncreature stays there (game/w4c_facedown.rs).
                let still: Vec<ObjId> = self
                    .combat
                    .as_ref()
                    .map_or(Vec::new(), |k| k.blockers_of(c).collect());
                let blocking = |e: &&(ObjId, u32, ObjId)| {
                    let o = self.obj(e.0);
                    e.2 == c && still.contains(&e.0) && o.zone == Zone::Battlefield && o.zcc == e.1
                };
                let n = self.w4ctc.blocks.iter().filter(blocking).count() as i32;
                if n > 0 {
                    self.add_counters(c, n);
                }
            }
            W4cTrigcondEffect::ItDamagesEachOpponent(n) => {
                if let Some(c) = item.extra {
                    for q in self.opponents(p) {
                        self.deal_damage(c, Target::Player(q), i32::from(n));
                    }
                }
            }
            W4cTrigcondEffect::ThisDamagesItByPower => {
                let n = self.w4ctc_power(item);
                if let (Some(c), true) = (it, n > 0) {
                    self.deal_damage(src, Target::Object(c), n);
                }
            }
            W4cTrigcondEffect::SlotGainsAndGetsThisPower { slot, keywords } => {
                let n = self.w4ctc_power(item);
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w4ctc_until_eot(c, n, 0, keywords);
                }
            }
            W4cTrigcondEffect::TradePowerWithSlot(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let n = self.w4ctc_power(item);
                if n > 0 {
                    self.deal_damage(src, Target::Object(c), n);
                }
                let back = self.power(c);
                if back > 0 && self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.deal_damage(c, Target::Object(src), back);
                }
            }
            W4cTrigcondEffect::AttackersGain(keywords) => {
                for c in self.w4ctc_declared(|_| true) {
                    self.w4ctc_until_eot(c, 0, 0, keywords);
                }
            }
            W4cTrigcondEffect::WatchAttackersHits { trigger } => {
                self.w4ctc_today();
                let Some(watch) = self.w4ctc_delayed(item, trigger) else {
                    return;
                };
                let combat = (self.turn, self.combats_this_turn);
                for c in self.w4ctc_declared(|_| true) {
                    let zcc = self.obj(c).zcc;
                    self.w4ctc.hits.push(W4cTrigcondHit {
                        creature: c,
                        zcc,
                        watch: watch.clone(),
                        combat,
                    });
                }
            }
            W4cTrigcondEffect::YourAttackersGet { power, toughness } => {
                for c in self.w4ctc_declared(|a| a.player == Some(p)) {
                    self.w4ctc_until_eot(c, power, toughness, Keywords::NONE);
                }
            }
            W4cTrigcondEffect::OthersAttackingThatPlayerGet { power, toughness } => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for c in attackers {
                    let o = self.obj(c);
                    // A source that came back is another creature (CR 400.7).
                    let other = c != src || !self.still_same_source(item);
                    if other
                        && o.zone == Zone::Battlefield
                        && o.controller == p
                        && item.about.is_some()
                        && self.lpo_attacked_player(c) == item.about
                    {
                        self.w4ctc_until_eot(c, power, toughness, Keywords::NONE);
                    }
                }
            }
            W4cTrigcondEffect::WatchTapsUntilYourNextTurn { trigger } => {
                let watch = self.w4ctc_delayed(item, trigger);
                self.w4ctc.taps.extend(watch);
            }
            W4cTrigcondEffect::ExileItForNextNonland => self.w4ctc_loki(item),
        }
    }

    fn w4ctc_loki(&mut self, item: &StackItem) {
        let (p, src) = (item.controller, item.source);
        let mut spell_mv = 0;
        if let Some(c) = item.extra {
            // Its mana value as it was on the stack, even if it has left (CR 608.2h).
            let cast = self
                .w4ctc
                .casts
                .iter()
                .find(|k| k.card == c && k.zcc as i32 == item.amount);
            spell_mv = cast.map_or(0, |k| k.mana_value);
            let there = self.obj(c).zone == Zone::Stack && self.obj(c).zcc as i32 == item.amount;
            let at = self
                .items
                .iter()
                .rposition(|i| i.source == c && i.kind == StackKind::Spell);
            if let (true, Some(at)) = (there, at) {
                self.items.remove(at);
                self.move_to(c, Zone::Exile);
            }
        }
        let mut hit = None;
        while let Some(&c) = self.players[p].library.last() {
            self.move_to(c, Zone::Exile);
            if !self.def_of(c).types.land {
                hit = Some(c);
                break;
            }
        }
        let Some(c) = hit else {
            return; // no nonland card: nothing to compare or cast
        };
        let n = spell_mv.abs_diff(self.def_of(c).cost.mana_value()) as i32;
        if n > 0 {
            for q in self.opponents(p) {
                self.deal_damage(src, Target::Player(q), n);
            }
        }
        if self.obj(c).zone == Zone::Exile {
            // Offered as this finishes resolving; not cast, it stays exiled.
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = p;
            self.free_casts_to_hand = false;
        }
    }
}
