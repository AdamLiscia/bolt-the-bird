//! Push 5 core, lane meta5: counts, branches and a few reveal/look effects for parked Standard and
//! Modern meta cards. Nothing here is read by a card that doesn't opt in, so no existing card or
//! game changes; every choice is the player's, through decisions that already exist.
//!
//! - **Counts** ([`W3cACount::W5cMeta5`] with [`W5cMeta5Count`]), usable by every lane-A count
//!   user (damage, draw, tokens, counters, pump, statics, `cda`, enters-with counters):
//!   - `Domain`: the basic land types among lands they control (CR 305.6, "domain");
//!   - `Sacrificed`: permanents they've sacrificed this turn;
//!   - `CreaturesLeft`: creatures that left the battlefield under their control this turn;
//!   - `Milled`: cards put into their graveyard from their library this turn (by owner);
//!   - `LostLife`: how many of those players lost life this turn ("for each opponent who lost life
//!     this turn");
//!   - `DiscardedThisWay`: cards they discarded during this resolution ("for each nonland card
//!     discarded this way");
//!   - `PowerOfTwo` (2^X) and `PerEvery` ("for every seven cards": the count divided, rounded down).
//!
//!   The history counts are kept only in games with a card whose [`W5cMeta5Ext::tracks`] is set
//!   (`W5cMeta5State::on`), from the moment the card is added to the game (decks: the start).
//! - **Branches on resolution** ([`W5cMeta5Effect::If`]): "If [cond], A. Otherwise B." The branch is
//!   pushed to the front of the resolving ability's remaining effects (as lane B's). Conditions
//!   ([`W5cMeta5Cond`]): bargained, delirium, a count at least N, the target's mana value at most a
//!   count, you control the target, the target has keywords, all of several.
//! - **Intervening "if"** ([`Condition::W5cMeta5`] with [`W5cMeta5If`]): a count at least N, checked
//!   as it triggers and again on resolution (CR 603.4).
//! - **Look at the top X** ([`W5cMeta5Effect::LookAtTop`]): `Effect::LookAtTop` with X a count taken
//!   as it resolves; with [`LookRest::W5cMeta5BottomRandomTakeOne`] / `TakeTwo` ("Put one (two) of
//!   those cards into your hand and the rest on the bottom of your library in a random order").
//! - **"The first / second / third time this ability has resolved this turn"**
//!   ([`W5cMeta5Effect::Nth`]): counted per object (a permanent that leaves and returns is a new
//!   object, CR 400.7).
//! - **Reveal until** ([`W5cMeta5Effect::RevealUntil`]): Madcap Experiment and Goblin Charbelcher.
//! - **Exile until a total mana value** ([`W5cMeta5Effect::OpponentsExileUntilManaValue`]).
//! - **A target's mana value at most a count** ([`W5cMeta5Target`] on `Filter::w5c_meta5`): a target
//!   restriction, so checked as the target is chosen and again on resolution (CR 608.2b).
//! - **Ensnaring Bridge** ([`W5cMeta5Ext::bridge`]): "Creatures with power greater than the number
//!   of cards in your hand can't attack."

use super::*;
use crate::game::w3c_a::W3cACount;

/// The lane's text on a card (`LpPbExt::w5c_meta5`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cMeta5Ext {
    /// The card uses a history count (`Sacrificed`, `CreaturesLeft`, `Milled`, `DiscardedThisWay`):
    /// games with it keep that history.
    pub tracks: bool,
    /// "Creatures with power greater than the number of cards in your hand can't attack."
    pub bridge: bool,
    /// "{T}: Add [one of these colors]. Activate only if this land entered this turn or if you
    /// control a basic land." (with its `mana` {C}; game.rs's mana sources).
    pub colors_if_new_or_basic: [bool; 5],
}

/// The lane's counts ([`W3cACount::W5cMeta5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta5Count {
    /// Domain: the basic land types among lands they control.
    Domain(W3cAWho),
    /// Permanents they've sacrificed this turn.
    Sacrificed(W3cAWho),
    /// Creatures that left the battlefield under their control this turn.
    CreaturesLeft(W3cAWho),
    /// Cards put into their graveyard from their library this turn.
    Milled(W3cAWho),
    /// How many of these players lost life this turn.
    LostLife(W3cAWho),
    /// Cards they discarded during this resolution (`nonland`: nonland cards only).
    DiscardedThisWay { who: W3cAWho, nonland: bool },
    /// 2 to the power of the count (2⁰ = 1).
    PowerOfTwo(&'static W3cACount),
    /// "For every N": the count divided by N, rounded down.
    PerEvery(i32, &'static W3cACount),
    /// 1 if the count is 0, else 0 ("each opponent who didn't discard a nonland card this way").
    Zero(&'static W3cACount),
}

use crate::game::w3c_a::W3cAWho;

/// A condition of [`W5cMeta5Effect::If`], read as the branch is reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta5Cond {
    /// "If this spell was bargained" (bargain's sacrifice is the spell's `extra`).
    Bargained,
    /// Delirium: four or more card types among cards in your graveyard.
    Delirium,
    /// The count is at least N.
    CountAtLeast(&'static W3cACount, i32),
    /// The object in target slot `.0` (a legal target) has mana value at most the count.
    SlotManaValueAtMost(u8, &'static W3cACount),
    /// You control the object in target slot `.0` (a legal target, as it is now).
    YouControlSlot(u8),
    /// The object in target slot `.0` (a legal target) has all of these keywords.
    SlotHasKeywords(u8, Keywords),
    /// Every one of these.
    All(&'static [W5cMeta5Cond]),
}

/// An intervening "if" ([`Condition::W5cMeta5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta5If {
    /// The count (for the source and its controller) is at least N.
    CountAtLeast(&'static W3cACount, i32),
    /// Delirium: four or more card types among cards in the controller's graveyard.
    Delirium,
}

/// What [`W5cMeta5Effect::RevealUntil`] reveals until, and does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta5Reveal {
    /// Madcap Experiment: until an artifact card; it goes onto the battlefield, the rest on the
    /// bottom in a random order; the source deals you damage equal to the cards revealed.
    ArtifactToBattlefield,
    /// Goblin Charbelcher: until a land card; the source deals damage equal to the nonland cards
    /// revealed to the target in slot 0, double if the land is a Mountain; then all of them on the
    /// bottom in the order you choose.
    LandDamage,
}

/// A target restriction (`Filter::w5c_meta5`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cMeta5Target {
    #[default]
    None,
    /// Mana value at most the count, for the ability's controller ("X or less, where X is the
    /// number of Faeries you control").
    MvAtMost(&'static W3cACount),
    /// Mana value at most the number of cards in its controller's graveyard.
    MvAtMostItsControllersGraveyard,
    /// "Target creature, planeswalker, or Vehicle": a noncreature artifact must be a Vehicle.
    CreaturePlaneswalkerOrVehicle,
}

/// The lane's effects ([`Effect::LaneW5cMeta5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta5Effect {
    /// "If `cond`, `then`. Otherwise, `otherwise`."
    If {
        cond: &'static W5cMeta5Cond,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// `Effect::LookAtTop` with the number of cards a count taken as it resolves.
    LookAtTop {
        count: &'static W3cACount,
        pick: Pick,
        to: LookTo,
        rest: LookRest,
    },
    /// The Nth time this ability of this object has resolved this turn runs `then[N - 1]` (nothing
    /// past the end).
    Nth(&'static [&'static [Effect]]),
    RevealUntil(W5cMeta5Reveal),
    /// "Each opponent exiles cards from the top of their library until that player has exiled
    /// cards with total mana value N or greater."
    OpponentsExileUntilManaValue(u32),
    /// `Effect::Search` for up to a count of cards, taken as it resolves ("search your library for
    /// up to that many land cards").
    SearchN {
        count: &'static W3cACount,
        what: SearchFor,
        to: SearchTo,
    },
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMeta5State {
    /// A card with `W5cMeta5Ext::tracks` is in the game: the history below is kept.
    pub on: bool,
    /// A card with `W5cMeta5Ext::bridge` is in the game.
    pub bridge: bool,
    /// Permanents sacrificed: (turn, how many) per player.
    pub sacrificed: Seats<(u32, i32)>,
    /// Creatures that left the battlefield under their control: (turn, how many) per player.
    pub creatures_left: Seats<(u32, i32)>,
    /// Creatures leaving the battlefield right now (last-known types, read on the move).
    pub left_creatures: Vec<ObjId>,
    /// Cards put into their graveyard from their library: (turn, how many) per owner.
    pub milled: Seats<(u32, i32)>,
    /// Discards during a resolution: (resolution, turn, owner, nonland).
    pub discards: Vec<(u32, u32, PlayerId, bool)>,
    /// `Nth` resolutions: (source, its zone-change count, turn, times).
    pub nth: Vec<(ObjId, u32, u32, u32)>,
}

/// Adds one to a (turn, count) tally for `turn`.
fn bump(tally: &mut (u32, i32), turn: u32) {
    *tally = (turn, if tally.0 == turn { tally.1 + 1 } else { 1 });
}

impl Game {
    pub(super) fn w5cm5_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w5cm5.on |= f.lp_pb.w5c_meta5.tracks;
            self.w5cm5.bridge |= f.lp_pb.w5c_meta5.bridge;
        }
    }

    fn w5cm5_tally(&self, t: (u32, i32)) -> i32 {
        if t.0 == self.turn {
            t.1
        } else {
            0
        }
    }

    /// A count of [`W5cMeta5Count`] for player `q` (`Domain`, `PowerOfTwo` and `PerEvery` are taken
    /// in game/w3c_a.rs).
    pub(super) fn w5cm5_count_for(&self, k: W5cMeta5Count, q: PlayerId) -> i32 {
        match k {
            W5cMeta5Count::Domain(_) => self.lppa_domain(q) as i32,
            W5cMeta5Count::Sacrificed(_) => self.w5cm5_tally(self.w5cm5.sacrificed[q]),
            W5cMeta5Count::CreaturesLeft(_) => self.w5cm5_tally(self.w5cm5.creatures_left[q]),
            W5cMeta5Count::Milled(_) => self.w5cm5_tally(self.w5cm5.milled[q]),
            W5cMeta5Count::LostLife(_) => i32::from(self.life_lost_now(q) > 0),
            W5cMeta5Count::DiscardedThisWay { nonland, .. } => {
                let now = (self.resolutions_this_turn, self.turn);
                self.w5cm5
                    .discards
                    .iter()
                    .filter(|d| (d.0, d.1) == now && d.2 == q && (d.3 || !nonland))
                    .count() as i32
            }
            W5cMeta5Count::PowerOfTwo(_) | W5cMeta5Count::PerEvery(..) | W5cMeta5Count::Zero(_) => 0,
        }
    }

    /// `p` sacrificed a permanent (`Game::sacrificed`).
    pub(super) fn w5cm5_sacrificed(&mut self, p: PlayerId) {
        let turn = self.turn;
        bump(&mut self.w5cm5.sacrificed[p], turn);
    }

    /// `id` is about to leave the battlefield (`Game::move_to`): remember whether it was a
    /// creature there (a crewed Vehicle or an animated land is one only on the battlefield).
    pub(super) fn w5cm5_leaving(&mut self, id: ObjId) {
        self.w5cm5.left_creatures.retain(|&x| x != id);
        if self.types_of(id).creature {
            self.w5cm5.left_creatures.push(id);
        }
    }

    /// `id` moved from `from` to `to` (`Game::zone_triggers_once`).
    pub(super) fn w5cm5_moved(&mut self, id: ObjId, from: Zone, to: Zone, last_controller: PlayerId) {
        let turn = self.turn;
        if from == Zone::Battlefield && to != Zone::Battlefield {
            // Last-known information: its types as it last existed on the battlefield.
            let was = self.w5cm5.left_creatures.iter().position(|&x| x == id);
            if let Some(i) = was {
                self.w5cm5.left_creatures.swap_remove(i);
                bump(&mut self.w5cm5.creatures_left[last_controller], turn);
            }
        }
        if from == Zone::Library && to == Zone::Graveyard {
            let owner = self.obj(id).owner;
            bump(&mut self.w5cm5.milled[owner], turn);
        }
    }

    /// `id` was taken into a hand from among cards milled this way (the `GraveyardElseCounter`
    /// look-and-mill recipe moves it straight from the library, but it was milled first).
    pub(super) fn w5cm5_milled_taken(&mut self, id: ObjId) {
        let turn = self.turn;
        let owner = self.obj(id).owner;
        bump(&mut self.w5cm5.milled[owner], turn);
    }

    /// `owner` discarded `id` (`Game::zone_triggers_once`): kept for this resolution's
    /// `DiscardedThisWay`.
    pub(super) fn w5cm5_discarded(&mut self, id: ObjId, owner: PlayerId) {
        if self.resolving.is_none() {
            return;
        }
        let now = (self.resolutions_this_turn, self.turn);
        self.w5cm5.discards.retain(|d| (d.0, d.1) == now);
        let nonland = !self.def_of(id).types.land;
        self.w5cm5.discards.push((now.0, now.1, owner, nonland));
    }

    /// Ensnaring Bridge: `id` has power greater than the hand of a player whose Bridge is on the
    /// battlefield.
    pub(super) fn w5cm5_bridged(&self, id: ObjId) -> bool {
        let power = self.power(id);
        self.battlefield.iter().any(|&b| {
            self.def_of(b).lp_pb.w5c_meta5.bridge
                && !self.lost_abilities(b)
                && power > self.players[self.obj(b).controller].hand.len() as i32
        })
    }

    /// Gleaming Bastion's mana (`W5cMeta5Ext::colors_if_new_or_basic`): {C}, and its colors if it
    /// entered this turn or `p` controls a basic land; `None` for any other permanent.
    pub(super) fn w5cm5_mana(&self, p: PlayerId, id: ObjId) -> Option<ManaSource> {
        let colors = self.def_of(id).lp_pb.w5c_meta5.colors_if_new_or_basic;
        if colors == [false; 5] {
            return None;
        }
        let basic = self
            .permanents(p)
            .any(|x| self.types_of(x).land && self.types_of(x).basic);
        let mut m = ManaSource {
            colorless: true,
            ..ManaSource::default()
        };
        if self.obj(id).entered_turn == self.turn || basic {
            m.colors = colors;
        }
        Some(m)
    }

    /// The mana value of `id` (a spell's X included).
    fn w5cm5_mv(&self, id: ObjId) -> i32 {
        self.w3ca_mv(id)
    }

    /// `Filter::w5c_meta5` for target `t` of `item`.
    pub(super) fn w5cm5_slot_ok(&self, item: &StackItem, f: &Filter, t: Target) -> bool {
        let Target::Object(x) = t else {
            return true;
        };
        match f.w5c_meta5 {
            W5cMeta5Target::None => true,
            W5cMeta5Target::MvAtMost(c) => {
                let legal = vec![true; item.targets.len()];
                self.w5cm5_mv(x) <= self.w3ca_count_w5cm5(*c, item, &legal)
            }
            W5cMeta5Target::MvAtMostItsControllersGraveyard => {
                let q = self.obj(x).controller;
                self.w5cm5_mv(x) <= self.players[q].graveyard.len() as i32
            }
            W5cMeta5Target::CreaturePlaneswalkerOrVehicle => {
                let t = self.types_of(x);
                t.creature || t.planeswalker || self.has_subtype(x, "Vehicle")
            }
        }
    }

    /// [`Condition::W5cMeta5`] for `source` and its controller.
    pub(super) fn w5cm5_condition(&self, c: W5cMeta5If, controller: PlayerId, source: ObjId) -> bool {
        match c {
            W5cMeta5If::CountAtLeast(k, n) => self.w3ca_count_source(*k, controller, source) >= n,
            W5cMeta5If::Delirium => self.graveyard_card_types(controller) >= 4,
        }
    }

    fn w5cm5_holds(&self, item: &StackItem, legal: &[bool], cond: &W5cMeta5Cond) -> bool {
        let p = item.controller;
        match cond {
            W5cMeta5Cond::Bargained => item.extra.is_some(),
            W5cMeta5Cond::Delirium => self.graveyard_card_types(p) >= 4,
            W5cMeta5Cond::CountAtLeast(c, n) => self.w3ca_count_w5cm5(**c, item, legal) >= *n,
            W5cMeta5Cond::SlotManaValueAtMost(s, c) => Game::slot_object(item, legal, *s)
                .is_some_and(|id| self.w5cm5_mv(id) <= self.w3ca_count_w5cm5(**c, item, legal)),
            W5cMeta5Cond::YouControlSlot(s) => {
                Game::slot_object(item, legal, *s).is_some_and(|id| self.obj(id).controller == p)
            }
            W5cMeta5Cond::SlotHasKeywords(s, k) => {
                Game::slot_object(item, legal, *s).is_some_and(|id| self.keywords(id).has(*k))
            }
            W5cMeta5Cond::All(cs) => cs.iter().all(|c| self.w5cm5_holds(item, legal, c)),
        }
    }

    /// Runs `effects` next, in order, before the rest of the resolving ability.
    fn w5cm5_push(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    pub(super) fn w5cm5_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMeta5Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W5cMeta5Effect::If {
                cond,
                then,
                otherwise,
            } => {
                let branch = if self.w5cm5_holds(item, legal, cond) {
                    then
                } else {
                    otherwise
                };
                self.w5cm5_push(branch);
            }
            W5cMeta5Effect::LookAtTop {
                count,
                pick,
                to,
                rest,
            } => {
                let n = self.w3ca_count_w5cm5(*count, item, legal).max(0) as usize;
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(n).copied().collect();
                if !cards.is_empty() {
                    self.ask(
                        p,
                        Decision::LookPick {
                            cards,
                            pick,
                            to,
                            rest: Some(rest),
                        },
                    );
                }
            }
            W5cMeta5Effect::Nth(branches) => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let turn = self.turn;
                self.w5cm5.nth.retain(|e| e.2 == turn);
                let times = match self.w5cm5.nth.iter_mut().find(|e| e.0 == src && e.1 == zcc) {
                    Some(e) => {
                        e.3 += 1;
                        e.3
                    }
                    None => {
                        self.w5cm5.nth.push((src, zcc, turn, 1));
                        1
                    }
                };
                if let Some(&b) = branches.get(times as usize - 1) {
                    self.w5cm5_push(b);
                }
            }
            W5cMeta5Effect::RevealUntil(what) => self.w5cm5_reveal_until(item, legal, what),
            W5cMeta5Effect::SearchN { count, what, to } => {
                let n = self.w3ca_count_w5cm5(*count, item, legal).clamp(0, 255) as u8;
                if n > 0 {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::Search {
                            what,
                            to,
                            n,
                            kicked_n: None,
                        });
                    }
                }
            }
            W5cMeta5Effect::OpponentsExileUntilManaValue(total) => {
                for q in self.opponents(p).collect::<Vec<_>>() {
                    let mut sum = 0u32;
                    while sum < total {
                        let Some(&c) = self.players[q].library.last() else {
                            break;
                        };
                        sum += self.def_of(c).cost.mana_value();
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone != Zone::Exile {
                            break; // replaced: nothing more is exiled this way
                        }
                    }
                }
            }
        }
    }

    fn w5cm5_reveal_until(&mut self, item: &StackItem, legal: &[bool], what: W5cMeta5Reveal) {
        let p = item.controller;
        let src = item.source;
        let lib = &self.players[p].library;
        let mut revealed: Vec<ObjId> = Vec::new();
        let mut hit = None;
        for &c in lib.iter().rev() {
            revealed.push(c);
            let t = self.def_of(c).types;
            let stop = match what {
                W5cMeta5Reveal::ArtifactToBattlefield => t.artifact,
                W5cMeta5Reveal::LandDamage => t.land,
            };
            if stop {
                hit = Some(c);
                break;
            }
        }
        match what {
            W5cMeta5Reveal::ArtifactToBattlefield => {
                let n = revealed.len() as i32;
                let mut rest: Vec<ObjId> = revealed.into_iter().filter(|&c| Some(c) != hit).collect();
                if let Some(c) = hit {
                    self.move_to(c, Zone::Battlefield);
                }
                self.rng.shuffle(&mut rest);
                let lib = &mut self.players[p].library;
                lib.retain(|x| !rest.contains(x));
                for c in rest {
                    lib.insert(0, c);
                }
                if n > 0 {
                    self.deal_damage(src, Target::Player(p), n);
                }
            }
            W5cMeta5Reveal::LandDamage => {
                let nonland = revealed.len() as i32 - i32::from(hit.is_some());
                let mountain = hit.is_some_and(|c| self.has_subtype(c, "Mountain"));
                let n = if mountain { nonland * 2 } else { nonland };
                let target = match item.targets.first() {
                    Some(&Chosen::Object(id, _)) if legal.first().copied().unwrap_or(false) => {
                        Some(Target::Object(id))
                    }
                    Some(&Chosen::Player(q)) if legal.first().copied().unwrap_or(false) => {
                        Some(Target::Player(q))
                    }
                    _ => None,
                };
                if let (Some(t), true) = (target, n > 0) {
                    self.deal_damage(src, t, n);
                }
                let still: Vec<ObjId> = revealed
                    .into_iter()
                    .filter(|&c| self.players[p].library.contains(&c))
                    .collect();
                self.bottom_in_order(p, still);
            }
        }
    }
}
