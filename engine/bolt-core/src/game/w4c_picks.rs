//! Push 4 core, lane picks: choices made one `Pick` at a time as something resolves, and the rarer
//! madness cards.
//!
//! - One effect starts a [`Run`] (kept in [`W4cPicksState`]) and asks [`Decision::LaneW4cPicks`]. The
//!   options are worked out again before every question, so only a legal one is ever offered (a
//!   creature whose power isn't taken yet). [`W4cPicksEffect::Continue`] is queued in front of the
//!   resolving entry's other effects behind each question, so a player who leaves while they choose
//!   (CR 800.4a) is passed over. What was chosen then happens together.
//! - Nobody is asked when there is exactly one legal choice and no "may", "up to" or "any number".
//! - A card for each card type (Grime Gorger): any set is legal in which each card can stand for a
//!   type of its own, so an artifact creature leaves room for another artifact or another creature.
//! - Madness (CR 702.35) with {X}, with life in its cost, or granted to cards by a permanent; and "if
//!   its madness cost was paid". The card's exile and cast window are the engine's own.
//!
//! Accepted limits:
//! - Permanents that leave together move one after another, those with triggered abilities last, so
//!   two of those may not both see the other leave.
//! - A Vampire creature card with madness of its own and Falkenrath Gorger's: which of the two costs
//!   applies is chosen as the madness trigger resolves, not as the card is discarded.
//! - Celestial Judgment, for the merge: its creatures are destroyed one after another, so one that has
//!   indestructible only from another of them (Timber Protector's Treefolk) dies too. The shared
//!   `Effect::DestroyAllCreatures` does the same. Lanes mass and umbra are changing how several are
//!   destroyed at once: `KeepOneOfEachPower` in `w4c_picks_done` should call theirs once it's in.
//! - Up to [`W4C_PICKS_TARGETS`] targets for "any number of targets" (the script's slots).
//!
//! The madness hooks outside this file read [`W4cPicksState::on`], set once a card with something in
//! [`W4cPicksExt`] exists. Everything else runs only from this lane's own effects.

use super::*;

/// The slots a script gives "any number of targets".
pub const W4C_PICKS_TARGETS: usize = 30;

/// Lane picks' pieces on a card (`ManaExt::w4c_picks`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cPicksExt {
    /// Turns the lane's hooks on: every card with something here, or that asks
    /// [`W4cPicksCond::MadnessPaid`] or [`W4cPicksEffect::IfMadnessPaid`], sets it.
    pub on: bool,
    /// Life in its madness cost ("Madness—{2}{B}, Pay 8 life").
    pub madness_life: u8,
    /// "N damage divided as you choose among any number of targets. If this spell's madness cost was
    /// paid, it deals X damage divided ... instead": N is the spell's `Ability::divide`.
    pub divides_madness_x: bool,
    /// "Each Vampire creature card you own that isn't on the battlefield has madness. The madness
    /// cost is equal to its mana cost." Its [`W4cPicksWhen::GrantedMadness`] trigger is that madness.
    pub vampires_have_madness: bool,
}

/// This lane's triggers ([`When::W4cPicks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPicksWhen {
    /// The madness trigger of a card this permanent gave madness: `extra` is the card.
    GrantedMadness,
    /// "Whenever you discard a card, if it has madness".
    YouDiscardWithMadness,
}

/// This lane's conditions ([`Condition::W4cPicks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPicksCond {
    /// "If its madness cost was paid."
    MadnessPaid,
}

/// The two halves of [`W4cPicksEffect::IfMadnessPaid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cPicksBranch {
    pub paid: &'static [Effect],
    pub otherwise: &'static [Effect],
}

/// What happens to the target and everything with its name ([`W4cPicksEffect::SameName`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPicksSameName {
    /// All other creatures with that name are exiled too.
    Exile,
    /// Only those its controller controls. That player investigates for each nontoken creature exiled
    /// this way; `clue` is the Clue token.
    ExileTheirsInvestigate { clue: u16 },
    /// It and all other creatures with that name get -N/-N until end of turn.
    Minus(u8),
}

/// Lane picks' effects ([`Effect::LaneW4cPicks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPicksEffect {
    /// "For each different power among creatures on the battlefield, choose a creature with that power.
    /// Destroy each creature not chosen this way."
    KeepOneOfEachPower,
    /// "Choose any number of creatures with different powers. Those creatures gain [this] until end of
    /// turn."
    DifferentPowersGain(Keywords),
    /// The same, but each gets +X/+X and gains [this], X being the source's power.
    DifferentPowersSourcePower(Keywords),
    /// "Choose any number of artifact tokens and/or creature tokens you control with different names.
    /// For each of them, create a token that's a copy of it."
    CopyDifferentNamedTokens,
    /// "You may return another [creature] you control to its owner's hand", then with `counters` "put a
    /// number of +1/+1 counters equal to that creature's power on this creature".
    MayReturnAnother { creature: bool, counters: bool },
    /// "You may tap any number of untapped [subtype] creatures you control. If you do, put a +1/+1
    /// counter on each of those."
    TapAnyForCounters(&'static str),
    /// "Exile up to one card of each card type from defending player's graveyard. Put a +1/+1 counter
    /// on this creature for each card exiled this way."
    ExileOnePerTypeForCounters,
    /// "Each opponent sacrifices a creature with the greatest power among creatures they control. You
    /// gain life equal to the greatest power among creatures sacrificed this way."
    SacrificeGreatestPowerGain,
    /// The target creature in `slot` and creatures with its name.
    SameName { slot: u8, what: W4cPicksSameName },
    /// "If this spell's madness cost was paid, [`paid`] instead."
    IfMadnessPaid(&'static W4cPicksBranch),
    /// The trigger of a granted madness ([`W4cPicksWhen::GrantedMadness`]): the card in `extra` may be
    /// cast for its mana cost, or goes to its owner's graveyard.
    GrantedMadnessWindow,
    /// Goes on with the run (the engine's own).
    Continue,
}

/// What a [`Decision::LaneW4cPicks`] asks, for its label. `Pick` one; `No` (none, or no more) is
/// offered except for `KeepPower` and `SacrificeGreatestPower`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPicksAsk {
    /// The creature with this power that isn't destroyed.
    KeepPower(i32),
    /// The next creature, of a power not chosen yet.
    DifferentPower,
    /// The next token to copy, of a name not chosen yet.
    CopyToken,
    ReturnToHand,
    /// The next creature to tap.
    TapForCounter,
    /// The next card to exile, of a card type not covered yet.
    ExileOfType,
    SacrificeGreatestPower,
    /// This card's madness cost: `Mode(0)` its own, `Mode(1)` its mana cost (Falkenrath Gorger).
    WhichMadnessCost(ObjId),
}

/// One resolving effect's choices.
#[derive(Clone, Debug)]
struct Run {
    task: W4cPicksEffect,
    /// The seats still to choose, the current one first.
    left: Vec<PlayerId>,
    /// What was chosen, by whom, with its zone-change count.
    picks: Vec<(PlayerId, ObjId, u32)>,
}

/// Lane picks' state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cPicksState {
    pub on: bool,
    run: Option<Box<Run>>,
    /// Spells cast for their madness cost: the card and its zone-change count on the stack.
    paid: Vec<(ObjId, u32)>,
    /// The card in the madness cast window whose cost is its mana cost (Falkenrath Gorger).
    mana_cost: Option<ObjId>,
    /// Cards exiled by their own madness that had Falkenrath Gorger's as well.
    both: Vec<(ObjId, u32)>,
}

impl W4cPicksState {
    /// What has been chosen so far in the resolving effect, and by which seat (public).
    pub fn chosen(&self) -> Vec<(PlayerId, ObjId)> {
        self.run
            .as_ref()
            .map_or(Vec::new(), |r| r.picks.iter().map(|e| (e.0, e.1)).collect())
    }
}

/// Whether each of these cards (a bit for each of its card types) can stand for a type of its own.
fn one_each(cards: &[u16], used: u16) -> bool {
    let Some((&first, rest)) = cards.split_first() else {
        return true;
    };
    (0..16)
        .map(|k| 1u16 << k)
        .any(|bit| first & bit != 0 && used & bit == 0 && one_each(rest, used | bit))
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4c_picks_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cpicks.on |=
            d.mana_ext.w4c_picks.on || d.back.as_deref().is_some_and(|b| b.mana_ext.w4c_picks.on);
    }

    // ---- effects ----

    fn w4c_picks_queue(&mut self, v: &[Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in v.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    pub(super) fn w4c_picks_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cPicksEffect) {
        let you = item.controller;
        if self.has_left(you) {
            // It goes on resolving without its controller (CR 608.2m), but only the others choose.
            let run = self.w4cpicks.run.take();
            if let Some(r) = run.filter(|r| r.task == W4cPicksEffect::SacrificeGreatestPowerGain) {
                self.w4c_picks_step(item, r);
            }
            return;
        }
        let left = match e {
            W4cPicksEffect::Continue => {
                if let Some(r) = self.w4cpicks.run.take() {
                    self.w4c_picks_step(item, r);
                }
                return;
            }
            W4cPicksEffect::SameName { slot, what } => {
                return self.w4c_picks_same_name(item, legal, slot, what);
            }
            W4cPicksEffect::IfMadnessPaid(b) => {
                let paid = self.w4c_picks_spell_paid(item);
                return self.w4c_picks_queue(if paid { b.paid } else { b.otherwise });
            }
            W4cPicksEffect::GrantedMadnessWindow => return self.w4c_picks_granted_window(item),
            W4cPicksEffect::SacrificeGreatestPowerGain => self.apnap().filter(|&q| q != you).collect(),
            W4cPicksEffect::KeepOneOfEachPower
            | W4cPicksEffect::DifferentPowersGain(_)
            | W4cPicksEffect::DifferentPowersSourcePower(_)
            | W4cPicksEffect::CopyDifferentNamedTokens
            | W4cPicksEffect::MayReturnAnother { .. }
            | W4cPicksEffect::TapAnyForCounters(_)
            | W4cPicksEffect::ExileOnePerTypeForCounters => vec![you],
        };
        let run = Run {
            task: e,
            left,
            picks: Vec::new(),
        };
        self.w4c_picks_step(item, Box::new(run));
    }

    /// Goes on with `r`: the next question, or the results.
    fn w4c_picks_step(&mut self, item: &StackItem, mut r: Box<Run>) {
        r.left.retain(|&q| !self.has_left(q));
        // What a player who left owned went with them, chosen or not.
        r.picks.retain(|&(_, c, zcc)| self.obj(c).zcc == zcc);
        while let Some(&q) = r.left.first() {
            let (from, ask) = self.w4c_picks_options(item, &r, q);
            let must = matches!(
                ask,
                W4cPicksAsk::KeepPower(_) | W4cPicksAsk::SacrificeGreatestPower
            );
            match from.as_slice() {
                [] => {
                    r.left.remove(0);
                }
                &[one] if must => {
                    r.picks.push((q, one, self.obj(one).zcc));
                    self.w4c_picks_after(&mut r);
                }
                _ => {
                    self.w4cpicks.run = Some(r);
                    self.w4c_picks_queue(&[Effect::LaneW4cPicks(W4cPicksEffect::Continue)]);
                    return self.ask(q, Decision::LaneW4cPicks(ask));
                }
            }
        }
        self.w4c_picks_done(item, &r);
    }

    /// The current seat has picked: whether it goes on choosing.
    fn w4c_picks_after(&self, r: &mut Run) {
        let once = matches!(
            r.task,
            W4cPicksEffect::MayReturnAnother { .. } | W4cPicksEffect::SacrificeGreatestPowerGain
        );
        if once && !r.left.is_empty() {
            r.left.remove(0);
        }
    }

    /// Every creature on the battlefield.
    fn w4c_picks_creatures(&self) -> Vec<ObjId> {
        let all = self.battlefield.iter().copied();
        all.filter(|&x| self.types_of(x).creature && !self.phased_out_now(x))
            .collect()
    }

    /// What seat `q` may choose next in `r`, and the question.
    fn w4c_picks_options(&self, item: &StackItem, r: &Run, q: PlayerId) -> (Vec<ObjId>, W4cPicksAsk) {
        let taken = |x: ObjId| r.picks.iter().any(|e| e.1 == x);
        let src = item.source;
        match r.task {
            W4cPicksEffect::KeepOneOfEachPower
            | W4cPicksEffect::DifferentPowersGain(_)
            | W4cPicksEffect::DifferentPowersSourcePower(_) => {
                let powers: Vec<i32> = r.picks.iter().map(|e| self.power(e.1)).collect();
                let mut open = self.w4c_picks_creatures();
                open.retain(|&x| !powers.contains(&self.power(x)));
                if r.task != W4cPicksEffect::KeepOneOfEachPower {
                    return (open, W4cPicksAsk::DifferentPower);
                }
                let next = open.iter().map(|&x| self.power(x)).min().unwrap_or(0);
                open.retain(|&x| self.power(x) == next);
                (open, W4cPicksAsk::KeepPower(next))
            }
            W4cPicksEffect::CopyDifferentNamedTokens => {
                let names: Vec<&str> = r.picks.iter().map(|e| self.name_of(e.1)).collect();
                let from = self.permanents(q).filter(|&x| {
                    let t = self.types_of(x);
                    self.is_token(x)
                        && (t.artifact || t.creature)
                        && !self.phased_out_now(x)
                        && !taken(x)
                        && !names.contains(&self.name_of(x))
                });
                (from.collect(), W4cPicksAsk::CopyToken)
            }
            W4cPicksEffect::MayReturnAnother { creature, .. } => {
                let itself = |x: ObjId| x == src && self.still_same_source(item);
                let from = self.permanents(q).filter(|&x| {
                    !itself(x) && !self.phased_out_now(x) && (!creature || self.types_of(x).creature)
                });
                (from.collect(), W4cPicksAsk::ReturnToHand)
            }
            W4cPicksEffect::TapAnyForCounters(kind) => {
                let from = self.creatures(q).filter(|&x| {
                    !self.obj(x).tapped && !taken(x) && !self.phased_out_now(x) && self.has_subtype(x, kind)
                });
                (from.collect(), W4cPicksAsk::TapForCounter)
            }
            W4cPicksEffect::ExileOnePerTypeForCounters => {
                // Remembered as it attacked (`w4c_picks_attacked`): they may have left since.
                let them = item.about.unwrap_or_else(|| self.defending_player(src));
                if self.has_left(them) {
                    return (Vec::new(), W4cPicksAsk::ExileOfType);
                }
                let chosen: Vec<u16> = r.picks.iter().map(|e| self.w4c_picks_types(e.1)).collect();
                let cards = self.players[them].graveyard.iter().copied();
                let from = cards.filter(|&c| {
                    let mut with = chosen.clone();
                    with.push(self.w4c_picks_types(c));
                    !taken(c) && one_each(&with, 0)
                });
                (from.collect(), W4cPicksAsk::ExileOfType)
            }
            W4cPicksEffect::SacrificeGreatestPowerGain => {
                let theirs = self.creatures(q).filter(|&x| !self.phased_out_now(x));
                let theirs: Vec<ObjId> = theirs.collect();
                let top = theirs.iter().map(|&x| self.power(x)).max();
                let from = theirs
                    .into_iter()
                    .filter(|&x| Some(self.power(x)) == top && !self.cant_be_sacrificed(x));
                (from.collect(), W4cPicksAsk::SacrificeGreatestPower)
            }
            W4cPicksEffect::SameName { .. }
            | W4cPicksEffect::IfMadnessPaid(_)
            | W4cPicksEffect::GrantedMadnessWindow
            | W4cPicksEffect::Continue => unreachable!("not a choice: {:?}", r.task),
        }
    }

    /// The card types of card `c`, a bit for each (the supertypes aren't card types).
    fn w4c_picks_types(&self, c: ObjId) -> u16 {
        let t = self.types_of(c);
        let all = [
            t.land,
            t.creature,
            t.artifact,
            t.enchantment,
            t.instant,
            t.sorcery,
            t.planeswalker,
            t.battle,
            self.def_of(c).lp_pa.kindred,
        ];
        let bits = all.iter().enumerate().filter(|e| *e.1);
        bits.fold(0, |m, (k, _)| m | (1 << k))
    }

    /// Everything is chosen: it happens.
    fn w4c_picks_done(&mut self, item: &StackItem, r: &Run) {
        let you = item.controller;
        let src = item.source;
        let here = self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield;
        let chosen: Vec<ObjId> = r.picks.iter().map(|e| e.1).collect();
        match r.task {
            W4cPicksEffect::KeepOneOfEachPower => {
                let mut rest = self.w4c_picks_creatures();
                rest.retain(|x| !chosen.contains(x));
                for x in self.w4c_picks_ordered(rest) {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.destroy(x);
                    }
                }
            }
            W4cPicksEffect::DifferentPowersGain(k) => {
                for x in chosen {
                    self.w4c_picks_eot(x, 0, k);
                }
            }
            W4cPicksEffect::DifferentPowersSourcePower(k) => {
                // One X for all of them, as the source is now or last was (CR 608.2h).
                let x = if here {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                for c in chosen {
                    self.w4c_picks_eot(c, x.max(0), k);
                }
            }
            W4cPicksEffect::CopyDifferentNamedTokens => {
                for x in chosen {
                    for _ in 0..self.token_doubling(you) {
                        self.token_copy_of(you, x);
                    }
                }
            }
            W4cPicksEffect::MayReturnAnother { counters, .. } => {
                for x in chosen {
                    let n = self.power(x);
                    self.move_to(x, Zone::Hand);
                    if counters && here && self.obj(src).zone == Zone::Battlefield {
                        self.add_counters(src, n);
                    }
                }
            }
            W4cPicksEffect::TapAnyForCounters(_) => {
                for &x in &chosen {
                    self.become_tapped(x);
                }
                for x in chosen {
                    self.add_counters(x, 1);
                }
            }
            W4cPicksEffect::ExileOnePerTypeForCounters => {
                let mut n = 0;
                for (_, c, zcc) in r.picks.clone() {
                    self.move_to(c, Zone::Exile);
                    n += i32::from(self.obj(c).zcc != zcc);
                }
                if here {
                    self.add_counters(src, n);
                }
            }
            W4cPicksEffect::SacrificeGreatestPowerGain => {
                let powers: Vec<i32> = chosen.iter().map(|&x| self.power(x)).collect();
                let mut most = 0;
                for ((q, x, zcc), power) in r.picks.clone().into_iter().zip(powers) {
                    self.sacrifice_chosen(q, &[x]);
                    if self.obj(x).zcc != zcc {
                        most = most.max(power);
                    }
                }
                if most > 0 && !self.has_left(you) {
                    self.gain_life(you, most);
                }
            }
            W4cPicksEffect::SameName { .. }
            | W4cPicksEffect::IfMadnessPaid(_)
            | W4cPicksEffect::GrantedMadnessWindow
            | W4cPicksEffect::Continue => unreachable!("not a choice: {:?}", r.task),
        }
    }

    /// Those with triggered abilities last, so that they see the others leave.
    fn w4c_picks_ordered(&self, mut all: Vec<ObjId>) -> Vec<ObjId> {
        all.sort_by_key(|&c| !self.def_of(c).triggers.is_empty());
        all
    }

    /// `c` gets +`n`/+`n` and gains `keywords` until end of turn.
    fn w4c_picks_eot(&mut self, c: ObjId, n: i32, keywords: Keywords) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power: n,
            toughness: n,
            keywords,
            dies: None,
        });
    }

    fn w4c_picks_same_name(&mut self, item: &StackItem, legal: &[bool], slot: u8, what: W4cPicksSameName) {
        let Some(x) = Game::slot_object(item, legal, slot) else {
            return;
        };
        let name = self.name_of(x).to_string();
        let q = self.obj(x).controller;
        let theirs = matches!(what, W4cPicksSameName::ExileTheirsInvestigate { .. });
        let mut all = self.w4c_picks_creatures();
        // A face-down creature has no name, so nothing shares it (CR 201.2b, 708.2a).
        all.retain(|&y| {
            y == x || !name.is_empty() && self.name_of(y) == name && (!theirs || self.obj(y).controller == q)
        });
        if let W4cPicksSameName::Minus(n) = what {
            for y in all {
                self.w4c_picks_eot(y, -i32::from(n), Keywords::NONE);
            }
            return;
        }
        let mut cards = 0;
        for y in self.w4c_picks_ordered(all) {
            let (zcc, token) = (self.obj(y).zcc, self.is_token(y));
            if self.obj(y).zone == Zone::Battlefield {
                self.move_to(y, Zone::Exile);
                cards += u8::from(!token && self.obj(y).zcc != zcc);
            }
        }
        if let (W4cPicksSameName::ExileTheirsInvestigate { clue }, true) = (what, cards > 0) {
            let theirs = StackItem {
                controller: q,
                ..item.clone()
            };
            let def = usize::from(clue);
            self.run_effect(&theirs, legal, Effect::Investigate { def, n: cards });
        }
    }

    // ---- the choice ----

    /// `Decision::LaneW4cPicks`'s answers.
    pub(super) fn w4c_picks_legal(&self, ask: W4cPicksAsk) -> Vec<Action> {
        if let W4cPicksAsk::WhichMadnessCost(_) = ask {
            return vec![Action::Mode(0), Action::Mode(1)];
        }
        let (Some(r), Some(now)) = (self.w4cpicks.run.as_ref(), self.resolving.as_ref()) else {
            return vec![Action::No];
        };
        let Some(&q) = r.left.first() else {
            return vec![Action::No];
        };
        let (from, _) = self.w4c_picks_options(&now.item, r, q);
        let mut v: Vec<Action> = from.into_iter().map(Action::Pick).collect();
        let must = matches!(
            ask,
            W4cPicksAsk::KeepPower(_) | W4cPicksAsk::SacrificeGreatestPower
        );
        if !must || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4c_picks_decide(&mut self, p: PlayerId, ask: W4cPicksAsk, a: Action) {
        if let W4cPicksAsk::WhichMadnessCost(c) = ask {
            self.w4cpicks.mana_cost = (a == Action::Mode(1)).then_some(c);
            return;
        }
        let Some(mut r) = self.w4cpicks.run.take() else {
            return;
        };
        if let Action::Pick(x) = a {
            r.picks.push((p, x, self.obj(x).zcc));
            self.w4c_picks_after(&mut r);
        } else if !r.left.is_empty() {
            r.left.remove(0); // no more
        }
        self.w4cpicks.run = Some(r);
    }

    // ---- madness ----

    /// The Falkenrath Gorger that gives the card `c` madness, and its trigger's index.
    fn w4c_picks_gorger(&self, c: ObjId) -> Option<(ObjId, usize)> {
        let o = self.obj(c);
        let vampire = o.zone != Zone::Battlefield
            && self.def_of(c).types.creature
            && !self.is_token(c)
            && self.has_subtype(c, "Vampire");
        if !vampire {
            return None;
        }
        let when = When::W4cPicks(W4cPicksWhen::GrantedMadness);
        self.permanents(o.owner)
            .filter(|&x| self.def_of(x).mana_ext.w4c_picks.vampires_have_madness)
            .filter(|&x| !self.lost_abilities(x) && !self.phased_out_now(x))
            .find_map(|x| {
                let n = self.def_of(x).triggers.iter().position(|t| t.when == when);
                n.map(|n| (x, n))
            })
    }

    /// Whether the card `c`, being discarded, has madness only from a permanent.
    pub(super) fn w4c_picks_granted_madness(&self, c: ObjId) -> bool {
        self.def_of(c).mana_ext.madness.is_none() && self.w4c_picks_gorger(c).is_some()
    }

    /// `c` was just discarded and exiled for madness: a granted one's trigger.
    pub(super) fn w4c_picks_madness_exiled(&mut self, c: ObjId) {
        let Some((gorger, n)) = self.w4c_picks_gorger(c) else {
            return;
        };
        let zcc = self.obj(c).zcc;
        if self.def_of(c).mana_ext.madness.is_some() {
            self.w4cpicks.both.retain(|e| e.0 != c);
            self.w4cpicks.both.push((c, zcc)); // its own trigger is there: asked as it resolves
            return;
        }
        let owner = self.obj(c).owner;
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: Some(c),
            amount: zcc as i32,
            ..Game::casting(gorger, owner)
        });
    }

    /// `owner` discarded `c` (it has moved): Anje Falkenrath.
    pub(super) fn w4c_picks_discarded(&mut self, owner: PlayerId, c: ObjId) {
        if self.def_of(c).mana_ext.madness.is_some() || self.w4c_picks_gorger(c).is_some() {
            let when = When::W4cPicks(W4cPicksWhen::YouDiscardWithMadness);
            self.fire(owner, when, None);
        }
    }

    /// The card `src` is open for a madness cast by its own trigger (`Effect::MadnessCastWindow`).
    pub(super) fn w4c_picks_madness_window(&mut self, src: ObjId) {
        self.w4cpicks.mana_cost = None;
        let zcc = self.obj(src).zcc;
        let both = self.w4cpicks.both.contains(&(src, zcc));
        self.w4cpicks.both.retain(|e| e.0 != src);
        let d = self.def_of(src);
        let same = d.mana_ext.madness == Some(d.cost) && d.mana_ext.w4c_picks.madness_life == 0
            || d.zones.no_mana_cost;
        if both && !same {
            let owner = self.obj(src).owner;
            let ask = W4cPicksAsk::WhichMadnessCost(src);
            self.ask(owner, Decision::LaneW4cPicks(ask));
        }
    }

    /// The same for a granted madness: its cost is the card's mana cost.
    fn w4c_picks_granted_window(&mut self, item: &StackItem) {
        let Some(c) = item.extra else { return };
        let o = self.obj(c);
        if o.zone != Zone::Exile || o.zcc as i32 != item.amount {
            return;
        }
        self.free_caster = o.owner;
        self.w4cpicks.mana_cost = Some(c);
        self.madness_casts.push(c);
        self.free_casts.push(c);
        self.free_casts_one = true;
        self.free_casts_rest_to_graveyard.push(c);
    }

    /// `c`, open for a madness cast, can't be: it has no mana cost to pay (CR 118.6), or its owner
    /// can't pay the life.
    pub(super) fn w4c_picks_madness_blocked(&self, p: PlayerId, c: ObjId) -> bool {
        if !self.madness_casts.contains(&c) {
            return false;
        }
        let d = self.def_of(c);
        if self.w4cpicks.mana_cost == Some(c) {
            return d.zones.no_mana_cost;
        }
        let life = i32::from(d.mana_ext.w4c_picks.madness_life);
        life > 0 && (self.life_locked(p) || self.players[p].life < life)
    }

    /// The mana of the madness cost `c` is being cast for, with this X.
    pub(super) fn w4c_picks_madness_cost(&self, c: ObjId, x: u8) -> Option<ManaCost> {
        if !self.w4cpicks.on || !self.madness_casts.contains(&c) {
            return None;
        }
        let d = self.def_of(c);
        let cost = if self.w4cpicks.mana_cost == Some(c) {
            Some(d.cost)
        } else {
            d.mana_ext.madness
        };
        cost.map(|m| m.with_x(x))
    }

    /// Whether casting `c` with `Action::CastAlternative` is a madness cast with {X} to choose.
    pub(super) fn w4c_picks_madness_x(&self, c: ObjId) -> bool {
        if !self.w4cpicks.on || !self.madness_casts.contains(&c) {
            return false;
        }
        let d = self.def_of(c);
        if self.w4cpicks.mana_cost == Some(c) {
            d.cost.x > 0
        } else {
            d.mana_ext.madness.is_some_and(|m| m.x > 0)
        }
    }

    /// The mana of the spell `item` is paid: the rest of its madness cost, noted as paid.
    pub(super) fn w4c_picks_pay_madness(&mut self, item: &mut StackItem) {
        let c = item.source;
        if item.kind != StackKind::Spell || !item.alt || !self.madness_casts.contains(&c) {
            return;
        }
        let zcc = self.obj(c).zcc;
        self.w4cpicks.paid.retain(|e| e.0 != c);
        self.w4cpicks.paid.push((c, zcc));
        if self.w4cpicks.mana_cost == Some(c) {
            item.alt = false; // not the card's own alternative cost (warp, dash)
            return;
        }
        let life = i32::from(self.def_of(c).mana_ext.w4c_picks.madness_life);
        if life > 0 {
            self.pay_life(item.controller, life);
        }
    }

    /// Whether the permanent `src` was a spell cast for its madness cost. One that has left since still
    /// counts for its own trigger; the card's next object doesn't (CR 400.7: countered, then reanimated).
    fn w4c_picks_madness_paid(&self, src: ObjId) -> bool {
        let o = self.obj(src);
        let paid = &self.w4cpicks.paid;
        // It entered with the zone change after the one onto the stack.
        paid.iter().any(|&(c, z)| {
            c == src
                && if o.zone == Zone::Battlefield {
                    o.zcc == z + 1
                } else {
                    o.zcc > z + 1
                }
        })
    }

    /// Whether the spell `item`, or the one it's a copy of (CR 707.10), was cast for its madness cost.
    fn w4c_picks_spell_paid(&self, item: &StackItem) -> bool {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
            && self.w4cpicks.paid.contains(&(item.source, zcc))
    }

    /// The player attacked by `c`, for its `When::Attacks` trigger `n` if that is Grime Gorger's: still
    /// the defending player once they have left the game (CR 508.5). Two players: not needed.
    pub(super) fn w4c_picks_attacked(&self, c: ObjId, n: usize) -> Option<PlayerId> {
        let gorger = Effect::LaneW4cPicks(W4cPicksEffect::ExileOnePerTypeForCounters);
        let its = self.n_players() > 2 && self.def_of(c).triggers[n].ability.effects.contains(&gorger);
        its.then(|| self.defending_player(c))
    }

    pub(super) fn w4c_picks_condition(&self, c: W4cPicksCond, source: ObjId) -> bool {
        match c {
            W4cPicksCond::MadnessPaid => self.w4c_picks_madness_paid(source),
        }
    }

    /// Avacyn's Judgment being cast for its madness cost divides X, and so does a copy of it.
    pub(super) fn w4c_picks_divide(&self, item: &StackItem) -> Option<u8> {
        let c = item.source;
        let casting = item.kind == StackKind::Spell && item.alt && self.madness_casts.contains(&c);
        (self.def_of(c).mana_ext.w4c_picks.divides_madness_x && (casting || self.w4c_picks_spell_paid(item)))
            .then_some(item.x)
    }

    /// Whether `item` has as many targets as it has damage to divide (CR 601.2d).
    pub(super) fn w4c_picks_targets_full(&self, item: &StackItem) -> bool {
        self.def_of(item.source).mana_ext.w4c_picks.divides_madness_x
            && item.targets.len() >= self.divide_total(item) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::one_each;

    #[test]
    fn each_card_stands_for_a_type_of_its_own() {
        let (land, creature, artifact) = (1, 2, 4);
        assert!(one_each(&[], 0));
        assert!(one_each(&[creature, creature | artifact], 0));
        assert!(one_each(&[creature | artifact, creature], 0));
        assert!(one_each(&[creature | artifact, creature | artifact, land], 0));
        assert!(!one_each(&[creature, creature], 0));
        assert!(!one_each(
            &[creature | artifact, creature | artifact, creature | artifact],
            0
        ));
        assert!(!one_each(&[creature | artifact, creature, artifact], 0));
        assert!(!one_each(&[0], 0));
    }
}
