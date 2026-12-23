//! Push 4 core piece costs2: costs, colors spent and casting. Everything is behind
//! `W4cCosts2State::on`, set only by a card with one of these pieces.
//!
//! - Myth Unbound and Seal of the Guildpact (`W4cCosts2Ext`): discounts counted for the spell being
//!   cast, added to core lane D's change (game/w3c_d.rs).
//! - Avatar of Fury and Monastery Siege: a condition and a kind of spell in lane D's own enums.
//! - Firespout: which of red and green was spent. The engine pays by itself, so when the lands that
//!   paid could have made different colors, the player says which they were. Known limit: that's asked as
//!   Firespout resolves, though it's settled as the cost is paid (CR 601.2h), so nobody knows it while
//!   they can still respond.
//! - Taigam, Ojutai Master: rebound given to a spell on the stack, and what can't be countered.
//! - Bone Miser's three discard triggers, Magus of the Vineyard's trigger in every first main phase,
//!   Counterflux's overload, Divergent Transformations, and Fireball's even division.

use super::*;
use crate::effect::{Ability, Effect, When};

/// The kinds of card Bone Miser's triggers tell apart. A land creature card is both of the first two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCosts2Card {
    Creature,
    Land,
    NoncreatureNonland,
}

/// This lane's static text on a permanent (`CardDef::zones.w4c_costs2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCosts2Ext {
    /// "Your commander costs {1} less to cast for each time it's been cast from the command zone
    /// this game."
    pub commander_less_per_cast: bool,
    /// With `choose_color`: "As this enters, choose two colors. Each spell you cast costs {1} less to
    /// cast for each of the chosen colors it is."
    pub two_colors_less: bool,
    /// "Instant, sorcery, and Dragon spells you control can't be countered."
    pub instants_sorceries_dragons_uncounterable: bool,
}

/// This lane's effects ([`Effect::LaneW4cCosts2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCosts2Effect {
    /// 3 damage to each creature without flying if {R} was spent to cast this spell and 3 damage to
    /// each creature with flying if {G} was spent.
    Firespout,
    /// Exile the target creatures. For each of them, its controller reveals cards from the top of
    /// their library until they reveal a creature card, puts it onto the battlefield, then shuffles.
    ExileTargetsForNextCreatures,
    /// Counter each spell you don't control.
    CounterEachSpellYouDontControl,
    /// "That player adds": the player whose main phase it is.
    ActivePlayerAddsMana { color: crate::Color, n: u8 },
    /// "That spell gains rebound": the trigger's spell.
    ThatSpellGainsRebound,
    /// X damage divided evenly, rounded down, among the targets still legal.
    XDamageDividedEvenly,
}

/// The lane's state. Empty in a game without its cards.
#[derive(Clone, Debug, Default)]
pub struct W4cCosts2State {
    pub on: bool,
    /// The first of a Seal's two colors: (Seal, its zcc, WUBRG index). The second is `chosen_color`.
    first_colors: Vec<(ObjId, u32, u8)>,
    /// Creatures declared as attackers: (creature, zcc, turn). Only this turn's.
    attacked: Vec<(ObjId, u32, u32)>,
    /// Spells on the stack that gained rebound, with their zcc there.
    rebound: Vec<(ObjId, u32)>,
    /// The answers Firespout's question offers: bit 0 red was spent, bit 1 green.
    spent_choices: Vec<u8>,
}

fn w4c_costs2_when(w: When) -> bool {
    matches!(
        w,
        When::W4cCosts2YouDiscard(_)
            | When::W4cCosts2EachFirstMainPhase
            | When::W4cCosts2YourCommanderToCommandZone
            | When::W4cCosts2InstantOrSorceryFromHandAfterAttacking
    )
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_costs2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cCosts2(_)));
        let (mut on, mut costs) = (false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let e = &f.zones.w4c_costs2;
            costs |= e.commander_less_per_cast || e.two_colors_less;
            on |= *e != W4cCosts2Ext::default()
                || f.spell.as_ref().is_some_and(mine)
                || f.overload_spell.as_ref().is_some_and(mine)
                || f.modes.iter().any(mine)
                || f.triggers
                    .iter()
                    .any(|t| w4c_costs2_when(t.when) || mine(&t.ability));
        }
        self.w4c_costs2.on |= on;
        self.w3cd.on |= costs; // the discounts are added in game/w3c_d.rs
    }

    // ---- what spells cost ----

    /// How much less `c`, a spell of these colors, costs player `p`.
    pub(super) fn w4c_costs2_less(&self, p: PlayerId, c: ObjId, colors: [bool; 5]) -> u32 {
        let mut less = 0;
        for &x in &self.battlefield {
            let e = self.def_of(x).zones.w4c_costs2;
            if !(e.commander_less_per_cast || e.two_colors_less) || self.lost_abilities(x) {
                continue;
            }
            let you = self.obj(x).controller;
            if e.commander_less_per_cast && self.obj(c).owner == you && self.is_commander(c) {
                less += self.w4c_costs2_commander_casts(c);
            }
            if e.two_colors_less && you == p {
                let chosen = self.w4c_costs2_two_colors(x);
                less += chosen.iter().flatten().filter(|&&k| colors[k as usize]).count() as u32;
            }
        }
        less
    }

    /// How many times the commander `c` was cast from the command zone before now: the cast going
    /// on doesn't count, as in the commander tax (CR 903.8).
    fn w4c_costs2_commander_casts(&self, c: ObjId) -> u32 {
        let o = self.obj(c);
        if o.zone == Zone::Stack && o.from_command {
            o.commander_tax as u32 / 2
        } else {
            o.command_zone_casts as u32
        }
    }

    fn w4c_costs2_two_colors(&self, x: ObjId) -> [Option<u8>; 2] {
        let o = self.obj(x);
        let first = self
            .w4c_costs2
            .first_colors
            .iter()
            .find(|e| (e.0, e.1) == (x, o.zcc))
            .map(|e| e.2);
        [first, o.chosen_color]
    }

    /// The color a card that has two chosen already has, while its second is being chosen.
    pub(super) fn w4c_costs2_first_color(&self, card: ObjId) -> Option<u8> {
        self.def_of(card)
            .zones
            .w4c_costs2
            .two_colors_less
            .then(|| self.obj(card).chosen_color)
            .flatten()
    }

    /// `p` chose color `c` for `card`. True if that was the first of two: the second is asked for.
    pub(super) fn w4c_costs2_color_chosen(&mut self, p: PlayerId, card: ObjId, c: u8) -> bool {
        if !self.def_of(card).zones.w4c_costs2.two_colors_less {
            return false;
        }
        match self.w4c_costs2_first_color(card) {
            None => {
                self.obj_mut(card).chosen_color = Some(c);
                self.ask(p, Decision::ChooseColor { card });
                true
            }
            Some(first) => {
                let zcc = self.obj(card).zcc;
                self.w4c_costs2.first_colors.retain(|e| e.0 != card);
                self.w4c_costs2.first_colors.push((card, zcc, first));
                false // the second goes in `chosen_color`
            }
        }
    }

    // ---- triggers ----

    /// `owner` discarded `id`.
    pub(super) fn w4c_costs2_discarded(&mut self, id: ObjId, owner: PlayerId) {
        let t = self.types_of(id);
        for (kind, is) in [
            (W4cCosts2Card::Creature, t.creature),
            (W4cCosts2Card::Land, t.land),
            (W4cCosts2Card::NoncreatureNonland, !t.creature && !t.land),
        ] {
            if is {
                let before = self.triggered.len();
                self.fire(owner, When::W4cCosts2YouDiscard(kind), None);
                self.fill_triggering(before, id);
            }
        }
    }

    /// The active player's first main phase begins: each player's permanents see it.
    pub(super) fn w4c_costs2_first_main(&mut self) {
        let mut seats: Vec<PlayerId> = vec![self.active];
        seats.extend(self.opponents(self.active));
        for q in seats {
            self.fire(q, When::W4cCosts2EachFirstMainPhase, None);
        }
    }

    /// `id` was put into the command zone.
    pub(super) fn w4c_costs2_to_command_zone(&mut self, id: ObjId) {
        if self.is_commander(id) {
            let owner = self.obj(id).owner;
            self.fire(owner, When::W4cCosts2YourCommanderToCommandZone, None);
        }
    }

    /// `c` was declared as an attacker.
    pub(super) fn w4c_costs2_attacked(&mut self, c: ObjId) {
        let (zcc, turn) = (self.obj(c).zcc, self.turn);
        self.w4c_costs2.attacked.retain(|e| e.2 == turn);
        self.w4c_costs2.attacked.push((c, zcc, turn));
    }

    /// `p` cast the instant or sorcery `card` from their hand. "If [this] attacked this turn" can't
    /// become false before the trigger resolves, so it's only checked here (CR 603.4).
    pub(super) fn w4c_costs2_cast_from_hand(&mut self, p: PlayerId, card: ObjId) {
        let before = self.triggered.len();
        self.fire(p, When::W4cCosts2InstantOrSorceryFromHandAfterAttacking, None);
        for mut t in self.triggered.split_off(before) {
            let (x, turn) = (t.source, self.turn);
            if self.w4c_costs2.attacked.contains(&(x, self.obj(x).zcc, turn)) {
                t.extra = Some(card);
                self.triggered.push(t);
            }
        }
    }

    // ---- countering and rebound ----

    /// Taigam, Ojutai Master: the spell `id` can't be countered.
    pub(super) fn w4c_costs2_uncounterable(&self, id: ObjId) -> bool {
        if self.obj(id).zone != Zone::Stack {
            return false;
        }
        let (d, t) = (self.def_of(id), self.types_of(id));
        // An adventure or Omen half is an instant or sorcery, whatever the card is.
        let half = !d.zones.room
            && self.items.iter().any(|i| {
                matches!(i.kind, StackKind::Spell | StackKind::SpellCopy)
                    && i.source == id
                    && i.mode == Some(OMEN_MODE)
            });
        (half || t.instant || t.sorcery || self.has_subtype(id, "Dragon"))
            && self.permanents(self.obj(id).controller).any(|x| {
                self.def_of(x)
                    .zones
                    .w4c_costs2
                    .instants_sorceries_dragons_uncounterable
                    && !self.lost_abilities(x)
            })
    }

    /// Whether the copy `it` on the stack can't be countered. Its source is the original card, which may
    /// be somebody else's or gone from the stack: the copy is looked at as its own controller's, and
    /// nothing an effect said about the original as it was cast applies to it (CR 707.10).
    fn w4c_costs2_copy_uncounterable(&mut self, it: &StackItem) -> bool {
        let o = self.obj_mut(it.source);
        let was = (o.zone, o.controller, o.cast_uncounterable);
        (o.zone, o.controller, o.cast_uncounterable) = (Zone::Stack, it.controller, false);
        let safe = self.uncounterable(it.source);
        let o = self.obj_mut(it.source);
        (o.zone, o.controller, o.cast_uncounterable) = was;
        safe
    }

    /// The spell `card` has resolved. If it gained rebound, it's exiled to be cast again (CR
    /// 702.88a), and this is true.
    pub(super) fn w4c_costs2_rebounds(&mut self, card: ObjId) -> bool {
        let key = (card, self.obj(card).zcc);
        if !self.w4c_costs2.rebound.contains(&key) || !self.obj(card).from_hand {
            return false;
        }
        self.w4c_costs2.rebound.retain(|e| *e != key);
        self.move_to(card, Zone::Exile);
        let zcc = self.obj(card).zcc;
        self.rebound.push((card, zcc));
        true
    }

    // ---- effects ----

    pub(super) fn w4c_costs2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCosts2Effect) {
        self.w4c_costs2.on = true;
        let p = item.controller;
        match e {
            W4cCosts2Effect::Firespout => {
                // No mana was spent to cast a copy (CR 707.10).
                let choices = if item.kind == StackKind::SpellCopy {
                    vec![0]
                } else {
                    self.w4c_costs2_red_green_spent(item.source)
                };
                if let [only] = choices[..] {
                    self.w4c_costs2_firespout(item.source, only);
                } else if !choices.is_empty() {
                    self.w4c_costs2.spent_choices = choices;
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: item.source,
                            player: p,
                            why: LpPbWhy::W4cCosts2RedGreenSpent,
                        },
                    );
                }
            }
            W4cCosts2Effect::ExileTargetsForNextCreatures => {
                let doomed: Vec<(ObjId, PlayerId)> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .map(|x| (x, self.obj(x).controller))
                    .collect();
                for &(x, _) in &doomed {
                    self.move_to(x, Zone::Exile);
                }
                for (_, q) in doomed {
                    let found = self.players[q]
                        .library
                        .iter()
                        .rev()
                        .copied()
                        .find(|&c| self.types_of(c).creature);
                    if let Some(c) = found {
                        self.move_to(c, Zone::Battlefield);
                    }
                    self.shuffle_library(q);
                }
            }
            W4cCosts2Effect::CounterEachSpellYouDontControl => {
                for i in (0..self.items.len()).rev() {
                    let it = self.items[i].clone();
                    let spell = it.kind == StackKind::Spell;
                    if it.controller == p || !(spell || it.kind == StackKind::SpellCopy) {
                        continue;
                    }
                    let safe = if spell {
                        self.uncounterable(it.source)
                    } else {
                        self.w4c_costs2_copy_uncounterable(&it)
                    };
                    if safe {
                        continue;
                    }
                    self.items.remove(i); // a copy just leaves the stack
                    if spell {
                        self.leave_stack(it.source, it.flashback);
                        if !self.lppa.watch.is_empty() {
                            self.lppa_countered(p); // Baral (game/lp_pa.rs)
                        }
                    }
                }
            }
            W4cCosts2Effect::ActivePlayerAddsMana { color, n } => {
                let m = ManaSource::of(&[color]);
                let q = self.active;
                self.players[q].pool.extend(std::iter::repeat_n(m, n as usize));
            }
            W4cCosts2Effect::ThatSpellGainsRebound => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Stack) {
                    let zcc = self.obj(c).zcc;
                    self.w4c_costs2.rebound.push((c, zcc));
                }
            }
            W4cCosts2Effect::XDamageDividedEvenly => {
                let hit: Vec<Target> = item
                    .targets
                    .iter()
                    .zip(legal)
                    .filter(|(_, &ok)| ok)
                    .map(|(t, _)| match *t {
                        Chosen::Player(q) => Target::Player(q),
                        Chosen::Object(x, _) => Target::Object(x),
                    })
                    .collect();
                let each = item.x as i32 / hit.len().max(1) as i32;
                if each > 0 {
                    for t in hit {
                        self.deal_damage(item.source, t, each);
                    }
                }
            }
        }
    }

    /// The ways `card`'s mana could have been red and green: bit 0 red was spent, bit 1 green.
    fn w4c_costs2_red_green_spent(&self, card: ObjId) -> Vec<u8> {
        const RED_GREEN: u8 = 0b11000;
        let Some((_, (pays, pool))) = self.spent_mana.iter().find(|e| e.0 == card) else {
            return vec![0];
        };
        let mut ways = vec![(pool & RED_GREEN) >> 3];
        for (cost, units) in pays {
            let made: Vec<u8> = (0..4u8)
                .filter(|m| crate::mana::could_spend_only(cost, units, RED_GREEN, m << 3))
                .collect();
            let mut next: Vec<u8> = ways
                .iter()
                .flat_map(|w| made.iter().map(move |m| w | m))
                .collect();
            next.sort_unstable();
            next.dedup();
            ways = next;
        }
        ways
    }

    pub(super) fn w4c_costs2_spent_choices(&self) -> Vec<Action> {
        self.w4c_costs2
            .spent_choices
            .iter()
            .map(|&m| Action::Mode(m))
            .collect()
    }

    pub(super) fn w4c_costs2_spent_chosen(&mut self, source: ObjId, a: Action) {
        self.w4c_costs2.spent_choices.clear();
        if let Action::Mode(m) = a {
            self.w4c_costs2_firespout(source, m);
        }
    }

    fn w4c_costs2_firespout(&mut self, source: ObjId, spent: u8) {
        let (red, green) = (spent & 1 != 0, spent & 2 != 0);
        let hit: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature)
            .filter(|&x| {
                if self.keywords(x).has(Keywords::FLYING) {
                    green
                } else {
                    red
                }
            })
            .collect();
        for x in hit {
            self.deal_damage(source, Target::Object(x), 3);
        }
    }
}
