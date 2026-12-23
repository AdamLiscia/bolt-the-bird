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
//! - **Other halves and faces** of these cards are lane freecast's (game/w4c_freecast.rs): each place that
//!   exiles a card says what it may be cast as.
//!
//! Every hook in game.rs is behind [`W4cFacexState::on`], set once a card with [`W4cFacexExt`] is in
//! the game or one of this lane's effects resolves.

use super::w3c_e::{W3cEMana, W3cEPlay, W3cEUntil};
use super::w4c_freecast::FreeLimit;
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
    /// Lobelia: until end of turn, you may play a card exiled with the source free. A player who may not
    /// look at the cards doesn't choose by name: it's one of them at random (CR 406.4).
    PlayOneExiledWith,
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
    /// Cards Vivien exiled, castable "if it's a creature spell". The permission is given for any card,
    /// so that it doesn't tell the others (or a bot's search) which kind it is.
    creature_only: Vec<(ObjId, u32)>,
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
            W4cFacexEffect::PlayOneExiledWith => {
                let cards = self.w4fx_exiled_with(source);
                let (mut may, unseen): (Vec<ObjId>, Vec<ObjId>) =
                    cards.into_iter().partition(|&c| self.w4bugs_may_look(p, c));
                match unseen.len() {
                    0 => {}
                    1 => may.push(unseen[0]),
                    n => may.push(unseen[self.rng.below(n)]),
                }
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn);
                self.w3ce_allow(p, &may, play.mana(W3cEMana::Free).one());
            }
            W4cFacexEffect::CastHiddenThenReturn => {
                let mut cards = self.w4fx_exiled_with(source);
                cards.retain(|&c| self.w4fc_any(c, FreeLimit::ANY)); // some half or face is a spell
                if cards.is_empty() {
                    return;
                }
                let offered = cards.iter().map(|&c| (c, self.obj(c).zcc)).collect();
                self.w4fx.offered = Some((source, offered));
                // "The exiled card" is each of them, if hideaway triggered twice (CR 607.3).
                let several = cards.len() > 1;
                self.w3ce_offer(p, source, cards, Vec::new());
                if several {
                    self.free_casts_one = false;
                }
            }
            W4cFacexEffect::DamagedPlayerHidesCard => {
                let q = self.damaged_player(item);
                let hand = self.players[q].hand.clone();
                self.w4fx_choose(q, source, W4fxWhy::HideFromHand, hand);
            }
            W4cFacexEffect::NextOfTypeHasFlash => {
                let o = self.obj(src);
                let chosen = if self.w4fx_same(source) {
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
                if self.w4fx_hand(p, W4fxWhy::PutCreature, None).is_empty() {
                    self.w4fx_put_land(p, source, None);
                } else {
                    self.w4fx_ask(p, source, W4fxWhy::PutCreature, Vec::new(), None);
                }
            }
        }
    }

    /// Whether `source` is still the permanent it was, phased in or not.
    fn w4fx_same(&self, source: (ObjId, u32)) -> bool {
        let o = self.obj(source.0);
        (o.zone, o.zcc) == (Zone::Battlefield, source.1)
    }

    /// Whether it is, and phased in: treated as though it exists (CR 702.26b).
    fn w4fx_there(&self, source: (ObjId, u32)) -> bool {
        self.w4fx_same(source) && !self.phased_out_now(source.0)
    }

    /// The cards exiled with `source` that are still there.
    fn w4fx_exiled_with(&self, source: (ObjId, u32)) -> Vec<ObjId> {
        let linked = self.exiled_with.iter().filter(|e| (e.0, e.1) == source);
        let mut v = Vec::new();
        for &(_, _, c, zcc) in linked {
            let o = self.obj(c);
            if (o.zone, o.zcc) == (Zone::Exile, zcc) && !v.contains(&c) {
                v.push(c);
            }
        }
        v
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
        let Some(k) = self.w4fx.ask.as_ref() else {
            return Vec::new();
        };
        if matches!(why, W4fxWhy::PutCreature | W4fxWhy::PutLand) {
            // From the hand as it is: a bot's search may have dealt that player another one.
            let cards = self.w4fx_hand(k.player, why, k.creature);
            return cards.into_iter().map(Action::Pick).chain([Action::No]).collect();
        }
        k.cards.iter().copied().map(Action::Pick).collect()
    }

    /// Yuna's Decision: the creature cards in `p`'s hand, or the land cards but for the creature card
    /// already chosen.
    fn w4fx_hand(&self, p: PlayerId, why: W4fxWhy, creature: Option<ObjId>) -> Vec<ObjId> {
        let fits = |c: ObjId| {
            let t = self.def_of(c).types;
            if why == W4fxWhy::PutCreature {
                t.creature
            } else {
                t.land && Some(c) != creature
            }
        };
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| fits(c)).collect()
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
        let by = self.w4fx_same(source).then_some(source.0);
        match why {
            W4fxWhy::HideAway | W4fxWhy::HideFromHand => {
                // Whoever hides a card from the top of their library has seen it. A player who
                // exiles one from their hand isn't told they may look at it.
                let looker = Some(p).filter(|_| why == W4fxWhy::HideAway);
                self.w4bugs_exiled_face_down(c, looker, by);
                self.w4fx_link(source, c);
                self.w4fc_allow(&[c], FreeLimit::ANY); // Kheru: any half or face
                if by.is_some() && !self.w4fx.keep.contains(&source) {
                    self.w4fx.keep.push(source);
                }
                if why == W4fxWhy::HideAway {
                    self.put_among_rest(p, rest, false); // the bottom, in a random order
                }
            }
            W4fxWhy::ExileOneOfTop => {
                self.w4bugs_exiled_face_down(c, Some(p), None);
                if self.obj(c).zone == Zone::Exile {
                    let card = (c, self.obj(c).zcc);
                    self.w4fx.creature_only.push(card); // see `w4fx_filter`
                }
                self.w3ce_allow(p, &[c], W3cEPlay::play(W3cEUntil::WhileExiled));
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
                self.w4fc_allow(&[c], FreeLimit::ANY); // whichever half or face, for its own cost less {2}
                self.w4fx.foretold.push(card);
            }
            W4fxWhy::PutCreature | W4fxWhy::PutLand => {}
        }
    }

    /// Yuna's Decision: the creature card is chosen (or none); now the land card, if there is one.
    fn w4fx_put_land(&mut self, p: PlayerId, source: (ObjId, u32), creature: Option<ObjId>) {
        if self.w4fx_hand(p, W4fxWhy::PutLand, creature).is_empty() {
            self.w4fx_put(p, creature, None);
        } else {
            self.w4fx_ask(p, source, W4fxWhy::PutLand, Vec::new(), creature);
        }
    }

    fn w4fx_put(&mut self, p: PlayerId, creature: Option<ObjId>, land: Option<ObjId>) {
        // Looked at again: in a bot's search the card may have become another since it was chosen.
        let creature = creature.filter(|c| self.w4fx_hand(p, W4fxWhy::PutCreature, None).contains(c));
        for c in creature.into_iter().chain(land) {
            self.move_to_under(c, p);
        }
    }

    // ----- Hooks (game.rs) -----

    /// These players left the game (CR 800.4a): a choice one of them was making is over, unmade.
    pub(super) fn w4fx_players_left(&mut self, who: &[PlayerId]) {
        if let Some(k) = self.w4fx.ask.take_if(|k| who.contains(&k.player)) {
            if self.mpmd_is_open(k.source.0) {
                self.mpmd_close();
            }
        }
    }

    /// A permanent left the battlefield or phased out: what lasted while it remained there is over.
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

    /// `p` cast `card` in this mode: it was the next spell of its creature types. An Adventure, an Omen or
    /// a right half has none, whatever the card is.
    pub(super) fn w4fx_spell_cast(&mut self, p: PlayerId, card: ObjId, mode: Option<u8>) {
        if self.w4fx.flash_next.is_empty() || mode == Some(OMEN_MODE) {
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

    /// Whether `c`, in exile or a spell cast from there, was foretold that way.
    pub(super) fn w4fx_from_hand(&self, c: ObjId) -> bool {
        let zcc = self.obj(c).zcc;
        let ours = |e: &(ObjId, u32)| e.0 == c && (e.1 == zcc || e.1 + 1 == zcc);
        self.foretold_cast(c) && self.w4fx.foretold.iter().any(ours)
    }

    /// Whether `c`, foretold that way, has a printed foretell cost too. Cast plainly it costs that one;
    /// `Action::CastAlternative` is the other one.
    fn w4fx_two_foretell_costs(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.mana_ext.foretell.is_some() && d.cost.x == 0 && self.w4fx_from_hand(c)
    }

    /// Whether casting `c` with `x` (`Action::CastWith`) pays an alternative cost: a card exiled from a
    /// hand or a creature sacrificed rather than the mana cost (Force of Will, Solitude, Flare of
    /// Malice), or energy (Nissa, Worldsoul Speaker), as `spell_cost` has it. Every other
    /// `CastWith` pays an additional cost.
    pub(super) fn w4fx_paid_with(&self, c: ObjId, x: ObjId) -> bool {
        let d = self.def_of(c);
        d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some()
            || (d.extra_cost.is_none() && d.types.is_permanent() && self.def_of(x).permanents_for_energy > 0)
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
        v.retain(|(a, _)| match *a {
            Action::CastAlternative(_) => false,
            Action::CastWith(_, x) => !self.w4fx_paid_with(c, x),
            _ => true,
        });
        if !v.is_empty() && self.w4fx_two_foretell_costs(c) {
            let mode = CastMode {
                alt: true,
                ..CastMode::default()
            };
            v.push((Action::CastAlternative(c), mode));
        }
    }

    /// A card Vivien exiled is cast only as a creature spell: not played as a land, not its Adventure, not bestowed (an Aura,
    /// CR 702.103d), whatever the card is.
    pub(super) fn w4fx_filter(&self, v: &mut Vec<Action>) {
        if self.w4fx.creature_only.is_empty() {
            return;
        }
        let only = |c: ObjId| self.w4fx.creature_only.contains(&(c, self.obj(c).zcc));
        v.retain(|a| match *a {
            Action::PlayLand(c) | Action::CastOmen(c) => !only(c),
            Action::CastModal(c, 1) if only(c) && self.casts_back_face(c) => {
                let back = self.def_of(c).back.as_ref();
                back.is_some_and(|b| b.types.creature)
            }
            Action::CastAlternative(c) if only(c) => {
                let d = self.def_of(c);
                d.types.creature && !d.mana_ext.bestow
            }
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastX(c, _)
            | Action::CastModal(c, _) => !only(c) || self.def_of(c).types.creature,
            _ => true,
        });
    }
}
