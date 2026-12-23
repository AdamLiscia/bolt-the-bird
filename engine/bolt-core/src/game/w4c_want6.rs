//! Push 4 core, lane want6: the pieces fourteen cards still needed.
//!
//! - [`W4cWant6Effect::Sweep`]: "destroy all" and "return all" for groups lane mass has no test for. The
//!   permanents leave together (game/w4c_mass.rs).
//! - "Whenever one or more other creatures you control leave the battlefield without dying" is lane p1's
//!   `W4cP1Event::LeavesWithoutDying` with `W4cP1When::one_or_more`; the event it counts by is here.
//! - [`W4cWant6Effect::ExileReturnNextEnd`]: "return that card at the beginning of the next end step", a
//!   delayed triggered ability on the stack (CR 603.7), and what follows the return.
//! - [`W4cWant6Effect::ExileAttackersOf`]: "that player may search their library for that many basic land
//!   cards" ([`LpPbWhy::W4cWant6MaySearch`]).
//! - `ZonesExt::w4c_want6_top_while_attached`: "as long as this is attached to a creature, you may play
//!   lands and cast spells from the top of your library".
//! - Modes "that haven't been chosen" are remembered with the ability they were chosen for: a permanent
//!   that becomes a copy of a card with another such ability can choose all of its modes. Not by name,
//!   which a copy can keep (Lazav, the Multifarious).
//!
//! Every hook is behind [`W4cWant6State::on`], set only by a card with one of these pieces.

use super::*;

/// The number of the "at the beginning of the next end step" trigger, which no card has: its ability is
/// in `Game::trigger_snapshots`. Listed with the other lanes' numbers; compare it with `==` only.
const RETURN_TRIGGER: usize = (1 << 31) + 2;

/// What a [`W4cWant6Effect::Sweep`] does to which permanents.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant6Sweep {
    /// "Return to their owners' hands all creatures with toughness less than or equal to the number of
    /// Islands you control."
    ReturnToughnessAtMostIslands,
    /// "Destroy all creatures that entered this turn."
    DestroyEnteredThisTurn,
    /// "Destroy all tapped creatures."
    DestroyTapped,
    /// "Destroy all untapped creatures."
    DestroyUntapped,
}

/// What comes with the return of a [`W4cWant6Effect::ExileReturnNextEnd`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant6With {
    /// "If it entered under your control, put a +1/+1 counter on [the source]."
    CounterOnSourceIfYours,
    /// "If it enters as a creature, it enters with an additional +1/+1 counter on it."
    EntersWithCounterIfCreature,
}

/// Lane want6's effects ([`Effect::LaneW4cWant6`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant6Effect {
    Sweep(W4cWant6Sweep),
    /// "Return target permanent to its owner's hand. If you controlled that permanent, draw a card."
    BounceDrawIfYours(u8),
    /// "Destroy target [permanent]. Its controller creates [n] [token]."
    DestroyControllerCreates {
        slot: u8,
        def: usize,
        n: u8,
    },
    /// "Exile target creature, then return it to the battlefield under its owner's control." A token
    /// doesn't come back (CR 111.8). Notes whether it was one of `subtypes` as it left.
    Blink {
        slot: u8,
        subtypes: &'static [&'static str],
    },
    /// "If that creature is a [one of these], draw a card": what a [`W4cWant6Effect::Blink`] of slot 0
    /// brought back or, if it isn't there, what it was as it left (CR 608.2h).
    DrawIfBlinkedIs(&'static [&'static str]),
    /// "Exile target permanent. Return that card to the battlefield under its owner's control at the
    /// beginning of the next end step."
    ExileReturnNextEnd {
        slot: u8,
        with: W4cWant6With,
    },
    /// That return: the card is the trigger's `extra`, its zone-change count in exile the amount.
    Return(W4cWant6With),
    /// `CounterOnSourceIfYours`, once the card is back.
    CounterIfReturnedYours,
    /// "Exile all attacking creatures target player controls. That player may search their library for
    /// that many basic land cards, put those cards onto the battlefield tapped, then shuffle."
    ExileAttackersOf(u8),
    /// "This creature becomes a copy of [target creature].", for good. Nothing happens to a new object the
    /// source has become since (CR 400.7).
    BecomeCopy(u8),
    /// "If your library has no cards in it, you win the game."
    WinIfLibraryEmpty,
    /// "[The source]'s owner shuffles it into their library."
    OwnerShufflesSource,
}

/// A card waiting for the next end step.
#[derive(Clone, Copy, Debug)]
struct Waiting {
    /// The spell or permanent whose effect it was, its zone-change count then, and who controlled it.
    source: ObjId,
    source_zcc: u32,
    controller: PlayerId,
    card: ObjId,
    /// The card's zone-change count in exile.
    zcc: u32,
    with: W4cWant6With,
}

/// Lane want6's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant6State {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// How many events lane p1 has closed: permanents that leave in the same one leave together.
    event: i32,
    waiting: Vec<Waiting>,
    /// Whether the last creature blinked was one of the subtypes asked about, as it left.
    blinked_was: bool,
    /// This card, with the zone-change count it has on the battlefield, gets a +1/+1 counter if it's a
    /// creature as it enters: a clone only once what it copies is chosen (game/w4c_bugs2.rs).
    entering: Option<(ObjId, u32)>,
    /// Modes chosen for a `modes_once_ever` trigger: (source, its zone-change count, mode, the ability's
    /// modes).
    modes: Vec<(ObjId, u32, u8, Vec<Ability>)>,
}

/// The modes of a card's `modes_once_ever` ability.
fn modes_once(d: &CardDef) -> &[Ability] {
    let mut modal = d.triggers.iter().filter(|t| !t.ability.modes.is_empty());
    modal.next().map_or(&[], |t| &t.ability.modes)
}

fn uses_lane(a: &Ability) -> bool {
    let mine = |e: &Effect| matches!(e, Effect::LaneW4cWant6(_));
    a.effects.iter().any(mine) || a.modes.iter().any(|m| m.effects.iter().any(mine))
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cwant6_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cwant6.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            let one_or_more = |w: &When| matches!(w, When::LaneW4cP1(w) if w.one_or_more);
            f.zones.w4c_want6_top_while_attached
                || f.triggers
                    .iter()
                    .any(|t| one_or_more(&t.when) || uses_lane(&t.ability))
                || f.spell.iter().chain(&f.modes).any(uses_lane)
        });
    }

    // ---- "one or more" ----

    /// Lane p1's event is over (`Game::w4cp1_close`).
    pub(super) fn w4cwant6_event_over(&mut self) {
        self.w4cwant6.event = self.w4cwant6.event.wrapping_add(1);
    }

    /// The event under way, the amount of a "one or more" trigger.
    pub(super) fn w4cwant6_event(&self) -> i32 {
        self.w4cwant6.event
    }

    /// Whether `source`'s "one or more" trigger with this ability already triggered in this event. Read
    /// from the waiting triggers, which lane mass's look back copies.
    pub(super) fn w4cwant6_triggered_already(&self, source: ObjId, p: PlayerId, ability: &Ability) -> bool {
        self.triggered.iter().any(|t| {
            t.source == source
                && t.controller == p
                && t.amount == self.w4cwant6.event
                && matches!(t.kind, StackKind::Trigger(_))
                && self.ability_of(t) == ability
        })
    }

    /// "Return all creatures" in two effects, tokens first (`Effect::BounceAllCreatures`), is one event.
    pub(super) fn w4cwant6_same_event(&self, last: Option<Effect>, next: Effect) -> bool {
        let all = |e: Effect| matches!(e, Effect::BounceAllCreatures { .. });
        self.w4cwant6.on && last.is_some_and(all) && all(next)
    }

    // ---- modes that haven't been chosen ----

    /// `source`'s trigger, one that uses each mode once, chose mode `m`.
    pub(super) fn w4cwant6_mode_chosen(&mut self, source: ObjId, m: u8) {
        let (zcc, modes) = (self.obj(source).zcc, modes_once(self.def_of(source)).to_vec());
        self.w4cwant6.modes.push((source, zcc, m, modes));
    }

    /// Whether mode `m`, which `source` has chosen, was chosen for the ability it has now.
    pub(super) fn w4cwant6_mode_of_this_card(&self, source: ObjId, m: u8) -> bool {
        let (zcc, modes) = (self.obj(source).zcc, modes_once(self.def_of(source)));
        let mut noted = self
            .w4cwant6
            .modes
            .iter()
            .filter(|e| (e.0, e.1, e.2) == (source, zcc, m))
            .peekable();
        noted.peek().is_none() || noted.any(|e| e.3 == modes)
    }

    // ---- the top of the library ----

    /// Whether `x`, which `p` controls, lets `p` play lands and cast spells from the top of their library
    /// because it's attached to a creature.
    pub(super) fn w4cwant6_top_cards(&self, x: ObjId) -> bool {
        let Some((host, zcc)) = self.obj(x).attached_to else {
            return false;
        };
        let o = self.obj(host);
        self.def_of(x).zones.w4c_want6_top_while_attached
            && o.zone == Zone::Battlefield
            && o.zcc == zcc
            && self.types_of(host).creature
    }

    // ---- exiled until the next end step ----

    /// The beginning of an end step: every card waiting for one has its delayed trigger (CR 603.7b).
    pub(super) fn w4cwant6_end_step(&mut self) {
        for w in std::mem::take(&mut self.w4cwant6.waiting) {
            if self.has_left(w.controller) {
                continue; // CR 800.4d: it isn't put on the stack
            }
            let effects = vec![
                Effect::LaneW4cWant6(W4cWant6Effect::Return(w.with)),
                Effect::LaneW4cWant6(W4cWant6Effect::CounterIfReturnedYours),
            ];
            let n = if w.with == W4cWant6With::CounterOnSourceIfYours {
                2
            } else {
                1
            };
            let ability = Ability::new(vec![], effects[..n].to_vec());
            let (src, zcc) = (w.source, w.source_zcc);
            let known = |e: &(ObjId, u32, usize, Ability)| (e.0, e.1, e.2) == (src, zcc, RETURN_TRIGGER);
            if !self.trigger_snapshots.iter().any(known) {
                self.trigger_snapshots.push((src, zcc, RETURN_TRIGGER, ability));
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(RETURN_TRIGGER),
                source_zcc: Some(zcc),
                extra: Some(w.card),
                amount: w.zcc as i32,
                ..Game::casting(src, w.controller)
            });
        }
    }

    /// `id` is entering (`Game::zone_triggers`' replacement effects): its additional counter.
    pub(super) fn w4cwant6_entering(&mut self, id: ObjId) {
        if self.w4cwant6.entering == Some((id, self.obj(id).zcc)) {
            self.w4cwant6.entering = None;
            if self.types_of(id).creature {
                self.enter_add_counters(id, 1);
            }
        }
    }

    fn w4cwant6_return(&mut self, item: &StackItem, with: W4cWant6With) {
        let Some(card) = item.extra else { return };
        let o = self.obj(card);
        let (owner, there) = (o.owner, o.zone == Zone::Exile && o.zcc as i32 == item.amount);
        if !there || self.has_left(owner) {
            return;
        }
        // An Aura enters attached to what its owner chooses, or stays (CR 303.4f, 303.4g).
        if self.w4bugs2_returns_as_aura(card, owner) {
            return;
        }
        if with == W4cWant6With::EntersWithCounterIfCreature {
            self.w4cwant6.entering = Some((card, self.obj(card).zcc + 1));
        }
        self.move_to_under(card, owner);
        if !self.w4bugs2_clones.held.iter().any(|h| h.card == card) {
            self.w4cwant6.entering = None; // it has entered, or couldn't
        }
    }

    // ---- effects ----

    fn w4cwant6_sweep(&mut self, item: &StackItem, what: W4cWant6Sweep) {
        let islands = self
            .permanents(item.controller)
            .filter(|&x| self.has_subtype(x, "Island"))
            .count() as i32;
        let set: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature)
            .filter(|&x| match what {
                W4cWant6Sweep::ReturnToughnessAtMostIslands => self.toughness(x) <= islands,
                W4cWant6Sweep::DestroyEnteredThisTurn => self.obj(x).entered_turn == self.turn,
                W4cWant6Sweep::DestroyTapped => self.obj(x).tapped,
                W4cWant6Sweep::DestroyUntapped => !self.obj(x).tapped,
            })
            .collect();
        if what == W4cWant6Sweep::ReturnToughnessAtMostIslands {
            self.w4cmass_leave(set, Zone::Hand);
        } else {
            let doomed = self.w4cmass_not_saved(set, true, false);
            self.w4cmass_leave(doomed, Zone::Graveyard);
        }
    }

    pub(super) fn w4cwant6_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant6Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cWant6Effect::Sweep(what) => self.w4cwant6_sweep(item, what),
            W4cWant6Effect::BounceDrawIfYours(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let yours = self.obj(x).controller == p; // before it left (CR 608.2h)
                    self.move_to(x, Zone::Hand);
                    if yours {
                        self.draw(p);
                    }
                }
            }
            W4cWant6Effect::DestroyControllerCreates { slot, def, n } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let who = Who::Seat(self.obj(x).controller as u8);
                    self.destroy(x);
                    self.run_effect(item, legal, Effect::CreateToken { who, def, n });
                }
            }
            W4cWant6Effect::Blink { slot, subtypes } => {
                self.w4cwant6.blinked_was = false;
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let token = self.is_token(x);
                    self.w4cwant6.blinked_was = subtypes.iter().any(|s| self.has_subtype(x, s));
                    self.move_to(x, Zone::Exile);
                    if !token && self.obj(x).zone != Zone::Battlefield {
                        let owner = self.obj(x).owner;
                        self.move_to_under(x, owner);
                    }
                }
            }
            W4cWant6Effect::DrawIfBlinkedIs(subtypes) => {
                // The object it became: two zone changes later (CR 400.7).
                let Some(&Chosen::Object(x, zcc)) = item.targets.first() else {
                    return;
                };
                let o = self.obj(x);
                let is = if o.zone == Zone::Battlefield && o.zcc == zcc + 2 {
                    subtypes.iter().any(|s| self.has_subtype(x, s))
                } else {
                    self.w4cwant6.blinked_was
                };
                if is {
                    self.draw(p);
                }
            }
            W4cWant6Effect::ExileReturnNextEnd { slot, with } => {
                if let Some(card) = Game::slot_object(item, legal, slot) {
                    let token = self.is_token(card);
                    self.move_to(card, Zone::Exile);
                    if !token && self.obj(card).zone == Zone::Exile {
                        let waiting = Waiting {
                            source: src,
                            source_zcc: item.source_zcc.unwrap_or(self.obj(src).zcc),
                            controller: p,
                            card,
                            zcc: self.obj(card).zcc,
                            with,
                        };
                        self.w4cwant6.waiting.push(waiting);
                    }
                }
            }
            W4cWant6Effect::Return(with) => self.w4cwant6_return(item, with),
            W4cWant6Effect::CounterIfReturnedYours => {
                let Some(card) = item.extra else { return };
                let o = self.obj(card);
                let back = o.zone == Zone::Battlefield && o.zcc as i32 == item.amount + 1;
                let here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
                if back && here && o.controller == p {
                    self.add_counters(src, 1);
                }
            }
            W4cWant6Effect::ExileAttackersOf(slot) => {
                let Some(&Chosen::Player(q)) = item.targets.get(slot as usize) else {
                    return;
                };
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let theirs: Vec<(ObjId, u32)> = attackers
                    .into_iter()
                    .filter(|&a| self.obj(a).zone == Zone::Battlefield && self.obj(a).controller == q)
                    .map(|a| (a, self.obj(a).zcc))
                    .collect();
                self.w4cmass_leave(theirs.iter().map(|e| e.0).collect(), Zone::Exile);
                // Wherever they went instead of exile, they count.
                let n = theirs.iter().filter(|e| self.obj(e.0).zcc != e.1).count();
                let why = LpPbWhy::W4cWant6MaySearch(n.min(u8::MAX as usize) as u8);
                self.ask(
                    q,
                    Decision::LpPbAsk {
                        source: src,
                        player: q,
                        why,
                    },
                );
            }
            W4cWant6Effect::BecomeCopy(slot) => {
                if self.still_same_source(item) {
                    self.source_becomes_copy_of_slot(item, legal, slot, false);
                }
            }
            W4cWant6Effect::WinIfLibraryEmpty => {
                if self.players[p].library.is_empty() {
                    self.win_game(p);
                }
            }
            W4cWant6Effect::OwnerShufflesSource => {
                let owner = self.obj(src).owner;
                if self.is_over() || self.has_left(owner) {
                    return;
                }
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.move_to(src, Zone::Library);
                }
                self.shuffle_library(owner); // even if it isn't there any more (CR 701.24c)
            }
        }
    }

    /// `LpPbWhy::W4cWant6MaySearch(n)` answered by `q`.
    pub(super) fn w4cwant6_may_search(&mut self, q: PlayerId, n: u8, yes: bool) {
        if !yes {
            return; // no search, no shuffle
        }
        if n == 0 {
            self.shuffle_library(q);
            return;
        }
        self.ask(q, Decision::BasicsTappedUpTo { left: n, next: None });
    }
}
