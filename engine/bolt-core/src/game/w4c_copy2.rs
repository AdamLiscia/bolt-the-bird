//! Push 4, core lane copy2: storm-like copies of spells, copies of loyalty abilities, permanents that
//! become copies of cards elsewhere, tokens that enter blocking, and "spells you cast have conspire"
//! or "replicate".
//!
//! - **Copies of "that spell"** use lane C2's references (`w4c2_note`, `w4c2_that`): the number is the
//!   trigger's `StackItem::amount`, so a spell that has left the stack is still copied (CR 608.2h).
//!   How many times is the trigger's `StackItem::x`. The abilities a spell only has for now (storm,
//!   conspire, replicate) and "when you activate it" are triggers of this file's own
//!   ([`OWN_TRIGGERS`]), resolving as written whatever their source is by then.
//! - **"Cards leave your graveyard"** ([`Left`]) keeps what each card was as it left. Cards that leave
//!   by different kinds of effect of one resolution are different events.
//! - **Takeover counters** are a list of cards in exile with their zone-change counts.
//! - **The cast offer** ([`Offer`]): `Game::cast` first asks for each conspire and replicate the spell
//!   is given, then goes on. The replicate costs are part of `spell_cost`; the creatures are tapped as
//!   the costs are paid, before any mana.
//!
//! Everything here does nothing unless a card with this lane's pieces is in the game
//! ([`W4cCopy2State::on`]). Such a card turns lane C2's hooks on too, which place the copies.

use super::w3c_c::Ends;
use super::*;
use crate::effect::{
    W3cCEffect, W3cObjs, W3cThen, W3cTokens, W3cUntil, W4cC2Effect, W4cC2Only, W4cCopy2Effect, W4cCopy2When,
};
use crate::Trigger;

/// The numbers of this file's own triggers start here and end below twice that. Each lane needs its own
/// start, or one card's trigger runs another's effect. In use: 1 << 24 and 1 << 25 (live, lp_p.rs and
/// w3c_f.rs), 1 << 26 (lane p1), 1 << 27 and 1 << 28 (trig3), 1 << 29 (dmgdies), 1 << 30 (copy2, here),
/// 1 << 31 (dmgtrig2) and (1 << 31) + 1 (attack2).
const OWN_TRIGGERS: usize = 1 << 30;

/// The most times one replicate cost can be paid.
const MOST_REPLICATES: u8 = 60;

/// The nonbasic land types (CR 205.3i), in the order `W4cCopy2Why::LandType`'s answers name them.
pub const NONBASIC_LAND_TYPE_CHOICES: [&str; 12] = [
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

#[derive(Clone, Debug, Default)]
pub struct W4cCopy2State {
    /// A card in the game uses this lane's pieces: until then every hook does nothing.
    pub on: bool,
    /// How many own triggers there have been.
    own: usize,
    /// "The next instant or sorcery spell you cast this turn has storm": who, and the turn.
    storms: Vec<(PlayerId, u32)>,
    /// "Copy the next loyalty ability you activate this turn": who, the turn, and the source.
    loyalty: Vec<(PlayerId, u32, ObjId)>,
    /// The planeswalker whose loyalty ability is being activated.
    paying: Option<ObjId>,
    /// The turn, and the permanents put into a graveyard from the battlefield in it.
    died: (u32, u32),
    /// The cards that left a graveyard since the last flush, and who saw it.
    left: Vec<Left>,
    seen: Vec<Seen>,
    /// The number of the event now, and the kind of effect it belongs to.
    event: u32,
    effect: Option<String>,
    /// What `CardsLeftYourGraveyard` triggers are about, by number.
    groups: Vec<(i32, Vec<Left>)>,
    last_group: i32,
    /// The cards in exile with a takeover counter, with their zone-change counts.
    takeover: Vec<(ObjId, u32)>,
    offer: Option<Offer>,
}

/// A card that left a graveyard, as it was there.
#[derive(Clone, Debug)]
struct Left {
    owner: PlayerId,
    event: u32,
    card: ObjId,
    def: usize,
    form: u32,
    /// It's an artifact or creature card.
    fits: bool,
}

/// A permanent whose trigger `n` saw cards leave its controller's graveyard.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    source: ObjId,
    zcc: u32,
    n: usize,
    p: PlayerId,
    event: u32,
}

/// An ability a spell is given as it's cast.
#[derive(Clone, Copy, Debug)]
enum Granted {
    Conspire,
    Replicate(ManaCost),
    /// Replicate by tapping an untapped permanent with this subtype (lane copy3).
    ReplicateTapping(&'static str),
    /// Replicate with Phyrexian mana in its cost: how many of its colored symbols are (lane copy3). All
    /// of an instant's or sorcery's are of one color.
    ReplicatePips(ManaCost, [u8; 5]),
}

/// The spell being cast and what its caster chose for the abilities it's given.
#[derive(Clone, Debug)]
struct Offer {
    p: PlayerId,
    card: ObjId,
    zcc: u32,
    mode: CastMode,
    /// Not asked about yet.
    todo: Vec<Granted>,
    /// How many of its conspire costs are paid, and the creatures still to tap for them.
    conspired: u8,
    taps: Vec<ObjId>,
    replicated: Vec<(ManaCost, u8)>,
    /// The Phyrexian symbols of the costs above that are paid with 2 life each, by color.
    for_life: [u8; 5],
}

/// What a [`Decision::W4cCopy2Ask`] asks.
#[derive(Clone, Debug, PartialEq)]
pub enum W4cCopy2Why {
    /// "Choose a nonbasic land type": `Mode(i)` is `NONBASIC_LAND_TYPE_CHOICES[i]`. The lands become
    /// copies of `of`.
    LandType { of: ObjId },
    /// "You may exile a creature you control and put a takeover counter on it": `Pick` it, or `No`.
    TakeoverCreature,
    /// `Pick` the card to become a copy of, or `No`.
    LeftCard { cards: Vec<ObjId>, group: i32 },
    /// Conspire: `Pick` the first creature to tap (`first` is `None`) or `No`, then the second.
    Conspire {
        card: ObjId,
        first: Option<ObjId>,
        options: Vec<ObjId>,
    },
    /// Replicate: `Amount(n)`, how many times to pay `cost`, 0 to `max`.
    Replicate { card: ObjId, cost: ManaCost, max: u8 },
    /// `Pick` which of the tokens just created the copy of spell number `spell` targets.
    WhichToken { tokens: Vec<ObjId>, spell: i32 },
    /// Replicate by tapping (lane copy3): `Pick` an untapped `what` to tap, once more, or `No`.
    ReplicateTapping {
        card: ObjId,
        what: &'static str,
        options: Vec<ObjId>,
    },
    /// Replicate with `pips` Phyrexian symbols in its cost (lane copy3): `Amount(n)`, one of `options`,
    /// how many times to pay it, and then, once `times` is chosen, how many of all those symbols are
    /// paid with 2 life each.
    ReplicatePips {
        card: ObjId,
        cost: ManaCost,
        pips: [u8; 5],
        times: Option<u8>,
        options: Vec<u8>,
    },
}

fn ask_why(why: W4cCopy2Why) -> Decision {
    Decision::W4cCopy2Ask(Box::new(why))
}

/// The colors of a mana cost.
fn cost_colors(c: &ManaCost) -> [bool; 5] {
    let mut v = [false; 5];
    for (i, v) in v.iter_mut().enumerate() {
        let hybrid = crate::mana::PAIRS
            .iter()
            .zip(c.hybrid)
            .any(|(&(a, b), n)| n > 0 && (a == i || b == i));
        *v = c.colored[i] > 0 || c.twobrid[i] > 0 || hybrid;
    }
    v
}

/// Adds `b` to `a`, `n` times.
fn add_times(a: &mut ManaCost, b: &ManaCost, n: u8) {
    let add = |a: &mut u8, b: u8| *a = a.saturating_add(b.saturating_mul(n));
    add(&mut a.generic, b.generic);
    add(&mut a.colorless, b.colorless);
    for i in 0..5 {
        add(&mut a.colored[i], b.colored[i]);
        add(&mut a.twobrid[i], b.twobrid[i]);
    }
    for i in 0..10 {
        add(&mut a.hybrid[i], b.hybrid[i]);
    }
}

/// The kind of an effect: its name, and for the effects a lane keeps in its own enum the name there.
fn effect_kind(e: Effect) -> String {
    let text = format!("{e:?}");
    let mut names = text.split(|c: char| !c.is_alphanumeric());
    let own = names.next().unwrap_or_default();
    let lane = ["Lane", "GrowP", "MpPb", "Subsystem"];
    match names.next() {
        Some(inner) if lane.iter().any(|l| own.starts_with(l)) => format!("{own} {inner}"),
        _ => own.to_string(),
    }
}

impl Offer {
    /// Adds this replicate cost `times` times, `for_life` of its Phyrexian symbols paid with life.
    fn pay_replicate(&mut self, cost: ManaCost, pips: [u8; 5], times: u8, for_life: u8) {
        self.replicated.push((cost, times));
        let mut left = for_life;
        for (paid, n) in self.for_life.iter_mut().zip(pips) {
            let now = n.saturating_mul(times).min(left);
            *paid = paid.saturating_add(now);
            left -= now;
        }
    }

    fn replicate_life(&self) -> i32 {
        2 * self.for_life.iter().map(|&n| n as i32).sum::<i32>()
    }
}

impl Game {
    pub(super) fn w4copy2_note_def(&mut self, def: usize) {
        if self.w4copy2.on {
            return;
        }
        let d = &self.defs[def];
        let mine = |a: &Ability| a.effects.iter().any(|e| matches!(e, Effect::LaneW4cCopy2(_)));
        let on = d.gr_pc.w4c_copy2 != crate::card::W4cCopy2Ext::default()
            || d.spell.as_ref().is_some_and(mine)
            || d.modes.iter().any(mine)
            || d.activated.iter().any(|a| mine(&a.ability))
            || d.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cCopy2(_)) || mine(&t.ability));
        if on {
            self.w4copy2.on = true;
            self.w4c2.on = true; // it places the copies
        }
    }

    // --------------------------------------------------------------------------------- triggers

    /// The triggers of `p`'s permanents with this event.
    fn w4copy2_hits(&self, p: PlayerId, when: W4cCopy2When) -> Vec<(ObjId, usize)> {
        let mut v = Vec::new();
        for x in self.permanents(p) {
            if self.lost_abilities(x) || self.phased_out_now(x) {
                continue;
            }
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W4cCopy2(when) {
                    v.push((x, n));
                }
            }
        }
        v
    }

    /// A trigger that is no card's own: `effect` about the spell or ability `amount` refers to.
    fn w4copy2_own_trigger(&mut self, source: ObjId, p: PlayerId, effect: Effect, amount: i32, x: u8) {
        let idle = self.items.is_empty() && self.triggered.is_empty() && self.resolving.is_none();
        if idle && self.pending_copies.is_empty() && self.choosing.is_none() {
            self.trigger_snapshots
                .retain(|e| !(OWN_TRIGGERS..OWN_TRIGGERS << 1).contains(&e.2));
        }
        let n = OWN_TRIGGERS + self.w4copy2.own;
        self.w4copy2.own += 1;
        let zcc = self.obj(source).zcc;
        let ability = Ability::new(vec![], vec![effect]);
        self.trigger_snapshots.push((source, zcc, n, ability));
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            amount,
            x,
            source_zcc: Some(zcc),
            ..Game::casting(source, p)
        });
    }

    /// `item` was cast; it isn't on the stack yet.
    pub(super) fn w4copy2_spell_cast(&mut self, item: &StackItem) {
        let (p, card, turn) = (item.controller, item.source, self.turn);
        let (instant, sorcery, _) = self.w4c2_spell_kind(item);
        let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatSpell { gains: None });
        let copy_x = Effect::LaneW4cCopy2(W4cCopy2Effect::CopyThatSpellX);
        // What this spell's abilities do, and how often: each is a trigger of its own.
        let mut copies: Vec<(Effect, u8)> = Vec::new();
        self.w4copy2.storms.retain(|s| s.1 == turn);
        if instant || sorcery {
            let before = self.w4copy2.storms.len();
            self.w4copy2.storms.retain(|s| s.0 != p);
            let cast: u32 = self.spells_cast[..self.n_players()].iter().sum();
            let earlier = cast.saturating_sub(1).min(u8::MAX as u32) as u8; // CR 702.40a
            for _ in self.w4copy2.storms.len()..before {
                copies.push((copy_x, earlier));
            }
        }
        if let Some(o) = self.w4copy2.offer.take_if(|o| o.card == card) {
            for _ in 0..o.conspired {
                copies.push((copy, 0));
            }
            for (_, n) in o.replicated {
                copies.push((copy_x, n));
            }
        }
        let hits = match self.w4copy2_only_target(item) {
            Some(x) if self.types_of(x).creature && self.obj(x).controller == p => {
                self.w4copy2_hits(p, W4cCopy2When::CastTargetingOneOfYours)
            }
            _ => Vec::new(),
        };
        if !copies.is_empty() || !hits.is_empty() {
            let that = self.w4c2_note(item.clone(), 0);
            for (effect, n) in copies {
                self.w4copy2_own_trigger(card, p, effect, that, n);
            }
            for (x, n) in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    amount: that,
                    source_zcc: Some(self.obj(x).zcc),
                    ..Game::casting(x, p)
                });
            }
        }
        if self.w3ck_cast_types(card, item.mode).planeswalker {
            let from_graveyard = When::W4cCopy2(W4cCopy2When::CastPlaneswalkerFromGraveyard);
            for x in self.players[p].graveyard.clone() {
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
                for (n, _) in whens.into_iter().enumerate().filter(|w| w.1 == from_graveyard) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        source_zcc: Some(self.obj(x).zcc),
                        ..Game::casting(x, p)
                    });
                }
            }
        }
    }

    /// The one permanent the spell `i` targets, if that's all it targets.
    fn w4copy2_only_target(&self, i: &StackItem) -> Option<ObjId> {
        let filters = &self.ability_of(i).targets;
        let mut only = None;
        for (n, t) in i.targets.iter().enumerate() {
            let f = filters.get(n);
            if f.is_some_and(|f| f.triggering) {
                continue;
            }
            let Chosen::Object(x, zcc) = *t else {
                return None;
            };
            // An ability is a target by its source, which isn't one itself.
            let ability = f.is_some_and(|f| f.abilities || matches!(f.w4c_c2, W4cC2Only::Stack(_)));
            let here = self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc;
            if ability || !here || only.is_some_and(|o| o != x) {
                return None;
            }
            only = Some(x);
        }
        only
    }

    /// A loyalty ability of `id` is being activated: the next entry on the stack.
    pub(super) fn w4copy2_paying_loyalty(&mut self, id: ObjId) {
        self.w4copy2.paying = Some(id);
    }

    /// The top entry was just put onto the stack.
    pub(super) fn w4copy2_pushed(&mut self) {
        let Some(id) = self.w4copy2.paying.take() else {
            return; // a copy of a loyalty ability isn't activated
        };
        let Some(item) = self.items.last().cloned() else {
            return;
        };
        if item.source != id || !matches!(item.kind, StackKind::Loyalty(_)) {
            return;
        }
        let (p, turn) = (item.controller, self.turn);
        self.w4copy2.loyalty.retain(|e| e.1 == turn);
        let (now, later) = std::mem::take(&mut self.w4copy2.loyalty)
            .into_iter()
            .partition::<Vec<_>, _>(|e| e.0 == p);
        self.w4copy2.loyalty = later;
        if now.is_empty() {
            return;
        }
        let that = self.w4c2_note(item, 0);
        for (_, _, source) in now {
            let copy = Effect::LaneW4cC2(W4cC2Effect::CopyThatAbility);
            self.w4copy2_own_trigger(source, p, copy, that, 0);
        }
    }

    /// `source` was assigned combat damage to a player or planeswalker; what it dealt is in the events
    /// from `from` on.
    pub(super) fn w4copy2_hit(&mut self, source: ObjId, from: usize) {
        let dealt = self.events[from..].iter().any(|e| match *e {
            Event::Damage {
                source: s,
                target,
                amount,
            } => {
                let hit = match target {
                    Target::Player(_) => true,
                    Target::Object(w) => self.types_of(w).planeswalker,
                };
                s == source && amount > 0 && hit
            }
            _ => false,
        });
        if !dealt || self.lost_abilities(source) {
            return;
        }
        let hits = When::W4cCopy2(W4cCopy2When::HitsPlayerOrPlaneswalker);
        let whens: Vec<When> = self.def_of(source).triggers.iter().map(|t| t.when).collect();
        for (n, _) in whens.into_iter().enumerate().filter(|w| w.1 == hits) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(self.obj(source).zcc),
                ..Game::casting(source, self.obj(source).controller)
            });
        }
    }

    /// A permanent was put into a graveyard from the battlefield (tokens too).
    pub(super) fn w4copy2_permanent_died(&mut self) {
        let died = &mut self.w4copy2.died;
        if died.0 != self.turn {
            *died = (self.turn, 0);
        }
        died.1 += 1;
    }

    fn w4copy2_died_this_turn(&self) -> u32 {
        let (turn, n) = self.w4copy2.died;
        if turn == self.turn {
            n
        } else {
            0
        }
    }

    // ------------------------------------------------------------------ cards leaving a graveyard

    /// `e` is about to happen. A run of one kind of effect is one event: "return those cards" is
    /// often written as an effect for each.
    pub(super) fn w4copy2_next_effect(&mut self, e: Effect) {
        let kind = Some(effect_kind(e));
        if self.w4copy2.effect != kind {
            self.w4copy2.effect = kind;
            self.w4copy2.event += 1;
        }
    }

    /// What leaves a graveyard from here on doesn't leave together with what left before. A spell cast
    /// from a graveyard goes onto the stack first (CR 601.2a); the cards exiled for its cost leave when
    /// that is paid (CR 601.2h).
    pub(super) fn w4copy2_new_event(&mut self) {
        self.w4copy2.event += 1;
    }

    /// The card `id` is about to leave `owner`'s graveyard. The triggers look back (CR 603.10a): the
    /// permanents there now see it.
    pub(super) fn w4copy2_left_graveyard(&mut self, owner: PlayerId, id: ObjId) {
        let event = self.w4copy2.event;
        let mut seen = false;
        for (source, n) in self.w4copy2_hits(owner, W4cCopy2When::CardsLeftYourGraveyard) {
            let left = &self.w4copy2.left;
            if left.iter().any(|l| l.card == source && l.event == event) {
                continue; // it left the graveyard with this one
            }
            seen = true;
            let s = Seen {
                source,
                zcc: self.obj(source).zcc,
                n,
                p: owner,
                event,
            };
            if !self.w4copy2.seen.contains(&s) {
                self.w4copy2.seen.push(s);
            }
        }
        let watched = |t: &Trigger| t.when == When::W4cCopy2(W4cCopy2When::CardsLeftYourGraveyard);
        if !seen && !self.def_of(id).triggers.iter().any(watched) {
            return;
        }
        let t = self.types_of(id);
        let fits = t.artifact || t.creature;
        let (def, form) = if fits {
            self.w3cc_copy_of(id, false, true, None, None)
        } else {
            (self.obj(id).def, 0)
        };
        self.w4copy2.left.push(Left {
            owner,
            event,
            card: id,
            def,
            form,
            fits,
        });
    }

    /// Triggers are about to be put onto the stack.
    pub(super) fn w4copy2_flush_left(&mut self) {
        self.w4copy2.effect = None;
        self.w4copy2.event += 1;
        let left = std::mem::take(&mut self.w4copy2.left);
        for s in std::mem::take(&mut self.w4copy2.seen) {
            let cards = left.iter().filter(|l| l.owner == s.p && l.event == s.event);
            let cards: Vec<Left> = cards.cloned().collect();
            self.w4copy2.last_group += 1;
            let group = self.w4copy2.last_group;
            self.w4copy2.groups.retain(|g| g.0 + 256 > group);
            self.w4copy2.groups.push((group, cards));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(s.n),
                amount: group,
                source_zcc: Some(s.zcc),
                ..Game::casting(s.source, s.p)
            });
        }
    }

    // ------------------------------------------------------------------------- casting and costs

    /// Whether the action `a` isn't casting a spell that can't be cast in this step (Mirror Match).
    pub(super) fn w4copy2_step_ok(&self, a: &Action) -> bool {
        let (Action::Cast(c)
        | Action::CastKicked(c)
        | Action::CastWith(c, _)
        | Action::CastFlashback(c)
        | Action::CastModal(c, _)
        | Action::CastAlternative(c)
        | Action::CastX(c, _)
        | Action::CastFromGraveyard(c)
        | Action::CastFromGraveyardAs(c, _)
        | Action::CastHarmonize(c, _)
        | Action::CastOmen(c)) = *a
        else {
            return true;
        };
        self.step == Step::DeclareBlockers || !self.def_of(c).gr_pc.w4c_copy2.only_declare_blockers
    }

    /// The abilities `p`'s permanents give the spell `card`, cast with `mode`: each is separate (CR
    /// 702.78b, 702.56b).
    fn w4copy2_granted(&self, p: PlayerId, card: ObjId, mode: CastMode) -> Vec<Granted> {
        let mut v = Vec::new();
        for x in self.permanents(p) {
            let g = self.def_of(x).gr_pc.w4c_copy2;
            if !(g.grants_conspire || g.grants_replicate.is_some())
                || self.lost_abilities(x)
                || self.phased_out_now(x)
            {
                continue;
            }
            if mode.alt && self.def_of(card).morph.is_some() {
                continue; // face down: a creature spell with no color
            }
            let t = self.w3ck_cast_types(card, mode.mode);
            let colors = self.w4copy2_cast_colors(card, mode);
            if g.grants_conspire && (t.instant || t.sorcery) && (colors[3] || colors[4]) {
                v.push(Granted::Conspire);
            }
            if let (Some(cost), true) = (g.grants_replicate, t.artifact) {
                v.push(Granted::Replicate(*cost));
            }
        }
        if self.w4copy3.on {
            v.extend(self.w4copy3_replicates(p, card, mode));
        }
        v
    }

    /// The colors of the spell `card` cast with `mode`: of the half it's cast as.
    fn w4copy2_cast_colors(&self, card: ObjId, mode: CastMode) -> [bool; 5] {
        let d = self.def_of(card);
        match (&d.omen, d.subsystems.left_cost) {
            (Some(o), _) if mode.mode == Some(OMEN_MODE) && !d.zones.room => cost_colors(&o.cost),
            (_, Some(left)) => cost_colors(&left),
            _ => self.colors_of(card),
        }
    }

    /// `p` casts `card` with `mode`: asks about the next ability it's given. True if asked; the answer
    /// casts it again.
    pub(super) fn w4copy2_offer(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let zcc = self.obj(card).zcc;
        let answered = |o: &Offer| (o.p, o.card, o.zcc, o.mode) == (p, card, zcc, mode);
        if self.w4copy2.offer.as_ref().is_some_and(answered) {
            return false;
        }
        self.w4copy2.offer = None;
        let todo = self.w4copy2_granted(p, card, mode);
        if todo.is_empty() {
            return false;
        }
        self.w4copy2.offer = Some(Offer {
            p,
            card,
            zcc,
            mode,
            todo,
            conspired: 0,
            taps: Vec::new(),
            replicated: Vec::new(),
            for_life: [0; 5],
        });
        self.w4copy2_ask_next()
    }

    fn w4copy2_ask_next(&mut self) -> bool {
        while let Some(o) = self.w4copy2.offer.as_mut().filter(|o| !o.todo.is_empty()) {
            let (p, card, next) = (o.p, o.card, o.todo.remove(0));
            let why = match next {
                Granted::Conspire => {
                    let options = self.w4copy2_conspirers(None);
                    if options.is_empty() {
                        continue;
                    }
                    W4cCopy2Why::Conspire {
                        card,
                        first: None,
                        options,
                    }
                }
                Granted::Replicate(cost) => {
                    let max = self.w4copy2_most_replicates(cost);
                    if max == 0 {
                        continue;
                    }
                    W4cCopy2Why::Replicate { card, cost, max }
                }
                Granted::ReplicateTapping(what) => {
                    let options = self.w4copy3_replicate_taps(what);
                    if options.is_empty() {
                        continue;
                    }
                    W4cCopy2Why::ReplicateTapping { card, what, options }
                }
                Granted::ReplicatePips(cost, pips) => {
                    let options = self.w4copy3_replicate_times(cost, pips);
                    if options.len() < 2 {
                        continue;
                    }
                    W4cCopy2Why::ReplicatePips {
                        card,
                        cost,
                        pips,
                        times: None,
                        options,
                    }
                }
            };
            self.ask(p, ask_why(why));
            if self.decision.is_some() {
                return true;
            }
        }
        false
    }

    /// Whether the spell being cast can still be paid for with these creatures tapped too, and `more`
    /// paid on top.
    fn w4copy2_payable(&self, o: &Offer, tap: &[ObjId], more: Option<(ManaCost, u8)>) -> bool {
        let mut g = self.clone();
        for &t in o.taps.iter().chain(tap) {
            g.obj_mut(t).tapped = true;
        }
        if let Some(offer) = g.w4copy2.offer.as_mut() {
            offer.replicated.extend(more);
        }
        g.mode_affordable(o.p, o.card, o.mode)
    }

    /// The creatures that can be tapped for conspire, the first of the two or with `first` the second:
    /// untapped, sharing a color with the spell (CR 702.78a), its cost still payable without them.
    fn w4copy2_conspirers(&self, first: Option<ObjId>) -> Vec<ObjId> {
        let Some(o) = &self.w4copy2.offer else {
            return Vec::new();
        };
        let colors = self.w4copy2_cast_colors(o.card, o.mode);
        let taken = self.harmonize_creature(o.card, o.mode); // tapped for another cost
        let all: Vec<ObjId> = self
            .creatures(o.p)
            .filter(|&x| !self.obj(x).tapped && !self.phased_out_now(x))
            .filter(|&x| Some(x) != taken && Some(x) != first && !o.taps.contains(&x))
            .filter(|&x| self.colors_of(x).iter().zip(colors).any(|(&a, b)| a && b))
            .collect();
        if all.len() + usize::from(first.is_some()) < 2 {
            return Vec::new();
        }
        let every: Vec<ObjId> = all.iter().copied().chain(first).collect();
        if self.w4copy2_payable(o, &every, None) {
            return all;
        }
        let ok = |x: ObjId, y: ObjId| x != y && self.w4copy2_payable(o, &[x, y], None);
        let fits = |x: ObjId| match first {
            Some(y) => ok(x, y),
            None => self.w4copy2_payable(o, &[x], None) && all.iter().any(|&y| ok(x, y)),
        };
        all.iter().copied().filter(|&x| fits(x)).collect()
    }

    fn w4copy2_most_replicates(&self, cost: ManaCost) -> u8 {
        let Some(o) = &self.w4copy2.offer else {
            return 0;
        };
        let affordable = |&n: &u8| self.w4copy2_payable(o, &[], Some((cost, n)));
        (1..=MOST_REPLICATES).take_while(affordable).last().unwrap_or(0)
    }

    /// The replicate costs chosen for `c` as it's being cast.
    pub(super) fn w4copy2_add_replicate(&self, c: ObjId, cost: &mut ManaCost) {
        if let Some(o) = self.w4copy2.offer.as_ref().filter(|o| o.card == c) {
            for (k, n) in &o.replicated {
                add_times(cost, k, *n);
            }
            for (c, n) in cost.colored.iter_mut().zip(o.for_life) {
                *c = c.saturating_sub(n);
            }
        }
    }

    /// The costs of `item` are about to be paid: the conspiring creatures first, so none of them also
    /// taps for its mana.
    pub(super) fn w4copy2_tap_for_conspire(&mut self, item: &StackItem) {
        let offer = self.w4copy2.offer.as_mut().filter(|o| o.card == item.source);
        for x in offer.map(|o| std::mem::take(&mut o.taps)).unwrap_or_default() {
            self.become_tapped(x);
        }
    }

    /// After an action: with priority back, no spell is being cast any more.
    pub(super) fn w4copy2_cast_over(&mut self) {
        if matches!(
            self.pending,
            Pending::Priority(_) | Pending::FreeCast(_) | Pending::GameOver
        ) {
            self.w4copy2.offer = None;
        }
    }

    // -------------------------------------------------------------------------------- questions

    /// The creature cards in exile with a takeover counter on them, whoever owns them.
    pub(super) fn w4copy2_takeover_cards(&self) -> Vec<ObjId> {
        let there = |&&(x, zcc): &&(ObjId, u32)| self.obj(x).zone == Zone::Exile && self.obj(x).zcc == zcc;
        let cards = self.w4copy2.takeover.iter().filter(there).map(|e| e.0);
        cards.filter(|&x| self.types_of(x).creature).collect()
    }

    pub(super) fn w4copy2_answers(&self, p: PlayerId, why: &W4cCopy2Why) -> Vec<Action> {
        let picks = |v: &[ObjId]| v.iter().copied().map(Action::Pick).collect::<Vec<_>>();
        match why {
            W4cCopy2Why::LandType { .. } => (0..NONBASIC_LAND_TYPE_CHOICES.len() as u8)
                .map(Action::Mode)
                .collect(),
            W4cCopy2Why::TakeoverCreature => {
                let mut v = picks(&self.w4copy2_exilable(p));
                v.push(Action::No);
                v
            }
            W4cCopy2Why::LeftCard { cards, .. } => {
                let mut v = picks(cards);
                v.push(Action::No);
                v
            }
            W4cCopy2Why::Conspire { first, options, .. } => {
                let mut v = picks(options);
                if first.is_none() {
                    v.push(Action::No);
                }
                v
            }
            W4cCopy2Why::Replicate { max, .. } => (0..=*max).map(Action::Amount).collect(),
            W4cCopy2Why::WhichToken { tokens, .. } => picks(tokens),
            W4cCopy2Why::ReplicatePips { options, .. } => {
                options.iter().map(|&n| Action::Amount(n)).collect()
            }
            W4cCopy2Why::ReplicateTapping { options, .. } => {
                let mut v = picks(options);
                v.push(Action::No);
                v
            }
        }
    }

    pub(super) fn w4copy2_decided(&mut self, p: PlayerId, why: W4cCopy2Why, a: Action) {
        match (why, a) {
            (
                W4cCopy2Why::Conspire {
                    card, first: None, ..
                },
                Action::Pick(x),
            ) => {
                let options = self.w4copy2_conspirers(Some(x));
                let why = W4cCopy2Why::Conspire {
                    card,
                    first: Some(x),
                    options,
                };
                return self.ask(p, ask_why(why)); // `x` was offered, so there is a second one
            }
            (W4cCopy2Why::Conspire { first: Some(x), .. }, Action::Pick(y)) => {
                if let Some(o) = self.w4copy2.offer.as_mut() {
                    o.taps.extend([x, y]);
                    o.conspired += 1;
                }
                return self.w4copy2_cast_on();
            }
            (W4cCopy2Why::Replicate { cost, .. }, Action::Amount(n)) => {
                if let Some(o) = self.w4copy2.offer.as_mut().filter(|_| n > 0) {
                    o.replicated.push((cost, n));
                }
                return self.w4copy2_cast_on();
            }
            (W4cCopy2Why::Conspire { .. } | W4cCopy2Why::Replicate { .. }, _) => {
                return self.w4copy2_cast_on();
            }
            (W4cCopy2Why::ReplicateTapping { what, .. }, Action::Pick(x)) => {
                if let Some(o) = self.w4copy2.offer.as_mut() {
                    o.taps.push(x);
                    o.todo.insert(0, Granted::ReplicateTapping(what)); // once more?
                    match o.replicated.iter_mut().find(|r| r.0 == ManaCost::default()) {
                        Some(r) => r.1 = r.1.saturating_add(1),
                        None => o.replicated.push((ManaCost::default(), 1)),
                    }
                }
                return self.w4copy2_cast_on();
            }
            (W4cCopy2Why::ReplicateTapping { .. }, _) => return self.w4copy2_cast_on(),
            (
                W4cCopy2Why::ReplicatePips {
                    card,
                    cost,
                    pips,
                    times,
                    ..
                },
                Action::Amount(n),
            ) => {
                let (times, for_life) = match times {
                    Some(times) => (times, n),
                    None if n == 0 => return self.w4copy2_cast_on(),
                    None => {
                        let options = self.w4copy3_pips_for_life(cost, pips, n);
                        if options.len() > 1 {
                            let times = Some(n);
                            let why = W4cCopy2Why::ReplicatePips {
                                card,
                                cost,
                                pips,
                                times,
                                options,
                            };
                            return self.ask(p, ask_why(why));
                        }
                        (n, options.first().copied().unwrap_or(0)) // the only way
                    }
                };
                if let Some(o) = self.w4copy2.offer.as_mut() {
                    o.pay_replicate(cost, pips, times, for_life);
                }
                return self.w4copy2_cast_on();
            }
            (W4cCopy2Why::ReplicatePips { .. }, _) => return self.w4copy2_cast_on(),
            (W4cCopy2Why::LandType { of }, Action::Mode(n)) => {
                if let Some(&land) = NONBASIC_LAND_TYPE_CHOICES.get(n as usize) {
                    self.w4copy2_lands_become(p, land, of);
                }
            }
            (W4cCopy2Why::TakeoverCreature, Action::Pick(c)) => {
                let card = !self.is_token(c);
                self.move_to(c, Zone::Exile);
                if card && self.obj(c).zone == Zone::Exile {
                    self.w4copy2.takeover.push((c, self.obj(c).zcc));
                }
            }
            (W4cCopy2Why::LeftCard { group, .. }, Action::Pick(c)) => {
                let cards = self.w4copy2.groups.iter().find(|g| g.0 == group);
                let left = cards.and_then(|g| g.1.iter().find(|l| l.card == c));
                let source = self.resolving.as_ref().map(|r| r.item.source);
                if let (Some(&Left { def, form, .. }), Some(id)) = (left, source) {
                    self.w3cc_apply(id, def, form, Some(Ends::EndOfTurn));
                }
            }
            (W4cCopy2Why::WhichToken { spell, .. }, Action::Pick(t)) => self.w4copy2_copy_onto(p, spell, t),
            (
                W4cCopy2Why::LandType { .. }
                | W4cCopy2Why::TakeoverCreature
                | W4cCopy2Why::LeftCard { .. }
                | W4cCopy2Why::WhichToken { .. },
                _,
            ) => {}
        }
        if self.decision.is_none() {
            self.continue_resolving();
        }
    }

    /// The next question about the spell being cast, or its casting goes on.
    fn w4copy2_cast_on(&mut self) {
        if self.w4copy2_ask_next() {
            return;
        }
        if let Some((p, card, mode)) = self.w4copy2.offer.as_ref().map(|o| (o.p, o.card, o.mode)) {
            self.cast(p, card, mode);
        }
    }

    // ---------------------------------------------------------------------------------- effects

    fn w4copy2_exilable(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p).filter(|&x| !self.phased_out_now(x)).collect()
    }

    /// Each land `p` controls with this type becomes a copy of `of` until end of turn, with haste.
    fn w4copy2_lands_become(&mut self, p: PlayerId, land: &str, of: ObjId) {
        // Planar Nexus is a Planet too, which the engine's list of land types for it leaves out.
        let is = |x: ObjId| {
            let planet = land == "Planet" && self.def_of(x).zones.every_nonbasic_land_type;
            self.has_subtype(x, land) || (planet && !self.blood_mooned(x))
        };
        let lands: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land && !self.phased_out_now(x) && is(x))
            .collect();
        for x in lands {
            self.w3cc_become(x, of, false, None, W3cUntil::EndOfTurn, p);
            self.w3cc_grant_eot(x, 0, 0, Keywords::HASTE);
        }
    }

    /// `p` copies spell number `n`, each of its targets being `token`.
    fn w4copy2_copy_onto(&mut self, p: PlayerId, n: i32, token: ObjId) {
        let Some(spell) = self.w4c2_that(n) else {
            return;
        };
        if self.def_of(spell.source).zones.cant_be_copied {
            return;
        }
        let fresh = StackItem {
            kind: StackKind::SpellCopy,
            controller: p,
            targets: Vec::new(),
            ..spell.clone()
        };
        let slots: Vec<(usize, Filter)> = self
            .ability_of(&spell)
            .targets
            .iter()
            .copied()
            .enumerate()
            .take(spell.targets.len())
            .filter(|(_, f)| !f.triggering)
            .collect();
        let t = Target::Object(token);
        let legal = |f: &Filter| self.candidates(f, p).contains(&t) && self.slot_ok(&fresh, f, t);
        if slots.is_empty() || !slots.iter().all(|(_, f)| legal(f)) {
            return; // CR 707.10e
        }
        let before = self.pending_copies.len();
        self.w4c2_copy_spell(p, &spell, None);
        if self.pending_copies.len() == before {
            return;
        }
        let Some(mut copy) = self.pending_copies.pop() else {
            return;
        };
        copy.targets.clone_from(&spell.targets);
        for (n, _) in slots {
            copy.targets[n] = Chosen::Object(token, self.obj(token).zcc);
        }
        self.ward_check(&copy);
        self.crime_check(&copy);
        self.push_item(copy);
    }

    /// Mirror Match.
    fn w4copy2_block_with_copies(&mut self, item: &StackItem) {
        let p = item.controller;
        let Some(c) = &self.combat else {
            return;
        };
        let at = |a: ObjId| c.at_planeswalker.iter().find(|w| w.0 == a).map(|w| w.1);
        let attacks_you = |a: ObjId| match at(a) {
            // Or a battle, which isn't a planeswalker.
            Some(w) => self.types_of(w).planeswalker && self.obj(w).controller == p,
            None => self.defending_player(a) == p,
        };
        let attackers: Vec<ObjId> = c
            .attackers
            .iter()
            .copied()
            .filter(|&a| self.obj(a).zone == Zone::Battlefield && self.types_of(a).creature)
            .filter(|&a| self.obj(a).controller != p && attacks_you(a))
            .collect();
        let mut made = Vec::new();
        for a in attackers {
            let one = StackItem {
                targets: vec![Chosen::Object(a, self.obj(a).zcc)],
                ..item.clone()
            };
            let tokens = W3cTokens {
                then: W3cThen::ExileAtEndOfCombat,
                ..W3cTokens::of(W3cObjs::Slot(0))
            };
            self.w3cc_effect(&one, &[true], W3cCEffect::Tokens(tokens));
            let tokens = self.last_created.clone();
            let blockers: Vec<ObjId> = tokens
                .iter()
                .copied()
                .filter(|&t| self.obj(t).zone == Zone::Battlefield && self.types_of(t).creature)
                .collect();
            made.extend(tokens);
            if let Some(c) = self.combat.as_mut().filter(|_| !blockers.is_empty()) {
                let unblocked = !c.is_blocked(a);
                c.blocks.extend(blockers.into_iter().map(|t| (t, a)));
                if unblocked {
                    self.fire_source(a, When::BecomesBlocked); // CR 509.3c; the tokens didn't "block"
                }
            }
        }
        self.last_created = made;
    }

    pub(super) fn w4copy2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCopy2Effect) {
        let (p, src, turn) = (item.controller, item.source, self.turn);
        let here = self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield;
        match e {
            W4cCopy2Effect::NextSpellHasStorm => self.w4copy2.storms.push((p, turn)),
            W4cCopy2Effect::CopyNextLoyalty => self.w4copy2.loyalty.push((p, turn, src)),
            W4cCopy2Effect::CopyGravestorm => {
                // Counted as it resolves: the rule doesn't say "before it", as storm's does.
                let cast = self.cast_snapshots.iter().rfind(|s| s.source == src).cloned();
                if let Some(spell) = cast {
                    for _ in 0..self.w4copy2_died_this_turn() {
                        self.w4c2_copy_spell(p, &spell, None);
                    }
                }
            }
            W4cCopy2Effect::CopyThatSpellX => {
                if let Some(spell) = self.w4c2_that(item.amount) {
                    for _ in 0..item.x {
                        self.w4c2_copy_spell(p, &spell, None);
                    }
                }
            }
            W4cCopy2Effect::ReturnThisFromGraveyard => {
                if self.still_same_source(item) && self.obj(src).zone == Zone::Graveyard {
                    self.run_effect(item, legal, Effect::ReturnSelfFromGraveyard);
                }
            }
            W4cCopy2Effect::RevealAndBecome(slot) => {
                let q = item.targets.get(slot as usize).copied();
                let (Some(Chosen::Player(q)), Some(true)) = (q, legal.get(slot as usize)) else {
                    return;
                };
                let mut revealed = Vec::new();
                let mut found = None;
                for &c in self.players[q].library.iter().rev() {
                    revealed.push(c);
                    if self.types_of(c).creature {
                        found = Some(c);
                        break;
                    }
                }
                if let (Some(c), true) = (found, here) {
                    self.w3cc_become(src, c, false, None, W3cUntil::EndOfTurn, p);
                }
                self.put_among_rest(q, revealed, false);
            }
            W4cCopy2Effect::MayBecomeLeftCard => {
                let group = self.w4copy2.groups.iter().find(|g| g.0 == item.amount);
                let cards = group.map(|g| g.1.iter().filter(|l| l.fits).map(|l| l.card).collect());
                let cards: Vec<ObjId> = cards.unwrap_or_default();
                if here && !cards.is_empty() {
                    let group = item.amount;
                    self.ask(p, ask_why(W4cCopy2Why::LeftCard { cards, group }));
                }
            }
            W4cCopy2Effect::LandsBecome(slot) => {
                if let Some(of) = Game::slot_object(item, legal, slot) {
                    self.ask(p, ask_why(W4cCopy2Why::LandType { of }));
                }
            }
            W4cCopy2Effect::MayExileWithTakeover => {
                if !self.w4copy2_exilable(p).is_empty() {
                    self.ask(p, ask_why(W4cCopy2Why::TakeoverCreature));
                }
            }
            W4cCopy2Effect::BlockWithCopies => self.w4copy2_block_with_copies(item),
            W4cCopy2Effect::CopyThatSpellOntoCreated => {
                let made = self.last_created.iter().copied();
                let tokens: Vec<ObjId> = made
                    .filter(|&t| self.obj(t).zone == Zone::Battlefield && self.obj(t).controller == p)
                    .collect();
                match tokens.as_slice() {
                    [] => {}
                    [one] => self.w4copy2_copy_onto(p, item.amount, *one),
                    _ => {
                        let spell = item.amount;
                        self.ask(p, ask_why(W4cCopy2Why::WhichToken { tokens, spell }));
                    }
                }
            }
        }
    }
}

/// For lane copy3 (game/w4c_copy3.rs).
impl Game {
    /// Whether the top entry is a loyalty ability that's just being activated, not a copy of one. Asked
    /// before `w4copy2_pushed` sees the entry.
    pub(super) fn w4copy2_being_activated(&self) -> bool {
        let top = self.items.last();
        top.is_some_and(|i| self.w4copy2.paying == Some(i.source) && matches!(i.kind, StackKind::Loyalty(_)))
    }

    /// A trigger that is no card's own.
    pub(super) fn w4copy2_lane_trigger(&mut self, source: ObjId, p: PlayerId, e: Effect, amount: i32, x: u8) {
        self.w4copy2_own_trigger(source, p, e, amount, x);
    }

    /// The replicate abilities `card` has itself or is given for its own mana cost.
    fn w4copy3_replicates(&self, p: PlayerId, card: ObjId, mode: CastMode) -> Vec<Granted> {
        let tapping = self.def_of(card).gr_pc.w4c_copy3.replicate_tapping;
        let mut v: Vec<Granted> = tapping.map(Granted::ReplicateTapping).into_iter().collect();
        let t = self.w3ck_cast_types(card, mode.mode);
        let cost = self.w4copy3_mana_cost(card, mode.mode);
        if let Some(cost) = cost.filter(|_| t.instant || t.sorcery) {
            let givers = self
                .permanents(p)
                .filter(|&x| self.def_of(x).gr_pc.w4c_copy3.grants_replicate_mana_cost)
                .filter(|&x| !self.lost_abilities(x) && !self.phased_out_now(x))
                .count();
            // The X chosen for the spell is the X of its replicate cost too.
            let cost = cost.with_x(mode.x);
            let pips = self.def_of(card).phyrexian;
            let replicate = if pips == [0; 5] {
                Granted::Replicate(cost)
            } else {
                Granted::ReplicatePips(cost, pips)
            };
            v.extend(std::iter::repeat_n(replicate, givers));
        }
        v
    }

    /// Whether the spell being cast can still be paid for with this replicate cost paid `times` times
    /// too, `for_life` of its Phyrexian symbols with 2 life each (CR 107.4f, 119.4).
    fn w4copy3_replicate_ok(&self, cost: ManaCost, pips: [u8; 5], times: u8, for_life: u8) -> bool {
        let Some(mut o) = self.w4copy2.offer.clone() else {
            return false;
        };
        o.pay_replicate(cost, pips, times, for_life);
        let life = o.replicate_life();
        if life > 0 && self.players[o.p].life < life + self.w4copy3_own_life(&o) {
            return false;
        }
        let mut g = self.clone();
        g.w4copy2.offer = Some(o.clone());
        g.w4copy2_payable(&o, &[], None)
    }

    /// The life the spell being cast costs by itself.
    fn w4copy3_own_life(&self, o: &Offer) -> i32 {
        let d = self.def_of(o.card);
        if o.mode.alt {
            match d.mana_ext.alt_cost_ext {
                Some(alt) => alt.life,
                None if d.alt_cost.is_none() => 2 * Game::phyrexian_pips(d) as i32,
                None => 0,
            }
        } else if self.citadel_top(o.p, o.card) {
            d.cost.mana_value() as i32
        } else {
            0
        }
    }

    /// How many of the Phyrexian symbols can be paid with life for `times` payments.
    fn w4copy3_pips_for_life(&self, cost: ManaCost, pips: [u8; 5], times: u8) -> Vec<u8> {
        let all = pips.iter().sum::<u8>().saturating_mul(times);
        (0..=all)
            .filter(|&n| self.w4copy3_replicate_ok(cost, pips, times, n))
            .collect()
    }

    /// How many times this replicate cost can be paid, none included.
    fn w4copy3_replicate_times(&self, cost: ManaCost, pips: [u8; 5]) -> Vec<u8> {
        let each: u8 = pips.iter().sum();
        let ok = |&times: &u8| {
            let mut most = (0..=each.saturating_mul(times)).rev();
            most.any(|n| self.w4copy3_replicate_ok(cost, pips, times, n))
        };
        std::iter::once(0)
            .chain((1..=MOST_REPLICATES).take_while(ok))
            .collect()
    }

    /// The life that `card`'s replicate costs take, as it's being cast.
    pub(super) fn w4copy3_replicate_life(&self, card: ObjId) -> i32 {
        let o = self.w4copy2.offer.as_ref().filter(|o| o.card == card);
        o.map_or(0, Offer::replicate_life)
    }

    /// `card`'s costs are being paid.
    pub(super) fn w4copy3_pay_replicate_life(&mut self, p: PlayerId, card: ObjId) {
        let life = self.w4copy3_replicate_life(card);
        if life > 0 {
            self.pay_life(p, life);
        }
    }

    /// The permanents that can be tapped for replicate now, the spell's cost still payable without them.
    fn w4copy3_replicate_taps(&self, what: &str) -> Vec<ObjId> {
        let Some(o) = &self.w4copy2.offer else {
            return Vec::new();
        };
        self.permanents(o.p)
            .filter(|&x| !self.obj(x).tapped && !self.phased_out_now(x) && self.has_subtype(x, what))
            .filter(|&x| !o.taps.contains(&x) && self.w4copy2_payable(o, &[x], None))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAINS: usize = 0;
    const SPIRIT: usize = 1;
    const BEAR: usize = 2;

    /// Four seats; seat 0 has a creature that sees cards leave its graveyard, and three there.
    fn game() -> (Game, ObjId, [ObjId; 3]) {
        let mut spirit = CardDef::creature("Spirit", "{2}{R}", 2, 2, Keywords::NONE);
        spirit.triggers.push(Trigger {
            when: When::W4cCopy2(W4cCopy2When::CardsLeftYourGraveyard),
            ability: Ability::new(vec![], vec![]),
        });
        let defs = Arc::new(vec![
            CardDef::basic_land("Plains", crate::Color::White),
            spirit,
            CardDef::creature("Bear", "{1}{W}", 2, 2, Keywords::NONE),
        ]);
        let deck = [PLAINS; 40];
        let decks: Vec<&[usize]> = vec![&deck; 4];
        let cmd: Vec<&[usize]> = vec![&[BEAR]; 4];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 1, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        let spirit = g.add_card(0, SPIRIT, Zone::Battlefield);
        let cards = [0; 3].map(|p| g.add_card(p, BEAR, Zone::Graveyard));
        (g, spirit, cards)
    }

    fn groups(g: &mut Game) -> Vec<usize> {
        g.triggered.clear();
        g.w4copy2_flush_left();
        let of = |t: &StackItem| {
            g.w4copy2
                .groups
                .iter()
                .find(|e| e.0 == t.amount)
                .map(|e| e.1.len())
        };
        g.triggered.iter().filter_map(of).collect()
    }

    #[test]
    fn cards_that_leave_by_one_kind_of_effect_are_one_event() {
        let (mut g, _, [a, b, c]) = game();
        for (card, e) in [
            (a, Effect::Proliferate),
            (b, Effect::Proliferate),
            (c, Effect::ShuffleSourceFromGraveyardIntoLibrary),
        ] {
            g.w4copy2_next_effect(e);
            g.move_to(card, Zone::Hand);
        }
        assert_eq!(groups(&mut g), [2, 1]);
        assert!(groups(&mut g).is_empty());
        // The effects of a lane: by their own kind.
        let become_of = |n| Effect::LaneW4cCopy2(W4cCopy2Effect::RevealAndBecome(n));
        let (mut g, _, [a, b, c]) = game();
        let lands = Effect::LaneW4cCopy2(W4cCopy2Effect::LandsBecome(0));
        for (card, e) in [(a, become_of(0)), (b, become_of(1)), (c, lands)] {
            g.w4copy2_next_effect(e);
            g.move_to(card, Zone::Hand);
        }
        assert_eq!(groups(&mut g), [2, 1]);
    }

    #[test]
    fn a_permanent_sees_cards_leave_only_while_its_there() {
        let (mut g, spirit, [a, b, _]) = game();
        g.move_to(a, Zone::Exile);
        g.move_to(spirit, Zone::Graveyard); // it saw that
        g.move_to(b, Zone::Exile); // not this
        assert_eq!(groups(&mut g), [1]);
        // Leaving the graveyard itself, it doesn't see that or what leaves with it.
        let (mut g, spirit, [a, _, _]) = game();
        g.move_to(spirit, Zone::Graveyard);
        g.move_to(spirit, Zone::Battlefield);
        g.move_to(a, Zone::Hand);
        assert!(groups(&mut g).is_empty());
        let theirs = g.add_card(2, BEAR, Zone::Graveyard);
        g.move_to(theirs, Zone::Exile);
        assert!(groups(&mut g).is_empty());
    }
}
