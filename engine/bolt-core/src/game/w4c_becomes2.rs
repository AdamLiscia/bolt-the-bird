//! Push 4 core, lane becomes2: a group, an enchanted permanent or a returned card with a new type,
//! color or base power and toughness.
//!
//! - [`W4cBecomes2Static`]: a permanent's static ability that begins to apply in the type layer
//!   (CR 613.1d). What starts there goes on in the later layers even if its source loses its
//!   abilities (CR 613.6), so none of these asks `Game::lost_abilities` about its source, as an
//!   ordinary `Static` does.
//! - [`W4cBecomes2Effect`]: resolved effects. What `TypeChange` can say is kept as one; the rest
//!   ([`Change`]: artifact, "loses all other creature types", an added color, haste, decayed) is
//!   kept here, for as long as the permanent stays (CR 611.2a, 400.7).
//!
//! **Timestamps** (CR 613.7). `Game::battlefield` only ever grows at its end, so of two permanents the
//! later in it has the later timestamp. A resolved change has none, so as one of this lane's sources
//! is first seen ([`Game::w4c_becomes2_tick`], each state-based check) the changes already on each
//! permanent are noted ([`Older`]); all others are later than it. An Aura or Equipment that moves
//! keeps its old place here (CR 613.7e would give it a new one).
//!
//! Everything is behind [`W4cBecomes2State::on`], set only by a card with one of these pieces.

use std::cell::Cell;

use super::*;

/// A permanent's static ability of this lane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBecomes2Static {
    /// "All lands are Islands in addition to their other types." (CR 305.7: they keep their own types
    /// and abilities, and have "{T}: Add {U}".)
    LandsAreIslands,
    /// "This creature has the power, toughness, and creature types of the last creature card exiled
    /// with it", its own printed type kept.
    LastExiledCreature,
    /// "Each creature you control but don't own gets +2/+2, has menace and deathtouch, and is a Pirate
    /// in addition to its other types."
    NotOwnedPirates,
    /// "Enchanted permanent is a Vehicle artifact with crew 5 and it loses all other card types."
    EnchantedIsVehicle,
    /// Slivers and nontoken creatures you control, creature spells you control and creature cards you
    /// own elsewhere are the source's chosen type as well.
    YoursAreChosenType,
}

/// A card's lane becomes2 piece (`ZonesExt::w4c_becomes2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBecomes2Ext {
    pub static_: Option<W4cBecomes2Static>,
    /// Some effect or trigger of the card is this lane's.
    pub on: bool,
    /// Its printed power or toughness has a `*`: the card itself defines it, in every zone (CR 208.2a).
    pub star: bool,
}

/// Lane becomes2's effects ([`Effect::LaneW4cBecomes2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBecomes2Effect {
    /// The base power and toughness of other creatures you control become the source's power and
    /// toughness as this resolves, until end of turn. The creatures are fixed then (CR 611.2c).
    OthersHaveSourceSize,
    /// Remembers what is on the battlefield, for `KickedForestsAwaken` to tell what was put there.
    MarkBattlefield,
    /// "If this spell was kicked, untap all Forests put onto the battlefield this way. They become 3/3
    /// green creatures with haste that are still lands."
    KickedForestsAwaken,
    /// Exile the permanent in this slot; it's exiled with the source.
    ExileWithSource(u8),
    /// Choose a creature card exiled with the source, for slot 0.
    ChooseExiledCreature,
    /// Put the card in slot 0 onto the battlefield under your control with a +1/+1 counter on it. It's a
    /// Borg artifact creature and loses all other creature types.
    AssimilateChosen,
    /// "For each player, choose a creature card in that player's graveyard": you choose, player
    /// `asked` in turn order from you, into that slot.
    ChooseInEachGraveyard { asked: u8 },
    /// Put the chosen cards onto the battlefield under your control as black Zombies in addition to
    /// their other colors and types, with decayed.
    ReturnChosenAsZombies,
}

/// What a resolved effect made of a permanent, beyond its `TypeChange`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Becomes {
    /// A Borg artifact creature with no other creature types, from when it entered.
    Borg,
    /// Black and a Zombie as well, with decayed, from when it entered.
    Zombie,
    /// Haste. `lost`: it had already lost its abilities.
    Haste { lost: bool },
}

#[derive(Clone, Debug)]
struct Change {
    id: ObjId,
    zcc: u32,
    what: Becomes,
    older: Older,
}

/// The resolved changes a permanent already had at some moment.
#[derive(Clone, Debug, Default)]
struct Older {
    /// The turn each of its type changes lasts for, in order.
    turns: Vec<u32>,
    /// Its until-end-of-turn creature form's.
    eot: Option<u32>,
}

/// One of this lane's sources, and what was older than it.
#[derive(Clone, Debug)]
struct Seen {
    src: ObjId,
    zcc: u32,
    older: Vec<(ObjId, u32, Older)>,
}

/// Lane becomes2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBecomes2State {
    /// Some object in the game has a lane becomes2 piece (never cleared).
    pub on: bool,
    seen: Vec<Seen>,
    changes: Vec<Change>,
    /// `MarkBattlefield`: how many permanents there were.
    mark: usize,
}

thread_local! {
    /// How deep `w4c_becomes2_subtype` is in itself: statics that ask for each other's subtypes.
    static DEPTH: Cell<u8> = const { Cell::new(0) };
}

/// One level of `DEPTH`.
struct Level;

impl Level {
    fn enter() -> Option<Level> {
        DEPTH.with(|d| {
            (d.get() < 6).then(|| {
                d.set(d.get() + 1);
                Level
            })
        })
    }
}

impl Drop for Level {
    fn drop(&mut self) {
        DEPTH.with(|d| d.set(d.get() - 1));
    }
}

/// Crew 5, as the enchanted permanent has it.
fn crew_five() -> &'static Activated {
    static CREW: std::sync::OnceLock<Activated> = std::sync::OnceLock::new();
    CREW.get_or_init(|| Activated {
        crew: 5,
        ability: Ability::new(vec![], vec![Effect::CrewedSelf]),
        ..Activated::default()
    })
}

impl Game {
    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn w4c_becomes2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_becomes2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.zones.w4c_becomes2.on || f.zones.w4c_becomes2.static_.is_some());
    }

    /// This lane's static abilities on the battlefield, with their places in it.
    fn w4c_becomes2_sources(&self) -> impl Iterator<Item = (usize, ObjId, W4cBecomes2Static)> + '_ {
        self.battlefield
            .iter()
            .enumerate()
            .filter_map(|(at, &x)| Some((at, x, self.def_of(x).zones.w4c_becomes2.static_?)))
    }

    fn w4c_becomes2_place(&self, id: ObjId) -> usize {
        self.battlefield.iter().position(|&x| x == id).unwrap_or(0)
    }

    /// The changes on `id` now, as a later effect will remember them.
    fn w4c_becomes2_older(&self, id: ObjId) -> Older {
        Older {
            turns: self.type_changes(id).map(|c| c.turn).collect(),
            eot: self.eot_creature(id).map(|e| e.0),
        }
    }

    /// Notes what is older than each of this lane's sources, forgets what has left, and takes an
    /// enchanted permanent that isn't a creature any more out of combat (CR 506.4).
    pub(super) fn w4c_becomes2_tick(&mut self) {
        let mut st = std::mem::take(&mut self.w4c_becomes2);
        let here = |g: &Game, x: ObjId, zcc: u32| g.obj(x).zone == Zone::Battlefield && g.obj(x).zcc == zcc;
        st.changes.retain(|c| here(self, c.id, c.zcc));
        st.seen.retain(|s| here(self, s.src, s.zcc));
        let new: Vec<ObjId> = self
            .w4c_becomes2_sources()
            .map(|(_, x, _)| x)
            .filter(|&x| !st.seen.iter().any(|s| s.src == x))
            .collect();
        for src in new {
            let older = self
                .battlefield
                .iter()
                .map(|&x| (x, self.obj(x).zcc, self.w4c_becomes2_older(x)))
                .filter(|(_, _, o)| !o.turns.is_empty() || o.eot.is_some())
                .collect();
            let zcc = self.obj(src).zcc;
            st.seen.push(Seen { src, zcc, older });
        }
        self.w4c_becomes2 = st;
        let hosts: Vec<ObjId> = self
            .w4c_becomes2_sources()
            .filter(|s| s.2 == W4cBecomes2Static::EnchantedIsVehicle)
            .filter_map(|(_, a, _)| self.obj(a).attached_to)
            .filter(|&(x, z)| here(self, x, z) && !self.types_of(x).creature)
            .map(|(x, _)| x)
            .collect();
        if let Some(c) = self.combat.as_mut() {
            c.attackers.retain(|a| !hosts.contains(a));
            // A blocker's own block stays noted, so that what it blocked stays blocked (CR 509.1h).
            let blocking = c.blocks.iter().map(|b| b.0).filter(|b| hosts.contains(b));
            let left: Vec<ObjId> = blocking.filter(|b| !c.w4c_becomes2_left.contains(b)).collect();
            c.w4c_becomes2_left.extend(left);
            c.blocks.retain(|b| !hosts.contains(&b.1));
            c.at_planeswalker.retain(|e| !hosts.contains(&e.0));
            c.attacked.retain(|e| !hosts.contains(&e.0));
            c.unblocked_damage.retain(|a| !hosts.contains(a));
        }
    }

    /// Whether `id` was removed from combat while it was blocking.
    pub(super) fn w4c_becomes2_left_combat(&self, id: ObjId) -> bool {
        let c = self.combat.as_ref();
        c.is_some_and(|c| c.w4c_becomes2_left.contains(&id))
    }

    /// `id` is crewed: whether a Vehicle Aura makes it a Vehicle, and so it only becomes a creature.
    /// Crewing says nothing about its size (CR 702.122a), which may be a count or an exiled card's.
    pub(super) fn w4c_becomes2_crews(&mut self, id: ObjId) -> bool {
        if self.obj(id).zone != Zone::Battlefield || self.w4c_becomes2_vehicle_aura(id).is_none() {
            return false;
        }
        let change = TypeChange {
            turn: self.turn,
            creature: true,
            ..TypeChange::default()
        };
        self.add_type_change(id, change);
        true
    }

    /// The definition of the card or spell `c` with the creature type a Rukarumel gives it; None if
    /// none does. For what reads a card's printed subtypes.
    pub(super) fn w4c_becomes2_def(&self, c: ObjId) -> Option<Box<CardDef>> {
        if !self.w4c_becomes2.on || self.obj(c).zone == Zone::Battlefield {
            return None;
        }
        let mut d: Option<Box<CardDef>> = None;
        for (_, x, k) in self.w4c_becomes2_sources() {
            let Some(s) = &self.obj(x).chosen_type else {
                continue;
            };
            if k == W4cBecomes2Static::YoursAreChosenType && self.w4c_becomes2_subtype(c, s) == Some(true) {
                let wide = d.get_or_insert_with(|| Box::new(self.def_of(c).clone()));
                if !wide.subtypes.contains(s) {
                    wide.subtypes.push(s.clone());
                }
            }
        }
        d
    }

    /// Whether one of `cards` other than `not` has type `s` from a Rukarumel.
    pub(super) fn w4c_becomes2_any(&self, cards: &[ObjId], not: ObjId, s: &str) -> bool {
        self.w4c_becomes2.on
            && cards
                .iter()
                .any(|&x| x != not && self.w4c_becomes2_subtype(x, s) == Some(true))
    }

    /// The power and toughness of the card `c`, which isn't on the battlefield: what it says itself in
    /// place of `*` is counted (CR 208.2a, 604.3), what it "gets" isn't. "You" is its owner.
    fn w4c_becomes2_defined_pt(&self, c: ObjId) -> (i32, i32) {
        let (mut power, mut toughness) = self.base_pt(c);
        let d = self.def_of(c);
        if !d.zones.w4c_becomes2.star {
            return (power, toughness);
        }
        let p = self.obj(c).owner;
        let mut n = 0; // both
        if self.grpd.on {
            n += self.grpd12_pt_bonus(c); // Tarmogoyf
        }
        if d.pt_opponents_graveyards {
            let theirs = self.opponents(p).map(|q| self.players[q].graveyard.len());
            n += theirs.sum::<usize>() as i32;
        }
        if d.pt_lands {
            n += self.w4c_becomes2_count(p, c, Scale::PerLandYouControl);
        }
        if d.pt_hand_size {
            n += self.players[p].hand.len() as i32;
        }
        if d.pt_half_highest_opponent_life {
            let most = self.opponents(p).map(|q| self.players[q].life).max();
            n += (most.unwrap_or(0).max(0) + 1) / 2;
        }
        if d.lp_q.pt_controller_life {
            n += self.players[p].life;
        }
        power += n + self.lpv_power_bonus(c); // Nighthawk Scavenger
        toughness += n;
        for s in &d.statics {
            if let (Scope::This, None, Some(scale)) = (s.scope, s.condition, s.scale) {
                let n = self.w4c_becomes2_count(p, c, scale);
                power += s.power * n;
                toughness += s.toughness * n;
            }
        }
        (power, toughness)
    }

    /// The counts the live cards with a `*` use, for `c`, a card of `p`'s.
    fn w4c_becomes2_count(&self, p: PlayerId, c: ObjId, scale: Scale) -> i32 {
        let mine = |f: &dyn Fn(ObjId) -> bool| self.permanents(p).filter(|&x| f(x)).count();
        let n = match scale {
            Scale::PerLandYouControl => mine(&|x| self.types_of(x).land),
            Scale::PerCreatureYouControl => mine(&|x| self.types_of(x).creature),
            Scale::PerArtifactYouControl => mine(&|x| self.types_of(x).artifact),
            Scale::PerYouControlSubtype(sub) => mine(&|x| self.has_subtype(x, sub)),
            Scale::PerColorAmongYourPermanents => {
                let has = |k: &usize| self.permanents(p).any(|x| self.colors_of(x)[*k]);
                (0..5).filter(has).count()
            }
            Scale::PerCardInAllHands => self.players.iter().map(|pl| pl.hand.len()).sum(),
            Scale::PerCardInAllGraveyards => self.players.iter().map(|pl| pl.graveyard.len()).sum(),
            Scale::PerCreatureCardInAllGraveyards => self.lpp_creature_cards_in_graveyards(),
            Scale::LpPaInstantSorceryInYourGraveyard => {
                let spell = |x: &&ObjId| self.def_of(**x).types.instant || self.def_of(**x).types.sorcery;
                self.players[p].graveyard.iter().filter(spell).count()
            }
            Scale::LpNCreatureCardsInAllGraveyards | Scale::LpNCrabsOozesHorrorsYouControl => {
                self.lpn_scale(scale, c)
            }
            _ => 0, // a number that can't be determined is 0 (CR 208.2a)
        };
        n as i32
    }

    /// Crewing makes a new creature form, later than every Aura on `id`.
    pub(super) fn w4c_becomes2_crewed(&mut self, id: ObjId) {
        for s in &mut self.w4c_becomes2.seen {
            for e in s.older.iter_mut().filter(|e| e.0 == id) {
                e.2.eot = None;
            }
        }
    }

    /// What was on `id` before `src` came.
    fn w4c_becomes2_before(&self, src: ObjId, id: ObjId) -> Option<&Older> {
        let zcc = self.obj(id).zcc;
        let seen = self.w4c_becomes2.seen.iter().find(|s| s.src == src)?;
        seen.older.iter().find(|e| e.0 == id && e.1 == zcc).map(|e| &e.2)
    }

    /// The type changes on `id` later than `older`.
    fn w4c_becomes2_later<'a>(
        &'a self,
        older: Option<&Older>,
        id: ObjId,
    ) -> impl Iterator<Item = &'a TypeChange> + 'a {
        let still = |t: &&u32| **t == self.turn || **t == u32::MAX;
        let n = older.map_or(0, |o| o.turns.iter().filter(still).count());
        self.type_changes(id).skip(n)
    }

    /// `id`'s until-end-of-turn creature form, if it's later than `older`.
    fn w4c_becomes2_later_form(&self, older: Option<&Older>, id: ObjId) -> Option<&'static str> {
        let e = self.eot_creature(id)?;
        (older.and_then(|o| o.eot) != Some(e.0)).then_some(e.3)
    }

    fn w4c_becomes2_change(&self, id: ObjId, what: Becomes) -> bool {
        let zcc = self.obj(id).zcc;
        let at = |c: &Change| c.id == id && c.zcc == zcc && c.what == what;
        self.w4c_becomes2.changes.iter().any(at)
    }

    /// The Aura or Equipment on `id` after place `after` for which `f` holds.
    fn w4c_becomes2_attached_later(&self, id: ObjId, after: usize, f: impl Fn(&CardDef) -> bool) -> bool {
        let zcc = self.obj(id).zcc;
        let later = self.battlefield.iter().skip(after + 1);
        later
            .copied()
            .filter(|&a| self.obj(a).attached_to == Some((id, zcc)))
            .any(|a| f(self.def_of(a)) && !self.lost_abilities(a))
    }

    /// The Aura that makes `id` a Vehicle, and its place: the latest one.
    fn w4c_becomes2_vehicle_aura(&self, id: ObjId) -> Option<(usize, ObjId)> {
        let host = Some((id, self.obj(id).zcc));
        self.w4c_becomes2_sources()
            .filter(|s| s.2 == W4cBecomes2Static::EnchantedIsVehicle && self.obj(s.1).attached_to == host)
            .last()
            .map(|(at, a, _)| (at, a))
    }

    /// Card types (layer 4), after `Game::types_of` has worked out all the others.
    pub(super) fn w4c_becomes2_types(&self, id: ObjId, mut t: Types) -> Types {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return t;
        }
        let sets_types =
            |d: &CardDef| d.enchanted_card_types_become.is_some() || d.statics.iter().any(|s| s.becomes_land);
        if self.w4c_becomes2_change(id, Becomes::Borg)
            && !self
                .type_changes(id)
                .any(|c| c.creature_form.is_some() || c.treasure_form)
            && !self.w4c_becomes2_attached_later(id, 0, sets_types)
        {
            t.artifact = true;
            t.creature = true;
        }
        let Some((at, aura)) = self.w4c_becomes2_vehicle_aura(id) else {
            return t;
        };
        let older = self.w4c_becomes2_before(aura, id);
        let set_later = |c: &TypeChange| c.creature_form.is_some() || c.treasure_form;
        if self.w4c_becomes2_later(older, id).any(set_later)
            || self.w4c_becomes2_attached_later(id, at, sets_types)
        {
            return t; // a later effect sets its card types
        }
        Types {
            artifact: true,
            creature: self.w4c_becomes2_later(older, id).any(|c| c.creature)
                || self.w4c_becomes2_later_form(older, id).is_some(),
            legendary: t.legendary,
            basic: t.basic,
            snow: t.snow,
            ..Types::default()
        }
    }

    /// Whether an effect later than `src` (at place `at`) leaves `id` only other creature types.
    fn w4c_becomes2_types_gone(&self, src: ObjId, at: usize, id: ObjId) -> bool {
        let older = self.w4c_becomes2_before(src, id);
        let sets = |c: &TypeChange| c.creature_form.is_some() || c.treasure_form;
        self.w4c_becomes2_later(older, id).any(sets)
            || self.w4c_becomes2_attached_later(id, at, |d| {
                d.enchanted_creature_type_becomes.is_some()
                    || d.zones.w4c_becomes2.static_ == Some(W4cBecomes2Static::EnchantedIsVehicle)
                    || d.statics
                        .iter()
                        .any(|s| s.becomes_land || (s.lose_abilities && s.base_pt.is_some()))
            })
            || (self.w4c_becomes2_change(id, Becomes::Borg) && self.w4c_becomes2_place(id) > at)
    }

    /// Whether `id` is an Island through this lane (CR 305.7).
    pub(super) fn w4c_becomes2_island(&self, id: ObjId) -> bool {
        if self.obj(id).zone != Zone::Battlefield || !self.types_of(id).land {
            return false;
        }
        let printed_land = self.def_of(id).types.land;
        self.w4c_becomes2_sources().any(|(at, _, s)| {
            // A later "nonbasic lands are Mountains", or "is a Forest land" on what is a land already,
            // leaves it only that type. (On another permanent this waits for it, CR 613.8.)
            let mooned =
                self.blood_mooned(id)
                    && self.battlefield.iter().skip(at + 1).any(|&x| {
                        self.def_of(x).nonbasic_lands_are_mountains && self.ability_loss(x).is_none()
                    });
            let is_land = |d: &CardDef| d.statics.iter().any(|s| s.becomes_land);
            s == W4cBecomes2Static::LandsAreIslands
                && !mooned
                && !(printed_land && self.w4c_becomes2_attached_later(id, at, is_land))
        })
    }

    /// Whether `id` has subtype `s`, where this lane has a say (None: as the engine has it).
    pub(super) fn w4c_becomes2_subtype(&self, id: ObjId, s: &str) -> Option<bool> {
        let _level = Level::enter()?;
        let creature_type = !NONCREATURE_SUBTYPES.contains(&s);
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            // Creature spells you control, and creature cards you own in the other zones.
            let whose = if o.zone == Zone::Stack {
                o.controller
            } else {
                o.owner
            };
            let chosen = creature_type
                && self.def_of(id).types.creature
                && self.w4c_becomes2_sources().any(|(_, x, k)| {
                    k == W4cBecomes2Static::YoursAreChosenType
                        && self.obj(x).controller == whose
                        && self.obj(x).chosen_type.as_deref() == Some(s)
                });
            return chosen.then_some(true);
        }
        if s == "Island" {
            return self.w4c_becomes2_island(id).then_some(true);
        }
        if creature_type && self.w4c_becomes2_adds(id, s) {
            return Some(true);
        }
        if let Some((at, aura)) = self.w4c_becomes2_vehicle_aura(id) {
            return self.w4c_becomes2_vehicle_subtype(id, s, at, aura);
        }
        if creature_type && self.w4c_becomes2_change(id, Becomes::Borg) {
            return self.w4c_becomes2_borg_subtype(id, s);
        }
        (s == "Zombie" && self.w4c_becomes2_change(id, Becomes::Zombie) && !self.w4c_becomes2_reset(id))
            .then_some(true)
    }

    /// Whether anything has set the creature types of `id` since it entered.
    fn w4c_becomes2_reset(&self, id: ObjId) -> bool {
        self.w4c_becomes2_types_gone(id, self.w4c_becomes2_place(id), id)
    }

    /// Whether one of this lane's statics gives `id` creature type `s` in addition to its others.
    fn w4c_becomes2_adds(&self, id: ObjId, s: &str) -> bool {
        let o = self.obj(id);
        self.w4c_becomes2_sources().any(|(at, x, k)| {
            let gives = match k {
                W4cBecomes2Static::LandsAreIslands | W4cBecomes2Static::EnchantedIsVehicle => false,
                W4cBecomes2Static::NotOwnedPirates => s == "Pirate" && self.w4c_becomes2_borrowed(x, id),
                W4cBecomes2Static::LastExiledCreature => {
                    x == id
                        && self
                            .w4c_becomes2_imprinted(id)
                            .is_some_and(|c| self.has_subtype(c, s))
                }
                W4cBecomes2Static::YoursAreChosenType => {
                    self.obj(x).controller == o.controller
                        && self.obj(x).chosen_type.as_deref() == Some(s)
                        && ((!self.is_token(id) && self.types_of(id).creature)
                            || (s != "Sliver" && self.has_subtype(id, "Sliver")))
                }
            };
            gives && !self.w4c_becomes2_types_gone(x, at, id)
        })
    }

    /// The subtypes of a permanent the Aura at place `at` makes a Vehicle: with its other card types it
    /// loses their subtypes (CR 205.1a), and being crewed doesn't bring its creature types back.
    fn w4c_becomes2_vehicle_subtype(&self, id: ObjId, s: &str, at: usize, aura: ObjId) -> Option<bool> {
        if s == "Vehicle" {
            return Some(true);
        }
        if self.w4c_becomes2_types_gone(aura, at, id) {
            return None; // a later effect sets them
        }
        let t = self.types_of(id);
        if LAND_TYPES.contains(&s) || NONBASIC_LAND_TYPES.contains(&s) {
            return if t.land { None } else { Some(false) };
        }
        if ["Aura", "Saga", "Shrine", "Curse", "Class"].contains(&s) {
            return if t.enchantment { None } else { Some(false) };
        }
        if NONCREATURE_SUBTYPES.contains(&s) {
            return None; // an artifact's own
        }
        let older = self.w4c_becomes2_before(aura, id);
        Some(
            self.w4c_becomes2_later(older, id)
                .any(|c| c.subtypes.contains(&s) || c.all_creature_types)
                || self.w4c_becomes2_later_form(older, id) == Some(s)
                || self.w4c_becomes2_given_later(id, s, at),
        )
    }

    /// The creature types of a creature that entered as a Borg and nothing else.
    fn w4c_becomes2_borg_subtype(&self, id: ObjId, s: &str) -> Option<bool> {
        if self.w4c_becomes2_reset(id) {
            return None; // a later effect sets them
        }
        Some(
            s == "Borg"
                || self
                    .type_changes(id)
                    .any(|c| c.subtypes.contains(&s) || c.all_creature_types)
                || self
                    .obj(id)
                    .eot_subtype
                    .is_some_and(|(t, sub)| t == self.turn && sub == s)
                || self.eot_creature(id).is_some_and(|e| e.3 == s)
                || self.lpb_equipped_subtype(id, s)
                || self.w4c_becomes2_given_later(id, s, self.w4c_becomes2_place(id)),
        )
    }

    /// Whether a static ability of a permanent after place `at` gives creature `id` type `s`.
    fn w4c_becomes2_given_later(&self, id: ObjId, s: &str, at: usize) -> bool {
        let later = || self.battlefield.iter().skip(at + 1).copied();
        (later().any(|x| self.def_of(x).your_creatures_every_creature_type) && self.maskwood_every_type(id))
            || (later().any(|x| self.def_of(x).statics.iter().any(|k| k.subtype == Some(s)))
                && self.statics_on_giving(id, Some(s)).next().is_some())
    }

    /// The creature types this lane may have given something now, for "shares a creature type".
    pub(super) fn w4c_becomes2_type_names(&self) -> Vec<String> {
        let mut v: Vec<String> = ["Pirate", "Zombie", "Borg"].map(String::from).to_vec();
        for (_, x, k) in self.w4c_becomes2_sources() {
            match k {
                W4cBecomes2Static::YoursAreChosenType => v.extend(self.obj(x).chosen_type.clone()),
                W4cBecomes2Static::LastExiledCreature => {
                    let card = self.w4c_becomes2_imprinted(x);
                    v.extend(card.into_iter().flat_map(|c| self.def_of(c).subtypes.clone()));
                }
                W4cBecomes2Static::LandsAreIslands
                | W4cBecomes2Static::NotOwnedPirates
                | W4cBecomes2Static::EnchantedIsVehicle => {}
            }
        }
        v.retain(|s| !NONCREATURE_SUBTYPES.contains(&s.as_str()));
        v
    }

    /// Whether `a` and `b` share a creature type at least one of them has from this lane.
    pub(super) fn w4c_becomes2_share(&self, a: ObjId, b: ObjId) -> bool {
        let names = self.w4c_becomes2_type_names();
        names
            .iter()
            .any(|s| self.has_subtype(a, s) && self.has_subtype(b, s))
    }

    /// Colors in addition to its own (layer 5), before any effect that sets them.
    pub(super) fn w4c_becomes2_colors(&self, id: ObjId, mut c: [bool; 5]) -> [bool; 5] {
        c[crate::Color::Black as usize] |= self.w4c_becomes2_change(id, Becomes::Zombie);
        c
    }

    /// The last creature card exiled with `id`, still in exile.
    fn w4c_becomes2_imprinted(&self, id: ObjId) -> Option<ObjId> {
        let zcc = self.obj(id).zcc;
        let cards = self.exiled_with.iter().rev();
        cards
            .filter(|e| e.0 == id && e.1 == zcc)
            .map(|&(_, _, c, z)| (c, z))
            .find(|&(c, z)| {
                self.obj(c).zone == Zone::Exile && self.obj(c).zcc == z && self.def_of(c).types.creature
            })
            .map(|e| e.0)
    }

    /// Base power and toughness (layer 7b) from the last creature card exiled with it.
    pub(super) fn w4c_becomes2_base_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let o = self.obj(id);
        let mine = self.def_of(id).zones.w4c_becomes2.static_ == Some(W4cBecomes2Static::LastExiledCreature);
        let card = self
            .w4c_becomes2_imprinted(id)
            .filter(|_| mine && o.zone == Zone::Battlefield)?;
        Some(self.w4c_becomes2_defined_pt(card))
    }

    /// A creature the controller of `src` controls but doesn't own.
    fn w4c_becomes2_borrowed(&self, src: ObjId, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && o.controller == self.obj(src).controller
            && o.owner != o.controller
            && self.types_of(id).creature
    }

    fn w4c_becomes2_pirate_sources(&self, id: ObjId) -> impl Iterator<Item = (usize, ObjId)> + '_ {
        self.w4c_becomes2_sources()
            .filter(move |&(_, x, k)| {
                k == W4cBecomes2Static::NotOwnedPirates && self.w4c_becomes2_borrowed(x, id)
            })
            .map(|(at, x, _)| (at, x))
    }

    /// +2/+2 for each of them (layer 7c).
    pub(super) fn w4c_becomes2_bonus(&self, id: ObjId) -> i32 {
        2 * self.w4c_becomes2_pirate_sources(id).count() as i32
    }

    /// Whether `id` has lost the abilities effects gave it: Blood Moon takes only a land's own
    /// (CR 305.7).
    fn w4c_becomes2_lost(&self, id: ObjId) -> bool {
        self.ability_loss(id).is_some()
            || self.toxic_land(id)
            || self.type_changes(id).any(|c| c.lose_abilities)
            || self.lpc_dressed_down(id)
            || (self.grpc.on && self.grpc11_tidebound(id))
    }

    /// Whether what `src` (at place `at`) gave `id` is lost to an effect later than it.
    fn w4c_becomes2_lost_since(&self, src: ObjId, at: usize, id: ObjId) -> bool {
        let older = self.w4c_becomes2_before(src, id);
        self.w4c_becomes2_lost(id)
            && (self.w4c_becomes2_later(older, id).any(|c| c.lose_abilities)
                || self.lpc_dressed_down(id)
                || (self.grpc.on && self.grpc11_tidebound(id))
                || self.w4c_becomes2_attached_later(id, at, |d| d.statics.iter().any(|s| s.lose_abilities)))
    }

    /// Keywords (layer 6).
    pub(super) fn w4c_becomes2_keywords(&self, id: ObjId, mut k: Keywords) -> Keywords {
        if self.obj(id).zone != Zone::Battlefield {
            return k;
        }
        if self
            .w4c_becomes2_pirate_sources(id)
            .any(|(at, x)| !self.w4c_becomes2_lost_since(x, at, id))
        {
            k = k.with(Keywords::MENACE).with(Keywords::DEATHTOUCH);
        }
        let zcc = self.obj(id).zcc;
        let haste = self.w4c_becomes2.changes.iter().any(|c| {
            let Becomes::Haste { lost } = c.what else {
                return false;
            };
            let since = || {
                self.w4c_becomes2_later(Some(&c.older), id)
                    .any(|t| t.lose_abilities)
            };
            c.id == id && c.zcc == zcc && (!self.w4c_becomes2_lost(id) || (lost && !since()))
        });
        if haste {
            k = k.with(Keywords::HASTE);
        }
        k
    }

    /// Decayed (CR 702.147), gained as it entered: not a counter, so `Object::decayed` isn't used.
    pub(super) fn w4c_becomes2_decayed(&self, id: ObjId) -> bool {
        self.w4c_becomes2_change(id, Becomes::Zombie) && !self.w4c_becomes2_lost(id)
    }

    /// Crew 5, if `id` has it now.
    pub(super) fn w4c_becomes2_crew(&self, id: ObjId) -> Option<&'static Activated> {
        (self.w4c_becomes2.on
            && self.obj(id).zone == Zone::Battlefield
            && self.w4c_becomes2_vehicle_aura(id).is_some())
        .then(crew_five)
    }

    /// `activated_of`'s ability `n` of `id`, past every other: crew 5, or what it was as it was
    /// activated (the Aura may be gone since, CR 113.7a).
    pub(super) fn w4c_becomes2_crew_of(&self, id: ObjId, n: usize) -> Option<&Activated> {
        let first = self.def_of(id).activated.len()
            + self.kept_activated(id).count()
            + self.borrowed_activated(id).count()
            + usize::from(self.granted_fight_of(id).is_some())
            + usize::from(self.soulbond_granted_of(id).is_some())
            + self.lpdk_granted_foretell_of(id).into_iter().count()
            + self.w3ce_granted_of(id).into_iter().count()
            + self.w3cf_granted_encores(id).len();
        if n == first {
            if let Some(a) = self.w4c_becomes2_crew(id) {
                return Some(a);
            }
        }
        let mut was = self.activated_snapshots.iter().rev();
        was.find(|e| e.0 == id && e.1 == n && n >= self.def_of(id).activated.len() && e.2 == *crew_five())
            .map(|e| &e.2)
    }

    /// `p` cast `card`: "whenever you cast a noncreature spell you don't own".
    pub(super) fn w4c_becomes2_spell_cast(&mut self, p: PlayerId, card: ObjId, noncreature: bool) {
        if !noncreature || self.obj(card).owner == p {
            return;
        }
        for id in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(id) {
                continue;
            }
            for n in 0..self.def_of(id).triggers.len() {
                if self.def_of(id).triggers[n].when == When::W4cBecomes2CastNotOwned {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        ..Game::casting(id, p)
                    });
                }
            }
        }
    }

    /// Mana of a land that's an Island through this lane: {U} beside its own (CR 305.6).
    pub(super) fn w4c_becomes2_mana(&self, id: ObjId, m: Option<ManaSource>) -> Option<ManaSource> {
        if !self.w4c_becomes2_island(id) {
            return m;
        }
        let mut m = m.unwrap_or_default();
        m.colors[crate::Color::Blue as usize] = true;
        Some(m)
    }

    /// The {U} isn't part of an ability that makes `n` mana at once (as a granted Forest's {G}).
    pub(super) fn w4c_becomes2_mana_of(&self, id: ObjId, mut m: ManaSource, n: usize) -> ManaSource {
        let blue = crate::Color::Blue as usize;
        let own = self.def_of(id).mana.is_some_and(|o| o.colors[blue]);
        if n > 1 && !own && self.w4c_becomes2_island(id) {
            m.colors[blue] = false;
        }
        m
    }

    /// Fills slot `at` of the resolving entry.
    fn w4c_becomes2_set_slot(&mut self, at: u8, t: Option<Chosen>) {
        let Some(r) = self.resolving.as_mut() else {
            return;
        };
        let (at, none) = (at as usize, Chosen::Object(r.item.source, u32::MAX));
        if r.item.targets.len() <= at {
            r.item.targets.resize(at + 1, none);
        }
        if r.legal.len() < r.item.targets.len() {
            r.legal.resize(r.item.targets.len(), false);
        }
        r.legal[at] = t.is_some();
        r.item.targets[at] = t.unwrap_or(none);
    }

    /// `p` chooses one of `cards` for slot `at` (lane G's question); with only one nobody is asked.
    fn w4c_becomes2_choose(&mut self, p: PlayerId, cards: Vec<ObjId>, at: u8) {
        let from: Vec<Chosen> = cards
            .into_iter()
            .map(|c| Chosen::Object(c, self.obj(c).zcc))
            .collect();
        if from.len() < 2 {
            return self.w4c_becomes2_set_slot(at, from.first().copied());
        }
        self.w4c_becomes2_set_slot(at, None);
        let optional = false;
        self.ask(
            p,
            Decision::LaneW3cG(w3c_g::W3cGAsk::PickFor { from, at, optional }),
        );
    }

    /// Puts `c` onto the battlefield under `p`'s control as `what`: it's that as it enters
    /// (CR 611.2e). False if it didn't.
    fn w4c_becomes2_enter_as(&mut self, c: ObjId, p: PlayerId, what: Becomes) -> bool {
        let zcc = self.obj(c).zcc + 1; // what it will be on the battlefield (CR 400.7)
        let older = Older::default();
        self.w4c_becomes2.changes.push(Change {
            id: c,
            zcc,
            what,
            older,
        });
        self.move_to_under(c, p);
        let there = self.obj(c).zone == Zone::Battlefield;
        let now = self.obj(c).zcc;
        self.w4c_becomes2.changes.retain_mut(|e| {
            if e.id == c && e.zcc == zcc {
                e.zcc = now;
                return there;
            }
            true
        });
        there
    }

    pub(super) fn w4c_becomes2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cBecomes2Effect) {
        let (src, p) = (item.source, item.controller);
        let src_zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match e {
            W4cBecomes2Effect::OthersHaveSourceSize => {
                let here = self.obj(src).zone == Zone::Battlefield && self.still_same_source(item);
                let pt = if here {
                    (self.power(src), self.toughness(src))
                } else {
                    (self.obj(src).last_power, self.obj(src).last_toughness) // CR 608.2h
                };
                let turn = self.turn;
                for c in self.creatures(p).collect::<Vec<_>>() {
                    if c != src || !here {
                        let base_pt = Some(pt);
                        self.add_type_change(
                            c,
                            TypeChange {
                                turn,
                                base_pt,
                                ..TypeChange::default()
                            },
                        );
                    }
                }
            }
            W4cBecomes2Effect::MarkBattlefield => self.w4c_becomes2.mark = self.battlefield.len(),
            W4cBecomes2Effect::KickedForestsAwaken => {
                if !item.kicked {
                    return;
                }
                let new = self.battlefield.iter().skip(self.w4c_becomes2.mark).copied();
                let forests: Vec<ObjId> = new
                    .filter(|&x| self.types_of(x).land && self.has_subtype(x, "Forest"))
                    .collect();
                for x in forests {
                    self.untap_by_effect(x);
                    let lost = self.w4c_becomes2_lost(x);
                    let older = self.w4c_becomes2_older(x);
                    let green = TypeChange {
                        turn: u32::MAX,
                        creature: true,
                        colors: Some([false, false, false, false, true]),
                        base_pt: Some((3, 3)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(x, green);
                    let (zcc, what) = (self.obj(x).zcc, Becomes::Haste { lost });
                    self.w4c_becomes2.changes.push(Change {
                        id: x,
                        zcc,
                        what,
                        older,
                    });
                }
            }
            W4cBecomes2Effect::ExileWithSource(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let zcc = self.obj(c).zcc;
                    self.exiled_with.push((src, src_zcc, c, zcc));
                }
            }
            W4cBecomes2Effect::ChooseExiledCreature => {
                let cards = self.exiled_with.iter().filter(|e| e.0 == src && e.1 == src_zcc);
                let cards: Vec<ObjId> = cards
                    .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
                    .map(|e| e.2)
                    .filter(|&c| self.def_of(c).types.creature)
                    .collect();
                self.w4c_becomes2_choose(p, cards, 0);
            }
            W4cBecomes2Effect::AssimilateChosen => {
                if let Some(c) = Game::slot_object(item, legal, 0) {
                    if self.w4c_becomes2_enter_as(c, p, Becomes::Borg) {
                        self.add_counters(c, 1);
                    }
                }
            }
            W4cBecomes2Effect::ChooseInEachGraveyard { asked } => {
                let seats: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
                let Some(&q) = seats.get(asked as usize) else {
                    return;
                };
                if let Some(r) = self.resolving.as_mut() {
                    let next = W4cBecomes2Effect::ChooseInEachGraveyard { asked: asked + 1 };
                    r.remaining.push_front(Effect::LaneW4cBecomes2(next));
                }
                let mut cards = self.players[q].graveyard.clone();
                cards.retain(|&c| self.def_of(c).types.creature);
                self.w4c_becomes2_choose(p, cards, asked);
            }
            W4cBecomes2Effect::ReturnChosenAsZombies => {
                let chosen: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                for &c in &chosen {
                    self.w4c_becomes2_enter_as(c, p, Becomes::Zombie);
                }
                self.entered_together(&chosen);
            }
        }
    }
}
