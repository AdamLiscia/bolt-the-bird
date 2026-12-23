//! Push 4 core, lane SINGLES: pieces that one precon card each was missing. Scripts in
//! bolt-cards/src/scripts/w4_c_singles.rs, tests in bolt-cards/tests/w4_c_singles.rs.
//!
//! - Switching power and toughness (CR 613.4d, layer 7d): `Game::power` and `Game::toughness` answer
//!   with each other while [`W4cSinglesState::switched`] holds an odd number of switches of it.
//! - Discard two unless you discard an artifact or enchantment card; exile all other spells and
//!   counter all abilities; lands from an opponent's exile; "devour Food"; an upkeep emblem for each
//!   opponent; "dealt damage this way would die this turn, exile it" for planeswalkers too.
//! - For cards that wait for other lanes: an Aura for each token just created, returning a permanent
//!   you own, sacrificing a non-Demon creature, twice that many {E}, and an Aura whose creature the
//!   monarch controls.
//!
//! The hooks in game.rs sit behind [`W4cSinglesState::on`] (set only when a card with one of
//! [`W4cSinglesExt`]'s pieces is in the game) or behind one of its lists not being empty.

use std::cell::Cell;

use super::*;
use crate::effect::Who;

/// A card's pieces of this lane (`LpPbExt::w4c_singles`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cSinglesExt {
    /// With `ManaExt::devour`: "devour Food N", Foods are sacrificed instead of creatures.
    pub devour_foods: bool,
    /// "If you would get one or more {E}, you get twice that many {E} instead."
    pub energy_doubled: bool,
    /// An Aura's "The monarch controls enchanted creature."
    pub monarch_controls_enchanted: bool,
    /// Its filter asks for a milled card (`W3cECards::W4cSinglesMilled`): mills are noted.
    pub notes_milled: bool,
}

/// The card that saves the second discard ([`W4cSinglesEffect::DiscardTwoUnless`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSinglesKind {
    Artifact,
    Enchantment,
}

/// This lane's effects ([`crate::Effect::LaneW4cSingles`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSinglesEffect {
    /// "Discard two cards unless you discard an [artifact or enchantment] card."
    DiscardTwoUnless(W4cSinglesKind),
    /// "Exile all other spells and counter all abilities."
    ExileSpellsCounterAbilities,
    /// "Counter all other spells."
    CounterOtherSpells,
    /// The player in `slot` exiles the top `n` cards of their library, then you may put any number of
    /// land cards that player owns from exile onto the battlefield under your control.
    ExileTopThenLands { slot: u8, n: u8 },
    /// Switch the power and toughness of the creature in this slot until end of turn.
    SwitchPt(u8),
    /// Switch the source's.
    SwitchSource,
    /// Switch each creature's.
    SwitchAllCreatures,
    /// Each opponent gets an emblem with "At the beginning of your upkeep, ...": the source's trigger
    /// `.0` (a `When::Never` one).
    EachOpponentUpkeepEmblem(u8),
    /// X damage to the creature or planeswalker in this slot. If it's dealt damage this way and would
    /// die this turn, it's exiled instead.
    DamageXExileIfDies(u8),
    /// Create this token, for [`W4cSinglesEffect::AurasForTokens`].
    TokenForAuras(usize),
    /// For each of the tokens created, you may put an Aura card from your hand or graveyard onto the
    /// battlefield attached to it.
    AurasForTokens,
    /// "If you do, create" this token as an X/X, X the {E} just paid (`W3cHEffect::MayPayAnyEnergy`).
    TokenXxEnergyPaid(usize),
    /// You may return a nonland permanent you own to your hand. If you do, draw a card.
    MayReturnOwnedNonlandDraw,
    /// (`may`:) sacrifice a non-Demon creature. If you don't, the rest doesn't happen.
    SacrificeNonDemon { may: bool },
}

/// What [`Decision::LaneW4cSingles`] asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSinglesAsk {
    /// `Discard` a card: the first, or the `second` as the first wasn't of the kind.
    DiscardUnless { kind: W4cSinglesKind, second: bool },
    /// `Pick` another land card `owner` owns in exile to put onto the battlefield, or `No`: that's all.
    ExiledLand { owner: PlayerId },
    /// `Pick` the Aura card to put onto the battlefield attached to `token`, or `No`.
    AuraFor { token: ObjId, zcc: u32 },
    /// `Pick` the nonland permanent you own to return to your hand, or `No`.
    ReturnOwned,
    /// `Pick` the creature to sacrifice; with `may`, or `No`.
    SacrificeNonDemon { may: bool },
}

/// An object and its zone-change count.
type Ref = (ObjId, u32);

#[derive(Clone, Debug, Default)]
pub struct W4cSinglesState {
    /// A card with one of [`W4cSinglesExt`]'s pieces has been in the game.
    pub on: bool,
    /// Switches of power and toughness: (the creature, the turn), one entry each.
    pub(super) switched: Vec<(Ref, u32)>,
    /// Permanents exiled instead if they'd die: (the permanent, the turn).
    pub(super) exiled_if_dies: Vec<(Ref, u32)>,
    /// The land cards chosen so far ([`W4cSinglesAsk::ExiledLand`]).
    lands: Vec<ObjId>,
    /// Tokens an Aura may still be chosen for ([`W4cSinglesAsk::AuraFor`]).
    tokens: Vec<Ref>,
    /// Creatures the monarch controls: (the creature, the Aura, who controlled it before).
    realm: Vec<(Ref, Ref, PlayerId)>,
    /// The cards milled this turn that went to a graveyard: (the card, the turn), noted for a card with
    /// [`W4cSinglesExt::notes_milled`]. (`Object::milled_turn` counts surveil and the like too.)
    milled: Vec<(Ref, u32)>,
}

thread_local! {
    /// The creature whose unswitched power or toughness is being read (`w4c_singles_switched_pt`).
    static READING: Cell<Option<ObjId>> = const { Cell::new(None) };
}

impl Game {
    pub(super) fn w4c_singles_note_def(&mut self, def: usize) {
        self.w4c_singles.on |= self.defs[def].lp_pb.w4c_singles != W4cSinglesExt::default();
    }

    // ---------------------------------------------------------------- hooks

    /// While `id`'s power and toughness are switched: the one that's asked for, which is the other
    /// one with everything else applied (layer 7d is the last).
    pub(super) fn w4c_singles_switched_pt(&self, id: ObjId, power: bool) -> Option<i32> {
        let o = self.obj(id);
        let now = ((id, o.zcc), self.turn);
        let times = self.w4c_singles.switched.iter().filter(|&&s| s == now).count();
        if times % 2 == 0 || o.zone != Zone::Battlefield || READING.get() == Some(id) {
            return None;
        }
        let before = READING.replace(Some(id));
        let v = if power { self.toughness(id) } else { self.power(id) };
        READING.set(before);
        Some(v)
    }

    /// Whether `id`, headed from the battlefield to a graveyard, is exiled instead.
    pub(super) fn w4c_singles_exiled_instead(&self, id: ObjId) -> bool {
        let now = ((id, self.obj(id).zcc), self.turn);
        let t = self.types_of(id);
        (t.creature || t.planeswalker) && self.w4c_singles.exiled_if_dies.contains(&now)
    }

    /// "Devour Food": the Foods `card`'s controller could sacrifice, or `None` if it isn't that.
    pub(super) fn w4c_singles_foods(&self, card: ObjId) -> Option<Vec<ObjId>> {
        if !self.w4c_singles.on || !self.def_of(card).lp_pb.w4c_singles.devour_foods {
            return None;
        }
        let foods = self
            .permanents(self.obj(card).controller)
            .filter(|&x| x != card && self.has_subtype(x, "Food") && !self.cant_be_sacrificed(x))
            .collect();
        Some(foods)
    }

    /// How many {E} `p` gets who would get `n`.
    pub(super) fn w4c_singles_energy(&self, p: PlayerId, n: i32) -> i32 {
        if !self.w4c_singles.on || n <= 0 {
            return n;
        }
        let doublers = self
            .permanents(p)
            .filter(|&x| self.def_of(x).lp_pb.w4c_singles.energy_doubled && !self.lost_abilities(x))
            .count();
        n.saturating_mul(1 << doublers.min(20))
    }

    /// How many more {E} than `n` `q` gets when `by`'s effect gives them `n` energy counters (a
    /// proliferate, a doubling); doubled before Vorinclex as in `w4c_doublers_get_energy`.
    pub(super) fn w4c_singles_energy_more(&self, by: PlayerId, q: PlayerId, n: i32) -> i32 {
        let refined = self.w4c_singles_energy(q, n);
        if refined == n {
            return 0;
        }
        (self.vorinclex_scale(by, refined) - self.vorinclex_scale(by, n)).max(0)
    }

    /// `cards` were just milled together.
    pub(super) fn w4c_singles_note_milled(&mut self, cards: &[ObjId]) {
        if !self.w4c_singles.on {
            return;
        }
        let turn = self.turn;
        self.w4c_singles.milled.retain(|m| m.1 == turn);
        for &c in cards {
            if self.obj(c).zone == Zone::Graveyard {
                let zcc = self.obj(c).zcc;
                self.w4c_singles.milled.push(((c, zcc), turn));
            }
        }
    }

    /// Whether the graveyard card `c` was milled this turn and hasn't left since.
    pub(super) fn w4c_singles_milled(&self, c: ObjId) -> bool {
        self.w4c_singles
            .milled
            .contains(&((c, self.obj(c).zcc), self.turn))
    }

    /// "The monarch controls enchanted creature.": gives it to the monarch, and back to who
    /// controlled it before once the Aura is gone.
    pub(super) fn w4c_singles_monarch_control(&mut self) {
        let on = |g: &Game, creature: Ref, aura: Ref| {
            let a = g.obj(aura.0);
            a.zcc == aura.1
                && a.zone == Zone::Battlefield
                && a.attached_to == Some(creature)
                && !g.lost_abilities(aura.0)
        };
        let here = |g: &Game, c: Ref| g.obj(c.0).zcc == c.1 && g.obj(c.0).zone == Zone::Battlefield;
        let mut keep = Vec::new();
        for (creature, aura, before) in std::mem::take(&mut self.w4c_singles.realm) {
            if !here(self, creature) {
                continue;
            }
            if on(self, creature, aura) {
                keep.push((creature, aura, before));
            } else {
                self.w4c_singles_gives(creature.0, before);
            }
        }
        self.w4c_singles.realm = keep;
        let Some((monarch, _)) = self.monarch else {
            return; // nobody is the monarch: it changes nothing
        };
        for a in self.battlefield.clone() {
            if !self.def_of(a).lp_pb.w4c_singles.monarch_controls_enchanted || self.lost_abilities(a) {
                continue;
            }
            let aura = (a, self.obj(a).zcc);
            let Some(creature) = self.obj(a).attached_to.filter(|&c| here(self, c)) else {
                continue;
            };
            let before = self.obj(creature.0).controller;
            if before == monarch {
                continue;
            }
            if !self
                .w4c_singles
                .realm
                .iter()
                .any(|r| (r.0, r.1) == (creature, aura))
            {
                self.w4c_singles.realm.push((creature, aura, before));
            }
            self.w4c_singles_gives(creature.0, monarch);
        }
    }

    fn w4c_singles_gives(&mut self, id: ObjId, p: PlayerId) {
        let turn = self.turn;
        let o = self.obj_mut(id);
        if o.controller != p {
            o.controller = p;
            o.since_turn = turn; // CR 302.6
        }
    }

    // ---------------------------------------------------------------- effects

    pub(super) fn w4c_singles_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSinglesEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cSinglesEffect::DiscardTwoUnless(kind) => {
                if !self.players[p].hand.is_empty() {
                    self.w4c_singles_ask(p, W4cSinglesAsk::DiscardUnless { kind, second: false });
                }
            }
            W4cSinglesEffect::ExileSpellsCounterAbilities => self.w4c_singles_dismiss(),
            W4cSinglesEffect::CounterOtherSpells => self.w4c_singles_counter_spells(p),
            W4cSinglesEffect::ExileTopThenLands { slot, n } => {
                let ok = legal.get(slot as usize).copied().unwrap_or(false);
                let Some(&Chosen::Player(q)) = item.targets.get(slot as usize).filter(|_| ok) else {
                    return;
                };
                for _ in 0..n {
                    if let Some(&c) = self.players[q].library.last() {
                        self.move_to(c, Zone::Exile);
                    }
                }
                self.w4c_singles.lands.clear();
                self.w4c_singles_next_land(p, q);
            }
            W4cSinglesEffect::SwitchPt(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.w4c_singles_switch(id);
                }
            }
            W4cSinglesEffect::SwitchSource => {
                if self.still_same_source(item) {
                    self.w4c_singles_switch(src);
                }
            }
            W4cSinglesEffect::SwitchAllCreatures => {
                for id in self.battlefield.clone() {
                    if self.types_of(id).creature {
                        self.w4c_singles_switch(id);
                    }
                }
            }
            W4cSinglesEffect::EachOpponentUpkeepEmblem(trigger) => {
                let kind = crate::effect::EmblemKind::Triggered {
                    when: When::Upkeep { your_turn_only: true },
                    trigger: trigger as usize,
                };
                for q in self.opponents(p).collect::<Vec<_>>() {
                    self.emblems.push((q, kind, src));
                }
            }
            W4cSinglesEffect::DamageXExileIfDies(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let (zcc, damage, loyalty) = (self.obj(id).zcc, self.obj(id).damage, self.obj(id).loyalty);
                self.deal_damage(src, Target::Object(id), item.x as i32);
                let o = self.obj(id);
                if o.zcc == zcc && (o.damage > damage || o.loyalty < loyalty) {
                    let turn = self.turn;
                    self.w4c_singles.exiled_if_dies.retain(|e| e.1 == turn);
                    self.w4c_singles.exiled_if_dies.push(((id, zcc), turn));
                }
            }
            W4cSinglesEffect::TokenForAuras(def) => {
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    let zcc = self.obj(t).zcc;
                    self.w4c_singles.tokens.push((t, zcc));
                }
            }
            W4cSinglesEffect::AurasForTokens => self.w4c_singles_next_token(p),
            W4cSinglesEffect::TokenXxEnergyPaid(def) => {
                let paid = self.w3ch.removed;
                if paid > 0 {
                    let mut item = item.clone();
                    item.amount = paid;
                    self.run_effect(&item, legal, Effect::CreateTokenXxAmount { def });
                }
            }
            W4cSinglesEffect::MayReturnOwnedNonlandDraw => {
                if !self.w4c_singles_owned(p).is_empty() {
                    self.w4c_singles_ask(p, W4cSinglesAsk::ReturnOwned);
                }
            }
            W4cSinglesEffect::SacrificeNonDemon { may } => {
                if self.w4c_singles_non_demons(p).is_empty() {
                    self.w4c_singles_stop();
                } else {
                    self.w4c_singles_ask(p, W4cSinglesAsk::SacrificeNonDemon { may });
                }
            }
        }
    }

    /// The rest of what's resolving doesn't happen ("if you do").
    fn w4c_singles_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    fn w4c_singles_switch(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield || !self.types_of(id).creature {
            return;
        }
        let turn = self.turn;
        let entry = ((id, self.obj(id).zcc), turn);
        self.w4c_singles.switched.retain(|s| s.1 == turn);
        self.w4c_singles.switched.push(entry);
    }

    /// Summary Dismissal: every spell is exiled (that isn't countering it), every ability countered.
    /// The spell resolving has already left `items`.
    fn w4c_singles_dismiss(&mut self) {
        let abilities_stay = self.grpc.on && self.grpc11_nothing_countered(); // Spider-Punk
        let mut i = 0;
        while i < self.items.len() {
            match self.items[i].kind {
                StackKind::Spell => {
                    let spell = self.items.remove(i);
                    self.move_to(spell.source, Zone::Exile);
                }
                StackKind::SpellCopy => {
                    self.items.remove(i); // a copy ceases to exist (CR 707.10a)
                }
                _ if abilities_stay => i += 1,
                _ => {
                    let source = self.items.remove(i).source;
                    self.events.push(Event::Fizzled { source });
                }
            }
        }
    }

    fn w4c_singles_counter_spells(&mut self, p: PlayerId) {
        let mut i = 0;
        while i < self.items.len() {
            let spell = matches!(self.items[i].kind, StackKind::Spell | StackKind::SpellCopy);
            if !spell || self.uncounterable(self.items[i].source) {
                i += 1;
                continue;
            }
            let countered = self.items.remove(i);
            if countered.kind == StackKind::Spell {
                self.leave_stack(countered.source, countered.flashback);
                if !self.lppa.watch.is_empty() {
                    self.lppa_countered(p); // Baral (game/lp_pa.rs)
                }
            }
            self.events.push(Event::Fizzled {
                source: countered.source,
            });
        }
    }

    // ---------------------------------------------------------------- choices

    fn w4c_singles_ask(&mut self, p: PlayerId, ask: W4cSinglesAsk) {
        self.ask(p, Decision::LaneW4cSingles(ask));
    }

    /// The face-up land cards `owner` owns in exile that aren't chosen yet.
    fn w4c_singles_exiled_lands(&self, owner: PlayerId) -> Vec<ObjId> {
        let left = |c: &ObjId| {
            self.obj(*c).owner == owner
                && self.def_of(*c).types.land
                && !self.is_token(*c)
                && !self.exiled_face_down(*c)
                && !self.w4c_singles.lands.contains(c)
        };
        self.exile.iter().copied().filter(left).collect()
    }

    /// Asks for the next land card, or puts the chosen ones onto the battlefield.
    fn w4c_singles_next_land(&mut self, p: PlayerId, owner: PlayerId) {
        if self.w4c_singles_exiled_lands(owner).is_empty() {
            self.w4c_singles_lands_enter(p);
        } else {
            self.w4c_singles_ask(p, W4cSinglesAsk::ExiledLand { owner });
        }
    }

    fn w4c_singles_lands_enter(&mut self, p: PlayerId) {
        for c in std::mem::take(&mut self.w4c_singles.lands) {
            if self.obj(c).zone == Zone::Exile {
                self.move_to_under(c, p);
            }
        }
    }

    /// The Aura cards in `p`'s hand and graveyard that could enchant `token`.
    fn w4c_singles_auras(&self, p: PlayerId, (token, zcc): Ref) -> Vec<ObjId> {
        if self.obj(token).zcc != zcc || self.obj(token).zone != Zone::Battlefield {
            return Vec::new();
        }
        let pl = &self.players[p];
        let cards = pl.hand.iter().chain(pl.graveyard.iter()).copied();
        cards.filter(|&c| self.could_enchant(c, token, p)).collect()
    }

    /// Asks for the next token's Aura, if there's one that could enchant it.
    fn w4c_singles_next_token(&mut self, p: PlayerId) {
        while !self.w4c_singles.tokens.is_empty() {
            let (token, zcc) = self.w4c_singles.tokens.remove(0);
            if !self.w4c_singles_auras(p, (token, zcc)).is_empty() {
                self.w4c_singles_ask(p, W4cSinglesAsk::AuraFor { token, zcc });
                return;
            }
        }
    }

    /// The nonland permanents `p` owns, whoever controls them.
    fn w4c_singles_owned(&self, p: PlayerId) -> Vec<ObjId> {
        let mine = |x: &ObjId| self.obj(*x).owner == p && !self.types_of(*x).land && !self.phased_out_now(*x);
        self.battlefield.iter().copied().filter(mine).collect()
    }

    fn w4c_singles_non_demons(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&x| !self.has_subtype(x, "Demon") && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The legal answers to [`Decision::LaneW4cSingles`].
    pub(super) fn w4c_singles_legal(&self, p: PlayerId, ask: W4cSinglesAsk) -> Vec<Action> {
        let (cards, no) = match ask {
            W4cSinglesAsk::DiscardUnless { .. } => {
                return self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .map(Action::Discard)
                    .collect();
            }
            W4cSinglesAsk::ExiledLand { owner } => (self.w4c_singles_exiled_lands(owner), true),
            W4cSinglesAsk::AuraFor { token, zcc } => (self.w4c_singles_auras(p, (token, zcc)), true),
            W4cSinglesAsk::ReturnOwned => (self.w4c_singles_owned(p), true),
            W4cSinglesAsk::SacrificeNonDemon { may } => (self.w4c_singles_non_demons(p), may),
        };
        let mut v: Vec<Action> = cards.into_iter().map(Action::Pick).collect();
        if no {
            v.push(Action::No);
        }
        v
    }

    /// The answer to [`Decision::LaneW4cSingles`].
    pub(super) fn w4c_singles_decide(&mut self, p: PlayerId, ask: W4cSinglesAsk, a: Action) {
        match (ask, a) {
            (W4cSinglesAsk::DiscardUnless { kind, second }, Action::Discard(c)) => {
                let t = self.def_of(c).types;
                let saves = match kind {
                    W4cSinglesKind::Artifact => t.artifact,
                    W4cSinglesKind::Enchantment => t.enchantment,
                };
                self.move_to(c, Zone::Graveyard);
                if !second && !saves && !self.players[p].hand.is_empty() {
                    self.w4c_singles_ask(p, W4cSinglesAsk::DiscardUnless { kind, second: true });
                }
            }
            (W4cSinglesAsk::ExiledLand { owner }, Action::Pick(c)) => {
                self.w4c_singles.lands.push(c);
                self.w4c_singles_next_land(p, owner);
            }
            (W4cSinglesAsk::ExiledLand { .. }, _) => self.w4c_singles_lands_enter(p),
            (W4cSinglesAsk::AuraFor { token, zcc }, a) => {
                if let Action::Pick(c) = a {
                    self.put_aura_attached(c, token, zcc, p);
                }
                self.w4c_singles_next_token(p);
            }
            (W4cSinglesAsk::ReturnOwned, Action::Pick(c)) => {
                self.move_to(c, Zone::Hand);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::Draw { who: Who::You, n: 1 });
                }
            }
            (W4cSinglesAsk::SacrificeNonDemon { .. }, Action::Pick(c)) => {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
            }
            (W4cSinglesAsk::SacrificeNonDemon { .. }, _) => self.w4c_singles_stop(),
            _ => {}
        }
    }
}
