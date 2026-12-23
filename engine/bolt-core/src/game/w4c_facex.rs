//! Push 4 core, lane facex: cards exiled face down that someone may look at and play later, and
//! two ways to cast spells as though they had flash. Tests: bolt-cards/tests/w4_c_facex.rs.
//!
//! - **Who may look** is `w4bugs_exiled_face_down`'s (game/w4c_bugs.rs, CR 406.3): the player who
//!   looked, or whoever controls the permanent. For the cards that say so (hideaway, CR 702.75a;
//!   Kheru Mind-Eater), a player who has controlled the permanent may go on looking after it changes
//!   controller ([`Game::w4fx_note_lookers`]).
//! - **Who may play them** is lane E's (game/w3c_e.rs): permissions, windows, and the plain way for
//!   "cards exiled with this creature". "For as long as this remains on the battlefield" is this
//!   module's [`There`]: the permission ends as the permanent leaves.
//! - **A choice of a hidden card** opens the secret record (game/mp_md.rs) and closes it without a
//!   reveal, so that no log can name the card.
//!
//! Every hook in game.rs is behind [`W4cFacexState::on`], set once a card with [`W4cFacexExt`] is in
//! the game or one of this lane's effects resolves.

use super::w3c_e::{W3cECards, W3cEMana, W3cEPlay, W3cEUntil};
use super::*;

/// What a card of this lane has besides its abilities (`ManaExt::w4c_facex`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cFacexExt {
    /// "You may cast creature spells as though they had flash." (Vivien, Champion of the Wilds)
    pub creature_flash: bool,
}

/// This lane's effects ([`Effect::LaneW4cFacex`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFacexEffect {
    /// Intet: exile the top card of your library face down. You may look at it for as long as it
    /// remains exiled, and play it free for as long as the source remains on the battlefield.
    ExileTopFreeWhileThere,
    /// Lobelia: exile the top card of each opponent's library face down, "exiled with" the source.
    /// Only you may look at them.
    ExileOpponentsTops,
    /// Hideaway `n` (CR 702.75a).
    Hideaway(u8),
    /// Smuggler's Buggy: you may cast the exiled card free. If you do, return the source to its
    /// owner's hand.
    CastHiddenThenReturn,
    /// Kheru: the damaged player exiles a card from their hand face down, "exiled with" the source.
    DamagedPlayerHidesCard,
    /// Progenitor's Icon: the next spell of the chosen type you cast this turn can be cast as though
    /// it had flash.
    NextOfTypeHasFlash,
    /// Vivien: the creature in `slot` gains `keywords` until your next turn.
    SlotUntilYourNextTurn { slot: u8, keywords: Keywords },
    /// Vivien: look at the top `n` cards of your library. Exile one face down and put the rest on
    /// the bottom in any order. You may cast it for as long as it remains exiled if it's a creature
    /// spell.
    ExileOneOfTop(u8),
    /// Ethereal Valkyrie: exile a card from your hand face down. It becomes foretold, for its mana
    /// cost reduced by {2}.
    ForetellFromHand,
    /// Yuna's Decision: you may put a creature card and/or a land card from your hand onto the
    /// battlefield.
    CreatureAndLandFromHand,
}

/// What this lane's `Decision::LpPbAsk` is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4fxWhy {
    /// `Pick` the card to hide away (looked at from the top of a library).
    HideAway,
    /// `Pick` the card from your hand to exile face down (Kheru).
    HideFromHand,
    /// `Pick` the card to exile face down (Vivien).
    ExileOneOfTop,
    /// `Pick` the card from your hand that becomes foretold (Ethereal Valkyrie).
    Foretell,
    /// `Pick` a creature card to put onto the battlefield, or `No`.
    PutCreature,
    /// `Pick` a land card to put onto the battlefield, or `No`.
    PutLand,
}

/// The choice being made.
#[derive(Clone, Debug)]
struct Ask {
    player: PlayerId,
    source: (ObjId, u32),
    cards: Vec<ObjId>,
    /// The creature card already chosen (Yuna's Decision).
    creature: Option<ObjId>,
}

/// A permission that lasts while its source remains on the battlefield.
#[derive(Clone, Copy, Debug)]
struct There {
    source: (ObjId, u32),
    card: (ObjId, u32),
    player: PlayerId,
}

/// Lane facex's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFacexState {
    pub on: bool,
    ask: Option<Ask>,
    there: Vec<There>,
    /// Permanents whose every controller may go on looking at the cards they exiled.
    keep: Vec<(ObjId, u32)>,
    /// The window for a hidden card is open: its source, and the cards it offers.
    offered: Option<((ObjId, u32), Vec<(ObjId, u32)>)>,
    /// Progenitor's Icon: (player, turn, creature type).
    flash_next: Vec<(PlayerId, u32, String)>,
    /// Cards foretold from a hand by Ethereal Valkyrie.
    foretold: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn w4fx_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4fx.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_facex != W4cFacexExt::default());
    }

    pub(super) fn w4fx_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFacexEffect) {
        self.w4fx.on = true;
        let (p, src) = (item.controller, item.source);
        let source = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
        match e {
            W4cFacexEffect::ExileTopFreeWhileThere => {
                let Some(&c) = self.w3ce_exile_tops(&[p]).first() else {
                    return;
                };
                self.w4bugs_exiled_face_down(c, Some(p), None);
                if self.w4fx_there(source) {
                    let play = W3cEPlay::play(W3cEUntil::WhileExiled).mana(W3cEMana::Free);
                    self.w3ce_allow(p, &[c], play);
                    let card = (c, self.obj(c).zcc);
                    self.w4fx.there.push(There {
                        source,
                        card,
                        player: p,
                    });
                }
            }
            W4cFacexEffect::ExileOpponentsTops => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                for c in self.w3ce_exile_tops(&opponents) {
                    self.w4bugs_exiled_face_down(c, Some(p), None);
                    self.w4fx_link(source, c);
                }
            }
            W4cFacexEffect::Hideaway(n) => {
                let cards = self.w4fx_top(p, n);
                self.w4fx_choose(p, source, W4fxWhy::HideAway, cards);
            }
            W4cFacexEffect::CastHiddenThenReturn => {
                let cards: Vec<ObjId> = self
                    .exiled_with
                    .iter()
                    .filter(|e| (e.0, e.1) == source)
                    .map(|e| (e.2, e.3))
                    .filter(|&(c, z)| {
                        let o = self.obj(c);
                        (o.zone, o.zcc) == (Zone::Exile, z) && !self.def_of(c).types.land
                    })
                    .map(|e| e.0)
                    .collect();
                if cards.is_empty() {
                    return;
                }
                let offered = cards.iter().map(|&c| (c, self.obj(c).zcc)).collect();
                self.w4fx.offered = Some((source, offered));
                self.w3ce_offer(p, source, cards, Vec::new());
            }
            W4cFacexEffect::DamagedPlayerHidesCard => {
                let q = self.damaged_player(item);
                let hand = self.players[q].hand.clone();
                self.w4fx_choose(q, source, W4fxWhy::HideFromHand, hand);
            }
            W4cFacexEffect::NextOfTypeHasFlash => {
                let o = self.obj(src);
                let chosen = if self.w4fx_there(source) {
                    o.chosen_type.clone()
                } else {
                    o.last_chosen_type.clone()
                };
                if let Some(t) = chosen {
                    self.w4fx.flash_next.push((p, self.turn, t));
                }
            }
            W4cFacexEffect::SlotUntilYourNextTurn { slot, keywords } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(c).zcc;
                    self.until_your_next_turn.push((c, zcc, keywords, p));
                }
            }
            W4cFacexEffect::ExileOneOfTop(n) => {
                let cards = self.w4fx_top(p, n);
                self.w4fx_choose(p, source, W4fxWhy::ExileOneOfTop, cards);
            }
            W4cFacexEffect::ForetellFromHand => {
                let hand = self.players[p].hand.clone();
                self.w4fx_choose(p, source, W4fxWhy::Foretell, hand);
            }
            W4cFacexEffect::CreatureAndLandFromHand => {
                let hand = &self.players[p].hand;
                let cards: Vec<ObjId> = hand
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.creature)
                    .collect();
                if cards.is_empty() {
                    self.w4fx_put_land(p, source, None);
                } else {
                    self.w4fx_ask(p, source, W4fxWhy::PutCreature, cards, None);
                }
            }
        }
    }

    /// Whether `source` is still the permanent it was.
    fn w4fx_there(&self, source: (ObjId, u32)) -> bool {
        let o = self.obj(source.0);
        (o.zone, o.zcc) == (Zone::Battlefield, source.1)
    }

    /// `c` was exiled with `source` (unless it went elsewhere: a commander).
    fn w4fx_link(&mut self, source: (ObjId, u32), c: ObjId) {
        if self.obj(c).zone == Zone::Exile {
            let zcc = self.obj(c).zcc;
            self.exiled_with.push((source.0, source.1, c, zcc));
        }
    }

    /// The top `n` cards of `p`'s library, the top one first.
    fn w4fx_top(&self, p: PlayerId, n: u8) -> Vec<ObjId> {
        let library = self.players[p].library.iter().rev();
        library.take(n as usize).copied().collect()
    }

    // ----- Choices -----

    fn w4fx_ask(
        &mut self,
        player: PlayerId,
        source: (ObjId, u32),
        why: W4fxWhy,
        cards: Vec<ObjId>,
        creature: Option<ObjId>,
    ) {
        self.w4fx.ask = Some(Ask {
            player,
            source,
            cards,
            creature,
        });
        let why = LpPbWhy::W4cFacex(why);
        let source = source.0;
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// `p` chooses one of `cards` to exile face down, in secret; one card alone needs no choice.
    fn w4fx_choose(&mut self, p: PlayerId, source: (ObjId, u32), why: W4fxWhy, cards: Vec<ObjId>) {
        if self.has_left(p) {
            return;
        }
        match cards.as_slice() {
            [] => {}
            &[c] => self.w4fx_exile(p, source, why, c, &[c]),
            _ => {
                self.mpmd_open(source.0, vec![p]);
                self.w4fx_ask(p, source, why, cards, None);
            }
        }
    }

    /// The legal answers to this lane's choices.
    pub(super) fn w4fx_legal(&self, why: W4fxWhy) -> Vec<Action> {
        let cards = self.w4fx.ask.iter().flat_map(|k| k.cards.iter().copied());
        let mut v: Vec<Action> = cards.map(Action::Pick).collect();
        if matches!(why, W4fxWhy::PutCreature | W4fxWhy::PutLand) {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4fx_decide(&mut self, why: W4fxWhy, a: Action) {
        let Some(k) = self.w4fx.ask.take() else {
            return;
        };
        let picked = match a {
            Action::Pick(c) => Some(c),
            _ => None,
        };
        match why {
            W4fxWhy::PutCreature => self.w4fx_put_land(k.player, k.source, picked),
            W4fxWhy::PutLand => self.w4fx_put(k.player, k.creature, picked),
            _ => {
                self.mpmd_close(); // the choice stays secret
                if let Some(c) = picked {
                    self.w4fx_exile(k.player, k.source, why, c, &k.cards);
                }
            }
        }
    }

    /// `p` exiles `c` face down, chosen from `cards`; the rest of a library's go where they go.
    fn w4fx_exile(&mut self, p: PlayerId, source: (ObjId, u32), why: W4fxWhy, c: ObjId, cards: &[ObjId]) {
        self.move_to(c, Zone::Exile);
        let rest: Vec<ObjId> = cards.iter().copied().filter(|&x| x != c).collect();
        let by = self.w4fx_there(source).then_some(source.0);
        match why {
            W4fxWhy::HideAway | W4fxWhy::HideFromHand => {
                // Whoever hides a card from the top of their library has seen it. A player who
                // exiles one from their hand isn't told they may look at it.
                let looker = Some(p).filter(|_| why == W4fxWhy::HideAway);
                self.w4bugs_exiled_face_down(c, looker, by);
                self.w4fx_link(source, c);
                if by.is_some() && !self.w4fx.keep.contains(&source) {
                    self.w4fx.keep.push(source);
                }
                if why == W4fxWhy::HideAway {
                    self.put_among_rest(p, rest, false); // the bottom, in a random order
                }
            }
            W4fxWhy::ExileOneOfTop => {
                self.w4bugs_exiled_face_down(c, Some(p), None);
                let play = W3cEPlay::cast(W3cEUntil::WhileExiled).only(W3cECards::Creature);
                self.w3ce_allow(p, &[c], play);
                self.bottom_in_order(p, rest);
            }
            W4fxWhy::Foretell => {
                self.w4bugs_exiled_face_down(c, Some(p), None);
                if self.obj(c).zone != Zone::Exile {
                    return;
                }
                let card = (c, self.obj(c).zcc);
                // Castable from the next turn on (`ready_foretold`), for its mana cost less {2}
                // (`lpdk_granted_foretell_cost`, which this flag turns on). A land isn't cast.
                self.foretold.retain(|e| e.0 != c);
                self.foretold.push(card);
                self.lpdk.foretell_grant_seen = true;
                self.obj_mut(c).playable_cast_only = true;
                self.w4fx.foretold.push(card);
            }
            W4fxWhy::PutCreature | W4fxWhy::PutLand => {}
        }
    }

    /// Yuna's Decision: the creature card is chosen (or none); now the land card, if there is one.
    fn w4fx_put_land(&mut self, p: PlayerId, source: (ObjId, u32), creature: Option<ObjId>) {
        let hand = &self.players[p].hand;
        let cards: Vec<ObjId> = hand
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.land && Some(c) != creature)
            .collect();
        if cards.is_empty() {
            self.w4fx_put(p, creature, None);
        } else {
            self.w4fx_ask(p, source, W4fxWhy::PutLand, cards, creature);
        }
    }

    fn w4fx_put(&mut self, p: PlayerId, creature: Option<ObjId>, land: Option<ObjId>) {
        for c in creature.into_iter().chain(land) {
            self.move_to_under(c, p);
        }
    }

    // ----- Hooks (game.rs) -----

    /// A permanent left the battlefield: what lasted while it remained there is over.
    pub(super) fn w4fx_left_battlefield(&mut self, id: ObjId, zcc: u32) {
        let (over, there): (Vec<There>, Vec<There>) = std::mem::take(&mut self.w4fx.there)
            .into_iter()
            .partition(|e| e.source == (id, zcc));
        self.w4fx.there = there;
        for e in over {
            self.w3ce_revoke(e.player, e.card.0, e.card.1);
        }
    }

    /// Before a player gets priority: whoever controls a permanent that hid cards may look at them
    /// from now on, even after losing control of it.
    pub(super) fn w4fx_note_lookers(&mut self) {
        if self.w4fx.keep.is_empty() {
            return;
        }
        let known = &self.w4bugs.face_down;
        let mut new = Vec::new();
        for e in known {
            let Some(by) = e.by.filter(|by| self.w4fx.keep.contains(by)) else {
                continue;
            };
            if !self.w4fx_there(by) || self.obj(e.card).zcc != e.zcc {
                continue;
            }
            let looker = Some(self.obj(by.0).controller);
            let same = |k: &w4c_bugs::FaceDownExile| (k.card, k.zcc, k.looker) == (e.card, e.zcc, looker);
            if !known.iter().any(same) {
                new.push(w4c_bugs::FaceDownExile {
                    looker,
                    by: None,
                    ..*e
                });
            }
        }
        self.w4bugs.face_down.extend(new);
    }

    /// The window for a hidden card is closed: if the card was cast (it's on the stack), its source
    /// goes back to its owner's hand.
    pub(super) fn w4fx_window_closed(&mut self) {
        let Some((source, cards)) = self.w4fx.offered.take() else {
            return;
        };
        let cast = cards.iter().any(|&(c, z)| {
            let o = self.obj(c);
            (o.zone, o.zcc) == (Zone::Stack, z + 1)
        });
        if cast && self.w4fx_there(source) {
            self.move_to(source.0, Zone::Hand);
        }
    }

    /// Whether `p` may cast `c` as though it had flash.
    pub(super) fn w4fx_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let next = self.w4fx.flash_next.iter();
        next.filter(|e| (e.0, e.1) == (p, self.turn))
            .any(|e| self.has_subtype(c, &e.2))
            || (self.def_of(c).types.creature
                && self
                    .permanents(p)
                    .any(|x| self.def_of(x).mana_ext.w4c_facex.creature_flash && !self.lost_abilities(x)))
    }

    /// `p` cast `card`: it was the next spell of its creature types.
    pub(super) fn w4fx_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.w4fx.flash_next.is_empty() {
            return;
        }
        let turn = self.turn;
        let mut waiting = std::mem::take(&mut self.w4fx.flash_next);
        let face_down = self.obj(card).face_down; // no creature types (CR 708.2)
        waiting.retain(|e| e.1 == turn && (e.0 != p || face_down || !self.has_subtype(card, &e.2)));
        self.w4fx.flash_next = waiting;
    }

    /// Whether `c`, in exile, was foretold from a hand by Ethereal Valkyrie.
    pub(super) fn w4fx_foretold(&self, c: ObjId) -> bool {
        let o = self.obj(c);
        o.zone == Zone::Exile && self.w4fx.foretold.contains(&(c, o.zcc))
    }

    /// Whether `c`, foretold that way and in exile or a spell cast from there, has a printed foretell
    /// cost too. Cast plainly it costs that one; `Action::CastAlternative` is the other one.
    fn w4fx_two_foretell_costs(&self, c: ObjId) -> bool {
        let (d, zcc) = (self.def_of(c), self.obj(c).zcc);
        let ours = |e: &(ObjId, u32)| e.0 == c && (e.1 == zcc || e.1 + 1 == zcc);
        d.mana_ext.foretell.is_some()
            && d.cost.x == 0
            && self.foretold_cast(c)
            && self.w4fx.foretold.iter().any(ours)
    }

    /// The cost of `c` cast that way: its mana cost reduced by {2} (generic mana only).
    pub(super) fn w4fx_foretell_cost(&self, c: ObjId) -> Option<ManaCost> {
        if !self.w4fx_two_foretell_costs(c) {
            return None;
        }
        let mut cost = self.def_of(c).cost;
        cost.generic = cost.generic.saturating_sub(2);
        Some(cost)
    }

    /// The ways to cast `c`, if it was foretold that way: no other alternative cost applies (CR
    /// 118.9a), but it may have a second foretell cost.
    pub(super) fn w4fx_cast_modes(&self, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        if !self.w4fx_foretold(c) {
            return;
        }
        v.retain(|(a, _)| !matches!(a, Action::CastAlternative(_)));
        if !v.is_empty() && self.w4fx_two_foretell_costs(c) {
            let mode = CastMode {
                alt: true,
                ..CastMode::default()
            };
            v.push((Action::CastAlternative(c), mode));
        }
    }

    /// A card foretold that way is cast for its foretell cost, not as its Adventure or Omen.
    pub(super) fn w4fx_filter(&self, v: &mut Vec<Action>) {
        if self.w4fx.foretold.is_empty() {
            return;
        }
        v.retain(|a| match *a {
            Action::CastOmen(c) => !self.w4fx_foretold(c),
            _ => true,
        });
    }
}
