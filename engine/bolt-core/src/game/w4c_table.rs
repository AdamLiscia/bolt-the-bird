//! Push 4 core, lane table: precon mechanics that had no owner.
//!
//! - Something chosen as the effect resolves (a card type, a number, a color), then acted on.
//! - Parley, join forces and radiance (ability words, CR 207.2c). Radiance looks at colors as the spell
//!   resolves; a colorless target shares none, and only the one creature is targeted.
//! - "Your library and/or graveyard": the player says whether the library is searched. If so, that is
//!   the engine's own `Decision::Search` (so what limits or replaces searches applies), and the cards
//!   found wait in the library until the graveyard's are chosen too; then all of them are moved.
//! - Targets another player chooses ([`W4cTableChooser`]). Legality is still the controller's (CR
//!   115.1): hexproof is about who controls the ability, not who chooses.
//! - "Cards in graveyards can't be the targets of spells or abilities", as a target is chosen and
//!   again on resolution (CR 608.2b).
//!
//! One effect keeps its choices in a [`Run`] and asks [`Decision::LaneW4cTable`].
//! [`W4cTableEffect::Continue`] is queued in front of the resolving entry's other effects behind each
//! question, so a player who leaves while they choose (CR 800.4a) is passed over.
//!
//! Accepted limits:
//! - Things that happen together (creatures destroyed, cards put onto the battlefield) happen one
//!   after another, as in the engine's own mass effects.
//! - With "library and/or graveyard" the library is searched before the graveyard's cards are chosen.
//! - A copied ability's new targets are chosen by the copy's controller.
//! - At most [`W4C_TABLE_TARGETS`] targets for "up to X" (the script's slots).
//!
//! The hooks outside this file read [`W4cTableState::on`], set once a card with
//! [`W4cTableExt::on`] exists. Everything else runs only from this lane's own effects.

use super::*;

/// The slots a script gives "up to X target creatures" ([`W4cTableExt::divide_power`]).
pub const W4C_TABLE_TARGETS: usize = 30;

/// {N}.
const fn w4c_table_generic(n: u8) -> ManaCost {
    ManaCost {
        generic: n,
        colored: [0; 5],
        hybrid: [0; 10],
        x: 0,
        twobrid: [0; 5],
        colorless: 0,
    }
}

const W4C_TABLE_THREE: ManaCost = w4c_table_generic(3);

/// Who chooses a target the ability's controller doesn't.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cTableChooser {
    #[default]
    Controller,
    /// The first target of its triggered abilities: "that player", who was dealt combat damage.
    DamagedPlayer,
    /// The second target of its activated abilities: the controller of the first.
    FirstTargetsController,
}

/// Lane table's pieces on a card (`ManaExt::w4c_table`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTableExt {
    /// Turns the lane's hooks on: needed for every other field, for [`W4cTableWhen`], for a combat
    /// damage or leaves-the-battlefield trigger here, and for "can't cast until your next turn".
    pub on: bool,
    pub chooser: W4cTableChooser,
    /// "Cards in graveyards can't be the targets of spells or abilities."
    pub no_graveyard_targets: bool,
    /// Its triggered abilities' targets: at most as many as its power, which is divided among them.
    pub divide_power: bool,
}

/// Lane table's trigger conditions ([`When::W4cTable`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableWhen {
    /// "Whenever one or more creature cards are put into graveyards from anywhere [...] This ability
    /// triggers only once each turn."
    CreatureCardsToGraveyardsOncePerTurn,
}

/// What radiance does to the target and each other creature that shares a color with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableRadiance {
    Damage(u8),
    /// "Choose a color": protection from it until end of turn.
    Protection,
}

/// What parley gives you, before each player draws a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableParley {
    /// This token for each land card, then +1/+1 until end of turn for your creatures for each
    /// nonland card.
    TokensAndPump { def: u16 },
    /// Investigate for each nonland card (`clue`: the Clue token).
    Investigate { clue: u16 },
    /// This token for each nonland card.
    Tokens { def: u16, tapped: bool },
}

/// What join forces does with the total, X.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableJoin {
    /// The source gets +X/+0 until end of turn.
    PumpSource,
    /// Each player creates X of this token.
    EachCreates {
        def: u16,
    },
    EachMills,
}

/// The cards a [`W4cTableSearch`] is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableCards {
    Named(&'static [&'static str]),
    Subtype(&'static str),
    ArtifactMvAtMost(u32),
}

/// "Search your library and/or graveyard for [up to `n` of `cards`], reveal, and put into your hand"
/// (`kicked_battlefield`: onto the battlefield if the spell was kicked).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cTableSearch {
    pub cards: W4cTableCards,
    pub n: u8,
    pub kicked_battlefield: bool,
}

/// Lane table's effects ([`Effect::LaneW4cTable`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableEffect {
    /// "Choose creature or land. Reveal the top `n` cards of your library. Put all cards of the chosen
    /// type revealed this way into your hand and the rest into your graveyard."
    CreatureOrLandFromTop(u8),
    /// "Choose a number between 0 and 10. Destroy all creatures with power greater than or equal to
    /// the chosen number."
    DestroyPowerAtLeastChosen,
    /// "Choose a color, then that player [dealt combat damage] reveals their hand and discards all
    /// cards of that color."
    TheyDiscardChosenColor,
    /// "Choose a permanent type. Return all cards of the chosen type from your graveyard to your hand."
    ReturnChosenPermanentType,
    /// "Choose a color. White creatures you control gain protection from the chosen color until end of
    /// turn."
    WhiteCreaturesProtection,
    /// Around the creature in target slot 0.
    Radiance(W4cTableRadiance),
    Parley(W4cTableParley),
    /// Creatures you control get +N/+N until end of turn.
    PumpYours(u8),
    EachPlayerDraws,
    JoinForces(W4cTableJoin),
    LibraryAndOrGraveyard(&'static W4cTableSearch),
    /// `LibraryAndOrGraveyard` once the library is dealt with (the engine's own).
    FromGraveyardToo(&'static W4cTableSearch),
    /// "You may pay {3} and sacrifice it. If you do, choose a land you control. Then search your library
    /// for up to two basic land cards which have the same name as the chosen land, put them onto the
    /// battlefield tapped, then shuffle."
    PayAndSacrificeForBasics,
    /// "Choose an opponent who controls more lands than you. Search your library for a number of Plains
    /// cards equal to the difference, reveal those cards, put one of them onto the battlefield tapped
    /// and the rest into your hand, then shuffle."
    PlainsForTheDifference,
    /// The second half of `PlainsForTheDifference` (the engine's own).
    PlacePlains,
    /// Each creature that is a target deals damage equal to its power to the source.
    TargetsHitBack,
    /// "Exile it. When you do, [...]": the source, from the graveyard; then its trigger with this
    /// number, a reflexive one (CR 603.12). X is the number of opponents with three or more poison
    /// counters.
    ExileThenCorrupted(u8),
    /// Every target card, to its owner's hand.
    ReturnTargets,
    /// "You may untap all lands you control. If you do, you can't cast spells until your next turn."
    MayUntapLandsForNoSpells,
    /// Goes on with the run (the engine's own).
    Continue,
}

/// What a [`Decision::LaneW4cTable`] asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTableAsk {
    /// `Mode(0)` creature, `Mode(1)` land.
    CreatureOrLand,
    /// `Amount(0)` to `Amount(10)`: creatures with at least that much power are destroyed.
    PowerNumber,
    /// `Mode(c)`, in WUBRG order: that player discards their cards of this color.
    DiscardColor,
    /// `Mode(c)`, in WUBRG order: the creatures gain protection from this color.
    ProtectionColor,
    /// `Mode(k)`: artifact, battle, creature, enchantment, land, planeswalker.
    PermanentType,
    /// Join forces: `Amount(n)` mana to pay, up to `max`; `paid` so far by the others.
    JoinForces { max: u8, paid: u16 },
    /// `Yes` to search your library as well as your graveyard.
    SearchLibraryToo,
    /// `Pick` the next graveyard card, or `No` for no more.
    FromGraveyard,
    /// `Yes` to pay {3} and sacrifice the source.
    PayAndSacrifice,
    /// `Pick` a land you control: basic lands with its name are searched for.
    LandToMatch,
    /// `ChoosePlayer` an opponent with more lands.
    OpponentWithMoreLands,
    /// `Pick` which of the found cards is put onto the battlefield tapped.
    OntoBattlefield,
    /// `Yes` to untap your lands and cast no spells until your next turn.
    UntapLandsForNoSpells,
    /// `ChoosePlayer`: the player who would choose the target has left; this opponent does
    /// (CR 800.4).
    WhoChoosesTarget,
}

/// One resolving effect's choices.
#[derive(Clone, Debug)]
struct Run {
    task: W4cTableEffect,
    ask: W4cTableAsk,
    /// The answer to `ask`: `None` if the player left instead.
    answer: Option<Action>,
    /// The seats still to pay, in order; the first is being asked.
    left: Vec<PlayerId>,
    paid: u16,
    /// Cards chosen, with their zone-change counts.
    picks: Vec<(ObjId, u32)>,
}

/// Lane table's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTableState {
    pub on: bool,
    run: Option<Box<Run>>,
    /// Players who can't cast spells until their next turn, with the turn this began.
    no_spells: Vec<(PlayerId, u32)>,
    /// Once-each-turn triggers that have triggered: source, its zone-change count, turn.
    triggered: Vec<(ObjId, u32, u32)>,
}

impl W4cTableState {
    /// The cards chosen so far for the resolving effect (they are revealed as they are chosen).
    pub fn chosen(&self) -> Vec<ObjId> {
        self.run
            .as_ref()
            .map_or(Vec::new(), |r| r.picks.iter().map(|e| e.0).collect())
    }
}

fn lane(e: W4cTableEffect) -> Effect {
    Effect::LaneW4cTable(e)
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4c_table_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4ctable.on |=
            d.mana_ext.w4c_table.on || d.back.as_deref().is_some_and(|b| b.mana_ext.w4c_table.on);
    }

    // ---- questions ----

    fn w4c_table_queue(&mut self, v: &[Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in v.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// Asks `q` for `r.ask`; `Continue` runs next.
    fn w4c_table_ask(&mut self, q: PlayerId, mut r: Box<Run>) {
        let ask = r.ask;
        r.answer = None;
        self.w4ctable.run = Some(r);
        self.w4c_table_queue(&[lane(W4cTableEffect::Continue)]);
        self.ask(q, Decision::LaneW4cTable(ask));
    }

    /// The first question of `task`.
    fn w4c_table_start(&mut self, q: PlayerId, task: W4cTableEffect, ask: W4cTableAsk) {
        let r = Run {
            task,
            ask,
            answer: None,
            left: Vec::new(),
            paid: 0,
            picks: Vec::new(),
        };
        self.w4c_table_ask(q, Box::new(r));
    }

    pub(super) fn w4c_table_legal(&self, p: PlayerId, ask: W4cTableAsk) -> Vec<Action> {
        let players = |v: Vec<PlayerId>| v.into_iter().map(Action::ChoosePlayer).collect::<Vec<_>>();
        let mut v: Vec<Action> = match ask {
            W4cTableAsk::CreatureOrLand => (0..2).map(Action::Mode).collect(),
            W4cTableAsk::PowerNumber => (0..=10).map(Action::Amount).collect(),
            W4cTableAsk::DiscardColor | W4cTableAsk::ProtectionColor => (0..5).map(Action::Mode).collect(),
            W4cTableAsk::PermanentType => (0..6).map(Action::Mode).collect(),
            W4cTableAsk::JoinForces { max, .. } => (0..=max).map(Action::Amount).collect(),
            W4cTableAsk::SearchLibraryToo
            | W4cTableAsk::PayAndSacrifice
            | W4cTableAsk::UntapLandsForNoSpells => vec![Action::Yes, Action::No],
            W4cTableAsk::FromGraveyard => {
                let run = self.w4ctable.run.as_ref();
                let from = run.map_or(Vec::new(), |r| self.w4c_table_graveyard_options(p, r));
                from.into_iter()
                    .map(Action::Pick)
                    .chain(std::iter::once(Action::No))
                    .collect()
            }
            W4cTableAsk::LandToMatch => self.w4c_table_lands(p).into_iter().map(Action::Pick).collect(),
            W4cTableAsk::OpponentWithMoreLands => players(self.w4c_table_more_lands(p)),
            W4cTableAsk::OntoBattlefield => {
                let run = self.w4ctable.run.as_ref();
                run.map_or(Vec::new(), |r| {
                    r.picks.iter().map(|e| Action::Pick(e.0)).collect()
                })
            }
            W4cTableAsk::WhoChoosesTarget => players(self.opponents(p).collect()),
        };
        if v.is_empty() {
            v.push(Action::No); // what there was to choose left with a player
        }
        v
    }

    pub(super) fn w4c_table_decide(&mut self, a: Action) {
        if let Some(r) = self.w4ctable.run.as_mut() {
            r.answer = Some(a);
        }
    }

    // ---- effects ----

    pub(super) fn w4c_table_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTableEffect) {
        let you = item.controller;
        if self.has_left(you) {
            self.w4ctable.run = None; // CR 800.4a: it left the game with its controller
            if matches!(
                e,
                W4cTableEffect::FromGraveyardToo(_) | W4cTableEffect::PlacePlains
            ) {
                self.lppd.held.clear();
            }
            return;
        }
        match e {
            W4cTableEffect::Continue => {
                if let Some(r) = self.w4ctable.run.take() {
                    self.w4c_table_continue(item, legal, r);
                }
            }
            W4cTableEffect::CreatureOrLandFromTop(_) => {
                self.w4c_table_start(you, e, W4cTableAsk::CreatureOrLand)
            }
            W4cTableEffect::DestroyPowerAtLeastChosen => {
                self.w4c_table_start(you, e, W4cTableAsk::PowerNumber)
            }
            W4cTableEffect::TheyDiscardChosenColor => self.w4c_table_start(you, e, W4cTableAsk::DiscardColor),
            W4cTableEffect::ReturnChosenPermanentType => {
                self.w4c_table_start(you, e, W4cTableAsk::PermanentType)
            }
            W4cTableEffect::WhiteCreaturesProtection
            | W4cTableEffect::Radiance(W4cTableRadiance::Protection) => {
                self.w4c_table_start(you, e, W4cTableAsk::ProtectionColor)
            }
            W4cTableEffect::Radiance(W4cTableRadiance::Damage(n)) => {
                for x in self.w4c_table_radiance(item, legal) {
                    self.deal_damage(item.source, Target::Object(x), n as i32);
                }
            }
            W4cTableEffect::Parley(what) => self.w4c_table_parley(what),
            W4cTableEffect::PumpYours(n) => {
                let mine: Vec<ObjId> = self.creatures(you).collect();
                for x in mine {
                    self.w4c_table_pump(x, n as i32, n as i32);
                }
            }
            W4cTableEffect::EachPlayerDraws => {
                let draws = self.apnap().map(|q| (q, 1)).collect();
                self.draws_with_dredge(draws, false);
            }
            W4cTableEffect::JoinForces(_) => {
                let run = Run {
                    task: e,
                    ask: W4cTableAsk::JoinForces { max: 0, paid: 0 },
                    answer: None,
                    left: std::iter::once(you).chain(self.opponents(you)).collect(),
                    paid: 0,
                    picks: Vec::new(),
                };
                self.w4c_table_join(item, Box::new(run));
            }
            W4cTableEffect::LibraryAndOrGraveyard(_) => {
                self.lppd.held.clear();
                self.w4c_table_start(you, e, W4cTableAsk::SearchLibraryToo)
            }
            W4cTableEffect::FromGraveyardToo(s) => {
                let found = std::mem::take(&mut self.lppd.held);
                let run = Run {
                    task: e,
                    ask: W4cTableAsk::FromGraveyard,
                    answer: None,
                    left: Vec::new(),
                    paid: 0,
                    picks: found.into_iter().map(|c| (c, self.obj(c).zcc)).collect(),
                };
                self.w4c_table_graveyard_next(item, s, Box::new(run));
            }
            W4cTableEffect::PayAndSacrificeForBasics => {
                let src = item.source;
                let o = self.obj(src);
                let can = o.zone == Zone::Battlefield
                    && o.controller == you
                    && self.still_same_source(item)
                    && !self.cant_be_sacrificed(src)
                    && self.can_pay_for(you, &W4C_TABLE_THREE, None, PayFor::Other);
                if can {
                    self.w4c_table_start(you, e, W4cTableAsk::PayAndSacrifice);
                }
            }
            W4cTableEffect::PlainsForTheDifference => match self.w4c_table_more_lands(you).as_slice() {
                [] => {}
                &[q] => self.w4c_table_search_plains(you, q),
                _ => self.w4c_table_start(you, e, W4cTableAsk::OpponentWithMoreLands),
            },
            W4cTableEffect::PlacePlains => {
                let found = std::mem::take(&mut self.lppd.held);
                match found.as_slice() {
                    [] => {}
                    &[one] => self.w4c_table_onto_battlefield_tapped(one),
                    _ => {
                        let run = Run {
                            task: e,
                            ask: W4cTableAsk::OntoBattlefield,
                            answer: None,
                            left: Vec::new(),
                            paid: 0,
                            picks: found.into_iter().map(|c| (c, self.obj(c).zcc)).collect(),
                        };
                        self.w4c_table_ask(you, Box::new(run));
                    }
                }
            }
            W4cTableEffect::TargetsHitBack => {
                for i in 0..item.targets.len() {
                    let src = item.source;
                    if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                        return;
                    }
                    if let Some(x) = Game::slot_object(item, legal, i as u8) {
                        let n = self.power(x);
                        if n > 0 && self.obj(x).zone == Zone::Battlefield {
                            self.deal_damage(x, Target::Object(src), n);
                        }
                    }
                }
            }
            W4cTableEffect::ExileThenCorrupted(n) => {
                let src = item.source;
                if self.obj(src).zone != Zone::Graveyard || !self.still_same_source(item) {
                    return;
                }
                self.move_to(src, Zone::Exile);
                if self.obj(src).zone != Zone::Exile {
                    return;
                }
                let poisoned = self.opponents(you).filter(|&q| self.players[q].poison >= 3);
                let x = poisoned.count() as u8;
                if x > 0 {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n as usize),
                        x,
                        ..Game::casting(src, you)
                    });
                }
            }
            W4cTableEffect::ReturnTargets => {
                for i in 0..item.targets.len() {
                    if let Some(c) = Game::slot_object(item, legal, i as u8) {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W4cTableEffect::MayUntapLandsForNoSpells => {
                self.w4c_table_start(you, e, W4cTableAsk::UntapLandsForNoSpells)
            }
        }
    }

    /// `r.ask` was answered (or its player left).
    fn w4c_table_continue(&mut self, item: &StackItem, legal: &[bool], mut r: Box<Run>) {
        let you = item.controller;
        match (r.task, r.answer) {
            (W4cTableEffect::CreatureOrLandFromTop(n), Some(Action::Mode(m))) => {
                let library = self.players[you].library.iter().rev();
                let top: Vec<ObjId> = library.take(n as usize).copied().collect();
                let (keep, rest): (Vec<ObjId>, Vec<ObjId>) = top.into_iter().partition(|&c| {
                    let t = self.types_of(c);
                    if m == 0 {
                        t.creature
                    } else {
                        t.land
                    }
                });
                for c in keep {
                    self.move_to(c, Zone::Hand);
                }
                for c in rest {
                    self.move_to(c, Zone::Graveyard);
                }
            }
            (W4cTableEffect::DestroyPowerAtLeastChosen, Some(Action::Amount(n))) => {
                let mut hit = self.w4c_table_creatures();
                hit.retain(|&x| self.power(x) >= n as i32);
                for x in hit {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.destroy(x);
                    }
                }
            }
            (W4cTableEffect::TheyDiscardChosenColor, Some(Action::Mode(c))) => {
                let them = self.damaged_player(item);
                if self.has_left(them) {
                    return;
                }
                let hand = self.players[them].hand.clone();
                for x in hand {
                    if self.colors_of(x)[c as usize % 5] {
                        self.move_to(x, Zone::Graveyard);
                    }
                }
            }
            (W4cTableEffect::ReturnChosenPermanentType, Some(Action::Mode(k))) => {
                let cards = self.players[you].graveyard.clone();
                for x in cards {
                    let t = self.types_of(x);
                    let is = [
                        t.artifact,
                        t.battle,
                        t.creature,
                        t.enchantment,
                        t.land,
                        t.planeswalker,
                    ];
                    if is[k as usize % 6] {
                        self.move_to(x, Zone::Hand);
                    }
                }
            }
            (W4cTableEffect::WhiteCreaturesProtection, Some(Action::Mode(c))) => {
                let mut mine: Vec<ObjId> = self.creatures(you).collect();
                mine.retain(|&x| self.colors_of(x)[0]);
                self.w4c_table_protect(mine, c as usize % 5);
            }
            (W4cTableEffect::Radiance(W4cTableRadiance::Protection), Some(Action::Mode(c))) => {
                let them = self.w4c_table_radiance(item, legal);
                self.w4c_table_protect(them, c as usize % 5);
            }
            (W4cTableEffect::JoinForces(_), a) => {
                let q = r.left.remove(0);
                if let Some(Action::Amount(n)) = a.filter(|_| !self.has_left(q)) {
                    if n > 0 {
                        self.pay_mana(q, &w4c_table_generic(n), None);
                    }
                    r.paid += n as u16;
                }
                self.w4c_table_join(item, r);
            }
            (W4cTableEffect::LibraryAndOrGraveyard(s), a) => {
                self.w4c_table_queue(&[lane(W4cTableEffect::FromGraveyardToo(s))]);
                if a == Some(Action::Yes) {
                    let what = match s.cards {
                        W4cTableCards::Named(names) => SearchFor::Named(names),
                        W4cTableCards::Subtype(sub) => SearchFor::Subtype(sub),
                        W4cTableCards::ArtifactMvAtMost(n) => SearchFor::LpPaArtifactMvAtMost(n),
                    };
                    let (to, left) = (SearchTo::LpPdHold, s.n);
                    self.ask(you, Decision::Search { what, to, left });
                }
            }
            (W4cTableEffect::FromGraveyardToo(s), Some(Action::Pick(c))) => {
                r.picks.push((c, self.obj(c).zcc));
                self.w4c_table_graveyard_next(item, s, r);
            }
            (W4cTableEffect::FromGraveyardToo(s), _) => self.w4c_table_put_found(item, s, &r),
            (W4cTableEffect::PayAndSacrificeForBasics, a) => match (r.ask, a) {
                (W4cTableAsk::PayAndSacrifice, Some(Action::Yes)) => {
                    self.pay_mana(you, &W4C_TABLE_THREE, None);
                    self.sacrifice_chosen(you, &[item.source]);
                    match self.w4c_table_lands(you).as_slice() {
                        [] => self.w4c_table_search_basics(you, None),
                        &[l] => self.w4c_table_search_basics(you, Some(l)),
                        _ => {
                            r.ask = W4cTableAsk::LandToMatch;
                            self.w4c_table_ask(you, r);
                        }
                    }
                }
                (W4cTableAsk::LandToMatch, Some(Action::Pick(l))) => {
                    self.w4c_table_search_basics(you, Some(l))
                }
                _ => {} // they don't
            },
            (W4cTableEffect::PlainsForTheDifference, Some(Action::ChoosePlayer(q))) => {
                self.w4c_table_search_plains(you, q)
            }
            (W4cTableEffect::PlacePlains, a) => {
                let first = match a {
                    Some(Action::Pick(c)) => Some(c),
                    _ => r.picks.first().map(|e| e.0),
                };
                for &(c, zcc) in &r.picks {
                    if self.obj(c).zcc != zcc {
                        continue;
                    }
                    if Some(c) == first {
                        self.w4c_table_onto_battlefield_tapped(c);
                    } else {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            (W4cTableEffect::MayUntapLandsForNoSpells, Some(Action::Yes)) => {
                for l in self.w4c_table_lands(you) {
                    self.untap_by_effect(l);
                }
                self.w4ctable.no_spells.push((you, self.turn));
            }
            // "No" to a "may", or nothing was left to choose.
            _ => {}
        }
    }

    /// Every creature on the battlefield.
    fn w4c_table_creatures(&self) -> Vec<ObjId> {
        let all = self.battlefield.iter().copied();
        all.filter(|&x| self.types_of(x).creature && !self.phased_out_now(x))
            .collect()
    }

    fn w4c_table_lands(&self, p: PlayerId) -> Vec<ObjId> {
        let mine = self.permanents(p);
        mine.filter(|&x| self.types_of(x).land && !self.phased_out_now(x))
            .collect()
    }

    fn w4c_table_pump(&mut self, x: ObjId, power: i32, toughness: i32) {
        let zcc = self.obj(x).zcc;
        self.until_eot.push(Modifier {
            obj: x,
            zcc,
            power,
            toughness,
            keywords: Keywords::NONE,
            dies: None,
        });
    }

    /// These gain protection from color `c` until end of turn.
    fn w4c_table_protect(&mut self, them: Vec<ObjId>, c: usize) {
        let turn = self.turn;
        self.protection_grants.retain(|g| g.3 == turn);
        let mut colors = [false; 5];
        colors[c] = true;
        for x in them {
            let zcc = self.obj(x).zcc;
            self.protection_grants.push((x, zcc, colors, turn));
        }
    }

    /// The target in slot 0, if it's still legal, and each other creature that shares a color with it.
    fn w4c_table_radiance(&self, item: &StackItem, legal: &[bool]) -> Vec<ObjId> {
        let Some(t) = Game::slot_object(item, legal, 0) else {
            return Vec::new();
        };
        let colors = self.colors_of(t);
        let mut others = self.w4c_table_creatures();
        others.retain(|&x| x != t && self.colors_of(x).iter().zip(&colors).any(|(a, b)| *a && *b));
        std::iter::once(t).chain(others).collect()
    }

    /// Each player reveals the top card of their library; what you get for them; each player draws.
    fn w4c_table_parley(&mut self, what: W4cTableParley) {
        let tops = self.seats().filter_map(|q| self.players[q].library.last());
        let lands: Vec<bool> = tops.map(|&c| self.types_of(c).land).collect();
        let land = lands.iter().filter(|&&l| l).count() as u8;
        let nonland = lands.len() as u8 - land;
        let who = Who::You;
        let mut v = Vec::new();
        match what {
            W4cTableParley::TokensAndPump { def } => {
                let def = def as usize;
                if land > 0 {
                    v.push(Effect::CreateToken { who, def, n: land });
                }
                if nonland > 0 {
                    v.push(lane(W4cTableEffect::PumpYours(nonland)));
                }
            }
            W4cTableParley::Investigate { clue } if nonland > 0 => v.push(Effect::Investigate {
                def: clue as usize,
                n: nonland,
            }),
            W4cTableParley::Tokens { def, tapped } if nonland > 0 => {
                let (def, n) = (def as usize, nonland);
                v.push(if tapped {
                    Effect::CreateTokensTapped { def, n }
                } else {
                    Effect::CreateToken { who, def, n }
                });
            }
            W4cTableParley::Investigate { .. } | W4cTableParley::Tokens { .. } => {}
        }
        v.push(lane(W4cTableEffect::EachPlayerDraws));
        self.w4c_table_queue(&v);
    }

    /// Join forces: the next player who can pay is asked; after the last, the total is used.
    fn w4c_table_join(&mut self, item: &StackItem, mut r: Box<Run>) {
        while let Some(&q) = r.left.first() {
            let mut max = 0u8;
            while max < 40
                && !self.has_left(q)
                && self.can_pay_for(q, &w4c_table_generic(max + 1), None, PayFor::Other)
            {
                max += 1;
            }
            if max > 0 {
                r.ask = W4cTableAsk::JoinForces { max, paid: r.paid };
                return self.w4c_table_ask(q, r);
            }
            r.left.remove(0); // no mana: nothing to choose
        }
        let W4cTableEffect::JoinForces(what) = r.task else {
            return;
        };
        if r.paid == 0 {
            return;
        }
        match what {
            W4cTableJoin::PumpSource => {
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.w4c_table_pump(src, r.paid as i32, 0);
                }
            }
            W4cTableJoin::EachCreates { def } => {
                let (def, n) = (def as usize, r.paid.min(u8::MAX as u16) as u8);
                self.w4c_table_queue(
                    &[Who::ActivePlayer, Who::NonActivePlayers].map(|who| Effect::CreateToken {
                        who,
                        def,
                        n,
                    }),
                );
            }
            W4cTableJoin::EachMills => {
                for q in self.apnap() {
                    self.mill(q, r.paid as usize);
                }
            }
        }
    }

    // ---- searches ----

    /// The cards in `p`'s graveyard that the search in `r` may still take.
    fn w4c_table_graveyard_options(&self, p: PlayerId, r: &Run) -> Vec<ObjId> {
        let W4cTableEffect::FromGraveyardToo(s) = r.task else {
            return Vec::new();
        };
        let cards = self.players[p].graveyard.iter().copied();
        cards
            .filter(|&c| !r.picks.iter().any(|e| e.0 == c))
            .filter(|&c| match s.cards {
                W4cTableCards::Named(names) => names.contains(&self.def_of(c).name.as_str()),
                W4cTableCards::Subtype(sub) => self.has_subtype(c, sub),
                W4cTableCards::ArtifactMvAtMost(n) => {
                    self.types_of(c).artifact && self.def_of(c).cost.mana_value() <= n
                }
            })
            .collect()
    }

    /// The next graveyard card, if there's room and one to take; otherwise what was found is put.
    fn w4c_table_graveyard_next(&mut self, item: &StackItem, s: &'static W4cTableSearch, r: Box<Run>) {
        let you = item.controller;
        if r.picks.len() < s.n as usize && !self.w4c_table_graveyard_options(you, &r).is_empty() {
            return self.w4c_table_ask(you, r);
        }
        self.w4c_table_put_found(item, s, &r);
    }

    fn w4c_table_put_found(&mut self, item: &StackItem, s: &W4cTableSearch, r: &Run) {
        let to = if s.kicked_battlefield && item.kicked {
            Zone::Battlefield
        } else {
            Zone::Hand
        };
        for &(c, zcc) in &r.picks {
            if self.obj(c).zcc == zcc {
                self.move_to(c, to);
            }
        }
    }

    fn w4c_table_onto_battlefield_tapped(&mut self, c: ObjId) {
        self.move_to(c, Zone::Battlefield);
        if self.obj(c).zone == Zone::Battlefield {
            self.obj_mut(c).tapped = true;
        }
    }

    /// Up to two basic land cards with the name of `land`: none if it isn't a basic land.
    fn w4c_table_search_basics(&mut self, you: PlayerId, land: Option<ObjId>) {
        let basic = land.filter(|&l| self.def_of(l).types.basic && self.def_of(l).types.land);
        let what = basic.map_or(SearchFor::Named(&[]), SearchFor::LpPaSameNameAs);
        let to = SearchTo::Battlefield { tapped: true };
        self.ask(you, Decision::Search { what, to, left: 2 });
    }

    /// The opponents of `p` who control more lands than `p`.
    fn w4c_table_more_lands(&self, p: PlayerId) -> Vec<PlayerId> {
        let mine = self.w4c_table_lands(p).len();
        self.opponents(p)
            .filter(|&q| self.w4c_table_lands(q).len() > mine)
            .collect()
    }

    fn w4c_table_search_plains(&mut self, you: PlayerId, q: PlayerId) {
        let (mine, theirs) = (self.w4c_table_lands(you).len(), self.w4c_table_lands(q).len());
        let left = theirs.saturating_sub(mine).min(u8::MAX as usize) as u8;
        if left == 0 {
            return;
        }
        self.lppd.held.clear();
        self.w4c_table_queue(&[lane(W4cTableEffect::PlacePlains)]);
        let (what, to) = (SearchFor::Subtype("Plains"), SearchTo::LpPdHold);
        self.ask(you, Decision::Search { what, to, left });
    }

    // ---- targets (gated by `W4cTableState::on`) ----

    /// Whether `id` is a card in a graveyard that can't be a target now (Ground Seal).
    pub(super) fn w4c_table_untargetable_card(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Graveyard
            && self.battlefield.iter().any(|&x| {
                self.def_of(x).mana_ext.w4c_table.no_graveyard_targets
                    && !self.lost_abilities(x)
                    && !self.phased_out_now(x)
            })
    }

    /// The amount `item` divides among its targets, for [`W4cTableExt::divide_power`].
    pub(super) fn w4c_table_divide(&self, item: &StackItem) -> Option<u8> {
        let src = item.source;
        let divides =
            matches!(item.kind, StackKind::Trigger(_)) && self.def_of(src).mana_ext.w4c_table.divide_power;
        divides.then(|| {
            let here = self.obj(src).zone == Zone::Battlefield;
            let x = if here {
                self.power(src)
            } else {
                self.obj(src).last_power
            };
            x.clamp(0, u8::MAX as i32) as u8
        })
    }

    /// "Up to X target creatures": whether `item` has all the targets it may.
    pub(super) fn w4c_table_targets_full(&self, item: &StackItem) -> bool {
        self.w4c_table_divide(item)
            .is_some_and(|x| item.targets.len() >= x as usize)
    }

    /// A target is about to be chosen: if another player chooses it, they are the one asked.
    pub(super) fn w4c_table_next_chooser(&mut self) {
        let Some(c) = self.choosing.as_ref() else {
            return;
        };
        let item = &c.item;
        let you = item.controller;
        let who = self.def_of(item.source).mana_ext.w4c_table.chooser;
        let q = match (who, item.kind, item.targets.as_slice()) {
            (W4cTableChooser::DamagedPlayer, StackKind::Trigger(_), []) => self.damaged_player(item),
            (W4cTableChooser::FirstTargetsController, StackKind::Activated(_), &[first]) => match first {
                Chosen::Object(x, _) => self.obj(x).controller,
                Chosen::Player(q) => q,
            },
            _ => return,
        };
        if !self.has_left(q) {
            self.pending = Pending::ChooseTarget(q);
            return;
        }
        let opponents: Vec<PlayerId> = self.opponents(you).collect();
        match opponents.as_slice() {
            [] => self.pending = Pending::ChooseTarget(you),
            &[q] => self.pending = Pending::ChooseTarget(q),
            _ => {
                self.decision = Some(Decision::LaneW4cTable(W4cTableAsk::WhoChoosesTarget));
                self.pending = Pending::Decide(you);
            }
        }
    }

    /// Someone left while a target another player chooses was being chosen: whether that was handled.
    pub(super) fn w4c_table_left_choosing(&mut self) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        let (you, then) = (c.item.controller, c.then);
        if self.def_of(c.item.source).mana_ext.w4c_table.chooser == W4cTableChooser::Controller {
            return false;
        }
        let gone = self.has_left(you);
        if !gone {
            if self.pending.player().is_some_and(|q| self.has_left(q)) {
                self.decision = None;
                self.w4c_table_next_chooser();
            }
            if !self.at_dead_end() {
                return true;
            }
        }
        // It left with its controller, or nothing is left to choose: no costs have been paid yet.
        self.choosing = None;
        self.decision = None;
        self.cast_snapshot = None;
        self.give_priority(if gone { self.active } else { then });
        true
    }

    // ---- triggers and the turn (gated by `W4cTableState::on`) ----

    /// The triggers since `before` are about the player `a` just hit, wherever it is as they resolve.
    pub(super) fn w4c_table_hit(&mut self, before: usize, a: ObjId) {
        if !self.def_of(a).mana_ext.w4c_table.on {
            return;
        }
        let q = self.defending_player(a);
        for t in &mut self.triggered[before..] {
            if t.source == a && t.about.is_none() {
                t.about = Some(q);
            }
        }
    }

    /// `id` changed zones, and `before` is where its triggers start.
    pub(super) fn w4c_table_moved(
        &mut self,
        before: usize,
        id: ObjId,
        from: Zone,
        to: Zone,
        last_controller: PlayerId,
    ) {
        if from == Zone::Battlefield && to != Zone::Battlefield && self.def_of(id).mana_ext.w4c_table.on {
            // CR 603.10a: its own "leaves the battlefield" is its last controller's.
            for t in &mut self.triggered[before..] {
                if t.source == id {
                    t.controller = last_controller;
                }
            }
        }
        if to != Zone::Graveyard
            || from == Zone::Graveyard
            || self.obj(id).zone != Zone::Graveyard
            || self.is_token(id)
            || !self.def_of(id).types.creature
        {
            return;
        }
        let when = When::W4cTable(W4cTableWhen::CreatureCardsToGraveyardsOncePerTurn);
        let turn = self.turn;
        self.w4ctable.triggered.retain(|e| e.2 == turn);
        for x in self.battlefield.clone() {
            let key = (x, self.obj(x).zcc, turn);
            let trigger = self.def_of(x).triggers.iter().position(|t| t.when == when);
            let Some(n) = trigger else { continue };
            if x == id
                || self.w4ctable.triggered.contains(&key)
                || self.lost_abilities(x)
                || self.phased_out_now(x)
            {
                continue;
            }
            self.w4ctable.triggered.push(key);
            let p = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(x, p)
            });
        }
    }

    pub(super) fn w4c_table_cant_cast(&self, p: PlayerId) -> bool {
        self.w4ctable.no_spells.iter().any(|e| e.0 == p)
    }

    /// A turn begins (`active` is whose): "until your next turn" ends.
    pub(super) fn w4c_table_new_turn(&mut self) {
        let (active, turn) = (self.active, self.turn);
        self.w4ctable.no_spells.retain(|e| e.0 != active || e.1 >= turn);
    }
}
