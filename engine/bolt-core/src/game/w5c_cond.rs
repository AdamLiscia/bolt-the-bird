//! Push 5 core, lane cond: conditions, target checks and cost reductions that parked cards asked
//! for. Nothing here is read by a card that doesn't opt in, so no existing card or game changes;
//! every choice is the player's, through decisions that already exist.
//!
//! - **Object checks** ([`W5cCondCheck`]), each about an object and a player ("you"):
//!   - as a target restriction, `Filter::w5c_cond` (in `Game::filter_extras_ok`, so a target is
//!     checked as it's chosen and again on resolution): "target creature with toughness 4 or
//!     greater"; "target spell that targets you or a permanent you control";
//!   - in cost reductions, through lane D: `W3cDCond::W5cCond` with [`W5cCondCost::Targets`] ("This
//!     spell costs {N} less to cast if it targets a legendary creature / a Dinosaur you control /
//!     an attacking creature ..."), and `W3cDSpells::W5cTargets` ("Spells you cast that target a
//!     creature cost {2} less to cast"). Lane D prices them by target (it offers only targets that
//!     leave the spell payable, and locks the cost in after targets, CR 601.2f).
//! - **Cost conditions** ([`W5cCondCost`], with `W3cDCond::W5cCond`): "if you gained life this
//!   turn", "as long as you've drawn two or more cards this turn", "if an opponent controls a
//!   multicolored permanent".
//! - **Conditions** ([`Condition::W5cCond`] with a [`W5cCondIf`]), an intervening "if" checked as a
//!   trigger triggers and again as it resolves (CR 603.4), or an activation restriction
//!   (`Activated::lpa_only_if`): "if you're the monarch", "if an opponent is the monarch", "if you
//!   control a creature with toughness 4 or greater", "if you control a [subtype] creature token",
//!   "if you have more life than an opponent", "if an opponent has more life than you", "if an
//!   opponent controls more creatures than you". **Negation**: [`Condition::W5cCondNot`] holds when
//!   the inner condition doesn't ("if no creatures died this turn", "if you don't control a Pest
//!   creature token"). Only for conditions about the game as it is: one that's checked only as it
//!   triggers (`StageAtLeast`) reads as true on resolution, so its negation would be false there.
//!   **Never wrap a lane-gated condition in `W5cCondNot`**: one whose lane is off reads false, so
//!   its negation would hold for every card.
//! - **Last-known X** ([`W5cCondExt::enters_x_last_known`]): the card's "When this enters" triggers
//!   remember the X it was cast with as they trigger (`StackItem::x`), so the X stays if the
//!   permanent has left by the time they resolve (the ruling: last-known information).
//!   [`W5cCondEffect::CreateTokensTriggerX`] reads it. **Last-known kicked**
//!   ([`W5cCondExt::enters_kicked_last_known`]): the same for "if it was kicked" (1 or 0 in
//!   `StackItem::x`, the permanent's object generation in `StackItem::amount`), read by
//!   [`W5cCondEffect::DestroyOtherCreaturesKickedAll`].
//! - **Enchanted permanent** ([`W5cCondExt::enchanted_stops_nonmana_activations`]): "its activated
//!   abilities can't be activated unless they're mana abilities".
//! - **Effects** ([`Effect::LaneW5cCond`] with a [`W5cCondEffect`]): "destroy all other creatures
//!   [you control]".

use super::*;

/// A check on an object, about player "you" ([`Filter::w5c_cond`], [`W5cCondCost::Targets`],
/// `W3cDSpells::W5cTargets`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cCondCheck {
    /// No check (every existing filter).
    #[default]
    None,
    /// A creature with toughness at least this.
    ToughnessAtLeast(i32),
    /// A spell or ability on the stack that targets you or a permanent you control.
    TargetsYouOrYourPermanent,
    /// A creature.
    Creature,
    /// A legendary creature.
    LegendaryCreature,
    /// A legendary creature you control.
    YourLegendaryCreature,
    /// A permanent you control with any of these subtypes ("a Mount or Vehicle you control").
    YourAnyOf(&'static [&'static str]),
    /// An attacking creature.
    AttackingCreature,
    /// An attacking nontoken creature.
    AttackingNontokenCreature,
    /// A blocking creature.
    BlockingCreature,
    /// A creature you control with a +1/+1 counter on it.
    YourCreatureWithPlusCounter,
    /// A permanent you control.
    YourPermanent,
    /// A tapped permanent.
    TappedPermanent,
    /// A creature spell.
    CreatureSpell,
}

/// "This spell costs {N} less to cast if ..." (`W3cDCond::W5cCond`); "you" is the caster.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCondCost {
    /// It targets an object that passes the check (any of its targets).
    Targets(W5cCondCheck),
    /// You gained life this turn.
    YouGainedLifeThisTurn,
    /// You've drawn at least this many cards this turn.
    YouDrewAtLeast(u32),
    /// An opponent controls a multicolored permanent.
    OpponentControlsMulticolored,
}

impl W5cCondCost {
    /// Whether the condition depends on the spell's targets.
    pub(super) fn by_target(self) -> bool {
        matches!(self, W5cCondCost::Targets(_))
    }
}

/// The lane's conditions ([`Condition::W5cCond`]), about the ability's controller ("you").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCondIf {
    /// You're the monarch.
    YouAreMonarch,
    /// An opponent is the monarch.
    OpponentIsMonarch,
    /// You control a creature with toughness at least this.
    ControlCreatureToughnessAtLeast(i32),
    /// You control a creature token with this subtype.
    ControlCreatureTokenWithSubtype(&'static str),
    /// You have more life than an opponent (one still in the game).
    MoreLifeThanAnOpponent,
    /// An opponent has more life than you.
    OpponentHasMoreLife,
    /// An opponent controls more creatures than you.
    OpponentControlsMoreCreatures,
}

/// The lane's text on a card (`LpPbExt::w5c_cond`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cCondExt {
    /// Its "When this enters" triggers remember its X as they trigger (`StackItem::x`).
    pub enters_x_last_known: bool,
    /// Its "When this enters" triggers remember whether it was kicked (1 or 0 in `StackItem::x`)
    /// and which object entered (its zone-change count in `StackItem::amount`) as they trigger.
    pub enters_kicked_last_known: bool,
    /// "Enchanted permanent's activated abilities can't be activated unless they're mana
    /// abilities." (an Aura)
    pub enchanted_stops_nonmana_activations: bool,
}

impl W5cCondExt {
    fn any(&self) -> bool {
        self.enters_x_last_known || self.enters_kicked_last_known || self.enchanted_stops_nonmana_activations
    }
}

/// The lane's effects ([`Effect::LaneW5cCond`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCondEffect {
    /// Create X tokens of this definition, X the trigger's own (`StackItem::x`, set with
    /// [`W5cCondExt::enters_x_last_known`]).
    CreateTokensTriggerX(usize),
    /// "Destroy all other creatures you control. If it was kicked, destroy all other creatures
    /// instead." Kicked and "other" are as it triggered ([`W5cCondExt::enters_kicked_last_known`]):
    /// the permanent that entered is spared only while it's still that object.
    DestroyOtherCreaturesKickedAll,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCondState {
    /// Some card in the game has a [`W5cCondExt`] piece (never cleared).
    pub on: bool,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5ccond_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5ccond.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_cond.any());
    }

    /// Whether object `id` passes `check`, for player `you`.
    pub(super) fn w5ccond_check(&self, check: W5cCondCheck, you: PlayerId, id: ObjId) -> bool {
        let o = self.obj(id);
        let on_field = o.zone == Zone::Battlefield;
        let t = self.types_of(id);
        let creature = on_field && t.creature;
        let attacking = || self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id));
        match check {
            W5cCondCheck::None => true,
            W5cCondCheck::ToughnessAtLeast(n) => creature && self.toughness(id) >= n,
            W5cCondCheck::TargetsYouOrYourPermanent => {
                let Some(n) = self.targeted_item(id) else {
                    return false;
                };
                self.items[n].targets.iter().any(|t| match *t {
                    Chosen::Player(q) => q == you,
                    Chosen::Object(x, z) => {
                        let o = self.obj(x);
                        o.zone == Zone::Battlefield && o.zcc == z && o.controller == you
                    }
                })
            }
            W5cCondCheck::Creature => creature,
            W5cCondCheck::LegendaryCreature => creature && t.legendary,
            W5cCondCheck::YourLegendaryCreature => creature && t.legendary && o.controller == you,
            W5cCondCheck::YourAnyOf(subs) => {
                on_field && o.controller == you && subs.iter().any(|s| self.has_subtype(id, s))
            }
            W5cCondCheck::AttackingCreature => creature && attacking(),
            W5cCondCheck::AttackingNontokenCreature => creature && attacking() && !self.is_token(id),
            W5cCondCheck::BlockingCreature => {
                creature
                    && self
                        .combat
                        .as_ref()
                        .is_some_and(|c| c.blocks.iter().any(|b| b.0 == id))
            }
            W5cCondCheck::YourCreatureWithPlusCounter => creature && o.controller == you && o.counters > 0,
            W5cCondCheck::YourPermanent => on_field && o.controller == you,
            W5cCondCheck::TappedPermanent => on_field && o.tapped,
            W5cCondCheck::CreatureSpell => {
                o.zone == Zone::Stack
                    && self
                        .items
                        .iter()
                        .any(|i| i.source == id && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
                    && t.creature
            }
        }
    }

    /// Whether any of `targets` passes `check`, for player `you`.
    pub(super) fn w5ccond_targets(&self, check: W5cCondCheck, you: PlayerId, targets: &[Chosen]) -> bool {
        targets.iter().any(|t| match *t {
            Chosen::Object(x, z) => self.obj(x).zcc == z && self.w5ccond_check(check, you, x),
            Chosen::Player(_) => false,
        })
    }

    /// Lane D's [`W5cCondCost`] for player `p` casting a spell with these targets.
    pub(super) fn w5ccond_cost(&self, p: PlayerId, cond: W5cCondCost, targets: &[Chosen]) -> bool {
        match cond {
            W5cCondCost::Targets(check) => self.w5ccond_targets(check, p, targets),
            W5cCondCost::YouGainedLifeThisTurn => self.life_gained_this_turn[p] > 0,
            W5cCondCost::YouDrewAtLeast(n) => self.draws_this_turn[p] >= n,
            W5cCondCost::OpponentControlsMulticolored => self
                .opponents_permanents(p)
                .any(|x| self.colors_of(x).iter().filter(|&&c| c).count() >= 2),
        }
    }

    /// The lane's [`W5cCondIf`] for player `p`.
    pub(super) fn w5ccond_condition(&self, cond: W5cCondIf, p: PlayerId) -> bool {
        let live = |q: &PlayerId| !self.players[*q].lost;
        match cond {
            W5cCondIf::YouAreMonarch => self.monarch.is_some_and(|(q, _)| q == p),
            W5cCondIf::OpponentIsMonarch => self.monarch.is_some_and(|(q, _)| q != p),
            W5cCondIf::ControlCreatureToughnessAtLeast(n) => {
                self.creatures(p).any(|c| self.toughness(c) >= n)
            }
            W5cCondIf::ControlCreatureTokenWithSubtype(sub) => self
                .creatures(p)
                .any(|c| self.is_token(c) && self.has_subtype(c, sub)),
            W5cCondIf::MoreLifeThanAnOpponent => {
                let mine = self.players[p].life;
                self.opponents(p)
                    .filter(live)
                    .any(|q| self.players[q].life < mine)
            }
            W5cCondIf::OpponentHasMoreLife => {
                let mine = self.players[p].life;
                self.opponents(p)
                    .filter(live)
                    .any(|q| self.players[q].life > mine)
            }
            W5cCondIf::OpponentControlsMoreCreatures => {
                let mine = self.creatures(p).count();
                self.opponents(p)
                    .filter(live)
                    .any(|q| self.creatures(q).count() > mine)
            }
        }
    }

    /// What a "When this enters" trigger of `id` remembers in `StackItem::x` and `::amount` (0 and
    /// 0 unless the card opts in).
    pub(super) fn w5ccond_enters_x(&self, id: ObjId) -> (u8, i32) {
        let e = self.def_of(id).lp_pb.w5c_cond;
        let o = self.obj(id);
        if e.enters_kicked_last_known {
            (o.kicked as u8, o.zcc as i32)
        } else if e.enters_x_last_known {
            (o.x, 0)
        } else {
            (0, 0)
        }
    }

    /// Whether an Aura with [`W5cCondExt::enchanted_stops_nonmana_activations`] is attached to `id`.
    pub(super) fn w5ccond_nonmana_stopped(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.obj(id).zone == Zone::Battlefield
            && self.battlefield.iter().any(|&a| {
                self.obj(a).attached_to == Some((id, zcc))
                    && self.def_of(a).lp_pb.w5c_cond.enchanted_stops_nonmana_activations
                    && !self.lost_abilities(a)
            })
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5ccond_effect(&mut self, item: &StackItem, e: W5cCondEffect) {
        let p = item.controller;
        match e {
            W5cCondEffect::CreateTokensTriggerX(def) => {
                for _ in 0..item.x {
                    self.create_token(p, def);
                }
            }
            W5cCondEffect::DestroyOtherCreaturesKickedAll => {
                let (src, kicked) = (item.source, item.x > 0);
                let entered = |c: ObjId| c == src && self.obj(c).zcc as i32 == item.amount;
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| {
                        !entered(c) && self.types_of(c).creature && (kicked || self.obj(c).controller == p)
                    })
                    .collect();
                for c in all {
                    self.destroy(c);
                }
            }
        }
    }
}
