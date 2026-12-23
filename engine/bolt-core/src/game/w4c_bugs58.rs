//! Push 4 core, lane bugs58: what a spell on the stack is, by how it was cast.
//!
//! "While on the stack as an Adventure, the spell has only its alternative characteristics" (CR 716.3b; an
//! Omen, 721.3b); a split card's half has only its own (709.3b, 202.3d), a prototyped spell the prototype's
//! mana cost (719.3b). Colors are in game/w4c_bugs48.rs, what a cast in some mode is in game/w4c_bugs36.rs.

use super::*;

impl Game {
    /// How the spell `id` was cast: one whose costs were just paid, or with an entry on the stack (being
    /// chosen for or resolving included).
    pub(super) fn w4b58_mode(&self, id: ObjId) -> Option<CastMode> {
        let casting = self.w4b48.casting.filter(|e| e.0 == id).map(|e| e.1);
        casting.or_else(|| {
            self.items
                .iter()
                .chain(self.resolving.as_ref().map(|r| &r.item))
                .chain(self.choosing.as_ref().map(|c| &c.item))
                .find(|i| i.source == id && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
                .map(w4c_bugs48::w4b48_mode)
        })
    }

    /// The card types of the spell `id` where they aren't its card's: the half that was cast (never a card
    /// off the stack).
    pub(super) fn w4b58_half_types(&self, id: ObjId) -> Option<Types> {
        if self.obj(id).zone != Zone::Stack || self.def_of(id).omen.is_none() {
            return None;
        }
        let mode = self.w4b58_mode(id)?;
        (mode.mode == Some(OMEN_MODE)).then(|| self.w4b36_types(id, mode))
    }

    /// Whether the spell `id` is an instant or sorcery half, which has none of its card's subtypes and
    /// keywords (a Room's door is a Room too).
    pub(super) fn w4b58_plain_half(&self, id: ObjId) -> bool {
        self.w4b58_half_types(id).is_some_and(|t| !t.is_permanent())
    }

    /// Whether `p` may cast `c`, by the face it shows, as though it had flash: what other cards say of such
    /// spells (`Game::w4b48_flash`) and what `c` says of itself, wherever it's cast from. Its keyword and what
    /// lets any spell be cast so (`Game::flash_all`) aren't here.
    pub(super) fn w4b58_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let colors = self.w4b36_colors(c, CastMode::default()).unwrap_or(d.colors);
        let values = d.lp_pd.flash_if_graveyard_mana_values;
        self.w4b48_flash(p, d.types, colors, &d.subtypes)
            || self.lps_flash(p, c) // Timely Ward
            || (self.grpc.on && self.grpc11_flash(p, c)) // Flash Photography
            || (values > 0 && self.lppd_graveyard_mana_values(p) >= values) // Graveyard Shift
            || (self.grpd.on && self.grpd12_flash(p, c)) // Bard's Company
    }

    /// The spell just cast has its entry on the stack: `w4b48.casting` is done, and kept as how the card was
    /// last cast this turn if its mana value depends on that.
    pub(super) fn w4b58_cast_done(&mut self) {
        let Some((id, mode)) = self.w4b48.casting.take() else {
            return;
        };
        let last = &mut self.w4b48.last;
        last.retain(|e| e.0 != id);
        let printed = self.def_of(id).cost;
        if printed.x > 0 || self.w4b36_cost(id, mode) != printed {
            self.w4b48.last.push((id, mode));
        }
    }

    /// `item`, just taken off the stack, is about to resolve. If it's a spell, how it was cast is kept in
    /// `w4b48.casting` until it's in `Game::resolving`: its targets are checked before (CR 608.2b).
    pub(super) fn w4b58_resolves(&mut self, item: &StackItem) {
        if matches!(item.kind, StackKind::Spell | StackKind::SpellCopy) {
            self.w4b48.casting = Some((item.source, w4c_bugs48::w4b48_mode(item)));
        }
    }

    /// The mana value of the spell `id`, the X chosen for it included (CR 202.3e). A spell that left the
    /// stack this turn has the one it had there (CR 608.2h).
    pub fn w4b58_spell_mv(&self, id: ObjId) -> u32 {
        let on_stack = self.obj(id).zone == Zone::Stack;
        let mode = on_stack.then(|| self.w4b58_mode(id)).flatten().or_else(|| {
            let last = self.w4b48.last.iter().find(|e| e.0 == id);
            last.map(|e| e.1)
        });
        let Some(mode) = mode else {
            return self.def_of(id).cost.mana_value();
        };
        let cost = self.w4b36_cost(id, mode);
        cost.mana_value() + u32::from(cost.x) * u32::from(mode.x)
    }

    /// The mana value of the object `id` where it is now: a spell's on the stack, a prototyped permanent's
    /// (CR 719.3b), else its card's.
    pub(super) fn w4b58_mv_now(&self, id: ObjId) -> u32 {
        let (o, d) = (self.obj(id), self.def_of(id));
        match (o.zone, d.mana_ext.prototype) {
            (Zone::Stack, _) => self.w4b58_spell_mv(id),
            (Zone::Battlefield, Some(p)) if o.prototyped => p.0.mana_value(),
            _ => d.cost.mana_value(),
        }
    }
}
