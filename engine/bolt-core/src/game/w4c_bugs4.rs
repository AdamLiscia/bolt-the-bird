//! Push 4 core, lane bugs4: faults in live cards. Tests in bolt-cards/tests/w4_c_bugs4.rs.
//!
//! - An Aura or Equipment that says the creature "has" a triggered ability ([`W4cBugs4Ext`]): the
//!   creature is that ability's source, so its controller controls the trigger (CR 603.3a), and "you"
//!   in it is that player. The trigger itself stays on the Aura or Equipment in this engine.
//! - "[...] defending player controls" on an Equipment: `StackItem::about` is the player the equipped
//!   creature attacks, for `Filter::lppa_about_controls` (CR 508.5).
//! - A player's "hexproof from [color]" and protection from a card type are checked again as a spell or
//!   ability resolves (CR 608.2b, 702.11c, 702.16b).
//! - Windcrag Siege, Roaming Throne, Delney and the like look at the creature that has the trigger, not at
//!   the Aura, Equipment or spell that gave it ([`Game::w4b4_trigger_source`]).
//! - Shield counters: one prevention effect for all damage dealt at the same time, which takes one
//!   counter also when the damage can't be prevented (CR 122.1c, 615.12, 615.13). At the same time: a
//!   combat damage step's damage, one [`Effect`]'s damage, and the damage of a card whose one
//!   instruction is several effects here ([`W4cBugs4Ext::damage_at_once`]).

use super::*;

/// Lane bugs4's part of a card definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBugs4Ext {
    /// This Aura's or Equipment's attack, combat damage, untap and "whenever you cast a noncreature
    /// spell" triggers are abilities the creature it's attached to has.
    pub creature_has_triggers: bool,
    /// All damage dealt by one resolving spell or ability of this card (or one it gives planeswalkers)
    /// is dealt at the same time: a single instruction, written as several effects ("1 damage to each
    /// creature and each player").
    pub damage_at_once: bool,
}

/// Lane bugs4's part of the game.
#[derive(Clone, Debug, Default)]
pub struct W4cBugs4State {
    /// A permanent has been given a shield counter in this game: set wherever one is put, never unset.
    /// While it's false, damage events aren't kept track of ([`Game::run_effect`]).
    pub shields: bool,
    /// The damage being dealt now.
    pub event: W4cBugs4Event,
    /// The permanents hit so far by the resolving spell or ability with `damage_at_once`.
    pub hit_so_far: Vec<(ObjId, u32)>,
}

/// Damage dealt at the same time (CR 120.4).
#[derive(Clone, Debug, Default)]
pub struct W4cBugs4Event {
    /// Whether the damage dealt now, outside combat, is one event.
    pub together: bool,
    /// The permanents (with their zone change count) whose shield counter effect has been applied to it.
    pub shield_hit: Vec<(ObjId, u32)>,
}

impl Game {
    /// Damage would be dealt to `id`: whether it's protected by a shield counter, which goes now.
    /// Damage dealt at the same time removes one counter in all.
    pub(super) fn w4b4_shield_counter(&mut self, id: ObjId) -> bool {
        let hit = (id, self.obj(id).zcc);
        let together = self.in_combat_damage || self.w4c_bugs4.event.together;
        if together && self.w4c_bugs4.event.shield_hit.contains(&hit) {
            return true;
        }
        let used = self.use_shield_counter(id);
        debug_assert!(
            !used || self.w4c_bugs4.shields,
            "a shield counter put without `shields`"
        );
        if used && together {
            self.w4c_bugs4.event.shield_hit.push(hit);
        }
        used
    }

    /// Runs `f`, whose damage is all dealt at the same time.
    pub(super) fn w4b4_together<T>(&mut self, f: impl FnOnce(&mut Game) -> T) -> T {
        let now = W4cBugs4Event {
            together: true,
            shield_hit: Vec::new(),
        };
        let outer = std::mem::replace(&mut self.w4c_bugs4.event, now);
        let done = f(self);
        self.w4c_bugs4.event = outer;
        done
    }

    /// Runs one effect of `item`: every effect of every game comes through here, so without a shield
    /// counter in the game this is one test of a bool and the call.
    #[inline]
    pub(super) fn run_effect(&mut self, item: &StackItem, legal: &[bool], e: Effect) {
        if !self.w4c_bugs4.shields {
            return self.w4b4_run_effect(item, legal, e);
        }
        self.w4b4_run_effect_with_shields(item, legal, e);
    }

    /// `run_effect` with shield counters about: the effect's damage is one event, or part of one with
    /// `damage_at_once`.
    #[inline(never)]
    fn w4b4_run_effect_with_shields(&mut self, item: &StackItem, legal: &[bool], e: Effect) {
        if !self.w4b4_damage_at_once(item) {
            return self.w4b4_together(|g| g.w4b4_run_effect(item, legal, e));
        }
        if self.w4c_bugs4.event.together {
            return self.w4b4_run_effect(item, legal, e); // part of another effect of `item`
        }
        self.w4b4_together(|g| {
            g.w4c_bugs4.event.shield_hit = g.w4c_bugs4.hit_so_far.clone();
            g.w4b4_run_effect(item, legal, e);
            g.w4c_bugs4.hit_so_far = std::mem::take(&mut g.w4c_bugs4.event.shield_hit);
        });
    }

    fn w4b4_damage_at_once(&self, item: &StackItem) -> bool {
        let at_once = |x: ObjId| self.def_of(x).mana_ext.w4c_bugs4.damage_at_once;
        // Way of the Warlord: "Planeswalkers you control have [a loyalty ability]".
        let given = |x: ObjId| {
            let gives = &self.def_of(x).your_planeswalkers_have_loyalty;
            at_once(x)
                && gives
                    .iter()
                    .any(|(_, a)| a.effects == self.ability_of(item).effects)
        };
        at_once(item.source)
            || (matches!(item.kind, StackKind::Loyalty(_)) && self.battlefield.iter().any(|&x| given(x)))
    }

    /// The creature `x` is attached to.
    fn w4b4_host(&self, x: ObjId) -> Option<ObjId> {
        let (c, zcc) = self.obj(x).attached_to?;
        let o = self.obj(c);
        (o.zone == Zone::Battlefield && o.zcc == zcc).then_some(c)
    }

    /// Who controls the creature `x` is attached to.
    fn w4b4_host_controller(&self, x: ObjId) -> Option<PlayerId> {
        self.w4b4_host(x).map(|c| self.obj(c).controller)
    }

    /// The permanent that has the triggered ability `item`: the creature, if an Aura, an Equipment,
    /// Grothama or an effect until end of turn gives it that ability; else its source.
    pub(super) fn w4b4_trigger_source(&self, item: &StackItem) -> ObjId {
        let x = item.source;
        let StackKind::Trigger(n) = item.kind else {
            return x;
        };
        // "Until end of turn, [that creature] gains [a triggered ability]". The combat damage ones don't
        // carry the creature.
        let gained = self
            .granted_attack
            .iter()
            .chain(&self.granted_combat_damage)
            .chain(&self.granted_tapped)
            .find(|e| e.2 == x && e.3 == n && e.4 == self.turn && item.extra.is_none_or(|c| c == e.0));
        if let Some(e) = gained {
            return e.0;
        }
        let Some(when) = self.def_of(x).triggers.get(n).map(|t| t.when) else {
            return x;
        };
        match when {
            When::OtherCreatureAttacksGranted | When::EnchantedControllerGainsLife => item.extra.unwrap_or(x),
            When::YouCastNoncreature | When::AnotherCreatureDies
                if self.def_of(x).mana_ext.w4c_bugs4.creature_has_triggers =>
            {
                self.w4b4_host(x).unwrap_or(x)
            }
            _ if self.w4b4_granted(x, when) => self.w4b4_host(x).unwrap_or(x),
            _ => x,
        }
    }

    /// Whether the creature `x` is attached to has `x`'s attack, combat damage or untap trigger `when`.
    fn w4b4_granted(&self, x: ObjId, when: When) -> bool {
        self.def_of(x).mana_ext.w4c_bugs4.creature_has_triggers
            && matches!(
                when,
                When::EquippedAttacks
                    | When::EquippedDealsCombatDamageToPlayer
                    | When::EquippedDealsCombatDamageToCreature
                    | When::EnchantedBecomesUntappedOnceEachTurn
            )
    }

    /// Who controls `x`'s trigger for `when`: `own`, `x`'s controller, unless the creature has it.
    pub(super) fn w4b4_trigger_controller(&self, x: ObjId, when: When, own: PlayerId) -> PlayerId {
        if self.w4b4_granted(x, when) {
            self.w4b4_host_controller(x).unwrap_or(own)
        } else {
            own
        }
    }

    /// `p` cast a noncreature spell: whether `x`, which `p` controls, gives its "whenever you cast"
    /// trigger to another player's creature, or to none.
    pub(super) fn w4b4_not_the_casters(&self, x: ObjId, p: PlayerId) -> bool {
        self.def_of(x).mana_ext.w4c_bugs4.creature_has_triggers && self.w4b4_host_controller(x) != Some(p)
    }

    /// `p` cast a noncreature spell: the triggers `p`'s creatures have from other players' Auras and
    /// Equipment.
    pub(super) fn w4b4_noncreature_cast(&mut self, p: PlayerId) {
        let given: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).mana_ext.w4c_bugs4.creature_has_triggers)
            .filter(|&x| self.obj(x).controller != p && self.w4b4_host_controller(x) == Some(p))
            .filter(|&x| !self.lost_abilities(x))
            .collect();
        for x in given {
            for n in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[n].when == When::YouCastNoncreature {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// `gear`'s "whenever equipped creature attacks" just triggered for `attacker`: its targets "that
    /// player controls" are the defending player's, also once the creature has left combat.
    pub(super) fn w4b4_about_defender(&mut self, gear: ObjId, attacker: ObjId) {
        let q = self.defending_player(attacker);
        let of_that_player = |g: &Game, t: &StackItem| {
            t.source == gear
                && t.about.is_none()
                && g.ability_of(t).targets.iter().any(|f| f.lppa_about_controls)
        };
        for i in 0..self.triggered.len() {
            if of_that_player(self, &self.triggered[i]) {
                self.triggered[i].about = Some(q);
            }
        }
    }

    /// Whether the player `t` can't be a target of `item` any more: Veil of Summer, Serra's Emissary.
    pub(super) fn w4b4_player_protected(&self, item: &StackItem, t: Chosen) -> bool {
        matches!(t, Chosen::Player(q) if self.protects_from_chosen_type(q, item.source)
            || self.player_hexproof_from_colors_blocks(q, item))
    }
}
