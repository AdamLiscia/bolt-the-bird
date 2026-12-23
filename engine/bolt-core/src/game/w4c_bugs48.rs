//! Push 4 core, lane bugs48: the half or face being cast (or that was cast) where rules read the card's front:
//! the colors of a spell on the stack ([`Game::w4b48_spell_colors`]), and which spells may be cast as though
//! they had flash ([`Game::w4b48_flash`]; a new rule of that kind goes there too).
//!
//! An Adventure or Omen spell has only its alternative characteristics (CR 716.3b, 721.3b), a split card's
//! half only its own (709.3b), a prototyped spell the prototype's color (719.3b). What a cast in some mode
//! is stands in game/w4c_bugs36.rs.

use super::*;

/// Lane bugs48's part of the game state.
#[derive(Clone, Debug, Default)]
pub struct W4b48State {
    /// The spell whose costs were just paid and how it's cast, until it has its entry in `Game::items`:
    /// what triggers on its casting reads its colors in between.
    pub(super) casting: Option<(ObjId, CastMode)>,
}

impl Game {
    /// The colors of the spell `id` where they aren't its card's: one half of a card, or a prototype.
    pub(super) fn w4b48_spell_colors(&self, id: ObjId) -> Option<[bool; 5]> {
        let d = self.def_of(id);
        if d.omen.is_none() && !d.subsystems.split_card && d.mana_ext.prototype.is_none() {
            return None;
        }
        let casting = self.w4b48.casting.filter(|e| e.0 == id).map(|e| e.1);
        let entry = || {
            self.items
                .iter()
                .chain(self.resolving.as_ref().map(|r| &r.item))
                .chain(self.choosing.as_ref().map(|c| &c.item))
                .find(|i| i.source == id && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
                .map(w4b48_mode)
        };
        self.w4b36_colors(id, casting.or_else(entry)?)
    }

    /// Whether `p` may cast spells with these characteristics as though they had flash. What a card says
    /// of itself, and what lets any spell be cast so (`Game::flash_all`), isn't here.
    pub(super) fn w4b48_flash(&self, p: PlayerId, t: Types, colors: [bool; 5], subtypes: &[String]) -> bool {
        let is = |sub: &str| subtypes.iter().any(|s| s == sub);
        let lattice = !self.lppa.lattices.is_empty() && self.lppa_lattice_on(); // Mycosynth Lattice
        let colorless = lattice || colors == [false; 5];
        let said = self.permanents(p).any(|x| {
            let d = self.def_of(x);
            let says = (d.flash_sorceries_and_dragons && (t.sorcery || is("Dragon"))) // Whirlwing Stormbrood
                || (d.mana_ext.colorless_spells_flash && colorless) // Skittering Cicada
                || (d.zones.colorless_and_artifact_flash && (colorless || t.artifact)) // Liberator
                || (d.zones.aura_equipment_flash && (is("Aura") || is("Equipment"))); // Sigarda's Aid
            says && !self.lost_abilities(x)
        });
        said || (t.sorcery && self.s13_sorcery_flash(p)) // Teferi's +1
            || (!t.creature && self.lppd_noncreature_flash(p)) // Valley Floodcaller
            || (self.grpc.on && self.grpc_flash(t)) // Vernal Equinox
            || self.lppa_flash(p, t, subtypes) // Renari
            || self.lppd_gandalf_flash(p, t) // Gandalf the White
            || (self.lppb.g9.flash_seen && t.creature && self.g9_flash(p, colors))
        // Radagast, Yeva
    }

    /// `w4b48_flash` for the other half of `c`.
    pub(super) fn w4b48_half_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let mode = CastMode {
            mode: Some(OMEN_MODE),
            ..CastMode::default()
        };
        let colors = self.w4b36_colors(c, mode).unwrap_or_default();
        self.w4b48_flash(p, self.w4b36_types(c, mode), colors, &[])
    }
}

/// How the spell `item` was cast.
pub(super) fn w4b48_mode(item: &StackItem) -> CastMode {
    CastMode {
        x: item.x,
        alt: item.alt,
        kicked: item.kicked,
        flashback: item.flashback,
        extra: item.extra,
        mode: item.mode,
    }
}
