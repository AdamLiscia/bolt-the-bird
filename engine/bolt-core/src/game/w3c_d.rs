//! Push 3 core, lane D: cost reductions and discounts (CR 118.7, 601.2f, 702.41, 702.125).
//!
//! - [`W3cDExt::reduction`]: "This spell costs {N} less to cast if ..." / "for each ...".
//! - [`W3cDExt::spell_costs`]: a permanent's "[Spells] [you / your opponents / anyone] cast cost
//!   {N} less (or more) to cast".
//! - [`W3cDState::turn_changes`] with [`W3cDEffect::SpellsThisTurnLess`]: the same for this turn, or
//!   for the next such spell only.
//!
//! An amount is a [`W3cDAmount`], which reads a [`W3cDCond`] or a [`W3cDCount`]; the spells are a
//! [`W3cDSpells`]. A reduction takes generic mana only (CR 118.7a, 118.7c), after every increase (CR
//! 601.2f). Everything is behind [`W3cDState::on`], so a game without these cards computes its
//! costs exactly as before.

use super::*;

/// How much a lane D cost change is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDAmount {
    /// {N}.
    Flat(u8),
    /// {N} if the condition holds, else nothing.
    If(W3cDCond, u8),
    /// {N} for each.
    Per(W3cDCount, u8),
}

/// "... if ..." (see [`W3cDAmount::If`]). "You" is the player casting the spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDCond {
    /// You have N or more instant and/or sorcery cards in your graveyard (Octavia, Living Thesis).
    InstantsSorceriesInYourGraveyard(u8),
    /// There are N or more creature cards total in all graveyards (Avatar of Woe).
    CreatureCardsInAllGraveyards(u8),
    /// You control a creature with flying (Winged Words).
    CreatureWithFlying,
    /// You control a creature with power N or greater (Bolt Bend).
    CreatureWithPower(i32),
    /// A player's life total is at most half their starting life total (Game Over).
    PlayerAtHalfLife,
    /// It targets a creature that was dealt damage this turn (Bitter Downfall).
    TargetsDamagedCreature,
    /// A player attacked you during their last turn (Avenge).
    PlayerAttackedYouLastTurn,
    /// You've cast a noncreature spell this turn (Traxos, Academy Guardian).
    YouCastNoncreatureThisTurn,
}

/// "... for each ..." (see [`W3cDAmount::Per`]). "You" is the player casting the spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDCount {
    /// Each opponent (undaunted, CR 702.125).
    Opponents,
    /// Each different mana value among instant and sorcery cards in your graveyard (Eris).
    InstantSorceryManaValuesInYourGraveyard,
    /// Each permanent you control of this kind (affinity, CR 702.41).
    YouControl(W3cDPermanents),
    /// Each counter among players and permanents (Lumbering Megasloth).
    CountersAmongPlayersAndPermanents,
    /// Each opponent you attacked this turn (Fast Forward).
    OpponentsYouAttackedThisTurn,
    /// Each 1 life you gained this turn (Ezzaroot Channeler).
    LifeYouGainedThisTurn,
    /// Each 1 life you lost this turn (Rowan, Scion of War).
    LifeYouLostThisTurn,
    /// Each 1 life your opponents have lost this turn (Rakdos, Lord of Riots).
    LifeOpponentsLostThisTurn,
    /// Each experience counter you have (Mizzix of the Izmagnus).
    YourExperienceCounters,
    /// Each +1/+1 counter on the permanent the change comes from (Zimone, Infinite Analyst).
    PlusCountersOnSource,
}

/// Permanents a lane D count counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDPermanents {
    Artifacts,
    Planeswalkers,
    /// Modified creatures (CR 700.9).
    ModifiedCreatures,
    Subtype(&'static str),
}

/// Which spells a lane D cost change is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDSpells {
    Any,
    Creature,
    Noncreature,
    /// Spells of the first color, the second or both (0-4, WUBRG).
    EitherColor(u8, u8),
    InstantOrSorcery,
    Enchantment,
    Artifact,
    ArtifactOrEnchantment,
    ArtifactCreature,
    Planeswalker,
    Subtype(&'static str),
    /// Face-down creature spells (Kadena).
    FaceDownCreature,
    /// Spells with {X} in their mana costs.
    WithX,
    /// Spells you cast but don't own.
    NotOwned,
    /// Spells cast from a graveyard or from exile (Doc Aurlock).
    FromGraveyardOrExile,
    /// Spells cast from anywhere other than your hand.
    NotFromHand,
    /// Spells that target the permanent the change comes from (Elderwood Scion).
    TargetsSource,
    /// Spells that target a permanent with this subtype the change's controller controls (Kopala).
    TargetsYour(&'static str),
}

/// Whose spells a permanent's lane D cost change is about, from its controller's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDWhose {
    You,
    Opponents,
    Anyone,
}

/// "[Spells] [whose] cast cost {N} less (`more`: more) to cast", a permanent's static ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cDSpellCost {
    pub whose: W3cDWhose,
    pub spells: W3cDSpells,
    pub amount: W3cDAmount,
    pub more: bool,
    /// "The first [such] spell you cast each turn".
    pub first_each_turn: bool,
}

impl W3cDSpellCost {
    /// "[Spells] you cast cost {N} less to cast."
    pub const fn less(spells: W3cDSpells, amount: W3cDAmount) -> W3cDSpellCost {
        W3cDSpellCost {
            whose: W3cDWhose::You,
            spells,
            amount,
            more: false,
            first_each_turn: false,
        }
    }

    /// "[Spells] your opponents cast cost {N} more to cast."
    pub const fn opponents_more(spells: W3cDSpells, amount: W3cDAmount) -> W3cDSpellCost {
        W3cDSpellCost {
            whose: W3cDWhose::Opponents,
            spells,
            amount,
            more: true,
            first_each_turn: false,
        }
    }
}

/// A card's lane D pieces (see [`crate::card::ManaExt::w3c_d`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cDExt {
    /// "This spell costs {N} less to cast ...".
    pub reduction: Option<W3cDAmount>,
    /// The permanent's static changes to what spells cost.
    pub spell_costs: Vec<W3cDSpellCost>,
}

/// Lane D's effects ([`Effect::LaneW3cD`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDEffect {
    /// "[Spells] you cast this turn cost {X} less to cast" (`next`: only the next such spell). The
    /// amount is counted as the effect resolves with `fixed` ("where X is ... as this ability
    /// resolves"), else as each spell is cast ("has affinity for ...").
    SpellsThisTurnLess {
        spells: W3cDSpells,
        amount: W3cDAmount,
        next: bool,
        fixed: bool,
    },
}

/// A cost change for one turn ([`W3cDEffect::SpellsThisTurnLess`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cDTurnChange {
    pub player: PlayerId,
    pub turn: u32,
    pub source: ObjId,
    pub spells: W3cDSpells,
    pub amount: W3cDAmount,
    pub next: bool,
}

/// What a spell is as it's cast, for [`W3cDSpells`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct W3cDSpell {
    card: ObjId,
    types: Types,
    face_down: bool,
    /// An adventure, Omen or split half: it doesn't have the card's subtypes.
    half: bool,
    x: bool,
    colors: [bool; 5],
}

/// Lane D's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cDState {
    /// Some object in the game has a lane D cost piece (never cleared), or an effect made a turn
    /// change.
    pub on: bool,
    /// This turn's cost changes from resolved effects.
    pub turn_changes: Vec<W3cDTurnChange>,
    /// The spells cast this turn (player, turn, spell), for "the first ... each turn".
    casts: Vec<(PlayerId, u32, W3cDSpell)>,
}

/// The colors of the mana symbols in a mana cost (CR 202.2).
fn w3cd_cost_colors(cost: &ManaCost) -> [bool; 5] {
    let mut v: [bool; 5] = std::array::from_fn(|i| cost.colored[i] > 0 || cost.twobrid[i] > 0);
    for (k, &(a, b)) in crate::mana::PAIRS.iter().enumerate() {
        if cost.hybrid[k] > 0 {
            (v[a], v[b]) = (true, true);
        }
    }
    v
}

impl W3cDSpells {
    /// Whether a spell's being one of these depends on its targets.
    fn by_target(self) -> bool {
        matches!(self, W3cDSpells::TargetsSource | W3cDSpells::TargetsYour(_))
    }
}

impl W3cDAmount {
    /// Whether the amount depends on the spell's targets.
    fn by_target(self) -> bool {
        matches!(self, W3cDAmount::If(W3cDCond::TargetsDamagedCreature, _))
    }
}

/// A cost change worked out for one spell: the reductions still to apply. With no lane D card in the
/// game it's all zeros and changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct W3cDChange {
    more: u32,
    less: u32,
    /// The generic mana before the increases `Game::spell_cost` adds last.
    before: u8,
}

impl W3cDChange {
    /// CR 601.2f: the increases, then the reductions, from the generic mana only. What's left of the
    /// reductions stays, for [`W3cDChange::take_from_later`].
    fn apply(&mut self, cost: &mut ManaCost) {
        cost.generic = (cost.generic as u32 + self.more).min(255) as u8;
        self.more = 0;
        let n = self.less.min(cost.generic as u32);
        cost.generic -= n as u8;
        self.less -= n;
    }

    /// More increases come next (Thalia, Grand Arbiter: `Game::spell_cost` adds them last).
    pub(super) fn mark(&mut self, cost: &ManaCost) {
        self.before = cost.generic;
    }

    /// The generic mana those increases added can be reduced by what's left too.
    pub(super) fn take_from_later(&mut self, cost: &mut ManaCost) {
        if self.less == 0 {
            return;
        }
        let n = self.less.min(cost.generic.saturating_sub(self.before) as u32);
        cost.generic -= n as u8;
        self.less -= n;
    }
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w3cd_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w3cd.on |= f.mana_ext.w3c_d.reduction.is_some() || !f.mana_ext.w3c_d.spell_costs.is_empty();
        }
    }

    pub(super) fn w3cd_effect(&mut self, item: &StackItem, e: W3cDEffect) {
        let p = item.controller;
        match e {
            W3cDEffect::SpellsThisTurnLess {
                spells,
                amount,
                next,
                fixed,
            } => {
                let amount = if fixed {
                    let n = self.w3cd_amount(p, amount, item.source, &[]);
                    W3cDAmount::Flat(n.min(255) as u8)
                } else {
                    amount
                };
                let turn = self.turn;
                self.w3cd.on = true;
                self.w3cd.turn_changes.retain(|c| c.turn == turn);
                self.w3cd.turn_changes.push(W3cDTurnChange {
                    player: p,
                    turn,
                    source: item.source,
                    spells,
                    amount,
                    next,
                });
            }
        }
    }

    /// `amount` for player `p`, from permanent (or spell) `source`, with these targets.
    fn w3cd_amount(&self, p: PlayerId, amount: W3cDAmount, source: ObjId, targets: &[Chosen]) -> u32 {
        match amount {
            W3cDAmount::Flat(n) => n as u32,
            W3cDAmount::If(cond, n) => {
                if self.w3cd_condition(p, cond, targets) {
                    n as u32
                } else {
                    0
                }
            }
            W3cDAmount::Per(count, n) => self.w3cd_count(p, count, source).saturating_mul(n as u32),
        }
    }

    fn w3cd_condition(&self, p: PlayerId, cond: W3cDCond, targets: &[Chosen]) -> bool {
        match cond {
            W3cDCond::InstantsSorceriesInYourGraveyard(n) => {
                self.w3cd_instants_sorceries(p).count() >= n as usize
            }
            W3cDCond::CreatureCardsInAllGraveyards(n) => {
                self.seats()
                    .flat_map(|q| self.players[q].graveyard.iter())
                    .filter(|&&c| self.def_of(c).types.creature)
                    .count()
                    >= n as usize
            }
            W3cDCond::CreatureWithFlying => self.creatures(p).any(|c| self.keywords(c).has(Keywords::FLYING)),
            W3cDCond::CreatureWithPower(n) => self.creatures(p).any(|c| self.power(c) >= n),
            W3cDCond::PlayerAtHalfLife => self
                .seats()
                .any(|q| !self.players[q].lost && self.players[q].life * 2 <= self.starting_life),
            W3cDCond::TargetsDamagedCreature => targets.iter().any(|t| match *t {
                Chosen::Object(x, z) => {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield
                        && o.zcc == z
                        && self.types_of(x).creature
                        && (o.damage > 0
                            || (o.damage_by.0 == self.turn && o.damage_by.1.iter().any(|&n| n > 0)))
                }
                Chosen::Player(_) => false,
            }),
            W3cDCond::YouCastNoncreatureThisTurn => {
                self.noncreature_casts[p].0 == self.turn && self.noncreature_casts[p].1 > 0
            }
            W3cDCond::PlayerAttackedYouLastTurn => self.opponents(p).any(|q| {
                let last = self.lpu.turn_began[q];
                last > 0
                    && if self.n_players() == 2 {
                        self.lpu.attacked_player_turn[q] == last
                    } else {
                        self.lpu.attacked_whom.contains(&(q, p, last))
                    }
            }),
        }
    }

    fn w3cd_instants_sorceries(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        self.players[p].graveyard.iter().copied().filter(|&c| {
            let t = self.def_of(c).types;
            t.instant || t.sorcery
        })
    }

    fn w3cd_count(&self, p: PlayerId, count: W3cDCount, source: ObjId) -> u32 {
        let n = match count {
            W3cDCount::Opponents => self.opponents(p).count(),
            W3cDCount::InstantSorceryManaValuesInYourGraveyard => {
                let mut v: Vec<u32> = self
                    .w3cd_instants_sorceries(p)
                    .map(|c| self.def_of(c).cost.mana_value())
                    .collect();
                v.sort_unstable();
                v.dedup();
                v.len()
            }
            W3cDCount::YouControl(kind) => self
                .permanents(p)
                .filter(|&x| match kind {
                    W3cDPermanents::Artifacts => self.types_of(x).artifact,
                    W3cDPermanents::Planeswalkers => self.types_of(x).planeswalker,
                    W3cDPermanents::ModifiedCreatures => self.types_of(x).creature && self.w3cd_modified(x),
                    W3cDPermanents::Subtype(sub) => self.has_subtype(x, sub),
                })
                .count(),
            W3cDCount::CountersAmongPlayersAndPermanents => {
                let players: u64 = self
                    .seats()
                    .map(|q| {
                        let pl = &self.players[q];
                        pl.poison.max(0) as u64
                            + pl.energy as u64
                            + self.grpd.experience[q] as u64
                            + self.t8.rad[q].0.max(0) as u64
                    })
                    .sum();
                let permanents: u64 = self.battlefield.iter().map(|&x| self.w3cd_counters_on(x)).sum();
                (players + permanents) as usize
            }
            W3cDCount::OpponentsYouAttackedThisTurn => {
                if self.n_players() == 2 {
                    usize::from(self.turn > 0 && self.lpu.attacked_player_turn[p] == self.turn)
                } else {
                    self.opponents(p)
                        .filter(|&q| self.lpu.attacked_whom.contains(&(p, q, self.turn)))
                        .count()
                }
            }
            W3cDCount::LifeYouGainedThisTurn => self.life_gained_this_turn[p].max(0) as usize,
            W3cDCount::LifeYouLostThisTurn => match self.life_lost_turn[p] {
                (turn, n) if turn == self.turn => n.max(0) as usize,
                _ => 0,
            },
            W3cDCount::LifeOpponentsLostThisTurn => self
                .opponents(p)
                .filter(|&q| self.life_lost_turn[q].0 == self.turn)
                .map(|q| self.life_lost_turn[q].1.max(0) as usize)
                .sum(),
            W3cDCount::YourExperienceCounters => self.grpd.experience[p] as usize,
            W3cDCount::PlusCountersOnSource => self.obj(source).counters.max(0) as usize,
        };
        n.min(u32::MAX as usize) as u32
    }

    /// Every counter on the permanent `id`, of any kind.
    fn w3cd_counters_on(&self, id: ObjId) -> u64 {
        let o = self.obj(id);
        self.removable_counters(id).max(0) as u64
            + Keywords::ALL
                .iter()
                .filter(|(k, _)| o.keyword_counters.has(*k))
                .count() as u64
            + u64::from(o.finality)
            + u64::from(o.decayed)
            + if self.types_of(id).battle {
                o.defense.max(0) as u64
            } else {
                0
            }
    }

    /// CR 700.9: a counter on it, equipped, or enchanted by an Aura its controller controls.
    fn w3cd_modified(&self, id: ObjId) -> bool {
        self.w3cd_counters_on(id) > 0 || self.lph_is_modified(id)
    }

    /// What `c` is as a spell cast in `mode`.
    fn w3cd_spell(&self, c: ObjId, mode: CastMode) -> W3cDSpell {
        let d = self.def_of(c);
        let mut s = W3cDSpell {
            card: c,
            types: d.types,
            face_down: false,
            half: false,
            x: d.cost.x > 0,
            colors: self.colors_of(c),
        };
        if mode.mode == Some(OMEN_MODE) {
            s.half = true;
            let o = d.omen.as_ref();
            s.x = o.is_some_and(|o| o.cost.x > 0);
            s.colors = o.map_or([false; 5], |o| w3cd_cost_colors(&o.cost));
            s.types = if d.zones.room {
                Types {
                    enchantment: true,
                    ..Types::default()
                }
            } else {
                Types {
                    instant: o.is_some_and(|o| o.instant),
                    sorcery: o.is_some_and(|o| !o.instant),
                    ..Types::default()
                }
            };
        } else if self.obj(c).face_down || (mode.alt && d.morph.is_some() && d.alt_cost.is_none()) {
            // CR 708.4: a 2/2 creature spell with no name, mana cost, subtypes or color.
            s.face_down = true;
            s.colors = [false; 5];
            s.x = false;
            s.types = Types {
                creature: true,
                ..Types::default()
            };
        }
        s
    }

    /// Whether the spell `s` cast by `p` with these targets is one of `spells`, from the permanent
    /// `source` (its controller is "you").
    fn w3cd_is(
        &self,
        p: PlayerId,
        s: &W3cDSpell,
        spells: W3cDSpells,
        source: ObjId,
        targets: &[Chosen],
    ) -> bool {
        let (t, o) = (s.types, self.obj(s.card));
        match spells {
            W3cDSpells::Any => true,
            W3cDSpells::Creature => t.creature,
            W3cDSpells::Noncreature => !t.creature,
            W3cDSpells::EitherColor(a, b) => s.colors[a as usize] || s.colors[b as usize],
            W3cDSpells::InstantOrSorcery => t.instant || t.sorcery,
            W3cDSpells::Enchantment => t.enchantment,
            W3cDSpells::Artifact => t.artifact,
            W3cDSpells::ArtifactOrEnchantment => t.artifact || t.enchantment,
            W3cDSpells::ArtifactCreature => t.artifact && t.creature,
            W3cDSpells::Planeswalker => t.planeswalker,
            W3cDSpells::Subtype(sub) => !s.half && !s.face_down && self.has_base_subtype(s.card, sub),
            W3cDSpells::FaceDownCreature => s.face_down,
            W3cDSpells::WithX => s.x,
            W3cDSpells::NotOwned => o.owner != p,
            W3cDSpells::FromGraveyardOrExile => {
                matches!(o.zone, Zone::Graveyard | Zone::Exile)
                    || (o.zone == Zone::Stack && (o.graveyard_origin || o.from_exile))
            }
            W3cDSpells::NotFromHand => !(o.zone == Zone::Hand || (o.zone == Zone::Stack && o.from_hand)),
            W3cDSpells::TargetsSource => {
                let z = self.obj(source).zcc;
                targets.contains(&Chosen::Object(source, z))
            }
            W3cDSpells::TargetsYour(sub) => {
                let you = self.obj(source).controller;
                targets.iter().any(|t| match *t {
                    Chosen::Object(x, _) => {
                        let o = self.obj(x);
                        o.zone == Zone::Battlefield && o.controller == you && self.has_subtype(x, sub)
                    }
                    Chosen::Player(_) => false,
                })
            }
        }
    }

    /// The permanents' cost changes that could be about a spell `p` casts, with their sources.
    fn w3cd_statics(&self, p: PlayerId) -> impl Iterator<Item = (ObjId, W3cDSpellCost)> + '_ {
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| !self.def_of(x).mana_ext.w3c_d.spell_costs.is_empty() && !self.lost_abilities(x))
            .flat_map(|x| {
                self.def_of(x)
                    .mana_ext
                    .w3c_d
                    .spell_costs
                    .iter()
                    .map(move |s| (x, *s))
            })
            .filter(move |&(x, s)| {
                let you = self.obj(x).controller == p;
                match s.whose {
                    W3cDWhose::You => you,
                    W3cDWhose::Opponents => !you,
                    W3cDWhose::Anyone => true,
                }
            })
    }

    /// This turn's cost changes for `p`'s spells.
    fn w3cd_turn_changes(&self, p: PlayerId) -> impl Iterator<Item = &W3cDTurnChange> + '_ {
        self.w3cd
            .turn_changes
            .iter()
            .filter(move |c| c.player == p && c.turn == self.turn)
    }

    /// `Game::spell_cost`: lane D's changes, made to `cost`. Returns what's left of the reductions.
    pub(super) fn w3cd_change_cost(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        targets: &[Chosen],
        cost: &mut ManaCost,
    ) -> W3cDChange {
        if !self.w3cd.on {
            return W3cDChange::default();
        }
        let mut change = self.w3cd_spell_change(p, c, mode, targets);
        change.apply(cost);
        change
    }

    /// What lane D's pieces change in the cost of `c`, cast by `p` in `mode` with these targets.
    fn w3cd_spell_change(&self, p: PlayerId, c: ObjId, mode: CastMode, targets: &[Chosen]) -> W3cDChange {
        let mut change = W3cDChange::default();
        if !self.w3cd.on {
            return change;
        }
        let spell = self.w3cd_spell(c, mode);
        if let Some(amount) = self.def_of(c).mana_ext.w3c_d.reduction {
            if !spell.half && !spell.face_down {
                change.less += self.w3cd_amount(p, amount, c, targets);
            }
        }
        for (x, s) in self.w3cd_statics(p) {
            let first = || {
                !self
                    .w3cd
                    .casts
                    .iter()
                    .any(|(q, t, k)| *q == p && *t == self.turn && self.w3cd_is(p, k, s.spells, x, &[]))
            };
            if self.w3cd_is(p, &spell, s.spells, x, targets) && (!s.first_each_turn || first()) {
                let n = self.w3cd_amount(p, s.amount, x, targets);
                if s.more {
                    change.more = change.more.saturating_add(n);
                } else {
                    change.less = change.less.saturating_add(n);
                }
            }
        }
        for t in self.w3cd_turn_changes(p) {
            if self.w3cd_is(p, &spell, t.spells, t.source, targets) {
                let n = self.w3cd_amount(p, t.amount, t.source, targets);
                change.less = change.less.saturating_add(n);
            }
        }
        change
    }

    /// Whether what lane D's pieces do to `c`'s cost depends on its targets.
    pub(super) fn w3cd_priced_by_target(&self, p: PlayerId, c: ObjId) -> bool {
        self.w3cd.on
            && (self
                .def_of(c)
                .mana_ext
                .w3c_d
                .reduction
                .is_some_and(W3cDAmount::by_target)
                || self
                    .w3cd_statics(p)
                    .any(|(_, s)| s.spells.by_target() || s.amount.by_target())
                || self
                    .w3cd_turn_changes(p)
                    .any(|t| t.spells.by_target() || t.amount.by_target()))
    }

    /// The largest X to offer for `c`: `max`, the mana `p` has, and what lane D's pieces take off.
    pub(super) fn w3cd_x_max(&self, p: PlayerId, c: ObjId, max: u8) -> u8 {
        if !self.w3cd.on {
            return max;
        }
        let less = self.w3cd_spell_change(p, c, CastMode::default(), &[]).less;
        (max as u32 + less).min(30).max(max as u32) as u8
    }

    /// `Game::lifted_for_pricing` for a card with a lane D reduction and none of the older ones: the
    /// game with it on the stack, as it is when its cost is locked in (CR 601.2a, 601.2f).
    pub(super) fn w3cd_lifted_for_pricing(&self, p: PlayerId, c: ObjId) -> Option<Game> {
        if !self.w3cd.on
            || self.obj(c).zone == Zone::Stack
            || self.def_of(c).mana_ext.w3c_d.reduction.is_none()
        {
            return None;
        }
        let mut h = self.clone();
        let (owner, zone) = (h.obj(c).owner, h.obj(c).zone);
        let citadel = self.citadel_top(p, c);
        let o = h.obj_mut(c);
        o.from_hand = zone == Zone::Hand;
        o.from_command = zone == Zone::Command;
        o.from_exile = zone == Zone::Exile;
        o.graveyard_origin = zone == Zone::Graveyard;
        o.commander_tax = o.command_zone_casts.saturating_mul(2);
        o.citadel_cast = citadel;
        h.zone_list(owner, zone).retain(|&x| x != c);
        h.obj_mut(c).zone = Zone::Stack;
        Some(h)
    }

    /// The target choices for the spell being cast, when lane D's pieces price it by its targets:
    /// drops those it can't be paid for with. Returns whether `p` may stop choosing.
    pub(super) fn w3cd_target_options(
        &self,
        c: &Choosing,
        options: &mut Vec<Target>,
        can_stop: bool,
    ) -> bool {
        if !c.cast || !self.w3cd_priced_by_target(c.item.controller, c.item.source) {
            return can_stop;
        }
        options.retain(|&t| {
            let mut so_far = c.item.targets.clone();
            so_far.push(match t {
                Target::Player(q) => Chosen::Player(q),
                Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
            });
            self.w3cd_payable_with(&c.item, so_far, false)
        });
        can_stop && self.w3cd_payable_with(&c.item, c.item.targets.clone(), true)
    }

    /// The targets already in `item` and, for each slot left, the one that makes the spell cheapest
    /// (an optional one only if it does), as `price` prices them. `None`: a required slot has no
    /// legal target.
    fn w3cd_cheapest_targets(
        &self,
        item: &StackItem,
        ability: &Ability,
        price: &dyn Fn(&[Chosen]) -> ManaCost,
    ) -> Option<Vec<Chosen>> {
        let slots = &ability.targets;
        let required = ability.min_targets.unwrap_or(slots.len()).min(slots.len());
        let mut it = item.clone();
        for k in it.targets.len()..slots.len() {
            let now = price(&it.targets).mana_value();
            let same_word = Game::same_word_slots(slots, k);
            let mut best: Option<(u32, Chosen)> = None;
            for t in self.candidates(&slots[k], item.controller) {
                let chosen = match t {
                    Target::Player(q) => Chosen::Player(q),
                    Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
                };
                if !self.slot_ok(&it, &slots[k], t)
                    || same_word.iter().any(|&i| it.targets.get(i) == Some(&chosen))
                {
                    continue;
                }
                let mut with = it.targets.clone();
                with.push(chosen);
                let n = price(&with).mana_value();
                if best.is_none_or(|(b, _)| n < b) {
                    best = Some((n, chosen));
                }
            }
            match best {
                Some((n, t)) if k < required || n < now => it.targets.push(t),
                None if k < required => return None,
                _ => break,
            }
        }
        Some(it.targets)
    }

    /// `Game::mode_affordable_now` for a spell whose cost depends on its targets: whether some legal
    /// targets leave it payable.
    pub(super) fn w3cd_affordable_for_targets(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        exclude: Option<ObjId>,
    ) -> bool {
        let price = |targets: &[Chosen]| {
            let mut cost = self.spell_cost(p, c, mode, targets);
            cost.generic = cost.generic.saturating_sub(self.delve_available(p, c));
            cost.generic = cost
                .generic
                .saturating_sub(self.lpc_blue_discount_available(p, c));
            cost.generic = cost
                .generic
                .saturating_sub(self.lppb_assist_available(p, c, cost.generic));
            cost
        };
        let none = Ability::new(Vec::new(), Vec::new());
        let ability = self.w3cd_spell_ability(c, mode).unwrap_or(&none);
        let item = StackItem {
            x: mode.x,
            alt: mode.alt,
            kicked: mode.kicked,
            flashback: mode.flashback,
            extra: mode.extra,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        self.w3cd_cheapest_targets(&item, ability, &price)
            .is_some_and(|t| self.can_pay_for(p, &price(&t), exclude, pay_for_spell(c, mode.mode)))
    }

    /// The ability the spell `c` has when cast in `mode`, an Omen half's included.
    fn w3cd_spell_ability(&self, c: ObjId, mode: CastMode) -> Option<&Ability> {
        if mode.mode == Some(OMEN_MODE) {
            return self.def_of(c).omen.as_ref().map(|o| &o.spell);
        }
        self.spell_ability_for(c, mode)
    }

    /// While choosing the spell `item`'s targets, when its cost depends on them: whether it can
    /// still be paid with `targets` as those chosen so far, whatever is chosen after them (CR
    /// 601.2c, 601.2f). With `stop`, those are all of them.
    fn w3cd_payable_with(&self, item: &StackItem, targets: Vec<Chosen>, stop: bool) -> bool {
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let (p, c) = (item.controller, item.source);
        let price = |t: &[Chosen]| self.spell_cost(p, c, mode, t);
        let targets = if stop {
            Some(targets)
        } else {
            let it = StackItem {
                targets,
                ..item.clone()
            };
            self.w3cd_cheapest_targets(&it, self.ability_of(item), &price)
        };
        targets.is_some_and(|t| {
            self.can_pay_for(
                p,
                &price(&t),
                self.harmonize_creature(c, mode),
                pay_for_spell(c, mode.mode),
            )
        })
    }

    /// `p` cast the spell `item`: "the next spell" changes it used are gone, and it counts for "the
    /// first ... each turn".
    pub(super) fn w3cd_spell_cast(&mut self, item: &StackItem) {
        if !self.w3cd.on {
            return;
        }
        let (p, turn) = (item.controller, self.turn);
        let mode = CastMode {
            alt: item.alt,
            mode: item.mode,
            ..CastMode::default()
        };
        let spell = self.w3cd_spell(item.source, mode);
        let mut changes = std::mem::take(&mut self.w3cd.turn_changes);
        changes.retain(|t| {
            t.turn == turn
                && !(t.next && t.player == p && self.w3cd_is(p, &spell, t.spells, t.source, &item.targets))
        });
        self.w3cd.turn_changes = changes;
        self.w3cd.casts.retain(|c| c.1 == turn);
        self.w3cd.casts.push((p, turn, spell));
    }
}
