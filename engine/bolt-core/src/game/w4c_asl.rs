//! Push 4 core, lane ASL. Two small pieces, reached only by the lane's own cards:
//!
//! - **"As long as ..."**: conditions a [`Static`](crate::effect::Static) can carry
//!   (`StaticCondition::W4cAsl`: the creature this is attached to is legendary; the source attacked
//!   this turn), "each creature that's attacking one of your opponents"
//!   (`Scope::W4cAslAttackingYourOpponents`), and keyword grants that work from a graveyard
//!   ([`W4cAslExt::graveyard_grant`]: Anger, Wonder, Brawn), read where every other static's
//!   keywords are (`Game::keywords_inner`).
//! - **"Put ... onto the battlefield"** ([`W4cAslEffect::Put`], [`W4cAslPut`]): which cards, from which
//!   zones, how many and how they enter, in one description. The player picks each card
//!   (`Decision::W4cAslAsk`, [`W4cAslWhy::PutCard`]), then all of them enter together. The cards on
//!   offer are worked out from the player's own zones when they're asked for and the ones picked so
//!   far are kept in [`W4cAslState`], so the decision itself names no hidden card. An Aura put this
//!   way isn't cast: the player it enters under chooses what it enchants
//!   ([`W4cAslWhy::AuraHost`], CR 303.4f), and one that could enchant nothing stays where it is
//!   (CR 303.4g).
//!
//! Hooks in game.rs run only while `W4cAslState::on` (`graveyard` for the graveyard statics,
//! `end_step` for the delayed sacrifice), which only this lane's card definitions turn on.

use super::*;
use crate::card::Keywords;
use crate::effect::{W4cAslStatic, W4cAslWhen};

/// A kind of card [`W4cAslPut`] can put onto the battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAslKind {
    /// A creature card.
    Creature,
    /// A land card.
    Land,
    /// A permanent card with this subtype, of any card type (a Goblin permanent card; a Vehicle).
    Subtype(&'static str),
    /// A creature card with this subtype (a Vampire creature card).
    CreatureOf(&'static str),
    /// A creature card with total power and toughness at most this (Meek Attack: 5).
    CreatureTotalAtMost(i32),
}

/// Where [`W4cAslPut`] takes the cards from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAslFrom {
    YourHand,
    YourHandOrGraveyard,
    AnyGraveyard,
}

/// Haste for what [`W4cAslPut`] put onto the battlefield.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAslHaste {
    No,
    /// "gains haste until end of turn"
    UntilEndOfTurn,
    /// "gains haste"
    Gains,
}

/// "You may put a [kind] card from [zones] onto the battlefield", "Put up to X ...": what, from
/// where, how many, and how it enters. Always under the control of the spell's or ability's
/// controller; choosing nothing is always allowed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cAslPut {
    /// A card that is any one of these.
    pub kinds: &'static [W4cAslKind],
    pub from: W4cAslFrom,
    /// Up to X cards (the spell's or ability's X) instead of one.
    pub up_to_x: bool,
    /// They enter tapped (CR 614.1c).
    pub tapped: bool,
    pub haste: W4cAslHaste,
    /// "Sacrifice it at the beginning of the next end step": the number of the source's
    /// `When::Never` trigger with [`W4cAslEffect::SacrificeRemembered`].
    pub sacrifice_trigger: Option<u8>,
    /// +1/+1 counters put on it if an artifact was put onto the battlefield this way (Oviya: 2).
    pub counters_if_artifact: u8,
}

impl W4cAslPut {
    /// "You may put a [kinds] card from [from] onto the battlefield."
    pub const fn one(kinds: &'static [W4cAslKind], from: W4cAslFrom) -> W4cAslPut {
        W4cAslPut {
            kinds,
            from,
            up_to_x: false,
            tapped: false,
            haste: W4cAslHaste::No,
            sacrifice_trigger: None,
            counters_if_artifact: 0,
        }
    }
}

/// Lane ASL's effects (`Effect::LaneW4cAsl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAslEffect {
    /// Put cards the controller picks onto the battlefield.
    Put(W4cAslPut),
    /// The delayed "sacrifice it" of [`W4cAslPut::sacrifice_trigger`]: the trigger's `extra`, if
    /// it's still the same object and the trigger's controller controls it.
    SacrificeRemembered,
    /// Exile the permanent in this slot, then return it to the battlefield tapped under its owner's
    /// control (Eldrazi Confluence). A token stays gone; an Aura's owner chooses what it enchants.
    BlinkTapped(u8),
    /// "You may sacrifice a [subtype]. When you do / If you do, ...": the rest of the ability only if
    /// one is sacrificed (Sorin, Imperious Bloodlord: a Vampire).
    MaySacrificeSubtype(&'static str),
    /// Before a discard: forget the last discarded card, so that `PutDiscardedLandTapped` sees only
    /// this ability's.
    NoteDiscard,
    /// "If you discard a land card this way, put it from your graveyard onto the battlefield tapped."
    /// (Silvan Reveler)
    PutDiscardedLandTapped,
    /// "If an Equipment is put onto the battlefield this way, you may attach it to a creature you
    /// control": what the `Put` before it put there (Vault 101: Birthday Party), asked as lane F's
    /// `Decision::LpFAttachEach`.
    MayAttachPutEquipment,
    /// "Return target [card in this slot] to the battlefield. It gains haste. Exile it at the
    /// beginning of the next end step. If it would leave the battlefield, exile it instead": as
    /// `Effect::ReanimateUnearthed`, and an Aura gets what it enchants chosen (Moira and Teshar).
    ReturnSlotUnearthed(u8),
}

/// What a `Decision::W4cAslAsk` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAslWhy {
    /// `Pick` a card to put onto the battlefield (`left` more may be), or `No` to stop.
    PutCard,
    /// What the Aura `card` enters attached to (CR 303.4f): `Pick` a permanent (for "enchant creature
    /// card in a graveyard", that card), or `ChoosePlayer`.
    AuraHost,
    /// `Pick` a permanent with this subtype to sacrifice, or `No`.
    Sacrifice(&'static str),
}

/// A card's lane ASL pieces (`LpPcExt::w4c_asl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cAslExt {
    /// "As long as this card is in your graveyard and you control a [land type], creatures you
    /// control have [keyword]." (Anger: Mountain, haste)
    pub graveyard_grant: Option<(&'static str, Keywords)>,
    /// "As long as enchanted (equipped) creature is legendary, it has ward {cost}." (Combat
    /// Research: {1})
    pub ward_if_attached_legendary: Option<ManaCost>,
}

/// A put in progress ([`W4cAslState::putting`]).
#[derive(Clone, Debug)]
struct Putting {
    /// Who chooses, and under whose control the cards enter.
    p: PlayerId,
    source: ObjId,
    what: W4cAslPut,
    left: u8,
    /// Haste, exiled at the next end step or if it would leave ([`W4cAslEffect::ReturnSlotUnearthed`]).
    unearthed: bool,
    /// The cards chosen so far with their zone-change counts, and what an Aura will enchant.
    chosen: Vec<(ObjId, u32, Option<Chosen>)>,
}

/// Lane ASL's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cAslState {
    /// A card with one of this lane's triggers, conditions or [`W4cAslExt`] pieces is in the game.
    pub on: bool,
    /// A card with a [`W4cAslExt::graveyard_grant`] is in the game (any zone).
    pub graveyard: bool,
    putting: Option<Putting>,
    /// What the last put put onto the battlefield, with their zone-change counts.
    last_put: Vec<(ObjId, u32)>,
    /// Creatures declared as attackers: (creature, its zcc, the turn). Only this turn's matter.
    attacked: Vec<(ObjId, u32, u32)>,
    /// To be sacrificed at the beginning of the next end step: (source, its trigger number, who
    /// sacrifices, the permanent, its zcc).
    pub(super) end_step: Vec<(ObjId, usize, PlayerId, ObjId, u32)>,
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`): turns this lane's gates on for its cards.
    pub(super) fn asl_note_def(&mut self, def: usize) {
        fn faces(d: &crate::card::CardDef, f: impl Fn(&crate::card::CardDef) -> bool) -> bool {
            f(d) || d.back.as_deref().is_some_and(&f)
        }
        let d = &self.defs[def];
        self.asl.graveyard |= faces(d, |d| d.lp_pc.w4c_asl.graveyard_grant.is_some());
        self.asl.on |= faces(d, |d| {
            d.lp_pc.w4c_asl != W4cAslExt::default()
                || d.triggers.iter().any(|t| matches!(t.when, When::W4cAsl(_)))
                || d.statics
                    .iter()
                    .any(|s| matches!(s.condition, Some(crate::effect::StaticCondition::W4cAsl(_))))
        });
    }

    // ---------------------------------------------------------------- "as long as"

    /// `StaticCondition::W4cAsl` for the static of `src`.
    pub(super) fn asl_condition(&self, c: W4cAslStatic, src: ObjId) -> bool {
        let o = self.obj(src);
        match c {
            W4cAslStatic::AttachedIsLegendary => o
                .attached_to
                .is_some_and(|(x, z)| self.obj(x).zcc == z && self.types_of(x).legendary),
            W4cAslStatic::AttackedThisTurn => self.asl.attacked.contains(&(src, o.zcc, self.turn)),
        }
    }

    /// `Scope::W4cAslAttackingYourOpponents`: `x` is attacking a player who is an opponent of `p`
    /// (not a planeswalker or battle of theirs, CR 506.2).
    pub(super) fn asl_attacks_opponent_of(&self, p: PlayerId, x: ObjId) -> bool {
        self.lpo_attacked_player(x).is_some_and(|q| q != p)
    }

    /// `c` was declared as an attacker.
    pub(super) fn asl_attacker_declared(&mut self, c: ObjId) {
        let (zcc, turn) = (self.obj(c).zcc, self.turn);
        self.asl.attacked.retain(|e| e.2 == turn);
        self.asl.attacked.push((c, zcc, turn));
    }

    /// Anger, Wonder, Brawn: the keywords the cards in the graveyard of `id`'s controller give it,
    /// added to `k`. A card in a graveyard has no controller but its owner (CR 109.5), and works
    /// once, however many copies there are.
    pub(super) fn asl_graveyard_keywords(&self, id: ObjId, mut k: Keywords) -> Keywords {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield || !self.types_of(id).creature {
            return k;
        }
        for &g in &self.players[o.controller].graveyard {
            if let Some((land, kw)) = self.def_of(g).lp_pc.w4c_asl.graveyard_grant {
                if !k.has(kw) && self.permanents(o.controller).any(|x| self.has_subtype(x, land)) {
                    k = k.with(kw);
                }
            }
        }
        k
    }

    /// Combat Research: the ward `id` has while it's legendary, as `against` targets it.
    pub(super) fn asl_ward(&mut self, id: ObjId, against: ObjId) {
        if !self.types_of(id).legendary {
            return;
        }
        let (controller, zcc) = (self.obj(id).controller, self.obj(id).zcc);
        let costs: Vec<ManaCost> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&a| self.obj(a).attached_to == Some((id, zcc)) && !self.lost_abilities(a))
            .filter_map(|a| self.def_of(a).lp_pc.w4c_asl.ward_if_attached_legendary)
            .collect();
        for cost in costs {
            self.triggered.push(StackItem {
                kind: StackKind::Ward { cost, against },
                ..Game::casting(id, controller)
            });
        }
    }

    // ---------------------------------------------------------------- triggers

    /// `source` dealt damage to a player, combat or not (Goblin Lackey), its own controller too.
    pub(super) fn asl_damaged_player(&mut self, source: ObjId, p: PlayerId) {
        let before = self.triggered.len();
        self.fire_source(source, When::W4cAsl(W4cAslWhen::DealsDamageToPlayer));
        for t in &mut self.triggered[before..] {
            t.about = Some(p);
        }
    }

    /// `a` dealt combat damage to a player: the abilities Auras and Equipment give it. The creature
    /// has the ability, so its controller controls the trigger (Combat Research).
    pub(super) fn asl_combat_hit(&mut self, a: ObjId) {
        let (controller, zcc) = (self.obj(a).controller, self.obj(a).zcc);
        let attached: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to == Some((a, zcc)))
            .collect();
        for x in attached {
            let before = self.triggered.len();
            self.fire_source(x, When::W4cAsl(W4cAslWhen::AttachedDealsCombatDamageToPlayer));
            for t in &mut self.triggered[before..] {
                t.controller = controller;
            }
        }
    }

    /// The beginning of an end step: "sacrifice it" (the delayed triggers of a put).
    pub(super) fn asl_end_step(&mut self) {
        for (src, n, p, c, zcc) in std::mem::take(&mut self.asl.end_step) {
            let o = self.obj(c);
            if o.zone != Zone::Battlefield || o.zcc != zcc || self.has_left(p) {
                continue;
            }
            let written = self.def_of(src).triggers.get(n).is_some_and(|t| {
                t.ability.effects == [Effect::LaneW4cAsl(W4cAslEffect::SacrificeRemembered)]
            });
            if written {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    amount: zcc as i32,
                    ..Game::casting(src, p)
                });
            } else {
                // The source is another card by now (it had been a copy): there's no ability of its
                // to put on the stack, but the sacrifice still happens.
                self.asl_sacrifice(p, c, zcc);
            }
        }
    }

    fn asl_sacrifice(&mut self, p: PlayerId, c: ObjId, zcc: u32) {
        let o = self.obj(c);
        if o.zone == Zone::Battlefield && o.zcc == zcc && o.controller == p && !self.cant_be_sacrificed(c) {
            self.move_to(c, Zone::Graveyard);
            self.sacrificed(c, p);
        }
    }

    // ---------------------------------------------------------------- effects

    pub(super) fn asl_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cAslEffect) {
        let p = item.controller;
        match e {
            W4cAslEffect::Put(what) => {
                self.asl.last_put.clear();
                self.asl.putting = Some(Putting {
                    p,
                    source: item.source,
                    what,
                    left: if what.up_to_x { item.x } else { 1 },
                    unearthed: false,
                    chosen: Vec::new(),
                });
                self.asl_put_next();
            }
            W4cAslEffect::SacrificeRemembered => {
                if let Some(c) = item.extra {
                    self.asl_sacrifice(p, c, item.amount as u32);
                }
            }
            W4cAslEffect::BlinkTapped(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                // An earlier mode of the same spell may have made it a new object (CR 400.7).
                let same = item.targets.get(slot as usize) == Some(&Chosen::Object(x, self.obj(x).zcc));
                if !same || self.obj(x).zone != Zone::Battlefield {
                    return;
                }
                let token = self.is_token(x) || self.obj(x).card_copy;
                self.move_to(x, Zone::Exile);
                // A commander is exiled too, but the engine may show it in the command zone at once.
                if token || !matches!(self.obj(x).zone, Zone::Exile | Zone::Command) {
                    return;
                }
                let owner = self.obj(x).owner;
                self.asl_put_card(owner, item.source, x, true, false);
            }
            W4cAslEffect::MaySacrificeSubtype(sub) => {
                if self.asl_sacrifices(p, sub).is_empty() {
                    self.asl_stop_ability();
                } else {
                    self.ask(
                        p,
                        Decision::W4cAslAsk {
                            why: W4cAslWhy::Sacrifice(sub),
                            left: 1,
                            card: None,
                        },
                    );
                }
            }
            W4cAslEffect::MayAttachPutEquipment => {
                for (what, zcc) in std::mem::take(&mut self.asl.last_put) {
                    let o = self.obj(what);
                    let mine = o.zone == Zone::Battlefield && o.zcc == zcc && o.controller == p;
                    let d = Decision::LpFAttachEach {
                        what,
                        rest: Vec::new(),
                    };
                    // One card at most (`W4cAslPut::one`). Not asked with no creature to attach it to.
                    if mine && self.has_subtype(what, "Equipment") && self.lpf_answers(p, &d).len() > 1 {
                        self.ask(p, d);
                        return;
                    }
                }
            }
            W4cAslEffect::ReturnSlotUnearthed(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.asl_put_card(p, item.source, c, false, true);
                    }
                }
            }
            W4cAslEffect::NoteDiscard => self.t8.last_discarded = None,
            W4cAslEffect::PutDiscardedLandTapped => {
                let Some(c) = self.t8.last_discarded.take() else {
                    return;
                };
                let o = self.obj(c);
                if o.zone == Zone::Graveyard && o.owner == p && self.types_of(c).land {
                    self.asl_put_card(p, item.source, c, true, false);
                }
            }
        }
    }

    /// Puts the one card `c` onto the battlefield under `p`'s control.
    fn asl_put_card(&mut self, p: PlayerId, source: ObjId, c: ObjId, tapped: bool, unearthed: bool) {
        self.asl.putting = Some(Putting {
            p,
            source,
            what: W4cAslPut {
                tapped,
                ..W4cAslPut::one(&[], W4cAslFrom::YourHand)
            },
            left: 0,
            unearthed,
            chosen: Vec::new(),
        });
        self.asl_put_chosen(c);
    }

    /// "If you do" and they didn't: the rest of the resolving ability does nothing.
    fn asl_stop_ability(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    fn asl_sacrifices(&self, p: PlayerId, sub: &str) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.has_subtype(x, sub) && !self.cant_be_sacrificed(x))
            .collect()
    }

    // ---------------------------------------------------------------- putting

    fn asl_kind_ok(&self, c: ObjId, kind: W4cAslKind) -> bool {
        let t = self.types_of(c);
        match kind {
            W4cAslKind::Creature => t.creature,
            W4cAslKind::Land => t.land,
            W4cAslKind::Subtype(s) => t.is_permanent() && self.has_subtype(c, s),
            W4cAslKind::CreatureOf(s) => t.creature && self.has_subtype(c, s),
            W4cAslKind::CreatureTotalAtMost(n) => t.creature && self.power(c) + self.toughness(c) <= n,
        }
    }

    /// The cards that may still be picked for the put in progress.
    fn asl_put_options(&self) -> Vec<ObjId> {
        let Some(put) = &self.asl.putting else {
            return Vec::new();
        };
        let mine = &self.players[put.p];
        let mut v: Vec<ObjId> = match put.what.from {
            W4cAslFrom::YourHand => mine.hand.clone(),
            W4cAslFrom::YourHandOrGraveyard => mine.hand.iter().chain(&mine.graveyard).copied().collect(),
            W4cAslFrom::AnyGraveyard => self
                .seats()
                .into_iter()
                .flat_map(|q| self.players[q].graveyard.iter().copied())
                .collect(),
        };
        v.retain(|&c| {
            !self.is_token(c)
                && !put.chosen.iter().any(|e| e.0 == c)
                && put.what.kinds.iter().any(|&k| self.asl_kind_ok(c, k))
        });
        v
    }

    /// Asks for the next card, or puts the chosen ones onto the battlefield when no more can be.
    fn asl_put_next(&mut self) {
        let Some((p, left)) = self.asl.putting.as_ref().map(|s| (s.p, s.left)) else {
            return;
        };
        if left > 0 && !self.asl_put_options().is_empty() {
            self.ask(
                p,
                Decision::W4cAslAsk {
                    why: W4cAslWhy::PutCard,
                    left,
                    card: None,
                },
            );
        } else {
            self.asl_enter();
        }
    }

    /// The cards chosen so far for the put in progress: about to enter, so `Game::determinize` keeps
    /// what they are.
    pub(super) fn asl_pinned(&self) -> impl Iterator<Item = ObjId> + '_ {
        self.asl.putting.iter().flat_map(|s| s.chosen.iter().map(|e| e.0))
    }

    fn asl_is_aura(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.aura || d.reanimating_aura
    }

    /// `c` was chosen: an Aura first gets what it'll enchant (one that can't enchant anything stays
    /// where it is, CR 303.4g), then the next card is asked for.
    fn asl_put_chosen(&mut self, c: ObjId) {
        let zcc = self.obj(c).zcc;
        let Some(put) = self.asl.putting.as_mut() else {
            return;
        };
        let p = put.p;
        put.left = put.left.saturating_sub(1);
        put.chosen.push((c, zcc, None));
        if self.asl_is_aura(c) && !self.asl_aura_hosts(c, p).is_empty() {
            self.ask(
                p,
                Decision::W4cAslAsk {
                    why: W4cAslWhy::AuraHost,
                    left: 1,
                    card: Some(c),
                },
            );
        } else {
            self.asl_put_next();
        }
    }

    /// What the Aura card `aura`, entering under `p`'s control without being cast, could enchant. It
    /// targets nothing, so hexproof and shroud don't matter, but protection does (CR 303.4f).
    fn asl_aura_hosts(&self, aura: ObjId, p: PlayerId) -> Vec<Action> {
        let Some(f) = self
            .def_of(aura)
            .spell
            .as_ref()
            .and_then(|s| s.targets.first())
            .copied()
        else {
            return Vec::new();
        };
        if self.def_of(aura).reanimating_aura {
            // "Enchant creature card in a graveyard" (Animate Dead).
            let f = Filter {
                triggering: true,
                ..f
            };
            return self
                .seats()
                .into_iter()
                .flat_map(|q| self.players[q].graveyard.iter().copied())
                .filter(|&x| self.types_of(x).creature && self.target_ok(&f, p, Target::Object(x)))
                .map(Action::Pick)
                .collect();
        }
        let mut v: Vec<Action> = self.aura_hosts(aura, p).into_iter().map(Action::Pick).collect();
        if f.players {
            v.extend(
                self.apnap()
                    .into_iter()
                    .filter(|&q| {
                        Game::controller_ok(f.controller, p, q)
                            && self.player_protected_until[q].is_none_or(|until| self.turn >= until)
                            && !(self.lppc.chaos_game && self.lpl_player_protected(q, p))
                    })
                    .map(Action::ChoosePlayer),
            );
        }
        v
    }

    /// The chosen cards enter together, then get what the effect gives them.
    fn asl_enter(&mut self) {
        let Some(put) = self.asl.putting.take() else {
            return;
        };
        let p = put.p;
        if put.what.tapped {
            // "onto the battlefield tapped" (CR 614.1c), read as each one enters.
            self.grpd.enter_tapped = put.chosen.iter().map(|e| e.0).collect();
        }
        self.asl.last_put.clear();
        let mut entered: Vec<ObjId> = Vec::new();
        for &(c, zcc, host) in &put.chosen {
            if self.obj(c).zcc != zcc || self.obj(c).zone == Zone::Battlefield {
                continue; // it isn't that card any more
            }
            match host {
                Some(Chosen::Object(x, z)) if self.def_of(c).reanimating_aura => {
                    if self.obj(x).zcc == z {
                        self.move_to_under(c, p);
                        if self.obj(c).zone == Zone::Battlefield {
                            self.reanimate_attach(c, x, p); // its enters ability, as when it's cast
                        }
                    }
                }
                Some(Chosen::Object(x, z)) => {
                    self.put_aura_attached(c, x, z, p);
                }
                Some(Chosen::Player(q)) => {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).enchanted_player = Some(q);
                    }
                }
                None if self.asl_is_aura(c) => {} // nothing to enchant: it stays (CR 303.4g)
                None => self.move_to_under(c, p),
            }
            if self.obj(c).zone == Zone::Battlefield {
                entered.push(c);
            }
        }
        if put.what.tapped {
            self.grpd.enter_tapped.clear();
        }
        self.entered_together(&entered);
        for c in entered {
            let zcc = self.obj(c).zcc;
            self.asl.last_put.push((c, zcc));
            if put.unearthed {
                let o = self.obj_mut(c);
                o.unearthed = true;
                o.suspend_haste = true;
            }
            match put.what.haste {
                W4cAslHaste::No => {}
                W4cAslHaste::UntilEndOfTurn => self.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HASTE,
                    dies: None,
                }),
                W4cAslHaste::Gains => {
                    let o = self.obj_mut(c);
                    o.granted = o.granted.with(Keywords::HASTE);
                }
            }
            if let Some(n) = put.what.sacrifice_trigger {
                self.asl.end_step.push((put.source, n as usize, p, c, zcc));
            }
            if put.what.counters_if_artifact > 0 && self.types_of(c).artifact {
                self.add_counters(c, put.what.counters_if_artifact as i32);
            }
        }
    }

    // ---------------------------------------------------------------- decisions

    /// `Decision::W4cAslAsk`'s legal answers.
    pub(super) fn asl_answers(&self, p: PlayerId, why: W4cAslWhy, card: Option<ObjId>) -> Vec<Action> {
        let picks = match why {
            W4cAslWhy::PutCard => self.asl_put_options(),
            W4cAslWhy::Sacrifice(sub) => self.asl_sacrifices(p, sub),
            W4cAslWhy::AuraHost => {
                // Asked only with something to enchant, and nothing changes while it's asked.
                return card.map_or(vec![Action::No], |c| self.asl_aura_hosts(c, p));
            }
        };
        let mut v: Vec<Action> = picks.into_iter().map(Action::Pick).collect();
        v.push(Action::No);
        v
    }

    /// `Decision::W4cAslAsk` was answered.
    pub(super) fn asl_decide(&mut self, p: PlayerId, why: W4cAslWhy, a: Action) {
        match (why, a) {
            (W4cAslWhy::PutCard, Action::Pick(c)) => self.asl_put_chosen(c),
            (W4cAslWhy::PutCard, _) => self.asl_enter(),
            (W4cAslWhy::AuraHost, a) => {
                let host = match a {
                    Action::Pick(x) => Some(Chosen::Object(x, self.obj(x).zcc)),
                    Action::ChoosePlayer(q) => Some(Chosen::Player(q)),
                    _ => None,
                };
                if let Some(e) = self.asl.putting.as_mut().and_then(|s| s.chosen.last_mut()) {
                    e.2 = host;
                }
                self.asl_put_next();
            }
            (W4cAslWhy::Sacrifice(_), Action::Pick(c)) => {
                self.move_to(c, Zone::Graveyard);
                self.sacrificed(c, p);
            }
            (W4cAslWhy::Sacrifice(_), _) => self.asl_stop_ability(),
        }
    }
}
