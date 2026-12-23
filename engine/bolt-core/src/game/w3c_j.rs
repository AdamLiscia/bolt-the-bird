//! Push 3 core, lane J: sneak on permanent spells (CR 702.190).
//!
//! "Sneak [cost]: any time you could cast an instant during your declare blockers step, you may cast
//! this spell by paying [cost] and returning an unblocked creature you control to its owner's hand
//! rather than paying its mana cost. A permanent spell cast this way enters tapped and attacking the
//! same player, planeswalker or battle as the returned creature."
//!
//! Everything here is behind [`W3cJState::on`], set only once a card with a [`W3cJExt`] piece is an
//! object in the game; the printed cost stays in `LpPbExt::sneak`. The instants and sorceries that
//! had sneak before this lane don't set [`W3cJExt::sneak`] and keep the path in game/lp_pb.rs.
//!
//! - **The cast** is `Action::CastWith(card, attacker)`, one per unblocked attacker, during the
//!   active player's declare blockers step. If there's more than one way to do it (modes, a kicker,
//!   a second sneak cost, which permission is used), `Decision::W3cJCastAs` asks before the cast.
//! - **The price** comes from [`W3cJState::casting`], read by `Game::spell_cost`; taxes, reductions
//!   and commander tax apply on top (CR 118.9d).
//! - **The return** is paid in `finish_cast`, once targets are chosen and the mana is paid (CR
//!   601.2b-h): the attacker can be a target, and an untapped one can tap for mana first. What it was
//!   attacking is noted just before.
//! - **Entering**: tapped; and a creature joins combat, unblocked, attacking what was noted if that
//!   player is still in the game or that permanent is still there (CR 508.4a), else it's on the
//!   battlefield tapped and not attacking. It was never declared as an attacker, so no "attacks"
//!   trigger fires.
//! - **First strike**: nothing here. Whether there's a first-strike damage step is judged as combat
//!   damage begins (game/w4c_bugs.rs), so a creature that joined by then counts; one that joins during
//!   that step (Shark Shredder's) isn't among its first strikers, so it deals damage in the next.

use super::*;

/// `Action::CastFromGraveyardAs(card, SAMURAI_CAST)`: Leonardo, Sewer Samurai's permission.
pub const SAMURAI_CAST: u8 = 13;

/// Lane J's effects ([`Effect::LaneW3cJ`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cJEffect {
    /// "Return [the card in `slot`] from your graveyard to your hand. If [this]'s sneak cost was paid
    /// this turn, instead return that card to the battlefield." (Karai, Future of the Foot)
    ReturnToHandOrBattlefieldIfSneaked(u8),
    /// "Exile [slot] until this leaves the battlefield. If this's sneak cost was paid, instead exile
    /// [it]." (Turncoat Kunoichi)
    ExileUntilLeavesOrForGoodIfSneaked(u8),
    /// "Destroy [slot]. If an enchantment was destroyed this way, you lose `life` life."
    DestroyLoseLifeIfEnchantment { slot: u8, life: i32 },
    /// "Put [the card in `slot`] onto the battlefield under your control. It enters tapped and
    /// attacking that player", the one the trigger is about (Shark Shredder).
    ReanimateAttackingThatPlayer(u8),
    /// "You may put a creature card and/or a land card from your hand onto the battlefield."
    CreatureAndOrLandFromHand,
    /// "Each player may discard their hand and draw `.0` cards", each asked in turn order.
    EachMayDiscardHandDraw(u8),
    /// "Look at the top `look` cards of your library. Put up to `up_to` creature cards with total mana
    /// value `total` or less from among them onto the battlefield and the rest on the bottom of your
    /// library in a random order." (Michelangelo's Technique)
    TopCreaturesTotalManaValue { look: u8, up_to: u8, total: u32 },
    /// "If this spell's sneak cost was paid, they enter tapped and attacking": the creatures the effect
    /// before this one created (The Last Ronin's Technique). You choose what each one attacks (CR
    /// 508.4).
    CreatedAttackIfSneaked,
}

/// Lane J's static pieces on a card (`ZonesExt::w3c_j`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cJExt {
    /// Its sneak (`LpPbExt::sneak`) is this lane's: a permanent card, or a spell with targets.
    pub sneak: bool,
    /// "Creature cards in your graveyard have sneak {cost}. You may cast creature spells from your
    /// graveyard using their sneak abilities", at Class level 3 (Ninja Teen).
    pub level3_graveyard_sneak: Option<ManaCost>,
    /// "During your turn, you may cast creature spells with power or toughness N or less from your
    /// graveyard", entering with a finality counter (Leonardo, Sewer Samurai).
    pub small_creatures_from_graveyard: Option<i32>,
    /// Its "deals combat damage to a player" triggers are about that player (`StackItem::about`).
    pub about_damaged_player: bool,
}

/// One way to cast a card (`Decision::W3cJCastAs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct W3cJWay {
    /// The sneak cost; `None` for its mana cost.
    pub sneak: Option<ManaCost>,
    /// The mode of a modal spell.
    pub mode: Option<u8>,
    pub kicked: bool,
    pub x: u8,
    /// Cast with the card's own alternative cost, for `CastMode::alt`. A sneak cost another card
    /// gives isn't marked: `alt` would also mean evoke, dash, warp and so on.
    pub printed: bool,
    /// Cast from the graveyard with Leonardo, Sewer Samurai: it enters with a finality counter.
    pub finality: bool,
}

/// What `Decision::W3cJPick` chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cJWhy {
    /// A creature card from your hand, then a land card.
    HandCreature,
    HandLand,
    /// A creature card from the top of your library: how many more, and the mana value left.
    TopCreature {
        left: u8,
        total: u32,
    },
    /// What this creature, which entered attacking, attacks: `ChoosePlayer(q)`, or `Pick` one of
    /// `cards`, a planeswalker or battle. `chosen` are the creatures asked about next.
    Attacks(ObjId),
}

/// What a returned attacker was attacking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cJAttacked {
    /// The player (for a planeswalker or battle: its controller or protector) and that permanent;
    /// `None` if what it was attacking was already gone.
    pub at: Option<(PlayerId, Option<(ObjId, u32)>)>,
    /// The combat it was in: turn, and combat of that turn.
    pub combat: (u32, u8),
}

/// A cast in progress.
#[derive(Clone, Debug)]
pub struct W3cJCasting {
    pub card: ObjId,
    pub attacker: Option<ObjId>,
    pub sneak: Option<ManaCost>,
    pub finality: bool,
}

/// A spell on the stack that was cast through this lane.
#[derive(Clone, Debug)]
pub struct W3cJCast {
    pub card: ObjId,
    pub zcc: u32,
    pub turn: u32,
    /// Its sneak cost was paid.
    pub sneaked: Option<W3cJAttacked>,
    pub finality: bool,
}

/// Lane J's state on [`Game`]: plain data, so a cloned, saved or replayed game carries it.
#[derive(Clone, Debug, Default)]
pub struct W3cJState {
    /// A card with a lane J piece has been in this game.
    pub on: bool,
    pub casting: Option<W3cJCasting>,
    pub casts: Vec<W3cJCast>,
    /// Permanents whose sneak cost was paid: object, its zone-change count, turn.
    pub paid: Vec<(ObjId, u32, u32)>,
    /// A permanent spell whose sneak cost was paid, waiting for what it enters as a copy of
    /// (`Decision::EnterAsCopy`, game/w3c_c.rs).
    pub copying: Option<(ObjId, W3cJAttacked)>,
}

impl Game {
    /// An object is now card `def`: opens the lane's gate.
    pub(super) fn w3cj_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        if std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.zones.w3c_j != W3cJExt::default())
        {
            self.w3cj.on = true;
        }
    }

    fn w3cj_combat(&self) -> (u32, u8) {
        (self.turn, self.combats_this_turn)
    }

    // ------------------------------------------------------------ casting

    /// The sneak costs and permissions `p` has for `c` where it is now: (cost, printed, finality).
    fn w3cj_sneak_costs(&self, p: PlayerId, c: ObjId) -> Vec<(ManaCost, bool, bool)> {
        let d = self.def_of(c);
        let o = self.obj(c);
        let printed = d.lp_pb.sneak.filter(|_| d.zones.w3c_j.sneak);
        match o.zone {
            Zone::Hand if self.players[p].hand.contains(&c) => {
                printed.map(|k| (k, true, false)).into_iter().collect()
            }
            // A commander: cast from the command zone for its sneak cost, plus the tax (CR 903.8).
            Zone::Command if o.owner == p => printed.map(|k| (k, true, false)).into_iter().collect(),
            Zone::Graveyard if o.owner == p && d.types.creature => {
                let granted = self.w3cj_graveyard_sneak(p);
                let mut costs: Vec<(ManaCost, bool)> = granted.map(|k| (k, false)).into_iter().collect();
                costs.extend(printed.map(|k| (k, true)));
                let mut v = Vec::new();
                if granted.is_some() {
                    v.extend(costs.iter().map(|&(k, own)| (k, own, false)));
                }
                if self.w3cj_samurai_allows(p, c) {
                    v.extend(costs.iter().map(|&(k, own)| (k, own, true)));
                }
                v
            }
            _ => Vec::new(),
        }
    }

    /// Ninja Teen at level 3: the sneak cost of creature cards in `p`'s graveyard.
    fn w3cj_graveyard_sneak(&self, p: PlayerId) -> Option<ManaCost> {
        self.permanents(p)
            .filter(|&x| self.class_level(x) >= 3 && !self.lost_abilities(x))
            .find_map(|x| self.def_of(x).zones.w3c_j.level3_graveyard_sneak)
    }

    /// Leonardo, Sewer Samurai lets `p` cast creature card `c` from their graveyard now.
    fn w3cj_samurai_allows(&self, p: PlayerId, c: ObjId) -> bool {
        p == self.active
            && self.def_of(c).types.creature
            && !self.def_of(c).types.land
            && self.permanents(p).any(|x| {
                self.def_of(x)
                    .zones
                    .w3c_j
                    .small_creatures_from_graveyard
                    .is_some_and(|n| self.power(c) <= n || self.toughness(c) <= n)
                    && !self.lost_abilities(x)
            })
    }

    /// Whether an effect stops `p` from casting `c` at all.
    fn w3cj_locked(&self, p: PlayerId, c: ObjId) -> bool {
        let d = self.def_of(c);
        let mv = d.cost.mana_value();
        self.cant_cast_now(p)
            || (!d.types.creature && self.g9_cant_cast_noncreature(p))
            || (d.types.creature && self.lppd_cant_cast_creatures(p))
            || (mv.is_multiple_of(2) && self.even_locked(p))
            || self.lpx_mv_locked(p, mv)
            // The locks checked per card there; a card with no mana cost has no other way to be cast.
            || (!d.zones.no_mana_cost && self.cast_modes_base(p, c, false).is_empty())
    }

    /// The kicked ways too, if `c` can be kicked with mana.
    fn w3cj_kicks(&self, p: PlayerId, c: ObjId) -> &'static [bool] {
        let d = self.def_of(c);
        if (d.kicker.is_some() && d.buyback_sacrifice.is_none()) || self.offspring_cost(p, c).is_some() {
            &[false, true]
        } else {
            &[false]
        }
    }

    /// The affordable, targetable ways for `p` to sneak `c` in now.
    fn w3cj_sneak_ways(&self, p: PlayerId, c: ObjId) -> Vec<W3cJWay> {
        let costs = self.w3cj_sneak_costs(p, c);
        // A mandatory additional cost other than mana isn't asked for here (lane J's report).
        if costs.is_empty() || self.def_of(c).extra_cost.is_some() || self.w3cj_locked(p, c) {
            return Vec::new();
        }
        let modes: Vec<Option<u8>> = match self.def_of(c).modes.len() {
            0 => vec![None],
            n => (0..n as u8).map(Some).collect(),
        };
        let mut v = Vec::new();
        for &(cost, printed, finality) in &costs {
            for &mode in &modes {
                for &kicked in self.w3cj_kicks(p, c) {
                    v.push(W3cJWay {
                        sneak: Some(cost),
                        mode,
                        kicked,
                        x: 0, // CR 107.3b: an alternative cost without {X}
                        printed,
                        finality,
                    });
                }
            }
        }
        v.retain(|w| self.w3cj_can(p, c, w));
        v
    }

    fn w3cj_mode(way: &W3cJWay) -> CastMode {
        CastMode {
            x: way.x,
            alt: way.sneak.is_some() && way.printed,
            kicked: way.kicked,
            mode: way.mode,
            ..CastMode::default()
        }
    }

    fn w3cj_can(&self, p: PlayerId, c: ObjId, way: &W3cJWay) -> bool {
        let mode = Game::w3cj_mode(way);
        if !self.mode_can_target(p, c, mode) {
            return false;
        }
        let Some(cost) = way.sneak else {
            return self.mode_affordable(p, c, mode);
        };
        let mut g = self.clone();
        g.w3cj.casting = Some(W3cJCasting {
            card: c,
            attacker: None,
            sneak: Some(cost),
            finality: false,
        });
        g.mode_affordable(p, c, mode)
    }

    fn w3cj_sneak_step(&self, p: PlayerId) -> bool {
        self.w3cj.on && p == self.active && self.step == Step::DeclareBlockers
    }

    /// `p`'s casts through this lane now.
    pub(super) fn w3cj_cast_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if p != self.active {
            return;
        }
        if self.w3cj_sneak_step(p) {
            let back = self.lpcl_ninjutsu_returns(p);
            if !back.is_empty() {
                let cards = self.players[p]
                    .hand
                    .iter()
                    .chain(&self.command)
                    .chain(&self.players[p].graveyard);
                for &c in cards {
                    if !self.w3cj_sneak_ways(p, c).is_empty() {
                        v.extend(back.iter().map(|&a| Action::CastWith(c, a)));
                    }
                }
            }
        }
        for &c in &self.players[p].graveyard {
            if self.w3cj_samurai_allows(p, c) && !self.w3cj_samurai_ways(p, c).is_empty() {
                v.push(Action::CastFromGraveyardAs(c, SAMURAI_CAST));
            }
        }
    }

    /// The ways to cast `c` from the graveyard for its mana cost with Sewer Samurai's permission.
    fn w3cj_samurai_ways(&self, p: PlayerId, c: ObjId) -> Vec<W3cJWay> {
        let d = self.def_of(c);
        let timing = (matches!(self.step, Step::Main1 | Step::Main2) && self.items.is_empty())
            || self.flash_all(p)
            || d.keywords.has(Keywords::FLASH)
            || (!self.lppa.watch.is_empty() && self.lppa_flash(p, c))
            || (self.lppb.g9.flash_seen && self.g9_flash(p, c))
            || (self.grpc.on && self.grpc_flash(c));
        if !timing || d.zones.no_mana_cost || d.extra_cost.is_some() || self.w3cj_locked(p, c) {
            return Vec::new();
        }
        let mut v = Vec::new();
        let xs = d.cost.x > 0 || d.mana_ext.multikicker.is_some();
        for x in 0..=if xs { 30 } else { 0 } {
            let mut any = false;
            for &kicked in self.w3cj_kicks(p, c) {
                let way = W3cJWay {
                    sneak: None,
                    mode: None,
                    kicked,
                    x,
                    printed: false,
                    finality: true,
                };
                if self.w3cj_can(p, c, &way) {
                    any = true;
                    v.push(way);
                }
            }
            if !any {
                break; // a bigger X costs more
            }
        }
        v
    }

    /// Whether `CastWith(c, x)` is this lane's sneak cast.
    pub(super) fn w3cj_sneaks(&self, p: PlayerId, c: ObjId, x: ObjId) -> bool {
        self.w3cj_sneak_step(p)
            && !self.w3cj_sneak_costs(p, c).is_empty()
            && self.lpcl_ninjutsu_returns(p).contains(&x)
    }

    /// `p` casts `c` returning `attacker`, or (`None`) from the graveyard with Sewer Samurai. Which way
    /// is asked if there's more than one.
    pub(super) fn w3cj_begin_cast(&mut self, p: PlayerId, c: ObjId, attacker: Option<ObjId>) {
        let ways = if attacker.is_some() {
            self.w3cj_sneak_ways(p, c)
        } else {
            self.w3cj_samurai_ways(p, c)
        };
        if ways.len() > 1 {
            self.ask(
                p,
                Decision::W3cJCastAs {
                    card: c,
                    attacker,
                    ways,
                },
            );
        } else if let Some(way) = ways.first() {
            self.w3cj_cast(p, c, attacker, way);
        }
    }

    /// `Decision::W3cJCastAs` answered.
    pub(super) fn w3cj_cast(&mut self, p: PlayerId, card: ObjId, attacker: Option<ObjId>, way: &W3cJWay) {
        self.w3cj.casting = Some(W3cJCasting {
            card,
            attacker,
            sneak: way.sneak,
            finality: way.finality,
        });
        self.cast(p, card, Game::w3cj_mode(way));
        if self.obj(card).zone != Zone::Stack && self.decision.is_none() {
            self.w3cj.casting = None; // the cast didn't happen
        }
    }

    /// The sneak cost `c` is being cast for, if it is (in `spell_cost`, before taxes and reductions).
    #[inline]
    pub(super) fn w3cj_cost(&self, c: ObjId) -> Option<ManaCost> {
        let w = self.w3cj.casting.as_ref()?;
        w.sneak.filter(|_| w.card == c)
    }

    /// The mana for `item` is paid: returns the attacker, noting what it was attacking. False if it
    /// can't be returned any more (it was sacrificed for mana), so the cast is rolled back.
    pub(super) fn w3cj_pay_return(&mut self, item: &StackItem) -> bool {
        let Some(w) = self.w3cj.casting.take_if(|w| w.card == item.source) else {
            return true;
        };
        let mut sneaked = None;
        if let Some(a) = w.attacker {
            let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&a));
            if self.obj(a).zone != Zone::Battlefield || !attacking {
                self.pay_failed = Some("sneak: the attacker is gone".to_string());
                return false;
            }
            let q = self.defending_player(a);
            let c = self.combat.as_ref().expect("in combat");
            let at = match c.at_planeswalker.iter().find(|e| e.0 == a) {
                Some(&(_, w)) if self.obj(w).zone == Zone::Battlefield => {
                    Some((q, Some((w, self.obj(w).zcc))))
                }
                Some(_) => None,
                None => Some((q, None)),
            };
            sneaked = Some(W3cJAttacked {
                at,
                combat: self.w3cj_combat(),
            });
            self.w3cj_forget_attacker(a);
            self.move_to(a, Zone::Hand);
        }
        let turn = self.turn;
        self.w3cj.casts.retain(|e| e.turn == turn && e.card != w.card);
        self.w3cj.casts.push(W3cJCast {
            card: w.card,
            zcc: self.obj(w.card).zcc,
            turn,
            sneaked,
            finality: w.finality,
        });
        true
    }

    /// `a` leaves combat, or is about to join it as a new object: nothing recorded about it as an
    /// attacker stays.
    fn w3cj_forget_attacker(&mut self, a: ObjId) {
        if let Some(c) = self.combat.as_mut() {
            c.attackers.retain(|&x| x != a);
            c.blocks.retain(|&(b, x)| x != a && b != a);
            c.at_planeswalker.retain(|&(x, _)| x != a);
            c.attacked.retain(|&(x, _)| x != a);
            c.unblocked_damage.retain(|&x| x != a);
            // One that dealt first-strike damage, died and came back is a new creature (CR 400.7).
            c.first_strikers.retain(|&x| x != a);
        }
    }

    // ------------------------------------------------------------ entering

    /// Permanent `id` is about to enter from spell `item`: `Some` if its sneak cost was paid. A copy of
    /// the spell copies that too (CR 707.10), and its token `id` enters the same way.
    pub(super) fn w3cj_entering(&mut self, item: &StackItem, id: ObjId) -> Option<W3cJAttacked> {
        let real = item.kind == StackKind::Spell;
        let cast = self.w3cj_cast_of(item)?;
        if real && cast.finality {
            self.obj_mut(id).enters_with_finality = true;
        }
        if cast.sneaked.is_some() {
            let turn = self.turn;
            let mut paid = std::mem::take(&mut self.w3cj.paid);
            paid.retain(|&(x, z, t)| t == turn || self.obj(x).zcc <= z + 1);
            paid.push((id, self.obj(id).zcc + 1, turn));
            self.w3cj.paid = paid;
        }
        cast.sneaked
    }

    /// The record of the cast of spell `item`, or of the spell it's a copy of.
    fn w3cj_cast_of(&self, item: &StackItem) -> Option<W3cJCast> {
        let zcc = if item.kind == StackKind::Spell {
            Some(self.obj(item.source).zcc)
        } else {
            item.source_zcc
        };
        self.w3cj
            .casts
            .iter()
            .find(|e| e.card == item.source && zcc.is_none_or(|z| z == e.zcc))
            .cloned()
    }

    /// The spell `card` has entered as the copy its controller chose (or as itself).
    pub(super) fn w3cj_copy_entered(&mut self, card: ObjId, p: PlayerId) {
        if let Some((_, to)) = self.w3cj.copying.take().filter(|w| w.0 == card) {
            self.w3cj_entered(card, p, to);
        }
    }

    /// Permanent `id`, whose sneak cost was paid, has entered under `p`'s control: it's tapped, and a
    /// creature is attacking.
    pub(super) fn w3cj_entered(&mut self, id: ObjId, p: PlayerId, to: W3cJAttacked) {
        if self.obj(id).zone != Zone::Battlefield {
            return;
        }
        self.obj_mut(id).tapped = true;
        if to.combat != self.w3cj_combat() || !self.types_of(id).creature {
            return;
        }
        if let Some((q, walker)) = to.at {
            self.w3cj_join(id, p, q, walker);
        }
    }

    /// `id` joins this combat attacking `q`, or `walker` if given; it doesn't if it can't be attacking
    /// that any more (CR 506.3b, 508.4a).
    fn w3cj_join(&mut self, id: ObjId, p: PlayerId, q: PlayerId, walker: Option<(ObjId, u32)>) {
        if self.combat.is_none() || p != self.active || p == q || self.has_left(q) {
            return;
        }
        if let Some((w, z)) = walker {
            let (o, t) = (self.obj(w), self.types_of(w));
            let same = o.zone == Zone::Battlefield && o.zcc == z;
            let ours = if t.battle {
                self.battle_protector(w) == Some(p)
            } else {
                o.controller == p
            };
            if !same || !(t.planeswalker || t.battle) || ours {
                return;
            }
        }
        self.w3cj_forget_attacker(id);
        let multi = self.multi_combat_now();
        let c = self.combat.as_mut().expect("in combat");
        c.attackers.push(id);
        if multi {
            c.attacked.push((id, q));
        }
        if let Some((w, _)) = walker {
            c.at_planeswalker.push((id, w));
        }
    }

    /// `p` chooses what each of `left`, creatures that entered attacking, attacks (CR 508.4): one of
    /// their opponents, or a planeswalker or battle; not asked with one choice. Outside `p`'s own
    /// combat, or once it's over, they aren't attacking.
    fn w3cj_next_attack(&mut self, p: PlayerId, mut left: Vec<ObjId>) {
        if self.combat.is_none() || p != self.active {
            return;
        }
        // Combat-lite: every attacker attacks the combat's one defending player.
        let players: Vec<PlayerId> = self.w3cj_attackable(p);
        let cards: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&w| {
                let t = self.types_of(w);
                (t.planeswalker || t.battle)
                    && players.contains(&self.attacked_through(w))
                    && !self.lpcl_cant_be_attacked(w)
            })
            .collect();
        while !left.is_empty() {
            let c = left.remove(0);
            if self.obj(c).zone != Zone::Battlefield || !self.types_of(c).creature {
                continue;
            }
            if players.len() + cards.len() > 1 {
                let why = W3cJWhy::Attacks(c);
                self.ask(
                    p,
                    Decision::W3cJPick {
                        why,
                        cards,
                        chosen: left,
                    },
                );
                return;
            }
            if let Some(&q) = players.first() {
                self.w3cj_join(c, p, q, None);
            }
        }
    }

    /// The players a creature entering attacking under `p`'s control can attack.
    fn w3cj_attackable(&self, p: PlayerId) -> Vec<PlayerId> {
        if self.multi_combat_now() {
            self.opponents(p).collect()
        } else {
            let q = self.defender();
            (!self.has_left(q)).then_some(q).into_iter().collect()
        }
    }

    // ------------------------------------------------------------ combat

    /// `a`'s "deals combat damage to a player" triggers from `before` on are about that player.
    pub(super) fn w3cj_about(&mut self, a: ObjId, before: usize) {
        if self.def_of(a).zones.w3c_j.about_damaged_player {
            let q = self.defending_player(a);
            for t in &mut self.triggered[before..] {
                t.about = Some(q);
            }
        }
    }

    // ------------------------------------------------------------ "if its sneak cost was paid"

    /// `Condition::W3cJSneakPaid`, about permanent `id` as it is now.
    pub(super) fn w3cj_paid_now(&self, id: ObjId) -> bool {
        let z = self.obj(id).zcc;
        self.w3cj.paid.iter().any(|e| (e.0, e.1) == (id, z))
    }

    /// Whether the sneak cost of `item`'s source was paid, as of the permanent the ability came from:
    /// it may have left (one zone change) by the time the ability was put on the stack.
    fn w3cj_paid_for(&self, item: &StackItem) -> Option<u32> {
        let z = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        self.w3cj
            .paid
            .iter()
            .find(|e| e.0 == item.source && (e.1 == z || e.1 + 1 == z))
            .map(|e| e.2)
    }

    /// A resolving trigger's "if its sneak cost was paid" still holds though its source left.
    pub(super) fn w3cj_condition_kept(&self, item: &StackItem) -> bool {
        self.ability_of(item).condition == Some(Condition::W3cJSneakPaid)
            && self.w3cj_paid_for(item).is_some()
    }

    // ------------------------------------------------------------ effects

    pub(super) fn w3cj_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cJEffect) {
        let p = item.controller;
        match e {
            W3cJEffect::ReturnToHandOrBattlefieldIfSneaked(n) => {
                if let Some(c) = Game::slot_object(item, legal, n) {
                    if self.w3cj_paid_for(item) == Some(self.turn) {
                        self.move_to_under(c, p);
                    } else {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W3cJEffect::ExileUntilLeavesOrForGoodIfSneaked(n) => {
                if self.w3cj_paid_for(item).is_none() {
                    // CR 610.3c: nothing if the permanent this came from has already left.
                    let same = item.source_zcc.is_none_or(|z| z == self.obj(item.source).zcc);
                    if same {
                        self.run_effect(item, legal, Effect::ExileUntilSourceLeaves(n));
                    }
                } else if let Some(c) = Game::slot_object(item, legal, n) {
                    self.move_to(c, Zone::Exile);
                }
            }
            W3cJEffect::DestroyLoseLifeIfEnchantment { slot, life } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let enchantment = self.types_of(c).enchantment;
                    let zcc = self.obj(c).zcc;
                    self.destroy(c);
                    if enchantment && self.obj(c).zcc != zcc {
                        self.lose_life(p, life);
                    }
                }
            }
            W3cJEffect::ReanimateAttackingThatPlayer(n) => {
                if let Some(c) = Game::slot_object(item, legal, n) {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                        if let (Some(q), true) = (item.about, self.types_of(c).creature) {
                            self.w3cj_join(c, p, q, None);
                        }
                    }
                }
            }
            W3cJEffect::CreatedAttackIfSneaked => {
                if self.w3cj_cast_of(item).is_some_and(|e| e.sneaked.is_some()) {
                    let made = self.last_created.clone();
                    for &c in &made {
                        self.obj_mut(c).tapped = true;
                    }
                    self.w3cj_next_attack(p, made);
                }
            }
            W3cJEffect::CreatureAndOrLandFromHand => self.w3cj_ask_hand(p, W3cJWhy::HandCreature, Vec::new()),
            W3cJEffect::EachMayDiscardHandDraw(n) => {
                let left = self.apnap().collect();
                self.w3cj_ask_wheel(left, Vec::new(), n);
            }
            W3cJEffect::TopCreaturesTotalManaValue { look, up_to, total } => {
                let cards: Vec<ObjId> = self.players[p]
                    .library
                    .iter()
                    .rev()
                    .take(look as usize)
                    .copied()
                    .collect();
                if !cards.is_empty() {
                    let why = W3cJWhy::TopCreature { left: up_to, total };
                    self.ask(
                        p,
                        Decision::W3cJPick {
                            why,
                            cards,
                            chosen: Vec::new(),
                        },
                    );
                }
            }
        }
    }

    /// Asks for the creature card, then the land card; then both enter together.
    fn w3cj_ask_hand(&mut self, p: PlayerId, why: W3cJWhy, chosen: Vec<ObjId>) {
        let cards: Vec<ObjId> = self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|c| !chosen.contains(c))
            .filter(|&c| {
                let t = self.def_of(c).types;
                if why == W3cJWhy::HandCreature {
                    t.creature
                } else {
                    t.land
                }
            })
            .collect();
        if !cards.is_empty() {
            self.ask(p, Decision::W3cJPick { why, cards, chosen });
        } else if why == W3cJWhy::HandCreature {
            self.w3cj_ask_hand(p, W3cJWhy::HandLand, chosen);
        } else {
            self.w3cj_put_together(p, &chosen);
        }
    }

    fn w3cj_put_together(&mut self, p: PlayerId, cards: &[ObjId]) {
        for &c in cards {
            self.move_to_under(c, p);
        }
        self.entered_together(cards);
    }

    /// Asks the next of `left` still in the game; after the last, those who agreed discard, then draw.
    fn w3cj_ask_wheel(&mut self, mut left: Vec<PlayerId>, agreed: Vec<PlayerId>, n: u8) {
        while !left.is_empty() {
            let q = left.remove(0);
            if !self.has_left(q) {
                self.ask(q, Decision::W3cJDiscardHandDraw { n, left, agreed });
                return;
            }
        }
        for &q in &agreed {
            for c in self.players[q].hand.clone() {
                self.move_to(c, Zone::Graveyard);
            }
        }
        let draws = agreed.iter().map(|&q| (q, n as u32)).collect();
        self.draws_with_dredge(draws, false);
    }

    /// The legal answers to this lane's decisions.
    pub(super) fn w3cj_answers(&self, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W3cJCastAs { ways, .. } => (0..ways.len() as u8).map(Action::Mode).collect(),
            Decision::W3cJPick {
                why: W3cJWhy::Attacks(_),
                cards,
                ..
            } => {
                let p = self.active; // only the attacking player is asked
                let mut v: Vec<Action> = self
                    .w3cj_attackable(p)
                    .into_iter()
                    .map(Action::ChoosePlayer)
                    .collect();
                v.extend(cards.iter().copied().map(Action::Pick));
                v
            }
            Decision::W3cJPick { why, cards, chosen } => {
                let mut v: Vec<Action> = cards
                    .iter()
                    .copied()
                    .filter(|c| !chosen.contains(c))
                    .filter(|&c| match *why {
                        W3cJWhy::TopCreature { total, .. } => {
                            self.def_of(c).types.creature && self.def_of(c).cost.mana_value() <= total
                        }
                        _ => true,
                    })
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            Decision::W3cJDiscardHandDraw { .. } => vec![Action::Yes, Action::No],
            _ => Vec::new(),
        }
    }

    /// This lane's decisions made as something resolves, answered.
    pub(super) fn w3cj_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::W3cJDiscardHandDraw { n, left, mut agreed }, a) => {
                if a == Action::Yes {
                    agreed.push(p);
                }
                self.w3cj_ask_wheel(left, agreed, n);
            }
            (
                Decision::W3cJPick {
                    why: W3cJWhy::TopCreature { left, total },
                    cards,
                    mut chosen,
                },
                a,
            ) => {
                if let Action::Pick(c) = a {
                    chosen.push(c);
                    let total = total.saturating_sub(self.def_of(c).cost.mana_value());
                    let next = Decision::W3cJPick {
                        why: W3cJWhy::TopCreature {
                            left: left.saturating_sub(1),
                            total,
                        },
                        cards: cards.clone(),
                        chosen: chosen.clone(),
                    };
                    if left > 1 && self.w3cj_answers(&next).len() > 1 {
                        self.ask(p, next);
                        return;
                    }
                }
                self.w3cj_put_together(p, &chosen);
                let rest = cards.into_iter().filter(|c| !chosen.contains(c)).collect();
                self.put_among_rest(p, rest, false);
            }
            (
                Decision::W3cJPick {
                    why: W3cJWhy::Attacks(c),
                    chosen,
                    ..
                },
                a,
            ) => {
                match a {
                    Action::ChoosePlayer(q) => self.w3cj_join(c, p, q, None),
                    Action::Pick(w) => {
                        let (q, zcc) = (self.attacked_through(w), self.obj(w).zcc);
                        self.w3cj_join(c, p, q, Some((w, zcc)));
                    }
                    _ => {}
                }
                self.w3cj_next_attack(p, chosen);
            }
            (Decision::W3cJPick { why, mut chosen, .. }, a) => {
                if let Action::Pick(c) = a {
                    chosen.push(c);
                }
                if why == W3cJWhy::HandCreature {
                    self.w3cj_ask_hand(p, W3cJWhy::HandLand, chosen);
                } else {
                    self.w3cj_put_together(p, &chosen);
                }
            }
            _ => {}
        }
    }
}
