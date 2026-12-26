//! Push 5 core, lane cost1: costs that parked cards asked for. Nothing here is read by a card that
//! doesn't opt in, so no existing card or game changes; every choice is the player's, through
//! decisions that already exist.
//!
//! - **Activation costs paid with objects** (`Activated::w5c_cost1`, a [`W5cCost1Act`]): "Sacrifice
//!   a creature or planeswalker", "Sacrifice another nontoken creature", "Sacrifice an artifact or
//!   land", "Exile a land card from your graveyard", "Exile an instant or sorcery card from your
//!   graveyard", "Exile two creature cards from a single graveyard", "Discard an Elf card",
//!   "Discard a legendary card with the same name as a legendary permanent you control", "Untap
//!   two tapped creatures you control", and "Put this card from your graveyard on the bottom of
//!   your library". The player names the first object with `Action::ActivateWith(id, n, x)`; if
//!   more are needed they pick the rest one at a time with `Decision::PayWithObjects`
//!   (`ObjectsCost::Activate`, `No`: nothing is paid), as Nezahal's discard. The ability is offered
//!   only while enough objects exist. The objects are paid after the mana (CR 602.2b: a land may
//!   tap for the mana and then be sacrificed), except that a permanent whose own mana ability
//!   sacrifices it (a Treasure) is sacrificed first when it's the one named, so it can't also pay
//!   the mana; it's offered only if the rest of the mana, without it and without a source the
//!   ability taps or sacrifices, still pays (looked at on a copy of the game). Only the first named
//!   object gets that check: the rest of a several-object sacrifice are picked after it.
//! - **"Kicker—Sacrifice an artifact or creature"**
//!   (`ExtraCost::W5cCost1KickerSacrificeArtifactOrCreature`): `CastWith(card, x)` kicks it,
//!   sacrificing `x`; a Treasure named is sacrificed before the mana, so it can't also pay.
//! - **Sneak on a permanent** ([`W5cCost1Ext::sneak_enters_attacking`], with `LpPbExt::sneak`): a
//!   permanent spell cast for its sneak cost enters tapped and attacking the player or planeswalker
//!   the returned creature was attacking (as ninjutsu's, CR 702.49c). It was never declared as an
//!   attacker, so "whenever ... attacks" doesn't trigger (CR 508.4). "If its sneak cost was paid"
//!   ([`Condition::W5cCost1`] with [`W5cCost1If::SneakCostPaid`]) and "if its sneak cost was paid
//!   this turn" read the permanent as the same object (a permanent that leaves and returns is a new
//!   object, CR 400.7).
//! - **Counts** ([`W3cACount::W5cCost1`] with a [`W5cCost1Count`]): the creature types among
//!   creatures you control; a count capped at a most ("This effect can't reduce the amount of mana
//!   this spell costs by more than {5}"); whether a card left your graveyard this turn (1 or 0).
//!
//! Caps: "Untap N tapped creatures you control" (Halo Fountain) names creatures already tapped when
//! the ability is activated; one tapped for this ability's own mana can't be among them, though
//! the rules would allow it (the mana is paid after the objects are named). Fifteen are picked one
//! at a time. The creature types counted are those the creatures have through their own type lines and
//! every effect `Game::has_subtype` reads, tried for each type printed on a creature you control;
//! a creature with every creature type (changeling, Maskwood Nexus) makes the count every creature
//! type ([`ALL_CREATURE_TYPES`]). A type only another effect adds to a creature whose card doesn't
//! print it isn't counted.

use super::*;
use crate::game::w3c_a::W3cACount;

/// How many creature types there are (CR 205.3m), for a creature that has every one.
pub const ALL_CREATURE_TYPES: i32 = 300;

/// The lane's text on a card (`LpPbExt::w5c_cost1`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cCost1Ext {
    /// Sneak on a permanent card: cast for its sneak cost (`LpPbExt::sneak`), it enters tapped and
    /// attacking.
    pub sneak_enters_attacking: bool,
}

impl W5cCost1Ext {
    fn any(&self) -> bool {
        *self != W5cCost1Ext::default()
    }
}

/// An activation cost paid with objects (`Activated::w5c_cost1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W5cCost1Act {
    pub act: W5cCost1Do,
    pub from: W5cCost1From,
    pub kind: W5cCost1Kind,
    /// How many objects (at least 1).
    pub n: u8,
}

impl W5cCost1Act {
    /// `n` objects of `kind` from `from`, paid with `act`.
    pub const fn new(act: W5cCost1Do, from: W5cCost1From, kind: W5cCost1Kind, n: u8) -> W5cCost1Act {
        W5cCost1Act { act, from, kind, n }
    }

    fn need(self) -> usize {
        self.n.max(1) as usize
    }
}

/// What paying does to the objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost1Do {
    Sacrifice,
    Exile,
    Discard,
    /// Untapped ("Untap a tapped creature you control").
    Untap,
    /// Put on the bottom of its owner's library.
    Bottom,
}

/// Where the objects come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost1From {
    /// Permanents you control (the source too, if it's of the kind).
    Permanents,
    /// Permanents you control other than the source ("another").
    OtherPermanents,
    /// Cards in your graveyard (not the source).
    YourGraveyard,
    /// Cards in one graveyard, any player's: every card from the same one ("from a single graveyard").
    SingleGraveyard,
    /// Cards in your hand (not the source).
    Hand,
    /// The source card itself, where it is (no object to name: `Action::Activate`).
    This,
}

/// Which objects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost1Kind {
    Any,
    Creature,
    NontokenCreature,
    TappedCreature,
    CreatureOrPlaneswalker,
    ArtifactOrCreature,
    ArtifactOrLand,
    Land,
    InstantOrSorcery,
    Subtype(&'static str),
    Legendary,
    /// A legendary card with the same name as a legendary permanent you control.
    LegendaryNamedLikeYourLegendary,
}

/// The lane's counts ([`W3cACount::W5cCost1`]), for player "you".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost1Count {
    /// The creature types among creatures you control.
    CreatureTypesAmongYourCreatures,
    /// The count, but never more than this.
    AtMost(&'static W3cACount, i32),
    /// 1 if a card left your graveyard this turn, else 0.
    CardLeftYourGraveyardThisTurn,
}

/// The lane's conditions ([`Condition::W5cCost1`]), about the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCost1If {
    /// The source is a permanent that entered with its sneak cost paid.
    SneakCostPaid,
    /// The same, and it entered this turn ("if her sneak cost was paid this turn").
    SneakCostPaidThisTurn,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCost1State {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// Sneak casts of permanent cards on their way: (the card, the player and the planeswalker the
    /// returned creature was attacking, the turn).
    sneaking: Vec<(ObjId, Option<PlayerId>, Option<ObjId>, u32)>,
    /// Permanents that entered with their sneak cost paid: (the permanent, its object generation,
    /// the turn).
    sneaked: Vec<(ObjId, u32, u32)>,
}

impl Game {
    pub(super) fn w5ccost1_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5ccost1.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_cost1.any()
                || f.activated.iter().any(|a| a.w5c_cost1.is_some())
                || matches!(
                    f.extra_cost,
                    Some(ExtraCost::W5cCost1KickerSacrificeArtifactOrCreature)
                )
        });
    }

    // ---- activation costs ----

    fn w5ccost1_kind(&self, x: ObjId, kind: W5cCost1Kind, p: PlayerId) -> bool {
        let permanent = self.obj(x).zone == Zone::Battlefield;
        let t = if permanent {
            self.types_of(x)
        } else {
            self.def_of(x).types
        };
        match kind {
            W5cCost1Kind::Any => true,
            W5cCost1Kind::Creature => t.creature,
            W5cCost1Kind::NontokenCreature => t.creature && !self.is_token(x),
            W5cCost1Kind::TappedCreature => t.creature && self.obj(x).tapped,
            W5cCost1Kind::CreatureOrPlaneswalker => t.creature || t.planeswalker,
            W5cCost1Kind::ArtifactOrCreature => t.artifact || t.creature,
            W5cCost1Kind::ArtifactOrLand => t.artifact || t.land,
            W5cCost1Kind::Land => t.land,
            W5cCost1Kind::InstantOrSorcery => t.instant || t.sorcery,
            W5cCost1Kind::Subtype(sub) => {
                if permanent {
                    self.has_subtype(x, sub)
                } else {
                    let d = self.def_of(x);
                    d.subtypes.iter().any(|s| s == sub) || (d.changeling && t.creature)
                }
            }
            W5cCost1Kind::Legendary => t.legendary,
            W5cCost1Kind::LegendaryNamedLikeYourLegendary => {
                let name = &self.def_of(x).name;
                t.legendary
                    && self
                        .permanents(p)
                        .any(|y| self.types_of(y).legendary && self.def_of(y).name == *name)
            }
        }
    }

    /// Every object `p` could pay `cost` of `id` with (`chosen` picked already).
    fn w5ccost1_candidates(&self, p: PlayerId, id: ObjId, cost: W5cCost1Act, chosen: &[ObjId]) -> Vec<ObjId> {
        let ok = |x: ObjId| !chosen.contains(&x) && self.w5ccost1_kind(x, cost.kind, p);
        let sacrifice = cost.act == W5cCost1Do::Sacrifice;
        match cost.from {
            W5cCost1From::Permanents | W5cCost1From::OtherPermanents => self
                .permanents(p)
                .filter(|&x| cost.from == W5cCost1From::Permanents || x != id)
                .filter(|&x| !sacrifice || !self.cant_be_sacrificed(x))
                .filter(|&x| ok(x))
                .collect(),
            W5cCost1From::YourGraveyard => self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|&x| x != id && ok(x))
                .collect(),
            W5cCost1From::SingleGraveyard => {
                let owner = chosen.first().map(|&c| self.obj(c).owner);
                self.seats()
                    .filter(|&q| owner.is_none_or(|o| o == q))
                    .flat_map(|q| self.players[q].graveyard.iter().copied())
                    .filter(|&x| x != id && ok(x))
                    .collect()
            }
            W5cCost1From::Hand => self.players[p]
                .hand
                .iter()
                .copied()
                .filter(|&x| x != id && ok(x))
                .collect(),
            W5cCost1From::This => Vec::new(),
        }
    }

    /// The ways to activate ability `n` of `id` (its other costs and its targets already checked).
    pub(super) fn w5ccost1_activations(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        cost: W5cCost1Act,
    ) -> Vec<Action> {
        if cost.from == W5cCost1From::This {
            return vec![Action::Activate(id, n)];
        }
        let all = self.w5ccost1_candidates(p, id, cost, &[]);
        let firsts: Vec<ObjId> = if cost.from == W5cCost1From::SingleGraveyard {
            // Only a card whose graveyard holds enough of them.
            all.iter()
                .copied()
                .filter(|&x| 1 + self.w5ccost1_candidates(p, id, cost, &[x]).len() >= cost.need())
                .collect()
        } else if all.len() >= cost.need() {
            all
        } else {
            Vec::new()
        };
        // A Treasure named for the cost can't also pay the mana: offered only if the rest can.
        let a = self.activated_of(id, n);
        firsts
            .into_iter()
            .filter(|&x| {
                self.w5ccost1_not_a_mana_source(a, Some(x)).is_none()
                    || self.w5ccost1_payable_without(p, id, n, x)
            })
            .map(|x| Action::ActivateWith(id, n, x))
            .collect()
    }

    /// How many objects ability `n` of `id` takes beyond the named one (0: none, or not this lane's).
    pub(super) fn w5ccost1_more_needed(&self, id: ObjId, n: usize) -> u8 {
        match self.activated_of(id, n).w5c_cost1 {
            Some(c) if c.from != W5cCost1From::This && c.n > 1 => c.n,
            _ => 0,
        }
    }

    /// The other objects `p` may pick for ability `n` of `id`, `chosen` picked already.
    pub(super) fn w5ccost1_cost_objects(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        chosen: &[ObjId],
    ) -> Option<Vec<ObjId>> {
        let cost = self.activated_of(id, n).w5c_cost1?;
        Some(self.w5ccost1_candidates(p, id, cost, chosen))
    }

    /// The victim that can't also pay the mana: one whose own mana ability sacrifices it.
    pub(super) fn w5ccost1_not_a_mana_source(&self, a: &Activated, victim: Option<ObjId>) -> Option<ObjId> {
        let cost = a.w5c_cost1?;
        let x = victim?;
        let sac_mana = self.has_subtype(x, "Treasure")
            || self.def_of(x).mana_ext.sac_mana_no_tap
            || self.treasure_form(x);
        (cost.act == W5cCost1Do::Sacrifice && self.obj(x).zone == Zone::Battlefield && sac_mana).then_some(x)
    }

    /// The permanent sacrificed for `card`'s "Kicker—Sacrifice an artifact or creature" that can't
    /// also pay its mana: one whose own mana ability sacrifices it.
    pub(super) fn w5ccost1_kicker_not_a_mana_source(&self, card: ObjId, mode: CastMode) -> Option<ObjId> {
        let x = mode.extra?;
        let kicker = matches!(
            self.def_of(card).extra_cost,
            Some(ExtraCost::W5cCost1KickerSacrificeArtifactOrCreature)
        );
        let sac_mana = self.has_subtype(x, "Treasure")
            || self.def_of(x).mana_ext.sac_mana_no_tap
            || self.treasure_form(x);
        (kicker && self.obj(x).zone == Zone::Battlefield && sac_mana).then_some(x)
    }

    /// Pays ability `id`'s object cost: the named object and the others picked.
    /// Whether the ability's mana can be paid once `x` (a Treasure named for its sacrifice) is gone:
    /// a look at a copy of the game with `x` sacrificed, so neither it nor the source (when the
    /// ability taps or sacrifices it) pays the mana (CR 601.2h, 602.2b). Only reached for a
    /// sacrifice-for-mana permanent named for a lane cost.
    fn w5ccost1_payable_without(&self, p: PlayerId, id: ObjId, n: usize, x: ObjId) -> bool {
        let mut h = self.clone();
        h.move_to(x, Zone::Graveyard);
        let a = h.activated_of(id, n).clone();
        let (bill, exclude, source, _) = h.activation_bill(p, id, &a, Some(x), 0, None);
        h.can_pay_for(p, &bill, exclude, PayFor::Ability(source))
    }

    /// Before the mana: a Treasure named for the sacrifice goes first, so it can't also pay.
    pub(super) fn w5ccost1_pay_first(&mut self, p: PlayerId, a: &Activated, victim: Option<ObjId>) {
        if let Some(x) = self.w5ccost1_not_a_mana_source(a, victim) {
            self.w5ccost1_do(p, x, W5cCost1Do::Sacrifice);
        }
    }

    /// Before the mana: a Treasure named for "Kicker—Sacrifice an artifact or creature" goes first.
    pub(super) fn w5ccost1_kicker_pay_first(&mut self, p: PlayerId, card: ObjId, mode: CastMode) {
        if let Some(x) = self.w5ccost1_kicker_not_a_mana_source(card, mode) {
            self.move_to(x, Zone::Graveyard);
            self.sacrificed(x, p);
        }
    }

    pub(super) fn w5ccost1_pay(&mut self, p: PlayerId, id: ObjId, a: &Activated, victim: Option<ObjId>) {
        let Some(cost) = a.w5c_cost1 else {
            return;
        };
        if cost.from == W5cCost1From::This {
            self.w5ccost1_do(p, id, cost.act);
            return;
        }
        let extra = if cost.n > 1 {
            std::mem::take(&mut self.s16.cost_extra)
        } else {
            Vec::new()
        };
        for x in victim.into_iter().chain(extra) {
            let zone = self.obj(x).zone;
            let here = match cost.from {
                W5cCost1From::Permanents | W5cCost1From::OtherPermanents => zone == Zone::Battlefield,
                W5cCost1From::YourGraveyard | W5cCost1From::SingleGraveyard => zone == Zone::Graveyard,
                W5cCost1From::Hand => zone == Zone::Hand,
                W5cCost1From::This => false,
            };
            if here {
                self.w5ccost1_do(p, x, cost.act);
            }
        }
    }

    fn w5ccost1_do(&mut self, p: PlayerId, x: ObjId, act: W5cCost1Do) {
        match act {
            W5cCost1Do::Sacrifice => {
                if self.obj(x).zone == Zone::Battlefield {
                    self.move_to(x, Zone::Graveyard);
                    self.sacrificed(x, p);
                }
            }
            W5cCost1Do::Exile => self.move_to(x, Zone::Exile),
            W5cCost1Do::Discard => self.move_to(x, Zone::Graveyard),
            W5cCost1Do::Untap => self.untap_by_effect(x),
            W5cCost1Do::Bottom => self.put_on_bottom(x),
        }
    }

    // ---- sneak on a permanent ----

    /// A sneak cast of `card` returns `attacker`: what it was attacking is noted for the permanent.
    pub(super) fn w5ccost1_note_sneak(&mut self, card: ObjId, attacker: ObjId) {
        if !self.def_of(card).lp_pb.w5c_cost1.sneak_enters_attacking {
            return;
        }
        let (player, walker) = match self.combat.as_ref() {
            Some(c) => (
                c.attacked.iter().find(|e| e.0 == attacker).map(|e| e.1),
                c.at_planeswalker.iter().find(|e| e.0 == attacker).map(|e| e.1),
            ),
            None => (None, None),
        };
        let turn = self.turn;
        self.w5ccost1.sneaking.retain(|e| e.0 != card && e.3 == turn);
        self.w5ccost1.sneaking.push((card, player, walker, turn));
    }

    /// A permanent spell cast for an alternative cost entered: if that was its sneak cost, it's
    /// tapped and attacking.
    pub(super) fn w5ccost1_entered(&mut self, card: ObjId) {
        let Some(i) = self.w5ccost1.sneaking.iter().position(|e| e.0 == card) else {
            return;
        };
        let (_, player, walker, turn) = self.w5ccost1.sneaking.remove(i);
        if self.obj(card).zone != Zone::Battlefield || turn != self.turn {
            return;
        }
        let zcc = self.obj(card).zcc;
        // Only permanents still the same objects are kept (CR 400.7).
        let kept: Vec<(ObjId, u32, u32)> = std::mem::take(&mut self.w5ccost1.sneaked)
            .into_iter()
            .filter(|e| self.w5ccost1_sneaked_lki(*e).is_some())
            .collect();
        self.w5ccost1.sneaked = kept;
        self.w5ccost1.sneaked.push((card, zcc, turn));
        self.obj_mut(card).tapped = true;
        let multi = self.multi_combat_now();
        if let Some(c) = self.combat.as_mut() {
            c.attackers.push(card);
            if let Some(w) = walker {
                c.at_planeswalker.push((card, w));
            }
            if let (true, Some(q)) = (multi, player) {
                c.attacked.push((card, q));
            }
        }
    }

    // ---- conditions and counts ----

    /// A sneaked permanent's record, if it's still that permanent, or that permanent has just left the
    /// battlefield (last-known information for its triggers: one zone change, and not back).
    fn w5ccost1_sneaked_lki(&self, e: (ObjId, u32, u32)) -> Option<(ObjId, u32, u32)> {
        let o = self.obj(e.0);
        let here = o.zcc == e.1 && o.zone == Zone::Battlefield;
        let just_left = o.zcc == e.1 + 1 && o.zone != Zone::Battlefield;
        (here || just_left).then_some(e)
    }

    pub(super) fn w5ccost1_condition(&self, c: W5cCost1If, source: ObjId) -> bool {
        let mut records = self
            .w5ccost1
            .sneaked
            .iter()
            .filter(|e| e.0 == source)
            .filter_map(|&e| self.w5ccost1_sneaked_lki(e));
        match c {
            W5cCost1If::SneakCostPaid => records.next().is_some(),
            W5cCost1If::SneakCostPaidThisTurn => records.any(|e| e.2 == self.turn),
        }
    }

    pub(super) fn w5ccost1_count(&self, c: W5cCost1Count, p: PlayerId, source: ObjId) -> i32 {
        match c {
            W5cCost1Count::CreatureTypesAmongYourCreatures => {
                let creatures: Vec<ObjId> = self.creatures(p).collect();
                let every = creatures.iter().any(|&x| {
                    ((self.def_of(x).changeling || self.obj(x).copy_changeling) && !self.lost_abilities(x))
                        || self.maskwood_every_type(x)
                });
                if every {
                    return ALL_CREATURE_TYPES;
                }
                let mut types: Vec<&str> = Vec::new();
                for &x in &creatures {
                    for s in &self.def_of(x).subtypes {
                        let s = s.as_str();
                        if !types.contains(&s)
                            && !NONCREATURE_SUBTYPES.contains(&s)
                            && creatures.iter().any(|&y| self.has_subtype(y, s))
                        {
                            types.push(s);
                        }
                    }
                }
                types.len() as i32
            }
            W5cCost1Count::AtMost(inner, cap) => self.w3ca_count_now(inner, p, source).min(cap),
            W5cCost1Count::CardLeftYourGraveyardThisTurn => i32::from(self.graveyard_left_this_turn[p]),
        }
    }
}
