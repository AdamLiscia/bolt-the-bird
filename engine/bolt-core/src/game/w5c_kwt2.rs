//! Push 5 core, lane kwt2: the keyword-shaped triggers and conditions parked post-rotation Standard
//! cards asked for. Nothing here is read by a card that doesn't opt in, so no existing card or game
//! changes; every choice is the player's, through decisions that already exist.
//!
//! - **Void** (Edge of Eternities): "if a nonland permanent left the battlefield this turn or a
//!   spell was warped this turn". The game keeps the turn either last happened in
//!   ([`W5cKwt2State::void_turn`]) only while a card that reads void is in it ([`W5cKwt2Ext::void`],
//!   set from the moment the card is added: decks, the start). Any player's permanent counts,
//!   tokens included; "nonland" is as it last existed on the battlefield. A spell is warped when
//!   it's cast for its warp cost (Tannuk's granted warp too), whether or not it resolves.
//!   - As an intervening "if" ([`Condition::W5cKwt2`] with [`W5cKwt2Cond::Void`]): checked as the
//!     trigger triggers and again as it resolves (CR 603.4).
//!   - As a branch on resolution ([`W5cKwt2Effect::IfVoid`]): "Void — [this] instead if ...", "draw
//!     another card", "sacrifice this Aura unless ...". The branch runs next, before the rest of
//!     the ability, with the same targets.
//! - **"Whenever this creature attacks while saddled"** ([`W5cKwt2Cond::SourceSaddled`] on an
//!   attack trigger): it triggers only if the source is saddled (CR 702.171b) as it attacks; it's
//!   not an intervening "if", so the trigger resolves even if the Mount has left by then.
//!   Saddled is the core's `Game::saddled` (a Saddle ability that resolved this turn) or
//!   [`W5cKwt2Effect::Saddle`] ("it becomes saddled until end of turn", no creature saddled it).
//! - **Becomes saddled / becomes an artifact creature** ([`W5cKwt2Effect::Saddle`],
//!   [`W5cKwt2Effect::ArtifactCreature`]), until end of turn, for the permanent in a slot (Kolodin's
//!   entering Mounts and Vehicles; Alacrian Armory's "that permanent becomes saddled if it's a
//!   Mount and becomes an artifact creature if it's a Vehicle"). A Vehicle that becomes an artifact
//!   creature this way isn't crewed (CR 702.122: nothing crewed it).
//! - **Triggers** ([`When::LaneW5cKwt2`] with a [`W5cKwt2When`]):
//!   - `YouActivateExhaust`: "Whenever you activate an exhaust ability" (CR 702.177), as the cost
//!     is paid, so it resolves before the exhaust ability.
//!   - `SaddlesOrCrewsInYourMain`: "Whenever this creature saddles a Mount or crews a Vehicle
//!     during your main phase" (it's tapped to pay a saddle or crew cost); slot 0 (if `triggering`)
//!     is that Mount or Vehicle. Saddling or crewing your own permanent on your turn's main phase
//!     only (the cost is paid by its controller).
//! - **Firebending N** ([`W5cKwt2Effect::Firebend`], on "whenever this creature attacks"): add N
//!   {R}; "this mana lasts until end of combat": it doesn't empty as the declare attackers,
//!   declare blockers and combat damage steps end, only as the end of combat step does (CR 500.4,
//!   506.1). N may be "the number of creatures you control" (counted as it resolves).
//! - **Search** (`SearchFor::W5cKwt2NonlandPermanentMvAtMost`): "a nonland permanent card with
//!   mana value N or less".
//!
//! Caps:
//! - An "attacks while saddled" trigger's condition is checked as the trigger is put on the stack
//!   (`put_triggers_on_stack`), right after attackers are declared, as post1's max speed triggers
//!   are; nothing can change whether a Mount is saddled in between.
//! - Firebending's mana is red mana in the pool, as Birgi's kept mana is: as a combat step ends,
//!   up to that much red stays (the player is taken to have spent the other red mana first).
//!   Kruphix's and Ozai's "unspent mana becomes ..." don't see it while it stays.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_kwt2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cKwt2Ext {
    /// The card reads void: games with it keep track of void.
    pub void: bool,
}

impl W5cKwt2Ext {
    fn any(&self) -> bool {
        self.void
    }
}

/// The lane's conditions ([`Condition::W5cKwt2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cKwt2Cond {
    /// Void: a nonland permanent left the battlefield this turn or a spell was warped this turn.
    Void,
    /// The source is saddled ("whenever this creature attacks while saddled"); on a triggered
    /// ability it's checked as it triggers only.
    SourceSaddled,
}

/// The lane's triggers ([`When::LaneW5cKwt2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cKwt2When {
    /// "Whenever you activate an exhaust ability."
    YouActivateExhaust,
    /// "Whenever this creature saddles a Mount or crews a Vehicle during your main phase": slot 0
    /// (if `triggering`) is that Mount or Vehicle.
    SaddlesOrCrewsInYourMain,
}

/// The lane's effects ([`Effect::LaneW5cKwt2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cKwt2Effect {
    /// "Void — `then` instead": if void holds as it resolves, `then` runs next; otherwise
    /// `otherwise` does (each before the rest of the ability, with the same targets).
    IfVoid {
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// The permanent in `slot` becomes saddled until end of turn (with `if_mount`: only if it's a
    /// Mount).
    Saddle { slot: u8, if_mount: bool },
    /// The permanent in `slot` becomes an artifact creature until end of turn, its printed power
    /// and toughness (with `if_vehicle`: only if it's a Vehicle).
    ArtifactCreature { slot: u8, if_vehicle: bool },
    /// Firebending: add `n` {R} (with `per_creature`: one for each creature you control) that lasts
    /// until end of combat.
    Firebend { n: u8, per_creature: bool },
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cKwt2State {
    /// A card with one of the lane's pieces is in the game (never cleared).
    pub on: bool,
    /// The last turn a nonland permanent left the battlefield or a spell was warped (0: never).
    pub void_turn: u32,
    /// Permanents that became saddled without a creature saddling them: (it, its zcc, the turn).
    pub saddled: Vec<(ObjId, u32, u32)>,
    /// Each player's firebending mana that lasts until end of combat: (how much, the turn).
    pub fire: [(u32, u32); MAX_SEATS],
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5ckwt2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5ckwt2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_kwt2.any()
                || f.triggers.iter().any(|t| {
                    matches!(t.when, When::LaneW5cKwt2(_))
                        || matches!(t.ability.condition, Some(Condition::W5cKwt2(_)))
                })
        });
    }

    /// Whether void holds now.
    pub fn w5ckwt2_void(&self) -> bool {
        self.turn > 0 && self.w5ckwt2.void_turn == self.turn
    }

    /// `id` is about to leave the battlefield (from `move_to`, still as it last existed there).
    pub(super) fn w5ckwt2_leaving(&mut self, id: ObjId) {
        if !self.types_of(id).land {
            self.w5ckwt2.void_turn = self.turn;
        }
    }

    /// The spell `item` was cast (`finish_cast`): it's warped if cast for its warp cost.
    pub(super) fn w5ckwt2_cast(&mut self, item: &StackItem) {
        let c = item.source;
        if item.alt && (self.def_of(c).warp.is_some() || self.lppb.g5.warp_casts.contains(&c)) {
            self.w5ckwt2.void_turn = self.turn;
        }
    }

    /// Whether `id` is saddled now.
    pub fn w5ckwt2_saddled(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && (self
                .saddled
                .iter()
                .any(|e| e.0 == id && e.1 == o.zcc && e.4 == self.turn)
                || self
                    .w5ckwt2
                    .saddled
                    .iter()
                    .any(|e| e.0 == id && e.1 == o.zcc && e.2 == self.turn))
    }

    /// The lane's [`W5cKwt2Cond`] for player `p` and source `source`.
    pub(super) fn w5ckwt2_condition(&self, c: W5cKwt2Cond, source: ObjId) -> bool {
        match c {
            W5cKwt2Cond::Void => self.w5ckwt2_void(),
            W5cKwt2Cond::SourceSaddled => self.w5ckwt2_saddled(source),
        }
    }

    /// Whether `item`'s condition was checked as it triggered only (not again on resolution).
    /// If "attacks while saddled" sits anywhere inside a `Condition::Both`, the whole `Both` is
    /// skipped on resolution, including its other half. No lane card pairs it with another
    /// condition today. A card that needs the other half rechecked needs a split here first.
    pub(super) fn w5ckwt2_checked_as_triggered(&self, item: &StackItem) -> bool {
        fn saddled(c: &Condition) -> bool {
            match c {
                Condition::W5cKwt2(W5cKwt2Cond::SourceSaddled) => true,
                Condition::Both(a, b) => saddled(a) || saddled(b),
                _ => false,
            }
        }
        self.ability_of(item).condition.as_ref().is_some_and(saddled)
    }

    /// A step begins (`Game::enter`, before the pools empty): the red mana each player's
    /// firebending keeps, if combat goes on.
    pub(super) fn w5ckwt2_fire_keep(
        &mut self,
        step: Step,
        birgi: &[u32; MAX_SEATS],
        g9: &[(PlayerId, ManaSource, u32)],
    ) -> [u32; MAX_SEATS] {
        let combat = matches!(
            step,
            Step::DeclareBlockers | Step::FirstStrikeDamage | Step::CombatDamage | Step::EndCombat
        );
        let red = ManaSource::of(&[crate::Color::Red]);
        let turn = self.turn;
        let mut keep = [0; MAX_SEATS];
        for (q, k) in keep.iter_mut().enumerate().take(self.n_players()) {
            let (n, t) = self.w5ckwt2.fire[q];
            if combat && t == turn && n > 0 {
                let have = self.players[q].pool.iter().filter(|&&m| m == red).count() as u32;
                // Red the longer-lasting keepers hold back (each tops up to its own count, so
                // what survives for them is the larger of the two).
                let g9_red: u32 = g9.iter().filter(|e| e.0 == q && e.1 == red).map(|e| e.2).sum();
                let others = birgi[q].max(g9_red);
                *k = n.min(have.saturating_sub(others));
            }
            self.w5ckwt2.fire[q] = if *k > 0 { (*k, t) } else { (0, 0) };
            // Set aside while the pools empty, so nothing that changes emptying mana sees it.
            for _ in 0..*k {
                if let Some(i) = self.players[q].pool.iter().position(|&m| m == red) {
                    self.players[q].pool.remove(i);
                }
            }
        }
        keep
    }

    /// Puts back the red mana firebending keeps after the pools empty.
    pub(super) fn w5ckwt2_fire_restore(&mut self, keep: [u32; MAX_SEATS]) {
        let red = ManaSource::of(&[crate::Color::Red]);
        for (q, &k) in keep.iter().enumerate().take(self.n_players()) {
            self.players[q].pool.extend(std::iter::repeat_n(red, k as usize));
        }
    }

    /// Player `p` activated an exhaust ability (as its cost is paid).
    pub(super) fn w5ckwt2_exhaust_activated(&mut self, p: PlayerId) {
        self.fire(p, When::LaneW5cKwt2(W5cKwt2When::YouActivateExhaust), None);
    }

    /// Player `p` tapped `riders` to pay `mount`'s saddle or crew cost.
    pub(super) fn w5ckwt2_saddled_or_crewed(&mut self, p: PlayerId, mount: ObjId, riders: &[ObjId]) {
        if p != self.active || !matches!(self.step, Step::Main1 | Step::Main2) {
            return;
        }
        let when = When::LaneW5cKwt2(W5cKwt2When::SaddlesOrCrewsInYourMain);
        for &r in riders {
            if !self.def_of(r).triggers.iter().any(|t| t.when == when) {
                continue;
            }
            let before = self.triggered.len();
            self.fire_source(r, when);
            self.fill_triggering(before, mount);
        }
    }

    /// The permanent in `slot` of `item`, if it's still that object on the battlefield.
    fn w5ckwt2_slot(&self, item: &StackItem, legal: &[bool], slot: u8) -> Option<ObjId> {
        match item.targets.get(slot as usize) {
            Some(&Chosen::Object(id, zcc))
                if legal.get(slot as usize).copied().unwrap_or(true)
                    && self.obj(id).zcc == zcc
                    && self.obj(id).zone == Zone::Battlefield =>
            {
                Some(id)
            }
            _ => None,
        }
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5ckwt2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cKwt2Effect) {
        match e {
            W5cKwt2Effect::IfVoid { then, otherwise } => {
                let branch = if self.w5ckwt2_void() { then } else { otherwise };
                if let Some(r) = self.resolving.as_mut() {
                    for &e in branch.iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W5cKwt2Effect::Saddle { slot, if_mount } => {
                let Some(id) = self.w5ckwt2_slot(item, legal, slot) else {
                    return;
                };
                if if_mount && !self.has_subtype(id, "Mount") {
                    return;
                }
                let (zcc, turn) = (self.obj(id).zcc, self.turn);
                self.w5ckwt2.on = true;
                self.w5ckwt2.saddled.retain(|e| e.2 == turn);
                self.w5ckwt2.saddled.push((id, zcc, turn));
            }
            W5cKwt2Effect::ArtifactCreature { slot, if_vehicle } => {
                let Some(id) = self.w5ckwt2_slot(item, legal, slot) else {
                    return;
                };
                if if_vehicle && !self.has_subtype(id, "Vehicle") {
                    return;
                }
                let d = self.def_of(id);
                let (pw, t, turn) = (d.power, d.toughness, self.turn);
                self.obj_mut(id).eot_creature = Some((turn, pw, t, "Vehicle", Keywords::NONE));
            }
            W5cKwt2Effect::Firebend { n, per_creature } => {
                let p = item.controller;
                let n = if per_creature {
                    self.creatures(p).count() as u32
                } else {
                    u32::from(n)
                };
                let red = ManaSource::of(&[crate::Color::Red]);
                self.players[p].pool.extend(std::iter::repeat_n(red, n as usize));
                let turn = self.turn;
                let (have, t) = self.w5ckwt2.fire[p];
                let before = if t == turn { have } else { 0 };
                self.w5ckwt2.on = true;
                self.w5ckwt2.fire[p] = (before + n, turn);
            }
        }
    }
}
