//! Push 4 core piece "dmgtrig2": more damage triggers ([`W4cDmgtrig2When`]), excess damage, skulk until
//! end of turn, and what their cards do ([`W4cDmgtrig2Effect`]). The triggers on damage that isn't only
//! combat damage are `DmgTrig`'s (game/w4c_dmgtrig.rs).
//!
//! Gate: [`W4cDmgtrig2State::on`], set only when a card with `ZonesExt::w4c_dmgtrig2` exists in the
//! game; it turns the dmgtrig piece on too, whose record of the permanents that left is read here.
//!
//! Combat damage triggers are gathered once all the damage of the step is dealt (CR 510.3a), from the
//! damage events, so prevented and redirected damage is right. The item of these triggers: `amount` is
//! the damage, `about` the damaged player, `extra` the creature that dealt it (with its zone-change
//! count in `division`, as for `DmgTrig`).
//!
//! Excess damage (CR 120.10) is damage beyond lethal, with the damage already marked; one damage from a
//! source with deathtouch is lethal. It's worked out as each damage is dealt.

use super::*;

/// Which creatures a [`W4cDmgtrig2When::HitsYourOpponent`] watches, whoever controls them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hitters {
    Goaded,
    Skulk,
}

/// This piece's triggers ([`When::LaneW4cDmgtrig2`]), all on combat damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgtrig2When {
    /// "Whenever a creature deals combat damage to its owner", once for each creature.
    CreatureHitsItsOwner,
    /// "Whenever a [goaded creature] deals combat damage to one of your opponents", once for each
    /// creature. `one_or_more`: once for each player damaged (CR 603.2c), with no creature in `extra`.
    HitsYourOpponent { which: Hitters, one_or_more: bool },
    /// "Whenever equipped creature deals combat damage", to anything, once with all of it.
    AttachedDeals,
    /// "Whenever equipped creature deals combat damage to a player." The creature is also the target of
    /// a first slot with `Filter::triggering`.
    AttachedHitsPlayer,
    /// "Whenever this creature deals combat damage to a creature, if that creature was dealt excess
    /// damage this turn": `extra` is the damaged creature.
    ThisHitsCreatureDealtExcess,
}

/// How [`W4cDmgtrig2Effect::ExcessThen`] deals its damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExcessDeal {
    /// The source deals `n` damage to the target in the slot.
    Damage { slot: u8, n: i32 },
    /// The same, `n` the number of colors of mana spent to cast this spell.
    Converge { slot: u8 },
    /// The creature in slot 0 deals damage equal to its power to the one in slot 1.
    Bite,
    /// The creatures in slots 0 and 1 fight; the excess is what the one in slot 1 is dealt.
    Fight,
}

/// This piece's effects ([`Effect::LaneW4cDmgtrig2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgtrig2Effect {
    /// Deals the damage. If excess damage was dealt to a permanent this way, does `then` with that much
    /// as the amount and X.
    ExcessThen {
        deal: ExcessDeal,
        then: &'static [Effect],
    },
    /// Does the effect with the excess damage dealt this turn to the creature the trigger is about as
    /// the amount.
    WithExcessOfThat(&'static Effect),
    /// "If the result [the amount] is greater than the damage dealt [X] or the result is `or`, double
    /// the number of +1/+1 counters on that creature."
    DoubleCountersIfRollBeats { or: i32 },
    /// The creature in the slot gains skulk until end of turn.
    GrantSkulk(u8),
    /// Until end of turn, permanents your opponents control gain "When this permanent deals damage to
    /// [you], sacrifice this permanent. You lose 2 life." (Hellish Rebuke)
    Rebuke,
    /// The first sentence of that ability.
    RebukeSacrifice,
    /// "Until end of turn, you don't lose unspent red mana as steps and phases end."
    KeepRedMana,
    /// "When you do": the source's trigger `n` (a `When::Never` one), about the same player.
    ReflexiveAboutThatPlayer(u8),
    /// "Target creature [slot 0] deals X damage to any other target [slot 1] and X damage to itself,
    /// where X is its power." (Self-Destruct)
    PowerToOtherAndItself,
}

/// A permanent with the ability Hellish Rebuke gave it.
#[derive(Clone, Copy, Debug)]
pub struct Rebuked {
    pub id: ObjId,
    pub zcc: u32,
    pub caster: PlayerId,
    pub turn: u32,
}

/// What an Aura or Equipment that left was attached to, each with its zone-change count.
#[derive(Clone, Copy, Debug)]
pub struct LastHost {
    pub id: ObjId,
    pub zcc: u32,
    pub host: (ObjId, u32),
}

/// The combat damage a creature has been dealt so far in one combat damage step. It's all dealt at once
/// (CR 510.2), so its excess is that of the sources together (CR 120.10), whatever their order here.
#[derive(Clone, Copy, Debug)]
pub struct StepHit {
    /// The creature, with its zone-change count.
    pub id: ObjId,
    pub zcc: u32,
    /// How much would have been lethal before the step.
    pub left: i32,
    pub total: i32,
    /// A source with deathtouch dealt some of it: then 1 is lethal (CR 120.4a, 702.2c).
    pub deathtouch: bool,
    /// The excess already noted.
    pub noted: i32,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDmgtrig2State {
    /// A card with a piece of this module has been in this game (any zone, either face).
    pub on: bool,
    /// Excess damage dealt to each permanent (id, zcc) in `excess_turn`.
    pub excess: Vec<(ObjId, u32, i32)>,
    pub excess_turn: u32,
    /// Excess damage dealt since an `ExcessThen` began: source, permanent, how much.
    pub dealt: Vec<(ObjId, ObjId, i32)>,
    /// The creatures dealt combat damage in this combat damage step.
    pub step: Vec<StepHit>,
    /// The battle an `ExcessThen` is about to damage, with its defense.
    pub battle: Option<(ObjId, i32)>,
    /// Creatures with skulk until the end of a turn (id, zcc, turn).
    pub skulk: Vec<(ObjId, u32, u32)>,
    pub rebuked: Vec<Rebuked>,
    /// Who keeps unspent red mana until the end of which turn.
    pub keeps_red: Vec<(PlayerId, u32)>,
    pub hosts: Vec<LastHost>,
}

/// The number of Hellish Rebuke's granted trigger, which no definition lists.
///
/// Two lanes with the same number would run each other's effects, and git doesn't show that as a
/// conflict. The numbers in use: 1 << 24 (lp_p.rs) and 1 << 25 (w3c_f.rs), live; 1 << 26 p1;
/// 1 << 27 and 1 << 28 trig3; 1 << 29 dmgdies; 1 << 30 copy2; 1 << 31 dmgtrig2, this one;
/// (1 << 31) + 1 attack2. Several of them count up from theirs.
const REBUKE_TRIGGER: usize = 1 << 31;

/// Whether trigger `n` is one no definition lists, whose ability is in `Game::trigger_snapshots`: it
/// stays when a copied, melded or transformed source that leaves is its own card again (`move_to`). Such
/// a number exists only in games with the piece on. Other places that read `triggers[n]` see only
/// triggers their own `fire` has just added.
pub(super) fn unlisted(n: usize) -> bool {
    n == REBUKE_TRIGGER || w4c_trig3::UNLISTED.contains(&n)
}

fn is_red(m: &ManaSource) -> bool {
    *m == ManaSource::of(&[crate::Color::Red])
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`).
    pub(super) fn w4c_dmgtrig2_note_def(&mut self, def: usize) {
        if !self.w4c_dmgtrig2.on {
            let d = &self.defs[def];
            if d.zones.w4c_dmgtrig2 || d.back.as_deref().is_some_and(|b| b.zones.w4c_dmgtrig2) {
                self.w4c_dmgtrig2.on = true;
                self.w4c_dmgtrig.on = true;
            }
        }
    }

    /// `id` is about to leave the battlefield: what it's attached to.
    pub(super) fn w4c_dmgtrig2_leaving(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        if let Some(host) = self.obj(id).attached_to {
            let hosts = &mut self.w4c_dmgtrig2.hosts;
            if hosts.len() >= 64 {
                hosts.remove(0);
            }
            hosts.push(LastHost { id, zcc, host });
        }
    }

    /// What the source of `item` is attached to, or last was if it has left.
    pub(super) fn w4c_dmgtrig2_host(&self, item: &StackItem) -> Option<(ObjId, u32)> {
        let src = item.source;
        if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
            return self.obj(src).attached_to;
        }
        let mut hosts = self.w4c_dmgtrig2.hosts.iter().rev();
        hosts
            .find(|h| h.id == src && item.source_zcc.is_none_or(|z| z == h.zcc))
            .map(|h| h.host)
    }

    /// "Any other target" than the enchanted creature (Pain for All) or the first target
    /// (Self-Destruct): whether `x` is the one `item` can't have in a slot with filter `f`.
    pub(super) fn w4c_dmgtrig2_not_other(&self, item: &StackItem, f: &Filter, x: ObjId) -> bool {
        use super::w4c_dmgtrig::W4cDmgtrigEffect::HostsPowerTo;
        if f.any_permanent || !f.players {
            return false; // not "any target"
        }
        let has = |want: fn(&Effect) -> bool| self.ability_of(item).effects.iter().any(want);
        match item.kind {
            StackKind::Trigger(_) => {
                has(|e| matches!(e, Effect::LaneW4cDmgtrig(HostsPowerTo(_))))
                    && self
                        .w4c_dmgtrig2_host(item)
                        .is_some_and(|h| h == (x, self.obj(x).zcc))
            }
            StackKind::Spell | StackKind::SpellCopy => {
                has(|e| {
                    matches!(
                        e,
                        Effect::LaneW4cDmgtrig2(W4cDmgtrig2Effect::PowerToOtherAndItself)
                    )
                }) && matches!(item.targets.first(), Some(&Chosen::Object(first, _)) if first == x)
            }
            _ => false,
        }
    }

    /// `source` has dealt `amount` damage to `target`, after everything that changes it.
    pub(super) fn w4c_dmgtrig2_dealt(&mut self, source: ObjId, target: Target, amount: i32) {
        if amount <= 0 {
            return;
        }
        match target {
            Target::Object(id) => self.w4c_dmgtrig2_note_excess(source, id, amount),
            Target::Player(q) => self.w4c_dmgtrig2_rebuked_hit(source, q),
        }
    }

    fn w4c_dmgtrig2_note_excess(&mut self, source: ObjId, id: ObjId, amount: i32) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let types = self.types_of(id);
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        // How much more it could have taken before this damage. Marked damage and -1/-1 counters
        // (wither) lower `left` alike.
        let excess = if types.creature {
            let left = self.toughness(id) - self.obj(id).damage + amount;
            let deathtouch = self.keywords(source).has(Keywords::DEATHTOUCH);
            let mut hit = StepHit {
                id,
                zcc,
                left,
                total: 0,
                deathtouch: false,
                noted: 0,
            };
            if self.in_combat_damage {
                let step = &mut self.w4c_dmgtrig2.step;
                if let Some(i) = step.iter().position(|h| (h.id, h.zcc) == (id, zcc)) {
                    hit = step.swap_remove(i);
                }
            }
            hit.total += amount;
            hit.deathtouch |= deathtouch;
            let lethal = if hit.deathtouch { hit.left.min(1) } else { hit.left };
            let more = (hit.total - lethal.max(0)).max(0) - hit.noted;
            hit.noted += more;
            if self.in_combat_damage {
                self.w4c_dmgtrig2.step.push(hit);
            }
            more
        } else if types.planeswalker {
            amount - (self.obj(id).loyalty + amount).max(0)
        } else if types.battle {
            match self.w4c_dmgtrig2.battle.take() {
                Some((b, defense)) if b == id => amount - defense.max(0),
                _ => return,
            }
        } else {
            return;
        };
        if excess <= 0 {
            return;
        }
        let st = &mut self.w4c_dmgtrig2;
        if st.excess_turn != turn {
            st.excess_turn = turn;
            st.excess.clear();
            st.dealt.clear();
        }
        st.dealt.push((source, id, excess));
        match st.excess.iter_mut().find(|e| (e.0, e.1) == (id, zcc)) {
            Some(e) => e.2 = e.2.saturating_add(excess),
            None => st.excess.push((id, zcc, excess)),
        }
    }

    /// The excess damage dealt this turn to the permanent `id` with zone-change count `zcc`.
    fn w4c_dmgtrig2_excess_of(&self, id: ObjId, zcc: u32) -> i32 {
        let st = &self.w4c_dmgtrig2;
        let mut excess = st.excess.iter().filter(|_| st.excess_turn == self.turn);
        excess.find(|e| (e.0, e.1) == (id, zcc)).map_or(0, |e| e.2)
    }

    /// `source` dealt damage to player `q`: the abilities Hellish Rebuke gave it.
    fn w4c_dmgtrig2_rebuked_hit(&mut self, source: ObjId, q: PlayerId) {
        let (zone, zcc, turn) = (self.obj(source).zone, self.obj(source).zcc, self.turn);
        if zone != Zone::Battlefield || self.w4c_dmgtrig.by_old_object || self.w4c_dmgtrig2.rebuked.is_empty()
        {
            return;
        }
        // An ability whose source has left and come back isn't this permanent's.
        let old = (self.resolving.as_ref())
            .is_some_and(|r| r.item.source == source && !self.still_same_source(&r.item));
        let times = (self.w4c_dmgtrig2.rebuked.iter())
            .filter(|r| (r.id, r.zcc, r.caster, r.turn) == (source, zcc, q, turn))
            .count();
        if times == 0 || old || self.lost_abilities(source) {
            return;
        }
        let ability = Ability::new(
            vec![],
            vec![
                Effect::LaneW4cDmgtrig2(W4cDmgtrig2Effect::RebukeSacrifice),
                Effect::LoseLife { who: Who::You, n: 2 },
            ],
        );
        self.trigger_snapshots
            .retain(|e| !(e.0 == source && e.2 == REBUKE_TRIGGER && e.1 == zcc));
        self.trigger_snapshots
            .push((source, zcc, REBUKE_TRIGGER, ability));
        for _ in 0..times {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(REBUKE_TRIGGER),
                source_zcc: Some(zcc),
                about: Some(q),
                ..Game::casting(source, self.obj(source).controller)
            });
        }
    }

    /// Whether the creature has skulk (CR 702.118).
    /// Merge note: lanes restrict and atktrig have their own skulk. Once they're on the same branch, this
    /// must also ask `Game::w4rs_has_skulk` (game/w4c_restrict.rs) and `W4cAtktrigExt::skulk` of the
    /// creature's definition, `lp_pb.w4c_atktrig.skulk` (game/w4c_atktrig.rs).
    pub(super) fn w4c_dmgtrig2_has_skulk(&self, id: ObjId) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.w4c_dmgtrig2.skulk.contains(&(id, zcc, turn))
    }

    /// Skulk: `attacker` can't be blocked by creatures with greater power.
    pub(super) fn w4c_dmgtrig2_skulks_past(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.w4c_dmgtrig2_has_skulk(attacker) && self.power(blocker) > self.power(attacker)
    }

    /// The combat damage of this step is dealt: `from` is the first of its events.
    pub(super) fn w4c_dmgtrig2_combat_damage(&mut self, from: usize) {
        self.w4c_dmgtrig2.step.clear();
        // Who hit what, each pair once.
        let mut hits: Vec<(ObjId, Target, i32)> = Vec::new();
        for e in &self.events[from..] {
            let Event::Damage {
                source,
                target,
                amount,
            } = *e
            else {
                continue;
            };
            if amount <= 0 || self.obj(source).zone != Zone::Battlefield {
                continue;
            }
            match hits.iter_mut().find(|h| (h.0, h.1) == (source, target)) {
                Some(h) => h.2 += amount,
                None => hits.push((source, target, amount)),
            }
        }
        if hits.is_empty() {
            return;
        }
        // The holder, its trigger, the player and the creature it's about, and the damage.
        let mut fired: Vec<(ObjId, usize, Option<PlayerId>, Option<ObjId>, i32)> = Vec::new();
        for &x in &self.battlefield {
            for (n, tr) in self.def_of(x).triggers.iter().enumerate() {
                let When::LaneW4cDmgtrig2(when) = tr.when else {
                    continue;
                };
                if self.lost_abilities(x) {
                    continue;
                }
                let you = self.obj(x).controller;
                let zcc_now = |c: ObjId| (c, self.obj(c).zcc);
                let begin = fired.len();
                for &(s, target, amount) in &hits {
                    let on_host = self.obj(x).attached_to == Some(zcc_now(s));
                    match (when, target) {
                        (W4cDmgtrig2When::CreatureHitsItsOwner, Target::Player(q)) => {
                            if self.types_of(s).creature && self.obj(s).owner == q {
                                fired.push((x, n, Some(q), Some(s), amount));
                            }
                        }
                        (W4cDmgtrig2When::HitsYourOpponent { which, one_or_more }, Target::Player(q)) => {
                            let watched = self.types_of(s).creature
                                && q != you
                                && match which {
                                    Hitters::Goaded => self.is_goaded(s),
                                    Hitters::Skulk => self.w4c_dmgtrig2_has_skulk(s),
                                };
                            if !watched {
                                continue;
                            }
                            let known = fired[begin..].iter_mut().find(|f| one_or_more && f.2 == Some(q));
                            match known {
                                Some(f) => f.4 += amount,
                                None => fired.push((x, n, Some(q), Some(s).filter(|_| !one_or_more), amount)),
                            }
                        }
                        (W4cDmgtrig2When::AttachedDeals, _) if on_host => match fired[begin..].first_mut() {
                            Some(f) => f.4 += amount,
                            None => fired.push((x, n, None, Some(s), amount)),
                        },
                        (W4cDmgtrig2When::AttachedHitsPlayer, Target::Player(q)) if on_host => {
                            fired.push((x, n, Some(q), Some(s), amount));
                        }
                        (W4cDmgtrig2When::ThisHitsCreatureDealtExcess, Target::Object(c)) if s == x => {
                            if self.types_of(c).creature
                                && self.w4c_dmgtrig2_excess_of(c, self.obj(c).zcc) > 0
                            {
                                fired.push((x, n, None, Some(c), amount));
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        for (x, n, about, extra, amount) in fired {
            self.w4c_dmgtrig2_fire(x, n, about, extra, amount);
        }
    }

    fn w4c_dmgtrig2_fire(
        &mut self,
        x: ObjId,
        n: usize,
        about: Option<PlayerId>,
        extra: Option<ObjId>,
        amount: i32,
    ) {
        let zcc = self.obj(x).zcc;
        let ability = &self.def_of(x).triggers[n].ability;
        let names_it = ability.targets.first().is_some_and(|f| f.triggering);
        // A copy may be its own card again before the trigger goes on the stack (`push_item`).
        if self.obj(x).printed_def.is_some() {
            let ability = ability.clone();
            self.trigger_snapshots.retain(|e| !(e.0 == x && e.2 == n));
            self.trigger_snapshots.push((x, zcc, n, ability));
        }
        let that = extra.map(|c| (c, self.obj(c).zcc));
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            amount,
            about,
            extra,
            division: that.map_or(Vec::new(), |t| t.1.to_le_bytes().to_vec()),
            targets: that
                .filter(|_| names_it)
                .map(|t| Chosen::Object(t.0, t.1))
                .into_iter()
                .collect(),
            source_zcc: Some(zcc),
            ..Game::casting(x, self.obj(x).controller)
        });
    }

    /// A step or phase is ending: the red mana each player keeps (CR 500.4).
    pub(super) fn w4c_dmgtrig2_kept_red(&self) -> Vec<(PlayerId, Vec<ManaSource>)> {
        let mut kept = Vec::new();
        for q in 0..self.n_players() {
            if self.w4c_dmgtrig2.keeps_red.contains(&(q, self.turn)) {
                let red = self.players[q].pool.iter().filter(|m| is_red(m)).copied();
                kept.push((q, red.collect()));
            }
        }
        kept
    }

    /// The pools have emptied, and other effects have put back what they keep: the rest of `kept`.
    pub(super) fn w4c_dmgtrig2_restore_red(&mut self, kept: Vec<(PlayerId, Vec<ManaSource>)>) {
        for (q, red) in kept {
            let have = self.players[q].pool.iter().filter(|m| is_red(m)).count();
            self.players[q].pool.extend(red.into_iter().skip(have));
        }
    }

    pub(super) fn w4c_dmgtrig2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDmgtrig2Effect) {
        let (src, p, turn) = (item.source, item.controller, self.turn);
        let that = <[u8; 4]>::try_from(item.division.as_slice())
            .ok()
            .and_then(|z| Some((item.extra?, u32::from_le_bytes(z))));
        let here =
            |g: &Game, (c, zcc): (ObjId, u32)| g.obj(c).zone == Zone::Battlefield && g.obj(c).zcc == zcc;
        match e {
            W4cDmgtrig2Effect::ExcessThen { deal, then } => {
                let excess = self.w4c_dmgtrig2_deal(item, legal, deal);
                if excess > 0 {
                    let item = StackItem {
                        amount: excess,
                        x: excess.min(255) as u8,
                        ..item.clone()
                    };
                    for &e in then {
                        self.run_effect(&item, legal, e);
                    }
                }
            }
            W4cDmgtrig2Effect::WithExcessOfThat(e) => {
                let amount = that.map_or(0, |(c, zcc)| self.w4c_dmgtrig2_excess_of(c, zcc));
                if amount > 0 {
                    let item = StackItem {
                        amount,
                        ..item.clone()
                    };
                    self.run_effect(&item, legal, *e);
                }
            }
            W4cDmgtrig2Effect::DoubleCountersIfRollBeats { or } => {
                if item.amount <= item.x as i32 && item.amount != or {
                    return;
                }
                if let Some((c, _)) = that.filter(|&t| here(self, t)) {
                    let n = self.obj(c).counters;
                    if n > 0 {
                        self.add_counters(c, n); // CR 701.10e: that many more
                    }
                }
            }
            W4cDmgtrig2Effect::GrantSkulk(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(c).zcc;
                    let skulk = &mut self.w4c_dmgtrig2.skulk;
                    skulk.retain(|e| e.2 == turn);
                    skulk.push((c, zcc, turn));
                }
            }
            W4cDmgtrig2Effect::Rebuke => {
                // Only the permanents they control now (CR 611.2c).
                let theirs: Vec<ObjId> = (self.battlefield.iter().copied())
                    .filter(|&x| self.obj(x).controller != p)
                    .collect();
                self.w4c_dmgtrig2.rebuked.retain(|r| r.turn == turn);
                for id in theirs {
                    let zcc = self.obj(id).zcc;
                    self.w4c_dmgtrig2.rebuked.push(Rebuked {
                        id,
                        zcc,
                        caster: p,
                        turn,
                    });
                }
            }
            W4cDmgtrig2Effect::RebukeSacrifice => {
                let o = self.obj(src);
                if o.zone == Zone::Battlefield
                    && o.controller == p
                    && self.still_same_source(item)
                    && !self.cant_be_sacrificed_by(src, p)
                {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                }
            }
            W4cDmgtrig2Effect::KeepRedMana => {
                let keeps = &mut self.w4c_dmgtrig2.keeps_red;
                keeps.retain(|k| k.1 == turn);
                keeps.push((p, turn));
            }
            W4cDmgtrig2Effect::PowerToOtherAndItself => {
                let Some(c) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                let n = self.power(c);
                if n <= 0 {
                    return;
                }
                if legal.get(1).copied().unwrap_or(false) {
                    let other = match item.targets[1] {
                        Chosen::Player(q) => Target::Player(q),
                        Chosen::Object(id, _) => Target::Object(id),
                    };
                    self.deal_damage(c, other, n);
                }
                self.deal_damage(c, Target::Object(c), n);
            }
            W4cDmgtrig2Effect::ReflexiveAboutThatPlayer(n) => {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n as usize),
                    about: item.about,
                    source_zcc: item.source_zcc,
                    ..Game::casting(src, p)
                });
            }
        }
    }

    /// Deals the damage and says how much excess damage it dealt to a permanent.
    fn w4c_dmgtrig2_deal(&mut self, item: &StackItem, legal: &[bool], deal: ExcessDeal) -> i32 {
        let src = item.source;
        self.w4c_dmgtrig2.dealt.clear();
        // The one dealing the damage, and the only recipient that counts if the card names it.
        let (dealer, only) = match deal {
            ExcessDeal::Damage { slot, .. } | ExcessDeal::Converge { slot } => {
                let n = match deal {
                    ExcessDeal::Damage { n, .. } => n,
                    _ => self.lppa_converge(src) as i32,
                };
                if !legal.get(slot as usize).copied().unwrap_or(false) || n <= 0 {
                    return 0;
                }
                let target = match item.targets[slot as usize] {
                    Chosen::Player(q) => Target::Player(q),
                    Chosen::Object(id, _) => Target::Object(id),
                };
                if let Target::Object(id) = target {
                    self.w4c_dmgtrig2.battle = Some((id, self.obj(id).defense));
                }
                self.deal_damage(src, target, n);
                self.w4c_dmgtrig2.battle = None;
                let that = match (deal, target) {
                    (ExcessDeal::Converge { .. }, Target::Object(id)) => Some(id),
                    _ => None,
                };
                (src, that)
            }
            ExcessDeal::Bite | ExcessDeal::Fight => {
                let (Some(a), Some(b)) = (
                    Game::slot_object(item, legal, 0),
                    Game::slot_object(item, legal, 1),
                ) else {
                    return 0;
                };
                if deal == ExcessDeal::Fight {
                    self.run_effect(item, legal, Effect::FightBetween { a: 0, b: 1 });
                    (a, Some(b))
                } else {
                    self.run_effect(item, legal, Effect::Bite { from: 0, to: 1 });
                    (a, None)
                }
            }
        };
        (self.w4c_dmgtrig2.dealt.iter())
            .filter(|d| d.0 == dealer && only.is_none_or(|c| d.1 == c))
            .map(|d| d.2)
            .sum()
    }
}
