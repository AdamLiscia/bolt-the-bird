//! Push 4 core, lane set2: small effects for its cards (bolt-cards/src/scripts/w4_c_set2.rs), and a Class's
//! end step trigger that looks at the level only as it triggers.
//!
//! Hooks: the beginning of the end step (behind [`W4cSet2State::on`]), and one line where granted "when this
//! creature dies" triggers fire ([`LAST_CONTROLLER`], which only this lane's effect sets).
//!
//! Known limit: core lane H remembers one set of counters per card, from the last time it left. A Lattice
//! Library that left twice with its trigger on the stack counts what it had the second time.

use super::*;
use crate::effect::W3cHKinds;

/// As the controller in `Modifier::dies`: whoever controlled the creature as it died.
pub const LAST_CONTROLLER: PlayerId = PlayerId::MAX;

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cSet2State {
    /// A card with `When::W4cSet2EndStepAtLevel` is in the game.
    pub on: bool,
}

/// Lane set2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSet2Effect {
    /// After `Effect::CreateToken` (which asks about Mirrormind Crown): put a number of +1/+1 counters on
    /// each token just created equal to the number of counters of the source's own named kind on the source
    /// (Lattice Library: study counters), as it last existed if it left, even if it came back (CR 400.7,
    /// 608.2h; core lane H remembers them, so its card turns that lane on).
    OwnCountersOnCreated,
    /// "Target creature in `slot` gains 'When this creature dies, ...'" until end of turn: the source's
    /// trigger number `trigger`, controlled by whoever controlled the creature as it died (CR 109.5, 113.8;
    /// `Effect::GrantDiesTrigger` gives it to this effect's controller).
    GrantDiesTriggerToCreature { slot: u8, trigger: usize },
    /// "Destroy target [permanent in `slot`]. Its controller creates a `def` token", whoever controlled
    /// it last (CR 608.2h), and even if it wasn't destroyed (Transmogrifying Wand).
    DestroyItsControllerCreates { slot: u8, def: usize },
}

impl Game {
    pub(super) fn w4set2_note_def(&mut self, def: usize) {
        self.w4set2.on |= self.defs[def]
            .triggers
            .iter()
            .any(|t| matches!(t.when, When::W4cSet2EndStepAtLevel(_)));
    }

    /// The beginning of `p`'s end step: the abilities their Classes have at their level now (CR 717.2a).
    pub(super) fn w4set2_end_step(&mut self, p: PlayerId) {
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let level = self.class_level(x);
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if matches!(w, When::W4cSet2EndStepAtLevel(l) if level >= l) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// The counters of its own named kind on the ability's source, or on that object as it left.
    fn w4set2_own_counters(&self, item: &StackItem) -> i32 {
        if self.still_same_source(item) {
            return self.w3ch_count_on(item.source, W3cHKinds::OWN);
        }
        let own = W3cHKinds::OWN.code();
        let last = self.w3ch.last.iter().find(|l| l.id == item.source);
        last.map_or(0, |l| {
            let of_kind = l.counters.iter().filter(|(k, _)| Some(*k) == own);
            of_kind.map(|(_, n)| *n).sum()
        })
    }

    pub(super) fn w4set2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cSet2Effect) {
        match e {
            W4cSet2Effect::OwnCountersOnCreated => {
                let n = self.w4set2_own_counters(item);
                if n > 0 {
                    for t in self.last_created.clone() {
                        self.add_counters(t, n);
                    }
                }
            }
            W4cSet2Effect::GrantDiesTriggerToCreature { slot, trigger } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: Some((item.source, trigger, LAST_CONTROLLER)),
                    });
                }
            }
            W4cSet2Effect::DestroyItsControllerCreates { slot, def } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let controller = self.obj(c).controller;
                self.run_effect(item, legal, Effect::Destroy(slot));
                // Through the effect, which asks about their Mirrormind Crown.
                let who = Who::Seat(controller as u8);
                self.run_effect(item, legal, Effect::CreateToken { who, def, n: 1 });
            }
        }
    }
}
