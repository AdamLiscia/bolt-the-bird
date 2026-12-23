//! Core lane lastknown (cards push 4): a source of damage that has left the battlefield deals it as
//! it last existed there (CR 608.2h, 113.7a): under its last controller, and with the lifelink,
//! deathtouch, infect, wither, colors and types it had then (CR 702.15c, 702.2e, 702.90d, 702.80b),
//! whether printed, copied, given by something else or lost.
//!
//! The memory is lane dmgmod's ([`LastSource`], `Game::w4c_dmgmod.last`), kept in every game now and
//! with [`LastDeals`] added. It's written once, as a permanent leaves (`Game::w4lk_leaving`).
//! `Game::deal_damage` looks its source up (`Game::w4lk_last`) and, only if it's one that left, holds
//! what it was in [`W4cLastknownState::dealing`] until that damage is dealt. Whatever asks about the
//! source of damage asks the `w4lk_*` functions below, which read the card itself otherwise.
//!
//! A source that never was on the battlefield (a spell, an ability that works in a graveyard or a
//! hand) is never looked up: it's read as it is.

use super::w4c_dmgmod::LastSource;
use super::*;

/// The part of [`LastSource`] this lane adds: what dealing damage asks of its source besides its
/// controller and colors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LastDeals {
    pub types: Types,
    pub keywords: Keywords,
    pub infect: bool,
    pub wither: bool,
    /// "Damage dealt by this can't be prevented" (Malignus).
    pub unpreventable: bool,
    /// The turn it came under its controller's control or entered (`Object::since_turn`).
    pub since_turn: u32,
    /// It was cast (`Object::was_cast`).
    pub cast: bool,
    /// Which of [`W4cLastknownState::subtypes`] it had, as bits, and how many of them were known then.
    pub subtypes: u32,
    pub asked: usize,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cLastknownState {
    /// The source of the damage being dealt now, as it last was, if it has left the battlefield.
    /// Always `None` between two damage events.
    pub dealing: Option<LastSource>,
    /// The subtypes a card in this game may ask about a source of damage ("protection from
    /// Humans"): usually none.
    pub subtypes: Vec<&'static str>,
    /// How many remembered objects it takes to look for ones to drop again: twice as many as were
    /// left the last time, and at least `2 * KEEP`.
    pub prune_at: usize,
    /// Which object the `extra` of an entry was as the entry went on the stack, in that order: (the
    /// entry's source, its zone-change count, `extra`, its zone-change count). Emptied once the stack
    /// is empty.
    pub extras: Vec<(ObjId, Option<u32>, ObjId, u32)>,
}

/// The last so many permanents that left are always remembered; older ones only while something that
/// waits names them.
const KEEP: usize = 64;

/// Whose ability a stack entry is, for its source's last known information. A new trigger that works
/// in a graveyard or in the command zone must be listed in [`own_trigger`]: any other is taken for a
/// permanent's.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Own {
    /// Not a permanent's: a spell, or an ability that works in another zone.
    No,
    /// A permanent's.
    Yes,
    /// Works both on the battlefield and in the command zone (eminence).
    Eminence,
    /// A permanent's trigger about itself leaving.
    Leaves,
}

fn own_trigger(when: Option<When>) -> Own {
    match when {
        Some(
            When::BeginCombatYourTurnFromGraveyard
            | When::CreatureYouControlDiesFromGraveyard
            | When::PutIntoGraveyardFromAnywhere
            | When::YouProliferateFromGraveyard
            | When::LpAYourUpkeepInGraveyard
            | When::GrPcGraveyardAnotherCreatureToYourGraveyard
            | When::GrPcGraveyardLandYouControlEnters
            | When::YouCycleThis
            | When::YourUpkeepInCommandZone,
        ) => Own::No,
        Some(When::Dies | When::LeavesBattlefield | When::ThisPutIntoGraveyardFromBattlefield) => Own::Leaves,
        Some(When::LpVEminenceYouCastAnotherSubtype(_)) => Own::Eminence,
        _ => Own::Yes,
    }
}

/// The objects `item` names, each with its zone-change count if the entry has it: its source, its
/// `extra` (whose damage it may be: Spiteful Sliver) and its targets.
fn named(item: &StackItem) -> impl Iterator<Item = (ObjId, Option<u32>)> + '_ {
    let targets = item.targets.iter().filter_map(|t| match *t {
        Chosen::Object(x, z) => Some((x, Some(z))),
        _ => None,
    });
    std::iter::once((item.source, item.source_zcc))
        .chain(item.extra.map(|x| (x, None)))
        .chain(targets)
}

/// Whether two entries have the same source, as the same object, and the same `extra`.
fn same_extra(a: &StackItem, b: &StackItem) -> bool {
    (a.source, a.source_zcc, a.extra) == (b.source, b.source_zcc, b.extra)
}

/// Whether that may be the object `e` remembers: on the battlefield, as it left, or one move later.
fn names(n: (ObjId, Option<u32>), e: &LastSource) -> bool {
    n.0 == e.id && n.1.is_none_or(|z| z.abs_diff(e.zcc) <= 1)
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): the subtypes either face may ask
    /// about a source of damage.
    pub(super) fn w4lk_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let mut asked: Vec<&'static str> = Vec::new();
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            asked.extend(f.protection_from_planeswalkers_and);
            asked.extend(f.protection_from_subtype);
            asked.extend(f.lp_dk.grants_protection_from_subtype);
            asked.extend(f.triggers.iter().filter_map(|t| match t.when {
                When::SubtypeDealsDamageToYou(s) | When::YourSubtypeDealDamageToPlayer(s) => Some(s),
                _ => None,
            }));
        }
        for s in asked {
            let known = &mut self.w4c_lastknown.subtypes;
            if known.len() < 32 && !known.contains(&s) {
                known.push(s);
            }
        }
    }

    // ---- remembering ----

    fn w4lk_deals(&self, id: ObjId) -> LastDeals {
        let (d, lost) = (self.def_of(id), self.lost_abilities(id));
        let mut subtypes = 0;
        for (i, s) in self.w4c_lastknown.subtypes.iter().enumerate() {
            subtypes |= u32::from(self.has_subtype(id, s)) << i;
        }
        LastDeals {
            types: self.types_of(id),
            keywords: self.keywords(id),
            infect: self.has_infect(id),
            // Not `lpr_wither`: "as though its source had wither" is asked as the damage is dealt.
            wither: d.lp_r.wither && !lost,
            unpreventable: d.damage_cant_be_prevented && !lost,
            since_turn: self.obj(id).since_turn,
            cast: self.obj(id).was_cast,
            subtypes,
            asked: self.w4c_lastknown.subtypes.len(),
        }
    }

    /// What `id` is now, as the object it will be once it has left (`zcc`).
    fn w4lk_as_left(&self, id: ObjId, zcc: u32) -> LastSource {
        LastSource {
            zcc,
            deals: self.w4lk_deals(id),
            ..self.w4c_dmgmod_now(id)
        }
    }

    /// `id` is about to leave the battlefield: remembers what it is.
    pub(super) fn w4lk_leaving(&mut self, id: ObjId) {
        let entry = self.w4lk_as_left(id, self.obj(id).zcc + 1);
        let mut last = std::mem::take(&mut self.w4c_dmgmod.last);
        // An earlier life of the same card only while an ability of it waits.
        last.retain(|e| e.id != id || self.w4lk_waiting().any(|n| names(n, e)));
        if last.len() >= self.w4c_lastknown.prune_at.max(2 * KEEP) {
            self.w4lk_prune(&mut last);
            self.w4c_lastknown.prune_at = 2 * last.len();
        }
        last.push(entry);
        self.w4c_dmgmod.last = last;
    }

    /// What the entries that wait or resolve name, and Dragonhawk's delayed triggers.
    fn w4lk_waiting(&self) -> impl Iterator<Item = (ObjId, Option<u32>)> + '_ {
        self.items
            .iter()
            .chain(&self.triggered)
            .chain(self.resolving.as_ref().map(|r| &r.item))
            .chain(self.choosing.as_ref().map(|c| &c.item))
            .flat_map(named)
            .chain(self.delayed_end_step_exiled.iter().map(|e| (e.0, Some(e.5))))
    }

    /// Drops all but the last [`KEEP`] and those that something waiting names. Each time the list has
    /// doubled, so the work is spread over as many departures.
    fn w4lk_prune(&self, last: &mut Vec<LastSource>) {
        let mut waiting: Vec<(ObjId, Option<u32>)> = self.w4lk_waiting().collect();
        waiting.sort_unstable();
        waiting.dedup();
        let mut older = last.len().saturating_sub(KEEP);
        last.retain(|e| {
            let recent = older == 0;
            older = older.saturating_sub(1);
            let from = waiting.partition_point(|n| n.0 < e.id);
            (recent && self.w4lk_just_left(e))
                || waiting[from..]
                    .iter()
                    .take_while(|n| n.0 == e.id)
                    .any(|&n| names(n, e))
        });
    }

    /// What each permanent of `set` is while all of them are still there, for permanents that leave
    /// at the same time. Nothing for a single one: `w4lk_leaving` sees the same.
    pub(super) fn w4lk_together(&self, set: &[ObjId]) -> Vec<LastSource> {
        if set.len() < 2 {
            return Vec::new();
        }
        set.iter()
            .map(|&x| self.w4lk_as_left(x, self.obj(x).zcc + 1))
            .collect()
    }

    /// They have left: each is remembered as it was while all of them were there, also one that was
    /// dropped again as the others left.
    pub(super) fn w4lk_left_together(&mut self, mut set: Vec<LastSource>) {
        // Not one that stayed after all.
        set.retain(|e| self.obj(e.id).zcc >= e.zcc);
        set.sort_unstable_by_key(|e| (e.id, e.zcc));
        let last = &mut self.w4c_dmgmod.last;
        last.retain(|k| {
            set.binary_search_by_key(&(k.id, k.zcc), |e| (e.id, e.zcc))
                .is_err()
        });
        last.append(&mut set);
    }

    /// Whether `e` is still that object, only gone from the battlefield. A token that ceased to
    /// exist, or a commander put into the command zone from where it went, has moved once more.
    fn w4lk_just_left(&self, e: &LastSource) -> bool {
        let o = self.obj(e.id);
        match o.zone {
            Zone::Battlefield => false,
            Zone::Gone | Zone::Command => o.zcc == e.zcc || o.zcc == e.zcc + 1,
            _ => o.zcc == e.zcc,
        }
    }

    /// `item` goes on the stack: remembers which object its `extra` is, if that's a permanent or was one
    /// (Spiteful Sliver's "it deals that much damage").
    pub(super) fn w4lk_note_extra(&mut self, item: &StackItem) {
        if self.items.is_empty() && self.resolving.is_none() {
            self.w4c_lastknown.extras.clear();
        }
        if w4c_lastpower::extra_zcc(item).is_some() {
            return; // the entry has it itself (game/w4c_lastpower.rs)
        }
        let Some(x) = item.extra else { return };
        let o = self.obj(x);
        if o.zone != Zone::Battlefield && !self.w4c_dmgmod.last.iter().any(|e| e.id == x) {
            return;
        }
        let zcc = o.zcc;
        // Entries like it that have resolved are forgotten.
        let resolving = self
            .resolving
            .iter()
            .filter(|r| same_extra(&r.item, item))
            .count();
        let mut left = self.w4lk_same_extra(item) + resolving;
        self.w4c_lastknown.extras.retain(|e| {
            let like = (e.0, e.1, e.2) == (item.source, item.source_zcc, x);
            let keep = !like || left > 0;
            left -= usize::from(like && keep);
            keep
        });
        self.w4c_lastknown
            .extras
            .push((item.source, item.source_zcc, x, zcc));
    }

    /// How many entries on the stack have the source and the `extra` of `item`.
    fn w4lk_same_extra(&self, item: &StackItem) -> usize {
        self.items.iter().filter(|i| same_extra(i, item)).count()
    }

    /// The zone-change count of the resolving `item`'s `extra` as it went on the stack: of the entries
    /// like it, the one above those still on the stack.
    fn w4lk_extra_zcc(&self, item: &StackItem) -> Option<u32> {
        let x = item.extra?;
        self.w4c_lastknown
            .extras
            .iter()
            .filter(|e| (e.0, e.1, e.2) == (item.source, item.source_zcc, x))
            .nth(self.w4lk_same_extra(item))
            .map(|e| e.3)
    }

    // ---- looking up ----

    fn w4lk_own(&self, item: &StackItem) -> Own {
        match item.kind {
            StackKind::Activated(n) => {
                let was = self
                    .activated_snapshots
                    .iter()
                    .rev()
                    .find(|e| e.0 == item.source && e.1 == n)
                    .map(|e| &e.2);
                let a = was.unwrap_or_else(|| self.activated_of(item.source, n));
                if a.from_graveyard || a.from_command_zone {
                    Own::No
                } else {
                    Own::Yes
                }
            }
            StackKind::Trigger(n) => {
                // A copy's: the copied card's, as `ability_of` finds it. It went on the stack from
                // the battlefield, or it's one of another lane's own.
                let copied = self
                    .trigger_snapshots
                    .iter()
                    .any(|e| e.0 == item.source && Some(e.1) == item.source_zcc && e.2 == n);
                if copied {
                    return Own::Yes;
                }
                let def = self.def_of(item.source);
                if def.lp_pa.eminence_wizard_enters_trigger == Some(n) {
                    return Own::Eminence; // Inalla
                }
                // In `ability_of`'s order: a card that left shows its front face again.
                let printed = &self.defs[self.obj(item.source).def];
                let t = def
                    .triggers
                    .get(n)
                    .or_else(|| printed.triggers.get(n))
                    .or_else(|| printed.back.as_ref().and_then(|b| b.triggers.get(n)));
                own_trigger(t.map(|t| t.when))
            }
            StackKind::Loyalty(_) => Own::Yes,
            _ => Own::No,
        }
    }

    /// `source` as it last existed on the battlefield, if the object that would deal damage now is
    /// one that has left it. For the source of the ability that's resolving, and for a target of it,
    /// that's the object it was as the ability went on the stack or chose it, whatever its card has
    /// become since (CR 400.7); for anything else, the last one, if it hasn't become a new object.
    pub(super) fn w4lk_last(&self, source: ObjId) -> Option<LastSource> {
        let last = &self.w4c_dmgmod.last;
        if !last.iter().any(|e| e.id == source) {
            return None;
        }
        let o = self.obj(source);
        let there = o.zone == Zone::Battlefield;
        let of = |zcc: u32| last.iter().rev().find(|e| e.id == source && e.zcc == zcc);
        let latest = || last.iter().filter(|e| e.id == source).max_by_key(|e| e.zcc);
        let just_left = || latest().filter(|e| self.w4lk_just_left(e));
        let Some(item) = self.resolving.as_ref().map(|r| &r.item) else {
            return just_left().copied();
        };
        if item.source == source {
            let own = self.w4lk_own(item);
            if own == Own::No {
                return None;
            }
            let Some(z) = item.source_zcc else {
                return just_left().copied();
            };
            if own == Own::Leaves {
                let dead = last.iter().filter(|e| e.id == source && e.zcc <= z);
                return dead.max_by_key(|e| e.zcc).copied();
            }
            // On the battlefield as the ability went on the stack, and gone since.
            if let Some(e) = of(z + 1) {
                return Some(*e);
            }
            if (there && o.zcc == z) || own == Own::Eminence {
                return None; // eminence put on the stack from the command zone: the card there
            }
            // Gone already: sacrificed as a cost, or dead before its trigger went on the stack.
            if let Some(e) = of(z) {
                return Some(*e);
            }
            // Moved once more before its trigger went on the stack: a token ceased to exist, or its
            // owner put a commander into the command zone (CR 903.9a, asked before triggers are put
            // on the stack). No trigger that works in the command zone gets here.
            let moved_on = matches!(o.zone, Zone::Gone | Zone::Command);
            return just_left().filter(|_| moved_on && o.zcc == z).copied();
        }
        let slot = item.targets.iter().enumerate().find_map(|(i, t)| match *t {
            Chosen::Object(x, z) if x == source => Some((i, z)),
            _ => None,
        });
        if let Some((i, z)) = slot {
            if let Some(e) = of(z + 1) {
                return Some(*e);
            }
            if there && o.zcc == z {
                return None;
            }
            if let Some(e) = of(z) {
                // A card targeted in a graveyard is that card, not the permanent it was.
                let card = self
                    .ability_of(item)
                    .targets
                    .get(i)
                    .is_some_and(|f| f.graveyard.is_some() && !f.triggering);
                return (!card).then_some(*e);
            }
        }
        if item.extra == Some(source) {
            if let Some(z) = self.w4lk_extra_zcc(item) {
                // On the battlefield as the entry went on the stack and gone since, or gone before.
                if let Some(e) = of(z + 1) {
                    return Some(*e);
                }
                if there && o.zcc == z {
                    return None;
                }
                let moved_on = matches!(o.zone, Zone::Gone | Zone::Command) && o.zcc == z;
                return of(z).or_else(|| just_left().filter(|_| moved_on)).copied();
            }
        }
        just_left().copied()
    }

    /// The emblem whose ability is resolving, if `source` is the card that made it: no color, type or
    /// ability (CR 114.3), and its owner's, whatever became of that card.
    fn w4lk_emblem(&self, source: ObjId) -> Option<LastSource> {
        if self.emblems.is_empty() {
            return None;
        }
        let item = self.resolving.as_ref().map(|r| &r.item)?;
        if item.source != source || !self.w4c_dmgmod_from_emblem(item) {
            return None;
        }
        Some(LastSource {
            id: source,
            zcc: u32::MAX, // no state of the card
            controller: item.controller,
            colors: [false; 5],
            artifact: false,
            creature: false,
            plus_counter: false,
            mana_value: 0,
            deals: LastDeals {
                asked: usize::MAX, // no subtype either
                ..LastDeals::default()
            },
        })
    }

    // ---- dealing ----

    /// `source` deals `amount` damage to `target` (CR 120), as it is or as it last was.
    pub(super) fn deal_damage(&mut self, source: ObjId, target: Target, amount: i32) {
        let last = self.w4lk_emblem(source).or_else(|| self.w4lk_last(source));
        // Damage can be dealt while other damage is (Comeuppance).
        let outer = std::mem::replace(&mut self.w4c_lastknown.dealing, last);
        self.deal_damage_now(source, target, amount);
        self.w4c_lastknown.dealing = outer;
    }

    /// The source of the damage being dealt, as it last was, if it has left.
    pub(super) fn w4lk_from(&self, source: ObjId) -> Option<&LastSource> {
        self.w4c_lastknown.dealing.as_ref().filter(|e| e.id == source)
    }

    /// Whether the source of the damage being dealt is on the battlefield now. If not, its own
    /// "whenever this deals damage" abilities don't trigger: it's gone, and they with it.
    pub(super) fn w4lk_there(&self, source: ObjId) -> bool {
        self.obj(source).zone == Zone::Battlefield && self.w4lk_from(source).is_none()
    }

    pub(super) fn w4lk_zcc(&self, source: ObjId) -> u32 {
        self.w4lk_from(source).map_or(self.obj(source).zcc, |e| e.zcc)
    }

    pub(super) fn w4lk_controller(&self, source: ObjId) -> PlayerId {
        self.w4lk_from(source)
            .map_or(self.obj(source).controller, |e| e.controller)
    }

    pub(super) fn w4lk_colors(&self, source: ObjId) -> [bool; 5] {
        match self.w4lk_from(source) {
            Some(e) => e.colors,
            None => self.colors_of(source),
        }
    }

    pub(super) fn w4lk_types(&self, source: ObjId) -> Types {
        match self.w4lk_from(source) {
            Some(e) => e.deals.types,
            None => self.types_of(source),
        }
    }

    pub(super) fn w4lk_has_subtype(&self, source: ObjId, sub: &str) -> bool {
        let Some(e) = self.w4lk_from(source) else {
            return self.has_subtype(source, sub);
        };
        match self.w4c_lastknown.subtypes.iter().position(|s| *s == sub) {
            Some(i) if i < e.deals.asked => e.deals.subtypes & (1 << i) != 0,
            _ => self.has_subtype(source, sub), // first asked about since it left
        }
    }

    pub(super) fn w4lk_keywords(&self, source: ObjId) -> Keywords {
        match self.w4lk_from(source) {
            Some(e) => e.deals.keywords,
            None => self.keywords(source),
        }
    }

    pub(super) fn w4lk_infect(&self, source: ObjId) -> bool {
        match self.w4lk_from(source) {
            Some(e) => e.deals.infect,
            None => self.has_infect(source),
        }
    }

    pub(super) fn w4lk_unpreventable(&self, source: ObjId) -> bool {
        match self.w4lk_from(source) {
            Some(e) => e.deals.unpreventable,
            None => self.def_of(source).damage_cant_be_prevented,
        }
    }

    /// Whether the source is a creature on the battlefield, or was one as it left.
    pub(super) fn w4lk_creature(&self, source: ObjId) -> bool {
        match self.w4lk_from(source) {
            Some(e) => e.deals.types.creature,
            None => self.types_of(source).creature && self.obj(source).zone == Zone::Battlefield,
        }
    }

    /// Whether that creature entered this turn.
    pub(super) fn w4lk_new_creature(&self, source: ObjId) -> bool {
        let since = self
            .w4lk_from(source)
            .map_or(self.obj(source).since_turn, |e| e.deals.since_turn);
        since == self.turn && self.w4lk_creature(source)
    }

    /// Whether the source is a spell, or a permanent that was cast this turn (or was one as it left):
    /// what Emrakul, the World Anew has protection from.
    pub(super) fn w4lk_spell_or_cast_now(&self, source: ObjId) -> bool {
        let s = self.obj(source);
        let (spell, cast, since) = match self.w4lk_from(source) {
            Some(e) => (false, e.deals.cast, e.deals.since_turn),
            None => (
                s.zone == Zone::Stack,
                s.zone == Zone::Battlefield && s.was_cast,
                s.since_turn,
            ),
        };
        spell || (cast && since == self.turn && self.turn > 0)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{Color, Trigger};

    const PLAINS: usize = 0;
    const BEAR: usize = 1; // 2/2
    const LINKER: usize = 2; // 2/2 lifelink
    const WITHERER: usize = 3; // 2/2 wither
    const HUMANLESS: usize = 4; // 0/9, protection from Humans
    const TOKEN: usize = 5; // a 2/2 token
    const TRIGGERS: usize = 6; // 2/2: attacks, dies, from the graveyard
    const MALIGNUS: usize = 7; // its damage can't be prevented
    const LORD: usize = 8; // 2/2: your creatures have lifelink, itself too
    const DOUBLER: usize = 9; // your sources' damage tripled
    const STINGER: usize = 10; // triggers as it deals damage to an opponent, and 6 or more
    const FLIP: usize = 11; // no triggers, but its back face has those of Triggers
    const AVENGER: usize = 12; // "Whenever a creature deals damage to you, destroy it."

    fn defs() -> Arc<Vec<CardDef>> {
        let none = Keywords::NONE;
        let mut witherer = CardDef::creature("Witherer", "{1}{B}", 2, 2, none);
        witherer.lp_r.wither = true;
        let mut humanless = CardDef::creature("Humanless", "{1}{W}", 0, 9, none);
        humanless.protection_from_subtype = Some("Human");
        let mut token = CardDef::creature("Token", "", 2, 2, none);
        token.token = true;
        let mut triggers = CardDef::creature("Triggers", "{1}{R}", 2, 2, none);
        for when in [
            When::Attacks,
            When::Dies,
            When::PutIntoGraveyardFromAnywhere,
            When::YourUpkeepInCommandZone,
            When::LpVEminenceYouCastAnotherSubtype("Human"),
        ] {
            triggers.triggers.push(Trigger {
                when,
                ability: Ability::new(vec![], vec![]),
            });
        }
        triggers.colors[3] = true;
        let mut bear = CardDef::creature("Bear", "{1}{W}", 2, 2, none);
        bear.colors[0] = true;
        let mut stinger = CardDef::creature("Stinger", "{1}{R}", 2, 2, none);
        for when in [When::DealsDamageToOpponent, When::DealsSixOrMoreToOpponent] {
            stinger.triggers.push(Trigger {
                when,
                ability: Ability::new(vec![], vec![]),
            });
        }
        let mut flip = CardDef::creature("Flip", "{1}{R}", 2, 2, none);
        flip.back = Some(Box::new(triggers.clone()));
        let mut avenger = CardDef::creature("Avenger", "{3}{B}", 0, 9, none);
        let it = Filter {
            triggering: true,
            ..Filter::ANY
        };
        avenger.triggers.push(Trigger {
            when: When::CreatureDealsDamageToYou,
            ability: Ability::new(vec![it], vec![Effect::Destroy(0)]),
        });
        let mut malignus = CardDef::creature("Malignus", "{3}{R}", 4, 4, none);
        malignus.damage_cant_be_prevented = true;
        let mut lord = CardDef::creature("Lord", "{2}{B}", 2, 2, none);
        lord.statics.push(Static {
            scope: Scope::YourCreatures,
            keywords: Keywords::LIFELINK,
            your_turn_only: false,
            condition: None,
            subtype: None,
            lose_abilities: false,
            base_pt: None,
            protection: [false; 5],
            scale: None,
            power: 0,
            toughness: 0,
            set_colors: None,
            becomes_land: false,
        });
        let mut doubler = CardDef::creature("Doubler", "{5}{R}", 0, 9, none);
        doubler.triples_your_damage = true;
        Arc::new(vec![
            CardDef::basic_land("Plains", Color::White),
            bear,
            CardDef::creature("Linker", "{1}{W}", 2, 2, Keywords::LIFELINK),
            witherer,
            humanless,
            token,
            triggers,
            malignus,
            lord,
            doubler,
            stinger,
            flip,
            avenger,
        ])
    }

    fn board() -> Game {
        let mut g = Game::empty(defs(), 1, 0);
        for p in 0..2 {
            for _ in 0..10 {
                g.add_card(p, PLAINS, Zone::Library);
            }
        }
        g
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn until_eot(g: &mut Game, id: ObjId, keywords: Keywords) {
        let zcc = g.obj(id).zcc;
        g.until_eot.push(Modifier {
            obj: id,
            zcc,
            power: 0,
            toughness: 0,
            keywords,
            dies: None,
        });
    }

    /// `n` damage from `source` to player `p`: how much life each player gained or lost.
    fn hit(g: &mut Game, source: ObjId, p: PlayerId, n: i32) -> [i32; 2] {
        let before = [g.players[0].life, g.players[1].life];
        g.deal_damage(source, Target::Player(p), n);
        assert_eq!(g.w4c_lastknown.dealing, None, "only while it's dealt");
        [g.players[0].life - before[0], g.players[1].life - before[1]]
    }

    /// The same as trigger `n` of `source`, put on the stack at zone-change count `zcc`, does it.
    fn hit_by(g: &mut Game, source: ObjId, n: usize, zcc: u32) -> [i32; 2] {
        let item = StackItem {
            kind: StackKind::Trigger(n),
            source_zcc: Some(zcc),
            ..Game::casting(source, 0)
        };
        resolving(g, item, source)
    }

    fn resolving(g: &mut Game, item: StackItem, source: ObjId) -> [i32; 2] {
        g.resolving = Some(Resolving {
            legal: vec![true; item.targets.len()],
            item,
            remaining: VecDeque::new(),
            acts: true,
        });
        let r = hit(g, source, 1, 2);
        g.resolving = None;
        r
    }

    #[test]
    fn given_lifelink_and_the_last_controller_are_kept() {
        let mut g = board();
        let bear = put(&mut g, 0, BEAR);
        assert_eq!(hit(&mut g, bear, 1, 2), [0, -2]);
        until_eot(&mut g, bear, Keywords::LIFELINK);
        g.move_to(bear, Zone::Graveyard);
        assert!(!g.keywords(bear).has(Keywords::LIFELINK));
        assert_eq!(hit(&mut g, bear, 1, 2), [2, -2]);
        // Player 1's, controlled by player 0.
        let stolen = put(&mut g, 1, LINKER);
        g.obj_mut(stolen).controller = 0;
        g.move_to(stolen, Zone::Graveyard);
        assert_eq!(g.obj(stolen).controller, 1);
        assert_eq!(hit(&mut g, stolen, 1, 2), [2, -2], "not its owner");
        put(&mut g, 0, DOUBLER);
        assert_eq!(hit(&mut g, stolen, 1, 2), [6, -6], "a source player 0 controls");
    }

    #[test]
    fn a_lord_that_leaves_gave_itself_lifelink_too() {
        let mut g = board();
        let lord = put(&mut g, 0, LORD);
        g.move_to(lord, Zone::Exile);
        assert_eq!(hit(&mut g, lord, 1, 2), [2, -2]);
    }

    #[test]
    fn what_leaves_together_is_remembered_with_all_of_it_there() {
        for lord_first in [true, false] {
            let mut g = board();
            let (a, b) = match lord_first {
                true => (put(&mut g, 0, LORD), put(&mut g, 0, BEAR)),
                false => {
                    let b = put(&mut g, 0, BEAR);
                    (put(&mut g, 0, LORD), b)
                }
            };
            let theirs = put(&mut g, 1, BEAR);
            let mut set = vec![a, b, theirs];
            set.sort_unstable();
            g.w4bugs18_exile_all(set);
            assert_eq!(hit(&mut g, a, 1, 2), [2, -2], "lord first: {lord_first}");
            assert_eq!(hit(&mut g, b, 1, 2), [2, -2], "lord first: {lord_first}");
            assert_eq!(hit(&mut g, theirs, 0, 2), [-2, 0]);
        }
    }

    #[test]
    fn a_copy_and_lost_abilities() {
        let mut g = board();
        // A Bear that's a copy of Linker: a Bear again once it left.
        let copy = put(&mut g, 0, BEAR);
        let o = g.obj_mut(copy);
        (o.def, o.printed_def) = (LINKER, Some(BEAR));
        g.move_to(copy, Zone::Graveyard);
        assert_eq!(g.def_of(copy).name, "Bear");
        assert_eq!(hit(&mut g, copy, 1, 2), [2, -2]);
        // Linker without its abilities: it has them again in the graveyard.
        let blank = put(&mut g, 0, LINKER);
        let (zcc, turn) = (g.obj(blank).zcc, g.turn);
        g.obj_mut(blank).type_changes.push(TypeChange {
            zcc,
            turn,
            lose_abilities: true,
            ..TypeChange::default()
        });
        assert!(g.lost_abilities(blank));
        g.move_to(blank, Zone::Graveyard);
        assert!(g.keywords(blank).has(Keywords::LIFELINK));
        assert_eq!(hit(&mut g, blank, 1, 2), [0, -2]);
    }

    #[test]
    fn deathtouch_infect_and_wither() {
        let mut g = board();
        let wall = put(&mut g, 1, DOUBLER); // 0/9
        let touch = put(&mut g, 0, BEAR);
        until_eot(&mut g, touch, Keywords::DEATHTOUCH);
        g.move_to(touch, Zone::Graveyard);
        g.deal_damage(touch, Target::Object(wall), 1);
        assert!(g.obj(wall).deathtouched);
        let toxic = put(&mut g, 0, BEAR);
        let (zcc, turn) = (g.obj(toxic).zcc, g.turn);
        g.infect_until_eot.push((toxic, zcc, turn));
        g.move_to(toxic, Zone::Graveyard);
        assert!(!g.has_infect(toxic));
        assert_eq!(hit(&mut g, toxic, 1, 2), [0, 0]);
        assert_eq!(g.players[1].poison, 2);
        // Wither a copy had.
        let copy = put(&mut g, 0, BEAR);
        let o = g.obj_mut(copy);
        (o.def, o.printed_def) = (WITHERER, Some(BEAR));
        g.move_to(copy, Zone::Graveyard);
        let marked = g.obj(wall).damage;
        g.deal_damage(copy, Target::Object(wall), 3);
        assert_eq!((g.obj(wall).damage, g.obj(wall).counters), (marked, -3));
    }

    #[test]
    fn a_token_that_ceased_to_exist() {
        let mut g = board();
        let t = put(&mut g, 0, TOKEN);
        until_eot(&mut g, t, Keywords::LIFELINK);
        g.move_to(t, Zone::Graveyard);
        g.move_to(t, Zone::Gone);
        assert_eq!(hit(&mut g, t, 1, 2), [2, -2]);
        let zcc = g.obj(t).zcc;
        assert_eq!(
            hit_by(&mut g, t, 0, zcc),
            [2, -2],
            "its trigger, put on the stack since"
        );
        assert_eq!(hit_by(&mut g, t, 0, zcc - 1), [2, -2]);
        assert_eq!(hit_by(&mut g, t, 0, zcc - 2), [2, -2]);
    }

    #[test]
    fn colors_and_subtypes_for_protection() {
        let mut g = board();
        let wall = put(&mut g, 1, HUMANLESS);
        assert_eq!(g.w4c_lastknown.subtypes, ["Human"]);
        let (human, bear) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
        g.obj_mut(human).extra_subtypes.push("Human");
        for x in [human, bear] {
            g.move_to(x, Zone::Graveyard);
        }
        assert!(!g.has_subtype(human, "Human"));
        g.deal_damage(human, Target::Object(wall), 2);
        assert_eq!(g.obj(wall).damage, 0, "protection from Humans");
        g.deal_damage(bear, Target::Object(wall), 2);
        assert_eq!(g.obj(wall).damage, 2);
        // A white creature that had become red.
        let (zcc, turn) = (g.obj(wall).zcc, g.turn);
        g.protection_grants
            .push((wall, zcc, [false, false, false, true, false], turn));
        let red = put(&mut g, 0, BEAR);
        let zcc = g.obj(red).zcc;
        g.obj_mut(red).type_changes.push(TypeChange {
            zcc,
            turn,
            colors: Some([false, false, false, true, false]),
            ..TypeChange::default()
        });
        g.move_to(red, Zone::Graveyard);
        g.deal_damage(red, Target::Object(wall), 2);
        assert_eq!(g.obj(wall).damage, 2, "protection from red");
    }

    /// CR 608.2h, 702.16e: a white card that was a copy of a red one and has left is a red source,
    /// for its loyalty ability too. Blocking and targeting still ask about the card.
    #[test]
    fn protection_from_what_a_copy_was() {
        for loyalty in [false, true] {
            let mut g = board();
            let turn = g.turn;
            let mut wall = |colors| {
                let w = put(&mut g, 1, DOUBLER); // 0/9
                let zcc = g.obj(w).zcc;
                g.protection_grants.push((w, zcc, colors, turn));
                w
            };
            let from_red = wall([false, false, false, true, false]);
            let from_white = wall([true, false, false, false, false]);
            let copy = put(&mut g, 0, BEAR);
            let o = g.obj_mut(copy);
            (o.def, o.printed_def) = (TRIGGERS, Some(BEAR));
            let zcc = g.obj(copy).zcc;
            assert_eq!(g.colors_of(copy), [false, false, false, true, false]);
            g.move_to(copy, Zone::Graveyard);
            g.triggered.clear();
            assert_eq!(g.colors_of(copy), [true, false, false, false, false]);
            if loyalty {
                g.resolving = Some(Resolving {
                    legal: vec![],
                    item: StackItem {
                        kind: StackKind::Loyalty(0),
                        source_zcc: Some(zcc),
                        ..Game::casting(copy, 0)
                    },
                    remaining: VecDeque::new(),
                    acts: true,
                });
            }
            for w in [from_red, from_white] {
                g.deal_damage(copy, Target::Object(w), 2);
            }
            assert_eq!(g.obj(from_red).damage, 0, "prevented; loyalty: {loyalty}");
            assert_eq!(g.obj(from_white).damage, 2, "dealt; loyalty: {loyalty}");
            // Asked about as a target or a blocker: the card as it is now, as before.
            assert!(!g.protected_from(from_red, copy) && g.protected_from(from_white, copy));
        }
    }

    /// Emrakul, the World Anew: protection from permanents that were cast this turn.
    #[test]
    fn protection_from_a_permanent_cast_this_turn() {
        let mut g = board();
        g.turn = 3;
        let (cast, old) = (put(&mut g, 0, BEAR), put(&mut g, 0, BEAR));
        for x in [cast, old] {
            g.obj_mut(x).was_cast = true;
        }
        g.obj_mut(cast).since_turn = 3;
        g.obj_mut(old).since_turn = 2;
        assert!(g.w4lk_spell_or_cast_now(cast) && !g.w4lk_spell_or_cast_now(old));
        for (x, kept) in [(cast, true), (old, false)] {
            g.move_to(x, Zone::Graveyard);
            assert!(!g.w4lk_spell_or_cast_now(x), "a card in a graveyard");
            g.w4c_lastknown.dealing = g.w4lk_last(x);
            assert_eq!(g.w4lk_spell_or_cast_now(x), kept);
            g.w4c_lastknown.dealing = None;
        }
    }

    #[test]
    fn damage_that_cant_be_prevented() {
        let mut g = board();
        let m = put(&mut g, 0, MALIGNUS);
        g.move_to(m, Zone::Graveyard);
        g.damage_to_player_prevented_turn[1] = Some(g.turn);
        let bear = put(&mut g, 0, BEAR);
        g.move_to(bear, Zone::Graveyard);
        assert_eq!(hit(&mut g, bear, 1, 2), [0, 0]);
        assert_eq!(hit(&mut g, m, 1, 2), [0, -2]);
    }

    /// A card that left and came back is a new object (CR 400.7): each ability uses the object it
    /// came from.
    #[test]
    fn back_as_a_new_object() {
        let mut g = board();
        let t = put(&mut g, 0, TRIGGERS);
        let first = g.obj(t).zcc;
        until_eot(&mut g, t, Keywords::LIFELINK);
        // An ability of it that waits, so that both lives are remembered.
        g.items.push(StackItem {
            kind: StackKind::Trigger(0),
            source_zcc: Some(first),
            ..Game::casting(t, 0)
        });
        g.move_to(t, Zone::Graveyard);
        g.triggered.clear();
        g.move_to(t, Zone::Battlefield);
        let second = g.obj(t).zcc;
        assert_eq!(hit(&mut g, t, 1, 2), [0, -2], "the new one");
        assert_eq!(hit_by(&mut g, t, 0, second), [0, -2], "its ability");
        assert_eq!(hit_by(&mut g, t, 0, first), [2, -2], "the old one's");
        assert_eq!(hit_by(&mut g, t, 1, first + 1), [2, -2], "its dies trigger");
        assert_eq!(hit_by(&mut g, t, 1, second), [2, -2], "put on the stack since");
        // The other way round: lifelink the new one has isn't the old one's.
        g.obj_mut(t).controller = 1;
        g.move_to(t, Zone::Graveyard);
        g.triggered.clear();
        assert_eq!(hit_by(&mut g, t, 0, first), [2, -2]);
        assert_eq!(hit_by(&mut g, t, 0, second), [0, -2]);
        g.move_to(t, Zone::Battlefield);
        until_eot(&mut g, t, Keywords::LIFELINK);
        assert_eq!(hit_by(&mut g, t, 0, second), [0, -2], "gone, whatever it is now");
        // A target of the ability is the object it was as it was chosen.
        let other = put(&mut g, 0, BEAR);
        let item = |zcc| StackItem {
            targets: vec![Chosen::Object(t, zcc)],
            ..Game::casting(other, 0)
        };
        assert_eq!(resolving(&mut g, item(first), t), [2, -2]);
        assert_eq!(resolving(&mut g, item(second), t), [0, -2]);
    }

    /// A source that's no permanent's: a spell, a card in a graveyard with an ability that works
    /// there, one that was never on the battlefield.
    #[test]
    fn a_source_that_never_was_there_is_read_as_it_is() {
        let mut g = board();
        let card = g.add_card(0, LINKER, Zone::Graveyard);
        assert_eq!(g.w4lk_last(card), None);
        assert_eq!(hit(&mut g, card, 1, 2), [2, -2]);
        let t = put(&mut g, 0, TRIGGERS);
        until_eot(&mut g, t, Keywords::LIFELINK);
        g.move_to(t, Zone::Graveyard);
        g.triggered.clear();
        let zcc = g.obj(t).zcc;
        assert_eq!(hit_by(&mut g, t, 2, zcc), [0, -2], "from the graveyard");
        assert_eq!(hit_by(&mut g, t, 1, zcc), [2, -2], "from the battlefield");
        g.move_to(t, Zone::Stack);
        let spell = StackItem {
            source_zcc: Some(g.obj(t).zcc),
            ..Game::casting(t, 0)
        };
        assert_eq!(resolving(&mut g, spell, t), [0, -2], "cast from there");
    }

    #[test]
    fn copies_and_imagined_games_remember_it_too() {
        let mut g = board();
        let stolen = put(&mut g, 1, LINKER);
        g.obj_mut(stolen).controller = 0;
        g.move_to(stolen, Zone::Graveyard);
        for seed in 0..5 {
            let mut copy = g.clone();
            copy.determinize(1, seed);
            assert_eq!(copy.w4c_dmgmod.last, g.w4c_dmgmod.last);
            assert_eq!(hit(&mut copy, stolen, 1, 2), [2, -2]);
        }
    }

    /// A commander that died and was put into the command zone before its triggers went on the stack.
    #[test]
    fn a_commander_in_the_command_zone() {
        let mut g = board();
        let t = put(&mut g, 0, TRIGGERS);
        let there = g.obj(t).zcc;
        until_eot(&mut g, t, Keywords::LIFELINK);
        g.move_to(t, Zone::Graveyard);
        g.move_to(t, Zone::Command);
        g.triggered.clear();
        let zcc = g.obj(t).zcc;
        assert_eq!(zcc, there + 2);
        assert_eq!(hit_by(&mut g, t, 0, zcc), [2, -2], "a trigger of the permanent");
        assert_eq!(hit_by(&mut g, t, 1, zcc), [2, -2], "its dies trigger");
        assert_eq!(hit_by(&mut g, t, 3, zcc), [0, -2], "one from the command zone");
        assert_eq!(hit_by(&mut g, t, 4, zcc), [0, -2], "eminence, from there");
        assert_eq!(
            hit_by(&mut g, t, 4, there),
            [2, -2],
            "eminence, from the battlefield"
        );
    }

    /// A subtype no card asked about until after the source left: its card's.
    #[test]
    fn a_subtype_asked_about_later() {
        let mut g = board();
        let mut defs = (*g.defs).clone();
        defs[BEAR].subtypes.push("Human".into());
        g.defs = Arc::new(defs);
        let bear = put(&mut g, 0, BEAR);
        g.move_to(bear, Zone::Graveyard);
        let wall = put(&mut g, 1, HUMANLESS);
        g.deal_damage(bear, Target::Object(wall), 2);
        assert_eq!(g.obj(wall).damage, 0);
    }

    /// A creature that is gone doesn't trigger its own "whenever this deals damage" ability, also not
    /// if its card is back as a new creature.
    #[test]
    fn its_own_damage_trigger_needs_it_there() {
        let mut g = board();
        let s = put(&mut g, 0, STINGER);
        let there = g.obj(s).zcc;
        hit(&mut g, s, 1, 6);
        assert_eq!(g.triggered.len(), 2, "both, on the battlefield");
        g.triggered.clear();
        g.items.push(StackItem {
            kind: StackKind::Trigger(0),
            source_zcc: Some(there),
            ..Game::casting(s, 0)
        });
        g.move_to(s, Zone::Graveyard);
        hit(&mut g, s, 1, 6);
        assert!(g.triggered.is_empty(), "gone");
        g.move_to(s, Zone::Battlefield);
        hit_by(&mut g, s, 0, there);
        assert!(g.triggered.is_empty(), "the old one's damage, not the new one's");
        hit(&mut g, s, 1, 2);
        assert_eq!(g.triggered.len(), 1, "the new one's");
    }

    /// "Destroy it" is about the creature that dealt the damage, not a new object of the same card.
    #[test]
    fn the_creature_that_dealt_it_isnt_the_new_one() {
        let mut g = board();
        put(&mut g, 1, AVENGER);
        let t = put(&mut g, 0, TRIGGERS);
        let there = g.obj(t).zcc;
        g.items.push(StackItem {
            kind: StackKind::Trigger(0),
            source_zcc: Some(there),
            ..Game::casting(t, 0)
        });
        g.move_to(t, Zone::Graveyard);
        g.move_to(t, Zone::Battlefield);
        g.triggered.clear();
        hit_by(&mut g, t, 0, there);
        let targets = |g: &Game| g.triggered.last().map(|i| i.targets.clone());
        assert_eq!(targets(&g), Some(vec![Chosen::Object(t, there + 1)]));
        hit(&mut g, t, 1, 2);
        let now = g.obj(t).zcc;
        assert_eq!(targets(&g), Some(vec![Chosen::Object(t, now)]));
    }

    /// The creature an entry deals damage from as its `extra` is the object it was as the entry went on
    /// the stack, also with two such entries for two lives of the same card.
    #[test]
    fn the_extra_of_an_entry_is_the_object_it_was() {
        let mut g = board();
        let (other, bear) = (put(&mut g, 0, TRIGGERS), put(&mut g, 0, BEAR));
        until_eot(&mut g, bear, Keywords::LIFELINK);
        let entry = StackItem {
            kind: StackKind::Trigger(0),
            extra: Some(bear),
            ..Game::casting(other, 0)
        };
        g.push_item(entry.clone());
        for to in [Zone::Exile, Zone::Battlefield] {
            g.move_to(bear, to);
        }
        g.push_item(entry.clone());
        g.push_item(entry.clone());
        for want in [[0, -2], [0, -2], [2, -2]] {
            let item = g.items.pop().unwrap();
            assert_eq!(resolving(&mut g, item, bear), want);
        }
        // Those have resolved: they aren't mistaken for the next one.
        g.push_item(entry);
        assert_eq!(g.w4c_lastknown.extras.len(), 1);
        g.move_to(bear, Zone::Graveyard);
        let item = g.items.pop().unwrap();
        assert_eq!(resolving(&mut g, item, bear), [0, -2]);
    }

    /// An emblem's damage isn't by the card that made it.
    #[test]
    fn an_emblem_has_no_color_or_ability() {
        let mut g = board();
        let walker = put(&mut g, 1, TRIGGERS); // red, player 1's
        g.obj_mut(walker).controller = 0;
        until_eot(&mut g, walker, Keywords::LIFELINK);
        let emblem = EmblemKind::OnAnySpellCast { trigger: 0 };
        g.emblems.push((0, emblem, walker));
        let zcc = g.obj(walker).zcc;
        assert_eq!(hit_by(&mut g, walker, 0, zcc), [0, -2]);
        assert_eq!(hit_by(&mut g, walker, 1, zcc), [2, -2], "its own ability");
        g.move_to(walker, Zone::Graveyard);
        g.triggered.clear();
        put(&mut g, 0, DOUBLER);
        assert_eq!(hit_by(&mut g, walker, 0, zcc), [0, -6], "player 0's source");
    }

    /// Which trigger an entry is, when the card no longer shows it.
    #[test]
    fn a_copys_and_a_back_faces_triggers() {
        let mut g = board();
        let item = |id, n, zcc| StackItem {
            kind: StackKind::Trigger(n),
            source_zcc: Some(zcc),
            ..Game::casting(id, 0)
        };
        let flip = put(&mut g, 0, FLIP);
        g.move_to(flip, Zone::Graveyard);
        let zcc = g.obj(flip).zcc;
        assert!(g.w4lk_own(&item(flip, 0, zcc)) == Own::Yes);
        assert!(g.w4lk_own(&item(flip, 1, zcc)) == Own::Leaves);
        assert!(g.w4lk_own(&item(flip, 2, zcc)) == Own::No);
        // Trigger 2 of what it was a copy of, not the card's own "from anywhere".
        let copy = put(&mut g, 0, TRIGGERS);
        let there = g.obj(copy).zcc;
        g.trigger_snapshots
            .push((copy, there, 2, Ability::new(vec![], vec![])));
        until_eot(&mut g, copy, Keywords::LIFELINK);
        g.move_to(copy, Zone::Graveyard);
        g.triggered.clear();
        assert_eq!(hit_by(&mut g, copy, 2, there), [2, -2]);
        assert_eq!(hit_by(&mut g, copy, 2, there + 1), [0, -2], "its own, from there");
    }

    /// More permanents than are kept leave at once: each is remembered with all of them there.
    #[test]
    fn a_board_wipe_past_the_limit() {
        for mass in [false, true] {
            let mut g = board();
            // Some that left before, so that the limit is crossed in the middle.
            for _ in 0..100 {
                let b = put(&mut g, 0, BEAR);
                g.move_to(b, Zone::Graveyard);
            }
            let mut set = vec![put(&mut g, 0, LORD)];
            set.extend((0..3 * KEEP).map(|_| put(&mut g, 0, BEAR)));
            if mass {
                g.w4cmass_leave_how(set.clone(), w4c_bugs18::W4Bugs18Leave::To(Zone::Exile));
            } else {
                g.w4bugs18_exile_all(set.clone());
            }
            assert!(set.iter().all(|&x| g.obj(x).zone == Zone::Exile));
            for &x in &set {
                assert_eq!(hit(&mut g, x, 1, 1), [1, -1], "mass: {mass}");
            }
            // The next to leave drops what nothing needs.
            let b = put(&mut g, 0, BEAR);
            g.move_to(b, Zone::Graveyard);
            assert_eq!(g.w4c_dmgmod.last.len(), KEEP + 1);
        }
    }

    #[test]
    fn the_memory_stays_small() {
        let mut g = board();
        // One whose ability waits, one that another's ability names, one that nothing names, and one
        // with a delayed trigger (Dragonhawk).
        let kept: Vec<ObjId> = (0..4).map(|_| put(&mut g, 0, BEAR)).collect();
        for &x in &kept {
            until_eot(&mut g, x, Keywords::LIFELINK);
        }
        let zcc = g.obj(kept[0]).zcc;
        g.delayed_end_step_exiled.push((kept[3], 0, 0, 9, vec![], zcc));
        let other = put(&mut g, 0, TRIGGERS);
        g.items.push(StackItem {
            kind: StackKind::Trigger(0),
            source_zcc: Some(zcc),
            ..Game::casting(kept[0], 0)
        });
        g.items.push(StackItem {
            kind: StackKind::Trigger(0),
            extra: Some(kept[1]),
            ..Game::casting(other, 0)
        });
        for &x in &kept {
            g.move_to(x, Zone::Graveyard);
        }
        for _ in 0..1000 {
            let t = put(&mut g, 0, TOKEN);
            until_eot(&mut g, t, Keywords::LIFELINK);
            g.move_to(t, Zone::Graveyard);
            g.move_to(t, Zone::Gone);
            assert!(g.w4c_dmgmod.last.len() <= 2 * (KEEP + 3));
        }
        assert_eq!(hit(&mut g, kept[0], 1, 2), [2, -2]);
        assert_eq!(hit(&mut g, kept[1], 1, 2), [2, -2]);
        assert_eq!(hit(&mut g, kept[2], 1, 2), [0, -2], "forgotten");
        assert_eq!(hit(&mut g, kept[3], 1, 2), [2, -2]);
        g.items.clear();
        let kept = kept[0];
        // One card that goes back and forth.
        for _ in 0..10 {
            g.move_to(kept, Zone::Battlefield);
            g.move_to(kept, Zone::Graveyard);
        }
        assert_eq!(g.w4c_dmgmod.last.iter().filter(|e| e.id == kept).count(), 1);
    }
}
