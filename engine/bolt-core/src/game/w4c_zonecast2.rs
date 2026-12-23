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
//! - **Casts during a resolution** ([`Open`]), where lane E's `CastNow` doesn't reach: a card in a
//!   hand, the top of a library, or one card for each player; paid for with energy or a fixed cost;
//!   and what the ability does once its player has cast the card or not.
//! - **Permissions**: cards playable during any turn their holder attacked with a commander
//!   (Neriv); an attacking player's top card (Cunning Rhetoric); a card its owner chose from their
//!   hand (Fiend of the Shadows). Each stays with the player it was given to.
//! - **A land played with one of those ways from another player's graveyard** enters under the
//!   control of the player who plays it (CR 110.2a).
//!
//! Every hook in game.rs is behind [`W4cZonecast2State::on`], set once a card with
//! [`W4cZonecast2Ext`] is in the game or one of this lane's effects resolves. The land rule is behind
//! `W3cEState::on` instead, since any of lane E's ways can reach it.

use super::w3c_e::{W3cECards, W3cEFrom, W3cEMana, W3cEPlay, W3cEUntil, W3cEWay};
use super::*;
use crate::effect::{W3cCEffect, W3cSpell, W3cTimes, Who};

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
    /// The index of the `When::Never` trigger that goes off "whenever an opponent attacks you and/or
    /// one or more planeswalkers you control": once for each such declaration, about that opponent.
    pub attacked: Option<usize>,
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

/// What `LpPbWhy::W4cZonecast2` asks: `Pick` the card to exile. Never optional.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2Why {
    /// An instant or sorcery card in this player's graveyard (Summon: Esper Valigarmanda).
    ExileFromGraveyard(PlayerId),
    /// A card in the asked player's own hand, which the ability's controller may then play (Fiend of
    /// the Shadows).
    ExileFromHand,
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
    /// "If X is [this] or more, you may cast a [subtype] spell from your hand without paying its mana
    /// cost."
    CastFromHandFreeIfX { at_least: u8, sub: &'static str },
    /// "Exile an instant or sorcery card from each graveyard", with the source.
    ExileInstantOrSorceryFromEachGraveyard,
    /// "If you cast it from your hand, exile cards from the top of your library until you exile a
    /// nonland card. You may cast that card by paying an amount of {E} equal to its mana value rather
    /// than paying its mana cost."
    ExileUntilNonlandCastForEnergy,
    /// "Exile [the graveyard card in this slot]. If you do, copy it. You may cast the copy by paying
    /// {N} rather than paying its mana cost."
    ExileCastCopyFor { slot: u8, generic: u8 },
    /// "Exile cards from the top of your library until you exile a nonland card. You may cast the
    /// exiled card without paying its mana cost if it's a spell with mana value less than or equal to
    /// [the source's] power. Put the exiled cards not cast this way on the bottom of your library in a
    /// random order."
    ExileUntilNonlandFreeUpToPower,
    /// "Each player mills that many cards. For each player, you may cast a card that player milled this
    /// way without paying its mana cost."
    EachPlayerMillsCastOneOfEach,
    /// "Reveal the top card of your library. You may play that card without paying its mana cost. If you
    /// don't, exile it."
    PlayTopFreeOrExile,
    /// "[The player in this slot] may cast a spell from their hand without paying its mana cost. If they
    /// do, you copy that spell. You may choose new targets for the copy. If they don't, you draw a
    /// card."
    TargetCastsFreeYouCopyOrDraw { slot: u8 },
    /// "Exile a number of cards from the top of your library equal to the number of differently named
    /// tokens you control. During any turn you attacked with a commander, you may play those cards."
    ExilePerTokenNamePlayOnCommanderTurns,
    /// "Exile the top card of that player's library. You may play that card for as long as it remains
    /// exiled, and you may spend mana as though it were mana of any color to cast it."
    ExileThatPlayersTopToPlay,
    /// "That player exiles a card from their hand. You may play that card for as long as it remains
    /// exiled", the damaged player.
    DamagedPlayerExilesFromHandToPlay,
}

/// A window to cast or play cards as this lane's ability resolves. It uses the engine's free-cast
/// window (`Pending::FreeCast`), where `Action::PassPriority` is "don't".
#[derive(Clone, Debug)]
struct Open {
    player: PlayerId,
    /// Each with its zone-change count.
    cards: Vec<(ObjId, u32)>,
    kind: Kind,
    /// The cards cast so far.
    cast: Vec<ObjId>,
}

#[derive(Clone, Debug)]
enum Kind {
    Plain,
    /// The spell costs energy equal to its mana value.
    Energy,
    /// The top card of a library, lands too; exiled if it isn't played.
    PlayOrExile,
    /// One card for each player: whose each card is, as `Open::cards`.
    OnePerPlayer(Vec<PlayerId>),
    /// The ability's controller copies the spell, or draws a card if none was cast.
    CopyOrDraw(Box<StackItem>),
}

/// A choice being made (`LpPbWhy::W4cZonecast2`).
#[derive(Clone, Debug)]
enum Ask {
    /// The graveyards still to choose from, and the cards chosen: all are exiled together.
    EachGraveyard {
        player: PlayerId,
        source: (ObjId, u32),
        left: Vec<PlayerId>,
        picked: Vec<ObjId>,
    },
    /// Who may play the card.
    FromHand { taker: PlayerId },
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
    open: Option<Open>,
    ask: Option<Ask>,
    /// Spells of the lane's cards cast from hand: (the card, its zone-change count as the permanent).
    from_hand: Vec<(ObjId, u32)>,
    /// Copies of cards that cost this much generic mana rather than their mana cost.
    priced: Vec<(ObjId, u8)>,
    /// Who last attacked with a commander, and the turn.
    commander_attack: Option<(PlayerId, u32)>,
    /// Cards playable during turns this player attacked with a commander, with their zone-change
    /// counts in exile.
    vanguard: Vec<(ObjId, u32, PlayerId)>,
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

    pub(super) fn w4zc2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cZonecast2Effect) {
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
            W4cZonecast2Effect::CastFromHandFreeIfX { at_least, sub } => {
                if item.x >= at_least {
                    let mut cards = self.w4zc2_nonland(&self.players[p].hand);
                    cards.retain(|&c| self.has_subtype(c, sub));
                    self.w4zc2_open(p, cards, true, Kind::Plain);
                }
            }
            W4cZonecast2Effect::ExileInstantOrSorceryFromEachGraveyard => {
                self.w3ce.on = true;
                let n = self.n_players();
                let all: Vec<PlayerId> = self.seats().collect();
                self.w4zc2.ask = Some(Ask::EachGraveyard {
                    player: p,
                    source: (src, item.source_zcc.unwrap_or(self.obj(src).zcc)),
                    left: (0..n).map(|k| (p + k) % n).filter(|q| all.contains(q)).collect(),
                    picked: Vec::new(),
                });
                self.w4zc2_next_graveyard();
            }
            W4cZonecast2Effect::ExileUntilNonlandCastForEnergy => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                if !self.w4zc2.from_hand.contains(&(src, zcc)) {
                    return;
                }
                let (_, card) = self.w3ce_exile_until_nonland(p);
                let cards = card.into_iter().collect();
                self.w4zc2_open(p, cards, true, Kind::Energy);
            }
            W4cZonecast2Effect::ExileCastCopyFor { slot, generic } => {
                let card = Game::slot_object(item, legal, slot);
                let Some(card) = card.filter(|&c| self.obj(c).zone == Zone::Graveyard) else {
                    return;
                };
                self.move_to(card, Zone::Exile);
                if self.obj(card).zone != Zone::Exile {
                    return; // "If you do"
                }
                let def = self.obj(card).def;
                let copy = self.add_card(p, def, Zone::Exile);
                self.obj_mut(copy).card_copy = true;
                self.w4zc2.priced = vec![(copy, generic)];
                self.w4zc2_open(p, vec![copy], true, Kind::Plain);
            }
            W4cZonecast2Effect::ExileUntilNonlandFreeUpToPower => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let o = self.obj(src);
                let power = if o.zone == Zone::Battlefield && o.zcc == zcc {
                    self.power(src)
                } else {
                    o.last_power
                };
                let (exiled, card) = self.w3ce_exile_until_nonland(p);
                let mut cards: Vec<ObjId> = card.into_iter().collect();
                cards.retain(|&c| self.def_of(c).cost.mana_value() as i32 <= power);
                self.w3ce_offer(p, (src, zcc), cards, exiled);
            }
            W4cZonecast2Effect::EachPlayerMillsCastOneOfEach => {
                let (mut cards, mut whose) = (Vec::new(), Vec::new());
                let seats: Vec<PlayerId> = self.seats().collect();
                for q in seats {
                    let milled = self.mill(q, item.amount.max(0) as usize);
                    for c in self.w4zc2_nonland(&milled) {
                        // A public zone it went to instead counts too (CR 400.7j).
                        if matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) {
                            cards.push(c);
                            whose.push(q);
                        }
                    }
                }
                self.w4zc2_open(p, cards, false, Kind::OnePerPlayer(whose));
            }
            W4cZonecast2Effect::PlayTopFreeOrExile => {
                let top = self.players[p].library.last().copied();
                self.w4zc2_open(p, top.into_iter().collect(), true, Kind::PlayOrExile);
            }
            W4cZonecast2Effect::TargetCastsFreeYouCopyOrDraw { slot } => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let cards = self.w4zc2_nonland(&self.players[q].hand);
                if cards.is_empty() {
                    let draw = Effect::Draw { who: Who::You, n: 1 };
                    return self.run_effect(item, legal, draw);
                }
                self.w4zc2_open(q, cards, true, Kind::CopyOrDraw(Box::new(item.clone())));
            }
            W4cZonecast2Effect::ExilePerTokenNamePlayOnCommanderTurns => {
                let mut names: Vec<&str> = self
                    .permanents(p)
                    .filter(|&x| self.is_token(x))
                    .map(|x| self.def_of(x).name.as_str())
                    .collect();
                names.sort_unstable();
                names.dedup();
                let n = names.len();
                let cards = self.w3ce_exile_tops(&vec![p; n]);
                for &c in &cards {
                    let zcc = self.obj(c).zcc;
                    self.w4zc2.vanguard.push((c, zcc, p));
                }
                if self.w4zc2.commander_attack == Some((p, turn)) {
                    self.w3ce_allow(p, &cards, W3cEPlay::play(W3cEUntil::EndOfTurn));
                }
            }
            W4cZonecast2Effect::ExileThatPlayersTopToPlay => {
                let q = item.about.unwrap_or(self.active);
                let cards = self.w3ce_exile_tops(&[q]);
                let play = W3cEPlay {
                    mana: W3cEMana::AnyColor,
                    ..W3cEPlay::play(W3cEUntil::WhileExiled)
                };
                self.w3ce_allow(p, &cards, play);
            }
            W4cZonecast2Effect::DamagedPlayerExilesFromHandToPlay => {
                let q = self.damaged_player(item);
                self.w4zc2.ask = Some(Ask::FromHand { taker: p });
                match self.players[q].hand.as_slice() {
                    [] => self.w4zc2.ask = None,
                    &[c] => self.w4zc2_decide(Action::Pick(c)),
                    _ => self.w4zc2_ask(q, src, W4zc2Why::ExileFromHand),
                }
            }
        }
    }

    // ----- Choices -----

    fn w4zc2_ask(&mut self, player: PlayerId, source: ObjId, why: W4zc2Why) {
        let why = LpPbWhy::W4cZonecast2(why);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// The legal answers to this lane's choices.
    pub(super) fn w4zc2_legal(&self, player: PlayerId, why: W4zc2Why) -> Vec<Action> {
        let cards = match why {
            W4zc2Why::ExileFromGraveyard(q) => self.w4zc2_instants_and_sorceries(q),
            W4zc2Why::ExileFromHand => self.players[player].hand.clone(),
        };
        cards.into_iter().map(Action::Pick).collect()
    }

    pub(super) fn w4zc2_decide(&mut self, a: Action) {
        let (Some(mut ask), Action::Pick(card)) = (self.w4zc2.ask.take(), a) else {
            return;
        };
        match &mut ask {
            Ask::EachGraveyard { picked, .. } => {
                picked.push(card);
                self.w4zc2.ask = Some(ask);
                self.w4zc2_next_graveyard();
            }
            &mut Ask::FromHand { taker } => {
                self.move_to(card, Zone::Exile);
                self.w3ce_allow(taker, &[card], W3cEPlay::play(W3cEUntil::WhileExiled));
            }
        }
    }

    fn w4zc2_instants_and_sorceries(&self, q: PlayerId) -> Vec<ObjId> {
        let wanted = |c: ObjId| self.def_of(c).types.instant || self.def_of(c).types.sorcery;
        let graveyard = self.players[q].graveyard.iter().copied();
        graveyard.filter(|&c| wanted(c)).collect()
    }

    /// Asks about the next graveyard with a choice; after the last, exiles the chosen cards.
    fn w4zc2_next_graveyard(&mut self) {
        let Some(Ask::EachGraveyard {
            player,
            source,
            mut left,
            mut picked,
        }) = self.w4zc2.ask.take()
        else {
            return;
        };
        while !left.is_empty() {
            let q = left.remove(0);
            match self.w4zc2_instants_and_sorceries(q).as_slice() {
                [] => {}
                &[c] => picked.push(c),
                _ => {
                    self.w4zc2.ask = Some(Ask::EachGraveyard {
                        player,
                        source,
                        left,
                        picked,
                    });
                    return self.w4zc2_ask(player, source.0, W4zc2Why::ExileFromGraveyard(q));
                }
            }
        }
        for c in picked {
            self.move_to(c, Zone::Exile);
            let o = self.obj(c);
            if o.zone == Zone::Exile {
                let link = (source.0, source.1, c, o.zcc);
                self.exiled_with.push(link);
            }
        }
    }

    // ----- Casts during a resolution -----

    fn w4zc2_nonland(&self, cards: &[ObjId]) -> Vec<ObjId> {
        let nonland = |&c: &ObjId| !self.def_of(c).types.land;
        cards.iter().copied().filter(nonland).collect()
    }

    /// As the ability resolves, `p` may cast these cards without paying their mana costs: `one` of
    /// them, or as `kind` says. The window opens once the ability's effects are done.
    fn w4zc2_open(&mut self, p: PlayerId, cards: Vec<ObjId>, one: bool, kind: Kind) {
        if cards.is_empty() {
            return;
        }
        for &c in &cards {
            self.obj_mut(c).cast_free = true;
        }
        self.w4zc2.open = Some(Open {
            player: p,
            cards: cards.iter().map(|&c| (c, self.obj(c).zcc)).collect(),
            kind,
            cast: Vec::new(),
        });
        self.free_casts = cards;
        self.free_caster = p;
        self.free_casts_one = one;
    }

    /// Zones the open window also takes cards from: the top of a library, for one of the lane's ways
    /// or Djinn of Wishes; graveyards, for The Ur-Sphinx.
    pub(super) fn w4zc2_window_zone(&self, z: Zone) -> bool {
        if !self.w4zc2.on {
            return false;
        }
        match self.w4zc2.open.as_ref().map(|w| &w.kind) {
            Some(Kind::PlayOrExile) => z == Zone::Library,
            Some(Kind::OnePerPlayer(_)) => z == Zone::Graveyard,
            Some(_) => false,
            None => z == Zone::Library && self.w4zc2_library_window(),
        }
    }

    /// The open window lets `p` play this library card as a land: on their turn, with a land play
    /// left (CR 305.2, 305.3).
    pub(super) fn w4zc2_window_land(&self, p: PlayerId, c: ObjId) -> bool {
        let open = self.w4zc2.open.as_ref();
        let d = self.def_of(c);
        let back_land = d.modal_back && d.back.as_ref().is_some_and(|b| b.types.land);
        open.is_some_and(|w| matches!(w.kind, Kind::PlayOrExile) && w.cards.contains(&(c, self.obj(c).zcc)))
            && (d.types.land || back_land)
            && p == self.active
            && self.land_play_left(p)
    }

    /// Drops what the open window doesn't allow: X above 0 and other alternative costs (CR 107.3b,
    /// 118.9a), a second card of one player's, a spell there isn't the energy for.
    pub(super) fn w4zc2_window_filter(&self, p: PlayerId, v: &mut Vec<Action>) {
        let Some(w) = self.w4zc2.open.as_ref().filter(|w| w.player == p) else {
            return;
        };
        let place = |c: ObjId| w.cards.iter().position(|&e| e == (c, self.obj(c).zcc));
        v.retain(|a| {
            let c = match *a {
                Action::CastX(_, 1..) | Action::CastAlternative(_) => return false,
                Action::Cast(c)
                | Action::CastKicked(c)
                | Action::CastWith(c, _)
                | Action::CastModal(c, _)
                | Action::CastX(c, _)
                | Action::PlayLand(c) => c,
                _ => return true,
            };
            let Some(k) = place(c) else {
                return false; // it moved: another object now (CR 400.7)
            };
            match &w.kind {
                Kind::Energy => self.players[p].energy >= self.def_of(c).cost.mana_value(),
                Kind::OnePerPlayer(whose) => {
                    let used = |x: &ObjId| w.cards.iter().position(|e| e.0 == *x).map(|i| whose[i]);
                    !w.cast.iter().any(|x| used(x) == Some(whose[k]))
                }
                Kind::Plain | Kind::PlayOrExile | Kind::CopyOrDraw(_) => true,
            }
        });
    }

    /// `p` casts the card, still where it was: noted if it's from the open window, and its energy
    /// paid.
    pub(super) fn w4zc2_window_cast(&mut self, p: PlayerId, card: ObjId) {
        let zcc = self.obj(card).zcc;
        let mana_value = self.def_of(card).cost.mana_value();
        let open = self.w4zc2.open.as_mut();
        let Some(w) = open.filter(|w| w.player == p && w.cards.contains(&(card, zcc))) else {
            return;
        };
        w.cast.push(card);
        if matches!(w.kind, Kind::Energy) {
            let energy = &mut self.players[p].energy;
            *energy = energy.saturating_sub(mana_value); // CR 107.14
        }
    }

    /// The generic mana that's paid for the card rather than its mana cost, on top of nothing: it's
    /// cast as a free spell otherwise, with X 0.
    pub(super) fn w4zc2_price(&self, c: ObjId) -> u8 {
        self.w4zc2.priced.iter().find(|e| e.0 == c).map_or(0, |e| e.1)
    }

    /// The window closed. True if the ability went on resolving, which gives priority itself.
    pub(super) fn w4zc2_window_closed(&mut self) -> bool {
        let Some(w) = self.w4zc2.open.take() else {
            return false;
        };
        match w.kind {
            Kind::Plain | Kind::Energy | Kind::OnePerPlayer(_) => false,
            Kind::PlayOrExile => {
                for (c, zcc) in w.cards {
                    if self.obj(c).zone == Zone::Library && self.obj(c).zcc == zcc {
                        self.move_to(c, Zone::Exile);
                    }
                }
                false
            }
            Kind::CopyOrDraw(mut item) => {
                let then = match w.cast.first() {
                    Some(&spell) => {
                        item.extra = Some(spell);
                        Effect::LaneW3cC(W3cCEffect::CopySpell {
                            of: W3cSpell::Extra,
                            n: W3cTimes::N(1),
                            rider: None,
                            gains: None,
                        })
                    }
                    None => Effect::Draw { who: Who::You, n: 1 },
                };
                let legal = vec![true; item.targets.len()];
                self.resolving = Some(Resolving {
                    item: *item,
                    legal,
                    remaining: VecDeque::from([then]),
                    acts: true,
                });
                self.continue_resolving();
                true
            }
        }
    }

    // ----- Attacks -----

    /// Attackers were declared (CR 508.1, 508.3).
    pub(super) fn w4zc2_attackers_declared(&mut self) {
        let (p, turn) = (self.active, self.turn);
        let Some(combat) = self.combat.as_ref() else {
            return;
        };
        let attackers = combat.attackers.clone();
        let battle = |a: ObjId| {
            let at = combat.at_planeswalker.iter().find(|e| e.0 == a);
            at.is_some_and(|e| self.types_of(e.1).battle)
        };
        let attacked: Vec<PlayerId> = attackers
            .iter()
            .filter(|&&a| !battle(a))
            .map(|&a| self.defending_player(a))
            .collect();
        for k in self
            .opponents(p)
            .filter(|k| attacked.contains(k))
            .collect::<Vec<_>>()
        {
            for x in self.permanents(k).collect::<Vec<_>>() {
                let trigger = self.def_of(x).mana_ext.w4c_zonecast2.attacked;
                if let (Some(n), false) = (trigger, self.lost_abilities(x)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        about: Some(p),
                        ..Game::casting(x, k)
                    });
                }
            }
        }
        if attackers.iter().any(|&a| self.is_commander(a)) {
            self.w4zc2.commander_attack = Some((p, turn));
            let there = |g: &Game, c: ObjId, z: u32| g.obj(c).zone == Zone::Exile && g.obj(c).zcc == z;
            let mut kept = std::mem::take(&mut self.w4zc2.vanguard);
            kept.retain(|e| there(self, e.0, e.1));
            let mine: Vec<ObjId> = kept.iter().filter(|e| e.2 == p).map(|e| e.0).collect();
            self.w4zc2.vanguard = kept;
            if !mine.is_empty() {
                self.w3ce_allow(p, &mine, W3cEPlay::play(W3cEUntil::EndOfTurn));
            }
        }
    }

    // ----- The next spell -----

    /// `p` cast the spell: every "next spell" entry it matches is used up, for one cascade each.
    /// `creature`: whether it was cast as a creature spell.
    pub(super) fn w4zc2_spell_cast(&mut self, p: PlayerId, card: ObjId, creature: bool) {
        let turn = self.turn;
        let o = self.obj(card);
        if o.from_hand && self.def_of(card).mana_ext.w4c_zonecast2.on {
            let entry = (card, o.zcc + 1);
            self.w4zc2.from_hand.retain(|e| e.0 != card);
            self.w4zc2.from_hand.push(entry);
        }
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
        self.free_casts.iter().any(top)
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
