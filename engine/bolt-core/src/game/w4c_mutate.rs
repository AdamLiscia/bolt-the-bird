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
//! `is_commander`, commander damage and the command-zone choice need no other hook. Only the commander
//! card goes to the command zone, so there the two swap ([`Game::w4cmut_commander_apart`],
//! [`Game::w4cmut_to_command`]): the id an effect exiled or killed stays with a card that's still there, and
//! whatever is to return it does.
//!
//! **Finding it again** (CR 731.3c). An effect that exiles or kills the permanent and then finds "that
//! card" finds all of them: [`Game::w4cmut_follow`] moves the rest along with the first, and
//! [`Game::w4cmut_mirror`] gives them what the effect gave the first (a counter, haste, a permission).
//!
//! **Copies with exceptions or an end** (game/w3c_c.rs). What a permanent is when it merges, exceptions
//! included, becomes its merged definition; the card is also added to what it will be once a temporary copy
//! ends (`Game::w3cc_merged`). A new way to copy a permanent goes in `tests::WAYS`, which fails without it.
//!
//! **Its abilities once it's gone.** After it leaves, triggers on the stack and delayed ones are still the
//! merged permanent's: [`Game::w4cmut_keep_abilities`] keeps them by number, from `W4C_MUTATE_KEPT` up. An
//! ability that triggers "from anywhere" isn't one of those (CR 603.6c): only the card that has it does, in
//! the graveyard, and it finds only that card.
//!
//! Rule numbers are those of the Comprehensive Rules effective November 6, 2026.
//!
//! Every hook is behind [`W4cMutateState::on`] (a card with mutate exists in this game) or
//! `Object::w4c_merged`, so any other game runs as before.

use super::*;
use std::ops::{Deref, DerefMut, Index};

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

/// These trigger numbers are abilities in `W4cMutateState::kept`, not a definition's. Higher ones belong to other modules.
pub(super) const W4C_MUTATE_KEPT: std::ops::Range<usize> = 1 << 20..1 << 24;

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

/// The pool only: `defs.iter()`, `defs.len()` and `defs.get(i)` don't see this game's merged definitions,
/// so `defs.get(i)` with a merged one's number is silently `None`. For any definition an object has or a
/// copy takes, use `defs[i]` ([`Index`] below), which finds both.
impl Deref for W4cMutateDefs {
    type Target = Arc<Vec<CardDef>>;

    fn deref(&self) -> &Self::Target {
        &self.base
    }
}

/// For tests that change a card of the pool (`Arc::make_mut`).
impl DerefMut for W4cMutateDefs {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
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
pub(super) struct Apart {
    host: ObjId,
    zcc: u32,
    others: Vec<(ObjId, u32)>,
    /// The host as it was when this was last mirrored; `None` once the effect is done.
    seen: Option<Box<Object>>,
    /// How many of the host's until-end-of-turn changes have been mirrored.
    modifiers: usize,
    /// Someone may play these cards: a land played from there is just that land.
    playable: bool,
    /// Triggers that got the permanent as their target as it left, without choosing one ("when this
    /// creature dies, return it"): (source, trigger).
    given: Vec<(ObjId, usize)>,
    /// Kept triggers of the host's own card, which triggered in the graveyard: they find only that card.
    own: Vec<usize>,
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
    pub(super) apart: Vec<Apart>,
    into_library: Vec<IntoLibrary>,
    /// Cards whose owner puts them in order in their library (CR 731.3a), and who has priority next.
    pub(super) order: Vec<(PlayerId, Vec<ObjId>)>,
    order_then: PlayerId,
    /// The resolving spell has just merged.
    merged_now: bool,
    /// Merged permanents that left, as they last were: (object, its zone-change count since, merged
    /// definition). One entry per object.
    left: Vec<(ObjId, u32, usize)>,
    /// Abilities that delayed triggers of those kept: trigger number `W4C_MUTATE_KEPT + i` is entry `i`.
    kept: Vec<Ability>,
}

/// `d` gains `m`'s abilities (CR 702.140e). A card with mutate has only triggers and keywords (tested
/// over the pool); activated and static abilities are added too, in case.
fn add_abilities(d: &mut CardDef, m: &CardDef) {
    d.keywords = d.keywords.with(m.keywords);
    d.triggers.extend(m.triggers.iter().cloned());
    d.activated.extend(m.activated.iter().cloned());
    d.statics.extend(m.statics.iter().cloned());
    d.changeling |= m.changeling; // from a copy's exception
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

    pub(super) fn w4cmut_pile(&self, id: ObjId) -> Option<usize> {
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
            // If it mutated while it was a copy, `before` has that card already (`w4cmut_merge`).
            self.w4cmut.piles[i].base = before;
            self.w4cmut.piles[i].layers.clear();
            self.obj_mut(id).printed_def = None;
        }
    }

    /// Builds pile `i`'s definition from its base and what has mutated onto it since.
    fn w4cmut_rebuild(&mut self, i: usize) {
        let p = &self.w4cmut.piles[i];
        let host = p.host;
        let d = self.w4cmut_build(p.base, p.face.as_ref(), &p.layers);
        let def = self.w4cmut_new_def(d);
        self.w4cmut_set_def(host, def);
    }

    /// Definition `base` (face down: `face`) once each of `layers` has merged with it.
    fn w4cmut_build(
        &self,
        base: usize,
        face: Option<&Arc<CardDef>>,
        layers: &[(usize, bool)],
    ) -> W4cMutateDef {
        let mut d = self.defs[base].clone();
        let mut top = self.defs.split(base).0;
        let mut face: Option<CardDef> = match (face, self.defs.merged_at(base)) {
            (Some(f), _) => Some((**f).clone()),
            (None, Some(m)) => m.face_down.as_deref().cloned(),
            (None, None) => None,
        };
        for &(card, on_top) in layers {
            let m = &self.defs[card];
            // CR 731.2i: a merged permanent isn't a double-faced permanent, but transforming it turns
            // each double-faced card in it that can transform. Its abilities are then the ones on that
            // card's other face (CR 702.140e); under another card, nothing else about it changes, as
            // the rest is the topmost card's (CR 731.2a).
            if let Some(back) = d.back.as_mut() {
                add_abilities(back, m);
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
        W4cMutateDef {
            top,
            def: Arc::new(d),
            face_down: face.map(Arc::new),
        }
    }

    fn w4cmut_new_def(&mut self, d: W4cMutateDef) -> usize {
        self.defs.merged.push(d);
        self.defs.len() + self.defs.merged.len() - 1
    }

    /// Definition `def` as the copy exceptions of `form` (`W3cObj::form`, game/w3c_c.rs) make it.
    fn w4cmut_formed(&mut self, def: usize, form: u32) -> usize {
        if form == 0 {
            return def;
        }
        let d = W4cMutateDef {
            top: self.w4cmut_top(def),
            def: Arc::clone(&self.w3cc.forms[form as usize - 1]),
            face_down: None,
        };
        self.w4cmut_new_def(d)
    }

    /// `def` with these exceptions once `card` has merged with it: for what a permanent goes back to
    /// when a copy effect older than the merge ends.
    pub(super) fn w4cmut_joined(&mut self, def: usize, form: u32, card: usize, on_top: bool) -> usize {
        let base = self.w4cmut_formed(def, form);
        let d = self.w4cmut_build(base, None, &[(card, on_top)]);
        self.w4cmut_new_def(d)
    }

    /// The card in the pool that `def` is, or the top one of a merged definition.
    pub(super) fn w4cmut_top(&self, def: usize) -> usize {
        self.defs.split(def).0
    }

    /// `w4cmut_or`, also for a permanent that has just died: as it last was (CR 608.2h).
    pub(super) fn w4cmut_last(&self, id: ObjId, def: usize) -> usize {
        let zcc = self.obj(id).zcc;
        let left = self.w4cmut.left.iter().find(|l| l.0 == id && l.1 == zcc);
        left.map_or_else(|| self.w4cmut_or(id, def), |l| l.2)
    }

    /// The ability a delayed trigger of a merged permanent that has left kept (`W4C_MUTATE_KEPT`).
    pub(super) fn w4cmut_kept(&self, n: usize) -> &Ability {
        &self.w4cmut.kept[n - W4C_MUTATE_KEPT.start]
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
                // While choosing, `x` isn't among the targets yet; on resolution it is. Over the total
                // then, each of them is illegal, which is Nethroi's ruling (2020-04-17): "the entire
                // selection of targets is illegal and nothing is returned to the battlefield."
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
        // A copy with exceptions (game/w3c_c.rs), of the spell or of what it mutates onto: they're
        // copiable values, so they're part of what merges (CR 707.9a-b).
        let card = self.w4cmut_def(spell);
        let card = self.w4cmut_formed(card, self.obj(spell).w3cc.form);
        let form = self.obj(host).w3cc.form;
        if form > 0 {
            let def = self.w4cmut_def(host);
            let def = self.w4cmut_formed(def, form);
            self.w4cmut_set_def(host, def);
            self.obj_mut(host).w3cc.form = 0;
            if let Some(i) = self.w4cmut_pile(host) {
                let p = &mut self.w4cmut.piles[i];
                (p.base, p.face) = (def, None);
                p.layers.clear();
            }
        }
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
        // The copy effects it's under are older: `card` stays when they end (CR 613.7b, 731.2a).
        let mut until_eot = std::mem::take(&mut self.copy_until_eot);
        for e in until_eot.iter_mut().filter(|e| e.0 == host) {
            e.2 = self.w4cmut_joined(e.2, 0, card, on_top);
        }
        self.copy_until_eot = until_eot;
        if self.w3cc.on {
            self.w3cc_merged(host, card, on_top);
        }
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
        self.w4cmut_exchange(i, part);
    }

    /// The host of pile `i` and `part`, one of the cards in it, become each other's card.
    fn w4cmut_exchange(&mut self, i: usize, part: ObjId) {
        self.w4cmut_forget(part);
        let host = self.w4cmut.piles[i].host;
        let own = self.obj(part).def;
        // A melded permanent's own card is in lane X's list (game/lp_x.rs).
        let was = match self.lpx.melded.iter_mut().find(|m| m.host == host) {
            Some(m) => std::mem::replace(&mut m.host_def, own),
            None => std::mem::replace(&mut self.w4cmut.piles[i].home, own),
        };
        self.obj_mut(part).def = was;
        self.w4cmut_keep_abilities(part, self.obj(part).zcc, own);
        self.w4cmut_swap_status(host, part);
    }

    /// `part` is another card from here on: nothing that remembered the one it was (exiled with a
    /// permanent, then cast from there) may find it. Lists with a zone-change count can't, as `part` has
    /// just changed zones (CR 400.7) or does next; neither can its spell's targets on the stack.
    fn w4cmut_forget(&mut self, part: ObjId) {
        self.links.retain(|l| l.2 != part);
        self.hand_links.retain(|l| l.2 != part);
        for o in &mut self.objects {
            if o.linked_card == Some(part) {
                o.linked_card = None;
            }
        }
    }

    /// What belongs to the card and not to the object, besides its definition: being a commander, what
    /// it has cost and dealt as one, being a token.
    fn w4cmut_swap_status(&mut self, a: ObjId, b: ObjId) {
        let status = |o: &Object| {
            (
                o.copy_token,
                o.command_zone_casts,
                o.commander_tax,
                o.commander_choice_pending,
            )
        };
        let (of_a, of_b) = (status(self.obj(a)), status(self.obj(b)));
        for (id, new) in [(a, of_b), (b, of_a)] {
            let o = self.obj_mut(id);
            (
                o.copy_token,
                o.command_zone_casts,
                o.commander_tax,
                o.commander_choice_pending,
            ) = new;
        }
        let swap = |x: &mut ObjId| {
            if *x == a {
                *x = b;
            } else if *x == b {
                *x = a;
            }
        };
        let all = self.commanders.iter_mut().chain(self.partners.iter_mut());
        for c in all.flatten() {
            swap(c);
        }
        for e in &mut self.commander_damage_from {
            swap(&mut e.0);
        }
    }

    // ---- To the command zone -----------------------------------------------------------------

    /// `move_to`'s hook: `id`, a commander, would go to the command zone instead of where it's headed. If
    /// it's a merged permanent with another card in it, true: the permanent goes on as that card, and the
    /// commander, now one of the cards under it, goes its own way (CR 731.3, 903.9).
    pub(super) fn w4cmut_commander_apart(&mut self, id: ObjId) -> bool {
        let Some(i) = self.w4cmut_pile(id) else {
            return false;
        };
        let mut others = self.w4cmut.piles[i].others.iter().copied();
        let Some(part) = others.find(|&c| !self.is_token(c) && !self.is_commander(c)) else {
            return false;
        };
        self.w4cmut_exchange(i, part);
        true
    }

    /// `move_to`'s hook: `id` goes to the command zone. If it's a commander that left the battlefield as a
    /// merged permanent and another of its cards is still with it, `id` stays there as that card, and the
    /// commander is the id returned: whatever is waiting to return `id` still finds a card (CR 731.3c).
    pub(super) fn w4cmut_to_command(&mut self, id: ObjId) -> ObjId {
        let (zone, zcc) = (self.obj(id).zone, self.obj(id).zcc);
        let mut apart = self.w4cmut.apart.iter();
        let Some(i) = apart.position(|a| a.host == id && a.zcc == zcc) else {
            return id;
        };
        let here = |&(c, z): &(ObjId, u32)| self.obj(c).zcc == z && self.obj(c).zone == zone;
        let Some(k) = self.w4cmut.apart[i].others.iter().position(here) else {
            return id;
        };
        if !self.is_commander(id) {
            return id;
        }
        let (part, z) = self.w4cmut.apart[i].others.remove(k);
        let own = self.w4cmut_swap_waiting((id, zcc), (part, z));
        if self.w4cmut.apart[i].others.is_empty() {
            self.w4cmut.apart.remove(i);
        } else {
            self.w4cmut.apart[i].own = own;
        }
        self.w4cmut_forget(part);
        let (was, own) = (self.obj(id).def, self.obj(part).def);
        self.obj_mut(id).def = own;
        self.obj_mut(part).def = was;
        self.w4cmut_keep_abilities(id, zcc, was);
        self.w4cmut_keep_abilities(part, z, own);
        self.w4cmut_swap_status(id, part);
        part
    }

    /// Before `id` and `part` become each other's card in the zone they went to: triggers waiting to go on
    /// the stack stay with their card. Those the merged permanent had as it left are `id`'s and have a
    /// zone-change count (`w4cmut_left`); a card's own don't yet. Returns those `id` has now.
    fn w4cmut_swap_waiting(&mut self, id: (ObjId, u32), part: (ObjId, u32)) -> Vec<usize> {
        let mut own = Vec::new();
        for k in 0..self.triggered.len() {
            let t = &mut self.triggered[k];
            if t.extra == Some(part.0) {
                t.extra = Some(id.0);
            }
            for c in t
                .targets
                .iter_mut()
                .filter(|c| **c == Chosen::Object(part.0, part.1))
            {
                *c = Chosen::Object(id.0, id.1);
            }
            let to = match (t.kind, t.source_zcc) {
                (StackKind::Trigger(_), None) if t.source == part.0 => id,
                (StackKind::Trigger(_), None) if t.source == id.0 => part,
                _ => continue,
            };
            let n = self.w4cmut_keep_waiting(k);
            let t = &mut self.triggered[k];
            (t.source, t.source_zcc) = (to.0, Some(to.1));
            if to == id {
                own.push(n);
            }
        }
        own
    }

    /// The ability of the waiting trigger `k` is kept as it is now, under the number returned.
    fn w4cmut_keep_waiting(&mut self, k: usize) -> usize {
        let ability = self.ability_of(&self.triggered[k]).clone();
        self.w4cmut.kept.push(ability);
        let n = W4C_MUTATE_KEPT.start + self.w4cmut.kept.len() - 1;
        self.triggered[k].kind = StackKind::Trigger(n);
        n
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
            self.w4cmut.left.retain(|l| l.0 != id);
            self.w4cmut.left.push((id, zcc, v));
        }
        let was = self.obj(id).w4c_merged;
        let pile = self.w4cmut.piles.remove(i);
        let o = self.obj_mut(id);
        o.def = pile.home;
        o.w4c_merged = None;
        o.printed_def = None;
        (o.w3cc.form, o.w3cc.mine) = (0, false);
        if let Some(v) = was {
            self.w4cmut_keep_abilities(id, zcc, v);
        }
        // "Put into a graveyard from anywhere" (CR 603.6c): the host's own card's, once it's there. The
        // other cards' trigger as they arrive.
        let mut own = Vec::new();
        if self.obj(id).zone == Zone::Graveyard && !self.is_token(id) {
            let before = self.triggered.len();
            self.fire_source(id, When::PutIntoGraveyardFromAnywhere);
            for k in before..self.triggered.len() {
                own.push(self.w4cmut_keep_waiting(k));
            }
        }
        // To `Zone::Left` too: everything a player who leaves the game owns goes (CR 800.4a).
        let to = match to {
            Zone::Gone | Zone::Stack | Zone::Battlefield => Zone::Exile, // never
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
        // Nobody has chosen targets since it left: a trigger that has it as one was given it.
        let it = Chosen::Object(id, zcc);
        let given = self.triggered.iter().filter(|t| t.targets.contains(&it));
        let given: Vec<(ObjId, usize)> = given
            .filter_map(|t| match t.kind {
                StackKind::Trigger(n) => Some((t.source, n)),
                _ => None,
            })
            .collect();
        let void = self.obj(id).void_counter;
        let mut others = Vec::new();
        for c in cards {
            self.move_to(c, to);
            if void && self.obj(c).zone == Zone::Exile {
                self.obj_mut(c).void_counter = true; // Dauthi Voidwalker's replacement (CR 731.3d)
            }
            if self.obj(c).zone == Zone::Graveyard {
                self.obj_mut(c).graveyard_from_battlefield = true;
            }
            if self.obj(c).zone == to {
                others.push((c, self.obj(c).zcc));
            }
        }
        if self.obj(id).zone == to && matches!(to, Zone::Graveyard | Zone::Exile) {
            self.w4cmut_apart(id, others, given, own);
        }
    }

    /// The merged permanent `id` left (`zcc`: its count since) and is the card `home` again, whose
    /// triggers may have other numbers than the definition `was` had: what's on the stack, and the
    /// delayed triggers it made, keep the abilities they had (CR 603.7, 113.7a).
    fn w4cmut_keep_abilities(&mut self, id: ObjId, zcc: u32, was: usize) {
        let was = self.defs[was].triggers.clone();
        let now = self.defs[self.obj(id).def].triggers.clone();
        let old = zcc.wrapping_sub(1);
        for i in &self.items {
            let (StackKind::Trigger(n), true) = (i.kind, i.source == id && i.source_zcc == Some(old)) else {
                continue;
            };
            let known = |e: &(ObjId, u32, usize, Ability)| (e.0, e.1, e.2) == (id, old, n);
            if let (Some(t), false) = (was.get(n), self.trigger_snapshots.iter().any(known)) {
                self.trigger_snapshots.push((id, old, n, t.ability.clone()));
            }
        }
        let mut kept = std::mem::take(&mut self.w4cmut.kept);
        let mut keep = |source: ObjId, n: &mut usize| {
            if source == id && was.get(*n) != now.get(*n) {
                if let Some(t) = was.get(*n) {
                    kept.push(t.ability.clone());
                    *n = W4C_MUTATE_KEPT.start + kept.len() - 1;
                }
            }
        };
        // Every list of delayed triggers: (source, trigger, ...).
        for e in &mut self.delayed_on_attack {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.delayed_on_next_attack {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.copy_next_spell {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.copy_next_instant_sorcery {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.next_creature_spell {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.delayed_next_upkeep {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.lppb.destroy_at_end_of_combat {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.w3ch.end_of_combat {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.delayed_this_turn {
            keep(e.1, &mut e.2);
        }
        for e in &mut self.dies_under_control {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.granted_combat_damage {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.granted_tapped {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.delayed_slot_to_graveyard {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.delayed_slot_dies {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.granted_attack {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.chosen_combat_damage {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.lppa.combat_damage_draws {
            keep(e.2, &mut e.3);
        }
        for e in &mut self.token_linked_exile {
            keep(e.4, &mut e.5);
        }
        for e in &mut self.delayed_end_step_exiled {
            keep(e.0, &mut e.1);
        }
        for e in &mut self.damage_shields {
            keep(e.2, &mut e.3);
        }
        for (_, from) in &mut self.t8.rad {
            if let Some((source, n)) = from {
                keep(*source, n);
            }
        }
        for (_, kind, source) in &mut self.emblems {
            if let EmblemKind::OnAnySpellCast { trigger }
            | EmblemKind::Triggered { trigger, .. }
            | EmblemKind::OnYourColorSpellCast { trigger, .. } = kind
            {
                keep(*source, trigger);
            }
        }
        // By object, as the map has no fixed order.
        for k in 0..self.objects.len() {
            for m in self.until_eot.0.get_mut(&ObjId(k as u32)).into_iter().flatten() {
                if let Some((source, n, _)) = &mut m.dies {
                    keep(*source, n);
                }
            }
        }
        self.w4cmut.kept = kept;
    }

    // ---- Finding every card (CR 731.3c) --------------------------------------------------------

    fn w4cmut_apart(
        &mut self,
        host: ObjId,
        others: Vec<(ObjId, u32)>,
        given: Vec<(ObjId, usize)>,
        own: Vec<usize>,
    ) {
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
            given,
            own,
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
        if !matches!(
            to,
            Zone::Battlefield | Zone::Hand | Zone::Graveyard | Zone::Library
        ) {
            return; // cast from there: one card; to the command zone: see `w4cmut_to_command`
        }
        let found = match self.resolving.as_ref().map(|r| &r.item) {
            // The card itself was chosen as the target: only it moves.
            Some(it) if self.w4cmut_chose(it, &a, was) => false,
            // So is what the card itself triggered in the graveyard.
            Some(it) if it.source == id && matches!(it.kind, StackKind::Trigger(n) if a.own.contains(&n)) => {
                false
            }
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
        self.w4cmut_apart(id, moved, Vec::new(), Vec::new());
    }

    /// Whether `it` has the card of `a` as a target it chose where it is now (`zcc`), not one its trigger
    /// was given ("return it").
    fn w4cmut_chose(&self, it: &StackItem, a: &Apart, zcc: u32) -> bool {
        let given = matches!(it.kind, StackKind::Trigger(n) if a.given.contains(&(it.source, n)));
        let slots = &self.ability_of(it).targets;
        let mut targets = it.targets.iter().enumerate();
        !given
            && targets.any(|(i, &t)| {
                t == Chosen::Object(a.host, zcc) && !slots.get(i).is_some_and(|f| f.triggering)
            })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{
        GrowPdEffect, LpFEffect, LpGuEffect, LpPaEffect, LpPbEffect, LpPdEffect, LpUEffect, S16Effect,
        SubsystemEffect, T8Effect, W3cCEffect, W3cFEffect, W3cObjs, W3cRider, W3cTokens, W3cUntil,
    };
    use std::collections::{BTreeMap, BTreeSet};

    const LAND: usize = 0;
    const HOST: usize = 1;
    const MUT: usize = 2;
    const OTHER: usize = 3;
    const TOKEN: usize = 4;
    const LEGEND: usize = 5;

    /// Two seats, six lands each, seat 0's turn 3. `HOST` has deathtouch and a trigger, `MUT` flying,
    /// mutate and another trigger.
    fn game() -> Game {
        let trigger = |when, e| crate::effect::Trigger {
            when,
            ability: Ability::new(vec![], vec![e]),
        };
        let mut host = CardDef::creature("Host", "{1}{G}", 2, 2, Keywords::DEATHTOUCH);
        host.triggers = vec![trigger(When::Dies, Effect::OffspringCopy)];
        let mut mutate = CardDef::creature("Mut", "{3}{G}", 4, 4, Keywords::FLYING);
        mutate.mana_ext.w4c_mutate.mutate = true;
        mutate.subtypes = vec!["Beast".to_string()];
        let mutates = When::W4cMutate(W4cMutateWhen::Mutates);
        mutate.triggers = vec![trigger(mutates, Effect::PhalanxCopies)];
        let mut token = CardDef::creature("Token", "{1}", 1, 1, Keywords::NONE);
        token.token = true;
        let mut legend = CardDef::creature("Legend", "{1}{G}", 2, 2, Keywords::NONE);
        legend.types.legendary = true;
        let defs = Arc::new(vec![
            CardDef::basic_land("Forest", crate::Color::Green),
            host,
            mutate,
            CardDef::creature("Other", "{4}{G}", 5, 5, Keywords::NONE),
            token,
            legend,
        ]);
        let deck = [LAND; 40];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &[&deck, &deck], &[&[LEGEND], &[LEGEND]], options, 1, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        for p in [0, 1] {
            for _ in 0..6 {
                put(&mut g, p, LAND);
            }
        }
        g
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn chosen(g: &Game, x: ObjId) -> Chosen {
        Chosen::Object(x, g.obj(x).zcc)
    }

    /// The spell `spell`, on the stack, resolves mutating onto `host`.
    fn merge(g: &mut Game, host: ObjId, spell: ObjId, on_top: bool) {
        let item = StackItem {
            alt: true,
            targets: vec![chosen(g, host)],
            ..Game::casting(spell, 0)
        };
        g.resolving = Some(Resolving {
            item,
            legal: vec![true],
            remaining: std::collections::VecDeque::new(),
            acts: true,
        });
        g.w4cmut_merge(host, on_top);
        g.resolving = None;
        g.w4cmut.merged_now = false;
        g.triggered.clear();
    }

    /// `Mut` on top of `Host`.
    fn merged(g: &mut Game) -> ObjId {
        let host = put(g, 0, HOST);
        let spell = g.add_card(0, MUT, Zone::Stack);
        merge(g, host, spell, true);
        assert!(whole(g, host));
        host
    }

    /// Whether `x` has everything `merged` has.
    fn whole(g: &Game, x: ObjId) -> bool {
        let d = g.def_of(x);
        d.name == "Mut"
            && d.keywords.has(Keywords::FLYING)
            && d.keywords.has(Keywords::DEATHTOUCH)
            && d.triggers.len() == 2
    }

    // ---- Every way to copy a permanent ---------------------------------------------------------

    /// What a place that makes a copy copies.
    #[derive(Clone, Copy, Debug)]
    enum Copies {
        /// A permanent: `exercise` runs it on a merged one.
        Permanent,
        /// A permanent, only through this other row, which `exercise` runs.
        By(&'static str),
        /// Never a permanent, for this reason.
        No(&'static str),
    }
    use Copies::*;

    /// Every place in the engine that makes a copy: the function, and in a function that's a list of
    /// effects or decisions, which one. `every_way_to_copy_is_listed` reads the source and fails if one
    /// is missing here. A new one that copies a permanent goes in as `Permanent`, with a case in
    /// `exercise`, and takes its definition from `Game::w4cmut_or`.
    const WAYS: &[(&str, Copies)] = &[
        ("continue_resolving", No("a spell on the stack, never merged")),
        (
            "copy_attached_then_eight_same_name_wins",
            By("run_effect/Effect::CopyAttachedThenEightSameNameWins"),
        ),
        (
            "copy_each_creature_token",
            By("run_effect/Effect::CopyEachCreatureTokenYouControl"),
        ),
        (
            "copy_tokens_entered_this_turn",
            By("run_effect/Effect::CopyTokensEnteredThisTurnIfBlessing"),
        ),
        (
            "create_token",
            No("a token's own definition; a populated one comes from `populate_copy`"),
        ),
        (
            "decide/Decision::CopyOneFromGraveyardBatch",
            No("a card in a graveyard"),
        ),
        (
            "decide/Decision::DelinaAgain",
            By("run_effect/Effect::DelinaRoll"),
        ),
        ("decide/Decision::EnterAsCopy", Permanent),
        (
            "decide/Decision::MayPayCopyAttachedElseToken",
            By("run_effect/Effect::TokenCopyOfSlot"),
        ),
        ("decide/Decision::MirrormindCopies", By("token_copy_of")),
        ("decide/Decision::MyriadCopy", By("myriad_copy")),
        ("decide/Decision::ParadigmCast", No("a card in exile")),
        ("decide/Decision::PickOneOf", By("lppa_tokens_become_copy")),
        ("decide/Decision::Populate", By("populate_copy")),
        ("delina_roll", By("run_effect/Effect::DelinaRoll")),
        (
            "destroy_then_two_half_copies",
            By("run_effect/Effect::DestroyThenTwoHalfCopies"),
        ),
        ("exile_token_copy_black_zombie", No("a card in a graveyard")),
        ("grpd_effect8/GrowPdEffect::YennaCopy", Permanent),
        ("lpf_effect/LpFEffect::FirionCopy", Permanent),
        (
            "lpgu_effect/LpGuEffect::TokenCopyOfEachYourArtifactCreature",
            Permanent,
        ),
        (
            "lpp_effect/LpPEffect::ExileSlotBecomeCopy",
            No("a card in a graveyard"),
        ),
        (
            "lpp_effect/LpPEffect::LazavBecomesCopy",
            No("a card in a graveyard"),
        ),
        (
            "lppa_effect/LpPaEffect::BecomeCopyOfSlotUntilEotKeepName",
            Permanent,
        ),
        ("lppa_tokens_become_copy", Permanent),
        ("lppb_effect/LpPbEffect::CastCipherCopy", No("a card in exile")),
        ("lppb_effect/LpPbEffect::GrowTargetPlayerCopiesSource", Permanent),
        ("lppb_effect/LpPbEffect::SlotBecomesCopyEot", Permanent),
        ("lppb_effect/LpPbEffect::SwarmToken", By("tapped_token_copies")),
        ("lppb_effect/LpPbEffect::TokenCopyOfExtraRobot", Permanent),
        ("lppd_effect/LpPdEffect::RatadrabikCopy", Permanent),
        (
            "lppd_effect/LpPdEffect::ReanimateThenOneOneCopyIfNonlegendary",
            No("a card that has just entered"),
        ),
        ("lppd_one_one_copy", No("a card that has just entered")),
        (
            "lppd_ratadrabik_copy",
            By("lppd_effect/LpPdEffect::RatadrabikCopy"),
        ),
        (
            "lpu_copy_until_eot",
            By("lpu_effect/LpUEffect::BecomeCopyOfSlotUntilEotArtifact"),
        ),
        ("lpu_decide/Decision::LpUScionSearch", No("a card in a graveyard")),
        (
            "lpu_effect/LpUEffect::BecomeCopyOfSlotUntilEotArtifact",
            Permanent,
        ),
        ("mppc_siegebreaker", No("a card in exile")),
        ("myriad_copy", Permanent),
        (
            "nonland_permanents_become_copy",
            By("run_effect/Effect::YourNonlandPermanentsBecomeCopyOf"),
        ),
        (
            "apply/Decision::GrowSacrificeArtifactsForCost",
            No("a prepared creature's spell"),
        ),
        ("populate_copy", Permanent),
        ("prepare_cast_copy", No("a prepared creature's spell")),
        ("run_effect/Effect::BecomeCopyOfSlotUntilEot", Permanent),
        ("run_effect/Effect::CastImprintedCopy", No("a card in exile")),
        ("run_effect/Effect::CopyAttachedNonlegendaryHaste", Permanent),
        ("run_effect/Effect::CopyAttachedThenEightSameNameWins", Permanent),
        ("run_effect/Effect::CopyEachCreatureTokenYouControl", Permanent),
        ("run_effect/Effect::CopyEachTokenYouControl", Permanent),
        ("run_effect/Effect::CopyHasteDiesDrawSacrifice", Permanent),
        (
            "run_effect/Effect::CopyLinkedExileAttacking",
            No("a card in exile"),
        ),
        ("run_effect/Effect::CopyToken", Permanent),
        ("run_effect/Effect::CopyTokenTwiceIfSubtype", Permanent),
        ("run_effect/Effect::CopyTokenX", Permanent),
        (
            "run_effect/Effect::CopyTokensEnteredThisTurnIfBlessing",
            Permanent,
        ),
        ("run_effect/Effect::DelinaRoll", Permanent),
        ("run_effect/Effect::DestroyThenTwoHalfCopies", Permanent),
        (
            "run_effect/Effect::EternalizeSelf",
            No("the card exiled from a graveyard to pay for it"),
        ),
        ("run_effect/Effect::ExileCastCopyFree", No("a card in exile")),
        (
            "run_effect/Effect::ExileCastCopyFreeEachInstantSorcery",
            No("a card in exile"),
        ),
        (
            "run_effect/Effect::ExileMakeEnchantmentCopy",
            No("a card in a graveyard"),
        ),
        (
            "run_effect/Effect::ExileSlotTokenCopyBlackZombie4",
            No("a card in a graveyard"),
        ),
        ("run_effect/Effect::InsectOrCopyWithSixLands", Permanent),
        ("run_effect/Effect::OffspringCopy", Permanent),
        ("run_effect/Effect::OthersBecomeCopyOfTarget", Permanent),
        ("run_effect/Effect::PhalanxCopies", Permanent),
        ("run_effect/Effect::Populate", By("populate_copy")),
        ("run_effect/Effect::SourceBecomesCopyOfSlot", Permanent),
        (
            "run_effect/Effect::TappedTokenCopiesOfBatch",
            By("tapped_token_copies"),
        ),
        ("run_effect/Effect::TargetPlayerCreatesTokenCopyOf", Permanent),
        (
            "run_effect/Effect::TokenCopyOfGraveyardCardArtifact",
            No("a card in a graveyard"),
        ),
        ("run_effect/Effect::TokenCopyOfSlot", Permanent),
        (
            "run_effect/Effect::TokenCopyOfSlotNonlegendaryIfSubtype",
            Permanent,
        ),
        ("run_effect/Effect::TokenCopyOfSlotOnceEachTurn", Permanent),
        (
            "run_effect/Effect::TokenCopyOfSourceArtifactIfNontoken",
            Permanent,
        ),
        ("run_effect/Effect::UpkeepTokenCopyOfSource", Permanent),
        ("run_effect/Effect::YourNonlandPermanentsBecomeCopyOf", Permanent),
        ("s16_effect/S16Effect::ArtifactCopyExileOthers", Permanent),
        (
            "source_becomes_copy_of_slot",
            By("run_effect/Effect::SourceBecomesCopyOfSlot"),
        ),
        ("subsystem_effect/SubsystemEffect::AttackingOneOneCopy", Permanent),
        ("t8_effect/T8Effect::BecomeCopyOfSlotWithFlying", Permanent),
        ("tapped_token_copies", Permanent),
        (
            "token_copy_nonlegendary_if_subtype",
            By("run_effect/Effect::TokenCopyOfSlotNonlegendaryIfSubtype"),
        ),
        ("token_copy_of", Permanent),
        (
            "token_copy_of_graveyard_card_artifact",
            No("a card in a graveyard"),
        ),
        ("token_copy_of_slot", By("run_effect/Effect::TokenCopyOfSlot")),
        (
            "upkeep_token_copy",
            By("run_effect/Effect::UpkeepTokenCopyOfSource"),
        ),
        ("w3cc_apply", By("w3cc_effect/W3cCEffect::Become")),
        ("w3cc_become", By("w3cc_effect/W3cCEffect::Become")),
        ("w3cc_effect/W3cCEffect::Become", Permanent),
        ("w3cc_effect/W3cCEffect::CastCopies", No("a card in exile")),
        (
            "w3cc_effect/W3cCEffect::CopySpell",
            No("a spell on the stack, never merged"),
        ),
        ("w3cc_effect/W3cCEffect::Tempted", Permanent),
        ("w3cc_effect/W3cCEffect::Tokens", Permanent),
        ("w3cc_end", By("w3cc_effect/W3cCEffect::Become")),
        ("w3cc_entered", By("w3cc_effect/W3cCEffect::Become")),
        ("w3cc_show", By("w3cc_effect/W3cCEffect::Become")),
        ("w3cc_spell_copy", No("a spell on the stack, never merged")),
        ("w3cc_token_copies", By("w3cc_effect/W3cCEffect::Tokens")),
        ("w3cc_tokens", By("w3cc_effect/W3cCEffect::Tokens")),
        ("w3cf_copies", By("w3cf_effect/W3cFEffect::SquadCopies")),
        ("w3cf_decide", By("w3cf_effect/W3cFEffect::CopyAttackingModified")),
        ("w3cf_effect/W3cFEffect::CopyAttackingModified", Permanent),
        (
            "w3cf_effect/W3cFEffect::Encore",
            No("the card exiled from a graveyard to pay for it"),
        ),
        ("w3cf_effect/W3cFEffect::SquadCopies", Permanent),
        (
            "w3cf_mirror_next",
            By("w3cf_effect/W3cFEffect::CopyAttackingModified"),
        ),
        (
            "w3cg_effect/W3cGEffect::ExileRandomPermanentTokenCopy",
            No("a card in a graveyard"),
        ),
    ];

    /// Functions that put in the cards of a game, or call one of `WAYS` in the course of play.
    const NOT_WAYS: &[&str] = &["new", "new_commander_seats", "add_card"];

    /// Reads of an object's `def` into a name that aren't for a copy of a permanent, besides those of
    /// the rows above that say `No`: (function, why).
    const OTHER_READS: &[(&str, &str)] = &[
        ("determinize", "hidden cards change places"),
        ("lpx_meld", "the melded card's own"),
        ("w3cc_entered", "the card's own, for when it doesn't enter"),
        (
            "decide/Decision::EnterAsCopy",
            "the card's own: what it may enter as",
        ),
    ];

    /// The engine's source, a file at a time, without unit tests, comments and this lane's file.
    fn source() -> Vec<(String, Vec<String>)> {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![src.join("game.rs")];
        for e in std::fs::read_dir(src.join("game")).expect("the lanes' files") {
            files.push(e.expect("a file").path());
        }
        files.retain(|f| f.extension().is_some_and(|x| x == "rs") && !f.ends_with("w4c_mutate.rs"));
        files.sort();
        assert!(files.len() > 40, "{files:?}");
        let read = |f: &std::path::PathBuf| {
            let text = std::fs::read_to_string(f).expect("a source file");
            let lines = text.lines().take_while(|l| !l.starts_with("mod tests"));
            let lines = lines.map(str::trim).filter(|l| !l.starts_with("//"));
            (
                f.display().to_string(),
                lines.map(str::to_string).collect::<Vec<String>>(),
            )
        };
        files.iter().map(read).collect()
    }

    /// The function a line begins, if it does.
    fn function(line: &str) -> Option<&str> {
        let mut t = line;
        for p in ["pub ", "pub(crate) ", "pub(super) ", "const "] {
            t = t.strip_prefix(p).unwrap_or(t);
        }
        t.strip_prefix("fn ")?.split(['(', '<']).next()
    }

    /// The effect or decision whose case a line begins, if it does.
    fn case(line: &str) -> Option<String> {
        let mut t = line;
        for p in ["| ", "if let ", "let ", "(", "d @ ", "("] {
            t = t.strip_prefix(p).unwrap_or(t);
        }
        let (of, rest) = t.split_once("::")?;
        let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
        let name = rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next()?;
        let case = (of.ends_with("Effect") || of == "Decision") && word(of) && word(name);
        case.then(|| format!("{of}::{name}"))
    }

    /// Each line of the source with its place, as `WAYS` names them.
    fn places() -> Vec<(String, String)> {
        let mut v = Vec::new();
        for (_, lines) in source() {
            let (mut name, mut of) = (String::new(), String::new());
            for l in lines {
                if let Some(f) = function(&l) {
                    (name, of) = (f.to_string(), String::new());
                    continue;
                }
                if let Some(c) = case(&l) {
                    of = format!("/{c}");
                }
                v.push((format!("{name}{of}"), l));
            }
        }
        v
    }

    #[test]
    fn every_way_to_copy_is_listed() {
        let listed: BTreeMap<&str, Copies> = WAYS.iter().copied().collect();
        assert_eq!(listed.len(), WAYS.len(), "a row twice");
        // What makes a copy: the two basic calls, and every function listed that uses them.
        let calls: Vec<String> = ["add_card", "become_copy"]
            .into_iter()
            .chain(WAYS.iter().map(|w| w.0).filter(|w| !w.contains('/')))
            .filter(|w| !["continue_resolving", "create_token", "w3cc_end", "w3cf_decide"].contains(w))
            .map(|w| format!("self.{w}("))
            .collect();
        let places = places();
        let mut found: BTreeSet<&str> = BTreeSet::new();
        let mut basic: BTreeSet<&str> = BTreeSet::new();
        let mut hooked: BTreeSet<&str> = BTreeSet::new();
        for (at, l) in &places {
            if NOT_WAYS.contains(&at.as_str()) {
                continue;
            }
            if calls.iter().any(|c| l.contains(c)) {
                found.insert(at);
            }
            if l.contains("self.add_card(") || l.contains("self.become_copy(") {
                basic.insert(at);
            }
            if l.contains("w4cmut_") || l.contains("w3cc_copy_of(") {
                hooked.insert(at);
            }
        }
        let rows: BTreeSet<&str> = listed.keys().copied().collect();
        let new: Vec<_> = found.difference(&rows).collect();
        assert!(new.is_empty(), "new ways to copy, to add to `WAYS`: {new:?}");
        // (`populate_copy` calls `create_token`; the read before it is checked below.)
        let gone: Vec<_> = rows
            .difference(&found)
            .filter(|w| **w != "populate_copy")
            .collect();
        assert!(gone.is_empty(), "no longer in the source: {gone:?}");
        for (&way, &copies) in &listed {
            match copies {
                No(why) => assert!(!why.is_empty(), "{way}: say why"),
                // Given a definition by their callers, which are in the list themselves.
                _ if ["w3cc_show", "w3cf_copies", "w3cc_token_copies"].contains(&way) => {}
                By(_) | Permanent => assert!(
                    !basic.contains(way) || hooked.contains(way),
                    "{way} copies a permanent without `w4cmut_or`"
                ),
            }
            if let By(other) = copies {
                assert!(matches!(listed.get(other), Some(Permanent)), "{way}: {other}");
            }
        }
    }

    #[test]
    fn every_read_of_a_definition_to_copy_is_hooked() {
        let places = places();
        let mut raw = Vec::new();
        for (k, (at, l)) in places.iter().enumerate() {
            let read = l.starts_with("let ") && l.contains("self.obj(");
            if !read || !(l.ends_with(".def;") || l.ends_with(".def);")) {
                continue;
            }
            let next = places.get(k + 1).map_or("", |n| n.1.as_str());
            let no = WAYS.iter().any(|w| w.0 == at && matches!(w.1, No(_)));
            if !next.contains("w4cmut_") && !no && !OTHER_READS.iter().any(|r| r.0 == at) {
                raw.push(format!("{at}: {l}"));
            }
        }
        assert!(
            raw.is_empty(),
            "add `w4cmut_or` after these, or list them: {raw:#?}"
        );
    }

    /// Runs the way to copy `way` on a merged permanent, and returns what became or was created as a
    /// copy.
    fn exercise(way: &str) -> (Game, Vec<ObjId>) {
        let mut g = game();
        let m = merged(&mut g);
        let other = put(&mut g, 0, OTHER);
        let slot = StackItem {
            targets: vec![chosen(&g, m)],
            x: 1,
            ..Game::casting(other, 0)
        };
        let own = StackItem {
            amount: 1,
            ..Game::casting(m, 0)
        };
        let on_extra = StackItem {
            extra: Some(m),
            ..Game::casting(other, 0)
        };
        let run = |g: &mut Game, i: &StackItem, e: Effect| g.run_effect(i, &vec![true; i.targets.len()], e);
        let mut seen = g.objects.len();
        let mut became = Vec::new();
        let (at_other, at_m) = (chosen(&g, other), (m, g.obj(m).zcc));
        let name = way.rsplit("::").next().unwrap_or(way);
        match name {
            // ---- by name
            "token_copy_of" => {
                g.token_copy_of(0, m);
            }
            "populate_copy" => g.populate_copy(0, m),
            "tapped_token_copies" => g.tapped_token_copies(0, vec![at_m]),
            "myriad_copy" => {
                g.combat = Some(Combat::default());
                g.myriad_copy(0, m, 1);
            }
            "lppa_tokens_become_copy" => {
                let token = put(&mut g, 0, TOKEN);
                g.lppa_tokens_become_copy(0, m);
                became.push(token);
            }
            "EnterAsCopy" => {
                g.decision = Some(Decision::EnterAsCopy { card: other });
                g.decide(0, Action::Pick(m));
                became.push(other);
            }
            // ---- tokens
            "OffspringCopy" => run(&mut g, &own, Effect::OffspringCopy),
            "InsectOrCopyWithSixLands" => run(&mut g, &own, Effect::InsectOrCopyWithSixLands { def: TOKEN }),
            "TokenCopyOfSourceArtifactIfNontoken" => {
                run(&mut g, &own, Effect::TokenCopyOfSourceArtifactIfNontoken)
            }
            "UpkeepTokenCopyOfSource" => {
                let kind = StackKind::UpkeepTokenCopy {
                    zcc: at_m.1,
                    def: g.w4cmut_def(m),
                };
                let item = StackItem { kind, ..own };
                run(&mut g, &item, Effect::UpkeepTokenCopyOfSource);
                assert!(whole(&g, ObjId(seen as u32)));
                // It left before the trigger resolved: as it last was.
                g.move_to(m, Zone::Exile);
                run(&mut g, &item, Effect::UpkeepTokenCopyOfSource);
                assert_eq!(g.objects.len(), seen + 2);
            }
            "PhalanxCopies" => {
                let Chosen::Object(_, z) = at_other else {
                    unreachable!()
                };
                g.obj_mut(m).paired_with = Some((other, z));
                g.obj_mut(other).paired_with = Some(at_m);
                run(&mut g, &own, Effect::PhalanxCopies);
            }
            "SquadCopies" => run(&mut g, &own, Effect::LaneW3cF(W3cFEffect::SquadCopies)),
            "CopyAttackingModified" => {
                g.obj_mut(m).counters = 1;
                g.combat = Some(Combat {
                    attackers: vec![m],
                    ..Combat::default()
                });
                run(&mut g, &slot, Effect::LaneW3cF(W3cFEffect::CopyAttackingModified));
            }
            "CopyTokenTwiceIfSubtype" => {
                let e = Effect::CopyTokenTwiceIfSubtype {
                    slot: 0,
                    sub: "Beast",
                };
                run(&mut g, &slot, e);
                assert_eq!(g.objects.len(), seen + 2);
            }
            "CopyHasteDiesDrawSacrifice" => {
                let e = Effect::CopyHasteDiesDrawSacrifice { slot: 0, trigger: 0 };
                run(&mut g, &slot, e);
            }
            "CopyTokenX" => run(&mut g, &slot, Effect::CopyTokenX(0)),
            "CopyEachTokenYouControl"
            | "CopyEachCreatureTokenYouControl"
            | "CopyTokensEnteredThisTurnIfBlessing" => {
                g.city_blessing[0] = true;
                g.token_copy_of(0, m);
                seen = g.objects.len();
                let e = match name {
                    "CopyEachTokenYouControl" => Effect::CopyEachTokenYouControl,
                    "CopyEachCreatureTokenYouControl" => Effect::CopyEachCreatureTokenYouControl,
                    _ => Effect::CopyTokensEnteredThisTurnIfBlessing,
                };
                run(&mut g, &own, e);
            }
            "CopyToken" => {
                let e = Effect::CopyToken {
                    slot: Some(0),
                    haste_and_sacrifice: false,
                    extra_subtype: None,
                };
                run(&mut g, &slot, e);
            }
            "CopyAttachedNonlegendaryHaste" | "CopyAttachedThenEightSameNameWins" => {
                g.obj_mut(other).attached_to = Some(at_m);
                let e = match name {
                    "CopyAttachedNonlegendaryHaste" => Effect::CopyAttachedNonlegendaryHaste,
                    _ => Effect::CopyAttachedThenEightSameNameWins,
                };
                run(&mut g, &on_extra, e);
            }
            "TargetPlayerCreatesTokenCopyOf" => {
                let item = StackItem {
                    targets: vec![slot.targets[0], Chosen::Player(1)],
                    ..slot
                };
                run(
                    &mut g,
                    &item,
                    Effect::TargetPlayerCreatesTokenCopyOf { player: 1, slot: 0 },
                );
            }
            "DestroyThenTwoHalfCopies" => {
                run(&mut g, &slot, Effect::DestroyThenTwoHalfCopies(0));
                assert_eq!(g.objects.len(), seen + 2);
            }
            "DelinaRoll" => run(&mut g, &slot, Effect::DelinaRoll(0)),
            "TokenCopyOfSlot" => {
                let e = Effect::TokenCopyOfSlot {
                    slot: 0,
                    subtype: None,
                    nonlegendary: false,
                };
                run(&mut g, &slot, e);
            }
            "TokenCopyOfSlotNonlegendaryIfSubtype" => {
                let e = Effect::TokenCopyOfSlotNonlegendaryIfSubtype {
                    slot: 0,
                    subtype: "Beast",
                };
                run(&mut g, &slot, e);
            }
            "TokenCopyOfSlotOnceEachTurn" => run(&mut g, &slot, Effect::TokenCopyOfSlotOnceEachTurn(0)),
            "AttackingOneOneCopy" => run(
                &mut g,
                &slot,
                Effect::Subsystem(SubsystemEffect::AttackingOneOneCopy(0)),
            ),
            "YennaCopy" => run(&mut g, &slot, Effect::GrowPd(GrowPdEffect::YennaCopy(0))),
            "FirionCopy" => run(&mut g, &on_extra, Effect::LaneLpF(LpFEffect::FirionCopy)),
            "TokenCopyOfEachYourArtifactCreature" => {
                g.obj_mut(m).also_artifact = true;
                run(
                    &mut g,
                    &slot,
                    Effect::LaneLpGu(LpGuEffect::TokenCopyOfEachYourArtifactCreature),
                );
            }
            "GrowTargetPlayerCopiesSource" => {
                let item = StackItem {
                    targets: vec![Chosen::Player(1)],
                    ..own
                };
                run(
                    &mut g,
                    &item,
                    Effect::LaneLpPb(LpPbEffect::GrowTargetPlayerCopiesSource(0)),
                );
            }
            "TokenCopyOfExtraRobot" => run(
                &mut g,
                &on_extra,
                Effect::LaneLpPb(LpPbEffect::TokenCopyOfExtraRobot),
            ),
            "RatadrabikCopy" => {
                g.move_to(m, Zone::Graveyard);
                assert_eq!(g.def_of(m).name, "Host");
                run(&mut g, &on_extra, Effect::LaneLpPd(LpPdEffect::RatadrabikCopy));
            }
            "ArtifactCopyExileOthers" => run(
                &mut g,
                &slot,
                Effect::LaneS16(S16Effect::ArtifactCopyExileOthers(0)),
            ),
            "Tokens" => run(&mut g, &slot, W3cTokens::of(W3cObjs::Slot(0)).effect()),
            "Tempted" => {
                g.tempt_who = vec![1];
                run(&mut g, &slot, Effect::LaneW3cC(W3cCEffect::Tempted(0)));
                assert_eq!(g.objects.len(), seen + 2);
            }
            // ---- becoming a copy
            "BecomeCopyOfSlotUntilEot"
            | "OthersBecomeCopyOfTarget"
            | "SourceBecomesCopyOfSlot"
            | "YourNonlandPermanentsBecomeCopyOf"
            | "BecomeCopyOfSlotUntilEotKeepName"
            | "BecomeCopyOfSlotUntilEotArtifact"
            | "BecomeCopyOfSlotWithFlying"
            | "Become" => {
                let e = match name {
                    "BecomeCopyOfSlotUntilEot" => Effect::BecomeCopyOfSlotUntilEot(0),
                    "OthersBecomeCopyOfTarget" => Effect::OthersBecomeCopyOfTarget(0),
                    "SourceBecomesCopyOfSlot" => Effect::SourceBecomesCopyOfSlot {
                        slot: 0,
                        keep_own: false,
                    },
                    "YourNonlandPermanentsBecomeCopyOf" => Effect::YourNonlandPermanentsBecomeCopyOf(0),
                    "BecomeCopyOfSlotUntilEotKeepName" => {
                        Effect::LaneLpPa(LpPaEffect::BecomeCopyOfSlotUntilEotKeepName(0))
                    }
                    "BecomeCopyOfSlotUntilEotArtifact" => {
                        Effect::LaneLpU(LpUEffect::BecomeCopyOfSlotUntilEotArtifact(0))
                    }
                    "BecomeCopyOfSlotWithFlying" => Effect::LaneT8(T8Effect::BecomeCopyOfSlotWithFlying(0)),
                    _ => become_slot(None, W3cUntil::EndOfTurn),
                };
                run(&mut g, &slot, e);
                became.push(other);
            }
            "SlotBecomesCopyEot" => {
                let item = StackItem {
                    targets: vec![at_other, slot.targets[0]],
                    ..slot
                };
                let e = LpPbEffect::SlotBecomesCopyEot {
                    to: 0,
                    of: 1,
                    artifact: false,
                    nonlegendary: false,
                };
                run(&mut g, &item, Effect::LaneLpPb(e));
                became.push(other);
            }
            _ => panic!("{way} copies a permanent: give it a case here"),
        }
        let made = (seen..g.objects.len()).map(|n| ObjId(n as u32));
        let made: Vec<ObjId> = made.filter(|&x| g.obj(x).zone == Zone::Battlefield).collect();
        became.extend(made);
        (g, became)
    }

    /// The source becomes a copy of the permanent in slot 0.
    fn become_slot(rider: Option<W3cRider>, until: W3cUntil) -> Effect {
        Effect::LaneW3cC(W3cCEffect::Become {
            who: W3cObjs::Source,
            of: W3cObjs::Slot(0),
            rider,
            until,
        })
    }

    #[test]
    fn every_way_to_copy_copies_all_of_a_merged_permanent() {
        for &(way, copies) in WAYS {
            if !matches!(copies, Permanent) {
                continue;
            }
            let (g, made) = exercise(way);
            assert!(made.iter().any(|&x| whole(&g, x)), "{way}: {made:?}");
            for x in made {
                let part = ["Host", "Mut"].contains(&g.def_of(x).name.as_str());
                assert!(whole(&g, x) || !part, "{way}: {x:?} is only a part of it");
                assert!(g.obj(x).def < g.defs.len(), "{way}: a number no card has");
            }
        }
    }

    // ---- Copy exceptions and durations (game/w3c_c.rs) -------------------------------------------

    fn bird(d: &mut CardDef) {
        d.keywords = d.keywords.with(Keywords::VIGILANCE);
        d.subtypes.push("Bird".to_string());
        (d.power, d.toughness) = (1, 1);
    }

    #[test]
    fn a_copy_with_exceptions_of_a_merged_permanent_and_mutating_onto_one() {
        let mut g = game();
        let m = merged(&mut g);
        let slot = StackItem {
            targets: vec![chosen(&g, m)],
            ..Game::casting(m, 0)
        };
        let n = g.objects.len();
        let tokens = W3cTokens {
            rider: Some(W3cRider(bird)),
            ..W3cTokens::of(W3cObjs::Slot(0))
        };
        g.run_effect(&slot, &[true], tokens.effect());
        let t = ObjId(n as u32);
        assert!(whole(&g, t) && g.has_subtype(t, "Bird") && g.power(t) == 1);
        assert!(whole(&g, m) && !g.has_subtype(m, "Bird") && g.power(m) == 4);
        // Another card underneath: the exceptions are still there. On top: only the abilities.
        let spell = g.add_card(0, MUT, Zone::Stack);
        merge(&mut g, t, spell, false);
        assert_eq!((g.power(t), g.def_of(t).triggers.len()), (1, 3));
        assert!(g.has_subtype(t, "Bird") && g.keywords(t).has(Keywords::VIGILANCE));
        let spell = g.add_card(0, MUT, Zone::Stack);
        merge(&mut g, t, spell, true);
        assert_eq!((g.power(t), g.def_of(t).triggers.len()), (4, 4));
        assert!(!g.has_subtype(t, "Bird") && g.keywords(t).has(Keywords::VIGILANCE));
    }

    #[test]
    fn a_card_that_merged_with_a_temporary_copy_stays_when_the_copy_ends() {
        for until in [W3cUntil::EndOfTurn, W3cUntil::YourNextTurn] {
            for on_top in [false, true] {
                let mut g = game();
                let host = put(&mut g, 0, HOST);
                let other = put(&mut g, 0, OTHER);
                let slot = StackItem {
                    targets: vec![chosen(&g, other)],
                    ..Game::casting(host, 0)
                };
                g.run_effect(&slot, &[true], become_slot(None, until));
                assert_eq!(g.def_of(host).name, "Other");
                let spell = g.add_card(0, MUT, Zone::Stack);
                merge(&mut g, host, spell, on_top);
                let name = if on_top { "Mut" } else { "Other" };
                assert_eq!(g.def_of(host).name, name);
                assert!(!g.keywords(host).has(Keywords::DEATHTOUCH));
                g.w3cc_cleanup();
                g.w3cc_turn_began(0);
                let name = if on_top { "Mut" } else { "Host" };
                assert_eq!(g.def_of(host).name, name);
                let k = g.keywords(host);
                assert!(k.has(Keywords::DEATHTOUCH) && k.has(Keywords::FLYING));
                assert_eq!(g.obj(host).printed_def, None);
                g.move_to(host, Zone::Exile);
                assert_eq!(
                    (g.def_of(host).name.as_str(), g.def_of(spell).name.as_str()),
                    ("Host", "Mut")
                );
                assert_eq!(g.obj(spell).zone, Zone::Exile);
            }
        }
    }

    #[test]
    fn a_merged_permanent_is_itself_again_after_copies_of_both_kinds() {
        let mut g = game();
        let m = merged(&mut g);
        let other = put(&mut g, 0, OTHER);
        let slot = StackItem {
            targets: vec![chosen(&g, other)],
            ..Game::casting(m, 0)
        };
        g.run_effect(&slot, &[true], Effect::BecomeCopyOfSlotUntilEot(0));
        g.run_effect(
            &slot,
            &[true],
            become_slot(Some(W3cRider(bird)), W3cUntil::YourNextTurn),
        );
        assert_eq!((g.def_of(m).name.as_str(), g.power(m)), ("Other", 1));
        g.w3cc_cleanup();
        assert_eq!((g.def_of(m).name.as_str(), g.power(m)), ("Other", 1));
        g.w3cc_turn_began(0);
        assert!(whole(&g, m));
        assert_eq!((g.obj(m).printed_def, g.obj(m).w3cc.form), (None, 0));
    }

    // ---- Which card an id is ---------------------------------------------------------------------

    #[test]
    fn abilities_already_made_stay_their_own_when_the_identity_moves() {
        let mut g = game();
        g.commander_choice = true; // it stays where it went until its owner chooses
        let host = put(&mut g, 0, HOST);
        // A trigger of `Host`'s on the stack, and one it delayed.
        g.push_item(StackItem {
            kind: StackKind::Trigger(0),
            ..Game::casting(host, 0)
        });
        g.delayed_next_upkeep.push((host, 0, 0, 3));
        g.delayed_this_turn.push((When::YouGainLife, host, 0, 0, 3));
        let commander = g.add_card(0, MUT, Zone::Stack);
        g.commanders[0] = Some(commander);
        merge(&mut g, host, commander, true);
        assert_eq!(g.commanders[0], Some(host), "the permanent is the commander");
        g.move_to(host, Zone::Graveyard);
        assert_eq!(
            (g.def_of(host).name.as_str(), g.def_of(commander).name.as_str()),
            ("Mut", "Host")
        );
        let hosts = &g.defs[HOST].triggers[0].ability;
        assert_eq!(g.ability_of(&g.items[0]), hosts);
        for n in [g.delayed_next_upkeep[0].1, g.delayed_this_turn[0].2] {
            let item = StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(host, 0)
            };
            assert_eq!(g.ability_of(&item), hosts);
        }
    }

    #[test]
    fn the_id_of_a_permanent_stays_with_the_card_that_does_not_go_to_the_command_zone() {
        for choice in [true, false] {
            for host_def in [HOST, OTHER] {
                let mut g = game();
                g.commander_choice = choice;
                let host = put(&mut g, 0, host_def);
                let commander = g.add_card(0, MUT, Zone::Stack);
                g.commanders[0] = Some(commander);
                merge(&mut g, host, commander, true);
                g.commander_damage_from.push((host, 1, 4));
                g.delayed_next_upkeep.push((host, 0, 0, 3));
                let ability = g.def_of(host).triggers[0].ability.clone();
                g.move_to(host, Zone::Exile);
                let zcc = g.obj(host).zcc;
                if choice {
                    assert_eq!(g.obj(commander).zone, Zone::Exile);
                    g.move_to(host, Zone::Command);
                }
                assert_eq!((g.obj(host).zone, g.obj(host).zcc), (Zone::Exile, zcc));
                assert_eq!(g.obj(commander).zone, Zone::Command);
                assert_eq!(g.commanders[0], Some(commander));
                assert_eq!(g.commander_damage_from, vec![(commander, 1, 4)]);
                assert_eq!((g.obj(host).def, g.obj(commander).def), (host_def, MUT));
                let item = StackItem {
                    kind: StackKind::Trigger(g.delayed_next_upkeep[0].1),
                    ..Game::casting(host, 0)
                };
                assert_eq!(g.ability_of(&item), &ability);
            }
        }
    }

    #[test]
    fn an_emblem_of_a_permanent_that_became_another_card_keeps_its_ability() {
        let mut g = game();
        g.commander_choice = true; // it stays where it went until its owner chooses
        while g.step != Step::Main1 {
            g.apply(Action::PassPriority).unwrap();
        }
        let host = put(&mut g, 0, HOST);
        // Everything that names `Host`'s trigger by its number.
        let hosts = Ability::new(vec![], vec![Effect::OffspringCopy]);
        let kind = EmblemKind::Triggered {
            when: When::YouCast,
            trigger: 0,
        };
        g.emblems.push((0, kind, host));
        g.damage_shields.push((0, host, host, 0, 3));
        g.t8.rad[1] = (1, Some((host, 0)));
        g.until_eot.push(Modifier {
            obj: host,
            zcc: 0,
            power: 0,
            toughness: 0,
            keywords: Keywords::NONE,
            dies: Some((host, 0, 0)),
        });
        let commander = g.add_card(0, MUT, Zone::Stack);
        g.commanders[0] = Some(commander);
        merge(&mut g, host, commander, true);
        g.move_to(host, Zone::Exile);
        assert_eq!(g.def_of(host).name, "Mut");
        let dies = g.until_eot.on(host).next().and_then(|m| m.dies).map(|d| d.1);
        let rad = g.t8.rad[1].1.map(|r| r.1);
        for n in [Some(g.damage_shields[0].3), dies, rad] {
            assert_eq!(g.w4cmut_kept(n.expect("still there")), &hosts);
        }
        // Casting a spell reads the conditions of the triggers it causes.
        let spell = g.add_card(0, HOST, Zone::Hand);
        g.apply(Action::Cast(spell)).unwrap();
        let made: Vec<&StackItem> = g
            .items
            .iter()
            .chain(&g.triggered)
            .filter(|i| i.source == host)
            .collect();
        assert_eq!(made.len(), 1);
        assert_eq!(g.ability_of(made[0]), &hosts);
    }

    #[test]
    fn a_kept_modal_trigger_asks_for_its_mode() {
        let mut g = game();
        let m = merged(&mut g);
        let mode = Ability::new(vec![], vec![Effect::OffspringCopy]);
        g.w4cmut.kept.push(Ability {
            modes: vec![mode.clone(), mode],
            ..Ability::default()
        });
        let item = StackItem {
            kind: StackKind::Trigger(W4C_MUTATE_KEPT.start),
            ..Game::casting(m, 0)
        };
        g.mode_pending = Some((item, 0));
        g.decision = Some(Decision::ChooseMode);
        g.pending = Pending::Decide(0);
        assert_eq!(g.legal_actions(), vec![Action::Mode(0), Action::Mode(1)]);
    }

    /// Triggers that game/lp_p.rs (from `1 << 24`) and game/w3c_f.rs (from `1 << 25`) number themselves.
    #[test]
    fn trigger_numbers_of_other_lanes_are_left_alone() {
        let mut g = game();
        let m = merged(&mut g);
        let mine = Ability::new(vec![], vec![Effect::PhalanxCopies]);
        let theirs = Ability::new(vec![], vec![Effect::OffspringCopy]);
        g.w4cmut.kept.push(mine.clone());
        let trigger = |g: &Game, n| StackItem {
            kind: StackKind::Trigger(n),
            source_zcc: Some(g.obj(m).zcc),
            ..Game::casting(m, 0)
        };
        assert_eq!(g.ability_of(&trigger(&g, 1 << 20)), &mine);
        let others: [usize; 4] = [1 << 24, (1 << 24) + 1, (1 << 25) - 1, 1 << 25];
        for n in others {
            assert!(!W4C_MUTATE_KEPT.contains(&n));
            // Without its snapshot it does nothing; with it, it's that ability.
            assert_eq!(g.ability_of(&trigger(&g, n)), &Ability::default());
            let zcc = g.obj(m).zcc;
            g.trigger_snapshots.push((m, zcc, n, theirs.clone()));
            assert_eq!(g.ability_of(&trigger(&g, n)), &theirs);
        }
    }

    #[test]
    fn an_old_exile_link_does_not_find_another_card() {
        let mut g = game();
        g.commander_choice = true; // it stays where it went until its owner chooses
        let (host, source) = (put(&mut g, 0, HOST), put(&mut g, 0, OTHER));
        let commander = g.add_card(0, MUT, Zone::Stack);
        g.commanders[0] = Some(commander);
        // It was exiled with `source`, and cast from there.
        g.links.push((source, 0, commander));
        g.obj_mut(source).linked_card = Some(commander);
        merge(&mut g, host, commander, false);
        assert_eq!(g.obj(source).linked_card, None);
        g.move_to(host, Zone::Exile);
        assert_eq!(g.obj(commander).zone, Zone::Exile);
        g.move_to(source, Zone::Graveyard);
        assert_eq!(g.obj(commander).zone, Zone::Exile, "Host wasn't exiled with it");
    }
}
