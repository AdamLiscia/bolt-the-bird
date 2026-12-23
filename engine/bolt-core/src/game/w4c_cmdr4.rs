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
    /// Gavi: "You may pay {0} rather than pay the cycling cost of the first card you cycle each turn."
    pub first_cycling_free: bool,
    /// Ulalek: how many of each color's pips in its cost are {C/W}, {C/U}, ... (CR 107.4e): each can
    /// be paid with one colorless mana instead.
    pub colorless_hybrid: [u8; 5],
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
    /// Lord Windgrace: return the targeted cards from the graveyard to the battlefield, all at once.
    ReturnTargets,
    /// Lord Windgrace: "If a land card is discarded this way, draw an additional card."
    DrawIfLandDiscarded,
    /// The Prismatic Bridge: reveal cards from the top of your library until you reveal a creature or
    /// planeswalker card. Put it onto the battlefield and the rest on the bottom in a random order.
    RevealUntilCreatureOrPlaneswalker,
    /// Jared: return the card in slot 0 to its owner's hand. If it was all colors, draw a card and
    /// create two of this token.
    ReturnThenRewardAllColors { treasure: usize },
    /// Ulalek: "copy all spells you control, then copy all other activated and triggered abilities
    /// you control. You may choose new targets for the copies."
    CopyAllSpellsThenAbilities,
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
    /// Which copy goes onto the stack next, under the later ones (CR 405.3): `Mode(i)` is
    /// `Game::w4cm_to_copy()[i]`.
    CopyNext,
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
    /// What Ulalek has still to copy: the spells, then the abilities.
    spells: Vec<StackItem>,
    abilities: Vec<StackItem>,
}

impl Game {
    pub(super) fn w4cm_note_def(&mut self, def: usize) {
        let d: &CardDef = &self.defs[def];
        self.w4cm.on |= d.mana_ext.w4c_cmdr4 != W4cCmdr4Ext::default()
            || d.triggers
                .iter()
                .any(|t| t.when == When::W4cEnchantedOrEquippedCreatureAttacks);
        let copies = Effect::LaneW4cCmdr4(W4cCmdr4Effect::CopyAllSpellsThenAbilities);
        self.w4c2.on |= d.triggers.iter().any(|t| t.ability.effects.contains(&copies));
        // its copies: game/w4c_c2.rs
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
            W4cCmdr4Ask::CopyNext => {
                let n = self.w4cm_to_copy().len().min(256);
                return (0..n).map(|i| Action::Mode(i as u8)).collect();
            }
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
            (W4cCmdr4Ask::CopyNext, Action::Mode(i)) => {
                self.w4cm_copy(p, i as usize);
                self.w4cm_copy_rest(p, src);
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
                let n = self
                    .w4cm_seats_ever()
                    .filter(|&q| self.life_lost_now(q) > 0)
                    .count();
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
            W4cCmdr4Effect::ReturnTargets => {
                let mut back: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .collect();
                back.retain(|&c| self.obj(c).zone == Zone::Graveyard);
                for &c in &back {
                    self.move_to_under(c, p);
                }
                self.entered_together(&back); // CR 603.6a: each sees the others enter
            }
            W4cCmdr4Effect::DrawIfLandDiscarded => {
                if std::mem::take(&mut self.w4cm.land_discarded) {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n: 1 });
                }
            }
            W4cCmdr4Effect::RevealUntilCreatureOrPlaneswalker => self.w4cm_reveal_until(p),
            W4cCmdr4Effect::CopyAllSpellsThenAbilities => {
                // This ability has left the stack to resolve, so all there are "other" ones.
                let mine = self.items.iter().rev().filter(|i| i.controller == p).cloned();
                let (spells, abilities) =
                    mine.partition(|i| matches!(i.kind, StackKind::Spell | StackKind::SpellCopy));
                self.w4cm.spells = spells;
                self.w4cm.abilities = abilities;
                self.w4cm_copy_rest(p, src);
            }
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

    /// Every player the game began with, those who have left included (CR 800.4i). After the merge with
    /// lane bugs102: use `Game::seats_ever` (game/seats.rs) and drop this one.
    fn w4cm_seats_ever(&self) -> std::ops::Range<PlayerId> {
        0..self.n_players()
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

    /// What `W4cCmdr4Ask::CopyNext` chooses among, the topmost on the stack first.
    pub fn w4cm_to_copy(&self) -> &[StackItem] {
        if self.w4cm.spells.is_empty() {
            &self.w4cm.abilities
        } else {
            &self.w4cm.spells
        }
    }

    /// Copies the rest, asking for the order wherever it can matter.
    fn w4cm_copy_rest(&mut self, p: PlayerId, src: ObjId) {
        while let Some(first) = self.w4cm_to_copy().first() {
            if self.w4cm_to_copy().iter().any(|i| i != first) {
                return self.w4cm_ask(p, src, W4cCmdr4Ask::CopyNext);
            }
            self.w4cm_copy(p, 0);
        }
    }

    fn w4cm_copy(&mut self, p: PlayerId, i: usize) {
        if !self.w4cm.spells.is_empty() {
            let spell = self.w4cm.spells.remove(i);
            if !self.def_of(spell.source).zones.cant_be_copied {
                self.w4c2_copy_spell(p, &spell, None);
            }
        } else {
            let ability = self.w4cm.abilities.remove(i);
            self.w4c2_copy_ability(p, &ability, 1);
        }
    }

    // ---- hooks ----

    /// `cost`, what the spell `c` costs, with its {C/W}-like pips (now plain colored ones) each paid
    /// with colorless or colored mana: the first way `p` can pay, as few colorless as possible.
    pub(super) fn w4cm_colorless_hybrid(&self, p: PlayerId, c: ObjId, cost: ManaCost) -> ManaCost {
        let hybrid = self.def_of(c).mana_ext.w4c_cmdr4.colorless_hybrid;
        let pips: Vec<usize> = (0..5)
            .flat_map(|k| std::iter::repeat_n(k, hybrid[k].min(cost.colored[k]) as usize))
            .collect();
        let mut ways: Vec<u32> = (0..1 << pips.len()).collect();
        ways.sort_by_key(|w| w.count_ones());
        let priced = ways.into_iter().map(|w| {
            let mut way = cost;
            for (_, &k) in pips.iter().enumerate().filter(|(n, _)| w & (1 << n) != 0) {
                way.colored[k] -= 1;
                way.colorless += 1;
            }
            way
        });
        let mut payable = priced.filter(|way| self.can_pay_for(p, way, None, PayFor::Spell(c)));
        payable.next().unwrap_or(cost)
    }

    /// Dogmeat: once for each creature just declared as an attacker that's enchanted or equipped.
    pub(super) fn w4cm_attackers_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for a in attackers {
            if self.lpf_enchanted_or_equipped(a) {
                self.fire(self.active, When::W4cEnchantedOrEquippedCreatureAttacks, None);
            }
        }
    }

    /// Whether `c` is a modal double-faced commander in the command zone whose back face can be cast
    /// (CR 712.8b, 712.8c, 903.8): the backs `back_face_castable` takes from a hand, so never a land.
    pub(super) fn w4cm_has_command_back(&self, c: ObjId) -> bool {
        let o = self.obj(c);
        let d = &self.defs[o.def];
        o.zone == Zone::Command
            && !o.transformed
            && d.modal_back
            && d.modes.is_empty()
            && d.back.as_ref().is_some_and(|b| {
                !b.types.land && (b.types.is_permanent() || b.spell.is_some()) && !b.aura && b.cost.x == 0
            })
    }

    /// Whether `p` can cast it now, for the back's mana cost and the commander tax.
    pub(super) fn w4cm_command_back_castable(&self, p: PlayerId, c: ObjId, timing_ok: bool) -> bool {
        let Some(b) = self.defs[self.obj(c).def].back.as_ref() else {
            return false;
        };
        if !self.w4cm_has_command_back(c)
            || !(timing_ok || b.keywords.has(Keywords::FLASH) || b.types.instant)
            || self.cant_cast_now(p)
            || (self.lppb.lock_seen && self.lppb_spell_locked_as(p, b.types.creature))
        {
            return false; // (the last: Deafening Silence)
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
        self.snapshot_activated(id, n);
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
