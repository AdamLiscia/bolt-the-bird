//! Push 4 core, lane type: effects that change what a permanent is (CR 613.1d-613.1f, 613.4b): card
//! types and subtypes, colors, base power and toughness, and losing abilities or one keyword.
//!
//! [`W4cTypeEffect::Become`] is a resolved effect: a [`W4cBecome`] says what changes, until end of
//! turn or for as long as the permanent stays. It's kept as a [`TypeChange`] with the parts that
//! struct lacks in [`W4cTypeChange`], so everything that reads type changes reads these too.
//!
//! **Timestamps** (CR 613.7). While [`W4cTypeState::on`], every permanent, type change and
//! until-end-of-turn creature form has a stamp, given by [`Game::w4ty_tick`] when it's first seen (each
//! state-based check, and before one of this lane's effects applies). Within a layer the hooks
//! below compare this lane's stamps with the others', and answer only where this lane's change is
//! the one that counts; otherwise the engine's own answer stands.
//!
//! `on` is set the first time one of this lane's effects resolves. Until then nothing here runs, and
//! no order is lost: this lane's effect is newer than all that was there before it, and the order
//! among the others isn't this lane's to decide.

use std::cell::Cell;

use super::*;

/// What a permanent becomes. The default changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBecome {
    /// A creature in addition to its other types.
    pub creature: bool,
    /// An artifact in addition to its other types.
    pub artifact: bool,
    /// These subtypes in addition to its others.
    pub subtypes: &'static [&'static str],
    /// This creature type and no other ("becomes a blue Frog"). Its card types stay (CR 205.1b).
    pub only_creature_type: Option<&'static str>,
    pub all_creature_types: bool,
    pub no_creature_types: bool,
    /// These colors and no others.
    pub colors: Option<[bool; 5]>,
    /// These colors in addition to its others.
    pub add_colors: [bool; 5],
    pub base_pt: Option<W4cPt>,
    pub keywords: Keywords,
    pub lose_abilities: bool,
}

/// Where a base power and toughness comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPt {
    Fixed(i32, i32),
    /// The source's power and toughness as this resolves (CR 608.2h), or as it last was.
    Source,
    /// The greatest mana value among your commanders, as this resolves.
    GreatestCommanderManaValue,
    /// It gains "This creature's power and toughness are each equal to the number of lands you
    /// control": counted continuously for its controller, and gone if it loses its abilities after.
    LandsYouControl,
}

/// The parts of a [`TypeChange`] this lane adds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTypeChange {
    /// It's one of this lane's.
    pub mine: bool,
    /// Its timestamp (CR 613.7b), for any type change; 0 before the next tick.
    pub stamp: u32,
    pub only_creature_type: Option<&'static str>,
    pub no_creature_types: bool,
    pub add_colors: [bool; 5],
    /// `Fixed` or `LandsYouControl`: the rest are worked out as the effect resolves.
    pub base_pt: Option<W4cPt>,
    pub keywords: Keywords,
}

/// Which permanents change. A group is fixed as the effect resolves (CR 611.2c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypeWho {
    /// The target in this slot.
    Slot(u8),
    /// The source, if it's still the same object (CR 400.7).
    Source,
    /// Each creature the target player in this slot controls.
    CreaturesOfPlayer(u8),
    /// Each other permanent you control with this subtype.
    OtherYours(&'static str),
}

/// Lane type's effects ([`Effect::LaneW4cType`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypeEffect {
    /// "[These] become ...": until end of turn, or (`for_good`) with no duration.
    Become {
        who: W4cTypeWho,
        how: W4cBecome,
        for_good: bool,
    },
    /// "Return target ... card to the battlefield [under your control]. It's a ...": it enters as that
    /// already (CR 611.2e).
    ReturnAs { slot: u8, how: W4cBecome },
}

/// A permanent's stamps.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    /// Its zone-change count and face: a new object or face has a new timestamp (CR 613.7f, 613.7g).
    face: Option<(u32, bool, bool)>,
    /// So does an Aura or Equipment as it becomes attached (CR 613.7e).
    attached_to: Option<(ObjId, u32)>,
    stamp: u32,
    eot: Option<(u32, i32, i32, &'static str, Keywords)>,
    eot_stamp: u32,
    /// The stage it has reached and its "becomes a ... creature" form without a duration
    /// (`Object::stage`, `Object::animated`).
    form: (u8, Option<(i32, i32)>),
    form_stamp: u32,
}

/// Abilities a resolved effect took from a permanent, for keywords given to it since (CR 613.7).
#[derive(Clone, Copy, Debug)]
struct Loss {
    id: ObjId,
    zcc: u32,
    turn: u32,
    stamp: u32,
    /// The keywords it had just before.
    before: Keywords,
    granted: Keywords,
    counters: Keywords,
    next_turn: Keywords,
    emblems: usize,
}

/// A permanent this lane changed, as it was on the battlefield, while it leaves (CR 603.10a).
#[derive(Clone, Copy, Debug)]
struct Leaving {
    id: ObjId,
    types: Types,
    lost_abilities: bool,
}

/// Lane type's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTypeState {
    pub on: bool,
    clock: u32,
    seen: Vec<Seen>,
    /// The stamps of `lpn.toughness`'s entries, in its order (Tree of Perdition).
    trees: Vec<u32>,
    losses: Vec<Loss>,
    leaving: Vec<Leaving>,
}

thread_local! {
    /// The next `keywords` call answers without this lane's changes.
    static PLAIN: Cell<bool> = const { Cell::new(false) };
    /// The next `statics_on_giving` leaves out sources no newer than this stamp.
    static NEWER_THAN: Cell<u32> = const { Cell::new(0) };
}

/// The stamp the statics being asked for must be newer than (0: all of them). Taken, so that what
/// those statics ask in turn isn't filtered.
#[inline]
pub(super) fn take_newer_than() -> u32 {
    NEWER_THAN.with(|c| c.replace(0))
}

/// Subtypes that aren't creature types and aren't in `NONCREATURE_SUBTYPES` (CR 205.3g-205.3q).
const MORE_NONCREATURE_SUBTYPES: [&str; 26] = [
    "Attraction",
    "Background",
    "Blood",
    "Bobblehead",
    "Cartouche",
    "Case",
    "Contraption",
    "Fortification",
    "Gold",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Lesson",
    "Map",
    "Omen",
    "Plan",
    "Planet",
    "Powerstone",
    "Role",
    "Room",
    "Rune",
    "Spacecraft",
    "Stone",
    "Trap",
    "Adventure",
];

/// "Can't be blocked" and "can't block" from something else aren't abilities it has (CR 113.1).
fn not_abilities() -> Keywords {
    Keywords::UNBLOCKABLE.with(Keywords::CANT_BLOCK)
}

fn is_creature_type(s: &str) -> bool {
    !NONCREATURE_SUBTYPES.contains(&s) && !MORE_NONCREATURE_SUBTYPES.contains(&s)
}

/// Cards with `*` for power or toughness: their counting bonus is that `*` (CR 604.3), which a base
/// power and toughness set by an effect replaces (CR 613.4a, 613.4b).
const STARS: [&str; 51] = [
    "Adeline, Resplendent Cathar",
    "Ashaya, Soul of the Wild",
    "Barrowgoyf",
    "Beanstalk Giant // Fertile Footsteps",
    "Body of Knowledge",
    "Bronze Guardian",
    "Broodstar",
    "Brotherhood Vertibird",
    "Consuming Aberration",
    "Cruel Somnophage // Can't Wake Up",
    "Cultivator Colossus",
    "Dakkon Blackblade",
    "Darksteel Juggernaut",
    "Dungrove Elder",
    "Enigma Drake",
    "Filigree Attendant",
    "Geist-Honored Monk",
    "Greensleeves, Maro-Sorcerer",
    "Harmonious Grovestrider",
    "Haughty Djinn",
    "Jagged-Scar Archers",
    "Katilda, Dawnhart Martyr // Katilda's Rising Dawn",
    "Lhurgoyf",
    "Lord of Extinction",
    "Lumra, Bellow of the Woods",
    "Malignus",
    "Master of Etherium",
    "Mirkwood Pathmaker",
    "Molimo, Maro-Sorcerer",
    "Mortivore",
    "Multani, Maro-Sorcerer",
    "Necrogoyf",
    "Nighthawk Scavenger",
    "Pack Rat",
    "Polygoyf",
    "Psychosis Crawler",
    "Seraph of the Masses",
    "Serra Avatar",
    "Sewer Nemesis",
    "Silverwing Squadron",
    "Spellheart Chimera",
    "Suki, Kyoshi Warrior",
    "Tarmogoyf",
    "Tishana, Voice of Thunder",
    "Titania, Gaea Incarnate",
    "Uchuulon",
    "Ulvenwald Hydra",
    "Wayfaring Temple",
    "Wintermoor Commander",
    "Zendikar Incarnate",
    "Zurgo's Vanguard",
];

impl Game {
    // ------------------------------------------------------------------ timestamps

    /// Stamps what's new since the last tick, in the battlefield's order.
    pub(super) fn w4ty_tick(&mut self) {
        let turn = self.turn;
        for i in 0..self.battlefield.len() {
            let id = self.battlefield[i];
            let n = id.0 as usize;
            if self.w4ty.seen.len() <= n {
                self.w4ty
                    .seen
                    .resize(self.objects.len().max(n + 1), Seen::default());
            }
            let o = &self.objects[n];
            let face = Some((o.zcc, o.face_down, o.transformed));
            let (attached_to, eot, form) = (o.attached_to, o.eot_creature, (o.stage, o.animated));
            let unstamped = o.type_changes.iter().any(|c| c.w4c_type.stamp == 0);
            let mut s = self.w4ty.seen[n];
            if s.face != face || (attached_to.is_some() && s.attached_to != attached_to) {
                self.w4ty.clock += 1;
                s.stamp = self.w4ty.clock;
                if s.face.map(|f| f.0) != face.map(|f| f.0) {
                    (s.eot, s.form) = (None, (0, None));
                }
                s.face = face;
            }
            s.attached_to = attached_to;
            if s.eot != eot {
                self.w4ty.clock += 1;
                (s.eot, s.eot_stamp) = (eot, self.w4ty.clock);
            }
            if s.form != form {
                self.w4ty.clock += 1;
                (s.form, s.form_stamp) = (form, self.w4ty.clock);
            }
            self.w4ty.seen[n] = s;
            if unstamped {
                for c in &mut self.objects[n].type_changes {
                    if c.w4c_type.stamp == 0 {
                        self.w4ty.clock += 1;
                        c.w4c_type.stamp = self.w4ty.clock;
                    }
                }
            }
        }
        while self.w4ty.trees.len() < self.lpn.toughness.len() {
            self.w4ty.clock += 1;
            self.w4ty.trees.push(self.w4ty.clock);
        }
        if !self.w4ty.losses.is_empty() {
            let mut losses = std::mem::take(&mut self.w4ty.losses);
            losses.retain(|l| self.obj(l.id).zcc == l.zcc && (l.turn == u32::MAX || l.turn == turn));
            self.w4ty.losses = losses;
        }
    }

    /// `id` was just given an until-end-of-turn creature form: a new timestamp, even if the form is
    /// the one it had.
    pub(super) fn w4ty_formed(&mut self, id: ObjId) {
        self.w4ty_tick();
        self.w4ty.clock += 1;
        let clock = self.w4ty.clock;
        if let Some(s) = self.w4ty.seen.get_mut(id.0 as usize) {
            s.eot_stamp = clock;
        }
    }

    /// The timestamp of a permanent's static abilities (CR 613.7a). One not seen yet is the newest.
    pub(super) fn w4ty_stamp(&self, id: ObjId) -> u32 {
        let o = self.obj(id);
        match self.w4ty.seen.get(id.0 as usize) {
            Some(s)
                if s.face == Some((o.zcc, o.face_down, o.transformed))
                    && (o.attached_to.is_none() || s.attached_to == o.attached_to) =>
            {
                s.stamp
            }
            _ => u32::MAX,
        }
    }

    /// The timestamp of `id`'s creature form until end of turn (`Game::eot_creature`).
    fn w4ty_eot_stamp(&self, id: ObjId) -> u32 {
        match self.w4ty.seen.get(id.0 as usize) {
            Some(s) if s.eot == self.obj(id).eot_creature => s.eot_stamp,
            _ => u32::MAX,
        }
    }

    /// The timestamp of `id`'s newest stage or lasting form.
    fn w4ty_form_stamp(&self, id: ObjId) -> u32 {
        let o = self.obj(id);
        match self.w4ty.seen.get(id.0 as usize) {
            Some(s) if s.form == (o.stage, o.animated) => s.form_stamp,
            _ => u32::MAX,
        }
    }

    fn change_stamp(c: &TypeChange) -> u32 {
        match c.w4c_type.stamp {
            0 => u32::MAX,
            s => s,
        }
    }

    /// The statics that apply to `id` (giving `sub`, if any) from sources newer than `after`.
    fn w4ty_statics_after(&self, id: ObjId, sub: Option<&str>, after: u32) -> Vec<Static> {
        NEWER_THAN.with(|c| c.set(after));
        self.statics_on_giving(id, sub).collect()
    }

    /// The Auras and Equipment attached to `id` that have their abilities.
    fn w4ty_attached(&self, id: ObjId) -> impl Iterator<Item = ObjId> + '_ {
        let here = Some((id, self.obj(id).zcc));
        self.battlefield
            .iter()
            .copied()
            .filter(move |&a| self.obj(a).attached_to == here && !self.lost_abilities(a))
    }

    // ------------------------------------------------------------------ effects

    pub(super) fn w4ty_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTypeEffect) {
        self.w4ty.on = true;
        self.w4ty_tick();
        match e {
            W4cTypeEffect::Become { who, how, for_good } => {
                let ids: Vec<ObjId> = match who {
                    W4cTypeWho::Slot(n) => Game::slot_object(item, legal, n).into_iter().collect(),
                    W4cTypeWho::Source => {
                        let same = item.source_zcc.is_none_or(|z| z == self.obj(item.source).zcc);
                        same.then_some(item.source).into_iter().collect()
                    }
                    W4cTypeWho::CreaturesOfPlayer(n) => self
                        .players_for(item, legal, Who::TargetPlayer(n))
                        .into_iter()
                        .flat_map(|p| self.creatures(p))
                        .collect(),
                    W4cTypeWho::OtherYours(sub) => self
                        .permanents(item.controller)
                        .filter(|&x| x != item.source && self.has_subtype(x, sub))
                        .collect(),
                };
                let change = self.w4ty_change(item, how, for_good);
                for &id in &ids {
                    if self.obj(id).zone == Zone::Battlefield {
                        if how.lose_abilities {
                            self.w4ty_lose(id, change.turn, change.w4c_type.stamp);
                        }
                        self.add_type_change(id, change);
                    }
                }
            }
            W4cTypeEffect::ReturnAs { slot, how } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Graveyard {
                    return;
                }
                // CR 611.2e: it's already changed as it enters, so abilities that look at what
                // enters see it. It's written for the object it's about to be.
                let zcc = self.obj(id).zcc + 1;
                let change = TypeChange {
                    zcc,
                    ..self.w4ty_change(item, how, true)
                };
                self.obj_mut(id).type_changes.push(change);
                self.move_to_under(id, item.controller);
                let o = self.obj_mut(id);
                if o.zone != Zone::Battlefield || o.zcc != zcc {
                    o.type_changes.retain(|c| *c != change); // it never entered
                }
            }
        }
    }

    /// `how` as a type change made now: amounts are worked out once (CR 608.2h, 611.2d).
    fn w4ty_change(&mut self, item: &StackItem, how: W4cBecome, for_good: bool) -> TypeChange {
        let base_pt = how.base_pt.map(|pt| match pt {
            W4cPt::Source => {
                let o = self.obj(item.source);
                let same = item.source_zcc.is_none_or(|z| z == o.zcc);
                let (p, t) = if same && o.zone == Zone::Battlefield {
                    (self.power(item.source), self.toughness(item.source))
                } else {
                    (o.last_power, o.last_toughness)
                };
                W4cPt::Fixed(p, t)
            }
            W4cPt::GreatestCommanderManaValue => {
                let p = item.controller;
                let mv = [self.commanders[p], self.partners[p]]
                    .into_iter()
                    .flatten()
                    .map(|c| self.w4ty_mana_value(c))
                    .max()
                    .unwrap_or(0) as i32;
                W4cPt::Fixed(mv, mv)
            }
            pt => pt,
        });
        self.w4ty.clock += 1;
        TypeChange {
            turn: if for_good { u32::MAX } else { self.turn },
            colors: how.colors,
            artifact: how.artifact,
            creature: how.creature,
            subtypes: how.subtypes,
            all_creature_types: how.all_creature_types,
            lose_abilities: how.lose_abilities,
            w4c_type: W4cTypeChange {
                mine: true,
                stamp: self.w4ty.clock,
                only_creature_type: how.only_creature_type,
                no_creature_types: how.no_creature_types,
                add_colors: how.add_colors,
                base_pt,
                keywords: how.keywords,
            },
            ..TypeChange::default()
        }
    }

    /// An object's mana value (CR 202.3): X counts only on the stack (CR 202.3e).
    fn w4ty_mana_value(&self, id: ObjId) -> u32 {
        let o = self.obj(id);
        if o.eternalized {
            return 0; // no mana cost
        }
        let cost = &self.def_of(id).cost;
        let x = if o.zone == Zone::Stack { o.x as u32 } else { 0 };
        cost.mana_value() + cost.x as u32 * x
    }

    /// Before `id` loses all abilities: what other effects gave it until end of turn goes with
    /// them, and what lasts longer is recorded, to come back when the loss ends.
    fn w4ty_lose(&mut self, id: ObjId, turn: u32, stamp: u32) {
        let zcc = self.obj(id).zcc;
        let before = self.keywords(id).without(not_abilities());
        if let Some(ms) = self.until_eot.0.get_mut(&id) {
            for m in ms.iter_mut().filter(|m| m.zcc == zcc) {
                m.keywords = m.keywords.without(m.keywords.without(not_abilities()));
                m.dies = None;
            }
        }
        let now = self.turn;
        self.protection_grants
            .retain(|g| !(g.0 == id && g.1 == zcc && g.3 == now));
        self.type_protection_grants
            .retain(|g| !(g.0 == id && g.1 == zcc && g.3 == now));
        self.colorless_protection_grants
            .retain(|g| !(g.0 == id && g.1 == zcc && g.2 == now));
        self.infect_until_eot.retain(|g| !(g.0 == id && g.1 == zcc));
        self.toxic_until_eot.retain(|g| !(g.0 == id && g.1 == zcc));
        let o = self.obj(id);
        let loss = Loss {
            id,
            zcc,
            turn,
            stamp,
            before,
            granted: o.granted,
            counters: o.keyword_counters,
            next_turn: self.w4ty_next_turn_keywords(id),
            emblems: self.emblems.len(),
        };
        self.w4ty.losses.push(loss);
    }

    fn w4ty_next_turn_keywords(&self, id: ObjId) -> Keywords {
        let zcc = self.obj(id).zcc;
        self.until_your_next_turn
            .iter()
            .filter(|e| e.0 == id && e.1 == zcc)
            .fold(Keywords::NONE, |k, e| k.with(e.2))
    }

    // ------------------------------------------------------------------ layer 4

    /// `types_of`, with `t` what the rest of the engine makes of it.
    pub(super) fn w4ty_types(&self, id: ObjId, t: Types) -> Types {
        if !self.w4ty.leaving.is_empty() && self.obj(id).zone != Zone::Battlefield {
            if let Some(l) = self.w4ty.leaving.iter().rfind(|l| l.id == id) {
                return l.types; // CR 603.10a: as it last was
            }
        }
        t
    }

    /// Whether `id` has the subtype `s`, where this lane decides it. Without `statics`, types from
    /// static abilities are left out (`has_base_subtype`).
    pub(super) fn w4ty_subtype(&self, id: ObjId, s: &str, statics: bool) -> Option<bool> {
        let o = self.obj(id);
        if o.bestowed || !self.type_changes(id).any(|c| c.w4c_type.mine) {
            return None;
        }
        if !is_creature_type(s) {
            // "All creature types" isn't every subtype.
            let extra = MORE_NONCREATURE_SUBTYPES.contains(&s)
                && self
                    .type_changes(id)
                    .any(|c| c.w4c_type.mine && c.all_creature_types);
            return extra
                .then(|| self.def_of(id).subtypes.iter().any(|x| x == s) || o.extra_subtypes.contains(&s));
        }
        // The newest effect that takes its creature types away, and the one it leaves.
        let mut cut: Option<(u32, Option<&str>, bool)> = None;
        let mut take = |at: u32, only: Option<&'static str>, mine: bool| {
            if cut.is_none_or(|c| at >= c.0) {
                cut = Some((at, only, mine));
            }
        };
        for c in self.type_changes(id) {
            let at = Game::change_stamp(c);
            if c.w4c_type.no_creature_types || c.w4c_type.only_creature_type.is_some() {
                take(at, c.w4c_type.only_creature_type, true);
            } else if c.creature_form.is_some() || c.treasure_form {
                take(at, c.creature_form, false);
            }
        }
        for a in self.w4ty_attached(id) {
            let d = self.def_of(a);
            if d.enchanted_creature_type_becomes.is_some() {
                take(self.w4ty_stamp(a), d.enchanted_creature_type_becomes, false);
            } else if let Some(st) = d.statics.iter().find(|st| st.lose_abilities) {
                if st.becomes_land {
                    take(self.w4ty_stamp(a), None, false);
                } else if st.base_pt.is_some() || st.set_colors.is_some() {
                    take(self.w4ty_stamp(a), Some("Citizen"), false); // Witness Protection
                }
            }
        }
        let (after, only, mine) = cut?;
        let added = self
            .type_changes(id)
            .any(|c| Game::change_stamp(c) > after && (c.all_creature_types || c.subtypes.contains(&s)))
            || (self.eot_creature(id).is_some_and(|e| e.3 == s) && self.w4ty_eot_stamp(id) > after)
            || (statics && self.w4ty_static_type_after(id, s, after));
        if added || only == Some(s) {
            return Some(true);
        }
        // An older or equal cut of this lane's under someone else's newer one changes nothing.
        mine.then_some(false)
    }

    /// Whether a static ability newer than `after` gives `id` the creature type `s`.
    fn w4ty_static_type_after(&self, id: ObjId, s: &str, after: u32) -> bool {
        let o = self.obj(id);
        !self.w4ty_statics_after(id, Some(s), after).is_empty()
            || self.w4ty_attached(id).any(|a| {
                let d = self.def_of(a);
                (d.lp_b.equipped_subtype == Some(s) || d.attached_all_creature_types)
                    && self.w4ty_stamp(a) > after
            })
            || (self.types_of(id).creature
                && self.permanents(o.controller).any(|x| {
                    self.def_of(x).your_creatures_every_creature_type
                        && !self.lost_abilities(x)
                        && self.w4ty_stamp(x) > after
                }))
    }

    /// `Game::lpv_creature_types`, with `v` its answer.
    pub(super) fn w4ty_creature_types<'a>(&'a self, id: ObjId, mut v: Vec<&'a str>) -> Vec<&'a str> {
        for c in self.type_changes(id).filter(|c| c.w4c_type.mine) {
            v.extend(c.subtypes.iter().copied().chain(c.w4c_type.only_creature_type));
        }
        v.retain(|s| is_creature_type(s) && self.has_base_subtype(id, s));
        v
    }

    /// The subtypes a permanent enters with, `printed` and this lane's (CR 603.6a, 611.2e).
    pub(super) fn w4ty_entering_subtypes(&self, id: ObjId, mut printed: Vec<String>) -> Vec<String> {
        for s in self.w4ty_creature_types(id, Vec::new()) {
            if !printed.iter().any(|p| p == s) {
                printed.push(s.to_string());
            }
        }
        printed
    }

    /// Whether `id` has every creature type, where `every` says it does or did.
    pub(super) fn w4ty_every(&self, id: ObjId, every: bool) -> bool {
        // No creature type has this name, so only "every creature type" answers for it.
        every && self.w4ty_subtype(id, "every creature type", false) != Some(false)
    }

    /// Whether `a` and `b` share a creature type this lane gave one of them.
    pub(super) fn w4ty_share_type(&self, a: ObjId, b: ObjId) -> bool {
        [a, b].into_iter().any(|x| {
            self.type_changes(x)
                .filter(|c| c.w4c_type.mine)
                .flat_map(|c| c.subtypes.iter().copied().chain(c.w4c_type.only_creature_type))
                .any(|s| is_creature_type(s) && self.has_subtype(a, s) && self.has_subtype(b, s))
        })
    }

    // ------------------------------------------------------------------ layer 5

    /// `id`'s colors, where this lane decides them.
    pub(super) fn w4ty_colors(&self, id: ObjId) -> Option<[bool; 5]> {
        let o = self.obj(id);
        let colored =
            |c: &TypeChange| c.w4c_type.mine && (c.colors.is_some() || c.w4c_type.add_colors != [false; 5]);
        if !self.type_changes(id).any(colored) {
            return None;
        }
        // The newest effect that sets its colors.
        let mut set: Option<(u32, [bool; 5])> = None;
        let mut take = |at: u32, c: [bool; 5]| {
            if set.is_none_or(|s| at >= s.0) {
                set = Some((at, c));
            }
        };
        for c in self.type_changes(id) {
            if let Some(colors) = c.colors {
                take(Game::change_stamp(c), colors);
            }
        }
        for a in self.w4ty_attached(id) {
            let d = self.def_of(a);
            let from_static = d
                .statics
                .iter()
                .find(|s| s.lose_abilities)
                .and_then(|s| s.set_colors);
            if let Some(c) = d.attached_colors_become.or(from_static) {
                take(self.w4ty_stamp(a), c);
            }
        }
        let belled = self.belled(id);
        for &x in &self.battlefield {
            let d = self.def_of(x);
            if d.lp_pa.mycosynth && self.lppa_lattice_on() {
                take(self.w4ty_stamp(x), [false; 5]);
            }
            if belled && d.swamps_are_creatures && !self.lost_abilities(x) {
                take(self.w4ty_stamp(x), [false, false, true, false, false]);
            }
            if d.lp_pb.g5_nonland_all_colors
                && self.obj(x).controller == o.controller
                && self.g5_all_colors(id)
                && !self.lost_abilities(x)
            {
                take(self.w4ty_stamp(x), [true; 5]);
            }
        }
        let d = self.def_of(id);
        let printed = match (o.prototyped, d.mana_ext.prototype) {
            _ if o.eternalized => [false, false, true, false, false],
            (true, Some((_, _, _, c))) => c,
            _ => d.colors,
        };
        let (after, mut colors) = set.unwrap_or((0, printed));
        for c in self.type_changes(id).filter(|c| Game::change_stamp(c) > after) {
            for (has, add) in colors.iter_mut().zip(c.w4c_type.add_colors) {
                *has |= add;
            }
        }
        Some(colors)
    }

    // ------------------------------------------------------------------ layer 6

    /// Whether `id` lost all its abilities to something newer than `after`.
    fn w4ty_lost_after(&self, id: ObjId, after: u32) -> bool {
        let o = self.obj(id);
        self.type_changes(id)
            .any(|c| c.lose_abilities && Game::change_stamp(c) > after)
            || self.static_sources.iter().any(|&a| {
                let d = self.def_of(a);
                self.w4ty_stamp(a) > after
                    && ((self.obj(a).attached_to == Some((id, o.zcc))
                        && d.statics.iter().any(|s| s.lose_abilities))
                        || (d.mana_ext.creatures_lose_all_abilities && self.lpc_dressed_down(id)))
            })
            || (self.grpc.on
                && self.grpc.tidebound.iter().any(|&(x, zcc, by, _)| {
                    x == id && zcc == o.zcc && self.w4ty_stamp(by) > after && self.grpc11_tidebound(id)
                }))
    }

    /// `keywords`, where this lane decides it.
    pub(super) fn w4ty_keywords(&self, id: ObjId) -> Option<Keywords> {
        if PLAIN.with(|c| c.replace(false)) {
            return None;
        }
        let zcc = self.obj(id).zcc;
        let losses = || {
            self.w4ty
                .losses
                .iter()
                .filter(move |l| l.id == id && l.zcc == zcc && (l.turn == self.turn || l.turn == u32::MAX))
                .filter(|_| self.obj(id).zone == Zone::Battlefield)
        };
        let gives = |c: &&TypeChange| c.w4c_type.keywords != Keywords::NONE;
        if losses().next().is_none() && !self.type_changes(id).any(|c| gives(&c)) {
            return None;
        }
        PLAIN.with(|c| c.set(true));
        let mut k = self.keywords(id);
        for l in losses() {
            let newer = self.w4ty_keywords_since(id, l);
            let old = self
                .statics_on(id)
                .fold(l.before.with(self.def_of(id).keywords), |k, s| {
                    k.with(s.keywords.without(not_abilities()))
                });
            k = k.without(old.without(newer));
        }
        for c in self.type_changes(id).filter(gives) {
            if !self.w4ty_lost_after(id, Game::change_stamp(c)) {
                k = k.with(c.w4c_type.keywords);
            }
        }
        Some(k)
    }

    /// The keywords `id` was given after `l`.
    fn w4ty_keywords_since(&self, id: ObjId, l: &Loss) -> Keywords {
        let o = self.obj(id);
        let mut k = o
            .granted
            .without(l.granted)
            .with(o.keyword_counters.without(l.counters))
            .with(self.w4ty_next_turn_keywords(id).without(l.next_turn));
        // The older ones have none left (`w4ty_lose`), but for "can't block" and the like.
        k = self.modifiers(id).fold(k, |k, m| k.with(m.keywords));
        if let Some(e) = self.eot_creature(id) {
            if self.w4ty_eot_stamp(id) > l.stamp {
                k = k.with(e.4);
            }
        }
        for &(p, kind, _) in self.emblems.get(l.emblems..).unwrap_or(&[]) {
            if p == o.controller && self.types_of(id).creature {
                k = k.with(match kind {
                    EmblemKind::ElspethAnthem => Keywords::FLYING,
                    EmblemKind::GarrukAnthem => Keywords::TRAMPLE,
                    EmblemKind::VivienAnthem => Keywords::VIGILANCE
                        .with(Keywords::TRAMPLE)
                        .with(Keywords::INDESTRUCTIBLE),
                    _ => Keywords::NONE,
                });
            }
        }
        self.w4ty_statics_after(id, None, l.stamp)
            .iter()
            .fold(k, |k, s| k.with(s.keywords))
    }

    /// CR 603.10a: `id`, no longer on the battlefield, had lost its abilities there.
    pub(super) fn w4ty_left_lost(&self, id: ObjId) -> bool {
        !self.w4ty.leaving.is_empty()
            && self.obj(id).zone != Zone::Battlefield
            && self
                .w4ty
                .leaving
                .iter()
                .rfind(|l| l.id == id)
                .is_some_and(|l| l.lost_abilities)
    }

    /// `id` is leaving the battlefield: keeps what it is there, if this lane changed it.
    pub(super) fn w4ty_leaves(&mut self, id: ObjId) {
        if self.type_changes(id).any(|c| c.w4c_type.mine) {
            let lost_abilities = self.type_changes(id).any(|c| c.w4c_type.mine && c.lose_abilities);
            let types = self.types_of(id);
            self.w4ty.leaving.push(Leaving {
                id,
                types,
                lost_abilities,
            });
        }
    }

    /// `id` has left, and what its leaving triggers has triggered.
    pub(super) fn w4ty_left(&mut self, id: ObjId) {
        if let Some(i) = self.w4ty.leaving.iter().rposition(|l| l.id == id) {
            self.w4ty.leaving.remove(i);
        }
    }

    // ------------------------------------------------------------------ layer 7b

    /// `id`'s base power and toughness, where this lane's is the newest (CR 613.4b, 613.7).
    pub(super) fn w4ty_base(&self, id: ObjId) -> Option<(i32, i32)> {
        let mut mine: Option<(u32, (i32, i32))> = None;
        for c in self.type_changes(id) {
            let Some(pt) = c.w4c_type.base_pt else { continue };
            let at = Game::change_stamp(c);
            if mine.is_some_and(|m| m.0 > at) {
                continue;
            }
            let pt = match pt {
                W4cPt::Fixed(p, t) => (p, t),
                W4cPt::LandsYouControl => {
                    if self.w4ty_lost_after(id, at) {
                        continue; // the ability that says so is gone
                    }
                    let p = self.obj(id).controller;
                    let n = self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32;
                    (n, n)
                }
                W4cPt::Source | W4cPt::GreatestCommanderManaValue => continue, // never kept
            };
            mine = Some((at, pt));
        }
        let (at, (p, t)) = mine?;
        if self.w4ty_others_base_after(id, at) {
            return None;
        }
        // Toughness alone: Tree of Perdition's exchange, Maha.
        let o = self.obj(id);
        let mut toughness = (at, t);
        for (i, e) in self.lpn.toughness.iter().enumerate() {
            let when = self.w4ty.trees.get(i).copied().unwrap_or(u32::MAX);
            if e.0 == id && e.1 == o.zcc && when >= toughness.0 {
                toughness = (when, e.2);
            }
        }
        for x in self.opponents_permanents(o.controller) {
            if self.def_of(x).opponents_creatures_base_toughness_one
                && self.w4ty_stamp(x) >= toughness.0
                && !self.lost_abilities(x)
            {
                toughness = (self.w4ty_stamp(x), 1);
            }
        }
        Some((p, toughness.1))
    }

    /// Whether something of the engine's sets `id`'s base power and toughness, newer than `after`.
    fn w4ty_others_base_after(&self, id: ObjId, after: u32) -> bool {
        if self
            .type_changes(id)
            .any(|c| c.base_pt.is_some() && Game::change_stamp(c) > after)
        {
            return true;
        }
        // Crewing makes a Vehicle a creature and sets nothing (CR 702.122a).
        if self.eot_creature(id).is_some_and(|e| e.3 != "Vehicle") && self.w4ty_eot_stamp(id) > after {
            return true;
        }
        // A stage it reached, or a form it took for good.
        let o = self.obj(id);
        let staged = o.animated.is_some()
            || self.def_of(id).stages[..o.stage as usize]
                .iter()
                .any(|s| s.base_pt.is_some());
        if staged && self.w4ty_form_stamp(id) > after {
            return true;
        }
        if self
            .w4ty_attached(id)
            .any(|a| self.w4ty_stamp(a) > after && self.def_of(a).statics.iter().any(|s| s.base_pt.is_some()))
        {
            return true;
        }
        if self.bello_for(id).is_some_and(|b| self.w4ty_stamp(b) > after) {
            return true;
        }
        let you = self.obj(id).controller;
        self.battlefield.iter().any(|&x| {
            let d = self.def_of(x);
            let yours = self.obj(x).controller == you;
            let sets = (d.lp_pd.other_creatures_base_one_one && x != id)
                || (d.gr_pc.your_creatures_base_six && yours)
                || (d.lp_pb.g13_gallery && yours && self.door_applies(x, 1))
                || (d.swamps_are_creatures && self.belled(id));
            sets && self.w4ty_stamp(x) > after && !self.lost_abilities(x)
        })
    }

    /// What `power` and `toughness` count for `id`'s `*` (CR 613.4a), to take off where this lane
    /// sets its base power and toughness (CR 613.4b).
    pub(super) fn w4ty_star(&self, id: ObjId) -> (i32, i32) {
        let d = self.def_of(id);
        if !STARS.contains(&d.name.as_str()) || self.w4ty_base(id).is_none() {
            return (0, 0);
        }
        let p = self.obj(id).controller;
        let mut both = 0;
        if self.grpd.on {
            both += self.grpd12_pt_bonus(id); // Barrowgoyf
        }
        if d.pt_opponents_graveyards {
            both += self
                .opponents(p)
                .map(|q| self.players[q].graveyard.len() as i32)
                .sum::<i32>();
        }
        if d.pt_lands {
            both += self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32;
        }
        if d.pt_hand_size {
            both += self.players[p].hand.len() as i32;
        }
        if d.pt_half_highest_opponent_life {
            let life = self.opponents(p).map(|q| self.players[q].life).max();
            both += (life.unwrap_or(0).max(0) + 1) / 2;
        }
        if d.lp_q.pt_controller_life {
            both += self.players[p].life;
        }
        if d.pt_per_graveyard_creature {
            both += self.players[p]
                .graveyard
                .iter()
                .filter(|&&c| self.types_of(c).creature)
                .count() as i32;
        }
        let (mut power, mut toughness) = (both + self.lpv_power_bonus(id), both);
        for s in self.statics_on(id) {
            if s.scope == Scope::This && s.scale.is_some() {
                power += s.power;
                toughness += s.toughness;
            }
        }
        (power, toughness)
    }
}
