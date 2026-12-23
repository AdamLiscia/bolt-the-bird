//! Cards push 4, core lane counters2: which counters were put where, and by whom.
//!
//! While a card using this lane is in the game (`W4cCounters2State::on`), every permanent's counters
//! are compared with what they were when last looked at. A look happens where counters are reported
//! (`Game::counters_placed`, `Game::counter_put_on`), before each action, after each effect and before
//! state-based actions, so the difference is what one effect put. That gives:
//!
//! - "Whenever [a player] puts one or more counters on a creature" ([`W4cCounters2When`]) with the
//!   kinds and the number, one trigger for each creature, player and event (CR 603.2c, 122.6);
//! - "that many plus one charge counters are put on it instead" (Optimization Annex), added before
//!   anything reads the number. `CardDef`s name the kind `Object::kind_counters` counts
//!   ([`W4cCounters2Ext::own_kind`]), read from the card's own text.
//!
//! Also here: named kinds the engine has no field for (feather, contested), counters that stay as
//! their card changes zones, monstrosity with a number, and the cards' smaller effects. Choices are
//! `Decision::LpPbAsk` with `LpPbWhy::W4cCounters2`. A game without such a card runs as before.

use super::*;
use crate::effect::{W3cHCount, W3cHKinds};

/// The first of the named kinds kept in [`W4cCounters2State::named`], after the keyword counters'
/// codes (32 + their place in `Keywords::ALL`, `game/w3c_h.rs`).
pub const W4C_COUNTERS2_NAMED: u8 = 90;
/// A feather counter (Aven Mimeomancer).
pub const W4C_COUNTERS2_FEATHER: u8 = 90;
/// A contested counter (Turf War).
pub const W4C_COUNTERS2_CONTESTED: u8 = 91;
/// A bribery counter (Gwafa Hazid, Profiteer).
pub const W4C_COUNTERS2_BRIBERY: u8 = 92;

/// `game/w3c_h.rs`'s codes past `Game::counter_kinds_on`'s.
const FINALITY: u8 = 20;
const DECAYED: u8 = 21;
const CORPSE: u8 = 22;
const KEYWORD: u8 = 32;
const OWN: u8 = 9;

/// A card's static text in this lane, and the name of its own kind of counter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCounters2Ext {
    /// Turns the lane's hooks on; every card using the lane sets it.
    pub on: bool,
    /// The kind `Object::kind_counters` counts on this card ("charge", "page"), as its own text
    /// names it; empty if it names none. Set for every card as it's loaded.
    pub own_kind: String,
    /// "If one or more charge counters would be put on an artifact you control, that many plus one
    /// charge counters are put on it instead."
    pub charge_plus_one: bool,
    /// "Counters remain on this as it moves to any zone other than a player's hand or library."
    pub counters_remain: bool,
    /// "As long as this creature is monstrous, it has [keywords]."
    pub while_monstrous: Option<Keywords>,
}

/// This lane's triggers. But for the last, `StackItem::extra` is the creature and the amount the
/// place in [`W4cCounters2State::events`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters2When {
    /// "Whenever you put one or more counters on another creature", `unless` it's one of these.
    YouPutOnAnotherCreature { unless: Option<&'static str> },
    /// "Whenever you put one or more counters on a creature you don't control".
    YouPutOnCreatureYouDontControl,
    /// "Whenever an opponent puts one or more counters on a creature they control".
    OpponentPutsOnTheirCreature,
    /// "Whenever one or more +1/+1 counters are put on another creature you control".
    PlusPutOnYourOtherCreature,
    /// "Whenever [you put] one or more [kind] counters [are put] on a creature", or (`for_each`) once
    /// for each: "whenever a [kind] counter is put on a creature".
    KindPutOnCreature { kind: u8, by_you: bool, for_each: bool },
    /// "Whenever a creature deals combat damage to a player, if that player controls one or more
    /// lands with [this kind of] counters on them".
    CreatureHitsPlayerWithMarkedLand(u8),
}

/// This lane's effects (`Effect::LaneW4cCounters2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters2Effect {
    /// "If it's not [`unless`], you may put the same number and kind of counters on this."
    MayPutSameOnSource { unless: Option<&'static str> },
    /// "They put the same number and kind of counters on this."
    TheyPutSameOnSource,
    /// "Tap that creature and goad it. It gains trample until your next turn."
    TapGoadTrampleThatCreature,
    /// "Put a [kind] counter on a creature you control", chosen now.
    PutOnYourCreature(W3cHKinds),
    /// "For each non-Saga permanent, choose a counter on it. You may put an additional counter of
    /// that kind on that permanent."
    MayPutAnotherOnEachNonSaga,
    /// "Put a +1/+1 counter on each creature that convoked it."
    PlusOnEachConvoker,
    /// "Monstrosity N." (CR 701.37)
    Monstrosity(u8),
    /// "It deals damage to each opponent equal to the number of cards in that player's hand."
    DamageOpponentsPerCardInHand,
    /// "Until end of turn, it gains 'Whenever this creature deals combat damage to a player, ...'":
    /// the source's trigger number `trigger`, about that creature.
    GrantHitTrigger { slot: u8, trigger: usize },
    /// "Remove a [kind] counter from it. If you do, `then`."
    RemoveFromThatCreatureThen {
        kind: W3cHKinds,
        then: &'static [Effect],
    },
    /// "Put a feather counter on it. If you do, it has base power and toughness 3/1 and has flying
    /// for as long as it has a feather counter on it."
    Feather { slot: u8 },
    /// "That creature's controller gains control of one of those lands of their choice and untaps
    /// it."
    TakeMarkedLand(u8),
    /// Create that many tapped `def` tokens.
    TokensTapped { def: usize, count: W3cHCount },
}

/// What `LpPbWhy::W4cCounters2` asks, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters2Ask {
    /// `Yes`: put the same counters on `source`; `No`: don't.
    PutSame,
    /// `Pick` the creature you control that gets the counter.
    PutOnYourCreature,
    /// `Mode(kind)`: put another counter of that kind on `source`; `No`: put none on it.
    AnotherCounter,
    /// `Pick` the land you gain control of.
    TakeLand,
}

/// A question of this lane in progress.
#[derive(Clone, Debug)]
pub enum W4cCounters2Pick {
    /// `Yes` puts this event's counters on the permanent.
    Same {
        player: PlayerId,
        on: ObjId,
        event: usize,
    },
    PutOn {
        player: PlayerId,
        src: ObjId,
        kind: u8,
        from: Vec<ObjId>,
    },
    /// The first of `left` is asked about now.
    Another {
        player: PlayerId,
        left: Vec<ObjId>,
        chosen: Vec<(ObjId, u8)>,
    },
    Land {
        player: PlayerId,
        src: ObjId,
        from: Vec<ObjId>,
    },
}

/// The counters on an object. +1/+1 and -1/-1 counters are one signed number, as `Object` keeps them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct W4cCounters2On {
    net: i32,
    /// (kind, how many) of every other kind it has.
    rest: Vec<(u8, i32)>,
}

impl W4cCounters2On {
    fn count(&self, k: u8) -> i32 {
        self.rest.iter().find(|e| e.0 == k).map_or(0, |e| e.1)
    }
}

/// One player put counters on one creature, or (`player`) a creature dealt a player combat damage.
#[derive(Clone, Debug)]
pub struct W4cCounters2Event {
    pub id: ObjId,
    pub zcc: u32,
    /// Who put them; for combat damage, the creature's controller then.
    pub by: PlayerId,
    /// (kind, how many), after every replacement.
    pub kinds: Vec<(u8, i32)>,
    /// The player dealt combat damage.
    pub player: PlayerId,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCounters2State {
    /// A card using this lane was added to the game.
    pub on: bool,
    /// The counters being reported pay a cost: Doubling Season doesn't double Optimization Annex's.
    pub paying: bool,
    /// Every permanent's counters at the last look: (object, zone-change count, counters). Phased-out
    /// permanents keep theirs.
    seen: Vec<(ObjId, u32, W4cCounters2On)>,
    /// Counters put on creatures by what's happening now, one entry for each creature and player.
    put: Vec<W4cCounters2Event>,
    /// The events the triggers waiting or on the stack are about.
    pub events: Vec<W4cCounters2Event>,
    pub pick: Option<W4cCounters2Pick>,
    /// Counters of kinds with no field of their own: (object, zone-change count, kind, how many).
    named: Vec<(ObjId, u32, u8, i32)>,
    /// What `kind_counters` counts on an object whose own text names no kind: (object, zone-change
    /// count, name).
    kind_names: Vec<(ObjId, u32, String)>,
    /// Permanents whose charge counters being put now have Optimization Annex's in them already.
    annexed: Vec<ObjId>,
    /// Creatures with Aven Mimeomancer's effect.
    feathered: Vec<(ObjId, u32)>,
    /// Objects off the battlefield that kept their counters (Me, the Immortal).
    kept: Vec<ObjId>,
    /// `GrantHitTrigger`s: (creature, its zone-change count, source, trigger number, turn).
    granted: Vec<(ObjId, u32, ObjId, usize, u32)>,
}

/// The kind of counter a card's text names that the engine keeps no field for, "" if none: the word
/// before the first "counter(s)" that's neither a kind kept elsewhere nor part of a phrase like "that
/// many counters". Reminder text counts (a Spacecraft names charge counters only there).
pub fn w4c_counters2_own_kind(text: &str) -> String {
    /// Words before "counter" that name no kind, then the kinds with a place of their own.
    const NOT_NAMES: &str = "a an the that this those these of more all other another each any many no \
        additional extra such kind number and or may to on with by put remove move get gets it its \
        their your x one two three four five six seven eight nine ten twelve twenty \
        stun incubation soul revival fellowship bait quest slime time shield loyalty lore defense \
        finality decayed corpse feather contested bribery poison energy experience rad \
        flying strike deathtouch decay haste hexproof indestructible lifelink menace reach shadow \
        trample vigilance exalted";
    let text = text.to_lowercase();
    let words: Vec<&str> = text.split_whitespace().collect();
    words
        .windows(2)
        .filter(|w| {
            matches!(
                w[1].trim_end_matches(|c: char| !c.is_alphabetic()),
                "counter" | "counters"
            )
        })
        // A comma or full stop before "counter" is another clause ("..., counter target spell").
        .map(|w| w[0].trim_start_matches(|c: char| !c.is_alphabetic()))
        .find(|w| {
            !w.is_empty()
                && w.chars().all(|c| c.is_alphabetic() || c == '-')
                && !NOT_NAMES.split_whitespace().any(|n| n == *w)
        })
        .unwrap_or_default()
        .to_string()
}

/// What Aven Mimeomancer's effect does to base power and toughness.
fn feather_change(zcc: u32) -> TypeChange {
    TypeChange {
        zcc,
        turn: u32::MAX,
        base_pt: Some((3, 1)),
        ..TypeChange::default()
    }
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses it (`Game::note_def_gates`).
    pub(super) fn w4c_counters2_note(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &crate::card::CardDef| {
            f.lp_pb.w4c_counters2.on || f.triggers.iter().any(|t| matches!(t.when, When::W4cCounters2(_)))
        };
        if !std::iter::once(d).chain(d.back.as_deref()).any(has) {
            return;
        }
        if d.gr_pc.remembers_convokers {
            self.w3cf.on = true; // `w3cf_note_convokers` keeps which creatures they were
        }
        if !self.w4cc2.on {
            self.w4cc2.on = true;
            // What's already there wasn't put now.
            for x in self.battlefield.clone() {
                let entry = (x, self.obj(x).zcc, self.w4c_counters2_read(x));
                self.w4cc2.seen.push(entry);
            }
        }
    }

    // ---- the counters on an object ----

    /// Every counter on `id`, whatever zone it's in, straight from its fields.
    fn w4c_counters2_read(&self, id: ObjId) -> W4cCounters2On {
        let o = self.obj(id);
        let mut rest: Vec<(u8, i32)> = [
            (2, o.stun),
            (3, o.incubation),
            (4, o.soul),
            (5, o.revival),
            (6, o.fellowship),
            (7, o.bait),
            (8, o.quest),
            (OWN, o.kind_counters),
            (10, o.slime),
            (11, i32::from(o.time_counters)),
            (12, i32::from(o.shield_counters)),
            (13, o.loyalty),
            (14, i32::from(o.lore)),
            (FINALITY, i32::from(o.finality)),
            (DECAYED, i32::from(o.decayed)),
            (CORPSE, i32::from(o.corpse_counter)),
        ]
        .into_iter()
        .filter(|e| e.1 > 0)
        .collect();
        if o.keyword_counters != Keywords::NONE {
            for (i, (k, _)) in Keywords::ALL.iter().enumerate() {
                if o.keyword_counters.has(*k) {
                    rest.push((KEYWORD + i as u8, 1));
                }
            }
        }
        let named = self.w4cc2.named.iter();
        rest.extend(
            named
                .filter(|e| e.0 == id && e.1 == o.zcc && e.3 > 0)
                .map(|e| (e.2, e.3)),
        );
        W4cCounters2On {
            net: o.counters,
            rest,
        }
    }

    /// Puts exactly these counters on `id`, which has just become a new object.
    fn w4c_counters2_write(&mut self, id: ObjId, on: &W4cCounters2On) {
        let o = self.obj_mut(id);
        let zcc = o.zcc;
        o.counters = on.net;
        for &(k, n) in &on.rest {
            let small = n.clamp(0, 255) as u8;
            match k {
                2 => o.stun = n,
                3 => o.incubation = n,
                4 => o.soul = n,
                5 => o.revival = n,
                6 => o.fellowship = n,
                7 => o.bait = n,
                8 => o.quest = n,
                OWN => o.kind_counters = n,
                10 => o.slime = n,
                11 => o.time_counters = small,
                12 => o.shield_counters = small,
                13 => o.loyalty = n,
                14 => o.lore = small,
                FINALITY => o.finality = true,
                DECAYED => o.decayed = true,
                CORPSE => o.corpse_counter = true,
                _ => {
                    if let Some((w, _)) = Keywords::ALL.get(k.wrapping_sub(KEYWORD) as usize) {
                        o.keyword_counters = o.keyword_counters.with(*w);
                    }
                }
            }
        }
        for &(k, n) in on.rest.iter().filter(|e| e.0 >= W4C_COUNTERS2_NAMED) {
            self.w4cc2.named.push((id, zcc, k, n));
        }
    }

    /// How many counters of the named kind `k` are on `id`.
    pub fn w4c_counters2_named(&self, id: ObjId, k: u8) -> i32 {
        let zcc = self.obj(id).zcc;
        self.w4cc2
            .named
            .iter()
            .find(|e| (e.0, e.1, e.2) == (id, zcc, k))
            .map_or(0, |e| e.3)
    }

    /// The named kinds on `id`, for `Game::counter_kinds_on`.
    pub(super) fn w4c_counters2_named_kinds(&self, id: ObjId) -> Vec<u8> {
        let zcc = self.obj(id).zcc;
        self.w4cc2
            .named
            .iter()
            .filter(|e| e.0 == id && e.1 == zcc && e.3 > 0)
            .map(|e| e.2)
            .collect()
    }

    /// `n` more (or, negative, fewer) counters of the named kind `k` on `id`.
    pub(super) fn w4c_counters2_add_named(&mut self, id: ObjId, k: u8, n: i32) {
        let zcc = self.obj(id).zcc;
        let i = self
            .w4cc2
            .named
            .iter()
            .position(|e| (e.0, e.1, e.2) == (id, zcc, k));
        match i {
            Some(i) => self.w4cc2.named[i].3 += n,
            None => self.w4cc2.named.push((id, zcc, k, n)),
        }
        if k == W4C_COUNTERS2_FEATHER && self.w4c_counters2_named(id, k) <= 0 {
            // "For as long as it has a feather counter on it."
            self.w4cc2.feathered.retain(|e| *e != (id, zcc));
            self.obj_mut(id)
                .type_changes
                .retain(|c| *c != feather_change(zcc));
        }
        let live: Vec<bool> = self
            .w4cc2
            .named
            .iter()
            .map(|e| e.3 > 0 && self.obj(e.0).zcc == e.1)
            .collect();
        let mut i = 0;
        self.w4cc2.named.retain(|_| {
            i += 1;
            live[i - 1]
        });
    }

    /// One counter of the named kind `k` off `id`; false if it has none.
    pub(super) fn w4c_counters2_take_named(&mut self, id: ObjId, k: u8) -> bool {
        if self.w4c_counters2_named(id, k) <= 0 {
            return false;
        }
        self.w4c_counters2_removed(id, k, 1);
        self.w4c_counters2_add_named(id, k, -1);
        true
    }

    /// "Remove all counters from it": the named kinds too.
    pub(super) fn w4c_counters2_clear_named(&mut self, id: ObjId) {
        for k in self.w4c_counters2_named_kinds(id) {
            let n = self.w4c_counters2_named(id, k);
            self.w4c_counters2_removed(id, k, n);
            self.w4c_counters2_add_named(id, k, -n);
        }
    }

    // ---- what was put ----

    /// `n` counters of kind `k` came off `id`: nothing was put.
    pub(super) fn w4c_counters2_removed(&mut self, id: ObjId, k: u8, n: i32) {
        let zcc = self.obj(id).zcc;
        let seen = self.w4cc2.seen.iter_mut().find(|s| s.0 == id && s.1 == zcc);
        if let Some((_, _, on)) = seen {
            match k {
                0 => on.net -= n,
                1 => on.net += n,
                _ => {
                    for e in on.rest.iter_mut().filter(|e| e.0 == k) {
                        e.1 -= n;
                    }
                    on.rest.retain(|e| e.1 > 0);
                }
            }
        }
    }

    /// Another counter of a kind an object holds only once (a keyword counter it already had) was
    /// put on `id`: the counters it has can't show it.
    pub(super) fn w4c_counters2_put_again(&mut self, p: PlayerId, id: ObjId, k: u8, n: i32) {
        if (FINALITY..W4C_COUNTERS2_NAMED).contains(&k) && self.w4c_counters2_read(id).count(k) > 0 {
            self.w4c_counters2_record(p, id, &[(k, n)]);
        }
    }

    /// `by` is about to put `n` -1/-1 counters on `id` in a way that reports nothing, or only a total
    /// over several creatures: they can cancel +1/+1 counters, so the numbers alone don't show it.
    pub(super) fn w4c_counters2_minus(&mut self, by: PlayerId, id: ObjId, n: i32) {
        if n <= 0 {
            return;
        }
        self.w4c_counters2_look(None, None, None); // what came before
        let zcc = self.obj(id).zcc;
        let seen = self.w4cc2.seen.iter_mut().find(|s| s.0 == id && s.1 == zcc);
        if let Some((_, _, on)) = seen {
            on.net -= n;
            self.w4c_counters2_record(by, id, &[(1, n)]);
        }
    }

    fn w4c_counters2_record(&mut self, by: PlayerId, id: ObjId, kinds: &[(u8, i32)]) {
        if !self.types_of(id).creature {
            return;
        }
        let zcc = self.obj(id).zcc;
        let i = self
            .w4cc2
            .put
            .iter()
            .position(|e| (e.id, e.zcc, e.by) == (id, zcc, by));
        let i = i.unwrap_or_else(|| {
            self.w4cc2.put.push(W4cCounters2Event {
                id,
                zcc,
                by,
                kinds: Vec::new(),
                player: by,
            });
            self.w4cc2.put.len() - 1
        });
        let e = &mut self.w4cc2.put[i];
        for &(k, n) in kinds {
            match e.kinds.iter_mut().find(|x| x.0 == k) {
                Some(x) => x.1 += n,
                None => e.kinds.push((k, n)),
            }
        }
    }

    /// `n` counters were just put on one permanent or player (`Game::counters_placed`), by
    /// `fallback` if nothing is resolving. Returns how many more Optimization Annex added.
    pub(super) fn w4c_counters2_placed(&mut self, fallback: PlayerId, n: i32) -> i32 {
        self.w4c_counters2_look(Some(fallback), Some(n), None)
    }

    /// Counters were just put on the creature `id` (`Game::counter_put_on`).
    pub(super) fn w4c_counters2_put_on(&mut self, id: ObjId) {
        let by = self.obj(id).controller;
        self.w4c_counters2_look(Some(by), None, Some(id));
        if !self.w4cc2.put.iter().any(|e| e.id == id) {
            // A keyword counter it already had, put by another lane's effect.
            self.w4c_counters2_record(self.counter_putter(by), id, &[]);
        }
    }

    /// Compares every permanent's counters with the last look and records what was put.
    ///
    /// More of a kind means that many were put. +1/+1 and -1/-1 counters are one number, so a change
    /// toward zero may be either a removal or the other kind being put: it's a put if the creature
    /// is `about`, if it just entered, or if it's the only change that explains the `told` counters.
    pub(super) fn w4c_counters2_look(
        &mut self,
        fallback: Option<PlayerId>,
        told: Option<i32>,
        about: Option<ObjId>,
    ) -> i32 {
        let putter = self.resolving.as_ref().map(|r| r.item.controller).or(fallback);
        let mut extra = 0;
        let mut found = 0;
        let mut unclear: Vec<(ObjId, i32)> = Vec::new();
        for x in self.battlefield.clone() {
            let zcc = self.obj(x).zcc;
            let mut now = self.w4c_counters2_read(x);
            let i = self.w4cc2.seen.iter().position(|s| s.0 == x);
            let old = match i {
                Some(i) if self.w4cc2.seen[i].1 == zcc => {
                    if self.w4cc2.seen[i].2 == now {
                        continue;
                    }
                    Some(self.w4cc2.seen[i].2.clone())
                }
                _ => None, // it just entered: with no counters, then these put on it (CR 122.6)
            };
            let sure = old.is_none() || about == Some(x);
            let old = old.unwrap_or_default();
            let controller = self.obj(x).controller;
            let by = match putter {
                Some(p) if i.is_some_and(|i| self.w4cc2.seen[i].1 == zcc) => p,
                _ => controller,
            };
            let mut put: Vec<(u8, i32)> = Vec::new();
            let d = now.net - old.net;
            let (plus, minus) = if sure {
                (d.max(0), (-d).max(0))
            } else {
                (
                    (now.net.max(0) - old.net.max(0)).max(0),
                    (old.net.min(0) - now.net.min(0)).max(0),
                )
            };
            // Across zero (three -1/-1 counters put on a creature with a +1/+1 counter).
            let (plus, minus) = if told == Some(d.abs()) && plus + minus > 0 {
                (d.max(0), (-d).max(0))
            } else {
                (plus, minus)
            };
            if plus > 0 {
                put.push((0, plus));
            }
            if minus > 0 {
                put.push((1, minus));
            }
            if plus == 0 && minus == 0 && d != 0 {
                unclear.push((x, d));
            }
            for &(k, n) in &now.rest {
                if n > old.count(k) {
                    put.push((k, n - old.count(k)));
                }
            }
            if let Some(own) = put.iter_mut().find(|e| e.0 == OWN) {
                let more = self.w4c_counters2_annex(x, by);
                if more > 0 {
                    self.obj_mut(x).kind_counters += more;
                    own.1 += more;
                    extra += more;
                    now = self.w4c_counters2_read(x);
                }
            }
            let entry = (x, zcc, now);
            match i {
                Some(i) => self.w4cc2.seen[i] = entry,
                None => self.w4cc2.seen.push(entry),
            }
            if !put.is_empty() {
                found += put.iter().map(|e| e.1).sum::<i32>();
                self.w4c_counters2_record(by, x, &put);
            }
        }
        if let (Some(n), 0) = (told, found) {
            if let Some(&(x, d)) = unclear.iter().find(|e| e.1.abs() == n) {
                let by = putter.unwrap_or(self.obj(x).controller);
                self.w4c_counters2_record(by, x, &[(if d > 0 { 0 } else { 1 }, n)]);
            }
        }
        extra
    }

    /// How many more charge counters Optimization Annex puts with those just put on `x`. "Plus one"
    /// comes before the doublers, then Vorinclex, as `Game::plus_counter_replacements` orders them.
    fn w4c_counters2_annex(&mut self, x: ObjId, by: PlayerId) -> i32 {
        if let Some(i) = self.w4cc2.annexed.iter().position(|&a| a == x) {
            self.w4cc2.annexed.swap_remove(i);
            return 0; // `w4c_counters2_own_puts` counted them
        }
        let annexes = self.w4c_counters2_annexes(x);
        if self.w4cc2.paying {
            self.vorinclex_scale(by, annexes)
        } else {
            self.w4c_doublers_doubled(by, x, annexes)
        }
    }

    /// How many of `x`'s own kind of counter `by` puts on it instead of `n`: Optimization Annex's "plus
    /// one" first, then the doublers (not for a cost), then Vorinclex, all as one event, so that a halving rounds down once.
    pub(super) fn w4c_counters2_own_puts(&mut self, by: PlayerId, x: ObjId, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        let more = self.w4c_counters2_annexes(x);
        let put = if self.w4cc2.paying {
            self.w4c_doublers_cost_puts(by, x, n + more)
        } else {
            self.w4c_doublers_effect_puts(by, x, n + more)
        };
        if more > 0 && put > 0 {
            self.w4cc2.annexed.push(x);
        }
        put
    }

    /// How many Optimization Annexes add one to the charge counters put on `x`.
    fn w4c_counters2_annexes(&mut self, x: ObjId) -> i32 {
        let controller = self.obj(x).controller;
        let annexes = self
            .permanents(controller)
            .filter(|&a| self.def_of(a).lp_pb.w4c_counters2.charge_plus_one && !self.lost_abilities(a))
            .count() as i32;
        if annexes == 0 || !self.types_of(x).artifact || self.w4c_counters2_kind_name(x) != "charge" {
            return 0;
        }
        annexes
    }

    /// The name of what `kind_counters` counts on `x`: its own kind; else what the source of the
    /// effect that put the first ones calls them (Coretapper).
    fn w4c_counters2_kind_name(&mut self, x: ObjId) -> String {
        let own = &self.def_of(x).lp_pb.w4c_counters2.own_kind;
        if !own.is_empty() {
            return own.clone();
        }
        let zcc = self.obj(x).zcc;
        let known = self.w4cc2.kind_names.iter().find(|e| e.0 == x && e.1 == zcc);
        if let Some(e) = known {
            return e.2.clone();
        }
        let name = self.resolving.as_ref().map(|r| r.item.source).map(|s| {
            let ext = &self.def_of(s).lp_pb.w4c_counters2;
            ext.own_kind.clone()
        });
        let name = name.unwrap_or_default();
        if !name.is_empty() {
            self.w4cc2.kind_names.retain(|e| e.0 != x);
            self.w4cc2.kind_names.push((x, zcc, name.clone()));
        }
        name
    }

    /// An effect is over, or state-based actions are about to be checked: what was put since is one
    /// event for each creature and player, and "whenever" abilities trigger.
    pub(super) fn w4c_counters2_settle(&mut self) {
        self.w4c_counters2_look(None, None, None);
        self.w4cc2.annexed.clear();
        if self.w4cc2.put.is_empty() {
            return;
        }
        self.w4c_counters2_forget();
        for e in std::mem::take(&mut self.w4cc2.put) {
            let theirs = self.obj(e.id).controller;
            let mut hits: Vec<(ObjId, usize)> = Vec::new();
            for w in self.battlefield.clone() {
                if self.lost_abilities(w) {
                    continue;
                }
                let me = self.obj(w).controller;
                for (n, t) in self.def_of(w).triggers.iter().enumerate() {
                    let When::W4cCounters2(when) = t.when else {
                        continue;
                    };
                    let times: i32 = match when {
                        W4cCounters2When::KindPutOnCreature {
                            kind, for_each: true, ..
                        } => e.kinds.iter().filter(|k| k.0 == kind).map(|k| k.1).sum(),
                        _ => 1,
                    };
                    let hit = match when {
                        W4cCounters2When::KindPutOnCreature { kind, by_you, .. } => {
                            (e.by == me || !by_you) && e.kinds.iter().any(|k| k.0 == kind)
                        }
                        W4cCounters2When::YouPutOnAnotherCreature { unless } => {
                            e.by == me && w != e.id && !unless.is_some_and(|s| self.has_subtype(e.id, s))
                        }
                        W4cCounters2When::YouPutOnCreatureYouDontControl => e.by == me && theirs != me,
                        W4cCounters2When::OpponentPutsOnTheirCreature => e.by != me && theirs == e.by,
                        W4cCounters2When::PlusPutOnYourOtherCreature => {
                            theirs == me && w != e.id && e.kinds.iter().any(|k| k.0 == 0)
                        }
                        W4cCounters2When::CreatureHitsPlayerWithMarkedLand(_) => false,
                    };
                    if hit {
                        hits.extend((0..times).map(|_| (w, n)));
                    }
                }
            }
            self.w4c_counters2_trigger(e, &hits);
        }
    }

    /// Nothing is waiting or on the stack that could still read the old events.
    fn w4c_counters2_forget(&mut self) {
        if self.triggered.is_empty() && self.items.is_empty() && self.resolving.is_none() {
            self.w4cc2.events.clear();
        }
    }

    /// The abilities `hits` (source, trigger number) trigger about `e`.
    fn w4c_counters2_trigger(&mut self, e: W4cCounters2Event, hits: &[(ObjId, usize)]) {
        if hits.is_empty() {
            return;
        }
        let at = self.w4cc2.events.len() as i32;
        for &(w, n) in hits {
            let p = self.obj(w).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(e.id),
                amount: at,
                ..Game::casting(w, p)
            });
        }
        self.w4cc2.events.push(e);
    }

    /// `w4c_counters2_kind_name` as far as it's known, for other lanes.
    pub(super) fn w4c_counters2_label(&self, x: ObjId) -> String {
        let own = &self.def_of(x).lp_pb.w4c_counters2.own_kind;
        let zcc = self.obj(x).zcc;
        let given = self.w4cc2.kind_names.iter().find(|e| e.0 == x && e.1 == zcc);
        match given {
            Some(e) if own.is_empty() => e.2.clone(),
            _ => own.clone(),
        }
    }

    /// Names what `kind_counters` counts wherever counters were just put and no name is known yet
    /// (lane fill9 tells kinds apart by name).
    pub(super) fn w4c_counters2_note_names(&mut self) {
        let named = std::mem::take(&mut self.w4cc2.kind_names);
        let still = |e: &(ObjId, u32, String)| self.obj(e.0).zcc == e.1 && self.obj(e.0).kind_counters > 0;
        self.w4cc2.kind_names = named.into_iter().filter(still).collect();
        for x in self.battlefield.clone() {
            if self.obj(x).kind_counters > 0 {
                self.w4c_counters2_kind_name(x);
            }
        }
    }

    /// The first counters `kind_counters` will count on `x` are called `name`.
    pub(super) fn w4c_counters2_give_name(&mut self, x: ObjId, name: &str) {
        let zcc = self.obj(x).zcc;
        self.w4cc2.kind_names.retain(|e| e.0 != x);
        self.w4cc2.kind_names.push((x, zcc, name.to_string()));
    }

    /// Each creature in `hits` dealt that much combat damage to a player.
    pub(super) fn w4c_counters2_hits(&mut self, hits: &[(ObjId, i32)]) {
        self.w4c_counters2_forget();
        let turn = self.turn;
        for &(a, amount) in hits {
            if amount <= 0 {
                continue;
            }
            let (zcc, by, q) = (self.obj(a).zcc, self.obj(a).controller, self.defending_player(a));
            for (c, z, src, n, t) in self.w4cc2.granted.clone() {
                if (c, z, t) == (a, zcc, turn) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(a),
                        amount: zcc as i32,
                        ..Game::casting(src, by)
                    });
                }
            }
            let mut found: Vec<(ObjId, usize)> = Vec::new();
            for w in self.battlefield.clone() {
                if self.lost_abilities(w) {
                    continue;
                }
                for (n, t) in self.def_of(w).triggers.iter().enumerate() {
                    if let When::W4cCounters2(W4cCounters2When::CreatureHitsPlayerWithMarkedLand(k)) = t.when
                    {
                        if !self.w4c_counters2_marked_lands(q, k).is_empty() {
                            found.push((w, n));
                        }
                    }
                }
            }
            let e = W4cCounters2Event {
                id: a,
                zcc,
                by,
                kinds: Vec::new(),
                player: q,
            };
            self.w4c_counters2_trigger(e, &found);
        }
    }

    /// The lands `q` controls with a counter of the named kind `k`.
    fn w4c_counters2_marked_lands(&self, q: PlayerId, k: u8) -> Vec<ObjId> {
        self.permanents(q)
            .filter(|&x| self.types_of(x).land && self.w4c_counters2_named(x, k) > 0)
            .collect()
    }

    // ---- changing zones ----

    /// `id` is about to move to `to`: the counters that stay on it.
    pub(super) fn w4c_counters2_moving(&self, id: ObjId, to: Zone) -> Option<W4cCounters2On> {
        let stays = self.def_of(id).lp_pb.w4c_counters2.counters_remain
            && !matches!(to, Zone::Hand | Zone::Library)
            && !(self.obj(id).zone == Zone::Battlefield && self.lost_abilities(id));
        stays.then(|| self.w4c_counters2_read(id))
    }

    /// `id` moved from a zone off the battlefield it had kept counters in: it's a new object without
    /// them (CR 122.2). `Game::move_to` itself clears most kinds only as a permanent leaves.
    pub(super) fn w4c_counters2_drop_old(&mut self, id: ObjId) {
        let Some(i) = self.w4cc2.kept.iter().position(|&x| x == id) else {
            return;
        };
        self.w4cc2.kept.swap_remove(i);
        let o = self.obj_mut(id);
        o.counters = 0;
        o.stun = 0;
        o.incubation = 0;
        o.soul = 0;
        o.revival = 0;
        o.fellowship = 0;
        o.bait = 0;
        o.quest = 0;
        o.kind_counters = 0;
        o.slime = 0;
        o.time_counters = 0;
        o.shield_counters = 0;
        o.loyalty = 0;
        o.lore = 0;
        o.finality = false;
        o.decayed = false;
        o.corpse_counter = false;
        o.keyword_counters = Keywords::NONE;
    }

    /// `id` moved, keeping `on`. They stay: none is put.
    pub(super) fn w4c_counters2_moved(&mut self, id: ObjId, on: W4cCounters2On) {
        if self.obj(id).zone != Zone::Battlefield {
            self.w4cc2.kept.push(id);
        }
        self.w4c_counters2_write(id, &on);
        let zcc = self.obj(id).zcc;
        self.w4cc2.seen.retain(|s| s.0 != id);
        self.w4cc2.seen.push((id, zcc, on));
    }

    // ---- characteristics ----

    pub(super) fn w4c_counters2_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return k;
        }
        let key = (id, o.zcc);
        let k = if self.w4cc2.feathered.contains(&key) {
            k.with(Keywords::FLYING)
        } else {
            k
        };
        match self.def_of(id).lp_pb.w4c_counters2.while_monstrous {
            Some(w) if self.lph.monstrous.contains(&key) && !self.lost_abilities(id) => k.with(w),
            _ => k,
        }
    }

    // ---- effects ----

    /// The object an event of this lane is about, if it's still that object.
    fn w4c_counters2_still(&self, id: ObjId, zcc: u32) -> bool {
        self.obj(id).zone == Zone::Battlefield && self.obj(id).zcc == zcc
    }

    /// Whether the item's source is still the permanent whose ability this is (CR 400.7).
    fn w4c_counters2_source_here(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc)
    }

    /// `by` puts these counters on `id`, all at once.
    fn w4c_counters2_put_all(&mut self, by: PlayerId, id: ObjId, kinds: &[(u8, i32)]) {
        // The engine names the resolving ability's controller as the one putting counters.
        let mine = self.resolving.as_ref().map(|r| r.item.controller);
        if let Some(r) = self.resolving.as_mut() {
            r.item.controller = by;
        }
        for &(k, n) in kinds {
            self.w3ch_put(by, id, k, n);
        }
        if let (Some(r), Some(p)) = (self.resolving.as_mut(), mine) {
            r.item.controller = p;
        }
    }

    pub(super) fn w4c_counters2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCounters2Effect) {
        let (p, src) = (item.controller, item.source);
        let event = self.w4cc2.events.get(item.amount.max(0) as usize).cloned();
        match e {
            W4cCounters2Effect::MayPutSameOnSource { unless } => {
                let Some(ev) = event else {
                    return;
                };
                // "If it's not a Kree" is checked again (CR 603.4); one that left was none (it triggered).
                if self.w4c_counters2_still(ev.id, ev.zcc)
                    && unless.is_some_and(|s| self.has_subtype(ev.id, s))
                {
                    return;
                }
                if self.w4c_counters2_source_here(item) && !ev.kinds.is_empty() {
                    self.w4cc2.pick = Some(W4cCounters2Pick::Same {
                        player: p,
                        on: src,
                        event: item.amount.max(0) as usize,
                    });
                    self.w4c_counters2_ask();
                }
            }
            W4cCounters2Effect::TheyPutSameOnSource => {
                if let Some(ev) = event {
                    if self.w4c_counters2_source_here(item) && !self.has_left(ev.by) {
                        self.w4c_counters2_put_all(ev.by, src, &ev.kinds);
                    }
                }
            }
            W4cCounters2Effect::TapGoadTrampleThatCreature => {
                if let Some(ev) = event {
                    if self.w4c_counters2_still(ev.id, ev.zcc) {
                        self.become_tapped(ev.id);
                        let until = self.next_turn_of(p);
                        self.goaded.push((ev.id, ev.zcc, until, p));
                        self.until_your_next_turn
                            .push((ev.id, ev.zcc, Keywords::TRAMPLE, p));
                    }
                }
            }
            W4cCounters2Effect::PutOnYourCreature(kind) => {
                let Some(kind) = kind.code() else {
                    return;
                };
                let from: Vec<ObjId> = self.creatures(p).collect();
                match from[..] {
                    [] => {}
                    [x] => self.w3ch_put(p, x, kind, 1),
                    _ => {
                        self.w4cc2.pick = Some(W4cCounters2Pick::PutOn {
                            player: p,
                            src,
                            kind,
                            from,
                        });
                        self.w4c_counters2_ask();
                    }
                }
            }
            W4cCounters2Effect::MayPutAnotherOnEachNonSaga => {
                let left: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.has_subtype(x, "Saga") && !self.w3ch_counters(x).is_empty())
                    .collect();
                self.w4cc2.pick = Some(W4cCounters2Pick::Another {
                    player: p,
                    left,
                    chosen: Vec::new(),
                });
                self.w4c_counters2_next_permanent();
            }
            W4cCounters2Effect::PlusOnEachConvoker => {
                // It was the spell one zone change earlier (CR 400.7d).
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let spell = self
                    .w3cf
                    .convoked
                    .iter()
                    .rfind(|c| c.0 == src && c.1 + 1 == zcc)
                    .cloned();
                for (c, z) in spell.map_or(Vec::new(), |s| s.2) {
                    if self.w4c_counters2_still(c, z) {
                        self.add_counters(c, 1);
                    }
                }
            }
            W4cCounters2Effect::Monstrosity(n) => {
                if self.w4c_counters2_source_here(item) {
                    let item = StackItem { x: n, ..item.clone() };
                    let e = Effect::LaneLpH(crate::effect::LpHEffect::MonstrosityX);
                    self.run_effect(&item, legal, e);
                }
            }
            W4cCounters2Effect::DamageOpponentsPerCardInHand => {
                for q in self.opponents(p) {
                    let n = self.players[q].hand.len() as i32;
                    if n > 0 {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W4cCounters2Effect::GrantHitTrigger { slot, trigger } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let turn = self.turn;
                    self.w4cc2.granted.retain(|g| g.4 == turn);
                    self.w4cc2.granted.push((c, self.obj(c).zcc, src, trigger, turn));
                }
            }
            W4cCounters2Effect::RemoveFromThatCreatureThen { kind, then } => {
                if let (Some(c), Some(k)) = (item.extra, kind.code()) {
                    if self.w4c_counters2_still(c, item.amount as u32) && self.w3ch_remove(c, k, 1) > 0 {
                        if let Some(r) = self.resolving.as_mut() {
                            for e in then.iter().rev() {
                                r.remaining.push_front(*e);
                            }
                        }
                    }
                }
            }
            W4cCounters2Effect::Feather { slot } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let before = self.w4c_counters2_named(c, W4C_COUNTERS2_FEATHER);
                    self.w3ch_put(p, c, W4C_COUNTERS2_FEATHER, 1);
                    if self.w4c_counters2_named(c, W4C_COUNTERS2_FEATHER) > before {
                        let zcc = self.obj(c).zcc;
                        self.add_type_change(c, feather_change(zcc));
                        if !self.w4cc2.feathered.contains(&(c, zcc)) {
                            self.w4cc2.feathered.push((c, zcc));
                        }
                    }
                }
            }
            W4cCounters2Effect::TokensTapped { def, count } => {
                let n = self.w3ch_count(count, item, legal).clamp(0, 255) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::CreateTokensTapped { def, n });
                }
            }
            W4cCounters2Effect::TakeMarkedLand(kind) => {
                let Some(ev) = event else {
                    return;
                };
                let who = if self.w4c_counters2_still(ev.id, ev.zcc) {
                    self.obj(ev.id).controller
                } else {
                    ev.by
                };
                if self.has_left(who) {
                    return;
                }
                let from = self.w4c_counters2_marked_lands(ev.player, kind);
                match from[..] {
                    [] => {}
                    [x] => self.w4c_counters2_take(who, x),
                    _ => {
                        self.w4cc2.pick = Some(W4cCounters2Pick::Land {
                            player: who,
                            src,
                            from,
                        });
                        self.w4c_counters2_ask();
                    }
                }
            }
        }
    }

    /// `p` gains control of `x` for good and untaps it.
    fn w4c_counters2_take(&mut self, p: PlayerId, x: ObjId) {
        self.lppd_give_control(x, p); // over older control effects, and out of combat (game/lp_pd.rs)
        self.untap_by_effect(x);
    }

    // ---- the questions ----

    fn w4c_counters2_ask(&mut self) {
        let (player, source, ask) = match self.w4cc2.pick.as_ref() {
            Some(W4cCounters2Pick::Same { player, on, .. }) => (*player, *on, W4cCounters2Ask::PutSame),
            Some(W4cCounters2Pick::PutOn { player, src, .. }) => {
                (*player, *src, W4cCounters2Ask::PutOnYourCreature)
            }
            Some(W4cCounters2Pick::Another { player, left, .. }) => match left.first() {
                Some(&x) => (*player, x, W4cCounters2Ask::AnotherCounter),
                None => return,
            },
            Some(W4cCounters2Pick::Land { player, src, .. }) => (*player, *src, W4cCounters2Ask::TakeLand),
            None => return,
        };
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cCounters2(ask),
            },
        );
    }

    /// Asks about the next permanent, or puts every counter chosen, all at once.
    fn w4c_counters2_next_permanent(&mut self) {
        let Some(W4cCounters2Pick::Another { player, left, chosen }) = self.w4cc2.pick.clone() else {
            return;
        };
        if left.is_empty() {
            self.w4cc2.pick = None;
            for (x, k) in chosen {
                self.w3ch_put(player, x, k, 1);
            }
        } else {
            self.w4c_counters2_ask();
        }
    }

    /// `LpPbWhy::W4cCounters2`'s answers.
    pub(super) fn w4c_counters2_legal(&self) -> Vec<Action> {
        match self.w4cc2.pick.as_ref() {
            Some(W4cCounters2Pick::Same { .. }) => vec![Action::Yes, Action::No],
            Some(W4cCounters2Pick::PutOn { from, .. } | W4cCounters2Pick::Land { from, .. }) => {
                from.iter().map(|&x| Action::Pick(x)).collect()
            }
            Some(W4cCounters2Pick::Another { left, .. }) => {
                let kinds = left.first().map_or(Vec::new(), |&x| self.w3ch_counters(x));
                let mut v: Vec<Action> = kinds.iter().map(|k| Action::Mode(k.0)).collect();
                v.push(Action::No);
                v
            }
            None => vec![Action::No],
        }
    }

    pub(super) fn w4c_counters2_decide(&mut self, a: Action) {
        match (self.w4cc2.pick.take(), a) {
            (Some(W4cCounters2Pick::Same { player, on, event }), Action::Yes) => {
                if let Some(e) = self.w4cc2.events.get(event).cloned() {
                    self.w4c_counters2_put_all(player, on, &e.kinds);
                }
            }
            (Some(W4cCounters2Pick::PutOn { player, kind, .. }), Action::Pick(x)) => {
                self.w3ch_put(player, x, kind, 1);
            }
            (
                Some(W4cCounters2Pick::Another {
                    player,
                    mut left,
                    mut chosen,
                }),
                a,
            ) => {
                if !left.is_empty() {
                    let x = left.remove(0);
                    if let Action::Mode(k) = a {
                        chosen.push((x, k));
                    }
                }
                self.w4cc2.pick = Some(W4cCounters2Pick::Another { player, left, chosen });
                self.w4c_counters2_next_permanent();
            }
            (Some(W4cCounters2Pick::Land { player, .. }), Action::Pick(x)) => {
                self.w4c_counters2_take(player, x);
            }
            _ => {}
        }
    }
}
