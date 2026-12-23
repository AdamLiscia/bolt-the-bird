//! Push 4 core, lane want10: Classes, a Case and other single cards. Everything is behind
//! [`W4cWant10State::on`], set only by a card with [`W4cWant10Ext::on`], so every other game plays as
//! before.
//!
//! - Class levels (CR 717): a cost reduction from a level on, extra land plays from a level on, "deals
//!   that much damage plus 2 instead" (Artist's Talent, Druid Class), and the land whose power and
//!   toughness are its controller's lands.
//! - Playing cards from the top of the library: "historic" (Crystal Skull), and a solved Case's
//!   "lands and creature and enchantment spells" (CR 720, 702.169).
//! - "Hexproof from each color" (Breaker of Creation, CR 702.11).
//! - "As an additional cost to cast blue permanent spells, you may pay 2 life" (Defiler of Dreams):
//!   asked as the spell is cast, whatever way (`w4c_want10_asks_life`, from `Game::cast`), once for
//!   each Defiler. Defiler of Vigor's green one is still a `CastAlternative` of its own.
//! - "Remove N +1/+1 counters from among creatures you control" as a cost, each one picked (Hopeful
//!   Initiate).
//! - "You may sacrifice X Foods. When you do, up to X target ..." (Campsite Cuisine), a reflexive
//!   trigger (CR 603.12): the card's own trigger with `When::Never`, its {X} the Foods sacrificed.
//! - "Until your next turn, noncreature spells your opponents cast cost {2} more" (Elspeth Conquers
//!   Death).
//! - "Whenever you scry", with how many cards were looked at (Elvish Mariner, CR 701.22).
//! - Cards exiled with a permanent that was sacrificed for the ability returning them (Bag of
//!   Holding).
//!
//! Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cWant10Pick`.

use super::*;

/// A card's lane pieces ([`crate::card::ManaExt::w4c_want10`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cWant10Ext {
    /// The card uses one of the lane's pieces: the lane's hooks run in its games.
    pub on: bool,
    /// "Hexproof from each color"
    pub hexproof_from_each_color: bool,
    /// Its lane D cost changes (`W3cDExt::spell_costs`) apply only from this Class level on (0: always).
    pub spell_costs_from_level: u8,
    /// From this Class level on (0: never): "If a source you control would deal noncombat damage to an
    /// opponent or a permanent an opponent controls, it deals that much damage plus 2 instead."
    pub noncombat_plus_two_from_level: u8,
    /// From this Class level on (0: never): "You may play an additional land on each of your turns."
    pub extra_land_from_level: u8,
    /// Cards playable from the top of your library.
    pub top: W4cWant10Top,
    /// "As an additional cost to cast blue permanent spells, you may pay 2 life. Those spells cost {U}
    /// less to cast if you paid life this way."
    pub blue_permanents_pay_life_for_u: bool,
    /// "As long as there are four or more card types among cards in your graveyard, this creature
    /// attacks each combat if able."
    pub must_attack_with_delirium: bool,
    /// It enters with a counter for each creature card in your graveyard: it counts itself when it
    /// comes from there (CR 614.12).
    pub counts_itself_from_graveyard: bool,
}

/// What may be played from the top of the library.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cWant10Top {
    #[default]
    Nothing,
    /// "You may play historic lands and cast historic spells from the top of your library."
    Historic,
    /// "Solved — You may play lands and cast creature and enchantment spells from the top of your
    /// library."
    SolvedLandsCreaturesEnchantments,
}

/// The lane's triggers (`When::W4cWant10`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant10When {
    /// "Whenever this enchantment or a legendary creature you control enters"
    ThisOrYourLegendaryCreatureEnters,
    /// "Whenever you cast a blue permanent spell"; the spell is in `extra`.
    YouCastBluePermanent,
    /// "Whenever you cast a creature spell with mana value [the first] to [the second]"; the spell is in
    /// `extra`.
    YouCastCreatureManaValue(u32, u32),
    /// "Whenever you scry"; the trigger's X is the number of cards looked at.
    YouScry,
}

/// The lane's effects ([`Effect::LaneW4cWant10`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant10Effect {
    /// "You gain 1 life for each colorless permanent you control." (Breaker of Creation)
    GainLifePerColorlessPermanent,
    /// "Return all cards exiled with this artifact to their owner's hand.", the artifact sacrificed as
    /// a cost of this ability (Bag of Holding).
    ReturnExiledWithSacrificed,
    /// "You may sacrifice X Foods. When you do, ...": then the source's `When::Never` trigger with that
    /// X (Campsite Cuisine).
    SacrificeXFoods,
    /// Each target gets +`n`/+`n` and gains the keywords until end of turn.
    PumpTargets { n: i32, keywords: Keywords },
    /// "Until your next turn, noncreature spells your opponents cast cost {N} more to cast."
    TaxOpponentsNoncreature(u8),
    /// "Tap up to X target ...": each target.
    TapTargets,
    /// "This creature becomes prepared" (Grave Researcher), unless it left since the ability went on
    /// the stack: back on the battlefield it's a new object (CR 400.7).
    BecomePrepared,
    /// "Target land you control becomes a creature with haste and "This creature's power and toughness
    /// are each equal to the number of lands you control." It's still a land." (Druid Class)
    LandAsBigAsYourLands(u8),
}

/// What `LpPbWhy::W4cWant10Pick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cWant10Ask {
    /// `Pick` another Food to sacrifice, or `No`: no more.
    Food,
    /// `Pick` a creature to remove the next +1/+1 counter from, or `No`: don't activate the ability.
    CounterFrom,
    /// Defiler of Dreams, for the source being cast: `Yes`, pay 2 life for a {U} of its cost, or `No`.
    LifeForBlue,
}

/// An activation cost being chosen.
#[derive(Clone, Debug)]
struct W4cWant10Cost {
    player: PlayerId,
    source: ObjId,
    ability: usize,
    need: u8,
    /// One entry for each counter.
    from: Vec<ObjId>,
}

/// `Object::eot_creature`.
type LastingCreature = (u32, i32, i32, &'static str, Keywords);

/// A spell being cast that Defiler of Dreams' life may be paid for.
#[derive(Clone, Debug)]
struct W4cWant10Paying {
    card: ObjId,
    mode: CastMode,
    /// How often 2 life is paid, of `max` possible.
    times: u8,
    max: u8,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cWant10State {
    /// A card with one of the lane's pieces is in the game (never cleared).
    pub on: bool,
    /// Campsite Cuisine: the Foods picked so far.
    foods: Vec<ObjId>,
    /// Hopeful Initiate: the counters picked so far.
    cost: Option<W4cWant10Cost>,
    /// Defiler of Dreams: the spell being cast, from the question until its costs are paid.
    paying: Option<W4cWant10Paying>,
    /// Elspeth Conquers Death: (its controller, how much more, the turn that would be their next).
    taxes: Vec<(PlayerId, u8, u32)>,
    /// Druid Class: (land, its zcc, what already made it a creature as this did).
    lands: Vec<(ObjId, u32, Option<LastingCreature>)>,
}

/// Whether pair `k` of [`crate::mana::PAIRS`] has blue.
fn blue_pair(k: usize) -> bool {
    let (a, b) = crate::mana::PAIRS[k];
    a == 1 || b == 1
}

/// Whether `cost` has a {U} or a hybrid symbol with it: a card with that cost is blue (CR 105.2).
fn blue_pips(cost: &ManaCost) -> bool {
    cost.colored[1] > 0 || cost.twobrid[1] > 0 || (0..10).any(|k| cost.hybrid[k] > 0 && blue_pair(k))
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_want10_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_want10.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_want10.on);
    }

    fn w4c_want10_ext(&self, id: ObjId) -> W4cWant10Ext {
        self.def_of(id).mana_ext.w4c_want10
    }

    /// A Class of level `from` or more (`from` 0: the card has no such line) with its abilities.
    fn w4c_want10_level(&self, id: ObjId, from: u8) -> bool {
        from > 0 && self.class_level(id) >= from && !self.lost_abilities(id)
    }

    // ---- static abilities ----

    /// Whether the cost changes of `id` apply yet (`w3cd_statics`).
    pub(super) fn w4c_want10_costs_on(&self, id: ObjId) -> bool {
        self.class_level(id) >= self.w4c_want10_ext(id).spell_costs_from_level
    }

    /// Druid Class: the additional lands `p` may play each turn.
    pub(super) fn w4c_want10_extra_lands(&self, p: PlayerId) -> u8 {
        self.permanents(p)
            .filter(|&x| self.w4c_want10_level(x, self.w4c_want10_ext(x).extra_land_from_level))
            .count() as u8
    }

    /// Artist's Talent: `amount` noncombat damage from `source` to an opponent of its controller, or to
    /// a permanent an opponent controls, and 2 more for each Talent of level 3.
    pub(super) fn w4c_want10_plus_two(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        let c = self.obj(source).controller;
        let victim = match target {
            Target::Player(q) => q,
            Target::Object(x) => self.obj(x).controller,
        };
        if victim == c || self.in_combat_damage {
            return amount;
        }
        let n = self
            .permanents(c)
            .filter(|&x| self.w4c_want10_level(x, self.w4c_want10_ext(x).noncombat_plus_two_from_level))
            .count() as i32;
        amount + 2 * n
    }

    /// Breaker of Creation: `x` can't be the target of an opponent's spell or ability whose source has a
    /// color (`hexproof_from_colors_blocks`, which knows it's an opponent's).
    pub(super) fn w4c_want10_hexproof(&self, x: ObjId, source_colors: [bool; 5]) -> bool {
        source_colors.contains(&true)
            && self.w4c_want10_ext(x).hexproof_from_each_color
            && !self.lost_abilities(x)
    }

    /// Whether `x`, a permanent of `p` with its abilities, lets them play `c`, the top card of their
    /// library.
    pub(super) fn w4c_want10_top(&self, c: ObjId, x: ObjId) -> bool {
        let t = self.def_of(c).types;
        match self.w4c_want10_ext(x).top {
            W4cWant10Top::Nothing => false,
            W4cWant10Top::Historic => self.lppc_historic(c),
            W4cWant10Top::SolvedLandsCreaturesEnchantments => {
                self.class_level(x) >= 2 && (t.land || t.creature || t.enchantment)
                // solved: `SolveCase`
            }
        }
    }

    /// `c`, a Room on top of `p`'s library, may be cast from there: both doors are enchantment spells
    /// (CR 709.5a). An Adventure's or Omen's half is an instant or sorcery instead.
    pub(super) fn w4c_want10_top_room(&self, p: PlayerId, c: ObjId) -> bool {
        self.def_of(c).zones.room
            && self.obj(c).zone == Zone::Library
            && self.players[p].library.last() == Some(&c)
            && self
                .permanents(p)
                .any(|x| !self.lost_abilities(x) && self.w4c_want10_top(c, x))
    }

    /// Dragon's Rage Channeler: `id` attacks each combat if able (CR 508.1d).
    pub(super) fn w4c_want10_must_attack(&self, id: ObjId) -> bool {
        self.w4c_want10_ext(id).must_attack_with_delirium
            && self.graveyard_card_types(self.obj(id).controller) >= 4
            && !self.lost_abilities(id)
    }

    /// Golgari Grave-Troll: the counter for itself, entering from its controller's graveyard.
    pub(super) fn w4c_want10_itself(&self, id: ObjId, controller: PlayerId, from: Zone) -> i32 {
        i32::from(from == Zone::Graveyard && self.obj(id).owner == controller && !self.is_token(id))
    }

    /// Druid Class: the power and toughness of a land it made a creature, unless something set them
    /// again since (CR 613.7). The ability is the land's: it can lose it.
    pub(super) fn w4c_want10_land_pt(&self, id: ObjId) -> Option<(i32, i32)> {
        let o = self.obj(id);
        let before = self
            .w4c_want10
            .lands
            .iter()
            .find(|e| (e.0, e.1) == (id, o.zcc))?
            .2;
        if o.animated != Some((0, 0)) || (self.eot_creature(id).is_some() && o.eot_creature != before) {
            return None;
        }
        if let Some(pt) = self.attached_base_pt(id) {
            return Some(pt);
        }
        if self.lost_abilities(id) {
            return Some((0, 0));
        }
        let n = self
            .permanents(o.controller)
            .filter(|&x| self.types_of(x).land)
            .count() as i32;
        Some((n, n))
    }

    /// Another effect made `id` a 0/0 creature: Druid Class's earlier size is over.
    pub(super) fn w4c_want10_resized(&mut self, id: ObjId) {
        self.w4c_want10.lands.retain(|e| e.0 != id);
    }

    // ---- costs ----

    /// Whether `c`, cast in `mode`, is a blue permanent spell. Cast for its morph cost it's a face-down
    /// colorless spell (CR 708.2a), for its prototype cost it has that cost's colors, and a Room's
    /// door has its own.
    fn w4c_want10_blue_permanent(&self, c: ObjId, mode: CastMode) -> bool {
        let d = self.def_of(c);
        if !self.w3ck_cast_types(c, mode.mode).is_permanent() || (mode.alt && d.morph.is_some()) {
            return false;
        }
        if let (true, Some((_, _, _, colors))) = (mode.alt, d.mana_ext.prototype) {
            return colors[1];
        }
        if d.zones.room && self.colors_of(c).contains(&true) {
            let cost = match (mode.mode, &d.omen) {
                (Some(OMEN_MODE), Some(right)) => right.cost,
                _ => d.subsystems.left_cost.unwrap_or(d.cost),
            };
            return blue_pips(&cost);
        }
        self.colors_of(c)[1]
    }

    /// The life casting `c` in `mode` takes anyway: pips paid with life, Defiler of Vigor.
    fn w4c_want10_other_life(&self, p: PlayerId, c: ObjId, mode: CastMode) -> i32 {
        let d = self.def_of(c);
        let pips = Game::phyrexian_pips(d) as i32;
        let vigor = || {
            d.colors[4]
                && self
                    .permanents(p)
                    .any(|x| self.def_of(x).green_permanents_pay_life_for_g && !self.lost_abilities(x))
        };
        if !mode.alt {
            0
        } else if pips > 0 {
            2 * pips
        } else if vigor() {
            2
        } else {
            0
        }
    }

    /// Defiler of Dreams: how many times `p` may pay 2 life for {U} of `c`, cast in `mode`: once for
    /// each Defiler (CR 118.8a), as long as they have the life and it still saves mana. It's an
    /// additional cost, so it goes with any way to cast the spell (CR 118.9d). 0 once they chose.
    pub(super) fn w4c_want10_payments(&self, p: PlayerId, c: ObjId, mode: CastMode) -> u8 {
        if self.w4c_want10.paying.as_ref().is_some_and(|k| k.card == c) || self.life_locked(p) {
            return 0;
        }
        let defilers = self
            .permanents(p)
            .filter(|&x| self.w4c_want10_ext(x).blue_permanents_pay_life_for_u && !self.lost_abilities(x))
            .count() as i32;
        if defilers == 0 || !self.w4c_want10_blue_permanent(c, mode) {
            return 0;
        }
        let life = self.players[p].life - self.w4c_want10_other_life(p, c, mode);
        let max = defilers.min(life / 2).clamp(0, 100) as u8;
        let cost = |n: u8| {
            let g = self.w4c_want10_if_paid(p, c, mode, n);
            g.spell_cost(p, c, mode, &[]).mana_value()
        };
        let mut n = 0;
        let mut now = if max > 0 { cost(0) } else { 0 };
        while n < max {
            let next = cost(n + 1);
            if next >= now {
                break; // no {U} left in the cost
            }
            (n, now) = (n + 1, next);
        }
        n
    }

    /// The game as `p` casts `c` having chosen to pay `n` times.
    fn w4c_want10_if_paid(&self, p: PlayerId, c: ObjId, mode: CastMode, n: u8) -> Game {
        let mut g = self.clone();
        g.players[p].life -= 2 * n as i32;
        g.w4c_want10.paying = Some(W4cWant10Paying {
            card: c,
            mode,
            times: n,
            max: n,
        });
        g
    }

    /// `mode_affordable` with a choice of payments (`w4c_want10_payments`) still to make: whether one
    /// of them leaves the spell affordable.
    pub(super) fn w4c_want10_affordable(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        payments: std::ops::RangeInclusive<u8>,
    ) -> bool {
        payments
            .rev() // the cheapest first
            .any(|n| self.w4c_want10_if_paid(p, c, mode, n).mode_affordable(p, c, mode))
    }

    /// `p` casts `c` in `mode`: asks about Defiler of Dreams' life first. False: nothing to ask, or
    /// it's answered.
    pub(super) fn w4c_want10_asks_life(&mut self, p: PlayerId, c: ObjId, mode: CastMode) -> bool {
        let max = self.w4c_want10_payments(p, c, mode);
        if max == 0 {
            return false;
        }
        self.w4c_want10.paying = Some(W4cWant10Paying {
            card: c,
            mode,
            times: 0,
            max,
        });
        self.w4c_want10_ask(c, p, W4cWant10Ask::LifeForBlue);
        true
    }

    /// The answer to `W4cWant10Ask::LifeForBlue`: asked again while another payment is possible, then
    /// the spell is cast.
    pub(super) fn w4c_want10_life_answered(&mut self, p: PlayerId, a: Action) {
        let Some(k) = self.w4c_want10.paying.as_mut() else {
            return self.give_priority(p);
        };
        if a == Action::Yes {
            k.times += 1;
        }
        let (c, mode) = (k.card, k.mode);
        if a == Action::Yes && k.times < k.max {
            return self.w4c_want10_ask(c, p, W4cWant10Ask::LifeForBlue);
        }
        self.cast(p, c, mode);
    }

    /// Someone gets priority: no spell is being cast (one given up while its costs were chosen).
    pub(super) fn w4c_want10_nothing_cast(&mut self) {
        self.w4c_want10.paying = None;
    }

    /// What Defiler of Dreams takes off `cost`, the cost of `c`: "This effect reduces only the amount
    /// of blue mana you pay."
    pub(super) fn w4c_want10_less_blue(&self, c: ObjId, cost: &mut ManaCost) {
        let paying = self.w4c_want10.paying.as_ref();
        for _ in 0..paying.filter(|k| k.card == c).map_or(0, |k| k.times) {
            if cost.colored[1] > 0 {
                cost.colored[1] -= 1;
            } else if let Some(k) = (0..10).find(|&k| cost.hybrid[k] > 0 && blue_pair(k)) {
                cost.hybrid[k] -= 1; // its {U} half chosen (CR 601.2b)
            } else if cost.twobrid[1] > 0 {
                cost.twobrid[1] -= 1;
            }
        }
    }

    /// The cost of `c` is fixed (CR 601.2f): the life goes with the mana.
    pub(super) fn w4c_want10_pay_life(&mut self, p: PlayerId, c: ObjId) {
        let Some(k) = self.w4c_want10.paying.take().filter(|k| k.card == c) else {
            return;
        };
        for _ in 0..k.times {
            self.pay_life(p, 2);
        }
    }

    /// Elspeth Conquers Death: how much more a noncreature spell of `p` costs.
    pub(super) fn w4c_want10_tax(&self, p: PlayerId) -> u8 {
        self.w4c_want10
            .taxes
            .iter()
            .filter(|e| e.0 != p && !(self.has_left(e.0) && self.turn >= e.2)) // CR 800.4m
            .map(|e| e.1)
            .fold(0, u8::saturating_add)
    }

    /// `active`'s turn began: what lasted until then is over.
    pub(super) fn w4c_want10_turn_began(&mut self, active: PlayerId) {
        self.w4c_want10.taxes.retain(|e| e.0 != active);
    }

    /// The +1/+1 counters ability `n` of `id` takes from its controller's creatures.
    fn w4c_want10_counter_cost(&self, id: ObjId, n: usize) -> Option<u8> {
        // The ability's own, so whatever has the ability pays it (Hazel's Brewmaster's Foods).
        let need = self.activated_of(id, n).w4c_want10_counters;
        (need > 0).then_some(need)
    }

    /// Whether `p` can remove the counters ability `n` of `id` asks for (true if it asks for none).
    pub(super) fn w4c_want10_cost_ok(&self, p: PlayerId, id: ObjId, n: usize) -> bool {
        self.w4c_want10_counter_cost(id, n).is_none_or(|need| {
            let have: i32 = self.creatures(p).map(|c| self.obj(c).counters.max(0)).sum();
            have >= need as i32
        })
    }

    /// `p` activates ability `n` of `id`: asks where its counters come from. False: it has no such cost.
    pub(super) fn w4c_want10_asks_counters(&mut self, p: PlayerId, id: ObjId, n: usize) -> bool {
        self.w4c_want10.cost = None;
        let Some(need) = self.w4c_want10_counter_cost(id, n) else {
            return false;
        };
        self.w4c_want10.cost = Some(W4cWant10Cost {
            player: p,
            source: id,
            ability: n,
            need,
            from: Vec::new(),
        });
        self.w4c_want10_ask(id, p, W4cWant10Ask::CounterFrom);
        true
    }

    /// The creatures with a +1/+1 counter that isn't picked yet.
    fn w4c_want10_counter_creatures(&self, p: PlayerId) -> Vec<ObjId> {
        let picked: &[ObjId] = self
            .w4c_want10
            .cost
            .as_ref()
            .map_or(&[][..], |k| k.from.as_slice());
        self.creatures(p)
            .filter(|&c| {
                let taken = picked.iter().filter(|&&x| x == c).count() as i32;
                self.obj(c).counters > taken
            })
            .collect()
    }

    /// The answer to `W4cWant10Ask::CounterFrom`, before the ability is activated.
    pub(super) fn w4c_want10_counter_picked(&mut self, player: PlayerId, a: Action) {
        let Some(mut k) = self.w4c_want10.cost.take() else {
            return self.give_priority(player);
        };
        let Action::Pick(c) = a else {
            return self.give_priority(k.player); // nothing was paid
        };
        k.from.push(c);
        let (p, id, n) = (k.player, k.source, k.ability);
        let done = k.from.len() >= k.need as usize;
        self.w4c_want10.cost = Some(k);
        if done {
            self.activate(p, id, n, None); // the counters go as its costs are paid
        } else {
            self.w4c_want10_ask(id, p, W4cWant10Ask::CounterFrom);
        }
    }

    /// The costs of ability `n` of `id` are paid: the counters picked go.
    pub(super) fn w4c_want10_pay_counters(&mut self, id: ObjId, n: usize) {
        let ours = |k: &W4cWant10Cost| (k.source, k.ability) == (id, n);
        if !self.w4c_want10.cost.as_ref().is_some_and(ours) {
            return;
        }
        for c in self.w4c_want10.cost.take().map_or(Vec::new(), |k| k.from) {
            self.obj_mut(c).counters -= 1;
        }
    }

    // ---- triggers ----

    /// Puts the lane's triggers of `p`'s permanents that `hit` accepts into the waiting list.
    fn w4c_want10_fire(
        &mut self,
        p: PlayerId,
        extra: Option<ObjId>,
        x: u8,
        hit: impl Fn(ObjId, W4cWant10When) -> bool,
    ) {
        for id in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(id) {
                continue;
            }
            let whens: Vec<When> = self.def_of(id).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if matches!(w, When::W4cWant10(k) if hit(id, k)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra,
                        x,
                        ..Game::casting(id, p)
                    });
                }
            }
        }
    }

    /// `id` entered the battlefield (`zone_triggers_once`).
    pub(super) fn w4c_want10_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        let t = self.types_of(id);
        self.w4c_want10_fire(p, None, 0, |x, k| {
            k == W4cWant10When::ThisOrYourLegendaryCreatureEnters && (x == id || (t.legendary && t.creature))
        });
    }

    /// `p` cast `card`, with mana value `mv`, in the mode `mode` (`CastMode::mode`).
    pub(super) fn w4c_want10_cast(&mut self, p: PlayerId, card: ObjId, mode: Option<u8>, mv: u32) {
        let t = self.w3ck_cast_types(card, mode);
        let blue = t.is_permanent() && self.colors_of(card)[1];
        let mv = if self.obj(card).face_down { 0 } else { mv }; // CR 708.2a
        self.w4c_want10_fire(p, Some(card), 0, |_, k| match k {
            W4cWant10When::YouCastBluePermanent => blue,
            W4cWant10When::YouCastCreatureManaValue(lo, hi) => t.creature && (lo..=hi).contains(&mv),
            _ => false,
        });
    }

    /// `p` scries `n`: they look at that many cards, or at their whole library. Scry 0 is no scry
    /// (CR 701.22b).
    pub(super) fn w4c_want10_scried(&mut self, p: PlayerId, n: u8) {
        if n == 0 {
            return;
        }
        let looked = self.players[p].library.len().min(n as usize) as u8;
        self.w4c_want10_fire(p, None, looked, |_, k| k == W4cWant10When::YouScry);
    }

    // ---- choices ----

    fn w4c_want10_ask(&mut self, source: ObjId, player: PlayerId, ask: W4cWant10Ask) {
        self.ask(
            player,
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cWant10Pick(ask),
            },
        );
    }

    /// `LpPbWhy::W4cWant10Pick`'s answers.
    pub(super) fn w4c_want10_legal(&self, player: PlayerId, ask: W4cWant10Ask) -> Vec<Action> {
        let picks = match ask {
            W4cWant10Ask::LifeForBlue => return self.w4c_want10_life_answers(player),
            W4cWant10Ask::Food => self.w4c_want10_foods(player),
            W4cWant10Ask::CounterFrom => self.w4c_want10_counter_creatures(player),
        };
        picks
            .into_iter()
            .map(Action::Pick)
            .chain(std::iter::once(Action::No))
            .collect()
    }

    /// `Yes` and `No`, each only if the spell can still be paid for after it.
    fn w4c_want10_life_answers(&self, p: PlayerId) -> Vec<Action> {
        let Some(k) = &self.w4c_want10.paying else {
            return vec![Action::No];
        };
        let ok = |n| self.w4c_want10_affordable(p, k.card, k.mode, n);
        let mut v = Vec::new();
        if ok(k.times + 1..=k.max) {
            v.push(Action::Yes);
        }
        if v.is_empty() || ok(k.times..=k.times) {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4c_want10_decide(
        &mut self,
        source: ObjId,
        player: PlayerId,
        ask: W4cWant10Ask,
        a: Action,
    ) {
        match ask {
            // `w4c_want10_counter_picked` and `w4c_want10_life_answered`, before this
            W4cWant10Ask::CounterFrom | W4cWant10Ask::LifeForBlue => {}
            W4cWant10Ask::Food => {
                if let Action::Pick(c) = a {
                    self.w4c_want10.foods.push(c);
                    if !self.w4c_want10_foods(player).is_empty() {
                        return self.w4c_want10_ask(source, player, ask);
                    }
                }
                self.w4c_want10_sacrifice_foods(source, player);
            }
        }
    }

    // ---- Campsite Cuisine ----

    /// The Foods `p` can sacrifice that aren't picked yet.
    fn w4c_want10_foods(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| {
                self.has_subtype(x, "Food")
                    && !self.cant_be_sacrificed(x)
                    && !self.w4c_want10.foods.contains(&x)
            })
            .collect()
    }

    /// The Foods picked are sacrificed, and "when you do" triggers with that X (CR 603.12).
    fn w4c_want10_sacrifice_foods(&mut self, source: ObjId, p: PlayerId) {
        let foods = std::mem::take(&mut self.w4c_want10.foods);
        if foods.is_empty() {
            return;
        }
        let x = foods.len().min(u8::MAX as usize) as u8;
        for f in foods {
            self.move_to(f, Zone::Graveyard);
            self.sacrificed(f, p);
        }
        let reflexive = self
            .def_of(source)
            .triggers
            .iter()
            .position(|t| t.when == When::Never);
        if let Some(n) = reflexive {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                x,
                ..Game::casting(source, p)
            });
        }
    }

    // ---- effects ----

    pub(super) fn w4c_want10_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cWant10Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cWant10Effect::GainLifePerColorlessPermanent => {
                let n = self
                    .permanents(p)
                    .filter(|&x| !self.colors_of(x).contains(&true))
                    .count() as i32;
                if n > 0 {
                    self.gain_life(p, n);
                }
            }
            W4cWant10Effect::ReturnExiledWithSacrificed => {
                // The ability went on the stack after its costs were paid, with the zone-change count
                // of the card the artifact became; what it exiled was noted with the one before.
                let Some(now) = item.source_zcc else {
                    return;
                };
                let ours = |e: &(ObjId, u32, ObjId, u32)| e.0 == src && e.1 + 1 == now;
                let cards: Vec<(ObjId, u32)> = self
                    .exiled_with
                    .iter()
                    .filter(|e| ours(e))
                    .map(|e| (e.2, e.3))
                    .collect();
                self.exiled_with.retain(|e| !ours(e));
                for (c, zcc) in cards {
                    if self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W4cWant10Effect::SacrificeXFoods => {
                self.w4c_want10.foods.clear();
                if !self.w4c_want10_foods(p).is_empty() {
                    self.w4c_want10_ask(src, p, W4cWant10Ask::Food);
                }
            }
            W4cWant10Effect::PumpTargets { n, keywords } => {
                for id in Game::w4c_want10_targets(item, legal) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let zcc = self.obj(id).zcc;
                        self.until_eot.push(Modifier {
                            obj: id,
                            zcc,
                            power: n,
                            toughness: n,
                            keywords,
                            dies: None,
                        });
                    }
                }
            }
            W4cWant10Effect::TaxOpponentsNoncreature(n) => {
                let entry = (p, n, self.next_turn_of(p));
                self.w4c_want10.taxes.push(entry);
            }
            W4cWant10Effect::BecomePrepared => {
                if self.still_same_source(item) {
                    self.become_prepared(src);
                }
            }
            W4cWant10Effect::TapTargets => {
                for id in Game::w4c_want10_targets(item, legal) {
                    if self.obj(id).zone == Zone::Battlefield {
                        self.become_tapped(id);
                    }
                }
            }
            W4cWant10Effect::LandAsBigAsYourLands(slot) => {
                let land = Game::slot_object(item, legal, slot);
                if let Some(id) = land.filter(|&x| self.obj(x).zone == Zone::Battlefield) {
                    let o = self.obj_mut(id);
                    o.animated = Some((0, 0)); // `w4c_want10_land_pt`
                    o.granted = o.granted.with(Keywords::HASTE);
                    let entry = (id, o.zcc, o.eot_creature);
                    self.w4c_want10_resized(id);
                    self.w4c_want10.lands.push(entry);
                }
            }
        }
    }

    /// The objects among `item`'s targets that are still legal.
    fn w4c_want10_targets(item: &StackItem, legal: &[bool]) -> Vec<ObjId> {
        (0..item.targets.len().min(legal.len()) as u8)
            .filter_map(|k| Game::slot_object(item, legal, k))
            .collect()
    }
}
