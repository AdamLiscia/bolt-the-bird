//! Push 5 core, lane meta6: pieces parked Standard and Modern meta cards need. Nothing here is read
//! by a card that doesn't opt in (`W5cMeta6Ext`, `Effect::LaneW5cMeta6`, `When::LaneW5cMeta6`,
//! `LpPdCheck::W5cM6*`), so no existing card or game changes; every choice is the player's, through
//! decisions that already exist (`Decision::LpPbAsk` with `LpPbWhy::W5cMeta6`, answered with `Pick`,
//! `No`, `Mode`; `Decision::NameCardInLibrary`; `Decision::PayWithObjects`; `Decision::ChooseColor`).
//!
//! - **Target checks** (`LpPdCheck`): "target triggered ability or colorless spell" (an ability
//!   whose source isn't on the stack is targeted as that source, as every "target ... ability" is);
//!   "target creature with no counters on it" (of any kind).
//! - **Sunburst** (CR 702.44, [`W5cMeta6Ext::sunburst`]): a permanent cast as a spell enters with a
//!   +1/+1 counter (a creature) or a counter of its own kind (charge, `Object::kind_counters`) for
//!   each color of mana spent to cast it (`Game::colors_spent`); one not cast gets none.
//! - [`W5cMeta6Effect::DestroyNonlandManaValueIsKindCounters`]: "Destroy each nonland permanent with
//!   mana value equal to the number of [its kind of] counters on this", read as it last existed (a
//!   sacrificed source keeps `kind_counters` until it enters again).
//! - **"Deals combat damage to a player or planeswalker"** ([`W5cMeta6When::CombatDamageToPlayerOrPlaneswalker`]):
//!   fired on the source for each player or planeswalker it really dealt combat damage to.
//! - **"Exile N cards from your graveyard"** in an activation cost ([`W5cMeta6Ext::exile_graveyard_n`]
//!   on an ability with `exile_graveyard_card`): `Action::ActivateWith` names the first card, the
//!   player picks the rest with `Decision::PayWithObjects` (`ObjectsCost::Activate`), as Nezahal's
//!   discard.
//! - **Spoils of the Vault** ([`W5cMeta6Effect::SpoilsOfTheVault`]): the name through
//!   `Decision::NameCardInLibrary` (a name not in the library is `No`: every card is revealed), then
//!   reveal until it; the card to hand, the others exiled, 1 life lost for each.
//! - **Loyalty abilities at instant speed the turn it entered** ([`W5cMeta6Ext::loyalty_instant_the_turn_it_entered`]).
//! - **"If there are no [its kind of] counters on this land, sacrifice it."** after its mana ability
//!   removed one ([`W5cMeta6Ext::sacrifice_without_kind_counters`]).
//! - Choices as the effect resolves:
//!   - [`W5cMeta6Effect::ChooseArtifactOrCreatureFromHand`]: "Target opponent reveals their hand. You
//!     choose an artifact or creature card from it[, then choose an artifact or creature card from
//!     their graveyard]. Exile the chosen cards."
//!   - [`W5cMeta6Effect::LookLandOrCard`]: "Look at the top N cards of your library. You may put a land
//!     card from among them onto the battlefield tapped. If you don't, put a card from among them into
//!     your hand. Put the rest on the bottom of your library in a random order."
//!   - [`W5cMeta6Effect::DestroyLandOfEachBasicType`]: "choose a land of each basic land type, then
//!     destroy those lands" (one land may be chosen for several types; a type no land has is skipped).
//!   - [`W5cMeta6Effect::DiscardTwoUnless`]: "discard two cards unless you discard an instant or
//!     sorcery card or a creature card with flying": the player picks a card; one that qualifies is
//!     all, any other means a second card (any).
//!   - [`W5cMeta6Effect::RevealTopOneOfEachType`]: "reveal the top N cards of your library. For each
//!     card type, you may put a card of that type from among the revealed cards into your hand. Put the
//!     rest on the bottom of your library in a random order." The player picks one card at a time;
//!     a card is offered while the cards taken can each still be matched to a different card type.
//!   - [`W5cMeta6Effect::MaySacrificeAnotherArtifactOrCreature`]: "you may sacrifice another creature
//!     or artifact. If you do, ..." (`No`: the rest of the ability doesn't happen).
//! - [`W5cMeta6Effect::FractalWithLastCounters`]: "create a 0/0 green and blue Fractal creature
//!   token, then put this creature's counters on that token" (its counters as it last existed, every
//!   kind, from core lane H's memory: the card sets `LpPbExt::w3c_h.on`).
//!
//! Caps: a triggered ability whose source is itself on the stack (a "when you cast" trigger) can't
//! be targeted, as for every "target ... ability" card. The engine has no kindred card type, so a
//! kindred card is matched only to its other card types.

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_meta6`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cMeta6Ext {
    /// Sunburst (CR 702.44).
    pub sunburst: bool,
    /// "Exile N cards from your graveyard" in the cost of its abilities with `exile_graveyard_card`
    /// (0: one card, as that flag alone).
    pub exile_graveyard_n: u8,
    /// Its "choose a card name" (`Effect::DemonicConsultation`'s question) is Spoils of the Vault's.
    pub spoils: bool,
    /// "As long as this entered this turn, you may activate its loyalty abilities any time you could
    /// cast an instant."
    pub loyalty_instant_the_turn_it_entered: bool,
    /// "If there are no [its kind of] counters on this land, sacrifice it." (after its mana ability)
    pub sacrifice_without_kind_counters: bool,
}

impl W5cMeta6Ext {
    fn any(&self) -> bool {
        *self != W5cMeta6Ext::default()
    }
}

/// The lane's triggers ([`When::LaneW5cMeta6`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta6When {
    /// "Whenever this creature deals combat damage to a player or planeswalker".
    CombatDamageToPlayerOrPlaneswalker,
}

/// The lane's effects ([`Effect::LaneW5cMeta6`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta6Effect {
    /// Destroy each nonland permanent with mana value equal to the source's own kind of counters.
    DestroyNonlandManaValueIsKindCounters,
    SpoilsOfTheVault,
    /// The player in `slot` reveals their hand; you choose an artifact or creature card from it
    /// (and, with `graveyard`, one from their graveyard); exile the chosen cards.
    ChooseArtifactOrCreatureFromHand {
        slot: u8,
        graveyard: bool,
    },
    /// Look at the top `n`: a land onto the battlefield tapped, else a card into your hand.
    LookLandOrCard(u8),
    /// Choose a land of each basic land type, then destroy those lands.
    DestroyLandOfEachBasicType,
    /// Discard two cards unless you discard an instant or sorcery card or a creature card with flying.
    DiscardTwoUnless,
    /// Reveal the top `n`; for each card type, you may put one of that type into your hand.
    RevealTopOneOfEachType(u8),
    /// "You may sacrifice another creature or artifact. If you do, ..."
    MaySacrificeAnotherArtifactOrCreature,
    /// A 0/0 green and blue Fractal (`def`) with the source's last known counters.
    FractalWithLastCounters {
        def: usize,
    },
}

/// What a `LpPbWhy::W5cMeta6` question is (public: every seat sees it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMeta6Ask {
    /// `Pick` an artifact or creature card from the revealed hand.
    FromHand,
    /// `Pick` an artifact or creature card from that player's graveyard.
    FromGraveyard,
    /// `Pick` a land card from among the looked-at cards, or `No`.
    LookLand,
    /// `Pick` a card from among them to put into your hand.
    LookCard,
    /// `Pick` the land chosen for basic land type `n` (Plains, Island, Swamp, Mountain, Forest).
    BasicLand(u8),
    /// `Pick` the card to discard (`second`: the second of two).
    Discard { second: bool },
    /// `Pick` a revealed card to put into your hand, or `No` to stop.
    OneOfEachType,
    /// `Pick` another creature or artifact to sacrifice, or `No`.
    Sacrifice,
}

const BASIC_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMeta6State {
    /// A card with the lane's text is in the game.
    pub on: bool,
    /// The player whose hand and graveyard are being chosen from.
    pub victim: Option<PlayerId>,
    /// Cards being looked at or revealed.
    pub cards: Vec<ObjId>,
    /// Cards chosen so far (lands chosen for the basic land types; revealed cards taken).
    pub chosen: Vec<ObjId>,
    /// Whether an exile from the graveyard follows the hand's choice.
    pub then_graveyard: bool,
    /// The player looking at `cards`.
    pub looker: Option<PlayerId>,
    /// `cards` are revealed (public), not only looked at.
    pub revealed: bool,
}

impl Game {
    pub(super) fn w5cm6_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cm6.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_meta6.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cMeta6(_)))
        });
    }

    fn w5cm6_ext(&self, id: ObjId) -> &W5cMeta6Ext {
        &self.def_of(id).lp_pb.w5c_meta6
    }

    fn w5cm6_ask(&mut self, p: PlayerId, source: ObjId, k: W5cMeta6Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cMeta6(k),
            },
        );
    }

    // ---- target checks ----

    /// "target triggered ability or colorless spell": `x` on the stack is a spell, else the source of
    /// the ability being looked at.
    pub(super) fn w5cm6_triggered_or_colorless_spell(&self, x: ObjId) -> bool {
        if self.obj(x).zone == Zone::Stack {
            return !self.colors_of(x).iter().any(|&c| c);
        }
        self.ability_on_stack(x)
            .is_some_and(|n| matches!(self.items[n].kind, StackKind::Trigger(_)))
    }

    /// "with no counters on it" (any kind).
    pub(super) fn w5cm6_no_counters(&self, x: ObjId) -> bool {
        self.obj(x).zone != Zone::Battlefield || self.w3ch_counters(x).iter().all(|&(_, n)| n <= 0)
    }

    // ---- sunburst ----

    /// Sunburst's counters as `id` enters from `from` (CR 702.44a): only as the spell it was cast as.
    pub(super) fn w5cm6_enters(&mut self, id: ObjId, from: Zone) -> i32 {
        if from != Zone::Stack || !self.w5cm6_ext(id).sunburst || self.obj(id).copy_token {
            return 0;
        }
        let n = self.colors_spent(id).count_ones() as i32;
        if n == 0 {
            return 0;
        }
        if self.types_of(id).creature {
            return n; // +1/+1 counters, with every other enters-with bonus
        }
        let controller = self.obj(id).controller;
        let n = self.vorinclex_scale(controller, n);
        self.obj_mut(id).kind_counters += n;
        self.counters_placed(controller, n);
        0
    }

    // ---- combat damage to a player or planeswalker ----

    /// `source` was just dealt combat damage from (events from `from` on).
    pub(super) fn w5cm6_combat_hit(&mut self, source: ObjId, from: usize) {
        let hits = self.events[from..]
            .iter()
            .filter(|e| match **e {
                Event::Damage {
                    source: s,
                    target,
                    amount,
                } if s == source && amount > 0 => match target {
                    Target::Player(_) => true,
                    Target::Object(w) => self.types_of(w).planeswalker,
                },
                _ => false,
            })
            .count();
        for _ in 0..hits {
            self.fire_source(
                source,
                When::LaneW5cMeta6(W5cMeta6When::CombatDamageToPlayerOrPlaneswalker),
            );
        }
    }

    // ---- exile N cards from your graveyard (a cost) ----

    /// How many graveyard cards ability `n` of `id` exiles as its cost (1 unless the lane says).
    pub(super) fn w5cm6_graveyard_need(&self, id: ObjId, n: usize) -> usize {
        if !self.activated_of(id, n).exile_graveyard_card {
            return 0;
        }
        (self.w5cm6_ext(id).exile_graveyard_n as usize).max(1)
    }

    /// The other graveyard cards `p` may pick for ability `n` of `id`, `chosen` picked already.
    pub(super) fn w5cm6_cost_objects(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        if self.w5cm6_graveyard_need(id, n) < 2 {
            return None;
        }
        Some(
            self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|c| !chosen.contains(c))
                .collect(),
        )
    }

    // ---- loyalty, casting ----

    /// Whether `id`'s loyalty abilities may be activated at instant speed now.
    pub(super) fn w5cm6_loyalty_any_time(&self, id: ObjId) -> bool {
        self.w5cm6_ext(id).loyalty_instant_the_turn_it_entered
            && self.obj(id).entered_turn == self.turn
            && !self.lost_abilities(id)
    }

    /// Whether every mana `land` makes removes a counter (it has no counter-free {C} to fall back on).
    pub(super) fn w5cm6_each_mana_costs(&self, land: ObjId) -> bool {
        self.w5cm6_ext(land).sacrifice_without_kind_counters
    }

    /// "If there are no [its kind of] counters on this land, sacrifice it.": read by `sacs_for_mana`
    /// after its mana ability removed one, so it's tapped (and its tapped-for-mana triggers fire) first.
    pub(super) fn w5cm6_sacs_for_mana(&self, land: ObjId) -> bool {
        self.w5cm6_ext(land).sacrifice_without_kind_counters && self.obj(land).kind_counters <= 0
    }

    /// What determinize must leave where it is for `viewer`: the cards looked at (for the player
    /// looking) or revealed (for everyone), and a revealed hand while it's being chosen from.
    pub(super) fn w5cm6_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        let mut v = Vec::new();
        if self.w5cm6.revealed || self.w5cm6.looker == Some(viewer) {
            v.extend(&self.w5cm6.cards);
            v.extend(&self.w5cm6.chosen);
        }
        if let Some(q) = self.w5cm6.victim {
            v.extend(&self.players[q].hand);
        }
        v
    }

    // ---- Spoils of the Vault ----

    pub(super) fn w5cm6_spoils_named(&self, source: ObjId) -> bool {
        self.w5cm6_ext(source).spoils
    }

    /// Reveals from the top until a card named `name`; that card to hand, the others exiled, 1 life
    /// lost for each.
    pub(super) fn w5cm6_spoils(&mut self, p: PlayerId, name: Option<String>) {
        let mut exiled = 0;
        while let Some(&c) = self.players[p].library.last() {
            if name.as_deref() == Some(self.def_of(c).name.as_str()) {
                self.move_to(c, Zone::Hand);
                break;
            }
            self.move_to(c, Zone::Exile);
            exiled += 1;
        }
        if exiled > 0 {
            self.lose_life(p, exiled);
        }
    }

    // ---- effects ----

    pub(super) fn w5cm6_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMeta6Effect) {
        let (src, p) = (item.source, item.controller);
        // A card whose only lane piece is an effect (Planar Genesis, Atraxa, Intimidation Tactics)
        // turns the lane on here, so determinize pins what it looks at (`w5cm6_pinned`).
        self.w5cm6.on = true;
        match e {
            W5cMeta6Effect::DestroyNonlandManaValueIsKindCounters => {
                let k = self.obj(src).kind_counters.max(0);
                let set: Vec<ObjId> = self
                    .battlefield
                    .clone()
                    .into_iter()
                    .filter(|&x| !self.types_of(x).land && self.w4cmass_mana_value(x) == k)
                    .collect();
                self.w4cmass_destroy_set(set);
            }
            W5cMeta6Effect::SpoilsOfTheVault => {
                self.w4c_consult_prepare(p); // game/w4c_consult.rs
                self.ask(p, Decision::NameCardInLibrary { source: src });
            }
            W5cMeta6Effect::ChooseArtifactOrCreatureFromHand { slot, graveyard } => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                self.w5cm6.victim = Some(q);
                self.w5cm6.chosen.clear();
                self.w5cm6.then_graveyard = graveyard;
                self.w5cm6_from_hand(p, src);
            }
            W5cMeta6Effect::LookLandOrCard(n) => {
                let lib = &self.players[p].library;
                let cards: Vec<ObjId> = lib.iter().rev().take(n as usize).copied().collect();
                if cards.is_empty() {
                    return;
                }
                self.w5cm6.cards = cards;
                self.w5cm6.looker = Some(p);
                self.w5cm6.revealed = false;
                let land = self.w5cm6.cards.iter().any(|&c| self.def_of(c).types.land);
                let k = if land {
                    W5cMeta6Ask::LookLand
                } else {
                    W5cMeta6Ask::LookCard
                };
                self.w5cm6_ask(p, src, k);
            }
            W5cMeta6Effect::DestroyLandOfEachBasicType => {
                self.w5cm6.chosen.clear();
                self.w5cm6_next_basic(p, src, 0);
            }
            W5cMeta6Effect::DiscardTwoUnless => {
                if !self.players[p].hand.is_empty() {
                    self.w5cm6_ask(p, src, W5cMeta6Ask::Discard { second: false });
                }
            }
            W5cMeta6Effect::RevealTopOneOfEachType(n) => {
                let lib = &self.players[p].library;
                self.w5cm6.cards = lib.iter().rev().take(n as usize).copied().collect();
                self.w5cm6.chosen.clear();
                self.w5cm6.looker = Some(p);
                self.w5cm6.revealed = true;
                self.w5cm6_next_type_pick(p, src);
            }
            W5cMeta6Effect::MaySacrificeAnotherArtifactOrCreature => {
                if self.w5cm6_sacrifice_options(p, src).is_empty() {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                } else {
                    self.w5cm6_ask(p, src, W5cMeta6Ask::Sacrifice);
                }
            }
            W5cMeta6Effect::FractalWithLastCounters { def } => {
                let Some(last) = self.w3ch.last.iter().find(|l| l.id == src).cloned() else {
                    return;
                };
                if last.counters.iter().all(|&(_, n)| n <= 0) {
                    return; // the intervening "if it had one or more counters on it"
                }
                self.create_token(p, def);
                let made = self.last_created.clone();
                for t in made {
                    for &(k, n) in &last.counters {
                        self.w3ch_put(p, t, k, n);
                    }
                }
            }
        }
    }

    fn w5cm6_hand_options(&self) -> Vec<ObjId> {
        let Some(q) = self.w5cm6.victim else {
            return Vec::new();
        };
        let ok = |c: &ObjId| {
            let t = self.def_of(*c).types;
            t.artifact || t.creature
        };
        self.players[q].hand.iter().copied().filter(ok).collect()
    }

    fn w5cm6_graveyard_options(&self) -> Vec<ObjId> {
        let Some(q) = self.w5cm6.victim else {
            return Vec::new();
        };
        let ok = |c: &ObjId| {
            let t = self.def_of(*c).types;
            t.artifact || t.creature
        };
        self.players[q].graveyard.iter().copied().filter(ok).collect()
    }

    fn w5cm6_from_hand(&mut self, p: PlayerId, src: ObjId) {
        if !self.w5cm6_hand_options().is_empty() {
            self.w5cm6_ask(p, src, W5cMeta6Ask::FromHand);
        } else {
            self.w5cm6_from_graveyard(p, src);
        }
    }

    fn w5cm6_from_graveyard(&mut self, p: PlayerId, src: ObjId) {
        if self.w5cm6.then_graveyard && !self.w5cm6_graveyard_options().is_empty() {
            self.w5cm6_ask(p, src, W5cMeta6Ask::FromGraveyard);
        } else {
            self.w5cm6_exile_chosen();
        }
    }

    /// "Exile the chosen cards" (together, once all are chosen).
    fn w5cm6_exile_chosen(&mut self) {
        for c in std::mem::take(&mut self.w5cm6.chosen) {
            if matches!(self.obj(c).zone, Zone::Hand | Zone::Graveyard) {
                self.move_to(c, Zone::Exile);
            }
        }
        self.w5cm6.victim = None;
    }

    fn w5cm6_basic_options(&self, k: u8) -> Vec<ObjId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.types_of(x).land && self.has_subtype(x, BASIC_TYPES[k as usize]))
            .collect()
    }

    /// Asks for the land of basic land type `k` or a later one with a land; destroys them at the end.
    fn w5cm6_next_basic(&mut self, p: PlayerId, src: ObjId, k: u8) {
        for t in k..5 {
            if !self.w5cm6_basic_options(t).is_empty() {
                return self.w5cm6_ask(p, src, W5cMeta6Ask::BasicLand(t));
            }
        }
        let mut set = std::mem::take(&mut self.w5cm6.chosen);
        set.sort_unstable_by_key(|x| x.0);
        set.dedup();
        self.w4cmass_destroy_set(set);
    }

    fn w5cm6_discard_qualifies(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.types.instant || d.types.sorcery || (d.types.creature && d.keywords.has(Keywords::FLYING))
    }

    /// The card types (artifact, battle, creature, enchantment, instant, land, planeswalker, sorcery)
    /// of a revealed card, as indexes.
    fn w5cm6_card_types(&self, c: ObjId) -> Vec<usize> {
        let t = self.def_of(c).types;
        [
            t.artifact,
            t.battle,
            t.creature,
            t.enchantment,
            t.instant,
            t.land,
            t.planeswalker,
            t.sorcery,
        ]
        .iter()
        .enumerate()
        .filter(|e| *e.1)
        .map(|e| e.0)
        .collect()
    }

    /// Whether each of `cards` can be put in for a different card type (a matching, CR 205.2a).
    fn w5cm6_types_match(&self, cards: &[ObjId]) -> bool {
        fn augment(
            i: usize,
            types: &[Vec<usize>],
            owner: &mut [Option<usize>; 8],
            seen: &mut [bool; 8],
        ) -> bool {
            for &t in &types[i] {
                if seen[t] {
                    continue;
                }
                seen[t] = true;
                if owner[t].is_none_or(|j| augment(j, types, owner, seen)) {
                    owner[t] = Some(i);
                    return true;
                }
            }
            false
        }
        let types: Vec<Vec<usize>> = cards.iter().map(|&c| self.w5cm6_card_types(c)).collect();
        let mut owner = [None; 8];
        (0..types.len()).all(|i| augment(i, &types, &mut owner, &mut [false; 8]))
    }

    fn w5cm6_type_options(&self) -> Vec<ObjId> {
        self.w5cm6
            .cards
            .iter()
            .copied()
            .filter(|c| !self.w5cm6.chosen.contains(c) && self.obj(*c).zone == Zone::Library)
            .filter(|&c| {
                let mut v = self.w5cm6.chosen.clone();
                v.push(c);
                self.w5cm6_types_match(&v)
            })
            .collect()
    }

    fn w5cm6_next_type_pick(&mut self, p: PlayerId, src: ObjId) {
        if !self.w5cm6_type_options().is_empty() {
            return self.w5cm6_ask(p, src, W5cMeta6Ask::OneOfEachType);
        }
        self.w5cm6_types_done(p);
    }

    /// The cards taken into the hand, the rest on the bottom in a random order.
    fn w5cm6_types_done(&mut self, p: PlayerId) {
        for c in std::mem::take(&mut self.w5cm6.chosen) {
            if self.obj(c).zone == Zone::Library {
                self.move_to(c, Zone::Hand);
            }
        }
        let rest: Vec<ObjId> = std::mem::take(&mut self.w5cm6.cards)
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Library)
            .collect();
        self.put_among_rest(p, rest, false);
        self.w5cm6.revealed = false;
    }

    fn w5cm6_sacrifice_options(&self, p: PlayerId, src: ObjId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != src && !self.cant_be_sacrificed(x))
            .filter(|&x| {
                let t = self.types_of(x);
                t.artifact || t.creature
            })
            .collect()
    }

    // ---- questions ----

    pub(super) fn w5cm6_legal(&self, p: PlayerId, source: ObjId, k: W5cMeta6Ask) -> Vec<Action> {
        let picks = |v: Vec<ObjId>| v.into_iter().map(Action::Pick);
        match k {
            W5cMeta6Ask::FromHand => picks(self.w5cm6_hand_options()).collect(),
            W5cMeta6Ask::FromGraveyard => picks(self.w5cm6_graveyard_options()).collect(),
            W5cMeta6Ask::LookLand => {
                let lands = self
                    .w5cm6
                    .cards
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.land);
                picks(lands.collect()).chain([Action::No]).collect()
            }
            W5cMeta6Ask::LookCard => picks(self.w5cm6.cards.clone()).collect(),
            W5cMeta6Ask::BasicLand(t) => picks(self.w5cm6_basic_options(t)).collect(),
            // After a first card that qualifies, the second is optional (any two may be discarded).
            W5cMeta6Ask::Discard { second } => {
                let no = (second && self.w5cm6.chosen.is_empty()).then_some(Action::No);
                picks(self.players[p].hand.clone()).chain(no).collect()
            }
            W5cMeta6Ask::OneOfEachType => picks(self.w5cm6_type_options()).chain([Action::No]).collect(),
            W5cMeta6Ask::Sacrifice => picks(self.w5cm6_sacrifice_options(p, source))
                .chain([Action::No])
                .collect(),
        }
    }

    pub(super) fn w5cm6_decide(&mut self, source: ObjId, p: PlayerId, k: W5cMeta6Ask, a: Action) {
        match (k, a) {
            (W5cMeta6Ask::FromHand, Action::Pick(c)) => {
                self.w5cm6.chosen.push(c);
                self.w5cm6_from_graveyard(p, source);
            }
            (W5cMeta6Ask::FromGraveyard, Action::Pick(c)) => {
                self.w5cm6.chosen.push(c);
                self.w5cm6_exile_chosen();
            }
            (W5cMeta6Ask::FromHand | W5cMeta6Ask::FromGraveyard, _) => self.w5cm6_exile_chosen(),
            (W5cMeta6Ask::LookLand, Action::Pick(c)) => {
                self.w5cm6.cards.retain(|&x| x != c);
                // "onto the battlefield tapped" (CR 614.1c), as Gerrard's Hourglass Pendant's.
                let was = std::mem::replace(&mut self.grpd.enter_tapped, vec![c]);
                self.move_to(c, Zone::Battlefield);
                self.grpd.enter_tapped = was;
                let rest = std::mem::take(&mut self.w5cm6.cards);
                self.put_among_rest(p, rest, false);
            }
            (W5cMeta6Ask::LookLand, _) => self.w5cm6_ask(p, source, W5cMeta6Ask::LookCard),
            (W5cMeta6Ask::LookCard, Action::Pick(c)) => {
                self.w5cm6.cards.retain(|&x| x != c);
                self.move_to(c, Zone::Hand);
                let rest = std::mem::take(&mut self.w5cm6.cards);
                self.put_among_rest(p, rest, false);
            }
            (W5cMeta6Ask::LookCard, _) => {
                let rest = std::mem::take(&mut self.w5cm6.cards);
                self.put_among_rest(p, rest, false);
            }
            (W5cMeta6Ask::BasicLand(t), a) => {
                if let Action::Pick(c) = a {
                    self.w5cm6.chosen.push(c);
                }
                self.w5cm6_next_basic(p, source, t + 1);
            }
            (W5cMeta6Ask::Discard { second }, Action::Pick(c)) => {
                let qualifies = self.w5cm6_discard_qualifies(c);
                self.move_to(c, Zone::Graveyard); // discarded
                self.w5cm6.chosen.clear();
                if !second && !self.players[p].hand.is_empty() {
                    // `chosen` holds the first card only when the second is required.
                    if !qualifies {
                        self.w5cm6.chosen.push(c);
                    }
                    self.w5cm6_ask(p, source, W5cMeta6Ask::Discard { second: true });
                }
            }
            (W5cMeta6Ask::Discard { .. }, _) => self.w5cm6.chosen.clear(),
            (W5cMeta6Ask::OneOfEachType, Action::Pick(c)) => {
                self.w5cm6.chosen.push(c);
                self.w5cm6_next_type_pick(p, source);
            }
            (W5cMeta6Ask::OneOfEachType, _) => self.w5cm6_types_done(p),
            (W5cMeta6Ask::Sacrifice, Action::Pick(c)) => {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
            }
            (W5cMeta6Ask::Sacrifice, _) => {
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear();
                }
            }
        }
    }
}
