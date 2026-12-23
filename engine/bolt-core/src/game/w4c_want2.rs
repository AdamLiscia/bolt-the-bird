//! Cards push 4, core lane want2: planeswalker pieces.
//!
//! - Ajani Unrelenting: "Whenever you activate a loyalty ability" (CR 606.2), as its cost is paid, so
//!   the trigger resolves before the ability itself (CR 603.3b). "Each creature except for tokens you
//!   control."
//! - Liliana the Faultless: "Whenever another creature or planeswalker you control enters."
//! - Tomik, Orzhov Lawmage: "No more than one creature can attack this planeswalker each combat." for
//!   his controller's planeswalkers. A restriction on declaring attackers (CR 508.1c): a creature put
//!   onto the battlefield attacking (CR 508.4c) or attacking something else later (CR 508.7b)
//!   isn't affected.
//! - Gideon, Ally of Zendikar: "Prevent all damage that would be dealt to him this turn." (CR 615.1),
//!   for the object he was (CR 400.7), creature or not.
//! - Emblems with "Creatures you control get +N/+N" (CR 114.4, 613.4c), each counted.

use super::*;

/// A card's lane want2 pieces (see [`crate::card::ManaExt::w4c_want2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant2Ext {
    /// "Planeswalkers you control have 'No more than one creature can attack this planeswalker each
    /// combat.'"
    pub one_attacker_per_walker: bool,
}

/// Lane want2's trigger events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant2When {
    /// "Whenever you activate a loyalty ability".
    YouActivateLoyalty,
    /// "Whenever another creature or planeswalker you control enters".
    AnotherCreatureOrPlaneswalkerYouControlEnters,
}

/// Lane want2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant2Effect {
    /// "Prevent all damage that would be dealt to [the source] this turn."
    PreventDamageToSource,
    /// "[The source] deals N damage to each creature except for tokens you control."
    DamageEachCreatureExceptYourTokens(i32),
}

/// Lane want2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant2State {
    /// A card with a [`W4cWant2When`] or [`W4cWant2Ext`] piece is or was in this game
    /// (`Game::note_def_gates`).
    pub on: bool,
    /// Permanents whose damage is prevented: (it, its zone-change count, the turn).
    pub prevented: Vec<(ObjId, u32, u32)>,
}

impl Game {
    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn want2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.want2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.mana_ext.w4c_want2 != W4cWant2Ext::default()
                || f.triggers.iter().any(|t| matches!(t.when, When::W4cWant2(_)))
        });
    }

    /// `p` activated a loyalty ability.
    pub(super) fn want2_loyalty_activated(&mut self, p: PlayerId) {
        self.fire(p, When::W4cWant2(W4cWant2When::YouActivateLoyalty), None);
    }

    /// `id` entered the battlefield.
    pub(super) fn want2_entered(&mut self, id: ObjId) {
        let t = self.types_of(id);
        if t.creature || t.planeswalker {
            let when = When::W4cWant2(W4cWant2When::AnotherCreatureOrPlaneswalkerYouControlEnters);
            self.fire(self.obj(id).controller, when, Some(id));
        }
    }

    /// Whether planeswalker `w` can't be declared as attacked by one more creature this combat.
    pub(super) fn want2_walker_full(&self, w: ObjId) -> bool {
        self.want2.on
            && self
                .combat
                .as_ref()
                .is_some_and(|c| c.at_planeswalker.iter().any(|e| e.1 == w))
            && !self.lost_abilities(w)
            && self
                .permanents(self.obj(w).controller)
                .any(|x| self.def_of(x).mana_ext.w4c_want2.one_attacker_per_walker && !self.lost_abilities(x))
    }

    /// Whether damage to `target` is prevented this turn.
    pub(super) fn want2_prevents_damage_to(&self, target: Target) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        let o = self.obj(id);
        o.zone == Zone::Battlefield && self.want2.prevented.contains(&(id, o.zcc, self.turn))
    }

    /// What the emblems of its controller add to creature `id`'s power and toughness.
    pub(super) fn want2_emblem_bonus(&self, id: ObjId) -> i32 {
        if self.emblems.is_empty() {
            return 0;
        }
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return 0;
        }
        self.emblems
            .iter()
            .filter(|e| e.0 == o.controller)
            .map(|e| match e.1 {
                EmblemKind::W4cWant2YourCreaturesGet(n) => n,
                // Lane bugs79: each of these counts too (Vivien Reid; Elspeth, Sun's Champion).
                EmblemKind::VivienAnthem | EmblemKind::ElspethAnthem => 2,
                _ => 0,
            })
            .sum()
    }

    pub(super) fn want2_effect(&mut self, item: &StackItem, e: W4cWant2Effect) {
        let src = item.source;
        match e {
            W4cWant2Effect::PreventDamageToSource => {
                let turn = self.turn;
                self.want2.prevented.retain(|p| p.2 == turn);
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let zcc = self.obj(src).zcc;
                    self.want2.prevented.push((src, zcc, turn));
                }
            }
            W4cWant2Effect::DamageEachCreatureExceptYourTokens(n) => {
                let hit: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .filter(|&c| !(self.is_token(c) && self.obj(c).controller == item.controller))
                    .collect();
                for c in hit {
                    self.deal_damage(src, Target::Object(c), n);
                }
            }
        }
    }
}
