//! Cards push 4, core lane fromexile: amounts from the card an effect just moved, cards exiled with a
//! permanent, and cards in exile chosen or targeted. Scripts in
//! bolt-cards/src/scripts/w4_c_fromexile.rs, tests in bolt-cards/tests/w4_c_fromexile.rs.
//!
//! Every hook in the rest of the engine sits behind [`W4cFromexileState::on`] (or a definition's own
//! field), set only when a card using this lane is added to the game, so any other game runs exactly
//! as before. Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cFromexilePick`.
//!
//! # Rules
//! - "That card's mana value" is the card's own, its {X} 0 (CR 202.3e), and what a permanent that left
//!   was is its last known information (CR 608.2h).
//! - Cards "exiled with" an object are linked to that object only (CR 607.2a), so the records name its
//!   zone-change count too.
//! - A face-down card in exile has no characteristics (CR 406.3). To choose one, a player picks one
//!   pile, the cards exiled face down together, and the card is a random one of that pile (CR 406.4).
//! - Discover is finished before anything after it happens: Hit the Mother Lode's Treasures wait until
//!   the discovered card is cast or in hand.

use super::*;

/// Which objects a target must be, past what the rest of the [`Filter`] says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cFromexileTargets {
    #[default]
    Any,
    /// "target face-up card they own in exile", they being the trigger's "that player".
    FaceUpExiledOfThatPlayer,
    /// "with power less than or equal to [the trigger's `extra`]'s power".
    PowerAtMostExtras,
}

/// This lane's fields on a definition (`LpPbExt::w4c_fromexile`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cFromexileExt {
    /// The card needs the lane's records from the start of the game.
    pub on: bool,
    /// "Can't be blocked by creatures with power N or greater."
    pub no_blockers_with_power_at_least: Option<i32>,
    /// "Equipped creature gets +X/+0, where X is the exiled card's power" (cards exiled with this).
    pub equipped_gets_exiled_power: bool,
    /// "Note the mana value of each card as it's put into exile. Its power is equal to the greatest
    /// number noted for it this turn."
    pub power_is_greatest_exiled_mv: bool,
    /// "As this enters, you get an emblem with 'You may play cards exiled with this, and you may spend
    /// mana as though it were mana of any color to cast those spells.'"
    pub play_exiled_emblem: bool,
}

/// This lane's triggers (`When::W4cFromexile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFromexileWhen {
    /// "Whenever a creature with toughness N or greater is put into your graveyard from the
    /// battlefield": the card is `StackItem::extra`, its zone-change count there the amount.
    ToughCreatureIntoYourGraveyard(i32),
    /// The ability a card exiled by [`W4cFromexileEffect::ExileSelfOnVoyage`] gained: "Whenever a land
    /// you control enters, if this is exiled". The amount is its zone-change count in exile.
    YourLandEntersWhileOnVoyage,
    /// "Whenever a Vehicle you control deals combat damage to a player": the amount is the damage.
    YourVehicleDamagesPlayer,
}

/// This lane's conditions (`Condition::W4cFromexile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFromexileIf {
    /// "If N or more cards have been exiled with this", wherever they are now.
    ExiledWithAtLeast(u8),
    /// Coven: "if you control three or more creatures with different powers".
    Coven,
}

/// This lane's effects (`Effect::LaneW4cFromexile`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFromexileEffect {
    /// "Discover N. If the discovered card's mana value is less than N, create a number of tapped
    /// [def] tokens equal to the difference."
    DiscoverThenTokens { n: u32, def: usize },
    /// "Exile [slot]. Its controller incubates X, where X is its mana value."
    ExileControllerIncubates { slot: u8, def: usize },
    /// "Target player [slot] sacrifices an attacking creature of their choice. You create X [def]
    /// tokens, where X is that creature's toughness."
    SacrificesAttackerForTokens { slot: u8, def: usize },
    /// "Exile the top card of your library. You may play that card this turn." With `then`: "When you
    /// exile a card this way" is the source's trigger of that number, its amount the card's mana value.
    ExileTopMayPlay { then: Option<usize> },
    /// The creature in `slot` gets +X/+0 until end of turn, X the trigger's amount.
    PumpPowerByAmount(u8),
    /// "Exile the top card of that player's library. You gain life equal to that card's mana value.
    /// Until end of turn, you may cast that card", mana of any color for it.
    ExileTopOfThatPlayersGainCast,
    /// "Return [card] to your hand. If you return a nonland card to your hand this way, this deals
    /// damage equal to that card's mana value to [to]."
    ReturnThenDamage { card: u8, to: u8 },
    /// "Draw a card and reveal it." With [`Self::LoseLoyaltyByRevealed`] next.
    DrawAndReveal,
    /// "Remove a number of loyalty counters equal to that card's mana value from [the source]."
    LoseLoyaltyByRevealed,
    /// Amass [subtype] N (CR 701.47a), the first half: a [def] token if you control no Army.
    AmassToken { def: usize },
    /// The second half: N +1/+1 counters on an Army you control, which becomes a [subtype]. "When you
    /// do" is the source's trigger `then`, with the amassed Army as its `extra`.
    AmassCounters {
        n: u8,
        subtype: &'static str,
        then: usize,
    },
    /// "Exile [slot]", with the source.
    ExileWithSource(u8),
    /// "You may exile it": the trigger's `extra`, still where it was put, exiled with the source.
    ExileExtraWithSource,
    /// "Sacrifice it. If you do, return those cards to the battlefield under their owner's control":
    /// the cards exiled with the source.
    SacrificeReturnExiled,
    /// "Exile [slot] until this leaves the battlefield", with the source.
    ExileWithSourceUntilItLeaves(u8),
    /// "Return N cards exiled with this to the battlefield under their owners' control and put the rest
    /// on the bottom of their owners' libraries" (cards [`Self::ExileWithSourceUntilItLeaves`] exiled).
    ReturnSomeRestToBottom(u8),
    /// "Exile [slot] until [until] leaves the battlefield."
    ExileUntilSlotLeaves { slot: u8, until: u8 },
    /// "Exile it and choose target creature [slot]. When that creature leaves the battlefield" is the
    /// source's trigger `then`, the amount the source's zone-change count in exile.
    ExileSelfUntilSlotLeaves { slot: u8, then: usize },
    /// "Return this card from exile to the battlefield under its owner's control", for that trigger.
    ReturnSelfFromExile,
    /// "You may exile any number of non-[subtype] creatures you control until this leaves the
    /// battlefield."
    MayExileYoursUntilLeaves { not_subtype: &'static str },
    /// "Exile a card from the top of your library face down for each opponent you have", with the
    /// source. Nobody may look at them.
    ExileTopFaceDownPerOpponent,
    /// "Put a card exiled with this into its owner's hand", face down ones: at random.
    ReturnExiledToHand,
    /// "You may put N cards your opponents own from exile into their owners' graveyards. If you do", the
    /// rest of the effects.
    MayProcess(u8),
    /// "Put [slot] on the bottom of their library. If you do, you gain N life."
    BottomThenGain { slot: u8, life: i32 },
    /// "Exile this. If you do, it gains" its [`W4cFromexileWhen::YourLandEntersWhileOnVoyage`].
    ExileSelfOnVoyage,
    /// "You may put a voyage counter on it. If you don't, return it to the battlefield with X +1/+1
    /// counters on it and draw X cards, where X is the number of voyage counters on it."
    VoyageCounterOrReturn,
    /// "That player exiles that many cards from the top of their library. You may play lands from among
    /// those cards for as long as they remain exiled."
    ExileTopAmountPlayLands,
    /// "Each opponent reveals their hand. For each opponent, exile a creature card they revealed this
    /// way until this leaves the battlefield."
    ExileFromEachHandUntilLeaves,
    /// "Choose a creature card exiled with this with mana value X. This becomes a copy of that card."
    BecomeExiledWithMvX,
    /// "Exile the top card of each player's library", with the source.
    ExileEachTop,
    /// "Exile all graveyards", with the source.
    ExileAllGraveyards,
}

/// What `LpPbWhy::W4cFromexilePick` asks now, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFromexileAsk {
    /// `Pick` the attacking creature to sacrifice.
    SacrificeAttacker,
    /// `Pick` the Army that gets the counters.
    AmassOnto,
    /// `Pick` the next card to return to the battlefield.
    ReturnToBattlefield,
    /// `Pick` what the returning Aura `source` enters attached to; `ChoosePlayer`: the player.
    AuraHost,
    /// `Pick` the card of yours that goes to the bottom of your library next, under those before it.
    BottomOrder,
    /// `Pick` the next creature to exile; `No`: no more.
    ExileYours,
    /// `Pick` the next exiled card to put into its owner's graveyard; `No`, before the first: don't.
    Process,
    /// `Yes`: put a voyage counter on `source`; `No`: return it to the battlefield.
    VoyageCounter,
    /// `Pick` the creature card to exile from the revealed hand.
    ExileFromHand,
    /// `Pick` the exiled creature card to become a copy of.
    BecomeCopyOf,
}

/// The choice in progress.
#[derive(Clone, Debug)]
pub struct W4cFromexilePick {
    pub ask: W4cFromexileAsk,
    /// Whose effect it is.
    pub you: PlayerId,
    /// The effect's source and its zone-change count.
    pub source: ObjId,
    pub zcc: u32,
    pub options: Vec<ObjId>,
    /// The players that can be chosen too.
    pub players: Vec<PlayerId>,
    pub chosen: Vec<ObjId>,
    /// What's left to ask about: Auras to return, opponents whose hands are open.
    pub cards: Vec<ObjId>,
    pub seats: Vec<PlayerId>,
    /// Auras with what they enter attached to, the other cards that enter, and those that go to the
    /// bottom of a library.
    pub hosts: Vec<(ObjId, Chosen)>,
    pub enter: Vec<ObjId>,
    pub bottom: Vec<ObjId>,
    /// How many to pick, or a number of counters.
    pub n: usize,
    /// A token definition or a trigger's number.
    pub def: usize,
    pub subtype: &'static str,
}

/// "When that creature leaves the battlefield" (Lucius).
#[derive(Clone, Copy, Debug)]
pub struct W4cFromexileWatch {
    pub creature: (ObjId, u32),
    /// The card in exile.
    pub card: (ObjId, u32),
    pub player: PlayerId,
    pub trigger: usize,
}

/// A card noted for a permanent as it was put into exile (Bell Borca).
#[derive(Clone, Copy, Debug)]
pub struct W4cFromexileNote {
    pub noter: (ObjId, u32),
    pub turn: u32,
    pub card: (ObjId, u32),
    /// Its mana value, once it's known whether it was exiled face down.
    pub mana_value: Option<u32>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cFromexileState {
    /// A card using this lane was added to the game.
    pub on: bool,
    pub pick: Option<W4cFromexilePick>,
    /// Cards exiled with an object: (it, its zone-change count, the card, its count in exile). Kept once
    /// the card has moved on.
    pub exiled: Vec<(ObjId, u32, ObjId, u32)>,
    /// Cards revealed in a hand: (card, its zone-change count). Every player knows them for as long as
    /// they stay there (CR 701.20a, 402.3).
    pub revealed: Vec<(ObjId, u32)>,
    /// When each card was exiled: (card, its zone-change count, `clock`).
    pub piles: Vec<(ObjId, u32, u32)>,
    /// Counts the times a player got priority: what's exiled in between is exiled together.
    pub clock: u32,
    pub notes: Vec<W4cFromexileNote>,
    pub watches: Vec<W4cFromexileWatch>,
    /// Cards exiled by `ExileSelfOnVoyage`: (card, its zone-change count, voyage counters).
    pub voyages: Vec<(ObjId, u32, i32)>,
    /// `play_exiled_emblem` emblems: (player, the permanent, its zone-change count).
    pub emblems: Vec<(PlayerId, ObjId, u32)>,
    /// Tapped tokens to create once discovering is finished: (player, definition, how many).
    pub after_discover: Vec<(PlayerId, usize, u32)>,
    /// Before `DrawAndReveal`'s draw: the player, their hand and the top card of their library.
    pub drawing: Option<(PlayerId, Vec<ObjId>, Option<ObjId>)>,
}

impl Game {
    pub(super) fn w4fe_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w4fe.on |= f.lp_pb.w4c_fromexile != W4cFromexileExt::default()
                || f.triggers.iter().any(|t| matches!(t.when, When::W4cFromexile(_)))
                || f.activated.iter().any(|a| a.w4c_fromexile_process);
        }
    }

    // ---- records ----

    /// The mana value of a card or permanent (not a spell).
    fn w4fe_mv(&self, id: ObjId) -> u32 {
        if self.obj(id).eternalized {
            return 0; // no mana cost
        }
        self.def_of(id).cost.mana_value()
    }

    /// The object the ability's source was: a planeswalker that paid its last loyalty has left.
    fn w4fe_source(&self, item: &StackItem) -> (ObjId, u32) {
        let src = item.source;
        let as_tibalt = self.w4fe.emblems.iter().rev().find(|e| e.1 == src).map(|e| e.2);
        let now = self.obj(src).zcc;
        let left = matches!(item.kind, StackKind::Loyalty(_)) && self.obj(src).zone != Zone::Battlefield;
        let zcc = as_tibalt.filter(|_| left).or(item.source_zcc);
        (src, zcc.unwrap_or(now))
    }

    /// Whether that object is still on the battlefield.
    fn w4fe_there(&self, (src, zcc): (ObjId, u32)) -> bool {
        self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == zcc
    }

    fn w4fe_record(&mut self, (src, zcc): (ObjId, u32), card: ObjId) {
        if self.obj(card).zone == Zone::Exile && !self.is_token(card) {
            let z = self.obj(card).zcc;
            self.w4fe.exiled.push((src, zcc, card, z));
        }
    }

    /// The cards exiled with that object that are still in exile.
    fn w4fe_exiled_with(&self, src: (ObjId, u32)) -> Vec<ObjId> {
        self.w4fe
            .exiled
            .iter()
            .filter(|e| (e.0, e.1) == src)
            .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
            .collect()
    }

    /// These cards, in a hand, are revealed to every player.
    fn w4fe_reveal(&mut self, cards: &[ObjId]) {
        let still = self.w4fe_revealed();
        self.w4fe.revealed.retain(|e| still.contains(&e.0));
        for &c in cards.iter().filter(|&c| !still.contains(c)) {
            let zcc = self.obj(c).zcc;
            self.w4fe.revealed.push((c, zcc));
        }
    }

    /// The cards still in the hand they were revealed in: a guess at what's hidden leaves them as they
    /// are (`Game::determinize`).
    pub fn w4fe_revealed(&self) -> Vec<ObjId> {
        let there = |&&(c, zcc): &&(ObjId, u32)| {
            let o = self.obj(c);
            (o.zone, o.zcc) == (Zone::Hand, zcc)
        };
        self.w4fe.revealed.iter().filter(there).map(|e| e.0).collect()
    }

    /// Exiles the top card of `q`'s library, if it goes there.
    fn w4fe_exile_top(&mut self, q: PlayerId) -> Option<ObjId> {
        let c = *self.players[q].library.last()?;
        self.move_to(c, Zone::Exile);
        (self.obj(c).zone == Zone::Exile).then_some(c)
    }

    /// `Condition::W4cFromexile`.
    pub(super) fn w4fe_condition(&self, c: W4cFromexileIf, p: PlayerId, source: ObjId) -> bool {
        match c {
            W4cFromexileIf::ExiledWithAtLeast(n) => {
                let src = (source, self.obj(source).zcc);
                let have = self.w4fe.exiled.iter().filter(|e| (e.0, e.1) == src).count();
                have >= n as usize
            }
            W4cFromexileIf::Coven => self.g9_coven(p),
        }
    }

    // ---- face-down cards ----

    /// Whether the exiled card is face down, a foretold one included (CR 406.3, 702.143a).
    fn w4fe_face_down(&self, c: ObjId) -> bool {
        let zcc = self.obj(c).zcc;
        self.exiled_face_down(c) || self.foretold.contains(&(c, zcc))
    }

    fn w4fe_pile(&self, c: ObjId) -> (PlayerId, Option<u32>) {
        let o = self.obj(c);
        let when = self.w4fe.piles.iter().find(|e| (e.0, e.1) == (c, o.zcc));
        (o.owner, when.map(|e| e.2))
    }

    /// The cards `p`'s opponents own in exile that `p` can choose now: each face-up one, and one card for
    /// each face-down pile, without those in `chosen`.
    fn w4fe_processable(&self, p: PlayerId, chosen: &[ObjId]) -> Vec<ObjId> {
        let mut piles = Vec::new();
        let mut v = Vec::new();
        for &c in &self.exile {
            let q = self.obj(c).owner;
            if q == p || self.has_left(q) || chosen.contains(&c) || self.is_token(c) {
                continue;
            }
            if self.w4fe_face_down(c) {
                let pile = self.w4fe_pile(c);
                if piles.contains(&pile) {
                    continue;
                }
                piles.push(pile);
            }
            v.push(c);
        }
        v
    }

    /// How many cards `p`'s opponents own in exile.
    fn w4fe_processable_count(&self, p: PlayerId) -> usize {
        let theirs = |&&c: &&ObjId| {
            let q = self.obj(c).owner;
            q != p && !self.has_left(q) && !self.is_token(c)
        };
        self.exile.iter().filter(theirs).count()
    }

    /// The card that choosing `c` chooses: a random one of its pile if it's face down.
    fn w4fe_of_pile(&mut self, c: ObjId, chosen: &[ObjId]) -> ObjId {
        if !self.w4fe_face_down(c) {
            return c;
        }
        let pile = self.w4fe_pile(c);
        let all: Vec<ObjId> = self
            .exile
            .iter()
            .copied()
            .filter(|&x| !chosen.contains(&x) && self.w4fe_face_down(x) && self.w4fe_pile(x) == pile)
            .collect();
        all[self.rng.below(all.len())]
    }

    /// The cards that can pay "Put a card an opponent owns from exile into that player's graveyard".
    pub(super) fn w4fe_process_costs(&self, p: PlayerId) -> Vec<ObjId> {
        self.w4fe_processable(p, &[])
    }

    /// Pays that cost with `c`.
    pub(super) fn w4fe_process(&mut self, c: ObjId) {
        let c = self.w4fe_of_pile(c, &[]);
        self.move_to(c, Zone::Graveyard);
    }

    // ---- targets and combat ----

    /// `Filter::w4c_fromexile`, for `FaceUpExiledOfThatPlayer`, before the player is looked at.
    pub(super) fn w4fe_target_ok(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Exile && !self.is_token(id) && !self.w4fe_face_down(id)
    }

    /// `Filter::w4c_fromexile`, what depends on the ability; called only for a value other than `Any`.
    pub(super) fn w4fe_slot_ok(&self, item: &StackItem, f: &Filter, id: ObjId) -> bool {
        match f.w4c_fromexile {
            W4cFromexileTargets::Any => true,
            W4cFromexileTargets::FaceUpExiledOfThatPlayer => self.obj(id).owner == self.that_player(item),
            W4cFromexileTargets::PowerAtMostExtras => item.extra.is_some_and(|a| {
                let o = self.obj(a);
                let there = o.zone == Zone::Battlefield && o.zcc as i32 == item.amount;
                self.power(id) <= if there { self.power(a) } else { o.last_power }
            }),
        }
    }

    /// Whether this lane keeps `blocker` from blocking `attacker`.
    pub(super) fn w4fe_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let limit = self
            .def_of(attacker)
            .lp_pb
            .w4c_fromexile
            .no_blockers_with_power_at_least;
        limit.is_some_and(|n| self.power(blocker) >= n) && !self.lost_abilities(attacker)
    }

    /// Creature `a` dealt `amount` combat damage to a player.
    pub(super) fn w4fe_hit(&mut self, a: ObjId, amount: i32) {
        const WHEN: When = When::W4cFromexile(W4cFromexileWhen::YourVehicleDamagesPlayer);
        if !self.has_subtype(a, "Vehicle") {
            return;
        }
        let before = self.triggered.len();
        self.fire(self.obj(a).controller, WHEN, None);
        let about = (self.n_players() > 2).then(|| self.defending_player(a));
        for t in &mut self.triggered[before..] {
            (t.amount, t.about) = (amount, about);
        }
    }

    // ---- power ----

    /// Drach'Nyen: +X/+0, X the total power of the cards exiled with it.
    pub(super) fn w4fe_power_bonus(&self, id: ObjId) -> i32 {
        let host = Some((id, self.obj(id).zcc));
        self.battlefield
            .iter()
            .filter(|&&x| self.obj(x).attached_to == host)
            .filter(|&&x| self.def_of(x).lp_pb.w4c_fromexile.equipped_gets_exiled_power)
            .filter(|&&x| !self.lost_abilities(x))
            .flat_map(|&x| self.w4fe_exiled_with((x, self.obj(x).zcc)))
            .map(|c| self.base_pt(c).0)
            .sum()
    }

    /// Bell Borca's power and toughness (CR 604.3).
    pub(super) fn w4fe_cda(&self, id: ObjId) -> Option<(i32, i32)> {
        let d = self.def_of(id);
        let o = self.obj(id);
        if !d.lp_pb.w4c_fromexile.power_is_greatest_exiled_mv
            || o.copy_base_pt.is_some()
            || self.lost_abilities(id)
        {
            return None;
        }
        let of = |n: &&W4cFromexileNote| n.noter == (id, o.zcc) && n.turn == self.turn;
        let greatest = self
            .w4fe
            .notes
            .iter()
            .filter(of)
            .map(|n| self.w4fe_noted(n))
            .max();
        Some((greatest.unwrap_or(0) as i32, d.toughness))
    }

    fn w4fe_noted(&self, n: &W4cFromexileNote) -> u32 {
        n.mana_value.unwrap_or_else(|| {
            let (c, zcc) = n.card;
            if self.obj(c).zcc == zcc && self.w4fe_face_down(c) {
                0 // no characteristics (CR 406.3)
            } else {
                self.w4fe_mv(c)
            }
        })
    }

    // ---- events ----

    /// A player is about to get priority.
    pub(super) fn w4fe_before_priority(&mut self) {
        self.w4fe.clock += 1;
        for i in 0..self.w4fe.notes.len() {
            let n = self.w4fe.notes[i];
            self.w4fe.notes[i].mana_value = Some(self.w4fe_noted(&n));
        }
        if self.free_casts.is_empty() {
            for (p, def, n) in std::mem::take(&mut self.w4fe.after_discover) {
                let item = Game::casting(ObjId(0), p);
                let n = n.min(255) as u8;
                self.run_effect(&item, &[], Effect::CreateTokensTapped { def, n });
            }
        }
    }

    /// Object `id` moved.
    pub(super) fn w4fe_moved(&mut self, id: ObjId, from: Zone, to: Zone) {
        let (zone, zcc) = (self.obj(id).zone, self.obj(id).zcc);
        if to == Zone::Exile && zone == Zone::Exile && !self.is_token(id) {
            let clock = self.w4fe.clock;
            self.w4fe.piles.retain(|e| e.0 != id);
            self.w4fe.piles.push((id, zcc, clock));
            let turn = self.turn;
            let noters: Vec<(ObjId, u32)> = self
                .battlefield
                .iter()
                .filter(|&&x| self.def_of(x).lp_pb.w4c_fromexile.power_is_greatest_exiled_mv)
                .filter(|&&x| !self.lost_abilities(x))
                .map(|&x| (x, self.obj(x).zcc))
                .collect();
            self.w4fe.notes.retain(|n| n.turn == turn);
            self.w4fe
                .notes
                .extend(noters.into_iter().map(|noter| W4cFromexileNote {
                    noter,
                    turn,
                    card: (id, zcc),
                    mana_value: None,
                }));
        }
        if from == Zone::Battlefield && to == Zone::Graveyard && self.types_of(id).creature {
            self.w4fe_creature_died(id);
        }
        if from == Zone::Battlefield && to != Zone::Battlefield {
            let was = (id, zcc - 1);
            let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4fe.watches)
                .into_iter()
                .partition(|w| w.creature == was);
            self.w4fe.watches = keep;
            for w in gone {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(w.trigger),
                    amount: w.card.1 as i32,
                    ..Game::casting(w.card.0, w.player)
                });
            }
        }
        if to == Zone::Battlefield && from != Zone::Battlefield && zone == Zone::Battlefield {
            let p = self.obj(id).controller;
            if self.def_of(id).lp_pb.w4c_fromexile.play_exiled_emblem {
                self.w4fe.emblems.push((p, id, zcc));
            }
            if self.types_of(id).land {
                self.w4fe_land_entered(p);
            }
        }
    }

    /// Creature `id` was put into its owner's graveyard from the battlefield, a token too.
    fn w4fe_creature_died(&mut self, id: ObjId) {
        let (owner, zcc, tough) = {
            let o = self.obj(id);
            (o.owner, o.zcc, o.last_toughness)
        };
        for x in self.permanents(owner).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                let when = self.def_of(x).triggers[n].when;
                if let When::W4cFromexile(W4cFromexileWhen::ToughCreatureIntoYourGraveyard(least)) = when {
                    if tough >= least {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(id),
                            amount: zcc as i32,
                            ..Game::casting(x, owner)
                        });
                    }
                }
            }
        }
    }

    /// A land entered under `p`'s control: Cosima's trigger, controlled by its owner (CR 109.5).
    fn w4fe_land_entered(&mut self, p: PlayerId) {
        const WHEN: When = When::W4cFromexile(W4cFromexileWhen::YourLandEntersWhileOnVoyage);
        let objects = &self.objects;
        self.w4fe.voyages.retain(|v| {
            let o = &objects[v.0 .0 as usize];
            o.zone == Zone::Exile && o.zcc == v.1
        });
        for (c, zcc, _) in self.w4fe.voyages.clone() {
            if self.obj(c).owner != p {
                continue;
            }
            if let Some(n) = self.def_of(c).triggers.iter().position(|t| t.when == WHEN) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount: zcc as i32,
                    ..Game::casting(c, p)
                });
            }
        }
    }

    // ---- choices ----

    fn w4fe_ask(&mut self, source: ObjId, player: PlayerId, pick: W4cFromexilePick) {
        let ask = pick.ask;
        self.w4fe.pick = Some(pick);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cFromexilePick(ask),
            },
        );
    }

    /// `LpPbWhy::W4cFromexilePick`'s answers.
    pub(super) fn w4fe_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4fe.pick.as_ref() else {
            return vec![Action::No];
        };
        if k.ask == W4cFromexileAsk::VoyageCounter {
            return vec![Action::Yes, Action::No];
        }
        let may_stop = match k.ask {
            W4cFromexileAsk::ExileYours => true,
            W4cFromexileAsk::Process => k.chosen.is_empty(),
            _ => false,
        };
        k.options
            .iter()
            .filter(|x| !k.chosen.contains(x))
            .map(|&x| Action::Pick(x))
            .chain(k.players.iter().map(|&q| Action::ChoosePlayer(q)))
            .chain(may_stop.then_some(Action::No))
            .collect()
    }

    pub(super) fn w4fe_decide(&mut self, source: ObjId, player: PlayerId, a: Action) {
        let Some(mut k) = self.w4fe.pick.take() else {
            return;
        };
        match (k.ask, a) {
            (W4cFromexileAsk::SacrificeAttacker, Action::Pick(c)) => {
                self.w4fe_sacrifice_for_tokens(player, c, k.def);
            }
            (W4cFromexileAsk::AmassOnto, Action::Pick(c)) => self.w4fe_amassed(&k, c),
            (W4cFromexileAsk::ReturnToBattlefield, Action::Pick(c)) => {
                k.chosen.push(c);
                if k.chosen.len() < k.n.min(k.options.len()) {
                    self.w4fe_ask(source, player, k);
                } else {
                    self.w4fe_return_chosen(k);
                }
            }
            (W4cFromexileAsk::AuraHost, Action::Pick(host)) => {
                let zcc = self.obj(host).zcc;
                k.hosts.push((source, Chosen::Object(host, zcc)));
                self.w4fe_next_aura(k);
            }
            (W4cFromexileAsk::AuraHost, Action::ChoosePlayer(q)) => {
                k.hosts.push((source, Chosen::Player(q)));
                self.w4fe_next_aura(k);
            }
            (W4cFromexileAsk::BottomOrder, Action::Pick(c)) => {
                self.w4fe_to_bottom(c);
                k.bottom.retain(|&x| x != c);
                self.w4fe_next_bottom(k);
            }
            (W4cFromexileAsk::ExileYours, Action::Pick(c)) => {
                k.chosen.push(c);
                if k.chosen.len() < k.options.len() {
                    self.w4fe_ask(source, player, k);
                } else {
                    self.w4fe_exile_until_leaves(&k);
                }
            }
            (W4cFromexileAsk::ExileYours, _) => self.w4fe_exile_until_leaves(&k),
            (W4cFromexileAsk::Process, Action::Pick(c)) => {
                let c = self.w4fe_of_pile(c, &k.chosen);
                k.chosen.push(c);
                if k.chosen.len() < k.n {
                    k.options = self.w4fe_processable(k.you, &k.chosen);
                    self.w4fe_ask(source, player, k);
                } else {
                    for c in k.chosen {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
            }
            (W4cFromexileAsk::Process, _) => self.w4fe_stop(),
            (W4cFromexileAsk::VoyageCounter, a) => {
                let entry = self
                    .w4fe
                    .voyages
                    .iter()
                    .position(|v| (v.0, v.1) == (source, k.zcc));
                match entry {
                    Some(i) if a == Action::Yes => self.w4fe.voyages[i].2 += 1,
                    Some(i) => {
                        let (c, zcc, n) = self.w4fe.voyages.remove(i);
                        self.w4fe_end_voyage(c, zcc, n);
                    }
                    None => {}
                }
            }
            (W4cFromexileAsk::ExileFromHand, Action::Pick(c)) => {
                k.chosen.push(c);
                self.w4fe_next_hand(k);
            }
            (W4cFromexileAsk::BecomeCopyOf, Action::Pick(c)) => {
                self.w4fe_become(k.you, (k.source, k.zcc), c);
            }
            _ => {}
        }
    }

    /// Players have just left the game (CR 800.4a): nothing is created for them any more, nothing they
    /// were promised triggers (CR 800.4d), and the choice in progress goes on without what left with
    /// them.
    pub(super) fn w4fe_players_left(&mut self) {
        let mut waiting = std::mem::take(&mut self.w4fe.after_discover);
        waiting.retain(|e| !self.has_left(e.0));
        self.w4fe.after_discover = waiting;
        let mut watches = std::mem::take(&mut self.w4fe.watches);
        watches.retain(|w| !self.has_left(w.player));
        self.w4fe.watches = watches;
        let Some(mut k) = self.w4fe.pick.take() else {
            return;
        };
        let from = match k.ask {
            W4cFromexileAsk::ExileFromHand => Zone::Hand,
            W4cFromexileAsk::ReturnToBattlefield
            | W4cFromexileAsk::BottomOrder
            | W4cFromexileAsk::Process
            | W4cFromexileAsk::VoyageCounter
            | W4cFromexileAsk::BecomeCopyOf => Zone::Exile,
            W4cFromexileAsk::SacrificeAttacker
            | W4cFromexileAsk::AmassOnto
            | W4cFromexileAsk::AuraHost
            | W4cFromexileAsk::ExileYours => Zone::Battlefield,
        };
        k.options.retain(|&c| self.obj(c).zone == from);
        k.chosen.retain(|&c| self.obj(c).zone == from);
        for cards in [&mut k.cards, &mut k.enter, &mut k.bottom] {
            cards.retain(|&c| self.obj(c).zone == Zone::Exile);
        }
        k.hosts.retain(|h| self.obj(h.0).zone == Zone::Exile);
        k.seats.retain(|&q| !self.has_left(q));
        k.players.retain(|&q| !self.has_left(q));
        self.w4fe.pick = Some(k);
    }

    /// After that: whether the lane's question is over, the player asked gone or nothing left to choose
    /// from. If so, the effect has gone on to its next question or its next step.
    pub(super) fn w4fe_question_over(&mut self) -> bool {
        let Some(&Decision::LpPbAsk {
            source,
            player,
            why: LpPbWhy::W4cFromexilePick(_),
        }) = self.decision.as_ref()
        else {
            return false;
        };
        let Some(k) = self.w4fe.pick.as_ref() else {
            return false;
        };
        let gone = self.has_left(player);
        let over = match k.ask {
            W4cFromexileAsk::ReturnToBattlefield => k.chosen.len() >= k.n.min(k.options.len()),
            W4cFromexileAsk::Process => self.w4fe_processable_count(k.you) < k.n,
            W4cFromexileAsk::ExileYours | W4cFromexileAsk::VoyageCounter => false,
            _ => k.options.is_empty() && k.players.is_empty(),
        };
        if !gone && !over {
            return false;
        }
        self.decision = None;
        let Some(mut k) = self.w4fe.pick.take() else {
            return true;
        };
        match k.ask {
            W4cFromexileAsk::AuraHost => {
                if !gone {
                    k.cards.insert(0, source); // it looks again for something to enchant
                }
                self.w4fe_next_aura(k);
            }
            W4cFromexileAsk::BottomOrder => self.w4fe_next_bottom(k),
            W4cFromexileAsk::Process => self.w4fe_stop(),
            W4cFromexileAsk::ReturnToBattlefield if !gone => self.w4fe_return_chosen(k),
            W4cFromexileAsk::ExileFromHand if !gone => self.w4fe_next_hand(k),
            _ => {}
        }
        true
    }

    /// "If you do": they didn't, so the rest doesn't happen.
    fn w4fe_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    /// `e` is the next thing the resolving spell or ability does.
    fn w4fe_next(&mut self, e: Effect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(e);
        }
    }

    fn w4fe_sacrifice_for_tokens(&mut self, q: PlayerId, c: ObjId, def: usize) {
        let n = self.toughness(c).clamp(0, 255) as u8;
        self.move_to(c, Zone::Graveyard);
        self.sacrificed(c, q);
        if n > 0 {
            let who = Who::You;
            self.w4fe_next(Effect::CreateToken { who, def, n });
        }
    }

    fn w4fe_amassed(&mut self, k: &W4cFromexilePick, army: ObjId) {
        self.add_counters(army, k.n as i32);
        if !self.has_subtype(army, k.subtype) {
            self.obj_mut(army).extra_subtypes.push(k.subtype);
        }
        let zcc = self.obj(army).zcc;
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(k.def),
            extra: Some(army),
            amount: zcc as i32,
            ..Game::casting(k.source, k.you)
        });
    }

    // Vault 13: the Auras' hosts, then the two cards enter together, then the rest go away.

    fn w4fe_return_chosen(&mut self, mut k: W4cFromexilePick) {
        let all = std::mem::take(&mut k.options);
        self.links
            .retain(|&(s, z, c)| (s, z) != (k.source, k.zcc) || !all.contains(&c));
        let chosen = std::mem::take(&mut k.chosen);
        k.bottom = all.into_iter().filter(|c| !chosen.contains(c)).collect();
        (k.cards, k.enter) = chosen.into_iter().partition(|&c| self.def_of(c).aura);
        self.w4fe_next_aura(k);
    }

    fn w4fe_next_aura(&mut self, mut k: W4cFromexilePick) {
        while !k.cards.is_empty() {
            let aura = k.cards.remove(0);
            k.options = self.lpt_aura_hosts(aura, false);
            k.players = self.w4fe_aura_players(aura);
            if !k.options.is_empty() || !k.players.is_empty() {
                k.ask = W4cFromexileAsk::AuraHost;
                let owner = self.obj(aura).owner;
                return self.w4fe_ask(aura, owner, k);
            }
            // It could enchant nothing: it stays in exile (CR 303.4g).
        }
        k.players.clear();
        let mut entered = Vec::new();
        for c in std::mem::take(&mut k.enter) {
            self.move_to(c, Zone::Battlefield);
            if self.obj(c).zone == Zone::Battlefield {
                entered.push(c);
            }
        }
        for (aura, host) in std::mem::take(&mut k.hosts) {
            let owner = self.obj(aura).owner;
            let there = match host {
                Chosen::Object(x, zcc) => self.put_aura_attached(aura, x, zcc, owner),
                Chosen::Player(q) => self.w4fe_aura_onto_player(aura, q),
            };
            if there {
                entered.push(aura);
            }
        }
        self.entered_together(&entered);
        self.w4fe_next_bottom(k);
    }

    /// The players the Aura card `aura` could enter attached to under its owner's control (CR 303.4f):
    /// as `Game::target_ok`, but it doesn't target, so hexproof doesn't matter.
    fn w4fe_aura_players(&self, aura: ObjId) -> Vec<PlayerId> {
        let (d, p) = (self.def_of(aura), self.obj(aura).owner);
        let Some(f) = d.spell.as_ref().and_then(|s| s.targets.first()).copied() else {
            return Vec::new();
        };
        if !d.aura || d.reanimating_aura || !f.players {
            return Vec::new();
        }
        self.seats()
            .filter(|&q| Game::controller_ok(f.controller, p, q))
            .filter(|&q| self.player_protected_until[q].is_none_or(|until| self.turn >= until))
            .filter(|&q| !(self.lppc.chaos_game && self.lpl_player_protected(q, p)))
            .filter(|&q| !(self.grpd.on && self.grpd_player_protected(q, p)))
            .collect()
    }

    /// `Game::put_aura_attached`, for a player.
    fn w4fe_aura_onto_player(&mut self, aura: ObjId, q: PlayerId) -> bool {
        if !self.w4fe_aura_players(aura).contains(&q) {
            return false;
        }
        let owner = self.obj(aura).owner;
        self.move_to_under(aura, owner);
        let there = self.obj(aura).zone == Zone::Battlefield;
        if there {
            self.obj_mut(aura).enchanted_player = Some(q);
        }
        there
    }

    /// Each owner orders their own cards (CR 401.4), in turn order.
    fn w4fe_next_bottom(&mut self, mut k: W4cFromexilePick) {
        for q in self.apnap() {
            k.options = k
                .bottom
                .iter()
                .copied()
                .filter(|&c| self.obj(c).owner == q)
                .collect();
            match k.options[..] {
                [] => {}
                [only] => self.w4fe_to_bottom(only),
                _ => {
                    k.ask = W4cFromexileAsk::BottomOrder;
                    return self.w4fe_ask(k.source, q, k);
                }
            }
            k.bottom.retain(|c| !k.options.contains(c));
        }
    }

    fn w4fe_to_bottom(&mut self, c: ObjId) {
        self.move_to(c, Zone::Library);
        let owner = self.obj(c).owner;
        let lib = &mut self.players[owner].library;
        if let Some(pos) = lib.iter().position(|&x| x == c) {
            let c = lib.remove(pos);
            lib.insert(0, c); // index 0 is the bottom
        }
    }

    /// Glorious Protector: `chosen`, until the source leaves (CR 610.3).
    fn w4fe_exile_until_leaves(&mut self, k: &W4cFromexilePick) {
        for &c in &k.chosen {
            self.move_to(c, Zone::Exile);
            self.links.push((k.source, k.zcc, c));
        }
    }

    fn w4fe_end_voyage(&mut self, c: ObjId, zcc: u32, n: i32) {
        if self.obj(c).zone != Zone::Exile || self.obj(c).zcc != zcc {
            return;
        }
        self.spell_enters_with_counters.retain(|e| e.0 != c);
        if n > 0 {
            self.spell_enters_with_counters.push((c, zcc + 1, n));
        }
        self.move_to(c, Zone::Battlefield);
        if n > 0 {
            let who = Who::You;
            let n = n.min(255) as u8;
            self.w4fe_next(Effect::Draw { who, n });
        }
    }

    /// Valki: the next opponent's hand, then every card chosen is exiled.
    fn w4fe_next_hand(&mut self, mut k: W4cFromexilePick) {
        while !k.seats.is_empty() {
            let q = k.seats.remove(0);
            k.options = self.players[q]
                .hand
                .iter()
                .copied()
                .filter(|&c| self.def_of(c).types.creature)
                .collect();
            match k.options[..] {
                [] => {}
                [only] => k.chosen.push(only),
                _ => return self.w4fe_ask(k.source, k.you, k),
            }
        }
        for c in k.chosen {
            self.move_to(c, Zone::Exile);
            if self.obj(c).zone == Zone::Exile {
                self.hand_links.push((k.source, k.zcc, c));
                self.w4fe_record((k.source, k.zcc), c);
            }
        }
    }

    fn w4fe_become(&mut self, p: PlayerId, (src, zcc): (ObjId, u32), c: ObjId) {
        if !self.w4fe_there((src, zcc)) {
            return;
        }
        let item = StackItem {
            targets: vec![Chosen::Object(c, self.obj(c).zcc)],
            source_zcc: Some(zcc),
            ..Game::casting(src, p)
        };
        let copy = crate::effect::W3cCEffect::Become {
            who: crate::effect::W3cObjs::Source,
            of: crate::effect::W3cObjs::Slot(0),
            rider: None,
            until: crate::effect::W3cUntil::ForGood,
        };
        self.run_effect(&item, &[true], Effect::LaneW3cC(copy));
    }

    /// Cards exiled with Tibalt: his emblem lets its owner play them (CR 114).
    fn w4fe_exiled_with_emblem(&mut self, src: (ObjId, u32), cards: &[ObjId]) {
        for &c in cards {
            self.w4fe_record(src, c);
        }
        let holders: Vec<PlayerId> = self
            .w4fe
            .emblems
            .iter()
            .filter(|e| (e.1, e.2) == src)
            .map(|e| e.0)
            .collect();
        let play = w3c_e::W3cEPlay::play(w3c_e::W3cEUntil::WhileExiled).mana(w3c_e::W3cEMana::AnyColor);
        for p in holders {
            self.w3ce_permit(p, cards, play);
        }
    }

    // ---- effects ----

    pub(super) fn w4fe_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFromexileEffect) {
        let (p, src) = (item.controller, item.source);
        let source = self.w4fe_source(item);
        let pick = |ask: W4cFromexileAsk, options: Vec<ObjId>| W4cFromexilePick {
            ask,
            you: p,
            source: src,
            zcc: source.1,
            options,
            players: Vec::new(),
            chosen: Vec::new(),
            cards: Vec::new(),
            seats: Vec::new(),
            hosts: Vec::new(),
            enter: Vec::new(),
            bottom: Vec::new(),
            n: 0,
            def: 0,
            subtype: "",
        };
        match e {
            W4cFromexileEffect::DiscoverThenTokens { n, def } => {
                let before = self.free_casts.len();
                self.run_effect(item, legal, Effect::Discover(n));
                if let Some(&c) = self.free_casts.get(before) {
                    let mv = self.w4fe_mv(c);
                    if mv < n {
                        self.w4fe.after_discover.push((p, def, n - mv));
                    }
                }
            }
            W4cFromexileEffect::ExileControllerIncubates { slot, def } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let (q, n) = (self.obj(id).controller, self.w4fe_mv(id) as i32);
                    self.move_to(id, Zone::Exile);
                    let theirs = StackItem {
                        controller: q,
                        ..item.clone()
                    };
                    let incubate = crate::effect::LpPaEffect::IncubateN { def, n };
                    self.run_effect(&theirs, legal, Effect::LaneLpPa(incubate));
                }
            }
            W4cFromexileEffect::SacrificesAttackerForTokens { slot, def } => {
                let Some(&q) = self.players_for(item, legal, Who::TargetPlayer(slot)).first() else {
                    return;
                };
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let options: Vec<ObjId> = attackers
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == q)
                    .filter(|&c| self.types_of(c).creature && !self.cant_be_sacrificed(c))
                    .collect();
                match options[..] {
                    [] => {}
                    [only] => self.w4fe_sacrifice_for_tokens(q, only, def),
                    _ => {
                        let mut k = pick(W4cFromexileAsk::SacrificeAttacker, options);
                        k.def = def;
                        self.w4fe_ask(src, q, k);
                    }
                }
            }
            W4cFromexileEffect::ExileTopMayPlay { then } => {
                if let Some(c) = self.w4fe_exile_top(p) {
                    let play = w3c_e::W3cEPlay::play(w3c_e::W3cEUntil::EndOfTurn);
                    self.w3ce_permit(p, &[c], play);
                    if let Some(n) = then {
                        let amount = self.w4fe_mv(c) as i32;
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            amount,
                            ..Game::casting(src, p)
                        });
                    }
                }
            }
            W4cFromexileEffect::PumpPowerByAmount(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(id).zcc;
                    self.until_eot.push(Modifier {
                        obj: id,
                        zcc,
                        power: item.amount,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cFromexileEffect::ExileTopOfThatPlayersGainCast => {
                let q = self.that_player(item);
                if let Some(c) = self.w4fe_exile_top(q) {
                    let n = self.w4fe_mv(c) as i32;
                    if n > 0 {
                        self.gain_life(p, n);
                    }
                    let play =
                        w3c_e::W3cEPlay::cast(w3c_e::W3cEUntil::EndOfTurn).mana(w3c_e::W3cEMana::AnyColor);
                    self.w3ce_permit(p, &[c], play);
                }
            }
            W4cFromexileEffect::ReturnThenDamage { card, to } => {
                let Some(c) = Game::slot_object(item, legal, card) else {
                    return;
                };
                self.move_to(c, Zone::Hand);
                let n = self.w4fe_mv(c) as i32;
                if self.obj(c).zone != Zone::Hand || self.def_of(c).types.land || n == 0 {
                    return;
                }
                if legal.get(to as usize) == Some(&true) {
                    let target = match item.targets[to as usize] {
                        Chosen::Player(q) => Target::Player(q),
                        Chosen::Object(x, _) => Target::Object(x),
                    };
                    self.deal_damage(src, target, n);
                }
            }
            W4cFromexileEffect::DrawAndReveal => {
                let hand = self.players[p].hand.clone();
                let top = self.players[p].library.last().copied();
                self.w4fe.drawing = Some((p, hand, top));
                self.draw(p);
            }
            W4cFromexileEffect::LoseLoyaltyByRevealed => {
                // Only the card drawn as such is revealed, not what a replaced draw gives (CR 614.11b).
                let Some((q, before, top)) = self.w4fe.drawing.take() else {
                    return;
                };
                let hand = &self.players[q].hand;
                let new: Vec<ObjId> = hand.iter().copied().filter(|c| !before.contains(c)).collect();
                if new.len() != 1 || Some(new[0]) != top {
                    return;
                }
                self.w4fe_reveal(&new);
                if self.w4fe_there(source) {
                    let n = self.w4fe_mv(new[0]) as i32;
                    let o = self.obj_mut(src);
                    o.loyalty = (o.loyalty - n).max(0);
                }
            }
            W4cFromexileEffect::AmassToken { def } => {
                if !self.creatures(p).any(|c| self.has_subtype(c, "Army")) {
                    self.create_token(p, def);
                }
            }
            W4cFromexileEffect::AmassCounters { n, subtype, then } => {
                let armies: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| self.has_subtype(c, "Army"))
                    .collect();
                let mut k = pick(W4cFromexileAsk::AmassOnto, armies);
                (k.n, k.def, k.subtype) = (n as usize, then, subtype);
                match k.options[..] {
                    [] => {} // no amassed Army for the trigger's target to be measured by
                    [only] => self.w4fe_amassed(&k, only),
                    _ => self.w4fe_ask(src, p, k),
                }
            }
            W4cFromexileEffect::ExileWithSource(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    self.move_to(id, Zone::Exile);
                    self.w4fe_exiled_with_emblem(source, &[id]);
                }
            }
            W4cFromexileEffect::ExileExtraWithSource => {
                if let Some(c) = item.extra {
                    if self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount {
                        self.move_to(c, Zone::Exile);
                        self.w4fe_record(source, c);
                    }
                }
            }
            W4cFromexileEffect::SacrificeReturnExiled => {
                if !self.w4fe_there(source) || self.obj(src).controller != p || self.cant_be_sacrificed(src) {
                    return;
                }
                self.move_to(src, Zone::Graveyard);
                self.sacrificed(src, p);
                let cards = self.w4fe_exiled_with(source);
                for &c in &cards {
                    self.move_to(c, Zone::Battlefield);
                }
                self.entered_together(&cards);
            }
            W4cFromexileEffect::ExileWithSourceUntilItLeaves(slot) => {
                if !self.w4fe_there(source) {
                    return; // CR 610.3c
                }
                self.run_effect(item, legal, Effect::ExileUntilSourceLeaves(slot));
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w4fe_record(source, c); // if that's where it went
                }
            }
            W4cFromexileEffect::ReturnSomeRestToBottom(n) => {
                let cards = self.w4fe_exiled_with(source);
                let mut k = pick(W4cFromexileAsk::ReturnToBattlefield, cards);
                k.n = n as usize;
                if k.options.len() > k.n {
                    self.w4fe_ask(src, p, k);
                } else {
                    k.chosen = k.options.clone();
                    self.w4fe_return_chosen(k);
                }
            }
            W4cFromexileEffect::ExileUntilSlotLeaves { slot, until } => {
                let of = |n: u8| Game::slot_object(item, legal, n);
                if let (Some(c), Some(e)) = (of(slot), of(until)) {
                    let zcc = self.obj(e).zcc;
                    self.move_to(c, Zone::Exile);
                    self.links.push((e, zcc, c));
                }
            }
            W4cFromexileEffect::ExileSelfUntilSlotLeaves { slot, then } => {
                let Some(creature) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(src).zone != Zone::Graveyard || self.obj(src).zcc != source.1 {
                    return;
                }
                self.move_to(src, Zone::Exile);
                if self.obj(src).zone == Zone::Exile {
                    self.w4fe.watches.push(W4cFromexileWatch {
                        creature: (creature, self.obj(creature).zcc),
                        card: (src, self.obj(src).zcc),
                        player: p,
                        trigger: then,
                    });
                }
            }
            W4cFromexileEffect::ReturnSelfFromExile => {
                if self.obj(src).zone == Zone::Exile && self.obj(src).zcc as i32 == item.amount {
                    self.move_to(src, Zone::Battlefield);
                }
            }
            W4cFromexileEffect::MayExileYoursUntilLeaves { not_subtype } => {
                if !self.w4fe_there(source) {
                    return; // CR 610.3c
                }
                let options: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| !self.has_subtype(c, not_subtype))
                    .collect();
                if !options.is_empty() {
                    self.w4fe_ask(src, p, pick(W4cFromexileAsk::ExileYours, options));
                }
            }
            W4cFromexileEffect::ExileTopFaceDownPerOpponent => {
                for _ in 0..self.opponents(p).count() {
                    let Some(c) = self.w4fe_exile_top(p) else {
                        continue;
                    };
                    self.w4bugs_exiled_face_down(c, None, None);
                    self.w4fe_record(source, c);
                }
            }
            W4cFromexileEffect::ReturnExiledToHand => {
                let cards = self.w4fe_exiled_with(source);
                if !cards.is_empty() {
                    let c = cards[self.rng.below(cards.len())];
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cFromexileEffect::MayProcess(n) => {
                if self.w4fe_processable_count(p) < n as usize {
                    return self.w4fe_stop();
                }
                let mut k = pick(W4cFromexileAsk::Process, self.w4fe_processable(p, &[]));
                k.n = n as usize;
                self.w4fe_ask(src, p, k);
            }
            W4cFromexileEffect::BottomThenGain { slot, life } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w4fe_to_bottom(c);
                    if self.obj(c).zone == Zone::Library {
                        self.gain_life(p, life);
                    }
                }
            }
            W4cFromexileEffect::ExileSelfOnVoyage => {
                if self.w4fe_there(source) {
                    self.move_to(src, Zone::Exile);
                    if self.obj(src).zone == Zone::Exile && !self.is_token(src) {
                        let zcc = self.obj(src).zcc;
                        self.w4fe.voyages.push((src, zcc, 0));
                    }
                }
            }
            W4cFromexileEffect::VoyageCounterOrReturn => {
                let zcc = self.obj(src).zcc;
                if self.obj(src).zone == Zone::Exile && zcc as i32 == item.amount {
                    let mut k = pick(W4cFromexileAsk::VoyageCounter, Vec::new());
                    k.zcc = zcc;
                    self.w4fe_ask(src, p, k);
                }
            }
            W4cFromexileEffect::ExileTopAmountPlayLands => {
                let q = self.that_player(item);
                let mut cards = Vec::new();
                for _ in 0..item.amount.max(0) {
                    if self.players[q].library.is_empty() {
                        break;
                    }
                    cards.extend(self.w4fe_exile_top(q));
                }
                let play = w3c_e::W3cEPlay::play(w3c_e::W3cEUntil::WhileExiled).only(w3c_e::W3cECards::Land);
                self.w3ce_permit(p, &cards, play);
            }
            W4cFromexileEffect::ExileFromEachHandUntilLeaves => {
                let foes: Vec<PlayerId> = self.opponents(p).collect();
                for &q in &foes {
                    let hand = self.players[q].hand.clone();
                    self.w4fe_reveal(&hand);
                }
                // The hands are revealed even if there's nothing to exile until (CR 610.3c).
                if self.w4fe_there(source) {
                    let mut k = pick(W4cFromexileAsk::ExileFromHand, Vec::new());
                    k.seats = self.apnap().into_iter().filter(|q| foes.contains(q)).collect();
                    self.w4fe_next_hand(k);
                }
            }
            W4cFromexileEffect::BecomeExiledWithMvX => {
                let cards: Vec<ObjId> = self
                    .w4fe_exiled_with(source)
                    .into_iter()
                    .filter(|&c| self.def_of(c).types.creature && self.w4fe_mv(c) == u32::from(item.x))
                    .collect();
                match cards[..] {
                    [] => {}
                    [only] => self.w4fe_become(p, source, only),
                    _ if self.w4fe_there(source) => {
                        self.w4fe_ask(src, p, pick(W4cFromexileAsk::BecomeCopyOf, cards));
                    }
                    _ => {}
                }
            }
            W4cFromexileEffect::ExileEachTop => {
                let tops: Vec<ObjId> = self
                    .apnap()
                    .into_iter()
                    .filter_map(|q| self.players[q].library.last().copied())
                    .collect();
                for &c in &tops {
                    self.move_to(c, Zone::Exile);
                }
                self.w4fe_exiled_with_emblem(source, &tops);
            }
            W4cFromexileEffect::ExileAllGraveyards => {
                let all: Vec<ObjId> = self
                    .seats()
                    .flat_map(|q| self.players[q].graveyard.clone())
                    .collect();
                for &c in &all {
                    self.move_to(c, Zone::Exile);
                }
                self.w4fe_exiled_with_emblem(source, &all);
            }
        }
    }
}
