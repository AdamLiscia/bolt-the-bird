//! Push 4 core, lane bugs14: rules fixes.
//!
//! - Explore (CR 701.44): the effect moves the revealed card itself, without milling it, and a
//!   creature that has left still explores.
//! - Only `Game::mill` mills: "whenever ... milled" doesn't see a surveil (CR 701.25a).
//! - A Saga's chapters don't trigger from it entering, so Yarok and the like don't double them.
//! - A card cast without paying its mana cost has X = 0 and no alternative cost.
//! - Tree of Perdition exchanges nothing if that would give life to a player who can't gain it, or
//!   once it's a new object.
//! - "Your second main phase" is the second one of the turn, not every postcombat one.

use super::*;

/// Lane bugs14's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs14State {
    /// The nonland card revealed by exploring, while its player is asked about it.
    pub(super) exploring: Option<ObjId>,
    /// `Game::mill` is moving cards: only those are milled (CR 701.17a), not the ones that surveil,
    /// explore or a "put the rest into your graveyard" move out of a library.
    pub(super) milling: bool,
    /// A turn, and how many main phases have begun in it.
    pub(super) mains: (u32, u32),
}

impl Game {
    // ---- Sagas ----

    /// Whether `item` is a Saga's chapter ability: a lore counter triggers it (CR 715.2b, 714.2b in
    /// older editions), not the Saga entering with that counter.
    pub(super) fn w4c_bugs14_chapter(&self, item: &StackItem) -> bool {
        let StackKind::Trigger(k) = item.kind else {
            return false;
        };
        let when = self.def_of(item.source).triggers.get(k).map(|t| t.when);
        matches!(when, Some(When::Chapter(_)))
    }

    // ---- Cast without paying its mana cost ----

    /// Whether `mode.x` counts an additional cost (multikicker, squad, "pay X life") and isn't the
    /// {X} of a mana cost: those stay possible for a spell cast free (CR 118.9d).
    pub(super) fn w4c_bugs14_x_is_a_count(def: &CardDef, mode: CastMode) -> bool {
        def.cost.x == 0 && mode.mode != Some(OMEN_MODE)
    }

    /// Whether `mode` casts `c` prototyped: a choice, not an alternative cost (CR 719.3a), so it can
    /// be cast free that way.
    pub(super) fn w4c_bugs14_prototype(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let def = self.def_of(c);
        mode.alt
            && mode.extra.is_none()
            && def.mana_ext.prototype.is_some()
            && def.alt_cost.is_none()
            && !self.lpns.miracle_casts.contains(&c)
            && !(self.lppb.g5.alt_seen && self.g5_alt_cost_for(p, c).is_some())
    }

    /// The ways to cast `c` without paying its mana cost: X is 0 (CR 107.3b), and no other
    /// alternative cost (CR 118.9a).
    pub(super) fn w4c_bugs14_free_modes(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        let def = self.def_of(c);
        // The cards whose `mode.extra` pays an alternative cost (`Game::spell_cost`'s `pitched`).
        let pitch = def.pitch_not_your_turn.is_some()
            || def.mana_ext.pitch_with_life.is_some()
            || def.gr_pc.pitch_blue > 0
            || def.mana_ext.alt_sacrifice_nontoken_color.is_some();
        v.retain(|&(_, m)| {
            let alternative = m.alt && !self.w4c_bugs14_prototype(p, c, m);
            let pitched = pitch && m.extra.is_some();
            let overloaded = m.kicked && def.zones.w4b14_overload;
            if alternative || pitched || overloaded {
                return false;
            }
            m.x == 0 || Game::w4c_bugs14_x_is_a_count(def, m)
        });
        if v.is_empty() && self.lppb_mayhem_ok(p, c) {
            // `cast_modes_base` offers only the mayhem cost for a card discarded this turn.
            v.push((Action::Cast(c), CastMode::default()));
        }
    }

    // ---- Tree of Perdition ----

    /// Whether an effect says that `p` can't gain life, as `Game::gain_life` checks it (Havoc
    /// Festival, Archfiend of Despair).
    pub(super) fn w4c_bugs14_cant_gain_life(&self, p: PlayerId) -> bool {
        self.lppb_players_cant_gain_life()
            || self
                .opponents_permanents(p)
                .any(|x| self.def_of(x).opponents_cant_gain_life && !self.lost_abilities(x))
    }

    // ---- The second main phase ----

    /// A main phase of active player `a` begins: "your second main phase" is the second to begin
    /// this turn (CR 505.1b). A `Main2` is never the first one (CR 505.1a), also in a game set up
    /// in the middle of a turn.
    pub(super) fn w4c_bugs14_main_begins(&mut self, a: PlayerId) {
        let (turn, n) = self.w4b14.mains;
        let before = if turn == self.turn { n } else { 0 };
        let n = before.max(u32::from(self.step == Step::Main2)) + 1;
        self.w4b14.mains = (self.turn, n);
        if n == 2 {
            self.fire(a, When::W4cBugs14SecondMainYourTurn, None);
        }
    }

    // ---- Explore ----

    /// Whether slot `slot` of `item` isn't a target but "it", the object the trigger is about.
    fn w4c_bugs14_not_a_target(&self, item: &StackItem, slot: u8) -> bool {
        let targets = &self.ability_of(item).targets;
        targets.get(slot as usize).is_some_and(|f| f.triggering)
    }

    /// "It explores", about an object that has changed zones: it still explores, as it last existed
    /// (CR 701.44c), so the ability isn't one whose targets are all illegal (CR 608.2b).
    pub(super) fn w4c_bugs14_explores_anyway(&self, item: &StackItem) -> bool {
        let effects = &self.ability_of(item).effects;
        effects
            .iter()
            .any(|e| matches!(*e, Effect::Explore(slot) if self.w4c_bugs14_not_a_target(item, slot)))
    }

    /// `Effect::Explore` (CR 701.44a).
    pub(super) fn w4c_bugs14_explore(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let Some(&Chosen::Object(x, zcc)) = item.targets.get(slot as usize) else {
            return;
        };
        if !legal.get(slot as usize).is_some_and(|&b| b) && !self.w4c_bugs14_not_a_target(item, slot) {
            return; // an illegal target (CR 608.2b)
        }
        let o = self.obj(x);
        let here = o.zone == Zone::Battlefield && o.zcc == zcc;
        let p = match o.w4b14_last {
            _ if here => o.controller,
            Some((q, z)) if z == zcc => q,
            _ => item.controller,
        };
        let top = self.players[p].library.last().copied();
        if let Some(c) = top.filter(|&c| self.def_of(c).types.land) {
            self.move_to(c, Zone::Hand);
            return;
        }
        if here {
            self.add_counters(x, 1);
        }
        if let Some(c) = top.filter(|_| !self.has_left(p)) {
            self.w4b14.exploring = Some(c);
            self.ask(p, Decision::May); // Yes: into the graveyard; No: it stays on top
        }
    }

    /// The answer about the card revealed by exploring.
    pub(super) fn w4c_bugs14_explored(&mut self, card: ObjId, graveyard: bool) {
        self.w4b14.exploring = None;
        if graveyard && self.obj(card).zone == Zone::Library {
            self.move_to(card, Zone::Graveyard); // "put", not "mill" (CR 701.17a)
        }
    }
}
