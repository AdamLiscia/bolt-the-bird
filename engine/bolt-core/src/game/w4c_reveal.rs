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
//!   controller controls them, and they're about the object it was as they triggered (CR 400.7). The
//!   stack shows the granting card as their source.
//! - "Loses all abilities" takes such a trigger only if it's the later effect (CR 613.7): a creature
//!   that had lost its abilities before it was given one still has that one. What made it lose them is
//!   noted as the trigger is given ([`W4cRevealLosses`], as lane gaps1's Clavileno), for an Aura as it's
//!   first seen on that creature (CR 613.7e). When the later loss ends, it has the trigger again.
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

/// What makes a permanent lose all its abilities at some time.
#[derive(Clone, Debug, Default)]
struct W4cRevealLosses {
    /// Permanents whose effects do (an Aura on it, Dress Down, Tishana's Tidebinder, ...), with their
    /// zone-change counts.
    by: Vec<(ObjId, u32)>,
    /// The turn each resolved effect that does ends with (`TypeChange::turn`). Those with the same one
    /// end together, so counting them tells whether there's a new one.
    effects: Vec<u32>,
}

/// A permanent with a granted end-step trigger.
#[derive(Clone, Debug)]
struct W4cRevealGained {
    creature: ObjId,
    zcc: u32,
    source: ObjId,
    trigger: usize,
    /// What had taken its abilities already then.
    older: W4cRevealLosses,
}

/// An Aura that gives the creature it's on a trigger ([`When::W4cRevealHostsUpkeep`]).
#[derive(Clone, Debug)]
struct W4cRevealHost {
    /// The Aura and the creature, with their zone-change counts.
    aura: (ObjId, u32),
    host: (ObjId, u32),
    older: W4cRevealLosses,
}

/// Lane reveal's state, in [`super::w4c_p4::W4cP4State`].
#[derive(Clone, Debug, Default)]
pub struct W4cRevealState {
    /// Some object in the game has been a card with one of this lane's `When`s. Never cleared.
    pub on: bool,
    /// The card types `PutOnBottomNotingTypes` saw, and whether it was kindred.
    noted: (Types, bool),
    gained: Vec<W4cRevealGained>,
    hosts: Vec<W4cRevealHost>,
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
                        let older = self.w4c_reveal_losses(c);
                        self.w4p4.reveal.gained.push(W4cRevealGained {
                            creature: c,
                            zcc,
                            source: item.source,
                            trigger,
                            older,
                        });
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

    // ---- "loses all abilities" ----

    /// What makes `id` lose all its abilities now.
    fn w4c_reveal_losses(&self, id: ObjId) -> W4cRevealLosses {
        let zcc = self.obj(id).zcc;
        let (dressed, mooned) = (self.lpc_dressed_down(id), self.blood_mooned(id));
        let toxic = self.toxic_land(id);
        let on_battlefield = self.battlefield.iter().copied();
        let mut by: Vec<(ObjId, u32)> = on_battlefield
            .filter(|&x| {
                let d = self.def_of(x);
                (dressed && d.mana_ext.creatures_lose_all_abilities)
                    || (mooned && x != id && d.nonbasic_lands_are_mountains)
                    || (toxic && x != id && d.lp_pd.toxicrene)
                    || (self.obj(x).attached_to == Some((id, zcc))
                        && d.statics.iter().any(|s| s.lose_abilities))
            })
            .map(|x| (x, self.obj(x).zcc))
            .collect();
        if self.grpc.on && self.grpc11_tidebound(id) {
            let bound = self.grpc.tidebound.iter();
            by.extend(bound.filter(|e| (e.0, e.1) == (id, zcc)).map(|e| (e.2, e.3)));
        }
        let effects = self.type_changes(id).filter(|c| c.lose_abilities);
        W4cRevealLosses {
            by,
            effects: effects.map(|c| c.turn).collect(),
        }
    }

    /// Whether `id` has lost an ability it was given when `older` was all that took its abilities
    /// (CR 613.7).
    fn w4c_reveal_lost_since(&self, id: ObjId, older: &W4cRevealLosses) -> bool {
        if !self.lost_abilities(id) {
            return false;
        }
        let now = self.w4c_reveal_losses(id);
        if now.by.is_empty() && now.effects.is_empty() {
            return true; // something this lane doesn't know
        }
        let count = |v: &[u32], turn: u32| v.iter().filter(|&&t| t == turn).count();
        now.by.iter().any(|x| !older.by.contains(x))
            || now
                .effects
                .iter()
                .any(|&t| count(&now.effects, t) > count(&older.effects, t))
    }

    /// Before a player gets priority: notes each Aura newly on a creature it gives a trigger. Only with
    /// [`W4cRevealState::on`].
    pub(super) fn w4c_reveal_note_hosts(&mut self) {
        let gives = |g: &Game, x: ObjId| {
            let triggers = &g.def_of(x).triggers;
            triggers.iter().any(|t| t.when == When::W4cRevealHostsUpkeep)
        };
        let mut old = std::mem::take(&mut self.w4p4.reveal.hosts);
        let mut hosts = Vec::new();
        for &x in &self.battlefield {
            let Some(host) = self.obj(x).attached_to.filter(|_| gives(self, x)) else {
                continue;
            };
            let aura = (x, self.obj(x).zcc);
            hosts.push(match old.iter().position(|e| (e.aura, e.host) == (aura, host)) {
                Some(n) => old.swap_remove(n),
                None => W4cRevealHost {
                    aura,
                    host,
                    older: self.w4c_reveal_losses(host.0),
                },
            });
        }
        self.w4p4.reveal.hosts = hosts;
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
                        let aura = (x, o.zcc);
                        let noted = self.w4p4.reveal.hosts.iter();
                        let mut noted = noted.filter(|e| (e.aura, e.host) == (aura, (host, zcc)));
                        let older = noted.next().map(|e| e.older.clone()).unwrap_or_default();
                        let h = self.obj(host);
                        let there = h.zone == Zone::Battlefield && h.zcc == zcc;
                        // The creature has the ability: its controller's upkeep, and their trigger.
                        if there && h.controller == active && !self.w4c_reveal_lost_since(host, &older) {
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
        gained.retain(|e| {
            let o = self.obj(e.creature);
            o.zone == Zone::Battlefield && o.zcc == e.zcc
        });
        for e in &gained {
            let its_controller = self.obj(e.creature).controller;
            if its_controller == self.active && !self.w4c_reveal_lost_since(e.creature, &e.older) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(e.trigger),
                    extra: Some(e.creature),
                    amount: e.zcc as i32,
                    ..Game::casting(e.source, self.active)
                });
            }
        }
        self.w4p4.reveal.gained = gained;
    }
}
