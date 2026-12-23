//! Push 4 core, lane mutate: mutate (CR 702.140) and merged permanents (CR 731).
//!
//! **One object, several cards.** The creature mutated onto stays the same [`Object`]: the same id and
//! zone-change count, counters, attachments, damage, tapped state and time under control, so nothing
//! enters or leaves. The card that joined it waits in `Zone::Gone`, as a melded permanent's second card
//! does (game/lp_x.rs), listed in [`W4cMutatePile`]. When the permanent leaves the battlefield it leaves
//! once, and every card in it goes to the same zone ([`Game::w4cmut_left`]).
//!
//! **What it is.** `Object::def` is the *top* card (what the encoder and the log read); the merged
//! permanent's whole definition, the top card's characteristics with every component's abilities, is
//! built as it mutates and kept beside the card table ([`W4cMutateDefs`]), named by
//! `Object::w4c_merged`, which `Game::def_of` reads first. Only one component can be any card at all; the
//! rest are cards with mutate, whose abilities are triggers and keywords. So the new abilities are added
//! after the old ones, and a trigger already on the stack keeps its number. A copy of a merged permanent
//! takes the merged definition (CR 731.2a: merging is copiable).
//!
//! **Commanders and tokens.** As it mutates, the object on the battlefield takes the card identity that
//! matters: a commander's if there's one among the two, else a real card's rather than a token's. So
//! `is_commander`, commander damage and the command-zone choice need no other hook.
//!
//! **Finding it again** (CR 731.3c). An effect that exiles or kills the permanent and then finds "that
//! card" finds all of them: [`Game::w4cmut_follow`] moves the rest along with the first, and
//! [`Game::w4cmut_mirror`] gives them what the effect gave the first (a counter, haste, a permission).
//!
//! Every hook is behind [`W4cMutateState::on`] (a card with mutate exists in this game) or
//! `Object::w4c_merged`, so any other game runs as before.

use super::*;
use std::ops::{Deref, Index};

/// What a card with mutate has besides its triggers (`ManaExt::w4c_mutate`). Its mutate cost is
/// `CardDef::alt_cost`, and the target is in `CardDef::overload_spell`, as bestow's are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cMutateExt {
    /// It has mutate: turns the hooks on.
    pub mutate: bool,
    /// "You may cast this card from your graveyard using its mutate ability." (Brokkos)
    pub from_graveyard: bool,
    /// Whether its printed power and toughness have a `*`: an ability that sets them stays with a
    /// merged permanent under another card. Set for every card as it's loaded; read only here.
    pub star: (bool, bool),
}

/// Target restrictions of this lane (`Filter::w4c_mutate`), in `Game::slot_ok`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cMutateFilter {
    #[default]
    No,
    /// "Target non-Human creature you own", with the spell's owner (CR 702.140a).
    Host,
    /// A card with mutate (Otrimi).
    HasMutate,
    /// All the targets' powers add up to this or less (Nethroi).
    TotalPower(i32),
}

/// Trigger conditions of this lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMutateWhen {
    /// "Whenever this creature mutates" (CR 702.140d). Its `x` is how many times it has.
    Mutates,
    /// Never: keeps the numbering of a face-down card's own triggers, which it doesn't have.
    Never,
}

/// This lane's effects. X is always how many times the source has mutated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMutateEffect {
    /// Destroy the permanent in the slot; its controller creates a `token` (Sawtusk Demolisher).
    DestroyItsControllerCreates { slot: u8, token: usize },
    /// Exile from the top of your library until X permanent cards; put those onto the battlefield.
    ExileUntilXPermanents,
    /// Exile from the top of your library until a nonland permanent card; put it onto the battlefield
    /// or into your hand (`Decision::W4cMutateFieldOrHand`).
    ExileUntilNonlandPermanent,
    /// Each opponent loses X life and you gain X life (Insatiable Hemophage).
    DrainX,
    /// Exile the top card of each opponent's library face down; you may play them (Mindleecher).
    ExileOpponentsTopToPlay,
    /// Return every target card from the graveyard to the battlefield together (Nethroi).
    ReturnTargets,
}

/// The game's card table: the pool's definitions, then those of this game's merged permanents.
#[derive(Clone, Debug)]
pub struct W4cMutateDefs {
    base: Arc<Vec<CardDef>>,
    merged: Vec<W4cMutateDef>,
}

/// One merged definition.
#[derive(Clone, Debug)]
struct W4cMutateDef {
    /// The top card, in the pool.
    top: usize,
    def: Arc<CardDef>,
    /// What it is while its top card is face down (CR 731.2e).
    face_down: Option<Arc<CardDef>>,
}

impl From<Arc<Vec<CardDef>>> for W4cMutateDefs {
    fn from(base: Arc<Vec<CardDef>>) -> Self {
        W4cMutateDefs {
            base,
            merged: Vec::new(),
        }
    }
}

impl Deref for W4cMutateDefs {
    type Target = Arc<Vec<CardDef>>;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

impl Index<usize> for W4cMutateDefs {
    type Output = CardDef;

    #[inline]
    fn index(&self, i: usize) -> &CardDef {
        match self.base.get(i) {
            Some(d) => d,
            None => &self.merged[i - self.base.len()].def,
        }
    }
}

impl W4cMutateDefs {
    /// Whether `i` is a merged permanent's definition.
    pub(super) fn w4cmut_is_merged(&self, i: usize) -> bool {
        self.merged_at(i).is_some()
    }

    fn merged_at(&self, i: usize) -> Option<&W4cMutateDef> {
        i.checked_sub(self.base.len()).and_then(|k| self.merged.get(k))
    }

    /// A definition's card in the pool, and its number as a merged definition if it's one.
    fn split(&self, i: usize) -> (usize, Option<usize>) {
        match self.merged_at(i) {
            Some(m) => (m.top, Some(i)),
            None => (i, None),
        }
    }

    /// Merged definition `i` as it shows now; `None`: face down with nothing under it.
    pub(super) fn w4cmut_face(&self, i: usize, face_down: bool, transformed: bool) -> Option<&CardDef> {
        let m = self.merged_at(i)?;
        if face_down {
            return m.face_down.as_deref();
        }
        match &m.def.back {
            Some(back) if transformed => Some(back),
            _ => Some(&m.def),
        }
    }
}

/// A merged permanent (CR 731.1).
#[derive(Clone, Debug)]
pub struct W4cMutatePile {
    /// The object on the battlefield.
    pub host: ObjId,
    /// The host's own card, which it is again once it leaves.
    home: usize,
    /// What it was before it first mutated (or what it has become a copy of since).
    base: usize,
    /// `base` face down, if it was.
    face: Option<Arc<CardDef>>,
    /// What mutated onto it since, in order, and whether each went on top.
    layers: Vec<(usize, bool)>,
    /// The other components, in `Zone::Gone`.
    pub others: Vec<ObjId>,
    /// Whether the top component is a token (CR 731.2d).
    top_token: bool,
}

/// The cards of a merged permanent that left, while an effect may still find them (CR 731.3c).
#[derive(Clone, Debug)]
struct Apart {
    host: ObjId,
    zcc: u32,
    others: Vec<(ObjId, u32)>,
    /// The host as it was when this was last mirrored; `None` once the effect is done.
    seen: Option<Box<Object>>,
    /// How many of the host's until-end-of-turn changes have been mirrored.
    modifiers: usize,
    /// Someone may play these cards: a land played from there is just that land.
    playable: bool,
}

/// The cards of a merged permanent just put into a library, top first.
#[derive(Clone, Debug)]
struct IntoLibrary {
    owner: PlayerId,
    host: ObjId,
    cards: Vec<(ObjId, u32)>,
    /// The rest of the library, and the random state, to tell whether it was shuffled since.
    rest: Vec<ObjId>,
    rng: u64,
}

/// Lane mutate's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cMutateState {
    /// A card with mutate exists in this game.
    pub on: bool,
    /// The merged permanents.
    pub piles: Vec<W4cMutatePile>,
    /// How many times each object has mutated: (object, its zone-change count, times). Kept after it
    /// leaves (last known information).
    times: Vec<(ObjId, u32, u8)>,
    apart: Vec<Apart>,
    into_library: Vec<IntoLibrary>,
    /// Cards whose owner puts them in order in their library (CR 731.3a), and who has priority next.
    order: Vec<(PlayerId, Vec<ObjId>)>,
    order_then: PlayerId,
    /// The resolving spell has just merged.
    merged_now: bool,
}

/// `d` gains `m`'s abilities (CR 702.140e). A card with mutate has only triggers and keywords (tested
/// over the pool); activated and static abilities are added too, in case.
fn add_abilities(d: &mut CardDef, m: &CardDef) {
    d.keywords = d.keywords.with(m.keywords);
    d.triggers.extend(m.triggers.iter().cloned());
    d.activated.extend(m.activated.iter().cloned());
    d.statics.extend(m.statics.iter().cloned());
    d.mana_ext.w4c_mutate.mutate |= m.mana_ext.w4c_mutate.mutate;
}

/// `d` takes the characteristics of `m`, the new top card. An ability of `d`'s that sets its power or
/// toughness still does.
fn take_characteristics(d: &mut CardDef, m: &CardDef) {
    const BASIC: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    if d.types.land && d.subtypes.iter().any(|s| BASIC.contains(&s.as_str())) {
        d.mana = None; // the mana ability came with the land type (CR 305.6)
    }
    d.name = m.name.clone();
    d.cost = m.cost;
    d.types = m.types;
    d.subtypes = m.subtypes.clone();
    let star = d.mana_ext.w4c_mutate.star;
    if !star.0 {
        d.power = m.power;
    }
    if !star.1 {
        d.toughness = m.toughness;
    }
    d.colors = m.colors;
    d.color_identity = m.color_identity;
    d.token = m.token;
    d.loyalty = m.loyalty;
    d.defense = m.defense;
    d.phyrexian = m.phyrexian;
    d.mana_ext.phyrexian_hybrid = m.mana_ext.phyrexian_hybrid;
    d.lp_pa.kindred = m.lp_pa.kindred;
}

impl Game {
    // ---- Definitions -------------------------------------------------------------------------

    /// `note_def_gates`' hook.
    pub(super) fn w4cmut_note_def(&mut self, def: usize) {
        self.w4cmut.on |= self.defs[def].mana_ext.w4c_mutate.mutate;
    }

    /// The definition a copy of `id` takes: its card's, or the merged permanent's.
    pub(super) fn w4cmut_def(&self, id: ObjId) -> usize {
        let o = self.obj(id);
        o.w4c_merged.unwrap_or(o.def)
    }

    /// `def`, or `id`'s merged definition if it has one: for effects that copy `id`.
    pub(super) fn w4cmut_or(&self, id: ObjId, def: usize) -> usize {
        self.obj(id).w4c_merged.unwrap_or(def)
    }

    /// `id` is now definition `def` (a card, or a merged definition).
    pub(super) fn w4cmut_set_def(&mut self, id: ObjId, def: usize) {
        let (top, merged) = self.defs.split(def);
        let o = self.obj_mut(id);
        o.def = top;
        o.w4c_merged = merged;
    }

    /// `add_card`'s hook for a merged definition: a copy of a merged permanent.
    pub(super) fn w4cmut_add(&mut self, owner: PlayerId, def: usize, zone: Zone) -> ObjId {
        let id = self.add_card(owner, self.defs.split(def).0, zone);
        self.w4cmut_set_def(id, def);
        self.note_def_gates(def);
        if zone == Zone::Battlefield {
            self.resync_static_source(id);
            self.lpdk_note_entering(def);
            self.lppd_note_entering(def);
            self.lppa_watch_enter(id);
            self.note_target_tax(def);
        }
        id
    }

    /// The card this object is, wherever it is and whatever it looks like; `None` for a token or a copy
    /// that isn't a card.
    pub fn w4cmut_card(&self, id: ObjId) -> Option<usize> {
        let o = self.obj(id);
        let card = match self.w4cmut_pile(id) {
            Some(i) => self.w4cmut.piles[i].home,
            None => o.printed_def.unwrap_or(o.def),
        };
        (!self.defs[card].token && !o.copy_token && !o.card_copy).then_some(card)
    }

    fn w4cmut_pile(&self, id: ObjId) -> Option<usize> {
        self.w4cmut.piles.iter().position(|p| p.host == id)
    }

    /// `is_token`'s hook: a merged permanent is a token if its top component is one (CR 731.2d).
    pub(super) fn w4cmut_token(&self, id: ObjId) -> Option<bool> {
        self.w4cmut_pile(id).map(|i| self.w4cmut.piles[i].top_token)
    }

    /// How many times the object `id` was at `zcc` mutated.
    fn w4cmut_times(&self, id: ObjId, zcc: u32) -> u8 {
        self.w4cmut
            .times
            .iter()
            .find(|t| t.0 == id && t.1 == zcc)
            .map_or(0, |t| t.2)
    }

    /// `become_copy`'s hook, once `id`'s definition is `of`. A merged permanent that becomes a copy is
    /// still merged: what it mutates with later goes on the copy.
    pub(super) fn w4cmut_became_copy(&mut self, id: ObjId, of: usize) {
        if !self.w4cmut.on {
            return;
        }
        self.w4cmut_set_def(id, of);
        if let Some(i) = self.w4cmut_pile(id) {
            let p = &mut self.w4cmut.piles[i];
            p.base = of;
            p.face = None;
            p.layers.clear();
        }
    }

    /// `finish_cleanup`'s hook: `id` is no longer a copy, and is `before` again.
    pub(super) fn w4cmut_copy_ended(&mut self, id: ObjId, before: usize) {
        if !self.w4cmut.on {
            return;
        }
        self.w4cmut_set_def(id, before);
        if let Some(i) = self.w4cmut_pile(id) {
            self.w4cmut.piles[i].base = before;
            if !self.w4cmut.piles[i].layers.is_empty() {
                self.w4cmut_rebuild(i); // it mutated while it was a copy
            }
            self.obj_mut(id).printed_def = None;
        }
    }

    /// Builds pile `i`'s definition from its base and what has mutated onto it since.
    fn w4cmut_rebuild(&mut self, i: usize) {
        let p = &self.w4cmut.piles[i];
        let host = p.host;
        let mut d = self.defs[p.base].clone();
        let mut top = self.defs.split(p.base).0;
        let mut face: Option<CardDef> = match (&p.face, self.defs.merged_at(p.base)) {
            (Some(f), _) => Some((**f).clone()),
            (None, Some(m)) => m.face_down.as_deref().cloned(),
            (None, None) => None,
        };
        for &(card, on_top) in &p.layers {
            let m = &self.defs[card];
            if let Some(back) = d.back.as_mut() {
                add_abilities(back, m); // CR 731.2i
                if on_top {
                    take_characteristics(back, m);
                }
            }
            add_abilities(&mut d, m);
            if on_top {
                take_characteristics(&mut d, m);
                top = self.defs.split(card).0;
                face = None;
            } else if let Some(f) = face.as_mut() {
                add_abilities(f, m);
            }
        }
        self.defs.merged.push(W4cMutateDef {
            top,
            def: Arc::new(d),
            face_down: face.map(Arc::new),
        });
        let def = self.defs.len() + self.defs.merged.len() - 1;
        self.w4cmut_set_def(host, def);
    }

    // ---- Casting -----------------------------------------------------------------------------

    /// Whether `c`'s mutate cost may be paid now (`cast_modes_base`): not while it's cast without
    /// paying its mana cost, which is another alternative cost (CR 118.9a).
    pub(super) fn w4cmut_castable(&self, c: ObjId) -> bool {
        !self.def_of(c).mana_ext.w4c_mutate.mutate || !self.obj(c).cast_free
    }

    /// `slot_ok`'s hook.
    pub(super) fn w4cmut_slot_ok(&self, item: &StackItem, f: &Filter, t: Target) -> bool {
        let Target::Object(x) = t else { return false };
        match f.w4c_mutate {
            W4cMutateFilter::No => true,
            W4cMutateFilter::Host => {
                // A copy of a spell is owned by the player who put it on the stack (CR 112.2).
                let owner = if item.kind == StackKind::SpellCopy {
                    item.controller
                } else {
                    self.obj(item.source).owner
                };
                self.obj(x).owner == owner && !self.has_subtype(x, "Human")
            }
            W4cMutateFilter::HasMutate => self.def_of(x).mana_ext.w4c_mutate.mutate,
            W4cMutateFilter::TotalPower(max) => {
                // While choosing, `x` isn't among the targets yet; on resolution it is.
                let others: i32 = item
                    .targets
                    .iter()
                    .filter_map(|&c| match c {
                        Chosen::Object(o, z)
                            if o != x && self.obj(o).zcc == z && self.obj(o).zone == Zone::Graveyard =>
                        {
                            Some(self.power(o))
                        }
                        _ => None,
                    })
                    .sum();
                others + self.power(x) <= max
            }
        }
    }

    /// Whether `item` is a spell cast for its mutate cost.
    pub(super) fn w4cmut_mutating(&self, item: &StackItem) -> bool {
        item.alt
            && item.mode.is_none()
            && matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
            && self.def_of(item.source).mana_ext.w4c_mutate.mutate
    }

    /// As it begins to resolve: a mutating creature spell whose target is illegal stops mutating and
    /// resolves as a creature spell (CR 702.140b).
    pub(super) fn w4cmut_illegal_target(&self, item: &mut StackItem, legal: &mut Vec<bool>) {
        if self.w4cmut_mutating(item) && !legal.iter().any(|&b| b) {
            item.alt = false;
            item.targets.clear();
            legal.clear();
        }
    }

    /// `continue_resolving`'s hook, where a permanent spell would enter. A mutating one asks its
    /// controller whether it goes on top or underneath, and `None` is returned while they choose; once
    /// it has merged, the spell comes back with nothing left to do.
    pub(super) fn w4cmut_resolving(&mut self, r: Resolving) -> Option<Resolving> {
        if std::mem::take(&mut self.w4cmut.merged_now) {
            let mut r = r;
            r.acts = false;
            self.events.push(Event::Resolved { card: r.item.source });
            return Some(r);
        }
        let host = match r.item.targets.first() {
            Some(&Chosen::Object(h, _))
                if r.acts && r.legal.first() == Some(&true) && self.w4cmut_mutating(&r.item) =>
            {
                Some(h)
            }
            _ => None,
        };
        let Some(host) = host else {
            return Some(r);
        };
        let (p, spell) = (r.item.controller, r.item.source);
        self.resolving = Some(r);
        self.ask(p, Decision::W4cMutateTopOrBottom { host, spell });
        if self.decision.is_none() {
            self.w4cmut_merge(host, false); // its controller has left the game: nobody to ask
            let r = self.resolving.take()?;
            return self.w4cmut_resolving(r);
        }
        None
    }

    // ---- Merging -----------------------------------------------------------------------------

    /// The resolving spell merges with `host`: on top of it, or underneath (CR 702.140c, 731.2).
    fn w4cmut_merge(&mut self, host: ObjId, on_top: bool) {
        let Some((spell, copy, by)) = self.resolving.as_ref().map(|r| {
            let i = &r.item;
            (i.source, i.kind == StackKind::SpellCopy, i.controller)
        }) else {
            return;
        };
        self.w4cmut.merged_now = true;
        let card = self.w4cmut_def(spell);
        let part = if copy {
            // CR 707.10f, 731.2d: a copy of the spell becomes a token that's part of the permanent.
            let id = self.add_card(by, card, Zone::Gone);
            self.obj_mut(id).copy_token = true;
            id
        } else {
            self.stack.retain(|&x| x != spell);
            self.gone.push(spell);
            let o = self.obj_mut(spell);
            o.zone = Zone::Gone;
            o.zcc += 1;
            o.controller = o.owner;
            o.cast_free = false;
            o.cast_uncounterable = false;
            o.kicked = false;
            o.x = 0;
            o.playable = None;
            o.playable_cast_only = false;
            o.stash = false;
            o.any_color_mana = false;
            o.graveyard_origin = false;
            spell
        };
        let host_token = self.is_token(host);
        let i = match self.w4cmut_pile(host) {
            Some(i) => i,
            None => {
                let face = self.obj(host).face_down.then(|| {
                    // Its own triggers keep their numbers, and don't trigger while it's face down.
                    let mut f = self.def_of(host).clone();
                    let own = self.defs[self.w4cmut_def(host)].triggers.len();
                    let never = crate::effect::Trigger {
                        when: When::W4cMutate(W4cMutateWhen::Never),
                        ability: Ability::default(),
                    };
                    f.triggers.resize(own.max(f.triggers.len()), never);
                    Arc::new(f)
                });
                let o = self.obj(host);
                let pile = W4cMutatePile {
                    host,
                    home: o.printed_def.unwrap_or(o.def),
                    base: self.w4cmut_def(host),
                    face,
                    layers: Vec::new(),
                    others: Vec::new(),
                    top_token: host_token,
                };
                self.w4cmut.piles.push(pile);
                self.w4cmut.piles.len() - 1
            }
        };
        self.w4cmut_take_identity(i, part);
        let p = &mut self.w4cmut.piles[i];
        p.layers.push((card, on_top));
        p.others.push(part);
        if on_top {
            p.top_token = copy;
            p.face = None;
        }
        self.w4cmut_rebuild(i);
        let o = self.obj_mut(host);
        o.printed_def = None;
        if on_top {
            // What the old top card was "except" for isn't copied onto the new one; and the top card's
            // status is the permanent's (CR 731.2e): it's face up now, without being turned up.
            o.face_down = false;
            o.copy_base_pt = None;
            o.not_legendary = false;
            o.eternalized = false;
            o.copy_exceptions = false;
            o.copy_enchantment_only = false;
            o.copy_changeling = false;
            o.also_artifact = false;
            o.prototyped = false;
        }
        // The hooks `become_copy` has for a permanent with a new definition.
        let def = self.w4cmut_def(host);
        self.note_def_gates(def);
        self.resync_static_source(host);
        self.lpdk_note_entering(def);
        self.lppd_note_entering(def);
        self.lppa_watch_enter(host);
        self.note_target_tax(def);
        let zcc = self.obj(host).zcc;
        let times = self.w4cmut_times(host, zcc).saturating_add(1);
        self.w4cmut.times.retain(|t| !(t.0 == host && t.1 == zcc));
        self.w4cmut.times.push((host, zcc, times));
        let before = self.triggered.len();
        self.fire_source(host, When::W4cMutate(W4cMutateWhen::Mutates));
        for t in &mut self.triggered[before..] {
            t.x = times;
            t.amount = times as i32;
        }
    }

    /// The object on the battlefield becomes the card that matters of the two: `part`'s if that's a
    /// commander and the host isn't, or a card and the host a token.
    fn w4cmut_take_identity(&mut self, i: usize, part: ObjId) {
        let host = self.w4cmut.piles[i].host;
        let home = self.w4cmut.piles[i].home;
        let host_token = self.defs[home].token || self.obj(host).copy_token;
        let commander = self.is_commander(part) && !self.is_commander(host);
        if !commander && !(host_token && !self.is_token(part)) {
            return;
        }
        let own = self.obj(part).def;
        // A melded permanent's own card is in lane X's list (game/lp_x.rs).
        let was = match self.lpx.melded.iter_mut().find(|m| m.host == host) {
            Some(m) => std::mem::replace(&mut m.host_def, own),
            None => std::mem::replace(&mut self.w4cmut.piles[i].home, own),
        };
        let (h, p) = (self.obj(host), self.obj(part));
        let host_has = (h.copy_token, h.command_zone_casts, h.commander_tax);
        let part_has = (p.copy_token, p.command_zone_casts, p.commander_tax);
        let o = self.obj_mut(part);
        o.def = was;
        (o.copy_token, o.command_zone_casts, o.commander_tax) = host_has;
        let o = self.obj_mut(host);
        (o.copy_token, o.command_zone_casts, o.commander_tax) = part_has;
        if commander {
            for c in self.commanders.iter_mut().chain(self.partners.iter_mut()) {
                if *c == Some(part) {
                    *c = Some(host);
                }
            }
            for e in &mut self.commander_damage_from {
                if e.0 == part {
                    e.0 = host;
                }
            }
        }
    }

    // ---- Leaving the battlefield -------------------------------------------------------------

    /// `move_to`'s hook: `id` just left the battlefield. A merged permanent's host is its own card
    /// again, and each other card goes to `to` too (CR 731.3), each with its own replacement effects.
    /// `shuffle`: it was shuffled into its owner's library instead of dying.
    pub(super) fn w4cmut_left(&mut self, id: ObjId, to: Zone, shuffle: bool) {
        let Some(i) = self.w4cmut_pile(id) else {
            if self.obj(id).w4c_merged.is_some() && !self.is_token(id) {
                self.obj_mut(id).w4c_merged = None; // it was a copy of a merged permanent
            }
            return;
        };
        let zcc = self.obj(id).zcc;
        // Its triggers waiting to go on the stack are the merged permanent's.
        if let Some(v) = self.obj(id).w4c_merged {
            for k in 0..self.triggered.len() {
                let t = &self.triggered[k];
                let (StackKind::Trigger(n), true, None) = (t.kind, t.source == id, t.source_zcc) else {
                    continue;
                };
                let Some(a) = self.defs[v].triggers.get(n).map(|t| t.ability.clone()) else {
                    continue;
                };
                self.trigger_snapshots
                    .retain(|e| !(e.0 == id && e.1 == zcc && e.2 == n));
                self.trigger_snapshots.push((id, zcc, n, a));
                self.triggered[k].source_zcc = Some(zcc);
            }
        }
        let pile = self.w4cmut.piles.remove(i);
        let o = self.obj_mut(id);
        o.def = pile.home;
        o.w4c_merged = None;
        o.printed_def = None;
        let to = match to {
            Zone::Gone | Zone::Stack | Zone::Battlefield | Zone::Left => Zone::Exile, // never
            // The host went to the command zone; the rest would still have been exiled.
            Zone::Graveyard if self.obj(id).exile_if_dies == Some((zcc.wrapping_sub(1), self.turn)) => {
                Zone::Exile
            }
            z => z,
        };
        // A token component stops existing (CR 111.7): it stays in `Zone::Gone`.
        let cards: Vec<ObjId> = pile.others.into_iter().filter(|&c| !self.is_token(c)).collect();
        if to == Zone::Library {
            self.w4cmut_into_library(id, &cards, shuffle);
            return;
        }
        let mut others = Vec::new();
        for c in cards {
            self.move_to(c, to);
            if self.obj(c).zone == Zone::Graveyard {
                self.obj_mut(c).graveyard_from_battlefield = true;
            }
            if self.obj(c).zone == to {
                others.push((c, self.obj(c).zcc));
            }
        }
        if self.obj(id).zone == to && matches!(to, Zone::Graveyard | Zone::Exile) {
            self.w4cmut_apart(id, others);
        }
    }

    // ---- Finding every card (CR 731.3c) --------------------------------------------------------

    fn w4cmut_apart(&mut self, host: ObjId, others: Vec<(ObjId, u32)>) {
        if others.is_empty() {
            return;
        }
        let o = self.obj(host).clone();
        self.w4cmut.apart.push(Apart {
            host,
            zcc: o.zcc,
            others,
            seen: Some(Box::new(o)),
            modifiers: 0,
            playable: false,
        });
    }

    /// `move_to`'s hook for any other move: `id` moved on from where its merged permanent went. If an
    /// effect that tracked the permanent did it, the other cards move too.
    pub(super) fn w4cmut_follow(&mut self, id: ObjId, from: Zone) {
        let was = self.obj(id).zcc.wrapping_sub(1);
        let Some(i) = self
            .w4cmut
            .apart
            .iter()
            .position(|a| a.host == id && a.zcc == was)
        else {
            return;
        };
        let a = self.w4cmut.apart.remove(i);
        let to = self.obj(id).zone;
        let others: Vec<(ObjId, u32)> = a
            .others
            .iter()
            .copied()
            .filter(|&(c, z)| self.obj(c).zcc == z && self.obj(c).zone == from)
            .collect();
        if others.is_empty() {
            return;
        }
        if to == Zone::Command {
            self.w4cmut_hand_over(id, was, others); // the commander went; the rest may still return
            return;
        }
        if !matches!(
            to,
            Zone::Battlefield | Zone::Hand | Zone::Graveyard | Zone::Library
        ) {
            return; // cast from there: one card
        }
        let found = match self.resolving.as_ref().map(|r| &r.item) {
            // The card itself was the target: only it moves.
            Some(it) if it.targets.contains(&Chosen::Object(id, was)) => false,
            // From a graveyard, only what looked for the permanent that died: its own abilities, those
            // that triggered for it, and effects that targeted it on the battlefield.
            Some(it) if from == Zone::Graveyard => {
                it.source == id
                    || it.extra == Some(id)
                    || it
                        .targets
                        .iter()
                        .any(|t| matches!(t, Chosen::Object(x, _) if *x == id))
            }
            Some(_) => true,
            None => !(a.playable && to == Zone::Battlefield), // a land played from exile
        };
        if !found {
            return;
        }
        let p = self.obj(id).controller;
        let mut moved = Vec::new();
        for (c, _) in others {
            if to == Zone::Battlefield {
                self.move_to_under(c, p);
            } else {
                self.move_to(c, to);
            }
            if self.obj(c).zone == to {
                moved.push((c, self.obj(c).zcc));
            }
        }
        self.w4cmut_apart(id, moved);
    }

    /// The host became a commander in the command zone; what was waiting to return it returns the
    /// others.
    fn w4cmut_hand_over(&mut self, id: ObjId, was: u32, others: Vec<(ObjId, u32)>) {
        let (heir, z) = others[0];
        let mut lost = false;
        for e in &mut self.links {
            if e.2 == id {
                e.2 = heir;
                lost = true;
            }
        }
        for e in &mut self.delayed_returns {
            if (e.0, e.1) == (id, was) {
                (e.0, e.1) = (heir, z);
                lost = true;
            }
        }
        for e in &mut self.delayed_returns_yours {
            if (e.0, e.1) == (id, was) {
                (e.0, e.1) = (heir, z);
                lost = true;
            }
        }
        for list in [
            &mut self.delayed_returns_tapped,
            &mut self.delayed_returns_plus_counter,
        ] {
            for e in list.iter_mut() {
                if *e == (id, was) {
                    *e = (heir, z);
                    lost = true;
                }
            }
        }
        if lost {
            self.w4cmut_apart(heir, others[1..].to_vec());
        }
    }

    /// Gives the other cards what the effect gave the first one since the last look: tapped, counters,
    /// keywords, "exile it at end of turn", a permission to play it.
    pub(super) fn w4cmut_mirror(&mut self) {
        let mut list = std::mem::take(&mut self.w4cmut.apart);
        for a in &mut list {
            let Some(was) = a.seen.take() else { continue };
            let h = self.obj(a.host).clone();
            if h.zcc != a.zcc {
                continue; // it has moved on
            }
            let here = h.zone == Zone::Battlefield;
            let mods: Vec<Modifier> = self
                .until_eot
                .on(a.host)
                .filter(|m| m.zcc == a.zcc)
                .copied()
                .collect();
            a.playable |= h.playable.is_some();
            for &(c, z) in &a.others {
                if self.obj(c).zcc != z || self.obj(c).zone != h.zone {
                    continue;
                }
                let o = self.obj_mut(c);
                if h.playable != was.playable {
                    o.playable = h.playable;
                    o.playable_cast_only = h.playable_cast_only;
                    o.any_color_mana = h.any_color_mana;
                }
                if here {
                    o.tapped |= h.tapped && !was.tapped;
                    o.counters += h.counters - was.counters;
                    o.revival += h.revival - was.revival;
                    o.stun += h.stun - was.stun;
                    o.finality |= h.finality && !was.finality;
                    o.granted = o.granted.with(h.granted);
                    o.keyword_counters = o.keyword_counters.with(h.keyword_counters);
                    o.unearthed |= h.unearthed;
                    o.corpse_counter |= h.corpse_counter;
                    o.exile_at_end |= h.exile_at_end;
                    o.sacrifice_at_end |= h.sacrifice_at_end;
                    if h.exile_if_dies != was.exile_if_dies {
                        o.exile_if_dies = h.exile_if_dies.map(|(_, t)| (z, t));
                    }
                }
                for m in mods.iter().skip(a.modifiers) {
                    self.until_eot.push(Modifier { obj: c, zcc: z, ..*m });
                }
                let same = (a.host, a.zcc);
                if self.lppc.airbent.contains(&same) && !self.lppc.airbent.contains(&(c, z)) {
                    self.lppc.airbent.push((c, z));
                }
                if self.face_down_exiled.contains(&same) && !self.face_down_exiled.contains(&(c, z)) {
                    self.face_down_exiled.push((c, z));
                }
                if self.return_to_hand_at_end.contains(&same) && !self.return_to_hand_at_end.contains(&(c, z))
                {
                    self.return_to_hand_at_end.push((c, z));
                }
                let with: Vec<(ObjId, u32)> = self
                    .exiled_with
                    .iter()
                    .filter(|e| (e.2, e.3) == same)
                    .map(|e| (e.0, e.1))
                    .collect();
                for (s, sz) in with {
                    if !self.exiled_with.contains(&(s, sz, c, z)) {
                        self.exiled_with.push((s, sz, c, z));
                    }
                }
            }
            a.modifiers = mods.len();
            a.seen = Some(Box::new(h));
        }
        self.w4cmut.apart = list;
    }

    /// `state_based_actions`' hook: the effect that moved a merged permanent's cards is done.
    pub(super) fn w4cmut_settle(&mut self) {
        if !self.w4cmut.apart.is_empty() {
            self.w4cmut_mirror();
            let mut list = std::mem::take(&mut self.w4cmut.apart);
            list.retain(|a| {
                let o = self.obj(a.host);
                o.zcc == a.zcc && matches!(o.zone, Zone::Exile | Zone::Graveyard)
            });
            for a in &mut list {
                a.seen = None;
            }
            self.w4cmut.apart = list;
        }
        if !self.w4cmut.into_library.is_empty() {
            self.w4cmut_settle_library();
        }
    }

    // ---- Into a library (CR 731.3a) ------------------------------------------------------------

    /// The other cards go right beneath the host (or on top, if a commander host isn't there).
    fn w4cmut_into_library(&mut self, host: ObjId, cards: &[ObjId], shuffle: bool) {
        let owner = self.obj(host).owner;
        let mut rest = self.players[owner].library.clone();
        rest.retain(|&x| x != host);
        let mut joined = Vec::new();
        for &c in cards {
            self.move_to(c, Zone::Library);
            if self.obj(c).zone == Zone::Library {
                joined.push(c);
            }
        }
        if joined.is_empty() {
            return;
        }
        self.w4cmut_beneath(owner, host, &joined);
        if shuffle {
            self.shuffle_library(owner);
            return;
        }
        if self.obj(host).zone == Zone::Library {
            joined.insert(0, host);
        }
        let cards = joined.into_iter().map(|c| (c, self.obj(c).zcc)).collect();
        self.w4cmut.into_library.push(IntoLibrary {
            owner,
            host,
            cards,
            rest,
            rng: self.rng.state(),
        });
    }

    /// Puts `cards` (in `owner`'s library already) right beneath `host` there, the first highest.
    fn w4cmut_beneath(&mut self, owner: PlayerId, host: ObjId, cards: &[ObjId]) {
        let lib = &mut self.players[owner].library;
        if !lib.contains(&host) {
            return;
        }
        lib.retain(|x| !cards.contains(x));
        let at = lib.iter().position(|&x| x == host).unwrap_or(lib.len());
        for &c in cards {
            lib.insert(at, c); // the end is the top: each later one goes beneath
        }
    }

    /// The effect is done: unless it shuffled them in, the cards are together where it put the first
    /// one, and their owner chooses their order.
    fn w4cmut_settle_library(&mut self) {
        for e in std::mem::take(&mut self.w4cmut.into_library) {
            let cards: Vec<ObjId> = e
                .cards
                .iter()
                .filter(|&&(c, z)| self.obj(c).zcc == z && self.obj(c).zone == Zone::Library)
                .map(|&(c, _)| c)
                .collect();
            if cards.len() < 2 {
                continue;
            }
            if self.rng.state() != e.rng {
                let lib = &self.players[e.owner].library;
                let now: Vec<ObjId> = lib.iter().copied().filter(|x| e.rest.contains(x)).collect();
                let before: Vec<ObjId> = e.rest.iter().copied().filter(|x| now.contains(x)).collect();
                if now.len() < 2 || now != before {
                    continue; // shuffled in
                }
            }
            if cards[0] == e.host {
                self.w4cmut_beneath(e.owner, e.host, &cards[1..]);
            }
            self.w4cmut.order.push((e.owner, cards));
        }
    }

    /// `give_priority`'s hook: asks the next owner to order cards in their library, if there's one.
    pub(super) fn w4cmut_ask_order(&mut self, then: PlayerId) -> bool {
        while !self.w4cmut.order.is_empty() {
            let (owner, cards) = self.w4cmut.order.remove(0);
            self.w4cmut.order_then = then;
            let placed = Vec::new();
            self.ask(owner, Decision::W4cMutateLibraryOrder { cards, placed });
            if self.decision.is_some() {
                return true;
            }
        }
        false
    }

    // ---- Decisions ---------------------------------------------------------------------------

    pub(super) fn w4cmut_answers(&self, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W4cMutateLibraryOrder { cards, .. } => {
                cards.iter().copied().map(Action::Pick).collect()
            }
            _ => vec![Action::Mode(0), Action::Mode(1)],
        }
    }

    /// An answer to one of this lane's decisions. True if it wasn't part of a resolution, and what
    /// comes next has been arranged.
    pub(super) fn w4cmut_decide(&mut self, p: PlayerId, d: Decision, a: Action) -> bool {
        match (d, a) {
            (Decision::W4cMutateTopOrBottom { host, .. }, a) => {
                self.w4cmut_merge(host, a == Action::Mode(0));
                false
            }
            (Decision::W4cMutateFieldOrHand { card }, a) => {
                if self.obj(card).zone == Zone::Exile {
                    if a == Action::Mode(1) {
                        self.move_to(card, Zone::Hand);
                    } else {
                        self.w4cmut_enter(p, vec![card]);
                    }
                }
                false
            }
            (
                Decision::W4cMutateLibraryOrder {
                    mut cards,
                    mut placed,
                },
                Action::Pick(c),
            ) => {
                cards.retain(|&x| x != c);
                placed.push(c);
                if cards.len() > 1 {
                    self.ask(p, Decision::W4cMutateLibraryOrder { cards, placed });
                    return true;
                }
                placed.extend(cards);
                let lib = &mut self.players[p].library;
                let mut at: Vec<usize> = placed
                    .iter()
                    .filter_map(|c| lib.iter().position(|x| x == c))
                    .collect();
                at.sort_unstable_by(|a, b| b.cmp(a)); // the end of the list is the top
                for (i, c) in at.into_iter().zip(placed) {
                    lib[i] = c;
                }
                let then = self.w4cmut.order_then;
                self.give_priority(then);
                true
            }
            (d, a) => unreachable!("legal action {a:?} unhandled for {d:?}"),
        }
    }

    // ---- Effects -----------------------------------------------------------------------------

    /// X for one of the source's abilities: how many times it has mutated, as it last was.
    fn w4cmut_x(&self, item: &StackItem) -> u8 {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        // A trigger that went on the stack after the permanent left carries the count itself.
        self.w4cmut_times(item.source, zcc).max(item.x)
    }

    /// These exiled permanent cards enter together under `p`'s control, each Aura attached to what `p`
    /// chooses.
    fn w4cmut_enter(&mut self, p: PlayerId, cards: Vec<ObjId>) {
        let (auras, others) = cards.into_iter().partition(|&c| {
            let d = self.def_of(c);
            d.aura || d.reanimating_aura
        });
        self.exiled_permanents_enter(p, auras, others, Vec::new());
    }

    pub(super) fn w4cmut_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cMutateEffect) {
        let p = item.controller;
        match e {
            W4cMutateEffect::DestroyItsControllerCreates { slot, token } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(id).controller;
                    self.destroy(id);
                    if !self.has_left(q) {
                        self.create_token(q, token);
                    }
                }
            }
            W4cMutateEffect::ExileUntilXPermanents => {
                let x = self.w4cmut_x(item) as usize;
                let mut found = Vec::new();
                while found.len() < x {
                    let Some(&c) = self.players[p].library.last() else {
                        break;
                    };
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile && self.def_of(c).types.is_permanent() {
                        found.push(c);
                    }
                }
                self.w4cmut_enter(p, found);
            }
            W4cMutateEffect::ExileUntilNonlandPermanent => {
                while let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Exile);
                    let t = self.def_of(c).types;
                    if self.obj(c).zone == Zone::Exile && t.is_permanent() && !t.land {
                        self.ask(p, Decision::W4cMutateFieldOrHand { card: c });
                        break;
                    }
                }
            }
            W4cMutateEffect::DrainX => {
                let x = self.w4cmut_x(item) as i32;
                for q in self.opponents(p) {
                    self.lose_life(q, x);
                }
                self.gain_life(p, x);
            }
            W4cMutateEffect::ExileOpponentsTopToPlay => {
                for q in self.opponents(p) {
                    let Some(&c) = self.players[q].library.last() else {
                        continue;
                    };
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let zcc = self.obj(c).zcc;
                        self.face_down_exiled.push((c, zcc));
                        self.obj_mut(c).playable = Some((p, u32::MAX));
                    }
                }
            }
            W4cMutateEffect::ReturnTargets => {
                let cards: Vec<ObjId> = (0..item.targets.len())
                    .filter_map(|i| Game::slot_object(item, legal, i as u8))
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                let mut entered = Vec::new();
                for c in cards {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        entered.push(c);
                    }
                }
                self.entered_together(&entered);
            }
        }
    }
}
