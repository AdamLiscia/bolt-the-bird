//! Push 4 core, lane bugs45: a card's other half (Adventure, Omen, split, Room) and its modal back face, cast
//! with a permission for a graveyard: Yawgmoth's Will, Kess, Muldrotha, Karador, Serra Paragon, Rivaz, The
//! Tomb of Aclazotz.
//!
//! They keep their one action (`Action::CastFromGraveyardAs`). A card that could be cast as more than its
//! front then asks which, in a cast window over it (`Pending::FreeCast`), as lane E's ways do: the player
//! chooses before the spell is put onto the stack (CR 712.8b, 716.3a, 721.3a, 709.3a). What fits is
//! `FreeLimit`'s to say (game/w4c_freecast.rs), measured for the half or face being cast.
//!
//! And the top card of a library, where each static ability (Mystic Forge, Glarb ...) is asked about the half
//! or face being cast, and foretold cards, whose foretell cost pays for any of them (CR 702.143a).
//!
//! Not here: Underworld Breach's escape and Dawnhand Dissident, fronts only.
use super::w3c_e::{W3cECards, W3cEWay};
use super::*;

/// What the permission with this number (`Action::CastFromGraveyardAs`) lets be cast.
fn limit_of(tag: u8) -> Option<FreeLimit> {
    let any_mv = |what| Some(FreeLimit::new(u32::MAX, what));
    match tag {
        // Muldrotha: one permanent spell of each type (`Game::has_type`).
        0 => any_mv(W3cECards::Artifact),
        1 => any_mv(W3cECards::Creature),
        2 => any_mv(W3cECards::Enchantment),
        4 => any_mv(W3cECards::Planeswalker),
        KARADOR_CAST | TOMB_CAST => any_mv(W3cECards::Creature),
        YAWGMOTH_CAST => Some(FreeLimit::ANY),
        KESS_CAST => any_mv(W3cECards::InstantOrSorcery),
        RIVAZ_CAST => any_mv(W3cECards::CreatureOfSubtypes(&["Dragon"])),
        PARAGON_CAST => Some(FreeLimit::new(3, W3cECards::Permanent)),
        _ => None,
    }
}

impl Game {
    /// The permissions for their graveyard `p` has now.
    fn w4b45_permissions(&self, p: PlayerId) -> Vec<u8> {
        let mut tags = Vec::new();
        if p == self.active {
            if self.permanents(p).any(|x| self.def_of(x).graveyard_permanents) {
                let used = &self.graveyard_types_used[p];
                tags.extend([0u8, 1, 2, 4].into_iter().filter(|&t| !used[t as usize]));
            }
            let karador = |x: ObjId| {
                self.def_of(x).mana_ext.creature_from_graveyard_once_each_turn && !self.lost_abilities(x)
            };
            if self.karador_turn[p] != self.turn && self.permanents(p).any(karador) {
                tags.push(KARADOR_CAST);
            }
        }
        if self.yawgmoth_now(p) {
            tags.push(YAWGMOTH_CAST);
        }
        if self.lppa_kess_open(p) {
            tags.push(KESS_CAST);
        }
        if self.lppa_rivaz_open(p) {
            tags.push(RIVAZ_CAST);
        }
        if self.grpd.on && self.grpd_paragon_for(p).is_some() {
            tags.push(PARAGON_CAST);
        }
        if self.grpd.on && self.grpd_tomb_open(p) {
            tags.push(TOMB_CAST);
        }
        tags
    }

    /// The cards in `p`'s graveyard that can be cast with a permission as their half or back face, when
    /// their front alone didn't offer it.
    pub(super) fn w4b45_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if self.w3ce_trying() {
            return; // on the copy `w3ce_faces` makes
        }
        let grave = self.players[p].graveyard.iter().copied();
        let cards: Vec<ObjId> = grave.filter(|&c| self.w4fc_two_ways(c, FreeLimit::ANY)).collect();
        if cards.is_empty() {
            return;
        }
        for tag in self.w4b45_permissions(p) {
            let Some(limit) = limit_of(tag) else {
                continue;
            };
            let mut some = cards.clone();
            some.retain(|&c| self.w4fc_any(c, limit) && !v.contains(&Action::CastFromGraveyardAs(c, tag)));
            if some.is_empty() {
                continue;
            }
            for (c, faces) in self.w3ce_faces(p, W3cEWay::NONE, &some, limit) {
                if faces.contains(&true) {
                    v.push(Action::CastFromGraveyardAs(c, tag));
                }
            }
        }
    }

    /// `p` casts `c` with the permission `tag`: if it can be cast as more than its front, opens the window
    /// where they choose. The permission is used, so one of them has to be cast.
    pub(super) fn w4b45_window(&mut self, p: PlayerId, c: ObjId, tag: u8) -> bool {
        let Some(limit) = limit_of(tag).filter(|&l| self.w4fc_two_ways(c, l)) else {
            return false;
        };
        let faces = self.w3ce_faces(p, W3cEWay::NONE, &[c], limit)[0].1;
        if !faces[1] && !faces[2] {
            return false;
        }
        self.w4fc_allow(&[c], limit);
        self.w4fc_only(c, faces);
        self.free_casts = vec![c];
        self.free_caster = p;
        self.free_casts_one = true;
        self.lppc.must_free_cast = true;
        self.open_free_casts();
        true
    }

    // ----- Lands from a graveyard -----

    /// Whether `c` is a modal card with a land back and another front.
    pub(super) fn w4b45_land_back(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.modal_back && !d.types.land && d.back.as_ref().is_some_and(|b| b.types.land)
    }

    /// Whether `p` may play lands from their graveyard now: Crucible of Worlds and the like, Muldrotha's one
    /// land a turn, Serra Paragon.
    fn w4b45_grave_lands(&self, p: PlayerId) -> bool {
        let muldrotha = p == self.active
            && !self.graveyard_types_used[p][3]
            && self.permanents(p).any(|x| self.def_of(x).graveyard_permanents);
        muldrotha || self.siege_graveyard_lands(p) || (self.grpd.on && self.grpd_paragon_for(p).is_some())
    }

    /// The modal cards `p` can play as their land back from their graveyard, or exiled with Hedonist's Trove.
    /// In that zone the card has only its front's characteristics (CR 712.6a), but "a player playing a modal
    /// double-faced card ... as a land chooses one of its faces that's a land" (CR 712.9), so "play lands
    /// from your graveyard" covers it (the release notes of Zendikar Rising: Sejiri Glacier).
    pub(super) fn w4b45_land_backs(&self, p: PlayerId, v: &mut Vec<Action>) {
        let mut cards: Vec<ObjId> = Vec::new();
        if self.w4b45_grave_lands(p) {
            let grave = self.players[p].graveyard.iter().copied();
            cards.extend(grave.filter(|&c| self.w4b45_land_back(c)));
        }
        if self.w3ce.on {
            cards.extend(self.w3ce_land_backs(p)); // game/w3c_e.rs
        }
        for c in cards {
            if !v.contains(&Action::PlayLand(c)) {
                v.push(Action::PlayLand(c));
            }
        }
    }

    // ----- The top of the library -----

    /// Whether `p` may play lands from the top of their library.
    pub(super) fn w4b45_top_lands(&self, p: PlayerId) -> bool {
        self.permanents(p).any(|x| {
            let s = self.def_of(x);
            (s.lands_from_top || s.citadel || self.top_cards_after_a_spell(p, x)) && !self.lost_abilities(x)
        })
    }

    /// Whether the abilities of its owner's permanents let `c`, the top card of a library, be cast as its
    /// front, its half and its back.
    pub(super) fn w4b45_top_faces(&self, c: ObjId) -> [bool; 3] {
        let p = self.obj(c).owner;
        if self.players[p].library.last() != Some(&c) {
            return [false; 3];
        }
        [FreeFace::Front, FreeFace::Half, FreeFace::Back].map(|face| {
            self.w4fc_fits(c, face, FreeLimit::ANY)
                && self
                    .permanents(p)
                    .any(|x| self.w4b45_top_allows(p, x, c, face) && !self.lost_abilities(x))
        })
    }

    /// Whether `x`'s ability lets `p` cast `c` from the top of their library as `face`.
    fn w4b45_top_allows(&self, p: PlayerId, x: ObjId, c: ObjId, face: FreeFace) -> bool {
        let s = self.def_of(x);
        if self.top_cards_after_a_spell(p, x) {
            return true; // Fortune Teller's Talent, level 2
        }
        let any = s.citadel
            || s.top_spells_min_mana_value.is_some()
            || s.top_spells_subtype.is_some()
            || s.top_spells_creatures
            || s.lp_pb.g9_coven_top_creatures
            || s.lp_pb.g13_top_chosen_type
            || s.gr_pc.top_creatures_power_four_haste
            || s.zones.top_spells_artifact_or_colorless
            || s.zones.top_spells_flash_or_flying;
        if !any {
            return false; // nearly every permanent
        }
        let d = self.def_of(c);
        let is = |what| self.w4fc_fits(c, face, FreeLimit::new(u32::MAX, what));
        let mv = match face {
            FreeFace::Front => d.subsystems.left_cost.unwrap_or(d.cost).mana_value(),
            FreeFace::Half => d.omen.as_ref().map_or(0, |o| o.cost.mana_value()),
            FreeFace::Back => d.back.as_ref().map_or(0, |b| b.cost.mana_value()),
        };
        // An Adventure, an Omen or a half of a split card has no creature type, power or keyword of the card's.
        let own = match face {
            FreeFace::Front => Some(d),
            FreeFace::Half => None,
            FreeFace::Back => d.back.as_deref(),
        };
        let creature = is(W3cECards::Creature);
        // Bolas's Citadel: it can pay the mana value in life (CR 119.4).
        (s.citadel && self.players[p].life >= mv as i32)
            || s.top_spells_min_mana_value.is_some_and(|m| mv >= m)
            || s.top_spells_subtype
                .is_some_and(|sub| own.is_some_and(|d| d.subtypes.iter().any(|t| t == sub)))
            || (creature
                && (s.top_spells_creatures
                    // Augur of Autumn's coven (game/grow9.rs)
                    || (s.lp_pb.g9_coven_top_creatures && self.g9_coven(p))
                    || (s.gr_pc.top_creatures_power_four_haste && own.is_some_and(|d| d.power >= 4))
                    // Realmwalker (game/grow13.rs)
                    || (s.lp_pb.g13_top_chosen_type
                        && match face {
                            FreeFace::Back => self.obj(x).chosen_type.as_deref().is_some_and(|t| {
                                own.is_some_and(|b| b.subtypes.iter().any(|s| s == t))
                            }),
                            _ => self.g13_top_ok(p, c),
                        })))
            || (s.zones.top_spells_artifact_or_colorless
                && (is(W3cECards::Artifact) || !self.w4fc_colors(c, face).contains(&true)))
            || (s.zones.top_spells_flash_or_flying
                && own.is_some_and(|d| d.keywords.has(Keywords::FLASH) || d.keywords.has(Keywords::FLYING)))
    }

    /// The mana value of the spell `card` cast in `mode`, with X 0: a half's own (CR 709.3b, 716.3b).
    pub(super) fn w4b45_spell_mv(&self, card: ObjId, mode: Option<u8>) -> u32 {
        let d = self.def_of(card);
        match &d.omen {
            Some(o) if mode == Some(OMEN_MODE) => o.cost.mana_value(),
            _ => d.subsystems.left_cost.unwrap_or(d.cost).mana_value(),
        }
    }

    // ----- Foretold cards -----

    /// The foretell cost of `c`, a foretold card or a spell cast from one, printed or Dream Devourer's: the
    /// card's, "even if the resulting spell doesn't have foretell" (CR 702.143a, 702.143d).
    pub(super) fn w4b45_foretell_cost(&self, c: ObjId, x: u8) -> Option<ManaCost> {
        let printed = self.defs[self.obj(c).def].mana_ext.foretell;
        match printed.filter(|_| self.foretold_cast(c)) {
            Some(f) => Some(f.with_x(x)),
            None => self.lpdk_granted_foretell_cost(c, x),
        }
    }

    /// Whether the foretell cost of `c` has {X}. Without it, X is 0 (CR 107.3b).
    pub(super) fn w4b45_foretell_x(&self, c: ObjId) -> bool {
        let d = &self.defs[self.obj(c).def];
        d.mana_ext.foretell.unwrap_or(d.cost).x > 0
    }
}
