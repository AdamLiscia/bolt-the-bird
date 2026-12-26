//! Push 5 core, lane stdm1: the pieces the Standard meta decks' last unsupported cards need.
//! Nothing here is read by a card that doesn't opt in (`LpPbExt::w5c_stdm1`, `Effect::LaneW5cStdm1`,
//! `When::LaneW5cStdm1`, `StaticCondition::W5cStdm1`, `LpPdCheck::W5cStdm1`), so no existing card
//! or game changes; every choice is the player's, through decisions that already exist
//! (`Decision::LpPbAsk` with `LpPbWhy::W5cStdm1`, answered with `Mode`).
//!
//! - **"You don't lose the game for having 0 or less life."** ([`W5cStdm1Ext::no_loss_for_life`]):
//!   the state-based action of CR 704.5a doesn't apply to its controller while it's on the
//!   battlefield with its abilities; the other ways to lose (an empty library, poison, commander
//!   damage) still do.
//! - **Shield counters and hexproof** (Captain America): [`W5cStdm1Ext::you_hexproof_while_shielded`]
//!   ("as long as this has a shield counter on it, you ... have hexproof"), and
//!   [`W5cStdm1StaticCond::ShieldCounterOnThis`] for the static's other half ("other Heroes you
//!   control have hexproof").
//! - **"Whenever another creature or planeswalker you control enters"**
//!   ([`W5cStdm1When::AnotherCreatureOrPlaneswalkerYouControlEnters`]): once for a permanent that's
//!   both.
//! - **"Whenever an opponent sacrifices an artifact"** ([`W5cStdm1When::OpponentSacrificesArtifact`]),
//!   about that opponent (`Recipient::OpponentThatPlayer` hits them).
//! - **Batched triggers** ("whenever one or more creatures die", "whenever one or more opponents are
//!   dealt noncombat damage"): as every batch trigger here (`Game::batch_trigger`), one trigger for
//!   the events before triggers next go on the stack.
//! - **"Whenever another permanent you control leaves the battlefield during your turn ... only
//!   once each turn."**
//! - **An Aura's "enchanted creature fights up to one target creature"** and "enchanted creature
//!   can't be blocked by more than one creature" ([`W5cStdm1Ext::enchanted_max_one_blocker`]).
//! - **"As long as you control another [subtype], you may play an additional land on each of your
//!   turns"** ([`W5cStdm1Ext::extra_land_with_another`], in `Game::land_play_left`); and "costs {X}
//!   less, X the instant, sorcery and Adventure cards in your graveyard" (a `Reduction` variant).
//! - **"If [target player] lost life this turn"** ([`W5cStdm1Effect::IfTargetLostLife`]): a branch,
//!   run next as core lane B's are.
//! - **"Whenever this creature attacks while saddled"** ([`W5cStdm1When::AttacksWhileSaddled`]).
//! - **"Destroy ... Its controller amasses [subtype] X"** ([`W5cStdm1Effect::DestroyControllerAmasses`]):
//!   the amass is that player's, X the creature's last known power; the draw only if you controlled it.
//! - **Ghost Vacuum's return** ([`W5cStdm1Effect::ReturnExiledCreaturesAsSpirits`]): the creature
//!   cards core lane meta1 exiled with it come back under your control with a flying counter, each
//!   a 1/1 Spirit in addition to its other types for as long as it stays (layer 7b base power and
//!   toughness, read after Mirror Entity-style type changes as the later effect).
//! - **Descend** ("if you descended this turn": a permanent card was put into your graveyard from
//!   anywhere this turn), for [`W5cStdm1Ext::last_mode_needs_descended`].
//! - **Target checks** ([`W5cStdm1Check`] on `Filter::lp_pd_check`): "creature or planeswalker card"
//!   (with `graveyard`); "other than that creature" (the trigger's `extra`); "any other target"
//!   (not the first target).
//! - **"Whenever a creature you control becomes the target of a spell or ability an opponent
//!   controls"** ([`W5cStdm1When::YourCreatureBecomesOpponentsTarget`]).
//! - **Effects** ([`W5cStdm1Effect`]): "Then if your life total is 0 or less, create N [tokens]";
//!   "Target creature gains your choice of double strike or lifelink until end of turn" (chosen as it
//!   resolves: `Mode(0)` double strike, `Mode(1)` lifelink).

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_stdm1`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cStdm1Ext {
    /// "You don't lose the game for having 0 or less life."
    pub no_loss_for_life: bool,
    /// "As long as this has a shield counter on it, you ... have hexproof."
    pub you_hexproof_while_shielded: bool,
    /// "Choose one. If you descended this turn, you may choose both instead." (a modal spell whose
    /// last mode is both): the last mode only if its caster descended this turn.
    pub last_mode_needs_descended: bool,
    /// "Enchanted creature ... can't be blocked by more than one creature." (an Aura)
    pub enchanted_max_one_blocker: bool,
    /// "As long as you control another [subtype], you may play an additional land on each of your
    /// turns." (Thranduil's Company: Elf)
    pub extra_land_with_another: Option<&'static str>,
}

impl W5cStdm1Ext {
    fn any(&self) -> bool {
        self.no_loss_for_life
            || self.you_hexproof_while_shielded
            || self.last_mode_needs_descended
            || self.enchanted_max_one_blocker
            || self.extra_land_with_another.is_some()
    }
}

/// The lane's static-ability conditions ([`StaticCondition::W5cStdm1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm1StaticCond {
    /// The source has a shield counter on it.
    ShieldCounterOnThis,
}

/// The lane's triggers ([`When::LaneW5cStdm1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm1When {
    /// "Whenever another creature or planeswalker you control enters."
    AnotherCreatureOrPlaneswalkerYouControlEnters,
    /// "Whenever an opponent sacrifices an artifact": the trigger's `about` is that opponent.
    OpponentSacrificesArtifact,
    /// "Whenever one or more creatures die" (any player's): one trigger for the creatures that
    /// died before triggers next go on the stack.
    OneOrMoreCreaturesDie,
    /// "Whenever one or more opponents are dealt noncombat damage": one trigger for the damage
    /// dealt before triggers next go on the stack.
    OneOrMoreOpponentsDealtNoncombatDamage,
    /// "Whenever another permanent you control leaves the battlefield during your turn, ... This
    /// ability triggers only once each turn."
    AnotherPermanentYouControlLeavesYourTurnOnce,
    /// "Whenever a creature you control becomes the target of a spell or ability an opponent
    /// controls": once for each creature, that creature in `StackItem::extra`.
    YourCreatureBecomesOpponentsTarget,
    /// "Whenever this creature attacks while saddled" (CR 702.171b: saddled until end of turn).
    AttacksWhileSaddled,
}

/// The lane's target checks (`LpPdCheck::W5cStdm1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm1Check {
    /// A creature or planeswalker card.
    CreatureOrPlaneswalkerCard,
    /// Not the trigger's "that creature" (`StackItem::extra`): "target creature you control other
    /// than that creature" (checked in `Game::slot_ok`, which sees the item).
    NotExtra,
    /// Not the object in the first target slot: "any other target" (in `Game::slot_ok`).
    NotFirstTarget,
}

/// The lane's effects ([`Effect::LaneW5cStdm1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm1Effect {
    /// "Then if your life total is 0 or less, create `n` [token `def`]s."
    TokensIfNoLife { def: usize, n: u8 },
    /// "Target creature [in this slot] gains your choice of double strike or lifelink until end of
    /// turn."
    DoubleStrikeOrLifelink(u8),
    /// "Enchanted creature fights up to one target creature [in this slot]" (the source is the
    /// Aura; CR 701.12b: nothing happens if either creature is gone).
    EnchantedFights(u8),
    /// Ghost Vacuum: "Put each creature card exiled with this artifact onto the battlefield under
    /// your control with a flying counter on it. Each of them is a 1/1 Spirit in addition to its
    /// other types." (the cards core lane meta1's `ExileTargetCardWithSource` exiled with it)
    ReturnExiledCreaturesAsSpirits,
    /// "If [the target player in `slot`] lost life this turn, `then`. Otherwise, `otherwise`." The
    /// branch runs next, before the rest of the ability, with the same targets.
    /// "Destroy [the creature in `slot`]. Its controller amasses [subtype] X, where X is that
    /// creature's power (last known). If you controlled that creature, draw a card." Nothing if the
    /// slot is empty ("up to one") or its target is gone.
    DestroyControllerAmasses {
        slot: u8,
        subtype: &'static str,
        def: usize,
    },
    /// Amass for seat `seat` (run next by `DestroyControllerAmasses`): with two or more Armies the
    /// seat picks one (core lane P's `Decision::W3cPAmassArmy`).
    AmassFor {
        seat: u8,
        n: u8,
        subtype: &'static str,
        def: usize,
    },
    IfTargetLostLife {
        slot: u8,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
}

/// What a `LpPbWhy::W5cStdm1` question is (public: every seat sees it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm1Ask {
    /// `Mode(0)`: the creature (with its zone-change count) gains double strike; `Mode(1)`:
    /// lifelink.
    DoubleStrikeOrLifelink(ObjId, u32),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cStdm1State {
    /// Some card in the game has lane text a hook reads (never cleared).
    pub on: bool,
    /// The last turn each player descended (a permanent card was put into their graveyard from
    /// anywhere); 0: never.
    pub descended: [u32; MAX_SEATS],
    /// Permanents that are 1/1 Spirits in addition to their other types (Ghost Vacuum), with the
    /// zone-change count of the object they were put onto the battlefield as.
    pub spirits: Vec<(ObjId, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5csm_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5csm.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_stdm1.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cStdm1(_)))
        });
    }

    fn w5csm_ext(&self, id: ObjId) -> &W5cStdm1Ext {
        &self.def_of(id).lp_pb.w5c_stdm1
    }

    fn w5csm_ask(&mut self, p: PlayerId, source: ObjId, k: W5cStdm1Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cStdm1(k),
            },
        );
    }

    // ---- statics ----

    /// Georgiou: whether `p` doesn't lose the game for having 0 or less life.
    pub(super) fn w5csm_life_doesnt_lose(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|x| self.w5csm_ext(x).no_loss_for_life && !self.lost_abilities(x))
    }

    /// Captain America: whether `p` has hexproof from a shielded permanent they control.
    pub(super) fn w5csm_player_hexproof(&self, p: PlayerId) -> bool {
        self.permanents(p).any(|x| {
            self.w5csm_ext(x).you_hexproof_while_shielded
                && !self.lost_abilities(x)
                && self.obj(x).shield_counters > 0
        })
    }

    /// [`StaticCondition::W5cStdm1`] for the static of `src`.
    pub(super) fn w5csm_static_condition(&self, c: W5cStdm1StaticCond, src: ObjId) -> bool {
        match c {
            W5cStdm1StaticCond::ShieldCounterOnThis => self.obj(src).shield_counters > 0,
        }
    }

    // ---- triggers ----

    /// Permanent `id` entered the battlefield (`Game::zone_triggers_once`).
    pub(super) fn w5csm_entered(&mut self, id: ObjId) {
        let t = self.types_of(id);
        if t.creature || t.planeswalker {
            let controller = self.obj(id).controller;
            self.fire(
                controller,
                When::LaneW5cStdm1(W5cStdm1When::AnotherCreatureOrPlaneswalkerYouControlEnters),
                Some(id),
            );
        }
    }

    /// `id` was sacrificed by `p` (`Game::sacrificed`, already moved).
    pub(super) fn w5csm_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        if !self.types_of(id).artifact {
            return;
        }
        for q in self.opponents(p).collect::<Vec<_>>() {
            let before = self.triggered.len();
            self.fire(
                q,
                When::LaneW5cStdm1(W5cStdm1When::OpponentSacrificesArtifact),
                None,
            );
            for t in &mut self.triggered[before..] {
                t.about = Some(p);
            }
        }
    }

    /// Creature `_id` died (`Game::zone_triggers`).
    pub(super) fn w5csm_creature_died(&mut self, _id: ObjId) {
        let when = When::LaneW5cStdm1(W5cStdm1When::OneOrMoreCreaturesDie);
        for q in self.seats().collect::<Vec<_>>() {
            self.fire_batched(q, |w| w == when);
        }
    }

    /// Player `p` was dealt noncombat damage (`Game::deal_damage`).
    pub(super) fn w5csm_noncombat_damage_to(&mut self, p: PlayerId) {
        let when = When::LaneW5cStdm1(W5cStdm1When::OneOrMoreOpponentsDealtNoncombatDamage);
        for q in self.opponents(p).collect::<Vec<_>>() {
            self.fire_batched(q, |w| w == when);
        }
    }

    /// Permanent `id` left the battlefield, last controlled by `p` (`Game::zone_triggers_once`).
    /// `c` was declared as an attacker: its "whenever this creature attacks while saddled".
    pub(super) fn w5csm_attacked(&mut self, c: ObjId) {
        let (zcc, turn) = (self.obj(c).zcc, self.turn);
        if !self.saddled.iter().any(|e| e.0 == c && e.1 == zcc && e.4 == turn) {
            return;
        }
        let whens: Vec<When> = self.def_of(c).triggers.iter().map(|t| t.when).collect();
        for (n, w) in whens.into_iter().enumerate() {
            if w == When::LaneW5cStdm1(W5cStdm1When::AttacksWhileSaddled) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(c, self.active)
                });
            }
        }
    }

    pub(super) fn w5csm_left(&mut self, id: ObjId, p: PlayerId) {
        if self.active != p || self.no_active_player() {
            return;
        }
        let before = self.triggered.len();
        self.fire(
            p,
            When::LaneW5cStdm1(W5cStdm1When::AnotherPermanentYouControlLeavesYourTurnOnce),
            Some(id),
        );
        for t in self.triggered.split_off(before) {
            if let StackKind::Trigger(n) = t.kind {
                if self.first_trigger_this_turn(t.source, n) {
                    self.triggered.push(t);
                }
            }
        }
    }

    // ---- 1/1 Spirits ----

    /// Whether `id` is one of Ghost Vacuum's 1/1 Spirits (on the battlefield as that object).
    pub(super) fn w5csm_is_spirit(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield && self.w5csm.spirits.contains(&(id, o.zcc))
    }

    // ---- blocking ----

    /// Whether `attacker` can't be blocked by more than one creature by an Aura on it.
    /// `p`'s additional land plays from "as long as you control another [subtype]" permanents.
    pub(super) fn w5csm_extra_lands(&self, p: PlayerId) -> u8 {
        let mine: Vec<ObjId> = self.permanents(p).collect();
        mine.iter()
            .filter(|&&x| {
                let Some(sub) = self.w5csm_ext(x).extra_land_with_another else {
                    return false;
                };
                !self.lost_abilities(x) && mine.iter().any(|&y| y != x && self.has_subtype(y, sub))
            })
            .count() as u8
    }

    pub(super) fn w5csm_max_one_blocker(&self, attacker: ObjId) -> bool {
        let zcc = self.obj(attacker).zcc;
        self.battlefield.iter().any(|&a| {
            self.def_of(a).lp_pb.w5c_stdm1.enchanted_max_one_blocker
                && !self.lost_abilities(a)
                && self.obj(a).attached_to == Some((attacker, zcc))
        })
    }

    // ---- descend ----

    /// Card `id` was put into `owner`'s graveyard from another zone (`Game::move_to`; not a token).
    pub(super) fn w5csm_to_graveyard(&mut self, id: ObjId, owner: PlayerId) {
        let t = &self.def_of(id).types;
        if t.artifact || t.creature || t.enchantment || t.land || t.planeswalker || t.battle {
            self.w5csm.descended[owner] = self.turn;
        }
    }

    fn w5csm_descended(&self, p: PlayerId) -> bool {
        self.turn > 0 && self.w5csm.descended[p] == self.turn
    }

    // ---- modes ----

    /// Whether modal spell `def`'s mode `m` may be chosen by caster `p` by this lane's text.
    pub(super) fn w5csm_spell_mode_ok(&self, p: PlayerId, def: &CardDef, m: usize) -> bool {
        !def.lp_pb.w5c_stdm1.last_mode_needs_descended || m + 1 != def.modes.len() || self.w5csm_descended(p)
    }

    // ---- target checks ----

    /// `LpPdCheck::W5cStdm1` for object `x`, chosen by `_p`.
    pub(super) fn w5csm_check(&self, c: W5cStdm1Check, _p: PlayerId, x: ObjId) -> bool {
        match c {
            W5cStdm1Check::CreatureOrPlaneswalkerCard => {
                let t = self.types_of(x);
                t.creature || t.planeswalker
            }
            W5cStdm1Check::NotExtra | W5cStdm1Check::NotFirstTarget => true, // in `w5csm_slot_ok`
        }
    }

    /// The checks that read the stack item (`Game::slot_ok`), for target `x`.
    pub(super) fn w5csm_slot_ok(&self, c: W5cStdm1Check, item: &StackItem, x: ObjId) -> bool {
        match c {
            W5cStdm1Check::NotExtra => item.extra != Some(x),
            W5cStdm1Check::NotFirstTarget => {
                !matches!(item.targets.first(), Some(&Chosen::Object(y, _)) if y == x)
            }
            _ => true,
        }
    }

    /// `item` (a spell or ability) has its targets: "Whenever a creature you control becomes the
    /// target of a spell or ability an opponent controls", once for each such creature, that
    /// creature in the trigger's `extra`.
    pub(super) fn w5csm_targeted(&mut self, item: &StackItem) {
        let mut seen = Vec::new();
        for &t in &item.targets {
            let Chosen::Object(id, _) = t else { continue };
            let o = self.obj(id);
            if o.zone != Zone::Battlefield
                || o.controller == item.controller
                || !self.types_of(id).creature
                || seen.contains(&id)
            {
                continue;
            }
            seen.push(id);
            let q = o.controller;
            let before = self.triggered.len();
            self.fire(
                q,
                When::LaneW5cStdm1(W5cStdm1When::YourCreatureBecomesOpponentsTarget),
                None,
            );
            for t in &mut self.triggered[before..] {
                t.extra = Some(id);
            }
        }
    }

    // ---- effects ----

    pub(super) fn w5csm_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cStdm1Effect) {
        let p = item.controller;
        match e {
            W5cStdm1Effect::TokensIfNoLife { def, n } => {
                if self.players[p].life <= 0 {
                    self.run_effect(
                        item,
                        legal,
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n,
                        },
                    );
                }
            }
            W5cStdm1Effect::EnchantedFights(slot) => {
                let Some((me, zcc)) = self.obj(item.source).attached_to else {
                    return;
                };
                let Some(them) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let o = self.obj(me);
                if o.zone != Zone::Battlefield || o.zcc != zcc || !self.types_of(me).creature {
                    return;
                }
                let (a, b) = (self.power(me), self.power(them));
                if a > 0 {
                    self.deal_damage(me, Target::Object(them), a);
                }
                if b > 0 {
                    self.deal_damage(them, Target::Object(me), b);
                }
            }
            W5cStdm1Effect::ReturnExiledCreaturesAsSpirits => {
                // The artifact was sacrificed to activate it: its cards are those exiled with it
                // while it was on the battlefield, the object before it went to the graveyard.
                let src = item.source;
                let o = self.obj(src);
                let szcc = match o.zone {
                    Zone::Battlefield => o.zcc,
                    Zone::Graveyard => o.zcc.wrapping_sub(1),
                    _ => return,
                };
                let cards: Vec<ObjId> = self
                    .w5cm
                    .exiled_with
                    .iter()
                    .filter(|&&(s, sz, c, cz)| {
                        let o = self.obj(c);
                        s == src
                            && sz == szcc
                            && o.zone == Zone::Exile
                            && o.zcc == cz
                            && self.def_of(c).types.creature
                    })
                    .map(|e| e.2)
                    .collect();
                let mut moved = Vec::new();
                for c in cards {
                    // A 1/1 Spirit as it enters (the object it becomes: one zone change on).
                    let next = self.obj(c).zcc + 1;
                    self.w5csm.spirits.push((c, next));
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        let o = self.obj_mut(c);
                        o.keyword_counters = o.keyword_counters.with(Keywords::FLYING);
                        self.counters_placed(p, 1);
                        self.counter_put_on(c);
                        moved.push(c);
                    }
                }
                let spirits = std::mem::take(&mut self.w5csm.spirits);
                self.w5csm.spirits = spirits
                    .into_iter()
                    .filter(|&(x, z)| self.obj(x).zcc == z)
                    .collect();
                self.entered_together(&moved);
            }
            W5cStdm1Effect::DestroyControllerAmasses { slot, subtype, def } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(id).controller;
                self.run_effect(item, legal, Effect::Destroy(slot));
                let power = if self.obj(id).zone == Zone::Battlefield {
                    self.power(id)
                } else {
                    self.obj(id).last_power // CR 608.2h
                };
                let n = power.clamp(0, 255) as u8;
                let mut next = vec![Effect::LaneW5cStdm1(W5cStdm1Effect::AmassFor {
                    seat: q as u8,
                    n,
                    subtype,
                    def,
                })];
                if q == p {
                    next.push(Effect::Draw {
                        who: crate::effect::Who::You,
                        n: 1,
                    });
                }
                if let Some(r) = self.resolving.as_mut() {
                    for e in next.into_iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W5cStdm1Effect::AmassFor {
                seat,
                n,
                subtype,
                def,
            } => {
                let q = seat as PlayerId;
                if self.w3cp_asks_amass(q, n, subtype) {
                    return;
                }
                let army = |g: &Game| g.creatures(q).find(|&c| g.has_subtype(c, "Army"));
                if army(self).is_none() {
                    self.create_token(q, def);
                }
                if let Some(a) = army(self) {
                    self.add_counters(a, n as i32);
                    if !self.has_subtype(a, subtype) {
                        self.obj_mut(a).extra_subtypes.push(subtype);
                    }
                }
            }
            W5cStdm1Effect::IfTargetLostLife {
                slot,
                then,
                otherwise,
            } => {
                let lost = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal.get(slot as usize).copied().unwrap_or(false) => {
                        self.life_lost_this_turn[q]
                    }
                    _ => return,
                };
                let branch = if lost { then } else { otherwise };
                if let Some(r) = self.resolving.as_mut() {
                    for &e in branch.iter().rev() {
                        r.remaining.push_front(e);
                    }
                }
            }
            W5cStdm1Effect::DoubleStrikeOrLifelink(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(id).zcc;
                    self.w5csm_ask(p, item.source, W5cStdm1Ask::DoubleStrikeOrLifelink(id, zcc));
                }
            }
        }
    }

    // ---- questions ----

    pub(super) fn w5csm_legal(&self, _p: PlayerId, _source: ObjId, k: W5cStdm1Ask) -> Vec<Action> {
        match k {
            W5cStdm1Ask::DoubleStrikeOrLifelink(..) => vec![Action::Mode(0), Action::Mode(1)],
        }
    }

    pub(super) fn w5csm_decide(&mut self, _source: ObjId, _p: PlayerId, k: W5cStdm1Ask, a: Action) {
        match k {
            W5cStdm1Ask::DoubleStrikeOrLifelink(id, zcc) => {
                let keywords = if a == Action::Mode(0) {
                    Keywords::DOUBLE_STRIKE
                } else {
                    Keywords::LIFELINK
                };
                let o = self.obj(id);
                if o.zone == Zone::Battlefield && o.zcc == zcc {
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
        }
    }
}
