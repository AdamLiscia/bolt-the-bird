//! Push 4 core, lane zonecast2: "the next spell you cast this turn has cascade", and more ways to
//! cast or play cards on top of lane E's (game/w3c_e.rs).
//!
//! - **The next spell** ([`W4cZonecast2Effect::NextSpellCascades`]): an entry per resolved ability.
//!   The next matching spell uses up every entry that matches it, each giving it one more cascade
//!   (CR 702.85c), as Yidris's do (game/lp_pb.rs): the granting card's own `When::Never` trigger
//!   with the plain `Effect::Cascade`. A spell cast during a resolution or off cascade counts too
//!   (CR 601.2).
//! - **Ways** ([`W4zc2From`], [`W4zc2Cards`], [`W4zc2While`] and `W3cEWay`'s `free`, `any_color` and
//!   `sacrifice_land`): your hand or the top of your library, one player's graveyard, the cards you
//!   exiled with a fetch counter, or the cards one effect exiled.
//! - **A land played with one of those ways from another player's graveyard** enters under the
//!   control of the player who plays it (CR 110.2a).
//!
//! Every hook in game.rs is behind [`W4cZonecast2State::on`], set once a card with
//! [`W4cZonecast2Ext`] is in the game or one of this lane's effects resolves. The land rule is behind
//! `W3cEState::on` instead, since any of lane E's ways can reach it.

use super::w3c_e::{W3cECards, W3cEFrom, W3cEWay};
use super::*;

/// A card's pieces of this lane ([`crate::card::ManaExt::w4c_zonecast2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cZonecast2Ext {
    /// Turns the lane's hooks on; every card with something of the lane sets it.
    pub on: bool,
    /// The index of the `When::Never` trigger with `Effect::Cascade` that
    /// `W4cZonecast2Effect::NextSpellCascades` gives the next spell.
    pub cascade: Option<usize>,
    /// "You may play an additional land on each of your turns" with at least this many of its own
    /// kind of counters (station's charge counters).
    pub extra_land_at: Option<i32>,
}

/// Which spell "the next spell" is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2Spells {
    Any,
    Creature,
    Noncreature,
}

/// Where a way's cards are (`W3cEFrom::W4zc2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2From {
    /// Your hand or the top of your library.
    HandOrTop,
    /// This player's graveyard.
    GraveyardOf(PlayerId),
    /// Exile: the cards you exiled that have fetch counters on them.
    Fetched,
    /// Exile: the cards one effect exiled together.
    Batch(u32),
}

/// Which cards a way covers (`W3cECards::W4zc2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2Cards {
    /// A land card put into a graveyard from a library this turn.
    LandMilledThisTurn,
    /// A card its owner surveilled this turn: put into the graveyard by surveilling, not otherwise.
    SurveilledThisTurn,
    /// A land card (to play), or a noncreature card (to cast).
    LandOrNoncreature,
}

/// "As long as ..." on a card's own way (`W3cEWhile::W4zc2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2While {
    /// It has at least this many of its own kind of counters.
    SourceKindCounters(i32),
}

/// Lane zonecast2's effects ([`crate::Effect::LaneW4cZonecast2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cZonecast2Effect {
    /// "The next [such] spell you cast this turn has cascade."
    NextSpellCascades(W4zc2Spells),
    /// "You may cast a creature spell from that player's graveyard this turn, and you may spend mana
    /// as though it were mana of any color to cast that spell", the damaged player's.
    CreatureSpellFromDamagedPlayersGraveyard,
    /// "Exile the top card of each player's library and put a fetch counter on each of them. Put a
    /// +1/+1 counter on [the source] for each noncreature card exiled this way."
    FetchTopOfEachLibrary,
    /// "Each opponent exiles the top card of their library. You may cast spells from among those
    /// cards this turn", for life equal to the spell's mana value rather than its mana cost.
    CastOpponentsTopsForLife,
}

/// The next spell this player casts this turn has cascade.
#[derive(Clone, Copy, Debug)]
struct Next {
    player: PlayerId,
    turn: u32,
    spells: W4zc2Spells,
    /// The card whose trigger the cascade is.
    source: ObjId,
}

#[derive(Clone, Debug, Default)]
pub struct W4cZonecast2State {
    pub on: bool,
    next: Vec<Next>,
    /// Surveils being answered (the same decision also asks about cards merely looked at).
    surveilling: u32,
    /// Cards surveilled into a graveyard: (the card, its zone-change count there, the turn).
    surveilled: Vec<(ObjId, u32, u32)>,
    /// Exiled cards with a fetch counter: (the card, its zone-change count, who exiled it).
    fetched: Vec<(ObjId, u32, PlayerId)>,
    /// `W4zc2From::Batch`es: (number, the card, its zone-change count, the turn).
    batches: Vec<(u32, ObjId, u32, u32)>,
    batch_count: u32,
}

/// The cost with mana spent as though it were mana of any color: any mana pays its colored pips; {C}
/// still needs colorless mana.
pub(super) fn any_color_cost(mut cost: ManaCost) -> ManaCost {
    cost.generic +=
        cost.colored.iter().sum::<u8>() + cost.hybrid.iter().sum::<u8>() + cost.twobrid.iter().sum::<u8>();
    cost.colored = [0; 5];
    cost.hybrid = [0; 10];
    cost.twobrid = [0; 5];
    cost
}

impl Game {
    pub(super) fn w4zc2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4zc2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_zonecast2 != W4cZonecast2Ext::default());
    }

    pub(super) fn w4zc2_effect(&mut self, item: &StackItem, e: W4cZonecast2Effect) {
        self.w4zc2.on = true;
        let p = item.controller;
        let src = item.source;
        let turn = self.turn;
        match e {
            W4cZonecast2Effect::NextSpellCascades(spells) => {
                self.w4zc2.next.retain(|e| e.turn == turn);
                self.w4zc2.next.push(Next {
                    player: p,
                    turn,
                    spells,
                    source: src,
                });
            }
            W4cZonecast2Effect::CreatureSpellFromDamagedPlayersGraveyard => {
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::GraveyardOf(self.damaged_player(item))),
                    cards: W3cECards::Creature,
                    any_color: true,
                    ..W3cEWay::NONE
                };
                self.w3ce_give_turn_way(p, way, true);
            }
            W4cZonecast2Effect::FetchTopOfEachLibrary => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let seats: Vec<PlayerId> = self.seats().collect();
                let cards = self.w3ce_exile_tops(&seats);
                let mut noncreature = 0;
                for &c in &cards {
                    let z = self.obj(c).zcc;
                    self.w4zc2.fetched.push((c, z, p));
                    noncreature += !self.def_of(c).types.creature as i32;
                }
                let o = self.obj(src);
                if noncreature > 0 && o.zone == Zone::Battlefield && o.zcc == zcc {
                    self.add_counters(src, noncreature);
                }
            }
            W4cZonecast2Effect::CastOpponentsTopsForLife => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                let cards = self.w3ce_exile_tops(&opponents);
                self.w4zc2.batch_count += 1;
                let n = self.w4zc2.batch_count;
                self.w4zc2.batches.retain(|e| e.3 == turn);
                for c in cards {
                    let z = self.obj(c).zcc;
                    self.w4zc2.batches.push((n, c, z, turn));
                }
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::Batch(n)),
                    alternative: true,
                    life_for_mana: true,
                    ..W3cEWay::NONE
                };
                self.w3ce_give_turn_way(p, way, false);
            }
        }
    }

    // ----- The next spell -----

    /// `p` cast the spell: every "next spell" entry it matches is used up, for one cascade each.
    /// `creature`: whether it was cast as a creature spell.
    pub(super) fn w4zc2_spell_cast(&mut self, p: PlayerId, card: ObjId, creature: bool) {
        let turn = self.turn;
        let next = std::mem::take(&mut self.w4zc2.next);
        for e in next {
            if e.turn != turn {
                continue;
            }
            let matches = e.player == p
                && match e.spells {
                    W4zc2Spells::Any => true,
                    W4zc2Spells::Creature => creature,
                    W4zc2Spells::Noncreature => !creature,
                };
            if !matches {
                self.w4zc2.next.push(e);
                continue;
            }
            let cascade = |x: ObjId| self.def_of(x).mana_ext.w4c_zonecast2.cascade;
            // A copy that has left the battlefield is its own card again: a card with the ability
            // carries the trigger then.
            let source = Some(e.source)
                .filter(|&x| cascade(x).is_some())
                .or_else(|| self.objects.iter().map(|o| o.id).find(|&x| cascade(x).is_some()));
            let Some((source, n)) = source.and_then(|x| Some((x, cascade(x)?))) else {
                continue;
            };
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                ..Game::casting(source, p)
            });
        }
    }

    // ----- Ways -----

    /// The cards where a way of this lane finds them.
    pub(super) fn w4zc2_from(&self, p: PlayerId, from: W4zc2From) -> Vec<ObjId> {
        let there = |c: ObjId, z: u32| self.obj(c).zone == Zone::Exile && self.obj(c).zcc == z;
        match from {
            W4zc2From::HandOrTop => {
                let q = &self.players[p];
                q.hand.iter().chain(q.library.last()).copied().collect()
            }
            W4zc2From::GraveyardOf(q) => self.players[q].graveyard.clone(),
            W4zc2From::Fetched => {
                let mine = self.w4zc2.fetched.iter().filter(|e| e.2 == p);
                mine.filter(|e| there(e.0, e.1)).map(|e| e.0).collect()
            }
            W4zc2From::Batch(n) => {
                let batch = self.w4zc2.batches.iter().filter(|e| e.0 == n);
                batch.filter(|e| there(e.1, e.2)).map(|e| e.1).collect()
            }
        }
    }

    /// Whether the card is one of these.
    pub(super) fn w4zc2_matches(&self, cards: W4zc2Cards, c: ObjId) -> bool {
        let t = self.def_of(c).types;
        let o = self.obj(c);
        match cards {
            W4zc2Cards::LandMilledThisTurn => t.land && o.milled_turn == self.turn,
            W4zc2Cards::SurveilledThisTurn => self.w4zc2.surveilled.contains(&(c, o.zcc, self.turn)),
            W4zc2Cards::LandOrNoncreature => t.land || !t.creature,
        }
    }

    /// Whether the way's "as long as" holds, for the permanent it's printed on.
    pub(super) fn w4zc2_while(&self, while_: W4zc2While, src: Option<ObjId>) -> bool {
        match while_ {
            W4zc2While::SourceKindCounters(n) => src.is_some_and(|x| self.obj(x).kind_counters >= n),
        }
    }

    /// The lands a way's "by sacrificing a land" can take.
    pub(super) fn w4zc2_lands(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.types_of(x).land && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The land the way's cost takes is sacrificed as the spell is paid for. It may have been tapped
    /// for that mana first; if its own mana ability already sacrificed it, the cost can't be paid.
    pub(super) fn w4zc2_sacrifice_land(&mut self, p: PlayerId, land: ObjId) {
        let o = self.obj(land);
        if o.zone != Zone::Battlefield || o.controller != p {
            self.pay_failed = Some(format!("{land:?}, the land to sacrifice, is gone"));
            return;
        }
        self.move_to(land, Zone::Graveyard);
        self.sacrificed(land, p);
    }

    /// The way the card is being cast with lets any color of mana pay for it.
    pub(super) fn w4zc2_any_color(&self, c: ObjId) -> bool {
        self.w3ce_way_on(c).is_some_and(|w| w.any_color)
    }

    /// The open window is the one to cast the top card of a library with a way.
    pub(super) fn w4zc2_library_window(&self) -> bool {
        let top = |&c: &ObjId| self.obj(c).zone == Zone::Library && self.w3ce_way_window(c);
        self.w4zc2.on && self.free_casts.iter().any(top)
    }

    /// The land `p` is playing from another player's graveyard, with a way of lane E's or this
    /// lane's: the player who plays a land controls it (CR 110.2a, 305.1).
    pub(super) fn w4zc2_land_under_you(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        self.w3ce.on
            && o.owner != p
            && o.zone == Zone::Graveyard
            && o.playable.is_some_and(|(q, until)| q == p && until == self.turn)
    }

    /// Additional lands `p` may play each turn from permanents with enough counters.
    pub(super) fn w4zc2_extra_lands(&self, p: PlayerId) -> u8 {
        if !self.w4zc2.on {
            return 0;
        }
        let enough = |x: ObjId| {
            let at = self.def_of(x).mana_ext.w4c_zonecast2.extra_land_at;
            at.is_some_and(|n| self.obj(x).kind_counters >= n) && !self.lost_abilities(x)
        };
        self.permanents(p).filter(|&x| enough(x)).count() as u8
    }

    // ----- Surveil -----

    /// A surveil's cards are about to be asked about.
    pub(super) fn w4zc2_surveil(&mut self) {
        self.w4zc2.surveilling += 1;
    }

    /// One of those cards was answered; `last`: none is left.
    pub(super) fn w4zc2_surveil_answered(&mut self, c: ObjId, last: bool) {
        let turn = self.turn;
        let o = self.obj(c);
        if self.w4zc2.surveilling > 0 && o.zone == Zone::Graveyard {
            let entry = (c, o.zcc, turn);
            self.w4zc2.surveilled.retain(|e| e.2 == turn);
            self.w4zc2.surveilled.push(entry);
        }
        if last {
            self.w4zc2.surveilling = self.w4zc2.surveilling.saturating_sub(1);
        }
    }
}
