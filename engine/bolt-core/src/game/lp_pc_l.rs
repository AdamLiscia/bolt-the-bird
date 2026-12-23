//! Lane PC, the Chaos deck's larger cards (NL 44, Yidris): Warp World, Collision of Realms, Order
//! of Succession, Thieves' Auction, Eon Frolicker. Each is reached only through its own
//! `LpPcEffect` (or a hook behind the per-game `LpPcState::chaos_game` gate), so every other card
//! plays as before.

use super::*;
use crate::effect::LpPcEffect;

/// Order of Succession's picks still to make (chooser, whose creature) and those made (chooser,
/// creature) (`LpPcState::succession`).
pub type Succession = (VecDeque<(PlayerId, PlayerId)>, Vec<(PlayerId, ObjId)>);

/// Warp World between its steps (`LpPcState::warp`).
#[derive(Clone, Debug, Default)]
pub struct Warp {
    /// Aura cards revealed, with their owner, still to get the object they'll enter attached to.
    auras: VecDeque<(PlayerId, ObjId)>,
    /// (owner, Aura, host, host's zcc) chosen so far.
    hosts: Vec<(PlayerId, ObjId, ObjId, u32)>,
    /// The other enchantment cards revealed, with their owner.
    others: Vec<(PlayerId, ObjId)>,
    /// Whether the enchantments have entered.
    entered: bool,
    /// Each player's revealed cards, the ones still in the library go to the bottom.
    rest: VecDeque<(PlayerId, Vec<ObjId>)>,
}

impl Game {
    fn lpl_then(&mut self, e: LpPcEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneLpPc(e));
        }
    }

    /// Warp World: each player, in APNAP order (CR 101.4), shuffles the permanents they own into
    /// their library (a token ceases to exist, CR 111.7, but counts), then reveals that many cards
    /// (CR 701.20). Artifact, creature and land cards enter together (CR 603.6a); then enchantment
    /// cards (an Aura's owner chooses what it enters attached to, CR 303.4f, from what's on the
    /// battlefield now; one that can't stays revealed, CR 303.4g); then the rest go to the bottom.
    pub(super) fn lpl_warp_world(&mut self) {
        let a = self.active;
        let players: Vec<PlayerId> = std::iter::once(a).chain(self.opponents(a)).collect();
        let mut counts = Vec::new();
        for &p in &players {
            let mine: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.obj(x).owner == p)
                .collect();
            counts.push((p, mine.len()));
            for x in mine {
                if self.obj(x).zone != Zone::Battlefield {
                    continue;
                }
                self.move_to(x, Zone::Library);
                if self.obj(x).zone == Zone::Library && (self.is_token(x) || self.obj(x).card_copy) {
                    self.move_to(x, Zone::Gone);
                }
            }
        }
        self.cmdhand_then(w4c_cmdhand::W4cCmdhandHalf::WarpWorld(counts));
    }

    /// Warp World once every permanent is in its owner's library: shuffle and reveal.
    pub(super) fn lpl_warp_reveal(&mut self, counts: Vec<(PlayerId, usize)>) {
        let mut warp = Warp::default();
        let mut first = Vec::new();
        for (p, n) in counts {
            self.shuffle_library(p);
            let revealed: Vec<ObjId> = self.players[p].library.iter().rev().take(n).copied().collect();
            for &c in &revealed {
                let d = self.def_of(c);
                let t = d.types;
                if d.aura || d.reanimating_aura {
                    warp.auras.push_back((p, c));
                } else if t.artifact || t.creature || t.land {
                    first.push((p, c));
                } else if t.enchantment {
                    warp.others.push((p, c));
                }
            }
            warp.rest.push_back((p, revealed));
        }
        let mut entered = Vec::new();
        for (p, c) in first {
            self.move_to_under(c, p);
            entered.push(c);
        }
        self.entered_together(&entered);
        self.lppc.warp = Some(warp);
        self.lpl_warp_next();
    }

    /// Warp World's next step; a step that asks something comes back here once answered.
    pub(super) fn lpl_warp_next(&mut self) {
        loop {
            let Some(w) = self.lppc.warp.as_mut() else {
                return;
            };
            if let Some((p, aura)) = w.auras.pop_front() {
                if self.obj(aura).zone == Zone::Library && !self.aura_hosts(aura, p).is_empty() {
                    self.lpl_then(LpPcEffect::WarpWorldNext);
                    let ask = Decision::AuraEntersAttachedTo {
                        aura,
                        auras: Vec::new(),
                        rest: Vec::new(),
                    };
                    self.ask(p, ask);
                    return;
                }
                continue;
            }
            if !w.entered {
                w.entered = true;
                let hosts = std::mem::take(&mut w.hosts);
                let others = std::mem::take(&mut w.others);
                let mut entered = Vec::new();
                for (p, aura, to, zcc) in hosts {
                    if self.obj(aura).zone == Zone::Library && self.put_aura_attached(aura, to, zcc, p) {
                        entered.push(aura);
                    }
                }
                for (p, c) in others {
                    if self.obj(c).zone == Zone::Library {
                        self.move_to_under(c, p);
                        entered.push(c);
                    }
                }
                self.entered_together(&entered);
                continue;
            }
            let Some((p, cards)) = w.rest.pop_front() else {
                self.lppc.warp = None;
                return;
            };
            let cards: Vec<ObjId> = cards
                .into_iter()
                .filter(|&c| self.obj(c).zone == Zone::Library)
                .collect();
            self.bottom_in_order(p, cards);
            if self.decision.is_some() {
                self.lpl_then(LpPcEffect::WarpWorldNext);
                return;
            }
        }
    }

    /// Warp World: `p` chose `host` for `aura` (`Decision::AuraEntersAttachedTo`); it enters with
    /// the other enchantments.
    pub(super) fn lpl_warp_aura_host(&mut self, p: PlayerId, aura: ObjId, host: ObjId) {
        let zcc = self.obj(host).zcc;
        if let Some(w) = self.lppc.warp.as_mut() {
            w.hosts.push((p, aura, host, zcc));
        }
        if self.decision.is_none() && !self.is_over() {
            self.continue_resolving();
        }
    }

    /// Collision of Realms: each player, APNAP (CR 101.4), shuffles the creatures they own into
    /// their library (a token ceases to exist, CR 111.7; a library is shuffled even with none, CR
    /// 701.24c). Each who shuffled in a nontoken creature
    /// reveals until a creature card (CR 701.20); those cards enter together (CR 603.6a) and the
    /// rest go to the bottom in a random order.
    pub(super) fn lpl_collision(&mut self) {
        let a = self.active;
        let players: Vec<PlayerId> = std::iter::once(a).chain(self.opponents(a)).collect();
        let mut reveal = Vec::new();
        for &p in &players {
            let mine: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.obj(x).owner == p && self.types_of(x).creature)
                .collect();
            let mut nontoken = Vec::new();
            for x in mine {
                if self.obj(x).zone != Zone::Battlefield {
                    continue;
                }
                let token = self.is_token(x) || self.obj(x).card_copy;
                self.move_to(x, Zone::Library);
                if self.obj(x).zone == Zone::Library {
                    if token {
                        self.move_to(x, Zone::Gone);
                    } else {
                        nontoken.push(x);
                    }
                }
            }
            self.shuffle_library(p);
            reveal.push((p, nontoken));
        }
        self.cmdhand_then(w4c_cmdhand::W4cCmdhandHalf::Collision(reveal));
    }

    /// Collision of Realms once the creatures are shuffled in: each of `reveal` reveals.
    pub(super) fn lpl_collision_reveal(&mut self, reveal: Vec<PlayerId>) {
        let mut hits = Vec::new();
        for p in reveal {
            let mut rest = Vec::new();
            let mut hit = None;
            for &c in self.players[p].library.iter().rev() {
                if self.def_of(c).types.creature {
                    hit = Some(c);
                    break;
                }
                rest.push(c);
            }
            if let Some(c) = hit {
                hits.push((p, c));
            }
            self.put_among_rest(p, rest, false);
        }
        let mut entered = Vec::new();
        for (p, c) in hits {
            self.move_to_under(c, p);
            entered.push(c);
        }
        self.entered_together(&entered);
    }

    /// The next player in the game sitting to `p`'s left (`left`: the next seat up, the way turns
    /// pass before any Aeon Engine) or right.
    pub(super) fn lpl_neighbor(&self, p: PlayerId, left: bool) -> PlayerId {
        let n = self.n_players();
        (1..n)
            .map(|k| if left { (p + k) % n } else { (p + n - k) % n })
            .find(|&q| !self.has_left(q))
            .unwrap_or(p)
    }

    /// Order of Succession in direction `left`: starting with `p` and going that way, each player
    /// picks a creature the next player that way controls.
    pub(super) fn lpl_succession(&mut self, p: PlayerId, left: bool) {
        let mut picks = VecDeque::new();
        let mut q = p;
        loop {
            let next = self.lpl_neighbor(q, left);
            picks.push_back((q, next));
            q = next;
            if q == p {
                break;
            }
        }
        self.lppc.succession = Some((picks, Vec::new()));
        self.lpl_succession_next();
    }

    /// The next Order of Succession pick; once all are made, each player gains control of the
    /// creature they chose (at once; CR 302.6 summoning sickness for the new controller).
    pub(super) fn lpl_succession_next(&mut self) {
        loop {
            let Some((picks, chosen)) = self.lppc.succession.as_mut() else {
                return;
            };
            if let Some((q, of)) = picks.pop_front() {
                let cards: Vec<ObjId> = self.creatures(of).collect();
                if cards.is_empty() {
                    continue;
                }
                self.lpl_then(LpPcEffect::OrderOfSuccessionNext);
                self.ask(
                    q,
                    Decision::PickOneOf {
                        cards,
                        to_hand: false,
                    },
                );
                return;
            }
            let chosen = std::mem::take(chosen);
            self.lppc.succession = None;
            for (q, c) in chosen {
                if self.obj(c).zone == Zone::Battlefield {
                    self.lpl_give_control(c, q);
                }
            }
            return;
        }
    }

    /// Order of Succession: `p` chose `c`.
    pub(super) fn lpl_succession_picked(&mut self, p: PlayerId, c: ObjId) {
        if let Some((_, chosen)) = self.lppc.succession.as_mut() {
            chosen.push((p, c));
        }
        if self.decision.is_none() && !self.is_over() {
            self.continue_resolving();
        }
    }

    /// `q` gains control of `c` (CR 302.6): the one control setter (`Game::lppd_give_control`,
    /// which calls the control-change hook).
    pub(super) fn lpl_give_control(&mut self, c: ObjId, q: PlayerId) {
        self.lppd_give_control(c, q);
    }

    /// Thieves' Auction: exile all nontoken permanents; then the picks, starting with `p`.
    pub(super) fn lpl_auction(&mut self, p: PlayerId) {
        let all: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.is_token(x))
            .collect();
        let mut cards = Vec::new();
        for x in all {
            if self.obj(x).zone != Zone::Battlefield {
                continue;
            }
            self.move_to(x, Zone::Exile);
            if self.obj(x).zone == Zone::Exile {
                cards.push(x);
            }
        }
        self.lppc.auction = Some((cards, p));
        self.lpl_auction_next();
    }

    /// The next Thieves' Auction pick, in turn order (CR 101.4), until every card has been chosen.
    pub(super) fn lpl_auction_next(&mut self) {
        let Some((cards, next)) = self.lppc.auction.as_mut() else {
            return;
        };
        let next = *next;
        let left: Vec<ObjId> = std::mem::take(cards);
        let left: Vec<ObjId> = left
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Exile)
            .collect();
        if left.is_empty() {
            self.lppc.auction = None;
            return;
        }
        let q = if self.has_left(next) {
            self.next_seat(next)
        } else {
            next
        };
        if let Some(a) = self.lppc.auction.as_mut() {
            a.0 = left.clone();
        }
        self.lpl_then(LpPcEffect::ThievesAuctionNext);
        self.ask(
            q,
            Decision::PickOneOf {
                cards: left,
                to_hand: false,
            },
        );
    }

    /// Thieves' Auction: `p` chose `c`: onto the battlefield tapped under their control. An Aura
    /// card first gets its host (CR 303.4f); one that can't enchant anything stays in exile,
    /// chosen (CR 303.4g).
    pub(super) fn lpl_auction_picked(&mut self, p: PlayerId, c: ObjId) {
        let next = self.next_seat(p);
        if let Some(a) = self.lppc.auction.as_mut() {
            a.0.retain(|&x| x != c);
            a.1 = next;
        }
        let d = self.def_of(c);
        if d.aura || d.reanimating_aura {
            if !self.aura_hosts(c, p).is_empty() {
                let ask = Decision::AuraEntersAttachedTo {
                    aura: c,
                    auras: Vec::new(),
                    rest: Vec::new(),
                };
                self.ask(p, ask);
                return;
            }
        } else {
            self.move_to_under(c, p);
            if self.obj(c).zone == Zone::Battlefield {
                self.obj_mut(c).tapped = true;
            }
        }
        if self.decision.is_none() && !self.is_over() {
            self.continue_resolving();
        }
    }

    /// Thieves' Auction: the chosen Aura `aura` enters tapped attached to `host`.
    pub(super) fn lpl_auction_aura(&mut self, p: PlayerId, aura: ObjId, host: ObjId) {
        let zcc = self.obj(host).zcc;
        if self.put_aura_attached(aura, host, zcc, p) {
            self.obj_mut(aura).tapped = true;
        }
        if self.decision.is_none() && !self.is_over() {
            self.continue_resolving();
        }
    }

    /// Eon Frolicker: whether player `q` has protection from player `from` now (CR 702.16b: they
    /// can't be targeted, dealt damage, or enchanted by anything `from` controls).
    pub(super) fn lpl_player_protected(&self, q: PlayerId, from: PlayerId) -> bool {
        let turn = self.turn;
        self.lppc
            .protected_from
            .iter()
            .any(|&(p, f, until)| p == q && f == from && turn < until)
    }

    /// Eon Frolicker: whether `id` is a planeswalker whose controller has protection from the
    /// player controlling `source`.
    pub(super) fn lpl_planeswalker_protected(&self, id: ObjId, source: ObjId) -> bool {
        !self.lppc.protected_from.is_empty()
            && self.obj(id).zone == Zone::Battlefield
            && self.types_of(id).planeswalker
            && self.lpl_player_protected(self.obj(id).controller, self.obj(source).controller)
    }

    /// Eon Frolicker, as a state-based action (CR 704.5m, 702.16d): an Aura attached to a player
    /// who has protection from its controller goes to the graveyard. (Attaching one in the first
    /// place goes through `target_ok`, which refuses it, so the Aura stays where it was.)
    pub(super) fn lpl_auras_on_protected_players(&self, dies: &mut Vec<ObjId>) {
        if self.lppc.protected_from.is_empty() {
            return;
        }
        for &id in &self.battlefield {
            let o = self.obj(id);
            if let Some(q) = o.enchanted_player {
                if self.lpl_player_protected(q, o.controller) {
                    dies.push(id);
                }
            }
        }
    }

    /// Cruel Entertainment (CR 722): "The first player controls the second player during the second
    /// player's next turn, and the second player controls the first player during the first player's
    /// next turn." A target that's become illegal (CR 608.2b) takes no part in either half.
    pub(super) fn lpl_cruel_entertainment(&mut self, item: &StackItem, legal: &[bool]) {
        let a = self
            .players_for(item, legal, Who::TargetPlayer(0))
            .into_iter()
            .next();
        let b = self
            .players_for(item, legal, Who::TargetPlayer(1))
            .into_iter()
            .next();
        if let (Some(a), Some(b)) = (a, b) {
            if a != b {
                self.lppc.control_next.push((b, a));
                self.lppc.control_next.push((a, b));
            }
        }
    }

    /// A turn began: it ends any controlled turn, and if `active` is waiting to be controlled
    /// during their next turn, this is it (CR 722.1: the next turn they actually take, so a skipped
    /// turn doesn't count). With several such effects, the most recent one applies, and all of them
    /// are used up by this turn.
    pub(super) fn lpl_turn_control_began(&mut self, active: PlayerId) {
        self.lppc.turn_controlled = None;
        if self.lppc.control_next.is_empty() {
            return;
        }
        let newest = self
            .lppc
            .control_next
            .iter()
            .rev()
            .find(|e| e.0 == active)
            .copied();
        self.lppc.control_next.retain(|e| e.0 != active);
        self.lppc.turn_controlled = newest.filter(|&(_, k)| !self.has_left(k));
    }

    /// Players left the game (CR 800.4a): control of or by them ends, and waiting effects with them
    /// go away.
    pub(super) fn lpl_turn_control_left(&mut self, who: &[PlayerId]) {
        self.lppc
            .control_next
            .retain(|e| !who.contains(&e.0) && !who.contains(&e.1));
        if self
            .lppc
            .turn_controlled
            .is_some_and(|(c, k)| who.contains(&c) || who.contains(&k))
        {
            self.lppc.turn_controlled = None;
        }
    }

    /// The player who makes `p`'s choices now (CR 722.2), for [`Game::chooser`].
    #[cold]
    pub(super) fn lpl_chooser_for(&self, p: PlayerId) -> PlayerId {
        match self.lppc.turn_controlled {
            Some((c, k)) if c == p => k,
            _ => p,
        }
    }

    /// Cruel Entertainment's "another target player": the second player target can't be the first.
    pub(super) fn lpl_another_player_taken(&self, item: &StackItem, p: PlayerId) -> bool {
        self.def_of(item.source).lp_pc.chaos == crate::card::ChaosHook::TurnControl
            && item.targets.contains(&Chosen::Player(p))
    }
}
