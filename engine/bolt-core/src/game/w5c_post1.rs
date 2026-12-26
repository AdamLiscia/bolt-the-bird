//! Push 5 core, lane post1: the pieces the biggest clusters of parked post-rotation Standard cards
//! need. Nothing here is read by a card that doesn't opt in, so no existing card or game changes;
//! every choice is the player's, through decisions that already exist.
//!
//! - **Speed** (Aetherdrift; CR 702.179 and the cards' rulings):
//!   - [`W5cPost1Ext::start_engines`], "Start your engines!": as a state-based action, a player
//!     with no speed who controls a permanent with it gets speed 1 (gaining control of one counts;
//!     losing it doesn't take speed away). No speed reads as 0.
//!   - Each player with speed has the inherent triggered ability "Whenever one or more opponents
//!     lose life during your turn, if your speed is less than 4, increase your speed by 1. This
//!     ability triggers only once each turn." It uses the stack ([`StackKind::W5cPost1Speed`]; its
//!     source is the permanent that gave the player speed, as the monarch's draw names the card
//!     that made them the monarch) and isn't associated with any object.
//!   - [`W5cPost1Count::Speed`] (`W3cACount::W5cPost1`): "your speed" (X in draw, life, damage,
//!     searches, pumps, scales, cost reductions ...).
//!   - "Max speed — [ability]" means "As long as you have max speed (speed 4), this object has
//!     [ability]", in whatever zone the ability works:
//!     - a static: `StaticCondition::W5cSmallCountAtLeast(&SPEED, 4)`;
//!     - an activated ability (from the battlefield or the graveyard):
//!       `Activated::lpa_only_if = Condition::W5cPost1(W5cPost1Cond::MaxSpeed)`;
//!     - a triggered ability: `Ability::condition = Condition::W5cPost1(W5cPost1Cond::MaxSpeed)`,
//!       checked as it triggers only (it's not an intervening "if": losing max speed before it
//!       resolves doesn't stop it);
//!     - mana: [`W5cPost1Ext::mana_two_at_max_speed`] ("{T}: Add {C}{C}" beside its "{T}: Add
//!       {C}", as Sarevok's Tome's initiative mana is done) and [`W5cPost1Ext::mana_only_at_max_speed`]
//!       (its only mana ability is a max speed one);
//!     - [`W5cPost1Ext::damage_plus_one_at_max_speed`]: "If a source you control would deal damage
//!       to an opponent or a permanent an opponent controls, it deals that much damage plus 1
//!       instead." (after the doublers, as Torbran's plus 2 is);
//!     - [`W5cPost1Ext::draws_two_at_max_speed`]: "If you would draw a card, draw two cards
//!       instead." Each such effect (and Alhammarret's Archive's, when it applies) doubles the
//!       draw once: two of them draw four;
//!     - [`W5cPost1Ext::graveyard_cast_at_max_speed`]: "You may cast this card from your
//!       graveyard." (its owner, with its normal costs and timing).
//!   - [`W5cPost1Effect::DamageEachPlayerWithoutMaxSpeed`] and
//!     [`W5cPost1Effect::ReduceSpeedIfGreatest`] (Spikeshell Harrier: the target's controller, as
//!     the bounce resolves, by last-known information; never below 1).
//! - **Can't attack or block unless** ([`W5cPost1Ext::fights_only_if`], and
//!   [`W5cPost1Ext::attacks_only_if`] for "can't attack unless"): any `Condition`, read for the
//!   creature (its controller, the creature as the source): "unless you have max speed", "unless
//!   there are three or more Lesson cards in your graveyard", "unless its power is 6 or greater",
//!   "unless you control two or more other Wolves".
//! - **Attacks as though it didn't have defender** while a condition holds
//!   ([`W5cPost1Ext::attacks_despite_defender_if`]).
//! - **A static's base power and toughness only while its condition holds**
//!   ([`W5cPost1Ext::base_pt_while_condition`]: "As long as there are eight or more cards in your
//!   graveyard, Doc Ock has base power and toughness 8/8."). The engine's base-P/T static ignores
//!   the condition; this flag makes it read `StaticCondition::W5cSmallCountAtLeast` for the cards
//!   that set it, so every existing card stays as it was.
//! - **Cost reductions from any count or lane small condition** (`W3cDCount::W5cPost1`,
//!   `W3cDCond::W5cPost1`): "This spell costs {1} less to cast for each artifact and/or creature
//!   card in your graveyard", "{2} less if your opponents control three or more creatures",
//!   "Noncreature spells you cast cost {X} less to cast, where X is your speed".
//!
//! Caps:
//! - The speed trigger's source is a permanent that gave the player speed (any one), shown on the
//!   stack like the monarch's draw; it resolves even after that permanent has left.
//! - A max speed triggered ability's condition is checked as the trigger is put on the stack
//!   (`put_triggers_on_stack`), not at the moment of the event: gaining or losing max speed
//!   between the event and the next time triggers go on the stack counts.
//! - Far Fortune's plus 1 runs in a fixed order with the other damage replacements (after the
//!   doublers, Rankle's and Torbran's plus 2, before Gisela's and Ojer Axonil's), as Torbran's
//!   does, not in the order the affected player would choose (CR 616.1). Damage that's prevented
//!   entirely (the engine's prevention checks run first) gets no plus 1; a prevention shield
//!   applied later prevents the increased amount.
//! - The draws a max speed "draw two cards instead" makes are drawn at once (`t9.no_defer`): dredge,
//!   Out of the Tombs and Notion Thieves are offered for the draw being replaced, not for each of
//!   the replacement draws.

use super::*;

/// The highest speed (CR 702.179: "Max speed is 4.").
pub const MAX_SPEED: u8 = 4;

/// The lane's text on a card (`LpPbExt::w5c_post1`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cPost1Ext {
    /// "Start your engines!"
    pub start_engines: bool,
    /// "Max speed — {T}: Add {C}{C}." beside its "{T}: Add {C}.": two mana at max speed.
    pub mana_two_at_max_speed: bool,
    /// Its mana ability is a max speed one ("Max speed — {T}: Add {R}{R}."): no mana otherwise.
    pub mana_only_at_max_speed: bool,
    /// "Max speed — If a source you control would deal damage to an opponent or a permanent an
    /// opponent controls, it deals that much damage plus 1 instead."
    pub damage_plus_one_at_max_speed: bool,
    /// "Max speed — If you would draw a card, draw two cards instead."
    pub draws_two_at_max_speed: bool,
    /// "Max speed — You may cast this card from your graveyard."
    pub graveyard_cast_at_max_speed: bool,
    /// "This creature can't attack or block unless [condition]."
    pub fights_only_if: Option<Condition>,
    /// "This creature can't attack unless [condition]."
    pub attacks_only_if: Option<Condition>,
    /// "As long as [condition], this creature can attack as though it didn't have defender."
    pub attacks_despite_defender_if: Option<Condition>,
    /// Its `Scope::This` base power and toughness static applies only while its condition holds.
    pub base_pt_while_condition: bool,
}

impl W5cPost1Ext {
    fn any(&self) -> bool {
        self.start_engines
            || self.mana_two_at_max_speed
            || self.mana_only_at_max_speed
            || self.damage_plus_one_at_max_speed
            || self.draws_two_at_max_speed
            || self.graveyard_cast_at_max_speed
            || self.fights_only_if.is_some()
            || self.attacks_only_if.is_some()
            || self.attacks_despite_defender_if.is_some()
            || self.base_pt_while_condition
    }
}

/// The lane's counts (`W3cACount::W5cPost1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cPost1Count {
    /// "Your speed" (0 with no speed).
    Speed,
}

/// The lane's conditions ([`Condition::W5cPost1`]), about the ability's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cPost1Cond {
    /// "Max speed": your speed is 4. On a triggered ability it's checked as it triggers only.
    MaxSpeed,
}

/// The lane's effects ([`Effect::LaneW5cPost1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cPost1Effect {
    /// The speed trigger's effect: if the controller's speed is less than 4, it increases by 1.
    IncreaseSpeed,
    /// "It deals N damage to each player who doesn't have max speed." (the source deals it).
    DamageEachPlayerWithoutMaxSpeed(i32),
    /// "If that opponent's speed is greater than each other player's speed, reduce that
    /// opponent's speed by 1. This effect can't reduce their speed below 1.", that opponent the
    /// controller of the object in this target slot (last known, if it has left).
    ReduceSpeedIfGreatest(u8),
    /// Notes the controller of the object in this target slot, before an effect moves it (put first,
    /// for [`W5cPost1Effect::ReduceSpeedIfGreatest`]'s "that opponent").
    NoteSlotController(u8),
    /// "Search your library for up to X basic land cards, where X is your speed. Put those cards
    /// onto the battlefield tapped, then shuffle."
    BasicsTappedPerSpeed,
    /// "Creatures and Vehicles you control gain [keywords] until end of turn." (the ones you control
    /// as it resolves, CR 611.2c; a Vehicle that isn't a creature yet keeps it if crewed later).
    CreaturesAndVehiclesGainUntilEot(Keywords),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cPost1State {
    /// A card with `W5cPost1Ext` text is in the game.
    pub on: bool,
    /// Each player's speed (0: none).
    pub speed: Seats<u8>,
    /// The turn each player's speed trigger last triggered (0: never).
    pub triggered_turn: Seats<u32>,
    /// The permanent that gave each player speed (the speed trigger's source).
    pub source: Seats<Option<ObjId>>,
    /// Slot controllers noted as the bounce resolves (Spikeshell Harrier): (object, controller).
    pub noted: Vec<(ObjId, PlayerId)>,
}

impl Game {
    pub(super) fn w5cp1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cp1.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_post1.any());
    }

    /// `p`'s speed (0 with none).
    pub fn speed(&self, p: PlayerId) -> u8 {
        self.w5cp1.speed[p]
    }

    /// Whether `p` has max speed.
    pub(super) fn w5cp1_max_speed(&self, p: PlayerId) -> bool {
        self.w5cp1.speed[p] >= MAX_SPEED
    }

    /// `W3cACount::W5cPost1` for player `you`.
    pub(super) fn w5cp1_count(&self, c: W5cPost1Count, you: PlayerId) -> i32 {
        match c {
            W5cPost1Count::Speed => i32::from(self.w5cp1.speed[you]),
        }
    }

    /// [`Condition::W5cPost1`] for `p`.
    pub(super) fn w5cp1_condition(&self, c: W5cPost1Cond, p: PlayerId) -> bool {
        match c {
            W5cPost1Cond::MaxSpeed => self.w5cp1_max_speed(p),
        }
    }

    /// Whether a resolving trigger's condition is one checked only as it triggered: max speed, alone
    /// or with a condition that can't change (`Condition::Both`, "a nontoken creature": a token
    /// stays a token).
    pub(super) fn w5cp1_checked_as_triggered(&self, item: &StackItem) -> bool {
        fn max(c: &Condition) -> bool {
            match c {
                Condition::W5cPost1(W5cPost1Cond::MaxSpeed) => true,
                Condition::Both(a, b) => max(a) || max(b),
                _ => false,
            }
        }
        self.ability_of(item).condition.as_ref().is_some_and(max)
    }

    /// Whether `c` holds for `id` (its controller; `id` the source), outside any ability.
    fn w5cp1_holds(&self, c: &Condition, id: ObjId) -> bool {
        let a = Ability {
            condition: Some(c.clone()),
            ..Ability::new(Vec::new(), Vec::new())
        };
        self.condition_holds(&a, self.obj(id).controller, id)
    }

    /// State-based action: "Start your engines!" gives speed 1 to a player with none who controls a
    /// permanent with it.
    pub(super) fn w5cp1_state(&mut self) {
        for i in 0..self.battlefield.len() {
            let x = self.battlefield[i];
            if !self.def_of(x).lp_pb.w5c_post1.start_engines || self.lost_abilities(x) {
                continue;
            }
            let p = self.obj(x).controller;
            if self.w5cp1.speed[p] == 0 && !self.players[p].lost {
                self.w5cp1.speed[p] = 1;
                self.w5cp1.source[p] = Some(x);
            }
        }
    }

    /// `p` lost life: the active player's speed trigger, if `p` is their opponent.
    pub(super) fn w5cp1_life_lost(&mut self, p: PlayerId) {
        let a = self.active;
        if p == a
            || !self.opponents(a).any(|q| q == p)
            || self.w5cp1.speed[a] == 0
            || self.w5cp1.speed[a] >= MAX_SPEED
            || self.w5cp1.triggered_turn[a] == self.turn
        {
            return;
        }
        let Some(source) = self.w5cp1.source[a] else {
            return;
        };
        self.w5cp1.triggered_turn[a] = self.turn;
        self.triggered.push(StackItem {
            kind: StackKind::W5cPost1Speed,
            ..Game::casting(source, a)
        });
    }

    pub(super) fn w5cp1_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cPost1Effect) {
        let p = item.controller;
        match e {
            W5cPost1Effect::IncreaseSpeed => {
                if self.w5cp1.speed[p] > 0 && self.w5cp1.speed[p] < MAX_SPEED {
                    self.w5cp1.speed[p] += 1;
                }
            }
            W5cPost1Effect::DamageEachPlayerWithoutMaxSpeed(n) => {
                let src = item.source;
                for q in self.seats().collect::<Vec<_>>() {
                    if !self.players[q].lost && !self.w5cp1_max_speed(q) {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W5cPost1Effect::BasicsTappedPerSpeed => {
                let n = self.w5cp1.speed[p];
                if n > 0 {
                    let search = Effect::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: true },
                        n,
                        kicked_n: None,
                    };
                    self.run_effect(item, legal, search);
                }
            }
            W5cPost1Effect::CreaturesAndVehiclesGainUntilEot(keywords) => {
                let ids: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.types_of(x).creature || self.has_subtype(x, "Vehicle"))
                    .collect();
                for id in ids {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords,
                        dies: None,
                    });
                }
            }
            W5cPost1Effect::NoteSlotController(slot) => {
                self.w5cp1.noted.clear();
                if let Some(Chosen::Object(x, _)) = item.targets.get(slot as usize).copied() {
                    let c = self.obj(x).controller;
                    self.w5cp1.noted.push((x, c));
                }
            }
            W5cPost1Effect::ReduceSpeedIfGreatest(slot) => {
                let noted = std::mem::take(&mut self.w5cp1.noted);
                let Some(Chosen::Object(x, _)) = item.targets.get(slot as usize).copied() else {
                    return;
                };
                if !legal.get(slot as usize).copied().unwrap_or(false) {
                    return;
                }
                let q = noted
                    .iter()
                    .rev()
                    .find(|e| e.0 == x)
                    .map_or(self.obj(x).controller, |e| e.1);
                let s = self.w5cp1.speed[q];
                let greatest = self
                    .seats()
                    .filter(|&o| o != q && !self.players[o].lost)
                    .all(|o| self.w5cp1.speed[o] < s);
                if greatest && s > 1 {
                    self.w5cp1.speed[q] = s - 1;
                }
            }
        }
    }

    // ---- max speed text on permanents ----

    /// Whether `id` has the ext text `f` and its controller has max speed.
    fn w5cp1_at_max(&self, id: ObjId, f: impl Fn(&W5cPost1Ext) -> bool) -> bool {
        f(&self.def_of(id).lp_pb.w5c_post1)
            && !self.lost_abilities(id)
            && self.w5cp1_max_speed(self.obj(id).controller)
    }

    /// How much mana `id` makes (`n` without this lane): {C}{C} at max speed (Muraganda Raceway).
    pub(super) fn w5cp1_mana(&self, id: ObjId, n: usize) -> usize {
        if self.w5cp1_at_max(id, |e| e.mana_two_at_max_speed) {
            n.max(2)
        } else {
            n
        }
    }

    /// Whether `id`'s mana ability is a max speed one its controller can't use now.
    pub(super) fn w5cp1_mana_blocked(&self, id: ObjId) -> bool {
        self.def_of(id).lp_pb.w5c_post1.mana_only_at_max_speed
            && !self.w5cp1_max_speed(self.obj(id).controller)
    }

    /// Far Fortune: `amount` plus 1 for each such permanent `source`'s controller controls, for
    /// damage to that player's opponent or a permanent an opponent controls.
    pub(super) fn w5cp1_damage_plus(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        let c = self.obj(source).controller;
        let victim = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if victim == c || !self.w5cp1_max_speed(c) {
            return amount;
        }
        let n = self
            .permanents(c)
            .filter(|&x| self.w5cp1_at_max(x, |e| e.damage_plus_one_at_max_speed))
            .count() as i32;
        amount + n
    }

    /// How many "draw two cards instead" effects of this lane apply to `p`'s draw.
    pub(super) fn w5cp1_draw_doublers(&self, p: PlayerId) -> u32 {
        if !self.w5cp1_max_speed(p) {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| self.w5cp1_at_max(x, |e| e.draws_two_at_max_speed))
            .count() as u32
    }

    /// Whether `p` may cast `c` from their graveyard by this lane's text.
    pub(super) fn w5cp1_graveyard_cast(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        o.zone == Zone::Graveyard
            && o.owner == p
            && self.def_of(c).lp_pb.w5c_post1.graveyard_cast_at_max_speed
            && self.w5cp1_max_speed(p)
    }

    // ---- attacking and blocking ----

    /// Whether creature `id` may attack by this lane's text ("can't attack (or block) unless").
    pub(super) fn w5cp1_can_attack(&self, id: ObjId) -> bool {
        let e = &self.def_of(id).lp_pb.w5c_post1;
        if self.lost_abilities(id) {
            return true;
        }
        e.fights_only_if.as_ref().is_none_or(|c| self.w5cp1_holds(c, id))
            && e.attacks_only_if.as_ref().is_none_or(|c| self.w5cp1_holds(c, id))
    }

    /// Whether creature `id` may block by this lane's text ("can't attack or block unless").
    pub(super) fn w5cp1_can_block(&self, id: ObjId) -> bool {
        let e = &self.def_of(id).lp_pb.w5c_post1;
        self.lost_abilities(id) || e.fights_only_if.as_ref().is_none_or(|c| self.w5cp1_holds(c, id))
    }

    /// Whether creature `id` can attack as though it didn't have defender now.
    pub(super) fn w5cp1_defender_ignored(&self, id: ObjId) -> bool {
        let e = &self.def_of(id).lp_pb.w5c_post1;
        !self.lost_abilities(id)
            && e.attacks_despite_defender_if
                .as_ref()
                .is_some_and(|c| self.w5cp1_holds(c, id))
    }

    /// Whether `id`'s base power and toughness static `s` applies now: its condition, if the card
    /// asks for that (only lane small's count condition is read; anything else applies as before).
    pub(super) fn w5cp1_base_pt_ok(&self, id: ObjId, s: &Static) -> bool {
        if !self.def_of(id).lp_pb.w5c_post1.base_pt_while_condition {
            return true;
        }
        match s.condition {
            Some(StaticCondition::W5cSmallCountAtLeast(c, n)) => self.w3ca_scale(c, id, id) >= n,
            _ => true,
        }
    }

    /// The speed trigger's ability.
    pub(super) fn w5cp1_speed_ability() -> &'static Ability {
        static A: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
        A.get_or_init(|| {
            Ability::new(
                Vec::new(),
                vec![Effect::LaneW5cPost1(W5cPost1Effect::IncreaseSpeed)],
            )
        })
    }
}
