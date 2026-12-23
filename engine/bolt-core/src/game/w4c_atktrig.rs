//! Cards push 4, core lane atktrig: attack triggers that know the attacking creature, the attacking
//! player and the defending player, and "attacks and isn't blocked" for any creature. Every hook
//! sits behind `W4cAtktrigState::on`, set by `Game::w4cat_note_def` when a card definition with a
//! `When::W4cAtktrig` trigger or a [`W4cAtktrigExt`] piece is added to the game.
//!
//! **The record.** Each trigger here carries, at every seat count:
//! - `StackItem::extra`: the creature that attacked (or the commander that entered), "it";
//! - `StackItem::amount`: that creature's zone-change count, so "it" is only ever that object;
//! - `StackItem::about`: the defending player of that creature (CR 508.5: the player it attacks,
//!   the controller of the planeswalker or the protector of the battle), or for "whenever enchanted
//!   player is attacked" the attacking player.
//!
//! `W4cAtktrigState::attacks` is the declaration itself, with the planeswalker or battle attacked.
//!
//! Attack triggers are created as all attackers have been declared (`Action::FinishAttacks`), when
//! what each attacks is known (a two-player `Action::AttackPlaneswalker` records its planeswalker
//! only after the creature was declared).

use super::*;
use crate::card::W4cAtktrigExt;
use crate::effect::{W4cAtktrigEffect, W4cAtktrigWhen};

/// One creature declared as an attacker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cAtktrigAttack {
    pub creature: ObjId,
    pub zcc: u32,
    /// Its defending player (CR 508.5).
    pub defender: PlayerId,
    /// The planeswalker or battle it attacks instead of a player, with its zone-change count.
    pub at: Option<(ObjId, u32)>,
}

/// A creature that left the battlefield: (it, its zone-change count, the turn, the Auras and
/// Equipment attached to it as it left).
type Left = (ObjId, u32, u32, Vec<ObjId>);

#[derive(Clone, Debug, Default)]
pub struct W4cAtktrigState {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// The latest declaration of attackers.
    pub attacks: Vec<W4cAtktrigAttack>,
    /// The creatures that left this turn with something attached (CR 608.2h).
    left: Vec<Left>,
    /// The choice in progress (`LpPbWhy::W4cAtktrig`).
    pick: Option<Asking>,
}

/// What a `LpPbWhy::W4cAtktrig` choice is. Every player may see it, so it names nothing hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAtktrigPick {
    /// Curse of Chaos, asked of the attacking player: `Pick` a card to discard (then they draw), or
    /// `No`.
    DiscardToDraw,
    /// Curse of Shallow Graves, asked of the attacking player: `Yes` creates the tapped `def` token.
    TappedToken { def: usize },
    /// Inniaz: `Pick` the nonland permanent `from` controls that `to` gains control of.
    TakenFromTheRight { to: PlayerId, from: PlayerId },
    /// Hunter's Axe: `Yes` gives the creature trample, `No` deathtouch.
    TrampleOrDeathtouch(ObjId),
}

#[derive(Clone, Debug)]
struct Asking {
    kind: W4cAtktrigPick,
    src: ObjId,
    player: PlayerId,
    cards: Vec<ObjId>,
    yes: bool,
    no: bool,
    /// Inniaz: the (new controller, player to their right) pairs still to choose for.
    left: Vec<(PlayerId, PlayerId)>,
    /// Inniaz: the permanents chosen, their zone-change counts and new controllers.
    taken: Vec<(ObjId, u32, PlayerId)>,
}

impl Asking {
    fn new(kind: W4cAtktrigPick, src: ObjId, player: PlayerId) -> Asking {
        Asking {
            kind,
            src,
            player,
            cards: Vec::new(),
            yes: false,
            no: false,
            left: Vec::new(),
            taken: Vec::new(),
        }
    }
}

impl Game {
    pub(super) fn w4cat_note_def(&mut self, def: usize) {
        let has = |d: &crate::card::CardDef| {
            d.lp_pb.w4c_atktrig != W4cAtktrigExt::default()
                || d.triggers.iter().any(|t| matches!(t.when, When::W4cAtktrig(_)))
        };
        let d = &self.defs[def];
        let on = has(d) || d.back.as_deref().is_some_and(has);
        self.w4cat.on |= on;
    }

    // ---- The triggers ----

    /// Every trigger of this lane on the battlefield: (its source, that one's controller, the
    /// trigger's number, its event).
    fn w4cat_watchers(&self) -> Vec<(ObjId, PlayerId, usize, W4cAtktrigWhen)> {
        let mut v = Vec::new();
        for q in self.seats() {
            for x in self.permanents(q) {
                let triggers = &self.def_of(x).triggers;
                if !triggers.iter().any(|t| matches!(t.when, When::W4cAtktrig(_))) || self.lost_abilities(x) {
                    continue;
                }
                for (n, t) in triggers.iter().enumerate() {
                    if let When::W4cAtktrig(w) = t.when {
                        v.push((x, q, n, w));
                    }
                }
            }
        }
        v
    }

    /// `x`'s trigger `n`, controlled by `p`, about the creature `it` and the player `about`.
    fn w4cat_push(&mut self, x: ObjId, p: PlayerId, n: usize, it: Option<ObjId>, about: Option<PlayerId>) {
        let amount = it.map_or(0, |c| self.obj(c).zcc as i32);
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: it,
            amount,
            about,
            ..Game::casting(x, p)
        });
    }

    /// All attackers were declared (at least one).
    pub(super) fn w4cat_attacks_declared(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let attacks: Vec<W4cAtktrigAttack> = c
            .attackers
            .iter()
            .map(|&a| W4cAtktrigAttack {
                creature: a,
                zcc: self.obj(a).zcc,
                defender: self.defending_player(a),
                at: c
                    .at_planeswalker
                    .iter()
                    .find(|e| e.0 == a)
                    .map(|e| (e.1, self.obj(e.1).zcc)),
            })
            .collect();
        self.w4cat.attacks = attacks.clone();
        let active = self.active;
        for (x, q, n, w) in self.w4cat_watchers() {
            match w {
                W4cAtktrigWhen::AttachedAttacks { granted, alone } => {
                    let host = self.obj(x).attached_to;
                    let Some(a) = attacks.iter().find(|a| host == Some((a.creature, a.zcc))) else {
                        continue;
                    };
                    // CR 506.5: it attacks alone if it's the only creature declared.
                    if alone && attacks.len() != 1 {
                        continue;
                    }
                    // An ability the creature has is its controller's (CR 113.8, 603.3a).
                    let p = if granted {
                        self.obj(a.creature).controller
                    } else {
                        q
                    };
                    self.w4cat_push(x, p, n, Some(a.creature), Some(a.defender));
                }
                W4cAtktrigWhen::EnchantedPlayerAttacked => {
                    // Attacking their planeswalker or a battle isn't attacking them.
                    let who = self.obj(x).enchanted_player;
                    if attacks.iter().any(|a| a.at.is_none() && Some(a.defender) == who) {
                        self.w4cat_push(x, q, n, None, Some(active));
                    }
                }
                W4cAtktrigWhen::YourFliersAttack(k) => {
                    let fliers = attacks
                        .iter()
                        .filter(|a| self.keywords(a.creature).has(Keywords::FLYING))
                        .count();
                    if q == active && fliers >= k as usize {
                        self.w4cat_push(x, q, n, None, None);
                    }
                }
                W4cAtktrigWhen::YourCommanderEntersOrAttacks => {
                    for a in &attacks {
                        if self.is_commander(a.creature) && self.obj(a.creature).controller == q {
                            self.w4cat_push(x, q, n, Some(a.creature), Some(a.defender));
                        }
                    }
                }
                W4cAtktrigWhen::ThisUnblocked | W4cAtktrigWhen::YourSubtypeUnblocked(_) => {}
            }
        }
    }

    /// Blockers were declared, or nobody could block (CR 509.3g): each attacking creature that isn't
    /// blocked, whatever it attacks.
    pub(super) fn w4cat_unblocked(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let unblocked: Vec<ObjId> = c
            .attackers
            .iter()
            .copied()
            .filter(|&a| !c.is_blocked(a))
            .collect();
        for (x, q, n, w) in self.w4cat_watchers() {
            for &a in &unblocked {
                let fires = match w {
                    W4cAtktrigWhen::ThisUnblocked => a == x,
                    W4cAtktrigWhen::YourSubtypeUnblocked(sub) => {
                        self.obj(a).controller == q && self.has_subtype(a, sub)
                    }
                    _ => false,
                };
                if fires {
                    let defender = self.defending_player(a);
                    self.w4cat_push(x, q, n, Some(a), Some(defender));
                }
            }
        }
    }

    /// `id` just entered the battlefield.
    pub(super) fn w4cat_entered(&mut self, id: ObjId) {
        if !self.is_commander(id) {
            return;
        }
        let p = self.obj(id).controller;
        for (x, q, n, w) in self.w4cat_watchers() {
            if w == W4cAtktrigWhen::YourCommanderEntersOrAttacks && q == p {
                self.w4cat_push(x, q, n, Some(id), None);
            }
        }
    }

    /// `id` is leaving the battlefield: what's attached to it is remembered (CR 608.2h).
    pub(super) fn w4cat_leaving(&mut self, id: ObjId) {
        let turn = self.turn;
        self.w4cat.left.retain(|e| e.2 == turn);
        let on_it = self.w4cat_attached(id);
        if !on_it.is_empty() {
            let zcc = self.obj(id).zcc;
            self.w4cat.left.push((id, zcc, turn, on_it));
        }
    }

    /// The Auras and Equipment attached to `id`.
    fn w4cat_attached(&self, id: ObjId) -> Vec<ObjId> {
        let host = Some((id, self.obj(id).zcc));
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to == host)
            .filter(|&x| {
                let d = self.def_of(x);
                d.aura
                    || d.reanimating_aura
                    || self.has_subtype(x, "Aura")
                    || self.has_subtype(x, "Equipment")
            })
            .collect()
    }

    /// Skulk (CR 702.118b): can't be blocked by creatures with greater power.
    pub(super) fn w4cat_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(attacker).lp_pb.w4c_atktrig.skulk
            && !self.lost_abilities(attacker)
            && self.power(blocker) > self.power(attacker)
    }

    // ---- "It" and "defending player" as a trigger resolves ----

    /// The creature the trigger is about, while it's still that object on the battlefield.
    fn w4cat_it(&self, item: &StackItem) -> Option<ObjId> {
        item.extra.filter(|&c| {
            let o = self.obj(c);
            o.zone == Zone::Battlefield && o.zcc as i32 == item.amount
        })
    }

    /// That creature's power, as it last existed if it left (CR 608.2h).
    fn w4cat_power(&self, item: &StackItem) -> i32 {
        match (self.w4cat_it(item), item.extra) {
            (Some(c), _) => self.power(c),
            (None, Some(c)) => self.obj(c).last_power,
            (None, None) => 0,
        }
    }

    /// Defending player: whom it's attacking now, or was before it left combat (CR 508.5a).
    fn w4cat_defender(&self, item: &StackItem) -> Option<PlayerId> {
        let attacking = self
            .w4cat_it(item)
            .filter(|c| self.combat.as_ref().is_some_and(|cb| cb.attackers.contains(c)));
        attacking
            .map(|c| self.defending_player(c))
            .or(item.about)
            .filter(|&q| !self.has_left(q))
    }

    fn w4cat_until_eot(&mut self, c: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }

    fn w4cat_untap_nonlands(&mut self, p: PlayerId) {
        let all: Vec<ObjId> = self.permanents(p).filter(|&x| !self.types_of(x).land).collect();
        for x in all {
            self.untap_by_effect(x);
        }
    }

    pub(super) fn w4cat_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cAtktrigEffect) {
        let (p, src) = (item.controller, item.source);
        let it = self.w4cat_it(item);
        match e {
            W4cAtktrigEffect::ItGets { power, toughness } => {
                if let Some(c) = it {
                    self.w4cat_until_eot(c, power, toughness, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::ItGetsPerAttackingArtifactCreature => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let x = attackers
                    .into_iter()
                    .filter(|&a| self.types_of(a).artifact && self.types_of(a).creature)
                    .count() as i32;
                if let Some(c) = it {
                    self.w4cat_until_eot(c, x, 0, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::ItGetsCounters(n) => {
                if let Some(c) = it {
                    self.add_counters(c, n as i32);
                }
            }
            W4cAtktrigEffect::UntapIt => {
                if let Some(c) = it {
                    self.untap_by_effect(c);
                }
            }
            W4cAtktrigEffect::ItGainsTrampleOrDeathtouch => {
                if let Some(c) = it {
                    self.w4cat_ask(Asking {
                        yes: true,
                        no: true,
                        ..Asking::new(W4cAtktrigPick::TrampleOrDeathtouch(c), src, p)
                    });
                }
            }
            W4cAtktrigEffect::ItDealsItsPowerToSlot(slot) => {
                let n = self.w4cat_power(item);
                if let (Some(c), Some(t), true) = (item.extra, Game::slot_object(item, legal, slot), n > 0) {
                    self.deal_damage(c, Target::Object(t), n);
                }
            }
            W4cAtktrigEffect::ItDealsItsPowerToWhatItAttacks => {
                let n = self.w4cat_power(item);
                let Some(c) = item.extra.filter(|_| n > 0) else {
                    return;
                };
                let at = self
                    .w4cat
                    .attacks
                    .iter()
                    .find(|a| a.creature == c && a.zcc as i32 == item.amount)
                    .and_then(|a| a.at);
                match at {
                    Some((w, zcc)) => {
                        let o = self.obj(w);
                        // "The player or planeswalker": not a battle.
                        if o.zone == Zone::Battlefield && o.zcc == zcc && self.types_of(w).planeswalker {
                            self.deal_damage(c, Target::Object(w), n);
                        }
                    }
                    None => {
                        if let Some(q) = self.w4cat_defender(item) {
                            self.deal_damage(c, Target::Player(q), n);
                        }
                    }
                }
            }
            W4cAtktrigEffect::DefendingPlayerGetsRad { n, trigger } => {
                if let Some(q) = self.w4cat_defender(item) {
                    let rad = crate::effect::LpNEffect::GetRad {
                        who: Who::Seat(q as u8),
                        each_player: false,
                        n,
                        trigger,
                    };
                    self.run_effect(item, legal, Effect::LaneLpN(rad));
                }
            }
            W4cAtktrigEffect::DefendingPlayerLosesPerGraveyardCard => {
                if let Some(q) = self.w4cat_defender(item) {
                    let n = self.players[q].graveyard.len() as i32;
                    if n > 0 {
                        self.lose_life(q, n);
                    }
                }
            }
            W4cAtktrigEffect::TokenWithCountersPerOtherAttachment { def } => {
                let on_it = match (it, item.extra) {
                    (Some(c), _) => self.w4cat_attached(c),
                    (None, Some(c)) => self
                        .w4cat
                        .left
                        .iter()
                        .find(|e| e.0 == c && e.1 as i32 == item.amount)
                        .map_or(Vec::new(), |e| e.3.clone()),
                    (None, None) => Vec::new(),
                };
                let n = on_it.into_iter().filter(|&x| x != src).count() as i32;
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.add_counters(t, n);
                }
            }
            W4cAtktrigEffect::AttackerMayDiscardThenDraw => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    let cards = self.players[q].hand.clone();
                    if !cards.is_empty() {
                        self.w4cat_ask(Asking {
                            cards,
                            no: true,
                            ..Asking::new(W4cAtktrigPick::DiscardToDraw, src, q)
                        });
                    }
                }
            }
            W4cAtktrigEffect::AttackerMayCreateTapped { def } => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.w4cat_ask(Asking {
                        yes: true,
                        no: true,
                        ..Asking::new(W4cAtktrigPick::TappedToken { def }, src, q)
                    });
                }
            }
            W4cAtktrigEffect::YouAndAttackingOpponentUntapNonlands => {
                self.w4cat_untap_nonlands(p);
                if let Some(q) = item.about.filter(|&q| q != p && !self.has_left(q)) {
                    self.w4cat_untap_nonlands(q);
                }
            }
            W4cAtktrigEffect::AttackingFliersGet { power, toughness } => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for a in attackers {
                    if self.keywords(a).has(Keywords::FLYING) {
                        self.w4cat_until_eot(a, power, toughness, Keywords::NONE);
                    }
                }
            }
            W4cAtktrigEffect::EachPlayerTakesFromTheRight => {
                // You first, then the others in turn order; you choose for all of them.
                let left: Vec<(PlayerId, PlayerId)> = std::iter::once(p)
                    .chain(self.opponents(p))
                    .map(|to| (to, self.lpl_neighbor(to, false)))
                    .filter(|&(to, from)| to != from)
                    .collect();
                self.w4cat_take_next(src, p, left, Vec::new());
            }
        }
    }

    // ---- Choices ----

    fn w4cat_ask(&mut self, k: Asking) {
        let (source, player, kind) = (k.src, k.player, k.kind);
        self.w4cat.pick = Some(k);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cAtktrig(kind),
            },
        );
    }

    /// The cards still on offer: a player who left meanwhile took theirs along (CR 800.4a).
    fn w4cat_on_offer(&self, k: &Asking) -> Vec<ObjId> {
        k.cards
            .iter()
            .copied()
            .filter(|&c| match k.kind {
                W4cAtktrigPick::TakenFromTheRight { from, .. } => {
                    self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == from
                }
                _ => self.obj(c).zone == Zone::Hand,
            })
            .collect()
    }

    /// `LpPbWhy::W4cAtktrig`'s answers.
    pub(super) fn w4cat_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4cat.pick.as_ref() else {
            return vec![Action::No];
        };
        let mut v: Vec<Action> = self.w4cat_on_offer(k).into_iter().map(Action::Pick).collect();
        if k.yes {
            v.push(Action::Yes);
        }
        if k.no || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4cat_decide(&mut self, a: Action) {
        let Some(k) = self.w4cat.pick.take() else {
            return;
        };
        let p = k.player;
        match k.kind {
            W4cAtktrigPick::DiscardToDraw => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Graveyard); // a discard, from the hand
                    self.draw(p);
                }
            }
            W4cAtktrigPick::TappedToken { def } => {
                if a == Action::Yes {
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).tapped = true;
                    }
                }
            }
            W4cAtktrigPick::TakenFromTheRight { to, .. } => {
                let mut taken = k.taken;
                if let Action::Pick(c) = a {
                    taken.push((c, self.obj(c).zcc, to));
                }
                self.w4cat_take_next(k.src, p, k.left, taken);
            }
            W4cAtktrigPick::TrampleOrDeathtouch(c) => {
                let gains = if a == Action::Yes {
                    Keywords::TRAMPLE
                } else {
                    Keywords::DEATHTOUCH
                };
                self.w4cat_until_eot(c, 0, 0, gains);
            }
        }
    }

    /// Inniaz: `p` chooses the next permanent; once all are chosen, control changes at once.
    fn w4cat_take_next(
        &mut self,
        src: ObjId,
        p: PlayerId,
        mut left: Vec<(PlayerId, PlayerId)>,
        mut taken: Vec<(ObjId, u32, PlayerId)>,
    ) {
        while !left.is_empty() {
            let (to, from) = left.remove(0);
            let cards: Vec<ObjId> = self
                .permanents(from)
                .filter(|&x| !self.types_of(x).land)
                .collect();
            if cards.len() > 1 {
                return self.w4cat_ask(Asking {
                    cards,
                    left,
                    taken,
                    ..Asking::new(W4cAtktrigPick::TakenFromTheRight { to, from }, src, p)
                });
            }
            if let Some(&c) = cards.first() {
                taken.push((c, self.obj(c).zcc, to)); // nothing to choose
            }
        }
        for (c, zcc, to) in taken {
            if self.obj(c).zcc == zcc {
                self.lppd_give_control(c, to); // only from the battlefield, to a player still in
            }
        }
    }
}
