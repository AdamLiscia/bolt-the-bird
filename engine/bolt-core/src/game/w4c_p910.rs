//! Cards push 4, core lane p910: triggers on what players do (sacrifice, target, activate, cast, commit
//! a crime, lose exactly 1 life, create creature tokens, fight, crew) and attack triggers that test
//! the attackers. Every hook sits behind `W4cP910State::on`, set by `Game::w4cp910_note_def` when a
//! card with one of this lane's triggers, conditions or its [`W4cP910Ext`] is added to the game, so a
//! game without one runs exactly as before.
//!
//! - **Attack triggers** ([`Game::w4cp910_attacks_declared`]) are checked once, as attackers are
//!   declared (CR 508.3): what happens to an attacker afterwards doesn't stop them, and a creature
//!   put onto the battlefield attacking never triggers them. Each learns the attacker (`extra`, and
//!   slot 0 if `triggering`) and its defending player (`about`).
//! - **"That player"** is always in `StackItem::about`; players who left are never watched
//!   (`Game::opponents` and `seats` list living players only).
//! - **One event at a time** ([`Game::w4cp910_flush`]): "one or more" triggers and the life each player
//!   lost are gathered until the next effect, combat damage step or state-based check begins.
//! - **Leaving permanents** are recorded as they last existed (CR 603.10a, 608.2h): types, subtypes,
//!   controller, and their own triggers, so a creature sees itself sacrificed, and permanents that
//!   leave in the same event see each other.

use super::w3c_e::{W3cEEffect, W3cEGrant, W3cEWay};
use super::*;
use crate::card::W4cP910Ext;
use crate::effect::{W4cP910At, W4cP910Condition, W4cP910Effect, W4cP910What, W4cP910When};

/// A permanent that left the battlefield in the current event, as it last existed.
#[derive(Clone, Debug)]
pub struct W4cP910Left {
    pub id: ObjId,
    pub controller: PlayerId,
    pub creature: bool,
    pub artifact: bool,
    /// Those of the subtypes its controller's sacrifice triggers look for that it had.
    pub subtypes: Vec<&'static str>,
    /// Its own triggers from this lane, by index (none if it had lost its abilities).
    pub triggers: Vec<(usize, W4cP910When)>,
    pub level: u8,
}

/// A creature declared as an attacker, as it last was (CR 508.5, 608.2h).
#[derive(Clone, Copy, Debug)]
pub struct W4cP910Attack {
    pub id: ObjId,
    pub zcc: u32,
    pub controller: PlayerId,
    /// The player or planeswalker it attacks (`None`: a battle).
    pub at: Option<Chosen>,
}

/// The number of a stun counter among the counter kinds (`Game::add_counter_kind`).
const STUN: u8 = 2;

/// A permanent watching for an event: (it, the trigger's index, the trigger, its Class level).
type Watcher = (ObjId, usize, W4cP910When, u8);

#[derive(Clone, Debug, Default)]
pub struct W4cP910State {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// Permanents that left in the current event.
    pub left: Vec<W4cP910Left>,
    /// Life each player lost in the current event.
    pub life_lost: Vec<(PlayerId, i32)>,
    /// "One or more" triggers that already triggered for the current event.
    pub batched: Vec<(ObjId, usize)>,
    /// (turn, combat of the turn, player, total power of the creatures they declared).
    pub attacked_power: Option<(u32, u32, PlayerId, i32)>,
    /// Per player: (turn, spells with {X} in their mana cost cast that turn).
    pub x_spells: Seats<(u32, u32)>,
    /// The last turn a land card was put into each player's graveyard.
    pub land_turn: Seats<u32>,
    /// "When you next cast a spell with {X} this turn": (player, turn, source, trigger index).
    pub next_x: Vec<(PlayerId, u32, ObjId, usize)>,
    /// The cards an effect exiled, one of which is being chosen.
    pub exiled: Vec<ObjId>,
    /// Cards playable until their player's next end step: (card, zcc, player, that turn).
    pub until_end_step: Vec<(ObjId, u32, PlayerId, u32)>,
    /// Delayed triggers for the next end step: (source, trigger index, controller, the creature, its
    /// zcc, the turn set up, whether that was during an end step already).
    pub next_end_step: Vec<(ObjId, usize, PlayerId, ObjId, u32, u32, bool)>,
    /// The attackers last declared.
    pub attacks: Vec<W4cP910Attack>,
}

/// The trigger's own event data.
#[derive(Clone, Copy, Default)]
struct About {
    extra: Option<ObjId>,
    /// Slot 0 when that filter is `triggering`.
    slot: Option<ObjId>,
    player: Option<PlayerId>,
    amount: i32,
}

impl Game {
    pub(super) fn w4cp910_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| {
            f.mana_ext.w4c_p910 != W4cP910Ext::default()
                || f.triggers.iter().any(|t| {
                    matches!(t.when, When::W4cP910(_))
                        || matches!(t.ability.condition, Some(Condition::W4cP910(_)))
                })
        };
        self.w4cp910.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    // ---- Watchers ----

    fn w4cp910_triggers_of(&self, x: ObjId) -> Vec<(usize, W4cP910When)> {
        if self.lost_abilities(x) {
            return Vec::new();
        }
        let whens = self.def_of(x).triggers.iter().enumerate();
        whens
            .filter_map(|(n, t)| match t.when {
                When::W4cP910(w) => Some((n, w)),
                _ => None,
            })
            .collect()
    }

    /// `p`'s permanents with this lane's triggers.
    fn w4cp910_watchers(&self, p: PlayerId) -> Vec<Watcher> {
        self.permanents(p)
            .flat_map(|x| {
                let level = self.class_level(x);
                self.w4cp910_triggers_of(x)
                    .into_iter()
                    .map(move |(n, w)| (x, n, w, level))
            })
            .collect()
    }

    /// `w4cp910_watchers`, and those of `p`'s that left the battlefield in this same event.
    fn w4cp910_watchers_back(&self, p: PlayerId) -> Vec<Watcher> {
        let mut v = self.w4cp910_watchers(p);
        for l in &self.w4cp910.left {
            if l.controller == p && self.obj(l.id).zone != Zone::Battlefield {
                v.extend(l.triggers.iter().map(|&(n, w)| (l.id, n, w, l.level)));
            }
        }
        v
    }

    fn w4cp910_push(&mut self, p: PlayerId, x: ObjId, n: usize, a: About) {
        let before = self.triggered.len();
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: a.extra,
            about: a.player,
            amount: a.amount,
            ..Game::casting(x, p)
        });
        if let Some(id) = a.slot {
            self.fill_triggering(before, id);
        }
    }

    /// Pushes a "one or more" trigger unless it already triggered for this event.
    fn w4cp910_push_once(&mut self, p: PlayerId, x: ObjId, n: usize, a: About) {
        if !self.w4cp910.batched.contains(&(x, n)) {
            self.w4cp910.batched.push((x, n));
            self.w4cp910_push(p, x, n, a);
        }
    }

    /// Whether `c` is what a trigger controlled by `q` looks for.
    fn w4cp910_is(&self, c: ObjId, q: PlayerId, what: W4cP910What) -> bool {
        match what {
            W4cP910What::Any => true,
            W4cP910What::Nontoken => !self.is_token(c),
            W4cP910What::Flying => self.keywords(c).has(Keywords::FLYING),
            W4cP910What::Modified => self.lph_is_modified(c),
            W4cP910What::PowerAtMost(n) => self.power(c) <= n,
            W4cP910What::Color(k) => self.colors_of(c)[k as usize],
            W4cP910What::PlusCounter => self.obj(c).counters > 0,
            W4cP910What::AnyCounter => !self.w3ch_counters(c).is_empty(),
            W4cP910What::CreatureOf(subs) => {
                self.types_of(c).creature && subs.iter().any(|s| self.has_subtype(c, s))
            }
            W4cP910What::Commander => self.is_commander(c) && self.obj(c).controller == q,
            W4cP910What::CreatureOrPlaneswalker => {
                let t = self.types_of(c);
                t.creature || t.planeswalker
            }
        }
    }

    // ---- One event at a time ----

    /// The current event is over: the triggers about all of it, then a clean slate.
    pub(super) fn w4cp910_flush(&mut self) {
        self.w4cp910_life_event();
        self.w4cp910.left.clear();
        self.w4cp910.batched.clear();
    }

    /// The life lost in the current event is all counted (Ob Nixilis, Captive Kingpin). A payment of
    /// life, and each land tapped for mana that hurts, is an event of its own.
    ///
    /// Our reading, which no ruling covers: if one opponent loses exactly 1 life while another loses
    /// more, it triggers, once, for the one who lost exactly 1.
    pub(super) fn w4cp910_life_event(&mut self) {
        let lost = std::mem::take(&mut self.w4cp910.life_lost);
        if lost.iter().any(|e| e.1 == 1) {
            for q in self.seats() {
                // "one or more opponents each lose exactly 1 life"
                if !lost.iter().any(|&(r, n)| r != q && n == 1) {
                    continue;
                }
                for (x, n, w, _) in self.w4cp910_watchers(q) {
                    if w == W4cP910When::OpponentsLoseExactlyOneLife {
                        self.w4cp910_push(q, x, n, About::default());
                    }
                }
            }
        }
    }

    pub(super) fn w4cp910_lost_life(&mut self, p: PlayerId, n: i32) {
        if n <= 0 {
            return;
        }
        match self.w4cp910.life_lost.iter_mut().find(|e| e.0 == p) {
            Some(e) => e.1 += n,
            None => self.w4cp910.life_lost.push((p, n)),
        }
    }

    // ---- Zone changes ----

    /// `id` is about to leave the battlefield.
    pub(super) fn w4cp910_leaving(&mut self, id: ObjId) {
        let controller = self.obj(id).controller;
        if let Some(k) = self.w4cp910.attacks.iter().position(|e| e.id == id) {
            self.w4cp910.attacks[k] = self.w4cp910_attack(self.w4cp910.attacks[k]);
        }
        let t = self.types_of(id);
        let mut subtypes: Vec<&'static str> = Vec::new();
        let own = self.w4cp910_triggers_of(id).into_iter().map(|e| e.1);
        let watching = self.w4cp910_watchers_back(controller).into_iter().map(|e| e.2);
        for w in watching.chain(own) {
            if let W4cP910When::YouSacrifice { subtypes: subs, .. } = w {
                for &s in subs {
                    if !subtypes.contains(&s) && self.has_subtype(id, s) {
                        subtypes.push(s);
                    }
                }
            }
        }
        self.w4cp910.left.push(W4cP910Left {
            id,
            controller,
            creature: t.creature,
            artifact: t.artifact,
            subtypes,
            triggers: self.w4cp910_triggers_of(id),
            level: self.class_level(id),
        });
    }

    /// `id` moved (its zone-change triggers are being gathered).
    pub(super) fn w4cp910_moved(&mut self, id: ObjId, from: Zone, to: Zone, last_controller: PlayerId) {
        if to == Zone::Battlefield
            && from != Zone::Battlefield
            && self.is_token(id)
            && !self.lpjn.not_created
            && self.types_of(id).creature
        {
            let p = self.obj(id).controller;
            for (x, n, w, _) in self.w4cp910_watchers(p) {
                if w == W4cP910When::YouCreateCreatureTokens {
                    self.w4cp910_push_once(p, x, n, About::default());
                }
            }
        }
        if to != Zone::Graveyard {
            return;
        }
        if from == Zone::Battlefield {
            let left = self.w4cp910.left.iter().rev().find(|l| l.id == id);
            if left.is_some_and(|l| l.artifact) {
                for q in self.opponents(last_controller) {
                    for (x, n, w, level) in self.w4cp910_watchers_back(q) {
                        if matches!(w, W4cP910When::OpponentArtifactDies { level: l } if level >= l) {
                            self.w4cp910_push(q, x, n, About::default());
                        }
                    }
                }
            }
        }
        if from == Zone::Library {
            let owner = self.obj(id).owner;
            for (n, w) in self.w4cp910_triggers_of(id) {
                if w == W4cP910When::ThisMilled {
                    self.w4cp910_push(owner, id, n, About::default());
                }
            }
        }
        if !self.is_token(id) && self.def_of(id).types.land {
            let (p, turn) = (self.obj(id).owner, self.turn);
            if self.w4cp910.land_turn[p] != turn {
                self.w4cp910.land_turn[p] = turn;
                for (x, n, w, _) in self.w4cp910_watchers(p) {
                    if w == W4cP910When::FirstLandsToYourGraveyardEachTurn {
                        self.w4cp910_push(p, x, n, About::default());
                    }
                }
            }
        }
    }

    /// `id` just entered: the stun counters it enters with (CR 614.1c).
    pub(super) fn w4cp910_entered(&mut self, id: ObjId) {
        let n = self.def_of(id).mana_ext.w4c_p910.enters_with_stun;
        let p = self.obj(id).controller;
        self.w3ch_put(p, id, STUN, n as i32);
    }

    /// `p` sacrificed `id` (already moved): once for each object sacrificed.
    pub(super) fn w4cp910_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        let Some(l) = self.w4cp910.left.iter().rev().find(|l| l.id == id).cloned() else {
            return;
        };
        for (x, n, w, _) in self.w4cp910_watchers_back(p) {
            let W4cP910When::YouSacrifice {
                creature,
                subtypes,
                once_each_turn,
            } = w
            else {
                continue;
            };
            let fits = (creature && l.creature) || subtypes.iter().any(|s| l.subtypes.contains(s));
            if fits && (!once_each_turn || self.first_trigger_this_turn(x, n)) {
                self.w4cp910_push(p, x, n, About::default());
            }
        }
    }

    // ---- Combat ----

    /// What `a`, just declared, attacks.
    fn w4cp910_attacked_by(&self, a: ObjId) -> Option<Chosen> {
        let c = self.combat.as_ref()?;
        match c.at_planeswalker.iter().find(|e| e.0 == a) {
            Some(&(_, w)) => {
                let here = self.obj(w).zone == Zone::Battlefield && self.types_of(w).planeswalker;
                here.then(|| Chosen::Object(w, self.obj(w).zcc))
            }
            None => self.lpo_attacked_player(a).map(Chosen::Player),
        }
    }

    /// The declared attacker `e` as it is now, or as it last was if it has left combat or the
    /// battlefield.
    fn w4cp910_attack(&self, mut e: W4cP910Attack) -> W4cP910Attack {
        if self.obj(e.id).zone == Zone::Battlefield && self.obj(e.id).zcc == e.zcc {
            e.controller = self.obj(e.id).controller;
            let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&e.id));
            if attacking {
                // If the planeswalker is gone, `e.at` still names it as it was: no longer there.
                e.at = self.w4cp910_attacked_by(e.id).or(e.at);
            }
        }
        e
    }

    /// The attacker `c` that an attack trigger is about.
    fn w4cp910_attack_of(&self, c: ObjId) -> Option<W4cP910Attack> {
        let e = self.w4cp910.attacks.iter().find(|e| e.id == c)?;
        Some(self.w4cp910_attack(*e))
    }

    /// Whether the Aura `x` can enchant player `q` (CR 303.4j): as its enchant ability says, and not
    /// if `q` has protection from it (CR 702.16c).
    fn w4cp910_can_enchant(&self, x: ObjId, q: PlayerId) -> bool {
        let p = self.obj(x).controller;
        let enchant = self.def_of(x).spell.as_ref().and_then(|a| a.targets.first());
        enchant.is_none_or(|f| f.players && Game::controller_ok(f.controller, p, q))
            && self.player_protected_until[q].is_none_or(|until| self.turn >= until)
            && !self.protects_from_chosen_type(q, x)
            && !(self.lppc.chaos_game && self.lpl_player_protected(q, p))
            && !(self.grpd.on && self.grpd_player_protected(q, p))
    }

    /// Attackers were just declared (at least one).
    pub(super) fn w4cp910_attacks_declared(&mut self) {
        let Some(attackers) = self.combat.as_ref().map(|c| c.attackers.clone()) else {
            return;
        };
        let active = self.active;
        let total: i32 = attackers.iter().map(|&a| self.power(a)).sum();
        self.w4cp910.attacked_power = Some((self.turn, self.combats_this_turn as u32, active, total));
        self.w4cp910.attacks = attackers
            .iter()
            .map(|&a| W4cP910Attack {
                id: a,
                zcc: self.obj(a).zcc,
                controller: self.obj(a).controller,
                at: self.w4cp910_attacked_by(a),
            })
            .collect();
        // Whom each attacks: a player, not a planeswalker or battle (CR 508.1b).
        let at: Vec<Option<PlayerId>> = attackers.iter().map(|&a| self.lpo_attacked_player(a)).collect();
        for q in self.seats() {
            for (x, n, w, level) in self.w4cp910_watchers(q) {
                match w {
                    W4cP910When::Attacks {
                        yours,
                        at: whom,
                        what,
                        another,
                    } => {
                        if yours && q != active {
                            continue;
                        }
                        for (i, &a) in attackers.iter().enumerate() {
                            let there = match whom {
                                W4cP910At::Anything => true,
                                W4cP910At::YourOpponent => at[i].is_some_and(|r| r != q),
                                W4cP910At::EnchantedPlayer => {
                                    at[i].is_some() && at[i] == self.obj(x).enchanted_player
                                }
                            };
                            if there && !(another && a == x) && self.w4cp910_is(a, q, what) {
                                let about = About {
                                    extra: Some(a),
                                    slot: Some(a),
                                    player: Some(self.defending_player(a)),
                                    amount: 0,
                                };
                                self.w4cp910_push(q, x, n, about);
                            }
                        }
                    }
                    W4cP910When::AttacksAlone { what, or_this } => {
                        if let (&[a], true) = (attackers.as_slice(), q == active) {
                            if (or_this && a == x) || self.w4cp910_is(a, q, what) {
                                let about = About {
                                    extra: Some(a),
                                    slot: Some(a),
                                    player: Some(self.defending_player(a)),
                                    amount: 0,
                                };
                                self.w4cp910_push(q, x, n, about);
                            }
                        }
                    }
                    W4cP910When::YouAttackWith {
                        what,
                        at_least,
                        once_each_turn,
                    } => {
                        let k = attackers.iter().filter(|&&a| self.w4cp910_is(a, q, what)).count();
                        if q == active
                            && k >= at_least as usize
                            && (!once_each_turn || self.first_trigger_this_turn(x, n))
                        {
                            self.w4cp910_push(q, x, n, About::default());
                        }
                    }
                    W4cP910When::YouAttackWhileTotalPower(k) => {
                        if q == active && self.w4cp910_total_power(q) >= k {
                            self.w4cp910_push(q, x, n, About::default());
                        }
                    }
                    W4cP910When::PlayerAttacksYou { while_monarch } => {
                        let monarch = self.monarch.is_some_and(|m| m.0 == q);
                        if q != active && at.contains(&Some(q)) && (monarch || !while_monarch) {
                            let about = About {
                                player: Some(active),
                                ..About::default()
                            };
                            self.w4cp910_push(q, x, n, about);
                        }
                    }
                    W4cP910When::OpponentsAttacked { level: l } => {
                        if level >= l && at.iter().flatten().any(|&r| r != q) {
                            self.w4cp910_push(q, x, n, About::default());
                        }
                    }
                    W4cP910When::YouAttackEnchantedPlayer => {
                        let r = self.obj(x).enchanted_player;
                        if q == active && r.is_some() && at.contains(&r) {
                            let about = About {
                                player: r,
                                ..About::default()
                            };
                            self.w4cp910_push(q, x, n, about);
                        }
                    }
                    W4cP910When::EquippedAttacksOrBlocks => {
                        for &a in &attackers {
                            self.w4cp910_equipped(q, x, n, a);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Trigger `n` of the Equipment `x` if it's attached to `c`, which attacks or blocks. "It" is
    /// that creature as it is now: `extra`, with its zone-change count as the amount.
    fn w4cp910_equipped(&mut self, q: PlayerId, x: ObjId, n: usize, c: ObjId) {
        let zcc = self.obj(c).zcc;
        if self.obj(x).attached_to == Some((c, zcc)) {
            let about = About {
                extra: Some(c),
                amount: zcc as i32,
                ..About::default()
            };
            self.w4cp910_push(q, x, n, about);
        }
    }

    /// `b` was declared as a blocker (once, however many creatures it blocks).
    pub(super) fn w4cp910_blocks(&mut self, b: ObjId) {
        for q in self.seats() {
            for (x, n, w, _) in self.w4cp910_watchers(q) {
                if w == W4cP910When::EquippedAttacksOrBlocks {
                    self.w4cp910_equipped(q, x, n, b);
                }
            }
        }
    }

    /// `a` and `b` just fought (CR 701.14).
    pub(super) fn w4cp910_fought(&mut self, a: ObjId, b: ObjId) {
        for c in [a, b] {
            let p = self.obj(c).controller;
            for (x, n, w, _) in self.w4cp910_watchers(p) {
                if w == W4cP910When::YourCreatureFights {
                    let about = About {
                        extra: Some(c),
                        slot: Some(c),
                        ..About::default()
                    };
                    self.w4cp910_push(p, x, n, about);
                }
            }
        }
    }

    /// A crew ability of `v` resolved: it "becomes crewed" (CR 702.122e).
    pub(super) fn w4cp910_crewed(&mut self, v: ObjId) {
        self.fire_source(v, When::W4cP910(W4cP910When::ThisBecomesCrewed));
    }

    // ---- Spells and abilities ----

    /// `item`, a spell (a copy too) or ability, has its targets: each object once.
    pub(super) fn w4cp910_targeted(&mut self, item: &StackItem) {
        let by = item.controller;
        let spell = matches!(item.kind, StackKind::Spell | StackKind::SpellCopy);
        let mut seen: Vec<ObjId> = Vec::new();
        for &t in &item.targets {
            let Chosen::Object(id, _) = t else { continue };
            let (zone, p) = (self.obj(id).zone, self.obj(id).controller);
            if zone != Zone::Battlefield || p == by || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            for (x, n, w, _) in self.w4cp910_watchers(p) {
                let fits = match w {
                    W4cP910When::ThisTargetedByOpponentsSpell => spell && x == id,
                    W4cP910When::ThisTargetedByOpponent => x == id,
                    W4cP910When::YoursTargetedByOpponent(what) => self.w4cp910_is(id, p, what),
                    _ => false,
                };
                if fits {
                    let about = About {
                        extra: Some(item.source),
                        player: Some(by),
                        ..About::default()
                    };
                    self.w4cp910_push(p, x, n, about);
                }
            }
        }
    }

    /// Whether the card `x` is in the graveyard of the player `item` targets first.
    pub(super) fn w4cp910_first_targets_graveyard(&self, item: &StackItem, x: ObjId) -> bool {
        self.obj(x).zone == Zone::Graveyard
            && matches!(item.targets.first(), Some(&Chosen::Player(q)) if q == self.obj(x).owner)
    }

    /// `p` committed a crime (CR 700.13).
    pub(super) fn w4cp910_crime(&mut self, p: PlayerId) {
        let about = About {
            player: Some(p),
            ..About::default()
        };
        for q in self.opponents(p) {
            for (x, n, w, _) in self.w4cp910_watchers(q) {
                if w == W4cP910When::OpponentCommitsCrime {
                    self.w4cp910_push(q, x, n, about);
                }
            }
        }
    }

    /// The spell `item` was cast.
    pub(super) fn w4cp910_cast(&mut self, item: &StackItem) {
        let (p, card, turn) = (item.controller, item.source, self.turn);
        let half = item.mode == Some(OMEN_MODE); // a spell half with its own cost and types
        let room = self.def_of(card).zones.room; // a Room's right door is an enchantment spell
        let t = self.types_of(card);
        let creature = t.creature && !half;
        let instant_or_sorcery = t.instant || t.sorcery || (half && !room);
        let repartee = instant_or_sorcery
            && item.targets.iter().any(|&t| {
                matches!(t, Chosen::Object(id, _)
                    if self.obj(id).zone == Zone::Battlefield && self.types_of(id).creature)
            });
        let face_down = self.obj(card).face_down; // a morph spell has no mana cost (CR 708.2)
        let def = self.def_of(card);
        let cost = match &def.omen {
            Some(o) if half && !def.subsystems.split_card => o.cost,
            _ => self.cast_mana_cost(item),
        };
        let has_x = !face_down && cost.x > 0;
        let mana_value = if face_down {
            0
        } else {
            (cost.mana_value() + cost.x as u32 * item.x as u32) as i32
        };
        let first_noncreature = !creature && self.noncreature_casts[p] == (turn, 1);
        let cascades = self.w4cp910_cascades(card);
        let mut first_x = false;
        if has_x {
            let (t, k) = self.w4cp910.x_spells[p];
            let k = if t == turn { k } else { 0 };
            first_x = k == 0;
            self.w4cp910.x_spells[p] = (turn, k + 1);
        }
        for q in self.seats() {
            for (x, n, w, _) in self.w4cp910_watchers(q) {
                let (fits, amount) = match w {
                    W4cP910When::YouCastSpellTargetingCreature => (q == p && repartee, 0),
                    W4cP910When::YouCastFirstXSpellEachTurn => (q == p && first_x, item.x as i32),
                    W4cP910When::OpponentCastsCreatureSpell => (q != p && creature, 0),
                    W4cP910When::PlayerCastsSpell => (true, 0),
                    W4cP910When::OpponentCastsFirstNoncreature => (q != p && first_noncreature, mana_value),
                    W4cP910When::YouCastArtifactOrCreature => {
                        (q == p && (creature || (t.artifact && !half)), 0)
                    }
                    _ => (false, 0),
                };
                if fits {
                    let about = About {
                        extra: Some(card),
                        player: Some(p),
                        amount,
                        ..About::default()
                    };
                    self.w4cp910_push(q, x, n, about);
                }
            }
        }
        if cascades {
            self.w4cp910_fire_graveyard(p, W4cP910When::YouCastCascadeFromGraveyard);
        }
        if has_x {
            let all = std::mem::take(&mut self.w4cp910.next_x);
            for (q, t, x, n) in all {
                if q == p && t == turn {
                    let about = About {
                        extra: Some(card),
                        amount: item.x as i32,
                        ..About::default()
                    };
                    self.w4cp910_push(p, x, n, about);
                } else if t == turn {
                    self.w4cp910.next_x.push((q, t, x, n));
                }
            }
        }
    }

    /// Whether the spell `card`, just cast, has cascade (CR 702.85): printed, or given by a permanent,
    /// whose trigger about it is waiting.
    fn w4cp910_cascades(&self, card: ObjId) -> bool {
        let cascade = |a: &Ability| a.effects.contains(&Effect::Cascade);
        let own = |w: When| matches!(w, When::CastThisSpell | When::YouCastThis);
        let printed = self
            .def_of(card)
            .triggers
            .iter()
            .any(|t| own(t.when) && cascade(&t.ability));
        printed
            || self
                .triggered
                .iter()
                .any(|i| i.extra == Some(card) && cascade(self.ability_of(i)))
    }

    /// Triggers `w` of the cards in `p`'s graveyard.
    fn w4cp910_fire_graveyard(&mut self, p: PlayerId, w: W4cP910When) {
        for c in self.players[p].graveyard.clone() {
            let whens: Vec<When> = self.def_of(c).triggers.iter().map(|t| t.when).collect();
            for (n, x) in whens.into_iter().enumerate() {
                if x == When::W4cP910(w) {
                    self.w4cp910_push(p, c, n, About::default());
                }
            }
        }
    }

    /// `owner`'s commander entered or attacked.
    pub(super) fn w4cp910_commander_event(&mut self, owner: PlayerId) {
        self.w4cp910_fire_graveyard(owner, W4cP910When::YourCommanderFromGraveyard);
    }

    /// `p` discarded `id`: its card types, wherever it went (CR 701.9, 702.35a).
    pub(super) fn w4cp910_discarded(&mut self, id: ObjId, p: PlayerId) {
        let t = self.def_of(id).types;
        for (x, n, w, _) in self.w4cp910_watchers(p) {
            if let W4cP910When::YouDiscard { creature, land } = w {
                let fits = match (creature, land) {
                    (false, false) => !t.creature && !t.land,
                    _ => (creature && t.creature) || (land && t.land),
                };
                if fits {
                    self.w4cp910_push(p, x, n, About::default());
                }
            }
        }
    }

    /// `n` +1/+1 counters were just put on `id`.
    pub(super) fn w4cp910_plus_counters(&mut self, id: ObjId, n: i32) {
        let now = self.obj(id).counters;
        let p = self.obj(id).controller;
        for (k, w) in self.w4cp910_triggers_of(id) {
            if matches!(w, W4cP910When::PlusCountersReach(m) if now - n < m && m <= now) {
                self.w4cp910_push(p, id, k, About::default());
            }
        }
    }

    /// `p` tapped `id` for mana: "When you next cast a spell with {X} ... this turn" is set up.
    pub(super) fn w4cp910_tapped_for_mana(&mut self, p: PlayerId, id: ObjId) {
        for (n, w) in self.w4cp910_triggers_of(id) {
            if w == W4cP910When::NextXSpellAfterThisMana {
                self.w4cp910.next_x.push((p, self.turn, id, n));
            }
        }
    }

    /// `p` activates a nonmana ability of `id` (its ability `n`; `None`: a loyalty ability), before
    /// its costs are paid. An ability an Aura or Equipment grants is its creature's.
    pub(super) fn w4cp910_activated(&mut self, p: PlayerId, id: ObjId, n: Option<usize>) {
        let granted = n.is_some_and(|n| self.activated_of(id, n).granted_to_attached);
        let src = match self.obj(id).attached_to {
            Some((c, z)) if granted && self.obj(c).zcc == z => c,
            _ => id,
        };
        if self.obj(src).zone != Zone::Battlefield {
            return;
        }
        let t = self.types_of(src);
        for q in self.opponents(p) {
            for (x, k, w, _) in self.w4cp910_watchers(q) {
                let W4cP910When::OpponentActivates {
                    any_permanent,
                    once_each_turn,
                } = w
                else {
                    continue;
                };
                let fits = any_permanent || t.artifact || t.creature || t.land;
                if fits && (!once_each_turn || self.first_trigger_this_turn(x, k)) {
                    let about = About {
                        extra: Some(src),
                        player: Some(p),
                        ..About::default()
                    };
                    self.w4cp910_push(q, x, k, about);
                }
            }
        }
    }

    // ---- The end step ----

    /// `a`'s end step begins.
    pub(super) fn w4cp910_end_step(&mut self, a: PlayerId) {
        let turn = self.turn;
        // "Until your next end step, you may play that card."
        for (c, zcc, p, until) in std::mem::take(&mut self.w4cp910.until_end_step) {
            if p != a || until > turn {
                self.w4cp910.until_end_step.push((c, zcc, p, until));
            } else if self.obj(c).zcc == zcc && self.obj(c).playable == Some((p, until)) {
                self.obj_mut(c).playable = None;
            }
        }
        for e in std::mem::take(&mut self.w4cp910.next_end_step) {
            let (x, n, p, c, zcc, set, late) = e;
            if set == turn && late {
                self.w4cp910.next_end_step.push(e);
                continue;
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: vec![Chosen::Object(c, zcc)],
                ..Game::casting(x, p)
            });
        }
    }

    // ---- Conditions ----

    fn w4cp910_total_power(&self, p: PlayerId) -> i32 {
        self.creatures(p).map(|c| self.power(c)).sum()
    }

    pub(super) fn w4cp910_condition(&self, c: W4cP910Condition, p: PlayerId) -> bool {
        match c {
            W4cP910Condition::YourTotalPowerAtLeast(n) => self.w4cp910_total_power(p) >= n,
            W4cP910Condition::AttackedWithTotalPowerAtLeast(n) => {
                self.w4cp910
                    .attacked_power
                    .is_some_and(|(turn, combat, q, total)| {
                        (turn, combat, q) == (self.turn, self.combats_this_turn as u32, p) && total >= n
                    })
            }
        }
    }

    // ---- Effects ----

    /// Effects that come before the rest of this ability's.
    fn w4cp910_next(&mut self, effects: &[W4cP910Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(Effect::LaneW4cP910(e));
            }
        }
    }

    fn w4cp910_attacker_count(&self) -> u16 {
        self.combat.as_ref().map_or(0, |c| c.attackers.len() as u16)
    }

    pub(super) fn w4cp910_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP910Effect) {
        let (p, src) = (item.controller, item.source);
        let here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
        match e {
            W4cP910Effect::TokenAttackingYourChoice { def } => {
                let from = self.w4cp910_attacker_count();
                // Unless the player chooses otherwise: whom the attacker it triggered for attacks.
                let mut item = item.clone();
                if item.about.is_none() && here && self.combat.is_some() {
                    item.about = Some(self.defending_player(src));
                }
                self.run_effect(&item, legal, Effect::CreateTokensTappedAndAttacking { def, n: 1 });
                self.w4cp910_next(&[W4cP910Effect::ChooseWhatNewAttackersAttack { from }]);
            }
            W4cP910Effect::MayPutFromHandAttackingYourChoice(subtypes) => {
                if !self.creatures_in_hand_with(p, subtypes).is_empty() {
                    let from = self.w4cp910_attacker_count();
                    self.w4cp910_next(&[W4cP910Effect::ChooseWhatNewAttackersAttack { from }]);
                    self.ask(p, Decision::CreatureFromHandAttacking { subtypes });
                }
            }
            W4cP910Effect::ChooseWhatNewAttackersAttack { from } => {
                let new = self
                    .combat
                    .as_ref()
                    .and_then(|c| c.attackers.get(from as usize).copied());
                if let Some(attacker) = new {
                    if self.multi_combat_now() {
                        let q = self.defending_player(attacker); // unless the player chooses another
                        let c = self.combat.as_mut().expect("in combat");
                        if !c.attacked.iter().any(|e| e.0 == attacker) {
                            c.attacked.push((attacker, q));
                        }
                    }
                    self.w4cp910_next(&[W4cP910Effect::ChooseWhatNewAttackersAttack { from: from + 1 }]);
                    // One thing to attack (and `No`): no choice to make.
                    if self.lppa_reselect_actions(attacker).len() > 2 {
                        self.ask(p, Decision::LpPaReselectAttack { attacker });
                    }
                }
            }
            W4cP910Effect::ExileTopChooseOneUntilEndOfYourNextTurn(n) => {
                let mut cards = Vec::new();
                for _ in 0..n {
                    let Some(&c) = self.players[p].library.last() else {
                        break;
                    };
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        cards.push(c);
                    }
                }
                if !cards.is_empty() {
                    self.w4cp910.exiled = cards.clone();
                    self.w4cp910_next(&[W4cP910Effect::ChosenPlayableUntilEndOfYourNextTurn]);
                    self.ask(p, Decision::ChooseExiledToPlay { cards });
                }
            }
            W4cP910Effect::ChosenPlayableUntilEndOfYourNextTurn => {
                // The decision's own turn count is right for two players only.
                let until = self.next_turn_of(p);
                for c in std::mem::take(&mut self.w4cp910.exiled) {
                    if self.obj(c).zone == Zone::Exile && self.obj(c).playable.is_some() {
                        self.obj_mut(c).playable = Some((p, until));
                    }
                }
            }
            W4cP910Effect::ExileTopPlayableUntilYourNextEndStep => {
                if let Some(&c) = self.players[p].library.last() {
                    let until = self.next_end_step_turn(p);
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).playable = Some((p, until));
                        let zcc = self.obj(c).zcc;
                        self.w4cp910.until_end_step.push((c, zcc, p, until));
                    }
                }
            }
            W4cP910Effect::DamageThatPlayerByTheirHand => {
                let q = self.that_player(item);
                let n = self.players[q].hand.len() as i32;
                if n > 0 && !self.has_left(q) {
                    self.deal_damage(src, Target::Player(q), n);
                }
            }
            W4cP910Effect::AttachThisToThatPlayer => {
                let q = self.that_player(item);
                if here && !self.has_left(q) && self.w4cp910_can_enchant(src, q) {
                    self.obj_mut(src).attached_to = None;
                    self.obj_mut(src).enchanted_player = Some(q);
                }
            }
            W4cP910Effect::CounterItUnlessPays(n) => {
                let Some(against) = item.extra else { return };
                let on_stack = self.items.iter().rev().find(|i| i.source == against);
                if let Some(payer) = on_stack.map(|i| i.controller) {
                    let cost = ManaCost {
                        generic: n,
                        ..ManaCost::default()
                    };
                    self.ask(payer, Decision::PayOrCountered { cost, against });
                }
            }
            W4cP910Effect::UntapYourModifiedCreatures => {
                let mine: Vec<ObjId> = self.creatures(p).filter(|&c| self.lph_is_modified(c)).collect();
                for c in mine {
                    self.untap_by_effect(c);
                }
            }
            W4cP910Effect::AdditionalCombatIfFirst => {
                if self.combats_this_turn <= 1 {
                    self.run_effect(item, legal, Effect::AdditionalCombatAfterThisPhase);
                }
            }
            W4cP910Effect::AtNextEndStep { trigger } => {
                if let Some(c) = item.extra {
                    // "it": the creature as it was when the ability triggered (slot 0).
                    let zcc = match item.targets.first() {
                        Some(&Chosen::Object(t, z)) if t == c => z,
                        _ => self.obj(c).zcc,
                    };
                    let late = matches!(self.step, Step::End | Step::Cleanup);
                    let e = (src, trigger as usize, p, c, zcc, self.turn, late);
                    self.w4cp910.next_end_step.push(e);
                }
            }
            W4cP910Effect::ItAndYourSubtypeGain { sub, keywords } => {
                let it = item.extra.filter(|&c| {
                    self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc as i32 == item.amount
                });
                let mut all: Vec<ObjId> = it.into_iter().collect();
                for c in self.permanents(p) {
                    if !all.contains(&c) && self.has_subtype(c, sub) {
                        all.push(c);
                    }
                }
                for c in all {
                    self.w4cp910_until_eot(c, 0, 0, keywords);
                }
            }
            W4cP910Effect::ThisExplores => {
                // CR 701.44c: if it left the battlefield, its controller still does the rest.
                let p = if here { self.obj(src).controller } else { p };
                if self.w5co1.on {
                    self.w5co1_explored(src, p); // "whenever a creature you control explores" (game/w5c_oth1.rs)
                }
                let top = self.players[p].library.last().copied();
                if let Some(c) = top.filter(|&c| self.def_of(c).types.land) {
                    self.move_to(c, Zone::Hand);
                    return;
                }
                if here {
                    self.add_counters(src, 1);
                }
                if top.is_some() {
                    // "put the card back or put it into your graveyard": Yes goes on to that.
                    self.w4cp910_next(&[W4cP910Effect::ExploredToGraveyard]);
                    self.ask(p, Decision::May);
                }
            }
            W4cP910Effect::PumpSlotByYourHand(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let x = self.players[p].hand.len() as i32;
                    self.w4cp910_until_eot(c, x, x, Keywords::NONE);
                }
            }
            W4cP910Effect::EachPlayerCreates { def } => {
                for q in self.apnap() {
                    self.create_token(q, def);
                }
            }
            W4cP910Effect::CreateTappedToken { def } => {
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).tapped = true;
                }
            }
            W4cP910Effect::SlotBecomesArtifactCreature(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    // As a crew ability makes it one, with its printed power and toughness; it isn't
                    // crewed.
                    let (d, turn) = (self.def_of(c), self.turn);
                    let form = (turn, d.power, d.toughness, "Vehicle", Keywords::NONE);
                    self.obj_mut(c).eot_creature = Some(form);
                }
            }
            W4cP910Effect::ItsControllerGainsLife(n) => {
                if let Some(c) = item.extra {
                    // An attacker that has left: its controller as it last was (CR 608.2h).
                    let q = self
                        .w4cp910_attack_of(c)
                        .map_or(self.obj(c).controller, |e| e.controller);
                    if !self.has_left(q) {
                        self.gain_life(q, n);
                    }
                }
            }
            W4cP910Effect::ThatPlayerLosesLife(n) => {
                let q = self.that_player(item);
                if !self.has_left(q) {
                    self.lose_life(q, n);
                }
            }
            W4cP910Effect::ThatPlayerLosesAmount => {
                let q = self.that_player(item);
                if item.amount > 0 && !self.has_left(q) {
                    self.lose_life(q, item.amount);
                }
            }
            W4cP910Effect::MayCastSlotThisTurn(slot) => {
                // "You may cast [it] from your graveyard": nothing else to pay or do.
                let grant = W3cEGrant::Way(W3cEWay::NONE);
                self.w3ce.on = true;
                self.run_effect(
                    item,
                    legal,
                    Effect::LaneW3cE(W3cEEffect::GrantSlot { slot, grant }),
                );
            }
            W4cP910Effect::ShufflesTargetsIntoLibrary => {
                // An illegal player isn't affected (CR 608.2b).
                let player = match item.targets.first() {
                    Some(&Chosen::Player(q)) if legal[0] && !self.has_left(q) => q,
                    _ => return,
                };
                for slot in 1..item.targets.len() {
                    if let Some(c) = Game::slot_object(item, legal, slot as u8) {
                        self.move_to(c, Zone::Library);
                    }
                }
                self.shuffle_library(player);
            }
            W4cP910Effect::StunCounter(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w3ch_put(p, c, STUN, 1);
                }
            }
            W4cP910Effect::ThatPlayerLosesLifePerSpellCast => {
                let q = self.that_player(item);
                let n = self.spells_cast[q] as i32;
                if n > 0 && !self.has_left(q) {
                    self.lose_life(q, n);
                }
            }
            W4cP910Effect::GainHalfAmount => {
                let n = item.amount / 2;
                if n > 0 {
                    self.gain_life(p, n);
                }
            }
            W4cP910Effect::InvestigateAmount { def } => {
                for _ in 0..item.amount {
                    self.run_effect(item, legal, Effect::Investigate { def, n: 1 });
                }
            }
            W4cP910Effect::DamageWhatItAttacks(n) => {
                let at = item
                    .extra
                    .and_then(|c| self.w4cp910_attack_of(c))
                    .and_then(|e| e.at);
                match at {
                    Some(Chosen::Player(q)) if !self.has_left(q) => {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                    // A planeswalker that left isn't attacked any more (CR 506.4c).
                    Some(Chosen::Object(w, z))
                        if self.obj(w).zone == Zone::Battlefield && self.obj(w).zcc == z =>
                    {
                        self.deal_damage(src, Target::Object(w), n);
                    }
                    _ => {}
                }
            }
            W4cP910Effect::ExploredToGraveyard => {
                let p = if here { self.obj(src).controller } else { p };
                if let Some(&c) = self.players[p].library.last() {
                    // Exploring isn't milling (CR 701.44a, 701.17a): no mill trigger or replacement
                    // sees it, and it wasn't "milled this turn".
                    let milled = self.obj(c).milled_turn;
                    self.lpn.not_milling = true;
                    self.move_to(c, Zone::Graveyard);
                    self.lpn.not_milling = false;
                    self.obj_mut(c).milled_turn = milled;
                }
            }
        }
    }

    fn w4cp910_until_eot(&mut self, c: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }
}
