//! Cards push 4, core lane cmdr2: precon commanders whose text needed one more piece. Scripts in
//! bolt-cards/src/scripts/w4_c_cmdr2.rs, tests in bolt-cards/tests/w4_c_cmdr2.rs.
//!
//! Every hook in the rest of the engine reads [`crate::card::LpPbExt::w4c_cmdr2`], which only this
//! lane's cards set, so a game without them runs exactly as before. Choices are
//! `Decision::LpPbAsk` with `LpPbWhy::W4cCmdr2`.

use super::*;
use crate::card::LpGuCost;

/// A card's static text and costs that only this lane reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCmdr2Ext {
    /// "You may cast [these] spells from the top of your library." (Nalia de'Arnise)
    pub top_spells: &'static [&'static str],
    /// Activated abilities that share a cost paid with named objects, one ability per mode
    /// (Breya): (ability number, cost).
    pub costs: &'static [(usize, LpGuCost)],
}

impl W4cCmdr2Ext {
    pub const NONE: W4cCmdr2Ext = W4cCmdr2Ext {
        top_spells: &[],
        costs: &[],
    };
}

/// This lane's effects ([`Effect::LaneW4cCmdr2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr2Effect {
    /// "Mill N cards. You may put an artifact creature card or Vehicle card from among the cards
    /// milled this way into your hand." (Szarekh)
    MillMayTakeArtifactCreatureOrVehicle(u8),
    /// "Create a [def] token if an opponent lost N or more life this turn." (Davros)
    TokenIfOpponentLostLife { n: i32, def: usize },
    /// "Each opponent who lost N or more life this turn faces a villainous choice — You draw a
    /// card, or that player discards a card." (Davros)
    WoundedOpponentsDrawOrDiscard(i32),
    /// The next of those opponents faces it (CR 701.55: one player finishes before the next).
    NextFaces,
    /// The same for the older Sycorax Commander (`Game::lppb_villain_next`).
    NextVillain,
    /// "If [this] is your Ring-bearer and the Ring has tempted you N or more times this game, draw a
    /// card." (Frodo)
    DrawIfRingBearer { tempted: u32 },
    /// "You may exile any number of cards from your graveyard with four or more card types among
    /// them. If you do, put a permanent card from among them onto the battlefield with a finality
    /// counter on it." (Winter)
    ExileFourTypesPutOne,
    /// Winter's card has been put onto the battlefield, or it couldn't be.
    ReturnedDone,
    /// "Untap each enchanted permanent you control." (Estrid)
    UntapEnchanted,
    /// "Create a [def] Aura token attached to [the target in slot 0]." (Estrid)
    AuraTokenAttached { def: usize },
    /// "Return all non-Aura enchantment cards from your graveyard to the battlefield", or all
    /// Aura cards. (Estrid)
    ReturnEnchantments { auras: bool },
    /// "You get an emblem with '[activated ability]'": the ability is the one of card `def`. (Ob
    /// Nixilis)
    EmblemWithActivated { def: usize },
}

/// What `LpPbWhy::W4cCmdr2` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCmdr2Ask {
    /// `Pick` the milled card to put into your hand; `No`: none.
    TakeMilled,
    /// Davros's villainous choice: `Yes`, Davros's controller draws a card; `No`, you discard one.
    DrawOrDiscard,
    /// Winter: `Pick` one more card to exile; `Yes`, exile those picked (once they have four card
    /// types); `No`: exile nothing.
    ExileMore,
    /// Winter: `Pick` which exiled card goes onto the battlefield.
    PutExiled,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCmdr2State {
    /// The cards on offer.
    pub offered: Vec<ObjId>,
    /// The opponents still to face the villainous choice, and who draws.
    pub facing: Vec<PlayerId>,
    pub drawer: PlayerId,
    /// Winter: the cards picked so far, and the one put onto the battlefield.
    pub picked: Vec<ObjId>,
    pub returned: Option<ObjId>,
    /// Yuma: each one that saw a Desert card go to the graveyard in the event happening now, and how
    /// many such triggers he had waiting before it.
    deserts: Vec<(ObjId, usize)>,
    /// Emblems with an activated ability: objects outside every zone a card can be in
    /// (`Zone::Gone`), owned by the emblem's owner (CR 114).
    pub emblems: Vec<ObjId>,
}

/// How many card types (CR 205.2a) there are among these cards.
fn card_types<'a>(cards: impl Iterator<Item = &'a CardDef>) -> u32 {
    let mut seen = 0u16;
    for d in cards {
        let t = d.types;
        let flags = [
            t.artifact,
            t.battle,
            t.creature,
            t.enchantment,
            t.instant,
            t.land,
            t.planeswalker,
            t.sorcery,
            d.lp_pa.kindred,
        ];
        for (i, f) in flags.into_iter().enumerate() {
            seen |= u16::from(f) << i;
        }
    }
    seen.count_ones()
}

impl Game {
    // ---- hooks ----

    /// Whether `x` lets its controller cast `c` from the top of their library.
    pub(super) fn w4c_cmdr2_top_ok(&self, x: ObjId, c: ObjId) -> bool {
        self.def_of(x)
            .lp_pb
            .w4c_cmdr2
            .is_some_and(|e| e.top_spells.iter().any(|s| self.has_subtype(c, s)))
    }

    /// The named cost of ability `n` of `id`, for a card whose abilities share one.
    pub(super) fn w4c_cmdr2_cost(&self, id: ObjId, n: usize) -> Option<LpGuCost> {
        let e = self.def_of(id).lp_pb.w4c_cmdr2?;
        e.costs.iter().find(|c| c.0 == n).map(|c| c.1)
    }

    /// The card `id` was put into its owner `p`'s graveyard, from anywhere (Yuma). A permanent that
    /// was a copy is asked for its own card: that's what is in the graveyard now (CR 400.7, 707.2).
    pub(super) fn w4c_cmdr2_card_to_graveyard(&mut self, id: ObjId, p: PlayerId) {
        let o = self.obj(id);
        let d = &self.defs[o.printed_def.unwrap_or(o.def)];
        // Planar Nexus is every nonbasic land type, in every zone (CR 205.3i, 604.3).
        if d.zones.every_nonbasic_land_type || d.subtypes.iter().any(|s| s == "Desert") {
            for y in self.permanents(p).collect::<Vec<_>>() {
                let watches = |t: &crate::Trigger| t.when == When::W4cCmdr2DesertToYourGraveyard;
                if self.def_of(y).triggers.iter().any(watches)
                    && !self.w4c_cmdr2.deserts.iter().any(|e| e.0 == y)
                {
                    let n = self.w4c_cmdr2_desert_triggers(y);
                    self.w4c_cmdr2.deserts.push((y, n));
                }
            }
            self.fire(p, When::W4cCmdr2DesertToYourGraveyard, None);
        }
    }

    /// How many triggers about a Desert card `y` has waiting.
    fn w4c_cmdr2_desert_triggers(&self, y: ObjId) -> usize {
        self.triggered
            .iter()
            .filter(|t| t.source == y && self.w4c_cmdr2_about_a_desert(t))
            .count()
    }

    fn w4c_cmdr2_about_a_desert(&self, t: &StackItem) -> bool {
        let StackKind::Trigger(n) = t.kind else {
            return false;
        };
        let tr = self.def_of(t.source).triggers.get(n);
        tr.is_some_and(|tr| tr.when == When::W4cCmdr2DesertToYourGraveyard)
    }

    /// Something new happens: an action is taken, the next effect of a spell or ability, a check of
    /// state-based actions. What moved before that and what moves now didn't move together.
    #[inline]
    pub(super) fn w4c_cmdr2_next_event(&mut self) {
        self.w4c_cmdr2.deserts.clear();
    }

    /// `id` left the battlefield. "Whenever [a card] is put into your graveyard from anywhere" never
    /// looks back (CR 603.6c, 603.10), so a Desert card that went in the same event makes nothing,
    /// though the engine moved it first and Yuma was still there.
    pub(super) fn w4c_cmdr2_left(&mut self, id: ObjId) {
        let Some(k) = self.w4c_cmdr2.deserts.iter().position(|e| e.0 == id) else {
            return;
        };
        let (_, mut earlier) = self.w4c_cmdr2.deserts.remove(k);
        let mut waiting = std::mem::take(&mut self.triggered);
        waiting.retain(|t| {
            if t.source != id || !self.w4c_cmdr2_about_a_desert(t) {
                return true;
            }
            let keep = earlier > 0;
            earlier = earlier.saturating_sub(1);
            keep
        });
        self.triggered = waiting;
    }

    /// `id` enters, before anything looks at it: Winter's card is put "onto the battlefield with a
    /// finality counter on it".
    pub(super) fn w4c_cmdr2_entering(&mut self, id: ObjId) {
        if self.w4c_cmdr2.returned == Some(id) {
            self.w4c_cmdr2.returned = None;
            self.obj_mut(id).finality = true;
            self.counter_put_on(id);
        }
    }

    // ---- effects ----

    pub(super) fn w4c_cmdr2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCmdr2Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCmdr2Effect::MillMayTakeArtifactCreatureOrVehicle(n) => {
                // CR 701.17c: a milled card is found in whichever public zone it went to.
                let milled = self.mill(p, n as usize);
                self.w4c_cmdr2.offered = milled
                    .into_iter()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile)
                            && ((d.types.artifact && d.types.creature)
                                || d.subtypes.iter().any(|s| s == "Vehicle"))
                    })
                    .collect();
                if !self.w4c_cmdr2.offered.is_empty() {
                    self.w4c_cmdr2_ask(src, p, W4cCmdr2Ask::TakeMilled);
                }
            }
            W4cCmdr2Effect::TokenIfOpponentLostLife { n, def } => {
                // One who has left the game counts too, by what is known of them last (CR 800.4i).
                // Lane bugs102 writes one function for "lost life this turn" over all seats; at the
                // merge, use that here.
                if (0..self.n_players()).any(|q| q != p && self.life_lost_now(q) >= n) {
                    self.create_token(p, def);
                }
            }
            W4cCmdr2Effect::WoundedOpponentsDrawOrDiscard(n) => {
                self.w4c_cmdr2.facing = self
                    .opponents(p)
                    .filter(|&q| self.life_lost_now(q) >= n)
                    .collect();
                self.w4c_cmdr2.drawer = p;
                self.w4c_cmdr2_next_faces(src);
            }
            W4cCmdr2Effect::NextFaces => self.w4c_cmdr2_next_faces(src),
            W4cCmdr2Effect::NextVillain => self.lppb_villain_next(src),
            W4cCmdr2Effect::DrawIfRingBearer { tempted } => {
                // Not one who left and came back: that's a new object (CR 400.7).
                let same = item.source_zcc.is_none_or(|z| z == self.obj(src).zcc);
                let mine = same && self.obj(src).controller == p && self.is_ring_bearer(src);
                if mine && self.ring_tempted[p] >= tempted {
                    self.draw(p);
                }
            }
            W4cCmdr2Effect::ExileFourTypesPutOne => {
                self.w4c_cmdr2.picked.clear();
                if card_types(self.players[p].graveyard.iter().map(|&c| self.def_of(c))) >= 4 {
                    self.w4c_cmdr2_ask(src, p, W4cCmdr2Ask::ExileMore);
                }
            }
            W4cCmdr2Effect::UntapEnchanted => {
                let auras: Vec<(ObjId, u32)> = self
                    .battlefield
                    .iter()
                    .filter(|&&a| self.has_subtype(a, "Aura"))
                    .filter_map(|&a| self.obj(a).attached_to)
                    .collect();
                let mine: Vec<ObjId> = self
                    .permanents(p)
                    .filter(|&x| auras.contains(&(x, self.obj(x).zcc)))
                    .collect();
                for x in mine {
                    self.untap_by_effect(x);
                }
            }
            W4cCmdr2Effect::AuraTokenAttached { def } => {
                let Some(c) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                let zcc = self.obj(c).zcc;
                self.last_created.clear();
                self.create_token(p, def);
                for r in self.last_created.clone() {
                    if self.obj(r).zone == Zone::Battlefield && self.def_of(r).aura {
                        self.obj_mut(r).attached_to = Some((c, zcc));
                    }
                }
            }
            W4cCmdr2Effect::ReturnEnchantments { auras } => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        d.types.enchantment && d.aura == auras
                    })
                    .collect();
                // Each Aura is attached to what `p` chooses, a player too (CR 303.4f-g).
                let cards: Vec<(ObjId, PlayerId)> = cards.into_iter().map(|c| (c, p)).collect();
                self.w4c_bugs8_return_all(&cards, Default::default(), &[]);
            }
            W4cCmdr2Effect::ReturnedDone => self.w4c_cmdr2.returned = None,
            W4cCmdr2Effect::EmblemWithActivated { def } => {
                let emblem = self.add_card(p, def, Zone::Gone);
                self.w4c_cmdr2.emblems.push(emblem);
                self.emblems.push((p, EmblemKind::W4cCmdr2Activated, src));
            }
        }
    }

    /// `p`'s emblems with an activated ability.
    pub(super) fn w4c_cmdr2_emblems(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        self.w4c_cmdr2
            .emblems
            .iter()
            .copied()
            .filter(move |&e| self.obj(e).owner == p)
    }

    /// Winter: exiles the cards picked, then one permanent card among them is put onto the
    /// battlefield. An Aura card that can't enchant anything can't be put there (CR 303.4g), so
    /// it isn't offered.
    fn w4c_cmdr2_exile_picked(&mut self, src: ObjId, p: PlayerId) {
        let picked = std::mem::take(&mut self.w4c_cmdr2.picked);
        for &c in &picked {
            if self.obj(c).zone == Zone::Graveyard {
                self.move_to(c, Zone::Exile);
            }
        }
        let fits = |&c: &ObjId| {
            let d = self.def_of(c);
            let t = d.types;
            self.obj(c).zone == Zone::Exile
                && !(t.instant || t.sorcery)
                && (t.artifact || t.battle || t.creature || t.enchantment || t.land || t.planeswalker)
                && (!d.aura || self.w4c_bugs8_can_enter(c, p))
        };
        self.w4c_cmdr2.offered = picked.into_iter().filter(fits).collect();
        match self.w4c_cmdr2.offered[..] {
            [] => {}
            [one] => self.w4c_cmdr2_put_exiled(p, one),
            _ => self.w4c_cmdr2_ask(src, p, W4cCmdr2Ask::PutExiled),
        }
    }

    /// It enters with its counter (`w4c_cmdr2_entering`); an Aura attached to what `p` chooses, which
    /// may be asked first (game/w4c_bugs8.rs).
    fn w4c_cmdr2_put_exiled(&mut self, p: PlayerId, c: ObjId) {
        self.w4c_cmdr2.offered.clear();
        self.w4c_cmdr2.returned = Some(c);
        if let Some(r) = self.resolving.as_mut() {
            r.remaining
                .push_front(Effect::LaneW4cCmdr2(W4cCmdr2Effect::ReturnedDone));
        }
        self.w4c_bugs8_return_all(&[(c, p)], Default::default(), &[]);
    }

    /// Sycorax Commander is about to ask an opponent: those after them wait behind the answer, and come
    /// too if that opponent concedes instead (CR 701.55d).
    pub(super) fn w4c_cmdr2_villain_waits(&mut self) {
        if self.lppb.villains.is_empty() {
            return;
        }
        if let Some(r) = self.resolving.as_mut() {
            r.remaining
                .push_front(Effect::LaneW4cCmdr2(W4cCmdr2Effect::NextVillain));
        }
    }

    fn w4c_cmdr2_next_faces(&mut self, src: ObjId) {
        while !self.w4c_cmdr2.facing.is_empty() {
            let q = self.w4c_cmdr2.facing.remove(0);
            if !self.players[q].lost {
                // The next one's turn waits behind this one's draw or discard, with whatever that
                // asks, and comes too if this one leaves instead of answering.
                if !self.w4c_cmdr2.facing.is_empty() {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining
                            .push_front(Effect::LaneW4cCmdr2(W4cCmdr2Effect::NextFaces));
                    }
                }
                return self.w4c_cmdr2_ask(src, q, W4cCmdr2Ask::DrawOrDiscard);
            }
        }
    }

    // ---- choices ----

    fn w4c_cmdr2_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cCmdr2Ask) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cCmdr2(ask),
            },
        );
    }

    pub(super) fn w4c_cmdr2_legal(&self, player: PlayerId, ask: W4cCmdr2Ask) -> Vec<Action> {
        let s = &self.w4c_cmdr2;
        match ask {
            W4cCmdr2Ask::ExileMore => {
                let mut v: Vec<Action> = self.players[player]
                    .graveyard
                    .iter()
                    .filter(|c| !s.picked.contains(c))
                    .map(|&c| Action::Pick(c))
                    .collect();
                if card_types(s.picked.iter().map(|&c| self.def_of(c))) >= 4 {
                    v.push(Action::Yes);
                }
                v.push(Action::No);
                v
            }
            W4cCmdr2Ask::PutExiled => s.offered.iter().map(|&c| Action::Pick(c)).collect(),
            W4cCmdr2Ask::TakeMilled => self
                .w4c_cmdr2
                .offered
                .iter()
                .map(|&c| Action::Pick(c))
                .chain(std::iter::once(Action::No))
                .collect(),
            // Either may be chosen, a discard with an empty hand too (CR 701.55b).
            W4cCmdr2Ask::DrawOrDiscard => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4c_cmdr2_decide(&mut self, src: ObjId, player: PlayerId, ask: W4cCmdr2Ask, a: Action) {
        match (ask, a) {
            (W4cCmdr2Ask::ExileMore, Action::Pick(c)) => {
                self.w4c_cmdr2.picked.push(c);
                return self.w4c_cmdr2_ask(src, player, ask);
            }
            (W4cCmdr2Ask::ExileMore, Action::Yes) => return self.w4c_cmdr2_exile_picked(src, player),
            (W4cCmdr2Ask::PutExiled, Action::Pick(c)) => return self.w4c_cmdr2_put_exiled(player, c),
            _ => {}
        }
        match ask {
            W4cCmdr2Ask::ExileMore => self.w4c_cmdr2.picked.clear(), // `No`
            W4cCmdr2Ask::PutExiled => {}
            W4cCmdr2Ask::TakeMilled => {
                self.w4c_cmdr2.offered.clear();
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cCmdr2Ask::DrawOrDiscard => {
                if a == Action::Yes {
                    self.draw(self.w4c_cmdr2.drawer);
                } else if !self.players[player].hand.is_empty() {
                    self.ask(
                        player,
                        Decision::Discard {
                            left: 1,
                            optional: false,
                            then_draw: 0,
                        },
                    );
                }
            }
        }
    }
}
