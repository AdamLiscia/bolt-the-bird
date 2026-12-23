//! Push 4 core, lane enters: "whenever [a permanent that passes a test] enters".
//!
//! - [`When::W4cEnters`] with a [`W4cEntersTest`]: whose permanent it is, "another" or "this creature
//!   or another", its types, power, mana value, the zone it came from, how it was cast; one trigger
//!   for each permanent, or "one or more" once for the group, or once each turn.
//! - [`When::W4cEntersGraveyardSpell`]: "whenever a player casts a spell from a graveyard".
//! - [`W4cEntersExt::counter_per_other`]: "enters with a +1/+1 counter on it for each other
//!   [subtype] you control".
//! - [`W4cEntersEffect`]: what the lane's cards do with the permanent that entered, and "target player
//!   becomes the monarch".
//!
//! **When the test is read.** CR 603.6d: the permanent as it exists on the battlefield just after it
//! enters, counters and continuous effects included. The engine moves a group one permanent at a time,
//! and some counters, copy choices and riot come after the move, so a trigger is only noted as the
//! permanent moves (`w4e_entering`, through the usual Torpor Orb and Panharmonicon code) and its test is
//! read (`w4e_freeze`) as soon as the instruction that moved it is done: before the next effect of the
//! same resolution, and before state-based actions, so a creature that dies at once was still seen. The
//! triggers that pass join `Game::triggered` after those already there (`w4e_settle`). What enters during
//! one effect is one group.
//!
//! Every hook is behind [`W4cEntersState::on`], set only by a card with a piece of this lane, so any
//! other game runs as before.

use super::*;

/// Who controls the permanent that enters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cEntersWhose {
    #[default]
    You,
    Anyone,
    /// The player the source Aura is attached to (Trespasser's Curse).
    EnchantedPlayer,
}

/// Whether the source itself entering counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cEntersSelf {
    /// "Another".
    #[default]
    No,
    /// Only if it passes the test like anything else ("whenever a creature you control enters").
    IfItFits,
    /// "This creature or another Zombie": whatever it is. `from` and `no_mana_spent` still apply.
    Always,
    /// "When this creature enters from a graveyard": nothing else entering counts.
    Only,
}

/// Where it entered from. A permanent spell cast from a graveyard enters from the stack.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cEntersFrom {
    #[default]
    Anywhere,
    AnyGraveyard,
    /// The graveyard of the trigger's controller, whoever controls the permanent now.
    YourGraveyard,
}

/// Which permanents a [`When::W4cEnters`] trigger is about. Every condition given must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cEntersTest {
    pub whose: W4cEntersWhose,
    pub this: W4cEntersSelf,
    pub creature: bool,
    pub nontoken: bool,
    pub legendary: bool,
    pub nonland: bool,
    pub land: bool,
    pub artifact: bool,
    /// An artifact, a legendary permanent or a Saga (CR 700.6).
    pub historic: bool,
    /// "Artifact creature or Vehicle".
    pub artifact_creature_or_vehicle: bool,
    /// Any one of these (empty: no such condition).
    pub subtypes: &'static [&'static str],
    /// Of the creature type chosen for the source.
    pub chosen_type: bool,
    pub power_at_most: Option<i32>,
    pub mana_value_at_most: Option<u32>,
    pub mana_value_at_least: Option<u32>,
    pub from: W4cEntersFrom,
    /// "A permanent an opponent owns".
    pub opponent_owns: bool,
    /// "If none of them were cast or no mana was spent to cast them": one in the group that was paid
    /// for stops the trigger (CR 603.4; what was spent can't change, so it's checked once).
    pub no_mana_spent: bool,
    /// "One or more": one trigger for the group. The amount is how many there were.
    pub grouped: bool,
    pub once_each_turn: bool,
}

impl W4cEntersTest {
    /// "Another permanent you control enters", to build the others from.
    pub const ANOTHER: W4cEntersTest = W4cEntersTest {
        whose: W4cEntersWhose::You,
        this: W4cEntersSelf::No,
        creature: false,
        nontoken: false,
        legendary: false,
        nonland: false,
        land: false,
        artifact: false,
        historic: false,
        artifact_creature_or_vehicle: false,
        subtypes: &[],
        chosen_type: false,
        power_at_most: None,
        mana_value_at_most: None,
        mana_value_at_least: None,
        from: W4cEntersFrom::Anywhere,
        opponent_owns: false,
        no_mana_spent: false,
        grouped: false,
        once_each_turn: false,
    };
}

/// This lane's part of a card definition (in [`crate::card::ManaExt`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cEntersExt {
    /// "Enters with a +1/+1 counter on it for each other [subtype] you control" (Éomer: Human).
    pub counter_per_other: Option<&'static str>,
}

/// This lane's effects ([`Effect::LaneW4cEnters`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cEntersEffect {
    /// "That creature deals damage equal to its power to any target": slot 0 (`triggering`) is the
    /// permanent that entered, `to` the target. If it left, its power as it last was (CR 608.2h).
    EnteredDealsPower { to: u8 },
    /// "All non-[subtype] creatures get +P/+T until end of turn", anyone's.
    PumpAllExceptSubtype {
        sub: &'static str,
        power: i32,
        toughness: i32,
    },
    /// "Target player becomes the monarch" (CR 724).
    TargetBecomesMonarch(u8),
    /// "They lose life equal to its mana value": the owner of the permanent that entered, slot 0
    /// (`triggering`), the ability's only one. If it left, its mana value as it last was (CR 608.2h).
    OwnerLosesManaValue,
}

/// Whether ability `a` is about the owner and mana value of what entered, wherever that is now.
fn w4e_reads_entered(a: &crate::Ability) -> bool {
    matches!(a.targets[..], [f] if f.triggering)
        && a.effects
            .contains(&Effect::LaneW4cEnters(W4cEntersEffect::OwnerLosesManaValue))
}

/// A permanent that entered since the lane's triggers last went to `Game::triggered`.
#[derive(Clone, Copy, Debug)]
struct W4cEntry {
    id: ObjId,
    zcc: u32,
    from: Zone,
    controller: PlayerId,
    /// Its card as it moved (a clone's own card, until its copy choice).
    def: usize,
    /// Which group it entered with; 0 until its tests are read.
    group: u32,
    /// Riot, devour, what land it is or what it copies is still to be answered: read its tests again after that
    /// (CR 614.1c, 614.12).
    late: bool,
}

/// A trigger waiting for its test to be read.
#[derive(Clone, Debug)]
struct W4cHeld {
    item: StackItem,
    test: &'static W4cEntersTest,
    /// The place in `W4cEntersState::entries` of the permanent it's about.
    entry: usize,
    /// (the permanent passes, and no mana was spent to cast it), once read.
    read: Option<(bool, bool)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cEntersState {
    /// A card with a piece of this lane is in the game.
    pub on: bool,
    entries: Vec<W4cEntry>,
    held: Vec<W4cHeld>,
    /// Permanents that left while an `OwnerLosesManaValue` about them waited: their mana value then.
    left: Vec<(ObjId, u32, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4e_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4e.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.mana_ext.w4c_enters.counter_per_other.is_some()
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::W4cEnters(_) | When::W4cEntersGraveyardSpell { .. }))
        });
    }

    /// This lane's enters triggers of `src`, with their numbers.
    fn w4e_triggers_of(&self, src: ObjId) -> Vec<(usize, &'static W4cEntersTest)> {
        self.def_of(src)
            .triggers
            .iter()
            .enumerate()
            .filter_map(|(n, t)| match t.when {
                When::W4cEnters(test) => Some((n, test)),
                _ => None,
            })
            .collect()
    }

    /// Notes `src`'s triggers for the permanent of entry `i` in `Game::triggered`: those that don't
    /// depend on what the permanent is like. False if there are none.
    fn w4e_note(&mut self, src: ObjId, i: usize) -> bool {
        let e = self.w4e.entries[i];
        let p = self.obj(src).controller;
        let before = self.triggered.len();
        for (n, test) in self.w4e_triggers_of(src) {
            let whose = match test.whose {
                W4cEntersWhose::You => e.controller == p,
                W4cEntersWhose::Anyone => true,
                W4cEntersWhose::EnchantedPlayer => self.obj(src).enchanted_player == Some(e.controller),
            };
            let counts = match test.this {
                W4cEntersSelf::No => src != e.id,
                W4cEntersSelf::Only => src == e.id,
                W4cEntersSelf::IfItFits | W4cEntersSelf::Always => true,
            };
            if !whose || !counts {
                continue;
            }
            let that = self.def_of(src).triggers[n]
                .ability
                .targets
                .first()
                .is_some_and(|f| f.triggering);
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: if that {
                    vec![Chosen::Object(e.id, e.zcc)]
                } else {
                    Vec::new()
                },
                extra: Some(e.id),
                about: Some(e.controller), // "that player"
                ..Game::casting(src, p)
            });
        }
        self.triggered.len() > before
    }

    /// `zone_triggers`' first hook: `id` is entering from `from`. Whatever else happens to these
    /// triggers there (Torpor Orb, Panharmonicon) is `zone_triggers`' own code.
    pub(super) fn w4e_entering(&mut self, id: ObjId, from: Zone, to: Zone) {
        let o = self.obj(id);
        if to != Zone::Battlefield || from == Zone::Battlefield || o.zone != Zone::Battlefield {
            return;
        }
        let entry = W4cEntry {
            id,
            zcc: o.zcc,
            from,
            controller: o.controller,
            def: o.def,
            group: 0,
            late: false,
        };
        self.w4e.entries.push(entry);
        let i = self.w4e.entries.len() - 1;
        for src in self.battlefield.clone() {
            if !self.lost_abilities(src) {
                self.w4e_note(src, i);
            }
        }
    }

    /// `id` is about to leave the battlefield (`Game::move_to`): remembers its mana value for the triggers
    /// about it that still wait.
    pub(super) fn w4e_leaving(&mut self, id: ObjId) {
        let me = Chosen::Object(id, self.obj(id).zcc);
        let about = |t: &StackItem| {
            t.targets.first() == Some(&me)
                && matches!(t.kind, StackKind::Trigger(n)
                    if self.def_of(t.source).triggers.get(n).is_some_and(|t| w4e_reads_entered(&t.ability)))
        };
        let waits = self.items.iter().any(about)
            || self.triggered.iter().any(about)
            || self.w4e.held.iter().any(|h| about(&h.item));
        if waits {
            let left = (id, self.obj(id).zcc, self.w4e_mana_value(id));
            self.w4e.left.push(left);
        }
    }

    /// Whether `item`'s slot is only the permanent that entered, not a target: the ability resolves even if
    /// that permanent left (CR 608.2b is about targets; `Game::still_legal`).
    pub(super) fn w4e_not_a_target(&self, item: &StackItem) -> bool {
        w4e_reads_entered(self.ability_of(item))
    }

    /// `zone_triggers`' last hook: this lane's triggers since `before` wait apart until their tests
    /// are read.
    pub(super) fn w4e_hold(&mut self, before: usize) {
        if self.w4e.entries.is_empty() || self.triggered.len() <= before {
            return;
        }
        let entry = self.w4e.entries.len() - 1;
        self.w4e_hold_for(before, entry);
    }

    fn w4e_hold_for(&mut self, before: usize, entry: usize) {
        for item in self.triggered.split_off(before) {
            let when = match item.kind {
                StackKind::Trigger(n) => self.def_of(item.source).triggers.get(n).map(|t| t.when),
                _ => None,
            };
            match when {
                Some(When::W4cEnters(test)) => self.w4e.held.push(W4cHeld {
                    item,
                    test,
                    entry,
                    read: None,
                }),
                _ => self.triggered.push(item),
            }
        }
    }

    /// `src`'s triggers for the permanent of entry `i` when `zone_triggers` couldn't note them: `src`
    /// entered with it but moved after it (CR 603.6a), or became a copy as it entered (CR 707.5).
    fn w4e_note_late(&mut self, src: ObjId, i: usize) {
        let e = self.w4e.entries[i];
        let known = |h: &W4cHeld| h.item.source == src && h.entry == i;
        if self.obj(src).zone != Zone::Battlefield
            || self.obj(e.id).zone != Zone::Battlefield
            || self.obj(e.id).zcc != e.zcc
            || self.lost_abilities(src)
            || self.w4e.held.iter().any(known)
        {
            return;
        }
        let before = self.triggered.len();
        if !self.w4e_note(src, i) {
            return;
        }
        self.suppress_zone_triggers(before, e.id, e.from, Zone::Battlefield);
        let times = self.w4e_doublers(e.id, self.obj(src).controller);
        let noted = self.triggered[before..].to_vec();
        for t in noted {
            self.triggered.extend(std::iter::repeat_n(t, times));
        }
        self.w4e_hold_for(before, i);
    }

    /// How many more times `id` entering makes the triggers of `p`'s permanents trigger
    /// (Panharmonicon and kin), as at the end of `zone_triggers`.
    fn w4e_doublers(&self, id: ObjId, p: PlayerId) -> usize {
        let t = self.types_of(id);
        let same = self.obj(id).controller == p;
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .filter(|&x| match self.def_of(x).entering_triggers_again {
                Some(EntryDoubler::Permanent) => true,
                Some(EntryDoubler::Land) => t.land,
                Some(EntryDoubler::LandOrSubtype(sub)) => same && (t.land || self.has_subtype(id, sub)),
                Some(EntryDoubler::ArtifactOrCreature) => t.artifact || t.creature,
                Some(EntryDoubler::LpPaSubtypeYouControl(sub)) => same && self.has_subtype(id, sub),
                Some(EntryDoubler::LegendaryOrArtifact) => t.legendary || t.artifact,
                None => false,
            })
            .count()
    }

    /// `entered_together`'s hook: `cards` entered at the same time, so each sees all the others enter,
    /// those moved before it too (CR 603.6a).
    pub(super) fn w4e_entered_together(&mut self, cards: &[ObjId]) {
        for &src in cards {
            for i in 0..self.w4e.entries.len() {
                let x = self.w4e.entries[i].id;
                if x != src && cards.contains(&x) {
                    self.w4e_note_late(src, i);
                }
            }
        }
    }

    /// Reads the tests of what entered since the last time: the instruction that put it there is done.
    pub(super) fn w4e_freeze(&mut self) {
        if !self.w4e.entries.iter().any(|e| e.group == 0 || e.late) {
            return;
        }
        let new: Vec<usize> = (0..self.w4e.entries.len())
            .filter(|&i| self.w4e.entries[i].group == 0)
            .collect();
        for &i in &new {
            let e = self.w4e.entries[i];
            let o = self.obj(e.id);
            if o.zone != Zone::Battlefield || o.zcc != e.zcc {
                continue;
            }
            if o.def != e.def {
                // It entered as a copy: only the copied card's abilities saw it enter.
                self.w4e.held.retain(|h| h.item.source != e.id);
                self.w4e_note_late(e.id, i);
            }
            if self.is_token(e.id) {
                // Tokens one effect makes are created together, but made one at a time.
                for &j in &new {
                    if j != i && self.is_token(self.w4e.entries[j].id) {
                        self.w4e_note_late(e.id, j);
                    }
                }
            }
        }
        self.w4e_copies_chosen();
        for k in 0..self.w4e.held.len() {
            let h = &self.w4e.held[k];
            let e = self.w4e.entries[h.entry];
            let here = self.obj(e.id).zone == Zone::Battlefield && self.obj(e.id).zcc == e.zcc;
            if h.read.is_none() || (e.late && here) {
                let read = self.w4e_read(h, &e, here);
                self.w4e.held[k].read = Some(read);
            }
        }
        let group = 1 + self.w4e.entries.iter().map(|e| e.group).max().unwrap_or(0);
        for i in 0..self.w4e.entries.len() {
            let e = self.w4e.entries[i];
            let asked = |v: &[(ObjId, u32)]| v.contains(&(e.id, e.zcc));
            // A land still to become a copy (Vesuva) or a basic land type (Thran Portal).
            let o = self.obj(e.id);
            let land = o.zone == Zone::Battlefield
                && o.zcc == e.zcc
                && (o.land_copy_pending
                    || (o.chosen_type.is_none() && self.def_of(e.id).mana_ext.choose_basic_land_type));
            let late = land
                || asked(&self.riot_pending)
                || asked(&self.devour_pending)
                || asked(&self.w3cc.entering); // "enter as a copy", if it wasn't cast (game/w3c_c.rs)
            let e = &mut self.w4e.entries[i];
            e.late = late;
            if e.group == 0 {
                e.group = group;
            }
        }
    }

    /// What waited for its copy choice and became a copy: only the copied card's abilities saw it, and
    /// what entered with it, enter (CR 707.5).
    fn w4e_copies_chosen(&mut self) {
        for i in 0..self.w4e.entries.len() {
            let e = self.w4e.entries[i];
            let o = self.obj(e.id);
            let here = o.zone == Zone::Battlefield && o.zcc == e.zcc;
            if !e.late || !here || o.def == e.def {
                continue;
            }
            self.w4e.entries[i].def = o.def;
            self.w4e.held.retain(|h| h.item.source != e.id);
            for j in 0..self.w4e.entries.len() {
                if self.w4e.entries[j].group == e.group {
                    self.w4e_note_late(e.id, j);
                }
            }
        }
    }

    /// Whether the permanent of `e` passes `h`'s test, and whether no mana was spent to cast it. If it
    /// isn't `here` any more, as it last was (CR 603.10).
    fn w4e_read(&self, h: &W4cHeld, e: &W4cEntry, here: bool) -> (bool, bool) {
        let (t, src, id) = (h.test, h.item.source, e.id);
        let o = self.obj(id);
        let free = !o.was_cast || o.mana_spent == 0;
        let from = match t.from {
            W4cEntersFrom::Anywhere => true,
            W4cEntersFrom::AnyGraveyard => e.from == Zone::Graveyard,
            W4cEntersFrom::YourGraveyard => e.from == Zone::Graveyard && o.owner == h.item.controller,
        };
        if !from {
            return (false, free);
        }
        if src == id && matches!(t.this, W4cEntersSelf::Always | W4cEntersSelf::Only) {
            return (true, free);
        }
        let types = self.types_of(id);
        let is = |sub: &str| self.has_subtype(id, sub) || (!here && o.last_subtypes.contains(&sub));
        let chosen = || {
            let s = self.obj(src);
            s.chosen_type.as_deref().or(s.last_chosen_type.as_deref())
        };
        let fits = (!t.creature || types.creature)
            && !(t.nontoken && self.is_token(id))
            && (!t.legendary || types.legendary)
            && !(t.nonland && types.land)
            && (!t.land || types.land)
            && (!t.artifact || types.artifact)
            && (!t.historic || types.artifact || types.legendary || is("Saga"))
            && (!t.artifact_creature_or_vehicle || (types.artifact && types.creature) || is("Vehicle"))
            && (t.subtypes.is_empty() || t.subtypes.iter().any(|&s| is(s)))
            && (!t.chosen_type || chosen().is_some_and(is))
            && t.power_at_most.is_none_or(|n| {
                (if here {
                    self.w4e_power_as_entered(id)
                } else {
                    o.last_power
                }) <= n
            })
            && t.mana_value_at_most.is_none_or(|n| self.w4e_mana_value(id) <= n)
            && t.mana_value_at_least.is_none_or(|n| self.w4e_mana_value(id) >= n)
            && !(t.opponent_owns && o.owner == h.item.controller);
        (fits, free)
    }

    /// Permanent `id`'s power as it entered: without what the instruction that put it there did next, an
    /// "until end of turn" bonus or an Aura attached to it (Animate Dead's -1/-0).
    /// Nothing is attached to a permanent as it enters: an Aura entering with it can't enchant it (CR 303.4f).
    fn w4e_power_as_entered(&self, id: ObjId) -> i32 {
        let later: i32 = self.modifiers(id).map(|m| m.power).sum();
        let me = Some((id, self.obj(id).zcc));
        let after: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to == me)
            .collect();
        if after.is_empty() {
            return self.power(id) - later;
        }
        let mut g = self.clone();
        for x in after {
            g.obj_mut(x).attached_to = None;
        }
        g.power(id) - later
    }

    /// The mana value of permanent `id` (CR 202.3): X is 0, a face-down one's is 0, and a prototyped
    /// one's is its smaller cost's. (A transformed one's back face carries the front's cost.)
    fn w4e_mana_value(&self, id: ObjId) -> u32 {
        let d = self.def_of(id);
        match (self.obj(id).prototyped, d.mana_ext.prototype) {
            (true, Some((cost, ..))) => cost.mana_value(),
            _ => d.cost.mana_value(),
        }
    }

    /// The triggers whose tests pass go to `Game::triggered`, after those already there. Waits while a
    /// permanent's riot, devour, land or copy choice is still to be answered (asked before triggers go on the stack).
    pub(super) fn w4e_settle(&mut self) {
        if self.w4e.entries.is_empty() {
            return;
        }
        self.w4e_freeze();
        if self.w4e.entries.iter().any(|e| e.late) {
            return;
        }
        let entries = std::mem::take(&mut self.w4e.entries);
        let held = std::mem::take(&mut self.w4e.held);
        let mut done: Vec<(ObjId, StackKind, PlayerId)> = Vec::new();
        for h in &held {
            if self.has_left(h.item.controller) {
                continue;
            }
            let ok = h.read == Some((true, true)) || (!h.test.no_mana_spent && h.read == Some((true, false)));
            if !h.test.grouped && !h.test.once_each_turn {
                if ok {
                    self.triggered.push(h.item.clone());
                }
                continue;
            }
            let key = (h.item.source, h.item.kind, h.item.controller);
            if done.contains(&key) {
                continue;
            }
            done.push(key);
            let same: Vec<&W4cHeld> = held
                .iter()
                .filter(|o| (o.item.source, o.item.kind, o.item.controller) == key)
                .filter(|o| o.read.is_some_and(|r| r.0))
                .collect();
            // "If none of them were cast ...": one that was paid for spoils its whole group.
            let spoiled: Vec<u32> = same
                .iter()
                .filter(|o| o.test.no_mana_spent && o.read == Some((true, false)))
                .map(|o| entries[o.entry].group)
                .collect();
            let mut which: Vec<usize> = same
                .iter()
                .map(|o| o.entry)
                .filter(|&i| !spoiled.contains(&entries[i].group))
                .collect();
            which.sort_unstable();
            let all = which.clone();
            which.dedup();
            // Panharmonicon: as many times as for the one of them that makes it trigger most.
            let times = which
                .iter()
                .map(|i| all.iter().filter(|&x| x == i).count())
                .max()
                .unwrap_or(0);
            let StackKind::Trigger(n) = h.item.kind else {
                continue;
            };
            if times == 0 || (h.test.once_each_turn && !self.first_trigger_this_turn(h.item.source, n)) {
                continue;
            }
            let item = StackItem {
                targets: Vec::new(),
                extra: Some(entries[which[0]].id),
                amount: which.len() as i32,
                ..h.item.clone()
            };
            self.triggered.extend(std::iter::repeat_n(item, times));
        }
    }

    /// `p` cast the spell `card`: "whenever a player casts a spell from a graveyard".
    pub(super) fn w4e_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if !self.obj(card).graveyard_origin {
            return;
        }
        for src in self.battlefield.clone() {
            if self.lost_abilities(src) {
                continue;
            }
            let q = self.obj(src).controller;
            for n in 0..self.def_of(src).triggers.len() {
                let When::W4cEntersGraveyardSpell { yours } = self.def_of(src).triggers[n].when else {
                    continue;
                };
                if !yours || (p == q && self.obj(card).owner == q) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        about: Some(p),
                        ..Game::casting(src, q)
                    });
                }
            }
        }
    }

    /// `id` enters with a +1/+1 counter for each other permanent of a type its controller controls: those
    /// already there, not the ones entering at the same time (CR 614.12).
    pub(super) fn w4e_enters_with_counters(&mut self, id: ObjId) {
        let Some(sub) = self.def_of(id).mana_ext.w4c_enters.counter_per_other else {
            return;
        };
        if self.lost_abilities(id) {
            return;
        }
        let with_it = |x: ObjId| self.w4e.entries.iter().any(|e| e.id == x && e.group == 0);
        let n = self
            .permanents(self.obj(id).controller)
            .filter(|&x| x != id && !with_it(x) && self.has_subtype(x, sub))
            .count();
        self.enter_add_counters(id, n as i32);
    }

    /// Resolves this lane's effects (`run_effect`).
    pub(super) fn w4e_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cEntersEffect) {
        match e {
            W4cEntersEffect::EnteredDealsPower { to } => {
                let Some(&Chosen::Object(a, zcc)) = item.targets.first() else {
                    return;
                };
                let o = self.obj(a);
                let power = if o.zone == Zone::Battlefield && o.zcc == zcc {
                    self.power(a)
                } else {
                    o.last_power
                };
                let to = to as usize;
                let target = match item.targets.get(to) {
                    Some(&Chosen::Player(q)) if legal[to] => Target::Player(q),
                    Some(&Chosen::Object(x, _)) if legal[to] => Target::Object(x),
                    _ => return,
                };
                if power > 0 {
                    self.deal_damage(a, target, power);
                }
            }
            W4cEntersEffect::PumpAllExceptSubtype {
                sub,
                power,
                toughness,
            } => {
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !self.has_subtype(c, sub))
                    .collect();
                for obj in ids {
                    let zcc = self.obj(obj).zcc;
                    self.until_eot.push(Modifier {
                        obj,
                        zcc,
                        power,
                        toughness,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cEntersEffect::OwnerLosesManaValue => {
                let Some(&Chosen::Object(c, zcc)) = item.targets.first() else {
                    return;
                };
                let o = self.obj(c);
                let owner = o.owner;
                let n = if o.zone == Zone::Battlefield && o.zcc == zcc {
                    self.w4e_mana_value(c)
                } else {
                    let was = self.w4e.left.iter().find(|l| (l.0, l.1) == (c, zcc));
                    was.map_or(0, |l| l.2)
                };
                if n > 0 && !self.has_left(owner) {
                    self.lose_life(owner, n as i32);
                }
            }
            W4cEntersEffect::TargetBecomesMonarch(n) => {
                let n = n as usize;
                if let (Some(&Chosen::Player(q)), Some(true)) = (item.targets.get(n), legal.get(n)) {
                    self.monarch = Some((q, item.source));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ability, CardDef, Trigger, When};
    use std::sync::Arc;

    static FREE: W4cEntersTest = W4cEntersTest {
        this: W4cEntersSelf::Always,
        creature: true,
        nontoken: true,
        no_mana_spent: true,
        grouped: true,
        ..W4cEntersTest::ANOTHER
    };

    /// How many permanents each trigger of Satoru's kind is about, when three creatures enter as groups
    /// of `sizes`, each cast (or not) for that much mana. No card makes a cast creature enter together
    /// with another, so the group is put together here.
    fn amounts(sizes: &[usize], spent: [Option<u32>; 3]) -> Vec<i32> {
        let mut source = CardDef::creature("Source", "{1}{R}", 0, 4, Keywords::NONE);
        source.triggers.push(Trigger {
            when: When::W4cEnters(&FREE),
            ability: Ability::new(vec![], vec![]),
        });
        let bear = CardDef::creature("Bear", "{1}{R}", 2, 2, Keywords::NONE);
        let mut g = Game::empty(Arc::new(vec![source, bear]), 1, 0);
        g.add_card(0, 0, Zone::Battlefield);
        let bears: Vec<ObjId> = (0..3).map(|_| g.add_card(0, 1, Zone::Graveyard)).collect();
        let mut at = 0;
        for &n in sizes {
            let group = &bears[at..at + n];
            for (i, &c) in group.iter().enumerate() {
                g.move_to_under(c, 0);
                if let Some(mana) = spent[at + i] {
                    let o = g.obj_mut(c);
                    o.was_cast = true;
                    o.mana_spent = mana;
                }
            }
            g.entered_together(group);
            g.w4e_freeze();
            at += n;
        }
        assert!(g.triggered.is_empty());
        g.w4e_settle();
        g.triggered.iter().map(|t| t.amount).collect()
    }

    #[test]
    fn one_creature_that_was_paid_for_stops_its_group() {
        assert_eq!(amounts(&[3], [None; 3]), [3]);
        assert_eq!(amounts(&[3], [None, Some(0), None]), [3], "cast for no mana");
        assert_eq!(
            amounts(&[3], [None, Some(2), None]),
            [0; 0],
            "\"if none of them\""
        );
        assert_eq!(amounts(&[2, 1], [None, Some(2), None]), [1], "only its own group");
        assert_eq!(amounts(&[1, 2], [Some(2), None, None]), [2]);
    }
}
