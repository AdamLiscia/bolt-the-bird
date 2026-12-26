//! Push 5 core, lane mod1: pieces the parked Modern meta cards (main decks and sideboards) need.
//! Nothing here is read by a card that doesn't opt in (`W5cMod1Ext`, `Effect::LaneW5cMod1`,
//! `When::LaneW5cMod1`, `Filter::w5c_mod1`, `SearchFor::W5cMod1`), so no existing card or game
//! changes; every choice is the player's, through decisions that already exist
//! (`Decision::LpPbAsk` with `LpPbWhy::W5cMod1`, answered with `Pick`, `No` or `Mode`;
//! `Decision::Search`).
//!
//! - **Exiled instead of a graveyard, by color** ([`W5cMod1Ext::exile_colors_instead`], Sanctifier
//!   en-Vec): "If a black or red permanent, spell, or card not on the battlefield would be put into
//!   a graveyard, exile it instead." (CR 614.1a), a permanent by its colors on the battlefield, a
//!   spell by its colors on the stack, any other card by its own; tokens are permanents too.
//! - **Attacks each combat if able while delirious** ([`W5cMod1Ext::attacks_if_delirium`],
//!   Dragon's Rage Channeler): the requirement holds while there are four or more card types among
//!   cards in its controller's graveyard, in every place the engine checks "attacks each combat if
//!   able" (CR 508.1d).
//! - **Same-name search** ([`W5cMod1Effect::ExileSameNameFromGraveyardHandLibrary`], Surgical Extraction;
//!   [`W5cMod1Effect::CounterExileSameNameFromGraveyardHandLibrary`], Test of Talents): "Search its owner's (its controller's)
//!   graveyard, hand, and library for any number of cards with the same name as that card (spell)
//!   and exile them. That player shuffles[, then draws a card for each card exiled from their hand
//!   this way]." The searching player picks the cards one at a time (`Pick`, `No` to stop; finding
//!   none is fine, CR 701.19b); they're exiled together once the search ends. Test of Talents
//!   remembers the spell's name and controller before countering it, so the countered card (now in
//!   the graveyard) is found too.
//! - **Target checks** ([`W5cMod1Check`] in `Filter::w5c_mod1`, in `Game::filter_extras_ok`):
//!   "target card in a graveyard other than a basic land card".
//! - **Searches** (`SearchFor::W5cMod1` with a [`W5cMod1Search`]): "an instant card or a card with
//!   flash"; "artifact, creature, and/or enchantment cards with mana value 1 or less".
//! - **Each player searches for a basic land** ([`W5cMod1Effect::EachPlayerSearchesBasicLand`], Field of
//!   Ruin): one effect per seat in turn order from the active player (CR 101.4), each a
//!   `Decision::Search` for one basic land card onto the battlefield, then a shuffle.
//! - **"your choice of A or B"** ([`W5cMod1Effect::KeywordChoice`], Practiced Offense): the
//!   controller picks `Mode(0)` (A) or `Mode(1)` (B) as it resolves; the target gains it until end of
//!   turn.
//! - **"Whenever a player casts a spell, if no colored mana was spent to cast it, counter that
//!   spell."** ([`W5cMod1When::AnyPlayerCastsNoColoredMana`] with
//!   [`W5cMod1Effect::CounterExtraIfNoColoredMana`], Void Mirror): the trigger fires only for a spell
//!   cast with no colored mana (`Game::colors_spent`), and checks again as it resolves (CR 603.4).
//! - **More damage by color** ([`W5cMod1Effect::DamageMoreIfColors`], Lithomantic Barrage): "deals
//!   1 damage to target creature or planeswalker. It deals 5 damage instead if that target is white
//!   and/or blue.", the colors checked as it resolves.
//! - **+1/+1 counters on each creature a target player controls**
//!   ([`W5cMod1Effect::PlusCounterEachCreatureOfPlayer`], Practiced Offense).
//! - **Look at a hand, bottom a card** ([`W5cMod1Effect::ChooseNonlandToBottomTheyDraw`], Vendilion
//!   Clique): "look at target player's hand. You may choose a nonland card from it. If you do, that
//!   player reveals the chosen card, puts it on the bottom of their library, then draws a card."

use super::*;
use crate::game::w5c_small::W5cSmallKinds;

/// The lane's text on a card (`LpPbExt::w5c_mod1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cMod1Ext {
    /// "If a [color] permanent, spell, or card not on the battlefield would be put into a graveyard,
    /// exile it instead." (WUBRG bits; Sanctifier en-Vec: black and red).
    pub exile_colors_instead: u8,
    /// "Delirium — ... attacks each combat if able."
    pub attacks_if_delirium: bool,
    /// Its "Exile N cards from your graveyard" ability cost (`Activated::exile_graveyard_card`,
    /// lane meta6's `exile_graveyard_n`) takes artifact cards only (Salvage Titan).
    pub exile_graveyard_artifacts: bool,
    /// "This creature enters with a +1/+1 counter on it for each instant and sorcery card exiled
    /// with it." (Murktide Regent's delve).
    pub counters_per_delved_instant_sorcery: bool,
    /// "As long as you have N or more life, damage that would reduce your life total to less than
    /// N reduces it to N instead." (Elderscale Wurm: 7; 0 for none).
    pub damage_floor: i32,
}

impl W5cMod1Ext {
    fn any(&self) -> bool {
        *self != W5cMod1Ext::default()
    }
}

/// A target check (`Filter::w5c_mod1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cMod1Check {
    /// No check (every existing filter).
    #[default]
    None,
    /// "other than a basic land card".
    NotBasicLandCard,
}

/// What a library search finds (`SearchFor::W5cMod1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod1Search {
    /// "an instant card or a card with flash".
    InstantOrFlash,
    /// A card of one of these kinds with mana value at most this.
    KindsMvAtMost(W5cSmallKinds, u32),
}

impl W5cMod1Search {
    /// Whether card `d` is found.
    pub fn matches(&self, d: &CardDef) -> bool {
        match *self {
            W5cMod1Search::InstantOrFlash => d.types.instant || d.keywords.has(Keywords::FLASH),
            W5cMod1Search::KindsMvAtMost(k, mv) => k.matches(d) && d.cost.mana_value() <= mv,
        }
    }
}

/// The lane's triggers ([`When::LaneW5cMod1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod1When {
    /// "Whenever a player casts a spell, if no colored mana was spent to cast it" (the spell in
    /// `extra`).
    AnyPlayerCastsNoColoredMana,
    /// "Whenever one or more permanent cards are put into your graveyard from anywhere while this
    /// creature has a -1/-1 counter on it" (Moonshadow): batched as the engine batches "one or
    /// more" triggers (`batch_trigger`), the counter checked as each card arrives.
    PermanentCardsToYourGraveyardWhileMinusCounter,
    /// "Whenever you activate a loyalty ability" (Way of the Paradox): as its costs are paid.
    YouActivateLoyaltyAbility,
    /// "Whenever an artifact you control enters, [return] this card from your graveyard" (Ovalchase
    /// Daredevil): fired for graveyard cards with `GrPcExt::graveyard_triggers`.
    GraveyardArtifactYouControlEnters,
    /// "Whenever you cast an Eldrazi creature spell with mana value 7 or greater, you may exile
    /// this card from your graveyard" (Kozilek's Return): fired for graveyard cards with
    /// `GrPcExt::graveyard_triggers`.
    GraveyardYouCastBigEldrazi,
    /// "Whenever an instant or sorcery card leaves your graveyard" (Murktide Regent): once per card.
    InstantOrSorceryCardLeavesYourGraveyard,
}

/// The lane's effects ([`Effect::LaneW5cMod1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod1Effect {
    /// Exile all cards of these colors (WUBRG bits) from all graveyards.
    ExileGraveyardCardsOfColors(u8),
    /// The card in `slot` (in a graveyard): search its owner's graveyard, hand and library for any
    /// number of cards with its name, exile them, that player shuffles.
    ExileSameNameFromGraveyardHandLibrary(u8),
    /// Counter the spell in `slot`; search its controller's graveyard, hand and library for any
    /// number of cards with its name, exile them, that player shuffles, then draws one for each card
    /// exiled from their hand.
    CounterExileSameNameFromGraveyardHandLibrary(u8),
    /// The `k`th player in turn order from the active player searches for a basic land card, puts
    /// it onto the battlefield, then shuffles.
    EachPlayerSearchesBasicLand(u8),
    /// The object in `slot` gains `a` or `b` (its controller's choice) until end of turn.
    KeywordChoice { slot: u8, a: Keywords, b: Keywords },
    /// Counter the spell in `extra` if no colored mana was spent to cast it.
    CounterExtraIfNoColoredMana,
    /// `base` damage to the target in `slot`, `more` instead if it has any of `colors` (WUBRG bits).
    DamageMoreIfColors {
        slot: u8,
        base: i32,
        more: i32,
        colors: u8,
    },
    /// Look at the hand of the player in `slot`; you may choose a nonland card from it; they put it
    /// on the bottom of their library, then draw a card.
    ChooseNonlandToBottomTheyDraw(u8),
    /// "Put a +1/+1 counter on each creature target player controls." (the player in `slot`).
    PlusCounterEachCreatureOfPlayer(u8),
    /// "exile this card from your graveyard. If you do, this card deals N damage to each creature."
    ExileSelfFromGraveyardThenDamageEachCreature(u8),
    /// "you may put a card an opponent owns from exile into that player's graveyard. If you do,
    /// target creature gets -3/-3 until end of turn." (the creature in `slot`; Wasteland Strangler).
    ProcessThenShrink(u8),
    /// "You can cast only one more spell this turn." (Irencrag Feat).
    OnlyOneMoreSpellThisTurn,
    /// "your life total becomes N" (Elderscale Wurm, behind an intervening "if").
    YourLifeBecomes(i32),
}

/// What a `LpPbWhy::W5cMod1` question is (public: every seat sees it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod1Ask {
    /// `Pick` another card with the searched name, or `No` to stop.
    SameName,
    /// `Mode(0)` for the first keyword, `Mode(1)` for the second.
    KeywordChoice,
    /// `Pick` a nonland card from the looked-at hand, or `No`.
    HandToBottom,
    /// Wasteland Strangler: a card an opponent owns in exile, or `No`.
    ExileToGraveyard,
}

/// A same-name search in progress.
#[derive(Clone, Debug, Default)]
pub struct W5cMod1Search0 {
    /// The player searching.
    pub searcher: PlayerId,
    /// The player whose zones are searched.
    pub victim: PlayerId,
    /// The name searched for.
    pub name: String,
    /// The cards chosen so far.
    pub chosen: Vec<ObjId>,
    /// Draw a card for each card exiled from the hand.
    pub draw: bool,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMod1State {
    /// A card with the lane's text is in the game (never cleared).
    pub on: bool,
    /// The same-name search in progress.
    pub search: Option<W5cMod1Search0>,
    /// The keyword choice in progress: the object (and its zone-change count) and the two keywords.
    pub keyword: Option<(ObjId, u32, Keywords, Keywords)>,
    /// The hand being looked at (Vendilion Clique): its owner and the player looking.
    pub hand: Option<(PlayerId, PlayerId)>,
    /// Wasteland Strangler's "if you do": its target (and zone-change count).
    pub shrink: Option<(ObjId, u32)>,
    /// "You can cast only one more spell this turn." (Irencrag Feat): the player, the turn, and how
    /// many spells they may have cast that turn in all.
    pub spell_limits: Vec<(PlayerId, u32, u32)>,
    /// Murktide Regent: the spell (and its zone-change count on the stack) and how many instant and
    /// sorcery cards its delve exiled.
    pub delved: Vec<(ObjId, u32, i32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5cmod1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cmod1.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_mod1.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cMod1(_)))
        });
    }

    /// Whether graveyard card `c` can pay `id`'s "Exile N cards from your graveyard" cost.
    pub(super) fn w5cmod1_graveyard_cost_ok(&self, id: ObjId, c: ObjId) -> bool {
        !self.def_of(id).lp_pb.w5c_mod1.exile_graveyard_artifacts || self.def_of(c).types.artifact
    }

    fn w5cmod1_ask(&mut self, p: PlayerId, source: ObjId, k: W5cMod1Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cMod1(k),
            },
        );
    }

    // ---- exiled instead of a graveyard ----

    /// Whether `id`, headed for a graveyard, is exiled instead by a permanent with
    /// [`W5cMod1Ext::exile_colors_instead`].
    pub(super) fn w5cmod1_exiled_instead(&self, id: ObjId) -> bool {
        let mask = self
            .battlefield
            .iter()
            .filter(|&&x| !self.lost_abilities(x))
            .fold(0u8, |m, &x| {
                m | self.def_of(x).lp_pb.w5c_mod1.exile_colors_instead
            });
        if mask == 0 {
            return false;
        }
        let c = self.colors_of(id);
        (0..5).any(|i| mask & (1 << i) != 0 && c[i])
    }

    // ---- attacks each combat if able ----

    /// Whether creature `c` attacks each combat if able by this lane's text.
    pub(super) fn w5cmod1_must_attack(&self, c: ObjId) -> bool {
        self.w5cmod1.on
            && self.def_of(c).lp_pb.w5c_mod1.attacks_if_delirium
            && !self.lost_abilities(c)
            && self.graveyard_card_types(self.obj(c).controller) >= 4
    }

    // ---- target checks ----

    /// Whether `id` passes `check`.
    pub(super) fn w5cmod1_check(&self, check: W5cMod1Check, id: ObjId) -> bool {
        match check {
            W5cMod1Check::None => true,
            W5cMod1Check::NotBasicLandCard => {
                let t = self.def_of(id).types;
                !(t.basic && t.land)
            }
        }
    }

    // ---- casting ----

    /// `p` cast `card`: "Whenever a player casts a spell, if no colored mana was spent to cast it".
    pub(super) fn w5cmod1_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.types_of(card).creature
            && self.has_subtype(card, "Eldrazi")
            && self.def_of(card).cost.mana_value() >= 7
        {
            self.grpc7_fire_graveyard(
                p,
                When::LaneW5cMod1(W5cMod1When::GraveyardYouCastBigEldrazi),
                None,
            );
        }
        if self.colors_spent(card) != 0 {
            return;
        }
        let mut q = p;
        for _ in 0..self.n_players() {
            let before = self.triggered.len();
            self.fire(
                q,
                When::LaneW5cMod1(W5cMod1When::AnyPlayerCastsNoColoredMana),
                None,
            );
            for t in &mut self.triggered[before..] {
                t.extra = Some(card); // "that spell"
            }
            q = self.next_seat(q);
        }
    }

    /// Whether `p` can't cast another spell this turn (Irencrag Feat; read by `cant_cast_now`).
    pub(super) fn w5cmod1_cast_locked(&self, p: PlayerId) -> bool {
        (self.w5cmod1.spell_limits.iter())
            .any(|&(q, t, n)| q == p && t == self.turn && self.spells_cast[p] >= n)
    }

    /// Spell `card`'s delve just exiled `self.exile[before..]`: Murktide Regent counts the instant
    /// and sorcery cards.
    pub(super) fn w5cmod1_delved(&mut self, card: ObjId, before: usize) {
        if !self
            .def_of(card)
            .lp_pb
            .w5c_mod1
            .counters_per_delved_instant_sorcery
        {
            return;
        }
        let n = (self.exile.get(before..).unwrap_or(&[]).iter())
            .filter(|&&c| {
                let t = self.def_of(c).types;
                t.instant || t.sorcery
            })
            .count() as i32;
        let zcc = self.obj(card).zcc;
        self.w5cmod1.delved.retain(|e| e.0 != card);
        self.w5cmod1.delved.push((card, zcc, n));
    }

    /// The +1/+1 counters `id` enters with for the cards exiled with it (it was that spell: one zone
    /// change from the stack).
    pub(super) fn w5cmod1_enter_bonus(&mut self, id: ObjId) -> i32 {
        let Some(i) = self.w5cmod1.delved.iter().position(|e| e.0 == id) else {
            return 0;
        };
        let (_, zcc, n) = self.w5cmod1.delved.remove(i);
        if self.obj(id).zcc == zcc + 1 && self.def_of(id).lp_pb.w5c_mod1.counters_per_delved_instant_sorcery {
            n
        } else {
            0
        }
    }

    /// Card `id` just left `owner`'s graveyard: Murktide Regent's trigger.
    pub(super) fn w5cmod1_left_graveyard(&mut self, id: ObjId, owner: PlayerId) {
        let t = self.def_of(id).types;
        if t.instant || t.sorcery {
            self.fire(
                owner,
                When::LaneW5cMod1(W5cMod1When::InstantOrSorceryCardLeavesYourGraveyard),
                None,
            );
        }
    }

    /// Life `p` loses from `loss` damage, with Elderscale Wurm's floor.
    pub(super) fn w5cmod1_damage_loss(&self, p: PlayerId, loss: i32) -> i32 {
        let life = self.players[p].life;
        let floor = (self.permanents(p))
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).lp_pb.w5c_mod1.damage_floor)
            .filter(|&n| n > 0 && life >= n)
            .max();
        match floor {
            Some(n) => loss.min(life - n),
            None => loss,
        }
    }

    /// `p` just activated a loyalty ability (its costs paid).
    pub(super) fn w5cmod1_loyalty_activated(&mut self, p: PlayerId) {
        self.fire(p, When::LaneW5cMod1(W5cMod1When::YouActivateLoyaltyAbility), None);
    }

    /// Card `id` was just put into its owner's graveyard (from anywhere else).
    pub(super) fn w5cmod1_to_graveyard(&mut self, id: ObjId) {
        if self.is_token(id) || !self.def_of(id).types.is_permanent() {
            return;
        }
        let owner = self.obj(id).owner;
        let when = When::LaneW5cMod1(W5cMod1When::PermanentCardsToYourGraveyardWhileMinusCounter);
        for x in self.permanents(owner).collect::<Vec<_>>() {
            if self.obj(x).controller != owner || self.obj(x).counters >= 0 || self.lost_abilities(x) {
                continue;
            }
            let ns: Vec<usize> = (self.def_of(x).triggers.iter().enumerate())
                .filter(|(_, t)| t.when == when)
                .map(|(n, _)| n)
                .collect();
            for n in ns {
                self.batch_trigger(x, n, owner);
            }
        }
    }

    // ---- effects ----

    pub(super) fn w5cmod1_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMod1Effect) {
        let (src, p) = (item.source, item.controller);
        // An effect-only card turns the lane on here, so determinize pins what it chooses from.
        self.w5cmod1.on = true;
        match e {
            W5cMod1Effect::ExileGraveyardCardsOfColors(mask) => {
                let cards: Vec<ObjId> = self
                    .seats()
                    .flat_map(|q| self.players[q].graveyard.clone())
                    .filter(|&c| {
                        let col = self.colors_of(c);
                        (0..5).any(|i| mask & (1 << i) != 0 && col[i])
                    })
                    .collect();
                for c in cards {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            W5cMod1Effect::ExileSameNameFromGraveyardHandLibrary(slot) => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let (name, owner) = (self.def_of(card).name.clone(), self.obj(card).owner);
                self.w5cmod1_begin_search(p, src, owner, name, false);
            }
            W5cMod1Effect::CounterExileSameNameFromGraveyardHandLibrary(slot) => {
                let Some(spell) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let (name, controller) = (self.def_of(spell).name.clone(), self.obj(spell).controller);
                self.run_effect(item, legal, Effect::Counter(slot));
                self.w5cmod1_begin_search(p, src, controller, name, true);
            }
            W5cMod1Effect::EachPlayerSearchesBasicLand(k) => {
                if k as usize >= self.n_players() {
                    return;
                }
                let mut q = self.active;
                for _ in 0..k {
                    q = self.next_seat(q);
                }
                self.ask(
                    q,
                    Decision::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: false },
                        left: 1,
                    },
                );
            }
            W5cMod1Effect::KeywordChoice { slot, a, b } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w5cmod1.keyword = Some((x, self.obj(x).zcc, a, b));
                self.w5cmod1_ask(p, src, W5cMod1Ask::KeywordChoice);
            }
            W5cMod1Effect::CounterExtraIfNoColoredMana => {
                let Some(id) = item.extra else {
                    return;
                };
                if self.colors_spent(id) != 0 {
                    return;
                }
                if let Some(pos) = self
                    .items
                    .iter()
                    .position(|i| i.kind == StackKind::Spell && i.source == id)
                {
                    if !self.uncounterable(id) {
                        let countered = self.items.remove(pos);
                        self.leave_stack(id, countered.flashback);
                    }
                }
            }
            W5cMod1Effect::DamageMoreIfColors {
                slot,
                base,
                more,
                colors,
            } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let c = self.colors_of(x);
                let amount = if (0..5).any(|i| colors & (1 << i) != 0 && c[i]) {
                    more
                } else {
                    base
                };
                let hit = Effect::Damage {
                    amount,
                    kicked: None,
                    to: Recipient::Target(slot),
                };
                self.run_effect(item, legal, hit);
            }
            W5cMod1Effect::ExileSelfFromGraveyardThenDamageEachCreature(n) => {
                if self.obj(src).zone != Zone::Graveyard {
                    return;
                }
                self.move_to(src, Zone::Exile);
                let hit = Effect::Damage {
                    amount: n as i32,
                    kicked: None,
                    to: Recipient::EachCreature {
                        without_flying: false,
                    },
                };
                self.run_effect(item, legal, hit);
            }
            W5cMod1Effect::ProcessThenShrink(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.w5cmod1_processable(p).is_empty() {
                    return;
                }
                self.w5cmod1.shrink = Some((c, self.obj(c).zcc));
                self.w5cmod1_ask(p, src, W5cMod1Ask::ExileToGraveyard);
            }
            W5cMod1Effect::YourLifeBecomes(n) => {
                let life = self.players[p].life;
                if life < n {
                    self.gain_life(p, n - life);
                } else if life > n {
                    self.lose_life(p, life - n);
                }
            }
            W5cMod1Effect::OnlyOneMoreSpellThisTurn => {
                let (turn, n) = (self.turn, self.spells_cast[p] + 1);
                self.w5cmod1.spell_limits.retain(|e| e.1 == turn);
                self.w5cmod1.spell_limits.push((p, turn, n));
            }
            W5cMod1Effect::PlusCounterEachCreatureOfPlayer(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    for c in self.creatures(q).collect::<Vec<_>>() {
                        self.add_counters(c, 1);
                    }
                }
            }
            W5cMod1Effect::ChooseNonlandToBottomTheyDraw(slot) => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                self.w5cmod1.hand = Some((q, p));
                if self.w5cmod1_hand_options().is_empty() {
                    self.w5cmod1.hand = None;
                } else {
                    self.w5cmod1_ask(p, src, W5cMod1Ask::HandToBottom);
                }
            }
        }
    }

    // ---- the same-name search ----

    fn w5cmod1_begin_search(&mut self, p: PlayerId, src: ObjId, victim: PlayerId, name: String, draw: bool) {
        self.w5cmod1.search = Some(W5cMod1Search0 {
            searcher: p,
            victim,
            name,
            chosen: Vec::new(),
            draw,
        });
        self.w5cmod1_next_same_name(src);
    }

    /// The cards the search may still pick: in the victim's graveyard, hand and library, with the
    /// name, not chosen yet.
    fn w5cmod1_same_name_options(&self) -> Vec<ObjId> {
        let Some(s) = &self.w5cmod1.search else {
            return Vec::new();
        };
        let pl = &self.players[s.victim];
        pl.graveyard
            .iter()
            .chain(&pl.hand)
            .chain(&pl.library)
            .copied()
            .filter(|c| !s.chosen.contains(c) && self.def_of(*c).name == s.name)
            .collect()
    }

    fn w5cmod1_next_same_name(&mut self, src: ObjId) {
        let Some(p) = self.w5cmod1.search.as_ref().map(|s| s.searcher) else {
            return;
        };
        if self.w5cmod1_same_name_options().is_empty() {
            self.w5cmod1_finish_search();
        } else {
            self.w5cmod1_ask(p, src, W5cMod1Ask::SameName);
        }
    }

    /// Exiles the chosen cards together, the victim shuffles, then draws for each from their hand.
    fn w5cmod1_finish_search(&mut self) {
        let Some(s) = self.w5cmod1.search.take() else {
            return;
        };
        let mut from_hand = 0;
        for c in s.chosen {
            let z = self.obj(c).zone;
            if matches!(z, Zone::Graveyard | Zone::Hand | Zone::Library) && self.obj(c).owner == s.victim {
                if z == Zone::Hand {
                    from_hand += 1;
                }
                self.move_to(c, Zone::Exile);
            }
        }
        self.shuffle_library(s.victim);
        if s.draw {
            for _ in 0..from_hand {
                self.draw(s.victim);
            }
        }
    }

    // ---- Vendilion Clique ----

    /// The cards in exile an opponent of `p` owns.
    fn w5cmod1_processable(&self, p: PlayerId) -> Vec<ObjId> {
        self.exile
            .iter()
            .copied()
            .filter(|&c| self.obj(c).owner != p)
            .collect()
    }

    fn w5cmod1_hand_options(&self) -> Vec<ObjId> {
        let Some((q, _)) = self.w5cmod1.hand else {
            return Vec::new();
        };
        self.players[q]
            .hand
            .iter()
            .copied()
            .filter(|&c| !self.def_of(c).types.land)
            .collect()
    }

    // ---- questions ----

    pub(super) fn w5cmod1_legal(&self, p: PlayerId, k: W5cMod1Ask) -> Vec<Action> {
        match k {
            W5cMod1Ask::ExileToGraveyard => self
                .w5cmod1_processable(p)
                .into_iter()
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
            W5cMod1Ask::SameName => self
                .w5cmod1_same_name_options()
                .into_iter()
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
            W5cMod1Ask::KeywordChoice => vec![Action::Mode(0), Action::Mode(1)],
            W5cMod1Ask::HandToBottom => self
                .w5cmod1_hand_options()
                .into_iter()
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
        }
    }

    pub(super) fn w5cmod1_decide(&mut self, source: ObjId, p: PlayerId, k: W5cMod1Ask, a: Action) {
        match k {
            W5cMod1Ask::ExileToGraveyard => {
                let Some((x, zcc)) = self.w5cmod1.shrink.take() else {
                    return;
                };
                let Action::Pick(c) = a else {
                    return;
                };
                if self.obj(c).zone != Zone::Exile || self.obj(c).owner == p {
                    return;
                }
                self.move_to(c, Zone::Graveyard); // its owner's
                if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: -3,
                        toughness: -3,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W5cMod1Ask::SameName => match a {
                Action::Pick(c) => {
                    if let Some(s) = self.w5cmod1.search.as_mut() {
                        s.chosen.push(c);
                    }
                    self.w5cmod1_next_same_name(source);
                }
                _ => self.w5cmod1_finish_search(),
            },
            W5cMod1Ask::KeywordChoice => {
                let Some((x, zcc, ka, kb)) = self.w5cmod1.keyword.take() else {
                    return;
                };
                if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
                    let keywords = if a == Action::Mode(1) { kb } else { ka };
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords,
                        dies: None,
                    });
                }
            }
            W5cMod1Ask::HandToBottom => {
                let Some((q, _)) = self.w5cmod1.hand.take() else {
                    return;
                };
                if let Action::Pick(c) = a {
                    if self.obj(c).zone == Zone::Hand && self.obj(c).owner == q {
                        self.put_on_bottom(c);
                        self.draw(q);
                    }
                }
            }
        }
    }

    /// What determinize must leave where it is for `viewer`: the cards the search chose so far (for
    /// the searcher), the hand being looked at (for the player looking).
    pub(super) fn w5cmod1_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        let mut v = Vec::new();
        if let Some(s) = self.w5cmod1.search.as_ref().filter(|s| s.searcher == viewer) {
            v.extend(&s.chosen);
        }
        if let Some((q, looker)) = self.w5cmod1.hand {
            if looker == viewer {
                v.extend(&self.players[q].hand);
            }
        }
        v
    }
}
