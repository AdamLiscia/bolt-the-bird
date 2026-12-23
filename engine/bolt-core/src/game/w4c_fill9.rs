//! Cards push 4, core lane fill9: "a counter of that kind", chosen among counters you already have.
//!
//! - [`W4cFill9Ext::bribed_stay_home`]: "creatures with bribery counters on them can't attack or block".
//! - [`W4cFill9Effect`]: a counter chosen on one of your permanents, and one of its kind put elsewhere;
//!   an answer for each kind you have; a counter moved off the source.
//!
//! The kind chosen keeps its name. `Object::kind_counters` counts only the kind the card's own text
//! names, so a charge counter put on a card that names storage counters is kept as a named kind
//! (game/w4c_counters2.rs) with a number given out here: [`FOREIGN`] and up, one for each name in
//! [`W4cFill9State::names`]. A battle's defense counters are [`W4C_FILL9_DEFENSE`] here.
//!
//! Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cFill9`. A game without a card using this lane
//! runs as before (`W4cFill9State::on`).

use super::*;
use crate::effect::W3cHKinds;

const OWN: u8 = 9;
const LOYALTY: u8 = 13;
/// A defense counter (CR 310.4): on a battle it's `Object::defense`, elsewhere a named kind.
pub const W4C_FILL9_DEFENSE: u8 = 100;
/// The first number for a kind that another card's text names. (Up to 255: more than the pool's cards
/// name.)
const FOREIGN: u8 = 120;

/// A card's static text in this lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cFill9Ext {
    /// Turns the lane's hooks on; every card using the lane sets it, and `w4c_counters2.on`.
    pub on: bool,
    /// "Creatures with bribery counters on them can't attack or block."
    pub bribed_stay_home: bool,
    /// "Enters with a [kind] counter, ... and a [kind] counter on it": one of each.
    pub enters_with_each: &'static [W3cHKinds],
}

/// This lane's effects (`Effect::LaneW4cFill9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill9Effect {
    /// "Choose a counter on a permanent you control. Put a counter of that kind on [slot] if it doesn't
    /// have a counter of that kind on it."
    CopyOnto { slot: u8 },
    /// "For each kind of counter on permanents you control, you may put your choice of a +1/+1 counter
    /// or a counter of that kind on this."
    PlusOrThatKindForEach,
    /// "If you cast this spell during your main phase, put a [kind] counter on a creature you control."
    AddendumPutOnYourCreature(W3cHKinds),
    /// "Choose a kind of counter on a creature you control. Put a counter of that kind on each other
    /// creature you control."
    SpreadToOthers,
    /// "You may move a counter from this onto" the slot.
    MayMoveOneOnto { slot: u8 },
}

/// What `LpPbWhy::W4cFill9` asks, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill9Ask {
    /// `Pick` the permanent whose counter is chosen.
    CounterOn,
    /// `Mode(kind)`: the kind of the counter chosen on `source`.
    KindOf,
    /// `Mode(0)`: put a +1/+1 counter for the kind asked about, which `source` has; `Mode(kind)`: put
    /// one of that kind; `No`: put none.
    PlusOrThatKind,
    /// `Mode(kind)`: move a counter of that kind from `source`; `No`: move none.
    MoveCounter,
}

/// Where a counter of the kind chosen goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFill9To {
    /// On this permanent, if it has none of that kind.
    IfNone(ObjId),
    /// On each creature the player controls but the one it was chosen on.
    Others,
}

/// A kind of counter: its number (`Game::w3ch_counters`) and, where the number doesn't say it, its name.
pub type W4cFill9Kind = (u8, String);

/// A question of this lane in progress.
#[derive(Clone, Debug)]
pub enum W4cFill9Pick {
    On {
        player: PlayerId,
        src: ObjId,
        from: Vec<ObjId>,
        to: W4cFill9To,
    },
    Kind {
        player: PlayerId,
        at: ObjId,
        to: W4cFill9To,
    },
    /// The first of `left` (a permanent with that kind, and the kind) is asked about now.
    ForEach {
        player: PlayerId,
        on: ObjId,
        left: Vec<(ObjId, W4cFill9Kind)>,
        plus: i32,
        kinds: Vec<W4cFill9Kind>,
    },
    Move {
        player: PlayerId,
        from: ObjId,
        to: ObjId,
    },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFill9State {
    /// A card using this lane was added to the game.
    pub on: bool,
    pub pick: Option<W4cFill9Pick>,
    /// The kinds numbered from [`FOREIGN`], by name.
    pub names: Vec<String>,
}

/// Whether two kinds are the same: by name where a card's text names them.
fn same(a: &W4cFill9Kind, b: &W4cFill9Kind) -> bool {
    let by_name = |k: u8| k == OWN || k >= FOREIGN;
    if by_name(a.0) && by_name(b.0) {
        a.1 == b.1
    } else {
        a.0 == b.0
    }
}

/// The `Mode` each of these kinds is offered as: its number, or `OWN` ("a kind a card's text names") for
/// one that another card's text names. Numbers of their own for those, and for defense counters, wait for
/// Adam: the nets have never seen them (handoff/push4/waiting_adam_counter_kinds.txt).
fn numbers(kinds: &[u8]) -> Vec<u8> {
    kinds.iter().map(|&k| if k < 100 { k } else { OWN }).collect()
}

/// The `Mode`s offered in any question about these kinds of counters, each once. Known limit: where a
/// permanent has counters of two kinds that cards name, only the first of them can be chosen.
pub(super) fn offered_numbers(kinds: &[u8]) -> Vec<u8> {
    let mut v: Vec<u8> = Vec::new();
    for n in numbers(kinds) {
        if !v.contains(&n) {
            v.push(n);
        }
    }
    v
}

/// The kind that `Mode(m)` means among these.
pub(super) fn number_meant(kinds: &[u8], m: u8) -> Option<u8> {
    let i = numbers(kinds).into_iter().position(|n| n == m)?;
    kinds.get(i).copied()
}

/// `numbers` of `kinds`.
fn offered(kinds: &[W4cFill9Kind]) -> Vec<u8> {
    numbers(&kinds.iter().map(|k| k.0).collect::<Vec<u8>>())
}

/// The kind that `Mode(m)` means among `kinds`.
fn meant(kinds: &[W4cFill9Kind], m: u8) -> Option<&W4cFill9Kind> {
    let i = offered(kinds).into_iter().position(|n| n == m)?;
    kinds.get(i)
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses it (`Game::note_def_gates`).
    pub(super) fn w4c_fill9_note(&mut self, def: usize) {
        let d = &self.defs[def];
        let mut faces = std::iter::once(d).chain(d.back.as_deref());
        self.w4cf9.on |= faces.any(|f| f.lp_pb.w4c_fill9.on);
    }

    /// `id` has a bribery counter and some permanent says such creatures can't attack or block.
    pub(super) fn w4c_fill9_bribed(&self, id: ObjId) -> bool {
        self.w4cf9.on
            && self.w4c_counters2_named(id, w4c_counters2::W4C_COUNTERS2_BRIBERY) > 0
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_pb.w4c_fill9.bribed_stay_home && !self.lost_abilities(x))
    }

    /// The counters `id` enters under `p` with (CR 614.1c), from its own text; the +1/+1 ones are
    /// returned.
    pub(super) fn w4c_fill9_enters(&mut self, id: ObjId, p: PlayerId) -> i32 {
        let mut plus = 0;
        for k in self.def_of(id).lp_pb.w4c_fill9.enters_with_each {
            match k.code() {
                Some(0) => plus += 1,
                Some(k) => self.w3ch_put(p, id, k, 1),
                None => {}
            }
        }
        plus
    }

    // ---- kinds by name ----

    /// The name of what `kind_counters` counts on `x`, "" if it isn't known or there are none and `x`'s
    /// text names no kind.
    fn w4c_fill9_own_name(&self, x: ObjId) -> String {
        if self.obj(x).kind_counters == 0 {
            return self.def_of(x).lp_pb.w4c_counters2.own_kind.clone();
        }
        self.w4c_counters2_label(x)
    }

    /// Every kind of counter on `x`.
    fn w4c_fill9_kinds(&self, x: ObjId) -> Vec<W4cFill9Kind> {
        self.w4c_fill9_counted(x).into_iter().map(|e| e.0).collect()
    }

    /// Every kind of counter on `x`, with how many.
    pub(super) fn w4c_fill9_counted(&self, x: ObjId) -> Vec<(W4cFill9Kind, i32)> {
        let mut v: Vec<(W4cFill9Kind, i32)> = self
            .w3ch_counters(x)
            .into_iter()
            .map(|(k, n)| {
                let name = match k {
                    OWN => self.w4c_fill9_own_name(x),
                    k if k >= FOREIGN => {
                        let name = self.w4cf9.names.get((k - FOREIGN) as usize);
                        name.cloned().unwrap_or_default()
                    }
                    _ => String::new(),
                };
                ((k, name), n)
            })
            .collect();
        // `Game::counter_kinds_on` lists loyalty only on planeswalkers. A battle's defense counters aren't
        // listed: a number for them waits for Adam (handoff/push4/waiting_adam_counter_kinds.txt).
        let o = self.obj(x);
        if o.loyalty > 0 && !v.iter().any(|e| e.0 .0 == LOYALTY) {
            v.push(((LOYALTY, String::new()), o.loyalty));
        }
        v
    }

    /// Takes up to `n` counters of kind `k` off `x`, those `Game::w3ch_counters` doesn't list too; how
    /// many came off.
    pub(super) fn w4c_fill9_take(&mut self, x: ObjId, k: u8, n: i32) -> i32 {
        let took = self.w3ch_remove(x, k, n);
        if took > 0 {
            return took;
        }
        let o = self.obj_mut(x);
        let field = match k {
            LOYALTY => &mut o.loyalty,
            W4C_FILL9_DEFENSE => &mut o.defense,
            _ => return 0,
        };
        let took = n.min(*field).max(0);
        *field -= took;
        took
    }

    /// `p` puts a counter of the kind on `x`.
    fn w4c_fill9_put(&mut self, p: PlayerId, x: ObjId, kind: &W4cFill9Kind) {
        self.w4c_fill9_put_n(p, x, kind, 1);
    }

    /// `p` puts `n` counters of the kind on `x`, at once.
    pub(super) fn w4c_fill9_put_n(&mut self, p: PlayerId, x: ObjId, kind: &W4cFill9Kind, n: i32) {
        let (k, name) = kind;
        if *k == OWN || *k >= FOREIGN {
            let own = self.w4c_fill9_own_name(x);
            if own.is_empty() || name.is_empty() || own == *name {
                if own.is_empty() && !name.is_empty() {
                    self.w4c_counters2_give_name(x, name);
                }
                return self.w3ch_put(p, x, OWN, n);
            }
            let known = self.w4cf9.names.iter().position(|n| n == name);
            let i = known.unwrap_or_else(|| {
                self.w4cf9.names.push(name.clone());
                self.w4cf9.names.len() - 1
            });
            return self.w3ch_put(p, x, FOREIGN + i.min(usize::from(u8::MAX - FOREIGN)) as u8, n);
        }
        if *k == W4C_FILL9_DEFENSE && self.obj(x).defense > 0 {
            if self.obj(x).zone == Zone::Battlefield && !self.cant_have_counters(x) {
                let n = self.w4c_doublers_effect_puts(p, x, n);
                self.obj_mut(x).defense += n;
                self.counters_placed(p, n);
                if n > 0 {
                    self.counter_put_on(x);
                }
            }
            return;
        }
        self.w3ch_put(p, x, *k, n);
    }

    // ---- effects ----

    pub(super) fn w4c_fill9_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFill9Effect) {
        let (p, src) = (item.controller, item.source);
        let o = self.obj(src);
        let here = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
        match e {
            W4cFill9Effect::CopyOnto { slot } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let from: Vec<ObjId> = self.permanents(p).collect();
                    self.w4c_fill9_choose(p, src, from, W4cFill9To::IfNone(x));
                }
            }
            W4cFill9Effect::PlusOrThatKindForEach => {
                if !here {
                    return; // nothing to put them on
                }
                let mut left: Vec<(ObjId, W4cFill9Kind)> = Vec::new();
                for x in self.permanents(p) {
                    for k in self.w4c_fill9_kinds(x) {
                        if !left.iter().any(|e| same(&e.1, &k)) {
                            left.push((x, k));
                        }
                    }
                }
                self.w4cf9.pick = Some(W4cFill9Pick::ForEach {
                    player: p,
                    on: src,
                    left,
                    plus: 0,
                    kinds: Vec::new(),
                });
                self.w4c_fill9_next_kind();
            }
            W4cFill9Effect::AddendumPutOnYourCreature(kind) => {
                // A spell cast in your main phase resolves in it. A copy wasn't cast (CR 707.10).
                let main = matches!(self.step, Step::Main1 | Step::Main2);
                if item.kind == StackKind::Spell && self.active == p && main {
                    let put = w4c_counters2::W4cCounters2Effect::PutOnYourCreature(kind);
                    self.w4c_counters2_effect(item, legal, put);
                }
            }
            W4cFill9Effect::SpreadToOthers => {
                let from: Vec<ObjId> = self.creatures(p).collect();
                self.w4c_fill9_choose(p, src, from, W4cFill9To::Others);
            }
            W4cFill9Effect::MayMoveOneOnto { slot } => {
                let to = Game::slot_object(item, legal, slot);
                if let Some(to) = to.filter(|&to| here && to != src) {
                    if !self.w4c_fill9_movable(src, to).is_empty() {
                        let pick = W4cFill9Pick::Move {
                            player: p,
                            from: src,
                            to,
                        };
                        self.w4c_fill9_ask(p, src, W4cFill9Ask::MoveCounter, pick);
                    }
                }
            }
        }
    }

    /// The kinds of counters on `from` that can be put on `to` (CR 122.5: the others can't be moved).
    fn w4c_fill9_movable(&self, from: ObjId, to: ObjId) -> Vec<W4cFill9Kind> {
        // Either may be gone: its owner left the game while this was asked (CR 800.4a).
        let here = |x: ObjId| self.obj(x).zone == Zone::Battlefield;
        if !here(from) || !here(to) || self.cant_have_counters(to) {
            return Vec::new();
        }
        let mut v = self.w4c_fill9_kinds(from);
        v.retain(|k| k.0 != 1 || !self.cant_pay_minus_counters_on(to));
        v
    }

    /// `p` chooses a counter on one of `from`, and one of its kind goes `to` there. Asks nothing where
    /// there's nothing to choose.
    fn w4c_fill9_choose(&mut self, p: PlayerId, src: ObjId, mut from: Vec<ObjId>, to: W4cFill9To) {
        from.retain(|&x| !self.w4c_fill9_kinds(x).is_empty());
        let Some(&at) = from.first() else {
            return;
        };
        let all: Vec<W4cFill9Kind> = from.iter().flat_map(|&x| self.w4c_fill9_kinds(x)).collect();
        // Which permanent it's on matters only for "each other creature".
        let one_kind = to != W4cFill9To::Others && all.iter().all(|k| same(k, &all[0]));
        if from.len() == 1 || one_kind {
            return self.w4c_fill9_chosen_on(p, at, to);
        }
        let pick = W4cFill9Pick::On {
            player: p,
            src,
            from,
            to,
        };
        self.w4c_fill9_ask(p, src, W4cFill9Ask::CounterOn, pick);
    }

    /// The counter chosen is one on `at`: which kind, if it has several.
    fn w4c_fill9_chosen_on(&mut self, p: PlayerId, at: ObjId, to: W4cFill9To) {
        match &self.w4c_fill9_kinds(at)[..] {
            [] => {}
            [k] => self.w4c_fill9_spread(p, at, &k.clone(), to),
            _ => {
                let pick = W4cFill9Pick::Kind { player: p, at, to };
                self.w4c_fill9_ask(p, at, W4cFill9Ask::KindOf, pick);
            }
        }
    }

    /// Puts a counter of the kind chosen on `at` where it goes.
    fn w4c_fill9_spread(&mut self, p: PlayerId, at: ObjId, kind: &W4cFill9Kind, to: W4cFill9To) {
        match to {
            W4cFill9To::IfNone(x) => {
                if !self.w4c_fill9_kinds(x).iter().any(|k| same(k, kind)) {
                    self.w4c_fill9_put(p, x, kind);
                }
            }
            W4cFill9To::Others => {
                let others: Vec<ObjId> = self.creatures(p).filter(|&x| x != at).collect();
                for x in others {
                    self.w4c_fill9_put(p, x, kind);
                }
            }
        }
    }

    // ---- the questions ----

    fn w4c_fill9_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cFill9Ask, pick: W4cFill9Pick) {
        self.w4cf9.pick = Some(pick);
        let d = Decision::LpPbAsk {
            source,
            player,
            why: LpPbWhy::W4cFill9(ask),
        };
        self.ask(player, d);
    }

    /// Asks about the next kind, or puts every counter chosen, all at once.
    fn w4c_fill9_next_kind(&mut self) {
        let Some(pick) = self.w4cf9.pick.take() else {
            return;
        };
        if let W4cFill9Pick::ForEach {
            player,
            on,
            ref left,
            plus,
            ref kinds,
        } = pick
        {
            if let Some(&(x, _)) = left.first() {
                return self.w4c_fill9_ask(player, x, W4cFill9Ask::PlusOrThatKind, pick);
            }
            let before = self.triggered.len();
            self.w3ch_put(player, on, 0, plus);
            for k in kinds {
                self.w4c_fill9_put(player, on, k);
            }
            self.w4c_kwcounters2_one_event(before); // game/w4c_kwcounters2.rs
        }
    }

    /// The kinds on the permanent chosen, none if its owner left the game since (CR 800.4a).
    fn w4c_fill9_kinds_here(&self, at: ObjId) -> Vec<W4cFill9Kind> {
        if self.obj(at).zone == Zone::Battlefield {
            self.w4c_fill9_kinds(at)
        } else {
            Vec::new()
        }
    }

    /// `LpPbWhy::W4cFill9`'s answers. `No` alone: there's nothing left to choose.
    pub(super) fn w4c_fill9_legal(&self) -> Vec<Action> {
        let modes = |kinds: Vec<W4cFill9Kind>| offered(&kinds).into_iter().map(Action::Mode);
        let v: Vec<Action> = match self.w4cf9.pick.as_ref() {
            Some(W4cFill9Pick::On { from, .. }) => {
                let here = from.iter().filter(|&&x| self.obj(x).zone == Zone::Battlefield);
                here.map(|&x| Action::Pick(x)).collect()
            }
            Some(W4cFill9Pick::Kind { at, .. }) => modes(self.w4c_fill9_kinds_here(*at)).collect(),
            Some(W4cFill9Pick::ForEach { left, .. }) => {
                let mut v = vec![Action::Mode(0)];
                if let Some((x, kind)) = left.first().filter(|e| e.1 .0 != 0) {
                    // Its number among all the kinds on that permanent, so that two there differ.
                    let on = self.w4c_fill9_kinds_here(*x);
                    let at = on.iter().position(|k| k == kind);
                    let n = at.map_or_else(|| offered(std::slice::from_ref(kind))[0], |i| offered(&on)[i]);
                    v.push(Action::Mode(n));
                }
                v.push(Action::No);
                v
            }
            Some(W4cFill9Pick::Move { from, to, .. }) => {
                let kinds = modes(self.w4c_fill9_movable(*from, *to));
                kinds.chain([Action::No]).collect()
            }
            None => Vec::new(),
        };
        if v.is_empty() {
            return vec![Action::No];
        }
        v
    }

    pub(super) fn w4c_fill9_decide(&mut self, a: Action) {
        match (self.w4cf9.pick.take(), a) {
            (Some(W4cFill9Pick::On { player, to, .. }), Action::Pick(x)) => {
                self.w4c_fill9_chosen_on(player, x, to);
            }
            (Some(W4cFill9Pick::Kind { player, at, to }), Action::Mode(m)) => {
                let kinds = self.w4c_fill9_kinds_here(at);
                if let Some(k) = meant(&kinds, m) {
                    self.w4c_fill9_spread(player, at, k, to);
                }
            }
            (
                Some(W4cFill9Pick::ForEach {
                    player,
                    on,
                    mut left,
                    mut plus,
                    mut kinds,
                }),
                a,
            ) => {
                if !left.is_empty() {
                    let (_, kind) = left.remove(0);
                    match a {
                        Action::Mode(0) => plus += 1,
                        Action::Mode(_) => kinds.push(kind),
                        _ => {}
                    }
                }
                self.w4cf9.pick = Some(W4cFill9Pick::ForEach {
                    player,
                    on,
                    left,
                    plus,
                    kinds,
                });
                self.w4c_fill9_next_kind();
            }
            (Some(W4cFill9Pick::Move { player, from, to }), Action::Mode(m)) => {
                let kinds = self.w4c_fill9_movable(from, to);
                if let Some(k) = meant(&kinds, m) {
                    // Moved: removed from one and put on the other (CR 122.5).
                    self.w4c_fill9_take(from, k.0, 1);
                    self.w4c_fill9_put(player, to, k);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No question offers a number the nets haven't seen, and each answer still means one kind.
    #[test]
    fn kinds_other_cards_name_are_offered_as_an_own_kind() {
        assert_eq!(offered_numbers(&[0, 12, 40]), [0, 12, 40]);
        assert_eq!(offered_numbers(&[0, FOREIGN, FOREIGN + 1]), [0, OWN]);
        assert_eq!(number_meant(&[0, FOREIGN, FOREIGN + 1], OWN), Some(FOREIGN));
        assert_eq!(offered_numbers(&[OWN, FOREIGN]), [OWN]);
        assert_eq!(number_meant(&[OWN, FOREIGN], OWN), Some(OWN));
        assert_eq!(number_meant(&[OWN, FOREIGN], 0), None);
    }
}
