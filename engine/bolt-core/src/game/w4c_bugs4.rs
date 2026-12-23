//! Push 4 core, lane bugs4: faults in live cards. Tests in bolt-cards/tests/w4_c_bugs4.rs.
//!
//! - An Aura or Equipment that says the creature "has" a triggered ability ([`W4cBugs4Ext`]): the
//!   creature is that ability's source, so its controller controls the trigger (CR 603.3a), and "you"
//!   in it is that player. The trigger itself stays on the Aura or Equipment in this engine.
//! - "[...] defending player controls" on an Equipment: `StackItem::about` is the player the equipped
//!   creature attacks, for `Filter::lppa_about_controls` (CR 508.5).
//! - A player's "hexproof from [color]" and protection from a card type are checked again as a spell or
//!   ability resolves (CR 608.2b, 702.11c, 702.16b).
//! - Shield counters: one prevention effect for all damage dealt at the same time, which takes one
//!   counter also when the damage can't be prevented (CR 122.1c, 615.12, 615.13).

use super::*;

/// Lane bugs4's part of a card definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBugs4Ext {
    /// This Aura's or Equipment's attack, combat damage, untap and "whenever you cast a noncreature
    /// spell" triggers are abilities the creature it's attached to has.
    pub creature_has_triggers: bool,
}

/// Lane bugs4's part of the game.
#[derive(Clone, Debug, Default)]
pub struct W4cBugs4State {
    /// The permanents (with their zone change count) whose shield counter effect has been applied to
    /// the combat damage being dealt now.
    pub shield_hit: Vec<(ObjId, u32)>,
}

impl Game {
    /// Damage would be dealt to `id`: whether it's protected by a shield counter, which goes now.
    /// Combat damage dealt at the same time removes one counter in all.
    pub(super) fn w4b4_shield_counter(&mut self, id: ObjId) -> bool {
        let hit = (id, self.obj(id).zcc);
        if self.in_combat_damage && self.w4c_bugs4.shield_hit.contains(&hit) {
            return true;
        }
        let used = self.use_shield_counter(id);
        if used && self.in_combat_damage {
            self.w4c_bugs4.shield_hit.push(hit);
        }
        used
    }

    /// Who controls the creature `x` is attached to.
    fn w4b4_host_controller(&self, x: ObjId) -> Option<PlayerId> {
        let (c, zcc) = self.obj(x).attached_to?;
        let o = self.obj(c);
        (o.zone == Zone::Battlefield && o.zcc == zcc).then_some(o.controller)
    }

    /// Who controls `x`'s trigger for `when`: `own`, `x`'s controller, unless the creature has it.
    pub(super) fn w4b4_trigger_controller(&self, x: ObjId, when: When, own: PlayerId) -> PlayerId {
        let granted = self.def_of(x).mana_ext.w4c_bugs4.creature_has_triggers
            && matches!(
                when,
                When::EquippedAttacks
                    | When::EquippedDealsCombatDamageToPlayer
                    | When::EquippedDealsCombatDamageToCreature
                    | When::EnchantedBecomesUntappedOnceEachTurn
            );
        if granted {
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
