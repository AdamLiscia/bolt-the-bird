//! Push 4 core, lane phases: phasing, additional phases, untapping chosen groups, and one-offs.
//!
//! - **Phasing** (CR 702.26): the permanent an Aura is attached to phases out
//!   ([`W4cPhasesEffect::PhaseOutAttached`]); a permanent, or every creature, phases out until the
//!   source leaves the battlefield (CR 610.4: a duration, so nothing uses the stack and nothing
//!   phases in during an untap step meanwhile).
//! - **Additional phases** (CR 500.8): combat or beginning phases put right after the current main
//!   phase, the newest first, beside the engine's older `extra_combats` and `combats_after_main2`.
//!   When one ends the turn goes on as though the main phase it follows had just ended.
//! - **Untapping a group** ([`W4cPhasesGroup`]), as an effect or during each other player's untap
//!   step (CR 502.3), and "at the beginning of each combat this turn, untap all creatures that
//!   attacked this turn".
//! - **Tokens exiled at the beginning of the next end step**: a delayed trigger on the stack (CR
//!   603.7), for the very tokens made.
//! - One-offs: the simultaneous sacrifice and return (Goblin Welder), "the next instant or sorcery
//!   spell you cast this turn can't be countered", damage divided among only some of a spell's
//!   targets, and statics for a soulbond pair and for other creatures of a color.
//!
//! Everything in the turn structure is behind [`W4cPhasesState::on`], set only by a card with
//! [`W4cPhasesExt::card`], so a game without these cards plays exactly as before.

use super::*;

/// The "player" of a permanent phased out until something leaves: nobody's untap step brings it
/// back (CR 610.4).
const HELD: PlayerId = PlayerId::MAX;

/// A card's lane phases pieces (see [`crate::card::ManaExt::w4c_phases`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cPhasesExt {
    /// This is one of the lane's cards: turns the lane's hooks on. Every card using anything here
    /// must set it.
    pub card: bool,
    /// "Untap [these permanents] during each other player's untap step."
    pub others_untap: Option<W4cPhasesGroup>,
    /// This spell's first N target slots get none of its divided damage (`Ability::divide`).
    pub divide_skips: u8,
    /// An Aura whose abilities still mean the permanent it was attached to after it left (CR
    /// 608.2h).
    pub remembers_attached: bool,
}

/// Permanents a lane phases effect untaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPhasesGroup {
    /// "All green and/or blue creatures you control".
    YourGreenOrBlueCreatures,
    /// "It and all [subtype] you control".
    SourceAndYourSubtype(&'static str),
}

/// An additional phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPhasesPhase {
    Combat,
    /// Untap, upkeep and draw steps (CR 501.1).
    Beginning,
}

/// A number a lane phases effect reads as it resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPhasesAmount {
    Fixed(u8),
    /// The power of the creature that has this granted ability (Elemental Mastery), as it last was
    /// if it left (CR 608.2h).
    GrantedToPower,
    /// The mana spent to cast the triggering spell (CR 601.2h): not convoke, delve or life.
    ManaSpentOnTriggeringSpell,
}

/// Lane phases' effects ([`Effect::LaneW4cPhases`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPhasesEffect {
    /// "Enchanted creature phases out."
    PhaseOutAttached,
    /// The permanent in `slot` phases out until the source leaves the battlefield; `tapped`: "tap
    /// it as it phases in this way".
    PhaseOutUntilSourceLeaves { slot: u8, tapped: bool },
    /// "Untap all creatures, then those creatures phase out until this leaves the battlefield. Put
    /// a time counter on this for each creature that phased out this way."
    UntapAndPhaseOutAllCreaturesUntilSourceLeaves,
    /// "After this main phase, there are N additional [phases]." Nothing outside a main phase.
    AdditionalPhases { phase: W4cPhasesPhase, n: u8 },
    /// "At the beginning of each combat this turn, ...": the source's trigger number `trigger`.
    EachCombatThisTurn { trigger: usize },
    /// "Untap all creatures that attacked this turn", each the same object that attacked.
    UntapCreaturesThatAttacked,
    /// Untap a group.
    Untap(W4cPhasesGroup),
    /// Create `n` tokens, X/X if `xx` is given, exiled at the beginning of the next end step by the
    /// source's trigger number `trigger` (its effect is [`W4cPhasesEffect::ExileNotedTokens`]).
    TokensExiledNextEnd {
        def: usize,
        n: W4cPhasesAmount,
        xx: Option<W4cPhasesAmount>,
        trigger: usize,
    },
    /// "Exile them": the tokens of the batch this delayed trigger is for.
    ExileNotedTokens,
    /// The controller of the artifact in slot 0 simultaneously sacrifices it and returns the card in
    /// slot 1 to the battlefield, if both targets are still legal.
    SwapArtifactWithGraveyard,
    /// "The next instant or sorcery spell you cast this turn can't be countered."
    NextInstantOrSorceryUncounterable,
    /// The divided damage of a spell with [`W4cPhasesExt::divide_skips`].
    DividedDamageAfterSkipped,
}

/// A permanent phased out until `source` leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cPhasesHeld {
    pub object: ObjId,
    pub zcc: u32,
    pub source: ObjId,
    /// It phases in tapped.
    pub tapped: bool,
    /// The turn it phased out.
    pub turn: u32,
}

/// An additional phase still to come after a main phase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cPhasesExtra {
    pub phase: W4cPhasesPhase,
    /// How many `Game::extra_combats` and `Game::combats_after_main2` there already were: more than
    /// that are newer, so they come first (CR 500.8).
    combats: usize,
    after_main2: u8,
}

/// The additional phase in progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cPhasesRunning {
    pub phase: W4cPhasesPhase,
    /// The main phase it was put after, and that phase's `Game::extra_main_resume`.
    after: Step,
    main_resume: Option<Step>,
}

/// Tokens to exile at the beginning of the next end step.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct W4cPhasesBatch {
    id: i32,
    tokens: Vec<(ObjId, u32)>,
    source: ObjId,
    controller: PlayerId,
    trigger: usize,
}

/// Lane phases' state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cPhasesState {
    /// Some object in the game is one of the lane's cards (never cleared).
    pub on: bool,
    pub held: Vec<W4cPhasesHeld>,
    /// Additional phases to come after the current main phase, the newest last.
    pub extra: Vec<W4cPhasesExtra>,
    pub running: Option<W4cPhasesRunning>,
    /// "At the next turn's upkeep" draws (`Game::next_upkeep_draws`) held back during an additional
    /// beginning phase, which is still this turn.
    later_upkeep_draws: Vec<(PlayerId, u8)>,
    /// "At the beginning of each combat this turn": source, trigger number, controller.
    each_combat: Vec<(ObjId, usize, PlayerId)>,
    /// Creatures that attacked this turn, with their zone-change counts.
    attacked: Vec<(ObjId, u32)>,
    /// Players whose next instant or sorcery spell this turn can't be countered.
    uncounterable_next: Vec<PlayerId>,
    /// What an Aura that left was attached to: the Aura, its zone-change count, the permanent, its.
    last_attached: Vec<(ObjId, u32, ObjId, u32)>,
    /// Token batches waiting for the next end step, and those whose trigger has triggered.
    waiting: Vec<W4cPhasesBatch>,
    due: Vec<W4cPhasesBatch>,
    batches: i32,
    /// The mana spent on each spell as it was last cast, and mana from outside the pool and lands
    /// for the spell being cast.
    mana_spent: Vec<(ObjId, u32)>,
    special_mana: u32,
}

impl Game {
    /// Turns the lane's hooks on for its cards.
    pub(super) fn w4c_phases_note_def(&mut self, def: usize) {
        self.w4cphases.on |= self.defs[def].mana_ext.w4c_phases.card;
    }

    pub(super) fn w4c_phases_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cPhasesEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cPhasesEffect::PhaseOutAttached => {
                if let Some((x, zcc)) = self.w4c_phases_attached(item) {
                    if self.obj(x).zcc == zcc && self.battlefield.contains(&x) {
                        let q = self.obj(x).controller;
                        self.phase_out(x, q); // back in its controller's next untap step (CR 502.1)
                    }
                }
            }
            W4cPhasesEffect::PhaseOutUntilSourceLeaves { slot, tapped } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.w4c_phases_source_still_here(item) {
                        self.w4c_phases_hold(x, src, tapped);
                    }
                }
            }
            W4cPhasesEffect::UntapAndPhaseOutAllCreaturesUntilSourceLeaves => {
                let creatures: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature)
                    .collect();
                for &x in &creatures {
                    self.untap_by_effect(x);
                }
                if !self.w4c_phases_source_still_here(item) {
                    return;
                }
                for &x in &creatures {
                    self.w4c_phases_hold(x, src, false);
                }
                let n = creatures.iter().filter(|&&x| self.phased_out_now(x)).count() as i32;
                // (If this is a creature itself, it phased out too: no counters on it, CR 702.26b.)
                if n > 0 && self.battlefield.contains(&src) {
                    let n = self.vorinclex_scale(p, n * self.doubling(self.obj(src).controller));
                    let o = self.obj_mut(src);
                    o.time_counters = (o.time_counters as i32 + n).clamp(0, 255) as u8;
                    self.counters_placed(p, n);
                }
            }
            W4cPhasesEffect::AdditionalPhases { phase, n } => {
                if matches!(self.step, Step::Main1 | Step::Main2) {
                    let extra = W4cPhasesExtra {
                        phase,
                        combats: self.extra_combats.len(),
                        after_main2: self.combats_after_main2,
                    };
                    self.w4cphases
                        .extra
                        .extend(std::iter::repeat_n(extra, n as usize));
                }
            }
            W4cPhasesEffect::EachCombatThisTurn { trigger } => {
                self.w4cphases.each_combat.push((src, trigger, p));
            }
            W4cPhasesEffect::UntapCreaturesThatAttacked => {
                for (x, zcc) in self.w4cphases.attacked.clone() {
                    if self.obj(x).zcc == zcc && self.battlefield.contains(&x) && self.types_of(x).creature {
                        self.untap_by_effect(x);
                    }
                }
            }
            W4cPhasesEffect::Untap(group) => {
                let source = self.still_same_source(item).then_some(src);
                for x in self.w4c_phases_group(group, source, p) {
                    self.untap_by_effect(x);
                }
            }
            W4cPhasesEffect::TokensExiledNextEnd { def, n, xx, trigger } => {
                let n = self.w4c_phases_amount(item, n);
                let size = xx.map(|a| self.w4c_phases_amount(item, a));
                let mut tokens = Vec::new();
                for _ in 0..n {
                    if self.is_over() {
                        break;
                    }
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        if let Some(x) = size {
                            self.obj_mut(t).copy_base_pt = Some((x, x));
                        }
                        tokens.push((t, self.obj(t).zcc));
                    }
                }
                if !tokens.is_empty() {
                    let st = &mut self.w4cphases;
                    st.batches += 1;
                    let id = st.batches;
                    st.waiting.push(W4cPhasesBatch {
                        id,
                        tokens,
                        source: src,
                        controller: p,
                        trigger,
                    });
                }
            }
            W4cPhasesEffect::ExileNotedTokens => {
                let batch = self.w4cphases.due.iter().find(|b| b.id == item.amount).cloned();
                if let Some(b) = batch {
                    self.w4c_phases_exile_batch(&b);
                }
            }
            W4cPhasesEffect::SwapArtifactWithGraveyard => {
                let (Some(a), Some(c)) = (
                    Game::slot_object(item, legal, 0),
                    Game::slot_object(item, legal, 1),
                ) else {
                    return; // "If both targets are still legal"
                };
                let q = self.obj(a).controller;
                // Both at once: what keeps the card in the graveyard still does if it's the artifact
                // being sacrificed (Grafdigger's Cage). Then the sacrifice first, so neither sees the
                // other leave or enter (CR 603.6a, 603.10a).
                let stuck = (self.lppb.lock_seen && self.lppb_caged(c)) || self.lppd_jailed(c);
                if !self.cant_be_sacrificed(a) {
                    self.move_to(a, Zone::Graveyard);
                    self.sacrificed(a, q);
                }
                if !stuck {
                    self.move_to_under(c, q);
                }
            }
            W4cPhasesEffect::NextInstantOrSorceryUncounterable => {
                self.w4cphases.uncounterable_next.push(p);
            }
            W4cPhasesEffect::DividedDamageAfterSkipped => {
                let skip = self.def_of(src).mana_ext.w4c_phases.divide_skips as usize;
                for (i, &n) in item.division.iter().enumerate() {
                    let slot = i + skip;
                    match item.targets.get(slot) {
                        Some(&Chosen::Object(x, _)) if legal[slot] => {
                            self.deal_damage(src, Target::Object(x), n as i32);
                        }
                        Some(&Chosen::Player(q)) if legal[slot] => {
                            self.deal_damage(src, Target::Player(q), n as i32);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn w4c_phases_amount(&self, item: &StackItem, a: W4cPhasesAmount) -> i32 {
        let n = match a {
            W4cPhasesAmount::Fixed(n) => n as i32,
            W4cPhasesAmount::GrantedToPower => {
                let Some(c) = item.extra else { return 0 };
                let gone = self
                    .w4c_phases_attached(item)
                    .is_some_and(|(x, zcc)| x == c && self.obj(c).zcc != zcc);
                if gone || self.obj(c).zone != Zone::Battlefield {
                    self.obj(c).last_power
                } else {
                    self.power(c)
                }
            }
            W4cPhasesAmount::ManaSpentOnTriggeringSpell => item
                .extra
                .and_then(|s| self.w4cphases.mana_spent.iter().find(|e| e.0 == s))
                .map_or(0, |e| e.1 as i32),
        };
        n.max(0)
    }

    /// The item's source is on the battlefield, phased out or not, as the object it was: a duration
    /// that ends as it leaves hasn't ended before it began (CR 610.4a).
    fn w4c_phases_source_still_here(&self, item: &StackItem) -> bool {
        self.still_same_source(item) && self.obj(item.source).zone == Zone::Battlefield
    }

    fn w4c_phases_group(&self, g: W4cPhasesGroup, source: Option<ObjId>, p: PlayerId) -> Vec<ObjId> {
        match g {
            W4cPhasesGroup::YourGreenOrBlueCreatures => self
                .creatures(p)
                .filter(|&x| {
                    let c = self.colors_of(x);
                    c[1] || c[4]
                })
                .collect(),
            W4cPhasesGroup::SourceAndYourSubtype(sub) => {
                let source = source.filter(|x| self.battlefield.contains(x));
                let rest = self
                    .permanents(p)
                    .filter(|&x| Some(x) != source && self.has_subtype(x, sub));
                source.into_iter().chain(rest).collect()
            }
        }
    }

    // ------------------------------------------------------------ phasing

    /// What the item's source, an Aura, is attached to, or was as it left (CR 608.2h).
    fn w4c_phases_attached(&self, item: &StackItem) -> Option<(ObjId, u32)> {
        if self.still_same_source(item) && self.obj(item.source).zone == Zone::Battlefield {
            return self.obj(item.source).attached_to;
        }
        self.w4cphases
            .last_attached
            .iter()
            .find(|e| e.0 == item.source && item.source_zcc.is_none_or(|z| z == e.1))
            .map(|e| (e.2, e.3))
    }

    /// `x` and what's attached to it phase out until `source` leaves.
    fn w4c_phases_hold(&mut self, x: ObjId, source: ObjId, tapped: bool) {
        if !self.battlefield.contains(&x) {
            return;
        }
        let before = self.phased_out.len();
        self.phase_out(x, HELD);
        let turn = self.turn;
        for i in before..self.phased_out.len() {
            let object = self.phased_out[i].0;
            let zcc = self.obj(object).zcc;
            self.w4cphases.held.push(W4cPhasesHeld {
                object,
                zcc,
                source,
                tapped: tapped && object == x,
                turn,
            });
        }
    }

    /// `x` just phased out: a paired creature is no longer paired (CR 702.26b, 702.95e).
    pub(super) fn w4c_phases_phased_out(&mut self, x: ObjId) {
        if let Some((y, _)) = self.obj_mut(x).paired_with.take() {
            if self.obj(y).paired_with.is_some_and(|e| e.0 == x) {
                self.obj_mut(y).paired_with = None;
            }
        }
    }

    /// `id` is leaving the battlefield, still attached to what it was.
    pub(super) fn w4c_phases_leaving(&mut self, id: ObjId) {
        if !self.def_of(id).mana_ext.w4c_phases.remembers_attached {
            return;
        }
        let o = self.obj(id);
        if let Some((x, xzcc)) = o.attached_to {
            let entry = (id, o.zcc, x, xzcc);
            self.w4cphases.last_attached.retain(|e| e.0 != id);
            self.w4cphases.last_attached.push(entry);
        }
    }

    /// `id` left the battlefield: what was phased out until then phases in at once (CR 610.4).
    pub(super) fn w4c_phases_left(&mut self, id: ObjId) {
        if !self.w4cphases.held.iter().any(|h| h.source == id) {
            return;
        }
        let (back, still): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4cphases.held)
            .into_iter()
            .partition(|h| h.source == id);
        self.w4cphases.held = still;
        let turn = self.turn;
        for h in back {
            let x = h.object;
            let listed = self.phased_out.iter().position(|e| *e == (x, HELD));
            let Some(at) = listed.filter(|_| self.obj(x).zcc == h.zcc) else {
                continue; // it left the game with its owner
            };
            self.phased_out.remove(at);
            let left = self.has_left(self.obj(x).controller);
            let o = self.obj_mut(x);
            o.tapped |= h.tapped;
            if h.turn < turn {
                o.damage = 0; // CR 514.2: phased-out permanents too
                o.deathtouched = false;
            }
            if left {
                o.controller = o.owner; // CR 800.4a
                o.since_turn = turn;
            }
            self.battlefield.push(x);
            self.lppa_watch_enter(x); // as the untap step's phasing in
            self.resync_static_source(x);
        }
    }

    // ------------------------------------------------------------ additional phases

    /// A step is ending: starts the next additional phase if one is due. False: the turn goes on as
    /// usual from `self.step`.
    pub(super) fn w4c_phases_end_step(&mut self) -> bool {
        if let Some(run) = self.w4cphases.running {
            let over = match (run.phase, self.step) {
                // "After this phase, there is an additional combat phase" (Godo) comes first.
                (W4cPhasesPhase::Combat, Step::EndCombat) => self.combats_after_this_phase == 0,
                (W4cPhasesPhase::Beginning, Step::Draw) => true,
                // "Skip your draw step."
                (W4cPhasesPhase::Beginning, Step::Upkeep) => {
                    self.extra_upkeeps == 0
                        && self
                            .permanents(self.active)
                            .any(|x| self.def_of(x).skip_draw_step && !self.lost_abilities(x))
                }
                _ => false,
            };
            if !over {
                return false;
            }
            self.w4c_phases_phase_over();
            self.step = run.after;
            self.extra_main_resume = run.main_resume;
        }
        if !matches!(self.step, Step::Main1 | Step::Main2) {
            return false;
        }
        let Some(&next) = self.w4cphases.extra.last() else {
            return false;
        };
        // CR 500.8: the most recently created phase occurs first.
        let after_main2 = self.step == Step::Main2 && self.extra_main_resume.is_none();
        if self.extra_combats.len() > next.combats
            || (after_main2 && self.combats_after_main2 > next.after_main2)
        {
            return false;
        }
        self.w4cphases.extra.pop();
        self.w4cphases.running = Some(W4cPhasesRunning {
            phase: next.phase,
            after: self.step,
            main_resume: self.extra_main_resume.take(),
        });
        match next.phase {
            W4cPhasesPhase::Combat => self.enter(Step::BeginCombat),
            W4cPhasesPhase::Beginning => self.w4c_phases_beginning(),
        }
        true
    }

    /// An additional beginning phase: the untap step, then the usual upkeep and draw steps. What the
    /// engine's untap and upkeep steps take as the start of a turn is kept for this one.
    fn w4c_phases_beginning(&mut self) {
        let (a, turn) = (self.active, self.turn);
        // "At the beginning of your next upkeep", set up this turn: this one (the engine waits for a
        // later turn). "The next turn's upkeep" isn't this one.
        for e in &mut self.delayed_next_upkeep {
            if e.2 == a && e.3 == turn {
                e.3 = turn.saturating_sub(1);
            }
        }
        self.w4cphases.later_upkeep_draws = std::mem::take(&mut self.next_upkeep_draws);
        self.lp_c.draw_step_first_turn = 0; // Notion Thief: the first draw in each draw step
        let lands = self.players[a].lands_played; // CR 305.2: per turn
        let until_next_turn = self.lppa.combat_damage_draws.clone();
        self.enter(Step::Untap);
        self.players[a].lands_played = lands;
        self.lppa.combat_damage_draws = until_next_turn;
    }

    fn w4c_phases_phase_over(&mut self) {
        self.w4cphases.running = None;
        let mut later = std::mem::take(&mut self.w4cphases.later_upkeep_draws);
        later.append(&mut self.next_upkeep_draws);
        self.next_upkeep_draws = later;
    }

    /// A new turn begins, before its untap step.
    pub(super) fn w4c_phases_turn_began(&mut self) {
        self.w4c_phases_phase_over(); // the turn may have ended during one
        let st = &mut self.w4cphases;
        st.extra.clear();
        st.each_combat.clear();
        st.attacked.clear();
        st.uncounterable_next.clear();
        st.due.clear();
    }

    // ------------------------------------------------------------ untapping

    pub(super) fn w4c_phases_attacked(&mut self, c: ObjId) {
        let entry = (c, self.obj(c).zcc);
        if !self.w4cphases.attacked.contains(&entry) {
            self.w4cphases.attacked.push(entry);
        }
    }

    /// The beginning of combat: "at the beginning of each combat this turn" (CR 603.7).
    pub(super) fn w4c_phases_begin_combat(&mut self) {
        for (src, n, p) in self.w4cphases.each_combat.clone() {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(src, p)
            });
        }
    }

    /// Another player's untap step: `o` untaps their "during each other player's untap step" groups.
    pub(super) fn w4c_phases_others_untap(&mut self, o: PlayerId) {
        let groups: Vec<(ObjId, W4cPhasesGroup)> = self
            .permanents(o)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).mana_ext.w4c_phases.others_untap.map(|g| (x, g)))
            .collect();
        if groups.is_empty() {
            return;
        }
        let mut all: Vec<ObjId> = Vec::new();
        for (src, g) in groups {
            for x in self.w4c_phases_group(g, Some(src), o) {
                if !all.contains(&x) {
                    all.push(x);
                }
            }
        }
        // Everything untaps at once (CR 502.3), so a stunned one another such effect (Seedborn Muse,
        // Drumbellower) reached has lost its counter already.
        let every = self
            .permanents(o)
            .any(|x| self.def_of(x).untaps_on_others_untap && !self.lost_abilities(x));
        let creatures = self
            .permanents(o)
            .any(|x| self.def_of(x).creatures_untap_on_others_untap && !self.lost_abilities(x))
            || (self.grpc.on && self.grpc_room_untap(o));
        for x in all {
            // "Doesn't untap during your untap step" says nothing about this one; "can't become
            // untapped" does.
            if !self.obj(x).tapped || self.attached_aura_has(x, |d| d.enchanted_cant_become_untapped) {
                continue;
            }
            if self.obj(x).stun > 0 {
                if !every && !(creatures && self.types_of(x).creature) {
                    self.obj_mut(x).stun -= 1; // CR 122.1d
                }
                continue;
            }
            self.obj_mut(x).tapped = false;
            self.became_untapped(x);
            let zcc = self.obj(x).zcc;
            let gear: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&e| self.obj(e).attached_to == Some((x, zcc)))
                .collect();
            for e in gear {
                self.fire_source(e, When::EquippedBecomesUntapped);
            }
        }
    }

    // ------------------------------------------------------------ tokens for one turn

    /// The beginning of the end step: the delayed triggers for the tokens made since the last one.
    pub(super) fn w4c_phases_end_step_began(&mut self) {
        for b in std::mem::take(&mut self.w4cphases.waiting) {
            let exile = Effect::LaneW4cPhases(W4cPhasesEffect::ExileNotedTokens);
            let has = self
                .def_of(b.source)
                .triggers
                .get(b.trigger)
                .is_some_and(|t| t.ability.effects.contains(&exile));
            if has {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(b.trigger),
                    amount: b.id,
                    ..Game::casting(b.source, b.controller)
                });
                self.w4cphases.due.push(b);
            } else {
                // The source was a copy and isn't any more: nothing to put on the stack from.
                self.w4c_phases_exile_batch(&b);
            }
        }
    }

    fn w4c_phases_exile_batch(&mut self, b: &W4cPhasesBatch) {
        for &(t, zcc) in &b.tokens {
            if self.obj(t).zcc == zcc && self.battlefield.contains(&t) {
                self.move_to(t, Zone::Exile);
            }
        }
    }

    // ------------------------------------------------------------ spells

    /// Mana from outside the pool and the player's permanents (restricted mana, an assisting
    /// player's) that paid part of `cost`, leaving `left`.
    pub(super) fn w4c_phases_special_mana(&mut self, spell: PayFor, cost: &ManaCost, left: &ManaCost) {
        if let PayFor::Spell(c) | PayFor::OmenSpell(c) = spell {
            let paid = cost.mana_value().saturating_sub(left.mana_value());
            self.w4cphases.special_mana += paid + self.lppb_assist_credit(c) as u32;
        }
    }

    /// `p` cast `card`: the mana spent on it, and "the next instant or sorcery spell you cast this
    /// turn can't be countered".
    pub(super) fn w4c_phases_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let direct = self
            .spent_sources
            .iter()
            .find(|e| e.0 == card)
            .map_or(0, |e| e.1.len() as u32);
        let spent = direct + std::mem::take(&mut self.w4cphases.special_mana);
        self.w4cphases.mana_spent.retain(|e| e.0 != card);
        self.w4cphases.mana_spent.push((card, spent));
        let t = self.types_of(card);
        if (t.instant || t.sorcery) && self.w4cphases.uncounterable_next.contains(&p) {
            self.w4cphases.uncounterable_next.retain(|&q| q != p);
            self.obj_mut(card).cast_uncounterable = true;
        }
    }

    /// How many of `n` targets (or of the targets still to be given a share) of `item` its damage is
    /// divided among.
    pub(super) fn w4c_phases_divided(&self, item: &StackItem, n: usize) -> usize {
        if !self.w4cphases.on || !matches!(item.kind, StackKind::Spell | StackKind::SpellCopy) {
            return n;
        }
        n.saturating_sub(self.def_of(item.source).mana_ext.w4c_phases.divide_skips as usize)
    }

    /// `Filter::w4c_phases_swap` for target `x`: 1, an artifact whose controller has an artifact card
    /// to target in their graveyard; 2, an artifact card in the graveyard of the first target's
    /// controller.
    pub(super) fn w4c_phases_swap_ok(&self, item: &StackItem, f: &Filter, x: ObjId) -> bool {
        if f.w4c_phases_swap == 2 {
            return self.def_of(x).types.artifact
                && match item.targets.first() {
                    Some(&Chosen::Object(a, zcc)) => {
                        self.obj(a).zcc == zcc && self.obj(a).controller == self.obj(x).owner
                    }
                    _ => true,
                };
        }
        let Some(&second) = self.ability_of(item).targets.get(1) else {
            return true;
        };
        let mut probe = item.clone();
        probe.targets = vec![Chosen::Object(x, self.obj(x).zcc)];
        self.candidates(&second, item.controller)
            .into_iter()
            .any(|t| self.slot_ok(&probe, &second, t))
    }

    /// Whether `id` is one of soulbond creature `src`'s pair, while it's paired with another creature
    /// (CR 702.95).
    pub(super) fn w4c_phases_in_pair(&self, src: ObjId, id: ObjId) -> bool {
        self.paired_partner(src).is_some_and(|x| {
            (id == src || id == x)
                && !self.obj(src).lost_soulbond
                && !self.phased_out_now(src)
                && !self.phased_out_now(x)
                && self.types_of(src).creature
                && self.types_of(x).creature
        })
    }
}
