//! Push 5 core, lane cnt1: the counts (and the few effects built on them) that parked demand cards
//! asked for. Nothing here is read by a card that doesn't opt in, so no existing card or game
//! changes; every choice is the player's, through decisions that already exist.
//!
//! - **Counts** ([`W3cACount::W5cCnt1`] with a [`W5cCnt1Count`]), usable by every lane-A count user
//!   (damage, draw, tokens, counters, pump, look at the top X, statics, `cda`, enters-with counters,
//!   lane small's and meta5's count conditions):
//!   - `Federation`: "the number of creature types among non-Borg creatures you control" (a
//!     changeling, or a creature with every creature type, is a Borg, so it never counts);
//!   - `TopOfLibraries`: how many players (still in the game) have a land / nonland card on top of
//!     their library: parley's "each player reveals the top card of their library. For each land
//!     (nonland) card revealed this way"; the reveal is only information;
//!   - `GraveyardsWithAtLeast(n)`: "for each graveyard with N or more cards in it";
//!   - `GreatestHand`: the most cards in hand among players ("the player with the most cards in
//!     hand"); with `Minus(GreatestHand, Hand(Each))` "draws cards equal to the difference";
//!   - `GreatestDrawnByAnOpponent`: "the greatest number of cards an opponent has drawn this turn";
//!   - `ManaSpentSource`: "the amount of mana spent to cast this spell" (`Object::mana_spent`, set
//!     as it's cast), for a spell as it resolves; 0 for a copy of a spell, which wasn't cast;
//!   - `IfSourceCastFromGraveyard(c)`: the count if the source is a spell cast from a graveyard,
//!     else 0 ("If this spell was cast from a graveyard, put a +1/+1 counter on each of them for
//!     every three cards in your graveyard");
//!   - `DiscardedTypes` / `DiscardedMv`: the card types among, and the total mana value of, the
//!     cards you discarded during this resolution (kept only in games with a card whose
//!     [`W5cCnt1Ext::tracks_discards`] is set);
//!   - `NontokenCreaturesEntered`: "the number of nontoken creatures you had enter the battlefield
//!     under your control this turn" (each entry counts: a card that entered twice is two creatures,
//!     CR 400.7);
//!   - `CardTypesYourPermanentsAndGraveyard`: "card types among permanents you control and/or cards
//!     in your graveyard";
//!   - `StartingLife`: the game's starting life total.
//! - **Last-known X of a cast spell** ([`W5cCnt1Ext::cast_x`]): the card's "Whenever you cast a
//!   spell with {X} in its mana cost" triggers (`W3cWhen::YouCast` with `has_x`) remember that
//!   spell's X as they trigger (`StackItem::x`), so `W3cACount::X` reads it after the spell has left
//!   the stack (countered in response, say).
//! - **Condition** ([`Condition::W5cCnt1`] with a [`W5cCnt1If`]): every one of several counts at
//!   least N, an intervening "if" checked as it triggers and again on resolution (CR 603.4).
//! - **Effects** ([`Effect::LaneW5cCnt1`] with a [`W5cCnt1Effect`]): "destroy each creature with mana
//!   value equal to [a count]"; "reveal the top X cards of your library, put all permanent cards
//!   revealed this way onto the battlefield tapped and the rest on the bottom of your library in a
//!   random order"; "[this creature]'s base power and toughness become P/T" (no duration);
//!   "if this is the Nth time this ability has resolved this turn, A instead of B"; "put a +1/+1
//!   counter on each creature that entered the battlefield under your control this turn"; Keen
//!   Duelist's "you and target opponent each reveal the top card of your library. You each lose life
//!   equal to the mana value of the card revealed by the other player. You each put the card you
//!   revealed into your hand."
//! - **Elsewhere**: `Pick::W5cCnt1LegendaryCreature` ("a legendary creature card") and
//!   `Scope::W5cCnt1YourLegendaryCreatures` ("each legendary creature you control").
//!
//! Caps: `Federation` reads a creature's printed and copied types, types it gained (type changes,
//! statics that give one, a chosen type it has), an Aura's "loses all other creature types" and a
//! "becomes a [type] creature" form; a planeswalker type on an animated planeswalker would count as
//! a creature type. `DiscardedMv` reads a card's printed mana value (X is 0 off the stack).
//! `RevealTopPermanentsTapped` (Branching Timeline) leaves a revealed Aura card with the rest (to the
//! bottom) instead of offering its CR 303.4f attach choice.

use super::*;
use crate::game::w3c_a::W3cACount;

/// Artifact and enchantment types (CR 205.3g, 205.3h) that `NONCREATURE_SUBTYPES` doesn't list.
const MORE_NONCREATURE: [&str; 26] = [
    "Attraction",
    "Background",
    "Blood",
    "Bobblehead",
    "Book",
    "Cartouche",
    "Case",
    "Communicator",
    "Contraption",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Plan",
    "Powerstone",
    "Role",
    "Room",
    "Rune",
    "Shard",
    "Spacecraft",
    "Vibranium",
];

/// The lane's text on a card (`LpPbExt::w5c_cnt1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cCnt1Ext {
    /// Its "Whenever you cast a spell with {X} in its mana cost" triggers remember that spell's X as
    /// they trigger (`StackItem::x`).
    pub cast_x: bool,
    /// It counts the cards discarded this way by type or mana value: games with it remember each
    /// resolution's discards.
    pub tracks_discards: bool,
}

impl W5cCnt1Ext {
    fn any(&self) -> bool {
        self.cast_x || self.tracks_discards
    }
}

/// The lane's counts ([`W3cACount::W5cCnt1`]), about the ability's controller ("you").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCnt1Count {
    /// Creature types among non-Borg creatures you control.
    Federation,
    /// Players whose top library card is a land (`true`) / a nonland card (`false`).
    TopOfLibraries { land: bool },
    /// Graveyards with at least this many cards.
    GraveyardsWithAtLeast(u8),
    /// The most cards in hand among players.
    GreatestHand,
    /// The greatest number of cards one opponent has drawn this turn.
    GreatestDrawnByAnOpponent,
    /// The mana spent to cast the source, a spell on the stack (0 for a copy, which wasn't cast).
    ManaSpentSource,
    /// The count if the source is a spell cast from a graveyard, else 0.
    IfSourceCastFromGraveyard(&'static W3cACount),
    /// Card types among the cards you discarded during this resolution.
    DiscardedTypes,
    /// The total mana value of the cards you discarded during this resolution.
    DiscardedMv,
    /// Nontoken creatures that entered the battlefield under your control this turn.
    NontokenCreaturesEntered,
    /// Card types among permanents you control and/or cards in your graveyard.
    CardTypesYourPermanentsAndGraveyard,
    /// The game's starting life total.
    StartingLife,
}

/// The lane's conditions ([`Condition::W5cCnt1`]), about the ability's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCnt1If {
    /// Each count is at least its number.
    AllAtLeast(&'static [(&'static W3cACount, i32)]),
}

/// The lane's effects ([`Effect::LaneW5cCnt1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCnt1Effect {
    /// "Destroy each creature with mana value equal to [the count]."
    DestroyCreaturesMvEquals(&'static W3cACount),
    /// "Reveal the top X cards of your library. Put all permanent cards revealed this way onto the
    /// battlefield tapped and the rest on the bottom of your library in a random order."
    RevealTopPermanentsTapped(&'static W3cACount),
    /// "[This creature]'s base power and toughness become P/T." with no duration: for as long as it
    /// stays on the battlefield (the same object).
    BasePtSelfForGood(i32, i32),
    /// "If this is the `nth` time this ability has resolved this turn, `then` instead": otherwise
    /// `otherwise`. Counted per object (CR 400.7), per ability of the card (`key`).
    NthElse {
        key: u8,
        nth: u32,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// "Put a +1/+1 counter on each creature that entered the battlefield under your control this
    /// turn."
    CounterOnEachEnteredUnderYou,
    /// Keen Duelist, against the opponent in this target slot.
    KeenDuelist(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCnt1State {
    /// A card with `W5cCnt1Ext` text is in the game.
    pub on: bool,
    /// A card with `W5cCnt1Ext::tracks_discards` is in the game.
    pub discards_on: bool,
    /// Discards during a resolution: (resolution, turn, owner, card).
    pub discards: Vec<(u32, u32, PlayerId, ObjId)>,
    /// `NthElse` resolutions: (source, its zone-change count, key, turn, times).
    pub nth: Vec<(ObjId, u32, u8, u32, u32)>,
}

/// The card types a [`Types`] has (battle included; kindred isn't kept by `Types`).
fn card_types(t: Types) -> [bool; 8] {
    [
        t.artifact,
        t.battle,
        t.creature,
        t.enchantment,
        t.instant,
        t.land,
        t.planeswalker,
        t.sorcery,
    ]
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5ccnt1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let e = f.lp_pb.w5c_cnt1;
            self.w5ccnt1.on |= e.any();
            self.w5ccnt1.discards_on |= e.tracks_discards;
        }
    }

    /// Whether `s` is a creature type (CR 205.3m).
    fn w5ccnt1_creature_type(s: &str) -> bool {
        !s.is_empty() && !NONCREATURE_SUBTYPES.contains(&s) && !MORE_NONCREATURE.contains(&s)
    }

    /// Federation: the creature types among non-Borg creatures `p` controls.
    fn w5ccnt1_federation(&self, p: PlayerId) -> i32 {
        let mut seen: Vec<&str> = Vec::new();
        for c in self.creatures(p) {
            if self.has_subtype(c, "Borg") {
                continue; // a changeling, or every creature type, is a Borg too
            }
            let o = self.obj(c);
            let mut cands: Vec<&str> = self.def_of(c).subtypes.iter().map(String::as_str).collect();
            cands.extend(o.extra_subtypes.iter().copied());
            for t in self.type_changes(c) {
                cands.extend(t.subtypes.iter().copied());
                cands.extend(t.creature_form);
            }
            cands.extend(o.chosen_type.as_deref());
            cands.extend(self.attached_creature_type(c));
            let given: Vec<&'static str> = self.statics_on(c).filter_map(|s| s.subtype).collect();
            cands.extend(given);
            for s in cands {
                if Game::w5ccnt1_creature_type(s) && !seen.contains(&s) && self.has_subtype(c, s) {
                    seen.push(s);
                }
            }
        }
        seen.len() as i32
    }

    /// This resolution's discards by `p`.
    fn w5ccnt1_discarded_now(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        let now = (self.resolutions_this_turn, self.turn);
        self.w5ccnt1
            .discards
            .iter()
            .filter(move |d| (d.0, d.1) == now && d.2 == p)
            .map(|d| d.3)
    }

    /// `W3cACount::W5cCnt1` for player `you`, with `source` (and the spell or ability `item`, if
    /// one is resolving or being put on the stack).
    pub(super) fn w5ccnt1_count(
        &self,
        c: W5cCnt1Count,
        you: PlayerId,
        source: ObjId,
        item: Option<&StackItem>,
        legal: Option<&[bool]>,
    ) -> i32 {
        match c {
            W5cCnt1Count::Federation => self.w5ccnt1_federation(you),
            W5cCnt1Count::TopOfLibraries { land } => self
                .seats()
                .filter(|&q| {
                    self.players[q]
                        .library
                        .last()
                        .is_some_and(|&top| self.def_of(top).types.land == land)
                })
                .count() as i32,
            W5cCnt1Count::GraveyardsWithAtLeast(n) => self
                .seats()
                .filter(|&q| self.players[q].graveyard.len() >= n as usize)
                .count() as i32,
            W5cCnt1Count::GreatestHand => self
                .seats()
                .map(|q| self.players[q].hand.len() as i32)
                .max()
                .unwrap_or(0),
            W5cCnt1Count::GreatestDrawnByAnOpponent => self
                .opponents(you)
                .map(|q| self.cards_drawn_this_turn_by(q) as i32)
                .max()
                .unwrap_or(0),
            // A spell on the stack, cast (a copy of a spell wasn't cast: 0, as ruled).
            W5cCnt1Count::ManaSpentSource => match item {
                Some(i) if i.kind == StackKind::Spell && self.obj(source).zone == Zone::Stack => {
                    self.obj(source).mana_spent as i32
                }
                _ => 0,
            },
            W5cCnt1Count::IfSourceCastFromGraveyard(inner) => {
                let o = self.obj(source);
                let spell = item.is_some_and(|i| matches!(i.kind, StackKind::Spell));
                if spell && o.zone == Zone::Stack && o.graveyard_origin {
                    match (item, legal) {
                        (Some(i), Some(l)) => self.w3ca_count_item(*inner, i, l),
                        _ => self.w3ca_count_now(inner, you, source),
                    }
                } else {
                    0
                }
            }
            W5cCnt1Count::DiscardedTypes => {
                let mut has = [false; 8];
                for x in self.w5ccnt1_discarded_now(you) {
                    for (h, t) in has.iter_mut().zip(card_types(self.def_of(x).types)) {
                        *h |= t;
                    }
                }
                has.iter().filter(|&&h| h).count() as i32
            }
            W5cCnt1Count::DiscardedMv => self
                .w5ccnt1_discarded_now(you)
                .map(|x| self.def_of(x).cost.mana_value() as i32)
                .sum(),
            W5cCnt1Count::NontokenCreaturesEntered => {
                let turn = self.turn;
                self.creature_entries
                    .iter()
                    .filter(|e| e.0 == you && e.2 == turn && !self.is_token(e.1))
                    .count() as i32
            }
            W5cCnt1Count::CardTypesYourPermanentsAndGraveyard => {
                let mut has = [false; 8];
                let mut add = |t: Types| {
                    for (h, k) in has.iter_mut().zip(card_types(t)) {
                        *h |= k;
                    }
                };
                for x in self.permanents(you) {
                    add(self.types_of(x));
                }
                for &x in &self.players[you].graveyard {
                    add(self.types_of(x));
                }
                has.iter().filter(|&&h| h).count() as i32
            }
            W5cCnt1Count::StartingLife => self.starting_life,
        }
    }

    /// [`Condition::W5cCnt1`] for `p` with `source`.
    pub(super) fn w5ccnt1_condition(&self, c: W5cCnt1If, p: PlayerId, source: ObjId) -> bool {
        match c {
            W5cCnt1If::AllAtLeast(all) => all.iter().all(|&(k, n)| self.w3ca_count_now(k, p, source) >= n),
        }
    }

    /// `owner` discarded `id` (`Game::zone_triggers_once`), while a card tracks discards.
    pub(super) fn w5ccnt1_discarded(&mut self, id: ObjId, owner: PlayerId) {
        if self.resolving.is_none() {
            return;
        }
        let now = (self.resolutions_this_turn, self.turn);
        self.w5ccnt1.discards.retain(|d| (d.0, d.1) == now);
        self.w5ccnt1.discards.push((now.0, now.1, owner, id));
    }

    /// The X a `cast_x` watcher's trigger remembers for the spell cast as `spell` (0 for others).
    pub(super) fn w5ccnt1_cast_x(&self, watcher: ObjId, spell: &StackItem) -> u8 {
        if self.def_of(watcher).lp_pb.w5c_cnt1.cast_x {
            spell.x
        } else {
            0
        }
    }

    fn w5ccnt1_push(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    pub(super) fn w5ccnt1_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cCnt1Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W5cCnt1Effect::DestroyCreaturesMvEquals(c) => {
                let n = self.w3ca_count_item(*c, item, legal);
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.w3ca_mv(x) == n)
                    .collect();
                for x in all {
                    self.destroy(x);
                }
            }
            W5cCnt1Effect::RevealTopPermanentsTapped(c) => {
                let n = self.w3ca_count_item(*c, item, legal).max(0) as usize;
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(n).copied().collect();
                // Aura cards stay with "the rest" (a cap, see the module docs): no attach choice here.
                let (perms, mut rest): (Vec<ObjId>, Vec<ObjId>) = cards.into_iter().partition(|&x| {
                    let d = self.def_of(x);
                    d.types.is_permanent() && !(d.aura || d.subtypes.iter().any(|t| t == "Aura"))
                });
                // They enter tapped (a replacement, CR 614.1c), not tapped after they enter; and
                // together (CR 603.6a). The shared enters-tapped list of game/gr_pd.rs.
                self.grpd.enter_tapped = perms.clone();
                let mut entered = Vec::new();
                for x in perms {
                    self.move_to(x, Zone::Battlefield);
                    if self.obj(x).zone == Zone::Battlefield {
                        entered.push(x);
                    }
                }
                self.grpd.enter_tapped.clear();
                self.entered_together(&entered);
                rest.retain(|x| self.players[p].library.contains(x));
                self.rng.shuffle(&mut rest);
                let lib = &mut self.players[p].library;
                lib.retain(|x| !rest.contains(x));
                for x in rest {
                    lib.insert(0, x);
                }
            }
            W5cCnt1Effect::BasePtSelfForGood(power, toughness) => {
                let o = self.obj(src);
                if o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    let change = TypeChange {
                        turn: u32::MAX,
                        base_pt: Some((power, toughness)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(src, change);
                }
            }
            W5cCnt1Effect::NthElse {
                key,
                nth,
                then,
                otherwise,
            } => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let turn = self.turn;
                let nths = &mut self.w5ccnt1.nth;
                nths.retain(|e| e.3 == turn);
                let times = match nths.iter_mut().find(|e| e.0 == src && e.1 == zcc && e.2 == key) {
                    Some(e) => {
                        e.4 += 1;
                        e.4
                    }
                    None => {
                        nths.push((src, zcc, key, turn, 1));
                        1
                    }
                };
                self.w5ccnt1_push(if times == nth { then } else { otherwise });
            }
            W5cCnt1Effect::CounterOnEachEnteredUnderYou => {
                let turn = self.turn;
                // A creature's last entry this turn is the object it is now (CR 400.7): it counts
                // if that entry was under your control. One that wasn't a creature as it entered
                // (an animated land or Vehicle) has no entry: its controller now is the one it
                // entered under, unless control of it changed since (not remembered: a cap).
                let entered_under_you = |g: &Game, id: ObjId| {
                    let o = g.obj(id);
                    let last = g.creature_entries.iter().rev().find(|e| e.1 == id && e.2 == turn);
                    o.entered_turn == turn && last.map_or(o.controller == p, |e| e.0 == p)
                };
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&id| self.types_of(id).creature && entered_under_you(self, id))
                    .collect();
                for id in all {
                    self.add_counters(id, 1);
                }
            }
            W5cCnt1Effect::KeenDuelist(slot) => {
                let Some(&Chosen::Player(q)) = item.targets.get(slot as usize) else {
                    return;
                };
                if !legal.get(slot as usize).copied().unwrap_or(false) {
                    return;
                }
                let mine = self.players[p].library.last().copied();
                let theirs = self.players[q].library.last().copied();
                let mv = |g: &Game, c: Option<ObjId>| c.map_or(0, |c| g.def_of(c).cost.mana_value() as i32);
                let (lose_p, lose_q) = (mv(self, theirs), mv(self, mine));
                if lose_p > 0 {
                    self.lose_life(p, lose_p);
                }
                if lose_q > 0 {
                    self.lose_life(q, lose_q);
                }
                for c in [mine, theirs].into_iter().flatten() {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
        }
    }
}
