//! Push 5 core, lane copy: copy pieces that parked cards asked for. Nothing here is read by a card
//! that doesn't opt in, so no existing card or game changes; every choice is the player's, through
//! decisions that already exist. Most copy text needs nothing new: core lane C (game/w3c_c.rs)
//! already makes token copies and "becomes a copy" with any exception (`W3cRider`), and enters as a
//! copy (`W3cEnter`); the cards in src/scripts/w5_copy.rs use it directly.
//!
//! - **Ability targets** ([`Filter::w5c_copy`], with `abilities` and `lppc_ability_you_control`):
//!   "target activated or triggered ability you control from a creature source" / "from a colorless
//!   source" (the source's current or last known characteristics, CR 113.7a). Checked as the target
//!   is chosen and again on resolution (`Game::filter_extras_ok`).
//! - **Copy an ability `n` times** ([`W5cCopyEffect::CopyTargetAbility`]): the targeted ability, if
//!   you control it, copied `n` times; its controller may choose new targets for each copy (CR
//!   707.10c, `Game::pending_copies`).
//! - **Gravestorm** (CR 702.69, [`W5cCopyExt::gravestorm`] and [`W5cCopyEffect::Gravestorm`]): "When
//!   you cast this spell, copy it for each permanent put into a graveyard from the battlefield this
//!   turn." The count is every permanent (tokens too) that went from the battlefield to a graveyard
//!   this turn, taken as the trigger resolves. It's kept from the start of the game whenever a card
//!   with gravestorm is in it (`W5cCopyState::on`).
//! - **Populate with a rider** ([`W5cCopyEffect::PopulateHasteSacrificeAtEnd`]): populate (the
//!   player picks the token, `Decision::Populate`), then the token created this way gains haste and
//!   is sacrificed at the beginning of the next end step.
//! - **"You may exile a [card] from your graveyard. If you do, ... a copy of that card"**
//!   ([`W5cCopyEffect::SnapshotGraveyard`], then `Effect::MayExileFromGraveyard`, then
//!   [`W5cCopyEffect::FoundExiledFromGraveyard`]): the card the player exiled becomes lane C's
//!   `W3cObjs::Found`, for its token copies.
//! - **"Whenever you cycle a card"** ([`W5cCopyWhen::YouCycle`]) and **"Whenever this creature
//!   evolves"** ([`W5cCopyWhen::Evolves`]).
//! - **Enters with counters equal to the mana spent to cast it**
//!   ([`W5cCopyExt::enters_with_mana_spent`]).
//! - **Blocking token copies** ([`W5cCopyExt::cast_only_during_declare_blockers`] and
//!   [`W5cCopyEffect::TokensBlockingYourAttackers`]): Mirror Match. The tokens are put onto the
//!   battlefield blocking (they never "block", so no block trigger), each the copy's controller's.
//! - **Reveal until a creature card and become a copy of it** until end of turn
//!   ([`W5cCopyEffect::RevealUntilCreatureBecomeCopyEot`]); the revealed cards go to the bottom in
//!   a random order.
//! - **"The next instant or sorcery spell you cast this turn has storm"**
//!   ([`W5cCopyEffect::NextInstantSorceryHasStorm`]): kept per player for this turn and used up by
//!   that player's next instant or sorcery spell (a copy isn't cast).
//! - **Goaded for the rest of the game** ([`W5cCopyEffect::GoadLastCreatedForever`]): the tokens
//!   just created (by a lane C copy) are goaded by you for the rest of the game.

use super::*;
use crate::effect::W3cUntil;

/// One more check on a target ([`Filter::w5c_copy`]). With `abilities`: about the ability's source.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cCopyOnly {
    /// No check (every existing filter).
    #[default]
    None,
    /// An ability whose source is (or last was) a creature.
    AbilityFromCreatureSource,
    /// An ability whose source is (or last was) colorless.
    AbilityFromColorlessSource,
}

/// The lane's text on a card (`LpPbExt::w5c_copy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cCopyExt {
    /// Gravestorm: the game counts permanents put into a graveyard from the battlefield each turn.
    pub gravestorm: bool,
    /// "This creature enters with a number of +1/+1 counters on it equal to the amount of mana spent
    /// to cast it." (only as the spell it was cast as resolves; `Object::mana_spent`)
    pub enters_with_mana_spent: bool,
    /// "Cast this spell only during the declare blockers step." (any player's turn)
    pub cast_only_during_declare_blockers: bool,
}

impl W5cCopyExt {
    fn any(&self) -> bool {
        self.gravestorm || self.enters_with_mana_spent || self.cast_only_during_declare_blockers
    }
}

/// The lane's triggers ([`When::LaneW5cCopy`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCopyWhen {
    /// "Whenever you cycle a card" (cycling and typecycling, `W3cDAbilityCost::is_cycling`; not
    /// channel or other discard abilities): every permanent of the cycling player with it.
    YouCycle,
    /// "Whenever this creature evolves" (CR 702.100d): its evolve ability put a +1/+1 counter on it.
    Evolves,
}

/// The lane's effects ([`Effect::LaneW5cCopy`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCopyEffect {
    /// Copy the ability targeted in `slot` (as its source, `Filter::abilities`) `times` times, if you
    /// control it; you may choose new targets for each copy.
    CopyTargetAbility { slot: u8, times: u8 },
    /// Gravestorm's trigger: copy the source spell (as it was cast) once for each permanent put into
    /// a graveyard from the battlefield this turn; you may choose new targets for each copy.
    Gravestorm,
    /// Populate; the token created this way gains haste, and is sacrificed at the beginning of the
    /// next end step.
    PopulateHasteSacrificeAtEnd,
    /// The rest of `PopulateHasteSacrificeAtEnd` once the player has picked the token.
    HasteSacrificeLastCreated,
    /// The tokens just created are goaded (by you) for the rest of the game.
    GoadLastCreatedForever,
    /// Note the cards in your graveyard, for `FoundExiledFromGraveyard`.
    SnapshotGraveyard,
    /// The cards noted by `SnapshotGraveyard` that are in exile now (exiled by the effects between)
    /// are lane C's `W3cObjs::Found` for the rest of this resolution.
    FoundExiledFromGraveyard,
    /// "For each creature attacking you or a planeswalker you control, create a token that's a copy
    /// of that creature and that's blocking that creature. Exile those tokens at end of combat."
    TokensBlockingYourAttackers,
    /// "Target opponent (the player in `slot`) reveals cards from the top of their library until
    /// they reveal a creature card. This creature becomes a copy of that card until end of turn.
    /// Then that player puts all cards revealed this way on the bottom of their library in a random
    /// order."
    RevealUntilCreatureBecomeCopyEot(u8),
    /// "The next instant or sorcery spell you cast this turn has storm": as that spell is cast, the
    /// source's trigger `n` (storm's copies of the trigger's spell, `LpPaEffect::StormCopyExtra`)
    /// triggers with the storm count as its amount.
    NextInstantSorceryHasStorm(usize),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCopyState {
    /// Some card in the game has a [`W5cCopyExt`] piece (never cleared).
    pub on: bool,
    /// Gravestorm's count: (turn, permanents put into a graveyard from the battlefield that turn).
    pub to_graveyard: (u32, u32),
    /// `SnapshotGraveyard`'s cards.
    pub graveyard: Vec<ObjId>,
    /// `NextInstantSorceryHasStorm`: (player, source, its trigger number, turn).
    pub next_storm: Vec<(PlayerId, ObjId, usize, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5ccopy_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5ccopy.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_copy.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cCopy(_)))
        });
    }

    /// `p` cycled a card with ability `a` of `card` (only while `on`).
    pub(super) fn w5ccopy_cycled(&mut self, p: PlayerId, card: ObjId, a: &Activated) {
        if w3c_d::W3cDAbilityCost::is_cycling(self.def_of(card), a) {
            self.fire(p, When::LaneW5cCopy(W5cCopyWhen::YouCycle), None);
        }
    }

    /// `src`'s evolve ability put a +1/+1 counter on it (only while `on`).
    pub(super) fn w5ccopy_evolved(&mut self, src: ObjId) {
        self.fire_source(src, When::LaneW5cCopy(W5cCopyWhen::Evolves));
    }

    /// The +1/+1 counters `id` enters with by this lane's text, entering from `from` (only while
    /// `on`).
    pub(super) fn w5ccopy_enters(&self, id: ObjId, from: Zone) -> i32 {
        let o = self.obj(id);
        if from == Zone::Stack && self.def_of(id).lp_pb.w5c_copy.enters_with_mana_spent && !o.copy_token {
            o.mana_spent as i32
        } else {
            0
        }
    }

    /// `p` cast the instant or sorcery spell `card` (only with `next_storm` entries): the storm it
    /// has from `NextInstantSorceryHasStorm`, once for each (CR 702.40a: the spells cast before it
    /// this turn, by every player).
    pub(super) fn w5ccopy_instant_sorcery_cast(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w5ccopy.next_storm)
            .into_iter()
            .filter(|e| e.3 == turn)
            .partition(|e| e.0 == p);
        self.w5ccopy.next_storm = later;
        let earlier = (self.spells_cast.iter().sum::<u32>() as i32 - 1).max(0);
        for (_, src, n, _) in now {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                amount: earlier,
                ..Game::casting(src, p)
            });
        }
    }

    /// Whether `card` can't be cast now by this lane's timing restriction (only while `on`).
    pub(super) fn w5ccopy_cant_cast_now(&self, card: ObjId) -> bool {
        self.def_of(card).lp_pb.w5c_copy.cast_only_during_declare_blockers
            && self.step != Step::DeclareBlockers
    }

    /// A permanent is being put into a graveyard from the battlefield (only while `on`).
    pub(super) fn w5ccopy_to_graveyard(&mut self) {
        let (turn, n) = self.w5ccopy.to_graveyard;
        let n = if turn == self.turn { n } else { 0 };
        self.w5ccopy.to_graveyard = (self.turn, n.saturating_add(1));
    }

    /// Permanents put into a graveyard from the battlefield this turn.
    fn w5ccopy_gravestorm_count(&self) -> u32 {
        let (turn, n) = self.w5ccopy.to_graveyard;
        if turn == self.turn {
            n
        } else {
            0
        }
    }

    /// Whether `id` passes `only`, for a target chosen by `controller`.
    pub(super) fn w5ccopy_target_ok(&self, only: W5cCopyOnly, id: ObjId) -> bool {
        match only {
            W5cCopyOnly::None => true,
            W5cCopyOnly::AbilityFromCreatureSource => self.types_of(id).creature,
            W5cCopyOnly::AbilityFromColorlessSource => !self.colors_of(id).iter().any(|&c| c),
        }
    }

    pub(super) fn w5ccopy_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cCopyEffect) {
        let p = item.controller;
        match e {
            W5cCopyEffect::CopyTargetAbility { slot, times } => {
                let Some(src) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(n) = self.ability_on_stack(src) else {
                    return;
                };
                if self.items[n].controller != p {
                    return;
                }
                let copy = self.items[n].clone();
                for _ in 0..times {
                    self.pending_copies.push(copy.clone());
                }
            }
            W5cCopyEffect::Gravestorm => {
                let snap = self
                    .cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == item.source)
                    .cloned();
                let Some(snap) = snap else {
                    return;
                };
                for _ in 0..self.w5ccopy_gravestorm_count() {
                    let copy = StackItem {
                        kind: StackKind::SpellCopy,
                        controller: p,
                        ..snap.clone()
                    };
                    // Onto the stack with new targets chosen, as other copies (CR 707.10c).
                    self.pending_copies.push(copy);
                    self.copied_or_cast_instant_sorcery(p, snap.source);
                }
            }
            W5cCopyEffect::PopulateHasteSacrificeAtEnd => {
                self.last_created.clear();
                let toks: Vec<ObjId> = self.creatures(p).filter(|&c| self.is_token(c)).collect();
                match toks.len() {
                    0 => {}
                    1 => {
                        self.populate_copy(p, toks[0]);
                        self.w5ccopy_haste_sacrifice_last_created();
                    }
                    _ => {
                        self.ask(p, Decision::Populate);
                        if let Some(r) = self.resolving.as_mut() {
                            r.remaining
                                .push_front(Effect::LaneW5cCopy(W5cCopyEffect::HasteSacrificeLastCreated));
                        }
                    }
                }
            }
            W5cCopyEffect::SnapshotGraveyard => self.w5ccopy.graveyard = self.players[p].graveyard.clone(),
            W5cCopyEffect::FoundExiledFromGraveyard => {
                let noted = std::mem::take(&mut self.w5ccopy.graveyard);
                self.w3cc.found = noted
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Exile)
                    .collect();
            }
            W5cCopyEffect::TokensBlockingYourAttackers => {
                let Some(c) = self.combat.as_ref() else {
                    return;
                };
                // Creatures attacking you (by `attacked`, or with two players any attacker of the
                // other player) or a planeswalker you control, fixed as this starts (CR 608.2c).
                let at_you = |a: ObjId| -> bool {
                    if let Some(&(_, pw)) = c.at_planeswalker.iter().find(|x| x.0 == a) {
                        // A planeswalker you control (not a battle you protect).
                        return self.types_of(pw).planeswalker && self.obj(pw).controller == p;
                    }
                    match c.attacked.iter().find(|x| x.0 == a) {
                        Some(&(_, q)) => q == p,
                        None => self.obj(a).controller != p,
                    }
                };
                let attackers: Vec<ObjId> = c.attackers.iter().copied().filter(|&a| at_you(a)).collect();
                let mut made = Vec::new();
                for a in attackers {
                    if self.obj(a).zone != Zone::Battlefield || self.obj(a).controller == p {
                        continue;
                    }
                    for t in self.w3cc_token_copies(p, a, false, None, None) {
                        if self.types_of(t).creature {
                            if let Some(c) = self.combat.as_mut() {
                                c.blocks.push((t, a));
                            }
                        }
                        self.obj_mut(t).exile_end_combat = true;
                        made.push(t);
                    }
                }
                self.last_created = made;
            }
            W5cCopyEffect::RevealUntilCreatureBecomeCopyEot(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .first()
                    .copied()
                else {
                    return;
                };
                let mut revealed = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[q].library.last() {
                    self.players[q].library.pop();
                    revealed.push(c);
                    if self.types_of(c).creature {
                        found = Some(c);
                        break;
                    }
                }
                if let Some(c) = found {
                    let src = item.source;
                    if self.still_same_source(item) {
                        self.w3cc_become(src, c, false, None, W3cUntil::EndOfTurn, p);
                    }
                }
                self.rng.shuffle(&mut revealed);
                for c in revealed {
                    self.players[q].library.insert(0, c);
                }
            }
            W5cCopyEffect::NextInstantSorceryHasStorm(n) => {
                let turn = self.turn;
                self.w5ccopy.next_storm.push((p, item.source, n, turn));
            }
            W5cCopyEffect::HasteSacrificeLastCreated => self.w5ccopy_haste_sacrifice_last_created(),
            W5cCopyEffect::GoadLastCreatedForever => {
                for t in self.last_created.clone() {
                    if self.obj(t).zone == Zone::Battlefield {
                        let zcc = self.obj(t).zcc;
                        self.goaded.push((t, zcc, u32::MAX, p)); // for the rest of the game
                    }
                }
            }
        }
    }

    /// The tokens just created gain haste (for as long as they're on the battlefield) and are
    /// sacrificed at the beginning of the next end step.
    fn w5ccopy_haste_sacrifice_last_created(&mut self) {
        for t in self.last_created.clone() {
            if self.obj(t).zone == Zone::Battlefield {
                let o = self.obj_mut(t);
                o.granted = o.granted.with(Keywords::HASTE);
                o.sacrifice_at_end = true;
            }
        }
    }
}
