//! Push 4 core, lane convoke: spells that get convoke from somewhere else, and cards that ask whether a
//! spell has it (CR 702.51). Tests in bolt-cards/tests/w4_c_convoke.rs.
//!
//! - "[Multicolored] spells you cast have convoke" ([`W4cConvokeExt::your_spells`]: Fallaji Wayfarer).
//! - "The next spell you cast this turn has convoke" ([`W4cConvokeEffect::NextSpellConvoke`]: Flockchaser
//!   Phantom, Wand of the Worldsoul): used up by that spell, convoked or not; several at once are
//!   redundant (CR 702.51d).
//! - "Whenever you cast a spell that has convoke" ([`crate::effect::When::W4cConvokeYouCastConvokeSpell`]):
//!   printed or given, whether or not a creature was tapped for it (CR 601.2i).
//!
//! Paying is lane P's (game/w3c_p.rs) and `Game::convoke_sources`; an Omen, Adventure or right half,
//! which those never convoked for, gets its creatures here.

use super::*;

/// Which of its controller's spells a permanent gives convoke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cConvokeSpells {
    /// Two or more colors, as cast (CR 105.2).
    Multicolored,
    Creature,
    LegendaryCreature,
}

/// Lane convoke's part of a card definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cConvokeExt {
    /// A card of this lane: turns its hooks on.
    pub card: bool,
    /// "[These] spells you cast have convoke."
    pub your_spells: Option<W4cConvokeSpells>,
}

/// Lane convoke's part of the game.
#[derive(Clone, Debug, Default)]
pub struct W4cConvokeState {
    /// One of the lane's cards is in the game.
    pub on: bool,
    /// "The next spell you cast this turn has convoke": the player and the turn.
    pub next: Vec<(PlayerId, u32)>,
    /// The spell being priced or cast in a way that `PayFor` doesn't tell (face down, bestowed, fused),
    /// and whether a permanent gives it convoke.
    pub as_cast: Option<(ObjId, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cConvokeEffect {
    /// "The next spell you cast this turn has convoke."
    NextSpellConvoke,
    /// "This creature deals N damage to each opponent and each battle they protect."
    DamageEachOpponentAndTheirBattles(i32),
}

impl Game {
    pub(super) fn w4c_convoke_note_def(&mut self, def: usize) {
        self.w4c_convoke.on |= self.defs[def].mana_ext.w4c_convoke.card;
    }

    pub(super) fn w4c_convoke_effect(&mut self, item: &StackItem, e: W4cConvokeEffect) {
        let p = item.controller;
        match e {
            W4cConvokeEffect::NextSpellConvoke => {
                let turn = self.turn;
                self.w4c_convoke.next.retain(|e| e.1 == turn);
                self.w4c_convoke.next.push((p, turn));
            }
            W4cConvokeEffect::DamageEachOpponentAndTheirBattles(n) => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                let battles: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&b| self.battle_protector(b).is_some_and(|q| opponents.contains(&q)))
                    .collect();
                for q in opponents {
                    self.deal_damage(item.source, Target::Player(q), n);
                }
                for b in battles {
                    self.deal_damage(item.source, Target::Object(b), n);
                }
            }
        }
    }

    /// Whether something of this lane gives convoke to the spell `p` pays for.
    pub(super) fn w4c_convoke_given(&self, p: PlayerId, spell: PayFor) -> bool {
        if !self.w4c_convoke.on {
            return false;
        }
        let (c, mode) = match spell {
            PayFor::Spell(c) => (c, None),
            PayFor::OmenSpell(c) => (c, Some(OMEN_MODE)),
            PayFor::Ability(_) | PayFor::Other => return false,
        };
        if self.w4c_convoke.next.contains(&(p, self.turn)) {
            return true;
        }
        match self.w4c_convoke.as_cast {
            Some((x, given)) if x == c => given,
            _ => {
                let mode = CastMode {
                    mode,
                    ..CastMode::default()
                };
                self.w4c_convoke_from_permanents(p, c, mode)
            }
        }
    }

    /// Whether a permanent of `p` gives convoke to `c` cast in `mode`.
    fn w4c_convoke_from_permanents(&self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let gives: Vec<W4cConvokeSpells> = self
            .permanents(p)
            .filter(|&x| x != c)
            .filter_map(|x| Some((x, self.def_of(x).mana_ext.w4c_convoke.your_spells?)))
            .filter(|&(x, _)| !self.lost_abilities(x))
            .map(|(_, s)| s)
            .collect();
        if gives.is_empty() {
            return false;
        }
        let d = self.def_of(c);
        let face_down = mode.alt && d.morph.is_some(); // a 2/2 creature with nothing else (CR 702.37c)
        let types = self.w3ck_cast_types(c, mode.mode);
        let bestowed = mode.alt && d.mana_ext.bestow; // an Aura spell (CR 702.103b)
        let creature = face_down || (types.creature && !bestowed);
        gives.into_iter().any(|s| match s {
            W4cConvokeSpells::Multicolored => !face_down && self.w4c_convoke_multicolored(c, mode),
            W4cConvokeSpells::Creature => creature,
            W4cConvokeSpells::LegendaryCreature => creature && types.legendary && !face_down,
        })
    }

    /// Whether `c` is two or more colors as cast in `mode`: a half has only its own mana cost's colors
    /// (CR 105.2, 709.3b, 716.3b).
    fn w4c_convoke_multicolored(&self, c: ObjId, mode: CastMode) -> bool {
        let many = |v: [bool; 5]| v.iter().filter(|&&x| x).count() >= 2;
        let whole = self.colors_of(c);
        if !whole.contains(&true) {
            return false; // colorless whatever its cost (Mycosynth Lattice)
        }
        let d = self.def_of(c);
        let half = if mode.mode == Some(OMEN_MODE) {
            d.omen.as_ref().map(|o| o.cost)
        } else if (d.subsystems.split_card || d.zones.room) && !(mode.kicked && d.lp_pc.fuse) {
            d.subsystems.left_cost
        } else {
            None
        };
        let Some(cost) = half else {
            return many(whole);
        };
        let mut colors: [bool; 5] = std::array::from_fn(|i| cost.colored[i] > 0 || cost.twobrid[i] > 0);
        for (k, &(a, b)) in crate::mana::PAIRS.iter().enumerate() {
            if cost.hybrid[k] > 0 {
                colors[a] = true;
                colors[b] = true;
            }
        }
        many(colors)
    }

    /// The game in which to price `c` cast in `mode`, if permanents give convoke to that way of casting
    /// it but not to the card as `PayFor` tells it, or the other way round.
    pub(super) fn w4c_convoke_priced(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<Game> {
        if self.w4c_convoke.as_cast.is_some_and(|e| e.0 == c) {
            return None;
        }
        let told = CastMode {
            mode: mode.mode.filter(|&m| m == OMEN_MODE),
            ..CastMode::default()
        };
        let given = self.w4c_convoke_from_permanents(p, c, mode);
        if given == self.w4c_convoke_from_permanents(p, c, told) {
            return None;
        }
        let mut g = self.clone();
        g.w4c_convoke.as_cast = Some((c, given));
        Some(g)
    }

    /// `item` is on the stack, about to be paid for: the same, until it's cast.
    pub(super) fn w4c_convoke_casting(&mut self, item: &StackItem) {
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let given = self.w4c_convoke_from_permanents(item.controller, item.source, mode);
        self.w4c_convoke.as_cast = Some((item.source, given));
    }

    /// `item` became cast (CR 601.2i): the triggers for a spell that has convoke, and "the next spell"
    /// was this one.
    pub(super) fn w4c_convoke_spell_cast(&mut self, item: &StackItem) {
        let (p, card) = (item.controller, item.source);
        self.w4c_convoke_casting(item); // (a permanent that gave it may be gone, sacrificed for a cost)
        let has = match pay_for_spell(card, item.mode) {
            half @ PayFor::OmenSpell(_) => {
                self.w4c_convoke_given(p, half) || self.exile_spell_convoke(p, card)
            }
            _ => self.w3cp_has_convoke(p, card),
        };
        self.w4c_convoke.as_cast = None;
        self.w4c_convoke.next.retain(|e| e.0 != p);
        if has {
            self.fire(p, When::W4cConvokeYouCastConvokeSpell, None);
        }
    }

    /// `Game::convoke_sources` for an Omen, Adventure or right half this lane gives convoke.
    pub(super) fn w4c_convoke_half_sources(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Vec<(ObjId, ManaSource)> {
        let PayFor::OmenSpell(c) = spell else {
            return Vec::new();
        };
        if !self.w4c_convoke_given(p, spell) {
            return Vec::new();
        }
        let sources = self.untapped_sources(p);
        // A prepared creature isn't the spell it lets you cast, which is a copy (game/prepare.rs).
        let itself = |x: ObjId| x == c && self.obj(c).zone != Zone::Battlefield;
        self.creatures(p)
            .filter(|&x| !itself(x) && Some(x) != exclude && !self.obj(x).tapped)
            .filter(|&x| !sources.iter().any(|s| s.0 == x))
            .filter(|x| self.w3cp_may_convoke(x))
            .map(|x| {
                let colors = self.colors_of(x);
                (
                    x,
                    ManaSource {
                        colors,
                        colorless: false,
                    },
                )
            })
            .collect()
    }
}
