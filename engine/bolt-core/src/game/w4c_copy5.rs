//! Push 4, core lane copy5: the last copy cards of the preconstructed decks.
//!
//! - **Prototype Portal** exiles an artifact card from its controller's hand ("exiled with" it, as lane
//!   copy4's cards) and has an ability whose {X} is that card's mana value
//!   ([`Activated::exiled_card_x`]): it costs that much more, and isn't offered without such a card.
//! - **Uyo**'s cost returns more than one land ([`Activated::return_lands`]): the first is named by
//!   `Action::ActivateWith`, the others are picked with `Decision::PayWithObjects`.
//! - **Espers to Magicite**: "exiled this way" is kept by spell (`W4cCopy5State::exiled`), and only
//!   those cards are legal targets of its reflexive ability (`W4cC2Only::ExiledThisWay`).
//! - **Melek**: instant and sorcery spells from the top of your library, the Adventure, split and back
//!   halves too, and a trigger for a spell cast from there.
//! - **Leori** watches for abilities of planeswalkers of the chosen type until the turn ends.
//! - **Benthic Anomaly**, **Skull Storm**, **Spelltwine**, **Gigantoplasm**, **Nemesis Trap**: one effect
//!   or cost condition each.
//!
//! Every hook does nothing unless a card with this lane's pieces is in the game ([`W4cCopy5State::on`]).
//! Such a card turns the hooks of lanes C2 and copy2 on too.

use super::w4c_copy4::W4cCopy4Why;
use super::*;
use crate::effect::{
    W3cCEffect, W3cObjs, W3cRider, W3cTokens, W4cC2Effect, W4cC2Only, W4cCopy5Effect, W4cCopy5When,
};

#[derive(Clone, Debug, Default)]
pub struct W4cCopy5State {
    /// A card in the game uses this lane's pieces: until then every hook does nothing.
    pub on: bool,
    /// The cards exiled by a spell with [`W4cCopy5Effect::ExileOpponentsGraveyardsThen`]: (the spell, the
    /// card, its zone-change count in exile).
    exiled: Vec<(ObjId, ObjId, u32)>,
    /// The opponents who had no creature to sacrifice.
    cant_sacrifice: Vec<PlayerId>,
    /// The spell being cast comes from a library.
    from_library: Option<ObjId>,
    watching: Vec<Watch>,
}

/// "Until end of turn, whenever you activate an ability of a planeswalker of that type, copy that
/// ability."
#[derive(Clone, Debug)]
struct Watch {
    p: PlayerId,
    turn: u32,
    source: ObjId,
    walker_type: String,
}

/// What this lane asks, in a [`W4cCopy4Why::Copy5`].
#[derive(Clone, Debug, PartialEq)]
pub enum W4cCopy5Why {
    /// "You may exile an artifact card from your hand": `Pick` it, or `No`. `with` is what it's exiled
    /// with.
    ImprintArtifact { with: (ObjId, u32) },
    /// `Pick` a creature the opponent `of` controls; `chosen` are those of the opponents before them.
    CreatureOf {
        of: PlayerId,
        chosen: Vec<ObjId>,
        rider: W3cRider,
    },
    /// `Pick` which of the chosen creatures the token copies.
    CreatureToCopy { chosen: Vec<ObjId>, rider: W3cRider },
    /// "Choose a planeswalker type": `Mode(i)` is option `i`. `source` has the ability.
    PlaneswalkerType { source: ObjId, options: Vec<String> },
}

fn ask_why(why: W4cCopy5Why) -> Decision {
    Decision::W4cCopy4Ask(Box::new(W4cCopy4Why::Copy5(why)))
}

/// Whether `f` restricts its target to the cards exiled by the spell ([`W4cC2Only::ExiledThisWay`]).
pub(super) fn exiled_this_way(f: &Filter) -> bool {
    f.w4c_c2 == W4cC2Only::ExiledThisWay
}

impl Game {
    pub(super) fn w4copy5_note_def(&mut self, def: usize) {
        if self.w4copy5.on {
            return;
        }
        let d = &self.defs[def];
        let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cCopy5(_)));
        let on = d.gr_pc.w4c_copy5 != crate::card::W4cCopy5Ext::default()
            || d.spell.as_ref().is_some_and(mine)
            || d.modes.iter().any(mine)
            || d.activated
                .iter()
                .any(|a| a.return_lands > 1 || a.exiled_card_x || mine(&a.ability))
            || d.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cCopy5(_)) || mine(&t.ability));
        if on {
            self.w4copy5.on = true;
            self.w4copy2.on = true; // its own triggers, and which loyalty abilities are activated
            self.w4c2.on = true; // it places the copies, and checks its target restrictions
        }
    }

    // ----------------------------------------------------------------------------- what costs

    /// Nemesis Trap: "if a white creature is attacking".
    pub(super) fn w4copy5_white_attacker(&self) -> bool {
        let white = |a: ObjId| {
            self.obj(a).zone == Zone::Battlefield && self.types_of(a).creature && self.colors_of(a)[0]
        };
        self.combat
            .as_ref()
            .is_some_and(|c| c.attackers.iter().any(|&a| white(a)))
    }

    /// The cost of `source`'s ability `a` with the {X} that is the mana value of the card exiled with it.
    /// With several such cards it's their sum (CR 607.3).
    pub(super) fn w4copy5_ability_cost(&self, source: ObjId, a: &Activated, mut cost: ManaCost) -> ManaCost {
        if a.exiled_card_x {
            let cards = self.w4copy4_imprinted((source, self.obj(source).zcc));
            let x: u32 = cards.iter().map(|&c| self.def_of(c).cost.mana_value()).sum();
            cost.generic = (cost.generic as u32 + x).min(255) as u8;
        }
        cost
    }

    fn w4copy5_lands(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&c| self.types_of(c).land && !self.phased_out_now(c))
            .collect()
    }

    /// Removes the offers of `p` to activate this lane's abilities that can't be paid for: too few lands
    /// to return, or no exiled card, without which {X} can't be paid.
    pub(super) fn w4copy5_abilities(&self, p: PlayerId, v: &mut Vec<Action>) {
        v.retain(|a| {
            let (Action::Activate(id, n) | Action::ActivateWith(id, n, _)) = *a else {
                return true;
            };
            if self.obj(id).face_down {
                return true;
            }
            let a = self.activated_of(id, n); // another card's too: a Food's with Hazel's Brewmaster
            (a.return_lands < 2 || self.w4copy5_lands(p).len() >= a.return_lands as usize)
                && (!a.exiled_card_x || !self.w4copy4_imprinted((id, self.obj(id).zcc)).is_empty())
        });
    }

    /// `p` activates ability `n` of `id`, returning the land `first`: if it takes more of them, asks for
    /// the others.
    pub(super) fn w4copy5_asks_lands(&mut self, p: PlayerId, id: ObjId, n: usize, first: ObjId) -> bool {
        let need = self.activated_of(id, n).return_lands;
        if need < 2 {
            return false;
        }
        let ask = Decision::PayWithObjects {
            source: id,
            cost: s16::ObjectsCost::Activate(n),
            chosen: vec![first],
            need,
        };
        self.ask(p, ask);
        true
    }

    /// For `Decision::PayWithObjects`: the lands `p` could still name; `None` for another cost.
    pub(super) fn w4copy5_cost_objects(
        &self,
        p: PlayerId,
        source: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        if self.activated_of(source, n).return_lands < 2 {
            return None;
        }
        let mut v = self.w4copy5_lands(p);
        v.retain(|c| !chosen.contains(c));
        Some(v)
    }

    /// The other lands go back to hand, after the mana was paid: they may have been tapped for it.
    pub(super) fn w4copy5_pay_lands(&mut self, id: ObjId, n: usize) {
        if self.activated_of(id, n).return_lands < 2 {
            return;
        }
        for c in std::mem::take(&mut self.s16.cost_extra) {
            if self.obj(c).zone == Zone::Battlefield {
                self.move_to(c, Zone::Hand);
            }
        }
    }

    // -------------------------------------------------------------------- the top of a library

    fn w4copy5_has(&self, p: PlayerId, what: impl Fn(&crate::card::W4cCopy5Ext) -> bool) -> bool {
        self.permanents(p).any(|x| {
            what(&self.def_of(x).gr_pc.w4c_copy5) && !self.lost_abilities(x) && !self.phased_out_now(x)
        })
    }

    /// The top card of `p`'s library, if they play with it revealed because of this lane's cards.
    pub fn w4copy5_revealed_top(&self, p: PlayerId) -> Option<ObjId> {
        let shown = self.w4copy5.on && self.w4copy5_has(p, |e| e.top_revealed);
        self.players[p].library.last().copied().filter(|_| shown)
    }

    /// Everyone's revealed top cards: all players know them.
    pub(super) fn w4copy5_revealed_tops(&self) -> Vec<ObjId> {
        let mut v = Vec::new();
        if self.w4copy5.on {
            v.extend(self.seats().filter_map(|q| self.w4copy5_revealed_top(q)));
        }
        v
    }

    /// The top card of `p`'s library, if `p` may cast instant and sorcery spells from there.
    fn w4copy5_castable_top(&self, p: PlayerId) -> Option<ObjId> {
        let may = self.w4copy5_has(p, |e| e.casts_top_instants_and_sorceries);
        self.players[p].library.last().copied().filter(|_| may)
    }

    /// `c`'s back face is an instant or sorcery its owner may cast from the top of their library.
    pub(super) fn w4copy5_top_back(&self, c: ObjId) -> bool {
        let o = self.obj(c);
        let d = &self.defs[o.def];
        o.zone == Zone::Library
            && d.modal_back
            && d.modes.is_empty()
            && d.back
                .as_ref()
                .is_some_and(|b| b.types.instant || b.types.sorcery)
            && self.w4copy5_castable_top(o.owner) == Some(c)
    }

    /// `p`'s casts from the top of their library that the usual offers for a card there leave out: the
    /// instant or sorcery half of an Adventure, Omen or split card, and a modal double-faced card's back.
    /// And one they'd have too many: the land on such a card's back isn't an instant or sorcery spell.
    pub(super) fn w4copy5_top_casts(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        let Some(c) = self.w4copy5_castable_top(p) else {
            return;
        };
        let d = self.def_of(c);
        if (d.types.instant || d.types.sorcery) && d.modal_back {
            let lands = self.permanents(p).any(|x| {
                let s = self.def_of(x);
                !self.lost_abilities(x)
                    && (s.lands_from_top || s.citadel || self.top_cards_after_a_spell(p, x))
            });
            if !lands {
                v.retain(|a| *a != Action::PlayLand(c));
            }
        }
        if self.cant_cast_now(p) || self.g9_cant_cast_noncreature(p) {
            return;
        }
        let timing = |instant: bool| {
            let flash_sd = |x: ObjId| self.def_of(x).flash_sorceries_and_dragons;
            sorcery_timing
                || instant
                || self.flash_all(p)
                || self.s13_sorcery_flash(p)
                || self.permanents(p).any(flash_sd)
        };
        if let Some(o) = &d.omen {
            let half = CastMode {
                mode: Some(OMEN_MODE),
                ..CastMode::default()
            };
            if !d.prepare.card
                && !d.aftermath
                && !d.zones.room
                && timing(o.instant)
                && self.trigger_can_target(&Game::casting(c, p), &o.spell)
                && self.mode_affordable(p, c, half)
                && !v.contains(&Action::CastOmen(c))
            {
                v.push(Action::CastOmen(c));
            }
        }
        if let Some(b) = d.back.as_ref().filter(|_| self.w4copy5_top_back(c)) {
            let target = b
                .spell
                .as_ref()
                .is_some_and(|a| self.trigger_can_target(&Game::casting(c, p), a));
            if target
                && b.cost.x == 0
                && timing(b.types.instant)
                && !(self.lppb.lock_seen && self.lppb_spell_locked_as(p, false))
                && self.can_pay_for(p, &b.cost, None, PayFor::Spell(c))
            {
                v.push(Action::CastModal(c, 1));
            }
        }
    }

    /// `card` is about to be cast.
    pub(super) fn w4copy5_casting(&mut self, card: ObjId) {
        self.w4copy5.from_library = (self.obj(card).zone == Zone::Library).then_some(card);
    }

    /// `item` was cast; it isn't on the stack yet.
    pub(super) fn w4copy5_spell_cast(&mut self, item: &StackItem) {
        if self.w4copy5.from_library.take() != Some(item.source) {
            return;
        }
        let (instant, sorcery, _) = self.w4c2_spell_kind(item);
        if !instant && !sorcery {
            return;
        }
        let p = item.controller;
        let mut hits = Vec::new();
        for x in self.permanents(p) {
            if self.lost_abilities(x) || self.phased_out_now(x) {
                continue;
            }
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W4cCopy5(W4cCopy5When::CastInstantOrSorceryFromLibrary) {
                    hits.push((x, n));
                }
            }
        }
        if hits.is_empty() {
            return;
        }
        let that = self.w4c2_note(item.clone(), 0);
        for (x, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(item.source),
                amount: that,
                source_zcc: Some(self.obj(x).zcc),
                ..Game::casting(x, p)
            });
        }
    }

    // ------------------------------------------------------------------- planeswalkers' abilities

    /// The top entry was just put onto the stack, before lanes C2 and copy2 see it.
    pub(super) fn w4copy5_pushed(&mut self) {
        let turn = self.turn;
        self.w4copy5.watching.retain(|w| w.turn == turn);
        let activated = self.w4c2_being_activated() || self.w4copy2_being_activated();
        if self.w4copy5.watching.is_empty() || !activated {
            return; // nobody watches, or it's a spell, a trigger or a copy
        }
        let Some(item) = self.items.last().cloned() else {
            return;
        };
        if !self.types_of(item.source).planeswalker {
            return;
        }
        let p = item.controller;
        let watching = self.w4copy5.watching.iter();
        let hits: Vec<ObjId> = watching
            .filter(|w| w.p == p && self.has_subtype(item.source, &w.walker_type))
            .map(|w| w.source)
            .collect();
        if hits.is_empty() {
            return;
        }
        let that = self.w4c2_note(item, 0);
        for source in hits {
            let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatAbility);
            self.w4copy2_lane_trigger(source, p, copy, that, 0);
        }
    }

    /// Every planeswalker type there is in this game's cards, those of `p`'s own planeswalkers first.
    fn w4copy5_walker_types(&self, p: PlayerId) -> Vec<String> {
        let walkers = self.permanents(p).filter(|&x| self.types_of(x).planeswalker);
        let mut v: Vec<String> = walkers.flat_map(|x| self.def_of(x).subtypes.clone()).collect();
        v.sort();
        let backs = self.defs.iter().filter_map(|d| d.back.as_deref());
        let mut all: Vec<String> = self
            .defs
            .iter()
            .chain(backs)
            .filter(|d| d.types.planeswalker)
            .flat_map(|d| d.subtypes.iter().cloned())
            .collect();
        all.sort();
        v.dedup();
        all.dedup();
        all.retain(|t| !v.contains(t));
        v.extend(all);
        v.truncate(255); // what an answer can name
        v
    }

    // -------------------------------------------------------------------------------- targets

    /// The cards exiled by such a spell that can be targets.
    pub(super) fn w4copy5_exiled_cards(&self) -> Vec<Target> {
        let cards = self.w4copy5.exiled.iter().map(|e| Target::Object(e.1));
        cards.filter(|&t| self.w4copy5_exiled_ok(t)).collect()
    }

    /// `t` is a creature card exiled by such a spell, still there.
    pub(super) fn w4copy5_exiled_ok(&self, t: Target) -> bool {
        let Target::Object(x) = t else {
            return false;
        };
        let (zone, zcc) = (self.obj(x).zone, self.obj(x).zcc);
        zone == Zone::Exile
            && self.def_of(x).types.creature
            && self.w4copy5.exiled.iter().any(|e| (e.1, e.2) == (x, zcc))
    }

    /// `x` was exiled by the spell `by`.
    pub(super) fn w4copy5_exiled_by(&self, by: ObjId, x: ObjId) -> bool {
        self.w4copy5.exiled.iter().any(|e| (e.0, e.1) == (by, x))
    }

    // -------------------------------------------------------------------------------- questions

    pub(super) fn w4copy5_answers(&self, p: PlayerId, why: &W4cCopy5Why) -> Vec<Action> {
        let picks = |v: Vec<ObjId>| v.into_iter().map(Action::Pick).collect::<Vec<_>>();
        match why {
            W4cCopy5Why::ImprintArtifact { .. } => {
                let mut v = picks(self.w4copy5_artifacts(p));
                v.push(Action::No);
                v
            }
            W4cCopy5Why::CreatureOf { of, .. } => picks(self.w4copy5_creatures(*of)),
            W4cCopy5Why::CreatureToCopy { chosen, .. } => picks(chosen.clone()),
            W4cCopy5Why::PlaneswalkerType { options, .. } => (0..options.len())
                .filter_map(|i| u8::try_from(i).ok())
                .map(Action::Mode)
                .collect(),
        }
    }

    pub(super) fn w4copy5_decided(&mut self, p: PlayerId, why: W4cCopy5Why, a: Action) {
        let item = self.resolving.as_ref().map(|r| r.item.clone());
        match (why, a, item) {
            (W4cCopy5Why::ImprintArtifact { with }, Action::Pick(c), _) => {
                self.move_to(c, Zone::Exile);
                self.w4copy4_note_imprint(with, c);
            }
            (
                W4cCopy5Why::CreatureOf {
                    of,
                    mut chosen,
                    rider,
                },
                Action::Pick(c),
                Some(item),
            ) => {
                chosen.push(c);
                self.w4copy5_choose_creatures(&item, Some(of), chosen, rider);
            }
            (W4cCopy5Why::CreatureToCopy { chosen, rider }, Action::Pick(c), _) => {
                self.w4copy5_copy_with_totals(p, &chosen, c, rider);
            }
            (W4cCopy5Why::PlaneswalkerType { source, options }, Action::Mode(i), _) => {
                if let Some(t) = options.get(i as usize) {
                    let watch = Watch {
                        p,
                        turn: self.turn,
                        source,
                        walker_type: t.clone(),
                    };
                    self.w4copy5.watching.push(watch);
                }
            }
            (
                W4cCopy5Why::ImprintArtifact { .. }
                | W4cCopy5Why::CreatureOf { .. }
                | W4cCopy5Why::CreatureToCopy { .. }
                | W4cCopy5Why::PlaneswalkerType { .. },
                _,
                _,
            ) => {}
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    // ---------------------------------------------------------------------------------- effects

    fn w4copy5_artifacts(&self, p: PlayerId) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.def_of(c).types.artifact).collect()
    }

    fn w4copy5_creatures(&self, q: PlayerId) -> Vec<ObjId> {
        self.creatures(q).filter(|&c| !self.phased_out_now(c)).collect()
    }

    /// "For each opponent, choose a creature that player controls", from the opponent after `after` on;
    /// then the token. A lone creature is no choice.
    fn w4copy5_choose_creatures(
        &mut self,
        item: &StackItem,
        after: Option<PlayerId>,
        mut chosen: Vec<ObjId>,
        rider: W3cRider,
    ) {
        let p = item.controller;
        let mut rest: Vec<PlayerId> = self.opponents(p).collect();
        rest.sort_by_key(|&q| self.turn_dist(p, q));
        if let Some(q) = after {
            rest.retain(|&r| self.turn_dist(p, r) > self.turn_dist(p, q));
        }
        for of in rest {
            let theirs = self.w4copy5_creatures(of);
            if theirs.len() > 1 {
                return self.ask(p, ask_why(W4cCopy5Why::CreatureOf { of, chosen, rider }));
            }
            chosen.extend(theirs);
        }
        if chosen.len() > 1 {
            self.ask(p, ask_why(W4cCopy5Why::CreatureToCopy { chosen, rider }));
        } else if let Some(&one) = chosen.first() {
            self.w4copy5_copy_with_totals(p, &chosen, one, rider);
        }
    }

    /// `p` creates a token that's a copy of `c`, except `rider` and with the total power and toughness of
    /// `chosen`.
    fn w4copy5_copy_with_totals(&mut self, p: PlayerId, chosen: &[ObjId], c: ObjId, rider: W3cRider) {
        let power: i32 = chosen.iter().map(|&x| self.power(x)).sum();
        let toughness: i32 = chosen.iter().map(|&x| self.toughness(x)).sum();
        self.last_created = self.w3cc_token_copies_sized(p, c, rider, (power, toughness));
    }

    pub(super) fn w4copy5_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCopy5Effect) {
        let p = item.controller;
        match e {
            W4cCopy5Effect::MayImprintArtifact => {
                if !self.w4copy5_artifacts(p).is_empty() {
                    let with = self.w4copy4_source(item);
                    self.ask(p, ask_why(W4cCopy5Why::ImprintArtifact { with }));
                }
            }
            W4cCopy5Effect::CopyExiledCard => {
                let cards = self.w4copy4_imprinted(self.w4copy4_source(item));
                let of = self.w4copy5_about(item, &cards);
                let all = vec![true; cards.len()];
                self.w3cc_effect(&of, &all, W3cCEffect::Tokens(W3cTokens::of(W3cObjs::Slots)));
            }
            W4cCopy5Effect::BasePowerToughnessX => {
                let src = item.source;
                if !self.still_same_source(item) || self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                let forever = TypeChange {
                    turn: u32::MAX,
                    ..TypeChange::default()
                };
                // It overwrites what the ability did before.
                self.obj_mut(src).type_changes.retain(|c| {
                    let rest = TypeChange {
                        zcc: 0,
                        base_pt: None,
                        ..*c
                    };
                    rest != forever
                });
                let x = item.x as i32;
                let change = TypeChange {
                    base_pt: Some((x, x)),
                    ..forever
                };
                self.add_type_change(src, change);
            }
            W4cCopy5Effect::NoteWhoCantSacrificeCreature => {
                let mut cant: Vec<PlayerId> = self.opponents(p).collect();
                cant.retain(|&q| !self.creatures(q).any(|c| !self.cant_be_sacrificed(c)));
                self.w4copy5.cant_sacrifice = cant;
            }
            W4cCopy5Effect::TheyLoseHalfTheirLife => {
                for q in std::mem::take(&mut self.w4copy5.cant_sacrifice) {
                    let life = self.players[q].life;
                    if life > 0 && !self.players[q].lost {
                        self.lose_life(q, (life + 1) / 2); // rounded up
                    }
                }
            }
            W4cCopy5Effect::ExileTargetsCastCopies => {
                let mut cards = Vec::new();
                for n in 0..item.targets.len() as u8 {
                    let Some(c) = Game::slot_object(item, legal, n) else {
                        continue;
                    };
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        cards.push(c);
                    }
                }
                let of = self.w4copy5_about(item, &cards);
                let all = vec![true; cards.len()];
                let copies = W3cCEffect::CastCopies {
                    of: W3cObjs::Slots,
                    caster: false,
                };
                self.w3cc_effect(&of, &all, copies);
                if !cards.is_empty() {
                    self.lppc.must_free_cast = true; // "cast the copies if able"
                }
            }
            W4cCopy5Effect::ExileOpponentsGraveyardsThen(n) => {
                let src = item.source;
                let mut exiled = std::mem::take(&mut self.w4copy5.exiled);
                exiled.retain(|e| {
                    let o = self.obj(e.1);
                    e.0 != src && o.zone == Zone::Exile && o.zcc == e.2
                });
                let before = exiled.len();
                for q in self.opponents(p).collect::<Vec<_>>() {
                    for c in self.players[q].graveyard.clone() {
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            exiled.push((src, c, self.obj(c).zcc));
                        }
                    }
                }
                let any = exiled.len() > before;
                self.w4copy5.exiled = exiled;
                if any {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(src, p)
                    });
                }
            }
            W4cCopy5Effect::CopyOneOfEachOpponents(rider) => {
                self.w4copy5_choose_creatures(item, None, Vec::new(), rider);
            }
            W4cCopy5Effect::ChoosePlaneswalkerType => {
                let options = self.w4copy5_walker_types(p);
                if !options.is_empty() {
                    let source = item.source;
                    self.ask(p, ask_why(W4cCopy5Why::PlaneswalkerType { source, options }));
                }
            }
        }
    }

    /// `item` with these cards as its targets, for lane C's effects.
    fn w4copy5_about(&self, item: &StackItem, cards: &[ObjId]) -> StackItem {
        let at = |&c: &ObjId| Chosen::Object(c, self.obj(c).zcc);
        StackItem {
            targets: cards.iter().map(at).collect(),
            ..item.clone()
        }
    }
}
