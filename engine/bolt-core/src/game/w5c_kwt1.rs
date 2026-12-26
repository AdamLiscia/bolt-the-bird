//! Push 5 core, round 2 lane kwt1: new trigger shapes ("keyword triggers") that parked demand
//! cards need, and the two designations behind most of them. Nothing here is read by a card that
//! doesn't opt in, so no existing card or game changes; every choice is the player's, through
//! decisions that already exist.
//!
//! - **Dilemmas** (the Star Trek cards: "You face a dilemma as you choose one or more modes for a
//!   spell or ability."): a player faces one each time they choose the modes of a modal spell they
//!   cast (`CardDef::modes`, as it's cast: CR 700.2a, 601.2b) or of a modal triggered ability they
//!   control (`Ability::modes`, as it's put on the stack: CR 700.2b). A copy doesn't choose modes
//!   (CR 707.10), and declining every mode of a "you may choose" trigger isn't choosing one.
//!   - [`W5cKwt1When::FaceDilemma`]: "Whenever you face a dilemma" (a permanent you control);
//!     [`W5cKwt1When::FaceDilemmaInGraveyard`]: the same from your graveyard (Gabriel Lorca's
//!     "return this card from your graveyard to your hand").
//!   - [`W5cKwt1Cond::FacedDilemmaThisTurn`]: "if you faced a dilemma this turn" (an intervening
//!     if: checked as it triggers and again on resolution, CR 603.4).
//! - **Storied / an enduring story** ([`W5cKwt1Ext::storied`]): "If you control three or more
//!   artifacts, legendaries, and/or Sagas, you have an enduring story for the rest of the game."
//!   As ascend on a permanent (CR 702.131b), checked whenever state-based actions are: a player who
//!   controls a storied permanent (with its abilities) and three or more such permanents (each one
//!   counted once) has it for good; losing the permanents or the storied card later doesn't take it
//!   away. Read with:
//!   - `StaticCondition::W5cKwt1EnduringStory` ("As long as you have an enduring story, ...": an
//!     anthem, the card's own +1/+0 and keyword);
//!   - [`W5cKwt1Cond::EnduringStory`] on a triggered or activated ability;
//!   - [`W5cKwt1Ext::untaps_only_with_story`]: "doesn't untap during your untap step unless you
//!     have an enduring story";
//!   - [`W5cKwt1Ext::attack_tax_with_story`]: "As long as you have an enduring story, creatures
//!     can't attack you unless their controller pays {N} for each of those creatures." (you, not
//!     your planeswalkers or battles);
//!   - [`W5cKwt1Ext::ward_with_story`]: "As long as you have an enduring story, artifacts and
//!     creatures you control have ward {N}."
//! - **Triggers** ([`When::LaneW5cKwt1`] with a [`W5cKwt1When`]), each with the record
//!   `StackItem::extra` (the object the event is about) and `StackItem::about` (the player):
//!   - casts: "Whenever you cast a creature spell with mana value N or less", "Whenever an
//!     opponent casts a spell with mana value N or less" (the caster `about`), "Whenever a player
//!     casts a spell, if the amount of mana spent to cast it was less than its mana value" (the
//!     caster is `about`; X counts in the mana value on the stack), "Whenever you cast a spell that
//!     targets a creature you control" (any of its targets, as it becomes cast);
//!   - "Whenever [a permanent of a kind] you control enters" ([`W5cKwt1Enters`]: card types (any
//!     of), a subtype, a keyword, nontoken, other, and "if that creature is N/N"), the entering
//!     permanent as `extra` and as "that creature" (a `triggering` first target);
//!   - "Whenever one or more [creatures not of a subtype] you control deal combat damage to a
//!     player": once for each player dealt combat damage by one of them in the step, that player
//!     `about`;
//!   - "Whenever this creature attacks and isn't blocked" (attacking a player, a planeswalker or a
//!     battle; the existing `When::AttacksAndIsntBlocked` is "attacks a player"), the defending
//!     player `about`;
//!   - "Whenever an opponent activates a loyalty ability" (that player `about`) and "Whenever you
//!     activate a loyalty ability, if you removed N or more loyalty counters to activate it" (the
//!     cost is fixed as it's paid, so it's checked as it triggers only).
//! - **Effects** ([`Effect::LaneW5cKwt1`] with a [`W5cKwt1Effect`]): "target opponent exiles cards
//!   from the top of their library until they exile a nonland card. You may cast that card without
//!   paying its mana cost." (The Caretaker), the entering creature dealing damage equal to its power
//!   by last-known information (Pyrogoyf), and "if that creature is N/N, put counters on it"
//!   checked again on resolution (Sigil Captain).
//!
//! Caps:
//! - Modal activated abilities aren't a kind of ability in the engine (cards script each mode as its
//!   own activated ability), so activating one isn't a dilemma.
//! - An enduring story is checked with the state-based actions (as ascend is), not at the instant
//!   the third permanent arrives.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_kwt1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cKwt1Ext {
    /// Storied.
    pub storied: bool,
    /// "[This] doesn't untap during your untap step unless you have an enduring story."
    pub untaps_only_with_story: bool,
    /// "As long as you have an enduring story, creatures can't attack you unless their controller
    /// pays {N} for each of those creatures." (0: none)
    pub attack_tax_with_story: u8,
    /// "As long as you have an enduring story, artifacts and creatures you control have ward {N}."
    /// (0: none)
    pub ward_with_story: u8,
}

impl W5cKwt1Ext {
    fn any(&self) -> bool {
        self.storied
            || self.untaps_only_with_story
            || self.attack_tax_with_story > 0
            || self.ward_with_story > 0
    }
}

/// Which entering permanents [`W5cKwt1When::Enters`] fires for: every condition set must hold;
/// the card types are "any of" (none set: any permanent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cKwt1Enters {
    pub creature: bool,
    pub planeswalker: bool,
    pub artifact: bool,
    pub land: bool,
    /// It has this subtype (changelings and granted types count).
    pub subtype: Option<&'static str>,
    /// It has all of these keywords as it enters.
    pub keywords: Option<Keywords>,
    pub nontoken: bool,
    /// Not the trigger's source ("another").
    pub other: bool,
    /// "[A permanent] an opponent controls" instead of "you control": it enters under an opponent
    /// of the trigger's controller, who is `about` ("that player").
    pub opponents: bool,
    /// "If that creature is N/N" (an intervening if: also checked on resolution, by the effect
    /// [`W5cKwt1Effect::CountersOnEnteredIfPt`]).
    pub pt: Option<(i32, i32)>,
}

/// The lane's triggers ([`When::LaneW5cKwt1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cKwt1When {
    /// "Whenever you face a dilemma" (a permanent you control).
    FaceDilemma,
    /// "Whenever you face a dilemma", from your graveyard (the card's owner).
    FaceDilemmaInGraveyard,
    /// "Whenever you cast a creature spell with mana value N or less" (the spell as `extra`).
    YouCastCreatureMvAtMost(u32),
    /// "Whenever a player casts a spell, if the amount of mana spent to cast it was less than its
    /// mana value" (the spell as `extra`, the caster as `about`).
    PlayerCastsSpentLessThanMv,
    /// "Whenever you cast a spell that targets a creature you control" (the spell as `extra`).
    YouCastTargetingYourCreature,
    /// "Whenever an opponent casts a spell with mana value N or less" (the spell as `extra`, the
    /// caster as `about`).
    OpponentCastsMvAtMost(u32),
    /// "Whenever [such a permanent] you control enters" (it as `extra`).
    Enters(W5cKwt1Enters),
    /// "Whenever one or more creatures you control without this subtype deal combat damage to a
    /// player" ("non-Human creatures"), once for each such player (`about`).
    YoursWithoutSubtypeHitPlayer(&'static str),
    /// "Whenever this creature attacks and isn't blocked" (any defender), the defending player as
    /// `about`.
    AttacksAndIsntBlockedAny,
    /// "Whenever an opponent activates a loyalty ability" (that player as `about`, the
    /// planeswalker as `extra`).
    OpponentActivatesLoyalty,
    /// "Whenever you activate a loyalty ability, if you removed N or more loyalty counters to
    /// activate it".
    YouActivateLoyaltyRemovingAtLeast(u8),
}

/// The lane's conditions ([`Condition::W5cKwt1`]), about the ability's controller ("you").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cKwt1Cond {
    /// You faced a dilemma this turn.
    FacedDilemmaThisTurn,
    /// You have an enduring story.
    EnduringStory,
}

/// The lane's effects ([`Effect::LaneW5cKwt1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cKwt1Effect {
    /// "Target opponent exiles cards from the top of their library until they exile a nonland
    /// card. You may cast that card without paying its mana cost." (the player in `slot`)
    ExileUntilNonlandYouMayCastFree(u8),
    /// "That creature deals damage equal to its power to [the target in `slot`]": the trigger's
    /// entering object, by last-known information if it has left (it's still the source).
    EnteredDealsPowerDamage(u8),
    /// "If that creature is `power`/`toughness`, put `n` +1/+1 counters on it": the trigger's
    /// entering object, if it's still that object on the battlefield and still that size.
    CountersOnEnteredIfPt { n: i32, power: i32, toughness: i32 },
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cKwt1State {
    /// A card with one of this lane's pieces is in the game (never cleared).
    pub on: bool,
    /// Per player: (turn, dilemmas faced that turn).
    pub dilemmas: Seats<(u32, u32)>,
    /// Per player: they have an enduring story (for the rest of the game).
    pub enduring: Seats<bool>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5ckw_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5ckw.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_kwt1.any()
                || f.triggers.iter().any(|t| {
                    matches!(t.when, When::LaneW5cKwt1(_))
                        || matches!(t.ability.condition, Some(Condition::W5cKwt1(_)))
                })
                || f.statics
                    .iter()
                    .any(|s| s.condition == Some(StaticCondition::W5cKwt1EnduringStory))
        });
    }

    /// The lane's [`W5cKwt1Cond`] for player `p`.
    pub(super) fn w5ckw_condition(&self, cond: W5cKwt1Cond, p: PlayerId) -> bool {
        match cond {
            W5cKwt1Cond::FacedDilemmaThisTurn => {
                let (turn, n) = self.w5ckw.dilemmas[p];
                turn == self.turn && n > 0
            }
            W5cKwt1Cond::EnduringStory => self.w5ckw.enduring[p],
        }
    }

    /// Whether `p` has an enduring story (`StaticCondition::W5cKwt1EnduringStory`).
    pub(super) fn w5ckw_story(&self, p: PlayerId) -> bool {
        self.w5ckw.enduring[p]
    }

    /// State-based check: storied (CR 702.131b, as ascend).
    pub(super) fn w5ckw_storied(&mut self) {
        for p in self.seats() {
            if self.w5ckw.enduring[p] {
                continue;
            }
            let storied = self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.w5c_kwt1.storied && !self.lost_abilities(x));
            if !storied {
                continue;
            }
            let historic = self
                .permanents(p)
                .filter(|&x| {
                    let t = self.types_of(x);
                    t.artifact || t.legendary || self.has_subtype(x, "Saga")
                })
                .count();
            if historic >= 3 {
                self.w5ckw.enduring[p] = true;
            }
        }
    }

    /// `p` faces a dilemma: count it, and fire "whenever you face a dilemma".
    fn w5ckw_dilemma(&mut self, p: PlayerId) {
        let turn = self.turn;
        let e = &mut self.w5ckw.dilemmas[p];
        if e.0 != turn {
            *e = (turn, 0);
        }
        e.1 = e.1.saturating_add(1);
        self.fire(p, When::LaneW5cKwt1(W5cKwt1When::FaceDilemma), None);
        let when = When::LaneW5cKwt1(W5cKwt1When::FaceDilemmaInGraveyard);
        for c in self.players[p].graveyard.clone() {
            if self.def_of(c).triggers.iter().any(|t| t.when == when) {
                self.fire_source(c, when);
            }
        }
    }

    /// A modal triggered ability's mode was just chosen by its controller `p`.
    pub(super) fn w5ckw_trigger_mode_chosen(&mut self, p: PlayerId) {
        self.w5ckw_dilemma(p);
    }

    /// Spell `card` (with these targets and mode) was just cast by `p`, `mv` its mana value on
    /// the stack, `creature` whether it's a creature spell (as cast: an Adventure half isn't).
    pub(super) fn w5ckw_spell_cast(
        &mut self,
        p: PlayerId,
        card: ObjId,
        item: &StackItem,
        mv: u32,
        creature: bool,
    ) {
        if item.mode.is_some_and(|m| m != OMEN_MODE) && !self.def_of(card).modes.is_empty() {
            self.w5ckw_dilemma(p); // its modes were chosen as it was cast (CR 601.2b)
        }
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let hits: Vec<usize> = self
                .def_of(x)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| match t.when {
                    When::LaneW5cKwt1(W5cKwt1When::YouCastCreatureMvAtMost(n)) => creature && mv <= n,
                    When::LaneW5cKwt1(W5cKwt1When::YouCastTargetingYourCreature) => {
                        item.targets.iter().any(|c| match *c {
                            Chosen::Object(t, z) => {
                                let o = self.obj(t);
                                o.zcc == z
                                    && o.zone == Zone::Battlefield
                                    && o.controller == p
                                    && self.types_of(t).creature
                            }
                            Chosen::Player(_) => false,
                        })
                    }
                    _ => false,
                })
                .map(|(n, _)| n)
                .collect();
            for n in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    ..Game::casting(x, p)
                });
            }
        }
        // "Whenever a player casts a spell, if the amount of mana spent to cast it was less than
        // its mana value" (a fact of the cast, fixed as it triggers) and "whenever an opponent
        // casts a spell with mana value N or less".
        let cheap = self.obj(card).mana_spent < mv;
        {
            for q in self.apnap().collect::<Vec<_>>() {
                for x in self.permanents(q).collect::<Vec<_>>() {
                    if self.lost_abilities(x) {
                        continue;
                    }
                    let opponent = self.opponents(q).any(|o| o == p); // the caster, to x's controller
                    let hits: Vec<usize> = self
                        .def_of(x)
                        .triggers
                        .iter()
                        .enumerate()
                        .filter(|(_, t)| match t.when {
                            When::LaneW5cKwt1(W5cKwt1When::PlayerCastsSpentLessThanMv) => cheap,
                            When::LaneW5cKwt1(W5cKwt1When::OpponentCastsMvAtMost(n)) => opponent && mv <= n,
                            _ => false,
                        })
                        .map(|(n, _)| n)
                        .collect();
                    for n in hits {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(card),
                            about: Some(p),
                            ..Game::casting(x, q)
                        });
                    }
                }
            }
        }
    }

    /// Whether entering permanent `id` passes `f` for a trigger of `src`.
    fn w5ckw_enters_ok(&self, f: &W5cKwt1Enters, src: ObjId, id: ObjId) -> bool {
        let t = self.types_of(id);
        let any_type = f.creature || f.planeswalker || f.artifact || f.land;
        (!any_type
            || (f.creature && t.creature)
            || (f.planeswalker && t.planeswalker)
            || (f.artifact && t.artifact)
            || (f.land && t.land))
            && f.subtype.is_none_or(|s| self.has_subtype(id, s))
            && f.keywords.is_none_or(|k| self.keywords(id).has(k))
            && (!f.nontoken || !self.is_token(id))
            && (!f.other || src != id)
            && f.pt
                .is_none_or(|(pw, tg)| t.creature && self.power(id) == pw && self.toughness(id) == tg)
    }

    /// Permanent `id` just entered the battlefield: "whenever [such a permanent] you control (an
    /// opponent controls) enters".
    pub(super) fn w5ckw_entered(&mut self, id: ObjId) {
        let c = self.obj(id).controller;
        let zcc = self.obj(id).zcc;
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) {
                continue;
            }
            let k = self.obj(x).controller;
            let hits: Vec<(usize, bool)> = self
                .def_of(x)
                .triggers
                .iter()
                .enumerate()
                .filter_map(|(n, t)| match t.when {
                    When::LaneW5cKwt1(W5cKwt1When::Enters(f))
                        if (if f.opponents {
                            self.opponents(k).any(|q| q == c)
                        } else {
                            k == c
                        }) && self.w5ckw_enters_ok(&f, x, id) =>
                    {
                        Some((n, t.ability.targets.first().is_some_and(|f| f.triggering)))
                    }
                    _ => None,
                })
                .collect();
            for (n, refers) in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    amount: zcc as i32,
                    about: Some(c),
                    targets: if refers {
                        vec![Chosen::Object(id, zcc)]
                    } else {
                        Vec::new()
                    },
                    ..Game::casting(x, k)
                });
            }
        }
    }

    /// Combat damage was just dealt: `hits` is (source, damage, player) for each attacker that
    /// dealt combat damage to a player.
    pub(super) fn w5ckw_combat_hits(&mut self, hits: &[(ObjId, i32, PlayerId)]) {
        let mut pairs: Vec<(PlayerId, PlayerId, ObjId)> = Vec::new();
        for &(source, dealt, q) in hits {
            if dealt <= 0 {
                continue;
            }
            let p = self.obj(source).controller;
            pairs.push((p, q, source));
        }
        if pairs.is_empty() {
            return;
        }
        for p in self.apnap().collect::<Vec<_>>() {
            for x in self.permanents(p).collect::<Vec<_>>() {
                if self.lost_abilities(x) {
                    continue;
                }
                let watch: Vec<(usize, &'static str)> = self
                    .def_of(x)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter_map(|(n, t)| match t.when {
                        When::LaneW5cKwt1(W5cKwt1When::YoursWithoutSubtypeHitPlayer(s)) => Some((n, s)),
                        _ => None,
                    })
                    .collect();
                for (n, sub) in watch {
                    let mut players: Vec<PlayerId> = Vec::new();
                    for &(owner, q, source) in &pairs {
                        let counts = owner == p
                            && self.types_of(source).creature
                            && !self.has_subtype(source, sub)
                            && !players.contains(&q);
                        if counts {
                            players.push(q);
                        }
                    }
                    for q in players {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            about: Some(q),
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// Blockers were declared: "whenever this creature attacks and isn't blocked", whatever it
    /// attacks.
    pub(super) fn w5ckw_unblocked(&mut self) {
        let when = When::LaneW5cKwt1(W5cKwt1When::AttacksAndIsntBlockedAny);
        let unblocked: Vec<ObjId> = self.combat.as_ref().map_or(Vec::new(), |c| {
            c.attackers
                .iter()
                .copied()
                .filter(|&a| !c.is_blocked(a))
                .collect()
        });
        for a in unblocked {
            if !self.def_of(a).triggers.iter().any(|t| t.when == when) {
                continue;
            }
            let q = self.defending_player(a);
            let before = self.triggered.len();
            self.fire_source(a, when);
            for t in &mut self.triggered[before..] {
                t.about = Some(q);
            }
        }
    }

    /// `p` is activating a loyalty ability of `pw` with loyalty cost `cost` (negative: removed).
    pub(super) fn w5ckw_loyalty_activated(&mut self, p: PlayerId, pw: ObjId, cost: i32) {
        let removed = (-cost).max(0);
        for q in self.apnap().collect::<Vec<_>>() {
            for x in self.permanents(q).collect::<Vec<_>>() {
                if self.lost_abilities(x) {
                    continue;
                }
                let opponent = self.opponents(q).any(|o| o == p); // the activator, to x's controller
                let hits: Vec<usize> = self
                    .def_of(x)
                    .triggers
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| match t.when {
                        When::LaneW5cKwt1(W5cKwt1When::OpponentActivatesLoyalty) => opponent,
                        When::LaneW5cKwt1(W5cKwt1When::YouActivateLoyaltyRemovingAtLeast(n)) => {
                            q == p && removed >= i32::from(n)
                        }
                        _ => false,
                    })
                    .map(|(n, _)| n)
                    .collect();
                for n in hits {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(pw),
                        about: Some(p),
                        ..Game::casting(x, q)
                    });
                }
            }
        }
    }

    /// Whether `id` stays tapped in its controller's untap step (Bombur).
    pub(super) fn w5ckw_held(&self, id: ObjId) -> bool {
        self.def_of(id).lp_pb.w5c_kwt1.untaps_only_with_story
            && !self.lost_abilities(id)
            && !self.w5ckw.enduring[self.obj(id).controller]
    }

    /// The attack tax `defender`'s storied permanents add (attacks on the player only).
    pub(super) fn w5ckw_attack_tax(&self, defender: PlayerId, at_planeswalker: bool) -> u32 {
        if at_planeswalker || !self.w5ckw.enduring[defender] {
            return 0;
        }
        self.permanents(defender)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| u32::from(self.def_of(x).lp_pb.w5c_kwt1.attack_tax_with_story))
            .sum()
    }

    /// Ward granted to `id` by its controller's "artifacts and creatures you control have ward".
    pub(super) fn w5ckw_granted_ward(&self, id: ObjId) -> Vec<ManaCost> {
        let p = self.obj(id).controller;
        let t = self.types_of(id);
        if !self.w5ckw.enduring[p] || !(t.artifact || t.creature) {
            return Vec::new();
        }
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).lp_pb.w5c_kwt1.ward_with_story)
            .filter(|&n| n > 0)
            .map(|n| ManaCost {
                generic: n,
                ..ManaCost::default()
            })
            .collect()
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5ckw_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cKwt1Effect) {
        let p = item.controller;
        match e {
            W5cKwt1Effect::ExileUntilNonlandYouMayCastFree(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                while let Some(&c) = self.players[q].library.last() {
                    self.move_to(c, Zone::Exile);
                    match self.obj(c).zone {
                        Zone::Exile => {}
                        Zone::Library => break, // it couldn't leave: stop rather than loop
                        _ => continue,          // replaced elsewhere: not exiled, so keep going
                    }
                    if !self.types_of(c).land {
                        self.obj_mut(c).cast_free = true;
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                        self.free_casts.push(c);
                        self.free_caster = p;
                        break;
                    }
                }
            }
            W5cKwt1Effect::EnteredDealsPowerDamage(slot) => {
                let Some(it) = item.extra else {
                    return;
                };
                let power =
                    self.w3ca_count_item(w3c_a::W3cACount::Extra(w3c_a::W3cAStat::Power), item, legal);
                let target = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => Target::Player(q),
                    Some(&Chosen::Object(x, _)) if legal[slot as usize] => Target::Object(x),
                    _ => return,
                };
                if power > 0 {
                    self.deal_damage(it, target, power);
                }
            }
            W5cKwt1Effect::CountersOnEnteredIfPt { n, power, toughness } => {
                let Some(it) = item.extra else {
                    return;
                };
                let o = self.obj(it);
                if o.zone == Zone::Battlefield
                    && o.zcc as i32 == item.amount
                    && self.power(it) == power
                    && self.toughness(it) == toughness
                {
                    self.add_counters(it, n);
                }
            }
        }
    }
}
