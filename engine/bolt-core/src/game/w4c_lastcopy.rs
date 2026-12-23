//! Push 4 core, lane lastcopy: a copy of "that creature" once it has left (CR 608.2h, 707.2).
//!
//! A trigger on a permanent entering or dealing damage that makes a copy of it doesn't target it, so
//! it still makes the copy when the permanent has left: with its copiable values as it last existed,
//! also when the card is back as another object (CR 400.7).
//!
//! As such a permanent leaves, each ability still waiting (or resolving) that will copy it gets a
//! stand-in: an object in [`Zone::Gone`], as a token that has ceased to exist, with everything the
//! permanent was. The ability means the stand-in from then on, so its effects need no other path,
//! and one ability never sees what happens to the card later.
//!
//! A face-down permanent gets one as the ability resolves, there or not: its copiable values are a
//! 2/2 creature with no name (CR 708.2), and the card under it shows in no stand-in and no token.
//!
//! Nothing here runs before a card with such an ability is in the game ([`W4cLastcopyState::on`]).

use super::*;
use crate::effect::{LpFEffect, LpPaEffect, LpPbEffect, S16Effect, W3cCEffect, W3cObjs, W3cWhen, W3cWho};

#[derive(Clone, Debug, Default)]
pub struct W4cLastcopyState {
    /// A card with an ability in `means` was in this game.
    pub on: bool,
    /// The stand-ins made this turn, with the turn.
    stands: Vec<(u32, ObjId)>,
}

/// How a trigger that copies "that permanent" knows which one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Means {
    /// Its slots marked `Filter::triggering`.
    Slot,
    /// `StackItem::extra`.
    Extra,
    /// `Game::token_batch`: one or more that entered together.
    Batch,
}

/// How the triggered ability `a` knows the permanent it triggered on, if it copies it. `when`: what it
/// triggers on, if its source still says.
fn means(a: &Ability, when: Option<When>) -> Option<Means> {
    let slot = a.targets.iter().any(|f| f.triggering);
    a.effects.iter().find_map(|e| match e {
        Effect::TokenCopyOfSlotNonlegendaryIfSubtype { .. }
        | Effect::TokenCopyOfSlot { .. }
        | Effect::TokenCopyOfSlotOnceEachTurn(_)
        | Effect::CopyIfChosenTypeExileAtEnd(_)
        | Effect::CopiesHasteExileAtEnd { .. }
        | Effect::CoinFlipCopiesExileAtEnd(_)
        | Effect::LaneLpPa(
            LpPaEffect::CopyTokenHasteExileAtEnd(_) | LpPaEffect::BecomeCopyOfSlotUntilEotKeepName(_),
        )
        | Effect::LaneS16(S16Effect::ArtifactCopyExileOthers(_))
            if slot =>
        {
            Some(Means::Slot)
        }
        Effect::LaneLpF(LpFEffect::FirionCopy) | Effect::LaneLpPb(LpPbEffect::TokenCopyOfExtraRobot) => {
            Some(Means::Extra)
        }
        // Not a card or a creature that died: those abilities trigger once it has left. `Never` is
        // Theoretical Duplication's, a delayed one.
        Effect::LaneW3cC(W3cCEffect::Tokens(c))
            if c.of == W3cObjs::Extra
                && !c.lki
                && matches!(
                    when,
                    Some(When::Never | When::W3cC(W3cWhen::Enters(_) | W3cWhen::HitsAPlayer(_)))
                ) =>
        {
            Some(Means::Extra)
        }
        Effect::TappedTokenCopiesOfBatch | Effect::TokenCopyOfOneFromGraveyardBatch => Some(Means::Batch),
        _ => None,
    })
}

/// Where a waiting ability is.
#[derive(Clone, Copy, Debug)]
enum Waits {
    Triggered(usize),
    OnStack(usize),
    Resolving,
}

impl Game {
    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn w4c_lastcopy_note_def(&mut self, def: usize) {
        if self.w4c_lastcopy.on {
            return;
        }
        let d = &self.defs[def];
        self.w4c_lastcopy.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers
                .iter()
                .any(|t| means(&t.ability, Some(t.when)).is_some())
        });
    }

    /// Whether a copy of `id` can be made: it's on the battlefield, or stands in for one that was.
    pub(super) fn w4c_lastcopy_there(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield || self.w4c_lastcopy.stands.iter().any(|s| s.1 == id)
    }

    fn w4c_lastcopy_means(&self, item: &StackItem) -> Option<Means> {
        let StackKind::Trigger(n) = item.kind else {
            return None;
        };
        // The ability as it triggered: its source may have been a copy, and left (`ability_of`).
        let when = self.def_of(item.source).triggers.get(n).map(|t| t.when);
        means(self.ability_of(item), when)
    }

    /// `id` is about to leave the battlefield: every ability that will copy it gets its stand-in.
    pub(super) fn w4c_lastcopy_leaves(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let waiting = self
            .triggered
            .iter()
            .enumerate()
            .map(|(i, t)| (Waits::Triggered(i), t))
            .chain(self.items.iter().enumerate().map(|(i, t)| (Waits::OnStack(i), t)))
            .chain(self.resolving.iter().map(|r| (Waits::Resolving, &r.item)));
        let hits: Vec<(Waits, Means)> = waiting
            .filter_map(|(w, t)| {
                let m = self.w4c_lastcopy_means(t)?;
                let it = match m {
                    Means::Slot => t.targets.contains(&Chosen::Object(id, zcc)),
                    Means::Extra => t.extra == Some(id),
                    Means::Batch => self.token_batch(t).contains(&(id, zcc)),
                };
                it.then_some((w, m))
            })
            .collect();
        for (w, m) in hits {
            let mut item = match w {
                Waits::Triggered(i) => self.triggered[i].clone(),
                Waits::OnStack(i) => self.items[i].clone(),
                Waits::Resolving => match &self.resolving {
                    Some(r) => r.item.clone(),
                    None => continue,
                },
            };
            self.w4c_lastcopy_swap(&mut item, m, id);
            match w {
                Waits::Triggered(i) => self.triggered[i] = item,
                Waits::OnStack(i) => self.items[i] = item,
                Waits::Resolving => {
                    if let Some(r) = self.resolving.as_mut() {
                        r.item = item;
                    }
                }
            }
        }
    }

    /// `item` means a stand-in of `id` from now on, not `id`.
    fn w4c_lastcopy_swap(&mut self, item: &mut StackItem, m: Means, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let s = self.w4c_lastcopy_stand_in(item, id);
        match m {
            Means::Slot => {
                for t in &mut item.targets {
                    if *t == Chosen::Object(id, zcc) {
                        *t = Chosen::Object(s, zcc);
                    }
                }
            }
            Means::Extra => {
                item.extra = Some(s);
                // "That creature's controller": its last one (Bramble Sovereign).
                let whose = |e: &Effect| matches!(e, Effect::LaneW3cC(W3cCEffect::Tokens(c)) if c.who == W3cWho::ExtrasController);
                if self.ability_of(item).effects.iter().any(whose) {
                    item.about = Some(self.obj(id).controller);
                }
            }
            Means::Batch => {
                let StackKind::Trigger(n) = item.kind else {
                    return; // `means` was asked about a trigger
                };
                let batch = self
                    .token_enter_batches
                    .iter_mut()
                    .rev()
                    .find(|b| b.0 == item.source && b.1 == n && b.2 == item.controller);
                for e in batch.into_iter().flat_map(|b| b.3.iter_mut()) {
                    if *e == (id, zcc) {
                        *e = (s, zcc);
                    }
                }
            }
        }
    }

    /// A new object that is what the permanent `id` is now, for `item` to copy.
    fn w4c_lastcopy_stand_in(&mut self, item: &StackItem, id: ObjId) -> ObjId {
        // What `item` asks about its type as it resolves, answered now: a type it was only given
        // (Maskwood Nexus) is none of its copiable values.
        let mut given: Vec<&'static str> = Vec::new();
        let mut every = false;
        for e in self.ability_of(item).effects.iter() {
            match *e {
                Effect::TokenCopyOfSlotNonlegendaryIfSubtype { subtype, .. }
                | Effect::TokenCopyOfSlot {
                    subtype: Some(subtype),
                    ..
                } if self.has_subtype(id, subtype) => given.push(subtype),
                Effect::CopyIfChosenTypeExileAtEnd(_) => {
                    let chosen = self.obj(item.source).chosen_type.as_ref();
                    every |= chosen.is_some_and(|t| self.has_subtype(id, t));
                }
                _ => {}
            }
        }
        // Its copiable values (CR 707.2): the copy effects it's under and their exceptions, or the
        // 2/2 with no name it is face down. The form covers whatever card is under it then, so a
        // public one is: the ability's source.
        let (mut def, form) = self.w3cc_copy_of(id, false, false, None, None);
        let face_down = self.obj(id).face_down;
        if face_down {
            def = self.obj(item.source).def;
        }
        let was = self.obj(id).clone();
        let s = self.add_card(was.owner, def, Zone::Gone);
        let o = self.obj_mut(s);
        *o = Object {
            id: s,
            def,
            zone: Zone::Gone,
            copy_token: true,
            card_copy: false,
            printed_def: None,
            tapped: false,
            damage: 0,
            counters: 0,
            attached_to: None,
            paired_with: None,
            hideaway: None,
            linked_card: None,
            playable: None,
            commander_choice_pending: false,
            ..was
        };
        o.extra_subtypes.extend(given);
        o.copy_changeling |= every;
        o.w3cc.form = form;
        if face_down {
            o.face_down = false;
            o.transformed = false;
        }
        let turn = self.turn;
        self.w4c_lastcopy.stands.retain(|e| e.0 == turn);
        self.w4c_lastcopy.stands.push((turn, s));
        s
    }

    /// `item` starts to resolve. What it copies is no target: only its having left without a
    /// stand-in could stop it (CR 608.2b).
    pub(super) fn w4c_lastcopy_resolves(&mut self, item: &mut StackItem, legal: &mut [bool]) {
        if !self.w4c_lastcopy.on {
            return;
        }
        let Some(m) = self.w4c_lastcopy_means(item) else {
            return;
        };
        match m {
            Means::Slot => {
                for n in 0..item.targets.len() {
                    let that = self.ability_of(item).targets.get(n).is_some_and(|f| f.triggering);
                    let Chosen::Object(id, zcc) = item.targets[n] else {
                        continue;
                    };
                    if !that || self.obj(id).zcc != zcc || !self.w4c_lastcopy_there(id) {
                        continue;
                    }
                    // Phased out, it's treated as though it doesn't exist (CR 702.26b).
                    if self.obj(id).face_down || self.phased_out_now(id) {
                        self.w4c_lastcopy_swap(item, m, id);
                    }
                    legal[n] = true;
                }
            }
            Means::Extra => {
                let hidden = |&x: &ObjId| self.obj(x).zone == Zone::Battlefield && self.obj(x).face_down;
                if let Some(id) = item.extra.filter(hidden) {
                    self.w4c_lastcopy_swap(item, m, id);
                }
            }
            Means::Batch => {
                let hidden: Vec<ObjId> = self
                    .token_batch(item)
                    .into_iter()
                    .filter(|&(x, z)| {
                        let o = self.obj(x);
                        o.zone == Zone::Battlefield && o.zcc == z && o.face_down
                    })
                    .map(|e| e.0)
                    .collect();
                for id in hidden {
                    self.w4c_lastcopy_swap(item, m, id);
                }
            }
        }
    }
}
