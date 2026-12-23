//! Push 4 lane "scope": more for groups of permanents, on top of lane P5's tests ([`P5Is`],
//! game/w4c_p5.rs).
//!
//! - Effects on a group ([`W4cScopeEffect`]): exile it, draw a card for each of it, take hexproof
//!   and shroud from it for the turn ("lose ... and can't have ...").
//! - "Whenever a [group] attacks" (`When::W4cScopeGroupAttacks`): once for each such attacker, which
//!   is the item's `extra` with its zone-change count as the `amount`.
//! - A card's own statics ([`W4cScopeExt`]): protection from artifacts while it's untapped, or from
//!   its chosen color, and "Creatures enter tapped."
//! - A creature's base power and toughness as the rules see it ([`Game::w4c_scope_base_pt`]), its
//!   `*` included.
//!
//! Every hook in the engine waits for a flag in [`W4cScopeState`] (or for its list to have an entry),
//! set only by a card that uses this lane, so any other game runs exactly as before.

use super::w4c_p5::P5Is;
use super::*;

/// What a card's own protection is from ([`W4cScopeExt::protection`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cScopeFrom {
    /// "As long as this creature is untapped, it has protection from artifacts" (Pristine Angel).
    ArtifactsWhileUntapped,
    /// "This creature has protection from the chosen color." (Voice of All: `Object::chosen_color`)
    ChosenColor,
}

/// A card's static text, in `ManaExt::w4c_scope`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cScopeExt {
    pub protection: Option<W4cScopeFrom>,
    /// "Creatures enter tapped.", anyone's (False Floor).
    pub creatures_enter_tapped: bool,
    /// "[Group] has protection from ..." (game/w4c_scope2.rs).
    pub shield: Option<&'static super::w4c_scope2::W4cShield>,
    /// "Non-Horror creatures with slime counters on them lose all abilities and have base power and
    /// toughness 2/2." (Sludge Monster; game/w4c_scope2.rs)
    pub sludge: bool,
}

/// This lane's effects (`Effect::LaneW4cScope`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cScopeEffect {
    /// Exile the graveyard card in `slot`. If it was a creature card, create a `def` token.
    ExileCardTokenIfCreature { slot: u8, def: usize },
    /// Exile the group, all at once.
    ExileGroup(&'static [P5Is]),
    /// Draw a card for each of the group.
    DrawPer(&'static [P5Is]),
    /// The attacker of `When::W4cScopeGroupAttacks` gets +P/+T until end of turn.
    PumpAttacker { power: i32, toughness: i32 },
    /// Until end of turn, the group loses hexproof and shroud and can't have them. The group is
    /// fixed as this resolves (CR 611.2c). "Hexproof from [quality]" goes too (CR 702.11).
    NoHexproofOrShroud(&'static [P5Is]),
    /// Lane scope2's effects (game/w4c_scope2.rs).
    Two(super::w4c_scope2::W4cScope2Effect),
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cScopeState {
    /// Some object has been a card with [`W4cScopeExt::protection`].
    pub protects: bool,
    /// Some object has been a card with [`W4cScopeExt::creatures_enter_tapped`].
    pub floor: bool,
    /// Some object has been a card with `When::W4cScopeGroupAttacks`.
    pub attacks: bool,
    /// Creatures that can't have hexproof or shroud: (object, zone-change count, turn).
    pub hexless: Vec<(ObjId, u32, u32)>,
}

/// Cards and tokens with `*` for power or toughness that the engine keeps as a printed 0 plus a
/// bonus. The bonus is part of their base power and toughness (CR 604.3, 613.4a). The cards whose
/// `*` is lane A's (`W3cAExt::cda`) need no entry: `Game::base_pt` has it. The last three are tokens.
/// tests/w4_c_scope.rs checks every supported `*` card against this list.
const STARS: [&str; 61] = [
    "Adeline, Resplendent Cathar",
    "Ashaya, Soul of the Wild",
    "Barrowgoyf",
    "Beanstalk Giant // Fertile Footsteps",
    "Body of Knowledge",
    "Bronze Guardian",
    "Broodstar",
    "Brotherhood Vertibird",
    "Consuming Aberration",
    "Cruel Somnophage // Can't Wake Up",
    "Crusader of Odric",
    "Cultivator Colossus",
    "Dakkon Blackblade",
    "Darksteel Juggernaut",
    "Dungrove Elder",
    "Enigma Drake",
    "Esgaroth Garrison",
    "Filigree Attendant",
    "Geist-Honored Monk",
    "Greensleeves, Maro-Sorcerer",
    "Harmonious Grovestrider",
    "Haughty Djinn",
    "Jagged-Scar Archers",
    "Katilda, Dawnhart Martyr // Katilda's Rising Dawn",
    "Lhurgoyf",
    "Lord of Extinction",
    "Lumbering Worldwagon",
    "Lumra, Bellow of the Woods",
    "Malignus",
    "Master of Etherium",
    "Mirkwood Pathmaker",
    "Molimo, Maro-Sorcerer",
    "Mortivore",
    "Multani, Maro-Sorcerer",
    "Necrogoyf",
    "Nighthawk Scavenger",
    "Pack Rat",
    "Polygoyf",
    "Psychosis Crawler",
    "Sandman, Shifting Scoundrel",
    "Seraph of the Masses",
    "Serra Avatar",
    "Sewer Nemesis",
    "Silverwing Squadron",
    "Snow Villiers",
    "Soul of Eternity",
    "Spellheart Chimera",
    "Squawkroaster",
    "Suki, Kyoshi Warrior",
    "Tarmogoyf",
    "Tishana, Voice of Thunder",
    "Titania, Gaea Incarnate",
    "Uchuulon",
    "Ulvenwald Hydra",
    "Wayfaring Temple",
    "Wintermoor Commander",
    "Zendikar Incarnate",
    "Zurgo's Vanguard",
    "Avatar",
    "Spirit Cleric",
    "Treefolk",
];

/// Creatures that get a bonus "for each other [subtype] you control" and are defined with that much
/// less power than printed, plus the bonus for each one, themselves included: (name, the power left
/// out, the subtype). Their base power is the printed one. The Illusion is Minn's token.
/// tests/w4_c_scope.rs compares every supported card with its printed numbers.
const LEFT_OUT: [(&str, i32, &str); 4] = [
    ("Boneclub Berserker", 2, "Goblin"),
    ("Illusion", 1, "Illusion"),
    ("Persistent Marshstalker", 1, "Rat"),
    ("Rat Colony", 1, "Rat"),
];

impl Game {
    /// Sets this lane's flags (called from `note_def_gates`).
    pub(super) fn w4c_scope_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_scope.protects |= d.mana_ext.w4c_scope.protection.is_some();
        self.w4c_scope.floor |= d.mana_ext.w4c_scope.creatures_enter_tapped;
        self.w4c_scope.attacks |= d
            .triggers
            .iter()
            .any(|t| matches!(t.when, When::W4cScopeGroupAttacks(_)));
    }

    /// `id`'s own protection ([`W4cScopeExt::protection`]), while it's a permanent with its abilities.
    fn w4c_scope_protection(&self, id: ObjId) -> Option<W4cScopeFrom> {
        let from = self.def_of(id).mana_ext.w4c_scope.protection?;
        (self.obj(id).zone == Zone::Battlefield && !self.lost_abilities(id)).then_some(from)
    }

    /// Adds protection from `id`'s chosen color to `p` (Voice of All).
    pub(super) fn w4c_scope_protection_colors(&self, id: ObjId, p: &mut [bool; 5]) {
        if self.w4c_scope_protection(id) == Some(W4cScopeFrom::ChosenColor) {
            if let Some(c) = self.obj(id).chosen_color {
                p[c as usize] = true;
            }
        }
    }

    /// Whether `id` has protection from artifacts and `source` is one (Pristine Angel, untapped).
    pub(super) fn w4c_scope_protected(&self, id: ObjId, source: ObjId) -> bool {
        self.w4c_scope_protection(id) == Some(W4cScopeFrom::ArtifactsWhileUntapped)
            && !self.obj(id).tapped
            && self.types_of(source).artifact
    }

    /// Whether `id`, entering the battlefield, is a creature that enters tapped (False Floor).
    pub(super) fn w4c_scope_enters_tapped(&self, id: ObjId) -> bool {
        self.w4c_scope.floor
            && self.types_of(id).creature
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).mana_ext.w4c_scope.creatures_enter_tapped && !self.lost_abilities(x))
    }

    /// Whether `id` can't have hexproof or shroud this turn (Arcane Lighthouse).
    pub(super) fn w4c_scope_hexless(&self, id: ObjId) -> bool {
        self.w4c_scope
            .hexless
            .iter()
            .any(|&(x, zcc, turn)| x == id && zcc == self.obj(id).zcc && turn == self.turn)
    }

    /// `When::W4cScopeGroupAttacks`, as attackers are declared (CR 508.3a).
    pub(super) fn w4c_scope_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for src in self.battlefield.clone() {
            if self.lost_abilities(src) {
                continue;
            }
            let you = self.obj(src).controller;
            let whens: Vec<When> = self.def_of(src).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let When::W4cScopeGroupAttacks(who) = w else {
                    continue;
                };
                for &a in &attackers {
                    if who.iter().all(|&t| self.w4c_p5_is(t, a, src, you, true)) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(a),
                            amount: self.obj(a).zcc as i32,
                            ..Game::casting(src, you)
                        });
                    }
                }
            }
        }
    }

    /// The base power and toughness of a permanent (CR 613.4a-b): `Game::base_pt`, with what its `*`
    /// is now, which `base_pt` leaves out for the cards in [`STARS`].
    pub fn w4c_scope_base_pt(&self, id: ObjId) -> (i32, i32) {
        if self.w4c_scope2.sludge {
            if let Some(pt) = self.w4c_scope2_slimed_pt(id) {
                return pt; // Sludge Monster (game/w4c_scope2.rs)
            }
        }
        if let Some(pt) = self.ability_loss(id).filter(|_| !self.loses_abilities_only(id)) {
            return pt; // an Aura that takes its abilities and sets both
        }
        let (power, toughness) = self.base_pt(id);
        let (o, d) = (self.obj(id), self.def_of(id));
        // The card as copied, so that a copy with another name is still known.
        let star = STARS.contains(&self.defs[o.def].name.as_str()) && !self.lost_abilities(id);
        let left_out = self.w4c_scope_left_out(id);
        if !star && left_out == 0 {
            return (power, toughness);
        }
        // An effect that sets both replaces the `*`, whatever it sets them to.
        let set = o.animated.is_some()
            || o.copy_base_pt.is_some()
            || self.type_changes(id).any(|c| c.base_pt.is_some())
            || self.eot_creature(id).is_some()
            || self.attached_base_pt(id).is_some()
            || self.bello_animates(id)
            || (self.w4ty.on && self.w4ty_base(id).is_some())
            || (self.lppd.godhead && self.lppd_base_one_one(id))
            || (self.grpc.on && self.grpc_base_pt(id).is_some())
            || (self.lppb.g13.gallery_seen && self.g13_gallery_pt(id).is_some());
        if set {
            return (power, toughness);
        }
        if left_out > 0 {
            return (power + if power == d.power { left_out } else { 0 }, toughness);
        }
        // So does one that sets only the toughness.
        let toughness_set = self.lpn_set_toughness(id).is_some()
            || self
                .opponents_permanents(o.controller)
                .any(|x| self.def_of(x).opponents_creatures_base_toughness_one && !self.lost_abilities(x));
        let star = self.w4c_scope_star(id);
        (
            power + if power == d.power { star.0 } else { 0 },
            toughness
                + if toughness == d.toughness && !toughness_set {
                    star.1
                } else {
                    0
                },
        )
    }

    /// The printed power that `id`'s definition leaves out ([`LEFT_OUT`]): 0 for any other card, and
    /// for a copy with another power (CR 707.9b). It's no ability, so losing its abilities changes
    /// nothing here.
    fn w4c_scope_left_out(&self, id: ObjId) -> i32 {
        let card = &self.defs[self.obj(id).def];
        let Some(&(_, n, kind)) = LEFT_OUT.iter().find(|e| e.0 == card.name) else {
            return 0;
        };
        // Other Illusion tokens have no such bonus.
        let counts = card.statics.iter().any(|s| {
            s.scope == Scope::This && s.power == n && s.scale == Some(Scale::PerYouControlSubtype(kind))
        });
        if counts && self.def_of(id).power == card.power {
            n
        } else {
            0
        }
    }

    /// What `power` and `toughness` add for the `*` of a card in [`STARS`].
    fn w4c_scope_star(&self, id: ObjId) -> (i32, i32) {
        let d = self.def_of(id);
        let p = self.obj(id).controller;
        let mut both = self.grpd12_pt_bonus(id); // Barrowgoyf
        if d.pt_opponents_graveyards {
            both += self
                .opponents(p)
                .map(|q| self.players[q].graveyard.len() as i32)
                .sum::<i32>();
        }
        if d.pt_lands {
            both += self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32;
        }
        if d.pt_hand_size {
            both += self.players[p].hand.len() as i32;
        }
        if d.pt_half_highest_opponent_life {
            let life = self.opponents(p).map(|q| self.players[q].life).max();
            both += (life.unwrap_or(0).max(0) + 1) / 2;
        }
        if d.lp_q.pt_controller_life {
            both += self.players[p].life;
        }
        if d.pt_per_graveyard_creature {
            both += self.players[p]
                .graveyard
                .iter()
                .filter(|&&c| self.types_of(c).creature)
                .count() as i32;
        }
        let (mut power, mut toughness) = (both + self.lpv_power_bonus(id), both); // Nighthawk Scavenger
        for s in self.statics_on(id) {
            if s.scope == Scope::This && s.scale.is_some() {
                power += s.power;
                toughness += s.toughness;
            }
        }
        (power, toughness)
    }

    pub(super) fn w4c_scope_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cScopeEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cScopeEffect::ExileCardTokenIfCreature { slot, def } => {
                let Some(card) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let creature = self.types_of(card).creature;
                self.move_to(card, Zone::Exile);
                if creature {
                    self.create_token(p, def);
                }
            }
            W4cScopeEffect::ExileGroup(who) => {
                for id in self.w4c_p5_group(who, src, p) {
                    self.move_to(id, Zone::Exile);
                }
            }
            W4cScopeEffect::DrawPer(who) => {
                let n = self.w4c_p5_group(who, src, p).len() as u32;
                self.draws_with_dredge(vec![(p, n)], false); // as `Effect::Draw`
            }
            W4cScopeEffect::Two(e) => self.w4c_scope2_effect(item, e),
            W4cScopeEffect::PumpAttacker { power, toughness } => {
                let same = |&x: &ObjId| {
                    self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc as i32 == item.amount
                };
                if let Some(id) = item.extra.filter(same) {
                    self.w4c_p5_until_eot(vec![id], power, toughness, Keywords::NONE);
                }
            }
            W4cScopeEffect::NoHexproofOrShroud(who) => {
                let turn = self.turn;
                self.w4c_scope.hexless.retain(|e| e.2 == turn);
                for id in self.w4c_p5_group(who, src, p) {
                    let zcc = self.obj(id).zcc;
                    self.w4c_scope.hexless.push((id, zcc, turn));
                }
            }
        }
    }
}
