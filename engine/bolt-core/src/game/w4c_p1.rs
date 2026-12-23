//! Push 4 core, lane p1: triggers on a permanent dying or leaving the battlefield that remember it
//! as it last existed there (CR 603.6c, 603.10a, 608.2h), and "put into a graveyard this way".
//!
//! - [`When::LaneW4cP1`] with a [`W4cP1When`]: what happens ([`W4cP1Event`]), to which permanent
//!   ([`W4cP1Who`], [`W4cP1Whose`]), what it was ([`W4cP1Was`], all of them), and what the trigger's
//!   amount is ([`W4cP1Amount`]). "[A] if it was attacking. Otherwise, [B]." is two triggers, one
//!   with `Attacking` and one with `NotAttacking`: exactly one of them triggers.
//!   The trigger's `extra` is that permanent, and so is a `triggering` first target slot.
//! - [`Effect::LaneW4cP1`] with a [`W4cP1Effect`]: destroying a group and then using the cards put
//!   into graveyards, or the permanents destroyed, this way; returning the card that died; and
//!   giving a creature one of these triggers until end of turn.
//!
//! Permanents leave one at a time in this engine, so the whole battlefield is remembered as an event
//! begins ([`W4cP1Seen`]). An event is one instruction of a resolving spell or ability, one check of
//! state-based actions, or what a player does with priority. So a source that leaves in the same
//! event as the others sees them all, and each is as it was before any of them left (CR 603.10a).
//! A commander put into the command zone in place of its graveyard still died (CR 903.9a).
//!
//! Everything is behind [`W4cP1State::on`], set only by a card that uses this lane.

use super::*;

/// Trigger numbers for triggers whose source's card doesn't have them (any more): over any card's own
/// count, and apart from those of lp_p.rs (1 << 24) and w3c_f.rs (1 << 25). `Game::trigger_snapshots` has the ability.
const KEPT_TRIGGERS: usize = 1 << 26;
/// The next number that is not this lane's: other lanes keep theirs from here up.
const KEPT_TRIGGERS_END: usize = 1 << 27;

/// What happens to the permanent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Event {
    /// It dies: it's put into a graveyard from the battlefield (CR 700.4).
    Dies,
    /// It leaves the battlefield.
    Leaves,
    /// Its controller sacrifices it (CR 701.21). Only with [`W4cP1Who::This`].
    Sacrificed,
    /// "Dies or is put into exile" (from the battlefield).
    DiesOrExiled,
    /// It's put into exile (lane leaves2).
    Exiled,
}

/// Which permanent it is, from the trigger's source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Who {
    /// The source, if it is what the trigger says.
    This,
    Another,
    /// "This or another [...]": the source whatever it is, or another that is what the trigger says.
    ThisOrAnother,
    /// Any permanent, the source too.
    Any,
    /// The permanent the source is attached to.
    Attached,
    /// Another than the permanent the source is attached to.
    NotAttached,
}

/// Whose permanent it is, from the trigger's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Whose {
    /// One you control.
    You,
    /// One an opponent controls.
    Opponent,
    Anyone,
    /// "Put into your graveyard": one you own.
    YourGraveyard,
    /// One the player the source enchants controls.
    EnchantedPlayer,
}

/// What the permanent was as it last existed on the battlefield (CR 603.10a).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Was {
    Creature,
    Artifact,
    Enchantment,
    Token,
    Nontoken,
    Subtype(&'static str),
    NotSubtype(&'static str),
    /// It had a counter of these kinds on it.
    HadCounters(crate::effect::W3cHKinds),
    /// It had these keywords ("a creature with defender").
    HadKeywords(Keywords),
    /// An artifact, a legendary permanent or a Saga (CR 700.6).
    Historic,
    Attacking,
    NotAttacking,
    NotDecayed,
    /// At least one Aura was attached to it.
    Enchanted,
    /// It had a counter on it, an Equipment attached to it or an Aura its controller controls
    /// attached to it (CR 700.9).
    Modified,
    PowerOrToughnessAtMost(i32),
    /// No creature its controller controlled had greater power.
    GreatestPowerOfItsControllers,
}

/// The trigger's amount ([`StackItem::amount`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Amount {
    None,
    /// The permanent's power, 0 if it was less (CR 107.1b) or it wasn't a creature.
    Power,
    /// The Auras you controlled that were attached to it.
    YourAurasOnIt,
    /// Not an amount: the trigger's X is 1 less than the permanent's mana value, for a
    /// `mana_value_at_most_x` target ("with lesser mana value"). With mana value 0 nothing could be
    /// a target, so it doesn't go on the stack (CR 603.3d).
    XBelowManaValue,
    /// How many counters it had, of every kind.
    CountersOnIt,
    /// Not an amount: which object the permanent became as it left (its zone-change count then), for
    /// "that card" and "those counters" (game/w4c_dietrig.rs).
    ItsZoneChange,
    /// Not an amount: the player who controlled it.
    ItsController,
}

/// "Whenever [a permanent] [dies or leaves] ..." (see the module's text).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP1When {
    pub event: W4cP1Event,
    pub who: W4cP1Who,
    pub whose: W4cP1Whose,
    pub was: &'static [W4cP1Was],
    pub amount: W4cP1Amount,
    /// "... during your turn".
    pub your_turn: bool,
    /// "This ability triggers only once each turn."
    pub once_each_turn: bool,
}

impl W4cP1When {
    pub const fn new(
        event: W4cP1Event,
        who: W4cP1Who,
        whose: W4cP1Whose,
        was: &'static [W4cP1Was],
    ) -> W4cP1When {
        W4cP1When {
            event,
            who,
            whose,
            was,
            amount: W4cP1Amount::None,
            your_turn: false,
            once_each_turn: false,
        }
    }

    pub const fn amount(self, amount: W4cP1Amount) -> W4cP1When {
        W4cP1When { amount, ..self }
    }

    pub const fn your_turn(self) -> W4cP1When {
        W4cP1When {
            your_turn: true,
            ..self
        }
    }

    pub const fn once_each_turn(self) -> W4cP1When {
        W4cP1When {
            once_each_turn: true,
            ..self
        }
    }
}

/// A group [`W4cP1Effect::DestroyEach`] destroys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Group {
    Creatures,
    /// Creatures with toughness X or less.
    CreaturesToughnessAtMostX,
}

/// How a card returns to the battlefield. The changes last as long as it stays there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP1Return {
    /// Under your control; else its owner's.
    pub yours: bool,
    pub tapped: bool,
    /// With a finality counter on it.
    pub finality: bool,
    /// These creature types in addition to its other types.
    pub subtypes: &'static [&'static str],
    /// Black in addition to its other colors.
    pub black: bool,
    /// It's an artifact, and no longer a creature.
    pub only_artifact: bool,
}

impl W4cP1Return {
    pub const YOURS: W4cP1Return = W4cP1Return {
        yours: true,
        tapped: false,
        finality: false,
        subtypes: &[],
        black: false,
        only_artifact: false,
    };
    pub const OWNERS: W4cP1Return = W4cP1Return {
        yours: false,
        ..W4cP1Return::YOURS
    };
}

/// Lane p1's effects ([`Effect::LaneW4cP1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Effect {
    /// "Destroy all [group]", all at once. Starts a new "this way".
    DestroyEach(W4cP1Group),
    /// Destroy every legal target, all at once. Starts a new "this way".
    DestroyTargets,
    /// "Return a creature card put into a graveyard this way to the battlefield": you choose it.
    /// `your_graveyard`: put into your graveyard.
    ReturnOneThisWay { your_graveyard: bool, how: W4cP1Return },
    /// "If a creature you controlled was destroyed this way, [effects]."
    IfYourCreatureDestroyedThisWay(&'static [Effect]),
    /// "If X is N or more, [effects]."
    IfXAtLeast(u8, &'static [Effect]),
    /// "Return it to the battlefield": the card in the first target slot (a `triggering` one), or
    /// with no slot the source, if it's still in the graveyard the event put it into (CR 400.7).
    ReturnIt(W4cP1Return),
    /// "Put it on the bottom of its owner's library": the source, still in that graveyard.
    SourceToLibraryBottom,
    /// "Put N +1/+1 counters on it", the enchanted creature that attacked (`When::EnchantedAttacks`), also
    /// if the Aura has left or moved since (CR 608.2k).
    CountersOnAttacker(i32),
    /// "Then if it has N or more +1/+1 counters on it, sacrifice this": that creature.
    SacrificeSourceIfAttackerHasPlus(i32),
    /// "You may sacrifice a [subtype]. If you do, [effects]."
    MaySacrificeSubtype(&'static str, &'static [Effect]),
    /// "Search your library for up to X [what]", X the trigger's amount.
    SearchUpToAmount { what: SearchFor, to: SearchTo },
    /// Put +1/+1 counters on the object in this slot equal to the source's power, its last known
    /// power if it left the battlefield (CR 608.2h).
    CountersFromSourcePower(u8),
    /// "Until end of turn, [slot] gains '[this card's trigger number `trigger`]'", a
    /// [`When::LaneW4cP1`] trigger, controlled by that creature's controller. Only with an
    /// "until end of turn" change to its power or toughness before it (they end together).
    GrantTrigger { slot: u8, trigger: usize },
    /// Move a +1/+1 counter from the source onto the object in this slot (CR 122.5).
    MoveCounterFromSource(u8),
    /// You lose X life.
    YouLoseXLife,
    /// "At the beginning of the next end step, ...": this card's trigger number `n` (written with
    /// `When::Never`), about the source as it is now (CR 603.7).
    AtNextEndStep(usize),
    /// Return the source, an Aura card in the graveyard, to the battlefield attached to an object it
    /// can enchant, your choice (CR 303.4f); with none it stays (CR 303.4g).
    ReturnSourceAura,
    /// "Then if you control N or more [subtype]s, transform this."
    TransformSourceIfYouControl(&'static str, u8),
}

/// What `LpPbWhy::W4cP1Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP1Ask {
    /// `Pick` the card put into a graveyard this way that returns to the battlefield.
    ReturnThisWay,
    /// `Pick` the permanent to sacrifice; `No`: don't.
    MaySacrifice,
    /// `Pick` what the returning Aura enters attached to.
    AuraHost,
}

/// The choice in progress ([`W4cP1Ask`]).
#[derive(Clone, Debug)]
pub struct W4cP1Pick {
    pub ask: W4cP1Ask,
    pub options: Vec<ObjId>,
    pub how: W4cP1Return,
    pub then: &'static [Effect],
}

/// A permanent as it was on the battlefield as the event began.
#[derive(Clone, Debug)]
pub struct W4cP1Seen {
    pub id: ObjId,
    /// Its zone-change count on the battlefield.
    pub zcc: u32,
    pub controller: PlayerId,
    pub owner: PlayerId,
    pub types: Types,
    pub token: bool,
    /// It had no abilities (its keywords don't matter here).
    lost: bool,
    aura: bool,
    saga: bool,
    decayed: bool,
    attacking: bool,
    modified: bool,
    power: i32,
    toughness: i32,
    mana_value: u32,
    attached_to: Option<(ObjId, u32)>,
    enchanted_player: Option<PlayerId>,
    /// Its counters (kind, how many), if some card in the game asks (game/w4c_dietrig.rs).
    pub counters: Vec<(u8, i32)>,
    /// Its keywords, if some card in the game asks.
    keywords: Keywords,
    /// The subtypes some trigger on the battlefield asks about that it had.
    subtypes: Vec<&'static str>,
    /// Its own lane triggers, then the ones it gained (numbered `usize::MAX`).
    triggers: Vec<(usize, W4cP1When, Ability)>,
}

/// A card this resolution put into a graveyard ("this way").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP1Gone {
    pub id: ObjId,
    /// Its zone-change count in the graveyard.
    pub zcc: u32,
    pub creature: bool,
}

/// Lane p1's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cP1State {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// An event is under way and `seen` is the battlefield as it began.
    open: bool,
    seen: Vec<W4cP1Seen>,
    /// The instruction the event is, for "destroy two target creatures" (two effects, one event).
    effect: Option<Effect>,
    /// Permanents on their way out: (permanent, zcc on the battlefield, whether it dies,
    /// whether it's put into exile).
    leaving: Vec<(ObjId, u32, bool, bool)>,
    /// Waiting triggers of a permanent that stopped being a copy, or its back face, as it left.
    held: Vec<StackItem>,
    /// Triggers gained until end of turn: (creature, its zcc, turn, the trigger).
    granted: Vec<(ObjId, u32, u32, W4cP1When, Ability)>,
    /// "At the beginning of the next end step": (source, its zcc, trigger, controller, the first turn).
    delayed: Vec<(ObjId, u32, usize, PlayerId, u32)>,
    /// Creatures that died though they went to the command zone (CR 903.9a), which
    /// `Game::creature_died_under` doesn't know of: (the player who controlled it, the turn).
    commanders_died: Vec<(PlayerId, u32)>,
    /// How many `KEPT_TRIGGERS` numbers are used.
    kept: usize,
    /// A "this way" is being recorded.
    recording: bool,
    pub this_way: Vec<W4cP1Gone>,
    /// The last controller of each permanent destroyed this way, and whether it was a creature.
    pub destroyed: Vec<(PlayerId, bool)>,
    /// The number of the event under way (lane leaves2).
    pub event: u64,
    /// The choice in progress.
    pub pick: Option<W4cP1Pick>,
}

fn is_lane(e: &Effect) -> bool {
    matches!(e, Effect::LaneW4cP1(_))
}

/// Who sacrifices in `e`, and the same effect for you, to compare what is sacrificed.
fn whose_sacrifice(e: Effect) -> Option<(Who, Effect)> {
    let you = Who::You;
    Some(match e {
        Effect::SacrificeCreatures { who, n } => (who, Effect::SacrificeCreatures { who: you, n }),
        Effect::SacrificePermanents { who, n } => (who, Effect::SacrificePermanents { who: you, n }),
        Effect::SacrificeCreatureOrPlaneswalkerElseDiscard { who } => (
            who,
            Effect::SacrificeCreatureOrPlaneswalkerElseDiscard { who: you },
        ),
        Effect::SacrificeGreatestPower(who) => (who, Effect::SacrificeGreatestPower(you)),
        Effect::SacrificeNontokenArtifact(who) => (who, Effect::SacrificeNontokenArtifact(you)),
        Effect::SacrificeNontokenEnchantment(who) => (who, Effect::SacrificeNontokenEnchantment(you)),
        Effect::SacrificeNontokenCreature(who) => (who, Effect::SacrificeNontokenCreature(you)),
        Effect::SacrificeLandsBy(who, n) => (who, Effect::SacrificeLandsBy(you, n)),
        _ => return None,
    })
}

/// The creature a `When::EnchantedAttacks` trigger of this lane is about, with its zone-change count on
/// the battlefield, kept as the trigger's `extra` and amount (`Game::w4cp1_enchanted_attacks`).
fn w4cp1_attacker(item: &StackItem) -> Option<(ObjId, u32)> {
    Some((item.extra?, item.amount as u32))
}

fn uses_lane(a: &Ability) -> bool {
    a.effects.iter().any(is_lane) || a.modes.iter().any(|m| m.effects.iter().any(is_lane))
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cp1_note_def(&mut self, def: usize) {
        self.w4p1.on |= self.w4cdr_note_def(def); // game/w4c_dietrig.rs
        self.w4p1.on |= self.w4clv_note_def(def); // game/w4c_leaves2.rs
        let d = &self.defs[def];
        self.w4p1.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers
                .iter()
                .any(|t| matches!(t.when, When::LaneW4cP1(_)) || uses_lane(&t.ability))
                || f.spell.iter().chain(&f.kicked_spell).any(uses_lane)
                || f.modes.iter().any(uses_lane)
                || f.activated.iter().any(|a| uses_lane(&a.ability))
        });
    }

    fn w4cp1_triggers(&self, id: ObjId) -> impl Iterator<Item = (usize, W4cP1When)> + '_ {
        let triggers = self.def_of(id).triggers.iter().enumerate();
        triggers.filter_map(|(n, t)| match t.when {
            When::LaneW4cP1(w) => Some((n, w)),
            _ => None,
        })
    }

    /// The lane triggers `id` gained until end of turn.
    fn w4cp1_gained(&self, id: ObjId) -> impl Iterator<Item = &(ObjId, u32, u32, W4cP1When, Ability)> + '_ {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        let changed = move || self.until_eot.on(id).any(|m| m.zcc == zcc);
        self.w4p1
            .granted
            .iter()
            .filter(move |g| g.0 == id && g.1 == zcc && g.2 == turn && changed())
    }

    /// Whether `id` has a lane trigger, printed or gained.
    fn w4cp1_watches(&self, id: ObjId) -> bool {
        self.w4cp1_triggers(id).next().is_some() || self.w4cp1_gained(id).next().is_some()
    }

    // ---- events ----

    /// What comes next isn't simultaneous with what came before.
    fn w4cp1_close(&mut self) {
        self.w4p1.event += 1;
        self.w4p1.open = false;
        self.w4p1.seen.clear();
        self.w4p1.effect = None;
        self.w4cdr_event_over();
    }

    /// State-based actions are about to be checked (once more).
    pub(super) fn w4cp1_before_sbas(&mut self) {
        self.w4cp1_close();
        let held = std::mem::take(&mut self.w4p1.held);
        self.triggered.extend(held);
    }

    /// A player acts: with priority, that's a new event; an answer to a choice is part of the old
    /// one ("each player sacrifices a creature" happens at once, CR 101.4).
    pub(super) fn w4cp1_acts(&mut self) {
        if matches!(self.pending, Pending::Priority(_) | Pending::FreeCast(_)) {
            self.w4cp1_close();
        }
    }

    /// `item`'s next instruction is about to happen (CR 608.2c). "Destroy two target creatures" is
    /// one instruction in two effects: slots of one "target" word (`Game::same_word_slots`).
    pub(super) fn w4cp1_effect_begins(&mut self, item: &StackItem, e: Effect) {
        let slots = match (self.w4p1.effect, e) {
            (Some(Effect::Destroy(a)), Effect::Destroy(b))
            | (Some(Effect::Exile(a)), Effect::Exile(b))
            | (Some(Effect::Bounce(a)), Effect::Bounce(b)) => Some((a as usize, b as usize)),
            _ => None,
        };
        let targets = &self.ability_of(item).targets;
        let same = slots.is_some_and(|(a, b)| {
            targets.get(a).is_some() && {
                let (word_a, word_b) = (targets.get(a), targets.get(b));
                word_a == word_b || self.w4cp1_per_player(word_a, word_b)
            }
        });
        if !same && !self.w4cp1_same_sacrifice(item, e) {
            self.w4cp1_close();
        }
        self.w4p1.effect = Some(e);
    }

    /// "Each player sacrifices ...", "each opponent sacrifices ..." is one event (CR 101.4: "Then the
    /// actions happen simultaneously."), in an effect for the active player and one for the others, and
    /// at more than two players one for each of those (`Game::split_each_opponent`).
    fn w4cp1_same_sacrifice(&self, item: &StackItem, e: Effect) -> bool {
        let Some(last) = self.w4p1.effect else {
            return false;
        };
        if self.opponent_cursor.is_some() && last == e {
            return true; // the same instruction for the next opponent (`Game::effect_each_opponent`)
        }
        let (Some((a, was)), Some((b, is))) = (whose_sacrifice(last), whose_sacrifice(e)) else {
            return false;
        };
        let next = match (a, b) {
            (Who::ActivePlayer, Who::NonActivePlayers) => true,
            (Who::NonActivePlayers | Who::EachOpponent | Who::Seat(_), Who::Seat(_)) => true,
            // Its "each player" is you, then each opponent.
            (Who::You, Who::EachOpponent) => self.ability_of(item).effects.contains(&Effect::DeathCloud),
            _ => false,
        };
        next && was == is
    }

    /// "For each opponent, destroy up to one target ...": one instruction too.
    fn w4cp1_per_player(&self, a: Option<&Filter>, b: Option<&Filter>) -> bool {
        use crate::effect::LpPdSlot;
        a.zip(b)
            .is_some_and(|(a, b)| a.lp_pd_slot != LpPdSlot::None && b.lp_pd_slot != LpPdSlot::None)
    }

    /// Remembers the battlefield if the event is just beginning and something will want to know.
    fn w4cp1_open(&mut self) {
        if self.w4p1.open {
            return;
        }
        if !self.w4p1.recording && !self.battlefield.iter().any(|&x| self.w4cp1_watches(x)) {
            return;
        }
        let subtypes = self.w4cp1_subtypes_asked();
        let seen = self
            .battlefield
            .iter()
            .map(|&x| self.w4cp1_look(x, &subtypes))
            .collect();
        self.w4p1.seen = seen;
        self.w4p1.open = true;
    }

    fn w4cp1_subtypes_asked(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        for &x in &self.battlefield {
            for (_, w) in self.w4cp1_triggers(x) {
                for was in w.was {
                    if let W4cP1Was::Subtype(s) | W4cP1Was::NotSubtype(s) = *was {
                        if !v.contains(&s) {
                            v.push(s);
                        }
                    }
                }
            }
        }
        v
    }

    /// The permanent `id`, on the battlefield, as it is now.
    fn w4cp1_look(&self, id: ObjId, subtypes: &[&'static str]) -> W4cP1Seen {
        let (o, d, types) = (self.obj(id), self.def_of(id), self.types_of(id));
        let gained = self.w4cp1_gained(id).map(|g| (usize::MAX, g.3, g.4.clone()));
        let triggers = self
            .w4cp1_triggers(id)
            .map(|(n, w)| (n, w, d.triggers[n].ability.clone()))
            .chain(gained)
            .collect();
        W4cP1Seen {
            id,
            zcc: o.zcc,
            controller: o.controller,
            owner: o.owner,
            types,
            token: self.is_token(id),
            lost: self.lost_abilities(id),
            aura: d.aura || d.reanimating_aura || o.bestowed,
            saga: self.is_saga(id),
            decayed: self.is_decayed(id),
            attacking: self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id)),
            // `Game::has_counter` leaves out some kinds (quest, shield, time, ...).
            modified: self.lph_is_modified(id) || (types.creature && !self.w3ch_counters(id).is_empty()),
            power: if types.creature { self.power(id) } else { 0 },
            toughness: if types.creature { self.toughness(id) } else { 0 },
            mana_value: d.cost.mana_value(),
            attached_to: o.attached_to,
            enchanted_player: o.enchanted_player,
            counters: self.w4cdr_counters(id),
            keywords: self.w4cdr_keywords(id),
            subtypes: subtypes
                .iter()
                .copied()
                .filter(|s| self.has_subtype(id, s))
                .collect(),
            triggers,
        }
    }

    /// `id` is about to leave the battlefield for `to`; `headed` is where it was going before a
    /// commander's move to the command zone was considered (`Game::move_to`).
    pub(super) fn w4cp1_leaving(&mut self, id: ObjId, to: Zone, headed: Zone) {
        if to == Zone::Battlefield {
            return;
        }
        let dies = match to {
            Zone::Graveyard => true,
            Zone::Command => headed == Zone::Graveyard && !self.w4cp1_dies_elsewhere(id),
            _ => false,
        };
        let exiled = match to {
            Zone::Exile => true,
            Zone::Command => headed == Zone::Exile || (headed == Zone::Graveyard && !dies),
            _ => false,
        };
        if self.w4lv.on && exiled {
            self.w4clv_permanent_exiled(); // game/w4c_leaves2.rs
        }
        // Its waiting triggers, if it's about to stop being the card that has them.
        let o = self.obj(id);
        if o.printed_def.is_some() || o.transformed {
            let zcc = o.zcc + 1;
            let is_held = |t: &StackItem| {
                t.source == id
                    && matches!(t.kind, StackKind::Trigger(n)
                        if (KEPT_TRIGGERS..KEPT_TRIGGERS_END).contains(&n)
                            || self.def_of(id).triggers.get(n).is_some_and(|t| matches!(t.when, When::LaneW4cP1(_))))
            };
            let held: Vec<StackItem> = self.triggered.iter().filter(|t| is_held(t)).cloned().collect();
            for mut t in held {
                let ability = match t.kind {
                    StackKind::Trigger(n) => self.def_of(id).triggers.get(n).map(|t| t.ability.clone()),
                    _ => None,
                };
                if let Some(ability) = ability {
                    t.kind = StackKind::Trigger(self.w4cp1_keep_ability(id, zcc, ability));
                    t.source_zcc = Some(zcc);
                }
                self.w4p1.held.push(t);
            }
        }
        if dies && to == Zone::Command && self.types_of(id).creature {
            let (p, turn) = (self.obj(id).controller, self.turn);
            self.w4p1.commanders_died.retain(|e| e.1 == turn);
            self.w4p1.commanders_died.push((p, turn));
        }
        self.w4cp1_open();
        if !self.w4p1.open {
            return;
        }
        let zcc = self.obj(id).zcc;
        if !self.w4p1.seen.iter().any(|v| v.id == id && v.zcc == zcc) {
            // It entered after the event began.
            let subtypes = self.w4cp1_subtypes_asked();
            let v = self.w4cp1_look(id, &subtypes);
            self.w4p1.seen.push(v);
        }
        self.w4p1.leaving.push((id, zcc, dies, exiled));
    }

    /// Whether another replacement (not a commander's) keeps `id` from its graveyard, as
    /// `Game::move_to` applies them after a commander's.
    fn w4cp1_dies_elsewhere(&self, id: ObjId) -> bool {
        let (o, d) = (self.obj(id), self.def_of(id));
        (self.turn > 0 && self.cellar_turn[o.owner] == self.turn)
            || d.shuffle_instead_of_graveyard
            || (self.types_of(id).creature
                && (o.exile_if_dies == Some((o.zcc, self.turn))
                    || o.finality
                    || (d.lp_pa.exile_if_would_die && !self.lost_abilities(id))))
    }

    /// The trigger number for `ability` of `id`, whose card doesn't have it (`Game::ability_of`).
    fn w4cp1_keep_ability(&mut self, id: ObjId, zcc: u32, ability: Ability) -> usize {
        let n = KEPT_TRIGGERS + self.w4p1.kept;
        self.w4p1.kept += 1;
        self.trigger_snapshots.push((id, zcc, n, ability));
        n
    }

    /// `id` left the battlefield: the lane's triggers (end of `Game::zone_triggers_once`).
    pub(super) fn w4cp1_left(&mut self, id: ObjId) {
        self.w4cdr_left(id); // game/w4c_dietrig.rs
        let Some(at) = self.w4p1.leaving.iter().rposition(|e| e.0 == id) else {
            return;
        };
        let (_, zcc, dies, exiled) = self.w4p1.leaving.remove(at);
        let Some(v) = self
            .w4p1
            .seen
            .iter()
            .find(|v| v.id == id && v.zcc == zcc)
            .cloned()
        else {
            return;
        };
        if self.w4p1.recording && self.obj(id).zone == Zone::Graveyard && !v.token {
            let gone = W4cP1Gone {
                id,
                zcc: self.obj(id).zcc,
                creature: self.def_of(id).types.creature,
            };
            self.w4p1.this_way.push(gone);
        }
        if dies && self.obj(id).zone == Zone::Command && self.w4cp1_dying_suppressed(&v) {
            return; // `Game::suppress_zone_triggers` handles the graveyard
        }
        for mut w in self.w4cp1_watchers(id) {
            for (n, when, ability) in std::mem::take(&mut w.triggers) {
                let happened = match when.event {
                    W4cP1Event::Dies => dies,
                    W4cP1Event::Leaves => true,
                    W4cP1Event::DiesOrExiled => dies || exiled,
                    W4cP1Event::Exiled => exiled,
                    W4cP1Event::Sacrificed => false,
                };
                if happened && self.w4cp1_hits(&when, &w, &v) {
                    self.w4cp1_trigger(&w, n, when, ability, &v);
                }
            }
        }
    }

    /// The permanents with a lane trigger that see `id` leave, with their abilities: those there as
    /// the event began, as they were if they left too, and those that entered since.
    fn w4cp1_watchers(&self, id: ObjId) -> Vec<W4cP1Seen> {
        let has_one = |w: &&W4cP1Seen| !w.triggers.is_empty();
        let mut watchers: Vec<W4cP1Seen> = self.w4p1.seen.iter().filter(has_one).cloned().collect();
        for &x in &self.battlefield {
            let known = |w: &W4cP1Seen| w.id == x && w.zcc == self.obj(x).zcc;
            if self.w4cp1_watches(x) && !self.w4p1.seen.iter().any(known) {
                watchers.push(self.w4cp1_look(x, &[])); // it entered after the event began
            }
        }
        for w in &mut watchers {
            let here = self.obj(w.id).zone == Zone::Battlefield && self.obj(w.id).zcc == w.zcc;
            if here && w.id != id {
                w.controller = self.obj(w.id).controller;
                w.lost = self.lost_abilities(w.id);
            }
        }
        watchers.retain(|w| !w.lost);
        watchers
    }

    /// `p` just sacrificed `id` (`Game::sacrificed`): its own "when you sacrifice this" triggers.
    pub(super) fn w4cp1_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        let zcc = self.obj(id).zcc;
        let Some(mut v) = self
            .w4p1
            .seen
            .iter()
            .find(|v| v.id == id && v.zcc + 1 == zcc)
            .cloned()
        else {
            return;
        };
        v.controller = p;
        if v.lost {
            return;
        }
        for (n, when, ability) in v.triggers.clone() {
            if when.event == W4cP1Event::Sacrificed && self.w4cp1_hits(&when, &v, &v) {
                self.w4cp1_trigger(&v, n, when, ability, &v);
            }
        }
    }

    /// Hushbringer: "Creatures entering or dying don't cause abilities to trigger."
    fn w4cp1_dying_suppressed(&self, v: &W4cP1Seen) -> bool {
        use crate::card::Suppression::CreaturesEnteringOrDying;
        v.types.creature
            && self.battlefield.iter().any(|&x| {
                self.def_of(x).suppresses_triggers == Some(CreaturesEnteringOrDying)
                    && !self.lost_abilities(x)
            })
    }

    /// Whether `w`'s trigger is about the permanent `v` that left.
    fn w4cp1_hits(&self, when: &W4cP1When, w: &W4cP1Seen, v: &W4cP1Seen) -> bool {
        let (p, own) = (w.controller, w.id == v.id && w.zcc == v.zcc);
        if when.your_turn && self.active != p {
            return false;
        }
        let who = match when.who {
            W4cP1Who::This => own,
            W4cP1Who::Another => !own,
            W4cP1Who::ThisOrAnother if own => return true,
            W4cP1Who::ThisOrAnother | W4cP1Who::Any => true,
            W4cP1Who::Attached => w.attached_to == Some((v.id, v.zcc)),
            W4cP1Who::NotAttached => w.attached_to != Some((v.id, v.zcc)),
        };
        let whose = match when.whose {
            W4cP1Whose::You => v.controller == p,
            W4cP1Whose::Opponent => v.controller != p,
            W4cP1Whose::Anyone => true,
            W4cP1Whose::YourGraveyard => v.owner == p,
            W4cP1Whose::EnchantedPlayer => w.enchanted_player == Some(v.controller),
        };
        who && whose && when.was.iter().all(|&was| self.w4cp1_was(was, v))
    }

    fn w4cp1_was(&self, was: W4cP1Was, v: &W4cP1Seen) -> bool {
        match was {
            W4cP1Was::Creature => v.types.creature,
            W4cP1Was::Artifact => v.types.artifact,
            W4cP1Was::Enchantment => v.types.enchantment,
            W4cP1Was::Token => v.token,
            W4cP1Was::Nontoken => !v.token,
            W4cP1Was::Subtype(s) => v.subtypes.contains(&s),
            W4cP1Was::NotSubtype(s) => !v.subtypes.contains(&s),
            W4cP1Was::HadCounters(k) => v.had(k),
            W4cP1Was::HadKeywords(k) => v.keywords.has(k),
            W4cP1Was::Historic => v.types.artifact || v.types.legendary || v.saga,
            W4cP1Was::Attacking => v.attacking,
            W4cP1Was::NotAttacking => !v.attacking,
            W4cP1Was::NotDecayed => !v.decayed,
            W4cP1Was::Enchanted => self.w4cp1_auras_on(v).next().is_some(),
            W4cP1Was::Modified => v.modified,
            W4cP1Was::PowerOrToughnessAtMost(n) => v.power <= n || v.toughness <= n,
            W4cP1Was::GreatestPowerOfItsControllers => {
                v.types.creature
                    && !self
                        .w4p1
                        .seen
                        .iter()
                        .any(|x| x.types.creature && x.controller == v.controller && x.power > v.power)
            }
        }
    }

    /// The Auras that were attached to `v` as the event began.
    fn w4cp1_auras_on<'a>(&'a self, v: &'a W4cP1Seen) -> impl Iterator<Item = &'a W4cP1Seen> + 'a {
        self.w4p1
            .seen
            .iter()
            .filter(|a| a.aura && a.attached_to == Some((v.id, v.zcc)))
    }

    /// `w`'s trigger `n` happens because of `v`.
    fn w4cp1_trigger(&mut self, w: &W4cP1Seen, n: usize, when: W4cP1When, ability: Ability, v: &W4cP1Seen) {
        let mut item = StackItem {
            kind: StackKind::Trigger(n),
            extra: Some(v.id),
            ..Game::casting(w.id, w.controller)
        };
        match when.amount {
            W4cP1Amount::None => {}
            W4cP1Amount::Power => item.amount = v.power.max(0),
            W4cP1Amount::YourAurasOnIt => {
                let yours = self.w4cp1_auras_on(v).filter(|a| a.controller == w.controller);
                item.amount = yours.count() as i32;
            }
            W4cP1Amount::XBelowManaValue => match v.mana_value.checked_sub(1) {
                Some(x) => item.x = x.min(u8::MAX as u32) as u8,
                None => return,
            },
            W4cP1Amount::CountersOnIt => item.amount = v.all_counters(),
            W4cP1Amount::ItsZoneChange => {
                item.amount = self.obj(v.id).zcc as i32;
                self.w4cdr_remember(v);
            }
            W4cP1Amount::ItsController => item.amount = v.controller as i32,
        }
        if when.once_each_turn {
            // With the zcc it had on the battlefield, which `first_trigger_this_turn` can't know once
            // it left. In the engine's own list, which lane mass carries through its look back.
            let turn = self.turn;
            self.triggered_once_turn.retain(|e| e.3 == turn);
            if self.triggered_once_turn.contains(&(w.id, w.zcc, n, turn)) {
                return;
            }
            self.triggered_once_turn.push((w.id, w.zcc, n, turn));
        }
        // A copy, or a back face, that left is its own card's front face again (CR 707.2, 712.8a).
        let has_it = self
            .def_of(w.id)
            .triggers
            .get(n)
            .is_some_and(|t| t.when == When::LaneW4cP1(when) && t.ability == ability);
        if !has_it {
            let zcc = self.obj(w.id).zcc;
            item.kind = StackKind::Trigger(self.w4cp1_keep_ability(w.id, zcc, ability));
            item.source_zcc = Some(zcc);
        }
        let before = self.triggered.len();
        self.triggered.push(item);
        self.fill_triggering(before, v.id);
    }

    // ---- effects ----

    /// Runs `effects` next, before the rest of what's resolving.
    fn w4cp1_next(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    fn w4cp1_destroy(&mut self, ids: Vec<ObjId>) {
        self.w4p1.this_way.clear();
        self.w4p1.destroyed.clear();
        self.w4p1.recording = true;
        for id in ids {
            let (zcc, who) = (self.obj(id).zcc, self.obj(id).controller);
            let creature = self.types_of(id).creature;
            self.destroy(id);
            if self.obj(id).zcc != zcc {
                self.w4p1.destroyed.push((who, creature));
            }
        }
        self.w4p1.recording = false;
    }

    pub(super) fn w4cp1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP1Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cP1Effect::DestroyEach(group) => {
                let x = item.x as i32;
                let ids = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .filter(|&c| match group {
                        W4cP1Group::Creatures => true,
                        W4cP1Group::CreaturesToughnessAtMostX => self.toughness(c) <= x,
                    })
                    .collect();
                self.w4cp1_destroy(ids);
            }
            W4cP1Effect::DestroyTargets => {
                let ids = (0..item.targets.len())
                    .filter_map(|i| Game::slot_object(item, legal, i as u8))
                    .collect();
                self.w4cp1_destroy(ids);
            }
            W4cP1Effect::ReturnOneThisWay { your_graveyard, how } => {
                let options: Vec<ObjId> = self
                    .w4p1
                    .this_way
                    .iter()
                    .filter(|g| g.creature)
                    .filter(|g| self.obj(g.id).zone == Zone::Graveyard && self.obj(g.id).zcc == g.zcc)
                    .filter(|g| !your_graveyard || self.obj(g.id).owner == p)
                    .map(|g| g.id)
                    .collect();
                match options[..] {
                    [] => {}
                    [only] => self.w4cp1_return(only, p, how),
                    _ => self.w4cp1_ask(
                        p,
                        src,
                        W4cP1Pick {
                            ask: W4cP1Ask::ReturnThisWay,
                            options,
                            how,
                            then: &[],
                        },
                    ),
                }
            }
            W4cP1Effect::IfYourCreatureDestroyedThisWay(then) => {
                if self.w4p1.destroyed.contains(&(p, true)) {
                    self.w4cp1_next(then);
                }
            }
            W4cP1Effect::IfXAtLeast(n, then) => {
                if item.x >= n {
                    self.w4cp1_next(then);
                }
            }
            W4cP1Effect::ReturnIt(how) => {
                let card = match item.targets.first() {
                    Some(&Chosen::Object(c, z)) => (self.obj(c).zcc == z).then_some(c),
                    Some(Chosen::Player(_)) => None,
                    None => self.still_same_source(item).then_some(src),
                };
                if let Some(c) = card.filter(|&c| self.obj(c).zone == Zone::Graveyard) {
                    self.w4cp1_return(c, p, how);
                }
            }
            W4cP1Effect::SourceToLibraryBottom => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.put_on_bottom(src);
                }
            }
            W4cP1Effect::CountersOnAttacker(n) => {
                if let Some((c, zcc)) = w4cp1_attacker(item) {
                    if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc {
                        self.add_counters(c, n);
                    }
                }
            }
            W4cP1Effect::SacrificeSourceIfAttackerHasPlus(n) => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                // As it last was if it has left the battlefield (CR 608.2h).
                let has = w4cp1_attacker(item).is_some_and(|(c, zcc)| {
                    let o = self.obj(c);
                    (o.zcc == zcc && o.counters >= n) || (o.zcc == zcc + 1 && o.last_counters.0 >= n)
                });
                // Only its controller sacrifices it (CR 701.21a).
                if has && self.obj(src).controller == p && !self.cant_be_sacrificed(src) {
                    self.move_to(src, Zone::Graveyard);
                    self.sacrificed(src, p);
                }
            }
            W4cP1Effect::MaySacrificeSubtype(sub, then) => {
                let options: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.has_subtype(c, sub) && !self.cant_be_sacrificed(c))
                    .collect();
                if !options.is_empty() {
                    self.w4cp1_ask(
                        p,
                        src,
                        W4cP1Pick {
                            ask: W4cP1Ask::MaySacrifice,
                            options,
                            how: W4cP1Return::OWNERS,
                            then,
                        },
                    );
                }
            }
            W4cP1Effect::SearchUpToAmount { what, to } => {
                let n = item.amount.clamp(0, u8::MAX as i32) as u8;
                if n == 0 {
                    self.shuffle_library(p); // it's still searched and shuffled
                    return;
                }
                let search = Effect::Search {
                    what,
                    to,
                    n,
                    kicked_n: None,
                };
                self.run_effect(item, legal, search);
            }
            W4cP1Effect::GrantTrigger { slot, trigger } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let given = self.def_of(src).triggers.get(trigger);
                if let Some((When::LaneW4cP1(w), a)) = given.map(|t| (t.when, t.ability.clone())) {
                    let (zcc, turn) = (self.obj(id).zcc, self.turn);
                    self.w4p1.granted.retain(|g| g.2 == turn);
                    self.w4p1.granted.push((id, zcc, turn, w, a));
                }
            }
            W4cP1Effect::MoveCounterFromSource(slot) => {
                let there = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
                if let Some(t) = Game::slot_object(item, legal, slot) {
                    if there && t != src && self.obj(src).counters > 0 && !self.cant_have_counters(t) {
                        self.move_counter_kind(p, src, t, 0);
                    }
                }
            }
            W4cP1Effect::YouLoseXLife => {
                let lose = Effect::LoseLife {
                    who: Who::You,
                    n: item.x as i32,
                };
                self.run_effect(item, legal, lose);
            }
            W4cP1Effect::AtNextEndStep(n) => {
                // During an end step, "the next end step" is next turn's.
                let late = matches!(self.step, Step::End | Step::Cleanup);
                let from = self.turn + late as u32;
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                self.w4p1.delayed.push((src, zcc, n, p, from));
            }
            W4cP1Effect::ReturnSourceAura => {
                if self.obj(src).zone != Zone::Graveyard || !self.still_same_source(item) {
                    return;
                }
                let options = self.aura_hosts(src, p);
                match options[..] {
                    [] => {}
                    [only] => {
                        self.put_aura_attached(src, only, self.obj(only).zcc, p);
                    }
                    _ => self.w4cp1_ask(
                        p,
                        src,
                        W4cP1Pick {
                            ask: W4cP1Ask::AuraHost,
                            options,
                            how: W4cP1Return::YOURS,
                            then: &[],
                        },
                    ),
                }
            }
            W4cP1Effect::CountersFromSourcePower(to) => {
                let n = self.w4cp1_power(src);
                if let Some(t) = Game::slot_object(item, legal, to).filter(|_| n > 0) {
                    self.add_counters(t, n);
                }
            }
            W4cP1Effect::TransformSourceIfYouControl(sub, n) => {
                let have = self.permanents(p).filter(|&c| self.has_subtype(c, sub)).count();
                if have >= n as usize && self.still_same_source(item) {
                    self.run_effect(item, legal, Effect::TransformSelf);
                }
            }
        }
    }

    /// The beginning of the end step: the delayed triggers that are due (CR 603.7).
    pub(super) fn w4cp1_end_step(&mut self) {
        let turn = self.turn;
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4p1.delayed)
            .into_iter()
            .partition(|e| e.4 <= turn);
        self.w4p1.delayed = later;
        for (src, zcc, n, p, _) in due {
            if self.has_left(p) {
                continue; // CR 800.4d: it isn't put on the stack
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(zcc),
                ..Game::casting(src, p)
            });
        }
    }

    /// `c` was just declared as an attacker, and what it's enchanted by triggered: this lane's triggers
    /// remember it. It's no target, so it isn't in a target slot, where protection would matter.
    pub(super) fn w4cp1_enchanted_attacks(&mut self, c: ObjId) {
        let zcc = self.obj(c).zcc;
        for t in 0..self.triggered.len() {
            let item = &self.triggered[t];
            let effects = &self.ability_of(item).effects;
            let about = |e: &Effect| matches!(e, Effect::LaneW4cP1(W4cP1Effect::CountersOnAttacker(_)));
            let ours = item.extra.is_none() && effects.iter().any(about);
            if ours && self.obj(item.source).attached_to == Some((c, zcc)) {
                let item = &mut self.triggered[t];
                item.extra = Some(c);
                item.amount = zcc as i32;
            }
        }
    }

    /// `id`'s power, or its last known power (CR 608.2h).
    fn w4cp1_power(&self, id: ObjId) -> i32 {
        if self.obj(id).zone == Zone::Battlefield {
            self.power(id)
        } else {
            self.obj(id).last_power
        }
    }

    /// Returns the card `c` to the battlefield for `p`'s effect.
    pub(super) fn w4cp1_return(&mut self, c: ObjId, p: PlayerId, how: W4cP1Return) {
        let enters_as = self.obj(c).zcc + 1; // as it enters, so its entering sees the changes
        if how.black || how.only_artifact || !how.subtypes.is_empty() {
            let colors = how.black.then(|| {
                let mut colors = self.colors_of(c);
                colors[2] = true;
                colors
            });
            self.obj_mut(c).type_changes.push(TypeChange {
                zcc: enters_as,
                turn: u32::MAX,
                colors,
                subtypes: how.subtypes,
                // It isn't a creature, so it has no creature types (CR 205.1b).
                creature_form: how.only_artifact.then_some(""),
                w4cp1_only_artifact: how.only_artifact,
                ..TypeChange::default()
            });
        }
        self.obj_mut(c).enters_with_finality = how.finality;
        if how.yours {
            self.move_to_under(c, p);
        } else {
            self.move_to(c, Zone::Battlefield);
        }
        let o = self.obj_mut(c);
        if o.zone != Zone::Battlefield {
            o.type_changes.retain(|t| t.zcc != enters_as); // it didn't enter
        }
        o.enters_with_finality = false;
        if o.zone == Zone::Battlefield {
            o.finality |= how.finality;
            o.tapped |= how.tapped;
        }
    }

    /// Whether an effect made `id` an artifact that's no longer a creature.
    pub(super) fn w4cp1_only_artifact(&self, id: ObjId) -> bool {
        self.type_changes(id).any(|c| c.w4cp1_only_artifact)
    }

    /// Whether `id`, about to enter the battlefield, will be one (CR 614.12: "check the characteristics of
    /// the permanent as it would exist on the battlefield").
    pub(super) fn w4cp1_will_be_only_artifact(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let next = |c: &TypeChange| c.w4cp1_only_artifact && c.zcc == o.zcc + 1;
        o.zone != Zone::Battlefield && o.type_changes.iter().any(next)
    }

    /// `id` just entered: what asks its card `def` for its types gets those it has as it enters.
    pub(super) fn w4cp1_entering(&self, id: ObjId, def: &mut CardDef) {
        if self.w4cp1_only_artifact(id) {
            def.types = self.types_of(id);
        }
    }

    /// `Condition::W4cP1CreatureDiedUnderOpponent`.
    pub(super) fn w4cp1_died_under_opponent(&self, p: PlayerId) -> bool {
        let commander = |q| self.w4p1.commanders_died.contains(&(q, self.turn));
        // Those who have left the game too (CR 800.4i).
        (0..self.n_players())
            .filter(|&q| q != p)
            .any(|q| self.creature_died_under[q] || commander(q))
    }

    // ---- choices ----

    fn w4cp1_ask(&mut self, player: PlayerId, source: ObjId, pick: W4cP1Pick) {
        let why = LpPbWhy::W4cP1Pick(pick.ask);
        self.w4p1.pick = Some(pick);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    pub(super) fn w4cp1_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4p1.pick.as_ref() else {
            return vec![Action::No];
        };
        let mut v: Vec<Action> = k.options.iter().copied().map(Action::Pick).collect();
        if k.ask == W4cP1Ask::MaySacrifice {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4cp1_decide(&mut self, source: ObjId, player: PlayerId, a: Action) {
        let Some(k) = self.w4p1.pick.take() else {
            return;
        };
        let Action::Pick(c) = a else {
            return;
        };
        match k.ask {
            W4cP1Ask::ReturnThisWay => self.w4cp1_return(c, player, k.how),
            W4cP1Ask::AuraHost => {
                self.put_aura_attached(source, c, self.obj(c).zcc, player);
            }
            W4cP1Ask::MaySacrifice => {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, player);
                self.w4cp1_next(k.then);
            }
        }
    }
}
