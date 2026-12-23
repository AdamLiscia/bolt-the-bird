//! Push 3 core, lane N: "Start your engines!", players' speed and "Max speed —" abilities.
//!
//! - **Speed** ([`Game::speed`]) belongs to a player: 0 is "no speed", otherwise 1 to 4. A player with
//!   no speed who controls a permanent with "Start your engines!" gets speed 1 as a state-based
//!   action ([`Game::w3cn_start_engines`]). Nothing takes it away when that permanent leaves.
//! - **The increase** is the inherent triggered ability of a player with speed: "Whenever one or more
//!   opponents lose life during your turn, if your speed is less than 4, your speed increases by 1.
//!   This ability triggers only once each turn." `Game::lose_life`, which all damage to players, life
//!   loss and life payment goes through, calls [`Game::w3cn_life_lost`]; the trigger uses the stack
//!   (`StackKind::W3cNSpeed`) and checks its "if" again as it resolves.
//! - **"Max speed — [ability]"** is "As long as you have max speed, this object has [ability]". A card
//!   with such abilities carries a second definition, itself plus those abilities
//!   ([`W3cNExt::max`], built by [`CardDef::w3cn_max_speed`]), and `Game::def_of` reads that one while
//!   the object's controller (off the battlefield and the stack: its owner) has speed 4. So static,
//!   triggered and activated abilities, on the battlefield or in the graveyard, come and go together
//!   with max speed, a copy of the card has them, and losing all abilities loses them.
//!
//! Everything is behind [`W3cNState::on`], which only this lane's own cards set, or `max_any` (some
//! player has speed 4), so a game without a speed card never reaches this file.

use super::*;
use crate::effect::{Scope, Static};

/// The greatest speed there is.
pub const MAX_SPEED: u8 = 4;

/// Lane N's effects ([`Effect::LaneW3cN`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cNEffect {
    /// The inherent speed trigger: "if your speed is less than 4, your speed increases by 1."
    SpeedUp,
    /// "You draw X cards and lose X life, where X is your speed." (The Speed Demon)
    DrawAndLoseLifeBySpeed,
    /// "You gain life equal to your speed." (Momentum Breaker)
    GainLifeBySpeed,
    /// "Search your library for up to X basic land cards, where X is your speed. Put those cards onto
    /// the battlefield tapped, then shuffle." (Point the Way)
    SearchBasicsBySpeed,
    /// "Each opponent sacrifices a creature or Vehicle of their choice. Each opponent who can't
    /// discards a card." (Momentum Breaker): the sacrifices, noting who can't.
    OpponentsSacrificeCreatureOrVehicle,
    /// ... then the discards of those noted.
    OpponentsWhoCouldntDiscard,
    /// "It deals N damage to each player who doesn't have max speed." (Outpace Oblivion)
    DamageEachPlayerWithoutMaxSpeed(i32),
    /// "Creatures and Vehicles you control gain haste until end of turn." (Kickoff Celebrations)
    HasteCreaturesAndVehicles,
    /// "Create a [token `def`]. That token attacks this combat if able." (Howlsquad Heavy)
    TokenAttacksThisCombat { def: usize },
    /// "[The player in `slot`] reveals their hand. You choose an instant or sorcery card from it. That
    /// player discards that card." (Gastal Raider; `Decision::W3cNPickDiscard`)
    ChooseInstantOrSorceryDiscard { slot: u8 },
    /// "Return [the permanent in `slot`] to its owner's hand. If that opponent's speed is greater than
    /// each other player's speed, reduce that opponent's speed by 1. This effect can't reduce their
    /// speed below 1." (Spikeshell Harrier)
    BounceAndSlow { slot: u8 },
}

/// Lane N's pieces on a card (`ZonesExt::w3c_n`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cNExt {
    /// One of this lane's cards: turns the lane's hooks on ([`W3cNState::on`]).
    pub card: bool,
    /// "Start your engines!"
    pub start_engines: bool,
    /// This card while its controller has max speed: itself plus its "Max speed —" abilities. Set with
    /// [`CardDef::w3cn_max_speed`].
    pub max: Option<Box<CardDef>>,
    /// "You may cast this card from your graveyard." (Lightwheel Enhancements at max speed)
    pub cast_from_graveyard: bool,
    /// "If a source you control would deal damage to an opponent or a permanent an opponent controls,
    /// it deals that much damage plus 1 instead." (Far Fortune, End Boss at max speed)
    pub damage_plus_one: bool,
    /// "If you would draw a card, draw two cards instead." (Vnwxt, Verbose Host at max speed)
    pub draw_two_instead: bool,
    /// "Noncreature spells you cast cost {X} less to cast, where X is your speed." (Samut)
    pub noncreature_less_by_speed: bool,
    /// "This creature can't attack or block unless you have max speed." (Hazoret, Godseeker)
    pub fights_only_at_max_speed: bool,
    /// "Enchant creature or Vehicle": the Aura comes off an artifact that is neither any more.
    pub enchants_creature_or_vehicle: bool,
}

/// Lane N's state on [`Game`]: plain data, so a clone, a rollout or a determinized copy carries it.
#[derive(Clone, Debug, Default)]
pub struct W3cNState {
    /// Some object has been one of this lane's cards (never cleared).
    pub on: bool,
    /// Some player has max speed.
    pub max_any: bool,
    /// Some card draws two instead without max speed (Thought Reflection; lane gaps6).
    pub plain_draw_two: bool,
    /// The next exempt draw is still the draw step's first card (`w3cn_draws_split`).
    keep_step: bool,
    /// Each player's speed; 0: no speed.
    pub speed: Seats<u8>,
    /// The permanent that started each player's engines: what the speed trigger, which has no source,
    /// shows as its source on the stack.
    source: Seats<Option<ObjId>>,
    /// The turn each player's speed trigger last triggered ("only once each turn").
    triggered: Seats<Option<u32>>,
    /// While a permanent's leave-the-battlefield triggers fire: it, and who controlled it (CR 603.10a).
    leaving: Option<(ObjId, PlayerId)>,
    /// Tokens that attack this combat if able: (token, its zone-change count, turn, combat of the turn).
    must_attack: Vec<(ObjId, u32, u32, u8)>,
    /// Momentum Breaker: the opponents who couldn't sacrifice.
    couldnt: Vec<PlayerId>,
    /// Vnwxt: (turn, how many of the player's next draws came from Vnwxt's own replacement), for the
    /// ones waiting for a dredge choice. It doesn't apply to those again (CR 614.5).
    exempt: Seats<(u32, u32)>,
    /// The draw happening now is one of those.
    this_exempt: bool,
    /// The next `draw_now` is one of those.
    next_exempt: bool,
    /// Vnwxt in the draw step, facing dredge: a player's extra draws, taken by `draws_with_dredge`.
    step_extra: Option<(PlayerId, u32)>,
}

impl CardDef {
    /// Adds this card's "Max speed —" abilities: `f` adds them, as ordinary abilities, to the copy of
    /// the card used at max speed. Call it last, with the rest of the card already written.
    ///
    /// The card itself keeps each of them at the same index without its use: activated abilities
    /// with "only at max speed" (`Condition::W3cNMaxSpeed`), triggers that never trigger, and one empty
    /// static ability if it would have none. So an ability on the stack still resolves after its
    /// controller's speed drops, and `Game::static_sources` holds the same objects at any speed.
    pub fn w3cn_max_speed(&mut self, f: impl FnOnce(&mut CardDef)) {
        let (activated, triggers) = (self.activated.len(), self.triggers.len());
        let mut max = self.clone();
        f(&mut max);
        for a in &mut max.activated[activated..] {
            debug_assert!(a.lpa_only_if.is_none(), "a second activation condition");
            a.lpa_only_if = Some(crate::effect::Condition::W3cNMaxSpeed);
        }
        self.activated.extend_from_slice(&max.activated[activated..]);
        for t in &max.triggers[triggers..] {
            let mut t = t.clone();
            t.when = When::Never;
            self.triggers.push(t);
        }
        if self.statics.is_empty() && !max.statics.is_empty() {
            self.statics.push(Static {
                scope: Scope::This,
                your_turn_only: false,
                condition: None,
                subtype: None,
                lose_abilities: false,
                base_pt: None,
                protection: [false; 5],
                scale: None,
                power: 0,
                toughness: 0,
                keywords: Keywords::NONE,
                set_colors: None,
                becomes_land: false,
            });
        }
        self.zones.w3c_n.max = Some(Box::new(max));
    }
}

/// The speed trigger's ability (`StackKind::W3cNSpeed`).
pub(super) fn speed_ability() -> &'static Ability {
    static A: std::sync::OnceLock<Ability> = std::sync::OnceLock::new();
    A.get_or_init(|| Ability::new(Vec::new(), vec![Effect::LaneW3cN(W3cNEffect::SpeedUp)]))
}

impl Game {
    /// `p`'s speed: 0 for no speed (which counts as 0 where a number is asked for), else 1 to 4.
    pub fn speed(&self, p: PlayerId) -> u8 {
        self.w3cn.speed[p]
    }

    /// Whether `p` has max speed: speed 4.
    pub fn has_max_speed(&self, p: PlayerId) -> bool {
        self.w3cn.speed[p] >= MAX_SPEED
    }

    /// Sets `p`'s speed (0: no speed).
    pub fn set_speed(&mut self, p: PlayerId, n: u8) {
        self.w3cn.speed[p] = n.min(MAX_SPEED);
        self.w3cn.max_any = self.w3cn.speed.iter().any(|&s| s >= MAX_SPEED);
    }

    pub(super) fn w3cn_note_def(&mut self, def: usize) {
        self.w3cn.on |= self.defs[def].zones.w3c_n.card;
        self.w3cn.plain_draw_two |= self.defs[def].zones.w3c_n.draw_two_instead;
    }

    /// `def_of` while some player has max speed: `id`'s definition with its "Max speed —" abilities, if
    /// it has any and its controller has max speed.
    pub(super) fn w3cn_max_def(&self, id: ObjId) -> Option<&CardDef> {
        let o = self.obj(id);
        let max = self.defs[o.def].zones.w3c_n.max.as_deref()?;
        let p = match self.w3cn.leaving {
            Some((x, controller)) if x == id => controller,
            _ => o.controller,
        };
        self.has_max_speed(p).then_some(max)
    }

    /// `move_to`, around `id`'s zone triggers: a permanent that leaves looks back to who controlled it.
    pub(super) fn w3cn_leaving(&mut self, leaving: Option<(ObjId, PlayerId)>) {
        self.w3cn.leaving = leaving;
    }

    /// "Start your engines!" (a state-based action): each player with no speed who controls a
    /// permanent with it has speed 1.
    pub(super) fn w3cn_start_engines(&mut self) {
        for p in self.seats() {
            if self.w3cn.speed[p] > 0 {
                continue;
            }
            let engine = self
                .permanents(p)
                .find(|&x| self.def_of(x).zones.w3c_n.start_engines && !self.lost_abilities(x));
            if engine.is_some() {
                self.w3cn.source[p] = engine;
                self.set_speed(p, 1);
            }
        }
    }

    /// `p` lost life: the active player's speed trigger, if `p` is their opponent.
    pub(super) fn w3cn_life_lost(&mut self, p: PlayerId) {
        let a = self.active;
        if p == a
            || self.no_active_player()
            || !(1..MAX_SPEED).contains(&self.w3cn.speed[a])
            || self.w3cn.triggered[a] == Some(self.turn)
        {
            return;
        }
        self.w3cn.triggered[a] = Some(self.turn);
        let source = self.w3cn.source[a].unwrap_or(ObjId(0));
        self.triggered.push(StackItem {
            kind: StackKind::W3cNSpeed,
            ..Game::casting(source, a)
        });
    }

    /// Hazoret: "can't attack or block unless you have max speed."
    pub(super) fn w3cn_fights_ok(&self, id: ObjId) -> bool {
        !self.def_of(id).zones.w3c_n.fights_only_at_max_speed || self.has_max_speed(self.obj(id).controller)
    }

    /// Howlsquad Heavy's token: "attacks this combat if able" (CR 508.1d).
    pub(super) fn w3cn_must_attack(&self, id: ObjId) -> bool {
        let now = (id, self.obj(id).zcc, self.turn, self.combats_this_turn);
        self.w3cn.must_attack.contains(&now)
    }

    /// Samut: how much less a noncreature spell costs `p` from their permanent `x`.
    pub(super) fn w3cn_noncreature_discount(&self, p: PlayerId, x: ObjId) -> usize {
        if self.def_of(x).zones.w3c_n.noncreature_less_by_speed {
            self.speed(p) as usize
        } else {
            0
        }
    }

    /// Far Fortune: plus 1 for each the source's controller controls at max speed, when it deals
    /// damage to one of that player's opponents or a permanent an opponent controls.
    ///
    /// Cap: its place among damage changes is fixed (`deal_damage`: after Torbran and the usual
    /// doublers, before Gisela's), where CR 616.1 lets the affected player or the affected
    /// permanent's controller choose the order.
    pub(super) fn w3cn_plus_one(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        let c = self.obj(source).controller;
        let victim = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if victim == c {
            return amount;
        }
        let n = self
            .permanents(c)
            .filter(|&x| self.def_of(x).zones.w3c_n.damage_plus_one && !self.lost_abilities(x))
            .count() as i32;
        amount + n
    }

    pub(super) fn w3cn_creature_or_vehicle(&self, id: ObjId) -> bool {
        self.types_of(id).creature || self.has_subtype(id, "Vehicle")
    }

    /// Whether `aura`, on `host`, says "Enchant creature or Vehicle" and `host` is neither now.
    pub(super) fn w3cn_enchant_lapsed(&self, aura: ObjId, host: ObjId) -> bool {
        self.def_of(aura).zones.w3c_n.enchants_creature_or_vehicle && !self.w3cn_creature_or_vehicle(host)
    }

    // ---- Vnwxt, Verbose Host: "If you would draw a card, draw two cards instead."

    /// `draw_now` begins: whether this draw is one Vnwxt already made.
    pub(super) fn w3cn_draw_begins(&mut self, p: PlayerId) {
        if std::mem::take(&mut self.w3cn.next_exempt) {
            self.w3cn.this_exempt = true;
        } else {
            self.w3cn.this_exempt = self.w3cn_take_exempt(p);
            let first = std::mem::take(&mut self.w3cn.keep_step);
            if self.w3cn.this_exempt && !first {
                self.in_draw_step_draw = false; // not the first card of the draw step
            }
        }
    }

    /// Whether the hooks of "draw two cards instead" look.
    pub(super) fn w3cn_draw_hooks(&self) -> bool {
        self.w3cn.max_any || self.w3cn.plain_draw_two
    }

    /// Whether `p`'s next waiting draw is one "draw two cards instead" already made.
    pub(super) fn w3cn_draws_waiting_exempt(&self, p: PlayerId) -> bool {
        let (turn, n) = self.w3cn.exempt[p];
        turn == self.turn && n > 0
    }

    /// The draw happening now waits after all, as `n` draws: still exempt if it was.
    pub(super) fn w3cn_draw_waits(&mut self, p: PlayerId, n: u32) {
        if self.w3cn.this_exempt {
            self.w3cn_exempt_more(p, n);
        }
    }

    fn w3cn_exempt_more(&mut self, p: PlayerId, more: u32) {
        let (turn, n) = self.w3cn.exempt[p];
        let n = if turn == self.turn { n } else { 0 };
        self.w3cn.exempt[p] = (self.turn, n + more);
    }

    /// How many "draw two cards instead" of `p` haven't applied to the draw happening now.
    pub(super) fn w3cn_doublers(&self, p: PlayerId) -> usize {
        self.permanents(p)
            .filter(|&x| {
                self.def_of(x).zones.w3c_n.draw_two_instead
                    && !self.t9.w4bugs2_doubled_by.contains(&(x, self.obj(x).zcc))
                    && !self.lost_abilities(x)
            })
            .count()
    }

    /// "Draw two cards instead" applies to `p`'s next draw before anything else: how many draws it is
    /// now, all of them exempt.
    pub(super) fn w3cn_draws_split(&mut self, p: PlayerId, draw_step: bool) -> u32 {
        let n = 1u32 << self.w3cn_doublers(p).min(6);
        self.w3cn_exempt_more(p, n);
        self.w3cn.keep_step = draw_step;
        n
    }

    /// Alhammarret's Archive doubles the draw happening now: two draws, as exempt as it was.
    pub(super) fn w3cn_draws_again(&mut self, p: PlayerId) {
        let exempt = self.w3cn.this_exempt;
        for _ in 0..2 {
            if self.t9_defers_draw(p) {
                if exempt {
                    self.w3cn_exempt_more(p, 1);
                }
            } else {
                self.w3cn.next_exempt = exempt;
                self.draw_now(p);
            }
        }
    }

    /// One of `p`'s waiting draws happened, or was replaced (dredge). Whether it was one of Vnwxt's.
    pub(super) fn w3cn_take_exempt(&mut self, p: PlayerId) -> bool {
        let (turn, n) = self.w3cn.exempt[p];
        let exempt = turn == self.turn && n > 0;
        if exempt {
            self.w3cn.exempt[p].1 -= 1;
        }
        exempt
    }

    /// `draw_now`, after the other replacements: true if Vnwxt replaced the draw (the two draws have
    /// happened, or wait for a dredge choice). Each Vnwxt applies once: two of them make four draws.
    ///
    /// Cap: it always applies after Notion Thief and Alhammarret's Archive (`draw_now`), where CR
    /// 616.1 lets the drawing player choose the order.
    ///
    /// The extra draws go through the same gate as any other draw (`t9_defers_draw`), or the draw
    /// step's own queue, so they face dredge wherever an ordinary draw does. Where the engine
    /// doesn't offer dredge for an ordinary draw (outside a resolution and the draw step, such as Arcane
    /// Denial's upkeep draws, or under `T9State::no_defer`), these aren't offered it either.
    pub(super) fn w3cn_draws_two(&mut self, p: PlayerId) -> bool {
        if self.w3cn.this_exempt {
            return false;
        }
        if self.w4calms_draws_two(p, self.in_draw_step_draw) {
            return true; // Alms Collector comes next (game/w4c_alms.rs)
        }
        let k = self.w3cn_doublers(p);
        if k == 0 {
            return false;
        }
        if self.in_draw_step_draw {
            self.lp_c.draw_step_first_turn = 0; // the first of these is the draw step's first (Notion Thief)
        }
        let step = self.in_draw_step_draw && self.resolving.is_none() && !self.w4calms.step;
        for i in 0..1u32 << k.min(6) {
            if i > 0 {
                self.in_draw_step_draw = false;
                let waits = if step && self.t9_draw_needs_choice(p) {
                    let had = self.w3cn.step_extra.map_or(0, |e| e.1);
                    self.w3cn.step_extra = Some((p, had + 1));
                    true
                } else {
                    self.t9_defers_draw(p)
                };
                if waits {
                    self.w3cn_exempt_more(p, 1);
                    continue;
                }
            }
            self.w3cn.next_exempt = true;
            self.draw_now(p);
        }
        self.w3cn.this_exempt = false;
        true
    }

    /// `draws_with_dredge`: Vnwxt's extra draws of the draw step go first in `draws`, so each is
    /// offered dredge.
    pub(super) fn w3cn_step_draws(&mut self, draws: &mut Vec<(PlayerId, u32)>) {
        if let Some(e) = self.w3cn.step_extra.take() {
            draws.insert(0, e);
        }
    }

    pub(super) fn w3cn_has_step_draws(&self) -> bool {
        self.w3cn.step_extra.is_some()
    }

    // ---- effects and decisions

    fn w3cn_then(&mut self, effects: &[Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    pub(super) fn w3cn_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cNEffect) {
        let p = item.controller;
        let speed = self.speed(p);
        match e {
            W3cNEffect::SpeedUp => {
                if (1..MAX_SPEED).contains(&speed) {
                    self.set_speed(p, speed + 1);
                }
            }
            W3cNEffect::DrawAndLoseLifeBySpeed => {
                if speed > 0 {
                    self.w3cn_then(&[
                        Effect::Draw {
                            who: Who::You,
                            n: speed,
                        },
                        Effect::LoseLife {
                            who: Who::You,
                            n: speed as i32,
                        },
                    ]);
                }
            }
            W3cNEffect::GainLifeBySpeed => {
                if speed > 0 {
                    self.gain_life(p, speed as i32);
                }
            }
            W3cNEffect::SearchBasicsBySpeed => self.w3cn_then(&[Effect::Search {
                what: SearchFor::BasicLand,
                to: SearchTo::Battlefield { tapped: true },
                n: speed,
                kicked_n: None,
            }]),
            W3cNEffect::OpponentsSacrificeCreatureOrVehicle => {
                if self.opponent_cursor.is_none() {
                    self.w3cn.couldnt.clear();
                }
                let Some(q) = self.effect_each_opponent(p, Effect::LaneW3cN(e)) else {
                    return;
                };
                match self.sacrifice_kind_options(q, CREATURE_OR_VEHICLE).as_slice() {
                    [] => self.w3cn.couldnt.push(q),
                    &[only] => {
                        self.move_to(only, Zone::Graveyard);
                        self.sacrificed(only, q);
                    }
                    _ => self.ask(
                        q,
                        Decision::OpponentSacrificesOfKind {
                            kind: CREATURE_OR_VEHICLE,
                        },
                    ),
                }
            }
            W3cNEffect::OpponentsWhoCouldntDiscard => {
                while !self.w3cn.couldnt.is_empty() {
                    let q = self.w3cn.couldnt.remove(0);
                    if self.has_left(q) || self.players[q].hand.is_empty() {
                        continue;
                    }
                    if !self.w3cn.couldnt.is_empty() {
                        self.w3cn_then(&[Effect::LaneW3cN(e)]);
                    }
                    return self.ask(
                        q,
                        Decision::Discard {
                            left: 1,
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
            W3cNEffect::DamageEachPlayerWithoutMaxSpeed(n) => {
                let slow: Vec<PlayerId> = self.seats().filter(|&q| !self.has_max_speed(q)).collect();
                for q in slow {
                    self.deal_damage(item.source, Target::Player(q), n);
                }
            }
            W3cNEffect::HasteCreaturesAndVehicles => {
                let mine: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.w3cn_creature_or_vehicle(x))
                    .collect();
                for x in mine {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: Keywords::HASTE,
                        dies: None,
                    });
                }
            }
            W3cNEffect::TokenAttacksThisCombat { def } => {
                self.create_token(p, def);
                let (turn, combat) = (self.turn, self.combats_this_turn);
                self.w3cn.must_attack.retain(|e| e.2 == turn);
                for x in self.last_created.clone() {
                    let zcc = self.obj(x).zcc;
                    self.w3cn.must_attack.push((x, zcc, turn, combat));
                }
            }
            W3cNEffect::ChooseInstantOrSorceryDiscard { slot } => {
                let victim = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next();
                if let Some(victim) = victim {
                    if !self.w3cn_instants_and_sorceries(victim).is_empty() {
                        self.ask(p, Decision::W3cNPickDiscard { victim });
                    }
                }
            }
            W3cNEffect::BounceAndSlow { slot } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(x).controller;
                self.move_to(x, Zone::Hand);
                let s = self.speed(q);
                let fastest = self.seats().filter(|&r| r != q).all(|r| self.speed(r) < s);
                if fastest && s > 1 {
                    self.set_speed(q, s - 1);
                }
            }
        }
    }

    fn w3cn_instants_and_sorceries(&self, q: PlayerId) -> Vec<ObjId> {
        self.players[q]
            .hand
            .iter()
            .copied()
            .filter(|&c| {
                let t = self.def_of(c).types;
                t.instant || t.sorcery
            })
            .collect()
    }

    pub(super) fn w3cn_answers(&self, victim: PlayerId) -> Vec<Action> {
        self.w3cn_instants_and_sorceries(victim)
            .into_iter()
            .map(Action::Pick)
            .collect()
    }
}

/// `Decision::OpponentSacrificesOfKind`'s kind for a creature or Vehicle.
pub(super) const CREATURE_OR_VEHICLE: u8 = 3;

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const LAND: usize = 0;
    const PLAIN: usize = 1;
    const ENGINE: usize = 2;
    const DRAW: usize = 3;

    fn defs() -> Arc<Vec<CardDef>> {
        let mut land = CardDef::creature("Land", "{1}", 0, 0, Keywords::NONE);
        land.types = crate::card::Types {
            land: true,
            ..Default::default()
        };
        let plain = CardDef::creature("Plain", "{1}", 2, 2, Keywords::NONE);
        let mut engine = CardDef::creature("Engine", "{1}", 1, 1, Keywords::NONE);
        engine.zones.w3c_n.card = true;
        engine.zones.w3c_n.start_engines = true;
        engine.w3cn_max_speed(|m| {
            m.keywords = m.keywords.with(Keywords::FLYING);
            m.triggers.push(crate::effect::Trigger {
                when: When::CreatureYouControlDies,
                ability: Ability::new(vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]),
            });
        });
        let mut draw = CardDef::creature("Draw", "{1}", 1, 1, Keywords::NONE);
        draw.zones.w3c_n.card = true;
        draw.zones.w3c_n.start_engines = true;
        draw.w3cn_max_speed(|m| m.zones.w3c_n.draw_two_instead = true);
        Arc::new(vec![land, plain, engine, draw])
    }

    fn game() -> Game {
        let mut g = Game::empty(defs(), 1, 0);
        g.turn = 3;
        g
    }

    /// The hooks do nothing without a speed card: no speed, no trigger, no other state.
    #[test]
    fn without_a_speed_card_nothing_happens() {
        let mut g = game();
        g.add_card(0, PLAIN, Zone::Battlefield);
        g.lose_life(1, 3);
        g.state_based_actions();
        assert!(!g.w3cn.on && !g.w3cn.max_any);
        assert_eq!((g.speed(0), g.speed(1)), (0, 0));
        assert!(g.triggered.is_empty());
    }

    #[test]
    fn an_engine_starts_speed_and_it_outlives_the_engine() {
        let mut g = game();
        let e = g.add_card(0, ENGINE, Zone::Battlefield);
        g.state_based_actions();
        assert_eq!((g.speed(0), g.speed(1)), (1, 0));
        g.move_to(e, Zone::Graveyard);
        g.state_based_actions();
        assert_eq!(g.speed(0), 1);
    }

    /// Once each turn, only on your own turn, only for an opponent's loss, never past 4.
    #[test]
    fn the_trigger_condition() {
        let mut g = game();
        g.add_card(0, ENGINE, Zone::Battlefield);
        g.add_card(1, ENGINE, Zone::Battlefield);
        g.lose_life(1, 1);
        assert!(g.triggered.is_empty(), "no speed yet");
        g.state_based_actions();
        g.lose_life(0, 1);
        assert!(
            g.triggered.is_empty(),
            "your own loss; and player 1's turn it isn't"
        );
        g.lose_life(1, 0);
        assert!(g.triggered.is_empty(), "no life lost");
        g.lose_life(1, 1);
        g.lose_life(1, 1);
        assert_eq!(g.triggered.len(), 1);
        assert_eq!(
            (g.triggered[0].kind, g.triggered[0].controller),
            (StackKind::W3cNSpeed, 0)
        );
        g.triggered.clear();
        g.turn = 5;
        g.set_speed(0, 4);
        g.lose_life(1, 1);
        assert!(g.triggered.is_empty(), "already 4");
        g.set_speed(0, 9);
        assert_eq!(g.speed(0), 4);
    }

    #[test]
    fn max_speed_abilities_follow_the_controllers_speed() {
        let mut g = game();
        let e = g.add_card(0, ENGINE, Zone::Battlefield);
        g.set_speed(1, 4);
        assert!(!g.keywords(e).has(Keywords::FLYING), "the opponent's speed");
        g.obj_mut(e).controller = 1;
        assert!(g.keywords(e).has(Keywords::FLYING));
        g.set_speed(1, 3);
        assert!(!g.keywords(e).has(Keywords::FLYING));
        g.set_speed(0, 4);
        g.move_to(e, Zone::Graveyard);
        assert!(
            g.def_of(e).keywords.has(Keywords::FLYING),
            "its owner's speed in a graveyard"
        );
    }

    /// A stolen engine's own death looks back to the player who controlled it.
    #[test]
    fn a_dying_permanent_looks_back_to_its_controller() {
        for (fast, fires) in [(0, false), (1, true)] {
            let mut g = game();
            let e = g.add_card(0, ENGINE, Zone::Battlefield);
            g.obj_mut(e).controller = 1;
            g.set_speed(fast, 4);
            g.move_to(e, Zone::Graveyard);
            assert_eq!(g.triggered.len(), usize::from(fires), "fast {fast}");
            if fires {
                assert_eq!(g.triggered[0].controller, 1);
                let item = g.triggered[0].clone();
                assert_eq!(
                    g.ability_of(&item).effects.len(),
                    1,
                    "resolves from the slow card too"
                );
            }
        }
    }

    #[test]
    fn a_clone_carries_speed() {
        let mut g = game();
        let e = g.add_card(0, ENGINE, Zone::Battlefield);
        g.set_speed(0, 4);
        let mut h = g.clone();
        assert!(h.has_max_speed(0) && h.keywords(e).has(Keywords::FLYING));
        h.set_speed(0, 2);
        assert_eq!((g.speed(0), h.speed(0)), (4, 2));
    }

    /// Two instead of one, each replacement once: 2 with one Vnwxt, 4 with two.
    #[test]
    fn draw_two_instead_applies_once_each() {
        for (n, cards) in [(1, 2), (2, 4)] {
            let mut g = game();
            for _ in 0..n {
                g.add_card(0, DRAW, Zone::Battlefield);
            }
            for _ in 0..10 {
                g.add_card(0, LAND, Zone::Library);
                g.add_card(1, LAND, Zone::Library);
            }
            g.draw(0);
            assert_eq!(g.players[0].hand.len(), 1, "not at max speed");
            g.set_speed(0, 4);
            g.draw(0);
            assert_eq!(g.players[0].hand.len(), 1 + cards);
            g.draw(0);
            assert_eq!(g.players[0].hand.len(), 1 + 2 * cards);
            g.draw(1);
            assert_eq!(g.players[1].hand.len(), 1, "only its controller");
        }
    }
}
