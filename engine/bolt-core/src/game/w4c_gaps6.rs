//! Push 4 core, lane gaps6: precon cards on the pieces of lanes replace, zonecast2, exilecast and N.
//!
//! - **"If ... would die / be put into a graveyard, exile it instead"** (Valentin, Rayami, Cosmic
//!   Intervention): more exilers for lane replace's `w4r_headed`, which asks whose exile it was when
//!   several apply (CR 616.1). What comes with each: [`W4cGaps6Dies`].
//! - **Rayami's keywords**: from the exiled creature cards with a blood counter ([`W4cGaps6State`]'s
//!   list; a card has the counter only as that object, CR 400.7).
//! - **Thought Reflection**: lane N's "draw two cards instead". Where the engine can stop (during a
//!   resolution and in the draw step), its controller chooses whether it or another effect applies to
//!   the draw first (CR 616.1): `LpPbWhy::W4cGaps6DrawTwoFirst`.
//! - **Crafty Cutpurse**: a token is created by, and so doubled for and owned by (CR 111.2), the player
//!   who gets it (CR 616.1b: effects on whose control it enters under come first).
//!
//! Caps: two Crafty Cutpurses of different players in one turn, at three or more seats, take a third
//! player's token in the order they entered, not the order that player chooses. A draw the engine
//! can't stop for (a cost, a delayed trigger outside the stack) takes the other effect first, as
//! Notion Thief and dredge do there.
//!
//! Everything is behind [`W4cGaps6State::on`], which only this lane's cards set.

use super::*;
use crate::effect::Scope;

/// What a card has beyond its script's effects ([`crate::card::LpPbExt::w4c_gaps6`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cGaps6Ext {
    /// Turns the lane's hooks on; every card using the lane sets it.
    pub on: bool,
    /// The `When::Never` trigger that goes off "whenever a player casts an instant or sorcery spell"
    /// (Rod of Absorption).
    pub any_instant_or_sorcery: Option<u8>,
    /// "If a nontoken creature would die, exile it instead", for an opponent's creatures or
    /// everyone's, as [`W4cGaps6Dies`] says.
    pub dies: Option<W4cGaps6Dies>,
    /// "As long as an exiled creature card with a blood counter on it has flying, Rayami has flying.
    /// The same is true for" the others.
    pub blood_keywords: bool,
}

/// What comes with an exile instead of a graveyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps6Dies {
    /// An opponent's nontoken creature: "When you do", this trigger of the source.
    WhenYouDo(u8),
    /// Any nontoken creature: with a blood counter on it.
    Blood,
    /// A permanent you control: "Return it to the battlefield under its owner's control at the
    /// beginning of the next end step."
    ReturnAtEndStep,
}

/// The lane's effects ([`crate::Effect::LaneW4cGaps6`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps6Effect {
    /// "If a permanent you control would be put into a graveyard from the battlefield this turn, exile
    /// it instead. Return it ... at the beginning of the next end step."
    ExileYoursAndReturnThisTurn,
    /// "Each token that would be created under an opponent's control this turn is created under your
    /// control instead."
    OpponentsTokensAreYoursThisTurn,
}

/// A draw waiting for the answer.
#[derive(Clone, Debug)]
struct DrawAsk {
    p: PlayerId,
    left: u32,
    more: Vec<(PlayerId, u32)>,
    draw_step: bool,
}

/// Lane gaps6's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cGaps6State {
    pub on: bool,
    /// Exiled cards with a blood counter: (card, its zone-change count in exile).
    pub blood: Vec<(ObjId, u32)>,
    /// Cosmic Intervention: (its card, who cast it, the turn).
    interventions: Vec<(ObjId, PlayerId, u32)>,
    /// Crafty Cutpurse: (who gets the tokens, the turn).
    cutpurses: Vec<(PlayerId, u32)>,
    /// Permanents with [`W4cGaps6Ext::dies`] that left the battlefield: (lane replace's event, the
    /// permanent, its last controller, what it does). They still apply to what leaves with them.
    left: Vec<(u32, ObjId, PlayerId, W4cGaps6Dies)>,
    draw: Option<DrawAsk>,
    /// The player let another effect than Thought Reflection's replace the next draw.
    others_first: bool,
}

/// "The same is true for": the keywords Rayami can have (protection apart).
const BLOOD_KEYWORDS: [Keywords; 12] = [
    Keywords::FLYING,
    Keywords::FIRST_STRIKE,
    Keywords::DOUBLE_STRIKE,
    Keywords::DEATHTOUCH,
    Keywords::HASTE,
    Keywords::HEXPROOF,
    Keywords::INDESTRUCTIBLE,
    Keywords::LIFELINK,
    Keywords::MENACE,
    Keywords::REACH,
    Keywords::TRAMPLE,
    Keywords::VIGILANCE,
];

impl Game {
    pub(super) fn w4cg6_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cg6.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w4c_gaps6.on);
    }

    pub(super) fn w4cg6_effect(&mut self, item: &StackItem, e: W4cGaps6Effect) {
        self.w4cg6.on = true;
        let (p, turn) = (item.controller, self.turn);
        match e {
            W4cGaps6Effect::ExileYoursAndReturnThisTurn => {
                self.w4r.on = true;
                self.w4cg6.interventions.retain(|e| e.2 == turn);
                self.w4cg6.interventions.push((item.source, p, turn));
            }
            W4cGaps6Effect::OpponentsTokensAreYoursThisTurn => {
                self.w4cg6.cutpurses.retain(|e| e.1 == turn);
                if !self.w4cg6.cutpurses.contains(&(p, turn)) {
                    self.w4cg6.cutpurses.push((p, turn));
                }
            }
        }
    }

    // ---- Rod of Absorption

    /// A player cast `card`, with these card types.
    pub(super) fn w4cg6_spell_cast(&mut self, card: ObjId, types: Types) {
        if !(types.instant || types.sorcery) {
            return;
        }
        for x in self.battlefield.clone() {
            let trigger = self.def_of(x).lp_pb.w4c_gaps6.any_instant_or_sorcery;
            if let (Some(n), false) = (trigger, self.lost_abilities(x)) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n as usize),
                    extra: Some(card),
                    ..Game::casting(x, self.obj(x).controller)
                });
            }
        }
    }

    // ---- exiled instead of put into a graveyard

    /// `w4r_headed`: this lane's effects that would exile `id`, on its way from `from` to `to`, during
    /// lane replace's event `event`: (source, whose effect, what comes with it).
    pub(super) fn w4cg6_exilers(
        &mut self,
        id: ObjId,
        from: Zone,
        to: Zone,
        event: u32,
    ) -> Vec<(ObjId, PlayerId, W4cGaps6Dies)> {
        let mut found: Vec<(ObjId, PlayerId, W4cGaps6Dies)> = Vec::new();
        if from != Zone::Battlefield {
            return found;
        }
        let controller = self.obj(id).controller;
        if let (Some(d), false) = (self.def_of(id).lp_pb.w4c_gaps6.dies, self.lost_abilities(id)) {
            self.w4cg6.left.retain(|e| e.0 == event);
            self.w4cg6.left.push((event, id, controller, d));
        }
        if to != Zone::Graveyard {
            return found;
        }
        let turn = self.turn;
        let cosmic = self
            .w4cg6
            .interventions
            .iter()
            .find(|e| e.1 == controller && e.2 == turn);
        if let Some(&(src, p, _)) = cosmic {
            found.push((src, p, W4cGaps6Dies::ReturnAtEndStep));
        }
        if self.is_token(id) || !self.types_of(id).creature {
            return found;
        }
        let there = self.battlefield.iter().filter_map(|&x| {
            let d = self.def_of(x).lp_pb.w4c_gaps6.dies?;
            (!self.lost_abilities(x)).then(|| (x, self.obj(x).controller, d))
        });
        let gone = self
            .w4cg6
            .left
            .iter()
            .filter(|e| e.0 == event && e.1 != id)
            .map(|e| (e.1, e.2, e.3));
        for (x, c, d) in there.chain(gone) {
            // The same thing from a second source makes no difference to whoever would choose.
            let new = match d {
                W4cGaps6Dies::Blood => !found.iter().any(|f| f.2 == d),
                _ => c != controller && !found.iter().any(|f| (f.1, f.2) == (c, d)),
            };
            if new {
                found.push((x, c, d));
            }
        }
        found
    }

    /// `card` was exiled by that effect of `src`, controlled by `p`.
    pub(super) fn w4cg6_exiled_by(&mut self, d: W4cGaps6Dies, src: ObjId, p: PlayerId, card: ObjId) {
        let zcc = self.obj(card).zcc;
        match d {
            W4cGaps6Dies::WhenYouDo(n) => self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                ..Game::casting(src, p)
            }),
            W4cGaps6Dies::Blood => {
                let old = std::mem::take(&mut self.w4cg6.blood);
                self.w4cg6.blood = old
                    .into_iter()
                    .filter(|&(c, z)| self.w4cg6_bloodied(c, z))
                    .collect();
                if self.w4cg6_bloodied(card, zcc) {
                    self.w4cg6.blood.push((card, zcc));
                }
            }
            W4cGaps6Dies::ReturnAtEndStep => self.delayed_returns.push((card, zcc, 0)),
        }
    }

    fn w4cg6_bloodied(&self, c: ObjId, zcc: u32) -> bool {
        self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc
    }

    // ---- Rayami, First of the Fallen

    /// The exiled creature cards with a blood counter, if `id` has its abilities from them now.
    fn w4cg6_blood_cards(&self, id: ObjId) -> impl Iterator<Item = &CardDef> + '_ {
        let has = self.obj(id).zone == Zone::Battlefield
            && self.def_of(id).lp_pb.w4c_gaps6.blood_keywords
            && !self.lost_abilities(id);
        self.w4cg6
            .blood
            .iter()
            .filter(move |&&(c, z)| has && self.w4cg6_bloodied(c, z))
            .map(move |e| self.def_of(e.0))
            .filter(|d| d.types.creature)
    }

    pub(super) fn w4cg6_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let mut k = k;
        for d in self.w4cg6_blood_cards(id) {
            for w in BLOOD_KEYWORDS {
                if d.keywords.has(w) {
                    k = k.with(w);
                }
            }
        }
        k
    }

    /// Protection from colors.
    pub(super) fn w4cg6_protection(&self, id: ObjId, p: &mut [bool; 5]) {
        for d in self.w4cg6_blood_cards(id) {
            let own = d.statics.iter().filter(|s| {
                let always = s.condition.is_none() && !s.your_turn_only;
                s.scope == Scope::This && always
            });
            for s in own {
                for (i, x) in s.protection.iter().enumerate() {
                    p[i] |= *x;
                }
            }
        }
    }

    /// Whether `id` has protection from another quality of `source`, as `protected_from_but` checks
    /// each for the card's own.
    pub(super) fn w4cg6_protected(&self, id: ObjId, source: ObjId) -> bool {
        let s = self.obj(source);
        let cast_now = s.zone == Zone::Stack
            || (s.zone == Zone::Battlefield && s.was_cast && s.since_turn == self.turn && self.turn > 0);
        self.w4cg6_blood_cards(id).any(|d| {
            let of_type = |sub: Option<&'static str>| sub.is_some_and(|t| self.has_subtype(source, t));
            let walkers = d.protection_from_planeswalkers_and.is_some();
            d.protection_from_everything
                || (d.mana_ext.protection_from_spells_and_cast_this_turn && cast_now)
                || (d.mana_ext.pa_protection_from_instants && self.types_of(source).instant)
                || (walkers && self.types_of(source).planeswalker)
                || of_type(d.protection_from_planeswalkers_and)
                || of_type(d.protection_from_subtype)
        })
    }

    /// Whether `x` has "hexproof from" a quality of the spell or ability `item`.
    pub(super) fn w4cg6_hexproof_from(&self, x: ObjId, item: &StackItem) -> bool {
        if self.obj(x).controller == item.controller {
            return false;
        }
        let spell = matches!(item.kind, StackKind::Spell | StackKind::SpellCopy);
        let instant = spell && self.types_of(item.source).instant;
        self.w4cg6_blood_cards(x)
            .any(|d| (d.hexproof_from_instants && instant) || (d.gr_pc.hexproof_from_abilities && !spell))
    }

    // ---- Crafty Cutpurse

    /// Who creates a token that `p` would create.
    pub(super) fn w4cg6_token_player(&self, p: PlayerId) -> PlayerId {
        let mut waiting: Vec<PlayerId> = self
            .w4cg6
            .cutpurses
            .iter()
            .filter(|e| e.1 == self.turn && !self.has_left(e.0))
            .map(|e| e.0)
            .collect();
        let mut q = p;
        // Each applies once (CR 614.5), to a token an opponent would create by then.
        while let Some(i) = waiting.iter().position(|&c| self.opponents(q).any(|o| o == c)) {
            q = waiting.remove(i);
        }
        q
    }

    /// `move_to`: a token copy, made in its creator's hand, is about to enter. A copy of a permanent
    /// spell that becomes a token isn't created (CR 608.3f).
    pub(super) fn w4cg6_token_copy(&mut self, id: ObjId) {
        let o = self.obj(id);
        let p = o.owner;
        if !self.is_token(id) || o.zone != Zone::Hand || self.lpjn.not_created {
            return;
        }
        let q = self.w4cg6_token_player(p);
        if q == p {
            return;
        }
        self.players[p].hand.retain(|&x| x != id);
        self.players[q].hand.push(id);
        let o = self.obj_mut(id);
        o.owner = q;
        o.controller = q;
    }

    // ---- Thought Reflection

    /// Whether both "draw two cards instead" and an effect that must come after or before it would
    /// replace `p`'s next draw. (Dredge and Abundance are offered for the draw and, declined, for each
    /// of the two: nothing to ask.)
    pub(super) fn w4cg6_draw_asks(&self, p: PlayerId, draw_step: bool) -> bool {
        if !self.w3cn.plain_draw_two || self.w3cn_draws_waiting_exempt(p) {
            return false;
        }
        let has = |q: PlayerId, f: &dyn Fn(&CardDef) -> bool| {
            self.permanents(q)
                .any(|x| f(self.def_of(x)) && !self.lost_abilities(x))
        };
        if self.w3cn_doublers(p) == 0 {
            return false;
        }
        // Nothing to replace for a player who can't draw (CR 614.11b, 101.2).
        let barred = self.draws_this_turn[p] >= 1
            && self
                .opponents(p)
                .any(|q| has(q, &|d| d.opponents_draw_at_most_one));
        if barred {
            return false;
        }
        let first_of_step = draw_step
            && self.step == Step::Draw
            && self.active == p
            && self.lp_c.draw_step_first_turn != self.turn;
        let thief = !first_of_step
            && self.opponents(p).any(|q| {
                !self.lp_c.thief_chain.contains(&q)
                    && !self.players[q].lost
                    && has(q, &|d| d.mana_ext.steals_opponents_extra_draws)
            });
        thief
            || self
                .draw_damage_shields
                .iter()
                .any(|e| e.0 == p && e.4 == self.turn)
            || has(p, &|d| d.lp_pb.w4c_replace.draw_exiles_to_play > 0)
            || self.t9_out_of_the_tombs(p)
    }

    /// `draws_with_dredge`'s hook, before each draw: asks if it needs to (returns true).
    pub(super) fn w4cg6_ask_draw(
        &mut self,
        p: PlayerId,
        left: u32,
        more: &[(PlayerId, u32)],
        draw_step: bool,
    ) -> bool {
        if std::mem::take(&mut self.w4cg6.others_first) || self.has_left(p) {
            return false;
        }
        if !self.w4cg6_draw_asks(p, draw_step) {
            return false;
        }
        let source = self
            .permanents(p)
            .find(|&x| self.def_of(x).zones.w3c_n.draw_two_instead && !self.lost_abilities(x))
            .expect("w4cg6_draw_asks found one");
        self.w4cg6.draw = Some(DrawAsk {
            p,
            left,
            more: more.to_vec(),
            draw_step,
        });
        let why = LpPbWhy::W4cGaps6DrawTwoFirst;
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why,
            },
        );
        true
    }

    /// The player asked left the game: the draws of the players after them (game/w4c_bugs47.rs).
    pub(super) fn w4cg6_draws_left(&mut self) -> Vec<(PlayerId, u32)> {
        self.w4cg6.draw.take().map_or(Vec::new(), |d| d.more)
    }

    /// `Yes`: the draw is two draws (each of which another effect may replace). `No`: another effect
    /// replaces it first.
    pub(super) fn w4cg6_draw_answer(&mut self, a: Action) {
        let Some(d) = self.w4cg6.draw.take() else {
            return;
        };
        if a == Action::Yes && self.w4calms_draws_two(d.p, d.draw_step) {
            return self.after_draw_replacement(d.p, d.left, d.more, d.draw_step);
            // game/w4c_alms.rs
        }
        if self.t9.w4bugs2_running {
            // A draw from the queue goes back in front, and what already replaced it still counts
            // (CR 614.5).
            let n = if a == Action::Yes {
                self.w3cn_draws_split(d.p, d.draw_step)
            } else {
                self.w4cg6.others_first = true;
                1
            };
            for i in (0..n).rev() {
                self.w4calms_queue_again(d.p, d.draw_step && i == 0);
            }
            return self.after_draw_replacement(d.p, 1, Vec::new(), d.draw_step);
        }
        let mut draws = if a == Action::Yes {
            let n = self.w3cn_draws_split(d.p, d.draw_step);
            vec![(d.p, n), (d.p, d.left - 1)]
        } else {
            self.w4cg6.others_first = true;
            vec![(d.p, d.left)]
        };
        draws.extend(d.more);
        // This draw is replaced by those: one draw done, and they are the rest.
        self.after_draw_replacement(d.p, 1, draws, d.draw_step);
    }
}
