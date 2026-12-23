//! Push 4 core, lane leaves2: exiling triggers, triggers from the graveyard, entering triggers that
//! ask where the permanent came from, how often an ability was activated or resolved this turn, and
//! "becomes an X/X creature".
//!
//! - [`When::LaneW4cLv`] with a [`W4cLvWhen`]. What leaves the battlefield is lane p1's
//!   ([`super::w4c_p1`], `W4cP1Event::Exiled` and `DiesOrExiled`), whose events (`W4cP1State::event`)
//!   also batch "one or more" here.
//! - [`Effect::LaneW4cLv`] with a [`W4cLvEffect`].
//!
//! Everything is behind [`W4cLvState::on`], set only by a card that uses this lane (it turns lane p1's
//! on too).

use super::w3c_f::{W3cFPick, W3cFPickKind};
use super::w4c_p1::W4cP1Effect;
use super::*;

/// A list of effects run in order (one branch).
type Fx = &'static [Effect];

/// The lane's triggers ([`When::LaneW4cLv`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvWhen {
    /// "Whenever a [subtype] you control enters", for this card in your graveyard.
    InGraveyardSubtypeEnters(&'static str),
    /// "Whenever you attack with one or more legendary creatures", for this card in your graveyard.
    InGraveyardYouAttackWithLegendary,
    /// "Whenever a land you control enters from anywhere other than your hand".
    LandEntersNotFromHand,
    /// "Whenever a nontoken creature you control enters, if you didn't cast it from your hand", the
    /// source itself too: that creature is the trigger's `extra` and its zone-change count the amount.
    NontokenCreatureEntersNotCastFromHand,
    /// "Whenever one or more cards are put into exile from your hand or a spell or ability you control
    /// exiles one or more permanents from the battlefield": how many is the amount.
    CardsExiled,
}

/// What a permanent's power and toughness become ([`W4cLvEffect::SourceBecomes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvSize {
    /// The amount, such as a die's result.
    Amount,
    /// The loyalty counters on it as the ability resolves; they don't change later (CR 611.2c).
    Loyalty,
}

/// The lane's effects ([`Effect::LaneW4cLv`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvEffect {
    /// "Return this card from your graveyard to the battlefield", with `attacking` tapped and
    /// attacking what you choose (CR 508.4).
    ReturnSource { attacking: bool },
    /// "It gains [keywords] until your next turn": the creature that entered.
    ItGainsUntilYourNextTurn(Keywords),
    /// "If this is the `nth` time this ability has resolved this turn, `then`"; else `otherwise`.
    ByResolution { nth: u32, then: Fx, otherwise: Fx },
    /// "If this ability has been activated `times` or more times this turn", the source's trigger
    /// number `trigger` happens at the beginning of the next end step.
    IfActivatedAtNextEnd { times: u32, trigger: usize },
    /// "Sacrifice this creature", if it's still the same one and you control it (CR 701.21a).
    SacrificeSource,
    /// "Until end of turn, this becomes an X/X [subtypes] creature with [keywords]", and what it was.
    SourceBecomes {
        size: W4cLvSize,
        subtypes: &'static [&'static str],
        keywords: Keywords,
        artifact: bool,
    },
    /// "Put a loyalty counter on this for each creature [the player in the slot] controls."
    LoyaltyPerCreatureOf(u8),
    /// "Prevent all damage that would be dealt to this permanent this turn."
    PreventDamageToSource,
    /// "Exile all other permanents."
    ExileAllOthers,
    /// "Each opponent sacrifices a nonland permanent of their choice", all at once (CR 101.4).
    OpponentsSacrificeNonland,
}

/// The lane's questions (`LpPbWhy::W4cLvPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvAsk {
    /// `Pick` the nonland permanent you sacrifice.
    SacrificeNonland,
}

/// The choice in progress.
#[derive(Clone, Debug)]
pub struct W4cLvPick {
    options: Vec<ObjId>,
    /// The players still to choose, in turn order.
    left: Vec<PlayerId>,
    /// (Who sacrifices it, the permanent), so far.
    chosen: Vec<(PlayerId, ObjId)>,
    /// The player whose spell or ability it is.
    by: PlayerId,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cLvState {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// Activations: (source, its zone-change count, ability, turn, how many).
    activated: Vec<(ObjId, u32, usize, u32, u32)>,
    /// Resolutions: (source, its zone-change count, ability, turn, how many).
    resolved: Vec<(ObjId, u32, StackKind, u32, u32)>,
    /// `CardsExiled` triggers of one event: (source, trigger, event).
    exiled: Vec<(ObjId, usize, u64)>,
    /// All damage to these is prevented: (permanent, its zone-change count, turn).
    shielded: Vec<(ObjId, u32, u32)>,
    /// The choice in progress.
    pub pick: Option<W4cLvPick>,
}

fn uses_lane(a: &Ability) -> bool {
    a.effects.iter().any(|e| matches!(e, Effect::LaneW4cLv(_)))
}

impl Game {
    /// Card `def` is in the game (`Game::w4cp1_note_def`); whether it uses this lane.
    pub(super) fn w4clv_note_def(&mut self, def: usize) -> bool {
        let d = &self.defs[def];
        let on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers
                .iter()
                .any(|t| matches!(t.when, When::LaneW4cLv(_)) || uses_lane(&t.ability))
                || f.spell.iter().any(uses_lane)
                || f.activated.iter().any(|a| uses_lane(&a.ability))
                || f.loyalty_abilities.iter().any(|(_, a)| uses_lane(a))
        });
        self.w4lv.on |= on;
        on
    }

    // ---- events ----

    /// The lane's triggers of `p`'s cards in `p`'s graveyard.
    fn w4clv_fire_in_graveyard(&mut self, p: PlayerId, happened: impl Fn(&Game, W4cLvWhen) -> bool) {
        for c in self.players[p].graveyard.clone() {
            for n in 0..self.def_of(c).triggers.len() {
                let When::LaneW4cLv(w) = self.def_of(c).triggers[n].when else {
                    continue;
                };
                if happened(self, w) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        source_zcc: Some(self.obj(c).zcc),
                        ..Game::casting(c, p)
                    });
                }
            }
        }
    }

    /// `id` entered the battlefield from `from` (`Game::zone_triggers`).
    pub(super) fn w4clv_entered(&mut self, id: ObjId, from: Zone) {
        let (o, types, token) = (self.obj(id), self.types_of(id), self.is_token(id));
        let (p, zcc) = (o.controller, o.zcc);
        // A token is created on the battlefield: it comes from no zone, so not from a hand.
        let yours = !token && o.owner == p;
        let from_your_hand = yours && from == Zone::Hand;
        let cast_from_your_hand = yours && from == Zone::Stack && o.from_hand;
        if types.land && !from_your_hand {
            self.fire(p, When::LaneW4cLv(W4cLvWhen::LandEntersNotFromHand), None);
        }
        if types.creature && !token && !cast_from_your_hand {
            let before = self.triggered.len();
            let when = W4cLvWhen::NontokenCreatureEntersNotCastFromHand;
            self.fire(p, When::LaneW4cLv(when), None);
            for t in &mut self.triggered[before..] {
                t.extra = Some(id);
                t.amount = zcc as i32;
            }
        }
        self.w4clv_fire_in_graveyard(
            p,
            |g, w| matches!(w, W4cLvWhen::InGraveyardSubtypeEnters(s) if g.has_subtype(id, s)),
        );
    }

    /// Attackers were declared.
    pub(super) fn w4clv_attackers_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        if attackers
            .iter()
            .any(|&a| self.types_of(a).creature && self.types_of(a).legendary)
        {
            self.w4clv_fire_in_graveyard(self.active, |_, w| {
                w == W4cLvWhen::InGraveyardYouAttackWithLegendary
            });
        }
    }

    /// A permanent is exiled from the battlefield (`Game::w4cp1_leaving`). It's by a spell or ability
    /// while one resolves; a cost or a state-based action exiles in no one's name.
    pub(super) fn w4clv_permanent_exiled(&mut self) {
        if let Some(p) = self.resolving.as_ref().map(|r| r.item.controller) {
            self.w4clv_cards_exiled(p);
        }
    }

    /// One more card for `p`'s `CardsExiled` triggers (from `p`'s hand, or by `p`'s spell or ability):
    /// one trigger for each event, which counts them.
    pub(super) fn w4clv_cards_exiled(&mut self, p: PlayerId) {
        let event = self.w4p1.event;
        self.w4lv.exiled.retain(|e| e.2 == event);
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[n].when != When::LaneW4cLv(W4cLvWhen::CardsExiled) {
                    continue;
                }
                let kind = StackKind::Trigger(n);
                if self.w4lv.exiled.contains(&(x, n, event)) {
                    let mut waiting = self.triggered.iter_mut().rev();
                    if let Some(t) = waiting.find(|t| t.source == x && t.kind == kind) {
                        t.amount += 1;
                        continue;
                    }
                }
                self.w4lv.exiled.push((x, n, event));
                self.triggered.push(StackItem {
                    kind,
                    amount: 1,
                    source_zcc: Some(self.obj(x).zcc),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Ability `n` of `id` is being activated (`Game::snapshot_activated`).
    pub(super) fn w4clv_activated(&mut self, id: ObjId, n: usize) {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.w4lv.activated.retain(|e| e.3 == turn);
        match self
            .w4lv
            .activated
            .iter_mut()
            .find(|e| (e.0, e.1, e.2) == (id, zcc, n))
        {
            Some(e) => e.4 += 1,
            None => self.w4lv.activated.push((id, zcc, n, turn, 1)),
        }
    }

    /// Whether damage to `target` is prevented.
    pub(super) fn w4clv_prevents(&self, target: Target) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        self.w4lv.shielded.contains(&(id, self.obj(id).zcc, self.turn))
    }

    /// `StaticCondition::W4cLvCountersAtLeast`: the counters on `id`, whatever their kind.
    pub(super) fn w4clv_counters(&self, id: ObjId) -> i32 {
        self.w3ch_counters(id).iter().map(|e| e.1).sum()
    }

    // ---- effects ----

    /// Runs `effects` next, before the rest of what's resolving.
    fn w4clv_next(&mut self, effects: Fx) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// The source of `item`, if it's still the same permanent on the battlefield (CR 400.7).
    fn w4clv_source(&self, item: &StackItem) -> Option<ObjId> {
        let here = self.obj(item.source).zone == Zone::Battlefield && self.still_same_source(item);
        here.then_some(item.source)
    }

    pub(super) fn w4clv_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cLvEffect) {
        let (src, p, turn) = (item.source, item.controller, self.turn);
        match e {
            W4cLvEffect::ReturnSource { attacking } => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.w4clv_return(src, p, attacking);
                }
            }
            W4cLvEffect::ItGainsUntilYourNextTurn(keywords) => {
                let same = |c: &ObjId| {
                    self.obj(*c).zone == Zone::Battlefield && self.obj(*c).zcc as i32 == item.amount
                };
                if let Some(c) = item.extra.filter(same) {
                    let zcc = self.obj(c).zcc;
                    self.until_your_next_turn.push((c, zcc, keywords, p));
                }
            }
            W4cLvEffect::ByResolution { nth, then, otherwise } => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                self.w4lv.resolved.retain(|e| e.3 == turn);
                let mut before = self.w4lv.resolved.iter_mut();
                let n = match before.find(|e| (e.0, e.1) == (src, zcc) && e.2 == item.kind) {
                    Some(e) => {
                        e.4 += 1;
                        e.4
                    }
                    None => {
                        self.w4lv.resolved.push((src, zcc, item.kind, turn, 1));
                        1
                    }
                };
                self.w4clv_next(if n == nth { then } else { otherwise });
            }
            W4cLvEffect::IfActivatedAtNextEnd { times, trigger } => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let enough = self.w4lv.activated.iter().any(|e| {
                    (e.0, e.1, e.3) == (src, zcc, turn)
                        && item.kind == StackKind::Activated(e.2)
                        && e.4 >= times
                });
                if enough {
                    self.w4cp1_effect(item, legal, W4cP1Effect::AtNextEndStep(trigger));
                }
            }
            W4cLvEffect::SacrificeSource => {
                let yours = |&c: &ObjId| self.obj(c).controller == p && !self.cant_be_sacrificed(c);
                if let Some(c) = self.w4clv_source(item).filter(yours) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
            W4cLvEffect::SourceBecomes {
                size,
                subtypes,
                keywords,
                artifact,
            } => {
                let Some(c) = self.w4clv_source(item) else {
                    return;
                };
                let x = match size {
                    W4cLvSize::Amount => item.amount,
                    W4cLvSize::Loyalty => self.obj(c).loyalty,
                };
                let becomes = Effect::BecomeCreatureUntilEotWith {
                    power: x,
                    toughness: x,
                    subtypes,
                    keywords,
                    colors: None,
                    artifact,
                    all_creature_types: false,
                };
                self.run_effect(item, legal, becomes);
            }
            W4cLvEffect::LoyaltyPerCreatureOf(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let n = self.creatures(q).count() as i32;
                if n > 0 && self.w4clv_source(item).is_some() {
                    self.run_effect(item, legal, Effect::LoyaltySelf(n));
                }
            }
            W4cLvEffect::PreventDamageToSource => {
                if let Some(c) = self.w4clv_source(item) {
                    self.w4lv.shielded.retain(|e| e.2 == turn);
                    self.w4lv.shielded.push((c, self.obj(c).zcc, turn));
                }
            }
            W4cLvEffect::ExileAllOthers => {
                let kept = self.w4clv_source(item);
                let others = self.battlefield.iter().copied().filter(|&x| Some(x) != kept);
                let all: Vec<ObjId> = others.collect();
                for x in all {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Exile);
                    }
                }
            }
            W4cLvEffect::OpponentsSacrificeNonland => {
                self.w4clv_sacrifices(W4cLvPick {
                    options: Vec::new(),
                    left: self.opponents(p).collect(),
                    chosen: Vec::new(),
                    by: p,
                });
            }
        }
    }

    /// The card `c` returns from `p`'s graveyard to the battlefield. Attacking, `p` chooses which
    /// player, planeswalker or battle (asked if there's more than one).
    fn w4clv_return(&mut self, c: ObjId, p: PlayerId, attacking: bool) {
        if !attacking {
            return self.move_to_under(c, p);
        }
        if self.combat.is_none() {
            self.move_to_under(c, p); // no combat any more: just tapped (CR 508.4)
            if self.obj(c).zone == Zone::Battlefield {
                self.obj_mut(c).tapped = true;
            }
            return;
        }
        let (players, cards) = self.w3cf_attackable(p);
        if let ([only], []) = (&players[..], &cards[..]) {
            let only = *only;
            return self.w3cf_enter_attacking(p, c, only, None);
        }
        self.w3cf_ask(W3cFPick {
            cards,
            players,
            no: false,
            rest: vec![c],
            ..W3cFPick::new(W3cFPickKind::AttackWhat, c, p)
        });
    }

    // ---- choices ----

    /// Asks the next player what they sacrifice; once all have chosen, it's sacrificed together.
    fn w4clv_sacrifices(&mut self, mut k: W4cLvPick) {
        while !k.left.is_empty() {
            let q = k.left.remove(0);
            k.options = self
                .permanents(q)
                .filter(|&x| !self.types_of(x).land && !self.cant_be_sacrificed_by(x, k.by))
                .collect();
            match k.options[..] {
                [] => {}
                [only] => k.chosen.push((q, only)),
                _ => {
                    let source = self.resolving.as_ref().map_or(k.options[0], |r| r.item.source);
                    self.w4lv.pick = Some(k);
                    let why = LpPbWhy::W4cLvPick(W4cLvAsk::SacrificeNonland);
                    return self.ask(
                        q,
                        Decision::LpPbAsk {
                            source,
                            player: q,
                            why,
                        },
                    );
                }
            }
        }
        for &(_, c) in &k.chosen {
            self.move_to(c, Zone::Graveyard);
        }
        for (q, c) in k.chosen {
            self.sacrificed(c, q);
        }
    }

    pub(super) fn w4clv_legal(&self) -> Vec<Action> {
        match self.w4lv.pick.as_ref() {
            Some(k) => k.options.iter().copied().map(Action::Pick).collect(),
            None => vec![Action::No],
        }
    }

    pub(super) fn w4clv_decide(&mut self, player: PlayerId, a: Action) {
        let Some(mut k) = self.w4lv.pick.take() else {
            return;
        };
        if let Action::Pick(c) = a {
            k.chosen.push((player, c));
        }
        self.w4clv_sacrifices(k);
    }
}
