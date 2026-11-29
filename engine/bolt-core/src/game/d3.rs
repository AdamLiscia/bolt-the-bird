//! d3's engine helpers (effects and statics): Station (Hearthhull, the Worldseed) and Chain of
//! Vapor's land-for-a-copy.

use super::*;

impl Game {
    /// Station (CR 702.184): `id` is a Spacecraft on the battlefield with at least its
    /// `CardDef::station_creature_at` charge counters, so it's an artifact creature.
    pub(super) fn station_is_creature(&self, id: ObjId) -> bool {
        let n = self.def_of(id).station_creature_at;
        let o = self.obj(id);
        n > 0 && o.zone == Zone::Battlefield && o.kind_counters >= n as i32
    }

    /// Chain of Vapor: the permanent in `slot` goes to its owner's hand; then its controller (as it
    /// left) may sacrifice a land to copy the spell (`Decision::SacrificeLandToCopy`).
    pub(super) fn bounce_then_may_sacrifice_land_to_copy(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        slot: u8,
    ) {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return;
        };
        let q = self.obj(id).controller;
        self.move_to(id, Zone::Hand);
        if !self.sacrifice_land_to_copy_actions(q).is_empty() {
            self.ask(q, Decision::SacrificeLandToCopy { source: item.source });
        }
    }

    /// `Decision::SacrificeLandToCopy`'s answers: each land `p` could sacrifice, then `No` (empty
    /// when there's none).
    pub(super) fn sacrifice_land_to_copy_actions(&self, p: PlayerId) -> Vec<Action> {
        let mut v: Vec<Action> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land && !self.cant_be_sacrificed(x))
            .map(Action::Pick)
            .collect();
        if !v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    /// `p` answered `Decision::SacrificeLandToCopy`: on `Pick(land)` the land is sacrificed and `p`
    /// copies the resolving spell; the copy goes on the stack after it, `p` choosing its new
    /// target (`pending_copies`).
    pub(super) fn sacrifice_land_to_copy(&mut self, p: PlayerId, a: Action) {
        let Action::Pick(c) = a else {
            return;
        };
        self.move_to(c, Zone::Graveyard);
        self.sacrificed(c, p);
        let Some(item) = self.resolving.as_ref().map(|r| r.item.clone()) else {
            return;
        };
        let card = item.source;
        self.pending_copies.push(StackItem {
            kind: StackKind::SpellCopy,
            controller: p,
            ..item
        });
        self.copied_or_cast_instant_sorcery(p, card);
    }

    /// Whirlwind Denial: asks about the next opponent spell or ability on the stack (top down) and
    /// re-queues itself for the one after. A countered item leaves the stack, so the next is at the
    /// same position; a paid (or uncounterable) one stays, so the next is one further down.
    pub(super) fn counter_opponent_items_unless_pay(
        &mut self,
        item: &StackItem,
        generic: u8,
        at: u8,
        len: u8,
    ) {
        let me = item.controller;
        let theirs: Vec<(ObjId, PlayerId, bool)> = self
            .items
            .iter()
            .rev()
            .filter(|i| i.controller != me)
            .map(|i| (i.source, i.controller, i.kind == StackKind::Spell))
            .collect();
        let at = if len == 0 {
            0
        } else if theirs.len() == len as usize {
            at + 1
        } else {
            at
        };
        let Some(&(id, payer, spell)) = theirs.get(at as usize) else {
            return;
        };
        let next = Effect::CounterOpponentItemsUnlessPay {
            generic,
            at,
            len: theirs.len().min(u8::MAX as usize) as u8,
        };
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(next);
        }
        if spell && self.uncounterable(id) {
            return; // it stays; the next call moves on
        }
        let cost = ManaCost {
            generic,
            ..ManaCost::default()
        };
        self.ask(payer, Decision::PayOrCountered { cost, against: id });
    }

    /// Saw in Half: destroy; if it died (it's in a graveyard), its controller creates two token
    /// copies of it whose base power and toughness are half its power and toughness, rounded up.
    pub(super) fn destroy_then_two_half_copies(&mut self, item: &StackItem, legal: &[bool], slot: u8) {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return;
        };
        let (p, def) = (self.obj(id).controller, self.obj(id).def);
        let (power, toughness) = (self.power(id), self.toughness(id));
        let copy = self.obj(id).copy_token || !self.defs[def].token;
        self.destroy(id);
        if self.obj(id).zone != Zone::Graveyard {
            return; // it didn't die (indestructible, regenerated, or moved elsewhere)
        }
        let half = |x: i32| (x + 1).div_euclid(2);
        self.last_created.clear();
        for _ in 0..2 {
            for _ in 0..self.token_doubling(p) {
                let t = self.add_card(p, def, Zone::Hand);
                let o = self.obj_mut(t);
                o.copy_token = copy;
                o.copy_base_pt = Some((half(power), half(toughness)));
                self.move_to(t, Zone::Battlefield);
                self.last_created.push(t);
            }
        }
    }

    /// Captivating Vampire: gain control of the creature in `slot` for good; it becomes `subs` in
    /// addition to its other creature types (a lasting `TypeChange`).
    pub(super) fn gain_control_becomes_subtypes(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        slot: u8,
        subs: &'static [&'static str],
    ) {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return;
        };
        let (me, turn) = (item.controller, self.turn);
        if self.obj(id).controller != me {
            let o = self.obj_mut(id);
            o.controller = me;
            o.since_turn = turn; // CR 302.6
        }
        self.add_type_change(
            id,
            TypeChange {
                turn: u32::MAX,
                subtypes: subs,
                ..TypeChange::default()
            },
        );
    }

    /// Rakdos Charm: each creature deals `n` damage to its controller.
    pub(super) fn each_creature_damages_its_controller(&mut self, n: u8) {
        let all: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&c| self.types_of(c).creature)
            .collect();
        for c in all {
            let p = self.obj(c).controller;
            self.deal_damage(c, Target::Player(p), n as i32);
        }
    }

    /// `Decision::ExhumePick`'s answers: the creature cards in `p`'s graveyard.
    pub(super) fn exhume_actions(&self, p: PlayerId) -> Vec<Action> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature)
            .map(Action::Pick)
            .collect()
    }

    /// Exhume: ask the next player with a creature card in their graveyard (`left` 2: `me`, 1: the
    /// opponent); when nobody is left, the chosen cards enter together under their owners' control.
    pub(super) fn exhume(&mut self, me: PlayerId, chosen: Vec<ObjId>, left: u8) {
        let mut left = left;
        while left > 0 {
            let p = if left == 2 { me } else { opponent(me) };
            if !self.exhume_actions(p).is_empty() {
                self.ask(p, Decision::ExhumePick { me, chosen, left });
                return;
            }
            left -= 1;
        }
        for c in chosen {
            if self.obj(c).zone == Zone::Graveyard {
                self.move_to(c, Zone::Battlefield);
                let owner = self.obj(c).owner;
                self.obj_mut(c).controller = owner;
            }
        }
    }

    /// Living Death, for both players (you first): exile the graveyards' creature cards, sacrifice
    /// every creature, then return the exiled cards to the battlefield under their owners' control.
    pub(super) fn living_death(&mut self, me: PlayerId) {
        let mut exiled = Vec::new();
        for p in [me, opponent(me)] {
            let cards: Vec<ObjId> = self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|&c| self.def_of(c).types.creature)
                .collect();
            for c in cards {
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    exiled.push(c);
                }
            }
        }
        for p in [me, opponent(me)] {
            let mine: Vec<ObjId> = self.creatures(p).collect();
            for c in mine {
                if !self.cant_be_sacrificed(c) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
        }
        for c in exiled {
            if self.obj(c).zone == Zone::Exile {
                self.move_to(c, Zone::Battlefield);
                let owner = self.obj(c).owner;
                self.obj_mut(c).controller = owner;
            }
        }
    }

    /// Whether `a` is an Aura (by its card: read from the statics, so no `has_subtype`).
    fn is_aura_card(&self, a: ObjId) -> bool {
        let d = self.def_of(a);
        d.aura || d.reanimating_aura
    }

    /// The Auras attached to whatever `src` is attached to (`src` included, if it's an Aura); 0 when
    /// `src` isn't attached.
    pub(super) fn auras_attached_to_host_of(&self, src: ObjId) -> usize {
        let Some((x, z)) = self.obj(src).attached_to.filter(|&(x, z)| self.obj(x).zcc == z) else {
            return 0;
        };
        self.battlefield
            .iter()
            .filter(|&&a| self.obj(a).attached_to == Some((x, z)) && self.is_aura_card(a))
            .count()
    }

    /// The Auras `p` controls that are attached to a creature.
    pub(super) fn your_auras_on_creatures(&self, p: PlayerId) -> usize {
        self.permanents(p)
            .filter(|&a| {
                self.is_aura_card(a)
                    && self
                        .obj(a)
                        .attached_to
                        .is_some_and(|(x, z)| self.obj(x).zcc == z && self.types_of(x).creature)
            })
            .count()
    }
}
