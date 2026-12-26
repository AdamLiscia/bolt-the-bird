//! Push 5 core, round 2, lane oth4: damage prevention and "plus N" damage replacements, a few
//! target checks, and "target creature becomes (un)prepared". Nothing here is read by a card that
//! doesn't opt in ([`W5cOth4Ext`], which sets [`W5cOth4State::on`]), so no existing card or game
//! changes; every choice is the player's, through decisions that already exist.
//!
//! - **Prevention statics** ([`W5cOth4Ext`], read in `Game::deal_damage` with the other prevention
//!   effects, so "damage can't be prevented" stops them): "Prevent all combat damage that would be
//!   dealt to [and dealt by] this creature" (Seraph of the Sword, Fog Bank); "Prevent all damage
//!   that would be dealt to creature tokens you control" (Emmara Tandris); "Prevent all noncombat
//!   damage that would be dealt to you and other permanents you control" (The Wanderer).
//! - **Prevention that reduces or replaces** (after the doublers and "plus N" effects: the affected
//!   player orders replacement effects, CR 616.1, and this order is never worse for them): "If
//!   equipped creature would be dealt damage, prevent that damage and put that many +1/+1 counters
//!   on it" (Panther Habit); "If a source would deal damage to another Dinosaur you control,
//!   prevent all but 1 of that damage" (Temple Altisaur).
//! - **Prevention until end of turn** ([`W5cOth4Effect`]): "prevent all combat damage that would
//!   be dealt to creatures you control this turn" (Loyal Unicorn), "... this turn to Dogs you
//!   control" (Pack Leader); "Prevent all damage that would be dealt by creatures this turn. You
//!   gain life equal to the damage prevented this way." (Chant of Vitu-Ghazi: the life is gained as
//!   the damage is prevented, part of the same effect, not a trigger). Who is protected is checked
//!   as the damage would be dealt (prevention isn't locked in, CR 611.2c covers only characteristic
//!   and control changes). "Damage can't be prevented this turn." (Impractical Joke.)
//!   Order among several prevention effects for one event: a Chant whose caster is the affected
//!   player (the player dealt damage, or the damaged permanent's controller) is applied before this
//!   lane's other prevention, else after it, so the Chant's life goes to the affected player
//!   whenever they could choose that (CR 616.1). Among the engine's other prevention effects these
//!   keep one fixed place in `deal_damage` (after the player shields, Fog and the like, before
//!   protection), as every older prevention effect does.
//! - **"Plus N" replacements** (with Far Fortune's, after the doublers and Torbran's): "If a source
//!   you control would deal noncombat damage to an opponent or a permanent an opponent controls, it
//!   deals that much damage plus 1 instead" (Tomik, Izzet Sparkmage) / "plus X, where X is
//!   Hawkeye's power" (Hawkeye: negative power adds nothing, CR 107.1b) / any damage, "plus the
//!   number of fire counters on this enchantment" (Fated Firepower: its kind counters).
//! - **Target checks** ([`W5cOth4Check`], `Filter::w5c_oth4`, in `Game::filter_extras_ok`: checked
//!   as a target is chosen and again on resolution): "artifact or enchantment card", "multicolored
//!   permanent card", "colorless nonland permanent", "creature or planeswalker spell", "creature or
//!   planeswalker card", "red or white creature or planeswalker", "nonattacking creature".
//! - **Prepare** ([`W5cOth4Effect::BecomePrepared`], [`W5cOth4Effect::BecomeUnprepared`]):
//!   "Target creature becomes prepared / unprepared." (game/prepare.rs: only a creature with a
//!   prepare spell can become prepared).
//! - **Scopes** (`Scope::W5cOth4*`, read with the other scopes in `statics_on_giving`): creatures
//!   without a subtype, anyone's (Harmonious Archon; printed creature types and changeling, as
//!   `W5cSmallYourAnyOf` reads them); historic creatures you control (CR 700.6); other creatures
//!   you control with any of these subtypes, each counted once (Kirri).
//! - **Static condition** (`StaticCondition::W5cOth4OtherCreatureEntered`): "as long as another
//!   creature entered the battlefield under your control this turn" (Bristlebane Outrider), from
//!   the creatures `move_to` records this turn while the lane is on (`W5cOth4State::entered`); the
//!   static's source, as the object it is now, doesn't count.
//! - **Graveyard replacement** ([`W5cOth4Ext::exile_instant_sorcery_cards`], in `move_to` next to
//!   Rest in Peace's): "If an instant or sorcery card would be put into a graveyard from anywhere,
//!   exile it instead." (Dryad Militant; a card, not a token).
//! - **Small effects**: "Target player investigates" (as `Effect::Investigate`, for that player);
//!   "Double your life total" (CR 119.5: a gain, or a loss when it's negative), then draw as many
//!   cards as are in your hand, with no maximum hand size (a sorcery: "until your next turn" is
//!   this turn's cleanup); "Target creature's owner shuffles it into their library".
//! - **Search** (`SearchFor::W5cOth4InstantOrFlash`): "an instant card or a card with flash"
//!   (printed flash).

use super::*;

/// A check on a target object ([`Filter::w5c_oth4`]), on top of the filter's own kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cOth4Check {
    /// No check (every existing filter).
    #[default]
    None,
    /// An artifact or enchantment card (either type: `artifact_cards` and `enchantment_cards`
    /// together mean both).
    ArtifactOrEnchantmentCard,
    /// A multicolored card or permanent.
    Multicolored,
    /// A colorless card or permanent.
    Colorless,
    /// A creature or planeswalker (a card, a spell or a permanent).
    CreatureOrPlaneswalker,
    /// A red or white object.
    RedOrWhite,
    /// A creature that isn't attacking.
    Nonattacking,
    /// A land card, or a card with any of these subtypes ("target Plant, Treefolk, or land card").
    LandOrAnyOf(&'static [&'static str]),
}

/// The lane's text on a card (`LpPbExt::w5c_oth4`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W5cOth4Ext {
    /// "Prevent all combat damage that would be dealt to this creature."
    pub prevent_combat_to_self: bool,
    /// "Prevent all combat damage that would be dealt ... by this creature."
    pub prevent_combat_by_self: bool,
    /// "Prevent all damage that would be dealt to creature tokens you control."
    pub prevent_to_your_creature_tokens: bool,
    /// "Prevent all noncombat damage that would be dealt to you and other permanents you control."
    pub prevent_noncombat_to_you_and_others: bool,
    /// "If a source would deal damage to another [subtype] you control, prevent all but 1 of that
    /// damage."
    pub all_but_one_to_other: Option<&'static str>,
    /// "If equipped creature would be dealt damage, prevent that damage and put that many +1/+1
    /// counters on it."
    pub equipped_damage_becomes_counters: bool,
    /// "If a source you control would deal noncombat damage to an opponent or a permanent an
    /// opponent controls, it deals that much damage plus 1 instead."
    pub noncombat_plus_one: bool,
    /// The same, "plus X, where X is [this creature]'s power".
    pub noncombat_plus_power: bool,
    /// "If a source you control would deal damage to an opponent or a permanent an opponent
    /// controls, it deals that much damage plus [the kind counters on this] instead."
    pub plus_kind_counters: bool,
    /// "If an instant or sorcery card would be put into a graveyard from anywhere, exile it
    /// instead."
    pub exile_instant_sorcery_cards: bool,
    /// The card uses the lane's effects, conditions or tracking ([`W5cOth4Effect`],
    /// `StaticCondition::W5cOth4OtherCreatureEntered`): turns the lane on.
    pub effects: bool,
}

impl W5cOth4Ext {
    fn any(&self) -> bool {
        *self != W5cOth4Ext::default()
    }
}

/// The lane's effects ([`Effect::LaneW5cOth4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth4Effect {
    /// "Damage can't be prevented this turn."
    DamageCantBePreventedThisTurn,
    /// "Prevent all combat damage that would be dealt [this turn] to creatures you control this
    /// turn" (`None`), or to the [subtype] permanents you control.
    PreventCombatDamageToYoursThisTurn(Option<&'static str>),
    /// "Prevent all damage that would be dealt by creatures this turn. You gain life equal to the
    /// damage prevented this way."
    PreventDamageByCreaturesGainLife,
    /// "Target creature becomes prepared." (the object in this slot)
    BecomePrepared(u8),
    /// "Target creature becomes unprepared."
    BecomeUnprepared(u8),
    /// "Target player investigates." (the player in this slot; `def` the Clue)
    TargetPlayerInvestigates { slot: u8, def: usize },
    /// "Double your life total. Draw cards equal to the number of cards in your hand. You have no
    /// maximum hand size until your next turn."
    DoubleLifeDrawHandNoMaximum,
    /// "Target creature's owner shuffles it into their library."
    ShuffleIntoOwnersLibrary(u8),
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cOth4State {
    /// Some card in the game has a [`W5cOth4Ext`] piece (never cleared).
    pub on: bool,
    /// The turn "damage can't be prevented this turn" applies (0: none).
    pub unpreventable_turn: u32,
    /// "Prevent all combat damage ... to [subtype] creatures you control this turn": (that player,
    /// the subtype, the turn).
    pub combat_shields: Vec<(PlayerId, Option<&'static str>, u32)>,
    /// Chant of Vitu-Ghazi: (its caster, the turn).
    pub chants: Vec<(PlayerId, u32)>,
    /// Creatures that entered the battlefield this turn: (their controller, the creature, its zcc,
    /// the turn). Older turns are dropped as one is added.
    pub entered: Vec<(PlayerId, ObjId, u32, u32)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w5co4_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5co4.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.lp_pb.w5c_oth4.any());
    }

    /// Whether `id` passes `check` ([`Filter::w5c_oth4`]).
    pub(super) fn w5co4_check(&self, check: W5cOth4Check, id: ObjId) -> bool {
        let t = self.types_of(id);
        let colors = self.colors_of(id);
        let n = colors.iter().filter(|&&c| c).count();
        match check {
            W5cOth4Check::None => true,
            W5cOth4Check::ArtifactOrEnchantmentCard => t.artifact || t.enchantment,
            W5cOth4Check::Multicolored => n >= 2,
            W5cOth4Check::Colorless => n == 0,
            W5cOth4Check::CreatureOrPlaneswalker => t.creature || t.planeswalker,
            // WUBRG: white 0, red 3.
            W5cOth4Check::RedOrWhite => colors[0] || colors[3],
            W5cOth4Check::Nonattacking => {
                t.creature && !self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id))
            }
            W5cOth4Check::LandOrAnyOf(subs) => t.land || subs.iter().any(|s| self.has_subtype(id, s)),
        }
    }

    /// The lane's permanents in play with abilities: `(permanent, its text)`.
    fn w5co4_sources(&self) -> impl Iterator<Item = (ObjId, W5cOth4Ext)> + '_ {
        self.battlefield.iter().copied().filter_map(move |x| {
            let e = self.def_of(x).lp_pb.w5c_oth4;
            (e.any() && !self.lost_abilities(x)).then_some((x, e))
        })
    }

    /// "Damage can't be prevented this turn."
    pub(super) fn w5co4_unpreventable(&self) -> bool {
        self.w5co4.unpreventable_turn != 0 && self.w5co4.unpreventable_turn == self.turn
    }

    /// The player affected by damage to `target`: that player, or the permanent's controller.
    fn w5co4_affected(&self, target: Target) -> PlayerId {
        match target {
            Target::Player(p) => p,
            Target::Object(id) => self.obj(id).controller,
        }
    }

    /// Whether this lane prevents all of `amount` damage from `source` to `target` (preventable
    /// damage only; the caller checks that). A Chant that prevents it gains its caster the life.
    pub(super) fn w5co4_prevents(&mut self, source: ObjId, target: Target, amount: i32) -> bool {
        if amount <= 0 {
            return false;
        }
        let turn = self.turn;
        let affected = self.w5co4_affected(target);
        let by_creature = self.types_of(source).creature;
        let chant = |g: &Game, mine: bool| {
            g.w5co4
                .chants
                .iter()
                .find(|c| c.1 == turn && (c.0 == affected) == mine)
                .map(|c| c.0)
        };
        if by_creature {
            if let Some(p) = chant(self, true) {
                self.gain_life(p, amount);
                return true;
            }
        }
        if self.w5co4_static_prevents(source, target) {
            return true;
        }
        if by_creature {
            if let Some(p) = chant(self, false) {
                self.gain_life(p, amount);
                return true;
            }
        }
        false
    }

    /// The statics and this-turn shields (not the Chant).
    fn w5co4_static_prevents(&self, source: ObjId, target: Target) -> bool {
        let combat = self.in_combat_damage;
        let turn = self.turn;
        if combat && self.obj(source).zone == Zone::Battlefield {
            let e = self.def_of(source).lp_pb.w5c_oth4;
            if e.prevent_combat_by_self && !self.lost_abilities(source) {
                return true; // Fog Bank
            }
        }
        match target {
            Target::Player(p) => {
                !combat
                    && self
                        .w5co4_sources()
                        .any(|(x, e)| e.prevent_noncombat_to_you_and_others && self.obj(x).controller == p)
            }
            Target::Object(id) => {
                if self.obj(id).zone != Zone::Battlefield {
                    return false;
                }
                let q = self.obj(id).controller;
                let creature = self.types_of(id).creature;
                if combat {
                    let e = self.def_of(id).lp_pb.w5c_oth4;
                    if e.prevent_combat_to_self && !self.lost_abilities(id) {
                        return true; // Seraph of the Sword, Fog Bank
                    }
                    let shielded = self.w5co4.combat_shields.iter().any(|&(p, sub, t)| {
                        t == turn
                            && p == q
                            && match sub {
                                None => creature,
                                Some(s) => self.has_subtype(id, s),
                            }
                    });
                    if shielded {
                        return true; // Loyal Unicorn, Pack Leader
                    }
                }
                self.w5co4_sources().any(|(x, e)| {
                    self.obj(x).controller == q
                        && ((e.prevent_to_your_creature_tokens && creature && self.is_token(id))
                            || (e.prevent_noncombat_to_you_and_others && !combat && x != id))
                })
            }
        }
    }

    /// Panther Habit: the damage to `target` is prevented and becomes +1/+1 counters on it.
    /// Whether it did (preventable damage only; the caller checks that).
    pub(super) fn w5co4_damage_becomes_counters(&mut self, target: Target, amount: i32) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        if amount <= 0 || self.obj(id).zone != Zone::Battlefield {
            return false;
        }
        let zcc = self.obj(id).zcc;
        let habit = self
            .w5co4_sources()
            .any(|(x, e)| e.equipped_damage_becomes_counters && self.obj(x).attached_to == Some((id, zcc)));
        if habit {
            self.add_counters(id, amount);
        }
        habit
    }

    /// Temple Altisaur: damage to another [subtype] its controller controls is prevented down to 1
    /// (preventable damage only; the caller checks that).
    pub(super) fn w5co4_all_but_one(&self, target: Target, amount: i32) -> i32 {
        let Target::Object(id) = target else {
            return amount;
        };
        if amount <= 1 || self.obj(id).zone != Zone::Battlefield {
            return amount;
        }
        let q = self.obj(id).controller;
        let reduced = self.w5co4_sources().any(|(x, e)| {
            x != id
                && self.obj(x).controller == q
                && e.all_but_one_to_other.is_some_and(|s| self.has_subtype(id, s))
        });
        if reduced {
            1
        } else {
            amount
        }
    }

    /// The "plus N" replacements for `amount` damage from `source` to `target`.
    pub(super) fn w5co4_damage_plus(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        if amount <= 0 {
            return amount;
        }
        let c = self.obj(source).controller;
        let victim = self.w5co4_affected(target);
        if victim == c {
            return amount;
        }
        let noncombat = !self.in_combat_damage;
        let mut plus = 0;
        for (x, e) in self.w5co4_sources() {
            if self.obj(x).controller != c {
                continue;
            }
            if noncombat && e.noncombat_plus_one {
                plus += 1; // Tomik
            }
            if noncombat && e.noncombat_plus_power {
                plus += self.power(x).max(0); // Hawkeye
            }
            if e.plus_kind_counters {
                plus += self.obj(x).kind_counters.max(0); // Fated Firepower
            }
        }
        amount + plus
    }

    /// Harmonious Archon: the base power and toughness a lane static over creatures without a
    /// subtype sets for creature `id` (layer 7b, CR 613.4b), if one applies.
    pub(super) fn w5co4_base_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        if self.obj(id).zone != Zone::Battlefield || !self.types_of(id).creature {
            return None;
        }
        self.battlefield
            .iter()
            .filter(|&&x| !self.lost_abilities(x))
            .flat_map(|&x| self.def_of(x).statics.iter())
            .find_map(|s| match s.scope {
                Scope::W5cOth4NonSubtypeCreatures(sub) if !self.w3ck_lord_subtype(id, sub) => s.base_pt,
                _ => None,
            })
    }

    /// Dryad Militant: whether card `id`, headed for a graveyard, is exiled instead.
    pub(super) fn w5co4_exiled_instead(&self, id: ObjId) -> bool {
        let t = self.def_of(id).types;
        (t.instant || t.sorcery)
            && !self.is_token(id)
            && self.w5co4_sources().any(|(_, e)| e.exile_instant_sorcery_cards)
    }

    /// Whether `id` is historic: an artifact, legendary, or a Saga (CR 700.6).
    pub(super) fn w5co4_historic(&self, id: ObjId) -> bool {
        let t = self.types_of(id);
        t.artifact || t.legendary || self.has_base_subtype(id, "Saga")
    }

    /// `id` entered the battlefield (with the lane on): a creature is remembered for this turn.
    pub(super) fn w5co4_entered(&mut self, id: ObjId) {
        if !self.types_of(id).creature {
            return;
        }
        let (o, turn) = (self.obj(id), self.turn);
        let e = (o.controller, id, o.zcc, turn);
        self.w5co4.entered.retain(|x| x.3 == turn);
        self.w5co4.entered.push(e);
    }

    /// "As long as another creature entered the battlefield under your control this turn", for the
    /// static's source `src` (not this object of it).
    pub(super) fn w5co4_other_entered(&self, src: ObjId) -> bool {
        let o = self.obj(src);
        self.w5co4
            .entered
            .iter()
            .any(|&(p, x, z, t)| t == self.turn && p == o.controller && (x, z) != (src, o.zcc))
    }

    /// The lane's effects, from `run_effect`.
    pub(super) fn w5co4_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cOth4Effect) {
        let (p, turn) = (item.controller, self.turn);
        match e {
            W5cOth4Effect::DamageCantBePreventedThisTurn => self.w5co4.unpreventable_turn = turn,
            W5cOth4Effect::PreventCombatDamageToYoursThisTurn(sub) => {
                self.w5co4.combat_shields.retain(|s| s.2 == turn);
                self.w5co4.combat_shields.push((p, sub, turn));
            }
            W5cOth4Effect::PreventDamageByCreaturesGainLife => {
                self.w5co4.chants.retain(|s| s.1 == turn);
                self.w5co4.chants.push((p, turn));
            }
            W5cOth4Effect::BecomePrepared(n) => {
                if let Some(id) = Game::slot_object(item, legal, n) {
                    self.become_prepared(id);
                }
            }
            W5cOth4Effect::BecomeUnprepared(n) => {
                if let Some(id) = Game::slot_object(item, legal, n) {
                    self.prepare.prepared.retain(|&(x, _)| x != id);
                }
            }
            W5cOth4Effect::TargetPlayerInvestigates { slot, def } => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                // As `Effect::Investigate`, for that player.
                let (t, k) = self.investigated_turn[q];
                let k = if t == turn { k } else { 0 };
                self.investigated_turn[q] = (turn, k + 1);
                self.create_token(q, def);
                if k == 0 {
                    self.fire(q, When::YouInvestigateFirstTimeEachTurn, None);
                }
            }
            W5cOth4Effect::DoubleLifeDrawHandNoMaximum => {
                // Doubling sets the total to twice itself (CR 119.5): a gain, or a loss below 0.
                let l = self.players[p].life;
                if l > 0 {
                    self.gain_life(p, l);
                } else if l < 0 {
                    self.lose_life(p, -l);
                }
                let n = self.players[p].hand.len();
                for _ in 0..n {
                    self.draw(p);
                }
                // A sorcery: cast on your turn, so "until your next turn" is this turn's cleanup.
                self.no_max_hand_turn[p] = turn;
            }
            W5cOth4Effect::ShuffleIntoOwnersLibrary(n) => {
                if let Some(id) = Game::slot_object(item, legal, n) {
                    let owner = self.obj(id).owner;
                    self.move_to(id, Zone::Library);
                    self.shuffle_library(owner);
                }
            }
        }
    }
}
