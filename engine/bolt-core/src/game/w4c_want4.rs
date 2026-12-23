//! Core lane W4 want4: pieces for cards asked for one by one.
//!
//! - Elven Passage: "untap that land", the one its search put onto the battlefield
//!   ([`W4cWant4State`]'s `found`).
//! - Arid Archway: whether the land returned was another Desert.
//! - Tablet of Discovery: a milled card that may be played this turn, from wherever it was milled to.
//! - Thranduil's Company: a land drop while you control another Elf.
//! - The Grey Havens: a color among the legendary creature cards in your graveyard.
//! - Jhoira's Familiar: a discount for historic spells.
//! - Diamond Pick-Axe: an attack trigger the equipped creature has, so its controller's.
//! - Tarrian's Soulcleaver: another artifact or creature, anybody's, was put into a graveyard.
//! - Insidious Roots: one or more creature cards left your graveyard, once for all that left together.
//! - Innkeeper's Talent (parked: no script, so nothing here is used for it): ward for your permanents with
//!   counters, and doubled counters. Level 3 waits for core-w4-bugs93's helper for every kind of counter.
//!
//! The hooks that write state or look through the battlefield sit behind [`W4cWant4State::on`], which only
//! this lane's card definitions set.
use super::*;

/// What a card of this lane has (`ManaExt::w4c_want4`: bolt-cards builds `CardDef` field by field).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W4cWant4Ext {
    /// "As long as you control another [subtype], you may play an additional land on each of your turns."
    pub land_drop_with_another: Option<&'static str>,
    /// "{T}: Add one mana of any color among legendary creature cards in your graveyard.", beside the
    /// card's own [`CardDef::mana`].
    pub graveyard_legend_colors: bool,
    /// "Historic spells you cast cost {N} less to cast."
    pub historic_spell_discount: u8,
    /// From this Class level on, "permanents you control with counters on them have ward" of this cost.
    pub countered_ward: Option<(u8, ManaCost)>,
    /// From this Class level on, counters you'd put on a permanent or player are doubled.
    pub doubles_your_counters_at: Option<u8>,
}

/// This lane's effects ([`Effect::LaneW4cWant4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant4Effect {
    /// Before a search or a return whose land is asked about afterwards: forget an earlier one.
    Watch,
    /// Untap the land the search since `Watch` put onto the battlefield.
    UntapFound,
    /// Surveil 1 if the land returned since `Watch` was another Desert.
    SurveilIfDesertReturned,
    /// Mill a card; you may play it this turn.
    MillPlayable,
    /// Put a +1/+1 counter on each permanent you control with this subtype.
    CounterOnEachYour(&'static str),
}

/// This lane's trigger events ([`When::LaneW4cWant4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant4When {
    /// "Equipped creature has 'Whenever this creature attacks, ...'"
    EquippedCreatureAttacks,
    /// "Whenever another artifact or creature is put into a graveyard from the battlefield"
    AnotherArtifactOrCreatureToGraveyard,
    /// "Whenever one or more creature cards leave your graveyard"
    CreatureCardsLeaveYourGraveyard,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant4State {
    /// Some object has been a card of this lane's; with it false every hook is inert.
    pub on: bool,
    /// The card a search put onto the battlefield last (with its zone-change count).
    found: Option<(ObjId, u32)>,
    /// The land returned was a Desert other than the source.
    desert: bool,
    /// Players whose graveyard a creature card left since triggers were last put on the stack.
    creature_left: [bool; MAX_SEATS],
}

impl Game {
    pub(super) fn w4c_want4_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cWant4(_)));
        self.w4c_want4.on |= d.mana_ext.w4c_want4 != W4cWant4Ext::default()
            || d.activated.iter().any(|a| mine(&a.ability))
            || d.triggers
                .iter()
                .any(|t| mine(&t.ability) || matches!(t.when, When::LaneW4cWant4(_)));
    }

    pub(super) fn w4c_want4_effect(&mut self, item: &StackItem, e: W4cWant4Effect) {
        let p = item.controller;
        match e {
            W4cWant4Effect::Watch => {
                self.w4c_want4.found = None;
                self.w4c_want4.desert = false;
            }
            W4cWant4Effect::UntapFound => {
                if let Some((c, zcc)) = self.w4c_want4.found.take() {
                    if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc {
                        self.untap_by_effect(c);
                    }
                }
            }
            W4cWant4Effect::SurveilIfDesertReturned => {
                if std::mem::take(&mut self.w4c_want4.desert) {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::Surveil { n: 1 });
                    }
                }
            }
            W4cWant4Effect::MillPlayable => {
                let turn = self.turn;
                for c in self.mill(p, 1) {
                    let o = self.obj_mut(c);
                    // A replacement may have put it into exile: it's still the milled card.
                    if matches!(o.zone, Zone::Graveyard | Zone::Exile) {
                        o.playable = Some((p, turn));
                    }
                }
            }
            W4cWant4Effect::CounterOnEachYour(sub) => {
                for c in self.permanents(p).collect::<Vec<_>>() {
                    if self.has_subtype(c, sub) {
                        self.add_counters(c, 1);
                    }
                }
            }
        }
    }

    // ---- what happened ----

    /// A search put `c` onto the battlefield.
    pub(super) fn w4c_want4_found(&mut self, c: ObjId) {
        if self.w4c_want4.on && self.obj(c).zone == Zone::Battlefield {
            self.w4c_want4.found = Some((c, self.obj(c).zcc));
        }
    }

    /// `c` is about to be returned to its owner's hand by "return a land you control".
    pub(super) fn w4c_want4_returning(&mut self, c: ObjId) {
        if self.w4c_want4.on {
            let source = self.resolving.as_ref().map(|r| r.item.source);
            self.w4c_want4.desert = source != Some(c) && self.has_subtype(c, "Desert");
        }
    }

    /// The equipped creature `c` attacks: `gear`'s trigger, controlled by `c`'s controller (the
    /// ability is the creature's).
    pub(super) fn w4c_want4_equipped_attacks(&mut self, gear: ObjId, c: ObjId) {
        if !self.w4c_want4.on || self.lost_abilities(gear) {
            return;
        }
        let when = When::LaneW4cWant4(W4cWant4When::EquippedCreatureAttacks);
        let p = self.obj(c).controller;
        for n in 0..self.def_of(gear).triggers.len() {
            if self.def_of(gear).triggers[n].when == when {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(gear, p)
                });
            }
        }
    }

    /// The artifact or creature `id` was put into a graveyard from the battlefield.
    pub(super) fn w4c_want4_to_graveyard(&mut self, id: ObjId) {
        if self.w4c_want4.on {
            let when = When::LaneW4cWant4(W4cWant4When::AnotherArtifactOrCreatureToGraveyard);
            for q in self.seats() {
                self.fire(q, when, Some(id));
            }
        }
    }

    /// The card `id` left `owner`'s graveyard.
    pub(super) fn w4c_want4_left_graveyard(&mut self, owner: PlayerId, id: ObjId) {
        if self.w4c_want4.on && self.def_of(id).types.creature {
            self.w4c_want4.creature_left[owner] = true;
        }
    }

    /// Triggers go on the stack: Insidious Roots, once for the cards that left since the last time.
    pub(super) fn w4c_want4_flush(&mut self) {
        if self.w4c_want4.on {
            let when = When::LaneW4cWant4(W4cWant4When::CreatureCardsLeaveYourGraveyard);
            for p in self.seats() {
                if std::mem::take(&mut self.w4c_want4.creature_left[p]) {
                    self.fire(p, when, None);
                }
            }
        }
    }

    // ---- what is ----

    /// Whether `p` may play the land `c` from their graveyard because it was milled so (no other
    /// permission is used up for it).
    pub(super) fn w4c_want4_playable(&self, p: PlayerId, c: ObjId) -> bool {
        let playable = self.obj(c).playable;
        self.w4c_want4.on && playable.is_some_and(|(q, until)| q == p && self.turn <= until)
    }

    /// The additional lands `p` may play each turn for having another permanent of a subtype.
    pub(super) fn w4c_want4_land_drops(&self, p: PlayerId) -> u8 {
        if !self.w4c_want4.on {
            return 0;
        }
        let gives = |x: ObjId| {
            let sub = self.def_of(x).mana_ext.w4c_want4.land_drop_with_another;
            sub.is_some_and(|sub| {
                !self.lost_abilities(x) && self.permanents(p).any(|y| y != x && self.has_subtype(y, sub))
            })
        };
        self.permanents(p).filter(|&x| gives(x)).count() as u8
    }

    /// `m` with the colors among the legendary creature cards in `p`'s graveyard.
    pub(super) fn w4c_want4_legend_colors(&self, p: PlayerId, mut m: ManaSource) -> ManaSource {
        for &c in &self.players[p].graveyard {
            let t = self.types_of(c);
            if t.legendary && t.creature {
                for (has, k) in m.colors.iter_mut().zip(self.colors_of(c)) {
                    *has |= k;
                }
            }
        }
        m
    }

    /// How much less the historic spell `c` costs for `x`. `half`: cast as its adventure or Omen half,
    /// which is an instant or sorcery and not historic.
    pub(super) fn w4c_want4_discount_from(&self, x: ObjId, c: ObjId, half: bool) -> usize {
        match self.def_of(x).mana_ext.w4c_want4.historic_spell_discount {
            0 => 0,
            n if !half && self.lppc_historic(c) => n as usize,
            _ => 0,
        }
    }

    /// The ward costs `id` has for having counters on it.
    pub(super) fn w4c_want4_ward(&self, id: ObjId) -> Vec<ManaCost> {
        if !self.w4c_want4.on || self.w3ch_counters(id).is_empty() {
            return Vec::new();
        }
        self.permanents(self.obj(id).controller)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| {
                let (level, cost) = self.def_of(x).mana_ext.w4c_want4.countered_ward?;
                (self.class_level(x) >= level).then_some(cost)
            })
            .collect()
    }

    /// Whether `x` doubles the counters its controller puts on permanents and players.
    pub(super) fn w4c_want4_doubles_counters(&self, x: ObjId) -> bool {
        let at = self.def_of(x).mana_ext.w4c_want4.doubles_your_counters_at;
        at.is_some_and(|level| self.class_level(x) >= level && !self.lost_abilities(x))
    }
}
