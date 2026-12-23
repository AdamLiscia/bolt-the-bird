//! Push 4 core, lane count4: counts for the precon cards that lanes A (game/w3c_a.rs) and count2
//! (game/w4c_count2.rs) don't have, and the effects those cards do with them.
//!
//! - [`W4cCount4Count`]: more numbers, each usable wherever a [`W3cACount`] is
//!   ([`W4cCount4Count::count`]).
//! - [`W4cCount4Effect`]: effects that take a count or act on what a count saw.
//!
//! What happened "this turn" is recorded as it happens, with who controlled the object then, so it
//! still counts once the object has left. Hooks in game.rs are behind [`W4cCount4State`]'s flags,
//! which only a card with a [`W4cCount4Ext`] sets: any other game runs exactly as before.

use super::w3c_a::W3cACount;
use super::*;
use crate::effect::LpUEffect;

/// A number the game can be asked for, taken when lane A's are (see w3c_a.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount4Count {
    /// The number of colors among permanents you control and spells you've cast this turn. The card
    /// sets `counts_spell_colors`.
    ColorsAmongYoursAndSpellsCast,
    /// Other creatures you control that share a creature type with the source.
    OthersSharingItsType,
    /// The greatest number of creatures you control that have a creature type in common.
    GreatestSharedType,
    /// Players who have lost the game.
    PlayersWhoLost,
    /// Opponents with more cards in hand than you.
    OpponentsWithMoreCards,
    /// Opponents who were dealt combat damage this turn by the source or by a Dragon,
    /// those who have lost since included (ruling on Tymna the Weaver). The card sets
    /// `counts_damage`.
    OpponentsDealtCombatDamageBySourceOrDragon,
    /// The damage dealt to your opponents this turn, by anything. The card sets `counts_damage`.
    DamageDealtToOpponents,
    /// The greatest power among the creatures that attacked in the last declaration, those that left
    /// as they last were. The card sets `counts_attackers`.
    GreatestPowerAmongAttackers,
    /// Goaded creatures you control.
    GoadedCreatures,
    /// Auras on the battlefield (`true`: only those you control), bestowed ones included.
    Auras(bool),
    /// Nontoken creatures that entered the battlefield under your control this turn. The card sets
    /// `counts_entered`.
    NontokenCreaturesEntered,
    /// Goblins that entered the battlefield under your control this turn. The card sets
    /// `counts_entered`.
    GoblinsEntered,
}

impl W4cCount4Count {
    /// This as one of lane A's counts. Each different one is kept once, for good.
    pub fn count(self) -> W3cACount {
        static ALL: std::sync::Mutex<Vec<&'static W4cCount4Count>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&c) = all.iter().find(|c| ***c == self) {
            return W3cACount::LaneW4cCount4(c);
        }
        let c: &'static W4cCount4Count = Box::leak(Box::new(self));
        all.push(c);
        W3cACount::LaneW4cCount4(c)
    }
}

/// This lane's effects ([`Effect::LaneW4cCount4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount4Effect {
    /// Draw that many cards. If you do, discard a card.
    DrawThenDiscard(W3cACount),
    /// Investigate that many times (`def`: the Clue).
    Investigate(usize, W3cACount),
    /// Bolster that much.
    Bolster(W3cACount),
    /// Untap up to that many lands.
    UntapLandsUpTo(W3cACount),
    /// Mill as many cards as the trigger's amount, then put any number of land cards from among them
    /// onto the battlefield tapped.
    MillAmountTakeLands,
    /// After it.
    MillAmountTakeLandsDone,
    /// You may put a creature card from your hand onto the battlefield; if its mana cost contains
    /// {X}, it enters with a +1/+1 counter for each land you control.
    CreatureFromHandCountersIfX,
    /// After it.
    CreatureFromHandCountersIfXDone,
    /// Double the power of the creature the source is attached to until end of turn (CR 701.10: a
    /// negative power gets that much lower).
    DoubleHostPower,
    /// Remove the creature the source is attached to from combat, then draw a card for each tapped
    /// creature its controller controls.
    HostLeavesCombatDrawPerTapped,
    /// A +1/+1 counter on each creature that entered under your control this turn. The card sets
    /// `counts_entered`.
    PlusCountersOnEntered,
    /// Creatures you control are no longer goaded.
    EndGoads,
    /// Return the cards in the first three slots from graveyards to the battlefield tapped under their
    /// owners' control.
    ReturnTapped,
    /// Draw a card for each opponent who controls one or more of those.
    DrawPerOpponentWithReturned,
    /// If this spell's prowl cost was paid, take an extra turn after this one.
    ExtraTurnIfProwled,
}

impl W4cCount4Effect {
    /// This as an [`Effect`]. The payload is shared, as `W3cAEffect::effect`'s.
    pub fn effect(self) -> Effect {
        static ALL: std::sync::Mutex<Vec<&'static W4cCount4Effect>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&e) = all.iter().find(|e| ***e == self) {
            return Effect::LaneW4cCount4(e);
        }
        let e: &'static W4cCount4Effect = Box::leak(Box::new(self));
        all.push(e);
        Effect::LaneW4cCount4(e)
    }
}

/// This lane's pieces of a [`CardDef`] (`CardDef::subsystems`'s `w4c_count4`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCount4Ext {
    /// "This creature is the chosen type in addition to its other types" (`choose_creature_type`).
    pub is_chosen_type: bool,
    pub counts_spell_colors: bool,
    pub counts_damage: bool,
    pub counts_attackers: bool,
    pub counts_entered: bool,
    /// Its effect is about the creature it's attached to, also once it has left.
    pub notes_host: bool,
}

/// Damage dealt to a player.
#[derive(Clone, Copy, Debug)]
pub struct W4cCount4Damage {
    pub turn: u32,
    pub source: ObjId,
    pub zcc: u32,
    pub player: PlayerId,
    pub amount: i32,
    pub combat: bool,
    /// The source was a Dragon as it was dealt.
    pub dragon: bool,
}

/// A permanent that entered the battlefield.
#[derive(Clone, Copy, Debug)]
pub struct W4cCount4Entered {
    pub turn: u32,
    pub id: ObjId,
    pub zcc: u32,
    /// Who controlled it as it entered.
    pub player: PlayerId,
    /// It entered as a creature, and isn't a token.
    pub nontoken_creature: bool,
    /// It entered as a Goblin.
    pub goblin: bool,
}

/// This lane's state on [`Game`]. The flags: some object has been a card with that piece (never
/// cleared; `Game::note_def_gates`).
#[derive(Clone, Debug, Default)]
pub struct W4cCount4State {
    pub chosen_type: bool,
    pub spell_colors: bool,
    pub damage: bool,
    pub attackers: bool,
    pub enters: bool,
    pub hosts: bool,
    /// (turn, player, colors) of each spell cast.
    pub cast: Vec<(u32, PlayerId, [bool; 5])>,
    pub dealt: Vec<W4cCount4Damage>,
    /// The attackers last declared: (creature, its zone-change count).
    pub attacked: Vec<(ObjId, u32)>,
    pub entered: Vec<W4cCount4Entered>,
    /// (attachment that left the battlefield, what it was attached to and its zone-change count).
    pub left: Vec<(ObjId, ObjId, u32)>,
    /// (turn, creature that left the battlefield, its zone-change count there, its controller).
    pub gone: Vec<(u32, ObjId, u32, PlayerId)>,
    /// `Decision::ExiledToBattlefield` is asked by `MillAmountTakeLands`: they enter tapped.
    pub tapped_picks: bool,
    /// `Decision::MayCreatureFromHand` is asked by `CreatureFromHandCountersIfX`, of this player.
    pub entering: Option<PlayerId>,
    /// `Decision::UntapLandsUpTo` is asked by this lane's effect: lands other players control too. Set
    /// or cleared as each such effect starts.
    pub any_lands: bool,
    /// What `ReturnTapped` returned.
    pub returned: Vec<(ObjId, u32)>,
}

impl Game {
    /// Sets this lane's gates for card `def` and its back (`Game::note_def_gates`).
    pub(super) fn w4c_count4_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for e in std::iter::once(d)
            .chain(d.back.as_deref())
            .filter_map(|d| d.subsystems.w4c_count4.as_deref())
        {
            let s = &mut self.w4c_count4;
            s.chosen_type |= e.is_chosen_type;
            s.spell_colors |= e.counts_spell_colors;
            s.damage |= e.counts_damage;
            s.attackers |= e.counts_attackers;
            s.enters |= e.counts_entered;
            s.hosts |= e.notes_host;
        }
    }

    // ---- Counts ----

    /// `W3cACount::LaneW4cCount4`, not yet clamped at 0.
    pub(super) fn w4c_count4_count(&self, c: &W4cCount4Count, you: PlayerId, source: ObjId) -> i32 {
        let turn = self.turn;
        let n = match *c {
            W4cCount4Count::ColorsAmongYoursAndSpellsCast => {
                let permanents = self.permanents(you).map(|x| self.colors_of(x));
                let spells = self
                    .w4c_count4
                    .cast
                    .iter()
                    .filter(|e| (e.0, e.1) == (turn, you))
                    .map(|e| e.2);
                let mut all = [false; 5];
                for colors in permanents.chain(spells) {
                    for (a, c) in all.iter_mut().zip(colors) {
                        *a |= c;
                    }
                }
                all.iter().filter(|&&c| c).count()
            }
            W4cCount4Count::OthersSharingItsType => {
                let others: Vec<ObjId> = self.creatures(you).filter(|&c| c != source).collect();
                let types: Vec<&str> = self
                    .w4c_count4_types(others.iter().copied().chain([source]))
                    .into_iter()
                    .filter(|t| self.w4c_count4_is(source, t))
                    .collect();
                others
                    .iter()
                    .filter(|&&c| types.iter().any(|t| self.has_subtype(c, t)))
                    .count()
            }
            W4cCount4Count::GreatestSharedType => {
                let mine: Vec<ObjId> = self.creatures(you).collect();
                self.w4c_count4_types(mine.iter().copied())
                    .into_iter()
                    .map(|t| mine.iter().filter(|&&c| self.has_subtype(c, t)).count())
                    .max()
                    .unwrap_or(0)
            }
            W4cCount4Count::PlayersWhoLost => (0..self.n_players())
                .filter(|&q| self.has_left(q) || self.players[q].lost)
                .count(),
            W4cCount4Count::OpponentsWithMoreCards => {
                let mine = self.players[you].hand.len();
                self.opponents(you)
                    .filter(|&q| self.players[q].hand.len() > mine)
                    .count()
            }
            W4cCount4Count::OpponentsDealtCombatDamageBySourceOrDragon => {
                let zcc = self.obj(source).zcc;
                (0..self.n_players())
                    .filter(|&q| {
                        q != you
                            && self.w4c_count4.dealt.iter().any(|d| {
                                (d.turn, d.player) == (turn, q)
                                    && d.combat
                                    && (d.dragon || (d.source, d.zcc) == (source, zcc))
                            })
                    })
                    .count()
            }
            W4cCount4Count::DamageDealtToOpponents => {
                return self
                    .w4c_count4
                    .dealt
                    .iter()
                    .filter(|d| d.turn == turn && d.player != you)
                    .fold(0i32, |a, d| a.saturating_add(d.amount));
            }
            W4cCount4Count::GreatestPowerAmongAttackers => {
                return self
                    .w4c_count4
                    .attacked
                    .iter()
                    .map(|&(x, zcc)| {
                        let o = self.obj(x);
                        if o.zone == Zone::Battlefield && o.zcc == zcc {
                            self.power(x)
                        } else {
                            o.last_power
                        }
                    })
                    .max()
                    .unwrap_or(0);
            }
            W4cCount4Count::GoadedCreatures => self.creatures(you).filter(|&c| self.is_goaded(c)).count(),
            W4cCount4Count::Auras(yours) => self
                .battlefield
                .iter()
                .filter(|&&x| {
                    // Not `has_subtype`: a static ability asks this while others are worked out.
                    (!yours || self.obj(x).controller == you)
                        && (self.obj(x).bestowed || self.has_base_subtype(x, "Aura"))
                })
                .count(),
            W4cCount4Count::NontokenCreaturesEntered => self
                .w4c_count4
                .entered
                .iter()
                .filter(|e| (e.turn, e.player) == (turn, you) && e.nontoken_creature)
                .count(),
            W4cCount4Count::GoblinsEntered => self
                .w4c_count4
                .entered
                .iter()
                .filter(|e| (e.turn, e.player) == (turn, you) && e.goblin)
                .count(),
        };
        n as i32
    }

    /// Whether `source` has creature type `t`, one it chose included after it left.
    fn w4c_count4_is(&self, source: ObjId, t: &str) -> bool {
        let gone = self.obj(source).zone != Zone::Battlefield;
        self.has_subtype(source, t) || (gone && self.obj(source).last_chosen_type.as_deref() == Some(t))
    }

    /// Every creature type that could be one of these creatures', and one more for those that have
    /// them all (changeling).
    fn w4c_count4_types(&self, of: impl Iterator<Item = ObjId>) -> Vec<&str> {
        let mut types: Vec<&str> = vec!["Shapeshifter"];
        for x in of {
            let o = self.obj(x);
            let d = self.def_of(x);
            types.extend(d.subtypes.iter().map(String::as_str));
            types.extend(o.extra_subtypes.iter().copied());
            types.extend(o.chosen_type.as_deref());
            types.extend(o.last_chosen_type.as_deref());
            types.extend(o.eot_subtype.map(|e| e.1));
            types.extend(self.eot_creature(x).map(|e| e.3).filter(|t| !t.is_empty()));
            for c in self.type_changes(x) {
                types.extend(c.subtypes.iter().copied());
                types.extend(c.creature_form);
            }
            types.extend(d.stages.iter().flat_map(|s| s.subtypes.iter().copied()));
            // An Equipment, Aura or other permanent may give it one.
            types.extend(self.battlefield.iter().filter_map(|&a| {
                let gives = self.def_of(a).lp_b.equipped_subtype;
                gives.filter(|_| self.obj(a).attached_to.is_some_and(|e| e.0 == x))
            }));
        }
        types.sort_unstable();
        types.dedup();
        types.retain(|t| !NONCREATURE_SUBTYPES.contains(t));
        types
    }

    /// The count for `item`, at least 0.
    fn w4c_count4_n(&self, c: W3cACount, item: &StackItem, legal: &[bool]) -> i32 {
        self.w4c_count2_w3ca_count(c, item.controller, item.source, Some((item, legal)), None)
            .max(0)
    }

    // ---- Records ----

    /// `p` cast `card`, on the stack now.
    pub(super) fn w4c_count4_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let (turn, colors) = (self.turn, self.colors_of(card));
        self.w4c_count4.cast.retain(|e| e.0 == turn);
        self.w4c_count4.cast.push((turn, p, colors));
    }

    /// `source` dealt `amount` damage to `target`.
    pub(super) fn w4c_count4_dealt(&mut self, source: ObjId, target: Target, amount: i32) {
        let Target::Player(player) = target else {
            return;
        };
        if amount <= 0 {
            return;
        }
        let turn = self.turn;
        let d = W4cCount4Damage {
            turn,
            source,
            zcc: self.obj(source).zcc,
            player,
            amount,
            combat: self.in_combat_damage,
            dragon: self.has_subtype(source, "Dragon"),
        };
        self.w4c_count4.dealt.retain(|e| e.turn == turn);
        self.w4c_count4.dealt.push(d);
    }

    /// Attackers were just declared.
    pub(super) fn w4c_count4_attacked(&mut self) {
        let attackers = self.combat.as_ref().map_or(&[][..], |c| &c.attackers[..]);
        self.w4c_count4.attacked = attackers.iter().map(|&x| (x, self.obj(x).zcc)).collect();
    }

    /// `id` just entered the battlefield.
    pub(super) fn w4c_count4_entered(&mut self, id: ObjId) {
        let turn = self.turn;
        let o = self.obj(id);
        let e = W4cCount4Entered {
            turn,
            id,
            zcc: o.zcc,
            player: o.controller,
            nontoken_creature: self.types_of(id).creature && !self.is_token(id),
            goblin: self.has_subtype(id, "Goblin"),
        };
        self.w4c_count4.entered.retain(|e| e.turn == turn);
        self.w4c_count4.entered.push(e);
    }

    /// `id` just became a copy, or a creature type was chosen for it, as it entered (CR 707.5, 614.12):
    /// what it entered as is worked out again.
    pub(super) fn w4c_count4_entered_as(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let nontoken_creature = self.types_of(id).creature && !self.is_token(id);
        let goblin = self.has_subtype(id, "Goblin");
        let entered = &mut self.w4c_count4.entered;
        for e in entered.iter_mut().filter(|e| (e.id, e.zcc) == (id, zcc)) {
            (e.nontoken_creature, e.goblin) = (nontoken_creature, goblin);
        }
    }

    /// `id` is about to leave the battlefield: what it was attached to, and who controlled it.
    pub(super) fn w4c_count4_leaving(&mut self, id: ObjId) {
        let turn = self.turn;
        let o = self.obj(id);
        let (zcc, controller, host) = (o.zcc, o.controller, o.attached_to);
        self.w4c_count4.left.retain(|e| e.0 != id);
        if let Some((h, z)) = host {
            self.w4c_count4.left.push((id, h, z));
        }
        self.w4c_count4.gone.retain(|e| e.0 == turn);
        self.w4c_count4.gone.push((turn, id, zcc, controller));
    }

    /// What `source` is attached to, or was as it last was on the battlefield.
    fn w4c_count4_host(&self, source: ObjId) -> Option<(ObjId, u32)> {
        if self.obj(source).zone == Zone::Battlefield {
            return self.obj(source).attached_to;
        }
        let left = self.w4c_count4.left.iter().find(|e| e.0 == source)?;
        Some((left.1, left.2))
    }

    /// `id` enters while `CreatureFromHandCountersIfX` puts a card onto the battlefield.
    pub(super) fn w4c_count4_enters_with(&mut self, id: ObjId) {
        let Some(p) = self.w4c_count4.entering.take() else {
            return;
        };
        if self.def_of(id).cost.x > 0 {
            let lands = self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32;
            self.enter_add_counters(id, lands);
        }
    }

    // ---- Effects ----

    /// `e` is the next effect of this resolution.
    fn w4c_count4_queue(&mut self, e: &'static W4cCount4Effect) {
        self.resolving
            .as_mut()
            .expect("resolving")
            .remaining
            .push_front(Effect::LaneW4cCount4(e));
    }

    pub(super) fn w4c_count4_effect(&mut self, item: &StackItem, legal: &[bool], e: &W4cCount4Effect) {
        let p = item.controller;
        let src = item.source;
        let n_of = |g: &Game, c| g.w4c_count4_n(c, item, legal);
        match *e {
            W4cCount4Effect::DrawThenDiscard(c) => {
                let n = n_of(self, c).min(255) as u8;
                if n > 0 {
                    let discard = Effect::Discard { who: Who::You, n: 1 };
                    let resolving = self.resolving.as_mut().expect("resolving");
                    resolving.remaining.push_front(discard);
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
                }
            }
            W4cCount4Effect::Investigate(def, c) => {
                let n = n_of(self, c).min(100) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Investigate { def, n });
                }
            }
            W4cCount4Effect::Bolster(c) => {
                let n = n_of(self, c);
                if n > 0 {
                    self.run_effect(item, legal, Effect::LaneLpU(LpUEffect::Bolster(n)));
                }
            }
            W4cCount4Effect::UntapLandsUpTo(c) => {
                let n = n_of(self, c).min(255) as u8;
                self.w4c_count4.any_lands = true; // "untap up to X lands": anyone's
                self.ask_untap_lands(p, n);
            }
            W4cCount4Effect::MillAmountTakeLands => {
                let n = item.amount.clamp(0, 255) as u8;
                let library = &self.players[p].library;
                let top: Vec<ObjId> = library.iter().rev().take(n as usize).copied().collect();
                if n == 0 || top.is_empty() {
                    return;
                }
                self.run_effect(item, legal, Effect::Mill { who: Who::You, n });
                let cards: Vec<ObjId> = top
                    .into_iter()
                    .filter(|&c| {
                        matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) && self.def_of(c).types.land
                    })
                    .collect();
                if !cards.is_empty() {
                    self.w4c_count4.tapped_picks = true;
                    self.w4c_count4_queue(&W4cCount4Effect::MillAmountTakeLandsDone);
                    self.ask(p, Decision::ExiledToBattlefield { cards });
                }
            }
            W4cCount4Effect::MillAmountTakeLandsDone => self.w4c_count4.tapped_picks = false,
            W4cCount4Effect::CreatureFromHandCountersIfX => {
                self.w4c_count4.entering = Some(p);
                self.w4c_count4_queue(&W4cCount4Effect::CreatureFromHandCountersIfXDone);
                self.run_effect(item, legal, Effect::MayPutCreatureFromHand);
            }
            W4cCount4Effect::CreatureFromHandCountersIfXDone => self.w4c_count4.entering = None,
            W4cCount4Effect::DoubleHostPower => {
                let host = self
                    .w4c_count4_host(src)
                    .filter(|&(x, z)| self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == z);
                if let Some((obj, zcc)) = host {
                    let power = self.power(obj);
                    self.until_eot.push(Modifier {
                        obj,
                        zcc,
                        power,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cCount4Effect::HostLeavesCombatDrawPerTapped => {
                let Some((host, zcc)) = self.w4c_count4_host(src) else {
                    return;
                };
                let here = self.obj(host).zone == Zone::Battlefield && self.obj(host).zcc == zcc;
                let controller = if here {
                    self.w4c_count4_leaves_combat(host, src);
                    Some(self.obj(host).controller)
                } else {
                    let gone = &self.w4c_count4.gone;
                    gone.iter().find(|e| (e.1, e.2) == (host, zcc)).map(|e| e.3)
                };
                let Some(q) = controller.filter(|&q| !self.has_left(q)) else {
                    return;
                };
                let tapped = self.creatures(q).filter(|&c| self.obj(c).tapped).count();
                if tapped > 0 {
                    let n = tapped.min(255) as u8;
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
                }
            }
            W4cCount4Effect::PlusCountersOnEntered => {
                let turn = self.turn;
                let hit: Vec<ObjId> = self
                    .w4c_count4
                    .entered
                    .iter()
                    .filter(|e| (e.turn, e.player) == (turn, p))
                    .filter(|e| {
                        self.obj(e.id).zone == Zone::Battlefield
                            && self.obj(e.id).zcc == e.zcc
                            && self.types_of(e.id).creature
                    })
                    .map(|e| e.id)
                    .collect();
                for c in hit {
                    self.add_counters(c, 1);
                }
            }
            W4cCount4Effect::EndGoads => {
                // What a resolved effect goaded. A permanent that says it's goaded (Martial Impetus)
                // still does.
                let mine: Vec<ObjId> = self.creatures(p).collect();
                self.goaded.retain(|e| !mine.contains(&e.0));
                self.lpo.goaded_while.retain(|e| !mine.contains(&e.0));
            }
            W4cCount4Effect::ReturnTapped => {
                let cards: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|slot| Game::slot_object(item, legal, slot))
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                for &c in &cards {
                    self.move_to(c, Zone::Battlefield);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                    }
                }
                self.entered_together(&cards); // all at once (CR 603.6a)
                self.w4c_count4.returned = cards.iter().map(|&c| (c, self.obj(c).zcc)).collect();
            }
            W4cCount4Effect::DrawPerOpponentWithReturned => {
                let returned = std::mem::take(&mut self.w4c_count4.returned);
                let n = self
                    .opponents(p)
                    .filter(|&q| {
                        returned.iter().any(|&(c, zcc)| {
                            let o = self.obj(c);
                            o.zone == Zone::Battlefield && o.zcc == zcc && o.controller == q
                        })
                    })
                    .count() as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
                }
            }
            W4cCount4Effect::ExtraTurnIfProwled => {
                if item.alt {
                    self.extra_turns.push(p);
                }
            }
        }
    }

    /// Remove `id` from combat (CR 506.4). What it blocked stays blocked (CR 509.1h): as with a token
    /// blocker that died, its block is kept by an object that is in no zone.
    /// TEMPORARY: that object (`nobody`) goes once lane bugs' general fix for CR 509.1h (a blocked attacker
    /// stays blocked when its blocker is removed from combat) is merged.
    fn w4c_count4_leaves_combat(&mut self, id: ObjId, src: ObjId) {
        let blocking = self.combat.as_ref().is_some_and(|c| c.is_blocking(id));
        let nobody = if blocking {
            let (p, def) = (self.obj(id).owner, self.obj(src).def);
            Some(self.add_card(p, def, Zone::Gone))
        } else {
            None
        };
        if let Some(c) = self.combat.as_mut() {
            c.attackers.retain(|&a| a != id);
            c.at_planeswalker.retain(|e| e.0 != id);
            c.attacked.retain(|e| e.0 != id);
            c.unblocked_damage.retain(|&a| a != id);
            // What blocked `id` is still a blocking creature (CR 509.1g).
            if let Some(nobody) = nobody {
                for b in c.blocks.iter_mut().filter(|b| b.0 == id) {
                    b.0 = nobody;
                }
            }
        }
    }
}
