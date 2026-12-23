//! Push 4 core, lane permit: more permissions to cast and play cards, on top of lane E's
//! (game/w3c_e.rs) and lane zonecast2's (game/w4c_zonecast2.rs).
//!
//! - **"Until you exile another card with [this]"** ([`W4cPermitEffect::ExileTopUntilAnother`],
//!   `W3cEUntil::AnotherExiled`): the permission stays with the player it was given to, also after the
//!   permanent left. It ends when the same ability of the same permanent (CR 400.7) exiles another card
//!   for that player, not when their library is empty.
//! - **Casts during a resolution**: a commander from the command zone, a card from a hand, and what
//!   happens if no spell is cast.
//! - **Retrace** (CR 702.81) for a group of cards is `W3cEWay::discard_land`.
//! - **An Adventure from a graveyard** (Hildibrand Manderville).
//! - **The top card of a library with flash** (Elsha of the Infinite).
//!
//! Known limit: a card in exile that may be played (Superior Foes, Furious Rise, Unstable Amulet, Evendo
//! Brushrazer) is offered as its front face only, not as its Adventure or a modal card's nonland back (CR
//! 716.3, 712.8b), and retrace (Deeproot Historian) doesn't offer an Adventure: lane E's ways and
//! permissions know only the front (game/w3c_e.rs `cast_card`, `half_here` in game.rs).
//!
//! Every hook in game.rs is behind [`W4cPermitState::on`], set once a card with [`W4cPermitExt::on`] is
//! in the game.
//!
//! A card cast free from a hidden zone is offered only to the player who may cast it; what the bots'
//! search knows of it is lane hidden's (`Game::w4bugs_known_free_casts`).

use super::w3c_e::{W3cECards, W3cEPlay, W3cEUntil};
use super::*;

/// A card's pieces of this lane ([`crate::card::ManaExt::w4c_permit`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cPermitExt {
    /// Turns the lane's hooks on; every card with something of the lane sets it.
    pub on: bool,
    /// "You may cast noncreature spells from the top of your library. If you cast a spell this way, you
    /// may cast it as though it had flash."
    pub top_noncreature_flash: bool,
}

/// "As long as ..." on a card's own way (`W3cEWhile::W4cPermit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPermitWhile {
    /// "During your turn, as long as you've sacrificed a nontoken permanent this turn."
    YourTurnSacrificedNontoken,
}

/// Lane permit's effects ([`crate::Effect::LaneW4cPermit`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPermitEffect {
    /// "Exile the top card of your library. You may play that card until you exile another card with
    /// [the source]."
    ExileTopUntilAnother,
    /// "Counter target spell. You may cast a spell with equal or lesser mana value from your hand
    /// without paying its mana cost."
    CounterThenCastUpToIt { slot: u8 },
    /// "[The player in this slot] chooses X cards from their hand. Look at those cards. You may cast a
    /// spell from among them without paying its mana cost."
    CastOneOfXChosenFromHand { slot: u8 },
    /// "You may cast your commander from the command zone without paying its mana cost." Commander tax
    /// is an additional cost, so it's paid (CR 118.8d, 903.8).
    CastCommanderFree,
    /// "You may cast [the source] from your graveyard as an Adventure until the end of your next turn."
    CastSourceAsAdventure,
    /// For `When::W4cPermitFirstInstantOrSorcery`: "you may cast a spell with lesser mana value that
    /// shares a card type with it from your hand without paying its mana cost. If you don't, create
    /// [this token]. It gains haste until end of turn."
    CastSharingTypeOrToken { def: usize },
    /// "You may choose new targets for any number of other spells and/or abilities": each on the stack in
    /// turn from the top, those under place `below` (`u16::MAX`: all); keeping every target is not
    /// choosing it.
    NewTargetsForOthers { below: u16 },
    /// "When you do, ...": the source's trigger number `n`, with this ability's X.
    ReflexiveWithX(u8),
}

/// What `LpPbWhy::W4cPermit` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPermitWhy {
    /// `Pick` one of your cards in hand for that spell's controller to look at, and maybe cast.
    ShowFromHand,
}

/// The cards a player is choosing from their hand.
#[derive(Clone, Debug)]
struct Showing {
    player: PlayerId,
    /// Who may cast one of them.
    caster: PlayerId,
    source: ObjId,
    left: usize,
    chosen: Vec<ObjId>,
}

/// A card that may be cast from its owner's graveyard as an Adventure.
#[derive(Clone, Copy, Debug)]
struct AsAdventure {
    card: ObjId,
    zcc: u32,
    player: PlayerId,
    /// The turn it was given.
    turn: u32,
}

/// A card playable until its source exiles another.
#[derive(Clone, Copy, Debug)]
struct Held {
    source: (ObjId, u32),
    player: PlayerId,
    card: ObjId,
    zcc: u32,
}

#[derive(Clone, Debug, Default)]
pub struct W4cPermitState {
    pub on: bool,
    held: Vec<Held>,
    showing: Option<Showing>,
    adventures: Vec<AsAdventure>,
    /// Cards in a hand that a player has looked at: who, the card and its zone-change count.
    looked: Vec<(PlayerId, ObjId, u32)>,
    /// The last turn each player sacrificed a nontoken permanent.
    sacrificed_nontoken: Seats<u32>,
}

/// The nonland card types, a bit each. Kindred isn't kept by the loader, so it isn't one.
fn type_bits(t: Types) -> u8 {
    let all = [
        t.artifact,
        t.creature,
        t.enchantment,
        t.instant,
        t.sorcery,
        t.planeswalker,
        t.battle,
    ];
    let bit = |(k, on): (usize, &bool)| (*on as u8) << k;
    all.iter().enumerate().map(bit).sum()
}

impl Game {
    pub(super) fn w4permit_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4permit.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_permit.on);
    }

    pub(super) fn w4permit_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cPermitEffect) {
        let p = item.controller;
        let src = item.source;
        let source = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
        match e {
            W4cPermitEffect::ExileTopUntilAnother => self.w4permit_exile_until_another(p, source),
            W4cPermitEffect::CounterThenCastUpToIt { slot } => {
                let Some(spell) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                // Also cast if the spell can't be countered: its mana value as it was on the stack.
                let most = self.w4permit_stack_mv(spell);
                self.run_effect(item, legal, Effect::Counter(slot));
                let limit = FreeLimit::new(most, W3cECards::Any);
                let cards = self.w4permit_castable_in_hand(p, limit);
                self.w4fc_allow(&cards, limit);
                self.w4permit_open(p, cards, false, None);
            }
            W4cPermitEffect::CastOneOfXChosenFromHand { slot } => {
                for q in self.players_for(item, legal, crate::effect::Who::TargetPlayer(slot)) {
                    self.w4permit.showing = Some(Showing {
                        player: q,
                        caster: p,
                        source: src,
                        left: (item.x as usize).min(self.players[q].hand.len()),
                        chosen: Vec::new(),
                    });
                    self.w4permit_show_next();
                }
            }
            W4cPermitEffect::CastCommanderFree => {
                let mine = |&c: &ObjId| self.obj(c).owner == p && self.is_commander(c);
                let cards: Vec<ObjId> = self.command.iter().copied().filter(mine).collect();
                self.w4fc_allow(&cards, FreeLimit::ANY);
                self.w4permit_open(p, cards, true, None);
            }
            W4cPermitEffect::CastSourceAsAdventure => {
                let o = self.obj(src);
                // "From your graveyard": not if it went to another player's.
                if o.zone == Zone::Graveyard && o.zcc == source.1 && o.owner == p {
                    let turn = self.turn;
                    self.w4permit.adventures.push(AsAdventure {
                        card: src,
                        zcc: source.1,
                        player: p,
                        turn,
                    });
                }
            }
            W4cPermitEffect::CastSharingTypeOrToken { .. } => {
                // A card type of an instant or sorcery spell, on the half or face being cast.
                let shares = |t: Types| type_bits(t) & item.x != 0;
                let instant = shares(Types {
                    instant: true,
                    ..Types::default()
                });
                let sorcery = shares(Types {
                    sorcery: true,
                    ..Types::default()
                });
                let what = match (instant, sorcery) {
                    (true, true) => W3cECards::InstantOrSorcery,
                    (true, false) => W3cECards::Instant,
                    _ => W3cECards::Sorcery,
                };
                let limit = FreeLimit::new((item.amount - 1).max(0) as u32, what);
                let mut cards = self.w4permit_castable_in_hand(p, limit);
                if item.amount <= 0 {
                    cards.clear(); // no mana value is less than 0
                }
                self.w4fc_allow(&cards, limit);
                if cards.is_empty() {
                    self.w4permit_otherwise(item);
                } else {
                    self.w4permit_open(p, cards, false, Some(item.clone()));
                }
            }
            W4cPermitEffect::NewTargetsForOthers { below } => {
                let changes = |i: usize| {
                    (0..self.items[i].targets.len()).any(|k| !self.new_target_options(i, k).is_empty())
                };
                let under = self.items.len().min(below as usize);
                if let Some(i) = (0..under).rev().find(|&i| changes(i)) {
                    if let Some(r) = self.resolving.as_mut() {
                        let next = W4cPermitEffect::NewTargetsForOthers { below: i as u16 };
                        r.remaining.push_front(Effect::LaneW4cPermit(next));
                    }
                    self.ask_new_target(p, i, 0);
                }
            }
            W4cPermitEffect::ReflexiveWithX(n) => self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                x: item.x,
                ..Game::casting(src, p)
            }),
        }
    }

    // ----- Until another card is exiled -----

    fn w4permit_exile_until_another(&mut self, p: PlayerId, source: (ObjId, u32)) {
        let Some(&c) = self.players[p].library.last() else {
            return;
        };
        let moved = self.obj(c).zcc;
        self.move_to(c, Zone::Exile);
        if self.obj(c).zcc == moved {
            return; // it didn't go anywhere
        }
        let held = std::mem::take(&mut self.w4permit.held);
        let (over, keep): (Vec<Held>, Vec<Held>) = held
            .into_iter()
            .partition(|h| h.source == source && h.player == p);
        self.w4permit.held = keep;
        for h in over {
            self.w3ce_another_exiled(p, h.card, h.zcc);
        }
        if self.obj(c).zone == Zone::Exile {
            let zcc = self.obj(c).zcc;
            self.w4permit.held.push(Held {
                source,
                player: p,
                card: c,
                zcc,
            });
            self.w3ce_allow(p, &[c], W3cEPlay::play(W3cEUntil::AnotherExiled));
        }
    }

    // ----- Casts during a resolution -----

    /// The cards in `p`'s hand with a half or face within `limit`.
    fn w4permit_castable_in_hand(&self, p: PlayerId, limit: FreeLimit) -> Vec<ObjId> {
        let fits = |&c: &ObjId| self.w4fc_any(c, limit);
        self.players[p].hand.iter().copied().filter(fits).collect()
    }

    /// The mana value of a spell on the stack, its X counted (CR 202.3e); a face-down one's is 0.
    fn w4permit_stack_mv(&self, spell: ObjId) -> u32 {
        if self.obj(spell).face_down {
            return 0;
        }
        let is_it =
            |i: &&StackItem| i.source == spell && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy);
        self.items.iter().rev().find(is_it).map_or(0, |i| {
            let cost = self.cast_mana_cost(i);
            cost.mana_value() + cost.x as u32 * i.x as u32
        })
    }

    /// The free casts are a player's who left the game: nobody casts them, and nothing happens for their
    /// not doing it, as the spell or ability left with them (CR 800.4a).
    pub(super) fn w4permit_caster_left(&mut self) {
        self.w4zc2_window_dropped();
        self.close_free_casts();
    }

    /// Whether a player who left had free casts open, which are closed now.
    pub(super) fn w4permit_free_casts_left_over(&mut self) -> bool {
        let over = !self.free_casts.is_empty() && self.has_left(self.free_caster);
        if over {
            self.w4permit_caster_left();
        }
        over
    }

    /// The next card to choose, or the window when they're chosen. A whole hand leaves no choice.
    fn w4permit_show_next(&mut self) {
        let Some(mut s) = self.w4permit.showing.take() else {
            return;
        };
        if self.has_left(s.caster) {
            return; // the spell left with its caster (CR 800.4a)
        }
        let options = self.w4permit_unchosen(&s);
        if options.len() <= s.left {
            s.chosen.extend(options);
            s.left = 0;
        }
        if s.left == 0 {
            // All of them are looked at, by whoever decides for that player too (CR 722.4). The others
            // don't see them: they aren't revealed (so not `w4bugs.shown`).
            for viewer in [s.caster, self.lpl_chooser_for(s.caster)] {
                for &c in &s.chosen {
                    let seen = (viewer, c, self.obj(c).zcc);
                    if !self.w4permit.looked.contains(&seen) {
                        self.w4permit.looked.push(seen);
                    }
                }
            }
            let mut cards = s.chosen;
            cards.retain(|&c| self.w4fc_any(c, FreeLimit::ANY));
            self.w4fc_allow(&cards, FreeLimit::ANY);
            return self.w4permit_open(s.caster, cards, false, None);
        }
        let (player, source) = (s.player, s.source);
        self.w4permit.showing = Some(s);
        let why = LpPbWhy::W4cPermit(W4cPermitWhy::ShowFromHand);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// The cards still in a hand that `viewer` has looked at there (Extract Brain), castable or not. Only
    /// `viewer` may be told of them.
    pub fn cards_looked_at(&self, viewer: PlayerId) -> Vec<ObjId> {
        let there = |c: ObjId, z: u32| self.obj(c).zone == Zone::Hand && self.obj(c).zcc == z;
        let seen = self.w4permit.looked.iter();
        seen.filter(|e| e.0 == viewer && there(e.1, e.2))
            .map(|e| e.1)
            .collect()
    }

    fn w4permit_unchosen(&self, s: &Showing) -> Vec<ObjId> {
        let hand = self.players[s.player].hand.iter().copied();
        hand.filter(|c| !s.chosen.contains(c)).collect()
    }

    pub(super) fn w4permit_legal(&self) -> Vec<Action> {
        let options = self.w4permit.showing.as_ref();
        let options = options.map_or_else(Vec::new, |s| self.w4permit_unchosen(s));
        options.into_iter().map(Action::Pick).collect()
    }

    pub(super) fn w4permit_decide(&mut self, a: Action) {
        if let (Action::Pick(c), Some(s)) = (a, self.w4permit.showing.as_mut()) {
            s.chosen.push(c);
            s.left -= 1;
            self.w4permit_show_next();
        }
    }

    /// The window closed with no spell cast: the rest of the ability. True, as it gives priority itself.
    pub(super) fn w4permit_not_cast(&mut self, item: StackItem) -> bool {
        let legal = vec![true; item.targets.len()];
        let then = self.w4permit_token(&item);
        self.resolving = Some(Resolving {
            item,
            legal,
            remaining: then.into_iter().collect(),
            acts: true,
        });
        self.continue_resolving();
        true
    }

    fn w4permit_otherwise(&mut self, item: &StackItem) {
        if let Some(e) = self.w4permit_token(item) {
            self.run_effect(item, &[], e);
        }
    }

    /// "Create [the token]. It gains haste until end of turn", of the ability `item` is.
    fn w4permit_token(&self, item: &StackItem) -> Option<Effect> {
        let effects = &self.ability_of(item).effects;
        effects.iter().find_map(|e| match *e {
            Effect::LaneW4cPermit(W4cPermitEffect::CastSharingTypeOrToken { def }) => {
                let made = crate::effect::LpPaEffect::TokensWithHasteEot { def, n: 1 };
                Some(Effect::LaneLpPa(made))
            }
            _ => None,
        })
    }

    // ----- Hooks -----

    /// `p` sacrificed `id`.
    pub(super) fn w4permit_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        if !self.is_token(id) {
            self.w4permit.sacrificed_nontoken[p] = self.turn;
        }
    }

    /// `p` cast the spell, before it's counted among this turn's.
    pub(super) fn w4permit_spell_cast(&mut self, p: PlayerId, card: ObjId, types: Types, mv: u32) {
        if !(types.instant || types.sorcery) || self.instants_sorceries_cast[p] > 0 {
            return;
        }
        let before = self.triggered.len();
        self.fire(p, When::W4cPermitFirstInstantOrSorcery, None);
        for t in &mut self.triggered[before..] {
            t.extra = Some(card);
            t.amount = mv as i32;
            t.x = type_bits(types);
        }
    }

    /// The cleanup step: "until the end of your next turn".
    pub(super) fn w4permit_cleanup(&mut self) {
        let (active, turn) = (self.active, self.turn);
        let objects = &self.objects;
        let there = |c: ObjId, z: u32| objects[c.0 as usize].zcc == z;
        self.w4permit
            .adventures
            .retain(|a| there(a.card, a.zcc) && !(a.player == active && turn > a.turn));
        self.w4permit.held.retain(|h| there(h.card, h.zcc));
        self.w4permit.looked.retain(|l| there(l.1, l.2));
    }

    /// The Adventures `p` may cast from their graveyard.
    pub(super) fn w4permit_adventures(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        if self.cast_zone_blocked(p, Zone::Graveyard) || self.g9_cant_cast_noncreature(p) {
            return;
        }
        let mode = CastMode {
            mode: Some(OMEN_MODE),
            ..CastMode::default()
        };
        for a in &self.w4permit.adventures {
            let o = self.obj(a.card);
            if a.player != p || o.zone != Zone::Graveyard || o.zcc != a.zcc {
                continue;
            }
            let Some(half) = &self.def_of(a.card).omen else {
                continue;
            };
            let action = Action::CastOmen(a.card);
            if (half.instant || sorcery_timing || self.flash_all(p))
                && !v.contains(&action)
                && self.trigger_can_target(&Game::casting(a.card, p), &half.spell)
                && self.mode_affordable(p, a.card, mode)
            {
                v.push(action);
            }
        }
    }

    /// `c` is on top of `p`'s library, and `p` may cast it from there as though it had flash.
    pub(super) fn w4permit_top_flash(&self, p: PlayerId, c: ObjId) -> bool {
        !self.def_of(c).types.creature && self.w4permit_on_top(p, c)
    }

    /// `c` is on top of `p`'s library, and `p` may cast noncreature spells from there.
    fn w4permit_on_top(&self, p: PlayerId, c: ObjId) -> bool {
        self.obj(c).zone == Zone::Library
            && self.players[p].library.last() == Some(&c)
            && self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.w4c_permit.top_noncreature_flash && !self.lost_abilities(x))
    }

    /// `c` is on top of its owner's library, who may cast its back face from there: only that face is
    /// evaluated (CR 712.8b), so the front may be a creature's.
    pub(super) fn w4permit_top_back(&self, c: ObjId) -> bool {
        let back = self.defs[self.obj(c).def].back.as_ref();
        self.w4permit.on
            && back.is_some_and(|b| !b.types.creature)
            && self.w4permit_on_top(self.obj(c).owner, c)
    }

    /// The other half or the back face of the card on top of `p`'s library, each by its own
    /// characteristics (CR 716.3a), as though it had flash. Every such half is a noncreature spell.
    pub(super) fn w4permit_top_halves(&self, p: PlayerId, v: &mut Vec<Action>) {
        let top = self.players[p].library.last().copied();
        let Some(c) = top.filter(|&c| self.w4permit_on_top(p, c)) else {
            return;
        };
        if self.g9_cant_cast_noncreature(p) {
            return;
        }
        let d = self.def_of(c);
        let mode = CastMode {
            mode: Some(OMEN_MODE),
            ..CastMode::default()
        };
        // Not a prepare card's (cast only as a copy) or an aftermath half (only from a graveyard).
        if let Some(half) = d.omen.as_ref().filter(|_| !d.prepare.card && !d.aftermath) {
            let action = Action::CastOmen(c);
            if !v.contains(&action)
                && self.trigger_can_target(&Game::casting(c, p), &half.spell)
                && self.mode_affordable(p, c, mode)
            {
                v.push(action);
            }
        }
        let action = Action::CastModal(c, 1);
        if self.w4permit_top_back(c) && !v.contains(&action) && self.back_face_castable(p, c, true) {
            v.push(action);
        }
    }

    /// Whether `p` may play lands from the top of their library, a spell card's land back too. "You may
    /// cast ... spells from the top of your library" isn't enough: a land is played, not cast (CR 116.2a).
    pub(super) fn w4permit_top_lands(&self, p: PlayerId) -> bool {
        self.permanents(p).filter(|&x| !self.lost_abilities(x)).any(|x| {
            let d = self.def_of(x);
            d.lands_from_top || d.citadel || self.top_cards_after_a_spell(p, x)
        })
    }

    pub(super) fn w4permit_while(&self, while_: W4cPermitWhile, p: PlayerId) -> bool {
        match while_ {
            W4cPermitWhile::YourTurnSacrificedNontoken => {
                p == self.active && self.w4permit.sacrificed_nontoken[p] == self.turn
            }
        }
    }

    /// The land cards in `p`'s hand, but for `without`.
    pub(super) fn w4permit_lands(&self, p: PlayerId, without: Option<ObjId>) -> usize {
        let land = |c: &&ObjId| self.def_of(**c).types.land && Some(**c) != without;
        self.players[p].hand.iter().filter(land).count()
    }
}
