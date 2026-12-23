//! Cards push 4, core lane costrep: cost reductions with an amount, a condition or a kind of spell
//! lane D (game/w3c_d.rs) lacks, and a few "instead" effects. Scripts in
//! bolt-cards/src/scripts/w4_c_costrep.rs, tests in bolt-cards/tests/w4_c_costrep.rs.
//!
//! - **Costs**: [`W4cCostrepCond`], [`W4cCostrepCount`] and [`W4cCostrepSpells`] each fill one
//!   variant of lane D's enums, so its pricing, payment and target choices use them as they are. New
//!   Perspectives' "pay {0} rather than pay cycling costs" is an alternative cost instead
//!   ([`Game::w4c_costrep_free_cycling`]).
//! - **"That much life plus 1"** next to a doubler or "loses that much life instead" (CR 616.1): the
//!   gain waits ([`W4cLifeGain`]) while the player who would gain it picks what applies next, before
//!   the next effect, state-based actions and priority. Each effect applies once (CR 614.5).
//! - **Exploring twice**, **creatures from exile shuffled away**, **tokens your triggers can't make
//!   you sacrifice or exile**.
//!
//! Every hook is behind [`W4cCostrepState::seen`], which only this lane's cards set, so any other
//! game runs exactly as before. Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cCostrepPick`.

use super::w3c_d::{W3cDAbilityCost, W3cDAmount, W3cDSpells};
use super::*;
use std::sync::Arc;

/// A card's lane costrep pieces ([`crate::LpPbExt::w4c_costrep`]): a set of the constants here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCostrepFlags(pub u16);

impl W4cCostrepFlags {
    /// "If you would gain life, you gain that much life plus 1 instead."
    pub const LIFE_PLUS_ONE: W4cCostrepFlags = W4cCostrepFlags(1);
    /// "If a creature you control would explore, instead it explores, then it explores again."
    pub const EXPLORE_TWICE: W4cCostrepFlags = W4cCostrepFlags(2);
    /// The Master, Multiplied's two statics about creature tokens you control.
    pub const TOKENS_STAY: W4cCostrepFlags = W4cCostrepFlags(4);
    /// "As long as you have seven or more cards in hand, you may pay {0} rather than pay cycling
    /// costs."
    pub const FREE_CYCLING: W4cCostrepFlags = W4cCostrepFlags(8);
    /// "You may have this land enter tapped. If you do, you get two rad counters." The rad counters'
    /// own trigger is the card's trigger 0.
    pub const MAY_ENTER_TAPPED_RAD: W4cCostrepFlags = W4cCostrepFlags(16);
    /// Its `When::YouDiscard` triggers are "whenever you discard a nonland card".
    pub const DISCARD_NONLAND: W4cCostrepFlags = W4cCostrepFlags(32);
    /// It counts creature types (`W4cCostrepCount::CreatureTypesUpTo`).
    pub const COUNTS_TYPES: W4cCostrepFlags = W4cCostrepFlags(64);

    fn has(self, f: W4cCostrepFlags) -> bool {
        self.0 & f.0 != 0
    }
}

/// "... if ..." ([`W3cDCond::W4cCostrep`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCostrepCond {
    /// A creature died this turn (Grim Reaper's Sprint).
    CreatureDiedThisTurn,
    /// You gained life this turn (Mortality Spear).
    YouGainedLifeThisTurn,
    /// An opponent (one of them alone) controls this many nonbasic lands (Razorlash Transmogrant).
    OpponentNonbasicLands(u8),
}

/// "... for each ..." ([`W3cDCount::W4cCostrep`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCostrepCount {
    /// Creature you control with a +1/+1 counter on it (Hamza).
    YourCreaturesWithPlusCounter,
    /// Creature your opponents control, together (Primeval Protector).
    OpponentsCreatures,
    /// Historic permanent you control: an artifact, legendary and/or a Saga, once each (CR 700.6).
    YourHistoricPermanents,
    /// Rad counter you have (Mariposa Military Base).
    YourRadCounters,
    /// Different mana value among cards in your graveyard, lands' 0 included (Oskar).
    ManaValuesInYourGraveyard,
    /// Creature type among creatures you control, at most this many (Valiant Changeling).
    CreatureTypesUpTo(u8),
    /// The greatest mana value of a commander you own on the battlefield or in the command zone, only
    /// for a spell cast with flashback ("costs {X} less to cast this way"; Visions of Glory).
    GreatestCommanderManaValueWithFlashback,
}

/// Which spells ([`W3cDSpells::W4cCostrep`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCostrepSpells {
    /// Spells that target a creature: one on the battlefield (Killian).
    TargetsCreature,
}

/// Lane costrep's effects ([`Effect::LaneW4cCostrep`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCostrepEffect {
    /// The creature in `slot` explores once (CR 701.44); queued for each time it explores.
    ExploreOnce { slot: u8 },
    /// Return the source from your graveyard to the battlefield with a +1/+1 counter on it.
    ReturnSelfWithPlusCounter,
    /// "If it's your main phase, there is an additional combat phase after this phase." No main
    /// phase follows it.
    AdditionalCombatAfterMain,
    /// Search your library for any number of creature cards; they're put onto the battlefield by
    /// `PutFoundOntoBattlefield`, so Opposition Agent and the like see an ordinary search.
    SearchAnyCreatures,
    /// Put the cards the search held onto the battlefield.
    PutFoundOntoBattlefield,
    /// "Until end of turn, if one or more creatures would enter from exile or after being cast from
    /// exile, their owners shuffle them into their libraries instead."
    CreaturesFromExileShuffledThisTurn,
}

/// What `LpPbWhy::W4cCostrepPick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCostrepAsk {
    /// `Pick` the permanent whose effect applies next to the life you would gain (CR 616.1).
    LifeNext,
    /// `Yes` puts the revealed card (the question's source) into your graveyard, `No` leaves it on
    /// top of your library (CR 701.44a).
    ExploreGraveyard,
    /// Containment Priest and Don't Blink both apply to this card in exile: `Yes` shuffles it into
    /// your library, `No` leaves it exiled (CR 616.1).
    ShuffleOrExile,
    /// `Yes`: the land enters tapped and you get two rad counters.
    EnterTappedRad,
    /// The land enters tapped by its own choice and "lands you control enter untapped" applies too:
    /// `Yes` applies that one last (it enters untapped), `No` first (tapped) (CR 616.1).
    EnterOrder,
}

/// What a replacement effect does to a life gain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LifeHow {
    PlusOne,
    Double,
    LoseInstead,
}

/// A life gain waiting for its player to order the replacement effects (CR 616.1).
#[derive(Clone, Debug)]
pub struct W4cLifeGain {
    player: PlayerId,
    amount: i32,
    /// The effects that haven't applied yet: each applies once (CR 614.5).
    left: Vec<(ObjId, LifeHow)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCostrepState {
    /// Every flag of this lane's cards in the game so far (never cleared).
    pub seen: W4cCostrepFlags,
    /// The turn Don't Blink last resolved.
    blink_turn: u32,
    gains: Vec<W4cLifeGain>,
    /// Cards in exile both Don't Blink and Containment Priest apply to, with their zcc.
    blinks: Vec<(ObjId, u32)>,
    /// Lands whose "you may have this land enter tapped" is still to answer.
    enters: Vec<(ObjId, u32)>,
    /// Who gets priority after a question asked outside a resolution.
    then: Option<PlayerId>,
    /// Additional combats (turn, place in `Game::extra_combats`) with no untapping as they begin.
    plain_combats: Vec<(u32, usize)>,
    /// What the delayed triggers of a token's owner would do to it (`DELAYED_*`), with its zcc: noted
    /// while its owner controls it, so a token taken from them keeps apart whose trigger it is.
    owners_delayed: Vec<(ObjId, u32, u8)>,
    /// Every creature type of the cards in the game's card list, once a card counts them.
    types: Option<Arc<Vec<String>>>,
}

impl W4cCostrepState {
    /// Something is waiting for an answer (or to be finished).
    pub(super) fn waiting(&self) -> bool {
        !(self.gains.is_empty() && self.blinks.is_empty() && self.enters.is_empty())
    }

    pub(super) fn gain_waiting(&self) -> bool {
        !self.gains.is_empty()
    }

    pub(super) fn saw(&self, f: W4cCostrepFlags) -> bool {
        self.seen.has(f)
    }

    pub(super) fn blinking(&self, turn: u32) -> bool {
        turn > 0 && self.blink_turn == turn
    }
}

/// `Object`'s flags for "at end of combat" / "at the next end step", sacrifice or exile it.
const DELAYED_SAC_COMBAT: u8 = 1;
const DELAYED_EXILE_COMBAT: u8 = 2;
const DELAYED_SAC_END: u8 = 4;
const DELAYED_EXILE_END: u8 = 8;

/// Subtypes creature cards can have that aren't creature types, besides `NONCREATURE_SUBTYPES`. (The
/// creature type Time Lord is read as two words: only "Lord" counts.)
const NOT_CREATURE_TYPES: [&str; 14] = [
    "Time",
    "Spacecraft",
    "Fortification",
    "Blood",
    "Map",
    "Gold",
    "Powerstone",
    "Junk",
    "Contraption",
    "Attraction",
    "Incubator",
    "Role",
    "Background",
    "Planet",
];

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_costrep_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w4cr.seen.0 |= f.lp_pb.w4c_costrep.0;
        }
        if self.w4cr.types.is_none() && self.w4cr.saw(W4cCostrepFlags::COUNTS_TYPES) {
            let mut v: Vec<String> = self
                .defs
                .iter()
                .filter(|d| d.types.creature)
                .flat_map(|d| d.subtypes.iter().cloned())
                .filter(|s| {
                    !NONCREATURE_SUBTYPES.contains(&s.as_str()) && !NOT_CREATURE_TYPES.contains(&s.as_str())
                })
                .collect();
            v.sort_unstable();
            v.dedup();
            self.w4cr.types = Some(Arc::new(v));
        }
    }

    /// `p`'s permanents with this piece that still have their abilities.
    fn w4c_costrep_with(&self, p: PlayerId, f: W4cCostrepFlags) -> impl Iterator<Item = ObjId> + '_ {
        self.permanents(p)
            .filter(move |&x| self.def_of(x).lp_pb.w4c_costrep.has(f) && !self.lost_abilities(x))
    }

    // ---- Costs ----

    pub(super) fn w4c_costrep_condition(&self, p: PlayerId, cond: W4cCostrepCond) -> bool {
        match cond {
            W4cCostrepCond::CreatureDiedThisTurn => {
                self.creatures_died.0 == self.turn && self.creatures_died.1 > 0
            }
            W4cCostrepCond::YouGainedLifeThisTurn => self.life_gained_this_turn[p] > 0,
            W4cCostrepCond::OpponentNonbasicLands(n) => self.opponents(p).any(|q| {
                self.permanents(q)
                    .filter(|&x| {
                        let t = self.types_of(x);
                        t.land && !t.basic
                    })
                    .count()
                    >= n as usize
            }),
        }
    }

    pub(super) fn w4c_costrep_count(&self, p: PlayerId, count: W4cCostrepCount) -> usize {
        match count {
            W4cCostrepCount::YourCreaturesWithPlusCounter => {
                self.creatures(p).filter(|&c| self.obj(c).counters > 0).count()
            }
            W4cCostrepCount::OpponentsCreatures => self.opponents(p).map(|q| self.creatures(q).count()).sum(),
            W4cCostrepCount::YourHistoricPermanents => self
                .permanents(p)
                .filter(|&x| {
                    let t = self.types_of(x);
                    t.artifact || t.legendary || self.has_subtype(x, "Saga")
                })
                .count(),
            W4cCostrepCount::YourRadCounters => self.t8.rad[p].0.max(0) as usize,
            W4cCostrepCount::ManaValuesInYourGraveyard => {
                // The front face's, both halves of a split card's, and X is 0: the card's own cost.
                let mut v: Vec<u32> = self.players[p]
                    .graveyard
                    .iter()
                    .map(|&c| self.defs[self.obj(c).def].cost.mana_value())
                    .collect();
                v.sort_unstable();
                v.dedup();
                v.len()
            }
            W4cCostrepCount::CreatureTypesUpTo(most) => {
                let mine: Vec<ObjId> = self.creatures(p).collect();
                let Some(types) = self.w4cr.types.as_ref().filter(|_| !mine.is_empty()) else {
                    return 0;
                };
                types
                    .iter()
                    .filter(|t| mine.iter().any(|&c| self.has_subtype(c, t)))
                    .take(most as usize)
                    .count()
            }
            W4cCostrepCount::GreatestCommanderManaValueWithFlashback => self
                .battlefield
                .iter()
                .chain(&self.command)
                .copied()
                .filter(|&c| self.is_commander(c) && self.obj(c).owner == p && !self.obj(c).face_down)
                .map(|c| self.defs[self.obj(c).def].cost.mana_value() as usize)
                .max()
                .unwrap_or(0),
        }
    }

    /// Whether a spell with these targets is one of `spells`.
    pub(super) fn w4c_costrep_spell_is(&self, spells: W4cCostrepSpells, targets: &[Chosen]) -> bool {
        match spells {
            W4cCostrepSpells::TargetsCreature => targets.iter().any(|t| match *t {
                Chosen::Object(x, z) => {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield && o.zcc == z && self.types_of(x).creature
                }
                Chosen::Player(_) => false,
            }),
        }
    }

    /// `Game::w3cd_x_max`: what "spells you cast that target a creature cost {N} less" could take off
    /// an {X} spell, whose targets aren't chosen as its X's are offered (each offer is priced later).
    pub(super) fn w4c_costrep_x_less(&self, p: PlayerId) -> u32 {
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .flat_map(|x| self.def_of(x).mana_ext.w3c_d.spell_costs.iter())
            .map(|c| match (c.spells, c.amount) {
                (W3cDSpells::W4cCostrep(_), W3cDAmount::Flat(n)) if !c.more => n as u32,
                _ => 0,
            })
            .sum()
    }

    /// New Perspectives: whether `p` may cycle `source` with `a` for {0} now (the card still counts,
    /// as it's in hand until the cost is paid).
    pub(super) fn w4c_costrep_free_cycling(&self, p: PlayerId, source: ObjId, a: &Activated) -> bool {
        self.w4cr.saw(W4cCostrepFlags::FREE_CYCLING)
            && self.players[p].hand.len() >= 7
            && self.obj(source).zone == Zone::Hand
            && W3cDAbilityCost::is_cycling(self.def_of(source), a)
            && self
                .w4c_costrep_with(p, W4cCostrepFlags::FREE_CYCLING)
                .next()
                .is_some()
    }

    /// `Game::s13_ability_cost`: {0} in place of the cycling cost `cost`, before increases and
    /// reductions. An {X} other than 0 needs the printed cost (CR 107.3b).
    pub(super) fn w4c_costrep_cycling_cost(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        cost: ManaCost,
    ) -> ManaCost {
        if (cost == a.mana || cost == a.mana.with_x(0)) && self.w4c_costrep_free_cycling(p, source, a) {
            ManaCost::default()
        } else {
            cost
        }
    }

    // ---- Effects ----

    pub(super) fn w4c_costrep_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCostrepEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCostrepEffect::ExploreOnce { slot } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(id).controller;
                match self.players[q].library.last().copied() {
                    Some(top) if self.def_of(top).types.land => self.move_to(top, Zone::Hand),
                    top => {
                        self.add_counters(id, 1);
                        if let Some(top) = top {
                            self.w4c_costrep_put_question(q, top, W4cCostrepAsk::ExploreGraveyard);
                        }
                    }
                }
            }
            W4cCostrepEffect::ReturnSelfWithPlusCounter => {
                if self.obj(src).zone == Zone::Graveyard {
                    self.enter_with_plus_counter(src);
                }
            }
            W4cCostrepEffect::AdditionalCombatAfterMain => {
                if self.active == p && matches!(self.step, Step::Main1 | Step::Main2) {
                    let turn = self.turn;
                    self.w4cr.plain_combats.retain(|c| c.0 == turn);
                    self.w4cr.plain_combats.push((turn, self.extra_combats.len()));
                    self.run_effect(item, legal, Effect::AdditionalCombatAfterMainUntap);
                }
            }
            W4cCostrepEffect::SearchAnyCreatures => {
                let search = Effect::Search {
                    what: crate::effect::SearchFor::CreatureMvAtMost(1000),
                    to: crate::effect::SearchTo::LpPdHold,
                    n: u8::MAX,
                    kicked_n: None,
                };
                self.run_effect(item, legal, search);
            }
            W4cCostrepEffect::PutFoundOntoBattlefield => {
                let mut cards: Vec<ObjId> = std::mem::take(&mut self.lppd.held)
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Library)
                    .collect();
                // They enter together: those that watch for others go first, so they see them.
                cards.sort_by_key(|&c| self.def_of(c).triggers.is_empty());
                for &c in &cards {
                    self.move_to_under(c, p);
                }
                self.entered_together(&cards);
            }
            W4cCostrepEffect::CreaturesFromExileShuffledThisTurn => self.w4cr.blink_turn = self.turn,
        }
    }

    /// Grim Reaper's Sprint's combat begins: whether this additional combat has no untapping.
    pub(super) fn w4c_costrep_plain_combat(&mut self) -> bool {
        let at = (self.turn, self.extra_combats.len());
        let i = self.w4cr.plain_combats.iter().position(|&c| c == at);
        i.map(|i| self.w4cr.plain_combats.remove(i)).is_some()
    }

    /// Topography Tracker: the creature in `slot` would explore. Each Tracker its controller has
    /// doubles that once (CR 614.5). Returns whether the exploring is queued instead.
    pub(super) fn w4c_costrep_explore(&mut self, item: &StackItem, legal: &[bool], slot: u8) -> bool {
        let Some(id) = Game::slot_object(item, legal, slot) else {
            return false;
        };
        let q = self.obj(id).controller;
        let k = self.w4c_costrep_with(q, W4cCostrepFlags::EXPLORE_TWICE).count();
        let Some(r) = self.resolving.as_mut().filter(|_| k > 0) else {
            return false;
        };
        // Some scripts write the "put it into your graveyard" as a mill after the exploring.
        if matches!(r.remaining.front(), Some(Effect::Mill { n: 1, .. })) {
            r.remaining.pop_front();
        }
        for _ in 0..1usize << k.min(6) {
            let once = W4cCostrepEffect::ExploreOnce { slot };
            r.remaining.push_front(Effect::LaneW4cCostrep(once));
        }
        true
    }

    /// `id`, a land, was just discarded, and the discard's triggers start at `before`: those that
    /// are "whenever you discard a nonland card" didn't trigger.
    pub(super) fn w4c_costrep_land_discarded(&mut self, before: usize, id: ObjId) {
        if !self.def_of(id).types.land {
            return;
        }
        let new = self.triggered.split_off(before);
        for t in new {
            let nonland = self
                .def_of(t.source)
                .lp_pb
                .w4c_costrep
                .has(W4cCostrepFlags::DISCARD_NONLAND);
            if !nonland {
                self.triggered.push(t);
            }
        }
    }

    // ---- Life gained plus 1 ----

    /// The +1s for a gain with no other kind of effect to order (they commute).
    pub(super) fn w4c_costrep_life_bonus(&self, p: PlayerId, n: i32) -> i32 {
        if n <= 0 || !self.w4cr.saw(W4cCostrepFlags::LIFE_PLUS_ONE) {
            return n;
        }
        n + self.w4c_costrep_with(p, W4cCostrepFlags::LIFE_PLUS_ONE).count() as i32
    }

    /// `p` would gain `n` life: if one of this lane's +1s applies together with a doubler or "loses
    /// that much life instead", the order matters and is `p`'s (CR 616.1), so the gain waits.
    pub(super) fn w4c_costrep_gain_waits(&mut self, p: PlayerId, n: i32) -> bool {
        if n <= 0
            || self
                .w4c_costrep_with(p, W4cCostrepFlags::LIFE_PLUS_ONE)
                .next()
                .is_none()
        {
            return false;
        }
        let mut left: Vec<(ObjId, LifeHow)> = Vec::new();
        for x in self.permanents(p).filter(|&x| !self.lost_abilities(x)) {
            let d = self.def_of(x);
            if d.lp_pb.w4c_costrep.has(W4cCostrepFlags::LIFE_PLUS_ONE) || d.lp_a.life_gain_plus_one {
                left.push((x, LifeHow::PlusOne));
            }
            if d.life_gain_doubled {
                left.push((x, LifeHow::Double));
            }
        }
        left.extend(
            self.opponents_permanents(p)
                .filter(|&x| self.def_of(x).opponents_life_gain_becomes_loss && !self.lost_abilities(x))
                .map(|x| (x, LifeHow::LoseInstead)),
        );
        if left.iter().all(|e| e.1 == LifeHow::PlusOne) {
            return false;
        }
        self.w4cr.gains.push(W4cLifeGain {
            player: p,
            amount: n,
            left,
        });
        true
    }

    /// One effect of each kind that's left (two of a kind commute).
    fn w4c_costrep_life_options(gain: &W4cLifeGain) -> Vec<ObjId> {
        let mut kinds: Vec<LifeHow> = Vec::new();
        let mut v = Vec::new();
        for &(x, how) in &gain.left {
            if !kinds.contains(&how) {
                kinds.push(how);
                v.push(x);
            }
        }
        v
    }

    /// Applies the effect of `x` to the first waiting gain.
    fn w4c_costrep_life_apply(&mut self, x: ObjId) {
        let Some(g) = self.w4cr.gains.first_mut() else {
            return;
        };
        let Some(i) = g.left.iter().position(|e| e.0 == x) else {
            return;
        };
        match g.left.remove(i).1 {
            LifeHow::PlusOne => g.amount = g.amount.saturating_add(1),
            LifeHow::Double => g.amount = g.amount.saturating_mul(2),
            LifeHow::LoseInstead => {
                // It isn't a life gain any more: nothing else here applies.
                let (p, n) = (g.player, g.amount);
                self.w4cr.gains.remove(0);
                self.lose_life(p, n);
            }
        }
    }

    // ---- Tokens that stay (The Master, Multiplied) ----

    /// Whether `id` is a creature token whose controller has "tokens stay".
    fn w4c_costrep_masters_token(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && self.is_token(id)
            && self.types_of(id).creature
            && self
                .w4c_costrep_with(self.obj(id).controller, W4cCostrepFlags::TOKENS_STAY)
                .next()
                .is_some()
    }

    /// The legend rule doesn't apply to it.
    pub(super) fn w4c_costrep_no_legend_rule(&self, id: ObjId) -> bool {
        self.w4cr.saw(W4cCostrepFlags::TOKENS_STAY) && self.w4c_costrep_masters_token(id)
    }

    /// A triggered ability `id`'s controller controls is resolving, and can't make them sacrifice or
    /// exile it. Costs aren't stopped: a spell or ability is paid for with nothing resolving (free
    /// casts from a trigger too), or, cast during a search, with `cast_return` set.
    pub(super) fn w4c_costrep_stays(&self, id: ObjId) -> bool {
        self.w4cr.saw(W4cCostrepFlags::TOKENS_STAY)
            && self.cast_return.is_none()
            && self.resolving.as_ref().is_some_and(|r| {
                r.item.controller == self.obj(id).controller
                    && !matches!(
                        r.item.kind,
                        StackKind::Spell
                            | StackKind::SpellCopy
                            | StackKind::Activated(_)
                            | StackKind::Loyalty(_)
                    )
            })
            && self.w4c_costrep_masters_token(id)
    }

    /// `Game::move_to`: `id` stays on the battlefield, whether a trigger would exile it or, having
    /// failed to, put it back.
    pub(super) fn w4c_costrep_not_moved(&self, id: ObjId, to: Zone) -> bool {
        matches!(to, Zone::Exile | Zone::Battlefield) && self.w4c_costrep_stays(id)
    }

    fn w4c_costrep_delayed(&self, id: ObjId) -> u8 {
        let o = self.obj(id);
        let bit = |on: bool, b: u8| if on { b } else { 0 };
        bit(o.sacrifice_end_combat, DELAYED_SAC_COMBAT)
            | bit(o.exile_end_combat, DELAYED_EXILE_COMBAT)
            | bit(o.sacrifice_at_end, DELAYED_SAC_END)
            | bit(o.exile_at_end, DELAYED_EXILE_END)
    }

    /// Before state-based actions, so after each thing that resolves: whose delayed triggers tokens
    /// wait for. One set while the token's owner controls it is the owner's (they created it).
    pub(super) fn w4c_costrep_note_delayed(&mut self) {
        let mut v = Vec::new();
        for &x in &self.battlefield {
            if !self.is_token(x) {
                continue;
            }
            let o = self.obj(x);
            let bits = if o.owner == o.controller {
                self.w4c_costrep_delayed(x)
            } else {
                self.w4c_costrep_owners_delayed(x)
            };
            if bits != 0 {
                v.push((x, o.zcc, bits));
            }
        }
        self.w4cr.owners_delayed = v;
    }

    fn w4c_costrep_owners_delayed(&self, id: ObjId) -> u8 {
        let zcc = self.obj(id).zcc;
        let e = self.w4cr.owners_delayed.iter().find(|e| e.0 == id && e.1 == zcc);
        e.map_or(0, |e| e.2)
    }

    /// The end of combat, or the end step, begins: your delayed triggers that would sacrifice or exile
    /// creature tokens you control then (myriad's among them) do nothing to these, whoever owns them,
    /// and are used up. A token taken from an opponent still answers to that opponent's trigger.
    pub(super) fn w4c_costrep_keep_tokens(&mut self, end_of_combat: bool) {
        if !self.w4cr.saw(W4cCostrepFlags::TOKENS_STAY) {
            return;
        }
        for x in self.battlefield.clone() {
            if !self.w4c_costrep_masters_token(x) {
                continue;
            }
            let o = self.obj(x);
            let theirs = if o.owner == o.controller {
                0
            } else {
                self.w4c_costrep_owners_delayed(x)
            };
            let o = self.obj_mut(x);
            if end_of_combat {
                o.sacrifice_end_combat &= theirs & DELAYED_SAC_COMBAT != 0;
                o.exile_end_combat &= theirs & DELAYED_EXILE_COMBAT != 0;
            } else {
                o.sacrifice_at_end &= theirs & DELAYED_SAC_END != 0;
                o.exile_at_end &= theirs & DELAYED_EXILE_END != 0;
            }
        }
    }

    // ---- Creatures from exile (Don't Blink) ----

    /// `id` is about to enter the battlefield, this turn after Don't Blink: whether it's shuffled
    /// into its owner's library instead (or waits in exile for its owner's choice).
    pub(super) fn w4c_costrep_shuffled_instead(&mut self, id: ObjId) -> bool {
        let o = self.obj(id);
        let from_exile = o.zone == Zone::Exile || (o.zone == Zone::Stack && o.from_exile);
        let creature =
            (self.def_of(id).types.creature || (o.face_down && o.zone == Zone::Stack)) && !o.bestowed;
        if !from_exile || !creature || self.is_token(id) {
            return false;
        }
        self.enter_under = None;
        if self.lpb_contained(id) {
            let zcc = self.obj(id).zcc;
            self.w4cr.blinks.push((id, zcc));
        } else {
            self.w4c_costrep_shuffle_in(id);
        }
        true
    }

    fn w4c_costrep_shuffle_in(&mut self, id: ObjId) {
        let owner = self.obj(id).owner;
        self.move_to(id, Zone::Library); // a commander may go to the command zone (CR 903.9)
        if self.obj(id).zone == Zone::Library {
            self.obj_mut(id).transformed = false;
            self.shuffle_library(owner);
        }
    }

    // ---- "You may have this land enter tapped" ----

    /// The question is asked as shock lands' is, but sooner: before the next effect, state-based actions
    /// and `flush_graveyard_leaves`, which is what sees whether a permanent entered tapped.
    pub(super) fn w4c_costrep_entered(&mut self, id: ObjId) {
        let f = W4cCostrepFlags::MAY_ENTER_TAPPED_RAD;
        if self.def_of(id).lp_pb.w4c_costrep.has(f) {
            let zcc = self.obj(id).zcc;
            self.w4cr.enters.push((id, zcc));
        }
    }

    // ---- Questions ----

    fn w4c_costrep_put_question(&mut self, player: PlayerId, source: ObjId, ask: W4cCostrepAsk) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cCostrepPick(ask),
            },
        );
    }

    /// Finishes what's waiting until a question is asked (`Game::decision`) or nothing is left.
    pub(super) fn w4c_costrep_next(&mut self) {
        while self.decision.is_none() && !self.is_over() {
            if let Some(g) = self.w4cr.gains.first() {
                let p = g.player;
                if self.has_left(p) || self.players[p].lost {
                    self.w4cr.gains.remove(0);
                    continue;
                }
                match Game::w4c_costrep_life_options(g)[..] {
                    [] => {
                        let n = g.amount;
                        self.w4cr.gains.remove(0);
                        self.gain_life_now(p, n);
                    }
                    [x] => self.w4c_costrep_life_apply(x),
                    [x, ..] => self.w4c_costrep_put_question(p, x, W4cCostrepAsk::LifeNext),
                }
            } else if let Some(&(c, z)) = self.w4cr.blinks.first() {
                let o = self.obj(c);
                let (owner, there) = (o.owner, o.zone == Zone::Exile && o.zcc == z);
                if there && !self.has_left(owner) {
                    self.w4c_costrep_put_question(owner, c, W4cCostrepAsk::ShuffleOrExile);
                } else {
                    self.w4cr.blinks.remove(0);
                }
            } else if let Some(&(c, z)) = self.w4cr.enters.first() {
                let o = self.obj(c);
                let (you, there) = (o.controller, o.zone == Zone::Battlefield && o.zcc == z);
                if there && !self.has_left(you) {
                    self.w4c_costrep_put_question(you, c, W4cCostrepAsk::EnterTappedRad);
                } else {
                    self.w4cr.enters.remove(0);
                }
            } else {
                return;
            }
        }
    }

    /// `give_priority`'s hook: what happened outside a resolution (combat damage, a land played) is
    /// settled before state-based actions and priority. Returns whether a question was asked.
    pub(super) fn w4c_costrep_before_priority(&mut self, p: PlayerId) -> bool {
        if self.decision.is_some() {
            return false;
        }
        self.w4cr.then = Some(p);
        self.w4c_costrep_next();
        self.decision.is_some()
    }

    /// `LpPbWhy::W4cCostrepPick`'s answers.
    pub(super) fn w4c_costrep_legal(&self, ask: W4cCostrepAsk) -> Vec<Action> {
        match ask {
            W4cCostrepAsk::LifeNext => self.w4cr.gains.first().map_or(Vec::new(), |g| {
                Game::w4c_costrep_life_options(g)
                    .into_iter()
                    .map(Action::Pick)
                    .collect()
            }),
            _ => vec![Action::Yes, Action::No],
        }
    }

    /// An answer: applied, then the resolution goes on, or priority is given.
    pub(super) fn w4c_costrep_decide(&mut self, source: ObjId, ask: W4cCostrepAsk, a: Action) {
        match (ask, a) {
            (W4cCostrepAsk::LifeNext, Action::Pick(x)) => self.w4c_costrep_life_apply(x),
            (W4cCostrepAsk::ExploreGraveyard, Action::Yes) => self.move_to(source, Zone::Graveyard),
            (W4cCostrepAsk::ShuffleOrExile, _) => {
                self.w4cr.blinks.remove(0);
                if a == Action::Yes {
                    self.w4c_costrep_shuffle_in(source);
                }
            }
            (W4cCostrepAsk::EnterTappedRad, _) => {
                self.w4cr.enters.remove(0);
                if a == Action::Yes {
                    let p = self.obj(source).controller;
                    self.obj_mut(source).tapped = true;
                    let r = &mut self.t8.rad[p];
                    r.0 += 2;
                    r.1 = Some((source, 0));
                    // Horizon Explorer, Spelunking: which of the two applies last is its controller's.
                    let untaps = self.permanents(p).any(|x| {
                        self.def_of(x).mana_ext.your_lands_enter_untapped && !self.lost_abilities(x)
                    });
                    if untaps {
                        self.w4c_costrep_put_question(p, source, W4cCostrepAsk::EnterOrder);
                        return;
                    }
                }
            }
            (W4cCostrepAsk::EnterOrder, Action::Yes) => self.obj_mut(source).tapped = false,
            _ => {}
        }
        if self.resolving.is_some() {
            self.continue_resolving();
        } else {
            let then = self.w4cr.then.take().unwrap_or(self.active);
            self.give_priority(then);
        }
    }
}
