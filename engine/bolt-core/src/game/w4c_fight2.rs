//! Push 4 core, lane fight2: a third helping of attack and block rules, on top of lane restrict's
//! ([`super`], [`super::w4c_restrict2`]) and behind the same flag, `W4cRestrictState::on`.
//!
//! - "Can't attack that player this turn" (`W4cRestrictRule::CantAttackPlayer`), "can't sacrifice those
//!   creatures this turn", "attacks during its controller's next combat phase if able"
//!   (`W4cRestrictEnds::NextCombat`), "that player may draw a card. If they do, ...".

use super::*;

/// The lane's effects ([`W4cRestrictEffect::Fight2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFight2Effect {
    /// "That player may draw a card" (`Decision::MayDrawCard`); `CantAttackYouIfDrew` comes next.
    ThatPlayerMayDraw,
    /// "If they do, that player can't attack you or permanents you control during their next turn."
    CantAttackYouIfDrew,
    /// Gain control of all creatures the player in this slot controls until end of turn, untap them, and
    /// they gain haste. You can't attack that player or sacrifice those creatures this turn (Call for
    /// Aid).
    BorrowTheirCreatures(u8),
    /// The creature in this slot attacks during its controller's next combat phase if able (Trench
    /// Behemoth).
    AttacksNextCombat(u8),
}

impl Game {
    pub(in crate::game) fn w4f2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFight2Effect) {
        let me = item.controller;
        match e {
            W4cFight2Effect::ThatPlayerMayDraw => {
                let q = self.that_player(item);
                self.w4rs.asked_draw = None;
                if !self.players[q].lost {
                    self.w4rs.asked_draw = Some((q, self.draws_this_turn[q]));
                    self.ask(q, Decision::MayDrawCard { source: item.source });
                }
            }
            W4cFight2Effect::CantAttackYouIfDrew => {
                // As The Second Doctor (game/lp_pd.rs).
                if let Some((q, before)) = self.w4rs.asked_draw.take() {
                    if self.draws_this_turn[q] > before {
                        let (turn, until) = (self.turn, self.next_turn_of(q));
                        self.lppd.cant_attack.retain(|e| e.2 >= turn);
                        self.lppd.cant_attack.push((q, me, until));
                    }
                }
            }
            W4cFight2Effect::BorrowTheirCreatures(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let turn = self.turn;
                let all: Vec<ObjId> = self.creatures(q).collect();
                for &x in &all {
                    let zcc = self.obj(x).zcc;
                    if q != me {
                        self.control_until_eot.push((x, zcc, q));
                        let o = self.obj_mut(x);
                        o.controller = me;
                        o.since_turn = turn; // CR 302.6
                    }
                    self.w4rs.kept.push((x, zcc, me, turn));
                }
                for &x in &all {
                    self.untap_by_effect(x);
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HASTE,
                        dies: None,
                    });
                }
                self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                    rule: W4cRestrictRule::CantAttackPlayer(W4cRestrictWho::YOURS, q as u8),
                    source: (item.source, self.obj(item.source).zcc),
                    p: me,
                    object: None,
                    ends: W4cRestrictEnds::Turn(turn),
                    after_odric: None,
                });
            }
            W4cFight2Effect::AttacksNextCombat(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                    rule: W4cRestrictRule::MustAttack(W4cRestrictWho::THIS, W4cRestrictGoal::Any),
                    source: (item.source, self.obj(item.source).zcc),
                    p: me,
                    object: Some((x, self.obj(x).zcc)),
                    ends: W4cRestrictEnds::NextCombat,
                    after_odric: None,
                });
            }
        }
    }

    /// A combat phase begins (`Game::combats_this_turn` is counted already): "its controller's next
    /// combat phase" is this one for the active player's creatures.
    pub(in crate::game) fn w4f2_combat_began(&mut self) {
        let now = W4cRestrictEnds::Combat(self.turn, self.combats_this_turn);
        let mut rules = std::mem::take(&mut self.w4rs.turn_rules);
        for t in &mut rules {
            if t.ends != W4cRestrictEnds::NextCombat {
                continue;
            }
            if let Some((x, z)) = t.object {
                if self.obj(x).zcc == z && self.obj(x).controller == self.active {
                    t.ends = now;
                }
            }
        }
        self.w4rs.turn_rules = rules;
    }

    /// Its controller can't sacrifice `id` this turn (`Game::unsacrificeable`).
    pub(in crate::game) fn w4f2_unsacrificeable(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.w4rs.kept.contains(&(id, o.zcc, o.controller, self.turn))
    }
}
