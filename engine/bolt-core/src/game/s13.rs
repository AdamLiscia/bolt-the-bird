//! Lane S, round 13: the pieces Kenrith (NL 426) needs.
//!
//! - Discounts on creatures' activated abilities (Training Grounds, Biomancer's Familiar, Agatha of
//!   the Vile Cauldron), with Zirda's, through [`Game::s13_ability_cost`].
//! - Teferi, Time Raveler: opponents cast only as a sorcery; his +1's sorceries with flash.
//! - "X mana of any one color" through the existing `Decision::ManaOfOneColor`; Incubation
//!   Druid's land types and Redshift's abilities-only mana as one ability per type.
//! - Biomancer's Familiar's adapt, graft's counter move, Approach of the Second Sun, Chromatic
//!   Orrery.
//! - Round 14 (The Mimeoplasm, NL 49): its enter-as-a-copy-of-exiled-graveyard-cards through the
//!   existing `Decision::EnterAsCopy` (asked twice), Hermit Druid, Midnight Tilling, fathomless
//!   descent counts (Terror Tide, Squirming Emergence), Cemetery Tampering's free play.
//!
//! The hooks in game.rs call the functions here; each is one line where it sits.

use super::*;
use crate::effect::{OneTypeMana, S13Effect};

/// Lane S's round-13 state on [`Game`].
#[derive(Clone, Debug)]
pub struct S13State {
    /// Biomancer's Familiar: (creature, its zone-change count, turn) whose next adapt this turn is
    /// as though it had no +1/+1 counters on it.
    pub adapt_ignores_counters: Vec<(ObjId, u32, u32)>,
    /// Teferi's +1: this player may cast sorcery spells as though they had flash until their next
    /// turn begins.
    pub sorcery_flash: Seats<bool>,
    /// Redshift's mana, which only abilities can spend: per player, per color (WUBRG), and the
    /// turn and step it was added in (it empties with the pool).
    pub ability_mana: Seats<([u32; 5], u32, Step)>,
    /// Spells named Approach of the Second Sun each player has cast this game (CR 601.2i: copies
    /// cast count too).
    pub approach_casts: Seats<u8>,
    /// The Mimeoplasm: (the entering card, the creature card picked first, to be copied) while the
    /// second pick is asked.
    pub mimeoplasm_first: Option<(ObjId, ObjId)>,
}

impl Default for S13State {
    fn default() -> Self {
        S13State {
            adapt_ignores_counters: Vec::new(),
            sorcery_flash: [false; MAX_SEATS],
            ability_mana: [([0; 5], 0, Step::PreGame); MAX_SEATS],
            approach_casts: [0; MAX_SEATS],
            mimeoplasm_first: None,
        }
    }
}

pub const APPROACH: &str = "Approach of the Second Sun";

impl Game {
    /// What `p` pays for activated ability `a` with mana cost `cost`, its source (for an ability an
    /// Aura or Equipment grants, the creature) being `source`: Zirda's discount if `zirda` (never for
    /// mana abilities), then creatures' abilities' discounts (Training Grounds, Biomancer's
    /// Familiar, Agatha), never below one mana in all; then, with Chromatic Orrery, colored pips as
    /// generic. Without those three cards and Orrery this is exactly the old Zirda-only cost.
    pub(super) fn s13_ability_cost(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        mut cost: ManaCost,
        zirda: bool,
    ) -> ManaCost {
        let mana_ability = a.ability.effects.iter().any(Game::adds_mana);
        // CR 601.2f: increases first, then reductions.
        if a.lppa_more_per_card_in_hand {
            let n = self.players[p].hand.len().min(200) as u8; // Loreseeker's Stone
            cost.generic = cost.generic.saturating_add(n);
        }
        if !mana_ability && !self.lppa.watch.is_empty() {
            cost.generic = cost.generic.saturating_add(self.lppa_opponent_tax(p));
            // Tithe Taker
        }
        cost = self.w3cd_ability_more(p, source, a, cost); // game/w3c_d.rs
        let mut n = if mana_ability || !zirda {
            0
        } else {
            self.ability_discount(p) as u32
        };
        if self.obj(source).zone == Zone::Battlefield && self.types_of(source).creature {
            n += self.s13_creature_ability_discount(p);
        }
        if n > 0 {
            let room = cost.mana_value().saturating_sub(1);
            cost.generic = cost.generic.saturating_sub(n.min(room).min(u8::MAX as u32) as u8);
        }
        cost = self.w3cd_ability_less(p, source, a, cost); // game/w3c_d.rs
        if a.w5c_power_up {
            cost = self.w5cstd1_power_up_cost(p, source, cost); // power-up (game/w5c_std1.rs)
        }
        if a.w5c_cost2.waterbend && self.w5cc2.on {
            cost = self.w5cc2_ability_cost(source, cost); // waterbend's helpers (game/w5c_cost2.rs)
        }
        if self.s13_spend_any_color(p) {
            cost = Game::s13_colored_as_generic(cost);
        }
        cost
    }

    /// The {N} less `p`'s creatures' activated abilities cost: Training Grounds and Biomancer's
    /// Familiar {2} each, Agatha her power.
    fn s13_creature_ability_discount(&self, p: PlayerId) -> u32 {
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| {
                let e = &self.def_of(x).mana_ext;
                let power = if e.creature_ability_discount_power {
                    self.power(x).max(0) as u32
                } else {
                    0
                };
                e.creature_ability_discount as u32 + power
            })
            .sum()
    }

    /// Chromatic Orrery: "You may spend mana as though it were mana of any color."
    pub(super) fn s13_spend_any_color(&self, p: PlayerId) -> bool {
        (!self.lppa.lattices.is_empty() && self.lppa_lattice_on()) // Mycosynth Lattice (game/lp_pa.rs)
            || self.permanents(p)
            .any(|x| self.def_of(x).mana_ext.spend_mana_as_any_color && !self.lost_abilities(x))
    }

    /// Colored, hybrid and two-brid pips paid with any mana: generic ({C} still needs colorless).
    pub(super) fn s13_colored_as_generic(mut cost: ManaCost) -> ManaCost {
        cost.generic += cost.colored.iter().sum::<u8>()
            + cost.hybrid.iter().sum::<u8>()
            + cost.twobrid.iter().sum::<u8>();
        cost.colored = [0; 5];
        cost.hybrid = [0; 10];
        cost.twobrid = [0; 5];
        cost
    }

    /// Teferi, Time Raveler: an opponent of `p` has "Each opponent can cast spells only any time
    /// they could cast a sorcery," and now isn't such a time for `p` (CR 307.1).
    pub(super) fn s13_cast_only_as_sorcery(&self, p: PlayerId) -> bool {
        let sorcery_time =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        !sorcery_time
            && self
                .opponents_permanents(p)
                .any(|x| self.def_of(x).mana_ext.opponents_cast_only_as_sorcery && !self.lost_abilities(x))
    }

    /// Teferi's +1 for `p`: sorcery spells as though they had flash.
    pub(super) fn s13_sorcery_flash(&self, p: PlayerId) -> bool {
        self.s13.sorcery_flash[p]
    }

    /// A turn began: Teferi's +1 for its player ends ("until your next turn").
    pub(super) fn s13_turn_began(&mut self, active: PlayerId) {
        self.s13.sorcery_flash[active] = false;
    }

    /// `p` cast `card`: Approach of the Second Sun counts its casts.
    pub(super) fn s13_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.def_of(card).name == APPROACH {
            self.s13.approach_casts[p] = self.s13.approach_casts[p].saturating_add(1);
        }
    }

    /// Whether `id` adapts now as though it had no +1/+1 counters on it (Biomancer's Familiar);
    /// adapting uses the effect up.
    pub(super) fn s13_take_adapt_ignores(&mut self, id: ObjId) -> bool {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        match self
            .s13
            .adapt_ignores_counters
            .iter()
            .position(|e| e.0 == id && e.1 == zcc && e.2 == turn)
        {
            Some(i) => {
                self.s13.adapt_ignores_counters.remove(i);
                true
            }
            None => false,
        }
    }

    /// Redshift's abilities-only mana `p` has now, per color; none for a spell.
    pub(super) fn s13_ability_mana_for(&self, p: PlayerId, spell: PayFor) -> [u32; 5] {
        let (n, turn, step) = self.s13.ability_mana[p];
        if matches!(spell, PayFor::Ability(_)) && turn == self.turn && step == self.step {
            n
        } else {
            [0; 5]
        }
    }

    /// The X of "Add X mana of any one color" from `src`.
    fn s13_one_color_amount(&self, p: PlayerId, src: ObjId, what: OneTypeMana) -> u32 {
        match what {
            OneTypeMana::LifeGainedThisTurn => self.life_gained_this_turn[p].max(0) as u32,
            OneTypeMana::GreatestOtherToughness => self
                .creatures(p)
                .filter(|&c| c != src)
                .map(|c| self.toughness(c).max(0) as u32)
                .max()
                .unwrap_or(0),
            OneTypeMana::PerKindCounter => self.obj(src).kind_counters.max(0) as u32,
        }
    }

    /// The source's power, or as it last existed.
    fn s13_source_power(&self, src: ObjId) -> i32 {
        if self.obj(src).zone == Zone::Battlefield {
            self.power(src)
        } else {
            self.obj(src).last_power
        }
    }

    /// Whether a land `p` controls could produce mana type `t` (WUBRG index, 5: colorless).
    fn s13_lands_could_make(&self, p: PlayerId, t: u8) -> bool {
        let m = self.lands_could_produce(p, None);
        if t < 5 {
            m.colors[t as usize]
        } else {
            m.colorless
        }
    }

    /// Activated ability `a` can't be activated now for a reason of its own here: Incubation
    /// Druid's ability for a type no land `p` controls could produce. False for every ability
    /// without a `LaneS13` effect.
    pub(super) fn s13_activation_blocked(&self, p: PlayerId, a: &Activated) -> bool {
        a.ability.effects.iter().any(|e| match e {
            Effect::LaneS13(S13Effect::AddLandType(t)) => !self.s13_lands_could_make(p, *t),
            _ => false,
        })
    }

    pub(super) fn s13_effect(&mut self, item: &StackItem, legal: &[bool], e: S13Effect) {
        let p = item.controller;
        let src = item.source;
        match e {
            S13Effect::NextAdaptIgnoresCounters(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Battlefield {
                        let entry = (c, self.obj(c).zcc, self.turn);
                        self.s13.adapt_ignores_counters.push(entry);
                    }
                }
            }
            S13Effect::SorceriesFlashUntilYourNextTurn => self.s13.sorcery_flash[p] = true,
            S13Effect::MoveOnePlusCounterFromSourceTo(slot) => {
                let to = Game::slot_object(item, legal, slot);
                if let Some(to) = to.filter(|&c| self.obj(c).zone == Zone::Battlefield) {
                    if self.obj(src).zone == Zone::Battlefield && self.obj(src).counters > 0 {
                        self.move_counter_kind(p, src, to, 0);
                    }
                }
            }
            S13Effect::AddEitherPerSourcePower(a, b) => {
                let n = self.s13_source_power(src).max(0) as usize;
                self.players[p]
                    .pool
                    .extend(std::iter::repeat_n(ManaSource::of(&[a, b]), n));
            }
            S13Effect::AddOneType(what) => {
                let n = self.s13_one_color_amount(p, src, what).min(u8::MAX as u32) as u8;
                if n > 0 {
                    self.ask(p, Decision::ManaOfOneColor { source: src, n });
                }
            }
            S13Effect::AddLandType(t) => {
                if self.s13_lands_could_make(p, t) {
                    let n = if self.obj(src).counters > 0 { 3 } else { 1 };
                    let m = if t < 5 {
                        ManaSource::of(&[crate::Color::ALL[t as usize]])
                    } else {
                        ManaSource {
                            colorless: true,
                            ..ManaSource::default()
                        }
                    };
                    self.players[p].pool.extend(std::iter::repeat_n(m, n));
                }
            }
            S13Effect::AddAbilityManaPerPower(color) => {
                let n = self.s13_source_power(src).max(0) as u32;
                let (mut now, turn, step) = self.s13.ability_mana[p];
                if !(turn == self.turn && step == self.step) {
                    now = [0; 5];
                }
                now[color as usize] += n;
                self.s13.ability_mana[p] = (now, self.turn, self.step);
            }
            S13Effect::ApproachOfTheSecondSun => {
                // "If this spell was cast from your hand and you've cast another spell named
                // Approach of the Second Sun this game, you win the game."
                let on_stack = self.obj(src).zone == Zone::Stack;
                if on_stack && self.obj(src).from_hand && self.s13.approach_casts[p] >= 2 {
                    self.s13_win(p);
                    return;
                }
                // "Otherwise, put Approach of the Second Sun into its owner's library seventh from
                // the top and you gain 7 life." (A library with fewer than six cards: the bottom.)
                if on_stack && !self.is_token(src) {
                    let owner = self.obj(src).owner;
                    self.move_to(src, Zone::Library);
                    let lib = &mut self.players[owner].library;
                    if let Some(i) = lib.iter().position(|&c| c == src) {
                        lib.remove(i);
                        let at = lib.len().saturating_sub(6);
                        lib.insert(at, src);
                    }
                }
                self.gain_life(p, 7);
            }
            S13Effect::DrawPerColorAmongYourPermanents => {
                let mut colors = [false; 5];
                for x in self.permanents(p).collect::<Vec<_>>() {
                    for (c, has) in colors.iter_mut().zip(self.colors_of(x)) {
                        *c |= has;
                    }
                }
                let n = colors.iter().filter(|&&c| c).count() as u32;
                if n > 0 {
                    self.draws_with_dredge(vec![(p, n)], false);
                }
            }
            S13Effect::RevealUntilBasicLandRestGraveyard => {
                let mut revealed = Vec::new();
                let mut found = None;
                for &c in self.players[p].library.iter().rev() {
                    if self.def_of(c).types.basic && self.def_of(c).types.land {
                        found = Some(c);
                        break;
                    }
                    revealed.push(c);
                }
                if let Some(c) = found {
                    self.move_to(c, Zone::Hand);
                }
                for c in revealed {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            S13Effect::MillMayReturnPermanent(n) => {
                let mut milled = self.mill(p, n as usize); // game/lp_mill.rs
                milled.retain(|&c| self.obj(c).zone == Zone::Graveyard);
                if milled.iter().any(|&c| self.def_of(c).types.is_permanent()) {
                    let d = Decision::LookPick {
                        cards: milled,
                        pick: Pick::Permanent,
                        to: LookTo::Hand,
                        rest: None,
                    };
                    self.ask(p, d);
                }
            }
            S13Effect::AllCreaturesMinusYourGraveyardPermanents => {
                let x = self.s13_graveyard_permanents(p) as i32;
                if x > 0 {
                    for who in [Who::You, Who::EachOpponent] {
                        self.run_effect(
                            item,
                            legal,
                            Effect::PumpAll {
                                who,
                                power: -x,
                                toughness: -x,
                            },
                        );
                    }
                }
            }
            S13Effect::PlayHideawayIfGraveyardAtLeast(n) => {
                if self.players[p].graveyard.len() >= n as usize {
                    self.open_hideaway_free_cast(src, p);
                }
            }
        }
    }

    /// `p` wins the game (as `Effect::WinTheGame`).
    fn s13_win(&mut self, p: PlayerId) {
        self.win_game(p);
    }

    /// The number of permanent cards in `p`'s graveyard (fathomless descent).
    pub(super) fn s13_graveyard_permanents(&self, p: PlayerId) -> u32 {
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.is_permanent())
            .count() as u32
    }

    /// Whether `card` is The Mimeoplasm (its printed replacement, before it copies anything).
    pub(super) fn s13_is_mimeoplasm(&self, card: ObjId) -> bool {
        self.def_of(card)
            .zones
            .enters_as_copy_of_exiled_graveyard_creature
    }

    /// Creature cards in every graveyard, you first.
    fn s13_graveyard_creature_cards(&self, p: PlayerId) -> Vec<ObjId> {
        std::iter::once(p)
            .chain(self.opponents(p))
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| self.def_of(c).types.creature)
            .collect()
    }

    /// The Mimeoplasm resolved onto the battlefield: ask "you may exile two creature cards from
    /// graveyards" when there are two to exile (fewer: it can't, and enters as itself).
    pub(super) fn s13_mimeoplasm_asks(&mut self, card: ObjId) -> bool {
        if !self.s13_is_mimeoplasm(card) || self.obj(card).zone != Zone::Battlefield {
            return false;
        }
        self.s13.mimeoplasm_first = None;
        self.s13_graveyard_creature_cards(self.obj(card).controller).len() >= 2
    }

    /// `Decision::EnterAsCopy` for The Mimeoplasm: first any creature card in a graveyard (the one
    /// to copy) or `No`; then another one (whose power is the counters), no `No`: two are exiled.
    pub(super) fn s13_mimeoplasm_options(&self, card: ObjId) -> Vec<Action> {
        let p = self.obj(card).controller;
        let cards = self.s13_graveyard_creature_cards(p);
        match self.s13.mimeoplasm_first {
            Some((c, first)) if c == card => cards
                .into_iter()
                .filter(|&x| x != first)
                .map(Action::Pick)
                .collect(),
            _ => {
                let mut v: Vec<Action> = cards.into_iter().map(Action::Pick).collect();
                v.push(Action::No);
                v
            }
        }
    }

    /// The answer to `Decision::EnterAsCopy`: for any other card, as it is. For The Mimeoplasm, the
    /// first pick is remembered and the second asked (`None`: asked); after the second, both cards
    /// are exiled and the copy goes ahead as `Pick(first)`, with the second card's power as
    /// additional +1/+1 counters.
    pub(super) fn s13_mimeoplasm_answer(
        &mut self,
        p: PlayerId,
        card: ObjId,
        a: Action,
    ) -> Option<(Action, i32)> {
        if !self.s13_is_mimeoplasm(card) {
            return Some((a, 0));
        }
        match (self.s13.mimeoplasm_first.take(), a) {
            (None, Action::Pick(first)) => {
                self.s13.mimeoplasm_first = Some((card, first));
                self.ask(p, Decision::EnterAsCopy { card });
                None
            }
            (Some((_, first)), Action::Pick(other)) => {
                let power = self.def_of(other).power.max(0);
                self.move_to(first, Zone::Exile);
                self.move_to(other, Zone::Exile);
                Some((Action::Pick(first), power))
            }
            _ => Some((Action::No, 0)),
        }
    }
}
