//! Lane P, Phenax mill (NL 65): the pieces its cards need. Reached only by these cards' scripts
//! (`Effect::LaneLpP`, `CardDef::lp_p`, the two `When::LpP*` triggers, the
//! `Filter::milled_artifact_or_creature_this_turn` flag, `Scale::PerCreatureCardInAllGraveyards`)
//! and the decision they ask, so no other card's behaviour depends on them.
//!
//! - Breach the Multiverse, Extract from Darkness: mill, then choose graveyard cards to put onto
//!   the battlefield under your control (`Decision::LpPGraveyardPick`).
//! - Body Double: enters as a copy of a creature card in a graveyard (`Decision::EnterAsCopy`,
//!   answered by the clone path every clone uses).
//! - Duskmantle Guildmage's turn-long drain and Lazav, Dimir Mastermind's copy trigger: fired by
//!   `lpp_card_to_graveyard` as a card goes to a graveyard. Their abilities go on the stack as
//!   this module's own triggers (`lpp_push_trigger`): a trigger snapshot under a trigger number no
//!   card uses, so they resolve as written even when their source is a copy of something else.
//! - Charix's targeting tax, Captain N'ghathrod's Horror trigger, Deepmuck Desperado's
//!   once-each-turn crime trigger, Diluvian Primordial's free cast from a graveyard (exiled as it
//!   leaves the stack, through The Great Work's `any_graveyard_casts`).

use super::*;
use crate::effect::LpPEffect;

/// The first trigger number this module's own triggers use: far past any card's triggers.
const OWN_TRIGGERS: usize = 1 << 24;

/// Lane P's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpPState {
    /// Duskmantle Guildmage's "this turn" drains: (its source, the player who activated it, the turn).
    pub drains: Vec<(ObjId, PlayerId, u32)>,
    /// Cards Diluvian Primordial lets its controller cast free: (card, its zcc in the graveyard).
    pub exile_casts: Vec<(ObjId, u32)>,
    /// The next own-trigger number (`OWN_TRIGGERS` plus this).
    pub next_trigger: usize,
}

impl Game {
    pub(super) fn lpp_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpPEffect::BreachTheMultiverse => {
                for q in std::iter::once(p).chain(self.opponents(p)) {
                    self.lpp_mill(q, 10);
                }
                self.lpp_graveyard_pick_next(p, Some(p), Vec::new(), true);
                // The second player's graveyard is asked once the first is answered.
            }
            LpPEffect::ExtractFromDarkness => {
                for q in std::iter::once(p).chain(self.opponents(p)) {
                    self.lpp_mill(q, 2);
                }
                if !self.lpp_graveyard_options(None, false).is_empty() {
                    self.ask(
                        p,
                        Decision::LpPGraveyardPick {
                            from: None,
                            next: None,
                            chosen: Vec::new(),
                            breach: false,
                        },
                    );
                }
            }
            LpPEffect::MillHalfLibraryRoundedUp(who) => {
                for q in self.players_for(item, legal, who) {
                    let n = self.players[q].library.len().div_ceil(2);
                    self.lpp_mill(q, n);
                }
            }
            LpPEffect::PlusXMinusXPerIsland => {
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                let x = self
                    .permanents(p)
                    .filter(|&l| self.has_subtype(l, "Island"))
                    .count() as i32;
                let zcc = self.obj(src).zcc;
                self.until_eot.push(Modifier {
                    obj: src,
                    zcc,
                    power: x,
                    toughness: -x,
                    keywords: Keywords::NONE,
                    dies: None,
                });
            }
            LpPEffect::OpponentMillsAmount => {
                let n = item.amount.max(0) as usize;
                self.lpp_mill(self.damaged_player(item), n); // "that player": the one it hit
            }
            LpPEffect::IfTappedExileSlotAndUntap(slot) => {
                if self.obj(src).zone != Zone::Battlefield || !self.obj(src).tapped {
                    return;
                }
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.move_to(c, Zone::Exile);
                }
                self.untap_by_effect(src);
            }
            LpPEffect::ExileSlotBecomeCopy(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let of = self.obj(c).def;
                self.move_to(c, Zone::Exile);
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                self.become_copy(src, of);
                self.obj_mut(src).copy_exceptions = true; // it keeps "this ability"
            }
            LpPEffect::CardsToOpponentsGraveyardDrainThisTurn => {
                let turn = self.turn;
                self.lpp.drains.retain(|e| e.2 == turn);
                self.lpp.drains.push((src, p, turn));
            }
            LpPEffect::MayCastSlotFreeExiledAfter(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                let zcc = self.obj(c).zcc;
                self.lpp.exile_casts.push((c, zcc));
                self.obj_mut(c).cast_free = true;
                self.free_casts.push(c);
                self.free_caster = p;
                self.free_casts_one = true; // "up to one", and it may stay in the graveyard
            }
            LpPEffect::LazavBecomesCopy => {
                let Some(card) = item.extra else {
                    return;
                };
                if self.obj(src).zone != Zone::Battlefield || !self.def_of(card).types.creature {
                    return;
                }
                let of = self.obj(card).def;
                self.become_copy(src, of);
                // Its own card's exceptions: the name and legendary (`copy_keeps_name`), and
                // hexproof for as long as it's on the battlefield.
                let o = self.obj_mut(src);
                o.copy_exceptions = true;
                o.granted = o.granted.with(Keywords::HEXPROOF);
            }
        }
    }

    /// `q` mills `n` cards (CR 701.13), through [`Game::mill`] (game/lp_mill.rs).
    fn lpp_mill(&mut self, q: PlayerId, n: usize) {
        self.mill(q, n);
    }

    /// The cards `Decision::LpPGraveyardPick` offers: in `from`'s graveyard (`None`: every
    /// graveyard, yours first), creature cards, or with `breach` creature or planeswalker cards.
    pub(super) fn lpp_graveyard_options(&self, from: Option<PlayerId>, breach: bool) -> Vec<ObjId> {
        let me = self.active;
        let players = match from {
            Some(q) => vec![q],
            None => std::iter::once(me).chain(self.opponents(me)).collect(),
        };
        players
            .into_iter()
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| {
                let t = self.types_of(c);
                t.creature || (breach && t.planeswalker)
            })
            .collect()
    }

    /// The next graveyard choice for `p` (Breach the Multiverse: `from`'s graveyard, then the
    /// other player's), skipping a graveyard with nothing to choose; once none is left, the
    /// `chosen` cards enter.
    fn lpp_graveyard_pick_from(
        &mut self,
        p: PlayerId,
        from: Option<PlayerId>,
        chosen: Vec<ObjId>,
        breach: bool,
    ) {
        let mut from = from;
        while let Some(q) = from {
            // Each graveyard in turn order, from `p`'s.
            let next = Some(self.next_seat(q)).filter(|&n| n != p);
            if !self.lpp_graveyard_options(Some(q), breach).is_empty() {
                self.ask(
                    p,
                    Decision::LpPGraveyardPick {
                        from: Some(q),
                        next,
                        chosen,
                        breach,
                    },
                );
                return;
            }
            from = next;
        }
        self.lpp_graveyard_picks_enter(p, chosen, breach);
    }

    /// After a `Decision::LpPGraveyardPick` (or to start one): ask about `next`'s graveyard, or
    /// put the `chosen` cards onto the battlefield.
    pub(super) fn lpp_graveyard_pick_next(
        &mut self,
        p: PlayerId,
        next: Option<PlayerId>,
        chosen: Vec<ObjId>,
        breach: bool,
    ) {
        self.lpp_graveyard_pick_from(p, next, chosen, breach);
    }

    /// The chosen cards (still in a graveyard) enter together under `p`'s control; with `breach`,
    /// then each creature `p` controls becomes a Phyrexian in addition to its other types.
    fn lpp_graveyard_picks_enter(&mut self, p: PlayerId, chosen: Vec<ObjId>, breach: bool) {
        let mut entered = Vec::new();
        let artifacts = self.w4g5_picks_are_artifacts(); // game/w4c_gaps5.rs
        for c in chosen {
            if self.obj(c).zone == Zone::Graveyard {
                if artifacts {
                    self.w4g5_enters_as_artifact(c, p);
                } else {
                    self.move_to_under(c, p);
                }
                if self.obj(c).zone == Zone::Battlefield {
                    entered.push(c);
                }
            }
        }
        if entered.len() > 1 {
            self.entered_together(&entered);
        }
        if breach {
            for c in self.creatures(p).collect::<Vec<_>>() {
                let o = self.obj_mut(c);
                if !o.extra_subtypes.contains(&"Phyrexian") {
                    o.extra_subtypes.push("Phyrexian");
                }
            }
        }
    }

    /// The number of creature cards in all graveyards.
    pub(super) fn lpp_creature_cards_in_graveyards(&self) -> usize {
        self.lpp_creature_cards_in_graveyards_list().len()
    }

    /// The creature cards in all graveyards, the active player's first.
    pub(super) fn lpp_creature_cards_in_graveyards_list(&self) -> Vec<ObjId> {
        let me = self.active;
        std::iter::once(me)
            .chain(self.opponents(me))
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| self.def_of(c).types.creature)
            .collect()
    }

    /// Body Double resolved onto the battlefield: ask which creature card in a graveyard it copies
    /// (or `No`) when there is one.
    pub(super) fn lpp_body_double_asks(&self, card: ObjId) -> bool {
        self.def_of(card).lp_p.enters_as_copy_of_graveyard_creature
            && self.obj(card).zone == Zone::Battlefield
            && !self.lpp_creature_cards_in_graveyards_list().is_empty()
    }

    /// Captain N'ghathrod's target: an artifact or creature card put into its graveyard from its
    /// owner's library this turn (and not moved since).
    pub(super) fn lpp_milled_artifact_or_creature(&self, c: ObjId) -> bool {
        let o = self.obj(c);
        let t = self.def_of(c).types;
        o.zone == Zone::Graveyard
            && o.graveyard_turn == self.turn
            && o.milled_turn == self.turn
            && !o.graveyard_from_battlefield
            && (t.artifact || t.creature)
    }

    /// Charix: the extra generic mana a spell `p` casts pays, {N} for each targeted permanent an
    /// opponent of `p` controls with `LpPExt::targeted_tax` N.
    pub(super) fn lpp_targeted_tax(&self, p: PlayerId, targets: &[Chosen]) -> u8 {
        let mut tax: u32 = 0;
        for t in targets {
            if let &Chosen::Object(x, _) = t {
                let o = self.obj(x);
                if o.zone == Zone::Battlefield && o.controller != p && !self.lost_abilities(x) {
                    tax += self.def_of(x).lp_p.targeted_tax as u32;
                }
            }
        }
        tax.min(255) as u8
    }

    /// Pushes one of this module's own triggers: `ability` from `source`, controlled by
    /// `controller`, with `extra`, resolving as written whatever `source` is by then.
    fn lpp_push_trigger(
        &mut self,
        source: ObjId,
        controller: PlayerId,
        ability: Ability,
        extra: Option<ObjId>,
    ) {
        let n = OWN_TRIGGERS + self.lpp.next_trigger;
        self.lpp.next_trigger += 1;
        let zcc = self.obj(source).zcc;
        self.trigger_snapshots.push((source, zcc, n, ability));
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra,
            source_zcc: Some(zcc),
            ..Game::casting(source, controller)
        });
    }

    /// A card (not a token) was just put into its owner's graveyard from anywhere else: Duskmantle
    /// Guildmage's drains this turn, and Lazav's trigger for a creature card.
    pub(super) fn lpp_card_to_graveyard(&mut self, card: ObjId) {
        let owner = self.obj(card).owner;
        let turn = self.turn;
        let drains: Vec<(ObjId, PlayerId)> = self
            .lpp
            .drains
            .iter()
            .filter(|e| e.2 == turn && e.1 != owner)
            .map(|e| (e.0, e.1))
            .collect();
        for (source, controller) in drains {
            // "that player loses 1 life": the card's owner (1v1: the drain's controller's
            // opponent, as `EachOpponent`).
            let who = if self.n_players() > 2 {
                Who::Seat(owner as u8)
            } else {
                Who::EachOpponent
            };
            let lose = Effect::LoseLife { who, n: 1 };
            self.lpp_push_trigger(source, controller, Ability::new(vec![], vec![lose]), None);
        }
        if !self.def_of(card).types.creature {
            return;
        }
        let lazavs: Vec<ObjId> = self
            .opponents_permanents(owner)
            .filter(|&x| {
                let o = self.obj(x);
                self.defs[o.printed_def.unwrap_or(o.def)].lp_p.lazav && !self.lost_abilities(x)
            })
            .collect();
        for x in lazavs {
            let ability = Ability::new(vec![], vec![Effect::LaneLpP(LpPEffect::LazavBecomesCopy)]).optional();
            let them = self.obj(x).controller;
            self.lpp_push_trigger(x, them, ability, Some(card));
        }
    }

    /// Deepmuck Desperado: `p` committed a crime; its trigger, once each turn.
    pub(super) fn lpp_crime(&mut self, p: PlayerId) {
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::LpPYouCommitCrimeOnceEachTurn && self.first_trigger_this_turn(x, n) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// Captain N'ghathrod: creature `a` dealt `amount` combat damage to a player; its controller's
    /// "Whenever a [subtype] you control deals combat damage to a player" triggers, the damage as
    /// the amount.
    pub(super) fn lpp_combat_damage_to_player(&mut self, a: ObjId, amount: i32) {
        let p = self.obj(a).controller;
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::LpPYourSubtypeDealsCombatDamageToPlayer(sub) = w {
                    if self.has_subtype(a, sub) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            amount,
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// Diluvian Primordial: whether `card`, about to be cast, is one of its free casts (still the
    /// same card in the graveyard, cast free), so the spell is exiled as it leaves the stack.
    pub(super) fn lpp_cast_exiles(&mut self, card: ObjId) -> bool {
        let o = self.obj(card);
        let key = (card, o.zcc);
        let hit = o.zone == Zone::Graveyard && o.cast_free && self.lpp.exile_casts.contains(&key);
        self.lpp.exile_casts.retain(|&e| e != key);
        hit
    }
}
