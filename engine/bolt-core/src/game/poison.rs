//! Lane T's poison pieces (Patient Zero, 2026-12-01): granted toxic (CR 702.164), "whenever you
//! proliferate" (CR 701.27), corrupted (an opponent with three or more poison counters), and the
//! effects the deck's poison cards need. Poison counters themselves (CR 122.1f), the ten-counter loss
//! (CR 704.5c), infect (CR 702.90) and printed toxic were already in the engine.
//! The hooks game.rs calls: [`Game::toxic_of`] (combat damage and `Scope::YourCreaturesWithToxic`),
//! [`Game::not_blocked_by_color_now`] (`can_block`), [`Game::fire_proliferated`] (`Effect::Proliferate`),
//! [`Game::attacked_player_poisoned`] (`Condition::AttackedPlayerPoisoned`),
//! [`Game::hexproof_unblockable_color`] (`Decision::ProtectionColor` while `hexproof_color_pending`) and
//! [`Game::poison_effect`] (`run_effect`).

use super::*;

impl Game {
    /// A card's Phyrexian pips (CR 107.4f), one-color ({B/P}) and hybrid ({G/W/P}, CR 107.4g): each
    /// paid with 2 life when it's cast for its alternative "life" cost.
    pub(super) fn phyrexian_pips(def: &CardDef) -> u8 {
        def.phyrexian.iter().sum::<u8>() + def.mana_ext.phyrexian_hybrid.iter().sum::<u8>()
    }

    /// Toxic N on `id` (CR 702.164b: instances add up): printed, unless it lost its abilities, plus
    /// toxic granted until end of turn.
    pub fn toxic_of(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        let printed = if self.lost_abilities(id) {
            0
        } else {
            self.def_of(id).toxic as i32
        };
        let granted: i32 = self
            .toxic_until_eot
            .iter()
            .filter(|&&(x, z, t, _)| x == id && z == o.zcc && t == self.turn)
            .map(|e| e.3 as i32)
            .sum();
        printed + granted + self.lppa_attached_toxic(id) + self.g13_toxic(id) as i32
        // Karumonix (game/grow13.rs)
    }

    /// "It can't be blocked by creatures of that color this turn" (Skrelv, Defector Mite).
    pub(super) fn not_blocked_by_color_now(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let zcc = self.obj(attacker).zcc;
        let colors = self.colors_of(blocker);
        self.not_blocked_by_color_eot
            .iter()
            .any(|&(a, z, t, c)| a == attacker && z == zcc && t == self.turn && colors[c as usize % 5])
    }

    /// `p` proliferated `times` times (CR 701.27): "whenever you proliferate" triggers once each time,
    /// whether or not anything had counters (Ezuri), and from `p`'s graveyard (Voidwing Hybrid).
    pub(super) fn fire_proliferated(&mut self, p: PlayerId, times: u8) {
        for _ in 0..times {
            self.fire(p, When::YouProliferate, None);
            for g in self.players[p].graveyard.clone() {
                let whens: Vec<When> = self.def_of(g).triggers.iter().map(|tr| tr.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if w == When::YouProliferateFromGraveyard {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            ..Game::casting(g, p)
                        });
                    }
                }
            }
        }
    }

    /// Norn's Decree: one or more players being attacked are poisoned. 1v1: the active player's
    /// opponent has a poison counter and an attacker is attacking them, not only planeswalkers.
    pub(super) fn attacked_player_poisoned(&self) -> bool {
        if self.multi_combat_now() {
            // multi_combat: any player an attacker attacks directly.
            return self.combat.as_ref().is_some_and(|c| {
                c.attacked
                    .iter()
                    .any(|&(a, q)| self.players[q].poison > 0 && !c.at_planeswalker.iter().any(|w| w.0 == a))
            });
        }
        let q = self.defender();
        self.players[q].poison > 0
            && self.combat.as_ref().is_some_and(|c| {
                c.attackers
                    .iter()
                    .any(|a| !c.at_planeswalker.iter().any(|w| w.0 == *a))
            })
    }

    /// The answer to Skrelv's `Decision::ProtectionColor`: `target` gains hexproof from color `c` until
    /// end of turn and can't be blocked by creatures of that color this turn.
    pub(super) fn hexproof_unblockable_color(&mut self, target: ObjId, c: u8) {
        if self.obj(target).zone != Zone::Battlefield {
            return;
        }
        let (zcc, turn) = (self.obj(target).zcc, self.turn);
        let mut colors = [false; 5];
        colors[c as usize] = true;
        self.hexproof_from_colors_eot.push((target, zcc, turn, colors));
        self.not_blocked_by_color_eot.retain(|e| e.2 == turn);
        self.not_blocked_by_color_eot.push((target, zcc, turn, c));
    }

    /// The player putting counters now: the controller of what's resolving, else `fallback` (the
    /// permanent's controller, or a damage source's).
    pub(super) fn counter_putter(&self, fallback: PlayerId) -> PlayerId {
        self.resolving.as_ref().map_or(fallback, |r| r.item.controller)
    }

    /// Vorinclex, Monstrous Raider: `n` counters `putter` would put, doubled once for each Vorinclex
    /// they control and halved (rounded down) once for each an opponent controls.
    pub fn vorinclex_scale(&self, putter: PlayerId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let count = |q: PlayerId| {
            self.permanents(q)
                .filter(|&x| {
                    self.def_of(x).mana_ext.doubles_your_counters_halves_theirs && !self.lost_abilities(x)
                })
                .count()
        };
        let theirs: usize = self.opponents(putter).map(count).sum();
        // Innkeeper's Talent, level 3 (game/w4c_want4.rs), doubles too.
        let talents = self
            .permanents(putter)
            .filter(|&x| self.w4c_want4_doubles_counters(x))
            .count();
        let mine = count(putter) + talents;
        let mut n = n.saturating_mul(1 << mine.min(10));
        for _ in 0..theirs {
            n /= 2;
        }
        n
    }

    /// Lane T's effects, from `run_effect`.
    pub(super) fn poison_effect(&mut self, item: &StackItem, legal: &[bool], e: Effect) {
        let p = item.controller;
        match e {
            Effect::CreateTokensPerOpponentPoison { def } => {
                // "for each poison counter your opponents have": the total.
                let total: i32 = self.opponents(p).map(|q| self.players[q].poison.max(0)).sum();
                let n = total.clamp(0, u8::MAX as i32) as u8;
                if n > 0 {
                    self.run_effect(
                        item,
                        legal,
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n,
                        },
                    );
                }
            }
            Effect::OpponentCreaturesMinusPerPoison => {
                // Each opponent's creatures, by that player's own poison count.
                for q in self.opponents(p) {
                    let x = self.players[q].poison;
                    if x > 0 {
                        for c in self.creatures(q).collect::<Vec<_>>() {
                            let zcc = self.obj(c).zcc;
                            self.until_eot.push(Modifier {
                                obj: c,
                                zcc,
                                power: -x,
                                toughness: -x,
                                keywords: Keywords::NONE,
                                dies: None,
                            });
                        }
                    }
                }
            }
            Effect::EachOpponentSacrificesCreatureOrPlaneswalker => {
                self.chain_start = p;
                let q = self.next_seat(p);
                let after = self.chain_after(q);
                self.sacrifice_creature_or_walker_next(q, after);
            }
            Effect::RevealTopCreatureOrPlaneswalkerToHandElseMayBottom => {
                if let Some(c) = self.players[p].library.last().copied() {
                    let t = self.def_of(c).types;
                    if t.creature || t.planeswalker {
                        self.move_to(c, Zone::Hand);
                    } else {
                        self.ask(p, Decision::Tuck { card: c });
                    }
                }
            }
            Effect::GrantToxicEot { slot, n } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn) = (self.obj(id).zcc, self.turn);
                    self.toxic_until_eot.retain(|e| e.2 == turn);
                    self.toxic_until_eot.push((id, zcc, turn, n));
                }
            }
            Effect::HexproofAndUnblockableByChosenColorEot(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        // `ProtectionColor`'s `Mode(c)`, answered as Skrelv's choice (no new decision
                        // kind: the play net's decision vocabulary stays as it is).
                        self.hexproof_color_pending = Some(id);
                        self.ask(p, Decision::ProtectionColor { target: id });
                    }
                }
            }
            Effect::PlusCounterOnACreatureYouControl => {
                if self.creatures(p).next().is_some() {
                    self.ask(p, Decision::DistributeCounters { left: 1 });
                }
            }
            _ => unreachable!("not a lane T effect: {e:?}"),
        }
    }
}
