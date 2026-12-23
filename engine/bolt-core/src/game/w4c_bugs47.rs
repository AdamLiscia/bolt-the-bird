//! Push 4, lane bugs47: effects that read a hand, or count the cards drawn, right after their draws.
//!
//! During a resolution a draw that needs a question (dredge, Out of the Tombs, several Notion Thieves)
//! waits in `T9State::deferred`, and those after it with it, until the effect that draws has ended
//! (game/t9.rs). What such an effect does next reads the game after all of its draws (CR 121.2,
//! 608.2c), so while one waits, that part is the resolution's next effect
//! (`W4Bugs2AfterDraws::W4cBugs47`), which runs once none does. With no draw waiting it happens at
//! once, as ever.
use super::*;
use crate::card::MpPcRole;

/// What goes on after the draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBugs47Step {
    /// `p` puts `back` cards from their hand on top of their library.
    PutBack { p: PlayerId, back: u8 },
    /// `creature` connives (CR 701.50a): `p` discards `left` cards.
    Connive { p: PlayerId, creature: ObjId, left: u8 },
    /// The Gitrog, Ravenous Ride: up to `x` land cards from `p`'s hand onto the battlefield.
    GitrogLands { p: PlayerId, x: u8 },
    /// Cultivator Colossus: the process again.
    LandAgain { p: PlayerId },
    /// Sylvan Library: two of the cards in `p`'s hand drawn this turn.
    SylvanPick { p: PlayerId },
    /// Breakthrough: `p` discards all but `keep` cards.
    DiscardDownTo { p: PlayerId, keep: u8 },
    /// Mind into Matter: a permanent card of mana value `max` or less from `p`'s hand.
    PermanentFromHand { p: PlayerId, max: u8 },
    /// Pendant of Prosperity: `p` may put a land card from their hand onto the battlefield.
    MayPutLand { p: PlayerId },
    /// Recruit (game/gr_pd12.rs): `p` discards a card.
    RecruitDiscard { p: PlayerId, src: ObjId, def: usize },
    /// Recruit (game/grow13.rs).
    RecruitPick { p: PlayerId, src: ObjId, def: usize },
    /// Fevered Visions: 2 damage to `q` with four or more cards in hand.
    FeveredDamage { src: ObjId, q: PlayerId },
    /// Khorvath's Fury: damage to each foe (`lppb.fury`) equal to the cards in their hand.
    FuryDamage { src: ObjId },
    /// Cut a Deal: how many of `T9State::w4c_bugs47_before` drew a card.
    CountPlayers,
    /// Struggle for Project Purity: `p` draws a card for each card they drew.
    DrawPerCard { p: PlayerId },
    /// Betor, Kin to All: untaps `p`'s creatures with total toughness 20 or greater, and halves the
    /// opponents' life with 40 or greater.
    BetorToughness { p: PlayerId },
    /// Kwain, Itinerant Meddler: `q` may draw a card.
    MayDraw { q: PlayerId },
    /// Kwain: each player who said yes and drew a card gains 1 life.
    LifePerDrawer,
    /// Mr. Foxglove: `p` may put a creature card from their hand onto the battlefield if they drew none.
    CreatureIfNotDrawn { p: PlayerId },
    /// Trade Route Envoy: a +1/+1 counter on `src` if `p` drew no card.
    CounterIfNotDrawn { p: PlayerId, src: ObjId },
    /// Altar of the Wretched: `p` mills `n` cards.
    Mill { p: PlayerId, n: usize },
}

impl Game {
    /// Goes on with `step` once every draw of the running effect is done or replaced.
    pub(super) fn w4c_bugs47_after_draws(&mut self, step: W4cBugs47Step) {
        if !self.w4c_bugs47_waits(step) {
            self.w4c_bugs47_step(step);
        }
    }

    /// Whether a draw of the running effect waits: `step` is then the resolution's next effect.
    pub(super) fn w4c_bugs47_waits(&mut self, step: W4cBugs47Step) -> bool {
        !self.t9.deferred.is_empty() && self.w4c_bugs47_next(step)
    }

    /// `step` is the resolution's next effect (false: nothing resolves).
    pub(super) fn w4c_bugs47_next(&mut self, step: W4cBugs47Step) -> bool {
        let Some(r) = self.resolving.as_mut() else {
            return false;
        };
        let what = W4Bugs2AfterDraws::W4cBugs47(step);
        r.remaining.push_front(Effect::W4Bugs2AfterDraws(what));
        true
    }

    /// A player left the game instead of answering `asked`, about one of their draws in a resolution: the
    /// players after them still draw. True if one of those is asked now.
    pub(super) fn w4c_bugs47_others_draw(&mut self, asked: Option<&Decision>) -> bool {
        use w4c_replace::W4cReplaceAsk;
        let mut draws = match asked {
            Some(
                Decision::Dredge { more, .. }
                | Decision::ReturnCreatureInsteadOfDraw { more, .. }
                | Decision::MaNotionThief { more, .. },
            ) => more.clone(),
            Some(Decision::LpPbAsk { why, .. }) => match why {
                LpPbWhy::W4cGaps6DrawTwoFirst => self.w4cg6_draws_left(),
                LpPbWhy::W4cReplacePick(W4cReplaceAsk::Draw | W4cReplaceAsk::Bottom) => self.w4r_draws_left(),
                _ => return false,
            },
            _ => return false,
        };
        draws.retain(|&(p, n)| n > 0 && !self.has_left(p));
        if draws.is_empty() {
            return false;
        }
        self.w4calms_rest_follows(); // as after an answer (`after_draw_replacement`)
        self.draws_with_dredge(draws, false)
    }

    /// `players` are told to draw, and their cards will be counted.
    pub(super) fn w4c_bugs47_count_from_now(&mut self, players: &[PlayerId]) {
        let now = players.iter().map(|&q| (q, self.draws_this_turn[q]));
        self.t9.w4c_bugs47_before = now.collect();
    }

    /// Whether `p` has drawn a card since `w4c_bugs47_count_from_now`: a draw that was replaced or that
    /// can't happen isn't one (CR 614.6).
    pub(super) fn w4c_bugs47_drew(&self, p: PlayerId) -> bool {
        self.t9
            .w4c_bugs47_before
            .iter()
            .any(|e| e.0 == p && self.draws_this_turn[p] > e.1)
    }

    /// Kwain: every player, `p` first, may draw a card; then those who did gain 1 life. Each question is
    /// an effect of its own, so a player who leaves the game takes only theirs along.
    pub(super) fn w4c_bugs47_kwain(&mut self, p: PlayerId) {
        self.t9.w4c_bugs47_before.clear();
        self.w4c_bugs47_next(W4cBugs47Step::LifePerDrawer);
        let mut order: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
        while let Some(q) = order.pop() {
            self.w4c_bugs47_next(W4cBugs47Step::MayDraw { q });
        }
    }

    /// Kwain: `q` draws, and it's noted whether they do.
    pub(super) fn w4c_bugs47_kwain_yes(&mut self, q: PlayerId) {
        self.t9.w4c_bugs47_before.push((q, self.draws_this_turn[q]));
        self.draw(q);
    }

    /// Whether `e` belongs to Cut a Deal, with two players too: "for each opponent who drew a card
    /// this way" (game/mp_pc.rs).
    pub(super) fn w4c_bugs47_counts_drawers(&self, item: &StackItem, e: Effect) -> bool {
        matches!(e, Effect::Draw { .. })
            && self.def_of(item.source).mp_pc.role == MpPcRole::DrawPerOpponentWhoDrew
    }

    pub(super) fn w4c_bugs47_step(&mut self, step: W4cBugs47Step) {
        match step {
            W4cBugs47Step::PutBack { p, back } => {
                if back > 0 && !self.players[p].hand.is_empty() {
                    self.ask(p, Decision::HandToTop { left: back });
                }
            }
            W4cBugs47Step::Connive { p, creature, left } => self.connive_next(p, creature, left, 0),
            W4cBugs47Step::GitrogLands { p, x } => {
                let max = self.hand_lands(p).len().min(x as usize) as u8;
                if max > 0 {
                    self.ask(p, Decision::GitrogLandCount { max });
                }
            }
            W4cBugs47Step::LandAgain { p } => {
                if self.players[p].hand.iter().any(|&x| self.def_of(x).types.land) {
                    self.ask(p, Decision::LandTappedDrawRepeat);
                }
            }
            W4cBugs47Step::SylvanPick { p } => {
                let left = self.drawn_in_hand(p).len().min(2) as u8;
                if left > 0 {
                    let chosen = Vec::new();
                    self.ask(p, Decision::SylvanPick { left, chosen });
                }
            }
            W4cBugs47Step::DiscardDownTo { p, keep } => {
                let n = self.players[p].hand.len().saturating_sub(keep as usize);
                if n > 0 {
                    self.ask(
                        p,
                        Decision::Discard {
                            left: n.min(255) as u8,
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
            W4cBugs47Step::PermanentFromHand { p, max } => {
                let max = max as u32;
                if !self.hand_cards_mv_at_most(p, max, false).is_empty() {
                    self.grpc.ask = Some(gr_pc::Ask11::MindIntoMatter);
                    self.ask(p, Decision::PermanentFromHandMvAtMost { max });
                }
            }
            W4cBugs47Step::MayPutLand { p } => {
                if self.players[p].hand.iter().any(|&x| self.def_of(x).types.land) {
                    self.ask(p, Decision::LandFromHand);
                }
            }
            W4cBugs47Step::RecruitDiscard { p, src, def } => self.w4c_bugs47_recruit_discard(p, src, def),
            W4cBugs47Step::RecruitPick { p, src, def } => self.w4c_bugs47_recruit_pick(p, src, def),
            W4cBugs47Step::FeveredDamage { src, q } => {
                if self.players[q].hand.len() >= 4 {
                    self.deal_damage(src, Target::Player(q), 2);
                }
            }
            W4cBugs47Step::FuryDamage { src } => {
                let (_, foes) = self.lppb.fury.take().expect("fury");
                for q in foes {
                    let n = self.players[q].hand.len() as i32;
                    if n > 0 && !self.players[q].lost {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W4cBugs47Step::Mill { p, n } => {
                self.mill(p, n);
            }
            W4cBugs47Step::CounterIfNotDrawn { p, src } => {
                if !self.w4c_bugs47_drew(p) && self.obj(src).zone == Zone::Battlefield {
                    self.add_counters(src, 1);
                }
            }
            W4cBugs47Step::CreatureIfNotDrawn { p } => {
                let creature = |&x: &ObjId| self.def_of(x).types.creature;
                if !self.w4c_bugs47_drew(p) && self.players[p].hand.iter().any(creature) {
                    self.ask(p, Decision::MayCreatureFromHand);
                }
            }
            // `next`: the other players' questions are steps of their own.
            W4cBugs47Step::MayDraw { q } => self.ask(q, Decision::MayDrawGainOne { next: None }),
            W4cBugs47Step::LifePerDrawer => {
                let before = std::mem::take(&mut self.t9.w4c_bugs47_before);
                for (q, n) in before {
                    if self.draws_this_turn[q] > n && !self.has_left(q) {
                        self.gain_life(q, 1);
                    }
                }
            }
            W4cBugs47Step::BetorToughness { p } => {
                if self.total_toughness(p) >= 20 {
                    for c in self.creatures(p).collect::<Vec<_>>() {
                        self.untap_by_effect(c);
                    }
                }
                if self.total_toughness(p) >= 40 {
                    for opp in self.opponents(p) {
                        let life = self.players[opp].life;
                        if life > 0 {
                            self.lose_life(opp, (life + 1) / 2);
                        }
                    }
                }
            }
            W4cBugs47Step::CountPlayers => {
                let before = std::mem::take(&mut self.t9.w4c_bugs47_before);
                let drew = before.iter().filter(|e| self.draws_this_turn[e.0] > e.1);
                self.mppc.drew = drew.count() as u8;
            }
            W4cBugs47Step::DrawPerCard { p } => {
                let before = std::mem::take(&mut self.t9.w4c_bugs47_before);
                let drawn: u32 = before.iter().map(|e| self.draws_this_turn[e.0] - e.1).sum();
                if drawn > 0 {
                    self.draws_with_dredge(vec![(p, drawn)], false);
                }
            }
        }
    }
}
