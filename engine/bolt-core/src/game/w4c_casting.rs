//! Push 4, lane casting: casting, equipping and activating at another time, extra loyalty
//! activations, and spells that exile themselves with time counters. Every hook elsewhere sits behind
//! [`W4cCastingState::on`], set once a card with a [`W4cCastingExt`] piece is in the game, or behind
//! one of this lane's own effects, so other games run exactly as before.
//!
//! - Flash permissions ([`W4cCastingFlash`]): which spells, whose, and while what holds (Raff
//!   Capashen, Quick Sliver, Shimmer Myr). [`Game::w4casting_flash`] is asked wherever the engine
//!   checks a card's timing. Only the spell as it would be cast counts: a back face or an Adventure
//!   half by its own types, a face-down spell as a creature spell with no others, a bestowed one as an
//!   Aura and not a creature (CR 702.103d). It gives nothing to a player who can't cast spells now.
//! - Instant-speed equip (Leonin Shikari).
//! - When a card can be suspended, for every card with suspend: whenever its owner could begin to cast
//!   it from hand, "can't" effects and every flash source included (CR 702.62a, 702.62c).
//! - Desert: an ability for the end of combat step only, and its "attacking creature": creatures stay
//!   in combat until that step ends (CR 511.3), but `Game::combat` is dropped as it begins, so the
//!   attackers are noted here first.
//! - The Chain Veil: more loyalty activations this turn for each planeswalker a player controls,
//!   ones that arrive later included (its ruling), and which turn each player last activated one.
//! - Daretti's emblem: a trigger that sets up a delayed trigger for the next end step (CR 603.7).
//! - Exiling with time counters: the resolving spell itself (Inspiring Refrain) or a target card
//!   (Doom's Time Platform). The upkeep step's existing suspend code does the rest (CR 702.62).

use super::*;

/// Which spells a [`W4cCastingFlash`] is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCastingSpells {
    Any,
    /// Artifacts, legendaries and Sagas (CR 700.6).
    Historic,
    Artifact,
    Creature,
    Noncreature,
    Subtype(&'static str),
}

/// When a [`W4cCastingFlash`] applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCastingWhile {
    Always,
    SourceTapped,
    /// "As long as an opponent has cast a spell this turn".
    OpponentCastThisTurn,
    PowerEven,
    PowerOdd,
    /// "During each opponent's end step".
    OpponentsEndStep,
}

/// "You may cast [spells] as though they had flash."
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCastingFlash {
    pub spells: W4cCastingSpells,
    /// "Any player may cast ..."
    pub any_player: bool,
    pub while_: W4cCastingWhile,
}

impl W4cCastingFlash {
    pub const fn yours(spells: W4cCastingSpells) -> W4cCastingFlash {
        W4cCastingFlash {
            spells,
            any_player: false,
            while_: W4cCastingWhile::Always,
        }
    }
}

/// A card's lane casting pieces (`ManaExt::w4c_casting`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCastingExt {
    pub flash: Vec<W4cCastingFlash>,
    /// "You may cast this spell as though it had flash if you control a [subtype]."
    pub own_flash_if_you_control: Option<&'static str>,
    /// "You may activate equip abilities any time you could cast an instant."
    pub equip_any_time: bool,
    /// The activated ability with this index: "Activate only during the end of combat step."
    pub end_of_combat_ability: Option<usize>,
    /// The card asks whether you activated a loyalty ability this turn.
    pub asks_loyalty: bool,
    /// Daretti: the `When::Never` trigger that returns the emblem's card at the next end step.
    pub end_step_return: Option<usize>,
}

/// Lane casting's effects ([`Effect::LaneW4cCasting`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCastingEffect {
    /// "Exile [this spell] with N time counters on it." Nothing for a copy.
    ExileThisSpellWithTimeCounters(u8),
    /// "Exile target card with N time counters on it. If it doesn't have suspend, it gains suspend."
    ExileSlotWithTimeCounters { slot: u8, n: u8 },
    /// "Destroy target creature. [Its controller] loses life ...": its controller just before.
    DestroyThenItsControllerLoses { slot: u8, life: W4cCastingLoss },
    /// "For each planeswalker you control, you may activate one of its loyalty abilities once this
    /// turn as though none of its loyalty abilities have been activated this turn."
    MoreLoyaltyThisTurn,
    /// "Sacrifice an artifact. If you do, [the rest]." The player picks which.
    SacrificeArtifactIfYouDo,
    /// "Return that card to the battlefield at the beginning of the next end step."
    ReturnThatCardNextEndStep,
    /// That delayed trigger's own effect.
    ReturnThatCardNow,
}

/// How much life [`W4cCastingEffect::DestroyThenItsControllerLoses`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCastingLoss {
    Fixed(i32),
    ItsPowerPlusToughness,
}

/// Lane casting's intervening "if" clauses ([`crate::effect::Condition::W4cCasting`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCastingIf {
    /// "If you didn't activate a loyalty ability of a planeswalker this turn".
    NoLoyaltyAbilityThisTurn,
}

/// Lane casting's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCastingState {
    /// A card with a [`W4cCastingExt`] piece is, or was, in the game.
    pub on: bool,
    /// The creatures attacking as the end of combat step began: (creature, zcc, controller).
    pub end_attackers: Vec<(ObjId, u32, PlayerId)>,
    /// (turn, more loyalty activations that turn for each planeswalker this player controls).
    pub more_loyalty: Seats<(u32, u32)>,
    /// The turn each player last activated a planeswalker's loyalty ability (0: never).
    pub loyalty_turn: Seats<u32>,
    /// Daretti's delayed triggers: (card, its zcc in the graveyard, whose, the Daretti).
    pub end_returns: Vec<(ObjId, u32, PlayerId, ObjId)>,
}

/// The characteristics of a spell that a flash permission asks about.
struct Look<'a> {
    creature: bool,
    artifact: bool,
    historic: bool,
    has: &'a dyn Fn(&str) -> bool,
}

/// A spell that is only an instant or sorcery: an Adventure or Omen half.
const HALF: Look<'static> = Look {
    creature: false,
    artifact: false,
    historic: false,
    has: &|_| false,
};

/// A bestowed spell's subtypes: it's an Aura, and has lost its creature types (CR 702.103b, 205.1a).
fn aura_only(s: &str) -> bool {
    s == "Aura"
}

/// A face-down spell: a creature spell with no name, types or subtypes (CR 708.2a).
const FACE_DOWN: Look<'static> = Look {
    creature: true,
    ..HALF
};

impl Game {
    pub(super) fn w4casting_note_def(&mut self, def: usize) {
        if self.w4casting.on {
            return;
        }
        let d = &self.defs[def];
        let none = W4cCastingExt::default();
        self.w4casting.on =
            d.mana_ext.w4c_casting != none || d.back.as_ref().is_some_and(|b| b.mana_ext.w4c_casting != none);
    }

    // ---- timing ----

    fn w4casting_flash_as(&self, p: PlayerId, l: &Look) -> bool {
        let allowed = self.battlefield.iter().any(|&x| {
            let flash = &self.def_of(x).mana_ext.w4c_casting.flash;
            if flash.is_empty() || self.lost_abilities(x) {
                return false;
            }
            let c = self.obj(x).controller;
            flash.iter().any(|f| {
                (f.any_player || c == p)
                    && match f.spells {
                        W4cCastingSpells::Any => true,
                        W4cCastingSpells::Historic => l.historic,
                        W4cCastingSpells::Artifact => l.artifact,
                        W4cCastingSpells::Creature => l.creature,
                        W4cCastingSpells::Noncreature => !l.creature,
                        W4cCastingSpells::Subtype(s) => (l.has)(s),
                    }
                    && match f.while_ {
                        W4cCastingWhile::Always => true,
                        W4cCastingWhile::SourceTapped => self.obj(x).tapped,
                        W4cCastingWhile::OpponentCastThisTurn => {
                            self.opponents(c).any(|q| self.spells_cast[q] > 0)
                        }
                        W4cCastingWhile::PowerEven => self.power(x) % 2 == 0,
                        W4cCastingWhile::PowerOdd => self.power(x) % 2 != 0,
                        W4cCastingWhile::OpponentsEndStep => self.step == Step::End && self.active != c,
                    }
            })
        });
        allowed && !self.cant_cast_now(p) // CR 101.2: "can't" wins (Tidal Barracuda has both)
    }

    /// Whether `p` may cast the card `c`, face up and as its front, as though it had flash.
    pub(super) fn w4casting_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let t = self.types_of(c);
        let own = self.def_of(c).mana_ext.w4c_casting.own_flash_if_you_control;
        self.w4casting_flash_as(
            p,
            &Look {
                creature: t.creature,
                artifact: t.artifact,
                historic: self.lppc_historic(c),
                has: &|s| self.has_subtype(c, s),
            },
        ) || (own.is_some_and(|s| self.permanents(p).any(|x| self.has_subtype(x, s)))
            && !self.cant_cast_now(p))
    }

    /// `w4casting_flash` for `c`'s back face (a modal double-faced card's, or disturb).
    pub(super) fn w4casting_back_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let Some(b) = self.defs[self.obj(c).def].back.as_ref() else {
            return false;
        };
        let sub = |s: &str| b.subtypes.iter().any(|t| t == s);
        self.w4casting_flash_as(
            p,
            &Look {
                creature: b.types.creature,
                artifact: b.types.artifact,
                historic: b.types.artifact || b.types.legendary || sub("Saga"),
                has: &|s| sub(s) || (b.changeling && !NONCREATURE_SUBTYPES.contains(&s)),
            },
        )
    }

    /// `w4casting_flash` for an instant or sorcery half (Adventure, Omen, a prepared spell).
    pub(super) fn w4casting_half_flash(&self, p: PlayerId) -> bool {
        self.w4casting_flash_as(p, &HALF)
    }

    /// The spell `c` would be, cast for its alternative cost, if that changes what it is (face down
    /// or bestowed): whether a permission covers that spell. `None`: it's the spell the card is.
    fn w4casting_changed_flash(&self, p: PlayerId, c: ObjId) -> Option<bool> {
        let d = self.def_of(c);
        if d.morph.is_some() {
            return Some(self.w4casting_flash_as(p, &FACE_DOWN));
        }
        // CR 702.103d: "only its characteristics as modified by the bestow ability are evaluated".
        d.mana_ext.bestow.then(|| {
            let bestowed = Look {
                creature: false,
                artifact: d.types.artifact,
                historic: d.types.artifact || d.types.legendary,
                has: &aura_only,
            };
            self.w4casting_flash_as(p, &bestowed)
        })
    }

    /// Whether some way to cast `c` has its timing from this lane's permissions; `w4casting_way_ok`
    /// then says which.
    pub(super) fn w4casting_some_way(&self, p: PlayerId, c: ObjId) -> bool {
        self.w4casting_flash(p, c) || self.w4casting_changed_flash(p, c) == Some(true)
    }

    /// Whether this lane's permissions cover `c` cast in `mode`.
    pub(super) fn w4casting_way_ok(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let changed = mode.alt.then(|| self.w4casting_changed_flash(p, c)).flatten();
        changed.unwrap_or_else(|| self.w4casting_flash(p, c))
    }

    /// Whether `p` may suspend `id` with `a` now, or `None` if `a` isn't suspend: only while they could
    /// begin to cast the card from their hand (CR 702.62a), without looking at its cost or targets.
    pub(super) fn w4casting_may_suspend(&self, p: PlayerId, id: ObjId, a: &Activated) -> Option<bool> {
        let suspend = |e: &Effect| matches!(e, Effect::SuspendSource(_));
        (a.plot && a.ability.effects.iter().any(suspend))
            .then(|| !self.w4casting_cast_stopped(p, id) && self.w4casting_cast_timing(p, id))
    }

    /// An effect says `p` can't cast the card `c` now (CR 702.62c). The checks `Game::priority_actions`
    /// and `Game::cast_modes_base` make for a card cast as its front, X being 0.
    fn w4casting_cast_stopped(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let t = d.types;
        let mv = d.cost.mana_value();
        let theirs = |f: fn(&CardDef) -> bool| {
            self.opponents_permanents(p)
                .any(|x| f(self.def_of(x)) && !self.lost_abilities(x))
        };
        let lands = || self.permanents(p).filter(|&x| self.types_of(x).land).count();
        let teeg = || {
            let mut all = self.battlefield.iter();
            all.any(|&x| self.def_of(x).teeg_lock && !self.lost_abilities(x))
        };
        self.cant_cast_now(p)
            || self.cast_zone_blocked(p, self.obj(c).zone)
            || self.lppb_spell_locked(p, c)
            || self.legendary_sorcery_blocked(p, c)
            || self.creature_walker_spell_locked(c)
            || self.grpc_cast_locked(p, Action::Cast(c))
            || self.lppd_prelate_forbids(c, 0)
            || (mv.is_multiple_of(2) && self.even_locked(p))
            || self.lpx_mv_locked(p, mv)
            || (t.creature && self.lppd_cant_cast_creatures(p))
            || (!t.artifact && self.lpgu_nonartifact_locked(p))
            || (self.lppa.nonphyrexian_cast_turn[p] == self.turn && self.lppa_nonphyrexian_locked(c))
            || (!t.creature
                && (self.g9_cant_cast_noncreature(p)
                    || self.lpc_noncreature_locked(p)
                    || ((mv >= 4 || d.cost.x > 0) && teeg())
                    || (theirs(|x| x.opponents_noncreature_mv_at_most_lands) && mv as usize > lands())))
    }

    /// Whether `p` has the timing to cast the card `c` as its front now. The same list as in
    /// `Game::priority_actions`, kept in step with it.
    fn w4casting_cast_timing(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let t = d.types;
        let flash_sd = || {
            self.permanents(p)
                .any(|x| self.def_of(x).flash_sorceries_and_dragons)
        };
        let colorless = || {
            self.permanents(p)
                .any(|x| self.def_of(x).mana_ext.colorless_spells_flash && !self.lost_abilities(x))
        };
        (p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty())
            || t.instant
            || d.keywords.has(Keywords::FLASH)
            || self.flash_all(p)
            || (!d.colors.iter().any(|&k| k) && colorless())
            || ((t.sorcery || d.subtypes.iter().any(|s| s == "Dragon")) && flash_sd())
            || (t.sorcery && self.s13_sorcery_flash(p))
            || self.colorless_or_artifact_flash(p, c)
            || self.lps_flash(p, c)
            || (self.grpc.on && (self.grpc11_flash(p, c) || self.grpc_flash(c)))
            || (!t.creature && self.lppd_noncreature_flash(p))
            || (!self.lppa.watch.is_empty() && self.lppa_flash(p, c))
            || (self.lppd.seen2 & lp_pd::SEEN2_GANDALF != 0 && self.lppd_gandalf_flash(p, c))
            || (d.lp_pd.flash_if_graveyard_mana_values > 0
                && self.lppd_graveyard_mana_values(p) >= d.lp_pd.flash_if_graveyard_mana_values)
            || (self.lppb.g9.flash_seen && self.g9_flash(p, c))
            || (self.grpd.on && self.grpd12_flash(p, c))
            || (self.w4casting.on && self.w4casting_flash(p, c))
    }

    /// Ability `a` of `id`, written "only as a sorcery", may be activated by `p` at instant speed: an
    /// equip ability with Leonin Shikari.
    pub(super) fn w4casting_any_time(&self, p: PlayerId, id: ObjId, a: &Activated) -> bool {
        // "Equip commander" is an equip ability too (CR 702.6e; lane P asks which commander).
        let commander = Effect::Subsystem(crate::effect::SubsystemEffect::AttachToYourCommander);
        (self.lpf_is_equip(id, a) || a.ability.effects.contains(&commander))
            && self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.w4c_casting.equip_any_time && !self.lost_abilities(x))
    }

    /// Ability `n` of `id` can't be activated in this step (Desert).
    pub(super) fn w4casting_wrong_step(&self, id: ObjId, n: usize) -> bool {
        self.def_of(id).mana_ext.w4c_casting.end_of_combat_ability == Some(n) && self.step != Step::EndCombat
    }

    /// The end of combat step begins, before `Game::combat` is dropped.
    pub(super) fn w4casting_note_attackers(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        self.w4casting.end_attackers = attackers
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Battlefield)
            .map(|c| (c, self.obj(c).zcc, self.obj(c).controller))
            .collect();
    }

    /// `id` is removed from combat (CR 506.4), perhaps during the end of combat step.
    pub(super) fn w4casting_left_combat(&mut self, id: ObjId) {
        self.w4casting.end_attackers.retain(|e| e.0 != id);
    }

    /// `Filter::w4casting_attacking`: `id` is attacking, the end of combat step included.
    pub(super) fn w4casting_is_attacking(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
            || (self.step == Step::EndCombat
                && self.w4casting.end_attackers.contains(&(id, o.zcc, o.controller)))
    }

    // ---- loyalty ----

    /// `id`'s controller is activating one of its loyalty abilities.
    pub(super) fn w4casting_loyalty_activated(&mut self, id: ObjId) {
        if self.types_of(id).planeswalker {
            let p = self.obj(id).controller;
            self.w4casting.loyalty_turn[p] = self.turn;
        }
    }

    /// The Chain Veil: whether `id`, activated this turn already, may be activated again: once (or
    /// twice, Oath of Teferi) and once more for each time a Veil's ability resolved this turn.
    pub(super) fn w4casting_loyalty_left(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        let (turn, more) = self.w4casting.more_loyalty[p];
        if turn != self.turn || more == 0 {
            return false;
        }
        let twice = self
            .permanents(p)
            .any(|x| self.def_of(x).loyalty_twice_each_turn && !self.lost_abilities(x));
        let zcc = self.obj(id).zcc;
        let used = self
            .loyalty_uses
            .iter()
            .find(|e| e.0 == id && e.1 == zcc && e.2 == turn)
            .map_or(1, |e| u32::from(e.3));
        used < more.saturating_add(if twice { 2 } else { 1 })
    }

    pub(super) fn w4casting_condition(&self, c: W4cCastingIf, p: PlayerId) -> bool {
        match c {
            W4cCastingIf::NoLoyaltyAbilityThisTurn => self.w4casting.loyalty_turn[p] != self.turn,
        }
    }

    // ---- Daretti's emblem ----

    /// The artifact `id` was put into a graveyard from the battlefield: its owner's emblems trigger,
    /// about the card as it is there (`extra`, its zcc in `amount`).
    pub(super) fn w4casting_artifact_died(&mut self, id: ObjId) {
        let o = self.obj(id);
        if o.zone != Zone::Graveyard {
            return;
        }
        let (owner, zcc) = (o.owner, o.zcc);
        for (q, kind, card) in self.emblems.clone() {
            if let EmblemKind::W4cCastingYourArtifactDied { trigger } = kind {
                if q == owner {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        extra: Some(id),
                        amount: zcc as i32,
                        ..Game::casting(card, q)
                    });
                }
            }
        }
    }

    /// The end step begins: Daretti's delayed triggers (CR 603.7).
    pub(super) fn w4casting_end_step(&mut self) {
        for (card, zcc, p, source) in std::mem::take(&mut self.w4casting.end_returns) {
            let n = self.defs[self.obj(source).def]
                .mana_ext
                .w4c_casting
                .end_step_return;
            if let (Some(n), false) = (n, self.has_left(p)) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    amount: zcc as i32,
                    ..Game::casting(source, p)
                });
            }
        }
    }

    // ---- effects ----

    fn w4casting_exile_with_time(&mut self, id: ObjId, n: u8) {
        self.move_to(id, Zone::Exile);
        if self.obj(id).zone == Zone::Exile {
            // Time counters on a card in exile make it suspended (CR 702.62b).
            self.obj_mut(id).time_counters = n;
        }
    }

    pub(super) fn w4casting_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCastingEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W4cCastingEffect::ExileThisSpellWithTimeCounters(n) => {
                // A copy's `source` is the original card: it exiles nothing.
                if item.kind == StackKind::Spell && self.obj(src).zone == Zone::Stack {
                    self.w4casting_exile_with_time(src, n);
                }
            }
            W4cCastingEffect::ExileSlotWithTimeCounters { slot, n } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.w4casting_exile_with_time(id, n);
                }
            }
            W4cCastingEffect::DestroyThenItsControllerLoses { slot, life } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(id).controller;
                let n = match life {
                    W4cCastingLoss::Fixed(n) => n,
                    W4cCastingLoss::ItsPowerPlusToughness => self.power(id) + self.toughness(id),
                };
                self.destroy(id);
                if n > 0 {
                    self.lose_life(q, n);
                }
            }
            W4cCastingEffect::MoreLoyaltyThisTurn => {
                let turn = self.turn;
                let e = &mut self.w4casting.more_loyalty[p];
                *e = (turn, if e.0 == turn { e.1.saturating_add(1) } else { 1 });
            }
            W4cCastingEffect::SacrificeArtifactIfYouDo => {
                let cards: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| self.types_of(x).artifact && !self.cant_be_sacrificed(x))
                    .collect();
                match cards[..] {
                    [] => {
                        if let Some(r) = self.resolving.as_mut() {
                            r.remaining.clear();
                        }
                    }
                    [only] => {
                        self.move_to(only, Zone::Graveyard);
                        self.sacrificed(only, p);
                    }
                    _ => self.ask(p, Decision::SacrificeOneOf { cards }),
                }
            }
            W4cCastingEffect::ReturnThatCardNextEndStep => {
                if let Some(card) = item.extra {
                    self.w4casting
                        .end_returns
                        .push((card, item.amount as u32, p, src));
                }
            }
            W4cCastingEffect::ReturnThatCardNow => {
                if let Some(card) = item.extra {
                    let o = self.obj(card);
                    if o.zone == Zone::Graveyard && o.zcc == item.amount as u32 && !self.is_token(card) {
                        self.move_to_under(card, p);
                    }
                }
            }
        }
    }
}
