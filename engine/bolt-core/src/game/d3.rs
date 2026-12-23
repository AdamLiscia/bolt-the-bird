//! d3's engine helpers (effects and statics): Station (Hearthhull, the Worldseed) and Chain of
//! Vapor's land-for-a-copy.

use super::*;

impl Game {
    /// `p` has Liliana of the Dark Realms' emblem ("Swamps you control have '{T}: Add
    /// {B}{B}{B}{B}.'").
    pub(crate) fn liliana_emblem(&self, p: PlayerId) -> bool {
        self.emblems
            .iter()
            .any(|e| e.0 == p && e.1 == EmblemKind::SwampsAddFourBlack)
    }

    /// `id` is a Swamp `p` controls with the emblem's "{T}: Add {B}{B}{B}{B}" (`TapForMana` code 6).
    pub(crate) fn liliana_swamp(&self, p: PlayerId, id: ObjId) -> bool {
        self.obj(id).controller == p
            && self.types_of(id).land
            && self.has_subtype(id, "Swamp")
            && self.liliana_emblem(p)
    }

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
            self.w4c_control_out_of_combat(id, me); // CR 506.4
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
            // `left` players still to choose: `me` first, then in turn order.
            let p = (0..self.live_players() - left as usize).fold(me, |q, _| self.next_seat(q));
            if !self.exhume_actions(p).is_empty() {
                self.ask(p, Decision::ExhumePick { me, chosen, left });
                return;
            }
            left -= 1;
        }
        // Both chosen cards enter at the same time (CR 603.6a: each sees the other enter).
        let mut entered = Vec::new();
        for c in chosen {
            if self.obj(c).zone == Zone::Graveyard {
                let owner = self.obj(c).owner;
                self.move_to_under(c, owner);
                entered.push(c);
            }
        }
        self.entered_together(&entered);
    }

    /// Living Death, for both players (you first): exile the graveyards' creature cards, sacrifice
    /// every creature, then return the exiled cards to the battlefield under their owners' control.
    pub(super) fn living_death(&mut self, me: PlayerId) {
        let mut exiled = Vec::new();
        for p in std::iter::once(me).chain(self.opponents(me)) {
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
        for p in std::iter::once(me).chain(self.opponents(me)) {
            let mine: Vec<ObjId> = self.creatures(p).collect();
            for c in mine {
                if !self.cant_be_sacrificed(c) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
        }
        // All of them enter at the same time (CR 603.6a: each sees the others enter).
        let mut entered = Vec::new();
        for c in exiled {
            if self.obj(c).zone == Zone::Exile {
                let owner = self.obj(c).owner;
                self.move_to_under(c, owner);
                entered.push(c);
            }
        }
        self.entered_together(&entered);
    }

    /// Whether `a` is an Aura (by its card: read from the statics, so no `has_subtype`).
    fn is_aura_card(&self, a: ObjId) -> bool {
        let d = self.def_of(a);
        d.aura || d.reanimating_aura || self.w4c_ones2_became_aura(a)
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

    /// Hoarding Broodlord: `c` (just found) exiled face down; `p` may play it for as long as it
    /// remains exiled (`playable` clears as it leaves exile), a land included.
    pub(super) fn exile_face_down_playable(&mut self, p: PlayerId, c: ObjId) {
        self.move_to(c, Zone::Exile);
        if self.obj(c).zone != Zone::Exile {
            return;
        }
        let zcc = self.obj(c).zcc;
        self.face_down_exiled.push((c, zcc));
        self.w4bugs_exiled_face_down(c, Some(p), None);
        self.obj_mut(c).playable = Some((p, u32::MAX));
    }

    /// "Spells you cast from exile have convoke." (Hoarding Broodlord): `c` is in exile (being
    /// offered) or was cast from there, and `p` controls such a permanent.
    pub(super) fn exile_spell_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        (o.zone == Zone::Exile || (o.zone == Zone::Stack && o.from_exile))
            && self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.exile_spells_convoke && !self.lost_abilities(x))
    }

    /// The Auras attached to `id`, `except` left out (Daybreak Coronet's "another Aura").
    pub(super) fn auras_attached_except(&self, id: ObjId, except: Option<ObjId>) -> usize {
        let zcc = self.obj(id).zcc;
        self.battlefield
            .iter()
            .filter(|&&a| {
                Some(a) != except && self.obj(a).attached_to == Some((id, zcc)) && self.is_aura_card(a)
            })
            .count()
    }

    /// The permanents attached to `id` (on the battlefield, abilities intact).
    fn attached_to_it(&self, id: ObjId) -> impl Iterator<Item = ObjId> + '_ {
        let zcc = self.obj(id).zcc;
        self.battlefield
            .iter()
            .copied()
            .filter(move |&a| self.obj(a).attached_to == Some((id, zcc)) && !self.lost_abilities(a))
    }

    /// Whether an Aura attached to `id` gives it protection from one of `source`'s card types
    /// (`CardDef::attached_type_protection`).
    pub fn attached_type_protected(&self, id: ObjId, source: ObjId) -> bool {
        if self.obj(id).zone != Zone::Battlefield {
            return false;
        }
        let mask = self
            .attached_to_it(id)
            .fold(0u8, |m, a| m | self.def_of(a).attached_type_protection);
        if mask == 0 {
            return false;
        }
        let t = self.types_of(source);
        let kinds = [
            t.artifact,
            t.creature,
            t.enchantment,
            t.instant,
            t.land,
            t.planeswalker,
            t.sorcery,
        ];
        kinds
            .iter()
            .enumerate()
            .any(|(k, &has)| has && mask & (1 << k) != 0)
    }

    /// "Enchanted creature has base power and toughness N/N" from an Aura that keeps its
    /// abilities (Super State), the latest attached.
    pub(super) fn attached_base_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        if self.obj(id).zone != Zone::Battlefield {
            return None;
        }
        self.attached_to_it(id)
            .filter_map(|a| {
                self.def_of(a)
                    .statics
                    .iter()
                    .find(|s| s.scope == Scope::Attached && !s.lose_abilities && s.base_pt.is_some())
                    .and_then(|s| s.base_pt)
            })
            .last()
    }

    /// Nontoken enchantments `p` controls that can be sacrificed (Vile Mutilator).
    pub(super) fn nontoken_enchantments_to_sacrifice(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.types_of(x).enchantment && !self.is_token(x) && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// `p` sacrifices a nontoken enchantment: automatic with one, asked with more (true: asked).
    pub(super) fn sacrifice_nontoken_enchantment(&mut self, p: PlayerId) -> bool {
        let mine = self.nontoken_enchantments_to_sacrifice(p);
        match mine.len() {
            0 => false,
            1 => {
                self.move_to(mine[0], Zone::Graveyard);
                self.sacrificed(mine[0], p);
                false
            }
            _ => {
                self.ask(p, Decision::SacrificeNontokenEnchantment);
                true
            }
        }
    }

    /// Single Combat: whether creature and planeswalker spells can't be cast now (`c` is one).
    pub(super) fn creature_walker_spell_locked(&self, c: ObjId) -> bool {
        let t = self.def_of(c).types;
        (t.creature || t.planeswalker) && self.turn <= self.creature_walker_spells_locked_until
    }

    /// The permanents `p` may keep: nonland permanents (`bounce`), or creatures and planeswalkers.
    pub(super) fn keep_one_options(&self, p: PlayerId, bounce: bool) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| {
                let t = self.types_of(x);
                if bounce {
                    !t.land
                } else {
                    t.creature || t.planeswalker
                }
            })
            .collect()
    }

    /// Single Combat, Consuming Tide: `p` chooses the one to keep (asked only with a choice to
    /// make), then the other player; then the rest go.
    pub(super) fn keep_one_choose(
        &mut self,
        p: PlayerId,
        caster: PlayerId,
        mut kept: Vec<ObjId>,
        last: bool,
        bounce: bool,
    ) {
        let mine = self.keep_one_options(p, bounce);
        if mine.len() > 1 {
            self.ask(
                p,
                Decision::KeepOne {
                    caster,
                    kept,
                    last,
                    bounce,
                },
            );
            return;
        }
        kept.extend(mine);
        self.keep_one_after(p, caster, kept, last, bounce);
    }

    pub(super) fn keep_one_after(
        &mut self,
        p: PlayerId,
        caster: PlayerId,
        kept: Vec<ObjId>,
        last: bool,
        bounce: bool,
    ) {
        // The next player in turn order; the last is the one before the caster.
        let next = self.w4c_bugs11_after(caster, p).filter(|_| !last);
        if let Some(next) = next {
            let last = self.w4c_bugs11_next(caster, next).is_none();
            self.keep_one_choose(next, caster, kept, last, bounce);
            return;
        }
        let rest: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !kept.contains(&x))
            .filter(|&x| {
                let t = self.types_of(x);
                if bounce {
                    !t.land
                } else {
                    (t.creature || t.planeswalker) && !self.cant_be_sacrificed(x)
                }
            })
            .collect();
        for x in rest {
            if self.obj(x).zone != Zone::Battlefield {
                continue; // an Aura that went with its creature
            }
            if bounce {
                self.move_to(x, Zone::Hand);
            } else {
                let q = self.obj(x).controller;
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, q);
            }
        }
    }

    /// The library cards `p` may find next for `d` (a `Decision::SearchDifferentNames`).
    fn different_names_options(&self, p: PlayerId, d: &Decision) -> Vec<ObjId> {
        let Decision::SearchDifferentNames {
            source,
            found,
            exactly,
            ..
        } = d
        else {
            return Vec::new();
        };
        let mut names: Vec<&str> = found.iter().map(|&c| self.def_of(c).name.as_str()).collect();
        if *exactly {
            names.push(self.def_of(*source).name.as_str());
        }
        let mut seen: Vec<&str> = Vec::new();
        let mut v: Vec<ObjId> = self.players[p]
            .library
            .iter()
            .copied()
            .filter(|&c| {
                let n = self.def_of(c).name.as_str();
                !names.contains(&n)
            })
            .filter(|&c| {
                // One card per name is enough to offer.
                let n = self.def_of(c).name.as_str();
                if seen.contains(&n) {
                    false
                } else {
                    seen.push(n);
                    true
                }
            })
            .collect();
        if self.grpc.on {
            self.grpc7_different_names_filter(&mut v); // Omenpath Journey: lands (game/gr_pc7.rs)
        }
        v
    }

    pub(super) fn search_different_names_actions(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        let mut v: Vec<Action> = self
            .different_names_options(p, d)
            .into_iter()
            .map(Action::Pick)
            .collect();
        let first = matches!(d, Decision::SearchDifferentNames { found, .. } if found.is_empty());
        let exactly = matches!(d, Decision::SearchDifferentNames { exactly: true, .. });
        if !exactly || first || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    /// Asks for the next card, or finishes: shuffle, then the opponent splits what was found.
    pub(super) fn search_different_names_next(&mut self, p: PlayerId, d: Decision) {
        let Decision::SearchDifferentNames {
            found,
            max,
            exactly,
            picks,
            picked_to_hand,
            ..
        } = &d
        else {
            return;
        };
        if found.len() < *max as usize && !self.different_names_options(p, &d).is_empty() {
            self.ask(p, d);
            return;
        }
        let (found, max, exactly, picks, to_hand) = (found.clone(), *max, *exactly, *picks, *picked_to_hand);
        self.search_different_names_finish(p, found, max, exactly, picks, to_hand);
    }

    fn search_different_names_finish(
        &mut self,
        p: PlayerId,
        found: Vec<ObjId>,
        max: u8,
        exactly: bool,
        picks: u8,
        to_hand: bool,
    ) {
        if self.grpc.on && self.grpc7_different_names_finish(p, &found) {
            return; // Omenpath Journey: exiled with it (game/gr_pc7.rs)
        }
        self.shuffle_library(p);
        if found.is_empty() || (exactly && found.len() < max as usize) {
            return; // Burning-Rune Demon: exactly two, or nothing
        }
        // "An opponent" chooses: the one `p` picks.
        let k = AfterChoice::SplitFound {
            owner: p,
            cards: found,
            picks,
            to_hand,
        };
        self.opponent_then(p, k);
    }

    pub(super) fn search_different_names_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        let Decision::SearchDifferentNames {
            source,
            mut found,
            max,
            exactly,
            picks,
            picked_to_hand,
        } = d
        else {
            return;
        };
        match a {
            Action::Pick(c) => {
                found.push(c);
                let d = Decision::SearchDifferentNames {
                    source,
                    found,
                    max,
                    exactly,
                    picks,
                    picked_to_hand,
                };
                self.search_different_names_next(p, d);
            }
            _ => {
                let found = if exactly && found.len() < max as usize {
                    Vec::new()
                } else {
                    found
                };
                self.search_different_names_finish(p, found, max, exactly, picks, picked_to_hand);
            }
        }
    }

    /// The opponent `q` chooses `left` more of `cards` (all of them, unasked, when that's every
    /// one left); then the cards go.
    pub(super) fn split_found_next(
        &mut self,
        q: PlayerId,
        owner: PlayerId,
        cards: Vec<ObjId>,
        mut chosen: Vec<ObjId>,
        left: u8,
        to_hand: bool,
    ) {
        let open: Vec<ObjId> = cards.iter().copied().filter(|c| !chosen.contains(c)).collect();
        if left > 0 && open.len() > left as usize {
            self.ask(
                q,
                Decision::SplitFoundCards {
                    owner,
                    cards,
                    chosen,
                    left,
                    to_hand,
                },
            );
            return;
        }
        if left > 0 {
            chosen.extend(open);
        }
        for c in cards {
            if self.obj(c).zone != Zone::Library {
                continue;
            }
            let picked = chosen.contains(&c);
            let zone = if picked == to_hand {
                Zone::Hand
            } else {
                Zone::Graveyard
            };
            self.move_to(c, zone);
        }
        let _ = owner;
    }

    /// The cards `q` has drawn this turn (Heliod, the Warped Eclipse).
    pub(super) fn cards_drawn_this_turn_by(&self, q: PlayerId) -> usize {
        let turn = self.turn;
        self.drawn_this_turn
            .iter()
            .filter(|e| e.2 == turn && self.obj(e.0).owner == q)
            .count()
    }

    /// Scry `n` (as `Effect::Scry`).
    pub(super) fn scry_now(&mut self, p: PlayerId, n: u8) {
        self.fire(p, When::YouScryOrSurveil, None);
        let cards: Vec<ObjId> = self.players[p]
            .library
            .iter()
            .rev()
            .take(n as usize)
            .copied()
            .collect();
        if !cards.is_empty() {
            self.ask(
                p,
                Decision::Scry {
                    cards,
                    kept: Vec::new(),
                },
            );
        }
    }

    /// The Scarab God: exile the graveyard card `c`; then token copies of it (doubled like any
    /// token) that are 4/4 black Zombies (eternalized: black, no mana cost).
    pub(super) fn exile_token_copy_black_zombie(&mut self, p: PlayerId, c: ObjId) {
        if self.obj(c).zone != Zone::Graveyard {
            return;
        }
        let def = self.obj(c).def;
        self.move_to(c, Zone::Exile);
        self.last_created.clear();
        for _ in 0..self.token_doubling(p) {
            let id = self.add_card(p, def, Zone::Hand);
            self.obj_mut(id).copy_token = true;
            self.move_to(id, Zone::Battlefield);
            let o = self.obj_mut(id);
            o.copy_base_pt = Some((4, 4));
            o.eternalized = true;
            o.subtype_override = Some("Zombie");
            self.last_created.push(id);
        }
    }

    /// Feldon of the Third Path: token copies (doubled like any token) of the graveyard card `c`,
    /// artifacts in addition to their other types; they're the `last_created`.
    pub(super) fn token_copy_of_graveyard_card_artifact(&mut self, p: PlayerId, c: ObjId) {
        self.last_created.clear();
        if self.obj(c).zone != Zone::Graveyard {
            return;
        }
        let def = self.obj(c).def;
        for _ in 0..self.token_doubling(p) {
            let id = self.add_card(p, def, Zone::Hand);
            self.obj_mut(id).copy_token = true;
            self.obj_mut(id).also_artifact = true;
            self.move_to(id, Zone::Battlefield);
            self.obj_mut(id).also_artifact = true;
            self.last_created.push(id);
        }
    }

    /// Iroas, God of Victory: `id` is an attacking creature whose controller has such a permanent.
    pub(super) fn attacker_damage_prevented(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
            && self
                .permanents(p)
                .any(|x| self.def_of(x).prevents_damage_to_your_attackers && !self.lost_abilities(x))
    }

    /// Sudden Spoiling: the creatures `q` controls now lose all abilities and have base power and
    /// toughness `p`/`t` until end of turn (CR 611.2c: the set is fixed as it resolves).
    pub(super) fn creatures_lose_abilities_base_eot(&mut self, q: PlayerId, p: i32, t: i32) {
        let turn = self.turn;
        for id in self.creatures(q).collect::<Vec<_>>() {
            let change = TypeChange {
                turn,
                base_pt: Some((p, t)),
                lose_abilities: true,
                ..TypeChange::default()
            };
            self.add_type_change(id, change);
        }
    }

    /// Intruder Alarm: `id` is a creature and some permanent says "Creatures don't untap during
    /// their controllers' untap steps."
    pub(super) fn intruder_alarmed(&self, id: ObjId) -> bool {
        self.types_of(id).creature
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).creatures_dont_untap && !self.lost_abilities(x))
    }

    /// Stalactite Dagger: an Equipment attached to `id` makes it all creature types.
    pub(super) fn dagger_every_type(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.battlefield.iter().any(|&e| {
                self.obj(e).attached_to == Some((id, o.zcc))
                    && self.def_of(e).attached_all_creature_types
                    && !self.lost_abilities(e)
            })
    }

    /// Tam, Mindful First-Year: `x` (a creature) has hexproof from each of its colors while its
    /// controller controls another Tam; `colors` are the opposing source's.
    pub(super) fn tam_hexproof_blocks(&self, x: ObjId, colors: [bool; 5]) -> bool {
        let o = self.obj(x);
        if o.zone != Zone::Battlefield || !self.types_of(x).creature {
            return false;
        }
        let own = self.colors_of(x);
        (0..5).any(|k| own[k] && colors[k])
            && self
                .permanents(o.controller)
                .any(|t| t != x && self.def_of(t).others_hexproof_from_own_colors && !self.lost_abilities(t))
    }

    /// Treachery: each Aura with "You control enchanted creature." gives its controller control of
    /// the creature, kept in `control_while` (which hands it back once the Aura leaves).
    pub(super) fn aura_control(&mut self) {
        let auras: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&a| self.def_of(a).controls_enchanted && !self.lost_abilities(a))
            .collect();
        for a in auras {
            let Some((id, zcc)) = self.obj(a).attached_to else {
                continue;
            };
            let p = self.obj(a).controller;
            let o = self.obj(id);
            if o.zcc != zcc || o.zone != Zone::Battlefield || o.controller == p {
                continue;
            }
            if self.w4cl.on && self.w4c_control_aura_counted(a, id) {
                continue; // a newer effect has it (game/w4c_control.rs)
            }
            if self.w4c_control_aura_listed(a, id) {
                continue; // a newer effect has it, CR 613.7 (game/w4c_control.rs)
            }
            let entry = (id, zcc, a, self.obj(a).zcc, p, o.controller);
            self.control_while.push(entry);
            let turn = self.turn;
            self.w4c_control_out_of_combat(id, p); // CR 506.4
            let o = self.obj_mut(id);
            o.controller = p;
            o.since_turn = turn; // CR 302.6
        }
    }

    /// Whether `id` (controlled by `p`) has a granted Forest's "{T}: Add {G}": a land under
    /// Yavimaya, or a permanent of a subtype that `p`'s Ashaya makes tap for green.
    pub(super) fn forest_granted(&self, p: PlayerId, id: ObjId) -> bool {
        (self.types_of(id).land
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lands_are_forests && !self.lost_abilities(x)))
            || self.permanents(p).any(|x| {
                !self.lost_abilities(x)
                    && self
                        .def_of(x)
                        .your_subtypes_tap_for_green
                        .iter()
                        .any(|s| self.has_subtype(id, s))
            })
    }

    /// Tapped lands `p` controls.
    pub(super) fn tapped_lands(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&l| self.types_of(l).land && self.obj(l).tapped)
            .collect()
    }

    /// Asks `p` to untap up to `n` more lands (`Decision::UntapLandsUpTo`), if any is tapped.
    pub(super) fn ask_untap_lands(&mut self, p: PlayerId, n: u8) {
        if n > 0 && !self.tapped_lands(p).is_empty() {
            self.ask(p, Decision::UntapLandsUpTo { left: n });
        }
    }

    /// Bloodline Bidding: all creature cards of type `t` in `p`'s graveyard onto the battlefield.
    pub(super) fn reanimate_all_of_type(&mut self, p: PlayerId, t: &str) {
        let cards: Vec<ObjId> = self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature && self.has_subtype(c, t))
            .collect();
        for &c in &cards {
            self.move_to_under(c, p);
        }
        self.entered_together(&cards); // all at once (CR 603.6a)
    }

    /// Spry and Mighty with `a` and `b` chosen: draw X; both get +X/+X and trample until end of turn.
    pub(super) fn spry_and_mighty(&mut self, p: PlayerId, a: ObjId, b: ObjId) {
        let x = (self.power(a) - self.power(b)).abs();
        for _ in 0..x {
            self.draw(p);
        }
        for c in [a, b] {
            if self.obj(c).zone == Zone::Battlefield {
                let zcc = self.obj(c).zcc;
                self.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: x,
                    toughness: x,
                    keywords: Keywords::TRAMPLE,
                    dies: None,
                });
            }
        }
    }

    /// Semester's End's returns, at the beginning of the end step: under their owners' control,
    /// with an additional +1/+1 counter (creatures) or loyalty counter (planeswalkers).
    pub(super) fn semesters_end_returns(&mut self) {
        for (c, zcc) in std::mem::take(&mut self.delayed_returns_plus_counter) {
            let o = self.obj(c);
            if o.zcc != zcc || o.zone != Zone::Exile {
                continue;
            }
            let owner = self.obj(c).owner;
            self.move_to_under(c, owner);
            if self.types_of(c).planeswalker {
                self.obj_mut(c).loyalty += 1;
            }
            if self.types_of(c).creature {
                self.add_counters(c, 1);
            }
        }
    }

    /// Dawn-Blessed Pennant: `id` entered; each permanent its controller controls whose chosen type
    /// `id` has triggers its "whenever a permanent you control of the chosen type enters".
    pub(super) fn chosen_type_permanent_entered(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        let controller = self.obj(id).controller;
        for any in self.permanents(controller).collect::<Vec<_>>() {
            let Some(t) = self.obj(any).chosen_type.clone() else {
                continue;
            };
            if self.lost_abilities(any) || !self.has_subtype(id, &t) {
                continue;
            }
            let ns: Vec<usize> = (0..self.def_of(any).triggers.len())
                .filter(|&n| self.def_of(any).triggers[n].when == When::PermanentYouControlOfChosenTypeEnters)
                .collect();
            for n in ns {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(any, controller)
                });
            }
        }
    }

    /// The answers a decision would offer `p` (used to skip an empty one).
    pub(super) fn decision_answers_of(&mut self, p: PlayerId, d: &Decision) -> Vec<Action> {
        let saved = self.decision.replace(d.clone());
        let v = self.decision_answers(p);
        self.decision = saved;
        v.into_iter().filter(|a| *a != Action::No).collect()
    }

    /// Abdel Adrian's choice made: exile the picked permanents until `source` leaves, then a token
    /// for each one exiled.
    pub(super) fn exile_until_leaves_tokens(
        &mut self,
        p: PlayerId,
        source: ObjId,
        def: usize,
        picked: Vec<ObjId>,
    ) {
        let mut n = 0;
        for x in picked {
            if self.obj(source).zone != Zone::Battlefield || self.obj(x).zone != Zone::Battlefield {
                continue;
            }
            self.move_to(x, Zone::Exile);
            if self.obj(x).zone == Zone::Exile {
                self.links.push((source, self.obj(source).zcc, x));
            }
            n += 1; // a token exiled this way counts too (it ceases to exist afterwards)
        }
        for _ in 0..n {
            self.create_token(p, def);
        }
    }

    /// Lathliss: nontoken `id` entered; other permanents its controller controls with "whenever
    /// another nontoken [subtype] you control enters" trigger if `id` has that subtype.
    pub(super) fn nontoken_subtype_entered(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield || self.is_token(id) {
            return;
        }
        let controller = self.obj(id).controller;
        for any in self
            .permanents(controller)
            .filter(|&x| x != id)
            .collect::<Vec<_>>()
        {
            let ns: Vec<usize> = (0..self.def_of(any).triggers.len())
                .filter(|&n| match self.def_of(any).triggers[n].when {
                    When::AnotherNontokenPermanentYouControlEntersWithSubtype(sub) => {
                        self.has_subtype(id, sub)
                    }
                    _ => false,
                })
                .collect();
            for n in ns {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(any, controller)
                });
            }
        }
    }
}
