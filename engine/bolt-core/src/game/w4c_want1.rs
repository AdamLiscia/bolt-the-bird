//! Push 4 core, lane want1: Empower Jace with a count, "you may activate loyalty abilities of Jace
//! planeswalkers you control on any player's turn", a loyalty ability with an activation condition,
//! "until your next turn, whenever a creature attacks you or a planeswalker you control", behold a
//! Jace, the loyalty counters removed to activate an ability (Way of the Mind Sculptor), and
//! Chandra, Chill of Compliance's abilities.
//!
//! The only question asked is which of several Jace tokens gets the counters: `Decision::LpPbAsk`
//! with `LpPbWhy::W4cWant1Jace`. Every hook looks at state that only this lane's effects set, or at
//! [`W4cWant1Ext`], so a game without these cards runs as before.

use super::*;
use crate::effect::RestrictedManaUse;

/// Lane want1's effects ([`Effect::LaneW4cWant1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant1Effect {
    /// Empower Jace, first half: if you control no Jace token, create one (`def`). An effect of its
    /// own, so anything asked while creating it is answered before the counters are put.
    JaceIfNone {
        def: usize,
    },
    /// Empower Jace, second half: `n` loyalty counters on a Jace token you control, you choose which.
    /// `None`: the count `W3cAEffect::Keep` kept in this resolution.
    LoyaltyOnJace {
        n: Option<i32>,
    },
    /// "Until end of turn, you may activate loyalty abilities of Jace planeswalkers you control on any
    /// player's turn any time you could cast an instant."
    JacesAtInstantSpeed,
    /// "Until your next turn, whenever a creature attacks you or a planeswalker you control", the
    /// source's trigger `trigger` (its slot 0: the attacking creature).
    WheneverAttackedUntilYourNextTurn {
        trigger: usize,
    },
    /// "Exile all but the bottom card of each opponent's library."
    ExileOpponentsLibrariesButBottom,
    /// "Surveil 1. If you put a noncreature, nonland card into your graveyard this way, ...": this and
    /// then `SurveiledNoncreatureNonlandToHand`.
    SurveilWatched,
    SurveiledNoncreatureNonlandToHand,
    /// "Add {U}. Spend this mana only to cast a noncreature spell."
    BlueForNoncreatureSpell,
    /// "Tap target [permanent]. Put X stun counters on it."
    TapAndStunX(u8),
}

/// Lane want1's part of a card ([`crate::card::ManaExt::w4c_want1`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant1Ext {
    /// (loyalty ability, n): "Activate only if there are n or more loyalty counters among Jaces you
    /// control."
    pub needs_jace_loyalty: Option<(u8, i32)>,
    /// Its `ManaExt::behold_subtype` is "Jace", a planeswalker type: a changeling isn't one
    /// (Countersculpt).
    pub beholds_jace: bool,
}

/// "Until your next turn, whenever a creature attacks you or a planeswalker you control".
#[derive(Clone, Debug)]
struct Watch {
    you: PlayerId,
    source: ObjId,
    source_zcc: u32,
    trigger: usize,
    /// The ability as it was set up: the source may stop being that card (a copy that left).
    ability: Ability,
}

/// Lane want1's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant1State {
    /// Which Jace token gets the counters: (you, the tokens on offer, the counters).
    pick: Option<(PlayerId, Vec<ObjId>, i32)>,
    /// The turn in which each player may activate their Jaces at instant speed.
    jaces_turn: [u32; MAX_SEATS],
    watches: Vec<Watch>,
    /// The cards the surveil in progress put into the graveyard, as they are there. `None` when
    /// nobody asks.
    surveiled: Option<Vec<(ObjId, u32)>>,
}

impl Game {
    pub(super) fn w4cw1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant1Effect) {
        let p = item.controller;
        match e {
            W4cWant1Effect::JaceIfNone { def } => {
                if self.w4cw1_jace_tokens(p).is_empty() {
                    self.create_token(p, def);
                }
            }
            W4cWant1Effect::LoyaltyOnJace { n } => {
                let n = n.unwrap_or(self.w3ca.kept);
                let jaces = self.w4cw1_jace_tokens(p);
                match jaces.as_slice() {
                    [] => {}
                    &[jace] => self.w4cw1_loyalty(p, jace, n),
                    _ if n <= 0 => {}
                    _ => {
                        self.w4cw1.pick = Some((p, jaces, n));
                        let why = LpPbWhy::W4cWant1Jace;
                        self.ask(
                            p,
                            Decision::LpPbAsk {
                                source: item.source,
                                player: p,
                                why,
                            },
                        );
                    }
                }
            }
            W4cWant1Effect::JacesAtInstantSpeed => self.w4cw1.jaces_turn[p] = self.turn,
            W4cWant1Effect::WheneverAttackedUntilYourNextTurn { trigger } => {
                let kind = StackKind::Trigger(trigger);
                let source_zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                let ability = self.ability_of(&StackItem {
                    kind,
                    source_zcc: Some(source_zcc),
                    ..Game::casting(item.source, p)
                });
                let ability = ability.clone();
                self.w4cw1.watches.push(Watch {
                    you: p,
                    source: item.source,
                    source_zcc,
                    trigger,
                    ability,
                });
            }
            W4cWant1Effect::ExileOpponentsLibrariesButBottom => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                for q in opponents {
                    // A library's top is its end.
                    let all = self.players[q].library.iter().skip(1).rev().copied();
                    for c in all.collect::<Vec<_>>() {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            W4cWant1Effect::SurveilWatched => {
                self.w4cw1.surveiled = Some(Vec::new());
                self.run_effect(item, legal, Effect::Surveil { n: 1 });
            }
            W4cWant1Effect::SurveiledNoncreatureNonlandToHand => {
                for (c, zcc) in self.w4cw1.surveiled.take().unwrap_or_default() {
                    let t = self.def_of(c).types;
                    let there = self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc == zcc;
                    if there && !t.creature && !t.land {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W4cWant1Effect::BlueForNoncreatureSpell => {
                let blue = [false, true, false, false, false];
                self.add_restricted_mana(p, RestrictedManaUse::W4cWant1NoncreatureSpell, blue, 1);
            }
            W4cWant1Effect::TapAndStunX(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.become_tapped(id);
                let x = i32::from(item.x);
                if x > 0 && !self.cant_have_counters(id) {
                    // As a loyalty cost's counters (CR 614): Lae'zel, Doubling Season, Vorinclex.
                    let n = (x + self.s16_laezel_plus(p, id)) * self.doubling(self.obj(id).controller);
                    let n = self.vorinclex_scale(p, n);
                    if n > 0 {
                        self.obj_mut(id).stun += n;
                        self.counters_placed(p, n);
                        self.counter_put_on(id);
                    }
                }
            }
        }
    }

    /// The Jace tokens `p` controls: planeswalkers, as a Jace that isn't one has no Jace subtype.
    fn w4cw1_jace_tokens(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.is_token(x) && self.w4cw1_is_jace(x))
            .collect()
    }

    /// Whether permanent `x` is a Jace. Not `has_subtype`, which takes "Jace" for a creature type, so
    /// that every changeling would have it.
    fn w4cw1_is_jace(&self, x: ObjId) -> bool {
        self.types_of(x).planeswalker && self.def_of(x).subtypes.iter().any(|s| s == "Jace")
    }

    /// Whether `card`'s behold may choose permanent `x`, which has the subtype.
    pub(super) fn w4cw1_beheld_ok(&self, card: ObjId, x: ObjId) -> bool {
        !self.def_of(card).mana_ext.w4c_want1.beholds_jace || self.w4cw1_is_jace(x)
    }

    /// `p` paid `cost` loyalty (negative: counters removed) to activate a loyalty ability.
    pub(super) fn w4cw1_loyalty_paid(&mut self, p: PlayerId, cost: i32) {
        if cost <= -2 {
            self.fire(p, When::W4cWant1RemovedTwoLoyaltyToActivate, None);
        }
    }

    /// `p` puts `n` loyalty counters on `jace`.
    fn w4cw1_loyalty(&mut self, p: PlayerId, jace: ObjId, n: i32) {
        if n <= 0 || self.obj(jace).zone != Zone::Battlefield || self.cant_have_counters(jace) {
            return;
        }
        let n = (n + self.s16_laezel_plus(p, jace)) * self.doubling(self.obj(jace).controller);
        let n = self.vorinclex_scale(p, n);
        self.obj_mut(jace).loyalty += n;
        self.counters_placed(p, n);
        self.counter_put_on(jace);
    }

    /// `LpPbWhy::W4cWant1Jace`'s answers.
    pub(super) fn w4cw1_legal(&self) -> Vec<Action> {
        let pick = self.w4cw1.pick.as_ref();
        pick.map_or(Vec::new(), |k| k.1.iter().map(|&j| Action::Pick(j)).collect())
    }

    pub(super) fn w4cw1_decide(&mut self, a: Action) {
        if let (Some((p, _, n)), Action::Pick(jace)) = (self.w4cw1.pick.take(), a) {
            self.w4cw1_loyalty(p, jace, n);
        }
    }

    /// Whether `p` may activate loyalty abilities of their Jaces any time they could cast an instant.
    pub(super) fn w4cw1_jaces_any_time(&self, p: PlayerId) -> bool {
        self.turn > 0 && self.w4cw1.jaces_turn[p] == self.turn
    }

    /// Whether `id` is one of those Jaces.
    pub(super) fn w4cw1_any_time(&self, p: PlayerId, id: ObjId) -> bool {
        self.w4cw1_jaces_any_time(p) && self.w4cw1_is_jace(id)
    }

    /// Whether loyalty ability `n` of `id` meets its "Activate only if".
    pub(super) fn w4cw1_may_activate(&self, p: PlayerId, id: ObjId, n: usize) -> bool {
        match self.def_of(id).mana_ext.w4c_want1.needs_jace_loyalty {
            Some((k, least)) if usize::from(k) == n => {
                let jaces = self.permanents(p).filter(|&x| self.w4cw1_is_jace(x));
                jaces.map(|x| self.obj(x).loyalty).sum::<i32>() >= least
            }
            _ => true,
        }
    }

    /// A surveil put `card` where it is now.
    pub(super) fn w4cw1_surveiled(&mut self, card: ObjId) {
        let zcc = self.obj(card).zcc;
        if let Some(v) = self.w4cw1.surveiled.as_mut() {
            v.push((card, zcc));
        }
    }

    /// Attackers were just declared (CR 508.1).
    pub(super) fn w4cw1_attackers_declared(&mut self) {
        if self.w4cw1.watches.is_empty() {
            return;
        }
        let Some(combat) = self.combat.clone() else {
            return;
        };
        let attacks: Vec<(ObjId, PlayerId)> = if self.multi_combat_now() {
            combat.attacked.clone()
        } else {
            let q = self.defender();
            combat.attackers.iter().map(|&a| (a, q)).collect()
        };
        for w in self.w4cw1.watches.clone() {
            if self.has_left(w.you) {
                continue; // CR 800.4a
            }
            for &(a, q) in &attacks {
                // A battle is attacked too, but it's neither a player nor a planeswalker.
                let hit = match combat.at_planeswalker.iter().find(|e| e.0 == a) {
                    Some(&(_, at)) => self.obj(at).controller == w.you && self.types_of(at).planeswalker,
                    None => q == w.you,
                };
                if !hit {
                    continue;
                }
                let key = (w.source, w.source_zcc, w.trigger);
                self.trigger_snapshots.retain(|e| (e.0, e.1, e.2) != key);
                self.trigger_snapshots
                    .push((key.0, key.1, key.2, w.ability.clone()));
                let zcc = self.obj(a).zcc;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(w.trigger),
                    extra: Some(a),
                    targets: vec![Chosen::Object(a, zcc)],
                    source_zcc: Some(w.source_zcc),
                    ..Game::casting(w.source, w.you)
                });
            }
        }
    }

    /// `active`'s turn began: "until your next turn" is over.
    pub(super) fn w4cw1_turn_began(&mut self, active: PlayerId) {
        self.w4cw1.watches.retain(|w| w.you != active);
    }
}
