//! Push 5 core, lane cost2: cost pieces that parked cards asked for. Nothing here is read by a card
//! that doesn't opt in, so no existing card or game changes; every choice is the player's, through
//! decisions that already exist.
//!
//! - **Waterbend** ("While paying a waterbend cost, you can tap your untapped artifacts and
//!   creatures to help. Each one pays for {1}."):
//!   - on an activated ability ([`W5cCost2Act::waterbend`], "Waterbend {N}: ..."; the ability's
//!     generic mana is the waterbend cost);
//!   - as a spell's additional cost ([`W5cCost2Ext::waterbend`]: "As an additional cost to cast this
//!     spell, [you may] waterbend {N}."). An optional one is paid by `Action::CastKicked`, so the
//!     spell's `CardDef::kicked_spell` is its "if this spell's additional cost was paid" version; it
//!     isn't a kicked spell to anything else.
//!
//!   With an artifact or creature that could help, `Action::Activate` / `Cast` / `CastKicked` asks
//!   first which to tap: `Decision::PayWithObjects` (`ObjectsCost::W5cCost2Waterbend`, `need` the
//!   most that can help), `Pick` one at a time (only those that leave the rest payable), `Yes` when
//!   done (mana pays the rest), `No`: nothing is activated or cast. They're tapped as the costs are
//!   paid, before the mana (CR 601.2h, 602.2b); the source's own {T} means it can't help.
//! - **Cast using web-slinging** (the card's own web-slinging is core lane meta4's alternative cost
//!   returning a tapped creature): [`W5cCost2If::CastUsingWebSlinging`], an intervening "if" on its
//!   enters trigger, with [`W5cCost2Ext::web_cast_matters`] on the card.
//! - **Sneak on a permanent spell** ([`W5cCost2Ext::sneak_enters_attacking`], with the existing
//!   `LpPbExt::sneak`): "It enters tapped and attacking", attacking the player or planeswalker the
//!   returned creature was attacking (as ninjutsu, CR 702.49c).
//! - **Cost conditions** for lane D ([`W3cDCond::W5cCost2`] with a [`W5cCost2Cond`]): "during your
//!   turn", "if it targets a creature with flying / a Spider / a permanent with mana value 1", "if an
//!   opponent controls four or more nonbasic lands", "if you attacked with a Spacecraft this turn".
//! - **Object kinds** for core lane meta4's object costs (`W5cM4Kind::W5cCost2` with a
//!   [`W5cCost2Kind`]): a land, a legendary creature, a nonland permanent.
//! - **Activation costs** ([`W5cCost2Act::sacrifice`], a [`W5cCost2Sac`], named with
//!   `Action::ActivateWith`): "Sacrifice another creature or token", "Sacrifice another artifact or
//!   land", "Sacrifice an artifact creature", "Sacrifice another enchantment"; and
//!   [`W5cCost2Act::exile_card`] ("Exile an artifact card from your graveyard", with
//!   `Activated::exile_graveyard_card`).
//!
//! A free cast ("without paying its mana cost") still pays a waterbend additional cost, so it asks
//! for helpers too; `No` there leaves the free-cast window open. Cap: waterbend on an ability works
//! for an ability whose mana is generic only.

use super::*;
use crate::game::w3c_a::W3cAWhat;
#[allow(unused_imports)]
use crate::game::w3c_d::W3cDCond; // for the docs' links

/// The lane's text on a card (`LpPbExt::w5c_cost2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cCost2Ext {
    /// "As an additional cost to cast this spell, [you may] waterbend {N}."
    pub waterbend: Option<W5cCost2Waterbend>,
    /// Remembers that it was cast using web-slinging, for [`W5cCost2If::CastUsingWebSlinging`].
    pub web_cast_matters: bool,
    /// Sneak on a permanent spell: it enters tapped and attacking.
    pub sneak_enters_attacking: bool,
}

impl W5cCost2Ext {
    fn any(&self) -> bool {
        self.waterbend.is_some() || self.web_cast_matters || self.sneak_enters_attacking
    }
}

/// A waterbend additional cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W5cCost2Waterbend {
    /// {N}.
    pub n: u8,
    /// "you may": paid by `Action::CastKicked`.
    pub optional: bool,
}

/// The lane's text on an activated ability (`Activated::w5c_cost2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cCost2Act {
    /// "Waterbend {N}": the ability's generic mana is a waterbend cost.
    pub waterbend: bool,
    /// A sacrifice in the cost, named with `Action::ActivateWith`.
    pub sacrifice: Option<W5cCost2Sac>,
    /// With `Activated::exile_graveyard_card`: only a card of this kind.
    pub exile_card: Option<W5cCost2Card>,
}

/// Which permanent an activation cost sacrifices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2Sac {
    /// "Sacrifice another creature or token."
    AnotherCreatureOrToken,
    /// "Sacrifice another artifact or land."
    AnotherArtifactOrLand,
    /// "Sacrifice an artifact creature." (the source too, if it is one)
    ArtifactCreature,
    /// "Sacrifice another enchantment."
    AnotherEnchantment,
}

/// Which graveyard card an activation cost exiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2Card {
    Artifact,
    ArtifactOrCreature,
}

/// Object kinds for core lane meta4's object costs (`W5cM4Kind::W5cCost2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2Kind {
    Land,
    LegendaryCreature,
    NonlandPermanent,
}

/// The lane's effects (`Effect::LaneW5cCost2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2Effect {
    /// "Return this card from your graveyard to the battlefield with a +1/+1 counter on it." (as it
    /// enters, CR 614.1c)
    ReturnSelfFromGraveyardWithCounter,
}

/// The lane's conditions ([`Condition::W5cCost2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2If {
    /// The source is a permanent that was cast using web-slinging (as the same object).
    CastUsingWebSlinging,
}

/// A target check for [`W5cCost2Cond::Targets`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2Check {
    /// A creature with flying.
    CreatureWithFlying,
    /// A permanent with this subtype (anyone's).
    Subtype(&'static str),
    /// A permanent with this mana value.
    PermanentManaValue(u32),
}

/// Lane D conditions ([`W3cDCond::W5cCost2`]); "you" is the player casting the spell or activating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost2Cond {
    /// It's your turn.
    YourTurn,
    /// The spell targets an object that passes the check (any of its targets).
    Targets(W5cCost2Check),
    /// An opponent controls at least N of these permanents.
    AnOpponentControlsAtLeast(W3cAWhat, u8),
    /// You attacked with a creature with this subtype this turn.
    AttackedWithThisTurn(&'static str),
}

impl W5cCost2Cond {
    /// Whether the condition depends on the spell's targets.
    pub(super) fn by_target(self) -> bool {
        matches!(self, W5cCost2Cond::Targets(_))
    }
}

/// What a waterbend's helpers are picked for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum WbFor {
    /// Activated ability `n` of the source.
    Ability(ObjId, usize),
    /// The spell, cast in this mode.
    Spell(ObjId, CastMode),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCost2State {
    /// Some card in the game has one of the lane's pieces (never cleared).
    pub on: bool,
    /// The waterbend whose helpers `Decision::PayWithObjects` is picking.
    asking: Option<WbFor>,
    /// The helpers picked, tapped as that ability's or spell's costs are paid.
    paying: Option<(WbFor, Vec<ObjId>)>,
    /// Permanents cast using web-slinging: (the permanent, its zone-change count on the battlefield).
    web_cast: Vec<(ObjId, u32)>,
    /// Sneak casts of permanent spells: (the card, its zone-change count in hand, the player and
    /// the planeswalker the returned creature was attacking).
    sneaks: Vec<(ObjId, u32, Option<PlayerId>, Option<ObjId>)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5cc2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cc2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_cost2.any() || f.activated.iter().any(|a| a.w5c_cost2 != W5cCost2Act::default())
        });
    }

    // ------------------------------------------------------------------ waterbend

    /// `p`'s untapped artifacts and creatures, other than `exclude` and those in `chosen`.
    fn w5cc2_helpers(&self, p: PlayerId, exclude: Option<ObjId>, chosen: &[ObjId]) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| Some(x) != exclude && !chosen.contains(&x) && !self.obj(x).tapped)
            .filter(|&x| self.types_of(x).artifact || self.types_of(x).creature)
            .collect()
    }

    /// Whether `p` can pay `cost` with `tapped` tapped to help (each paying {1} of at most `room`
    /// generic), more helpers and mana paying the rest.
    fn w5cc2_payable(
        &self,
        p: PlayerId,
        cost: &ManaCost,
        room: u8,
        exclude: Option<ObjId>,
        pay: PayFor,
        tapped: &[ObjId],
    ) -> bool {
        let room = room.min(cost.generic);
        let ok = |g: &Game, helpers: &[ObjId]| {
            let mut h = g.clone();
            for &x in helpers {
                h.obj_mut(x).tapped = true;
            }
            let mut c = *cost;
            c.generic -= helpers.len() as u8;
            h.can_pay_for(p, &c, exclude, pay)
        };
        tapped.len() <= room as usize && self.w5cc2_search(p, exclude, tapped, room, cost, ok)
    }

    /// Whether some helpers added to `start` (at most `room` in all) let `ok` hold. Each next helper
    /// is one that makes it hold now if there is one, else the least useful for mana: one that isn't
    /// a mana source, then a source of no color `cost` needs, then the rest (so a needed color's
    /// source stays free to pay it).
    fn w5cc2_search(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        start: &[ObjId],
        room: u8,
        cost: &ManaCost,
        ok: impl Fn(&Game, &[ObjId]) -> bool,
    ) -> bool {
        let sources = self.untapped_sources(p);
        let needed = |k: usize| {
            cost.colored[k] > 0
                || cost.twobrid[k] > 0
                || crate::mana::PAIRS
                    .iter()
                    .enumerate()
                    .any(|(i, &(a, b))| cost.hybrid[i] > 0 && (a == k || b == k))
        };
        let key = |x: &ObjId| match sources.iter().find(|e| e.0 == *x) {
            None => 0,
            Some((_, m))
                if !((0..5).any(|k| m.colors[k] && needed(k)) || (m.colorless && cost.colorless > 0)) =>
            {
                1
            }
            Some(_) => 2,
        };
        let mut chosen = start.to_vec();
        loop {
            if ok(self, &chosen) {
                return true;
            }
            if chosen.len() >= room as usize {
                return false;
            }
            let mut more = self.w5cc2_helpers(p, exclude, &chosen);
            if more.is_empty() {
                return false;
            }
            more.sort_by_key(key);
            let next = more
                .iter()
                .copied()
                .find(|&x| {
                    let mut t = chosen.clone();
                    t.push(x);
                    ok(self, &t)
                })
                .unwrap_or(more[0]);
            chosen.push(next);
        }
    }

    /// The bill a waterbend is paid against: (the mana, how much of it helpers may pay, what can't
    /// help or pay, what the mana pays for).
    fn w5cc2_bill(&self, p: PlayerId, w: WbFor) -> Option<(ManaCost, u8, Option<ObjId>, PayFor)> {
        match w {
            WbFor::Ability(id, n) => {
                let a = self.activated_of(id, n);
                if !a.w5c_cost2.waterbend {
                    return None;
                }
                let (cost, exclude, source, _) = self.activation_bill(p, id, a, None, 0, None);
                Some((cost, a.mana.generic, exclude, PayFor::Ability(source)))
            }
            WbFor::Spell(card, mode) => {
                let wb = self.w5cc2_spell_waterbend(card, mode)?;
                let cost = self.spell_cost(p, card, mode, &[]);
                Some((cost, wb, None, pay_for_spell(card, mode.mode)))
            }
        }
    }

    /// `activations`: whether `p` could pay waterbend ability `a` of `id` with helpers (mana alone
    /// can't, or it wouldn't be asked).
    pub(super) fn w5cc2_ability_payable(&self, p: PlayerId, id: ObjId, a: &Activated) -> bool {
        if !a.w5c_cost2.waterbend {
            return false;
        }
        let (cost, exclude, source, _) = self.activation_bill(p, id, a, None, 0, None);
        self.w5cc2_payable(p, &cost, a.mana.generic, exclude, PayFor::Ability(source), &[])
    }

    /// The waterbend {N} a cast of `card` in `mode` pays, if any.
    fn w5cc2_spell_waterbend(&self, card: ObjId, mode: CastMode) -> Option<u8> {
        let wb = self.def_of(card).lp_pb.w5c_cost2.waterbend?;
        (!wb.optional || mode.kicked).then_some(wb.n)
    }

    /// `spell_cost`: the waterbend additional cost, less the helpers picked for this cast.
    pub(super) fn w5cc2_spell_cost(&self, card: ObjId, mode: CastMode, mut cost: ManaCost) -> ManaCost {
        let Some(n) = self.w5cc2_spell_waterbend(card, mode) else {
            return cost;
        };
        cost.generic = cost.generic.saturating_add(n);
        if let Some((WbFor::Spell(c, _), helpers)) = &self.w5cc2.paying {
            if *c == card {
                cost.generic = cost.generic.saturating_sub(helpers.len() as u8);
            }
        }
        cost
    }

    /// `s13_ability_cost`: a waterbend ability's mana, less the helpers picked for it.
    pub(super) fn w5cc2_ability_cost(&self, source: ObjId, mut cost: ManaCost) -> ManaCost {
        if let Some((WbFor::Ability(id, _), helpers)) = &self.w5cc2.paying {
            if *id == source {
                cost.generic = cost.generic.saturating_sub(helpers.len() as u8);
            }
        }
        cost
    }

    /// `mode_affordable`: a waterbend spell's affordability, helpers counted (`None`: not one, or
    /// being paid for now). Priced as the engine prices any spell (`mode_affordable_now`), with
    /// helpers tapped and paying as [`Game::w5cc2_search`] picks them.
    pub(super) fn w5cc2_spell_affordable(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<bool> {
        let n = self.w5cc2_spell_waterbend(c, mode)?;
        if self.obj(c).zone == Zone::Stack || self.w5cc2.paying.is_some() {
            return None;
        }
        let cost = self.spell_cost(p, c, mode, &[]);
        let ok = |g: &Game, helpers: &[ObjId]| {
            if helpers.is_empty() {
                return g.mode_affordable_now(p, c, mode);
            }
            let mut h = g.clone();
            for &x in helpers {
                h.obj_mut(x).tapped = true;
            }
            h.w5cc2.paying = Some((WbFor::Spell(c, mode), helpers.to_vec()));
            h.mode_affordable_now(p, c, mode)
        };
        Some(self.w5cc2_search(p, Some(c), &[], n.min(cost.generic), &cost, ok))
    }

    /// `cast_modes`: an optional waterbend is paid by `Action::CastKicked`.
    pub(super) fn w5cc2_modes(&self, card: ObjId, v: &mut Vec<(Action, CastMode)>) {
        let Some(wb) = self.def_of(card).lp_pb.w5c_cost2.waterbend else {
            return;
        };
        if wb.optional
            && v.iter().any(|m| m.0 == Action::Cast(card))
            && !v.iter().any(|m| m.0 == Action::CastKicked(card))
        {
            let mode = CastMode {
                kicked: true,
                ..CastMode::default()
            };
            v.push((Action::CastKicked(card), mode));
        }
    }

    /// Whether `card` being kicked means its optional waterbend was paid (not kicker).
    pub(super) fn w5cc2_kicked_is_not_kicker(&self, card: ObjId) -> bool {
        self.def_of(card)
            .lp_pb
            .w5c_cost2
            .waterbend
            .is_some_and(|w| w.optional)
    }

    /// The helpers `p` may tap next for the waterbend being asked (each leaving the rest payable).
    pub(super) fn w5cc2_options(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        let Some(w) = self.w5cc2.asking else {
            return Vec::new();
        };
        let Some((cost, room, exclude, pay)) = self.w5cc2_bill(p, w) else {
            return Vec::new();
        };
        self.w5cc2_helpers(p, exclude, chosen)
            .into_iter()
            .filter(|&x| {
                let mut t = chosen.to_vec();
                t.push(x);
                self.w5cc2_payable(p, &cost, room, exclude, pay, &t)
            })
            .collect()
    }

    /// Waterbend's `Yes` (done tapping; mana pays the rest): offered if mana alone pays the rest.
    pub(super) fn w5cc2_done_ok(&self, p: PlayerId, cost: s16::ObjectsCost, chosen: &[ObjId]) -> bool {
        if cost != s16::ObjectsCost::W5cCost2Waterbend {
            return false;
        }
        let Some(w) = self.w5cc2.asking else {
            return false;
        };
        let Some((cost, room, exclude, pay)) = self.w5cc2_bill(p, w) else {
            return false;
        };
        chosen.len() <= room as usize && {
            let mut g = self.clone();
            for &h in chosen {
                g.obj_mut(h).tapped = true;
            }
            let mut c = cost;
            c.generic = c.generic.saturating_sub(chosen.len() as u8);
            g.can_pay_for(p, &c, exclude, pay)
        }
    }

    /// Asks which helpers to tap for waterbend `w` (true), when one could help.
    fn w5cc2_ask(&mut self, p: PlayerId, w: WbFor) -> bool {
        let Some((cost, room, _, _)) = self.w5cc2_bill(p, w) else {
            return false;
        };
        let need = room.min(cost.generic);
        if need == 0 {
            return false;
        }
        self.w5cc2.asking = Some(w);
        if self.w5cc2_options(p, &[]).is_empty() {
            self.w5cc2.asking = None;
            return false;
        }
        let source = match w {
            WbFor::Ability(id, _) => id,
            WbFor::Spell(card, _) => card,
        };
        self.ask(
            p,
            Decision::PayWithObjects {
                source,
                cost: s16::ObjectsCost::W5cCost2Waterbend,
                chosen: Vec::new(),
                need,
            },
        );
        true
    }

    /// `Action::Activate(id, n)`: a waterbend ability asks for its helpers first (true).
    pub(super) fn w5cc2_asks_ability(&mut self, p: PlayerId, id: ObjId, n: usize) -> bool {
        self.activated_of(id, n).w5c_cost2.waterbend && self.w5cc2_ask(p, WbFor::Ability(id, n))
    }

    /// `Action::Cast` / `CastKicked`: a waterbend spell asks for its helpers first (true).
    pub(super) fn w5cc2_asks_spell(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        self.w5cc2_spell_waterbend(card, mode).is_some() && self.w5cc2_ask(p, WbFor::Spell(card, mode))
    }

    /// Answers waterbend's `Decision::PayWithObjects`: `Pick` taps one more (going on once as many
    /// as can help are picked), `Yes` goes on with those, `No` activates or casts nothing.
    pub(super) fn w5cc2_answer(
        &mut self,
        p: PlayerId,
        source: ObjId,
        mut chosen: Vec<ObjId>,
        need: u8,
        a: Action,
    ) {
        let Some(w) = self.w5cc2.asking else {
            self.give_priority(p);
            return;
        };
        match a {
            Action::Pick(x) => {
                chosen.push(x);
                if chosen.len() < need as usize && !self.w5cc2_options(p, &chosen).is_empty() {
                    self.ask(
                        p,
                        Decision::PayWithObjects {
                            source,
                            cost: s16::ObjectsCost::W5cCost2Waterbend,
                            chosen,
                            need,
                        },
                    );
                    return;
                }
            }
            Action::Yes => {}
            _ => {
                self.w5cc2.asking = None;
                // Not activated or cast: nothing was paid. A free-cast window stays open.
                match w {
                    WbFor::Spell(card, _) if self.obj(card).cast_free && self.free_casts.contains(&card) => {
                        self.open_free_casts()
                    }
                    _ => self.give_priority(p),
                }
                return;
            }
        }
        self.w5cc2.asking = None;
        self.w5cc2.paying = Some((w, chosen));
        match w {
            WbFor::Ability(id, n) => self.activate(p, id, n, None),
            WbFor::Spell(card, mode) => self.cast(p, card, mode),
        }
    }

    /// As the costs of `source` (an ability's source or a spell) are paid: taps the helpers picked
    /// for its waterbend.
    pub(super) fn w5cc2_tap_helpers(&mut self, source: ObjId) {
        let matches = match &self.w5cc2.paying {
            Some((WbFor::Ability(id, _), _)) | Some((WbFor::Spell(id, _), _)) => *id == source,
            None => false,
        };
        if !matches {
            return;
        }
        let (_, helpers) = self.w5cc2.paying.take().expect("helpers");
        for h in helpers {
            if self.obj(h).zone == Zone::Battlefield {
                self.become_tapped(h);
            }
        }
    }

    /// Resolves one of the lane's effects.
    pub(super) fn w5cc2_effect(&mut self, item: &StackItem, e: W5cCost2Effect) {
        match e {
            W5cCost2Effect::ReturnSelfFromGraveyardWithCounter => {
                let src = item.source;
                if self.obj(src).zone != Zone::Graveyard {
                    return;
                }
                let zcc = self.obj(src).zcc + 1; // the permanent it becomes
                self.spell_enters_with_counters.push((src, zcc, 1));
                self.move_to(src, Zone::Battlefield);
                self.spell_enters_with_counters.retain(|e| e.0 != src);
            }
        }
    }

    // ------------------------------------------------------------------ web-slinging, sneak

    /// Whether `item` is the spell `id` cast using its web-slinging (core lane meta4's alternative
    /// cost, the returned creature in `extra`).
    fn w5cc2_web_cast(&self, id: ObjId, i: &StackItem) -> bool {
        if i.source != id || i.kind != StackKind::Spell || self.obj(id).copy_token || i.extra.is_none() {
            return false;
        }
        let mode = CastMode {
            x: i.x,
            alt: i.alt,
            kicked: i.kicked,
            flashback: i.flashback,
            extra: i.extra,
            mode: i.mode,
        };
        self.w5cm4.on && self.w5cm4_alt_mana(id, mode).is_some()
    }

    /// Sneak (`Action::CastWith(card, attacker)`): before the attacker is returned, what it attacks.
    pub(super) fn w5cc2_note_sneak(&mut self, card: ObjId, attacker: ObjId) {
        if !self.def_of(card).lp_pb.w5c_cost2.sneak_enters_attacking {
            return;
        }
        let walker = self.combat.as_ref().and_then(|c| {
            c.at_planeswalker
                .iter()
                .find(|&&(a, _)| a == attacker)
                .map(|&(_, w)| w)
        });
        let player = self
            .combat
            .as_ref()
            .and_then(|c| c.attacked.iter().find(|&&(a, _)| a == attacker).map(|&(_, q)| q));
        let zcc = self.obj(card).zcc;
        self.w5cc2.sneaks.retain(|e| e.0 != card);
        self.w5cc2.sneaks.push((card, zcc, player, walker));
    }

    /// A permanent spell is about to enter the battlefield: a web-slinging cast is remembered for
    /// the permanent it becomes, before its enters triggers check their "if".
    pub(super) fn w5cc2_spell_entering(&mut self, id: ObjId, item: &StackItem) {
        if self.def_of(id).lp_pb.w5c_cost2.web_cast_matters && self.w5cc2_web_cast(id, item) {
            let zcc = self.obj(id).zcc + 1; // the permanent it becomes
            self.w5cc2.web_cast.push((id, zcc));
        }
    }

    /// A permanent spell just entered the battlefield (`item` its spell): sneak's "tapped and
    /// attacking".
    pub(super) fn w5cc2_spell_entered(&mut self, id: ObjId, item: &StackItem) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let e = self.def_of(id).lp_pb.w5c_cost2;
        if !e.sneak_enters_attacking || !item.alt || item.kind != StackKind::Spell {
            return;
        }
        let Some(i) = self.w5cc2.sneaks.iter().position(|s| s.0 == id) else {
            return;
        };
        let (_, zcc, player, walker) = self.w5cc2.sneaks.remove(i);
        // From hand to the stack to the battlefield: the same card, two moves on.
        if self.obj(id).zcc != zcc + 2 {
            return;
        }
        self.obj_mut(id).tapped = true;
        let multi = self.multi_combat;
        if let Some(c) = self.combat.as_mut() {
            c.attackers.push(id);
            if let Some(w) = walker {
                c.at_planeswalker.push((id, w));
            }
            if let (true, Some(q)) = (multi, player) {
                c.attacked.push((id, q));
            }
        }
    }

    /// The lane's [`W5cCost2If`] about `source`.
    pub(super) fn w5cc2_condition(&self, cond: W5cCost2If, source: ObjId) -> bool {
        match cond {
            W5cCost2If::CastUsingWebSlinging => {
                let o = self.obj(source);
                o.zone == Zone::Battlefield && self.w5cc2.web_cast.contains(&(source, o.zcc))
            }
        }
    }

    // ------------------------------------------------------------------ lane D, meta4, activations

    /// Lane D's [`W5cCost2Cond`] for player `p` with these targets.
    pub(super) fn w5cc2_cost_condition(&self, p: PlayerId, cond: W5cCost2Cond, targets: &[Chosen]) -> bool {
        match cond {
            W5cCost2Cond::YourTurn => self.active == p,
            W5cCost2Cond::Targets(check) => targets.iter().any(|t| match *t {
                Chosen::Object(x, z) => {
                    let o = self.obj(x);
                    o.zcc == z && o.zone == Zone::Battlefield && self.w5cc2_check(check, x)
                }
                Chosen::Player(_) => false,
            }),
            W5cCost2Cond::AnOpponentControlsAtLeast(what, n) => self.opponents(p).any(|q| {
                !self.players[q].lost
                    && self.permanents(q).filter(|&x| self.w5cc2_what(what, x)).count() >= n as usize
            }),
            W5cCost2Cond::AttackedWithThisTurn(sub) => self.attacked_creatures_this_turn.iter().any(|&x| {
                let o = self.obj(x);
                o.controller == p && self.def_of(x).subtypes.iter().any(|s| s == sub)
            }),
        }
    }

    fn w5cc2_check(&self, check: W5cCost2Check, x: ObjId) -> bool {
        match check {
            W5cCost2Check::CreatureWithFlying => {
                self.types_of(x).creature && self.keywords(x).has(Keywords::FLYING)
            }
            W5cCost2Check::Subtype(sub) => self.has_subtype(x, sub),
            // Its mana value as it is now: a copy's, none for a face-down or eternalized one.
            W5cCost2Check::PermanentManaValue(n) => {
                let o = self.obj(x);
                let mv = if o.face_down || o.eternalized {
                    0
                } else {
                    self.def_of(x).cost.mana_value()
                };
                mv == n
            }
        }
    }

    /// The few `W3cAWhat` parts the lane's counts use: card types, nonbasic, basic.
    fn w5cc2_what(&self, what: W3cAWhat, x: ObjId) -> bool {
        let t = self.types_of(x);
        let typed = !(what.land || what.creature || what.artifact || what.enchantment || what.planeswalker)
            || (what.land && t.land)
            || (what.creature && t.creature)
            || (what.artifact && t.artifact)
            || (what.enchantment && t.enchantment)
            || (what.planeswalker && t.planeswalker);
        typed && (!what.nonbasic || !t.basic) && (!what.basic || t.basic)
    }

    /// Core lane meta4's object kind `kind` for object `x` (`permanent`: on the battlefield, read
    /// as it is; else a card, read as printed).
    pub(super) fn w5cc2_kind(&self, x: ObjId, kind: W5cCost2Kind, permanent: bool) -> bool {
        let t = if permanent {
            self.types_of(x)
        } else {
            self.def_of(x).types
        };
        match kind {
            W5cCost2Kind::Land => t.land,
            W5cCost2Kind::LegendaryCreature => t.legendary && t.creature,
            W5cCost2Kind::NonlandPermanent => !t.land && t.is_permanent(),
        }
    }

    /// `activations`: the `ActivateWith` ways of an ability with one of the lane's costs (true: it
    /// has one, and they're all in `v`).
    pub(super) fn w5cc2_activate_with(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        a: &Activated,
        v: &mut Vec<Action>,
    ) -> bool {
        if let Some(sac) = a.w5c_cost2.sacrifice {
            let ok = |x: ObjId| {
                let t = self.types_of(x);
                match sac {
                    W5cCost2Sac::AnotherCreatureOrToken => x != id && (t.creature || self.is_token(x)),
                    W5cCost2Sac::AnotherArtifactOrLand => x != id && (t.artifact || t.land),
                    W5cCost2Sac::ArtifactCreature => t.artifact && t.creature,
                    W5cCost2Sac::AnotherEnchantment => x != id && t.enchantment,
                }
            };
            // Only victims the activation is still affordable with (its mana kept from them).
            let affordable = |x: ObjId| {
                let (cost, exclude, source, _) = self.activation_bill(p, id, a, Some(x), 0, None);
                self.can_pay_for(p, &cost, exclude, PayFor::Ability(source))
            };
            v.extend(
                self.permanents(p)
                    .filter(|&x| ok(x) && !self.cant_be_sacrificed(x) && affordable(x))
                    .map(|x| Action::ActivateWith(id, n, x)),
            );
            return true;
        }
        if let Some(kind) = a.w5c_cost2.exile_card {
            v.extend(
                self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&x| x != id)
                    .filter(|&x| {
                        let t = self.def_of(x).types;
                        match kind {
                            W5cCost2Card::Artifact => t.artifact,
                            W5cCost2Card::ArtifactOrCreature => t.artifact || t.creature,
                        }
                    })
                    .map(|x| Action::ActivateWith(id, n, x)),
            );
            return true;
        }
        false
    }
}
