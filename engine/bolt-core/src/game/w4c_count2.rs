//! Push 4 core, lane count2: the counts lane A (game/w3c_a.rs) doesn't have.
//!
//! - [`W4cCount2Count`]: more numbers, each usable wherever a [`W3cACount`] is
//!   ([`W4cCount2Count::count`]).
//! - [`W4cCount2Ext::enters_x`], for now (see the end of the file): "when this enters" abilities
//!   whose X is the X it was cast with, or the times it was kicked (CR 107.3m). The number is fixed
//!   as the ability triggers, so it's still right once the permanent has left. [enters-x]
//! - [`W4cCount2Effect`]: a required sacrifice whose creature is counted afterwards, discards counted
//!   by mana value, sacrifices by several players as one event, and a few effects that take a count.
//!
//! Hooks in game.rs are behind [`W4cCount2State`]'s flags, which only a card with a
//! [`W4cCount2Ext`] or one of these effects sets: any other game runs exactly as before.

use super::w3c_a::W3cACount;
use super::*;

/// Several players, for this lane's counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount2Who {
    Opponents,
    Everyone,
}

/// A number the game can be asked for, taken when lane A's are (see w3c_a.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount2Count {
    /// The greatest value of the count among these players; in it `W3cAWho::Each` is that player.
    GreatestAmong(W4cCount2Who, &'static W3cACount),
    /// The first less the second.
    Less(&'static W3cACount, &'static W3cACount),
    /// 1 if the ability's X is at least this, else 0.
    XAtLeast(u8),
    /// Players who lost life this turn, whatever they gained; those who left since included.
    PlayersWhoLostLife,
    /// The most cards any one opponent has drawn this turn, opponents who left included (ruling on
    /// Thought Sponge).
    GreatestDrawnByAnOpponent,
    /// The greatest mana value among your commanders, wherever they are.
    CommanderManaValue,
    /// Nonland cards in the graveyard of the player in this slot that were put there from the
    /// battlefield this turn.
    NonlandsPutInGraveyardFromBattlefield(u8),
    /// Creatures put into your graveyard from the battlefield this turn, tokens included. The card
    /// sets lane A's `counts_deaths`.
    CreaturesPutInYourGraveyard,
    /// Basic land types among lands you control.
    Domain,
    /// The power of the creature sacrificed by this resolution's
    /// [`W4cCount2Effect::SacrificeCreature`], as it last was.
    SacrificedPower,
    /// Its toughness.
    SacrificedToughness,
    /// How many cards this resolution's `DiscardHand` or `DiscardOne` discarded.
    DiscardedThisWay,
    /// Their total mana value.
    DiscardedManaValue,
    /// Your opponents who control at least this many more lands than you.
    OpponentsAheadInLands(u8),
    /// Spells you've cast this turn from anywhere other than your hand. The card sets `counts_casts`.
    SpellsCastNotFromHand,
}

impl W4cCount2Count {
    /// This as one of lane A's counts. Each different one is kept once, for good.
    pub fn count(self) -> W3cACount {
        static ALL: std::sync::Mutex<Vec<&'static W4cCount2Count>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&c) = all.iter().find(|c| ***c == self) {
            return W3cACount::LaneW4cCount2(c);
        }
        let c: &'static W4cCount2Count = Box::leak(Box::new(self));
        all.push(c);
        W3cACount::LaneW4cCount2(c)
    }
}

/// This lane's effects ([`Effect::LaneW4cCount2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount2Effect {
    /// Sacrifice a creature other than the source: required if you can (CR 701.21a). If you can't,
    /// the rest of the ability doesn't happen; with `else_lose` above 0 you tap the source and lose
    /// that much life instead.
    SacrificeCreature { else_lose: i32 },
    /// "When you do, ...": the source's trigger `n`, with the count now as its amount.
    Reflexive(usize, W3cACount),
    /// Each opponent chooses that many creatures they control, in turn order; then all of them are
    /// sacrificed.
    OpponentsSacrifice(W3cACount),
    /// The rest of `OpponentsSacrifice`.
    OpponentsSacrificeNext,
    /// Discard your hand.
    DiscardHand,
    /// Discard a card of your choice.
    DiscardOne,
    /// The source deals that much damage to the target in this slot, if it's still there.
    Damage(u8, W3cACount),
    /// Destroy each creature with exactly this mana value.
    DestroyCreaturesWithManaValue(W3cACount),
    /// Reveal the top card of your library and put it into your hand; you gain life equal to its
    /// mana value.
    RevealTopToHandGainManaValue,
    /// That many soul counters on the source.
    SoulCounters(W3cACount),
    /// Land creatures you control get +n/+n until end of turn.
    PumpLandCreatures(W3cACount),
    /// That much mana in any combination of colors. An ability with it is a mana ability.
    ManaAnyCombination(W3cACount),
    /// Search your library for up to that many basic lands, put them onto the battlefield, then
    /// shuffle. With none you still search and shuffle.
    SearchBasics(W3cACount),
    /// Each player for whom the count (`W3cAWho::Each`) is above 0 does that with their own number,
    /// the lands entering tapped. Every number is taken before the first search; in turn order.
    EachSearchesBasicsTapped(W3cACount),
    /// The next of those searches.
    SearchBasicsNext,
    /// Search your library for any number of lands, exile them, then shuffle.
    SearchLandsToExile,
    /// The rest of `SearchLandsToExile`: if you searched, the source's base power and toughness
    /// each become the number of cards exiled.
    ExileFoundSetBasePt,
    /// Exile the creature in slot 0; you draw cards equal to its power; at the beginning of your next
    /// upkeep, the source's trigger with this number returns it.
    ExileDrawPowerReturnNextUpkeep(usize),
    /// That trigger: return the card under its owner's control. If you don't, the rest doesn't happen.
    ReturnExiled,
    /// "Discard cards equal to that creature's toughness", after `ReturnExiled`.
    DiscardReturnedToughness,
    /// Until end of turn, the source's power and toughness are each the number of creature cards in
    /// its controller's graveyard, as it changes; after `Effect::BecomeCreatureUntilEotWith`.
    PtIsYourGraveyardCreatures,
}

impl W4cCount2Effect {
    /// This as an [`Effect`]. The payload is shared, as `W3cAEffect::effect`'s.
    pub fn effect(self) -> Effect {
        static ALL: std::sync::Mutex<Vec<&'static W4cCount2Effect>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&e) = all.iter().find(|e| ***e == self) {
            return Effect::LaneW4cCount2(e);
        }
        let e: &'static W4cCount2Effect = Box::leak(Box::new(self));
        all.push(e);
        Effect::LaneW4cCount2(e)
    }
}

/// This lane's pieces of a [`CardDef`] (`CardDef::subsystems`'s `w4c_count2`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCount2Ext {
    pub enters_x: Option<W4cCount2EntersX>, // [enters-x]
    /// It has a [`W4cCount2Effect::SacrificeCreature`]: sacrifices are noted.
    pub counts_sacrificed: bool,
    /// It counts [`W4cCount2Count::SpellsCastNotFromHand`]: casts are noted.
    pub counts_casts: bool,
}

/// A card to return at a player's next upkeep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCount2Return {
    pub player: PlayerId,
    /// (turn, upkeep of that turn) as it was exiled: a later upkeep of the player's is the next one.
    pub since: (u32, u8),
    /// The trigger: its source and number there.
    pub source: ObjId,
    pub trigger: usize,
    /// The exiled card and its zone-change count.
    pub card: ObjId,
    pub zcc: u32,
}

/// [`W4cCount2Effect::OpponentsSacrifice`] in progress.
#[derive(Clone, Debug)]
pub struct W4cCount2Picks {
    /// The players still to choose, in turn order.
    pub waiting: VecDeque<PlayerId>,
    /// How many creatures each one sacrifices.
    pub n: u8,
    /// The creatures chosen so far.
    pub chosen: Vec<(PlayerId, ObjId)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCount2State {
    /// [enters-x] Some object has been a card with `enters_x` (never cleared).
    pub enters: bool,
    /// Some object has been a card with `counts_sacrificed` (never cleared; `Game::note_def_gates`).
    pub sacrifices: bool,
    /// [enters-x] Permanents whose [`Condition::W4cCount2XAtLeast`] ability triggered.
    pub met: Vec<ObjId>,
    /// The last creature sacrificed: its power and toughness.
    pub sacrificed: Option<(i32, i32)>,
    /// `Decision::SacrificeAnother` is asked by `SacrificeCreature`.
    pub asking: bool,
    /// The hand before the last discard: (card, its zone-change count).
    pub hand: Vec<(ObjId, u32)>,
    pub picks: Option<W4cCount2Picks>,
    /// Some object has been a card with `counts_casts` (never cleared).
    pub casts: bool,
    /// (turn, player) of each spell cast this turn from anywhere but its caster's hand.
    pub cast_elsewhere: Vec<(u32, PlayerId)>,
    /// The basic land searches still to come: (player, how many).
    pub searches: VecDeque<(PlayerId, u8)>,
    /// Their lands enter tapped.
    pub searches_tapped: bool,
    pub returns: Vec<W4cCount2Return>,
    /// (permanent, its zone-change count, turn) of `PtIsYourGraveyardCreatures`.
    pub animated: Vec<(ObjId, u32, u32)>,
}

impl Game {
    /// Sets this lane's gates for card `def` and its back (`Game::note_def_gates`).
    pub(super) fn w4c_count2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for e in std::iter::once(d)
            .chain(d.back.as_deref())
            .filter_map(|d| d.subsystems.w4c_count2.as_deref())
        {
            self.w4c_count2.enters |= e.enters_x.is_some(); // [enters-x]
            self.w4c_count2.sacrifices |= e.counts_sacrificed;
            self.w4c_count2.casts |= e.counts_casts;
        }
    }

    // ---- Counts ----

    /// `W3cACount::LaneW4cCount2`, not yet clamped at 0.
    pub(super) fn w4c_count2_count(
        &self,
        c: &W4cCount2Count,
        you: PlayerId,
        source: ObjId,
        item: Option<(&StackItem, &[bool])>,
        each: Option<PlayerId>,
    ) -> i32 {
        let of = |c: &W3cACount, each| self.w4c_count2_w3ca_count(*c, you, source, item, each);
        let discarded = || {
            self.w4c_count2
                .hand
                .iter()
                .filter(|&&(x, zcc)| self.obj(x).zcc != zcc)
                .map(|&(x, _)| x)
        };
        match *c {
            W4cCount2Count::GreatestAmong(who, c) => self
                .w4c_count2_players(who, you)
                .into_iter()
                .map(|q| of(c, Some(q)))
                .max()
                .unwrap_or(0),
            W4cCount2Count::Less(a, b) => of(a, each).saturating_sub(of(b, each)),
            W4cCount2Count::XAtLeast(n) => i32::from(item.is_some_and(|(i, _)| i.x >= n)),
            W4cCount2Count::PlayersWhoLostLife => (0..self.n_players())
                .filter(|&q| self.life_lost_now(q) > 0)
                .count() as i32,
            W4cCount2Count::GreatestDrawnByAnOpponent => (0..self.n_players())
                .filter(|&q| q != you)
                .map(|q| self.draws_this_turn[q] as i32)
                .max()
                .unwrap_or(0),
            W4cCount2Count::CommanderManaValue => [self.commanders[you], self.partners[you]]
                .into_iter()
                .flatten()
                .map(|x| self.w4c_count2_mana_value(x))
                .max()
                .unwrap_or(0),
            W4cCount2Count::NonlandsPutInGraveyardFromBattlefield(slot) => {
                let slot = slot as usize;
                let chosen = item
                    .filter(|(_, legal)| legal.get(slot).copied().unwrap_or(false))
                    .and_then(|(i, _)| i.targets.get(slot));
                let Some(&Chosen::Player(q)) = chosen else {
                    return 0;
                };
                self.players[q]
                    .graveyard
                    .iter()
                    .filter(|&&x| {
                        let o = self.obj(x);
                        !self.is_token(x)
                            && !self.types_of(x).land
                            && o.graveyard_from_battlefield
                            && o.graveyard_turn == self.turn
                    })
                    .count() as i32
            }
            W4cCount2Count::CreaturesPutInYourGraveyard => self
                .w3ca
                .died
                .iter()
                .filter(|&&(turn, _, _, owner)| turn == self.turn && owner == you)
                .count() as i32,
            W4cCount2Count::Domain => i32::from(self.lppa_domain(you)),
            W4cCount2Count::SacrificedPower => self.w4c_count2.sacrificed.map_or(0, |s| s.0),
            W4cCount2Count::SacrificedToughness => self.w4c_count2.sacrificed.map_or(0, |s| s.1),
            W4cCount2Count::DiscardedThisWay => discarded().count() as i32,
            W4cCount2Count::DiscardedManaValue => {
                discarded().map(|x| self.def_of(x).cost.mana_value() as i32).sum()
            }
            W4cCount2Count::OpponentsAheadInLands(by) => {
                let lands = |q| self.permanents(q).filter(|&x| self.types_of(x).land).count();
                let least = lands(you) + by as usize;
                self.opponents(you).filter(|&q| lands(q) >= least).count() as i32
            }
            W4cCount2Count::SpellsCastNotFromHand => self
                .w4c_count2
                .cast_elsewhere
                .iter()
                .filter(|&&e| e == (self.turn, you))
                .count() as i32,
        }
    }

    fn w4c_count2_players(&self, who: W4cCount2Who, you: PlayerId) -> Vec<PlayerId> {
        match who {
            W4cCount2Who::Opponents => self.opponents(you).collect(),
            W4cCount2Who::Everyone => std::iter::once(you).chain(self.opponents(you)).collect(),
        }
    }

    /// `who`, from the active player on in turn order (CR 101.4).
    fn w4c_count2_turn_order(&self, who: W4cCount2Who, you: PlayerId) -> VecDeque<PlayerId> {
        let players = self.w4c_count2_players(who, you);
        self.apnap().filter(|q| players.contains(q)).collect()
    }

    /// The mana value of `id`, the X of a spell on the stack included (CR 202.3e).
    fn w4c_count2_mana_value(&self, id: ObjId) -> i32 {
        if self.obj(id).eternalized {
            return 0; // no mana cost
        }
        let cost = self.def_of(id).cost;
        let x = if self.obj(id).zone == Zone::Stack {
            self.obj(id).x
        } else {
            0
        };
        (cost.mana_value() + cost.x as u32 * x as u32) as i32
    }

    /// The count for `item`, at least 0.
    fn w4c_count2_n(&self, c: W3cACount, item: &StackItem, legal: &[bool]) -> i32 {
        self.w4c_count2_w3ca_count(c, item.controller, item.source, Some((item, legal)), None)
            .max(0)
    }

    // ---- Sacrifices ----

    /// `id` was just sacrificed (`Game::sacrificed`).
    pub(super) fn w4c_count2_sacrificed(&mut self, id: ObjId) {
        let o = self.obj(id);
        self.w4c_count2.sacrificed = Some((o.last_power, o.last_toughness));
        self.w4c_count2.asking = false;
    }

    /// Whether `Decision::SacrificeAnother` may offer `a` while `SacrificeCreature` asks it.
    pub(super) fn w4c_count2_may_sacrifice(&self, a: &Action) -> bool {
        match a {
            Action::Pick(c) => !self.cant_be_sacrificed(*c),
            _ => true,
        }
    }

    /// The creatures `p` may still choose for `OpponentsSacrifice`.
    fn w4c_count2_pickable(&self, p: PlayerId) -> Vec<ObjId> {
        let chosen = self.w4c_count2.picks.as_ref().map_or(&[][..], |k| &k.chosen[..]);
        self.creatures(p)
            .filter(|&c| !self.cant_be_sacrificed(c) && !chosen.iter().any(|e| e.1 == c))
            .collect()
    }

    /// `Decision::SacrificeCreatures`' answers during `OpponentsSacrifice`.
    pub(super) fn w4c_count2_pick_actions(&self, p: PlayerId) -> Vec<Action> {
        self.w4c_count2_pickable(p)
            .into_iter()
            .map(Action::Pick)
            .collect()
    }

    /// `p` chose `c`; `left` counts this choice.
    pub(super) fn w4c_count2_picked(&mut self, p: PlayerId, c: ObjId, left: u8) {
        if let Some(k) = &mut self.w4c_count2.picks {
            k.chosen.push((p, c));
        }
        if left > 1 {
            self.ask(p, Decision::SacrificeCreatures { left: left - 1 });
        }
    }

    /// The next opponent chooses; once all have, everything chosen is sacrificed.
    fn w4c_count2_next_picker(&mut self) {
        while let Some(k) = &mut self.w4c_count2.picks {
            let n = k.n;
            let Some(q) = k.waiting.pop_front() else {
                let mut chosen = std::mem::take(&mut k.chosen);
                self.w4c_count2.picks = None;
                // A player may have left since they chose: their creatures left with them, and those
                // they only controlled went back to their owners (CR 800.4a).
                chosen.retain(|&(q, c)| self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == q);
                for &(_, c) in &chosen {
                    self.move_to(c, Zone::Graveyard);
                }
                for (q, c) in chosen {
                    self.sacrificed(c, q);
                }
                return;
            };
            let mine = self.w4c_count2_pickable(q);
            if mine.len() > n as usize {
                self.w4c_count2_queue(&W4cCount2Effect::OpponentsSacrificeNext);
                self.ask(q, Decision::SacrificeCreatures { left: n });
                return;
            }
            if let Some(k) = &mut self.w4c_count2.picks {
                k.chosen.extend(mine.into_iter().map(|c| (q, c)));
            }
        }
    }

    /// `e` is the next effect of this resolution.
    fn w4c_count2_queue(&mut self, e: &'static W4cCount2Effect) {
        self.resolving
            .as_mut()
            .expect("resolving")
            .remaining
            .push_front(Effect::LaneW4cCount2(e));
    }

    // ---- Records ----

    /// `p` cast `card` (`Object::from_hand` is set by then).
    pub(super) fn w4c_count2_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        self.w4c_count2.cast_elsewhere.retain(|e| e.0 == turn);
        if !self.obj(card).from_hand {
            self.w4c_count2.cast_elsewhere.push((turn, p));
        }
    }

    /// The base power and toughness of `id` under `PtIsYourGraveyardCreatures`. An effect that has set
    /// them since (`eot_creature` is no longer 0/0) wins.
    pub(super) fn w4c_count2_animated_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let entry = (id, self.obj(id).zcc, self.turn);
        if !self.w4c_count2.animated.contains(&entry) || self.lost_abilities(id) {
            return None;
        }
        self.eot_creature(id).filter(|e| (e.1, e.2) == (0, 0))?;
        let graveyard = &self.players[self.obj(id).controller].graveyard;
        let n = graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.creature && !self.is_token(c))
            .count() as i32;
        Some((n, n))
    }

    /// `p`'s upkeep begins: what's to return at it.
    pub(super) fn w4c_count2_upkeep(&mut self, p: PlayerId) {
        let now = self.upkeeps_this_turn;
        let (due, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4c_count2.returns)
            .into_iter()
            .partition(|r| r.player == p && r.since < now);
        self.w4c_count2.returns = wait;
        for r in due {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(r.trigger),
                extra: Some(r.card),
                amount: r.zcc as i32,
                ..Game::casting(r.source, r.player)
            });
        }
    }

    /// The next player of `searches` searches.
    fn w4c_count2_next_search(&mut self) {
        while let Some((q, n)) = self.w4c_count2.searches.pop_front() {
            if self.has_left(q) {
                continue;
            }
            if !self.w4c_count2.searches.is_empty() {
                self.w4c_count2_queue(&W4cCount2Effect::SearchBasicsNext);
            }
            // "Up to 0": nothing can be found, but the library is searched and shuffled.
            let what = if n == 0 {
                SearchFor::Named(&[])
            } else {
                SearchFor::BasicLand
            };
            let to = SearchTo::Battlefield {
                tapped: self.w4c_count2.searches_tapped,
            };
            self.ask(
                q,
                Decision::Search {
                    what,
                    to,
                    left: n.max(1),
                },
            );
            return;
        }
    }

    // ---- Effects ----

    pub(super) fn w4c_count2_effect(&mut self, item: &StackItem, legal: &[bool], e: &W4cCount2Effect) {
        let p = item.controller;
        let src = item.source;
        let here =
            self.obj(src).zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
        match *e {
            W4cCount2Effect::SacrificeCreature { else_lose } => {
                self.w4c_count2.sacrificed = None;
                let mine: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| c != src && !self.cant_be_sacrificed(c))
                    .collect();
                match mine[..] {
                    [] => {
                        self.resolving.as_mut().expect("resolving").remaining.clear();
                        if else_lose > 0 {
                            if here {
                                self.become_tapped(src);
                            }
                            self.lose_life(p, else_lose);
                        }
                    }
                    [only] => {
                        self.move_to(only, Zone::Graveyard);
                        self.sacrificed(only, p);
                    }
                    _ => {
                        self.lppa.forced_sacrifice = true;
                        self.w4c_count2.asking = true;
                        self.ask(p, Decision::SacrificeAnother { source: src });
                        if self.has_left(p) {
                            self.lppa.forced_sacrifice = false;
                            self.w4c_count2.asking = false;
                        }
                    }
                }
            }
            W4cCount2Effect::Reflexive(n, c) => {
                let amount = self.w4c_count2_n(c, item, legal);
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount,
                    ..Game::casting(src, p)
                });
            }
            W4cCount2Effect::OpponentsSacrifice(c) => {
                let n = self.w4c_count2_n(c, item, legal).min(255) as u8;
                if n > 0 {
                    self.w4c_count2.picks = Some(W4cCount2Picks {
                        waiting: self.w4c_count2_turn_order(W4cCount2Who::Opponents, p),
                        n,
                        chosen: Vec::new(),
                    });
                    self.w4c_count2_next_picker();
                }
            }
            W4cCount2Effect::OpponentsSacrificeNext => self.w4c_count2_next_picker(),
            W4cCount2Effect::DiscardHand => {
                self.w4c_count2_note_hand(p);
                self.run_effect(item, legal, Effect::YouDiscardHand);
            }
            W4cCount2Effect::DiscardOne => {
                self.w4c_count2_note_hand(p);
                self.run_effect(item, legal, Effect::Discard { who: Who::You, n: 1 });
            }
            W4cCount2Effect::Damage(slot, c) => {
                let slot = slot as usize;
                let n = self.w4c_count2_n(c, item, legal);
                if n == 0 || !legal.get(slot).copied().unwrap_or(false) {
                    return;
                }
                let to = match item.targets.get(slot) {
                    Some(&Chosen::Player(q)) => Target::Player(q),
                    // It may be the creature this resolution sacrificed.
                    Some(&Chosen::Object(x, zcc)) if self.obj(x).zcc == zcc => Target::Object(x),
                    Some(Chosen::Object(..)) | None => return,
                };
                self.deal_damage(src, to, n);
            }
            W4cCount2Effect::DestroyCreaturesWithManaValue(c) => {
                let n = self.w4c_count2_n(c, item, legal);
                let hit: Vec<(ObjId, u32)> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.w4c_count2_mana_value(x) == n)
                    .map(|x| (x, self.obj(x).zcc))
                    .collect();
                for (x, zcc) in hit {
                    if self.obj(x).zcc == zcc {
                        self.destroy(x);
                    }
                }
            }
            W4cCount2Effect::RevealTopToHandGainManaValue => {
                if let Some(top) = self.players[p].library.last().copied() {
                    let mv = self.def_of(top).cost.mana_value() as i32;
                    self.move_to(top, Zone::Hand);
                    if mv > 0 {
                        self.gain_life(p, mv);
                    }
                }
            }
            W4cCount2Effect::SoulCounters(c) => {
                let n = self.w4c_count2_n(c, item, legal);
                if here {
                    self.w3ch_put(p, src, 4, n); // 4: soul (`Game::counter_kinds_on`)
                }
            }
            W4cCount2Effect::PumpLandCreatures(c) => {
                let n = self.w4c_count2_n(c, item, legal);
                let hit: Vec<ObjId> = self.creatures(p).filter(|&x| self.types_of(x).land).collect();
                for x in hit {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: n,
                        toughness: n,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cCount2Effect::ManaAnyCombination(c) => {
                let n = self.w4c_count2_n(c, item, legal) as usize;
                let any = ManaSource::of(&crate::Color::ALL);
                self.players[p].pool.extend(std::iter::repeat_n(any, n));
            }
            W4cCount2Effect::SearchBasics(c) => {
                let n = self.w4c_count2_n(c, item, legal).min(255) as u8;
                self.w4c_count2.searches = VecDeque::from([(p, n)]);
                self.w4c_count2.searches_tapped = false;
                self.w4c_count2_next_search();
            }
            W4cCount2Effect::EachSearchesBasicsTapped(c) => {
                let players = self.w4c_count2_turn_order(W4cCount2Who::Everyone, p);
                self.w4c_count2.searches = players
                    .into_iter()
                    .map(|q| {
                        let n = self.w4c_count2_w3ca_count(c, p, src, Some((item, legal)), Some(q));
                        (q, n.clamp(0, 255) as u8)
                    })
                    .filter(|e| e.1 > 0)
                    .collect();
                self.w4c_count2.searches_tapped = true;
                self.w4c_count2_next_search();
            }
            W4cCount2Effect::SearchBasicsNext => self.w4c_count2_next_search(),
            W4cCount2Effect::SearchLandsToExile => {
                self.lppd.held.clear();
                let d = Decision::Search {
                    what: SearchFor::Land,
                    to: SearchTo::LpPdHold,
                    left: u8::MAX,
                };
                self.ask(p, d);
            }
            W4cCount2Effect::ExileFoundSetBasePt => {
                let mut n = 0;
                for c in std::mem::take(&mut self.lppd.held) {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to(c, Zone::Exile);
                        n += i32::from(self.obj(c).zone == Zone::Exile);
                    }
                }
                // Not if a Leonin Arbiter or a Stranglehold kept you from searching.
                let searched = self.lppd.arbiter_refused != Some(self.lppd_search_key(p));
                if here && searched {
                    let change = TypeChange {
                        turn: u32::MAX,
                        base_pt: Some((n, n)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(src, change);
                }
            }
            W4cCount2Effect::ExileDrawPowerReturnNextUpkeep(trigger) => {
                let Some(c) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                let n = self.power(c).clamp(0, 255) as u8;
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile && !self.is_token(c) {
                    let (turn, k) = self.upkeeps_this_turn;
                    let since = (self.turn, if turn == self.turn { k } else { 0 });
                    self.w4c_count2.returns.push(W4cCount2Return {
                        player: p,
                        since,
                        source: src,
                        trigger,
                        card: c,
                        zcc: self.obj(c).zcc,
                    });
                }
                if n > 0 {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
                }
            }
            W4cCount2Effect::ReturnExiled => {
                let exiled = item
                    .extra
                    .filter(|&c| self.obj(c).zone == Zone::Exile && self.obj(c).zcc as i32 == item.amount);
                if let Some(c) = exiled {
                    self.move_to(c, Zone::Battlefield);
                }
                if exiled.is_none_or(|c| self.obj(c).zone != Zone::Battlefield) {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            W4cCount2Effect::DiscardReturnedToughness => {
                let Some(c) = item.extra else {
                    return;
                };
                let toughness = if self.obj(c).zone == Zone::Battlefield {
                    self.toughness(c)
                } else {
                    self.obj(c).last_toughness
                };
                let n = toughness.clamp(0, 255) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Discard { who: Who::You, n });
                }
            }
            W4cCount2Effect::PtIsYourGraveyardCreatures => {
                if self.obj(src).zone == Zone::Battlefield {
                    let entry = (src, self.obj(src).zcc, self.turn);
                    self.w4c_count2.animated.retain(|e| e.2 == entry.2 && e.0 != src);
                    self.w4c_count2.animated.push(entry);
                }
            }
        }
    }

    fn w4c_count2_note_hand(&mut self, p: PlayerId) {
        self.w4c_count2.hand = self.players[p]
            .hand
            .iter()
            .map(|&c| (c, self.obj(c).zcc))
            .collect();
    }
}

// ---- [enters-x] X of "when this enters" ----
//
// For Zoanthrope and Bloodhusk Ritualist only, until the bugs lane's general fix (CR 107.3m) is in the
// base. To take it out: delete from here to the end of the file and everything `grep -rn enters-x`
// finds (the hook and the condition's arm in game.rs, `Condition::W4cCount2XAtLeast` in effect.rs,
// three fields and a line above, and, in scripts/w4_c_count2.rs, `enters_x` with its two calls).
// Zoanthrope's condition is then `Condition::XAtLeast(5)`. Its effects already read the ability's own X.

/// What X is in a permanent's "when this enters" abilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount2EntersX {
    /// The X it was cast with; 0 if it wasn't cast.
    Cast,
    /// The times it was kicked.
    TimesKicked,
}

impl Game {
    /// `id` just entered and its "when this enters" abilities triggered: gives them their X. An
    /// ability that needs a greater X didn't trigger (CR 603.4).
    pub(super) fn w4c_count2_entered(&mut self, id: ObjId) {
        let kind = self
            .def_of(id)
            .subsystems
            .w4c_count2
            .as_ref()
            .and_then(|e| e.enters_x);
        let x = match kind {
            None => return,
            Some(W4cCount2EntersX::Cast) => self.obj(id).x,
            Some(W4cCount2EntersX::TimesKicked) => self.times_kicked(id),
        };
        self.w4c_count2.met.retain(|&m| m != id);
        let mut at = self.triggered.len();
        while at > 0 && self.triggered[at - 1].source == id {
            at -= 1;
            let StackKind::Trigger(n) = self.triggered[at].kind else {
                continue;
            };
            let Some(t) = self.def_of(id).triggers.get(n) else {
                continue;
            };
            if t.when != When::Enters {
                continue;
            }
            match t.ability.condition {
                Some(Condition::W4cCount2XAtLeast(least)) if x < least => {
                    self.triggered.remove(at);
                }
                Some(Condition::W4cCount2XAtLeast(_)) => {
                    self.triggered[at].x = x;
                    self.w4c_count2.met.push(id);
                }
                _ => self.triggered[at].x = x,
            }
        }
    }

    /// `Condition::W4cCount2XAtLeast`: it was checked as the permanent entered, and X never changes.
    /// A permanent that entered as a copy wasn't cast with an X.
    pub(super) fn w4c_count2_x_at_least(&self, source: ObjId, n: u8) -> bool {
        self.w4c_count2.met.contains(&source) || self.obj(source).x >= n
    }
}
