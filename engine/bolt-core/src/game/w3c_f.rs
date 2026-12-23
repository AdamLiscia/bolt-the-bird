//! Cards push 3, core lane F: keyword triggers. Every hook sits behind `W3cFState::on`, set by
//! `Game::w3cf_note_def` when a card definition with one of this lane's pieces ([`W3cFExt`], a
//! `When::W3cF...` trigger, a `W3cFEffect`) is added to the game, so a game without one runs exactly as before.
//!
//! - **Squad** (CR 702.157a): "As an additional cost to cast this spell, you may pay [cost] any
//!   number of times" and "When this creature enters, if its squad cost was paid, create a token
//!   that's a copy of it for each time its squad cost was paid." Scripted as
//!   `ManaExt::multikicker` (the payment, `Action::CastX(card, times)`) with [`W3cFExt::squad`] and
//!   a `When::W3cFSquadEnters` trigger. The payment is no kick: `CastMode::kicked` stays false.
//! - **Valiant** (an ability word, CR 207.2c): `When::W3cFValiant`, fired as targets are chosen or
//!   changed (`Game::ward_check`), once each turn per object and controller.
//! - **Celebration** and **revolt** (ability words, CR 207.2c): `Condition::W3cFCelebration`,
//!   `StaticCondition::W3cFCelebration` and `Condition::W3cFRevolt`, from what entered and left the
//!   battlefield under each player's control this turn.
//! - **Exploit** (CR 702.110): a `When::W3cFExploitEnters` trigger with `W3cFEffect::Exploit`; the
//!   creature "exploits a creature" (`When::W3cFExploits`, `When::W3cFYourCreatureExploits`) when
//!   its controller sacrifices one that way and it's still on the battlefield as they do.
//! - **Battalion** (an ability word, CR 207.2c): `When::W3cFBattalion`, fired once all attackers
//!   are declared for each that has it, with at least two others.
//! - **Encore** (CR 702.141): `W3cFEffect::Encore` makes the tokens; `Game::w3cf_encore_attacks`
//!   is their attack requirement (CR 508.1d), one real delayed trigger the sacrifice.
//! - **Training** (CR 702.149): `When::W3cFTraining`, fired once all attackers are declared; the
//!   granted kind ([`W3cFExt::tokens_train`]) is a trigger of the token's own.
//! - **Connive** (CR 701.50): the engine's own steps (`Game::connive_next`) for any creature, its
//!   controller choosing, and "whenever a creature you control connives" however it was told to.
//! - **Offering** (CR 702.48a): "As an additional cost to cast this spell, you may sacrifice a
//!   [quality] permanent. If you chose to pay the additional cost, this spell's total cost is
//!   reduced by the sacrificed permanent's mana cost, and you may cast this spell any time you could
//!   cast an instant." `Action::CastWith` names the permanent, `Action::Cast` goes without.
//! - **Backup** (CR 702.165a): the counters, and for another creature the keywords and triggered
//!   abilities printed below it, held here until end of turn (`Backed`).
//! - **Demonstrate** (CR 702.144a): a trigger on the spell or given to it; its copies are ordinary
//!   `StackKind::SpellCopy` items, the second one the chosen opponent's.
//! - **Encore given to cards in a graveyard** ([`W3cFExt::grants_encore`]): abilities numbered after
//!   the card's own (`Game::activated_of`), each distinct cost once.
//!
//! Choices are `Decision::LpPbAsk` with `LpPbWhy::W3cFPick`, about [`W3cFState::pick`].

use super::*;
use crate::card::{EncoreGrant, HitConnives, Offering, W3cFExt};
use crate::effect::{StaticCondition, W3cFEffect};

/// The first trigger number this module hands out for abilities no definition lists
/// (`Game::trigger_snapshots`), apart from game/lp_p.rs's.
const OWN_TRIGGERS: usize = 1 << 25;

/// "Encore [cost]" (CR 702.141a), one ability for each cost asked for.
fn encore_ability(mana: ManaCost, phyrexian: [u8; 5]) -> &'static Activated {
    static ALL: std::sync::Mutex<Vec<&'static Activated>> = std::sync::Mutex::new(Vec::new());
    let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(&a) = all.iter().find(|a| a.mana == mana && a.phyrexian == phyrexian) {
        return a;
    }
    // Kept for good: there are only as many as costs on cards.
    let a: &'static Activated = Box::leak(Box::new(Activated {
        mana,
        phyrexian,
        from_graveyard: true,
        exile_self: true,
        sorcery: true,
        ability: Ability {
            effects: vec![Effect::LaneW3cF(W3cFEffect::Encore)],
            ..Ability::default()
        },
        ..Activated::default()
    }));
    all.push(a);
    a
}

/// Creatures, each with its zone-change count.
pub type Convokers = Vec<(ObjId, u32)>;

#[derive(Clone, Debug, Default)]
pub struct W3cFState {
    /// A card with one of this lane's pieces is in the game.
    pub on: bool,
    /// Squad payments: (the spell's object, its zone-change count as a permanent, times paid).
    pub squad: Vec<(ObjId, u32, u8)>,
    /// Permanents that became the target of a spell or ability their controller controlled:
    /// (object, zone-change count, that controller, turn).
    pub targeted: Vec<(ObjId, u32, PlayerId, u32)>,
    /// Per player: (turn, the nonland permanents that entered under their control that turn).
    pub entered: [(u32, u32); MAX_SEATS],
    /// Per player: the last turn a permanent left the battlefield under their control.
    pub left: [u32; MAX_SEATS],
    /// The next trigger number of this module's own (`Game::w3cf_push_trigger`).
    pub next_trigger: usize,
    /// Per player: the last turn an artifact entered under their control.
    pub artifact_entered: [u32; MAX_SEATS],
    /// Legion Loyalist: (creature, zone-change count, turn) that creature tokens can't block.
    pub token_proof: Vec<(ObjId, u32, u32)>,
    /// Encore's tokens that are still to be sacrificed.
    pub encored: Vec<Encored>,
    /// How many times encore has resolved.
    pub encores: i32,
    /// The creature whose connive is waiting for a discard.
    pub conniving: Option<ObjId>,
    /// "Do this only once each turn": (source, zone-change count, turn) that did.
    pub did_once: Vec<(ObjId, u32, u32)>,
    /// Creatures with abilities from backup.
    pub backed: Vec<Backed>,
    /// Bright-Palm: (creature, zone-change count, turn, power) that creatures with that power or
    /// less can't block.
    pub daunting: Vec<(ObjId, u32, u32, i32)>,
    /// Mirror-Style Master: what to copy, and the player and planeswalker or battle it attacks.
    pub mirrored: Vec<(ObjId, PlayerId, Option<ObjId>)>,
    /// Spells that were given demonstrate this turn, as they were cast.
    pub demonstrating: Vec<StackItem>,
    /// Per player: the last turn they cast a spell from anywhere other than their hand.
    pub cast_elsewhere: [u32; MAX_SEATS],
    /// Creatures still to connive, one at a time: (creature, its controller).
    pub to_connive: Vec<(ObjId, PlayerId)>,
    /// (spell, its zone-change count) and the creatures that convoked it, with theirs.
    pub convoked: Vec<(ObjId, u32, Convokers)>,
    /// Per player: (turn, how much less their instant and sorcery spells cost that turn).
    pub spells_cheaper: [(u32, u8); MAX_SEATS],
    /// Eumidian Wastewaker: the players still to choose.
    pub waste: Vec<PlayerId>,
    /// The choice in progress (`LpPbWhy::W3cFPick`).
    pub pick: Option<W3cFPick>,
}

/// A token encore made (CR 702.141a).
#[derive(Clone, Copy, Debug)]
pub struct Encored {
    pub token: ObjId,
    pub zcc: u32,
    /// The player it attacks this turn if able, and which turn that is.
    pub attacks: PlayerId,
    pub turn: u32,
    /// Which resolution of encore made it, the card encored and that ability's controller.
    pub batch: i32,
    pub card: ObjId,
    pub controller: PlayerId,
}

/// What a [`W3cFPick`] is for, and the card or creature it's about where that one is public. Every
/// player may see this: a kind about a card that others can't see (`AttackWhat`'s is still in hand)
/// doesn't name it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cFPickKind {
    /// Whiskervale Forerunner: the creature card to reveal, or `No`.
    ForerunnerReveal,
    /// Whiskervale Forerunner: `Yes` puts the revealed card onto the battlefield, `No` into hand.
    ForerunnerPut(ObjId),
    /// Aid from the Cowl: the revealed permanent card onto the battlefield?
    CowlPut(ObjId),
    /// Aid from the Cowl: the revealed card on the bottom of the library?
    CowlBottom(ObjId),
    /// Paladin Elizabeth Taggerdy: the creature card to put onto the battlefield, or `No`.
    AttackingCard,
    /// What `rest`'s card enters attacking: a player, or a planeswalker or battle.
    AttackWhat,
    /// Emergent Woodwurm: the card put onto the battlefield, `rest` those not on offer.
    TopPut,
    /// Mirror-Style Master: what the copy of `rest`'s first creature attacks, the others after it.
    MirrorAttack(ObjId),
    /// Demonstrate: `Yes` copies the spell `src`.
    Demonstrate,
    /// Demonstrate: the opponent who copies it too.
    DemonstrateWho,
    /// Incarnation Technique: the creature card.
    ReturnCreature,
    /// Which of the creatures connives next.
    ConniveWhich,
    /// Change of Plans: a creature to phase out; `rest` those chosen so far.
    PhaseOut,
    /// Eumidian Wastewaker: a card to discard or a permanent to sacrifice; `rest` those chosen
    /// before, `players` (not on offer) in `W3cFState::waste` still to choose.
    Waste,
    /// Obscura Confluence: the creature card returned to its owner's hand.
    CreatureToHand,
    /// Baron Strucker: `Yes` has `rest`'s creature connive.
    ConniveOnce(ObjId),
    /// Kamiz: the attacking creature that gains double strike.
    DoubleStriker,
    /// Trickster's Stratagem, asked of the owner of `rest`'s creature: `Yes` second from the top,
    /// `No` the bottom.
    SecondOrBottom(ObjId),
    /// Exploit: the creature to sacrifice, or `No`; `zcc` is the exploiting creature's.
    Exploit,
}

/// One choice for `player`: `Pick` a card of `cards`, or `Yes` when `yes`, or `No` when `no`.
#[derive(Clone, Debug)]
pub struct W3cFPick {
    pub kind: W3cFPickKind,
    pub src: ObjId,
    pub player: PlayerId,
    pub cards: Vec<ObjId>,
    /// `ChoosePlayer` one of these.
    pub players: Vec<PlayerId>,
    pub yes: bool,
    pub no: bool,
    /// The cards that aren't on offer but are dealt with at the end.
    pub rest: Vec<ObjId>,
    /// A zone-change count to check `src` against.
    pub zcc: Option<u32>,
}

/// A creature with triggered abilities from a backup ability until end of `turn`.
#[derive(Clone, Debug, PartialEq)]
pub struct Backed {
    pub creature: ObjId,
    pub zcc: u32,
    pub turn: u32,
    pub triggers: Vec<(When, Ability)>,
}

impl W3cFPick {
    fn new(kind: W3cFPickKind, src: ObjId, player: PlayerId) -> W3cFPick {
        W3cFPick {
            kind,
            src,
            player,
            cards: Vec::new(),
            players: Vec::new(),
            yes: false,
            no: true,
            rest: Vec::new(),
            zcc: None,
        }
    }
}

impl Game {
    pub(super) fn w3cf_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let ability = |a: &Ability| {
            a.effects.iter().any(|e| matches!(e, Effect::LaneW3cF(_)))
                || matches!(
                    a.condition,
                    Some(Condition::W3cFCelebration | Condition::W3cFRevolt)
                )
        };
        let has = |f: &crate::card::CardDef| {
            f.mana_ext.w3c_f != W3cFExt::default()
                || f.spell.iter().chain(&f.modes).any(ability)
                || f.activated.iter().any(|a| ability(&a.ability))
                || f.triggers
                    .iter()
                    .any(|t| Game::w3cf_when(t.when) || ability(&t.ability))
                || f.statics.iter().any(|s| {
                    matches!(
                        s.condition,
                        Some(StaticCondition::W3cFCelebration | StaticCondition::W3cFArtifactEntered)
                    )
                })
        };
        self.w3cf.on |= has(d) || d.back.as_deref().is_some_and(has);
    }

    /// The encore abilities `id` has from [`W3cFExt::grants_encore`] now, one for each cost.
    pub(super) fn w3cf_granted_encores(&self, id: ObjId) -> Vec<&'static Activated> {
        let o = self.obj(id);
        if !self.w3cf.on || o.zone != Zone::Graveyard {
            return Vec::new();
        }
        let d = self.def_of(id);
        let mut v: Vec<&'static Activated> = Vec::new();
        for x in self.permanents(o.owner) {
            let Some(grant) = self.def_of(x).mana_ext.w3c_f.grants_encore else {
                continue;
            };
            let outlaw = ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"];
            let has = d.types.creature
                && !self.lost_abilities(x)
                && match grant {
                    EncoreGrant::Outlaws => outlaw.iter().any(|s| self.has_subtype(id, s)),
                    EncoreGrant::Slivers => self.has_subtype(id, "Sliver"),
                    // No mana cost: one that can't be paid (CR 118.6).
                    EncoreGrant::Artifacts => d.types.artifact && !d.zones.no_mana_cost,
                };
            if !has {
                continue;
            }
            let a = if grant == EncoreGrant::Artifacts {
                encore_ability(d.cost, d.phyrexian)
            } else {
                let cost = ManaCost {
                    generic: d.cost.mana_value() as u8,
                    ..ManaCost::default()
                };
                encore_ability(cost, [0; 5])
            };
            if !v.contains(&a) {
                v.push(a);
            }
        }
        v
    }

    /// `activated_of`'s ability `n` of `id` past its own, kept and borrowed ones: a granted encore,
    /// or the one it was activated as (the card is exiled as a cost).
    pub(super) fn w3cf_encore_of(&self, id: ObjId, n: usize) -> Option<&Activated> {
        let own = self.def_of(id).activated.len();
        let first = own + self.kept_activated(id).count() + self.borrowed_activated(id).count();
        let now = self.w3cf_granted_encores(id);
        if let Some(&a) = n.checked_sub(first).and_then(|k| now.get(k)) {
            return Some(a);
        }
        let encore = [Effect::LaneW3cF(W3cFEffect::Encore)];
        self.activated_snapshots
            .iter()
            .rev()
            .find(|e| e.0 == id && e.1 == n && n >= own && e.2.ability.effects == encore)
            .map(|e| &e.2)
    }

    /// Whether the legend rule doesn't apply to `id` (Sliver Gravemother).
    pub(super) fn w3cf_no_legend_rule(&self, id: ObjId) -> bool {
        self.has_subtype(id, "Sliver")
            && self
                .permanents(self.obj(id).controller)
                .any(|x| self.def_of(x).mana_ext.w3c_f.sliver_legends && !self.lost_abilities(x))
    }

    /// Whether `w` is one of this lane's trigger events.
    fn w3cf_when(w: When) -> bool {
        matches!(
            w,
            When::W3cFSquadEnters
                | When::W3cFCreatureTokenYouControlEnters
                | When::W3cFValiant
                | When::W3cFYouDiscardOneOrMoreLands
                | When::W3cFYouCopySpell
                | When::W3cFPermanentToOpponentsGraveyard
                | When::W3cFYourCreatureConnives
                | When::W3cFAnotherYouControlEnters(_)
                | When::W3cFTraining
                | When::W3cFYouSacrificeClueOrFood
                | When::W3cFBattalion
                | When::W3cFExploitEnters
                | When::W3cFExploits
                | When::W3cFYourCreatureExploits
        )
    }

    pub(super) fn w3cf_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cFEffect) {
        let p = item.controller;
        match e {
            W3cFEffect::SquadCopies => {
                let def = self.obj(item.source).def;
                self.last_created.clear();
                let ids = self.w3cf_copies(p, def, item.amount, |_| {});
                self.last_created = ids;
            }
            W3cFEffect::PumpYoursNamed {
                name,
                power,
                toughness,
            } => {
                let all: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| self.def_of(c).name == name)
                    .collect();
                for c in all {
                    self.w3cf_eot(c, power, toughness, Keywords::NONE);
                }
            }
            W3cFEffect::LastPowerToEachOpponent => {
                let n = self.obj(item.source).last_power;
                if n > 0 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        self.deal_damage(item.source, Target::Player(q), n);
                    }
                }
            }
            W3cFEffect::CowlReveal => {
                if let Some(&c) = self.players[p].library.last() {
                    let kind = if self.def_of(c).types.is_permanent() {
                        W3cFPickKind::CowlPut(c)
                    } else {
                        W3cFPickKind::CowlBottom(c)
                    };
                    self.w3cf_ask(W3cFPick {
                        yes: true,
                        rest: vec![c],
                        ..W3cFPick::new(kind, item.source, p)
                    });
                }
            }
            W3cFEffect::Exploit => {
                let cards: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| !self.cant_be_sacrificed(c))
                    .collect();
                self.w3cf_ask(W3cFPick {
                    cards,
                    zcc: item.source_zcc,
                    ..W3cFPick::new(W3cFPickKind::Exploit, item.source, p)
                });
            }
            W3cFEffect::YoursCantBeBlockedByTokens => {
                let turn = self.turn;
                self.w3cf.token_proof.retain(|e| e.2 == turn);
                for c in self.creatures(p).collect::<Vec<_>>() {
                    let zcc = self.obj(c).zcc;
                    self.w3cf.token_proof.push((c, zcc, turn));
                }
            }
            W3cFEffect::CreatureFromHandAttackingMvAtMostPower => {
                let src = item.source;
                let x = if self.obj(src).zone == Zone::Battlefield {
                    self.power(src)
                } else {
                    self.obj(src).last_power // CR 608.2h: as it last existed
                };
                self.w3cf_ask(W3cFPick {
                    cards: self.hand_cards_mv_at_most(p, x.max(0) as u32, true),
                    ..W3cFPick::new(W3cFPickKind::AttackingCard, src, p)
                });
            }
            W3cFEffect::DamagePerYourArtifact { slot } => {
                let n = self.permanents(p).filter(|&x| self.types_of(x).artifact).count() as i32;
                if let (Some(&Chosen::Player(q)), Some(true)) =
                    (item.targets.get(slot as usize), legal.get(slot as usize))
                {
                    if n > 0 {
                        self.deal_damage(item.source, Target::Player(q), n);
                    }
                }
            }
            W3cFEffect::GoadCantBlockThisTurn { slot } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.run_effect(item, legal, Effect::Goad(slot));
                    let (zcc, until) = (self.obj(c).zcc, self.turn + 1);
                    self.lppd.cant_block.push((c, zcc, until));
                }
            }
            W3cFEffect::Encore => {
                let def = self.obj(item.source).def;
                self.w3cf.encores += 1;
                let (batch, turn) = (self.w3cf.encores, self.turn);
                let mut made = Vec::new();
                for q in self.opponents(p).collect::<Vec<_>>() {
                    for token in self.w3cf_copies(p, def, 1, |_| {}) {
                        let o = self.obj_mut(token);
                        o.granted = o.granted.with(Keywords::HASTE);
                        let zcc = o.zcc;
                        self.w3cf.encored.push(Encored {
                            token,
                            zcc,
                            attacks: q,
                            turn,
                            batch,
                            card: item.source,
                            controller: p,
                        });
                        made.push(token);
                    }
                }
                self.last_created = made;
            }
            W3cFEffect::EncoreSacrifice => {
                let (mine, others): (Vec<Encored>, Vec<Encored>) = std::mem::take(&mut self.w3cf.encored)
                    .into_iter()
                    .partition(|e| e.batch == item.amount);
                self.w3cf.encored = others;
                for e in mine {
                    let o = self.obj(e.token);
                    if o.zone == Zone::Battlefield
                        && o.zcc == e.zcc
                        && o.controller == p
                        && !self.cant_be_sacrificed(e.token)
                    {
                        self.move_to(e.token, Zone::Graveyard);
                        self.sacrificed(e.token, p);
                    }
                }
            }
            W3cFEffect::PumpSelfPerDefendersLand => {
                let src = item.source;
                let q = self.mppd_that_players(item).first().copied();
                let n = q.map_or(0, |q| {
                    self.permanents(q).filter(|&x| self.types_of(x).land).count()
                });
                if self.obj(src).zone == Zone::Battlefield && n > 0 {
                    self.w3cf_eot(src, n as i32, 0, Keywords::NONE);
                }
            }
            W3cFEffect::PumpAttackersWithFlying => {
                let all = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                for c in all {
                    if self.keywords(c).has(Keywords::FLYING) {
                        self.w3cf_eot(c, 1, 1, Keywords::NONE);
                    }
                }
            }
            W3cFEffect::PartnerWith { slot, name } => {
                if let (Some(&Chosen::Player(q)), Some(true)) =
                    (item.targets.get(slot as usize), legal.get(slot as usize))
                {
                    self.ask(
                        q,
                        Decision::Search {
                            what: SearchFor::Named(name),
                            to: SearchTo::Hand,
                            left: 1,
                        },
                    );
                }
            }
            W3cFEffect::Connive { slot } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w3cf_connive(self.obj(c).controller, c, 1);
                }
            }
            W3cFEffect::ConniveExtra { by_amount } => {
                if let Some(c) = item.extra {
                    // Gone, whoever last controlled it does (CR 701.50b): this trigger's controller.
                    let o = self.obj(c);
                    let q = if o.zone == Zone::Battlefield {
                        o.controller
                    } else {
                        p
                    };
                    let n = if by_amount {
                        item.amount.clamp(0, 255) as u8
                    } else {
                        1
                    };
                    self.w3cf_connive(q, c, n);
                }
            }
            W3cFEffect::MayConniveOnceEachTurn { slot } => {
                let key = (item.source, self.obj(item.source).zcc, self.turn);
                self.w3cf.did_once.retain(|e| e.2 == key.2);
                if let (Some(c), false) = (
                    Game::slot_object(item, legal, slot),
                    self.w3cf.did_once.contains(&key),
                ) {
                    self.w3cf_ask(W3cFPick {
                        yes: true,
                        rest: vec![c],
                        ..W3cFPick::new(W3cFPickKind::ConniveOnce(c), item.source, p)
                    });
                }
            }
            W3cFEffect::LesserAttackerDoubleStrike { slot } => {
                let c = Game::slot_object(item, legal, slot);
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                if let Some(c) = c {
                    let power = self.power(c);
                    let cards: Vec<ObjId> = attackers
                        .into_iter()
                        .filter(|&x| x != c && self.power(x) < power)
                        .collect();
                    self.w3cf_ask(W3cFPick {
                        no: false,
                        cards,
                        ..W3cFPick::new(W3cFPickKind::DoubleStriker, item.source, p)
                    });
                }
            }
            W3cFEffect::OwnerPutsSecondOrBottom { slot } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let owner = self.obj(c).owner;
                    self.w3cf_ask(W3cFPick {
                        yes: true,
                        rest: vec![c],
                        ..W3cFPick::new(W3cFPickKind::SecondOrBottom(c), item.source, owner)
                    });
                }
            }
            W3cFEffect::Backup { slot, n, keywords } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.run_effect(item, legal, Effect::Counters { slot, n });
                    if c != item.source {
                        self.w3cf_eot(c, 0, 0, keywords);
                        let (zcc, turn) = (self.obj(c).zcc, self.turn);
                        let backup = |e: &Effect| matches!(e, Effect::LaneW3cF(W3cFEffect::Backup { .. }));
                        let triggers: Vec<(When, Ability)> = self
                            .def_of(item.source)
                            .triggers
                            .iter()
                            .filter(|t| !t.ability.effects.iter().any(backup))
                            .map(|t| (t.when, t.ability.clone()))
                            .collect();
                        self.w3cf.backed.retain(|b| b.turn == turn);
                        if !triggers.is_empty() {
                            self.w3cf.backed.push(Backed {
                                creature: c,
                                zcc,
                                turn,
                                triggers,
                            });
                        }
                    }
                }
            }
            W3cFEffect::CantBeBlockedByPowerAtMost { slot, power } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn) = (self.obj(c).zcc, self.turn);
                    self.w3cf.daunting.retain(|e| e.2 == turn);
                    self.w3cf.daunting.push((c, zcc, turn, power));
                }
            }
            W3cFEffect::TopPowerPutPermanent => {
                let x = self.w3cf_power(item.source).max(0) as usize;
                let top: Vec<ObjId> = self.players[p].library.iter().rev().take(x).copied().collect();
                let (cards, rest): (Vec<ObjId>, Vec<ObjId>) = top.into_iter().partition(|&c| {
                    let d = self.def_of(c);
                    d.types.is_permanent() && d.cost.mana_value() as usize <= x
                });
                self.w3cf_ask(W3cFPick {
                    cards,
                    rest,
                    ..W3cFPick::new(W3cFPickKind::TopPut, item.source, p)
                });
            }
            W3cFEffect::CopyAttackingModified => {
                let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
                let mut rest = Vec::new();
                for c in attackers {
                    if self.obj(c).controller != p || !self.lph_is_modified(c) {
                        continue;
                    }
                    let creature = self.types_of(c).creature;
                    let n = self.token_doubling(p) * self.creature_token_tripling(p, creature);
                    rest.extend(std::iter::repeat_n(c, n.max(0) as usize));
                }
                self.w3cf.mirrored.clear();
                self.w3cf_mirror_next(item.source, p, rest);
            }
            W3cFEffect::Demonstrate => {
                if self.w3cf_demonstrated(item.source).is_some() {
                    self.w3cf_ask(W3cFPick {
                        yes: true,
                        ..W3cFPick::new(W3cFPickKind::Demonstrate, item.source, p)
                    });
                }
            }
            W3cFEffect::ReturnGainManaValueExileThis { slot } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let mv = self.def_of(c).cost.mana_value() as i32;
                    self.move_to(c, Zone::Hand);
                    self.gain_life(p, mv);
                }
                if item.kind == StackKind::Spell && self.obj(item.source).zone == Zone::Stack {
                    self.move_to(item.source, Zone::Exile);
                }
            }
            W3cFEffect::ReturnACreatureCard => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.creature)
                    .collect();
                self.w3cf_ask(W3cFPick {
                    no: false,
                    cards,
                    ..W3cFPick::new(W3cFPickKind::ReturnCreature, item.source, p)
                });
            }
            W3cFEffect::ShuffleRevealNonlandCastFree => {
                self.shuffle_library(p);
                let mut rest = Vec::new();
                while let Some(&c) = self.players[p].library.last() {
                    if !self.def_of(c).types.land {
                        self.move_to(c, Zone::Exile);
                        self.w3cf_may_cast_free(p, c);
                        break;
                    }
                    self.players[p].library.pop();
                    rest.push(c);
                }
                self.put_among_rest(p, rest, false);
            }
            W3cFEffect::DestroyControllerCastsFree { slot } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let (zcc, q) = (self.obj(c).zcc, self.obj(c).controller);
                    self.run_effect(item, legal, Effect::Destroy(slot));
                    if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc {
                        return; // it wasn't destroyed
                    }
                    while let Some(&x) = self.players[q].library.last() {
                        self.move_to(x, Zone::Exile);
                        if !self.def_of(x).types.land {
                            self.w3cf_may_cast_free(q, x);
                            break;
                        }
                    }
                }
            }
            W3cFEffect::ConniveTargets => {
                self.w3cf.to_connive = (0..item.targets.len())
                    .filter_map(|n| Game::slot_object(item, legal, n as u8))
                    .map(|c| (c, self.obj(c).controller))
                    .collect();
                self.w3cf_connive_queued(item.source);
            }
            W3cFEffect::ConniveConvokers => {
                let key = (item.source, self.obj(item.source).zcc);
                let who = self.w3cf.convoked.iter().rfind(|e| (e.0, e.1) == key).cloned();
                self.w3cf.to_connive = who
                    .map_or(Vec::new(), |e| e.2)
                    .into_iter()
                    .map(|(c, zcc)| {
                        let o = self.obj(c);
                        if o.zone == Zone::Battlefield && o.zcc == zcc {
                            (c, o.controller)
                        } else {
                            (item.source, p) // gone (CR 701.50b): no counter, the rest as usual
                        }
                    })
                    .collect();
                self.w3cf_connive_queued(item.source);
            }
            W3cFEffect::ConniveQueued => self.w3cf_connive_queued(item.source),
            W3cFEffect::MayPhaseOutTargets => {
                let cards = (0..item.targets.len())
                    .filter_map(|n| Game::slot_object(item, legal, n as u8))
                    .filter(|c| self.battlefield.contains(c))
                    .collect();
                self.w3cf_ask(W3cFPick {
                    cards,
                    ..W3cFPick::new(W3cFPickKind::PhaseOut, item.source, p)
                });
            }
            W3cFEffect::LoseAbilitiesBasePtEot {
                slot,
                power,
                toughness,
            } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let change = TypeChange {
                        turn: self.turn,
                        base_pt: Some((power, toughness)),
                        lose_abilities: true,
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
            W3cFEffect::PlayerReturnsCreatureCard { slot } => {
                if let (Some(&Chosen::Player(q)), Some(true)) =
                    (item.targets.get(slot as usize), legal.get(slot as usize))
                {
                    let cards: Vec<ObjId> = self.players[q]
                        .graveyard
                        .iter()
                        .copied()
                        .filter(|&c| self.def_of(c).types.creature)
                        .collect();
                    self.w3cf_ask(W3cFPick {
                        no: false,
                        cards,
                        ..W3cFPick::new(W3cFPickKind::CreatureToHand, item.source, q)
                    });
                }
            }
            W3cFEffect::SacrificeThenCastFromTop { n } => {
                let o = self.obj(item.source);
                if o.zone != Zone::Battlefield
                    || o.controller != p
                    || item.source_zcc.is_some_and(|z| z != o.zcc)
                    || self.cant_be_sacrificed(item.source)
                {
                    return;
                }
                self.move_to(item.source, Zone::Graveyard);
                self.sacrificed(item.source, p);
                for _ in 0..n {
                    let Some(&c) = self.players[p].library.last() else {
                        break;
                    };
                    self.move_to(c, Zone::Exile);
                    self.w3cf_may_cast_free(p, c);
                }
                self.free_casts_to_hand = true;
            }
            W3cFEffect::SpellsCostLessThisTurn => {
                let turn = self.turn;
                let e = &mut self.w3cf.spells_cheaper[p];
                *e = (turn, if e.0 == turn { e.1.saturating_add(1) } else { 1 });
            }
            W3cFEffect::DiscardOrSacrificeEach => {
                let mut players = vec![p];
                players.extend(self.mppd_that_players(item).first().filter(|&&q| q != p));
                let (n, active) = (self.n_players(), self.active);
                players.sort_by_key(|&q| (q + n - active) % n); // APNAP (CR 101.4)
                self.w3cf.waste = players;
                self.w3cf_waste_next(item.source, p, Vec::new());
            }
            W3cFEffect::ForerunnerLook => {
                let top: Vec<ObjId> = self.players[p].library.iter().rev().take(5).copied().collect();
                let (cards, rest): (Vec<ObjId>, Vec<ObjId>) = top.into_iter().partition(|&c| {
                    let d = self.def_of(c);
                    d.types.creature && d.cost.mana_value() <= 3
                });
                self.w3cf_ask(W3cFPick {
                    cards,
                    rest,
                    ..W3cFPick::new(W3cFPickKind::ForerunnerReveal, item.source, p)
                });
            }
        }
    }

    /// The cards of the choice in progress that `viewer`'s guess at what's hidden leaves as they are
    /// (`Game::determinize`): all that the chooser has looked at; for anyone else, the one already
    /// revealed or chosen.
    pub(super) fn w3cf_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        let Some(k) = &self.w3cf.pick else {
            return Vec::new();
        };
        if k.player == viewer {
            return [&k.cards[..], &k.rest].concat();
        }
        match k.kind {
            W3cFPickKind::ForerunnerPut(c) | W3cFPickKind::CowlPut(c) | W3cFPickKind::CowlBottom(c) => {
                vec![c]
            }
            W3cFPickKind::AttackWhat => k.rest.clone(),
            _ => Vec::new(),
        }
    }

    /// Asks `k`'s player to choose, unless the only answer is `No`.
    fn w3cf_ask(&mut self, k: W3cFPick) {
        let (source, player, kind) = (k.src, k.player, k.kind);
        let only_no = k.cards.is_empty() && k.players.is_empty() && !k.yes;
        self.w3cf.pick = Some(k);
        if only_no {
            return self.w3cf_decide(Action::No);
        }
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W3cFPick(kind),
            },
        );
    }

    /// `LpPbWhy::W3cFPick`'s answers.
    pub(super) fn w3cf_legal(&self) -> Vec<Action> {
        let Some(k) = self.w3cf.pick.as_ref() else {
            return vec![Action::No];
        };
        let mut v: Vec<Action> = k.cards.iter().copied().map(Action::Pick).collect();
        v.extend(k.players.iter().copied().map(Action::ChoosePlayer));
        if k.yes {
            v.push(Action::Yes);
        }
        if k.no || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w3cf_decide(&mut self, a: Action) {
        let Some(k) = self.w3cf.pick.take() else {
            return;
        };
        let p = k.player;
        match k.kind {
            W3cFPickKind::ForerunnerReveal => {
                let mut rest = k.rest;
                let picked = match a {
                    Action::Pick(c) => Some(c),
                    _ => None,
                };
                rest.extend(k.cards.into_iter().filter(|&c| Some(c) != picked));
                match picked {
                    Some(c) if self.active == p => self.w3cf_ask(W3cFPick {
                        yes: true,
                        rest: std::iter::once(c).chain(rest).collect(),
                        ..W3cFPick::new(W3cFPickKind::ForerunnerPut(c), k.src, p)
                    }),
                    _ => {
                        if let Some(c) = picked {
                            self.move_to(c, Zone::Hand);
                        }
                        self.put_among_rest(p, rest, false);
                    }
                }
            }
            W3cFPickKind::CowlPut(c) => {
                if a == Action::Yes {
                    self.move_to(c, Zone::Battlefield);
                } else {
                    self.w3cf_ask(W3cFPick {
                        yes: true,
                        rest: k.rest,
                        ..W3cFPick::new(W3cFPickKind::CowlBottom(c), k.src, p)
                    });
                }
            }
            W3cFPickKind::CowlBottom(_) => {
                if a == Action::Yes {
                    self.put_among_rest(p, k.rest, false);
                }
            }
            W3cFPickKind::Exploit => {
                if let Action::Pick(c) = a {
                    // Noted before it leaves: a creature may exploit itself, and its own trigger
                    // looks back (CR 603.10a).
                    let o = self.obj(k.src);
                    if o.zone == Zone::Battlefield && Some(o.zcc) == k.zcc && self.types_of(k.src).creature {
                        let q = o.controller;
                        self.fire_source(k.src, When::W3cFExploits);
                        self.fire(q, When::W3cFYourCreatureExploits, None);
                    }
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
            W3cFPickKind::AttackingCard => {
                if let (Action::Pick(c), true) = (a, self.combat.is_some()) {
                    let players: Vec<PlayerId> = self.opponents(p).collect();
                    let cards: Vec<ObjId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&w| {
                            (self.types_of(w).planeswalker
                                && players.contains(&self.obj(w).controller)
                                && !self.lpcl_cant_be_attacked(w))
                                || self.battle_protector(w).is_some_and(|q| players.contains(&q))
                        })
                        .collect();
                    if players.len() == 1 && cards.is_empty() {
                        self.w3cf_enter_attacking(p, c, players[0], None);
                    } else {
                        self.w3cf_ask(W3cFPick {
                            cards,
                            players,
                            no: false,
                            rest: vec![c],
                            ..W3cFPick::new(W3cFPickKind::AttackWhat, k.src, p)
                        });
                    }
                } else if let Action::Pick(c) = a {
                    self.move_to_under(c, p); // no combat any more: just tapped (CR 508.4)
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                    }
                }
            }
            W3cFPickKind::AttackWhat => match a {
                Action::ChoosePlayer(q) => self.w3cf_enter_attacking(p, k.rest[0], q, None),
                Action::Pick(x) => {
                    let q = self.attacked_through(x);
                    self.w3cf_enter_attacking(p, k.rest[0], q, Some(x));
                }
                _ => {}
            },
            W3cFPickKind::ConniveOnce(_) => {
                if a == Action::Yes {
                    let key = (k.src, self.obj(k.src).zcc, self.turn);
                    self.w3cf.did_once.push(key);
                    let c = k.rest[0];
                    self.w3cf_connive(self.obj(c).controller, c, 1);
                }
            }
            W3cFPickKind::DoubleStriker => {
                if let Action::Pick(c) = a {
                    self.w3cf_eot(c, 0, 0, Keywords::DOUBLE_STRIKE);
                }
            }
            W3cFPickKind::SecondOrBottom(_) => {
                let c = k.rest[0];
                self.move_to(c, Zone::Library);
                let lib = &mut self.players[p].library;
                if lib.last() == Some(&c) {
                    lib.pop();
                    let at = if a == Action::Yes {
                        lib.len().saturating_sub(1)
                    } else {
                        0
                    };
                    lib.insert(at, c); // the top is the end
                }
            }
            W3cFPickKind::TopPut => {
                let mut rest = k.rest;
                rest.extend(k.cards.into_iter().filter(|&c| a != Action::Pick(c)));
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Battlefield);
                }
                self.put_among_rest(p, rest, false);
            }
            W3cFPickKind::MirrorAttack(_) => {
                let (q, at) = match a {
                    Action::ChoosePlayer(q) => (q, None),
                    Action::Pick(x) => (self.attacked_through(x), Some(x)),
                    _ => return,
                };
                self.w3cf.mirrored.push((k.rest[0], q, at));
                self.w3cf_mirror_next(k.src, p, k.rest[1..].to_vec());
            }
            W3cFPickKind::Demonstrate => {
                if let (Action::Yes, Some(spell)) = (a, self.w3cf_demonstrated(k.src)) {
                    self.w3cf_copy_for(&spell, p);
                    let players: Vec<PlayerId> = self.opponents(p).collect();
                    if players.len() == 1 {
                        self.w3cf_copy_for(&spell, players[0]);
                    } else {
                        self.w3cf_ask(W3cFPick {
                            no: false,
                            players,
                            ..W3cFPick::new(W3cFPickKind::DemonstrateWho, k.src, p)
                        });
                    }
                }
            }
            W3cFPickKind::DemonstrateWho => {
                if let (Action::ChoosePlayer(q), Some(spell)) = (a, self.w3cf_demonstrated(k.src)) {
                    self.w3cf_copy_for(&spell, q);
                }
            }
            W3cFPickKind::ReturnCreature => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Battlefield);
                }
            }
            W3cFPickKind::ConniveWhich => {
                if let Action::Pick(c) = a {
                    self.w3cf_connive_one(c);
                }
            }
            W3cFPickKind::PhaseOut => {
                let mut chosen = k.rest;
                if let Action::Pick(c) = a {
                    chosen.push(c);
                    let cards: Vec<ObjId> = k.cards.into_iter().filter(|&x| x != c).collect();
                    if !cards.is_empty() {
                        return self.w3cf_ask(W3cFPick {
                            cards,
                            rest: chosen,
                            ..W3cFPick::new(W3cFPickKind::PhaseOut, k.src, p)
                        });
                    }
                }
                for c in chosen {
                    if self.battlefield.contains(&c) {
                        let q = self.obj(c).controller;
                        self.phase_out(c, q);
                    }
                }
            }
            W3cFPickKind::CreatureToHand => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
            }
            W3cFPickKind::Waste => {
                let mut chosen = k.rest;
                if let Action::Pick(c) = a {
                    chosen.push(c);
                }
                let you = self.resolving.as_ref().map_or(p, |r| r.item.controller);
                self.w3cf_waste_next(k.src, you, chosen);
            }
            W3cFPickKind::ForerunnerPut(_) => {
                let c = k.rest[0]; // the revealed card; the others follow it
                self.move_to(
                    c,
                    if a == Action::Yes {
                        Zone::Battlefield
                    } else {
                        Zone::Hand
                    },
                );
                self.put_among_rest(p, k.rest[1..].to_vec(), false);
            }
        }
    }

    /// `item` got its targets (or new ones): the valiant triggers of the permanents of its
    /// controller's that it's the first such spell or ability to target this turn.
    pub(super) fn w3cf_targeted(&mut self, item: &StackItem) {
        let (p, turn) = (item.controller, self.turn);
        self.w3cf.targeted.retain(|e| e.3 == turn);
        for &t in &item.targets {
            let Chosen::Object(id, _) = t else {
                continue;
            };
            let o = self.obj(id);
            let key = (id, o.zcc, p, turn);
            if o.zone == Zone::Battlefield && o.controller == p && !self.w3cf.targeted.contains(&key) {
                self.w3cf.targeted.push(key);
                self.fire_source(id, When::W3cFValiant);
            }
        }
    }

    /// +P/+T and keywords on `c` until end of turn.
    fn w3cf_eot(&mut self, c: ObjId, power: i32, toughness: i32, keywords: Keywords) {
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

    /// `p` creates `n` token copies of the card definition `def` (CR 707.2), with the token
    /// replacement effects that apply; `set` adjusts each one just before it enters.
    fn w3cf_copies(&mut self, p: PlayerId, def: usize, n: i32, set: impl Fn(&mut Object)) -> Vec<ObjId> {
        let creature = self.defs[def].types.creature;
        let n = n * self.token_doubling(p) * self.creature_token_tripling(p, creature);
        let mut made = Vec::new();
        for _ in 0..n {
            let id = self.add_card(p, def, Zone::Hand);
            self.obj_mut(id).copy_token = !self.defs[def].token;
            set(self.obj_mut(id));
            self.move_to(id, Zone::Battlefield);
            made.push(id);
        }
        made
    }

    /// Squad: the ways to cast `c`, one per number of times its squad cost can be paid now.
    pub(super) fn w3cf_squad_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        let mut v = Vec::new();
        for x in 0..=30 {
            let mode = CastMode {
                x,
                ..CastMode::default()
            };
            if x > 0 && !self.mode_affordable(p, c, mode) {
                break;
            }
            v.push((Action::CastX(c, x), mode));
        }
        v
    }

    /// Whether squad spell `c`, cast in `mode`, costs no mana but its squad payments (CR 118.9d:
    /// additional costs are still paid when a spell is cast without paying its mana cost).
    /// `granted`: one of `Game::spell_cost`'s other permissions to cast it free applies.
    pub(super) fn w3cf_squad_free(&self, p: PlayerId, c: ObjId, mode: CastMode, granted: bool) -> bool {
        if !self.def_of(c).mana_ext.w3c_f.squad || mode.alt || mode.flashback {
            return false;
        }
        let o = self.obj(c);
        let in_hand = o.zone == Zone::Hand || (o.zone == Zone::Stack && o.from_hand);
        o.cast_free
            || granted
            || (in_hand
                && (self.lppa.cast_from_hand_free[p]
                    || self.permanents(p).any(|x| self.def_of(x).free_from_hand)))
    }

    /// Whether `Action::CastAlternative(c)` is the miracle cast of a card with squad (Zephyrim).
    pub(super) fn w3cf_squad_miracle(&self, c: ObjId) -> bool {
        self.w3cf.on
            && self.def_of(c).mana_ext.w3c_f.squad
            && self.def_of(c).lp_ns.miracle.is_some()
            && self.lpns.miracle_casts.contains(&c)
    }

    /// Asks how many times `p` pays `c`'s squad cost as it's cast for its miracle cost.
    pub(super) fn w3cf_ask_squad_miracle(&mut self, p: PlayerId, c: ObjId) {
        let max = self.cast_x_max(p);
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        self.ask(p, Decision::ChooseCastX { card: c, mode, max });
    }

    /// The squad spell `item` was cast: how many times its squad cost was paid.
    pub(super) fn w3cf_note_squad(&mut self, item: &StackItem) {
        self.w3cf.squad.retain(|e| e.0 != item.source);
        if self.def_of(item.source).mana_ext.w3c_f.squad && item.x > 0 {
            let zcc = self.obj(item.source).zcc + 1;
            self.w3cf.squad.push((item.source, zcc, item.x));
        }
    }

    /// A copy of a squad spell is about to become the token `id` (CR 707.10f): the payments made
    /// for the original were copied with it (CR 707.10).
    pub(super) fn w3cf_squad_copy_enters(&mut self, id: ObjId, item: &StackItem) {
        if self.def_of(id).mana_ext.w3c_f.squad && item.x > 0 {
            let zcc = self.obj(id).zcc + 1;
            self.w3cf.squad.push((id, zcc, item.x));
        }
    }

    /// `id` moved: what entered and left the battlefield under each player's control this turn.
    pub(super) fn w3cf_moved(&mut self, id: ObjId, from: Zone, to: Zone, last_controller: PlayerId) {
        let turn = self.turn;
        if to == Zone::Battlefield && from != Zone::Battlefield && !self.types_of(id).land {
            let p = self.obj(id).controller;
            if self.types_of(id).artifact {
                self.w3cf.artifact_entered[p] = turn;
            }
            let e = &mut self.w3cf.entered[p];
            *e = (turn, if e.0 == turn { e.1 + 1 } else { 1 });
        }
        if from == Zone::Battlefield && to == Zone::Graveyard {
            let owner = self.obj(id).owner;
            let before = self.triggered.len();
            self.fire_opponents_of(owner, When::W3cFPermanentToOpponentsGraveyard, None);
            for t in &mut self.triggered[before..] {
                t.about = Some(owner);
            }
        }
        if from == Zone::Battlefield && to != Zone::Battlefield {
            self.w3cf.left[last_controller] = turn;
        }
    }

    pub(super) fn w3cf_celebration(&self, p: PlayerId) -> bool {
        let (turn, n) = self.w3cf.entered[p];
        turn == self.turn && n >= 2
    }

    pub(super) fn w3cf_revolt(&self, p: PlayerId) -> bool {
        self.turn > 0 && self.w3cf.left[p] == self.turn
    }

    /// Puts `c` onto the battlefield under `p`'s control tapped and attacking `q`, or `at`, a
    /// planeswalker of theirs or a battle they protect (CR 508.4).
    fn w3cf_enter_attacking(&mut self, p: PlayerId, c: ObjId, q: PlayerId, at: Option<ObjId>) {
        self.put_onto_battlefield_attacking(c, p);
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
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

    /// The ways to cast offering card `c`: plainly, or sacrificing each permanent it may.
    pub(super) fn w3cf_offering_modes(
        &self,
        p: PlayerId,
        c: ObjId,
        what: Offering,
    ) -> Vec<(Action, CastMode)> {
        let may = |&x: &ObjId| {
            x != c
                && !self.cant_be_sacrificed(x)
                && match what {
                    Offering::Artifact => self.types_of(x).artifact,
                    Offering::Subtype(sub) => self.has_subtype(x, sub),
                }
        };
        std::iter::once((Action::Cast(c), CastMode::default()))
            .chain(
                self.permanents(p)
                    .filter(may)
                    .map(|x| (Action::CastWith(c, x), CastMode::with(x))),
            )
            .collect()
    }

    /// Takes the offered permanent's mana cost off `cost` (CR 702.48c, 118.7): each type of mana
    /// from the same type, what's over from generic. A hybrid symbol counts as the half that takes
    /// off more (or, equal, leaves the cost easier to pay).
    pub(super) fn w3cf_offered(&self, mode: CastMode, cost: &mut ManaCost) {
        let Some(x) = mode.extra else {
            return;
        };
        let off = self.def_of(x).cost;
        fn take(from: &mut u8, n: u8) -> u8 {
            let k = n.min(*from);
            *from -= k;
            n - k
        }
        let mut generic = off.generic + take(&mut cost.colorless, off.colorless);
        for k in 0..5 {
            generic += take(&mut cost.colored[k], off.colored[k]);
        }
        for (k, &(a, b)) in crate::mana::PAIRS.iter().enumerate() {
            let left = take(&mut cost.colored[a], off.hybrid[k]);
            generic += take(&mut cost.colored[b], left);
        }
        generic += off.twobrid.iter().sum::<u8>() * 2;
        cost.generic = cost.generic.saturating_sub(generic);
    }

    /// An offered permanent that is sacrificed for its own mana (a Treasure): it can't do both, so
    /// it doesn't pay, and is sacrificed first. Any other can tap for mana first (CR 601.2g-h).
    pub(super) fn w3cf_offered_treasure(&self, c: ObjId, extra: Option<ObjId>) -> Option<ObjId> {
        self.def_of(c).mana_ext.w3c_f.offering?;
        extra.filter(|&x| self.def_of(x).sac_for_mana)
    }

    /// Keywords this lane's statics give `id`.
    pub(super) fn w3cf_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        let Some(c) = self.combat.as_ref() else {
            return k;
        };
        // Attacking a player, not a planeswalker or battle.
        if !c.attackers.contains(&id) || c.at_planeswalker.iter().any(|e| e.0 == id) {
            return k;
        }
        let q = self.defending_player(id);
        let yes = self.battlefield.iter().any(|&x| {
            self.obj(x).controller != q
                && self.def_of(x).mana_ext.w3c_f.attackers_double_strike
                && !self.lost_abilities(x)
        });
        if yes {
            k.with(Keywords::DOUBLE_STRIKE)
        } else {
            k
        }
    }

    /// The power of `c`, as it last existed on the battlefield if it has left (CR 608.2h).
    fn w3cf_power(&self, c: ObjId) -> i32 {
        if self.obj(c).zone == Zone::Battlefield {
            self.power(c)
        } else {
            self.obj(c).last_power
        }
    }

    /// What a creature `p` puts onto the battlefield attacking may attack (CR 508.4): opponents, and
    /// the planeswalkers and battles.
    fn w3cf_attackable(&self, p: PlayerId) -> (Vec<PlayerId>, Vec<ObjId>) {
        let players: Vec<PlayerId> = self.opponents(p).collect();
        let cards = self
            .battlefield
            .iter()
            .copied()
            .filter(|&w| {
                (self.types_of(w).planeswalker
                    && players.contains(&self.obj(w).controller)
                    && !self.lpcl_cant_be_attacked(w))
                    || self.battle_protector(w).is_some_and(|q| players.contains(&q))
            })
            .collect();
        (players, cards)
    }

    /// Mirror-Style Master: asks what each copy attacks (if there's a choice), then creates them all.
    fn w3cf_mirror_next(&mut self, src: ObjId, p: PlayerId, rest: Vec<ObjId>) {
        let (players, cards) = self.w3cf_attackable(p);
        if !rest.is_empty() && players.len() + cards.len() > 1 {
            let about = rest[0];
            return self.w3cf_ask(W3cFPick {
                cards,
                players,
                no: false,
                rest,
                ..W3cFPick::new(W3cFPickKind::MirrorAttack(about), src, p)
            });
        }
        let mut all = std::mem::take(&mut self.w3cf.mirrored);
        all.extend(
            rest.into_iter()
                .filter_map(|c| Some((c, *players.first()?, None))),
        );
        let mut made = Vec::new();
        for (c, q, at) in all {
            let def = self.obj(c).def;
            let token = self.add_card(p, def, Zone::Hand);
            let copy_token = !self.defs[def].token;
            self.obj_mut(token).copy_token = copy_token;
            self.w3cf_enter_attacking(p, token, q, at);
            if self.obj(token).zone == Zone::Battlefield {
                self.obj_mut(token).exile_end_combat = true;
                made.push(token);
            }
        }
        self.last_created = made;
    }

    /// `c`'s abilities from backup that trigger on `when`.
    fn w3cf_backed_triggers(&mut self, c: ObjId, when: When, amount: i32, about: Option<PlayerId>) {
        let o = self.obj(c);
        let (zcc, controller, turn) = (o.zcc, o.controller, self.turn);
        let abilities: Vec<Ability> = self
            .w3cf
            .backed
            .iter()
            .filter(|b| b.creature == c && b.zcc == zcc && b.turn == turn)
            .flat_map(|b| b.triggers.iter().filter(|t| t.0 == when).map(|t| t.1.clone()))
            .collect();
        for a in abilities {
            self.w3cf_push_trigger(c, controller, a);
            if let Some(t) = self.triggered.last_mut() {
                (t.amount, t.about) = (amount, about);
            }
        }
    }

    /// `item`'s spell was just cast.
    pub(super) fn w3cf_cast(&mut self, item: &StackItem) {
        self.w3cf_note_squad(item);
        let (p, card, turn) = (item.controller, item.source, self.turn);
        let creature = self.types_of(card).creature;
        let first_elsewhere = !self.obj(card).from_hand && self.w3cf.cast_elsewhere[p] != turn;
        if !self.obj(card).from_hand {
            self.w3cf.cast_elsewhere[p] = turn;
        }
        let mut times = 0;
        for x in self.permanents(p).filter(|&x| !self.lost_abilities(x)) {
            let e = &self.def_of(x).mana_ext.w3c_f;
            times += (creature && e.creatures_demonstrate) as usize;
            times += (first_elsewhere && e.first_elsewhere_demonstrates) as usize;
        }
        if times > 0 {
            self.w3cf.demonstrating.retain(|s| s.source != card);
            self.w3cf.demonstrating.push(item.clone());
            for _ in 0..times {
                let demonstrate = Effect::LaneW3cF(W3cFEffect::Demonstrate);
                self.w3cf_push_trigger(card, p, Ability::new(vec![], vec![demonstrate]));
            }
        }
    }

    /// The spell a demonstrate ability of `card` copies, as it was cast.
    fn w3cf_demonstrated(&self, card: ObjId) -> Option<StackItem> {
        self.w3cf
            .demonstrating
            .iter()
            .chain(&self.cast_snapshots)
            .rfind(|s| s.source == card)
            .cloned()
    }

    /// `q` copies `spell` (CR 707.10), choosing its new targets as it's put onto the stack.
    fn w3cf_copy_for(&mut self, spell: &StackItem, q: PlayerId) {
        self.pending_copies.push(StackItem {
            kind: StackKind::SpellCopy,
            controller: q,
            ..spell.clone()
        });
    }

    /// `q` may cast the exiled `card` now without paying its mana cost; else it stays exiled.
    fn w3cf_may_cast_free(&mut self, q: PlayerId, card: ObjId) {
        self.obj_mut(card).cast_free = true;
        self.free_casts.push(card);
        self.free_caster = q;
        self.free_casts_to_hand = false;
    }

    /// The next creature told to connive: the first player in APNAP order with one chooses which of
    /// theirs (CR 701.50c).
    fn w3cf_connive_queued(&mut self, src: ObjId) {
        let n = self.n_players();
        let turn_order = |q: PlayerId| (q + n - self.active) % n;
        let Some(q) = self
            .w3cf
            .to_connive
            .iter()
            .map(|e| e.1)
            .min_by_key(|&q| turn_order(q))
        else {
            return;
        };
        let mut cards: Vec<ObjId> = self
            .w3cf
            .to_connive
            .iter()
            .filter(|e| e.1 == q)
            .map(|e| e.0)
            .collect();
        cards.dedup();
        if cards.len() == 1 {
            return self.w3cf_connive_one(cards[0]);
        }
        self.w3cf_ask(W3cFPick {
            no: false,
            cards,
            ..W3cFPick::new(W3cFPickKind::ConniveWhich, src, q)
        });
    }

    /// `c`, one of those told to, connives; the others follow once it's done.
    fn w3cf_connive_one(&mut self, c: ObjId) {
        let Some(i) = self.w3cf.to_connive.iter().position(|e| e.0 == c) else {
            return;
        };
        let (_, q) = self.w3cf.to_connive.remove(i);
        if !self.w3cf.to_connive.is_empty() {
            if let Some(r) = self.resolving.as_mut() {
                r.remaining
                    .push_front(Effect::LaneW3cF(W3cFEffect::ConniveQueued));
            }
        }
        self.w3cf_connive(q, c, 1);
    }

    /// After paying for `c`: those of `before` now tapped convoked it.
    pub(super) fn w3cf_note_convokers(&mut self, c: ObjId, before: &[ObjId]) {
        let with = before
            .iter()
            .filter(|&&x| self.obj(x).tapped)
            .map(|&x| (x, self.obj(x).zcc))
            .collect();
        let zcc = self.obj(c).zcc;
        self.w3cf.convoked.retain(|e| e.0 != c);
        self.w3cf.convoked.push((c, zcc, with));
    }

    /// `owner` discarded `id`.
    pub(super) fn w3cf_discarded(&mut self, owner: PlayerId, id: ObjId) {
        if self.def_of(id).types.land {
            self.fire_batched(owner, |w| w == When::W3cFYouDiscardOneOrMoreLands);
        }
    }

    /// Eumidian Wastewaker: the next player chooses, or all that was chosen goes at once.
    fn w3cf_waste_next(&mut self, src: ObjId, you: PlayerId, chosen: Vec<ObjId>) {
        while !self.w3cf.waste.is_empty() {
            let q = self.w3cf.waste.remove(0);
            let mut cards = self.players[q].hand.clone();
            cards.extend(self.permanents(q).filter(|&x| !self.cant_be_sacrificed(x)));
            if !cards.is_empty() {
                return self.w3cf_ask(W3cFPick {
                    no: false,
                    cards,
                    rest: chosen,
                    ..W3cFPick::new(W3cFPickKind::Waste, src, q)
                });
            }
        }
        let mut lands = 0;
        for c in chosen {
            let (from, q) = (self.obj(c).zone, self.obj(c).controller);
            let land = self.def_of(c).types.land && !self.is_token(c);
            self.move_to(c, Zone::Graveyard);
            if from == Zone::Battlefield {
                self.sacrificed(c, q);
            }
            lands += (land && self.obj(c).zone == Zone::Graveyard) as usize;
        }
        for _ in 0..lands {
            self.draw(you);
        }
    }

    /// Spellbinding Soprano: {1} less for `p`'s instant and sorcery spells this turn.
    pub(super) fn w3cf_spell_discount(&self, p: PlayerId, c: ObjId, mode: CastMode) -> u8 {
        let (turn, n) = self.w3cf.spells_cheaper[p];
        let t = self.def_of(c).types;
        if turn == self.turn && (t.instant || t.sorcery || mode.mode == Some(OMEN_MODE)) {
            n
        } else {
            0
        }
    }

    /// Whether `blocker` can't block `attacker`: a creature token with Legion Loyalist, anything
    /// with Security Bypass on the only attacker (CR 506.5).
    pub(super) fn w3cf_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let zcc = self.obj(attacker).zcc;
        (self.is_token(blocker) && self.w3cf.token_proof.contains(&(attacker, zcc, self.turn)))
            || self.w3cf.daunting.iter().any(|&(c, z, turn, power)| {
                (c, z, turn) == (attacker, zcc, self.turn) && self.power(blocker) <= power
            })
            || (self.combat.as_ref().is_some_and(|c| c.attackers == [attacker])
                && self.battlefield.iter().any(|&x| {
                    self.obj(x).attached_to == Some((attacker, zcc))
                        && self.def_of(x).mana_ext.w3c_f.attached_unblockable_alone
                        && !self.lost_abilities(x)
                }))
    }

    /// `a` dealt `amount` combat damage to a player: its Auras' and Equipment's connives.
    pub(super) fn w3cf_combat_damaged(&mut self, a: ObjId, amount: i32) {
        let key = Some((a, self.obj(a).zcc));
        let holder = self.obj(a).controller;
        self.w3cf_backed_triggers(a, When::DealsCombatDamageToPlayer, amount, None);
        for x in self.battlefield.clone() {
            if self.obj(x).attached_to != key || self.lost_abilities(x) {
                continue;
            }
            let (source, p, n) = match self.def_of(x).mana_ext.w3c_f.hit_connives {
                HitConnives::None => continue,
                HitConnives::CreatureHas => (a, holder, 1),
                HitConnives::ByAmount => (x, self.obj(x).controller, amount),
            };
            let connive = Effect::LaneW3cF(W3cFEffect::ConniveExtra { by_amount: true });
            self.w3cf_push_trigger(source, p, Ability::new(vec![], vec![connive]));
            if let Some(t) = self.triggered.last_mut() {
                (t.extra, t.amount) = (Some(a), n);
            }
        }
    }

    /// `creature` connives `n` (CR 701.50d), its controller `p` drawing and discarding.
    fn w3cf_connive(&mut self, p: PlayerId, creature: ObjId, n: u8) {
        for _ in 0..n {
            self.draw(p);
        }
        self.w4c_bugs47_after_draws(W4cBugs47Step::Connive { p, creature, left: n });
    }

    /// `Game::connive_next`'s hook, `left` cards still to discard for `creature`'s connive: Leader,
    /// Super-Genius's extra draw as it starts, and the triggers once it's complete (CR 701.50f; none
    /// for connive 0, 701.50e). True if that draw waits for a question: the rest follows it
    /// (game/w4c_bugs47.rs).
    pub(super) fn w3cf_conniving(&mut self, p: PlayerId, creature: ObjId, left: u8) -> bool {
        let started = self.w3cf.conniving == Some(creature);
        if left == 0 && !started {
            return false;
        }
        if !started {
            // Each Leader's replacement applies once to the event (CR 614.5), in any order: a card.
            let leaders = self
                .permanents(p)
                .filter(|&x| self.def_of(x).mana_ext.w3c_f.connive_draws && !self.lost_abilities(x))
                .count();
            for _ in 0..leaders {
                self.w4calms_new_instruction(); // "draw a card" (game/w4c_alms.rs)
                self.draw(p);
            }
            if self.w4c_bugs47_waits(W4cBugs47Step::Connive { p, creature, left }) {
                self.w3cf.conniving = Some(creature);
                return true;
            }
        }
        if left > 0 && !self.players[p].hand.is_empty() {
            self.w3cf.conniving = Some(creature);
            return false; // a discard is asked for
        }
        self.w3cf.conniving = None;
        let before = self.triggered.len();
        self.fire(p, When::W3cFYourCreatureConnives, None);
        self.fill_triggering(before, creature);
        false
    }

    /// `id` was just sacrificed by `p`.
    pub(super) fn w3cf_sacrificed(&mut self, id: ObjId, p: PlayerId) {
        if self.has_subtype(id, "Clue") || self.has_subtype(id, "Food") {
            self.fire(p, When::W3cFYouSacrificeClueOrFood, None);
        }
    }

    /// The attackers are declared (CR 508.1m).
    pub(super) fn w3cf_attacks_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        for &c in &attackers {
            self.w3cf_backed_triggers(c, When::Attacks, 0, None);
        }
        if attackers.len() >= 3 {
            for &c in &attackers {
                self.fire_source(c, When::W3cFBattalion);
            }
        }
        let active = self.active;
        let powers: Vec<i32> = attackers.iter().map(|&c| self.power(c)).collect();
        let most = powers.iter().copied().max().unwrap_or(0);
        for (&c, &power) in attackers.iter().zip(&powers) {
            if power >= most {
                continue; // no other attacker has greater power
            }
            self.fire_source(c, When::W3cFTraining);
            if self.is_token(c) && !self.lost_abilities(c) {
                // Elder Arthur Maxson: each instance triggers separately (CR 702.149b).
                let granters = self
                    .permanents(active)
                    .filter(|&x| self.def_of(x).mana_ext.w3c_f.tokens_train && !self.lost_abilities(x))
                    .count();
                for _ in 0..granters {
                    let train = Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]);
                    self.w3cf_push_trigger(c, active, train);
                }
            }
        }
    }

    /// Encore: each token attacks its opponent this turn if able (CR 702.141a, 508.1d), once: only in
    /// the first combat it can. A requirement never makes `p` pay a cost to attack. `v` is the
    /// declarations on offer; the token's others go, and so does finishing without it.
    pub(super) fn w3cf_encore_attacks(&self, p: PlayerId, v: &mut Vec<Action>) {
        let multi = self.multi_combat_now();
        for e in &self.w3cf.encored {
            let (c, q) = (e.token, e.attacks);
            let o = self.obj(c);
            if e.turn != self.turn || o.zcc != e.zcc || o.controller != p || o.attacks_turn.0 == self.turn {
                continue;
            }
            if self.has_left(q) {
                continue;
            }
            let free = |g: &Game| {
                g.attack_candidates(p).any(|x| x == c)
                    && g.attack_tax(q, false) == 0
                    && g.lptax_attack_pips(p, false) == 0
                    && !g.lppb_attack_you_full(q)
            };
            let (free, at) = if multi {
                (self.as_defender(q, free), Action::AttackPlayer(c, q))
            } else {
                (free(self), Action::Attack(c))
            };
            if !free {
                continue;
            }
            v.retain(|a| *a != Action::FinishAttacks);
            // Goaded by that opponent too, attacking another player obeys as many requirements.
            let goaded = self.is_goaded(c) && self.goaders(c).contains(&q);
            if !goaded {
                v.retain(|a| match *a {
                    Action::Attack(x) | Action::AttackPlayer(x, _) | Action::AttackPlaneswalker(x, _) => {
                        x != c
                    }
                    _ => true,
                });
            }
            if !v.contains(&at) {
                v.push(at);
            }
        }
    }

    /// The end step begins: encore's delayed triggers, one for each time it resolved.
    pub(super) fn w3cf_end_step(&mut self) {
        let mut seen = Vec::new();
        for e in self.w3cf.encored.clone() {
            if seen.contains(&e.batch) {
                continue;
            }
            seen.push(e.batch);
            let sacrifice = Ability::new(vec![], vec![Effect::LaneW3cF(W3cFEffect::EncoreSacrifice)]);
            self.w3cf_push_trigger(e.card, e.controller, sacrifice);
            if let Some(t) = self.triggered.last_mut() {
                t.amount = e.batch;
            }
        }
    }

    /// Pushes a trigger no definition lists: `ability` from `source`, controlled by `controller`,
    /// resolving as written whatever `source` is by then.
    fn w3cf_push_trigger(&mut self, source: ObjId, controller: PlayerId, ability: Ability) {
        let n = OWN_TRIGGERS + self.w3cf.next_trigger;
        self.w3cf.next_trigger += 1;
        let zcc = self.obj(source).zcc;
        self.trigger_snapshots.push((source, zcc, n, ability));
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            source_zcc: Some(zcc),
            ..Game::casting(source, controller)
        });
    }

    /// `id` entered the battlefield (its enters triggers are being gathered).
    pub(super) fn w3cf_entered(&mut self, id: ObjId) {
        let o = self.obj(id);
        let (zcc, c) = (o.zcc, o.controller);
        if let Some(i) = self.w3cf.squad.iter().position(|e| e.0 == id) {
            let (_, z, times) = self.w3cf.squad.remove(i);
            if z == zcc {
                let before = self.triggered.len();
                self.fire_source(id, When::W3cFSquadEnters);
                for t in &mut self.triggered[before..] {
                    t.amount = times as i32;
                }
            }
        }
        let before = self.triggered.len();
        self.fire_source(id, When::W3cFExploitEnters);
        for t in &mut self.triggered[before..] {
            t.source_zcc = Some(zcc);
        }
        let ty = self.types_of(id);
        if ty.creature && ty.legendary && !self.lost_abilities(id) {
            // Colonel Autumn: each instance triggers separately (CR 113.2c).
            let granters = self
                .permanents(c)
                .filter(|&x| x != id && self.def_of(x).mana_ext.w3c_f.legends_exploit)
                .filter(|&x| !self.lost_abilities(x))
                .count();
            for _ in 0..granters {
                let exploit = Ability::new(vec![], vec![Effect::LaneW3cF(W3cFEffect::Exploit)]);
                self.w3cf_push_trigger(id, c, exploit);
            }
        }
        let before = self.triggered.len();
        for x in self.permanents(c).filter(|&x| x != id).collect::<Vec<_>>() {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                let hit = matches!(w, When::W3cFAnotherYouControlEnters(sub) if self.has_subtype(id, sub));
                if hit && !self.lost_abilities(x) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, c)
                    });
                }
            }
        }
        self.fill_triggering(before, id);
        if self.is_token(id) && self.types_of(id).creature {
            let before = self.triggered.len();
            self.fire(c, When::W3cFCreatureTokenYouControlEnters, None);
            self.fill_triggering(before, id);
        }
    }
}
