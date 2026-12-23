//! Push 4 core, lane "batch": combat-damage triggers for a group (CR 510.3a, 603.2c).
//!
//! "Whenever one or more [group] deal combat damage to [a player]" is one trigger,
//! [`When::W4cBatch`], read from a [`W4cBatchWhen`]: which creatures ([`W4cBatchGroup`]), whom they
//! hit ([`W4cBatchTo`]) and how often it triggers ([`W4cBatchPer`]):
//! - once for each player dealt damage ("... to a player", CR 603.2c);
//! - once however many were ("Whenever your opponents are dealt ...", "... to one or more of your
//!   opponents");
//! - once for each creature and player ("Whenever a [creature] deals ...").
//!
//! First strike and regular damage are two events (CR 510.4). Creatures dealt lethal damage in the
//! same event still count, the trigger's source included: state-based actions come later (CR
//! 704.3). Damage to a planeswalker or battle isn't damage to a player, and prevented damage isn't
//! dealt (CR 120.8, 615.6). What the group's creatures were as the damage was dealt is what counts:
//! their counters are noted just before, as the damage itself can add or remove some.
//!
//! Each trigger's `StackItem::about` is the player hit (none for the once-for-all kind), its
//! `amount` is the damage the group dealt that player (once for all: the number of players hit), and
//! its `x` names the [`Batch`] with the creatures ("those creatures", as the objects they were).
//!
//! The lane also remembers which players a group has hit, this turn and this game, for the groups
//! that some card in the game asks about ([`W4cBatchState::tracked`]).
//!
//! Every hook in the rest of the engine is behind [`W4cBatchState::on`], set when a card with one of
//! these pieces is added to the game, so any other game runs exactly as before.

use super::*;

/// Whose creatures a [`W4cBatchGroup`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBatchWhose {
    /// "... you control".
    You,
    /// Any player's.
    Anyone,
}

/// "With counters" for a [`W4cBatchGroup`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBatchCounters {
    /// One or more counters of any kind.
    Any,
    /// One or more +1/+1 counters.
    PlusOne,
}

/// Creatures (or, for noncombat damage, sources) that deal damage. Every condition set must hold.
/// Write one from [`W4cBatchGroup::YOURS`] or [`W4cBatchGroup::ANYONES`] with struct update syntax.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cBatchGroup {
    pub whose: W4cBatchWhose,
    /// Any of these subtypes; empty: any.
    pub subtypes: &'static [&'static str],
    /// None of these subtypes ("non-Human creatures").
    pub not_subtypes: &'static [&'static str],
    pub counters: Option<W4cBatchCounters>,
    /// With an Aura attached (CR 303.4).
    pub enchanted: bool,
    /// `Some(true)`: tokens; `Some(false)`: nontoken.
    pub token: Option<bool>,
    pub colorless: bool,
    pub legendary: bool,
    /// "Your commander": a commander you own, whoever controls it (CR 903.3).
    pub your_commander: bool,
    /// "Named ...".
    pub named: Option<&'static str>,
}

impl W4cBatchGroup {
    pub const ANYONES: W4cBatchGroup = W4cBatchGroup {
        whose: W4cBatchWhose::Anyone,
        subtypes: &[],
        not_subtypes: &[],
        counters: None,
        enchanted: false,
        token: None,
        colorless: false,
        legendary: false,
        your_commander: false,
        named: None,
    };
    pub const YOURS: W4cBatchGroup = W4cBatchGroup {
        whose: W4cBatchWhose::You,
        ..W4cBatchGroup::ANYONES
    };
}

/// Who is dealt the damage, from the side of the trigger's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBatchTo {
    AnyPlayer,
    Opponent,
    You,
}

/// How often one damage event triggers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBatchPer {
    /// "Whenever one or more ... to a player": once for each player.
    EachPlayer,
    /// Once, however many players; the trigger's `amount` is how many.
    AllPlayers,
    /// "Whenever a ... deals": once for each creature (its `extra`) and player.
    EachCreature,
}

/// What [`When::W4cBatch`] waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cBatchWhen {
    pub group: W4cBatchGroup,
    pub to: W4cBatchTo,
    pub per: W4cBatchPer,
    /// "Deal damage": noncombat damage too. The damage one effect deals is one event.
    pub any_damage: bool,
    /// "... to you while you're the monarch".
    pub while_monarch: bool,
}

impl W4cBatchWhen {
    /// "Whenever one or more [group] deal combat damage to a player".
    pub const fn one_or_more(group: W4cBatchGroup) -> W4cBatchWhen {
        W4cBatchWhen {
            group,
            to: W4cBatchTo::AnyPlayer,
            per: W4cBatchPer::EachPlayer,
            any_damage: false,
            while_monarch: false,
        }
    }

    /// "Whenever a [one of group] deals combat damage to a player".
    pub const fn each(group: W4cBatchGroup) -> W4cBatchWhen {
        W4cBatchWhen {
            per: W4cBatchPer::EachCreature,
            ..W4cBatchWhen::one_or_more(group)
        }
    }

    /// Once for the event, to one or more of your opponents.
    pub const fn opponents(group: W4cBatchGroup) -> W4cBatchWhen {
        W4cBatchWhen {
            to: W4cBatchTo::Opponent,
            per: W4cBatchPer::AllPlayers,
            ..W4cBatchWhen::one_or_more(group)
        }
    }
}

/// This lane's effects ([`Effect::LaneW4cBatch`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBatchEffect {
    /// "Tap those creatures and put a stun counter on each of them." (Tamiyo, Upriser Crowned)
    TapAndStunThose,
    /// "Discard that many cards": the trigger's amount.
    DiscardAmount,
    /// "[This] deals `n` damage to each other opponent": other than the player hit.
    DamageEachOtherOpponent(i32),
    /// "That player mills a card for each 1 damage dealt to them. If the player mills at least one
    /// creature card this way, you draw a card." (Anowon, the Ruin Thief)
    ThatPlayerMillsAmountDrawIfCreature,
    /// "Its controller may ...": asks the controller of the creature in `extra`; the effects after
    /// this one happen only on `Yes`.
    ItsControllerMay,
    /// Its controller draws `n` cards.
    ItsControllerDraws(u8),
    /// Its controller creates a `def` token.
    ItsControllerCreates(usize),
    /// "You may ... Do this only once each turn": asks only if this ability hasn't done it this
    /// turn; the effects after this one happen only on `Yes`, which uses up the turn's once.
    MayOnceEachTurn,
    /// `MayOnceEachTurn` answered `Yes` (queued by it).
    DoneThisTurn,
    /// "Each opponent dealt combat damage this game by [group] loses life equal to the amount of
    /// life you gained this turn." (Gollum, Obsessed Stalker)
    HitThisGameLoseLifeYouGained(&'static W4cBatchGroup),
    /// "If this card is in your graveyard, you may return it to the battlefield tapped and
    /// attacking."
    MayReturnSelfAttacking,
    /// That return (queued by it).
    ReturnSelfAttacking,
}

/// What `LpPbWhy::W4cBatchPick` asks, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBatchAsk {
    /// `source` enters attacking (CR 508.4): `ChoosePlayer` the player it attacks, or `Pick` the
    /// planeswalker or battle.
    AttackWhom,
}

/// One creature's damage to one player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub creature: ObjId,
    pub zcc: u32,
    /// Its controller as it dealt the damage.
    pub controller: PlayerId,
    pub player: PlayerId,
    pub amount: i32,
}

/// The damage one trigger is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Batch {
    /// `StackItem::x` of the trigger.
    pub id: u8,
    /// The turn it was dealt in: no trigger outlives its turn on the stack.
    pub turn: u32,
    pub hits: Vec<Hit>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBatchState {
    /// A card with one of this lane's pieces is in the game (never cleared).
    pub on: bool,
    /// The groups some card in the game asks about later.
    pub tracked: Vec<&'static W4cBatchGroup>,
    /// (index in `tracked`, a player it dealt combat damage to, the last turn it did).
    pub history: Vec<(usize, PlayerId, u32)>,
    /// This turn's triggers' damage: at most the latest 255, numbered from 1 around again.
    pub batches: Vec<Batch>,
    last_batch: u8,
    /// The noncombat batches the running effect opened: its later damage joins them.
    open: Vec<u8>,
    /// Creatures as the combat damage about to be dealt finds them: (creature, has a counter, has a
    /// +1/+1 counter).
    before: Vec<(ObjId, bool, bool)>,
    /// (source, its zone-change count, trigger number, turn) that did its "only once each turn".
    done: Vec<(ObjId, u32, usize, u32)>,
    /// "Choose one that hasn't been chosen this turn": each such source's zone-change count as it
    /// last triggered.
    modal: Vec<(ObjId, u32)>,
    /// Who last controlled each permanent that has left the battlefield.
    left: Vec<(ObjId, PlayerId)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cbatch_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            for t in &f.triggers {
                self.w4cbatch.on |= matches!(
                    t.when,
                    When::W4cBatch(_) | When::W4cBatchYouAttackWithCommanderFromGraveyard
                );
                for e in &t.ability.effects {
                    if let Effect::LaneW4cBatch(e) = e {
                        self.w4cbatch.on = true;
                        if let W4cBatchEffect::HitThisGameLoseLifeYouGained(g) = e {
                            self.w4cbatch.track(g);
                        }
                    }
                }
            }
            for a in &f.activated {
                if let Some(g) = a.w4c_batch_opponent_hit_by {
                    self.w4cbatch.on = true;
                    self.w4cbatch.track(g);
                }
            }
        }
    }

    // ---- hooks ----

    /// Combat damage is about to be dealt by the sources in `assigned`: notes which have counters.
    pub(super) fn w4cbatch_before_combat_damage(&mut self, assigned: &[(ObjId, Target, i32)]) {
        self.w4cbatch.before.clear();
        for &(c, _, _) in assigned {
            if self.w4cbatch.before.iter().any(|e| e.0 == c) {
                continue;
            }
            let (any, plus) = self.w4cbatch_counters(c);
            self.w4cbatch.before.push((c, any, plus));
        }
    }

    /// Combat damage was dealt: `Game::events` from `from` on. Before the monarch passes, and before
    /// state-based actions.
    pub(super) fn w4cbatch_combat_damage(&mut self, from: usize) {
        let mut hits: Vec<Hit> = Vec::new();
        for e in &self.events[from..] {
            let Event::Damage {
                source,
                target: Target::Player(player),
                amount,
            } = *e
            else {
                continue;
            };
            if amount <= 0 || !self.types_of(source).creature {
                continue;
            }
            match hits
                .iter_mut()
                .find(|h| h.creature == source && h.player == player)
            {
                Some(h) => h.amount += amount,
                None => hits.push(self.w4cbatch_hit(source, player, amount)),
            }
        }
        if !hits.is_empty() {
            for k in 0..self.w4cbatch.tracked.len() {
                let g = self.w4cbatch.tracked[k];
                for h in &hits {
                    if self.w4cbatch_in(g, h, h.controller) {
                        self.w4cbatch.note(k, h.player, self.turn);
                    }
                }
            }
            self.w4cbatch_fire(&hits, true);
        }
        self.w4cbatch.before.clear();
    }

    /// `source` dealt noncombat damage to `target` (`Game::deal_damage`).
    pub(super) fn w4cbatch_noncombat_damage(&mut self, source: ObjId, target: Target, amount: i32) {
        // A spell isn't a permanent "you control". A source that has left the battlefield is as it
        // last existed there (CR 608.2h).
        if let (Target::Player(q), true) = (target, amount > 0 && self.obj(source).zone != Zone::Stack) {
            let hit = self.w4cbatch_hit(source, q, amount);
            self.w4cbatch_fire(&[hit], false);
        }
    }

    /// `id` left the battlefield, where `controller` controlled it.
    pub(super) fn w4cbatch_left(&mut self, id: ObjId, controller: PlayerId) {
        self.w4cbatch.left.retain(|e| e.0 != id);
        self.w4cbatch.left.push((id, controller));
    }

    /// Another effect begins: the damage it deals is another event.
    pub(super) fn w4cbatch_next_effect(&mut self) {
        self.w4cbatch.open.clear();
    }

    /// Attackers were declared: "Whenever you attack with your commander", from the graveyard (CR
    /// 508.1; a creature put onto the battlefield attacking was never declared, CR 508.4).
    pub(super) fn w4cbatch_attackers_declared(&mut self) {
        let p = self.active;
        let with_commander = self.combat.as_ref().is_some_and(|c| {
            c.attackers
                .iter()
                .any(|&a| self.is_commander(a) && self.obj(a).owner == p)
        });
        if !with_commander {
            return;
        }
        for card in self.players[p].graveyard.clone() {
            for n in 0..self.def_of(card).triggers.len() {
                if self.def_of(card).triggers[n].when == When::W4cBatchYouAttackWithCommanderFromGraveyard {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(card, p)
                    });
                }
            }
        }
    }

    /// "Activate only if an opponent was dealt combat damage by a [group] this turn": whether `p`
    /// may activate an ability with this requirement (none: yes).
    pub(super) fn w4cbatch_may_activate(&self, p: PlayerId, by: Option<&'static W4cBatchGroup>) -> bool {
        by.is_none_or(|g| {
            self.w4cbatch
                .hit_by(g)
                .any(|(q, turn)| q != p && turn == self.turn)
        })
    }

    // ---- triggers ----

    fn w4cbatch_hit(&self, creature: ObjId, player: PlayerId, amount: i32) -> Hit {
        let o = self.obj(creature);
        // A source that has left was its last controller's (CR 608.2h), not its owner's.
        let last = self
            .w4cbatch
            .left
            .iter()
            .find(|e| e.0 == creature && o.zone != Zone::Battlefield);
        Hit {
            creature,
            zcc: o.zcc,
            controller: last.map_or(o.controller, |e| e.1),
            player,
            amount,
        }
    }

    /// Whether `c` has a counter, and a +1/+1 counter, now.
    fn w4cbatch_counters(&self, c: ObjId) -> (bool, bool) {
        let any = self.has_counter(c) || !self.counter_kinds_on(c).is_empty() || self.obj(c).void_counter;
        (any, self.obj(c).counters > 0)
    }

    /// Whether `h`'s creature is one of group `g` for player `you`.
    fn w4cbatch_in(&self, g: &W4cBatchGroup, h: &Hit, you: PlayerId) -> bool {
        let (c, o) = (h.creature, self.obj(h.creature));
        if g.whose == W4cBatchWhose::You && h.controller != you {
            return false;
        }
        if g.your_commander && !(self.is_commander(c) && o.owner == you) {
            return false;
        }
        if g.named
            .is_some_and(|name| o.face_down || self.def_of(c).name != name)
        {
            return false; // a face-down creature has no name (CR 708.2a)
        }
        if g.token.is_some_and(|t| t != self.is_token(c)) {
            return false;
        }
        if g.legendary && !self.types_of(c).legendary {
            return false;
        }
        if g.colorless && self.colors_of(c).iter().any(|&x| x) {
            return false;
        }
        if let Some(kind) = g.counters {
            let (any, plus) = self
                .w4cbatch
                .before
                .iter()
                .find(|e| e.0 == c)
                .map_or_else(|| self.w4cbatch_counters(c), |e| (e.1, e.2));
            let has = match kind {
                W4cBatchCounters::Any => any,
                W4cBatchCounters::PlusOne => plus,
            };
            if !has {
                return false;
            }
        }
        if g.enchanted
            && !self
                .battlefield
                .iter()
                .any(|&a| self.obj(a).attached_to == Some((c, h.zcc)) && self.has_subtype(a, "Aura"))
        {
            return false;
        }
        // Subtypes it had only on the battlefield, too, if it has left.
        let has = |s: &&'static str| {
            self.has_subtype(c, s) || (o.zone != Zone::Battlefield && o.last_subtypes.contains(s))
        };
        (g.subtypes.is_empty() || g.subtypes.iter().any(has)) && !g.not_subtypes.iter().any(has)
    }

    /// Puts the triggers for one damage event into the waiting list.
    fn w4cbatch_fire(&mut self, hits: &[Hit], combat: bool) {
        let mut watchers: Vec<(ObjId, usize, &'static W4cBatchWhen)> = Vec::new();
        for &x in &self.battlefield {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if let When::W4cBatch(w) = t.when {
                    if (combat || w.any_damage) && !self.lost_abilities(x) {
                        watchers.push((x, n, w));
                    }
                }
            }
        }
        for (x, n, w) in watchers {
            let you = self.obj(x).controller;
            if w.while_monarch && self.monarch.is_none_or(|(m, _)| m != you) {
                continue;
            }
            let of_group: Vec<Hit> = hits
                .iter()
                .copied()
                .filter(|h| match w.to {
                    W4cBatchTo::AnyPlayer => true,
                    W4cBatchTo::Opponent => h.player != you,
                    W4cBatchTo::You => h.player == you,
                })
                .filter(|h| self.w4cbatch_in(&w.group, h, you))
                .collect();
            if of_group.is_empty() {
                continue;
            }
            self.w4cbatch_new_modal_object(x);
            match w.per {
                W4cBatchPer::AllPlayers => self.w4cbatch_push(x, n, you, None, of_group, combat),
                W4cBatchPer::EachPlayer => {
                    let mut players: Vec<PlayerId> = Vec::new();
                    for h in &of_group {
                        if !players.contains(&h.player) {
                            players.push(h.player);
                        }
                    }
                    let (n_seats, active) = (self.n_players(), self.active);
                    players.sort_by_key(|&q| (q + n_seats - active) % n_seats);
                    for q in players {
                        let to_q = of_group.iter().copied().filter(|h| h.player == q).collect();
                        self.w4cbatch_push(x, n, you, Some(q), to_q, combat);
                    }
                }
                W4cBatchPer::EachCreature => {
                    for h in of_group {
                        self.w4cbatch_push(x, n, you, Some(h.player), vec![h], combat);
                        if let Some(t) = self.triggered.last_mut() {
                            t.extra = Some(h.creature);
                        }
                    }
                }
            }
        }
    }

    /// One trigger, number `n` of `x`, for `hits`. Noncombat damage joins the trigger that the same
    /// effect's earlier damage made, if there is one (CR 603.2c: one event).
    fn w4cbatch_push(
        &mut self,
        x: ObjId,
        n: usize,
        you: PlayerId,
        about: Option<PlayerId>,
        hits: Vec<Hit>,
        combat: bool,
    ) {
        if !combat {
            let open = self.triggered.iter().position(|t| {
                t.source == x
                    && t.kind == StackKind::Trigger(n)
                    && t.about == about
                    && t.extra.is_none()
                    && self.w4cbatch.open.contains(&t.x)
            });
            if let Some(i) = open {
                let id = self.triggered[i].x;
                if let Some(b) = self.w4cbatch.batches.iter_mut().find(|b| b.id == id) {
                    b.hits.extend(hits);
                    self.triggered[i].amount = b.amount(about);
                    return;
                }
            }
        }
        let batch = self.w4cbatch.open_batch(hits, self.turn);
        let (id, amount) = (batch.id, batch.amount(about));
        if !combat {
            self.w4cbatch.open.push(id);
        }
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            about,
            amount,
            x: id,
            ..Game::casting(x, you)
        });
    }

    /// "Choose one that hasn't been chosen this turn": `Game::modes_chosen` goes by card, but a
    /// permanent that left and came back is a new object with nothing chosen (CR 400.7).
    fn w4cbatch_new_modal_object(&mut self, x: ObjId) {
        if !self.def_of(x).modes_once_each_turn {
            return;
        }
        let zcc = self.obj(x).zcc;
        match self.w4cbatch.modal.iter_mut().find(|e| e.0 == x) {
            Some(e) if e.1 == zcc => {}
            Some(e) => {
                e.1 = zcc;
                self.modes_chosen.retain(|m| m.0 != x);
            }
            None => self.w4cbatch.modal.push((x, zcc)),
        }
    }

    // ---- effects ----

    /// The damage `item`'s trigger is about.
    fn w4cbatch_hits(&self, item: &StackItem) -> Vec<Hit> {
        self.w4cbatch
            .batches
            .iter()
            .find(|b| b.id == item.x)
            .map_or_else(Vec::new, |b| b.hits.clone())
    }

    /// The controller of the creature `item`'s trigger is about: now, or as it dealt the damage if
    /// it's gone (CR 608.2h). `None` if that player has left the game.
    fn w4cbatch_its_controller(&self, item: &StackItem) -> Option<PlayerId> {
        let h = self.w4cbatch_hits(item).first().copied()?;
        let o = self.obj(h.creature);
        let q = if o.zone == Zone::Battlefield && o.zcc == h.zcc {
            o.controller
        } else {
            h.controller
        };
        (!self.has_left(q)).then_some(q)
    }

    pub(super) fn w4cbatch_effect(&mut self, item: &StackItem, e: W4cBatchEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cBatchEffect::TapAndStunThose => {
                let mut those: Vec<ObjId> = Vec::new();
                for h in self.w4cbatch_hits(item) {
                    let o = self.obj(h.creature);
                    if o.zone == Zone::Battlefield
                        && o.zcc == h.zcc
                        && !self.phased_out_now(h.creature)
                        && !those.contains(&h.creature)
                    {
                        those.push(h.creature);
                    }
                }
                for &c in &those {
                    self.become_tapped(c);
                }
                for c in those {
                    // As `Effect::TapAndStun`.
                    let q = self.obj(c).controller;
                    let n = self.doubling(q);
                    self.obj_mut(c).stun += n;
                    self.counters_placed(q, n);
                    self.counter_put_on(c);
                }
            }
            W4cBatchEffect::DiscardAmount => {
                let n = (item.amount.max(0) as usize).min(self.players[p].hand.len());
                if n > 0 {
                    self.ask(
                        p,
                        Decision::Discard {
                            left: n as u8, // at most the number of opponents
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
            W4cBatchEffect::DamageEachOtherOpponent(n) => {
                for q in self.opponents(p) {
                    if Some(q) != item.about {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W4cBatchEffect::ThatPlayerMillsAmountDrawIfCreature => {
                let Some(q) = item.about.filter(|&q| !self.has_left(q)) else {
                    return;
                };
                let milled = self.mill(q, item.amount.max(0) as usize);
                if milled.iter().any(|&c| self.def_of(c).types.creature) {
                    self.draws_with_dredge(vec![(p, 1)], false);
                }
            }
            W4cBatchEffect::ItsControllerMay => match self.w4cbatch_its_controller(item) {
                Some(q) => self.ask(q, Decision::May),
                None => self.w4cbatch_stop(),
            },
            W4cBatchEffect::ItsControllerDraws(n) => {
                if let Some(q) = self.w4cbatch_its_controller(item) {
                    self.draws_with_dredge(vec![(q, n as u32)], false);
                }
            }
            W4cBatchEffect::ItsControllerCreates(def) => {
                if let Some(q) = self.w4cbatch_its_controller(item) {
                    self.create_token(q, def);
                }
            }
            W4cBatchEffect::MayOnceEachTurn => {
                let key = self.w4cbatch_once_key(item);
                if self.w4cbatch.done.contains(&key) {
                    return self.w4cbatch_stop();
                }
                self.w4cbatch_queue(W4cBatchEffect::DoneThisTurn);
                self.ask(p, Decision::May);
            }
            W4cBatchEffect::DoneThisTurn => {
                let (key, turn) = (self.w4cbatch_once_key(item), self.turn);
                self.w4cbatch.done.retain(|d| d.3 == turn);
                self.w4cbatch.done.push(key);
            }
            W4cBatchEffect::HitThisGameLoseLifeYouGained(g) => {
                let n = self.life_gained_this_turn[p];
                if n <= 0 {
                    return;
                }
                for q in self.opponents(p) {
                    if self.w4cbatch.hit_by(g).any(|(hit, _)| hit == q) {
                        self.lose_life(q, n);
                    }
                }
            }
            W4cBatchEffect::MayReturnSelfAttacking => {
                // CR 603.4: "if this card is in your graveyard", checked again. A card that left and
                // came back is a new object (CR 400.7).
                if self.obj(src).zone != Zone::Graveyard || !self.still_same_source(item) {
                    return self.w4cbatch_stop();
                }
                self.w4cbatch_queue(W4cBatchEffect::ReturnSelfAttacking);
                self.ask(p, Decision::May);
            }
            W4cBatchEffect::ReturnSelfAttacking => {
                let options = self.w4cbatch_attackable(p);
                if options.len() > 1 {
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::W4cBatchPick(W4cBatchAsk::AttackWhom),
                        },
                    );
                } else {
                    self.w4cbatch_enter_attacking(src, p, options.first().copied());
                }
            }
        }
    }

    /// The rest of the resolving ability doesn't happen.
    fn w4cbatch_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    /// `e` is the resolving ability's next effect.
    fn w4cbatch_queue(&mut self, e: W4cBatchEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cBatch(e));
        }
    }

    fn w4cbatch_once_key(&self, item: &StackItem) -> (ObjId, u32, usize, u32) {
        let n = match item.kind {
            StackKind::Trigger(n) => n,
            _ => usize::MAX,
        };
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        (item.source, zcc, n, self.turn)
    }

    /// What a creature `p` puts onto the battlefield attacking may attack (CR 508.4): a defending
    /// player, or a planeswalker they control or battle they protect. Rules about what can attack
    /// whom don't matter: it isn't declared as an attacker. Nothing outside `p`'s combat.
    fn w4cbatch_attackable(&self, p: PlayerId) -> Vec<Action> {
        if self.combat.is_none() || p != self.active {
            return Vec::new();
        }
        let defending: Vec<PlayerId> = if self.multi_combat_now() {
            self.opponents(p).collect()
        } else {
            vec![self.defender()]
        };
        let mut v = Vec::new();
        for q in defending {
            v.push(Action::ChoosePlayer(q));
            v.extend(
                self.permanents(q)
                    .filter(|&w| self.types_of(w).planeswalker)
                    .map(Action::Pick),
            );
            v.extend(
                self.battlefield
                    .iter()
                    .copied()
                    .filter(|&b| self.types_of(b).battle && self.battle_protector(b) == Some(q))
                    .map(Action::Pick),
            );
        }
        v
    }

    /// Card `c` in a graveyard enters under `p`'s control tapped and attacking what `at` says; just
    /// tapped if there's nothing to attack (CR 508.4a).
    fn w4cbatch_enter_attacking(&mut self, c: ObjId, p: PlayerId, at: Option<Action>) {
        let (player, walker) = match at {
            Some(Action::ChoosePlayer(q)) => (Some(q), None),
            Some(Action::Pick(w)) => {
                let q = self.battle_protector(w).unwrap_or(self.obj(w).controller);
                (Some(q), Some(w))
            }
            _ => (None, None),
        };
        self.move_to_under(c, p);
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        self.obj_mut(c).tapped = true;
        if !self.types_of(c).creature {
            return; // CR 508.4a
        }
        let multi = self.multi_combat_now();
        if let (Some(q), Some(combat)) = (player, self.combat.as_mut()) {
            combat.attackers.push(c);
            if multi {
                combat.attacked.push((c, q));
            }
            if let Some(w) = walker {
                combat.at_planeswalker.push((c, w));
            }
        }
    }

    // ---- the question ----

    /// The legal answers to `LpPbWhy::W4cBatchPick`, asked of `player`.
    pub(super) fn w4cbatch_legal(&self, player: PlayerId, ask: W4cBatchAsk) -> Vec<Action> {
        match ask {
            W4cBatchAsk::AttackWhom => self.w4cbatch_attackable(player),
        }
    }

    /// `LpPbWhy::W4cBatchPick`, asked about `source`, answered with `a`.
    pub(super) fn w4cbatch_answer(&mut self, source: ObjId, player: PlayerId, ask: W4cBatchAsk, a: Action) {
        match ask {
            W4cBatchAsk::AttackWhom => self.w4cbatch_enter_attacking(source, player, Some(a)),
        }
    }
}

impl Batch {
    /// `StackItem::amount`: the damage dealt to the player the trigger is about, or how many players
    /// were dealt damage.
    fn amount(&self, about: Option<PlayerId>) -> i32 {
        if about.is_some() {
            return self.hits.iter().map(|h| h.amount).sum();
        }
        let mut seen = [false; MAX_SEATS];
        for h in &self.hits {
            seen[h.player] = true;
        }
        seen.iter().filter(|&&s| s).count() as i32
    }
}

impl W4cBatchState {
    fn track(&mut self, g: &'static W4cBatchGroup) {
        debug_assert!(
            g.whose == W4cBatchWhose::Anyone && !g.your_commander,
            "a tracked group can't depend on who asks"
        );
        if !self.tracked.contains(&g) {
            self.tracked.push(g);
        }
    }

    /// Tracked group `k` dealt combat damage to `q` on turn `turn`.
    fn note(&mut self, k: usize, q: PlayerId, turn: u32) {
        match self.history.iter_mut().find(|e| e.0 == k && e.1 == q) {
            Some(e) => e.2 = turn,
            None => self.history.push((k, q, turn)),
        }
    }

    /// The players group `g` has dealt combat damage to this game, with the last turn it did.
    fn hit_by(&self, g: &'static W4cBatchGroup) -> impl Iterator<Item = (PlayerId, u32)> + '_ {
        self.history
            .iter()
            .filter(move |e| self.tracked[e.0] == g)
            .map(|e| (e.1, e.2))
    }

    fn open_batch(&mut self, hits: Vec<Hit>, turn: u32) -> &Batch {
        self.last_batch = if self.last_batch == u8::MAX {
            1
        } else {
            self.last_batch + 1
        };
        let id = self.last_batch;
        self.batches.retain(|b| b.id != id && b.turn == turn);
        self.batches.push(Batch { id, turn, hits });
        self.batches.last().expect("just added")
    }
}
