//! Push 4 core, lane last3: the ability Frenetic Sliver gives: "If this permanent is on the
//! battlefield, flip a coin. If you win the flip, exile this permanent and return it [...]. If you
//! lose the flip, sacrifice it."
//!
//! The flip is `W3cGEffect::Flip` and the return is `Effect::FlickerSelf`; these are the "if" before
//! it and a sacrifice that is one (its triggers, and only by the permanent's controller).
//!
//! Also Level Up's doubling and draw, and who sacrifices at the next end step (`Object::sacrifice_at_end`):
//! `w4c_last3_doom` notes whose effect it is, `w4c_last3_end_step` does it.

use super::*;

/// Lane last3's effects ([`Effect::LaneW4cLast3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLast3Effect {
    /// "If this permanent is on the battlefield, `then`." One that left and came back is a new
    /// object (CR 400.7), so its old abilities do nothing.
    IfSourceOnBattlefield(&'static [Effect]),
    /// "Sacrifice it": the source. A player can only sacrifice what they control (CR 701.21a).
    SacrificeSource,
    /// "If it has power N or greater, `then`": the source's power now, or its last known power if it
    /// left (CR 608.2h), also when it's back as a new object (CR 400.7).
    IfSourcePowerAtLeast(i32, &'static [Effect]),
    /// The tokens just created have "At the beginning of the end step, sacrifice this token": their
    /// own ability, whoever controls them, and not only at the next end step.
    CreatedSacrificeThemselves,
    /// "Its controller sacrifices it at the beginning of the next end step": whoever that is then.
    DoomedByTheirController,
}

/// A permanent sacrificed at the beginning of the next end step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cLast3Doomed {
    id: ObjId,
    zcc: u32,
    /// Who sacrifices it (`None`: its controller then).
    by: Option<PlayerId>,
    /// The source of the effect, if one was resolving.
    src: Option<ObjId>,
}

/// Lane last3's state.
#[derive(Clone, Debug, Default)]
pub struct W4cLast3State {
    pub doomed: Vec<W4cLast3Doomed>,
}

impl Game {
    pub(super) fn w4c_last3_effect(&mut self, item: &StackItem, e: W4cLast3Effect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cLast3Effect::IfSourcePowerAtLeast(n, then) => {
                let same = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
                let power = if same {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                if power >= n {
                    self.w4c_last3_then(then);
                }
                return;
            }
            W4cLast3Effect::CreatedSacrificeThemselves => {
                let made = self.last_created.clone();
                self.w4c_last3.doomed.retain(|d| !made.contains(&d.id));
                return;
            }
            W4cLast3Effect::DoomedByTheirController => {
                for d in self.w4c_last3.doomed.iter_mut().filter(|d| d.src == Some(src)) {
                    d.by = None;
                }
                return;
            }
            W4cLast3Effect::IfSourceOnBattlefield(_) | W4cLast3Effect::SacrificeSource => {}
        }
        if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
            return;
        }
        match e {
            W4cLast3Effect::IfSourceOnBattlefield(then) => self.w4c_last3_then(then),
            W4cLast3Effect::SacrificeSource => {
                if self.obj(src).controller == p && !self.cant_be_sacrificed(src) {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                }
            }
            _ => {} // done above
        }
    }

    /// These effects next.
    fn w4c_last3_then(&mut self, then: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in then.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// `id`, whose `sacrifice_at_end` was just set, is sacrificed by the player whose effect it is:
    /// they control it now. One that isn't noted here is sacrificed by its controller at any end step.
    pub(super) fn w4c_last3_doom(&mut self, id: ObjId) {
        let o = self.obj(id);
        let doomed = W4cLast3Doomed {
            id,
            zcc: o.zcc,
            by: Some(o.controller),
            src: self.resolving.as_ref().map(|r| r.item.source),
        };
        self.w4c_last3.doomed.push(doomed);
    }

    /// "Sacrifice it at the beginning of the next end step": once, whether or not it can be done, and
    /// only by a player who controls it (CR 603.7b, 701.21a).
    pub(super) fn w4c_last3_end_step(&mut self) {
        let noted = std::mem::take(&mut self.w4c_last3.doomed);
        let mut going = Vec::new();
        for c in self.battlefield.clone() {
            let o = self.obj(c);
            if !o.sacrifice_at_end {
                continue;
            }
            let (zcc, who) = (o.zcc, o.controller);
            let mut by = noted
                .iter()
                .filter(|d| (d.id, d.zcc) == (c, zcc))
                .map(|d| d.by.unwrap_or(who))
                .peekable();
            let once = by.peek().is_some();
            let theirs = !once || by.any(|p| p == who);
            if theirs && !self.cant_be_sacrificed(c) {
                going.push((c, who));
            }
            if once {
                self.obj_mut(c).sacrifice_at_end = false;
            }
        }
        for (c, who) in going {
            self.move_to(c, Zone::Graveyard);
            self.sacrificed(c, who);
        }
    }
}
