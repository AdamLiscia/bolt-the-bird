//! Push 5 core, lane branch: "if X, Y" / "if you do" / "otherwise" pieces that parked cards asked
//! for. Nothing here is read by a card that doesn't opt in, so no existing card or game changes;
//! every choice is the player's, through decisions that already exist (`Decision::May` through
//! core lane B's `W3cBEffect::May`, `Decision::SacrificeOneOf`, `Decision::PickOneOf`).
//!
//! - **Tracking** (only in a game with a card that sets [`W5cBranchExt::on`]): what happened this
//!   turn that no existing field remembers: scry/surveil, a permanent returned to its owner's hand
//!   from the battlefield, a card put into exile, the permanents that entered under each player's
//!   control, noncombat damage to each player last turn, the creatures that attacked (as objects),
//!   the first spell each player cast this game, and the permanent sacrificed last.
//! - **Conditions** ([`Condition::W5cBranch`] with a [`W5cBranchIf`]): an intervening "if" checked
//!   as a trigger triggers and again as it resolves (CR 603.4), an activation restriction
//!   (`Activated::lpa_only_if`), or a lane post1 "attacks as though it didn't have defender" /
//!   "can't attack unless" condition.
//! - **Branches** ([`W5cBranchEffect::If`]): "If [test], A. Otherwise, B.", pushed to the front of
//!   the resolving ability like core lane B's (CR 608.2c). A test is a [`W5cBranchIf`], a check of
//!   the object in a target slot as it is now ([`W5cBranchSlot`]: scripts put the check before the
//!   effect that moves the object, so "its mana value was" reads it as it last existed), or a
//!   negation.
//! - **Optional costs on resolution**: "You may sacrifice [kinds]. If/When you do, ..." is
//!   `If(CanSacrifice(kinds), [lane B May(Choose, [SacrificeOne(kinds), ...])])`: nothing is asked
//!   when there's nothing to sacrifice, and the player picks which one with
//!   `Decision::SacrificeOneOf`. The mandatory "sacrifice a [kinds]" is [`W5cBranchEffect::SacrificeOne`].
//! - **Library and graveyard**: "Return a [kinds] card from your graveyard to your hand. If you
//!   can't, ..." ([`W5cBranchEffect::ReturnCardElse`]); the top card to the battlefield or the hand
//!   ([`W5cBranchEffect::TopTo`], with [`W5cBranchIf::TopOfLibrary`] for "if it's a land card").
//! - **Graveyard return** ([`W5cBranchEffect::ReturnSourceWithFinality`]): "Return this card from
//!   your graveyard to the battlefield with a finality counter on it."
//!
//! Caps:
//! - "Entered the battlefield under your control this turn" reads the card's (or token's) printed
//!   card types and subtypes, not ones a continuous effect gave it.
//! - [`W5cBranchSlot::DealtDamageThisTurn`] reads damage marked on the creature, so a creature
//!   dealt damage only by a source with infect or wither (-1/-1 counters, no marked damage) reads
//!   as not dealt damage.
//! - [`W5cBranchTest::ExtraHadSubtype`] reads only a permanent that left the battlefield (a
//!   sacrificed one), with the subtypes its card asks for in [`W5cBranchExt::watch_subtypes`].

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_branch`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cBranchExt {
    /// The card uses this lane's conditions or effects: turns the lane's tracking on for the game.
    pub on: bool,
    /// Subtypes a [`W5cBranchTest::ExtraHadSubtype`] on this card asks about (Gowron: "Klingon"),
    /// recorded as any permanent leaves the battlefield.
    pub watch_subtypes: &'static [&'static str],
}

/// Which permanents or cards: any of the card types, subtypes and "token" listed (nothing listed:
/// any), and all of the restrictions (`other`, `nonland`, `mv_at_most`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cBranchKinds {
    pub land: bool,
    pub creature: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub planeswalker: bool,
    /// Any permanent card (artifact, creature, enchantment, land, planeswalker or battle).
    pub permanent: bool,
    pub subtypes: &'static [&'static str],
    pub token: bool,
    /// Not the source ("another").
    pub other: bool,
    pub nonland: bool,
    /// Mana value at most this.
    pub mv_at_most: Option<u32>,
}

impl W5cBranchKinds {
    pub const ANY: W5cBranchKinds = W5cBranchKinds {
        land: false,
        creature: false,
        artifact: false,
        enchantment: false,
        planeswalker: false,
        permanent: false,
        subtypes: &[],
        token: false,
        other: false,
        nonland: false,
        mv_at_most: None,
    };
}

/// The lane's conditions ([`Condition::W5cBranch`]), about the ability's controller ("you") and
/// its source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cBranchIf {
    /// You control a permanent with a counter on it (any kind).
    ControlPermanentWithCounter,
    /// You've scried or surveilled this turn.
    ScriedOrSurveilledThisTurn,
    /// An opponent has been dealt noncombat damage this turn.
    OpponentDealtNoncombatThisTurn,
    /// An opponent was dealt noncombat damage last turn (the turn before this one).
    OpponentDealtNoncombatLastTurn,
    /// A permanent was returned to your hand from the battlefield this turn.
    ReturnedToYourHandThisTurn,
    /// A permanent of these kinds entered the battlefield under your control this turn.
    EnteredUnderYouThisTurn(W5cBranchKinds),
    /// One or more cards were put into exile this turn.
    CardsExiledThisTurn,
    /// A card left your graveyard this turn (`Game::graveyard_left_this_turn`).
    CardLeftYourGraveyardThisTurn,
    /// The source (as this object) attacked this turn.
    SourceAttackedThisTurn,
    /// The source, a spell, is the first spell its controller cast this game.
    FirstSpellThisGame,
    /// The source, a spell, was cast from a graveyard (as a branch test: never for a copy).
    CastFromGraveyard,
    /// The source, a spell, was cast from anywhere other than its owner's hand (as a branch test:
    /// never for a copy, which wasn't cast).
    CastNotFromHand,
    /// An opponent has more cards in hand than you.
    OpponentHasMoreCards,
    /// You control a permanent of these kinds you could sacrifice.
    CanSacrifice(W5cBranchKinds),
    /// You control a permanent of these kinds.
    Control(W5cBranchKinds),
    /// The source has a counter on it (any kind).
    SourceHasACounter,
    /// The top card of your library is one of these.
    TopOfLibrary(W5cBranchKinds),
}

/// A check of the object in a target slot, as it is now ([`W5cBranchTest::Slot`]). An illegal
/// target fails every check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cBranchSlot {
    /// Its mana value is at most this.
    ManaValueAtMost(u32),
    /// It's an attacking creature.
    Attacking,
    Creature,
    Planeswalker,
    /// A legendary enchantment.
    LegendaryEnchantment,
    /// It isn't the source and has this subtype ("if that creature is another Hero").
    OtherWithSubtype(&'static str),
    /// A creature that was dealt damage this turn (damage marked on it, as `Filter::was_dealt_damage`).
    DealtDamageThisTurn,
    /// A creature with power at most this.
    PowerAtMost(i32),
}

/// What a [`W5cBranchEffect::If`] checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cBranchTest {
    Is(W5cBranchIf),
    Slot(u8, W5cBranchSlot),
    /// The permanent sacrificed for the cost (`StackItem::extra`) had this subtype as it last
    /// existed on the battlefield ("If you sacrificed a Klingon this way"); the card lists it in
    /// [`W5cBranchExt::watch_subtypes`].
    ExtraHadSubtype(&'static str),
    Not(&'static W5cBranchTest),
}

/// Where [`W5cBranchEffect::TopTo`] puts the top card of your library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cBranchTo {
    Hand,
    Battlefield,
    BattlefieldTapped,
}

/// The lane's effects ([`Effect::LaneW5cBranch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cBranchEffect {
    /// "If `test`, `then`. Otherwise, `otherwise`." (checked now).
    If {
        test: &'static W5cBranchTest,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// "Sacrifice a [kinds]": the controller picks one (`Decision::SacrificeOneOf`); nothing if
    /// there is none.
    SacrificeOne(W5cBranchKinds),
    /// "Return a [kinds] you control to its owner's hand": the controller picks one
    /// (`Decision::PickOneOf`); nothing if there is none.
    ReturnOne(W5cBranchKinds),
    /// "Return a [kinds] card from your graveyard to your hand. If you can't, `otherwise`." The
    /// controller picks it (`Decision::PickOneOf`).
    ReturnCardElse {
        kinds: W5cBranchKinds,
        otherwise: &'static [Effect],
    },
    /// Put the top card of your library there.
    TopTo(W5cBranchTo),
    /// "Return this card from your graveyard to the battlefield with a finality counter on it."
    ReturnSourceWithFinality,
    /// "each opponent loses life equal to the sacrificed creature's power" (as it last existed).
    OpponentsLoseSacrificedPower,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cBranchState {
    /// Some card in the game has [`W5cBranchExt::on`] (never cleared).
    pub on: bool,
    /// The turn each player last scried or surveilled.
    pub scried: Seats<Option<u32>>,
    /// The turn a permanent was last returned to each player's hand from the battlefield.
    pub returned: Seats<Option<u32>>,
    /// The turn a card was last put into exile.
    pub exiled: Option<u32>,
    /// This turn's entries: (turn, controller, definition).
    pub entered: Vec<(u32, PlayerId, usize)>,
    /// The last two turns each player was dealt noncombat damage, latest first.
    pub noncombat: Seats<(u32, u32)>,
    /// This turn's attackers: (creature, its zone-change count, turn).
    pub attacked: Vec<(ObjId, u32, u32)>,
    /// Each player's first spell this game, as it was on the stack: (card, zone-change count).
    pub first_spell: Seats<Option<(ObjId, u32)>>,
    /// The permanent sacrificed last.
    pub sacrificed: Option<ObjId>,
    /// The subtypes cards in the game ask about as a permanent leaves ([`W5cBranchExt::watch_subtypes`]).
    pub watch: Vec<&'static str>,
    /// Each permanent that left the battlefield, with the watched subtypes it had just before it
    /// left (`Game::has_subtype`: changelings and granted types count).
    pub left_with: Vec<(ObjId, &'static str)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5cbr_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cbr.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_branch.on);
        let subs: Vec<&'static str> = std::iter::once(d)
            .chain(d.back.as_deref())
            .flat_map(|f| f.lp_pb.w5c_branch.watch_subtypes.iter().copied())
            .collect();
        for sub in subs {
            if !self.w5cbr.watch.contains(&sub) {
                self.w5cbr.watch.push(sub);
            }
        }
    }

    /// A permanent is about to leave the battlefield: the watched subtypes it has now.
    pub(super) fn w5cbr_leaving(&mut self, id: ObjId) {
        self.w5cbr.left_with.retain(|&(x, _)| x != id);
        for i in 0..self.w5cbr.watch.len() {
            let sub = self.w5cbr.watch[i];
            if self.has_subtype(id, sub) {
                self.w5cbr.left_with.push((id, sub));
            }
        }
    }

    // ---- tracking (each called only while `w5cbr.on`) ----

    /// `p` scried or surveilled (`When::YouScryOrSurveil` fired).
    pub(super) fn w5cbr_scried(&mut self, p: PlayerId) {
        self.w5cbr.scried[p] = Some(self.turn);
    }

    /// `id` moved from `from` to `to` (at the end of `move_to`).
    pub(super) fn w5cbr_moved(&mut self, id: ObjId, from: Zone, to: Zone) {
        if from == Zone::Battlefield && to == Zone::Hand {
            let owner = self.obj(id).owner;
            self.w5cbr.returned[owner] = Some(self.turn);
        }
        if to == Zone::Exile && from != Zone::Exile && !self.is_token(id) {
            self.w5cbr.exiled = Some(self.turn);
        }
    }

    /// `id` entered the battlefield (`zone_triggers`).
    pub(super) fn w5cbr_entered(&mut self, id: ObjId) {
        let turn = self.turn;
        let (p, def) = (self.obj(id).controller, self.obj(id).def);
        self.w5cbr.entered.retain(|e| e.0 == turn);
        self.w5cbr.entered.push((turn, p, def));
    }

    /// Player `p` was dealt noncombat damage.
    pub(super) fn w5cbr_noncombat(&mut self, p: PlayerId) {
        let turn = self.turn;
        let (a, _) = self.w5cbr.noncombat[p];
        if a != turn {
            self.w5cbr.noncombat[p] = (turn, a);
        }
    }

    /// Creature `c` attacked.
    pub(super) fn w5cbr_attacked(&mut self, c: ObjId) {
        let turn = self.turn;
        self.w5cbr.attacked.retain(|e| e.2 == turn);
        self.w5cbr.attacked.push((c, self.obj(c).zcc, turn));
    }

    /// `p` cast spell `card` (on the stack now); `first`: their first spell this game.
    pub(super) fn w5cbr_spell_cast(&mut self, p: PlayerId, card: ObjId, first: bool) {
        if first {
            self.w5cbr.first_spell[p] = Some((card, self.obj(card).zcc));
        }
    }

    /// `id` was sacrificed.
    pub(super) fn w5cbr_sacrificed(&mut self, id: ObjId) {
        self.w5cbr.sacrificed = Some(id);
    }

    // ---- checks ----

    /// Whether the permanent or card `id` is one of `kinds`, with `source` the ability's source.
    fn w5cbr_is(&self, id: ObjId, kinds: &W5cBranchKinds, source: ObjId) -> bool {
        let t = self.types_of(id);
        let permanent = t.artifact || t.creature || t.enchantment || t.land || t.planeswalker || t.battle;
        let listed = kinds.land
            || kinds.creature
            || kinds.artifact
            || kinds.enchantment
            || kinds.planeswalker
            || kinds.permanent
            || kinds.token
            || !kinds.subtypes.is_empty();
        let any_of = !listed
            || (kinds.land && t.land)
            || (kinds.creature && t.creature)
            || (kinds.artifact && t.artifact)
            || (kinds.enchantment && t.enchantment)
            || (kinds.planeswalker && t.planeswalker)
            || (kinds.permanent && permanent)
            || (kinds.token && self.is_token(id))
            || kinds.subtypes.iter().any(|s| self.has_subtype(id, s));
        any_of
            && !(kinds.other && id == source)
            && !(kinds.nonland && t.land)
            && kinds
                .mv_at_most
                .is_none_or(|n| self.w3ca_mv(id).max(0) as u32 <= n)
    }

    /// Whether a definition's printed types match `kinds` (for what entered this turn).
    fn w5cbr_def_is(&self, def: usize, kinds: &W5cBranchKinds) -> bool {
        let d = &self.defs[def];
        let t = d.types;
        (kinds.land && t.land)
            || (kinds.creature && t.creature)
            || (kinds.artifact && t.artifact)
            || (kinds.enchantment && t.enchantment)
            || (kinds.planeswalker && t.planeswalker)
            || kinds.permanent
            || kinds.subtypes.iter().any(|s| d.subtypes.iter().any(|x| *x == *s))
    }

    /// The permanents of `kinds` that `p` could sacrifice for `source`.
    fn w5cbr_sacrificeable(&self, p: PlayerId, kinds: &W5cBranchKinds, source: ObjId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&c| self.w5cbr_is(c, kinds, source) && !self.cant_be_sacrificed_by(c, p))
            .collect()
    }

    /// The lane's [`W5cBranchIf`] for `p` with `source`.
    pub(super) fn w5cbr_condition(&self, cond: W5cBranchIf, p: PlayerId, source: ObjId) -> bool {
        let turn = self.turn;
        let live = |q: &PlayerId| !self.players[*q].lost && !self.has_left(*q);
        match cond {
            W5cBranchIf::ControlPermanentWithCounter => self
                .permanents(p)
                .any(|x| self.w3ch_counters(x).iter().any(|&(_, n)| n > 0)),
            W5cBranchIf::ScriedOrSurveilledThisTurn => self.w5cbr.scried[p] == Some(turn),
            W5cBranchIf::OpponentDealtNoncombatThisTurn => self.opponents(p).any(|q| {
                let (t, n) = self.noncombat_damage_to_player_turn[q];
                t == turn && n > 0
            }),
            W5cBranchIf::OpponentDealtNoncombatLastTurn => {
                turn > 1
                    && self.opponents(p).any(|q| {
                        let (a, b) = self.w5cbr.noncombat[q];
                        a == turn - 1 || b == turn - 1
                    })
            }
            W5cBranchIf::ReturnedToYourHandThisTurn => self.w5cbr.returned[p] == Some(turn),
            W5cBranchIf::EnteredUnderYouThisTurn(kinds) => self
                .w5cbr
                .entered
                .iter()
                .any(|&(t, q, def)| t == turn && q == p && self.w5cbr_def_is(def, &kinds)),
            W5cBranchIf::CardsExiledThisTurn => self.w5cbr.exiled == Some(turn),
            W5cBranchIf::CardLeftYourGraveyardThisTurn => self.graveyard_left_this_turn[p],
            W5cBranchIf::SourceAttackedThisTurn => {
                let zcc = self.obj(source).zcc;
                self.w5cbr
                    .attacked
                    .iter()
                    .any(|&(c, z, t)| c == source && z == zcc && t == turn)
            }
            W5cBranchIf::FirstSpellThisGame => {
                self.w5cbr.first_spell[p] == Some((source, self.obj(source).zcc))
            }
            W5cBranchIf::CastFromGraveyard => {
                self.obj(source).zone == Zone::Stack && self.obj(source).graveyard_origin
            }
            W5cBranchIf::CastNotFromHand => {
                self.obj(source).zone == Zone::Stack && !self.obj(source).from_hand
            }
            W5cBranchIf::OpponentHasMoreCards => {
                let mine = self.players[p].hand.len();
                self.opponents(p)
                    .filter(live)
                    .any(|q| self.players[q].hand.len() > mine)
            }
            W5cBranchIf::CanSacrifice(kinds) => !self.w5cbr_sacrificeable(p, &kinds, source).is_empty(),
            W5cBranchIf::Control(kinds) => self.permanents(p).any(|c| self.w5cbr_is(c, &kinds, source)),
            W5cBranchIf::SourceHasACounter => {
                self.obj(source).zone == Zone::Battlefield
                    && self.w3ch_counters(source).iter().any(|&(_, n)| n > 0)
            }
            W5cBranchIf::TopOfLibrary(kinds) => self.players[p]
                .library
                .last()
                .is_some_and(|&c| self.w5cbr_is(c, &kinds, source)),
        }
    }

    /// The lane's [`W5cBranchIf`] for player `p`, as it is now (tests; conditions about a source
    /// read false).
    pub fn w5cbr_holds(&self, cond: W5cBranchIf, p: PlayerId) -> bool {
        let about_source = matches!(
            cond,
            W5cBranchIf::SourceAttackedThisTurn
                | W5cBranchIf::FirstSpellThisGame
                | W5cBranchIf::CastFromGraveyard
                | W5cBranchIf::CastNotFromHand
        );
        let anything = self.players[p].library.first().copied();
        match anything {
            Some(src) if !about_source => self.w5cbr_condition(cond, p, src),
            _ => false,
        }
    }

    fn w5cbr_slot(&self, item: &StackItem, legal: &[bool], slot: u8, check: W5cBranchSlot) -> bool {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return false;
        };
        let t = self.types_of(id);
        match check {
            W5cBranchSlot::ManaValueAtMost(n) => self.w3ca_mv(id) as u32 <= n,
            W5cBranchSlot::Attacking => {
                t.creature && self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
            }
            W5cBranchSlot::Creature => t.creature,
            W5cBranchSlot::Planeswalker => t.planeswalker,
            W5cBranchSlot::LegendaryEnchantment => t.legendary && t.enchantment,
            W5cBranchSlot::OtherWithSubtype(sub) => id != item.source && self.has_subtype(id, sub),
            W5cBranchSlot::DealtDamageThisTurn => t.creature && self.obj(id).damage > 0,
            W5cBranchSlot::PowerAtMost(n) => t.creature && self.power(id) <= n,
        }
    }

    fn w5cbr_test(&self, item: &StackItem, legal: &[bool], test: &W5cBranchTest) -> bool {
        match test {
            // A copy of a spell wasn't cast (CR 707.10): "if this spell was cast from ..." is false.
            W5cBranchTest::Is(c @ (W5cBranchIf::CastFromGraveyard | W5cBranchIf::CastNotFromHand)) => {
                item.kind == StackKind::Spell && self.w5cbr_condition(*c, item.controller, item.source)
            }
            W5cBranchTest::Is(c) => self.w5cbr_condition(*c, item.controller, item.source),
            W5cBranchTest::Slot(s, check) => self.w5cbr_slot(item, legal, *s, *check),
            W5cBranchTest::ExtraHadSubtype(sub) => item
                .extra
                .is_some_and(|x| self.w5cbr.left_with.contains(&(x, *sub))),
            W5cBranchTest::Not(t) => !self.w5cbr_test(item, legal, t),
        }
    }

    /// Runs `effects` next, in order, before the rest of the resolving ability.
    fn w5cbr_push(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5cbr_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cBranchEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W5cBranchEffect::If {
                test,
                then,
                otherwise,
            } => {
                let branch = if self.w5cbr_test(item, legal, test) {
                    then
                } else {
                    otherwise
                };
                self.w5cbr_push(branch);
            }
            W5cBranchEffect::SacrificeOne(kinds) => {
                let cards = self.w5cbr_sacrificeable(p, &kinds, src);
                if !cards.is_empty() {
                    self.ask(p, Decision::SacrificeOneOf { cards });
                }
            }
            W5cBranchEffect::ReturnOne(kinds) => {
                let cards: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.w5cbr_is(c, &kinds, src))
                    .collect();
                if !cards.is_empty() {
                    self.ask(p, Decision::PickOneOf { cards, to_hand: true });
                }
            }
            W5cBranchEffect::ReturnCardElse { kinds, otherwise } => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.w5cbr_is(c, &kinds, src))
                    .collect();
                if cards.is_empty() {
                    self.w5cbr_push(otherwise);
                } else {
                    self.ask(p, Decision::PickOneOf { cards, to_hand: true });
                }
            }
            W5cBranchEffect::TopTo(to) => {
                let Some(&top) = self.players[p].library.last() else {
                    return;
                };
                match to {
                    W5cBranchTo::Hand => self.move_to(top, Zone::Hand),
                    W5cBranchTo::Battlefield | W5cBranchTo::BattlefieldTapped => {
                        self.move_to(top, Zone::Battlefield);
                        if to == W5cBranchTo::BattlefieldTapped && self.obj(top).zone == Zone::Battlefield {
                            self.obj_mut(top).tapped = true;
                        }
                    }
                }
            }
            W5cBranchEffect::ReturnSourceWithFinality => {
                let fresh = item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
                if self.obj(src).zone != Zone::Graveyard || !fresh {
                    return;
                }
                // Only `finality`: `enters_with_finality` is cleared by spell resolution alone, so it
                // would follow the card to its next cast (CR 400.7).
                self.move_to(src, Zone::Battlefield);
                if self.obj(src).zone == Zone::Battlefield {
                    self.obj_mut(src).finality = true;
                }
            }
            W5cBranchEffect::OpponentsLoseSacrificedPower => {
                let Some(x) = self.w5cbr.sacrificed else {
                    return;
                };
                let n = self.obj(x).last_power.max(0);
                if n > 0 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        if !self.has_left(q) {
                            self.lose_life(q, n);
                        }
                    }
                }
            }
        }
    }
}
