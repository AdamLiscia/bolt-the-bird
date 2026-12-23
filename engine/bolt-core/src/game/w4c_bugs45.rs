//! Push 4 core, lane bugs45: a card's other half (Adventure, Omen, split, Room) and its modal back face, cast
//! with a permission for a graveyard: Yawgmoth's Will, Kess, Muldrotha, Karador, Serra Paragon, Rivaz, The
//! Tomb of Aclazotz.
//!
//! They keep their one action (`Action::CastFromGraveyardAs`). A card that could be cast as more than its
//! front then asks which, in a cast window over it (`Pending::FreeCast`), as lane E's ways do: the player
//! chooses before the spell is put onto the stack (CR 712.8b, 716.3a, 721.3a, 709.3a). What fits is
//! `FreeLimit`'s to say (game/w4c_freecast.rs), measured for the half or face being cast.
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
    /// Whether `c` has a half or a back face within `limit`.
    pub(super) fn w4b45_two_ways(&self, c: ObjId, limit: FreeLimit) -> bool {
        self.w4fc_fits(c, FreeFace::Half, limit) || self.w4fc_fits(c, FreeFace::Back, limit)
    }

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
        let cards: Vec<ObjId> = grave
            .filter(|&c| self.w4b45_two_ways(c, FreeLimit::ANY))
            .collect();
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
        let Some(limit) = limit_of(tag).filter(|&l| self.w4b45_two_ways(c, l)) else {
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
}
