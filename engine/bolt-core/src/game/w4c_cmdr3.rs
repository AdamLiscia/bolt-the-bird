//! Push 4 core, lane cmdr3: precon commanders no other lane had. Scripts in
//! bolt-cards/src/scripts/w4_c_cmdr3.rs, tests in bolt-cards/tests/w4_c_cmdr3.rs.
//!
//! - [`W4cCmdr3Ext`], a card's own pieces, in `ManaExt::w4c_cmdr3`.
//! - [`Effect::LaneW4cCmdr3`] with a [`W4cCmdr3Effect`], and [`When::W4cCmdr3`] with a
//!   [`W4cCmdr3When`].
//! - Granted miracle for less (Aminatou, Veil Piercer), on lane NS's miracle (game/lp_ns.rs): the card
//!   is cast for its own cost, so it's cast as itself, not with its card's alternative cost (an
//!   impending creature is a creature), with any additional costs (CR 118.9d). A card with a miracle
//!   of its own too may be cast for either cost.
//!
//! Every hook in the rest of the engine sits behind [`W4cCmdr3State::on`], set only when a card with a
//! piece that a hook reads is added to the game, or behind [`W4cCmdr3State::miracle`], so any other
//! game runs exactly as before.

use super::*;
use crate::effect::W3cHKinds;

/// A card's lane cmdr3 pieces (see [`crate::card::ManaExt::w4c_cmdr3`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCmdr3Ext {
    /// "This creature's power and toughness are each equal to the number of experience counters you
    /// have." (Daxos the Returned's Spirits)
    pub pt_your_experience: bool,
    /// "[This] enters with a number of +1/+1 counters on it equal to the amount of mana spent to cast
    /// it." (Marath, Will of the Wild)
    pub enters_with_mana_spent: bool,
    /// "During your turn, spells you cast from your hand with mana value X or less have cascade, where
    /// X is the total amount of life your opponents have lost this turn": the cascade trigger's number
    /// (Abaddon the Despoiler; written with `When::Never`).
    pub cascade_trigger: Option<usize>,
    /// "Each enchantment card in your hand has miracle. Its miracle cost is equal to its mana cost
    /// reduced by {4}": the miracle trigger's number (Aminatou; written with `When::Never`).
    pub miracle_trigger: Option<usize>,
    /// What the card calls its own kind of counters (`Object::kind_counters`), if not charge
    /// counters: "wish", "oil", ... Every card's, read from its text; it doesn't turn the lane on.
    pub own_counter: Option<String>,
}

/// The lane's effects ([`Effect::LaneW4cCmdr3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr3Effect {
    /// Cascade for a spell (the trigger's `extra`) whose mana value as it was cast, {X} included, is
    /// the trigger's amount (CR 702.85a).
    CascadeByAmount,
    /// The creature in `slot` gets +X/+X until end of turn, X the number of different kinds of
    /// counters among permanents you control (Perrie, the Pulverizer).
    PumpByCounterKinds { slot: u8 },
    /// "For each artifact you control, create a token that's a copy of it. Those tokens gain haste.
    /// Exile those tokens at the beginning of the next end step." (Saheeli, the Gifted)
    CopyEachArtifactUntilEndStep,
    /// Kathril, Aspect Warper's keyword counters, then its +1/+1 counters.
    KeywordCountersFromGraveyard,
    /// Aminatou's miracle trigger: you may cast the card (the trigger's `extra`) for its miracle cost.
    MiracleWindow,
}

/// What `LpPbWhy::W4cCmdr3Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr3Ask {
    /// `Pick` the creature you control that gets a counter of this keyword (Kathril).
    KeywordCounterOn(&'static str),
}

/// Kathril's ability resolving.
#[derive(Clone, Debug)]
pub struct Kathril {
    pub source: ObjId,
    /// It's still the object it was as the ability triggered.
    pub zcc: u32,
    pub player: PlayerId,
    /// The keywords still to do, the next one last.
    pub left: Vec<Keywords>,
    /// How many counters were put on creatures this way.
    pub put: i32,
}

/// Kathril's keywords in the order they're printed.
const KATHRIL: [Keywords; 11] = [
    Keywords::FLYING,
    Keywords::FIRST_STRIKE,
    Keywords::DOUBLE_STRIKE,
    Keywords::DEATHTOUCH,
    Keywords::HEXPROOF,
    Keywords::INDESTRUCTIBLE,
    Keywords::LIFELINK,
    Keywords::MENACE,
    Keywords::REACH,
    Keywords::TRAMPLE,
    Keywords::VIGILANCE,
];

/// The lane's triggers ([`When::W4cCmdr3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr3When {
    /// "Whenever [this] ... deals combat damage to a player", only while this isn't a nontoken
    /// [subtype] itself: for "[this] or another nontoken [subtype] you control", whose other trigger
    /// covers it then (Millicent copied by a token, or no longer a Spirit).
    HitsAPlayerNotAsNontoken(&'static str),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdr3State {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// Kathril's choice in progress.
    pub kathril: Option<Kathril>,
    /// The card that may be cast now for Aminatou's miracle cost.
    pub miracle: Option<ObjId>,
    /// In a copy of the game made to list how that card could be cast otherwise.
    pub listing: bool,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cmdr3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4cmdr3.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            let ext = f.mana_ext.w4c_cmdr3.as_deref().is_some_and(|x| {
                x.pt_your_experience
                    || x.enters_with_mana_spent
                    || x.cascade_trigger.is_some()
                    || x.miracle_trigger.is_some()
            });
            ext || f.triggers.iter().any(|t| matches!(t.when, When::W4cCmdr3(_)))
        });
    }

    /// The lane's pieces of `id` as it is now, unless it lost its abilities.
    fn w4cmdr3_ext(&self, id: ObjId) -> Option<&W4cCmdr3Ext> {
        let ext = self.def_of(id).mana_ext.w4c_cmdr3.as_deref();
        ext.filter(|_| !self.lost_abilities(id))
    }

    /// Added to `id`'s printed 0/0.
    pub(super) fn w4cmdr3_pt_bonus(&self, id: ObjId) -> i32 {
        match self.w4cmdr3_ext(id) {
            Some(x) if x.pt_your_experience => {
                let n = self.grpd.experience[self.obj(id).controller];
                n.min(i32::MAX as u32) as i32
            }
            _ => 0,
        }
    }

    /// Combat damage was dealt to players: (source, how much, player).
    pub(super) fn w4cmdr3_combat_hits(&mut self, hits: &[(ObjId, i32, PlayerId)]) {
        for &(x, _, q) in hits {
            if self.lost_abilities(x) {
                continue;
            }
            let nontoken = !self.is_token(x);
            let found = self.def_of(x).triggers.iter().position(|t| match t.when {
                When::W4cCmdr3(W4cCmdr3When::HitsAPlayerNotAsNontoken(sub)) => {
                    !(nontoken && self.has_subtype(x, sub))
                }
                _ => false,
            });
            if let Some(n) = found {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: Some(q),
                    ..Game::casting(x, self.obj(x).controller)
                });
            }
        }
    }

    pub(super) fn w4cmdr3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCmdr3Effect) {
        let p = item.controller;
        match e {
            W4cCmdr3Effect::CascadeByAmount => self.w4cmdr3_cascade(p, item.amount.max(0) as u32),
            W4cCmdr3Effect::PumpByCounterKinds { slot } => {
                let n = self.w4cmdr3_counter_kinds(p);
                let pump = Effect::Pump {
                    slot,
                    power: n,
                    toughness: n,
                };
                self.run_effect(item, legal, pump);
            }
            W4cCmdr3Effect::CopyEachArtifactUntilEndStep => {
                let artifacts: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&c| self.types_of(c).artifact)
                    .collect();
                let mut made = Vec::new();
                for c in artifacts {
                    self.token_copy_of_slot(p, c, None, false);
                    made.append(&mut self.last_created);
                }
                for &t in &made {
                    let o = self.obj_mut(t);
                    o.granted = o.granted.with(Keywords::HASTE);
                    o.exile_at_end = true;
                }
                self.last_created = made;
            }
            W4cCmdr3Effect::KeywordCountersFromGraveyard => {
                self.w4cmdr3.kathril = Some(Kathril {
                    source: item.source,
                    zcc: item.source_zcc.unwrap_or(self.obj(item.source).zcc),
                    player: p,
                    left: KATHRIL.iter().rev().copied().collect(),
                    put: 0,
                });
                self.w4cmdr3_kathril_next();
            }
            W4cCmdr3Effect::MiracleWindow => self.w4cmdr3_miracle_window(item),
        }
    }

    // ---- Marath ----

    /// How many more +1/+1 counters `id` enters with.
    pub(super) fn w4cmdr3_enters(&self, id: ObjId, from: Zone) -> i32 {
        let spent = self.w4cmdr3_ext(id).is_some_and(|x| x.enters_with_mana_spent);
        if spent && from == Zone::Stack {
            self.obj(id).mana_spent.min(i32::MAX as u32) as i32
        } else {
            0 // put onto the battlefield another way: no mana was spent to cast it
        }
    }

    /// "{X}, Remove X counters": each X from 1 up that `p` has the counters, the mana and the targets
    /// for ("X can't be 0").
    pub(super) fn w4cmdr3_offer_x(&self, p: PlayerId, id: ObjId, n: usize, v: &mut Vec<Action>) {
        let a = self.activated_of(id, n);
        for x in self.w3ch_cost_xs(p, id, n).into_iter().filter(|&x| x > 0) {
            if !self.can_pay_for(p, &a.mana.with_x(x), None, PayFor::Ability(id)) {
                break;
            }
            let item = StackItem {
                kind: StackKind::Activated(n),
                x,
                ..Game::casting(id, p)
            };
            if self.trigger_can_target(&item, &a.ability) {
                v.push(Action::ActivateX {
                    id,
                    n,
                    victim: None,
                    x,
                });
            }
        }
    }

    // ---- Abaddon ----

    /// `p` cast `card`, of mana value `mv`: it has cascade once for each Abaddon that gives it.
    pub(super) fn w4cmdr3_spell_cast(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        if self.active != p || !self.obj(card).from_hand {
            return;
        }
        let turn = self.turn;
        let lost: i32 = self
            .opponents(p)
            .map(|q| self.life_lost_turn[q])
            .filter(|e| e.0 == turn)
            .map(|e| e.1)
            .sum();
        if i64::from(mv) > i64::from(lost) {
            return;
        }
        let given: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter_map(|x| Some((x, self.w4cmdr3_ext(x)?.cascade_trigger?)))
            .collect();
        for (x, n) in given {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                amount: mv.min(i32::MAX as u32) as i32,
                ..Game::casting(x, p)
            });
        }
    }

    /// `Effect::Cascade` below the mana value `mv`.
    fn w4cmdr3_cascade(&mut self, p: PlayerId, mv: u32) {
        let mut exiled = Vec::new();
        let mut hit = None;
        while let Some(&c) = self.players[p].library.last() {
            self.move_to(c, Zone::Exile);
            if !self.def_of(c).types.land && self.def_of(c).cost.mana_value() < mv {
                hit = Some(c);
                break;
            }
            exiled.push(c);
        }
        if self.lppc.chaos_game && self.lppc_averna_cascade(p, &exiled, hit) {
            return; // Averna: a land first (game/lp_pc.rs)
        }
        for &c in &exiled {
            self.move_to(c, Zone::Library);
        }
        self.put_among_rest(p, exiled, false);
        if let Some(c) = hit {
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = p;
            self.free_casts_to_bottom = true;
        }
    }

    // ---- Perrie ----

    /// How many different kinds of counters there are among permanents `p` controls (CR 122.1).
    fn w4cmdr3_counter_kinds(&self, p: PlayerId) -> i32 {
        /// `w3ch_counters`'s number for the card's own kind.
        const OWN: u8 = 9;
        const DEFENSE: u8 = 200;
        let mut kinds: Vec<(u8, &str)> = Vec::new();
        for x in self.permanents(p) {
            let mut here: Vec<u8> = self.w3ch_counters(x).into_iter().map(|(k, _)| k).collect();
            if self.types_of(x).battle && self.obj(x).defense > 0 {
                here.push(DEFENSE);
            }
            for k in here {
                let ext = self.def_of(x).mana_ext.w4c_cmdr3.as_deref();
                let name = match ext.and_then(|e| e.own_counter.as_deref()) {
                    Some(name) if k == OWN => name,
                    _ if k == OWN => "charge",
                    _ => "",
                };
                if !kinds.contains(&(k, name)) {
                    kinds.push((k, name));
                }
            }
        }
        kinds.len() as i32
    }

    // ---- Kathril ----

    /// The keywords left, one at a time, stopping to ask which creature gets a counter; then the
    /// +1/+1 counters.
    fn w4cmdr3_kathril_next(&mut self) {
        while let Some(mut k) = self.w4cmdr3.kathril.take() {
            let Some(word) = k.left.last().copied() else {
                let src = self.obj(k.source);
                if src.zone == Zone::Battlefield && src.zcc == k.zcc {
                    self.w3ch_put(k.player, k.source, 0, k.put);
                }
                return;
            };
            let creatures: Vec<ObjId> = self.creatures(k.player).collect();
            if creatures.is_empty() || !self.w4cmdr3_graveyard_has(k.player, word) {
                k.left.pop();
                self.w4cmdr3.kathril = Some(k);
                continue;
            }
            let (source, player) = (k.source, k.player);
            self.w4cmdr3.kathril = Some(k);
            if let [only] = creatures[..] {
                self.w4cmdr3_kathril_put(only);
                continue;
            }
            let name = Keywords::ALL.iter().find(|e| e.0 == word).map_or("", |e| e.1);
            self.ask(
                player,
                Decision::LpPbAsk {
                    source,
                    player,
                    why: LpPbWhy::W4cCmdr3Pick(W4cCmdr3Ask::KeywordCounterOn(name)),
                },
            );
            return;
        }
    }

    /// Whether a creature card in `p`'s graveyard has the keyword. "Hexproof from [quality]" is
    /// hexproof too (CR 702.11e).
    fn w4cmdr3_graveyard_has(&self, p: PlayerId, word: Keywords) -> bool {
        self.players[p].graveyard.iter().any(|&c| {
            let d = self.def_of(c);
            let from =
                word == Keywords::HEXPROOF && (d.hexproof_from_instants || d.gr_pc.hexproof_from_abilities);
            d.types.creature && (d.keywords.has(word) || from)
        })
    }

    /// The next keyword's counter goes on `x`.
    fn w4cmdr3_kathril_put(&mut self, x: ObjId) {
        let Some(mut k) = self.w4cmdr3.kathril.take() else {
            return;
        };
        let Some(word) = k.left.pop() else {
            return;
        };
        if let Some(code) = W3cHKinds::Keyword(word).code() {
            if !self.cant_have_counters(x) {
                k.put += self.w4c_doublers_effect_puts(k.player, x, 1).max(0);
            }
            self.w3ch_put(k.player, x, code, 1);
        }
        self.w4cmdr3.kathril = Some(k);
    }

    /// `LpPbWhy::W4cCmdr3Pick` answered.
    pub(super) fn w4cmdr3_decide(&mut self, a: Action) {
        if let Action::Pick(x) = a {
            self.w4cmdr3_kathril_put(x);
            self.w4cmdr3_kathril_next();
        }
    }

    // ---- Aminatou ----

    /// An Aminatou `p` controls and its miracle trigger's number.
    fn w4cmdr3_aminatou(&self, p: PlayerId) -> Option<(ObjId, usize)> {
        self.permanents(p)
            .find_map(|x| Some((x, self.w4cmdr3_ext(x)?.miracle_trigger?)))
    }

    /// Whether the card `c` in its owner's hand has Aminatou's miracle. One with no mana cost has none
    /// to reduce (CR 118.6).
    fn w4cmdr3_miracle_granted(&self, c: ObjId) -> bool {
        let (d, o) = (self.def_of(c), self.obj(c));
        o.zone == Zone::Hand
            && d.types.enchantment
            && !d.zones.no_mana_cost
            && self.w4cmdr3_aminatou(o.owner).is_some()
    }

    /// `Game::lpns_drew` for Aminatou's miracle: whether `card` has it and waits to be revealed.
    pub(super) fn w4cmdr3_drew(&mut self, p: PlayerId, card: ObjId) -> bool {
        if self.turn == 0 || self.draws_this_turn[p] != 1 || !self.w4cmdr3_miracle_granted(card) {
            return false;
        }
        let (zcc, turn) = (self.obj(card).zcc, self.turn);
        self.lpns.miracle_pending.push((card, zcc, turn));
        true
    }

    /// `Decision::LpNsMiracleReveal` answered for a card with Aminatou's miracle (else false).
    pub(super) fn w4cmdr3_miracle_answer(&mut self, card: ObjId, a: Action) -> bool {
        if !self.w4cmdr3_miracle_granted(card) {
            return false;
        }
        let (zcc, turn, owner) = (self.obj(card).zcc, self.turn, self.obj(card).owner);
        if let (Action::Yes, Some((x, n))) = (a, self.w4cmdr3_aminatou(owner)) {
            self.lpns.miracle_revealed.retain(|e| e.2 == turn);
            self.lpns.miracle_revealed.push((card, zcc, turn));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                ..Game::casting(x, owner)
            });
        }
        let then = self.lpns.miracle_then;
        self.give_priority(then);
        true
    }

    /// The miracle trigger resolves: the card may be cast if it's still in that hand. Aminatou may be
    /// gone by now (CR 113.7a).
    fn w4cmdr3_miracle_window(&mut self, item: &StackItem) {
        let Some(c) = item.extra else {
            return;
        };
        let o = self.obj(c);
        let (zone, zcc, owner) = (o.zone, o.zcc, o.owner);
        let mut revealed = self.lpns.miracle_revealed.iter();
        let Some(i) = revealed.position(|e| e.0 == c && e.1 == zcc) else {
            return;
        };
        self.lpns.miracle_revealed.remove(i);
        if zone != Zone::Hand {
            return;
        }
        self.w4cmdr3.miracle = Some(c);
        self.lpns.miracle_casts.push(c);
        self.free_casts.push(c);
        self.free_caster = owner;
        self.free_casts_one = true;
    }

    /// Whether `c` is being offered, or cast, for Aminatou's miracle cost.
    pub(super) fn w4cmdr3_miracle_cast(&self, c: ObjId) -> bool {
        self.w4cmdr3.miracle == Some(c)
    }

    /// The ways to cast it: those of casting it for its mana cost, additional costs included (CR
    /// 118.9d), but none for another alternative cost (CR 118.9a) except a miracle of its own, whose
    /// cost the player may choose instead (`Action::CastAlternative`). Either half of a Room.
    pub(super) fn w4cmdr3_miracle_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        // As it's cast from the hand at any other time, but priced for the miracle cost.
        let mut g = self.clone();
        g.w4cmdr3.listing = true;
        g.lpns.miracle_casts.clear();
        let d = self.def_of(c);
        // An alternative cost whose objects the action names (Force of Will's kind).
        let pitch = d.pitch_not_your_turn.is_some()
            || d.mana_ext.pitch_with_life.is_some()
            || d.gr_pc.pitch_blue > 0
            || d.mana_ext.alt_sacrifice_nontoken_color.is_some();
        let mut v = g.cast_modes_base(p, c, false);
        v.retain(|(a, m)| {
            !m.alt
                && match a {
                    Action::Cast(_) | Action::CastX(..) | Action::CastKicked(_) | Action::CastModal(..) => {
                        true
                    }
                    Action::CastWith(..) => !pitch,
                    _ => false,
                }
        });
        if let (true, Some(m)) = (d.cost.x > 0, v.iter().map(|(_, m)| m.x).max()) {
            // The {4} pays for some of X: more than the mana there is.
            for x in m + 1..=m + 4 {
                let mode = CastMode {
                    x,
                    ..CastMode::default()
                };
                v.push((Action::CastX(c, x), mode));
            }
        }
        if v.is_empty() {
            return v; // something stops it from being cast
        }
        if d.zones.room && d.omen.is_some() {
            let right = CastMode {
                mode: Some(OMEN_MODE),
                ..CastMode::default()
            };
            v.push((Action::CastOmen(c), right));
        }
        if d.lp_ns.miracle.is_some() || self.w4cmdr3_life_for_mana(p, c) {
            let alt = CastMode {
                alt: true,
                ..CastMode::default()
            };
            v.push((Action::CastAlternative(c), alt));
        }
        v
    }

    /// Whether the spell being offered for Aminatou's miracle cost can be cast paying 2 life for each
    /// Phyrexian mana symbol, or a Defiler of Vigor's 2 life for {G}: neither is an alternative cost.
    /// Not for a card with an alternative cost or miracle of its own, whose action this would be.
    pub(super) fn w4cmdr3_life_for_mana(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        if !self.w4cmdr3_miracle_cast(c)
            || d.lp_ns.miracle.is_some()
            || d.alt_cost.is_some()
            || d.warp.is_some()
            || d.morph.is_some()
            || d.cost.x > 0
        {
            return false;
        }
        let (life, pips) = (self.players[p].life, i32::from(Game::phyrexian_pips(d)));
        if pips > 0 {
            return life >= 2 * pips;
        }
        life >= 2
            && d.types.is_permanent()
            && d.colors[4]
            && d.cost.colored[4] > 0
            && self
                .permanents(p)
                .any(|x| self.def_of(x).green_permanents_pay_life_for_g && !self.lost_abilities(x))
    }

    /// `Game::spell_cost`'s base for it: the mana cost, X chosen, reduced by {4}.
    pub(super) fn w4cmdr3_miracle_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        let d = self.def_of(c);
        if !self.w4cmdr3_miracle_cast(c) || (mode.alt && d.lp_ns.miracle.is_some()) {
            return None; // or cast for the miracle cost it has itself
        }
        let printed = match (&d.omen, d.subsystems.left_cost) {
            (Some(right), _) if mode.mode == Some(OMEN_MODE) => right.cost,
            (_, Some(left)) => left,
            _ => d.cost,
        };
        let mut cost = printed.with_x(mode.x);
        cost.generic = cost.generic.saturating_sub(4);
        if mode.alt && Game::phyrexian_pips(d) > 0 {
            for (k, &n) in d.phyrexian.iter().enumerate() {
                cost.colored[k] = cost.colored[k].saturating_sub(n);
            }
            for (k, &n) in d.mana_ext.phyrexian_hybrid.iter().enumerate() {
                cost.hybrid[k] = cost.hybrid[k].saturating_sub(n);
            }
        } else if mode.alt {
            cost.colored[4] = cost.colored[4].saturating_sub(1); // Defiler of Vigor
        }
        Some(cost)
    }
}
