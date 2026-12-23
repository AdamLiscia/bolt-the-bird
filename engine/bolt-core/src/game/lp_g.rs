//! Lane G, The Gitrog Monster (NL 305): the pieces its cards need. Each is reached only through
//! these cards' effects (`Effect::LaneLpG`), the decisions they ask, their own `ZonesExt` flags,
//! `StaticCondition::LpGLandCardsInGraveyardAtLeast` and `When::LpGLandYouControlToGraveyardFromBattlefield`,
//! so no other card's behaviour depends on them.
//!
//! - Culling Ritual (`LpGEffect::CullingRitual`): one mana that can be {B} or {G} per permanent
//!   destroyed.
//! - Glacial Chasm: cumulative upkeep paid in life (`LpGEffect::CumulativeUpkeepPayLife`,
//!   `Decision::LpGPayLifeUpkeep`); "Creatures you control can't attack." (in `attack_candidates`)
//!   and "Prevent all damage that would be dealt to you." (in `deal_damage`), both through an
//!   empty static so the checks read only `Game::static_sources`.
//! - Life from the Loam: dredge on the card itself (`ZonesExt::lpg_dredge`, in `dredge_options`).
//! - Nissa, Resurgent Animist (`LpGEffect::NissaSecondResolutionReveal`).
//! - Rain of Filth (`LpGEffect::LandsGainSacrificeForBlackThisTurn`, `LpGState::rain_of_filth`):
//!   the lands you control as it resolves (CR 611.2c) gain "Sacrifice this land: Add {B}." until
//!   end of turn, through `Game::borrowed_activated`.
//! - Realms Uncharted (`LpGEffect::RealmsUncharted`, `Decision::LpGRealmsSearch`,
//!   `Decision::LpGRealmsOpponentChooses`).
//! - Squandered Resources (`LpGEffect::AddManaSacrificedLandCouldProduce`).
//! - Titania, Protector of Argoth's land trigger (`When::LpGLandYouControlToGraveyardFromBattlefield`,
//!   fired in `zone_triggers_once`).
//! - Constant Mists's "Buyback—Sacrifice a land." (`CardDef::buyback_sacrifice` with "Land", read
//!   by `Game::lpg_buyback_victim`).

use super::*;
use crate::effect::LpGEffect;

/// Lane G's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpGState {
    /// Rain of Filth: (land, its zcc, the turn) for each land that has "Sacrifice this land: Add
    /// {B}." until that turn ends.
    pub rain_of_filth: Vec<(ObjId, u32, u32)>,
}

/// Rain of Filth's granted "Sacrifice this land: Add {B}." (a mana ability).
fn rain_of_filth_ability() -> &'static Activated {
    static A: std::sync::OnceLock<Activated> = std::sync::OnceLock::new();
    A.get_or_init(|| Activated {
        sacrifice_self: true,
        ability: Ability::new(
            Vec::new(),
            vec![Effect::AddMana {
                color: crate::Color::Black,
                n: 1,
            }],
        ),
        ..Activated::default()
    })
}

impl Game {
    pub(super) fn lpg_effect(&mut self, item: &StackItem, e: LpGEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpGEffect::CullingRitual => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land && self.def_of(x).cost.mana_value() <= 2)
                    .collect();
                let mut destroyed = 0;
                for x in doomed {
                    self.destroy(x);
                    if self.obj(x).zone != Zone::Battlefield {
                        destroyed += 1;
                    }
                }
                for _ in 0..destroyed {
                    let either = ManaSource::of(&[crate::Color::Black, crate::Color::Green]);
                    self.players[p].pool.push(either);
                }
            }
            LpGEffect::CumulativeUpkeepPayLife(n) => {
                if self.obj(src).zone != Zone::Battlefield {
                    return;
                }
                self.obj_mut(src).kind_counters += 1; // an age counter
                self.counters_placed(p, 1);
                let age = self.obj(src).kind_counters.max(0);
                self.ask(
                    p,
                    Decision::LpGPayLifeUpkeep {
                        life: n.saturating_mul(age),
                        source: src,
                    },
                );
            }
            LpGEffect::NissaSecondResolutionReveal => {
                let turn = self.turn;
                let o = self.obj_mut(src);
                o.resolved_this_turn = if o.resolved_this_turn.0 == turn {
                    (turn, o.resolved_this_turn.1 + 1)
                } else {
                    (turn, 1)
                };
                if o.resolved_this_turn.1 != 2 {
                    return;
                }
                let mut revealed = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[p].library.last() {
                    self.players[p].library.pop();
                    if self.has_subtype(c, "Elf") || self.has_subtype(c, "Elemental") {
                        found = Some(c);
                        break;
                    }
                    revealed.push(c);
                }
                if let Some(c) = found {
                    self.players[p].library.push(c);
                    self.move_to(c, Zone::Hand);
                }
                self.rng.shuffle(&mut revealed);
                for c in revealed {
                    self.players[p].library.insert(0, c);
                }
            }
            LpGEffect::RealmsUncharted => self.lpg_realms_next(p, Vec::new()),
            LpGEffect::AddManaSacrificedLandCouldProduce => {
                let Some(v) = item.extra else {
                    return;
                };
                let m = self.land_could_produce(v);
                if m.colors.iter().any(|&c| c) || m.colorless {
                    self.players[p].pool.push(m);
                }
            }
            LpGEffect::LandsGainSacrificeForBlackThisTurn => {
                let turn = self.turn;
                self.lpg.rain_of_filth.retain(|e| e.2 == turn);
                let lands: Vec<(ObjId, u32, u32)> = self
                    .permanents(p)
                    .filter(|&l| self.types_of(l).land)
                    .map(|l| (l, self.obj(l).zcc, turn))
                    .collect();
                self.lpg.rain_of_filth.extend(lands);
            }
        }
    }

    /// The answers to lane G's decisions (`p` decides).
    pub(super) fn lpg_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpGPayLifeUpkeep { life, .. } => {
                if self.players[p].life >= *life {
                    vec![Action::Yes, Action::No]
                } else {
                    vec![Action::No]
                }
            }
            Decision::LpGRealmsSearch { found } => {
                let mut v: Vec<Action> = self
                    .lpg_realms_candidates(p, found)
                    .into_iter()
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            Decision::LpGRealmsOpponentChooses { found, chosen, .. } => found
                .iter()
                .copied()
                .filter(|c| !chosen.contains(c))
                .map(Action::Pick)
                .collect(),
            _ => unreachable!("not a lane G decision: {d:?}"),
        }
    }

    pub(super) fn lpg_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match d {
            Decision::LpGPayLifeUpkeep { life, source } => {
                if a == Action::Yes {
                    self.pay_life(p, life); // paying life is losing it (CR 119.4)
                } else if self.obj(source).zone == Zone::Battlefield
                    && self.obj(source).controller == p
                    && !self.cant_be_sacrificed(source)
                {
                    // Not one that somebody else controls by now (CR 701.21a).
                    self.move_to(source, Zone::Graveyard);
                    self.sacrificed(source, p);
                }
            }
            Decision::LpGRealmsSearch { mut found } => match a {
                Action::Pick(c) => {
                    found.push(c);
                    self.lpg_realms_next(p, found);
                }
                _ => self.lpg_realms_found(p, found),
            },
            Decision::LpGRealmsOpponentChooses {
                caster,
                found,
                mut chosen,
            } => {
                if let Action::Pick(c) = a {
                    chosen.push(c);
                }
                if chosen.len() < 2 {
                    self.ask(
                        p,
                        Decision::LpGRealmsOpponentChooses {
                            caster,
                            found,
                            chosen,
                        },
                    );
                } else {
                    self.lpg_realms_finish(caster, found, chosen);
                }
            }
            _ => unreachable!("not a lane G decision: {d:?}"),
        }
    }

    /// Realms Uncharted's choices: land cards in `p`'s library named differently from each `found`
    /// card.
    fn lpg_realms_candidates(&self, p: PlayerId, found: &[ObjId]) -> Vec<ObjId> {
        self.players[p]
            .library
            .iter()
            .copied()
            .filter(|&c| {
                let d = self.def_of(c);
                d.types.land && !found.contains(&c) && !found.iter().any(|&f| self.def_of(f).name == d.name)
            })
            .collect()
    }

    /// Asks for the next Realms Uncharted card, or finishes the search (four found, or nothing more
    /// to find).
    fn lpg_realms_next(&mut self, p: PlayerId, found: Vec<ObjId>) {
        if found.len() >= 4 || self.lpg_realms_candidates(p, &found).is_empty() {
            self.lpg_realms_found(p, found);
        } else {
            self.ask(p, Decision::LpGRealmsSearch { found });
        }
    }

    /// The cards are revealed; an opponent chooses two of them (all of them, if two or fewer).
    fn lpg_realms_found(&mut self, p: PlayerId, found: Vec<ObjId>) {
        if found.len() <= 2 {
            let chosen = found.clone();
            self.lpg_realms_finish(p, found, chosen);
        } else {
            let d = Decision::LpGRealmsOpponentChooses {
                caster: p,
                found,
                chosen: Vec::new(),
            };
            self.opponent_then(p, AfterChoice::Ask(Box::new(d))); // "an opponent" p chooses
        }
    }

    /// "Put the chosen cards into your graveyard and the rest into your hand. Then shuffle."
    fn lpg_realms_finish(&mut self, p: PlayerId, found: Vec<ObjId>, chosen: Vec<ObjId>) {
        for &c in &found {
            if self.obj(c).zone != Zone::Library {
                continue;
            }
            if chosen.contains(&c) {
                self.move_to(c, Zone::Graveyard);
            } else {
                self.move_to(c, Zone::Hand);
            }
        }
        self.shuffle_library(p);
    }

    /// The land cards in `p`'s graveyard (Elvish Reclaimer's condition).
    pub(super) fn lpg_land_cards_in_graveyard(&self, p: PlayerId) -> usize {
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.land)
            .count()
    }

    /// A Glacial Chasm-style flag on a permanent `p` controls (its static is listed in
    /// `static_sources`).
    fn lpg_controls_flag(&self, p: PlayerId, flag: impl Fn(&crate::card::ZonesExt) -> bool) -> bool {
        self.static_sources.iter().any(|&x| {
            let o = self.obj(x);
            o.zone == Zone::Battlefield
                && o.controller == p
                && flag(&self.def_of(x).zones)
                && !self.lost_abilities(x)
        })
    }

    /// Glacial Chasm: "Creatures you control can't attack."
    pub(super) fn lpg_creatures_cant_attack(&self, p: PlayerId) -> bool {
        self.lpg_controls_flag(p, |z| z.lpg_your_creatures_cant_attack)
    }

    /// Glacial Chasm: "Prevent all damage that would be dealt to you."
    pub(super) fn lpg_damage_to_you_prevented(&self, p: PlayerId) -> bool {
        self.lpg_controls_flag(p, |z| z.lpg_prevent_damage_to_you)
    }

    /// Rain of Filth's granted ability, if `id` has it now.
    pub(super) fn lpg_granted_activated(&self, id: ObjId) -> Option<&'static Activated> {
        if self.lpg.rain_of_filth.is_empty() {
            return None;
        }
        let o = self.obj(id);
        let turn = self.turn;
        (o.zone == Zone::Battlefield
            && self
                .lpg
                .rain_of_filth
                .iter()
                .any(|&(l, zcc, t)| l == id && zcc == o.zcc && t == turn))
        .then(rain_of_filth_ability)
    }

    /// Cards in `p`'s graveyard with dredge of their own (Life from the Loam), with their dredge
    /// number, offered only when `p`'s library has at least that many cards (CR 702.52b).
    pub(super) fn lpg_own_dredge_options(&self, p: PlayerId) -> Vec<(ObjId, u8)> {
        let library = self.players[p].library.len();
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .map(|c| (c, self.def_of(c).zones.lpg_dredge))
            .filter(|&(_, n)| n > 0 && library >= n as usize)
            .collect()
    }

    /// Buyback's sacrifice (`CardDef::buyback_sacrifice`): a permanent with that subtype, or with
    /// "Land" any land (Constant Mists: "Sacrifice a land").
    pub(super) fn lpg_buyback_victim(&self, x: ObjId, sub: &str) -> bool {
        if sub == "Land" {
            self.types_of(x).land
        } else {
            self.has_subtype(x, sub)
        }
    }
}
