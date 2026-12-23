//! Push 4 core, lane want5: storied (an enduring story for the rest of the game) and the cards around it.
//!
//! - **Storied** (CR 702.195): any time a player with a storied permanent controls three or more permanents
//!   that are artifacts, Sagas and/or legendary, they have an enduring story from then on
//!   ([`W4cWant5State::story`]). Looked at as a permanent enters, before that entering's triggers are worked
//!   out (CR 702.195c), and with the state-based actions. Read by `StaticCondition::W4cWant5Story` and by the
//!   abilities in [`W4cWant5Ext`].
//! - **Hone counters** (CR 122.1j): an Equipment's `Object::kind_counters`, +1/+0 each for the creature it's
//!   attached to, whether or not the Equipment has its abilities.
//! - The watchers of [`W4cWant5When`], a Food's extra Treasure, and mana only for Dwarves, Equipment and Sagas.
//!
//! In a game without these cards every hook is one test of a flag.

use super::*;
use crate::effect::{RestrictedManaUse, Who};

/// This lane's static text on a card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant5Ext {
    /// Storied.
    pub storied: bool,
    /// "As long as you have an enduring story, creatures can't attack you unless their controller pays {N} for
    /// each of those creatures." (Dáin, Lord of the Iron Hills; not "or planeswalkers you control")
    pub story_attack_tax: u8,
    /// "As long as you have an enduring story, you may pay {0} rather than pay the equip cost of the first equip
    /// ability you activate each turn." (Kíli the Resourceful; paid as `first_equip_free_each_turn` is)
    pub story_first_equip_free: bool,
    /// "If you would create a Food token, instead create a Food token and a Treasure token.": the Treasure
    /// (Bilbo, Fellow Conspirator).
    pub food_and: Option<usize>,
    /// Its kind counters are hone counters.
    pub hone: bool,
}

/// What this lane's triggers watch for (`When::W4cWant5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant5When {
    /// "Whenever [this] or another [subtype] you control enters"; with `nontoken`, "another nontoken".
    ThisOrAnotherEnters { sub: &'static str, nontoken: bool },
    /// "Whenever another [A] or [B] you control enters, ... This ability triggers only once each turn." A
    /// second one doesn't trigger at all; what makes the first trigger again still does (CR 603.2d).
    AnotherEntersOnceEachTurn(&'static [&'static str]),
    /// "Whenever a player loses life": that player is what the trigger is about (with two players too), the
    /// life its amount.
    PlayerLosesLife,
}

/// This lane's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant5Effect {
    /// "Create [an Equipment token]. When you do, ...": the token, then the source's trigger number `then`
    /// (`When::Never`) as a reflexive trigger about it (Dáin Ironfoot).
    CreateWhenYouDo { def: usize, then: usize },
    /// "Attach it to" the creature in slot `.0`: what `CreateWhenYouDo` created.
    AttachCreatedTo(u8),
    /// "Put a hone counter on [this] for each creature" the player in slot `.0` controls.
    HonePerCreatureOf(u8),
    /// "Attach [this] to" the creature in slot `.0`.
    AttachThisTo(u8),
    /// "That player mills that many cards" (`W4cWant5When::PlayerLosesLife`).
    ThatPlayerMillsAmount,
    /// "Draw a card for each graveyard with N or more cards in it."
    DrawPerGraveyardWithAtLeast(u8),
    /// "If you control `n` or more [subtype]s, sacrifice this. If you do, create a [token]."
    SacrificeThisForToken { sub: &'static str, n: u8, def: usize },
    /// "Add {R}{R}. Spend this mana only to cast Dwarf, Equipment, and Saga spells."
    AddRedRedForDwarves,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant5State {
    /// Some object is or was one of this lane's cards.
    pub on: bool,
    /// ... one that makes Treasures with Food.
    pub food: bool,
    /// ... one with hone counters.
    pub hone: bool,
    /// Who has an enduring story.
    pub story: Seats<bool>,
    /// Tokens one `CreateWhenYouDo` created, when there was more than one (Doubling Season): the first is what
    /// its reflexive trigger names.
    pub created: Vec<Vec<ObjId>>,
}

impl Game {
    /// Sets this lane's gates for card `def` and its back.
    pub(super) fn w4cw5_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for d in std::iter::once(d).chain(d.back.as_deref()) {
            let e = d.mana_ext.w4c_want5;
            let ours = |x: &Effect| matches!(x, Effect::LaneW4cWant5(_));
            self.w4cw5.on |= e != W4cWant5Ext::default()
                || d.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::W4cWant5(_)) || t.ability.effects.iter().any(ours));
            self.w4cw5.food |= e.food_and.is_some();
            self.w4cw5.hone |= e.hone;
        }
    }

    // ------------------------------------------------------------ storied

    /// CR 702.195a: gives an enduring story to each player who gets one now.
    pub(super) fn w4cw5_check_stories(&mut self) {
        for p in self.seats() {
            if self.w4cw5.story[p] {
                continue;
            }
            let storied = self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.w4c_want5.storied && !self.lost_abilities(x));
            if !storied {
                continue;
            }
            let counts = |x: &ObjId| {
                let t = self.types_of(*x);
                t.artifact || t.legendary || self.is_saga(*x)
            };
            if self.permanents(p).filter(counts).count() >= 3 {
                self.w4cw5.story[p] = true;
            }
        }
    }

    /// Whether `p` has an enduring story.
    pub fn has_enduring_story(&self, p: PlayerId) -> bool {
        self.w4cw5.story[p]
    }

    /// The {1}s of Dáin, Lord of the Iron Hills for each creature attacking `defender` (part of
    /// `Game::attack_tax`).
    pub(super) fn w4cw5_attack_tax(&self, defender: PlayerId, at_planeswalker: bool) -> u32 {
        if at_planeswalker || !self.w4cw5.story[defender] {
            return 0;
        }
        self.permanents(defender)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).mana_ext.w4c_want5.story_attack_tax as u32)
            .sum()
    }

    /// Whether Kíli the Resourceful makes `p`'s first equip each turn free.
    pub(super) fn w4cw5_free_equip(&self, p: PlayerId) -> bool {
        self.w4cw5.story[p]
            && self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.w4c_want5.story_first_equip_free && !self.lost_abilities(x))
    }

    /// Whether Bifur, Melodic Rider (controlled by `c`) makes `item` trigger again: a triggered ability of a
    /// Dwarf `c` controls, not a delayed or reflexive one it created (CR 603.2d; those are `When::Never`).
    pub(super) fn w4cw5_dwarf_triggers_again(&self, item: &StackItem, c: PlayerId) -> bool {
        let StackKind::Trigger(n) = item.kind else {
            return false;
        };
        let s = item.source;
        self.w4cw5.story[c]
            && self.obj(s).zone != Zone::Stack
            && self.has_subtype(s, "Dwarf")
            && self
                .def_of(s)
                .triggers
                .get(n)
                .is_none_or(|t| t.when != When::Never)
    }

    // ------------------------------------------------------------ watchers

    /// `id` just entered the battlefield: this lane's "enters" triggers.
    pub(super) fn w4cw5_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let token = self.is_token(id);
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let hit = match w {
                    When::W4cWant5(W4cWant5When::ThisOrAnotherEnters { sub, nontoken }) => {
                        x == id || (!(nontoken && token) && self.has_subtype(id, sub))
                    }
                    When::W4cWant5(W4cWant5When::AnotherEntersOnceEachTurn(subs)) => {
                        x != id
                            && subs.iter().any(|s| self.has_subtype(id, s))
                            && !self.w4cw5_triggered_already(x, n)
                    }
                    _ => false,
                };
                if hit {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// Whether trigger `n` of `x` has triggered this turn ([`Game::w4cw5_note_once`]).
    fn w4cw5_triggered_already(&self, x: ObjId, n: usize) -> bool {
        let e = (x, self.obj(x).zcc, n, self.turn);
        self.triggered_once_turn.contains(&e)
    }

    /// The "only once each turn" triggers from `before` on have triggered: called when what keeps an entering
    /// permanent from triggering abilities (Torpor Orb) has taken its share away.
    pub(super) fn w4cw5_note_once(&mut self, before: usize) {
        for i in before..self.triggered.len() {
            let (x, kind) = (self.triggered[i].source, self.triggered[i].kind);
            let StackKind::Trigger(n) = kind else {
                continue;
            };
            let when = self.def_of(x).triggers.get(n).map(|t| t.when);
            if matches!(
                when,
                Some(When::W4cWant5(W4cWant5When::AnotherEntersOnceEachTurn(_)))
            ) {
                self.first_trigger_this_turn(x, n);
            }
        }
    }

    /// `p` just lost `n` life: The Master of Lake-town, whoever controls it.
    pub(super) fn w4cw5_lost_life(&mut self, p: PlayerId, n: i32) {
        if n <= 0 {
            return;
        }
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) {
                continue;
            }
            let controller = self.obj(x).controller;
            for k in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[k].when == When::W4cWant5(W4cWant5When::PlayerLosesLife) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k),
                        amount: n,
                        about: Some(p),
                        ..Game::casting(x, controller)
                    });
                }
            }
        }
    }

    // ------------------------------------------------------------ Food and Treasure, hone counters

    /// The token `id` is being created: with a Food, each Bilbo, Fellow Conspirator of its controller makes a
    /// Treasure too. Called for every token as it enters, so it comes after what makes more Foods (Doubling
    /// Season, Academy Manufactor, Peregrin Took).
    pub(super) fn w4cw5_token_created(&mut self, id: ObjId) {
        if !self.is_token(id) || !self.def_of(id).subtypes.iter().any(|s| s == "Food") {
            return;
        }
        let p = self.obj(id).controller;
        let treasures: Vec<usize> = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).mana_ext.w4c_want5.food_and)
            .collect();
        for def in treasures {
            let t = self.add_card(p, def, Zone::Battlefield);
            self.obj_mut(t).since_turn = self.turn;
            self.zone_triggers(t, Zone::Gone, Zone::Battlefield, p);
        }
    }

    /// The +1/+0s `id` has from hone counters on Equipment attached to it (CR 122.1j).
    pub(super) fn w4cw5_hone_bonus(&self, id: ObjId) -> i32 {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return 0;
        }
        self.battlefield
            .iter()
            .filter(|&&e| self.def_of(e).mana_ext.w4c_want5.hone)
            .map(|&e| self.obj(e))
            .filter(|e| e.attached_to == Some((id, o.zcc)))
            .map(|e| e.kind_counters.max(0))
            .fold(0, i32::saturating_add)
    }

    /// Whether `id` has the subtype `sub` by name: for one that isn't a creature type (Treasure), "every
    /// creature type" doesn't count (CR 205.3g, 702.73a).
    fn w4cw5_really(&self, id: ObjId, sub: &'static str) -> bool {
        let o = self.obj(id);
        self.has_subtype(id, sub)
            && (!NONCREATURE_SUBTYPES.contains(&sub)
                || self.def_of(id).subtypes.iter().any(|s| s == sub)
                || o.extra_subtypes.contains(&sub)
                || o.subtype_override == Some(sub)
                || (sub == "Treasure" && self.treasure_form(id))
                || self.statics_on_giving(id, Some(sub)).next().is_some())
    }

    // ------------------------------------------------------------ effects

    /// Whether `item`'s source is still the permanent it came from.
    fn w4cw5_source_here(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc)
    }

    pub(super) fn w4cw5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant5Effect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cWant5Effect::CreateWhenYouDo { def, then } => {
                self.create_token(p, def);
                let made = self.last_created.clone();
                let Some(&it) = made.first() else {
                    return;
                };
                if made.len() > 1 {
                    self.w4cw5.created.push(made);
                }
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(then),
                    source_zcc: item.source_zcc,
                    extra: Some(it),
                    ..Game::casting(src, p)
                });
            }
            W4cWant5Effect::AttachCreatedTo(slot) => {
                let (Some(it), Some(to)) = (item.extra, Game::slot_object(item, legal, slot)) else {
                    return;
                };
                let all = self.w4cw5.created.iter().find(|m| m[0] == it).cloned();
                let at = (to, self.obj(to).zcc);
                for x in all.unwrap_or_else(|| vec![it]) {
                    // CR 701.3b: it doesn't move to what it can't be attached to.
                    if self.has_subtype(x, "Equipment") && self.lpf_can_attach(x, to, p) {
                        self.obj_mut(x).attached_to = Some(at);
                    }
                }
            }
            W4cWant5Effect::HonePerCreatureOf(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal.get(slot as usize) == Some(&true) => q,
                    _ => return,
                };
                let n = self.creatures(q).count() as i32;
                if n > 0 && self.w4cw5_source_here(item) {
                    self.run_effect(item, legal, Effect::KindCounterSelf(n));
                }
            }
            W4cWant5Effect::AttachThisTo(slot) => {
                if self.w4cw5_source_here(item) {
                    self.run_effect(item, legal, Effect::Attach { slot });
                }
            }
            W4cWant5Effect::ThatPlayerMillsAmount => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.mill(q, item.amount.max(0) as usize);
                }
            }
            W4cWant5Effect::DrawPerGraveyardWithAtLeast(n) => {
                let mut full = 0;
                for q in self.seats() {
                    full += u32::from(self.players[q].graveyard.len() >= n as usize);
                }
                if full > 0 {
                    self.draws_with_dredge(vec![(p, full)], false);
                }
            }
            W4cWant5Effect::SacrificeThisForToken { sub, n, def } => {
                let have = self.permanents(p).filter(|&x| self.w4cw5_really(x, sub)).count();
                if have < n as usize
                    || !self.w4cw5_source_here(item)
                    || self.obj(src).controller != p
                    || self.cant_be_sacrificed_by(src, p)
                {
                    return;
                }
                self.move_to(src, Zone::Graveyard);
                self.sacrificed(src, p);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::CreateToken {
                        who: Who::You,
                        def,
                        n: 1,
                    });
                }
            }
            W4cWant5Effect::AddRedRedForDwarves => {
                let red = [false, false, false, true, false];
                self.add_restricted_mana(p, RestrictedManaUse::W4cWant5DwarfEquipmentSaga, red, 2);
            }
        }
    }
}
