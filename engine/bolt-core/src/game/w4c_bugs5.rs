//! Push 4, core lane bugs5: rules faults in live cards. Tests: bolt-cards/tests/w4_c_bugs5.rs.
use super::*;

/// The lane's state (`Game::w4b5`).
#[derive(Clone, Debug, Default)]
pub struct W4cB5State {
    /// Creatures that died in the event going on: cleared as each effect, state-based action check
    /// and player action begins.
    pub died_now: Vec<ObjId>,
    /// Exerted permanents that won't untap in the exerting player's next untap step.
    pub exerted: Vec<Exerted>,
    /// Attackers of the declaration going on whose "you may exert" is answered.
    pub exert_asked: Vec<ObjId>,
}

/// A permanent `player` exerted (CR 701.43a). `Object::skip_untap` is set too; `other`: it was set
/// already, by an effect of its own.
#[derive(Clone, Copy, Debug)]
pub struct Exerted {
    pub id: ObjId,
    pub zcc: u32,
    pub player: PlayerId,
    pub other: bool,
}

impl Game {
    /// The opponents of `p` in APNAP order (CR 101.4): "each opponent faces a villainous choice" (CR
    /// 701.55d), whoever's turn it is.
    pub(super) fn w4b5_apnap_opponents(&self, p: PlayerId) -> Vec<PlayerId> {
        self.apnap().filter(|&q| q != p).collect()
    }

    /// CR 303.4c, 704.5m: an Aura enchanting a player who left the game goes to its owner's graveyard.
    pub(super) fn w4b5_auras_on_left_players(&self, dies: &mut Vec<ObjId>) {
        dies.extend(self.battlefield.iter().copied().filter(|&x| {
            let o = self.obj(x);
            o.attached_to.is_none()
                && o.enchanted_player.is_some_and(|q| self.has_left(q))
                && self.def_of(x).aura
                && !self.phased_out_now(x)
        }));
    }

    /// The spell `item` is an Adventure, Omen or prepared half: it has only that half's
    /// characteristics (CR 716.3b). A split card's right half and a Room's door aren't these.
    pub(super) fn w4b5_inset(&self, item: &StackItem) -> bool {
        let d = self.def_of(item.source);
        item.mode == Some(OMEN_MODE) && d.omen.is_some() && !d.zones.room && !d.subsystems.split_card
    }

    /// The mana cost of the spell `item`: the half's being cast (CR 709.3b, 709.5b, 716.3b).
    pub(super) fn w4b5_spell_cost(&self, item: &StackItem) -> ManaCost {
        let d = self.def_of(item.source);
        match &d.omen {
            Some(o) if item.mode == Some(OMEN_MODE) && !d.subsystems.split_card => o.cost,
            _ if d.zones.room => d.subsystems.left_cost.unwrap_or(d.cost),
            _ => self.cast_mana_cost(item),
        }
    }

    /// Evolve (CR 702.100a): `c` is bigger than the evolving `src`: greater power and/or toughness.
    /// `gone`: `c` left the battlefield, so as it last was there (CR 608.2h).
    fn w4b5_bigger(&self, c: ObjId, src: ObjId, gone: bool) -> bool {
        let (p, t) = if gone {
            (self.obj(c).last_power, self.obj(c).last_toughness)
        } else {
            (self.power(c), self.toughness(c))
        };
        p > self.power(src) || t > self.toughness(src)
    }

    fn w4b5_evolves(&self, item: &StackItem) -> bool {
        matches!(item.kind, StackKind::Trigger(_))
            && self
                .ability_of(item)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::Evolve(_)))
    }

    /// Creature `c` just entered: an evolve ability it isn't big enough for doesn't trigger (CR
    /// 603.4). The triggers just fired are those from `before`.
    pub(super) fn w4b5_evolve_triggers(&mut self, before: usize, c: ObjId) {
        let mut i = before;
        while i < self.triggered.len() {
            let t = &self.triggered[i];
            if self.w4b5_evolves(t) && !self.w4b5_bigger(c, t.source, false) {
                self.triggered.remove(i);
            } else {
                i += 1;
            }
        }
    }

    /// Evolve's creature isn't a target: the ability resolves without it (CR 608.2h).
    pub(super) fn w4b5_not_a_target(&self, item: &StackItem) -> bool {
        self.w4b5_evolves(item)
    }

    /// Evolve resolves: the creature is compared again (CR 603.4, 702.100a).
    pub(super) fn w4b5_evolve(&mut self, item: &StackItem, slot: u8) {
        let src = item.source;
        if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
            return;
        }
        let Some(&Chosen::Object(c, zcc)) = item.targets.get(slot as usize) else {
            return;
        };
        let gone = self.obj(c).zone != Zone::Battlefield || self.obj(c).zcc != zcc;
        if self.w4b5_bigger(c, src, gone) {
            self.add_counters(src, 1);
        }
    }

    /// `p` exerts `c`: it won't untap during `p`'s next untap step (CR 701.43a).
    pub(super) fn w4b5_exert(&mut self, c: ObjId, p: PlayerId) {
        let (turn, zcc) = (self.turn, self.obj(c).zcc);
        let known = self.w4b5.exerted.iter().any(|e| (e.id, e.zcc) == (c, zcc));
        let other = self.obj(c).skip_untap && !known;
        let o = self.obj_mut(c);
        o.exerted_turn = Some(turn);
        o.skip_untap = true;
        let e = Exerted {
            id: c,
            zcc,
            player: p,
            other,
        };
        self.w4b5
            .exerted
            .retain(|e| (e.id, e.zcc, e.player) != (c, zcc, p));
        self.w4b5.exerted.push(e);
    }

    /// `a`'s untap step begins: what another player exerted untaps now (CR 701.43a: "your next untap
    /// step"). `skipped`: this untap step is skipped, so it isn't the next one.
    pub(super) fn w4b5_untap_begins(&mut self, a: PlayerId, skipped: bool) {
        let all = std::mem::take(&mut self.w4b5.exerted);
        for e in all {
            let o = self.obj(e.id);
            if o.zone != Zone::Battlefield || o.zcc != e.zcc {
                continue; // a new object (CR 400.7)
            }
            let due = e.player == a && !skipped;
            if (!due || o.controller != a) && !e.other {
                self.obj_mut(e.id).skip_untap = false;
            }
            if !due {
                self.w4b5.exerted.push(e);
            }
        }
    }

    /// `a`'s untap step is done: the permanents still exerted are marked again.
    pub(super) fn w4b5_untap_done(&mut self, a: PlayerId) {
        for i in 0..self.w4b5.exerted.len() {
            let e = self.w4b5.exerted[i];
            if self.obj(e.id).controller == a {
                self.w4b5.exerted[i].other = false; // that effect's untap step was this one
            }
            self.obj_mut(e.id).skip_untap = true;
        }
    }

    /// The ability "When you do" of a creature that may be exerted as it attacks (Combat Celebrant):
    /// a trigger only the exerting fires.
    fn w4b5_exert_trigger(&self, c: ObjId) -> Option<usize> {
        self.def_of(c)
            .triggers
            .iter()
            .position(|t| t.when == When::Never && t.ability.effects.contains(&Effect::ExertSelfUntapOthers))
    }

    /// The next attacker whose exerting is still to be asked: "If this creature hasn't been exerted
    /// this turn, you may exert it as it attacks", an optional cost to attack (CR 508.1g, 701.43d).
    pub(super) fn w4b5_exert_next(&self) -> Option<ObjId> {
        let combat = self.combat.as_ref()?;
        combat.attackers.iter().copied().find(|&c| {
            !self.w4b5.exert_asked.contains(&c)
                && self.w4b5_exert_trigger(c).is_some()
                && self.obj(c).zone == Zone::Battlefield
                && self.obj(c).exerted_turn != Some(self.turn)
                && !self.lost_abilities(c)
        })
    }

    /// The attackers are chosen: asks about exerting the next one.
    pub(super) fn w4b5_ask_exert(&mut self, p: PlayerId) {
        if let Some(c) = self.w4b5_exert_next() {
            self.ask(
                p,
                Decision::LpPbAsk {
                    source: c,
                    player: p,
                    why: LpPbWhy::W4cB5Exert,
                },
            );
        }
    }

    /// The answer; then the declaration goes on (the next question, or the attack triggers).
    pub(super) fn w4b5_exert_answered(&mut self, p: PlayerId, c: ObjId, a: Action) {
        self.w4b5.exert_asked.push(c);
        if a == Action::Yes {
            self.w4b5_exert(c, p);
            if let Some(n) = self.w4b5_exert_trigger(c) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(c, p)
                });
            }
        }
        self.pending = Pending::DeclareAttackers(p);
        if self.w4b5_exert_next().is_some() {
            return self.w4b5_ask_exert(p);
        }
        let mut events = std::mem::take(&mut self.events);
        events.extend(self.apply(Action::FinishAttacks).expect("the attack was legal"));
        self.events = events;
        self.w4b5.exert_asked.clear();
    }
}
