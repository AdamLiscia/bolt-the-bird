//! Push 4 core, lane fill7: Ian the Reckless, Shelinda and The Ringhart Crest.
//!
//! Both creatures' abilities use a power that may be last-known information (CR 608.2h). Lane cond keeps it
//! while a card with `W4cCondExt::card` is in the game, taken from lane p1's memory of the battlefield as
//! the event began. The cards here set that.

use super::*;
use crate::effect::Recipient;

/// This lane's effects ([`Effect::LaneW4cFill7`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill7Effect {
    /// "It deals damage equal to its power to you and [the target in slot 0]", the source.
    DealPowerToYouAndTarget,
    /// "Put a +1/+1 counter on that creature if its power is less than [the source]'s power. Otherwise, put
    /// a +1/+1 counter on [the source]", for `When::AnotherCreatureYouControlEnters`.
    CounterOnSmallerElseSource,
}

impl Game {
    /// `id` entered and the triggers since `before` are about it. Not as a target slot: one that has left by
    /// the time the ability resolves is still compared.
    pub(super) fn w4fill7_creature_entered(&mut self, before: usize, id: ObjId) {
        if !self.w4ccond.on {
            return;
        }
        let zcc = self.obj(id).zcc;
        let effect = Effect::LaneW4cFill7(W4cFill7Effect::CounterOnSmallerElseSource);
        for i in before..self.triggered.len() {
            if self.ability_of(&self.triggered[i]).effects.contains(&effect) {
                self.triggered[i].extra = Some(id);
                self.triggered[i].amount = zcc as i32;
            }
        }
    }

    /// Whether mana from the Crest `src` pays for the spell `c`: a creature spell of the type chosen as it
    /// entered, or a legendary one.
    pub(super) fn w4fill7_crest_pays(&self, src: ObjId, c: ObjId) -> bool {
        let t = self.types_of(c);
        let chosen = self.obj(src).chosen_type.as_deref();
        t.creature && (t.legendary || chosen.is_some_and(|k| self.has_subtype(c, k)))
    }

    /// Whether `p` can pay `cost` for the card `c` in hand cast as its back face. What mana may be spent on
    /// it is asked with that face up, as it is once it's cast (CR 712.11b): "only to cast a creature spell"
    /// doesn't pay for the artifact on a creature's back.
    pub(super) fn w4fill7_can_pay_for_back(&self, p: PlayerId, c: ObjId, cost: &ManaCost) -> bool {
        let mut g = self.clone();
        g.obj_mut(c).transformed = true;
        g.can_pay_for(p, cost, None, PayFor::Spell(c))
    }

    pub(super) fn w4fill7_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFill7Effect) {
        let src = item.source;
        let power = self.w4c_cond_power_or_last(src, item.source_zcc);
        match e {
            W4cFill7Effect::DealPowerToYouAndTarget => {
                let amount = power.unwrap_or(0);
                if amount <= 0 {
                    return;
                }
                for to in [Recipient::You, Recipient::Target(0)] {
                    let hit = Effect::Damage {
                        amount,
                        kicked: None,
                        to,
                    };
                    self.run_effect(item, legal, hit);
                }
            }
            W4cFill7Effect::CounterOnSmallerElseSource => {
                let (Some(c), zcc) = (item.extra, item.amount as u32) else {
                    return;
                };
                let its = self.w4c_cond_power_or_last(c, Some(zcc));
                let smaller = its.zip(power).is_some_and(|(its, hers)| its < hers);
                let (on, z) = if smaller {
                    (c, Some(zcc))
                } else {
                    (src, item.source_zcc)
                };
                let o = self.obj(on);
                if o.zone == Zone::Battlefield && z.is_none_or(|z| z == o.zcc) {
                    self.add_counters(on, 1);
                }
            }
        }
    }
}
