//! Push 5 core, round 2 lane stdm2: pieces the parked Standard meta cards (main deck and sideboard)
//! asked for. Nothing here is read by a card that doesn't opt in, so no existing card or game
//! changes; every choice is the player's, through decisions that already exist.
//!
//! - **Turn-long rules** ([`W5cStdm2Effect::DamageCantBePreventedThisTurn`],
//!   [`W5cStdm2Effect::PlayersCantGainLifeThisTurn`]): "Damage can't be prevented this turn." (read
//!   where `Game::deal_damage` decides whether damage is unpreventable, the one place every
//!   prevention check sits behind, as Leyline of Punishment's) and "Players can't gain life this
//!   turn." (in `Game::gain_life`, beside Havoc Festival's). Each is a turn number in
//!   [`W5cStdm2State`], `None` until such a spell resolves.
//! - **Static conditions** ([`StaticCondition::W5cStdm2`] with a [`W5cStdm2Static`]), about the
//!   source's controller: "as long as you haven't cast a spell this turn", "as long as you've lost
//!   life this turn".
//! - **Void** ([`W5cStdm2Ext::void`] turns the record on; [`Condition::W5cStdm2`] with
//!   [`W5cStdm2If::Void`]): "if a nonland permanent left the battlefield this turn or a spell was
//!   warped this turn". The turn of each is recorded as it happens (`Game::move_to` as a nonland
//!   permanent leaves; the cast, for a spell cast for its warp cost, printed or Tannuk's), for
//!   every player, once a card in the game reads it.
//! - **Attack conditions checked as the trigger triggers** ([`W5cStdm2If::AttacksPlayerWithMostLife`],
//!   [`W5cStdm2If::YouHaveMostLife`], with [`W5cStdm2Ext::trigger_time_checks`]): "Whenever this
//!   creature attacks the player with the most life or tied for most life" and "Whenever this
//!   creature attacks while you have the most life or are tied for most life". They're trigger
//!   conditions, not intervening "if"s: checked as the trigger is put on the stack (right after
//!   attackers are declared, as lane post1's max speed triggers), not again as it resolves. A
//!   creature attacking a planeswalker or battle isn't attacking a player.
//! - **Printed web-slinging** ([`W5cStdm2Ext::web_slinging`], CR 702.188a): "You may cast this
//!   spell for [cost] if you also return a tapped creature you control to its owner's hand." One
//!   `Action::CastWith(card, creature)` per tapped creature, from the hand or the command zone, at
//!   the card's normal timing; the creature returns as the cost is paid and the spell is cast with
//!   `CastMode::alt`, whose cost is the web-slinging cost. As lane PD's granted web-slinging, it's
//!   not offered where a spell is cast without paying its mana cost.
//! - **A target restriction** (`Filter::w5c_stdm2`, in `Game::filter_extras_ok`):
//!   [`W5cStdm2Only::AbilityIsTriggered`], "target instant spell, sorcery spell, or triggered
//!   ability": an ability target must be a triggered ability (any controller's).
//! - **"That player" for a granted combat-damage trigger** ([`W5cStdm2Ext::granted_that_player`]):
//!   the trigger a spell grants ("Whenever this creature deals combat damage to a player, destroy
//!   target artifact that player controls") is about the player the creature dealt damage to.
//! - **Cast for its warp cost** ([`W5cStdm2Effect::GrantIfWarped`]): "If that creature was cast
//!   for its warp cost, it also gains ..." reads `Object::warped`, set only as a spell cast for its
//!   warp cost resolves (cleared when it leaves the battlefield).
//! - **Stagger** ([`W5cStdm2Effect::StaggerThatPlayer`]): "until your next turn, if a source would
//!   deal damage to that player or a permanent that player controls, it deals double that damage
//!   instead" — any source; each instance doubles again; it ends as the controller's next turn
//!   begins. "That player" is the trigger's `about`, else the player the source is attacking.
//! - **A search** ([`SearchFor::W5cStdm2AnyOfMvAtMost`]): cards of any of the kinds with mana
//!   value at most N ("artifact, creature, and/or enchantment cards with mana value 1 or less").
//! - **Becomes a creature type** ([`W5cStdm2Effect::BecomeTypeBaseEot`]): "until end of turn, target
//!   creature becomes a Citizen with base power and toughness 1/1": the new creature type replaces
//!   all its creature types (CR 205.1b); card types, supertypes and colors stay.
//! - **Sensational Save** ([`W5cStdm2Ext::web_counters`]): "If this was cast using web-slinging,
//!   it enters with X +1/+1 counters on it, where X is the mana value of the returned creature":
//!   the returned creature's mana value is kept with the spell as web-slinging's cost is paid.
//! - **Tap and stun the others** ([`W5cStdm2Effect::TapStunUnlessYours`]): "tap X target
//!   creatures. Put a stun counter on each of those creatures you don't control."
//! - **A batch trigger** ([`W5cStdm2When::PermanentCardsToYourGraveyard`]): "Whenever one or more
//!   permanent cards are put into your graveyard from anywhere": once per batch (flushed with the
//!   other graveyard batches), cards only (not tokens); with [`W5cStdm2If::HasMinusCounter`] as a
//!   condition checked as it triggers ("while this creature has a -1/-1 counter on it").
//! - **Enters tapped if it's not your turn** ([`W5cStdm2Ext::enters_tapped_unless_your_turn`]).
//! - **Healing damage** ([`W5cStdm2Ext::damage_heals_other_damage`]): "If damage would be dealt to
//!   [this creature], instead that damage is dealt, but all other damage already dealt to him is
//!   healed." The marked damage (and deathtouch damage) goes to zero just before the new damage is
//!   marked; damage that's prevented heals nothing (it's never dealt).
//! - **Effects** ([`Effect::LaneW5cStdm2`] with a [`W5cStdm2Effect`]): return this card from your
//!   graveyard with a finality counter; "then destroy all other creatures if its power is exactly
//!   N" (its power as it last existed if it's gone); "shuffle this and target creature into their
//!   owners' libraries"; "exile all attacking creatures target player controls; that player may
//!   search for that many basic lands"; "put its counters on target creature" (as it last existed,
//!   from a "When this dies" trigger).
//!
//! Caps:
//! - "Put its counters on target creature" moves the +1/+1, stun and keyword counters it had as
//!   it died (`Object::last_counters`, as Host of the Hereafter's `Effect::PutDeadCountersOn`);
//!   other kinds aren't remembered there.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_stdm2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cStdm2Ext {
    /// Its granted combat-damage triggers (`Effect::GrantCombatDamageTrigger`) know "that player":
    /// the damaged player is the trigger's `about`.
    pub granted_that_player: bool,
    /// Sensational Save: cast with web-slinging, it enters with +1/+1 counters equal to the
    /// returned creature's mana value.
    pub web_counters: bool,
    /// "Web-slinging [cost]" printed on the card.
    pub web_slinging: Option<ManaCost>,
    /// "This creature enters tapped if it's not your turn."
    pub enters_tapped_unless_your_turn: bool,
    /// "If damage would be dealt to [this creature], instead that damage is dealt, but all other
    /// damage already dealt to him is healed."
    pub damage_heals_other_damage: bool,
    /// It reads void ([`W5cStdm2If::Void`]): the game records what void asks.
    pub void: bool,
    /// Its triggers' [`W5cStdm2If`] attack conditions are checked only as they trigger.
    pub trigger_time_checks: bool,
}

impl W5cStdm2Ext {
    fn any(&self) -> bool {
        self.enters_tapped_unless_your_turn
            || self.damage_heals_other_damage
            || self.void
            || self.trigger_time_checks
            || self.web_slinging.is_some()
            || self.granted_that_player
            || self.web_counters
    }
}

/// The lane's target restriction (`Filter::w5c_stdm2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cStdm2Only {
    /// No restriction (every existing filter).
    #[default]
    Any,
    /// An ability target must be a triggered ability (spells aren't restricted by this).
    AbilityIsTriggered,
    /// An Equipment, instant or sorcery card.
    EquipmentInstantOrSorcery,
}

/// The lane's static conditions ([`StaticCondition::W5cStdm2`]), about the source's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm2Static {
    /// "as long as you haven't cast a spell this turn".
    NoSpellCastThisTurn,
    /// "as long as you've lost life this turn".
    LostLifeThisTurn,
}

/// The lane's conditions ([`Condition::W5cStdm2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm2If {
    /// Void: a nonland permanent left the battlefield this turn or a spell was warped this turn.
    Void,
    /// The source is attacking a player (not a planeswalker or battle) who has the most life or
    /// is tied for it.
    AttacksPlayerWithMostLife,
    /// You have the most life or are tied for it.
    YouHaveMostLife,
    /// You control a creature with power at least N ("attacks while you control a creature with
    /// power 4 or greater"), checked as the trigger triggers.
    YouControlPowerAtLeast(i32),
    /// The source has a -1/-1 counter on it, checked as the trigger triggers.
    HasMinusCounter,
}

/// The lane's triggers (`When::LaneW5cStdm2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm2When {
    /// "Whenever one or more permanent cards are put into your graveyard from anywhere."
    PermanentCardsToYourGraveyard,
}

/// The lane's effects ([`Effect::LaneW5cStdm2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cStdm2Effect {
    /// "Damage can't be prevented this turn."
    DamageCantBePreventedThisTurn,
    /// "Players can't gain life this turn."
    PlayersCantGainLifeThisTurn,
    /// "Return this card from your graveyard to the battlefield with a finality counter on it."
    ReturnSelfFromGraveyardFinality,
    /// "Then destroy all other creatures if its power is exactly N": the source's power now, or as
    /// it last existed on the battlefield if it has left.
    DestroyOtherCreaturesIfSourcePowerIs(i32),
    /// "Shuffle this creature and target creature [in the slot] into their owners' libraries."
    ShuffleSourceAndSlotIntoLibraries(u8),
    /// "Exile all attacking creatures target player [in the slot] controls. That player may search
    /// their library for that many basic land cards, put those cards onto the battlefield tapped,
    /// then shuffle."
    ExileAttackersOfSlotPlayerFetchBasics(u8),
    /// "When this creature dies, put its counters on target creature [in the slot]."
    PutSourceLastCountersOn(u8),
    /// Exile the graveyard card in `slot`; until the end of your next turn (CR 611.2c, your next
    /// turn counted around the table), you may play it.
    ExileGraveyardCardPlayableThroughYourNextTurn(u8),
    /// Note the cards in your hand now (before a discard), for
    /// [`W5cStdm2Effect::ReflexiveNonlandDiscarded`].
    NoteHand,
    /// "When you discard one or more nonland cards this way, [trigger number `n`]": the cards of
    /// the noted hand that have left it since (discarded, this resolution) are counted; with at
    /// least one nonland card among them the reflexive trigger is put on the stack with that count
    /// as its X ("up to that many targets", `Filter::up_to_x`).
    ReflexiveNonlandDiscarded(usize),
    /// The creature in `slot` gains `keywords` until end of turn if it was cast for its warp cost.
    GrantIfWarped { slot: u8, keywords: Keywords },
    /// The creature in `slot` gets +X/+X until end of turn, X the source's power, as it last
    /// existed on the battlefield if it has left (CR 608.2h).
    PumpBySourcePowerLastKnown(u8),
    /// Sacrifice the source (an Equipment); if it's sacrificed, trigger number `n` (a reflexive
    /// "when you do") goes on the stack with the creature it was attached to as `extra`.
    SacrificeSourceReflexiveWithAttached(usize),
    /// The creature in `extra` deals `n` damage to the target in `slot` (it's the source even if
    /// it has left the battlefield since).
    ExtraDealsDamageToSlot { slot: u8, n: i32 },
    /// Remove a -1/-1 counter from the source, if it has one.
    RemoveMinusCounterFromSelf,
    /// Tap the creature in `slot`; put a stun counter on it if you don't control it.
    TapStunUnlessYours(u8),
    /// Stagger: until your next turn, damage to "that player" or a permanent they control is
    /// doubled.
    StaggerThatPlayer,
    /// Until end of turn, the creature in `slot` becomes `subtype` (no other creature types) with
    /// base power and toughness `power`/`toughness`.
    BecomeTypeBaseEot {
        slot: u8,
        subtype: &'static str,
        power: i32,
        toughness: i32,
    },
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cStdm2State {
    /// Some card in the game has a [`W5cStdm2Ext`] piece (never cleared).
    pub on: bool,
    /// The turn a "Damage can't be prevented this turn" resolved.
    pub unpreventable_turn: Option<u32>,
    /// The turn a "Players can't gain life this turn" resolved.
    pub no_life_gain_turn: Option<u32>,
    /// The last turn a nonland permanent left the battlefield (recorded while `on`).
    pub nonland_left_turn: Option<u32>,
    /// The last turn a spell was cast for its warp cost (recorded while `on`).
    pub warped_turn: Option<u32>,
    /// The hand noted by [`W5cStdm2Effect::NoteHand`]: (player, cards with their zone counts).
    pub noted_hand: Option<(PlayerId, Vec<(ObjId, u32)>)>,
    /// Stagger instances: (the player whose damage is doubled, the controller whose next turn ends
    /// it).
    pub stagger: Vec<(PlayerId, PlayerId)>,
    /// Spells cast with printed web-slinging: (card, its zone count on the stack, the returned
    /// creature's mana value).
    pub web_cast: Vec<(ObjId, u32, u32)>,
    /// Permanent cards put into each player's graveyard since the last batch.
    pub permanent_cards_to_graveyard: [bool; MAX_SEATS],
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5csm2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5csm2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_stdm2.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cStdm2(_)))
        });
    }

    /// Whether damage can't be prevented now (a resolved "this turn" effect).
    pub(super) fn w5csm2_unpreventable(&self) -> bool {
        self.w5csm2.unpreventable_turn == Some(self.turn)
    }

    /// Whether players can't gain life now (a resolved "this turn" effect).
    pub(super) fn w5csm2_no_life_gain(&self) -> bool {
        self.w5csm2.no_life_gain_turn == Some(self.turn)
    }

    /// `Filter::w5c_stdm2` for object `id`.
    pub(super) fn w5csm2_filter_ok(&self, only: W5cStdm2Only, id: ObjId) -> bool {
        match only {
            W5cStdm2Only::Any => true,
            W5cStdm2Only::EquipmentInstantOrSorcery => {
                let t = self.types_of(id);
                t.instant || t.sorcery || self.has_subtype(id, "Equipment")
            }
            W5cStdm2Only::AbilityIsTriggered => {
                self.obj(id).zone == Zone::Stack
                    || self
                        .ability_on_stack(id)
                        .is_some_and(|n| matches!(self.items[n].kind, StackKind::Trigger(_)))
            }
        }
    }

    /// The printed web-slinging cost of card `c`, if it has one.
    pub(super) fn w5csm2_web_cost(&self, c: ObjId) -> Option<ManaCost> {
        self.def_of(c).lp_pb.w5c_stdm2.web_slinging
    }

    /// Whether `CastWith(c, x)` by `p` is a printed web-slinging cast: `x` is a tapped creature `p`
    /// controls, and the card has no cast of its own with `x`.
    pub(super) fn w5csm2_web_slings(&self, p: PlayerId, c: ObjId, x: ObjId) -> bool {
        matches!(self.obj(c).zone, Zone::Hand | Zone::Command)
            && self.obj(c).owner == p
            && self.w5csm2_web_cost(c).is_some()
            && self.obj(x).zone == Zone::Battlefield
            && self.obj(x).controller == p
            && self.obj(x).tapped
            && self.types_of(x).creature
            && !self
                .cast_modes(p, c, false)
                .iter()
                .any(|(a, _)| *a == Action::CastWith(c, x))
    }

    /// Pays printed web-slinging's cost for `c` (returning `x`) and casts it, keeping the returned
    /// creature's mana value for Sensational Save.
    pub(super) fn w5csm2_web_cast(&mut self, p: PlayerId, c: ObjId, x: ObjId) {
        let mv = self.def_of(x).cost.mana_value();
        if self.obj(x).zone == Zone::Battlefield {
            self.move_to(x, Zone::Hand);
        }
        self.cast(
            p,
            c,
            CastMode {
                alt: true,
                ..CastMode::default()
            },
        );
        if self.def_of(c).lp_pb.w5c_stdm2.web_counters && self.obj(c).zone == Zone::Stack {
            let zcc = self.obj(c).zcc;
            self.w5csm2.web_cast.retain(|e| e.0 != c);
            self.w5csm2.web_cast.push((c, zcc, mv));
        }
    }

    /// `id` entered the battlefield: Sensational Save's counters, if it was cast with web-slinging.
    pub(super) fn w5csm2_entered(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let Some(pos) = self
            .w5csm2
            .web_cast
            .iter()
            .position(|e| e.0 == id && e.1 + 1 == zcc)
        else {
            return;
        };
        let (_, _, mv) = self.w5csm2.web_cast.remove(pos);
        self.enter_add_counters(id, mv as i32);
    }

    /// Printed web-slinging casts `p` could make now (`Game::priority_actions`).
    pub(super) fn w5csm2_web_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        let tapped: Vec<ObjId> = self.creatures(p).filter(|&x| self.obj(x).tapped).collect();
        if tapped.is_empty() {
            return;
        }
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let flash_all = self.permanents(p).any(|x| self.def_of(x).grants_flash);
        let cards: Vec<ObjId> = self.players[p]
            .hand
            .iter()
            .copied()
            .chain(self.command.iter().copied().filter(|&c| self.obj(c).owner == p))
            .filter(|&c| self.w5csm2_web_cost(c).is_some())
            .collect();
        for c in cards {
            let d = self.def_of(c);
            if !(sorcery_timing || flash_all || d.types.instant || d.keywords.has(Keywords::FLASH)) {
                continue;
            }
            if let Some(ability) = &d.spell {
                if !self.trigger_can_target(&Game::casting(c, p), ability) {
                    continue;
                }
            }
            let alt = CastMode {
                alt: true,
                ..CastMode::default()
            };
            if !self.mode_affordable(p, c, alt) {
                continue;
            }
            for &x in &tapped {
                if !v.contains(&Action::CastWith(c, x)) && self.w5csm2_web_slings(p, c, x) {
                    v.push(Action::CastWith(c, x));
                }
            }
        }
    }

    /// Stagger's doubling of damage to `target` (1 without it).
    pub(super) fn w5csm2_damage_doubling(&self, target: Target) -> i32 {
        let q = match target {
            Target::Player(q) => q,
            Target::Object(id) => self.obj(id).controller,
        };
        let n = self.w5csm2.stagger.iter().filter(|e| e.0 == q).count();
        1 << n.min(10)
    }

    /// `active`'s turn began: their staggers end.
    pub(super) fn w5csm2_turn_began(&mut self, active: PlayerId) {
        self.w5csm2.stagger.retain(|e| e.1 != active);
    }

    /// Card `id` was put into `owner`'s graveyard from another zone.
    pub(super) fn w5csm2_to_graveyard(&mut self, id: ObjId, owner: PlayerId) {
        if self.def_of(id).types.is_permanent() {
            self.w5csm2.permanent_cards_to_graveyard[owner] = true;
        }
    }

    /// The batch triggers, once per player whose graveyard got permanent cards.
    pub(super) fn w5csm2_flush(&mut self) {
        for p in self.seats() {
            if std::mem::take(&mut self.w5csm2.permanent_cards_to_graveyard[p]) {
                self.fire(
                    p,
                    When::LaneW5cStdm2(W5cStdm2When::PermanentCardsToYourGraveyard),
                    None,
                );
            }
        }
    }

    /// The lane's conditions.
    pub(super) fn w5csm2_condition(&self, c: W5cStdm2If, p: PlayerId, src: ObjId) -> bool {
        let most = self
            .seats()
            .filter(|&q| !self.players[q].lost)
            .map(|q| self.players[q].life)
            .max()
            .unwrap_or(0);
        match c {
            W5cStdm2If::AttacksPlayerWithMostLife => self.combat.as_ref().is_some_and(|c| {
                c.attackers.contains(&src) && !c.at_planeswalker.iter().any(|e| e.0 == src) && {
                    let d = self.defending_player(src);
                    self.players[d].life >= most
                }
            }),
            W5cStdm2If::YouHaveMostLife => self.players[p].life >= most,
            W5cStdm2If::YouControlPowerAtLeast(n) => self.creatures(p).any(|c| self.power(c) >= n),
            W5cStdm2If::HasMinusCounter => {
                let o = self.obj(src);
                o.zone == Zone::Battlefield && o.counters < 0
            }
            W5cStdm2If::Void => {
                let now = Some(self.turn);
                self.w5csm2.nonland_left_turn == now || self.w5csm2.warped_turn == now
            }
        }
    }

    /// Whether a resolving trigger's condition is one of the lane's checked only as it triggered.
    pub(super) fn w5csm2_checked_as_triggered(&self, item: &StackItem) -> bool {
        matches!(
            self.ability_of(item).condition,
            Some(Condition::W5cStdm2(
                W5cStdm2If::AttacksPlayerWithMostLife
                    | W5cStdm2If::YouHaveMostLife
                    | W5cStdm2If::YouControlPowerAtLeast(_)
                    | W5cStdm2If::HasMinusCounter
            ))
        )
    }

    /// The lane's static conditions, for the static of `src`.
    pub(super) fn w5csm2_static_condition(&self, c: W5cStdm2Static, src: ObjId) -> bool {
        let p = self.obj(src).controller;
        match c {
            W5cStdm2Static::NoSpellCastThisTurn => self.spells_cast[p] == 0,
            W5cStdm2Static::LostLifeThisTurn => self.life_lost_this_turn[p],
        }
    }

    /// Whether permanent `id` enters tapped under `p` for this lane's text.
    pub(super) fn w5csm2_enters_tapped(&self, id: ObjId, p: PlayerId) -> bool {
        self.def_of(id).lp_pb.w5c_stdm2.enters_tapped_unless_your_turn && self.active != p
    }

    /// Damage is about to be marked on creature `id`: a "damage heals the other damage" creature
    /// loses the damage already marked on it.
    pub(super) fn w5csm2_before_damage(&mut self, id: ObjId) {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield
            && self.def_of(id).lp_pb.w5c_stdm2.damage_heals_other_damage
            && !self.lost_abilities(id)
        {
            let o = self.obj_mut(id);
            o.damage = 0;
            o.deathtouched = false;
        }
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5csm2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cStdm2Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W5cStdm2Effect::DamageCantBePreventedThisTurn => self.w5csm2.unpreventable_turn = Some(self.turn),
            W5cStdm2Effect::PlayersCantGainLifeThisTurn => self.w5csm2.no_life_gain_turn = Some(self.turn),
            W5cStdm2Effect::ReturnSelfFromGraveyardFinality => {
                if self.obj(src).zone == Zone::Graveyard {
                    self.move_to_under(src, p);
                    if self.obj(src).zone == Zone::Battlefield {
                        self.obj_mut(src).finality = true;
                    }
                }
            }
            W5cStdm2Effect::DestroyOtherCreaturesIfSourcePowerIs(n) => {
                let o = self.obj(src);
                let here = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
                let power = if here { self.power(src) } else { o.last_power };
                if power != n {
                    return;
                }
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && !(here && c == src))
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
            W5cStdm2Effect::ShuffleSourceAndSlotIntoLibraries(slot) => {
                let mut owners: Vec<PlayerId> = Vec::new();
                let o = self.obj(src);
                if o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    owners.push(o.owner);
                    self.move_to(src, Zone::Library);
                }
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        owners.push(self.obj(id).owner);
                        self.move_to(id, Zone::Library);
                    }
                }
                owners.dedup();
                for q in owners {
                    self.shuffle_library(q);
                }
            }
            W5cStdm2Effect::ExileAttackersOfSlotPlayerFetchBasics(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let attackers: Vec<ObjId> = self
                    .combat
                    .as_ref()
                    .map(|c| c.attackers.clone())
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|&c| {
                        let o = self.obj(c);
                        o.zone == Zone::Battlefield && o.controller == q
                    })
                    .collect();
                let mut n = 0u8;
                for c in attackers {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        n = n.saturating_add(1);
                    }
                }
                if n > 0 {
                    // "may search": finding nothing (or fewer) is the player's choice (CR 701.19b).
                    self.ask(
                        q,
                        Decision::Search {
                            what: SearchFor::BasicLand,
                            to: SearchTo::Battlefield { tapped: true },
                            left: n,
                        },
                    );
                }
            }
            W5cStdm2Effect::ExileGraveyardCardPlayableThroughYourNextTurn(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone == Zone::Graveyard {
                    let until = self.next_turn_of(p);
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.obj_mut(c).playable = Some((p, until));
                    }
                }
            }
            W5cStdm2Effect::NoteHand => {
                let cards = self.players[p]
                    .hand
                    .iter()
                    .map(|&c| (c, self.obj(c).zcc))
                    .collect();
                self.w5csm2.noted_hand = Some((p, cards));
            }
            W5cStdm2Effect::ReflexiveNonlandDiscarded(n) => {
                let Some((q, cards)) = self.w5csm2.noted_hand.take() else {
                    return;
                };
                let gone = cards
                    .iter()
                    .filter(|&&(c, zcc)| !(self.players[q].hand.contains(&c) && self.obj(c).zcc == zcc))
                    .filter(|&&(c, _)| !self.def_of(c).types.land)
                    .count();
                if gone == 0 {
                    return;
                }
                self.triggered.push(StackItem {
                    source: src,
                    controller: p,
                    kind: StackKind::Trigger(n),
                    targets: Vec::new(),
                    kicked: false,
                    flashback: false,
                    extra: None,
                    mode: None,
                    amount: gone as i32,
                    alt: false,
                    x: gone.min(255) as u8,
                    division: Vec::new(),
                    source_zcc: None,
                    about: None,
                });
            }
            W5cStdm2Effect::GrantIfWarped { slot, keywords } => {
                let warped = Game::slot_object(item, legal, slot).is_some_and(|c| self.obj(c).warped);
                if warped {
                    self.run_effect(item, legal, Effect::Grant { slot, keywords });
                }
            }
            W5cStdm2Effect::PumpBySourcePowerLastKnown(slot) => {
                let o = self.obj(src);
                let here = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
                let x = if here { self.power(src) } else { o.last_power };
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power: x,
                        toughness: x,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W5cStdm2Effect::TapStunUnlessYours(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).controller == p {
                    self.run_effect(item, legal, Effect::Tap(slot));
                } else {
                    self.run_effect(item, legal, Effect::TapAndStun(slot));
                }
            }
            W5cStdm2Effect::SacrificeSourceReflexiveWithAttached(n) => {
                let o = self.obj(src);
                if o.zone != Zone::Battlefield
                    || item.source_zcc.is_some_and(|z| z != o.zcc)
                    || self.cant_be_sacrificed(src)
                {
                    return;
                }
                let creature = o
                    .attached_to
                    .filter(|&(c, z)| self.obj(c).zcc == z)
                    .map(|(c, _)| c);
                self.move_to(src, Zone::Graveyard);
                self.sacrificed(src, p);
                let Some(c) = creature else {
                    return; // nothing was equipped: no creature to deal the damage
                };
                self.triggered.push(StackItem {
                    source: src,
                    controller: p,
                    kind: StackKind::Trigger(n),
                    targets: Vec::new(),
                    kicked: false,
                    flashback: false,
                    extra: Some(c),
                    mode: None,
                    amount: 0,
                    alt: false,
                    x: 0,
                    division: Vec::new(),
                    source_zcc: None,
                    about: None,
                });
            }
            W5cStdm2Effect::ExtraDealsDamageToSlot { slot, n } => {
                let (Some(c), true) = (item.extra, legal.get(slot as usize).copied().unwrap_or(false)) else {
                    return;
                };
                let to = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) => Target::Player(q),
                    Some(&Chosen::Object(id, _)) => Target::Object(id),
                    None => return,
                };
                self.deal_damage(c, to, n);
            }
            W5cStdm2Effect::RemoveMinusCounterFromSelf => {
                let o = self.obj(src);
                if o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc) && o.counters < 0
                {
                    self.obj_mut(src).counters += 1;
                }
            }
            W5cStdm2Effect::StaggerThatPlayer => {
                let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&src));
                let q = item
                    .about
                    .or_else(|| attacking.then(|| self.defending_player(src)));
                let q = q.or_else(|| {
                    (self.n_players() == 2)
                        .then(|| self.opponents(p).next())
                        .flatten()
                });
                if let Some(q) = q {
                    self.w5csm2.on = true; // the doubling and its end read the state from now on
                    self.w5csm2.stagger.push((q, p));
                }
            }
            W5cStdm2Effect::BecomeTypeBaseEot {
                slot,
                subtype,
                power,
                toughness,
            } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let change = TypeChange {
                            turn: self.turn,
                            base_pt: Some((power, toughness)),
                            w5csm2_only_type: Some(subtype),
                            ..TypeChange::default()
                        };
                        self.add_type_change(id, change);
                    }
                }
            }
            W5cStdm2Effect::PutSourceLastCountersOn(slot) => {
                let it = StackItem {
                    extra: Some(src),
                    ..item.clone()
                };
                self.run_effect(&it, legal, Effect::PutDeadCountersOn(slot));
            }
        }
    }
}
