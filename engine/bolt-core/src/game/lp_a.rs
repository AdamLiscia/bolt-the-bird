//! Lane A, Adam's Angels (NL 101, Giada, Font of Hope): the pieces its cards need. Reached only by
//! these cards' scripts (`Effect::LaneLpA`, the `LpA` conditions, scopes, triggers and search),
//! the decisions they ask and the `CardDef::lp_a` / `Activated::lpa_*` fields they set; each hook
//! below does nothing for a card without them, so no other card's behaviour depends on them.
//!
//! - Angel of Serenity's linked exile (`LpAEffect::SerenityExile`, `LpAEffect::SerenityReturn`,
//!   `LpAState::serenity`), its target slots `Filter::lpa_or_battlefield_creature`.
//! - Angel of Vitality: `LpAExt::life_gain_plus_one`, in `gain_life` (`Game::lpa_life_gain_bonus`).
//! - Oketra's Monument: `LpAExt::white_creature_spell_discount` (`Game::lpa_spell_discount_from`).
//! - Life gained this turn (`Condition::LpALifeGainedThisTurnAtLeast`): Griffin Aerie, Angelic
//!   Accord, Valkyrie Harbinger, The Book of Exalted Deeds.
//! - Righteous Valkyrie's anthem: `StaticCondition::LpALifeAtLeastStartingPlus`.
//! - "Activate only if" (`Activated::lpa_only_if`): Arch of Orazca, Speaker of the Heavens,
//!   Endless Atlas (`Condition::LpALandsWithSameNameAtLeast`).
//! - Page counters as a cost (`Activated::lpa_add_kind_counter`, Mazemind Tome).
//! - Karoo (`LpAEffect::ReturnUntappedSubtypeOrSacrifice`, `Decision::LpAReturnUntappedOrSacrifice`).
//! - Emeria Shepherd (`When::LpALandYouControlEnters`, `LpAEffect::ShepherdReturn`,
//!   `Decision::LpAShepherdToBattlefield`).
//! - Kindred Boon's divinity counters (`LpAState::divinity`, `Scope::LpAYourCreaturesWithDivinity`).
//! - The Book of Exalted Deeds' enlightened Angel (`LpAState::enlightened`, `Game::cant_lose_from`).
//! - Tome of Legends (`When::LpAYourCommanderEntersOrAttacks`), Arden Angel
//!   (`When::LpAYourUpkeepInGraveyard`), Heirloom Blade, Cosmos Elixir, Keeper of the Accord,
//!   Search for Glory (`SearchFor::LpASnowLegendaryOrSaga`, `LpAEffect::GainLifeX`).

use super::*;
use crate::effect::LpAEffect;

/// Lane A's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpAState {
    /// Angel of Serenity: (source, the source's zcc while it was the permanent whose enters trigger
    /// exiled the card, the exiled card, its zcc in exile).
    pub serenity: Vec<(ObjId, u32, ObjId, u32)>,
    /// Kindred Boon: creatures with a divinity counter on them, by object and zcc, with the count.
    pub divinity: Vec<(ObjId, u32, i32)>,
    /// Breathkeeper Seraph's delayed returns: (the card that died, its zcc in the graveyard, the
    /// player whose next upkeep returns it, the Seraph whose granted ability it was).
    pub upkeep_returns: Vec<(ObjId, u32, PlayerId, ObjId)>,
    /// The Book of Exalted Deeds: creatures with an enlightened counter that gained "You can't lose
    /// the game and your opponents can't win the game.", by object and zcc.
    pub enlightened: Vec<(ObjId, u32)>,
}

impl Game {
    pub(super) fn lpa_effect(&mut self, item: &StackItem, legal: &[bool], e: LpAEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpAEffect::SerenityExile => {
                let src_zcc = self.obj(src).zcc;
                for slot in 0..item.targets.len().min(3) as u8 {
                    let Some(x) = Game::slot_object(item, legal, slot) else {
                        continue;
                    };
                    if !matches!(self.obj(x).zone, Zone::Battlefield | Zone::Graveyard) {
                        continue;
                    }
                    self.move_to(x, Zone::Exile);
                    if self.obj(x).zone == Zone::Exile {
                        let zcc = self.obj(x).zcc;
                        self.lpa.serenity.push((src, src_zcc, x, zcc));
                    }
                }
            }
            LpAEffect::SerenityReturn => {
                // The source has left: its zcc is one past the permanent's.
                let now = self.obj(src).zcc;
                let (back, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lpa.serenity)
                    .into_iter()
                    .partition(|&(s, z, ..)| s == src && z + 1 == now);
                self.lpa.serenity = keep;
                for (_, _, c, czcc) in back {
                    if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == czcc {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            LpAEffect::DrawIfAboveStartingElseGain { gain } => {
                if self.players[p].life > self.starting_life {
                    self.draw(p);
                } else {
                    self.gain_life(p, gain);
                }
            }
            LpAEffect::ReturnUntappedSubtypeOrSacrifice(sub) => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.ask(p, Decision::LpAReturnUntappedOrSacrifice { source: src, sub });
                }
            }
            LpAEffect::RevealUntilSharesTypeWithExtra => {
                let Some(died) = item.extra else {
                    return;
                };
                let dead = self.def_of(died);
                let (mut types, mut changeling) = (dead.subtypes.clone(), dead.changeling);
                if self.w4c_gaps1_was_borg(died, "Borg").is_some() {
                    // Assimilated: as it last existed (CR 603.10a; game/w4c_gaps1.rs).
                    types = self
                        .obj(died)
                        .last_subtypes
                        .iter()
                        .map(|s| s.to_string())
                        .collect();
                    changeling = false;
                }
                let mut revealed = Vec::new();
                let mut found = None;
                while let Some(&c) = self.players[p].library.last() {
                    self.players[p].library.pop();
                    let d = self.def_of(c);
                    let shares = d.types.creature
                        && (changeling && (d.changeling || !d.subtypes.is_empty())
                            || d.changeling && !types.is_empty()
                            || d.subtypes.iter().any(|s| types.contains(s)));
                    if shares {
                        found = Some(c);
                        break;
                    }
                    revealed.push(c);
                }
                if let Some(c) = found {
                    self.players[p].library.push(c);
                    self.move_to(c, Zone::Hand);
                }
                self.rng.shuffle(&mut revealed);
                for c in revealed {
                    self.players[p].library.insert(0, c);
                }
            }
            LpAEffect::ShepherdReturn => {
                let Some(card) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                if self.obj(card).zone != Zone::Graveyard {
                    return;
                }
                let plains = item.extra.is_some_and(|land| {
                    if self.obj(land).zone == Zone::Battlefield {
                        self.has_subtype(land, "Plains")
                    } else {
                        self.def_of(land).subtypes.iter().any(|s| s == "Plains")
                    }
                });
                if plains {
                    self.ask(p, Decision::LpAShepherdToBattlefield { card });
                } else {
                    self.move_to(card, Zone::Hand);
                }
            }
            LpAEffect::DivinityCounter(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let zcc = self.obj(x).zcc;
                        let n = self.doubling(self.obj(x).controller);
                        match self.lpa.divinity.iter_mut().find(|e| e.0 == x && e.1 == zcc) {
                            Some(e) => e.2 += n,
                            None => self.lpa.divinity.push((x, zcc, n)),
                        }
                        self.counters_placed(p, n);
                    }
                }
            }
            LpAEffect::Enlighten(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let zcc = self.obj(x).zcc;
                        self.counters_placed(p, self.doubling(self.obj(x).controller));
                        if !self.lpa.enlightened.contains(&(x, zcc)) {
                            self.lpa.enlightened.push((x, zcc));
                        }
                    }
                }
            }
            LpAEffect::RollD4ReturnSourceOn1 => {
                if self.obj(src).zone != Zone::Graveyard {
                    return;
                }
                if self.roll_die(4) == 1 && self.obj(src).zone == Zone::Graveyard {
                    self.move_to_under(src, p);
                }
            }
            LpAEffect::GainLifeX => {
                if item.x > 0 {
                    self.gain_life(p, item.x as i32);
                }
            }
            LpAEffect::ReclaimerChoose => {
                // "a creature card in an opponent's graveyard": any opponent's.
                if self.opponents(p).all(|q| self.lpa_creature_cards(q).is_empty()) {
                    self.lpa_reclaimer_yours(p, None);
                } else {
                    self.ask(p, Decision::LpAReclaimerTheirs { controller: p });
                }
            }
            LpAEffect::ReturnExtraAtYourNextUpkeep => {
                if let Some(c) = item.extra {
                    if self.obj(c).zone == Zone::Graveyard {
                        let zcc = self.obj(c).zcc;
                        self.lpa.upkeep_returns.push((c, zcc, p, src));
                    }
                }
            }
            LpAEffect::ReturnExtraUnderOwner => {
                if let Some(c) = item.extra {
                    let o = self.obj(c);
                    if o.zone == Zone::Graveyard && o.zcc as i32 == item.amount {
                        let owner = o.owner;
                        self.move_to_under(c, owner);
                    }
                }
            }
            LpAEffect::ExileSourceThenGain(life) => {
                if self.obj(src).zone == Zone::Battlefield
                    && item.source_zcc.is_none_or(|z| z == self.obj(src).zcc)
                {
                    self.move_to(src, Zone::Exile);
                    if self.obj(src).zone == Zone::Exile {
                        self.gain_life(p, life);
                    }
                }
            }
        }
    }

    /// The answers to lane A's decisions.
    pub(super) fn lpa_answers(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpAReturnUntappedOrSacrifice { source, sub } => {
                let mut v: Vec<Action> = self
                    .permanents(p)
                    .filter(|&x| x != *source && !self.obj(x).tapped && self.has_subtype(x, sub))
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            Decision::LpAShepherdToBattlefield { .. } | Decision::LpAReclaimerReturn { .. } => {
                vec![Action::Yes, Action::No]
            }
            Decision::LpAReclaimerTheirs { controller } => self
                .opponents(*controller)
                .flat_map(|q| self.lpa_creature_cards(q))
                .map(Action::Pick)
                .collect(),
            Decision::LpAReclaimerYours { controller, .. } => self
                .lpa_creature_cards(*controller)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// A lane A decision answered.
    pub(super) fn lpa_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::LpAReturnUntappedOrSacrifice { .. }, Action::Pick(l)) => self.move_to(l, Zone::Hand),
            (Decision::LpAReturnUntappedOrSacrifice { source, .. }, _) => {
                if self.obj(source).zone == Zone::Battlefield && !self.cant_be_sacrificed(source) {
                    self.move_to(source, Zone::Graveyard);
                    self.sacrificed(source, p);
                }
            }
            (Decision::LpAShepherdToBattlefield { card }, a) => {
                if self.obj(card).zone == Zone::Graveyard {
                    if a == Action::Yes {
                        self.move_to_under(card, p);
                    } else {
                        self.move_to(card, Zone::Hand);
                    }
                }
            }
            (Decision::LpAReclaimerTheirs { controller }, Action::Pick(c)) => {
                self.lpa_reclaimer_yours(controller, Some(c));
            }
            (Decision::LpAReclaimerYours { controller, theirs }, Action::Pick(c)) => {
                let cards: Vec<ObjId> = theirs.into_iter().chain([c]).collect();
                self.ask(controller, Decision::LpAReclaimerReturn { cards });
            }
            (Decision::LpAReclaimerReturn { cards }, Action::Yes) => {
                let back: Vec<ObjId> = cards
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard)
                    .collect();
                for &c in &back {
                    let owner = self.obj(c).owner;
                    self.move_to_under(c, owner);
                }
                self.entered_together(&back);
            }
            _ => {}
        }
    }

    /// The creature cards in `q`'s graveyard (Dawnbreak Reclaimer's choices).
    fn lpa_creature_cards(&self, q: PlayerId) -> Vec<ObjId> {
        self.players[q]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature)
            .collect()
    }

    /// Dawnbreak Reclaimer, after `controller`'s choice (`theirs`): the opponent chooses a creature
    /// card in `controller`'s graveyard, if there is one; then `controller` may return the cards.
    fn lpa_reclaimer_yours(&mut self, controller: PlayerId, theirs: Option<ObjId>) {
        // "that player": the owner of the card chosen (two players: the opponent, either way).
        let that = match theirs {
            Some(c) => Some(self.obj(c).owner),
            None if self.n_players() == 2 => Some(self.the_opponent(controller)),
            None => None, // no card chosen: no player to choose
        };
        if let (Some(q), false) = (that, self.lpa_creature_cards(controller).is_empty()) {
            self.ask(q, Decision::LpAReclaimerYours { controller, theirs });
        } else if let Some(c) = theirs {
            self.ask(controller, Decision::LpAReclaimerReturn { cards: vec![c] });
        }
    }

    /// Breathkeeper Seraph: `id` just died under `p`'s control. If it was paired with another
    /// creature (looking back: the pair's links still point at each other, the partner on the
    /// battlefield or leaving with it) and either of them is a Breathkeeper Seraph, the granted
    /// "When this creature dies" triggers, once for each Seraph of the pair.
    pub(super) fn lpa_creature_died(&mut self, id: ObjId, p: PlayerId) {
        let o = self.obj(id);
        let Some((x, xzcc)) = o.paired_with else {
            return;
        };
        if o.zcc == 0 || o.lost_soulbond {
            return;
        }
        let other = self.obj(x);
        let still_there = other.zone == Zone::Battlefield && other.zcc == xzcc;
        let left_with_it = other.zone != Zone::Battlefield && other.zcc == xzcc + 1;
        if other.paired_with != Some((id, o.zcc - 1)) || other.lost_soulbond || !(still_there || left_with_it)
        {
            return;
        }
        for holder in [id, x] {
            let on_battlefield = self.obj(holder).zone == Zone::Battlefield;
            if !self.def_of(holder).lp_a.soulbond_dies_return
                || (on_battlefield && self.lost_abilities(holder))
            {
                continue;
            }
            let n = self
                .def_of(holder)
                .triggers
                .iter()
                .position(|t| t.when == When::LpAPairedDies);
            if let Some(n) = n {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    ..Game::casting(holder, p)
                });
            }
        }
    }

    /// Angel of Vitality: "If you would gain life, you gain that much life plus 1 instead.", once
    /// for each one `p` controls.
    pub(super) fn lpa_life_gain_bonus(&self, p: PlayerId, n: i32) -> i32 {
        if n <= 0 {
            return n;
        }
        let k = self
            .permanents(p)
            .filter(|&x| self.def_of(x).lp_a.life_gain_plus_one && !self.lost_abilities(x))
            .count();
        n + k as i32
    }

    /// Oketra's Monument: what permanent `x` takes off the spell `c` being cast.
    pub(super) fn lpa_spell_discount_from(&self, x: ObjId, c: ObjId, creature: bool) -> usize {
        let k = self.def_of(x).lp_a.white_creature_spell_discount;
        if k > 0 && creature && self.def_of(c).colors[0] {
            k as usize
        } else {
            0
        }
    }

    /// Kindred Boon: whether `id` has a divinity counter on it.
    pub(super) fn lpa_has_divinity(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.lpa
            .divinity
            .iter()
            .any(|&(x, z, n)| x == id && z == zcc && n > 0)
    }

    /// The Book of Exalted Deeds: whether `id` has "You can't lose the game and your opponents
    /// can't win the game."
    pub(super) fn lpa_enlightened(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.lpa.enlightened.contains(&(id, zcc))
    }

    /// Whether `c` has "You can't lose the game and your opponents can't win the game.": printed
    /// (Platinum Angel) or gained from The Book of Exalted Deeds.
    pub(super) fn cant_lose_from(&self, c: ObjId) -> bool {
        self.def_of(c).cant_lose || self.lpa_enlightened(c)
    }

    /// `Activated::lpa_only_if`: the ability's "Activate only if" condition holds for `p`.
    pub(super) fn lpa_activation_ok(&self, a: &Activated, p: PlayerId, id: ObjId) -> bool {
        let Some(c) = &a.lpa_only_if else {
            return true;
        };
        let mut ability = Ability::new(Vec::new(), Vec::new());
        ability.condition = Some(c.clone());
        self.condition_holds(&ability, p, id)
    }

    /// `Condition::LpALandsWithSameNameAtLeast`: the most lands `p` controls sharing one name.
    pub(super) fn lpa_most_lands_with_one_name(&self, p: PlayerId) -> usize {
        let mut names: Vec<&str> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land)
            .map(|x| self.def_of(x).name.as_str())
            .collect();
        names.sort_unstable();
        let mut best = 0;
        let mut i = 0;
        while i < names.len() {
            let j = names[i..].iter().take_while(|&&n| n == names[i]).count();
            best = best.max(j);
            i += j;
        }
        best
    }

    /// Mazemind Tome's cost: "Put a page counter on this artifact."
    pub(super) fn lpa_put_kind_counter(&mut self, id: ObjId) {
        let controller = self.obj(id).controller;
        let n = self.doubling(controller);
        let before = self.obj(id).kind_counters;
        self.obj_mut(id).kind_counters += n;
        self.counters_placed(controller, n);
        self.kind_counters_reached(id, before);
    }

    /// Landfall with the land known (Emeria Shepherd): `land` entered under `p`'s control.
    pub(super) fn lpa_land_entered(&mut self, p: PlayerId, land: ObjId) {
        let before = self.triggered.len();
        self.fire(p, When::LpALandYouControlEnters, None);
        for t in &mut self.triggered[before..] {
            t.extra = Some(land);
        }
    }

    /// Tome of Legends: `id` entered the battlefield or attacked; if it's a commander, its owner's
    /// "Whenever your commander enters or attacks" triggers.
    pub(super) fn lpa_commander_event(&mut self, id: ObjId) {
        if self.is_commander(id) {
            let owner = self.obj(id).owner;
            self.fire(owner, When::LpAYourCommanderEntersOrAttacks, None);
        }
    }

    /// Arden Angel: "At the beginning of your upkeep, if [this] is in your graveyard", for the
    /// active player `a`'s graveyard.
    pub(super) fn lpa_upkeep(&mut self, a: PlayerId) {
        // Breathkeeper Seraph's delayed returns for this player.
        let (now, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lpa.upkeep_returns)
            .into_iter()
            .partition(|e| e.2 == a);
        self.lpa.upkeep_returns = later;
        for (c, zcc, q, seraph) in now {
            let n = self
                .def_of(seraph)
                .triggers
                .iter()
                .position(|t| t.when == When::LpAReturnAtYourUpkeep);
            if let Some(n) = n {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(c),
                    amount: zcc as i32,
                    ..Game::casting(seraph, q)
                });
            }
        }
        for c in self.players[a].graveyard.clone() {
            let whens: Vec<When> = self.def_of(c).triggers.iter().map(|tr| tr.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if w == When::LpAYourUpkeepInGraveyard {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(c, a)
                    });
                }
            }
        }
    }
}
