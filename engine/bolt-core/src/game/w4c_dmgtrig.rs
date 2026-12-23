//! Push 4 core piece "dmgtrig": triggers on damage that know the amount, the creature and the source.
//! [`DmgTrig`] (as `When::LaneW4cDmgtrig`) says who deals or is dealt the damage;
//! [`W4cDmgtrigEffect`] holds what those triggers do, and "if a creature is dealt damage this way"
//! for the effect that deals it.
//!
//! Gate: [`W4cDmgtrigState::on`], set only when a card with a piece of this module exists in the game.
//! Every hook is behind it, so other games play exactly as before.
//!
//! The one place damage is recorded is the end of `Game::deal_damage`, after every replacement and
//! prevention, for every kind of recipient and way of dealing it (marked, loyalty, defense, wither,
//! infect). Damage that was all prevented or replaced never gets there.
//!
//! One event, one trigger (CR 603.2c, 603.2e): all the damage of one combat damage step is one
//! event, and so is the damage one instruction of a resolving spell or ability deals. The first
//! damage of an event puts the trigger in `Game::triggered`, and the rest of it adds to that
//! trigger's amount. An instruction may be scripted as several effects in a row ("2 damage to that
//! creature and 1 damage to you"), so effects that deal damage right after each other are one event
//! too, unless a source damages a recipient it already damaged in it.
//!
//! The item of these triggers: `amount` is that much damage, `extra` the creature (or permanent) it's
//! about, with that object's zone-change count in `division` (little-endian bytes; these triggers
//! never divide anything), and `source_zcc` the holder's as it triggered.

use super::*;

/// The creature a [`DmgTrig`] watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmgWho {
    /// The permanent with the ability.
    This,
    /// The creature this Aura or Equipment is attached to.
    Attached,
}

/// A trigger on damage, combat or not. The trigger is controlled by the controller of the permanent
/// with the ability, as the damage is dealt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmgTrig {
    /// "Whenever [it] deals damage", to anything (Spirit Link).
    Deals(DmgWho),
    /// "Whenever [it] is dealt damage" (Stuffy Doll, Fiendlash); `first_each_turn`: "for the first time
    /// each turn" (Hercules).
    IsDealt { who: DmgWho, first_each_turn: bool },
    /// "Whenever a permanent deals damage to you" (Dissipation Field), once for each such permanent.
    PermanentDamagesYou,
    /// "Whenever [this] or a creature it's paired with is dealt damage" (Donna Noble), once for each.
    ThisOrPairedIsDealt,
    /// "Whenever [this] deals damage to a creature" (Strax), once for each creature.
    ThisDealsToCreature,
    /// "Whenever a red source you control deals damage to one or more permanents and/or players" (The
    /// Red Terror), once for each source.
    YourRedSourceDeals,
}

/// "Deals `n` damage to [slot]. If a creature is dealt damage this way, ..."
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DamageThen {
    pub slot: u8,
    pub n: i32,
    /// "If a [subtype] is dealt damage this way".
    pub subtype: Option<&'static str>,
    /// Done once if one was, with that creature in slot 0.
    pub then: Effect,
}

/// This piece's effects ([`Effect::LaneW4cDmgtrig`]). "That creature" is the one the trigger is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgtrigEffect {
    /// This creature deals the trigger's amount of damage to the player chosen as it entered
    /// (`ZonesExt::w4c_dmgtrig_choose_player`).
    AmountToChosenPlayer,
    /// That creature deals damage equal to its power, last known if it left (CR 608.2h), to the
    /// player or permanent in the slot.
    ThatCreaturesPowerTo(u8),
    /// This creature deals this much damage to itself.
    ToItself(i32),
    /// Does the effect with that permanent in slot 0, if it's still there.
    WithThatPermanent(&'static Effect),
    DamageThen(&'static DamageThen),
    /// The source deals X damage to each target creature; you create a `def` token for each creature
    /// dealt damage this way (Shellshock).
    DamageXTokenEach {
        def: usize,
    },
    /// The creature in the slot deals damage equal to its power to itself, twice that if it has flying
    /// (Cut Propulsion).
    OwnPowerToItselfTwiceIfFlying(u8),
    /// This creature deals the trigger's amount of damage to the player or permanent in the slot.
    AmountTo(u8),
    /// That creature does, last known if it left.
    ThatCreatureDealsAmountTo(u8),
    /// That creature deals that much damage to each opponent of this ability's controller.
    ThatCreatureDealsAmountToEachOpponent,
    /// The creature this Aura is attached to deals damage equal to its power to the target in the slot,
    /// which can't be that creature ("any other target"), last known if either left.
    HostsPowerTo(u8),
}

/// What a permanent was as it left the battlefield or phased out.
#[derive(Clone, Copy, Debug)]
pub struct LeftPermanent {
    pub id: ObjId,
    /// Its zone-change count on the battlefield.
    pub zcc: u32,
    pub power: i32,
    pub controller: PlayerId,
    pub lifelink: bool,
}

/// A trigger of the damage event going on, at `at` in `Game::triggered`.
#[derive(Clone, Copy, Debug)]
pub struct OpenTrigger {
    pub at: usize,
    pub holder: ObjId,
    pub n: usize,
    pub about: ObjId,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDmgtrigState {
    /// A card with a piece of this module has been in this game (any zone, either face).
    pub on: bool,
    /// Effects run so far by resolving spells and abilities.
    pub steps: u64,
    /// The number of the last damage event.
    pub event: u64,
    /// That event is this combat damage step's.
    pub in_combat: bool,
    /// The step and the resolution (turn, number) of that event's last damage.
    pub at_step: u64,
    pub resolution: (u32, u32),
    /// Who damaged what in it.
    pub pairs: Vec<(ObjId, Target)>,
    pub open: Vec<OpenTrigger>,
    /// The permanents dealt damage this turn (id, zcc), with the event that did it first.
    pub hit: Vec<(ObjId, u32, u64)>,
    pub hit_turn: u32,
    pub left: Vec<LeftPermanent>,
    /// The damage being dealt is by an object that has left (its id may be a new object now).
    pub by_old_object: bool,
    /// Permanents that just entered, for "as this enters, choose a player".
    pub entered: Vec<(ObjId, u32)>,
}

fn uses_piece(d: &crate::card::CardDef) -> bool {
    let ours = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cDmgtrig(_)));
    d.zones.w4c_dmgtrig_choose_player
        || d.triggers
            .iter()
            .any(|t| matches!(t.when, When::LaneW4cDmgtrig(_)) || ours(&t.ability))
        || d.activated.iter().any(|a| ours(&a.ability))
        || d.spell.as_ref().is_some_and(ours)
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gate for a card with
    /// a piece of this module, either face.
    pub(super) fn w4c_dmgtrig_note_def(&mut self, def: usize) {
        if !self.w4c_dmgtrig.on {
            let d = &self.defs[def];
            self.w4c_dmgtrig.on = uses_piece(d) || d.back.as_deref().is_some_and(uses_piece);
        }
        if !self.w4c_dmgmod.on {
            // It asks what a source that has left was: dmgmod remembers that (game/w4c_dmgmod.rs).
            let red = |d: &crate::card::CardDef| {
                let when = When::LaneW4cDmgtrig(DmgTrig::YourRedSourceDeals);
                d.triggers.iter().any(|t| t.when == when)
            };
            let d = &self.defs[def];
            self.w4c_dmgmod.on = red(d) || d.back.as_deref().is_some_and(red);
        }
    }

    /// `id` is about to leave the battlefield (`last_power` is set): remembers what it is.
    pub(super) fn w4c_dmgtrig_leaving(&mut self, id: ObjId) {
        self.w4c_dmgtrig_note_last(id, self.obj(id).last_power);
    }

    /// `id` is about to phase out, with what is attached to it: abilities can't see it then, and use
    /// what it last was (CR 702.26b, 608.2h).
    pub(super) fn w4c_dmgtrig_phasing_out(&mut self, id: ObjId) {
        self.w4c_dmgtrig_note_last(id, self.power(id));
    }

    fn w4c_dmgtrig_note_last(&mut self, id: ObjId, power: i32) {
        let o = self.obj(id);
        let entry = LeftPermanent {
            id,
            zcc: o.zcc,
            power,
            controller: o.controller,
            lifelink: self.keywords(id).has(Keywords::LIFELINK),
        };
        // It may have phased out before.
        let same = |e: &LeftPermanent| (e.id, e.zcc) == (entry.id, entry.zcc);
        self.w4c_dmgtrig.left.retain(|e| !same(e));
        if self.w4c_dmgtrig.left.len() >= 64 {
            // Keep what an ability still waiting or on the stack may ask about.
            let mut left = std::mem::take(&mut self.w4c_dmgtrig.left);
            let resolving = self.resolving.as_ref().map(|r| &r.item);
            let choosing = self.choosing.as_ref().map(|c| &c.item);
            left.retain(|e| {
                self.items
                    .iter()
                    .chain(&self.triggered)
                    .chain(resolving)
                    .chain(choosing)
                    .any(|i| i.source == e.id || i.extra == Some(e.id))
            });
            self.w4c_dmgtrig.left = left;
        }
        self.w4c_dmgtrig.left.push(entry);
    }

    /// A permanent entered the battlefield.
    pub(super) fn w4c_dmgtrig_entered(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        self.w4c_dmgtrig.entered.push((id, zcc));
    }

    /// Before `p` gets priority: "As this creature enters, choose a player", however it entered and
    /// whatever it entered as a copy of. Its controller is asked (`Decision::ChoosePlayer`, answered
    /// through `AfterChoice::MpPaChosenPlayer`, which keeps the player in `mppa.chosen`). True if a
    /// decision is now pending.
    pub(super) fn w4c_dmgtrig_ask_player(&mut self, p: PlayerId) -> bool {
        while !self.w4c_dmgtrig.entered.is_empty() {
            let (x, zcc) = self.w4c_dmgtrig.entered.remove(0);
            let o = self.obj(x);
            let asks =
                o.zcc == zcc && o.zone == Zone::Battlefield && self.def_of(x).zones.w4c_dmgtrig_choose_player;
            if !asks {
                continue;
            }
            let q = self.obj(x).controller;
            self.after_choice = Some((AfterChoice::MpPaChosenPlayer(x, zcc), p));
            let purpose = PlayerPurpose::Player;
            self.ask(q, Decision::ChoosePlayer { purpose });
            return true;
        }
        false
    }

    /// The player chosen as `id` entered as the object with zone-change count `zcc`.
    fn w4c_dmgtrig_chosen(&self, id: ObjId, zcc: u32) -> Option<PlayerId> {
        let mut chosen = self.mppa.chosen.iter();
        chosen.find(|e| e.0 == id && e.1 == zcc).map(|e| e.2)
    }

    /// A combat damage step's damage is about to be dealt: a new event.
    pub(super) fn w4c_dmgtrig_combat_begins(&mut self) {
        self.w4c_dmgtrig.in_combat = false;
    }

    /// Whether this damage is part of the event before it; starts a new event if not.
    fn w4c_dmgtrig_event(&mut self, source: ObjId, target: Target) {
        let resolution = (self.turn, self.resolutions_this_turn);
        let (combat, resolving) = (self.in_combat_damage, self.resolving.is_some());
        let st = &mut self.w4c_dmgtrig;
        let same = if combat {
            st.in_combat
        } else {
            !st.in_combat
                && resolving
                && st.resolution == resolution
                && st.steps <= st.at_step + 1
                && !st.pairs.contains(&(source, target))
        };
        if !same {
            st.event += 1;
            st.open.clear();
            st.pairs.clear();
        }
        st.in_combat = combat;
        st.at_step = st.steps;
        // Damage outside a resolution (a cost, a mana ability) is never joined by later damage.
        st.resolution = if resolving { resolution } else { (0, 0) };
        st.pairs.push((source, target));
    }

    /// `source` has dealt `amount` damage to `target`, after everything that changes it.
    pub(super) fn w4c_dmgtrig_dealt(&mut self, source: ObjId, target: Target, amount: i32) {
        if amount <= 0 {
            return;
        }
        if let Target::Object(id) = target {
            if self.obj(id).zone != Zone::Battlefield {
                return;
            }
        }
        self.w4c_dmgtrig_event(source, target);
        let first = match target {
            Target::Object(id) => self.w4c_dmgtrig_first_hit(id),
            Target::Player(_) => false,
        };
        // The source is the permanent that `source` is now, not one that left.
        let old_ability = self.resolving.as_ref().is_some_and(|r| {
            r.item.source == source
                && !matches!(r.item.kind, StackKind::Spell | StackKind::SpellCopy)
                && !self.still_same_source(&r.item)
        });
        // Nor is an emblem, whose `source` is the card that made it.
        let emblem = self
            .resolving
            .as_ref()
            .is_some_and(|r| r.item.source == source && self.w4c_dmgmod_from_emblem(&r.item));
        let permanent = self.obj(source).zone == Zone::Battlefield
            && !self.w4c_dmgtrig.by_old_object
            && !old_ability
            && !emblem;
        let mut fired: Vec<(ObjId, usize, ObjId)> = Vec::new();
        for &x in &self.battlefield {
            let triggers = &self.def_of(x).triggers;
            for (n, tr) in triggers.iter().enumerate() {
                let When::LaneW4cDmgtrig(t) = tr.when else {
                    continue;
                };
                let it = |who| match who {
                    DmgWho::This => Some(x),
                    DmgWho::Attached => {
                        let (h, z) = self.obj(x).attached_to?;
                        let o = self.obj(h);
                        (o.zcc == z && o.zone == Zone::Battlefield).then_some(h)
                    }
                };
                let about = match t {
                    DmgTrig::Deals(who) => Some(source).filter(|_| permanent && it(who) == Some(source)),
                    DmgTrig::IsDealt { who, first_each_turn } => {
                        it(who).filter(|&h| target == Target::Object(h) && (first || !first_each_turn))
                    }
                    DmgTrig::PermanentDamagesYou => {
                        Some(source).filter(|_| permanent && target == Target::Player(self.obj(x).controller))
                    }
                    DmgTrig::ThisOrPairedIsDealt => match target {
                        Target::Object(h) => Some(h).filter(|&h| h == x || self.paired_partner(x) == Some(h)),
                        Target::Player(_) => None,
                    },
                    DmgTrig::ThisDealsToCreature => match target {
                        Target::Object(c) => {
                            Some(c).filter(|&c| permanent && source == x && self.types_of(c).creature)
                        }
                        Target::Player(_) => None,
                    },
                    DmgTrig::YourRedSourceDeals => Some(source).filter(|&s| {
                        let s = self.w4c_dmgtrig_source(s); // as it last was, if it has left
                        s.colors[3] && s.controller == self.obj(x).controller
                    }),
                };
                if let Some(about) = about.filter(|_| !self.lost_abilities(x)) {
                    fired.push((x, n, about));
                }
            }
        }
        for (x, n, about) in fired {
            self.w4c_dmgtrig_fire(x, n, about, amount);
        }
    }

    /// Whether the event going on is the first to deal damage to `id` this turn.
    fn w4c_dmgtrig_first_hit(&mut self, id: ObjId) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        let st = &mut self.w4c_dmgtrig;
        if st.hit_turn != turn {
            st.hit_turn = turn;
            st.hit.clear();
        }
        match st.hit.iter().find(|e| (e.0, e.1) == (id, zcc)) {
            Some(e) => e.2 == st.event,
            None => {
                st.hit.push((id, zcc, st.event));
                true
            }
        }
    }

    /// Trigger `n` of `x`, about `about`: `amount` more damage of the event going on.
    fn w4c_dmgtrig_fire(&mut self, x: ObjId, n: usize, about: ObjId, amount: i32) {
        let known = self
            .w4c_dmgtrig
            .open
            .iter()
            .find(|e| (e.holder, e.n, e.about) == (x, n, about))
            .map(|e| e.at);
        if let Some(t) = known.and_then(|at| self.triggered.get_mut(at)) {
            if t.source == x && t.kind == StackKind::Trigger(n) && t.extra == Some(about) {
                t.amount = t.amount.saturating_add(amount);
                return;
            }
        }
        let zcc = self.obj(x).zcc;
        // A copy may be its own card again before the trigger goes on the stack (`push_item`).
        if self.obj(x).printed_def.is_some() {
            let ability = self.def_of(x).triggers[n].ability.clone();
            self.trigger_snapshots.retain(|e| !(e.0 == x && e.2 == n));
            self.trigger_snapshots.push((x, zcc, n, ability));
        }
        let item = StackItem {
            kind: StackKind::Trigger(n),
            amount,
            extra: Some(about),
            division: self.obj(about).zcc.to_le_bytes().to_vec(),
            source_zcc: Some(zcc),
            about: self.w4c_dmgtrig_chosen(x, zcc),
            ..Game::casting(x, self.obj(x).controller)
        };
        let at = self.triggered.len();
        self.triggered.push(item);
        self.w4c_dmgtrig.open.push(OpenTrigger {
            at,
            holder: x,
            n,
            about,
        });
    }

    /// The permanent one of these triggers is about, with its zone-change count then.
    fn w4c_dmgtrig_about(item: &StackItem) -> Option<(ObjId, u32)> {
        let zcc = <[u8; 4]>::try_from(item.division.as_slice()).ok()?;
        Some((item.extra?, u32::from_le_bytes(zcc)))
    }

    /// Whether the permanent `id` with zone-change count `zcc` is still there, and not phased out.
    fn w4c_dmgtrig_here(&self, id: ObjId, zcc: u32) -> bool {
        self.obj(id).zone == Zone::Battlefield && self.obj(id).zcc == zcc && !self.phased_out_now(id)
    }

    fn w4c_dmgtrig_left(&self, id: ObjId, zcc: u32) -> Option<LeftPermanent> {
        let mut left = self.w4c_dmgtrig.left.iter();
        left.find(|e| e.id == id && e.zcc == zcc).copied()
    }

    /// The permanent `id` that has or had zone-change count `zcc` deals `n` damage. If it has left, it
    /// does so as it last was: under its last controller, and with the lifelink it had (CR 608.2h,
    /// 702.15c).
    fn w4c_dmgtrig_deal_as(&mut self, id: ObjId, zcc: u32, target: Target, n: i32) {
        if n <= 0 {
            return;
        }
        if self.w4c_dmgtrig_here(id, zcc) {
            return self.deal_damage(id, target, n);
        }
        let last = self.w4c_dmgtrig_left(id, zcc);
        let gone = self.obj(id).zone != Zone::Battlefield;
        let now = self.obj(id).controller;
        let linked = self.keywords(id).has(Keywords::LIFELINK);
        if let Some(e) = last.filter(|_| gone) {
            self.obj_mut(id).controller = e.controller;
        }
        let from = self.events.len();
        let gained = last.map(|e| self.life_gained_this_turn[e.controller]);
        self.w4c_dmgtrig.by_old_object = true;
        self.deal_damage(id, target, n);
        self.w4c_dmgtrig.by_old_object = false;
        if gone {
            self.obj_mut(id).controller = now;
        }
        // Not if `deal_damage` has seen its lifelink itself, as it does with lane lastknown.
        let unpaid = |e: &LeftPermanent| gained == Some(self.life_gained_this_turn[e.controller]);
        if let Some(e) = last.filter(|e| e.lifelink && !linked && unpaid(e)) {
            let dealt = self.w4c_dmgtrig_since(from, id).map(|(_, k)| k).sum();
            self.gain_life(e.controller, dealt);
        }
    }

    /// The damage `source` has dealt since event `from`.
    fn w4c_dmgtrig_since(&self, from: usize, source: ObjId) -> impl Iterator<Item = (Target, i32)> + '_ {
        self.events[from..].iter().filter_map(move |e| match *e {
            Event::Damage {
                source: s,
                target,
                amount,
            } if s == source && amount > 0 => Some((target, amount)),
            _ => None,
        })
    }

    /// The creatures `source` has dealt damage to since event `from`, each once.
    fn w4c_dmgtrig_creatures_since(&self, from: usize, source: ObjId) -> Vec<ObjId> {
        let mut v = Vec::new();
        for (target, _) in self.w4c_dmgtrig_since(from, source) {
            if let Target::Object(c) = target {
                if self.types_of(c).creature && !v.contains(&c) {
                    v.push(c);
                }
            }
        }
        v
    }

    /// The legal target in `slot`.
    fn w4c_dmgtrig_target(item: &StackItem, legal: &[bool], slot: u8) -> Option<Target> {
        if !legal.get(slot as usize).copied().unwrap_or(false) {
            return None;
        }
        item.targets.get(slot as usize).map(|c| match *c {
            Chosen::Player(q) => Target::Player(q),
            Chosen::Object(id, _) => Target::Object(id),
        })
    }

    /// `e` with the permanent `id` in slot 0.
    fn w4c_dmgtrig_with(&mut self, item: &StackItem, id: ObjId, e: Effect) {
        let item = StackItem {
            targets: vec![Chosen::Object(id, self.obj(id).zcc)],
            ..item.clone()
        };
        self.run_effect(&item, &[true], e);
    }

    pub(super) fn w4c_dmgtrig_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDmgtrigEffect) {
        let src = item.source;
        let from = self.events.len();
        match e {
            W4cDmgtrigEffect::AmountToChosenPlayer => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                // Chosen after the damage, if it was dealt before anyone could be asked.
                let Some(q) = item.about.or_else(|| self.w4c_dmgtrig_chosen(src, zcc)) else {
                    return;
                };
                if !self.has_left(q) && !self.players[q].lost {
                    self.w4c_dmgtrig_deal_as(src, zcc, Target::Player(q), item.amount);
                }
            }
            W4cDmgtrigEffect::ThatCreaturesPowerTo(slot) => {
                let (Some((c, zcc)), Some(target)) = (
                    Game::w4c_dmgtrig_about(item),
                    Game::w4c_dmgtrig_target(item, legal, slot),
                ) else {
                    return;
                };
                let power = if self.w4c_dmgtrig_here(c, zcc) {
                    self.power(c)
                } else {
                    self.w4c_dmgtrig_left(c, zcc).map_or(0, |e| e.power)
                };
                self.w4c_dmgtrig_deal_as(c, zcc, target, power);
            }
            W4cDmgtrigEffect::ToItself(n) => {
                if self.w4c_dmgtrig_here(src, item.source_zcc.unwrap_or(self.obj(src).zcc)) {
                    self.deal_damage(src, Target::Object(src), n);
                }
            }
            W4cDmgtrigEffect::WithThatPermanent(e) => {
                if let Some((c, zcc)) = Game::w4c_dmgtrig_about(item) {
                    if self.w4c_dmgtrig_here(c, zcc) {
                        self.w4c_dmgtrig_with(item, c, *e);
                    }
                }
            }
            W4cDmgtrigEffect::DamageThen(d) => {
                let Some(target) = Game::w4c_dmgtrig_target(item, legal, d.slot) else {
                    return;
                };
                // An ability's source that has left deals it as it last was, and gets nothing.
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                self.w4c_dmgtrig_deal_as(src, zcc, target, d.n);
                if matches!(d.then, Effect::PumpSelf { .. }) && !self.w4c_dmgtrig_here(src, zcc) {
                    return;
                }
                let hit = self
                    .w4c_dmgtrig_creatures_since(from, src)
                    .into_iter()
                    .find(|&c| d.subtype.is_none_or(|s| self.has_subtype(c, s)));
                if let Some(c) = hit {
                    self.w4c_dmgtrig_with(item, c, d.then);
                }
            }
            W4cDmgtrigEffect::DamageXTokenEach { def } => {
                if item.x == 0 {
                    return;
                }
                for slot in 0..item.targets.len() as u8 {
                    if let Some(target) = Game::w4c_dmgtrig_target(item, legal, slot) {
                        self.deal_damage(src, target, item.x as i32);
                    }
                }
                for _ in self.w4c_dmgtrig_creatures_since(from, src) {
                    self.create_token(item.controller, def);
                }
            }
            W4cDmgtrigEffect::AmountTo(slot) => {
                if let Some(target) = Game::w4c_dmgtrig_target(item, legal, slot) {
                    let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                    self.w4c_dmgtrig_deal_as(src, zcc, target, item.amount);
                }
            }
            W4cDmgtrigEffect::ThatCreatureDealsAmountTo(slot) => {
                if let (Some((c, zcc)), Some(target)) = (
                    Game::w4c_dmgtrig_about(item),
                    Game::w4c_dmgtrig_target(item, legal, slot),
                ) {
                    self.w4c_dmgtrig_deal_as(c, zcc, target, item.amount);
                }
            }
            W4cDmgtrigEffect::ThatCreatureDealsAmountToEachOpponent => {
                if let Some((c, zcc)) = Game::w4c_dmgtrig_about(item) {
                    for q in self.opponents(item.controller) {
                        self.w4c_dmgtrig_deal_as(c, zcc, Target::Player(q), item.amount);
                    }
                }
            }
            W4cDmgtrigEffect::HostsPowerTo(slot) => {
                let (Some((c, zcc)), Some(target)) = (
                    self.w4c_dmgtrig2_host(item),
                    Game::w4c_dmgtrig_target(item, legal, slot),
                ) else {
                    return;
                };
                let power = if self.w4c_dmgtrig_here(c, zcc) {
                    self.power(c)
                } else {
                    self.w4c_dmgtrig_left(c, zcc).map_or(0, |e| e.power)
                };
                self.w4c_dmgtrig_deal_as(c, zcc, target, power);
            }
            W4cDmgtrigEffect::OwnPowerToItselfTwiceIfFlying(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let flying = self.keywords(c).has(Keywords::FLYING);
                    let n = self.power(c) * if flying { 2 } else { 1 };
                    if n > 0 {
                        self.deal_damage(c, Target::Object(c), n);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;
    use crate::effect::Trigger;
    use crate::Color;

    const PLAINS: usize = 0;
    const BEAR: usize = 1; // 2/2
    const LINK: usize = 2; // attached: deals damage, you gain that much life
    const DOLL: usize = 3; // is dealt damage, that much to the chosen player
    const LASH: usize = 4; // attached: is dealt damage, its power to target player
    const HERO: usize = 5; // is dealt damage for the first time each turn, that many counters
    const FIELD: usize = 6; // a permanent deals damage to you, return it
    const WALKER: usize = 7;
    const INFECTOR: usize = 8; // 2/2 infect
    const DOUBLER: usize = 9; // your damage to opponents, times two
    const PREVENTER: usize = 10; // no damage to itself (dmgmod's)
    const LINKER: usize = 11; // 2/2 lifelink
    const OLD: usize = 12; // existing: is dealt damage; deals damage; combat damage to a player
    const TOKEN: usize = 13;
    const SHOCK: usize = 14; // X damage to each target, a token for each creature dealt damage
    const STRIKER: usize = 15; // 2/2 double strike
    const DINO: usize = 16; // 3/6

    fn trigger(d: &mut CardDef, when: When, targets: Vec<Filter>, e: Effect) {
        d.triggers.push(Trigger {
            when,
            ability: Ability::new(targets, vec![e]),
        });
    }

    fn defs() -> Arc<Vec<CardDef>> {
        use W4cDmgtrigEffect as Dmg;
        let none = Keywords::NONE;
        let lane = Effect::LaneW4cDmgtrig;
        let wall = |name| CardDef::creature(name, "{4}{W}", 0, 40, none);
        let dealt = |who, first_each_turn| When::LaneW4cDmgtrig(DmgTrig::IsDealt { who, first_each_turn });
        let mut link = wall("Link");
        let deals = When::LaneW4cDmgtrig(DmgTrig::Deals(DmgWho::Attached));
        trigger(&mut link, deals, vec![], Effect::GainLifeAmount);
        let mut doll = CardDef::creature("Doll", "{5}", 0, 1, Keywords::INDESTRUCTIBLE);
        doll.zones.w4c_dmgtrig_choose_player = true;
        let e = lane(Dmg::AmountToChosenPlayer);
        trigger(&mut doll, dealt(DmgWho::This, false), vec![], e);
        let mut lash = wall("Lash");
        let e = lane(Dmg::ThatCreaturesPowerTo(0));
        trigger(&mut lash, dealt(DmgWho::Attached, false), vec![Filter::PLAYER], e);
        let mut hero = CardDef::creature("Hero", "{3}{W}{W}", 3, 30, none);
        static COUNTERS: Effect = Effect::CountersAmount(0);
        let e = lane(Dmg::WithThatPermanent(&COUNTERS));
        trigger(&mut hero, dealt(DmgWho::This, true), vec![], e);
        let mut field = wall("Field");
        static BOUNCE: Effect = Effect::Bounce(0);
        let when = When::LaneW4cDmgtrig(DmgTrig::PermanentDamagesYou);
        trigger(&mut field, when, vec![], lane(Dmg::WithThatPermanent(&BOUNCE)));
        let mut walker = CardDef::creature("Walker", "{3}{W}", 0, 0, none);
        walker.types.creature = false;
        walker.types.planeswalker = true;
        let mut doubler = wall("Doubler");
        doubler.doubles_damage_to_opponents = true;
        let mut preventer = wall("Preventer");
        use crate::game::w4c_dmgmod::{DmgChange, DmgKind, DmgMod, DmgRecipient, DmgSource};
        preventer.zones.w4c_dmgmod.mods = const {
            &[DmgMod {
                source: DmgSource::Any,
                to: DmgRecipient::This,
                kind: DmgKind::Any,
                change: DmgChange::PreventAll,
            }]
        };
        let mut old = CardDef::creature("Old", "{1}{W}", 2, 20, none);
        for when in [
            When::DealtDamage,
            When::DealsDamageAmount,
            When::DealsCombatDamageToPlayer,
        ] {
            trigger(&mut old, when, vec![], Effect::GainLifeAmount);
        }
        let mut infector = CardDef::creature("Infector", "{1}{W}", 2, 2, none);
        infector.infect = true;
        let mut token = CardDef::creature("Token", "", 1, 1, none);
        token.token = true;
        let mut shock = wall("Shock");
        shock.spell = Some(Ability::new(
            vec![],
            vec![lane(Dmg::DamageXTokenEach { def: TOKEN })],
        ));
        Arc::new(vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, none),
            link,
            doll,
            lash,
            hero,
            field,
            walker,
            infector,
            doubler,
            preventer,
            CardDef::creature("Linker", "{1}{W}", 2, 2, Keywords::LIFELINK),
            old,
            token,
            shock,
            CardDef::creature("Striker", "{1}{W}", 2, 2, Keywords::DOUBLE_STRIKE),
            CardDef::creature("Dino", "{2}{W}", 3, 6, none),
        ])
    }

    fn board() -> Game {
        let mut g = Game::empty(defs(), 1, 0);
        g.auto_pass = false;
        for p in 0..2 {
            for _ in 0..10 {
                g.add_card(p, DINO, Zone::Library);
            }
        }
        g
    }

    /// Four seats at 40 life, with nothing on the battlefield.
    fn four() -> Game {
        let deck = vec![PLAINS; 99];
        let decks: Vec<&[usize]> = (0..4).map(|_| deck.as_slice()).collect();
        let cmd = [BEAR];
        let cmds: Vec<&[usize]> = (0..4).map(|_| cmd.as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [true; MAX_SEATS],
        };
        Game::new_commander_seats(defs(), &decks, &cmds, options, 7, 0)
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn attach(g: &mut Game, what: ObjId, to: ObjId) {
        let zcc = g.obj(to).zcc;
        g.obj_mut(what).attached_to = Some((to, zcc));
    }

    /// (source, controller, amount) of the triggers waiting, which are taken.
    fn waiting(g: &mut Game) -> Vec<(ObjId, PlayerId, i32)> {
        let v = std::mem::take(&mut g.triggered);
        v.iter().map(|t| (t.source, t.controller, t.amount)).collect()
    }

    /// As one combat damage step.
    fn combat(g: &mut Game, f: impl FnOnce(&mut Game)) {
        g.w4c_dmgtrig_combat_begins();
        g.in_combat_damage = true;
        f(g);
        g.in_combat_damage = false;
    }

    /// As a resolving ability of `source`, one effect per closure.
    fn resolution(g: &mut Game, source: ObjId, effects: &[&dyn Fn(&mut Game)]) {
        g.resolutions_this_turn += 1;
        let item = StackItem {
            kind: StackKind::Trigger(0),
            source_zcc: Some(g.obj(source).zcc),
            ..Game::casting(source, g.obj(source).controller)
        };
        g.resolving = Some(Resolving {
            item,
            legal: Vec::new(),
            remaining: VecDeque::new(),
            acts: true,
        });
        for f in effects {
            g.w4c_dmgtrig.steps += 1;
            f(g);
        }
        g.resolving = None;
    }

    /// Player 0's turn: `attacker` attacks alone, unblocked. How often `holder` triggered.
    fn attack(g: &mut Game, attacker: ObjId, holder: ObjId) -> usize {
        g.start_turn(3, 0);
        let mut events = Vec::new();
        let mut attacked = false;
        while g.step != Step::Main2 {
            let a = match g.pending {
                Pending::DeclareAttackers(_) if !attacked => {
                    attacked = true;
                    Action::Attack(attacker)
                }
                Pending::DeclareAttackers(_) => Action::FinishAttacks,
                Pending::DeclareBlockers(_) => Action::FinishBlocks,
                _ => Action::PassPriority,
            };
            events.extend(g.apply(a).expect("legal"));
        }
        let fired = |e: &&Event| matches!(e, Event::Triggered { source } if *source == holder);
        events.iter().filter(fired).count()
    }

    #[test]
    fn a_combat_step_is_one_event_with_the_total() {
        let mut g = board();
        let (bear, a, b) = (put(&mut g, 0, BEAR), put(&mut g, 1, DINO), put(&mut g, 1, DINO));
        let link = put(&mut g, 0, LINK);
        attach(&mut g, link, bear);
        combat(&mut g, |g| {
            g.deal_damage(bear, Target::Object(a), 2);
            g.deal_damage(b, Target::Object(bear), 3); // not by it
            g.deal_damage(bear, Target::Object(b), 1);
            g.deal_damage(bear, Target::Player(1), 4);
        });
        assert_eq!(waiting(&mut g), [(link, 0, 7)]);
        // The next step's (first strike, then regular) is another event.
        combat(&mut g, |g| g.deal_damage(bear, Target::Player(1), 1));
        combat(&mut g, |g| g.deal_damage(bear, Target::Player(1), 2));
        assert_eq!(waiting(&mut g), [(link, 0, 1), (link, 0, 2)]);
    }

    #[test]
    fn several_sources_damaging_one_creature_at_once_is_one_event() {
        let mut g = board();
        let doll = put(&mut g, 1, DOLL);
        let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 0, DINO));
        combat(&mut g, |g| {
            g.deal_damage(a, Target::Object(doll), 2);
            g.deal_damage(b, Target::Object(doll), 3);
        });
        assert_eq!(waiting(&mut g), [(doll, 1, 5)]);
        g.deal_damage(a, Target::Object(doll), 1);
        g.deal_damage(a, Target::Object(doll), 1);
        assert_eq!(waiting(&mut g).len(), 2, "two events outside a resolution");
    }

    #[test]
    fn one_instruction_is_one_event_and_a_second_hit_is_another() {
        let mut g = board();
        let (bear, a, b) = (put(&mut g, 0, BEAR), put(&mut g, 1, DINO), put(&mut g, 1, DINO));
        let link = put(&mut g, 0, LINK);
        attach(&mut g, link, bear);
        let to = |t: Target, n| move |g: &mut Game| g.deal_damage(bear, t, n);
        let (hit_a, hit_b, face) = (
            to(Target::Object(a), 1),
            to(Target::Object(b), 1),
            to(Target::Player(1), 2),
        );
        let both = |g: &mut Game| {
            hit_a(g);
            hit_b(g);
        };
        resolution(&mut g, bear, &[&both]);
        assert_eq!(waiting(&mut g), [(link, 0, 2)], "each creature");
        resolution(&mut g, bear, &[&hit_a, &face]);
        assert_eq!(
            waiting(&mut g),
            [(link, 0, 3)],
            "\"1 damage to it and 2 damage to that player\""
        );
        resolution(&mut g, bear, &[&hit_a, &hit_a]);
        assert_eq!(waiting(&mut g).len(), 2, "the same creature again");
        let nothing = |_: &mut Game| {};
        resolution(&mut g, bear, &[&hit_a, &nothing, &hit_b]);
        assert_eq!(waiting(&mut g).len(), 2, "something else in between");
        resolution(&mut g, bear, &[&hit_a]);
        resolution(&mut g, bear, &[&hit_b]);
        assert_eq!(waiting(&mut g).len(), 2, "two resolutions");
    }

    #[test]
    fn the_amount_is_what_was_dealt() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        let link = put(&mut g, 0, LINK);
        attach(&mut g, link, bear);
        put(&mut g, 0, DOUBLER);
        g.deal_damage(bear, Target::Player(1), 2);
        assert_eq!(waiting(&mut g), [(link, 0, 4)]);
        let fog = put(&mut g, 1, PREVENTER);
        g.deal_damage(bear, Target::Object(fog), 2);
        g.deal_damage(bear, Target::Player(1), 0);
        assert!(waiting(&mut g).is_empty(), "all prevented; no damage");
    }

    #[test]
    fn every_kind_of_recipient_and_infect_count() {
        let mut g = board();
        let (bad, dino, walker) = (
            put(&mut g, 0, INFECTOR),
            put(&mut g, 1, DINO),
            put(&mut g, 1, WALKER),
        );
        g.obj_mut(walker).loyalty = 5;
        let (link, lash) = (put(&mut g, 0, LINK), put(&mut g, 1, LASH));
        attach(&mut g, link, bad);
        attach(&mut g, lash, dino);
        g.deal_damage(bad, Target::Player(1), 2);
        g.deal_damage(bad, Target::Object(walker), 2);
        assert_eq!(waiting(&mut g), [(link, 0, 2), (link, 0, 2)]);
        g.deal_damage(bad, Target::Object(dino), 2);
        assert_eq!(g.obj(dino).counters, -2);
        let mut both = waiting(&mut g);
        both.sort_by_key(|t| t.1);
        assert_eq!(both, [(link, 0, 2), (lash, 1, 2)]);
    }

    #[test]
    fn the_holders_controller_controls_the_trigger_at_four_seats() {
        let mut g = four();
        let bear = put(&mut g, 2, BEAR);
        let link = put(&mut g, 0, LINK);
        attach(&mut g, link, bear);
        g.obj_mut(bear).controller = 3; // stolen
        g.deal_damage(bear, Target::Player(1), 2);
        assert_eq!(waiting(&mut g), [(link, 0, 2)]);
        g.obj_mut(link).controller = 1;
        g.deal_damage(bear, Target::Player(1), 2);
        assert_eq!(waiting(&mut g), [(link, 1, 2)]);
    }

    #[test]
    fn the_first_time_each_turn_is_the_first_event() {
        let mut g = board();
        let hero = put(&mut g, 0, HERO);
        let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 1, DINO));
        combat(&mut g, |g| {
            g.deal_damage(a, Target::Object(hero), 2);
            g.deal_damage(b, Target::Object(hero), 3);
        });
        combat(&mut g, |g| g.deal_damage(a, Target::Object(hero), 2));
        g.deal_damage(a, Target::Object(hero), 1);
        assert_eq!(waiting(&mut g), [(hero, 0, 5)]);
        g.turn += 1;
        g.deal_damage(a, Target::Object(hero), 1);
        g.deal_damage(a, Target::Object(hero), 1);
        assert_eq!(waiting(&mut g), [(hero, 0, 1)], "once more next turn");
        g.move_to(hero, Zone::Hand);
        g.move_to(hero, Zone::Battlefield);
        g.deal_damage(a, Target::Object(hero), 4);
        assert_eq!(waiting(&mut g), [(hero, 0, 4)], "a new object");
    }

    #[test]
    fn a_source_that_left_isnt_the_permanent_it_is_now() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        let old = g.obj(bear).zcc;
        g.move_to(bear, Zone::Graveyard);
        g.move_to(bear, Zone::Battlefield);
        let link = put(&mut g, 0, LINK);
        attach(&mut g, link, bear);
        g.w4c_dmgtrig_deal_as(bear, old, Target::Player(1), 2);
        assert!(waiting(&mut g).is_empty(), "dealt by the object it was");
        g.deal_damage(bear, Target::Player(1), 2);
        assert_eq!(waiting(&mut g), [(link, 0, 2)]);
    }

    #[test]
    fn a_creature_that_left_deals_its_last_power_for_its_last_controller() {
        for printed in [false, true] {
            let mut g = four();
            let c = put(&mut g, 2, if printed { LINKER } else { BEAR });
            g.obj_mut(c).controller = 3; // stolen
            g.obj_mut(c).counters = 3; // 5/5
            let lash = put(&mut g, 0, LASH);
            attach(&mut g, lash, c);
            g.deal_damage(lash, Target::Object(c), 9);
            let mut item = g.triggered.remove(0);
            assert_eq!((item.controller, item.amount), (0, 9));
            if !printed {
                let zcc = g.obj(c).zcc;
                g.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::LIFELINK,
                    dies: None,
                });
            }
            g.move_to(c, Zone::Graveyard);
            item.targets = vec![Chosen::Player(1)];
            let before: Vec<i32> = (0..4).map(|p| g.players[p].life).collect();
            g.w4c_dmgtrig_effect(&item, &[true], W4cDmgtrigEffect::ThatCreaturesPowerTo(0));
            let change: Vec<i32> = (0..4).map(|p| g.players[p].life - before[p]).collect();
            assert_eq!(change, [0, -5, 0, 5], "printed lifelink: {printed}");
            assert_eq!(g.obj(c).controller, 2, "its owner's again");
        }
    }

    #[test]
    fn a_token_for_each_creature_really_dealt_damage() {
        let mut g = four();
        let shock = put(&mut g, 0, SHOCK);
        let (a, b, fog) = (
            put(&mut g, 1, BEAR),
            put(&mut g, 2, DINO),
            put(&mut g, 3, PREVENTER),
        );
        let targets = [a, b, fog].map(|c| Chosen::Object(c, g.obj(c).zcc)).to_vec();
        let count = |g: &Game| g.permanents(0).filter(|&x| g.obj(x).def == TOKEN).count();
        for (x, tokens) in [(3, 2), (0, 2)] {
            let item = StackItem {
                targets: targets.clone(),
                x,
                ..Game::casting(shock, 0)
            };
            g.w4c_dmgtrig_effect(
                &item,
                &[true; 3],
                W4cDmgtrigEffect::DamageXTokenEach { def: TOKEN },
            );
            assert_eq!(count(&g), tokens, "X = {x}");
        }
        assert_eq!((g.obj(a).damage, g.obj(b).damage, g.obj(fog).damage), (3, 3, 0));
    }

    #[test]
    fn only_the_permanent_that_damaged_you_goes_back() {
        let mut g = four();
        let field = put(&mut g, 2, FIELD);
        let (a, b) = (put(&mut g, 0, BEAR), put(&mut g, 1, DINO));
        combat(&mut g, |g| {
            g.deal_damage(a, Target::Player(2), 2);
            g.deal_damage(b, Target::Player(3), 3);
            g.deal_damage(b, Target::Player(2), 3);
        });
        let v = std::mem::take(&mut g.triggered);
        let seen: Vec<_> = v.iter().map(|t| (t.source, t.controller, t.extra)).collect();
        assert_eq!(seen, [(field, 2, Some(a)), (field, 2, Some(b))]);
        // The first has left and come back: another object.
        g.move_to(a, Zone::Exile);
        g.move_to(a, Zone::Battlefield);
        for t in &v {
            let e = g.ability_of(t).effects[0];
            g.run_effect(t, &[], e);
        }
        assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Battlefield, Zone::Hand));
    }

    #[test]
    fn existing_damage_triggers_and_lifelink_are_unchanged() {
        // The same damage with and without this piece's gate on.
        let run = |ours: bool| {
            let mut g = board();
            let old = put(&mut g, 0, OLD);
            let (linker, theirs) = (put(&mut g, 0, LINKER), put(&mut g, 1, DINO));
            if ours {
                put(&mut g, 1, HERO); // on, but nothing damages it
            }
            assert_eq!(g.w4c_dmgtrig.on, ours);
            g.deal_damage(old, Target::Player(1), 1);
            g.deal_damage(old, Target::Object(theirs), 2);
            g.deal_damage(theirs, Target::Object(old), 3);
            g.deal_damage(linker, Target::Player(1), 2);
            // A real combat: `old` is unblocked.
            let fired = attack(&mut g, old, old);
            (g.players[0].life, g.players[1].life, fired)
        };
        assert_eq!(run(true), run(false));
        assert!(run(false).2 >= 2, "they do trigger");
    }

    #[test]
    fn a_double_striker_makes_two_events_in_a_real_combat() {
        let mut g = board();
        let s = put(&mut g, 0, STRIKER);
        let link = put(&mut g, 0, LINK);
        attach(&mut g, link, s);
        let (mine, theirs) = (g.players[0].life, g.players[1].life);
        let fired = attack(&mut g, s, link);
        assert_eq!((g.players[0].life, g.players[1].life), (mine + 4, theirs - 4));
        assert_eq!(fired, 2);
    }
}
