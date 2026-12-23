//! Cards push 4, core lane cmdr4: pieces of the precon commanders. What a card has beyond its script
//! is [`W4cCmdr4Ext`] (`ManaExt::w4c_cmdr4`); what its abilities do is [`W4cCmdr4Effect`].
//!
//! Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cCmdr4Pick`, the question named by
//! [`W4cCmdr4Ask`]. The options are worked out from the board whenever they're asked for, so a guess
//! at hidden cards (`Game::determinize`) never leaves a stale one.
//!
//! The hooks outside this lane's own effects sit behind [`W4cCmdr4State::on`], set only by a card
//! that needs one: games without such a card run as before.

use super::w3c_d::W3cDAbilityCost;
use super::*;
use crate::card::{Activated, CardDef};

/// A card's pieces of this lane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCmdr4Ext {
    /// Esika: "Other legendary creatures you control have ... '{T}: Add one mana of any color.'"
    pub other_legends_tap_any_color: bool,
    /// Its nonland back face may be cast from the command zone too (CR 712.11b, 903.8).
    pub back_from_command_zone: bool,
    /// Gavi: "You may pay {0} rather than pay the cycling cost of the first card you cycle each turn."
    pub first_cycling_free: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr4Effect {
    /// Prossh: create one of this token for each mana spent to cast the source.
    TokensPerManaSpent { def: usize },
    /// Dogmeat: return an Aura or Equipment card from your graveyard to your hand.
    ReturnAuraOrEquipment,
    /// Strefan: create one of this token for each player who lost life this turn.
    TokensPerPlayerWhoLostLife { def: usize },
    /// Strefan: "you may sacrifice two Blood tokens. If you do, you may put a Vampire card from your
    /// hand onto the battlefield tapped and attacking. It gains indestructible until end of turn."
    BloodForVampire,
    /// Nahiri: "You may attach an Equipment you control to it" (the token just created).
    AttachEquipmentToToken,
    /// Nahiri: "You may put an Equipment card from your hand or graveyard onto the battlefield."
    PutEquipment,
    /// Lord Windgrace: discard a card.
    DiscardOne,
    /// Lord Windgrace: "If a land card is discarded this way, draw an additional card."
    DrawIfLandDiscarded,
    /// The Prismatic Bridge: reveal cards from the top of your library until you reveal a creature or
    /// planeswalker card. Put it onto the battlefield and the rest on the bottom in a random order.
    RevealUntilCreatureOrPlaneswalker,
    /// Jared: return the card in slot 0 to its owner's hand. If it was all colors, draw a card and
    /// create two of this token.
    ReturnThenRewardAllColors { treasure: usize },
}

/// What this lane asks. No kind names a card that the other players can't see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr4Ask {
    /// `Pick` the card in your graveyard to return to your hand.
    AuraOrEquipmentToHand,
    /// `Pick` the first of the two Blood tokens to sacrifice, or `No`.
    FirstBlood,
    /// `Pick` the second one.
    SecondBlood,
    /// `Pick` the Vampire card in your hand to put onto the battlefield, or `No`.
    VampireFromHand,
    /// What it enters attacking: `ChoosePlayer`, or `Pick` a planeswalker or battle.
    AttackWhat,
    /// `Pick` the Equipment to attach to the new token, or `No`.
    EquipmentForToken,
    /// `Pick` which of the new tokens it's attached to.
    WhichToken,
    /// `Pick` the Equipment card in your hand or graveyard, or `No`.
    EquipmentToBattlefield,
    /// `Pick` the card in your hand to discard.
    Discard,
    /// `Yes` pays {0} rather than the cycling cost, `No` pays that cost.
    FreeCycling,
}

#[derive(Clone, Debug, Default)]
pub struct W4cCmdr4State {
    pub on: bool,
    /// The question asked last, and its source and player.
    ask: Option<(W4cCmdr4Ask, ObjId, PlayerId)>,
    /// What was picked before the current question: a Blood token, the Vampire card, the Equipment.
    first: Option<ObjId>,
    land_discarded: bool,
    /// The last turn each player cycled a card in.
    cycled_turn: Seats<u32>,
    /// The cycling ability `FreeCycling` asks about, or the one being activated for {0}.
    cycling: Option<(ObjId, usize)>,
    free: bool,
}

impl Game {
    pub(super) fn w4cm_note_def(&mut self, def: usize) {
        let d: &CardDef = &self.defs[def];
        self.w4cm.on |= d.mana_ext.w4c_cmdr4 != W4cCmdr4Ext::default()
            || d.triggers
                .iter()
                .any(|t| t.when == When::W4cEnchantedOrEquippedCreatureAttacks);
    }

    // ---- questions ----

    /// Asks `p`, or goes on with `No` when there is nothing (else) to answer.
    fn w4cm_ask(&mut self, p: PlayerId, source: ObjId, ask: W4cCmdr4Ask) {
        self.w4cm.ask = Some((ask, source, p));
        if matches!(self.w4cm_legal()[..], [] | [Action::No]) {
            self.w4cm_decide(Action::No);
            return;
        }
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W4cCmdr4Pick(ask),
            },
        );
    }

    pub(super) fn w4cm_legal(&self) -> Vec<Action> {
        let Some((ask, _, p)) = self.w4cm.ask else {
            return Vec::new();
        };
        let (cards, no) = match ask {
            W4cCmdr4Ask::AuraOrEquipmentToHand => {
                let cards = self.players[p].graveyard.iter().copied();
                let fits = |&c: &ObjId| self.has_subtype(c, "Aura") || self.has_subtype(c, "Equipment");
                (cards.filter(fits).collect(), false)
            }
            W4cCmdr4Ask::FirstBlood => (self.w4cm_bloods(p), true),
            W4cCmdr4Ask::SecondBlood => {
                let mut v = self.w4cm_bloods(p);
                v.retain(|&x| Some(x) != self.w4cm.first);
                (v, false)
            }
            W4cCmdr4Ask::VampireFromHand => {
                let cards = self.players[p].hand.iter().copied();
                let fits = |&c: &ObjId| self.has_subtype(c, "Vampire") && self.def_of(c).types.is_permanent();
                (cards.filter(fits).collect(), true)
            }
            W4cCmdr4Ask::AttackWhat => {
                let (players, cards) = self.w4cm_attackable(p);
                return players
                    .into_iter()
                    .map(Action::ChoosePlayer)
                    .chain(cards.into_iter().map(Action::Pick))
                    .collect();
            }
            W4cCmdr4Ask::EquipmentForToken => {
                let tokens = self.w4cm_new_tokens();
                let cards = self.permanents(p).filter(|&x| {
                    self.has_subtype(x, "Equipment") && tokens.iter().any(|&t| self.lpf_can_attach(x, t, p))
                });
                (cards.collect(), true)
            }
            W4cCmdr4Ask::WhichToken => {
                let mut v = self.w4cm_new_tokens();
                v.retain(|&t| self.w4cm.first.is_some_and(|x| self.lpf_can_attach(x, t, p)));
                (v, false)
            }
            W4cCmdr4Ask::EquipmentToBattlefield => {
                let me = &self.players[p];
                let cards = me.hand.iter().chain(&me.graveyard).copied();
                let fits =
                    |&c: &ObjId| self.has_subtype(c, "Equipment") && self.def_of(c).types.is_permanent();
                (cards.filter(fits).collect(), true)
            }
            W4cCmdr4Ask::Discard => (self.players[p].hand.clone(), false),
            W4cCmdr4Ask::FreeCycling => return vec![Action::Yes, Action::No],
        };
        cards
            .into_iter()
            .map(Action::Pick)
            .chain(no.then_some(Action::No))
            .collect()
    }

    pub(super) fn w4cm_decide(&mut self, a: Action) {
        let Some((ask, src, p)) = self.w4cm.ask.take() else {
            return;
        };
        let first = self.w4cm.first.take();
        match (ask, a) {
            (W4cCmdr4Ask::AuraOrEquipmentToHand, Action::Pick(c)) => self.move_to(c, Zone::Hand),
            (W4cCmdr4Ask::FirstBlood, Action::Pick(c)) => {
                self.w4cm.first = Some(c);
                self.w4cm_ask(p, src, W4cCmdr4Ask::SecondBlood);
            }
            (W4cCmdr4Ask::SecondBlood, Action::Pick(c)) => {
                // Both at once: chosen first, then sacrificed.
                for x in first.into_iter().chain([c]) {
                    self.move_to(x, Zone::Graveyard);
                    self.sacrificed(x, p);
                }
                self.w4cm_ask(p, src, W4cCmdr4Ask::VampireFromHand);
            }
            (W4cCmdr4Ask::VampireFromHand, Action::Pick(c)) => {
                let (players, cards) = self.w4cm_attackable(p);
                if let ([q], []) = (&players[..], &cards[..]) {
                    return self.w4cm_enter_attacking(p, c, *q, None);
                }
                self.w4cm.first = Some(c);
                self.w4cm_ask(p, src, W4cCmdr4Ask::AttackWhat);
            }
            (W4cCmdr4Ask::AttackWhat, a) => {
                let Some(c) = first else {
                    return;
                };
                match a {
                    Action::ChoosePlayer(q) => self.w4cm_enter_attacking(p, c, q, None),
                    Action::Pick(x) => {
                        let q = self.attacked_through(x);
                        self.w4cm_enter_attacking(p, c, q, Some(x));
                    }
                    _ => {}
                }
            }
            (W4cCmdr4Ask::EquipmentForToken, Action::Pick(x)) => {
                self.w4cm.first = Some(x);
                self.w4cm.ask = Some((W4cCmdr4Ask::WhichToken, src, p));
                match self.w4cm_legal()[..] {
                    [only] => self.w4cm_decide(only), // the one token made, nearly always
                    _ => self.w4cm_ask(p, src, W4cCmdr4Ask::WhichToken),
                }
            }
            (W4cCmdr4Ask::WhichToken, Action::Pick(to)) => {
                if let Some(x) = first {
                    let zcc = self.obj(to).zcc;
                    let o = self.obj_mut(x);
                    o.attached_to = Some((to, zcc));
                    o.enchanted_player = None;
                }
            }
            (W4cCmdr4Ask::EquipmentToBattlefield, Action::Pick(c)) => self.move_to_under(c, p),
            (W4cCmdr4Ask::Discard, Action::Pick(c)) => {
                self.w4cm.land_discarded = self.def_of(c).types.land;
                self.move_to(c, Zone::Graveyard);
            }
            (W4cCmdr4Ask::FreeCycling, a) => {
                let Some((id, n)) = self.w4cm.cycling.take() else {
                    return;
                };
                if a == Action::Yes {
                    self.w4cm_cycle_for_zero(p, id, n);
                } else {
                    self.activate(p, id, n, None);
                }
            }
            _ => {}
        }
    }

    /// The card already chosen from a hand, which every guess at hidden cards keeps as it is.
    pub(super) fn w4cm_pinned(&self) -> Option<ObjId> {
        let attacking = matches!(self.w4cm.ask, Some((W4cCmdr4Ask::AttackWhat, ..)));
        self.w4cm.first.filter(|_| attacking)
    }

    // ---- what the questions choose among ----

    fn w4cm_bloods(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.is_token(x) && self.has_subtype(x, "Blood") && !self.cant_be_sacrificed(x))
            .collect()
    }

    fn w4cm_new_tokens(&self) -> Vec<ObjId> {
        let here = |&t: &ObjId| self.obj(t).zone == Zone::Battlefield;
        self.last_created.iter().copied().filter(here).collect()
    }

    /// The players, planeswalkers and battles a creature `p` controls can enter attacking (CR 508.4).
    fn w4cm_attackable(&self, p: PlayerId) -> (Vec<PlayerId>, Vec<ObjId>) {
        let players: Vec<PlayerId> = self.opponents(p).collect();
        let cards = self
            .battlefield
            .iter()
            .copied()
            .filter(|&w| {
                (self.types_of(w).planeswalker
                    && players.contains(&self.obj(w).controller)
                    && !self.lpcl_cant_be_attacked(w))
                    || self.battle_protector(w).is_some_and(|q| players.contains(&q))
            })
            .collect();
        (players, cards)
    }

    /// Puts `c` onto the battlefield tapped and attacking `q`, or `at`; indestructible this turn.
    fn w4cm_enter_attacking(&mut self, p: PlayerId, c: ObjId, q: PlayerId, at: Option<ObjId>) {
        self.put_onto_battlefield_attacking(c, p);
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        let creature = self.types_of(c).creature;
        let multi = self.multi_combat_now();
        if let Some(cb) = self.combat.as_mut() {
            if !creature {
                cb.attackers.retain(|&x| x != c); // CR 508.4: only a creature can be attacking
            } else {
                if multi {
                    cb.attacked.push((c, q));
                }
                if let Some(w) = at {
                    cb.at_planeswalker.push((c, w));
                }
            }
        }
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power: 0,
            toughness: 0,
            keywords: Keywords::INDESTRUCTIBLE,
            dies: None,
        });
    }

    // ---- effects ----

    pub(super) fn w4cm_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCmdr4Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCmdr4Effect::TokensPerManaSpent { def } => {
                let n = self.obj(src).mana_spent;
                self.w4cm_tokens(item, legal, def, n as usize);
            }
            W4cCmdr4Effect::TokensPerPlayerWhoLostLife { def } => {
                let n = self.seats().filter(|&q| self.life_lost_now(q) > 0).count();
                self.w4cm_tokens(item, legal, def, n);
            }
            W4cCmdr4Effect::ReturnAuraOrEquipment => {
                self.w4cm_ask(p, src, W4cCmdr4Ask::AuraOrEquipmentToHand);
            }
            W4cCmdr4Effect::BloodForVampire => {
                if self.w4cm_bloods(p).len() >= 2 {
                    self.w4cm_ask(p, src, W4cCmdr4Ask::FirstBlood);
                }
            }
            W4cCmdr4Effect::AttachEquipmentToToken => {
                self.w4cm_ask(p, src, W4cCmdr4Ask::EquipmentForToken);
            }
            W4cCmdr4Effect::PutEquipment => {
                self.w4cm_ask(p, src, W4cCmdr4Ask::EquipmentToBattlefield);
            }
            W4cCmdr4Effect::DiscardOne => {
                self.w4cm.land_discarded = false;
                self.w4cm_ask(p, src, W4cCmdr4Ask::Discard);
            }
            W4cCmdr4Effect::DrawIfLandDiscarded => {
                if std::mem::take(&mut self.w4cm.land_discarded) {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                }
            }
            W4cCmdr4Effect::RevealUntilCreatureOrPlaneswalker => self.w4cm_reveal_until(p),
            W4cCmdr4Effect::ReturnThenRewardAllColors { treasure } => {
                let Some(c) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                let all = self.colors_of(c).iter().all(|&k| k); // as it was in the graveyard
                self.move_to(c, Zone::Hand);
                if all {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                    self.w4cm_tokens(item, legal, treasure, 2);
                }
            }
        }
    }

    fn w4cm_tokens(&mut self, item: &StackItem, legal: &[bool], def: usize, n: usize) {
        if n > 0 {
            let (who, n) = (Who::You, n.min(255) as u8);
            self.run_effect(item, legal, Effect::CreateToken { who, def, n });
        }
    }

    fn w4cm_reveal_until(&mut self, p: PlayerId) {
        let mut rest = Vec::new();
        let mut found = None;
        while let Some(&c) = self.players[p].library.last() {
            let t = self.types_of(c);
            if t.creature || t.planeswalker {
                found = Some(c);
                break;
            }
            self.players[p].library.pop();
            rest.push(c);
        }
        if let Some(c) = found {
            self.move_to(c, Zone::Battlefield);
        }
        self.rng.shuffle(&mut rest);
        for c in rest {
            self.players[p].library.insert(0, c);
        }
    }

    // ---- hooks ----

    /// Dogmeat: once for each creature just declared as an attacker that's enchanted or equipped.
    pub(super) fn w4cm_attackers_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for a in attackers {
            if self.lpf_enchanted_or_equipped(a) {
                self.fire(self.active, When::W4cEnchantedOrEquippedCreatureAttacks, None);
            }
        }
    }

    /// Esika: whether `id` has "{T}: Add one mana of any color" from another permanent of `p`'s.
    pub(super) fn w4cm_taps_any_color(&self, p: PlayerId, id: ObjId) -> bool {
        let t = self.types_of(id);
        t.legendary
            && t.creature
            && self.permanents(p).any(|x| {
                x != id
                    && self.def_of(x).mana_ext.w4c_cmdr4.other_legends_tap_any_color
                    && !self.lost_abilities(x)
            })
    }

    /// Whether `c` is a commander in the command zone whose nonland back face can be cast.
    pub(super) fn w4cm_has_command_back(&self, c: ObjId) -> bool {
        let o = self.obj(c);
        let d = &self.defs[o.def];
        o.zone == Zone::Command
            && !o.transformed
            && d.mana_ext.w4c_cmdr4.back_from_command_zone
            && d.back.as_ref().is_some_and(|b| !b.types.land)
    }

    /// Whether `p` can cast it now, for its mana cost and the commander tax (CR 903.8).
    pub(super) fn w4cm_command_back_castable(&self, p: PlayerId, c: ObjId, timing_ok: bool) -> bool {
        if !timing_ok || !self.w4cm_has_command_back(c) || self.cant_cast_now(p) {
            return false;
        }
        let creature = self.defs[self.obj(c).def]
            .back
            .as_ref()
            .is_some_and(|b| b.types.creature);
        if self.lppb.lock_seen && self.lppb_spell_locked_as(p, creature) {
            return false; // Deafening Silence
        }
        let mut g = self.clone();
        g.obj_mut(c).transformed = true;
        g.mode_affordable(p, c, CastMode::default())
    }

    /// Whether `p` may cycle the card `id` in hand with its ability `n` for {0}: Gavi, and no card
    /// cycled yet this turn. {0} takes the place of the whole cycling cost (CR 702.29a), life and
    /// sacrifices too; what other cards add to the cost is still paid (CR 118.9d).
    pub(super) fn w4cm_free_cycling(&self, p: PlayerId, id: ObjId, n: usize) -> bool {
        if !self.w4cm.on || self.obj(id).zone != Zone::Hand || self.w4cm.cycled_turn[p] == self.turn {
            return false;
        }
        let Some(a) = self.def_of(id).activated.get(n) else {
            return false;
        };
        if !W3cDAbilityCost::is_cycling(self.def_of(id), a)
            || self.abolished(p, id)
            || !self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.w4c_cmdr4.first_cycling_free && !self.lost_abilities(x))
        {
            return false;
        }
        let (cost, exclude, source, _) = self.activation_bill(p, id, &for_zero(a), None, 0, None);
        self.can_pay_for(p, &cost, exclude, PayFor::Ability(source))
    }

    /// Offers those the plain listing doesn't: their own cost can't be paid, or isn't just mana.
    /// Cycling with {X} is `Activate` here, for {0} with X = 0 (CR 107.3b).
    pub(super) fn w4cm_free_cyclings(&self, p: PlayerId, v: &mut Vec<Action>) {
        for &id in &self.players[p].hand {
            for n in 0..self.def_of(id).activated.len() {
                let a = Action::Activate(id, n);
                if self.w4cm_free_cycling(p, id, n) && !v.contains(&a) {
                    v.push(a);
                }
            }
        }
    }

    /// `Action::Activate` for such a card: asks which cost to pay when both can be.
    pub(super) fn w4cm_cycle(&mut self, p: PlayerId, id: ObjId, n: usize) {
        let mut g = self.clone();
        g.w4cm.on = false;
        if g.activations(p).contains(&Action::Activate(id, n)) {
            self.w4cm.cycling = Some((id, n));
            self.w4cm_ask(p, id, W4cCmdr4Ask::FreeCycling);
        } else {
            self.w4cm_cycle_for_zero(p, id, n);
        }
    }

    fn w4cm_cycle_for_zero(&mut self, p: PlayerId, id: ObjId, n: usize) {
        self.w4cm.free = true;
        self.w4cm.cycling = Some((id, n));
        let item = StackItem {
            kind: StackKind::Activated(n),
            ..Game::casting(id, p)
        };
        self.passes = 0;
        self.pay_activation(p, id, n, None, 0);
        if self.pay_failed.is_some() {
            return; // unpayable: `apply` rolls it back
        }
        self.push_item(item);
        self.give_priority(p);
    }

    /// Ability `n` of `id` as it's paid for: {0} in place of its cost if that was chosen.
    pub(super) fn w4cm_cycling_cost(&mut self, id: ObjId, n: usize, a: Activated) -> Activated {
        if self.w4cm.free && self.w4cm.cycling == Some((id, n)) {
            self.w4cm.free = false;
            self.w4cm.cycling = None;
            return for_zero(&a);
        }
        a
    }

    pub(super) fn w4cm_cycled(&mut self, p: PlayerId, id: ObjId, a: &Activated) {
        if W3cDAbilityCost::is_cycling(self.def_of(id), a) {
            self.w4cm.cycled_turn[p] = self.turn;
        }
    }
}

/// The cycling ability `a` with no cost but discarding the card.
fn for_zero(a: &Activated) -> Activated {
    Activated {
        from_hand_discard: true,
        ability: a.ability.clone(),
        ..Activated::default()
    }
}
