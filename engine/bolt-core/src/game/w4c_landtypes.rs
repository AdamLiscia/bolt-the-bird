//! Push 4 core, lane landtypes: an effect that sets a land's subtype to a basic land type (CR 305.7).
//!
//! "The land no longer has its old land type": Blood Moon and Song of the Dryads take Desert, Gate,
//! Cave, Locus and the others away too, not only basic land types. What gives a land a type "in
//! addition to its other types" takes nothing away. An ability another effect gave the land stays.

use super::*;

impl Game {
    /// A land type `id` is printed with (or copied) that an effect setting its land types to a basic
    /// one has taken away. Its other subtypes aren't land types and stay.
    pub(super) fn landtypes_taken(&self, id: ObjId, s: &str) -> bool {
        let land_type = LAND_TYPES.contains(&s) || NONBASIC_LAND_TYPES.contains(&s);
        land_type && s != "Mountain" && self.blood_mooned(id)
    }

    /// An Aura on `id` sets its land types to a basic one: Song of the Dryads, not Imprisoned in the
    /// Moon, which gives a land no type.
    pub(super) fn landtypes_aura_sets(&self, id: ObjId) -> bool {
        self.attached_static(id)
            .is_some_and(|s| s.becomes_land && s.subtype.is_some())
    }

    /// Another effect gives land `id` of `p` "{T}: Add one mana of any color": Chromatic Lantern and
    /// those like it, Urban Utopia.
    pub(super) fn landtypes_given_any_color(&self, p: PlayerId, id: ObjId) -> bool {
        self.permanents(p)
            .any(|x| self.def_of(x).mana_ext.lands_tap_any_color && !self.lost_abilities(x))
            || self.lppb_lands_any_color(p)
            || (!self.lppa.watch.is_empty() && self.lppa_lands_any_color(p))
            || (self.grpd.on && self.grpd_land_any_color(id))
    }
}
