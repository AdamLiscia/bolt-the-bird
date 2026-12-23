//! Push 4 core, lane ctype: three small pieces.
//!
//! - **Choose, then act** ([`W4cCtypeThen`]): a creature type chosen as a spell or ability resolves
//!   (`Decision::ChooseCreatureType`), Cloud Key's card type (`Decision::W4cCtypeCardType`, however it
//!   entered) and Petrified Hamlet's land card name (`Decision::W4cCtypeNameLand`).
//! - **Votes** ([`W4cCtypeVote`], CR 701.38): each player in turn order. A secret council's votes stay
//!   in [`W4cCtypeState`], never in a decision, and lane MD's `SecretVote` says who has voted
//!   (game/mp_md.rs); they're revealed together after the last one.
//! - **"That ability triggers an additional time"** ([`W4cCtypeDoubler`], CR 603.2d): added to what
//!   the other doublers give, once per doubler, never for a delayed or reflexive trigger, an
//!   emblem's or the Ring's.
//!
//! Before each question [`W4cCtypeEffect::Continue`] is queued in front of the resolving entry's
//! other effects, so a voter who leaves the game while voting (CR 800.4a) is passed over.
//!
//! [`W4cCtypeState::on`] is set once a card with a [`W4cCtypeExt`] exists (or Elrond's creatures get
//! their restriction). Until then no hook outside this file does anything.

use super::*;
use crate::card::CardDef;

/// This lane's static abilities on a card (`LpPbExt::w4c_ctype`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCtypeExt {
    pub doubles: Option<W4cCtypeDoubler>,
    /// Cloud Key: "As this enters, choose artifact, creature, enchantment, instant, or sorcery.
    /// Spells you cast of the chosen type cost {N} less to cast."
    pub card_type_discount: u8,
    /// Petrified Hamlet: "Activated abilities of sources with the chosen name can't be activated
    /// unless they're mana abilities. Lands with the chosen name have '{T}: Add {C}.'"
    pub named_lands: bool,
}

/// Whose triggered abilities trigger an additional time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCtypeDoubler {
    /// "If a creature attacking causes a triggered ability of a permanent you control to trigger"
    /// (Isshin): anyone's creature, only conditions about attacking.
    CreatureAttacking,
    /// "If a triggered ability of a legendary creature you control triggers" (Annie Joins Up).
    LegendaryCreature,
    /// "... of a [subtype] creature you control ...", itself included (Splinter, Radical Rat).
    SubtypeCreature(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCtypeEffect {
    /// "Choose a creature type", then this.
    ChooseType(W4cCtypeThen),
    /// Petrified Hamlet's "choose a land card name".
    NameLand,
    Vote(W4cCtypeVote),
    /// Goes on with the vote in progress (never in a script).
    Continue,
}

/// Until end of turn, permanents of the chosen type get this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCtypeThen {
    /// Creatures you control; otherwise permanents you control other than the source.
    pub creatures: bool,
    pub power: i32,
    pub toughness: i32,
    pub keywords: Keywords,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCtypeVote {
    /// Split Decision, about the spell in slot 0.
    DenialOrDuplication,
    /// Magister of Worth.
    GraceOrCondemnation,
    /// Plea for Power.
    TimeOrKnowledge,
    /// Elrond of the White Council (secret).
    FellowshipOrAid,
    /// Trap the Trespassers (secret): a creature you don't control.
    CreatureToTrap,
    /// Council's Judgment: a nonland permanent you don't control.
    PermanentToExile,
}

impl W4cCtypeVote {
    fn secret(self) -> bool {
        matches!(self, W4cCtypeVote::FellowshipOrAid | W4cCtypeVote::CreatureToTrap)
    }

    fn for_a_permanent(self) -> bool {
        matches!(
            self,
            W4cCtypeVote::CreatureToTrap | W4cCtypeVote::PermanentToExile
        )
    }
}

/// A vote in progress.
#[derive(Clone, Debug)]
struct Ballot {
    kind: W4cCtypeVote,
    source: ObjId,
    /// Still to be asked, in order: to vote, then (Elrond) to choose a creature.
    left: Vec<PlayerId>,
    /// Votes so far: for the card's first and second word.
    words: [Vec<PlayerId>; 2],
    /// Votes so far for permanents (with their zone-change counts), one entry per vote.
    objects: Vec<(ObjId, u32)>,
    /// The votes are counted; Elrond's fellowship voters are choosing creatures (`objects`).
    giving: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCtypeState {
    pub on: bool,
    ballot: Option<Ballot>,
    /// The creature type being chosen: for which source, then what.
    type_then: Option<(ObjId, W4cCtypeThen)>,
    /// Cloud Keys' chosen card types (0 artifact, 1 creature, 2 enchantment, 3 instant, 4 sorcery).
    card_types: Vec<(ObjId, u32, u8)>,
    /// Who gets priority once a Cloud Key's type is chosen.
    card_type_then: PlayerId,
    /// Petrified Hamlets' chosen names.
    names: Vec<(ObjId, u32, String)>,
    /// "This creature can't attack its owner."
    spares_owner: Vec<(ObjId, u32)>,
    /// The parts of `Game::triggered` that creatures attacking caused.
    attack_ranges: Vec<(usize, usize)>,
    /// Permanents that left since waiting triggers were last looked at: each with its controller
    /// and how many doublers it had then (leaving looks back in time, CR 603.10a).
    left: Vec<(ObjId, PlayerId, usize)>,
}

impl W4cCtypeState {
    /// `Game::triggered` was emptied: what indexes it is too.
    pub(super) fn triggers_cleared(&mut self) {
        self.attack_ranges.clear();
        self.left.clear();
    }
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4cct_note_def(&mut self, def: usize) {
        self.w4cct.on |= self.defs[def].lp_pb.w4c_ctype != W4cCtypeExt::default();
    }

    pub(super) fn w4cct_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCtypeEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCtypeEffect::ChooseType(then) => {
                // The types they could know of; naming another would do nothing.
                let mut options = self.creature_types_known_to(p);
                options.retain(|t| !NONCREATURE_SUBTYPES.contains(&t.as_str()));
                self.w4cct.type_then = None;
                if !options.is_empty() {
                    self.w4cct.type_then = Some((src, then));
                    self.ask(p, Decision::ChooseCreatureType { card: src, options });
                }
            }
            W4cCtypeEffect::NameLand => {
                let from = self.w4cct_land_names(p);
                if !from.is_empty() {
                    self.ask(p, Decision::W4cCtypeNameLand { source: src, from });
                }
            }
            W4cCtypeEffect::Vote(kind) => {
                if kind.for_a_permanent() && self.w4cct_candidates(p, kind).is_empty() {
                    return; // nothing to vote for
                }
                let left: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
                if kind.secret() {
                    self.mpmd_open(src, left.clone()); // game/mp_md.rs
                }
                self.w4cct.ballot = Some(Ballot {
                    kind,
                    source: src,
                    left,
                    words: [Vec::new(), Vec::new()],
                    objects: Vec::new(),
                    giving: false,
                });
                self.w4cct_continue(item, legal);
            }
            W4cCtypeEffect::Continue => self.w4cct_continue(item, legal),
        }
    }

    // ---- choose, then act ----

    /// `card`'s creature type `t` was chosen; false if this lane didn't ask.
    pub(super) fn w4cct_type_chosen(&mut self, card: ObjId, t: &str) -> bool {
        let Some((_, then)) = self.w4cct.type_then.take_if(|e| e.0 == card) else {
            return false;
        };
        let Some(p) = self.resolving.as_ref().map(|r| r.item.controller) else {
            return false;
        };
        let affected: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| {
                if then.creatures {
                    self.types_of(x).creature
                } else {
                    x != card
                }
            })
            .filter(|&x| self.has_subtype(x, t))
            .collect();
        for obj in affected {
            let zcc = self.obj(obj).zcc;
            self.until_eot.push(Modifier {
                obj,
                zcc,
                power: then.power,
                toughness: then.toughness,
                keywords: then.keywords,
                dies: None,
            });
        }
        true
    }

    /// The first Cloud Key without a type asks its controller; then priority goes to `then`.
    pub(super) fn w4cct_ask_card_type(&mut self, then: PlayerId) -> bool {
        let key = self.battlefield.iter().copied().find(|&x| {
            self.def_of(x).lp_pb.w4c_ctype.card_type_discount > 0
                && !self.has_left(self.obj(x).controller)
                && self.w4cct_card_type(x).is_none()
        });
        let Some(card) = key else { return false };
        self.w4cct.card_type_then = then;
        self.ask(self.obj(card).controller, Decision::W4cCtypeCardType { card });
        true
    }

    pub(super) fn w4cct_card_type_chosen(&mut self, card: ObjId, t: u8) {
        let zcc = self.obj(card).zcc;
        self.w4cct.card_types.retain(|e| e.0 != card);
        self.w4cct.card_types.push((card, zcc, t));
        self.give_priority(self.w4cct.card_type_then);
    }

    fn w4cct_card_type(&self, key: ObjId) -> Option<u8> {
        let zcc = self.obj(key).zcc;
        let found = self.w4cct.card_types.iter().find(|e| e.0 == key && e.1 == zcc);
        found.map(|e| e.2)
    }

    /// How much less the spell `c`, cast with `mode`, costs because of `key`.
    pub(super) fn w4cct_discount(&self, key: ObjId, c: ObjId, mode: CastMode) -> usize {
        let less = self.def_of(key).lp_pb.w4c_ctype.card_type_discount as usize;
        if less == 0 {
            return 0;
        }
        let d = self.def_of(c);
        let t = d.types;
        let mut is = [t.artifact, t.creature, t.enchantment, t.instant, t.sorcery];
        if mode.mode == Some(OMEN_MODE) && !d.zones.room {
            // The instant or sorcery half (an Omen, an Adventure, a split card).
            let instant = d.omen.as_ref().is_some_and(|o| o.instant);
            is = [false, false, false, instant, !instant];
        }
        match self.w4cct_card_type(key) {
            Some(k) if is.get(k as usize) == Some(&true) => less,
            _ => 0,
        }
    }

    /// The land cards `p` may name, one per name: those in public zones, and their own (a player
    /// knows their own deck). Sorted by name, so that the order of a library doesn't show.
    fn w4cct_land_names(&self, p: PlayerId) -> Vec<ObjId> {
        let mut all = self.battlefield.clone();
        for q in self.seats() {
            all.extend(&self.players[q].graveyard);
        }
        all.extend(&self.players[p].hand);
        let mut library = self.players[p].library.clone();
        library.sort();
        all.extend(library);
        let mut from: Vec<ObjId> = Vec::new();
        for c in all {
            let d = self.def_of(c);
            let new = |&x: &ObjId| self.def_of(x).name != d.name;
            if d.types.land && !self.is_token(c) && from.iter().all(new) {
                from.push(c);
            }
        }
        from.sort_by(|&a, &b| self.def_of(a).name.cmp(&self.def_of(b).name));
        from
    }

    /// Whether a Petrified Hamlet's chosen name is `id`'s.
    fn w4cct_named(&self, id: ObjId) -> bool {
        let name = &self.def_of(id).name;
        self.w4cct.names.iter().any(|(h, zcc, n)| {
            let o = self.obj(*h);
            o.zone == Zone::Battlefield && o.zcc == *zcc && n == name && !self.lost_abilities(*h)
        })
    }

    /// Lands with the chosen name have "{T}: Add {C}". `out` has one entry per mana, so a land whose
    /// own ability makes two or more at once keeps only that one.
    pub(super) fn w4cct_named_mana(&self, p: PlayerId, out: &mut Vec<(ObjId, ManaSource)>) {
        if self.w4cct.names.is_empty() {
            return;
        }
        for id in self.permanents(p) {
            if !self.types_of(id).land || !self.w4cct_named(id) {
                continue;
            }
            match out.iter().filter(|e| e.0 == id).count() {
                0 => {
                    // Blood Moon doesn't take away what other effects grant (CR 305.7).
                    let keeps = !self.lost_abilities(id) || self.blood_mooned(id);
                    if keeps && self.can_tap(id) && !self.activation_stopped(id) && !self.abolished(p, id) {
                        let c = ManaSource {
                            colorless: true,
                            ..ManaSource::default()
                        };
                        out.push((id, c));
                    }
                }
                1 => out
                    .iter_mut()
                    .filter(|e| e.0 == id)
                    .for_each(|e| e.1.colorless = true),
                _ => {}
            }
        }
    }

    /// Whether the land `id` has "{T}: Add {C}" from a Petrified Hamlet.
    pub(super) fn w4cct_named_land(&self, id: ObjId) -> bool {
        self.types_of(id).land && self.w4cct_named(id) && (!self.lost_abilities(id) || self.blood_mooned(id))
    }

    /// Takes out what this lane forbids: activated abilities of sources with a chosen name (in any
    /// zone; mana abilities and unlocking a door are fine), and attacks at an owner.
    pub(super) fn w4cct_filter(&self, v: &mut Vec<Action>) {
        if !self.w4cct.names.is_empty() {
            v.retain(|&a| {
                let (id, n) = match a {
                    Action::Activate(id, n) | Action::ActivateWith(id, n, _) => (id, n),
                    Action::ActivateX { id, n, .. } => (id, n),
                    Action::Loyalty(id, _) => return !self.w4cct_named(id),
                    _ => return true,
                };
                !self.w4cct_named(id)
                    || n >= ROOM_UNLOCK && self.def_of(id).zones.room
                    || self.is_mana_ability(id, n)
            });
        }
        let Pending::DeclareAttackers(p) = self.pending else {
            return;
        };
        if self.w4cct.spares_owner.is_empty() {
            return;
        }
        let before = v.len();
        v.retain(|&a| !self.w4cct_attack_barred(a));
        if v.len() < before && !v.contains(&Action::FinishAttacks) {
            // CR 508.1d: a creature with nothing left to attack doesn't have to.
            let forced = self.must_attack_turn[p] == self.turn && self.turn > 0;
            let owed = v.iter().any(|&a| match a {
                Action::Attack(c) | Action::AttackPlayer(c, _) | Action::AttackPlaneswalker(c, _) => {
                    forced || self.def_of(c).must_attack || self.is_goaded(c) || self.mpmb_must_attack(c)
                }
                _ => false,
            });
            if !owed {
                v.push(Action::FinishAttacks);
            }
        }
    }

    /// "This creature can't attack its owner" (their planeswalkers and battles it can).
    pub(super) fn w4cct_attack_barred(&self, a: Action) -> bool {
        let (c, q) = match a {
            _ if self.w4cct.spares_owner.is_empty() => return false,
            Action::Attack(c) if !self.attacking_planeswalker => (c, self.defender()),
            Action::AttackPlayer(c, q) => (c, q),
            _ => return false,
        };
        let o = self.obj(c);
        o.owner == q && self.w4cct.spares_owner.contains(&(c, o.zcc)) && !self.lost_abilities(c)
    }

    // ---- votes ----

    /// What can be voted for in `p`'s vote now.
    fn w4cct_candidates(&self, p: PlayerId, kind: W4cCtypeVote) -> Vec<ObjId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).controller != p)
            .filter(|&x| {
                let t = self.types_of(x);
                if kind == W4cCtypeVote::CreatureToTrap {
                    t.creature
                } else {
                    !t.land
                }
            })
            .collect()
    }

    /// Asks the next voter (or, for Elrond, chooser), or does what was voted for.
    fn w4cct_continue(&mut self, item: &StackItem, legal: &[bool]) {
        let p = item.controller;
        loop {
            let Some(b) = self.w4cct.ballot.as_mut() else {
                return;
            };
            if b.left.is_empty() {
                break;
            }
            let (q, kind, source, giving) = (b.left.remove(0), b.kind, b.source, b.giving);
            if self.has_left(q) {
                continue; // CR 800.4a
            }
            let d = match kind {
                _ if giving => {
                    let from: Vec<ObjId> = self.creatures(q).collect();
                    if from.is_empty() {
                        continue;
                    }
                    Decision::W4cCtypeGiveCreature { from }
                }
                W4cCtypeVote::DenialOrDuplication => Decision::W4cCtypeVoteDenialOrDuplication { source },
                W4cCtypeVote::GraceOrCondemnation => Decision::W4cCtypeVoteGraceOrCondemnation { source },
                W4cCtypeVote::TimeOrKnowledge => Decision::W4cCtypeVoteTimeOrKnowledge { source },
                W4cCtypeVote::FellowshipOrAid => Decision::W4cCtypeVoteFellowshipOrAid { source },
                W4cCtypeVote::CreatureToTrap | W4cCtypeVote::PermanentToExile => {
                    let from = self.w4cct_candidates(p, kind);
                    if from.is_empty() {
                        continue;
                    }
                    Decision::W4cCtypeVotePermanent { source, from }
                }
            };
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneW4cCtype(W4cCtypeEffect::Continue));
            }
            return self.ask(q, d);
        }
        self.mpmd_reveal(); // every secret vote at once (nothing if it was open)
        let Some(mut b) = self.w4cct.ballot.take() else {
            return;
        };
        let first_wins = b.words[0].len() > b.words[1].len();
        match b.kind {
            W4cCtypeVote::DenialOrDuplication => {
                let e = if first_wins {
                    Effect::Counter(0)
                } else {
                    Effect::CopyTargetSpell(0)
                };
                self.run_effect(item, legal, e);
            }
            W4cCtypeVote::TimeOrKnowledge => {
                let e = if first_wins {
                    Effect::ExtraTurn
                } else {
                    Effect::Draw { who: Who::You, n: 3 }
                };
                self.run_effect(item, legal, e);
            }
            W4cCtypeVote::GraceOrCondemnation if first_wins => {
                let cards: Vec<ObjId> = self
                    .apnap()
                    .flat_map(|q| self.players[q].graveyard.clone())
                    .filter(|&c| self.def_of(c).types.creature)
                    .collect();
                for &c in &cards {
                    self.move_to(c, Zone::Battlefield);
                }
                self.entered_together(&cards);
            }
            W4cCtypeVote::GraceOrCondemnation => {
                let o = self.obj(item.source);
                let me = item.source_zcc.is_none_or(|z| z == o.zcc).then_some(item.source);
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| Some(x) != me && self.types_of(x).creature)
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            W4cCtypeVote::CreatureToTrap => {
                for (x, n) in self.w4cct_tally(&b.objects) {
                    if !self.cant_have_counters(x) {
                        let q = self.obj(x).controller;
                        let n = n as i32 * self.doubling(q);
                        self.obj_mut(x).stun += n;
                        self.counters_placed(q, n);
                        self.counter_put_on(x);
                    }
                    self.become_tapped(x);
                }
            }
            W4cCtypeVote::PermanentToExile => {
                let votes = self.w4cct_tally(&b.objects);
                let most = votes.iter().map(|e| e.1).max().unwrap_or(0);
                for (x, n) in votes {
                    if n == most {
                        self.move_to(x, Zone::Exile);
                    }
                }
            }
            W4cCtypeVote::FellowshipOrAid if !b.giving => {
                // "Starting with the player whose turn it is", one creature per fellowship vote.
                b.giving = true;
                b.left = self.apnap().filter(|q| b.words[0].contains(q)).collect();
                self.w4cct.ballot = Some(b);
                self.w4cct_continue(item, legal);
            }
            W4cCtypeVote::FellowshipOrAid => {
                for (x, _) in self.w4cct_tally(&b.objects) {
                    self.lppd_give_control(x, p); // game/lp_pd.rs
                    let e = (x, self.obj(x).zcc);
                    self.w4cct.on = true;
                    if !self.w4cct.spares_owner.contains(&e) {
                        self.w4cct.spares_owner.push(e);
                    }
                }
                for _ in 0..b.words[1].len() {
                    for x in self.creatures(p).collect::<Vec<_>>() {
                        self.add_counters(x, 1);
                    }
                }
            }
        }
    }

    /// Each permanent voted for that's still there, with its votes.
    fn w4cct_tally(&self, votes: &[(ObjId, u32)]) -> Vec<(ObjId, usize)> {
        let mut out: Vec<(ObjId, usize)> = Vec::new();
        for &(x, zcc) in votes {
            let o = self.obj(x);
            if o.zone != Zone::Battlefield || o.zcc != zcc {
                continue;
            }
            match out.iter_mut().find(|e| e.0 == x) {
                Some(e) => e.1 += 1,
                None => out.push((x, 1)),
            }
        }
        out
    }

    pub(super) fn w4cct_legal(&self, d: &Decision) -> Vec<Action> {
        match d {
            Decision::W4cCtypeCardType { .. } => (0..5).map(Action::Mode).collect(),
            Decision::W4cCtypeNameLand { from, .. }
            | Decision::W4cCtypeVotePermanent { from, .. }
            | Decision::W4cCtypeGiveCreature { from } => from.iter().copied().map(Action::Pick).collect(),
            _ => vec![Action::Mode(0), Action::Mode(1)],
        }
    }

    /// `p` answered one of this lane's decisions (all but `W4cCtypeCardType`).
    pub(super) fn w4cct_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::W4cCtypeNameLand { source, .. }, Action::Pick(c)) => {
                let o = self.obj(source);
                if o.zone == Zone::Battlefield {
                    let e = (source, o.zcc, self.def_of(c).name.clone());
                    self.w4cct.names.push(e);
                }
            }
            (_, Action::Pick(c)) => {
                let zcc = self.obj(c).zcc;
                let Some(b) = self.w4cct.ballot.as_mut() else {
                    return;
                };
                b.objects.push((c, zcc));
                if b.kind.secret() && !b.giving {
                    self.mpmd_voted(p, SecretChoice::Object(c));
                }
            }
            (_, Action::Mode(m)) => {
                let Some(b) = self.w4cct.ballot.as_mut() else {
                    return;
                };
                b.words[usize::from(m == 1)].push(p);
                if b.kind.secret() {
                    let word = if m == 1 { "aid" } else { "fellowship" };
                    self.mpmd_voted(p, SecretChoice::Word(word));
                }
            }
            _ => {}
        }
    }

    // ---- "that ability triggers an additional time" ----

    /// The triggers waiting since `from` were caused by a creature attacking.
    #[inline]
    pub(super) fn w4cct_attacking(&mut self, from: usize) {
        if self.w4cct.on && from < self.triggered.len() {
            self.w4cct.attack_ranges.push((from, self.triggered.len()));
        }
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4cct_leaving(&mut self, id: ObjId) {
        let n = self.w4cct_doublers_of(id);
        if n > 0 {
            let q = self.obj(id).controller;
            self.w4cct.left.push((id, q, n));
        }
    }

    /// How many doublers cover any triggered ability of the permanent `x`.
    fn w4cct_doublers_of(&self, x: ObjId) -> usize {
        self.permanents(self.obj(x).controller)
            .filter(|&d| match self.def_of(d).lp_pb.w4c_ctype.doubles {
                Some(W4cCtypeDoubler::LegendaryCreature) => {
                    let t = self.types_of(x);
                    t.legendary && t.creature && !self.lost_abilities(d)
                }
                Some(W4cCtypeDoubler::SubtypeCreature(s)) => {
                    self.types_of(x).creature && self.has_subtype(x, s) && !self.lost_abilities(d)
                }
                Some(W4cCtypeDoubler::CreatureAttacking) | None => false,
            })
            .count()
    }

    /// The waiting triggers `from..to` (each looked at once, without other doublers' copies made
    /// while looking) trigger again, once for each doubler of this lane.
    pub(super) fn w4cct_double(&mut self, from: usize, to: usize) {
        let isshins: Vec<PlayerId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&d| {
                let e = &self.def_of(d).lp_pb.w4c_ctype;
                e.doubles == Some(W4cCtypeDoubler::CreatureAttacking) && !self.lost_abilities(d)
            })
            .map(|d| self.obj(d).controller)
            .collect();
        for i in from..to.min(self.triggered.len()) {
            let item = self.triggered[i].clone();
            let c = item.controller;
            let Some(x) = self.w4cct_ability_of(&item) else {
                continue;
            };
            let here = self.obj(x).zone == Zone::Battlefield;
            let mine = here && self.obj(x).controller == c;
            let mut n = 0;
            if mine && self.w4cct.attack_ranges.iter().any(|&(a, b)| a <= i && i < b) {
                n += isshins.iter().filter(|&&q| q == c).count();
            }
            if mine {
                n += self.w4cct_doublers_of(x);
            } else if !here {
                let e = self.w4cct.left.iter().rev().find(|e| e.0 == x && e.1 == c);
                n += e.map_or(0, |e| e.2);
            }
            for _ in 0..n {
                self.triggered.push(item.clone());
            }
        }
        self.triggered_scanned = self.triggered.len();
        self.w4cct.triggers_cleared();
    }

    /// The object whose own triggered ability `t` is: its source, or the creature an effect gave
    /// "whenever this creature attacks" to. `None` for a delayed or reflexive trigger (CR 603.2d),
    /// an emblem's, a dungeon's, the Ring's, the monarch's or the initiative's.
    fn w4cct_ability_of(&self, t: &StackItem) -> Option<ObjId> {
        let n = match t.kind {
            StackKind::Trigger(n) => n,
            StackKind::Ward { .. }
            | StackKind::WardLife { .. }
            | StackKind::WardDiscard { .. }
            | StackKind::WardSacrifice { .. }
            | StackKind::Offspring
            | StackKind::SacrificeWhenTargeted { .. }
            | StackKind::Undying
            | StackKind::UpkeepTokenCopy { .. }
            | StackKind::Myriad => return Some(t.source),
            _ => return None,
        };
        let emblem = self.emblems.iter().any(|(q, k, card)| {
            let trigger = match *k {
                EmblemKind::Triggered { trigger, .. }
                | EmblemKind::OnYourColorSpellCast { trigger, .. }
                | EmblemKind::OnAnySpellCast { trigger } => trigger,
                _ => return false,
            };
            *q == t.controller && *card == t.source && trigger == n
        });
        if emblem {
            return None;
        }
        let d = self.def_of(t.source);
        let when = d.triggers.get(n).map(|tr| tr.when);
        if let Some(c) = t.extra {
            let granted = when == Some(When::OtherCreatureAttacksGranted)
                || self
                    .granted_attack
                    .iter()
                    .any(|e| e.0 == c && e.2 == t.source && e.3 == n && e.4 == self.turn);
            if granted {
                return Some(c);
            }
        }
        if d.lp_pa.grants_dethrone_trigger == Some(n) {
            // Marchesa: the attacking creature's own ability.
            return t.targets.iter().find_map(|c| match *c {
                Chosen::Object(x, _) => Some(x),
                _ => None,
            });
        }
        if when == Some(When::Never) && (w4cct_made_by_effect(d, n) || w4cct_given_away(d, n)) {
            return None;
        }
        Some(t.source)
    }
}

/// Whether an effect of `d` creates its `When::Never` trigger `n` as a delayed or reflexive trigger
/// (or grants it). The other `Never` triggers are the card's own, fired by one of its flags. Read
/// from the definition's debug form, where every effect that does so names the trigger as
/// `trigger: n`, `...Reflexive...(n)`, `Delayed...(n)` or `...Next...(n)`; flags are called
/// `..._trigger`, or hold the number in `Some`.
fn w4cct_made_by_effect(d: &CardDef, n: usize) -> bool {
    let s = format!("{d:?}");
    let field = [format!(" trigger: {n},"), format!(" trigger: {n} ")];
    if field.iter().any(|f| s.contains(f.as_str())) {
        return true;
    }
    let arg = format!("({n})");
    s.match_indices(arg.as_str()).any(|(i, _)| {
        let head = &s[..i];
        let from = head
            .rfind(|c: char| !c.is_alphanumeric() && c != '_')
            .map_or(0, |k| k + 1);
        let name = &head[from..];
        ["Reflexive", "Delayed", "Next"].iter().any(|w| name.contains(w))
    })
}

/// Whether `d` gives its `When::Never` trigger `n` to spells, cards or other permanents (cascade,
/// storm, casualty, miracle, Bello's and Kira's grants), or has it as a delayed trigger that isn't
/// named by number (Codie, earthbend).
fn w4cct_given_away(d: &CardDef, n: usize) -> bool {
    if d.kira_trigger == Some(n) || d.lp_pa.earthbend_return_trigger == Some(n) {
        return true;
    }
    if d.animates_big_noncreatures_your_turn {
        return true;
    }
    let s = d
        .triggers
        .get(n)
        .map_or(String::new(), |t| format!("{:?}", t.ability.effects));
    [
        "Cascade",
        "StormCopyExtra",
        "CasualtyCopy",
        "MiracleCastWindowExtra",
        "CodieExileUntilLesser",
    ]
    .iter()
    .any(|w| s.contains(w))
}
