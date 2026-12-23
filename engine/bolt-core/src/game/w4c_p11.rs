//! Push 4, lane P11: target and card restrictions that compose (`Filter::w4c_p11`).
//!
//! `Filter::w4c_p11` is a list of checks that must all hold, on top of what the rest of the filter
//! says. `AnyOf`, `AllOf` and `Not` combine them, so a new card needs a new list, not a new field:
//! - "creature with toughness 4 or greater": `Filter::CREATURE` with `[ToughnessAtLeast(4)]`;
//! - "artifact and/or enchantment card from your graveyard": a graveyard filter with
//!   `[AnyOf(&[Artifact, Enchantment])]`;
//! - "green or white creature": `Filter::CREATURE` with `[AnyOf(&[OfColor(4), OfColor(0)])]`;
//! - "creature or Spacecraft": `any_permanent` with `[AnyOf(&[Creature, Subtype("Spacecraft")])]`.
//!
//! Hooks in game.rs, each doing nothing for a filter whose list is empty (every other card's):
//! - `Game::filter_extras_ok` (every candidate, and again on resolution, CR 608.2b);
//! - `Game::slot_ok` (and `legal_actions` for players, which that skips), for checks that read the spell or ability itself: its other targets, or its
//!   amount. Without the stack entry those answer "unknown", which passes;
//! - `Game::candidates` and `Game::target_ok`, for a filter that also takes exiled cards
//!   (`OrExiled`);
//! - `Game::w4c_p11_note_spell` once "whenever you cast a spell" has triggered: the spell's mana
//!   value becomes the amount of the triggers whose targets ask for it (`ManaValueAtMostAmount`).
//!
//! `W4cP11State` holds what was dealt damage this turn (Needle Drop) and who each attacker dealt
//! combat damage to (Hope of Ghirapur), each kept only if a card in the game asks
//! (`Game::w4c_p11_asks`); and the players who can't cast noncreature spells until someone's next
//! turn, checked where Rule of Law is (the priority offer, free-cast windows, paradigm and
//! Panglacial Wurm).
//!
//! Lane P11b, each also gated: `Game::loyalty_actions` skips a planeswalker that lost its abilities
//! once `LoseAllAbilitiesUntilEndOfTurn` was used; the Aura state-based action asks
//! `Game::w4c_p11_aura_fits`; and `Decision::GraveyardAuraEntersAttachedTo` has its own options and
//! answer while `W4cP11State::returning` is that Aura.

use super::*;
use crate::W3cHKinds;

/// One restriction on a target or card (`Filter::w4c_p11`). A characteristic is the object's in the
/// zone it's in: a permanent's as it is now, a card's printed ones, a spell's of the half being cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP11Check {
    /// No colors (CR 105.2c): a face-down creature too, and an ability's source.
    Colorless,
    /// This color, WUBRG index.
    OfColor(u8),
    Artifact,
    Creature,
    /// Auras included.
    Enchantment,
    Land,
    Planeswalker,
    Instant,
    Sorcery,
    Legendary,
    Subtype(&'static str),
    /// Any player's commander, whoever controls it.
    Commander,
    /// A creature with toughness at least this.
    ToughnessAtLeast(i32),
    /// A permanent with a counter of any kind on it.
    HasCounter,
    /// A permanent that entered the battlefield this turn (a change of control isn't entering).
    EnteredThisTurn,
    Tapped,
    Attacking,
    /// A permanent with an Equipment attached.
    Equipped,
    /// CR 700.9.
    Modified,
    /// Mana value, a spell's X included (CR 202.3e).
    ManaValueAtLeast(u32),
    ManaValueAtMost(u32),
    /// Mana value at most the ability's amount. In a "whenever you cast a spell" trigger, that's the
    /// spell's mana value as it was cast (Hammerhead Tyrant). Only at the top of the list.
    ManaValueAtMostAmount,
    /// Mana value equal to the ability's amount, as `ManaValueAtMostAmount` (Krile Baldesion). Only at
    /// the top of the list.
    ManaValueEqualsAmount,
    /// Mana value at most the number of counters among permanents you control (Dimension X Pizzasaur).
    ManaValueAtMostYourCounters,
    /// Has no activated or triggered mana ability (CR 605.1; Midnight Arsonist).
    NoManaAbilities,
    /// A creature blocking the creature the source is attached to: the one it was attached to as the
    /// target was chosen (Plasma Caster). Only at the top of the list.
    BlockingEquipped,
    /// In the same graveyard as each other target of the same word (Spurnmage Advocate). The first is
    /// legal only if a second could follow it.
    SameGraveyard,
    /// A card in the graveyard of the player in this target slot ("from their graveyard").
    GraveyardOf(u8),
    /// Shares a creature type with each other target of the same word (Secret Tunnel). The first is
    /// legal only if a second could follow it.
    SharesCreatureType,
    /// Has the same toughness as each other target of the same word (V.A.T.S.).
    EqualToughness,
    /// The same word's targets can each be given a different one of these roles: "up to one target
    /// artifact card, up to one target enchantment card, ..." as one word with a slot per role, so
    /// any of them can be left out (Reconstruct History).
    DistinctRoles(&'static [W4cP11Check]),
    /// "... or exiled card that ...": the filter also takes face-up exiled cards that pass these. The
    /// rest of the list still applies to them; the rest of the filter (its zones, its controller)
    /// doesn't. Only at the top of the list (Sorceress's Schemes).
    OrExiled(&'static [W4cP11Check]),
    /// "You own".
    OwnedByYou,
    /// A card with flashback printed on it (CR 702.34), so not harmonize.
    Flashback,
    /// A card with warp printed on it (CR 702.185), however it got where it is (Blade of the Swarm).
    Warp,
    /// A player the ability's source dealt combat damage to this turn, for a filter of players; no
    /// object passes. Only at the top of the list (Hope of Ghirapur).
    DealtCombatDamageBySource,
    /// Was dealt damage this turn, combat damage or not: a creature, planeswalker or battle that's
    /// still the same object, or, at the top of the list, a player (Needle Drop).
    DealtDamageThisTurn,
    /// Mana value at most the number of cards in the graveyard of its controller, a spell's or a
    /// permanent's (Drown in the Loch).
    ManaValueAtMostItsControllersGraveyard,
    AnyOf(&'static [W4cP11Check]),
    AllOf(&'static [W4cP11Check]),
    Not(&'static W4cP11Check),
}

impl W4cP11Check {
    /// Whether `f` takes exiled cards at all.
    pub(super) fn takes_exiled(f: &Filter) -> bool {
        f.w4c_p11.iter().any(|c| matches!(c, W4cP11Check::OrExiled(_)))
    }
}

/// `p` can't cast noncreature spells until `until_turn_of`'s next turn (made on turn `made`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoncreatureLock {
    pub p: PlayerId,
    pub until_turn_of: PlayerId,
    pub made: u32,
}

/// Lane P11's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cP11State {
    /// (attacker, its zcc, the player it dealt combat damage to, the turn).
    pub hits: Vec<(ObjId, u32, PlayerId, u32)>,
    /// What was dealt damage, and the turn.
    pub damaged: Vec<(Chosen, u32)>,
    /// How many of the game's objects `w4c_p11_asks` has looked at, and whether any has a filter
    /// with `DealtCombatDamageBySource`, `DealtDamageThisTurn`.
    pub asked: (usize, bool, bool),
    pub locks: Vec<NoncreatureLock>,
    /// Something lost all its abilities to this lane's effect: the loyalty offer looks from then on.
    pub abilities_lost: bool,
    /// The Aura card being returned, while its controller chooses what it enters attached to.
    pub returning: Option<ObjId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP11Effect {
    /// "Until your next turn, target player can't cast noncreature spells" (the player in slot
    /// `player`; Hope of Ghirapur).
    CantCastNoncreatureUntilYourNextTurn { player: u8 },
    /// The player in slot `player` shuffles the target cards in the `n` slots from `first` on into
    /// their library (Quandrix Command). With no card chosen the library is still shuffled (CR
    /// 701.24e); with some chosen and none left to move, it isn't (CR 701.24d).
    ShuffleTargetsIntoLibrary { player: u8, first: u8, n: u8 },
    /// The permanent in `slot` loses all abilities until end of turn, a planeswalker's loyalty
    /// abilities too (Flourishing Grapple).
    LoseAllAbilitiesUntilEndOfTurn { slot: u8 },
    /// Return the card in `slot` from your graveyard to the battlefield. For an Aura you choose what
    /// it enters attached to (CR 303.4f): a permanent, a player, or for Animate Dead's kind a creature
    /// card in a graveyard. If there's nothing, it stays where it is (CR 303.4g; Rescue Skiff).
    ReturnFromYourGraveyard { slot: u8 },
}

/// Subtypes of noncreature types missing from `NONCREATURE_SUBTYPES` that a creature can have.
const MORE_NONCREATURE_SUBTYPES: [&str; 12] = [
    "Spacecraft",
    "Fortification",
    "Contraption",
    "Attraction",
    "Blood",
    "Map",
    "Powerstone",
    "Junk",
    "Gold",
    "Incubator",
    "Lander",
    "Background",
];

impl Game {
    /// `Filter::w4c_p11`: false once a check is known to fail.
    #[inline(never)]
    pub(super) fn w4c_p11_filter_ok(
        &self,
        f: &Filter,
        p: PlayerId,
        id: ObjId,
        item: Option<&StackItem>,
    ) -> bool {
        f.w4c_p11
            .iter()
            .all(|&c| self.w4c_p11_check(c, f, p, id, item) != Some(false))
    }

    /// Whether `id` passes `c`; `None` if that depends on a stack entry that isn't given.
    fn w4c_p11_check(
        &self,
        c: W4cP11Check,
        f: &Filter,
        p: PlayerId,
        id: ObjId,
        item: Option<&StackItem>,
    ) -> Option<bool> {
        use W4cP11Check as C;
        let o = self.obj(id);
        let here = o.zone == Zone::Battlefield;
        Some(match c {
            C::Colorless => !self.w4c_p11_colors(id).contains(&true),
            C::OfColor(k) => self.w4c_p11_colors(id)[k as usize],
            C::Artifact => self.w4c_p11_types(id).artifact,
            C::Creature => self.w4c_p11_types(id).creature,
            C::Enchantment => self.w4c_p11_types(id).enchantment,
            C::Land => self.w4c_p11_types(id).land,
            C::Planeswalker => self.w4c_p11_types(id).planeswalker,
            C::Instant => self.w4c_p11_types(id).instant,
            C::Sorcery => self.w4c_p11_types(id).sorcery,
            C::Legendary => self.w4c_p11_types(id).legendary,
            C::Subtype(s) => self.has_subtype(id, s),
            C::Commander => self.is_commander(id),
            C::ToughnessAtLeast(n) => {
                let toughness = if here {
                    self.toughness(id)
                } else {
                    self.def_of(id).toughness
                };
                self.w4c_p11_types(id).creature && toughness >= n
            }
            C::HasCounter => here && self.w4c_p11_has_counter(id),
            C::EnteredThisTurn => here && o.entered_turn == self.turn,
            C::Tapped => here && o.tapped,
            C::Attacking => here && self.combat.as_ref().is_some_and(|b| b.attackers.contains(&id)),
            C::Equipped => here && self.lpf_equipped(id),
            C::Modified => self.lph_is_modified(id),
            C::ManaValueAtLeast(n) => self.w4c_p11_mana_value(id) >= n,
            C::ManaValueAtMost(n) => self.w4c_p11_mana_value(id) <= n,
            C::ManaValueAtMostAmount => i64::from(self.w4c_p11_mana_value(id)) <= i64::from(item?.amount),
            C::ManaValueEqualsAmount => i64::from(self.w4c_p11_mana_value(id)) == i64::from(item?.amount),
            C::ManaValueAtMostYourCounters => {
                let on = |x| self.w3ch_count_on(x, W3cHKinds::Any).max(0);
                self.w4c_p11_mana_value(id) as i32 <= self.permanents(p).map(on).sum::<i32>()
            }
            C::NoManaAbilities => here && !self.w4c_p11_has_mana_ability(id),
            C::BlockingEquipped => {
                let item = item?;
                let now = || self.obj(item.source).attached_to.map(|a| a.0);
                let equipped = if item.targets.is_empty() {
                    now()
                } else {
                    item.extra
                };
                let blocks = |on| self.combat.as_ref().is_some_and(|b| b.blocks.contains(&(id, on)));
                here && equipped.is_some_and(blocks)
            }
            C::SameGraveyard => {
                let item = item?;
                let others = self.w4c_p11_other_targets(item, f, id);
                if others.is_empty() && !item.targets.contains(&Chosen::Object(id, o.zcc)) {
                    let mut probe = item.clone();
                    probe.targets.push(Chosen::Object(id, o.zcc));
                    self.candidates(f, p)
                        .into_iter()
                        .any(|t| matches!(t, Target::Object(y) if y != id && self.slot_ok(&probe, f, t)))
                } else {
                    others.iter().all(|&y| self.obj(y).owner == o.owner)
                }
            }
            C::GraveyardOf(slot) => match *item?.targets.get(slot as usize)? {
                Chosen::Player(q) => o.zone == Zone::Graveyard && o.owner == q,
                Chosen::Object(..) => false,
            },
            C::SharesCreatureType => {
                let item = item?;
                let others = self.w4c_p11_other_targets(item, f, id);
                if others.is_empty() && !item.targets.contains(&Chosen::Object(id, o.zcc)) {
                    // The first of the pair: something else must be able to follow it.
                    let mut probe = item.clone();
                    probe.targets.push(Chosen::Object(id, o.zcc));
                    self.candidates(f, p)
                        .into_iter()
                        .any(|t| matches!(t, Target::Object(y) if y != id && self.slot_ok(&probe, f, t)))
                } else {
                    others.iter().all(|&y| self.w4c_p11_share_creature_type(id, y))
                }
            }
            C::EqualToughness => self
                .w4c_p11_other_targets(item?, f, id)
                .iter()
                .all(|&y| self.toughness(y) == self.toughness(id)),
            C::DistinctRoles(roles) => {
                let mut cards = vec![id];
                if let Some(item) = item {
                    cards.extend(self.w4c_p11_other_targets(item, f, id));
                }
                let fits: Vec<Vec<bool>> = cards
                    .iter()
                    .map(|&y| {
                        roles
                            .iter()
                            .map(|&r| self.w4c_p11_check(r, f, p, y, item) == Some(true))
                            .collect()
                    })
                    .collect();
                let mut taken = vec![None; roles.len()];
                (0..cards.len()).all(|k| assign_role(k, &fits, &mut taken, &mut vec![false; roles.len()]))
            }
            C::OrExiled(list) => {
                return if o.zone == Zone::Exile {
                    self.w4c_p11_check(C::AllOf(list), f, p, id, item)
                } else {
                    Some(true)
                };
            }
            C::OwnedByYou => o.owner == p,
            C::Flashback => {
                let d = self.def_of(id);
                d.flashback.is_some() && !d.harmonize && !self.w4c_p11_hidden(id)
            }
            C::Warp => self.def_of(id).warp.is_some() && !self.w4c_p11_hidden(id),
            C::DealtCombatDamageBySource => false,
            C::DealtDamageThisTurn => {
                let damaged = (Chosen::Object(id, o.zcc), self.turn);
                self.w4c_p11.damaged.contains(&damaged)
            }
            C::ManaValueAtMostItsControllersGraveyard => {
                let controller = self.w4c_p11_spell(id).map_or(o.controller, |i| i.controller);
                self.w4c_p11_mana_value(id) as usize <= self.players[controller].graveyard.len()
            }
            C::AnyOf(list) => {
                let mut unknown = false;
                for &c in list {
                    match self.w4c_p11_check(c, f, p, id, item) {
                        Some(true) => return Some(true),
                        Some(false) => {}
                        None => unknown = true,
                    }
                }
                return (!unknown).then_some(false);
            }
            C::AllOf(list) => {
                let mut unknown = false;
                for &c in list {
                    match self.w4c_p11_check(c, f, p, id, item) {
                        Some(true) => {}
                        Some(false) => return Some(false),
                        None => unknown = true,
                    }
                }
                return (!unknown).then_some(true);
            }
            C::Not(c) => !self.w4c_p11_check(*c, f, p, id, item)?,
        })
    }

    /// Whether the permanent `id` has a mana ability now, activated or triggered (CR 605.1), printed or
    /// given to it.
    fn w4c_p11_has_mana_ability(&self, id: ObjId) -> bool {
        let (d, t) = (self.def_of(id), self.types_of(id));
        if !self.lost_abilities(id) {
            let e = &d.mana_ext;
            let triggered = d.lands_add_same
                || e.enchanted_land_extra_any
                || e.enchanted_land_extra_color.is_some()
                || e.your_subtype_lands_add.is_some()
                || e.all_lands_add_same
                || e.your_creatures_add.is_some()
                || e.basic_lands_add_extra
                || e.imprinted_name_lands_add_same
                || e.chosen_color_basics_add
                || e.chosen_color_lands_add
                || e.colorless_adds_c;
            if triggered || Game::has_mana_ability(d) {
                return true;
            }
        }
        // A land's own, or one another permanent gives it: whether it could tap for mana if untapped.
        (t.land || t.creature) && {
            let mut g = self.clone();
            let o = g.obj_mut(id);
            (o.tapped, o.since_turn) = (false, 0);
            let p = o.controller;
            g.single_sources(p).iter().any(|s| s.0 == id)
        }
    }

    /// The other objects chosen for the same "target" word (slots with the same filter, as
    /// `Game::same_word_slots`), if they're still where they were.
    fn w4c_p11_other_targets(&self, item: &StackItem, f: &Filter, id: ObjId) -> Vec<ObjId> {
        let filters = &self.ability_of(item).targets;
        item.targets
            .iter()
            .enumerate()
            .filter(|&(i, _)| filters.get(i) == Some(f))
            .filter_map(|(_, &t)| match t {
                Chosen::Object(y, zcc) if y != id && self.obj(y).zcc == zcc => Some(y),
                _ => None,
            })
            .collect()
    }

    /// The entry of the spell `id` on the stack.
    fn w4c_p11_spell(&self, id: ObjId) -> Option<&StackItem> {
        let find = |kind| self.items.iter().rfind(|i| i.source == id && i.kind == kind);
        find(StackKind::Spell)
            .or_else(|| find(StackKind::SpellCopy)) // the card has left; only its copy is there
            .filter(|_| self.obj(id).zone == Zone::Stack)
    }

    /// Its card types: a card's printed ones off the battlefield and the stack; a spell cast as an
    /// Adventure or Omen has only that half's (CR 715.3b).
    fn w4c_p11_types(&self, id: ObjId) -> crate::card::Types {
        let d = self.def_of(id);
        match self.obj(id).zone {
            Zone::Battlefield => self.types_of(id),
            Zone::Stack => match (&d.omen, self.w4c_p11_spell(id)) {
                (Some(half), Some(i))
                    if i.mode == Some(OMEN_MODE) && !d.subsystems.split_card && !d.zones.room =>
                {
                    crate::card::Types {
                        instant: half.instant,
                        sorcery: !half.instant,
                        ..crate::card::Types::default()
                    }
                }
                _ => self.types_of(id),
            },
            Zone::Exile if self.w4c_p11_hidden(id) => crate::card::Types::default(),
            _ => d.types,
        }
    }

    /// Its colors now; a spell cast as an Adventure or Omen has that half's (CR 715.3b), a prototyped
    /// one its prototype's (CR 718.3b).
    fn w4c_p11_colors(&self, id: ObjId) -> [bool; 5] {
        let d = self.def_of(id);
        let lattice = !self.lppa.lattices.is_empty() && self.lppa_lattice_on(); // everything is colorless
        if let (false, Some(i)) = (lattice, self.w4c_p11_spell(id)) {
            match (&d.omen, d.mana_ext.prototype) {
                (Some(half), _) if i.mode == Some(OMEN_MODE) && !d.subsystems.split_card => {
                    return cost_colors(&half.cost);
                }
                (_, Some((.., colors))) if self.obj(id).prototyped => return colors,
                _ => {}
            }
        }
        self.colors_of(id)
    }

    /// A card face down in exile has no characteristics (CR 406.3).
    fn w4c_p11_hidden(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Exile && self.exiled_face_down(id)
    }

    /// The exiled cards `f` looks at (`W4cP11Check::OrExiled`): none for every other filter.
    pub(super) fn w4c_p11_exiled(&self, f: &Filter) -> &[ObjId] {
        if !f.w4c_p11.is_empty() && W4cP11Check::takes_exiled(f) {
            &self.exile
        } else {
            &[]
        }
    }

    /// Whether player `q` can be `item`'s target for `f`: only two checks are about players, so a list
    /// without them leaves players alone.
    pub(super) fn w4c_p11_player_ok(&self, f: &Filter, item: &StackItem, q: PlayerId) -> bool {
        let (st, turn) = (&self.w4c_p11, self.turn);
        if f.w4c_p11.contains(&W4cP11Check::DealtDamageThisTurn)
            && !st.damaged.contains(&(Chosen::Player(q), turn))
        {
            return false;
        }
        if !f.w4c_p11.contains(&W4cP11Check::DealtCombatDamageBySource) {
            return true;
        }
        // The source as it was on the battlefield, or as the card its own sacrifice made it.
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        st.hits
            .iter()
            .any(|&(a, z, hit, t)| a == item.source && (z == zcc || z + 1 == zcc) && hit == q && t == turn)
    }

    /// Whether any card in the game has a target filter with `DealtCombatDamageBySource` and with
    /// `DealtDamageThisTurn`. Each object is looked at once, as the card it started as: a permanent
    /// can become a copy only of something that's in the game too.
    fn w4c_p11_asks(&mut self) -> (bool, bool) {
        let (seen, mut by_source, mut any) = self.w4c_p11.asked;
        for o in &self.objects[seen..] {
            let d = &self.defs[o.def];
            for d in std::iter::once(d).chain(d.back.as_deref()) {
                let abilities = d
                    .activated
                    .iter()
                    .map(|x| &x.ability)
                    .chain(d.triggers.iter().map(|x| &x.ability))
                    .chain(&d.spell)
                    .chain(&d.modes)
                    .chain(d.omen.as_ref().map(|h| &h.spell));
                for f in abilities.flat_map(|x| &x.targets) {
                    by_source |= f.w4c_p11.contains(&W4cP11Check::DealtCombatDamageBySource);
                    any |= f.w4c_p11.contains(&W4cP11Check::DealtDamageThisTurn);
                }
            }
        }
        self.w4c_p11.asked = (self.objects.len(), by_source, any);
        (by_source, any)
    }

    /// Attacker `a` dealt combat damage to `q`: remembered for the turn if a card in the game asks.
    pub(super) fn w4c_p11_combat_hit(&mut self, a: ObjId, q: PlayerId) {
        if self.w4c_p11_asks().0 {
            let (zcc, turn) = (self.obj(a).zcc, self.turn);
            self.w4c_p11.hits.retain(|h| h.3 == turn);
            self.w4c_p11.hits.push((a, zcc, q, turn));
        }
    }

    /// `target` was dealt `amount` damage: remembered for the turn if a card in the game asks.
    pub(super) fn w4c_p11_damaged(&mut self, target: Target, amount: i32) {
        if amount > 0 && self.w4c_p11_asks().1 {
            let turn = self.turn;
            let hit = match target {
                Target::Player(p) => Chosen::Player(p),
                Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
            };
            self.w4c_p11.damaged.retain(|h| h.1 == turn);
            if !self.w4c_p11.damaged.contains(&(hit, turn)) {
                self.w4c_p11.damaged.push((hit, turn));
            }
        }
    }

    /// Whether `p` can't cast a spell now that is (not) a creature spell.
    pub(super) fn w4c_p11_spell_locked(&self, p: PlayerId, creature: bool) -> bool {
        !creature
            && self
                .w4c_p11
                .locks
                .iter()
                .any(|l| l.p == p && self.lpu.turn_began[l.until_turn_of] <= l.made)
    }

    /// Whether the cast `a` is one `p` can't make: by the types of the face, half or face-down
    /// spell it casts.
    pub(super) fn w4c_p11_offer_locked(&self, p: PlayerId, a: &Action) -> bool {
        let front = |c: ObjId| self.def_of(c).types.creature;
        let back = |c: ObjId| self.def_of(c).back.as_ref().is_some_and(|b| b.types.creature);
        let creature = match *a {
            Action::CastOmen(_) => false, // an Adventure, Omen, prepared or split half, a Room's door
            Action::CastModal(c, 1) if self.casts_back_face(c) => back(c),
            Action::CastFromGraveyardAs(c, DISTURB_CAST) => back(c),
            Action::CastAlternative(c) if self.def_of(c).morph.is_some() => true, // face down
            Action::CastAlternative(c) if self.def_of(c).mana_ext.bestow => false, // CR 702.103b
            Action::Cast(c)
            | Action::CastKicked(c)
            | Action::CastWith(c, _)
            | Action::CastFlashback(c)
            | Action::CastModal(c, _)
            | Action::CastAlternative(c)
            | Action::CastX(c, _)
            | Action::CastFromGraveyard(c)
            | Action::CastFromGraveyardAs(c, _)
            | Action::CastHarmonize(c, _) => front(c),
            _ => return false, // not a cast
        };
        self.w4c_p11_spell_locked(p, creature)
    }

    fn w4c_p11_mana_value(&self, id: ObjId) -> u32 {
        match self.w4c_p11_spell(id) {
            Some(i) => self.w4c_p11_cast_mana_value(i),
            None => self.def_of(id).cost.mana_value(),
        }
    }

    /// The mana value of the spell cast as `item`, X included; only the half being cast of an
    /// Adventure, Omen or split card (CR 202.3e, 709.3b, 715.3b).
    fn w4c_p11_cast_mana_value(&self, item: &StackItem) -> u32 {
        let d = self.def_of(item.source);
        let cost = match (&d.omen, d.mana_ext.prototype) {
            (Some(half), _) if item.mode == Some(OMEN_MODE) && !d.subsystems.split_card => half.cost,
            (_, Some((cost, ..))) if self.obj(item.source).prototyped => cost,
            _ => self.cast_mana_cost(item),
        };
        cost.mana_value() + u32::from(cost.x) * u32::from(item.x)
    }

    /// `item` was cast and the triggers from `before` on are about it: its mana value is the amount
    /// of those with a target limited by it (`W4cP11Check::ManaValueAtMostAmount`).
    pub(super) fn w4c_p11_note_spell(&mut self, before: usize, item: &StackItem) {
        for i in before..self.triggered.len() {
            let limited = self.ability_of(&self.triggered[i]).targets.iter().any(|f| {
                f.w4c_p11.contains(&W4cP11Check::ManaValueAtMostAmount)
                    || f.w4c_p11.contains(&W4cP11Check::ManaValueEqualsAmount)
            });
            if limited {
                self.triggered[i].amount = self.w4c_p11_cast_mana_value(item) as i32;
            }
        }
    }

    /// Whether the permanent `id` has a counter of any kind on it (CR 122.1), the kinds kept as flags
    /// or in lists included.
    fn w4c_p11_has_counter(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        !self.counter_kinds_on(id).is_empty()
            || o.keyword_counters != Keywords::NONE
            || o.finality
            || o.decayed
            || o.corpse_counter
            || (o.defense > 0 && self.types_of(id).battle)
            || self.lppd_toughness_counters(id) != 0
            || self.vows.iter().any(|v| v.0 == id && v.1 == o.zcc)
    }

    /// Whether `a` and `b` have a creature type in common now (CR 205.3m), with what statics,
    /// changeling and "every creature type" give them.
    fn w4c_p11_share_creature_type(&self, a: ObjId, b: ObjId) -> bool {
        let both = |s: &str| {
            !NONCREATURE_SUBTYPES.contains(&s)
                && !MORE_NONCREATURE_SUBTYPES.contains(&s)
                && self.has_subtype(a, s)
                && self.has_subtype(b, s)
        };
        // Every type either could have: printed on something here, given by a static or an effect.
        // "Shapeshifter" stands for all of them, for two with every creature type.
        let given = [a, b].into_iter().any(|x| {
            let o = self.obj(x);
            self.def_of(x).subtypes.iter().any(|s| both(s))
                || o.extra_subtypes.iter().any(|s| both(s))
                || o.chosen_type.as_deref().is_some_and(both)
                || o.subtype_override.is_some_and(both)
                || o.eot_subtype.is_some_and(|(_, s)| both(s))
                || o.eot_creature.is_some_and(|e| both(e.3))
                || self
                    .type_changes(x)
                    .any(|c| c.subtypes.iter().any(|s| both(s)) || c.creature_form.is_some_and(both))
        });
        given
            || both("Shapeshifter")
            || self.battlefield.iter().any(|&x| {
                let d = self.def_of(x);
                d.statics.iter().any(|s| s.subtype.is_some_and(both))
                    || d.enchanted_creature_type_becomes.is_some_and(both)
                    || d.subtypes.iter().any(|s| both(s))
            })
    }

    pub(super) fn w4c_p11_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP11Effect) {
        match e {
            W4cP11Effect::CantCastNoncreatureUntilYourNextTurn { player } => {
                for p in self.players_for(item, legal, Who::TargetPlayer(player)) {
                    let (until_turn_of, made) = (item.controller, self.turn);
                    self.w4c_p11.locks.push(NoncreatureLock {
                        p,
                        until_turn_of,
                        made,
                    });
                }
            }
            W4cP11Effect::ShuffleTargetsIntoLibrary { player, first, n } => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(player))
                    .into_iter()
                    .next()
                else {
                    return; // no longer a legal target: nobody shuffles
                };
                let chosen = item.targets.len() > first as usize;
                let mut moved = false;
                for slot in first..first + n {
                    if let Some(c) = Game::slot_object(item, legal, slot) {
                        self.move_to(c, Zone::Library);
                        moved |= self.obj(c).zone == Zone::Library;
                    }
                }
                if moved || !chosen {
                    self.shuffle_library(q);
                }
            }
            W4cP11Effect::LoseAllAbilitiesUntilEndOfTurn { slot } => {
                let on = Game::slot_object(item, legal, slot);
                if let Some(id) = on.filter(|&x| self.obj(x).zone == Zone::Battlefield) {
                    self.w4c_p11.abilities_lost = true;
                    let change = TypeChange {
                        turn: self.turn,
                        lose_abilities: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(id, change);
                }
            }
            W4cP11Effect::ReturnFromYourGraveyard { slot } => {
                let card = Game::slot_object(item, legal, slot);
                let Some(id) = card.filter(|&x| self.obj(x).zone == Zone::Graveyard) else {
                    return;
                };
                let p = item.controller;
                let d = self.def_of(id);
                if !d.aura && !d.reanimating_aura {
                    self.move_to_under(id, p);
                } else if !self.w4c_p11_aura_options(id, p).is_empty() {
                    self.w4c_p11.returning = Some(id);
                    self.ask(
                        p,
                        Decision::GraveyardAuraEntersAttachedTo {
                            aura: id,
                            auras: Vec::new(),
                            others: Vec::new(),
                            chosen: Vec::new(),
                            creatures_only: false,
                        },
                    );
                }
            }
        }
    }

    /// What the Aura card `aura` in a graveyard could enter attached to under `p`'s control: `Pick` an
    /// object, `ChoosePlayer` a player. Nothing here targets, so hexproof doesn't matter.
    pub(super) fn w4c_p11_aura_options(&self, aura: ObjId, p: PlayerId) -> Vec<Action> {
        if self.def_of(aura).reanimating_aura {
            return self
                .seats()
                .flat_map(|q| self.players[q].graveyard.iter().copied())
                .filter(|&c| self.def_of(c).types.creature)
                .map(Action::Pick)
                .collect();
        }
        let mut v: Vec<Action> = self.aura_hosts(aura, p).into_iter().map(Action::Pick).collect();
        let enchants = self.def_of(aura).spell.as_ref().and_then(|s| s.targets.first());
        if let Some(f) = enchants.filter(|f| f.players) {
            let protected = |q: PlayerId| {
                self.player_protected_until[q].is_some_and(|until| self.turn < until)
                    || (self.lppc.chaos_game && self.lpl_player_protected(q, p))
                    || (self.grpd.on && self.grpd_player_protected(q, p))
            };
            v.extend(
                self.seats()
                    .filter(|&q| Game::controller_ok(f.controller, p, q) && !protected(q))
                    .map(Action::ChoosePlayer),
            );
        }
        v
    }

    /// `p` chose `a` for the Aura card being returned.
    pub(super) fn w4c_p11_aura_returns(&mut self, aura: ObjId, a: Action, p: PlayerId) {
        self.w4c_p11.returning = None;
        match a {
            Action::Pick(x) if self.def_of(aura).reanimating_aura => {
                self.move_to_under(aura, p);
                if self.obj(aura).zone == Zone::Battlefield {
                    self.reanimate_attach(aura, x, p);
                }
            }
            Action::Pick(x) => {
                let zcc = self.obj(x).zcc;
                self.put_aura_attached(aura, x, zcc, p);
            }
            Action::ChoosePlayer(q) => {
                self.move_to_under(aura, p);
                if self.obj(aura).zone == Zone::Battlefield {
                    self.obj_mut(aura).enchanted_player = Some(q);
                }
            }
            _ => {}
        }
    }

    /// Whether the Aura `aura` may stay on `on` as far as its own list goes: "enchant creature or
    /// Spacecraft" lets go of an artifact that is neither any more (CR 704.5m; Tractor Beam).
    pub(super) fn w4c_p11_aura_fits(&self, aura: ObjId, on: ObjId) -> bool {
        let d = self.def_of(aura);
        let enchants = d.spell.as_ref().and_then(|s| s.targets.first());
        !d.aura
            || enchants.is_none_or(|f| {
                f.w4c_p11.is_empty() || self.w4c_p11_filter_ok(f, self.obj(aura).controller, on, None)
            })
    }
}

/// The colors of a mana cost (CR 105.2).
fn cost_colors(cost: &ManaCost) -> [bool; 5] {
    let mut c = [0, 1, 2, 3, 4].map(|i| cost.colored[i] > 0 || cost.twobrid[i] > 0);
    for (&(a, b), &n) in crate::mana::PAIRS.iter().zip(&cost.hybrid) {
        if n > 0 {
            c[a] = true;
            c[b] = true;
        }
    }
    c
}

/// Gives card `k` a role it fits, moving earlier cards to other roles if needed (augmenting paths).
fn assign_role(k: usize, fits: &[Vec<bool>], taken: &mut [Option<usize>], tried: &mut [bool]) -> bool {
    for r in 0..taken.len() {
        if fits[k][r] && !tried[r] {
            tried[r] = true;
            if taken[r].is_none_or(|other| assign_role(other, fits, taken, tried)) {
                taken[r] = Some(k);
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{Ability, Trigger, When};
    use W4cP11Check as C;

    const BEAR: usize = 0; // green 2/2 Bear, {1}{G}
    const GOLEM: usize = 1; // colorless artifact 4/5 Golem, {5}
    const ELF: usize = 2; // white 1/1 Elf, {W}
    const ELF_BEAR: usize = 3; // black 1/5 Elf Bear, {3}{B}
    const FURNACE: usize = 4; // artifact land
    const AURA: usize = 5; // enchantment, Aura, {W}
    const BOLT: usize = 6; // instant, {R}, flashback
    const RITE: usize = 7; // sorcery, {X}{R}
    const WALKER: usize = 8; // planeswalker, {4}
    const SHIP: usize = 9; // artifact Spacecraft, {2}
    const CHANGELING: usize = 10; // blue 2/2, {1}{U}
    const LISTENER: usize = 11; // two "whenever you cast a spell" triggers
    const HAMMER: usize = 12; // artifact enchantment, {2}{R}

    const PERMANENT: Filter = Filter {
        players: false,
        creatures: false,
        planeswalkers: false,
        any_permanent: true,
        ..Filter::ANY
    };
    const CARD: Filter = Filter {
        any_permanent: false,
        graveyard: Some(false),
        ..PERMANENT
    };
    const SPELL: Filter = Filter {
        any_permanent: false,
        spells: true,
        ..PERMANENT
    };
    const CAPPED: Filter = Filter {
        w4c_p11: &[C::ManaValueAtMostAmount],
        ..PERMANENT
    };

    fn also(f: Filter, checks: &'static [C]) -> Filter {
        Filter { w4c_p11: checks, ..f }
    }

    fn defs() -> Arc<Vec<CardDef>> {
        let creature = |name: &str, cost: &str, p, t, subs: &[&str], colors: &[usize]| {
            let mut d = CardDef::creature(name, cost, p, t, Keywords::NONE);
            d.subtypes = subs.iter().map(|s| s.to_string()).collect();
            d.colors = [0, 1, 2, 3, 4].map(|k| colors.contains(&k));
            d
        };
        let other = |name: &str, cost: &str, colors: &[usize], types: crate::card::Types| {
            let mut d = creature(name, cost, 0, 0, &[], colors);
            d.types = types;
            d
        };
        let none = crate::card::Types::default();
        let artifact = crate::card::Types {
            artifact: true,
            ..none
        };
        let mut golem = creature("Golem", "{5}", 4, 5, &["Golem"], &[]);
        golem.types.artifact = true;
        let mut aura = other(
            "Aura",
            "{W}",
            &[0],
            crate::card::Types {
                enchantment: true,
                ..none
            },
        );
        aura.subtypes = vec!["Aura".into()];
        let mut bolt = other(
            "Bolt",
            "{R}",
            &[3],
            crate::card::Types {
                instant: true,
                ..none
            },
        );
        bolt.flashback = ManaCost::parse("{3}{R}");
        let mut ship = other("Ship", "{2}", &[], artifact);
        ship.subtypes = vec!["Spacecraft".into()];
        let mut changeling = creature("Changeling", "{1}{U}", 2, 2, &["Shapeshifter"], &[1]);
        changeling.changeling = true;
        let mut listener = creature("Listener", "{9}", 1, 1, &["Spirit"], &[1]);
        for f in [CAPPED, PERMANENT] {
            listener.triggers.push(Trigger {
                when: When::YouCast,
                ability: Ability::new(vec![f], vec![]),
            });
        }
        Arc::new(vec![
            creature("Bear", "{1}{G}", 2, 2, &["Bear"], &[4]),
            golem,
            creature("Elf", "{W}", 1, 1, &["Elf"], &[0]),
            creature("Elf Bear", "{3}{B}", 1, 5, &["Elf", "Bear"], &[2]),
            other(
                "Furnace",
                "",
                &[],
                crate::card::Types {
                    land: true,
                    ..artifact
                },
            ),
            aura,
            bolt,
            other(
                "Rite",
                "{X}{R}",
                &[3],
                crate::card::Types {
                    sorcery: true,
                    ..none
                },
            ),
            other(
                "Walker",
                "{4}",
                &[],
                crate::card::Types {
                    planeswalker: true,
                    ..none
                },
            ),
            ship,
            changeling,
            listener,
            other(
                "Hammer",
                "{2}{R}",
                &[3],
                crate::card::Types {
                    enchantment: true,
                    ..artifact
                },
            ),
        ])
    }

    /// Each of `which` in `zone` for player 0, by position.
    fn game(which: &[usize], zone: Zone) -> (Game, Vec<ObjId>) {
        let mut g = Game::empty(defs(), 1, 0);
        g.turn = 3;
        let ids = which.iter().map(|&d| g.add_card(0, d, zone)).collect();
        (g, ids)
    }

    fn four_seats() -> Game {
        let deck = vec![BEAR; 60];
        let command = [LISTENER];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        Game::new_commander_seats(defs(), &[&deck[..]; 4], &[&command[..]; 4], options, 7, 0)
    }

    /// The card numbers offered to player 0 for `f`.
    fn offered(g: &Game, f: Filter) -> Vec<usize> {
        let mut v: Vec<usize> = g
            .candidates(&f, 0)
            .into_iter()
            .map(|t| match t {
                Target::Object(x) => g.obj(x).def,
                Target::Player(p) => panic!("player {p} offered"),
            })
            .collect();
        v.sort_unstable();
        v
    }

    /// Adds a creature with a "when this dies" trigger that targets `f`.
    fn asking(g: &mut Game, f: Filter) -> ObjId {
        let mut d = g.defs[BEAR].clone();
        d.triggers.push(Trigger {
            when: When::Dies,
            ability: Ability::new(vec![f], vec![]),
        });
        Arc::make_mut(&mut g.defs).push(d);
        g.add_card(0, g.defs.len() - 1, Zone::Battlefield)
    }

    fn seats_ok(g: &Game, it: &StackItem, f: Filter) -> Vec<bool> {
        g.seats().map(|q| g.slot_ok(it, &f, Target::Player(q))).collect()
    }

    #[test]
    fn a_filter_without_checks_is_unchanged() {
        assert!(Filter::ANY.w4c_p11.is_empty() && Filter::CREATURE.w4c_p11.is_empty());
        assert!(Filter::PLAYER.w4c_p11.is_empty());
        let all: Vec<usize> = (0..=HAMMER).collect();
        let (g, _) = game(&all, Zone::Battlefield);
        assert_eq!(
            offered(&g, Filter::CREATURE),
            [BEAR, GOLEM, ELF, ELF_BEAR, CHANGELING, LISTENER]
        );
        assert_eq!(offered(&g, PERMANENT), all);
        let (g, _) = game(&all, Zone::Graveyard);
        assert_eq!(offered(&g, CARD), all);
        let artifact = Filter {
            artifact_cards: true,
            ..CARD
        };
        assert_eq!(offered(&g, artifact), [GOLEM, FURNACE, SHIP, HAMMER]);
        let (g, _) = game(&all, Zone::Exile);
        for f in [PERMANENT, CARD, SPELL, artifact, also(CARD, &[C::Artifact])] {
            assert!(offered(&g, f).is_empty(), "nothing in exile");
        }
    }

    #[test]
    fn permanents_by_characteristic() {
        let all: Vec<usize> = (0..=HAMMER).filter(|d| ![BOLT, RITE].contains(d)).collect();
        let (mut g, ids) = game(&all, Zone::Battlefield);
        for &x in &ids {
            g.obj_mut(x).entered_turn = 2;
        }
        let id = |d: usize| ids[all.iter().position(|&x| x == d).unwrap()];
        let on = |g: &Game, checks| offered(g, also(PERMANENT, checks));
        assert_eq!(on(&g, &[C::Colorless]), [GOLEM, FURNACE, WALKER, SHIP]);
        assert_eq!(on(&g, &[C::Colorless, C::Not(&C::Land)]), [GOLEM, WALKER, SHIP]);
        assert_eq!(
            on(&g, &[C::AnyOf(&[C::OfColor(4), C::OfColor(0)])]),
            [BEAR, ELF, AURA]
        );
        assert_eq!(on(&g, &[C::ToughnessAtLeast(4)]), [GOLEM, ELF_BEAR]);
        assert_eq!(
            on(&g, &[C::AnyOf(&[C::Creature, C::Subtype("Spacecraft")])]).len(),
            7
        );
        assert_eq!(on(&g, &[C::Artifact, C::Enchantment]), [HAMMER]);
        assert_eq!(on(&g, &[C::AllOf(&[C::Artifact, C::Enchantment])]), [HAMMER]);
        assert_eq!(
            on(&g, &[C::ManaValueAtLeast(4), C::ManaValueAtMost(5)]),
            [GOLEM, ELF_BEAR, WALKER]
        );
        for none in [
            C::Legendary,
            C::Commander,
            C::HasCounter,
            C::EnteredThisTurn,
            C::Tapped,
            C::Attacking,
            C::Equipped,
            C::Modified,
            C::DealtDamageThisTurn,
        ] {
            for &x in &ids {
                assert_eq!(
                    g.w4c_p11_check(none, &PERMANENT, 0, x, None),
                    Some(false),
                    "{none:?}"
                );
            }
        }
        g.obj_mut(id(BEAR)).tapped = true;
        g.obj_mut(id(ELF)).entered_turn = 3;
        g.obj_mut(id(GOLEM)).since_turn = 3; // stolen this turn: it didn't enter
        assert_eq!(on(&g, &[C::Tapped]), [BEAR]);
        assert_eq!(on(&g, &[C::EnteredThisTurn]), [ELF]);
        // A counter of any kind.
        g.obj_mut(id(BEAR)).counters = -1;
        g.obj_mut(id(ELF)).stun = 1;
        g.obj_mut(id(ELF_BEAR)).kind_counters = 1;
        g.obj_mut(id(GOLEM)).keyword_counters = Keywords::FLYING;
        g.obj_mut(id(WALKER)).loyalty = 3;
        assert_eq!(on(&g, &[C::HasCounter]), [BEAR, GOLEM, ELF, ELF_BEAR, WALKER]);
        // Face down: a colorless 2/2.
        g.obj_mut(id(ELF_BEAR)).face_down = true;
        assert!(on(&g, &[C::Colorless]).contains(&ELF_BEAR));
        assert_eq!(on(&g, &[C::ToughnessAtLeast(4)]), [GOLEM]);
    }

    #[test]
    fn any_players_commander() {
        let mut g = four_seats();
        for p in 0..4 {
            let c = (0..g.objects.len() as u32)
                .map(ObjId)
                .find(|&c| g.obj(c).owner == p && g.obj(c).def == LISTENER)
                .expect("a commander");
            assert_eq!(g.w4c_p11_check(C::Commander, &PERMANENT, 0, c, None), Some(true));
        }
        let other = g.add_card(0, LISTENER, Zone::Battlefield);
        assert_eq!(
            g.w4c_p11_check(C::Commander, &PERMANENT, 0, other, None),
            Some(false)
        );
    }

    #[test]
    fn graveyard_cards_and_spells_by_type() {
        let all: Vec<usize> = (0..=HAMMER).collect();
        let (g, _) = game(&all, Zone::Graveyard);
        let on = |checks| offered(&g, also(CARD, checks));
        assert_eq!(
            on(&[C::AnyOf(&[C::Artifact, C::Enchantment])]),
            [GOLEM, FURNACE, AURA, SHIP, HAMMER]
        );
        assert_eq!(on(&[C::Instant]), [BOLT]);
        assert_eq!(on(&[C::Sorcery]), [RITE]);
        assert_eq!(on(&[C::Planeswalker]), [WALKER]);
        assert_eq!(on(&[C::ToughnessAtLeast(5)]), [GOLEM, ELF_BEAR]);
        assert!(on(&[C::HasCounter]).is_empty());

        let (mut g, ids) = game(&[GOLEM, AURA, BEAR, RITE], Zone::Stack);
        for &x in &ids {
            let it = StackItem {
                x: 4,
                ..Game::casting(x, 0)
            };
            g.items.push(it);
        }
        let either = also(SPELL, &[C::AnyOf(&[C::Artifact, C::Enchantment])]);
        assert_eq!(offered(&g, either), [GOLEM, AURA]);
        // X counts: {X}{R} with X 4 is 5.
        assert_eq!(offered(&g, also(SPELL, &[C::ManaValueAtLeast(5)])), [GOLEM, RITE]);
    }

    #[test]
    fn a_graveyard_card_or_an_exiled_one() {
        let f = also(CARD, &[C::OrExiled(&[C::Flashback, C::OwnedByYou])]);
        let (mut g, _) = game(&[RITE, BEAR], Zone::Graveyard);
        assert_eq!(
            offered(&g, f),
            [BEAR, RITE],
            "the exile half doesn't touch the rest"
        );
        let bolt = g.add_card(0, BOLT, Zone::Exile);
        g.add_card(0, RITE, Zone::Exile); // no flashback
        g.add_card(1, BOLT, Zone::Exile); // not yours
        assert_eq!(offered(&g, f), [BEAR, BOLT, RITE]);
        assert!(g.candidates(&f, 0).contains(&Target::Object(bolt)));
        // Face down in exile it has no abilities.
        let zcc = g.obj(bolt).zcc;
        g.face_down_exiled.push((bolt, zcc));
        assert_eq!(offered(&g, f), [BEAR, RITE]);
    }

    #[test]
    fn an_ability_by_its_sources_color() {
        let (mut g, ids) = game(&[GOLEM, BEAR], Zone::Battlefield);
        for &x in &ids {
            g.items.push(StackItem {
                kind: StackKind::Trigger(0),
                ..Game::casting(x, 0)
            });
        }
        let f = Filter {
            any_permanent: false,
            abilities: true,
            lppc_ability_you_control: true,
            w4c_p11: &[C::Colorless],
            ..PERMANENT
        };
        // (The engine lists a source on the battlefield twice for every filter of abilities.)
        let mut v = offered(&g, f);
        v.dedup();
        assert_eq!(v, [GOLEM]);
        assert!(g.candidates(&f, 1).is_empty(), "not their ability");
    }

    /// Player 0's stack entry for a spell with these slots, and `chosen` as its targets.
    fn entry(g: &mut Game, slots: Vec<Filter>, chosen: &[ObjId]) -> StackItem {
        let mut d = CardDef::spell("Test", "{1}", true, Ability::new(slots, vec![]));
        d.colors = [false; 5];
        Arc::make_mut(&mut g.defs).push(d);
        let source = g.add_card(0, g.defs.len() - 1, Zone::Stack);
        let targets = chosen.iter().map(|&x| Chosen::Object(x, g.obj(x).zcc)).collect();
        StackItem {
            targets,
            ..Game::casting(source, 0)
        }
    }

    #[test]
    fn targets_that_share_a_creature_type() {
        let (mut g, v) = game(&[BEAR, ELF, ELF_BEAR, GOLEM, SHIP], Zone::Battlefield);
        let kin = also(Filter::CREATURE, &[C::SharesCreatureType]);
        let ok = |g: &Game, it: &StackItem, x: ObjId| g.slot_ok(it, &kin, Target::Object(x));
        let first = entry(&mut g, vec![kin; 2], &[]);
        assert_eq!(
            v[..4].iter().map(|&x| ok(&g, &first, x)).collect::<Vec<_>>(),
            [true, true, true, false]
        );
        let second = entry(&mut g, vec![kin; 2], &[v[0]]);
        assert!(!ok(&g, &second, v[1]) && ok(&g, &second, v[2]));
        // Resolving: both, while they share a type; one alone once the other is gone.
        let both = entry(&mut g, vec![kin; 2], &[v[0], v[2]]);
        assert!(ok(&g, &both, v[0]) && ok(&g, &both, v[2]));
        g.obj_mut(v[2]).def = ELF;
        assert!(!ok(&g, &both, v[0]) && !ok(&g, &both, v[2]));
        g.move_to(v[2], Zone::Exile);
        assert!(ok(&g, &both, v[0]));
        // Every creature type.
        let c = g.add_card(0, CHANGELING, Zone::Battlefield);
        let c2 = g.add_card(0, CHANGELING, Zone::Battlefield);
        assert!(ok(&g, &first, v[3]) && g.w4c_p11_share_creature_type(c, v[3]));
        assert!(g.w4c_p11_share_creature_type(c, c2));
        assert!(
            !g.w4c_p11_share_creature_type(c, v[4]),
            "Spacecraft isn't a creature type"
        );
    }

    #[test]
    fn targets_with_equal_toughness() {
        let (mut g, v) = game(&[GOLEM, ELF_BEAR, BEAR], Zone::Battlefield);
        let equal = also(Filter::CREATURE, &[C::EqualToughness]);
        let ok = |g: &Game, it: &StackItem, x: ObjId| g.slot_ok(it, &equal, Target::Object(x));
        let first = entry(&mut g, vec![equal; 9], &[]);
        assert!(v.iter().all(|&x| ok(&g, &first, x)));
        let second = entry(&mut g, vec![equal; 9], &[v[0]]);
        assert!(ok(&g, &second, v[1]) && !ok(&g, &second, v[2]));
        g.obj_mut(v[2]).counters = 3;
        assert!(ok(&g, &second, v[2]), "toughness as it is now");
    }

    #[test]
    fn one_role_each() {
        let (mut g, v) = game(&[HAMMER, GOLEM, AURA, BOLT, BEAR], Zone::Graveyard);
        let f = also(
            CARD,
            &[C::DistinctRoles(&[C::Artifact, C::Enchantment, C::Instant])],
        );
        let ok = |g: &Game, it: &StackItem, x: ObjId| g.slot_ok(it, &f, Target::Object(x));
        assert_eq!(offered(&g, f), [GOLEM, AURA, BOLT, HAMMER]);
        // The Hammer is the artifact or the enchantment, whichever is still needed.
        let it = entry(&mut g, vec![f; 3], &[v[0]]);
        assert!(ok(&g, &it, v[1]) && ok(&g, &it, v[2]) && ok(&g, &it, v[3]));
        let it = entry(&mut g, vec![f; 3], &[v[0], v[1]]);
        assert!(!ok(&g, &it, v[2]) && ok(&g, &it, v[3]));
        // Resolving: the chosen ones are still legal.
        assert!(ok(&g, &it, v[0]) && ok(&g, &it, v[1]));
    }

    #[test]
    fn a_cast_triggers_amount_is_the_spells_mana_value_only_where_asked() {
        let (mut g, v) = game(&[LISTENER, RITE, BEAR, GOLEM], Zone::Battlefield);
        let mut spell = Game::casting(v[1], 0);
        spell.x = 2;
        for n in 0..2 {
            g.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(v[0], 0)
            });
        }
        g.w4c_p11_note_spell(0, &spell);
        let amounts: Vec<i32> = g.triggered.iter().map(|t| t.amount).collect();
        assert_eq!(amounts, [3, 0], "the trigger with another filter keeps its own");
        let it = g.triggered[0].clone();
        assert!(g.slot_ok(&it, &CAPPED, Target::Object(v[2])));
        assert!(!g.slot_ok(&it, &CAPPED, Target::Object(v[3])));
    }

    #[test]
    fn a_card_from_that_players_graveyard() {
        let mut g = four_seats();
        let theirs = also(CARD, &[C::GraveyardOf(0)]);
        let cards: Vec<ObjId> = (0..4).map(|p| g.add_card(p, BEAR, Zone::Graveyard)).collect();
        let mut it = entry(&mut g, vec![Filter::PLAYER, theirs], &[]);
        it.targets = vec![Chosen::Player(2)];
        let ok: Vec<bool> = cards
            .iter()
            .map(|&x| g.slot_ok(&it, &theirs, Target::Object(x)))
            .collect();
        assert_eq!(ok, [false, false, true, false]);
    }

    #[test]
    fn mana_value_against_its_controllers_graveyard() {
        let f = also(PERMANENT, &[C::ManaValueAtMostItsControllersGraveyard]);
        let mut g = four_seats();
        let (mine, theirs) = (
            g.add_card(0, BEAR, Zone::Battlefield),
            g.add_card(2, BEAR, Zone::Battlefield),
        );
        let ok = |g: &Game, x| g.target_ok(&f, 0, Target::Object(x));
        for _ in 0..2 {
            assert!(!ok(&g, theirs));
            g.add_card(2, BEAR, Zone::Graveyard);
        }
        assert!(ok(&g, theirs) && !ok(&g, mine));
        g.obj_mut(theirs).controller = 1; // stolen: seat 1's graveyard is empty
        assert!(!ok(&g, theirs));
    }

    #[test]
    fn a_player_its_source_dealt_combat_damage_to() {
        let mut g = four_seats();
        let hit = also(Filter::PLAYER, &[C::DealtCombatDamageBySource]);
        let bear = g.add_card(0, BEAR, Zone::Battlefield);
        g.w4c_p11_combat_hit(bear, 2);
        assert!(g.w4c_p11.hits.is_empty(), "no card in the game asks");
        let source = asking(&mut g, hit);
        g.w4c_p11_combat_hit(source, 2);
        g.w4c_p11_combat_hit(bear, 1);
        let it = Game::casting(source, 0);
        assert_eq!(seats_ok(&g, &it, hit), [false, false, true, false]);
        assert_eq!(seats_ok(&g, &it, Filter::PLAYER), [true; 4]);
        g.move_to(source, Zone::Graveyard); // sacrificed as a cost: still its ability
        assert_eq!(seats_ok(&g, &it, hit), [false, false, true, false]);
        g.move_to(source, Zone::Battlefield); // a new object
        assert_eq!(seats_ok(&g, &it, hit), [false; 4]);
        g.w4c_p11_combat_hit(source, 3);
        assert_eq!(seats_ok(&g, &it, hit), [false, false, false, true]);
        g.turn += 1;
        assert_eq!(seats_ok(&g, &it, hit), [false; 4], "this turn");
    }

    #[test]
    fn anything_dealt_damage_this_turn() {
        let mut g = four_seats();
        let hurt = also(Filter::ANY, &[C::DealtDamageThisTurn]);
        let bear = g.add_card(0, BEAR, Zone::Battlefield);
        g.deal_damage(bear, Target::Player(1), 1);
        assert!(g.w4c_p11.damaged.is_empty(), "no card in the game asks");
        let source = asking(&mut g, hurt);
        let golem = g.add_card(1, GOLEM, Zone::Battlefield);
        let walker = g.add_card(1, WALKER, Zone::Battlefield);
        g.obj_mut(walker).loyalty = 4;
        let it = Game::casting(source, 0);
        let ok = |g: &Game, x: ObjId| g.target_ok(&hurt, 0, Target::Object(x));
        assert!(!ok(&g, golem) && !ok(&g, walker));
        assert_eq!(seats_ok(&g, &it, hurt), [false; 4]);
        g.deal_damage(bear, Target::Object(golem), 1);
        g.deal_damage(bear, Target::Object(walker), 1);
        g.deal_damage(bear, Target::Player(2), 1);
        g.deal_damage(bear, Target::Player(3), 0); // no damage at all
        assert!(ok(&g, golem) && ok(&g, walker) && !ok(&g, bear));
        assert_eq!(seats_ok(&g, &it, hurt), [false, false, true, false]);
        assert_eq!(seats_ok(&g, &it, Filter::ANY), [true; 4]);
        g.obj_mut(golem).damage = 0; // healed: it was still dealt damage
        assert!(ok(&g, golem));
        g.move_to(golem, Zone::Exile);
        g.move_to(golem, Zone::Battlefield); // a new object
        assert!(!ok(&g, golem));
        g.turn += 1;
        assert!(!ok(&g, walker));
        assert_eq!(seats_ok(&g, &it, hurt), [false; 4]);
    }
}
