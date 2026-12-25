//! Push 5 core, lane meta1: additive pieces the real Standard meta decks' last missing cards asked
//! for. Nothing here is read by a card that doesn't opt in, so no existing card or game changes;
//! every question is an existing decision (`Decision::May`, `Decision::Discard`), never the engine
//! choosing for a player.
//!
//! - **Effects** ([`Effect::LaneW5cMeta`] with a [`W5cMetaEffect`]):
//!   - `NoteEvents` starts keeping zone changes; `UntapLandsFoundSinceNote` untaps the lands put onto the
//!     battlefield from a library since then ("Search your library for a basic land card, put it
//!     onto the battlefield tapped ... You may behold an Elf. If you do, untap that land.", Elven
//!     Passage, after the existing `Effect::MayBeholdThen`);
//!   - `BecomeCreatureForGoodIfNot`: "If this land isn't a creature, it becomes a 2/4 Wizard
//!     creature ... It's still a land." with no duration (Great Hall of the Biblioplex), a
//!     `TypeChange` that lasts for as long as it stays (marked `own`);
//!   - `ReturnTransformedFinalityIfCastFromGraveyard`: "If this spell was cast from a graveyard,
//!     exile it, then put it onto the battlefield transformed under its owner's control with a
//!     finality counter on it." (Esper Origins). Done as the spell finishes resolving, in place of
//!     going to the graveyard or (flashback) exile;
//!   - `RevealTopPermanentToHand`: "Reveal the top card of your library. If it's a permanent card,
//!     put it into your hand." (Summon: Esper Maduin, chapter I; otherwise it stays on top);
//!   - `ExileTargetCardWithSource(slot)`: "Exile target card from a graveyard.", remembered as
//!     exiled with the source (Keen-Eyed Curator), kept in this lane's own list;
//!   - `MayIfHandAtLeast(n)`: "you may discard N cards": asks `Decision::May` only with at least N
//!     cards in hand; with fewer (or `No`) the rest of the effects are skipped (Ill-Timed Explosion);
//!   - `ReflexiveGreatestDiscardedMv(trigger)`: "When you do, ...": the source's trigger number
//!     `trigger` (a `When::Never` one) triggers, its amount the greatest mana value among the cards
//!     discarded since `NoteEvents`; `DamageEachCreatureAmount`: "deals X damage to each creature".
//! - **Trigger** ([`When::LaneW5cMeta`] with a [`W5cMetaWhen`]): "Whenever an opponent casts a
//!   spell with mana value N or less" (Scalding Viper), about the caster ("that player"), the spell
//!   in `extra`. Mana value on the stack counts X (CR 202.3e).
//! - **Condition** ([`Condition::W5cMeta`]): the source is a creature by its own
//!   `BecomeCreatureForGoodIfNot` (Great Hall's granted "Whenever you cast an instant or sorcery
//!   spell, this creature gets +1/+0 until end of turn").
//! - **Static condition** ([`StaticCondition::W5cMeta`]): "As long as there are N or more card types
//!   among cards exiled with this creature" (Keen-Eyed Curator): cards still in exile as the same
//!   objects, exiled with this same object.
//! - **Restricted mana** (`RestrictedManaUse::W5cMetaInstantOrSorcerySpell`, game/restricted_mana.rs):
//!   "Spend this mana only to cast an instant or sorcery spell." (Great Hall of the Biblioplex),
//!   an Adventure's or Omen's instant or sorcery half included.
//!
//! Caps: Keen-Eyed Curator counts card types as `Game::graveyard_card_types` does (land, creature,
//! artifact, enchantment, instant, sorcery, planeswalker) plus battle; not kindred, which `Types`
//! doesn't keep (an exiled Crib Swap counts one type, not two).

use super::*;

/// The lane's effects ([`Effect::LaneW5cMeta`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMetaEffect {
    /// Internal: start keeping zone changes (for `UntapLandsFoundSinceNote` and
    /// `ReflexiveGreatestDiscardedMv`).
    NoteEvents,
    /// "Untap that land": each land the controller controls that was put onto the battlefield from
    /// a library since `NoteEvents` and is still there.
    UntapLandsFoundSinceNote,
    /// "If this land isn't a creature, it becomes a P/T [subtypes] creature. It's still a land.":
    /// for as long as it stays on the battlefield.
    BecomeCreatureForGoodIfNot {
        power: i32,
        toughness: i32,
        subtypes: &'static [&'static str],
    },
    /// "If this spell was cast from a graveyard, exile it, then put it onto the battlefield
    /// transformed under its owner's control with a finality counter on it."
    ReturnTransformedFinalityIfCastFromGraveyard,
    /// "Reveal the top card of your library. If it's a permanent card, put it into your hand."
    RevealTopPermanentToHand,
    /// "Exile target card from a graveyard." (the card in `slot`), exiled with the source.
    ExileTargetCardWithSource(u8),
    /// "You may [do something with N cards from your hand]": `Decision::May` with at least `n`
    /// cards in hand; otherwise (or on `No`) the rest of the effects are skipped.
    MayIfHandAtLeast(u8),
    /// "When you do": the source's trigger number `trigger` triggers, its amount the greatest mana
    /// value among the controller's cards that left their hand since `NoteEvents` (discarded).
    ReflexiveGreatestDiscardedMv(usize),
    /// The source deals damage equal to the ability's amount to each creature.
    DamageEachCreatureAmount,
}

/// The lane's triggers ([`When::LaneW5cMeta`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMetaWhen {
    /// "Whenever an opponent casts a spell with mana value N or less."
    OpponentCastsMvAtMost(u8),
}

/// The lane's conditions ([`Condition::W5cMeta`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMetaCond {
    /// The source is a creature by its own `BecomeCreatureForGoodIfNot`.
    AnimatedForGoodByOwnAbility,
}

/// The lane's static-ability conditions ([`StaticCondition::W5cMeta`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMetaStaticCond {
    /// "As long as there are N or more card types among cards exiled with this creature."
    ExiledWithCardTypesAtLeast(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMetaState {
    /// A card with this lane's cast trigger is in the game.
    pub on: bool,
    /// Zone changes are being kept in `moved` (from `NoteEvents` until they're read).
    pub watching: bool,
    /// The zone changes since `NoteEvents`: (card, from, to). The game's event log can't be used:
    /// `Game::apply` hands its events out after each action, and a search or discard in between is
    /// answered in another action.
    moved: Vec<(ObjId, Zone, Zone)>,
    /// Spells (with their zcc on the stack) to exile and return transformed as they finish
    /// resolving.
    returning: Vec<(ObjId, u32)>,
    /// Cards exiled with a permanent: (source, its zcc, card, the card's zcc in exile).
    pub exiled_with: Vec<(ObjId, u32, ObjId, u32)>,
}

impl Game {
    pub(super) fn w5cm_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cm.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cMeta(_))));
    }

    pub(super) fn w5cm_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMetaEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W5cMetaEffect::NoteEvents => {
                self.w5cm.watching = true;
                self.w5cm.moved.clear();
            }
            W5cMetaEffect::UntapLandsFoundSinceNote => {
                let found: Vec<ObjId> = self
                    .w5cm_take_moved()
                    .into_iter()
                    .filter(|&(_, from, to)| from == Zone::Library && to == Zone::Battlefield)
                    .map(|(c, ..)| c)
                    .collect();
                for c in found {
                    let o = self.obj(c);
                    if o.zone == Zone::Battlefield && o.controller == p && self.types_of(c).land {
                        self.untap_by_effect(c);
                    }
                }
            }
            W5cMetaEffect::BecomeCreatureForGoodIfNot {
                power,
                toughness,
                subtypes,
            } => {
                // The "if" is checked as it resolves (CR 608.2c).
                if self.obj(src).zone == Zone::Battlefield && !self.types_of(src).creature {
                    self.add_type_change(
                        src,
                        TypeChange {
                            turn: u32::MAX,
                            creature: true,
                            base_pt: Some((power, toughness)),
                            subtypes,
                            own: true,
                            ..TypeChange::default()
                        },
                    );
                }
            }
            W5cMetaEffect::ReturnTransformedFinalityIfCastFromGraveyard => {
                let o = self.obj(src);
                if item.kind == StackKind::Spell && o.zone == Zone::Stack && o.graveyard_origin {
                    let zcc = o.zcc;
                    self.w5cm.returning.push((src, zcc));
                }
            }
            W5cMetaEffect::RevealTopPermanentToHand => {
                if let Some(&c) = self.players[p].library.last() {
                    if self.def_of(c).types.is_permanent() {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W5cMetaEffect::ExileTargetCardWithSource(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            let entry = (src, self.obj(src).zcc, c, self.obj(c).zcc);
                            self.w5cm.exiled_with.push(entry);
                        }
                    }
                }
            }
            W5cMetaEffect::MayIfHandAtLeast(n) => {
                if self.players[p].hand.len() >= n as usize {
                    self.ask(p, Decision::May);
                } else if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear();
                }
            }
            W5cMetaEffect::ReflexiveGreatestDiscardedMv(trigger) => {
                let discarded: Vec<ObjId> = self
                    .w5cm_take_moved()
                    .into_iter()
                    .filter(|&(_, from, _)| from == Zone::Hand)
                    .map(|(c, ..)| c)
                    .filter(|&c| self.obj(c).owner == p)
                    .collect();
                if discarded.is_empty() {
                    return; // nothing discarded: no "when you do"
                }
                let x = discarded
                    .iter()
                    .map(|&c| self.def_of(c).cost.mana_value())
                    .max()
                    .unwrap_or(0);
                self.triggered.push(StackItem {
                    source: src,
                    controller: p,
                    kind: StackKind::Trigger(trigger),
                    targets: Vec::new(),
                    kicked: false,
                    flashback: false,
                    extra: None,
                    mode: None,
                    amount: x.min(i32::MAX as u32) as i32,
                    alt: false,
                    x: 0,
                    division: Vec::new(),
                    source_zcc: None,
                    about: None,
                });
            }
            W5cMetaEffect::DamageEachCreatureAmount => {
                let n = item.amount;
                if n > 0 {
                    let all: Vec<ObjId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&c| self.types_of(c).creature)
                        .collect();
                    for c in all {
                        self.deal_damage(src, Target::Object(c), n);
                    }
                }
            }
        }
    }

    /// `id` moved from `from` to `to` while `watching` (from `Game::move_to`). Dropped when the
    /// resolution ends unread (`w5cm_resolution_done`); kept to 64 moves in any case.
    pub(super) fn w5cm_moved(&mut self, id: ObjId, from: Zone, to: Zone) {
        if self.w5cm.moved.len() >= 64 {
            self.w5cm.watching = false;
            self.w5cm.moved.clear();
            return;
        }
        self.w5cm.moved.push((id, from, to));
    }

    /// A resolution ended while zone changes were still kept: its "if you do" was skipped (a `No`
    /// to Elven Passage's behold, or nothing to behold), so they're dropped.
    pub(super) fn w5cm_resolution_done(&mut self) {
        self.w5cm_take_moved();
    }

    /// The zone changes since `NoteEvents`; stops keeping them.
    fn w5cm_take_moved(&mut self) -> Vec<(ObjId, Zone, Zone)> {
        self.w5cm.watching = false;
        std::mem::take(&mut self.w5cm.moved)
    }

    /// A spell finishing its resolution while still on the stack: Esper Origins' "exile it, then
    /// put it onto the battlefield transformed ... with a finality counter on it". Returns whether
    /// it was (then it doesn't go to the graveyard or exile).
    pub(super) fn w5cm_returns_transformed(&mut self, source: ObjId) -> bool {
        if self.w5cm.returning.is_empty() {
            return false;
        }
        let zcc = self.obj(source).zcc;
        let Some(i) = self.w5cm.returning.iter().position(|&e| e == (source, zcc)) else {
            return false;
        };
        self.w5cm.returning.remove(i);
        self.move_to(source, Zone::Exile);
        // CR 712.14: only a double-faced card can be put onto the battlefield transformed.
        if self.obj(source).zone == Zone::Exile && self.defs[self.obj(source).def].back.is_some() {
            let owner = self.obj(source).owner;
            self.obj_mut(source).transformed = true;
            self.move_to_under(source, owner);
            if self.obj(source).zone == Zone::Battlefield {
                self.obj_mut(source).finality = true;
                self.counter_put_on(source);
            } else {
                self.obj_mut(source).transformed = false;
            }
        }
        true
    }

    /// `p` cast `card` with mana value `mv`: "Whenever an opponent casts a spell with mana value N or
    /// less", for each N this lane's triggers on the battlefield name that's at least `mv`.
    pub(super) fn w5cm_spell_cast(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        let mut ns: Vec<u8> = Vec::new();
        for &x in &self.battlefield {
            for t in &self.def_of(x).triggers {
                if let When::LaneW5cMeta(W5cMetaWhen::OpponentCastsMvAtMost(n)) = t.when {
                    if u32::from(n) >= mv && !ns.contains(&n) {
                        ns.push(n);
                    }
                }
            }
        }
        for n in ns {
            let before = self.triggered.len();
            self.fire_opponents_of(p, When::LaneW5cMeta(W5cMetaWhen::OpponentCastsMvAtMost(n)), None);
            for t in &mut self.triggered[before..] {
                t.extra = Some(card); // "that spell"
            }
        }
    }

    /// `cond` for the ability of `source`.
    pub(super) fn w5cm_condition(&self, cond: W5cMetaCond, source: ObjId) -> bool {
        match cond {
            W5cMetaCond::AnimatedForGoodByOwnAbility => {
                self.types_of(source).creature
                    && self
                        .type_changes(source)
                        .any(|c| c.own && c.creature && c.turn == u32::MAX)
            }
        }
    }

    /// `cond` for the static abilities of `src`.
    pub(super) fn w5cm_static_condition(&self, cond: W5cMetaStaticCond, src: ObjId) -> bool {
        match cond {
            W5cMetaStaticCond::ExiledWithCardTypesAtLeast(n) => {
                let szcc = self.obj(src).zcc;
                let mut kinds = [false; 8];
                for &(s, sz, c, cz) in &self.w5cm.exiled_with {
                    let o = self.obj(c);
                    if s != src || sz != szcc || o.zone != Zone::Exile || o.zcc != cz {
                        continue;
                    }
                    let t = self.def_of(c).types;
                    let flags = [
                        t.land,
                        t.creature,
                        t.artifact,
                        t.enchantment,
                        t.instant,
                        t.sorcery,
                        t.planeswalker,
                        t.battle,
                    ];
                    for (k, f) in kinds.iter_mut().zip(flags) {
                        *k |= f;
                    }
                }
                kinds.iter().filter(|&&k| k).count() >= n as usize
            }
        }
    }
}
