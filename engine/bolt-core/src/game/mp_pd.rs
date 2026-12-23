//! Lane PD, multiplayer phase 2: the pieces lane PD's cards need at more than two seats. Each is
//! reached only through its own data (`Who::OpponentThatPlayer`, `Recipient::OpponentThatPlayer`,
//! `Filter::mp_that_player`, `Effect::LaneMpPd`, `CardDef::lp_pd`, two `When`s fired only with
//! more than two players) or is guarded by `n_players() > 2`, so a two-player game plays exactly as
//! before and every other card is untouched.
//!
//! - "That player" / "defending player" of a triggered ability (CR 506.2, 603.2): the player the
//!   trigger is about (`StackItem::about`: the opponent whose creature died, who cast, who was
//!   dealt damage), else the defending player of the attacking source or of the creature the
//!   source is attached to (annihilator granted by an Aura).
//! - "Can't attack a player it has already attacked this turn" (Port Razer): per defending player.
//! - "Whenever this creature deals combat damage to an opponent, it deals that much damage to each
//!   other opponent." (Hydra Omnivore).
//! - "Whenever a player attacks one or more of your opponents" (Jolene) for other attackers.
//! - "Whenever you attack a player with one or more equipped creatures" (Akiri) once for each
//!   player attacked (CR 603.2c: one trigger per player attacked).
//! - "As this creature enters, choose a player" (Sewer Nemesis): after "an opponent", which one.
//! - Creatures put onto the battlefield attacking (CR 508.4): Kaalia's "attacking that opponent",
//!   Olivia's returned creature attacking the opponent its controller chooses.

use super::*;
use crate::effect::MpPdEffect;

/// Lane PD's multiplayer state on [`Game`]. Only written with more than two players.
#[derive(Clone, Debug, Default)]
pub struct MpPdState {
    /// Each attack this game: attacker, its zone-change count, the player it attacked (or whose
    /// planeswalker it attacked), the turn. Port Razer's "a player it has already attacked this
    /// turn". Kept for the current turn only.
    pub attacks: Vec<(ObjId, u32, PlayerId, u32)>,
    /// Sewer Nemesis: the opponent chosen as it entered (object, zone-change count, player).
    pub chosen_opponent: Vec<(ObjId, u32, PlayerId)>,
    /// Kaalia of the Vast: the player the next creature put onto the battlefield attacking from the
    /// open `Decision::CreatureFromHandAttacking` attacks ("attacking that opponent").
    pub attack_as: Option<PlayerId>,
}

/// A choice lane PD asks for with `Game::opponent_then` (`AfterChoice::MpPd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpPdChoice {
    /// Sewer Nemesis entered (object, zone-change count): the opponent chosen.
    ChosenOpponent(ObjId, u32),
    /// A creature put onto the battlefield attacking (object): the player it attacks (CR 508.4).
    Attacks(ObjId),
}

impl Game {
    /// "That player" of `item` with more than two players (see the module doc), if any.
    fn mppd_that_player(&self, item: &StackItem) -> Option<PlayerId> {
        if let Some(q) = item.about {
            return Some(q);
        }
        let in_combat = |x: ObjId| self.combat.as_ref().is_some_and(|c| c.attackers.contains(&x));
        if in_combat(item.source) {
            return Some(self.defending_player(item.source));
        }
        let o = self.obj(item.source);
        if o.zone == Zone::Battlefield {
            if let Some((c, zcc)) = o.attached_to {
                if self.obj(c).zcc == zcc && in_combat(c) {
                    return Some(self.defending_player(c)); // annihilator granted by an Aura
                }
            }
        }
        (self.combat.is_some() && item.controller == self.active).then(|| self.defender())
    }

    /// `Who::OpponentThatPlayer` / `Recipient::OpponentThatPlayer`. Two players: the one opponent (exactly
    /// `Who::EachOpponent`).
    pub(super) fn mppd_that_players(&self, item: &StackItem) -> Vec<PlayerId> {
        if self.n_players() == 2 {
            return self.opponents(item.controller).collect();
        }
        self.mppd_that_player(item)
            .filter(|&q| q != item.controller && !self.has_left(q))
            .into_iter()
            .collect()
    }

    /// `Filter::mp_that_player`: `x` is controlled by `item`'s "that player". Two players: always
    /// (the filter's own controller check decides).
    pub(super) fn mppd_that_player_controls(&self, item: &StackItem, x: ObjId) -> bool {
        self.n_players() == 2 || self.mppd_that_player(item) == Some(self.obj(x).controller)
    }

    pub(super) fn mppd_effect(&mut self, item: &StackItem, legal: &[bool], e: MpPdEffect) {
        let p = item.controller;
        let src = item.source;
        let two = self.n_players() == 2;
        match e {
            MpPdEffect::TreasuresPerThatPlayersArtifact { def } => {
                if two {
                    return self.run_effect(item, legal, Effect::TreasuresPerOpponentArtifact { def });
                }
                let Some(q) = self.mppd_that_players(item).first().copied() else {
                    return;
                };
                let n = self.permanents(q).filter(|&x| self.types_of(x).artifact).count();
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            MpPdEffect::TapThatPlayersLands => {
                if two {
                    return self.run_effect(item, legal, Effect::TapOpponentsLands);
                }
                let Some(q) = self.mppd_that_players(item).first().copied() else {
                    return;
                };
                let lands: Vec<ObjId> = self.permanents(q).filter(|&x| self.types_of(x).land).collect();
                for l in lands {
                    self.become_tapped(l);
                }
            }
            MpPdEffect::AddManaOneColorPerChosenOpponentSubtype(subtype) => {
                if two {
                    let old = Effect::AddManaOneColorPerOpponentSubtypeOnceEachTurn(subtype);
                    return self.run_effect(item, legal, old);
                }
                let turn = self.turn;
                if self.obj(src).resolved_this_turn.0 == turn {
                    return; // "if you haven't added mana with this ability this turn"
                }
                // "Target opponent" (scripted without a target): the opponent `p` chooses.
                let Some(q) = self.effect_opponent(p, Effect::LaneMpPd(e)) else {
                    return;
                };
                let n = self
                    .permanents(q)
                    .filter(|&x| self.has_subtype(x, subtype))
                    .count();
                if n > 0 {
                    self.obj_mut(src).resolved_this_turn = (turn, 1);
                    self.ask(
                        p,
                        Decision::ManaOfOneColor {
                            source: src,
                            n: n.min(255) as u8,
                        },
                    );
                }
            }
            MpPdEffect::ThatMuchToEachOtherOpponent => {
                if item.amount <= 0 {
                    return;
                }
                let hit = item.about;
                for q in self.opponents(p).collect::<Vec<_>>() {
                    if Some(q) != hit {
                        self.deal_damage(src, Target::Player(q), item.amount);
                    }
                }
            }
            MpPdEffect::ChosenOpponentCasterMills => {
                let mill = Effect::Mill {
                    who: Who::EachOpponent,
                    n: 1,
                };
                if two {
                    return self.run_effect(item, legal, mill);
                }
                let caster = item.about;
                if caster.is_some() && caster == self.mppd_chosen_opponent(src) {
                    let who = Who::Seat(caster.unwrap_or(p) as u8);
                    self.run_effect(item, legal, Effect::Mill { who, n: 1 });
                }
            }
        }
    }

    /// `p` chose opponent `q` for lane PD's choice `c`.
    pub(super) fn mppd_after_choice(&mut self, q: PlayerId, c: MpPdChoice) {
        match c {
            MpPdChoice::ChosenOpponent(x, zcc) => {
                self.mppd.chosen_opponent.retain(|e| e.0 != x);
                self.mppd.chosen_opponent.push((x, zcc, q));
            }
            MpPdChoice::Attacks(x) => self.mppd_attack_player(x, q),
        }
    }

    /// Sewer Nemesis: the opponent chosen as it entered (more than two players), while it's the
    /// same object.
    pub(crate) fn mppd_chosen_opponent(&self, x: ObjId) -> Option<PlayerId> {
        let zcc = self.obj(x).zcc;
        self.mppd
            .chosen_opponent
            .iter()
            .find(|e| e.0 == x && e.1 == zcc)
            .map(|e| e.2)
    }

    /// `Decision::ChooseEnterMode` answered with mode 0 ("an opponent") for a card that chooses a
    /// player: with more than two players, which opponent (asked now; one left: them). Returns
    /// whether a decision was asked (the caller then waits for it).
    pub(super) fn mppd_enter_mode_opponent(&mut self, card: ObjId) -> bool {
        if self.n_players() == 2 || !self.def_of(card).lp_pd.enter_mode_opponent_chosen {
            return false;
        }
        let p = self.obj(card).controller;
        let zcc = self.obj(card).zcc;
        self.opponent_then(p, AfterChoice::MpPd(MpPdChoice::ChosenOpponent(card, zcc)));
        self.decision.is_some()
    }

    /// Attacker `c` was declared (more than two players): Port Razer's record of whom it attacked.
    pub(super) fn mppd_creature_attacks(&mut self, c: ObjId) {
        if self.n_players() == 2 {
            return;
        }
        let turn = self.turn;
        let zcc = self.obj(c).zcc;
        let q = self.defending_player(c);
        self.mppd.attacks.retain(|e| e.3 == turn);
        self.mppd.attacks.push((c, zcc, q, turn));
    }

    /// "This creature can't attack a player it has already attacked this turn." (Port Razer): two
    /// players, whether it attacked this turn at all (as before); more, whether it attacked the
    /// player it would attack now (`defender()`, the probed player while attacks are listed).
    pub(super) fn mppd_attacked_already(&self, c: ObjId) -> bool {
        if self.n_players() == 2 {
            return self.attacked_creatures_this_turn.contains(&c);
        }
        let zcc = self.obj(c).zcc;
        let q = self.defender();
        self.mppd
            .attacks
            .iter()
            .any(|e| e.0 == c && e.1 == zcc && e.2 == q && e.3 == self.turn)
    }

    /// Combat damage was dealt to players (`hit`: attacker, amount), more than two players: Hydra
    /// Omnivore's "deals combat damage to an opponent" trigger, about the damaged player.
    pub(super) fn mppd_hit_players(&mut self, hit: &[(ObjId, i32)]) {
        if self.n_players() == 2 {
            return;
        }
        for &(a, amount) in hit {
            let q = self.defending_player(a);
            if q == self.obj(a).controller {
                continue; // not an opponent
            }
            let before = self.triggered.len();
            self.fire_source(a, When::MpPdDealsCombatDamageToOpponent);
            for t in &mut self.triggered[before..] {
                t.amount = amount;
                t.about = Some(q);
            }
        }
    }

    /// Attackers were declared, more than two players: Jolene's "Whenever a player attacks one or
    /// more of your opponents" for each other player's Jolene (the attacking player is the active
    /// player), and Akiri's trigger once more for each further player attacked with an equipped
    /// creature (the declare-attackers code fired it once).
    pub(super) fn mppd_attacks_declared(&mut self) {
        if self.n_players() == 2 {
            return;
        }
        let a = self.active;
        let attacked = self.mppd_players_attacked(|_, _| true);
        for j in self.opponents(a).collect::<Vec<_>>() {
            // "one or more of your opponents": a player attacked other than `j` (never `a`).
            if !attacked.iter().any(|&q| q != j) {
                continue;
            }
            let before = self.triggered.len();
            self.fire(j, When::MpPdOtherPlayerAttacksYourOpponents, None);
            for t in &mut self.triggered[before..] {
                t.about = Some(a);
            }
        }
        let equipped = self.mppd_players_attacked(|g, c| g.lpf_equipped(c));
        if equipped.len() > 1 {
            for id in self.permanents(a).collect::<Vec<_>>() {
                if self.lost_abilities(id) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(id).triggers.iter().map(|tr| tr.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if w == When::LpFYouAttackPlayerWithEquipped {
                        for _ in 1..equipped.len() {
                            self.triggered.push(StackItem {
                                kind: StackKind::Trigger(n),
                                ..Game::casting(id, a)
                            });
                        }
                    }
                }
            }
        }
    }

    /// The players attacked this combat (not through a planeswalker or battle) by an attacker for
    /// which `f` holds, in turn order.
    fn mppd_players_attacked(&self, f: impl Fn(&Game, ObjId) -> bool) -> Vec<PlayerId> {
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        let mut v: Vec<PlayerId> = c
            .attackers
            .iter()
            .filter(|&&x| !c.at_planeswalker.iter().any(|e| e.0 == x) && f(self, x))
            .map(|&x| self.defending_player(x))
            .collect();
        v.sort_by_key(|&q| (q + self.n_players() - self.active) % self.n_players());
        v.dedup();
        v
    }

    /// Kaalia of the Vast resolving, more than two players: the creature put onto the battlefield
    /// from the decision it asks attacks the player Kaalia attacked ("attacking that opponent").
    pub(super) fn mppd_attack_as_source(&mut self, item: &StackItem) {
        if self.n_players() > 2 && self.decision.is_some() {
            self.mppd.attack_as = self.trigger_defender(item);
        }
    }

    /// A creature was put onto the battlefield attacking from `Decision::CreatureFromHandAttacking`
    /// (more than two players, per-attacker combat): the player Kaalia set it to attack. If they left
    /// the game it isn't attacking (CR 508.4a).
    pub(super) fn mppd_put_attacking(&mut self, c: ObjId) {
        if self.n_players() == 2 {
            return;
        }
        match self.mppd.attack_as.take().filter(|&q| !self.has_left(q)) {
            Some(q) => self.mppd_attack_player(c, q),
            None => {
                if let Some(k) = self.combat.as_mut() {
                    k.attackers.retain(|&a| a != c);
                }
            }
        }
    }

    /// Olivia's returned creature, put onto the battlefield attacking (CR 508.4): with more than
    /// two players and per-attacker combat its controller chooses the opponent it attacks (one
    /// left: them). Combat-lite: it attacks the combat's one defending player, as every attacker.
    pub(super) fn mppd_choose_attacked(&mut self, c: ObjId) {
        if !self.multi_combat_now() || self.obj(c).zone != Zone::Battlefield {
            return;
        }
        let p = self.obj(c).controller;
        self.opponent_then(p, AfterChoice::MpPd(MpPdChoice::Attacks(c)));
    }

    /// `c`, attacking, attacks player `q` (per-attacker combat).
    fn mppd_attack_player(&mut self, c: ObjId, q: PlayerId) {
        if !self.multi_combat_now() || self.has_left(q) {
            return;
        }
        if let Some(cb) = self.combat.as_mut() {
            if cb.attackers.contains(&c) {
                cb.attacked.retain(|e| e.0 != c);
                cb.attacked.push((c, q));
            }
        }
    }
}
