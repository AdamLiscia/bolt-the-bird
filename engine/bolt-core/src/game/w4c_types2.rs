//! Push 4 core, lane TYPES2: changed creature types, lost abilities and a few one-card pieces.
//! Scripts in bolt-cards/src/scripts/w4_c_types2.rs, tests in bolt-cards/tests/w4_c_types2.rs.
//!
//! - "Loses all abilities and becomes a blue Frog" until end of turn: the colors, base power and
//!   toughness and lost abilities are a [`TypeChange`]; the creature types it no longer has are kept
//!   here ([`W4cTypes2State::forms`]), since `TypeChange::creature_form` takes the card types too.
//! - "You can't win the game and your opponents can't lose the game." (CR 104.2, 104.3)
//! - "No more than one creature can attack [this planeswalker] each combat."
//! - Skipped untap steps, returns at the owner's next end step, an ability that counts how often it
//!   has resolved this turn, an emblem that gives your creatures an ability.
//!
//! The hooks in game.rs sit behind [`W4cTypes2State::on`] (set only when a card with one of
//! [`W4cTypes2Ext`]'s pieces is in the game, or by Arlinn's emblem) or behind one of its lists not
//! being empty.

use super::*;

/// A card's pieces of this lane (`LpPbExt::w4c_types2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTypes2Ext {
    /// "You can't win the game and your opponents can't lose the game."
    pub opponents_cant_lose: bool,
    /// "No more than one creature can attack [this] each combat."
    pub one_attacker_each_combat: bool,
}

/// This lane's effects ([`crate::Effect::LaneW4cTypes2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypes2Effect {
    /// Until end of turn, the creature in `slot` loses all abilities and becomes a creature of this
    /// color (WUBRG index) and creature type only, with base power and toughness 1/1. Its other card
    /// types stay.
    BecomesOneOne {
        slot: u8,
        subtype: &'static str,
        color: u8,
    },
    /// Each opponent skips their next untap step.
    EachOpponentSkipsUntap,
    /// Exile the permanent in this slot. Return that card to the battlefield under its owner's control
    /// at the beginning of that player's next end step.
    ExileUntilOwnersEndStep(u8),
    /// Create the first token if this is the first time this ability has resolved this turn, the second
    /// if it's the second time, the third if it's the third.
    TokenByResolution([usize; 3]),
    /// The owner of the creature in `slot` shuffles it into their library, then investigates.
    OwnerShufflesAwayInvestigates { slot: u8, clue: usize },
    /// The source isn't a creature until end of turn.
    SourceNotCreature,
    /// Return the target cards to the battlefield under your control, all at once; each is a black
    /// Zombie in addition to its other colors and types.
    ReanimateBlackZombies,
    /// Put this spell on the bottom of its owner's library.
    SpellToBottom,
    /// You get an emblem with "Creatures you control have haste and '{T}: This creature deals damage
    /// equal to its power to any target.'"
    ArlinnEmblem,
}

/// An object and its zone-change count.
type Ref = (ObjId, u32);

/// A creature that has only one creature type for a turn.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    who: Ref,
    turn: u32,
    subtype: &'static str,
    /// Where the rest of the change is in `Object::type_changes`: what follows is newer (CR 613.7).
    at: usize,
}

#[derive(Clone, Debug, Default)]
pub struct W4cTypes2State {
    /// A card with one of [`W4cTypes2Ext`]'s pieces, or Arlinn's emblem, has been in the game.
    pub on: bool,
    pub(super) forms: Vec<Form>,
    /// Permanents that aren't creatures, with the turn.
    pub(super) not_creatures: Vec<(Ref, u32)>,
    /// Untap steps still to be skipped, one entry each.
    pub(super) skips: Vec<PlayerId>,
    /// Exiled cards that return at the beginning of their owner's next end step.
    pub(super) returns: Vec<Ref>,
    /// How often an ability of this object has resolved in this turn.
    resolved: Vec<(Ref, u32, u8)>,
    /// A player is winning the game now: only that player's own opponents' "can't lose" counts.
    winning: bool,
}

/// Arlinn's emblem: "{T}: This creature deals damage equal to its power to any target."
fn arlinn_ability() -> &'static Activated {
    static A: std::sync::OnceLock<Activated> = std::sync::OnceLock::new();
    A.get_or_init(|| {
        let hit = crate::LpPaEffect::DamageSourcePowerAnyTarget(0);
        Activated {
            tap: true,
            ability: Ability::new(vec![Filter::ANY], vec![Effect::LaneLpPa(hit)]),
            ..Activated::default()
        }
    })
}

impl Game {
    pub(super) fn w4c_types2_note_def(&mut self, def: usize) {
        self.w4c_types2.on |= self.defs[def].lp_pb.w4c_types2 != W4cTypes2Ext::default();
    }

    // ---------------------------------------------------------------- hooks

    /// Whether `id`, which has only one creature type this turn, has creature type `s`; `None` if
    /// it's no such creature (or something newer gave it another form).
    ///
    /// Limit: a static ability that starts to apply later in the turn (Maskwood Nexus entering, an
    /// Equipment or Aura that adds a type) has the newer timestamp (CR 613.7) but doesn't count here;
    /// permanents have no timestamps to compare with.
    pub(super) fn w4c_types2_has_type(&self, id: ObjId, s: &str) -> Option<bool> {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return None;
        }
        let form = self
            .w4c_types2
            .forms
            .iter()
            .rev()
            .find(|f| f.who == (id, o.zcc) && f.turn == self.turn)?;
        let newer: Vec<&TypeChange> = o
            .type_changes
            .iter()
            .skip(form.at + 1)
            .filter(|c| c.zcc == o.zcc && (c.turn == self.turn || c.turn == u32::MAX))
            .collect();
        if newer.iter().any(|c| c.creature_form.is_some()) {
            return None;
        }
        Some(
            s == form.subtype
                || newer
                    .iter()
                    .any(|c| c.all_creature_types || c.subtypes.contains(&s)),
        )
    }

    pub(super) fn w4c_types2_not_creature(&self, id: ObjId) -> bool {
        let now = ((id, self.obj(id).zcc), self.turn);
        self.w4c_types2.not_creatures.contains(&now)
    }

    /// Whether `p` controls a permanent with "You can't win the game and your opponents can't lose the
    /// game."
    fn w4c_types2_persecutes(&self, p: PlayerId) -> bool {
        self.permanents(p)
            .any(|c| self.def_of(c).lp_pb.w4c_types2.opponents_cant_lose && !self.lost_abilities(c))
    }

    /// An opponent's Abyssal Persecutor keeps `p` from losing. Another player winning ends the game
    /// all the same (CR 104.2b), so it's not asked then.
    pub(super) fn w4c_types2_cant_lose(&self, p: PlayerId) -> bool {
        !self.w4c_types2.winning && self.opponents(p).any(|q| self.w4c_types2_persecutes(q))
    }

    /// `p` would win the game: whether that was dealt with here (they can't, or they did).
    pub(super) fn w4c_types2_wins(&mut self, p: PlayerId) -> bool {
        if self.w4c_types2.winning {
            return false;
        }
        if !self.w4c_types2_persecutes(p) {
            self.w4c_types2.winning = true;
            self.win_game(p);
            self.w4c_types2.winning = false;
        }
        true
    }

    /// The planeswalkers of `walkers` that another creature can still be declared attacking.
    pub(super) fn w4c_types2_attackable(&self, mut walkers: Vec<ObjId>) -> Vec<ObjId> {
        if let (true, Some(c)) = (self.w4c_types2.on, self.combat.as_ref()) {
            walkers.retain(|&w| {
                !self.def_of(w).lp_pb.w4c_types2.one_attacker_each_combat
                    || self.lost_abilities(w)
                    || !c.at_planeswalker.iter().any(|e| e.1 == w)
            });
        }
        walkers
    }

    /// Whether `p` skips the untap step that's starting (that uses up one skip).
    pub(super) fn w4c_types2_skips_untap(&mut self, p: PlayerId) -> bool {
        let i = self.w4c_types2.skips.iter().position(|&q| q == p);
        i.map(|i| self.w4c_types2.skips.remove(i)).is_some()
    }

    /// `p`'s end step begins: their exiled cards return.
    pub(super) fn w4c_types2_end_step(&mut self, p: PlayerId) {
        for (c, zcc) in std::mem::take(&mut self.w4c_types2.returns) {
            let o = self.obj(c);
            if o.zcc != zcc || o.zone != Zone::Exile {
                continue; // it left exile: it's another object now (CR 400.7)
            }
            if o.owner == p {
                self.move_to_under(c, p);
            } else {
                self.w4c_types2.returns.push((c, zcc));
            }
        }
    }

    /// Whether Arlinn's emblem gives `id` haste and its ability.
    fn w4c_types2_arlinn(&self, id: ObjId) -> bool {
        self.w4c_types2.on
            && self.has_emblem(id, crate::effect::EmblemKind::LaneW4cTypes2Arlinn)
            && !self.lost_abilities(id)
    }

    pub(super) fn w4c_types2_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        if self.w4c_types2_arlinn(id) {
            k.with(Keywords::HASTE)
        } else {
            k
        }
    }

    pub(super) fn w4c_types2_granted(&self, id: ObjId) -> Option<&'static Activated> {
        self.w4c_types2_arlinn(id).then(arlinn_ability)
    }

    /// The ability of Arlinn's emblem, if `id`'s ability `n` was that one as it was last activated: it's
    /// gone or has lost its abilities since.
    pub(super) fn w4c_types2_granted_before(&self, id: ObjId, n: usize) -> Option<&'static Activated> {
        let a = arlinn_ability();
        let was = |e: &(ObjId, usize, Activated)| (e.0, e.1) == (id, n) && e.2 == *a;
        (self.w4c_types2.on && self.activated_snapshots.iter().any(was)).then_some(a)
    }

    // ---------------------------------------------------------------- effects

    pub(super) fn w4c_types2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTypes2Effect) {
        let (p, src, turn) = (item.controller, item.source, self.turn);
        match e {
            W4cTypes2Effect::BecomesOneOne { slot, subtype, color } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Battlefield {
                    return;
                }
                let mut colors = [false; 5];
                colors[color as usize] = true;
                let change = TypeChange {
                    turn,
                    base_pt: Some((1, 1)),
                    colors: Some(colors),
                    lose_abilities: true,
                    ..TypeChange::default()
                };
                self.add_type_change(id, change);
                let o = self.obj(id);
                let form = Form {
                    who: (id, o.zcc),
                    turn,
                    subtype,
                    at: o.type_changes.len() - 1,
                };
                self.w4c_types2.forms.retain(|f| f.turn == turn);
                self.w4c_types2.forms.push(form);
            }
            W4cTypes2Effect::EachOpponentSkipsUntap => {
                let them: Vec<PlayerId> = self.opponents(p).collect();
                self.w4c_types2.skips.extend(them);
            }
            W4cTypes2Effect::ExileUntilOwnersEndStep(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.move_to(id, Zone::Exile);
                    if self.obj(id).zone == Zone::Exile {
                        let zcc = self.obj(id).zcc;
                        self.w4c_types2.returns.push((id, zcc));
                    }
                }
            }
            W4cTypes2Effect::TokenByResolution(defs) => {
                let who = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
                self.w4c_types2.resolved.retain(|r| r.1 == turn);
                let before = self.w4c_types2.resolved.iter().position(|r| r.0 == who);
                let i = before.unwrap_or_else(|| {
                    self.w4c_types2.resolved.push((who, turn, 0));
                    self.w4c_types2.resolved.len() - 1
                });
                let times = self.w4c_types2.resolved[i].2;
                self.w4c_types2.resolved[i].2 = times.saturating_add(1);
                if let Some(&def) = defs.get(times as usize) {
                    self.create_token(p, def);
                }
            }
            W4cTypes2Effect::OwnerShufflesAwayInvestigates { slot, clue } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let owner = self.obj(id).owner;
                    self.move_to(id, Zone::Library);
                    self.shuffle_library(owner);
                    let theirs = StackItem {
                        controller: owner,
                        ..item.clone()
                    };
                    self.run_effect(&theirs, legal, Effect::Investigate { def: clue, n: 1 });
                }
            }
            W4cTypes2Effect::SourceNotCreature => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let zcc = self.obj(src).zcc;
                    self.w4c_types2.not_creatures.retain(|e| e.1 == turn);
                    self.w4c_types2.not_creatures.push(((src, zcc), turn));
                }
            }
            W4cTypes2Effect::ReanimateBlackZombies => {
                let cards: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|slot| Game::slot_object(item, legal, slot))
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                for &id in &cards {
                    let mut colors = self.colors_of(id);
                    colors[2] = true;
                    // For the object it becomes on the battlefield, so it enters as a Zombie.
                    let zcc = self.obj(id).zcc + 1;
                    self.obj_mut(id).type_changes.push(TypeChange {
                        zcc,
                        turn: u32::MAX,
                        colors: Some(colors),
                        subtypes: &["Zombie"],
                        ..TypeChange::default()
                    });
                    self.move_to_under(id, p);
                    if self.obj(id).zone != Zone::Battlefield {
                        // It didn't return (Grafdigger's Cage): nor will it as a Zombie another time.
                        self.obj_mut(id).type_changes.retain(|c| c.zcc != zcc);
                    }
                }
                self.entered_together(&cards);
            }
            W4cTypes2Effect::SpellToBottom => {
                // Cast with flashback, it's exiled instead as it leaves the stack (CR 702.34a).
                let spell = item.kind == StackKind::Spell && !item.flashback;
                if spell && self.obj(src).zone == Zone::Stack {
                    self.put_on_bottom(src);
                }
            }
            W4cTypes2Effect::ArlinnEmblem => {
                self.w4c_types2.on = true;
                let kind = crate::effect::EmblemKind::LaneW4cTypes2Arlinn;
                self.emblems.push((p, kind, src));
            }
        }
    }
}
