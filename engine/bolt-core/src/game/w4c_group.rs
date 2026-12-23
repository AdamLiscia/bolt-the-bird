//! Push 4 core, lane group: effects in which each player, or each opponent, makes their own choice.
//!
//! - One effect starts a [`Run`] (kept in [`W4cGroupState`]). Before each question
//!   [`W4cGroupEffect::Continue`] is queued in front of the resolving entry's other effects, so the
//!   answer is always in before anything else happens, and a player who leaves while they choose
//!   (CR 800.4a) is passed over.
//! - If the controller leaves, what has begun to resolve finishes (CR 608.2m): the others still choose
//!   and their parts happen. The one who left chooses nothing, gets nothing and isn't affected
//!   ([`W4cGroupEffect::yours_alone`]). Who makes a choice that was theirs is decided in one place,
//!   `Game::w4cg_chooser_for`: nobody. Whether spells finish too: `SPELLS_FINISH`.
//! - The seats choose in turn order from the active player (CR 101.4), or from the player the card
//!   names. What they chose is public ([`W4cGroupState::choices`]) except a card to discard, of which
//!   the others only know that there is one ([`W4cGroupState::discarding`]). With exactly one legal
//!   choice, and no "may" or "up to", nobody is asked.
//! - What was chosen then happens together. Permanents with triggered abilities are moved last, so
//!   that they see the others leave (CR 603.10a).
//! - Targets chosen by someone other than the controller are targets, chosen as the spell or ability
//!   goes on the stack ([`W4cGroupSlot`]); everything about their legality stays with the controller.
//!
//! Accepted limits:
//! - Two permanents with "leaves" triggers that leave together may not see each other leave: they
//!   move one after another (lane mass has the exact version, game/w4c_mass.rs).
//! - A copy of Volcanic Offering whose last legal target goes with a player who leaves while its targets
//!   are chosen is removed from the stack; it could have kept the original's.
//! - Day of the Moon: only the names of the namer's own creature cards and of creatures and creature
//!   cards they can see are offered. A creature nobody has shown yet can't be named ahead of time,
//!   though a later chapter would goad it.
//! - Neyam Shai Murad: a chosen Aura that enchants a card in a graveyard (Animate Dead) stays where it
//!   is, as with Retether.
//!
//! Conundrum Sphinx: a name that isn't one of the namer's own cards is `No`. It could never match, so
//! every outcome can be reached.
//!
//! Every hook outside this file reads [`W4cGroupState::on`], set once a card with
//! `LpPbExt::w4c_group` exists, or a [`Filter::w4c_group`] or effect that only this lane's cards have.

use super::*;

/// A spell that has begun to resolve finishes when its controller leaves, as an ability does (CR
/// 608.2m names both). With `false` it ends at this lane's next step instead.
const SPELLS_FINISH: bool = true;

/// Who chooses, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupWho {
    You,
    /// "Starting with you, each player."
    EachFromYou,
    /// Each opponent, in turn order from the active player.
    Opponents,
    /// These seats (a bit each), in turn order from the active player.
    Seats(u8),
}

/// What each of them chooses one of. "They" is the seat that chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupFrom {
    /// A creature with the greatest mana value among creatures they control.
    GreatestManaValue,
    /// A creature they control.
    TheirCreature,
    /// A creature, anyone's.
    AnyCreature,
    /// A card in their graveyard.
    TheirGraveyard,
    /// A creature they own, whoever controls it.
    TheyOwn,
    /// A permanent card in this seat's graveyard.
    PermanentCardOf(u8),
}

/// What happens to everything chosen, together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupThen {
    /// To its owner's hand.
    ToHand,
    Destroy,
    /// The one who chose it creates a token that's a copy of it.
    CopyToken,
    /// Exiled with the source (`Game::exiled_with`).
    ExileWithSource,
    /// Shuffled into its owner's library.
    ShuffleIn,
    Sacrifice,
    /// You put it onto the battlefield under your control.
    YouPutOntoBattlefield,
}

/// What [`W4cGroupEffect::EvenOut`] evens out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupEven {
    Lands,
    Hand,
    Creatures,
}

/// "Choose an opponent. You and that player each ..." ([`W4cGroupEffect::WithAnOpponent`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupShare {
    /// Create `n` of these tokens.
    Tokens { def: usize, n: u8 },
    /// Gain this much life for each creature that player controls.
    LifePerCreature(i32),
}

/// What a [`Decision::W4cGroupPlayer`] is for, for its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupPlayerWhy {
    /// That player faces a villainous choice.
    Faces,
    /// That player and you each get this.
    Shares(W4cGroupShare),
    /// The opponent who was to choose has left: that player chooses instead (CR 800.4g).
    ChoosesInstead,
}

/// Who faces a villainous choice ([`W4cGroupEffect::Villain`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupFaces {
    /// An opponent of yours with the most life among your opponents, your choice if several have.
    MostLife,
    /// The owner of the object in this slot.
    OwnerOf(u8),
}

/// The second half of a villainous choice, after "they lose N life, or".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupOr {
    /// You create a token that's a copy of the card just exiled (lane C's `W3cObjs::Found`).
    YouCopyThatCard,
    /// They shuffle another creature they own into their library.
    TheyShuffleACreature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cGroupPick {
    pub who: W4cGroupWho,
    pub from: W4cGroupFrom,
    pub may: bool,
    pub then: W4cGroupThen,
}

/// What a [`Decision::W4cGroupPick`] is for, for its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupWhy {
    /// To its owner's hand.
    ToHand,
    Destroy,
    CopyToken,
    Exile,
    ShuffleIn,
    Sacrifice,
    /// The others are sacrificed.
    Keep,
    /// The controller of the resolving ability puts it onto the battlefield under their control.
    GiveThem,
    /// Tap it, to take a creature this player controls (Nihiloor).
    TapAgainst(PlayerId),
}

/// What a [`Decision::W4cGroupMay`] is for, for its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupMay {
    /// "May search their library."
    Search,
    /// "May discard their hand and draw" this many cards.
    NewHand(u32),
    /// "May reveal cards from the top of their library until they reveal a creature card."
    RevealUntilCreature,
}

/// A target slot with something of this lane's about it (`Filter::w4c_group`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cGroupSlot {
    #[default]
    None,
    /// "Target ... of an opponent's choice": the controller names an opponent, who chooses it. It's
    /// a "target" word of its own, so it may be what another slot already has.
    OpponentsChoice,
    /// "Target opponent whose turn it is."
    WhoseTurnItIs,
    /// Chosen by the active player: "target player who controls more creatures than they do and is
    /// their opponent".
    MoreCreaturesThanActive,
    /// The same with lands.
    MoreLandsThanActive,
    /// "With power less than or equal to the tapped creature's power": the trigger's `extra`, whose
    /// zone-change count is the trigger's `amount` (as it last existed, once it's gone).
    PowerAtMostTapped,
}

/// This lane's triggers ([`When::W4cGroup`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupWhen {
    /// "Whenever you attack with a creature an opponent owns": once for each; `about` is its owner.
    YouAttackWithOpponentsCreature,
}

/// Lane group's effects ([`Effect::LaneW4cGroup`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGroupEffect {
    Pick(W4cGroupPick),
    /// "For each player, choose friend or foe. Each friend [chooses a creature they control for
    /// `friend`]. Each foe [the same for `foe`]."
    FriendOrFoe {
        friend: W4cGroupThen,
        foe: W4cGroupThen,
    },
    /// "Each player chooses a creature type and returns any number of cards of that type from their
    /// graveyard to their hand."
    TypeToHand,
    /// "Each player may search their library for [`what`], put it into their hand, then shuffle."
    /// With `discard`, first "each player may discard a card", and only those who did may search.
    MaySearch {
        discard: bool,
        what: SearchFor,
    },
    /// "Each player chooses a card name. Then each player reveals the top card of their library": to
    /// their hand if it has that name, else to the bottom of their library.
    NameTopCard,
    /// The active player may reveal cards until a creature card: onto the battlefield, the others
    /// into their graveyard (Oath of Druids).
    ActiveMayRevealCreature,
    /// The active player may put a basic land card from their library onto the battlefield, then
    /// shuffles (Oath of Lieges).
    ActiveMaySearchBasic,
    /// You gain control of every target for as long as the source remains on the battlefield.
    TakeWhileSourceRemains,
    /// You gain control of the target in this slot for as long as you control the source.
    TakeWhileYouControlSource(u8),
    /// "For each opponent, tap up to one untapped creature you control. When you do, [trigger]", a
    /// trigger of its own for each, with that opponent as `about` ([`W4cGroupSlot::PowerAtMostTapped`]).
    TapForEachOpponent {
        trigger: usize,
    },
    /// The player in slot `player` puts the card in slot `card` onto the battlefield under their
    /// control. It gains haste, you goad it, and it's exiled at the beginning of the next end step.
    GiveGoaded {
        player: u8,
        card: u8,
    },
    /// Destroys the first `n` targets, together.
    DestroyFirst(u8),
    /// Each creature card you own exiled with the source returns to the battlefield.
    ReturnExiledCreatures,
    /// The player in this slot "discards two cards unless they discard a land card".
    DiscardTwoUnlessLand(u8),
    /// "You and defending player each [...] discard a card. Put two +1/+1 counters on [the source] if
    /// you discarded the card with the greatest mana value among those cards or tied for greatest."
    DiscardForCounters,
    /// "Choose a creature card name, then goad all creatures with a name chosen for [the source]."
    NameAndGoad,
    /// Returns every card of this type from your graveyard to your hand.
    ReturnType(&'static str),
    /// You may put a creature card of this type from your hand onto the battlefield.
    PutFromHand(&'static str),
    /// "If you control `n` or more [`subtype`], you win the game."
    WinWith {
        subtype: &'static str,
        n: usize,
    },
    /// Its owner shuffles the object in this slot into their library.
    ShuffleIn(u8),
    /// "[`who`] faces a villainous choice — They lose `life` life, or [`or`]." Either may be chosen,
    /// even one that does nothing (CR 701.55).
    Villain {
        who: W4cGroupFaces,
        life: i32,
        or: W4cGroupOr,
    },
    /// Each target's controller may exile it. Then you search for up to as many land cards, tapped
    /// onto the battlefield, as targets are still there. One that isn't a legal target any more as
    /// this resolves doesn't count (CR 608.2b).
    MayExileThenLands,
    /// "Each player chooses a number of [lands they control] equal to the number [...] the player who
    /// controls the fewest [controls], then sacrifices the rest"; cards in hand are discarded the same
    /// way. The number is counted as this part of the effect starts.
    EvenOut(W4cGroupEven),
    /// "Choose an opponent. You and that player each ..."
    WithAnOpponent(W4cGroupShare),
    /// "Each player may discard their hand and draw cards equal to the greatest mana value of a
    /// commander they own on the battlefield or in the command zone."
    MayNewHandByCommander,
    /// That player returns the target to their hand. If they do, they choose a permanent card in your
    /// graveyard, which you put onto the battlefield under your control.
    ReturnThenTheyChoose,
    /// Returns to your hand all creature cards in your graveyard that were put there this turn.
    ReturnCreaturesPutThisTurn,
    /// Goes on with the run (the engine's own).
    Continue,
}

/// One resolving effect's run of questions.
#[derive(Clone, Debug)]
struct Run {
    task: W4cGroupEffect,
    /// The seats still to answer (or be answered for), the current one first.
    left: Vec<PlayerId>,
    /// Everyone who was to answer the first question.
    seats: Vec<PlayerId>,
    /// The discards are done (`MaySearch`), or it's known who faces the choice (`Villain`).
    searching: bool,
    /// Who said yes and searches now.
    searcher: Option<PlayerId>,
    /// The creature type the current seat chose.
    kind: Option<(PlayerId, String)>,
    /// Friends, or those who set a card aside to discard.
    said: Vec<PlayerId>,
    /// The names chosen (`None`: another card's).
    names: Vec<(PlayerId, Option<String>)>,
    /// What was chosen, by or for whom, with its zone-change count.
    picks: Vec<(PlayerId, ObjId, u32)>,
    /// The legal targets (`MayExileThenLands`).
    targets: Vec<ObjId>,
    /// Who faced the villainous choice, and which half they chose.
    faced: Option<(PlayerId, u8)>,
    /// How many each player keeps (`EvenOut`).
    keep: usize,
    /// The opponent who was to choose has left, and another one does it for them (CR 800.4g).
    instead: bool,
}

/// Lane group's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cGroupState {
    pub on: bool,
    run: Option<Box<Run>>,
    /// The names chosen for a permanent (it, its zone-change count, the name): Day of the Moon.
    named: Vec<(ObjId, u32, String)>,
}

impl W4cGroupState {
    /// What has been chosen openly so far in the resolving effect, and by or for which seat. Cards
    /// chosen in a hand aren't.
    pub fn choices(&self) -> Vec<(PlayerId, ObjId)> {
        self.run
            .as_ref()
            .filter(|r| !r.task.picks_in_hand())
            .map_or(Vec::new(), |r| r.picks.iter().map(|e| (e.0, e.1)).collect())
    }

    /// Who will discard a card, by choice or because it's all they have (public; which card isn't).
    pub fn discarding(&self) -> Vec<PlayerId> {
        let mut v = Vec::new();
        for e in self
            .run
            .iter()
            .filter(|r| r.task.picks_in_hand())
            .flat_map(|r| &r.picks)
        {
            if !v.contains(&e.0) {
                v.push(e.0);
            }
        }
        v
    }

    /// The card names chosen so far (`None`: a card the namer doesn't own).
    pub fn names(&self) -> Vec<(PlayerId, Option<String>)> {
        self.run.as_ref().map_or(Vec::new(), |r| r.names.clone())
    }
}

impl W4cGroupEffect {
    /// Whether only the controller chooses, does or gets anything here: nothing happens once they've
    /// left the game.
    fn yours_alone(self) -> bool {
        matches!(
            self,
            W4cGroupEffect::TakeWhileSourceRemains
                | W4cGroupEffect::TakeWhileYouControlSource(_)
                | W4cGroupEffect::TapForEachOpponent { .. }
                | W4cGroupEffect::GiveGoaded { .. }
                | W4cGroupEffect::ReturnExiledCreatures
                | W4cGroupEffect::NameAndGoad
                | W4cGroupEffect::ReturnType(_)
                | W4cGroupEffect::PutFromHand(_)
                | W4cGroupEffect::WinWith { .. }
                | W4cGroupEffect::ReturnCreaturesPutThisTurn
        )
    }

    fn picks_in_hand(self) -> bool {
        matches!(
            self,
            W4cGroupEffect::MaySearch { .. }
                | W4cGroupEffect::DiscardTwoUnlessLand(_)
                | W4cGroupEffect::DiscardForCounters
                | W4cGroupEffect::PutFromHand(_)
                | W4cGroupEffect::EvenOut(W4cGroupEven::Hand)
        )
    }
}

impl W4cGroupThen {
    fn why(self) -> W4cGroupWhy {
        match self {
            W4cGroupThen::ToHand => W4cGroupWhy::ToHand,
            W4cGroupThen::Destroy => W4cGroupWhy::Destroy,
            W4cGroupThen::CopyToken => W4cGroupWhy::CopyToken,
            W4cGroupThen::ExileWithSource => W4cGroupWhy::Exile,
            W4cGroupThen::ShuffleIn => W4cGroupWhy::ShuffleIn,
            W4cGroupThen::Sacrifice => W4cGroupWhy::Sacrifice,
            W4cGroupThen::YouPutOntoBattlefield => W4cGroupWhy::GiveThem,
        }
    }
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4cg_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cgroup.on |= d.lp_pb.w4c_group || d.back.as_deref().is_some_and(|b| b.lp_pb.w4c_group);
    }

    // ---- targets ----

    /// Whether player `q` is what this lane's slot asks for.
    pub(super) fn w4cg_player_ok(&self, f: &Filter, q: PlayerId) -> bool {
        let a = self.active;
        let more = |of: fn(&Types) -> bool| {
            let count = |p: PlayerId| self.permanents(p).filter(|&x| of(&self.types_of(x))).count();
            q != a && !self.has_left(a) && count(q) > count(a)
        };
        match f.w4c_group {
            W4cGroupSlot::WhoseTurnItIs => q == a,
            W4cGroupSlot::MoreCreaturesThanActive => more(|t| t.creature),
            W4cGroupSlot::MoreLandsThanActive => more(|t| t.land),
            _ => true,
        }
    }

    /// Whether permanent `x` is what this lane's slot of `item` asks for.
    pub(super) fn w4cg_slot_ok(&self, item: &StackItem, f: &Filter, x: ObjId) -> bool {
        if f.w4c_group != W4cGroupSlot::PowerAtMostTapped {
            return true;
        }
        let Some(c) = item.extra else { return false };
        let o = self.obj(c);
        let there = o.zone == Zone::Battlefield && o.zcc as i32 == item.amount;
        self.power(x) <= if there { self.power(c) } else { o.last_power }
    }

    /// Whether the active player, not its controller, chooses the targets of the trigger `item`.
    pub(super) fn w4cg_active_chooses(&self, item: &StackItem) -> bool {
        self.ability_of(item).targets.iter().any(|f| {
            matches!(
                f.w4c_group,
                W4cGroupSlot::MoreCreaturesThanActive | W4cGroupSlot::MoreLandsThanActive
            )
        })
    }

    fn w4cg_opponent_chooses(&self, item: &StackItem) -> bool {
        let slots = &self.ability_of(item).targets;
        slots.iter().any(|f| f.w4c_group == W4cGroupSlot::OpponentsChoice)
    }

    /// A target was chosen and there are more to choose: by the controller, or by the opponent they
    /// name now.
    pub(super) fn w4cg_next_chooser(&mut self) {
        let Some(c) = self.choosing.as_ref() else {
            return;
        };
        if !self.w4cg_opponent_chooses(&c.item) {
            return;
        }
        let you = c.item.controller;
        let slot = self.ability_of(&c.item).targets.get(c.item.targets.len());
        if slot.is_none_or(|f| f.w4c_group != W4cGroupSlot::OpponentsChoice) {
            self.pending = Pending::ChooseTarget(you);
            return;
        }
        let opponents: Vec<PlayerId> = self.opponents(you).collect();
        match opponents.as_slice() {
            [] => self.pending = Pending::ChooseTarget(you),
            &[q] => self.pending = Pending::ChooseTarget(q),
            _ => {
                self.decision = Some(Decision::W4cGroupOpponent);
                self.pending = Pending::Decide(you);
            }
        }
    }

    // ---- triggers ----

    /// Waiting triggers with effect `e` are about the player their source attacks (Cait, Neyam Shai
    /// Murad): still that player once the source has left combat.
    pub(super) fn w4cg_note_defender(&mut self, e: W4cGroupEffect) {
        for i in 0..self.triggered.len() {
            let t = &self.triggered[i];
            let mine = t.about.is_none() && self.ability_of(t).effects.contains(&Effect::LaneW4cGroup(e));
            if mine {
                let q = self.defending_player(t.source);
                self.triggered[i].about = Some(q);
            }
        }
    }

    pub(super) fn w4cg_attacks_declared(&mut self) {
        self.w4cg_note_defender(W4cGroupEffect::DiscardForCounters);
        let p = self.active;
        let theirs: Vec<(ObjId, PlayerId)> = self.combat.as_ref().map_or(Vec::new(), |c| {
            let all = c.attackers.iter().map(|&a| (a, self.obj(a).owner));
            all.filter(|e| e.1 != p).collect()
        });
        if theirs.is_empty() {
            return;
        }
        let when = When::W4cGroup(W4cGroupWhen::YouAttackWithOpponentsCreature);
        for id in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(id) {
                continue;
            }
            let whens: Vec<When> = self.def_of(id).triggers.iter().map(|t| t.when).collect();
            for (n, _) in whens.into_iter().enumerate().filter(|e| e.1 == when) {
                for &(a, owner) in &theirs {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(a),
                        about: Some(owner),
                        ..Game::casting(id, p)
                    });
                }
            }
        }
    }

    // ---- effects ----

    fn w4cg_seats(&self, you: PlayerId, who: W4cGroupWho) -> Vec<PlayerId> {
        let mut v: Vec<PlayerId> = match who {
            W4cGroupWho::You => vec![you],
            W4cGroupWho::EachFromYou => std::iter::once(you).chain(self.opponents(you)).collect(),
            W4cGroupWho::Opponents => self.apnap().filter(|&q| q != you).collect(),
            W4cGroupWho::Seats(m) => self.apnap().filter(|&q| m & (1 << q) != 0).collect(),
        };
        v.retain(|&q| !self.has_left(q));
        v
    }

    /// Puts `v` in front of the resolving entry's remaining effects.
    fn w4cg_queue(&mut self, v: Vec<W4cGroupEffect>) {
        if let Some(r) = self.resolving.as_mut() {
            for e in v.into_iter().rev() {
                r.remaining.push_front(Effect::LaneW4cGroup(e));
            }
        }
    }

    /// Who makes a choice that belongs to the controller `you`: `None`, nobody, once they've left the
    /// game, and what hangs on it doesn't happen. (The next player in turn order instead, if CR 800.4h
    /// covers it: `Some(self.next_seat(you))`.)
    fn w4cg_chooser_for(&self, you: PlayerId) -> Option<PlayerId> {
        (!self.has_left(you)).then_some(you)
    }

    /// Asks `p`, with the run kept and `Continue` queued behind the answer. The run ends if `p` has
    /// left: `Continue` would only ask again.
    fn w4cg_ask(&mut self, r: Box<Run>, p: PlayerId, d: Decision) {
        if self.has_left(p) {
            return;
        }
        self.w4cgroup.run = Some(r);
        self.w4cg_queue(vec![W4cGroupEffect::Continue]);
        self.ask(p, d);
    }

    /// The source's zone-change count, if it's still the permanent the ability came from.
    fn w4cg_source_here(&self, item: &StackItem) -> Option<u32> {
        let o = self.obj(item.source);
        (o.zone == Zone::Battlefield && self.still_same_source(item)).then_some(o.zcc)
    }

    pub(super) fn w4cg_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGroupEffect) {
        let (you, src) = (item.controller, item.source);
        if self.has_left(you) {
            let spell = matches!(item.kind, StackKind::Spell | StackKind::SpellCopy);
            if spell && !SPELLS_FINISH {
                self.w4cgroup.run = None;
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear();
                }
                return;
            }
            if e.yours_alone() {
                return;
            }
        }
        let seats = match e {
            W4cGroupEffect::Continue => {
                if let Some(r) = self.w4cgroup.run.take() {
                    self.w4cg_step(item, r);
                }
                return;
            }
            W4cGroupEffect::Pick(k) => self.w4cg_seats(you, k.who),
            W4cGroupEffect::FriendOrFoe { .. } => self.w4cg_seats(you, W4cGroupWho::EachFromYou),
            W4cGroupEffect::TypeToHand | W4cGroupEffect::NameTopCard => self.apnap().collect(),
            W4cGroupEffect::MaySearch { .. } => {
                self.lppd.held.clear();
                self.apnap().collect()
            }
            W4cGroupEffect::ActiveMayRevealCreature | W4cGroupEffect::ActiveMaySearchBasic => {
                self.w4cg_seats(you, W4cGroupWho::Seats(1 << self.active))
            }
            W4cGroupEffect::TapForEachOpponent { .. } => self.w4cg_seats(you, W4cGroupWho::Opponents),
            W4cGroupEffect::TakeWhileSourceRemains => {
                // CR 611.2b: if the source has already left, the effect does nothing.
                if let Some(zcc) = self.w4cg_source_here(item) {
                    for n in 0..item.targets.len() {
                        if let Some((c, before)) = self.w4cg_take(item, legal, n as u8) {
                            let entry = (c, self.obj(c).zcc, src, zcc, you, before);
                            self.lppa.control_while_on_battlefield.push(entry);
                        }
                    }
                }
                return;
            }
            W4cGroupEffect::TakeWhileYouControlSource(n) => {
                let here = self.w4cg_source_here(item);
                if let Some(zcc) = here.filter(|_| self.obj(src).controller == you) {
                    if let Some((c, before)) = self.w4cg_take(item, legal, n) {
                        let entry = (c, self.obj(c).zcc, src, zcc, you, before);
                        self.control_while.push(entry);
                    }
                }
                return;
            }
            W4cGroupEffect::GiveGoaded { player, card } => {
                return self.w4cg_give_goaded(item, legal, player, card);
            }
            W4cGroupEffect::DestroyFirst(k) => {
                let all = (0..k).filter_map(|n| Game::slot_object(item, legal, n));
                let all: Vec<ObjId> = all.collect();
                return self.w4cg_leave(all, W4cGroupThen::Destroy);
            }
            W4cGroupEffect::ReturnExiledCreatures => return self.w4cg_return_exiled(item),
            W4cGroupEffect::NameAndGoad | W4cGroupEffect::PutFromHand(_) => vec![you],
            W4cGroupEffect::DiscardTwoUnlessLand(n) => self.players_for(item, legal, Who::TargetPlayer(n)),
            W4cGroupEffect::DiscardForCounters => {
                let them = self.damaged_player(item);
                self.apnap().filter(|&q| q == you || q == them).collect()
            }
            W4cGroupEffect::Villain { who, .. } => match who {
                W4cGroupFaces::MostLife => Vec::new(), // chosen first
                W4cGroupFaces::OwnerOf(n) => {
                    let c = Game::slot_object(item, legal, n);
                    c.map(|c| self.obj(c).owner).into_iter().collect()
                }
            },
            W4cGroupEffect::MayExileThenLands
            | W4cGroupEffect::EvenOut(_)
            | W4cGroupEffect::MayNewHandByCommander => self.apnap().collect(),
            W4cGroupEffect::WithAnOpponent(_) => Vec::new(), // chosen first
            W4cGroupEffect::ReturnThenTheyChoose => {
                let Some(c) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                let them = self.obj(c).owner;
                self.move_to(c, Zone::Hand);
                if self.obj(c).zone != Zone::Graveyard {
                    self.w4cg_queue(vec![W4cGroupEffect::Pick(W4cGroupPick {
                        who: W4cGroupWho::Seats(1 << them),
                        from: W4cGroupFrom::PermanentCardOf(you as u8),
                        may: false,
                        then: W4cGroupThen::YouPutOntoBattlefield,
                    })]);
                }
                return;
            }
            W4cGroupEffect::ReturnCreaturesPutThisTurn => {
                for c in self.players[you].graveyard.clone() {
                    if self.def_of(c).types.creature && self.obj(c).graveyard_turn == self.turn {
                        self.move_to(c, Zone::Hand);
                    }
                }
                return;
            }
            W4cGroupEffect::ReturnType(kind) => {
                for c in self.players[you].graveyard.clone() {
                    if self.has_subtype(c, kind) {
                        self.move_to(c, Zone::Hand);
                    }
                }
                return;
            }
            W4cGroupEffect::WinWith { subtype, n } => {
                if self
                    .permanents(you)
                    .filter(|&x| self.has_subtype(x, subtype))
                    .count()
                    >= n
                {
                    self.win_game(you);
                }
                return;
            }
            W4cGroupEffect::ShuffleIn(n) => {
                if let Some(c) = Game::slot_object(item, legal, n) {
                    self.w4cg_shuffle_in(vec![c]);
                }
                return;
            }
        };
        let keep = match e {
            W4cGroupEffect::EvenOut(what) => {
                let counts = seats.iter().map(|&q| self.w4cg_even(what, q).len());
                counts.min().unwrap_or(0)
            }
            _ => 0,
        };
        self.w4cg_step(
            item,
            Box::new(Run {
                task: e,
                left: seats.clone(),
                seats,
                searching: matches!(
                    e,
                    W4cGroupEffect::MaySearch { discard: false, .. }
                        | W4cGroupEffect::Villain {
                            who: W4cGroupFaces::OwnerOf(_),
                            ..
                        }
                ),
                searcher: None,
                kind: None,
                said: Vec::new(),
                names: Vec::new(),
                picks: Vec::new(),
                targets: (0..item.targets.len())
                    .filter_map(|n| Game::slot_object(item, legal, n as u8))
                    .collect(),
                faced: None,
                keep,
                instead: false,
            }),
        );
    }

    /// The only opponent who was to choose for `you` has left: you choose another one, who does
    /// (CR 800.4g). Gives the run back if there's no choice of who that is, or you have left too: then
    /// nobody chooses.
    fn w4cg_another_chooses(&mut self, mut r: Box<Run>, you: PlayerId) -> Option<Box<Run>> {
        let Some(by) = self.w4cg_chooser_for(you) else {
            return Some(r);
        };
        r.instead = true;
        let from: Vec<PlayerId> = self.opponents(you).collect();
        if from.len() > 1 {
            let why = W4cGroupPlayerWhy::ChoosesInstead;
            self.w4cg_ask(r, by, Decision::W4cGroupPlayer { from, why });
            return None;
        }
        r.left = from;
        Some(r)
    }

    /// Goes on with `r`: the next question, or the results.
    fn w4cg_step(&mut self, item: &StackItem, mut r: Box<Run>) {
        let you = item.controller;
        r.left.retain(|&q| !self.has_left(q));
        r.seats.retain(|&q| !self.has_left(q));
        r.said.retain(|&q| !self.has_left(q));
        // What a player who left owned went with them (CR 800.4a), chosen or not.
        r.picks.retain(|&(_, c, zcc)| self.obj(c).zcc == zcc);
        let you_left = self.has_left(you);
        if you_left && r.task.yours_alone() {
            return;
        }
        match r.task {
            W4cGroupEffect::Pick(k) => {
                // Not for "each player": one who has left isn't one of them.
                let theirs = matches!(k.from, W4cGroupFrom::PermanentCardOf(_));
                if theirs
                    && r.left.is_empty()
                    && r.picks.is_empty()
                    && !self.w4cg_options(k.from, you).is_empty()
                {
                    let Some(back) = self.w4cg_another_chooses(r, you) else {
                        return;
                    };
                    r = back;
                }
                while let Some(&q) = r.left.first() {
                    let from = self.w4cg_options(k.from, q);
                    if from.is_empty() || from.len() == 1 && !k.may {
                        r.picks.extend(from.first().map(|&c| (q, c, self.obj(c).zcc)));
                        r.left.remove(0);
                        continue;
                    }
                    let (may, why) = (k.may, k.then.why());
                    return self.w4cg_ask(r, q, Decision::W4cGroupPick { from, may, why });
                }
                self.w4cg_picked(item, &r, k.then);
            }
            W4cGroupEffect::FriendOrFoe { friend, foe } => {
                if let Some(&player) = r.left.first() {
                    if let Some(by) = self.w4cg_chooser_for(you) {
                        return self.w4cg_ask(r, by, Decision::W4cGroupFriendOrFoe { player });
                    }
                    // Those not chosen for by now are neither.
                    let rest = std::mem::take(&mut r.left);
                    r.seats.retain(|q| !rest.contains(q));
                }
                let seats = |friends: bool| {
                    let v = r.seats.iter().filter(|&q| r.said.contains(q) == friends);
                    v.fold(0u8, |m, &q| m | (1 << q))
                };
                let pick = |mask: u8, then: W4cGroupThen| {
                    W4cGroupEffect::Pick(W4cGroupPick {
                        who: W4cGroupWho::Seats(mask),
                        from: W4cGroupFrom::TheirCreature,
                        may: false,
                        then,
                    })
                };
                let next = vec![pick(seats(true), friend), pick(seats(false), foe)];
                self.w4cg_queue(next);
            }
            W4cGroupEffect::TypeToHand => self.w4cg_types(r),
            W4cGroupEffect::MaySearch { what, .. } => self.w4cg_searches(r, what),
            W4cGroupEffect::NameTopCard => {
                while let Some(&q) = r.left.first() {
                    if self.players[q].library.is_empty() {
                        r.left.remove(0); // nothing to reveal, whatever they name
                        continue;
                    }
                    let names = self.w4cg_nameable(q, false);
                    return self.w4cg_ask(
                        r,
                        q,
                        Decision::W4cGroupName {
                            creature: false,
                            names,
                        },
                    );
                }
                self.w4cg_reveal_tops(&r);
            }
            W4cGroupEffect::ActiveMayRevealCreature => {
                let Some(&q) = r.seats.first() else { return };
                if r.left.is_empty() {
                    if r.said.contains(&q) {
                        self.w4cg_reveal_until_creature(q);
                    }
                } else if !self.players[q].library.is_empty() {
                    let why = W4cGroupMay::RevealUntilCreature;
                    self.w4cg_ask(r, q, Decision::W4cGroupMay { why });
                }
            }
            W4cGroupEffect::ActiveMaySearchBasic => {
                if let Some(q) = r.searcher.take() {
                    let search = Decision::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: false },
                        left: 1,
                    };
                    if !self.has_left(q) {
                        self.ask(q, search); // the last question
                    }
                } else if let Some(&q) = r.left.first() {
                    let why = W4cGroupMay::Search;
                    self.w4cg_ask(r, q, Decision::W4cGroupMay { why });
                }
            }
            W4cGroupEffect::TapForEachOpponent { trigger } => {
                while let Some(&q) = r.left.first() {
                    let from: Vec<ObjId> = self
                        .creatures(you)
                        .filter(|&c| !self.obj(c).tapped && !r.picks.iter().any(|e| e.1 == c))
                        .collect();
                    if from.is_empty() {
                        r.left.remove(0);
                        continue;
                    }
                    let why = W4cGroupWhy::TapAgainst(q);
                    return self.w4cg_ask(r, you, Decision::W4cGroupPick { from, may: true, why });
                }
                self.w4cg_tapped(item, &r, trigger);
            }
            W4cGroupEffect::DiscardTwoUnlessLand(_) => {
                while let Some(&q) = r.left.first() {
                    let land = r.picks.first().is_some_and(|e| self.def_of(e.1).types.land);
                    let hand = self.players[q].hand.iter().copied();
                    let rest: Vec<ObjId> = hand.filter(|c| !r.picks.iter().any(|e| e.1 == *c)).collect();
                    if land || r.picks.len() >= 2 || rest.is_empty() {
                        break;
                    }
                    if let &[c] = rest.as_slice() {
                        r.picks.push((q, c, self.obj(c).zcc));
                        continue;
                    }
                    return self.w4cg_ask(r, q, Decision::W4cGroupDiscard { may: false });
                }
                for &(_, c, _) in &r.picks {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            W4cGroupEffect::DiscardForCounters => {
                while let Some(&q) = r.left.first() {
                    if let &[c] = self.players[q].hand.as_slice() {
                        r.picks.push((q, c, self.obj(c).zcc));
                    } else if !self.players[q].hand.is_empty() {
                        return self.w4cg_ask(r, q, Decision::W4cGroupDiscard { may: false });
                    }
                    r.left.remove(0);
                }
                let of = |mine: bool| {
                    let v = r.picks.iter().filter(|e| !mine || e.0 == you);
                    v.map(|e| self.w4cg_mana_value(e.1)).max()
                };
                let greatest = of(true).is_some() && of(true) == of(false);
                for &(_, c, _) in &r.picks {
                    self.move_to(c, Zone::Graveyard);
                }
                if greatest && self.w4cg_source_here(item).is_some() {
                    self.add_counters(item.source, 2);
                }
            }
            W4cGroupEffect::NameAndGoad => {
                if let Some(&q) = r.left.first() {
                    let names = self.w4cg_nameable(q, true);
                    return self.w4cg_ask(
                        r,
                        q,
                        Decision::W4cGroupName {
                            creature: true,
                            names,
                        },
                    );
                }
                self.w4cg_goad_named(item, &r);
            }
            W4cGroupEffect::PutFromHand(kind) => {
                if let Some(&q) = r.left.first() {
                    if !self.w4cg_from_hand(q, kind).is_empty() {
                        return self.w4cg_ask(r, q, Decision::W4cGroupFromHand { kind });
                    }
                }
                for &(_, c, _) in &r.picks {
                    self.move_to(c, Zone::Battlefield);
                }
            }
            W4cGroupEffect::Villain { life, or, .. } => {
                if !r.searching {
                    let Some(by) = self.w4cg_chooser_for(you) else {
                        return; // nobody was chosen
                    };
                    let most = self.opponents(you).map(|q| self.players[q].life).max();
                    let from: Vec<PlayerId> = self
                        .opponents(you)
                        .filter(|&q| Some(self.players[q].life) == most)
                        .collect();
                    if from.len() > 1 {
                        let why = W4cGroupPlayerWhy::Faces;
                        return self.w4cg_ask(r, by, Decision::W4cGroupPlayer { from, why });
                    }
                    r.left = from;
                    r.searching = true;
                }
                // Whoever faced it has left. In This Is How It Ends both halves are about them, so
                // there's nothing left to choose.
                if r.left.is_empty() && r.faced.is_none() && or == W4cGroupOr::YouCopyThatCard {
                    let Some(back) = self.w4cg_another_chooses(r, you) else {
                        return;
                    };
                    r = back;
                }
                if let Some(&q) = r.left.first() {
                    return self.w4cg_ask(r, q, Decision::W4cGroupVillain { life, or });
                }
                match (r.faced, or) {
                    (None, _) => {} // they left
                    (Some((q, _)), _) if self.has_left(q) => {}
                    (Some((_, 0)), _) if r.instead => {} // "they" have left
                    (Some((q, 0)), _) => self.lose_life(q, life),
                    (Some(_), W4cGroupOr::YouCopyThatCard) if you_left => {} // no token (CR 800.4b)
                    (Some(_), W4cGroupOr::YouCopyThatCard) => {
                        let copy = crate::effect::W3cTokens::of(crate::effect::W3cObjs::Found).effect();
                        if let Some(s) = self.resolving.as_mut() {
                            s.remaining.push_front(copy);
                        }
                    }
                    (Some((q, _)), W4cGroupOr::TheyShuffleACreature) => {
                        self.w4cg_queue(vec![W4cGroupEffect::Pick(W4cGroupPick {
                            who: W4cGroupWho::Seats(1 << q),
                            from: W4cGroupFrom::TheyOwn,
                            may: false,
                            then: W4cGroupThen::ShuffleIn,
                        })]);
                    }
                }
            }
            W4cGroupEffect::EvenOut(what) => self.w4cg_even_out(r, what),
            W4cGroupEffect::WithAnOpponent(share) => {
                if !r.searching {
                    let Some(by) = self.w4cg_chooser_for(you) else {
                        return; // nobody was chosen
                    };
                    let from: Vec<PlayerId> = self.opponents(you).collect();
                    if from.len() > 1 {
                        let why = W4cGroupPlayerWhy::Shares(share);
                        return self.w4cg_ask(r, by, Decision::W4cGroupPlayer { from, why });
                    }
                    r.left = from;
                }
                if let Some(&q) = r.left.first() {
                    self.w4cg_share(you, q, share);
                }
            }
            W4cGroupEffect::MayNewHandByCommander => {
                if let Some(&q) = r.left.first() {
                    let why = W4cGroupMay::NewHand(self.w4cg_commander_value(q));
                    return self.w4cg_ask(r, q, Decision::W4cGroupMay { why });
                }
                for &q in &r.said {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
                let draws = r.said.iter().map(|&q| (q, self.w4cg_commander_value(q)));
                let draws: Vec<(PlayerId, u32)> = draws.filter(|e| e.1 > 0).collect();
                self.draws_with_dredge(draws, false); // last: it may ask about dredge
            }
            W4cGroupEffect::MayExileThenLands => {
                while let Some(&q) = r.left.first() {
                    let from: Vec<ObjId> = r
                        .targets
                        .iter()
                        .copied()
                        .filter(|&c| self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == q)
                        .filter(|&c| !r.picks.iter().any(|e| e.1 == c))
                        .collect();
                    if from.is_empty() {
                        r.left.remove(0);
                        continue;
                    }
                    let (may, why) = (true, W4cGroupWhy::Exile);
                    return self.w4cg_ask(r, q, Decision::W4cGroupPick { from, may, why });
                }
                for &(_, c, _) in &r.picks {
                    self.move_to(c, Zone::Exile);
                }
                let there = item.targets.iter().filter(|t| match **t {
                    Chosen::Object(c, zcc) => {
                        r.targets.contains(&c)
                            && self.obj(c).zone == Zone::Battlefield
                            && self.obj(c).zcc == zcc
                    }
                    Chosen::Player(_) => false,
                });
                let left = there.count() as u8;
                if left > 0 {
                    let (what, to) = (SearchFor::Land, SearchTo::Battlefield { tapped: true });
                    self.ask(you, Decision::Search { what, to, left }); // the last question
                }
            }
            _ => {}
        }
    }

    fn w4cg_options(&self, from: W4cGroupFrom, q: PlayerId) -> Vec<ObjId> {
        match from {
            W4cGroupFrom::TheirCreature => self.creatures(q).collect(),
            W4cGroupFrom::GreatestManaValue => {
                let most = self.creatures(q).map(|c| self.w4cg_mana_value(c)).max();
                self.creatures(q)
                    .filter(|&c| Some(self.w4cg_mana_value(c)) == most)
                    .collect()
            }
            W4cGroupFrom::AnyCreature => {
                let all = self.battlefield.iter().copied();
                all.filter(|&c| self.types_of(c).creature).collect()
            }
            W4cGroupFrom::TheirGraveyard => self.players[q].graveyard.clone(),
            W4cGroupFrom::PermanentCardOf(p) => {
                let all = self.players[p as usize].graveyard.iter().copied();
                all.filter(|&c| self.def_of(c).types.is_permanent()).collect()
            }
            W4cGroupFrom::TheyOwn => {
                let all = self.battlefield.iter().copied();
                all.filter(|&c| self.obj(c).owner == q && self.types_of(c).creature)
                    .collect()
            }
        }
    }

    /// The mana value of permanent `x`: X is 0, and a permanent with its back face up has its front
    /// face's (CR 202.3b, 202.3d) unless it's a modal double-faced card.
    fn w4cg_mana_value(&self, x: ObjId) -> u32 {
        let o = self.obj(x);
        let front = &self.defs[o.def];
        let d = if o.transformed && !front.modal_back {
            front
        } else {
            self.def_of(x)
        };
        d.cost.mana_value()
    }

    /// Permanents leave the battlefield together, the ones with triggered abilities last.
    fn w4cg_leave(&mut self, all: Vec<ObjId>, how: W4cGroupThen) {
        let mut set: Vec<ObjId> = Vec::new();
        for c in all {
            if self.obj(c).zone == Zone::Battlefield && !set.contains(&c) {
                set.push(c);
            }
        }
        if how == W4cGroupThen::Destroy {
            // As they all are now: what makes another one indestructible may be among them.
            set.retain(|&c| !self.keywords(c).has(Keywords::INDESTRUCTIBLE));
        }
        set.sort_by_key(|&c| !self.def_of(c).triggers.is_empty());
        for c in set {
            if self.obj(c).zone != Zone::Battlefield {
                continue;
            }
            match how {
                W4cGroupThen::Destroy => self.destroy(c),
                W4cGroupThen::Sacrifice => {
                    if !self.cant_be_sacrificed(c) {
                        let p = self.obj(c).controller;
                        self.move_to(c, Zone::Graveyard);
                        self.sacrificed(c, p);
                    }
                }
                _ => self.move_to(c, Zone::Hand),
            }
        }
    }

    /// What `q` has of `what`.
    fn w4cg_even(&self, what: W4cGroupEven, q: PlayerId) -> Vec<ObjId> {
        match what {
            W4cGroupEven::Lands => self.permanents(q).filter(|&c| self.types_of(c).land).collect(),
            W4cGroupEven::Hand => self.players[q].hand.clone(),
            W4cGroupEven::Creatures => self.creatures(q).collect(),
        }
    }

    /// Magus of the Balance, one part: which permanents each player keeps, or which cards they discard
    /// (the same choice, and the question the hidden discards already have), then all of it together.
    fn w4cg_even_out(&mut self, mut r: Box<Run>, what: W4cGroupEven) {
        let hand = what == W4cGroupEven::Hand;
        while let Some(&q) = r.left.first() {
            let all = self.w4cg_even(what, q);
            let wanted = if hand {
                all.len().saturating_sub(r.keep)
            } else {
                r.keep
            };
            let chosen = r.picks.iter().filter(|e| e.0 == q).count();
            let rest = all.iter().copied();
            let rest: Vec<ObjId> = rest.filter(|c| !r.picks.iter().any(|e| e.1 == *c)).collect();
            let more = wanted.saturating_sub(chosen);
            if more == 0 || more >= rest.len() {
                if more > 0 {
                    let forced = rest.into_iter().map(|c| (q, c, self.obj(c).zcc));
                    r.picks.extend(forced);
                }
                r.left.remove(0);
                continue;
            }
            let d = if hand {
                Decision::W4cGroupDiscard { may: false }
            } else {
                let (from, may, why) = (rest, false, W4cGroupWhy::Keep);
                Decision::W4cGroupPick { from, may, why }
            };
            return self.w4cg_ask(r, q, d);
        }
        if hand {
            for &(_, c, _) in &r.picks {
                self.move_to(c, Zone::Graveyard);
            }
            return;
        }
        let all = r.seats.iter().flat_map(|&q| self.w4cg_even(what, q));
        let all: Vec<ObjId> = all.filter(|c| !r.picks.iter().any(|e| e.1 == *c)).collect();
        self.w4cg_leave(all, W4cGroupThen::Sacrifice);
    }

    /// The greatest mana value of a commander `q` owns on the battlefield or in the command zone.
    fn w4cg_commander_value(&self, q: PlayerId) -> u32 {
        let all = [self.commanders[q], self.partners[q]].into_iter().flatten();
        all.filter(|&c| matches!(self.obj(c).zone, Zone::Battlefield | Zone::Command))
            .map(|c| self.w4cg_mana_value(c))
            .max()
            .unwrap_or(0)
    }

    /// Benevolent Offering: `you` and the chosen opponent `q` each get `share`.
    fn w4cg_share(&mut self, you: PlayerId, q: PlayerId, share: W4cGroupShare) {
        let mut seats = vec![you, q];
        seats.retain(|&p| !self.has_left(p)); // one who has left gets nothing
        match share {
            W4cGroupShare::Tokens { def, n } => {
                if let Some(s) = self.resolving.as_mut() {
                    for p in seats.into_iter().rev() {
                        let who = Who::Seat(p as u8);
                        s.remaining.push_front(Effect::CreateToken { who, def, n });
                    }
                }
            }
            W4cGroupShare::LifePerCreature(n) => {
                for p in seats {
                    let life = n * self.creatures(p).count() as i32;
                    self.gain_life(p, life);
                }
            }
        }
    }

    /// Each of these permanents' owners shuffles them into their library.
    fn w4cg_shuffle_in(&mut self, all: Vec<ObjId>) {
        let mut owners: Vec<PlayerId> = Vec::new();
        for c in all {
            if self.obj(c).zone == Zone::Battlefield {
                let owner = self.obj(c).owner;
                self.move_to(c, Zone::Library);
                if !owners.contains(&owner) {
                    owners.push(owner);
                }
            }
        }
        for q in owners {
            self.shuffle_library(q);
        }
    }

    /// The creature cards of type `kind` in `p`'s hand.
    fn w4cg_from_hand(&self, p: PlayerId, kind: &str) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.def_of(c).types.creature && self.has_subtype(c, kind))
            .collect()
    }

    /// Day of the Moon: the name just chosen is added to those chosen for the source before.
    fn w4cg_goad_named(&mut self, item: &StackItem, r: &Run) {
        let you = item.controller;
        let key = (item.source, item.source_zcc.unwrap_or(self.obj(item.source).zcc));
        for name in r.names.iter().filter_map(|e| e.1.clone()) {
            self.w4cgroup.named.push((key.0, key.1, name));
        }
        let names = &self.w4cgroup.named;
        let all: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&c| self.types_of(c).creature && !self.obj(c).face_down)
            .filter(|&c| names.iter().any(|e| (e.0, e.1) == key && e.2 == self.name_of(c)))
            .collect();
        let until = self.next_turn_of(you);
        for c in all {
            let zcc = self.obj(c).zcc;
            self.goaded.push((c, zcc, until, you));
        }
    }

    /// Everyone has picked: the results, together.
    fn w4cg_picked(&mut self, item: &StackItem, r: &Run, then: W4cGroupThen) {
        let cards: Vec<ObjId> = r.picks.iter().map(|e| e.1).collect();
        match then {
            W4cGroupThen::ToHand | W4cGroupThen::Destroy | W4cGroupThen::Sacrifice => {
                self.w4cg_leave(cards, then)
            }
            W4cGroupThen::YouPutOntoBattlefield => {
                // An Aura first gets what it will enchant, your choice (CR 303.4f), or stays in the
                // graveyard if there's nothing (CR 303.4g). They're your cards: owner and controller
                // are both you.
                let aura = |c: &ObjId| self.def_of(*c).aura || self.def_of(*c).reanimating_aura;
                let (auras, others): (Vec<ObjId>, Vec<ObjId>) = cards.into_iter().partition(aura);
                for c in others {
                    self.move_to_under(c, item.controller);
                }
                if !auras.is_empty() {
                    self.lpt_graveyard_permanents_enter(auras, Vec::new(), Vec::new(), false);
                }
            }
            W4cGroupThen::ShuffleIn => self.w4cg_shuffle_in(cards),
            W4cGroupThen::CopyToken => {
                let mut made = Vec::new();
                for &(q, c, _) in &r.picks {
                    self.token_copy_of_slot(q, c, None, false);
                    made.extend(self.last_created.iter().copied());
                }
                self.last_created.clone_from(&made);
                self.entered_together(&made);
            }
            W4cGroupThen::ExileWithSource => {
                let szcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                for c in cards {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let zcc = self.obj(c).zcc;
                        self.exiled_with.push((item.source, szcc, c, zcc));
                    }
                }
            }
        }
    }

    /// Grave Sifter: the type, then the cards, one seat after the other.
    fn w4cg_types(&mut self, mut r: Box<Run>) {
        while let Some(&q) = r.left.first() {
            let graveyard = &self.players[q].graveyard;
            let kind = r.kind.clone().filter(|e| e.0 == q);
            let Some((_, kind)) = kind else {
                // Every creature type a card there has; another one would return nothing. Only
                // creatures and kindreds have creature types (CR 205.3m).
                let mut options: Vec<String> = graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.creature || self.def_of(c).lp_pa.kindred)
                    .flat_map(|&c| self.def_of(c).subtypes.iter().cloned())
                    .filter(|s| !NONCREATURE_SUBTYPES.contains(&s.as_str()))
                    .collect();
                options.sort();
                options.dedup();
                options.truncate(255); // `Action::Mode` numbers
                if options.is_empty() {
                    r.left.remove(0);
                    continue;
                }
                return self.w4cg_ask(r, q, Decision::W4cGroupType { options });
            };
            let from: Vec<ObjId> = graveyard
                .iter()
                .copied()
                .filter(|&c| self.has_subtype(c, &kind) && !r.picks.iter().any(|e| e.1 == c))
                .collect();
            if from.is_empty() {
                r.kind = None;
                r.left.remove(0);
                continue;
            }
            let why = W4cGroupWhy::ToHand;
            return self.w4cg_ask(r, q, Decision::W4cGroupPick { from, may: true, why });
        }
        for &(_, c, _) in &r.picks {
            self.move_to(c, Zone::Hand);
        }
    }

    /// Borderland Explorer, Noble Benefactor: the discards, then the searches. A found card stays in
    /// its library (`SearchTo::LpPdHold`) until everyone has searched.
    fn w4cg_searches(&mut self, mut r: Box<Run>, what: SearchFor) {
        if !r.searching {
            while let Some(&q) = r.left.first() {
                if self.players[q].hand.is_empty() {
                    r.left.remove(0);
                    continue;
                }
                return self.w4cg_ask(r, q, Decision::W4cGroupDiscard { may: true });
            }
            for (_, c, _) in std::mem::take(&mut r.picks) {
                self.move_to(c, Zone::Graveyard);
            }
            r.searching = true;
            r.left = self.apnap().filter(|q| r.said.contains(q)).collect();
        }
        if let Some(q) = r.searcher.take().filter(|&q| !self.has_left(q)) {
            let to = SearchTo::LpPdHold;
            return self.w4cg_ask(r, q, Decision::Search { what, to, left: 1 });
        }
        if let Some(&q) = r.left.first() {
            let why = W4cGroupMay::Search;
            return self.w4cg_ask(r, q, Decision::W4cGroupMay { why });
        }
        for c in std::mem::take(&mut self.lppd.held) {
            if self.obj(c).zone == Zone::Library {
                self.move_to(c, Zone::Hand);
            }
        }
    }

    /// The cards `p` could sensibly name: one for each name among the cards they own, wherever those
    /// are, in alphabetical order. (Not the names left in the library, nor its order: that would tell
    /// them what's there.) With `creature`, creature cards' names only, and those of everyone's cards
    /// that `p` can see: what the name is for may be anyone's.
    fn w4cg_nameable(&self, p: PlayerId, creature: bool) -> Vec<(ObjId, String)> {
        let mut v: std::collections::BTreeMap<&str, ObjId> = std::collections::BTreeMap::new();
        for (i, o) in self.objects.iter().enumerate() {
            let id = ObjId(i as u32);
            let card = !self.is_token(id) || creature && o.copy_token && o.zone == Zone::Battlefield;
            if !card || matches!(o.zone, Zone::Gone | Zone::Left) {
                continue;
            }
            let seen = !matches!(o.zone, Zone::Library | Zone::Hand)
                && !o.face_down
                && !self.face_down_exiled.contains(&(id, o.zcc));
            let up = o.zone == Zone::Battlefield && !o.face_down;
            let is_creature = if up {
                self.def_of(id).types.creature
            } else {
                self.defs[o.def].types.creature
            };
            if o.owner == p && !creature || creature && is_creature && (o.owner == p || seen) {
                v.entry(self.w4cg_name(id)).or_insert(id);
            }
        }
        v.into_iter().map(|(name, id)| (id, name.to_string())).collect()
    }

    /// The name `Decision::W4cGroupName` offers for `id`: its card's, or what it's called now if it's a
    /// face-up permanent.
    fn w4cg_name(&self, id: ObjId) -> &str {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield && !o.face_down {
            self.name_of(id)
        } else {
            self.defs[o.def].name.as_str()
        }
    }

    fn w4cg_reveal_tops(&mut self, r: &Run) {
        let tops: Vec<(PlayerId, ObjId)> = self
            .apnap()
            .filter_map(|q| self.players[q].library.last().map(|&c| (q, c)))
            .collect();
        for (q, c) in tops {
            let named = r.names.iter().find(|e| e.0 == q).and_then(|e| e.1.as_ref());
            if named.is_some_and(|n| *n == self.def_of(c).name) {
                self.move_to(c, Zone::Hand);
            } else {
                self.put_on_bottom(c);
            }
        }
    }

    fn w4cg_reveal_until_creature(&mut self, q: PlayerId) {
        let mut others: Vec<ObjId> = Vec::new();
        let mut found = None;
        for &c in self.players[q].library.iter().rev() {
            if self.def_of(c).types.creature {
                found = Some(c);
                break;
            }
            others.push(c);
        }
        if let Some(c) = found {
            self.move_to(c, Zone::Battlefield);
        }
        for c in others {
            self.move_to(c, Zone::Graveyard);
        }
    }

    /// Nihiloor: the chosen creatures are tapped together, then one trigger for each.
    fn w4cg_tapped(&mut self, item: &StackItem, r: &Run, trigger: usize) {
        let mut done = Vec::new();
        for &(q, c, zcc) in &r.picks {
            if self.obj(c).zone == Zone::Battlefield && !self.obj(c).tapped {
                self.become_tapped(c);
                done.push((q, c, zcc));
            }
        }
        for (q, c, zcc) in done {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(trigger),
                extra: Some(c),
                amount: zcc as i32, // which object it was (`W4cGroupSlot::PowerAtMostTapped`)
                about: Some(q),
                source_zcc: item.source_zcc,
                ..Game::casting(item.source, item.controller)
            });
        }
    }

    /// You gain control of the target in slot `n`: it, and who controlled it before.
    fn w4cg_take(&mut self, item: &StackItem, legal: &[bool], n: u8) -> Option<(ObjId, PlayerId)> {
        let c = Game::slot_object(item, legal, n)?;
        let before = self.obj(c).controller;
        if self.obj(c).zone != Zone::Battlefield || before == item.controller {
            return None;
        }
        let turn = self.turn;
        let o = self.obj_mut(c);
        o.controller = item.controller;
        o.since_turn = turn; // CR 302.6
        Some((c, before))
    }

    fn w4cg_give_goaded(&mut self, item: &StackItem, legal: &[bool], player: u8, card: u8) {
        let them = self.players_for(item, legal, Who::TargetPlayer(player));
        let (Some(&q), Some(c)) = (them.first(), Game::slot_object(item, legal, card)) else {
            return;
        };
        if self.has_left(q) || self.obj(c).zone != Zone::Graveyard {
            return;
        }
        self.move_to_under(c, q);
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        let until = self.next_turn_of(item.controller);
        let o = self.obj_mut(c);
        o.granted = o.granted.with(Keywords::HASTE);
        o.exile_at_end = true;
        let zcc = o.zcc;
        self.goaded.push((c, zcc, until, item.controller));
    }

    fn w4cg_return_exiled(&mut self, item: &StackItem) {
        let you = item.controller;
        let szcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        let cards: Vec<ObjId> = self
            .exiled_with
            .iter()
            .filter(|&&(s, sz, c, z)| {
                let o = self.obj(c);
                (s, sz) == (item.source, szcc)
                    && (o.zone, o.zcc, o.owner) == (Zone::Exile, z, you)
                    && self.def_of(c).types.creature
            })
            .map(|e| e.2)
            .collect();
        for &c in &cards {
            self.move_to_under(c, you);
        }
        self.entered_together(&cards);
    }

    // ---- decisions ----

    /// The answers to this lane's decisions.
    pub(super) fn w4cg_legal(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W4cGroupPick { from, may, .. } => {
                let v = from.iter().copied().map(Action::Pick);
                v.chain(may.then_some(Action::No)).collect()
            }
            Decision::W4cGroupType { options } => {
                let v = (0..options.len() as u8).map(Action::Mode);
                v.chain([Action::No]).collect()
            }
            Decision::W4cGroupDiscard { may } => {
                let run = self.w4cgroup.run.as_ref();
                let taken = |c: &ObjId| run.is_some_and(|r| r.picks.iter().any(|e| e.1 == *c));
                let hand = self.players[p].hand.iter().copied();
                let v = hand.filter(|c| !taken(c)).map(Action::Discard);
                v.chain(may.then_some(Action::No)).collect()
            }
            Decision::W4cGroupName { names, .. } => {
                let v = names.iter().map(|e| Action::Pick(e.0));
                v.chain([Action::No]).collect()
            }
            Decision::W4cGroupFromHand { kind } => {
                let v = self.w4cg_from_hand(p, kind).into_iter().map(Action::Pick);
                v.chain([Action::No]).collect()
            }
            Decision::W4cGroupPlayer { from, .. } => from.iter().copied().map(Action::ChoosePlayer).collect(),
            Decision::W4cGroupVillain { .. } => vec![Action::Mode(0), Action::Mode(1)],
            Decision::W4cGroupFriendOrFoe { .. } => vec![Action::Mode(0), Action::Mode(1)],
            Decision::W4cGroupMay { .. } => vec![Action::Yes, Action::No],
            Decision::W4cGroupOpponent => self.opponents(p).map(Action::ChoosePlayer).collect(),
            _ => Vec::new(),
        }
    }

    /// An answer during a resolution; the queued `Continue` goes on.
    pub(super) fn w4cg_decide(&mut self, d: Decision, a: Action) {
        let picked = match a {
            Action::Pick(c) | Action::Discard(c) => Some((c, self.obj(c).zcc)),
            _ => None,
        };
        let name = match (&d, a) {
            (Decision::W4cGroupName { names, .. }, Action::Pick(c)) => {
                names.iter().find(|e| e.0 == c).map(|e| e.1.clone())
            }
            _ => None,
        };
        let Some(r) = self.w4cgroup.run.as_mut() else {
            return;
        };
        if let (Decision::W4cGroupPlayer { .. }, Action::ChoosePlayer(q)) = (&d, a) {
            (r.left, r.searching) = (vec![q], true);
            return;
        }
        let Some(&q) = r.left.first() else { return };
        match (d, a) {
            (Decision::W4cGroupType { options }, Action::Mode(i)) => {
                r.kind = options.get(i as usize).map(|t| (q, t.clone()));
                return; // the same seat's cards are next
            }
            (Decision::W4cGroupPick { .. }, Action::Pick(_))
                if matches!(
                    r.task,
                    W4cGroupEffect::TypeToHand
                        | W4cGroupEffect::MayExileThenLands
                        | W4cGroupEffect::EvenOut(_)
                ) =>
            {
                r.picks.extend(picked.map(|(c, zcc)| (q, c, zcc)));
                return; // any number: again
            }
            (Decision::W4cGroupFromHand { .. }, _) => r.picks.extend(picked.map(|(c, zcc)| (q, c, zcc))),
            (Decision::W4cGroupVillain { .. }, Action::Mode(m)) => r.faced = Some((q, m)),
            (Decision::W4cGroupPick { .. }, _) => {
                r.kind = None;
                r.picks.extend(picked.map(|(c, zcc)| (q, c, zcc)));
            }
            (Decision::W4cGroupDiscard { .. }, _) => {
                if let Some((c, zcc)) = picked {
                    r.picks.push((q, c, zcc));
                    if !r.said.contains(&q) {
                        r.said.push(q);
                    }
                }
                if matches!(
                    r.task,
                    W4cGroupEffect::DiscardTwoUnlessLand(_) | W4cGroupEffect::EvenOut(_)
                ) {
                    return; // the same player's next card, if there is one
                }
            }
            (Decision::W4cGroupName { .. }, _) => r.names.push((q, name)),
            (Decision::W4cGroupFriendOrFoe { .. }, Action::Mode(0)) => r.said.push(q),
            (Decision::W4cGroupMay { why }, Action::Yes) => match why {
                W4cGroupMay::Search => r.searcher = Some(q),
                W4cGroupMay::RevealUntilCreature | W4cGroupMay::NewHand(_) => r.said.push(q),
            },
            _ => {}
        }
        r.left.remove(0);
    }

    /// `d` is the controller naming who chooses the next target; false if it's another question.
    pub(super) fn w4cg_opponent_named(&mut self, d: &Decision, a: Action) -> bool {
        let (Decision::W4cGroupOpponent, Action::ChoosePlayer(q)) = (d, a) else {
            return false;
        };
        self.pending = Pending::ChooseTarget(q);
        true
    }

    // ---- players who leave (CR 800.4a) ----

    /// A player conceded while this lane's targets were being chosen or its question was open. True
    /// if that was dealt with here.
    pub(super) fn w4cg_after_concede(&mut self) -> bool {
        if self.is_over() {
            return false;
        }
        if let Some(c) = self.choosing.as_ref() {
            let active_chooses = self.w4cg_active_chooses(&c.item);
            if active_chooses || self.w4cg_opponent_chooses(&c.item) {
                self.w4cg_left_while_choosing(active_chooses);
                return true;
            }
        }
        let asked = self.pending.player().filter(|&q| !self.has_left(q));
        if matches!(
            self.decision,
            Some(Decision::GraveyardAuraEntersAttachedTo { .. })
        ) && asked.is_some()
            && self.at_dead_end()
        {
            // Everything the Aura could enchant went with the player who left: it stays where it is.
            if let Some(Decision::GraveyardAuraEntersAttachedTo {
                auras,
                others,
                chosen,
                creatures_only,
                ..
            }) = self.decision.take()
            {
                self.lpt_graveyard_permanents_enter(auras, others, chosen, creatures_only);
                self.continue_resolving(); // nothing, if there's another Aura to ask about
                if self.pending.player().is_some_and(|q| self.has_left(q)) {
                    self.give_priority(self.active);
                }
            }
            return true;
        }
        let open = self.w4cgroup.run.is_some() && self.resolving.is_some();
        if !open || !matches!(self.pending, Pending::Decide(_)) {
            return false;
        }
        // A question of this lane's that waits for another one (game/t9.rs, game/lp_jn.rs) may offer
        // what just left: `Continue` asks it anew.
        if self
            .t9
            .stashed
            .as_ref()
            .is_some_and(|e| Game::w4cg_is_question(&e.1))
        {
            self.t9.stashed = None;
        }
        self.lpjn.stashed.retain(|e| !Game::w4cg_is_question(&e.1));
        let asked_left = self.pending.player().is_some_and(|q| self.has_left(q));
        if !asked_left && !self.decision.as_ref().is_some_and(Game::w4cg_is_question) {
            return false; // a search goes on
        }
        self.w4cg_question_gone(); // `Continue` is next: it asks again, without what left
        true
    }

    /// The open question isn't asked any more; the resolution goes on.
    fn w4cg_question_gone(&mut self) {
        self.decision = None;
        self.continue_resolving();
        if self.pending.player().is_some_and(|q| self.has_left(q)) {
            self.give_priority(self.active);
        }
    }

    /// Whether `d` is one of this lane's, asked as something resolves.
    fn w4cg_is_question(d: &Decision) -> bool {
        matches!(
            d,
            Decision::W4cGroupPick { .. }
                | Decision::W4cGroupType { .. }
                | Decision::W4cGroupDiscard { .. }
                | Decision::W4cGroupName { .. }
                | Decision::W4cGroupFromHand { .. }
                | Decision::W4cGroupPlayer { .. }
                | Decision::W4cGroupVillain { .. }
                | Decision::W4cGroupFriendOrFoe { .. }
                | Decision::W4cGroupMay { .. }
        )
    }

    fn w4cg_left_while_choosing(&mut self, active_chooses: bool) {
        let Some((you, then, card)) = self
            .choosing
            .as_ref()
            .map(|c| (c.item.controller, c.then, c.cast.then_some(c.item.source)))
        else {
            return;
        };
        if self.has_left(you) || active_chooses && self.has_left(self.active) {
            // The spell or ability left with its controller, or nobody is left to choose for it.
            if let Some(c) = card.filter(|&c| self.obj(c).zone == Zone::Stack) {
                self.move_to(c, Zone::Exile); // somebody else's card
            }
            self.choosing = None;
            self.decision = None;
            self.cast_snapshot = None;
            return self.w4cg_next_copy(then);
        }
        if self.pending.player().is_some_and(|q| self.has_left(q)) {
            self.w4cg_next_chooser(); // another opponent chooses
        }
        if !self.at_dead_end() {
            return;
        }
        // What was left to choose went with the player who left. A spell can't be cast after all
        // (CR 601.2c, 727.1); a trigger is removed from the stack (CR 603.3d).
        let gone: Vec<PlayerId> = (0..self.n_players()).filter(|&q| self.has_left(q)).collect();
        if let (Some(_), Some((before, _))) = (card, self.cast_snapshot.take()) {
            *self = *before;
            self.cast_snapshot = None;
            for q in gone {
                self.concede(q); // nothing for those who had left by then
            }
            return;
        }
        self.choosing = None;
        self.decision = None;
        if let Some(c) = card.filter(|&c| self.obj(c).zone == Zone::Stack) {
            self.move_to(c, Zone::Hand);
        }
        self.w4cg_next_copy(then);
    }

    /// Priority to `then`, after the copies still waiting to be put onto the stack.
    fn w4cg_next_copy(&mut self, then: PlayerId) {
        let gone: Vec<PlayerId> = (0..self.n_players()).filter(|&q| self.has_left(q)).collect();
        self.pending_copies.retain(|i| !gone.contains(&i.controller));
        if self.pending_copies.is_empty() {
            self.give_priority(then);
        } else {
            self.put_pending_copies(then);
        }
    }
}
