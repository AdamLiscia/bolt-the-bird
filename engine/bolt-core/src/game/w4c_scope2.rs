//! Push 4 lane "scope2": the rest of the cards about groups of permanents, on top of lanes P5
//! (game/w4c_p5.rs) and scope (game/w4c_scope.rs).
//!
//! - [`W4cShield`]: "[Group] has protection from [everything, a mana value, creatures of the chosen
//!   type]". Protection stays in one place, `Game::protected_from_but`, so damage, attaching,
//!   blocking and targeting (CR 702.16) all follow.
//! - `When::W4cScope2GroupEnters`: "whenever one or more [group] enter", once for a simultaneous
//!   batch.
//! - `When::W4cScope2YouPlayLegendaryLand`: "whenever you play a legendary land".
//! - [`W4cScope2Effect`]: goad a group and count it, pump a group by the source's +1/+1 counters, and
//!   Armed and Armored's Vehicles, Dwarf and Equipment.
//! - Sludge Monster ([`W4cScopeExt::sludge`](super::w4c_scope::W4cScopeExt)): non-Horror creatures
//!   with slime counters lose all abilities (layer 6) and are 2/2 (layer 7b), in timestamp order
//!   with other effects that set power and toughness and with what other statics give.
//!
//! Every hook in the engine waits for a flag in [`W4cScope2State`], set only by a card that uses it.

use std::cell::Cell;

use super::w4c_p5::{P5Is, P5Static};
use super::*;

/// "[Group] has protection from ...", a static ability of its card (`W4cScopeExt::shield`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cShield {
    /// The group; the card's own protection is `Not(&Other)`.
    pub who: &'static [P5Is],
    pub from: W4cShieldFrom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cShieldFrom {
    /// "from everything" (CR 702.16j)
    Everything,
    /// "from mana value N or less"
    ManaValueAtMost(i32),
    /// "from mana value N or greater"
    ManaValueAtLeast(i32),
    /// "from each mana value of the chosen quality": enter mode 0 is odd, 1 even (zero is even).
    ManaValueOfChosenParity,
    /// "from creatures of the chosen type", asked for as the card enters
    /// (`Game::w4c_scope2_ask_type`).
    CreaturesOfChosenType,
}

/// This lane's effects (`W4cScopeEffect::Two`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cScope2Effect {
    /// Goad the group, and put a +1/+1 counter on the source for each creature goaded.
    GoadGroupCountersSelf(&'static [P5Is]),
    /// Put a +1/+1 counter on the source, if it's still the same object (CR 400.7).
    CounterSelf,
    /// The group gets +X/+X until end of turn, X being the +1/+1 counters on the source, as it last
    /// existed on the battlefield if it has left (CR 608.2h).
    PumpGroupPerSourceCounter(&'static [P5Is]),
    /// "Vehicles you control become artifact creatures until end of turn. Choose a Dwarf you control.
    /// Attach any number of Equipment you control to it."
    VehiclesThenArmDwarf,
}

/// What was already there when a Sludge Monster's effect began, so older than it (CR 613.7).
#[derive(Clone, Debug)]
struct Before {
    /// The Sludge Monster and its zone-change count.
    src: (ObjId, u32),
    turn: u32,
    /// Resolved effects on permanents, for the ones that had any.
    on: Vec<BeforeOn>,
    /// What was attached to what.
    attached: Vec<(ObjId, (ObjId, u32))>,
}

#[derive(Clone, Copy, Debug)]
struct BeforeOn {
    id: ObjId,
    zcc: u32,
    /// Its type changes for good, and those until end of that turn.
    changes: (usize, usize),
    eot_creature: Option<(u32, i32, i32, &'static str, Keywords)>,
    animated: bool,
    /// Toughness set by exchanges.
    toughness: usize,
    keywords: Keywords,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cScope2State {
    /// Some object has been a card with a [`W4cShield`].
    pub shields: bool,
    /// Some object has been a card with [`W4cShieldFrom::CreaturesOfChosenType`].
    pub types: bool,
    /// Some object has been a card with `When::W4cScope2GroupEnters`.
    pub enters: bool,
    /// Some object has been a card with `When::W4cScope2YouPlayLegendaryLand`.
    pub legendary_lands: bool,
    /// Some object has been a Sludge Monster.
    pub sludge: bool,
    /// Permanents whose creature type was asked for as they entered.
    asked: Vec<(ObjId, u32)>,
    /// This permanent's creature type is being asked for before this player gets priority.
    pub type_then: Option<(ObjId, PlayerId)>,
    /// The entry about to resolve, while its targets are checked: it's off the stack by then.
    pub judged: Option<StackItem>,
    /// The power and toughness of the tokens `Game::create_token` makes next.
    pub token_size: Option<(i32, i32)>,
    /// Armed and Armored is asking for the Dwarf, during this resolution (turn, count).
    dwarf: Option<(u32, u32)>,
    /// Armed and Armored is attaching to this Dwarf, during this resolution.
    arming: Option<(ObjId, (u32, u32))>,
    before: Vec<Before>,
}

thread_local! {
    /// A Sludge Monster check is asking for types, which are settled before abilities are lost
    /// (layer 4 before layer 6, CR 613.1): while it does, no slime counter takes abilities away.
    static TYPES_ONLY: Cell<bool> = const { Cell::new(false) };
}

struct TypesOnly;

impl TypesOnly {
    /// None inside another one.
    fn enter() -> Option<TypesOnly> {
        TYPES_ONLY.with(|c| (!c.replace(true)).then(|| TypesOnly))
    }
}

impl Drop for TypesOnly {
    fn drop(&mut self) {
        TYPES_ONLY.with(|c| c.set(false));
    }
}

impl Game {
    /// Sets this lane's flags (called from `note_def_gates`).
    pub(super) fn w4c_scope2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let ext = d.mana_ext.w4c_scope;
        let s = &mut self.w4c_scope2;
        s.shields |= ext.shield.is_some();
        s.types |= ext
            .shield
            .is_some_and(|w| w.from == W4cShieldFrom::CreaturesOfChosenType);
        s.sludge |= ext.sludge;
        for t in &d.triggers {
            s.enters |= matches!(t.when, When::W4cScope2GroupEnters(_));
            s.legendary_lands |= t.when == When::W4cScope2YouPlayLegendaryLand;
        }
    }

    // ---- protection ----

    /// Whether a [`W4cShield`] protects `id` from `source`.
    pub(super) fn w4c_scope2_shielded(&self, id: ObjId, source: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && self.battlefield.iter().any(|&x| {
                let Some(w) = self.def_of(x).mana_ext.w4c_scope.shield else {
                    return false;
                };
                let you = self.obj(x).controller;
                w.who.iter().all(|&t| self.w4c_p5_is(t, id, x, you, false))
                    && self.w4c_scope2_shield_covers(w.from, x, source)
                    && !self.lost_abilities(x)
            })
    }

    fn w4c_scope2_shield_covers(&self, from: W4cShieldFrom, x: ObjId, source: ObjId) -> bool {
        match from {
            W4cShieldFrom::Everything => true,
            W4cShieldFrom::ManaValueAtMost(n) => self.w4c_scope2_mana_value(source) <= n,
            W4cShieldFrom::ManaValueAtLeast(n) => self.w4c_scope2_mana_value(source) >= n,
            W4cShieldFrom::ManaValueOfChosenParity => {
                let even = self.w4c_scope2_mana_value(source) % 2 == 0;
                self.obj(x).chosen_mode == Some(u8::from(even))
            }
            W4cShieldFrom::CreaturesOfChosenType => {
                self.types_of(source).creature
                    && self
                        .obj(x)
                        .chosen_type
                        .as_deref()
                        .is_some_and(|t| self.has_subtype(source, t))
            }
        }
    }

    /// The mana value of `id`: a spell's is that of the half or prototype that was cast (CR 202.3d,
    /// 719.3b), its X included (202.3e); a permanent's that was prototyped is the prototype's.
    fn w4c_scope2_mana_value(&self, id: ObjId) -> i32 {
        let (o, d) = (self.obj(id), self.def_of(id));
        if o.eternalized {
            return 0; // no mana cost
        }
        let prototype = d.mana_ext.prototype.map(|p| p.0);
        let spell = self
            .items
            .iter()
            .chain(self.resolving.as_ref().map(|r| &r.item))
            .chain(self.choosing.as_ref().map(|c| &c.item))
            .chain(&self.w4c_scope2.judged)
            .filter(|_| o.zone != Zone::Battlefield)
            .find(|i| matches!(i.kind, StackKind::Spell | StackKind::SpellCopy) && i.source == id);
        let Some(i) = spell else {
            let cost = prototype.filter(|_| o.prototyped).unwrap_or(d.cost);
            return cost.mana_value() as i32;
        };
        let half = d
            .omen
            .as_ref()
            .filter(|_| i.mode == Some(OMEN_MODE) && !d.subsystems.split_card);
        let cost = match (half, prototype) {
            (Some(h), _) => h.cost, // an Adventure or Omen
            (None, Some(c)) if i.alt && d.alt_cost.is_none() => c,
            _ => self.cast_mana_cost(i), // a split card's half
        };
        cost.mana_value() as i32 + cost.x as i32 * i.x as i32
    }

    /// "As this creature enters, choose a creature type" for a [`W4cShield`], however it entered,
    /// before anyone can act (as `Game::lppd_ask_enter_choice`): a type of any creature or creature
    /// card everyone can see, or of one of its controller's cards. Whether it asked; then `p` gets
    /// priority.
    pub(super) fn w4c_scope2_ask_type(&mut self, p: PlayerId) -> bool {
        self.w4c_scope2.type_then = None; // the player who was asked may have left
        for x in self.battlefield.clone() {
            let zcc = self.obj(x).zcc;
            let typed = self
                .def_of(x)
                .mana_ext
                .w4c_scope
                .shield
                .is_some_and(|w| w.from == W4cShieldFrom::CreaturesOfChosenType);
            if !typed || self.obj(x).chosen_type.is_some() || self.w4c_scope2.asked.contains(&(x, zcc)) {
                continue;
            }
            self.w4c_scope2.asked.retain(|e| e.0 != x);
            self.w4c_scope2.asked.push((x, zcc));
            let q = self.obj(x).controller;
            let options = self.w4c_scope2_type_options(q);
            if !options.is_empty() {
                self.w4c_scope2.type_then = Some((x, p));
                self.ask(q, Decision::ChooseCreatureType { card: x, options });
                return true;
            }
        }
        false
    }

    /// The types of the creatures on the battlefield first (the list ends at 64), then of every
    /// commander in the command zone, of the creature cards in graveyards, and the ones `q` knows of
    /// (`Game::creature_types_known_to`). The rules let a player name any creature type (CR 205.3m);
    /// one that's on none of these isn't offered.
    fn w4c_scope2_type_options(&self, q: PlayerId) -> Vec<String> {
        let mut seen = self.battlefield.clone();
        for s in self.seats() {
            let commanders = [self.commanders[s], self.partners[s]].into_iter().flatten();
            seen.extend(commanders.filter(|&c| self.obj(c).zone == Zone::Command));
        }
        for s in self.seats() {
            seen.extend(self.players[s].graveyard.iter().copied());
        }
        let mut v: Vec<String> = Vec::new();
        for c in seen {
            if self.types_of(c).creature {
                for t in &self.def_of(c).subtypes {
                    if !NONCREATURE_SUBTYPES.contains(&t.as_str()) && !v.contains(t) {
                        v.push(t.clone());
                    }
                }
            }
        }
        for t in self.creature_types_known_to(q) {
            if !NONCREATURE_SUBTYPES.contains(&t.as_str()) && !v.contains(&t) {
                v.push(t);
            }
        }
        v.truncate(64);
        v.sort();
        v
    }

    /// The answer to `w4c_scope2_ask_type`.
    pub(super) fn w4c_scope2_type_chosen(&mut self, card: ObjId, t: String) {
        let then = self.w4c_scope2.type_then.take().map_or(self.active, |t| t.1);
        self.obj_mut(card).chosen_type = Some(t);
        if self.end_turn {
            self.end_the_turn();
        } else {
            self.give_priority(then);
        }
    }

    // ---- triggers ----

    /// `Game::create_token` for tokens whose size the effect gives ("an X/X"): they enter with it
    /// (CR 614.12), so what triggers for a size sees it.
    pub(super) fn w4c_scope2_create_sized(&mut self, p: PlayerId, def: usize, x: i32) {
        self.w4c_scope2.token_size = Some((x, x));
        self.create_token(p, def);
        for t in self.last_created.clone() {
            self.obj_mut(t).copy_base_pt = Some((x, x));
        }
    }

    /// `id` entered: `When::W4cScope2GroupEnters`.
    pub(super) fn w4c_scope2_entered(&mut self, id: ObjId) {
        for x in self.battlefield.clone() {
            self.w4c_scope2_batch(x, id);
        }
    }

    /// `cards` entered together but were moved one at a time: each also sees those moved before it
    /// (CR 603.6a; the ones after it were seen as they entered).
    pub(super) fn w4c_scope2_entered_together(&mut self, cards: &[ObjId]) {
        for (i, &x) in cards.iter().enumerate() {
            for &id in &cards[..i] {
                self.w4c_scope2_batch(x, id);
            }
        }
    }

    /// Adds `id` to `x`'s waiting triggers for a group it's in.
    fn w4c_scope2_batch(&mut self, x: ObjId, id: ObjId) {
        let there = |i: ObjId| self.obj(i).zone == Zone::Battlefield;
        if !there(x) || !there(id) || self.lost_abilities(x) {
            return;
        }
        let you = self.obj(x).controller;
        let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
        for (n, w) in whens.into_iter().enumerate() {
            if let When::W4cScope2GroupEnters(who) = w {
                if who.iter().all(|&t| self.w4c_p5_is(t, id, x, you, true)) {
                    self.batch_trigger(x, n, you);
                }
            }
        }
    }

    // ---- Sludge Monster ----

    /// Where in `Game::battlefield` the latest Sludge Monster is that affects `id`, a non-Horror
    /// creature with a slime counter on it. None while types are being asked for it.
    fn w4c_scope2_sludge_on(&self, id: ObjId) -> Option<usize> {
        let o = self.obj(id);
        if o.slime <= 0 || o.zone != Zone::Battlefield {
            return None;
        }
        let _layer4 = TypesOnly::enter()?;
        if !self.types_of(id).creature || self.has_subtype(id, "Horror") {
            return None;
        }
        // One that itself loses its abilities to slime still applies: its effect started before it
        // lost them (CR 613.6).
        self.battlefield
            .iter()
            .rposition(|&x| self.def_of(x).mana_ext.w4c_scope.sludge && !self.lost_abilities(x))
    }

    /// Whether `id` has lost all abilities to a Sludge Monster.
    pub(super) fn w4c_scope2_slimed(&self, id: ObjId) -> bool {
        self.w4c_scope2_sludge_on(id).is_some()
    }

    /// Remembers what's older than each Sludge Monster's effect, once for each (before priority).
    pub(super) fn w4c_scope2_note_before(&mut self) {
        let known = |g: &Game, x: ObjId| {
            let key = (x, g.obj(x).zcc);
            g.w4c_scope2.before.iter().any(|b| b.src == key)
        };
        let new: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).mana_ext.w4c_scope.sludge && !known(self, x))
            .collect();
        for x in new {
            let src = (x, self.obj(x).zcc);
            let mut b = Before {
                src,
                turn: self.turn,
                on: Vec::new(),
                attached: Vec::new(),
            };
            for &id in &self.battlefield {
                let o = self.obj(id);
                if let Some(to) = o.attached_to {
                    b.attached.push((id, to));
                }
                let forever = self.type_changes(id).filter(|c| c.turn == u32::MAX).count();
                let on = BeforeOn {
                    id,
                    zcc: o.zcc,
                    changes: (forever, self.type_changes(id).count() - forever),
                    eot_creature: self.eot_creature(id),
                    animated: o.animated.is_some(),
                    toughness: self.w4c_scope2_toughness_sets(id).count(),
                    keywords: o.granted.with(o.keyword_counters),
                };
                let any = on.changes != (0, 0)
                    || on.eot_creature.is_some()
                    || on.animated
                    || on.toughness > 0
                    || on.keywords != Keywords::NONE;
                if any {
                    b.on.push(on);
                }
            }
            self.w4c_scope2.before.retain(|b| b.src.0 != x);
            self.w4c_scope2.before.push(b);
        }
    }

    fn w4c_scope2_toughness_sets(&self, id: ObjId) -> impl Iterator<Item = i32> + '_ {
        let zcc = self.obj(id).zcc;
        self.lpn
            .toughness
            .iter()
            .filter(move |e| e.0 == id && e.1 == zcc)
            .map(|e| e.2)
    }

    /// What was there before the Sludge Monster at `at`. None before that has been noted, when
    /// everything there is older.
    fn w4c_scope2_before(&self, at: usize) -> Option<&Before> {
        let x = self.battlefield[at];
        let src = (x, self.obj(x).zcc);
        self.w4c_scope2.before.iter().find(|b| b.src == src)
    }

    /// Whether the permanent at `i`'s effect on `id` is newer than the Sludge Monster's at `at`: it
    /// entered later, or became attached to `id` later (CR 613.7d, 613.7e).
    fn w4c_scope2_newer(&self, i: usize, id: ObjId, at: usize) -> bool {
        let x = self.battlefield[i];
        i > at
            || (self.obj(x).attached_to == Some((id, self.obj(id).zcc))
                && self
                    .w4c_scope2_before(at)
                    .is_some_and(|b| !b.attached.contains(&(x, (id, self.obj(id).zcc)))))
    }

    /// The base power and toughness of `id`, a creature a Sludge Monster affects: 2/2, or what a
    /// newer effect set (CR 613.4b).
    pub(super) fn w4c_scope2_slimed_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let at = self.w4c_scope2_sludge_on(id)?;
        let o = self.obj(id);
        let before = self.w4c_scope2_before(at);
        let on = before.and_then(|b| b.on.iter().find(|e| e.id == id && e.zcc == o.zcc));
        // Permanents' statics, the newest last.
        let mut from_static = None;
        let mut toughness = None;
        for (i, &x) in self.battlefield.iter().enumerate() {
            if !self.w4c_scope2_newer(i, id, at) {
                continue;
            }
            let d = self.def_of(x);
            let mine = self.obj(x).controller == o.controller;
            let attached = self.obj(x).attached_to == Some((id, o.zcc));
            let sets = d.statics.iter().find(|s| {
                attached && s.base_pt.is_some() && (s.lose_abilities || s.scope == Scope::Attached)
            });
            let pt = if let Some(s) = sets {
                s.base_pt // Darksteel Mutation, Super State
            } else if d.lp_pd.other_creatures_base_one_one && x != id {
                Some((1, 1)) // Godhead of Awe
            } else if d.gr_pc.your_creatures_base_six && mine {
                Some((6, 6)) // March of the World Ooze
            } else if d.lp_pb.g13_gallery && mine {
                self.g13_gallery_pt(id) // Porcelain Gallery
            } else if self.bello_for(id) == Some(x) {
                Some((4, 4))
            } else if d.swamps_are_creatures && self.belled(id) {
                Some((1, 1)) // Kormus Bell
            } else {
                None
            };
            let one = d.opponents_creatures_base_toughness_one && !mine; // Maha
            if (pt.is_none() && !one) || self.lost_abilities(x) {
                continue;
            }
            if one {
                toughness = Some(1);
            } else {
                from_static = pt;
                toughness = None;
            }
        }
        // Resolved effects.
        let mut change = None;
        let mut none = 0;
        let (mut forever, mut that_turn) = on.map_or((0, 0), |e| e.changes);
        let noted = before.map(|b| b.turn);
        for c in self.type_changes(id) {
            let left = if c.turn == u32::MAX {
                &mut forever
            } else if noted == Some(c.turn) {
                &mut that_turn
            } else {
                &mut none
            };
            if noted.is_none() || *left > 0 {
                *left = left.saturating_sub(1); // older
            } else if c.base_pt.is_some() {
                change = c.base_pt;
            }
        }
        let d = self.def_of(id);
        let form = self
            .eot_creature(id)
            .filter(|e| noted.is_some() && on.and_then(|b| b.eot_creature) != Some(*e))
            // Crewing makes a Vehicle a creature and sets nothing.
            .filter(|e| e.3 != "Vehicle" || (e.1, e.2) != (d.power, d.toughness))
            .map(|e| (e.1, e.2));
        let animated = o
            .animated
            .filter(|_| noted.is_some() && !on.is_some_and(|b| b.animated));
        let resolved = change.or(form).or(animated);
        let (p, t) = resolved.or(from_static).unwrap_or((2, 2));
        let exchanged = self
            .w4c_scope2_toughness_sets(id)
            .skip(on.map_or(0, |e| e.toughness))
            .last()
            .filter(|_| noted.is_some());
        let toughness = exchanged.or(toughness.filter(|_| resolved.is_none()));
        Some((p, toughness.unwrap_or(t)))
    }

    /// What to add to the power and toughness worked out from an Aura that takes `id`'s abilities
    /// and sets both (`Game::ability_loss`), so that a Sludge Monster newer than it counts instead.
    pub(super) fn w4c_scope2_over_aura(&self, id: ObjId) -> (i32, i32) {
        let aura = self.ability_loss(id).filter(|_| !self.loses_abilities_only(id));
        match (aura, self.w4c_scope2_slimed_pt(id)) {
            (Some(a), Some(s)) => (s.0 - a.0, s.1 - a.1),
            _ => (0, 0),
        }
    }

    /// The static `s` of `src` as it applies to `id`: without the abilities it gives if a Sludge
    /// Monster's effect, newer than it, took them (CR 613.7). Its bonuses stay (layer 7c).
    pub(super) fn w4c_scope2_static(&self, src: ObjId, id: ObjId, mut s: Static) -> Static {
        let gives = s.keywords != Keywords::NONE
            || s.protection != [false; 5]
            || matches!(s.scope, Scope::W4cP5(g)
                if g.ward > 0 || g.landwalk.is_some() || g.protection_from.is_some());
        if !gives || self.obj(id).slime <= 0 {
            return s;
        }
        let Some(at) = self.w4c_scope2_sludge_on(id) else {
            return s;
        };
        let i = self.battlefield.iter().position(|&x| x == src);
        if i.is_some_and(|i| !self.w4c_scope2_newer(i, id, at)) {
            s.keywords = Keywords::NONE;
            s.protection = [false; 5];
            if let Scope::W4cP5(g) = s.scope {
                s.scope = Scope::W4cP5(P5Static {
                    ward: 0,
                    landwalk: None,
                    protection_from: None,
                    ..g
                });
            }
        }
        s
    }

    /// `printed`, or for a creature a Sludge Monster affects (and nothing else takes abilities from)
    /// the keywords and keyword counters it was given for good after that began.
    pub(super) fn w4c_scope2_kept(&self, id: ObjId, printed: Keywords) -> Keywords {
        let Some(at) = self.w4c_scope2_sludge_on(id) else {
            return printed;
        };
        let otherwise = {
            let _no_slime = TypesOnly::enter();
            self.lost_abilities(id)
        };
        let Some(b) = self.w4c_scope2_before(at).filter(|_| !otherwise) else {
            return printed;
        };
        let o = self.obj(id);
        let older =
            b.on.iter()
                .find(|e| e.id == id && e.zcc == o.zcc)
                .map_or(Keywords::NONE, |e| e.keywords);
        printed.with(o.granted.with(o.keyword_counters).without(older))
    }

    // ---- effects ----

    pub(super) fn w4c_scope2_effect(&mut self, item: &StackItem, e: W4cScope2Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cScope2Effect::GoadGroupCountersSelf(who) => {
                let until = self.next_turn_of(p);
                let ids = self.w4c_p5_group(who, src, p);
                for &id in &ids {
                    let zcc = self.obj(id).zcc;
                    self.goaded.push((id, zcc, until, p));
                }
                if self.still_same_source(item) {
                    self.add_counters(src, ids.len() as i32); // none unless it's on the battlefield
                }
            }
            W4cScope2Effect::CounterSelf => {
                if self.still_same_source(item) {
                    self.add_counters(src, 1);
                }
            }
            W4cScope2Effect::PumpGroupPerSourceCounter(who) => {
                let o = self.obj(src);
                let x = if o.zone == Zone::Battlefield && self.still_same_source(item) {
                    o.counters
                } else {
                    o.last_counters.0
                };
                if x > 0 {
                    let ids = self.w4c_p5_group(who, src, p);
                    self.w4c_p5_until_eot(ids, x, x, Keywords::NONE);
                }
            }
            W4cScope2Effect::VehiclesThenArmDwarf => {
                let turn = self.turn;
                for id in self.w4c_p5_group(&[P5Is::You, P5Is::Subtype("Vehicle")], src, p) {
                    if !self.types_of(id).creature {
                        // As crewing it does.
                        let d = self.def_of(id);
                        let form = (turn, d.power, d.toughness, "Vehicle", Keywords::NONE);
                        self.obj_mut(id).eot_creature = Some(form);
                    }
                }
                let cards = self.w4c_p5_group(&[P5Is::You, P5Is::Subtype("Dwarf")], src, p);
                match cards.len() {
                    0 => {}
                    1 => self.w4c_scope2_arm(p, cards[0]),
                    _ => {
                        self.w4c_scope2.dwarf = Some((turn, self.resolutions_this_turn));
                        self.ask(
                            p,
                            Decision::PickOneOf {
                                cards,
                                to_hand: false,
                            },
                        );
                    }
                }
            }
        }
    }

    /// Whether `Decision::PickOneOf` is Armed and Armored's choice of a Dwarf.
    pub(super) fn w4c_scope2_choosing_dwarf(&self) -> bool {
        self.w4c_scope2.dwarf == Some((self.turn, self.resolutions_this_turn))
    }

    /// Whether Armed and Armored is attaching Equipment to `to`.
    pub(super) fn w4c_scope2_arming(&self, to: ObjId) -> bool {
        self.w4c_scope2.arming == Some((to, (self.turn, self.resolutions_this_turn)))
    }

    /// Armed and Armored: `p` chose the Dwarf `to`. Asks for the next Equipment to attach to it, if
    /// there's one that could be.
    pub(super) fn w4c_scope2_arm(&mut self, p: PlayerId, to: ObjId) {
        self.w4c_scope2.dwarf = None;
        self.w4c_scope2.arming = None;
        let d = Decision::LpClAttachEquipment { to };
        if self.lpcl_answers(p, &d).len() > 1 {
            self.w4c_scope2.arming = Some((to, (self.turn, self.resolutions_this_turn)));
            self.ask(p, d);
        }
    }

    /// Armed and Armored: an Equipment was picked for `to`, or no more.
    pub(super) fn w4c_scope2_armed(&mut self, p: PlayerId, to: ObjId, a: Action) {
        self.w4c_scope2.arming = None;
        let more = matches!(a, Action::Pick(_));
        self.lpcl_decide(p, Decision::LpClAttachEquipment { to }, a);
        if more {
            self.w4c_scope2_arm(p, to);
        }
    }
}
