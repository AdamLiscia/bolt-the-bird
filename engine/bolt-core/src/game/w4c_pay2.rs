//! Cards push 4, core lane pay2: payments made as something resolves, mana with a restriction or a
//! rider of its own, mana that stays in a color chosen then, and morph costs with {X}.
//!
//! Built on lane mana's pool (game/w4c_mana.rs), whose [`W4cManaUse`] and [`W4cManaRider`] carry this
//! lane's restrictions and riders, on morph's special action, and on the counts of game/w3c_a.rs.
//!
//! Every question is `LpPbWhy::W4cPay2Pick` ([`W4cPay2Ask`]). Every hook is behind
//! [`W4cPay2State::on`], which only this lane's cards set ([`W4cPay2Ext::card`]).

use super::*;
use crate::effect::{W4cManaCount, W4cManaRider, W4cManaUse};

/// What a card of this lane has besides its triggers and effects (`ManaExt::w4c_pay2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cPay2Ext {
    /// Set on every card that uses a piece of this lane: turns the hooks on.
    pub card: bool,
    /// "Artifacts you control have '{T}: Add one mana of any color. Spend this mana only to cast an
    /// instant or sorcery spell.'" (Galazeth Prismari)
    pub artifacts_make_spell_mana: bool,
}

/// What this lane's restricted mana may pay for (`W4cManaUse::W4cPay2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Use {
    /// "only to cast a spell from your graveyard" (Lord of the Forsaken)
    SpellsFromYourGraveyard,
    /// "only to cast a noncreature spell" (Narset of the Ancient Way)
    NoncreatureSpells,
}

/// This lane's effects ([`Effect::LaneW4cPay2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Effect {
    /// "Add `n` mana of any one color" or "Add {U}, {R}, or {W}": the color is chosen as it
    /// resolves. `kept`: "Until end of turn, you don't lose this mana as steps and phases end."
    AddOneColor {
        of: [bool; 5],
        n: W4cManaCount,
        kept: bool,
        use_: Option<W4cManaUse>,
    },
    /// "Whenever this creature or equipped creature attacks, add an amount of [mana] equal to its
    /// power", kept until end of turn. `equipped`: the trigger is the equipped creature's, and the
    /// card has `W4cActcost2Ext::equipped_attacks`.
    AddKeptAttackersPower { mana: ManaSource, equipped: bool },
    /// "you may pay {X}. If you do, create X [tokens]. X can't be greater than the amount of life you
    /// lost this turn." (Mortarion, Daemon Primarch)
    MayPayXTokensLifeLost { def: usize },
    /// "you may discard a card", for `ReflexiveIfNonlandDiscarded`.
    MayDiscardNoted,
    /// "When you discard a nonland card this way": trigger `n` of the source, with the card's mana
    /// value as its amount (a reflexive trigger, CR 603.12).
    ReflexiveIfNonlandDiscarded(u8),
}

/// What `LpPbWhy::W4cPay2Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Ask {
    /// The color of the mana being added: `Mode(0..=4)`, WUBRG.
    Color,
    /// How much to pay for {X}: `Amount(x)`; 0 is not paying.
    PayX,
}

/// What the answer is for.
#[derive(Clone, Copy, Debug)]
enum Waiting {
    Color {
        of: [bool; 5],
        n: usize,
        kept: bool,
        use_: Option<W4cManaUse>,
        source: ObjId,
    },
    Tokens {
        max: u8,
        def: usize,
    },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cPay2State {
    /// A card of this lane is in the game (never cleared).
    pub on: bool,
    /// One of them is a Galazeth Prismari.
    pub artifacts: bool,
    waiting: Option<Waiting>,
}

/// `Action::Activate(artifact, W4C_PAY2_ARTIFACT_MANA)`: Galazeth Prismari's granted mana ability.
pub const W4C_PAY2_ARTIFACT_MANA: usize = 211;

impl Game {
    /// Turns the hooks on for a card of this lane (`Game::note_def_gates`).
    pub(super) fn w4c_pay2_note_def(&mut self, def: usize) {
        let x = self.defs[def].mana_ext.w4c_pay2;
        if x.card {
            self.w4c_pay2.on = true;
            self.w4c_pay2.artifacts |= x.artifacts_make_spell_mana;
            self.w4cmana.on = true; // its mana lies in that lane's pool
        }
    }

    // ---- restrictions and riders ----

    /// Whether `p`'s mana with this restriction may pay for `spell` (CR 106.6).
    pub(super) fn w4c_pay2_may_pay(&self, p: PlayerId, use_: W4cPay2Use, spell: PayFor) -> bool {
        let (PayFor::Spell(c) | PayFor::OmenSpell(c)) = spell else {
            return false;
        };
        match use_ {
            W4cPay2Use::SpellsFromYourGraveyard => {
                let o = self.obj(c);
                o.owner == p && (o.zone == Zone::Graveyard || (o.zone == Zone::Stack && o.graveyard_origin))
            }
            // An Omen, Adventure or Room half is never a creature spell.
            W4cPay2Use::NoncreatureSpells => {
                matches!(spell, PayFor::OmenSpell(_)) || !self.types_of(c).creature
            }
        }
    }

    /// "If this mana is spent to cast a creature spell, that creature enters with an additional +1/+1
    /// counter on it": one mana was, on `c`.
    pub(super) fn w4c_pay2_counter_rider(&mut self, c: ObjId) {
        let zcc = self.obj(c).zcc + 1; // the permanent it becomes
        self.spell_enters_with_counters.push((c, zcc, 1));
    }

    // ---- Galazeth Prismari ----

    fn w4c_pay2_artifact_has_mana(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.types_of(id).artifact
            && !self.lost_abilities(id)
            && self.permanents(o.controller).any(|x| {
                self.def_of(x).mana_ext.w4c_pay2.artifacts_make_spell_mana && !self.lost_abilities(x)
            })
    }

    /// The `W4C_PAY2_ARTIFACT_MANA` abilities `p` may activate now.
    pub(super) fn w4c_pay2_artifact_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.w4c_pay2.artifacts {
            return;
        }
        v.extend(
            self.permanents(p)
                .filter(|&x| {
                    self.w4c_pay2_artifact_has_mana(x) && self.can_tap(x) && !self.activation_stopped(x)
                })
                .map(|x| Action::Activate(x, W4C_PAY2_ARTIFACT_MANA)),
        );
    }

    /// Whether `Activate(id, n)` is the granted ability.
    pub(super) fn w4c_pay2_is_artifact_mana(&self, id: ObjId, n: usize) -> bool {
        n == W4C_PAY2_ARTIFACT_MANA && self.w4c_pay2.artifacts && self.w4c_pay2_artifact_has_mana(id)
    }

    /// Activates it (a mana ability: no stack, CR 605.3a).
    pub(super) fn w4c_pay2_tap_artifact(&mut self, p: PlayerId, id: ObjId) {
        self.passes = 0;
        let n = self.w4cmana_times(p, id, 1); // Mana Reflection
        let unit = w4c_mana::W4cManaUnit {
            player: p,
            mana: ManaSource::of(&crate::Color::ALL),
            use_: Some(W4cManaUse::InstantSorceryOrSubtypeSpells(&[])),
            rider: None,
            source: id,
        };
        self.become_tapped(id);
        self.w4cmana.pool.extend(std::iter::repeat_n(unit, n));
        if self.types_of(id).land {
            // An artifact land: what happens when a land is tapped for mana.
            if self.w4cmana.auras {
                self.w4cmana_tap_extras(p, id, &mut Vec::new());
            }
            self.land_tapped_for_mana(p, id);
        }
        self.fire_source(id, When::TappedForMana);
        self.fire_opponent_taps_artifact_for_mana(id);
        self.give_priority(p);
    }

    // ---- morph ----

    /// A land card with morph or disguise in hand may be cast face down for {3} (CR 702.37c), a
    /// creature spell with no mana cost of its own.
    pub(super) fn w4c_pay2_land_morph(&self, p: PlayerId, c: ObjId, timing: bool, v: &mut Vec<Action>) {
        let d = self.def_of(c);
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        if self.obj(c).zone == Zone::Hand
            && d.types.land
            && d.morph.is_some()
            && (timing || self.flash_all(p))
            && !self.cant_cast_now(p)
            && !self.lppd_cant_cast_creatures(p)
            && self.mode_affordable(p, c, mode)
        {
            v.push(Action::CastAlternative(c));
        }
    }

    /// The action number of `id`'s morph cost with {X}. `ActivateX { n: 0 }` is the mana cost of what
    /// lane facedown manifested.
    fn w4c_pay2_morph_n(&self, id: ObjId) -> usize {
        usize::from(self.w4cfd_turns_up(id))
    }

    /// Face-down permanents with {X} in their morph cost (Bane of the Living): one action for each X
    /// that can be paid (CR 702.37f).
    pub(super) fn w4c_pay2_turn_up_options(&self, p: PlayerId, v: &mut Vec<Action>) {
        for id in self.permanents(p) {
            let o = self.obj(id);
            let Some(cost) = self.defs[o.def].morph else {
                continue;
            };
            if !o.face_down || cost.x == 0 || self.lppa.forests.contains(&id) {
                continue;
            }
            let n = self.w4c_pay2_morph_n(id);
            v.extend(
                (0..=self.cast_x_max(p))
                    .take_while(|&x| self.can_pay_for(p, &cost.with_x(x), None, PayFor::Ability(id)))
                    .map(|x| Action::ActivateX {
                        id,
                        n,
                        victim: None,
                        x,
                    }),
            );
        }
    }

    /// Whether `ActivateX { id, n }` pays a morph cost with {X}.
    pub(super) fn w4c_pay2_turns_up(&self, id: ObjId, n: usize) -> bool {
        let o = self.obj(id);
        self.w4c_pay2.on
            && o.face_down
            && self.defs[o.def].morph.is_some_and(|c| c.x > 0)
            && n == self.w4c_pay2_morph_n(id)
    }

    /// The special action: pays the morph cost with this X and turns `id` face up. Its own "when this
    /// creature is turned face up" abilities know X (CR 107.3k).
    pub(super) fn w4c_pay2_turn_up(&mut self, p: PlayerId, id: ObjId, x: u8) {
        let cost = self.defs[self.obj(id).def].morph.expect("a morph cost").with_x(x);
        self.pay_mana_for(p, &cost, None, PayFor::Ability(id));
        self.obj_mut(id).face_down = false;
        self.resync_static_source(id);
        if self.w4cfd.on {
            self.w4cfd_turning_up(id, true); // megamorph
        }
        let before = self.triggered.len();
        self.turned_face_up(id);
        for t in &mut self.triggered[before..] {
            t.x = x;
        }
        if self.w4cfd.on {
            self.w4cfd_turned_up(id, p);
        }
        self.passes = 0;
        self.give_priority(p);
    }

    // ---- effects ----

    fn w4c_pay2_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cPay2Ask, waiting: Waiting) {
        self.w4c_pay2.waiting = Some(waiting);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cPay2Pick(ask),
            },
        );
    }

    pub(super) fn w4c_pay2_effect(&mut self, item: &StackItem, e: W4cPay2Effect) {
        let (p, source) = (item.controller, item.source);
        match e {
            W4cPay2Effect::AddOneColor { of, n, kept, use_ } => {
                let n = self.w4cmana_count(item, n);
                if n > 0 {
                    let waiting = Waiting::Color {
                        of,
                        n,
                        kept,
                        use_,
                        source,
                    };
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::Color, waiting);
                }
            }
            W4cPay2Effect::AddKeptAttackersPower { mana, equipped } => {
                let attacker = if equipped {
                    self.w4ca2_bearer(source)
                } else {
                    let left = item.source_zcc.filter(|&z| z != self.obj(source).zcc);
                    Some((source, left.unwrap_or(self.obj(source).zcc)))
                };
                if let Some((c, zcc)) = attacker {
                    let o = self.obj(c);
                    let power = if o.zone == Zone::Battlefield && o.zcc == zcc {
                        self.power(c)
                    } else {
                        o.last_power // as it last existed there (CR 608.2h)
                    };
                    self.w4cmana_add_kept(p, mana, power.max(0) as u32);
                }
            }
            W4cPay2Effect::MayPayXTokensLifeLost { def } => {
                let max = self.life_lost_now(p).clamp(0, 60) as u8;
                if max > 0 && self.can_pay(p, &generic(1), None) {
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::PayX, Waiting::Tokens { max, def });
                }
            }
            W4cPay2Effect::MayDiscardNoted => {
                self.t8.last_discarded = None;
                if !self.players[p].hand.is_empty() {
                    let d = Decision::Discard {
                        left: 1,
                        optional: true,
                        then_draw: 0,
                    };
                    self.ask(p, d);
                }
            }
            W4cPay2Effect::ReflexiveIfNonlandDiscarded(n) => {
                let Some(c) = self.t8.last_discarded.take() else {
                    return;
                };
                if self.obj(c).owner == p && !self.def_of(c).types.land {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n as usize),
                        amount: self.def_of(c).cost.mana_value() as i32,
                        ..Game::casting(source, p)
                    });
                }
            }
        }
    }

    /// `LpPbWhy::W4cPay2Pick`'s answers.
    pub(super) fn w4c_pay2_legal(&self, p: PlayerId) -> Vec<Action> {
        match self.w4c_pay2.waiting {
            Some(Waiting::Color { of, .. }) => {
                (0..5u8).filter(|&k| of[k as usize]).map(Action::Mode).collect()
            }
            Some(Waiting::Tokens { max, .. }) => (0..=max)
                .take_while(|&x| x == 0 || self.can_pay(p, &generic(x), None))
                .map(Action::Amount)
                .collect(),
            None => vec![Action::No],
        }
    }

    pub(super) fn w4c_pay2_decide(&mut self, p: PlayerId, a: Action) {
        match (self.w4c_pay2.waiting.take(), a) {
            (
                Some(Waiting::Color {
                    n,
                    kept,
                    use_,
                    source,
                    ..
                }),
                Action::Mode(k),
            ) => {
                let mana = ManaSource::of(&[crate::Color::ALL[k as usize]]);
                if kept {
                    self.w4cmana_add_kept(p, mana, n as u32);
                } else if use_.is_some() {
                    let unit = w4c_mana::W4cManaUnit {
                        player: p,
                        mana,
                        use_,
                        rider: None::<W4cManaRider>,
                        source,
                    };
                    self.w4cmana.pool.extend(std::iter::repeat_n(unit, n));
                } else {
                    self.players[p].pool.extend(std::iter::repeat_n(mana, n));
                }
            }
            (Some(Waiting::Tokens { def, .. }), Action::Amount(x)) if x > 0 => {
                self.pay_mana(p, &generic(x), None);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::CreateToken {
                        who: Who::You,
                        def,
                        n: x,
                    });
                }
            }
            _ => {}
        }
    }
}

fn generic(n: u8) -> ManaCost {
    ManaCost {
        generic: n,
        ..ManaCost::default()
    }
}
