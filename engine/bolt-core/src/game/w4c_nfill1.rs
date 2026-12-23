//! Push 4 core, lane nfill1: what the last missing cards of some Commander precons need. Scripts in
//! bolt-cards/src/scripts/w4_c_nfill1.rs, tests in bolt-cards/tests/w4_c_nfill1.rs.
//!
//! - Tezzeret, Betrayer of Flesh: "the first activated ability of an artifact you activate each turn
//!   costs {2} less to activate". Mana abilities count (the 2022-02-18 rulings), so a turn's first one
//!   is noted wherever a player activates: with a cost, as a loyalty ability, by tapping for mana or
//!   by the automatic payer. While the discount is there to use, the payer leaves artifacts alone if
//!   the rest can pay ([`W4cNfill1State::holding`]), and their taps for mana are offered as moves of
//!   their own, so using it up on one of them stays the player's choice.
//! - Tezzeret's -2 (an artifact becomes an artifact creature for good; CR 205.1b: it keeps its other
//!   types) and his emblem's "whenever an artifact you control becomes tapped".
//! - Angelic Aberration: sacrifice any number of creatures with base power or toughness 1 or less, all
//!   at once, then that many tokens.
//! - The Pandorica: a permanent that phases out and can't phase in for as long as The Pandorica remains
//!   tapped, with a delayed trigger for when it becomes untapped or leaves ([`W4cNfill1Hold`]; its
//!   "you may choose not to untap" is lane control's).
//! - Jason Bright: "whenever a Zombie or Mutant you control dies, if its power was different from its base
//!   power", both as it last existed (CR 603.10a). What dies together is moved one at a time, so it's
//!   worked out for the whole battlefield before the first of them leaves ([`W4cNfill1State::seen`]).
//!
//! The hooks in the rest of the engine sit behind [`W4cNfill1State::on`], set only when a card with a
//! [`W4cNfill1Ext`] is in the game (Jason Bright's behind [`W4cNfill1State::power_changed`]); The Pandorica's behind a hold being there.

use super::*;
use crate::effect::Who;

/// This lane's pieces of a card ([`crate::card::ManaExt::w4c_nfill1`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cNfill1Ext {
    /// "The first activated ability of an artifact you activate each turn costs {N} less to activate."
    pub first_artifact_ability_less: u8,
}

/// This lane's effects ([`Effect::LaneW4cNfill1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cNfill1Effect {
    /// "Target artifact becomes an artifact creature. If it isn't a Vehicle, it has base power and
    /// toughness [pt]." For good.
    BecomesArtifactCreature { slot: u8, pt: (i32, i32) },
    /// "Sacrifice any number of creatures each with base power or toughness 1 or less. Create that
    /// many [tokens]." ([`W4cNfill1Ask::SacrificeSmall`])
    SacrificeSmallForTokens(usize),
    /// "Untap [the target], then it phases out. It can't phase in for as long as [this] remains tapped.
    /// When [this] becomes untapped or leaves the battlefield, that permanent phases in": the number of
    /// the `When::Never` trigger that phases it in.
    PhaseOutWhileTapped { slot: u8, trigger: usize },
    /// That delayed trigger: the permanent in `extra`, with its zone-change count as `amount`, phases in.
    PhaseIn,
}

/// What `LpPbWhy::W4cNfill1Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cNfill1Ask {
    /// `Pick` another creature to sacrifice, or `No`: that's all. They're sacrificed together after
    /// the last answer.
    SacrificeSmall,
}

/// The creatures to sacrifice being chosen.
#[derive(Clone, Debug)]
struct W4cNfill1Small {
    /// Each with its zone-change count: one may leave with its owner while the question is open.
    options: Vec<(ObjId, u32)>,
    chosen: Vec<(ObjId, u32)>,
    token: usize,
}

/// A creature that would trigger `When::W4cNfill1YoursDiesPowerChanged` if it died now.
#[derive(Clone, Debug)]
struct W4cNfill1Dying {
    /// The creature and the trigger's source, each with its zone-change count.
    creature: (ObjId, u32),
    source: (ObjId, u32),
    trigger: usize,
    /// The ability, if the source has it as a copy: it's its own card again once it has left.
    ability: Option<Ability>,
}

/// A permanent phased out by The Pandorica, until its delayed trigger triggers.
#[derive(Clone, Debug)]
pub(super) struct W4cNfill1Hold {
    /// The permanent and The Pandorica, each with its zone-change count.
    held: (ObjId, u32),
    source: (ObjId, u32),
    /// The ability's controller, who controls the delayed trigger too (CR 603.7d).
    player: PlayerId,
    trigger: usize,
    /// That trigger's ability: a copy of The Pandorica that left is its own card again.
    ability: Option<Ability>,
    /// The source has been tapped since: it can become untapped.
    tapped: bool,
    /// "For as long as [the source] remains tapped" still lasts; once over, over (CR 611.2b).
    lasts: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cNfill1State {
    /// A card with a [`W4cNfill1Ext`] has been in the game (never cleared).
    pub on: bool,
    /// The last turn in which each player activated an ability of an artifact.
    artifact_turn: Seats<u32>,
    /// The payment being made leaves artifacts' mana abilities alone.
    pub(super) holding: bool,
    small: Option<W4cNfill1Small>,
    /// A card with `When::W4cNfill1YoursDiesPowerChanged` has been in the game (never cleared).
    pub(super) power_changed: bool,
    /// The creatures looked at before the first permanent of the current event left, each with its
    /// zone-change count, and what triggers for those that die. Emptied by the next event
    /// ([`Game::w4c_nfill1_new_event`]).
    seen: Vec<(ObjId, u32)>,
    dying: Vec<W4cNfill1Dying>,
    /// Those triggers of a copy that's leaving, already waiting: kept while it becomes its own card.
    kept: Vec<StackItem>,
    /// The effect carried out last, if nothing ended its event since: the next one may be of the same.
    last: Option<Effect>,
    /// Empty but for The Pandorica's.
    pub(super) holds: Vec<W4cNfill1Hold>,
}

/// Whether `e` is the rest of the "each player sacrifices" (or "each opponent") that `last` was part of:
/// the same effect for the next players (`Game::split_each_opponent`).
fn each_sacrifices_goes_on(last: Effect, e: Effect) -> bool {
    use Effect as E;
    // The effect with its players taken out, and those.
    let split = |e: Effect| {
        let you = Who::You;
        Some(match e {
            E::SacrificeCreatures { who, n } => (E::SacrificeCreatures { who: you, n }, who),
            E::SacrificePermanents { who, n } => (E::SacrificePermanents { who: you, n }, who),
            E::SacrificeCreatureOrPlaneswalkerElseDiscard { who } => {
                (E::SacrificeCreatureOrPlaneswalkerElseDiscard { who: you }, who)
            }
            E::SacrificeGreatestPower(who) => (E::SacrificeGreatestPower(you), who),
            E::SacrificeNontokenCreature(who) => (E::SacrificeNontokenCreature(you), who),
            _ => return None,
        })
    };
    let (Some((a, before)), Some((b, now))) = (split(last), split(e)) else {
        return false;
    };
    a == b
        && match (before, now) {
            (Who::ActivePlayer, Who::NonActivePlayers)
            | (Who::NonActivePlayers | Who::EachOpponent, Who::Seat(_)) => true,
            (Who::Seat(p), Who::Seat(q)) => p != q,
            _ => false,
        }
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_nfill1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let looks = |f: &CardDef| {
            f.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cNfill1YoursDiesPowerChanged(_)))
        };
        let changed = looks(d) || d.back.as_deref().is_some_and(looks);
        let mut faces = std::iter::once(d).chain(d.back.as_deref());
        if faces.any(|f| f.mana_ext.w4c_nfill1 != W4cNfill1Ext::default()) {
            self.w4c_nfill1.on = true;
            // Lane D's pass over the offers (game/w3c_d.rs) checks each against its whole bill and
            // adds the larger X's that a discount reaches.
            self.w3cd.abilities = true;
        }
        self.w4c_nfill1.power_changed |= changed;
    }

    // ---------------------------------------------------------------- the first artifact ability

    /// Whether an ability of `source` is an ability of an artifact (a permanent: CR 109.2).
    fn w4c_nfill1_artifact(&self, source: ObjId) -> bool {
        self.obj(source).zone == Zone::Battlefield && self.types_of(source).artifact
    }

    /// How much less `p`'s next ability of an artifact costs: nothing once one was activated this
    /// turn, with or without the discount's source there.
    fn w4c_nfill1_discount(&self, p: PlayerId) -> u8 {
        if !self.w4c_nfill1.on || self.w4c_nfill1.artifact_turn[p] == self.turn {
            return 0;
        }
        self.permanents(p)
            .map(|x| (x, self.def_of(x).mana_ext.w4c_nfill1.first_artifact_ability_less))
            .filter(|&(x, n)| n > 0 && !self.lost_abilities(x))
            .fold(0, |sum: u8, (_, n)| sum.saturating_add(n))
    }

    /// `cost`, for `p` to activate an ability of `source`, with that discount (CR 601.2f).
    pub(super) fn w4c_nfill1_less(&self, p: PlayerId, source: ObjId, mut cost: ManaCost) -> ManaCost {
        let n = self.w4c_nfill1_discount(p);
        if n > 0 && self.w4c_nfill1_artifact(source) {
            cost.generic = cost.generic.saturating_sub(n);
        }
        cost
    }

    /// `p` activates an ability of `source`, its cost already worked out: before any mana ability
    /// that helps to pay for it (ruling: "that ability will be the one to get Tezzeret's discount").
    pub(super) fn w4c_nfill1_activated(&mut self, p: PlayerId, source: ObjId) {
        if self.w4c_nfill1.on && self.w4c_nfill1_artifact(source) {
            self.w4c_nfill1.artifact_turn[p] = self.turn;
        }
    }

    /// The automatic payer is about to take mana from `id`: its mana ability is activated, unless `id`
    /// convokes or improvises (CR 702.51b, 702.126b: not an ability of the artifact).
    pub(super) fn w4c_nfill1_mana_from(&mut self, p: PlayerId, id: ObjId, spell: PayFor) {
        if self.w4c_nfill1.on
            && !self.obj(id).tapped
            && self.w4c_nfill1_artifact(id)
            && !self.convoke_sources(p, None, spell).iter().any(|s| s.0 == id)
        {
            self.w4c_nfill1_activated(p, id);
        }
    }

    /// Whether the automatic payer can pay this without an artifact's mana ability while `p` has the
    /// discount to use; [`W4cNfill1State::holding`] is then set.
    pub(super) fn w4c_nfill1_hold_back(
        &mut self,
        p: PlayerId,
        cost: &ManaCost,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> bool {
        if self.w4c_nfill1.holding || self.w4c_nfill1_discount(p) == 0 {
            return false;
        }
        self.w4c_nfill1.holding = true;
        // The player picked what convokes (CR 702.51a): those creatures and no others.
        if let Some(enough) = self.w3cp_picks_pay(p, cost, exclude, spell) {
            self.w4c_nfill1.holding = enough;
            return enough;
        }
        // As `can_pay_for`, without its last resort (2 life for {B}).
        let (mut rest, _, _, _, _) = self.after_creature_mana(p, cost, spell);
        if !self.rmana.pool.is_empty() {
            self.apply_restricted_mana(p, &mut rest, spell);
        }
        let enough = self.can_pay_mana(p, &rest, exclude, spell);
        self.w4c_nfill1.holding = enough;
        enough
    }

    /// Whether the payer leaves `id` alone now.
    pub(super) fn w4c_nfill1_held(&self, id: ObjId) -> bool {
        self.w4c_nfill1.holding && self.w4c_nfill1_artifact(id)
    }

    /// `Game::payment_sources` while artifacts are left alone: those that convoke or improvise stay.
    pub(super) fn w4c_nfill1_hold_sources(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        v: &mut Vec<(ObjId, ManaSource)>,
    ) {
        let taps = self.convoke_sources(p, exclude, spell);
        v.retain(|s| !self.w4c_nfill1_held(s.0) || taps.iter().any(|t| t.0 == s.0));
    }

    /// The bill of a payment with these Signets and filter lands (`Game::paid_mana_plan`): an artifact
    /// among them can be the turn's first, unless the bill is itself for an ability of an artifact.
    pub(super) fn w4c_nfill1_plan_bill(
        &self,
        p: PlayerId,
        used: &[ObjId],
        mut bill: ManaCost,
        spell: PayFor,
    ) -> ManaCost {
        let n = self.w4c_nfill1_discount(p);
        if n == 0 || matches!(spell, PayFor::Ability(s) if self.w4c_nfill1_artifact(s)) {
            return bill;
        }
        let less = used
            .iter()
            .filter(|&&f| self.w4c_nfill1_artifact(f))
            .filter_map(|&f| self.def_of(f).paid_mana.as_ref())
            .map(|(input, _)| input.generic.min(n))
            .max()
            .unwrap_or(0);
        bill.generic = bill.generic.saturating_sub(less);
        bill
    }

    /// With automatic payment too: `p`'s artifacts can be tapped for mana as a move of their own while
    /// that decides what becomes of the discount.
    pub(super) fn w4c_nfill1_mana_moves(&self, p: PlayerId, v: &mut Vec<Action>) {
        if self.w4c_nfill1_discount(p) == 0 {
            return;
        }
        for a in self.mana_moves(p) {
            let of_artifact = matches!(a, Action::TapForMana(id, _) if self.w4c_nfill1_artifact(id));
            if of_artifact && !v.contains(&a) {
                v.push(a);
            }
        }
    }

    // ---------------------------------------------------------------- triggers

    /// `id` just became tapped.
    pub(super) fn w4c_nfill1_became_tapped(&mut self, id: ObjId) {
        if self.types_of(id).artifact {
            let p = self.obj(id).controller;
            self.fire(p, When::W4cNfill1YourArtifactBecomesTapped, None);
        }
    }

    /// What leaves from now on doesn't leave together with what did before.
    pub(super) fn w4c_nfill1_new_event(&mut self) {
        if self.w4c_nfill1.power_changed {
            self.w4c_nfill1.seen.clear();
            self.w4c_nfill1.dying.clear();
            self.w4c_nfill1.last = None;
        }
    }

    /// Hook of `Game::continue_resolving`: `e` is next. One effect's permanents leave together, and so
    /// do those of "destroy six target creatures", a `Destroy` for each, and of "each player
    /// sacrifices", an effect for each player (CR 608.2e).
    pub(super) fn w4c_nfill1_next_effect(&mut self, e: Effect) {
        let same = match (self.w4c_nfill1.last, e) {
            (Some(Effect::Destroy(_)), Effect::Destroy(_)) => !self.w4c_nfill1_destroys_in_turn(),
            (Some(last), e) => each_sacrifices_goes_on(last, e),
            (None, _) => false,
        };
        if !same {
            self.w4c_nfill1_new_event();
        }
        self.w4c_nfill1.last = Some(e);
    }

    /// Whether what's resolving has a `Destroy` for each of several modes: instructions followed one
    /// after another (CR 608.2c). The modes are chosen as one there, so only the card tells.
    fn w4c_nfill1_destroys_in_turn(&self) -> bool {
        self.resolving.as_ref().is_some_and(|r| {
            ["Casualties of War", "Pyrrhic Strike"].contains(&self.def_of(r.item.source).name.as_str())
        })
    }

    /// Hook of `Game::move_to`: `id` is about to go from the battlefield to `to`. If it's the first of
    /// its event, everything is still there as it last existed (CR 603.10a, 704.3).
    pub(super) fn w4c_nfill1_leaving(&mut self, id: ObjId, to: Zone) {
        if matches!(to, Zone::Battlefield | Zone::Left | Zone::Gone) {
            return;
        }
        if self.w4c_nfill1.seen.is_empty() {
            let all: Vec<ObjId> = self.battlefield.clone();
            for x in all {
                if self.types_of(x).creature {
                    self.w4c_nfill1_look_at(x);
                }
            }
        }
        // It came, or became a creature, since.
        if !self.w4c_nfill1.seen.contains(&(id, self.obj(id).zcc)) {
            self.w4c_nfill1_look_at(id);
        }
        // A copy's triggers that wait to go on the stack (for what died just before it, of the same
        // event) would be dropped as it becomes its own card again.
        if self.obj(id).printed_def.is_some() {
            let zcc = self.obj(id).zcc + 1;
            for mut t in std::mem::take(&mut self.triggered) {
                let ability = match t.kind {
                    StackKind::Trigger(n) if t.source == id => self.def_of(id).triggers.get(n),
                    _ => None,
                }
                .filter(|a| matches!(a.when, When::W4cNfill1YoursDiesPowerChanged(_)))
                .map(|a| a.ability.clone());
                if ability.is_some() {
                    t = self.w4c_nfill1_with_ability(t, zcc, ability);
                    self.w4c_nfill1.kept.push(t);
                } else {
                    self.triggered.push(t);
                }
            }
        }
    }

    /// Notes what triggers if `id` dies: its power, base power, types and controller are as they last
    /// were, and so are the sources (its own trigger included).
    fn w4c_nfill1_look_at(&mut self, id: ObjId) {
        let creature = (id, self.obj(id).zcc);
        self.w4c_nfill1.seen.push(creature);
        if !self.types_of(id).creature || self.power(id) == self.w4c_scope_base_pt(id).0 {
            return;
        }
        let mut found = Vec::new();
        for src in self.permanents(self.obj(id).controller) {
            for (n, t) in self.def_of(src).triggers.iter().enumerate() {
                if let When::W4cNfill1YoursDiesPowerChanged(subtypes) = t.when {
                    if subtypes.iter().any(|s| self.has_subtype(id, s)) && !self.lost_abilities(src) {
                        let copy = self.obj(src).printed_def.is_some();
                        found.push(W4cNfill1Dying {
                            creature,
                            source: (src, self.obj(src).zcc),
                            trigger: n,
                            ability: copy.then(|| t.ability.clone()),
                        });
                    }
                }
            }
        }
        self.w4c_nfill1.dying.extend(found);
    }

    /// Hook of `Game::zone_triggers`: `id`, which `p` controlled, left the battlefield and is its own
    /// card again if it was a copy.
    pub(super) fn w4c_nfill1_left(&mut self, id: ObjId, died: bool, p: PlayerId) {
        let kept = std::mem::take(&mut self.w4c_nfill1.kept);
        self.triggered.extend(kept);
        if !died {
            return;
        }
        let was = (id, self.obj(id).zcc - 1);
        let (died, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4c_nfill1.dying)
            .into_iter()
            .partition(|d| d.creature == was);
        self.w4c_nfill1.dying = rest;
        for d in died {
            let src = d.source.0;
            let zcc = self.obj(src).zcc;
            // The source died too, itself or first of the same event.
            let gone = zcc != d.source.1;
            let item = StackItem {
                kind: StackKind::Trigger(d.trigger),
                extra: Some(id),
                ..Game::casting(src, p)
            };
            let item = self.w4c_nfill1_with_ability(item, zcc, d.ability.filter(|_| gone));
            self.triggered.push(item);
        }
    }

    /// `item`, a trigger about to be waiting, with `ability` as what it does whatever its source is once
    /// its zone-change count is `zcc` (as `w3cc_left` keeps a copy's; CR 603.10a). `None`: as its source
    /// has it.
    fn w4c_nfill1_with_ability(
        &mut self,
        mut item: StackItem,
        zcc: u32,
        ability: Option<Ability>,
    ) -> StackItem {
        if let (StackKind::Trigger(n), Some(a)) = (item.kind, ability) {
            let src = item.source;
            item.source_zcc = Some(zcc);
            self.trigger_snapshots.retain(|e| !(e.0 == src && e.2 == n));
            self.trigger_snapshots.push((src, zcc, n, a));
        }
        item
    }

    // ---------------------------------------------------------------- held phased out

    /// Whether `h`'s source is still the same permanent, phased out or not (CR 702.26d).
    fn w4c_nfill1_source_there(&self, h: &W4cNfill1Hold) -> bool {
        let o = self.obj(h.source.0);
        o.zone == Zone::Battlefield && o.zcc == h.source.1
    }

    /// Whether `h`'s source is there tapped. The duration ends if it phases out (CR 702.26f).
    fn w4c_nfill1_source_tapped(&self, h: &W4cNfill1Hold) -> bool {
        self.w4c_nfill1_source_there(h) && self.obj(h.source.0).tapped && !self.phased_out_now(h.source.0)
    }

    /// Whether `y` is the permanent `held` or attached to it (CR 702.26g).
    fn w4c_nfill1_goes_with(&self, y: ObjId, held: (ObjId, u32)) -> bool {
        (y, self.obj(y).zcc) == held || self.obj(y).attached_to == Some(held)
    }

    /// Hook of the untap step: the phased-out `y` can't phase in now.
    pub(super) fn w4c_nfill1_stays_out(&self, y: ObjId) -> bool {
        self.w4c_nfill1
            .holds
            .iter()
            .any(|h| h.lasts && self.w4c_nfill1_source_tapped(h) && self.w4c_nfill1_goes_with(y, h.held))
    }

    /// `h`'s delayed trigger triggers, once (CR 603.7b). That of a player who left isn't put on the
    /// stack (CR 800.4d): the permanent then phases in as any other does.
    fn w4c_nfill1_hold_over(&mut self, h: W4cNfill1Hold) {
        if self.has_left(h.player) {
            return;
        }
        let item = StackItem {
            kind: StackKind::Trigger(h.trigger),
            extra: Some(h.held.0),
            amount: h.held.1 as i32,
            ..Game::casting(h.source.0, h.player)
        };
        let zcc = self.obj(h.source.0).zcc;
        let item = self.w4c_nfill1_with_ability(item, zcc, h.ability);
        self.triggered.push(item);
    }

    /// Hook of `Game::became_untapped`.
    pub(super) fn w4c_nfill1_became_untapped(&mut self, id: ObjId) {
        let now = (id, self.obj(id).zcc);
        for h in std::mem::take(&mut self.w4c_nfill1.holds) {
            if h.source == now {
                self.w4c_nfill1_hold_over(h);
            } else {
                self.w4c_nfill1.holds.push(h);
            }
        }
    }

    /// Hook of `Game::give_priority`, before triggers go on the stack: sources that left, or became
    /// untapped by an effect that doesn't say so. The effect goes on without the player who made it
    /// (another player's Pandorica goes back to its owner, still tapped).
    pub(super) fn w4c_nfill1_look_at_holds(&mut self) {
        for mut h in std::mem::take(&mut self.w4c_nfill1.holds) {
            let tapped = self.obj(h.source.0).tapped;
            if !self.w4c_nfill1_source_there(&h) || (h.tapped && !tapped) {
                self.w4c_nfill1_hold_over(h);
                continue;
            }
            h.tapped = tapped;
            h.lasts = h.lasts && self.w4c_nfill1_source_tapped(&h);
            self.w4c_nfill1.holds.push(h);
        }
    }

    /// `held` phases in, with what's attached to it: nothing enters the battlefield (CR 702.26d).
    fn w4c_nfill1_phase_in(&mut self, held: (ObjId, u32)) {
        let out = std::mem::take(&mut self.phased_out);
        let (back, still): (Vec<_>, Vec<_>) = out
            .into_iter()
            .partition(|e| self.w4c_nfill1_goes_with(e.0, held));
        self.phased_out = still;
        for (y, _) in back {
            if self.obj(y).zone == Zone::Battlefield && !self.battlefield.contains(&y) {
                self.battlefield.push(y);
                self.lppa_watch_enter(y); // phased in, as in the untap step
                self.resync_static_source(y);
            }
        }
    }

    // ---------------------------------------------------------------- effects

    pub(super) fn w4c_nfill1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cNfill1Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cNfill1Effect::BecomesArtifactCreature { slot, pt } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let base_pt = (!self.has_subtype(id, "Vehicle")).then_some(pt);
                    let change = TypeChange {
                        turn: u32::MAX,
                        artifact: true,
                        creature: true,
                        base_pt,
                        ..TypeChange::default()
                    };
                    self.add_type_change(id, change);
                }
            }
            W4cNfill1Effect::PhaseOutWhileTapped { slot, trigger } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.untap_by_effect(id);
                let q = self.obj(id).controller;
                self.phase_out(id, q);
                let ability = self.def_of(src).triggers.get(trigger).map(|t| t.ability.clone());
                let mut h = W4cNfill1Hold {
                    held: (id, self.obj(id).zcc),
                    source: (src, self.obj(src).zcc),
                    player: p,
                    trigger,
                    ability,
                    tapped: self.obj(src).tapped,
                    lasts: true,
                };
                // Had it left already, it won't become untapped or leave any more (CR 603.7c).
                if self.still_same_source(item) && self.w4c_nfill1_source_there(&h) {
                    h.lasts = self.w4c_nfill1_source_tapped(&h);
                    self.w4c_nfill1.holds.push(h);
                }
            }
            W4cNfill1Effect::PhaseIn => {
                if let Some(x) = item.extra {
                    self.w4c_nfill1_phase_in((x, item.amount as u32));
                }
            }
            W4cNfill1Effect::SacrificeSmallForTokens(token) => {
                let options: Vec<(ObjId, u32)> = self
                    .creatures(p)
                    .filter(|&c| {
                        let (power, toughness) = self.w4c_scope_base_pt(c);
                        (power <= 1 || toughness <= 1) && !self.cant_be_sacrificed_by(c, p)
                    })
                    .map(|c| (c, self.obj(c).zcc))
                    .collect();
                if !options.is_empty() {
                    self.w4c_nfill1.small = Some(W4cNfill1Small {
                        options,
                        chosen: Vec::new(),
                        token,
                    });
                    self.w4c_nfill1_ask(src, p, W4cNfill1Ask::SacrificeSmall);
                }
            }
        }
    }

    // ---------------------------------------------------------------- questions

    fn w4c_nfill1_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cNfill1Ask) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cNfill1Pick(ask),
            },
        );
    }

    /// `LpPbWhy::W4cNfill1Pick`'s answers.
    pub(super) fn w4c_nfill1_legal(&self, ask: W4cNfill1Ask) -> Vec<Action> {
        match ask {
            W4cNfill1Ask::SacrificeSmall => {
                let Some(k) = self.w4c_nfill1.small.as_ref() else {
                    return vec![Action::No];
                };
                let left = self.w4c_nfill1_small_left(k).into_iter();
                left.map(|x| Action::Pick(x.0))
                    .chain(std::iter::once(Action::No))
                    .collect()
            }
        }
    }

    /// The creatures that can still be chosen: not those that left with their owner since (CR 800.4a).
    fn w4c_nfill1_small_left(&self, k: &W4cNfill1Small) -> Vec<(ObjId, u32)> {
        let open = k.options.iter().copied().filter(|x| !k.chosen.contains(x));
        open.filter(|&x| self.w4c_nfill1_still_there(x)).collect()
    }

    /// Whether `x` is still the same permanent, and not phased out.
    fn w4c_nfill1_still_there(&self, x: (ObjId, u32)) -> bool {
        let o = self.obj(x.0);
        o.zone == Zone::Battlefield && o.zcc == x.1 && !self.phased_out_now(x.0)
    }

    pub(super) fn w4c_nfill1_decide(
        &mut self,
        source: ObjId,
        player: PlayerId,
        ask: W4cNfill1Ask,
        a: Action,
    ) {
        match ask {
            W4cNfill1Ask::SacrificeSmall => {
                let Some(mut k) = self.w4c_nfill1.small.take() else {
                    return;
                };
                if let Action::Pick(c) = a {
                    k.chosen.push((c, self.obj(c).zcc));
                    if !self.w4c_nfill1_small_left(&k).is_empty() {
                        self.w4c_nfill1.small = Some(k);
                        return self.w4c_nfill1_ask(source, player, ask);
                    }
                }
                self.w4c_nfill1_sacrifice_small(player, k);
            }
        }
    }

    /// The chosen creatures are sacrificed at once; that many tokens come next.
    fn w4c_nfill1_sacrifice_small(&mut self, p: PlayerId, k: W4cNfill1Small) {
        let chosen: Vec<ObjId> = k
            .chosen
            .iter()
            .copied()
            .filter(|&x| self.w4c_nfill1_still_there(x) && self.obj(x.0).controller == p)
            .map(|x| x.0)
            .collect();
        self.w4c_nfill1_new_event();
        for &c in &chosen {
            self.move_to(c, Zone::Graveyard);
        }
        for &c in &chosen {
            self.sacrificed(c, p);
        }
        let n = chosen.len().min(255) as u8;
        if n > 0 {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.push_front(Effect::CreateToken {
                    who: Who::You,
                    def: k.token,
                    n,
                });
            }
        }
    }
}
