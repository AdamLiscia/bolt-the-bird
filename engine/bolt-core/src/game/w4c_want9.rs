//! Push 4 core, lane want9: a waterbend cost as a spell's optional additional cost (Spirit Water
//! Revival), playing cards from the top of your library for life until end of turn (Gwenom,
//! Remorseless), the top card offered once each turn and left there (Planetarium of Wan Shi Tong), "mills
//! that many cards plus four" (The Water Crystal), 2 to the X cards (Mathemagics), "whenever you play a
//! land from anywhere other than your hand" (Shadow of the Goblin), and small effects of the lane's other
//! cards. Scripts in bolt-cards/src/scripts/w4_c_want9.rs, tests in bolt-cards/tests/w4_c_want9.rs.
//!
//! Questions are `Decision::LpPbAsk` with [`LpPbWhy::W4cWant9`]. Every hook looks at a gate only a card
//! of this lane sets, at state only its effects set, or at [`W4cWant9Ext`], so other games run as before.
//!
//! # Rules
//! - Waterbend (CR 701.67b): only the generic mana of the waterbend cost can be paid by tapping, so at
//!   most N permanents, whatever else the spell costs. What to tap is asked once the spell is on the
//!   stack, before mana is paid, and only taps that leave the cost payable are offered. The additional
//!   cost uses the engine's kicker (`Action::CastKicked`), but it isn't kicker: no "kicked" triggers.
//! - The top card of a library is seen only by the player who may look at it: `Game::determinize` keeps
//!   it for that player and redeals it for the others ([`Game::w4cw9_pinned`]).
//!
//! # Caps
//! - Mathemagics draws at most one card more than all libraries hold together: enough to draw a library
//!   out and lose for it, however draws are redirected.
//! - Gwenom, as Bolas's Citadel: if another ability lets the same card be cast from the top for its own cost
//!   too, a cast that can be for life is; which one isn't asked (bugs45 asks it for the Citadel).
//! - The Water Crystal beside Bruvac the Grandiloquent: doubled first, then plus four. The player who
//!   mills should choose the order (CR 616.1).

use super::w3c_e::{W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen};
use super::*;

/// Lane want9's effects ([`Effect::LaneW4cWant9`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant9Effect {
    /// "Target player draws 2ˣ cards."
    DrawTwoToX { slot: u8 },
    /// "Discard a card. If you do, draw a card."
    DiscardThenDraw,
    /// "Target opponent reveals their hand. You choose a noncreature, nonland card from it. That player
    /// discards that card."
    DiscardNoncreatureNonland { slot: u8 },
    /// "Each opponent exiles cards from the top of their library until they exile a nonland card", all of
    /// them exiled with the source.
    OpponentsExileUntilNonland,
    /// "Look at the top card of your library. You may cast that card without paying its mana cost. Do this
    /// only once each turn."
    MayCastTopOnceEachTurn,
    /// "Until end of turn, you may look at the top card of your library any time and you may play cards from
    /// the top of your library. If you cast a spell this way, pay life equal to its mana value rather than
    /// pay its mana cost."
    PlayFromTopForLife,
    /// "Shuffle your graveyard into your library."
    ShuffleGraveyardIntoLibrary,
    /// "That creature [the spell that triggered this] enters with an additional +1/+1 counter on it."
    ThatSpellEntersWithCounter,
    /// "Draw a card if you control the creature with the greatest power or tied for the greatest power."
    DrawIfGreatestPower,
}

/// Lane want9's part of a card ([`crate::card::ManaExt::w4c_want9`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant9Ext {
    /// "As an additional cost to cast this spell, you may waterbend {N}." `CardDef::kicker` is {N}.
    pub waterbend: u8,
    /// "If an opponent would mill one or more cards, they mill that many cards plus N instead."
    pub opponents_mill_plus: u8,
}

/// What `LpPbWhy::W4cWant9` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant9Ask {
    /// `Pick` another artifact or creature to tap for {1} of the waterbend cost; `Yes`: mana pays the
    /// rest.
    Waterbend,
    /// `Pick` the card to discard.
    Discard,
    /// `Pick` the card in the revealed hand to be discarded.
    FromTheirHand,
}

/// A waterbend cost being paid as a spell is cast.
#[derive(Clone, Debug)]
struct Bend {
    item: StackItem,
    chosen: Vec<ObjId>,
    done: bool,
}

/// Lane want9's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant9State {
    /// A card in the game triggers on lands played from anywhere but a hand.
    pub land_seen: bool,
    /// A card in the game triggers on another creature of yours dying and asks about it.
    pub died_seen: bool,
    /// A card in the game adds to what opponents mill.
    pub mill_seen: bool,
    /// The turn in which each player may play cards from the top of their library for life.
    top_turn: [u32; MAX_SEATS],
    /// The player a cast window over the top card of their library is open for.
    top_window: Option<PlayerId>,
    bend: Option<Bend>,
    /// The spell whose waterbend cost was helped with taps: (it, its zone-change count, how many).
    bent: Option<(ObjId, u32, u8)>,
    /// The player whose hand is revealed.
    revealed: Option<PlayerId>,
}

impl Game {
    /// Turns the lane's gates on for a card in the game (`Game::note_def_gates`).
    pub(super) fn w4cw9_note(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w4cw9.mill_seen |= f.mana_ext.w4c_want9.opponents_mill_plus > 0;
            for t in &f.triggers {
                self.w4cw9.land_seen |= t.when == When::W4cWant9YouPlayLandNotFromHand;
                self.w4cw9.died_seen |= t.when == When::W4cWant9AnotherYourCreatureDies;
            }
        }
    }

    pub(super) fn w4cw9_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant9Effect) {
        let p = item.controller;
        match e {
            W4cWant9Effect::DrawTwoToX { slot } => {
                let all: u32 = self.players.iter().map(|q| q.library.len() as u32).sum();
                let n = 2u32.checked_pow(u32::from(item.x)).unwrap_or(u32::MAX);
                let players = self.players_for(item, legal, Who::TargetPlayer(slot));
                let draws = players.into_iter().map(|q| (q, n.min(all + 1))).collect();
                self.draws_with_dredge(draws, false);
            }
            W4cWant9Effect::DiscardThenDraw => match self.players[p].hand[..] {
                [] => {}
                [only] => self.w4cw9_discard_then_draw(p, only),
                _ => self.w4cw9_ask(item.source, p, W4cWant9Ask::Discard),
            },
            W4cWant9Effect::DiscardNoncreatureNonland { slot } => {
                let players = self.players_for(item, legal, Who::TargetPlayer(slot));
                if let Some(q) = players.into_iter().next() {
                    self.w4cw9.revealed = Some(q);
                    if !self.w4cw9_noncreature_nonland(q).is_empty() {
                        self.w4cw9_ask(item.source, p, W4cWant9Ask::FromTheirHand);
                    }
                }
            }
            W4cWant9Effect::OpponentsExileUntilNonland => {
                let source = (item.source, item.source_zcc.unwrap_or(self.obj(item.source).zcc));
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                for q in opponents {
                    while let Some(&c) = self.players[q].library.last() {
                        let nonland = !self.def_of(c).types.land;
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            let zcc = self.obj(c).zcc;
                            self.exiled_with.push((source.0, source.1, c, zcc));
                        }
                        if nonland {
                            break;
                        }
                    }
                }
            }
            W4cWant9Effect::MayCastTopOnceEachTurn => {
                self.w4cw9.top_window = Some(p);
                let cast = W3cEEffect::CastNow {
                    pool: W3cEPool::W4cWant9TopStays,
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: true,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::OnceEachTurn,
                };
                self.run_effect(item, legal, Effect::LaneW3cE(cast));
                if self.free_casts.is_empty() {
                    self.w4cw9.top_window = None; // a land, no card, or done this turn
                }
            }
            W4cWant9Effect::PlayFromTopForLife => self.w4cw9.top_turn[p] = self.turn,
            W4cWant9Effect::ShuffleGraveyardIntoLibrary => {
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
            }
            W4cWant9Effect::ThatSpellEntersWithCounter => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Stack) {
                    let zcc = self.obj(c).zcc + 1; // as it will be on the battlefield
                    self.spell_enters_with_counters.push((c, zcc, 1));
                }
            }
            W4cWant9Effect::DrawIfGreatestPower => {
                let everyone = self.battlefield.iter().copied();
                let creatures = everyone.filter(|&c| self.types_of(c).creature);
                let most = creatures.map(|c| self.power(c)).max();
                if most.is_some_and(|m| self.creatures(p).any(|c| self.power(c) == m)) {
                    self.draw(p);
                }
            }
        }
    }

    // ---- questions ----

    fn w4cw9_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cWant9Ask) {
        let why = LpPbWhy::W4cWant9(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    pub(super) fn w4cw9_legal(&self, p: PlayerId, ask: W4cWant9Ask) -> Vec<Action> {
        let picks = |v: &[ObjId]| v.iter().copied().map(Action::Pick).collect::<Vec<_>>();
        match ask {
            W4cWant9Ask::Waterbend => self.w4cw9.bend.as_ref().map_or(Vec::new(), |b| {
                let (_, options, enough) = self.w4cw9_bend_now(b);
                let mut v = picks(&options);
                if enough {
                    v.insert(0, Action::Yes);
                }
                v
            }),
            W4cWant9Ask::Discard => picks(&self.players[p].hand),
            W4cWant9Ask::FromTheirHand => self
                .w4cw9
                .revealed
                .map_or(Vec::new(), |q| picks(&self.w4cw9_noncreature_nonland(q))),
        }
    }

    pub(super) fn w4cw9_decide(&mut self, p: PlayerId, ask: W4cWant9Ask, a: Action) {
        let Action::Pick(c) = a else {
            return;
        };
        match ask {
            W4cWant9Ask::Waterbend => {} // answered in `Game::decide`, as the spell isn't cast yet
            W4cWant9Ask::Discard => self.w4cw9_discard_then_draw(p, c),
            W4cWant9Ask::FromTheirHand => {
                self.w4cw9.revealed = None;
                self.move_to(c, Zone::Graveyard); // discarded
            }
        }
    }

    fn w4cw9_discard_then_draw(&mut self, p: PlayerId, c: ObjId) {
        self.move_to(c, Zone::Graveyard); // discarded, wherever a replacement puts it (CR 701.9c)
        self.draw(p);
    }

    fn w4cw9_noncreature_nonland(&self, q: PlayerId) -> Vec<ObjId> {
        let hand = self.players[q].hand.iter().copied();
        let fits = |c: &ObjId| {
            let t = self.types_of(*c);
            !t.creature && !t.land
        };
        hand.filter(fits).collect()
    }

    // ---- waterbend as a spell's additional cost ----

    /// How many permanents were tapped for the waterbend cost of `card`, being cast.
    pub(super) fn w4cw9_bent(&self, card: ObjId) -> u8 {
        let zcc = self.obj(card).zcc;
        let bent = self.w4cw9.bent.filter(|b| (b.0, b.1) == (card, zcc));
        bent.map_or(0, |b| b.2)
    }

    /// Whether `card` cast this way has a waterbend cost.
    pub(super) fn w4cw9_bends(&self, card: ObjId, kicked: bool) -> bool {
        kicked && self.def_of(card).mana_ext.w4c_want9.waterbend > 0
    }

    /// Whether `p` can pay for `card` with exactly `tapped` tapped for waterbend.
    fn w4cw9_pays(&self, p: PlayerId, card: ObjId, mode: CastMode, tapped: &[ObjId]) -> bool {
        // No more than the waterbend cost has generic mana to pay (CR 701.67b), nor the whole cost.
        let most = self.def_of(card).mana_ext.w4c_want9.waterbend;
        let most = most.min(self.spell_cost(p, card, mode, &[]).generic);
        if tapped.len() > usize::from(most) {
            return false;
        }
        let mut g = self.clone();
        for &x in tapped {
            g.obj_mut(x).tapped = true;
        }
        g.w4cw9.bent = Some((card, g.obj(card).zcc, tapped.len() as u8));
        let cost = g.spell_cost(p, card, mode, &[]);
        g.can_pay_for(p, &cost, None, pay_for_spell(card, mode.mode))
    }

    fn w4cw9_benders(&self, p: PlayerId, tapped: &[ObjId]) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|x| !tapped.contains(x) && !self.obj(*x).tapped)
            .filter(|&x| self.types_of(x).artifact || self.types_of(x).creature)
            .collect()
    }

    /// Whether `p` can pay for `card` with `tapped` tapped for waterbend, and more if need be: those that
    /// make no mana first, since tapping one of those never costs any.
    pub(super) fn w4cw9_payable(&self, p: PlayerId, card: ObjId, mode: CastMode, tapped: &[ObjId]) -> bool {
        if self.w4cw9_pays(p, card, mode, tapped) {
            return true;
        }
        let sources: Vec<ObjId> = self.untapped_sources(p).into_iter().map(|e| e.0).collect();
        let mut more = self.w4cw9_benders(p, tapped);
        more.sort_by_key(|x| sources.contains(x));
        let most = usize::from(self.def_of(card).mana_ext.w4c_want9.waterbend);
        let mut all = tapped.to_vec();
        for x in more.into_iter().take(most.saturating_sub(tapped.len())) {
            all.push(x);
            if self.w4cw9_pays(p, card, mode, &all) {
                return true;
            }
        }
        false
    }

    /// Asks what to tap for the waterbend cost of the spell being cast, one permanent at a time. False
    /// once nothing is left to ask: then they're tapped, and mana pays the rest.
    pub(super) fn w4cw9_asks_waterbend(&mut self, item: &StackItem) -> bool {
        let (p, card) = (item.controller, item.source);
        if !self.w4cw9_bends(card, item.kicked) {
            return false;
        }
        let zcc = self.obj(card).zcc;
        if self.w4cw9.bent.is_some_and(|b| (b.0, b.1) == (card, zcc)) {
            return false; // tapped already: another question interrupted this cast
        }
        let asked = self.w4cw9.bend.take().filter(|b| b.item.source == card);
        let mut bend = asked.unwrap_or_else(|| Bend {
            item: item.clone(),
            chosen: Vec::new(),
            done: false,
        });
        let (chosen, options, _) = self.w4cw9_bend_now(&bend);
        if bend.done || options.is_empty() {
            self.w4cw9.bent = Some((card, zcc, chosen.len() as u8));
            for x in chosen {
                self.become_tapped(x);
            }
            return false;
        }
        bend.chosen = chosen;
        self.w4cw9.bend = Some(bend);
        self.w4cw9_ask(card, p, W4cWant9Ask::Waterbend);
        true
    }

    /// Of a waterbend cost being paid, as the game is now: what is chosen and still there to tap, what can
    /// be picked next, and whether mana pays the rest. Worked out each time, since a player may leave the
    /// game, with what they own, while it's asked.
    fn w4cw9_bend_now(&self, b: &Bend) -> (Vec<ObjId>, Vec<ObjId>, bool) {
        let (p, card) = (b.item.controller, b.item.source);
        let mode = CastMode {
            x: b.item.x,
            alt: b.item.alt,
            kicked: b.item.kicked,
            flashback: b.item.flashback,
            extra: b.item.extra,
            mode: b.item.mode,
        };
        let there = self.w4cw9_benders(p, &[]);
        let chosen: Vec<ObjId> = b.chosen.iter().copied().filter(|x| there.contains(x)).collect();
        let mut options = self.w4cw9_benders(p, &chosen);
        options.retain(|&x| {
            let with: Vec<ObjId> = chosen.iter().copied().chain([x]).collect();
            self.w4cw9_payable(p, card, mode, &with)
        });
        let enough = self.w4cw9_pays(p, card, mode, &chosen);
        (chosen, options, enough)
    }

    /// A player left the game: if a question of this lane has no answer any more, the game goes on. True if
    /// it did.
    pub(super) fn w4cw9_player_left(&mut self) -> bool {
        let (Pending::Decide(p), Some(Decision::LpPbAsk { why, .. })) = (self.pending, &self.decision) else {
            return false;
        };
        let LpPbWhy::W4cWant9(ask) = *why else {
            return false;
        };
        if self.has_left(p) || !self.w4cw9_legal(p, ask).is_empty() {
            return false;
        }
        self.decision = None;
        match ask {
            W4cWant9Ask::Waterbend => {
                // The rest can't be paid any more: the cast is taken back (CR 601.2h, 727.1). Not from the
                // snapshot, in which the player who left is still there. Nothing has been paid.
                if let Some(b) = self.w4cw9.bend.take() {
                    let c = b.item.source;
                    let o = self.obj(c);
                    let (owner, from) = (
                        o.owner,
                        (o.from_hand, o.from_exile, o.graveyard_origin, o.from_command),
                    );
                    let zone = match from {
                        (true, ..) => Zone::Hand,
                        (_, true, ..) => Zone::Exile,
                        (_, _, true, _) => Zone::Graveyard,
                        (.., true) => Zone::Command,
                        _ => Zone::Library,
                    };
                    self.zone_list(owner, Zone::Stack).retain(|&x| x != c);
                    self.zone_list(owner, zone).push(c);
                    let o = self.obj_mut(c);
                    o.zone = zone;
                    o.kicked = false;
                }
                self.cast_snapshot = None;
                self.give_priority(p);
            }
            W4cWant9Ask::Discard | W4cWant9Ask::FromTheirHand => {
                self.w4cw9.revealed = None; // that hand left with its player
                self.continue_resolving();
            }
        }
        true
    }

    /// The answer to `W4cWant9Ask::Waterbend`: the cast goes on.
    pub(super) fn w4cw9_waterbend_answer(&mut self, a: Action) {
        if let Some(b) = self.w4cw9.bend.as_mut() {
            match a {
                Action::Pick(x) => b.chosen.push(x),
                _ => b.done = true,
            }
            let item = b.item.clone();
            self.finish_cast(item);
        }
    }

    // ---- the top card of a library ----

    /// Whether `p` may play cards from the top of their library for life this turn.
    pub(super) fn w4cw9_top_for_life(&self, p: PlayerId) -> bool {
        self.turn > 0 && self.w4cw9.top_turn[p] == self.turn
    }

    /// Whether `p` may play cards from the top of their library for life now, with Bolas's Citadel or Gwenom.
    fn w4cw9_life_there(&self, p: PlayerId) -> bool {
        self.w4cw9_top_for_life(p)
            || self
                .permanents(p)
                .any(|x| self.def_of(x).citadel && !self.lost_abilities(x))
    }

    /// The mana value of the spell `c` is as cast: a half's own (CR 709.3b, 715.3b).
    pub(super) fn w4cw9_mv_cast(&self, c: ObjId, half: Option<u8>) -> i32 {
        let d = self.def_of(c);
        let cost = match &d.omen {
            Some(o) if half == Some(OMEN_MODE) => o.cost,
            _ => d.subsystems.left_cost.unwrap_or(d.cost),
        };
        cost.mana_value() as i32
    }

    /// Whether `p` has the life for a spell of this mana value (CR 119.4, 119.8).
    fn w4cw9_has_life(&self, p: PlayerId, mv: i32) -> bool {
        let locked = self.life_locked(p);
        mv <= if locked { 0 } else { self.players[p].life.max(0) }
    }

    /// Whether `p` may play `c`, the top card of their library, for life: a land, or a spell or half they
    /// have the life for.
    pub(super) fn w4cw9_top_life(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let back_land = d.modal_back && d.back.as_ref().is_some_and(|b| b.types.land);
        self.w4cw9_life_there(p)
            && (d.types.land
                || back_land
                || self.w4cw9_has_life(p, self.w4cw9_mv_cast(c, None))
                || (d.omen.is_some() && self.w4cw9_has_life(p, self.w4cw9_mv_cast(c, Some(OMEN_MODE)))))
    }

    /// Whether a permanent of `p` lets them play `c`, the top card of their library, for its own cost.
    pub(super) fn w4cw9_top_mana(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        self.permanents(p).filter(|&x| !self.lost_abilities(x)).any(|x| {
            let s = self.def_of(x);
            if self.top_cards_after_a_spell(p, x) {
                return true; // Fortune Teller's Talent, level 2: lands and spells
            }
            if d.types.land {
                s.lands_from_top
            } else {
                s.top_spells_min_mana_value
                    .is_some_and(|m| d.cost.mana_value() >= m)
                    || s.top_spells_subtype
                        .is_some_and(|sub| d.subtypes.iter().any(|t| t == sub))
                    || (s.top_spells_creatures && d.types.creature)
                    // Augur of Autumn's coven (game/grow9.rs)
                    || (s.lp_pb.g9_coven_top_creatures && d.types.creature && self.g9_coven(p))
                    || (s.gr_pc.top_creatures_power_four_haste && d.types.creature && d.power >= 4)
                    // Realmwalker (game/grow13.rs)
                    || (s.lp_pb.g13_top_chosen_type && self.g13_top_ok(p, c))
                    || (s.zones.top_spells_artifact_or_colorless
                        && (d.types.artifact || !d.colors.iter().any(|&k| k)))
                    || (s.zones.top_spells_flash_or_flying
                        && (d.keywords.has(Keywords::FLASH) || d.keywords.has(Keywords::FLYING)))
            }
        })
    }

    /// Whether `mode` pays another alternative cost, or a mana cost with {X} above 0. "Pay life rather than
    /// pay its mana cost" is an alternative cost, and only one applies (CR 118.9a); without paying the mana
    /// cost X is 0 (CR 107.3b).
    fn w4cw9_other_cost(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        let pitched = (d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some())
            && mode.extra.is_some();
        // (`life_or_generic`: `alt` says how its additional cost is paid.)
        (mode.alt && d.gr_pc.life_or_generic.is_none())
            || mode.flashback
            || pitched
            || (mode.x > 0 && d.cost.x > 0 && mode.mode != Some(OMEN_MODE))
    }

    /// Whether Bolas's Citadel, Gwenom or Valgavoth lets `p` cast `c` for life where it is.
    fn w4cw9_life_allowed(&self, p: PlayerId, c: ObjId) -> bool {
        let top = self.obj(c).zone == Zone::Library
            && self.players[p].library.last() == Some(&c)
            && !self.obj(c).cast_free // (an effect lets it be cast without paying its mana cost)
            && !self.free_casts.contains(&c);
        self.valgavoth_exiled(p, c) || (top && self.w4cw9_life_there(p))
    }

    /// Whether `p` casts `c` in `mode` for life equal to its mana value rather than for its mana cost.
    pub(super) fn w4cw9_for_life(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        self.w4cw9_life_allowed(p, c)
            && !self.w4cw9_other_cost(c, mode)
            && self.w4cw9_has_life(p, self.w4cw9_mv_cast(c, mode.mode))
    }

    /// Whether `c` can't be cast in `mode`: only for life may `p` cast it, and that isn't what `mode` pays.
    pub(super) fn w4cw9_life_refuses(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        if !self.w4cw9_life_allowed(p, c) || self.w4cw9_for_life(p, c, mode) {
            return false;
        }
        let turn = self.turn;
        match self.obj(c).zone {
            Zone::Library => !self.w4cw9_top_mana(p, c),
            _ => !self
                .obj(c)
                .playable
                .is_some_and(|(q, until)| q == p && turn <= until),
        }
    }

    /// Whether a cast window is over a card in a library that `viewer` can't see.
    pub(super) fn w4cw9_hidden_window(&self, viewer: PlayerId) -> bool {
        self.w4cw9.top_window.is_some_and(|p| p != viewer)
    }

    /// The card in their library that `viewer` may look at now.
    pub(super) fn w4cw9_pinned(&self, viewer: PlayerId) -> Option<ObjId> {
        let looks = self.w4cw9_top_for_life(viewer);
        self.players[viewer].library.last().copied().filter(|_| looks)
    }

    /// A cast window closes: true if it was over the top card of a library, which stays there.
    pub(super) fn w4cw9_top_window_closes(&mut self) -> bool {
        if self.w4cw9.top_window.take().is_none() {
            return false;
        }
        self.free_casts_from_library = false;
        true
    }

    // ---- triggers and replacements ----

    /// `p` is playing the land `c`.
    pub(super) fn w4cw9_land_played(&mut self, p: PlayerId, c: ObjId) {
        if self.obj(c).zone != Zone::Hand {
            self.fire(p, When::W4cWant9YouPlayLandNotFromHand, None);
        }
    }

    /// The creature `id` died under `p`'s control.
    pub(super) fn w4cw9_died(&mut self, p: PlayerId, id: ObjId) {
        let before = self.triggered.len();
        self.fire(p, When::W4cWant9AnotherYourCreatureDies, Some(id));
        let toughness = self.obj(id).last_toughness; // as it last existed, even if it comes back
        for t in &mut self.triggered[before..] {
            t.extra = Some(id);
            t.amount = toughness;
        }
    }

    /// How many more cards `p` mills because of opponents' Water Crystals.
    pub(super) fn w4cw9_mill_plus(&self, p: PlayerId) -> usize {
        self.opponents_permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| usize::from(self.def_of(x).mana_ext.w4c_want9.opponents_mill_plus))
            .sum()
    }

    /// "If you control a permanent with mana value `least` or greater".
    pub(super) fn w4cw9_controls_mv(&self, p: PlayerId, least: u8) -> bool {
        self.permanents(p)
            .any(|x| self.w3ca_mana_value(x) >= i32::from(least))
    }
}
