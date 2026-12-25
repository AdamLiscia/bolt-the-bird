//! Push 4 core, lane P3: effects in which each player, or an opponent, makes a choice while a spell
//! or ability resolves.
//!
//! - One effect starts a [`Run`] (kept in [`W4cP3State`]) and [`W4cP3Effect::Continue`], queued in
//!   front of the resolving entry's other effects before each question, goes on with it. So a
//!   question is always answered before anything else happens, and a player who leaves while they
//!   choose (CR 800.4a) is simply passed over: `Continue` finds the next seat still to choose.
//! - The seat named by the card chooses, in turn order from the active player (CR 101.4) or from
//!   the player the card names; what was chosen earlier is public ([`W4cP3State::choices`]). Only
//!   with exactly one legal choice is nobody asked.
//! - A lone chooser who has left the game is replaced by another opponent, whom the controller names
//!   (CR 800.4g); "that player" and "they" in the result stay the one who left.
//! - This lane's attack and combat damage triggers note their player as they are made
//!   (`w4cp3_note_player`), so it stays right once the attacker or that player is gone.
//! - The results happen together, after the last choice. Permanents with triggered abilities are
//!   moved last, so that they see the others leave (CR 603.10a).
//! - A forced sacrifice offers only what can be sacrificed (`Game::cant_be_sacrificed`, CR 701.21);
//!   "keeps N" offers everything, and what can't be sacrificed just stays.
//! - Piles reuse `Decision::SplitPiles` and `Decision::ChoosePile`, answered here while a run is on.
//!
//! Accepted limits:
//! - Two permanents with "leaves" triggers that leave together may not see each other leave: they
//!   move one after another, watchers last.
//! - "Any number with total power N or less" (`W4cP3Keep::max_power`) is picked one at a time, each
//!   pick keeping the total within N, so a creature with negative power has to be picked before the
//!   ones it makes room for.
//!
//! Reached only from this lane's own cards: every hook elsewhere reads a flag, an effect or a
//! decision that only they have.

use super::*;

/// A list of effects run in order.
pub type Fx = &'static [Effect];

/// Which permanents or cards a choice is among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP3What {
    Any,
    Artifact,
    ArtifactOrEnchantment,
    Creature,
    CreatureNot(&'static str),
    CreatureOf(&'static str),
    CreatureOrEnchantment,
    Enchantment,
    Land,
    NontokenCreature,
    NonlegendaryCreature,
    Nonland,
    Planeswalker,
    /// Push 5 core, lane meta3: a creature with flying (Pick Your Poison).
    W5cCreatureWithFlying,
}

impl W4cP3What {
    /// The kind in words, for a view ("nonlegendary creature").
    pub fn name(self) -> String {
        match self {
            W4cP3What::Any => "any".into(),
            W4cP3What::Artifact => "artifact".into(),
            W4cP3What::ArtifactOrEnchantment => "artifact or enchantment".into(),
            W4cP3What::Creature => "creature".into(),
            W4cP3What::CreatureNot(s) => format!("non-{s} creature"),
            W4cP3What::CreatureOf(s) => format!("{s} creature"),
            W4cP3What::CreatureOrEnchantment => "creature or enchantment".into(),
            W4cP3What::Enchantment => "enchantment".into(),
            W4cP3What::Land => "land".into(),
            W4cP3What::NontokenCreature => "nontoken creature".into(),
            W4cP3What::NonlegendaryCreature => "nonlegendary creature".into(),
            W4cP3What::Nonland => "nonland".into(),
            W4cP3What::Planeswalker => "planeswalker".into(),
            W4cP3What::W5cCreatureWithFlying => "creature with flying".into(),
        }
    }
}

/// Who chooses, or is chosen for, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP3Who {
    You,
    /// Each player, from the active player.
    Each,
    /// "Starting with you, each player."
    EachFromYou,
    /// You, then each other player from the active player (Fortunate Few's ruling; CR 101.4).
    YouThenOthers,
    /// "Starting with the next opponent in turn order, each player."
    EachFromNextOpponent,
    /// Each opponent, in turn order from the active player.
    Opponents,
    /// "Starting with the next opponent in turn order, each opponent."
    OpponentsFromNext,
    /// The active player ("at the beginning of each player's upkeep, that player").
    Active,
    /// The defending player, or the player dealt damage.
    ThatPlayer,
    /// The target player in this slot.
    Slot(u8),
    /// "An opponent": the controller chooses which.
    AnOpponent,
    /// These seats (a bit each), from the active player.
    Seats(u8),
}

/// Where a choice comes from. "They" is the seat of `W4cP3Pick::who` the choice is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP3From {
    /// Permanents they control.
    Controls(W4cP3What),
    /// Their creatures with the greatest power among creatures they control.
    GreatestPower,
    /// Permanents you (the effect's controller) don't control.
    NotYours(W4cP3What),
    /// Permanents they don't control.
    NotTheirs(W4cP3What),
    YourGraveyard(W4cP3What),
    TheirGraveyard(W4cP3What),
    /// The cards the run is about (revealed or exiled).
    Cards(W4cP3What),
}

/// What happens to the chosen objects, once everyone has chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP3Then {
    Sacrifice,
    /// Then you create a token `def` for each one sacrificed.
    SacrificeForTokens {
        def: usize,
    },
    /// Then you gain life equal to its toughness.
    SacrificeForToughness,
    /// Each who sacrificed nothing loses this much life.
    SacrificeOrLose(i32),
    /// The source deals this much damage to each who sacrificed nothing.
    SacrificeOrDamage(i32),
    Destroy,
    /// "Destroy all other nonland permanents."
    DestroyOtherNonland,
    Exile,
    /// This many -1/-1 counters on each.
    Blight(i32),
    /// Onto the battlefield under your control.
    ReturnToYou,
    /// The same with an additional +1/+1 counter, a Vampire in addition to its other types.
    ReturnToYouAsVampire,
    /// Onto the battlefield under the chooser's control; for each, you then return a creature card
    /// of your choice (Tempt with Immortality).
    ReturnOwnTempt,
    ToHand,
    /// You gain control of it until end of turn; it's untapped and gains haste.
    TakeUntapHaste,
    /// You gain control of it until end of turn; it's tapped and attacking that player.
    TakeAttacking,
    /// The chosen cards to your hand, the others to the bottom of your library in a random order.
    HandOthersBottom,
    /// The chosen card to your graveyard, the others to your hand.
    GraveyardOthersHand,
    /// You may cast up to this many of the *other* cards for free.
    CastOthersFree(u8),
}

/// Each seat of `who` chooses one object (or, with `by_you`, you choose one for each of them).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP3Pick {
    pub who: W4cP3Who,
    pub by_you: bool,
    pub from: W4cP3From,
    pub may: bool,
    /// "... that hasn't been chosen."
    pub distinct: bool,
    pub then: W4cP3Then,
}

/// Each seat of `who` chooses which of the permanents they control among `among` to keep (or, with
/// `by_you`, you choose for each of them): so many of each kind of `keep`; the rest are sacrificed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP3Keep {
    pub who: W4cP3Who,
    pub by_you: bool,
    pub among: W4cP3What,
    pub keep: &'static [(W4cP3What, u8)],
    /// "Up to": fewer may be kept, and a permanent fills one place only.
    pub up_to: bool,
    /// "With total power N or less."
    pub max_power: Option<i32>,
    /// "Destroy the rest."
    pub destroy: bool,
}

/// Lane P3's effects ([`Effect::LaneW4cP3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP3Effect {
    Pick(W4cP3Pick),
    Keep(W4cP3Keep),
    /// "Target opponent may have [`yes`]. If they don't, [`no`]."
    Offer {
        slot: u8,
        yes: Fx,
        no: Fx,
    },
    /// "Target opponent may have you create `n` [`def`] tokens. If they don't, [`no`]." The token's
    /// card number is held by value: it differs between pools, so it can't be in a static list.
    OfferTokens {
        slot: u8,
        def: usize,
        n: u8,
        no: Fx,
    },
    /// "[This] gets +1/+0 until end of turn for each artifact defending player controls", counted
    /// once, as it resolves (CR 611.2c). Attacking a planeswalker, that's its controller (CR 508.5).
    PumpSelfPerDefendersArtifact,
    /// "That player faces a villainous choice — [`a`], or [`b`]" (CR 701.55): either may be chosen,
    /// even one that does nothing.
    Villainous {
        a: Fx,
        b: Fx,
    },
    /// "Each player may discard their hand and draw `n` cards"; then `damage` to each opponent who
    /// did.
    MayDiscardHandDraw {
        n: u8,
        damage: i32,
    },
    /// Seize the Spotlight, whole.
    FameOrFortune {
        treasure: usize,
    },
    /// Tempt with Glory, whole.
    TemptWithGlory,
    /// You mill `n` cards; the source deals damage equal to their total mana value to the player in
    /// `slot`.
    MillThenHit {
        n: u8,
        slot: u8,
    },
    /// "Reveal the top `n` cards of your library", then the pick from [`W4cP3From::Cards`].
    RevealThenPick(u8, W4cP3Pick),
    /// "Each player exiles cards from the top of their library until they exile a nonland card",
    /// then the pick among those nonland cards.
    ExileUntilNonlandThenPick(W4cP3Pick),
    /// Fact or Fiction: the top `n`, one pile to your hand, the other to your graveyard.
    PilesFromTop(u8),
    /// Boneyard Parley: the targets, exiled; one pile onto the battlefield under your control, the
    /// other to their owners' graveyards.
    PilesFromTargets,
    /// The player in the slot puts a +1/+1 counter on each creature they control.
    SlotPlayerCountersEach(u8),
    /// "They lose N life": the player the trigger is about, if they're still in the game.
    ThatPlayerLosesLife(i32),
    /// Goes on with the run (the engine's own).
    Continue,
}

/// One resolving effect's run of questions.
#[derive(Clone, Debug)]
struct Run {
    task: W4cP3Effect,
    /// The seats still to choose (or be chosen for), the current one first.
    left: Vec<PlayerId>,
    /// Every seat of the effect.
    seats: Vec<PlayerId>,
    /// "An opponent": named by the controller, also in place of a chooser who left (CR 800.4g).
    name_opponent: bool,
    /// The seat `round`, `count` and `current` belong to.
    seat: Option<PlayerId>,
    round: usize,
    count: u8,
    current: Vec<ObjId>,
    /// What was chosen, and by or for whom.
    picks: Vec<(PlayerId, ObjId)>,
    /// The answers to a question other than a pick (1 yes, 0 no; or the option's number).
    answers: Vec<(PlayerId, u8)>,
    /// The revealed or exiled cards.
    cards: Vec<ObjId>,
    /// The piles so far, and the pile chosen (`true`: the first).
    piles: [Vec<ObjId>; 2],
    chosen_pile: Option<bool>,
}

/// Lane P3's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cP3State {
    run: Option<Box<Run>>,
    /// What Drana is returning right now: it enters already a Vampire.
    entering_vampires: Vec<ObjId>,
}

impl W4cP3State {
    /// What has been chosen so far in the resolving effect, and by or for which seat: public.
    pub fn choices(&self) -> Vec<(PlayerId, ObjId)> {
        self.run.as_ref().map_or(Vec::new(), |r| {
            let now = r
                .seat
                .map_or(Vec::new(), |q| r.current.iter().map(|&c| (q, c)).collect());
            r.picks.iter().copied().chain(now).collect()
        })
    }

    /// The cards the open run is about, revealed or exiled face up.
    pub fn cards(&self) -> &[ObjId] {
        self.run.as_ref().map_or(&[], |r| &r.cards[..])
    }

    /// The open choice as it stands ([`Game::w4cp3_shown`] is what a view may read).
    fn shown(&self) -> Option<W4cP3Shown> {
        let r = self.run.as_ref()?;
        let what = match r.task {
            W4cP3Effect::Keep(k) => k.keep.get(r.round).map(|e| e.0),
            W4cP3Effect::Pick(k)
            | W4cP3Effect::RevealThenPick(_, k)
            | W4cP3Effect::ExileUntilNonlandThenPick(k) => Some(match k.from {
                W4cP3From::GreatestPower => W4cP3What::Creature,
                W4cP3From::Controls(w)
                | W4cP3From::NotYours(w)
                | W4cP3From::NotTheirs(w)
                | W4cP3From::YourGraveyard(w)
                | W4cP3From::TheirGraveyard(w)
                | W4cP3From::Cards(w) => w,
            }),
            _ => None,
        };
        Some(W4cP3Shown {
            cards: r.cards.clone(),
            choices: self.choices(),
            answers: r.answers.clone(),
            kind: what.map(W4cP3What::name),
            seat: r.left.first().or(r.seats.first()).copied(),
        })
    }
}

/// The public state of an open choice ([`Game::w4cp3_shown`]). Nothing here is hidden from anyone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct W4cP3Shown {
    /// The revealed (or exiled) cards the choice is about.
    pub cards: Vec<ObjId>,
    /// What was chosen so far, and by or for which seat.
    pub choices: Vec<(PlayerId, ObjId)>,
    /// The answers so far to a question without cards: 1 yes, 0 no; or the option's number.
    pub answers: Vec<(PlayerId, u8)>,
    /// The kind being chosen ("artifact"), if it's a pick.
    pub kind: Option<String>,
    /// The seat choosing, or being chosen for. `None` while an opponent is still to be named.
    pub seat: Option<PlayerId>,
}

impl W4cP3Effect {
    /// Whether another opponent chooses if its one chooser has left (CR 800.4g): the choice isn't
    /// among that player's own things, and isn't a cost (CR 800.4f).
    fn needs_a_chooser(self) -> bool {
        match self {
            W4cP3Effect::Offer { .. } | W4cP3Effect::OfferTokens { .. } | W4cP3Effect::Villainous { .. } => {
                true
            }
            W4cP3Effect::Pick(k) => {
                let theirs = matches!(
                    k.from,
                    W4cP3From::Controls(_) | W4cP3From::GreatestPower | W4cP3From::TheirGraveyard(_)
                );
                matches!(k.who, W4cP3Who::ThatPlayer | W4cP3Who::Slot(_)) && !k.by_you && !theirs
            }
            _ => false,
        }
    }
}

fn lane(e: W4cP3Effect) -> Effect {
    Effect::LaneW4cP3(e)
}

impl Game {
    /// What every player knows about the choice being made, for a view; `None` with none open. A
    /// card in a library or hand is given only if this effect revealed it (CR 701.20a): everything
    /// else here is on the battlefield, in a graveyard or exiled face up.
    pub fn w4cp3_shown(&self) -> Option<W4cP3Shown> {
        let r = self.w4cp3.run.as_ref()?;
        let reveals = matches!(
            r.task,
            W4cP3Effect::RevealThenPick(..) | W4cP3Effect::PilesFromTop(_)
        );
        let public = |c: ObjId| {
            !matches!(self.obj(c).zone, Zone::Library | Zone::Hand) || reveals && r.cards.contains(&c)
        };
        let mut s = self.w4cp3.shown()?;
        s.cards.retain(|&c| public(c));
        s.choices.retain(|e| public(e.1));
        Some(s)
    }

    /// The subtypes the creature `id` enters with, for "whenever a [subtype] enters": `printed`, and
    /// Vampire if Drana returns it (CR 603.6a: triggers see it as it is on the battlefield). This
    /// lane's own such trigger (High Perfect Morcant) also sees one that isn't printed (a
    /// changeling); other cards' triggers read `printed` as they always did.
    pub(super) fn w4cp3_entering_subtypes(&mut self, id: ObjId, mut printed: Vec<String>) -> Vec<String> {
        if self.w4cp3.entering_vampires.contains(&id) {
            printed.push("Vampire".into());
        }
        let p = self.obj(id).controller;
        let mut hits: Vec<(ObjId, usize)> = Vec::new();
        for x in self.permanents(p).filter(|&x| x != id) {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                let When::AnotherYouControlEntersWithSubtype(sub) = t.when else {
                    continue;
                };
                let mine = t
                    .ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::LaneW4cP3(_)));
                if mine && !printed.iter().any(|s| s == sub) && self.has_subtype(id, sub) {
                    hits.push((x, n));
                }
            }
        }
        for (x, n) in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, p)
            });
        }
        printed
    }

    /// More than two players: this lane's triggers of `a` waiting from `start` on (it attacked, or
    /// dealt combat damage to a player) are about its defending player (CR 508.5), whatever happens
    /// to either before they resolve. Other cards' triggers are left as they are.
    pub(super) fn w4cp3_note_player(&mut self, start: usize, a: ObjId) {
        if self.n_players() == 2 || self.triggered.len() <= start {
            return;
        }
        let mine: Vec<bool> = self
            .def_of(a)
            .triggers
            .iter()
            .map(|t| {
                t.ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::LaneW4cP3(_)))
            })
            .collect();
        if !mine.contains(&true) {
            return;
        }
        let q = self.defending_player(a);
        for t in &mut self.triggered[start..] {
            let StackKind::Trigger(n) = t.kind else { continue };
            if t.source == a && mine.get(n) == Some(&true) {
                t.about.get_or_insert(q);
            }
        }
    }

    fn w4cp3_is(&self, c: ObjId, what: W4cP3What) -> bool {
        let t = if self.obj(c).zone == Zone::Battlefield {
            self.types_of(c)
        } else {
            self.def_of(c).types
        };
        match what {
            W4cP3What::Any => true,
            W4cP3What::Artifact => t.artifact,
            W4cP3What::ArtifactOrEnchantment => t.artifact || t.enchantment,
            W4cP3What::Creature => t.creature,
            W4cP3What::CreatureNot(s) => t.creature && !self.has_subtype(c, s),
            W4cP3What::CreatureOf(s) => t.creature && self.has_subtype(c, s),
            W4cP3What::CreatureOrEnchantment => t.creature || t.enchantment,
            W4cP3What::Enchantment => t.enchantment,
            W4cP3What::Land => t.land,
            W4cP3What::NontokenCreature => t.creature && !self.is_token(c),
            W4cP3What::NonlegendaryCreature => t.creature && !t.legendary,
            W4cP3What::Nonland => !t.land,
            W4cP3What::Planeswalker => t.planeswalker,
            W4cP3What::W5cCreatureWithFlying => {
                let flying = if self.obj(c).zone == Zone::Battlefield {
                    self.keywords(c)
                } else {
                    self.def_of(c).keywords
                };
                t.creature && flying.has(Keywords::FLYING)
            }
        }
    }

    fn w4cp3_seats(&self, item: &StackItem, legal: &[bool], who: W4cP3Who) -> Vec<PlayerId> {
        let you = item.controller;
        let mut v: Vec<PlayerId> = match who {
            W4cP3Who::You => vec![you],
            W4cP3Who::Each => self.apnap().collect(),
            W4cP3Who::EachFromYou => std::iter::once(you).chain(self.opponents(you)).collect(),
            W4cP3Who::YouThenOthers => std::iter::once(you)
                .chain(self.apnap().filter(|&q| q != you))
                .collect(),
            W4cP3Who::EachFromNextOpponent => self.opponents(you).chain(std::iter::once(you)).collect(),
            W4cP3Who::Opponents => self.apnap().filter(|&q| q != you).collect(),
            W4cP3Who::OpponentsFromNext => self.opponents(you).collect(),
            W4cP3Who::Active => vec![self.active],
            W4cP3Who::ThatPlayer => vec![self.damaged_player(item)],
            W4cP3Who::Slot(n) => self.players_for(item, legal, Who::TargetPlayer(n)),
            W4cP3Who::AnOpponent => Vec::new(), // named first
            W4cP3Who::Seats(m) => self.apnap().filter(|&q| m & (1 << q) != 0).collect(),
        };
        v.retain(|&q| !self.has_left(q));
        v
    }

    /// Puts `v` in front of the resolving entry's remaining effects.
    fn w4cp3_queue(&mut self, v: Vec<Effect>) {
        if let Some(r) = self.resolving.as_mut() {
            for e in v.into_iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// Asks `p`, with the run kept and `Continue` queued behind the answer.
    fn w4cp3_ask(&mut self, r: Box<Run>, p: PlayerId, d: Decision) {
        self.w4cp3.run = Some(r);
        self.w4cp3_queue(vec![lane(W4cP3Effect::Continue)]);
        self.ask(p, d);
    }

    pub(super) fn w4cp3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP3Effect) {
        let you = item.controller;
        if self.has_left(you) {
            // CR 800.4a: the resolving spell or ability left the game with its controller.
            self.w4cp3.run = None;
            if let Some(r) = self.resolving.as_mut() {
                r.remaining.clear();
            }
            return;
        }
        let who = match e {
            W4cP3Effect::Continue => {
                if let Some(r) = self.w4cp3.run.take() {
                    self.w4cp3_step(item, r);
                }
                return;
            }
            W4cP3Effect::PumpSelfPerDefendersArtifact => {
                let q = self.damaged_player(item); // an attacker's: the player it attacks
                let n = self.permanents(q).filter(|&c| self.types_of(c).artifact).count() as i32;
                if n > 0 {
                    self.w4cp3_queue(vec![Effect::PumpSelf {
                        power: n,
                        toughness: 0,
                    }]);
                }
                return;
            }
            W4cP3Effect::MillThenHit { n, slot } => {
                let cards = self.mill(you, n as usize);
                let total: u32 = cards.iter().map(|&c| self.def_of(c).cost.mana_value()).sum();
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    if total > 0 && !self.has_left(q) {
                        self.deal_damage(item.source, Target::Player(q), total as i32);
                    }
                }
                return;
            }
            W4cP3Effect::ThatPlayerLosesLife(n) => {
                let q = self.damaged_player(item);
                if !self.has_left(q) {
                    self.lose_life(q, n);
                }
                return;
            }
            W4cP3Effect::SlotPlayerCountersEach(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    for c in self.creatures(q).collect::<Vec<_>>() {
                        self.add_counters(c, 1);
                    }
                }
                return;
            }
            W4cP3Effect::Pick(k)
            | W4cP3Effect::RevealThenPick(_, k)
            | W4cP3Effect::ExileUntilNonlandThenPick(k) => k.who,
            W4cP3Effect::Keep(k) => k.who,
            W4cP3Effect::Offer { slot, .. } | W4cP3Effect::OfferTokens { slot, .. } => W4cP3Who::Slot(slot),
            W4cP3Effect::Villainous { .. } => W4cP3Who::ThatPlayer,
            W4cP3Effect::MayDiscardHandDraw { .. } => W4cP3Who::Each,
            W4cP3Effect::FameOrFortune { .. } | W4cP3Effect::TemptWithGlory => W4cP3Who::Opponents,
            W4cP3Effect::PilesFromTop(_) | W4cP3Effect::PilesFromTargets => W4cP3Who::AnOpponent,
        };
        let mut cards: Vec<ObjId> = Vec::new();
        match e {
            W4cP3Effect::RevealThenPick(n, _) | W4cP3Effect::PilesFromTop(n) => {
                let lib = &self.players[you].library;
                cards = lib.iter().rev().take(n as usize).copied().collect();
            }
            W4cP3Effect::ExileUntilNonlandThenPick(_) => {
                for q in self.apnap() {
                    while let Some(&c) = self.players[q].library.last() {
                        self.move_to(c, Zone::Exile);
                        if !self.def_of(c).types.land {
                            cards.push(c);
                            break;
                        }
                    }
                }
                cards.retain(|&c| self.obj(c).zone == Zone::Exile);
            }
            W4cP3Effect::PilesFromTargets => {
                for n in 0..item.targets.len() {
                    if let Some(c) = Game::slot_object(item, legal, n as u8) {
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            cards.push(c);
                        }
                    }
                }
            }
            W4cP3Effect::TemptWithGlory => {
                for c in self.creatures(you).collect::<Vec<_>>() {
                    self.add_counters(c, 1);
                }
            }
            _ => {}
        }
        let about_cards = matches!(
            e,
            W4cP3Effect::RevealThenPick(..)
                | W4cP3Effect::ExileUntilNonlandThenPick(_)
                | W4cP3Effect::PilesFromTop(_)
                | W4cP3Effect::PilesFromTargets
        );
        if about_cards && cards.is_empty() {
            return; // nothing to choose from: nobody is asked, or named
        }
        let seats = self.w4cp3_seats(item, legal, who);
        self.w4cp3_step(
            item,
            Box::new(Run {
                task: e,
                left: seats.clone(),
                seats,
                name_opponent: who == W4cP3Who::AnOpponent || e.needs_a_chooser(),
                seat: None,
                round: 0,
                count: 0,
                current: Vec::new(),
                picks: Vec::new(),
                answers: Vec::new(),
                cards,
                piles: [Vec::new(), Vec::new()],
                chosen_pile: None,
            }),
        );
    }

    /// Goes on with `r`: the next question, or the results.
    fn w4cp3_step(&mut self, item: &StackItem, mut r: Box<Run>) {
        r.left.retain(|&q| !self.has_left(q));
        r.seats.retain(|&q| !self.has_left(q));
        // What a player who left owned went with them (CR 800.4a), chosen or not.
        let here = |c: &ObjId| !self.has_left(self.obj(*c).owner);
        r.cards.retain(here);
        r.current.retain(here);
        r.count = r.count.min(r.current.len() as u8);
        r.picks.retain(|e| here(&e.1));
        for pile in &mut r.piles {
            pile.retain(here);
        }
        if r.name_opponent && r.seats.is_empty() {
            // None named yet, or the one named left before choosing: another opponent chooses.
            let split = r.piles[0].len() + r.piles[1].len();
            let done = !r.picks.is_empty() || !r.answers.is_empty() || split > 0 && split == r.cards.len();
            if !done {
                if let W4cP3Effect::Pick(k) = r.task {
                    let none = self.w4cp3_options(item, &r, &k, item.controller).is_empty();
                    if k.who != W4cP3Who::AnOpponent && none {
                        return; // nothing to choose from: nobody is named
                    }
                }
                r.piles = [Vec::new(), Vec::new()];
                let opponents: Vec<PlayerId> = self.opponents(item.controller).collect();
                match opponents.as_slice() {
                    [] => return,
                    &[q] => {
                        r.seats = vec![q];
                        r.left = vec![q];
                    }
                    _ => return self.w4cp3_ask(r, item.controller, Decision::W4cP3Opponent),
                }
            }
        }
        match r.task {
            W4cP3Effect::Pick(k)
            | W4cP3Effect::RevealThenPick(_, k)
            | W4cP3Effect::ExileUntilNonlandThenPick(k) => self.w4cp3_picks(item, r, k),
            W4cP3Effect::Keep(k) => self.w4cp3_keeps(item, r, k),
            W4cP3Effect::PilesFromTop(_) | W4cP3Effect::PilesFromTargets => self.w4cp3_piles(item, r),
            task => {
                if let Some(&q) = r.left.first() {
                    let d = match task {
                        W4cP3Effect::Villainous { .. } => Decision::W4cP3Villainous,
                        W4cP3Effect::FameOrFortune { .. } => Decision::W4cP3FameOrFortune,
                        _ => Decision::W4cP3Offer,
                    };
                    return self.w4cp3_ask(r, q, d);
                }
                r.answers.retain(|e| !self.has_left(e.0));
                self.w4cp3_answered(item, &r);
            }
        }
    }

    fn w4cp3_options(&self, item: &StackItem, r: &Run, k: &W4cP3Pick, q: PlayerId) -> Vec<ObjId> {
        let you = item.controller;
        let of = |v: &[ObjId], w: W4cP3What| -> Vec<ObjId> {
            v.iter().copied().filter(|&c| self.w4cp3_is(c, w)).collect()
        };
        let mut v: Vec<ObjId> = match k.from {
            W4cP3From::Controls(w) => self.permanents(q).filter(|&c| self.w4cp3_is(c, w)).collect(),
            W4cP3From::GreatestPower => {
                let most = self.creatures(q).map(|c| self.power(c)).max();
                self.creatures(q)
                    .filter(|&c| Some(self.power(c)) == most)
                    .collect()
            }
            W4cP3From::NotYours(w) => {
                let mut v = of(&self.battlefield, w);
                v.retain(|&c| self.obj(c).controller != you);
                v
            }
            W4cP3From::NotTheirs(w) => {
                let mut v = of(&self.battlefield, w);
                v.retain(|&c| self.obj(c).controller != q);
                v
            }
            W4cP3From::YourGraveyard(w) => of(&self.players[you].graveyard, w),
            W4cP3From::TheirGraveyard(w) => of(&self.players[q].graveyard, w),
            W4cP3From::Cards(w) => of(&r.cards, w),
        };
        if k.then.sacrifices() {
            v.retain(|&c| !self.cant_be_sacrificed(c));
        }
        if k.distinct {
            v.retain(|c| !r.picks.iter().any(|e| e.1 == *c));
        }
        v
    }

    fn w4cp3_picks(&mut self, item: &StackItem, mut r: Box<Run>, k: W4cP3Pick) {
        while let Some(&q) = r.left.first() {
            let from = self.w4cp3_options(item, &r, &k, q);
            if from.is_empty() || from.len() == 1 && !k.may {
                r.picks.extend(from.first().map(|&c| (q, c)));
                r.left.remove(0);
                continue;
            }
            let chooser = if k.by_you { item.controller } else { q };
            let may = k.may;
            let d = if k.then.sacrifices() {
                Decision::W4cP3Sacrifice { from, may }
            } else {
                Decision::W4cP3Pick { from, may }
            };
            return self.w4cp3_ask(r, chooser, d);
        }
        self.w4cp3_picked(item, &r, k.then);
    }

    fn w4cp3_keeps(&mut self, item: &StackItem, mut r: Box<Run>, k: W4cP3Keep) {
        while let Some(&q) = r.left.first() {
            if r.seat != Some(q) {
                r.seat = Some(q);
                r.round = 0;
                r.count = 0;
                r.current.clear();
            }
            while let Some(&(what, n)) = k.keep.get(r.round) {
                let power: i32 = r.current.iter().map(|&c| self.power(c)).sum();
                // With one place for each kind, a permanent of two kinds may be chosen for both
                // (Tragic Arrogance); never twice for the same one.
                let this_round = &r.current[r.current.len() - r.count as usize..];
                let from: Vec<ObjId> = self
                    .permanents(q)
                    .filter(|&c| self.w4cp3_is(c, k.among) && self.w4cp3_is(c, what))
                    .filter(|c| !(this_round.contains(c) || k.up_to && r.current.contains(c)))
                    .filter(|&c| k.max_power.is_none_or(|m| power + self.power(c) <= m))
                    .collect();
                let more = n.saturating_sub(r.count) as usize;
                if more == 0 || from.is_empty() || !k.up_to && from.len() <= more {
                    if more > 0 {
                        r.current.extend(from);
                    }
                    r.round += 1;
                    r.count = 0;
                    continue;
                }
                let chooser = if k.by_you { item.controller } else { q };
                let may = k.up_to;
                return self.w4cp3_ask(r, chooser, Decision::W4cP3Keep { from, may });
            }
            let kept = std::mem::take(&mut r.current);
            r.picks.extend(kept.into_iter().map(|c| (q, c)));
            r.seat = None;
            r.left.remove(0);
        }
        let mut rest: Vec<(PlayerId, ObjId)> = Vec::new();
        for &q in &r.seats {
            rest.extend(
                self.permanents(q)
                    .filter(|&c| self.w4cp3_is(c, k.among) && !r.picks.iter().any(|e| e.1 == c))
                    .map(|c| (q, c)),
            );
        }
        if k.destroy {
            self.w4cp3_destroy(rest.into_iter().map(|e| e.1).collect());
        } else {
            self.w4cp3_sacrifice(rest);
        }
    }

    fn w4cp3_piles(&mut self, item: &StackItem, mut r: Box<Run>) {
        let you = item.controller;
        if r.cards.is_empty() {
            return;
        }
        let [a, b] = r.piles.clone();
        let done = a.len() + b.len();
        if done < r.cards.len() {
            let Some(&q) = r.seats.first() else { return };
            let rest = r.cards[done..].to_vec(); // taken in order
            return self.w4cp3_ask(
                r,
                q,
                // Fact or Fiction and Sphinx of Uthuun reveal; Boneyard Parley's are graveyard cards.
                Decision::SplitPiles {
                    rest,
                    a,
                    b,
                    owner: you,
                    face_down: false,
                },
            );
        }
        let Some(first) = r.chosen_pile.take() else {
            return self.w4cp3_ask(
                r,
                you,
                Decision::ChoosePile {
                    a,
                    b,
                    owner: you,
                    face_down: false,
                },
            );
        };
        let (mine, other) = if first { (a, b) } else { (b, a) };
        if r.task == W4cP3Effect::PilesFromTargets {
            self.w4cp3_return(&mine, you);
            for c in other {
                if self.obj(c).zone == Zone::Exile {
                    self.move_to(c, Zone::Graveyard);
                }
            }
        } else {
            for c in mine {
                self.move_to(c, Zone::Hand);
            }
            for c in other {
                self.move_to(c, Zone::Graveyard);
            }
        }
    }

    /// Permanents with triggered abilities last, so that they see the others leave with them.
    fn w4cp3_watchers_last(&self, v: &mut [(PlayerId, ObjId)]) {
        v.sort_by_key(|e| !self.def_of(e.1).triggers.is_empty());
    }

    /// Each player sacrifices their permanents of `v`, together. Returns those sacrificed.
    fn w4cp3_sacrifice(&mut self, mut v: Vec<(PlayerId, ObjId)>) -> Vec<(PlayerId, ObjId)> {
        v.retain(|&(q, c)| {
            let o = self.obj(c);
            o.zone == Zone::Battlefield && o.controller == q && !self.cant_be_sacrificed(c)
        });
        self.w4cp3_watchers_last(&mut v);
        for &(q, c) in &v {
            self.move_to(c, Zone::Graveyard);
            self.sacrificed(c, q);
        }
        v
    }

    fn w4cp3_destroy(&mut self, v: Vec<ObjId>) {
        let mut w: Vec<(PlayerId, ObjId)> = Vec::new();
        for c in v {
            if self.obj(c).zone == Zone::Battlefield && !w.iter().any(|e| e.1 == c) {
                w.push((0, c));
            }
        }
        self.w4cp3_watchers_last(&mut w);
        for (_, c) in w {
            self.destroy(c);
        }
    }

    /// `cards` onto the battlefield under `p`'s control, together.
    fn w4cp3_return(&mut self, cards: &[ObjId], p: PlayerId) {
        for &c in cards {
            if matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) {
                self.move_to_under(c, p);
            }
        }
        self.entered_together(cards);
    }

    /// Everyone has picked: the results, together.
    fn w4cp3_picked(&mut self, item: &StackItem, r: &Run, then: W4cP3Then) {
        let you = item.controller;
        let src = item.source;
        let cards: Vec<ObjId> = r.picks.iter().map(|e| e.1).collect();
        let others: Vec<ObjId> = r.cards.iter().copied().filter(|c| !cards.contains(c)).collect();
        match then {
            W4cP3Then::Sacrifice => {
                self.w4cp3_sacrifice(r.picks.clone());
            }
            W4cP3Then::SacrificeForTokens { def } => {
                let n = self.w4cp3_sacrifice(r.picks.clone()).len();
                let make = Effect::CreateToken {
                    who: Who::You,
                    def,
                    n: n.min(255) as u8,
                };
                if n > 0 {
                    self.w4cp3_queue(vec![make]);
                }
            }
            W4cP3Then::SacrificeForToughness => {
                let n: i32 = cards.iter().map(|&c| self.toughness(c)).sum();
                if !self.w4cp3_sacrifice(r.picks.clone()).is_empty() && n > 0 {
                    self.gain_life(you, n);
                }
            }
            W4cP3Then::SacrificeOrLose(n) | W4cP3Then::SacrificeOrDamage(n) => {
                self.w4cp3_sacrifice(r.picks.clone());
                for &q in &r.seats {
                    if r.picks.iter().any(|e| e.0 == q) {
                        continue;
                    }
                    if matches!(then, W4cP3Then::SacrificeOrLose(_)) {
                        self.lose_life(q, n);
                    } else {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W4cP3Then::Destroy => self.w4cp3_destroy(cards),
            W4cP3Then::DestroyOtherNonland => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| !self.types_of(c).land && !cards.contains(&c))
                    .collect();
                self.w4cp3_destroy(all);
            }
            W4cP3Then::Exile => {
                for c in cards {
                    self.move_to(c, Zone::Exile);
                }
            }
            W4cP3Then::Blight(n) => {
                for c in cards {
                    let n = self.minus_counters_for(c, n);
                    self.obj_mut(c).counters -= n;
                }
            }
            W4cP3Then::ReturnToYou => self.w4cp3_return(&cards, you),
            W4cP3Then::ReturnToYouAsVampire => {
                // It enters with the counter and already a Vampire (CR 614.1c), so both are set
                // before it moves, and taken back if something keeps it off the battlefield.
                let mut entering = Vec::new();
                for &c in &cards {
                    if self.obj(c).zone == Zone::Graveyard {
                        let zcc = self.obj(c).zcc + 1;
                        self.sacrifice_enter_counters.push((c, zcc, 0, 1));
                        self.obj_mut(c).extra_subtypes.push("Vampire");
                        entering.push((c, zcc));
                    }
                }
                self.w4cp3.entering_vampires = entering.iter().map(|e| e.0).collect();
                self.w4cp3_return(&cards, you);
                self.w4cp3.entering_vampires.clear();
                for (c, zcc) in entering {
                    self.sacrifice_enter_counters.retain(|e| (e.0, e.1) != (c, zcc));
                    if self.obj(c).zone != Zone::Battlefield {
                        self.obj_mut(c).extra_subtypes.retain(|&s| s != "Vampire");
                    }
                }
            }
            W4cP3Then::ReturnOwnTempt => {
                for &(q, c) in &r.picks {
                    self.w4cp3_return(&[c], q);
                }
                let again = lane(W4cP3Effect::Pick(TEMPT_RETURN));
                self.w4cp3_queue(vec![again; r.picks.len()]);
            }
            W4cP3Then::ToHand => {
                for c in cards {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cP3Then::TakeUntapHaste | W4cP3Then::TakeAttacking => {
                for &(q, c) in &r.picks {
                    if self.obj(c).zone == Zone::Battlefield {
                        self.w4cp3_take(item, q, c, then == W4cP3Then::TakeAttacking);
                    }
                }
            }
            W4cP3Then::HandOthersBottom => {
                for c in cards {
                    self.move_to(c, Zone::Hand);
                }
                self.put_among_rest(you, others, false);
            }
            W4cP3Then::GraveyardOthersHand => {
                for c in cards {
                    self.move_to(c, Zone::Graveyard);
                }
                for c in others {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cP3Then::CastOthersFree(n) => {
                for c in others {
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).cast_free = true;
                        self.free_casts.push(c);
                        self.free_casts_max = n;
                        self.free_caster = you;
                    }
                }
            }
        }
    }

    /// You gain control of `c`, which `q` controls, until end of turn.
    fn w4cp3_take(&mut self, item: &StackItem, q: PlayerId, c: ObjId, attacking: bool) {
        let it = StackItem {
            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
            ..item.clone()
        };
        self.run_effect(&it, &[true], Effect::GainControlUntilEot(0));
        if self.obj(c).controller != item.controller {
            return;
        }
        if attacking {
            if !self.obj(c).tapped {
                self.become_tapped(c);
            }
            if self.combat.is_some() && self.types_of(c).creature {
                self.mppa_put_attacking(c, q);
            }
        } else {
            self.run_effect(&it, &[true], Effect::UntapTarget(0));
            let keywords = Keywords::HASTE;
            self.run_effect(&it, &[true], Effect::Grant { slot: 0, keywords });
        }
    }

    /// Everyone has answered a question other than a pick.
    fn w4cp3_answered(&mut self, item: &StackItem, r: &Run) {
        let you = item.controller;
        let with = |n: u8| -> Vec<PlayerId> { r.answers.iter().filter(|e| e.1 == n).map(|e| e.0).collect() };
        match r.task {
            W4cP3Effect::Offer { yes, no, .. } => {
                if let Some(&(_, a)) = r.answers.first() {
                    self.w4cp3_queue(if a == 1 { yes } else { no }.to_vec());
                }
            }
            W4cP3Effect::OfferTokens { def, n, no, .. } => {
                if let Some(&(_, a)) = r.answers.first() {
                    self.w4cp3_queue(if a == 1 {
                        vec![Effect::CreateToken {
                            who: Who::You,
                            def,
                            n,
                        }]
                    } else {
                        no.to_vec()
                    });
                }
            }
            W4cP3Effect::Villainous { a, b } => {
                if let Some(&(_, k)) = r.answers.first() {
                    self.w4cp3_queue(if k == 0 { a } else { b }.to_vec());
                }
            }
            W4cP3Effect::MayDiscardHandDraw { n, damage } => {
                let who = with(1);
                for &q in &who {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
                // After the draws, which may ask about dredge.
                let hits: Vec<Effect> = who
                    .iter()
                    .filter(|&&q| q != you && damage > 0)
                    .map(|&q| Effect::Damage {
                        amount: damage,
                        kicked: None,
                        to: crate::effect::Recipient::Seat(q as u8),
                    })
                    .collect();
                self.w4cp3_queue(hits);
                self.draws_with_dredge(who.into_iter().map(|q| (q, n as u32)).collect(), false);
            }
            W4cP3Effect::FameOrFortune { treasure } => {
                let fame = with(0).into_iter().fold(0u8, |m, q| m | (1 << q));
                let mut v = vec![lane(W4cP3Effect::Pick(W4cP3Pick {
                    who: W4cP3Who::Seats(fame),
                    by_you: true,
                    from: W4cP3From::Controls(W4cP3What::Creature),
                    may: false,
                    distinct: false,
                    then: W4cP3Then::TakeUntapHaste,
                }))];
                for _ in with(1) {
                    v.push(Effect::Draw { who: Who::You, n: 1 });
                    v.push(Effect::CreateToken {
                        who: Who::You,
                        def: treasure,
                        n: 1,
                    });
                }
                self.w4cp3_queue(v);
            }
            W4cP3Effect::TemptWithGlory => {
                let who = with(1);
                for &q in &who {
                    for c in self.creatures(q).collect::<Vec<_>>() {
                        self.add_counters(c, 1);
                    }
                }
                for _ in &who {
                    for c in self.creatures(you).collect::<Vec<_>>() {
                        self.add_counters(c, 1);
                    }
                }
            }
            _ => {}
        }
    }

    /// The answers to this lane's decisions.
    pub(super) fn w4cp3_legal(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W4cP3Pick { from, may }
            | Decision::W4cP3Sacrifice { from, may }
            | Decision::W4cP3Keep { from, may } => {
                let mut v: Vec<Action> = from.iter().copied().map(Action::Pick).collect();
                if *may {
                    v.push(Action::No);
                }
                v
            }
            Decision::W4cP3Offer => vec![Action::Yes, Action::No],
            Decision::W4cP3Villainous | Decision::W4cP3FameOrFortune => {
                vec![Action::Mode(0), Action::Mode(1)]
            }
            Decision::W4cP3Opponent => self.opponents(p).map(Action::ChoosePlayer).collect(),
            Decision::W4cP3TapForCost { source, n, chosen } => {
                let mut v: Vec<Action> = self
                    .w4cp3_tappable(p, *source, *n)
                    .into_iter()
                    .filter(|c| !chosen.contains(c))
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            _ => Vec::new(),
        }
    }

    /// An answer to one of this lane's decisions during a resolution; the queued `Continue` goes on.
    pub(super) fn w4cp3_decide(&mut self, d: Decision, a: Action) {
        let Some(r) = self.w4cp3.run.as_mut() else {
            return;
        };
        if let Action::ChoosePlayer(q) = a {
            r.seats = vec![q];
            r.left = vec![q];
            return;
        }
        match (d, a) {
            (Decision::W4cP3Keep { .. }, Action::Pick(c)) => {
                r.current.push(c);
                r.count += 1;
            }
            (Decision::W4cP3Keep { .. }, _) => {
                r.round += 1;
                r.count = 0;
            }
            (Decision::SplitPiles { rest, .. }, a) => {
                r.piles[usize::from(a != Action::Yes)].extend(rest.first());
            }
            (Decision::ChoosePile { .. }, a) => r.chosen_pile = Some(a == Action::Yes),
            (_, a) => {
                if r.left.is_empty() {
                    return;
                }
                let q = r.left.remove(0);
                match a {
                    Action::Pick(c) => r.picks.push((q, c)),
                    Action::Mode(m) => r.answers.push((q, m)),
                    a => r.answers.push((q, u8::from(a == Action::Yes))),
                }
            }
        }
    }

    /// A player conceded while this lane's question was open: it's asked again (of the same seat, if
    /// it's still there) without what left with them, or dropped with its spell or ability if its
    /// controller is the one who left (CR 800.4a). False if no such question is open.
    pub(super) fn w4cp3_reask(&mut self) -> bool {
        if self.w4cp3.run.is_none() || !matches!(self.pending, Pending::Decide(_)) {
            return false;
        }
        self.decision = None;
        self.continue_resolving(); // `Continue` is next
        if self.pending.player().is_some_and(|x| self.has_left(x)) {
            self.give_priority(self.active);
        }
        true
    }

    /// Whether `d` is a pile question of this lane's (else it's an older card's).
    pub(super) fn w4cp3_piles_asked(&self, d: &Decision) -> bool {
        self.w4cp3.run.is_some() && matches!(d, Decision::SplitPiles { .. } | Decision::ChoosePile { .. })
    }

    // ---- "Tap N untapped [subtype] you control" as a cost, the player choosing which ----

    /// The untapped permanents `p` may tap for ability `n` of `source` (itself included; no {T}, so
    /// summoning sickness doesn't matter, CR 302.6).
    fn w4cp3_tappable(&self, p: PlayerId, source: ObjId, n: usize) -> Vec<ObjId> {
        let Some((sub, _)) = self.activated_of(source, n).w4c_p3_tap else {
            return Vec::new();
        };
        let o = self.obj(source);
        if o.zone != Zone::Battlefield || o.controller != p {
            return Vec::new(); // it left with its owner
        }
        self.permanents(p)
            .filter(|&c| !self.obj(c).tapped && self.has_subtype(c, sub))
            .collect()
    }

    pub(super) fn w4cp3_untapped_at_least(&self, p: PlayerId, sub: &str, n: u8) -> bool {
        self.permanents(p)
            .filter(|&c| !self.obj(c).tapped && self.has_subtype(c, sub))
            .count()
            >= n as usize
    }

    /// `Pick` one more to tap for the cost (paid once there are enough), `No` to call it off.
    pub(super) fn w4cp3_tap_answered(&mut self, p: PlayerId, d: Decision, a: Action) {
        let Decision::W4cP3TapForCost {
            source,
            n,
            mut chosen,
        } = d
        else {
            return;
        };
        let Action::Pick(c) = a else {
            return self.give_priority(p); // nothing was paid
        };
        chosen.push(c);
        // One that left (with its owner, CR 800.4a) since it was picked doesn't count.
        let can = self.w4cp3_tappable(p, source, n);
        chosen.retain(|x| can.contains(x));
        let need = self.activated_of(source, n).w4c_p3_tap.map_or(0, |t| t.1);
        if chosen.len() < need as usize {
            return self.ask(p, Decision::W4cP3TapForCost { source, n, chosen });
        }
        for c in chosen {
            self.become_tapped(c);
        }
        self.activate(p, source, n, None);
    }

    // ---- "You may choose two" on a modal trigger (Shadrix Silverquill) ----

    /// Whether the modal trigger waiting for its mode may be declined.
    pub(super) fn w4cp3_may_decline(&self) -> bool {
        self.mode_pending
            .as_ref()
            .is_some_and(|(i, _)| self.def_of(i.source).lp_pb.w4c_p3_may_decline)
    }

    /// No mode is chosen: the ability is removed from the stack (CR 603.3c).
    pub(super) fn w4cp3_decline(&mut self) {
        if let Some((_, then)) = self.mode_pending.take() {
            self.give_priority(then);
        }
    }
}

/// Tempt with Immortality: "return a creature card from your graveyard to the battlefield".
pub const TEMPT_RETURN: W4cP3Pick = W4cP3Pick {
    who: W4cP3Who::You,
    by_you: false,
    from: W4cP3From::YourGraveyard(W4cP3What::Creature),
    may: false,
    distinct: false,
    then: W4cP3Then::ReturnToYou,
};

impl W4cP3Then {
    fn sacrifices(self) -> bool {
        matches!(
            self,
            W4cP3Then::Sacrifice
                | W4cP3Then::SacrificeForTokens { .. }
                | W4cP3Then::SacrificeForToughness
                | W4cP3Then::SacrificeOrLose(_)
                | W4cP3Then::SacrificeOrDamage(_)
        )
    }
}
