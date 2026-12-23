//! Push 4 core, lane looks2: what goes with a look at the top cards (game/w4c_p4.rs, which does the
//! looking): a choice, a cost or a number before it, or what happens after it
//! ([`Effect::LaneW4cLooks2`]).
//!
//! # Rules
//! - "You may sacrifice a creature. If you do, ..." and "Sacrifice X Zombies": the player picks which,
//!   as the ability resolves. With fewer than X, all of them (CR 609.3).
//! - A creature sacrificed or a source that's gone is read as it last existed (CR 608.2h).
//! - Selective Adaptation (ruling of 2020-04-17: with more than one of the listed keywords, you pick
//!   which one the card is chosen for): there's no "may", so as many keywords get a card of their own as
//!   any way of picking them allows.
//!
//! Hooks in game.rs run only in a game with a card that needs them ([`W4cLooks2State::on`]), or while
//! one of this lane's effects is waiting for an answer.

use super::*;
use w4c_p4::W4cP4Match;

/// Lane looks2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLooks2Effect {
    /// "You may sacrifice a creature. If you do, ...": the rest happens only then. Its mana value is
    /// `W4cP4Count::SacrificedManaValue`.
    MaySacrificeCreature,
    /// Sacrifice X permanents with this subtype, X the spell's or ability's. How many were is
    /// `W4cP4Count::SacrificedX`.
    SacrificeX(&'static str),
    /// "Sacrifice it. If you do, ...": the rest happens only then.
    SacrificeSourceOrStop,
    /// "Choose a creature type", asked as this resolves ([`W4cP4Match::ChosenType`]).
    ChooseCreatureType,
    /// "Shares a creature type with that creature", the triggering one:
    /// [`W4cP4Match::SharesTypeWithSacrificed`] then compares with it.
    NoteTypesOfAttacker,
    /// The source deals damage to you equal to the number of cards the look just before saw.
    DamageYouPerCardSeen,
    /// "If that creature is a [this subtype], it deals damage equal to its power to each opponent":
    /// what the look just before put onto the battlefield.
    IfTakenIsItHitsEachOpponent(&'static str),
    /// "Reveal the top card of your library. If it's a creature card, you gain life equal to that
    /// card's toughness, lose life equal to its power, then put it into your hand."
    TopCreatureLifeThenHand,
    /// "Each opponent reveals the top card of their library. If any of those cards shares a card type
    /// with that spell, copy that spell, you may choose new targets for the copy, and each opponent
    /// draws a card. Otherwise, you draw a card." (`W4cC2When::YouCastManaValueAtLeast`)
    CopyThatSpellIfATopCardSharesItsType,
}

/// Permanents being picked for `SacrificeX`.
#[derive(Clone, Debug)]
struct Sacrificing {
    source: ObjId,
    left: usize,
    picked: Vec<ObjId>,
    cards: Vec<ObjId>,
}

/// Lane looks2's state, in [`super::w4c_p4::W4cP4State`].
#[derive(Clone, Debug, Default)]
pub struct W4cLooks2State {
    /// Some object in the game has been a card with this lane's `When`. Never cleared.
    pub on: bool,
    pub sacrificed_mana_value: i32,
    pub sacrificed: i32,
    sacrificing: Option<Sacrificing>,
    /// The source `ChooseCreatureType` asked for, and what was chosen.
    pub choosing: Option<ObjId>,
    pub chosen_type: Option<String>,
    /// `W4cP4To::Choose`: the chosen cards still to go somewhere, and the others.
    pub chosen: Vec<ObjId>,
    pub dealt_with: Vec<ObjId>,
    /// How many cards the last look saw.
    pub seen: usize,
    /// Attackers that left with a trigger about them waiting (`NoteTypesOfAttacker`).
    left: Vec<LeftAttacker>,
}

/// An attacker as it last existed on the battlefield (CR 608.2h).
#[derive(Clone, Debug)]
struct LeftAttacker {
    id: ObjId,
    /// Its zone-change count there, and the turn.
    zcc: u32,
    turn: u32,
    /// The waiting trigger's controller, and what `w4p4_sharing_with` gave for them.
    p: PlayerId,
    sharing: Vec<(PlayerId, usize)>,
}

impl Game {
    pub(super) fn w4c_looks2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cLooks2Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cLooks2Effect::MaySacrificeCreature => {
                self.w4p4.looks2.sacrificed_mana_value = 0;
                let mine: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| !self.cant_be_sacrificed(c))
                    .collect();
                self.w4p4_may_sacrifice(item, mine);
            }
            W4cLooks2Effect::SacrificeX(sub) => {
                self.w4p4.looks2.sacrificed = 0;
                self.w4p4.looks2.sacrificing = None;
                let cards: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.has_subtype(c, sub) && !self.cant_be_sacrificed(c))
                    .collect();
                let left = cards.len().min(item.x as usize);
                self.w4p4.looks2.sacrificing = Some(Sacrificing {
                    source: src,
                    left,
                    picked: Vec::new(),
                    cards,
                });
                self.w4c_looks2_sacrifice_step(p);
            }
            W4cLooks2Effect::SacrificeSourceOrStop => {
                let there = self.obj(src).zone == Zone::Battlefield
                    && self.still_same_source(item)
                    && self.obj(src).controller == p
                    && !self.cant_be_sacrificed(src);
                if there {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                } else {
                    self.w4p4_stop();
                }
            }
            W4cLooks2Effect::ChooseCreatureType => {
                self.w4p4.looks2.chosen_type = None;
                let options = self.creature_types_known_to(p);
                if !options.is_empty() {
                    self.w4p4.looks2.choosing = Some(src);
                    self.ask(p, Decision::ChooseCreatureType { card: src, options });
                }
            }
            W4cLooks2Effect::NoteTypesOfAttacker => {
                if let Some(c) = item.extra {
                    let was = |l: &&LeftAttacker| (l.id, l.zcc as i32, l.p) == (c, item.amount, p);
                    match self.w4p4.looks2.left.iter().find(was) {
                        Some(l) => self.w4p4.sharing = l.sharing.clone(), // CR 608.2h
                        None => self.w4p4_note_sharing(p, c),
                    }
                }
            }
            W4cLooks2Effect::DamageYouPerCardSeen => {
                let n = self.w4p4.looks2.seen as i32;
                if n > 0 {
                    self.deal_damage(src, Target::Player(p), n);
                }
            }
            W4cLooks2Effect::IfTakenIsItHitsEachOpponent(sub) => {
                for c in self.w4p4_last_taken() {
                    if self.obj(c).zone != Zone::Battlefield || !self.has_subtype(c, sub) {
                        continue;
                    }
                    let power = self.power(c);
                    if power > 0 {
                        for q in self.opponents(p) {
                            self.deal_damage(c, Target::Player(q), power);
                        }
                    }
                }
            }
            W4cLooks2Effect::TopCreatureLifeThenHand => {
                let top = self.players[p].library.last().copied();
                let Some(c) = top.filter(|&c| self.def_of(c).types.creature) else {
                    return;
                };
                // With what its own abilities say (CR 604.3), each read as it's used (CR 608.2c, 608.2h):
                // Serra Avatar's power is the life total after the gain. No ruling on that was found.
                let toughness = self.toughness(c);
                if toughness > 0 {
                    self.gain_life(p, toughness);
                }
                let power = self.power(c);
                if power > 0 {
                    self.lose_life(p, power);
                }
                if self.obj(c).zone == Zone::Library {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cLooks2Effect::CopyThatSpellIfATopCardSharesItsType => {
                // Lane c2: the spell as it is, or as it last was if it has left the stack.
                let Some(spell) = self.w4c2_that(item.amount) else {
                    return;
                };
                let (instant, sorcery, permanent) = self.w4c2_spell_kind(&spell);
                let whole = self.types_of(spell.source);
                if permanent || whole.instant == instant && whole.sorcery == sorcery {
                    let kindred = self.def_of(spell.source).lp_pa.kindred;
                    self.w4c_reveal_note_types(whole, kindred);
                } else {
                    // An Adventure or Omen half: only what that half is.
                    let half = Types {
                        instant,
                        sorcery,
                        ..Types::default()
                    };
                    self.w4c_reveal_note_types(half, false);
                }
                let tops: Vec<ObjId> = self
                    .opponents(p)
                    .into_iter()
                    .filter_map(|q| self.players[q].library.last().copied())
                    .collect();
                let who = if tops.iter().any(|&c| self.w4c_reveal_shares_card_type(c)) {
                    self.w4c2_copy_spell(p, &spell, None);
                    Who::EachOpponent
                } else {
                    Who::You
                };
                self.run_effect(item, legal, Effect::Draw { who, n: 1 });
            }
        }
    }

    // ---- "sacrifice X" ----

    /// Asks for the next one, or sacrifices them once no choice is left.
    fn w4c_looks2_sacrifice_step(&mut self, p: PlayerId) {
        let Some(mut s) = self.w4p4.looks2.sacrificing.take() else {
            return;
        };
        if s.left > 0 && s.left < s.cards.len() {
            let cards = s.cards.clone();
            self.w4p4.looks2.sacrificing = Some(s);
            return self.ask(p, Decision::SacrificeOneOf { cards });
        }
        if s.left > 0 {
            s.picked.append(&mut s.cards); // all of them
        }
        for c in s.picked {
            if self.obj(c).zone == Zone::Battlefield {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
                self.w4p4.looks2.sacrificed += 1;
            }
        }
    }

    /// Whether `Decision::SacrificeOneOf` is this lane's.
    pub(super) fn w4c_looks2_sacrificing(&self) -> bool {
        // Checked against what's resolving, as `w4p4_sacrificing`.
        self.w4p4.looks2.sacrificing.as_ref().is_some_and(|s| {
            let r = self.resolving.as_ref();
            r.is_some_and(|r| r.item.source == s.source)
        })
    }

    pub(super) fn w4c_looks2_sacrifice_picked(&mut self, p: PlayerId, a: Action) {
        if let (Some(s), Action::Pick(c)) = (self.w4p4.looks2.sacrificing.as_mut(), a) {
            s.cards.retain(|&x| x != c);
            s.picked.push(c);
            s.left = s.left.saturating_sub(1);
        }
        self.w4c_looks2_sacrifice_step(p);
    }

    /// `c` is about to be sacrificed for `MaySacrificeCreature`.
    pub(super) fn w4c_looks2_note_mana_value(&mut self, c: ObjId) {
        // A creature on the battlefield: its X is 0 (CR 202.3e).
        self.w4p4.looks2.sacrificed_mana_value = self.w4c_looks2_cost(c).mana_value() as i32;
    }

    /// The mana cost of `id`, a spell's cast in another way aside: none for an eternalized token, and only
    /// the alternative one for a prototyped permanent (CR 719.3b).
    pub(super) fn w4c_looks2_cost(&self, id: ObjId) -> ManaCost {
        let (o, d) = (self.obj(id), self.def_of(id));
        match d.mana_ext.prototype {
            _ if o.eternalized => ManaCost::default(),
            Some(p) if o.prototyped && o.zone == Zone::Battlefield => p.0,
            _ => d.cost,
        }
    }

    // ---- the look's matches and choices ----

    /// The answer to `ChooseCreatureType`. False if the question was another card's.
    pub(super) fn w4c_looks2_type_chosen(&mut self, card: ObjId, t: &str) -> bool {
        let asked = self.w4p4.looks2.choosing.take() == Some(card);
        let mine = asked && self.resolving.as_ref().is_some_and(|r| r.item.source == card);
        if mine {
            self.w4p4.looks2.chosen_type = Some(t.to_string());
        }
        mine
    }

    /// [`W4cP4Match::Keyword`]: printed on the card, or (hexproof) as "hexproof from [quality]".
    pub(super) fn w4c_looks2_has_keyword(&self, c: ObjId, k: Keywords) -> bool {
        let d = self.def_of(c);
        let from = d.hexproof_from_instants || d.gr_pc.hexproof_from_abilities;
        d.keywords.has(k) || (k == Keywords::HEXPROOF && from)
    }

    /// `W4cP4HowMany::OneForEachMust`: the most of `kinds` that different cards of `offer` can fill.
    /// Any cards that can each fill a different one are part of some such largest choice (they're the
    /// independent sets of a transversal matroid), so adding cards one by one finds the number, and a
    /// player picking one by one can't lose a kind.
    pub(super) fn w4c_looks2_most_filled(
        &self,
        item: &StackItem,
        offer: &[ObjId],
        kinds: &[W4cP4Match],
    ) -> usize {
        let mut some: Vec<ObjId> = Vec::new();
        for &c in offer {
            some.push(c);
            if !self.w4p4_one_for_each(item, &some, kinds, 0) {
                some.pop();
            }
        }
        some.len()
    }

    pub(super) fn w4c_looks2_look_begins(&mut self) {
        self.w4p4.looks2.chosen.clear();
        self.w4p4.looks2.dealt_with.clear();
        self.w4p4.looks2.seen = 0;
    }

    /// These of the chosen cards are about to go where a later take puts them.
    pub(super) fn w4c_looks2_dealt_with(&mut self, cards: &[ObjId]) {
        let s = &mut self.w4p4.looks2;
        for &c in cards {
            if s.chosen.contains(&c) {
                s.chosen.retain(|&x| x != c);
                s.dealt_with.push(c);
            }
        }
    }

    // ---- hooks ----

    /// An object is now card `def`: turns the attack hook on for a card that needs it.
    pub(super) fn w4c_looks2_note_def(&mut self, def: usize) {
        let needs = |d: &crate::card::CardDef| {
            let mut whens = d.triggers.iter().map(|t| t.when);
            whens.any(|w| matches!(w, When::W4cLooks2EquippedAttacks))
        };
        let d = &self.defs[def];
        self.w4p4.looks2.on |= needs(d) || d.back.as_deref().is_some_and(needs);
    }

    /// `c` is about to leave the battlefield: what a waiting trigger about it as an attacker needs.
    pub(super) fn w4c_looks2_leaving(&mut self, c: ObjId) {
        let (zcc, turn) = (self.obj(c).zcc, self.turn);
        let mut who: Vec<PlayerId> = Vec::new();
        for t in self.items.iter().chain(&self.triggered) {
            let about = t.extra == Some(c) && t.amount == zcc as i32;
            if about && matches!(t.kind, StackKind::Trigger(_)) && !who.contains(&t.controller) {
                who.push(t.controller);
            }
        }
        for p in who {
            let sharing = self.w4p4_sharing_with(p, c);
            let left = &mut self.w4p4.looks2.left;
            left.retain(|l| l.turn == turn); // no trigger waits longer
            left.push(LeftAttacker {
                id: c,
                zcc,
                turn,
                p,
                sharing,
            });
        }
    }

    /// Creature `c` was declared as an attacker. The triggers' amount is its zone-change count.
    pub(super) fn w4c_looks2_attacks(&mut self, c: ObjId) {
        let host = Some((c, self.obj(c).zcc));
        for e in self.battlefield.clone() {
            if self.obj(e).attached_to != host || self.lost_abilities(e) {
                continue;
            }
            let whens: Vec<When> = self.def_of(e).triggers.iter().map(|t| t.when).collect();
            for (n, when) in whens.into_iter().enumerate() {
                if when == When::W4cLooks2EquippedAttacks {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(c),
                        amount: self.obj(c).zcc as i32,
                        source_zcc: Some(self.obj(e).zcc),
                        ..Game::casting(e, self.obj(e).controller)
                    });
                }
            }
        }
    }
}
