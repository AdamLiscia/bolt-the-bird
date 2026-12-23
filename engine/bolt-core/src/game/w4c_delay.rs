//! Push 4 core, lane delay: delayed triggered abilities (CR 603.7) that know what they're about.
//!
//! A resolving spell or ability sets one up with [`W4cDelayEffect::DelayedTrigger`]: what to wait for
//! ([`W4cDelayWhen`]), for how long ([`W4cDelayUntil`]) and which of the source's `When::Never`
//! triggers goes on the stack. That trigger is controlled by whoever controlled the spell or ability
//! that made it (CR 603.7d, 603.7e), wherever the source is by then, and it comes with:
//! - `StackItem::extra`: the creature (or, for "when you next cast a spell", that spell);
//! - slot 0, if its first filter is `triggering`: that creature as the object it is now, or the card
//!   it became as it died. The slot is illegal once that object is gone (CR 400.7), so a card that
//!   left the graveyard isn't found, and a token never is;
//! - `StackItem::about`: the player dealt damage, or the monarch attacked;
//! - `StackItem::amount`: the combat damage dealt, or the spell's mana value.
//!
//! "When" is over once it has triggered; "whenever" lasts as long as its [`W4cDelayUntil`]. Each time
//! one is set up it's one more ability, so two of the same both trigger.
//!
//! Hooks (each behind `W4cDelayState::on`, which only a definition with [`W4cDelayExt::card`] turns
//! on): `Game::move_to` as something dies, attackers declared, the end of `Game::combat_damage`, a
//! spell cast, the beginning of an end step and of a turn, and where flash is worked out
//! (`Game::flash_all` and the four places in game/gr_pd.rs that don't ask it).

use super::*;

/// Set by every card script of this lane, to turn its hooks on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cDelayExt {
    pub card: bool,
}

/// What a delayed trigger waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDelayWhen {
    /// "When that creature dies", the one in this slot: once. Creature or not by then, if it's still
    /// the same object (CR 603.7c).
    SlotDies(u8),
    /// "Whenever that creature attacks the monarch", the one in this slot. Not a planeswalker the
    /// monarch controls (CR 508.1b).
    SlotAttacksMonarch(u8),
    /// "Whenever [by] deals combat damage to [to]", once for each creature and recipient.
    CombatDamage { by: W4cDelayBy, to: W4cDelayTo },
    /// "When you next cast a spell": once. The amount is its mana value (CR 202.3e).
    YouNextCastSpell,
}

/// What deals the combat damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDelayBy {
    /// "A creature", anyone's.
    AnyCreature,
    /// "A [subtype]", anyone's.
    AnySubtype(&'static str),
    /// The source of the ability, as the same object.
    This,
}

/// What the combat damage is dealt to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDelayTo {
    You,
    /// An opponent of the delayed trigger's controller.
    Opponent,
    AnyPlayer,
    /// The source of the ability, as the same object.
    This,
}

/// How long a delayed trigger waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDelayUntil {
    /// "This turn", "until end of turn".
    EndOfTurn,
    /// "Until your next turn": over as that turn begins, before its untap step.
    YourNextTurn,
}

/// Lane delay's effects ([`Effect::LaneW4cDelay`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDelayEffect {
    /// Sets up the source's trigger number `trigger`.
    DelayedTrigger {
        when: W4cDelayWhen,
        until: W4cDelayUntil,
        trigger: usize,
    },
    /// "At the beginning of the next end step", the source's trigger number `trigger`, about the
    /// object in `slot` as it is now.
    DelayedNextEndStep { slot: u8, trigger: usize },
    /// "Until end of turn, creatures you control gain 'Whenever this creature deals combat damage to a
    /// player, ...'" (the source's trigger number `trigger`): those you control now (CR 611.2c). The
    /// trigger is controlled by the creature's controller.
    DelayedGrantToYourCreatures { trigger: usize },
    /// "The next spell you cast this turn can be cast as though it had flash."
    NextSpellHasFlash,
    /// "Destroy that creature", if it's still the object that dealt the damage.
    DestroyThatCreature,
    /// "It deals that much damage to" the target in this slot: the creature, even if it has left
    /// (CR 608.2h).
    ThatCreatureDealsAmountToSlot(u8),
    /// "Exile the top card of that player's library face down. You may look at and play that card for
    /// as long as it remains exiled, and you may spend mana as though it were mana of any color to
    /// cast that spell."
    ExileTopOfThatPlayersLibraryToPlay,
}

/// What a waiting trigger waits for, with the objects filled in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Awaited {
    Dies(ObjId, u32),
    AttacksMonarch(ObjId, u32),
    CombatDamage {
        by: W4cDelayBy,
        to: W4cDelayTo,
    },
    /// A granted "whenever this creature deals combat damage to a player"; whether the creature had
    /// already lost its abilities (this one, gained later, stays: CR 613.7).
    Granted {
        creature: ObjId,
        zcc: u32,
        lost: bool,
    },
    YouCast,
    NextEndStep(ObjId, u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ends {
    Turn(u32),
    TurnOf(PlayerId),
    Never,
}

/// One delayed trigger that's waiting.
#[derive(Clone, Debug, PartialEq)]
struct Waiting {
    event: Awaited,
    ends: Ends,
    source: ObjId,
    /// The object the source was (CR 400.7).
    source_zcc: u32,
    trigger: usize,
    controller: PlayerId,
    /// The ability, if the source has or had it as a copy of something else (`w4c_delay_copied`).
    copied: Option<Ability>,
}

/// Lane delay's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDelayState {
    /// Some object in the game is one of the lane's cards (never cleared).
    pub on: bool,
    waiting: Vec<Waiting>,
    /// What dealt the combat damage of the last step, as the objects they were then. A trigger from
    /// one step has always resolved before the next.
    dealt: Vec<(ObjId, u32)>,
    /// Players whose next spell this turn has flash, and the turn.
    flash: Vec<(PlayerId, u32)>,
}

impl Game {
    /// Turns the lane's hooks on for its cards.
    pub(super) fn w4c_delay_note_def(&mut self, def: usize) {
        self.w4c_delay.on |= self.defs[def].mana_ext.w4c_delay.card;
    }

    pub(super) fn w4c_delay_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDelayEffect) {
        let p = item.controller;
        let that = |g: &Game, slot: u8| Game::slot_object(item, legal, slot).map(|c| (c, g.obj(c).zcc));
        match e {
            W4cDelayEffect::DelayedTrigger { when, until, trigger } => {
                let event = match when {
                    W4cDelayWhen::SlotDies(slot) => that(self, slot).map(|(c, z)| Awaited::Dies(c, z)),
                    W4cDelayWhen::SlotAttacksMonarch(slot) => {
                        that(self, slot).map(|(c, z)| Awaited::AttacksMonarch(c, z))
                    }
                    W4cDelayWhen::CombatDamage { by, to } => Some(Awaited::CombatDamage { by, to }),
                    W4cDelayWhen::YouNextCastSpell => Some(Awaited::YouCast),
                };
                let ends = match until {
                    W4cDelayUntil::EndOfTurn => Ends::Turn(self.turn),
                    W4cDelayUntil::YourNextTurn => Ends::TurnOf(p),
                };
                if let Some(event) = event {
                    self.w4c_delay_wait(item, event, ends, trigger);
                }
            }
            W4cDelayEffect::DelayedNextEndStep { slot, trigger } => {
                if let Some((c, z)) = that(self, slot) {
                    self.w4c_delay_wait(item, Awaited::NextEndStep(c, z), Ends::Never, trigger);
                }
            }
            W4cDelayEffect::DelayedGrantToYourCreatures { trigger } => {
                for creature in self.creatures(p).collect::<Vec<_>>() {
                    let event = Awaited::Granted {
                        creature,
                        zcc: self.obj(creature).zcc,
                        lost: self.lost_abilities(creature),
                    };
                    self.w4c_delay_wait(item, event, Ends::Turn(self.turn), trigger);
                }
            }
            W4cDelayEffect::NextSpellHasFlash => self.w4c_delay.flash.push((p, self.turn)),
            W4cDelayEffect::DestroyThatCreature => {
                let Some(c) = item.extra else { return };
                let now = (c, self.obj(c).zcc);
                if self.obj(c).zone == Zone::Battlefield && self.w4c_delay.dealt.contains(&now) {
                    self.destroy(c);
                }
            }
            W4cDelayEffect::ThatCreatureDealsAmountToSlot(slot) => {
                if let (Some(c), Some((to, _)), true) = (item.extra, that(self, slot), item.amount > 0) {
                    self.deal_damage(c, Target::Object(to), item.amount);
                }
            }
            W4cDelayEffect::ExileTopOfThatPlayersLibraryToPlay => {
                let top = item.about.and_then(|q| self.players[q].library.last().copied());
                let Some(c) = top else { return };
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    // As Ixhel's: it stops being playable as it leaves exile.
                    let zcc = self.obj(c).zcc;
                    self.face_down_exiled.push((c, zcc));
                    let o = self.obj_mut(c);
                    o.playable = Some((p, u32::MAX));
                    o.any_color_mana = true;
                }
            }
        }
    }

    fn w4c_delay_wait(&mut self, item: &StackItem, event: Awaited, ends: Ends, trigger: usize) {
        let source = item.source;
        let copied = self.w4c_delay_copied(item, trigger);
        self.w4c_delay.waiting.push(Waiting {
            event,
            ends,
            source,
            source_zcc: item.source_zcc.unwrap_or(self.obj(source).zcc),
            trigger,
            controller: item.controller,
            copied,
        });
    }

    /// Trigger `trigger` of the card `item` came from, if its source isn't that card itself: a copy, or
    /// one that was a copy as `item` went on the stack and has left since.
    fn w4c_delay_copied(&self, item: &StackItem, trigger: usize) -> Option<Ability> {
        let nth = |d: &CardDef| d.triggers.get(trigger).map(|t| t.ability.clone());
        let source = item.source;
        let now = self.def_of(source);
        if now.mana_ext.w4c_delay.card {
            let copy = self.obj(source).printed_def.is_some() || self.lpx_is_melded(source);
            return if copy { nth(now) } else { None };
        }
        let from = self.ability_of(item);
        let has_it = |d: &CardDef| {
            d.spell.as_ref() == Some(from)
                || d.activated.iter().any(|a| a.ability == *from)
                || d.triggers.iter().any(|t| t.ability == *from)
                || d.loyalty_abilities.iter().any(|a| a.1 == *from)
        };
        self.defs
            .iter()
            .filter(|d| d.mana_ext.w4c_delay.card)
            .find(|d| has_it(d))
            .and_then(nth)
    }

    /// Takes the "when" triggers waiting for an event `hit` says happened: those trigger once.
    fn w4c_delay_take(&mut self, hit: impl Fn(&Game, &Waiting) -> bool) -> Vec<Waiting> {
        let all = std::mem::take(&mut self.w4c_delay.waiting);
        let (now, later): (Vec<_>, Vec<_>) = all.into_iter().partition(|w| hit(self, w));
        self.w4c_delay.waiting = later;
        now
    }

    /// Whether `w` still waits: its duration isn't over and its controller hasn't left (CR 800.4a).
    fn w4c_delay_lasts(&self, w: &Waiting) -> bool {
        !self.has_left(w.controller) && !matches!(w.ends, Ends::Turn(t) if t != self.turn)
    }

    /// `w` triggers for `controller`, about the object `that`, the player `about` and `amount`.
    fn w4c_delay_fire(
        &mut self,
        w: &Waiting,
        controller: PlayerId,
        that: (ObjId, u32),
        about: Option<PlayerId>,
        amount: i32,
    ) {
        if !self.w4c_delay_lasts(w) || self.has_left(controller) {
            return;
        }
        if let Some(a) = &w.copied {
            // The copied card's ability, as `Game::push_item` keeps one on the stack.
            let key = (w.source, w.source_zcc, w.trigger);
            self.trigger_snapshots.retain(|e| (e.0, e.1, e.2) != key);
            self.trigger_snapshots.push((key.0, key.1, key.2, a.clone()));
        }
        let mut t = StackItem {
            kind: StackKind::Trigger(w.trigger),
            extra: Some(that.0),
            about,
            amount,
            source_zcc: Some(w.source_zcc),
            ..Game::casting(w.source, controller)
        };
        if self.ability_of(&t).targets.first().is_some_and(|f| f.triggering) {
            t.targets = vec![Chosen::Object(that.0, that.1)];
        }
        self.triggered.push(t);
    }

    /// How many delayed triggers are waiting (for tests).
    pub fn w4c_delay_waiting(&self) -> usize {
        self.w4c_delay.waiting.len()
    }

    /// `id` was just put into a graveyard from the battlefield: it's a new object there (CR 400.7).
    pub(super) fn w4c_delay_died(&mut self, id: ObjId) {
        let now = self.obj(id).zcc;
        let was = now - 1;
        for w in self.w4c_delay_take(|_, w| w.event == Awaited::Dies(id, was)) {
            self.w4c_delay_fire(&w, w.controller, (id, now), None, 0);
        }
    }

    /// Attackers were just declared (CR 508.1): "whenever that creature attacks the monarch".
    pub(super) fn w4c_delay_attackers_declared(&mut self) {
        let (Some((monarch, _)), Some(combat)) = (self.monarch, self.combat.clone()) else {
            return;
        };
        for a in combat.attackers {
            // A planeswalker or battle is attacked instead of a player (CR 508.1b).
            if combat.at_planeswalker.iter().any(|&(x, _)| x == a) || self.defending_player(a) != monarch {
                continue;
            }
            let that = (a, self.obj(a).zcc);
            for w in self.w4c_delay.waiting.clone() {
                if w.event == Awaited::AttacksMonarch(that.0, that.1) {
                    self.w4c_delay_fire(&w, w.controller, that, Some(monarch), 0);
                }
            }
        }
    }

    /// A step's combat damage was just dealt (CR 510.2), logged from event `from` on, and nothing has
    /// left the battlefield yet.
    pub(super) fn w4c_delay_combat_damage(&mut self, from: usize) {
        self.w4c_delay.dealt.clear();
        if self.w4c_delay.waiting.is_empty() {
            return;
        }
        // The damage actually dealt, once for each source and recipient.
        let mut hits: Vec<(ObjId, Target, i32)> = Vec::new();
        for e in &self.events[from..] {
            if let Event::Damage {
                source,
                target,
                amount,
            } = *e
            {
                match hits.iter_mut().find(|h| h.0 == source && h.1 == target) {
                    _ if amount <= 0 => {}
                    Some(h) => h.2 += amount,
                    None => hits.push((source, target, amount)),
                }
            }
        }
        for h in &hits {
            let that = (h.0, self.obj(h.0).zcc);
            if !self.w4c_delay.dealt.contains(&that) {
                self.w4c_delay.dealt.push(that);
            }
        }
        for w in self.w4c_delay.waiting.clone() {
            for &(source, target, amount) in &hits {
                let that = (source, self.obj(source).zcc);
                let this = (w.source, w.source_zcc);
                let about = match target {
                    Target::Player(q) => Some(q),
                    Target::Object(_) => None,
                };
                match w.event {
                    Awaited::CombatDamage { by, to } => {
                        let by = match by {
                            W4cDelayBy::AnyCreature => self.types_of(source).creature,
                            W4cDelayBy::AnySubtype(sub) => self.has_subtype(source, sub),
                            W4cDelayBy::This => that == this,
                        };
                        let to = match (to, target) {
                            (W4cDelayTo::You, Target::Player(q)) => q == w.controller,
                            (W4cDelayTo::Opponent, Target::Player(q)) => q != w.controller,
                            (W4cDelayTo::AnyPlayer, Target::Player(_)) => true,
                            (W4cDelayTo::This, Target::Object(x)) => (x, self.obj(x).zcc) == this,
                            _ => false,
                        };
                        if by && to {
                            self.w4c_delay_fire(&w, w.controller, that, about, amount);
                        }
                    }
                    Awaited::Granted { creature, zcc, lost } => {
                        if that == (creature, zcc)
                            && about.is_some()
                            && (lost || !self.lost_abilities(creature))
                        {
                            let controller = self.obj(creature).controller;
                            self.w4c_delay_fire(&w, controller, that, about, amount);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// The spell `item` was just cast: "the next spell you cast this turn" is that one.
    pub(super) fn w4c_delay_spell_cast(&mut self, item: &StackItem) {
        let (p, card) = (item.controller, item.source);
        self.w4c_delay.flash.retain(|f| f.0 != p);
        let now = self.w4c_delay_take(|_, w| w.event == Awaited::YouCast && w.controller == p);
        if now.is_empty() {
            return;
        }
        let cost = self.cast_mana_cost(item);
        let mana_value = (cost.mana_value() + u32::from(cost.x) * u32::from(item.x)) as i32;
        let that = (card, self.obj(card).zcc);
        for w in now {
            self.w4c_delay_fire(&w, p, that, None, mana_value);
        }
    }

    /// Whether `p`'s next spell this turn has flash.
    pub(super) fn w4c_delay_flash(&self, p: PlayerId) -> bool {
        self.w4c_delay.flash.contains(&(p, self.turn))
    }

    /// An end step begins (CR 513.1).
    pub(super) fn w4c_delay_end_step(&mut self) {
        for w in self.w4c_delay_take(|_, w| matches!(w.event, Awaited::NextEndStep(..))) {
            if let Awaited::NextEndStep(c, zcc) = w.event {
                self.w4c_delay_fire(&w, w.controller, (c, zcc), None, 0);
            }
        }
    }

    /// A turn of `active` begins: what lasted "this turn" or "until your next turn" is over, and so is
    /// everything of a player who left (CR 800.4a).
    pub(super) fn w4c_delay_turn_began(&mut self, active: PlayerId) {
        let turn = self.turn;
        self.w4c_delay.flash.retain(|f| f.1 == turn);
        let ends = self.w4c_delay_take(|g, w| !g.w4c_delay_lasts(w) || w.ends == Ends::TurnOf(active));
        drop(ends);
    }
}
