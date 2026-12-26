//! Push 5 core, lane mod3: pieces the parked Modern meta cards (main deck and sideboard) asked for.
//! Nothing here is read by a card that doesn't opt in, so no existing card or game changes; every
//! choice is the player's, through decisions that already exist.
//!
//! - **Damping Sphere** ([`W5cMod3Ext::damping_sphere`]):
//!   - "If a land is tapped for two or more mana, it produces {C} instead of any other type and
//!     amount." In each place the engine works out what a land's own mana ability makes: its
//!     `{T}: Add ...` sources (`Game::untapped_sources`, before Nyxbloom Ancient's tripling, the
//!     order its controller would pick, CR 616.1), its paid two-mana ability (karoos, filter lands:
//!     `Game::paid_mana_plan`), Eldrazi Temple's and Shrine of the Forsaken Gods' restricted
//!     {C}{C} (`Game::eldrazi_temple_extra`), and its activated mana abilities with {T} in the cost
//!     (Cabal Coffers, Nykthos: `Game::resolve_mana_ability`). Mana a triggered mana ability adds
//!     (Mirari's Wake, Dictate of Karametra, Nissa) isn't the land's own (it's still added; "any type
//!     that land produced" is then {C}).
//!   - "Each spell a player casts costs {1} more to cast for each other spell that player has cast
//!     this turn." (with the other taxes in `Game::spell_cost`).
//! - **Pitched card of another color** ([`W5cMod3Ext::pitch_color`]): Commandeer's and Disrupting
//!   Shoal's pitch (game/gr_pc11.rs) for a card of this color instead of blue: Soul Spike ("exile two
//!   black cards"), Nourishing Shoal ("a green card with mana value X").
//! - **Turn-wide rules** ([`W5cMod3Effect::PlayersCantGainLifeThisTurn`],
//!   [`W5cMod3Effect::DamageCantBePreventedThisTurn`]): Skullcrack, read where Havoc Festival's and
//!   Leyline of Punishment's are.
//! - **"Until your next turn" at any number of seats** ([`W5cMod3Effect::PumpUntilYourNextTurn`]):
//!   `Game::next_turn_pt` with the end at the controller's own next turn (`Game::next_turn_of`), not
//!   the next turn in alternating turns.
//! - **Target filter** ([`W5cMod3Check`] in `Filter::w5c_mod3`, in `Game::filter_extras_ok`): "land
//!   that is snow or could produce {C}" (CR 106.7, `Game::land_could_produce`).
//! - **Ward until end of turn** ([`W5cMod3Effect::WardUntilEot`]): a manland's "becomes a ...
//!   creature with ward {N}" (with the existing animation effect), read with the granted wards in
//!   `Game::ward_check`.
//! - **Effects** ([`Effect::LaneW5cMod3`] with a [`W5cMod3Effect`]): return all artifacts a player
//!   owns, gain the pitched X, destroy a land then damage if it was nonbasic, shuffle, destroy all
//!   creatures with mana value N or less unless cleaved, mill then Elf cards to hand, sacrifice an
//!   artifact then reveal until an artifact, destroy each snow / {C} land.

use super::*;

/// A check on an object ([`Filter::w5c_mod3`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cMod3Check {
    /// No check (every existing filter).
    #[default]
    None,
    /// A land that is snow or could produce {C} (Break the Ice).
    SnowOrColorlessLand,
}

/// The lane's text on a card (`LpPbExt::w5c_mod3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cMod3Ext {
    /// Damping Sphere's two rules (see the module doc).
    pub damping_sphere: bool,
    /// The pitched card's color for Commandeer's or Disrupting Shoal's alternative cost (WUBRG
    /// index); `None`: blue.
    pub pitch_color: Option<u8>,
    /// Captain Kirk: "choose one. If you have no cards in hand, choose one or more instead." Its
    /// modal triggers' modes from this index on are the combinations of several, offered only while
    /// the controller's hand is empty as the mode is chosen (0: no such modes).
    pub more_modes_if_no_hand: u8,
    /// Artist's Talent, level 2: "Noncreature spells you cast cost {1} less to cast."
    pub class2_noncreature_discount: bool,
    /// Artist's Talent, level 3: "If a source you control would deal noncombat damage to an
    /// opponent or a permanent an opponent controls, it deals that much damage plus 2 instead."
    pub class3_noncombat_plus_two: bool,
    /// Luminous Phantom: its `When::CreatureYouControlLeavesBattlefield` triggers are "another
    /// creature" (not when it leaves itself).
    pub leaves_another_only: bool,
    /// Tunnel Ignus: its `When::LandOpponentControlsEnters` triggers only if that player had another
    /// land enter under their control this turn (an intervening "if"), about that player.
    pub second_land_only: bool,
    /// Creeping Chill: "When this is put into your graveyard from your library", its trigger number
    /// (written with `When::Never`).
    pub from_library_trigger: Option<u8>,
    /// Gonti's Machinations: "Whenever you lose life for the first time each turn", its trigger
    /// number (written with `When::Never`).
    pub first_life_loss_trigger: Option<u8>,
    /// Enhanced Surveillance: "You may look at an additional two cards each time you surveil."
    pub surveil_plus_two: bool,
    /// Cosi's Trickster: "Whenever an opponent shuffles their library", its trigger number (written
    /// with `When::Never`).
    pub opponent_shuffles_trigger: Option<u8>,
}

impl W5cMod3Ext {
    fn any(&self) -> bool {
        self.damping_sphere
            || self.pitch_color.is_some()
            || self.more_modes_if_no_hand > 0
            || self.class2_noncreature_discount
            || self.class3_noncombat_plus_two
            || self.leaves_another_only
            || self.second_land_only
            || self.from_library_trigger.is_some()
            || self.first_life_loss_trigger.is_some()
            || self.surveil_plus_two
            || self.opponent_shuffles_trigger.is_some()
    }
}

/// The lane's effects ([`Effect::LaneW5cMod3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cMod3Effect {
    /// "Return all artifacts target player owns to their hand." (the player in this slot)
    BounceArtifactsOwnedBy(u8),
    /// "You gain X life.", X the pitched card's mana value (Nourishing Shoal) or the X paid.
    GainLifePitchedX,
    /// "Destroy target land. If that land was nonbasic, [this] deals `n` damage to the land's
    /// controller." (both read as the spell resolves, before the land is destroyed)
    DestroyLandDamageIfNonbasic { slot: u8, n: i32 },
    /// "Target creature gets +P/+T until your next turn": until the controller's own next turn.
    PumpUntilYourNextTurn { slot: u8, power: i32, toughness: i32 },
    /// "Players can't gain life this turn."
    PlayersCantGainLifeThisTurn,
    /// "Damage can't be prevented this turn."
    DamageCantBePreventedThisTurn,
    /// "Target player shuffles." (the player in this slot)
    TargetPlayerShuffles(u8),
    /// "Destroy all creatures [with mana value N or less]": the bracketed words are gone if it was
    /// cast for its cleave cost (the item's `alt`).
    DestroyAllCreaturesMvAtMostUncleaved(u32),
    /// "Mill N cards, then put all [subtype] cards from among them into your hand."
    MillThenSubtypeToHand { n: u8, sub: &'static str },
    /// "The controller of target artifact sacrifices it, then reveals cards from the top of their
    /// library until they reveal an artifact card. That player puts that card onto the battlefield,
    /// then shuffles all other cards revealed this way into their library."
    SacrificeArtifactRevealUntilArtifact(u8),
    /// "Destroy each land that is snow or could produce {C}." (overloaded Break the Ice)
    DestroyEachSnowOrColorlessLand,
    /// The source has ward {N} until end of turn (a manland's animation).
    WardUntilEot(u8),
    /// "[This] deals N damage to that player" (the trigger's `about`).
    DamageThatPlayer(i32),
    /// "you may exile it. If you do, [this] deals N damage to each opponent and you gain N life."
    /// (the source, still in its owner's graveyard as the same object)
    ExileFromGraveyardDrain(i32),
    /// "Shuffle your graveyard into your library." (the controller's)
    ShuffleYourGraveyardIntoLibrary,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cMod3State {
    /// Some card in the game has a [`W5cMod3Ext`] piece, or a lane effect that leaves a rule behind
    /// (Skullcrack, ward until end of turn) has resolved (never cleared).
    pub on: bool,
    /// The turn Skullcrack said players can't gain life.
    pub no_gain_turn: Option<u32>,
    /// The turn Skullcrack said damage can't be prevented.
    pub unpreventable_turn: Option<u32>,
    /// Ward until end of turn: (permanent, its zcc, the turn, N).
    pub ward: Vec<(ObjId, u32, u32, u8)>,
    /// Lands that entered under each player's control this turn: (player, turn, count).
    pub lands_entered: Vec<(PlayerId, u32, u32)>,
    /// The players who have lost life this turn, and the turn (Gonti's Machinations).
    pub lost_life: Vec<(PlayerId, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5cmod3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5cmod3.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_mod3.any());
    }

    /// Damping Sphere: whether `id` is a land whose mana it changes now.
    pub(super) fn w5cmod3_damped(&self, id: ObjId) -> bool {
        self.types_of(id).land
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_pb.w5c_mod3.damping_sphere && !self.lost_abilities(x))
    }

    /// Damping Sphere: what a land's own `{T}: Add ...` makes, `n` of `m` (Vorinclex's doubling
    /// already in `n` if `vorinclex`): one {C} if it's two or more (Vorinclex then adds one more of
    /// the type it produced, {C}).
    pub(super) fn w5cmod3_land_mana(
        &self,
        id: ObjId,
        n: usize,
        m: ManaSource,
        vorinclex: bool,
    ) -> (usize, ManaSource) {
        let own = if vorinclex { n / 2 } else { n };
        if own >= 2 && self.w5cmod3_damped(id) {
            let c = ManaSource {
                colorless: true,
                ..ManaSource::default()
            };
            (if vorinclex { 2 } else { 1 }, c)
        } else {
            (n, m)
        }
    }

    /// Damping Sphere: a land's paid two-mana ability (karoos, filter lands) makes one {C}.
    pub(super) fn w5cmod3_paid_outputs(&self, id: ObjId, outputs: [ManaSource; 2]) -> [ManaSource; 2] {
        let makes = |m: &ManaSource| m.colorless || m.colors.iter().any(|&c| c);
        if makes(&outputs[0]) && makes(&outputs[1]) && self.w5cmod3_damped(id) {
            let c = ManaSource {
                colorless: true,
                ..ManaSource::default()
            };
            [c, ManaSource::default()]
        } else {
            outputs
        }
    }

    /// Damping Sphere: whether a land's activated mana ability `n` with {T} in its cost is damped
    /// (the mana it added is then one {C}).
    pub(super) fn w5cmod3_damps_ability(&self, id: ObjId, n: usize) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && self.def_of(id).activated.get(n).is_some_and(|a| a.tap)
            && self.w5cmod3_damped(id)
    }

    /// Damping Sphere: the mana a damped ability added to `p`'s pool since it held `before`.
    pub(super) fn w5cmod3_damp_pool(&mut self, p: PlayerId, before: usize) {
        if self.players[p].pool.len() >= before + 2 {
            self.players[p].pool.truncate(before);
            self.players[p].pool.push(ManaSource {
                colorless: true,
                ..ManaSource::default()
            });
        }
    }

    /// Damping Sphere: `p`'s next spell costs {1} more for each other spell they cast this turn,
    /// for each Damping Sphere.
    pub(super) fn w5cmod3_tax(&self, p: PlayerId) -> u8 {
        let spheres = self
            .battlefield
            .iter()
            .filter(|&&x| self.def_of(x).lp_pb.w5c_mod3.damping_sphere && !self.lost_abilities(x))
            .count();
        (spheres * self.spells_cast[p] as usize).min(255) as u8
    }

    /// The color a pitched card must have for `card`'s alternative cost (blue unless it says).
    pub(super) fn w5cmod3_pitch_color(&self, card: ObjId) -> usize {
        self.def_of(card)
            .lp_pb
            .w5c_mod3
            .pitch_color
            .map_or(1, |c| c as usize)
    }

    /// Skullcrack: players can't gain life this turn.
    pub(super) fn w5cmod3_no_gain(&self) -> bool {
        self.w5cmod3.no_gain_turn == Some(self.turn)
    }

    /// Skullcrack: damage can't be prevented this turn.
    pub(super) fn w5cmod3_unpreventable(&self) -> bool {
        self.w5cmod3.unpreventable_turn == Some(self.turn)
    }

    /// Ward granted until end of turn on `id`.
    pub(super) fn w5cmod3_ward(&self, id: ObjId) -> Vec<ManaCost> {
        let o = self.obj(id);
        self.w5cmod3
            .ward
            .iter()
            .filter(|w| w.0 == id && w.1 == o.zcc && w.2 == self.turn && o.zone == Zone::Battlefield)
            .map(|w| ManaCost {
                generic: w.3,
                ..ManaCost::default()
            })
            .collect()
    }

    /// Whether `id` passes `check`.
    pub(super) fn w5cmod3_check(&self, check: W5cMod3Check, id: ObjId) -> bool {
        match check {
            W5cMod3Check::None => true,
            W5cMod3Check::SnowOrColorlessLand => {
                let o = self.obj(id);
                let t = self.types_of(id);
                o.zone == Zone::Battlefield && t.land && (t.snow || self.w5cmod3_could_produce_colorless(id))
            }
        }
    }

    /// CR 106.7: whether land `l` could produce {C} (Reflecting Pool: if a land its controller
    /// controls could).
    fn w5cmod3_could_produce_colorless(&self, l: ObjId) -> bool {
        if self.land_could_produce(l).colorless {
            return true;
        }
        let d = self.def_of(l);
        d.mana_own_land_colors
            && !self.lost_abilities(l)
            && !self.blood_mooned(l)
            && self
                .lands_could_produce(self.obj(l).controller, Some(l))
                .colorless
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5cmod3_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cMod3Effect) {
        let p = item.controller;
        let slot_player = |n: u8| match item.targets.get(n as usize) {
            Some(&Chosen::Player(q)) if legal.get(n as usize).copied().unwrap_or(false) => Some(q),
            _ => None,
        };
        match e {
            W5cMod3Effect::BounceArtifactsOwnedBy(slot) => {
                let Some(q) = slot_player(slot) else { return };
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).owner == q && self.types_of(x).artifact)
                    .collect();
                for x in all {
                    self.move_to(x, Zone::Hand);
                }
            }
            W5cMod3Effect::GainLifePitchedX => {
                // X is the pitched card's mana value, or the X paid (CR 107.3).
                let x = match item.extra {
                    Some(c) => self.def_of(c).cost.mana_value() as i32,
                    None => item.x as i32,
                };
                if x > 0 {
                    self.gain_life(p, x);
                }
            }
            W5cMod3Effect::DestroyLandDamageIfNonbasic { slot, n } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let (nonbasic, controller) = (!self.types_of(id).basic, self.obj(id).controller);
                self.destroy(id);
                if nonbasic {
                    self.deal_damage(item.source, Target::Player(controller), n);
                }
            }
            W5cMod3Effect::PumpUntilYourNextTurn {
                slot,
                power,
                toughness,
            } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone == Zone::Battlefield {
                    let zcc = self.obj(id).zcc;
                    let ends = self.next_turn_of(p);
                    let turn = self.turn;
                    self.next_turn_pt.retain(|e| turn < e.4);
                    self.next_turn_pt.push((id, zcc, power, toughness, ends));
                }
            }
            W5cMod3Effect::PlayersCantGainLifeThisTurn => {
                self.w5cmod3.on = true;
                self.w5cmod3.no_gain_turn = Some(self.turn);
            }
            W5cMod3Effect::DamageCantBePreventedThisTurn => {
                self.w5cmod3.on = true;
                self.w5cmod3.unpreventable_turn = Some(self.turn);
            }
            W5cMod3Effect::TargetPlayerShuffles(slot) => {
                if let Some(q) = slot_player(slot) {
                    self.shuffle_library(q);
                }
            }
            W5cMod3Effect::DestroyAllCreaturesMvAtMostUncleaved(n) => {
                let cleaved = item.alt;
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature && (cleaved || self.w5cmod3_mv(c) <= n))
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
            W5cMod3Effect::MillThenSubtypeToHand { n, sub } => {
                let milled = self.mill(p, n as usize);
                for c in milled {
                    if self.obj(c).zone == Zone::Graveyard && self.has_subtype(c, sub) {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W5cMod3Effect::SacrificeArtifactRevealUntilArtifact(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(id).controller;
                if self.obj(id).zone == Zone::Battlefield && !self.cant_be_sacrificed(id) {
                    self.move_to(id, Zone::Graveyard);
                    self.sacrificed(id, q);
                }
                let mut revealed = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[q].library.last() {
                    self.players[q].library.pop();
                    if self.def_of(c).types.artifact {
                        found = Some(c);
                        break;
                    }
                    revealed.push(c);
                }
                for &c in revealed.iter().rev() {
                    self.players[q].library.push(c); // back for the shuffle
                }
                if let Some(c) = found {
                    self.players[q].library.push(c);
                    self.move_to(c, Zone::Battlefield);
                }
                if !revealed.is_empty() {
                    self.shuffle_library(q);
                }
            }
            W5cMod3Effect::DestroyEachSnowOrColorlessLand => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&l| self.w5cmod3_check(W5cMod3Check::SnowOrColorlessLand, l))
                    .collect();
                for l in all {
                    self.destroy(l);
                }
            }
            W5cMod3Effect::DamageThatPlayer(n) => {
                if let Some(q) = item.about {
                    if !self.players[q].lost {
                        self.deal_damage(item.source, Target::Player(q), n);
                    }
                }
            }
            W5cMod3Effect::ExileFromGraveyardDrain(n) => {
                let src = item.source;
                let o = self.obj(src);
                if o.zone != Zone::Graveyard || item.source_zcc.is_some_and(|z| z != o.zcc) {
                    return; // "If you do": it can't be exiled now
                }
                self.move_to(src, Zone::Exile);
                let opponents: Vec<PlayerId> = self.opponents(p).filter(|&q| !self.players[q].lost).collect();
                for q in opponents {
                    self.deal_damage(src, Target::Player(q), n);
                }
                self.gain_life(p, n);
            }
            W5cMod3Effect::ShuffleYourGraveyardIntoLibrary => {
                for c in self.players[p].graveyard.clone() {
                    self.move_to(c, Zone::Library);
                }
                self.shuffle_library(p);
            }
            W5cMod3Effect::WardUntilEot(n) => {
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield {
                    self.w5cmod3.on = true;
                    let (zcc, turn) = (self.obj(src).zcc, self.turn);
                    self.w5cmod3.ward.retain(|w| w.2 == turn);
                    self.w5cmod3.ward.push((src, zcc, turn, n));
                }
            }
        }
    }

    /// Captain Kirk: whether mode `m` of `source`'s modal trigger is a combination its controller
    /// can't choose now (they have cards in hand).
    pub(super) fn w5cmod3_mode_closed(&self, source: ObjId, m: u8) -> bool {
        let from = self.def_of(source).lp_pb.w5c_mod3.more_modes_if_no_hand;
        from > 0 && m >= from && !self.players[self.obj(source).controller].hand.is_empty()
    }

    /// Artist's Talent, level 2: how much less `p`'s spell `c` costs.
    pub(super) fn w5cmod3_discount(&self, p: PlayerId, c: ObjId, mode: CastMode) -> u8 {
        let creature = self.def_of(c).types.creature && mode.mode != Some(OMEN_MODE);
        if creature {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| {
                self.def_of(x).lp_pb.w5c_mod3.class2_noncreature_discount
                    && self.class_level(x) >= 2
                    && !self.lost_abilities(x)
            })
            .count()
            .min(255) as u8
    }

    /// Artist's Talent, level 3: `amount` plus 2 for each such Class `source`'s controller controls,
    /// for noncombat damage to an opponent or a permanent an opponent controls.
    pub(super) fn w5cmod3_damage_plus(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        if self.in_combat_damage {
            return amount;
        }
        let c = self.obj(source).controller;
        let victim = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if victim == c {
            return amount;
        }
        let n = self
            .permanents(c)
            .filter(|&x| {
                self.def_of(x).lp_pb.w5c_mod3.class3_noncombat_plus_two
                    && self.class_level(x) >= 3
                    && !self.lost_abilities(x)
            })
            .count() as i32;
        amount + 2 * n
    }

    /// Luminous Phantom: drops its own "another creature you control leaves" triggers fired (from
    /// `before`) as `id` itself left.
    pub(super) fn w5cmod3_leave_filter(&mut self, before: usize, id: ObjId) {
        let d = self.def_of(id);
        let flagged = std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_mod3.leaves_another_only);
        if flagged {
            let mut i = before;
            while i < self.triggered.len() {
                if self.triggered[i].source == id {
                    self.triggered.remove(i);
                } else {
                    i += 1;
                }
            }
        }
    }

    /// A land entered under `p`'s control: counts it, then keeps Tunnel Ignus's triggers fired (from
    /// `before`) only if it's that player's second or later this turn, about that player.
    pub(super) fn w5cmod3_land_entered(&mut self, before: usize, p: PlayerId) {
        let turn = self.turn;
        self.w5cmod3.lands_entered.retain(|e| e.1 == turn);
        let n = match self.w5cmod3.lands_entered.iter_mut().find(|e| e.0 == p) {
            Some(e) => {
                e.2 += 1;
                e.2
            }
            None => {
                self.w5cmod3.lands_entered.push((p, turn, 1));
                1
            }
        };
        let mut i = before;
        while i < self.triggered.len() {
            let src = self.triggered[i].source;
            if self.def_of(src).lp_pb.w5c_mod3.second_land_only {
                if n >= 2 {
                    self.triggered[i].about = Some(p);
                    i += 1;
                } else {
                    self.triggered.remove(i);
                }
            } else {
                i += 1;
            }
        }
    }

    /// Creeping Chill: `id` was just put into its owner's graveyard from their library.
    pub(super) fn w5cmod3_from_library(&mut self, id: ObjId) {
        if let Some(n) = self.def_of(id).lp_pb.w5c_mod3.from_library_trigger {
            let owner = self.obj(id).owner;
            let zcc = self.obj(id).zcc;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                source_zcc: Some(zcc),
                ..Game::casting(id, owner)
            });
        }
    }

    /// `p` lost `n` life: the first time this turn, their Gonti's Machinations trigger.
    pub(super) fn w5cmod3_life_lost(&mut self, p: PlayerId, n: i32) {
        if n <= 0 {
            return;
        }
        let turn = self.turn;
        self.w5cmod3.lost_life.retain(|e| e.1 == turn);
        if self.w5cmod3.lost_life.iter().any(|e| e.0 == p) {
            return;
        }
        self.w5cmod3.lost_life.push((p, turn));
        let mine: Vec<(ObjId, u8)> = self
            .permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| Some((x, self.def_of(x).lp_pb.w5c_mod3.first_life_loss_trigger?)))
            .collect();
        for (x, n) in mine {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                source_zcc: Some(self.obj(x).zcc),
                ..Game::casting(x, p)
            });
        }
    }

    /// Enhanced Surveillance: how many more cards `p` looks at as they surveil.
    pub(super) fn w5cmod3_surveil_extra(&self, p: PlayerId) -> u8 {
        let n = self
            .permanents(p)
            .filter(|&x| self.def_of(x).lp_pb.w5c_mod3.surveil_plus_two && !self.lost_abilities(x))
            .count();
        (2 * n).min(255) as u8
    }

    /// `p` shuffled their library: their opponents' Cosi's Trickster triggers.
    pub(super) fn w5cmod3_shuffled(&mut self, p: PlayerId) {
        let theirs: Vec<(ObjId, PlayerId, u8)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).controller != p && !self.lost_abilities(x))
            .filter_map(|x| {
                let n = self.def_of(x).lp_pb.w5c_mod3.opponent_shuffles_trigger?;
                Some((x, self.obj(x).controller, n))
            })
            .collect();
        for (x, q, n) in theirs {
            if self.players[q].lost {
                continue;
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n as usize),
                source_zcc: Some(self.obj(x).zcc),
                about: Some(p),
                ..Game::casting(x, q)
            });
        }
    }

    /// A permanent's mana value (CR 202.3).
    fn w5cmod3_mv(&self, c: ObjId) -> u32 {
        self.def_of(c).cost.mana_value()
    }
}
