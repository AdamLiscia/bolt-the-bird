//! Push 4 core, lanes freecast and freecast2: which half or face a card may be cast as when an effect lets
//! it be cast, without paying its mana cost or for it.
//!
//! A free-cast window (`Game::free_casts`) and a lasting free permission (`Object::cast_free` with
//! `playable`) used to offer a card's front only. An effect now says what it lets be cast with
//! [`Game::w4fc_allow`], and the player is offered every way that fits it:
//!
//! - an Adventure or an Omen (CR 716.3a, 721.3a), and a split card's right half or a Room's right
//!   door (CR 709.3a), as `Action::CastOmen`, the action used from hand; an aftermath half only from
//!   a graveyard;
//! - the nonland back face of a modal double-faced card (CR 712.8b), as `Action::CastModal(card, 1)`,
//!   and its land back as `Action::PlayLand` where the effect says "play". A transforming card is cast
//!   front face up (CR 712.8).
//!
//! Only the half or face being cast is checked against the effect's limits (CR 712.8c, 716.3a):
//!
//! - "a *spell* with mana value 3 or less": `FreeLimit::new(3, W3cECards::Any)`, and the cards to
//!   offer are picked with [`Game::w4fc_any`];
//! - "that *card*", "target instant *card*": the effect looks at the card itself first (outside the
//!   stack it has its normal characteristics only), then `FreeLimit::ANY`.
//!
//! An effect that says nothing offers the front only. So does a card exiled on an adventure: "It can't
//! be cast as an Adventure this way" (CR 716.3d).
//!
//! A permission to cast for its cost (an exiled card you may play this turn, a cast window that is paid
//! for) is said the same way; `Object::cast_free` tells whether it's free.

use super::w3c_e::W3cECards;
use super::*;

/// What an effect that casts without paying lets be cast.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeLimit {
    /// The greatest mana value of the resulting spell.
    pub max_mv: u32,
    /// What the resulting spell has to be.
    pub what: W3cECards,
    /// Only a spell of this color ("red spells").
    pub color: Option<usize>,
}

impl FreeLimit {
    /// The card in any of its ways.
    pub const ANY: FreeLimit = FreeLimit::new(u32::MAX, W3cECards::Any);

    pub const fn new(max_mv: u32, what: W3cECards) -> FreeLimit {
        FreeLimit {
            max_mv,
            what,
            color: None,
        }
    }

    /// "[These] spells", of any mana value. What says something about the card in its zone (milled this
    /// turn, a cycling ability) isn't about the spell.
    pub fn spells(what: W3cECards) -> FreeLimit {
        let what = match what {
            W3cECards::Cycling | W3cECards::MilledThisTurn => W3cECards::Any,
            W3cECards::CreatureNotFromBattlefieldThisTurn => W3cECards::Creature,
            what => what,
        };
        FreeLimit::new(u32::MAX, what)
    }
}

/// A way to cast a card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FreeFace {
    Front,
    /// The card's `omen`: an Omen, an Adventure, a right half or a right door.
    Half,
    /// The nonland back of a modal double-faced card.
    Back,
}

#[derive(Clone, Debug, Default)]
pub struct W4fcState {
    /// What each card (with its zone-change count) may be cast as, and whether its front was within
    /// that when the effect said so. The front isn't measured again: in a bot's search a hidden card may
    /// have become another (`Game::determinize`), and which of those the search casts is its business.
    limits: Vec<(ObjId, u32, FreeLimit, bool)>,
    /// Cards (with their zone-change count) whose back face is free, though their front isn't: "you may
    /// cast Equipment spells this way without paying" (Nahiri, Forged in Fury).
    free_backs: Vec<(ObjId, u32)>,
    /// While a card (with its zone-change count) cast with a permission waits for its half or face to be
    /// chosen (game/w4c_bugs45.rs): whether its front, half and back can be cast now, timing included.
    faces: Option<(ObjId, u32, [bool; 3])>,
    /// The cards lane E exiled last were exiled until one fit (`W3cEEffect::ExileUntil`): the
    /// "that card" of the cast that follows.
    pub(super) that_card: bool,
}

impl Game {
    /// `cards`, where they are now, may be cast as anything within `limit`. To be called wherever
    /// `cast_free` or `playable` is set, or a cast window opened.
    pub(super) fn w4fc_allow(&mut self, cards: &[ObjId], limit: FreeLimit) {
        let mut limits = std::mem::take(&mut self.w4fc.limits);
        limits.retain(|e| self.obj(e.0).zcc == e.1 && !cards.contains(&e.0));
        limits.extend(cards.iter().map(|&c| {
            let front = limit == FreeLimit::ANY || self.w4fc_fits(c, FreeFace::Front, limit);
            (c, self.obj(c).zcc, limit, front)
        }));
        self.w4fc.limits = limits;
    }

    /// `card`, exiled to be played for its cost, costs nothing as a spell that's one of `what`.
    pub(super) fn w4fc_free_if(&mut self, card: ObjId, what: W3cECards) {
        let limit = FreeLimit::spells(what);
        if self.w4fc_fits(card, FreeFace::Front, limit) {
            self.obj_mut(card).cast_free = true;
        } else if self.w4fc_fits(card, FreeFace::Back, limit) {
            let mut v = std::mem::take(&mut self.w4fc.free_backs);
            v.retain(|&(c, zcc)| self.obj(c).zcc == zcc);
            v.push((card, self.obj(card).zcc));
            self.w4fc.free_backs = v;
        }
    }

    /// `c` is about to be cast as its back face.
    pub(super) fn w4fc_turn_to_back(&mut self, c: ObjId) {
        let free = self.w4fc.free_backs.contains(&(c, self.obj(c).zcc));
        let o = self.obj_mut(c);
        o.transformed = true; // CR 712.8b: before it's put onto the stack
        o.cast_free |= free;
    }

    /// `card`'s cast window offers only these of its front, half and back.
    pub(super) fn w4fc_only(&mut self, card: ObjId, faces: [bool; 3]) {
        self.w4fc.faces = Some((card, self.obj(card).zcc, faces));
    }

    /// Whether `c` has a half or a back face within `limit`.
    pub(super) fn w4fc_two_ways(&self, c: ObjId, limit: FreeLimit) -> bool {
        self.w4fc_fits(c, FreeFace::Half, limit) || self.w4fc_fits(c, FreeFace::Back, limit)
    }

    /// Whether an effect said what `c` may be cast as.
    pub(super) fn w4fc_said(&self, c: ObjId) -> bool {
        self.w4fc_limit(c).is_some()
    }

    /// The free-cast window over `cards` closed. Whether it only asked for the half or face of a spell
    /// cast from priority.
    pub(super) fn w4fc_closed(&mut self, cards: &[ObjId]) -> bool {
        self.w4fc.limits.retain(|e| !cards.contains(&e.0));
        self.w4fc.faces.take().is_some()
    }

    /// The colors of `c` cast as `face`: a half's are those of its mana cost (CR 202.2, 709.3b, 716.3b).
    pub(super) fn w4fc_colors(&self, c: ObjId, face: FreeFace) -> [bool; 5] {
        let d = self.def_of(c);
        let colors = match face {
            FreeFace::Front => d.subsystems.left_cost.as_ref().map(w3c_d::w3cd_cost_colors),
            FreeFace::Half => d.omen.as_ref().map(|o| w3c_d::w3cd_cost_colors(&o.cost)),
            FreeFace::Back => self.defs[self.obj(c).def].back.as_ref().map(|b| b.colors),
        };
        colors.unwrap_or_else(|| self.colors_of(c))
    }

    /// Whether some way of casting `c` from where it is fits `limit`.
    pub(super) fn w4fc_any(&self, c: ObjId, limit: FreeLimit) -> bool {
        [FreeFace::Front, FreeFace::Half, FreeFace::Back]
            .into_iter()
            .any(|f| self.w4fc_fits(c, f, limit))
    }

    /// What `c` may be cast as, and whether its front may; `None` if no effect said.
    fn w4fc_limit(&self, c: ObjId) -> Option<(FreeLimit, bool)> {
        let o = self.obj(c);
        if o.plotted.is_some_and(|(_, zcc)| zcc == o.zcc) {
            return Some((FreeLimit::ANY, true)); // CR 702.170d: "that card"
        }
        if o.playable.is_some_and(|(_, until)| until < self.turn) && !self.free_casts.contains(&c) {
            return None; // it has ended, though the card is still there
        }
        let held = self.w4fc.limits.iter().find(|e| e.0 == c && e.1 == o.zcc);
        let Some((limit, front)) = held.map(|e| (e.2, e.3)) else {
            // Forgotten Cellar: "you may cast spells from your graveyard this turn".
            let cellar = self.turn > 0 && self.cellar_turn[o.owner] == self.turn;
            return (cellar && o.zone == Zone::Graveyard).then_some((FreeLimit::ANY, true));
        };
        // Maralen, Fae Ascendant counts as the spell is cast (game/lp_pa.rs).
        Some(match self.lppa_maralen_cap(c) {
            Some(max_mv) => {
                let limit = FreeLimit { max_mv, ..limit };
                (limit, self.w4fc_fits(c, FreeFace::Front, limit))
            }
            None => (limit, front),
        })
    }

    /// Whether `c` may be cast as `face`, by what the effect said. The front of a
    /// card no effect spoke about is always fine.
    pub(super) fn w4fc_ok(&self, c: ObjId, face: FreeFace) -> bool {
        let only = self.w4fc.faces.filter(|e| e.0 == c && e.1 == self.obj(c).zcc);
        if only.is_some_and(|(_, _, ok)| !ok[face as usize]) {
            return false;
        }
        let said = self.w4fc_limit(c);
        if said.is_none() && self.obj(c).zone == Zone::Library && !self.free_casts.contains(&c) {
            return self.w4b45_top_faces(c)[face as usize]; // the top card, by a static ability
        }
        match said {
            Some((_, front)) if face == FreeFace::Front => front,
            Some((limit, _)) => self.w4fc_fits(c, face, limit),
            None => face == FreeFace::Front,
        }
    }

    pub(super) fn w4fc_fits(&self, c: ObjId, face: FreeFace, limit: FreeLimit) -> bool {
        let d = self.def_of(c);
        if limit.color.is_some_and(|k| !self.w4fc_colors(c, face)[k]) {
            return false;
        }
        match face {
            FreeFace::Front => {
                let cost = d.subsystems.left_cost.unwrap_or(d.cost); // a split card's left half
                !d.types.land && cost.mana_value() <= limit.max_mv && self.w3ce_matches(limit.what, c)
            }
            FreeFace::Half => {
                let Some(o) = d.omen.as_ref().filter(|_| !d.prepare.card) else {
                    return false; // a prepare spell is cast only as a copy (game/prepare.rs)
                };
                if d.aftermath && self.obj(c).zone != Zone::Graveyard {
                    return false; // CR 702.127a
                }
                let types = if d.zones.room {
                    d.types
                } else {
                    Types {
                        instant: o.instant,
                        sorcery: !o.instant,
                        ..Types::default()
                    }
                };
                o.cost.mana_value() <= limit.max_mv && w4fc_is(limit.what, types, &[])
            }
            FreeFace::Back => {
                let d = &self.defs[self.obj(c).def];
                let Some(b) = d.back.as_ref() else {
                    return false;
                };
                // The fronts and backs `back_face_castable` knows (game/zones.rs).
                d.modal_back
                    && d.modes.is_empty()
                    && !self.obj(c).transformed
                    && !b.types.land
                    && (b.types.is_permanent() || b.spell.is_some())
                    && !b.aura
                    && b.cost.mana_value() <= limit.max_mv
                    && w4fc_is(limit.what, b.types, &b.subtypes)
            }
        }
    }

    /// The other ways to cast `c`, a card of `p`'s open free-cast window in a zone it reaches.
    pub(super) fn w4fc_window_actions(&self, p: PlayerId, c: ObjId, v: &mut Vec<Action>) {
        if self.w4fc_limit(c).is_none() {
            return;
        }
        let zone = self.obj(c).zone;
        let d = self.def_of(c);
        // "Play" (Evercoat Ursine): a modal card's land back, as its land front would be.
        if self.free_casts_lands
            && zone == Zone::Exile
            && d.modal_back
            && !d.types.land
            && d.back.as_ref().is_some_and(|b| b.types.land)
            && p == self.active
            && self.land_play_left(p)
        {
            v.push(Action::PlayLand(c));
        }
        if self.cast_zone_blocked(p, zone) {
            return;
        }
        if self.w4fc_ok(c, FreeFace::Half)
            && !self.lppd_jailer_blocks_noncreature(c)
            && !self.lppd_prelate_forbids(c, 0) // `cast_now` asks the same
            && d.omen.as_ref().is_some_and(|o| self.trigger_can_target(&Game::casting(c, p), &o.spell))
            && self.mode_affordable(p, c, self.w4fc_half_mode(c))
        {
            v.push(Action::CastOmen(c));
        }
        if self.w4fc_ok(c, FreeFace::Back) && self.w4fc_back_castable(p, c) {
            v.push(Action::CastModal(c, 1));
        }
    }

    /// Casting `c` as its half: in a miracle window, for the miracle cost.
    pub(super) fn w4fc_half_mode(&self, c: ObjId) -> CastMode {
        CastMode {
            mode: Some(OMEN_MODE),
            alt: self.lpns.miracle_casts.contains(&c) && self.obj(c).zone == Zone::Hand,
            ..CastMode::default()
        }
    }

    /// Whether `p` could cast the back face of `c` from where it is, its timing aside: its targets and
    /// what it costs `p` there, if anything.
    pub(super) fn w4fc_back_castable(&self, p: PlayerId, c: ObjId) -> bool {
        let mut h = self.clone();
        h.w4fc_turn_to_back(c); // only that face is evaluated (CR 712.8c)
        let plain = |a: &Action| matches!(*a, Action::Cast(_) | Action::CastX(_, 0));
        !h.legendary_sorcery_blocked(p, c)
            && !h.creature_walker_spell_locked(c)
            && !h.lppd_jailer_blocks_cast(c)
            && !h.lppd_prelate_forbids(c, 0)
            && h.cast_modes(p, c, false)
                .into_iter()
                .any(|(a, mode)| plain(&a) && h.mode_can_target(p, c, mode) && h.mode_affordable(p, c, mode))
    }

    /// Whether something lets `p` cast the back face of `c`, a card in hand, without paying its mana
    /// cost: Omniscience, Tamiyo's emblem, or Dracogenesis for a Dragon (as `spell_cost` has it).
    pub(super) fn w4fc_back_free_from_hand(&self, p: PlayerId, c: ObjId) -> bool {
        let subtypes = self.defs[self.obj(c).def].back.as_ref().map(|b| &b.subtypes);
        self.obj(c).zone == Zone::Hand
            && (self.lppa.cast_from_hand_free[p]
                || self.permanents(p).any(|x| {
                    let d = self.def_of(x);
                    d.free_from_hand
                        || d.free_subtype_spells
                            .is_some_and(|s| subtypes.is_some_and(|v| v.iter().any(|t| t == s)))
                }))
    }
}

/// Whether a half or a back face with these types and subtypes is one of `what`.
fn w4fc_is(what: W3cECards, t: Types, subtypes: &[String]) -> bool {
    let sub = |s: &str| subtypes.iter().any(|x| x == s);
    match what {
        W3cECards::Any => true,
        W3cECards::Creature => t.creature,
        W3cECards::Noncreature => !t.creature,
        W3cECards::Artifact => t.artifact,
        W3cECards::Enchantment => t.enchantment,
        W3cECards::Land => t.land,
        W3cECards::Permanent => t.is_permanent(),
        W3cECards::Planeswalker => t.planeswalker,
        W3cECards::Instant => t.instant,
        W3cECards::InstantOrSorcery => t.instant || t.sorcery,
        W3cECards::CreatureInstantSorceryOrPlaneswalker => {
            t.creature || t.instant || t.sorcery || t.planeswalker
        }
        W3cECards::Subtype(s) => sub(s),
        W3cECards::SubtypesAny(v) => v.iter().any(|s| sub(s)),
        W3cECards::CreatureOfSubtypes(v) => t.creature && v.iter().any(|s| sub(s)),
        W3cECards::SubtypeOrNoncreature(s) => !t.creature || sub(s),
        W3cECards::ArtifactCreature => t.artifact && t.creature,
        W3cECards::VehicleOrArtifactCreature => (t.artifact && t.creature) || sub("Vehicle"),
        W3cECards::HistoricPermanent => t.is_permanent() && (t.artifact || t.legendary || sub("Saga")),
        W3cECards::W4zc2(k) => w4c_zonecast2::w4zc2_is(k, t, subtypes), // lane zonecast2
        // About the card, not a spell; no effect that casts without paying says these.
        W3cECards::CreatureArtifactOrMvAtMost(_)
        | W3cECards::Cycling
        | W3cECards::CreatureNotFromBattlefieldThisTurn
        | W3cECards::MilledThisTurn => false,
    }
}
