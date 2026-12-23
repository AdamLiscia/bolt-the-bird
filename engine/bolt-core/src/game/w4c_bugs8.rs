//! Lane bugs8: cards that return from a graveyard or exile to the battlefield, with the Auras among
//! them attached to what their controllers choose (CR 303.4f) or left where they are if they can't
//! enchant anything (CR 303.4g).
//!
//! For other lanes: [`Game::w4c_bugs8_returns`], while a spell or ability is resolving, just before
//! the code that would move the cards. If it says true, the cards are taken care of: move nothing.
//! It may have asked a question, so do whatever comes after the return in the ability's next effect.
//! If it says false there's no Aura among them, and the caller moves them as it always did.
//!
//! Auras that return at some other time, or in the middle of an effect ("until this leaves the
//! battlefield", "at the beginning of the next end step"), wait in `due` ([`Game::w4c_bugs8_linked`],
//! [`Game::w4c_bugs8_at_end_step`]) and are asked about by [`Game::w4c_bugs8_ask_due`]: before the
//! resolving spell or ability goes on, or before anyone gets priority.
//!
//! The question is `Decision::AuraEntersAttachedTo` (as Glimpse of Tomorrow, Warp World), answered
//! with `Action::Pick` for an object and `Action::ChoosePlayer` for a player. The hosts offered are
//! those there before any of the cards return; then the cards enter together.

use super::*;
use std::collections::VecDeque;

/// How the cards enter.
#[derive(Clone, Copy, Debug, Default)]
pub struct W4cBugs8With {
    pub tapped: bool,
    /// Keyword counters, kept as keywords it has while it's on the battlefield.
    pub keywords: Keywords,
    /// +1/+1 counters.
    pub counters: i32,
}

#[derive(Clone, Copy, Debug)]
enum Host {
    /// A permanent, or the creature card in a graveyard that Animate Dead enchants (with its zcc).
    Object(ObjId, u32),
    Player(PlayerId),
}

/// Cards on their way back: (card, its zcc, who controls it once it enters).
#[derive(Clone, Debug, Default)]
struct Return {
    /// Every card returning, and permanents that can't be enchanted since they returned with them.
    barred: Vec<ObjId>,
    others: Vec<(ObjId, u32, PlayerId)>,
    /// Auras not asked about yet.
    auras: VecDeque<(ObjId, u32, PlayerId)>,
    chosen: Vec<(ObjId, u32, PlayerId, Host)>,
    with: W4cBugs8With,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs8State {
    /// The return waiting on what this Aura enchants.
    asked: Option<((ObjId, u32, PlayerId), Return)>,
    /// Eerie Ultimatum: the Auras chosen so far, and the cards that entered already.
    held: Vec<ObjId>,
    entered: Vec<ObjId>,
    /// Auras that return as soon as they can be asked about, those that return together in one.
    due: Vec<Return>,
    /// Who gets priority once the question is answered, if no resolution goes on.
    then: Option<PlayerId>,
    /// Permanents exiled until the next end step together with others: (card, its zcc, all of them).
    flickered: Vec<(ObjId, u32, Vec<ObjId>)>,
}

impl Game {
    /// `cards` (each with the player who'll control it) return from a graveyard or exile to the
    /// battlefield together. False, with nothing done, if no Aura is among them. True: this does it
    /// all, once each Aura's controller has chosen what it enchants. `barred`: permanents that
    /// returned at the same time as these, which the Auras can't enchant.
    pub(super) fn w4c_bugs8_returns(
        &mut self,
        cards: &[(ObjId, PlayerId)],
        with: W4cBugs8With,
        barred: &[ObjId],
    ) -> bool {
        let aura = cards
            .iter()
            .any(|&(c, _)| self.def_of(c).aura && matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile));
        if aura {
            self.w4c_bugs8_return_all(cards, with, barred);
        }
        aura
    }

    /// The Aura card `aura`, found in a library by `p`'s search, enters under `p`'s control attached to
    /// what `p` chooses, or stays there if it can't enchant anything (lane bugs55).
    pub(super) fn w4c_bugs8_found(&mut self, aura: ObjId, p: PlayerId, tapped: bool) {
        let r = Return {
            barred: vec![aura],
            auras: VecDeque::from([(aura, self.obj(aura).zcc, p)]),
            with: W4cBugs8With {
                tapped,
                ..W4cBugs8With::default()
            },
            ..Return::default()
        };
        self.w4c_bugs8.then = None;
        self.w4c_bugs8_next(r);
    }

    /// [`Game::w4c_bugs8_returns`], whether or not an Aura is among the cards.
    pub(super) fn w4c_bugs8_return_all(
        &mut self,
        cards: &[(ObjId, PlayerId)],
        with: W4cBugs8With,
        barred: &[ObjId],
    ) {
        let r = self.w4c_bugs8_return_of(cards, with, barred);
        self.w4c_bugs8.then = None;
        self.w4c_bugs8_next(r);
    }

    fn w4c_bugs8_return_of(
        &self,
        cards: &[(ObjId, PlayerId)],
        with: W4cBugs8With,
        barred: &[ObjId],
    ) -> Return {
        let mut r = Return {
            barred: barred.to_vec(),
            with,
            ..Return::default()
        };
        for &(c, p) in cards {
            let o = self.obj(c);
            // A token that left the battlefield can't come back (CR 111.8).
            if !matches!(o.zone, Zone::Graveyard | Zone::Exile) || self.is_token(c) {
                continue;
            }
            r.barred.push(c);
            let entry = (c, o.zcc, p);
            if self.def_of(c).aura {
                r.auras.push_back(entry);
            } else {
                r.others.push(entry);
            }
        }
        r
    }

    // ---- Auras that return outside a resolution, or in the middle of an effect ----

    /// `back`, exiled until something left the battlefield, return now (CR 610.3): the Auras among
    /// them wait to be asked about, in turn order (CR 101.4). The caller moves the others.
    pub(super) fn w4c_bugs8_linked(&mut self, back: &[ObjId]) {
        let mut auras: Vec<(ObjId, PlayerId)> = back
            .iter()
            .copied()
            .filter(|&c| self.obj(c).zone == Zone::Exile && self.def_of(c).aura)
            .map(|c| (c, self.obj(c).owner))
            .collect();
        if auras.is_empty() {
            return;
        }
        auras.sort_by_key(|&(_, p)| self.turn_dist(self.active, p));
        let r = self.w4c_bugs8_return_of(&auras, W4cBugs8With::default(), back);
        self.w4c_bugs8.due.push(r);
    }

    /// `c` returns under `p`'s control at the beginning of the end step: whether it's an Aura, which
    /// then waits to be asked about. If not, the caller moves it.
    pub(super) fn w4c_bugs8_at_end_step(&mut self, c: ObjId, p: PlayerId, tapped: bool) -> bool {
        if !self.def_of(c).aura {
            return false;
        }
        let zcc = self.obj(c).zcc;
        let with_it = self.w4c_bugs8.flickered.iter().find(|e| (e.0, e.1) == (c, zcc));
        let barred = with_it.map_or(Vec::new(), |e| e.2.clone());
        let with = W4cBugs8With {
            tapped,
            ..W4cBugs8With::default()
        };
        let r = self.w4c_bugs8_return_of(&[(c, p)], with, &barred);
        self.w4c_bugs8.due.push(r);
        true
    }

    /// `c` was exiled by `item` until the next end step. Whatever `item` exiled with it returns with
    /// it, so it can't enchant that (Temporal Tribulation).
    pub(super) fn w4c_bugs8_flickered(&mut self, item: &StackItem, c: ObjId) {
        if item.targets.len() < 2 || !self.def_of(c).aura {
            return;
        }
        let all: Vec<ObjId> = item
            .targets
            .iter()
            .filter_map(|t| match t {
                Chosen::Object(x, _) => Some(*x),
                _ => None,
            })
            .collect();
        let zcc = self.obj(c).zcc;
        // Those that came back, or went elsewhere, are done with.
        let mut kept = std::mem::take(&mut self.w4c_bugs8.flickered);
        kept.retain(|e| self.obj(e.0).zcc == e.1);
        kept.push((c, zcc, all));
        self.w4c_bugs8.flickered = kept;
    }

    /// Whether an Aura waits to be asked about.
    pub(super) fn w4c_bugs8_waiting(&self) -> bool {
        !self.w4c_bugs8.due.is_empty()
    }

    /// Asks about the Auras that are due (several players: in turn order, CR 101.4); whether a
    /// question is now pending. Those with nothing to enchant stay where they are. `then`: who gets
    /// priority afterwards; `None` while a spell or ability is resolving, which then goes on.
    pub(super) fn w4c_bugs8_ask_due(&mut self, then: Option<PlayerId>) -> bool {
        if self.w4c_bugs8.due.is_empty() && self.w4c_bugs8.asked.is_none() {
            return false;
        }
        if self.decision.is_some() || self.is_over() {
            return false;
        }
        let left = self
            .w4c_bugs8
            .asked
            .as_ref()
            .is_some_and(|k| self.has_left(k.0 .2));
        if let Some((_, r)) = self.w4c_bugs8.asked.take_if(|_| left) {
            // Whoever was asked left the game instead: on with the rest.
            self.w4c_bugs8.then = then;
            self.w4c_bugs8_next(r);
        }
        while self.decision.is_none() && !self.w4c_bugs8.due.is_empty() {
            let due = &self.w4c_bugs8.due;
            let dist = |r: &Return| r.auras.front().map_or(0, |a| self.turn_dist(self.active, a.2));
            let first = (0..due.len()).min_by_key(|&i| dist(&due[i])).unwrap_or(0);
            let r = self.w4c_bugs8.due.remove(first);
            self.w4c_bugs8.then = then;
            self.w4c_bugs8_next(r);
        }
        self.decision.is_some()
    }

    /// `c`, a target of `item`, returns tapped under its controller's control. `item`'s other targets
    /// return with it (Brought Back), so an Aura can't enchant one of those.
    pub(super) fn w4c_bugs8_returns_tapped(&mut self, item: &StackItem, c: ObjId) -> bool {
        let with = W4cBugs8With {
            tapped: true,
            ..W4cBugs8With::default()
        };
        let barred: Vec<ObjId> = item
            .targets
            .iter()
            .filter_map(|t| match t {
                Chosen::Object(x, _) => Some(*x),
                _ => None,
            })
            .collect();
        self.w4c_bugs8_returns(&[(c, item.controller)], with, &barred)
    }

    /// Whether a return waits on a question.
    pub(super) fn w4c_bugs8_asking(&self) -> bool {
        self.w4c_bugs8.asked.is_some()
    }

    /// Asks about the next Aura that can enchant something; with none left, the cards enter.
    fn w4c_bugs8_next(&mut self, mut r: Return) {
        while let Some((aura, zcc, p)) = r.auras.pop_front() {
            if self.has_left(p) || self.w4c_bugs8_hosts(&r, aura, p).is_empty() {
                continue; // it stays where it is
            }
            self.w4c_bugs8.asked = Some(((aura, zcc, p), r));
            let ask = Decision::AuraEntersAttachedTo {
                aura,
                auras: Vec::new(),
                rest: Vec::new(),
            };
            self.ask(p, ask);
            return;
        }
        self.w4c_bugs8_enter(r);
    }

    /// What `aura` could enter attached to under `p`'s control.
    fn w4c_bugs8_hosts(&self, r: &Return, aura: ObjId, p: PlayerId) -> Vec<Action> {
        let d = self.def_of(aura);
        let Some(f) = d.spell.as_ref().and_then(|s| s.targets.first()).copied() else {
            return Vec::new();
        };
        if d.reanimating_aura {
            // "Enchant creature card in a graveyard" (Animate Dead). It isn't targeted.
            let f = Filter {
                triggering: true,
                ..f
            };
            return self
                .seats()
                .flat_map(|q| self.players[q].graveyard.iter().copied())
                .filter(|c| !r.barred.contains(c) && self.def_of(*c).types.creature)
                .filter(|&c| self.target_ok(&f, p, Target::Object(c)))
                .map(Action::Pick)
                .collect();
        }
        let players = self
            .seats()
            .filter(|&q| f.players && self.w4c_bugs8_can_enchant_player(&f, p, q))
            .map(Action::ChoosePlayer);
        self.aura_hosts(aura, p)
            .into_iter()
            .filter(|x| !r.barred.contains(x))
            .map(Action::Pick)
            .chain(players)
            .collect()
    }

    /// `target_ok` for a player, without hexproof: an Aura that isn't cast doesn't target.
    fn w4c_bugs8_can_enchant_player(&self, f: &Filter, p: PlayerId, q: PlayerId) -> bool {
        Game::controller_ok(f.controller, p, q)
            && self.player_protected_until[q].is_none_or(|until| self.turn >= until)
            && !(self.lppc.chaos_game && self.lpl_player_protected(q, p))
            && !(self.grpd.on && self.grpd_player_protected(q, p))
    }

    /// The answers to the question being asked.
    pub(super) fn w4c_bugs8_actions(&self) -> Vec<Action> {
        match &self.w4c_bugs8.asked {
            Some(((aura, _, p), r)) => self.w4c_bugs8_hosts(r, *aura, *p),
            None => Vec::new(),
        }
    }

    /// The answer to `d`, if it's this lane's question.
    pub(super) fn w4c_bugs8_decide(&mut self, d: &Decision, a: Action) -> bool {
        let Decision::AuraEntersAttachedTo { aura, .. } = d else {
            return false;
        };
        let Some(((c, zcc, p), mut r)) = self.w4c_bugs8.asked.take_if(|k| k.0 .0 == *aura) else {
            return false;
        };
        let host = match a {
            Action::Pick(x) => Host::Object(x, self.obj(x).zcc),
            Action::ChoosePlayer(q) => Host::Player(q),
            _ => unreachable!("legal action {a:?} unhandled for {d:?}"),
        };
        r.chosen.push((c, zcc, p, host));
        self.w4c_bugs8_next(r);
        if self.decision.is_none() && !self.is_over() {
            match self.w4c_bugs8.then.take() {
                Some(p) => self.give_priority(p),
                None => self.continue_resolving(),
            }
        }
        true
    }

    /// Everything's chosen: the cards enter together (CR 603.6a), the Auras last.
    fn w4c_bugs8_enter(&mut self, r: Return) {
        let auras = r.chosen.iter().map(|e| e.0);
        if r.with.tapped {
            // As they enter (CR 614.1c), not after.
            self.grpd.enter_tapped = r.others.iter().map(|e| e.0).chain(auras).collect();
        }
        let mut entered = Vec::new();
        for (c, zcc, p) in r.others {
            if self.obj(c).zcc == zcc {
                self.move_to_under(c, p);
                if self.obj(c).zone == Zone::Battlefield {
                    entered.push(c);
                }
            }
        }
        for (aura, zcc, p, host) in r.chosen {
            if self.obj(aura).zcc == zcc && self.w4c_bugs8_put(aura, p, host) {
                entered.push(aura);
            }
        }
        if r.with.tapped {
            self.grpd.enter_tapped.clear();
        }
        for &c in &entered {
            let o = self.obj_mut(c);
            o.granted = o.granted.with(r.with.keywords);
            if r.with.counters > 0 {
                self.add_counters(c, r.with.counters);
            }
        }
        self.entered_together(&entered);
    }

    /// The Aura card `aura` enters under `p`'s control attached to `host`; whether it did.
    fn w4c_bugs8_put(&mut self, aura: ObjId, p: PlayerId, host: Host) -> bool {
        match host {
            Host::Object(x, zcc) if !self.def_of(aura).reanimating_aura => {
                self.put_aura_attached(aura, x, zcc, p)
            }
            Host::Object(x, zcc) => {
                if self.obj(x).zcc != zcc {
                    return false;
                }
                self.move_to_under(aura, p);
                let there = self.obj(aura).zone == Zone::Battlefield;
                if there {
                    self.reanimate_attach(aura, x, p);
                }
                there
            }
            Host::Player(q) => {
                self.move_to_under(aura, p);
                let there = self.obj(aura).zone == Zone::Battlefield;
                if there {
                    self.obj_mut(aura).enchanted_player = Some(q);
                }
                there
            }
        }
    }

    // ---- cards chosen one at a time (Eerie Ultimatum) ----

    /// `c` was chosen to return under its owner's control: it enters now, unless it's an Aura,
    /// which waits for `w4c_bugs8_picked`.
    pub(super) fn w4c_bugs8_pick(&mut self, c: ObjId) {
        if self.def_of(c).aura {
            self.w4c_bugs8.held.push(c);
        } else {
            self.move_to(c, Zone::Battlefield);
            self.w4c_bugs8.entered.push(c);
        }
    }

    /// `p` has chosen every card: the Auras among them return.
    pub(super) fn w4c_bugs8_picked(&mut self, p: PlayerId) {
        let entered = std::mem::take(&mut self.w4c_bugs8.entered);
        let held = std::mem::take(&mut self.w4c_bugs8.held);
        let auras: Vec<(ObjId, PlayerId)> = held.into_iter().map(|c| (c, p)).collect();
        self.w4c_bugs8_returns(&auras, W4cBugs8With::default(), &entered);
    }
}
