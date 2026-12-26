//! Push 4 core, lane landtypes: an effect that sets a land's subtype to a basic land type (CR 305.7).
//!
//! "The land no longer has its old land type": Blood Moon and Song of the Dryads take Desert, Gate,
//! Cave, Locus and the others away too, not only basic land types. What gives a land a type "in
//! addition to its other types" takes nothing away. An ability another effect gave the land stays.
//!
//! Blood Moon and Dryad of the Ilysian Grove don't depend on each other (CR 613.8a): neither changes
//! what the other applies to or does. So the newer one is applied last (CR 613.7), and the battlefield
//! lists permanents in the order they entered. What makes a permanent a land comes before both.

use super::*;

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`), in any zone: without such a card, no mana
    /// source is asked whether it lost its abilities. The flags never go off again. Effects that take
    /// abilities away set `landtypes_loss_seen` where they apply.
    pub(super) fn landtypes_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut moon, mut loss, mut basics) = (false, false, false);
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            moon |= f.nonbasic_lands_are_mountains;
            loss |= f.statics.iter().any(|s| s.lose_abilities)
                || f.lp_pd.toxicrene
                || f.mana_ext.creatures_lose_all_abilities;
            basics |= f.lands_every_basic_type;
        }
        self.landtypes_moon_seen |= moon;
        self.landtypes_loss_seen |= moon || loss;
        self.landtypes_basics_seen |= basics;
    }

    /// `lost_abilities`, asked only if something in the game can take them away.
    pub(super) fn landtypes_lost(&self, id: ObjId) -> bool {
        self.landtypes_loss_seen && self.lost_abilities(id)
    }

    /// A land type `id` is printed with (or copied) that an effect setting its land types to a basic
    /// one has taken away. Its other subtypes aren't land types and stay.
    pub(super) fn landtypes_taken(&self, id: ObjId, s: &str) -> bool {
        if !self.landtypes_moon_seen {
            return false;
        }
        let land_type = LAND_TYPES.contains(&s) || NONBASIC_LAND_TYPES.contains(&s);
        land_type && self.blood_mooned(id) && s != self.landtypes_moon_type(id).0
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

    /// The definition to read what `id`'s own mana ability makes, costs, does and may be spent on
    /// from: an empty one if it has lost its abilities. What other effects gave it isn't in there.
    pub(super) fn landtypes_mana_def(&self, id: ObjId) -> &CardDef {
        static NONE: std::sync::OnceLock<CardDef> = std::sync::OnceLock::new();
        if self.landtypes_lost(id) {
            NONE.get_or_init(CardDef::default)
        } else {
            self.def_of(id)
        }
    }

    /// Imprisoned in the Moon is on `id`: "{T}: Add {C}" and no other ability, not a Mountain's either.
    pub(super) fn landtypes_imprisoned(&self, id: ObjId) -> bool {
        self.attached_static(id)
            .is_some_and(|s| s.becomes_land && s.subtype.is_none())
    }

    /// `id`, on the battlefield, is a nonbasic land that a Blood Moon sets to Mountain: a printed one,
    /// or a permanent that another effect makes a land. Asks neither `types_of` nor `lost_abilities`
    /// about `id`, which ask this.
    pub(super) fn landtypes_mooned(&self, id: ObjId) -> bool {
        if !self.landtypes_moon_seen {
            return false;
        }
        let t = self.def_of(id).types;
        if t.basic {
            return false;
        }
        let made = |g: &Game| g.attached_static(id).is_some_and(|s| s.becomes_land);
        if !(t.land || made(self) || self.landtypes_forest_creature(id)) {
            return false;
        }
        let Some(moon) = self.landtypes_moon_at(id) else {
            return false;
        };
        // A newer Song of the Dryads on what was a land already.
        !(t.land && self.landtypes_aura_sets(id) && self.landtypes_aura_at(id) > Some(moon))
    }

    /// Where on the battlefield the newest Blood Moon that applies to `id` is (or Harbinger of the
    /// Seas, game/w5c_mod2.rs).
    fn landtypes_moon_at(&self, id: ObjId) -> Option<usize> {
        // Blood Moon is an enchantment, so it never applies to itself (no recursion here).
        self.battlefield.iter().rposition(|&x| {
            x != id
                && ((self.def_of(x).nonbasic_lands_are_mountains && self.ability_loss(x).is_none())
                    || (self.w5cmod2.on && self.w5cmod2_islands_source(x)))
        })
    }

    /// The basic land type (and its mana) the newest effect that sets `id`'s land type to a basic
    /// one gives it: a Mountain and {R} (Blood Moon), or an Island and {U} where a newer Harbinger of
    /// the Seas applies (game/w5c_mod2.rs). Asked only of a land `blood_mooned` holds for.
    pub(super) fn landtypes_moon_type(&self, id: ObjId) -> (&'static str, crate::Color) {
        let island = self.w5cmod2.on
            && self
                .landtypes_moon_at(id)
                .is_some_and(|i| self.w5cmod2_islands_source(self.battlefield[i]));
        if island {
            ("Island", crate::Color::Blue)
        } else {
            ("Mountain", crate::Color::Red)
        }
    }

    /// Where on the battlefield the Aura that sets `id`'s land type is.
    fn landtypes_aura_at(&self, id: ObjId) -> Option<usize> {
        let here = Some((id, self.obj(id).zcc));
        self.battlefield.iter().rposition(|&a| {
            self.obj(a).attached_to == here && self.def_of(a).statics.iter().any(|s| s.becomes_land)
        })
    }

    /// The land `id` has every basic land type from a Dryad of the Ilysian Grove or Prismatic Omen of
    /// its controller that's newer than what sets its land type, if anything does. The caller checks
    /// that it's a land on the battlefield.
    pub(super) fn landtypes_every_basic(&self, id: ObjId) -> bool {
        if !self.landtypes_basics_seen {
            return false;
        }
        let p = self.obj(id).controller;
        let newest = self.battlefield.iter().rposition(|&x| {
            self.def_of(x).lands_every_basic_type && self.obj(x).controller == p && !self.lost_abilities(x)
        });
        if newest.is_none() {
            return false;
        }
        if self.blood_mooned(id) {
            return newest > self.landtypes_moon_at(id);
        }
        // On what wasn't a land, Song of the Dryads is what makes it one, so it comes first.
        !(self.def_of(id).types.land && self.landtypes_aura_sets(id)) || newest > self.landtypes_aura_at(id)
    }

    /// `x` (Ashaya, Soul of the Wild) has its abilities, or lost them only to a Blood Moon, which
    /// depends on what makes creatures lands and so is applied after it (CR 613.6, 613.8a).
    pub(super) fn landtypes_forest_giver(&self, x: ObjId) -> bool {
        !(self.ability_loss(x).is_some()
            || self.type_changes(x).any(|c| c.lose_abilities)
            || self.lpc_dressed_down(x)
            || (self.grpc.on && self.grpc11_tidebound(x)))
    }

    /// `id` is a creature that an Ashaya makes a Forest land. Whether it's a creature is read from its
    /// card and the effects that animate it, as in `lpc_dressed_down`.
    fn landtypes_forest_creature(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let creature = !o.bestowed
            && !self.treasure_form(id)
            && (self.def_of(id).types.creature
                || o.animated.is_some()
                || self.eot_creature(id).is_some()
                || self
                    .type_changes(id)
                    .any(|c| c.creature || c.creature_form.is_some()));
        creature && self.nontoken_forest_land(id)
    }
}
