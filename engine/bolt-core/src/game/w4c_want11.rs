//! Push 4 core, lane want11: triggers on lands tapped for mana, on a creature's combat damage to a
//! creature, on creatures dealing you combat damage, on a legend's death and on opponents' creatures
//! dying (once each turn); a bestow cost with {X}; web-slinging printed on the card; convoke for
//! noncreature spells cast from exile; a tax on opponents' spells during your turn; an Aura that
//! makes an artifact creature and keeps it face down; and the one-shot effects of
//! [`W4cWant11Effect`].
//!
//! Every question is `Decision::LpPbAsk` with `LpPbWhy::W4cWant11Pick`. Every hook is behind
//! [`W4cWant11State::on`] (set by the first object that's one of this lane's cards) or looks at
//! [`W4cWant11Ext`], so a game without these cards runs as before.

use super::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use super::w3c_e::{W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPlay, W3cEPool, W3cEThen, W3cEUntil};
use super::*;

/// The zone-change count that links a card to a source for one `W3cEEffect` only: no object has it.
const LINK: u32 = u32::MAX;

/// Lane want11's effects ([`Effect::LaneW4cWant11`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant11Effect {
    /// "Each player mills cards equal to your Ring-bearer's power" (none: no cards).
    EachMillsRingBearerPower,
    /// "Destroy all nonlegendary creatures."
    DestroyNonlegendaryCreatures,
    /// "Exile the top two cards of your library, then choose one of them. You may play that card this
    /// turn."
    ExileTwoPlayOne,
    /// "It deals X damage to each creature", X as the source was cast (`W4cWant11Ext::remembers_x`).
    XDamageToEachCreature,
    /// "Look at that many cards from the top of your library. You may exile a nonland card from among
    /// them. Put the rest on the bottom of your library in a random order."
    LookExileNonland,
    /// "You may cast the exiled card without paying its mana cost", after `LookExileNonland`.
    CastLookedAtFree,
    /// "Put them into their owner's graveyard, then this enchantment deals that much damage to each
    /// opponent": the cards exiled with the source.
    ExiledWithThisBurn,
    /// Destroy the permanent in the slot. "Its controller reveals cards from the top of their library
    /// until they reveal a permanent card that shares a card type with that permanent. They put that
    /// card onto the battlefield and the rest on the bottom of their library in a random order."
    DestroyThenRevealSharedType(u8),
    /// "Each opponent sacrifices a creature of their choice that dealt combat damage to you this turn."
    OpponentsSacrificeWhatHitYou,
}

/// Lane want11's part of a card ([`crate::card::ManaExt::w4c_want11`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant11Ext {
    /// "Spells your opponents cast during your turn cost {N} more to cast."
    pub opponents_tax_on_your_turn: u8,
    /// "Noncreature spells you cast from exile have convoke."
    pub noncreature_exile_convoke: bool,
    /// "Web-slinging [cost]" (CR 702.188a).
    pub web_slinging: Option<ManaCost>,
    /// One of its triggered abilities reads the X it was cast with (CR 107.3m).
    pub remembers_x: bool,
    /// An Aura: "Enchanted creature is ... an artifact creature ... in addition to its other types. As
    /// long as enchanted creature is face down, it can't be turned face up."
    pub artifact_kept_face_down: bool,
}

/// The question being asked (`LpPbWhy::W4cWant11Pick`).
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    /// Which of the exiled cards you may play.
    PlayOne {
        you: PlayerId,
        source: ObjId,
        cards: Vec<ObjId>,
    },
    /// Which nonland card of those looked at to exile, or none.
    ExileOne { you: PlayerId, cards: Vec<ObjId> },
    /// What the Aura enters attached to (CR 303.4f).
    Host {
        player: PlayerId,
        aura: ObjId,
        hosts: Vec<ObjId>,
    },
    /// Which creature a player sacrifices: `queue` are the players still to choose, `chosen` what's
    /// sacrificed once everyone has (CR 101.4), with who chose it.
    Sacrifice {
        you: PlayerId,
        source: ObjId,
        options: Vec<ObjId>,
        queue: Vec<PlayerId>,
        chosen: Vec<(PlayerId, ObjId)>,
    },
}

/// Lane want11's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant11State {
    /// Some object has been one of this lane's cards.
    pub on: bool,
    ask: Option<Ask>,
    /// The land whose mana ability is resolving: (who tapped it, the land, the mana they had).
    tapping: Option<(PlayerId, ObjId, usize)>,
    /// (permanent, its zone-change count, the X it was cast with).
    xs: Vec<(ObjId, u32, u8)>,
    /// The card `LookExileNonland` exiled.
    exiled: Option<(ObjId, u32)>,
    /// Combat damage creatures dealt to players: (turn, creature, its zone-change count, player).
    hits: Vec<(u32, ObjId, u32, PlayerId)>,
}

/// Whether the two share a card type (supertypes aren't card types, CR 205.2a).
fn w4cw11_share_card_type(a: &Types, b: &Types) -> bool {
    (a.land && b.land)
        || (a.creature && b.creature)
        || (a.artifact && b.artifact)
        || (a.enchantment && b.enchantment)
        || (a.planeswalker && b.planeswalker)
        || (a.battle && b.battle)
}

impl Game {
    /// Sets the lane's gate for card `def` and its back.
    pub(super) fn w4cw11_note_def(&mut self, def: usize) {
        if self.w4cw11.on {
            return;
        }
        let d = &self.defs[def];
        self.w4cw11.on = std::iter::once(d).chain(d.back.as_deref()).any(|d| {
            d.mana_ext.w4c_want11 != W4cWant11Ext::default()
                || d.triggers.iter().any(|t| {
                    matches!(
                        t.when,
                        When::W4cWant11PlayerTapsLandForMana
                            | When::W4cWant11LegendaryCreatureYouControlDies
                            | When::W4cWant11OpponentCreaturesDieOnceEachTurn
                            | When::W4cWant11DealsCombatDamageToCreature
                            | When::W4cWant11CreaturesDealCombatDamageToYou
                    )
                })
        });
    }

    fn w4cw11_ask(&mut self, p: PlayerId, source: ObjId, ask: Ask) {
        self.w4cw11.ask = Some(ask);
        let why = LpPbWhy::W4cWant11Pick;
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why,
            },
        );
    }

    pub(super) fn w4cw11_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant11Effect) {
        let p = item.controller;
        let src = item.source;
        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match e {
            W4cWant11Effect::EachMillsRingBearerPower => {
                let n = self.ring_bearer(p).map_or(0, |c| self.power(c)).max(0);
                for q in self.seats().collect::<Vec<_>>() {
                    self.mill(q, n as usize);
                }
            }
            W4cWant11Effect::DestroyNonlegendaryCreatures => {
                let doomed: Vec<(ObjId, u32)> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        let t = self.types_of(x);
                        t.creature && !t.legendary
                    })
                    .map(|x| (x, self.obj(x).zcc))
                    .collect();
                for (x, z) in doomed {
                    if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == z {
                        self.destroy(x);
                    }
                }
            }
            W4cWant11Effect::ExileTwoPlayOne => {
                let mut cards = Vec::new();
                for _ in 0..2 {
                    let Some(&c) = self.players[p].library.last() else {
                        break;
                    };
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        cards.push(c);
                    }
                }
                match cards.as_slice() {
                    [] => {}
                    &[c] => self.w4cw11_play_this_turn(p, src, c),
                    _ => {
                        let ask = Ask::PlayOne {
                            you: p,
                            source: src,
                            cards,
                        };
                        self.w4cw11_ask(p, src, ask);
                    }
                }
            }
            W4cWant11Effect::XDamageToEachCreature => {
                // CR 107.3m: X is the X of the spell that became this permanent, not the permanent's.
                let cast = self.w4cw11.xs.iter().find(|e| (e.0, e.1) == (src, zcc));
                let item = StackItem {
                    x: cast.map_or(0, |e| e.2),
                    ..item.clone()
                };
                let each = W3cAOn::Each(W3cAWho::Everyone, W3cAWhat::CREATURE);
                let burn = W3cAEffect::Run(W3cACount::X, W3cADo::Damage(W3cATo::Objects(each)));
                self.w3ca_effect(&item, legal, &burn);
            }
            W4cWant11Effect::LookExileNonland => {
                self.w4cw11.exiled = None;
                let n = item.amount.max(0) as usize;
                let library = self.players[p].library.iter().rev();
                let cards: Vec<ObjId> = library.take(n).copied().collect();
                if cards.iter().any(|&c| !self.def_of(c).types.land) {
                    self.w4cw11_ask(p, src, Ask::ExileOne { you: p, cards });
                } else {
                    self.put_among_rest(p, cards, false);
                }
            }
            W4cWant11Effect::CastLookedAtFree => {
                let Some((card, z)) = self.w4cw11.exiled.take() else {
                    return;
                };
                if self.obj(card).zone == Zone::Exile && self.obj(card).zcc == z {
                    let cast = W3cEEffect::CastNow {
                        pool: W3cEPool::ExiledWithSource,
                        cards: W3cECards::Any,
                        mv: W3cEMv::Any,
                        one: true,
                        free: true,
                        any_type: false,
                        after: W3cEAfter::Graveyard,
                        rest_to_bottom: false,
                        then: W3cEThen::Nothing,
                    };
                    self.w4cw11_with_card(p, src, card, cast);
                }
            }
            W4cWant11Effect::ExiledWithThisBurn => {
                let mut n = 0;
                for c in self.w4cw11_exiled_with(src, zcc) {
                    self.move_to(c, Zone::Graveyard);
                    n += i32::from(self.obj(c).zone == Zone::Graveyard);
                }
                if n > 0 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W4cWant11Effect::DestroyThenRevealSharedType(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                // As it last existed on the battlefield (CR 608.2h).
                let (q, types) = (self.obj(id).controller, self.types_of(id));
                self.run_effect(item, legal, Effect::Destroy(slot));
                self.w4cw11_reveal_shared_type(q, src, &types);
            }
            W4cWant11Effect::OpponentsSacrificeWhatHitYou => {
                // The choices are made in turn order from the active player (CR 101.4).
                let mut queue: Vec<PlayerId> = self.opponents(p).collect();
                queue.sort_by_key(|&q| self.turn_dist(self.active, q));
                self.w4cw11_sacrifices(p, src, queue, Vec::new());
            }
        }
    }

    /// Runs `e`, which reads the cards exiled with the source, for the exiled card `card` alone.
    fn w4cw11_with_card(&mut self, p: PlayerId, source: ObjId, card: ObjId, e: W3cEEffect) {
        let zcc = self.obj(card).zcc;
        self.exiled_with.push((source, LINK, card, zcc));
        let item = StackItem {
            source_zcc: Some(LINK),
            ..Game::casting(source, p)
        };
        self.w3ce_effect(&item, &[], e);
        self.exiled_with.retain(|e| (e.0, e.1) != (source, LINK));
    }

    /// `p` may play the exiled card `card` this turn.
    fn w4cw11_play_this_turn(&mut self, p: PlayerId, source: ObjId, card: ObjId) {
        let permit = W3cEEffect::PlayExiledWithSource {
            play: W3cEPlay::play(W3cEUntil::EndOfTurn),
            yours: false,
        };
        self.w4cw11_with_card(p, source, card, permit);
    }

    /// The cards still in exile that were exiled with `source` while its zone-change count was `zcc`.
    fn w4cw11_exiled_with(&self, source: ObjId, zcc: u32) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = Vec::new();
        for &(s, z, c, cz) in &self.exiled_with {
            let there = self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz;
            if (s, z) == (source, zcc) && there && !v.contains(&c) {
                v.push(c);
            }
        }
        v
    }

    /// `Condition::W4cWant11CardsExiledWithThis`.
    pub(super) fn w4cw11_cards_exiled_with(&self, source: ObjId) -> bool {
        let o = self.obj(source);
        // The ability resolves although the permanent left: as it last existed (CR 608.2h).
        let zcc = if o.zone == Zone::Battlefield {
            o.zcc
        } else {
            o.zcc.saturating_sub(1)
        };
        !self.w4cw11_exiled_with(source, zcc).is_empty()
    }

    /// `q` reveals cards from the top of their library until one is a permanent card with a card type
    /// of `types`, puts it onto the battlefield and the others on the bottom in a random order.
    fn w4cw11_reveal_shared_type(&mut self, q: PlayerId, source: ObjId, types: &Types) {
        let mut rest = Vec::new();
        let mut found = None;
        for &c in self.players[q].library.iter().rev() {
            let t = self.def_of(c).types;
            if t.is_permanent() && w4cw11_share_card_type(&t, types) {
                found = Some(c);
                break;
            }
            rest.push(c);
        }
        self.put_among_rest(q, rest, false);
        let Some(c) = found else {
            return;
        };
        if !self.def_of(c).aura {
            self.move_to_under(c, q);
            return;
        }
        // CR 303.4f: its controller chooses what it enchants; 303.4g: nothing, and it stays there.
        let hosts = self.aura_hosts(c, q);
        match hosts.as_slice() {
            [] => {}
            &[x] => {
                let zcc = self.obj(x).zcc;
                self.put_aura_attached(c, x, zcc, q);
            }
            _ => {
                let ask = Ask::Host {
                    player: q,
                    aura: c,
                    hosts,
                };
                self.w4cw11_ask(q, source, ask);
            }
        }
    }

    /// The creatures `q` controls that dealt combat damage to `you` this turn and that an ability of
    /// `you` can make them sacrifice.
    fn w4cw11_hitters(&self, q: PlayerId, you: PlayerId) -> Vec<ObjId> {
        self.creatures(q)
            .filter(|&x| {
                let hit = (self.turn, x, self.obj(x).zcc, you);
                self.w4cw11.hits.contains(&hit) && !self.cant_be_sacrificed_by(x, you)
            })
            .collect()
    }

    /// The next player in `queue` with a choice is asked; when everyone has chosen, all of it is
    /// sacrificed at the same time (CR 101.4).
    fn w4cw11_sacrifices(
        &mut self,
        you: PlayerId,
        source: ObjId,
        mut queue: Vec<PlayerId>,
        mut chosen: Vec<(PlayerId, ObjId)>,
    ) {
        while !queue.is_empty() {
            let q = queue.remove(0);
            let options = self.w4cw11_hitters(q, you);
            match options.as_slice() {
                [] => {}
                &[x] => chosen.push((q, x)),
                _ => {
                    let ask = Ask::Sacrifice {
                        you,
                        source,
                        options,
                        queue,
                        chosen,
                    };
                    self.w4cw11_ask(q, source, ask);
                    return;
                }
            }
        }
        for (by, x) in chosen {
            // (Not what a player who has left the game since had chosen, CR 800.4a.)
            if self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == by {
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, by);
            }
        }
    }

    /// The player this lane's question was for has left the game. The others go on with a round of
    /// sacrifices; any other question goes with its player. True: the next player is asked.
    pub(super) fn w4cw11_asked_left(&mut self) -> bool {
        let Some(Ask::Sacrifice {
            you,
            source,
            queue,
            chosen,
            ..
        }) = self.w4cw11.ask.take()
        else {
            return false;
        };
        if !self.has_left(you) {
            self.w4cw11_sacrifices(you, source, queue, chosen);
        }
        self.decision.is_some()
    }

    /// Hidden cards the question being asked has shown `viewer`, which `Game::determinize` keeps as they
    /// are: those looked at, for the player looking; a revealed Aura, for everyone.
    pub(super) fn w4cw11_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        match &self.w4cw11.ask {
            Some(Ask::ExileOne { you, cards }) if *you == viewer => cards.clone(),
            Some(Ask::Host { aura, .. }) => vec![*aura],
            _ => Vec::new(),
        }
    }

    /// `LpPbWhy::W4cWant11Pick`'s answers.
    pub(super) fn w4cw11_legal(&self) -> Vec<Action> {
        let pick = |v: &[ObjId]| v.iter().map(|&c| Action::Pick(c)).collect::<Vec<_>>();
        match &self.w4cw11.ask {
            None => Vec::new(),
            Some(Ask::PlayOne { cards, .. }) => pick(cards),
            Some(Ask::ExileOne { cards, .. }) => {
                let nonland = cards.iter().filter(|&&c| !self.def_of(c).types.land);
                let mut v: Vec<Action> = nonland.map(|&c| Action::Pick(c)).collect();
                v.push(Action::No);
                v
            }
            Some(Ask::Host { hosts, .. }) => pick(hosts),
            Some(Ask::Sacrifice { options, .. }) => pick(options),
        }
    }

    pub(super) fn w4cw11_decide(&mut self, a: Action) {
        match (self.w4cw11.ask.take(), a) {
            (Some(Ask::PlayOne { you, source, .. }), Action::Pick(c)) => {
                self.w4cw11_play_this_turn(you, source, c);
            }
            (Some(Ask::ExileOne { you, mut cards }), a) => {
                if let Action::Pick(c) = a {
                    cards.retain(|&x| x != c);
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.w4cw11.exiled = Some((c, self.obj(c).zcc));
                    }
                }
                self.put_among_rest(you, cards, false);
            }
            (Some(Ask::Host { player, aura, .. }), Action::Pick(x)) => {
                let zcc = self.obj(x).zcc;
                self.put_aura_attached(aura, x, zcc, player);
            }
            (
                Some(Ask::Sacrifice {
                    you,
                    source,
                    queue,
                    mut chosen,
                    ..
                }),
                Action::Pick(x),
            ) => {
                chosen.push((self.obj(x).controller, x));
                self.w4cw11_sacrifices(you, source, queue, chosen);
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------- lands tapped for mana

    /// The mana `p` has, restricted mana included.
    fn w4cw11_mana(&self, p: PlayerId) -> usize {
        let restricted = self.rmana.pool.iter().filter(|e| e.0 == p);
        self.players[p].pool.len() + restricted.map(|e| e.3 as usize).sum::<usize>()
    }

    /// The mana ability `item` of `p` is about to resolve (CR 605.3b).
    pub(super) fn w4cw11_mana_ability(&mut self, p: PlayerId, item: &StackItem) {
        let id = item.source;
        // CR 106.12: "to tap [a permanent] for mana" is to activate a mana ability of it with {T} in
        // its cost.
        self.w4cw11.tapping = match item.kind {
            StackKind::Activated(n) if self.types_of(id).land && self.activated_of(id, n).tap => {
                Some((p, id, self.w4cw11_mana(p)))
            }
            _ => None,
        };
    }

    /// A mana ability has resolved: CR 106.12a, it triggers when that ability "resolves and produces
    /// mana".
    pub(super) fn w4cw11_mana_ability_done(&mut self) {
        if let Some((p, id, had)) = self.w4cw11.tapping.take() {
            if self.w4cw11_mana(p) > had {
                self.w4cw11_land_tapped(p, id);
            }
        }
    }

    /// `p` tapped `id` for mana: "Whenever a player taps a land for mana".
    pub(super) fn w4cw11_land_tapped(&mut self, p: PlayerId, id: ObjId) {
        if !self.types_of(id).land {
            return;
        }
        for x in self.battlefield.clone() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::W4cWant11PlayerTapsLandForMana {
                    let controller = self.obj(x).controller;
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        about: Some(p),
                        ..Game::casting(x, controller)
                    });
                }
            }
        }
    }

    // ---------------------------------------------------------------- dying, entering, damage

    /// Whether the creature `id`, which `p` controlled as it died, was legendary as it last existed
    /// (CR 603.10a).
    fn w4cw11_was_legendary(&self, id: ObjId, p: PlayerId) -> bool {
        let was = (id, self.obj(id).zcc.saturating_sub(1));
        self.types_of(id).legendary
            // CR 701.54c: "Your Ring-bearer is legendary".
            || (self.ring_level[p] >= 1 && self.ring_bearer[p] == Some(was))
            // On Serra's Wings, still attached until state-based actions are checked.
            || self.battlefield.iter().any(|&a| {
                self.def_of(a).zones.enchanted_is_legendary && self.obj(a).attached_to == Some(was)
            })
    }

    /// The creature `id`, controlled by `p`, died.
    pub(super) fn w4cw11_creature_died(&mut self, id: ObjId, p: PlayerId) {
        let before = self.triggered.len();
        self.fire_opponents_of(p, When::W4cWant11OpponentCreaturesDieOnceEachTurn, None);
        // "This ability triggers only once each turn." (So several dying at once is one trigger.)
        let turn = self.turn;
        for t in self.triggered.drain(before..).collect::<Vec<_>>() {
            if self.obj(t.source).once_each_turn != turn {
                self.obj_mut(t.source).once_each_turn = turn;
                self.triggered.push(t);
            }
        }
        if self.w4cw11_was_legendary(id, p) {
            let before = self.triggered.len();
            self.fire(p, When::W4cWant11LegendaryCreatureYouControlDies, None);
            for t in &mut self.triggered[before..] {
                t.extra = Some(id); // "that creature's power"
            }
        }
    }

    /// `id` is entering the battlefield, with its `x` still the spell's.
    pub(super) fn w4cw11_entered(&mut self, id: ObjId) {
        if self.def_of(id).mana_ext.w4c_want11.remembers_x {
            let (zcc, x) = (self.obj(id).zcc, self.obj(id).x);
            self.w4cw11.xs.push((id, zcc, x));
        }
    }

    /// The combat damage of one step was dealt; its events start at `events_before`. (State-based
    /// actions haven't been checked, so everything is still there.)
    pub(super) fn w4cw11_combat_damage(&mut self, events_before: usize) {
        let turn = self.turn;
        self.w4cw11.hits.retain(|h| h.0 == turn);
        let mut players: Vec<PlayerId> = Vec::new();
        let mut pairs: Vec<(ObjId, ObjId)> = Vec::new();
        for i in events_before..self.events.len() {
            let Event::Damage {
                source,
                target,
                amount,
            } = self.events[i]
            else {
                continue;
            };
            if amount <= 0 {
                continue;
            }
            match target {
                Target::Player(q) if self.types_of(source).creature => {
                    let hit = (turn, source, self.obj(source).zcc, q);
                    self.w4cw11.hits.push(hit);
                    if !players.contains(&q) {
                        players.push(q);
                    }
                }
                Target::Object(x) if self.types_of(x).creature && !pairs.contains(&(source, x)) => {
                    pairs.push((source, x));
                }
                _ => {}
            }
        }
        for q in players {
            // "One or more creatures": once for each time damage is dealt (CR 603.2c).
            self.fire(q, When::W4cWant11CreaturesDealCombatDamageToYou, None);
        }
        for (source, x) in pairs {
            if self.obj(source).zone == Zone::Battlefield {
                let before = self.triggered.len();
                self.fire_source(source, When::W4cWant11DealsCombatDamageToCreature);
                self.fill_triggering(before, x);
            }
        }
    }

    // ---------------------------------------------------------------- costs

    /// What the active player's permanents add to a spell `p` casts: "Spells your opponents cast
    /// during your turn cost {1} more to cast."
    pub(super) fn w4cw11_opponent_tax(&self, p: PlayerId) -> u8 {
        if self.no_active_player() || p == self.active {
            return 0;
        }
        self.permanents(self.active)
            .filter(|&x| !self.lost_abilities(x))
            .fold(0u8, |n, x| {
                n.saturating_add(self.def_of(x).mana_ext.w4c_want11.opponents_tax_on_your_turn)
            })
    }

    /// Whether `p` controls a permanent with "Noncreature spells you cast from exile have convoke."
    fn w4cw11_grants_convoke(&self, p: PlayerId) -> bool {
        self.w4cw11.on
            && self.permanents(p).any(|x| {
                self.def_of(x).mana_ext.w4c_want11.noncreature_exile_convoke && !self.lost_abilities(x)
            })
    }

    /// Whether the noncreature spell or exiled card `c` has convoke as `p` casts it from exile. (Its
    /// spell half: `w4cw11_convokes_half`. Cast bestowed: `w4cw11_priced_bestowed`.)
    pub(super) fn w4cw11_convoke(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        self.w4cw11.on
            && (o.zone == Zone::Exile || (o.zone == Zone::Stack && o.from_exile))
            && !self.types_of(c).creature
            && self.w4cw11_grants_convoke(p)
    }

    /// Whether `spell`, the instant or sorcery half of `c`, has convoke as `p` casts it from exile. A
    /// prepared permanent's is a copy in exile, cast from there (CR 723.3c); it's priced while its
    /// permanent stands for it.
    pub(super) fn w4cw11_convokes_half(&self, p: PlayerId, c: ObjId, spell: PayFor) -> bool {
        let o = self.obj(c);
        matches!(spell, PayFor::OmenSpell(_))
            && match o.zone {
                Zone::Exile => true,
                Zone::Stack => o.from_exile,
                Zone::Battlefield => self.def_of(c).prepare.card,
                _ => false,
            }
            && !self.w3ck_cast_types(c, Some(OMEN_MODE)).creature
            && self.w4cw11_grants_convoke(p)
    }

    /// `Game::convoke_sources` for the instant or sorcery half of `c`: a creature that makes mana is
    /// already a source.
    pub(super) fn w4cw11_half_convoke(
        &self,
        p: PlayerId,
        c: ObjId,
        exclude: Option<ObjId>,
    ) -> Vec<(ObjId, ManaSource)> {
        if !self.w4cw11_convokes_half(p, c, PayFor::OmenSpell(c)) {
            return Vec::new();
        }
        let sources = self.untapped_sources(p);
        self.creatures(p)
            .filter(|&x| Some(x) != exclude && !self.obj(x).tapped)
            .filter(|&x| !sources.iter().any(|s| s.0 == x))
            .filter(|x| self.w3cp_may_convoke(x)) // (the player picks: game/w3c_p.rs)
            .map(|x| {
                let pays = ManaSource {
                    colors: self.colors_of(x),
                    colorless: false,
                };
                (x, pays)
            })
            .collect()
    }

    /// The game with the exiled card `c` already bestowed, to price a bestow cast: "it becomes an Aura
    /// enchantment" as it's cast (CR 702.103b), so it's a noncreature spell. `None`: not such a cast.
    pub(super) fn w4cw11_priced_bestowed(&self, c: ObjId, mode: CastMode) -> Option<Game> {
        let o = self.obj(c);
        if !self.w4cw11.on
            || !mode.alt
            || o.zone != Zone::Exile
            || o.bestowed
            || !self.def_of(c).mana_ext.bestow
        {
            return None;
        }
        let mut h = self.clone();
        h.obj_mut(c).bestowed = true;
        Some(h)
    }

    /// The largest X asked about for a bestow cost with {X}: mana, and the creatures that can convoke.
    pub(super) fn w4cw11_bestow_x_max(&self, p: PlayerId, c: ObjId) -> u8 {
        let max = self.cast_x_max(p);
        if self.obj(c).zone == Zone::Exile && self.w4cw11_grants_convoke(p) {
            return (max as usize + self.creatures(p).count()).min(30) as u8;
        }
        max
    }

    /// Whether `c`'s bestow cost has {X}, so its caster chooses X first (CR 601.2b).
    pub(super) fn w4cw11_bestow_x(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.mana_ext.bestow && d.alt_cost.is_some_and(|(cost, _)| cost.x > 0)
    }

    /// The web-slinging cost printed on `c`.
    pub(super) fn w4cw11_web_cost(&self, c: ObjId) -> Option<ManaCost> {
        self.def_of(c).mana_ext.w4c_want11.web_slinging
    }

    /// Whether `CastWith(c, x)` by `p` is a web-slinging cast: `x` is the tapped creature to return
    /// (CR 702.188a).
    pub(super) fn w4cw11_web_slings(&self, p: PlayerId, c: ObjId, x: ObjId) -> bool {
        self.w4cw11_web_cost(c).is_some()
            && self.obj(c).owner == p
            && self.obj(x).zone == Zone::Battlefield
            && self.obj(x).controller == p
            && self.obj(x).tapped
            && self.types_of(x).creature
    }

    /// The web-slinging casts of the cards in `p`'s hand, one for each tapped creature to return.
    pub(super) fn w4cw11_web_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        let cards: Vec<ObjId> = self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&c| self.w4cw11_web_cost(c).is_some())
            .collect();
        if cards.is_empty() {
            return;
        }
        let tapped: Vec<ObjId> = self.creatures(p).filter(|&x| self.obj(x).tapped).collect();
        let sorcery_timing =
            p == self.active && matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty();
        let flash_all = self.flash_all(p);
        let alt = CastMode {
            alt: true,
            ..CastMode::default()
        };
        for c in cards {
            let d = self.def_of(c);
            let timing = sorcery_timing || flash_all || d.types.instant || d.keywords.has(Keywords::FLASH);
            // No modes at all: something forbids casting it, which no alternative cost gets around.
            if !timing
                || self.cast_modes(p, c, false).is_empty()
                || !self.mode_can_target(p, c, alt)
                || !self.mode_affordable(p, c, alt)
            {
                continue;
            }
            for &x in &tapped {
                let a = Action::CastWith(c, x);
                if self.w4cw11_web_slings(p, c, x) && !v.contains(&a) {
                    v.push(a);
                }
            }
        }
    }

    /// Returns the tapped creature, part of the web-slinging cost.
    pub(super) fn w4cw11_pay_web(&mut self, x: ObjId) {
        self.move_to(x, Zone::Hand);
    }

    // ---------------------------------------------------------------- the Aura

    /// Whether `id` is enchanted by an Aura with `W4cWant11Ext::artifact_kept_face_down`.
    pub(super) fn w4cw11_toy(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.static_sources.iter().any(|&a| {
                self.def_of(a).mana_ext.w4c_want11.artifact_kept_face_down
                    && self.obj(a).attached_to == Some((id, o.zcc))
                    && self.ability_loss(a).is_none()
            })
    }
}
