//! Push 3, core lane C: copy effects (CR 707).
//!
//! One piece does every copy: an object's copiable values are its card definition (`Object::def`)
//! or, when a copy exception applies ("except it's a 4/4 black Zombie", "except it has this
//! ability"), a changed definition of its own, kept in [`W3cCState::forms`] and named by
//! [`W3cObj::form`]. `Game::def_of` reads the form, so an exception is part of the copy's copiable
//! values everywhere (CR 707.9b): a copy of the copy has it too, and counters, pumps and other
//! effects are never copied (CR 707.2). `Object::def` stays the copied card, for callers that only
//! know printed cards.
//!
//! - [`W3cCEffect::Tokens`]: token copies with a rider, tapped, attacking, hasty, for a while.
//! - [`W3cCEffect::Become`]: permanents become a copy: for good, until end of turn, until your next
//!   turn, or while the copied permanent stays tapped. The latest copy effect wins, and when it ends
//!   the one before it shows again (CR 613.7).
//! - [`W3cEnter`]: "you may have this enter as a copy of ... except ...".

use super::*;
use crate::effect::{
    W3cAttack, W3cCEffect, W3cCast, W3cCount, W3cEach, W3cEnterExtra, W3cHaste, W3cIf, W3cKind, W3cObjs,
    W3cOnly, W3cRider, W3cSpell, W3cThen, W3cTimes, W3cTokens, W3cUntil, W3cWhen, W3cWho,
};

/// This lane's part of an [`Object`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W3cObj {
    /// Its copiable values: 0 is its card's, else entry `form - 1` of [`W3cCState::forms`].
    pub form: u32,
    /// It's a copy made by this lane's `Become` or [`W3cEnter`] (its leave triggers are kept).
    pub mine: bool,
    /// The copiable values it had as it last left the battlefield, if they weren't its card's (last
    /// known information, CR 608.2h): its zone-change count there, its definition and form.
    pub last: Option<(u32, usize, u32)>,
}

/// What a permanent or card did, for `When::W3cC`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Happened {
    Entered,
    Died,
    Discarded,
    HitAPlayer,
}

/// The copy flags other lanes keep on an [`Object`]: they belong to the copy effect it had, so a
/// new copy effect replaces them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Flags {
    not_legendary: bool,
    copy_base_pt: Option<(i32, i32)>,
    eternalized: bool,
    copy_changeling: bool,
    copy_enchantment_only: bool,
    also_artifact: bool,
    lost_soulbond: bool,
    copy_exceptions: bool,
    sacrifice_when_targeted: Option<u32>,
    upkeep_copy_token: Option<u32>,
}

impl Flags {
    fn of(o: &Object) -> Flags {
        Flags {
            not_legendary: o.not_legendary,
            copy_base_pt: o.copy_base_pt,
            eternalized: o.eternalized,
            copy_changeling: o.copy_changeling,
            copy_enchantment_only: o.copy_enchantment_only,
            also_artifact: o.also_artifact,
            lost_soulbond: o.lost_soulbond,
            copy_exceptions: o.copy_exceptions,
            sacrifice_when_targeted: o.sacrifice_when_targeted,
            upkeep_copy_token: o.upkeep_copy_token,
        }
    }

    fn put(self, o: &mut Object) {
        o.not_legendary = self.not_legendary;
        o.copy_base_pt = self.copy_base_pt;
        o.eternalized = self.eternalized;
        o.copy_changeling = self.copy_changeling;
        o.copy_enchantment_only = self.copy_enchantment_only;
        o.also_artifact = self.also_artifact;
        o.lost_soulbond = self.lost_soulbond;
        o.copy_exceptions = self.copy_exceptions;
        o.sacrifice_when_targeted = self.sacrifice_when_targeted;
        o.upkeep_copy_token = self.upkeep_copy_token;
    }
}

/// When a [`Layer`] ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ends {
    /// It doesn't, or it's another lane's copy effect (which ends in `finish_cleanup`).
    Legacy,
    EndOfTurn,
    /// As this player's next turn begins.
    NextTurn(PlayerId),
    /// As this permanent (with this zone-change count) stops being tapped.
    Untapped(ObjId, u32),
    /// As the copy itself is turned face down (game/w4c_copy6.rs).
    TurnedFaceDown,
}

/// A copy effect on a permanent, oldest first.
#[derive(Clone, Debug)]
struct Layer {
    id: ObjId,
    zcc: u32,
    def: usize,
    form: u32,
    flags: Flags,
    ends: Ends,
}

/// What a permanent was before the first of its `Layer`s.
#[derive(Clone, Debug)]
struct Base {
    id: ObjId,
    zcc: u32,
    def: usize,
    printed: Option<usize>,
    form: u32,
    mine: bool,
    flags: Flags,
}

#[derive(Clone, Debug, Default)]
pub struct W3cCState {
    /// Some copy of this lane's has been made: until then every hook below does nothing.
    pub on: bool,
    /// Copiable values that no card has: see [`W3cObj::form`].
    pub forms: Vec<Arc<CardDef>>,
    layers: Vec<Layer>,
    bases: Vec<Base>,
    /// `become_copy` is being called from here, not by another lane.
    applying: bool,
    /// Permanents that entered without being cast and may be a copy ([`W3cEnter`]).
    pub entering: Vec<(ObjId, u32)>,
    /// What another lane's effect is about to make copies of (see `w3cc_copying`).
    copying: Option<(ObjId, usize)>,
    /// The leave triggers `w3cc_left` set apart.
    kept: Vec<StackItem>,
    /// "The exiled card", "those cards": what this resolution's last [`W3cCEffect::Exile`] exiled.
    pub found: Vec<ObjId>,
    /// Who controlled the last of them.
    found_from: Option<PlayerId>,
    /// Some card in the game uses this lane's pieces: until then its hooks do nothing.
    pub(super) watch: bool,
    /// Permanents that don't untap in their controller's untap step while a permanent stays under a
    /// player's control: (that permanent, its zone-change count, the player, the held one, its
    /// zone-change count).
    holds: Vec<(ObjId, u32, PlayerId, ObjId, u32)>,
    /// Forms with abilities the object gained: (the form, the one without them, which is what its
    /// copies are).
    gained: Vec<(u32, u32)>,
    /// The spells cast this turn, and the zone the one being cast comes from.
    casts: Vec<Cast>,
    cast_from: Option<Zone>,
    /// A resolving copy of a permanent spell about to enter: its kicker and X.
    choices: Option<(ObjId, bool, u8)>,
    /// The objects that are this lane's copies of permanent spells, on the stack.
    spell_copies: Vec<ObjId>,
    /// What a permanent about to become a copy "until it's turned face down" as it enters is under that
    /// copy: its definition, `printed_def`, form and flags.
    under: Option<(usize, Option<usize>, u32, Flags)>,
}

/// A spell cast this turn, as [`W3cCast`] sees it.
#[derive(Clone, Debug)]
struct Cast {
    p: PlayerId,
    card: ObjId,
    zcc: u32,
    from: Option<Zone>,
    /// Its caster owns it ("from your graveyard").
    own: bool,
    instant_or_sorcery: bool,
    creature: bool,
    legendary: bool,
    historic: bool,
    targets_artifact_or_land: bool,
    subtypes: Vec<String>,
    changeling: bool,
    has_x: bool,
    flying: bool,
    /// The one permanent it targets.
    only_target: Option<ObjId>,
    copy: bool,
    mana_value: u32,
}

/// An object's copiable values: its definition, and the changed one if it has any exception.
type Copiable = (usize, Option<CardDef>);

impl Game {
    /// `def_of` for an object with a form (`W3cObj::form`).
    #[cold]
    pub(super) fn w3cc_def(&self, id: ObjId) -> &CardDef {
        let o = self.obj(id);
        let d = self.w3cc_form_def(o.w3cc.form);
        match &d.back {
            Some(back) if o.transformed => back,
            _ => d,
        }
    }

    fn w3cc_form_def(&self, form: u32) -> &CardDef {
        &self.w3cc.forms[form as usize - 1]
    }

    /// `form` without what its object gained: what a copy of it is.
    fn w3cc_ungained(&self, form: u32) -> u32 {
        let without = self.w3cc.gained.iter().find(|g| g.0 == form);
        without.map_or(form, |g| g.1)
    }

    /// The number of the form with these values, new if there's none.
    pub(super) fn w3cc_intern(&mut self, d: CardDef) -> u32 {
        self.w3cc.on = true;
        let same = |(n, f): (usize, &Arc<CardDef>)| {
            let form = n as u32 + 1;
            (**f == d && self.w3cc_ungained(form) == form).then_some(form)
        };
        if let Some(form) = self.w3cc.forms.iter().enumerate().find_map(same) {
            return form;
        }
        self.w3cc.forms.push(Arc::new(d));
        self.w3cc.forms.len() as u32
    }

    /// The copiable values of `id` (CR 707.2) as it is now, or with `lki` as it last was on the
    /// battlefield. Exceptions other lanes keep as flags are folded in.
    fn w3cc_copiable(&self, id: ObjId, lki: bool) -> Copiable {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield && !(o.zone == Zone::Gone && o.copy_token) {
            // A card anywhere else is its card, except as the permanent it last was.
            if let (true, Some((zcc, def, form))) = (lki, o.w3cc.last) {
                if o.zcc <= zcc + 2 {
                    let form = self.w3cc_ungained(form);
                    return (def, (form > 0).then(|| self.w3cc_form_def(form).clone()));
                }
            }
            return (o.def, None);
        }
        if o.face_down {
            return (o.def, Some(self.def_of(id).clone())); // CR 708.2: a 2/2 with no name
        }
        let mut d = match self.w3cc_ungained(o.w3cc.form) {
            0 => None,
            n => Some(self.w3cc_form_def(n).clone()),
        };
        let mut edit = |f: &mut dyn FnMut(&mut CardDef)| {
            let mut c = d.take().unwrap_or_else(|| self.defs[o.def].clone());
            f(&mut c);
            d = Some(c);
        };
        if let Some(own) = self.copy_printed(id) {
            // Its own card's exceptions as it entered as a copy.
            edit(&mut |c| {
                if own.copy_keeps_name || own.lp_pb.copy_keeps_name_only {
                    c.name.clone_from(&own.name);
                }
                c.types.legendary |= own.copy_keeps_name;
                c.types.artifact |= own.copy_artifact;
                c.types.enchantment |= own.gr_pc.copy_artifact_also_enchantment;
                c.changeling |= own.copy_adds_changeling;
                c.keywords = c.keywords.with(own.zones.copy_adds_keywords);
                w3c_also(c, own.zones.copy_adds_subtypes);
                if own.copy_keeps_abilities || own.copy_keeps_name {
                    for a in own.activated.iter().filter(|a| a.copy_only) {
                        c.activated.push(Activated {
                            copy_only: false,
                            ..a.clone()
                        });
                    }
                }
            });
        }
        if o.not_legendary {
            edit(&mut |c| c.types.legendary = false);
        }
        if o.also_artifact {
            edit(&mut |c| c.types.artifact = true);
        }
        if o.copy_changeling {
            edit(&mut |c| c.changeling = true);
        }
        if o.copy_enchantment_only {
            edit(&mut |c| {
                c.types = Types {
                    enchantment: true,
                    legendary: c.types.legendary,
                    snow: c.types.snow,
                    ..Types::default()
                }
            });
        }
        if let (true, Some((cost, p, t, colors))) = (o.prototyped, self.def_of(id).mana_ext.prototype) {
            edit(&mut |c| {
                (c.cost, c.colors) = (cost, colors); // CR 702.160c
                w3c_set_pt(c, p, t);
            });
        }
        if let Some((p, t)) = o.copy_base_pt {
            edit(&mut |c| w3c_set_pt(c, p, t));
        }
        if o.eternalized {
            edit(&mut |c| {
                (c.cost, c.colors) = (ManaCost::default(), [false, false, true, false, false]);
                w3c_also(c, &["Zombie"]);
            });
        }
        (o.def, d)
    }

    /// The definition and form of a copy of `of` with these exceptions. A permanent that becomes a
    /// copy takes only the face that's up (`one_face`); a token has both (CR 707.8a).
    pub(super) fn w3cc_copy_of(
        &mut self,
        of: ObjId,
        lki: bool,
        one_face: bool,
        rider: Option<W3cRider>,
        pt: Option<(i32, i32)>,
    ) -> (usize, u32) {
        let (def, mut d) = self.w3cc_copiable(of, lki);
        if one_face {
            let c = d.as_ref().unwrap_or(&self.defs[def]);
            if let Some(back) = &c.back {
                let up = if self.obj(of).transformed && self.obj(of).zone == Zone::Battlefield {
                    (**back).clone()
                } else {
                    CardDef {
                        back: None,
                        ..c.clone()
                    }
                };
                d = Some(up);
            }
        }
        if rider.is_some() || pt.is_some() {
            let mut c = d.take().unwrap_or_else(|| self.defs[def].clone());
            for f in std::iter::once(&mut c) {
                if let Some(r) = rider {
                    (r.0)(f);
                    if let Some(b) = f.back.as_deref_mut() {
                        (r.0)(b);
                    }
                }
                if let Some((p, t)) = pt {
                    w3c_set_pt(f, p, t);
                }
            }
            d = Some(c);
        }
        match d {
            Some(d) if d != self.defs[def] => (def, self.w3cc_intern(d)),
            _ => (def, 0),
        }
    }

    /// `to`, just made a copy of `from`'s card by another lane's effect, has `from`'s exceptions
    /// too (CR 707.9b).
    pub(super) fn w3cc_inherit(&mut self, from: ObjId, to: ObjId) {
        let form = self.w3cc_ungained(self.obj(from).w3cc.form);
        if form == 0 || self.obj(to).def != self.obj(from).def {
            return;
        }
        self.obj_mut(to).w3cc.form = form;
        if let Some(l) = self.w3cc.layers.iter_mut().rev().find(|l| l.id == to) {
            l.form = form;
        }
        if self.obj(to).zone == Zone::Battlefield {
            self.resync_static_source(to);
        }
    }

    /// Another lane's effect, which has no target, is about to make permanents copies of `of`.
    pub(super) fn w3cc_copying(&mut self, of: ObjId) {
        if self.w3cc.on {
            self.w3cc.copying = Some((of, self.events.len()));
        }
    }

    /// The form of what another lane's effect is making `id` a copy of card `of` from: the target or
    /// trigger's object with that card and an exception.
    fn w3cc_copied_form(&self, id: ObjId, of: usize) -> u32 {
        let named = self
            .w3cc
            .copying
            .filter(|c| c.1 == self.events.len())
            .map(|c| c.0);
        let item = self.resolving.as_ref().map(|r| &r.item);
        let targets = item
            .into_iter()
            .flat_map(|i| i.targets.iter())
            .filter_map(|t| match t {
                Chosen::Object(x, _) => Some(*x),
                Chosen::Player(_) => None,
            });
        named
            .into_iter()
            .chain(targets)
            .chain(item.and_then(|i| i.extra))
            .filter(|&x| x != id && self.obj(x).def == of && self.obj(x).zone == Zone::Battlefield)
            .map(|x| self.w3cc_ungained(self.obj(x).w3cc.form))
            .find(|&f| f > 0)
            .unwrap_or(0)
    }

    // ---------------------------------------------------------------------------- token copies

    /// Token copies of `of` for `p` (doubled like any token), and `last_created` is all of them.
    fn w3cc_token_copies(
        &mut self,
        p: PlayerId,
        of: ObjId,
        lki: bool,
        rider: Option<W3cRider>,
        pt: Option<(i32, i32)>,
    ) -> Vec<ObjId> {
        let (def, form) = self.w3cc_copy_of(of, lki, false, rider, pt);
        let o = self.obj(of);
        // CR 707.8a: a token copying a transformed permanent enters with its back face up.
        let back = o.zone == Zone::Battlefield && o.transformed && !self.defs[def].modal_back;
        let (sacrifice, upkeep) = (
            o.zone == Zone::Battlefield && o.sacrifice_when_targeted == Some(o.zcc),
            o.zone == Zone::Battlefield && o.upkeep_copy_token == Some(o.zcc),
        );
        if self.mirrormind_crown_creature(p).is_some() {
            self.mirrormind_used[p] = self.turn; // a token copy is a token creation too
        }
        let creature = match form {
            0 => self.defs[def].types.creature,
            n => self.w3cc_form_def(n).types.creature,
        };
        let times = self.token_doubling(p) * self.creature_token_tripling(p, creature);
        let mut made = Vec::new();
        for _ in 0..times {
            if self.is_over() {
                break; // a loop cap ended the game
            }
            let id = self.add_card(p, def, Zone::Hand);
            let o = self.obj_mut(id);
            o.copy_token = true;
            o.w3cc.form = form;
            o.transformed = back;
            self.move_to(id, Zone::Battlefield);
            if self.obj(id).zone == Zone::Battlefield {
                self.resync_static_source(id);
                let o = self.obj_mut(id);
                let zcc = o.zcc;
                o.sacrifice_when_targeted = sacrifice.then_some(zcc);
                o.upkeep_copy_token = upkeep.then_some(zcc);
                made.push(id);
            }
        }
        made
    }

    /// For lane copy5 (game/w4c_copy5.rs): token copies of the permanent `of` for `p` with this power and
    /// toughness.
    pub(super) fn w3cc_token_copies_sized(
        &mut self,
        p: PlayerId,
        of: ObjId,
        rider: W3cRider,
        pt: (i32, i32),
    ) -> Vec<ObjId> {
        self.w3cc_token_copies(p, of, false, Some(rider), Some(pt))
    }

    /// The objects `w` means.
    fn w3cc_objs(&self, item: &StackItem, legal: &[bool], w: W3cObjs) -> Vec<ObjId> {
        let p = item.controller;
        let slot = |n: u8| Game::slot_object(item, legal, n);
        let on = |x: &ObjId| self.obj(*x).zone == Zone::Battlefield;
        match w {
            W3cObjs::Source => vec![item.source],
            W3cObjs::Slot(n) => slot(n).into_iter().collect(),
            W3cObjs::Slots => (0..item.targets.len() as u8).filter_map(slot).collect(),
            W3cObjs::Extra => item.extra.into_iter().collect(),
            W3cObjs::Attached => match self.obj(item.source).attached_to {
                Some((x, z)) if self.obj(x).zcc == z => vec![x],
                _ => Vec::new(),
            },
            W3cObjs::Found => self.w3cc.found.clone(),
            W3cObjs::Linked => {
                let zcc = self.w3cc_source_zcc(item);
                self.links
                    .iter()
                    .filter(|&&(s, z, c)| s == item.source && z == zcc && self.obj(c).zone == Zone::Exile)
                    .map(|&(_, _, c)| c)
                    .collect()
            }
            W3cObjs::CreaturesOf(n) => self
                .players_for(item, legal, Who::TargetPlayer(n))
                .into_iter()
                .flat_map(|q| self.creatures(q).collect::<Vec<_>>())
                .collect(),
            W3cObjs::OtherCreatures { yours, nontoken } => {
                let not = slot(0).or(self.obj(item.source).attached_to.map(|a| a.0));
                self.battlefield
                    .iter()
                    .copied()
                    .filter(|&x| Some(x) != not && self.types_of(x).creature)
                    .filter(|&x| !yours || self.obj(x).controller == p)
                    .filter(|&x| !nontoken || !self.is_token(x))
                    .filter(|x| !self.phased_out_now(*x))
                    .collect()
            }
            W3cObjs::YourOtherArtifacts => {
                let not = slot(0);
                self.permanents(p)
                    .filter(|&x| Some(x) != not && self.types_of(x).artifact)
                    .collect()
            }
            W3cObjs::YourArtifacts => self
                .permanents(p)
                .filter(|&x| self.types_of(x).artifact)
                .collect(),
            W3cObjs::YourSubtypeTokens(s) => self
                .permanents(p)
                .filter(|&x| self.is_token(x) && self.has_subtype(x, s))
                .collect(),
            W3cObjs::YourTokensEnteredThisTurn {
                creature,
                chosen_type,
            } => {
                let turn = self.turn;
                let ty = self.obj(item.source).chosen_type.clone();
                self.permanents(p)
                    .filter(|&x| self.is_token(x) && self.obj(x).entered_turn == turn)
                    .filter(|&x| !creature || self.types_of(x).creature)
                    .filter(|&x| !chosen_type || ty.as_deref().is_some_and(|t| self.has_subtype(x, t)))
                    .collect()
            }
            W3cObjs::YourOtherAttackers => self
                .combat
                .as_ref()
                .map(|c| c.attackers.clone())
                .unwrap_or_default()
                .into_iter()
                .filter(|&x| x != item.source && self.obj(x).controller == p && on(&x))
                .collect(),
        }
    }

    /// The source's zone-change count as the ability triggered (`source_zcc`), or now.
    fn w3cc_source_zcc(&self, item: &StackItem) -> u32 {
        item.source_zcc.unwrap_or(self.obj(item.source).zcc)
    }

    /// The spell `of` is, as it's on the stack (`This`: as it was cast).
    fn w3cc_spell(&self, item: &StackItem, legal: &[bool], of: W3cSpell) -> Option<StackItem> {
        let card = match of {
            W3cSpell::This => {
                let cast = self.cast_snapshots.iter().rev();
                return cast.into_iter().find(|s| s.source == item.source).cloned();
            }
            W3cSpell::Extra => item.extra?,
            W3cSpell::Slot(n) => Game::slot_object(item, legal, n)?,
        };
        let on_stack = self.items.iter().rev();
        on_stack
            .into_iter()
            .find(|i| i.kind == StackKind::Spell && i.source == card)
            .cloned()
    }

    /// `card` is being cast from the zone it's in.
    pub(super) fn w3cc_cast_from(&mut self, card: ObjId) {
        self.w3cc.cast_from = Some(self.obj(card).zone);
    }

    /// `item` was cast: "whenever you cast ..." ([`W3cWhen::YouCast`]).
    pub(super) fn w3cc_spell_cast(&mut self, item: &StackItem) {
        let (card, p) = (item.source, item.controller);
        let d = self.def_of(card);
        let mut objects = item.targets.iter().map(|t| match t {
            Chosen::Object(x, _) => Some(*x),
            Chosen::Player(_) => None,
        });
        let only = objects.next().flatten();
        let cast = Cast {
            p,
            card,
            zcc: self.obj(card).zcc,
            from: self.w3cc.cast_from,
            own: self.obj(card).owner == p,
            instant_or_sorcery: self.types_of(card).instant || self.types_of(card).sorcery,
            creature: self.types_of(card).creature,
            legendary: self.types_of(card).legendary,
            historic: {
                let t = self.types_of(card);
                t.artifact || t.legendary || self.has_subtype(card, "Saga")
            },
            targets_artifact_or_land: item.targets.iter().any(|t| match t {
                Chosen::Object(x, _) => {
                    let t = self.types_of(*x);
                    self.obj(*x).zone == Zone::Battlefield && (t.artifact || t.land)
                }
                Chosen::Player(_) => false,
            }),
            subtypes: d.subtypes.clone(),
            changeling: d.changeling,
            has_x: d.cost.x > 0,
            flying: d.keywords.has(Keywords::FLYING),
            copy: self.obj(card).card_copy,
            mana_value: d.cost.mana_value() + d.cost.x as u32 * item.x as u32,
            only_target: only.filter(|_| objects.all(|x| x == only)),
        };
        self.w3cc.casts.push(cast.clone());
        let own: Vec<When> = self.def_of(card).triggers.iter().map(|t| t.when).collect();
        for (n, w) in own.into_iter().enumerate() {
            if matches!(w, When::W3cC(W3cWhen::YouCastThisWhile(c)) if self.w3cc_condition(c, p, card)) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(card, p)
                });
            }
        }
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) || self.phased_out_now(x) {
                continue;
            }
            let q = self.obj(x).controller;
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let When::W3cC(W3cWhen::YouCast(which)) = w else {
                    continue;
                };
                if (which.mana_value_is_power && self.power(x) != cast.mana_value as i32)
                    || (which.enchanted_player && self.obj(x).enchanted_player != Some(p))
                {
                    continue;
                }
                let any = which.anyone || which.enchanted_player;
                let fits = |c: &Cast| (any || c.p == q) && w3cc_cast_fits(c, which, x);
                let earlier = self.w3cc.casts.iter();
                let earlier = earlier.filter(|c| (c.card, c.zcc) != (cast.card, cast.zcc) && fits(c));
                if fits(&cast) && !(which.first && earlier.count() > 0) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        about: Some(p),
                        amount: self.obj(card).mana_spent as i32,
                        source_zcc: Some(self.obj(x).zcc),
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// The source of a copy of `spell` for `p`. A permanent spell's copy gets an object of its own,
    /// which holds its exceptions and choices until it becomes a token; any other keeps the card.
    fn w3cc_spell_copy(
        &mut self,
        p: PlayerId,
        spell: &StackItem,
        rider: Option<W3cRider>,
        gains: Option<W3cRider>,
    ) -> ObjId {
        let card = spell.source;
        if !self.types_of(card).is_permanent() || self.def_of(card).zones.cant_be_copied {
            return card;
        }
        let (def, mut form) = self.w3cc_copy_of(card, false, false, rider, None);
        if let Some(gains) = gains {
            let mut d = match form {
                0 => self.defs[def].clone(),
                n => self.w3cc_form_def(n).clone(),
            };
            (gains.0)(&mut d);
            let with = self.w3cc.forms.iter().position(|f| **f == d);
            let with = with.map(|n| n as u32 + 1);
            let known = with.filter(|&w| self.w3cc.gained.contains(&(w, form)));
            form = known.unwrap_or_else(|| {
                self.w3cc.forms.push(Arc::new(d));
                let with = self.w3cc.forms.len() as u32;
                self.w3cc.gained.push((with, form));
                with
            });
        }
        let id = self.add_card(p, def, Zone::Exile);
        self.obj_mut(id).card_copy = true;
        self.move_to(id, Zone::Stack);
        let (kicked, x) = (self.obj(card).kicked, self.obj(card).x);
        let o = self.obj_mut(id);
        o.w3cc.form = form;
        (o.kicked, o.x) = (kicked, x);
        self.w3cc.on = true;
        self.w3cc.spell_copies.push(id);
        id
    }

    /// The copy `from` of a permanent spell resolves and becomes the token `id`, about to enter.
    pub(super) fn w3cc_spell_copy_resolved(&mut self, from: ObjId, id: ObjId) {
        if !self.w3cc.spell_copies.contains(&from) {
            return;
        }
        let o = self.obj(from);
        let (form, kicked, x) = (o.w3cc.form, o.kicked, o.x);
        let o = self.obj_mut(id);
        o.w3cc.form = form;
        // CR 707.10: the choices made for the spell, once entering has reset them.
        self.w3cc.choices = Some((id, kicked, x));
    }

    /// Copies of permanent spells that have left the stack cease to exist (CR 707.10a).
    fn w3cc_sweep_spell_copies(&mut self) {
        if self.w3cc.spell_copies.is_empty() {
            return;
        }
        let live = |g: &Game, x: ObjId| {
            let on = |i: &StackItem| i.source == x;
            g.items.iter().any(on) || g.pending_copies.iter().any(on)
        };
        for id in std::mem::take(&mut self.w3cc.spell_copies) {
            if live(self, id) {
                self.w3cc.spell_copies.push(id);
            } else {
                self.move_to(id, Zone::Gone);
            }
        }
    }

    /// The one permanent or player `spell` targets.
    fn w3cc_one_target(&self, spell: &StackItem) -> Option<Chosen> {
        let &target = spell.targets.first()?;
        let there = match target {
            Chosen::Object(x, z) => self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == z,
            Chosen::Player(_) => true,
        };
        (there && spell.targets.iter().all(|&t| t == target)).then_some(target)
    }

    /// `Filter::w3cc_one_target`, for the spell `id`.
    pub(super) fn w3cc_has_one_target(&self, id: ObjId) -> bool {
        let spell = self
            .items
            .iter()
            .rfind(|i| i.kind == StackKind::Spell && i.source == id);
        spell.is_some_and(|s| self.w3cc_one_target(s).is_some())
    }

    /// [`W3cCEffect::CopyForEach`]: nothing unless the spell has one target, a permanent or player
    /// (each of its "target" words may name the same one).
    fn w3cc_copy_for_each(&mut self, spell: &StackItem, q: PlayerId, each: W3cEach) {
        let on_battlefield = |x: ObjId| self.obj(x).zone == Zone::Battlefield;
        let Some(target) = self.w3cc_one_target(spell) else {
            return;
        };
        if self.def_of(spell.source).zones.cant_be_copied {
            return;
        }
        let fresh = StackItem {
            kind: StackKind::SpellCopy,
            controller: q,
            targets: Vec::new(),
            ..spell.clone()
        };
        let filters = self.ability_of(spell).targets[..spell.targets.len()].to_vec();
        let could = |t: Target| filters.iter().all(|f| self.slot_ok(&fresh, f, t));
        let others: Vec<Chosen> = self
            .candidates(&filters[0], q)
            .into_iter()
            .filter(|&t| could(t) && filters.iter().all(|f| self.candidates(f, q).contains(&t)))
            .filter_map(|t| match t {
                Target::Player(p) => (each == W3cEach::PermanentOrPlayer).then_some(Chosen::Player(p)),
                Target::Object(x) => {
                    let mine = self.types_of(x).creature && self.obj(x).controller == q;
                    let fits = on_battlefield(x) && (each == W3cEach::PermanentOrPlayer || mine);
                    fits.then(|| Chosen::Object(x, self.obj(x).zcc))
                }
            })
            .filter(|&t| t != target)
            .collect();
        let copies = others.into_iter().map(|t| StackItem {
            targets: vec![t; spell.targets.len()],
            ..fresh.clone()
        });
        self.w4c2_put_in_order(copies.collect()); // game/w4c_c2.rs
    }

    fn w3cc_count(&self, item: &StackItem, n: W3cCount) -> u32 {
        match n {
            W3cCount::N(n) => n as u32,
            W3cCount::X => item.x as u32,
            W3cCount::DiscardedThisTurn => {
                let (turn, n) = self.discarded_turn[item.controller];
                if turn == self.turn {
                    n
                } else {
                    0
                }
            }
            W3cCount::DefendersCreatures => {
                if self.combat.is_none() {
                    return 0;
                }
                self.creatures(self.defending_player(item.source)).count() as u32
            }
        }
    }

    /// "Create a token that's a copy of ..., except ...".
    fn w3cc_tokens(&mut self, item: &StackItem, legal: &[bool], t: W3cTokens) {
        let objs = self.w3cc_objs(item, legal, t.of);
        let n = self.w3cc_count(item, t.n);
        let players = match t.who {
            W3cWho::You => vec![item.controller],
            W3cWho::These(who) => self.players_for(item, legal, who),
            W3cWho::NotFoundsController => {
                let not = self.w3cc.found_from;
                self.apnap().into_iter().filter(|&q| Some(q) != not).collect()
            }
            W3cWho::ExtrasController => {
                let live = item
                    .extra
                    .filter(|&x| self.obj(x).zone == Zone::Battlefield)
                    .map(|x| self.obj(x).controller);
                live.or(item.about).into_iter().collect()
            }
        };
        let foes = match t.attacking {
            W3cAttack::EachOtherOpponent => self.w3cc_other_opponents(item),
            _ => vec![None],
        };
        let mut made = Vec::new();
        for p in players {
            for &of in &objs {
                // "A copy of this creature", gone since: its last copiable values (CR 608.2h).
                let lki = t.lki || of == item.source || t.of == W3cObjs::Extra;
                for &foe in &foes {
                    for _ in 0..n {
                        let new = self.w3cc_token_copies(p, of, lki, t.rider, None);
                        for id in new {
                            self.w3cc_token_made(item, id, t, foe);
                            made.push(id);
                        }
                    }
                }
            }
        }
        self.last_created = made;
    }

    /// What the rest of `t` says about token `id`.
    /// The opponents the attacking source isn't attacking; none if it's attacking a planeswalker.
    fn w3cc_other_opponents(&self, item: &StackItem) -> Vec<Option<PlayerId>> {
        let at_player = |c: &Combat| c.at_planeswalker.iter().all(|a| a.0 != item.source);
        if !self.combat.as_ref().is_some_and(at_player) {
            return Vec::new();
        }
        let hit = item.about.unwrap_or_else(|| self.defending_player(item.source));
        self.opponents(item.controller)
            .filter(|&q| q != hit)
            .map(Some)
            .collect()
    }

    fn w3cc_token_made(&mut self, item: &StackItem, id: ObjId, t: W3cTokens, foe: Option<PlayerId>) {
        if t.tapped {
            self.obj_mut(id).tapped = true;
        }
        if t.counters > 0 {
            self.enter_add_counters(id, t.counters as i32);
        }
        if t.then_counters > 0 {
            self.add_counters(id, t.then_counters as i32);
        }
        match t.haste {
            W3cHaste::No => {}
            W3cHaste::Gains => {
                let o = self.obj_mut(id);
                o.granted = o.granted.with(Keywords::HASTE);
            }
            W3cHaste::UntilEndOfTurn => self.w3cc_grant_eot(id, 0, 0, Keywords::HASTE),
        }
        match t.attacking {
            W3cAttack::No => {}
            W3cAttack::Choose => self.w3cc_put_attacking(id, None),
            W3cAttack::EachOtherOpponent => self.w3cc_put_attacking(id, foe),
            W3cAttack::ThatPlayer => {
                let q = item.about.unwrap_or_else(|| self.defending_player(item.source));
                self.w3cc_put_attacking(id, Some(q));
            }
        }
        let o = self.obj_mut(id);
        match t.then {
            W3cThen::Stays => {}
            W3cThen::SacrificeAtEnd => o.sacrifice_at_end = true,
            W3cThen::ExileAtEnd => o.exile_at_end = true,
            W3cThen::SacrificeAtEndOfCombat => o.sacrifice_end_combat = true,
            W3cThen::ExileAtEndOfCombat => o.exile_end_combat = true,
        }
    }

    pub(super) fn w3cc_grant_eot(&mut self, id: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(id).zcc;
        self.until_eot.push(Modifier {
            obj: id,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }

    /// `id`, just created, is tapped and attacking `q`, or whichever opponent its controller
    /// chooses (CR 508.4). Outside its controller's combat it only enters.
    fn w3cc_put_attacking(&mut self, id: ObjId, q: Option<PlayerId>) {
        self.obj_mut(id).tapped = true;
        if self.combat.is_none() || self.obj(id).controller != self.active || !self.types_of(id).creature {
            return;
        }
        match q {
            Some(q) => self.mppa_put_attacking(id, q),
            None => {
                if let Some(c) = self.combat.as_mut() {
                    c.attackers.push(id);
                }
                if self.multi_combat_now() {
                    // Asked one token at a time, right after this effect.
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining
                            .push_front(Effect::LaneW3cC(W3cCEffect::ChooseAttacked(id)));
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------------ becoming a copy

    /// `id` becomes a copy of `of`.
    pub(super) fn w3cc_become(
        &mut self,
        id: ObjId,
        of: ObjId,
        lki: bool,
        rider: Option<W3cRider>,
        until: W3cUntil,
        p: PlayerId,
    ) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let ends = match until {
            W3cUntil::ForGood => None,
            W3cUntil::EndOfTurn => Some(Ends::EndOfTurn),
            W3cUntil::YourNextTurn => Some(Ends::NextTurn(p)),
            W3cUntil::CopiedUntaps => {
                if !self.obj(of).tapped || self.obj(of).zone != Zone::Battlefield {
                    return; // the duration ended before it began (CR 611.2b)
                }
                Some(Ends::Untapped(of, self.obj(of).zcc))
            }
        };
        let (def, form) = self.w3cc_copy_of(of, lki, true, rider, None);
        self.w3cc_apply(id, def, form, ends);
    }

    /// A copy effect starts to apply to the permanent `id`, over the ones it has; `None` lasts for
    /// good, so nothing under it can show again.
    pub(super) fn w3cc_apply(&mut self, id: ObjId, def: usize, form: u32, ends: Option<Ends>) {
        self.w3cc.on = true;
        self.w3cc_open_base(id);
        let zcc = self.obj(id).zcc;
        match ends {
            None => {
                self.w3cc.layers.retain(|l| l.id != id);
                self.copy_until_eot.retain(|e| e.0 != id);
                let printed = match self.w3cc.bases.iter().position(|b| b.id == id) {
                    Some(n) => {
                        let b = self.w3cc.bases.remove(n);
                        b.printed.unwrap_or(b.def)
                    }
                    None => self.obj(id).def, // unreachable: the base was just opened
                };
                self.w3cc_show(id, def, form, Flags::default());
                self.obj_mut(id).printed_def = Some(printed);
            }
            Some(ends) => {
                self.w3cc.layers.push(Layer {
                    id,
                    zcc,
                    def,
                    form,
                    flags: Flags::default(),
                    ends,
                });
                self.w3cc_show(id, def, form, Flags::default());
            }
        }
        self.obj_mut(id).w3cc.mine = true;
    }

    /// Remembers what `id` is before its first copy effect here, and the flags of its latest one.
    fn w3cc_open_base(&mut self, id: ObjId) {
        let o = self.obj(id);
        let (zcc, now) = (o.zcc, Flags::of(o));
        if let Some(l) = self
            .w3cc
            .layers
            .iter_mut()
            .rev()
            .find(|l| l.id == id && l.zcc == zcc)
        {
            l.flags = now;
        }
        if self.w3cc.bases.iter().any(|b| b.id == id && b.zcc == zcc) {
            return;
        }
        self.w3cc.bases.retain(|b| b.id != id);
        self.w3cc.layers.retain(|l| l.id != id);
        let o = self.obj(id);
        let base = Base {
            id,
            zcc,
            def: o.def,
            printed: o.printed_def,
            form: o.w3cc.form,
            mine: o.w3cc.mine,
            flags: now,
        };
        // Another lane's until-end-of-turn copy it already has: under it is what it was before.
        let before = self
            .copy_until_eot
            .iter()
            .find(|e| e.0 == id && e.1 == zcc)
            .map(|e| e.2);
        if let Some(before) = before {
            self.w3cc.layers.push(Layer {
                id,
                zcc,
                def: base.def,
                form: base.form,
                flags: now,
                ends: Ends::Legacy,
            });
            self.w3cc.bases.push(Base {
                def: before,
                printed: base.printed.filter(|&d| d != before),
                form: 0,
                mine: false,
                flags: Flags::default(),
                ..base
            });
        } else {
            self.w3cc.bases.push(base);
        }
    }

    /// `id` is now `def` with `form` and these flags.
    fn w3cc_show(&mut self, id: ObjId, def: usize, form: u32, flags: Flags) {
        self.w3cc.applying = true;
        self.become_copy(id, def);
        self.w3cc.applying = false;
        flags.put(self.obj_mut(id));
        self.obj_mut(id).w3cc.form = form;
        self.resync_static_source(id);
    }

    /// Another lane's copy effect is about to make `id` a copy of card `of`.
    pub(super) fn w3cc_other_copy(&mut self, id: ObjId, of: usize) {
        if !self.w3cc.on || self.w3cc.applying {
            return;
        }
        let mut form = 0;
        if self.obj(id).zone == Zone::Battlefield {
            // Its `copy_until_eot` entry, if any, may already be in: it isn't an older effect.
            let zcc = self.obj(id).zcc;
            let mut held = Vec::new();
            if !self.w3cc.bases.iter().any(|b| b.id == id && b.zcc == zcc) {
                if let Some(n) = self.copy_until_eot.iter().rposition(|e| {
                    e.0 == id && e.1 == zcc && e.2 == self.obj(id).def && self.obj(id).printed_def.is_none()
                }) {
                    held.push(self.copy_until_eot.remove(n));
                }
            }
            self.w3cc_open_base(id);
            self.copy_until_eot.extend(held);
            form = self.w3cc_copied_form(id, of);
            self.w3cc.layers.push(Layer {
                id,
                zcc,
                def: of,
                form,
                flags: Flags::default(),
                ends: Ends::Legacy,
            });
            Flags::default().put(self.obj_mut(id));
        }
        self.obj_mut(id).w3cc.form = form;
    }

    /// Ends the copy effects `done` picks: the latest one left shows, else what the permanent was.
    fn w3cc_end(&mut self, done: impl Fn(&Game, &Layer) -> bool) {
        let mut hit: Vec<ObjId> = Vec::new();
        let mut keep = Vec::new();
        for l in std::mem::take(&mut self.w3cc.layers) {
            let o = self.obj(l.id);
            if o.zcc != l.zcc || o.zone != Zone::Battlefield {
                continue;
            }
            if done(self, &l) {
                if !hit.contains(&l.id) {
                    hit.push(l.id);
                }
            } else {
                keep.push(l);
            }
        }
        self.w3cc.layers = keep;
        for id in hit {
            if let Some(l) = self.w3cc.layers.iter().rev().find(|l| l.id == id).cloned() {
                self.w3cc_show(id, l.def, l.form, l.flags);
            } else if let Some(n) = self.w3cc.bases.iter().position(|b| b.id == id) {
                let b = self.w3cc.bases.remove(n);
                self.w3cc_show(id, b.def, b.form, b.flags);
                let o = self.obj_mut(id);
                o.printed_def = b.printed;
                o.w3cc.mine = b.mine;
            }
        }
        let live = std::mem::take(&mut self.w3cc.bases);
        self.w3cc.bases = live
            .into_iter()
            .filter(|b| self.obj(b.id).zcc == b.zcc && self.obj(b.id).zone == Zone::Battlefield)
            .collect();
    }

    /// Cleanup (CR 514.2): "until end of turn" ends, another lane's included when the permanent
    /// also has a copy effect from here.
    pub(super) fn w3cc_cleanup(&mut self) {
        if !self.w3cc.on {
            return;
        }
        let bases: Vec<(ObjId, u32)> = self.w3cc.bases.iter().map(|b| (b.id, b.zcc)).collect();
        let (mine, other): (Vec<_>, Vec<_>) = std::mem::take(&mut self.copy_until_eot)
            .into_iter()
            .partition(|e| bases.contains(&(e.0, e.1)));
        self.copy_until_eot = other;
        self.w3cc_end(|_, l| {
            l.ends == Ends::EndOfTurn || (l.ends == Ends::Legacy && mine.iter().any(|e| e.0 == l.id))
        });
        self.w3cc.found.clear();
    }

    /// `active`'s turn begins: their "until your next turn" ends (and a departed player's).
    pub(super) fn w3cc_turn_began(&mut self, active: PlayerId) {
        self.w3cc.casts.clear();
        if self.w3cc.on {
            self.w3cc_end(|g, l| matches!(l.ends, Ends::NextTurn(p) if p == active || g.has_left(p)));
        }
    }

    /// Ends copies that last only while the copied permanent is tapped.
    fn w3cc_check_tapped(&mut self) {
        let over = |g: &Game, l: &Layer| match l.ends {
            Ends::Untapped(x, z) => {
                let o = g.obj(x);
                o.zcc != z || o.zone != Zone::Battlefield || !o.tapped
            }
            Ends::Legacy | Ends::EndOfTurn | Ends::NextTurn(_) => false,
            Ends::TurnedFaceDown => false,
        };
        if self.w3cc.layers.iter().any(|l| over(self, l)) {
            self.w3cc_end(over);
        }
    }

    /// `id` is leaving the battlefield (it has moved; `printed_def` is still set): remembers its
    /// copiable values, and takes out its own leave triggers if it was a copy made here. Each keeps
    /// the ability it had (CR 603.10a), so it still works now that the card is itself again.
    pub(super) fn w3cc_left(&mut self, id: ObjId) {
        if !self.w3cc.on && !self.w3cc.watch {
            return;
        }
        let o = self.obj(id);
        let (zcc, printed, was, mine) = (o.zcc, o.printed_def, o.w3cc, o.w3cc.mine);
        let last = (printed.is_some() || was.form > 0).then(|| (zcc - 1, o.def, was.form));
        let mut kept = Vec::new();
        if printed.is_some() && mine {
            for mut t in std::mem::take(&mut self.triggered) {
                let StackKind::Trigger(n) = t.kind else {
                    self.triggered.push(t);
                    continue;
                };
                let own = t.source == id && t.source_zcc.is_none();
                let ability = self.def_of(id).triggers.get(n).map(|x| x.ability.clone());
                match ability {
                    Some(a) if own && a.modes.is_empty() => {
                        t.source_zcc = Some(zcc);
                        self.trigger_snapshots.retain(|e| !(e.0 == id && e.2 == n));
                        self.trigger_snapshots.push((id, zcc, n, a));
                        kept.push(t);
                    }
                    _ => self.triggered.push(t),
                }
            }
        }
        let base = self.w3cc.bases.iter().find(|b| b.id == id).map_or(0, |b| b.form);
        self.w3cc.bases.retain(|b| b.id != id);
        self.w3cc.layers.retain(|l| l.id != id);
        let o = self.obj_mut(id);
        o.w3cc.last = last;
        if printed.is_some() {
            o.w3cc.form = base;
            o.w3cc.mine = false;
        }
        self.w3cc.kept = kept;
    }

    /// The triggers `w3cc_left` set apart go on the stack with the others.
    pub(super) fn w3cc_left_triggers(&mut self) {
        if !self.w3cc.kept.is_empty() {
            let kept = std::mem::take(&mut self.w3cc.kept);
            self.triggered.extend(kept);
        }
    }

    pub(super) fn w3cc_condition(&self, c: W3cIf, p: PlayerId, source: ObjId) -> bool {
        match c {
            W3cIf::NotAToken => !self.is_token(source),
            W3cIf::NoPlaneswalker => !self.permanents(p).any(|x| self.types_of(x).planeswalker),
            W3cIf::CastNoncreatureThisTurn => {
                let (turn, n) = self.noncreature_casts[p];
                turn == self.turn && n > 0
            }
            W3cIf::GainedLifeThisTurn => self.life_gained_this_turn[p] > 0,
            W3cIf::ControlCreature => self.creatures(p).next().is_some(),
            W3cIf::ControlCommander => {
                let own = |x: ObjId| self.is_commander(x) && self.obj(x).owner == p;
                self.permanents(p).any(own)
            }
            W3cIf::PowerAtLeast(n) => self.power(source) >= n,
            W3cIf::PermanentCardsInYourGraveyard(n) => {
                let cards = self.players[p].graveyard.iter();
                cards.filter(|&&c| self.def_of(c).types.is_permanent()).count() >= n as usize
            }
        }
    }

    pub(super) fn w3cc_note_def(&mut self, def: usize) {
        if !self.w3cc.watch {
            let d = &self.defs[def];
            let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW3cC(_)));
            self.w3cc.watch = d.gr_pc.w3c_c != crate::card::W3cCExt::default()
                || d.spell.as_ref().is_some_and(mine)
                || d.modes.iter().any(mine)
                || d.activated.iter().any(|a| mine(&a.ability))
                || d.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::W3cC(_)) || mine(&t.ability));
        }
    }

    /// `When::W3cC` triggers for `id`'s move. `last` controlled it as it left.
    /// `id`, a resolving copy of a permanent spell, has its kicker and X before anything about
    /// entering reads them.
    pub(super) fn w3cc_keep_choices(&mut self, id: ObjId) {
        if let Some((_, kicked, x)) = self.w3cc.choices.take_if(|c| c.0 == id) {
            let o = self.obj_mut(id);
            (o.kicked, o.x) = (kicked, x);
        }
    }

    pub(super) fn w3cc_zone_triggers(&mut self, id: ObjId, from: Zone, to: Zone, last: PlayerId) {
        if to == Zone::Battlefield && from != Zone::Battlefield {
            let c = self.obj(id).controller;
            self.w3cc_fire(id, c, Happened::Entered);
        } else if from == Zone::Battlefield && to == Zone::Graveyard {
            self.w3cc_fire(id, last, Happened::Died);
        }
    }

    /// `owner` discarded `id`.
    pub(super) fn w3cc_discarded(&mut self, id: ObjId, owner: PlayerId) {
        self.w3cc_fire(id, owner, Happened::Discarded);
    }

    /// The `When::W3cC` triggers that `id` (controlled or owned by `c`) sets off.
    /// `id` dealt combat damage to a player.
    pub(super) fn w3cc_hit_player(&mut self, id: ObjId) {
        self.w3cc_fire(id, self.obj(id).controller, Happened::HitAPlayer);
    }

    /// Whether `x` is a target `only` allows, for an ability of `source`.
    pub(super) fn w3cc_target_ok(&self, only: W3cOnly, source: ObjId, x: ObjId) -> bool {
        match only {
            W3cOnly::Any => true,
            W3cOnly::NonAura => !self.def_of(x).aura && !self.has_subtype(x, "Aura"),
            W3cOnly::WithACounter => self.has_counter(x),
            W3cOnly::SameName => self.def_of(x).name == self.def_of(source).name,
        }
    }

    /// Whether an Equipment gives `id` protection from `source`, an instant or sorcery.
    pub(super) fn w3cc_spell_protected(&self, id: ObjId, source: ObjId) -> bool {
        let (o, t) = (self.obj(id), self.types_of(source));
        (t.instant || t.sorcery)
            && o.zone == Zone::Battlefield
            && self.battlefield.iter().any(|&e| {
                self.def_of(e).gr_pc.w3c_c.equipped_protected_from_spells
                    && self.obj(e).attached_to == Some((id, o.zcc))
                    && !self.lost_abilities(e)
            })
    }

    fn w3cc_fire(&mut self, id: ObjId, c: PlayerId, what: Happened) {
        let turn = self.turn;
        let mut hits: Vec<(ObjId, usize, PlayerId)> = Vec::new();
        for &x in &self.battlefield {
            if self.lost_abilities(x) || self.phased_out_now(x) {
                continue;
            }
            let p = self.obj(x).controller;
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if self.w3cc_when_hits(t.when, id, c, x, p, what) {
                    hits.push((x, n, p));
                }
            }
        }
        // "Whenever ... enters this turn" (`Effect::DelayedThisTurn`).
        for &(w, src, n, who, t) in &self.delayed_this_turn {
            if t == turn && self.w3cc_when_hits(w, id, c, src, who, what) {
                hits.push((src, n, who));
            }
        }
        for (x, n, p) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                about: Some(c),
                ..Game::casting(x, p)
            });
        }
    }

    /// Whether `w`, on `x` controlled by `p`, triggers on `id` (controlled by `c`).
    fn w3cc_when_hits(&self, w: When, id: ObjId, c: PlayerId, x: ObjId, p: PlayerId, what: Happened) -> bool {
        let When::W3cC(w) = w else { return false };
        let (hit, which) = match w {
            W3cWhen::Enters(which) => (what == Happened::Entered, which),
            W3cWhen::Dies(which) => (what == Happened::Died, which),
            W3cWhen::HitsAPlayer(which) => (what == Happened::HitAPlayer, which),
            W3cWhen::AttachedDies(which) => {
                let on = self.obj(x).attached_to.is_some_and(|(a, _)| a == id);
                (what == Happened::Died && on, which)
            }
            W3cWhen::YouCast(_) | W3cWhen::YouCastThisWhile(_) => return false, // `w3cc_spell_cast`
            W3cWhen::YouDiscard(which) => (what == Happened::Discarded && c == p, which),
        };
        let died = what == Happened::Died;
        let (o, t) = (self.obj(id), self.types_of(id));
        hit && (!which.other || id != x)
            && (!which.nontoken || !self.is_token(id))
            && (!which.creature || t.creature)
            && (!which.artifact || t.artifact || (died && o.left_as_artifact))
            && (!which.legendary || t.legendary)
            && which.yours.is_none_or(|y| y == (c == p))
            && which
                .subtype
                .is_none_or(|s| self.has_subtype(id, s) || (died && o.last_subtypes.contains(&s)))
    }

    // ---------------------------------------------------------------------- entering as a copy

    /// `card`'s "you may have this enter as a copy of ...", if it still has it.
    pub(super) fn w3cc_enter_of(&self, card: ObjId) -> Option<crate::card::W3cEnter> {
        self.def_of(card).gr_pc.w3c_c.enter
    }

    /// What `card` may enter as a copy of.
    pub(super) fn w3cc_enter_options(&self, card: ObjId) -> Vec<ObjId> {
        let Some(e) = self.w3cc_enter_of(card) else {
            return Vec::new();
        };
        if self.def_of(card).gr_pc.w4c_copy2.enter_from_takeover {
            return self.w4copy2_takeover_cards(); // The Master, Formed Anew (game/w4c_copy2.rs)
        }
        let p = self.obj(card).controller;
        if e.died_this_turn {
            let turn = self.turn;
            return self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|&x| {
                    let o = self.obj(x);
                    self.def_of(x).types.creature && o.graveyard_from_battlefield && o.graveyard_turn == turn
                })
                .collect();
        }
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| x != card && !self.phased_out_now(x))
            .filter(|&x| {
                let t = self.types_of(x);
                let kind = (e.creature && t.creature)
                    || (e.artifact && t.artifact)
                    || (e.land && t.land)
                    || (e.enchantment && t.enchantment && !self.def_of(x).aura)
                    || e.any;
                let mine = self.obj(x).controller == p;
                kind && e.yours.is_none_or(|y| y == mine) && e.min_power.is_none_or(|n| self.power(x) >= n)
            })
            .collect()
    }

    /// `Decision::EnterAsCopy`'s answers for `card`.
    pub(super) fn w3cc_enter_actions(&self, card: ObjId) -> Vec<Action> {
        let mut v: Vec<Action> = self
            .w3cc_enter_options(card)
            .into_iter()
            .map(Action::Pick)
            .collect();
        v.push(Action::No);
        v
    }

    /// Before a player gets priority: copies whose duration is over end, and the permanents that
    /// entered without being cast are asked about. True if one was.
    pub(super) fn w3cc_before_priority(&mut self) -> bool {
        if self.is_over() {
            return false;
        }
        self.w3cc_sweep_spell_copies();
        let asked = !self.w3cc.entering.is_empty() && self.w3cc_ask_entering();
        if !asked {
            self.w3cc_check_tapped();
        }
        asked
    }

    /// `card` would enter as a resolving spell: asks first what it enters as (CR 614.12), so it
    /// enters as the copy. True if asked.
    pub(super) fn w3cc_asks_as_cast(&mut self, card: ObjId, p: PlayerId) -> bool {
        if self.w4copy6.on && !self.w4copy6_enters_as(card, p).is_empty() {
            return false; // it ends up a copy of the enchanted creature either way (game/w4c_copy6.rs)
        }
        if self.def_of(card).gr_pc.w3c_c.enter.is_none() || self.w3cc_enter_options(card).is_empty() {
            return false;
        }
        self.ask(p, Decision::EnterAsCopy { card });
        self.decision.is_some()
    }

    /// `id` entered some other way than as a spell: `give_priority` asks before anything else.
    pub(super) fn w3cc_note_entered(&mut self, id: ObjId) {
        if self.obj(id).printed_def.is_none() {
            let zcc = self.obj(id).zcc;
            self.w3cc.on = true;
            self.w3cc.entering.push((id, zcc));
        }
    }

    /// Asks about the next permanent in `entering`. True if asked.
    fn w3cc_ask_entering(&mut self) -> bool {
        while !self.w3cc.entering.is_empty() {
            let (id, zcc) = self.w3cc.entering.remove(0);
            if self.obj(id).zcc == zcc
                && self.obj(id).zone == Zone::Battlefield
                && !self.w3cc_enter_options(id).is_empty()
            {
                let p = self.obj(id).controller;
                self.ask(p, Decision::EnterAsCopy { card: id });
                if self.decision.is_some() {
                    return true;
                }
            }
        }
        false
    }

    /// `Decision::EnterAsCopy` answered for a card with a [`W3cEnter`].
    pub(super) fn w3cc_entered(&mut self, p: PlayerId, card: ObjId, a: Action) {
        let Some(e) = self.w3cc_enter_of(card) else {
            return;
        };
        let of = match a {
            Action::Pick(of) => Some(of),
            _ => None,
        };
        let as_spell = self.obj(card).zone == Zone::Stack;
        let own = self.obj(card).def;
        if let Some(of) = of {
            let (def, form) = self.w3cc_copy_of(of, false, true, Some(e.rider), None);
            if self.w4copy6.on {
                let o = self.obj(card);
                self.w3cc.under = Some((own, o.printed_def, o.w3cc.form, Flags::of(o)));
            }
            // What a copied face-down creature is stays hidden (game/w4c_copy6.rs).
            let hidden = self.w4copy6.on && self.obj(of).face_down;
            let def = if hidden { own } else { def };
            self.w3cc.on = true;
            if as_spell {
                self.note_def_gates(def);
                let o = self.obj_mut(card);
                o.def = def;
                o.printed_def = Some(own);
                o.w3cc.form = form;
            } else {
                self.w3cc_apply(card, def, form, None);
                if let Some(l) = self.def_of(card).loyalty {
                    self.obj_mut(card).loyalty = l;
                }
            }
            self.obj_mut(card).w3cc.mine = true;
        }
        if as_spell {
            self.move_to_under(card, p);
            if self.obj(card).zone == Zone::Battlefield {
                self.obj_mut(card).was_cast = true;
                let o = self.obj_mut(card);
                o.copy_token |= o.card_copy; // CR 707.10f: a copy becomes a token
                if std::mem::take(&mut o.enters_with_finality) {
                    o.finality = true;
                    self.counter_put_on(card);
                }
                self.resync_static_source(card);
                if self.types_of(card).creature {
                    // "Whenever a creature you control enters, if you cast it" (`resolve`'s own).
                    let before = self.triggered.len();
                    self.fire(p, When::CastCreatureYouControlEnters, Some(card));
                    let zcc = self.obj(card).zcc;
                    for t in &mut self.triggered[before..] {
                        t.targets = vec![Chosen::Object(card, zcc)];
                    }
                }
            } else if of.is_some() && self.obj(card).def != own {
                // It went somewhere else instead: it's its own card there.
                let o = self.obj_mut(card);
                (o.def, o.printed_def, o.w3cc.form) = (own, None, 0);
            }
            self.events.push(Event::Resolved { card });
        } else if of.is_some() {
            // It entered as the copy: the copied card's "when this enters" triggers apply.
            let c = self.obj(card).controller;
            let multi = self.n_players() > 2;
            let enters: Vec<usize> = self
                .def_of(card)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == When::Enters || (multi && t.when == When::MpPbEnters))
                .map(|(n, _)| n)
                .collect();
            let before = self.triggered.len();
            for n in enters {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(card, c)
                });
            }
            if self.w4copy3.on {
                self.w4copy3_entered(before, card); // Aboleth Spawn (game/w4c_copy3.rs)
            }
        }
        if let (Some(of), Zone::Battlefield) = (of, self.obj(card).zone) {
            self.w3cc_enter_extra(card, of, e.extra);
        }
        if self.end_turn {
            self.end_the_turn();
        } else {
            self.give_priority(self.active);
        }
    }

    fn w3cc_enter_extra(&mut self, card: ObjId, of: ObjId, e: W3cEnterExtra) {
        match e {
            W3cEnterExtra::None => {}
            W3cEnterExtra::Tapped => self.obj_mut(card).tapped = true,
            W3cEnterExtra::CountersIfCreature(n) => {
                if self.types_of(card).creature {
                    self.enter_add_counters(card, n as i32);
                }
            }
            W3cEnterExtra::UntilTurnedFaceDown => self.w3cc_until_face_down(card),
            W3cEnterExtra::TapCopiedHoldsWhileYouControl => {
                self.become_tapped(of);
                let (z, zcc) = (self.obj(of).zcc, self.obj(card).zcc);
                let p = self.obj(card).controller;
                self.w3cc.holds.push((card, zcc, p, of, z));
            }
        }
    }

    /// The copy `id` just entered as lasts until it's turned face down: under it is what it was before.
    fn w3cc_until_face_down(&mut self, id: ObjId) {
        let Some((def, printed, form, flags)) = self.w3cc.under.take() else {
            return;
        };
        let o = self.obj(id);
        let (zcc, copy) = (
            o.zcc,
            Layer {
                id,
                zcc: o.zcc,
                def: o.def,
                form: o.w3cc.form,
                flags: Flags::of(o),
                ends: Ends::TurnedFaceDown,
            },
        );
        self.w3cc.bases.retain(|b| b.id != id);
        self.w3cc.layers.retain(|l| l.id != id);
        self.w3cc.bases.push(Base {
            id,
            zcc,
            def,
            printed,
            form,
            mine: false,
            flags,
        });
        self.w3cc.layers.push(copy);
    }

    /// `id` was turned face down: the copy effect that lasted until then ends.
    pub(super) fn w3cc_turned_face_down(&mut self, id: ObjId) {
        self.w3cc_end(|_, l| l.id == id && l.ends == Ends::TurnedFaceDown);
    }

    /// The form of a copy of a face-down permanent: a 2/2 creature with no name (CR 708.2).
    pub(super) fn w3cc_face_down_form(&mut self) -> u32 {
        self.w3cc_intern(face_down_def().clone())
    }

    /// The definition and form `id` had as it left the battlefield with this zone-change count, if they
    /// weren't its card's.
    pub(super) fn w3cc_last_values(&self, id: ObjId, zcc: u32) -> Option<(usize, u32)> {
        let last = self.obj(id).w3cc.last.filter(|l| l.0 == zcc);
        last.map(|(_, def, form)| (def, self.w3cc_ungained(form)))
    }

    /// Whether `id` is held tapped by a permanent its holder still controls.
    pub(super) fn w3cc_held(&self, id: ObjId) -> bool {
        self.w3cc.holds.iter().any(|&(by, zcc, p, held, z)| {
            held == id
                && self.obj(id).zcc == z
                && self.obj(by).zcc == zcc
                && self.obj(by).zone == Zone::Battlefield
                && self.obj(by).controller == p
        })
    }

    // --------------------------------------------------------------------------------- effects

    pub(super) fn w3cc_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cCEffect) {
        let p = item.controller;
        match e {
            W3cCEffect::Tokens(t) => self.w3cc_tokens(item, legal, t),
            W3cCEffect::CopySpell { of, n, rider, gains } => {
                let n = match n {
                    W3cTimes::N(n) => n as u32,
                    W3cTimes::CommanderCasts => self.commander_casts[p] as u32,
                    W3cTimes::X => self.w3cc_spell(item, legal, of).map_or(0, |s| s.x as u32),
                    W3cTimes::TwiceFromGraveyard => {
                        let mine = self.w3cc.casts.iter().rfind(|c| c.card == item.source);
                        1 + u32::from(mine.is_some_and(|c| c.from == Some(Zone::Graveyard)))
                    }
                };
                let Some(spell) = self.w3cc_spell(item, legal, of) else {
                    return;
                };
                for _ in 0..n {
                    let source = self.w3cc_spell_copy(p, &spell, rider, gains);
                    self.pending_copies.push(StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        source,
                        source_zcc: None,
                        ..spell.clone()
                    });
                    self.copied_or_cast_instant_sorcery(p, spell.source);
                }
            }
            W3cCEffect::CopyForEach { of, each } => {
                if let Some(spell) = self.w3cc_spell(item, legal, of) {
                    let copier = match each {
                        W3cEach::CreatureItsControllerControls => spell.controller,
                        W3cEach::PermanentOrPlayer => p,
                    };
                    self.w3cc_copy_for_each(&spell, copier, each);
                }
            }
            W3cCEffect::ExileRandomSpell => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.instant || self.def_of(c).types.sorcery)
                    .collect();
                if cards.is_empty() {
                    return;
                }
                let card = cards[self.rng.below(cards.len())];
                self.move_to(card, Zone::Exile);
                if self.obj(card).zone == Zone::Exile {
                    let zcc = self.w3cc_source_zcc(item);
                    self.links.push((item.source, zcc, card));
                }
            }
            W3cCEffect::CastCopies { of, caster } => {
                let p = item.about.filter(|_| caster).unwrap_or(p);
                for card in self.w3cc_objs(item, legal, of) {
                    let def = self.obj(card).def;
                    let copy = self.add_card(p, def, Zone::Exile);
                    let o = self.obj_mut(copy);
                    o.card_copy = true;
                    o.cast_free = true;
                    self.free_casts.push(copy);
                    self.free_caster = p;
                }
            }
            W3cCEffect::ExileSpell => {
                let Some(card) = item.extra else {
                    return;
                };
                let spell = |i: &StackItem| i.kind == StackKind::Spell && i.source == card;
                let Some(n) = self.items.iter().rposition(spell) else {
                    return;
                };
                self.items.remove(n);
                self.move_to(card, Zone::Exile);
                if self.obj(card).zone == Zone::Exile {
                    let zcc = self.w3cc_source_zcc(item);
                    self.links.push((item.source, zcc, card));
                }
            }
            W3cCEffect::OthersMayCopy => {
                if self.w3cc_spell(item, legal, W3cSpell::Extra).is_none() {
                    return;
                }
                if self.opponent_cursor.is_none() {
                    self.tempt_who.clear();
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::LaneW3cC(W3cCEffect::OthersCopy));
                    }
                }
                if let Some(q) = self.effect_each_opponent(item.about.unwrap_or(p), Effect::LaneW3cC(e)) {
                    self.ask(q, Decision::AcceptTemptingOffer);
                }
            }
            W3cCEffect::OthersCopy => {
                let who = std::mem::take(&mut self.tempt_who);
                if let Some(spell) = self.w3cc_spell(item, legal, W3cSpell::Extra) {
                    for q in who {
                        self.pending_copies.push(StackItem {
                            kind: StackKind::SpellCopy,
                            controller: q,
                            ..spell.clone()
                        });
                        self.copied_or_cast_instant_sorcery(q, spell.source);
                    }
                }
            }
            W3cCEffect::BlinkSource => {
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.move_to(src, Zone::Exile);
                    if self.obj(src).zone == Zone::Exile {
                        self.move_to(src, Zone::Battlefield);
                    }
                }
            }
            W3cCEffect::OnlyIfSpent(n) => {
                if item.amount < n {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            W3cCEffect::PayRepeatedly { cost, first, most } => {
                if let Some(r) = self.resolving.as_mut() {
                    let paid = W3cCEffect::PaidRepeatedly { cost, first, most };
                    r.remaining.push_front(Effect::LaneW3cC(paid));
                    r.remaining.push_front(Effect::MayPay(cost)); // "No" ends it
                }
            }
            W3cCEffect::PaidRepeatedly { cost, first, most } => {
                let last = first + most as usize - 1;
                // One "when you do" for all the payments: it waits until this ability is done.
                let waiting = self.triggered.iter_mut().rev().find_map(|t| match &mut t.kind {
                    StackKind::Trigger(n) if t.source == item.source && (first..=last).contains(n) => Some(n),
                    _ => None,
                });
                let now = match waiting {
                    Some(n) => {
                        *n += 1;
                        *n
                    }
                    None => {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(first),
                            ..Game::casting(item.source, p)
                        });
                        first
                    }
                };
                if now < last {
                    self.w3cc_effect(item, legal, W3cCEffect::PayRepeatedly { cost, first, most });
                }
            }
            W3cCEffect::OnlyIf(c) => {
                if !self.w3cc_condition(c, p, item.source) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            W3cCEffect::Tempt(slot) => {
                let copy = |who| {
                    W3cTokens {
                        who,
                        ..W3cTokens::of(W3cObjs::Slot(slot))
                    }
                    .effect()
                };
                if self.n_players() == 2 {
                    // As Tempt with Bunnies: `No` ends the spell.
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(copy(W3cWho::You));
                        r.remaining.push_front(copy(W3cWho::These(Who::EachOpponent)));
                    }
                    self.ask(self.the_opponent(p), Decision::May);
                    return;
                }
                if self.opponent_cursor.is_none() {
                    self.tempt_who.clear();
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining
                            .push_front(Effect::LaneW3cC(W3cCEffect::Tempted(slot)));
                    }
                }
                if let Some(q) = self.effect_each_opponent(p, Effect::LaneW3cC(e)) {
                    self.ask(q, Decision::AcceptTemptingOffer);
                }
            }
            W3cCEffect::Tempted(slot) => {
                let who = std::mem::take(&mut self.tempt_who);
                let each = W3cTokens::of(W3cObjs::Slot(slot));
                for &q in &who {
                    let who = W3cWho::These(Who::Seat(q as u8));
                    self.w3cc_tokens(item, legal, W3cTokens { who, ..each });
                }
                for _ in who {
                    self.w3cc_tokens(item, legal, each);
                }
            }
            W3cCEffect::ChooseAttacked(id) => self.mppd_choose_attacked(id),
            W3cCEffect::Become {
                who,
                of,
                rider,
                until,
            } => {
                let lki = of == W3cObjs::Found;
                let Some(&of) = self.w3cc_objs(item, legal, of).first() else {
                    return;
                };
                for id in self.w3cc_objs(item, legal, who) {
                    if id == item.source && !self.still_same_source(item) {
                        continue;
                    }
                    self.w3cc_become(id, of, lki, rider, until, p);
                }
            }
            W3cCEffect::Exile { what, stop } => {
                self.w3cc.found.clear();
                self.w3cc.found_from = None;
                for id in self.w3cc_objs(item, legal, what) {
                    let from = self.obj(id).zone;
                    if !matches!(from, Zone::Battlefield | Zone::Graveyard | Zone::Hand) {
                        continue;
                    }
                    // A creature that died is exiled only as the card it became (CR 400.7).
                    if what == W3cObjs::Extra && (from != Zone::Graveyard || self.is_token(id)) {
                        continue;
                    }
                    let last = self.obj(id).w3cc.last;
                    self.w3cc.found_from = Some(self.obj(id).controller);
                    self.move_to(id, Zone::Exile);
                    if self.obj(id).zone == Zone::Exile {
                        if from == Zone::Graveyard {
                            self.obj_mut(id).w3cc.last = last;
                        }
                        self.w3cc.found.push(id);
                    }
                }
                if stop && self.w3cc.found.is_empty() {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear(); // "if you do"
                    }
                }
            }
            W3cCEffect::PumpBoth {
                slot,
                power,
                keywords,
            } => {
                for id in std::iter::once(item.source).chain(Game::slot_object(item, legal, slot)) {
                    if self.obj(id).zone == Zone::Battlefield {
                        self.w3cc_grant_eot(id, power, 0, keywords);
                    }
                }
            }
        }
    }
}

/// Whether `c` is a spell `which` counts, for the permanent `this`.
fn w3cc_cast_fits(c: &Cast, which: W3cCast, this: ObjId) -> bool {
    let kind = match which.kind {
        W3cKind::Any => true,
        W3cKind::InstantOrSorcery => c.instant_or_sorcery,
        W3cKind::Creature => c.creature,
    };
    let subtype = |s: &str| c.changeling || c.subtypes.iter().any(|x| x == s);
    kind && (which.subtypes.is_empty() || which.subtypes.iter().any(|s| subtype(s)))
        && which
            .from
            .is_none_or(|z| c.from == Some(z) && (z != Zone::Graveyard || c.own))
        && (!which.has_x || c.has_x)
        && (!which.card || !c.copy)
        && (!which.nonlegendary || !c.legendary)
        && (!which.historic || c.historic)
        && (!which.targets_artifact_or_land || c.targets_artifact_or_land)
        && (!which.flying || c.flying)
        && (!which.targets_only_this || c.only_target == Some(this))
}

/// Helpers for a [`W3cRider`]: what a copy is "except".
/// These subtypes in addition to its other types.
pub fn w3c_also(d: &mut CardDef, subtypes: &[&str]) {
    for s in subtypes {
        if !d.subtypes.iter().any(|x| x == s) {
            d.subtypes.push(s.to_string());
        }
    }
}

/// This creature type and no other ("a 4/4 black Zombie", without "in addition"). A copied ability
/// that sets its creature types isn't copied (CR 707.9d).
pub fn w3c_only_creature_type(d: &mut CardDef, s: &str) {
    d.subtypes.retain(|x| NONCREATURE_SUBTYPES.contains(&x.as_str()));
    d.changeling = false;
    d.subtypes.push(s.to_string());
}

/// This power and toughness. A copied characteristic-defining ability that sets them isn't copied
/// (CR 707.9d).
pub fn w3c_set_pt(d: &mut CardDef, power: i32, toughness: i32) {
    if d.power == 0 && d.toughness == 0 {
        // "*/*": a printed 0/0 whose own static counts something.
        d.statics
            .retain(|s| !(s.scope == Scope::This && s.scale.is_some() && s.condition.is_none()));
    }
    d.pt_opponents_graveyards = false;
    d.pt_per_graveyard_creature = false;
    d.pt_hand_size = false;
    d.pt_lands = false;
    d.pt_half_highest_opponent_life = false;
    (d.power, d.toughness) = (power, toughness);
}

/// This color and no other.
pub fn w3c_only_color(d: &mut CardDef, c: crate::Color) {
    d.colors = [false; 5];
    d.colors[c as usize] = true;
}

/// "Except it isn't legendary."
pub fn w3c_nonlegendary(d: &mut CardDef) {
    d.types.legendary = false;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::W3cWho;

    const PLAINS: usize = 0;
    const BEAR: usize = 1;
    const OGRE: usize = 2;
    const LEGEND: usize = 3;

    /// `n` seats, no cards but libraries of lands, player 0's turn 3.
    fn game(n: usize) -> Game {
        let k = Keywords::NONE;
        let mut legend = CardDef::creature("Legend", "{1}{W}", 2, 2, k);
        legend.types.legendary = true;
        let defs = Arc::new(vec![
            CardDef::basic_land("Plains", crate::Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, k),
            CardDef::creature("Ogre", "{4}{W}", 5, 5, k),
            legend,
        ]);
        let deck = [PLAINS; 40];
        let decks: Vec<&[usize]> = vec![&deck; n];
        let cmd: Vec<&[usize]> = vec![&[LEGEND]; n];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 1, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        g
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn tokens(g: &Game, p: PlayerId) -> Vec<ObjId> {
        g.permanents(p).filter(|&x| g.is_token(x)).collect()
    }

    fn bird(d: &mut CardDef) {
        d.keywords = d.keywords.with(Keywords::FLYING);
        w3c_also(d, &["Bird"]);
        w3c_set_pt(d, 1, 1);
    }

    #[test]
    fn a_rider_is_copied_and_counters_and_pumps_are_not() {
        let mut g = game(2);
        let ogre = put(&mut g, 0, OGRE);
        g.obj_mut(ogre).counters = 3;
        g.w3cc_grant_eot(ogre, 2, 2, Keywords::TRAMPLE);
        let t = g.w3cc_token_copies(0, ogre, false, Some(W3cRider(bird)), None)[0];
        assert_eq!((g.power(t), g.toughness(t), g.power(ogre)), (1, 1, 10));
        assert!(g.keywords(t).has(Keywords::FLYING) && !g.keywords(t).has(Keywords::TRAMPLE));
        // A copy of the copy, by this lane's piece and by another's.
        let a = g.w3cc_token_copies(0, t, false, None, None)[0];
        let b = g.token_copy_of(0, t).expect("a token");
        for x in [a, b] {
            assert_eq!((g.power(x), g.def_of(x).name.as_str()), (1, "Ogre"));
            assert!(g.has_subtype(x, "Bird") && g.keywords(x).has(Keywords::FLYING));
        }
        // The same values are one form, and the printed card is untouched.
        assert_eq!(g.w3cc.forms.len(), 1);
        assert_eq!(g.defs[OGRE].power, 5);
    }

    #[test]
    fn copy_effects_end_on_time_and_show_the_older_one() {
        let mut g = game(4);
        let bear = put(&mut g, 0, BEAR);
        let ogre = put(&mut g, 2, OGRE);
        let legend = put(&mut g, 3, LEGEND);
        g.w3cc_become(bear, ogre, false, Some(W3cRider(bird)), W3cUntil::YourNextTurn, 0);
        g.w3cc_become(bear, legend, false, None, W3cUntil::EndOfTurn, 0);
        assert_eq!(g.def_of(bear).name, "Legend");
        g.w3cc_cleanup();
        assert_eq!((g.def_of(bear).name.as_str(), g.power(bear)), ("Ogre", 1));
        for q in [1, 2, 3] {
            g.w3cc_turn_began(q);
            assert_eq!(g.def_of(bear).name, "Ogre", "seat {q}'s turn");
        }
        g.w3cc_turn_began(0);
        assert_eq!((g.def_of(bear).name.as_str(), g.power(bear)), ("Bear", 2));
        assert_eq!(g.obj(bear).printed_def, None);
        // For good: the older ones never show again, and the card is itself once it leaves.
        g.w3cc_become(bear, legend, false, None, W3cUntil::EndOfTurn, 0);
        g.w3cc_become(bear, ogre, false, None, W3cUntil::ForGood, 0);
        g.w3cc_cleanup();
        assert_eq!(g.def_of(bear).name, "Ogre");
        g.move_to(bear, Zone::Graveyard);
        assert_eq!(g.def_of(bear).name, "Bear");
    }

    #[test]
    fn copies_for_the_right_players_at_four_seats() {
        let mut g = game(4);
        let ogre = put(&mut g, 2, OGRE);
        let zcc = g.obj(ogre).zcc;
        let item = StackItem {
            targets: vec![Chosen::Object(ogre, zcc)],
            ..Game::casting(ogre, 0)
        };
        let slot = W3cTokens::of(W3cObjs::Slot(0));
        g.w3cc_effect(
            &item,
            &[true],
            W3cCEffect::Exile {
                what: W3cObjs::Slot(0),
                stop: false,
            },
        );
        assert_eq!(g.obj(ogre).zone, Zone::Exile);
        let who = W3cWho::NotFoundsController;
        g.w3cc_tokens(
            &item,
            &[true],
            W3cTokens {
                who,
                lki: true,
                ..slot
            },
        );
        let n: Vec<usize> = (0..4).map(|p| tokens(&g, p).len()).collect();
        assert_eq!(n, [1, 1, 0, 1]);
        // "Each opponent", and one player's creatures.
        let who = W3cWho::These(Who::EachOpponent);
        g.w3cc_tokens(
            &item,
            &[true],
            W3cTokens {
                who,
                lki: true,
                ..slot
            },
        );
        let n: Vec<usize> = (0..4).map(|p| tokens(&g, p).len()).collect();
        assert_eq!(n, [1, 2, 1, 2]);
        let item = StackItem {
            targets: vec![Chosen::Player(3)],
            ..Game::casting(ogre, 0)
        };
        g.w3cc_tokens(&item, &[true], W3cTokens::of(W3cObjs::CreaturesOf(0)));
        let n: Vec<usize> = (0..4).map(|p| tokens(&g, p).len()).collect();
        assert_eq!(n, [3, 2, 1, 2]);
    }
}
