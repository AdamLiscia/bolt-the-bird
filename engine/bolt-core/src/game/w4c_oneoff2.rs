//! Cards push 4, core lane oneoff2: small pieces that one card each needed.
//!
//! - Cards exiled with a permanent that return under their owners' control (Trove Warden, Endless
//!   Sands), and targets that all leave and then all return (Brago, King Eternal).
//! - A card returned under your control with a keyword it keeps (Fated Return).
//! - An Aura from your hand onto a creature, when equipped creature deals combat damage (Holy
//!   Avenger).
//! - Renown (CR 702.112; Relic Seeker).
//! - One card of each permanent type from your graveyard (Revival Experiment).
//! - Foretold cards counted, and mana only for foretelling and for spells with foretell (Niko
//!   Defies Destiny).
//! - An ability only the attacked player may activate, which moves the attack (Capricopian).
//!
//! Every card that returns goes through [`Game::w4c_oneoff2_return`]. Once lane bugs8 is merged,
//! `w4c_bugs8_returns` belongs there: until then a returning Aura isn't asked what it enchants.

use super::*;

/// This lane's effects ([`Effect::LaneW4cOneoff2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoff2Effect {
    /// Exile the permanent or graveyard card in this slot, "exiled with" the source.
    ExileSlotWithSource(u8),
    /// Each card (`creatures`: each creature card) exiled with the source onto the battlefield under
    /// its owner's control. The source may have left: died, or sacrificed as a cost.
    ReturnExiledWithSource { creatures: bool },
    /// The graveyard card in this slot onto the battlefield under your control. It gains these
    /// keywords, with no duration.
    ReanimateGaining { slot: u8, keywords: Keywords },
    /// Exile every target, then return those cards under their owners' control.
    BlinkTargets,
    /// You may put an Aura card from your hand onto the battlefield attached to the permanent in
    /// this slot.
    MayPutAuraFromHandOnto(u8),
    /// Renown N: that many +1/+1 counters on the source, and it becomes renowned.
    Renown(i32),
    /// For each permanent type, choose up to one card of that type in your graveyard.
    ChooseCardOfEachPermanentType,
    /// The cards chosen onto the battlefield under your control.
    ReturnChosen,
    /// You lose this much life for each card returned by `ReturnChosen`.
    LoseLifePerReturned(i32),
    /// You gain this much life for each foretold card you own in exile.
    GainLifePerForetold(i32),
    /// Add one mana of this color (WUBRG). Spend it only to foretell cards or cast spells that have
    /// foretell.
    ForetellMana(u8),
    /// You may reselect which player the source is attacking.
    MayReselectAttackedPlayer,
}

/// This lane's triggers ([`When::W4cOneoff2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoff2When {
    /// The source becomes renowned.
    BecomesRenowned,
    /// Equipped creature deals combat damage, to anything: once for each damage step. The creature
    /// is in the first slot (a `triggering` filter).
    EquippedDealsCombatDamage,
}

/// This lane's conditions ([`Condition::W4cOneoff2If`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoff2Cond {
    /// The source isn't renowned.
    NotRenowned,
    /// It's the declare attackers step, and the source is attacking you (not a planeswalker or a
    /// battle).
    AttackedBySourceInDeclareAttackers,
}

/// What this lane asks ([`LpPbWhy::W4cOneoff2Pick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOneoff2Ask {
    /// `Pick` an Aura card of your hand for this permanent (its zcc), or `No`.
    AuraOnto(ObjId, u32),
    /// `Pick` a card of this permanent type in your graveyard, or `No`.
    CardOfKind(u8),
    /// `ChoosePlayer` whom the source attacks instead, or `No`.
    AttackedPlayer,
}

/// The permanent types, in the order they're asked about.
const KINDS: [fn(&Types) -> bool; 6] = [
    |t| t.artifact,
    |t| t.battle,
    |t| t.creature,
    |t| t.enchantment,
    |t| t.land,
    |t| t.planeswalker,
];

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cOneoff2State {
    /// A card with `EquippedDealsCombatDamage` was seen.
    equipped_watch: bool,
    /// Renowned permanents, by object and zone-change count (CR 702.112b).
    renowned: Vec<(ObjId, u32)>,
    /// Revival Experiment: the cards chosen, with their zone-change counts in the graveyard.
    chosen: Vec<(ObjId, u32)>,
    /// Set while the mana being worked out is for foretelling a card (atomic, so `Game` stays `Sync`).
    foretelling: seats::DefenderProbe,
}

impl Game {
    pub(super) fn w4c_oneoff2_note_def(&mut self, def: usize) {
        let when = When::W4cOneoff2(W4cOneoff2When::EquippedDealsCombatDamage);
        self.w4c_oneoff2.equipped_watch |= self.defs[def].triggers.iter().any(|t| t.when == when);
    }

    /// Whether `source` is attacking `p` in the declare attackers step, or isn't renowned.
    pub(super) fn w4c_oneoff2_condition(&self, c: W4cOneoff2Cond, p: PlayerId, source: ObjId) -> bool {
        match c {
            W4cOneoff2Cond::NotRenowned => {
                let me = (source, self.obj(source).zcc);
                !self.w4c_oneoff2.renowned.contains(&me)
            }
            W4cOneoff2Cond::AttackedBySourceInDeclareAttackers => {
                self.step == Step::DeclareAttackers
                    && self.combat.as_ref().is_some_and(|c| {
                        c.attackers.contains(&source) && !c.at_planeswalker.iter().any(|e| e.0 == source)
                    })
                    && self.obj(source).zone == Zone::Battlefield
                    && self.defending_player(source) == p
            }
        }
    }

    /// The mana being worked out is for an ability that foretells (`foretell`), or isn't. Every bill of
    /// an ability says so (`activation_bill`), and the list of legal actions for each ability.
    pub(super) fn w4c_oneoff2_paying_for(&self, foretell: bool) {
        self.w4c_oneoff2.foretelling.set(foretell.then_some(0));
    }

    /// Whether Niko's mana may pay for this: a spell with foretell, or foretelling a card.
    pub(super) fn w4c_oneoff2_foretell_mana_ok(&self, spell: PayFor) -> bool {
        match spell {
            PayFor::Spell(c) => self.def_of(c).mana_ext.foretell.is_some(),
            PayFor::Ability(c) => {
                self.obj(c).zone == Zone::Hand && self.w4c_oneoff2.foretelling.get().is_some()
            }
            _ => false,
        }
    }

    /// Combat damage was dealt at once (the events from `events_before` on): each Equipment on a
    /// creature that dealt any triggers once.
    pub(super) fn w4c_oneoff2_combat_damage(&mut self, events_before: usize) {
        if !self.w4c_oneoff2.equipped_watch {
            return;
        }
        let mut dealt: Vec<ObjId> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage { source, amount, .. } = *e {
                if amount > 0 && !dealt.contains(&source) {
                    dealt.push(source);
                }
            }
        }
        let when = When::W4cOneoff2(W4cOneoff2When::EquippedDealsCombatDamage);
        for e in self.battlefield.clone() {
            let Some((c, zcc)) = self.obj(e).attached_to else {
                continue;
            };
            if self.obj(c).zcc != zcc || !dealt.contains(&c) {
                continue;
            }
            let before = self.triggered.len();
            self.fire_source(e, when);
            for t in &mut self.triggered[before..] {
                t.targets = vec![Chosen::Object(c, zcc)];
            }
        }
    }

    /// `cards`, each with the player who'll control it, return from exile or a graveyard to the
    /// battlefield together. A token that left can't come back (CR 111.8).
    fn w4c_oneoff2_return(&mut self, cards: &[(ObjId, PlayerId)]) {
        let mut entered = Vec::new();
        for &(c, p) in cards {
            if self.is_token(c) || !matches!(self.obj(c).zone, Zone::Exile | Zone::Graveyard) {
                continue;
            }
            self.move_to_under(c, p);
            if self.obj(c).zone == Zone::Battlefield {
                entered.push(c);
            }
        }
        self.entered_together(&entered);
    }

    pub(super) fn w4c_oneoff2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cOneoff2Effect) {
        let (src, p) = (item.source, item.controller);
        // The source as it was when this went on the stack.
        let was = item.source_zcc.unwrap_or(self.obj(src).zcc);
        let here = self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == was;
        match e {
            W4cOneoff2Effect::ExileSlotWithSource(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let entry = (src, was, c, self.obj(c).zcc);
                    self.exiled_with.push(entry);
                }
            }
            W4cOneoff2Effect::ReturnExiledWithSource { creatures } => {
                // It has left (it died, or was the cost), so its count is one past the permanent's.
                // That can't be mistaken for another permanent: two in a row are never both on the
                // battlefield.
                let cards: Vec<(ObjId, PlayerId)> = self
                    .exiled_with
                    .iter()
                    .filter(|e| e.0 == src && (e.1 == was || e.1 + 1 == was))
                    .map(|e| (e.2, e.3))
                    .filter(|&(c, z)| self.obj(c).zone == Zone::Exile && self.obj(c).zcc == z)
                    .filter(|&(c, _)| {
                        let t = self.def_of(c).types;
                        t.is_permanent() && (!creatures || t.creature)
                    })
                    .map(|(c, _)| (c, self.obj(c).owner))
                    .collect();
                self.w4c_oneoff2_return(&cards);
            }
            W4cOneoff2Effect::ReanimateGaining { slot, keywords } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.w4c_oneoff2_return(&[(c, p)]);
                if self.obj(c).zone == Zone::Battlefield {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(keywords);
                }
            }
            W4cOneoff2Effect::BlinkTargets => {
                let mut out = Vec::new();
                for slot in 0..item.targets.len() {
                    let Some(c) = Game::slot_object(item, legal, slot as u8) else {
                        continue;
                    };
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        out.push((c, self.obj(c).owner));
                    }
                }
                self.w4c_oneoff2_return(&out);
            }
            W4cOneoff2Effect::MayPutAuraFromHandOnto(slot) => {
                let Some(to) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let zcc = self.obj(to).zcc;
                if !self.w4c_oneoff2_auras(p, to, zcc).is_empty() {
                    self.w4c_oneoff2_ask(src, p, W4cOneoff2Ask::AuraOnto(to, zcc));
                }
            }
            W4cOneoff2Effect::Renown(n) => {
                if here {
                    self.add_counters(src, n);
                    self.w4c_oneoff2.renowned.push((src, was));
                    self.fire_source(src, When::W4cOneoff2(W4cOneoff2When::BecomesRenowned));
                }
            }
            W4cOneoff2Effect::ChooseCardOfEachPermanentType => {
                self.w4c_oneoff2.chosen.clear();
                self.w4c_oneoff2_ask_kind(src, p, 0);
            }
            W4cOneoff2Effect::ReturnChosen => {
                let cards: Vec<(ObjId, PlayerId)> =
                    self.w4c_oneoff2.chosen.iter().map(|&(c, _)| (c, p)).collect();
                self.w4c_oneoff2_return(&cards);
            }
            W4cOneoff2Effect::LoseLifePerReturned(n) => {
                let returned = std::mem::take(&mut self.w4c_oneoff2.chosen)
                    .into_iter()
                    .filter(|&(c, z)| self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == z + 1)
                    .count() as i32;
                if returned > 0 {
                    self.lose_life(p, n * returned);
                }
            }
            W4cOneoff2Effect::GainLifePerForetold(n) => {
                let cards = self
                    .foretold
                    .iter()
                    .filter(|&&(c, z)| {
                        let o = self.obj(c);
                        o.owner == p && o.zone == Zone::Exile && o.zcc == z
                    })
                    .count() as i32;
                if cards > 0 {
                    self.gain_life(p, n * cards);
                }
            }
            W4cOneoff2Effect::ForetellMana(color) => {
                let mut mask = [false; 5];
                mask[color as usize] = true;
                self.add_restricted_mana(p, crate::effect::RestrictedManaUse::W4cForetell, mask, 1);
            }
            W4cOneoff2Effect::MayReselectAttackedPlayer => {
                if here && !self.w4c_oneoff2_other_attackable(src).is_empty() {
                    self.w4c_oneoff2_ask(src, p, W4cOneoff2Ask::AttackedPlayer);
                }
            }
        }
    }

    fn w4c_oneoff2_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cOneoff2Ask) {
        let why = LpPbWhy::W4cOneoff2Pick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// The Aura cards in `p`'s hand that could enchant `to`, if it's still the same object.
    fn w4c_oneoff2_auras(&self, p: PlayerId, to: ObjId, zcc: u32) -> Vec<ObjId> {
        if self.obj(to).zone != Zone::Battlefield || self.obj(to).zcc != zcc {
            return Vec::new();
        }
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.could_enchant(c, to, p)).collect()
    }

    /// The cards of permanent type `kind` in `p`'s graveyard, but for those chosen already.
    fn w4c_oneoff2_of_kind(&self, p: PlayerId, kind: u8) -> Vec<ObjId> {
        let chosen = |c: ObjId| self.w4c_oneoff2.chosen.iter().any(|e| e.0 == c);
        let cards = self.players[p].graveyard.iter().copied();
        cards
            .filter(|&c| KINDS[kind as usize](&self.def_of(c).types) && !chosen(c))
            .collect()
    }

    /// Asks about the first permanent type from `kind` on that `p` has a card of.
    fn w4c_oneoff2_ask_kind(&mut self, src: ObjId, p: PlayerId, kind: u8) {
        let next = (kind..KINDS.len() as u8).find(|&k| !self.w4c_oneoff2_of_kind(p, k).is_empty());
        if let Some(k) = next {
            self.w4c_oneoff2_ask(src, p, W4cOneoff2Ask::CardOfKind(k));
        }
    }

    /// The other players `a` could be attacking: not its controller. None when it isn't attacking,
    /// or when every attacker attacks the one defending player (two players).
    fn w4c_oneoff2_other_attackable(&self, a: ObjId) -> Vec<PlayerId> {
        let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&a));
        if !attacking || !self.multi_combat_now() {
            return Vec::new();
        }
        let (k, now) = (self.obj(a).controller, self.defending_player(a));
        let through = self
            .combat
            .as_ref()
            .is_some_and(|c| c.at_planeswalker.iter().any(|e| e.0 == a));
        self.opponents(k).filter(|&q| q != now || through).collect()
    }

    pub(super) fn w4c_oneoff2_legal(&self, ask: W4cOneoff2Ask, source: ObjId, p: PlayerId) -> Vec<Action> {
        let mut v: Vec<Action> = match ask {
            W4cOneoff2Ask::AuraOnto(to, zcc) => {
                let auras = self.w4c_oneoff2_auras(p, to, zcc);
                auras.into_iter().map(Action::Pick).collect()
            }
            W4cOneoff2Ask::CardOfKind(k) => {
                let cards = self.w4c_oneoff2_of_kind(p, k);
                cards.into_iter().map(Action::Pick).collect()
            }
            W4cOneoff2Ask::AttackedPlayer => {
                let players = self.w4c_oneoff2_other_attackable(source);
                players.into_iter().map(Action::ChoosePlayer).collect()
            }
        };
        v.push(Action::No);
        v
    }

    pub(super) fn w4c_oneoff2_answer(&mut self, ask: W4cOneoff2Ask, source: ObjId, p: PlayerId, a: Action) {
        match (ask, a) {
            (W4cOneoff2Ask::AuraOnto(to, zcc), Action::Pick(c)) => {
                self.put_aura_attached(c, to, zcc, p);
            }
            (W4cOneoff2Ask::CardOfKind(k), a) => {
                if let Action::Pick(c) = a {
                    let entry = (c, self.obj(c).zcc);
                    self.w4c_oneoff2.chosen.push(entry);
                }
                self.w4c_oneoff2_ask_kind(source, p, k + 1);
            }
            (W4cOneoff2Ask::AttackedPlayer, Action::ChoosePlayer(_)) => self.lppa_reselect(source, a),
            _ => {}
        }
    }
}
