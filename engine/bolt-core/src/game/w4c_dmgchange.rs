//! Push 4 core, lane dmgchange. What it adds to the pieces it builds on:
//!
//! - Damage changes: sources and recipients of `DmgMod` (game/w4c_dmgmod.rs) for a Room's right door, a
//!   chosen player, and all your permanents of a type.
//! - "That ability triggers an additional time" for damage: `W4cCtypeDoubler`
//!   (game/w4c_ctype.rs). Which triggers some damage caused is noted as it's dealt
//!   ([`Game::w4dc_damaged`], [`Game::w4dc_step`], [`Game::w4dc_hits`]), with the doublers there then;
//!   loss of life, counters and lifelink that come with the damage are other events and don't count.
//!   The same for turning a face-down permanent face up ([`Game::w4dc_turned_up`]).
//! - Villainous choices (CR 701.55) of each opponent, or about each target, in turn: lane P3's choice
//!   (game/w4c_p3.rs), asked once for each with the ability "about" that player.
//! - "While voting, you may vote an additional time" (Tivit, The Valeyard; CR 701.38d), in every vote:
//!   [`Game::w4dc_additional_votes`] counts them, and each vote calls [`Game::w4dc_more_votes`] once a
//!   vote is cast. The question is `LpPbWhy::GrPdVoteAgain`, then the same vote is asked again.
//! - "If an opponent would face a villainous choice, they face that choice an additional time" (The
//!   Valeyard): the whole choice, its result included, happens again ([`Game::w4dc_villainous`]).
//! - Steps and phases: a chosen step or phase skipped this turn, "end the combat phase" (CR 725.2), an
//!   additional upkeep.
//! - Melee granted to your other creatures of a type, a sweep that exiles what it kills, an exchange of
//!   power until end of combat, and discards of land or nonland cards.
use super::w4c_ctype::W4cCtypeDoubler;
use super::*;

/// What a card's static abilities do, for this lane.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cDmgchangeExt {
    /// "While voting, you may vote an additional time."
    pub additional_vote: bool,
    /// "If an opponent would face a villainous choice, they face that choice an additional time."
    pub villainous_again: bool,
}

/// This lane's effects ([`Effect::LaneW4cDmgchange`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgchangeEffect {
    /// The source deals N damage to each creature with flying (Tornado Elemental).
    DamageEachFlier(i32),
    /// The source deals N damage to each creature; one dealt damage this way that would die this turn is
    /// exiled instead (Gallifrey Falls).
    DamageEachCreatureExileIfDies(i32),
    /// The targets phase out (No More), together.
    PhaseOutTargets,
    /// Melee (CR 702.121a) of the attacking creature that has it from the source.
    GrantedMelee,
    /// The source and the creature in the slot exchange powers until end of combat (Serene Master).
    ExchangePowerUntilEndOfCombat(u8),
    /// After `T8Effect::DiscardOneRemembered`: "When you discard a nonland card this way", the source's
    /// trigger with this number, its amount that card's mana value (Fiery Encore).
    ReflexiveNonlandManaValue(usize),
    /// "You may discard any number of land cards. Put that many +1/+1 counters on this creature and draw
    /// that many cards." (Nantuko Cultivator)
    DiscardLandsForCountersAndCards,
    /// "You may discard one or more land cards. When you do", the source's trigger with this number, its
    /// amount how many (Loamcrafter Faun).
    DiscardLandsThen(usize),
    /// "Each opponent faces a villainous choice": `a` or `b`, about "that player"
    /// (`Game::damaged_player`). `token`: the card [`W4cDmgchangeEffect::VillainToken`] makes.
    EachOpponentVillainous { a: Fx, b: Fx, token: usize },
    /// "For each of [the targets], its controller faces a villainous choice", one player at a time in
    /// APNAP order (CR 701.55d): the two options for each slot.
    EachTargetVillainous(&'static [(Fx, Fx)]),
    /// The resolving ability is about this seat from here on (the engine's own).
    About(PlayerId),
    /// ... about the controller of the permanent in the slot (the engine's own).
    AboutControllerOf(u8),
    /// The villainous choice just made, faced an additional time (the engine's own).
    VillainousAgain { a: Fx, b: Fx },
    /// You create the token named by `EachOpponentVillainous`.
    VillainToken,
    /// That player exiles cards from the top of their library until they exile a nonland card, then you
    /// may cast that card without paying its mana cost.
    TheyExileUntilNonlandYouMayCast,
    /// That player exiles the top N cards of their library and the source deals damage equal to their
    /// total mana value to that player.
    TheyExileTopAndTakeTotal(u8),
    /// "That player chooses draw step, main phase, or combat phase", and skips each instance of it this
    /// turn (Fatespinner). The active player.
    ActivePlayerChoosesSkip,
    /// An additional upkeep step after this one (The Ninth Doctor).
    AdditionalUpkeep,
    /// "That player mills a card": the player the trigger is about (Sewer Nemesis).
    ThatPlayerMills,
    /// End the combat phase, the resolving spell exiled.
    EndCombatPhase,
    /// "If it's a combat phase, you may end the combat phase."
    MayEndCombatPhase,
}

/// A list of effects run in order.
pub type Fx = &'static [Effect];

/// This lane's questions (`LpPbWhy::W4cDmgchangePick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cDmgchangeAsk {
    /// `Discard` a land card, one at a time (they're all discarded together); `No`: no more.
    DiscardLands,
    /// The same, for [`W4cDmgchangeEffect::DiscardLandsThen`] with this trigger number.
    DiscardLandsThen(usize),
    /// `Mode(0)` the draw step, `Mode(1)` the main phase, `Mode(2)` the combat phase, to be skipped.
    Skip,
    /// `Yes` ends the combat phase, `No` doesn't.
    EndCombatPhase,
}

/// An exchanged power (CR 701.12, layer 7b), until the combat ends.
#[derive(Clone, Copy, Debug)]
pub(super) struct SetPower {
    id: ObjId,
    zcc: u32,
    power: i32,
    /// How many effects had set its base power and toughness then: a later one applies instead (CR
    /// 613.7).
    set_before: usize,
}

/// The player voting now, if they have additional votes.
#[derive(Clone, Debug)]
struct Voting {
    /// Whose spell or ability the vote is.
    caster: PlayerId,
    voter: PlayerId,
    /// Additional votes not offered yet.
    left: u8,
    /// The vote as it's asked again, while the player is asked whether to vote an additional time.
    again: Option<Decision>,
    /// They said yes, and their additional vote isn't cast yet.
    voting_again: bool,
}

/// Lane dmgchange's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cDmgchangeState {
    /// How many triggers were waiting before the ones being caused now.
    from: usize,
    pub(super) powers: Vec<SetPower>,
    /// The cards chosen so far for [`W4cDmgchangeAsk`].
    chosen: Vec<ObjId>,
    /// The creatures with a counter as this combat damage step's damage began to be dealt.
    pub(super) combat_counters: Vec<ObjId>,
    /// The token of the villainous choice being made.
    token: usize,
    /// What's skipped, and in which turn (as [`W4cDmgchangeAsk::Skip`]'s modes).
    skips: Vec<(u32, u8)>,
    /// The combat phase ends once the resolving spell or ability is done.
    pub(super) end_combat: bool,
    voting: Option<Voting>,
    /// The villainous choice starting now is an additional one.
    additional_choice: bool,
}

impl Game {
    // ---- "that ability triggers an additional time", for damage ----

    /// The triggers waiting from here on are the ones the damage causes.
    #[inline]
    pub(super) fn w4dc_from(&mut self) {
        self.w4dc.from = self.triggered.len();
    }

    /// How many permanents `p` controls that double this.
    fn w4dc_doublers(&self, p: PlayerId, k: W4cCtypeDoubler) -> usize {
        self.permanents(p)
            .filter(|&d| self.def_of(d).lp_pb.w4c_ctype.doubles == Some(k) && !self.lost_abilities(d))
            .count()
    }

    /// Trigger number `i` of those waiting triggers `n` more times (`Game::w4cct_double` does it).
    fn w4dc_again(&mut self, i: usize, n: usize) {
        if n > 0 {
            self.w4cct.again.push((i, n));
        }
    }

    /// The controller of the permanent whose own ability `t` is, if that's `t`'s controller too.
    fn w4dc_ability_controller(&self, t: &StackItem) -> Option<PlayerId> {
        let x = self.w4cct_ability_of(t)?;
        let o = self.obj(x);
        (o.zone == Zone::Battlefield && o.controller == t.controller).then_some(t.controller)
    }

    /// The triggers waiting since [`Game::w4dc_from`] were caused by turning a face-down permanent face
    /// up, the counters it's turned up with included.
    pub(super) fn w4dc_turned_up(&mut self) {
        if !self.w4cct.on {
            return;
        }
        for i in self.w4dc.from..self.triggered.len() {
            let whose = self.w4dc_ability_controller(&self.triggered[i]);
            let n = whose.map_or(0, |p| self.w4dc_doublers(p, W4cCtypeDoubler::TurnedFaceUp));
            self.w4dc_again(i, n);
        }
    }

    /// The triggers waiting since [`Game::w4dc_from`] were caused by `source` dealing this damage.
    pub(super) fn w4dc_damaged(&mut self, source: ObjId, target: Target, amount: i32) {
        if !self.w4cct.on || amount <= 0 || self.w4dc.from >= self.triggered.len() {
            return;
        }
        let (mut hitter, mut hurt) = (None, None);
        match target {
            Target::Player(_) if self.in_combat_damage && self.types_of(source).creature => {
                hitter = Some(self.obj(source).controller);
            }
            Target::Object(id) if self.types_of(id).creature => hurt = Some(self.obj(id).controller),
            _ => return,
        }
        for i in self.w4dc.from..self.triggered.len() {
            let c = self.w4dc_ability_controller(&self.triggered[i]);
            let mut n = 0;
            if c.is_some() && c == hitter {
                n = self.w4dc_doublers(c.unwrap_or(0), W4cCtypeDoubler::YourCreatureHitsPlayer);
            }
            if c.is_some() && c == hurt {
                n = self.w4dc_doublers(c.unwrap_or(0), W4cCtypeDoubler::YourCreatureDealtDamage);
            }
            self.w4dc_again(i, n);
        }
    }

    /// The triggers waiting since [`Game::w4dc_from`] were caused by all the combat damage that `by`
    /// dealt this step (`None`: the creature each one's source is attached to); `players`: damage to a
    /// player causes them too.
    pub(super) fn w4dc_step(&mut self, by: Option<ObjId>, players: bool, events_before: usize) {
        if !self.w4cct.on {
            return;
        }
        for i in self.w4dc.from..self.triggered.len() {
            let t = &self.triggered[i];
            let host = by.or_else(|| self.obj(t.source).attached_to.map(|a| a.0));
            let (Some(c), Some(a)) = (self.w4dc_ability_controller(t), host) else {
                continue;
            };
            let (mut hit, mut hurt) = (false, false);
            for e in &self.events[events_before..] {
                match *e {
                    Event::Damage {
                        source,
                        target,
                        amount,
                    } if source == a && amount > 0 => match target {
                        Target::Player(_) => hit = true,
                        Target::Object(id) => {
                            hurt |= self.types_of(id).creature && self.obj(id).controller == c;
                        }
                    },
                    _ => {}
                }
            }
            let mut n = 0;
            if hit && players && self.types_of(a).creature && self.obj(a).controller == c {
                n += self.w4dc_doublers(c, W4cCtypeDoubler::YourCreatureHitsPlayer);
            }
            if hurt {
                n += self.w4dc_doublers(c, W4cCtypeDoubler::YourCreatureDealtDamage);
            }
            self.w4dc_again(i, n);
        }
    }

    /// The triggers waiting since `from` were caused by the active player's attackers dealing combat
    /// damage to players this step.
    pub(super) fn w4dc_hits(&mut self, from: usize) {
        let p = self.active;
        if !self.w4cct.on || from >= self.triggered.len() {
            return;
        }
        let n = self.w4dc_doublers(p, W4cCtypeDoubler::YourCreatureHitsPlayer);
        if n == 0 {
            return;
        }
        for i in from..self.triggered.len() {
            let t = &self.triggered[i];
            let own = self.w4dc_ability_controller(t) == Some(p);
            if own || (t.controller == p && self.w4dc_granted_hit(t)) {
                self.w4dc_again(i, n);
            }
        }
    }

    /// Whether `t` is an ability that the creature which hit a player has from an effect or from
    /// another permanent.
    fn w4dc_granted_hit(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        self.granted_combat_damage
            .iter()
            .any(|e| e.2 == t.source && e.3 == n && e.4 == self.turn)
            || (n == 0
                && self
                    .creatures(t.controller)
                    .any(|a| self.bello_for(a) == Some(t.source)))
    }

    // ---- damage changes ----

    /// Whether `x` has a counter on it, of any kind (Raphael, the Muscle). `has_counter` leaves out the
    /// kinds listed here; once lane kwcounters2 is merged it knows them all, and this is only
    /// `has_counter` (handoff/push4/merge_dmgchange.txt).
    pub(super) fn w4dc_any_counter(&self, x: ObjId) -> bool {
        let o = self.obj(x);
        self.has_counter(x)
            || o.quest > 0
            || o.kind_counters > 0
            || o.slime > 0
            || o.time_counters > 0
            || o.shield_counters > 0
            || o.lore > 0
            || o.corpse_counter
    }

    pub(super) fn w4dc_note_counters(&mut self) {
        let combat = self.combat.as_ref();
        self.w4dc.combat_counters = combat.map_or(Vec::new(), |_| {
            let all = self.battlefield.iter().copied();
            all.filter(|&x| self.w4dc_any_counter(x)).collect()
        });
    }

    /// "As this enters, choose a player" was answered with mode `m` for `x`: its controller (1), or an
    /// opponent (0; with more than two players which one is asked next, game/mp_pd.rs). The player is
    /// kept, not the mode: they stay chosen when another player gains control of `x`.
    pub(super) fn w4dc_note_chosen(&mut self, x: ObjId, m: u8) {
        if !self.def_of(x).lp_pd.enter_mode_opponent_chosen {
            return;
        }
        let you = self.obj(x).controller;
        let q = match m {
            1 => you,
            _ if self.n_players() == 2 => self.next_seat(you),
            _ => return,
        };
        let zcc = self.obj(x).zcc;
        self.mppd.chosen_opponent.retain(|e| e.0 != x);
        self.mppd.chosen_opponent.push((x, zcc, q));
    }

    /// `p` casts a spell: "whenever the chosen player casts a spell" (Sewer Nemesis). The trigger is
    /// about `p`, so it no longer matters what the permanent becomes before it resolves.
    pub(super) fn w4dc_chosen_player_casts(&mut self, p: PlayerId) {
        if self.mppd.chosen_opponent.is_empty() {
            return;
        }
        for q in self.apnap() {
            for x in self.permanents(q).collect::<Vec<_>>() {
                if self.mppd_chosen_opponent(x) != Some(p) || self.lost_abilities(x) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if w == When::W4cChosenPlayerCasts {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            about: Some(p),
                            ..Game::casting(x, q)
                        });
                    }
                }
            }
        }
    }

    // ---- melee for others ----

    /// Whether `x`'s trigger condition `when` is one it grants the attacking creature `c`.
    pub(super) fn w4dc_grants(&self, when: When, x: ObjId, c: ObjId) -> bool {
        matches!(when, When::W4cYourOtherSubtypeAttacksGranted(sub)
            if self.obj(x).controller == self.obj(c).controller && self.has_subtype(c, sub))
    }

    // ---- an exchanged power ----

    fn w4dc_times_set(&self, id: ObjId) -> usize {
        self.type_changes(id).filter(|c| c.base_pt.is_some()).count()
    }

    /// The power an exchange gave `id`, unless something set it since.
    pub(super) fn w4dc_power(&self, id: ObjId) -> Option<i32> {
        if self.w4dc.powers.is_empty() {
            return None;
        }
        let o = self.obj(id);
        let e = self
            .w4dc
            .powers
            .iter()
            .rev()
            .find(|e| e.id == id && e.zcc == o.zcc)?;
        (o.zone == Zone::Battlefield && self.w4dc_times_set(id) <= e.set_before).then_some(e.power)
    }

    // ---- steps and phases ----

    fn w4dc_in_combat(&self) -> bool {
        Game::w4dc_combat_step(self.step)
    }

    /// Hook in `Game::end_step`, `next` being the step that follows (perhaps a skipped one): as the
    /// combat phase ends, so does what lasts "until end of combat" (CR 511.2: not as the end of combat
    /// step begins). From the last step to another combat phase's first, too.
    pub(super) fn w4dc_combat_left(&mut self, next: Step) {
        if self.w4dc_in_combat() && (self.step == Step::EndCombat || !Game::w4dc_combat_step(next)) {
            self.w4dc.powers.clear();
        }
    }

    fn w4dc_combat_step(s: Step) -> bool {
        matches!(
            s,
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstStrikeDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    }

    /// `next` is about to begin: if it's skipped, the step it would have ended with (a skipped step or
    /// phase is passed over as though it didn't exist, CR 500.11).
    pub(super) fn w4dc_skipped(&self, next: Step) -> Option<Step> {
        if self.w4dc.skips.is_empty() {
            return None;
        }
        let (what, end) = match next {
            Step::Draw => (0, Step::Draw),
            Step::Main1 | Step::Main2 => (1, next),
            Step::BeginCombat => (2, Step::EndCombat),
            _ => return None,
        };
        self.w4dc.skips.contains(&(self.turn, what)).then_some(end)
    }

    /// CR 725.2: everything on the stack is exiled (the triggers not yet on it went before, see
    /// `W4cDmgchangeEffect::EndCombatPhase`), everything leaves combat, and what follows the combat phase
    /// begins. There's no end of combat step.
    pub(super) fn w4dc_end_combat(&mut self) {
        self.w4dc.end_combat = false;
        let spells: Vec<ObjId> = self
            .items
            .drain(..)
            .filter(|i| i.kind == StackKind::Spell)
            .map(|i| i.source)
            .collect();
        for s in spells {
            self.move_to(s, Zone::Exile);
        }
        self.combat = None;
        self.w4dc.powers.clear();
        self.step = Step::EndCombat;
        self.end_step();
    }

    // ---- effects ----

    /// Puts `v` in front of the resolving entry's remaining effects.
    fn w4dc_queue(&mut self, v: Vec<Effect>) {
        if let Some(r) = self.resolving.as_mut() {
            for e in v.into_iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    fn w4dc_about(&mut self, q: PlayerId) {
        if let Some(r) = self.resolving.as_mut() {
            r.item.about = Some(q);
        }
    }

    fn w4dc_ask_why(&mut self, source: ObjId, player: PlayerId, ask: W4cDmgchangeAsk) {
        let why = LpPbWhy::W4cDmgchangePick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    pub(super) fn w4dc_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cDmgchangeEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cDmgchangeEffect::DamageEachFlier(n) => {
                self.w4dc_sweep(src, n, |g, x| g.keywords(x).has(Keywords::FLYING));
            }
            W4cDmgchangeEffect::DamageEachCreatureExileIfDies(n) => {
                let before = self.events.len();
                self.w4dc_sweep(src, n, |_, _| true);
                let hit: Vec<ObjId> = self.events[before..]
                    .iter()
                    .filter_map(|e| match *e {
                        Event::Damage {
                            source,
                            target: Target::Object(x),
                            amount,
                        } if source == src && amount > 0 => Some(x),
                        _ => None,
                    })
                    .collect();
                for x in hit {
                    if self.types_of(x).creature {
                        let zcc = self.obj(x).zcc;
                        self.obj_mut(x).exile_if_dies = Some((zcc, self.turn));
                    }
                }
            }
            W4cDmgchangeEffect::PhaseOutTargets => {
                for k in 0..item.targets.len() {
                    if let Some(x) = Game::slot_object(item, legal, k as u8) {
                        // Something attached to an earlier one went with it.
                        if self.battlefield.contains(&x) {
                            let q = self.obj(x).controller;
                            self.phase_out(x, q);
                        }
                    }
                }
            }
            W4cDmgchangeEffect::GrantedMelee => {
                // `amount` is the creature's zone-change count as it attacked.
                let Some(x) = item.extra.filter(|&x| self.obj(x).zcc as i32 == item.amount) else {
                    return;
                };
                let n = self.mppd_players_attacked(|g, a| g.obj(a).controller == p).len() as i32;
                if n > 0 && self.obj(x).zone == Zone::Battlefield {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: n,
                        toughness: n,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cDmgchangeEffect::ExchangePowerUntilEndOfCombat(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let there = |id: ObjId| self.obj(id).zone == Zone::Battlefield;
                if self.combat.is_none() || !self.still_same_source(item) || !there(src) || !there(x) {
                    return; // no exchange unless both can (CR 701.12a)
                }
                let (a, b) = (self.power(src), self.power(x));
                for (id, power) in [(src, b), (x, a)] {
                    let e = SetPower {
                        id,
                        zcc: self.obj(id).zcc,
                        power,
                        set_before: self.w4dc_times_set(id),
                    };
                    self.w4dc.powers.push(e);
                }
            }
            W4cDmgchangeEffect::ReflexiveNonlandManaValue(n) => {
                let Some(c) = self.t8.last_discarded.take() else {
                    return; // nothing was discarded this way
                };
                if self.def_of(c).types.land {
                    return;
                }
                let amount = self.w4c_dmgmod_mana_value(c) as i32;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    amount,
                    ..Game::casting(src, p)
                });
                self.w4cct_apart(src, n); // reflexive
            }
            W4cDmgchangeEffect::DiscardLandsForCountersAndCards => {
                self.w4dc.chosen.clear();
                self.w4dc_ask(p, src, W4cDmgchangeAsk::DiscardLands);
            }
            W4cDmgchangeEffect::DiscardLandsThen(n) => {
                self.w4dc.chosen.clear();
                self.w4dc_ask(p, src, W4cDmgchangeAsk::DiscardLandsThen(n));
            }
            W4cDmgchangeEffect::EachOpponentVillainous { a, b, token } => {
                self.w4dc.token = token;
                let choice = Effect::LaneW4cP3(w4c_p3::W4cP3Effect::Villainous { a, b });
                let them = self.apnap().filter(|&q| q != p);
                let each =
                    them.flat_map(|q| [Effect::LaneW4cDmgchange(W4cDmgchangeEffect::About(q)), choice]);
                let v = each.collect();
                self.w4dc_queue(v);
            }
            W4cDmgchangeEffect::EachTargetVillainous(options) => {
                // One player at a time in APNAP order (CR 701.55d), a player's in the slots' order.
                let mut slots: Vec<(usize, u8, (Fx, Fx))> = Vec::new();
                for (k, &o) in options.iter().enumerate() {
                    if let Some(x) = Game::slot_object(item, legal, k as u8) {
                        let q = self.obj(x).controller;
                        let turn = self.apnap().position(|s| s == q);
                        slots.push((turn.unwrap_or(MAX_SEATS), k as u8, o));
                    }
                }
                slots.sort_by_key(|&(turn, k, _)| (turn, k));
                let mut v = Vec::new();
                for (_, k, (a, b)) in slots {
                    let about = W4cDmgchangeEffect::AboutControllerOf(k);
                    v.push(Effect::LaneW4cDmgchange(about));
                    v.push(Effect::LaneW4cP3(w4c_p3::W4cP3Effect::Villainous { a, b }));
                }
                self.w4dc_queue(v);
            }
            W4cDmgchangeEffect::About(q) => self.w4dc_about(q),
            W4cDmgchangeEffect::AboutControllerOf(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(x).controller;
                    self.w4dc_about(q);
                }
            }
            W4cDmgchangeEffect::VillainousAgain { a, b } => {
                self.w4dc.additional_choice = true;
                self.w4cp3_effect(item, legal, w4c_p3::W4cP3Effect::Villainous { a, b });
                self.w4dc.additional_choice = false;
            }
            W4cDmgchangeEffect::VillainToken => {
                let (who, def) = (Who::You, self.w4dc.token);
                self.w4dc_queue(vec![Effect::CreateToken { who, def, n: 1 }]);
            }
            W4cDmgchangeEffect::TheyExileUntilNonlandYouMayCast => {
                let q = self.damaged_player(item);
                while let Some(&c) = self.players[q].library.last() {
                    self.move_to(c, Zone::Exile);
                    if self.def_of(c).types.land {
                        continue;
                    }
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).cast_free = true;
                        self.free_casts.push(c);
                        self.free_caster = p;
                    }
                    break;
                }
            }
            W4cDmgchangeEffect::TheyExileTopAndTakeTotal(n) => {
                let q = self.damaged_player(item);
                let mut total = 0;
                for _ in 0..n {
                    let Some(&c) = self.players[q].library.last() else {
                        break;
                    };
                    self.move_to(c, Zone::Exile);
                    total += self.w4c_dmgmod_mana_value(c) as i32;
                }
                if total > 0 {
                    self.deal_damage(src, Target::Player(q), total);
                }
            }
            W4cDmgchangeEffect::ActivePlayerChoosesSkip => {
                if !self.has_left(self.active) {
                    self.w4dc_ask_why(src, self.active, W4cDmgchangeAsk::Skip);
                }
            }
            W4cDmgchangeEffect::AdditionalUpkeep => {
                self.extra_upkeeps = self.extra_upkeeps.saturating_add(1);
            }
            W4cDmgchangeEffect::ThatPlayerMills => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.mill(q, 1);
                }
            }
            W4cDmgchangeEffect::EndCombatPhase => {
                if self.w4dc_in_combat() {
                    // CR 725.2a: what has triggered so far never gets to the stack. What triggers from
                    // here on does, in the next phase (CR 725.2f).
                    self.triggered.clear();
                    self.triggered_scanned = 0;
                    self.lppa.veyran.clear();
                    self.w4cct.triggers_cleared();
                    self.w4dc.end_combat = true;
                    self.w4dc_queue(vec![Effect::ExileSourceSpell]);
                }
            }
            W4cDmgchangeEffect::MayEndCombatPhase => {
                if self.w4dc_in_combat() {
                    self.w4dc_ask_why(src, p, W4cDmgchangeAsk::EndCombatPhase);
                }
            }
        }
    }

    fn w4dc_sweep(&mut self, src: ObjId, n: i32, f: impl Fn(&Game, ObjId) -> bool) {
        let each: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature && f(self, x))
            .collect();
        for x in each {
            self.deal_damage(src, Target::Object(x), n);
        }
    }

    // ---- additional votes (CR 701.38d) and villainous choices (CR 701.55) ----

    /// How many permanents with an ability of this lane's `f` finds among those `who` accepts.
    fn w4dc_count(&self, who: impl Fn(PlayerId) -> bool, f: impl Fn(&W4cDmgchangeExt) -> bool) -> usize {
        self.battlefield
            .iter()
            .filter(|&&x| f(&self.def_of(x).lp_pb.w4c_dmgchange))
            .filter(|&&x| who(self.obj(x).controller) && !self.lost_abilities(x))
            .count()
    }

    /// How many additional times `p` may vote while voting: one for each such permanent they control.
    pub(super) fn w4dc_additional_votes(&self, p: PlayerId) -> u8 {
        self.w4dc_count(|q| q == p, |e| e.additional_vote).min(250) as u8
    }

    /// `p` just cast a vote, which is counted. If they may vote an additional time, they're asked
    /// (true): `Yes` asks `again`, their next vote; `No` goes on as after a last vote
    /// ([`Game::w4dc_vote_again`]). False: they're done, and the vote goes on.
    pub(super) fn w4dc_more_votes(&mut self, p: PlayerId, again: Decision) -> bool {
        let Some((source, caster)) = self
            .resolving
            .as_ref()
            .map(|r| (r.item.source, r.item.controller))
        else {
            return false;
        };
        if self.w4dc.voting.as_ref().is_none_or(|v| v.voter != p) {
            let left = self.w4dc_additional_votes(p);
            self.w4dc.voting = Some(Voting {
                caster,
                voter: p,
                left,
                again: None,
                voting_again: false,
            });
        }
        let Some(v) = self.w4dc.voting.as_mut() else {
            return false;
        };
        v.voting_again = false;
        if v.left == 0 {
            return false;
        }
        v.left -= 1;
        v.again = Some(again);
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::GrPdVoteAgain,
            },
        );
        true
    }

    /// `p` answered whether to vote an additional time.
    pub(super) fn w4dc_vote_again(&mut self, p: PlayerId, a: Action) {
        let Some(v) = self.w4dc.voting.as_mut() else {
            return;
        };
        let Some(again) = v.again.take() else {
            return;
        };
        if a == Action::Yes {
            v.voting_again = true;
            return self.ask(p, again);
        }
        v.left = 0;
        self.w4dc_vote_goes_on(p, again);
    }

    /// `p` has no more votes to cast in the vote `d` asks for: on to the next player, or the result.
    fn w4dc_vote_goes_on(&mut self, p: PlayerId, d: Decision) {
        match d {
            Decision::LpPbAsk {
                why: LpPbWhy::GrPdEvidence,
                ..
            } => self.grpd_voter_done(p),
            Decision::LpPbAsk {
                why: why @ (LpPbWhy::VoteRedhornOrMoria | LpPbWhy::SecretVotePlayer),
                ..
            } => self.pdv_ask_next(why),
            Decision::ExpropriateVote {
                voter,
                next,
                time,
                money,
            } => self.mppc_expropriate_go_on(voter, next, time, money),
            Decision::WildOrFreeVote {
                voter,
                next,
                wild,
                free,
            } => self.lpk_wild_or_free_go_on(voter, next, wild, free),
            _ => {} // the other votes' next step is already waiting among the resolving effects
        }
    }

    /// The player whose additional vote is being asked for.
    pub(super) fn w4dc_voting_again(&self) -> Option<PlayerId> {
        self.w4dc
            .voting
            .as_ref()
            .filter(|v| v.voting_again)
            .map(|v| v.voter)
    }

    /// Players finished voting.
    pub(super) fn w4dc_votes_over(&mut self) {
        self.w4dc.voting = None;
    }

    /// Players left the game: a vote ends with its caster (CR 800.4a). A voter's additional votes end in
    /// [`Game::w4dc_voter_left`].
    pub(super) fn w4dc_voting_left(&mut self, who: &[PlayerId]) {
        self.w4dc.voting.take_if(|v| who.contains(&v.caster));
    }

    /// The next voter `next`, or whoever comes after them if they have left since (CR 101.4).
    pub(super) fn w4dc_next_voter(&self, next: Option<PlayerId>) -> Option<PlayerId> {
        next.and_then(|q| {
            if self.has_left(q) {
                self.chain_after(q)
            } else {
                Some(q)
            }
        })
    }

    /// Whether `d` is a vote in which the next player is reached only from the answer (the others queue
    /// their next step before they ask).
    fn w4dc_asks_a_vote(d: &Decision) -> bool {
        matches!(
            d,
            Decision::ExpropriateVote { .. }
                | Decision::WildOrFreeVote { .. }
                | Decision::LpPbAsk {
                    why: LpPbWhy::GrPdEvidence | LpPbWhy::VoteRedhornOrMoria | LpPbWhy::SecretVotePlayer,
                    ..
                }
        )
    }

    /// `p` left the game while asked `d`. If it's a vote, or whether to vote an additional time, the
    /// next player votes, and the votes already cast stand. If the vote was `p`'s own, it's over.
    pub(super) fn w4dc_voter_left(&mut self, p: PlayerId, d: Decision) {
        let voting = self.w4dc.voting.take_if(|v| v.voter == p);
        let again = matches!(
            d,
            Decision::LpPbAsk {
                why: LpPbWhy::GrPdVoteAgain,
                ..
            }
        );
        let vote = if again {
            voting.and_then(|v| v.again)
        } else {
            Some(d)
        };
        let caster = self.resolving.as_ref().map(|r| r.item.controller);
        if again && caster == Some(p) {
            return self.w4dc_vote_is_over();
        }
        let Some(vote) = vote.filter(Game::w4dc_asks_a_vote) else {
            return; // no vote, or one whose next step is queued
        };
        if caster.is_none_or(|c| self.has_left(c)) {
            self.w4dc_vote_is_over();
        } else {
            self.w4dc_vote_goes_on(p, vote);
        }
    }

    /// A vote whose caster left the game: nothing more of it happens (CR 800.4a), and a secret one
    /// closes unrevealed.
    fn w4dc_vote_is_over(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
        self.w4dc.voting = None;
        self.grpd.ask = None;
        if self.lppb.pd_vote.take().is_some() {
            self.mpmd_close(); // game/mp_md.rs
        }
        self.w4cct.votes.clear(); // players never finished voting
    }

    /// Whether `d` asks for a vote, or an additional one, in a vote that ended with its caster.
    pub(super) fn w4dc_question_dropped(&mut self) -> bool {
        let gone = self
            .resolving
            .as_ref()
            .is_some_and(|r| self.has_left(r.item.controller));
        if gone && self.decision.as_ref().is_some_and(Game::w4dc_asks_a_vote) {
            self.w4dc_vote_is_over();
            return true;
        }
        let d = self.decision.as_ref();
        let again = matches!(
            d,
            Some(Decision::LpPbAsk {
                why: LpPbWhy::GrPdVoteAgain,
                ..
            })
        );
        let dropped = again && self.w4dc.voting.is_none();
        if dropped {
            self.w4dc_vote_is_over();
        }
        dropped
    }

    /// How many additional times `p` faces a villainous choice: one for each such permanent their
    /// opponents control.
    pub(super) fn w4dc_additional_choices(&self, p: PlayerId) -> usize {
        self.w4dc_count(|q| q != p, |e| e.villainous_again)
    }

    /// The resolving entry's "that player" is about to face the villainous choice `a` or `b`: the
    /// additional times come right after it and what it does.
    pub(super) fn w4dc_villainous(&mut self, item: &StackItem, a: Fx, b: Fx) {
        if self.w4dc.additional_choice {
            return;
        }
        let n = self.w4dc_additional_choices(self.damaged_player(item));
        if n > 0 {
            let again = Effect::LaneW4cDmgchange(W4cDmgchangeEffect::VillainousAgain { a, b });
            self.w4dc_queue(vec![again; n]);
        }
    }

    // ---- questions ----

    /// Asks for a land card to discard, or goes on if there's none left.
    fn w4dc_ask(&mut self, p: PlayerId, source: ObjId, ask: W4cDmgchangeAsk) {
        if self.w4dc_legal(p, ask).len() < 2 {
            self.w4dc_discard(p, source, ask);
        } else {
            self.w4dc_ask_why(source, p, ask);
        }
    }

    pub(super) fn w4dc_legal(&self, p: PlayerId, ask: W4cDmgchangeAsk) -> Vec<Action> {
        match ask {
            W4cDmgchangeAsk::DiscardLands | W4cDmgchangeAsk::DiscardLandsThen(_) => {
                let hand = self.players[p].hand.iter().copied();
                hand.filter(|c| self.def_of(*c).types.land && !self.w4dc.chosen.contains(c))
                    .map(Action::Discard)
                    .chain(std::iter::once(Action::No))
                    .collect()
            }
            W4cDmgchangeAsk::Skip => (0..3).map(Action::Mode).collect(),
            W4cDmgchangeAsk::EndCombatPhase => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4dc_decide(&mut self, source: ObjId, p: PlayerId, ask: W4cDmgchangeAsk, a: Action) {
        match (ask, a) {
            (W4cDmgchangeAsk::Skip, Action::Mode(m)) => {
                let turn = self.turn;
                self.w4dc.skips.retain(|e| e.0 == turn);
                self.w4dc.skips.push((turn, m));
            }
            (W4cDmgchangeAsk::Skip, _) => {}
            (W4cDmgchangeAsk::EndCombatPhase, a) => {
                if a == Action::Yes {
                    self.w4dc_queue(vec![Effect::LaneW4cDmgchange(W4cDmgchangeEffect::EndCombatPhase)]);
                }
            }
            (_, Action::Discard(c)) => {
                self.w4dc.chosen.push(c);
                self.w4dc_ask(p, source, ask);
            }
            _ => self.w4dc_discard(p, source, ask),
        }
    }

    /// The chosen land cards are discarded; then what that is for.
    fn w4dc_discard(&mut self, p: PlayerId, source: ObjId, ask: W4cDmgchangeAsk) {
        let cards = std::mem::take(&mut self.w4dc.chosen);
        if cards.is_empty() {
            return;
        }
        for &c in &cards {
            self.move_to(c, Zone::Graveyard);
        }
        if let W4cDmgchangeAsk::DiscardLandsThen(n) = ask {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                amount: cards.len() as i32,
                ..Game::casting(source, p)
            });
            self.w4cct_apart(source, n); // reflexive
            return;
        }
        let item = self.resolving.as_ref().map(|r| r.item.clone());
        let same = item.is_some_and(|i| self.still_same_source(&i));
        if same && self.obj(source).zone == Zone::Battlefield {
            self.add_counters(source, cards.len() as i32);
        }
        for _ in &cards {
            self.draw(p);
        }
    }
}
