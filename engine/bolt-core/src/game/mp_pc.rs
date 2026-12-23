//! Lane PC (multiplayer phase 2): lane PC's cards at a table of more than two players. Every
//! entry point here is reached only when `n_players() > 2`; a two-player game never calls in, so
//! it plays exactly as the cards' scripts say.
//!
//! Most of it is driven by `CardDef::mp_pc` (`MpPcRole`), which says what the script's
//! "each opponent" means at a bigger table:
//! - `ThatPlayer`: "defending player" / "that player" (CR 506.2, 508.5): the one player the
//!   ability is about (`Game::mppc_that_player`). A target an opponent controls must be theirs.
//! - `GiftOpponent`: the opponent a gift was promised to (CR 702.174a), chosen by the caster.
//! - `DrawPerOpponentWhoDrew`, `EachPlayerAttacked`, `ChooseTwoPlayers`,
//!   `CantAttackCasterNextCombat`: Cut a Deal, Echoing Assault, Sower of Discord and Illusionist's
//!   Gambit.
//!
//! Plus a few effects only lane PC's cards use, given their multiplayer meaning where they
//! resolve (Expropriate's votes, Martial Impetus, Mardu Siegebreaker, Quartzwood Crasher, Deus of
//! Calamity's "that player").

use super::*;
use crate::card::MpPcRole;

/// Lane PC's multiplayer state (more than two players only).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MpPcState {
    /// Cut a Deal: how many opponents drew a card this way (read by the "you draw" that follows).
    pub drew: u8,
    /// Sower of Discord's two chosen players: (Sower, its zcc, one, the other).
    pub sower: Vec<(ObjId, u32, PlayerId, PlayerId)>,
    /// Sower of Discord: the first player chosen while the second is asked (the Sower, its zcc,
    /// the first player).
    pub sower_first: Option<(ObjId, u32, PlayerId)>,
    /// Illusionist's Gambit: creatures that can't attack this player this turn (creature, zcc,
    /// turn, the player).
    pub no_attack: Vec<(ObjId, u32, u32, PlayerId)>,
}

/// A choice lane PC asks outside an effect that can run again (`AfterChoice::MpPc`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpPcChoice {
    /// Sower of Discord's first player (any player): the Sower and its zcc.
    SowerFirst(ObjId, u32),
    /// Sower of Discord's second player (any player but the first).
    SowerSecond(ObjId, u32, PlayerId),
    /// Nyxathid's "choose an opponent" (lane PC, game/lp_pc.rs): the Nyxathid and its zcc.
    ChosenOpponent(ObjId, u32),
    /// Risky Move (lane PC, game/lp_pc.rs): the creature, its zcc; the opponent is chosen before
    /// the flip.
    RiskyMoveFlip(ObjId, u32),
}

impl Game {
    fn mppc_role(&self, item: &StackItem) -> MpPcRole {
        self.def_of(item.source).mp_pc.role
    }

    fn mppc_attacking(&self, c: ObjId) -> bool {
        self.combat.as_ref().is_some_and(|cb| cb.attackers.contains(&c))
    }

    /// "Defending player" / "that player" of `item` (CR 506.2, 508.5): the player the trigger is
    /// about (`StackItem::about`: the player dealt damage, who cast, who sacrificed, ...), else
    /// the defending player of the attacking creature it's about (an annihilator granted to it:
    /// `extra`) or of its attacking source, else its first target player (The Great Work's "they").
    pub(super) fn mppc_that_player(&self, item: &StackItem) -> Option<PlayerId> {
        if let Some(q) = item.about {
            return Some(q);
        }
        if let Some(x) = item.extra.filter(|&x| self.mppc_attacking(x)) {
            return Some(self.defending_player(x));
        }
        if self.mppc_attacking(item.source) {
            return Some(self.defending_player(item.source));
        }
        item.targets.iter().find_map(|t| match *t {
            Chosen::Player(q) => Some(q),
            Chosen::Object(..) => None,
        })
    }

    /// Gisa's Favorite Shovel at more than two players: "defending player" is the equipped
    /// attacking creature's (with per-attacker combat, each attacker has its own).
    pub(super) fn mppc_equipped_defender(&self, src: ObjId) -> PlayerId {
        match self.obj(src).attached_to {
            Some((c, z)) if self.obj(c).zcc == z && self.mppc_attacking(c) => self.defending_player(c),
            _ => self.defending_player(src),
        }
    }

    /// `e` with its "each opponent" made seat `q` (only the effects lane PC's role cards use).
    fn mppc_for_seat(e: Effect, q: PlayerId) -> Option<Effect> {
        let each = Who::EachOpponent;
        let w = Who::Seat(q as u8);
        Some(match e {
            Effect::SacrificePermanents { who, n } if who == each => {
                Effect::SacrificePermanents { who: w, n }
            }
            Effect::Discard { who, n } if who == each => Effect::Discard { who: w, n },
            Effect::PoisonCounters { who, n } if who == each => Effect::PoisonCounters { who: w, n },
            Effect::Draw { who, n } if who == each => Effect::Draw { who: w, n },
            Effect::CreateToken { who, def, n } if who == each => Effect::CreateToken { who: w, def, n },
            _ => return None,
        })
    }

    /// More than two players: runs `e` of `item` the way its card's `MpPcRole` reads it, if it
    /// does; returns whether it did (the caller then does nothing more with `e`).
    pub(super) fn mppc_effect(&mut self, item: &StackItem, legal: &[bool], e: Effect) -> bool {
        let p = item.controller;
        let src = item.source;
        match self.mppc_role(item) {
            MpPcRole::ThatPlayer => {
                let that = self
                    .mppc_that_player(item)
                    .filter(|&q| q != p && !self.has_left(q));
                match e {
                    // The Great Work, chapter I: "... to target opponent and each creature they control."
                    Effect::DamageEachOpponentAndTheirs {
                        amount,
                        player,
                        planeswalkers,
                    } => {
                        let Some(q) = that else { return true };
                        let mut targets: Vec<Target> = Vec::new();
                        if player {
                            targets.push(Target::Player(q));
                        }
                        targets.extend(
                            self.permanents(q)
                                .filter(|&x| {
                                    let t = self.types_of(x);
                                    t.creature || (planeswalkers && t.planeswalker)
                                })
                                .map(Target::Object),
                        );
                        for t in targets {
                            self.deal_damage(src, t, amount);
                        }
                        true
                    }
                    // Balefire Dragon: "... to each creature that player controls."
                    Effect::DamageAmountToEachOpponentCreature => {
                        let n = item.amount;
                        if let (Some(q), true) = (that, n > 0) {
                            for c in self.creatures(q).collect::<Vec<_>>() {
                                self.deal_damage(src, Target::Object(c), n);
                            }
                        }
                        true
                    }
                    // Hellkite Tyrant: "gain control of all artifacts that player controls."
                    Effect::GainControlOfOpponentsArtifacts => {
                        if let Some(q) = that {
                            let turn = self.turn;
                            let theirs: Vec<ObjId> = self
                                .permanents(q)
                                .filter(|&a| self.types_of(a).artifact)
                                .collect();
                            for a in theirs {
                                let o = self.obj_mut(a);
                                o.controller = p;
                                o.since_turn = turn; // CR 302.6
                            }
                        }
                        true
                    }
                    _ => match Game::mppc_for_seat(e, 0) {
                        Some(_) => {
                            if let Some(q) = that {
                                let one = Game::mppc_for_seat(e, q).expect("same effect");
                                self.run_effect(item, legal, one);
                            }
                            true
                        }
                        None => false,
                    },
                }
            }
            MpPcRole::GiftOpponent => {
                if Game::mppc_for_seat(e, 0).is_none() {
                    return false;
                }
                // The opponent the gift was promised to (asked once; the effect runs again then).
                let Some(q) = self.effect_opponent(p, e) else {
                    return true;
                };
                let one = Game::mppc_for_seat(e, q).expect("same effect");
                self.run_effect(item, legal, one);
                true
            }
            MpPcRole::DrawPerOpponentWhoDrew => match e {
                Effect::Draw {
                    who: Who::EachOpponent,
                    n,
                } => {
                    let mut drew = 0u8;
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        let before = self.players[q].hand.len();
                        for _ in 0..n {
                            self.draw(q);
                        }
                        if self.players[q].hand.len() > before {
                            drew += 1;
                        }
                    }
                    self.mppc.drew = drew;
                    true
                }
                Effect::Draw { who: Who::You, n } => {
                    let k = std::mem::take(&mut self.mppc.drew);
                    for _ in 0..(k as u32 * n as u32) {
                        self.draw(p);
                    }
                    true
                }
                _ => false,
            },
            MpPcRole::Plain
            | MpPcRole::EachPlayerAttacked
            | MpPcRole::ChooseTwoPlayers
            | MpPcRole::CantAttackCasterNextCombat => false,
        }
    }

    /// More than two players, `slot_ok`: whether object `x` may be a target of `item` by its
    /// card's role: a "that player"'s permanent (Deus of Calamity, Kogla, Questing Beast), or a
    /// creature attacking the player the trigger is about (Echoing Assault).
    pub(super) fn mppc_slot_ok(&self, item: &StackItem, x: ObjId) -> bool {
        match self.mppc_role(item) {
            MpPcRole::ThatPlayer => {
                let o = self.obj(x);
                if o.zone != Zone::Battlefield || o.controller == item.controller {
                    return true;
                }
                // No player to be about (Kogla entering): any opponent's, as written.
                self.mppc_that_player(item).is_none_or(|q| q == o.controller)
            }
            MpPcRole::EachPlayerAttacked => match item.about {
                Some(q) if self.mppc_attacking(x) => self.defending_player(x) == q,
                // Karazikar's "target creature that player controls" (not attacking).
                Some(q)
                    if self.obj(x).zone == Zone::Battlefield && self.obj(x).controller != item.controller =>
                {
                    self.obj(x).controller == q
                }
                _ => true,
            },
            _ => true,
        }
    }

    /// More than two players, after `When::YouAttack` fired (triggers from `before` on):
    /// Echoing Assault's "Whenever you attack a player" triggers once for each player attacked
    /// (CR 508.3a, 603.2c), about that player.
    pub(super) fn mppc_you_attacked(&mut self, before: usize) {
        let players: Vec<PlayerId> = match self.combat.as_ref() {
            Some(c) if self.multi_combat_now() => {
                let mut v: Vec<PlayerId> = Vec::new();
                for &(_, q) in &c.attacked {
                    if !v.contains(&q) {
                        v.push(q);
                    }
                }
                v
            }
            Some(_) => vec![self.defender()],
            None => return,
        };
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            if self.def_of(t.source).mp_pc.role != MpPcRole::EachPlayerAttacked || t.about.is_some() {
                i += 1;
                continue;
            }
            let one = self.triggered.remove(i);
            let mut sorted: Vec<PlayerId> = self
                .opponents(self.active)
                .filter(|q| players.contains(q))
                .collect();
            sorted.dedup();
            for q in sorted {
                let mut it = one.clone();
                it.about = Some(q);
                self.triggered.insert(i, it);
                i += 1;
            }
        }
    }

    /// More than two players, multi_combat: a token put onto the battlefield attacking by an
    /// ability about player `q` (Echoing Assault: "attacking that player") attacks them.
    pub(super) fn mppc_attacking_token(&mut self, item: &StackItem, id: ObjId) {
        if !self.multi_combat_now() {
            return;
        }
        if let (Some(q), Some(c)) = (item.about, self.combat.as_mut()) {
            c.attacked.retain(|e| e.0 != id);
            c.attacked.push((id, q));
        }
    }

    /// Mardu Siegebreaker at more than two players with per-attacker combat: "for each opponent,
    /// create a tapped token that's a copy of the exiled card attacking that opponent" (CR 506.3a:
    /// put onto the battlefield attacking, not declared). Returns false (do the two-player
    /// effect) with combat-lite, where every attacker attacks the one defending player.
    pub(super) fn mppc_siegebreaker(&mut self, item: &StackItem) -> bool {
        if !self.multi_combat_now() {
            return false;
        }
        let src = item.source;
        let zcc = self.obj(src).zcc;
        let linked: Vec<ObjId> = self
            .links
            .iter()
            .filter(|&&(s, z, card)| s == src && z == zcc && self.obj(card).zone == Zone::Exile)
            .map(|&(_, _, card)| card)
            .collect();
        let opps: Vec<PlayerId> = self.opponents(item.controller).collect();
        for card in linked {
            for &q in &opps {
                let def = self.obj(card).def;
                let id = self.add_card(item.controller, def, Zone::Hand);
                self.obj_mut(id).copy_token = true;
                self.move_to(id, Zone::Battlefield);
                let o = self.obj_mut(id);
                o.tapped = true;
                o.sacrifice_at_end = true;
                if let Some(c) = self.combat.as_mut() {
                    c.attackers.push(id);
                    c.attacked.push((id, q));
                }
            }
        }
        true
    }

    /// Martial Impetus at more than two players: "each other creature that's attacking one of
    /// your opponents gets +P/+T until end of turn" (the Aura's controller's opponents; the
    /// goaded creature may be another player's, attacking someone else).
    pub(super) fn mppc_martial_impetus(&mut self, item: &StackItem, power: i32, toughness: i32) {
        let me = item.controller;
        let enchanted = self.obj(item.source).attached_to.map(|(x, _)| x);
        let attackers = self
            .combat
            .as_ref()
            .map(|c| c.attackers.clone())
            .unwrap_or_default();
        for a in attackers.into_iter().filter(|&a| Some(a) != enchanted) {
            let d = self.defending_player(a);
            let at_player = self
                .combat
                .as_ref()
                .is_some_and(|c| !c.at_planeswalker.iter().any(|&(x, _)| x == a));
            if d == me || !at_player {
                continue;
            }
            let zcc = self.obj(a).zcc;
            self.until_eot.push(Modifier {
                obj: a,
                zcc,
                power,
                toughness,
                keywords: Keywords::NONE,
                dies: None,
            });
        }
    }

    /// Quartzwood Crasher at more than two players: one trigger for each player `p`'s tramplers
    /// dealt combat damage to, with that player's damage (`hits`: each player hit and the amount
    /// its tramplers dealt them), about them.
    pub(super) fn mppc_tramplers_hit(&mut self, p: PlayerId, hits: &[(PlayerId, i32)]) {
        for &(q, n) in hits {
            if n <= 0 {
                continue;
            }
            let before = self.triggered.len();
            self.fire(p, When::YourTramplersDealCombatDamageToPlayer, None);
            for t in &mut self.triggered[before..] {
                t.amount = n;
                t.about = Some(q);
            }
        }
    }

    /// Expropriate at more than two players (CR 701.38a [CR?] council's dilemma): every player
    /// votes, starting with the caster and going on in turn order.
    pub(super) fn mppc_expropriate_begin(&mut self, p: PlayerId) {
        let next = self.chain_begin(p);
        self.ask(
            p,
            Decision::ExpropriateVote {
                voter: p,
                next,
                time: 0,
                money: Vec::new(),
            },
        );
    }

    /// Expropriate: `voter` voted (`time_vote`: for time). The next voter votes; after the last, the
    /// caster takes the extra turns and picks a permanent of each money voter.
    pub(super) fn mppc_expropriate_voted(
        &mut self,
        voter: PlayerId,
        next: Option<PlayerId>,
        mut time: u8,
        mut money: Vec<PlayerId>,
        time_vote: bool,
    ) {
        self.w4cct_voted(
            voter,
            SecretChoice::Word(if time_vote { "time" } else { "money" }),
        );
        if time_vote {
            time += 1;
        } else {
            money.push(voter);
        }
        let again = Decision::ExpropriateVote {
            voter,
            next,
            time,
            money: money.clone(),
        };
        if !self.w4dc_more_votes(voter, again) {
            self.mppc_expropriate_go_on(voter, next, time, money);
        }
    }

    /// `voter` has no more votes to cast.
    pub(super) fn mppc_expropriate_go_on(
        &mut self,
        voter: PlayerId,
        next: Option<PlayerId>,
        time: u8,
        money: Vec<PlayerId>,
    ) {
        let next = self.w4dc_next_voter(next); // game/w4c_dmgchange.rs
                                               // Two players: the caster voted first, so it's the voter while there's a next one.
        let caster = if self.n_players() > 2 {
            self.chain_start
        } else if next.is_some() {
            voter
        } else {
            self.prev_seat(voter)
        };
        if let Some(q) = next {
            let after = self.chain_after(q);
            self.ask(
                q,
                Decision::ExpropriateVote {
                    voter: q,
                    next: after,
                    time,
                    money,
                },
            );
            return;
        }
        self.w4cct_finished(); // Erestor, Model of Unity (game/w4c_ctype.rs)
        for _ in 0..time {
            self.extra_turns.push(caster);
        }
        self.expropriate_next_pick(caster, money);
    }

    /// Illusionist's Gambit at more than two players: the removed creatures attack in the
    /// additional combat if able, and not the caster or their planeswalkers (CR 506.4). Kept as an
    /// attack requirement this turn (`MpMbState::must_attack`, CR 508.1d) plus "can't attack the
    /// caster" (`no_attack`). Returns false (the two-player effect: they can't attack at all) otherwise.
    pub(super) fn mppc_gambit(&mut self, item: &StackItem, attackers: &[ObjId]) -> bool {
        if self.mppc_role(item) != MpPcRole::CantAttackCasterNextCombat {
            return false;
        }
        let (turn, caster) = (self.turn, item.controller);
        self.mppc.no_attack.retain(|e| e.2 == turn);
        for &a in attackers {
            if self.obj(a).zone == Zone::Battlefield {
                self.untap_by_effect(a);
                let zcc = self.obj(a).zcc;
                self.mppc.no_attack.push((a, zcc, turn, caster));
                // "Attacks that combat if able" (CR 508.1d): a requirement, not goad (lane MB,
                // game/mp_mb.rs), so another player's planeswalker or battle meets it.
                self.mpmb.must_attack.retain(|e| e.2 == turn);
                self.mpmb.must_attack.push((a, zcc, turn));
            }
        }
        true
    }

    /// More than two players: whether `id` can't attack the player `defender()` answers for now
    /// (Illusionist's Gambit).
    pub(super) fn mppc_cant_attack_defender(&self, id: ObjId) -> bool {
        if self.mppc.no_attack.is_empty() {
            return false;
        }
        let (zcc, turn, d) = (self.obj(id).zcc, self.turn, self.defender());
        self.mppc
            .no_attack
            .iter()
            .any(|&(x, z, t, q)| x == id && z == zcc && t == turn && q == d)
    }
}

impl Game {
    /// Sower of Discord entering at more than two players: "As this creature enters, choose two
    /// players." The controller chooses one player, then another (asked before the next priority).
    pub(super) fn mppc_entered(&mut self, id: ObjId) {
        if self.def_of(id).mp_pc.role != MpPcRole::ChooseTwoPlayers {
            return;
        }
        let zcc = self.obj(id).zcc;
        let p = self.obj(id).controller;
        self.choices_due
            .push((p, AfterChoice::MpPc(MpPcChoice::SowerFirst(id, zcc))));
    }

    /// Whether a pending lane PC choice is "choose a player" (any player), not "an opponent".
    pub(super) fn mppc_any_player(k: &AfterChoice) -> bool {
        matches!(
            k,
            AfterChoice::MpPc(MpPcChoice::SowerFirst(..) | MpPcChoice::SowerSecond(..))
        )
    }

    /// The players offered for a `Decision::ChoosePlayer` lane PC asked: every player but the one
    /// already chosen (Sower of Discord's second).
    pub(super) fn mppc_player_offered(&self, q: PlayerId) -> bool {
        match self.after_choice.as_ref() {
            Some((AfterChoice::MpPc(MpPcChoice::SowerSecond(_, _, first)), _)) => q != *first,
            _ => true,
        }
    }

    /// Lane PC's choice `k` was answered with `q`.
    pub(super) fn mppc_chosen(&mut self, q: PlayerId, k: MpPcChoice) {
        match k {
            MpPcChoice::SowerFirst(id, zcc) => {
                let p = self.obj(id).controller;
                let then = self.active;
                self.after_choice = Some((AfterChoice::MpPc(MpPcChoice::SowerSecond(id, zcc, q)), then));
                let purpose = PlayerPurpose::Player;
                self.ask(p, Decision::ChoosePlayer { purpose });
            }
            MpPcChoice::SowerSecond(id, zcc, first) => {
                let live: Vec<bool> = self.mppc.sower.iter().map(|e| self.obj(e.0).zcc == e.1).collect();
                let mut keep = live.into_iter();
                self.mppc
                    .sower
                    .retain(|e| keep.next().unwrap_or(false) && e.0 != id);
                self.mppc.sower.push((id, zcc, first, q));
            }
            MpPcChoice::ChosenOpponent(id, zcc) => self.lppc_choose_opponent(id, zcc, q),
            MpPcChoice::RiskyMoveFlip(c, zcc) => self.lppc_risky_flip(c, zcc, q),
        }
    }

    /// Sower of Discord: the other chosen player when `p` is dealt damage (`None`: `p` isn't one
    /// of the two, or they weren't chosen).
    pub(super) fn mppc_sower_other(&self, sower: ObjId, p: PlayerId) -> Option<PlayerId> {
        let zcc = self.obj(sower).zcc;
        let &(_, _, a, b) = self.mppc.sower.iter().find(|e| e.0 == sower && e.1 == zcc)?;
        let other = if p == a {
            b
        } else if p == b {
            a
        } else {
            return None;
        };
        (!self.has_left(other)).then_some(other)
    }
}
