//! Push 4 core, lane leaves2: exiling triggers, triggers from the graveyard, entering triggers that
//! ask where the permanent came from, how often an ability was activated or resolved this turn, and
//! "becomes an X/X creature".
//!
//! - [`When::LaneW4cLv`] with a [`W4cLvWhen`]. What leaves the battlefield is lane p1's
//!   ([`super::w4c_p1`], `W4cP1Event::Exiled` and `DiesOrExiled`), whose events (`W4cP1State::event`)
//!   also batch "one or more" here.
//! - [`Effect::LaneW4cLv`] with a [`W4cLvEffect`].
//!
//! Everything is behind [`W4cLvState::on`], set only by a card that uses this lane (it turns lane p1's
//! on too).

use super::w3c_f::{W3cFPick, W3cFPickKind};
use super::w3c_g::W3cGEffect;
use super::w4c_p1::W4cP1Effect;
use super::*;
use crate::effect::RestrictedManaUse;

/// A list of effects run in order (one branch).
type Fx = &'static [Effect];

/// The lane's triggers ([`When::LaneW4cLv`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvWhen {
    /// "Whenever a [subtype] you control enters", for this card in your graveyard.
    InGraveyardSubtypeEnters(&'static str),
    /// "Whenever you attack with one or more legendary creatures", for this card in your graveyard.
    InGraveyardYouAttackWithLegendary,
    /// "Whenever a land you control enters from anywhere other than your hand".
    LandEntersNotFromHand,
    /// "Whenever a nontoken creature you control enters, if you didn't cast it from your hand", the
    /// source itself too: that creature is the trigger's `extra` and its zone-change count the amount.
    NontokenCreatureEntersNotCastFromHand,
    /// "Whenever one or more cards are put into exile from your hand or a spell or ability you control
    /// exiles one or more permanents from the battlefield": how many is the amount.
    CardsExiled,
    /// "Whenever you or a permanent you control becomes the target of a spell or ability an opponent
    /// controls": once for each of them (`W4cLvEffect::CounterItUnlessPays`).
    YouOrYoursTargetedByOpponent,
    /// "Whenever you roll a [this] or higher": once for each die, its result the amount.
    YouRollAtLeast(u32),
}

/// What a permanent's power and toughness become ([`W4cLvEffect::SourceBecomes`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvSize {
    /// The amount, such as a die's result.
    Amount,
    /// The loyalty counters on it as the ability resolves; they don't change later (CR 611.2c).
    Loyalty,
}

/// The lane's effects ([`Effect::LaneW4cLv`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvEffect {
    /// "Return this card from your graveyard to the battlefield", with `attacking` tapped and
    /// attacking what you choose (CR 508.4).
    ReturnSource { attacking: bool },
    /// "It gains [keywords] until your next turn": the creature that entered.
    ItGainsUntilYourNextTurn(Keywords),
    /// "If this is the `nth` time this ability has resolved this turn, `then`"; else `otherwise`.
    ByResolution { nth: u32, then: Fx, otherwise: Fx },
    /// "If this ability has been activated `times` or more times this turn", the source's trigger
    /// number `trigger` happens at the beginning of the next end step.
    IfActivatedAtNextEnd { times: u32, trigger: usize },
    /// "Sacrifice this creature", if it's still the same one and you control it (CR 701.21a).
    SacrificeSource,
    /// "Until end of turn, this becomes an X/X [subtypes] creature with [keywords]", and what it was.
    SourceBecomes {
        size: W4cLvSize,
        subtypes: &'static [&'static str],
        keywords: Keywords,
        artifact: bool,
    },
    /// "Put a loyalty counter on this for each creature [the player in the slot] controls."
    LoyaltyPerCreatureOf(u8),
    /// "Prevent all damage that would be dealt to this permanent this turn."
    PreventDamageToSource,
    /// "Exile all other permanents."
    ExileAllOthers,
    /// "Each opponent sacrifices a nonland permanent of their choice", all at once (CR 101.4).
    OpponentsSacrificeNonland,
    /// "Counter that spell or ability unless its controller pays {N}": what became a target.
    CounterItUnlessPays(u8),
    /// "Counter target activated or triggered ability", and with `destroy` "if a permanent's ability
    /// is countered this way, destroy that permanent".
    CounterAbility { slot: u8, destroy: bool },
    /// "Counter all abilities your opponents control."
    CounterOpponentsAbilities,
    /// "Add {R} (this many). Spend this mana only to cast instant or sorcery spells."
    RedForInstantsAndSorceries(u32),
    /// "Roll a six-sided die plus an additional six-sided die for each mana from Treasures spent to
    /// activate this ability" (the amount, `Game::w4clv_pushed`).
    RollD6PerTreasureMana,
    /// "Cumulative upkeep — Flip a coin."
    CumulativeUpkeepFlip,
    /// Flips this many coins (a cost); only what triggers on them follows.
    FlipCoins(u8),
    /// "Choose a number between 1 and 5. Flip that many coins. For each flip you win, draw a card. For
    /// each flip you lose, [this] deals 2 damage to you. If you won five flips this way, you may cast
    /// spells from your hand this turn without paying their mana costs."
    ChooseFlips,
    /// One of those flips was won.
    WonFlip,
    /// What those flips (this many) bring.
    AfterFlips(u8),
    /// "You may cast spells from your hand this turn without paying their mana costs."
    CastFromHandFreeThisTurn,
}

/// The lane's questions (`LpPbWhy::W4cLvPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cLvAsk {
    /// `Pick` the nonland permanent you sacrifice.
    SacrificeNonland,
    /// `Yes`: pay {1}; `No`: your spell or ability is countered.
    PayOrCountered,
    /// `ChoosePlayer` the opponent who chooses your ability's target.
    WhoChoosesTarget,
    /// `Amount` (1 to 5): how many coins you flip.
    HowManyFlips,
}

/// The choice in progress.
#[derive(Clone, Debug)]
pub struct W4cLvPick {
    options: Vec<ObjId>,
    /// The players still to choose, in turn order.
    left: Vec<PlayerId>,
    /// (Who sacrifices it, the permanent), so far.
    chosen: Vec<(PlayerId, ObjId)>,
    /// The player whose spell or ability it is.
    by: PlayerId,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cLvState {
    /// A card using this lane was added to the game (never cleared).
    pub on: bool,
    /// Activations: (source, its zone-change count, ability, turn, how many).
    activated: Vec<(ObjId, u32, usize, u32, u32)>,
    /// Resolutions: (source, its zone-change count, ability, turn, how many).
    resolved: Vec<(ObjId, u32, StackKind, u32, u32)>,
    /// `CardsExiled` triggers of one event: (source, trigger, event).
    exiled: Vec<(ObjId, usize, u64)>,
    /// All damage to these is prevented: (permanent, its zone-change count, turn).
    shielded: Vec<(ObjId, u32, u32)>,
    /// The choice in progress.
    pub pick: Option<W4cLvPick>,
    /// What `YouOrYoursTargetedByOpponent` triggers are about (their amount is the place here): the
    /// spell or ability, and the highest place on the stack it can have.
    targeting: Vec<(StackItem, usize)>,
    /// `W4cLvAsk::PayOrCountered`: the cost, and which of `targeting` it's about. (Not its place on the
    /// stack: other entries leave it with a player who concedes meanwhile.)
    paying: Option<(ManaCost, i32)>,
    /// `W4cLvAsk::WhoChoosesTarget`: who gets priority afterwards.
    chooser_then: PlayerId,
    /// Mana from Treasures in players' pools.
    treasure_pool: Vec<(PlayerId, ManaSource)>,
    /// Mana from Treasures spent on the ability of this source being activated.
    treasure_paid: Option<(ObjId, i32)>,
    /// A results table's modifier, added to the die being rolled.
    pub(super) roll_plus: u32,
    /// Flips won for `W4cLvEffect::ChooseFlips`.
    flips_won: u8,
    /// Players who may cast spells from their hands free this turn.
    free_this_turn: Vec<PlayerId>,
}

fn uses_lane(a: &Ability) -> bool {
    a.effects.iter().any(|e| {
        matches!(
            e,
            Effect::LaneW4cLv(_)
                | Effect::Emblem(EmblemKind::W4cLvCastFromGraveyard | EmblemKind::W4cLvAllButOneDamage)
        )
    })
}

/// The fewest Treasures among `units` (the mana, and whether it's a Treasure's) that pay for all of
/// `signets` (what each costs, one mana or none, and what it makes), in the best order: one's mana can pay
/// for the next. `None`: they can't be paid for.
fn treasures_needed(units: &[(ManaSource, bool)], signets: &[(ManaCost, [ManaSource; 2])]) -> Option<i32> {
    if signets.is_empty() {
        return Some(0);
    }
    let mut best: Option<i32> = None;
    for (k, (input, makes)) in signets.iter().enumerate() {
        if signets[..k].contains(&(*input, *makes)) {
            continue; // the same as an earlier one
        }
        let mut rest = signets.to_vec();
        rest.remove(k);
        let made = makes.iter().filter(|m| **m != ManaSource::default());
        let made: Vec<(ManaSource, bool)> = made.map(|&m| (m, false)).collect();
        if mana::pay(input, &[]).is_some() {
            // It costs nothing but the tap: best used first.
            return treasures_needed(&[units, &made[..]].concat(), &rest);
        }
        for (i, u) in units.iter().enumerate() {
            if units[..i].contains(u) || mana::pay(input, &[u.0]).is_none() {
                continue;
            }
            let mut left = units.to_vec();
            left.remove(i);
            left.extend(&made);
            if let Some(n) = treasures_needed(&left, &rest) {
                let n = n + i32::from(u.1);
                best = Some(best.map_or(n, |b| b.min(n)));
            }
            // With nothing but Treasures' mana, one of them has to pay.
            if best.is_some_and(|b| b <= i32::from(units.iter().all(|u| u.1))) {
                return best;
            }
        }
    }
    best
}

impl Game {
    /// Card `def` is in the game (`Game::w4cp1_note_def`); whether it uses this lane.
    pub(super) fn w4clv_note_def(&mut self, def: usize) -> bool {
        let d = &self.defs[def];
        let on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers
                .iter()
                .any(|t| matches!(t.when, When::LaneW4cLv(_)) || uses_lane(&t.ability))
                || f.spell.iter().any(uses_lane)
                || f.activated.iter().any(|a| uses_lane(&a.ability))
                || f.loyalty_abilities.iter().any(|(_, a)| uses_lane(a))
                || f.lp_pb.w4clv_megamorph
                || f.lp_pb.w4clv_opponent_targets.is_some()
        });
        if on && !self.w4lv.on {
            self.w4lv.on = true;
            self.w3cg.on = true; // every roll goes through lane G's
            self.w3ce.on = true; // Jaya's emblem
        }
        on
    }

    // ---- events ----

    /// The lane's triggers of `p`'s cards in `p`'s graveyard.
    fn w4clv_fire_in_graveyard(&mut self, p: PlayerId, happened: impl Fn(&Game, W4cLvWhen) -> bool) {
        for c in self.players[p].graveyard.clone() {
            for n in 0..self.def_of(c).triggers.len() {
                let When::LaneW4cLv(w) = self.def_of(c).triggers[n].when else {
                    continue;
                };
                if happened(self, w) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        source_zcc: Some(self.obj(c).zcc),
                        ..Game::casting(c, p)
                    });
                }
            }
        }
    }

    /// `id` entered the battlefield from `from` (`Game::zone_triggers`).
    pub(super) fn w4clv_entered(&mut self, id: ObjId, from: Zone) {
        let (o, types, token) = (self.obj(id), self.types_of(id), self.is_token(id));
        let (p, zcc) = (o.controller, o.zcc);
        // A token is created on the battlefield: it comes from no zone, so not from a hand.
        let yours = !token && o.owner == p;
        let from_your_hand = yours && from == Zone::Hand;
        let cast_from_your_hand = yours && from == Zone::Stack && o.from_hand;
        if types.land && !from_your_hand {
            self.fire(p, When::LaneW4cLv(W4cLvWhen::LandEntersNotFromHand), None);
        }
        if types.creature && !token && !cast_from_your_hand {
            let before = self.triggered.len();
            let when = W4cLvWhen::NontokenCreatureEntersNotCastFromHand;
            self.fire(p, When::LaneW4cLv(when), None);
            for t in &mut self.triggered[before..] {
                t.extra = Some(id);
                t.amount = zcc as i32;
            }
        }
        self.w4clv_fire_in_graveyard(
            p,
            |g, w| matches!(w, W4cLvWhen::InGraveyardSubtypeEnters(s) if g.has_subtype(id, s)),
        );
    }

    /// Attackers were declared. (After `attack_triggers_again`: Windcrag Siege's is only for the triggers
    /// "of a permanent you control", and these are of cards in a graveyard.)
    pub(super) fn w4clv_attackers_declared(&mut self) {
        let attackers = self.combat.as_ref().map_or(Vec::new(), |c| c.attackers.clone());
        if attackers
            .iter()
            .any(|&a| self.types_of(a).creature && self.types_of(a).legendary)
        {
            self.w4clv_fire_in_graveyard(self.active, |_, w| {
                w == W4cLvWhen::InGraveyardYouAttackWithLegendary
            });
        }
    }

    /// A permanent is exiled from the battlefield (`Game::w4cp1_leaving`). It's by a spell or ability
    /// while one resolves; a cost or a state-based action exiles in no one's name.
    pub(super) fn w4clv_permanent_exiled(&mut self) {
        if let Some(p) = self.resolving.as_ref().map(|r| r.item.controller) {
            self.w4clv_cards_exiled(p);
        }
    }

    /// One more card for `p`'s `CardsExiled` triggers (from `p`'s hand, or by `p`'s spell or ability):
    /// one trigger for each event, which counts them.
    pub(super) fn w4clv_cards_exiled(&mut self, p: PlayerId) {
        let event = self.w4p1.event;
        self.w4lv.exiled.retain(|e| e.2 == event);
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            for n in 0..self.def_of(x).triggers.len() {
                if self.def_of(x).triggers[n].when != When::LaneW4cLv(W4cLvWhen::CardsExiled) {
                    continue;
                }
                let kind = StackKind::Trigger(n);
                if self.w4lv.exiled.contains(&(x, n, event)) {
                    let mut waiting = self.triggered.iter_mut().rev();
                    if let Some(t) = waiting.find(|t| t.source == x && t.kind == kind) {
                        t.amount += 1;
                        continue;
                    }
                }
                self.w4lv.exiled.push((x, n, event));
                self.triggered.push(StackItem {
                    kind,
                    amount: 1,
                    source_zcc: Some(self.obj(x).zcc),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Ability `n` of `id` is being activated (`Game::snapshot_activated`).
    pub(super) fn w4clv_activated(&mut self, id: ObjId, n: usize) {
        let (zcc, turn) = (self.obj(id).zcc, self.turn);
        self.w4lv.treasure_paid = None;
        self.w4lv.activated.retain(|e| e.3 == turn);
        match self
            .w4lv
            .activated
            .iter_mut()
            .find(|e| (e.0, e.1, e.2) == (id, zcc, n))
        {
            Some(e) => e.4 += 1,
            None => self.w4lv.activated.push((id, zcc, n, turn, 1)),
        }
    }

    /// Whether damage to `target` is prevented.
    pub(super) fn w4clv_prevents(&self, target: Target) -> bool {
        let Target::Object(id) = target else {
            return false;
        };
        self.w4lv.shielded.contains(&(id, self.obj(id).zcc, self.turn))
    }

    /// `item`, a spell or ability, has its targets (`Game::ward_check`).
    pub(super) fn w4clv_targeted(&mut self, item: &StackItem) {
        let when = When::LaneW4cLv(W4cLvWhen::YouOrYoursTargetedByOpponent);
        let about_one = |i: &StackItem| {
            let StackKind::Trigger(n) = i.kind else {
                return false;
            };
            self.def_of(i.source)
                .triggers
                .get(n)
                .is_some_and(|t| t.when == when)
        };
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        if !self
            .items
            .iter()
            .chain(&self.triggered)
            .chain(resolving)
            .any(about_one)
        {
            self.w4lv.targeting.clear(); // no trigger needs them any more
        }
        let mut seen: Vec<Chosen> = Vec::new();
        for &t in &item.targets {
            let whose = match t {
                Chosen::Player(q) => q,
                Chosen::Object(x, _) if self.obj(x).zone == Zone::Battlefield => self.obj(x).controller,
                Chosen::Object(..) => continue,
            };
            if whose == item.controller || seen.contains(&t) {
                continue;
            }
            seen.push(t); // once, even if it's the target twice
            let before = self.triggered.len();
            self.fire(whose, when, None);
            if self.triggered.len() > before {
                let mut about = item.clone();
                about.source_zcc = about.source_zcc.or(Some(self.obj(item.source).zcc));
                let n = self.w4lv.targeting.len() as i32;
                self.w4lv.targeting.push((about, self.items.len()));
                for t in &mut self.triggered[before..] {
                    t.amount = n;
                }
            }
        }
    }

    /// Where that spell or ability is on the stack now: the entry equal to it, or (its targets or
    /// controller changed since) the one that's otherwise the same. Entries only ever move down.
    fn w4clv_locate(&self, n: i32) -> Option<usize> {
        let (it, at) = self.w4lv.targeting.get(n as usize)?;
        let alike = |i: &StackItem| {
            StackItem {
                targets: it.targets.clone(),
                division: it.division.clone(),
                controller: it.controller,
                ..i.clone()
            } == *it
        };
        let below = || self.items.iter().enumerate().take(at + 1).rev();
        below()
            .find(|(_, i)| *i == it)
            .or_else(|| below().find(|(_, i)| alike(i)))
            .map(|(n, _)| n)
    }

    /// Counters the entry at this place on the stack (CR 701.6a). Returns whether it did.
    fn w4clv_counter(&mut self, at: usize) -> bool {
        if self.grpc.on && self.grpc11_nothing_countered() {
            return false; // Spider-Punk (game/gr_pc11.rs)
        }
        let (source, spell) = (self.items[at].source, self.items[at].kind == StackKind::Spell);
        if spell && self.uncounterable(source) {
            return false;
        }
        let gone = self.items.remove(at);
        if spell {
            self.leave_stack(source, gone.flashback);
            if !self.lppa.watch.is_empty() {
                if let Some(k) = self.resolving.as_ref().map(|r| r.item.controller) {
                    self.lppa_countered(k); // Baral (game/lp_pa.rs)
                }
            }
        }
        self.events.push(Event::Fizzled { source });
        true
    }

    /// `LpPdCheck::W4cLvAbilityOfArtifactOrEnchantment`: the ability meant is of an artifact or
    /// enchantment source (what it is or last was, CR 113.7a). A dungeon's room, the initiative and the
    /// monarch have none.
    pub(super) fn w4clv_artifact_or_enchantment_source(&self, x: ObjId) -> bool {
        let no_card = |n: usize| {
            matches!(
                self.items[n].kind,
                StackKind::Room { .. } | StackKind::InitiativeVenture | StackKind::MonarchDraw
            )
        };
        let t = self.types_of(x);
        (t.artifact || t.enchantment) && self.ability_on_stack(x).is_some_and(|n| !no_card(n))
    }

    /// `id` was turned face up for its morph cost: megamorph (CR 702.37b) puts a +1/+1 counter on it
    /// as it's turned.
    pub(super) fn w4clv_unmorphed(&mut self, id: ObjId) {
        if self.def_of(id).lp_pb.w4clv_megamorph {
            self.add_counters(id, 1);
        }
    }

    // ---- dice, coins, Treasures ----

    /// `p` rolled these (`Game::w3cg_roll`).
    pub(super) fn w4clv_rolled(&mut self, p: PlayerId, rolls: &[u32]) {
        let plus = std::mem::take(&mut self.w4lv.roll_plus);
        for r in rolls.iter().map(|r| r + plus) {
            for x in self.permanents(p).collect::<Vec<_>>() {
                if self.lost_abilities(x) {
                    continue;
                }
                for n in 0..self.def_of(x).triggers.len() {
                    let w = self.def_of(x).triggers[n].when;
                    if matches!(w, When::LaneW4cLv(W4cLvWhen::YouRollAtLeast(k)) if r >= k) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            amount: r as i32,
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// A Treasure was tapped for this mana, now in `p`'s pool.
    pub(super) fn w4clv_treasure_mana(&mut self, id: ObjId, p: PlayerId, m: ManaSource) {
        if self.has_subtype(id, "Treasure") {
            self.w4lv.treasure_pool.push((p, m));
        }
    }

    /// How much of the mana like `m` in `p`'s pool is from Treasures, after dropping what has gone.
    fn w4clv_treasure_in_pool(&mut self, p: PlayerId, m: ManaSource, most: usize) -> usize {
        let mut n = 0;
        self.w4lv.treasure_pool.retain(|&e| {
            n += usize::from(e == (p, m));
            e != (p, m) || n <= most
        });
        n.min(most)
    }

    /// The pools were emptied as a step ended.
    pub(super) fn w4clv_pools_emptied(&mut self) {
        for (p, m) in self.w4lv.treasure_pool.clone() {
            let left = self.players[p].pool.iter().filter(|&&x| x == m).count();
            self.w4clv_treasure_in_pool(p, m, left);
        }
    }

    /// Mana number `i` of `p`'s pool is about to pay for `spell`. Among equal mana, a Treasure's goes
    /// to abilities first and to spells last.
    pub(super) fn w4clv_pool_spent(&mut self, p: PlayerId, i: usize, spell: PayFor) {
        let m = self.players[p].pool[i];
        let there = self.players[p].pool.iter().filter(|&&x| x == m).count();
        if self.w4clv_treasure_in_pool(p, m, there) == 0 {
            return;
        }
        if let PayFor::Ability(source) = spell {
            self.w4clv_treasure_paid(source);
            if let Some(k) = self.w4lv.treasure_pool.iter().position(|&e| e == (p, m)) {
                self.w4lv.treasure_pool.remove(k);
            }
        } else {
            self.w4clv_treasure_in_pool(p, m, there - 1);
        }
    }

    /// Mana number `paid` of `all` is about to pay for `spell` through the Signets and the like in `used`
    /// (`Game::paid_mana_plan`). What pays for theirs isn't spent on `spell` (CR 605.3a): as few Treasures
    /// as can be do that, and they're taken off the count here.
    pub(super) fn w4clv_signets_fed(
        &mut self,
        (p, spell): (PlayerId, PayFor),
        used: &[ObjId],
        all: &[(Option<ObjId>, ManaSource)],
        paid: &[usize],
    ) {
        let PayFor::Ability(source) = spell else {
            return;
        };
        let pool = self.players[p].pool.clone();
        let mut floating: Vec<ManaSource> = Vec::new();
        let mut units: Vec<(ManaSource, bool)> = Vec::new();
        for &i in paid {
            let (id, m) = all[i];
            let treasure = match id {
                Some(x) => self.has_subtype(x, "Treasure"),
                None if i < pool.len() => {
                    // Among equal mana, a Treasure's goes first (`w4clv_pool_spent`).
                    let there = pool.iter().filter(|&&x| x == m).count();
                    let before = floating.iter().filter(|&&x| x == m).count();
                    floating.push(m);
                    before < self.w4clv_treasure_in_pool(p, m, there)
                }
                None => continue, // made by one of them
            };
            units.push((m, treasure));
        }
        let mut signets = Vec::new();
        for &f in used {
            if let Some((input, mut makes)) = self.def_of(f).paid_mana {
                if self.grpd.on && self.def_of(f).gr_pd.commander_identity_mana {
                    makes = [self.grpd_palace_output(p), ManaSource::default()];
                }
                signets.push((input, makes));
            }
        }
        let fed = treasures_needed(&units, &signets).unwrap_or(0);
        if fed > 0 {
            self.w4lv.treasure_paid = Some((source, -fed));
        }
    }

    /// One mana from a Treasure pays for an ability of `source`.
    pub(super) fn w4clv_treasure_paid(&mut self, source: ObjId) {
        let before = self
            .w4lv
            .treasure_paid
            .filter(|e| e.0 == source)
            .map_or(0, |e| e.1);
        self.w4lv.treasure_paid = Some((source, before + 1));
    }

    /// `item` goes on the stack: with `RollD6PerTreasureMana` its amount is the mana from Treasures
    /// spent on it. None was spent on a copy.
    pub(super) fn w4clv_pushed(&mut self, item: &mut StackItem) {
        if !matches!(item.kind, StackKind::Activated(_)) {
            return;
        }
        let rolls = Effect::LaneW4cLv(W4cLvEffect::RollD6PerTreasureMana);
        if self.ability_of(item).effects.contains(&rolls) {
            let paid = self.w4lv.treasure_paid.take().filter(|e| e.0 == item.source);
            item.amount = paid.map_or(0, |e| e.1);
        }
    }

    /// Who chooses the targets of `item`, a trigger with "of an opponent's choice".
    pub(super) fn w4clv_target_chooser(&self, item: &StackItem) -> Option<PlayerId> {
        let StackKind::Trigger(n) = item.kind else {
            return None;
        };
        if self.def_of(item.source).lp_pb.w4clv_opponent_targets != Some(n) {
            return None;
        }
        let chosen = item.about.filter(|&q| !self.has_left(q));
        chosen.or_else(|| self.opponents(item.controller).next())
    }

    /// The next trigger's target is of an opponent's choice, and there are several opponents: asks its
    /// controller which one. Returns whether it asked.
    pub(super) fn w4clv_asks_chooser(&mut self, then: PlayerId) -> bool {
        let Some(item) = self.triggered.first() else {
            return false;
        };
        let (source, p, open) = (item.source, item.controller, item.about.is_none());
        if !open || self.w4clv_target_chooser(item).is_none() || self.opponents(p).count() < 2 {
            return false;
        }
        self.w4lv.chooser_then = then;
        self.w4clv_ask(p, source, W4cLvAsk::WhoChoosesTarget);
        self.decision.is_some()
    }

    /// A player conceded while `q` chose the target of a trigger with "of an opponent's choice". If its
    /// controller left, it's gone (CR 800.4a); if `q` left, its controller chooses another opponent (CR
    /// 800.4g). Returns whether the game went on.
    fn w4clv_chooser_left(&mut self, q: PlayerId) -> bool {
        let Some(item) = self.choosing.as_ref().map(|c| &c.item) else {
            return false;
        };
        let gone = self.has_left(item.controller);
        if self.w4clv_target_chooser(item).is_none() || !(gone || self.has_left(q)) {
            return false;
        }
        let Some(c) = self.choosing.take() else {
            return false;
        };
        if !gone {
            let again = StackItem {
                about: None,
                targets: Vec::new(),
                ..c.item
            };
            self.triggered.insert(0, again); // it was the next one to go on the stack
            self.triggered_scanned += 1;
        }
        self.give_priority(c.then);
        true
    }

    /// The answer to that: back to putting triggers on the stack.
    pub(super) fn w4clv_chooser_chosen(&mut self, a: Action) {
        if let (Action::ChoosePlayer(q), Some(t)) = (a, self.triggered.first_mut()) {
            t.about = Some(q);
        }
        self.give_priority(self.w4lv.chooser_then);
    }

    /// A turn begins: "this turn" is over.
    pub(super) fn w4clv_turn_began(&mut self) {
        for p in std::mem::take(&mut self.w4lv.free_this_turn) {
            let emblem = self.lppa.cast_from_hand_free_emblems.iter().any(|e| e.0 == p);
            self.lppa.cast_from_hand_free[p] = emblem;
        }
    }

    // ---- emblems ----

    /// Jaya Ballard: "You may cast instant and sorcery spells from your graveyard."
    pub(super) fn w4clv_casts_from_graveyard(&self, p: PlayerId) -> bool {
        let kind = EmblemKind::W4cLvCastFromGraveyard;
        self.emblems.iter().any(|e| e.0 == p && e.1 == kind)
    }

    /// Ajani Steadfast: "If a source would deal damage to you or a planeswalker you control, prevent
    /// all but 1 of that damage." The affected player orders the ways to change damage (CR 616.1);
    /// nothing is better for them than this one after the increases and before the other shields, so
    /// that's where it is.
    pub(super) fn w4clv_all_but_one(&self, target: Target, amount: i32) -> i32 {
        let p = match target {
            Target::Player(p) => p,
            Target::Object(x) if self.types_of(x).planeswalker => self.obj(x).controller,
            Target::Object(_) => return amount,
        };
        let kind = EmblemKind::W4cLvAllButOneDamage;
        if self.emblems.iter().any(|e| e.0 == p && e.1 == kind) {
            amount.min(1)
        } else {
            amount
        }
    }

    /// `StaticCondition::W4cLvCountersAtLeast`: the counters on `id`, whatever their kind.
    pub(super) fn w4clv_counters(&self, id: ObjId) -> i32 {
        self.w3ch_counters(id).iter().map(|e| e.1).sum()
    }

    // ---- effects ----

    /// Runs `effects` next, before the rest of what's resolving.
    fn w4clv_next(&mut self, effects: Fx) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// The source of `item`, if it's still the same permanent on the battlefield (CR 400.7).
    fn w4clv_source(&self, item: &StackItem) -> Option<ObjId> {
        let here = self.obj(item.source).zone == Zone::Battlefield && self.still_same_source(item);
        here.then_some(item.source)
    }

    pub(super) fn w4clv_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cLvEffect) {
        let (src, p, turn) = (item.source, item.controller, self.turn);
        match e {
            W4cLvEffect::ReturnSource { attacking } => {
                if self.obj(src).zone == Zone::Graveyard && self.still_same_source(item) {
                    self.w4clv_return(src, p, attacking);
                }
            }
            W4cLvEffect::ItGainsUntilYourNextTurn(keywords) => {
                let same = |c: &ObjId| {
                    self.obj(*c).zone == Zone::Battlefield && self.obj(*c).zcc as i32 == item.amount
                };
                if let Some(c) = item.extra.filter(same) {
                    let zcc = self.obj(c).zcc;
                    self.until_your_next_turn.push((c, zcc, keywords, p));
                }
            }
            W4cLvEffect::ByResolution { nth, then, otherwise } => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                self.w4lv.resolved.retain(|e| e.3 == turn);
                let mut before = self.w4lv.resolved.iter_mut();
                let n = match before.find(|e| (e.0, e.1) == (src, zcc) && e.2 == item.kind) {
                    Some(e) => {
                        e.4 += 1;
                        e.4
                    }
                    None => {
                        self.w4lv.resolved.push((src, zcc, item.kind, turn, 1));
                        1
                    }
                };
                self.w4clv_next(if n == nth { then } else { otherwise });
            }
            W4cLvEffect::IfActivatedAtNextEnd { times, trigger } => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let enough = self.w4lv.activated.iter().any(|e| {
                    (e.0, e.1, e.3) == (src, zcc, turn)
                        && item.kind == StackKind::Activated(e.2)
                        && e.4 >= times
                });
                if enough {
                    self.w4cp1_effect(item, legal, W4cP1Effect::AtNextEndStep(trigger));
                }
            }
            W4cLvEffect::SacrificeSource => {
                let yours = |&c: &ObjId| self.obj(c).controller == p && !self.cant_be_sacrificed(c);
                if let Some(c) = self.w4clv_source(item).filter(yours) {
                    self.move_to(c, Zone::Graveyard);
                    self.sacrificed(c, p);
                }
            }
            W4cLvEffect::SourceBecomes {
                size,
                subtypes,
                keywords,
                artifact,
            } => {
                let Some(c) = self.w4clv_source(item) else {
                    return;
                };
                let x = match size {
                    W4cLvSize::Amount => item.amount,
                    W4cLvSize::Loyalty => self.obj(c).loyalty,
                };
                let becomes = Effect::BecomeCreatureUntilEotWith {
                    power: x,
                    toughness: x,
                    subtypes,
                    keywords,
                    colors: None,
                    artifact,
                    all_creature_types: false,
                };
                self.run_effect(item, legal, becomes);
            }
            W4cLvEffect::LoyaltyPerCreatureOf(slot) => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let n = self.creatures(q).count() as i32;
                if n > 0 && self.w4clv_source(item).is_some() {
                    self.run_effect(item, legal, Effect::LoyaltySelf(n));
                }
            }
            W4cLvEffect::PreventDamageToSource => {
                if let Some(c) = self.w4clv_source(item) {
                    self.w4lv.shielded.retain(|e| e.2 == turn);
                    self.w4lv.shielded.push((c, self.obj(c).zcc, turn));
                }
            }
            W4cLvEffect::ExileAllOthers => {
                let kept = self.w4clv_source(item);
                let others = self.battlefield.iter().copied().filter(|&x| Some(x) != kept);
                let all: Vec<ObjId> = others.collect();
                for x in all {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Exile);
                    }
                }
            }
            W4cLvEffect::OpponentsSacrificeNonland => {
                self.w4clv_sacrifices(W4cLvPick {
                    options: Vec::new(),
                    left: self.opponents(p).collect(),
                    chosen: Vec::new(),
                    by: p,
                });
            }
            e => self.w4clv_more(item, legal, e),
        }
    }

    /// The rest of the lane's effects.
    fn w4clv_more(&mut self, item: &StackItem, legal: &[bool], e: W4cLvEffect) {
        let (src, p) = (item.source, item.controller);
        match e {
            W4cLvEffect::CounterItUnlessPays(n) => {
                let Some(at) = self.w4clv_locate(item.amount) else {
                    return;
                };
                let (against, payer) = (self.items[at].source, self.items[at].controller);
                if self.items[at].kind == StackKind::Spell && self.uncounterable(against) {
                    return;
                }
                let cost = ManaCost {
                    generic: n,
                    ..ManaCost::default()
                };
                // `counter_from` counters its source's topmost entry: fine if that's this one.
                if self.items.iter().rposition(|i| i.source == against) == Some(at) {
                    return self.ask(payer, Decision::PayOrCountered { cost, against });
                }
                self.w4lv.paying = Some((cost, item.amount));
                self.w4clv_ask(payer, against, W4cLvAsk::PayOrCountered);
            }
            W4cLvEffect::CounterAbility { slot, destroy } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let Some(at) = self.ability_on_stack(x) else {
                    return;
                };
                let same = self.obj(x).zone == Zone::Battlefield && self.still_same_source(&self.items[at]);
                if self.w4clv_counter(at) && destroy && same {
                    self.run_effect(item, legal, Effect::Destroy(slot));
                }
            }
            W4cLvEffect::CounterOpponentsAbilities => {
                for at in (0..self.items.len()).rev() {
                    let i = &self.items[at];
                    let ability = !matches!(i.kind, StackKind::Spell | StackKind::SpellCopy);
                    if ability && i.controller != p {
                        self.w4clv_counter(at);
                    }
                }
            }
            W4cLvEffect::RedForInstantsAndSorceries(n) => {
                let red = [false, false, false, true, false];
                self.add_restricted_mana(p, RestrictedManaUse::W4cLvInstantOrSorcery, red, n);
            }
            W4cLvEffect::RollD6PerTreasureMana => {
                self.w3cg_roll(p, 1 + item.amount.max(0) as usize, 6);
            }
            W4cLvEffect::CumulativeUpkeepFlip => {
                if self.w4clv_source(item).is_none() {
                    return;
                }
                self.obj_mut(src).kind_counters += 1; // an age counter
                self.counters_placed(p, 1);
                let age = self.obj(src).kind_counters.clamp(0, 255) as u8;
                if let Some(r) = self.resolving.as_mut() {
                    let flips = Effect::LaneW4cLv(W4cLvEffect::FlipCoins(age));
                    r.remaining.push_front(flips);
                }
                self.lppc.on_no = Some(Effect::LaneW4cLv(W4cLvEffect::SacrificeSource));
                self.ask(p, Decision::May);
            }
            W4cLvEffect::FlipCoins(n) => {
                const FLIP: Fx = &[Effect::LaneW3cG(W3cGEffect::Flip { win: &[], lose: &[] })];
                for _ in 0..n {
                    self.w4clv_next(FLIP);
                }
            }
            W4cLvEffect::ChooseFlips => {
                self.w4lv.flips_won = 0;
                self.w4clv_ask(p, src, W4cLvAsk::HowManyFlips);
            }
            W4cLvEffect::WonFlip => self.w4lv.flips_won += 1,
            W4cLvEffect::AfterFlips(n) => {
                let won = std::mem::take(&mut self.w4lv.flips_won);
                let Some(r) = self.resolving.as_mut() else {
                    return;
                };
                if won == 5 {
                    let free = Effect::LaneW4cLv(W4cLvEffect::CastFromHandFreeThisTurn);
                    r.remaining.push_front(free);
                }
                for _ in won..n {
                    r.remaining.push_front(Effect::Damage {
                        amount: 2,
                        kicked: None,
                        to: Recipient::You,
                    });
                }
                if won > 0 {
                    r.remaining.push_front(Effect::Draw {
                        who: Who::You,
                        n: won,
                    });
                }
            }
            W4cLvEffect::CastFromHandFreeThisTurn => {
                self.lppa.cast_from_hand_free[p] = true;
                self.w4lv.free_this_turn.push(p);
            }
            _ => {}
        }
    }

    /// The card `c` returns from `p`'s graveyard to the battlefield. Attacking, `p` chooses which
    /// player, planeswalker or battle (asked if there's more than one).
    fn w4clv_return(&mut self, c: ObjId, p: PlayerId, attacking: bool) {
        if !attacking {
            return self.move_to_under(c, p);
        }
        if self.combat.is_none() {
            self.move_to_under(c, p); // no combat any more: just tapped (CR 508.4)
            if self.obj(c).zone == Zone::Battlefield {
                self.obj_mut(c).tapped = true;
            }
            return;
        }
        let (players, cards) = self.w3cf_attackable(p);
        if let ([only], []) = (&players[..], &cards[..]) {
            let only = *only;
            return self.w3cf_enter_attacking(p, c, only, None);
        }
        self.w3cf_ask(W3cFPick {
            cards,
            players,
            no: false,
            rest: vec![c],
            ..W3cFPick::new(W3cFPickKind::AttackWhat, c, p)
        });
    }

    // ---- choices ----

    fn w4clv_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cLvAsk) {
        let why = LpPbWhy::W4cLvPick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// Whether `q` can still sacrifice `c`: what a player who left owned is gone, and what they only
    /// controlled went back to its owner (CR 800.4a, 701.21a).
    fn w4clv_still(&self, q: PlayerId, c: ObjId) -> bool {
        self.obj(c).zone == Zone::Battlefield && self.obj(c).controller == q
    }

    /// Asks the next player what they sacrifice; once all have chosen, it's sacrificed together.
    fn w4clv_sacrifices(&mut self, mut k: W4cLvPick) {
        while !k.left.is_empty() {
            let q = k.left.remove(0);
            k.options = self
                .permanents(q)
                .filter(|&x| !self.types_of(x).land && !self.cant_be_sacrificed_by(x, k.by))
                .collect();
            match k.options[..] {
                [] => {}
                [only] => k.chosen.push((q, only)),
                _ => {
                    let source = self.resolving.as_ref().map_or(k.options[0], |r| r.item.source);
                    self.w4lv.pick = Some(k);
                    return self.w4clv_ask(q, source, W4cLvAsk::SacrificeNonland);
                }
            }
        }
        k.chosen.retain(|&(q, c)| self.w4clv_still(q, c));
        for &(_, c) in &k.chosen {
            self.move_to(c, Zone::Graveyard);
        }
        for (q, c) in k.chosen {
            self.sacrificed(c, q);
        }
    }

    /// A player conceded while `q` was asked something (`Game::after_concede`). If that was one of this
    /// lane's questions that can't stay as it is, the game goes on from here. Returns whether it did.
    pub(super) fn w4clv_conceded(&mut self, q: PlayerId) -> bool {
        if matches!(self.pending, Pending::ChooseTarget(_)) {
            return self.w4clv_chooser_left(q);
        }
        let Some(mut k) = self.w4lv.pick.take() else {
            return false;
        };
        k.options.retain(|&x| self.w4clv_still(q, x));
        if !self.has_left(q) && !k.options.is_empty() {
            self.w4lv.pick = Some(k); // they still have something to choose
            return false;
        }
        // The others still choose, and then all of it is sacrificed (CR 101.4).
        self.decision = None;
        self.w4clv_sacrifices(k);
        if self.decision.is_none() {
            if self.resolving.is_some() {
                self.continue_resolving();
            }
            if self.pending.player().is_some_and(|x| self.has_left(x)) {
                self.give_priority(q);
            }
        }
        true
    }

    pub(super) fn w4clv_legal(&self, player: PlayerId, ask: W4cLvAsk) -> Vec<Action> {
        match ask {
            W4cLvAsk::SacrificeNonland => {
                let options = self.w4lv.pick.iter().flat_map(|k| &k.options);
                options.copied().map(Action::Pick).collect()
            }
            W4cLvAsk::PayOrCountered => {
                let mut v = vec![Action::No];
                if let Some((cost, _)) = &self.w4lv.paying {
                    if self.can_pay(player, cost, None) {
                        v.insert(0, Action::Yes);
                    }
                }
                v
            }
            W4cLvAsk::WhoChoosesTarget => self.opponents(player).map(Action::ChoosePlayer).collect(),
            W4cLvAsk::HowManyFlips => (1..=5).map(Action::Amount).collect(),
        }
    }

    pub(super) fn w4clv_decide(&mut self, player: PlayerId, ask: W4cLvAsk, a: Action) {
        match (ask, a) {
            (W4cLvAsk::SacrificeNonland, a) => {
                let Some(mut k) = self.w4lv.pick.take() else {
                    return;
                };
                if let Action::Pick(c) = a {
                    k.chosen.push((player, c));
                }
                self.w4clv_sacrifices(k);
            }
            (W4cLvAsk::PayOrCountered, a) => {
                let Some((cost, n)) = self.w4lv.paying.take() else {
                    return;
                };
                if a == Action::Yes {
                    self.pay_mana(player, &cost, None);
                } else if let Some(at) = self.w4clv_locate(n) {
                    self.w4clv_counter(at);
                }
            }
            (W4cLvAsk::HowManyFlips, Action::Amount(n)) => {
                const FLIP: Fx = &[Effect::LaneW3cG(W3cGEffect::Flip {
                    win: &[Effect::LaneW4cLv(W4cLvEffect::WonFlip)],
                    lose: &[],
                })];
                if let Some(r) = self.resolving.as_mut() {
                    let after = Effect::LaneW4cLv(W4cLvEffect::AfterFlips(n));
                    r.remaining.push_front(after);
                }
                for _ in 0..n {
                    self.w4clv_next(FLIP);
                }
            }
            _ => {} // `WhoChoosesTarget`: `w4clv_chooser_chosen`
        }
    }
}
