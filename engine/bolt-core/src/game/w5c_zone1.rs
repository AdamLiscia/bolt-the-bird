//! Push 5 core, lane zone1: casting and playing cards from a hand, the top of a library, a graveyard
//! or exile, for parked demand cards. Nothing here is read by a card that doesn't opt in
//! (`W5cZone1Ext`, `Effect::LaneW5cZone1`, `When::LaneW5cZone1`,
//! `Pick::W5cZone1PlainsOrSmallPermanent`), so no existing
//! card or game changes; every choice is the player's, through actions and decisions that already
//! exist.
//!
//! - **Once during each of your turns** ([`W5cZone1Ext::once`], a [`W5cZ1Once`]): "you may cast an
//!   instant or sorcery spell from your hand without paying its mana cost" (Zaffai and the
//!   Tempests), "an artifact creature spell from your graveyard ... it enters with a finality
//!   counter" (Overflow Submatrix), "an artifact spell from the top of your library" (Zefram
//!   Cochrane). Offered from priority as `Action::CastWith(card, source)` where the card could be
//!   cast that way now (its own timing, targets and costs, priced on a copy of the game, as lane E's
//!   ways are); taking it opens a one-card cast window (`Pending::FreeCast`) where the player casts
//!   it in any of its ways. The permission is used up once a spell is cast with it.
//! - **Free from hand by mana value** ([`W5cZone1Ext::free_from_hand_mv_at_most_creatures`]):
//!   "You may cast spells with mana value less than or equal to the number of creatures you control
//!   from your hand without paying their mana costs." (Omnipresence), in `Game::spell_cost` as
//!   Omniscience is (an X spell's X is 0; an Adventure or Omen half's own mana value).
//! - **Casts as an ability resolves** ([`W5cZone1Effect::CastNow`]): one spell, free or not, from
//!   your hand, the top N cards of your library (the rest to the bottom in a random order), the top
//!   card, or your graveyard (exiled instead of going to a graveyard), with a mana value cap: fixed,
//!   the source's power, the number of attacking creatures, or an odd mana value; "if you don't cast
//!   it, draw a card". A pass casts nothing.
//! - **Exiled cards to play** ([`W5cZone1Effect::ExileThatPlayersTopGainLifeCastAnyColor`]: Daxos;
//!   [`W5cZone1Effect::ExileTopUntilNonlandPlayThisTurn`]: Exploratory Mission).
//! - **"If ..." for the rest of an effect** ([`W5cZone1Effect::OnlyIf`]): "if this spell was cast
//!   from your hand", "if this has N or more quest counters on it".
//! - **"Can't be blocked by creatures with power N or greater"**
//!   ([`W5cZone1Ext::not_blocked_by_power_at_least`]).
//! - **Entering**: "Spacecraft you control enter with N additional charge counters on them"
//!   ([`W5cZone1Ext::spacecraft_extra_charge`]); "Whenever a nonland permanent an opponent owns enters
//!   the battlefield under your control, they lose life equal to its mana value"
//!   ([`W5cZone1When::OpponentOwnedNonlandEntersUnderYou`]).
//! - **Exiled for their owners**: "Exile target nonland permanent and the top card of your library.
//!   For each of those cards, its owner may play it until the end of their next turn."
//! - **A look-at pick**: "a Plains card or nonland permanent card with mana value 3 or less"
//!   (`Pick::W5cZone1PlainsOrSmallPermanent`).
//!
//! Caps:
//! - A once-each-turn permission isn't offered for a card whose own casting already names the same
//!   permanent with `Action::CastWith` (an additional cost paid with that permanent): that action
//!   stays the card's own.
//! - Omnipresence doesn't make a modal double-faced card's back face free.

use super::*;
use crate::game::w3c_e::W3cECards;

/// Where a once-each-turn permission's cards are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ1Zone {
    Hand,
    Graveyard,
    /// The top card of your library.
    Top,
}

/// "Once during each of your turns, you may cast a [cards] spell from [zone]".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W5cZ1Once {
    pub zone: W5cZ1Zone,
    pub cards: W3cECards,
    /// "Without paying its mana cost."
    pub free: bool,
    /// "That [permanent] enters with a finality counter on it."
    pub finality: bool,
}

/// The lane's text on a card (`LpPbExt::w5c_zone1`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cZone1Ext {
    /// A once-each-turn cast permission.
    pub once: Option<W5cZ1Once>,
    /// Omnipresence.
    pub free_from_hand_mv_at_most_creatures: bool,
    /// "[This] can't be blocked by creatures with power N or greater." (Daxos of Meletis)
    pub not_blocked_by_power_at_least: Option<i32>,
    /// "Spacecraft you control enter with N additional charge counters on them." (Zefram Cochrane)
    pub spacecraft_extra_charge: i32,
}

impl W5cZone1Ext {
    fn any(&self) -> bool {
        self.once.is_some()
            || self.free_from_hand_mv_at_most_creatures
            || self.not_blocked_by_power_at_least.is_some()
            || self.spacecraft_extra_charge > 0
    }
}

/// Where [`W5cZone1Effect::CastNow`] finds its cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ1Pool {
    Hand,
    /// The top N cards of your library, which you look at; those not cast go to the bottom of it in
    /// a random order.
    TopOfLibrary(u8),
    /// The top card of your library (revealed); it stays there if it isn't cast.
    TopCard,
    YourGraveyard,
}

/// A cap on the mana value of a [`W5cZone1Effect::CastNow`] spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ1Mv {
    Any,
    AtMost(u8),
    /// At most the source's power (as it last was on the battlefield).
    AtMostSourcePower,
    /// At most the number of attacking creatures.
    AtMostAttackers,
    /// "If its mana value is odd": the card's.
    Odd,
}

/// What [`W5cZone1Effect::CastNow`] does once the spell is cast or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ1Then {
    Nothing,
    /// "If you don't cast it, draw a card."
    DrawIfNotCast,
}

/// [`W5cZone1Effect::OnlyIf`]'s conditions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZ1If {
    /// "If this spell was cast from your hand."
    CastFromHand,
    /// "If [the source] has N or more quest counters on it."
    SourceQuestAtLeast(i32),
}

/// The lane's triggers ([`When::LaneW5cZone1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZone1When {
    /// "Whenever a nonland permanent an opponent owns enters the battlefield under your control": the
    /// trigger is about that opponent, its amount the permanent's mana value.
    OpponentOwnedNonlandEntersUnderYou,
}

/// The lane's effects ([`Effect::LaneW5cZone1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cZone1Effect {
    /// "You may cast a [cards] spell [with mana value ...] from among [pool] [without paying its
    /// mana cost]."
    CastNow {
        pool: W5cZ1Pool,
        cards: W3cECards,
        mv: W5cZ1Mv,
        free: bool,
        /// "If that spell would be put into your graveyard, exile it instead."
        exile_after: bool,
        then: W5cZ1Then,
    },
    /// "Exile the top card of that player's library. You gain life equal to that card's mana value.
    /// Until end of turn, you may cast that card and you may spend mana as though it were mana of
    /// any color to cast that spell." (Daxos of Meletis)
    ExileThatPlayersTopGainLifeCastAnyColor,
    /// "Exile cards from the top of your library until you exile a nonland card. You may play that
    /// card this turn." (Exploratory Mission)
    ExileTopUntilNonlandPlayThisTurn,
    /// The rest of the effects happen only if this holds as it resolves.
    OnlyIf(W5cZ1If),
    /// "They lose life equal to its mana value": the player the trigger is about loses its amount.
    ThatPlayerLosesAmount,
    /// "Exile target nonland permanent [in this slot] ... its owner may play it until the end of their
    /// next turn." (Suspend Aggression, with [`Self::ExileYourTopOwnerPlaysUntilTheirNextTurn`])
    ExileSlotOwnerPlaysUntilTheirNextTurn(u8),
    /// "... and the top card of your library. For each of those cards, its owner may play it until
    /// the end of their next turn."
    ExileYourTopOwnerPlaysUntilTheirNextTurn,
}

/// A once-each-turn permission being used: the card, its zone-change count, the permanent and its
/// zone-change count.
#[derive(Clone, Copy, Debug)]
struct Using {
    card: ObjId,
    zcc: u32,
    source: ObjId,
    source_zcc: u32,
    once: W5cZ1Once,
}

/// A `CastNow` window.
#[derive(Clone, Debug)]
struct Window {
    player: PlayerId,
    cards: Vec<(ObjId, u32)>,
    free: bool,
    exile_after: bool,
    then: W5cZ1Then,
    /// Cast from the library.
    library: bool,
    /// To the bottom of `player`'s library in a random order as it closes, if still there.
    rest: Vec<(ObjId, u32)>,
    cast: bool,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cZone1State {
    /// A card with `W5cZone1Ext` text is in the game, or one of the lane's effects resolved.
    pub on: bool,
    /// Once-each-turn permissions used: (the permanent, its zone-change count, the turn).
    used: Vec<(ObjId, u32, u32)>,
    using: Option<Using>,
    window: Option<Window>,
    /// The spell cast with a finality permission, on its way to the stack.
    finality: Option<ObjId>,
    /// Pricing a permission's cards on a copy of the game: the cards it offers.
    trial: Option<Vec<ObjId>>,
}

/// The card an action casts, if it's a cast.
fn cast_card(a: &Action) -> Option<ObjId> {
    match *a {
        Action::Cast(c)
        | Action::CastKicked(c)
        | Action::CastWith(c, _)
        | Action::CastFlashback(c)
        | Action::CastModal(c, _)
        | Action::CastAlternative(c)
        | Action::CastX(c, _)
        | Action::CastOmen(c) => Some(c),
        _ => None,
    }
}

impl Game {
    pub(super) fn w5cz1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cz1.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_zone1.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cZone1(_)))
        });
    }

    fn w5cz1_ext(&self, id: ObjId) -> &W5cZone1Ext {
        &self.def_of(id).lp_pb.w5c_zone1
    }

    // ---- once during each of your turns ----

    /// Whether card `c` is one of `cards` (lane E's kinds; the card as it is now).
    fn w5cz1_matches(&self, cards: W3cECards, c: ObjId) -> bool {
        self.w3ce_matches(cards, c)
    }

    /// The permanents whose once-each-turn permission `p` can use now, with it.
    fn w5cz1_open_permissions(&self, p: PlayerId) -> Vec<(ObjId, W5cZ1Once)> {
        if p != self.active {
            return Vec::new();
        }
        let turn = self.turn;
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.w5cz1_ext(x).once.map(|o| (x, o)))
            .filter(|&(x, _)| {
                let z = self.obj(x).zcc;
                !self
                    .w5cz1
                    .used
                    .iter()
                    .any(|e| e.0 == x && e.1 == z && e.2 == turn)
            })
            .collect()
    }

    /// The cards a permission covers, where they are now.
    fn w5cz1_covered(&self, p: PlayerId, once: W5cZ1Once) -> Vec<ObjId> {
        let from: Vec<ObjId> = match once.zone {
            W5cZ1Zone::Hand => self.players[p].hand.clone(),
            W5cZ1Zone::Graveyard => self.players[p].graveyard.clone(),
            W5cZ1Zone::Top => self.players[p].library.last().copied().into_iter().collect(),
        };
        let limit = FreeLimit::spells(once.cards);
        from.into_iter()
            .filter(|&c| !self.def_of(c).types.land && self.w4fc_any(c, limit))
            .collect()
    }

    /// The trial cards a copy of the game is pricing (as `priority_actions`' candidates).
    pub(super) fn w5cz1_trial_cards(&self, p: PlayerId) -> Vec<ObjId> {
        let Some(cards) = &self.w5cz1.trial else {
            return Vec::new();
        };
        cards
            .iter()
            .copied()
            .filter(|&c| {
                self.obj(c).owner == p && matches!(self.obj(c).zone, Zone::Graveyard | Zone::Library)
            })
            .collect()
    }

    /// Whether the casting action goes with a permission: when it's free, no alternative cost
    /// (CR 118.9a: not with another alternative cost, so no sneak or web-slinging either) and no X
    /// above 0 (CR 107.3b).
    fn w5cz1_allows(&self, p: PlayerId, free: bool, a: &Action) -> bool {
        if matches!(a, Action::CastFlashback(_)) {
            return false; // flashback is a permission of its own, not this one
        }
        if !free {
            return true;
        }
        match *a {
            Action::CastAlternative(_) | Action::CastX(_, 1..) => false,
            Action::CastWith(c, x) => {
                !(self.lppb_sneaks(c) || (self.grpd.web && self.grpd_web_slings(p, c, x)))
            }
            _ => true,
        }
    }

    /// `Action::CastWith(card, permanent)` for each card a once-each-turn permission lets `p` cast
    /// now (its own timing, targets and costs, priced on a copy).
    pub(super) fn w5cz1_priority(&self, p: PlayerId, v: &mut Vec<Action>) {
        if self.w5cz1.trial.is_some() || self.cant_cast_now(p) {
            return;
        }
        // The cheap checks first (on your turn, unused this turn, a covered card where it must be,
        // not the card's own use of that permanent), so a copy is made only when there is a card to
        // price; one copy prices every permission whose cards don't overlap.
        let mut open: Vec<(ObjId, W5cZ1Once, Vec<ObjId>)> = Vec::new();
        for (x, once) in self.w5cz1_open_permissions(p) {
            let graveyard = once.zone == W5cZ1Zone::Graveyard;
            let cards: Vec<ObjId> = self
                .w5cz1_covered(p, once)
                .into_iter()
                .filter(|&c| {
                    // the card's own use of that permanent (see the caps)
                    !self
                        .cast_modes(p, c, graveyard)
                        .iter()
                        .any(|m| m.0 == Action::CastWith(c, x))
                })
                .collect();
            if !cards.is_empty() {
                open.push((x, once, cards));
            }
        }
        if open.is_empty() {
            return;
        }
        let mut all: Vec<ObjId> = open.iter().flat_map(|e| e.2.iter().copied()).collect();
        let n = all.len();
        all.sort_unstable();
        all.dedup();
        let groups: Vec<Vec<usize>> = if all.len() == n {
            vec![(0..open.len()).collect()]
        } else {
            (0..open.len()).map(|i| vec![i]).collect()
        };
        for group in groups {
            let mut g = self.clone();
            let mut trial = Vec::new();
            for &i in &group {
                let (_, once, cards) = &open[i];
                if once.free {
                    for &c in cards {
                        g.obj_mut(c).cast_free = true;
                    }
                }
                g.w4fc_allow(cards, FreeLimit::spells(once.cards));
                trial.extend(cards.iter().copied());
            }
            g.w5cz1.trial = Some(trial);
            let casts = g.priority_actions(p);
            for &i in &group {
                let (x, once, cards) = &open[i];
                for &c in cards {
                    let ok = casts
                        .iter()
                        .any(|a| cast_card(a) == Some(c) && self.w5cz1_allows(p, once.free, a));
                    if ok && !v.contains(&Action::CastWith(c, *x)) {
                        v.push(Action::CastWith(c, *x));
                    }
                }
            }
        }
    }

    /// Whether `Action::CastWith(c, x)` by `p` uses `x`'s once-each-turn permission for `c`.
    pub(super) fn w5cz1_casts_with(&self, p: PlayerId, c: ObjId, x: ObjId) -> bool {
        if self.obj(x).zone != Zone::Battlefield || self.w5cz1.trial.is_some() {
            return false;
        }
        let Some(once) = self.w5cz1_ext(x).once else {
            return false;
        };
        self.w5cz1_open_permissions(p).iter().any(|e| e.0 == x)
            && self.w5cz1_covered(p, once).contains(&c)
            && !self
                .cast_modes(p, c, once.zone == W5cZ1Zone::Graveyard)
                .iter()
                .any(|m| m.0 == Action::CastWith(c, x))
    }

    /// Opens the one-card window to cast `c` with `x`'s permission.
    pub(super) fn w5cz1_use(&mut self, p: PlayerId, c: ObjId, x: ObjId) {
        let Some(once) = self.w5cz1_ext(x).once else {
            return self.give_priority(p);
        };
        self.w5cz1.using = Some(Using {
            card: c,
            zcc: self.obj(c).zcc,
            source: x,
            source_zcc: self.obj(x).zcc,
            once,
        });
        if once.free {
            self.obj_mut(c).cast_free = true;
        }
        self.w4fc_allow(&[c], FreeLimit::spells(once.cards));
        self.free_casts = vec![c];
        self.free_caster = p;
        self.free_casts_one = true;
        self.lppc.must_free_cast = true;
        self.open_free_casts();
    }

    /// Whether `blocker` can't block `attacker` by the attacker's "can't be blocked by creatures with
    /// power N or greater".
    pub(super) fn w5cz1_not_blocked_by(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.w5cz1_ext(attacker)
            .not_blocked_by_power_at_least
            .is_some_and(|n| !self.lost_abilities(attacker) && self.power(blocker) >= n)
    }

    // ---- entering the battlefield ----

    /// `id` is entering the battlefield: "Spacecraft you control enter with N additional charge
    /// counters on them".
    pub(super) fn w5cz1_entered_with(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        if self.has_subtype(id, "Spacecraft") {
            let n: i32 = self
                .permanents(p)
                .filter(|&x| x != id && !self.lost_abilities(x))
                .map(|x| self.w5cz1_ext(x).spacecraft_extra_charge)
                .sum();
            if n > 0 {
                self.obj_mut(id).kind_counters += n;
                self.counters_placed(p, n);
            }
        }
    }

    /// `id` just entered the battlefield: "a nonland permanent an opponent owns enters the
    /// battlefield under your control" triggers.
    pub(super) fn w5cz1_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let owner = self.obj(id).owner;
        if owner == p || self.types_of(id).land || !self.opponents(p).any(|q| q == owner) {
            return;
        }
        let mv = self.w4cmass_mana_value(id); // its mana value as it is now
        let when = When::LaneW5cZone1(W5cZone1When::OpponentOwnedNonlandEntersUnderYou);
        for s in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(s) {
                continue;
            }
            let hits: Vec<usize> = (0..self.def_of(s).triggers.len())
                .filter(|&n| self.def_of(s).triggers[n].when == when)
                .collect();
            for n in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount: mv,
                    about: Some(owner),
                    ..Game::casting(s, p)
                });
            }
        }
    }

    // ---- Omnipresence ----

    /// Whether `p` may cast `c` from their hand free in `mode` (Omnipresence).
    pub(super) fn w5cz1_free_from_hand(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        if mode.x != 0 || mode.alt || mode.flashback {
            return false;
        }
        if self.obj(c).transformed {
            return false; // a modal double-faced card's back face, priced as paid (see the caps)
        }
        let def = self.def_of(c);
        let mv = if mode.mode == Some(OMEN_MODE) {
            def.omen.as_ref().map(|o| o.cost.mana_value())
        } else {
            Some(def.cost.mana_value())
        };
        let Some(mv) = mv else {
            return false;
        };
        let creatures = self.creatures(p).count() as u32;
        mv <= creatures
            && self
                .permanents(p)
                .any(|x| self.w5cz1_ext(x).free_from_hand_mv_at_most_creatures && !self.lost_abilities(x))
    }

    // ---- the cast window ----

    /// Zones a cast window of this lane casts from beyond the engine's own.
    pub(super) fn w5cz1_window_zone(&self, z: Zone) -> bool {
        z == Zone::Library
            && (self.w5cz1.window.as_ref().is_some_and(|w| w.library)
                || self.w5cz1.using.is_some_and(|u| u.once.zone == W5cZ1Zone::Top))
    }

    /// A window's casting actions: never flashback; when free, no alternative cost and no X.
    pub(super) fn w5cz1_window_filter(&self, v: &mut Vec<Action>) {
        if self.w5cz1.window.is_none() && self.w5cz1.using.is_none() {
            return;
        }
        let free = self.w5cz1.window.as_ref().is_some_and(|w| w.free)
            || self.w5cz1.using.is_some_and(|u| u.once.free);
        let p = self.free_caster;
        v.retain(|a| self.w5cz1_allows(p, free, a));
    }

    /// `card` is about to be put on the stack as `p` casts it. Whether it's exiled instead of going to
    /// a graveyard from there.
    pub(super) fn w5cz1_cast(&mut self, p: PlayerId, card: ObjId) -> bool {
        let zcc = self.obj(card).zcc;
        if let Some(u) = self.w5cz1.using.filter(|u| u.card == card && u.zcc == zcc) {
            let turn = self.turn;
            self.w5cz1.used.push((u.source, u.source_zcc, turn));
            if u.once.finality {
                self.w5cz1.finality = Some(card);
            }
            return false;
        }
        match self.w5cz1.window.as_mut() {
            Some(w) if w.player == p && w.cards.iter().any(|e| e.0 == card && e.1 == zcc) => {
                w.cast = true;
                w.exile_after
            }
            _ => false,
        }
    }

    /// `card` is now on the stack.
    pub(super) fn w5cz1_on_stack(&mut self, card: ObjId) {
        if self.w5cz1.finality == Some(card) {
            self.w5cz1.finality = None;
            self.obj_mut(card).enters_with_finality = true;
        }
    }

    /// The engine's cast window is closing.
    pub(super) fn w5cz1_window_closing(&mut self) {
        self.w5cz1.using = None;
        let Some(w) = self.w5cz1.window.take() else {
            return;
        };
        self.w5cz1_rest_to_bottom(w.player, &w.rest);
        if w.then == W5cZ1Then::DrawIfNotCast && !w.cast {
            self.draw(w.player);
        }
    }

    fn w5cz1_rest_to_bottom(&mut self, p: PlayerId, rest: &[(ObjId, u32)]) {
        let there: Vec<ObjId> = rest
            .iter()
            .filter(|&&(c, z)| self.obj(c).zone == Zone::Library && self.obj(c).zcc == z)
            .map(|e| e.0)
            .collect();
        if !there.is_empty() {
            self.put_among_rest(p, there, false);
        }
    }

    // ---- effects ----

    pub(super) fn w5cz1_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cZone1Effect) {
        self.w5cz1.on = true;
        let p = item.controller;
        let src = item.source;
        match e {
            W5cZone1Effect::CastNow {
                pool,
                cards,
                mv,
                free,
                exile_after,
                then,
            } => self.w5cz1_cast_now(item, pool, cards, mv, free, exile_after, then),
            W5cZone1Effect::ExileThatPlayersTopGainLifeCastAnyColor => {
                let q = self.that_player(item);
                let Some(&c) = self.players[q].library.last() else {
                    return;
                };
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone != Zone::Exile {
                    return;
                }
                let mv = self.def_of(c).cost.mana_value() as i32;
                if mv > 0 {
                    self.gain_life(p, mv);
                }
                let turn = self.turn;
                self.w4fc_allow(&[c], FreeLimit::ANY);
                let o = self.obj_mut(c);
                o.playable = Some((p, turn));
                o.playable_cast_only = true;
                o.any_color_mana = true;
            }
            W5cZone1Effect::ExileTopUntilNonlandPlayThisTurn => {
                while let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone != Zone::Exile {
                        break;
                    }
                    if !self.def_of(c).types.land {
                        let turn = self.turn;
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.obj_mut(c).playable = Some((p, turn));
                        break;
                    }
                }
            }
            W5cZone1Effect::ThatPlayerLosesAmount => {
                if let (Some(q), true) = (item.about, item.amount > 0) {
                    self.lose_life(q, item.amount);
                }
            }
            W5cZone1Effect::ExileSlotOwnerPlaysUntilTheirNextTurn(_)
            | W5cZone1Effect::ExileYourTopOwnerPlaysUntilTheirNextTurn => {
                let card = match e {
                    W5cZone1Effect::ExileSlotOwnerPlaysUntilTheirNextTurn(slot) => {
                        Game::slot_object(item, legal, slot)
                    }
                    _ => self.players[p].library.last().copied(),
                };
                if let Some(c) = card {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone != Zone::Exile {
                        return; // a token ceased to exist
                    }
                    let owner = self.obj(c).owner;
                    let until = self.next_turn_of(owner);
                    self.w4fc_allow(&[c], FreeLimit::ANY);
                    self.obj_mut(c).playable = Some((owner, until));
                }
            }
            W5cZone1Effect::OnlyIf(cond) => {
                let holds = match cond {
                    W5cZ1If::CastFromHand => self.obj(src).zone == Zone::Stack && self.obj(src).from_hand,
                    W5cZ1If::SourceQuestAtLeast(n) => self.obj(src).quest >= n,
                };
                if !holds {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn w5cz1_cast_now(
        &mut self,
        item: &StackItem,
        pool: W5cZ1Pool,
        cards: W3cECards,
        mv: W5cZ1Mv,
        free: bool,
        exile_after: bool,
        then: W5cZ1Then,
    ) {
        let p = item.controller;
        let src = item.source;
        let (from, rest): (Vec<ObjId>, Vec<(ObjId, u32)>) = match pool {
            W5cZ1Pool::Hand => (self.players[p].hand.clone(), Vec::new()),
            W5cZ1Pool::TopOfLibrary(n) => {
                let top: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .rev()
                    .take(n as usize)
                    .copied()
                    .collect();
                let rest = top.iter().map(|&c| (c, self.obj(c).zcc)).collect();
                (top, rest)
            }
            W5cZ1Pool::TopCard => (
                self.players[p].library.last().copied().into_iter().collect(),
                Vec::new(),
            ),
            W5cZ1Pool::YourGraveyard => (self.players[p].graveyard.clone(), Vec::new()),
        };
        let max = match mv {
            W5cZ1Mv::Any | W5cZ1Mv::Odd => u32::MAX,
            W5cZ1Mv::AtMost(n) => u32::from(n),
            W5cZ1Mv::AtMostSourcePower => {
                let power = if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power
                };
                power.max(0) as u32
            }
            W5cZ1Mv::AtMostAttackers => self.combat.as_ref().map_or(0, |c| {
                c.attackers
                    .iter()
                    .filter(|&&x| self.obj(x).zone == Zone::Battlefield && self.types_of(x).creature)
                    .count() as u32
            }),
        };
        // "That card" (its mana value odd) is cast in any of its ways; "a spell with mana value N or
        // less" is about the half or face being cast (game/w4c_freecast.rs).
        let limit = if mv == W5cZ1Mv::Odd {
            FreeLimit::ANY
        } else {
            FreeLimit::new(max, cards)
        };
        let castable: Vec<ObjId> = from
            .into_iter()
            .filter(|&c| !self.def_of(c).types.land)
            .filter(|&c| {
                if mv == W5cZ1Mv::Odd {
                    self.w5cz1_matches(cards, c) && self.def_of(c).cost.mana_value() % 2 == 1
                } else {
                    self.w4fc_any(c, limit)
                }
            })
            .collect();
        if castable.is_empty() {
            self.w5cz1_rest_to_bottom(p, &rest);
            if then == W5cZ1Then::DrawIfNotCast {
                self.draw(p);
            }
            return;
        }
        for &c in &castable {
            self.obj_mut(c).cast_free = free;
        }
        self.w4fc_allow(&castable, limit);
        self.free_casts = castable.clone();
        self.free_caster = p;
        self.free_casts_one = true;
        self.w5cz1.window = Some(Window {
            player: p,
            cards: castable.iter().map(|&c| (c, self.obj(c).zcc)).collect(),
            free,
            exile_after,
            then,
            library: matches!(pool, W5cZ1Pool::TopOfLibrary(_) | W5cZ1Pool::TopCard),
            rest,
            cast: false,
        });
    }

    /// `Pick::W5cZone1PlainsOrSmallPermanent`: a Plains card or a nonland permanent card with mana
    /// value 3 or less.
    pub(super) fn w5cz1_picks(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.subtypes.iter().any(|s| s == "Plains")
            || (d.types.is_permanent() && !d.types.land && d.cost.mana_value() <= 3)
    }
}
