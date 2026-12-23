//! Cards push 4, core lane bugs10: a permanent that's sacrificed is announced (`Game::sacrificed`),
//! once, as its controller's sacrifice (CR 701.21a), wherever the engine sacrifices one.
//! Tests in bolt-cards/tests/w4_c_bugs10.rs.

use super::w4c_bugs18::W4Bugs18Leave;
use super::*;

/// Lane bugs10's state.
#[derive(Clone, Debug, Default)]
pub struct W4cB10State {
    /// The sacrifices of the one event being announced, all of them, and by whom: set before the first
    /// `Game::sacrificed` of the event and empty again after its last.
    pub together: Vec<(ObjId, PlayerId)>,
    /// Who has to sacrifice the permanents an effect sacrifices later (`Object::sacrifice_at_end`,
    /// `Object::sacrifice_end_combat`): (permanent, its zone-change count, the player told to: the one
    /// who controlled it as the effect was made). `None`: whoever controls it then.
    delayed: Vec<(ObjId, u32, Option<PlayerId>)>,
    /// Those of them sacrificed at the next cleanup step, not the end step (Necromancy): (permanent,
    /// its zone-change count).
    at_cleanup: Vec<(ObjId, u32)>,
    /// Tokens with their own "At the beginning of the end step, sacrifice this token", and their
    /// zone-change counts: that's a trigger, on the stack.
    own_ability: Vec<(ObjId, u32)>,
}

impl Game {
    /// `id`'s controller sacrifices it.
    pub(super) fn w4cb10_sacrifice(&mut self, id: ObjId) {
        self.w4cb10_sacrifice_all(&[id]);
    }

    /// `item`'s "sacrifice this": its controller does, if the source is still the same permanent and
    /// theirs. A player can't sacrifice a permanent they don't control (CR 701.21a).
    pub(super) fn w4cb10_sacrifice_this(&mut self, item: &StackItem) {
        let o = self.obj(item.source);
        if o.controller == item.controller && item.source_zcc.is_none_or(|z| z == o.zcc) {
            self.w4cb10_sacrifice(item.source);
        }
    }

    /// Each of `ids` is sacrificed by its controller, all at once: they all leave the battlefield,
    /// then each one counts. What can't be sacrificed stays; what an opponent's effect can't make a
    /// player sacrifice (Sigarda) is up to the caller, which knows whose effect it is.
    pub(super) fn w4cb10_sacrifice_all(&mut self, ids: &[ObjId]) {
        let who: Vec<(ObjId, PlayerId)> = ids
            .iter()
            .filter(|&&c| !self.unsacrificeable(c))
            .map(|&c| (c, self.obj(c).controller))
            .collect();
        let set = who.iter().map(|e| e.0).collect();
        let gone = self.w4bugs18_leave_together(set, W4Bugs18Leave::To(Zone::Graveyard));
        self.w4cb10_announce(who.into_iter().filter(|e| gone.contains(&e.0)).collect());
    }

    /// Permanents sacrificed in one event, which have all left already: each one counts.
    pub(super) fn w4cb10_announce(&mut self, event: Vec<(ObjId, PlayerId)>) {
        self.w4cb10.together = event.clone();
        for (c, p) in event {
            self.sacrificed(c, p);
        }
        self.w4cb10.together.clear();
    }

    /// Notes who has to sacrifice each permanent an effect just marked, before anyone could take it
    /// (the start of every state-based action check).
    pub(super) fn w4cb10_note_delayed(&mut self) {
        let marked = |g: &Game, c: ObjId| {
            let o = g.obj(c);
            o.zone == Zone::Battlefield && (o.sacrifice_at_end || o.sacrifice_end_combat)
        };
        if !self.w4cb10.delayed.is_empty() {
            let mut kept = std::mem::take(&mut self.w4cb10.delayed);
            kept.retain(|e| marked(self, e.0) && self.obj(e.0).zcc == e.1);
            self.w4cb10.delayed = kept;
        }
        for i in 0..self.battlefield.len() {
            let c = self.battlefield[i];
            if marked(self, c) && !self.w4cb10.delayed.iter().any(|e| e.0 == c) {
                let o = self.obj(c);
                let entry = (c, o.zcc, Some(o.controller));
                self.w4cb10.delayed.push(entry);
            }
        }
    }

    /// `c`, just marked, is sacrificed by whoever controls it then: "its controller sacrifices it"
    /// (Cauldron Dance, Necromancy, the Ring).
    pub(super) fn w4cb10_by_its_controller(&mut self, c: ObjId) {
        let zcc = self.obj(c).zcc;
        self.w4cb10.delayed.retain(|e| e.0 != c);
        self.w4cb10.delayed.push((c, zcc, None));
    }

    /// `c`'s controller sacrifices it at the beginning of the next cleanup step.
    pub(super) fn w4cb10_at_cleanup(&mut self, c: ObjId) {
        self.w4cb10_by_its_controller(c);
        let zcc = self.obj(c).zcc;
        self.w4cb10.at_cleanup.push((c, zcc));
    }

    /// The cleanup step's own delayed sacrifices, once damage and "until end of turn" have worn off
    /// (CR 514.2, 514.3a). `true` if something was sacrificed: the players get priority.
    pub(super) fn w4cb10_cleanup(&mut self) -> bool {
        if self.w4cb10.at_cleanup.is_empty() {
            return false;
        }
        let mut now = Vec::new();
        for (c, zcc) in std::mem::take(&mut self.w4cb10.at_cleanup) {
            if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc {
                self.obj_mut(c).sacrifice_at_end = false;
                if !self.cant_be_sacrificed(c) {
                    now.push(c);
                }
            }
        }
        self.w4cb10_sacrifice_all(&now);
        !now.is_empty()
    }

    /// A token with "At the beginning of the end step, sacrifice this token": its own ability, which
    /// its controller at the time controls. The other cards that share the effect say "Sacrifice it"
    /// themselves.
    pub(super) fn w4cb10_token_ability(&mut self, token: ObjId, src: ObjId) {
        if matches!(
            self.def_of(src).name.as_str(),
            "Electroduplicate" | "Chandra, Flameshaper"
        ) {
            self.w4cb10_by_its_controller(token);
            let zcc = self.obj(token).zcc;
            self.w4cb10.own_ability.push((token, zcc));
        }
    }

    /// The delayed sacrifices happen now: those of `doomed` still controlled by the player told to
    /// sacrifice them. A player can't sacrifice a permanent they don't control (CR 701.21a), so the
    /// others stay, for good, and so do those that can't be sacrificed now: the effect happens once.
    pub(super) fn w4cb10_still_theirs(&mut self, mut doomed: Vec<ObjId>) -> Vec<ObjId> {
        let mut taken: Vec<ObjId> = self
            .w4cb10
            .delayed
            .iter()
            .filter(|e| doomed.contains(&e.0) && e.2.is_some_and(|p| p != self.obj(e.0).controller))
            .map(|e| e.0)
            .collect();
        // (Not those due at cleanup, nor a token's own ability, which says so itself below.)
        taken.extend(doomed.iter().copied().filter(|&c| {
            self.cant_be_sacrificed(c)
                && !self.w4cb10.at_cleanup.iter().any(|e| e.0 == c)
                && !self.w4cb10.own_ability.contains(&(c, self.obj(c).zcc))
        }));
        for &c in &taken {
            let end = self.step == Step::End;
            let o = self.obj_mut(c);
            if end {
                o.sacrifice_at_end = false;
            } else {
                o.sacrifice_end_combat = false;
            }
        }
        doomed.retain(|c| !taken.contains(c) && !self.w4cb10.at_cleanup.iter().any(|e| e.0 == *c));
        // A token's own ability triggers instead, at every end step it's there for.
        let own =
            |g: &Game, c: ObjId| g.step == Step::End && g.w4cb10.own_ability.contains(&(c, g.obj(c).zcc));
        let (triggers, doomed): (Vec<ObjId>, Vec<ObjId>) = doomed.into_iter().partition(|&c| own(self, c));
        for c in triggers {
            let (p, zcc) = (self.obj(c).controller, self.obj(c).zcc);
            self.triggered.push(StackItem {
                kind: StackKind::SacrificeWhenTargeted { zcc },
                ..Game::casting(c, p)
            });
        }
        doomed
    }
}
