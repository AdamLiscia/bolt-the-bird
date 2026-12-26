//! Push 5 core, round 2, lane oth5: pieces for parked demand cards (post-rotation Standard and
//! Commander precons) that needed "something else". Nothing here is read by a card that doesn't opt
//! in (`W5cOth5Ext`, `Effect::LaneW5cOth5`, `SearchFor::W5cOth5`, `StaticCondition::W5cOth5`), so no
//! existing card or game changes; every choice is the player's, through decisions that already
//! exist (`Decision::LpPbAsk` with `LpPbWhy::W5cOth5`, answered with `Pick`, `Yes` and `No`).
//!
//! - **Protection** (CR 702.16), read in `Game::protected_from_but` behind [`W5cOth5State::on`], so
//!   it stops targeting, blocking, damage and attaching as every other protection does:
//!   - printed ([`W5cOth5Ext::pro`]): "protection from creatures" (any source that's a creature,
//!     a creature spell included), "protection from multicolored" (a source of two or more colors);
//!   - until end of turn: [`W5cOth5Effect::ProEachColorEot`] ("gains protection from each color",
//!     the engine's color grants) and [`W5cOth5Effect::ProOpponentsEot`] ("gains protection from
//!     each of your opponents": every source an opponent of the ability's controller controls,
//!     CR 702.16j; kept as the object it was, CR 400.7).
//! - **Graveyard this turn** ([`W5cOth5Effect::ReturnThisTurnToHand`]): "return to your hand all
//!   [creature] cards in your graveyard that were put there [from the battlefield / from anywhere]
//!   this turn" (the engine's `Object::graveyard_turn` and `graveyard_from_battlefield`).
//! - **Reveal the top N and take** ([`W5cOth5Effect::RevealTake`]): N fixed, the trigger's amount
//!   ("reveal that many", combat damage) or its X; the player takes cards of a kind
//!   ([`W5cOth5Card`]) one at a time (up to K, any number, exactly one if any, or all of them, which
//!   asks nothing) to hand or battlefield; the rest go to the graveyard or the bottom (random, or in
//!   the order the player chooses through `Decision::BottomOrder`).
//! - **Reveal the top card to hand, gain life equal to its mana value**
//!   ([`W5cOth5Effect::RevealTopToHandGainMv`]).
//! - **Reveal until** ([`W5cOth5Effect::RevealUntil`], [`W5cOth5Until`]): a nonland card, all
//!   revealed to hand; two lands onto the battlefield, sacrificed at the next end step
//!   (`Object::sacrifice_at_end`), the rest on the bottom at random; and "sacrifice it. If you do,
//!   reveal until a creature card, onto the battlefield, shuffle the rest in; a Demon deals damage
//!   equal to its power to each opponent".
//! - **Searches**: `SearchFor::W5cOth5` with a [`W5cOth5Card`] (artifact with mana value 4 or 5;
//!   artifact, creature and/or enchantment with mana value N or less; a card with every one of
//!   several subtypes, "a Spider Hero card"); and [`W5cOth5Effect::SearchZones`], "search your
//!   [hand,] library and/or graveyard for a [kind] card": `Yes` searches the library too (then
//!   shuffles), `No` doesn't; a card from a public zone must be taken if one matches (CR 701.19b),
//!   one from the library needn't.
//! - **Graveyards into libraries** ([`W5cOth5Effect::ShuffleGraveyard`]): the player in a slot, or
//!   each player; [`W5cOth5Effect::ShuffleTargetsIntoLibrary`] for target cards in graveyards (each
//!   into its owner's library).
//! - **Type and color changes**: [`W5cOth5Effect::BecomeArtifactCreatureEot`] ("Until end of turn,
//!   target artifact or creature becomes an artifact creature with base power and toughness P/T"),
//!   [`W5cOth5Effect::SourceBecomesArtifactCreature`] (exhaust: "This Vehicle becomes an artifact
//!   creature" for as long as it stays, keeping its own power and toughness),
//!   [`W5cOth5Effect::BecomeColorEot`] ("target creature becomes red").
//! - **Static condition** ([`W5cOth5While::SourceAttacking`]): "as long as it's attacking".
//!
//! Caps: the two-lands reveal sacrifices the lands at the beginning of the next end step the way the
//! engine's other "sacrifice it at the beginning of the next end step" effects do (no trigger on the
//! stack). "Elf cards" and the other creature-type card kinds count a changeling card.

use super::*;

/// Printed protection on a card ([`W5cOth5Ext::pro`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cOth5Pro {
    #[default]
    None,
    /// "protection from creatures".
    Creatures,
    /// "protection from multicolored".
    Multicolored,
}

/// The lane's text on a card (`LpPbExt::w5c_oth5`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cOth5Ext {
    /// Printed protection.
    pub pro: W5cOth5Pro,
}

impl W5cOth5Ext {
    fn any(&self) -> bool {
        *self != W5cOth5Ext::default()
    }
}

/// A kind of card (`SearchFor::W5cOth5`, [`W5cOth5Effect::RevealTake`], [`W5cOth5Effect::SearchZones`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5Card {
    /// An enchantment card.
    Enchantment,
    /// An artifact card.
    Artifact,
    /// An artifact card with mana value from `.0` to `.1`.
    ArtifactMv(u32, u32),
    /// An artifact, creature and/or enchantment card with mana value N or less.
    ArtifactCreatureEnchantmentMvAtMost(u32),
    /// A card with each of these subtypes ("a Spider Hero card"; changeling counts for creature
    /// types).
    AllSubtypes(&'static [&'static str]),
    /// A creature card with this creature type ("Dinosaur creature cards").
    CreatureOfType(&'static str),
    /// A card with this name.
    Named(&'static str),
}

impl W5cOth5Card {
    /// Whether card definition `d` is of this kind.
    pub fn matches(self, d: &CardDef) -> bool {
        let sub = |s: &str| {
            d.subtypes.iter().any(|x| x == s) || (d.changeling && !NONCREATURE_SUBTYPES.contains(&s))
        };
        let mv = d.cost.mana_value();
        match self {
            W5cOth5Card::Enchantment => d.types.enchantment,
            W5cOth5Card::Artifact => d.types.artifact,
            W5cOth5Card::ArtifactMv(lo, hi) => d.types.artifact && (lo..=hi).contains(&mv),
            W5cOth5Card::ArtifactCreatureEnchantmentMvAtMost(n) => {
                (d.types.artifact || d.types.creature || d.types.enchantment) && mv <= n
            }
            W5cOth5Card::AllSubtypes(subs) => subs.iter().all(|s| sub(s)),
            W5cOth5Card::CreatureOfType(s) => d.types.creature && sub(s),
            W5cOth5Card::Named(n) => d.name == n,
        }
    }
}

/// How many cards [`W5cOth5Effect::RevealTake`] reveals.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5N {
    Fixed(u8),
    /// The trigger's amount ("reveal that many cards", the combat damage dealt).
    Amount,
    /// The ability's X (`StackItem::x`).
    X,
}

/// How many of the revealed cards are taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5Take {
    /// Up to this many, one at a time.
    UpTo(u8),
    /// Any number, one at a time.
    Any,
    /// Exactly one, if any can be ("Put an artifact card revealed this way into your hand").
    One,
    /// Every one of the kind (no question).
    All,
}

/// Where taken cards go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cOth5To {
    #[default]
    Hand,
    Battlefield,
}

/// Where the cards not taken go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cOth5Rest {
    #[default]
    Graveyard,
    /// The bottom of the library in a random order.
    BottomRandom,
    /// The bottom of the library in the order the player chooses.
    BottomAnyOrder,
}

/// What [`W5cOth5Effect::RevealUntil`] reveals until, and does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5Until {
    /// "Reveal cards from the top of your library until you reveal a nonland card, then put all
    /// cards revealed this way into your hand."
    NonlandAllToHand,
    /// "reveal cards from the top of your library until you reveal two land cards. Put those land
    /// cards onto the battlefield and the rest on the bottom of your library in a random order.
    /// Sacrifice those lands at the beginning of your next end step."
    TwoLandsSacrificeAtEnd,
    /// "sacrifice it. If you do, reveal cards from the top of your library until you reveal a
    /// creature card. Put that card onto the battlefield, then shuffle the rest into your library.
    /// If that creature is a Demon, it deals damage equal to its power to each opponent."
    SacrificeThenCreature,
}

/// The lane's effects ([`Effect::LaneW5cOth5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5Effect {
    /// The permanent in the slot gains protection from each color until end of turn.
    ProEachColorEot(u8),
    /// The permanent in the slot gains protection from each of your opponents until end of turn.
    ProOpponentsEot(u8),
    /// "Return to your hand all [creature] cards in your graveyard that were put there [from the
    /// battlefield] this turn."
    ReturnThisTurnToHand { creature: bool, from_battlefield: bool },
    /// Reveal the top N, take some of a kind, the rest elsewhere.
    RevealTake {
        n: W5cOth5N,
        what: W5cOth5Card,
        take: W5cOth5Take,
        to: W5cOth5To,
        rest: W5cOth5Rest,
    },
    /// "reveal the top card of your library and put that card into your hand. You gain life equal
    /// to its mana value."
    RevealTopToHandGainMv,
    /// Reveal until.
    RevealUntil(W5cOth5Until),
    /// "Search your [hand,] library and/or graveyard for a [kind] card, reveal it, and put it
    /// [into your hand / onto the battlefield]. If you search your library this way, shuffle."
    SearchZones {
        what: W5cOth5Card,
        to: W5cOth5To,
        hand: bool,
    },
    /// The player in the slot (`Some`), or each player (`None`), shuffles their graveyard into their
    /// library.
    ShuffleGraveyard(Option<u8>),
    /// The cards in the target slots (graveyard cards) are shuffled into their owners' libraries
    /// (each owner shuffles, even with none left).
    ShuffleTargetsIntoLibrary,
    /// Until end of turn, the permanent in the slot becomes an artifact creature with base power and
    /// toughness `power`/`toughness`.
    BecomeArtifactCreatureEot { slot: u8, power: i32, toughness: i32 },
    /// The source becomes an artifact creature for as long as it stays on the battlefield.
    SourceBecomesArtifactCreature,
    /// Until end of turn, the permanent in the slot becomes these colors (WUBRG).
    BecomeColorEot { slot: u8, colors: [bool; 5] },
}

/// A static ability's condition ([`StaticCondition::W5cOth5`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5While {
    /// "as long as it's attacking" (the source).
    SourceAttacking,
}

/// The lane's questions (`LpPbWhy::W5cOth5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth5Ask {
    /// `Pick` a card of `W5cOth5State::cards` matching the kind, or `No` (when allowed).
    Take,
    /// "and/or": `Yes` searches the library too, `No` doesn't.
    LibraryToo,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cOth5State {
    /// A card with a `W5cOth5Ext` piece is in the game, or a lane effect has resolved (never
    /// cleared).
    pub on: bool,
    /// "Protection from each of your opponents": (object, its zone-change count, turn, you).
    pub pro_opponents: Vec<(ObjId, u32, u32, PlayerId)>,
    /// The cards being chosen from (revealed, or found by a search).
    pub cards: Vec<ObjId>,
    /// The kind taken.
    pub what: Option<W5cOth5Card>,
    /// Picks left (`u8::MAX`: any number).
    pub left: u8,
    /// A pick is required while one matches.
    pub must: bool,
    /// Where taken cards go.
    pub to: W5cOth5To,
    /// Where the rest go (`None`: the candidates aren't revealed cards, a search's).
    pub rest: Option<W5cOth5Rest>,
    /// A search waiting for `LibraryToo`: (kind, destination, hand too).
    pub search: Option<(W5cOth5Card, W5cOth5To, bool)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5co5_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5co5.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_oth5.any());
    }

    fn w5co5_ask(&mut self, p: PlayerId, source: ObjId, k: W5cOth5Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cOth5(k),
            },
        );
    }

    // ---- protection ----

    /// Whether `id` has protection from `source` by this lane (`Game::protected_from_but`).
    pub(super) fn w5co5_protected(&self, id: ObjId, source: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        let printed = if self.lost_abilities(id) {
            W5cOth5Pro::None
        } else {
            self.def_of(id).lp_pb.w5c_oth5.pro
        };
        let by_printed = match printed {
            W5cOth5Pro::None => false,
            // A creature source: a creature permanent or a creature spell (CR 109.2).
            W5cOth5Pro::Creatures => {
                matches!(self.obj(source).zone, Zone::Battlefield | Zone::Stack)
                    && self.types_of(source).creature
            }
            W5cOth5Pro::Multicolored => self.colors_of(source).iter().filter(|&&c| c).count() >= 2,
        };
        by_printed || {
            let (zcc, turn) = (o.zcc, self.turn);
            let theirs = self.obj(source).controller;
            self.w5co5.pro_opponents.iter().any(|&(x, z, t, you)| {
                x == id && z == zcc && t == turn && theirs != you && self.w5co5_opponents(you, theirs)
            })
        }
    }

    /// Whether `q` is an opponent of `you`.
    fn w5co5_opponents(&self, you: PlayerId, q: PlayerId) -> bool {
        self.opponents(you).any(|x| x == q)
    }

    // ---- static conditions ----

    /// [`StaticCondition::W5cOth5`] for static source `src`.
    pub(super) fn w5co5_while(&self, w: W5cOth5While, src: ObjId) -> bool {
        match w {
            W5cOth5While::SourceAttacking => {
                self.obj(src).zone == Zone::Battlefield
                    && self.combat.as_ref().is_some_and(|c| c.attackers.contains(&src))
            }
        }
    }

    // ---- choosing among cards ----

    /// The cards the player may take now.
    fn w5co5_options(&self) -> Vec<ObjId> {
        let Some(what) = self.w5co5.what else {
            return Vec::new();
        };
        self.w5co5
            .cards
            .iter()
            .copied()
            .filter(|&c| what.matches(self.def_of(c)))
            .collect()
    }

    /// Asks for the next pick, or finishes.
    fn w5co5_next(&mut self, p: PlayerId, source: ObjId) {
        if self.w5co5.left > 0 && !self.w5co5_options().is_empty() {
            self.w5co5_ask(p, source, W5cOth5Ask::Take);
        } else {
            self.w5co5_finish(p);
        }
    }

    /// The cards not taken go where they go.
    fn w5co5_finish(&mut self, p: PlayerId) {
        let rest = std::mem::take(&mut self.w5co5.cards);
        self.w5co5.what = None;
        let Some(to) = self.w5co5.rest.take() else {
            return;
        };
        // Only cards still in the library (a taken card's move may have been replaced).
        let rest: Vec<ObjId> = rest
            .into_iter()
            .filter(|&c| self.players[p].library.contains(&c))
            .collect();
        match to {
            W5cOth5Rest::Graveyard => {
                for c in rest {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            W5cOth5Rest::BottomRandom => self.put_among_rest(p, rest, false),
            W5cOth5Rest::BottomAnyOrder => self.bottom_in_order(p, rest),
        }
    }

    /// Puts `c` where taken cards go.
    fn w5co5_put(&mut self, c: ObjId, to: W5cOth5To) {
        match to {
            W5cOth5To::Hand => self.move_to(c, Zone::Hand),
            W5cOth5To::Battlefield => self.move_to(c, Zone::Battlefield),
        }
    }

    pub(super) fn w5co5_legal(&self, k: W5cOth5Ask) -> Vec<Action> {
        match k {
            W5cOth5Ask::Take => {
                let opts = self.w5co5_options();
                let no = (!self.w5co5.must || opts.is_empty()).then_some(Action::No);
                opts.into_iter().map(Action::Pick).chain(no).collect()
            }
            W5cOth5Ask::LibraryToo => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w5co5_decide(&mut self, source: ObjId, p: PlayerId, k: W5cOth5Ask, a: Action) {
        match (k, a) {
            (W5cOth5Ask::Take, Action::Pick(c)) => {
                self.w5co5.cards.retain(|&x| x != c);
                let to = self.w5co5.to;
                self.w5co5_put(c, to);
                self.w5co5.left = match self.w5co5.left {
                    u8::MAX => u8::MAX,
                    n => n - 1,
                };
                self.w5co5.must = false; // "exactly one" is done after one
                self.w5co5_next(p, source);
            }
            (W5cOth5Ask::Take, _) => self.w5co5_finish(p),
            (W5cOth5Ask::LibraryToo, a) => {
                let Some((what, to, hand)) = self.w5co5.search.take() else {
                    return;
                };
                let library = a == Action::Yes;
                let pl = &self.players[p];
                let mut zones: Vec<ObjId> = pl.graveyard.clone();
                if hand {
                    zones.extend(pl.hand.iter().copied());
                }
                if library {
                    zones.extend(pl.library.iter().copied());
                    // "If you search your library this way, shuffle", after the card is put.
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining
                            .push_front(Effect::LaneLpPb(crate::effect::LpPbEffect::ShuffleYourLibrary));
                    }
                }
                let found: Vec<ObjId> = zones
                    .into_iter()
                    .filter(|&c| what.matches(self.def_of(c)))
                    .collect();
                // The graveyard's matching card must be found (CR 701.19b); the library's and the
                // hand's (hidden zones) needn't.
                let must = !library && found.iter().any(|&c| self.obj(c).zone == Zone::Graveyard);
                self.w5co5.cards = found;
                self.w5co5.what = Some(what);
                self.w5co5.left = 1;
                self.w5co5.must = must;
                self.w5co5.to = to;
                self.w5co5.rest = None;
                self.w5co5_next(p, source);
            }
        }
    }

    // ---- effects ----

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5co5_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cOth5Effect) {
        self.w5co5.on = true;
        let p = item.controller;
        let src = item.source;
        let turn = self.turn;
        match e {
            W5cOth5Effect::ProEachColorEot(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let zcc = self.obj(x).zcc;
                        self.protection_grants.push((x, zcc, [true; 5], turn));
                    }
                }
            }
            W5cOth5Effect::ProOpponentsEot(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let zcc = self.obj(x).zcc;
                        self.w5co5.pro_opponents.retain(|g| g.2 == turn);
                        self.w5co5.pro_opponents.push((x, zcc, turn, p));
                    }
                }
            }
            W5cOth5Effect::ReturnThisTurnToHand {
                creature,
                from_battlefield,
            } => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let o = self.obj(c);
                        o.graveyard_turn == turn
                            && (!from_battlefield || o.graveyard_from_battlefield)
                            && (!creature || self.def_of(c).types.creature)
                    })
                    .collect();
                for c in cards {
                    self.move_to(c, Zone::Hand);
                }
            }
            W5cOth5Effect::RevealTake {
                n,
                what,
                take,
                to,
                rest,
            } => {
                let n = match n {
                    W5cOth5N::Fixed(n) => n as usize,
                    W5cOth5N::Amount => item.amount.max(0) as usize,
                    W5cOth5N::X => item.x as usize,
                };
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(n).copied().collect();
                if cards.is_empty() {
                    return;
                }
                self.w5co5.cards = cards;
                self.w5co5.what = Some(what);
                self.w5co5.to = to;
                self.w5co5.rest = Some(rest);
                if take == W5cOth5Take::All {
                    for c in self.w5co5_options() {
                        self.w5co5.cards.retain(|&x| x != c);
                        self.w5co5_put(c, to);
                    }
                    self.w5co5_finish(p);
                    return;
                }
                (self.w5co5.left, self.w5co5.must) = match take {
                    W5cOth5Take::UpTo(k) => (k, false),
                    W5cOth5Take::Any => (u8::MAX, false),
                    W5cOth5Take::One => (1, true),
                    W5cOth5Take::All => unreachable!(),
                };
                self.w5co5_next(p, src);
            }
            W5cOth5Effect::RevealTopToHandGainMv => {
                if let Some(&c) = self.players[p].library.last() {
                    let mv = self.def_of(c).cost.mana_value() as i32;
                    self.move_to(c, Zone::Hand);
                    if mv > 0 {
                        self.gain_life(p, mv);
                    }
                }
            }
            W5cOth5Effect::RevealUntil(what) => self.w5co5_reveal_until(item, what),
            W5cOth5Effect::SearchZones { what, to, hand } => {
                self.w5co5.search = Some((what, to, hand));
                self.w5co5_ask(p, src, W5cOth5Ask::LibraryToo);
            }
            W5cOth5Effect::ShuffleGraveyard(slot) => {
                let players: Vec<PlayerId> = match slot {
                    Some(s) => match (item.targets.get(s as usize), legal.get(s as usize)) {
                        (Some(&Chosen::Player(q)), Some(true)) => vec![q],
                        _ => Vec::new(),
                    },
                    None => self.seats().filter(|&q| !self.players[q].lost).collect(),
                };
                for q in players {
                    for c in self.players[q].graveyard.clone() {
                        self.move_to(c, Zone::Library);
                    }
                    self.shuffle_library(q);
                }
            }
            W5cOth5Effect::ShuffleTargetsIntoLibrary => {
                let mut owners: Vec<PlayerId> = Vec::new();
                for (i, t) in item.targets.iter().enumerate() {
                    let Chosen::Object(c, z) = *t else { continue };
                    if !legal.get(i).copied().unwrap_or(false) {
                        continue;
                    }
                    let o = self.obj(c);
                    if o.zcc != z || o.zone != Zone::Graveyard {
                        continue;
                    }
                    let owner = o.owner;
                    self.move_to(c, Zone::Library);
                    if !owners.contains(&owner) {
                        owners.push(owner);
                    }
                }
                if owners.is_empty() {
                    owners.push(p); // "Shuffle ... into your library" (none left: still shuffled)
                }
                for q in owners {
                    self.shuffle_library(q);
                }
            }
            W5cOth5Effect::BecomeArtifactCreatureEot {
                slot,
                power,
                toughness,
            } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.add_type_change(
                            x,
                            TypeChange {
                                turn,
                                base_pt: Some((power, toughness)),
                                artifact: true,
                                creature: true,
                                w5co5_only: true,
                                ..TypeChange::default()
                            },
                        );
                    }
                }
            }
            W5cOth5Effect::SourceBecomesArtifactCreature => {
                let live = item.source_zcc.is_none_or(|z| self.obj(src).zcc == z);
                if self.obj(src).zone == Zone::Battlefield && live {
                    self.add_type_change(
                        src,
                        TypeChange {
                            turn: u32::MAX,
                            artifact: true,
                            creature: true,
                            w5co5_only: true,
                            ..TypeChange::default()
                        },
                    );
                }
            }
            W5cOth5Effect::BecomeColorEot { slot, colors } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.add_type_change(
                            x,
                            TypeChange {
                                turn,
                                colors: Some(colors),
                                ..TypeChange::default()
                            },
                        );
                    }
                }
            }
        }
    }

    fn w5co5_reveal_until(&mut self, item: &StackItem, what: W5cOth5Until) {
        let p = item.controller;
        let src = item.source;
        if what == W5cOth5Until::SacrificeThenCreature {
            // "sacrifice it. If you do, ...": only the same object, still on the battlefield.
            let live = item.source_zcc.is_none_or(|z| self.obj(src).zcc == z);
            if self.obj(src).zone != Zone::Battlefield || !live || self.cant_be_sacrificed(src) {
                return;
            }
            self.move_to(src, Zone::Graveyard);
            if self.obj(src).zone == Zone::Battlefield {
                return;
            }
            self.sacrificed(src, p); // "whenever you sacrifice" and the sacrifice counts, as sacrifice_chosen
        }
        let need = match what {
            W5cOth5Until::TwoLandsSacrificeAtEnd => 2,
            _ => 1,
        };
        let mut revealed: Vec<ObjId> = Vec::new();
        let mut hits: Vec<ObjId> = Vec::new();
        for &c in self.players[p].library.iter().rev() {
            revealed.push(c);
            let t = self.def_of(c).types;
            let hit = match what {
                W5cOth5Until::NonlandAllToHand => !t.land,
                W5cOth5Until::TwoLandsSacrificeAtEnd => t.land,
                W5cOth5Until::SacrificeThenCreature => t.creature,
            };
            if hit {
                hits.push(c);
                if hits.len() == need {
                    break;
                }
            }
        }
        match what {
            W5cOth5Until::NonlandAllToHand => {
                for c in revealed {
                    self.move_to(c, Zone::Hand);
                }
            }
            W5cOth5Until::TwoLandsSacrificeAtEnd => {
                for &c in &hits {
                    self.move_to(c, Zone::Battlefield);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).sacrifice_at_end = true;
                    }
                }
                let rest: Vec<ObjId> = revealed
                    .into_iter()
                    .filter(|c| !hits.contains(c) && self.players[p].library.contains(c))
                    .collect();
                self.put_among_rest(p, rest, false);
            }
            W5cOth5Until::SacrificeThenCreature => {
                let found = hits.first().copied();
                if let Some(c) = found {
                    self.move_to(c, Zone::Battlefield);
                }
                self.shuffle_library(p);
                if let Some(c) = found {
                    if self.obj(c).zone == Zone::Battlefield && self.has_subtype(c, "Demon") {
                        let power = self.power(c);
                        if power > 0 {
                            let opponents: Vec<PlayerId> =
                                self.opponents(p).filter(|&q| !self.players[q].lost).collect();
                            for q in opponents {
                                self.deal_damage(c, Target::Player(q), power);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The artifact subtypes (CR 205.3g): the subtypes an object keeps when an effect makes it "an
/// artifact creature" and so takes away its other card types (CR 205.1a, 205.3d). Creature types
/// stay too; land and enchantment types go.
const W5CO5_ARTIFACT_SUBTYPES: [&str; 24] = [
    "Equipment",
    "Vehicle",
    "Food",
    "Clue",
    "Treasure",
    "Attraction",
    "Blood",
    "Bobblehead",
    "Book",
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
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Vibranium",
];

impl Game {
    /// Whether one of this lane's "becomes an artifact creature" changes is on `id` now (its card
    /// types become exactly artifact and creature).
    pub(super) fn w5co5_types_set(&self, id: ObjId) -> bool {
        self.type_changes(id).any(|c| c.w5co5_only)
    }

    /// Whether noncreature subtype `s` was taken away by such a change (land and enchantment types).
    pub(super) fn w5co5_lost_subtype(&self, id: ObjId, s: &str) -> bool {
        !W5CO5_ARTIFACT_SUBTYPES.contains(&s) && self.w5co5_types_set(id)
    }
}
