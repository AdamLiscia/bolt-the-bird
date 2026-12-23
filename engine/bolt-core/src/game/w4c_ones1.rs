//! Cards push 4, core lane ones1: one small piece of its own per card.
//!
//! - Murasa Rootgrazer: a basic land card from your hand onto the battlefield (untapped).
//! - Leadership Vacuum: each commander a player controls goes to the command zone.
//! - Gorgon Recluse: "blocks or becomes blocked by a nonblack creature", one trigger for each of
//!   them (CR 509.3c-d), each setting up a delayed "destroy that creature at end of combat".
//! - Nightshade Assassin: "you may reveal X black cards in your hand", picked one by one.
//! - Ace's Baseball Bat: "must be blocked by a Dalek if able": a requirement any one Dalek meets
//!   (CR 509.1c), counted with the "blocks it if able" ones of game/lp_cl.rs.
//! - Last Night Together: an additional combat phase with no main phase after it, in which only the
//!   chosen creatures can attack.
//! - Stitcher Geralf: up to two creature cards among the ones just milled.
//! - Barbflare Gremlin: a triggered mana ability (CR 605.1b), while it's tapped; the damage is part
//!   of it, so it's dealt right away too.
//! - Sally Sparrow: creature spells as though they had flash; "one or more other creatures you
//!   control leave the battlefield", once each turn.
//! - The War Games: tokens goaded for as long as the Saga remains; all Warriors.
//! - Everybody Lives!: for the turn, no player loses life (so none pays any, CR 119.8), loses the
//!   game or wins it.
//! - Molecule Man: miracle {0} (CR 702.94) for each nonland card in your hand, beside a miracle of
//!   the card's own: each is its own reveal, the card's own (or Lorehold's) asked first.
//! - Expert-Level Safe: cards exiled with it face down, and two secret numbers (game/mp_md.rs).
//! - Curie, Emergent Intelligence: "exile another nontoken artifact creature you control" as a cost,
//!   the copy as it last existed (game/w3c_c.rs); cards drawn for its base power.
//! - Aradesh, the Founder: enlist (CR 702.154), asked once every attacker is declared, for each
//!   attacking creature that has it.
//! - Elbrus, the Binding Blade: Withengar's "whenever a player loses the game".

use super::*;
use crate::effect::W4cOnes1Effect;

/// What `LpPbWhy::W4cOnes1Pick` asks. Every one is `Pick` or `No` (done, or none).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cOnes1Ask {
    /// A basic land card from your hand to put onto the battlefield.
    BasicLand,
    /// The next black card in your hand to reveal; `No`: no more.
    RevealBlack,
    /// The next creature card just milled to exile (up to two); `No`: no more.
    ExileMilled,
    /// A nontoken creature you control to exile.
    ExileOwn,
    /// A creature to tap for the attacking creature's enlist (CR 702.154a).
    Enlist,
}

/// The choice being made for `W4cOnes1Ask`.
#[derive(Clone, Debug)]
pub struct W4cOnes1Pick {
    pub ask: W4cOnes1Ask,
    pub src: ObjId,
    pub player: PlayerId,
    pub from: Vec<ObjId>,
    pub chosen: Vec<ObjId>,
    pub max: usize,
    /// Nightshade Assassin: the target creature.
    pub target: Option<ObjId>,
    /// Stitcher Geralf: the token to create. The War Games: the "when you do" trigger.
    pub n: usize,
}

/// Expert-Level Safe's ability as its two players choose.
#[derive(Clone, Debug)]
pub struct W4cOnes1Safe {
    /// The Safe, and the object it was as the ability was activated.
    pub src: (ObjId, u32),
    pub you: PlayerId,
    pub opponent: PlayerId,
    /// Your number, once chosen.
    pub yours: Option<u8>,
}

/// Lane ones1's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cOnes1State {
    /// A card with a `W4cOnes1Ext` piece is or was in this game (`Game::note_def_gates`).
    pub on: bool,
    /// Ace's Baseball Bat is or was.
    pub bat: bool,
    pub pick: Option<W4cOnes1Pick>,
    /// "Destroy that creature at end of combat": (source, its trigger, controller, creature, zcc).
    pub end_of_combat: Vec<(ObjId, usize, PlayerId, ObjId, u32)>,
    /// Entries of `Game::extra_combats` (by index) with no main phase after them, in which only
    /// these creatures can attack.
    pub combats: Vec<(usize, Vec<(ObjId, u32)>)>,
    /// The only creatures that can attack in the current combat phase.
    pub only: Option<Vec<(ObjId, u32)>>,
    /// The current additional combat (or one after it) has no main phase of its own after it.
    pub no_main: bool,
    /// The creature now leaving the battlefield and who controlled it.
    pub leaving: Option<(ObjId, PlayerId)>,
    /// Goaded for as long as a permanent remains: (creature, zcc, permanent, zcc, by whom).
    pub goads: Vec<(ObjId, u32, ObjId, u32, PlayerId)>,
    /// Everybody Lives!: the turn it resolved in (0: none).
    pub lives: u32,
    /// The first card drawn in a turn that has miracle {0}: (card, zcc, turn), its reveal not asked
    /// yet.
    pub miracle_zero: Vec<(ObjId, u32, u32)>,
    /// The `Decision::LpNsMiracleReveal` asked now is for miracle {0}.
    pub miracle_zero_asked: bool,
    /// Expert-Level Safe's ability resolving.
    pub safe: Option<W4cOnes1Safe>,
    /// The attackers whose enlist was asked in this declaration.
    pub enlist_asked: Vec<ObjId>,
    /// This declaration's: (the attacker, the creature it enlisted).
    pub enlisted: Vec<(ObjId, ObjId)>,
    /// This turn's: (the attacker, its zcc, the creature tapped, its zcc).
    pub enlists: Vec<(ObjId, u32, ObjId, u32)>,
}

/// A requirement on blocks: one of these creatures blocks that attacker.
type AnyBlocks = (Vec<ObjId>, ObjId);

impl Game {
    /// Sets the gates for a card in the game (`Game::note_def_gates`).
    pub(super) fn ones1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut on, mut bat) = (false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            on |= f.mana_ext.w4c_ones1 != crate::card::W4cOnes1Ext::default();
            bat |= f.mana_ext.w4c_ones1.blocked_by_a_dalek;
        }
        self.ones1.on |= on;
        self.ones1.bat |= bat;
    }

    // ---- effects ----

    pub(super) fn ones1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cOnes1Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cOnes1Effect::MayPutBasicLandFromHand => {
                let from = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.def_of(c).types;
                        t.land && t.basic
                    })
                    .collect();
                self.ones1_start(W4cOnes1Ask::BasicLand, src, p, from, 1, None, 0);
            }
            W4cOnes1Effect::CommandersToCommandZone(slot) => {
                let Some(&Chosen::Player(q)) = item.targets.get(slot as usize) else {
                    return;
                };
                if !legal[slot as usize] {
                    return;
                }
                let theirs: Vec<ObjId> = self.permanents(q).filter(|&x| self.is_commander(x)).collect();
                for x in theirs {
                    self.move_to(x, Zone::Command);
                }
            }
            W4cOnes1Effect::AtEndOfCombatThatCreature(n) => {
                if let Some(x) = Game::slot_object(item, legal, 0) {
                    let zcc = self.obj(x).zcc;
                    self.ones1.end_of_combat.push((src, n, p, x, zcc));
                }
            }
            W4cOnes1Effect::MayRevealBlackCardsMinus(slot) => {
                let black = crate::Color::Black as usize;
                let from: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| self.colors_of(c)[black])
                    .collect();
                let target = Game::slot_object(item, legal, slot);
                let max = from.len();
                self.ones1_start(W4cOnes1Ask::RevealBlack, src, p, from, max, target, 0);
            }
            W4cOnes1Effect::OnlyTargetsAttackInExtraCombat => {
                if !matches!(self.step, Step::Main1 | Step::Main2) {
                    return; // "after this main phase": there's none
                }
                let chosen: Vec<(ObjId, u32)> = item
                    .targets
                    .iter()
                    .filter_map(|t| match *t {
                        Chosen::Object(x, zcc) => Some((x, zcc)),
                        _ => None,
                    })
                    .collect();
                let next = if self.step == Step::Main1 {
                    Step::BeginCombat
                } else {
                    Step::End
                };
                let resume = self.extra_main_resume.unwrap_or(next);
                self.ones1.combats.push((self.extra_combats.len(), chosen));
                self.extra_combats.push(resume);
            }
            W4cOnes1Effect::EachMillsExileTwoMakeXx { n, def } => {
                let mut milled = Vec::new();
                for q in self.apnap() {
                    milled.extend(self.mill(q, n as usize));
                }
                milled.retain(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.creature);
                self.ones1_start(W4cOnes1Ask::ExileMilled, src, p, milled, 2, None, def);
            }
            W4cOnes1Effect::EachCreatesThreeTappedGoaded { def } => {
                for q in self.apnap() {
                    for _ in 0..3 {
                        self.create_token(q, def);
                        for t in self.last_created.clone() {
                            self.obj_mut(t).tapped = true;
                            if self.obj(src).zone == Zone::Battlefield
                                && item.source_zcc.is_none_or(|z| z == self.obj(src).zcc)
                            {
                                let (z, sz) = (self.obj(t).zcc, self.obj(src).zcc);
                                self.ones1.goads.push((t, z, src, sz, p));
                            }
                        }
                    }
                }
            }
            W4cOnes1Effect::CounterOnEachWarriorCreature => {
                for q in self.apnap() {
                    for c in self.creatures(q).collect::<Vec<_>>() {
                        if self.has_subtype(c, "Warrior") {
                            self.add_counters(c, 1);
                        }
                    }
                }
            }
            W4cOnes1Effect::MayExileOwnNontokenCreatureThen(n) => {
                let from = self.creatures(p).filter(|&c| !self.is_token(c)).collect();
                self.ones1_start(W4cOnes1Ask::ExileOwn, src, p, from, 1, None, n);
            }
            W4cOnes1Effect::ExileAllWarriors => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.has_subtype(x, "Warrior"))
                    .collect();
                for x in all {
                    self.move_to(x, Zone::Exile);
                }
            }
            W4cOnes1Effect::EverybodyLives => {
                for q in self.apnap() {
                    self.player_hexproof_turn[q] = self.turn;
                }
                self.ones1.lives = self.turn;
            }
            W4cOnes1Effect::ExileTopFaceDownWithSource(n) => {
                let from = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
                for _ in 0..n {
                    self.ones1_exile_top(p, from);
                }
            }
            W4cOnes1Effect::SafeCombination => {
                let Some(&Chosen::Player(opponent)) = item.targets.first() else {
                    return;
                };
                self.ones1.safe = Some(W4cOnes1Safe {
                    src: (src, item.source_zcc.unwrap_or(self.obj(src).zcc)),
                    you: p,
                    opponent,
                    yours: None,
                });
                self.mpmd_open(src, vec![p, opponent]);
                self.ask(
                    p,
                    Decision::ChooseNumber {
                        card: src,
                        min: 1,
                        max: 3,
                    },
                );
            }
            W4cOnes1Effect::EnlistPump => {
                let paid = self.ones1.enlists.iter().rev().find(|e| e.0 == src).copied();
                if let (Some((_, zcc, x, xzcc)), true) = (paid, self.still_same_source(item)) {
                    let power = self.ones1_power(x, xzcc);
                    self.ones1_until_eot(src, zcc, power, Keywords::NONE);
                }
            }
            W4cOnes1Effect::EnlisterDoubleStrikeDraw => {
                let e = self
                    .ones1
                    .enlists
                    .iter()
                    .rev()
                    .find(|e| Some(e.0) == item.extra)
                    .copied();
                if let Some((x, zcc, ..)) = e {
                    self.ones1_until_eot(x, zcc, 0, Keywords::DOUBLE_STRIKE);
                    if self.ones1_power(x, zcc) >= 4 {
                        self.draw(p);
                    }
                }
            }
            W4cOnes1Effect::PaidCreatureIsFound => {
                self.w3cc.found = item.extra.into_iter().collect();
            }
            W4cOnes1Effect::DrawSourceBasePower => {
                for _ in 0..self.base_pt(src).0.max(0) {
                    self.draw(p);
                }
            }
            W4cOnes1Effect::MiracleZeroWindow => {
                let Some(c) = item.extra else { return };
                let (zone, zcc) = (self.obj(c).zone, self.obj(c).zcc);
                let revealed = self
                    .lpns
                    .miracle_revealed
                    .iter()
                    .position(|e| e.0 == c && e.1 == zcc);
                if let Some(i) = revealed {
                    self.lpns.miracle_revealed.remove(i);
                }
                if zone != Zone::Hand || revealed.is_none() {
                    return; // it left the hand
                }
                // A cost of {0} is none but for taxes and additional costs, with X 0 (CR 107.3b): the
                // window of a spell cast without paying its mana cost.
                self.obj_mut(c).cast_free = true;
                self.free_casts.push(c);
                self.free_caster = p;
                self.free_casts_one = true;
            }
        }
    }

    // ---- choices ----

    #[allow(clippy::too_many_arguments)]
    fn ones1_start(
        &mut self,
        ask: W4cOnes1Ask,
        src: ObjId,
        player: PlayerId,
        from: Vec<ObjId>,
        max: usize,
        target: Option<ObjId>,
        n: usize,
    ) {
        self.ones1.pick = Some(W4cOnes1Pick {
            ask,
            src,
            player,
            from,
            chosen: Vec::new(),
            max,
            target,
            n,
        });
        self.ones1_next();
    }

    /// Asks the next pick, or finishes when there's nothing more to choose.
    fn ones1_next(&mut self) {
        let Some(k) = self.ones1.pick.as_ref() else {
            return;
        };
        let (ask, source, player) = (k.ask, k.src, k.player);
        if k.chosen.len() < k.max && k.from.len() > k.chosen.len() && !self.has_left(player) {
            let why = LpPbWhy::W4cOnes1Pick(ask);
            self.ask(player, Decision::LpPbAsk { source, player, why });
        } else {
            self.ones1_done();
        }
    }

    pub(super) fn ones1_legal(&self) -> Vec<Action> {
        let mut v: Vec<Action> = Vec::new();
        if let Some(k) = self.ones1.pick.as_ref() {
            let left = k.from.iter().filter(|c| !k.chosen.contains(c));
            v.extend(left.map(|&c| Action::Pick(c)));
        }
        v.push(Action::No);
        v
    }

    pub(super) fn ones1_decide(&mut self, a: Action) {
        if let (Action::Pick(c), Some(k)) = (a, self.ones1.pick.as_mut()) {
            k.chosen.push(c);
            self.ones1_next();
        } else {
            self.ones1_done();
        }
    }

    fn ones1_done(&mut self) {
        let Some(k) = self.ones1.pick.take() else {
            return;
        };
        let p = k.player;
        match k.ask {
            W4cOnes1Ask::BasicLand => {
                for c in k.chosen {
                    self.move_to(c, Zone::Battlefield);
                }
            }
            W4cOnes1Ask::RevealBlack => {
                let x = k.chosen.len() as i32;
                if let (Some(c), true) = (k.target, x > 0) {
                    let zcc = self.obj(c).zcc;
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: -x,
                        toughness: -x,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cOnes1Ask::ExileMilled => {
                let mut x = 0;
                for &c in &k.chosen {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        x += self.power(c);
                    }
                }
                let x = x.max(0);
                self.create_token(p, k.n);
                for t in self.last_created.clone() {
                    self.obj_mut(t).copy_base_pt = Some((x, x));
                }
            }
            W4cOnes1Ask::Enlist => {} // `ones1_enlist_answered`
            W4cOnes1Ask::ExileOwn => {
                for &c in &k.chosen {
                    self.move_to(c, Zone::Exile);
                    // "When you do" (CR 603.12).
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(k.n),
                        ..Game::casting(k.src, p)
                    });
                }
            }
        }
    }

    // ---- Expert-Level Safe ----

    /// The top card of `p`'s library is exiled face down with the permanent `from`.
    fn ones1_exile_top(&mut self, p: PlayerId, from: (ObjId, u32)) {
        let Some(&c) = self.players[p].library.last() else {
            return;
        };
        self.move_to(c, Zone::Exile);
        if self.obj(c).zone == Zone::Exile {
            let zcc = self.obj(c).zcc;
            self.face_down_exiled.push((c, zcc));
            self.exiled_with.push((from.0, from.1, c, zcc));
        }
    }

    /// `Decision::ChooseNumber` answered: true if it was for the Safe `card`.
    pub(super) fn ones1_number_answered(&mut self, card: ObjId, n: u8) -> bool {
        let Some(mut s) = self.ones1.safe.take_if(|s| s.src.0 == card) else {
            return false;
        };
        let Some(yours) = s.yours else {
            self.mpmd_voted(s.you, SecretChoice::Number(n));
            s.yours = Some(n);
            let opponent = s.opponent;
            self.ones1.safe = Some(s);
            self.ask(opponent, Decision::ChooseNumber { card, min: 1, max: 3 });
            return true;
        };
        self.mpmd_voted(s.opponent, SecretChoice::Number(n));
        self.mpmd_reveal();
        if yours != n {
            self.ones1_exile_top(s.you, s.src);
            return true;
        }
        let with: Vec<(ObjId, u32)> = self
            .exiled_with
            .iter()
            .filter(|e| (e.0, e.1) == s.src)
            .map(|e| (e.2, e.3))
            .collect();
        let o = self.obj(card);
        if o.zone == Zone::Battlefield
            && o.zcc == s.src.1
            && o.controller == s.you
            && !self.cant_be_sacrificed(card)
        {
            self.move_to(card, Zone::Graveyard);
            self.sacrificed(card, s.you);
        }
        for (c, zcc) in with {
            if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc {
                self.move_to(c, Zone::Hand);
            }
        }
        true
    }

    // ---- enlist: Aradesh, the Founder ----

    /// The power of `x` as the object it was: now, or as it last existed (CR 608.2h).
    fn ones1_power(&self, x: ObjId, zcc: u32) -> i32 {
        if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
            self.power(x)
        } else {
            self.obj(x).last_power
        }
    }

    /// The creature `x`, if it's still that object, gets +`power`/+0 and `keywords` until end of turn.
    fn ones1_until_eot(&mut self, x: ObjId, zcc: u32, power: i32, keywords: Keywords) {
        if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
            self.until_eot.push(Modifier {
                obj: x,
                zcc,
                power,
                toughness: 0,
                keywords,
                dies: None,
            });
        }
    }

    /// The creatures the active player can tap for enlist: untapped, not attacking, and with haste or
    /// theirs since the turn began.
    fn ones1_enlistable(&self) -> Vec<ObjId> {
        let attackers = self.combat.as_ref().map_or(&[][..], |c| c.attackers.as_slice());
        self.creatures(self.active)
            .filter(|&x| {
                let o = self.obj(x);
                !o.tapped
                    && !attackers.contains(&x)
                    && (o.since_turn < self.turn || self.keywords(x).has(Keywords::HASTE))
            })
            .collect()
    }

    /// The next attacking creature with enlist whose controller may still tap a creature for it.
    pub(super) fn ones1_enlister(&self) -> Option<ObjId> {
        let x = self.combat.as_ref()?.attackers.iter().copied().find(|&x| {
            self.def_of(x).mana_ext.w4c_ones1.enlist.is_some()
                && !self.lost_abilities(x)
                && !self.ones1.enlist_asked.contains(&x)
        })?;
        (!self.ones1_enlistable().is_empty()).then_some(x)
    }

    pub(super) fn ones1_ask_enlist(&mut self, p: PlayerId) {
        if let Some(x) = self.ones1_enlister() {
            self.ones1.enlist_asked.push(x);
            let from = self.ones1_enlistable();
            self.ones1_start(W4cOnes1Ask::Enlist, x, p, from, 1, None, 0);
        }
    }

    /// Enlist answered: the creature is tapped, and declaring attackers goes on.
    pub(super) fn ones1_enlist_answered(&mut self, p: PlayerId, a: Action) {
        let asked = self.ones1.pick.take();
        if let (Action::Pick(c), Some(k)) = (a, asked) {
            self.become_tapped(c);
            let entry = (k.src, self.obj(k.src).zcc, c, self.obj(c).zcc);
            self.ones1.enlists.push(entry);
            self.ones1.enlisted.push((k.src, c));
        }
        self.pending = Pending::DeclareAttackers(p);
        if self.ones1_enlister().is_some() {
            self.ones1_ask_enlist(p);
            return;
        }
        let events = self.apply(Action::FinishAttacks);
        debug_assert!(events.is_ok(), "it was legal before the creature was tapped");
        // They're part of the action being applied.
        self.events.splice(0..0, events.unwrap_or_default());
    }

    /// Attackers are declared: "whenever a creature you control attacks, if it enlisted a creature
    /// this combat".
    pub(super) fn ones1_enlisters_attack(&mut self) {
        self.ones1.enlist_asked.clear();
        for (x, _) in self.ones1.enlisted.clone() {
            for s in self.permanents(self.active).collect::<Vec<_>>() {
                let n = self.def_of(s).mana_ext.w4c_ones1.enlister_attacks;
                if let (Some(n), false) = (n, self.lost_abilities(s)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(x),
                        ..Game::casting(s, self.active)
                    });
                }
            }
        }
    }

    /// Enlist's "when you do", after everything that triggered on attacking: it isn't one of those
    /// (nothing makes it trigger again), and so it resolves first, which is what its controller
    /// wants (the engine has no choice of order, CR 603.3b).
    pub(super) fn ones1_when_enlisted(&mut self) {
        for (x, tapped) in std::mem::take(&mut self.ones1.enlisted) {
            if let Some(n) = self.def_of(x).mana_ext.w4c_ones1.enlist {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(tapped),
                    ..Game::casting(x, self.active)
                });
            }
        }
    }

    // ---- Elbrus, the Binding Blade ----

    /// `n` players just lost a game that goes on: "whenever a player loses the game", for each.
    pub(super) fn ones1_players_lost(&mut self, n: usize) {
        if !self.ones1.on {
            return;
        }
        for x in self.battlefield.clone() {
            let Some(t) = self.def_of(x).mana_ext.w4c_ones1.player_loses else {
                continue;
            };
            if self.lost_abilities(x) {
                continue;
            }
            let controller = self.obj(x).controller;
            for _ in 0..n {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(t),
                    ..Game::casting(x, controller)
                });
            }
        }
    }

    // ---- Everybody Lives! ----

    /// Whether "players can't lose life this turn and players can't lose the game or win the game
    /// this turn" holds now.
    pub(super) fn ones1_no_life_loss(&self) -> bool {
        self.ones1.lives > 0 && self.ones1.lives == self.turn
    }

    // ---- Molecule Man ----

    /// `p`'s Molecule Man and its trigger for a revealed card.
    fn ones1_molecule(&self, p: PlayerId) -> Option<(ObjId, usize)> {
        self.permanents(p).find_map(|x| {
            let n = self.def_of(x).mana_ext.w4c_ones1.nonland_miracle_zero?;
            (!self.lost_abilities(x)).then_some((x, n))
        })
    }

    /// `p` just drew `card`: with miracle {0}, if it's the first one this turn (CR 702.94a).
    pub(super) fn ones1_drew(&mut self, p: PlayerId, card: ObjId) {
        if !self.ones1.on || self.turn == 0 || self.draws_this_turn[p] != 1 {
            return;
        }
        if self.def_of(card).types.land || self.ones1_molecule(p).is_none() {
            return;
        }
        let entry = (card, self.obj(card).zcc, self.turn);
        self.ones1.miracle_zero.push(entry);
    }

    /// Asks whether to reveal a waiting card for its miracle {0}. True if that's now pending.
    pub(super) fn ones1_ask_miracle(&mut self, then: PlayerId) -> bool {
        while !self.ones1.miracle_zero.is_empty() {
            let (c, zcc, turn) = self.ones1.miracle_zero.remove(0);
            let o = self.obj(c);
            let owner = o.owner;
            if o.zone != Zone::Hand
                || o.zcc != zcc
                || turn != self.turn
                || self.ones1_molecule(owner).is_none()
            {
                continue;
            }
            self.lpns.miracle_then = then;
            self.ones1.miracle_zero_asked = true;
            self.ask(owner, Decision::LpNsMiracleReveal { card: c });
            return true;
        }
        false
    }

    /// `Decision::LpNsMiracleReveal` answered: true if it was about miracle {0}. `Yes` reveals the
    /// card, and its trigger waits to go on the stack.
    pub(super) fn ones1_miracle_answered(&mut self, card: ObjId, a: Action) -> bool {
        if !std::mem::take(&mut self.ones1.miracle_zero_asked) {
            return false;
        }
        let (zcc, turn, owner) = (self.obj(card).zcc, self.turn, self.obj(card).owner);
        if let (Action::Yes, Some((source, n))) = (a, self.ones1_molecule(owner)) {
            self.lpns.miracle_revealed.retain(|e| e.2 == turn);
            self.lpns.miracle_revealed.push((card, zcc, turn));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                ..Game::casting(source, owner)
            });
        }
        true
    }

    // ---- Gorgon Recluse ----

    /// Blockers are declared: "whenever this creature blocks or becomes blocked by a nonblack
    /// creature", once for each such creature, which is the trigger's first slot.
    pub(super) fn ones1_blocks_declared(&mut self) {
        let blocks = self.combat.as_ref().map(|c| c.blocks.clone()).unwrap_or_default();
        let black = crate::Color::Black as usize;
        for (b, a) in blocks {
            for (own, other) in [(b, a), (a, b)] {
                let Some(n) = self.def_of(own).mana_ext.w4c_ones1.fights_nonblack else {
                    continue;
                };
                if self.lost_abilities(own) || self.colors_of(other)[black] || !self.types_of(other).creature
                {
                    continue;
                }
                let controller = self.obj(own).controller;
                let zcc = self.obj(other).zcc;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    targets: vec![Chosen::Object(other, zcc)],
                    ..Game::casting(own, controller)
                });
            }
        }
    }

    /// The end of combat step begins: the delayed triggers (CR 603.7, 511.2).
    pub(super) fn ones1_end_of_combat(&mut self) {
        for (s, n, p, x, zcc) in std::mem::take(&mut self.ones1.end_of_combat) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: vec![Chosen::Object(x, zcc)],
                ..Game::casting(s, p)
            });
        }
    }

    // ---- Ace's Baseball Bat ----

    /// How many Bats are attached to `id`.
    fn ones1_bats(&self, id: ObjId) -> usize {
        let at = Some((id, self.obj(id).zcc));
        self.battlefield
            .iter()
            .filter(|&&e| {
                self.obj(e).attached_to == at
                    && self.def_of(e).mana_ext.w4c_ones1.blocked_by_a_dalek
                    && !self.lost_abilities(e)
            })
            .count()
    }

    /// "As long as equipped creature is attacking, it has first strike".
    pub(super) fn ones1_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id));
        if attacking && self.ones1_bats(id) > 0 {
            k.with(Keywords::FIRST_STRIKE)
        } else {
            k
        }
    }

    /// The requirements on the defending player's blocks in `combat` when a Bat's is among them:
    /// one per Bat, that some Dalek of theirs that can blocks the creature, and the "blocks it if
    /// able" ones. `None` with no such Bat. As for "must be blocked if able", no player has to pay a
    /// block tax for it (CR 509.1c).
    fn ones1_requirements(&self, combat: &Combat) -> Option<Vec<AnyBlocks>> {
        if !self.ones1.bat || self.lptax_block_tax(combat) != 0 {
            return None;
        }
        let q = self.defender();
        let mut v: Vec<AnyBlocks> = Vec::new();
        for &a in &combat.attackers {
            let bats = self.ones1_bats(a);
            if bats == 0 || self.defending_player(a) != q {
                continue;
            }
            let daleks: Vec<ObjId> = self
                .creatures(q)
                .filter(|&b| self.has_subtype(b, "Dalek") && !self.obj(b).tapped && self.can_block(b, a))
                .collect();
            if !daleks.is_empty() {
                v.extend(std::iter::repeat_n((daleks, a), bats));
            }
        }
        if v.is_empty() {
            return None;
        }
        v.extend(
            self.lpcl_requirements(combat)
                .into_iter()
                .map(|(b, a)| (vec![b], a)),
        );
        Some(v)
    }

    pub(super) fn ones1_has_requirements(&self, combat: &Combat) -> bool {
        self.ones1_requirements(combat).is_some()
    }

    fn ones1_obeyed(reqs: &[AnyBlocks], blocks: &[(ObjId, ObjId)]) -> usize {
        reqs.iter()
            .filter(|r| r.0.iter().any(|&b| blocks.contains(&(b, r.1))))
            .count()
    }

    /// The most of `reqs` a legal declaration could obey (as `lpcl_max_obeyed`): depth first, each
    /// one met by one of its creatures or not at all.
    fn ones1_most(
        &self,
        empty: &Combat,
        reqs: &[AnyBlocks],
        i: usize,
        chosen: &mut Vec<(ObjId, ObjId)>,
        best: &mut usize,
    ) {
        let p = self.defender();
        let have = Game::ones1_obeyed(&reqs[..i], chosen);
        if have + (reqs.len() - i) <= *best {
            return; // can't beat what's found
        }
        let Some((any, a)) = reqs.get(i) else {
            if self.blocks_completable_base(p, empty, chosen) {
                *best = have;
            }
            return;
        };
        if any.iter().any(|&b| chosen.contains(&(b, *a))) {
            return self.ones1_most(empty, reqs, i + 1, chosen, best); // already met
        }
        for &b in any {
            if chosen.iter().any(|e| e.0 == b) || self.obj(b).tapped || !self.can_block(b, *a) {
                continue;
            }
            chosen.push((b, *a));
            if self.blocks_completable_base(p, empty, chosen) {
                self.ones1_most(empty, reqs, i + 1, chosen, best);
            }
            chosen.pop();
        }
        self.ones1_most(empty, reqs, i + 1, chosen, best);
    }

    fn ones1_need(&self, combat: &Combat, reqs: &[AnyBlocks]) -> usize {
        let empty = Combat {
            blocks: Vec::new(),
            ..combat.clone()
        };
        let mut best = 0;
        self.ones1_most(&empty, reqs, 0, &mut Vec::new(), &mut best);
        best
    }

    /// `lpcl_requirements_met` with a Bat's requirement among them; `None` without one.
    pub(super) fn ones1_requirements_met(&self, combat: &Combat) -> Option<bool> {
        let reqs = self.ones1_requirements(combat)?;
        Some(Game::ones1_obeyed(&reqs, &combat.blocks) >= self.ones1_need(combat, &reqs))
    }

    /// `lpcl_blocks_completable` with a Bat's requirement among them; `None` without one.
    pub(super) fn ones1_blocks_completable(
        &self,
        p: PlayerId,
        combat: &Combat,
        blocks: &[(ObjId, ObjId)],
    ) -> Option<bool> {
        let trial = Combat {
            blocks: blocks.to_vec(),
            ..combat.clone()
        };
        let reqs = self.ones1_requirements(&trial)?;
        let need = self.ones1_need(&trial, &reqs);
        Some(self.ones1_complete(p, combat, &reqs, 0, need, &mut blocks.to_vec()))
    }

    /// Whether blocks added to `with` for `reqs` from `i` on can bring the ones obeyed to `need`,
    /// and the result be completed legally.
    fn ones1_complete(
        &self,
        p: PlayerId,
        combat: &Combat,
        reqs: &[AnyBlocks],
        i: usize,
        need: usize,
        with: &mut Vec<(ObjId, ObjId)>,
    ) -> bool {
        if Game::ones1_obeyed(reqs, with) >= need {
            return self.blocks_completable_base(p, combat, with);
        }
        let Some((any, a)) = reqs.get(i) else {
            return false;
        };
        if !any.iter().any(|&b| with.contains(&(b, *a))) {
            for &b in any {
                if with.iter().any(|e| e.0 == b) || self.obj(b).tapped || !self.can_block(b, *a) {
                    continue;
                }
                with.push((b, *a));
                let ok = self.ones1_complete(p, combat, reqs, i + 1, need, with);
                with.pop();
                if ok {
                    return true;
                }
            }
        }
        self.ones1_complete(p, combat, reqs, i + 1, need, with)
    }

    // ---- Last Night Together ----

    /// The additional combat `Game::extra_combats[at]` begins next.
    pub(super) fn ones1_extra_combat(&mut self, at: usize) {
        if let Some(i) = self.ones1.combats.iter().position(|e| e.0 == at) {
            self.ones1.only = Some(self.ones1.combats.remove(i).1);
            self.ones1.no_main = true;
        }
    }

    /// Whether `id` can attack in this combat phase as far as Last Night Together goes.
    pub(super) fn ones1_may_attack(&self, id: ObjId) -> bool {
        self.ones1
            .only
            .as_ref()
            .is_none_or(|v| v.contains(&(id, self.obj(id).zcc)))
    }

    /// A new turn: no additional combat is left over.
    pub(super) fn ones1_new_turn(&mut self) {
        self.ones1.combats.clear();
        self.ones1.only = None;
        self.ones1.no_main = false;
        self.ones1.end_of_combat.clear();
        self.ones1.enlists.clear();
    }

    // ---- Barbflare Gremlin ----

    /// The tapped Gremlins, anyone's.
    fn ones1_tapped_gremlins(&self) -> usize {
        self.battlefield
            .iter()
            .filter(|&&x| {
                self.def_of(x).mana_ext.w4c_ones1.tapped_lands_add_same_and_burn
                    && self.obj(x).tapped
                    && !self.lost_abilities(x)
            })
            .count()
    }

    /// How much more mana of a type it produced each land adds.
    pub(super) fn ones1_lands_add(&self) -> usize {
        if self.ones1.on {
            self.ones1_tapped_gremlins()
        } else {
            0
        }
    }

    /// `p` tapped `id` for mana: a land then deals 1 damage to them, once for each Gremlin.
    pub(super) fn ones1_tapped_for_mana(&mut self, p: PlayerId, id: ObjId) {
        if self.ones1.on && self.types_of(id).land {
            for _ in 0..self.ones1_tapped_gremlins() {
                self.deal_damage(id, Target::Player(p), 1);
            }
        }
    }

    // ---- Sally Sparrow ----

    /// Whether `p` may cast `c`, a creature spell, as though it had flash.
    pub(super) fn ones1_flash(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).types.creature
            && self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.w4c_ones1.creatures_flash && !self.lost_abilities(x))
    }

    /// `id` is about to leave the battlefield: whether it's a creature there, and whose.
    pub(super) fn ones1_leaves(&mut self, id: ObjId) {
        self.ones1.leaving = self.types_of(id).creature.then(|| (id, self.obj(id).controller));
    }

    /// `id` left the battlefield: "whenever one or more other creatures you control leave the
    /// battlefield", once each turn.
    pub(super) fn ones1_left(&mut self, id: ObjId) {
        let Some((x, p)) = self.ones1.leaving.take() else {
            return;
        };
        if x != id {
            return;
        }
        let turn = self.turn;
        for s in self.permanents(p).collect::<Vec<_>>() {
            let Some(n) = self.def_of(s).mana_ext.w4c_ones1.others_leave else {
                continue;
            };
            if s != id && !self.lost_abilities(s) && self.obj(s).once_each_turn != turn {
                self.obj_mut(s).once_each_turn = turn;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(s, p)
                });
            }
        }
    }

    // ---- The War Games ----

    /// Who goads `id` for as long as a permanent remains on the battlefield.
    pub(super) fn ones1_goaders(&self, id: ObjId) -> impl Iterator<Item = PlayerId> + '_ {
        self.ones1
            .goads
            .iter()
            .filter(move |&&(x, z, s, sz, _)| {
                x == id
                    && z == self.obj(id).zcc
                    && self.obj(s).zone == Zone::Battlefield
                    && self.obj(s).zcc == sz
            })
            .map(|e| e.4)
    }
}
