//! Cards push 4, core lane pay2: payments made as something resolves, mana with a restriction or a
//! rider of its own, mana that stays in a color chosen then, and morph costs with {X}.
//!
//! Built on lane mana's pool (game/w4c_mana.rs), whose [`W4cManaUse`] and [`W4cManaRider`] carry this
//! lane's restrictions and riders, on morph's special action, and on the counts of game/w3c_a.rs.
//!
//! Every question is `LpPbWhy::W4cPay2Pick` ([`W4cPay2Ask`]). Every hook is behind
//! [`W4cPay2State::on`], which only this lane's cards set ([`W4cPay2Ext::card`]).

use super::*;
use crate::effect::{LpPcEffect, W4cManaCount, W4cManaRider, W4cManaUse};

/// What a card of this lane has besides its triggers and effects (`ManaExt::w4c_pay2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cPay2Ext {
    /// Set on every card that uses a piece of this lane: turns the hooks on.
    pub card: bool,
    /// "Artifacts you control have '{T}: Add one mana of any color. Spend this mana only to cast an
    /// instant or sorcery spell.'" (Galazeth Prismari)
    pub artifacts_make_spell_mana: bool,
    /// "You don't lose unspent red mana as steps and phases end." (Leyline Tyrant)
    pub keeps_red_mana: bool,
    /// A morph cost that isn't mana. `CardDef::morph` is then {0}, only to say it has morph.
    pub morph: Option<W4cPay2Morph>,
    /// "As this Aura is turned face up, you may attach it to a creature." (Gift of Doom)
    pub attaches_turned_up: bool,
    /// "As this artifact enters, pay any amount of life." (Phyrexian Processor)
    pub pays_life_entering: bool,
}

/// Morph costs that aren't mana (CR 702.37e).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Morph {
    /// "Return two Islands you control to their owner's hand" (Fathom Seer)
    ReturnTwoIslands,
    /// "Sacrifice another creature" (Gift of Doom)
    SacrificeAnotherCreature,
}

impl W4cPay2Morph {
    fn count(self) -> usize {
        match self {
            W4cPay2Morph::ReturnTwoIslands => 2,
            W4cPay2Morph::SacrificeAnotherCreature => 1,
        }
    }
}

/// The unusual parts of an activated ability's cost (`Activated::w4c_pay2`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cPay2Cost {
    /// "Roll a d[n]": the result becomes the ability's X (Clay Golem).
    pub roll: u8,
    /// "{X}: ... X is the mana value of [the exiled card]" (Soul Foundry).
    pub x_is_exiled_mana_value: bool,
    /// "Put a creature card exiled with [this] into its owner's graveyard" (Shelob, Dread Weaver):
    /// one `ActivateWith` for each.
    pub exiled_creature_to_graveyard: bool,
}

impl W4cPay2Cost {
    /// Whether this lane works out the ways to activate it ([`Game::w4c_pay2_offers`]).
    pub(super) fn asks(&self) -> bool {
        self.x_is_exiled_mana_value || self.exiled_creature_to_graveyard
    }
}

/// What this lane's restricted mana may pay for (`W4cManaUse::W4cPay2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Use {
    /// "only to cast a spell from your graveyard" (Lord of the Forsaken)
    SpellsFromYourGraveyard,
    /// "only to cast a noncreature spell" (Narset of the Ancient Way)
    NoncreatureSpells,
    /// "only on costs that contain {X}": spells and activated abilities with {X} in their cost, and
    /// morph costs with it (Elementalist's Palette).
    CostsWithX,
}

/// This lane's effects ([`Effect::LaneW4cPay2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Effect {
    /// "Add `n` mana of any one color" or "Add {U}, {R}, or {W}": the color is chosen as it
    /// resolves. `kept`: "Until end of turn, you don't lose this mana as steps and phases end."
    AddOneColor {
        of: [bool; 5],
        n: W4cManaCount,
        kept: bool,
        use_: Option<W4cManaUse>,
    },
    /// "Whenever this creature or equipped creature attacks, add an amount of [mana] equal to its
    /// power", kept until end of turn. `equipped`: the trigger is the equipped creature's, and the
    /// card has `W4cActcost2Ext::equipped_attacks`.
    AddKeptAttackersPower { mana: ManaSource, equipped: bool },
    /// "you may pay {X}. If you do, create X [tokens]. X can't be greater than the amount of life you
    /// lost this turn." (Mortarion, Daemon Primarch)
    MayPayXTokensLifeLost { def: usize },
    /// "you may discard a card", for `ReflexiveIfNonlandDiscarded`.
    MayDiscardNoted,
    /// "When you discard a nonland card this way": trigger `n` of the source, with the card's mana
    /// value as its amount (a reflexive trigger, CR 603.12).
    ReflexiveIfNonlandDiscarded(u8),
    /// "you may pay any amount of [this color of mana]. When you do": trigger `trigger` of the source,
    /// with the number paid as its amount (Leyline Tyrant). `color`: WUBRG.
    MayPayAnyAmount { color: u8, trigger: u8 },
    /// "Counter target spell. At the beginning of your next first main phase, add X mana in any
    /// combination of colors, where X is that spell's mana value." (Plasm Capture)
    CounterAddAtNextFirstMain(u8),
    /// "you may sacrifice another nonland permanent. If you do, [the rest]", its mana value the
    /// amount (Shadow, Mysterious Assassin)
    MaySacrificeNonland,
    /// The amount is the life you gained this turn, for `MayPayLifeAmount` (Tivash).
    AmountIsLifeGained,
    /// "Create an X/X [token], where X is the life paid as this entered." (Phyrexian Processor)
    TokenXxLifePaid { def: usize },
    /// "you may exile a creature card from your hand" (Soul Foundry)
    MayImprintCreature,
    /// "Create a token that's a copy of the exiled card" (Soul Foundry)
    TokenCopyOfExiled,
    /// "Cumulative upkeep: Put two cards from a single graveyard on the bottom of their owner's
    /// library." (Jötun Grunt)
    CumulativeUpkeepGraveyards,
    /// One payment of it.
    TwoFromOneGraveyardToBottom,
    /// "you may exile that spell instead of putting it into its owner's graveyard as it resolves":
    /// the trigger's spell (Forger's Foundry). Asked as the spell resolves.
    SpellMayBeExiled,
    /// "exile it": the trigger's card, if it's still in the graveyard it went to (Shelob).
    ExileTheDead,
    /// The exiled card in this slot onto the battlefield tapped under your control (Shelob).
    ExiledOntoBattlefieldTapped(u8),
    /// "You may exile a Human you control and an artifact you control. If you do, [the rest]"
    /// (Fugitive of the Judoon)
    MayExileHumanAndArtifact,
}

/// What `LpPbWhy::W4cPay2Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay2Ask {
    /// The color of the mana being added: `Mode(0..=4)`, WUBRG.
    Color,
    /// How much to pay for {X}, or for "any amount of {R}": `Amount(x)`; 0 is not paying.
    PayX,
    /// How much life to pay as it enters: `Amount(n)`.
    PayLife,
    /// Which permanent to sacrifice: `Pick`, or `No`.
    Sacrifice,
    /// Which creature card of your hand to exile: `Pick`, or `No`.
    Imprint,
    /// The next card of a pair from one graveyard, for the bottom of its owner's library: `Pick`.
    GraveyardPair,
    /// The next permanent that pays the morph cost: `Pick`.
    MorphCost,
    /// The creature to attach it to as it's turned face up: `Pick`, or `No`.
    Attach,
    /// Whether the resolving spell is exiled instead of going to the graveyard: `Yes`, `No`.
    ExileSpell,
    /// The Human, then the artifact to exile: `Pick`; `No` instead of the first.
    ExilePair,
}

/// What the answer is for.
#[derive(Clone, Copy, Debug)]
enum Waiting {
    Color {
        of: [bool; 5],
        n: usize,
        kept: bool,
        use_: Option<W4cManaUse>,
        source: ObjId,
    },
    Tokens {
        max: u8,
        def: usize,
    },
    Reflexive {
        color: u8,
        trigger: u8,
        source: ObjId,
    },
    PayLife {
        source: ObjId,
    },
    Sacrifice {
        source: ObjId,
    },
    Imprint {
        source: ObjId,
    },
    Pair {
        first: Option<ObjId>,
    },
    Morph {
        id: ObjId,
        first: Option<ObjId>,
    },
    Attach {
        aura: ObjId,
    },
    ExileSpell {
        card: ObjId,
        flashback: bool,
        from: (ObjId, u32),
    },
    ExilePair {
        human: Option<ObjId>,
    },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cPay2State {
    /// A card of this lane is in the game (never cleared).
    pub on: bool,
    /// One of them is a Galazeth Prismari.
    pub artifacts: bool,
    /// One of them is a Leyline Tyrant.
    pub red: bool,
    waiting: Option<Waiting>,
    /// The question was asked outside a resolution: who gets priority after it.
    then: Option<PlayerId>,
    /// Mana for a player's next first main phase (Plasm Capture).
    first_main: Vec<(PlayerId, u32)>,
    /// For the ability whose cost is being paid: its X, its `extra`.
    stamp: (Option<u8>, Option<ObjId>),
    /// Permanents (with their zone-change counts) with a choice due before anyone gets priority: as
    /// they entered, as they were turned face up.
    entered: Vec<(ObjId, u32)>,
    turned_up: Vec<(ObjId, u32)>,
    /// The life paid as each entered.
    life_paid: Vec<(ObjId, u32, i32)>,
    /// Spells on the stack that may be exiled as they resolve: (spell, its zone-change count, the
    /// permanent it's then exiled with, that one's).
    may_exile: Vec<(ObjId, u32, ObjId, u32)>,
}

/// `Action::Activate(artifact, W4C_PAY2_ARTIFACT_MANA)`: Galazeth Prismari's granted mana ability.
pub const W4C_PAY2_ARTIFACT_MANA: usize = 211;

impl Game {
    /// Turns the hooks on for a card of this lane (`Game::note_def_gates`).
    pub(super) fn w4c_pay2_note_def(&mut self, def: usize) {
        let x = self.defs[def].mana_ext.w4c_pay2;
        if x.card {
            self.w4c_pay2.on = true;
            self.w4c_pay2.artifacts |= x.artifacts_make_spell_mana;
            self.w4c_pay2.red |= x.keeps_red_mana;
            self.w4cmana.on = true; // its mana lies in that lane's pool
        }
    }

    // ---- restrictions and riders ----

    /// Whether `p`'s mana with this restriction may pay for `spell` (CR 106.6).
    pub(super) fn w4c_pay2_may_pay(&self, p: PlayerId, use_: W4cPay2Use, spell: PayFor) -> bool {
        if use_ == W4cPay2Use::CostsWithX {
            return self.w4c_pay2_cost_has_x(spell);
        }
        let (PayFor::Spell(c) | PayFor::OmenSpell(c)) = spell else {
            return false;
        };
        match use_ {
            W4cPay2Use::SpellsFromYourGraveyard => {
                let o = self.obj(c);
                o.owner == p && (o.zone == Zone::Graveyard || (o.zone == Zone::Stack && o.graveyard_origin))
            }
            // An Omen, Adventure or Room half is never a creature spell.
            W4cPay2Use::NoncreatureSpells => {
                matches!(spell, PayFor::OmenSpell(_)) || !self.types_of(c).creature
            }
            W4cPay2Use::CostsWithX => false, // above
        }
    }

    /// Whether the cost being paid contains {X}. A spell's is its mana cost (which of its costs is
    /// paid isn't known here): one that also has an alternative cost without {X} doesn't count.
    fn w4c_pay2_cost_has_x(&self, spell: PayFor) -> bool {
        match spell {
            PayFor::Spell(c) => {
                let d = self.def_of(c);
                d.cost.x > 0 && d.alt_cost.is_none_or(|(a, _)| a.x > 0) && d.morph.is_none()
            }
            PayFor::OmenSpell(c) => self.def_of(c).omen.as_ref().is_some_and(|o| o.cost.x > 0),
            PayFor::Ability(s) if self.obj(s).face_down => {
                self.defs[self.obj(s).def].morph.is_some_and(|m| m.x > 0)
            }
            PayFor::Ability(s) => match self.w4cmana_paying_ability() {
                Some((id, n)) if id == s => self.activated_of(id, n).mana.x > 0,
                _ => false,
            },
            PayFor::Other => false,
        }
    }

    /// The mana value of the spell `c`, X included (CR 202.3e).
    pub(super) fn w4c_pay2_spell_mv(&self, c: ObjId) -> u32 {
        let cost = self.stack_mana_cost(c);
        cost.mana_value() + u32::from(cost.x) * u32::from(self.obj(c).x)
    }

    /// "If this mana is spent to cast a creature spell, that creature enters with an additional +1/+1
    /// counter on it": one mana was, on `c`.
    pub(super) fn w4c_pay2_counter_rider(&mut self, c: ObjId) {
        let zcc = self.obj(c).zcc + 1; // the permanent it becomes
        self.spell_enters_with_counters.push((c, zcc, 1));
    }

    // ---- red mana that stays, mana in your next first main phase ----

    /// As a step or phase ends: takes out the red mana of each player with a Leyline Tyrant (it isn't
    /// lost, whatever would happen to mana that is); `Game::enter` puts it back.
    pub(super) fn w4c_pay2_take_red(&mut self) -> (Vec<(PlayerId, ManaSource)>, Vec<w4c_mana::W4cManaUnit>) {
        let red = |m: &ManaSource| *m == ManaSource::of(&[crate::Color::Red]);
        let keeps: Vec<bool> = (0..self.n_players())
            .map(|q| {
                self.permanents(q)
                    .any(|x| self.def_of(x).mana_ext.w4c_pay2.keeps_red_mana && !self.lost_abilities(x))
            })
            .collect();
        let mut out = (Vec::new(), Vec::new());
        for (q, _) in keeps.iter().enumerate().filter(|(_, &k)| k) {
            self.players[q].pool.retain(|m| {
                if red(m) {
                    out.0.push((q, *m));
                }
                !red(m)
            });
        }
        self.w4cmana.pool.retain(|u| {
            let kept = keeps[u.player] && red(&u.mana);
            if kept {
                out.1.push(*u);
            }
            !kept
        });
        out
    }

    /// `a`'s first main phase begins (Plasm Capture). "In any combination of colors": each mana's color
    /// is settled as it's spent, as with other mana of any color.
    pub(super) fn w4c_pay2_first_main(&mut self, a: PlayerId) {
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.w4c_pay2.first_main)
            .into_iter()
            .partition(|e| e.0 == a);
        self.w4c_pay2.first_main = later;
        for (p, n) in now {
            let any = ManaSource::of(&crate::Color::ALL);
            self.players[p].pool.extend(std::iter::repeat_n(any, n as usize));
        }
    }

    // ---- choices before anyone gets priority ----

    /// `id` entered the battlefield.
    pub(super) fn w4c_pay2_entered(&mut self, id: ObjId) {
        if self.def_of(id).mana_ext.w4c_pay2.pays_life_entering {
            let zcc = self.obj(id).zcc;
            self.w4c_pay2.entered.push((id, zcc));
        }
    }

    /// `id` was turned face up.
    pub(super) fn w4c_pay2_note_turned_up(&mut self, id: ObjId) {
        if self.def_of(id).mana_ext.w4c_pay2.attaches_turned_up {
            let zcc = self.obj(id).zcc;
            self.w4c_pay2.turned_up.push((id, zcc));
        }
    }

    /// Before `p` gets priority, and before state-based actions: the "as this enters" and "as this is
    /// turned face up" choices due. True if one was asked.
    pub(super) fn w4c_pay2_before_priority(&mut self, p: PlayerId) -> bool {
        if self.is_over() {
            return false;
        }
        while let Some((source, zcc)) = self.w4c_pay2.entered.pop() {
            let o = self.obj(source);
            if o.zone == Zone::Battlefield && o.zcc == zcc && self.players[o.controller].life > 0 {
                let q = o.controller;
                self.w4c_pay2.then = Some(p);
                self.w4c_pay2_ask(q, source, W4cPay2Ask::PayLife, Waiting::PayLife { source });
                return true;
            }
        }
        while let Some((aura, zcc)) = self.w4c_pay2.turned_up.pop() {
            let o = self.obj(aura);
            if o.zone == Zone::Battlefield && o.zcc == zcc && !self.w4c_pay2_hosts(aura).is_empty() {
                let q = o.controller;
                self.w4c_pay2.then = Some(p);
                self.w4c_pay2_ask(q, aura, W4cPay2Ask::Attach, Waiting::Attach { aura });
                return true;
            }
        }
        false
    }

    /// The creatures `aura` could be attached to.
    fn w4c_pay2_hosts(&self, aura: ObjId) -> Vec<ObjId> {
        let p = self.obj(aura).controller;
        let field = self.battlefield.iter().copied();
        field
            .filter(|&x| self.types_of(x).creature && self.could_enchant(aura, x, p))
            .collect()
    }

    /// Whether this lane's question was asked outside a resolution.
    pub(super) fn w4c_pay2_outside(&self) -> bool {
        self.w4c_pay2.then.is_some()
    }

    // ---- activated abilities' costs ----

    /// The cards exiled with `source` (zone-change count `zcc`) that are still there, oldest first.
    fn w4c_pay2_exiled_with(&self, source: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|e| {
                let c = self.obj(e.2);
                e.0 == source && e.1 == zcc && c.zone == Zone::Exile && c.zcc == e.3
            })
            .map(|e| e.2)
            .collect()
    }

    /// Every card that's exiled with something, for `Filter::w4c_pay2_exiled_mv_x`.
    pub(super) fn w4c_pay2_exiled_cards(&self) -> impl Iterator<Item = ObjId> + '_ {
        self.exiled_with
            .iter()
            .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
    }

    /// Whether `x` is exiled with `item`'s source and has mana value X.
    pub(super) fn w4c_pay2_exiled_ok(&self, item: &StackItem, x: ObjId) -> bool {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        self.def_of(x).cost.mana_value() == u32::from(item.x)
            && self.w4c_pay2_exiled_with(item.source, zcc).contains(&x)
    }

    /// The ways to activate an ability with a cost of this lane that [`W4cPay2Cost::asks`].
    pub(super) fn w4c_pay2_offers(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        let a = self.activated_of(id, n);
        let exiled = self.w4c_pay2_exiled_with(id, self.obj(id).zcc);
        let payable = |x: u8| {
            let (cost, exclude, source, life) = self.activation_bill(p, id, a, None, x, None);
            self.players[p].life >= life && self.can_pay_for(p, &cost, exclude, PayFor::Ability(source))
        };
        if a.w4c_pay2.x_is_exiled_mana_value {
            // With no card exiled there's nothing to copy and no X to pay.
            let Some(&c) = exiled.last() else {
                return Vec::new();
            };
            let x = self.def_of(c).cost.mana_value().min(255) as u8;
            let way = Action::ActivateX {
                id,
                n,
                victim: None,
                x,
            };
            return if payable(x) { vec![way] } else { Vec::new() };
        }
        if !payable(0) {
            return Vec::new();
        }
        exiled
            .into_iter()
            .filter(|&c| self.def_of(c).types.creature)
            .map(|c| Action::ActivateWith(id, n, c))
            .collect()
    }

    /// Pays this lane's parts of the cost.
    pub(super) fn w4c_pay2_pay(&mut self, p: PlayerId, id: ObjId, a: &Activated, victim: Option<ObjId>) {
        let c = a.w4c_pay2;
        self.w4c_pay2.stamp = (None, None);
        if c.roll > 0 {
            let r = if self.w3cg.on {
                self.w3cg_roll(p, 1, c.roll.into()).first().copied().unwrap_or(0)
            // game/w3c_g.rs
            } else {
                self.roll_die(c.roll.into())
            };
            self.w4c_pay2.stamp.0 = Some(r.min(255) as u8);
        }
        if c.x_is_exiled_mana_value {
            self.w4c_pay2.stamp.1 = self.w4c_pay2_exiled_with(id, self.obj(id).zcc).last().copied();
        }
        if c.exiled_creature_to_graveyard {
            if let Some(v) = victim.filter(|&v| self.obj(v).zone == Zone::Exile) {
                self.move_to(v, Zone::Graveyard);
            }
        }
    }

    /// An ability goes on the stack: what paying its cost settled.
    pub(super) fn w4c_pay2_pushed(&mut self, item: &mut StackItem) {
        if matches!(item.kind, StackKind::Activated(_)) {
            let (x, extra) = std::mem::take(&mut self.w4c_pay2.stamp);
            item.x = x.unwrap_or(item.x);
            item.extra = extra.or(item.extra);
        }
    }

    // ---- Forger's Foundry ----

    /// The instant or sorcery `card` has resolved and would leave the stack: asks whether it's exiled
    /// instead, if that's on offer.
    pub(super) fn w4c_pay2_asks_exile(&mut self, card: ObjId, p: PlayerId, flashback: bool) -> bool {
        let zcc = self.obj(card).zcc;
        let marks = std::mem::take(&mut self.w4c_pay2.may_exile);
        let mine = marks.iter().rev().find(|e| (e.0, e.1) == (card, zcc)).copied();
        self.w4c_pay2.may_exile = marks.into_iter().filter(|e| e.0 != card).collect();
        let Some((_, _, source, szcc)) = mine else {
            return false;
        };
        self.w4c_pay2.then = Some(self.active);
        let waiting = Waiting::ExileSpell {
            card,
            flashback,
            from: (source, szcc),
        };
        self.w4c_pay2_ask(p, card, W4cPay2Ask::ExileSpell, waiting);
        true
    }

    // ---- Galazeth Prismari ----

    fn w4c_pay2_artifact_has_mana(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield
            && self.types_of(id).artifact
            && !self.lost_abilities(id)
            && self.permanents(o.controller).any(|x| {
                self.def_of(x).mana_ext.w4c_pay2.artifacts_make_spell_mana && !self.lost_abilities(x)
            })
    }

    /// The `W4C_PAY2_ARTIFACT_MANA` abilities `p` may activate now.
    pub(super) fn w4c_pay2_artifact_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.w4c_pay2.artifacts {
            return;
        }
        v.extend(
            self.permanents(p)
                .filter(|&x| {
                    self.w4c_pay2_artifact_has_mana(x) && self.can_tap(x) && !self.activation_stopped(x)
                })
                .map(|x| Action::Activate(x, W4C_PAY2_ARTIFACT_MANA)),
        );
    }

    /// Whether `Activate(id, n)` is the granted ability.
    pub(super) fn w4c_pay2_is_artifact_mana(&self, id: ObjId, n: usize) -> bool {
        n == W4C_PAY2_ARTIFACT_MANA && self.w4c_pay2.artifacts && self.w4c_pay2_artifact_has_mana(id)
    }

    /// Activates it (a mana ability: no stack, CR 605.3a).
    pub(super) fn w4c_pay2_tap_artifact(&mut self, p: PlayerId, id: ObjId) {
        self.passes = 0;
        let n = self.w4cmana_times(p, id, 1); // Mana Reflection
        let unit = w4c_mana::W4cManaUnit {
            player: p,
            mana: ManaSource::of(&crate::Color::ALL),
            use_: Some(W4cManaUse::InstantSorceryOrSubtypeSpells(&[])),
            rider: None,
            source: id,
        };
        self.become_tapped(id);
        self.w4cmana.pool.extend(std::iter::repeat_n(unit, n));
        if self.types_of(id).land {
            // An artifact land: what happens when a land is tapped for mana.
            if self.w4cmana.auras {
                self.w4cmana_tap_extras(p, id, &mut Vec::new());
            }
            self.land_tapped_for_mana(p, id);
        }
        self.fire_source(id, When::TappedForMana);
        self.fire_opponent_taps_artifact_for_mana(id);
        self.give_priority(p);
    }

    // ---- morph ----

    /// A land card with morph or disguise in hand may be cast face down for {3} (CR 702.37c), a
    /// creature spell with no mana cost of its own.
    pub(super) fn w4c_pay2_land_morph(&self, p: PlayerId, c: ObjId, timing: bool, v: &mut Vec<Action>) {
        let d = self.def_of(c);
        let mode = CastMode {
            alt: true,
            ..CastMode::default()
        };
        if self.obj(c).zone == Zone::Hand
            && d.types.land
            && d.morph.is_some()
            && (timing || self.flash_all(p))
            && !self.cant_cast_now(p)
            && !self.lppd_cant_cast_creatures(p)
            && self.mode_affordable(p, c, mode)
        {
            v.push(Action::CastAlternative(c));
        }
    }

    /// The action number of `id`'s morph cost with {X}. `ActivateX { n: 0 }` is the mana cost of what
    /// lane facedown manifested.
    fn w4c_pay2_morph_n(&self, id: ObjId) -> usize {
        usize::from(self.w4cfd_turns_up(id))
    }

    /// Face-down permanents with {X} in their morph cost (Bane of the Living): one action for each X
    /// that can be paid (CR 702.37f).
    pub(super) fn w4c_pay2_turn_up_options(&self, p: PlayerId, v: &mut Vec<Action>) {
        for id in self.permanents(p) {
            let o = self.obj(id);
            if let Some(cost) = self.w4c_pay2_morph_cost(id) {
                let payers = self.w4c_pay2_morph_payers(id, cost, None);
                if payers.len() >= cost.count() && !self.lppa.forests.contains(&id) {
                    v.push(Action::Activate(id, 0));
                }
                continue;
            }
            let Some(cost) = self.defs[o.def].morph else {
                continue;
            };
            if !o.face_down || cost.x == 0 || self.lppa.forests.contains(&id) {
                continue;
            }
            let n = self.w4c_pay2_morph_n(id);
            v.extend(
                (0..=self.cast_x_max(p))
                    .take_while(|&x| self.can_pay_for(p, &cost.with_x(x), None, PayFor::Ability(id)))
                    .map(|x| Action::ActivateX {
                        id,
                        n,
                        victim: None,
                        x,
                    }),
            );
        }
    }

    /// Whether `ActivateX { id, n }` pays a morph cost with {X}.
    pub(super) fn w4c_pay2_turns_up(&self, id: ObjId, n: usize) -> bool {
        let o = self.obj(id);
        self.w4c_pay2.on
            && o.face_down
            && self.defs[o.def].morph.is_some_and(|c| c.x > 0)
            && n == self.w4c_pay2_morph_n(id)
    }

    /// The special action: pays the morph cost with this X and turns `id` face up. Its own "when this
    /// creature is turned face up" abilities know X (CR 107.3k).
    pub(super) fn w4c_pay2_turn_up(&mut self, p: PlayerId, id: ObjId, x: u8) {
        let cost = self.defs[self.obj(id).def].morph.expect("a morph cost").with_x(x);
        self.pay_mana_for(p, &cost, None, PayFor::Ability(id));
        self.w4c_pay2_flip(p, id, x);
    }

    /// Face-down `id`'s morph cost, if it isn't mana.
    pub(super) fn w4c_pay2_morph_cost(&self, id: ObjId) -> Option<W4cPay2Morph> {
        if !self.w4c_pay2.on || !self.obj(id).face_down {
            return None;
        }
        self.defs[self.obj(id).def].mana_ext.w4c_pay2.morph
    }

    /// What can still pay `cost` for `id`, with `first` already picked.
    fn w4c_pay2_morph_payers(&self, id: ObjId, cost: W4cPay2Morph, first: Option<ObjId>) -> Vec<ObjId> {
        self.permanents(self.obj(id).controller)
            .filter(|&x| x != id && Some(x) != first)
            .filter(|&x| match cost {
                W4cPay2Morph::ReturnTwoIslands => self.has_subtype(x, "Island"),
                W4cPay2Morph::SacrificeAnotherCreature => {
                    self.types_of(x).creature && !self.cant_be_sacrificed(x)
                }
            })
            .collect()
    }

    /// The special action with a morph cost that isn't mana: its payment is picked first.
    pub(super) fn w4c_pay2_begin_turn_up(&mut self, p: PlayerId, id: ObjId) {
        self.w4c_pay2.then = Some(p);
        let waiting = Waiting::Morph { id, first: None };
        self.w4c_pay2_ask(p, id, W4cPay2Ask::MorphCost, waiting);
    }

    fn w4c_pay2_morph_picked(&mut self, p: PlayerId, id: ObjId, first: Option<ObjId>, x: ObjId) {
        let Some(cost) = self.w4c_pay2_morph_cost(id) else {
            return self.give_priority(p);
        };
        if cost.count() > 1 && first.is_none() {
            self.w4c_pay2.then = Some(p);
            let waiting = Waiting::Morph { id, first: Some(x) };
            return self.w4c_pay2_ask(p, id, W4cPay2Ask::MorphCost, waiting);
        }
        for y in first.into_iter().chain([x]) {
            match cost {
                W4cPay2Morph::ReturnTwoIslands => self.move_to(y, Zone::Hand),
                W4cPay2Morph::SacrificeAnotherCreature => {
                    self.move_to(y, Zone::Graveyard);
                    self.sacrificed(y, p);
                }
            }
        }
        self.w4c_pay2_flip(p, id, 0);
    }

    /// Turns `id` face up, its morph cost paid.
    fn w4c_pay2_flip(&mut self, p: PlayerId, id: ObjId, x: u8) {
        self.obj_mut(id).face_down = false;
        self.resync_static_source(id);
        if self.w4cfd.on {
            self.w4cfd_turning_up(id, true); // megamorph
        }
        let before = self.triggered.len();
        self.turned_face_up(id);
        for t in &mut self.triggered[before..] {
            t.x = x;
        }
        if self.w4cfd.on {
            self.w4cfd_turned_up(id, p);
        }
        self.passes = 0;
        self.give_priority(p);
    }

    // ---- effects ----

    fn w4c_pay2_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cPay2Ask, waiting: Waiting) {
        self.w4c_pay2.waiting = Some(waiting);
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cPay2Pick(ask),
            },
        );
    }

    /// "If you do" wasn't done: the rest of the ability is skipped.
    fn w4c_pay2_skip_rest(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    pub(super) fn w4c_pay2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cPay2Effect) {
        let (p, source) = (item.controller, item.source);
        let source_zcc = item.source_zcc.unwrap_or(self.obj(source).zcc);
        match e {
            W4cPay2Effect::AddOneColor { of, n, kept, use_ } => {
                let n = self.w4cmana_count(item, n);
                if n > 0 {
                    let waiting = Waiting::Color {
                        of,
                        n,
                        kept,
                        use_,
                        source,
                    };
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::Color, waiting);
                }
            }
            W4cPay2Effect::AddKeptAttackersPower { mana, equipped } => {
                let attacker = if equipped {
                    self.w4ca2_bearer(source)
                } else {
                    let left = item.source_zcc.filter(|&z| z != self.obj(source).zcc);
                    Some((source, left.unwrap_or(self.obj(source).zcc)))
                };
                if let Some((c, zcc)) = attacker {
                    let o = self.obj(c);
                    let power = if o.zone == Zone::Battlefield && o.zcc == zcc {
                        self.power(c)
                    } else {
                        o.last_power // as it last existed there (CR 608.2h)
                    };
                    self.w4cmana_add_kept(p, mana, power.max(0) as u32);
                }
            }
            W4cPay2Effect::MayPayXTokensLifeLost { def } => {
                let max = self.life_lost_now(p).clamp(0, 60) as u8;
                if max > 0 && self.can_pay(p, &generic(1), None) {
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::PayX, Waiting::Tokens { max, def });
                }
            }
            W4cPay2Effect::MayDiscardNoted => {
                self.t8.last_discarded = None;
                if !self.players[p].hand.is_empty() {
                    let d = Decision::Discard {
                        left: 1,
                        optional: true,
                        then_draw: 0,
                    };
                    self.ask(p, d);
                }
            }
            W4cPay2Effect::ReflexiveIfNonlandDiscarded(n) => {
                let Some(c) = self.t8.last_discarded.take() else {
                    return;
                };
                if self.obj(c).owner == p && !self.def_of(c).types.land {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n as usize),
                        amount: self.def_of(c).cost.mana_value() as i32,
                        ..Game::casting(source, p)
                    });
                }
            }
            W4cPay2Effect::MayPayAnyAmount { color, trigger } => {
                if self.can_pay(p, &colored(color, 1), None) {
                    let waiting = Waiting::Reflexive {
                        color,
                        trigger,
                        source,
                    };
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::PayX, waiting);
                }
            }
            W4cPay2Effect::CounterAddAtNextFirstMain(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    // Even if the spell can't be countered.
                    let n = self.w4c_pay2_spell_mv(c);
                    self.w4c_pay2.first_main.push((p, n));
                }
                self.run_effect(item, legal, Effect::Counter(slot));
            }
            W4cPay2Effect::MaySacrificeNonland => {
                if self.w4c_pay2_sacrifices(p, source).is_empty() {
                    self.w4c_pay2_skip_rest();
                } else {
                    let waiting = Waiting::Sacrifice { source };
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::Sacrifice, waiting);
                }
            }
            W4cPay2Effect::AmountIsLifeGained => {
                let n = self.life_gained_this_turn[p].max(0);
                if let Some(r) = self.resolving.as_mut() {
                    r.item.amount = n;
                }
            }
            W4cPay2Effect::TokenXxLifePaid { def } => {
                let paid = self.w4c_pay2.life_paid.iter().rev();
                let n = paid
                    .filter(|e| (e.0, e.1) == (source, source_zcc))
                    .map(|e| e.2)
                    .next()
                    .unwrap_or(0);
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).copy_base_pt = Some((n, n));
                }
            }
            W4cPay2Effect::MayImprintCreature => {
                let o = self.obj(source);
                if o.zone == Zone::Battlefield && o.zcc == source_zcc && !self.w4c_pay2_imprints(p).is_empty()
                {
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::Imprint, Waiting::Imprint { source });
                }
            }
            W4cPay2Effect::TokenCopyOfExiled => {
                let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Exile) else {
                    return;
                };
                let def = self.obj(c).def;
                self.last_created.clear();
                for _ in 0..self.token_doubling(p) {
                    let id = self.add_card(p, def, Zone::Hand);
                    self.obj_mut(id).copy_token = true;
                    self.move_to(id, Zone::Battlefield);
                    self.last_created.push(id);
                }
            }
            W4cPay2Effect::CumulativeUpkeepGraveyards => {
                let o = self.obj(source);
                if o.zone != Zone::Battlefield || o.zcc != source_zcc {
                    return;
                }
                self.obj_mut(source).kind_counters += 1; // an age counter
                self.counters_placed(p, 1);
                let age = self.obj(source).kind_counters.max(0) as usize;
                let pairs: usize = self.seats().map(|q| self.players[q].graveyard.len() / 2).sum();
                let sacrifice = Effect::LaneLpPc(LpPcEffect::SacrificeSelf);
                let Some(r) = self.resolving.as_mut() else {
                    return;
                };
                if pairs < age {
                    r.remaining.push_front(sacrifice); // it can't all be paid (CR 118.3)
                    return;
                }
                for _ in 0..age {
                    let one = Effect::LaneW4cPay2(W4cPay2Effect::TwoFromOneGraveyardToBottom);
                    r.remaining.push_front(one);
                }
                self.lppc.on_no = Some(sacrifice);
                self.ask(p, Decision::May);
            }
            W4cPay2Effect::TwoFromOneGraveyardToBottom => {
                if !self.w4c_pay2_pair_options(None).is_empty() {
                    let waiting = Waiting::Pair { first: None };
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::GraveyardPair, waiting);
                }
            }
            W4cPay2Effect::SpellMayBeExiled => {
                if let Some(c) = item.extra.filter(|&c| self.obj(c).zone == Zone::Stack) {
                    let zcc = self.obj(c).zcc;
                    self.w4c_pay2.may_exile.push((c, zcc, source, source_zcc));
                }
            }
            W4cPay2Effect::ExileTheDead => {
                let Some(c) = item.extra else { return };
                if self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        let zcc = self.obj(c).zcc;
                        self.exiled_with.push((source, source_zcc, c, zcc));
                    }
                }
            }
            W4cPay2Effect::ExiledOntoBattlefieldTapped(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                    }
                }
            }
            W4cPay2Effect::MayExileHumanAndArtifact => {
                if self.w4c_pay2_exile_pair(p, None).is_empty() {
                    self.w4c_pay2_skip_rest();
                } else {
                    let waiting = Waiting::ExilePair { human: None };
                    self.w4c_pay2_ask(p, source, W4cPay2Ask::ExilePair, waiting);
                }
            }
        }
    }

    /// The nonland permanents other than `source` that `p` could sacrifice.
    fn w4c_pay2_sacrifices(&self, p: PlayerId, source: ObjId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != source && !self.types_of(x).land && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The creature cards in `p`'s hand.
    fn w4c_pay2_imprints(&self, p: PlayerId) -> Vec<ObjId> {
        let hand = self.players[p].hand.iter().copied();
        hand.filter(|&c| self.def_of(c).types.creature).collect()
    }

    /// The next card of a pair from one graveyard.
    fn w4c_pay2_pair_options(&self, first: Option<ObjId>) -> Vec<ObjId> {
        self.seats()
            .map(|q| &self.players[q].graveyard)
            .filter(|g| first.map_or(g.len() > 1, |f| g.contains(&f)))
            .flat_map(|g| g.iter().copied())
            .filter(|&c| Some(c) != first)
            .collect()
    }

    /// The Humans `p` could exile together with another permanent that's an artifact; with the Human
    /// picked, the artifacts.
    fn w4c_pay2_exile_pair(&self, p: PlayerId, human: Option<ObjId>) -> Vec<ObjId> {
        let artifacts = |h: ObjId| {
            self.permanents(p)
                .filter(move |&x| x != h && self.types_of(x).artifact)
        };
        match human {
            Some(h) => artifacts(h).collect(),
            None => self
                .permanents(p)
                .filter(|&h| self.has_subtype(h, "Human") && artifacts(h).next().is_some())
                .collect(),
        }
    }

    /// `LpPbWhy::W4cPay2Pick`'s answers.
    pub(super) fn w4c_pay2_legal(&self, p: PlayerId) -> Vec<Action> {
        match self.w4c_pay2.waiting {
            Some(Waiting::Color { of, .. }) => {
                (0..5u8).filter(|&k| of[k as usize]).map(Action::Mode).collect()
            }
            Some(Waiting::Tokens { max, .. }) => (0..=max)
                .take_while(|&x| x == 0 || self.can_pay(p, &generic(x), None))
                .map(Action::Amount)
                .collect(),
            Some(Waiting::Reflexive { color, .. }) => (0..=u8::MAX)
                .take_while(|&x| x == 0 || self.can_pay(p, &colored(color, x), None))
                .map(Action::Amount)
                .collect(),
            Some(Waiting::PayLife { .. }) => {
                let most = self.players[p].life.clamp(0, 255) as u8;
                (0..=most).map(Action::Amount).collect()
            }
            Some(Waiting::Sacrifice { source }) => or_no(self.w4c_pay2_sacrifices(p, source)),
            Some(Waiting::Imprint { .. }) => or_no(self.w4c_pay2_imprints(p)),
            Some(Waiting::Pair { first }) => picks(self.w4c_pay2_pair_options(first)),
            Some(Waiting::Morph { id, first }) => match self.w4c_pay2_morph_cost(id) {
                Some(cost) => picks(self.w4c_pay2_morph_payers(id, cost, first)),
                None => vec![Action::No],
            },
            Some(Waiting::Attach { aura }) => or_no(self.w4c_pay2_hosts(aura)),
            Some(Waiting::ExileSpell { .. }) => vec![Action::Yes, Action::No],
            Some(Waiting::ExilePair { human: None }) => or_no(self.w4c_pay2_exile_pair(p, None)),
            Some(Waiting::ExilePair { human }) => picks(self.w4c_pay2_exile_pair(p, human)),
            None => vec![Action::No],
        }
    }

    /// The answer to a question asked outside a resolution, then priority for `then`.
    fn w4c_pay2_decide_outside(&mut self, p: PlayerId, then: PlayerId, waiting: Option<Waiting>, a: Action) {
        match (waiting, a) {
            (Some(Waiting::Morph { id, first }), Action::Pick(x)) => {
                return self.w4c_pay2_morph_picked(p, id, first, x);
            }
            (Some(Waiting::PayLife { source }), Action::Amount(n)) => {
                let zcc = self.obj(source).zcc;
                self.w4c_pay2.life_paid.push((source, zcc, n.into()));
                if n > 0 {
                    self.pay_life(p, n.into());
                }
            }
            (Some(Waiting::Attach { aura }), Action::Pick(x)) => {
                let zcc = self.obj(x).zcc;
                self.obj_mut(aura).attached_to = Some((x, zcc));
            }
            (
                Some(Waiting::ExileSpell {
                    card,
                    flashback,
                    from,
                }),
                a,
            ) => {
                if a == Action::Yes {
                    self.move_to(card, Zone::Exile);
                    if self.obj(card).zone == Zone::Exile {
                        let zcc = self.obj(card).zcc;
                        self.exiled_with.push((from.0, from.1, card, zcc));
                    }
                } else if !self.exile_with_dream_counter(card) {
                    self.leave_stack(card, flashback);
                }
                if self.end_turn {
                    return self.end_the_turn();
                }
            }
            _ => {}
        }
        self.give_priority(then);
    }

    pub(super) fn w4c_pay2_decide(&mut self, p: PlayerId, a: Action) {
        let waiting = self.w4c_pay2.waiting.take();
        if let Some(then) = self.w4c_pay2.then.take() {
            return self.w4c_pay2_decide_outside(p, then, waiting, a);
        }
        match (waiting, a) {
            (
                Some(Waiting::Color {
                    n,
                    kept,
                    use_,
                    source,
                    ..
                }),
                Action::Mode(k),
            ) => {
                let mana = ManaSource::of(&[crate::Color::ALL[k as usize]]);
                if kept {
                    self.w4cmana_add_kept(p, mana, n as u32);
                } else if use_.is_some() {
                    let unit = w4c_mana::W4cManaUnit {
                        player: p,
                        mana,
                        use_,
                        rider: None::<W4cManaRider>,
                        source,
                    };
                    self.w4cmana.pool.extend(std::iter::repeat_n(unit, n));
                } else {
                    self.players[p].pool.extend(std::iter::repeat_n(mana, n));
                }
            }
            (Some(Waiting::Tokens { def, .. }), Action::Amount(x)) if x > 0 => {
                self.pay_mana(p, &generic(x), None);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::CreateToken {
                        who: Who::You,
                        def,
                        n: x,
                    });
                }
            }
            (
                Some(Waiting::Reflexive {
                    color,
                    trigger,
                    source,
                }),
                Action::Amount(x),
            ) if x > 0 => {
                self.pay_mana(p, &colored(color, x), None);
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(trigger.into()),
                    amount: x.into(),
                    ..Game::casting(source, p)
                });
            }
            (Some(Waiting::Sacrifice { .. }), Action::Pick(x)) => {
                let n = self.def_of(x).cost.mana_value() as i32;
                self.move_to(x, Zone::Graveyard);
                self.sacrificed(x, p);
                if let Some(r) = self.resolving.as_mut() {
                    r.item.amount = n;
                }
            }
            (Some(Waiting::Sacrifice { .. } | Waiting::ExilePair { human: None }), Action::No) => {
                self.w4c_pay2_skip_rest();
            }
            (Some(Waiting::Imprint { source }), Action::Pick(c)) => {
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let (zcc, card_zcc) = (self.obj(source).zcc, self.obj(c).zcc);
                    self.exiled_with.push((source, zcc, c, card_zcc));
                }
            }
            (Some(Waiting::Pair { first: None }), Action::Pick(c)) => {
                let source = self.resolving.as_ref().map_or(c, |r| r.item.source);
                let waiting = Waiting::Pair { first: Some(c) };
                self.w4c_pay2_ask(p, source, W4cPay2Ask::GraveyardPair, waiting);
            }
            (Some(Waiting::Pair { first: Some(c) }), Action::Pick(d)) => {
                let owner = self.obj(c).owner;
                for x in [c, d] {
                    self.move_to(x, Zone::Library);
                }
                let there = |x: &ObjId| self.obj(*x).zone == Zone::Library;
                let cards: Vec<ObjId> = [c, d].into_iter().filter(there).collect();
                self.bottom_in_order(owner, cards); // their owner arranges them (CR 401.4)
            }
            (Some(Waiting::ExilePair { human: None }), Action::Pick(h)) => {
                let source = self.resolving.as_ref().map_or(h, |r| r.item.source);
                let waiting = Waiting::ExilePair { human: Some(h) };
                self.w4c_pay2_ask(p, source, W4cPay2Ask::ExilePair, waiting);
            }
            (Some(Waiting::ExilePair { human: Some(h) }), Action::Pick(x)) => {
                self.move_to(h, Zone::Exile);
                self.move_to(x, Zone::Exile);
            }
            _ => {}
        }
    }
}

fn picks(from: Vec<ObjId>) -> Vec<Action> {
    from.into_iter().map(Action::Pick).collect()
}

fn or_no(from: Vec<ObjId>) -> Vec<Action> {
    let mut v = picks(from);
    v.push(Action::No);
    v
}

/// `n` mana of the color with this number (WUBRG).
fn colored(color: u8, n: u8) -> ManaCost {
    let mut c = ManaCost::default();
    c.colored[color as usize] = n;
    c
}

fn generic(n: u8) -> ManaCost {
    ManaCost {
        generic: n,
        ..ManaCost::default()
    }
}
