//! Cards push 3, core lane V: "strange new worlds" and other effects that scale with the number of
//! differently named lands you control.
//!
//! The count is lane A's ([`W3cACount::DistinctNames`], game/w3c_a.rs) and nothing here counts by
//! itself: current names (CR 201.2: a copy has the copied name, a double-faced permanent the name of
//! the face that's up), tokens included, permanents with no name left out.
//! - In an effect, it's taken as the effect runs (CR 608.2h).
//! - In a cost, as the total cost is worked out (CR 601.2f), before mana abilities are activated.
//!
//! Hooks in existing code do nothing without a lane V card in the game: they sit behind
//! `W3cVState::on` (set by `Game::w3cv_note_def` from [`W3cVExt`]), `W3cVState::asking` or
//! `W3cVState::entering` (set only while one of this lane's effects is resolving), or a card field that's off
//! by default.

use super::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use super::*;

/// The number of differently named lands you control.
pub const LAND_NAMES: W3cACount = W3cACount::DistinctNames(W3cAWho::You, W3cAWhat::LAND);

/// Lane V's effects ([`Effect::LaneW3cV`]). "X" is the number of differently named lands you control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cVEffect {
    /// "You have no maximum hand size until your next turn." (Deep Space Scan). Only the active player
    /// discards down to a maximum (CR 514.1), so this is your cleanup step this turn.
    NoMaxHandSizeUntilYourNextTurn,
    /// "If X is `at_least` or more, create `n` of this token.", X being lane A's `W3cAEffect::Keep`
    /// from earlier in this resolution (The Destruction of Praxis).
    TokensIfKeptAtLeast { at_least: i32, def: usize, n: u8 },
    /// "Create a [token]. Put X +1/+1 counters on it." (Emil, Vastlands Roamer)
    TokenWithCounters { def: usize },
    /// "Discard a card unless you control `n` or more differently named lands." (Seven of Nine)
    DiscardUnlessLandNamesAtLeast(u8),
    /// "[This]'s base power and toughness become P/T." with no duration (layer 7b).
    SourceBasePt(i32, i32),
    /// "Each opponent exiles the top X cards of their library. For each opponent, choose a land card
    /// that player owns exiled this way (`Decision::ChooseExiledToPlay`, in turn order). You may play
    /// the chosen cards for as long as they remain exiled." (Ensign Pavel Chekov)
    OpponentsExileTopChooseLands,
    /// "Reveal the top X cards of your library. Put all permanent cards revealed this way onto the
    /// battlefield tapped and the rest on the bottom of your library in a random order." (Branching
    /// Timeline). They enter together; an Aura's host is chosen first, from what's already on the
    /// battlefield (`Decision::ExiledAuraEntersAttachedTo`, CR 303.4f), and an Aura that could enchant
    /// nothing isn't put onto the battlefield (CR 303.4g).
    RevealTopPermanentsEnterTapped,
    /// "You may put up to `n` land cards from your hand onto the battlefield tapped."
    /// (`Decision::PutFromAmong`, one at a time; Lt. Arex)
    LandsFromHandTapped(u8),
    /// "You may put a creature or Spacecraft card from your hand onto the battlefield. It enters with
    /// X additional +1/+1 counters on it if it's a creature and X additional charge counters on it if
    /// it's a Spacecraft" (`Decision::PutFromAmong`; Chief Montgomery Scott).
    CreatureOrSpacecraftFromHand,
}

/// Lane V's pieces of a [`CardDef`] (`CardDef::subsystems`'s `w3c_v`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W3cVExt {
    /// "This creature can't be blocked by artifact creatures." (Species 8472)
    pub unblockable_by_artifact_creatures: bool,
    /// "This creature can't be the target of abilities from artifact sources your opponents control."
    pub untargetable_by_opponents_artifact_abilities: bool,
}

/// What one of this lane's effects is waiting to hear.
#[derive(Clone, Debug)]
pub enum W3cVAsking {
    /// Chekov: the land to choose now, then the other opponents' exiled lands still to choose from.
    Lands(VecDeque<Vec<ObjId>>),
    /// Branching Timeline: the host of the first of `auras`; `enter` enters with the Auras in `hosts`
    /// (Aura, host, host's zone-change count), then the rest of `revealed` goes to the bottom.
    AuraHost {
        auras: VecDeque<ObjId>,
        enter: Vec<ObjId>,
        hosts: Vec<(ObjId, ObjId, u32)>,
        revealed: Vec<ObjId>,
    },
    /// Cards from hand onto the battlefield: `counters` is Scott's X.
    FromHand { tapped: bool, counters: Option<i32> },
}

/// Lane V's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cVState {
    /// Some object has been a card with a [`W3cVExt`] piece (never cleared; `Game::note_def_gates`).
    pub on: bool,
    /// The question one of this lane's effects has open.
    pub asking: Option<W3cVAsking>,
    /// Which resolution `asking` belongs to (`Game::resolutions_this_turn`, turn), so a question whose
    /// player left the game is never taken for another card's.
    pub asked_in: (u32, u32),
    /// The card Scott's ability is putting onto the battlefield, and its additional counters.
    pub entering: Option<(ObjId, i32)>,
}

impl Game {
    pub(super) fn w3cv_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let has = |f: &CardDef| f.subsystems.w3c_v != W3cVExt::default();
        self.w3cv.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// The number of differently named lands `p` controls now, by lane A's count.
    pub fn w3cv_land_names(&self, p: PlayerId) -> i32 {
        // Lane A counts for the controller of a source: any permanent of `p`'s. With none, no lands.
        self.permanents(p)
            .next()
            .map_or(0, |x| self.w3ca_scale(&LAND_NAMES, x, x))
    }

    /// "This ability costs {X} less to activate": the generic part only (CR 118.7a). Worked out after
    /// the discounts that can't take a cost below one mana, the order its player would choose (CR 601.2f).
    pub(super) fn w3cv_ability_discount(&self, p: PlayerId, cost: &mut ManaCost) {
        let n = self.w3cv_land_names(p).clamp(0, 255) as u8;
        cost.generic = cost.generic.saturating_sub(n);
    }

    /// Species 8472: "can't be blocked by artifact creatures".
    pub(super) fn w3cv_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(attacker)
            .subsystems
            .w3c_v
            .unblockable_by_artifact_creatures
            && !self.lost_abilities(attacker)
            && self.types_of(blocker).artifact
    }

    /// Species 8472: whether `item` is an ability from an artifact source an opponent of `x`'s
    /// controller controls, so it can't target `x`.
    pub(super) fn w3cv_artifact_ability_blocked(&self, x: ObjId, item: &StackItem) -> bool {
        !matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
            && self
                .def_of(x)
                .subsystems
                .w3c_v
                .untargetable_by_opponents_artifact_abilities
            && self.obj(x).zone == Zone::Battlefield
            && self.obj(x).controller != item.controller
            && !self.lost_abilities(x)
            && self.types_of(item.source).artifact
    }

    /// Scott's ability: the additional +1/+1 counters `id` enters with. A Spacecraft's additional
    /// charge counters are put on it here.
    pub(super) fn w3cv_entering_counters(&mut self, id: ObjId, controller: PlayerId) -> i32 {
        let Some((_, n)) = self.w3cv.entering.filter(|e| e.0 == id) else {
            return 0;
        };
        if self.has_subtype(id, "Spacecraft") {
            // Counter replacements as a planeswalker's loyalty (CR 122.6, 614.1c).
            let k = self.vorinclex_scale(controller, n * self.doubling(controller));
            self.obj_mut(id).kind_counters += k;
            self.counters_placed(controller, k);
        }
        if self.types_of(id).creature {
            n
        } else {
            0
        }
    }

    pub(super) fn w3cv_effect(&mut self, item: &StackItem, e: W3cVEffect) {
        let p = item.controller;
        match e {
            W3cVEffect::NoMaxHandSizeUntilYourNextTurn => self.no_max_hand_turn[p] = self.turn,
            W3cVEffect::TokensIfKeptAtLeast { at_least, def, n } => {
                let mut made = Vec::new();
                if self.w3ca.kept >= at_least {
                    for _ in 0..n {
                        self.create_token(p, def);
                        made.extend(self.last_created.iter().copied());
                    }
                }
                self.last_created = made;
            }
            W3cVEffect::TokenWithCounters { def } => {
                self.create_token(p, def);
                // Counted now that the token exists, though a 0/0 creature token changes no land.
                let n = self.w3cv_land_names(p);
                for t in self.last_created.clone() {
                    self.add_counters(t, n);
                }
            }
            W3cVEffect::DiscardUnlessLandNamesAtLeast(n) => {
                if self.w3cv_land_names(p) < i32::from(n) && !self.players[p].hand.is_empty() {
                    let discard = Decision::Discard {
                        left: 1,
                        optional: false,
                        then_draw: 0,
                    };
                    self.ask(p, discard);
                }
            }
            W3cVEffect::SourceBasePt(power, toughness) => {
                let src = item.source;
                let same = item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
                if self.obj(src).zone == Zone::Battlefield && same {
                    let change = TypeChange {
                        turn: u32::MAX,
                        base_pt: Some((power, toughness)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(src, change);
                }
            }
            W3cVEffect::OpponentsExileTopChooseLands => {
                let n = self.w3cv_land_names(p);
                let mut choices = VecDeque::new();
                for q in self.opponents(p) {
                    let mut lands = Vec::new();
                    for _ in 0..n {
                        let Some(&c) = self.players[q].library.last() else {
                            break;
                        };
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile && self.def_of(c).types.land {
                            lands.push(c);
                        }
                    }
                    if !lands.is_empty() {
                        choices.push_back(lands);
                    }
                }
                self.w3cv_ask_land(p, choices);
            }
            W3cVEffect::RevealTopPermanentsEnterTapped => {
                let n = self.w3cv_land_names(p).max(0) as usize;
                let revealed: Vec<ObjId> = self.players[p].library.iter().rev().take(n).copied().collect();
                let (auras, enter): (Vec<ObjId>, Vec<ObjId>) = revealed
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.is_permanent())
                    .partition(|&c| self.def_of(c).aura || self.def_of(c).reanimating_aura);
                self.w3cv_timeline(p, auras.into(), enter, Vec::new(), revealed);
            }
            W3cVEffect::LandsFromHandTapped(n) => {
                let cards = self.w3cv_hand(p, |g, c| g.def_of(c).types.land);
                self.w3cv_ask_from_hand(p, cards, n, true, None);
            }
            W3cVEffect::CreatureOrSpacecraftFromHand => {
                let x = self.w3cv_land_names(p);
                let cards = self.w3cv_hand(p, |g, c| {
                    let d = g.def_of(c);
                    d.types.creature || d.subtypes.iter().any(|s| s == "Spacecraft")
                });
                self.w3cv_ask_from_hand(p, cards, 1, false, Some(x));
            }
        }
    }

    /// Whether `d` is the question `W3cVState::asking` is about.
    pub(super) fn w3cv_asked(&self, d: &Decision) -> bool {
        let now = (self.resolutions_this_turn, self.turn);
        let kind = matches!(
            (&self.w3cv.asking, d),
            (Some(W3cVAsking::Lands(_)), Decision::ChooseExiledToPlay { .. })
                | (
                    Some(W3cVAsking::AuraHost { .. }),
                    Decision::ExiledAuraEntersAttachedTo { .. }
                )
                | (Some(W3cVAsking::FromHand { .. }), Decision::PutFromAmong { .. })
        );
        kind && self.w3cv.asked_in == now
    }

    /// Asks `p` this lane's question `d`; the answer comes back to `w3cv_answered` with `asking`.
    fn w3cv_ask(&mut self, p: PlayerId, asking: W3cVAsking, d: Decision) {
        self.w3cv.asking = Some(asking);
        self.w3cv.asked_in = (self.resolutions_this_turn, self.turn);
        self.ask(p, d);
    }

    /// `p` answered this lane's question `d` with `a`.
    pub(super) fn w3cv_answered(&mut self, p: PlayerId, d: Decision, a: Action) {
        let picked = match a {
            Action::Pick(c) => Some(c),
            _ => None,
        };
        match (self.w3cv.asking.take(), d) {
            (Some(W3cVAsking::Lands(more)), _) => {
                if let Some(c) = picked {
                    // "For as long as they remain exiled": cleared as the card leaves exile.
                    self.obj_mut(c).playable = Some((p, u32::MAX));
                }
                self.w3cv_ask_land(p, more);
            }
            (
                Some(W3cVAsking::AuraHost {
                    mut auras,
                    enter,
                    mut hosts,
                    revealed,
                }),
                _,
            ) => {
                if let (Some(aura), Some(x)) = (auras.pop_front(), picked) {
                    hosts.push((aura, x, self.obj(x).zcc));
                }
                self.w3cv_timeline(p, auras, enter, hosts, revealed);
            }
            (
                Some(W3cVAsking::FromHand { tapped, counters }),
                Decision::PutFromAmong { mut cards, left, .. },
            ) => {
                let Some(c) = picked else {
                    return; // no more
                };
                cards.retain(|&k| k != c);
                if tapped {
                    self.grpd.enter_tapped.push(c); // it enters tapped (CR 614.1c; game/gr_pd.rs)
                }
                self.w3cv.entering = counters.map(|n| (c, n));
                self.move_to(c, Zone::Battlefield);
                self.w3cv.entering = None;
                self.grpd.enter_tapped.clear();
                cards.retain(|&k| self.obj(k).zone == Zone::Hand);
                self.w3cv_ask_from_hand(p, cards, left.saturating_sub(1), tapped, counters);
            }
            _ => {}
        }
    }

    /// Chekov: `p` chooses one of the first opponent's exiled lands, then one of each other's.
    fn w3cv_ask_land(&mut self, p: PlayerId, mut choices: VecDeque<Vec<ObjId>>) {
        if let Some(cards) = choices.pop_front() {
            let ask = Decision::ChooseExiledToPlay { cards };
            self.w3cv_ask(p, W3cVAsking::Lands(choices), ask);
        }
    }

    /// Branching Timeline: the next Aura's host, or, once all are chosen, everything enters together
    /// tapped and the rest go to the bottom in a random order.
    fn w3cv_timeline(
        &mut self,
        p: PlayerId,
        mut auras: VecDeque<ObjId>,
        enter: Vec<ObjId>,
        hosts: Vec<(ObjId, ObjId, u32)>,
        revealed: Vec<ObjId>,
    ) {
        while let Some(&aura) = auras.front() {
            if !self.aura_hosts(aura, p).is_empty() {
                let asking = W3cVAsking::AuraHost {
                    auras,
                    enter,
                    hosts,
                    revealed,
                };
                let host = Decision::ExiledAuraEntersAttachedTo {
                    aura,
                    auras: Vec::new(),
                    others: Vec::new(),
                    chosen: Vec::new(),
                };
                self.w3cv_ask(p, asking, host);
                return;
            }
            auras.pop_front();
        }
        self.grpd.enter_tapped = revealed.clone(); // they enter tapped (CR 614.1c; game/gr_pd.rs)
        let mut entered = Vec::new();
        for c in enter {
            if self.obj(c).zone == Zone::Library {
                self.move_to_under(c, p);
                entered.push(c);
            }
        }
        for (aura, to, zcc) in hosts {
            if self.obj(aura).zone == Zone::Library && self.put_aura_attached(aura, to, zcc, p) {
                entered.push(aura);
            }
        }
        self.grpd.enter_tapped.clear();
        self.entered_together(&entered);
        let rest: Vec<ObjId> = revealed
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Library)
            .collect();
        self.put_among_rest(p, rest, false);
    }

    /// The cards in `p`'s hand that `f` accepts.
    fn w3cv_hand(&self, p: PlayerId, f: impl Fn(&Game, ObjId) -> bool) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| f(self, c)).collect()
    }

    /// `p` may put up to `left` of `cards` from their hand onto the battlefield, one at a time.
    fn w3cv_ask_from_hand(
        &mut self,
        p: PlayerId,
        cards: Vec<ObjId>,
        left: u8,
        tapped: bool,
        counters: Option<i32>,
    ) {
        if left == 0 || cards.is_empty() {
            return;
        }
        let pick = Decision::PutFromAmong {
            cards,
            left,
            noncreature_nonland: false,
            max_mv: None,
            rest_to_hand: true, // information only: the others never leave the hand
        };
        self.w3cv_ask(p, W3cVAsking::FromHand { tapped, counters }, pick);
    }
}
