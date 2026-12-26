//! Push 5 core, round 2 lane oth2: pieces for parked demand cards ([needs:other]). Nothing here is
//! read by a card that doesn't opt in, so no existing card or game changes; every choice is the
//! player's, through decisions that already exist.
//!
//! - **Evasion** ([`W5cOth2Ext`], hooked into `Game::can_block` behind [`W5cOth2State::on`]): "This
//!   creature can't be blocked by white creatures." (`unblockable_by_color`), "can't be blocked
//!   except by creatures with flying" (`unblockable_except_flying`: reach doesn't help), "can't be
//!   blocked by artifact creatures" (`unblockable_by_artifact_creatures`). Each is gone while the
//!   creature has lost its abilities.
//! - **Targeting** (`untargetable_by_opponents_artifact_abilities`, in `Game::slot_ok`): "This
//!   creature can't be the target of abilities from artifact sources your opponents control." (an
//!   activated or triggered ability whose source is an artifact, controlled by an opponent of the
//!   creature's controller; spells aren't stopped).
//! - **Damage doublers** (`doubles_damage`, in `Game::damage_doubling`): "If a source you control
//!   [of a kind] would deal damage to a permanent or player, it deals double that damage instead."
//!   Every source ([`W5cOth2Sources::All`]), a source with a subtype ("a Wizard you control"), a
//!   source of the creature type chosen as this permanent entered (`Object::chosen_type`), or a
//!   creature with a +1/+1 counter on it. Each such permanent doubles once; they multiply with the
//!   engine's other doublers, before its "plus N" replacements (as the existing doublers do).
//! - **Draws** (`draws_two_instead`, in `Game::draw_now`): "If you would draw a card, draw two cards
//!   instead." Each such permanent doubles a draw once, together with Vnwxt's max speed doubling
//!   and Alhammarret's Archive's (when it applies): two of them draw four.
//! - **Casting** (`cant_cast_in_first_turns`, in `Game::cast_modes`): "You can't cast [this] during
//!   your first, second, or third turns of the game." Its owner's turns begun are counted from the
//!   moment the card is in the game (decks: the start), extra turns included.
//! - **Target restrictions** ([`W5cOth2Only`], `Filter::w5c_oth2`, in `Game::filter_extras_ok`):
//!   "target creature or Spacecraft" (with `Filter::artifacts`), "target creature or enchantment
//!   card", "creature and/or planeswalker cards", "creature or Vehicle card" (graveyard targets).
//! - **Effects** ([`Effect::LaneW5cOth2`] with a [`W5cOth2Effect`]): Gomazoa's "Put this creature and
//!   each creature it's blocking on top of their owners' libraries, then those players shuffle.";
//!   destroy the tokens just created at the beginning of the next end step; sacrifice them at the
//!   beginning of the end step on your next turn; each player reveals their top card, loses life
//!   equal to its mana value and puts it into their hand; creatures a player controls gain all
//!   creature types until end of turn; exile a permanent, its controller may search for a basic
//!   land card to their hand.
//!
//! Caps:
//! - The delayed destroy and sacrifice happen as the end step begins, with the engine's other
//!   "at the beginning of the next end step" effects, not as triggers on the stack (the engine's
//!   way for `sacrifice_at_end`).
//! - "Draw two cards instead" (Mr. Spock) is applied in a fixed engine order against the other draw
//!   replacements, not in the order the drawing player would choose (CR 616.1; the choice is
//!   missing, as for Vnwxt's in lane post1): Notion Thief and Words of War are checked first
//!   (`Game::draw_now`), and the replacement draws are drawn at once (`t9.no_defer`), so dredge and
//!   Out of the Tombs are offered for the draw being replaced, not for each replacement draw.
//! - Gomazoa: the creatures it's blocking are recorded as its ability is activated
//!   (`W5cOth2State::tucks`), so they still go to their owners' libraries if Gomazoa has left the
//!   battlefield by the time it resolves (its ruling; last known information).

use super::*;

/// Which sources a [`W5cOth2Ext::doubles_damage`] permanent doubles (always ones its controller
/// controls).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth2Sources {
    /// Every source you control (Angrath's Marauders).
    All,
    /// A source you control with this subtype ("a Wizard you control").
    Subtype(&'static str),
    /// A source you control of the creature type chosen as the doubler entered.
    ChosenType,
    /// A creature you control with a +1/+1 counter on it.
    CreatureWithPlusCounter,
}

/// The lane's text on a card (`LpPbExt::w5c_oth2`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cOth2Ext {
    /// "This creature can't be blocked by [color] creatures." (WUBRG index)
    pub unblockable_by_color: Option<u8>,
    /// "This creature can't be blocked except by creatures with flying."
    pub unblockable_except_flying: bool,
    /// "This creature can't be blocked by artifact creatures."
    pub unblockable_by_artifact_creatures: bool,
    /// "This creature can't be the target of abilities from artifact sources your opponents
    /// control."
    pub untargetable_by_opponents_artifact_abilities: bool,
    /// "If a source you control [of this kind] would deal damage to a permanent or player, it deals
    /// double that damage instead."
    pub doubles_damage: Option<W5cOth2Sources>,
    /// "If you would draw a card, draw two cards instead."
    pub draws_two_instead: bool,
    /// "You can't cast this during your first, second, or third turns of the game." (3)
    pub cant_cast_in_first_turns: u8,
}

impl W5cOth2Ext {
    fn any(&self) -> bool {
        self.unblockable_by_color.is_some()
            || self.unblockable_except_flying
            || self.unblockable_by_artifact_creatures
            || self.untargetable_by_opponents_artifact_abilities
            || self.doubles_damage.is_some()
            || self.draws_two_instead
            || self.cant_cast_in_first_turns > 0
    }
}

/// A target restriction (`Filter::w5c_oth2`); for a card off the battlefield its card types count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cOth2Only {
    /// No restriction (every existing filter).
    #[default]
    Any,
    /// A creature, or a permanent or card with this subtype ("creature or Spacecraft", "creature or
    /// Vehicle card").
    CreatureOrSubtype(&'static str),
    /// A creature or an enchantment ("creature or enchantment card").
    CreatureOrEnchantment,
    /// A creature or a planeswalker ("creature and/or planeswalker cards").
    CreatureOrPlaneswalker,
    /// Any permanent: as a target it adds nothing, but an Aura with it fits on every permanent
    /// ("Enchant permanent", CR 303.4d; the Aura check reads only creature, land, planeswalker and
    /// artifact otherwise).
    AnyPermanent,
}

/// The lane's effects ([`Effect::LaneW5cOth2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth2Effect {
    /// "Put this creature and each creature it's blocking on top of their owners' libraries, then
    /// those players shuffle." (Gomazoa; the source only if it's still the same object.)
    TuckSelfAndBlocked,
    /// "Destroy it at the beginning of the next end step." (the tokens just created).
    DoomCreatedAtNextEnd,
    /// "At the beginning of the end step on your next turn, sacrifice that token." (the tokens just
    /// created; you sacrifice them only if you still control them).
    SacrificeCreatedAtYourNextEnd,
    /// "Each player reveals the top card of their library, loses life equal to that card's mana
    /// value, then puts it into their hand."
    EachPlayerRevealsTopLosesManaValueToHand,
    /// Creatures these players control gain all creature types until end of turn (the ones they
    /// control as it resolves, CR 611.2c).
    AllCreatureTypesEot(Who),
    /// "Exile target [permanent]. Its controller may search their library for a basic land card,
    /// reveal it, put it into their hand, then shuffle." (the permanent in this slot).
    ExileThenControllerMayFetchBasic(u8),
}

/// A Gomazoa activation's record: (the source, its zone-change count, the creatures it was blocking
/// with theirs).
pub type W5cOth2Tuck = (ObjId, u32, Vec<(ObjId, u32)>);

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cOth2State {
    /// Some card in the game has a [`W5cOth2Ext`] piece (never cleared).
    pub on: bool,
    /// Turns each player has begun since `on` was set.
    pub turns: Seats<u32>,
    /// Tokens to destroy at the beginning of the next end step: (it, its zone-change count).
    pub destroy_at_end: Vec<(ObjId, u32)>,
    /// Tokens to sacrifice at the beginning of the end step on their player's next turn: (it, its
    /// zone-change count, the player, the turn it was made in).
    pub sacrifice_at_your_next_end: Vec<(ObjId, u32, PlayerId, u32)>,
    /// Gomazoa activations on the stack, newest last: (the source, its zone-change count, the
    /// creatures it was blocking with theirs), recorded as the ability is activated so the blocked
    /// creatures still move if the source has left (last known information, Gomazoa's ruling).
    pub tucks: Vec<W5cOth2Tuck>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5co2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5co2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_oth2.any()
                || f.activated.iter().any(|a| {
                    a.ability
                        .effects
                        .contains(&Effect::LaneW5cOth2(W5cOth2Effect::TuckSelfAndBlocked))
                })
        });
    }

    /// Ability `n` of `id` is being activated (`Game::activate`): a Gomazoa ability records the
    /// creatures its source is blocking now.
    pub(super) fn w5co2_activating(&mut self, id: ObjId, n: usize) {
        let tuck = Effect::LaneW5cOth2(W5cOth2Effect::TuckSelfAndBlocked);
        if !self.activated_of(id, n).ability.effects.contains(&tuck) {
            return;
        }
        let blocked: Vec<(ObjId, u32)> = self
            .combat
            .as_ref()
            .map(|c| {
                c.blocks
                    .iter()
                    .filter(|&&(b, _)| b == id)
                    .map(|&(_, a)| (a, self.obj(a).zcc))
                    .collect()
            })
            .unwrap_or_default();
        let zcc = self.obj(id).zcc;
        self.w5co2.tucks.push((id, zcc, blocked));
    }

    /// A turn began for `active` (`Game::begin_next_turn`).
    pub(super) fn w5co2_turn_began(&mut self, active: PlayerId) {
        self.w5co2.turns[active] += 1;
    }

    /// Whether `blocker` can't block `attacker` by the attacker's lane text.
    pub(super) fn w5co2_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let e = &self.def_of(attacker).lp_pb.w5c_oth2;
        if !(e.unblockable_by_color.is_some()
            || e.unblockable_except_flying
            || e.unblockable_by_artifact_creatures)
            || self.lost_abilities(attacker)
        {
            return false;
        }
        e.unblockable_by_color
            .is_some_and(|c| self.colors_of(blocker)[c as usize % 5])
            || (e.unblockable_except_flying && !self.keywords(blocker).has(Keywords::FLYING))
            || (e.unblockable_by_artifact_creatures && self.types_of(blocker).artifact)
    }

    /// Whether `x` can't be targeted by `item` by its lane text (Species 8472).
    pub(super) fn w5co2_untargetable(&self, item: &StackItem, x: ObjId) -> bool {
        let o = self.obj(x);
        !matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
            && o.zone == Zone::Battlefield
            && self
                .def_of(x)
                .lp_pb
                .w5c_oth2
                .untargetable_by_opponents_artifact_abilities
            && !self.lost_abilities(x)
            && self.opponents(o.controller).any(|q| q == item.controller)
            && self.types_of(item.source).artifact
    }

    /// The lane's damage doubling for damage `source` deals (1 without a doubler).
    pub(super) fn w5co2_doubling(&self, source: ObjId) -> i32 {
        let c = self.obj(source).controller;
        let n = self
            .permanents(c)
            .filter(|&x| !self.lost_abilities(x))
            .filter(|&x| {
                self.def_of(x)
                    .lp_pb
                    .w5c_oth2
                    .doubles_damage
                    .is_some_and(|k| self.w5co2_source_is(x, k, source))
            })
            .count();
        1 << n.min(10)
    }

    /// Whether `source` is of kind `k` for doubler `x`.
    fn w5co2_source_is(&self, x: ObjId, k: W5cOth2Sources, source: ObjId) -> bool {
        match k {
            W5cOth2Sources::All => true,
            W5cOth2Sources::Subtype(s) => self.has_subtype(source, s),
            W5cOth2Sources::ChosenType => self
                .obj(x)
                .chosen_type
                .as_deref()
                .is_some_and(|t| !t.is_empty() && self.has_subtype(source, t)),
            W5cOth2Sources::CreatureWithPlusCounter => {
                let o = self.obj(source);
                o.zone == Zone::Battlefield && self.types_of(source).creature && o.counters > 0
            }
        }
    }

    /// How many "draw two cards instead" permanents `p` controls.
    pub(super) fn w5co2_draw_doublers(&self, p: PlayerId) -> u32 {
        self.permanents(p)
            .filter(|&x| self.def_of(x).lp_pb.w5c_oth2.draws_two_instead && !self.lost_abilities(x))
            .count() as u32
    }

    /// Whether `p` can't cast card `c` now by its lane text.
    pub(super) fn w5co2_cast_locked(&self, p: PlayerId, c: ObjId) -> bool {
        let n = self.def_of(c).lp_pb.w5c_oth2.cant_cast_in_first_turns;
        n > 0 && self.w5co2.turns[p] <= u32::from(n) && self.active == p
    }

    /// Whether `id` passes `only`.
    pub(super) fn w5co2_target_ok(&self, only: W5cOth2Only, id: ObjId) -> bool {
        let t = self.types_of(id);
        match only {
            W5cOth2Only::Any => true,
            W5cOth2Only::CreatureOrSubtype(s) => t.creature || self.has_subtype(id, s),
            W5cOth2Only::CreatureOrEnchantment => t.creature || t.enchantment,
            W5cOth2Only::CreatureOrPlaneswalker => t.creature || t.planeswalker,
            W5cOth2Only::AnyPermanent => true,
        }
    }

    /// Whether an Aura whose enchant filter carries `only` (not `Any`) may stay on `host` (CR 303.4d,
    /// from the state-based Aura check).
    pub(super) fn w5co2_aura_fits(&self, only: W5cOth2Only, host: ObjId) -> bool {
        self.w5co2_target_ok(only, host)
    }

    /// The end step began (`a` the active player): the delayed destroys and sacrifices.
    pub(super) fn w5co2_end_step(&mut self, a: PlayerId) {
        // A Gomazoa activation countered or never resolved leaves its record (combat is over).
        self.w5co2.tucks.clear();
        for (c, zcc) in std::mem::take(&mut self.w5co2.destroy_at_end) {
            let o = self.obj(c);
            if o.zcc == zcc && o.zone == Zone::Battlefield {
                self.destroy(c);
            }
        }
        let turn = self.turn;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w5co2.sacrifice_at_your_next_end)
            .into_iter()
            .partition(|&(_, _, p, t)| p == a && t < turn);
        self.w5co2.sacrifice_at_your_next_end = wait;
        for (c, zcc, p, _) in due {
            if self.obj(c).zcc == zcc {
                self.sacrifice_chosen(p, &[c]);
            }
        }
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5co2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cOth2Effect) {
        // A lane effect resolving turns the lane's hooks on (the end step's delayed removals).
        self.w5co2.on = true;
        let p = item.controller;
        match e {
            W5cOth2Effect::ExileThenControllerMayFetchBasic(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(id).controller;
                    self.move_to(id, Zone::Exile);
                    // "may search": the search itself allows finding nothing (CR 701.19b).
                    let d = Decision::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Hand,
                        left: 1,
                    };
                    self.ask(q, d);
                }
            }
            W5cOth2Effect::TuckSelfAndBlocked => {
                let src = item.source;
                // The record made as this ability was activated (the newest for this source: the
                // stack resolves newest first).
                let rec = self
                    .w5co2
                    .tucks
                    .iter()
                    .rposition(|t| t.0 == src)
                    .map(|i| self.w5co2.tucks.remove(i));
                let o = self.obj(src);
                let zcc = rec.as_ref().map_or(o.zcc, |r| r.1);
                let here = o.zone == Zone::Battlefield && o.zcc == zcc;
                let mut moving: Vec<ObjId> = Vec::new();
                if here {
                    moving.push(src);
                }
                // "each creature it's blocking": as it last existed on the battlefield if it has left
                // (Gomazoa's ruling); the creatures it still blocks otherwise.
                let mut blocked: Vec<(ObjId, u32)> = rec.map(|r| r.2).unwrap_or_default();
                if here {
                    if let Some(c) = &self.combat {
                        blocked.retain(|&(a, _)| c.blocks.contains(&(src, a)));
                        for &(b, a) in &c.blocks {
                            if b == src && !blocked.iter().any(|x| x.0 == a) {
                                blocked.push((a, self.obj(a).zcc));
                            }
                        }
                    }
                }
                for (a, z) in blocked {
                    let x = self.obj(a);
                    if x.zone == Zone::Battlefield && x.zcc == z && !moving.contains(&a) {
                        moving.push(a);
                    }
                }
                let mut owners: Vec<PlayerId> = Vec::new();
                for c in moving {
                    let owner = self.obj(c).owner;
                    self.move_to(c, Zone::Library);
                    if self.obj(c).zone == Zone::Library && !owners.contains(&owner) {
                        owners.push(owner);
                    }
                }
                for q in owners {
                    self.shuffle_library(q);
                }
            }
            W5cOth2Effect::DoomCreatedAtNextEnd => {
                for id in self.last_created.clone() {
                    if self.obj(id).zone == Zone::Battlefield {
                        let zcc = self.obj(id).zcc;
                        self.w5co2.destroy_at_end.push((id, zcc));
                    }
                }
            }
            W5cOth2Effect::SacrificeCreatedAtYourNextEnd => {
                let turn = self.turn;
                for id in self.last_created.clone() {
                    if self.obj(id).zone == Zone::Battlefield {
                        let zcc = self.obj(id).zcc;
                        self.w5co2.sacrifice_at_your_next_end.push((id, zcc, p, turn));
                    }
                }
            }
            W5cOth2Effect::EachPlayerRevealsTopLosesManaValueToHand => {
                let seats: Vec<PlayerId> = self.seats().filter(|&q| !self.players[q].lost).collect();
                for q in seats {
                    let Some(card) = self.players[q].library.last().copied() else {
                        continue;
                    };
                    let mv = self.def_of(card).cost.mana_value() as i32;
                    if mv > 0 {
                        self.lose_life(q, mv);
                    }
                    self.move_to(card, Zone::Hand);
                }
            }
            W5cOth2Effect::AllCreatureTypesEot(who) => {
                let players = self.players_for(item, legal, who);
                let ids: Vec<ObjId> = players
                    .into_iter()
                    .flat_map(|q| self.creatures(q).collect::<Vec<_>>())
                    .collect();
                let turn = self.turn;
                for id in ids {
                    let change = TypeChange {
                        turn,
                        all_creature_types: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(id, change);
                }
            }
        }
    }
}
