//! Push 4 core, lane become: permanents that become a creature (or stop being one) until end of
//! turn or for good, where the older effects have a fixed form only.
//!
//! - [`W4cBecomeEffect::Become`] gives one form to the source, to targets, or to each planeswalker
//!   you control. Power and toughness, X included, are worked out once, as it resolves (CR 608.2h),
//!   and so is what it applies to (CR 611.2c). The form is a [`TypeChange`], so it works with every
//!   other type change in timestamp order.
//! - "Becomes a [color] [type] creature" on a planeswalker (`only`): it is no longer a planeswalker,
//!   but keeps its loyalty counters and abilities. Damage then removes no loyalty (CR 120.3c), and
//!   the state-based action for loyalty 0 doesn't see it (CR 704.5i).
//! - "Isn't a creature until end of turn" ([`W4cBecomeChange::not_creature`]): it also loses its
//!   creature types and leaves combat (CR 506.4). What it blocked stays blocked (CR 509.1h).
//! - Weeping Angel's combat damage is held back and the creature is shuffled away once all the
//!   step's damage is dealt, before state-based actions.
//!
//! Every hook sits behind [`W4cBecomeState::on`], set by a card definition with one of these pieces,
//! so a game without one runs exactly as before.

use super::*;

/// What becomes the form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBecomeWho {
    /// This permanent.
    Source,
    /// Every target that's still legal.
    Targets,
    /// "Each planeswalker you control", as the effect resolves.
    YourPlaneswalkers,
}

/// The base power and toughness, worked out as the effect resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBecomePt {
    Fixed(i32, i32),
    /// The ability's X, which can't be 0 (Lair of the Hydra).
    X,
    /// Twice the number of Gates you control (Sage of the Maze).
    TwiceYourGates,
    /// The source's power, as it last was if it's gone (Obuun).
    SourcePower,
    /// Its own mana value (Sydri).
    ManaValue,
}

/// A creature form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cBecomeForm {
    pub pt: W4cBecomePt,
    /// `None`: its colors stay.
    pub colors: Option<[bool; 5]>,
    /// An artifact too.
    pub artifact: bool,
    pub legendary: bool,
    /// These creature types in addition to its other types.
    pub subtypes: &'static [&'static str],
    /// Instead: only this creature type, and no other card types (CR 205.1b).
    pub only: Option<&'static str>,
    /// Gained until end of turn.
    pub keywords: &'static [Keywords],
    /// It also gains the source's trigger with this number as "whenever this creature deals combat
    /// damage to a player" until end of turn.
    pub combat_damage_trigger: Option<u8>,
    /// Not until end of turn but for good, and "sacrifice them at the beginning of the next end
    /// step" (Depthshaker Titan).
    pub sacrificed_at_end: bool,
}

impl W4cBecomeForm {
    /// A creature in addition to its other types, with this power and toughness, until end of turn.
    pub const fn new(pt: W4cBecomePt) -> W4cBecomeForm {
        W4cBecomeForm {
            pt,
            colors: None,
            artifact: false,
            legendary: false,
            subtypes: &[],
            only: None,
            keywords: &[],
            combat_damage_trigger: None,
            sacrificed_at_end: false,
        }
    }
}

/// Lane become's effects ([`Effect::LaneW4cBecome`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBecomeEffect {
    Become(W4cBecomeWho, &'static W4cBecomeForm),
    /// "This creature isn't a creature until end of turn." (Weeping Angel)
    SourceIsntACreature,
    /// "Each [subtype] you control deals this much damage to that creature", the trigger's (Sarkhan
    /// the Masterless).
    EachOfYoursDamagesThatCreature(&'static str, i32),
    /// "Destroy all nonenchantment creatures." (Cacophony Unleashed)
    DestroyNonenchantmentCreatures,
}

/// Lane become's triggers ([`When::W4cBecome`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBecomeWhen {
    /// "Whenever an opponent casts a creature spell".
    OpponentCastsCreature,
}

/// What this lane adds to a [`TypeChange`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBecomeChange {
    /// Legendary too.
    pub legendary: bool,
    /// Not a creature, and without creature types, unless a later change makes it one.
    pub not_creature: bool,
}

/// A card's pieces from this lane ([`crate::card::ZonesExt::w4c_become`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBecomeExt {
    /// "If this creature would deal combat damage to a creature, prevent that damage and that
    /// creature's owner shuffles it into their library." (Weeping Angel)
    pub combat_damage_shuffles: bool,
    /// It has devoid (CR 702.114), set from its text: what Corrupted Crossroads' mana may cast.
    pub devoid: bool,
}

#[derive(Clone, Debug, Default)]
pub struct W4cBecomeState {
    pub on: bool,
    /// The creatures a Weeping Angel would have dealt combat damage this step, with their `zcc`.
    hit: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn w4c_become_note_def(&mut self, def: usize) {
        if self.w4c_become.on {
            return;
        }
        let ours = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cBecome(_)));
        let d = &self.defs[def];
        self.w4c_become.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.zones.w4c_become.combat_damage_shuffles
                || f.spell.iter().chain(&f.modes).any(ours)
                || f.activated.iter().any(|a| ours(&a.ability))
                || f.loyalty_abilities.iter().any(|(_, a)| ours(a))
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::W4cBecome(_)) || ours(&t.ability))
        });
    }

    /// "X can't be 0" for the activated ability `a`.
    pub(super) fn w4c_become_x_not_zero(a: &Activated) -> bool {
        a.ability.effects.iter().any(
            |e| matches!(e, Effect::LaneW4cBecome(W4cBecomeEffect::Become(_, f)) if f.pt == W4cBecomePt::X),
        )
    }

    /// `p` cast a creature spell.
    pub(super) fn w4c_become_creature_cast(&mut self, p: PlayerId) {
        self.fire_opponents_of(p, When::W4cBecome(W4cBecomeWhen::OpponentCastsCreature), None);
    }

    /// Whether the latest change to `id` says it isn't a creature.
    pub(super) fn w4c_become_isnt_creature(&self, id: ObjId) -> bool {
        let says = |c: &TypeChange| {
            if c.w4c_become.not_creature {
                Some(false)
            } else {
                (c.creature || c.creature_form.is_some()).then_some(true)
            }
        };
        self.type_changes(id).filter_map(says).last() == Some(false)
    }

    /// This lane's share of `types_of`.
    pub(super) fn w4c_become_types(&self, id: ObjId, t: &mut Types) {
        if self.type_changes(id).any(|c| c.w4c_become.legendary) {
            t.legendary = true;
        }
        if self.w4c_become_isnt_creature(id) {
            t.creature = false;
        }
    }

    /// Whether `id` was removed from combat while it was blocking.
    pub(super) fn w4c_become_left_combat(&self, id: ObjId) -> bool {
        self.combat
            .as_ref()
            .is_some_and(|c| c.w4c_become_left.contains(&id))
    }

    /// `source` would deal damage to `target`: whether it's combat damage of a Weeping Angel to a
    /// creature, which is then shuffled away ([`Self::w4c_become_shuffle_hit`]).
    pub(super) fn w4c_become_shuffles(&mut self, source: ObjId, target: Target) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        let replaces = self.in_combat_damage
            && self.def_of(source).zones.w4c_become.combat_damage_shuffles
            && !self.lost_abilities(source)
            && self.types_of(id).creature;
        if replaces {
            let zcc = self.obj(id).zcc;
            self.w4c_become.hit.push((id, zcc));
        }
        replaces
    }

    /// The combat damage step's damage is dealt: the owners shuffle what Weeping Angels hit into
    /// their libraries.
    pub(super) fn w4c_become_shuffle_hit(&mut self) {
        let mut owners: Vec<PlayerId> = Vec::new();
        for (id, zcc) in std::mem::take(&mut self.w4c_become.hit) {
            let o = self.obj(id);
            if o.zone != Zone::Battlefield || o.zcc != zcc {
                continue;
            }
            let owner = o.owner;
            self.move_to(id, Zone::Library);
            if !owners.contains(&owner) {
                owners.push(owner);
            }
        }
        for p in owners {
            self.shuffle_library(p);
        }
    }

    pub(super) fn w4c_become_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cBecomeEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cBecomeEffect::Become(who, form) => {
                let on: Vec<ObjId> = match who {
                    W4cBecomeWho::Source => vec![src],
                    W4cBecomeWho::Targets => (0..item.targets.len())
                        .filter_map(|n| Game::slot_object(item, legal, n as u8))
                        .collect(),
                    W4cBecomeWho::YourPlaneswalkers => self
                        .permanents(p)
                        .filter(|&x| self.types_of(x).planeswalker)
                        .collect(),
                };
                let pts: Vec<(i32, i32)> = on
                    .iter()
                    .map(|&id| self.w4c_become_pt(item, id, form.pt))
                    .collect();
                for (id, pt) in on.into_iter().zip(pts) {
                    if self.obj(id).zone == Zone::Battlefield {
                        self.w4c_become_form(src, id, pt, form);
                    }
                }
            }
            W4cBecomeEffect::SourceIsntACreature => {
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                let change = TypeChange {
                    turn: self.turn,
                    w4c_become: W4cBecomeChange {
                        not_creature: true,
                        ..W4cBecomeChange::default()
                    },
                    ..TypeChange::default()
                };
                self.add_type_change(src, change);
                if let Some(c) = self.combat.as_mut() {
                    // CR 506.4: removed from combat. Its own block stays noted, so that what it
                    // blocked stays blocked (CR 509.1h).
                    c.attackers.retain(|&a| a != src);
                    c.at_planeswalker.retain(|&(a, _)| a != src);
                    c.blocks.retain(|&(_, a)| a != src);
                    if c.blocks.iter().any(|&(b, _)| b == src) && !c.w4c_become_left.contains(&src) {
                        c.w4c_become_left.push(src);
                    }
                }
            }
            W4cBecomeEffect::EachOfYoursDamagesThatCreature(sub, n) => {
                let Some(it) = item.extra.filter(|&c| self.obj(c).zone == Zone::Battlefield) else {
                    return;
                };
                let yours: Vec<ObjId> = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).collect();
                for x in yours {
                    self.deal_damage(x, Target::Object(it), n);
                }
            }
            W4cBecomeEffect::DestroyNonenchantmentCreatures => {
                let hit: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.types_of(c);
                        t.creature && !t.enchantment
                    })
                    .collect();
                for c in hit {
                    self.destroy(c);
                }
            }
        }
    }

    fn w4c_become_pt(&self, item: &StackItem, id: ObjId, pt: W4cBecomePt) -> (i32, i32) {
        let n = match pt {
            W4cBecomePt::Fixed(power, toughness) => return (power, toughness),
            W4cBecomePt::X => item.x as i32,
            W4cBecomePt::TwiceYourGates => {
                let gates = self
                    .permanents(item.controller)
                    .filter(|&x| self.has_subtype(x, "Gate"));
                2 * gates.count() as i32
            }
            W4cBecomePt::SourcePower if self.obj(item.source).zone == Zone::Battlefield => {
                self.power(item.source)
            }
            W4cBecomePt::SourcePower => self.obj(item.source).last_power,
            W4cBecomePt::ManaValue if self.obj(id).eternalized => 0, // no mana cost
            W4cBecomePt::ManaValue => self.def_of(id).cost.mana_value() as i32,
        };
        (n, n)
    }

    /// `id` becomes `form` with base power and toughness `pt`, by `src`'s effect.
    fn w4c_become_form(&mut self, src: ObjId, id: ObjId, pt: (i32, i32), form: &W4cBecomeForm) {
        let change = TypeChange {
            turn: if form.sacrificed_at_end {
                u32::MAX
            } else {
                self.turn
            },
            base_pt: Some(pt),
            colors: form.colors,
            artifact: form.artifact,
            subtypes: form.subtypes,
            own: src == id,
            creature: true,
            creature_form: form.only,
            w4c_become: W4cBecomeChange {
                legendary: form.legendary,
                ..W4cBecomeChange::default()
            },
            ..TypeChange::default()
        };
        self.add_type_change(id, change);
        let zcc = self.obj(id).zcc;
        let keywords = form.keywords.iter().fold(Keywords::NONE, |all, &k| all.with(k));
        if keywords != Keywords::NONE {
            self.until_eot.push(Modifier {
                obj: id,
                zcc,
                power: 0,
                toughness: 0,
                keywords,
                dies: None,
            });
        }
        if let Some(n) = form.combat_damage_trigger {
            let entry = (id, zcc, src, n as usize, self.turn);
            self.granted_combat_damage.push(entry);
        }
        if form.sacrificed_at_end {
            self.obj_mut(id).sacrifice_at_end = true;
            self.w4c_last3_doom(id);
        }
    }
}
