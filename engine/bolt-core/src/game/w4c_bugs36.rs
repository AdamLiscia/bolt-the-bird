//! Push 4 core, lane bugs36: what a card is as the spell being cast.
//!
//! "Creature spells", "noncreature spells with mana value 4 or greater", "red spells" and the like are
//! about the spell, and only the half or face being cast counts: a split card's half (CR 709.3a, 709.3b),
//! a modal back face (712.8b, 712.8c), an Adventure (716.3a, 716.3b), an Omen (721.3a, 721.3b), a card
//! cast face down (708.4). Rules that forbid or limit casting used to look at the card's front, and at
//! both halves' mana value together for a split card.
//!
//! - [`Game::w4b36_forbids`]: whether such a rule stops one way of casting a card. Every list of casts
//!   offered goes through it ([`Game::w4b36_filter`]), so a new rule needs a field in [`W4b36Bans`], and
//!   nothing else.
//! - [`Game::w4b36_types`], [`Game::w4b36_colors`]: the types and colors of what's cast, for prices.

use super::w3c_d::w3cd_cost_colors;
use super::*;

/// Where a spell's subtypes come from.
enum W4b36Subtypes {
    /// The face the card shows now.
    Card,
    /// Its back face.
    Back,
    /// A half's, or none (face down): no creature types.
    None,
}

/// The characteristics of a spell that rules about casting ask for.
struct W4b36Spell {
    types: Types,
    /// Its mana cost, with {X} not counted.
    cost: ManaCost,
    /// Which subtypes it has.
    subtypes: W4b36Subtypes,
}

impl W4b36Spell {
    /// Its mana value, {X} being `x` (CR 202.3e).
    fn mana_value(&self, x: u8) -> u32 {
        self.cost.mana_value() + u32::from(x) * u32::from(self.cost.x)
    }
}

/// What a player can't cast now.
struct W4b36Bans {
    /// Any of these.
    any: bool,
    /// Nikya of the Old Ways; Ranger-Captain of Eos.
    noncreature: bool,
    /// Grid Monitor.
    creature: bool,
    /// Single Combat.
    creature_walker: bool,
    /// Codie, Vociferous Codex.
    permanent: bool,
    /// Ethersworn Canonist, once they've cast one.
    nonartifact: bool,
    /// Phyrexian Censor, once they've cast one.
    nonphyrexian: bool,
    /// Rule of Law, for a creature spell; and for another one, Deafening Silence too.
    limit: [bool; 2],
    /// Gaddock Teeg.
    teeg: bool,
    /// Lavinia, Azorius Renegade: the greatest mana value of a noncreature spell.
    lands: Option<u32>,
    /// Void Winnower.
    even: bool,
    /// Brisela, Voice of Nightmares.
    melded: bool,
    /// Soulless Jailer.
    jailer: bool,
    /// Sanctum Prelate.
    prelate: bool,
}

impl Game {
    /// Whether `mode` casts `c`'s other half: its Adventure or Omen, right half or right door.
    fn w4b36_half(&self, c: ObjId, mode: CastMode) -> Option<&crate::card::Omen> {
        let half = self.def_of(c).omen.as_ref();
        half.filter(|_| mode.mode == Some(OMEN_MODE))
    }

    /// The card types of `c` cast in `mode`.
    pub(super) fn w4b36_types(&self, c: ObjId, mode: CastMode) -> Types {
        let d = self.def_of(c);
        match self.w4b36_half(c, mode) {
            None => d.types,
            Some(_) if d.zones.room => Types {
                enchantment: true,
                ..Types::default()
            },
            Some(o) => Types {
                instant: o.instant,
                sorcery: !o.instant,
                ..Types::default()
            },
        }
    }

    /// The mana cost of one half of a card, cast in `mode`; `None` if the whole card is cast (fused,
    /// CR 702.102b, or no such card).
    fn w4b36_half_cost(&self, c: ObjId, mode: CastMode) -> Option<ManaCost> {
        let d = self.def_of(c);
        match self.w4b36_half(c, mode) {
            Some(o) => Some(o.cost),
            None if mode.kicked && d.lp_pc.fuse => None,
            None => d.subsystems.left_cost,
        }
    }

    /// The colors of `c` cast in `mode` where they aren't the card's: one half of a card, a prototype or a
    /// face-down spell; `None` for any other cast.
    pub(super) fn w4b36_colors(&self, c: ObjId, mode: CastMode) -> Option<[bool; 5]> {
        let d = self.def_of(c);
        let own_alt = mode.alt && d.alt_cost.is_none();
        let colors = match (self.w4b36_half_cost(c, mode), d.mana_ext.prototype) {
            _ if own_alt && d.morph.is_some() => [false; 5],
            (Some(half), _) => w3cd_cost_colors(&half),
            (None, Some(p)) if own_alt => p.3,
            _ => return None,
        };
        // Mycosynth Lattice (game/lp_pa.rs): every spell is colorless.
        let lattice = !self.lppa.lattices.is_empty() && self.lppa_lattice_on();
        Some(if lattice { [false; 5] } else { colors })
    }

    /// `c` as the spell it is cast in `mode`, from the face it shows now.
    fn w4b36_spell(&self, c: ObjId, mode: CastMode) -> W4b36Spell {
        let d = self.def_of(c);
        let own_alt = mode.alt && d.alt_cost.is_none();
        if own_alt && d.morph.is_some() {
            // CR 708.4: a creature spell with no mana cost and no subtypes.
            return W4b36Spell {
                types: Types {
                    creature: true,
                    ..Types::default()
                },
                cost: ManaCost::default(),
                subtypes: W4b36Subtypes::None,
            };
        }
        let cost = match (self.w4b36_half_cost(c, mode), d.mana_ext.prototype) {
            (Some(half), _) => half,
            (None, Some(p)) if own_alt => p.0, // CR 719.3a
            _ => d.cost,
        };
        W4b36Spell {
            types: self.w4b36_types(c, mode),
            cost,
            subtypes: match self.w4b36_half(c, mode) {
                Some(_) => W4b36Subtypes::None,
                None => W4b36Subtypes::Card,
            },
        }
    }

    /// The mana cost of `c`, cast in `mode`: a half's or a prototype's, else that of the face it shows (none
    /// for a face-down spell).
    pub(super) fn w4b36_cost(&self, c: ObjId, mode: CastMode) -> ManaCost {
        let d = self.def_of(c);
        match (self.w4b36_half_cost(c, mode), d.mana_ext.prototype) {
            (Some(half), _) => half,
            (None, Some(p)) if mode.alt && d.alt_cost.is_none() => p.0, // CR 719.3b
            _ => d.cost,
        }
    }

    /// What's forbidden to `p` now by what the spell is.
    fn w4b36_bans(&self, p: PlayerId) -> W4b36Bans {
        let creature = Types {
            creature: true,
            ..Types::default()
        };
        let mut b = W4b36Bans {
            any: false,
            noncreature: self.g9_cant_cast_noncreature(p) || self.lpc_noncreature_locked(p),
            creature: self.lppd_cant_cast_creatures(p),
            creature_walker: self.creature_walker_spell_locked(creature),
            permanent: self.grpc.on
                && self
                    .permanents(p)
                    .any(|x| self.def_of(x).gr_pc.cant_cast_permanent_spells && !self.lost_abilities(x)),
            nonartifact: self.lpgu_nonartifact_locked(p),
            nonphyrexian: self.turn > 0
                && self.lppa.nonphyrexian_cast_turn[p] == self.turn
                && self
                    .lppa
                    .watch
                    .iter()
                    .any(|&x| self.def_of(x).lp_pa.nonphyrexian_spell_limit && !self.lost_abilities(x)),
            limit: [
                self.lppb_spell_locked_as(p, true),
                self.lppb_spell_locked_as(p, false),
            ],
            teeg: self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).teeg_lock && !self.lost_abilities(x)),
            lands: self
                .opponents_permanents(p)
                .any(|x| self.def_of(x).opponents_noncreature_mv_at_most_lands && !self.lost_abilities(x))
                .then(|| self.permanents(p).filter(|&x| self.types_of(x).land).count() as u32),
            even: self.even_locked(p),
            melded: !self.lpx.melded.is_empty(),
            jailer: self.lppd_jailer_out(),
            prelate: self.lppd.seen2 & lp_pd::SEEN2_PRELATE != 0,
        };
        b.any = b.noncreature
            || b.creature
            || b.creature_walker
            || b.permanent
            || b.nonartifact
            || b.nonphyrexian
            || b.limit[1]
            || b.teeg
            || b.lands.is_some()
            || b.even
            || b.melded
            || b.jailer
            || b.prelate;
        b
    }

    /// Whether `b` stops `p` casting `c` as `s` with X = `x`.
    fn w4b36_banned(&self, b: &W4b36Bans, p: PlayerId, c: ObjId, s: &W4b36Spell, x: u8) -> bool {
        let t = s.types;
        let mv = s.mana_value(x);
        if !b.any {
            return false;
        }
        let zone = self.obj(c).zone;
        // A prepared permanent's spell is cast from exile (CR 723.3c, game/prepare.rs).
        let exiled = zone == Zone::Exile || (zone == Zone::Battlefield && self.def_of(c).prepare.card);
        let about_types = (t.creature && b.creature)
            || ((t.creature || t.planeswalker) && b.creature_walker)
            || (t.is_permanent() && b.permanent)
            || (!t.artifact && b.nonartifact)
            || b.limit[usize::from(!t.creature)];
        let about_noncreature = !t.creature
            && (b.noncreature
                || (b.teeg && (mv >= 4 || s.cost.x > 0))
                || b.lands.is_some_and(|n| mv > n)
                || (b.jailer && (exiled || zone == Zone::Graveyard))
                || (b.prelate && self.lppd_prelate_locked(mv)));
        let phyrexian = || match s.subtypes {
            W4b36Subtypes::Card => self.has_subtype(c, "Phyrexian"),
            W4b36Subtypes::Back => {
                let back = self.defs[self.obj(c).def].back.as_ref();
                back.is_some_and(|d| d.subtypes.iter().any(|s| s == "Phyrexian"))
            }
            W4b36Subtypes::None => false,
        };
        about_types
            || about_noncreature
            || (b.nonphyrexian && !phyrexian())
            || (b.even && mv.is_multiple_of(2))
            || (b.melded && self.lpx_mv_locked(p, mv))
    }

    /// Whether a rule about what the spell is stops `p` casting `card` in `mode`, its X included.
    pub(super) fn w4b36_mode_forbidden(&self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        let b = self.w4b36_bans(p);
        b.any && self.w4b36_banned(&b, p, card, &self.w4b36_spell(card, mode), mode.x)
    }

    /// Sanctum Prelate, for a cast that has begun (`Game::cast_now`).
    pub(super) fn w4b36_prelate_forbids(&self, card: ObjId, mode: CastMode) -> bool {
        let s = self.w4b36_spell(card, mode);
        !s.types.creature && self.lppd_prelate_locked(s.mana_value(mode.x))
    }

    /// Whether a rule about what the spell is stops `p` doing `a`, a way to cast a card (false for
    /// anything else). One whose X is chosen next is stopped if every X is.
    pub(super) fn w4b36_forbids(&self, p: PlayerId, a: &Action) -> bool {
        self.w4b36_forbids_by(&self.w4b36_bans(p), p, a)
    }

    /// Takes the casts out of `v` that a rule about what the spell is forbids `p`.
    pub(super) fn w4b36_filter(&self, p: PlayerId, v: &mut Vec<Action>) {
        let b = self.w4b36_bans(p);
        v.retain(|a| !self.w4b36_forbids_by(&b, p, a));
    }

    fn w4b36_forbids_by(&self, b: &W4b36Bans, p: PlayerId, a: &Action) -> bool {
        let plain = CastMode::default();
        // The card, how it's cast, and whether its X is asked for next (`Decision::ChooseCastX`).
        let (c, mode, asks_x) = match *a {
            Action::Cast(c) | Action::CastWith(c, _) | Action::CastFromGraveyard(c) => (c, plain, false),
            Action::CastFromGraveyardAs(c, DISTURB_CAST) => {
                return self.w4b36_back_forbidden(b, p, c);
            }
            Action::CastFromGraveyardAs(c, _) => (c, plain, false),
            Action::CastX(c, x) => (c, CastMode { x, ..plain }, false),
            Action::CastKicked(c) => (
                c,
                CastMode {
                    kicked: true,
                    ..plain
                },
                false,
            ),
            Action::CastAlternative(c) => (c, CastMode { alt: true, ..plain }, self.lpns_miracle_x(c)),
            Action::CastFlashback(c) => (
                c,
                CastMode {
                    flashback: true,
                    ..plain
                },
                false,
            ),
            Action::CastHarmonize(c, tapped) => (
                c,
                CastMode {
                    flashback: true,
                    extra: Some(tapped),
                    ..plain
                },
                self.def_of(c).flashback.is_some_and(|f| f.x > 0) && !self.obj(c).cast_free,
            ),
            Action::CastModal(c, 1) if self.casts_back_face(c) => {
                return self.w4b36_back_forbidden(b, p, c);
            }
            Action::CastModal(c, m) => (
                c,
                CastMode {
                    mode: Some(m),
                    ..plain
                },
                self.def_of(c).cost.x > 0,
            ),
            Action::CastOmen(c) => (
                c,
                CastMode {
                    mode: Some(OMEN_MODE),
                    ..plain
                },
                self.def_of(c).omen.as_ref().is_some_and(|o| o.cost.x > 0) && !self.obj(c).cast_free,
            ),
            _ => return false,
        };
        let s = self.w4b36_spell(c, mode);
        if self.legendary_sorcery_blocked(p, s.types) {
            return true;
        }
        if b.any && asks_x {
            return !self.some_x_castable(p, c, mode); // its `x_castable` asks the same for each X
        }
        self.w4b36_banned(b, p, c, &s, mode.x)
    }

    /// The same for `c` cast as its back face: a modal card's (CR 712.8c), or transformed (disturb).
    fn w4b36_back_forbidden(&self, b: &W4b36Bans, p: PlayerId, c: ObjId) -> bool {
        let Some(back) = self.defs[self.obj(c).def].back.as_ref() else {
            return false;
        };
        let s = W4b36Spell {
            types: back.types,
            cost: back.cost, // a transforming card's back carries its front's (CR 202.3b)
            subtypes: W4b36Subtypes::Back,
        };
        self.legendary_sorcery_blocked(p, s.types) || self.w4b36_banned(b, p, c, &s, 0)
    }
}
