//! Multiplayer phase 2, lane PA (~/bolt-handoff/merger/phase2/brief_pa.md): the pieces lane PA's
//! cards need at more than two seats. Each is reached only with more than two players, or
//! resolves exactly as the effect it replaced with two, so two-player games stay identical.
//!
//! - `Who::ThatPlayer` / `Who::DefendingPlayer` / `Who::ChosenPlayer`: "that player" of an
//!   opponent-action trigger (`StackItem::about`), the defending player (annihilator), and the
//!   player chosen as the source entered (Saskia, `Decision::ChoosePlayer`).
//! - "That player" intervening-if conditions (Archaeomancer's Map, CR 603.4).
//! - "Whenever you attack a player" (CR 508.1, 603.2c): once for each player attacked, about them
//!   (Horizon Explorer, Soaring Lightbringer); "one or more players" once a step (Contaminant
//!   Grafter); tokens "tapped and attacking that player" (CR 506.3a, 508.4) under `multi_combat`.
//! - Who each creature attacked this turn (Angel of Destiny's "each player this creature attacked
//!   this turn").
//! - Kediss's "each other opponent", Kokusho's "the life lost this way", Intellectual Offering's
//!   "choose an opponent", Adeline's "for each opponent".

use super::*;
use crate::effect::{MpPaEffect, W3cAttack, W3cCEffect};

/// Lane PA's multiplayer state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct MpPaState {
    /// (creature, zone-change count, the player it attacked, turn): each creature declared as an
    /// attacker this turn under `multi_combat` (CR 508.1b), for "each player this creature attacked
    /// this turn".
    pub attacked: Vec<(ObjId, u32, PlayerId, u32)>,
    /// (permanent, zone-change count, the player chosen as it entered): Saskia's "As Saskia
    /// enters, choose a player" when that player is an opponent.
    pub chosen: Vec<(ObjId, u32, PlayerId)>,
}

impl Game {
    /// The players `Who::ThatPlayer`, `DefendingPlayer` and `ChosenPlayer` name for `item`. Two
    /// players: the controller's opponent, exactly as `Who::EachOpponent`.
    pub(super) fn mppa_players(&self, item: &StackItem, who: Who) -> Vec<PlayerId> {
        match who {
            // CR 800.4a: nobody, once they left the game.
            Who::ThatPlayer | Who::DefendingPlayer if item.about.is_some_and(|q| self.has_left(q)) => {
                Vec::new()
            }
            Who::ThatPlayer => vec![self.that_player(item)],
            Who::DefendingPlayer => vec![self.damaged_player(item)],
            Who::ChosenPlayer => {
                let zcc = self.obj(item.source).zcc;
                match self
                    .mppa
                    .chosen
                    .iter()
                    .rev()
                    .find(|e| e.0 == item.source && e.1 == zcc)
                {
                    Some(e) => vec![e.2],
                    // Two players (nothing is stored): the opponent.
                    None => self.opponents(item.controller).take(1).collect(),
                }
            }
            _ => unreachable!("not a lane PA player: {who:?}"),
        }
    }

    /// Intervening "if" conditions about "that player" (CR 603.4), with more than two players:
    /// Archaeomancer's Map's "if that player controls more lands than you" is about the player
    /// whose land entered (`StackItem::about`), not any opponent. Two players: always true (the
    /// ability's own condition decides, as before).
    pub(super) fn mppa_condition_ok(&self, ability: &Ability, item: &StackItem) -> bool {
        if self.n_players() == 2 {
            return true;
        }
        match (&ability.condition, item.about) {
            (Some(Condition::OpponentControlsMoreLands), Some(q)) => {
                let lands = |x: PlayerId| self.permanents(x).filter(|&l| self.types_of(l).land).count();
                lands(q) > lands(item.controller)
            }
            _ => true,
        }
    }

    /// Lane PA's effects, from `run_effect`.
    pub(super) fn mppa_effect(&mut self, item: &StackItem, legal: &[bool], e: MpPaEffect) {
        let p = item.controller;
        match e {
            MpPaEffect::GainLifeLostByEachOpponent(n) => {
                // Kokusho: each opponent just lost `n` (no life-loss replacements exist), so the
                // life lost this way is `n` for each of them. Two players: `n`.
                let k = self.opponents(p).len() as i32;
                self.run_effect(
                    item,
                    legal,
                    Effect::GainLife {
                        who: Who::You,
                        n: n * k.max(1),
                    },
                );
            }
            MpPaEffect::ChosenOpponentDraws(n) => {
                let Some(q) = self.effect_opponent(p, Effect::LaneMpPa(e)) else {
                    return; // asked: this runs again with the answer
                };
                let who = Who::Seat(q as u8);
                self.run_effect(item, legal, Effect::Draw { who, n });
            }
            MpPaEffect::UntapNonlandYoursAndChosenOpponents => {
                if self.n_players() == 2 {
                    // Two players: you and your opponent control every permanent.
                    return self.run_effect(item, legal, Effect::UntapAllNonland);
                }
                let Some(q) = self.effect_opponent(p, Effect::LaneMpPa(e)) else {
                    return;
                };
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| !self.types_of(c).land && [p, q].contains(&self.obj(c).controller))
                    .collect();
                for c in all {
                    self.untap_by_effect(c);
                }
            }
            MpPaEffect::TokenAttackingEachOpponent(def) => {
                if self.n_players() == 2 {
                    let one = Effect::CreateTokensTappedAndAttacking { def, n: 1 };
                    return self.run_effect(item, legal, one);
                }
                // CR 506.3a: each token is attacking without having been declared; under
                // multi_combat it attacks its own opponent. Combat-lite (one defending player):
                // every token attacks that player (an approximation of the combat model).
                for q in self.opponents(p).collect::<Vec<_>>() {
                    self.create_token(p, def);
                    for id in self.last_created.clone() {
                        self.mppa_put_attacking(id, q);
                    }
                }
            }
            MpPaEffect::BreenaDrawAndCounters => {
                let Some(q) = item.about else { return };
                if !self.mppa_breena_holds(p, q) {
                    return; // CR 603.4: the "if" is checked again as it resolves
                }
                let attacker = self.active;
                self.draw(attacker);
                let mine: Vec<ObjId> = self.creatures(p).collect();
                match mine.as_slice() {
                    [] => {}
                    [c] => self.add_counters(*c, 2),
                    // Lane O's "put two +1/+1 counters on a creature you control" choice; Breena's
                    // is mandatory, so `mppa_no_skip` drops its `No`.
                    _ => self.ask(
                        p,
                        Decision::LpOPutTwoCounters {
                            controller: p,
                            voter: p,
                            next: None,
                            goad: false,
                        },
                    ),
                }
            }
            MpPaEffect::SlotDealsAmountToEachOtherOpponent(slot) => {
                let Some(Chosen::Object(a, _)) = item.targets.get(slot as usize).copied() else {
                    return;
                };
                let hit = item.about;
                if item.amount <= 0 {
                    return;
                }
                for q in self.opponents(p).collect::<Vec<_>>() {
                    if Some(q) != hit {
                        self.deal_damage(a, Target::Player(q), item.amount);
                    }
                }
            }
        }
    }

    /// Token `id` was just created tapped and attacking `q` (CR 506.3a): under multi_combat it
    /// attacks `q`; otherwise it joins the combat's one defending player. If `q` has left the game
    /// it isn't attacking (CR 508.4a).
    pub(super) fn mppa_put_attacking(&mut self, id: ObjId, q: PlayerId) {
        self.obj_mut(id).tapped = true;
        if self.has_left(q) {
            return;
        }
        let multi = self.multi_combat_now();
        if let Some(c) = self.combat.as_mut() {
            c.attackers.push(id);
            if multi {
                c.attacked.push((id, q));
            }
        }
    }

    /// `id`, put onto the battlefield tapped and attacking by `item`, with more than two players under
    /// multi_combat. "Attacking that player" (Soaring Lightbringer): the player the trigger is about,
    /// and it isn't attacking if they left the game (CR 508.4a). Otherwise its controller chooses
    /// (CR 508.4), asked one creature at a time right after this effect; one opponent isn't asked.
    pub(super) fn mppa_token_attacks(&mut self, id: ObjId, item: &StackItem) {
        if !self.multi_combat_now() {
            return;
        }
        let named = matches!(item.kind, StackKind::Trigger(n)
            if self.def_of(item.source).mp_pa.attack_a_player_trigger == Some(n));
        if !named {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneW3cC(W3cCEffect::ChooseAttacked(id)));
            }
            return;
        }
        let that_player = item.about.filter(|&q| !self.has_left(q));
        if let Some(c) = self.combat.as_mut() {
            c.attacked.retain(|e| e.0 != id);
            match that_player {
                Some(q) => c.attacked.push((id, q)),
                None => c.attackers.retain(|&a| a != id),
            }
        }
    }

    /// Whether `t` triggered on its source attacking a player (Elder Brain, Kaalia, Shredder), so not
    /// on it attacking a planeswalker or battle.
    fn mppa_this_attacks_a_player(&self, t: &StackItem) -> bool {
        matches!(t.kind, StackKind::Trigger(_))
            && self.ability_of(t).effects.iter().any(|e| match e {
                Effect::ExileDefendingHandDrawThatManyPlayable | Effect::CreatureFromHandAttacking(_) => true,
                Effect::LaneW3cC(W3cCEffect::Tokens(k)) => {
                    matches!(k.attacking, W3cAttack::EachOtherOpponent)
                }
                _ => false,
            })
    }

    /// Whether `t` is about the player attacked as attackers were declared ("that player"), whatever
    /// the creature attacks later (CR 508.7a), and not about a "defending player" (CR 508.5).
    pub(super) fn mppa_about_who_was_attacked(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        let d = self.def_of(t.source);
        d.triggers.get(n).is_some_and(|x| x.when == When::YouAttack)
            || d.mp_pa.player_attacks_your_opponent == Some(n)
            || self.mppa_this_attacks_a_player(t)
    }

    /// Attackers were just declared: "whenever this attacks a player" didn't happen for a creature
    /// attacking a planeswalker or battle. At any number of players.
    pub(super) fn mppa_drop_not_at_a_player(&mut self) {
        let at = self
            .combat
            .as_ref()
            .map_or(Vec::new(), |c| c.at_planeswalker.clone());
        if at.is_empty() {
            return;
        }
        let mut waiting = std::mem::take(&mut self.triggered);
        waiting.retain(|t| !(at.iter().any(|w| w.0 == t.source) && self.mppa_this_attacks_a_player(t)));
        self.triggered = waiting;
    }

    /// Attackers were just declared (more than two players): remembers who each creature
    /// attacked; "whenever you attack a player" triggers once for each player attacked (CR
    /// 603.2c), about them, and not at all when only planeswalkers or battles are attacked.
    /// `before`: where this declaration's triggers begin in `triggered`.
    pub(super) fn mppa_attacks_declared(&mut self, before: usize) {
        if self.n_players() == 2 {
            return;
        }
        let turn = self.turn;
        self.mppa.attacked.retain(|e| e.3 == turn);
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let players: Vec<PlayerId> = if self.multi_combat_now() {
            for &(a, q) in &c.attacked.clone() {
                let zcc = self.obj(a).zcc;
                self.mppa.attacked.push((a, zcc, q, turn));
            }
            let c = self.combat.as_ref().expect("combat");
            let mut v: Vec<PlayerId> = c
                .attacked
                .iter()
                .filter(|e| !c.at_planeswalker.iter().any(|w| w.0 == e.0))
                .map(|e| e.1)
                .collect();
            v.sort_unstable_by_key(|&q| (q + self.n_players() - self.active) % self.n_players());
            v.dedup();
            v
        } else if c
            .attackers
            .iter()
            .any(|a| !c.at_planeswalker.iter().any(|w| w.0 == *a))
        {
            vec![self.defender()]
        } else {
            Vec::new()
        };
        self.mppa_breena(&players);
        // "Whenever you attack a player": one trigger for each player attacked.
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            let per_player = matches!(t.kind, StackKind::Trigger(n)
                if self.def_of(t.source).mp_pa.attack_a_player_trigger == Some(n));
            if !per_player {
                i += 1;
                continue;
            }
            let t = self.triggered.remove(i);
            for &q in &players {
                self.triggered.insert(
                    i,
                    StackItem {
                        about: Some(q),
                        ..t.clone()
                    },
                );
                i += 1;
            }
        }
    }

    /// Angel of Destiny, more than two players under multi_combat: the players `src` attacked this
    /// turn. `None` when the answer is the combat-lite one (this turn's defending player).
    pub(super) fn mppa_attacked_by(&self, src: ObjId) -> Option<Vec<PlayerId>> {
        if !self.multi_combat_now() {
            return None;
        }
        let (zcc, turn) = (self.obj(src).zcc, self.turn);
        let mut v: Vec<PlayerId> = self
            .mppa
            .attacked
            .iter()
            .filter(|e| e.0 == src && e.1 == zcc && e.3 == turn)
            .map(|e| e.2)
            .collect();
        v.dedup();
        Some(v)
    }

    /// Combat damage was dealt (more than two players, `hit`: each attacker that hit a player
    /// and how much). Contaminant Grafter's "one or more players" triggered once for each player
    /// hit: keeps the first. Kediss: each commander of a Kediss controller that dealt combat
    /// damage to an opponent.
    pub(super) fn mppa_combat_damage(&mut self, hit: &[(ObjId, i32)], before: usize) {
        if self.n_players() == 2 {
            return;
        }
        let mut seen: Vec<(ObjId, usize)> = Vec::new();
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            let once = matches!(t.kind, StackKind::Trigger(n)
                if self.def_of(t.source).mp_pa.once_for_all_players == Some(n));
            if once {
                let StackKind::Trigger(n) = t.kind else {
                    unreachable!()
                };
                if seen.contains(&(t.source, n)) {
                    self.triggered.remove(i);
                    continue;
                }
                seen.push((t.source, n));
            }
            i += 1;
        }
        for &(a, amount) in hit {
            if amount <= 0 || !self.is_commander(a) {
                continue;
            }
            let c = self.obj(a).controller;
            let q = self.defending_player(a);
            if q == c {
                continue;
            }
            let kedisses: Vec<(ObjId, usize)> = self
                .permanents(c)
                .filter(|&k| !self.lost_abilities(k))
                .filter_map(|k| {
                    self.def_of(k)
                        .mp_pa
                        .commander_damage_each_other_opponent
                        .map(|n| (k, n))
                })
                .collect();
            for (k, n) in kedisses {
                let zcc = self.obj(a).zcc;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    targets: vec![Chosen::Object(a, zcc)],
                    amount,
                    about: Some(q),
                    ..Game::casting(k, c)
                });
            }
        }
    }

    /// Saskia entering as a spell resolves, more than two players: "choose a player" is asked as
    /// `Decision::ChoosePlayer` (you are enter mode 1, an opponent mode 0 plus who). Returns
    /// whether it asked.
    pub(super) fn mppa_choose_player_as_enters(&mut self, p: PlayerId, card: ObjId) -> bool {
        if self.n_players() == 2 || !self.def_of(card).mp_pa.choose_player_as_enters {
            return false;
        }
        let zcc = self.obj(card).zcc;
        self.after_choice = Some((AfterChoice::MpPaChosenPlayer(card, zcc), self.active));
        let purpose = PlayerPurpose::Player;
        self.ask(p, Decision::ChoosePlayer { purpose });
        true
    }

    /// `AfterChoice::MpPaChosenPlayer`: `q` was chosen for `card` as it entered.
    pub(super) fn mppa_player_chosen(&mut self, card: ObjId, zcc: u32, q: PlayerId) {
        if self.obj(card).zcc != zcc {
            return;
        }
        let you = self.obj(card).controller;
        self.obj_mut(card).chosen_mode = Some(if q == you { 1 } else { 0 });
        self.mppa.chosen.retain(|e| e.0 != card);
        self.mppa.chosen.push((card, zcc, q));
    }

    /// Lane O's two-counters choice offers `No` (Agitator Ant's "may"); asked while Breena's
    /// trigger resolves it is mandatory, so `No` is dropped. Unchanged for every other card.
    pub(super) fn mppa_no_skip(&self, mut answers: Vec<Action>) -> Vec<Action> {
        let breena = self.resolving.as_ref().is_some_and(|r| {
            self.def_of(r.item.source)
                .mp_pa
                .player_attacks_your_opponent
                .is_some()
        });
        if breena && answers.len() > 1 {
            answers.retain(|a| *a != Action::No);
        }
        answers
    }

    /// Breena's condition: opponent `q` of `b` has more life than another of `b`'s opponents.
    fn mppa_breena_holds(&self, b: PlayerId, q: PlayerId) -> bool {
        !self.has_left(q)
            && self
                .opponents(b)
                .any(|r| r != q && self.players[q].life > self.players[r].life)
    }

    /// Breena, the Demagogue (CR 603.2, 603.4): for each Breena, once for each of its
    /// controller's opponents among `attacked` (the players attacked this combat) that has more
    /// life than another of their opponents. Never with two players (no other opponent).
    fn mppa_breena(&mut self, attacked: &[PlayerId]) {
        let breenas: Vec<(ObjId, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).mp_pa.player_attacks_your_opponent.map(|n| (x, n)))
            .collect();
        for (x, n) in breenas {
            let b = self.obj(x).controller;
            for &q in attacked {
                if q != b && self.mppa_breena_holds(b, q) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        about: Some(q),
                        ..Game::casting(x, b)
                    });
                }
            }
        }
    }
}
