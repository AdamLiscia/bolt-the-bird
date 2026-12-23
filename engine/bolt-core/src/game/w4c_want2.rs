//! Cards push 4, core lane want2: planeswalker pieces.
//!
//! - Ajani Unrelenting: "Whenever you activate a loyalty ability" (CR 606.2), as its cost is paid, so
//!   the trigger resolves before the ability itself (CR 603.3b). "Each creature except for tokens you
//!   control."
//! - Liliana the Faultless: "Whenever another creature or planeswalker you control enters."
//! - Tomik, Orzhov Lawmage: "No more than one creature can attack this planeswalker each combat." for
//!   his controller's planeswalkers. A restriction on declaring attackers (CR 508.1c): a creature put
//!   onto the battlefield attacking (CR 508.4c) or attacking something else later (CR 508.7b)
//!   isn't affected. A creature that must attack comes first for the one place (CR 508.1d,
//!   [`Game::want2_attack_requirements`], which Crawlspace's limit uses too).
//! - Gideon, Ally of Zendikar: "Prevent all damage that would be dealt to him this turn." (CR 615.1),
//!   for the object he was (CR 400.7), creature or not.
//! - Emblems with "Creatures you control get +N/+N" (CR 114.4, 613.4c), each counted.

use super::*;

/// A card's lane want2 pieces (see [`crate::card::ManaExt::w4c_want2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant2Ext {
    /// "Planeswalkers you control have 'No more than one creature can attack this planeswalker each
    /// combat.'"
    pub one_attacker_per_walker: bool,
}

/// Lane want2's trigger events.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant2When {
    /// "Whenever you activate a loyalty ability".
    YouActivateLoyalty,
    /// "Whenever another creature or planeswalker you control enters".
    AnotherCreatureOrPlaneswalkerYouControlEnters,
}

/// Lane want2's effects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant2Effect {
    /// "Prevent all damage that would be dealt to [the source] this turn."
    PreventDamageToSource,
    /// "[The source] deals N damage to each creature except for tokens you control."
    DamageEachCreatureExceptYourTokens(i32),
    /// The rest of the ability does nothing if its source left and came back: "Gideon becomes ..."
    /// isn't about the new object (CR 400.7).
    StopIfSourceIsNew,
}

/// Lane want2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant2State {
    /// A card with a [`W4cWant2When`] or [`W4cWant2Ext`] piece is or was in this game
    /// (`Game::note_def_gates`).
    pub on: bool,
    /// Permanents whose damage is prevented: (it, its zone-change count, the turn).
    pub prevented: Vec<(ObjId, u32, u32)>,
}

impl Game {
    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn want2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.want2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.mana_ext.w4c_want2 != W4cWant2Ext::default()
                || f.triggers.iter().any(|t| matches!(t.when, When::W4cWant2(_)))
        });
    }

    /// `p` activated a loyalty ability.
    pub(super) fn want2_loyalty_activated(&mut self, p: PlayerId) {
        self.fire(p, When::W4cWant2(W4cWant2When::YouActivateLoyalty), None);
    }

    /// `id` entered the battlefield.
    pub(super) fn want2_entered(&mut self, id: ObjId) {
        let t = self.types_of(id);
        if t.creature || t.planeswalker {
            let when = When::W4cWant2(W4cWant2When::AnotherCreatureOrPlaneswalkerYouControlEnters);
            self.fire(self.obj(id).controller, when, Some(id));
        }
    }

    /// Whether planeswalker `w` can't be declared as attacked by one more creature this combat.
    pub(super) fn want2_walker_full(&self, w: ObjId) -> bool {
        self.want2.on && self.want2_attacked(w) && self.want2_one_attacker(w)
    }

    fn want2_attacked(&self, w: ObjId) -> bool {
        self.combat
            .as_ref()
            .is_some_and(|c| c.at_planeswalker.iter().any(|e| e.1 == w))
    }

    /// "No more than one creature can attack this planeswalker each combat."
    fn want2_one_attacker(&self, w: ObjId) -> bool {
        self.types_of(w).planeswalker
            && !self.lost_abilities(w)
            && self
                .permanents(self.obj(w).controller)
                .any(|x| self.def_of(x).mana_ext.w4c_want2.one_attacker_per_walker && !self.lost_abilities(x))
    }

    /// Whether a permanent on the battlefield limits how many creatures can attack something: Tomik,
    /// Crawlspace.
    fn want2_attack_limited(&self) -> bool {
        (self.want2.on || self.lppb.crawl_seen)
            && self.battlefield.iter().any(|&x| {
                let d = self.def_of(x);
                (d.mana_ext.w4c_want2.one_attacker_per_walker || d.lp_pb.at_most_two_attack_you)
                    && !self.lost_abilities(x)
            })
    }

    /// How many more creatures can be declared attacking player `q`, or `w`, a planeswalker or battle
    /// (CR 508.1c). None: any number.
    fn want2_places_left(&self, q: PlayerId, w: Option<ObjId>) -> Option<usize> {
        if let Some(w) = w {
            return (self.want2.on && self.want2_one_attacker(w))
                .then(|| 1 - usize::from(self.want2_attacked(w)));
        }
        let crawlspace = self.lppb.crawl_seen
            && self
                .permanents(q)
                .any(|x| self.def_of(x).lp_pb.at_most_two_attack_you && !self.lost_abilities(x));
        crawlspace.then(|| {
            let attacking = self.combat.as_ref().map_or(0, |c| {
                c.attackers
                    .iter()
                    .filter(|&&a| {
                        !c.at_planeswalker.iter().any(|e| e.0 == a) && self.defending_player(a) == q
                    })
                    .count()
            });
            2usize.saturating_sub(attacking)
        })
    }

    /// CR 508.1d with a limit on the attackers of a player or planeswalker (CR 508.1c): `v`, the
    /// attack moves of `p`, keeps those after which as many requirements can still be obeyed as
    /// before, and `FinishAttacks` only once no more can be. So a creature that needn't attack can't
    /// take the last place of one that must and has no other attack. A requirement never asks for a
    /// cost: attacks with an attack tax aren't counted for it, and stay allowed.
    pub(super) fn want2_attack_requirements(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.want2_attack_limited() {
            return;
        }
        let multi = self.multi_combat_now();
        // (the creature, the defending player, the planeswalker or battle)
        let of = |a: &Action| -> Option<(ObjId, PlayerId, Option<ObjId>)> {
            match *a {
                Action::Attack(c) => Some((c, self.defender_of(p), None)),
                Action::AttackPlayer(c, q) => Some((c, q, None)),
                Action::AttackPlaneswalker(c, w) if multi => Some((c, self.attacked_through(w), Some(w))),
                Action::AttackPlaneswalker(c, w) => Some((c, self.defender_of(p), Some(w))),
                _ => None,
            }
        };
        // What can be attacked: (the player, the permanent, the places left, whether it's free).
        let mut targets: Vec<(PlayerId, Option<ObjId>, Option<usize>, bool)> = Vec::new();
        for (_, q, w) in v.iter().filter_map(of) {
            if targets.iter().any(|t| (t.0, t.1) == (q, w)) {
                continue;
            }
            let free = w.is_some_and(|w| self.types_of(w).battle)
                || self.as_defender(q, |g| {
                    g.attack_tax(q, w.is_some()) == 0
                        && g.lptax_attack_pips(p, w.is_some()) == 0
                        && g.g5_life_tax() == 0 // Sivitri (game/grow5.rs)
                });
            targets.push((q, w, self.want2_places_left(q, w), free));
        }
        let target = |q: PlayerId, w: Option<ObjId>| targets.iter().position(|t| (t.0, t.1) == (q, w));
        // The creatures that must attack, with a free attack: those whose free attacks all have a
        // limit, with these attacks. The others always find one.
        let forced = self.must_attack_turn[p] == self.turn && self.turn > 0;
        let mut needy: Vec<(ObjId, Vec<usize>)> = Vec::new();
        let mut unmet = false;
        for c in self.creatures(p) {
            if !(self.def_of(c).must_attack || forced || self.is_goaded(c) || self.mpmb_must_attack(c)) {
                continue;
            }
            let free: Vec<usize> = v
                .iter()
                .filter_map(of)
                .filter(|m| m.0 == c)
                // Chaos Dragon's bar comes off the list only after this (game/w3c_g.rs).
                .filter(|&(_, q, w)| w.is_some_and(|w| self.types_of(w).battle) || !self.w3cg_barred(c, q))
                .filter_map(|(_, q, w)| target(q, w))
                .filter(|&t| targets[t].3)
                .collect();
            unmet |= !free.is_empty();
            if !free.is_empty() && free.iter().all(|&t| targets[t].2.is_some()) {
                needy.push((c, free));
            }
        }
        if !needy.is_empty() {
            let places: Vec<usize> = targets.iter().map(|t| t.2.unwrap_or(0)).collect();
            let most = want2_most_placed(&needy, None, &places);
            v.retain(|a| {
                let Some((c, q, w)) = of(a) else {
                    return true;
                };
                let Some(t) = target(q, w).filter(|&t| places[t] > 0) else {
                    return true; // no limit
                };
                let mut left = places.clone();
                left[t] -= 1;
                let own = needy.iter().any(|e| e.0 == c);
                want2_most_placed(&needy, Some(c), &left) + usize::from(own) >= most
            });
        }
        if unmet {
            v.retain(|a| *a != Action::FinishAttacks);
        } else if !v.contains(&Action::FinishAttacks) {
            v.push(Action::FinishAttacks);
        }
    }

    /// Whether `Action::Attack(c)` (no choice of a player to attack) isn't offered because of a limit
    /// on the attackers of the defending player.
    pub(super) fn want2_attack_refused(&self, c: ObjId) -> bool {
        !self.attacking_planeswalker
            && !self.multi_combat_now()
            && self.want2_attack_limited()
            && !self.legal_actions().contains(&Action::Attack(c))
    }

    /// Whether damage to `target` is prevented this turn.
    pub(super) fn want2_prevents_damage_to(&self, target: Target) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        let o = self.obj(id);
        o.zone == Zone::Battlefield && self.want2.prevented.contains(&(id, o.zcc, self.turn))
    }

    /// What the emblems of its controller add to creature `id`'s power and toughness.
    pub(super) fn want2_emblem_bonus(&self, id: ObjId) -> i32 {
        if self.emblems.is_empty() {
            return 0;
        }
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return 0;
        }
        self.emblems
            .iter()
            .filter(|e| e.0 == o.controller)
            .map(|e| match e.1 {
                EmblemKind::W4cWant2YourCreaturesGet(n) => n,
                _ => 0,
            })
            .sum()
    }

    pub(super) fn want2_effect(&mut self, item: &StackItem, e: W4cWant2Effect) {
        let src = item.source;
        match e {
            W4cWant2Effect::PreventDamageToSource => {
                let turn = self.turn;
                self.want2.prevented.retain(|p| p.2 == turn);
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let zcc = self.obj(src).zcc;
                    self.want2.prevented.push((src, zcc, turn));
                }
            }
            W4cWant2Effect::StopIfSourceIsNew => {
                if !self.still_same_source(item) {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            W4cWant2Effect::DamageEachCreatureExceptYourTokens(n) => {
                let hit: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .filter(|&c| !(self.is_token(c) && self.obj(c).controller == item.controller))
                    .collect();
                for c in hit {
                    self.deal_damage(src, Target::Object(c), n);
                }
            }
        }
    }
}

/// The most creatures of `needy` (each with the targets it can attack), without `skip`, that can
/// attack at the same time, with this many places at each target.
fn want2_most_placed(needy: &[(ObjId, Vec<usize>)], skip: Option<ObjId>, places: &[usize]) -> usize {
    /// Finds a place for `i`, moving others to another of their targets if needed.
    fn place(
        i: usize,
        needy: &[(ObjId, Vec<usize>)],
        places: &[usize],
        placed: &mut [Vec<usize>],
        tried: &mut [bool],
    ) -> bool {
        for &t in &needy[i].1 {
            if std::mem::replace(&mut tried[t], true) {
                continue;
            }
            if placed[t].len() < places[t] {
                placed[t].push(i);
                return true;
            }
            for k in 0..placed[t].len() {
                if place(placed[t][k], needy, places, placed, tried) {
                    placed[t][k] = i;
                    return true;
                }
            }
        }
        false
    }
    let all: usize = places.iter().sum();
    let mut placed = vec![Vec::new(); places.len()];
    let mut n = 0;
    for i in 0..needy.len() {
        if n == all {
            break;
        }
        if Some(needy[i].0) != skip && place(i, needy, places, &mut placed, &mut vec![false; places.len()]) {
            n += 1;
        }
    }
    n
}
