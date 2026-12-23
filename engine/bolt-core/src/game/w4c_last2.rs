//! Push 4, lane last2: what the last cards of some precon decks needed beyond lane type's
//! continuous and resolved type changes (game/w4c_type.rs):
//!
//! - rules a permanent sets for a creature type its controller controls (Graaz, Unstoppable
//!   Juggernaut): they attack each combat if able, and one creature type can't block them;
//! - the unblocked creatures (Inkfathom Witch);
//! - changes that last until your next turn (Mass Diminish): kept as a change without an end
//!   ([`super::TypeChange::turn`] is `u32::MAX`) that [`Game::last2_turn_came`] takes away;
//! - the Clue that In Too Deep makes of a permanent ([`super::w4c_type::W4cTypeDoes::Clue`]).
//!
//! Each hook waits for a flag in [`W4cLast2State`], set only by a card or effect of this lane.

use super::*;

/// A card's rules for creatures of one type its controller controls (`ManaExt::w4c_last2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cLast2Ext {
    /// The creature type, the source included.
    pub subtype: &'static str,
    /// They attack each combat if able (CR 508.1d).
    pub attack: bool,
    /// They can't be blocked by creatures of this type.
    pub not_blocked_by: Option<&'static str>,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cLast2State {
    /// Some object has been a card with a [`W4cLast2Ext`].
    pub rules: bool,
    /// A change until a player's next turn has been made.
    pub until_turn: bool,
}

impl Game {
    pub(super) fn last2_note_def(&mut self, def: usize) {
        self.last2.rules |= self.defs[def].mana_ext.w4c_last2.is_some();
    }

    /// The rules of its controller's permanents that apply to creature `id`.
    fn last2_rules(&self, id: ObjId) -> impl Iterator<Item = &'static W4cLast2Ext> + '_ {
        self.permanents(self.obj(id).controller)
            .filter_map(|x| Some((x, self.def_of(x).mana_ext.w4c_last2?)))
            .filter(move |&(x, r)| !self.lost_abilities(x) && self.has_subtype(id, r.subtype))
            .map(|(_, r)| r)
    }

    /// Whether creature `id` attacks each combat if able because of another permanent's rule.
    pub(super) fn last2_must_attack(&self, id: ObjId) -> bool {
        self.last2.rules && self.last2_rules(id).any(|r| r.attack)
    }

    /// Whether `blocker` can't block `attacker` because of its type.
    pub(super) fn last2_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.last2.rules
            && self
                .last2_rules(attacker)
                .any(|r| r.not_blocked_by.is_some_and(|s| self.has_subtype(blocker, s)))
    }

    /// Each unblocked creature, anyone's: there are none before blockers are declared (CR 509.1h).
    pub(super) fn last2_unblocked(&self) -> Vec<ObjId> {
        let declared = matches!(
            self.step,
            Step::DeclareBlockers | Step::FirstStrikeDamage | Step::CombatDamage | Step::EndCombat
        );
        let Some(c) = self.combat.as_ref().filter(|_| declared) else {
            return Vec::new();
        };
        c.attackers
            .iter()
            .copied()
            .filter(|&a| {
                self.obj(a).zone == Zone::Battlefield && self.types_of(a).creature && !c.is_blocked(a)
            })
            .collect()
    }

    /// `p`'s next turn is beginning, or would have if they hadn't left (CR 800.4m): what lasted
    /// until then ends.
    pub(super) fn last2_turn_came(&mut self, p: PlayerId) {
        if self.last2.until_turn {
            for o in &mut self.objects {
                o.type_changes
                    .retain(|c| c.w4c_type.until_turn_of != Some(p as u8));
            }
        }
    }

    /// In Too Deep, `aura`: "enchant creature, planeswalker, or Clue", on a Clue.
    pub(super) fn last2_enchants_clue(&self, aura: ObjId) -> bool {
        let d = self.def_of(aura);
        let of = &d.mana_ext.w4c_type.statics;
        d.aura
            && of.iter().any(|s| s.does == w4c_type::W4cTypeDoes::Clue)
            && self
                .obj(aura)
                .attached_to
                .is_some_and(|(x, _)| self.has_subtype(x, "Clue"))
    }
}

/// "{2}, Sacrifice this artifact: Draw a card."
pub(super) fn clue_ability() -> Activated {
    Activated {
        mana: ManaCost {
            generic: 2,
            ..ManaCost::default()
        },
        sacrifice_self: true,
        ability: Ability::new(vec![], vec![Effect::Draw { who: Who::You, n: 1 }]),
        ..Activated::default()
    }
}
