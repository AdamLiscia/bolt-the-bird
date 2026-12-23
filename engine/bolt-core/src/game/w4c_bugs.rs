//! Push 4, lane bugs: helpers for rules fixes.
use super::*;

impl Game {
    /// CR 510.4: the attacking and blocking creatures with first strike or double strike now, as
    /// the combat damage step begins. Any at all means a first-strike damage step comes first.
    /// A blocker stays a blocking creature when what it blocked is gone (CR 509.1g).
    pub(super) fn w4bugs_first_strikers(&self) -> Vec<ObjId> {
        let Some(combat) = &self.combat else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let blockers = combat
            .blocks
            .iter()
            .map(|&(b, _)| b)
            .filter(|&b| combat.is_blocking(b));
        for x in combat.attackers.iter().copied().chain(blockers) {
            let k = self.keywords(x);
            if (k.has(Keywords::FIRST_STRIKE) || k.has(Keywords::DOUBLE_STRIKE))
                && self.obj(x).zone == Zone::Battlefield
                && self.types_of(x).creature
                && !found.contains(&x)
            {
                found.push(x);
            }
        }
        found
    }

    /// Whether the modal card `c` in a graveyard would be cast with flashback (or what works like
    /// it: harmonize, The Great Work), `Action::CastModal` naming the mode as from hand. Not when
    /// another permission lets `p` cast it from there: that one is what the action means.
    pub(super) fn w4bugs_modal_flashback(&self, p: PlayerId, c: ObjId) -> bool {
        let (d, o) = (self.def_of(c), self.obj(c));
        o.zone == Zone::Graveyard
            && !d.modes.is_empty()
            && (d.flashback.is_some()
                || o.flashback_eot
                || o.harmonize_eot
                || self.casts_from_any_graveyard(p, c))
            && !self.graveyard_cast_permitted(p, c, self.spells_cast[p] == 0)
    }

    /// Notes what attacker `a` is attacking now (`Combat::seen_attacking`).
    pub(super) fn w4bugs_note_attacking(&mut self, a: ObjId) {
        let what = match self.lppa_attacked_by(a) {
            Some(Target::Player(q)) => Chosen::Player(q),
            Some(Target::Object(w)) => Chosen::Object(w, self.obj(w).zcc),
            None => return,
        };
        if let Some(c) = self.combat.as_mut() {
            c.seen_attacking.retain(|e| e.0 != a);
            c.seen_attacking.push((a, what));
        }
    }

    /// What `a`, no longer attacking, was attacking (CR 608.2h). `None` for a planeswalker that has
    /// left the battlefield too, or come back as a new object (CR 400.7).
    pub(super) fn w4bugs_was_attacking(&self, a: ObjId) -> Option<Target> {
        let seen = &self.combat.as_ref()?.seen_attacking;
        match seen.iter().find(|e| e.0 == a)?.1 {
            Chosen::Player(q) => (!self.has_left(q)).then_some(Target::Player(q)),
            Chosen::Object(w, zcc) => {
                (self.obj(w).zcc == zcc && self.obj(w).zone == Zone::Battlefield).then_some(Target::Object(w))
            }
        }
    }

    /// "All graveyards": every player still in the game (CR 800.4a), in turn order from the active
    /// player, who chooses first what an Aura enters attached to (CR 101.4, 303.4f). Two players:
    /// seat 0, then seat 1, as before.
    pub(super) fn w4bugs_every_player(&self) -> Vec<PlayerId> {
        if self.n_players() == 2 {
            vec![0, 1]
        } else {
            self.apnap().collect()
        }
    }
}
