//! Push 4 core, lane later2: cards built on lane delay's delayed triggered abilities (CR 603.7;
//! game/w4c_delay.rs, which holds the waiting, the events and the durations). Here are the effects
//! those cards set up or resolve, and Tiana's trigger event.
//!
//! Two of them ask something: `Decision::LpPbAsk` with `LpPbWhy::W4cL2Pick`, which names the question
//! ([`W4cL2Kind`]) and only ever a public card; the answers on offer are in [`W4cL2State`].
//!
//! Every card here turns lane delay's hooks on (`W4cDelayExt::card`); without one nothing runs.

use super::*;
use crate::effect::LpPbEffect;

/// Lane later2's effects ([`Effect::LaneW4cL2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cL2Effect {
    /// The creature in this slot gets +1/+1 until end of turn for each card in your hand (Kang
    /// Dynasty).
    PumpPerCardInYourHand(u8),
    /// "Create a token that's a copy of a non-Saga token you control": you choose which (Summon: Good
    /// King Mog XII).
    CopyANonSagaToken,
    /// Put this many +1/+1 counters on each other permanent of this subtype you control (Summon: Good
    /// King Mog XII).
    CountersOnOthersOfYours { subtype: &'static str, n: i32 },
    /// The source deals this much damage to each creature without this subtype (Electric Seaweed).
    DamageEachCreatureWithout { subtype: &'static str, amount: i32 },
    /// "Put it onto the battlefield. It gains haste." of the card a `SearchTo::LpPaHold` search found,
    /// then the source's trigger `trigger` at the beginning of the next end step, about it (Nahiri,
    /// the Harbinger).
    FoundEntersWithHasteUntilEndStep { trigger: usize },
    /// The artifact in this slot becomes a 9/9 Construct artifact creature and gains vigilance,
    /// indestructible, and "This creature can't be blocked." It stays one (Vronos).
    BecomesConstruct(u8),
    /// The card in this slot was just exiled: you may return it to the battlefield under its owner's
    /// control. If you don't, the source's trigger `trigger` at the beginning of the next end step,
    /// about it (Gilraen).
    MayReturnElseAtEndStep { slot: u8, trigger: usize },
    /// Return that exiled card to the battlefield under its owner's control with a counter of each of
    /// these keywords on it (Gilraen).
    ReturnThatWithKeywordCounters(&'static [Keywords]),
    /// Melee of the creature in this slot, which attacked (CR 702.121a; Vivien's Stampede).
    MeleeOfSlot(u8),
    /// Draw a card for each player who was dealt combat damage this turn (Vivien's Stampede).
    DrawPerPlayerDealtCombatDamage,
    /// Return the card in this slot to the battlefield under its owner's control. When it enters, the
    /// source's trigger `trigger`, whose X is its mana value (Jailbreak).
    ReturnToOwnerThen { slot: u8, trigger: usize },
    /// `Effect::DividedDamage`, then for each creature dealt damage this way the source's trigger
    /// `trigger` when it dies this turn (Ghired's Belligerence).
    DividedDamageThenAsEachDies { trigger: usize },
    /// "If it's your combat phase, there is an additional combat phase after this phase." (Great
    /// Train Heist)
    AdditionalCombatIfYourCombat,
}

/// What a `LpPbWhy::W4cL2Pick` choice is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cL2Kind {
    /// Summon: Good King Mog XII: `Pick` the token to copy.
    CopyWhichToken,
    /// Gilraen: `Yes` returns this exiled card to the battlefield now, `No` at the next end step.
    ReturnNow(ObjId),
}

#[derive(Clone, Debug)]
struct Pick {
    kind: W4cL2Kind,
    player: PlayerId,
    cards: Vec<ObjId>,
    /// The ability that asks, and its trigger for "if you don't".
    item: StackItem,
    trigger: usize,
}

/// Lane later2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cL2State {
    pick: Option<Pick>,
}

impl Game {
    pub(super) fn w4cl2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cL2Effect) {
        let p = item.controller;
        let src = item.source;
        let slot = |n: u8| Game::slot_object(item, legal, n);
        match e {
            W4cL2Effect::PumpPerCardInYourHand(n) => {
                let cards = self.players[p].hand.len() as i32;
                if let Some(c) = slot(n).filter(|_| cards > 0) {
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc: self.obj(c).zcc,
                        power: cards,
                        toughness: cards,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cL2Effect::CopyANonSagaToken => {
                let cards: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.is_token(c) && !self.has_subtype(c, "Saga"))
                    .collect();
                match cards.len() {
                    0 => {}
                    1 => self.w4cl2_copy(p, cards[0]),
                    _ => self.w4cl2_ask(Pick {
                        kind: W4cL2Kind::CopyWhichToken,
                        player: p,
                        cards,
                        item: item.clone(),
                        trigger: 0,
                    }),
                }
            }
            W4cL2Effect::CountersOnOthersOfYours { subtype, n } => {
                let those: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.has_subtype(c, subtype))
                    .filter(|&c| c != src || !self.still_same_source(item))
                    .collect();
                for c in those {
                    self.add_counters(c, n);
                }
            }
            W4cL2Effect::DamageEachCreatureWithout { subtype, amount } => {
                let hit: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !self.has_subtype(c, subtype))
                    .collect();
                for c in hit {
                    self.deal_damage(src, Target::Object(c), amount);
                }
            }
            W4cL2Effect::FoundEntersWithHasteUntilEndStep { trigger } => {
                let Some(c) = self.lppa.found.take() else { return };
                self.move_to_under(c, p);
                if self.obj(c).zone == Zone::Battlefield {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(Keywords::HASTE);
                    self.w4c_delay_at_end_step(item, c, trigger);
                }
            }
            W4cL2Effect::BecomesConstruct(n) => {
                let Some(c) = slot(n) else { return };
                let o = self.obj_mut(c);
                o.type_changes.push(TypeChange {
                    zcc: o.zcc,
                    turn: u32::MAX,
                    artifact: true,
                    creature: true,
                    base_pt: Some((9, 9)),
                    w4cl2_only_creature_type: Some("Construct"),
                    ..TypeChange::default()
                });
                let gains = Keywords::VIGILANCE
                    .with(Keywords::INDESTRUCTIBLE)
                    .with(Keywords::UNBLOCKABLE);
                o.granted = o.granted.with(gains);
            }
            W4cL2Effect::MayReturnElseAtEndStep { slot: n, trigger } => {
                // A token ceases to exist, and a commander may be somewhere else by now.
                let Some(c) = slot(n).filter(|&c| self.obj(c).zone == Zone::Exile && !self.is_token(c))
                else {
                    return;
                };
                self.w4cl2_ask(Pick {
                    kind: W4cL2Kind::ReturnNow(c),
                    player: p,
                    cards: Vec::new(),
                    item: item.clone(),
                    trigger,
                });
            }
            W4cL2Effect::ReturnThatWithKeywordCounters(keywords) => {
                // The amount is the zone-change count it had in exile (CR 400.7).
                let there = |c: &ObjId| {
                    let o = self.obj(*c);
                    o.zone == Zone::Exile && o.zcc as i32 == item.amount
                };
                let Some(c) = item.extra.filter(there) else { return };
                self.move_to_under(c, self.obj(c).owner);
                if self.obj(c).zone == Zone::Battlefield {
                    for &k in keywords {
                        let o = self.obj_mut(c);
                        o.keyword_counters = o.keyword_counters.with(k);
                        self.counters_placed(p, 1);
                        self.counter_put_on(c);
                    }
                }
            }
            W4cL2Effect::MeleeOfSlot(n) => {
                if let Some(c) = slot(n) {
                    let its = StackItem {
                        source: c,
                        source_zcc: Some(self.obj(c).zcc),
                        ..item.clone()
                    };
                    self.lppb_effect(&its, legal, LpPbEffect::GrowMelee);
                }
            }
            W4cL2Effect::DrawPerPlayerDealtCombatDamage => {
                let turn = self.turn;
                let n = self.w4c_delay.combat_hit.iter().filter(|h| h.1 == turn).count();
                for _ in 0..n {
                    self.draw(p);
                }
            }
            W4cL2Effect::ReturnToOwnerThen { slot: n, trigger } => {
                let Some(c) = slot(n).filter(|&c| self.obj(c).zone == Zone::Graveyard) else {
                    return;
                };
                self.move_to_under(c, self.obj(c).owner);
                if self.obj(c).zone == Zone::Battlefield {
                    let mana_value = self.def_of(c).cost.mana_value().min(u8::MAX as u32) as u8;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        extra: Some(c),
                        x: mana_value,
                        source_zcc: item.source_zcc,
                        ..Game::casting(src, p)
                    });
                }
            }
            W4cL2Effect::DividedDamageThenAsEachDies { trigger } => {
                let from = self.events.len();
                self.run_effect(item, legal, Effect::DividedDamage);
                let mut dealt: Vec<ObjId> = Vec::new();
                for e in &self.events[from..] {
                    if let Event::Damage {
                        source,
                        target: Target::Object(c),
                        amount: 1..,
                    } = *e
                    {
                        if source == src && !dealt.contains(&c) {
                            dealt.push(c);
                        }
                    }
                }
                for c in dealt {
                    if self.obj(c).zone == Zone::Battlefield && self.types_of(c).creature {
                        self.w4c_delay_as_it_dies(item, c, trigger);
                    }
                }
            }
            W4cL2Effect::AdditionalCombatIfYourCombat => {
                let combat = matches!(
                    self.step,
                    Step::BeginCombat
                        | Step::DeclareAttackers
                        | Step::DeclareBlockers
                        | Step::FirstStrikeDamage
                        | Step::CombatDamage
                        | Step::EndCombat
                );
                if combat && self.active == p {
                    self.run_effect(item, legal, Effect::AdditionalCombatAfterThisPhase);
                }
            }
        }
    }

    /// A token copy of the token `of` for `p` (CR 707.2).
    fn w4cl2_copy(&mut self, p: PlayerId, of: ObjId) {
        self.last_created = self.w3cc_token_copies(p, of, false, None, None);
    }

    // ---- choices ----

    fn w4cl2_ask(&mut self, k: Pick) {
        let (source, player, kind) = (k.item.source, k.player, k.kind);
        self.w4cl2.pick = Some(k);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cL2Pick(kind),
            },
        );
    }

    /// `LpPbWhy::W4cL2Pick`'s answers.
    pub(super) fn w4cl2_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4cl2.pick.as_ref() else {
            return vec![Action::No];
        };
        match k.kind {
            W4cL2Kind::CopyWhichToken => k.cards.iter().copied().map(Action::Pick).collect(),
            W4cL2Kind::ReturnNow(_) => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4cl2_decide(&mut self, a: Action) {
        let Some(k) = self.w4cl2.pick.take() else {
            return;
        };
        match (k.kind, a) {
            (W4cL2Kind::CopyWhichToken, Action::Pick(c)) => self.w4cl2_copy(k.player, c),
            (W4cL2Kind::ReturnNow(c), Action::Yes) => self.move_to_under(c, self.obj(c).owner),
            (W4cL2Kind::ReturnNow(c), _) => self.w4c_delay_at_end_step(&k.item, c, k.trigger),
            _ => {}
        }
    }

    // ---- hooks (behind `W4cDelayState::on`) ----

    /// `id` was just put into a graveyard from the battlefield, where `last_controller` controlled it:
    /// "whenever an Aura or Equipment you control is put into a graveyard from the battlefield".
    pub(super) fn w4cl2_died(&mut self, id: ObjId, last_controller: PlayerId) {
        let left = self.w4c_delay.leaving;
        if left.is_some_and(|l| l.id == id && l.aura_or_equipment) {
            let before = self.triggered.len();
            self.fire(last_controller, When::W4cL2AuraOrEquipmentYouControlDies, None);
            self.fill_triggering(before, id);
        }
    }

    /// Attackers were just declared: an Equipment's "defending player" (Nuka-Nuke Launcher) is the one
    /// its creature attacks now, whatever happens before the trigger resolves (CR 508.5).
    pub(super) fn w4cl2_attackers_declared(&mut self) {
        for n in 0..self.triggered.len() {
            let t = &self.triggered[n];
            let asks = |e: &Effect| {
                matches!(
                    e,
                    Effect::LaneW4cDelay(w4c_delay::W4cDelayEffect::DelayedTrigger {
                        when: w4c_delay::W4cDelayWhen::ThatPlayerCasts,
                        ..
                    })
                )
            };
            if t.about.is_some() || !self.ability_of(t).effects.iter().any(asks) {
                continue;
            }
            if let Some((c, _)) = self.obj(t.source).attached_to {
                let q = self.defending_player(c);
                self.triggered[n].about = Some(q);
            }
        }
    }
}
