//! Push 5 core, round 2, lane choice: player choices parked demand cards need, built only from
//! decisions that already exist (`Decision::LpPbAsk` with `LpPbWhy::W5cChoice`, answered with
//! `Pick`, `Mode`, `Yes` and `No`; the existing `Decision::ChooseMode` and
//! `Decision::ChooseEnterMode`; casting with `Action::CastWith`). Nothing here is read by a card
//! that doesn't opt in (`W5cChoiceExt`, `Effect::LaneW5cChoice`, `When::LaneW5cChoice`), so no
//! existing card or game changes; the engine never chooses for a player.
//!
//! - **Keyword choice** ([`W5cChoiceEffect::GainKeywordChoice`]): "[it] gains your choice of A, B,
//!   or C until end of turn", asked as the ability resolves (`Mode(i)`, the options in printed
//!   order). "It" is the source, a target, or (Hunter's Axe's granted "whenever this creature
//!   attacks") the creature that attacked ([`W5cChoiceExt::equipped_attacker`]: the granted
//!   trigger is the creature's, so its controller controls it (CR 603.3a) and a creature that has
//!   lost its abilities doesn't trigger; the attacker and its zone-change count go in the
//!   trigger's `extra` and `amount`, so it's still that creature if the Equipment moves, and a
//!   blinked attacker is a new object that gets nothing, CR 400.7).
//! - **"You may [sacrifice / return] another [permanent]. If you do / When you do, ..."**
//!   ([`W5cChoiceEffect::MayAnother`]): `Pick` one (never the source), or `No` and the rest of the
//!   ability doesn't happen.
//! - **"Mill N, then [you may] put [a card] from among them / from your graveyard [somewhere]"**
//!   ([`W5cChoiceEffect::MillThenTake`]): `Pick` (and `No` where it's optional or "up to").
//! - **"Look at the top N cards of your library, put any number of land cards from among them onto
//!   the battlefield tapped, then shuffle"** ([`W5cChoiceEffect::LookTopLandsTapped`]).
//! - **"Its owner may put it on top of their library. If they do, [damage to them]; if they didn't,
//!   they put it on the bottom."** ([`W5cChoiceEffect::OwnerMayTopElseBottom`]): `Yes` or `No`, the
//!   owner's.
//! - **"Its controller may sacrifice it. If they don't, [damage to that player]."**
//!   ([`W5cChoiceEffect::ControllerMaySacrificeElseDamage`]): `Yes` or `No`, the controller's.
//! - **"Choose odd or even" as it enters** (the existing `enter_modes` + `as_enters_any_way`:
//!   `Mode(0)` odd, `Mode(1)` even, kept in `Object::chosen_mode`) and
//!   [`W5cChoiceWhen::OpponentCastsChosenParity`]: "Whenever an opponent casts a spell with mana
//!   value of the chosen quality".

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_choice`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cChoiceExt {
    /// Its `When::EquippedAttacks` triggers are the equipped creature's granted ability: controlled
    /// by the creature's controller, none if it lost its abilities, the attacker in `extra` and its
    /// zone-change count in `amount`.
    pub equipped_attacker: bool,
}

impl W5cChoiceExt {
    fn any(&self) -> bool {
        *self != W5cChoiceExt::default()
    }
}

/// The lane's triggers ([`When::LaneW5cChoice`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceWhen {
    /// "Whenever an opponent casts a spell with mana value of the chosen quality" (`chosen_mode`
    /// 0: odd, 1: even; the spell in `extra`).
    OpponentCastsChosenParity,
}

/// Which object an effect is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceWho {
    /// The source of the ability.
    Source,
    /// The object in this target slot.
    Slot(u8),
    /// The object in the trigger's `extra` (the creature that attacked).
    Extra,
}

/// Which permanents [`W5cChoiceEffect::MayAnother`] offers (always other than the source).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceAnother {
    /// "another nonland permanent"
    NonlandPermanent,
    /// "another permanent you control"
    Permanent,
    /// "another untapped creature you control"
    UntappedCreature,
}

/// What [`W5cChoiceEffect::MayAnother`] does with the permanent picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceAct {
    Sacrifice,
    /// Return it to its owner's hand.
    ReturnToHand,
    Tap,
}

/// A kind of card picked from a graveyard or a library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceCard {
    Creature,
    Land,
    Artifact,
    Permanent,
    InstantOrSorcery,
}

/// Where a card taken goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceTo {
    Hand,
    Battlefield,
    BattlefieldTapped,
}

/// The "then put" half of [`W5cChoiceEffect::MillThenTake`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W5cChoiceTake {
    pub card: W5cChoiceCard,
    /// From among the milled cards (still in the graveyard); else any card in your graveyard.
    pub from_milled: bool,
    pub to: W5cChoiceTo,
    /// How many may be taken ("up to two"); a mandatory take is exactly one if any matches.
    pub up_to: u8,
    /// "you may" / "up to": `No` is offered.
    pub optional: bool,
}

/// The lane's effects ([`Effect::LaneW5cChoice`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceEffect {
    /// "[Who] gains your choice of `options` until end of turn" (`Keywords::NONE` past the last).
    GainKeywordChoice {
        who: W5cChoiceWho,
        options: [Keywords; 3],
    },
    /// "You may [act] another [what]. If you do, ...": `No` stops the rest of the ability.
    MayAnother {
        what: W5cChoiceAnother,
        act: W5cChoiceAct,
    },
    /// "Mill `n` cards, then [take]".
    MillThenTake { n: u8, take: W5cChoiceTake },
    /// Look at the top `n`: any number of land cards onto the battlefield tapped, then shuffle.
    LookTopLandsTapped(u8),
    /// The owner of the object in `slot` may put it on top of their library (then this deals
    /// `damage` to them); else they put it on the bottom.
    OwnerMayTopElseBottom { slot: u8, damage: i32 },
    /// The controller of the object in `slot` may sacrifice it; if they don't, this deals `damage`
    /// to them.
    ControllerMaySacrificeElseDamage { slot: u8, damage: i32 },
    /// "You may tap two untapped creatures and/or Treasures you control. If you do, ... Otherwise,
    /// sacrifice this [permanent]." (`No`, or fewer than two to tap: the source is sacrificed and
    /// the rest doesn't happen.)
    TapTwoElseSacrificeSource,
    /// "You may sacrifice an artifact or discard a card. If you do, ..." (`No`: the rest doesn't
    /// happen).
    MaySacrificeArtifactOrDiscard,
    /// Exile the permanent in `slot`, then return it to the battlefield tapped under its owner's
    /// control.
    ExileReturnTappedUnderOwner(u8),
    /// "Each player sacrifices `n` creatures of their choice." (each player in turn order picks;
    /// then all are sacrificed together)
    EachSacrificesCreatures(u8),
    /// "Choose a creature type. Other permanents you control of that type gain `keywords` until
    /// end of turn."
    ChooseTypeOthersGain(Keywords),
    /// "Each player chooses a creature type. Destroy all creatures that aren't of a type chosen this
    /// way. They can't be regenerated."
    EachChoosesTypeDestroyOtherCreatures,
    /// "Artifact creatures you control gain protection from the color of your choice until end of
    /// turn."
    YourArtifactCreaturesProtectionFromChosenColor,
    /// "Choose creature or land. Reveal the top `n` cards of your library. Put all cards of the
    /// chosen type revealed this way into your hand and the rest into your graveyard."
    ChooseCreatureOrLandRevealTop(u8),
    /// "Each player chooses a color. Then exile each permanent unless it's colorless or it's only
    /// the color its controller chose."
    EachChoosesColorExile,
    /// "Each player may [discard their hand / shuffle their hand and graveyard into their library];
    /// [then each player who does] draw seven cards." (asked in turn order, then done together)
    EachMayDrawSeven { shuffle_graveyard: bool },
    /// "Target opponent draws two cards, then you draw up to four cards. That opponent may repeat
    /// this process as many times as they choose." (the opponent in `slot`)
    OpponentDrawsTwoYouDrawUpToFour(u8),
    /// "Put two cards from your hand both on top of your library or both on the bottom."
    TwoFromHandTopOrBottom,
    /// Magus of the Balance: lands, then cards in hand, then creatures, each player keeping as many
    /// as the player with the fewest has; the rest are sacrificed or discarded.
    Balance,
    /// "Choose an opponent. You and that player each sacrifice a creature. Each player who
    /// sacrificed a creature this way draws two cards."
    ChooseOpponentEachSacrificesCreatureDraws,
    /// "Choose an opponent. Return a creature card from your graveyard to the battlefield, then
    /// that player returns a creature card from their graveyard to the battlefield."
    ChooseOpponentEachReturns,
    /// "Draw X cards. For each card drawn this way, discard a card unless you sacrifice a
    /// permanent."
    DrawXDiscardUnlessSacrifice,
    /// "Target player discards two cards. Put up to one land card discarded this way onto the
    /// battlefield tapped under your control." (the player in `slot`)
    DiscardTwoPutLand(u8),
    /// "Choose a color, then that player reveals their hand and discards all cards of that color."
    /// ("that player": the defending player, or the player a combat damage trigger is about)
    DefendingPlayerDiscardsChosenColor,
}

/// What a `LpPbWhy::W5cChoice` question is (public: every seat sees it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cChoiceAsk {
    /// `Mode(i)`: the keyword the object gains.
    Keyword,
    /// `Pick` the other permanent, or `No`.
    Another,
    /// `Pick` a card to take (`No` where optional).
    Take,
    /// `Pick` a land card among those looked at, or `No` to stop.
    LookLand,
    /// The owner: `Yes` on top, `No` on the bottom.
    OwnerTop,
    /// The controller: `Yes` sacrifices it, `No` takes the damage.
    ControllerSacrifice,
    /// `Pick` an untapped creature or Treasure to tap (`No`: don't, and sacrifice the source).
    TapTwo,
    /// `Pick` an artifact to sacrifice or a card in hand to discard, or `No`.
    SacrificeOrDiscard,
    /// `Pick` a creature to sacrifice (the player asked, in turn).
    SacrificeCreature,
    /// `Mode(i)`: the creature type (`W5cChoiceState::types`).
    CreatureType,
    /// `Mode(c)`: a color (WUBRG).
    Color,
    /// `Mode(0)` creature, `Mode(1)` land.
    CreatureOrLand,
    /// `Yes` to redraw, `No` not to.
    Redraw,
    /// `Amount(n)`: how many cards to draw (0 to 4).
    DrawUpToFour,
    /// The opponent: `Yes` repeats the process, `No` stops.
    Repeat,
    /// `Yes`: on top; `No`: on the bottom.
    TopOrBottom,
    /// `Pick` a card from your hand to put there.
    HandCard,
    /// `Pick` a permanent or card to keep (Balance).
    Keep,
    /// `ChoosePlayer(q)`: the opponent chosen.
    Opponent,
    /// `Pick` a creature card in your graveyard to return.
    ReturnCreature,
    /// `Pick` a permanent to sacrifice or a card in hand to discard.
    SacrificeOrDiscardMust,
    /// `Pick` a card to discard (the player asked).
    Discard,
    /// `Pick` a land card discarded this way, or `No`.
    DiscardedLand,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cChoiceState {
    /// A card with the lane's text is in the game (or a lane effect has resolved).
    pub on: bool,
    /// The object being asked about, with its zone-change count.
    pub obj: Option<(ObjId, u32)>,
    /// The keyword choice's options.
    pub options: [Keywords; 3],
    /// The other-permanent question's kind and action.
    pub another: Option<(W5cChoiceAnother, W5cChoiceAct)>,
    /// The take in progress and how many are taken so far.
    pub take: Option<W5cChoiceTake>,
    pub taken: u8,
    /// Cards milled or looked at.
    pub cards: Vec<ObjId>,
    /// The player looking at `cards` in a library (determinize keeps them for that player).
    pub looker: Option<PlayerId>,
    /// The damage of an owner or controller question.
    pub damage: i32,
    /// Objects chosen so far (to tap, to sacrifice, to keep).
    pub chosen: Vec<ObjId>,
    /// The players still to answer, in turn order (each player's round), and the asking source's
    /// controller.
    pub round: Vec<PlayerId>,
    pub controller: Option<PlayerId>,
    /// How many each player picks this round.
    pub need: u8,
    /// The creature types offered (the last one, "", is a type no creature has) and those chosen.
    pub types: Vec<String>,
    pub chosen_types: Vec<String>,
    /// Each player's color, WUBRG.
    pub colors: [Option<u8>; MAX_SEATS],
    /// Players who said yes.
    pub yes: Vec<PlayerId>,
    /// Balance's step: 0 lands, 1 cards in hand, 2 creatures.
    pub step: u8,
    /// The opponent chosen, or the opponent of a target.
    pub other: Option<PlayerId>,
    /// Cards left to answer for (Read the Runes), or a pending top/bottom answer.
    pub left: u8,
    pub top: Option<bool>,
    /// Players who sacrificed draw this many each once the round is done (Infernal Offering).
    pub draw_after: u8,
    /// The round's flag: the redraw shuffles the graveyard in too.
    pub shuffle_graveyard: bool,
}

impl Game {
    pub(super) fn w5cch_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cch.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_choice.any()
                || f.triggers
                    .iter()
                    .any(|t| matches!(t.when, When::LaneW5cChoice(_)))
        });
    }

    fn w5cch_equipped_attacker(&self, src: ObjId) -> bool {
        self.def_of(src).lp_pb.w5c_choice.equipped_attacker
    }

    fn w5cch_ask(&mut self, p: PlayerId, source: ObjId, k: W5cChoiceAsk) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cChoice(k),
            },
        );
    }

    fn w5cch_stop_rest(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    /// The object `obj` names, if it's still that object.
    fn w5cch_obj(&self) -> Option<ObjId> {
        self.w5cch
            .obj
            .filter(|&(x, z)| self.obj(x).zcc == z)
            .map(|(x, _)| x)
    }

    // ---- hooks (each called only with `w5cch.on`) ----

    /// `c` attacked: its Equipment's new `EquippedAttacks` triggers from `from` on are the
    /// creature's granted ability (CR 603.3a): its controller's, gone if it lost its abilities, and
    /// they remember that creature (`extra`) as that object (`amount`, its zone-change count).
    pub(super) fn w5cch_equipped_attacked(&mut self, c: ObjId, from: usize) {
        let from = from.min(self.triggered.len());
        let (controller, zcc, lost) = (self.obj(c).controller, self.obj(c).zcc, self.lost_abilities(c));
        let mut i = from;
        while i < self.triggered.len() {
            let src = self.triggered[i].source;
            if !self.w5cch_equipped_attacker(src) {
                i += 1;
                continue;
            }
            if lost {
                self.triggered.remove(i);
                continue;
            }
            let t = &mut self.triggered[i];
            t.controller = controller;
            t.extra = Some(c);
            t.amount = zcc as i32;
            i += 1;
        }
    }

    /// `p` cast `card` with mana value `mv`: each opponent's "of the chosen quality" triggers.
    pub(super) fn w5cch_opponent_cast(&mut self, p: PlayerId, card: ObjId, mv: i32) {
        let before = self.triggered.len();
        for q in self.opponents(p) {
            self.fire_with_extra(
                q,
                When::LaneW5cChoice(W5cChoiceWhen::OpponentCastsChosenParity),
                card,
            );
        }
        let new = self.triggered.split_off(before);
        for t in new {
            // `chosen_mode` 0 is odd, 1 even; nothing chosen, nothing matches.
            let odd = match self.obj(t.source).chosen_mode {
                Some(0) => true,
                Some(1) => false,
                _ => continue,
            };
            if (mv % 2 == 1) == odd {
                self.triggered.push(t);
            }
        }
    }

    /// What determinize must leave where it is for `viewer`: the library cards they're looking at.
    pub(super) fn w5cch_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        if self.w5cch.looker == Some(viewer) {
            self.w5cch.cards.clone()
        } else {
            Vec::new()
        }
    }

    // ---- effects ----

    pub(super) fn w5cch_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cChoiceEffect) {
        let (src, p) = (item.source, item.controller);
        self.w5cch.on = true;
        match e {
            W5cChoiceEffect::GainKeywordChoice { who, options } => {
                let x = match who {
                    W5cChoiceWho::Source => Some(src),
                    W5cChoiceWho::Slot(n) => Game::slot_object(item, legal, n),
                    // The attacker, only while it's the same object (CR 400.7).
                    W5cChoiceWho::Extra => item.extra.filter(|&x| self.obj(x).zcc as i32 == item.amount),
                };
                let Some(x) = x.filter(|&x| self.obj(x).zone == Zone::Battlefield) else {
                    return;
                };
                self.w5cch.obj = Some((x, self.obj(x).zcc));
                self.w5cch.options = options;
                self.w5cch_ask(p, src, W5cChoiceAsk::Keyword);
            }
            W5cChoiceEffect::MayAnother { what, act } => {
                self.w5cch.another = Some((what, act));
                if self.w5cch_another_options(p, src).is_empty() {
                    self.w5cch_stop_rest();
                } else {
                    self.w5cch_ask(p, src, W5cChoiceAsk::Another);
                }
            }
            W5cChoiceEffect::MillThenTake { n, take } => {
                let milled = self.mill(p, n as usize);
                self.w5cch.cards = milled
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                self.w5cch.looker = None;
                self.w5cch.take = Some(take);
                self.w5cch.taken = 0;
                self.w5cch_next_take(p, src);
            }
            W5cChoiceEffect::LookTopLandsTapped(n) => {
                let lib = &self.players[p].library;
                self.w5cch.cards = lib.iter().rev().take(n as usize).copied().collect();
                self.w5cch.looker = Some(p);
                self.w5cch_next_land(p, src);
            }
            W5cChoiceEffect::OwnerMayTopElseBottom { slot, damage } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w5cch.obj = Some((x, self.obj(x).zcc));
                self.w5cch.damage = damage;
                let owner = self.obj(x).owner;
                self.w5cch_ask(owner, src, W5cChoiceAsk::OwnerTop);
            }
            W5cChoiceEffect::ControllerMaySacrificeElseDamage { slot, damage } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w5cch.obj = Some((x, self.obj(x).zcc));
                self.w5cch.damage = damage;
                let q = self.obj(x).controller;
                self.w5cch_ask(q, src, W5cChoiceAsk::ControllerSacrifice);
            }
            e => self.w5cch_effect2(item, legal, e),
        }
    }

    fn w5cch_another_options(&self, p: PlayerId, src: ObjId) -> Vec<ObjId> {
        let Some((what, act)) = self.w5cch.another else {
            return Vec::new();
        };
        self.permanents(p)
            .filter(|&x| x != src)
            .filter(|&x| act != W5cChoiceAct::Sacrifice || !self.cant_be_sacrificed(x))
            .filter(|&x| match what {
                W5cChoiceAnother::NonlandPermanent => !self.types_of(x).land,
                W5cChoiceAnother::Permanent => true,
                W5cChoiceAnother::UntappedCreature => self.types_of(x).creature && !self.obj(x).tapped,
            })
            .collect()
    }

    fn w5cch_card_is(&self, c: ObjId, k: W5cChoiceCard) -> bool {
        let t = self.def_of(c).types;
        match k {
            W5cChoiceCard::Creature => t.creature,
            W5cChoiceCard::Land => t.land,
            W5cChoiceCard::Artifact => t.artifact,
            W5cChoiceCard::Permanent => t.is_permanent(),
            W5cChoiceCard::InstantOrSorcery => t.instant || t.sorcery,
        }
    }

    fn w5cch_take_options(&self, p: PlayerId) -> Vec<ObjId> {
        let Some(take) = self.w5cch.take else {
            return Vec::new();
        };
        let pool: Vec<ObjId> = if take.from_milled {
            self.w5cch.cards.clone()
        } else {
            self.players[p].graveyard.clone()
        };
        pool.into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.obj(c).owner == p)
            .filter(|&c| self.w5cch_card_is(c, take.card))
            .collect()
    }

    fn w5cch_next_take(&mut self, p: PlayerId, src: ObjId) {
        let Some(take) = self.w5cch.take else {
            return;
        };
        if self.w5cch.taken < take.up_to && !self.w5cch_take_options(p).is_empty() {
            return self.w5cch_ask(p, src, W5cChoiceAsk::Take);
        }
        self.w5cch.take = None;
        self.w5cch.cards.clear();
    }

    fn w5cch_put(&mut self, p: PlayerId, c: ObjId, to: W5cChoiceTo) {
        match to {
            W5cChoiceTo::Hand => self.move_to(c, Zone::Hand),
            W5cChoiceTo::Battlefield => self.move_to_under(c, p),
            W5cChoiceTo::BattlefieldTapped => {
                // "onto the battlefield tapped" (CR 614.1c), as Gerrard's Hourglass Pendant's.
                let was = std::mem::replace(&mut self.grpd.enter_tapped, vec![c]);
                self.move_to_under(c, p);
                self.grpd.enter_tapped = was;
            }
        }
    }

    fn w5cch_land_options(&self) -> Vec<ObjId> {
        self.w5cch
            .cards
            .iter()
            .copied()
            .filter(|&c| self.obj(c).zone == Zone::Library && self.def_of(c).types.land)
            .collect()
    }

    fn w5cch_next_land(&mut self, p: PlayerId, src: ObjId) {
        if !self.w5cch_land_options().is_empty() {
            return self.w5cch_ask(p, src, W5cChoiceAsk::LookLand);
        }
        self.w5cch.cards.clear();
        self.w5cch.looker = None;
        self.shuffle_library(p);
    }

    // ---- questions ----

    pub(super) fn w5cch_legal(&self, p: PlayerId, source: ObjId, k: W5cChoiceAsk) -> Vec<Action> {
        let picks = |v: Vec<ObjId>| v.into_iter().map(Action::Pick);
        match k {
            W5cChoiceAsk::Keyword => (0..3)
                .filter(|&i| self.w5cch.options[i] != Keywords::NONE)
                .map(|i| Action::Mode(i as u8))
                .collect(),
            W5cChoiceAsk::Another => picks(self.w5cch_another_options(p, source))
                .chain([Action::No])
                .collect(),
            W5cChoiceAsk::Take => {
                let optional = self
                    .w5cch
                    .take
                    .is_some_and(|t| t.optional || self.w5cch.taken > 0);
                picks(self.w5cch_take_options(p))
                    .chain(optional.then_some(Action::No))
                    .collect()
            }
            W5cChoiceAsk::LookLand => picks(self.w5cch_land_options()).chain([Action::No]).collect(),
            k @ (W5cChoiceAsk::TapTwo
            | W5cChoiceAsk::SacrificeOrDiscard
            | W5cChoiceAsk::SacrificeCreature
            | W5cChoiceAsk::CreatureType
            | W5cChoiceAsk::Color
            | W5cChoiceAsk::CreatureOrLand
            | W5cChoiceAsk::Redraw
            | W5cChoiceAsk::DrawUpToFour
            | W5cChoiceAsk::Repeat
            | W5cChoiceAsk::TopOrBottom
            | W5cChoiceAsk::HandCard
            | W5cChoiceAsk::Keep
            | W5cChoiceAsk::Opponent
            | W5cChoiceAsk::ReturnCreature
            | W5cChoiceAsk::SacrificeOrDiscardMust
            | W5cChoiceAsk::Discard
            | W5cChoiceAsk::DiscardedLand) => self.w5cch_legal2(p, source, k),
            W5cChoiceAsk::OwnerTop | W5cChoiceAsk::ControllerSacrifice => {
                let can_sac = k == W5cChoiceAsk::OwnerTop
                    || self.w5cch_obj().is_some_and(|x| {
                        self.obj(x).zone == Zone::Battlefield && !self.cant_be_sacrificed(x)
                    });
                if can_sac {
                    vec![Action::Yes, Action::No]
                } else {
                    vec![Action::No]
                }
            }
        }
    }

    pub(super) fn w5cch_decide(&mut self, source: ObjId, p: PlayerId, k: W5cChoiceAsk, a: Action) {
        match (k, a) {
            (W5cChoiceAsk::Keyword, Action::Mode(i)) => {
                let kw = self
                    .w5cch
                    .options
                    .get(i as usize)
                    .copied()
                    .unwrap_or(Keywords::NONE);
                if let Some(x) = self
                    .w5cch_obj()
                    .filter(|&x| self.obj(x).zone == Zone::Battlefield)
                {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords: kw,
                        dies: None,
                    });
                }
                self.w5cch.obj = None;
            }
            (W5cChoiceAsk::Keyword, _) => self.w5cch.obj = None,
            (W5cChoiceAsk::Another, Action::Pick(c)) => {
                let act = self.w5cch.another.take().map(|e| e.1);
                match act {
                    Some(W5cChoiceAct::Sacrifice) => {
                        self.move_to(c, Zone::Graveyard);
                        self.sacrificed(c, p);
                    }
                    Some(W5cChoiceAct::ReturnToHand) => self.move_to(c, Zone::Hand),
                    Some(W5cChoiceAct::Tap) => self.become_tapped(c),
                    None => {}
                }
            }
            (W5cChoiceAsk::Another, _) => {
                self.w5cch.another = None;
                self.w5cch_stop_rest();
            }
            (W5cChoiceAsk::Take, Action::Pick(c)) => {
                if let Some(take) = self.w5cch.take {
                    self.w5cch_put(p, c, take.to);
                    self.w5cch.cards.retain(|&x| x != c);
                    self.w5cch.taken += 1;
                }
                self.w5cch_next_take(p, source);
            }
            (W5cChoiceAsk::Take, _) => {
                self.w5cch.take = None;
                self.w5cch.cards.clear();
            }
            (W5cChoiceAsk::LookLand, Action::Pick(c)) => {
                self.w5cch.cards.retain(|&x| x != c);
                self.w5cch_put(p, c, W5cChoiceTo::BattlefieldTapped);
                self.w5cch_next_land(p, source);
            }
            (W5cChoiceAsk::LookLand, _) => {
                self.w5cch.cards.clear();
                self.w5cch_next_land(p, source);
            }
            (W5cChoiceAsk::OwnerTop, a) => {
                let Some(x) = self
                    .w5cch_obj()
                    .filter(|&x| self.obj(x).zone == Zone::Battlefield)
                else {
                    return;
                };
                self.w5cch.obj = None;
                let owner = self.obj(x).owner;
                self.move_to(x, Zone::Library); // on top
                if self.obj(x).zone != Zone::Library {
                    return; // replaced (a commander to the command zone)
                }
                if a == Action::Yes {
                    let n = self.w5cch.damage;
                    self.deal_damage(source, Target::Player(owner), n);
                } else {
                    let lib = &mut self.players[owner].library;
                    lib.retain(|&c| c != x);
                    lib.insert(0, x);
                }
            }
            (
                k @ (W5cChoiceAsk::TapTwo
                | W5cChoiceAsk::SacrificeOrDiscard
                | W5cChoiceAsk::SacrificeCreature
                | W5cChoiceAsk::CreatureType
                | W5cChoiceAsk::Color
                | W5cChoiceAsk::CreatureOrLand
                | W5cChoiceAsk::Redraw
                | W5cChoiceAsk::DrawUpToFour
                | W5cChoiceAsk::Repeat
                | W5cChoiceAsk::TopOrBottom
                | W5cChoiceAsk::HandCard
                | W5cChoiceAsk::Keep
                | W5cChoiceAsk::Opponent
                | W5cChoiceAsk::ReturnCreature
                | W5cChoiceAsk::SacrificeOrDiscardMust
                | W5cChoiceAsk::Discard
                | W5cChoiceAsk::DiscardedLand),
                a,
            ) => self.w5cch_decide2(source, p, k, a),
            (W5cChoiceAsk::ControllerSacrifice, a) => {
                let x = self.w5cch_obj();
                self.w5cch.obj = None;
                match x {
                    Some(x) if a == Action::Yes && self.obj(x).zone == Zone::Battlefield => {
                        self.move_to(x, Zone::Graveyard);
                        self.sacrificed(x, p);
                    }
                    _ => {
                        let n = self.w5cch.damage;
                        self.deal_damage(source, Target::Player(p), n);
                    }
                }
            }
        }
    }
}

// ---- choices made in rounds, by several players, or several times ----

impl Game {
    /// The players still in the game in turn order, starting with the active player (CR 101.4).
    fn w5cch_turn_order(&self) -> Vec<PlayerId> {
        let n = self.n_players();
        (0..n)
            .map(|i| (self.active + i) % n)
            .filter(|&q| !self.has_left(q))
            .collect()
    }

    /// The creature types offered: every creature type a creature on the battlefield has, then ""
    /// (a type no creature has: choosing any such type means the same).
    fn w5cch_creature_types(&self) -> Vec<String> {
        let creatures: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature)
            .collect();
        let mut known: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for d in self.defs.iter().filter(|d| d.types.creature) {
            known.extend(d.subtypes.iter().map(|s| s.as_str()));
        }
        let mut v: Vec<String> = known
            .into_iter()
            .filter(|s| !s.is_empty() && !NONCREATURE_SUBTYPES.contains(s))
            .filter(|s| creatures.iter().any(|&x| self.has_subtype(x, s)))
            .take(254)
            .map(String::from)
            .collect();
        v.push(String::new());
        v
    }

    /// Sacrifices `x` if it can be; whether it was.
    fn w5cch_sacrifice(&mut self, x: ObjId) -> bool {
        if self.obj(x).zone != Zone::Battlefield || self.cant_be_sacrificed(x) {
            return false;
        }
        let q = self.obj(x).controller;
        self.move_to(x, Zone::Graveyard);
        self.sacrificed(x, q);
        true
    }

    fn w5cch_discard(&mut self, c: ObjId) {
        if self.obj(c).zone == Zone::Hand {
            self.move_to(c, Zone::Graveyard);
        }
    }

    pub(super) fn w5cch_effect2(&mut self, item: &StackItem, legal: &[bool], e: W5cChoiceEffect) {
        let (src, p) = (item.source, item.controller);
        self.w5cch.controller = Some(p);
        self.w5cch.chosen.clear();
        match e {
            W5cChoiceEffect::TapTwoElseSacrificeSource => {
                if self.w5cch_tap_options(p).len() < 2 {
                    return self.w5cch_untapped_else(src);
                }
                self.w5cch_ask(p, src, W5cChoiceAsk::TapTwo);
            }
            W5cChoiceEffect::MaySacrificeArtifactOrDiscard => {
                if self.w5cch_sac_or_discard_options(p, false).is_empty() {
                    return self.w5cch_stop_rest();
                }
                self.w5cch_ask(p, src, W5cChoiceAsk::SacrificeOrDiscard);
            }
            W5cChoiceEffect::ExileReturnTappedUnderOwner(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(x).zone != Zone::Battlefield {
                    return;
                }
                self.move_to(x, Zone::Exile);
                if self.obj(x).zone == Zone::Exile && !self.is_token(x) {
                    let owner = self.obj(x).owner;
                    let was = std::mem::replace(&mut self.grpd.enter_tapped, vec![x]);
                    self.move_to_under(x, owner);
                    self.grpd.enter_tapped = was;
                }
            }
            W5cChoiceEffect::EachSacrificesCreatures(n) => {
                self.w5cch.round = self.w5cch_turn_order();
                self.w5cch.need = n;
                self.w5cch.draw_after = 0;
                self.w5cch_next_sacrifice(src);
            }
            W5cChoiceEffect::ChooseTypeOthersGain(k) => {
                self.w5cch.options = [k, Keywords::NONE, Keywords::NONE];
                self.w5cch.types = self.w5cch_creature_types();
                self.w5cch.round = vec![p];
                self.w5cch.chosen_types.clear();
                self.w5cch.step = 1; // the grant, not Harsh Mercy's destruction
                self.w5cch_ask(p, src, W5cChoiceAsk::CreatureType);
            }
            W5cChoiceEffect::EachChoosesTypeDestroyOtherCreatures => {
                self.w5cch.types = self.w5cch_creature_types();
                self.w5cch.round = self.w5cch_turn_order();
                self.w5cch.chosen_types.clear();
                self.w5cch.step = 0;
                let q = self.w5cch.round[0];
                self.w5cch_ask(q, src, W5cChoiceAsk::CreatureType);
            }
            W5cChoiceEffect::YourArtifactCreaturesProtectionFromChosenColor => {
                self.w5cch.round = Vec::new();
                self.w5cch.other = None;
                self.w5cch_ask(p, src, W5cChoiceAsk::Color);
            }
            W5cChoiceEffect::DefendingPlayerDiscardsChosenColor => {
                let Some(q) = self
                    .players_for(item, legal, Who::DefendingPlayer)
                    .into_iter()
                    .next()
                else {
                    return;
                };
                self.w5cch.round = Vec::new();
                self.w5cch.other = Some(q);
                self.w5cch_ask(p, src, W5cChoiceAsk::Color);
            }
            W5cChoiceEffect::ChooseCreatureOrLandRevealTop(n) => {
                self.w5cch.left = n;
                self.w5cch_ask(p, src, W5cChoiceAsk::CreatureOrLand);
            }
            W5cChoiceEffect::EachChoosesColorExile => {
                self.w5cch.colors = [None; MAX_SEATS];
                self.w5cch.round = self.w5cch_turn_order();
                let q = self.w5cch.round[0];
                self.w5cch_ask(q, src, W5cChoiceAsk::Color);
            }
            W5cChoiceEffect::EachMayDrawSeven { shuffle_graveyard } => {
                self.w5cch.shuffle_graveyard = shuffle_graveyard;
                self.w5cch.yes.clear();
                self.w5cch.round = self.w5cch_turn_order();
                let q = self.w5cch.round[0];
                self.w5cch_ask(q, src, W5cChoiceAsk::Redraw);
            }
            W5cChoiceEffect::OpponentDrawsTwoYouDrawUpToFour(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                self.w5cch.other = Some(q);
                self.w5cch_trade_round(src);
            }
            W5cChoiceEffect::TwoFromHandTopOrBottom => {
                if !self.players[p].hand.is_empty() {
                    self.w5cch.left = 2;
                    self.w5cch_ask(p, src, W5cChoiceAsk::TopOrBottom);
                }
            }
            W5cChoiceEffect::Balance => {
                self.w5cch.step = 0;
                self.w5cch_balance_step(src);
            }
            W5cChoiceEffect::ChooseOpponentEachSacrificesCreatureDraws => {
                self.w5cch.step = 0;
                self.w5cch_ask(p, src, W5cChoiceAsk::Opponent);
            }
            W5cChoiceEffect::ChooseOpponentEachReturns => {
                self.w5cch.step = 1;
                self.w5cch_ask(p, src, W5cChoiceAsk::Opponent);
            }
            W5cChoiceEffect::DrawXDiscardUnlessSacrifice => {
                let before = self.players[p].hand.len();
                for _ in 0..item.x {
                    self.draw(p);
                }
                let drawn = self.players[p].hand.len().saturating_sub(before);
                self.w5cch.left = drawn.min(u8::MAX as usize) as u8;
                self.w5cch_next_runes(src);
            }
            W5cChoiceEffect::DiscardTwoPutLand(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                self.w5cch.other = Some(q);
                self.w5cch.left = 2;
                self.w5cch_next_discard(src);
            }
            _ => unreachable!("handled in w5cch_effect"),
        }
    }

    // ---- tapping two ----

    fn w5cch_tap_options(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| !self.obj(x).tapped && !self.w5cch.chosen.contains(&x))
            .filter(|&x| self.types_of(x).creature || self.has_subtype(x, "Treasure"))
            .collect()
    }

    /// Not tapped: "Otherwise, sacrifice this", and the rest doesn't happen.
    fn w5cch_untapped_else(&mut self, src: ObjId) {
        self.w5cch.chosen.clear();
        self.w5cch_sacrifice(src);
        self.w5cch_stop_rest();
    }

    // ---- sacrifice or discard ----

    /// Artifacts (any permanent, with `any_permanent`) to sacrifice and cards in hand to discard.
    fn w5cch_sac_or_discard_options(&self, p: PlayerId, any_permanent: bool) -> Vec<ObjId> {
        let perms = self
            .permanents(p)
            .filter(|&x| (any_permanent || self.types_of(x).artifact) && !self.cant_be_sacrificed(x));
        perms.chain(self.players[p].hand.iter().copied()).collect()
    }

    fn w5cch_sac_or_discard(&mut self, c: ObjId) {
        if self.obj(c).zone == Zone::Hand {
            self.w5cch_discard(c);
        } else {
            self.w5cch_sacrifice(c);
        }
    }

    // ---- each player sacrifices ----

    fn w5cch_sac_creature_options(&self, q: PlayerId) -> Vec<ObjId> {
        self.creatures(q)
            .filter(|&x| !self.cant_be_sacrificed(x) && !self.w5cch.chosen.contains(&x))
            .collect()
    }

    /// The next player in the round picks (a player with no more than they must sacrifice
    /// sacrifices them all, nothing to choose); once all have, all are sacrificed together.
    fn w5cch_next_sacrifice(&mut self, src: ObjId) {
        while let Some(&q) = self.w5cch.round.first() {
            let picked = self
                .w5cch
                .chosen
                .iter()
                .filter(|&&x| self.obj(x).controller == q)
                .count();
            let left = (self.w5cch.need as usize).saturating_sub(picked);
            let options = self.w5cch_sac_creature_options(q);
            if left == 0 || options.is_empty() {
                self.w5cch.round.remove(0);
                continue;
            }
            if options.len() <= left {
                self.w5cch.chosen.extend(options);
                self.w5cch.round.remove(0);
                continue;
            }
            return self.w5cch_ask(q, src, W5cChoiceAsk::SacrificeCreature);
        }
        let chosen = std::mem::take(&mut self.w5cch.chosen);
        // Only players whose sacrifice happened draw.
        let mut who: Vec<PlayerId> = Vec::new();
        for x in chosen {
            let q = self.obj(x).controller;
            if self.w5cch_sacrifice(x) {
                who.push(q);
            }
        }
        if self.w5cch.draw_after > 0 {
            // "Each player who sacrificed a creature this way draws two cards." (turn order)
            let order = self.w5cch_turn_order();
            who.sort_by_key(|q| order.iter().position(|o| o == q));
            who.dedup();
            for q in who {
                for _ in 0..self.w5cch.draw_after {
                    self.draw(q);
                }
            }
            self.w5cch.draw_after = 0;
        }
    }

    // ---- types, colors ----

    fn w5cch_type_chosen(&mut self, src: ObjId, i: u8) {
        let t = self.w5cch.types.get(i as usize).cloned().unwrap_or_default();
        if self.w5cch.step == 1 {
            // Selfless Safewright: other permanents you control of that type.
            let p = self
                .w5cch
                .round
                .first()
                .copied()
                .unwrap_or(self.obj(src).controller);
            if t.is_empty() {
                return;
            }
            let kw = self.w5cch.options[0];
            let mine: Vec<ObjId> = self
                .permanents(p)
                .filter(|&x| x != src && self.has_subtype(x, &t))
                .collect();
            for x in mine {
                let zcc = self.obj(x).zcc;
                self.until_eot.push(Modifier {
                    obj: x,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: kw,
                    dies: None,
                });
            }
            return;
        }
        self.w5cch.chosen_types.push(t);
        self.w5cch.round.remove(0);
        if let Some(&q) = self.w5cch.round.first() {
            return self.w5cch_ask(q, src, W5cChoiceAsk::CreatureType);
        }
        let chosen = std::mem::take(&mut self.w5cch.chosen_types);
        let doomed: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).creature)
            .filter(|&x| !chosen.iter().any(|t| !t.is_empty() && self.has_subtype(x, t)))
            .collect();
        for x in doomed {
            self.destroy_no_regen(x);
        }
    }

    fn w5cch_color_chosen(&mut self, src: ObjId, q: PlayerId, c: u8) {
        let c = c % 5;
        if let Some(q) = self.w5cch.other.take().filter(|_| self.w5cch.round.is_empty()) {
            // Crosis, the Purger: that player discards every card of that color.
            let gone: Vec<ObjId> = self.players[q]
                .hand
                .iter()
                .copied()
                .filter(|&x| self.colors_of(x)[c as usize])
                .collect();
            for x in gone {
                self.w5cch_discard(x);
            }
            return;
        }
        if self.w5cch.round.is_empty() {
            // Borg Incursion: artifact creatures you control.
            let mut colors = [false; 5];
            colors[c as usize] = true;
            let turn = self.turn;
            self.protection_grants.retain(|g| g.3 == turn);
            let mine: Vec<ObjId> = self
                .permanents(q)
                .filter(|&x| {
                    let t = self.types_of(x);
                    t.artifact && t.creature
                })
                .collect();
            for x in mine {
                let zcc = self.obj(x).zcc;
                self.protection_grants.push((x, zcc, colors, turn));
            }
            return;
        }
        self.w5cch.colors[q] = Some(c);
        self.w5cch.round.remove(0);
        if let Some(&next) = self.w5cch.round.first() {
            return self.w5cch_ask(next, src, W5cChoiceAsk::Color);
        }
        let doomed: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                let col = self.colors_of(x);
                if !col.iter().any(|&b| b) {
                    return false; // colorless
                }
                let chosen = self.w5cch.colors[self.obj(x).controller];
                let only = chosen.is_some_and(|k| (0..5).all(|i| col[i] == (i == k as usize)));
                !only
            })
            .collect();
        for x in doomed {
            if self.obj(x).zone == Zone::Battlefield {
                self.move_to(x, Zone::Exile);
            }
        }
    }

    // ---- redraws, Trade Secrets ----

    fn w5cch_redraws(&mut self) {
        let yes = std::mem::take(&mut self.w5cch.yes);
        for &q in &yes {
            let hand = self.players[q].hand.clone();
            if self.w5cch.shuffle_graveyard {
                let yard = self.players[q].graveyard.clone();
                for c in hand.into_iter().chain(yard) {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(q);
            } else {
                for c in hand {
                    self.w5cch_discard(c);
                }
            }
        }
        for &q in &yes {
            for _ in 0..7 {
                self.draw(q);
            }
        }
    }

    fn w5cch_trade_round(&mut self, src: ObjId) {
        let (Some(q), Some(p)) = (self.w5cch.other, self.w5cch.controller) else {
            return;
        };
        if self.has_left(q) {
            return;
        }
        self.draw(q);
        self.draw(q);
        self.w5cch_ask(p, src, W5cChoiceAsk::DrawUpToFour);
    }

    // ---- Balance ----

    fn w5cch_balance_pool(&self, q: PlayerId) -> Vec<ObjId> {
        match self.w5cch.step {
            0 => self.permanents(q).filter(|&x| self.types_of(x).land).collect(),
            1 => self.players[q].hand.clone(),
            _ => self.creatures(q).collect(),
        }
    }

    fn w5cch_balance_step(&mut self, src: ObjId) {
        while self.w5cch.step < 3 {
            let order = self.w5cch_turn_order();
            let fewest = order
                .iter()
                .map(|&q| self.w5cch_balance_pool(q).len())
                .min()
                .unwrap_or(0);
            self.w5cch.need = fewest.min(u8::MAX as usize) as u8;
            self.w5cch.chosen.clear();
            self.w5cch.round = order
                .into_iter()
                .filter(|&q| self.w5cch_balance_pool(q).len() > fewest)
                .collect();
            if self.w5cch_balance_next(src) {
                return;
            }
        }
    }

    /// Asks the next player in the round to keep a card; when done, the rest go and the next kind
    /// starts. True if a question is pending.
    fn w5cch_balance_next(&mut self, src: ObjId) -> bool {
        while let Some(&q) = self.w5cch.round.first() {
            let kept = self
                .w5cch
                .chosen
                .iter()
                .filter(|&&x| self.w5cch_balance_pool(q).contains(&x))
                .count();
            if kept < self.w5cch.need as usize {
                self.w5cch_ask(q, src, W5cChoiceAsk::Keep);
                return true;
            }
            self.w5cch.round.remove(0);
        }
        // Everyone above the fewest has chosen: the rest go together.
        let order = self.w5cch_turn_order();
        let fewest = self.w5cch.need as usize;
        let mut gone = Vec::new();
        for q in order {
            let pool = self.w5cch_balance_pool(q);
            if pool.len() > fewest {
                gone.extend(pool.into_iter().filter(|x| !self.w5cch.chosen.contains(x)));
            }
        }
        for x in gone {
            if self.w5cch.step == 1 {
                self.w5cch_discard(x);
            } else {
                self.w5cch_sacrifice(x);
            }
        }
        self.w5cch.chosen.clear();
        self.w5cch.step += 1;
        false
    }

    // ---- returns, Read the Runes, Mind Roots ----

    fn w5cch_return_options(&self, q: PlayerId) -> Vec<ObjId> {
        self.players[q]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature)
            .collect()
    }

    /// Infernal Offering's second half: you return one, then that player returns one.
    fn w5cch_next_return(&mut self, src: ObjId) {
        while let Some(&q) = self.w5cch.round.first() {
            if !self.w5cch_return_options(q).is_empty() {
                return self.w5cch_ask(q, src, W5cChoiceAsk::ReturnCreature);
            }
            self.w5cch.round.remove(0);
        }
    }

    fn w5cch_next_runes(&mut self, src: ObjId) {
        let Some(p) = self.w5cch.controller else {
            return;
        };
        if self.w5cch.left > 0 && !self.w5cch_sac_or_discard_options(p, true).is_empty() {
            self.w5cch.left -= 1;
            return self.w5cch_ask(p, src, W5cChoiceAsk::SacrificeOrDiscardMust);
        }
        self.w5cch.left = 0;
    }

    fn w5cch_next_discard(&mut self, src: ObjId) {
        let (Some(q), Some(p)) = (self.w5cch.other, self.w5cch.controller) else {
            return;
        };
        if self.w5cch.left > 0 && !self.players[q].hand.is_empty() {
            self.w5cch.left -= 1;
            return self.w5cch_ask(q, src, W5cChoiceAsk::Discard);
        }
        self.w5cch.left = 0;
        if !self.w5cch_discarded_lands().is_empty() {
            return self.w5cch_ask(p, src, W5cChoiceAsk::DiscardedLand);
        }
        self.w5cch.chosen.clear();
    }

    fn w5cch_discarded_lands(&self) -> Vec<ObjId> {
        self.w5cch
            .chosen
            .iter()
            .copied()
            .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.land)
            .collect()
    }

    // ---- questions ----

    pub(super) fn w5cch_legal2(&self, p: PlayerId, _source: ObjId, k: W5cChoiceAsk) -> Vec<Action> {
        let picks = |v: Vec<ObjId>| v.into_iter().map(Action::Pick);
        match k {
            W5cChoiceAsk::TapTwo => picks(self.w5cch_tap_options(p)).chain([Action::No]).collect(),
            W5cChoiceAsk::SacrificeOrDiscard => picks(self.w5cch_sac_or_discard_options(p, false))
                .chain([Action::No])
                .collect(),
            W5cChoiceAsk::SacrificeOrDiscardMust => {
                picks(self.w5cch_sac_or_discard_options(p, true)).collect()
            }
            W5cChoiceAsk::SacrificeCreature => picks(self.w5cch_sac_creature_options(p)).collect(),
            W5cChoiceAsk::CreatureType => (0..self.w5cch.types.len())
                .map(|i| Action::Mode(i as u8))
                .collect(),
            W5cChoiceAsk::Color => (0..5).map(Action::Mode).collect(),
            W5cChoiceAsk::CreatureOrLand => vec![Action::Mode(0), Action::Mode(1)],
            // Trade Secrets: no repeating once the opponent's library is empty (the loop ends).
            W5cChoiceAsk::Repeat if self.players[p].library.is_empty() => vec![Action::No],
            W5cChoiceAsk::Redraw | W5cChoiceAsk::Repeat | W5cChoiceAsk::TopOrBottom => {
                vec![Action::Yes, Action::No]
            }
            W5cChoiceAsk::DrawUpToFour => (0..=4).map(Action::Amount).collect(),
            W5cChoiceAsk::HandCard => picks(self.players[p].hand.clone()).collect(),
            W5cChoiceAsk::Keep => picks(
                self.w5cch_balance_pool(p)
                    .into_iter()
                    .filter(|x| !self.w5cch.chosen.contains(x))
                    .collect(),
            )
            .collect(),
            W5cChoiceAsk::Opponent => self
                .opponents(p)
                .into_iter()
                .filter(|&q| !self.has_left(q))
                .map(Action::ChoosePlayer)
                .collect(),
            W5cChoiceAsk::ReturnCreature => picks(self.w5cch_return_options(p)).collect(),
            W5cChoiceAsk::Discard => picks(self.players[p].hand.clone()).collect(),
            W5cChoiceAsk::DiscardedLand => picks(self.w5cch_discarded_lands()).chain([Action::No]).collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn w5cch_decide2(&mut self, src: ObjId, p: PlayerId, k: W5cChoiceAsk, a: Action) {
        match (k, a) {
            (W5cChoiceAsk::TapTwo, Action::Pick(c)) => {
                self.w5cch.chosen.push(c);
                if self.w5cch.chosen.len() >= 2 {
                    for x in std::mem::take(&mut self.w5cch.chosen) {
                        self.become_tapped(x);
                    }
                } else if self.w5cch_tap_options(p).is_empty() {
                    self.w5cch_untapped_else(src);
                } else {
                    self.w5cch_ask(p, src, W5cChoiceAsk::TapTwo);
                }
            }
            (W5cChoiceAsk::TapTwo, _) => self.w5cch_untapped_else(src),
            (W5cChoiceAsk::SacrificeOrDiscard, Action::Pick(c)) => self.w5cch_sac_or_discard(c),
            (W5cChoiceAsk::SacrificeOrDiscard, _) => self.w5cch_stop_rest(),
            (W5cChoiceAsk::SacrificeOrDiscardMust, Action::Pick(c)) => {
                self.w5cch_sac_or_discard(c);
                self.w5cch_next_runes(src);
            }
            (W5cChoiceAsk::SacrificeCreature, Action::Pick(c)) => {
                self.w5cch.chosen.push(c);
                self.w5cch_next_sacrifice(src);
            }
            (W5cChoiceAsk::CreatureType, Action::Mode(i)) => self.w5cch_type_chosen(src, i),
            (W5cChoiceAsk::Color, Action::Mode(c)) => self.w5cch_color_chosen(src, p, c),
            (W5cChoiceAsk::CreatureOrLand, Action::Mode(m)) => {
                let n = self.w5cch.left as usize;
                self.w5cch.left = 0;
                let top: Vec<ObjId> = self.players[p].library.iter().rev().take(n).copied().collect();
                for c in top {
                    let t = self.def_of(c).types;
                    let hit = if m == 0 { t.creature } else { t.land };
                    self.move_to(c, if hit { Zone::Hand } else { Zone::Graveyard });
                }
            }
            (W5cChoiceAsk::Redraw, a) => {
                if a == Action::Yes {
                    self.w5cch.yes.push(p);
                }
                self.w5cch.round.retain(|&q| q != p);
                match self.w5cch.round.first() {
                    Some(&q) => self.w5cch_ask(q, src, W5cChoiceAsk::Redraw),
                    None => self.w5cch_redraws(),
                }
            }
            (W5cChoiceAsk::DrawUpToFour, Action::Amount(n)) => {
                for _ in 0..n.min(4) {
                    self.draw(p);
                }
                if let Some(q) = self.w5cch.other.filter(|&q| !self.has_left(q)) {
                    self.w5cch_ask(q, src, W5cChoiceAsk::Repeat);
                }
            }
            (W5cChoiceAsk::Repeat, Action::Yes) => self.w5cch_trade_round(src),
            (W5cChoiceAsk::Repeat, _) => self.w5cch.other = None,
            (W5cChoiceAsk::TopOrBottom, a) => {
                self.w5cch.top = Some(a == Action::Yes);
                self.w5cch_ask(p, src, W5cChoiceAsk::HandCard);
            }
            (W5cChoiceAsk::HandCard, Action::Pick(c)) => {
                if self.obj(c).zone == Zone::Hand {
                    self.move_to(c, Zone::Library); // on top
                    if self.w5cch.top == Some(false) && self.obj(c).zone == Zone::Library {
                        let lib = &mut self.players[p].library;
                        lib.retain(|&x| x != c);
                        lib.insert(0, c);
                    }
                }
                self.w5cch.left = self.w5cch.left.saturating_sub(1);
                if self.w5cch.left > 0 && !self.players[p].hand.is_empty() {
                    self.w5cch_ask(p, src, W5cChoiceAsk::HandCard);
                } else {
                    self.w5cch.left = 0;
                    self.w5cch.top = None;
                }
            }
            (W5cChoiceAsk::Keep, Action::Pick(c)) => {
                self.w5cch.chosen.push(c);
                if !self.w5cch_balance_next(src) {
                    self.w5cch_balance_step(src);
                }
            }
            (W5cChoiceAsk::Opponent, Action::ChoosePlayer(q)) => {
                self.w5cch.other = Some(q);
                let order: Vec<PlayerId> = self
                    .w5cch_turn_order()
                    .into_iter()
                    .filter(|&x| x == p || x == q)
                    .collect();
                if self.w5cch.step == 0 {
                    // You and that player each sacrifice a creature (turn order), then draws.
                    self.w5cch.round = order;
                    self.w5cch.need = 1;
                    self.w5cch.draw_after = 2;
                    self.w5cch_next_sacrifice(src);
                } else {
                    // You return one, then that player does.
                    self.w5cch.round = vec![p, q];
                    self.w5cch_next_return(src);
                }
            }
            (W5cChoiceAsk::ReturnCreature, Action::Pick(c)) => {
                if self.obj(c).zone == Zone::Graveyard {
                    let owner = self.obj(c).owner;
                    self.move_to_under(c, owner);
                }
                self.w5cch.round.retain(|&q| q != p);
                self.w5cch_next_return(src);
            }
            (W5cChoiceAsk::Discard, Action::Pick(c)) => {
                if self.obj(c).zone == Zone::Hand {
                    self.move_to(c, Zone::Graveyard);
                    self.w5cch.chosen.push(c);
                }
                self.w5cch_next_discard(src);
            }
            (W5cChoiceAsk::DiscardedLand, Action::Pick(c)) => {
                self.w5cch.chosen.clear();
                self.w5cch_put(p, c, W5cChoiceTo::BattlefieldTapped);
            }
            (W5cChoiceAsk::DiscardedLand, _) => self.w5cch.chosen.clear(),
            _ => {}
        }
    }
}
