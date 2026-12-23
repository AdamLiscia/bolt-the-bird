//! Cards push 4, core lane atktrig: attack triggers that know the attacking creature, the attacking
//! player and the defending player, and "attacks and isn't blocked" for any creature. Every hook
//! sits behind `W4cAtktrigState::on`, set by `Game::w4cat_note_def` when a card definition with a
//! `When::W4cAtktrig` trigger or a [`W4cAtktrigExt`] piece is added to the game.
//!
//! **The record.** Each trigger here carries, at every seat count:
//! - `StackItem::extra`: the creature that attacked (or the commander that entered), "it";
//! - `StackItem::amount`: that creature's zone-change count, so "it" is only ever that object;
//! - `StackItem::about`: the defending player of that creature (CR 508.5: the player it attacks,
//!   the controller of the planeswalker or the protector of the battle), or for "whenever enchanted
//!   player is attacked" the attacking player.
//!
//! `W4cAtktrigState::attacks` is the declaration itself, with the planeswalker or battle attacked.
//!
//! Attack triggers are created as all attackers have been declared (`Action::FinishAttacks`), when
//! what each attacks is known (a two-player `Action::AttackPlaneswalker` records its planeswalker
//! only after the creature was declared).

use super::*;
use crate::card::W4cAtktrigExt;
use crate::effect::{
    W4cAtktrigAfter, W4cAtktrigAttackers, W4cAtktrigCount, W4cAtktrigEffect, W4cAtktrigWhen, W4cAtktrigWho,
    W4cAtktrigWhose,
};

/// One creature declared as an attacker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cAtktrigAttack {
    pub creature: ObjId,
    pub zcc: u32,
    /// Its defending player (CR 508.5).
    pub defender: PlayerId,
    /// The planeswalker or battle it attacks instead of a player, with its zone-change count.
    pub at: Option<(ObjId, u32)>,
}

/// A creature that left the battlefield: (it, its zone-change count, the turn, the Auras and
/// Equipment attached to it as it left).
type Left = (ObjId, u32, u32, Vec<ObjId>);

/// An attacker that left the battlefield, as it last was there.
#[derive(Clone, Copy, Debug)]
struct Gone {
    creature: ObjId,
    zcc: u32,
    controller: PlayerId,
    /// The player it was attacking (`Game::w4cat_attacked_player`).
    attacking: Option<PlayerId>,
    /// How many counters it had, of every kind.
    counters: i32,
}

#[derive(Clone, Debug, Default)]
pub struct W4cAtktrigState {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// The latest declaration of attackers.
    pub attacks: Vec<W4cAtktrigAttack>,
    /// The creatures that left this turn with something attached (CR 608.2h).
    left: Vec<Left>,
    /// The attackers of the latest declaration that left the battlefield, as they last were (CR
    /// 608.2h).
    gone: Vec<Gone>,
    /// The creatures each `OneOrMoreAttack` trigger of the latest declaration is about, with their
    /// zone-change counts: the trigger's `amount` is the place in this list.
    groups: Vec<Vec<(ObjId, u32)>>,
    /// "Whenever a creature blocks this turn": (source, its trigger, the controller, the turn).
    block_watch: Vec<(ObjId, usize, PlayerId, u32)>,
    /// "Whenever a creature you control attacks this turn": the same.
    attack_watch: Vec<(ObjId, usize, PlayerId, u32)>,
    /// "Creatures attacking the last chosen player have menace" (Triarch Stalker): (source, its
    /// zone-change count, that player).
    pub menace_against: Vec<(ObjId, u32, PlayerId)>,
    /// The choice in progress (`LpPbWhy::W4cAtktrig`).
    pick: Option<Asking>,
}

/// What a `LpPbWhy::W4cAtktrig` choice is. Every player may see it, so it names nothing hidden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAtktrigPick {
    /// Curse of Chaos, asked of the attacking player: `Pick` a card to discard (then they draw), or
    /// `No`.
    DiscardToDraw,
    /// Curse of Shallow Graves, asked of the attacking player: `Yes` creates the tapped `def` token.
    TappedToken { def: usize },
    /// Inniaz: `Pick` the nonland permanent `from` controls that `to` gains control of.
    TakenFromTheRight { to: PlayerId, from: PlayerId },
    /// Hunter's Axe: `Yes` gives the creature trample, `No` deathtouch.
    TrampleOrDeathtouch(ObjId),
    /// What a creature put onto the battlefield attacking attacks (CR 508.4): `ChoosePlayer`, or
    /// `Pick` a planeswalker or battle.
    WhatItAttacks,
    /// Zara: `Pick` a creature card from `from`'s hand, or `No`.
    FromTheirHand { from: PlayerId },
    /// Nyssa: `Pick` another artifact to sacrifice, or `No` when done.
    SacrificeArtifact,
    /// Mirkwood Trapper, asked of the attacking player: `Pick` the attacking creature that gets
    /// +P/+T.
    AttackerGets { power: i32, toughness: i32 },
    /// Triarch Stalker: `ChoosePlayer` an opponent.
    WhoseAttackersHaveMenace,
}

/// What this lane puts onto the battlefield attacking.
#[derive(Clone, Copy, Debug)]
enum Entering {
    /// This token, just created.
    Token(ObjId),
    /// Zara's card, attacking this player or a planeswalker they control.
    Card(ObjId, PlayerId),
}

/// What a creature attacks: the defending player, and the planeswalker or battle if it's one.
type Attacked = (PlayerId, Option<ObjId>);

#[derive(Clone, Debug)]
struct Asking {
    kind: W4cAtktrigPick,
    src: ObjId,
    player: PlayerId,
    cards: Vec<ObjId>,
    yes: bool,
    no: bool,
    /// Inniaz: the (new controller, player to their right) pairs still to choose for.
    left: Vec<(PlayerId, PlayerId)>,
    /// Inniaz: the permanents chosen, their zone-change counts and new controllers.
    taken: Vec<(ObjId, u32, PlayerId)>,
    /// `WhatItAttacks`: the players on offer.
    players: Vec<PlayerId>,
    /// `WhatItAttacks`: what the choice is for, and the tokens still to choose for after it.
    entering: Option<Entering>,
    rest: Vec<ObjId>,
    /// Nyssa: the artifacts chosen, and the trigger that follows.
    given: (Vec<ObjId>, usize),
}

impl Asking {
    fn new(kind: W4cAtktrigPick, src: ObjId, player: PlayerId) -> Asking {
        Asking {
            kind,
            src,
            player,
            cards: Vec::new(),
            yes: false,
            no: false,
            left: Vec::new(),
            taken: Vec::new(),
            players: Vec::new(),
            entering: None,
            rest: Vec::new(),
            given: (Vec::new(), 0),
        }
    }
}

impl Game {
    pub(super) fn w4cat_note_def(&mut self, def: usize) {
        let has = |d: &crate::card::CardDef| {
            d.lp_pb.w4c_atktrig != W4cAtktrigExt::default()
                || d.triggers.iter().any(|t| matches!(t.when, When::W4cAtktrig(_)))
        };
        let d = &self.defs[def];
        let on = has(d) || d.back.as_deref().is_some_and(has);
        self.w4cat.on |= on;
    }

    // ---- The triggers ----

    /// Every trigger of this lane on the battlefield: (its source, that one's controller, the
    /// trigger's number, its event).
    fn w4cat_watchers(&self) -> Vec<(ObjId, PlayerId, usize, W4cAtktrigWhen)> {
        let mut v = Vec::new();
        for q in self.seats() {
            for x in self.permanents(q) {
                let triggers = &self.def_of(x).triggers;
                if !triggers.iter().any(|t| matches!(t.when, When::W4cAtktrig(_))) || self.lost_abilities(x) {
                    continue;
                }
                for (n, t) in triggers.iter().enumerate() {
                    if let When::W4cAtktrig(w) = t.when {
                        v.push((x, q, n, w));
                    }
                }
            }
        }
        v
    }

    /// `x`'s trigger `n`, controlled by `p`, about the creature `it` and the player `about`.
    fn w4cat_push(&mut self, x: ObjId, p: PlayerId, n: usize, it: Option<ObjId>, about: Option<PlayerId>) {
        let amount = it.map_or(0, |c| self.obj(c).zcc as i32);
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra: it,
            amount,
            about,
            ..Game::casting(x, p)
        });
    }

    /// All attackers were declared (at least one).
    pub(super) fn w4cat_attacks_declared(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let attacks: Vec<W4cAtktrigAttack> = c
            .attackers
            .iter()
            .map(|&a| W4cAtktrigAttack {
                creature: a,
                zcc: self.obj(a).zcc,
                defender: self.defending_player(a),
                at: c
                    .at_planeswalker
                    .iter()
                    .find(|e| e.0 == a)
                    .map(|e| (e.1, self.obj(e.1).zcc)),
            })
            .collect();
        self.w4cat.attacks = attacks.clone();
        self.w4cat.groups.clear();
        self.w4cat.gone.clear();
        let (active, turn) = (self.active, self.turn);
        self.w4cat.attack_watch.retain(|e| e.3 == turn);
        for (s, n, q, _) in self.w4cat.attack_watch.clone() {
            for a in &attacks {
                if self.obj(a.creature).controller == q {
                    self.w4cat_push(s, q, n, Some(a.creature), Some(a.defender));
                }
            }
        }
        for (x, q, n, w) in self.w4cat_watchers() {
            match w {
                W4cAtktrigWhen::AttachedAttacks { granted, alone } => {
                    let host = self.obj(x).attached_to;
                    let Some(a) = attacks.iter().find(|a| host == Some((a.creature, a.zcc))) else {
                        continue;
                    };
                    // CR 506.5: it attacks alone if it's the only creature declared.
                    if alone && attacks.len() != 1 {
                        continue;
                    }
                    // An ability the creature has is its controller's (CR 113.8, 603.3a).
                    let p = if granted {
                        self.obj(a.creature).controller
                    } else {
                        q
                    };
                    self.w4cat_push(x, p, n, Some(a.creature), Some(a.defender));
                }
                W4cAtktrigWhen::EnchantedPlayerAttacked => {
                    // Attacking their planeswalker or a battle isn't attacking them.
                    let who = self.obj(x).enchanted_player;
                    if attacks.iter().any(|a| a.at.is_none() && Some(a.defender) == who) {
                        self.w4cat_push(x, q, n, None, Some(active));
                    }
                }
                W4cAtktrigWhen::YourFliersAttack(k) => {
                    let fliers = attacks
                        .iter()
                        .filter(|a| self.keywords(a.creature).has(Keywords::FLYING))
                        .count();
                    if q == active && fliers >= k as usize {
                        self.w4cat_push(x, q, n, None, None);
                    }
                }
                W4cAtktrigWhen::YourCommanderEntersOrAttacks => {
                    for a in &attacks {
                        if self.is_commander(a.creature) && self.obj(a.creature).controller == q {
                            self.w4cat_push(x, q, n, Some(a.creature), Some(a.defender));
                        }
                    }
                }
                W4cAtktrigWhen::ThisUnblocked
                | W4cAtktrigWhen::YourSubtypeUnblocked(_)
                | W4cAtktrigWhen::YoursBecomesBlocked
                | W4cAtktrigWhen::OpponentsFirstDrawOffTurn => {}
                W4cAtktrigWhen::CreatureAttacks(who) => {
                    for a in &attacks {
                        if self.w4cat_who(x, q, who, a.creature, attacks.len()) {
                            self.w4cat_push(x, q, n, Some(a.creature), Some(a.defender));
                        }
                    }
                }
                W4cAtktrigWhen::CreatureAttacksAPlayer { who, you } => {
                    for a in &attacks {
                        if a.at.is_none()
                            && (a.defender == q) == you
                            && self.w4cat_who(x, q, who, a.creature, attacks.len())
                        {
                            self.w4cat_push(x, q, n, Some(a.creature), Some(a.defender));
                        }
                    }
                }
                W4cAtktrigWhen::OneOrMoreAttack(who) | W4cAtktrigWhen::OneOrMoreAttackPlayers(who) => {
                    let players = matches!(w, W4cAtktrigWhen::OneOrMoreAttackPlayers(_));
                    let group: Vec<(ObjId, u32)> = attacks
                        .iter()
                        .filter(|a| a.at.is_none() || !players)
                        .filter(|a| self.w4cat_who(x, q, who, a.creature, attacks.len()))
                        .map(|a| (a.creature, a.zcc))
                        .collect();
                    if !group.is_empty() {
                        self.w4cat_push(x, q, n, None, None);
                        if let Some(t) = self.triggered.last_mut() {
                            t.amount = self.w4cat.groups.len() as i32;
                        }
                        self.w4cat.groups.push(group);
                    }
                }
                W4cAtktrigWhen::SomeAttackAPlayer { at_least, who } => {
                    let hits: Vec<PlayerId> = attacks
                        .iter()
                        .filter(|a| a.at.is_none() && self.w4cat_who(x, q, who, a.creature, attacks.len()))
                        .map(|a| a.defender)
                        .collect();
                    let seats = self.n_players();
                    for d in (0..seats).map(|k| (active + k) % seats) {
                        let creatures = hits.iter().filter(|&&h| h == d).count();
                        if creatures >= at_least.max(1) as usize {
                            self.w4cat_push(x, q, n, None, Some(d));
                        }
                    }
                }
                W4cAtktrigWhen::APlayerAttacksYou | W4cAtktrigWhen::APlayerDoesntAttackYou => {
                    let you = attacks.iter().any(|a| a.at.is_none() && a.defender == q);
                    if you == (w == W4cAtktrigWhen::APlayerAttacksYou) {
                        self.w4cat_push(x, q, n, None, Some(active));
                    }
                }
                W4cAtktrigWhen::YouAttackInitiativeHolder => {
                    let holder = self.initiative.map(|(h, _)| h);
                    if q == active
                        && attacks
                            .iter()
                            .any(|a| a.at.is_none() && Some(a.defender) == holder)
                    {
                        self.w4cat_push(x, q, n, None, holder);
                    }
                }
                W4cAtktrigWhen::AttachedAttacksMonarch => {
                    let host = self.obj(x).attached_to;
                    let monarch = self.monarch.map(|(m, _)| m);
                    if let Some(a) = attacks.iter().find(|a| host == Some((a.creature, a.zcc))) {
                        if a.at.is_none() && monarch == Some(a.defender) {
                            self.w4cat_push(x, q, n, Some(a.creature), Some(a.defender));
                        }
                    }
                }
            }
        }
    }

    /// Whether the attacker `c`, one of `attackers` declared, is one that `who` on the permanent `x`
    /// of `q` looks for.
    fn w4cat_who(&self, x: ObjId, q: PlayerId, who: W4cAtktrigWho, c: ObjId, attackers: usize) -> bool {
        let whose = match who.whose {
            W4cAtktrigWhose::This => c == x,
            W4cAtktrigWhose::Yours => self.obj(c).controller == q,
            W4cAtktrigWhose::Anyones => true,
            W4cAtktrigWhose::Opponents => self.obj(c).controller != q,
            W4cAtktrigWhose::EnchantedByYourAura => self
                .w4cat_attached(c)
                .into_iter()
                .any(|a| self.obj(a).controller == q && !self.has_subtype(a, "Equipment")),
        };
        let number = match who.attackers {
            W4cAtktrigAttackers::Any => true,
            W4cAtktrigAttackers::One => attackers == 1,
            W4cAtktrigAttackers::TwoOrMore => attackers > 1,
        };
        whose
            && number
            && who.subtype.is_none_or(|s| self.has_subtype(c, s))
            && !(who.nontoken && self.is_token(c))
            && self.keywords(c).has(who.keywords)
    }

    /// Blockers were declared, or nobody could block (CR 509.3g): each attacking creature that isn't
    /// blocked, whatever it attacks. Each creature that blocks, once (CR 509.3a), for "whenever a
    /// creature blocks this turn".
    pub(super) fn w4cat_unblocked(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let turn = self.turn;
        self.w4cat.block_watch.retain(|e| e.3 == turn);
        let mut blockers: Vec<ObjId> = Vec::new();
        for &(b, _) in &c.blocks {
            if !blockers.contains(&b) {
                blockers.push(b);
            }
        }
        let (blocked, unblocked): (Vec<ObjId>, Vec<ObjId>) =
            c.attackers.iter().copied().partition(|&a| c.is_blocked(a));
        for (s, n, q, _) in self.w4cat.block_watch.clone() {
            if self.has_left(q) {
                continue; // CR 800.4d
            }
            for &b in &blockers {
                let whose = self.obj(b).controller;
                self.w4cat_push(s, q, n, Some(b), Some(whose));
            }
        }
        for (x, q, n, w) in self.w4cat_watchers() {
            for &a in &blocked {
                if w == W4cAtktrigWhen::YoursBecomesBlocked && self.obj(a).controller == q {
                    let defender = self.defending_player(a);
                    self.w4cat_push(x, q, n, Some(a), Some(defender));
                }
            }
            for &a in &unblocked {
                let fires = match w {
                    W4cAtktrigWhen::ThisUnblocked => a == x,
                    W4cAtktrigWhen::YourSubtypeUnblocked(sub) => {
                        self.obj(a).controller == q && self.has_subtype(a, sub)
                    }
                    _ => false,
                };
                if fires {
                    let defender = self.defending_player(a);
                    self.w4cat_push(x, q, n, Some(a), Some(defender));
                }
            }
        }
    }

    /// `id` just entered the battlefield.
    pub(super) fn w4cat_entered(&mut self, id: ObjId) {
        if !self.is_commander(id) {
            return;
        }
        let p = self.obj(id).controller;
        for (x, q, n, w) in self.w4cat_watchers() {
            if w == W4cAtktrigWhen::YourCommanderEntersOrAttacks && q == p {
                self.w4cat_push(x, q, n, Some(id), None);
            }
        }
    }

    /// `p` just drew their first card this turn, and it isn't their turn.
    pub(super) fn w4cat_first_draw(&mut self, p: PlayerId) {
        for (x, q, n, w) in self.w4cat_watchers() {
            if w == W4cAtktrigWhen::OpponentsFirstDrawOffTurn && q != p {
                self.w4cat_push(x, q, n, None, Some(p));
            }
        }
    }

    /// Triarch Stalker: a creature attacking the last chosen player (not their planeswalker) has
    /// menace.
    pub(super) fn w4cat_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let attacks = self
            .combat
            .as_ref()
            .is_some_and(|c| c.attackers.contains(&id) && !c.at_planeswalker.iter().any(|e| e.0 == id));
        if !attacks || k.has(Keywords::MENACE) {
            return k;
        }
        let q = self.defending_player(id);
        let menace = self.w4cat.menace_against.iter().any(|&(x, zcc, who)| {
            let o = self.obj(x);
            who == q && o.zone == Zone::Battlefield && o.zcc == zcc && !self.lost_abilities(x)
        });
        if menace {
            k.with(Keywords::MENACE)
        } else {
            k
        }
    }

    /// `id` is leaving the battlefield: what's attached to it is remembered (CR 608.2h).
    pub(super) fn w4cat_leaving(&mut self, id: ObjId) {
        let turn = self.turn;
        self.w4cat.left.retain(|e| e.2 == turn);
        let on_it = self.w4cat_attached(id);
        let zcc = self.obj(id).zcc;
        if !on_it.is_empty() {
            self.w4cat.left.push((id, zcc, turn, on_it));
        }
        if self
            .w4cat
            .attacks
            .iter()
            .any(|a| a.creature == id && a.zcc == zcc)
        {
            let gone = Gone {
                creature: id,
                zcc,
                controller: self.obj(id).controller,
                attacking: self.w4cat_attacked_player(id),
                counters: self.w3ch_counters(id).iter().map(|e| e.1).sum(),
            };
            self.w4cat.gone.push(gone);
        }
    }

    /// The creature `item` is about as it last was on the battlefield (CR 608.2h), if it was
    /// declared as an attacker and left since.
    fn w4cat_last(&self, item: &StackItem) -> Option<Gone> {
        let is_it = |e: &&Gone| Some(e.creature) == item.extra && e.zcc as i32 == item.amount;
        self.w4cat.gone.iter().find(is_it).copied()
    }

    /// The player `c` is attacking now: none if it left combat, or attacks a planeswalker or battle.
    fn w4cat_attacked_player(&self, c: ObjId) -> Option<PlayerId> {
        self.combat
            .as_ref()
            .filter(|cb| cb.attackers.contains(&c) && !cb.at_planeswalker.iter().any(|e| e.0 == c))
            .map(|_| self.defending_player(c))
    }

    /// The Auras and Equipment attached to `id`.
    fn w4cat_attached(&self, id: ObjId) -> Vec<ObjId> {
        let host = Some((id, self.obj(id).zcc));
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).attached_to == host)
            .filter(|&x| {
                let d = self.def_of(x);
                d.aura
                    || d.reanimating_aura
                    || self.has_subtype(x, "Aura")
                    || self.has_subtype(x, "Equipment")
            })
            .collect()
    }

    /// Skulk (CR 702.118b): can't be blocked by creatures with greater power.
    pub(super) fn w4cat_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        self.def_of(attacker).lp_pb.w4c_atktrig.skulk
            && !self.lost_abilities(attacker)
            && self.power(blocker) > self.power(attacker)
    }

    // ---- "It" and "defending player" as a trigger resolves ----

    /// The creature the trigger is about, while it's still that object on the battlefield.
    fn w4cat_it(&self, item: &StackItem) -> Option<ObjId> {
        item.extra.filter(|&c| {
            let o = self.obj(c);
            o.zone == Zone::Battlefield && o.zcc as i32 == item.amount
        })
    }

    /// That creature's power, as it last existed if it left (CR 608.2h).
    fn w4cat_power(&self, item: &StackItem) -> i32 {
        match (self.w4cat_it(item), item.extra) {
            (Some(c), _) => self.power(c),
            (None, Some(c)) => self.obj(c).last_power,
            (None, None) => 0,
        }
    }

    /// Defending player: whom it's attacking now, or was before it left combat (CR 508.5a).
    fn w4cat_defender(&self, item: &StackItem) -> Option<PlayerId> {
        let attacking = self
            .w4cat_it(item)
            .filter(|c| self.combat.as_ref().is_some_and(|cb| cb.attackers.contains(c)));
        attacking
            .map(|c| self.defending_player(c))
            .or(item.about)
            .filter(|&q| !self.has_left(q))
    }

    fn w4cat_until_eot(&mut self, c: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }

    fn w4cat_untap_nonlands(&mut self, p: PlayerId) {
        let all: Vec<ObjId> = self.permanents(p).filter(|&x| !self.types_of(x).land).collect();
        for x in all {
            self.untap_by_effect(x);
        }
    }

    pub(super) fn w4cat_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cAtktrigEffect) {
        let (p, src) = (item.controller, item.source);
        let it = self.w4cat_it(item);
        match e {
            W4cAtktrigEffect::ItGets { power, toughness } => {
                if let Some(c) = it {
                    self.w4cat_until_eot(c, power, toughness, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::ItGetsPerAttackingArtifactCreature => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let x = attackers
                    .into_iter()
                    .filter(|&a| self.types_of(a).artifact && self.types_of(a).creature)
                    .count() as i32;
                if let Some(c) = it {
                    self.w4cat_until_eot(c, x, 0, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::ItGetsCounters(n) => {
                if let Some(c) = it {
                    self.add_counters(c, n as i32);
                }
            }
            W4cAtktrigEffect::UntapIt => {
                if let Some(c) = it {
                    self.untap_by_effect(c);
                }
            }
            W4cAtktrigEffect::ItGainsTrampleOrDeathtouch => {
                if let Some(c) = it {
                    self.w4cat_ask(Asking {
                        yes: true,
                        no: true,
                        ..Asking::new(W4cAtktrigPick::TrampleOrDeathtouch(c), src, p)
                    });
                }
            }
            W4cAtktrigEffect::ItDealsItsPowerToSlot(slot) => {
                let n = self.w4cat_power(item);
                if let (Some(c), Some(t), true) = (item.extra, Game::slot_object(item, legal, slot), n > 0) {
                    self.deal_damage(c, Target::Object(t), n);
                }
            }
            W4cAtktrigEffect::ItDealsItsPowerToWhatItAttacks => {
                let n = self.w4cat_power(item);
                let Some(c) = item.extra.filter(|_| n > 0) else {
                    return;
                };
                let at = self
                    .w4cat
                    .attacks
                    .iter()
                    .find(|a| a.creature == c && a.zcc as i32 == item.amount)
                    .and_then(|a| a.at);
                match at {
                    Some((w, zcc)) => {
                        let o = self.obj(w);
                        // "The player or planeswalker": not a battle.
                        if o.zone == Zone::Battlefield && o.zcc == zcc && self.types_of(w).planeswalker {
                            self.deal_damage(c, Target::Object(w), n);
                        }
                    }
                    None => {
                        if let Some(q) = self.w4cat_defender(item) {
                            self.deal_damage(c, Target::Player(q), n);
                        }
                    }
                }
            }
            W4cAtktrigEffect::DefendingPlayerGetsRad { n, trigger } => {
                if let Some(q) = self.w4cat_defender(item) {
                    let rad = crate::effect::LpNEffect::GetRad {
                        who: Who::Seat(q as u8),
                        each_player: false,
                        n,
                        trigger,
                    };
                    self.run_effect(item, legal, Effect::LaneLpN(rad));
                }
            }
            W4cAtktrigEffect::DefendingPlayerLosesPerGraveyardCard => {
                if let Some(q) = self.w4cat_defender(item) {
                    let n = self.players[q].graveyard.len() as i32;
                    if n > 0 {
                        self.lose_life(q, n);
                    }
                }
            }
            W4cAtktrigEffect::TokenWithCountersPerOtherAttachment { def } => {
                let on_it = match (it, item.extra) {
                    (Some(c), _) => self.w4cat_attached(c),
                    (None, Some(c)) => self
                        .w4cat
                        .left
                        .iter()
                        .find(|e| e.0 == c && e.1 as i32 == item.amount)
                        .map_or(Vec::new(), |e| e.3.clone()),
                    (None, None) => Vec::new(),
                };
                let n = on_it.into_iter().filter(|&x| x != src).count() as i32;
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.add_counters(t, n);
                }
            }
            W4cAtktrigEffect::AttackerMayDiscardThenDraw => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    let cards = self.players[q].hand.clone();
                    if !cards.is_empty() {
                        self.w4cat_ask(Asking {
                            cards,
                            no: true,
                            ..Asking::new(W4cAtktrigPick::DiscardToDraw, src, q)
                        });
                    }
                }
            }
            W4cAtktrigEffect::AttackerMayCreateTapped { def } => {
                if let Some(q) = item.about.filter(|&q| !self.has_left(q)) {
                    self.w4cat_ask(Asking {
                        yes: true,
                        no: true,
                        ..Asking::new(W4cAtktrigPick::TappedToken { def }, src, q)
                    });
                }
            }
            W4cAtktrigEffect::YouAndAttackingOpponentUntapNonlands => {
                self.w4cat_untap_nonlands(p);
                if let Some(q) = item.about.filter(|&q| q != p && !self.has_left(q)) {
                    self.w4cat_untap_nonlands(q);
                }
            }
            W4cAtktrigEffect::AttackingFliersGet { power, toughness } => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for a in attackers {
                    if self.keywords(a).has(Keywords::FLYING) {
                        self.w4cat_until_eot(a, power, toughness, Keywords::NONE);
                    }
                }
            }
            W4cAtktrigEffect::EachPlayerTakesFromTheRight => {
                // You first, then the others in turn order; you choose for all of them.
                let left: Vec<(PlayerId, PlayerId)> = std::iter::once(p)
                    .chain(self.opponents(p))
                    .map(|to| (to, self.lpl_neighbor(to, false)))
                    .filter(|&(to, from)| to != from)
                    .collect();
                self.w4cat_take_next(src, p, left, Vec::new());
            }
            W4cAtktrigEffect::ItGetsAndGains {
                power,
                toughness,
                keywords,
            } => {
                if let Some(c) = it {
                    self.w4cat_until_eot(c, power, toughness, keywords);
                }
            }
            W4cAtktrigEffect::ItGetsPer(count) => {
                let x = self.w4cat_count(p, count);
                if let Some(c) = it {
                    self.w4cat_until_eot(c, x, x, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::SurveilPerItsCounters => {
                let n = match it {
                    Some(c) => self.w3ch_count_on(c, crate::effect::W3cHKinds::Any),
                    // As it left (CR 608.2h).
                    None => self.w4cat_last(item).map_or(0, |last| last.counters),
                };
                if n > 0 {
                    self.run_effect(item, legal, Effect::Surveil { n: n.min(255) as u8 });
                }
            }
            W4cAtktrigEffect::ItBecomes {
                color,
                subtypes,
                power,
                toughness,
            } => {
                if let Some(c) = it {
                    let mut colors = self.colors_of(c);
                    colors[color as usize] = true;
                    let change = TypeChange {
                        turn: self.turn,
                        base_pt: Some((power, toughness)),
                        colors: Some(colors),
                        subtypes,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
            W4cAtktrigEffect::DamagePerToSlot { count, slot } => {
                let n = self.w4cat_count(p, count);
                if let (Some(t), true) = (Game::slot_object(item, legal, slot), n > 0) {
                    self.deal_damage(src, Target::Object(t), n);
                }
            }
            W4cAtktrigEffect::TokenAttacking { def, after } => {
                self.w4cat_tokens_attacking(src, p, 1, def, after, true);
            }
            W4cAtktrigEffect::TokensAttackingPerItsPower { def, after } => {
                let n = self.w4cat_power(item).max(0) as usize;
                self.w4cat_tokens_attacking(src, p, n, def, after, true);
            }
            W4cAtktrigEffect::CreatureFromDefendersHand => {
                // Looking at the hand is information only; the cards on offer are shown to `p` alone.
                if let Some(q) = self.w4cat_defender(item) {
                    let cards: Vec<ObjId> = self.players[q]
                        .hand
                        .iter()
                        .copied()
                        .filter(|&c| self.def_of(c).types.creature)
                        .collect();
                    if !cards.is_empty() {
                        self.w4cat_ask(Asking {
                            cards,
                            no: true,
                            ..Asking::new(W4cAtktrigPick::FromTheirHand { from: q }, src, p)
                        });
                    }
                }
            }
            W4cAtktrigEffect::SacrificeArtifactsThen(trigger) => {
                self.w4cat_sacrifice_next(src, p, (Vec::new(), trigger));
            }
            W4cAtktrigEffect::BlockingFliersGet { power, toughness } => {
                let blocking: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&b| self.combat.as_ref().is_some_and(|c| c.is_blocking(b)))
                    .filter(|&b| self.keywords(b).has(Keywords::FLYING))
                    .collect();
                for b in blocking {
                    self.w4cat_until_eot(b, power, toughness, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::ReanimateIfTheirPower(slot) => {
                let group = self.w4cat.groups.get(item.amount as usize);
                // Each one's power now, or as it left (CR 608.2h).
                let total: i32 = group.map_or(0, |g| {
                    g.iter()
                        .map(|&(c, zcc)| {
                            let o = self.obj(c);
                            if o.zone == Zone::Battlefield && o.zcc == zcc {
                                self.power(c)
                            } else {
                                o.last_power
                            }
                        })
                        .sum()
                });
                if let Some(card) = Game::slot_object(item, legal, slot) {
                    if self.def_of(card).cost.mana_value() as i32 <= total {
                        self.run_effect(item, legal, Effect::Reanimate(slot));
                    }
                }
            }
            W4cAtktrigEffect::TheyPumpAnAttacker { power, toughness } => {
                let Some(q) = item.about.filter(|&q| !self.has_left(q)) else {
                    return;
                };
                let (attackers, elsewhere) = self.combat.as_ref().map_or((Vec::new(), Vec::new()), |c| {
                    let at: Vec<ObjId> = c.at_planeswalker.iter().map(|e| e.0).collect();
                    (c.attackers.clone(), at)
                });
                let you = attackers
                    .iter()
                    .any(|&c| !elsewhere.contains(&c) && self.defending_player(c) == p);
                if you {
                    return; // the intervening "if" (CR 603.4)
                }
                if attackers.len() > 1 {
                    self.w4cat_ask(Asking {
                        cards: attackers,
                        ..Asking::new(W4cAtktrigPick::AttackerGets { power, toughness }, src, q)
                    });
                } else if let Some(&c) = attackers.first() {
                    self.w4cat_until_eot(c, power, toughness, Keywords::NONE); // nothing to choose
                }
            }
            W4cAtktrigEffect::WheneverACreatureBlocksThisTurn(trigger) => {
                self.w4cat.on = true; // the source is a spell: its card may have no trigger of ours
                let turn = self.turn;
                self.w4cat.block_watch.push((src, trigger, p, turn));
            }
            W4cAtktrigEffect::ItsControllerGetsPoison(n) => {
                let whose = it.map(|c| self.obj(c).controller).or(item.about);
                if let Some(q) = whose.filter(|&q| !self.has_left(q)) {
                    self.gain_poison(q, n, Some(src));
                }
            }
            W4cAtktrigEffect::TokensAttackingUntapped { def, n } => {
                self.w4cat_tokens_attacking(src, p, n as usize, def, W4cAtktrigAfter::Stays, false);
            }
            W4cAtktrigEffect::AttackersGain(keywords) => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for a in attackers {
                    self.w4cat_until_eot(a, 0, 0, keywords);
                }
            }
            W4cAtktrigEffect::DoubleItsPower => {
                if let Some(c) = it {
                    let x = self.power(c);
                    self.w4cat_until_eot(c, x, 0, Keywords::NONE);
                }
            }
            W4cAtktrigEffect::ReturnItToHand => {
                if let Some(c) = it {
                    self.move_to(c, Zone::Hand);
                }
            }
            W4cAtktrigEffect::ItDealsDefendersHand => {
                if let (Some(c), Some(q)) = (item.extra, self.w4cat_defender(item)) {
                    let n = self.players[q].hand.len() as i32;
                    if n > 0 {
                        self.deal_damage(c, Target::Player(q), n);
                    }
                }
            }
            W4cAtktrigEffect::ChooseWhoseAttackersHaveMenace => {
                let players: Vec<PlayerId> = self.opponents(p).filter(|&q| !self.has_left(q)).collect();
                if players.len() > 1 {
                    self.w4cat_ask(Asking {
                        players,
                        ..Asking::new(W4cAtktrigPick::WhoseAttackersHaveMenace, src, p)
                    });
                } else if let Some(&q) = players.first() {
                    self.w4cat_menace_against(src, q); // nothing to choose
                }
            }
            W4cAtktrigEffect::YouAndThoseDraw => {
                let draws = self
                    .w4cat_you_and_those(item)
                    .into_iter()
                    .map(|q| (q, 1))
                    .collect();
                self.draws_with_dredge(draws, false);
            }
            W4cAtktrigEffect::YouAndThoseDiscardAtRandom => {
                for q in self.w4cat_you_and_those(item) {
                    let who = Who::Seat(q as u8);
                    self.run_effect(item, legal, Effect::DiscardAtRandom { who, n: 1 });
                }
            }
            W4cAtktrigEffect::MonstrosityXForTargets => {
                let before = self.triggered.len();
                let monstrosity = crate::effect::LpHEffect::MonstrosityX;
                self.run_effect(item, legal, Effect::LaneLpH(monstrosity));
                for t in self.triggered[before..].iter_mut().filter(|t| t.source == src) {
                    t.x = item.x;
                }
            }
            W4cAtktrigEffect::WheneverYoursAttackThisTurn(trigger) => {
                self.w4cat.on = true; // the source is a spell: its card may have no trigger of ours
                let turn = self.turn;
                self.w4cat.attack_watch.push((src, trigger, p, turn));
            }
            W4cAtktrigEffect::TheyGetCounters(n) => {
                let group = self.w4cat.groups.get(item.amount as usize);
                for (c, zcc) in group.cloned().unwrap_or_default() {
                    let o = self.obj(c);
                    if o.zone == Zone::Battlefield && o.zcc == zcc {
                        self.add_counters(c, n as i32);
                    }
                }
            }
            W4cAtktrigEffect::AuraTokenAttached { def, slot } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                // Whether it can be attached is asked of a stand-in outside the game.
                let probe = self.add_card(p, def, Zone::Gone);
                if !self.could_enchant(probe, c, p) {
                    return; // CR 303.4i, and Scriv's ruling: the token isn't created
                }
                let zcc = self.obj(c).zcc;
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    if self.obj(t).zone == Zone::Battlefield && self.def_of(t).aura {
                        self.obj_mut(t).attached_to = Some((c, zcc));
                    }
                }
            }
            W4cAtktrigEffect::ItGetsOrItsControllerLoses {
                power,
                toughness,
                life,
            } => {
                // Now, or as it last was on the battlefield (CR 608.2h).
                let (whose, at) = match it {
                    Some(c) => (self.obj(c).controller, self.w4cat_attacked_player(c)),
                    None => {
                        let Some(last) = self.w4cat_last(item) else {
                            return;
                        };
                        (last.controller, last.attacking)
                    }
                };
                if at.is_some_and(|q| q != p) {
                    if let Some(c) = it {
                        self.w4cat_until_eot(c, power, toughness, Keywords::NONE);
                    }
                } else if !self.has_left(whose) {
                    self.lose_life(whose, life);
                }
            }
            W4cAtktrigEffect::TokenPerCombatDamager { def } => {
                // Only attackers deal combat damage to players, and only the active player's creatures
                // attack (one that changes controllers leaves combat, CR 506.4). One object counts
                // once.
                let turn = self.turn;
                let n = self.combat_damaged_player.iter().filter(|e| e.2 == turn).count();
                if p == self.active && n > 0 {
                    let n = n.min(255) as u8;
                    self.run_effect(
                        item,
                        legal,
                        Effect::CreateToken {
                            who: Who::You,
                            def,
                            n,
                        },
                    );
                }
            }
        }
    }

    /// The controller of a `OneOrMoreAttackPlayers` trigger and the players its creatures attacked,
    /// from the active player on.
    fn w4cat_you_and_those(&self, item: &StackItem) -> Vec<PlayerId> {
        let group = self.w4cat.groups.get(item.amount as usize);
        let attacked = |q: PlayerId| {
            let mut those = self.w4cat.attacks.iter().filter(|a| a.defender == q);
            those.any(|a| group.is_some_and(|g| g.contains(&(a.creature, a.zcc))))
        };
        let seats = self.n_players();
        (0..seats)
            .map(|k| (self.active + k) % seats)
            .filter(|&q| (q == item.controller || attacked(q)) && !self.has_left(q))
            .collect()
    }

    fn w4cat_menace_against(&mut self, src: ObjId, q: PlayerId) {
        let zcc = self.obj(src).zcc;
        self.w4cat.menace_against.retain(|e| e.0 != src);
        self.w4cat.menace_against.push((src, zcc, q));
    }

    fn w4cat_count(&self, p: PlayerId, count: W4cAtktrigCount) -> i32 {
        let n = match count {
            W4cAtktrigCount::YourCreatures => self.creatures(p).count(),
            W4cAtktrigCount::YourSubtype(sub) => {
                self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count()
            }
            W4cAtktrigCount::GraveyardCardTypes => {
                // CR 205.2a.
                let mut seen = [false; 9];
                for c in self.seats().flat_map(|q| self.players[q].graveyard.iter()) {
                    let d = self.def_of(*c);
                    let t = d.types;
                    let has = [
                        t.artifact,
                        t.battle,
                        t.creature,
                        t.enchantment,
                        t.instant,
                        t.land,
                        t.planeswalker,
                        t.sorcery,
                        d.lp_pa.kindred,
                    ];
                    for (s, h) in seen.iter_mut().zip(has) {
                        *s |= h;
                    }
                }
                seen.iter().filter(|&&s| s).count()
            }
        };
        n as i32
    }

    // ---- Onto the battlefield attacking (CR 508.4) ----

    /// What `entering`, put onto the battlefield attacking by `p`, may attack.
    fn w4cat_attackable(&self, p: PlayerId, entering: Entering) -> (Vec<PlayerId>, Vec<ObjId>) {
        let only = match entering {
            Entering::Card(_, q) => Some(q),
            // More than two players without multi_combat: every attacker attacks the same player.
            Entering::Token(_) if self.n_players() > 2 && !self.multi_combat_now() => Some(self.defender()),
            Entering::Token(_) => None,
        };
        let players: Vec<PlayerId> = self
            .opponents(p)
            .filter(|&q| only.is_none_or(|o| o == q))
            .collect();
        let battles = !matches!(entering, Entering::Card(..));
        let cards = self
            .battlefield
            .iter()
            .copied()
            .filter(|&w| {
                (self.types_of(w).planeswalker
                    && players.contains(&self.obj(w).controller)
                    && !self.lpcl_cant_be_attacked(w))
                    || (battles && self.battle_protector(w).is_some_and(|q| players.contains(&q)))
            })
            .collect();
        (players, cards)
    }

    /// Creates `n` `def` tokens attacking (CR 508.4). The tokens are made first, whatever changes
    /// their number having applied, then `p` chooses for each of them in turn what it attacks.
    fn w4cat_tokens_attacking(
        &mut self,
        src: ObjId,
        p: PlayerId,
        n: usize,
        def: usize,
        after: W4cAtktrigAfter,
        tapped: bool,
    ) {
        let mut made = Vec::new();
        for _ in 0..n {
            self.create_token(p, def);
            for t in self.last_created.clone() {
                let o = self.obj_mut(t);
                o.tapped |= tapped;
                match after {
                    W4cAtktrigAfter::ExileAtEndOfCombat => o.exile_end_combat = true,
                    W4cAtktrigAfter::SacrificeAtNextEndStep => {
                        o.sacrifice_at_end = true;
                        self.w4c_last3_doom(t);
                    }
                    W4cAtktrigAfter::Stays => {}
                }
                made.push(t);
            }
        }
        self.last_created = made.clone();
        // Only the active player's creatures attack, during combat (CR 506.3, 508.4).
        if self.combat.is_some() && p == self.active {
            self.w4cat_aim_next(src, p, made);
        }
    }

    /// Asks what the next of `tokens` attacks where there's a choice.
    fn w4cat_aim_next(&mut self, src: ObjId, p: PlayerId, mut tokens: Vec<ObjId>) {
        while !tokens.is_empty() {
            let t = tokens.remove(0);
            let (players, cards) = self.w4cat_attackable(p, Entering::Token(t));
            if players.len() + cards.len() > 1 {
                return self.w4cat_ask(Asking {
                    cards,
                    players,
                    entering: Some(Entering::Token(t)),
                    rest: tokens,
                    ..Asking::new(W4cAtktrigPick::WhatItAttacks, src, p)
                });
            }
            let Some(&q) = players.first() else {
                return; // nobody left to attack: the game is over
            };
            self.w4cat_aim(t, (q, None));
        }
    }

    /// The token `t` attacks this.
    fn w4cat_aim(&mut self, t: ObjId, (q, at): Attacked) {
        if self.obj(t).zone != Zone::Battlefield {
            return;
        }
        if let Some(c) = self.combat.as_mut() {
            c.attackers.push(t);
        }
        self.w4cat_attacking(t, q, at);
    }

    /// Zara: `c` enters attacking `from` or a planeswalker they control, as `p` chooses.
    fn w4cat_card_enters(&mut self, src: ObjId, p: PlayerId, c: ObjId, from: PlayerId) {
        let entering = Entering::Card(c, from);
        let (players, cards) = self.w4cat_attackable(p, entering);
        if players.len() + cards.len() > 1 {
            return self.w4cat_ask(Asking {
                cards,
                players,
                entering: Some(entering),
                ..Asking::new(W4cAtktrigPick::WhatItAttacks, src, p)
            });
        }
        if let Some(&q) = players.first() {
            self.w4cat_card_attacks(p, c, (q, None));
        }
    }

    fn w4cat_card_attacks(&mut self, p: PlayerId, c: ObjId, (q, at): Attacked) {
        self.put_onto_battlefield_attacking(c, p);
        if self.obj(c).zone == Zone::Battlefield {
            self.w4cat_attacking(c, q, at);
            let zcc = self.obj(c).zcc;
            self.return_to_hand_at_end.push((c, zcc));
        }
    }

    /// `c`, just added to the attackers, attacks `q` or `at`.
    fn w4cat_attacking(&mut self, c: ObjId, q: PlayerId, at: Option<ObjId>) {
        let multi = self.multi_combat_now();
        if let Some(cb) = self.combat.as_mut() {
            if multi {
                cb.attacked.push((c, q));
            }
            if let Some(w) = at {
                cb.at_planeswalker.push((c, w));
            }
        }
    }

    /// Nyssa: `p` chooses the next artifact; once done, those chosen are sacrificed together and
    /// "when you sacrifice one or more artifacts this way" triggers.
    fn w4cat_sacrifice_next(&mut self, src: ObjId, p: PlayerId, given: (Vec<ObjId>, usize)) {
        let cards: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).artifact && !self.cant_be_sacrificed(x) && !given.0.contains(&x))
            .collect();
        if !cards.is_empty() {
            return self.w4cat_ask(Asking {
                cards,
                no: true,
                given,
                ..Asking::new(W4cAtktrigPick::SacrificeArtifact, src, p)
            });
        }
        self.w4cat_sacrifice(src, p, given);
    }

    fn w4cat_sacrifice(&mut self, src: ObjId, p: PlayerId, (chosen, trigger): (Vec<ObjId>, usize)) {
        if chosen.is_empty() {
            return;
        }
        self.sacrifice_chosen(p, &chosen);
        let n = chosen.len();
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(trigger),
            amount: n as i32,
            x: n.min(255) as u8,
            ..Game::casting(src, p)
        });
    }

    // ---- Choices ----

    fn w4cat_ask(&mut self, k: Asking) {
        let (source, player, kind) = (k.src, k.player, k.kind);
        self.w4cat.pick = Some(k);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cAtktrig(kind),
            },
        );
    }

    /// The cards still on offer: a player who left meanwhile took theirs along (CR 800.4a).
    fn w4cat_on_offer(&self, k: &Asking) -> Vec<ObjId> {
        k.cards
            .iter()
            .copied()
            .filter(|&c| match k.kind {
                W4cAtktrigPick::TakenFromTheRight { from, .. } => {
                    self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == from
                }
                W4cAtktrigPick::WhatItAttacks
                | W4cAtktrigPick::SacrificeArtifact
                | W4cAtktrigPick::AttackerGets { .. } => self.obj(c).zone == Zone::Battlefield,
                _ => self.obj(c).zone == Zone::Hand,
            })
            .collect()
    }

    /// `LpPbWhy::W4cAtktrig`'s answers.
    pub(super) fn w4cat_legal(&self) -> Vec<Action> {
        let Some(k) = self.w4cat.pick.as_ref() else {
            return vec![Action::No];
        };
        let mut v: Vec<Action> = k
            .players
            .iter()
            .filter(|&&q| !self.has_left(q))
            .map(|&q| Action::ChoosePlayer(q))
            .collect();
        v.extend(self.w4cat_on_offer(k).into_iter().map(Action::Pick));
        if k.yes {
            v.push(Action::Yes);
        }
        if k.no || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4cat_decide(&mut self, a: Action) {
        let Some(k) = self.w4cat.pick.take() else {
            return;
        };
        let p = k.player;
        match k.kind {
            W4cAtktrigPick::DiscardToDraw => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Graveyard); // a discard, from the hand
                    self.draw(p);
                }
            }
            W4cAtktrigPick::TappedToken { def } => {
                if a == Action::Yes {
                    self.create_token(p, def);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).tapped = true;
                    }
                }
            }
            W4cAtktrigPick::TakenFromTheRight { to, .. } => {
                let mut taken = k.taken;
                if let Action::Pick(c) = a {
                    taken.push((c, self.obj(c).zcc, to));
                }
                self.w4cat_take_next(k.src, p, k.left, taken);
            }
            W4cAtktrigPick::TrampleOrDeathtouch(c) => {
                let gains = if a == Action::Yes {
                    Keywords::TRAMPLE
                } else {
                    Keywords::DEATHTOUCH
                };
                self.w4cat_until_eot(c, 0, 0, gains);
            }
            W4cAtktrigPick::WhatItAttacks => {
                let at = match a {
                    Action::ChoosePlayer(q) => (q, None),
                    Action::Pick(w) => (self.attacked_through(w), Some(w)),
                    _ => return, // nothing left to attack
                };
                match k.entering {
                    Some(Entering::Token(t)) => {
                        self.w4cat_aim(t, at);
                        self.w4cat_aim_next(k.src, p, k.rest);
                    }
                    Some(Entering::Card(c, _)) => self.w4cat_card_attacks(p, c, at),
                    None => {}
                }
            }
            W4cAtktrigPick::WhoseAttackersHaveMenace => {
                if let Action::ChoosePlayer(q) = a {
                    self.w4cat_menace_against(k.src, q);
                }
            }
            W4cAtktrigPick::AttackerGets { power, toughness } => {
                if let Action::Pick(c) = a {
                    self.w4cat_until_eot(c, power, toughness, Keywords::NONE);
                }
            }
            W4cAtktrigPick::FromTheirHand { from } => {
                if let Action::Pick(c) = a {
                    self.w4cat_card_enters(k.src, p, c, from);
                }
            }
            W4cAtktrigPick::SacrificeArtifact => {
                let mut given = k.given;
                if let Action::Pick(c) = a {
                    given.0.push(c);
                    self.w4cat_sacrifice_next(k.src, p, given);
                } else {
                    self.w4cat_sacrifice(k.src, p, given);
                }
            }
        }
    }

    /// Inniaz: `p` chooses the next permanent; once all are chosen, control changes at once.
    fn w4cat_take_next(
        &mut self,
        src: ObjId,
        p: PlayerId,
        mut left: Vec<(PlayerId, PlayerId)>,
        mut taken: Vec<(ObjId, u32, PlayerId)>,
    ) {
        while !left.is_empty() {
            let (to, from) = left.remove(0);
            let cards: Vec<ObjId> = self
                .permanents(from)
                .filter(|&x| !self.types_of(x).land)
                .collect();
            if cards.len() > 1 {
                return self.w4cat_ask(Asking {
                    cards,
                    left,
                    taken,
                    ..Asking::new(W4cAtktrigPick::TakenFromTheRight { to, from }, src, p)
                });
            }
            if let Some(&c) = cards.first() {
                taken.push((c, self.obj(c).zcc, to)); // nothing to choose
            }
        }
        for (c, zcc, to) in taken {
            if self.obj(c).zcc == zcc {
                self.lppd_give_control(c, to); // only from the battlefield, to a player still in
            }
        }
    }
}
