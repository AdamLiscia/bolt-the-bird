//! Push 4 core, lane cond: conditions.
//!
//! One test type, [`W4cCond`], is used in every place a card can say "if", "as long as" or
//! "activate only if":
//! - `Condition::W4cCond` on a triggered ability is its intervening "if" (CR 603.4): checked as the
//!   ability would trigger and again as it resolves. On `Activated::lpa_only_if` it limits activating
//!   (CR 602.5b).
//! - `StaticCondition::W4cCond` is a static ability's "as long as" (CR 611.3a).
//! - `W3cBCond::W4cCond` is a branch while a spell or ability resolves (lane B's `If`, CR 608.2c).
//! - `W3cEWhile::W4cCond` says when a card may be cast from another zone (lane E's ways).
//!
//! Some tests are about the object a trigger or spell is about ("if that creature is 1/1"). They need
//! the stack entry, so `condition_holds`, which hasn't got it, lets them through, and
//! [`Game::w4c_cond_item_ok`] decides them at the same two moments (`mppa_condition_ok`'s callers).
//!
//! The lane's few effects go with its cards: revealing the top card and putting it onto the
//! battlefield, returning cards of a chosen creature type, a card exiled "with" its source, a returned
//! Aura's host, and keywords "if you control a creature with" them.
//!
//! What the lane has to remember (last-known information, cards cycled this turn) is kept only while
//! [`W4cCondState::on`], which only a card with [`W4cCondExt::card`] sets.

use super::*;
use crate::game::w3c_d::W3cDAbilityCost;

/// A card's lane cond pieces (see [`crate::card::ManaExt::w4c_cond`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCondExt {
    /// Turns the lane's hooks on. Set for cards that use [`W4cCond::SourceModified`],
    /// [`W4cCond::SourcePowerAtLeast`], [`W4cCond::ThatLandIs`], [`W4cCond::YouCycledAtLeast`] or
    /// `When::W4cCondEndStepFromGraveyard`.
    pub card: bool,
}

/// Whose number a count is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCondWho {
    You,
    /// One opponent, on their own: their numbers are never added together.
    AnOpponent,
}

/// A number of one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCondCount {
    Life,
    Creatures,
    /// Creatures other than the source.
    OtherCreatures,
    LegendaryCreatures,
    CreaturesWithToughnessAtLeast(i32),
    /// How many different powers there are among their creatures (coven).
    DifferentPowers,
    /// Creatures in their party (CR 700.8), 4 at most: "a full party".
    Party,
    Lands,
    /// Permanents of this color (WUBRG index).
    PermanentsOfColor(u8),
    LibraryCards,
    GraveyardCards,
    /// Card types among cards in their graveyard (delirium).
    GraveyardCardTypes,
}

/// What a revealed card is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCondCard {
    Creature,
    Land,
    BasicLand,
    NoncreatureNonland,
}

/// A test. See the module docs for where it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCond {
    Not(&'static W4cCond),
    All(&'static [W4cCond]),
    Any(&'static [W4cCond]),
    /// One of the engine's older conditions.
    Is(&'static Condition),

    AtLeast(W4cCondWho, W4cCondCount, i32),
    AtMost(W4cCondWho, W4cCondCount, i32),
    /// One opponent has at least `by` more than you.
    AnOpponentHasMore {
        count: W4cCondCount,
        by: i32,
    },

    /// At least this many creatures died this turn, whoever controlled them, tokens too.
    CreaturesDiedAtLeast(u32),
    /// A creature was declared as an attacker this turn, anyone's (CR 508.4: one put onto the
    /// battlefield attacking never "attacked").
    ACreatureAttacked,
    /// A creature entered under an opponent's control this turn, there still or not.
    CreatureEnteredUnderAnOpponent,
    CardLeftYourGraveyard,
    YouCycledAtLeast(u32),
    YouGainedLife,

    /// The source is still the object it was as this went on the stack (CR 400.7).
    SourceStillHere,
    /// The source is modified (CR 700.9), or was as it last existed (CR 608.2h).
    SourceModified,
    /// The source's power, or its last, is at least this (CR 608.2h).
    SourcePowerAtLeast(i32),
    /// This spell was foretold (CR 702.143).
    SpellWasForetold,
    /// The land this trigger is about has this basic land type, or had as it left.
    ThatLandIs(&'static str),
    /// The creature in target slot `slot` has exactly this power and toughness.
    SlotIs {
        slot: u8,
        power: i32,
        toughness: i32,
    },
    /// The card [`W4cCondEffect::RevealTop`] revealed.
    Revealed(W4cCondCard),
    /// Cards with at least this many different mana values are exiled with the source
    /// ([`W4cCondEffect::ExileFromHandWithSource`]).
    ExiledWithSourceManaValuesAtLeast(usize),
}

/// The lane's effects ([`Effect::LaneW4cCond`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCondEffect {
    /// "Reveal the top card of your library", for [`W4cCond::Revealed`] and the effect below.
    RevealTop,
    /// "Put that card onto the battlefield [tapped]", if it's still on top.
    PutRevealedOntoBattlefield { tapped: bool },
    /// "Choose a creature type. Return up to `up_to` creature cards of that type from your graveyard
    /// to the battlefield. If this spell was foretold, return all creature cards of that type ...
    /// instead."
    ReturnChosenType { up_to: u8 },
    /// "Exile a card from your hand", remembered as exiled with the source.
    ExileFromHandWithSource,
    /// "This creature gains [keyword] until end of turn if you control a creature with [keyword]",
    /// for each of these.
    GainKeywordsYourCreaturesHave(&'static [Keywords]),
    /// Return the card in `slot` from your graveyard to the battlefield. An Aura's controller chooses
    /// what it enters attached to (CR 303.4f); one that could enchant nothing stays (CR 303.4g).
    ReturnPermanentCard { slot: u8 },
}

/// A permanent as it last existed on the battlefield.
///
/// Taken as each permanent leaves, one at a time: what left a moment before it in the same event is
/// already gone from this. Wrong under CR 608.2h, so no card may use it yet (lane p1's memory of the
/// whole battlefield will replace it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Left {
    id: ObjId,
    zcc: u32,
    modified: bool,
    power: i32,
    basic_types: [bool; 5],
}

/// What the player is being asked.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    /// The creature type for [`W4cCondEffect::ReturnChosenType`].
    Type { up_to: u8, all: bool },
    /// Another creature card of that type.
    Another {
        ty: String,
        left: u8,
        chosen: Vec<ObjId>,
    },
    /// A card to exile with this source.
    ExileWith { source: ObjId, zcc: u32 },
    /// The creature card in a graveyard that an Animate Dead enters enchanting.
    GraveyardHost { aura: ObjId },
}

#[derive(Clone, Debug)]
struct Asked {
    player: PlayerId,
    decision: Decision,
    ask: Ask,
}

/// A card exiled with a source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ExiledWith {
    source: ObjId,
    source_zcc: u32,
    card: ObjId,
    card_zcc: u32,
}

/// Lane cond's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCondState {
    /// Some object in the game has [`W4cCondExt::card`] (never cleared).
    pub on: bool,
    /// The last of each permanent that left the battlefield.
    left: Vec<Left>,
    /// The turn, and how many cards each player has cycled in it.
    cycled: (u32, Seats<u32>),
    revealed: Option<(ObjId, u32)>,
    exiled_with: Vec<ExiledWith>,
    asked: Option<Asked>,
    /// The Aura whose enchanted player is being chosen.
    aura_for_player: Option<ObjId>,
}

const BASIC_LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// Three-valued "and": false if any is false, else unknown if any is.
fn all_of(tests: impl Iterator<Item = Option<bool>>) -> Option<bool> {
    let mut known = true;
    for t in tests {
        match t {
            Some(false) => return Some(false),
            Some(true) => {}
            None => known = false,
        }
    }
    known.then_some(true)
}

impl Game {
    /// Turns the lane's hooks on for its cards.
    pub(super) fn w4c_cond_note_def(&mut self, def: usize) {
        self.w4ccond.on |= self.defs[def].mana_ext.w4c_cond.card;
    }

    // ---- The test ----

    /// The test for `Condition::W4cCond`, without a stack entry. A test that needs one passes here:
    /// `w4c_cond_item_ok` decides it.
    pub(super) fn w4c_cond_holds(&self, c: &W4cCond, p: PlayerId, source: ObjId) -> bool {
        self.w4c_cond_test(c, p, source, None).unwrap_or(true)
    }

    /// The test for a triggered ability (`mppa_condition_ok`) or a branch, with its stack entry.
    pub(super) fn w4c_cond_item_ok(&self, c: &W4cCond, item: &StackItem) -> bool {
        self.w4c_cond_test(c, item.controller, item.source, Some(item))
            .unwrap_or(false)
    }

    /// `None`: it needs the stack entry and there's none.
    fn w4c_cond_test(
        &self,
        c: &W4cCond,
        p: PlayerId,
        source: ObjId,
        item: Option<&StackItem>,
    ) -> Option<bool> {
        let test = |c: &W4cCond| self.w4c_cond_test(c, p, source, item);
        let yes = match *c {
            W4cCond::Not(c) => return test(c).map(|b| !b),
            W4cCond::All(all) => return all_of(all.iter().map(test)),
            W4cCond::Any(any) => return all_of(any.iter().map(|c| test(c).map(|b| !b))).map(|b| !b),
            W4cCond::Is(c) => {
                let ability = Ability {
                    condition: Some(c.clone()),
                    ..Ability::default()
                };
                self.condition_holds(&ability, p, source)
            }
            W4cCond::AtLeast(who, count, n) => {
                self.w4c_cond_who(p, who, |q| self.w4c_cond_count(q, count, source) >= n)
            }
            W4cCond::AtMost(who, count, n) => {
                self.w4c_cond_who(p, who, |q| self.w4c_cond_count(q, count, source) <= n)
            }
            W4cCond::AnOpponentHasMore { count, by } => {
                let mine = self.w4c_cond_count(p, count, source);
                self.opponents(p)
                    .any(|q| self.w4c_cond_count(q, count, source) >= mine + by)
            }
            W4cCond::CreaturesDiedAtLeast(n) => {
                let (turn, died) = self.creatures_died;
                n == 0 || (turn == self.turn && died >= n)
            }
            W4cCond::ACreatureAttacked => self.attacked_this_turn.iter().any(|&a| a),
            W4cCond::CreatureEnteredUnderAnOpponent => self.opponents(p).any(|q| {
                let (turn, n) = self.creatures_entered[q];
                turn == self.turn && n > 0
            }),
            W4cCond::CardLeftYourGraveyard => self.graveyard_left_this_turn[p],
            W4cCond::YouCycledAtLeast(n) => {
                let (turn, cycled) = &self.w4ccond.cycled;
                n == 0 || (*turn == self.turn && cycled[p] >= n)
            }
            W4cCond::YouGainedLife => self.life_gained_this_turn[p] > 0,
            W4cCond::Revealed(kind) => self.w4c_cond_revealed().is_some_and(|c| {
                let t = self.def_of(c).types;
                match kind {
                    W4cCondCard::Creature => t.creature,
                    W4cCondCard::Land => t.land,
                    W4cCondCard::BasicLand => t.land && t.basic,
                    W4cCondCard::NoncreatureNonland => !t.creature && !t.land,
                }
            }),
            W4cCond::SourceStillHere => {
                let item = item?;
                self.obj(source).zone == Zone::Battlefield && self.still_same_source(item)
            }
            W4cCond::SourceModified => {
                let now = |g: &Game| g.lph_is_modified(source);
                self.w4c_cond_source(source, item?, now, |l| l.modified)
            }
            W4cCond::SourcePowerAtLeast(n) => {
                let now = |g: &Game| g.power(source) >= n;
                self.w4c_cond_source(source, item?, now, |l| l.power >= n)
            }
            W4cCond::SpellWasForetold => {
                let item = item?;
                // A foretold card's zone-change count is noted in exile; as a spell it's one more. A
                // copy of the spell has the same source and count, and was foretold too (CR 707.10).
                self.foretold
                    .iter()
                    .any(|&(c, z)| c == source && item.source_zcc == Some(z + 1))
            }
            W4cCond::ThatLandIs(sub) => {
                let land = item?.extra;
                land.is_some_and(|l| {
                    if self.obj(l).zone == Zone::Battlefield {
                        return self.has_subtype(l, sub);
                    }
                    self.w4ccond
                        .left
                        .iter()
                        .find(|e| e.id == l)
                        .is_some_and(|e| (0..5).any(|i| e.basic_types[i] && BASIC_LAND_TYPES[i] == sub))
                })
            }
            W4cCond::SlotIs {
                slot,
                power,
                toughness,
            } => match item?.targets.get(slot as usize) {
                Some(&Chosen::Object(x, z)) => {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield
                        && o.zcc == z
                        && self.types_of(x).creature
                        && (self.power(x), self.toughness(x)) == (power, toughness)
                }
                _ => false,
            },
            W4cCond::ExiledWithSourceManaValuesAtLeast(n) => {
                let zcc = item?.source_zcc;
                let mut values: Vec<u32> = self
                    .w4ccond
                    .exiled_with
                    .iter()
                    .filter(|e| e.source == source && zcc == Some(e.source_zcc))
                    .filter(|e| self.obj(e.card).zone == Zone::Exile && self.obj(e.card).zcc == e.card_zcc)
                    .map(|e| self.def_of(e.card).cost.mana_value())
                    .collect();
                values.sort_unstable();
                values.dedup();
                values.len() >= n
            }
        };
        Some(yes)
    }

    /// A fact about the source: as it is while it's still the same object, else as it last existed
    /// (CR 608.2h). An ability about to go on the stack has no zone-change count yet.
    fn w4c_cond_source(
        &self,
        source: ObjId,
        item: &StackItem,
        now: impl Fn(&Game) -> bool,
        last: impl Fn(&Left) -> bool,
    ) -> bool {
        let same = |zcc: u32| item.source_zcc.is_none_or(|z| z == zcc);
        let o = self.obj(source);
        if o.zone == Zone::Battlefield && same(o.zcc) {
            return now(self);
        }
        self.w4ccond
            .left
            .iter()
            .any(|l| l.id == source && same(l.zcc) && last(l))
    }

    fn w4c_cond_who(&self, p: PlayerId, who: W4cCondWho, ok: impl Fn(PlayerId) -> bool) -> bool {
        match who {
            W4cCondWho::You => ok(p),
            W4cCondWho::AnOpponent => self.opponents(p).any(ok),
        }
    }

    fn w4c_cond_count(&self, q: PlayerId, count: W4cCondCount, source: ObjId) -> i32 {
        let n = match count {
            W4cCondCount::Life => return self.players[q].life,
            W4cCondCount::Creatures => self.creatures(q).count(),
            W4cCondCount::OtherCreatures => self.creatures(q).filter(|&c| c != source).count(),
            W4cCondCount::LegendaryCreatures => {
                self.creatures(q).filter(|&c| self.types_of(c).legendary).count()
            }
            W4cCondCount::CreaturesWithToughnessAtLeast(n) => {
                self.creatures(q).filter(|&c| self.toughness(c) >= n).count()
            }
            W4cCondCount::DifferentPowers => {
                let mut powers: Vec<i32> = self.creatures(q).map(|c| self.power(c)).collect();
                powers.sort_unstable();
                powers.dedup();
                powers.len()
            }
            W4cCondCount::Party => self.lppd_party_size(q) as usize,
            W4cCondCount::Lands => self.permanents(q).filter(|&x| self.types_of(x).land).count(),
            W4cCondCount::PermanentsOfColor(c) => self
                .permanents(q)
                .filter(|&x| self.colors_of(x)[c as usize])
                .count(),
            W4cCondCount::LibraryCards => self.players[q].library.len(),
            W4cCondCount::GraveyardCards => self.players[q].graveyard.len(),
            W4cCondCount::GraveyardCardTypes => {
                // Battle is a card type too (CR 205.2a); the older count leaves it out.
                let battle = self.players[q]
                    .graveyard
                    .iter()
                    .any(|&c| self.def_of(c).types.battle);
                self.graveyard_card_types(q) + usize::from(battle)
            }
        };
        n as i32
    }

    // ---- Hooks ----

    /// `id` is about to leave the battlefield (`Game::move_to`).
    pub(super) fn w4c_cond_leaving(&mut self, id: ObjId) {
        let left = Left {
            id,
            zcc: self.obj(id).zcc,
            modified: self.lph_is_modified(id),
            power: self.power(id),
            basic_types: std::array::from_fn(|i| self.has_subtype(id, BASIC_LAND_TYPES[i])),
        };
        self.w4ccond.left.retain(|l| l.id != id);
        self.w4ccond.left.push(left);
    }

    /// `p` discarded `card` to pay for its ability `a`: counted if that's cycling (CR 702.29).
    pub(super) fn w4c_cond_discarded_itself(&mut self, p: PlayerId, card: ObjId, a: &Activated) {
        if !W3cDAbilityCost::is_cycling(self.def_of(card), a) {
            return;
        }
        let (turn, cycled) = &mut self.w4ccond.cycled;
        if *turn != self.turn {
            (*turn, *cycled) = (self.turn, Default::default());
        }
        cycled[p] += 1;
    }

    /// "At the beginning of each end step" on cards in graveyards.
    pub(super) fn w4c_cond_end_step(&mut self) {
        for q in self.apnap().collect::<Vec<_>>() {
            for c in self.players[q].graveyard.clone() {
                for n in 0..self.def_of(c).triggers.len() {
                    if self.def_of(c).triggers[n].when == When::W4cCondEndStepFromGraveyard {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            ..Game::casting(c, q)
                        });
                    }
                }
            }
        }
    }

    /// `Filter::w4c_cond_cycling`: a card with a cycling ability.
    pub(super) fn w4c_cond_has_cycling(&self, card: ObjId) -> bool {
        let d = self.def_of(card);
        d.activated.iter().any(|a| W3cDAbilityCost::is_cycling(d, a))
    }

    // ---- Effects ----

    /// The revealed card, if it hasn't moved.
    fn w4c_cond_revealed(&self) -> Option<ObjId> {
        let (c, zcc) = self.w4ccond.revealed?;
        (self.obj(c).zone == Zone::Library && self.obj(c).zcc == zcc).then_some(c)
    }

    fn w4c_cond_ask(&mut self, player: PlayerId, decision: Decision, ask: Ask) {
        if self.has_left(player) {
            return;
        }
        self.w4ccond.asked = Some(Asked {
            player,
            decision: decision.clone(),
            ask,
        });
        self.ask(player, decision);
    }

    pub(super) fn w4c_cond_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCondEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cCondEffect::RevealTop => {
                self.w4ccond.revealed = self.players[p].library.last().map(|&c| (c, self.obj(c).zcc));
            }
            W4cCondEffect::PutRevealedOntoBattlefield { tapped } => {
                let Some(c) = self.w4c_cond_revealed() else {
                    return;
                };
                if tapped {
                    self.grpd.enter_tapped.push(c); // tapped as it enters (CR 614.1c)
                }
                self.move_to_under(c, p);
                if tapped {
                    self.grpd.enter_tapped.retain(|&x| x != c);
                }
            }
            W4cCondEffect::ReturnChosenType { up_to } => {
                let all = self.w4c_cond_item_ok(&W4cCond::SpellWasForetold, item);
                let options = self.w4c_cond_type_options(p);
                if !options.is_empty() {
                    let ask = Decision::ChooseCreatureType { card: src, options };
                    self.w4c_cond_ask(p, ask, Ask::Type { up_to, all });
                }
            }
            W4cCondEffect::ExileFromHandWithSource => {
                if !self.players[p].hand.is_empty() {
                    let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                    let ask = Ask::ExileWith { source: src, zcc };
                    self.w4c_cond_ask(p, Decision::ExileCardFromHand, ask);
                }
            }
            W4cCondEffect::GainKeywordsYourCreaturesHave(list) => {
                if !self.w4c_cond_item_ok(&W4cCond::SourceStillHere, item) {
                    return;
                }
                let keywords = list
                    .iter()
                    .filter(|&&k| self.creatures(p).any(|c| self.keywords(c).has(k)))
                    .fold(Keywords::NONE, |all, &k| all.with(k));
                self.until_eot.push(Modifier {
                    obj: src,
                    zcc: self.obj(src).zcc,
                    power: 0,
                    toughness: 0,
                    keywords,
                    dies: None,
                });
            }
            W4cCondEffect::ReturnPermanentCard { slot } => {
                if let Some(aura) = self.w4ccond.aura_for_player.take() {
                    // Run again with the player this Aura enchants chosen.
                    if let Some(host) = self.chosen_player.take() {
                        self.w4c_cond_enter_enchanting(aura, p, host);
                    }
                    return;
                }
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.w4c_cond_return(p, c, slot);
                    }
                }
            }
        }
    }

    /// Creature types worth naming: those of the creature cards in `p`'s graveyard first, so that no
    /// useful one is cut off, then the others `p` knows.
    fn w4c_cond_type_options(&self, p: PlayerId) -> Vec<String> {
        let mut options: Vec<String> = self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.creature)
            .flat_map(|&c| self.def_of(c).subtypes.iter().cloned())
            .collect();
        options.sort();
        options.dedup();
        for t in self.creature_types_known_to(p) {
            if !options.contains(&t) {
                options.push(t);
            }
        }
        options.truncate(200); // `Action::Mode` holds a u8
        options
    }

    /// Asks for another creature card of type `ty`, or returns the chosen ones together.
    fn w4c_cond_next_of_type(&mut self, p: PlayerId, ty: String, left: u8, chosen: Vec<ObjId>) {
        let cards: Vec<ObjId> = self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature && self.has_subtype(c, &ty) && !chosen.contains(&c))
            .collect();
        if left > 0 && !cards.is_empty() {
            let ask = Decision::LookPick {
                cards,
                pick: Pick::Any,
                to: LookTo::Battlefield,
                rest: None,
            };
            return self.w4c_cond_ask(p, ask, Ask::Another { ty, left, chosen });
        }
        for &c in &chosen {
            self.move_to_under(c, p);
        }
        self.entered_together(&chosen); // all at once (CR 603.6a)
    }

    /// `ReturnPermanentCard` for card `c`.
    fn w4c_cond_return(&mut self, p: PlayerId, c: ObjId, slot: u8) {
        let d = self.def_of(c);
        if d.reanimating_aura {
            // Animate Dead: it enters enchanting a creature card in a graveyard.
            let cards: Vec<ObjId> = self
                .seats()
                .flat_map(|q| self.players[q].graveyard.clone())
                .filter(|&x| x != c && self.def_of(x).types.creature)
                .collect();
            if !cards.is_empty() {
                let ask = Decision::LookPick {
                    cards,
                    pick: Pick::Any,
                    to: LookTo::Battlefield,
                    rest: Some(LookRest::GraveyardTakeOne), // no "none of them"
                };
                self.w4c_cond_ask(p, ask, Ask::GraveyardHost { aura: c });
            }
            return;
        }
        if !d.aura {
            return self.move_to_under(c, p);
        }
        let filter = d.spell.as_ref().and_then(|s| s.targets.first()).copied();
        let Some(f) = filter.filter(|f| f.players) else {
            // Its owner is `p`: the card came from their graveyard.
            return self.lpt_graveyard_permanents_enter(vec![c], Vec::new(), Vec::new(), false);
        };
        let f = Filter {
            triggering: true, // not targeted
            ..f
        };
        let players: Vec<PlayerId> = self
            .apnap()
            .filter(|&q| self.target_ok(&f, p, Target::Player(q)))
            .collect();
        match players[..] {
            [] => {}
            [q] => self.w4c_cond_enter_enchanting(c, p, q),
            _ => {
                self.w4ccond.aura_for_player = Some(c);
                if let Some(r) = self.resolving.as_mut() {
                    let again = W4cCondEffect::ReturnPermanentCard { slot };
                    r.remaining.push_front(Effect::LaneW4cCond(again));
                }
                let purpose = PlayerPurpose::Player;
                let ask = if players.contains(&p) {
                    Decision::ChoosePlayer { purpose }
                } else {
                    Decision::ChooseOpponent { purpose }
                };
                self.ask(p, ask);
            }
        }
    }

    /// The Aura card `aura` enters under `p`'s control enchanting player `q`.
    fn w4c_cond_enter_enchanting(&mut self, aura: ObjId, p: PlayerId, q: PlayerId) {
        if self.obj(aura).zone != Zone::Graveyard {
            return;
        }
        self.move_to_under(aura, p);
        if self.obj(aura).zone == Zone::Battlefield {
            self.obj_mut(aura).enchanted_player = Some(q);
        }
    }

    /// The answer to one of the lane's questions: `true` if it was ours.
    pub(super) fn w4c_cond_decide(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        match &self.w4ccond.asked {
            Some(w) if w.player == p && w.decision == *d => {}
            _ => return false,
        }
        let ask = self.w4ccond.asked.take().expect("asked").ask;
        match (ask, a) {
            (Ask::Type { up_to, all }, Action::Mode(i)) => {
                if let Decision::ChooseCreatureType { options, .. } = d {
                    let ty = options[i as usize].clone();
                    if all {
                        self.reanimate_all_of_type(p, &ty);
                    } else {
                        self.w4c_cond_next_of_type(p, ty, up_to, Vec::new());
                    }
                }
            }
            (Ask::Another { ty, left, mut chosen }, Action::Pick(c)) => {
                chosen.push(c);
                self.w4c_cond_next_of_type(p, ty, left - 1, chosen);
            }
            (Ask::Another { ty, chosen, .. }, _) => self.w4c_cond_next_of_type(p, ty, 0, chosen),
            (Ask::ExileWith { source, zcc }, Action::Pick(c)) => {
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let link = ExiledWith {
                        source,
                        source_zcc: zcc,
                        card: c,
                        card_zcc: self.obj(c).zcc,
                    };
                    self.w4ccond.exiled_with.push(link);
                }
            }
            (Ask::GraveyardHost { aura }, Action::Pick(x)) => {
                let zcc = self.obj(x).zcc;
                self.move_to_under(aura, p);
                if self.obj(aura).zone == Zone::Battlefield {
                    self.obj_mut(aura).attached_to = Some((x, zcc));
                    self.reanimate_attach(aura, x, p);
                }
            }
            _ => {}
        }
        true
    }
}
