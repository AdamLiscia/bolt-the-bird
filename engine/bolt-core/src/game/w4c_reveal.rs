//! Push 4 core, lane reveal: "reveal until", for cards game/w4c_p4.rs's look doesn't fit
//! ([`Effect::LaneW4cReveal`]): another player's library, several players' at once, or something that
//! happens to the card found.
//!
//! # Rules
//! - "Put that card onto the battlefield and the rest ...": the card found is never one of "the rest".
//!   If it can't enter (Grafdigger's Cage, a kindred instant, an Aura with nothing to enchant) it stays
//!   on top of the library (CR 303.4g, 304.4).
//! - A library without a match is revealed whole, and all of it is "the rest" (CR 609.3).
//! - Chaos Mutation: the players reveal in turn order, and the creatures enter at the same time
//!   (CR 101.4, 608.2e). A target is legal as it resolves only while no other target is controlled by
//!   the same player (CR 608.2b).
//! - Granted triggers ("it gains '...'", "enchanted creature has '...'") belong to that creature: its
//!   controller controls them, they're about the object it was as they triggered (CR 400.7), and it has
//!   none while it has lost its abilities. The stack shows the granting card as their source.
//!
//! Hooks in game.rs run only in a game with a card that needs them ([`W4cRevealState::on`]).

use super::*;

/// Lane reveal's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRevealEffect {
    /// "That player reveals cards from the top of their library until they reveal a creature card. Put
    /// that card onto the battlefield under your control. That player puts the rest of the revealed
    /// cards into their graveyard." The player is the trigger's.
    ThatPlayersCreatureUnderYourControl,
    /// Exile the targets. "For each creature exiled this way, its controller reveals cards from the top
    /// of their library until they reveal a creature card, puts that card onto the battlefield, then
    /// puts the rest on the bottom of their library in a random order."
    ExileTargetsForNextCreatures,
    /// "Destroy this creature. Reveal cards from the top of your library until you reveal a creature
    /// card. Put that card onto the battlefield and attach [the source] to it, then put all other cards
    /// revealed this way on the bottom of your library in a random order."
    /// ([`When::W4cRevealHostsUpkeep`])
    DestroyHostAndMoveToNext,
    /// Put the permanent in the slot on the bottom of its owner's library, and remember its card types
    /// for [`super::w4c_p4::W4cP4Match::SharesCardTypeWithBottomed`].
    PutOnBottomNotingTypes(u8),
    /// What the look just before put onto the battlefield gains "At the beginning of your end step,
    /// return this creature to its owner's hand": the source's trigger of this index (written with
    /// `When::Never`, its effect `ReturnItToHand`).
    ItGainsReturnAtYourEndStep { trigger: usize },
    /// Return the triggering object to its owner's hand, if it's still that object.
    ReturnItToHand,
    /// "When you cast this spell, reveal cards from the top of your library until you reveal X creature
    /// cards. Put all creature cards revealed this way into your graveyard, then put the rest on the
    /// bottom of your library in a random order": the X the spell was cast with, even if it has left
    /// the stack since (CR 608.2h).
    XCreaturesToGraveyard,
    /// "When you reveal [a card] this way, ...": if the look just before took a card, the source's
    /// trigger of this index (written with `When::Never`), its amount that card's mana value
    /// (CR 603.12).
    WhenFoundItsManaValue { trigger: usize },
}

/// A permanent with a granted end-step trigger: it and its zone-change count, then the source and the
/// index of the trigger.
type W4cRevealGained = (ObjId, u32, ObjId, usize);

/// Lane reveal's state, in [`super::w4c_p4::W4cP4State`].
#[derive(Clone, Debug, Default)]
pub struct W4cRevealState {
    /// Some object in the game has been a card with one of this lane's `When`s. Never cleared.
    pub on: bool,
    /// The card types `PutOnBottomNotingTypes` saw, and whether it was kindred.
    noted: (Types, bool),
    gained: Vec<W4cRevealGained>,
}

impl Game {
    pub(super) fn w4c_reveal_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cRevealEffect) {
        let p = item.controller;
        match e {
            W4cRevealEffect::ThatPlayersCreatureUnderYourControl => {
                let Some(q) = item.about.filter(|&q| !self.has_left(q)) else {
                    return;
                };
                let (found, rest) = self.w4c_reveal_until_creature(q);
                if let Some(c) = found {
                    self.w4p4_enter_under(vec![(c, p)]);
                }
                for c in rest {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            W4cRevealEffect::ExileTargetsForNextCreatures => {
                // Who controls each, before any of them moves.
                let hit: Vec<(ObjId, PlayerId)> = (0..item.targets.len())
                    .filter_map(|n| Game::slot_object(item, legal, n as u8))
                    .map(|c| (c, self.obj(c).controller))
                    .collect();
                let mut owed: Vec<PlayerId> = Vec::new();
                for (c, q) in hit {
                    let zcc = self.obj(c).zcc;
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zcc != zcc {
                        owed.push(q); // a token too, wherever it is now (CR 111.7)
                    }
                }
                let turn_order: Vec<PlayerId> = self.apnap().filter(|q| owed.contains(q)).collect();
                let mut found = Vec::new();
                let mut rests = Vec::new();
                for q in turn_order {
                    let (c, rest) = self.w4c_reveal_until_creature(q);
                    found.extend(c.map(|c| (c, q)));
                    rests.push((q, rest));
                }
                self.w4p4_enter_under(found);
                for (q, rest) in rests {
                    self.put_among_rest(q, rest, false);
                }
            }
            W4cRevealEffect::DestroyHostAndMoveToNext => {
                if let Some(host) = self.w4c_reveal_it(item) {
                    self.destroy(host);
                }
                let (found, rest) = self.w4c_reveal_until_creature(p);
                if let Some(c) = found {
                    self.w4p4_enter_under(vec![(c, p)]);
                    self.w4c_reveal_attach_source(item, c);
                }
                self.put_among_rest(p, rest, false);
            }
            W4cRevealEffect::PutOnBottomNotingTypes(slot) => {
                self.w4p4.reveal.noted = Default::default();
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    // As it last existed on the battlefield (CR 608.2h).
                    self.w4p4.reveal.noted = (self.types_of(c), self.def_of(c).lp_pa.kindred);
                    let put = w4c_p4::W4cP4Effect::PutOnBottomOfLibrary(slot);
                    self.w4p4_effect(item, legal, put);
                }
            }
            W4cRevealEffect::ItGainsReturnAtYourEndStep { trigger } => {
                for c in self.w4p4_last_taken() {
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        self.w4p4.reveal.gained.push((c, zcc, item.source, trigger));
                    }
                }
            }
            W4cRevealEffect::ReturnItToHand => {
                if let Some(c) = self.w4c_reveal_it(item) {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cRevealEffect::XCreaturesToGraveyard => {
                let mut casts = self.cast_snapshots.iter().rev();
                let mut left = casts.find(|s| s.source == item.source).map_or(0, |s| s.x);
                let (mut creatures, mut rest) = (Vec::new(), Vec::new());
                for &c in self.players[p].library.iter().rev() {
                    if left == 0 {
                        break;
                    }
                    if self.def_of(c).types.creature {
                        left -= 1;
                        creatures.push(c);
                    } else {
                        rest.push(c);
                    }
                }
                for c in creatures {
                    self.move_to(c, Zone::Graveyard);
                }
                self.put_among_rest(p, rest, false);
            }
            W4cRevealEffect::WhenFoundItsManaValue { trigger } => {
                if let Some(&c) = self.w4p4_last_taken().first() {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        amount: self.def_of(c).cost.mana_value() as i32,
                        ..Game::casting(item.source, p)
                    });
                }
            }
        }
    }

    /// The permanent a granted trigger is about (`extra`), if it's still the object with the
    /// zone-change count it had as it triggered (`amount`).
    fn w4c_reveal_it(&self, item: &StackItem) -> Option<ObjId> {
        let c = item.extra?;
        let o = self.obj(c);
        (o.zone == Zone::Battlefield && o.zcc as i32 == item.amount).then_some(c)
    }

    /// `q` reveals from the top until a creature card: that card, and the other cards revealed.
    fn w4c_reveal_until_creature(&self, q: PlayerId) -> (Option<ObjId>, Vec<ObjId>) {
        let mut rest = Vec::new();
        for &c in self.players[q].library.iter().rev() {
            if self.def_of(c).types.creature {
                return (Some(c), rest);
            }
            rest.push(c);
        }
        (None, rest)
    }

    /// Attaches the source Aura to `to`. If it can't enchant it, it stays as it is (CR 701.3b): on what
    /// it enchants, or about to go to the graveyard.
    fn w4c_reveal_attach_source(&mut self, item: &StackItem, to: ObjId) {
        let aura = item.source;
        if self.obj(aura).zone != Zone::Battlefield || !self.still_same_source(item) {
            return;
        }
        if self.could_enchant(aura, to, self.obj(aura).controller) {
            let zcc = self.obj(to).zcc;
            self.obj_mut(aura).attached_to = Some((to, zcc));
        }
    }

    /// Notes these card types (and whether kindred) for `w4c_reveal_shares_card_type`.
    pub(super) fn w4c_reveal_note_types(&mut self, types: Types, kindred: bool) {
        self.w4p4.reveal.noted = (types, kindred);
    }

    /// [`super::w4c_p4::W4cP4Match::SharesCardTypeWithBottomed`].
    pub(super) fn w4c_reveal_shares_card_type(&self, c: ObjId) -> bool {
        let (a, kindred) = self.w4p4.reveal.noted;
        let d = self.def_of(c);
        let b = d.types;
        (a.land && b.land)
            || (a.creature && b.creature)
            || (a.artifact && b.artifact)
            || (a.enchantment && b.enchantment)
            || (a.planeswalker && b.planeswalker)
            || (a.battle && b.battle)
            || (a.instant && b.instant)
            || (a.sorcery && b.sorcery)
            || (kindred && d.lp_pa.kindred)
    }

    /// `W3cACount::W4cOtherLegendaryCreatures`: for a legendary creature `it`, the other legendary
    /// creatures `p` controls; 0 for anything else.
    pub(super) fn w4c_reveal_other_legends(&self, p: PlayerId, it: ObjId) -> i32 {
        if !self.types_of(it).legendary || !self.types_of(it).creature {
            return 0;
        }
        let legends = self
            .creatures(p)
            .filter(|&x| x != it && self.types_of(x).legendary);
        legends.count() as i32
    }

    /// [`LpPdSlot::EachDifferentPlayer`], as the spell resolves: whether no other target still there is
    /// controlled by the player who controls `x` now.
    pub(super) fn w4c_reveal_only_target_of_its_player(&self, item: &StackItem, x: ObjId) -> bool {
        !item.targets.iter().any(|&t| match t {
            Chosen::Object(y, zcc) => {
                let o = self.obj(y);
                y != x
                    && o.zone == Zone::Battlefield
                    && o.zcc == zcc
                    && o.controller == self.obj(x).controller
            }
            Chosen::Player(_) => false,
        })
    }

    // ---- hooks ----

    /// An object is now card `def`: turns the upkeep hook on for a card that needs it.
    pub(super) fn w4c_reveal_note_def(&mut self, def: usize) {
        let needs = |d: &crate::card::CardDef| {
            d.triggers.iter().any(|t| {
                matches!(
                    t.when,
                    When::W4cRevealEnchantedPlayersUpkeep | When::W4cRevealHostsUpkeep
                )
            })
        };
        let d = &self.defs[def];
        self.w4p4.reveal.on |= needs(d) || d.back.as_deref().is_some_and(needs);
    }

    /// `active`'s upkeep begins.
    pub(super) fn w4c_reveal_upkeep(&mut self, active: PlayerId) {
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, when) in whens.into_iter().enumerate() {
                let o = self.obj(x);
                let item = StackItem {
                    kind: StackKind::Trigger(n),
                    source_zcc: Some(o.zcc),
                    ..Game::casting(x, o.controller)
                };
                match when {
                    When::W4cRevealEnchantedPlayersUpkeep if o.enchanted_player == Some(active) => {
                        self.triggered.push(StackItem {
                            about: Some(active),
                            ..item
                        });
                    }
                    When::W4cRevealHostsUpkeep => {
                        let Some((host, zcc)) = o.attached_to else {
                            continue;
                        };
                        let h = self.obj(host);
                        let there = h.zone == Zone::Battlefield && h.zcc == zcc;
                        // The creature has the ability: its controller's upkeep, and their trigger.
                        if there && h.controller == active && !self.lost_abilities(host) {
                            self.triggered.push(StackItem {
                                controller: active,
                                extra: Some(host),
                                amount: zcc as i32,
                                ..item
                            });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// An end step begins: the triggers `ItGainsReturnAtYourEndStep` gave. Nothing without one.
    pub(super) fn w4c_reveal_end_step(&mut self) {
        let mut gained = std::mem::take(&mut self.w4p4.reveal.gained);
        gained.retain(|&(c, zcc, ..)| self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc);
        for &(c, zcc, source, trigger) in &gained {
            if self.obj(c).controller == self.active && !self.lost_abilities(c) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(trigger),
                    extra: Some(c),
                    amount: zcc as i32,
                    ..Game::casting(source, self.active)
                });
            }
        }
        self.w4p4.reveal.gained = gained;
    }
}
