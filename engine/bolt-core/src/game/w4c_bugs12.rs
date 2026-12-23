//! Push 4, lane bugs12: rules fixes. State and helpers; the hooks are one-liners where each fault was.
use super::*;
use crate::effect::Controller;

/// Token copies one player is creating at once, for "those tokens plus ..." (Chatterfang).
#[derive(Clone, Debug)]
struct CopiesMade {
    p: PlayerId,
    /// What applies, as the first of them was created: for each token, for all of them, for all of
    /// them if one is this token (Xorn), and for all of them if one is an artifact.
    each: Vec<usize>,
    once: Vec<usize>,
    once_if_made: Vec<usize>,
    once_if_artifact: Vec<usize>,
    /// The tokens: their definitions, and whether they're creatures and artifacts.
    made: Vec<(usize, bool, bool)>,
}

/// Lane bugs12's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs12State {
    /// A creature is being tapped because it's declared as an attacker (CR 508.1f).
    pub(super) attack_tap: bool,
    /// Queued draws that Alhammarret's Archive already made of one (CR 614.5): whose.
    archived: Vec<PlayerId>,
    /// The draw being made now is one of those, this player's.
    archived_now: Option<PlayerId>,
    /// Token copies whose "those tokens plus ..." extras are still to be created.
    copies: Vec<CopiesMade>,
    /// `Decision::DistributeCounters`: a creature for each counter chosen so far.
    pub(super) placing: Vec<ObjId>,
}

/// Whether the card itself has scavenge (CR 702.97), so its power must be noted as it's exiled.
pub(super) fn has_scavenge(d: &CardDef) -> bool {
    let scavenge = |e: &Effect| matches!(e, Effect::LaneW3cE(w3c_e::W3cEEffect::Scavenge));
    d.activated.iter().any(|a| a.ability.effects.iter().any(scavenge))
}

impl Game {
    /// CR 508.1f: taps `c` as it's declared as an attacker.
    pub(super) fn w4b12_tap_attacker(&mut self, c: ObjId) {
        self.w4b12.attack_tap = true;
        self.become_tapped(c);
        self.w4b12.attack_tap = false;
    }
    /// Whether `p`'s draw, made now, is one of the two an Archive made: it isn't doubled again.
    pub(super) fn w4b12_archived_draw(&mut self, p: PlayerId) -> bool {
        self.w4b12.archived_now.take_if(|q| *q == p).is_some()
    }

    /// An Archive just made two draws of one; those queued past the first `before` wait for a choice
    /// (dredge).
    pub(super) fn w4b12_archive_queued(&mut self, p: PlayerId, before: usize) {
        let queued = self.t9.deferred.len().saturating_sub(before);
        self.w4b12.archived.extend(std::iter::repeat_n(p, queued));
    }

    /// `p`'s next queued draw is about to be made.
    pub(super) fn w4b12_next_queued(&mut self, p: PlayerId) {
        let i = self.w4b12.archived.iter().position(|&q| q == p);
        self.w4b12.archived_now = i.map(|i| self.w4b12.archived.remove(i));
    }

    /// The queued draw is over, however it went.
    pub(super) fn w4b12_queued_done(&mut self) {
        self.w4b12.archived_now = None;
    }
    /// `zone_triggers`' hook: `id`, just put onto the battlefield from `Hand`, is noted if it's a token
    /// copy that was created. (`create_token` sees to other tokens' extras.)
    pub(super) fn w4b12_copy_made(&mut self, id: ObjId) {
        let o = self.obj(id);
        let created = o.copy_token && o.zone == Zone::Battlefield;
        if !created || self.token_replacing || self.lpjn.not_created {
            return;
        }
        let (p, def, types) = (o.controller, o.def, self.types_of(id));
        let i = self.w4b12.copies.iter().position(|c| c.p == p);
        let i = i.unwrap_or_else(|| {
            let sources: Vec<ObjId> = self
                .permanents(p)
                .filter(|&x| x != id && !self.lost_abilities(x))
                .collect();
            let of = |f: fn(&CardDef) -> Option<usize>| {
                sources.iter().filter_map(|&x| f(self.def_of(x))).collect()
            };
            let batch = CopiesMade {
                p,
                each: of(|d| d.tokens_plus_each),
                once: of(|d| d.tokens_plus_one),
                once_if_made: of(|d| d.treasures_plus_one),
                once_if_artifact: of(|d| d.artifact_tokens_plus_one),
                made: Vec::new(),
            };
            self.w4b12.copies.push(batch);
            self.w4b12.copies.len() - 1
        });
        self.w4b12.copies[i]
            .made
            .push((def, types.creature, types.artifact));
    }

    /// `continue_resolving`'s hook, before each effect: the noted copies' extras, unless the next
    /// effect goes on creating copies in the same event (a kicked Rite of Replication).
    pub(super) fn w4b12_copies_before_effect(&mut self) {
        let next = self.resolving.as_ref().and_then(|r| r.remaining.front());
        if !matches!(next, Some(Effect::CopyToken { .. })) {
            self.w4b12_copies_extras();
        }
    }

    /// "Those tokens plus ...": creates the extras of the noted token copies.
    pub(super) fn w4b12_copies_extras(&mut self) {
        for c in std::mem::take(&mut self.w4b12.copies) {
            let p = c.p;
            if self.has_left(p) {
                continue;
            }
            // As many as the tokens, which a doubler already multiplied. One for creature tokens only
            // (Ojer Taq) multiplies a creature that comes with a noncreature.
            for &t in &c.each {
                let creature = self.defs[t].types.creature;
                let more = self.creature_token_tripling(p, creature);
                let n = c.made.iter().map(|m| if m.1 { 1 } else { more }).sum();
                self.w4b12_extra_tokens(p, t, n);
            }
            let same = |t: &&usize| c.made.iter().any(|m| m.0 == **t);
            let artifact = c.made.iter().any(|m| m.2);
            let once = c.once.iter().chain(c.once_if_made.iter().filter(same));
            for &t in once.chain(c.once_if_artifact.iter().filter(|_| artifact)) {
                let creature = self.defs[t].types.creature;
                let n = self.token_doubling(p) * self.creature_token_tripling(p, creature);
                self.w4b12_extra_tokens(p, t, n);
            }
        }
    }

    fn w4b12_extra_tokens(&mut self, p: PlayerId, def: usize, n: i32) {
        self.token_replacing = true;
        for _ in 0..n {
            if self.is_over() {
                break; // a loop cap ended the game
            }
            let id = self.add_card(p, def, Zone::Battlefield);
            self.obj_mut(id).since_turn = self.turn;
            self.zone_triggers(id, Zone::Gone, Zone::Battlefield, p);
        }
        self.token_replacing = false;
    }
    /// CR 303.4c-d: whether the Aura `aura` may enchant `t` as far as "you control" or "an opponent
    /// controls" goes.
    pub(super) fn w4b12_enchants_controller(&self, aura: ObjId, t: ObjId) -> bool {
        let filter = self.def_of(aura).spell.as_ref().and_then(|s| s.targets.first());
        let same = self.obj(aura).controller == self.obj(t).controller;
        match filter.map(|f| f.controller) {
            Some(Controller::You) => same,
            Some(Controller::Opponent) => !same,
            _ => true,
        }
    }
    /// The +1/+1 counters are all distributed: each creature gets its own at once (CR 122.6, 614.1).
    pub(super) fn w4b12_place_counters(&mut self) {
        let mut picks = std::mem::take(&mut self.w4b12.placing);
        while let Some(&c) = picks.first() {
            let before = picks.len();
            picks.retain(|&x| x != c);
            self.add_counters(c, (before - picks.len()) as i32);
        }
    }
    /// The Golden Throne: "If you would lose the game, instead exile The Golden Throne and your life
    /// total becomes 1", for `p` losing outside the state-based check. Returns whether it applied.
    pub(super) fn w4b12_throne_instead(&mut self, p: PlayerId) -> bool {
        let throne = self
            .permanents(p)
            .find(|&x| self.def_of(x).lose_replacement && !self.lost_abilities(x));
        let Some(throne) = throne else { return false };
        self.move_to(throne, Zone::Exile);
        self.players[p].lost = false;
        self.players[p].drew_from_empty = false;
        // A life total that becomes a number is a gain or loss of the difference (CR 119.5).
        let life = self.players[p].life;
        if life > 1 {
            self.lose_life(p, life - 1);
        } else if life < 1 {
            self.gain_life(p, 1 - life);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAStat, W3cAWhat, W3cAWho};
    use super::w3c_e::W3cEEffect;
    use super::*;
    use std::sync::Arc;

    const BEAR: usize = 0;
    const SCAVENGER: usize = 1;

    /// An `n`-seat game of Bears and a creature with scavenge whose power is the number of card types
    /// among cards in graveyards.
    fn game(n: usize) -> Game {
        let mut scavenger = CardDef::creature("Scavenger", "{1}{G}", 0, 1, Keywords::NONE);
        let types = W3cACount::CardTypesInGraveyards(W3cAWho::Everyone);
        scavenger.subsystems.w3c_a.cda = Some((Some(types), None));
        let mut scavenge = Activated {
            from_graveyard: true,
            sorcery: true,
            exile_self: true,
            ..Activated::default()
        };
        scavenge.ability.targets = vec![crate::effect::Filter::CREATURE];
        scavenge.ability.effects = vec![Effect::LaneW3cE(W3cEEffect::Scavenge)];
        scavenger.activated.push(scavenge);
        let bear = CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE);
        let mut g = Game::empty(Arc::new(vec![bear, scavenger]), 1, 0);
        g.n_players = n as u8;
        g
    }

    fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    #[test]
    fn printed_scavenge_uses_the_power_it_last_had_in_the_graveyard() {
        for n in [2, 4] {
            let mut g = game(n);
            let bear = put(&mut g, 0, BEAR);
            let card = g.add_card(0, SCAVENGER, Zone::Graveyard);
            assert_eq!(g.power(card), 1, "itself: a creature card in a graveyard");
            g.snapshot_activated(card, 0);
            g.move_to(card, Zone::Exile); // the cost
            assert_eq!(g.power(card), 0);
            let item = StackItem {
                targets: vec![Chosen::Object(bear, g.obj(bear).zcc)],
                ..Game::casting(card, 0)
            };
            g.w3ce_effect(&item, &[true], W3cEEffect::Scavenge);
            assert_eq!(g.obj(bear).counters, 1);
        }
    }

    #[test]
    fn return_to_hand_at_most_counts_what_it_returned_this_way() {
        for n in [2, 4] {
            let mut g = game(n);
            let src = put(&mut g, 0, BEAR);
            let far = n / 2;
            let small = [put(&mut g, far, BEAR), put(&mut g, far, BEAR)];
            let big = put(&mut g, n - 1, BEAR);
            g.obj_mut(big).counters = 3;
            let item = StackItem {
                kind: StackKind::Trigger(0),
                ..Game::casting(src, 0)
            };
            let bounce =
                W3cADo::ReturnToHandAtMost(W3cAStat::Toughness, W3cAWho::Opponents, W3cAWhat::CREATURE);
            g.w3ca_effect(&item, &[], &W3cAEffect::Run(W3cACount::Fixed(2), bounce));
            assert!(small.iter().all(|&x| g.obj(x).zone == Zone::Hand));
            assert_eq!(g.obj(big).zone, Zone::Battlefield);
            let this_way = W3cACount::ThisWay(W3cAWho::Opponents, W3cAWhat::CREATURE);
            g.w3ca_effect(&item, &[], &W3cAEffect::Keep(this_way));
            assert_eq!(g.w3ca.kept, 2);
        }
    }
} // tests
