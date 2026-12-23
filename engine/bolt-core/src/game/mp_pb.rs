//! Lane PB, multiplayer phase 2 (~/bolt-handoff/merger/phase2/brief_pb.md): the pieces the lane's
//! cards need once a game seats more than two players. Every hook here returns at once in a
//! two-player game (or is reached only through a `When::MpPb*` trigger that is fired only with
//! more than two players), so two-player games play exactly as before.
//!
//! - "That player" (`MpPbExt::that_player`): a trigger about one opponent ("whenever an opponent
//!   draws a card, ... that player"; "deals combat damage to a player, that player ...") hits only
//!   them (CR 603.2, the event's player), not each opponent.
//! - Creatures another player controls attacking or dealing combat damage to your opponents
//!   (Frontier Warmonger, Edric, Nelly Borca), and "each other opponent" (Super State).
//! - Hot Pursuit's steal once two or more players have lost the game (CR 800.4a).
//! - Stalking Leonin's secret choice of an opponent; Mob Verdict's secret council vote.
//! - Anya's "+3/+3 for each opponent" count.

use super::*;
use crate::effect::MpPbEffect;

/// Lane PB's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct MpPbState {
    /// Stalking Leonin: (the Leonin, its zcc, the opponent chosen as it entered).
    pub chosen: Vec<(ObjId, u32, PlayerId)>,
    /// Mob Verdict while its votes are cast: (voter, the player they voted for), in voting order.
    pub votes: Vec<(PlayerId, PlayerId)>,
}

impl Game {
    /// The player a triggered ability of a `that_player` card is about: the opponent who drew,
    /// cast or discarded (`StackItem::about`), else the defending player of the attacking creature
    /// it is, or that its source is attached to (combat damage to a player).
    fn mppb_that_player(&self, item: &StackItem) -> Option<PlayerId> {
        if let Some(q) = item.about {
            return Some(q);
        }
        let combat = self.combat.as_ref()?;
        let src = item.source;
        if combat.attackers.contains(&src) {
            return Some(self.defending_player(src));
        }
        let (host, zcc) = self.obj(src).attached_to?;
        (self.obj(host).zcc == zcc && combat.attackers.contains(&host)).then(|| self.defending_player(host))
    }

    /// More than two players: a `that_player` card's trigger effect written for "each opponent"
    /// (two players: the opponent, who is always that player) is for that player alone.
    pub(super) fn mppb_rewrite(&self, item: &StackItem, e: Effect) -> Effect {
        if self.n_players() <= 2
            || !matches!(item.kind, StackKind::Trigger(_))
            || !self.def_of(item.source).mp_pb.that_player
        {
            return e;
        }
        let Some(q) = self.mppb_that_player(item) else {
            return e;
        };
        let seat = q as u8;
        let one = |w: Who| {
            if w == Who::EachOpponent {
                Who::Seat(seat)
            } else {
                w
            }
        };
        match e {
            Effect::Damage {
                amount,
                kicked,
                to: Recipient::EachOpponent,
            } => Effect::Damage {
                amount,
                kicked,
                to: Recipient::Seat(seat),
            },
            Effect::LoseLife { who, n } => Effect::LoseLife { who: one(who), n },
            Effect::Discard { who, n } => Effect::Discard { who: one(who), n },
            Effect::LoseLifePerArtifactTheyControl(who) => Effect::LoseLifePerArtifactTheyControl(one(who)),
            e => e,
        }
    }

    pub(super) fn mppb_effect(&mut self, item: &StackItem, legal: &[bool], e: MpPbEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            MpPbEffect::ExtraControllerMayDraw => {
                // Edric: "its controller may draw a card" (the creature's controller decides).
                if let Some(c) = item.extra {
                    let q = self.obj(c).controller;
                    if !self.has_left(q) {
                        self.ask(q, Decision::MayDrawCard { source: src });
                    }
                }
            }
            MpPbEffect::YouAndThatPlayerDraw => {
                self.draw(p);
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.draw(q);
                }
            }
            MpPbEffect::MenaceAttackersAtYourOpponents => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for a in attackers {
                    if self.obj(a).zone != Zone::Battlefield || self.defending_player(a) == p {
                        continue;
                    }
                    let zcc = self.obj(a).zcc;
                    self.until_eot.push(Modifier {
                        obj: a,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::MENACE,
                        dies: None,
                    });
                }
            }
            MpPbEffect::ExtraDamagesEachOtherOpponent => {
                let (Some(c), Some(hit)) = (item.extra, item.about) else {
                    return;
                };
                let n = item.amount;
                if n <= 0 {
                    return;
                }
                let others: Vec<PlayerId> = self.opponents(p).filter(|&q| q != hit).collect();
                for q in others {
                    self.deal_damage(c, Target::Player(q), n);
                }
            }
            MpPbEffect::HotPursuitSteal => {
                if !self.mppb_two_lost() {
                    return; // CR 603.4: the "if" is checked again on resolution
                }
                let creatures: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && (self.is_goaded(c) || self.lpo_suspected(c)))
                    .collect();
                let turn = self.turn;
                for c in creatures {
                    let (before, zcc) = (self.obj(c).controller, self.obj(c).zcc);
                    if before != p {
                        self.control_until_eot.push((c, zcc, before));
                        let o = self.obj_mut(c);
                        o.controller = p;
                        o.since_turn = turn; // CR 302.6 (haste below)
                    }
                    self.untap_by_effect(c);
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HASTE,
                        dies: None,
                    });
                }
            }
            MpPbEffect::ChooseOpponentForSource => {
                let Some(q) = self.effect_opponent(p, Effect::MpPb(e)) else {
                    // Asked; runs again with the answer. Secret until it's revealed (game/mp_md.rs).
                    if self.decision.is_some() {
                        self.mpmd_open(src, vec![p]);
                    }
                    return;
                };
                if self.mpmd_is_open(src) {
                    self.mpmd_close();
                }
                let zcc = self.obj(src).zcc;
                self.mppb.chosen.retain(|x| x.0 != src);
                self.mppb.chosen.push((src, zcc, q));
            }
            MpPbEffect::ExileSlotIfChosenPlayers(slot) => {
                // "Reveal the player you chose": revealed as the ability resolves (game/mp_md.rs).
                if self.n_players() > 2 {
                    let zcc = self.obj(src).zcc;
                    if let Some(&(_, _, q)) = self.mppb.chosen.iter().find(|x| x.0 == src && x.1 == zcc) {
                        self.mpmd_reveal_one(src, p, SecretChoice::Player(q));
                    }
                }
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.mppb_leonin_chose(src, x) {
                        self.run_effect(item, legal, Effect::Exile(slot));
                    }
                }
            }
            MpPbEffect::MobVerdict => self.mppb_mob_verdict(p, src),
            MpPbEffect::ExtortDrain => {
                if self.n_players() <= 2 {
                    return;
                }
                if let Some(r) = self.resolving.as_mut() {
                    // The two-player "each opponent loses 1, you gain 1" that follows.
                    r.remaining.drain(..r.remaining.len().min(2));
                }
                let mut lost = 0;
                for q in self.opponents(p).collect::<Vec<_>>() {
                    let before = self.players[q].life;
                    self.lose_life(q, 1);
                    lost += (before - self.players[q].life).max(0);
                }
                if lost > 0 {
                    self.gain_life(p, lost);
                }
            }
        }
    }

    /// Whether two or more players have lost the game (Hot Pursuit).
    fn mppb_two_lost(&self) -> bool {
        (0..self.n_players()).filter(|&q| self.has_left(q)).count() >= 2
    }

    /// Mob Verdict: the first of `order` who hasn't voted.
    fn mppb_next_voter(&self, order: &[PlayerId]) -> Option<PlayerId> {
        let voted = |q: PlayerId| self.mppb.votes.iter().any(|v| v.0 == q);
        order.iter().copied().find(|&q| !voted(q))
    }

    /// Mob Verdict, more than two players (secret council): each player, you first and then in
    /// turn order, votes for another player (`Decision::ChooseOpponent`: every other player is
    /// their opponent). The votes are asked one at a time and kept secret until the last one, then
    /// revealed together (game/mp_md.rs). Then for each vote an opponent got, 2 damage
    /// to them and each creature they control; for each vote you got, a card. Two players: does
    /// nothing (the script's two-player effects follow), unless one of them has additional votes.
    fn mppb_mob_verdict(&mut self, p: PlayerId, src: ObjId) {
        if self.n_players() <= 2 && (0..2).all(|q| self.w4dc_additional_votes(q) == 0) {
            // Each player has to vote for the other.
            let q = self.next_seat(p);
            self.w4cct_voted(p, SecretChoice::Player(q));
            self.w4cct_voted(q, SecretChoice::Player(p));
            self.w4cct_finished(); // Erestor, Model of Unity (game/w4c_ctype.rs)
            return;
        }
        let order: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
        if let Some(q) = self.chosen_player.take() {
            // An additional vote (game/w4c_dmgchange.rs), or the next player's.
            if let Some(voter) = self.w4dc_voting_again().or(self.mppb_next_voter(&order)) {
                self.mppb.votes.push((voter, q));
                self.mpmd_voted(voter, SecretChoice::Player(q));
                self.w4cct_voted(voter, SecretChoice::Player(q));
                let purpose = PlayerPurpose::Opponent;
                if self.w4dc_more_votes(voter, Decision::ChooseOpponent { purpose }) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::MpPb(MpPbEffect::MobVerdict));
                    }
                    return;
                }
            }
        } else if self.mppb.votes.is_empty() && !self.mpmd_is_open(src) {
            self.mpmd_open(src, order.clone()); // hidden until revealed together (game/mp_md.rs)
        }
        if let Some(voter) = self.mppb_next_voter(&order) {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.push_front(Effect::MpPb(MpPbEffect::MobVerdict));
            }
            let purpose = PlayerPurpose::Opponent;
            self.ask(voter, Decision::ChooseOpponent { purpose });
            return;
        }
        self.mpmd_reveal();
        self.w4cct_finished(); // Erestor, Model of Unity (game/w4c_ctype.rs)
        let votes = std::mem::take(&mut self.mppb.votes);
        // The two-player effects after this one are replaced.
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
        for q in self.opponents(p).collect::<Vec<_>>() {
            let k = votes.iter().filter(|v| v.1 == q).count() as i32;
            if k == 0 {
                continue;
            }
            self.deal_damage(src, Target::Player(q), 2 * k);
            for c in self.creatures(q).collect::<Vec<_>>() {
                self.deal_damage(src, Target::Object(c), 2 * k);
            }
        }
        let mine = votes.iter().filter(|v| v.1 == p).count();
        for _ in 0..mine {
            self.draw(p);
        }
    }

    /// Stalking Leonin, more than two players: whether `x` is controlled by the opponent chosen
    /// as `leonin` entered. Two players: always (the only opponent).
    pub(super) fn mppb_leonin_chose(&self, leonin: ObjId, x: ObjId) -> bool {
        if self.n_players() <= 2 {
            return true;
        }
        let zcc = self.obj(leonin).zcc;
        self.mppb
            .chosen
            .iter()
            .any(|&(l, z, q)| l == leonin && z == zcc && self.obj(x).controller == q)
    }

    /// The lane PB target words (`Filter::mppb_*`) for `x`, in a slot of `item`'s ability. Two
    /// players: always true.
    pub(super) fn mppb_slot_ok(&self, f: &Filter, item: &StackItem, x: ObjId) -> bool {
        if self.n_players() <= 2 {
            return true;
        }
        if f.mppb_active_player && self.obj(x).controller != self.active {
            return false;
        }
        if f.mppb_about_player && item.about.is_some_and(|q| self.obj(x).controller != q) {
            return false;
        }
        if f.mppb_attacking_you {
            let at_walker = self
                .combat
                .as_ref()
                .is_some_and(|c| c.at_planeswalker.iter().any(|&(a, _)| a == x));
            let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&x));
            if !attacking || at_walker || self.defending_player(x) != item.controller {
                return false;
            }
        }
        true
    }

    /// A `Scale::MpPb*` count for the static ability of `src`.
    pub(super) fn mppb_scale(&self, scale: Scale, src: ObjId) -> usize {
        let p = self.obj(src).controller;
        match scale {
            Scale::MpPbOpponentsBelowHalfStartingLife => self
                .opponents(p)
                .filter(|&q| self.players[q].life * 2 < self.starting_life)
                .count(),
            _ => 0,
        }
    }

    /// More than two players, after attackers are declared: Frontier Warmonger's "creatures attack
    /// one of your opponents" for players other than the attacking one (the attacking player's own
    /// is `When::YouAttack`).
    pub(super) fn mppb_attacks_declared(&mut self) {
        if self.n_players() <= 2 {
            return;
        }
        let a = self.active;
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for w in self.opponents(a).collect::<Vec<_>>() {
            if attackers.iter().any(|&c| self.defending_player(c) != w) {
                self.fire(w, When::MpPbOtherPlayerAttacksYourOpponent, None);
            }
        }
    }

    /// More than two players, after combat damage: `hit` are the attacking creatures that dealt
    /// combat damage to a player, and how much. Edric and Nelly Borca (another player's creatures
    /// hitting your opponents), Super State (each other opponent).
    pub(super) fn mppb_combat_hits(&mut self, hit: &[(ObjId, i32)]) {
        if self.n_players() <= 2 {
            return;
        }
        let a = self.active;
        for &(c, amount) in hit {
            let q = self.defending_player(c);
            // Super State: the Aura on the creature that hit an opponent of the Aura's controller.
            let zcc = self.obj(c).zcc;
            let auras: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.obj(x).attached_to == Some((c, zcc)) && self.obj(x).controller != q)
                .collect();
            for x in auras {
                let before = self.triggered.len();
                self.fire_source(x, When::MpPbEnchantedHitsOpponent);
                for t in &mut self.triggered[before..] {
                    (t.about, t.extra, t.amount) = (Some(q), Some(c), amount);
                }
            }
            // Edric: once per creature, for each other player whose opponent it hit.
            let owner = self.obj(c).controller;
            for e in self.seats().collect::<Vec<_>>() {
                if e != owner && e != q {
                    let before = self.triggered.len();
                    self.fire(e, When::MpPbOtherCreatureHitsYourOpponent, None);
                    for t in &mut self.triggered[before..] {
                        t.extra = Some(c);
                    }
                }
            }
        }
        // Nelly Borca: once for the step, for each other player one of whose opponents was hit.
        let hit_players: Vec<PlayerId> = hit.iter().map(|&(c, _)| self.defending_player(c)).collect();
        for e in self.opponents(a).collect::<Vec<_>>() {
            if hit_players.iter().any(|&q| q != e) {
                let before = self.triggered.len();
                self.fire(e, When::MpPbOtherPlayerHitsYourOpponent, None);
                for t in &mut self.triggered[before..] {
                    t.about = Some(a);
                }
            }
        }
    }

    /// More than two players, at the beginning of combat on `a`'s turn: Hot Pursuit (its "if two
    /// or more players have lost the game" is checked as it triggers, CR 603.4).
    pub(super) fn mppb_begin_combat(&mut self, a: PlayerId) {
        if self.n_players() <= 2 || !self.mppb_two_lost() {
            return;
        }
        self.fire(a, When::MpPbBeginCombatYourTurn, None);
    }
}
