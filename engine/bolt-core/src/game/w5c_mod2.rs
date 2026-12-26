//! Push 5 core, lane mod2: the pieces the parked Modern meta cards ask for. Nothing here is read by a
//! card that doesn't opt in, so no existing card or game changes; every choice is the player's,
//! through decisions that already exist (`Decision::LpPbAsk` with `LpPbWhy::W5cMod2`, answered with
//! `Pick`).
//!
//! - **Library searches** (CR 701.23), all through the engine's one place a search is asked
//!   (`Game::ask`, where Stranglehold and Leonin Arbiter are checked too):
//!   - [`W5cMod2Ext::opponents_cant_search_own`] (Ashiok, Dream Render): "Spells and abilities your
//!     opponents control can't cause their controller to search their library." A search of `p`'s
//!     own library, asked while a spell or ability `p` controls resolves (or outside any
//!     resolution), while an opponent of `p` controls one, finds nothing, as Stranglehold's does:
//!     the rest of the spell or ability still happens, "then shuffle" included. A search an
//!     Ashiok controller's spell makes an opponent do (Path to Exile) isn't stopped.
//!   - [`W5cMod2Effect::NoSearchesThisTurn`] (Shadow of Doubt): "Players can't search libraries
//!     this turn." Every search, of any library, finds nothing until the turn ends.
//!   - [`W5cMod2Ext::alt_cost_if_opponent_searched`] (Archive Trap): "If an opponent searched their
//!     library this turn, you may pay {0} rather than pay this spell's mana cost." A player searched
//!     their library when a search of it was asked of them and nothing stopped it (a search that
//!     finds nothing because it can't be made isn't one).
//! - **Nonbasic lands are Islands** ([`W5cMod2Ext::nonbasic_lands_are_islands`], Harbinger of the
//!   Seas): Blood Moon's land-type effect (game/w4c_landtypes.rs, CR 305.7, 613.1d) with Island and
//!   {U}. With both in play the newest one wins (CR 613.7: neither depends on the other). Harbinger's
//!   effect applies in layer 4, before an ability-removing effect (layer 6) is applied, so a
//!   Harbinger that lost its abilities still makes them Islands (CR 613.1, 613.6).
//! - **Statics**: [`W5cMod2Ext::protection_from_colored_spells`] (Emrakul, the Aeons Torn: CR
//!   702.16, from a colored spell or copy of one only, not an ability whose source is that spell
//!   (a cast trigger): its targets in `Game::slot_ok`, its damage in `Game::deal_damage`);
//!   [`W5cMod2Ext::spells_only_own_turn`] (Dosan: in `Game::cant_cast_now`, so every way to cast is
//!   covered).
//! - **"When that creature dies this turn"** about the creature's controller as it died
//!   ([`W5cMod2Ext::delayed_dies_about_controller`], Searing Blood), read by
//!   [`W5cMod2Effect::DamageAboutPlayer`].
//! - **Vengevine** ([`W5cMod2Ext::returns_on_second_creature_spell`]): a trigger from the
//!   graveyard as its owner casts their second creature spell of the turn (counted from the game's
//!   start for every player once such a card is in the game; copies aren't cast).
//! - **Roiling Vortex** ([`W5cMod2Ext::punishes_free_spells`]): a trigger about the caster of a
//!   spell no mana was spent on; "your opponents can't gain life this turn" per player and turn,
//!   in `Game::gain_life`.
//! - **Mistcaller**: Containment Priest's replacement (`Game::move_to`) for the rest of the turn.
//! - **Descend** (CR 700.13): the turn a permanent card last went to each player's graveyard;
//!   [`W5cMod2Ext::last_mode_needs_descended`] offers a modal card's last mode (both) only then.
//! - **Gained leave trigger** (Thief of Existence): a spell gains "when this creature leaves the
//!   battlefield" for the permanent it becomes (CR 400.7a), fired from `Game::zone_triggers_once`.
//! - **Opening-hand reveals** ([`W5cMod2Ext::opening_hand_reveal`], the Chancellors): asked as
//!   pregame actions (CR 103.6) in seat order with lane meta2's; a `Yes` sets up the delayed
//!   trigger for the game's first upkeep or the revealer's first precombat main phase.
//! - **Cards leaving a graveyard** ([`W5cMod2Ext::artifact_or_creature_cards_leave_graveyard`],
//!   Dredger's Insight): once per batch on any turn, flushed with the game's other graveyard
//!   batches (`Game::flush_graveyard_leaves`).
//! - **Counts** ([`W5cMod2Count`], `W3cACount::W5cMod2`; lane D's `W3cDCount::W5cMod2` for cost
//!   reductions): domain, and "each land your opponents control that could produce {C}" (CR 106.7:
//!   any mana ability it has, ignoring costs and whether it's tapped).
//! - **Scope** `Scope::W5cMod2OtherYourAnyOf`: "Each other creature you control that's a Cat,
//!   Elemental, Nightmare, Dinosaur, or Beast", each counted once.
//! - **Effects** ([`Effect::LaneW5cMod2`] with a [`W5cMod2Effect`]).

use super::*;

/// The lane's text on a card (`LpPbExt::w5c_mod2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cMod2Ext {
    /// "Nonbasic lands are Islands." (Harbinger of the Seas)
    pub nonbasic_lands_are_islands: bool,
    /// "Spells and abilities your opponents control can't cause their controller to search their
    /// library." (Ashiok, Dream Render)
    pub opponents_cant_search_own: bool,
    /// "If an opponent searched their library this turn, you may pay {0} rather than pay this
    /// spell's mana cost." (Archive Trap; its `alt_cost` is {0})
    pub alt_cost_if_opponent_searched: bool,
    /// "Protection from spells that are one or more colors" (Emrakul, the Aeons Torn): from a
    /// colored spell (or copy of one) on the stack, not from abilities or permanents.
    pub protection_from_colored_spells: bool,
    /// Its `Effect::DelayedWhenSlotDiesThisTurn` trigger is about the creature's controller as it
    /// died (`StackItem::about`), for [`W5cMod2Effect::DamageAboutPlayer`] (Searing Blood).
    pub delayed_dies_about_controller: bool,
    /// "Players can cast spells only during their own turns." (Dosan the Falling Leaf)
    pub spells_only_own_turn: bool,
    /// "Whenever you cast a spell, if it's the second creature spell you cast this turn, you may
    /// return this card from your graveyard to the battlefield." (Vengevine): its first
    /// `When::Never` trigger fires from its owner's graveyard then.
    pub returns_on_second_creature_spell: bool,
    /// "Whenever a player casts a spell, if no mana was spent to cast that spell, [this] deals N
    /// damage to that player." (Roiling Vortex): its first `When::Never` trigger, about the caster.
    pub punishes_free_spells: bool,
    /// Its last mode (both) only if its caster descended this turn (Molten Collapse: "Choose one. If
    /// you descended this turn, you may choose both instead.").
    pub last_mode_needs_descended: bool,
    /// "You may reveal this card from your opening hand. If you do, at [`W5cMod2Opening`], [its
    /// trigger N]." (the Chancellors)
    pub opening_hand_reveal: Option<(u8, W5cMod2Opening)>,
    /// "Whenever one or more artifact and/or creature cards leave your graveyard, [its trigger N]."
    /// (Dredger's Insight: any turn, once per batch)
    pub artifact_or_creature_cards_leave_graveyard: Option<u8>,
}

/// When an opening-hand reveal's delayed trigger happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod2Opening {
    /// "at the beginning of the first upkeep" (the game's first, whoever's turn it is: Chancellor
    /// of the Dross)
    GameFirstUpkeep,
    /// "at the beginning of your first main phase of the game" (Chancellor of the Tangle)
    YourFirstMainPhase,
}

impl W5cMod2Ext {
    fn any(&self) -> bool {
        self.nonbasic_lands_are_islands
            || self.opponents_cant_search_own
            || self.alt_cost_if_opponent_searched
            || self.protection_from_colored_spells
            || self.delayed_dies_about_controller
            || self.spells_only_own_turn
            || self.returns_on_second_creature_spell
            || self.punishes_free_spells
            || self.last_mode_needs_descended
            || self.opening_hand_reveal.is_some()
            || self.artifact_or_creature_cards_leave_graveyard.is_some()
    }
}

/// The lane's counts (`W3cACount::W5cMod2`), for player "you".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod2Count {
    /// Domain: the basic land types among lands you control.
    Domain,
    /// Lands your opponents control that could produce {C}.
    OpponentLandsMakingColorless,
    /// The cards exiled with the source (`Game::exiled_with`) still in exile, while it stays the
    /// same object (Unlicensed Hearse).
    ExiledWithSource,
    /// The life your opponents have lost this turn, in all (Bloodsoaked Insight).
    OpponentsLifeLostThisTurn,
}

/// The lane's effects ([`Effect::LaneW5cMod2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod2Effect {
    /// "Players can't search libraries this turn."
    NoSearchesThisTurn,
    /// "Target opponent exiles a creature or planeswalker they control with the greatest mana value
    /// among creatures and planeswalkers they control." (the opponent in this target slot chooses
    /// among the tied ones)
    OpponentExilesGreatestMv(u8),
    /// "Put it on the bottom of its owner's library": the source, from the graveyard it was put
    /// into (a dies trigger), if it's still that card there.
    SourceFromGraveyardToBottom,
    /// "Shuffle this artifact and your graveyard into their owner's library." (the source only if
    /// it's still on the battlefield; your graveyard either way)
    ShuffleSourceAndGraveyardIntoLibrary,
    /// The source deals this much damage to the player the trigger is about (`StackItem::about`;
    /// Searing Blood's "the creature's controller").
    DamageAboutPlayer(i32),
    /// "[Who] reveals the top card of their library. If it's a land card, that player puts it into
    /// their hand." (Goblin Guide: the defending player)
    RevealTopLandToHand(Who),
    /// "[Who] reveals cards from the top of their library until they reveal a land card, then puts
    /// those cards into their graveyard." (every card revealed, the land included; all of them if
    /// there's no land)
    RevealUntilLandToGraveyard(Who),
    /// "Artifacts you control become artifact creatures with base power and toughness P/T until end
    /// of turn." (the artifacts you control as it resolves, CR 611.2c; artifact creatures too)
    ArtifactsBecomeCreaturesEot(i32, i32),
    /// Return the source from its owner's graveyard to the battlefield, if it's still the card the
    /// trigger came from.
    ReturnSourceFromGraveyard,
    /// "Your opponents can't gain life this turn." (the controller's opponents as it resolves)
    OpponentsCantGainLifeThisTurn,
    /// "Until end of turn, if a nontoken creature would enter and it wasn't cast, exile it instead."
    /// (Mistcaller: Containment Priest's replacement for the rest of the turn)
    ExileUncastCreaturesThisTurn,
    /// "Shuffle [the source] and target creature (slot) into their owners' libraries." The source
    /// goes only if it's still the same object on the battlefield.
    ShuffleSourceAndTargetIntoLibraries(u8),
    /// "Sacrifice [the source] unless you pay N {E}." (Static Prison): `Yes` pays, `No` sacrifices;
    /// with fewer than N {E} it's sacrificed. Nothing if it's no longer the same object.
    SacrificeSourceUnlessPayEnergy(u32),
    /// "The creature in slot `from` deals damage equal to its power to [the target in slot `to`].
    /// Then sacrifice it." (Burn Together: both only if the creature is still a legal target; the
    /// sacrifice even if the other target is gone)
    SlotDamagesTargetThenSacrificeIt { from: u8, to: u8 },
    /// "If you do [the target in `slot` was exiled by this], [the source spell] gains 'When this
    /// creature leaves the battlefield, [its trigger `trigger`]'" (Thief of Existence). The ability
    /// carries over to the permanent the spell becomes (CR 400.7a).
    GainLeaveTriggerIfExiled { slot: u8, trigger: usize },
    /// "Mill N cards. You may put an artifact, creature, or land card from among the milled cards
    /// into your hand."
    MillMayTakeArtifactCreatureOrLand(u8),
    /// "Put each creature card exiled with [the source, sacrificed to pay for this] onto the
    /// battlefield under your control with a flying counter on it. Each of them is a 1/1 Spirit in
    /// addition to its other types." (Ghost Vacuum)
    ExiledWithSacrificedSourceReturnAsSpirits,
    /// "You may sacrifice a [subtype]. When you do, [the source's trigger `trigger`]." (Sorin,
    /// Imperious Bloodlord: a reflexive trigger, its targets chosen as it's put on the stack)
    MaySacrificeSubtypeThen { subtype: &'static str, trigger: usize },
    /// "You may put a [subtype] creature card from your hand onto the battlefield."
    MayPutSubtypeCreatureFromHand(&'static str),
}

/// What a `LpPbWhy::W5cMod2` question is (public: every seat sees it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod2Ask {
    /// `Pick` an artifact, creature or land card milled by this effect to put into your hand, or
    /// `No`.
    TakeMilled,
    /// Pregame: `Yes` reveals this card from the opening hand, `No` doesn't.
    RevealFromOpeningHand(ObjId),
    /// `Pick` a permanent of this subtype you control to sacrifice, then the source's trigger
    /// `trigger` (reflexive); or `No`.
    SacrificeSubtype { subtype: &'static str, trigger: usize },
    /// `Pick` a creature card of this subtype in your hand to put onto the battlefield, or `No`.
    PutFromHand(&'static str),
    /// `Yes` pays this much {E}, `No` sacrifices the source.
    PayEnergyOrSacrifice(u32),
    /// `Pick` the creature or planeswalker with the greatest mana value to exile.
    ExileGreatestMv,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMod2State {
    /// Some card in the game has a [`W5cMod2Ext`] piece, or a lane effect that needs the search
    /// hook has resolved (never cleared).
    pub on: bool,
    /// The turn "players can't search libraries this turn" applies to (0: none).
    pub no_search_turn: u32,
    /// The last turn each player searched their library (0: never).
    pub searched_turn: Seats<u32>,
    /// Creature spells each player has cast: (turn, how many that turn).
    pub creature_spells: Seats<(u32, u8)>,
    /// The turn each player can't gain life (0: none).
    pub no_gain_turn: Seats<u32>,
    /// The turn uncast nontoken creatures are exiled instead of entering (0: none).
    pub mist_turn: u32,
    /// The last turn a permanent card was put into each player's graveyard (descend, CR 700.13).
    pub descended_turn: Seats<u32>,
    /// Gained "when this leaves the battlefield" triggers: (the permanent, its zcc on the
    /// battlefield, the trigger).
    pub leave_triggers: Vec<(ObjId, u32, usize)>,
    /// The cards whose opening-hand reveal has been asked.
    pub reveal_asked: Vec<ObjId>,
    /// Revealed cards' delayed triggers: (card, trigger, controller, when).
    pub opening_delayed: Vec<(ObjId, usize, PlayerId, W5cMod2Opening)>,
    /// Artifact or creature cards left each player's graveyard since triggers were last put on the
    /// stack.
    pub aoc_left_pending: Seats<bool>,
    /// The cards the resolving mill put into the graveyard, with their zcc there.
    pub milled: Vec<(ObjId, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5cmod2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let faces = || std::iter::once(d).chain(d.back.as_deref());
        let on = faces().any(|f| f.lp_pb.w5c_mod2.any());
        let islands = faces().any(|f| f.lp_pb.w5c_mod2.nonbasic_lands_are_islands);
        self.w5cmod2.on |= on;
        if islands {
            // Blood Moon's land-type machinery (game/w4c_landtypes.rs) is what applies it.
            self.landtypes_moon_seen = true;
            self.landtypes_loss_seen = true;
        }
    }

    fn w5cmod2_ext(&self, id: ObjId) -> &W5cMod2Ext {
        &self.def_of(id).lp_pb.w5c_mod2
    }

    /// `W3cACount::W5cMod2` for player `you`.
    pub(super) fn w5cmod2_count(&self, c: W5cMod2Count, you: PlayerId, source: ObjId) -> i32 {
        match c {
            W5cMod2Count::OpponentsLifeLostThisTurn => {
                self.opponents(you).map(|q| self.life_lost_now(q).max(0)).sum()
            }
            W5cMod2Count::ExiledWithSource => {
                let zcc = self.obj(source).zcc;
                self.exiled_with
                    .iter()
                    .filter(|e| (e.0, e.1) == (source, zcc))
                    .filter(|e| {
                        let o = self.obj(e.2);
                        o.zone == Zone::Exile && o.zcc == e.3
                    })
                    .count() as i32
            }
            W5cMod2Count::Domain => i32::from(self.lppa_domain(you)),
            W5cMod2Count::OpponentLandsMakingColorless => self
                .opponents(you)
                .flat_map(|q| self.permanents(q).collect::<Vec<_>>())
                .filter(|&l| self.types_of(l).land && self.w5cmod2_could_make_colorless(l))
                .count() as i32,
        }
    }

    /// Whether land `l` could produce {C} (CR 106.7): its own mana abilities, and Reflecting Pool's
    /// "any type that a land you control could produce" through its controller's other lands.
    fn w5cmod2_could_make_colorless(&self, l: ObjId) -> bool {
        if self.land_could_produce(l).colorless {
            return true;
        }
        let d = self.def_of(l);
        if !d.mana_own_land_colors || self.lost_abilities(l) || self.blood_mooned(l) {
            return false;
        }
        let c = self.obj(l).controller;
        self.permanents(c)
            .any(|x| x != l && self.types_of(x).land && self.land_could_produce(x).colorless)
    }

    // ---- nonbasic lands are Islands ----

    /// Whether `x` on the battlefield sets nonbasic lands' type to Island now.
    pub(super) fn w5cmod2_islands_source(&self, x: ObjId) -> bool {
        self.w5cmod2_ext(x).nonbasic_lands_are_islands
    }

    // ---- statics ----

    /// Emrakul, the Aeons Torn: `id` has protection from `source`, a colored spell.
    pub(super) fn w5cmod2_spell_protected(&self, id: ObjId, source: ObjId) -> bool {
        self.w5cmod2_ext(id).protection_from_colored_spells
            && self.obj(id).zone == Zone::Battlefield
            && !self.lost_abilities(id)
            && self.obj(source).zone == Zone::Stack
            && self.colors_of(source).iter().any(|&c| c)
    }

    /// A spell or a copy of one, not an ability (a cast trigger's source is the spell too).
    pub(super) fn w5cmod2_is_spell(item: &StackItem) -> bool {
        matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
    }

    /// Damage from `source` is dealt by the spell `source` itself as it resolves.
    pub(super) fn w5cmod2_damage_from_spell(&self, source: ObjId) -> bool {
        self.resolving
            .as_ref()
            .is_some_and(|r| r.item.source == source && Game::w5cmod2_is_spell(&r.item))
    }

    /// Dosan the Falling Leaf: a player can cast spells only during their own turn.
    pub(super) fn w5cmod2_only_own_turn(&self, p: PlayerId) -> bool {
        self.active != p
            && self
                .battlefield
                .iter()
                .any(|&x| self.w5cmod2_ext(x).spells_only_own_turn && !self.lost_abilities(x))
    }

    /// Searing Blood: whether `src`'s "when that creature dies this turn" trigger is about the
    /// creature's controller.
    pub(super) fn w5cmod2_dies_about_controller(&self, src: ObjId) -> bool {
        self.w5cmod2_ext(src).delayed_dies_about_controller
    }

    // ---- spells cast ----

    /// `p` cast a creature spell: Vengevine's trigger from `p`'s graveyard on the second this turn.
    pub(super) fn w5cmod2_creature_spell_cast(&mut self, p: PlayerId) {
        let turn = self.turn;
        let (t, n) = self.w5cmod2.creature_spells[p];
        let n = if t == turn { n.saturating_add(1) } else { 1 };
        self.w5cmod2.creature_spells[p] = (turn, n);
        if n != 2 {
            return;
        }
        for c in self.players[p].graveyard.clone() {
            let d = self.def_of(c);
            if !d.lp_pb.w5c_mod2.returns_on_second_creature_spell || self.obj(c).owner != p {
                continue;
            }
            if let Some(k) = d.triggers.iter().position(|t| t.when == When::Never) {
                let zcc = self.obj(c).zcc;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k),
                    source_zcc: Some(zcc),
                    ..Game::casting(c, p)
                });
            }
        }
    }

    /// `p` cast a spell: Roiling Vortex's trigger, about `p`, if no mana was spent on it.
    pub(super) fn w5cmod2_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.obj(card).mana_spent != 0 {
            return;
        }
        for x in self.battlefield.clone() {
            let d = self.def_of(x);
            if !d.lp_pb.w5c_mod2.punishes_free_spells || self.lost_abilities(x) {
                continue;
            }
            if let Some(k) = d.triggers.iter().position(|t| t.when == When::Never) {
                let c = self.obj(x).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k),
                    about: Some(p),
                    extra: Some(card),
                    ..Game::casting(x, c)
                });
            }
        }
    }

    // ---- life and entering ----

    /// "Your opponents can't gain life this turn" applies to `p` now.
    pub(super) fn w5cmod2_no_gain(&self, p: PlayerId) -> bool {
        self.w5cmod2.no_gain_turn[p] == self.turn
    }

    /// Mistcaller: `id`, about to be put onto the battlefield, is a nontoken creature card that
    /// wasn't cast, this turn.
    pub(super) fn w5cmod2_mistcalled(&self, id: ObjId) -> bool {
        self.w5cmod2.mist_turn == self.turn
            && self.obj(id).zone != Zone::Stack
            && !self.is_token(id)
            && self.def_of(id).types.creature
    }

    // ---- descend ----

    /// A card was put into `owner`'s graveyard from elsewhere: a permanent card means they
    /// descended this turn.
    pub(super) fn w5cmod2_to_graveyard(&mut self, id: ObjId, owner: PlayerId) {
        let t = self.def_of(id).types;
        if t.artifact || t.creature || t.enchantment || t.land || t.planeswalker || t.battle {
            self.w5cmod2.descended_turn[owner] = self.turn;
        }
    }

    /// Whether `def`'s last mode may be chosen by `p` now (Molten Collapse: `p` descended this turn).
    pub(super) fn w5cmod2_last_mode_ok(&self, p: PlayerId, def: &CardDef) -> bool {
        !def.lp_pb.w5c_mod2.last_mode_needs_descended || self.w5cmod2.descended_turn[p] == self.turn
    }

    // ---- opening-hand reveal ----

    /// The next of this lane's opening-hand reveals to ask (CR 103.6: the starting player's
    /// pregame actions, then each other player's in turn order). False: none is due now — another
    /// lane's reveal or a Gemstone Caverns of an earlier player comes first, or none is left.
    pub(super) fn w5cmod2_pregame(&mut self) -> bool {
        let mut q = self.first;
        for _ in 0..self.n_players() {
            let mine = self.players[q].hand.iter().copied().find(|&c| {
                self.def_of(c).lp_pb.w5c_mod2.opening_hand_reveal.is_some()
                    && !self.w5cmod2.reveal_asked.contains(&c)
            });
            if let Some(c) = mine {
                self.w5cmod2.reveal_asked.push(c);
                self.w5cmod2_ask(q, c, W5cMod2Ask::RevealFromOpeningHand(c));
                return true;
            }
            // This player's other pregame actions (lane meta2's reveals, a later player's Gemstone
            // Caverns) come before the next player's.
            let others = self.players[q].hand.iter().any(|&c| {
                let d = self.def_of(c);
                (d.lp_pb.w5c_meta2.opening_hand_reveal.is_some() && !self.w5cm2.asked.contains(&c))
                    || (q != self.first
                        && d.begins_game_with_luck_counter
                        && !self.pregame_asked.contains(&c))
            });
            if others {
                return false;
            }
            q = self.next_seat(q);
            if q == self.first {
                break;
            }
        }
        false
    }

    /// The questions asked while no spell or ability resolves (`decide` answers them first).
    pub(super) fn w5cmod2_outside_resolution(k: W5cMod2Ask) -> bool {
        matches!(k, W5cMod2Ask::RevealFromOpeningHand(_))
    }

    /// The revealed cards' delayed triggers due now: at an upkeep (`main`: false) or at the
    /// beginning of active player `a`'s precombat main phase.
    pub(super) fn w5cmod2_opening_due(&mut self, a: PlayerId, main: bool) {
        let due = |&(_, _, q, w): &(ObjId, usize, PlayerId, W5cMod2Opening)| match w {
            W5cMod2Opening::GameFirstUpkeep => !main,
            W5cMod2Opening::YourFirstMainPhase => main && q == a,
        };
        let (now, wait): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w5cmod2.opening_delayed)
            .into_iter()
            .partition(due);
        self.w5cmod2.opening_delayed = wait;
        for (c, n, q, _) in now {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(c, q)
            });
        }
    }

    // ---- cards leaving a graveyard ----

    /// A card left `owner`'s graveyard.
    pub(super) fn w5cmod2_left_graveyard(&mut self, owner: PlayerId, id: ObjId) {
        let t = self.def_of(id).types;
        if t.artifact || t.creature {
            self.w5cmod2.aoc_left_pending[owner] = true;
        }
    }

    /// Dredger's Insight: once for the batch, for each such permanent the graveyard's owner
    /// controls.
    pub(super) fn w5cmod2_flush_left_graveyard(&mut self) {
        for p in self.seats() {
            if !std::mem::take(&mut self.w5cmod2.aoc_left_pending[p]) {
                continue;
            }
            let hits: Vec<(ObjId, u8)> = self
                .permanents(p)
                .filter(|&x| !self.lost_abilities(x))
                .filter_map(|x| {
                    self.w5cmod2_ext(x)
                        .artifact_or_creature_cards_leave_graveyard
                        .map(|k| (x, k))
                })
                .collect();
            for (x, k) in hits {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(k as usize),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    fn w5cmod2_milled_choices(&self) -> Vec<ObjId> {
        self.w5cmod2
            .milled
            .iter()
            .filter(|&&(c, z)| {
                let o = self.obj(c);
                let t = self.def_of(c).types;
                o.zone == Zone::Graveyard && o.zcc == z && (t.artifact || t.creature || t.land)
            })
            .map(|e| e.0)
            .collect()
    }

    // ---- gained leave triggers ----

    /// `id` left the battlefield (its zcc there was one less than now): its gained trigger, under
    /// the player who controlled it.
    pub(super) fn w5cmod2_left_battlefield(&mut self, id: ObjId, last_controller: PlayerId) {
        let zcc = self.obj(id).zcc.wrapping_sub(1);
        let mut hits = vec![];
        self.w5cmod2.leave_triggers.retain(|&(x, z, k)| {
            let hit = x == id && z == zcc;
            if hit {
                hits.push(k);
            }
            !hit
        });
        for k in hits {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(k),
                ..Game::casting(id, last_controller)
            });
        }
    }

    // ---- targets ----

    /// "any other target": `t` is the object already chosen for `item`'s first target.
    pub(super) fn w5cmod2_is_first_target(&self, item: &StackItem, t: Target) -> bool {
        match (t, item.targets.first()) {
            (Target::Object(x), Some(&Chosen::Object(y, z))) => x == y && self.obj(x).zcc == z,
            _ => false,
        }
    }

    // ---- library searches ----

    /// A search decision `d` is about to be asked of `p`: Ashiok and "players can't search libraries
    /// this turn" make it find nothing (as Stranglehold's lock does).
    pub(super) fn w5cmod2_search_locked(&mut self, p: PlayerId, d: &Decision) {
        let Some(whose) = self.lppd_searched_library(p, d) else {
            return;
        };
        let turn_lock = self.w5cmod2.no_search_turn == self.turn;
        let ashiok = whose == p && self.w5cmod2_caused_by(p) && {
            self.opponents(p).any(|q| {
                self.permanents(q)
                    .any(|x| self.w5cmod2_ext(x).opponents_cant_search_own && !self.lost_abilities(x))
            })
        };
        if turn_lock || ashiok {
            self.lppd.arbiter_refused = Some(self.lppd_search_key(p));
        }
    }

    /// Whether the search being asked of `p` is caused by a spell or ability `p` controls: the one
    /// resolving, or `p`'s own if none is.
    fn w5cmod2_caused_by(&self, p: PlayerId) -> bool {
        self.resolving.as_ref().is_none_or(|r| r.item.controller == p)
    }

    /// A search decision `d` is being asked of `p` (after every lock and Leonin Arbiter's payment):
    /// if it searches `p`'s own library and nothing stops it, `p` searched their library this turn.
    pub(super) fn w5cmod2_search_asked(&mut self, p: PlayerId, d: &Decision) {
        if self.lppd_searched_library(p, d) == Some(p)
            && self.lppd.arbiter_refused != Some(self.lppd_search_key(p))
        {
            self.w5cmod2.searched_turn[p] = self.turn;
        }
    }

    /// Archive Trap: whether an opponent of `p` searched their library this turn.
    pub(super) fn w5cmod2_opponent_searched(&self, p: PlayerId) -> bool {
        let turn = self.turn;
        self.opponents(p).any(|q| self.w5cmod2.searched_turn[q] == turn)
    }

    // ---- effects ----

    pub(super) fn w5cmod2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMod2Effect) {
        let src = item.source;
        match e {
            W5cMod2Effect::NoSearchesThisTurn => {
                self.w5cmod2.on = true;
                self.w5cmod2.no_search_turn = self.turn;
            }
            W5cMod2Effect::OpponentExilesGreatestMv(slot) => {
                let Some(Chosen::Player(q)) = item.targets.get(slot as usize).copied() else {
                    return;
                };
                if !legal.get(slot as usize).copied().unwrap_or(false) || self.has_left(q) {
                    return;
                }
                if !self.w5cmod2_greatest_mv(q).is_empty() {
                    self.w5cmod2_ask(q, src, W5cMod2Ask::ExileGreatestMv);
                }
            }
            W5cMod2Effect::SourceFromGraveyardToBottom => {
                let o = self.obj(src);
                if o.zone == Zone::Graveyard && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    self.put_on_bottom(src);
                }
            }
            W5cMod2Effect::DamageAboutPlayer(n) => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.deal_damage(src, Target::Player(q), n);
                }
            }
            W5cMod2Effect::RevealTopLandToHand(who) => {
                for q in self.players_for(item, legal, who) {
                    if let Some(&c) = self.players[q].library.last() {
                        if self.def_of(c).types.land {
                            self.move_to(c, Zone::Hand);
                        }
                    }
                }
            }
            W5cMod2Effect::RevealUntilLandToGraveyard(who) => {
                for q in self.players_for(item, legal, who) {
                    let lib = &self.players[q].library;
                    let n = lib
                        .iter()
                        .rev()
                        .position(|&c| self.def_of(c).types.land)
                        .map_or(lib.len(), |i| i + 1);
                    let revealed: Vec<ObjId> = lib.iter().rev().take(n).copied().collect();
                    for c in revealed {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
            }
            W5cMod2Effect::ArtifactsBecomeCreaturesEot(power, toughness) => {
                let turn = self.turn;
                let ids: Vec<ObjId> = self
                    .permanents(item.controller)
                    .filter(|&x| self.types_of(x).artifact)
                    .collect();
                for id in ids {
                    self.obj_mut(id).eot_creature = Some((turn, power, toughness, "", Keywords::NONE));
                }
            }
            W5cMod2Effect::ReturnSourceFromGraveyard => {
                let o = self.obj(src);
                if o.zone == Zone::Graveyard && item.source_zcc.is_none_or(|z| z == o.zcc) {
                    self.move_to(src, Zone::Battlefield);
                }
            }
            W5cMod2Effect::OpponentsCantGainLifeThisTurn => {
                self.w5cmod2.on = true;
                let turn = self.turn;
                for q in self.opponents(item.controller).collect::<Vec<_>>() {
                    self.w5cmod2.no_gain_turn[q] = turn;
                }
            }
            W5cMod2Effect::ExileUncastCreaturesThisTurn => {
                self.w5cmod2.on = true;
                self.w5cmod2.mist_turn = self.turn;
            }
            W5cMod2Effect::ShuffleSourceAndTargetIntoLibraries(slot) => {
                let Some(t) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let o = self.obj(src);
                let source_here = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
                let mut owners = vec![];
                for c in [Some(t), source_here.then_some(src)].into_iter().flatten() {
                    owners.push(self.obj(c).owner);
                    self.move_to(c, Zone::Library);
                }
                owners.dedup();
                for q in owners {
                    self.shuffle_library(q);
                }
            }
            W5cMod2Effect::SacrificeSourceUnlessPayEnergy(n) => {
                let o = self.obj(src);
                if o.zone != Zone::Battlefield || item.source_zcc.is_some_and(|z| z != o.zcc) {
                    return;
                }
                let p = item.controller;
                if self.players[p].energy >= n {
                    self.w5cmod2_ask(p, src, W5cMod2Ask::PayEnergyOrSacrifice(n));
                } else {
                    self.w5cmod2_sacrifice(src, p);
                }
            }
            W5cMod2Effect::MaySacrificeSubtypeThen { subtype, trigger } => {
                let k = W5cMod2Ask::SacrificeSubtype { subtype, trigger };
                if self.w5cmod2_legal(item.controller, k).len() > 1 {
                    self.w5cmod2_ask(item.controller, src, k);
                }
            }
            W5cMod2Effect::MayPutSubtypeCreatureFromHand(subtype) => {
                let k = W5cMod2Ask::PutFromHand(subtype);
                if self.w5cmod2_legal(item.controller, k).len() > 1 {
                    self.w5cmod2_ask(item.controller, src, k);
                }
            }
            W5cMod2Effect::SlotDamagesTargetThenSacrificeIt { from, to } => {
                let Some(a) = Game::slot_object(item, legal, from) else {
                    return;
                };
                let power = self.power(a);
                let target = match item.targets.get(to as usize) {
                    Some(&Chosen::Player(q)) if legal.get(to as usize).copied().unwrap_or(false) => {
                        Some(Target::Player(q))
                    }
                    _ => Game::slot_object(item, legal, to).map(Target::Object),
                };
                if let Some(t) = target.filter(|_| power > 0) {
                    self.deal_damage(a, t, power);
                }
                self.w5cmod2_sacrifice(a, item.controller);
            }
            W5cMod2Effect::GainLeaveTriggerIfExiled { slot, trigger } => {
                let exiled = match item.targets.get(slot as usize) {
                    Some(&Chosen::Object(c, z)) if legal.get(slot as usize).copied().unwrap_or(false) => {
                        let o = self.obj(c);
                        o.zone == Zone::Exile && o.zcc == z + 1
                    }
                    _ => false,
                };
                if exiled && self.obj(src).zone == Zone::Stack {
                    self.w5cmod2.on = true;
                    let zcc = self.obj(src).zcc + 1; // the permanent it becomes
                    self.w5cmod2.leave_triggers.push((src, zcc, trigger));
                }
            }
            W5cMod2Effect::MillMayTakeArtifactCreatureOrLand(n) => {
                let p = item.controller;
                let lib = &self.players[p].library;
                let top: Vec<ObjId> = lib.iter().rev().take(n as usize).copied().collect();
                self.mill(p, n as usize);
                self.w5cmod2.milled = top
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .map(|c| (c, self.obj(c).zcc))
                    .collect();
                if !self.w5cmod2_milled_choices().is_empty() {
                    self.w5cmod2_ask(p, src, W5cMod2Ask::TakeMilled);
                }
            }
            W5cMod2Effect::ExiledWithSacrificedSourceReturnAsSpirits => {
                // The source left the battlefield once, as the cost (`Game::exiled_with` keys it by
                // its zcc there).
                let Some(was) = item.source_zcc.and_then(|z| z.checked_sub(1)) else {
                    return;
                };
                let p = item.controller;
                let cards: Vec<ObjId> = self
                    .exiled_with
                    .iter()
                    .filter(|e| (e.0, e.1) == (src, was))
                    .filter(|e| {
                        let o = self.obj(e.2);
                        o.zone == Zone::Exile && o.zcc == e.3 && self.def_of(e.2).types.creature
                    })
                    .map(|e| e.2)
                    .collect();
                let mut entered = vec![];
                for c in cards {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).eot_creature = Some((u32::MAX, 1, 1, "Spirit", Keywords::NONE));
                        entered.push(c);
                    }
                }
                for &c in &entered {
                    // Core lane H's keyword counters are 32 + the keyword's place in `Keywords::ALL`.
                    let flying = Keywords::ALL
                        .iter()
                        .position(|e| e.0 == Keywords::FLYING)
                        .unwrap_or(0) as u8;
                    self.w3ch_put(p, c, 32 + flying, 1);
                }
                self.entered_together(&entered);
            }
            W5cMod2Effect::ShuffleSourceAndGraveyardIntoLibrary => {
                let o = self.obj(src);
                let owner = o.owner;
                let there = o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc);
                if there {
                    self.move_to(src, Zone::Library);
                }
                let p = item.controller;
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
                if there && owner != p {
                    self.shuffle_library(owner);
                }
            }
        }
    }

    /// The creatures and planeswalkers `q` controls with the greatest mana value among them.
    fn w5cmod2_greatest_mv(&self, q: PlayerId) -> Vec<ObjId> {
        let all: Vec<ObjId> = self
            .permanents(q)
            .filter(|&x| {
                let t = self.types_of(x);
                t.creature || t.planeswalker
            })
            .collect();
        let mv = |c: ObjId| self.def_of(c).cost.mana_value();
        let top = all.iter().map(|&c| mv(c)).max();
        all.into_iter().filter(|&c| Some(mv(c)) == top).collect()
    }

    // ---- questions ----

    /// `p` sacrifices `x` (if it's still on the battlefield and can be sacrificed).
    fn w5cmod2_sacrifice(&mut self, x: ObjId, p: PlayerId) {
        if self.obj(x).zone == Zone::Battlefield && !self.cant_be_sacrificed(x) {
            self.move_to(x, Zone::Graveyard);
            self.sacrificed(x, p);
        }
    }

    fn w5cmod2_ask(&mut self, p: PlayerId, source: ObjId, k: W5cMod2Ask) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W5cMod2(k),
            },
        );
    }

    pub(super) fn w5cmod2_legal(&self, p: PlayerId, k: W5cMod2Ask) -> Vec<Action> {
        match k {
            W5cMod2Ask::ExileGreatestMv => self
                .w5cmod2_greatest_mv(p)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            W5cMod2Ask::PayEnergyOrSacrifice(_) | W5cMod2Ask::RevealFromOpeningHand(_) => {
                vec![Action::Yes, Action::No]
            }
            W5cMod2Ask::SacrificeSubtype { subtype, .. } => self
                .permanents(p)
                .filter(|&x| self.has_subtype(x, subtype) && !self.cant_be_sacrificed(x))
                .map(Action::Pick)
                .chain([Action::No])
                .collect(),
            W5cMod2Ask::TakeMilled => self
                .w5cmod2_milled_choices()
                .into_iter()
                .map(Action::Pick)
                .chain([Action::No])
                .collect(),
            W5cMod2Ask::PutFromHand(subtype) => self.players[p]
                .hand
                .iter()
                .copied()
                .filter(|&c| {
                    let d = self.def_of(c);
                    d.types.creature && d.subtypes.iter().any(|s| s == subtype)
                })
                .map(Action::Pick)
                .chain([Action::No])
                .collect(),
        }
    }

    pub(super) fn w5cmod2_decide(&mut self, source: ObjId, p: PlayerId, k: W5cMod2Ask, a: Action) {
        match (k, a) {
            (W5cMod2Ask::RevealFromOpeningHand(c), a) => {
                if a == Action::Yes && self.obj(c).zone == Zone::Hand {
                    if let Some((n, w)) = self.def_of(c).lp_pb.w5c_mod2.opening_hand_reveal {
                        self.w5cmod2.opening_delayed.push((c, n as usize, p, w));
                    }
                }
                self.pregame_actions();
            }
            (W5cMod2Ask::PayEnergyOrSacrifice(n), Action::Yes) => {
                self.players[p].energy = self.players[p].energy.saturating_sub(n);
                // CR 107.14
            }
            (W5cMod2Ask::PayEnergyOrSacrifice(_), _) => self.w5cmod2_sacrifice(source, p),
            (W5cMod2Ask::SacrificeSubtype { trigger, .. }, Action::Pick(c)) => {
                self.w5cmod2_sacrifice(c, p);
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(trigger),
                    ..Game::casting(source, p)
                });
            }
            (W5cMod2Ask::PutFromHand(_), Action::Pick(c)) => self.move_to(c, Zone::Battlefield),
            (W5cMod2Ask::TakeMilled, a) => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
                self.w5cmod2.milled.clear();
            }
            (W5cMod2Ask::SacrificeSubtype { .. } | W5cMod2Ask::PutFromHand(_), _) => {}
            (W5cMod2Ask::ExileGreatestMv, Action::Pick(c)) => self.move_to(c, Zone::Exile),
            (W5cMod2Ask::ExileGreatestMv, _) => {}
        }
    }
}
