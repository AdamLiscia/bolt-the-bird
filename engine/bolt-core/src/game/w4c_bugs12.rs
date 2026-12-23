//! Push 4, lane bugs12: rules fixes. State and helpers; the hooks are one-liners where each fault was.
use super::*;

/// Lane bugs12's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs12State {
    /// A creature is being tapped because it's declared as an attacker (CR 508.1f).
    pub(super) attack_tap: bool,
    /// Queued draws that Alhammarret's Archive already made of one (CR 614.5): whose.
    archived: Vec<PlayerId>,
    /// The draw being made now is one of those, this player's.
    archived_now: Option<PlayerId>,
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
