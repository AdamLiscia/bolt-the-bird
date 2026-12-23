//! Push 4 core piece "dmgmod": continuous effects that change damage. A permanent describes them as
//! data, [`DmgMod`]: which source, which recipient, combat or not, and the change (times N, plus N,
//! prevent all, prevent all but N, prevent and put that many +1/+1 counters on the recipient).
//! They sit in [`W4cDmgmodExt::mods`] (`CardDef::zones.w4c_dmgmod`), with this piece's other statics:
//! "all damage is dealt as though its source had wither", "assigns combat damage equal to its
//! toughness" for all your creatures, and "can attack as though they didn't have defender".
//! [`W4cDmgmodEffect`] holds the few resolving effects with a duration.
//!
//! Gate: [`W4cDmgmodState::on`], set only when a card with a piece of this module exists in the game.
//! Every hook is behind it, so other games play exactly as before.
//!
//! Order (CR 616.1): the affected player, or the affected permanent's controller, orders the
//! replacements. Like the rest of `Game::deal_damage`, the order is fixed, not asked: the one that
//! gives the affected player the least damage. Every doubling, then every "plus N", then "at least
//! N" (Ojer Axonil), then prevention: "prevent all", "prevent all but N", and last Gisela's half and
//! the "next N damage" shields. "Prevent and put that many counters" is best for its controller where
//! it gives the most counters: before any other prevention, and after every "plus N" and then every
//! doubling (`Game::w4c_dmgmod_into_counters`). A question isn't possible here: damage is dealt in one
//! go. Only a shield counter still comes before it.
//!
//! The source of an ability may have left the battlefield; its last known information is used (CR
//! 608.2h, 609.7), see [`LastSource`].
//!
//! Two questions about damage already dealt live here too, for every game: whether a creature was
//! dealt damage this turn, and how much of it was excess. Both count the damage dealt, not the damage
//! marked: wither marks none (CR 702.80a).

use super::*;

/// Which sources a [`DmgMod`] applies to. "You" is the controller of the permanent with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmgSource {
    /// Any source.
    Any,
    /// A source you control.
    Yours,
    /// Another source you control.
    AnotherYours,
    /// A source you control that's this color (WUBRG index) or an artifact.
    YoursOfColorOrArtifact(u8),
    /// A creature you control with a +1/+1 counter on it.
    YourCreatureWithPlusCounter,
    /// A source you control with an odd mana value.
    YoursWithOddManaValue,
    /// The permanent itself.
    This,
    /// The permanent this Equipment or Aura is attached to.
    Attached,
    /// A creature other than the one this is attached to.
    CreatureOtherThanAttached,
    /// Piece prevent: a source controlled by one of the two players chosen as this entered (Bitter
    /// Feud).
    W4cPreventOfChosenPlayer,
    /// Piece prevent2: a source an opponent controls (Heart-Shaped Herb).
    W4cPrevent2Opponents,
    /// Piece prevent2: a creature, as long as the permanent itself is untapped (Thunderstaff).
    W4cPrevent2CreatureWhileThisUntapped,
    /// Piece prevent2: a source you control with one of these subtypes (Valley Flamecaller).
    W4cPrevent2YoursOfSubtypes(&'static [&'static str]),
    /// Lane dmgchange: a source you control, while this Room's right door is unlocked (Torture Pit).
    W4cDmgchangeYoursRightDoor,
    /// Lane dmgchange: a creature you control with a counter of any kind on it (Raphael, the Muscle).
    W4cDmgchangeYourCreatureWithCounter,
}

/// What the damage would be dealt to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmgRecipient {
    /// A permanent or player.
    Anyone,
    /// An opponent or a permanent an opponent controls.
    OpponentOrTheirs,
    /// You or another permanent you control.
    YouOrYourOthers,
    /// Another permanent you control with this subtype.
    YourOther(&'static str),
    /// The permanent itself.
    This,
    /// The permanent this Equipment or Aura is attached to.
    Attached,
    /// Piece prevent: a creature token you control (Emmara Tandris).
    W4cPreventYourCreatureTokens,
    /// Piece prevent: with `DmgSource::W4cPreventOfChosenPlayer`, the other chosen player or a
    /// permanent they control.
    W4cPreventOtherChosenPlayerOrTheirs,
    /// Piece prevent2: you.
    W4cPrevent2You,
    /// Piece prevent2: the permanent itself, as long as an artifact creature you control is attacking
    /// (Sanwell, Avenger Ace).
    W4cPrevent2ThisWhileYourArtifactCreatureAttacks,
    /// Lane dmgchange: an opponent, not their permanents (Torture Pit).
    W4cDmgchangeOpponent,
    /// Lane dmgchange: the player chosen as this entered or a permanent they control (Sawhorn Nemesis).
    W4cDmgchangeChosenPlayerOrTheirs,
    /// Lane dmgchange: any permanent you control with this subtype (Drogskol Reinforcements).
    W4cDmgchangeYours(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmgKind {
    Any,
    Combat,
    Noncombat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DmgChange {
    /// It deals this many times that damage instead.
    Times(u8),
    /// It deals that much damage plus N instead.
    Plus(u8),
    /// Prevent that damage.
    PreventAll,
    /// Prevent all but N of that damage.
    PreventAllBut(u8),
    /// Prevent that damage and put that many +1/+1 counters on the permanent.
    PreventAddCounters,
    /// Piece prevent2: prevent N of that damage (`Game::w4c_prevent2_prevent`).
    W4cPrevent2Some(u8),
}

/// One continuous effect that changes damage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DmgMod {
    pub source: DmgSource,
    pub to: DmgRecipient,
    pub kind: DmgKind,
    pub change: DmgChange,
}

/// This piece's statics on a card (`CardDef::zones.w4c_dmgmod`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cDmgmodExt {
    pub mods: &'static [DmgMod],
    /// "All damage is dealt as though its source had wither." (Everlasting Torment)
    pub all_damage_withers: bool,
    /// "Each creature you control assigns combat damage equal to its toughness rather than its
    /// power." (Felothar the Steadfast)
    pub yours_assign_by_toughness: bool,
    /// "Creatures you control can attack as though they didn't have defender."
    pub yours_attack_despite_defender: bool,
    /// An Aura's "Enchanted creature's controller may have it assign its combat damage as though it
    /// weren't blocked." (Indomitable Might; `Decision::AssignAsThoughUnblocked`)
    pub attached_may_assign_as_unblocked: bool,
    /// The same for the creature itself (Tornado Elemental).
    pub this_may_assign_as_unblocked: bool,
}

/// This piece's resolving effects ([`Effect::LaneW4cDmgmod`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgmodEffect {
    /// Of a "deals combat damage to a player" trigger: "until your next turn, if a source would deal
    /// damage to that player or a permanent that player controls, it deals double that damage
    /// instead." (Lightning, Army of One)
    DoubleToDamagedPlayer,
    /// The creature in the slot gains hexproof for as long as the source remains on the battlefield.
    HexproofWhileSource(u8),
    /// Prevent all damage that would be dealt by the creature in the slot for as long as the source
    /// remains on the battlefield.
    PreventFromWhileSource(u8),
    /// Discard cards equal to the sacrificed creature's power (the item's `extra`, with
    /// `Activated::victim_in_extra`), as it last existed.
    DiscardVictimPower,
    /// "Damage can't be prevented this turn." (Stomp): any source's, until the cleanup step.
    DamageCantBePreventedThisTurn,
}

/// What a permanent was as it left the battlefield, for damage its abilities deal afterwards.
#[derive(Clone, Copy, Debug)]
pub struct LastSource {
    pub id: ObjId,
    /// Its zone-change count once it had left.
    pub zcc: u32,
    pub controller: PlayerId,
    pub colors: [bool; 5],
    pub artifact: bool,
    pub creature: bool,
    pub plus_counter: bool,
    /// Lane dmgchange: it has a counter of any kind.
    pub any_counter: bool,
    pub mana_value: u32,
}

/// A creature affected for as long as `source` remains on the battlefield (both with their zcc).
#[derive(Clone, Copy, Debug)]
pub struct WhileSource {
    pub creature: (ObjId, u32),
    pub source: (ObjId, u32),
}

/// [`W4cDmgmodEffect::DoubleToDamagedPlayer`] in effect.
#[derive(Clone, Copy, Debug)]
pub struct DoubledPlayer {
    pub to: PlayerId,
    /// It ends as this player's next turn begins.
    pub by: PlayerId,
    /// The number of that turn, for when `by` has left the game (CR 800.4m).
    pub until: u32,
}

/// A creature as some damage was about to be dealt to it, for [`Game::w4c_excess_damage`].
#[derive(Clone, Copy, Debug)]
pub(super) struct BeforeDamage {
    /// What would have been lethal (CR 120.6, 702.2c).
    lethal: i32,
    /// `Game::w4c_damage_taken` until then.
    taken: i32,
}

/// This piece's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDmgmodState {
    /// A card with a piece of this module has been in this game (any zone, either face).
    pub on: bool,
    pub doubled: Vec<DoubledPlayer>,
    pub hexproof: Vec<WhileSource>,
    pub deals_none: Vec<WhileSource>,
    pub last: Vec<LastSource>,
    /// The creatures with a +1/+1 counter as this combat damage step's damage began to be dealt: it's
    /// all dealt at once (CR 510.2), so counters it adds or removes don't matter yet.
    pub combat_plus: Vec<ObjId>,
    /// The combat damage being dealt was raised by this piece.
    pub raised: bool,
    /// The turn in which damage can't be prevented (CR 615.12); cleared in its cleanup step.
    pub unpreventable_turn: Option<u32>,
}

/// No damage event is raised past this, however many doublers there are.
const CAP: i32 = 1 << 20;

fn uses_piece(d: &crate::card::CardDef) -> bool {
    d.zones.w4c_dmgmod != W4cDmgmodExt::default()
        || d.triggers
            .iter()
            .map(|t| &t.ability)
            .chain(d.activated.iter().map(|a| &a.ability))
            .any(|a| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cDmgmod(_))))
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): turns on the gate for a card with
    /// a piece of this module, either face.
    pub(super) fn w4c_dmgmod_note_def(&mut self, def: usize) {
        if !self.w4c_dmgmod.on {
            let d = &self.defs[def];
            self.w4c_dmgmod.on = uses_piece(d) || d.back.as_deref().is_some_and(uses_piece);
        }
    }

    /// The permanents whose static `f` picks, abilities intact.
    fn w4c_dmgmod_with<'a>(
        &'a self,
        f: impl Fn(&W4cDmgmodExt) -> bool + 'a,
    ) -> impl Iterator<Item = ObjId> + 'a {
        self.battlefield
            .iter()
            .copied()
            .filter(move |&x| f(&self.def_of(x).zones.w4c_dmgmod) && !self.lost_abilities(x))
    }

    /// `id` is about to leave the battlefield: remembers what it is.
    pub(super) fn w4c_dmgmod_leaving(&mut self, id: ObjId) {
        let entry = LastSource {
            zcc: self.obj(id).zcc + 1,
            ..self.w4c_dmgmod_now(id)
        };
        // Keep the objects that haven't moved again, one entry each, and those with an ability that
        // waits or resolves: that one deals damage as the object it came from (CR 608.2h).
        let mut last = std::mem::take(&mut self.w4c_dmgmod.last);
        let many = last.len() >= 64;
        last.retain(|e| {
            let still = e.id != id && (!many || self.obj(e.id).zcc == e.zcc);
            still || self.w4c_dmgmod_waits(e)
        });
        last.push(entry);
        self.w4c_dmgmod.last = last;
    }

    /// Whether an ability of the object `e` waits, is being put on the stack, is on it or resolves.
    fn w4c_dmgmod_waits(&self, e: &LastSource) -> bool {
        self.items
            .iter()
            .chain(&self.triggered)
            .chain(self.resolving.as_ref().map(|r| &r.item))
            .chain(self.choosing.as_ref().map(|c| &c.item))
            .any(|i| i.source == e.id && i.source_zcc.is_none_or(|z| z.abs_diff(e.zcc) <= 1))
    }

    fn w4c_dmgmod_now(&self, id: ObjId) -> LastSource {
        let t = self.types_of(id);
        LastSource {
            id,
            zcc: self.obj(id).zcc,
            controller: self.obj(id).controller,
            colors: self.colors_of(id),
            artifact: t.artifact,
            creature: t.creature,
            plus_counter: self.obj(id).counters > 0,
            any_counter: self.w4dc_any_counter(id), // game/w4c_dmgchange.rs
            mana_value: self.w4c_dmgmod_mana_value(id),
        }
    }

    /// The mana value of `id` where it is now (CR 202.3): X counts on the stack only, a split card or
    /// Room is the half being cast there, a Room's unlocked doors on the battlefield, and both halves
    /// elsewhere. (A transforming card's back face and a melded permanent have it in their `cost`.)
    pub(super) fn w4c_dmgmod_mana_value(&self, id: ObjId) -> u32 {
        let (d, o) = (self.def_of(id), self.obj(id));
        let spell = |i: &&StackItem| {
            i.source == id
                && (i.kind == StackKind::SpellCopy || (i.kind == StackKind::Spell && o.zone == Zone::Stack))
        };
        let resolving = self.resolving.as_ref().map(|r| &r.item).filter(spell);
        let half = d.omen.as_ref().map(|h| h.cost);
        if let Some(i) = resolving.or_else(|| self.items.iter().find(spell)) {
            let cost = match half {
                Some(h) if i.mode == Some(OMEN_MODE) => h,
                _ => d.cost,
            };
            return cost.mana_value() + cost.x as u32 * i.x as u32;
        }
        let left = match d.mana_ext.prototype {
            Some((cost, ..)) if o.prototyped => cost.mana_value(), // CR 719.3b
            _ => d.cost.mana_value(),
        };
        match half {
            Some(h) if d.subsystems.split_card => {
                let doors = if d.zones.room && o.zone == Zone::Battlefield {
                    self.room_doors_of(id)
                } else {
                    3
                };
                (if doors & 1 != 0 { left } else { 0 }) + (if doors & 2 != 0 { h.mana_value() } else { 0 })
            }
            _ => left,
        }
    }

    /// The source of some damage: as it is now, or as it last was on the battlefield if it has left.
    /// A copy of a spell is controlled by whoever controls the copy, not the card it copies. An emblem
    /// has no color, type or mana cost (CR 114.3), whatever card made it.
    fn w4c_dmgmod_source(&self, source: ObjId) -> LastSource {
        if self.in_combat_damage {
            let mut s = self.w4c_dmgmod_now(source);
            s.plus_counter = self.w4c_dmgmod.combat_plus.contains(&source);
            s.any_counter = self.w4dc.combat_counters.contains(&source);
            return s;
        }
        let item = self
            .resolving
            .as_ref()
            .map(|r| &r.item)
            .filter(|i| i.source == source);
        if let Some(i) = item.filter(|i| self.w4c_dmgmod_from_emblem(i)) {
            return LastSource {
                controller: i.controller,
                colors: [false; 5],
                artifact: false,
                creature: false,
                plus_counter: false,
                any_counter: false,
                mana_value: 0,
                ..self.w4c_dmgmod_now(source)
            };
        }
        let mut s = self
            .w4c_dmgmod_left(source, item)
            .unwrap_or_else(|| self.w4c_dmgmod_now(source));
        if let Some(i) = item.filter(|i| i.kind == StackKind::SpellCopy) {
            s.controller = i.controller;
        }
        s
    }

    /// Whether `item` is the triggered ability of an emblem. Its `source` is the card that made it.
    fn w4c_dmgmod_from_emblem(&self, item: &StackItem) -> bool {
        let StackKind::Trigger(n) = item.kind else {
            return false;
        };
        self.emblems.iter().any(|&(_, kind, card)| {
            let trigger = match kind {
                EmblemKind::OnAnySpellCast { trigger }
                | EmblemKind::Triggered { trigger, .. }
                | EmblemKind::OnYourColorSpellCast { trigger, .. } => Some(trigger),
                _ => None,
            };
            card == item.source && trigger == Some(n)
        })
    }

    /// `source` as it last was on the battlefield, if what deals the damage has left it. For an
    /// ability of its own that resolves (`item`) that's the object the ability came from, whatever the
    /// card has become since (CR 400.7).
    fn w4c_dmgmod_left(&self, source: ObjId, item: Option<&StackItem>) -> Option<LastSource> {
        let o = self.obj(source);
        let there = o.zone == Zone::Battlefield;
        let of = |zcc: u32| {
            self.w4c_dmgmod
                .last
                .iter()
                .find(|e| e.id == source && e.zcc == zcc)
                .copied()
        };
        let ability = item.filter(|i| !matches!(i.kind, StackKind::Spell | StackKind::SpellCopy));
        if let Some(z) = ability.and_then(|i| i.source_zcc) {
            // On the battlefield as the ability was put on the stack, and gone since.
            if let Some(e) = of(z + 1) {
                return Some(e);
            }
            if !there || o.zcc != z {
                // Gone already then: sacrificed as a cost, or it triggered as it died.
                if let Some(e) = of(z) {
                    return Some(e);
                }
                // A token that ceased to exist, or a commander put into the command zone, before its
                // trigger was put on the stack.
                if z > 0 && o.zcc == z && matches!(o.zone, Zone::Gone | Zone::Command) {
                    return of(z - 1);
                }
            }
        }
        of(o.zcc).filter(|_| !there)
    }

    fn w4c_dmgmod_applies(&self, x: ObjId, m: &DmgMod, s: &LastSource, target: Target) -> bool {
        let kind = match m.kind {
            DmgKind::Any => true,
            DmgKind::Combat => self.in_combat_damage,
            DmgKind::Noncombat => !self.in_combat_damage,
        };
        if !kind {
            return false;
        }
        let c = self.obj(x).controller;
        // What `x` was before it left and came back is another object (CR 400.7).
        let this = s.id == x && s.zcc == self.obj(x).zcc;
        let attached = self
            .obj(x)
            .attached_to
            .filter(|&(h, z)| self.obj(h).zcc == z && self.obj(h).zone == Zone::Battlefield)
            .map(|(h, _)| h);
        let from = match m.source {
            DmgSource::Any => true,
            DmgSource::Yours => s.controller == c,
            DmgSource::AnotherYours => s.controller == c && !this,
            DmgSource::YoursOfColorOrArtifact(k) => s.controller == c && (s.artifact || s.colors[k as usize]),
            DmgSource::YourCreatureWithPlusCounter => s.controller == c && s.creature && s.plus_counter,
            DmgSource::YoursWithOddManaValue => s.controller == c && s.mana_value % 2 == 1,
            DmgSource::This => this,
            DmgSource::Attached => attached == Some(s.id),
            DmgSource::CreatureOtherThanAttached => s.creature && attached != Some(s.id),
            DmgSource::W4cPreventOfChosenPlayer => self.w4c_prevent_other_chosen(x, s.controller).is_some(),
            DmgSource::W4cPrevent2Opponents => s.controller != c,
            DmgSource::W4cDmgchangeYourCreatureWithCounter => {
                s.controller == c && s.creature && s.any_counter
            }
            DmgSource::W4cDmgchangeYoursRightDoor => s.controller == c && self.door_applies(x, 1),
            DmgSource::W4cPrevent2CreatureWhileThisUntapped => s.creature && !self.obj(x).tapped,
            DmgSource::W4cPrevent2YoursOfSubtypes(subs) => {
                s.controller == c && self.w4c_prevent2_source_is(s.id, subs)
            }
        };
        if !from {
            return false;
        }
        let (player, permanent) = match target {
            Target::Player(p) => (p, None),
            Target::Object(id) if self.obj(id).zone == Zone::Battlefield => {
                (self.obj(id).controller, Some(id))
            }
            Target::Object(_) => return false,
        };
        match m.to {
            DmgRecipient::Anyone => true,
            DmgRecipient::OpponentOrTheirs => player != c,
            DmgRecipient::YouOrYourOthers => player == c && permanent != Some(x),
            DmgRecipient::YourOther(sub) => {
                player == c && permanent.is_some_and(|id| id != x && self.has_subtype(id, sub))
            }
            DmgRecipient::This => permanent == Some(x),
            DmgRecipient::Attached => permanent.is_some() && permanent == attached,
            DmgRecipient::W4cPreventYourCreatureTokens => {
                player == c && permanent.is_some_and(|id| self.is_token(id) && self.types_of(id).creature)
            }
            DmgRecipient::W4cPreventOtherChosenPlayerOrTheirs => {
                self.w4c_prevent_other_chosen(x, s.controller) == Some(player)
            }
            DmgRecipient::W4cPrevent2You => target == Target::Player(c),
            DmgRecipient::W4cDmgchangeOpponent => permanent.is_none() && player != c,
            DmgRecipient::W4cDmgchangeChosenPlayerOrTheirs => self.mppd_chosen_opponent(x) == Some(player),
            DmgRecipient::W4cDmgchangeYours(sub) => {
                player == c && permanent.is_some_and(|id| self.has_subtype(id, sub))
            }
            DmgRecipient::W4cPrevent2ThisWhileYourArtifactCreatureAttacks => {
                permanent == Some(x) && self.w4c_prevent2_artifact_creature_attacks(c)
            }
        }
    }

    /// The changes to this damage, one per permanent and ability of it that applies.
    fn w4c_dmgmod_changes(&self, source: ObjId, target: Target) -> Vec<DmgChange> {
        let mut s = None;
        let mut v = Vec::new();
        for x in self.w4c_dmgmod_with(|e| !e.mods.is_empty()) {
            let s = s.get_or_insert_with(|| self.w4c_dmgmod_source(source));
            for m in self.def_of(x).zones.w4c_dmgmod.mods {
                if self.w4c_dmgmod_applies(x, m, s, target) {
                    v.push(m.change);
                }
            }
        }
        v
    }

    fn w4c_dmgmod_raised(&mut self, from: i32, to: i32) -> i32 {
        self.w4c_dmgmod.raised |= self.in_combat_damage && to > from;
        to
    }

    /// `amount` damage after every "deals double that damage instead" of this piece.
    pub(super) fn w4c_dmgmod_times(&mut self, source: ObjId, target: Target, amount: i32) -> i32 {
        if amount <= 0 {
            return amount;
        }
        let mut n = amount;
        for c in self.w4c_dmgmod_changes(source, target) {
            if let DmgChange::Times(k) = c {
                n = n.saturating_mul(k as i32).min(CAP.max(amount));
            }
        }
        let to = match target {
            Target::Player(p) => Some(p),
            Target::Object(id) if self.obj(id).zone == Zone::Battlefield => Some(self.obj(id).controller),
            Target::Object(_) => None,
        };
        for e in &self.w4c_dmgmod.doubled {
            if Some(e.to) == to {
                n = n.saturating_mul(2).min(CAP.max(amount));
            }
        }
        self.w4c_dmgmod_raised(amount, n)
    }

    /// `amount` damage after every "that much damage plus N instead" of this piece.
    pub(super) fn w4c_dmgmod_plus(&mut self, source: ObjId, target: Target, amount: i32) -> i32 {
        if amount <= 0 {
            return amount; // no damage to add to (CR 120.8)
        }
        let mut n = amount;
        for c in self.w4c_dmgmod_changes(source, target) {
            if let DmgChange::Plus(k) = c {
                n = n.saturating_add(k as i32);
            }
        }
        self.w4c_dmgmod_raised(amount, n)
    }

    /// "Prevent that damage and put that many +1/+1 counters on it", for damage that can be prevented:
    /// whether it applied, so that no damage is dealt. Its controller may apply it at any point among
    /// the replacements (CR 616.1); this is the one that gives the most counters.
    pub(super) fn w4c_dmgmod_into_counters(&mut self, source: ObjId, target: Target, amount: i32) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        if amount <= 0
            || !self
                .w4c_dmgmod_changes(source, target)
                .contains(&DmgChange::PreventAddCounters)
        {
            return false;
        }
        let n = if self.lppa.watch.is_empty() {
            amount
        } else {
            self.lppa_plus_two(source, target, amount) // Torbran (game/lp_pa.rs)
        };
        let n = self.w4c_dmgmod_plus(source, target, n);
        let n = n.saturating_mul(self.damage_doubling(source, target));
        let n = self.w4c_dmgmod_times(source, target, n);
        let gisela = self
            .opponents_permanents(self.obj(id).controller)
            .filter(|&x| self.def_of(x).prevents_half_damage_to_you_and_yours && !self.lost_abilities(x))
            .count();
        let n = n.saturating_mul(1 << gisela.min(10));
        self.w4c_dmgmod_put_counters(id, n);
        self.lpns_damage_prevented(target, n);
        true
    }

    /// The counters are the static ability's, not those of the spell that's resolving.
    fn w4c_dmgmod_put_counters(&mut self, id: ObjId, n: i32) {
        let resolving = self.resolving.take();
        self.add_counters(id, n);
        self.resolving = resolving;
    }

    /// What's left of `amount` damage after this piece's prevention; `None` if all of it is
    /// prevented. Unpreventable damage is dealt in full, but the counters are still put on (CR
    /// 615.12); the others are `w4c_dmgmod_into_counters`'s.
    pub(super) fn w4c_dmgmod_prevent(
        &mut self,
        source: ObjId,
        target: Target,
        amount: i32,
        unpreventable: bool,
    ) -> Option<i32> {
        if amount <= 0 {
            return Some(amount);
        }
        let changes = self.w4c_dmgmod_changes(source, target);
        if unpreventable {
            if let Target::Object(id) = target {
                let each = changes.iter().filter(|&&c| c == DmgChange::PreventAddCounters);
                for _ in 0..each.count() {
                    self.w4c_dmgmod_put_counters(id, amount);
                }
            }
            return Some(amount);
        }
        if self.w4c_dmgmod_silenced(source) || changes.contains(&DmgChange::PreventAll) {
            self.lpns_damage_prevented(target, amount);
            return None;
        }
        let left = changes.iter().fold(amount, |n, c| match c {
            DmgChange::PreventAllBut(k) => n.min(*k as i32),
            _ => n,
        });
        self.lpns_damage_prevented(target, amount - left);
        (left > 0).then_some(left)
    }

    fn w4c_dmgmod_lasts(&self, e: &WhileSource) -> bool {
        let (s, z) = e.source;
        self.obj(s).zone == Zone::Battlefield && self.obj(s).zcc == z
    }

    /// `x` phases out: what lasts "for as long as" it remains on the battlefield ends now, and doesn't
    /// come back with it (CR 702.26f).
    pub(super) fn w4c_dmgmod_phased_out(&mut self, x: ObjId) {
        self.w4c_dmgmod.hexproof.retain(|e| e.source.0 != x);
        self.w4c_dmgmod.deals_none.retain(|e| e.source.0 != x);
    }

    /// Whether all damage by `source` is prevented: it's a creature a
    /// [`W4cDmgmodEffect::PreventFromWhileSource`] names, there still or gone (an ability of its may
    /// still deal damage).
    fn w4c_dmgmod_silenced(&self, source: ObjId) -> bool {
        let named = |e: &&WhileSource| e.creature.0 == source && self.w4c_dmgmod_lasts(e);
        if !self.w4c_dmgmod.deals_none.iter().any(|e| named(&e)) {
            return false;
        }
        let zcc = self.w4c_dmgmod_source(source).zcc;
        self.w4c_dmgmod
            .deals_none
            .iter()
            .filter(named)
            .any(|e| zcc == e.creature.1 || zcc == e.creature.1 + 1)
    }

    /// This combat damage step's damage is about to be dealt.
    pub(super) fn w4c_dmgmod_combat_begins(&mut self) {
        let plus = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).counters > 0)
            .collect();
        self.w4c_dmgmod.combat_plus = plus;
        self.w4dc_note_counters(); // game/w4c_dmgchange.rs
        self.w4c_dmgmod.raised = false;
    }

    /// The combat damage `source` just dealt to a player (`seen`: at most what it assigned): the
    /// amount actually dealt, if this piece raised it ("that many", CR 510.3a). `from`: the events
    /// before it was dealt.
    pub(super) fn w4c_dmgmod_hit(
        &mut self,
        from: usize,
        source: ObjId,
        seen: Option<(PlayerId, i32)>,
    ) -> Option<(PlayerId, i32)> {
        if !std::mem::take(&mut self.w4c_dmgmod.raised) {
            return seen;
        }
        self.events[from..].iter().find_map(|e| match *e {
            Event::Damage {
                source: s,
                target: Target::Player(q),
                amount,
            } if s == source && amount > 0 => Some((q, amount)),
            _ => None,
        })
    }

    /// Combat damage has been dealt: this piece's "deals combat damage to a player" triggers remember
    /// which player, whatever happens to their source before they resolve.
    pub(super) fn w4c_dmgmod_note_hits(&mut self, from: usize) {
        for i in 0..self.triggered.len() {
            let t = &self.triggered[i];
            let ours = t.about.is_none()
                && matches!(t.kind, StackKind::Trigger(_))
                && self
                    .ability_of(t)
                    .effects
                    .contains(&Effect::LaneW4cDmgmod(W4cDmgmodEffect::DoubleToDamagedPlayer));
            if !ours {
                continue;
            }
            let source = t.source;
            let q = self.events[from..].iter().find_map(|e| match *e {
                Event::Damage {
                    source: s,
                    target: Target::Player(q),
                    amount,
                } if s == source && amount > 0 => Some(q),
                _ => None,
            });
            self.triggered[i].about = q;
        }
    }

    /// `active`'s turn begins: "until your next turn" ends for them (and for a player who has left,
    /// when that turn would have begun).
    pub(super) fn w4c_dmgmod_turn_began(&mut self, active: PlayerId) {
        let mut v = std::mem::take(&mut self.w4c_dmgmod.doubled);
        v.retain(|e| e.by != active && !(self.has_left(e.by) && self.turn >= e.until));
        self.w4c_dmgmod.doubled = v;
    }

    /// Whether all damage is dealt as though its source had wither.
    pub(super) fn w4c_dmgmod_withers(&self) -> bool {
        self.w4c_dmgmod_with(|e| e.all_damage_withers).next().is_some()
    }

    /// A creature was dealt `amount` damage as -1/-1 counters: the "is dealt damage" watchers that
    /// `lpr_wither_damage` doesn't tell (only while this piece makes all damage wither).
    pub(super) fn w4c_dmgmod_withered(&mut self, id: ObjId, amount: i32) {
        if !self.w4c_dmgmod_withers() {
            return;
        }
        if self.grpd.on {
            self.grpd_creature_dealt_damage(id, amount); // She-Hulk (game/gr_pd.rs)
        }
        if !self.lppa.watch.is_empty() {
            self.lppa_dealt_damage(id, amount); // Wrathful Red Dragon (game/lp_pa.rs)
        }
    }

    /// All damage dealt to `id` this turn, as the object it is now, whether it was marked or not and
    /// whether it's still marked (`Object::damage_by`).
    pub(super) fn w4c_damage_taken(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        if o.damage_by.0 != self.turn {
            return 0;
        }
        let before = o.w4c_damage_before_entering;
        let all: i32 = o.damage_by.1.iter().sum();
        all - if before.0 == self.turn { before.1 } else { 0 }
    }

    /// Whether the creature `id` "was dealt damage this turn".
    pub(super) fn w4c_dealt_damage_this_turn(&self, id: ObjId) -> bool {
        self.obj(id).damage > 0 || self.w4c_damage_taken(id) > 0
    }

    /// The creature `id` before some damage, all of it from sources with or all without deathtouch.
    pub(super) fn w4c_before_damage(&self, id: ObjId, deathtouch: bool) -> BeforeDamage {
        BeforeDamage {
            lethal: self.lethal_damage(id, deathtouch),
            taken: self.w4c_damage_taken(id),
        }
    }

    /// The excess damage dealt to the creature `id` since `before` (CR 120.10): what it was dealt,
    /// after every replacement and prevention, beyond what was lethal.
    pub(super) fn w4c_excess_damage(&self, id: ObjId, before: BeforeDamage) -> i32 {
        (self.w4c_damage_taken(id) - before.taken - before.lethal).max(0)
    }

    /// Whether creature `a` assigns combat damage equal to its toughness (CR 510.1a).
    pub(super) fn w4c_dmgmod_by_toughness(&self, a: ObjId) -> bool {
        let c = self.obj(a).controller;
        self.w4c_dmgmod_with(|e| e.yours_assign_by_toughness)
            .any(|x| self.obj(x).controller == c)
    }

    /// `asked` (Zilortha's attackers this step) and each other blocked attacker with an Aura whose
    /// "may have it assign its combat damage as though it weren't blocked" applies. Its controller, the
    /// active player, is asked about each one, whoever controls the Aura.
    pub(super) fn w4c_dmgmod_unblocked(&self, mut asked: Vec<ObjId>, first_strike: bool) -> Vec<ObjId> {
        let Some(combat) = &self.combat else {
            return asked;
        };
        let mut on: Vec<(ObjId, u32)> = self
            .w4c_dmgmod_with(|e| e.attached_may_assign_as_unblocked)
            .filter_map(|x| self.obj(x).attached_to)
            .collect();
        let own = self.w4c_dmgmod_with(|e| e.this_may_assign_as_unblocked);
        on.extend(own.map(|x| (x, self.obj(x).zcc)));
        for &a in &combat.attackers {
            if on.contains(&(a, self.obj(a).zcc))
                && !asked.contains(&a)
                && combat.is_blocked(a)
                && self.types_of(a).creature
                && self.combat_damage_amount(a) > 0
                && self.deals_damage_now(a, first_strike)
            {
                asked.push(a);
            }
        }
        asked
    }

    /// The keywords of `id` for declaring it as an attacker.
    pub(super) fn w4c_dmgmod_attack_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let c = self.obj(id).controller;
        if k.has(Keywords::DEFENDER)
            && self
                .w4c_dmgmod_with(|e| e.yours_attack_despite_defender)
                .any(|x| self.obj(x).controller == c)
        {
            k.without(Keywords::DEFENDER)
        } else {
            k
        }
    }

    /// The keywords of `id`, with hexproof if a [`W4cDmgmodEffect::HexproofWhileSource`] gives it.
    pub(super) fn w4c_dmgmod_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let zcc = self.obj(id).zcc;
        let yes = self
            .w4c_dmgmod
            .hexproof
            .iter()
            .any(|e| e.creature == (id, zcc) && self.w4c_dmgmod_lasts(e));
        if yes {
            k.with(Keywords::HEXPROOF)
        } else {
            k
        }
    }

    /// The creature in `slot` and the ability's source, if both are still there: an effect "for as
    /// long as [the source] remains" that starts too late does nothing (CR 611.2b).
    fn w4c_dmgmod_link(&self, item: &StackItem, legal: &[bool], slot: u8) -> Option<WhileSource> {
        let id = Game::slot_object(item, legal, slot)?;
        let s = self.obj(item.source);
        let there = s.zone == Zone::Battlefield
            && item.source_zcc.is_none_or(|z| z == s.zcc)
            && !self.phased_out_now(item.source);
        (there && self.obj(id).zone == Zone::Battlefield).then(|| WhileSource {
            creature: (id, self.obj(id).zcc),
            source: (item.source, s.zcc),
        })
    }

    pub(super) fn w4c_dmgmod_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDmgmodEffect) {
        self.w4c_dmgmod.on = true;
        match e {
            W4cDmgmodEffect::DamageCantBePreventedThisTurn => {
                self.w4c_dmgmod.unpreventable_turn = Some(self.turn);
            }
            W4cDmgmodEffect::DoubleToDamagedPlayer => {
                let by = item.controller;
                let entry = DoubledPlayer {
                    to: self.damaged_player(item),
                    by,
                    until: self.next_turn_of(by),
                };
                self.w4c_dmgmod.doubled.push(entry);
            }
            W4cDmgmodEffect::HexproofWhileSource(slot) => {
                if let Some(l) = self.w4c_dmgmod_link(item, legal, slot) {
                    let mut v = std::mem::take(&mut self.w4c_dmgmod.hexproof);
                    v.retain(|e| self.w4c_dmgmod_lasts(e));
                    v.push(l);
                    self.w4c_dmgmod.hexproof = v;
                }
            }
            W4cDmgmodEffect::PreventFromWhileSource(slot) => {
                if let Some(l) = self.w4c_dmgmod_link(item, legal, slot) {
                    let mut v = std::mem::take(&mut self.w4c_dmgmod.deals_none);
                    v.retain(|e| self.w4c_dmgmod_lasts(e));
                    v.push(l);
                    self.w4c_dmgmod.deals_none = v;
                }
            }
            W4cDmgmodEffect::DiscardVictimPower => {
                let n = item
                    .extra
                    .map_or(0, |v| self.obj(v).last_power.clamp(0, u8::MAX as i32))
                    as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Discard { who: Who::You, n });
                }
            }
        }
    }

    /// Piece prevent (game/w4c_prevent.rs) reads sources the same way.
    pub(super) fn w4c_prevent_source(&self, source: ObjId) -> LastSource {
        self.w4c_dmgmod_source(source)
    }

    /// Piece prevent2 (game/w4c_prevent2.rs): how much of this damage "prevent N of that damage" stops.
    pub(super) fn w4c_prevent2_some(&self, source: ObjId, target: Target) -> i32 {
        let changes = self.w4c_dmgmod_changes(source, target);
        let some = changes.iter().map(|c| match c {
            DmgChange::W4cPrevent2Some(n) => *n as i32,
            _ => 0,
        });
        some.sum()
    }

    /// Piece prevent2: whether a source of damage has one of these subtypes, as it is or as it last was
    /// on the battlefield.
    fn w4c_prevent2_source_is(&self, source: ObjId, subs: &[&'static str]) -> bool {
        let gone = self.obj(source).zone != Zone::Battlefield;
        subs.iter().any(|&sub| {
            self.has_subtype(source, sub) || (gone && self.obj(source).last_subtypes.contains(&sub))
        })
    }

    /// Piece prevent2: whether an artifact creature `p` controls is attacking.
    fn w4c_prevent2_artifact_creature_attacks(&self, p: PlayerId) -> bool {
        self.combat.as_ref().is_some_and(|combat| {
            combat.attackers.iter().any(|&a| {
                let t = self.types_of(a);
                let there = self.obj(a).zone == Zone::Battlefield && self.obj(a).controller == p;
                there && t.artifact && t.creature
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::DmgChange::*;
    use super::DmgRecipient as To;
    use super::DmgSource as From;
    use super::*;
    use crate::card::CardDef;
    use crate::Color;

    const fn m(source: DmgSource, to: DmgRecipient, kind: DmgKind, change: DmgChange) -> DmgMod {
        DmgMod {
            source,
            to,
            kind,
            change,
        }
    }

    const PLAINS: usize = 0;
    const BEAR: usize = 1; // 2/2
    const LINKER: usize = 2; // 2/2 lifelink
    const STING: usize = 3; // 4/4 deathtouch, trample
    const WALL: usize = 4; // 0/6 defender
    const WALKER: usize = 5; // a planeswalker
    const DOUBLER: usize = 6; // your sources, anyone, times two
    const PLUS: usize = 7; // another source of yours, noncombat, plus one
    const OPP_PLUS: usize = 8; // your red or artifact sources, opponents and theirs, plus one
    const COUNTER_DOUBLER: usize = 9; // your creatures with a +1/+1 counter, times two
    const FOG: usize = 10; // combat damage to and by this, prevented
    const WANDERER: usize = 11; // noncombat damage to you and your others, prevented
    const ALTISAUR: usize = 12; // your other Dinosaurs: all but 1 prevented
    const DINO: usize = 13; // 3/6 Dinosaur
    const HABIT: usize = 14; // attached: prevent, that many counters
    const FLAIL: usize = 15; // attached: combat damage by it, and to it by another creature, doubled
    const OLD_DOUBLER: usize = 16; // an existing doubler (Twinflame Tyrant's flag)
    const GISELA: usize = 17; // an existing doubler and half-preventer
    const UNPREVENTABLE: usize = 18; // an existing "damage can't be prevented"
    const TORMENT: usize = 19; // all damage withers
    const FELOTHAR: usize = 20; // toughness, defenders attack
    const RED: usize = 21; // red 2/2
    const ROBOT: usize = 22; // artifact 2/2
    const OBOSH: usize = 23; // your sources with an odd mana value, times two
    const MIGHT: usize = 24; // attached: may assign as though unblocked
    const ODD: usize = 25; // 2/2 for {2}{W}
    const X_COST: usize = 26; // a 2/2 for {X}{W}{W}
    const TOKEN: usize = 27; // a 2/2 token

    fn defs() -> Arc<Vec<CardDef>> {
        let none = Keywords::NONE;
        let holder = |name: &'static str, mods: &'static [DmgMod]| {
            let mut d = CardDef::creature(name, "{4}{W}", 0, 40, none);
            d.zones.w4c_dmgmod.mods = mods;
            d
        };
        let mut walker = CardDef::creature("Walker", "{3}{W}", 0, 0, none);
        walker.types.creature = false;
        walker.types.planeswalker = true;
        let mut dino = CardDef::creature("Dino", "{2}{W}", 3, 6, none);
        dino.subtypes = vec!["Dinosaur".into()];
        let mut old = CardDef::creature("Old Doubler", "{4}{W}", 0, 40, none);
        old.doubles_damage_to_opponents = true;
        let mut gisela = CardDef::creature("Half", "{4}{W}", 0, 40, none);
        gisela.prevents_half_damage_to_you_and_yours = true;
        let mut unpreventable = CardDef::creature("Leyline", "{4}{W}", 0, 40, none);
        unpreventable.gr_pc.damage_cant_be_prevented = true;
        let mut torment = CardDef::creature("Torment", "{4}{W}", 0, 40, none);
        torment.zones.w4c_dmgmod.all_damage_withers = true;
        let mut felothar = CardDef::creature("Felothar", "{4}{W}", 0, 5, none);
        felothar.zones.w4c_dmgmod.yours_assign_by_toughness = true;
        felothar.zones.w4c_dmgmod.yours_attack_despite_defender = true;
        let mut robot = CardDef::creature("Robot", "{2}", 2, 2, none);
        robot.types.artifact = true;
        let mut might = CardDef::creature("Might", "{3}{W}", 0, 40, none);
        might.zones.w4c_dmgmod.attached_may_assign_as_unblocked = true;
        let mut red = CardDef::creature("Red", "{1}{R}", 2, 2, none);
        red.colors[3] = true;
        let mut token = CardDef::creature("Token", "", 2, 2, none);
        token.token = true;
        Arc::new(vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, none),
            CardDef::creature("Linker", "{1}{W}", 2, 2, Keywords::LIFELINK),
            CardDef::creature(
                "Sting",
                "{3}{W}",
                4,
                4,
                Keywords::DEATHTOUCH.with(Keywords::TRAMPLE),
            ),
            CardDef::creature("Wall", "{1}{W}", 0, 6, Keywords::DEFENDER),
            walker,
            holder(
                "Doubler",
                const { &[m(From::Yours, To::Anyone, DmgKind::Any, Times(2))] },
            ),
            holder(
                "Plus",
                const { &[m(From::AnotherYours, To::Anyone, DmgKind::Noncombat, Plus(1))] },
            ),
            holder(
                "Opp Plus",
                const {
                    &[m(
                        From::YoursOfColorOrArtifact(3),
                        To::OpponentOrTheirs,
                        DmgKind::Any,
                        Plus(1),
                    )]
                },
            ),
            holder(
                "Counter Doubler",
                const {
                    &[m(
                        From::YourCreatureWithPlusCounter,
                        To::Anyone,
                        DmgKind::Any,
                        Times(2),
                    )]
                },
            ),
            holder(
                "Fog",
                const {
                    &[
                        m(From::Any, To::This, DmgKind::Combat, PreventAll),
                        m(From::This, To::Anyone, DmgKind::Combat, PreventAll),
                    ]
                },
            ),
            holder(
                "Wanderer",
                const { &[m(From::Any, To::YouOrYourOthers, DmgKind::Noncombat, PreventAll)] },
            ),
            holder(
                "Altisaur",
                const {
                    &[m(
                        From::Any,
                        To::YourOther("Dinosaur"),
                        DmgKind::Any,
                        PreventAllBut(1),
                    )]
                },
            ),
            dino,
            holder(
                "Habit",
                const { &[m(From::Any, To::Attached, DmgKind::Any, PreventAddCounters)] },
            ),
            holder(
                "Flail",
                const {
                    &[
                        m(From::Attached, To::Anyone, DmgKind::Combat, Times(2)),
                        m(
                            From::CreatureOtherThanAttached,
                            To::Attached,
                            DmgKind::Combat,
                            Times(2),
                        ),
                    ]
                },
            ),
            old,
            gisela,
            unpreventable,
            torment,
            felothar,
            red,
            robot,
            holder(
                "Obosh",
                const { &[m(From::YoursWithOddManaValue, To::Anyone, DmgKind::Any, Times(2))] },
            ),
            might,
            CardDef::creature("Odd", "{2}{W}", 2, 2, none),
            CardDef::creature("X", "{X}{W}{W}", 2, 2, none),
            token,
        ])
    }

    fn board() -> Game {
        let mut g = Game::empty(defs(), 1, 0);
        for p in 0..2 {
            for _ in 0..10 {
                g.add_card(p, DINO, Zone::Library); // no lands: nothing to play before attacking
            }
        }
        g
    }

    /// Four seats at 40 life, with nothing on the battlefield.
    fn four() -> Game {
        let deck = vec![PLAINS; 99];
        let decks: Vec<&[usize]> = (0..4).map(|_| deck.as_slice()).collect();
        let cmd = [BEAR];
        let cmds: Vec<&[usize]> = (0..4).map(|_| cmd.as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [true; MAX_SEATS],
        };
        Game::new_commander_seats(defs(), &decks, &cmds, options, 7, 0)
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn attach(g: &mut Game, what: ObjId, to: ObjId) {
        let zcc = g.obj(to).zcc;
        g.obj_mut(what).attached_to = Some((to, zcc));
    }

    /// `n` damage from `source` to player `p`; the life lost.
    fn hit(g: &mut Game, source: ObjId, p: PlayerId, n: i32) -> i32 {
        let before = g.players[p].life;
        g.deal_damage(source, Target::Player(p), n);
        before - g.players[p].life
    }

    /// `n` damage from `source` to creature `id`; the damage newly marked on it.
    fn mark(g: &mut Game, source: ObjId, id: ObjId, n: i32) -> i32 {
        let before = g.obj(id).damage;
        g.deal_damage(source, Target::Object(id), n);
        g.obj(id).damage - before
    }

    fn combat<R>(g: &mut Game, f: impl FnOnce(&mut Game) -> R) -> R {
        g.w4c_dmgmod_combat_begins();
        g.in_combat_damage = true;
        let r = f(g);
        g.in_combat_damage = false;
        r
    }

    #[test]
    fn doublers_stack_and_plus_comes_after_them() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        let theirs = put(&mut g, 1, BEAR);
        assert_eq!(hit(&mut g, bear, 1, 3), 3);
        put(&mut g, 0, DOUBLER);
        assert_eq!(hit(&mut g, bear, 1, 1), 2);
        put(&mut g, 0, DOUBLER);
        assert_eq!(hit(&mut g, bear, 1, 1), 4, "two copies");
        put(&mut g, 0, PLUS);
        assert_eq!(hit(&mut g, bear, 1, 1), 5, "(1 * 2 * 2) + 1");
        put(&mut g, 0, PLUS);
        assert_eq!(hit(&mut g, bear, 1, 1), 6);
        assert_eq!(hit(&mut g, bear, 0, 1), 6, "you, too: a permanent or player");
        assert_eq!(hit(&mut g, theirs, 0, 1), 1, "not their sources");
        assert_eq!(mark(&mut g, bear, theirs, 1), 6);
    }

    #[test]
    fn zero_damage_stays_zero() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        put(&mut g, 0, DOUBLER);
        put(&mut g, 0, PLUS);
        let habit = put(&mut g, 1, HABIT);
        let target = put(&mut g, 1, DINO);
        attach(&mut g, habit, target);
        assert_eq!(hit(&mut g, bear, 1, 0), 0);
        g.deal_damage(bear, Target::Object(target), 0);
        assert_eq!((g.obj(target).damage, g.obj(target).counters), (0, 0));
    }

    #[test]
    fn another_source_and_noncombat_only() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        let plus = put(&mut g, 0, PLUS);
        assert_eq!(hit(&mut g, bear, 1, 2), 3);
        assert_eq!(hit(&mut g, plus, 1, 2), 2, "not from itself");
        assert_eq!(
            combat(&mut g, |g| hit(g, bear, 1, 2)),
            2,
            "combat damage isn't changed"
        );
    }

    #[test]
    fn red_or_artifact_sources_against_each_opponent_at_four_seats() {
        let mut g = four();
        put(&mut g, 0, OPP_PLUS);
        let (red, robot, bear) = (put(&mut g, 0, RED), put(&mut g, 0, ROBOT), put(&mut g, 0, BEAR));
        for q in 1..4 {
            assert_eq!(hit(&mut g, red, q, 2), 3, "opponent {q}");
            assert_eq!(hit(&mut g, robot, q, 2), 3, "opponent {q}");
            assert_eq!(hit(&mut g, bear, q, 2), 2, "a white creature");
            let dino = put(&mut g, q, DINO);
            assert_eq!(mark(&mut g, red, dino, 2), 3, "a permanent opponent {q} controls");
        }
        assert_eq!(hit(&mut g, red, 0, 2), 2, "not you");
        let yours = put(&mut g, 0, DINO);
        assert_eq!(mark(&mut g, red, yours, 2), 2);
        let foreign = put(&mut g, 2, RED);
        assert_eq!(hit(&mut g, foreign, 3, 2), 2, "not another player's source");
    }

    #[test]
    fn existing_doublers_and_preventers_are_unchanged() {
        // The same board with and without this piece's gate on.
        let run = |ours: bool| {
            let mut g = board();
            let bear = put(&mut g, 0, BEAR);
            put(&mut g, 0, OLD_DOUBLER);
            if ours {
                put(&mut g, 1, FOG); // on, but it doesn't apply
            }
            assert_eq!(g.w4c_dmgmod.on, ours);
            let a = hit(&mut g, bear, 1, 3);
            put(&mut g, 1, GISELA);
            let b = hit(&mut g, bear, 1, 3); // doubled to 6, half prevented
            let c = combat(&mut g, |g| hit(g, bear, 1, 3));
            put(&mut g, 0, UNPREVENTABLE);
            (a, b, c, hit(&mut g, bear, 1, 3))
        };
        assert_eq!(run(false), (6, 3, 3, 6));
        assert_eq!(run(true), run(false));
    }

    #[test]
    fn ours_and_an_existing_doubler_multiply_before_a_half_is_prevented() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        put(&mut g, 0, OLD_DOUBLER);
        put(&mut g, 0, DOUBLER);
        assert_eq!(hit(&mut g, bear, 1, 1), 4);
        put(&mut g, 0, PLUS);
        put(&mut g, 1, GISELA);
        assert_eq!(hit(&mut g, bear, 1, 1), 2, "5, half prevented rounded up");
    }

    #[test]
    fn lifelink_gains_the_changed_amount() {
        let mut g = board();
        let linker = put(&mut g, 0, LINKER);
        put(&mut g, 0, DOUBLER);
        let before = g.players[0].life;
        hit(&mut g, linker, 1, 2);
        assert_eq!(g.players[0].life, before + 4);
        put(&mut g, 1, WANDERER);
        assert_eq!(hit(&mut g, linker, 1, 2), 0);
        assert_eq!(g.players[0].life, before + 4, "prevented: nothing gained");
    }

    #[test]
    fn prevention_reaches_you_and_your_others_not_itself() {
        let mut g = four();
        let bear = put(&mut g, 0, BEAR);
        let wanderer = put(&mut g, 2, WANDERER);
        let (theirs, walker) = (put(&mut g, 2, DINO), put(&mut g, 2, WALKER));
        g.obj_mut(walker).loyalty = 5;
        assert_eq!(hit(&mut g, bear, 2, 3), 0);
        assert_eq!(mark(&mut g, bear, theirs, 3), 0);
        g.deal_damage(bear, Target::Object(walker), 3);
        assert_eq!(g.obj(walker).loyalty, 5);
        assert_eq!(mark(&mut g, bear, wanderer, 3), 3, "\"other permanents\"");
        assert_eq!(hit(&mut g, bear, 1, 3), 3, "another player");
        assert_eq!(hit(&mut g, bear, 3, 3), 3, "another player");
        assert_eq!(combat(&mut g, |g| hit(g, bear, 2, 3)), 3, "combat damage");
    }

    #[test]
    fn all_but_one_for_other_dinosaurs() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        put(&mut g, 0, DOUBLER);
        let altisaur = put(&mut g, 1, ALTISAUR);
        let (dino, other) = (put(&mut g, 1, DINO), put(&mut g, 1, WALL));
        assert_eq!(mark(&mut g, bear, dino, 3), 1, "after the doubling");
        put(&mut g, 1, ALTISAUR);
        assert_eq!(mark(&mut g, bear, dino, 3), 1, "two copies leave 1, not 0");
        assert_eq!(mark(&mut g, bear, other, 1), 2, "not a Dinosaur");
        assert_eq!(mark(&mut g, bear, altisaur, 1), 2, "it isn't one here");
        let mine = put(&mut g, 0, DINO);
        assert_eq!(mark(&mut g, bear, mine, 1), 2, "not another player's");
        put(&mut g, 1, GISELA);
        assert_eq!(mark(&mut g, bear, dino, 3), 0, "half of the 1, rounded up, too");
    }

    #[test]
    fn prevented_damage_becomes_counters_once() {
        let mut g = board();
        let linker = put(&mut g, 0, LINKER);
        put(&mut g, 0, DOUBLER);
        let dino = put(&mut g, 1, DINO);
        for _ in 0..2 {
            let habit = put(&mut g, 1, HABIT);
            attach(&mut g, habit, dino);
        }
        let life = g.players[0].life;
        assert_eq!(mark(&mut g, linker, dino, 2), 0);
        assert_eq!(g.obj(dino).counters, 4, "the doubled amount, from one of the two");
        assert_eq!(g.players[0].life, life, "no damage was dealt");
        let other = put(&mut g, 1, DINO);
        assert_eq!(mark(&mut g, linker, other, 1), 2, "not equipped");
    }

    #[test]
    fn unpreventable_damage_is_dealt_in_full_and_counters_still_come() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        put(&mut g, 0, UNPREVENTABLE);
        put(&mut g, 1, WANDERER);
        put(&mut g, 1, ALTISAUR);
        let dino = put(&mut g, 1, DINO);
        assert_eq!(hit(&mut g, bear, 1, 3), 3);
        assert_eq!(mark(&mut g, bear, dino, 3), 3);
        let habit = put(&mut g, 1, HABIT);
        attach(&mut g, habit, dino);
        assert_eq!(mark(&mut g, bear, dino, 2), 2);
        assert_eq!(g.obj(dino).counters, 2, "CR 615.12");
        let fog = put(&mut g, 1, FOG);
        assert_eq!(combat(&mut g, |g| mark(g, bear, fog, 2)), 2);
    }

    #[test]
    fn planeswalkers_lose_the_changed_loyalty() {
        let mut g = board();
        let red = put(&mut g, 0, RED);
        put(&mut g, 0, DOUBLER);
        put(&mut g, 0, OPP_PLUS);
        let walker = put(&mut g, 1, WALKER);
        g.obj_mut(walker).loyalty = 9;
        g.deal_damage(red, Target::Object(walker), 2);
        assert_eq!(g.obj(walker).loyalty, 4, "2 * 2 + 1");
    }

    #[test]
    fn a_source_that_left_counts_as_it_last_was() {
        let mut g = board();
        put(&mut g, 0, COUNTER_DOUBLER);
        put(&mut g, 1, OPP_PLUS);
        // Player 1 has taken control of player 0's red creature.
        let stolen = put(&mut g, 0, RED);
        g.obj_mut(stolen).controller = 1;
        assert_eq!(
            hit(&mut g, stolen, 0, 2),
            3,
            "a stolen source is its controller's"
        );
        g.move_to(stolen, Zone::Graveyard);
        assert_eq!(g.obj(stolen).controller, 0);
        assert_eq!(hit(&mut g, stolen, 0, 2), 3, "still player 1's after it left");
        assert_eq!(hit(&mut g, stolen, 1, 2), 2, "player 1 isn't their own opponent");
        // A counter it had as it left.
        let grown = put(&mut g, 0, BEAR);
        assert_eq!(hit(&mut g, grown, 1, 2), 2);
        g.obj_mut(grown).counters = 1;
        assert_eq!(hit(&mut g, grown, 1, 2), 4);
        g.move_to(grown, Zone::Graveyard);
        assert_eq!(hit(&mut g, grown, 1, 2), 4);
        // Back as a new object: what it was no longer matters.
        g.move_to(grown, Zone::Battlefield);
        assert_eq!(hit(&mut g, grown, 1, 2), 2);
    }

    #[test]
    fn odd_mana_values() {
        let mut g = board();
        put(&mut g, 0, OBOSH);
        let (odd, bear) = (put(&mut g, 0, ODD), put(&mut g, 0, BEAR));
        let (land, token) = (put(&mut g, 0, PLAINS), put(&mut g, 0, TOKEN));
        assert_eq!(hit(&mut g, odd, 1, 1), 2, "3 is odd");
        assert_eq!(hit(&mut g, bear, 1, 1), 1, "2 isn't");
        assert_eq!(hit(&mut g, land, 1, 1), 1, "0 isn't");
        assert_eq!(hit(&mut g, token, 1, 1), 1, "0 isn't");
        let theirs = put(&mut g, 1, ODD);
        assert_eq!(hit(&mut g, theirs, 0, 1), 1);
        g.move_to(odd, Zone::Graveyard);
        assert_eq!(hit(&mut g, odd, 1, 1), 2, "as it last was");
        // {X}{W}{W}: X counts on the stack only (CR 202.3e).
        let x = put(&mut g, 0, X_COST);
        g.obj_mut(x).x = 3;
        assert_eq!(hit(&mut g, x, 1, 1), 1, "X is 0 on the battlefield");
        for (n, dealt) in [(3, 2), (2, 1)] {
            let spell = g.add_card(0, X_COST, Zone::Stack);
            g.items.push(StackItem {
                x: n,
                ..Game::casting(spell, 0)
            });
            assert_eq!(hit(&mut g, spell, 1, 1), dealt, "X = {n}");
            g.items.clear();
        }
    }

    #[test]
    fn trample_and_deathtouch_assign_before_the_change() {
        // 4 power, deathtouch and trample, blocked by a 0/6: 1 to the blocker and 3 to the player
        // are assigned, then each is doubled (CR 702.19b, 702.2c).
        let mut g = board();
        let sting = put(&mut g, 0, STING);
        put(&mut g, 0, DOUBLER);
        let wall = put(&mut g, 1, WALL);
        g.start_turn(3, 0);
        let mut dealt = Vec::new();
        for a in [
            Action::Attack(sting),
            Action::FinishAttacks,
            Action::Block {
                blocker: wall,
                attacker: sting,
            },
            Action::FinishBlocks,
        ] {
            dealt.extend(g.apply(a).expect("legal"));
        }
        let amount = |t: Target| {
            dealt.iter().find_map(|e| match e {
                Event::Damage { target, amount, .. } if *target == t => Some(*amount),
                _ => None,
            })
        };
        assert_eq!(amount(Target::Object(wall)), Some(2));
        assert_eq!(amount(Target::Player(1)), Some(6));
        assert_eq!(g.players[1].life, 14);
    }

    #[test]
    fn the_attacked_creatures_controller_may_assign_as_though_unblocked() {
        // The Aura is player 1's; the choice is the attacker's controller's.
        for yes in [true, false] {
            let mut g = board();
            let bear = put(&mut g, 0, BEAR);
            let plain = put(&mut g, 0, BEAR);
            let might = put(&mut g, 1, MIGHT);
            attach(&mut g, might, bear);
            let (w1, w2) = (put(&mut g, 1, WALL), put(&mut g, 1, WALL));
            g.start_turn(3, 0);
            for a in [
                Action::Attack(bear),
                Action::Attack(plain),
                Action::FinishAttacks,
                Action::Block {
                    blocker: w1,
                    attacker: bear,
                },
                Action::Block {
                    blocker: w2,
                    attacker: plain,
                },
                Action::FinishBlocks,
            ] {
                g.apply(a).expect("legal");
            }
            assert_eq!(g.pending, Pending::Decide(0));
            assert!(
                matches!(&g.decision, Some(Decision::AssignAsThoughUnblocked { card, rest, .. })
                    if *card == bear && rest.is_empty()),
                "only the enchanted creature"
            );
            assert_eq!(g.legal_actions(), [Action::Yes, Action::No]);
            let life = g.players[1].life;
            g.apply(if yes { Action::Yes } else { Action::No })
                .expect("legal");
            assert_eq!(g.players[1].life, if yes { life - 2 } else { life });
        }
    }

    #[test]
    fn combat_damage_is_simultaneous_for_plus_one_counters() {
        let mut g = board();
        put(&mut g, 0, COUNTER_DOUBLER);
        let (bear, dino) = (put(&mut g, 1, BEAR), put(&mut g, 0, DINO));
        let habit = put(&mut g, 0, HABIT);
        attach(&mut g, habit, dino);
        combat(&mut g, |g| {
            mark(g, bear, dino, 2);
            assert_eq!(g.obj(dino).counters, 2);
            assert_eq!(hit(g, dino, 1, 3), 3, "its counters came with this same damage");
        });
        assert_eq!(
            combat(&mut g, |g| hit(g, dino, 1, 3)),
            6,
            "the next damage is doubled"
        );
    }

    #[test]
    fn the_attached_creatures_combat_damage_both_ways() {
        let mut g = board();
        let (dino, bear) = (put(&mut g, 0, DINO), put(&mut g, 1, BEAR));
        let flail = put(&mut g, 0, FLAIL);
        assert_eq!(combat(&mut g, |g| hit(g, dino, 1, 3)), 3, "attached to nothing");
        attach(&mut g, flail, dino);
        assert_eq!(combat(&mut g, |g| hit(g, dino, 1, 3)), 6);
        assert_eq!(combat(&mut g, |g| mark(g, bear, dino, 2)), 4);
        assert_eq!(hit(&mut g, dino, 1, 3), 3, "noncombat");
        assert_eq!(mark(&mut g, bear, dino, 2), 2, "noncombat");
        assert_eq!(combat(&mut g, |g| hit(g, bear, 0, 2)), 2, "another creature");
    }

    #[test]
    fn combat_damage_to_and_by_this_is_prevented() {
        let mut g = board();
        let (fog, bear) = (put(&mut g, 0, FOG), put(&mut g, 1, BEAR));
        assert_eq!(combat(&mut g, |g| mark(g, bear, fog, 2)), 0);
        assert_eq!(combat(&mut g, |g| mark(g, fog, bear, 1)), 0);
        assert_eq!(mark(&mut g, bear, fog, 2), 2, "noncombat");
        assert_eq!(mark(&mut g, fog, bear, 1), 1, "noncombat");
    }

    #[test]
    fn all_damage_as_wither() {
        let mut g = board();
        let (bear, dino) = (put(&mut g, 0, BEAR), put(&mut g, 1, DINO));
        assert_eq!(mark(&mut g, bear, dino, 2), 2);
        put(&mut g, 1, TORMENT);
        assert_eq!(mark(&mut g, bear, dino, 2), 0);
        assert_eq!(g.obj(dino).counters, -2);
        assert_eq!(hit(&mut g, bear, 1, 2), 2, "players lose life as before");
    }

    #[test]
    fn toughness_and_defenders() {
        for with in [false, true] {
            let mut g = board();
            let (wall, theirs) = (put(&mut g, 0, WALL), put(&mut g, 1, WALL));
            put(&mut g, 0, BEAR); // something that can attack either way
            if with {
                put(&mut g, 0, FELOTHAR);
            }
            g.start_turn(3, 0);
            assert_eq!(g.legal_actions().contains(&Action::Attack(wall)), with);
            assert_eq!(g.combat_damage_amount(wall), if with { 6 } else { 0 });
            assert_eq!(g.combat_damage_amount(theirs), 0, "only yours");
            assert!(g.keywords(wall).has(Keywords::DEFENDER), "it still has defender");
        }
    }

    #[test]
    fn a_doubled_player_until_the_controllers_next_turn_at_four_seats() {
        let mut g = four();
        let source = put(&mut g, 0, DOUBLER); // turns the gate on
        let bear = put(&mut g, 1, BEAR);
        let item = StackItem {
            kind: StackKind::Trigger(0),
            about: Some(2),
            ..Game::casting(source, 0)
        };
        g.w4c_dmgmod_effect(&item, &[], W4cDmgmodEffect::DoubleToDamagedPlayer);
        assert_eq!(hit(&mut g, bear, 2, 2), 4, "any source");
        assert_eq!(hit(&mut g, bear, 3, 2), 2, "only that player");
        let theirs = put(&mut g, 2, DINO);
        assert_eq!(mark(&mut g, bear, theirs, 1), 2, "and their permanents");
        g.w4c_dmgmod_effect(&item, &[], W4cDmgmodEffect::DoubleToDamagedPlayer);
        assert_eq!(hit(&mut g, bear, 2, 1), 4, "twice");
        for q in 1..4 {
            g.w4c_dmgmod_turn_began(q);
        }
        assert_eq!(hit(&mut g, bear, 2, 1), 4, "the others' turns don't end it");
        g.w4c_dmgmod_turn_began(0);
        assert_eq!(hit(&mut g, bear, 2, 1), 1);
    }

    #[test]
    fn effects_that_last_while_the_source_remains() {
        let mut g = board();
        let saga = put(&mut g, 0, DOUBLER);
        let (bear, dino) = (put(&mut g, 1, BEAR), put(&mut g, 0, DINO));
        let item = |g: &Game, x: ObjId| StackItem {
            kind: StackKind::Trigger(0),
            targets: vec![Chosen::Object(x, g.obj(x).zcc)],
            source_zcc: Some(g.obj(saga).zcc),
            ..Game::casting(saga, 0)
        };
        let (on_bear, on_dino) = (item(&g, bear), item(&g, dino));
        g.w4c_dmgmod_effect(&on_bear, &[true], W4cDmgmodEffect::PreventFromWhileSource(0));
        g.w4c_dmgmod_effect(&on_dino, &[true], W4cDmgmodEffect::HexproofWhileSource(0));
        assert_eq!(hit(&mut g, bear, 0, 2), 0);
        assert_eq!(combat(&mut g, |g| hit(g, bear, 0, 2)), 0);
        assert!(g.keywords(dino).has(Keywords::HEXPROOF));
        g.move_to(saga, Zone::Graveyard);
        assert_eq!(hit(&mut g, bear, 0, 2), 2);
        assert!(!g.keywords(dino).has(Keywords::HEXPROOF));
        // Resolving after its source left: it never starts, even if the card is back.
        g.move_to(saga, Zone::Battlefield);
        g.w4c_dmgmod_effect(&on_bear, &[true], W4cDmgmodEffect::PreventFromWhileSource(0));
        assert_eq!(hit(&mut g, bear, 0, 2), 2);
    }

    #[test]
    fn damage_cant_be_prevented_for_the_rest_of_the_turn() {
        let mut g = board();
        let (bear, theirs) = (put(&mut g, 0, BEAR), put(&mut g, 1, BEAR));
        put(&mut g, 1, WANDERER); // ours: noncombat damage
        let fog = put(&mut g, 1, FOG); // ours: combat damage
        put(&mut g, 0, GISELA); // existing: half of the damage to player 0, theirs doubled
        g.start_turn(3, 0);
        assert_eq!(g.pending, Pending::DeclareAttackers(0));
        let turn = g.turn;
        g.damage_to_player_prevented_turn[0] = Some(turn); // existing: as Riot Control
        assert_eq!(hit(&mut g, bear, 1, 1), 0);
        assert_eq!(combat(&mut g, |g| mark(g, bear, fog, 1)), 0);
        assert_eq!(hit(&mut g, theirs, 0, 2), 0);
        let item = Game::casting(bear, 0);
        g.w4c_dmgmod_effect(&item, &[], W4cDmgmodEffect::DamageCantBePreventedThisTurn);
        assert_eq!(
            hit(&mut g, bear, 1, 1),
            2,
            "doubled by the existing doubler, not prevented"
        );
        assert_eq!(combat(&mut g, |g| mark(g, bear, fog, 1)), 2, "combat damage");
        assert_eq!(hit(&mut g, theirs, 0, 2), 2, "any source, any prevention");
        // Played through its cleanup step.
        g.apply(Action::FinishAttacks).expect("legal");
        while g.turn == turn {
            let a = g.legal_actions()[0];
            g.apply(a).expect("legal");
        }
        assert_eq!(g.w4c_dmgmod.unpreventable_turn, None);
        assert_eq!(hit(&mut g, bear, 1, 1), 0, "over");
    }

    /// `f` while trigger 0 of `source` resolves, put on the stack as the object it was with `zcc`.
    fn resolving<R>(g: &mut Game, source: ObjId, p: PlayerId, zcc: u32, f: impl FnOnce(&mut Game) -> R) -> R {
        g.resolving = Some(Resolving {
            item: StackItem {
                kind: StackKind::Trigger(0),
                source_zcc: Some(zcc),
                ..Game::casting(source, p)
            },
            legal: Vec::new(),
            remaining: Default::default(),
            acts: true,
        });
        let r = f(g);
        g.resolving = None;
        r
    }

    #[test]
    fn an_ability_deals_damage_as_the_object_it_came_from() {
        let mut g = board();
        put(&mut g, 0, COUNTER_DOUBLER);
        put(&mut g, 1, OPP_PLUS);
        // Player 1 controls player 0's red creature with a counter; it leaves and comes back.
        let red = put(&mut g, 0, RED);
        g.obj_mut(red).controller = 1;
        let old = g.obj(red).zcc;
        let blink = |g: &mut Game| {
            g.items.push(StackItem {
                kind: StackKind::Trigger(0),
                source_zcc: Some(old),
                ..Game::casting(red, 1)
            });
            for to in [Zone::Exile, Zone::Battlefield, Zone::Exile, Zone::Battlefield] {
                g.move_to(red, to);
            }
            g.items.clear();
        };
        blink(&mut g);
        assert_eq!(g.obj(red).controller, 0);
        assert_eq!(
            resolving(&mut g, red, 1, old, |g| hit(g, red, 0, 2)),
            3,
            "player 1's source, though the card came back twice under player 0"
        );
        let now = g.obj(red).zcc;
        assert_eq!(
            resolving(&mut g, red, 0, now, |g| hit(g, red, 0, 2)),
            2,
            "the new object"
        );
        // A counter it had, and one only the new object has.
        for had in [true, false] {
            let bear = put(&mut g, 0, BEAR);
            g.obj_mut(bear).counters = i32::from(had);
            let old = g.obj(bear).zcc;
            g.move_to(bear, Zone::Exile);
            g.move_to(bear, Zone::Battlefield);
            g.obj_mut(bear).counters = i32::from(!had);
            // The last departure is remembered without anything waiting.
            let dealt = resolving(&mut g, bear, 0, old, |g| hit(g, bear, 1, 2));
            assert_eq!(dealt, if had { 4 } else { 2 });
            let now = g.obj(bear).zcc;
            let dealt = resolving(&mut g, bear, 0, now, |g| hit(g, bear, 1, 2));
            assert_eq!(dealt, if had { 2 } else { 4 });
        }
    }

    #[test]
    fn a_dead_tokens_trigger_deals_damage_as_the_token() {
        let mut g = board();
        put(&mut g, 0, COUNTER_DOUBLER);
        let token = put(&mut g, 0, TOKEN);
        g.obj_mut(token).counters = 1;
        g.move_to(token, Zone::Graveyard);
        g.move_to(token, Zone::Gone); // before its trigger is put on the stack
        let zcc = g.obj(token).zcc;
        assert_eq!(resolving(&mut g, token, 0, zcc, |g| hit(g, token, 1, 2)), 4);
    }

    #[test]
    fn another_source_isnt_the_object_it_became() {
        let mut g = board();
        let plus = put(&mut g, 0, PLUS);
        let old = g.obj(plus).zcc;
        assert_eq!(
            resolving(&mut g, plus, 0, old, |g| hit(g, plus, 1, 2)),
            2,
            "itself"
        );
        g.move_to(plus, Zone::Exile);
        g.move_to(plus, Zone::Battlefield);
        assert_eq!(
            resolving(&mut g, plus, 0, old, |g| hit(g, plus, 1, 2)),
            3,
            "the one that left is another source than the one there now"
        );
    }

    #[test]
    fn a_silenced_creature_that_came_back_is_silent_only_as_what_it_was() {
        let mut g = board();
        let saga = put(&mut g, 0, DOUBLER);
        let bear = put(&mut g, 1, BEAR);
        let old = g.obj(bear).zcc;
        let item = StackItem {
            kind: StackKind::Trigger(0),
            targets: vec![Chosen::Object(bear, old)],
            ..Game::casting(saga, 0)
        };
        g.w4c_dmgmod_effect(&item, &[true], W4cDmgmodEffect::PreventFromWhileSource(0));
        g.move_to(bear, Zone::Exile);
        g.move_to(bear, Zone::Battlefield);
        assert_eq!(resolving(&mut g, bear, 1, old, |g| hit(g, bear, 0, 2)), 0);
        assert_eq!(hit(&mut g, bear, 0, 2), 2, "the new object");
    }

    #[test]
    fn what_lasts_while_the_source_remains_ends_as_it_phases_out() {
        let mut g = board();
        let saga = put(&mut g, 0, DOUBLER);
        let (bear, dino) = (put(&mut g, 1, BEAR), put(&mut g, 0, DINO));
        let item = |g: &Game, x: ObjId| StackItem {
            kind: StackKind::Trigger(0),
            targets: vec![Chosen::Object(x, g.obj(x).zcc)],
            source_zcc: Some(g.obj(saga).zcc),
            ..Game::casting(saga, 0)
        };
        let (on_bear, on_dino) = (item(&g, bear), item(&g, dino));
        let start = |g: &mut Game| {
            g.w4c_dmgmod_effect(&on_bear, &[true], W4cDmgmodEffect::PreventFromWhileSource(0));
            g.w4c_dmgmod_effect(&on_dino, &[true], W4cDmgmodEffect::HexproofWhileSource(0));
        };
        start(&mut g);
        assert_eq!(hit(&mut g, bear, 0, 2), 0);
        assert!(g.keywords(dino).has(Keywords::HEXPROOF));
        g.phase_out(saga, 0);
        let over = |g: &mut Game| {
            assert_eq!(hit(g, bear, 0, 2), 2);
            assert!(!g.keywords(dino).has(Keywords::HEXPROOF));
        };
        over(&mut g);
        start(&mut g);
        over(&mut g); // resolving while it's phased out: it never starts (CR 611.2b)
        g.phased_out.clear();
        g.battlefield.push(saga);
        over(&mut g); // phased in: they don't come back
        start(&mut g);
        assert_eq!(hit(&mut g, bear, 0, 2), 0, "a new one works");
    }

    #[test]
    fn the_most_counters_whatever_else_would_change_or_prevent_the_damage() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        put(&mut g, 0, DOUBLER);
        put(&mut g, 0, PLUS);
        let dino = put(&mut g, 1, DINO);
        let habit = put(&mut g, 1, HABIT);
        attach(&mut g, habit, dino);
        assert_eq!(mark(&mut g, bear, dino, 3), 0);
        assert_eq!(g.obj(dino).counters, 8, "(3 + 1) * 2, not 3 * 2 + 1");
        put(&mut g, 1, ALTISAUR); // "prevent all but 1" of it
        assert_eq!(mark(&mut g, bear, dino, 3), 0);
        assert_eq!(g.obj(dino).counters, 16);
        g.combat_damage_prevented_turn = Some(g.turn); // an existing one: as Spore Frog's
        assert_eq!(combat(&mut g, |g| mark(g, bear, dino, 3)), 0);
        assert_eq!(
            g.obj(dino).counters,
            22,
            "3 * 2: combat damage gets no plus 1 here"
        );
        assert_eq!(
            combat(&mut g, |g| hit(g, bear, 1, 3)),
            0,
            "still prevented elsewhere"
        );
    }

    #[test]
    fn damage_dealt_this_turn_counts_as_wither_and_not_for_another_object() {
        let mut g = board();
        let (bear, dino) = (put(&mut g, 0, BEAR), put(&mut g, 1, DINO)); // 3/6
        g.turn = 3;
        assert!(!g.w4c_dealt_damage_this_turn(dino));
        put(&mut g, 1, TORMENT);
        let before = g.w4c_before_damage(dino, false);
        assert_eq!(mark(&mut g, bear, dino, 2), 0);
        assert!(g.w4c_dealt_damage_this_turn(dino));
        assert_eq!(g.w4c_excess_damage(dino, before), 0);
        g.deal_damage(bear, Target::Object(dino), 6);
        assert_eq!(g.w4c_damage_taken(dino), 8);
        assert_eq!(g.w4c_excess_damage(dino, before), 2, "8 damage, 6 of it lethal");
        let before = g.w4c_before_damage(dino, true);
        assert_eq!(before.lethal, 0, "toughness -2");
        g.move_to(dino, Zone::Exile);
        g.move_to(dino, Zone::Battlefield);
        assert!(!g.w4c_dealt_damage_this_turn(dino), "a new object");
        let before = g.w4c_before_damage(dino, true);
        g.deal_damage(bear, Target::Object(dino), 3);
        assert_eq!(g.w4c_damage_taken(dino), 3);
        assert_eq!(
            g.w4c_excess_damage(dino, before),
            2,
            "1 is lethal from deathtouch"
        );
        g.turn = 4;
        assert!(!g.w4c_dealt_damage_this_turn(dino), "another turn");
    }

    #[test]
    fn many_doublers_dont_overflow() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        for _ in 0..40 {
            put(&mut g, 0, DOUBLER);
        }
        assert_eq!(hit(&mut g, bear, 1, 3), CAP);
    }
}
