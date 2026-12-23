//! Push 4 core, lane want3: The Darkness Crystal, Electro, Summon: Knights of Round and Azog.
//! Statics are [`W4cWant3Ext`] (`LpPbExt::w4c_want3`), effects are [`W4cWant3Effect`]. Every hook sits
//! behind [`W4cWant3State::on`], set when a card using the lane is added to the game, so any other
//! game runs exactly as before.
//!
//! **Exile instead of dying.** Every effect that competes with the Crystal's exiles the creature (or
//! shuffles it into its library), so it moves at once. Which effect it was, and so whose life and
//! whose link, is for the creature's controller to say (CR 616.1): asked before the resolution's next
//! effect or before anyone has priority, as `LpPbWhy::W4cWant3Pick`, and only when there's a choice.
//! A Crystal that leaves in the same event still counts (it was there as the event would happen).
//!
//! **Unspent mana** (CR 106.4, 500.5). "You don't lose unspent red mana": a mana that could be one of
//! several colors, its color not settled when it was made, stays as red. Mana with a restriction too.
//!
//! # Known caps
//! - A melded permanent that dies: only the card the engine moves first is "exiled with" the Crystal.
//! - Darksteel Colossus and the like (shuffled into the library instead) beside the Crystal: the creature
//!   is exiled first and shuffled in from there if its controller answers "No", so what watches creatures
//!   being exiled (Soulherder) sees it although it never was.
//! - The same with a third effect that exiles it (Rest in Peace): "No" is that effect's exile, and the
//!   shuffle isn't offered, though CR 616.1e lets its controller choose it.
//! - Klauth's spells-only mana (`Game::spell_mana_eot`) still ends with the turn.
//! - Amass counts to 255 (`Effect::Amass`).

use super::*;
use crate::Color;

/// The lane's static text on a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant3Ext {
    /// The card uses this lane.
    pub on: bool,
    /// "If a nontoken creature an opponent controls would die, instead exile it and you gain N life."
    pub exiles_dying_gain: Option<i32>,
    /// "You don't lose unspent red mana as steps and phases end."
    pub keeps_red_mana: bool,
}

/// The lane's effects ([`Effect::LaneW4cWant3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant3Effect {
    /// The exiled card in `slot` enters tapped under your control with that many additional +1/+1
    /// counters.
    ExiledCardEntersTapped { slot: u8, counters: i32 },
    /// "You may pay {X}. When you do, ...": the source's trigger with this number, X its amount (its
    /// ability is [`amount_to_player`]).
    MayPayXWhenYouDo(usize),
    /// The source deals the item's amount to the target in the slot.
    AmountTo(u8),
    /// "Other creatures you control get +P/+T until end of turn. Put a [keyword] counter on each of
    /// them."
    OthersGetAndCounter {
        power: i32,
        toughness: i32,
        counter: Keywords,
    },
    /// "Destroy [the target creature in the slot]. Its controller amasses [subtype] X, where X is that
    /// creature's power. If you controlled that creature, draw a card." `def`: the Army token.
    DestroyAndAmass {
        slot: u8,
        subtype: &'static str,
        def: usize,
    },
    /// The middle of the one above: that player amasses.
    PlayerAmasses {
        player: u8,
        n: u8,
        subtype: &'static str,
        def: usize,
    },
    /// After it: what's resolving is its own controller's again.
    AmassedFor { controller: u8 },
}

/// What a `LpPbWhy::W4cWant3Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant3Ask {
    /// Several effects would replace the creature's dying: `Pick` the permanent whose effect did;
    /// `No`: another one that isn't this lane's.
    WhoseExile,
    /// `Amount(x)` pays {x}; `No` pays nothing.
    PayX,
}

/// A permanent with "would die, instead exile it", as it is (or was as the event began).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Exiler {
    src: ObjId,
    zcc: u32,
    controller: PlayerId,
    life: i32,
}

/// What else would replace the creature's dying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Other {
    None,
    /// The engine's own replacement exiles it.
    Exile,
    /// It's shuffled into its owner's library.
    Library,
}

#[derive(Clone, Debug)]
struct Exiled {
    card: ObjId,
    zcc: u32,
    chooser: PlayerId,
    exilers: Vec<Exiler>,
    other: Other,
}

/// Lane want3's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant3State {
    /// A card using this lane is in the game: the hooks look.
    pub on: bool,
    /// Exilers that left the battlefield in the event going on.
    left: Vec<Exiler>,
    /// Between `move_to`'s two hooks.
    moving: Vec<Exiled>,
    /// Waiting for the question whose effect it was.
    asks: Vec<Exiled>,
    /// Who gets priority once that's answered.
    then: Option<PlayerId>,
}

/// "He deals X damage to target player.": the ability of the trigger that
/// [`W4cWant3Effect::MayPayXWhenYouDo`] makes.
pub fn amount_to_player() -> Ability {
    Ability::new(
        vec![Filter::PLAYER],
        vec![Effect::LaneW4cWant3(W4cWant3Effect::AmountTo(0))],
    )
}

impl Game {
    pub(super) fn w4cw3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cw3.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w4c_want3.on);
    }

    fn w4cw3_ask(&mut self, p: PlayerId, source: ObjId, k: W4cWant3Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W4cWant3Pick(k),
            },
        );
    }

    /// The creature the pending `W4cWant3Ask::WhoseExile` question is about, for the interface: it was on
    /// the battlefield and is in exile (or the command zone), so it's public.
    pub fn w4cw3_asked_card(&self) -> Option<ObjId> {
        match self.decision {
            Some(Decision::LpPbAsk {
                why: LpPbWhy::W4cWant3Pick(W4cWant3Ask::WhoseExile),
                ..
            }) => self.w4cw3.asks.first().map(|e| e.card),
            _ => None,
        }
    }

    pub(super) fn w4cw3_legal(&self, p: PlayerId, k: W4cWant3Ask) -> Vec<Action> {
        match k {
            W4cWant3Ask::WhoseExile => {
                let Some(e) = self.w4cw3.asks.first() else {
                    return vec![Action::No];
                };
                let mut v: Vec<Action> = e.exilers.iter().map(|x| Action::Pick(x.src)).collect();
                if e.other != Other::None {
                    v.push(Action::No);
                }
                v
            }
            W4cWant3Ask::PayX => {
                let pays = |x: u8| {
                    let cost = ManaCost {
                        generic: x,
                        ..ManaCost::default()
                    };
                    x == 0 || self.can_pay(p, &cost, None)
                };
                std::iter::once(Action::No)
                    .chain((0..=u8::MAX).take_while(|&x| pays(x)).map(Action::Amount))
                    .collect()
            }
        }
    }

    /// `W4cWant3Ask::PayX` answered, while its trigger resolves.
    pub(super) fn w4cw3_paid(&mut self, source: ObjId, p: PlayerId, a: Action) {
        let Action::Amount(x) = a else { return };
        let cost = ManaCost {
            generic: x,
            ..ManaCost::default()
        };
        if x > 0 {
            self.pay_mana(p, &cost, None);
        }
        let Some(n) = self.resolving.as_ref().and_then(|r| {
            let effects = &self.ability_of(&r.item).effects;
            effects.iter().find_map(|e| match e {
                Effect::LaneW4cWant3(W4cWant3Effect::MayPayXWhenYouDo(n)) => Some(*n),
                _ => None,
            })
        }) else {
            return;
        };
        let mut item = StackItem {
            kind: StackKind::Trigger(n),
            amount: x as i32,
            x,
            ..Game::casting(source, p)
        };
        let ability = amount_to_player();
        if self.def_of(source).triggers.get(n).map(|t| &t.ability) != Some(&ability) {
            // It was a copy and is its own card again: the trigger keeps its ability apart.
            let zcc = self.obj(source).zcc;
            item.source_zcc = Some(zcc);
            self.trigger_snapshots.retain(|e| !(e.0 == source && e.2 == n));
            self.trigger_snapshots.push((source, zcc, n, ability));
        }
        self.triggered.push(item);
    }

    pub(super) fn w4cw3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant3Effect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cWant3Effect::ExiledCardEntersTapped { slot, counters } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Exile {
                    return;
                }
                // Read as it enters, so they're counters it enters with (CR 614.1c).
                let zcc = self.obj(id).zcc + 1;
                self.sacrifice_enter_counters.push((id, zcc, 0, counters));
                self.move_to_under(id, p);
                self.sacrifice_enter_counters.retain(|e| (e.0, e.1) != (id, zcc));
                if self.obj(id).zone == Zone::Battlefield {
                    self.obj_mut(id).tapped = true;
                }
            }
            W4cWant3Effect::MayPayXWhenYouDo(_) => self.w4cw3_ask(p, src, W4cWant3Ask::PayX),
            W4cWant3Effect::AmountTo(slot) => {
                let target = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) => Target::Player(q),
                    Some(&Chosen::Object(x, _)) => Target::Object(x),
                    None => return,
                };
                if legal.get(slot as usize) == Some(&true) {
                    self.deal_damage(src, target, item.amount);
                }
            }
            W4cWant3Effect::OthersGetAndCounter {
                power,
                toughness,
                counter,
            } => {
                // A source that left and came back is another creature (CR 400.7).
                let same = self.still_same_source(item);
                let others: Vec<ObjId> = self.creatures(p).filter(|&c| c != src || !same).collect();
                for &id in &others {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power,
                        toughness,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
                if let Some(k) = crate::effect::W3cHKinds::Keyword(counter).code() {
                    for id in others {
                        self.w3ch_put(p, id, k, 1);
                    }
                }
            }
            W4cWant3Effect::DestroyAndAmass { slot, subtype, def } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                // Read before it goes: the same as its last known values (CR 608.2h).
                let c = self.obj(id).controller;
                let n = self.power(id).clamp(0, u8::MAX as i32) as u8;
                self.destroy(id);
                let mut rest = vec![
                    Effect::LaneW4cWant3(W4cWant3Effect::PlayerAmasses {
                        player: c as u8,
                        n,
                        subtype,
                        def,
                    }),
                    Effect::LaneW4cWant3(W4cWant3Effect::AmassedFor { controller: p as u8 }),
                ];
                if c == p {
                    rest.push(Effect::Draw { who: Who::You, n: 1 });
                }
                if let Some(r) = self.resolving.as_mut() {
                    for e in rest.into_iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W4cWant3Effect::PlayerAmasses {
                player,
                n,
                subtype,
                def,
            } => {
                let q = player as usize;
                if self.has_left(q) {
                    return;
                }
                // That player puts the counters, which `Game::counter_putter` reads here, also after
                // they've picked an Army (`AmassedFor` sets it back).
                if let Some(r) = self.resolving.as_mut() {
                    r.item.controller = q;
                }
                let army = |g: &Game| g.creatures(q).any(|c| g.has_subtype(c, "Army"));
                if !army(self) {
                    self.create_token(q, def);
                }
                // With an Army there it makes none, and asks which one if there are several.
                if army(self) {
                    let item = StackItem {
                        controller: q,
                        ..item.clone()
                    };
                    self.run_effect(&item, legal, Effect::Amass { subtype, n, def });
                }
            }
            W4cWant3Effect::AmassedFor { controller } => {
                if let Some(r) = self.resolving.as_mut() {
                    r.item.controller = controller as usize;
                }
            }
        }
    }

    // ---------------------------------------------------------------- the card exiled with it

    /// `target_ok` for a "creature card exiled with [this]" target; `w4cw3_linked` says with what.
    pub(super) fn w4cw3_exiled_creature_card(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Exile && !self.is_token(id) && self.types_of(id).creature
    }

    /// Whether the source of `item`, as it was when it went on the stack, exiled the card `x` (CR
    /// 607.2b).
    pub(super) fn w4cw3_linked(&self, item: &StackItem, x: ObjId) -> bool {
        let src = item.source;
        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        self.exiled_with.contains(&(src, zcc, x, self.obj(x).zcc))
    }

    // ---------------------------------------------------------------- exiled instead of dying

    /// What else would replace the creature `id`'s dying, as `move_to` checks it.
    fn w4cw3_other(&self, id: ObjId, owner: PlayerId) -> Other {
        let o = self.obj(id);
        let with = |p: PlayerId, f: &dyn Fn(ObjId) -> bool| {
            self.opponents_permanents(p)
                .any(|x| f(x) && !self.lost_abilities(x))
        };
        let exiled = with(owner, &|x| self.def_of(x).opponents_cards_exiled_with_void)
            || with(owner, &|x| {
                self.def_of(x).exiles_opponents_cards_to_play && self.obj(x).controller != o.controller
            })
            || with(o.controller, &|x| self.def_of(x).opponents_creatures_die_exiled)
            || self.yawgmoth_now(owner)
            || self.lpdk_exiled_instead(id)
            || (self.lppb.lock_seen && self.lppb_exiled_instead(id, owner))
            || (self.grpc.on && self.grpc11_exiled_instead(owner))
            || (self.w3ce.on && self.w3ce_exiled_instead(id, owner))
            || (self.turn > 0 && self.cellar_turn[owner] == self.turn)
            || o.unearthed
            || o.corpse_counter
            || o.exile_if_dies == Some((o.zcc, self.turn))
            || o.finality
            || (self.def_of(id).lp_pa.exile_if_would_die && !self.lost_abilities(id));
        if exiled {
            Other::Exile
        } else if self.def_of(id).shuffle_instead_of_graveyard {
            Other::Library
        } else {
            Other::None
        }
    }

    /// `move_to`'s first hook: where `id`, headed for `to`, goes after this lane's replacements. What
    /// comes with one waits for `w4cw3_moved`.
    pub(super) fn w4cw3_headed(&mut self, id: ObjId, from: Zone, to: Zone) -> Zone {
        if from != Zone::Battlefield {
            return to;
        }
        let (owner, controller) = (self.obj(id).owner, self.obj(id).controller);
        if let (Some(life), false) = (
            self.def_of(id).lp_pb.w4c_want3.exiles_dying_gain,
            self.lost_abilities(id),
        ) {
            let zcc = self.obj(id).zcc;
            self.w4cw3.left.push(Exiler {
                src: id,
                zcc,
                controller,
                life,
            });
        }
        if to != Zone::Graveyard || self.is_token(id) || !self.types_of(id).creature {
            return to;
        }
        let mut exilers: Vec<Exiler> = self
            .opponents_permanents(controller)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| {
                let life = self.def_of(x).lp_pb.w4c_want3.exiles_dying_gain?;
                Some(Exiler {
                    src: x,
                    zcc: self.obj(x).zcc,
                    controller: self.obj(x).controller,
                    life,
                })
            })
            .collect();
        exilers.extend(
            self.w4cw3
                .left
                .iter()
                .filter(|e| e.controller != controller && e.src != id),
        );
        if exilers.is_empty() {
            return to;
        }
        let other = self.w4cw3_other(id, owner);
        self.w4cw3.moving.push(Exiled {
            card: id,
            zcc: 0,
            chooser: controller,
            exilers,
            other,
        });
        if other == Other::Exile {
            to // the engine's own replacement moves it there
        } else {
            Zone::Exile
        }
    }

    /// `move_to`'s second hook: `id` has moved. With one effect to thank, what comes with it happens;
    /// with several, whose it was is asked.
    pub(super) fn w4cw3_moved(&mut self, id: ObjId) {
        let Some(i) = self.w4cw3.moving.iter().rposition(|e| e.card == id) else {
            return;
        };
        let mut e = self.w4cw3.moving.remove(i);
        e.zcc = self.obj(id).zcc;
        if e.exilers.len() == 1 && e.other == Other::None {
            self.w4cw3_exiled_by(e.exilers[0], id, e.zcc);
        } else {
            self.w4cw3.asks.push(e);
        }
    }

    /// `by`'s effect exiled `card`: it's exiled with that permanent, whose controller gains the life. A
    /// commander put into the command zone at once was exiled all the same (CR 903.9a).
    fn w4cw3_exiled_by(&mut self, by: Exiler, card: ObjId, zcc: u32) {
        if self.obj(card).zone == Zone::Exile && self.obj(card).zcc == zcc {
            self.exiled_with.push((by.src, by.zcc, card, zcc));
        }
        if !self.has_left(by.controller) {
            self.gain_life(by.controller, by.life);
        }
    }

    /// One event is over: what left during it no longer counts.
    pub(super) fn w4cw3_next_event(&mut self) {
        self.w4cw3.left.clear();
    }

    /// `continue_resolving`'s hook, before the next effect. True: a question is now pending.
    pub(super) fn w4cw3_before_effect(&mut self) -> bool {
        self.w4cw3.then = None; // the resolution goes on after the answer, not priority
        if self.w4cw3_ask_next() {
            return true;
        }
        self.w4cw3_next_event();
        false
    }

    /// `give_priority`'s hook: nobody gets priority before the open questions are answered.
    pub(super) fn w4cw3_before_priority(&mut self, p: PlayerId) -> bool {
        if self.decision.is_some() || self.is_over() {
            return false;
        }
        // Still set if the player asked conceded: priority goes where it was going (CR 800.4a).
        let p = match self.w4cw3.then.take() {
            Some(q) if self.has_left(q) => self.next_seat(q),
            Some(q) => q,
            None => p,
        };
        if self.w4cw3_ask_next() {
            self.w4cw3.then = Some(p);
            return true;
        }
        self.w4cw3_next_event();
        false
    }

    fn w4cw3_ask_next(&mut self) -> bool {
        for i in 0..self.w4cw3.asks.len() {
            let q = self.w4cw3.asks[i].chooser;
            if self.has_left(q) {
                // "If a rule requires a player who has left the game to make a choice, the next player in
                // turn order makes that choice." (CR 800.4h)
                self.w4cw3.asks[i].chooser = self.next_seat(q);
            }
        }
        // "If two or more players have to make these choices at the same time, choices are made in APNAP
        // order" (CR 616.1); one player's in the order the creatures went.
        let asks = &self.w4cw3.asks;
        let mut seats = self.apnap();
        let Some(i) = seats.find_map(|q| asks.iter().position(|e| e.chooser == q)) else {
            return false;
        };
        let e = self.w4cw3.asks.remove(i);
        let (chooser, src) = (e.chooser, e.exilers[0].src);
        self.w4cw3.asks.insert(0, e); // the one that's asked about is the first
        self.w4cw3_ask(chooser, src, W4cWant3Ask::WhoseExile);
        true
    }

    /// `W4cWant3Ask::WhoseExile` answered.
    pub(super) fn w4cw3_whose(&mut self, a: Action) {
        if !self.w4cw3.asks.is_empty() {
            let e = self.w4cw3.asks.remove(0);
            let still = self.obj(e.card).zcc == e.zcc;
            let by = match a {
                Action::Pick(src) => e.exilers.iter().find(|x| x.src == src).copied(),
                _ => None,
            };
            if let Some(by) = by {
                if still {
                    // Not the other effect's: no void counter, no link.
                    self.obj_mut(e.card).void_counter = false;
                    self.exiled_with.retain(|x| (x.2, x.3) != (e.card, e.zcc));
                }
                self.w4cw3_exiled_by(by, e.card, e.zcc);
            } else if e.other == Other::Library && still && self.obj(e.card).zone == Zone::Exile {
                let owner = self.obj(e.card).owner;
                self.move_to(e.card, Zone::Library);
                let mut lib = std::mem::take(&mut self.players[owner].library);
                self.rng.shuffle(&mut lib);
                self.players[owner].library = lib;
            }
        }
        if self.decision.is_some() || self.w4cw3_ask_next() {
            return;
        }
        if let Some(q) = self.w4cw3.then.take() {
            self.give_priority(q);
        } else if self.resolving.is_some() {
            self.continue_resolving();
        }
    }

    // ---------------------------------------------------------------- unspent red mana

    fn w4cw3_keeps_red(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|x| self.def_of(x).lp_pb.w4c_want3.keeps_red_mana && !self.lost_abilities(x))
    }

    /// `enter`'s first hook, with the old step still on: red mana with a restriction, which the engine
    /// keeps apart with the turn and step it's for, is for the step that begins (`next`).
    pub(super) fn w4cw3_restricted_red(&mut self, next: Step) {
        let (turn, step) = (self.turn, self.step);
        let now = |t: u32, s: Step| s == step && (t == turn || (next == Step::Untap && t + 1 == turn));
        for q in 0..self.n_players() {
            if !self.w4cw3_keeps_red(q) {
                continue;
            }
            let red = |c: [u32; 5]| [0, 0, 0, c[Color::Red as usize], 0];
            let e = self.creature_color_mana[q];
            let mut creatures = if now(e.1, e.2) { red(e.0) } else { [0; 5] };
            // Food Chain's: any color, for creature spells too.
            let any = self.creature_spell_mana[q];
            if now(any.1, any.2) {
                creatures[Color::Red as usize] += any.0;
                self.creature_spell_mana[q].0 = 0;
            }
            self.creature_color_mana[q] = (creatures, turn, next);
            let e = self.creature_ability_color_mana[q];
            if now(e.1, e.2) {
                self.creature_ability_color_mana[q] = (red(e.0), turn, next);
            }
            let e = self.big_spell_color_mana[q];
            if now(e.1, e.2) {
                self.big_spell_color_mana[q] = (red(e.0), turn, next, e.3);
            }
            let e = self.s13.ability_mana[q];
            if now(e.1, e.2) {
                self.s13.ability_mana[q] = (red(e.0), turn, next);
            }
            for e in &mut self.rmana.pool {
                if e.0 == q && now(e.4, e.5) && e.2[Color::Red as usize] {
                    e.2 = [false, false, false, true, false];
                    (e.4, e.5) = (turn, next);
                }
            }
        }
    }

    /// `enter`'s second hook, before the pools empty: the pools of the players who keep their red mana,
    /// taken out as they'll be (`w4cw3_put_back` returns them). The green mana Omnath keeps stays too;
    /// what would still be lost becomes red (Ozai) or colorless (Kruphix), as `enter` has it.
    pub(super) fn w4cw3_take_red(
        &mut self,
        omnath: &[bool],
        kruphix: &[bool],
        ozai: &[bool],
    ) -> Vec<(PlayerId, Vec<ManaSource>)> {
        let mut out = Vec::new();
        for q in 0..self.n_players() {
            if !self.w4cw3_keeps_red(q) {
                continue;
            }
            let kept = [false, false, false, true, omnath[q]];
            let mut pool = std::mem::take(&mut self.players[q].pool);
            pool.retain_mut(|m| {
                let mut c = m.colors;
                for (a, b) in c.iter_mut().zip(kept) {
                    *a &= b;
                }
                *m = if c != [false; 5] {
                    ManaSource {
                        colors: c,
                        colorless: false,
                    }
                } else if ozai[q] {
                    ManaSource::of(&[Color::Red])
                } else if kruphix[q] {
                    ManaSource {
                        colorless: true,
                        ..ManaSource::default()
                    }
                } else {
                    return false;
                };
                true
            });
            out.push((q, pool));
        }
        out
    }

    pub(super) fn w4cw3_put_back(&mut self, pools: Vec<(PlayerId, Vec<ManaSource>)>) {
        for (q, pool) in pools {
            self.players[q].pool = pool;
        }
    }
}
