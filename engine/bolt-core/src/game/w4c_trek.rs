//! Push 4 core, lane trek: the pieces the last Star Trek and Reality Fracture cards need.
//!
//! - [`W4cTrekEffect`]: this lane's effects, one resolver ([`Game::w4c_trek_effect`]).
//! - [`W4cTrekAsk`]: the questions they ask, all as `Decision::LpPbAsk` with
//!   `LpPbWhy::W4cTrekPick` and answered with existing actions; `W4cTrekState::pick` holds what the
//!   answer is for.
//! - [`W4cTrekExt`]: static text on a card. `on` turns the lane's hooks on: without a card that
//!   sets it, every hook is one test of `W4cTrekState::on`.

use super::*;
use crate::effect::{LpPbEffect, RestrictedManaUse};

/// A card's lane trek pieces (`ManaExt::w4c_trek`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cTrekExt {
    /// This is one of the lane's cards: turns the lane's hooks on. Every card using anything here
    /// must set it.
    pub on: bool,
    /// "All [subtype]s ... are goaded" (Koloth), by this permanent's controller.
    pub goads_subtype: Option<&'static str>,
    /// "Creatures you control can't have -1/-1 counters put on them." (Darksteel Angel)
    pub yours_no_minus_counters: bool,
    /// The creature sacrificed for this card's `sacrifice_other_creature` cost must be a nontoken
    /// (The Guardian of Forever); the ability remembers which object that was.
    pub sacrifices_nontoken: bool,
    /// Its triggered abilities' X is the number of opponents their controller attacked this turn,
    /// counted as they're put on the stack, for `Filter::up_to_x` (Martok; CR 601.2c, 603.3d).
    pub x_is_opponents_attacked: bool,
    /// "Artifact creatures you control have '{T}: Add {C}. Spend this mana only to cast an artifact
    /// spell or activate an ability of an artifact source.'" (Ambulatory Reactor)
    pub artifact_creatures_tap_for_artifacts: bool,
}

/// This lane's effects ([`Effect::LaneW4cTrek`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrekEffect {
    // ---- discarding, and what was discarded "this way" ----
    /// You discard `n` cards (`None`: X). `unless_artifact`: one artifact card is enough.
    Discard { n: Option<u8>, unless_artifact: bool },
    /// "When you discard a nonland card this way": the source's trigger number `n` (CR 603.12).
    ReflexiveIfNonlandDiscarded(usize),
    /// A `def` token for each card type among the cards discarded this way.
    TokensPerDiscardedType { def: usize },

    // ---- mana ----
    /// "Add X mana of any one color, where X is the greatest mana value among commanders you
    /// control."
    ManaGreatestCommanderMv,
    /// "Choose a color. Add one mana of that color for each charge counter on this. Spend this mana
    /// only to cast your commander."
    ManaPerChargeForCommander,

    // ---- revealing and searching ----
    /// Parley: each player reveals the top card of their library, then draws a card; a +1/+1
    /// counter on the source for each nonland card revealed this way.
    ParleyCounters,
    /// "You may reveal the top card of your library. If an artifact card is revealed this way, draw
    /// a card. If you don't draw a card this way, put `n` +1/+1 counters on this."
    MayRevealTopArtifactDraws { n: i32 },
    /// The end of that: `n` counters unless you've drawn since `drawn` cards this turn.
    CountersUnlessDrew { n: i32, drawn: u32 },
    /// "Search your library and/or graveyard for a basic land card or a card named [name], reveal
    /// it, and put it into your hand. If you search your library this way, shuffle."
    SearchBasicOrNamed(&'static str),
    /// "Mill `n` cards. You may put up to `up_to` artifact cards from among them into your hand."
    MillUpToArtifactsToHand { n: u8, up_to: u8 },
    /// "Reveal cards from the top of your library until you reveal X creature cards, where X is the
    /// number of opponents you have. Put those onto the battlefield, then shuffle. They're goaded
    /// for the rest of the game. For each, choose a different opponent, who gains control of it."
    RevealCreaturesForOpponents,
    /// "The player in `slot` reveals cards from the top of their library until they reveal a historic
    /// permanent card. You put it onto the battlefield under your control and lose life equal to
    /// its mana value. The rest go on the bottom of that library in a random order."
    RevealHistoricUnderYou { slot: u8 },

    // ---- from your hand ----
    /// The equipped creature that attacked (`StackItem::extra`): draw X cards, then you may put up to
    /// X land cards from your hand onto the battlefield tapped, X the number of other creatures you
    /// control with a permanent of this subtype attached.
    DrawThenLandsPerEquipped(&'static str),
    /// The end of that: up to this many lands.
    LandsFromHandUpTo(u8),
    /// "You may put a creature card from your hand onto the battlefield. That creature gains haste.
    /// At the beginning of the next end step, put it on the bottom of your library": the source's
    /// trigger number `trigger`, whose effect is [`W4cTrekEffect::BottomThatCard`].
    MayPutHastyCreature { trigger: usize },
    /// "Put it on the bottom of your library. When you do, ...": the source's trigger `then`.
    BottomThatCard { then: usize },
    /// "You may put a [subtype] card from your hand or graveyard onto the battlefield."
    MayPutSubtypeFromHandOrGraveyard(&'static str),

    // ---- permanents ----
    /// "The owner of [slot] draws `n` cards, then shuffles that creature into their library."
    OwnerDrawsThenShufflesIn { slot: u8, n: u8 },
    /// The end of that.
    ShuffleIn { slot: u8 },
    /// "Put a +1/+1 counter on each creature you control that entered this turn. If you put two or
    /// more +1/+1 counters on creatures this way, draw a card."
    CountersOnEnteredDrawIfTwo,
    /// "Creatures you control gain [keyword] until end of turn if a creature you control has it",
    /// for flying, fear, first strike, double strike, landwalk, protection, trample and vigilance.
    ShareKeywords,
    /// "Artifact creatures you control gain protection from the color of your choice until end of
    /// turn."
    ArtifactCreaturesProtectionFromChosenColor,
    /// "You may have [slot 0] and [slot 1] fight each other. Whenever a creature that fought this
    /// way dies this turn": the source's trigger number `trigger`.
    MayFightThenWatch { trigger: usize },
    /// "Return that card to the battlefield under its owner's control at the beginning of the next
    /// end step": the creature sacrificed for the cost.
    ReturnSacrificedNextEnd,
    /// The source and the creature in `slot`, if any, phase out at once (CR 702.26).
    PhaseOutSourceAndSlot { slot: u8 },
    /// "This and [slot] are goaded for as long as you control this."
    GoadSourceAndSlotWhileYouControl { slot: u8 },
    /// "Until [the player in slot]'s next turn, they gain protection from everything and their life
    /// total can't change. All nonland permanents they control phase out."
    ProtectLockAndPhaseOut { slot: u8 },
    /// "Exile that token at end of combat": the tokens just created.
    ExileCreatedAtEndOfCombat,
    /// "Each opponent reveals cards from the top of their library until they reveal a creature card.
    /// Assimilate one of the creature cards revealed this way. Then each opponent puts the other
    /// cards they revealed this way on the bottom of their library in a random order."
    OpponentsRevealAssimilateOne,
}

/// The questions the lane asks (`LpPbWhy::W4cTrekPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTrekAsk {
    /// `Discard(card)`: discard it. There are more to come if the effect says so.
    Discard,
    /// `Discard(card)`: discard it; an artifact card ends it, any other card means one more.
    DiscardUnlessArtifact,
    /// `Yes`: reveal the top card of your library; `No`: don't.
    RevealTop,
    /// `Mode(color)`, WUBRG: the color of the mana.
    ManaColor,
    /// `Mode(color)`, WUBRG: the color to gain protection from.
    ProtectionColor,
    /// `Yes`: search the library as well as the graveyard; `No`: the graveyard only.
    SearchLibraryToo,
    /// `Pick(card)`: put this milled artifact card into your hand; `No`: no more.
    MilledArtifact,
    /// `Pick(card)`: put this land card onto the battlefield tapped; `No`: no more.
    LandFromHand,
    /// `Pick(card)`: put this creature card onto the battlefield; `No`: none.
    CreatureFromHand,
    /// `Pick(card)`: put this card from your hand or graveyard onto the battlefield; `No`: none.
    CardFromHandOrGraveyard,
    /// `Yes`: the two creatures fight; `No`: they don't.
    Fight,
    /// `ChoosePlayer(opponent)`: who gains control of `source`.
    WhoGains,
    /// `Pick(card)`: assimilate this creature card, one of those the opponents revealed.
    AssimilateRevealed,
}

/// What an answer is for.
#[derive(Clone, Debug)]
enum W4cTrekOp {
    Discard {
        left: i32,
        unless_artifact: bool,
    },
    RevealTop {
        n: i32,
    },
    ManaColor {
        n: u32,
    },
    ProtectionColor,
    SearchLibraryToo {
        name: &'static str,
    },
    MilledArtifact {
        cards: Vec<ObjId>,
        left: u8,
    },
    LandFromHand {
        left: u8,
    },
    CreatureFromHand {
        trigger: usize,
    },
    CardFromHandOrGraveyard {
        sub: &'static str,
    },
    Fight {
        a: ObjId,
        b: ObjId,
        trigger: usize,
    },
    WhoGains {
        left: Vec<ObjId>,
        given: Vec<(ObjId, PlayerId)>,
    },
    AssimilateRevealed {
        revealed: Vec<(PlayerId, Vec<ObjId>)>,
        creatures: Vec<ObjId>,
    },
}

#[derive(Clone, Debug)]
struct W4cTrekPick {
    op: W4cTrekOp,
    src: ObjId,
    player: PlayerId,
}

/// Protection a creature gained that isn't from a color, a card type or colorless (Concerted Effort).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum W4cTrekProtection {
    Everything,
    /// From spells, and from permanents that were cast this turn (Emrakul, the World Anew).
    SpellsAndCastThisTurn,
    /// From planeswalkers.
    Planeswalkers,
    Subtype(&'static str),
}

/// Lane trek's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTrekState {
    /// Some object in the game is one of the lane's cards (never cleared).
    pub on: bool,
    /// The question being asked.
    pick: Option<W4cTrekPick>,
    /// The cards the resolving effect had discarded.
    discarded: Vec<ObjId>,
    /// Goaded while a player controls a permanent: (creature, its zcc, the permanent, its zcc, the
    /// player).
    goaded_while: Vec<(ObjId, u32, ObjId, u32, PlayerId)>,
    /// To put on the bottom of the library at the beginning of the next end step: (source, trigger,
    /// controller, card, its zcc on the battlefield).
    bottom_at_end: Vec<(ObjId, usize, PlayerId, ObjId, u32)>,
    /// Protection until end of turn: (creature, its zcc, turn, from what).
    protection: Vec<(ObjId, u32, u32, W4cTrekProtection)>,
    /// Nonbasic landwalk until end of turn: (creature, its zcc, turn).
    nonbasic_landwalk: Vec<(ObjId, u32, u32)>,
    /// Life to lose for a permanent whose "enter as a copy" question is still to come: (the permanent,
    /// its zcc, the player); see `w4c_trek_life_due`.
    life_due: Vec<(ObjId, u32, PlayerId)>,
    /// The turn and step mana was last emptied into.
    mana_step: Option<(u32, Step)>,
}

fn top_down(library: &[ObjId]) -> impl Iterator<Item = ObjId> + '_ {
    library.iter().rev().copied()
}

impl Game {
    /// Turns the lane's hooks on for its cards.
    pub(super) fn w4c_trek_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4ctrek.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_trek.on);
    }

    /// Whether `p` controls a permanent whose text `f` finds, abilities intact.
    fn w4c_trek_has(&self, p: PlayerId, f: impl Fn(&W4cTrekExt) -> bool) -> bool {
        self.permanents(p)
            .any(|x| f(&self.def_of(x).mana_ext.w4c_trek) && !self.lost_abilities(x))
    }

    /// `e` runs before the rest of the resolving effects.
    fn w4c_trek_next(&mut self, e: W4cTrekEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cTrek(e));
        }
    }

    /// `payment_sources`' hook, Ambulatory Reactor: `p`'s artifact creatures tap for {C}, for an
    /// artifact spell or an ability of an artifact source (CR 106.6). One that can already pay (a mana
    /// ability of its own, convoke) makes either with the same tap.
    pub(super) fn w4c_trek_artifact_mana(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        v: &mut Vec<(ObjId, ManaSource)>,
    ) {
        for x in self.w4c_trek_reactor_creatures(p, exclude, spell) {
            // More than one entry: its own ability makes more mana than this one.
            match v.iter().filter(|s| s.0 == x).count() {
                0 => v.extend(self.w4c_trek_reactor_mana(p, x).into_iter().map(|m| (x, m))),
                1 => v
                    .iter_mut()
                    .filter(|s| s.0 == x)
                    .for_each(|s| s.1.colorless = true),
                _ => {}
            }
        }
    }

    /// The creatures that have Ambulatory Reactor's mana ability and may use it for `spell`.
    fn w4c_trek_reactor_creatures(&self, p: PlayerId, exclude: Option<ObjId>, spell: PayFor) -> Vec<ObjId> {
        let artifact = matches!(spell, PayFor::Spell(c) | PayFor::Ability(c) if self.types_of(c).artifact);
        if !artifact || !self.w4c_trek_has(p, |e| e.artifact_creatures_tap_for_artifacts) {
            return Vec::new();
        }
        let mut v = self.w4c_trek_artifact_creatures(p);
        v.retain(|&x| {
            Some(x) != exclude
                && self.can_tap(x)
                && !self.lost_abilities(x)
                && !self.activation_stopped(x)
                && !self.abolished(p, x)
        });
        v
    }

    /// What tapping `x` for the Reactor's {C} makes: with Nyxbloom Ancient, Kinnan, Forsaken Monument
    /// and Leyline of Abundance, as `untapped_sources` has them for a permanent's own ability.
    fn w4c_trek_reactor_mana(&self, p: PlayerId, x: ObjId) -> Vec<ManaSource> {
        let c = ManaSource {
            colorless: true,
            ..ManaSource::default()
        };
        let count = |f: fn(&CardDef) -> bool| {
            self.permanents(p)
                .filter(|&y| f(self.def_of(y)) && !self.lost_abilities(y))
                .count()
        };
        let mut n = 3usize.pow(count(|d| d.triples_mana_tapped).min(6) as u32);
        n += count(|d| d.mana_ext.colorless_adds_c);
        if !self.types_of(x).land {
            n += count(|d| d.mana_ext.nonland_add_same);
        }
        let mut v = vec![c; n];
        v.extend(
            self.permanents(p)
                .filter(|&y| !self.lost_abilities(y))
                .filter_map(|y| self.def_of(y).mana_ext.your_creatures_add)
                .map(|color| ManaSource::of(&[color])),
        );
        v
    }

    /// Whether `x`'s own mana ability costs more than {T}, or hurts.
    fn w4c_trek_mana_costs_more(&self, x: ObjId) -> bool {
        let d = self.def_of(x);
        d.mana_ext.mana_life_cost > 0
            || d.mana_ext.counter_mana_no_tap
            || d.mana_ext.sac_mana_no_tap
            || d.mana_taps_creature
            || d.mana_tap_damage > 0
            || self.sacs_for_mana(x)
    }

    /// `bill` is about to be paid from `all` (floating mana has no source): each creature whose own
    /// mana ability costs more than {T} makes the Reactor's {C} instead, if that pays too. Those
    /// creatures: they only tap ([`Game::w4c_trek_reactor_tapped`]).
    pub(super) fn w4c_trek_reactor_pays(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        bill: &ManaCost,
        all: &mut Vec<(Option<ObjId>, ManaSource)>,
    ) -> Vec<ObjId> {
        let mut only_tap = Vec::new();
        for x in self.w4c_trek_reactor_creatures(p, exclude, spell) {
            let Some(at) = all.iter().position(|s| s.0 == Some(x)) else {
                continue;
            };
            if !self.w4c_trek_mana_costs_more(x) {
                continue;
            }
            let mut with = all.clone();
            with.retain(|s| s.0 != Some(x));
            for m in self.w4c_trek_reactor_mana(p, x) {
                with.insert(at, (Some(x), m));
            }
            let plain: Vec<ManaSource> = with.iter().map(|s| s.1).collect();
            if crate::mana::pay(bill, &plain).is_some() {
                *all = with;
                only_tap.push(x);
            }
        }
        only_tap
    }

    /// The same for the payment sources alone, with `pool` floating.
    pub(super) fn w4c_trek_reactor_pays_from(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
        bill: &ManaCost,
        pool: &[ManaSource],
        sources: &mut Vec<(ObjId, ManaSource)>,
    ) -> Vec<ObjId> {
        let mut all: Vec<(Option<ObjId>, ManaSource)> = pool.iter().map(|&m| (None, m)).collect();
        all.extend(sources.iter().map(|&(x, m)| (Some(x), m)));
        let only_tap = self.w4c_trek_reactor_pays(p, exclude, spell, bill, &mut all);
        if !only_tap.is_empty() {
            *sources = all.into_iter().filter_map(|(x, m)| Some((x?, m))).collect();
        }
        only_tap
    }

    /// One mana of `x`'s Reactor ability is spent on `spell`: its cost is {T}, and nothing its own
    /// mana ability costs or does.
    pub(super) fn w4c_trek_reactor_tapped(&mut self, p: PlayerId, x: ObjId, spell: PayFor) {
        if self.types_of(x).snow {
            self.snow_paid += 1; // CR 107.4h
        }
        self.note_treasure_mana(x, spell);
        if self.obj(x).tapped {
            return; // more mana from the same tap
        }
        self.become_tapped(x);
        self.land_tapped_for_mana(p, x);
        self.fire_source(x, When::TappedForMana);
        self.fire_opponent_taps_artifact_for_mana(x);
    }

    /// How many differently named lands `p` controls. A face-down one has no name (CR 708.2a).
    pub(super) fn w4c_trek_land_names(&self, p: PlayerId) -> usize {
        let mut names: Vec<&str> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land)
            .map(|x| self.name_of(x))
            .filter(|n| !n.is_empty())
            .collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }

    // ------------------------------------------------------------ questions

    fn w4c_trek_ask(&mut self, src: ObjId, player: PlayerId, op: W4cTrekOp) {
        let mut source = src;
        let ask = match &op {
            W4cTrekOp::Discard {
                unless_artifact: true,
                ..
            } => W4cTrekAsk::DiscardUnlessArtifact,
            W4cTrekOp::Discard { .. } => W4cTrekAsk::Discard,
            W4cTrekOp::RevealTop { .. } => W4cTrekAsk::RevealTop,
            W4cTrekOp::ManaColor { .. } => W4cTrekAsk::ManaColor,
            W4cTrekOp::ProtectionColor => W4cTrekAsk::ProtectionColor,
            W4cTrekOp::SearchLibraryToo { .. } => W4cTrekAsk::SearchLibraryToo,
            W4cTrekOp::MilledArtifact { .. } => W4cTrekAsk::MilledArtifact,
            W4cTrekOp::LandFromHand { .. } => W4cTrekAsk::LandFromHand,
            W4cTrekOp::CreatureFromHand { .. } => W4cTrekAsk::CreatureFromHand,
            W4cTrekOp::CardFromHandOrGraveyard { .. } => W4cTrekAsk::CardFromHandOrGraveyard,
            W4cTrekOp::Fight { .. } => W4cTrekAsk::Fight,
            W4cTrekOp::WhoGains { left, .. } => {
                source = left.first().copied().unwrap_or(src);
                W4cTrekAsk::WhoGains
            }
            W4cTrekOp::AssimilateRevealed { .. } => W4cTrekAsk::AssimilateRevealed,
        };
        self.w4ctrek.pick = Some(W4cTrekPick { op, src, player });
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cTrekPick(ask),
            },
        );
    }

    /// The cards in `p`'s hand (and graveyard) `f` accepts.
    fn w4c_trek_cards(&self, p: PlayerId, graveyard: bool, f: impl Fn(&CardDef) -> bool) -> Vec<ObjId> {
        let pl = &self.players[p];
        let yard: &[ObjId] = if graveyard { &pl.graveyard } else { &[] };
        pl.hand
            .iter()
            .chain(yard)
            .copied()
            .filter(|&c| f(self.def_of(c)))
            .collect()
    }

    fn w4c_trek_subtype_cards(&self, p: PlayerId, sub: &str) -> Vec<ObjId> {
        self.w4c_trek_cards(p, true, |d| {
            d.types.is_permanent() && d.subtypes.iter().any(|s| s == sub)
        })
    }

    /// `LpPbWhy::W4cTrekPick`'s answers.
    pub(super) fn w4c_trek_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4ctrek.pick.as_ref() else {
            return vec![Action::No];
        };
        let or_no = |cards: Vec<ObjId>| -> Vec<Action> {
            cards.into_iter().map(Action::Pick).chain([Action::No]).collect()
        };
        match &k.op {
            W4cTrekOp::Discard { .. } => {
                let hand = &self.players[k.player].hand;
                hand.iter().map(|&c| Action::Discard(c)).collect()
            }
            W4cTrekOp::RevealTop { .. } | W4cTrekOp::SearchLibraryToo { .. } | W4cTrekOp::Fight { .. } => {
                vec![Action::Yes, Action::No]
            }
            W4cTrekOp::ManaColor { .. } | W4cTrekOp::ProtectionColor => (0..5).map(Action::Mode).collect(),
            W4cTrekOp::MilledArtifact { cards, .. } => or_no(cards.clone()),
            W4cTrekOp::LandFromHand { .. } => or_no(self.w4c_trek_cards(k.player, false, |d| d.types.land)),
            W4cTrekOp::CreatureFromHand { .. } => {
                or_no(self.w4c_trek_cards(k.player, false, |d| d.types.creature))
            }
            W4cTrekOp::CardFromHandOrGraveyard { sub } => or_no(self.w4c_trek_subtype_cards(k.player, sub)),
            W4cTrekOp::WhoGains { given, .. } => {
                let open = self.w4c_trek_ungiven(k.player, given);
                open.into_iter().map(Action::ChoosePlayer).collect()
            }
            W4cTrekOp::AssimilateRevealed { creatures, .. } => {
                // A player who left took their cards along (CR 800.4a).
                let there = |c: &ObjId| self.obj(*c).zone == Zone::Library;
                let v: Vec<Action> = creatures
                    .iter()
                    .copied()
                    .filter(there)
                    .map(Action::Pick)
                    .collect();
                if v.is_empty() {
                    vec![Action::No]
                } else {
                    v
                }
            }
        }
    }

    /// `p`'s opponents not yet chosen in `given`.
    fn w4c_trek_ungiven(&self, p: PlayerId, given: &[(ObjId, PlayerId)]) -> Vec<PlayerId> {
        self.opponents(p)
            .filter(|&q| given.iter().all(|g| g.1 != q))
            .collect()
    }

    /// An answer to `LpPbWhy::W4cTrekPick`.
    pub(super) fn w4c_trek_decide(&mut self, a: Action) {
        let Some(W4cTrekPick { op, src, player: p }) = self.w4ctrek.pick.take() else {
            return;
        };
        match (op, a) {
            (
                W4cTrekOp::Discard {
                    left,
                    unless_artifact,
                },
                Action::Discard(c),
            ) => {
                let artifact = self.def_of(c).types.artifact;
                self.move_to(c, Zone::Graveyard);
                self.w4ctrek.discarded.push(c);
                let done = left <= 1 || (unless_artifact && artifact);
                if !done && !self.players[p].hand.is_empty() {
                    // The first card wasn't an artifact, so the second is any card at all.
                    let op = W4cTrekOp::Discard {
                        left: left - 1,
                        unless_artifact: false,
                    };
                    self.w4c_trek_ask(src, p, op);
                }
            }
            (W4cTrekOp::RevealTop { n }, a) => {
                let drawn = self.draws_this_turn[p];
                self.w4c_trek_next(W4cTrekEffect::CountersUnlessDrew { n, drawn });
                let top = self.players[p].library.last();
                let artifact = top.is_some_and(|&c| self.def_of(c).types.artifact);
                if a == Action::Yes && artifact {
                    self.draws_with_dredge(vec![(p, 1)], false);
                }
            }
            (W4cTrekOp::ManaColor { n }, Action::Mode(c)) => {
                let mut mask = [false; 5];
                mask[c as usize % 5] = true;
                self.add_restricted_mana(p, RestrictedManaUse::W4cTrekYourCommander(p as u8), mask, n);
            }
            (W4cTrekOp::ProtectionColor, Action::Mode(c)) => {
                let mut colors = [false; 5];
                colors[c as usize % 5] = true;
                let turn = self.turn;
                self.protection_grants.retain(|g| g.3 == turn);
                for x in self.w4c_trek_artifact_creatures(p) {
                    let zcc = self.obj(x).zcc;
                    self.protection_grants.push((x, zcc, colors, turn));
                }
            }
            (W4cTrekOp::SearchLibraryToo { name }, a) => self.w4c_trek_search(p, name, a == Action::Yes),
            (W4cTrekOp::MilledArtifact { mut cards, left }, Action::Pick(c)) => {
                cards.retain(|&x| x != c);
                self.move_to(c, Zone::Hand);
                if left > 1 && !cards.is_empty() {
                    let left = left - 1;
                    self.w4c_trek_ask(src, p, W4cTrekOp::MilledArtifact { cards, left });
                }
            }
            (W4cTrekOp::LandFromHand { left }, Action::Pick(c)) => {
                self.move_to(c, Zone::Battlefield);
                if self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).tapped = true;
                }
                self.w4c_trek_next(W4cTrekEffect::LandsFromHandUpTo(left - 1));
            }
            (W4cTrekOp::CreatureFromHand { trigger }, Action::Pick(c)) => {
                self.move_to(c, Zone::Battlefield);
                if self.obj(c).zone == Zone::Battlefield {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(Keywords::HASTE); // no duration: as long as it's there
                    let zcc = o.zcc;
                    self.w4ctrek.bottom_at_end.push((src, trigger, p, c, zcc));
                }
            }
            (W4cTrekOp::CardFromHandOrGraveyard { .. }, Action::Pick(c)) => self.move_to_under(c, p),
            (W4cTrekOp::Fight { a: x, b: y, trigger }, Action::Yes) => {
                for c in [x, y] {
                    // "Whenever a creature that fought this way dies this turn" (CR 603.7).
                    let entry = (c, self.obj(c).zcc, src, trigger, p, self.turn);
                    self.delayed_slot_dies.push(entry);
                }
                let (px, py) = (self.power(x), self.power(y));
                if px > 0 {
                    self.deal_damage(x, Target::Object(y), px);
                }
                if py > 0 {
                    self.deal_damage(y, Target::Object(x), py);
                }
            }
            (W4cTrekOp::WhoGains { mut left, mut given }, Action::ChoosePlayer(q)) => {
                if !left.is_empty() {
                    given.push((left.remove(0), q));
                }
                self.w4c_trek_give(src, p, left, given);
            }
            (W4cTrekOp::AssimilateRevealed { revealed, .. }, Action::Pick(c)) => {
                self.w4c_trek_assimilate_one(p, revealed, Some(c));
            }
            (W4cTrekOp::AssimilateRevealed { revealed, .. }, _) => {
                self.w4c_trek_assimilate_one(p, revealed, None); // nobody left to take one from
            }
            _ => {} // `No`: nothing, or no more
        }
    }

    // ------------------------------------------------------------ effects

    fn w4c_trek_artifact_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p).filter(|&x| self.types_of(x).artifact).collect()
    }

    pub(super) fn w4c_trek_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTrekEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cTrekEffect::Discard { n, unless_artifact } => {
                self.w4ctrek.discarded.clear();
                let left = n.map_or(i32::from(item.x), i32::from);
                if left > 0 && !self.players[p].hand.is_empty() {
                    self.w4c_trek_ask(
                        src,
                        p,
                        W4cTrekOp::Discard {
                            left,
                            unless_artifact,
                        },
                    );
                }
            }
            W4cTrekEffect::ReflexiveIfNonlandDiscarded(n) => {
                let discarded = std::mem::take(&mut self.w4ctrek.discarded);
                if discarded.iter().any(|&c| !self.def_of(c).types.land) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(src, p)
                    });
                }
            }
            W4cTrekEffect::TokensPerDiscardedType { def } => {
                let mut seen = [false; 9];
                for c in std::mem::take(&mut self.w4ctrek.discarded) {
                    let d = self.def_of(c);
                    let t = d.types;
                    let has = [
                        t.artifact,
                        t.battle,
                        t.creature,
                        t.enchantment,
                        t.instant,
                        t.land,
                        t.planeswalker,
                        t.sorcery,
                        d.lp_pa.kindred, // CR 308
                    ];
                    seen.iter_mut().zip(has).for_each(|(a, b)| *a |= b);
                }
                let n = seen.iter().filter(|&&b| b).count() as u8;
                if n > 0 {
                    let who = Who::You;
                    self.run_effect(item, legal, Effect::CreateToken { who, def, n });
                }
            }
            W4cTrekEffect::ManaGreatestCommanderMv => {
                let n = self
                    .permanents(p)
                    .filter(|&x| self.is_commander(x))
                    .map(|x| self.def_of(x).cost.mana_value())
                    .max()
                    .unwrap_or(0);
                if n > 0 {
                    self.run_effect(item, legal, Effect::AddManaOneColor(n.min(255) as u8));
                }
            }
            W4cTrekEffect::ManaPerChargeForCommander => {
                let n = self.obj(src).kind_counters.max(0) as u32;
                if n > 0 {
                    self.w4c_trek_ask(src, p, W4cTrekOp::ManaColor { n });
                }
            }
            W4cTrekEffect::ParleyCounters => {
                let players: Vec<PlayerId> = self.apnap().collect();
                let n = players
                    .iter()
                    .filter_map(|&q| self.players[q].library.last())
                    .filter(|&&c| !self.def_of(c).types.land)
                    .count() as i32;
                if n > 0 {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.push_front(Effect::CountersSelf { n });
                    }
                }
                self.draws_with_dredge(players.into_iter().map(|q| (q, 1)).collect(), false);
            }
            W4cTrekEffect::MayRevealTopArtifactDraws { n } => {
                if self.players[p].library.is_empty() {
                    self.run_effect(item, legal, Effect::CountersSelf { n }); // no card to draw
                } else {
                    self.w4c_trek_ask(src, p, W4cTrekOp::RevealTop { n });
                }
            }
            W4cTrekEffect::CountersUnlessDrew { n, drawn } => {
                if self.draws_this_turn[p] <= drawn {
                    self.run_effect(item, legal, Effect::CountersSelf { n });
                }
            }
            W4cTrekEffect::SearchBasicOrNamed(name) => {
                self.w4c_trek_ask(src, p, W4cTrekOp::SearchLibraryToo { name })
            }
            W4cTrekEffect::MillUpToArtifactsToHand { n, up_to } => {
                let mut cards = self.mill(p, n as usize);
                cards.retain(|&c| {
                    self.def_of(c).types.artifact && matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile)
                });
                if !cards.is_empty() && up_to > 0 {
                    self.w4c_trek_ask(src, p, W4cTrekOp::MilledArtifact { cards, left: up_to });
                }
            }
            W4cTrekEffect::RevealCreaturesForOpponents => {
                let x = self.opponents(p).count();
                let mut found: Vec<ObjId> = top_down(&self.players[p].library)
                    .filter(|&c| self.def_of(c).types.creature)
                    .take(x)
                    .collect();
                for &c in &found {
                    self.move_to(c, Zone::Battlefield);
                }
                self.entered_together(&found); // all at once (CR 603.6a)
                self.shuffle_library(p);
                found.retain(|&c| self.obj(c).zone == Zone::Battlefield);
                for &c in &found {
                    let zcc = self.obj(c).zcc;
                    self.goaded.push((c, zcc, u32::MAX, p)); // for the rest of the game
                }
                self.w4c_trek_give(src, p, found, Vec::new());
            }
            W4cTrekEffect::RevealHistoricUnderYou { slot } => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    self.w4c_trek_reveal_historic(p, q);
                }
            }
            W4cTrekEffect::DrawThenLandsPerEquipped(sub) => {
                let equipped = |c: ObjId| {
                    let on = Some((c, self.obj(c).zcc));
                    self.battlefield
                        .iter()
                        .any(|&x| self.obj(x).attached_to == on && self.has_subtype(x, sub))
                };
                let n = self
                    .creatures(p)
                    .filter(|&c| Some(c) != item.extra && equipped(c))
                    .count()
                    .min(255) as u8;
                if n > 0 {
                    self.w4c_trek_next(W4cTrekEffect::LandsFromHandUpTo(n));
                    self.draws_with_dredge(vec![(p, u32::from(n))], false);
                }
            }
            W4cTrekEffect::LandsFromHandUpTo(left) => {
                if left > 0 && !self.w4c_trek_cards(p, false, |d| d.types.land).is_empty() {
                    self.w4c_trek_ask(src, p, W4cTrekOp::LandFromHand { left });
                }
            }
            W4cTrekEffect::MayPutHastyCreature { trigger } => {
                if !self.w4c_trek_cards(p, false, |d| d.types.creature).is_empty() {
                    self.w4c_trek_ask(src, p, W4cTrekOp::CreatureFromHand { trigger });
                }
            }
            W4cTrekEffect::BottomThatCard { then } => {
                let Some(c) = item.extra else { return };
                let o = self.obj(c);
                // CR 603.7c: only the object that was put onto the battlefield.
                if o.zone != Zone::Battlefield || o.zcc as i32 != item.amount {
                    return;
                }
                let owner = o.owner;
                self.move_to(c, Zone::Library);
                let library = &mut self.players[owner].library;
                if let Some(i) = library.iter().position(|&x| x == c) {
                    library.remove(i);
                    library.insert(0, c);
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(then), // "when you do" (CR 603.12)
                        ..Game::casting(src, p)
                    });
                }
            }
            W4cTrekEffect::MayPutSubtypeFromHandOrGraveyard(sub) => {
                if !self.w4c_trek_subtype_cards(p, sub).is_empty() {
                    self.w4c_trek_ask(src, p, W4cTrekOp::CardFromHandOrGraveyard { sub });
                }
            }
            W4cTrekEffect::OwnerDrawsThenShufflesIn { slot, n } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let owner = self.obj(x).owner;
                    self.w4c_trek_next(W4cTrekEffect::ShuffleIn { slot });
                    self.draws_with_dredge(vec![(owner, u32::from(n))], false);
                }
            }
            W4cTrekEffect::ShuffleIn { slot } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let owner = self.obj(x).owner;
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Library);
                    }
                    self.shuffle_library(owner); // even if it went elsewhere
                }
            }
            W4cTrekEffect::CountersOnEnteredDrawIfTwo => {
                let turn = self.turn;
                let new: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&x| self.obj(x).entered_turn == turn)
                    .collect();
                let mut put = 0;
                for x in new {
                    let before = self.obj(x).counters;
                    self.add_counters(x, 1);
                    put += self.obj(x).counters - before;
                }
                if put >= 2 {
                    self.draws_with_dredge(vec![(p, 1)], false);
                }
            }
            W4cTrekEffect::ShareKeywords => self.w4c_trek_share(p),
            W4cTrekEffect::ArtifactCreaturesProtectionFromChosenColor => {
                if !self.w4c_trek_artifact_creatures(p).is_empty() {
                    self.w4c_trek_ask(src, p, W4cTrekOp::ProtectionColor);
                }
            }
            W4cTrekEffect::MayFightThenWatch { trigger } => {
                // CR 701.14b: if either creature is gone or no longer a creature, neither fights.
                let both = (
                    Game::slot_object(item, legal, 0),
                    Game::slot_object(item, legal, 1),
                );
                if let (Some(a), Some(b)) = both {
                    let there = |x| self.obj(x).zone == Zone::Battlefield && self.types_of(x).creature;
                    if there(a) && there(b) {
                        self.w4c_trek_ask(src, p, W4cTrekOp::Fight { a, b, trigger });
                    }
                }
            }
            W4cTrekEffect::ReturnSacrificedNextEnd => {
                let Some(c) = item.extra else { return };
                let (zone, zcc) = (self.obj(c).zone, self.obj(c).zcc);
                // The card it became as the cost was paid (CR 400.7j), noted in `amount`.
                let same = item.amount == 0 || zcc as i32 == item.amount;
                if same && matches!(zone, Zone::Graveyard | Zone::Exile) && !self.is_token(c) {
                    self.delayed_returns.push((c, zcc, 0));
                }
            }
            W4cTrekEffect::PhaseOutSourceAndSlot { slot } => {
                let source = Some(src).filter(|_| self.still_same_source(item));
                for x in source.into_iter().chain(Game::slot_object(item, legal, slot)) {
                    if self.battlefield.contains(&x) {
                        let q = self.obj(x).controller;
                        self.phase_out(x, q);
                    }
                }
            }
            W4cTrekEffect::GoadSourceAndSlotWhileYouControl { slot } => {
                // CR 611.2b: nothing if you no longer control the source.
                let sz = self.obj(src).zcc;
                let hold = (src, sz, src, sz, p);
                if !self.still_same_source(item) || !self.w4c_trek_still_controls(&hold) {
                    return;
                }
                self.w4ctrek.goaded_while.push(hold);
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.battlefield.contains(&x) {
                        let zcc = self.obj(x).zcc;
                        self.w4ctrek.goaded_while.push((x, zcc, src, sz, p));
                    }
                }
            }
            W4cTrekEffect::ProtectLockAndPhaseOut { slot } => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let next = self.next_turn_of(q);
                    self.player_protected_until[q] = Some(next);
                    self.life_locked_until[q] = Some(next);
                    let theirs: Vec<ObjId> = self.permanents(q).filter(|&x| !self.types_of(x).land).collect();
                    // Something attached to one of them phases out with it, indirectly (CR 702.26g).
                    for x in theirs {
                        if self.battlefield.contains(&x) {
                            self.phase_out(x, q);
                        }
                    }
                }
            }
            W4cTrekEffect::ExileCreatedAtEndOfCombat => {
                for id in self.last_created.clone() {
                    self.obj_mut(id).exile_end_combat = true;
                }
            }
            W4cTrekEffect::OpponentsRevealAssimilateOne => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                let mut revealed = Vec::new();
                let mut creatures = Vec::new();
                for q in opponents {
                    let mut cards = Vec::new();
                    for c in top_down(&self.players[q].library) {
                        cards.push(c);
                        if self.def_of(c).types.creature {
                            creatures.push(c);
                            break;
                        }
                    }
                    revealed.push((q, cards));
                }
                match creatures[..] {
                    [] => self.w4c_trek_assimilate_one(p, revealed, None),
                    [c] => self.w4c_trek_assimilate_one(p, revealed, Some(c)),
                    _ => self.w4c_trek_ask(src, p, W4cTrekOp::AssimilateRevealed { revealed, creatures }),
                }
            }
        }
    }

    /// The cards revealed to all while Gift of Perfection's question is open: `determinize` keeps them.
    pub(super) fn w4c_trek_pinned(&self) -> Vec<ObjId> {
        match &self.w4ctrek.pick {
            Some(W4cTrekPick {
                op: W4cTrekOp::AssimilateRevealed { revealed, .. },
                ..
            }) => revealed.iter().flat_map(|e| e.1.iter().copied()).collect(),
            _ => Vec::new(),
        }
    }

    /// Gift of Perfection: `p` assimilates `one`, then each opponent puts the other cards they
    /// revealed on the bottom of their library in a random order.
    fn w4c_trek_assimilate_one(
        &mut self,
        p: PlayerId,
        revealed: Vec<(PlayerId, Vec<ObjId>)>,
        one: Option<ObjId>,
    ) {
        if let Some(c) = one {
            self.w4c_gaps1_assimilate(p, c);
        }
        for (q, mut cards) in revealed {
            if self.has_left(q) {
                continue;
            }
            cards.retain(|&c| Some(c) != one);
            self.put_among_rest(q, cards, false);
        }
    }

    /// Dack Fayden: the next of `left` goes to an opponent `p` chooses, a different one each; once
    /// all are chosen, they gain control at the same time.
    fn w4c_trek_give(
        &mut self,
        src: ObjId,
        p: PlayerId,
        left: Vec<ObjId>,
        mut given: Vec<(ObjId, PlayerId)>,
    ) {
        let open = self.w4c_trek_ungiven(p, &given);
        if !left.is_empty() && open.len() > 1 {
            return self.w4c_trek_ask(src, p, W4cTrekOp::WhoGains { left, given });
        }
        given.extend(left.into_iter().zip(open)); // one opponent left: nothing to choose
        for (x, q) in given {
            self.lppd_give_control(x, q);
        }
    }

    /// Jhoira: `q` reveals until a historic permanent card, which `p` takes.
    fn w4c_trek_reveal_historic(&mut self, p: PlayerId, q: PlayerId) {
        let mut rest: Vec<ObjId> = Vec::new();
        let mut found = None;
        for c in top_down(&self.players[q].library) {
            // CR 700.6: an artifact, a legendary or a Saga.
            if self.def_of(c).types.is_permanent() && self.picks(c, Pick::LpPbHistoric) {
                found = Some(c);
                break;
            }
            rest.push(c);
        }
        if let Some(c) = found {
            self.move_to_under(c, p);
            if self.obj(c).zone == Zone::Battlefield {
                let zcc = self.obj(c).zcc;
                self.w4ctrek.life_due.push((c, zcc, p));
                if self.def_of(c).gr_pc.w3c_c.enter.is_none() {
                    self.w4c_trek_life_due();
                } // else once it's known what it entered as
            }
        }
        self.rng.shuffle(&mut rest);
        let library = &mut self.players[q].library;
        library.retain(|c| !rest.contains(c));
        library.splice(0..0, rest);
    }

    /// Jhoira: "lose life equal to that permanent's mana value". Of one that may have entered as a copy,
    /// it's the copy's: its choice is made as it enters (CR 614.12a), but asked just before a player gets
    /// priority, and `w3cc_before_priority` calls this once nothing is left to ask.
    pub(super) fn w4c_trek_life_due(&mut self) {
        for (c, zcc, p) in std::mem::take(&mut self.w4ctrek.life_due) {
            let life = self.def_of(c).cost.mana_value() as i32;
            if life > 0 && self.obj(c).zcc == zcc {
                self.lose_life(p, life);
            }
        }
    }

    /// Captain Kirk's search of `p`'s graveyard, and library if `library`.
    fn w4c_trek_search(&mut self, p: PlayerId, name: &'static str, library: bool) {
        let mut cards: Vec<ObjId> = Vec::new();
        if library {
            cards.extend(&self.players[p].library);
        }
        cards.extend(&self.players[p].graveyard);
        let pick = Pick::W4cTrekBasicLandOrNamed(name);
        cards.retain(|&c| self.picks(c, pick));
        if library {
            // "If you search your library this way, shuffle", after the card is put.
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneLpPb(LpPbEffect::ShuffleYourLibrary));
            }
            self.lppd_searching(p); // Leonin Arbiter, Aven Mindcensor, Stranglehold, Opposition Agent
        } else {
            self.lppd.search_ctx = None; // his other ability may have searched the library this turn
        }
        if !cards.is_empty() {
            self.ask(
                p,
                Decision::LookPick {
                    cards,
                    pick,
                    to: LookTo::Hand,
                    rest: None,
                },
            );
        }
    }

    /// Concerted Effort: what one of `p`'s creatures has, all of them gain until end of turn.
    fn w4c_trek_share(&mut self, p: PlayerId) {
        const SHARED: [Keywords; 9] = [
            Keywords::FLYING,
            Keywords::FEAR,
            Keywords::FIRST_STRIKE,
            Keywords::DOUBLE_STRIKE,
            Keywords::ISLANDWALK,
            Keywords::FORESTWALK,
            Keywords::SWAMPWALK,
            Keywords::TRAMPLE,
            Keywords::VIGILANCE,
        ];
        let mine: Vec<ObjId> = self.creatures(p).collect();
        let turn = self.turn;
        let (mut keywords, mut colors, mut types) = (Keywords::NONE, [false; 5], 0u8);
        let (mut colorless, mut nonbasic) = (false, false);
        let mut other: Vec<W4cTrekProtection> = Vec::new();
        for &x in &mine {
            let zcc = self.obj(x).zcc;
            let k = self.keywords(x);
            for s in SHARED {
                if k.has(s) {
                    keywords = keywords.with(s);
                }
            }
            nonbasic |= self.lppa_nonbasic_landwalk(x);
            for (a, b) in colors.iter_mut().zip(self.protection_but(x, None)) {
                *a |= b;
            }
            colorless |= self.colorless_protected(x);
            for g in &self.type_protection_grants {
                if g.0 == x && g.1 == zcc && g.3 == turn {
                    types |= g.2;
                }
            }
            for g in &self.w4ctrek.protection {
                if g.0 == x && g.1 == zcc && g.2 == turn {
                    other.push(g.3); // from an earlier Concerted Effort this upkeep
                }
            }
            for &a in &self.battlefield {
                if self.obj(a).attached_to == Some((x, zcc)) {
                    let d = self.def_of(a);
                    types |= d.attached_type_protection; // Unquestioned Authority
                    if !self.lost_abilities(a) {
                        if d.gr_pc.w3c_c.equipped_protected_from_spells {
                            types |= 1 << 3 | 1 << 6; // Sword of Wealth and Power: instants, sorceries
                        }
                        let sub = d.lp_dk.grants_protection_from_subtype; // Katilda's Rising Dawn
                        other.extend(sub.map(W4cTrekProtection::Subtype));
                    }
                }
            }
            if self.lost_abilities(x) {
                continue;
            }
            let d = self.def_of(x);
            if d.protection_from_everything {
                other.push(W4cTrekProtection::Everything);
            }
            if d.mana_ext.protection_from_spells_and_cast_this_turn {
                other.push(W4cTrekProtection::SpellsAndCastThisTurn);
            }
            if d.mana_ext.pa_protection_from_instants {
                types |= 1 << 3; // `type_protection_grants`' bit for instants
            }
            if let Some(sub) = d.protection_from_planeswalkers_and {
                other.push(W4cTrekProtection::Planeswalkers);
                other.push(W4cTrekProtection::Subtype(sub));
            }
            other.extend(d.protection_from_subtype.map(W4cTrekProtection::Subtype));
        }
        self.protection_grants.retain(|g| g.3 == turn);
        self.colorless_protection_grants.retain(|g| g.2 == turn);
        self.w4ctrek.protection.retain(|g| g.2 == turn);
        self.w4ctrek.nonbasic_landwalk.retain(|g| g.2 == turn);
        for x in mine {
            let zcc = self.obj(x).zcc;
            if keywords != Keywords::NONE {
                self.until_eot.push(Modifier {
                    obj: x,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords,
                    dies: None,
                });
            }
            if colors.contains(&true) {
                self.protection_grants.push((x, zcc, colors, turn));
            }
            if colorless {
                self.colorless_protection_grants.push((x, zcc, turn));
            }
            if types != 0 {
                self.grant_type_protection(x, types);
            }
            if nonbasic {
                self.w4ctrek.nonbasic_landwalk.push((x, zcc, turn));
            }
            for &from in &other {
                let entry = (x, zcc, turn, from);
                if !self.w4ctrek.protection.contains(&entry) {
                    self.w4ctrek.protection.push(entry);
                }
            }
        }
    }

    // ------------------------------------------------------------ hooks

    /// Whether `id` has protection from `source` by a grant of this lane (hook in
    /// `protected_from_but`).
    pub(super) fn w4c_trek_protected(&self, id: ObjId, source: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w4ctrek
            .protection
            .iter()
            .filter(|g| g.0 == id && g.1 == zcc && g.2 == self.turn)
            .any(|g| match g.3 {
                W4cTrekProtection::Everything => true,
                W4cTrekProtection::SpellsAndCastThisTurn => {
                    let s = self.obj(source);
                    s.zone == Zone::Stack
                        || (s.zone == Zone::Battlefield && s.was_cast && s.since_turn == self.turn)
                }
                W4cTrekProtection::Planeswalkers => self.types_of(source).planeswalker,
                W4cTrekProtection::Subtype(sub) => self.has_subtype(source, sub),
            })
    }

    /// Whether `id` was given nonbasic landwalk this turn (hook in `lppa_nonbasic_landwalk`).
    pub(super) fn w4c_trek_nonbasic_landwalk(&self, id: ObjId) -> bool {
        let entry = (id, self.obj(id).zcc, self.turn);
        self.w4ctrek.nonbasic_landwalk.contains(&entry)
    }

    /// The players goading `id` by this lane's cards (CR 701.15; hooks in `is_goaded`, `goaders`).
    pub(super) fn w4c_trek_goaders(&self, id: ObjId) -> Vec<PlayerId> {
        let zcc = self.obj(id).zcc;
        let mut v: Vec<PlayerId> = Vec::new();
        for g in &self.w4ctrek.goaded_while {
            if g.0 == id && g.1 == zcc && self.w4c_trek_still_controls(g) {
                v.push(g.4);
            }
        }
        for &x in &self.battlefield {
            let sub = self.def_of(x).mana_ext.w4c_trek.goads_subtype;
            if sub.is_some_and(|s| self.has_subtype(id, s)) && !self.lost_abilities(x) {
                v.push(self.obj(x).controller);
            }
        }
        v
    }

    fn w4c_trek_still_controls(&self, g: &(ObjId, u32, ObjId, u32, PlayerId)) -> bool {
        self.battlefield.contains(&g.2) && self.obj(g.2).zcc == g.3 && self.obj(g.2).controller == g.4
    }

    /// Before triggers go on the stack, so before any player gets priority (hook in
    /// `put_triggers_on_stack`): a "for as long as you control" that has ended doesn't start again
    /// (CR 611.2b), and The Guardian of Forever's ability notes which object was sacrificed.
    pub(super) fn w4c_trek_before_triggers(&mut self) {
        let mut held = std::mem::take(&mut self.w4ctrek.goaded_while);
        held.retain(|g| self.w4c_trek_still_controls(g));
        self.w4ctrek.goaded_while = held;
        for i in 0..self.items.len() {
            let it = &self.items[i];
            let unnoted = it.amount == 0
                && matches!(it.kind, StackKind::Activated(_))
                && self.def_of(it.source).mana_ext.w4c_trek.sacrifices_nontoken;
            if let (true, Some(c)) = (unnoted, it.extra) {
                self.items[i].amount = self.obj(c).zcc as i32;
            }
        }
    }

    /// `item`, a trigger about to be put on the stack, with its X (hook in `put_triggers_on_stack`).
    pub(super) fn w4c_trek_trigger_x(&self, item: StackItem) -> StackItem {
        if !self.def_of(item.source).mana_ext.w4c_trek.x_is_opponents_attacked {
            return item;
        }
        let p = item.controller;
        let n = if self.n_players() == 2 {
            usize::from(self.turn > 0 && self.lpu.attacked_player_turn[p] == self.turn)
        } else {
            self.lpu
                .attacked_whom
                .iter()
                .filter(|e| e.0 == p && e.1 != p && e.2 == self.turn)
                .count()
        };
        StackItem { x: n as u8, ..item }
    }

    /// Attackers were declared (hook at `Action::FinishAttacks`).
    pub(super) fn w4c_trek_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        // "Whenever one or more goaded creatures attack": once for the declaration, anyone's.
        if attackers.iter().any(|&a| self.is_goaded(a)) {
            for p in self.apnap().collect::<Vec<_>>() {
                self.fire(p, When::W4cTrekGoadedCreaturesAttack, None);
            }
        }
        // "Equipped creature has 'Whenever this creature attacks'": the creature's controller's.
        for a in attackers {
            let (on, q) = (Some((a, self.obj(a).zcc)), self.obj(a).controller);
            for x in self.battlefield.clone() {
                if self.obj(x).attached_to != on || self.lost_abilities(x) {
                    continue;
                }
                let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
                for (n, w) in whens.into_iter().enumerate() {
                    if w == When::W4cTrekEquippedCreaturesOwnAttack {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(a),
                            ..Game::casting(x, q)
                        });
                    }
                }
            }
        }
    }

    /// The beginning of the end step (hook in `enter`): Farragut's delayed triggers (CR 603.7).
    pub(super) fn w4c_trek_end_step(&mut self) {
        for (src, n, p, c, zcc) in std::mem::take(&mut self.w4ctrek.bottom_at_end) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(c),
                amount: zcc as i32,
                ..Game::casting(src, p)
            });
        }
    }

    /// Whether `id`, a creature, can't have -1/-1 counters put on it (hooks in `minus_counters_for`
    /// and `cant_pay_minus_counters_on`).
    pub(super) fn w4c_trek_no_minus_counters(&self, id: ObjId) -> bool {
        self.types_of(id).creature
            && self.w4c_trek_has(self.obj(id).controller, |t| t.yours_no_minus_counters)
    }

    /// Whether `c` can't be sacrificed for `id`'s `sacrifice_other_creature` cost.
    pub(super) fn w4c_trek_sacrifice_barred(&self, id: ObjId, c: ObjId) -> bool {
        self.def_of(id).mana_ext.w4c_trek.sacrifices_nontoken && self.is_token(c)
    }

    /// An Aura attached to a player with protection from everything goes to its owner's graveyard
    /// (CR 702.16c, 704.5m; hook in `state_based_actions`, in every game with such a player): The One
    /// Ring, Teferi's Reproach. Whoever controls the Aura: "everything" includes the player's own.
    pub(super) fn w4c_trek_auras_on_protected_players(&self, dies: &mut Vec<ObjId>) {
        for &id in &self.battlefield {
            let on = self.obj(id).enchanted_player;
            let until = on.and_then(|q| self.player_protected_until[q]);
            if until.is_some_and(|until| self.turn < until) && !dies.contains(&id) {
                dies.push(id);
            }
        }
    }

    /// Absolute Virtue, "You have protection from each of your opponents": an Aura an opponent controls
    /// that's attached to you goes to its owner's graveyard (CR 702.16c, 704.5m; hook in
    /// `state_based_actions`). Your own stays.
    pub(super) fn w4c_trek_opponents_auras_off(&self, dies: &mut Vec<ObjId>) {
        for &id in &self.battlefield {
            let o = self.obj(id);
            let off = o
                .enchanted_player
                .is_some_and(|q| self.grpd_player_protected(q, o.controller));
            if off && !dies.contains(&id) {
                dies.push(id);
            }
        }
    }

    /// `RestrictedManaUse::W4cTrekYourCommander`: `c` is `p`'s commander.
    pub(super) fn w4c_trek_own_commander(&self, p: u8, c: ObjId) -> bool {
        self.is_commander(c) && self.obj(c).owner == p as PlayerId
    }

    /// `Scale::W4cTrekUnspentMana`: the unspent mana `p` has, that with a restriction included.
    pub(super) fn w4c_trek_unspent_mana(&self, p: PlayerId) -> usize {
        let now = (self.turn, self.step);
        let colors = |v: [u32; 5]| v.iter().sum::<u32>();
        let restricted: u32 = self
            .rmana
            .pool
            .iter()
            .filter(|e| e.0 == p && (e.4, e.5) == now)
            .map(|e| e.3)
            .sum();
        let (nest, turn, step) = self.s16.colored_spell_mana[p];
        let nest = if (turn, step) == now { nest } else { 0 };
        let (ability, turn, step) = self.s13.ability_mana[p];
        let ability = if (turn, step) == now { colors(ability) } else { 0 };
        let special = restricted
            + nest
            + ability
            + colors(self.big_spell_color_mana_now(p))
            + colors(self.creature_color_mana_now(p))
            + colors(self.creature_ability_color_mana_now(p))
            + self.creature_mana_now(p)
            + self.spell_mana_eot_now(p);
        self.players[p].pool.len() + special as usize
    }

    /// Mana just emptied into this step (hook in `enter`, in every game). Kruphix, Horizon Stone, "If
    /// you would lose unspent mana, that mana becomes colorless instead": for each player of `keeps`
    /// the mana with a restriction too, which keeps it. What waited outside `rmana` (Food Chain's,
    /// Somberwald Sage's, ...) moves there, as colorless mana of the same use.
    pub(super) fn w4c_trek_mana_emptied(&mut self, keeps: &[bool]) {
        let now = (self.turn, self.step);
        let Some(last) = self.w4ctrek.mana_step.replace(now) else {
            return;
        };
        if !keeps.contains(&true) {
            return;
        }
        for e in self.rmana.pool.iter_mut() {
            if e.3 > 0 && keeps[e.0] && (e.4, e.5) == last {
                e.2 = [false; 5];
                (e.4, e.5) = now;
            }
        }
        let sum = |v: [u32; 5]| v.iter().sum::<u32>();
        for p in (0..self.n_players()).filter(|&p| keeps[p]) {
            let mut kept: Vec<(RestrictedManaUse, u32)> = Vec::new();
            // Food Chain, Somberwald Sage.
            let (n, turn, step) = self.creature_spell_mana[p];
            if (turn, step) == last {
                kept.push((RestrictedManaUse::W4cTrekCreatureSpell, n));
                self.creature_spell_mana[p].0 = 0;
            }
            let (v, turn, step) = self.creature_color_mana[p];
            if (turn, step) == last {
                kept.push((RestrictedManaUse::W4cTrekCreatureSpell, sum(v)));
                self.creature_color_mana[p].0 = [0; 5];
            }
            // Castle Garenbrig.
            let (v, turn, step) = self.creature_ability_color_mana[p];
            if (turn, step) == last {
                kept.push((RestrictedManaUse::W4cTrekCreatureSpellOrAbility, sum(v)));
                self.creature_ability_color_mana[p].0 = [0; 5];
            }
            // Ashling, Rimebound.
            let (v, turn, step, mv) = self.big_spell_color_mana[p];
            if (turn, step) == last {
                kept.push((RestrictedManaUse::W4cTrekSpellOfManaValue(mv), sum(v)));
                self.big_spell_color_mana[p].0 = [0; 5];
            }
            // Redshift.
            let (v, turn, step) = self.s13.ability_mana[p];
            if (turn, step) == last {
                kept.push((RestrictedManaUse::W4cTrekAbility, sum(v)));
                self.s13.ability_mana[p].0 = [0; 5];
            }
            // Titans' Nest.
            let (n, turn, step) = self.s16.colored_spell_mana[p];
            if (turn, step) == last {
                kept.push((RestrictedManaUse::W4cTrekColoredSpell, n));
                self.s16.colored_spell_mana[p].0 = 0;
            }
            // Klauth's isn't lost before the turn ends.
            let (n, turn) = self.spell_mana_eot[p];
            if turn == last.0 && turn != now.0 {
                kept.push((RestrictedManaUse::W4cTrekSpell, n));
                self.spell_mana_eot[p].0 = 0;
            }
            for (use_, n) in kept {
                self.add_restricted_mana(p, use_, [false; 5], n);
            }
        }
    }

    /// The mana value of the spell `c`, its X included.
    pub(super) fn w4c_trek_spell_mana_value(&self, c: ObjId) -> u32 {
        let cost = &self.def_of(c).cost;
        cost.mana_value() + cost.x as u32 * self.obj(c).x as u32
    }
}
