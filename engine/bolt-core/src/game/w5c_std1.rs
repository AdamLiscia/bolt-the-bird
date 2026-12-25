//! Push 5 core, lane std1: the pieces the biggest clusters of parked post-rotation Standard cards
//! need. Nothing here is read by a card that doesn't opt in, so no existing card or game changes;
//! every choice is the player's, through decisions that already exist.
//!
//! - **Converge** (CR 207.2c, "the number of colors of mana spent to cast this spell"), from the
//!   mana that really paid (`Game::colors_spent`):
//!   - [`W3cACount::W5cStd1`] with [`W5cStd1Count::ConvergeSource`]: the source's, as a spell on
//!     the stack, or as the permanent it became (its enters trigger) while it's the same object
//!     that was cast; 0 for a permanent that wasn't cast (put onto the battlefield, a copy). With
//!     [`W5cStd1Count::ConvergeExtra`]: the trigger's spell's ("for each color of mana spent to cast
//!     that spell"). Any lane-A count user takes them (damage, draw, discard, life, counters, pump).
//!   - [`W5cStd1Ext::converge_enters`]: "This creature enters with a +1/+1 counter on it for each
//!     color of mana spent to cast it." (only as the spell it was cast as resolves);
//!   - [`W5cStd1Effect::CastCreatureEntersWithConverge`]: "Whenever you cast a creature spell, that
//!     creature enters with X additional +1/+1 counters on it, where X is the number of colors of
//!     mana spent to cast it." (Wildgrowth Archaic), counted as the trigger resolves.
//! - **Tokens with counters** ([`W5cStd1Effect::TokensWithCounters`]): "Create N [token]s. Put X
//!   +1/+1 counters on each of them", X any lane-A count taken as it resolves (the Fractals: X,
//!   cards drawn this turn, differently named lands, converge). Each token this created and still on
//!   the battlefield gets them (a doubled creation's tokens too).
//! - **Power-up** (`Activated::w5c_power_up`): "Power-up — [cost]: [effect]" means "[cost]:
//!   [effect]. Activate only once. This ability costs [its mana cost] less to activate if this
//!   permanent entered this turn." Once per object (CR 400.7: a permanent that leaves and returns
//!   is a new object). The reduction is the permanent's mana cost: each colored, hybrid and {C}
//!   symbol takes off a matching one, any of it left over (and the generic part) comes off the
//!   generic part (CR 118.7). With it:
//!   - [`W5cStd1Ext::power_up_less_others`]: "Power-up abilities of other creatures you control
//!     cost {N} less to activate." (Hulk, Gamma Goliath);
//!   - [`W5cStd1Ext::power_up_extra_use`]: "Each power-up ability of permanents you control can be
//!     activated an additional time." (Wonder Man; each one adds a use).
//! - **Teamwork N** ([`W5cStd1Ext::teamwork`]): "As an additional cost to cast this spell, you may
//!   tap any number of creatures you control with total power N or more." Cast plainly, or with
//!   `Action::CastWith` naming the first creature to tap; if its power isn't enough alone the player
//!   picks the rest with `Decision::PayWithObjects` (`ObjectsCost::W5cStd1Teamwork`, `need` the
//!   power N), one at a time, until their total power is N or more (`No`: not cast). They're tapped
//!   and the spell is cast "using teamwork": kicked (`CastMode::kicked`, so `CardDef::kicked_spell`
//!   is its teamwork version). A modal "Choose one. If this spell was cast using teamwork, choose
//!   both instead." spell has the both-modes ability last: plain casts offer the others, teamwork
//!   casts only that one. A teamwork cast isn't a kicked spell to anything else ("whenever you cast
//!   a kicked spell").
//!
//! Caps: teamwork offers creatures with power above 0 and stops asking once the total power
//! reaches N (as crew does: a creature beyond N can't be added), and only picks that leave the
//! spell's mana payable (as conspire does). The creatures are tapped as the spell is cast, before
//! its mana is paid (as conspire's are). Teamwork can't be paid during a free cast (cascade, "cast
//! without paying its mana cost" windows): those cast it plainly, and a modal teamwork card's
//! both-modes mode is never offered there.

use super::*;
use crate::game::w3c_a::W3cACount;

/// The lane's text on a card (`LpPbExt::w5c_std1`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cStd1Ext {
    /// Converge: "This creature enters with a +1/+1 counter on it for each color of mana spent to
    /// cast it."
    pub converge_enters: bool,
    /// Teamwork N (0: none).
    pub teamwork: u8,
    /// "Power-up abilities of other creatures you control cost {N} less to activate."
    pub power_up_less_others: u8,
    /// "Each power-up ability of permanents you control can be activated an additional time."
    pub power_up_extra_use: bool,
}

impl W5cStd1Ext {
    fn any(&self) -> bool {
        self.converge_enters || self.teamwork > 0 || self.power_up_less_others > 0 || self.power_up_extra_use
    }
}

/// The lane's counts ([`W3cACount::W5cStd1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStd1Count {
    /// Converge: the colors of mana spent to cast the source (this spell, or this permanent while
    /// it's the object that was cast).
    ConvergeSource,
    /// The colors of mana spent to cast the trigger's spell (`extra`).
    ConvergeExtra,
}

/// The lane's effects ([`Effect::LaneW5cStd1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStd1Effect {
    /// "Create `n` [token `def`]s. Put X +1/+1 counters on each of them", X the count.
    TokensWithCounters {
        def: usize,
        n: u8,
        count: &'static W3cACount,
    },
    /// Wildgrowth Archaic: the creature spell in `extra` enters with X additional +1/+1 counters,
    /// X the colors of mana spent to cast it.
    CastCreatureEntersWithConverge,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cStd1State {
    /// A card with `W5cStd1Ext` text is in the game.
    pub on: bool,
    /// Power-up activations: (permanent, its zone-change count, ability number, times activated).
    pub power_ups: Vec<(ObjId, u32, usize, u8)>,
}

impl Game {
    pub(super) fn w5cstd1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cstd1.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_std1.any());
    }

    /// The colors of mana spent to cast `card`, as a number (CR 207.2c).
    fn w5cstd1_colors(&self, card: ObjId) -> i32 {
        self.colors_spent(card).count_ones() as i32
    }

    /// [`W3cACount::W5cStd1`] for an ability of `source` (`item`: the stack entry, if any).
    pub(super) fn w5cstd1_count(&self, c: W5cStd1Count, source: ObjId, item: Option<&StackItem>) -> i32 {
        match c {
            W5cStd1Count::ConvergeSource => {
                let o = self.obj(source);
                match o.zone {
                    Zone::Stack => self.w5cstd1_colors(source),
                    Zone::Battlefield => {
                        let same = item.is_none_or(|i| i.source_zcc.is_none_or(|z| z == o.zcc));
                        if o.was_cast && same {
                            self.w5cstd1_colors(source)
                        } else {
                            0
                        }
                    }
                    // Gone since: as it last existed on the battlefield (CR 608.2h).
                    _ => {
                        let left = item.and_then(|i| i.source_zcc).is_some_and(|z| z + 1 == o.zcc);
                        if o.was_cast && left {
                            self.w5cstd1_colors(source)
                        } else {
                            0
                        }
                    }
                }
            }
            W5cStd1Count::ConvergeExtra => item.and_then(|i| i.extra).map_or(0, |s| self.w5cstd1_colors(s)),
        }
    }

    /// The +1/+1 counters `id` enters with by this lane's text, entering from `from`.
    pub(super) fn w5cstd1_enters(&self, id: ObjId, from: Zone) -> i32 {
        if from == Zone::Stack && self.def_of(id).lp_pb.w5c_std1.converge_enters && !self.obj(id).copy_token {
            self.w5cstd1_colors(id)
        } else {
            0
        }
    }

    pub(super) fn w5cstd1_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cStd1Effect) {
        let p = item.controller;
        match e {
            W5cStd1Effect::TokensWithCounters { def, n, count } => {
                let x = self.w3ca_count_item(*count, item, legal);
                let mut made = Vec::new();
                for _ in 0..n {
                    self.create_token(p, def);
                    made.extend(self.last_created.iter().copied());
                }
                for t in made {
                    if self.obj(t).zone == Zone::Battlefield {
                        self.add_counters(t, x);
                    }
                }
            }
            W5cStd1Effect::CastCreatureEntersWithConverge => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Stack) {
                    let n = self.w5cstd1_colors(c);
                    if n > 0 {
                        let zcc = self.obj(c).zcc + 1;
                        self.spell_enters_with_counters.push((c, zcc, n));
                    }
                }
            }
        }
    }

    // ---- power-up ----

    /// How many times `p`'s power-up abilities may be activated: once, plus one for each Wonder Man.
    fn w5cstd1_power_up_uses(&self, p: PlayerId) -> u8 {
        let extra = self
            .permanents(p)
            .filter(|&x| self.def_of(x).lp_pb.w5c_std1.power_up_extra_use && !self.lost_abilities(x))
            .count();
        (1 + extra).min(u8::MAX as usize) as u8
    }

    /// Whether power-up ability `n` of `id` has been activated as many times as `p` may.
    pub(super) fn w5cstd1_power_up_spent(&self, p: PlayerId, id: ObjId, n: usize) -> bool {
        let zcc = self.obj(id).zcc;
        let used = self
            .w5cstd1
            .power_ups
            .iter()
            .find(|e| e.0 == id && e.1 == zcc && e.2 == n)
            .map_or(0, |e| e.3);
        used >= self.w5cstd1_power_up_uses(p)
    }

    /// Power-up ability `n` of `id` is being activated.
    pub(super) fn w5cstd1_power_up_activated(&mut self, id: ObjId, n: usize) {
        let zcc = self.obj(id).zcc;
        self.w5cstd1.power_ups.retain(|e| e.0 != id || e.1 == zcc);
        match self.w5cstd1.power_ups.iter_mut().find(|e| e.0 == id && e.2 == n) {
            Some(e) => e.3 = e.3.saturating_add(1),
            None => self.w5cstd1.power_ups.push((id, zcc, n, 1)),
        }
    }

    /// A power-up ability's cost for `p` with `source`: less its mana cost if it entered this
    /// turn, and less each other Hulk's {N} for a creature.
    pub(super) fn w5cstd1_power_up_cost(&self, p: PlayerId, source: ObjId, mut cost: ManaCost) -> ManaCost {
        let o = self.obj(source);
        if o.zone == Zone::Battlefield && o.entered_turn == self.turn && self.turn > 0 {
            cost = Game::w5cstd1_reduce_by(cost, &self.def_of(source).cost);
        }
        if o.zone == Zone::Battlefield && self.types_of(source).creature {
            let less: u32 = self
                .permanents(p)
                .filter(|&x| x != source && !self.lost_abilities(x))
                .map(|x| u32::from(self.def_of(x).lp_pb.w5c_std1.power_up_less_others))
                .sum();
            cost.generic = cost.generic.saturating_sub(less.min(u8::MAX as u32) as u8);
        }
        cost
    }

    /// `cost` reduced by the mana cost `by` (CR 118.7): each colored, hybrid, monocolored hybrid and
    /// {C} symbol of `by` takes off a matching symbol; what doesn't match, and `by`'s generic part,
    /// comes off the generic part.
    pub(super) fn w5cstd1_reduce_by(mut cost: ManaCost, by: &ManaCost) -> ManaCost {
        let mut generic = u32::from(by.generic);
        for k in 0..5 {
            let r = cost.colored[k].min(by.colored[k]);
            cost.colored[k] -= r;
            generic += u32::from(by.colored[k] - r);
            let r = cost.twobrid[k].min(by.twobrid[k]);
            cost.twobrid[k] -= r;
            generic += u32::from(by.twobrid[k] - r);
        }
        for k in 0..10 {
            let r = cost.hybrid[k].min(by.hybrid[k]);
            cost.hybrid[k] -= r;
            generic += u32::from(by.hybrid[k] - r);
        }
        let r = cost.colorless.min(by.colorless);
        cost.colorless -= r;
        generic += u32::from(by.colorless - r);
        cost.generic = cost.generic.saturating_sub(generic.min(u8::MAX as u32) as u8);
        cost
    }

    // ---- teamwork ----

    /// Teamwork N of `card` (0: none).
    pub(super) fn w5cstd1_teamwork(&self, card: ObjId) -> u8 {
        self.def_of(card).lp_pb.w5c_std1.teamwork
    }

    /// The cast mode of `card` cast using teamwork: kicked, and a modal card's last (both) mode.
    fn w5cstd1_teamwork_mode(&self, card: ObjId) -> CastMode {
        let modes = self.def_of(card).modes.len();
        CastMode {
            kicked: true,
            mode: (modes > 0).then(|| (modes - 1) as u8),
            ..CastMode::default()
        }
    }

    /// Whether `card` can still be cast using teamwork with `tapped` tapped.
    fn w5cstd1_teamwork_affordable(&self, p: PlayerId, card: ObjId, tapped: &[ObjId]) -> bool {
        let mode = self.w5cstd1_teamwork_mode(card);
        if !self.untapped_sources(p).iter().any(|s| tapped.contains(&s.0)) {
            return self.mode_affordable(p, card, mode);
        }
        let mut g = self.clone();
        for &t in tapped {
            g.obj_mut(t).tapped = true;
        }
        g.mode_affordable(p, card, mode)
    }

    /// The creatures `p` may tap next for `card`'s teamwork, `chosen` picked already.
    pub(super) fn w5cstd1_teamwork_options(&self, p: PlayerId, card: ObjId, chosen: &[ObjId]) -> Vec<ObjId> {
        self.creatures(p)
            .filter(|&c| c != card && !self.obj(c).tapped && !chosen.contains(&c) && self.power(c) > 0)
            .filter(|&c| {
                let mut tapped = chosen.to_vec();
                tapped.push(c);
                self.w5cstd1_teamwork_affordable(p, card, &tapped)
            })
            .collect()
    }

    fn w5cstd1_total_power(&self, chosen: &[ObjId]) -> i32 {
        chosen
            .iter()
            .map(|&c| self.power(c))
            .fold(0i32, |a, b| a.saturating_add(b))
    }

    /// A modal teamwork card's both-modes mode is never one of its ordinary ways to be cast (free
    /// casts included): only a teamwork cast chooses it.
    pub(super) fn w5cstd1_drop_both_modes(&self, card: ObjId, modes: &mut Vec<(Action, CastMode)>) {
        let def = self.def_of(card);
        if def.lp_pb.w5c_std1.teamwork > 0 && !def.modes.is_empty() {
            let last = (def.modes.len() - 1) as u8;
            modes.retain(|m| m.0 != Action::CastModal(card, last));
        }
    }

    /// `card`'s ways to be cast with its teamwork ones added (and a modal card's both-modes mode
    /// taken out of its plain casts).
    pub(super) fn w5cstd1_with_teamwork(
        &self,
        p: PlayerId,
        card: ObjId,
        mut modes: Vec<(Action, CastMode)>,
    ) -> Vec<(Action, CastMode)> {
        let n = self.w5cstd1_teamwork(card);
        if n == 0 {
            return modes;
        }
        let def = self.def_of(card);
        let plain = if def.modes.is_empty() {
            modes.iter().any(|m| m.0 == Action::Cast(card))
        } else {
            let last = (def.modes.len() - 1) as u8;
            let any = modes
                .iter()
                .any(|m| matches!(m.0, Action::CastModal(c, _) if c == card));
            modes.retain(|m| m.0 != Action::CastModal(card, last));
            any && self.trigger_can_target(&Game::casting(card, p), &def.modes[last as usize])
        };
        if !plain {
            return modes;
        }
        let all: Vec<ObjId> = self
            .creatures(p)
            .filter(|&c| c != card && !self.obj(c).tapped && self.power(c) > 0)
            .collect();
        if self.w5cstd1_total_power(&all) < i32::from(n) {
            return modes;
        }
        let mode = self.w5cstd1_teamwork_mode(card);
        for x in self.w5cstd1_teamwork_options(p, card, &[]) {
            modes.push((Action::CastWith(card, x), mode));
        }
        modes
    }

    /// `Action::CastWith(card, first)` for a teamwork card: tap and cast if `first` is enough,
    /// else the rest are picked next.
    pub(super) fn w5cstd1_teamwork_begin(&mut self, p: PlayerId, card: ObjId, first: ObjId) {
        let need = self.w5cstd1_teamwork(card);
        if self.power(first) >= i32::from(need) {
            self.w5cstd1_teamwork_cast(p, card, vec![first]);
        } else {
            self.ask(
                p,
                Decision::PayWithObjects {
                    source: card,
                    cost: s16::ObjectsCost::W5cStd1Teamwork,
                    chosen: vec![first],
                    need,
                },
            );
        }
    }

    /// Answers teamwork's `Decision::PayWithObjects`: `Pick` adds a creature (casting once their
    /// total power is enough), anything else casts nothing.
    pub(super) fn w5cstd1_teamwork_answer(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mut chosen: Vec<ObjId>,
        need: u8,
        a: Action,
    ) {
        let Action::Pick(x) = a else {
            self.give_priority(p); // not cast: nothing was tapped
            return;
        };
        chosen.push(x);
        if self.w5cstd1_total_power(&chosen) >= i32::from(need) {
            self.w5cstd1_teamwork_cast(p, card, chosen);
        } else {
            self.ask(
                p,
                Decision::PayWithObjects {
                    source: card,
                    cost: s16::ObjectsCost::W5cStd1Teamwork,
                    chosen,
                    need,
                },
            );
        }
    }

    fn w5cstd1_teamwork_cast(&mut self, p: PlayerId, card: ObjId, chosen: Vec<ObjId>) {
        for c in chosen {
            self.become_tapped(c);
        }
        let mode = self.w5cstd1_teamwork_mode(card);
        self.cast(p, card, mode);
    }
}
