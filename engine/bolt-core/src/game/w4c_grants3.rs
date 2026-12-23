//! Push 4 core, lane grants3: permanents turned or put face down (CR 708), and pieces of cards that
//! give abilities to groups (game/w4c_p2.rs has the giving itself).
//!
//! **Face down.** Built on `Object::face_down` and lane facedown (game/w4c_facedown.rs), which has
//! manifest, morph and "turned face up". Added here:
//!
//! - "a 2/2 Cyberman artifact creature": what a face-down permanent is when the effect lists it
//!   (CR 708.2a), [`face_down_cyberman_def`];
//! - turning a permanent already on the battlefield face down ([`Game::w4g3_turn_down`]);
//! - putting cards onto the battlefield face down without manifesting them ([`Game::w4g3_put_down`]).
//!
//! Neither of those manifests or cloaks, so only a morph or disguise cost turns such a permanent face
//! up (CR 702.37e, 708.7), not its mana cost. One that everybody saw before it was turned or put face
//! down is known to everybody (CR 708.6 keeps them apart), so `Game::hidden_face_down` leaves it out.
//!
//! What a copy effect made of a permanent is under its face-down status (CR 613.2b, 707.2): its copy
//! exceptions are put away while it's face down ([`Down::was`]). An effect that made it something else
//! goes on applying to it (`Game::w4g3_stages`).
//!
//! Every hook is behind [`W4cGrants3State::on`], set only by a card with [`W4cGrants3Ext::card`].

use super::w3c_c::Flags;
use super::*;

/// What a card of this lane has besides its triggers and effects (`ManaExt::w4c_grants3`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cGrants3Ext {
    /// Set on every card that needs this lane's hooks.
    pub card: bool,
    /// "As this creature enters, turn all other nontoken creatures face down." (Ixidron)
    pub turns_others_face_down: bool,
    /// "As long as this Equipment is attached to a creature, you may cast creature spells from the top
    /// of your library." (Summoning Materia)
    pub top_creatures_while_attached: bool,
}

/// This lane's trigger conditions ([`When::W4cGrants3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGrants3When {
    /// "Whenever you cast a colorless creature spell".
    YouCastColorlessCreature,
    /// "Whenever you attack with creatures with total power N or greater".
    YouAttackWithTotalPower(i32),
}

/// This lane's effects ([`Effect::LaneW4cGrants3`]). "Cyberman": face down, a 2/2 Cyberman artifact
/// creature.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGrants3Effect {
    /// Turn the creature in this slot face down. It's a Cyberman.
    SlotToCyberman(u8),
    /// Each opponent mills X cards. Put all creature cards milled this way onto the battlefield as
    /// Cybermen under your control. X is the source's (CR 107.3m).
    OpponentsMillXToCybermen,
    /// Put the top N cards of the damaged player's library onto the battlefield as Cybermen under your
    /// control.
    DamagedPlayersTopToCybermen(usize),
    /// Return the card in the first target slot (the one that died) to the battlefield under your
    /// control, a tapped Cyberman.
    ThatCardToTappedCyberman,
    /// Return the source from the graveyard to the battlefield face down under your control.
    ReturnSourceFaceDown,
    /// Turn the source face down.
    TurnSourceFaceDown,
    /// The player in this slot exiles their graveyard, with the source.
    ExileGraveyardWithSource(u8),
    /// Put all creature cards exiled with the source onto the battlefield as Cybermen under your
    /// control.
    ExiledWithSourceToCybermen,
    /// Exile each target. For each permanent exiled this way, its controller cloaks the top card of
    /// their library.
    ExileTargetsControllersCloak,
    /// Each opponent faces a villainous choice (CR 701.55): each artifact creature you control deals 1
    /// damage to that opponent, or you draw a card and chaos ensues.
    VillainousArtifactCreaturesOrDraw,
    /// You may turn a face-down creature you control face up.
    MayTurnCreatureFaceUp,
    /// You may play the card exiled for this ability's cost this turn.
    MayPlayExiledForCost,
    /// Put a +1/+1 counter on each [subtype] you control.
    CounterOnEachYour(&'static str),
    /// Destroy each creature you don't control that was dealt damage this turn.
    DestroyDamagedYouDontControl,
    /// The source deals N damage to each attacking creature without flying.
    DamageAttackersWithoutFlying(i32),
}

/// What a `LpPbWhy::W4cGrants3` choice is. Every player may see it, so it names nothing hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGrants3Ask {
    /// Missy, asked of each opponent: `Yes`, each artifact creature `you` control deals 1 damage to
    /// them; `No`, `you` draw a card.
    Villainous { you: PlayerId },
    /// Ugin's Mastery: `Pick` the face-down creature to turn face up, or `No`.
    TurnFaceUp,
}

/// A permanent that was turned or put face down without being manifested, cloaked or cast that way.
#[derive(Clone, Debug)]
struct Down {
    id: ObjId,
    zcc: u32,
    cyberman: bool,
    /// Everybody saw what it is.
    seen: bool,
    /// Its copy exceptions, back when it's turned face up: its definition then, what other lanes keep of
    /// them, and its subtypes.
    was: Option<(usize, Flags, Vec<&'static str>, Option<&'static str>)>,
}

/// Lane grants3's state. Untouched (and `on` false) in a game without its cards.
#[derive(Clone, Debug, Default)]
pub struct W4cGrants3State {
    pub on: bool,
    down: Vec<Down>,
    /// The X each of this lane's permanents entered with: (it, its zone-change count, X).
    entered_x: Vec<(ObjId, u32, u8)>,
    /// The creatures dealt damage: (creature, its zone-change count, the turn).
    damaged: Vec<(ObjId, u32, u32)>,
    /// The cards exiled face up for an ability's cost, with their zone-change counts in exile.
    exiled_for_cost: Vec<(ObjId, u32)>,
    /// The opponents still to face the villainous choice.
    villains: Vec<PlayerId>,
}

/// "It's a 2/2 Cyberman artifact creature": no name, mana cost, color or abilities (CR 708.2a).
fn face_down_cyberman_def() -> &'static CardDef {
    static D: std::sync::OnceLock<CardDef> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let mut d = face_down_def().clone();
        d.types.artifact = true;
        d.subtypes = vec!["Cyberman".to_string()];
        d
    })
}

impl Game {
    /// Card `def` is in the game (`note_def_gates`).
    pub(super) fn w4g3_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4g3.on |=
            d.mana_ext.w4c_grants3.card || d.back.as_ref().is_some_and(|b| b.mana_ext.w4c_grants3.card);
    }

    // ---------------------------------------------------------------- face down

    fn w4g3_down(&self, id: ObjId) -> Option<&Down> {
        let o = self.obj(id);
        self.w4g3
            .down
            .iter()
            .find(|e| e.id == id && e.zcc == o.zcc && o.face_down)
    }

    /// What `id` is face down, if this lane says so (`Game::face_down_def_of`).
    pub(super) fn w4g3_face_down_def(&self, id: ObjId) -> Option<&'static CardDef> {
        self.w4g3_down(id)
            .filter(|e| e.cyberman)
            .map(|_| face_down_cyberman_def())
    }

    /// Whether `id` was turned or put face down by this lane: not manifested, cloaked or cast face down,
    /// so its mana cost doesn't turn it face up, and disguise gives it no ward (CR 702.168a).
    pub(super) fn w4g3_only_morph(&self, id: ObjId) -> bool {
        self.w4g3.on && self.w4g3_down(id).is_some()
    }

    /// `hidden_face_down`: nothing for one everybody saw, else it may be any card.
    pub(super) fn w4g3_slot(&self, id: ObjId, slot: FaceDownSlot) -> Option<FaceDownSlot> {
        match self.w4g3_down(id) {
            Some(e) if e.seen => None,
            Some(_) => Some(FaceDownSlot::Any),
            None => Some(slot),
        }
    }

    fn w4g3_note_down(&mut self, e: Down) {
        let objects = &self.objects;
        self.w4g3.down.retain(|d| {
            let o = &objects[d.id.0 as usize];
            d.id != e.id && o.zcc == d.zcc && o.face_down
        });
        self.w4g3.down.push(e);
    }

    /// Turns `id` face down where it is (CR 708.2b: a face-down permanent stays as it is, and so does a
    /// double-faced one, CR 712.16).
    fn w4g3_turn_down(&mut self, id: ObjId, cyberman: bool) {
        let o = self.obj(id);
        let card = if self.is_token(id) {
            o.def
        } else {
            o.printed_def.unwrap_or(o.def)
        };
        let d = &self.defs[card];
        let double_faced = d.back.is_some();
        if o.zone != Zone::Battlefield || o.face_down || double_faced {
            return;
        }
        let copied = self.is_token(id) || o.printed_def.is_some();
        let (def, zcc) = (o.def, o.zcc);
        let was = copied.then(|| {
            let o = self.obj_mut(id);
            let flags = Flags::of(o);
            let soulbond = o.lost_soulbond; // not a copy's: it stays
            Flags::default().put(o);
            o.lost_soulbond = soulbond;
            let subtypes = std::mem::take(&mut o.extra_subtypes);
            (def, flags, subtypes, o.subtype_override.take())
        });
        self.w4g3_note_down(Down {
            id,
            zcc,
            cyberman,
            seen: true,
            was,
        });
        // One that was manifested or cloaked and turned face up since isn't any more.
        self.w4cfd_forget(id);
        self.lpo.cloaked.retain(|e| e.0 != id);
        self.obj_mut(id).face_down = true;
        self.resync_static_source(id);
    }

    /// `id` is about to be turned face up: the copy it was is there again.
    pub(super) fn w4g3_turning_up(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        let Some(i) = self.w4g3.down.iter().position(|e| e.id == id && e.zcc == zcc) else {
            return;
        };
        let e = self.w4g3.down.remove(i);
        let Some((def, flags, mut subtypes, only)) = e.was else {
            return;
        };
        let o = self.obj_mut(id);
        if o.def != def {
            return; // that copy effect ended
        }
        flags.put(o);
        subtypes.append(&mut o.extra_subtypes);
        o.extra_subtypes = subtypes;
        o.subtype_override = only.or(o.subtype_override);
    }

    /// The stages of `id` (`Object::stage`): an effect made it what they say, so they stay when it's
    /// turned face down.
    pub(super) fn w4g3_stages(&self, id: ObjId) -> &[crate::card::Stage] {
        let o = self.obj(id);
        if o.face_down && o.stage > 0 {
            &self.defs[o.def].stages
        } else {
            &self.def_of(id).stages
        }
    }

    /// Puts `card` onto the battlefield face down under `p`'s control, not manifested. `seen`: everybody
    /// saw which card it is.
    fn w4g3_put_down(&mut self, p: PlayerId, card: ObjId, cyberman: bool, seen: bool) {
        let zcc = self.obj(card).zcc + 1; // as it enters, so its entering sees it
        self.w4g3_note_down(Down {
            id: card,
            zcc,
            cyberman,
            seen,
            was: None,
        });
        self.obj_mut(card).face_down = true;
        self.move_to_under(card, p);
        if self.obj(card).zone != Zone::Battlefield {
            self.obj_mut(card).face_down = false;
        }
    }

    /// `p` cloaks the top card of their library (CR 701.58a).
    fn w4g3_cloak_top(&mut self, p: PlayerId) {
        let Some(&c) = self.players[p].library.last() else {
            return;
        };
        self.w4cfd_manifest(p, c);
        if self.obj(c).zone == Zone::Battlefield {
            let zcc = self.obj(c).zcc;
            self.lpo.cloaked.push((c, zcc));
        }
    }

    // ---------------------------------------------------------------- events

    /// `id` entered the battlefield, or just became what it entered as a copy of (CR 614.12, 707.5).
    pub(super) fn w4g3_entered(&mut self, id: ObjId) {
        let ext = self.def_of(id).mana_ext.w4c_grants3;
        let o = self.obj(id);
        if !ext.card || o.zone != Zone::Battlefield {
            return;
        }
        let entry = (id, o.zcc, o.x);
        self.w4g3.entered_x.retain(|e| e.0 != id);
        self.w4g3.entered_x.push(entry);
        if ext.turns_others_face_down {
            let others: Vec<ObjId> = self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| x != id && !self.is_token(x) && self.types_of(x).creature)
                .collect();
            for x in others {
                self.w4g3_turn_down(x, false);
            }
        }
    }

    /// Damage was dealt to the permanent `id`.
    pub(super) fn w4g3_dealt_damage(&mut self, id: ObjId) {
        let entry = (id, self.obj(id).zcc, self.turn);
        self.w4g3.damaged.retain(|e| e.2 == entry.2 && *e != entry);
        self.w4g3.damaged.push(entry);
    }

    /// `p` cast the creature spell `card`.
    pub(super) fn w4g3_creature_cast(&mut self, p: PlayerId, card: ObjId) {
        if self.colors_of(card) == [false; 5] {
            self.fire(
                p,
                When::W4cGrants3(W4cGrants3When::YouCastColorlessCreature),
                None,
            );
        }
    }

    /// Attackers were declared.
    pub(super) fn w4g3_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        if attackers.is_empty() {
            return;
        }
        let total: i64 = attackers.iter().map(|&a| i64::from(self.power(a))).sum();
        let p = self.active;
        let mut whens: Vec<When> = Vec::new();
        for x in self.permanents(p) {
            for t in &self.def_of(x).triggers {
                if let When::W4cGrants3(W4cGrants3When::YouAttackWithTotalPower(n)) = t.when {
                    if total >= i64::from(n) && !whens.contains(&t.when) {
                        whens.push(t.when);
                    }
                }
            }
        }
        for w in whens {
            self.fire(p, w, None);
        }
    }

    /// `card` was exiled from the battlefield, face up, for an ability's cost.
    pub(super) fn w4g3_exiled_for_cost(&mut self, card: ObjId) {
        let o = self.obj(card);
        let entry = (card, o.zcc);
        let exiled = o.zone == Zone::Exile;
        self.w4g3.exiled_for_cost.retain(|e| e.0 != card);
        if exiled && !self.is_token(card) {
            self.w4g3.exiled_for_cost.push(entry);
        }
    }

    // ---------------------------------------------------------------- effects

    /// Resolves this lane's effects (`run_effect`).
    pub(super) fn w4g3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGrants3Effect) {
        let (p, src) = (item.controller, item.source);
        let src_zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        match e {
            W4cGrants3Effect::SlotToCyberman(n) => {
                if let Some(x) = Game::slot_object(item, legal, n) {
                    self.w4g3_turn_down(x, true);
                }
            }
            W4cGrants3Effect::OpponentsMillXToCybermen => {
                let entered = self.w4g3.entered_x.iter().find(|e| (e.0, e.1) == (src, src_zcc));
                let x = usize::from(entered.map_or(0, |e| e.2));
                let mut milled = Vec::new();
                for q in self.opponents(p).collect::<Vec<_>>() {
                    milled.extend(self.mill(q, x));
                }
                let zone_ok = |g: &Game, c: ObjId| matches!(g.obj(c).zone, Zone::Graveyard | Zone::Exile);
                milled.retain(|&c| zone_ok(self, c) && self.types_of(c).creature);
                for c in milled {
                    if zone_ok(self, c) {
                        self.w4g3_put_down(p, c, true, true);
                    }
                }
            }
            W4cGrants3Effect::DamagedPlayersTopToCybermen(n) => {
                let q = self.damaged_player(item);
                let top: Vec<ObjId> = self.players[q].library.iter().rev().take(n).copied().collect();
                for c in top {
                    self.w4g3_put_down(p, c, true, false);
                }
            }
            W4cGrants3Effect::ThatCardToTappedCyberman => {
                let Some(&Chosen::Object(c, zcc)) = item.targets.first() else {
                    return;
                };
                let o = self.obj(c);
                if o.zone != Zone::Graveyard || o.zcc != zcc || self.is_token(c) {
                    return;
                }
                self.w4g3_put_down(p, c, true, true);
                if self.obj(c).zone == Zone::Battlefield {
                    self.obj_mut(c).tapped = true;
                }
            }
            W4cGrants3Effect::ReturnSourceFaceDown => {
                let there = self.still_same_source(item) && self.obj(src).zone == Zone::Graveyard;
                if there && !self.is_token(src) {
                    self.w4g3_put_down(p, src, false, true);
                }
            }
            W4cGrants3Effect::TurnSourceFaceDown => {
                if self.obj(src).zcc == src_zcc {
                    self.w4g3_turn_down(src, false);
                }
            }
            W4cGrants3Effect::ExileGraveyardWithSource(n) => {
                let Some(&Chosen::Player(q)) = item.targets.get(n as usize).filter(|_| legal[n as usize])
                else {
                    return;
                };
                for c in self.players[q].graveyard.clone() {
                    self.move_to(c, Zone::Exile);
                    let o = self.obj(c);
                    if o.zone == Zone::Exile {
                        let entry = (src, src_zcc, c, o.zcc);
                        self.exiled_with.push(entry);
                    }
                }
            }
            W4cGrants3Effect::ExiledWithSourceToCybermen => {
                let cards: Vec<ObjId> = self
                    .exiled_with
                    .iter()
                    .filter(|e| (e.0, e.1) == (src, src_zcc))
                    .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
                    .map(|e| e.2)
                    .filter(|&c| self.types_of(c).creature)
                    .collect();
                for c in cards {
                    self.w4g3_put_down(p, c, true, true);
                }
            }
            W4cGrants3Effect::ExileTargetsControllersCloak => {
                let targets: Vec<(ObjId, PlayerId)> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .map(|x| (x, self.obj(x).controller))
                    .collect();
                let mut cloaking = Vec::new();
                for (x, q) in targets {
                    self.move_to(x, Zone::Exile);
                    let gone = self.obj(x).zone;
                    if gone == Zone::Exile || (self.is_token(x) && gone != Zone::Battlefield) {
                        cloaking.push(q);
                    }
                }
                for q in cloaking {
                    self.w4g3_cloak_top(q);
                }
            }
            W4cGrants3Effect::VillainousArtifactCreaturesOrDraw => {
                self.w4g3.villains = self.opponents(p).collect();
                self.w4g3_next_villain(src, p);
            }
            W4cGrants3Effect::MayTurnCreatureFaceUp => {
                if !self.w4g3_can_turn_up(p).is_empty() {
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::W4cGrants3(W4cGrants3Ask::TurnFaceUp),
                        },
                    );
                }
            }
            W4cGrants3Effect::MayPlayExiledForCost => {
                let paid = item.extra.and_then(|c| {
                    let exiled = &self.w4g3.exiled_for_cost;
                    exiled.iter().copied().find(|e| e.0 == c)
                });
                if let Some((c, zcc)) = paid {
                    let turn = self.turn;
                    let o = self.obj_mut(c);
                    if o.zone == Zone::Exile && o.zcc == zcc {
                        o.playable = Some((p, turn));
                    }
                }
            }
            W4cGrants3Effect::CounterOnEachYour(sub) => {
                let ids: Vec<ObjId> = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).collect();
                for x in ids {
                    self.add_counters(x, 1);
                }
            }
            W4cGrants3Effect::DestroyDamagedYouDontControl => {
                let turn = self.turn;
                let ids: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.obj(x).controller != p && self.types_of(x).creature)
                    .filter(|&x| self.w4g3.damaged.contains(&(x, self.obj(x).zcc, turn)))
                    .collect();
                for x in ids {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.destroy(x);
                    }
                }
            }
            W4cGrants3Effect::DamageAttackersWithoutFlying(n) => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let hit: Vec<ObjId> = attackers
                    .into_iter()
                    .filter(|&a| self.obj(a).zone == Zone::Battlefield && self.types_of(a).creature)
                    .filter(|&a| !self.keywords(a).has(Keywords::FLYING))
                    .collect();
                for a in hit {
                    self.deal_damage(src, Target::Object(a), n);
                }
            }
        }
    }

    /// The face-down creatures `p` controls that can be turned face up (an instant or sorcery card
    /// can't: CR 701.40g).
    fn w4g3_can_turn_up(&self, p: PlayerId) -> Vec<ObjId> {
        self.creatures(p).filter(|&x| self.can_turn_face_up(x)).collect()
    }

    /// The next opponent faces the villainous choice, each after the one before has been carried out
    /// (CR 701.55b).
    fn w4g3_next_villain(&mut self, source: ObjId, you: PlayerId) {
        while !self.w4g3.villains.is_empty() {
            let player = self.w4g3.villains.remove(0);
            if !self.players[player].lost && !self.has_left(player) {
                let why = LpPbWhy::W4cGrants3(W4cGrants3Ask::Villainous { you });
                self.ask(player, Decision::LpPbAsk { source, player, why });
                return;
            }
        }
    }

    /// `LpPbWhy::W4cGrants3`'s answers.
    pub(super) fn w4g3_legal(&self, player: PlayerId, ask: W4cGrants3Ask) -> Vec<Action> {
        match ask {
            // An option that does nothing may be chosen too (CR 701.55a).
            W4cGrants3Ask::Villainous { .. } => vec![Action::Yes, Action::No],
            W4cGrants3Ask::TurnFaceUp => {
                let ids = self.w4g3_can_turn_up(player).into_iter();
                ids.map(Action::Pick).chain(std::iter::once(Action::No)).collect()
            }
        }
    }

    pub(super) fn w4g3_decide(&mut self, source: ObjId, player: PlayerId, ask: W4cGrants3Ask, a: Action) {
        match (ask, a) {
            (W4cGrants3Ask::Villainous { you }, a) => {
                if a == Action::Yes {
                    let ids: Vec<ObjId> = self
                        .creatures(you)
                        .filter(|&x| self.types_of(x).artifact)
                        .collect();
                    for x in ids {
                        self.deal_damage(x, Target::Player(player), 1);
                    }
                } else {
                    // "And chaos ensues": outside a Planechase game there's no plane it could be about
                    // (CR 901).
                    self.draw(you);
                }
                self.w4g3_next_villain(source, you);
            }
            (W4cGrants3Ask::TurnFaceUp, Action::Pick(c)) => self.w4cfd_turn_up(c, player),
            (W4cGrants3Ask::TurnFaceUp, _) => {}
        }
    }
}
