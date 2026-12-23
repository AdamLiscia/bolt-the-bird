//! Cards push 4, core piece "reduce": what the last cost reductions of the precons need beside lane
//! D's (game/w3c_d.rs, where their amounts and conditions are).
//! - Professor Hojo: "the first activated ability you activate during your turn that targets a
//!   creature you control" ([`Game::w4c_reduce_first`]) and "whenever one or more creatures you
//!   control become the target of an activated ability" ([`When::W4cReduceTargeted`]).
//! - Arm-Mounted Anchor: "discard two cards unless you discard a Pirate card"
//!   ([`W4cReduceEffect::DiscardTwoUnless`]).
//!
//! With none of these cards in the game nothing here runs.

use super::*;

/// This piece's effects ([`Effect::LaneW4cReduce`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cReduceEffect {
    /// "Discard two cards unless you discard a [subtype] card."
    DiscardTwoUnless(&'static str),
}

/// What `LpPbWhy::W4cReducePick` asks, each answered with `Discard(card)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cReduceAsk {
    /// The first card to discard.
    DiscardFirst,
    /// The second: the first isn't of the subtype.
    DiscardSecond,
    /// The first is of the subtype, which is enough: `No` discards only that one.
    MayDiscardSecond,
}

/// A discard being chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct W4cReduceDiscard {
    player: PlayerId,
    unless: &'static str,
    first: Option<ObjId>,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cReduceState {
    /// A card with [`When::W4cReduceTargeted`] is in the game (never cleared).
    pub on: bool,
    /// The last turn of theirs in which each player activated an ability that targets a creature they
    /// control.
    targeted_own: Seats<u32>,
    /// The ability being paid for is one of those.
    paying: Option<PlayerId>,
    /// The permanents whose [`When::W4cReduceTargeted`] triggered, with their zcc and that turn.
    triggered: Vec<(ObjId, u32, u32)>,
    discard: Option<W4cReduceDiscard>,
}

impl Game {
    /// Whether one of these is a creature `p` controls.
    pub(super) fn w4c_reduce_own_creature(&self, p: PlayerId, targets: &[Chosen]) -> bool {
        targets.iter().any(|t| match *t {
            Chosen::Object(x, z) => {
                let o = self.obj(x);
                o.zone == Zone::Battlefield && o.zcc == z && o.controller == p && self.types_of(x).creature
            }
            Chosen::Player(_) => false,
        })
    }

    /// "The first activated ability you activate during your turn that targets a creature you
    /// control": whether `p` hasn't activated one yet this turn, with or without the source there.
    pub(super) fn w4c_reduce_first(&self, p: PlayerId) -> bool {
        p == self.active && self.w4c_reduce.targeted_own[p] != self.turn
    }

    /// An activated ability's targets are chosen; its cost comes next (CR 602.2b).
    pub(super) fn w4c_reduce_paying(&mut self, item: &StackItem) {
        let p = item.controller;
        let own = p == self.active && self.w4c_reduce_own_creature(p, &item.targets);
        self.w4c_reduce.paying = own.then_some(p);
        // They're its targets already, before a cost can take one of them away (CR 601.2c).
        self.w4c_reduce_targeted(item);
    }

    /// That cost is paid.
    pub(super) fn w4c_reduce_paid(&mut self) {
        if let Some(p) = self.w4c_reduce.paying.take() {
            self.w4c_reduce.targeted_own[p] = self.turn;
        }
    }

    /// `item` got its targets: activated, copied or changed.
    pub(super) fn w4c_reduce_targeted(&mut self, item: &StackItem) {
        if !self.w4c_reduce.on || !matches!(item.kind, StackKind::Activated(_) | StackKind::Loyalty(_)) {
            return;
        }
        let turn = self.turn;
        self.w4c_reduce.triggered.retain(|t| t.2 == turn);
        let watchers: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                self.def_of(x)
                    .triggers
                    .iter()
                    .any(|t| t.when == When::W4cReduceTargeted)
            })
            .collect();
        for x in watchers {
            let (p, z) = (self.obj(x).controller, self.obj(x).zcc);
            // "This ability triggers only once each turn."
            if self.lost_abilities(x)
                || self.w4c_reduce.triggered.contains(&(x, z, turn))
                || !self.w4c_reduce_own_creature(p, &item.targets)
            {
                continue;
            }
            self.w4c_reduce.triggered.push((x, z, turn));
            self.fire_source(x, When::W4cReduceTargeted);
        }
    }

    pub(super) fn w4c_reduce_effect(&mut self, item: &StackItem, e: W4cReduceEffect) {
        let W4cReduceEffect::DiscardTwoUnless(unless) = e;
        let player = item.controller;
        if self.players[player].hand.is_empty() {
            return;
        }
        self.w4c_reduce.discard = Some(W4cReduceDiscard {
            player,
            unless,
            first: None,
        });
        self.w4c_reduce_ask(item.source, player, W4cReduceAsk::DiscardFirst);
    }

    fn w4c_reduce_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cReduceAsk) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cReducePick(ask),
            },
        );
    }

    /// `LpPbWhy::W4cReducePick`'s answers.
    pub(super) fn w4c_reduce_legal(&self, ask: W4cReduceAsk) -> Vec<Action> {
        let Some(k) = self.w4c_reduce.discard else {
            return vec![Action::No];
        };
        let hand = self.players[k.player].hand.iter().copied();
        let mut v: Vec<Action> = hand
            .filter(|&c| k.first != Some(c))
            .map(Action::Discard)
            .collect();
        if ask == W4cReduceAsk::MayDiscardSecond {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4c_reduce_decide(&mut self, source: ObjId, a: Action) {
        let Some(mut k) = self.w4c_reduce.discard.take() else {
            return;
        };
        let second = match (a, k.first) {
            (Action::Discard(c), None) => {
                if self.players[k.player].hand.len() > 1 {
                    let enough = self.has_subtype(c, k.unless);
                    k.first = Some(c);
                    self.w4c_reduce.discard = Some(k);
                    let ask = if enough {
                        W4cReduceAsk::MayDiscardSecond
                    } else {
                        W4cReduceAsk::DiscardSecond
                    };
                    return self.w4c_reduce_ask(source, k.player, ask);
                }
                Some(c) // the only card
            }
            (Action::Discard(c), Some(_)) => Some(c),
            _ => None,
        };
        // Both chosen, then discarded together.
        for c in k.first.into_iter().chain(second) {
            self.move_to(c, Zone::Graveyard);
        }
    }
}
