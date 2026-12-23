//! Lane DK: two engine-wide mechanisms, each reached only through its cards' `CardDef::lp_dk`
//! flags (and the `Scale`/`When` variants those cards' scripts use), so no other card's behaviour
//! depends on them.
//!
//! - Disturb (CR 702.146), for Katilda, Dawnhart Martyr // Katilda's Rising Dawn. "Disturb [cost]"
//!   means "You may cast this card transformed from your graveyard by paying [cost] rather than its
//!   mana cost" (702.146a); the spell is its back face on the stack (CR 712.11a), and a resolving
//!   double-faced spell cast this way enters with its back face up (702.146b, CR 712.14). Offered
//!   as `Action::CastFromGraveyardAs(card, DISTURB_CAST)` (`lpdk_disturb_actions`), priced by
//!   `lpdk_disturb_cost` in `spell_cost`. The back faces print "If [this] would be put into a
//!   graveyard from anywhere, exile it instead." (`LpDkExt::exile_instead_of_graveyard`, a
//!   replacement effect, CR 614.1a, in `move_to`); a front face that dies goes to the graveyard.
//! - Granted foretell (CR 702.143), for Dream Devourer: "Each nonland card in your hand without
//!   foretell has foretell. Its foretell cost is equal to its mana cost reduced by {2}."
//!   (`LpDkExt::grants_foretell`). The granted ability is foretell's own "{2}, exile this card from
//!   your hand face down during your turn" (`Activated::foretell`, the activated route the
//!   printed foretell cards use), listed after a card's other activated abilities
//!   (`lpdk_granted_foretell_of`). A card foretold that way stays castable for its foretell cost
//!   after Dream Devourer leaves (CR 702.143 rulings: the cost was locked in as it was foretold;
//!   `lpdk_granted_foretell_cost`). "Whenever you foretell a card" is `When::LpDkYouForetell`,
//!   fired for every foretold card, printed foretell or granted (`lpdk_foretold`).

use super::*;

/// Lane DK's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpDkState {
    /// A permanent with `LpDkExt::grants_foretell` (Dream Devourer) has been on the battlefield
    /// this game, so hands are checked for the granted foretell (it costs nothing in games
    /// without one).
    pub foretell_grant_seen: bool,
    /// A permanent with `LpDkExt::grants_protection_from_subtype` (Katilda's Rising Dawn) has been
    /// on the battlefield this game, so protection checks look for one.
    pub protection_grant_seen: bool,
}

/// The foretell ability Dream Devourer grants (CR 702.143a): "During your turn, you may pay {2}
/// and exile this card from your hand face down." Its foretell cost is
/// `Game::lpdk_granted_foretell_cost`.
pub(super) fn granted_foretell_ability() -> &'static Activated {
    static A: std::sync::OnceLock<Activated> = std::sync::OnceLock::new();
    A.get_or_init(|| Activated {
        mana: ManaCost {
            generic: 2,
            ..ManaCost::default()
        },
        foretell: true,
        your_turn_only: true,
        ..Activated::default()
    })
}

impl Game {
    /// Disturb's cost (CR 702.146a) for `c` while it's being cast with disturb: the front face's
    /// `LpDkExt::disturb`, for a transformed card in its owner's graveyard (only priced that way
    /// by `lpdk_disturb_castable`) or a transformed spell cast from a graveyard.
    pub(super) fn lpdk_disturb_cost(&self, c: ObjId) -> Option<ManaCost> {
        let o = self.obj(c);
        if !o.transformed || !(o.zone == Zone::Graveyard || (o.zone == Zone::Stack && o.graveyard_origin)) {
            return None;
        }
        self.defs[o.def].lp_dk.disturb
    }

    /// Whether `p` may cast `c` from their graveyard with disturb now (CR 702.146a): a card of
    /// theirs with disturb whose back face is a castable spell at its timing (an Aura's sorcery
    /// timing, CR 307.1/301.1: `timing_ok`), with a legal target for an Aura (CR 303.4a, 601.2c),
    /// and the disturb cost affordable, priced as the transformed spell it would be.
    fn lpdk_disturb_castable(&self, p: PlayerId, c: ObjId, timing_ok: bool) -> bool {
        let o = self.obj(c);
        let d = &self.defs[o.def];
        let (Some(_), Some(b)) = (d.lp_dk.disturb, d.back.as_ref()) else {
            return false;
        };
        if o.zone != Zone::Graveyard || o.owner != p || o.transformed || b.types.land {
            return false;
        }
        if !(timing_ok
            || b.types.instant
            || b.keywords.has(Keywords::FLASH)
            || self.w4b48_flash(p, b.types, b.colors, &b.subtypes))
            || self.cant_cast_now(p)
            || (self.lppb.lock_seen && self.lppb_spell_locked_as(p, b.types.creature))
        {
            return false;
        }
        let mut h = self.clone();
        h.obj_mut(c).transformed = true;
        if let Some(spell) = &b.spell {
            if !h.trigger_can_target(&Game::casting(c, p), spell) {
                return false;
            }
        }
        h.mode_affordable(p, c, CastMode::default())
    }

    /// The disturb casts `p` may begin now: `Action::CastFromGraveyardAs(card, DISTURB_CAST)` for
    /// each card in their graveyard that `lpdk_disturb_castable` allows.
    pub(super) fn lpdk_disturb_actions(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        let flash_all = self.flash_all(p);
        for &c in &self.players[p].graveyard {
            if self.defs[self.obj(c).def].lp_dk.disturb.is_some()
                && self.lpdk_disturb_castable(p, c, sorcery_timing || flash_all)
            {
                v.push(Action::CastFromGraveyardAs(c, DISTURB_CAST));
            }
        }
    }

    /// `Action::CastFromGraveyardAs(c, DISTURB_CAST)`: `c` is turned to its back face and cast
    /// (CR 702.146a, 712.11a); `spell_cost` charges its disturb cost.
    pub(super) fn lpdk_cast_disturbed(&mut self, p: PlayerId, c: ObjId) {
        self.obj_mut(c).transformed = true;
        self.cast(p, c, CastMode::default());
    }

    /// CR 614.1a: "If [this] would be put into a graveyard from anywhere, exile it instead." (the
    /// back face of a disturb card, Katilda's Rising Dawn): as a spell, a permanent, or anywhere
    /// else it shows that face.
    pub(super) fn lpdk_exiled_instead(&self, id: ObjId) -> bool {
        self.def_of(id).lp_dk.exile_instead_of_graveyard
            && !(self.obj(id).zone == Zone::Battlefield && self.lost_abilities(id))
    }

    /// An Aura's "Enchanted creature has protection from [subtype]" (Katilda's Rising Dawn:
    /// Vampires; CR 702.16).
    pub(super) fn lpdk_aura_subtype_protected(&self, id: ObjId, source: ObjId) -> bool {
        if !self.lpdk.protection_grant_seen || self.obj(id).zone != Zone::Battlefield {
            return false;
        }
        let zcc = self.obj(id).zcc;
        self.battlefield.iter().any(|&a| {
            self.obj(a).attached_to == Some((id, zcc))
                && self
                    .def_of(a)
                    .lp_dk
                    .grants_protection_from_subtype
                    .is_some_and(|sub| !self.lost_abilities(a) && self.has_subtype(source, sub))
        })
    }

    /// `Scale::LpDkSpiritsOrEnchantmentsYouControl`: permanents `src`'s controller controls that
    /// are Spirits and/or enchantments (Katilda and Katilda's Rising Dawn), the source included.
    pub(super) fn lpdk_spirits_or_enchantments(&self, src: ObjId) -> usize {
        let p = self.obj(src).controller;
        self.permanents(p)
            .filter(|&x| self.types_of(x).enchantment || self.has_base_subtype(x, "Spirit"))
            .count()
    }

    /// A permanent of card definition `def` (either face) entered or became a copy: from then on
    /// hands are checked for the granted foretell, and protection checks for the granted
    /// protection, once one with those flags has.
    pub(super) fn lpdk_note_entering(&mut self, def: usize) {
        let d = &self.defs[def];
        let faces = std::iter::once(d).chain(d.back.as_deref());
        let (mut foretell, mut protection) = (false, false);
        for f in faces {
            foretell |= f.lp_dk.grants_foretell;
            protection |= f.lp_dk.grants_protection_from_subtype.is_some();
        }
        self.lpdk.foretell_grant_seen |= foretell;
        self.lpdk.protection_grant_seen |= protection;
    }

    /// The foretell ability Dream Devourer grants `id`, if it has it now: a nonland card in its
    /// owner's hand without foretell, while that player controls a permanent with
    /// `LpDkExt::grants_foretell` that hasn't lost its abilities.
    pub(super) fn lpdk_granted_foretell_of(&self, id: ObjId) -> Option<&'static Activated> {
        if !self.lpdk.foretell_grant_seen {
            return None;
        }
        let o = self.obj(id);
        if o.zone != Zone::Hand || o.face_down {
            return None;
        }
        let d = self.def_of(id);
        if d.types.land || d.mana_ext.foretell.is_some() || d.activated.iter().any(|a| a.foretell) {
            return None;
        }
        self.permanents(o.owner)
            .any(|x| self.def_of(x).lp_dk.grants_foretell && !self.lost_abilities(x))
            .then(granted_foretell_ability)
    }

    /// `activated_of`'s fallback for an ability number past what `id` has now: the granted
    /// foretell it was activated as, if one was snapshotted (the card has left the hand since).
    pub(super) fn lpdk_granted_foretell_was(&self, id: ObjId, n: usize) -> Option<&'static Activated> {
        if !self.lpdk.foretell_grant_seen || n < self.def_of(id).activated.len() {
            return None;
        }
        self.activated_snapshots
            .iter()
            .any(|e| e.0 == id && e.1 == n && e.2.foretell)
            .then(granted_foretell_ability)
    }

    /// The foretell cost of `c`, foretold with Dream Devourer's granted foretell, while it's in exile
    /// or a spell cast from there: the mana cost of the half or face cast with `mode`, reduced by {2}
    /// (generic mana only; colored pips stay, CR 601.2f). Kept after Dream Devourer leaves (its rulings).
    /// `None` for a card with its own foretell, which pays that.
    pub(super) fn lpdk_granted_foretell_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        if !self.lpdk.foretell_grant_seen {
            return None;
        }
        if self.defs[self.obj(c).def].mana_ext.foretell.is_some() || !self.foretold_cast(c) {
            return None;
        }
        let d = self.def_of(c); // the face being cast
        let half = d.omen.as_ref().filter(|_| mode.mode == Some(OMEN_MODE));
        let cost = half.map_or(d.subsystems.left_cost.unwrap_or(d.cost), |o| o.cost);
        let mut cost = cost.with_x(mode.x);
        cost.generic = cost.generic.saturating_sub(2);
        Some(cost)
    }

    /// `p` just foretold `card` (CR 702.143a): "Whenever you foretell a card" triggers.
    pub(super) fn lpdk_foretold(&mut self, p: PlayerId) {
        if self.lpdk.foretell_grant_seen {
            self.fire(p, When::LpDkYouForetell, None);
        }
    }

    /// What the opponent's foretold card could be, for [`Game::determinize`]: a card with foretell,
    /// or, once a Dream Devourer has been seen, any nonland card.
    pub(super) fn lpdk_foretold_slot(&self) -> FaceDownSlot {
        if self.lpdk.foretell_grant_seen {
            FaceDownSlot::ForetellOrNonland
        } else {
            FaceDownSlot::Foretell
        }
    }
}
