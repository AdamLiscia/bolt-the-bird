//! Lane PC: the pieces DonSpider's Hoo'se Turn is it? (NL 487) needs. Each is reached only through
//! its own effect, `When` or `CardDef::lp_pc` flag, so every other card plays as before.
//!
//! - Ghostway's "exile each creature you control" until the next end step
//!   ([`LpPcEffect::ExileYourCreaturesReturnAtEnd`], CR 603.7).
//! - Desecration Demon's "any opponent may sacrifice a creature": `Decision::May` to each opponent
//!   in turn order from the active player (CR 101.4) until one does; `LpPcState::on_no` carries
//!   the chain past a `No`.
//! - Shakedown Heavy's "defending player may have you draw" (`Decision::May` to that player; CR
//!   506.4 removes it from combat).
//! - Egon, God of Death's upkeep, Phyrexian Soulgorger's "Cumulative upkeep—Sacrifice a creature"
//!   (CR 702.24a; age counters are `Object::kind_counters`).
//! - Woolly Razorback's ice counters (`Object::kind_counters`): defender and no combat damage while
//!   it has one.
//! - Lupine Prototype's and Relic Golem's "can't attack or block unless" (CR 508.1c, 509.1b).
//! - Nyxathid's chosen opponent (CR 614.12: chosen as it enters; two players: the opponent, no
//!   question) and -1/-1 per card in their hand (CR 613.4c).
//! - Disguise (CR 702.168): a face-down Hunted Bonebrute has ward {2}; casting and turning it face
//!   up are morph's.
//! - Traxos's "whenever you cast a historic spell" (`When::LpPcYouCastHistoric`, CR 700.6).

use super::*;
use crate::card::ChaosHook;
use crate::effect::LpPcEffect;

/// Lane PC's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpPcState {
    /// What a `No` to the pending `Decision::May` runs instead of ending the ability (Desecration
    /// Demon's next opponent, Phyrexian Soulgorger's sacrifice). Cleared by either answer.
    pub on_no: Option<Effect>,
    /// Nyxathid's chosen opponent: (Nyxathid, its zcc, the player).
    pub chosen_opponent: Vec<(ObjId, u32, PlayerId)>,
    /// Day and night (CR 726): `None` neither (the game starts so), `Some(true)` night,
    /// `Some(false)` day.
    pub night: Option<bool>,
    /// Airbent cards: (card, its zcc in exile). Their owner may cast them for {2}.
    pub airbent: Vec<(ObjId, u32)>,
    /// Avatar's Wrath: its controller, whose opponents can't cast spells from anywhere but their
    /// hands until that player's next turn begins (removed then, in `begin_next_turn`).
    pub hand_only: Vec<PlayerId>,
    /// Fate counters (Oblivion Stone): (permanent, its zcc), one entry per counter. A permanent
    /// that leaves the battlefield loses them (CR 122.2: a new object), so stale entries are
    /// ignored by zcc.
    pub fate: Vec<(ObjId, u32)>,
    /// Arena of Glory's {R}{R} still in a pool: (player, turn, step, how many). Mana empties from
    /// pools as each step ends (CR 500.4), so only the current step's entry counts.
    pub haste_red: Vec<(PlayerId, u32, Step, u8)>,
    /// A Grip of Chaos is in this game (any zone): `push_item` looks for one on the battlefield.
    pub chaos_game: bool,
    /// The open free-cast window's spell must be cast if able (Wild Evocation): no pass.
    pub must_free_cast: bool,
    /// Risky Move asked its controller to pick a creature (`Decision::PickOneOf`): the source.
    pub risky_pick: Option<ObjId>,
    /// Collective Voyage's join forces payments are being asked (`Decision::PayAnyAmountForTokens`).
    pub voyage: bool,
    /// Each "when you gain control of this" permanent's last seen controller (id, zcc,
    /// controller), for `Game::lppc_control_sweep`.
    pub controllers: Vec<(ObjId, u32, PlayerId)>,
    /// Aeon Engine: the game's turn order is reversed (CR 101.4; `Game::turn_dist`).
    pub reversed: bool,
    /// Rashmi's revealed card in an open free-cast window: into the hand if not cast.
    pub rashmi_card: Option<ObjId>,
    /// Averna, mid-cascade: (caster, the cards exiled that weren't the hit, the hit), waiting on
    /// `Decision::ExiledToBattlefield`.
    pub averna: Option<(PlayerId, Vec<ObjId>, Option<ObjId>)>,
    /// Cards exiled with Ian Malcolm or Share the Spoils (CR 607): (source, its zcc, card, its zcc).
    pub linked: Vec<(ObjId, u32, ObjId, u32)>,
    /// Warp World mid-resolution (game/lp_pc_l.rs).
    pub warp: Option<super::lp_pc_l::Warp>,
    /// Order of Succession mid-resolution: the picks still to make (chooser, whose creature), and
    /// those made (chooser, creature).
    pub succession: Option<super::lp_pc_l::Succession>,
    /// Thieves' Auction mid-resolution: the exiled cards not chosen yet, and who picks next.
    pub auction: Option<(Vec<ObjId>, PlayerId)>,
    /// Eon Frolicker: (protected player, from whom, through the turn before this turn number).
    pub protected_from: Vec<(PlayerId, PlayerId, u32)>,
    /// Emrakul, the Promised End (lane PA, game/pa_ctl.rs): players who take an extra turn after
    /// their next controlled turn, oldest first.
    pub pa_extra_after_control: Vec<PlayerId>,
    /// Cruel Entertainment, waiting: (controlled player, controller) for the controlled player's
    /// next turn, oldest first (game/lp_pc_l.rs).
    pub control_next: Vec<(PlayerId, PlayerId)>,
    /// The turn being controlled now: (controlled player, controller), until that turn ends.
    pub turn_controlled: Option<(PlayerId, PlayerId)>,
}

impl Game {
    /// An object is now card `def` (through `Game::note_def_gates`): sets lane PC's per-game gates
    /// for either face.
    pub(super) fn lppc_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        // The Chaos deck's hooks (any `ChaosHook`), either face.
        let hook = |f: &crate::card::CardDef| f.lp_pc.chaos != crate::card::ChaosHook::None;
        self.lppc.chaos_game |= hook(d) || d.back.as_deref().is_some_and(hook);
    }

    /// Regal Behemoth: how many additional mana of any color a land `p` taps for mana adds (one per
    /// Behemoth `p` controls while `p` is the monarch; CR 605.4a).
    pub(super) fn lppc_monarch_land_extra(&self, p: PlayerId) -> usize {
        if self.monarch.is_none_or(|m| m.0 != p) {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| self.def_of(x).lp_pc.lands_extra_any_while_monarch && !self.lost_abilities(x))
            .count()
    }

    /// Strionic Resonator, Weaver of Harmony: `id`'s topmost ability on the stack (what a "target
    /// ability" chooses here, `Game::ability_on_stack`) is controlled by `controller` (CR 113.8),
    /// triggered with `lppc_triggered_only` (CR 113.3c; not activated or loyalty), and from an
    /// enchantment source with `lppc_enchantment_source` (its source's current or last known types,
    /// CR 113.7a). Mana abilities never use the stack (CR 605.3b), so they're never candidates.
    pub(super) fn lppc_ability_target_ok(&self, f: &Filter, controller: PlayerId, id: ObjId) -> bool {
        if self.w4cb26_is_spell(id) {
            return false; // a spell, not an ability
        }
        let Some(n) = self.ability_on_stack(id) else {
            return false;
        };
        let item = &self.items[n];
        if item.controller != controller {
            return false;
        }
        if f.lppc_triggered_only && matches!(item.kind, StackKind::Activated(_) | StackKind::Loyalty(_)) {
            return false;
        }
        !f.lppc_enchantment_source || self.types_of(id).enchantment
    }

    pub(super) fn lppc_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPcEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpPcEffect::ExileYourCreaturesReturnAtEnd => {
                let mine: Vec<ObjId> = self.creatures(p).collect();
                for c in mine {
                    self.move_to(c, Zone::Exile);
                    let zcc = self.obj(c).zcc;
                    self.delayed_returns.push((c, zcc, 0));
                }
            }
            LpPcEffect::AnyOpponentMaySacrifice(from) => {
                let active = self.active;
                let mut opps: Vec<PlayerId> = self.opponents(p).collect();
                opps.sort_by_key(|&q| self.turn_dist(active, q));
                let next = opps
                    .iter()
                    .enumerate()
                    .skip(from as usize)
                    .find(|&(_, &q)| self.creatures(q).next().is_some());
                let Some((i, &q)) = next else {
                    return;
                };
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining
                        .push_front(Effect::LaneLpPc(LpPcEffect::OpponentSacrificesThenTapCounter(
                            q as u8,
                        )));
                }
                self.lppc.on_no = Some(Effect::LaneLpPc(LpPcEffect::AnyOpponentMaySacrifice(i as u8 + 1)));
                self.ask(q, Decision::May);
            }
            LpPcEffect::OpponentSacrificesThenTapCounter(q) => {
                let q = q as PlayerId;
                if self.creatures(q).next().is_none() {
                    return;
                }
                if let Some(r) = self.resolving.as_mut() {
                    // After the sacrifice: "If a player does, tap this creature and put a +1/+1
                    // counter on it."
                    r.remaining.push_front(Effect::TapSelf);
                    r.remaining.push_front(Effect::CountersSelf { n: 1 });
                }
                self.ask(q, Decision::SacrificeCreatures { left: 1 });
            }
            LpPcEffect::DefendingPlayerMayHaveYouDraw => {
                let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&src));
                if !attacking || !self.still_same_source(item) {
                    return;
                }
                let q = self.defending_player(src);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining
                        .push_front(Effect::LaneLpPc(LpPcEffect::DrawUntapRemoveFromCombat));
                }
                self.ask(q, Decision::May);
            }
            LpPcEffect::DrawUntapRemoveFromCombat => {
                self.draw(p);
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.untap_by_effect(src);
                    if let Some(c) = self.combat.as_mut() {
                        c.attackers.retain(|&a| a != src);
                        c.blocks.retain(|&(_, a)| a != src);
                        c.at_planeswalker.retain(|&(a, _)| a != src);
                        c.unblocked_damage.retain(|&a| a != src);
                        c.attacked.retain(|&(a, _)| a != src);
                    }
                }
            }
            LpPcEffect::ExileTwoFromGraveyardElseSacrificeDraw => {
                if self.players[p].graveyard.len() >= 2 {
                    self.ask(
                        p,
                        Decision::ExileFromGraveyard {
                            left: 2,
                            creature_only: false,
                            started: true,
                        },
                    );
                } else {
                    if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                        self.move_to(src, Zone::Graveyard);
                        self.sacrificed(src, p);
                    }
                    self.draw(p);
                }
            }
            LpPcEffect::CumulativeUpkeepSacrificeCreature => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                self.obj_mut(src).kind_counters += 1; // an age counter
                self.counters_placed(p, 1);
                let age = self.obj(src).kind_counters.clamp(0, 255) as usize;
                if self.creatures(p).count() < age {
                    self.lppc_sacrifice_self(src, p);
                    return;
                }
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining
                        .push_front(Effect::LaneLpPc(LpPcEffect::SacrificeCreaturesForUpkeep(
                            age.min(255) as u8,
                        )));
                }
                self.lppc.on_no = Some(Effect::LaneLpPc(LpPcEffect::SacrificeSelf));
                self.ask(p, Decision::May);
            }
            LpPcEffect::SacrificeCreaturesForUpkeep(n) => {
                self.ask(p, Decision::SacrificeCreatures { left: n });
            }
            LpPcEffect::SacrificeSelf => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.lppc_sacrifice_self(src, p);
                }
            }
            LpPcEffect::TargetPlayerDiscardsHandDrawsThatMany(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let hand = self.players[q].hand.clone();
                    let n = hand.len();
                    for c in hand {
                        self.move_to(c, Zone::Graveyard); // discarded (CR 701.9)
                    }
                    for _ in 0..n {
                        self.draw(q);
                    }
                }
            }
            LpPcEffect::TapAllCreaturesTargetPlayerControls(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let theirs: Vec<ObjId> = self.creatures(q).collect();
                    for c in theirs {
                        self.become_tapped(c);
                    }
                }
            }
            LpPcEffect::ToggleDayNight => {
                let night = self.lppc.night == Some(true);
                self.lppc_set_night(!night);
            }
            LpPcEffect::AirbendSlot(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.lppc_airbend(c);
                }
            }
            LpPcEffect::AirbendAllCreaturesExceptSlot(slot) => {
                let spared = Game::slot_object(item, legal, slot);
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && Some(x) != spared)
                    .collect();
                for c in all {
                    self.lppc_airbend(c);
                }
            }
            LpPcEffect::OpponentsCastOnlyFromHandUntilYourNextTurn => {
                self.lppc.hand_only.push(p);
            }
            LpPcEffect::FateCounterSlot(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        let zcc = self.obj(x).zcc;
                        self.lppc.fate.push((x, zcc));
                        self.counter_put_on(x);
                        let controller = self.obj(x).controller;
                        self.counters_placed(controller, 1);
                    }
                }
            }
            LpPcEffect::DestroyNonlandWithoutFateThenClear => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land && !self.lppc_has_fate(x))
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
                self.lppc.fate.clear();
            }
            LpPcEffect::ExertSelfHasteRed => {
                if self.obj(src).zone == Zone::Battlefield {
                    let turn = self.turn;
                    let o = self.obj_mut(src);
                    o.exerted_turn = Some(turn);
                    o.skip_untap = true; // CR 701.43a: it won't untap during your next untap step
                }
                let (turn, step) = (self.turn, self.step);
                self.lppc.haste_red.retain(|e| (e.1, e.2) == (turn, step));
                match self.lppc.haste_red.iter_mut().find(|e| e.0 == p) {
                    Some(e) => e.3 = e.3.saturating_add(2),
                    None => self.lppc.haste_red.push((p, turn, step, 2)),
                }
            }
            LpPcEffect::GripReselect => self.lppc_grip_reselect(item),
            LpPcEffect::RiskyMoveUpkeep => {
                // The one control setter, which calls `lppc_control_changed` (game/lp_pd.rs).
                self.lppd_give_control(src, self.active);
            }
            LpPcEffect::RiskyMoveFlip => {
                let mine: Vec<ObjId> = self.creatures(p).collect();
                if mine.is_empty() {
                    self.flip_coin(); // the flip still happens; nothing to give
                } else {
                    self.lppc.risky_pick = Some(src);
                    self.ask(
                        p,
                        Decision::PickOneOf {
                            cards: mine,
                            to_hand: false,
                        },
                    );
                }
            }
            LpPcEffect::WildEvocationReveal => {
                let q = self.active;
                let n = self.players[q].hand.len();
                if n > 0 {
                    let c = self.players[q].hand[self.rng.below(n)];
                    if self.types_of(c).land {
                        self.move_to(c, Zone::Battlefield);
                    } else {
                        // "casts it without paying its mana cost if able" (CR 608.2g): a one-spell
                        // window with no pass while it can be cast.
                        self.obj_mut(c).cast_free = true;
                        self.free_casts.push(c);
                        self.free_caster = q;
                        self.free_casts_one = true;
                        self.lppc.must_free_cast = true;
                        self.w4bugs.shown.push(c);
                    }
                }
            }
            LpPcEffect::JoinForcesBasics => {
                self.lppc.voyage = true;
                self.ask_pay_any_amount(p, 0, Vec::new());
            }
            LpPcEffect::ActivePlayerMayDraw => {
                let a = self.active;
                self.ask(a, Decision::MayDrawCard { source: src });
            }
            LpPcEffect::EachOtherPlayerCopiesSpell => self.lppc_hive_copies(item),
            LpPcEffect::YouAndAttackingOpponentDraw => {
                self.draws_with_dredge(vec![(p, 1)], false);
                let a = self.active;
                if a != p && self.opponents(p).any(|q| q == a) {
                    self.draws_with_dredge(vec![(a, 1)], false);
                }
            }
            LpPcEffect::YouAndAttackerDrawLoseOne => {
                let a = self.active;
                self.draws_with_dredge(vec![(p, 1), (a, 1)], false);
                self.lose_life(p, 1);
                self.lose_life(a, 1);
            }
            LpPcEffect::WarpWorld => self.lpl_warp_world(),
            LpPcEffect::WarpWorldNext => self.lpl_warp_next(),
            LpPcEffect::CollisionOfRealms => self.lpl_collision(),
            LpPcEffect::OrderOfSuccessionChoose => {
                if self.n_players() > 2 {
                    // Answered in `lppb_decide` (game/lp_pb.rs): Yes = left.
                    let why = crate::game::LpPbWhy::LeftOrRight;
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why,
                        },
                    );
                } else {
                    self.lpl_succession(p, true); // two seats: left and right are the same player
                }
            }
            LpPcEffect::OrderOfSuccession { left } => self.lpl_succession(p, left),
            LpPcEffect::OrderOfSuccessionNext => self.lpl_succession_next(),
            LpPcEffect::ThievesAuction => self.lpl_auction(p),
            LpPcEffect::ThievesAuctionNext => self.lpl_auction_next(),
            LpPcEffect::ExtraTurnForOpponentProtectionFrom => {
                if let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(0))
                    .into_iter()
                    .next()
                {
                    self.extra_turns.push(q); // after this one (CR 500.7)
                    let until = self.next_turn_of(p);
                    self.lppc.protected_from.push((p, q, until));
                }
            }
            LpPcEffect::ControlEachOthersNextTurn => self.lpl_cruel_entertainment(item, legal),
            LpPcEffect::PaControlTargetNextTurn { extra_turn } => {
                self.pa_control_next_turn(item, legal, extra_turn)
            }
            LpPcEffect::ReverseTurnOrder => self.lppc.reversed = !self.lppc.reversed,
            LpPcEffect::PossibilityStormExile => {
                let (Some(spell), Some(q)) = (item.extra, item.about) else {
                    return;
                };
                let mut exiled = Vec::new();
                if let Some(pos) = self
                    .items
                    .iter()
                    .rposition(|i| i.source == spell && i.kind == StackKind::Spell)
                {
                    self.w4cb52_take(pos);
                    self.move_to(spell, Zone::Exile);
                    exiled.push(spell);
                }
                let t = self.def_of(spell).types;
                let shares = |u: Types| {
                    (t.land && u.land)
                        || (t.creature && u.creature)
                        || (t.artifact && u.artifact)
                        || (t.enchantment && u.enchantment)
                        || (t.instant && u.instant)
                        || (t.sorcery && u.sorcery)
                        || (t.planeswalker && u.planeswalker)
                        || (t.battle && u.battle)
                };
                let hit = self.lppc_exile_until(q, &mut exiled, |g, c| shares(g.def_of(c).types));
                self.lppc_bottom_rest_offer(q, q, exiled, hit);
            }
            LpPcEffect::ChaosWandExile => {
                let Some(q) = self
                    .players_for(item, legal, Who::TargetPlayer(0))
                    .into_iter()
                    .next()
                else {
                    return;
                };
                let mut exiled = Vec::new();
                let hit = self.lppc_exile_until(q, &mut exiled, |g, c| {
                    let u = g.def_of(c).types;
                    u.instant || u.sorcery
                });
                self.lppc_bottom_rest_offer(q, p, exiled, hit);
            }
            LpPcEffect::RashmiReveal => {
                let Some(&c) = self.players[p].library.last() else {
                    return;
                };
                // Revealed (CR 701.20a): the top card is public from here.
                let d = self.def_of(c);
                let spell =
                    !d.types.land && (d.spell.is_some() || d.types.is_permanent() || !d.modes.is_empty());
                if spell && (d.cost.mana_value() as i32) < item.amount {
                    self.obj_mut(c).cast_free = true;
                    self.free_casts.push(c);
                    self.free_caster = p;
                    self.free_casts_one = true;
                    self.free_casts_from_library = true;
                    self.lppc.rashmi_card = Some(c);
                    self.w4bugs.shown.push(c);
                } else {
                    self.move_to(c, Zone::Hand);
                }
            }
            LpPcEffect::IanExileTop => {
                if let Some(q) = item.about {
                    self.lppc_exile_top_linked(src, q, true);
                }
            }
            LpPcEffect::SpoilsExileEachTop => {
                let a = self.active;
                for q in std::iter::once(a).chain(self.opponents(a)).collect::<Vec<_>>() {
                    self.lppc_exile_top_linked(src, q, false);
                }
            }
            LpPcEffect::SpoilsExileTop => {
                if let Some(q) = item.about {
                    self.lppc_exile_top_linked(src, q, false);
                }
            }
            LpPcEffect::OpponentsDrawYouDrawThatMany => {
                let opps: Vec<PlayerId> = self.opponents(p).collect();
                let before: u32 = opps.iter().map(|&q| self.draws_this_turn[q]).sum();
                self.draws_with_dredge(opps.iter().map(|&q| (q, 1)).collect(), false);
                let drawn: u32 = opps.iter().map(|&q| self.draws_this_turn[q]).sum::<u32>() - before;
                if drawn > 0 {
                    self.draws_with_dredge(vec![(p, drawn)], false);
                }
            }
            LpPcEffect::AttackerGetsTwiceRad { rad } => {
                let a = self.active;
                if a != p && item.amount > 0 {
                    let r = &mut self.t8.rad[a];
                    r.0 += 2 * item.amount;
                    r.1 = Some((src, rad));
                }
            }
            LpPcEffect::RemoveKindCounterSelf => {
                if self.obj(src).zone == Zone::Battlefield && self.obj(src).kind_counters > 0 {
                    self.obj_mut(src).kind_counters -= 1;
                }
            }
        }
    }

    /// Whether permanent `x` has a fate counter on it (Oblivion Stone).
    pub fn lppc_has_fate(&self, x: ObjId) -> bool {
        let zcc = self.obj(x).zcc;
        self.lppc.fate.iter().any(|&(c, z)| c == x && z == zcc)
    }

    /// Arena of Glory: before `p` pays for a spell, the {R} in their pool, if some of it is Arena
    /// mana from this step (`None` otherwise: nothing to track, the usual case).
    pub(super) fn lppc_red_before(&mut self, p: PlayerId) -> Option<u8> {
        if self.lppc.haste_red.is_empty() {
            return None;
        }
        let (turn, step) = (self.turn, self.step);
        self.lppc.haste_red.retain(|e| (e.1, e.2) == (turn, step));
        self.lppc
            .haste_red
            .iter()
            .any(|e| e.0 == p)
            .then(|| self.lppc_pool_red(p))
    }

    fn lppc_pool_red(&self, p: PlayerId) -> u8 {
        let red = ManaSource::of(&[crate::Color::Red]);
        self.players[p]
            .pool
            .iter()
            .filter(|&&m| m == red)
            .count()
            .min(255) as u8
    }

    /// Arena of Glory: `p` paid for spell `card`, with `before` {R} in their pool beforehand. The
    /// {R} spent from the pool is taken to be Arena's first (the payer chooses which mana pays,
    /// CR 601.2h); if any was, a creature spell gains haste until end of turn. Arena mana the pool
    /// lost otherwise (spent on an ability) is no longer counted.
    pub(super) fn lppc_red_spent(&mut self, p: PlayerId, card: ObjId, before: u8) {
        let spent = before.saturating_sub(self.lppc_pool_red(p));
        let Some(e) = self.lppc.haste_red.iter_mut().find(|e| e.0 == p) else {
            return;
        };
        e.3 = e.3.min(before);
        let used = spent.min(e.3);
        e.3 -= used;
        if e.3 == 0 {
            self.lppc.haste_red.retain(|e| e.0 != p);
        }
        if used > 0 && self.def_of(card).types.creature {
            let zcc = self.obj(card).zcc + 1;
            self.lpu.eot_haste_from_mana.retain(|e| e.0 != card);
            self.lpu.eot_haste_from_mana.push((card, zcc));
        }
    }

    /// Grip of Chaos: entry `items[i]` was just put on the stack. With a single target, each Grip
    /// of Chaos on the battlefield triggers (an intervening "if", CR 603.4: checked again on
    /// resolution).
    pub(super) fn lppc_put_on_stack(&mut self, i: usize) {
        if self.w4cb43_single_target(&self.items[i]).is_none() {
            return; // (game/w4c_bugs43.rs)
        }
        let source = self.items[i].source;
        let grips: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pc.chaos == ChaosHook::GripOfChaos && !self.lost_abilities(x))
            .collect();
        if grips.is_empty() {
            return;
        }
        let entry = self.w4cb52_entry(i); // game/w4c_bugs52.rs
        for g in grips {
            let controller = self.obj(g).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(0),
                extra: Some(source),
                amount: entry,
                ..Game::casting(g, controller)
            });
        }
    }

    /// Grip of Chaos resolves: the entry it triggered on, if it's still there with a single target,
    /// gets a target chosen at random from among all its legal targets (the same one may come up).
    fn lppc_grip_reselect(&mut self, grip: &StackItem) {
        let Some(i) = self.w4cb52_place(grip.amount) else {
            return; // it has left the stack
        };
        let Some(item) = self.items.get(i).filter(|it| Some(it.source) == grip.extra) else {
            return;
        };
        let Some(slot) = self.w4cb43_single_target(item) else {
            return;
        };
        let item = item.clone();
        let Some(&filter) = self.ability_of(&item).targets.get(slot) else {
            return;
        };
        let options: Vec<(Target, Option<usize>)> = self
            .candidates(&filter, item.controller)
            .into_iter()
            .filter(|&t| self.slot_ok(&item, &filter, t))
            .flat_map(|t| self.w4cb43_random_targets(i, &filter, t)) // game/w4c_bugs43.rs
            .collect();
        if options.is_empty() {
            return;
        }
        let (t, entry) = options[self.rng.below(options.len())];
        let chosen = match t {
            Target::Player(q) => Chosen::Player(q),
            Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
        };
        if self.w4cb43_retarget(i, slot, chosen, entry) {
            let changed = self.items[i].clone();
            self.ward_check(&changed); // it became the target (CR 702.21a)
        }
    }

    /// Risky Move: its controller picked `c`; now an opponent (asked above two players), then the
    /// flip.
    pub(super) fn lppc_risky_picked(&mut self, p: PlayerId, c: ObjId) {
        self.lppc.risky_pick = None;
        let zcc = self.obj(c).zcc;
        let k = AfterChoice::MpPc(super::mp_pc::MpPcChoice::RiskyMoveFlip(c, zcc));
        self.opponent_then(p, k);
        if self.decision.is_none() && !self.is_over() {
            self.continue_resolving();
        }
    }

    /// Collective Voyage: every payment is in (`paid`, starting with its controller). Each player,
    /// in that order, searches for up to the total of basic land cards (CR 701.19), onto the
    /// battlefield tapped, then shuffles; nobody searches when nothing was paid.
    pub(super) fn lppc_voyage_paid(&mut self, paid: Vec<(PlayerId, u8)>) {
        self.lppc.voyage = false;
        let x: u32 = paid.iter().map(|&(_, n)| n as u32).sum();
        if x == 0 {
            return;
        }
        let x = x.min(u8::MAX as u32) as u8;
        let mut order: Vec<(PlayerId, u8)> = paid.iter().map(|&(q, _)| (q, x)).collect();
        let (q, n) = order.remove(0);
        self.basics_queue = order;
        self.ask(q, Decision::BasicsTappedUpTo { left: n, next: None });
    }

    /// Hive Mind: `p` cast instant or sorcery `card`: each Hive Mind on the battlefield triggers.
    pub(super) fn lppc_cast_instant_sorcery(&mut self, card: ObjId) {
        let hives: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pc.chaos == ChaosHook::HiveMind && !self.lost_abilities(x))
            .collect();
        for h in hives {
            let controller = self.obj(h).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(0),
                extra: Some(card),
                ..Game::casting(h, controller)
            });
        }
    }

    /// Hive Mind resolves: each player but the spell's controller, in turn order from the active
    /// player (CR 101.4), copies it; each copy's controller may choose new targets (CR 707.10c).
    fn lppc_hive_copies(&mut self, item: &StackItem) {
        let spell = item.extra.and_then(|c| {
            self.items
                .iter()
                .rev()
                .find(|i| i.kind == StackKind::Spell && i.source == c)
                .cloned()
        });
        let Some(spell) = spell else {
            return;
        };
        let caster = spell.controller;
        let a = self.active;
        let others: Vec<PlayerId> = std::iter::once(a)
            .chain(self.opponents(a))
            .filter(|&q| q != caster && !self.players[q].lost)
            .collect();
        for q in others {
            self.pending_copies.push(StackItem {
                kind: StackKind::SpellCopy,
                controller: q,
                ..spell.clone()
            });
            self.copied_or_cast_instant_sorcery(q, spell.source);
        }
    }

    /// More than two players, attacks declared: each Karazikar whose controller is an opponent of
    /// the attacking player triggers once (trigger 1) if any other opponent of its controller is
    /// attacked: "Whenever
    /// an opponent attacks another one of your opponents" is one event per attacking player per
    /// combat however many of your other opponents they attack (CR 508.1, 603.2).
    pub(super) fn lppc_attacks_declared(&mut self) {
        let a = self.active;
        let attacked: Vec<PlayerId> = match self.combat.as_ref() {
            Some(c) if self.multi_combat_now() => {
                let mut v: Vec<PlayerId> = Vec::new();
                for &(_, q) in &c.attacked {
                    if !v.contains(&q) {
                        v.push(q);
                    }
                }
                v
            }
            Some(_) => vec![self.defender()],
            None => return,
        };
        let karas: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                self.def_of(x).lp_pc.chaos == ChaosHook::OpponentAttacksAnother && !self.lost_abilities(x)
            })
            .collect();
        for k in karas {
            let you = self.obj(k).controller;
            if you == a || !self.opponents(you).any(|q| q == a) {
                continue;
            }
            if attacked
                .iter()
                .any(|&q| q != you && self.opponents(you).any(|o| o == q))
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(1),
                    ..Game::casting(k, you)
                });
            }
        }
    }

    /// The control-change hook: `id` went from `from`'s control to `to`'s. A "when you gain
    /// control of this from another player" permanent (Risky Move) triggers for `to` (CR 603.2).
    ///
    /// Called by the one control setter, `Game::lppd_give_control` (game/lp_pd.rs), which pa's
    /// GainControl/ExchangeControl, pd's exchanges and Khârn, and pc's Risky Move and Order of
    /// Succession use. Older engine sites still write `controller` directly (Act of Treason-style
    /// effects ending, enters-under, Mindslaver-era code in game.rs), so `lppc_control_sweep` stays
    /// as their fallback; both keep `LpPcState::controllers` current, so a change fires once.
    pub(super) fn lppc_control_changed(&mut self, id: ObjId, from: PlayerId, to: PlayerId) {
        if !self.lppc.chaos_game || self.def_of(id).lp_pc.chaos != ChaosHook::GainControl {
            return;
        }
        let zcc = self.obj(id).zcc;
        self.lppc.controllers.retain(|e| e.0 != id);
        self.lppc.controllers.push((id, zcc, to));
        if from != to && self.obj(id).zone == Zone::Battlefield && !self.lost_abilities(id) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(1),
                ..Game::casting(id, to)
            });
        }
    }

    /// Before triggers go on the stack (per-game gate `chaos_game`): a "when you gain control of
    /// this" permanent whose controller differs from the last one seen changed control.
    pub(super) fn lppc_control_sweep(&mut self) {
        let watched: Vec<(ObjId, u32, PlayerId)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pc.chaos == ChaosHook::GainControl)
            .map(|x| (x, self.obj(x).zcc, self.obj(x).controller))
            .collect();
        let seen = std::mem::take(&mut self.lppc.controllers);
        for &(id, zcc, now) in &watched {
            match seen.iter().find(|e| e.0 == id && e.1 == zcc) {
                Some(&(_, _, before)) if before != now => self.lppc_control_changed(id, before, now),
                // First seen (it entered): no change of control.
                _ => self.lppc.controllers.push((id, zcc, now)),
            }
        }
    }

    /// Exiles `q`'s cards from the top, into `exiled`, until one that `stop` accepts (returned, not
    /// in `exiled`) or the library runs out.
    fn lppc_exile_until(
        &mut self,
        q: PlayerId,
        exiled: &mut Vec<ObjId>,
        stop: impl Fn(&Game, ObjId) -> bool,
    ) -> Option<ObjId> {
        while let Some(&c) = self.players[q].library.last() {
            self.move_to(c, Zone::Exile);
            if stop(self, c) {
                return Some(c);
            }
            exiled.push(c);
        }
        None
    }

    /// Possibility Storm, Chaos Wand: the `rest` go to the bottom of their owner's library in a
    /// random order; `caster` may cast `hit` free (CR 608.2g), and if they don't it goes to the
    /// bottom too (as cascade's).
    fn lppc_bottom_rest_offer(
        &mut self,
        q: PlayerId,
        caster: PlayerId,
        rest: Vec<ObjId>,
        hit: Option<ObjId>,
    ) {
        let mut mine = Vec::new();
        for c in rest {
            let owner = self.obj(c).owner;
            self.move_to(c, Zone::Library);
            if owner == q {
                mine.push(c);
            } else {
                self.put_among_rest(owner, vec![c], false);
            }
        }
        self.put_among_rest(q, mine, false);
        if let Some(c) = hit {
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = caster;
            self.free_casts_one = true;
            self.free_casts_to_bottom = true;
        }
    }

    /// Ian Malcolm, Share the Spoils: `q` exiles their top card, linked to `src` (CR 607). Ian's
    /// are cast only (spells), with mana of any type.
    fn lppc_exile_top_linked(&mut self, src: ObjId, q: PlayerId, cast_only: bool) {
        let Some(&c) = self.players[q].library.last() else {
            return;
        };
        self.move_to(c, Zone::Exile);
        if self.obj(c).zone != Zone::Exile {
            return;
        }
        let o = self.obj_mut(c);
        o.any_color_mana = true;
        o.playable_cast_only = cast_only;
        let (sz, cz) = (self.obj(src).zcc, self.obj(c).zcc);
        let mut linked = std::mem::take(&mut self.lppc.linked);
        linked.retain(|e| self.obj(e.2).zcc == e.3 && self.obj(e.2).zone == Zone::Exile);
        self.lppc.linked = linked;
        self.lppc.linked.push((src, sz, c, cz));
    }

    /// The source `c` is exiled with, still the same object on the battlefield with its abilities.
    fn lppc_linked_source(&self, c: ObjId) -> Option<ObjId> {
        let o = self.obj(c);
        if o.zone != Zone::Exile {
            return None;
        }
        self.lppc
            .linked
            .iter()
            .find(|e| e.2 == c && e.3 == o.zcc)
            .map(|e| e.0)
            .filter(|&s| {
                let so = self.obj(s);
                so.zone == Zone::Battlefield
                    && self
                        .lppc
                        .linked
                        .iter()
                        .any(|e| e.0 == s && e.1 == so.zcc && e.2 == c)
                    && !self.lost_abilities(s)
            })
    }

    /// Whether `p` may play `c` from exile now: Ian Malcolm's ("During each player's turn, that
    /// player may cast a spell from among the cards they don't own exiled with Ian Malcolm") or
    /// Share the Spoils' ("... may play a land or cast a spell from among cards exiled with this
    /// enchantment").
    pub(super) fn lppc_exile_playable(&self, p: PlayerId, c: ObjId) -> bool {
        if p != self.active {
            return false;
        }
        match self.lppc_linked_source(c).map(|s| self.def_of(s).lp_pc.chaos) {
            Some(ChaosHook::IanMalcolm) => self.obj(c).owner != p,
            Some(ChaosHook::ShareTheSpoils) => true,
            _ => false,
        }
    }

    /// `p` plays `card` from exile: Share the Spoils' "When they do, exile the top card of their
    /// library" (its trigger 2, about `p`).
    pub(super) fn lppc_played_from_exile(&mut self, p: PlayerId, card: ObjId) {
        let Some(s) = self.lppc_linked_source(card) else {
            return;
        };
        if self.def_of(s).lp_pc.chaos == ChaosHook::ShareTheSpoils {
            let controller = self.obj(s).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(2),
                about: Some(p),
                ..Game::casting(s, controller)
            });
        }
    }

    /// Players left the game: "whenever an opponent loses the game" (Share the Spoils, trigger 1),
    /// once for each of its controller's opponents who left.
    pub(super) fn lppc_players_left(&mut self, who: &[PlayerId]) {
        let spoils: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pc.chaos == ChaosHook::ShareTheSpoils && !self.lost_abilities(x))
            .collect();
        for s in spoils {
            let k = self.obj(s).controller;
            for &q in who {
                if q != k && !who.contains(&k) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(1),
                        ..Game::casting(s, k)
                    });
                }
            }
        }
    }

    /// `p` drew their second card this turn: each Ian Malcolm triggers (trigger 0, about `p`).
    pub(super) fn lppc_second_draw(&mut self, p: PlayerId) {
        let ians: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pc.chaos == ChaosHook::IanMalcolm && !self.lost_abilities(x))
            .collect();
        for s in ians {
            let k = self.obj(s).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(0),
                about: Some(p),
                ..Game::casting(s, k)
            });
        }
    }

    /// `p` cast `card` (mana value `mv`): Possibility Storm (from hand, any player; trigger 0,
    /// about `p`) and Rashmi (your first spell each turn; trigger 0).
    pub(super) fn lppc_spell_cast(&mut self, p: PlayerId, card: ObjId, mv: i32) {
        let first = self.spells_cast[p] == 1;
        let from_hand = self.obj(card).from_hand;
        let hooks: Vec<(ObjId, ChaosHook)> = self
            .battlefield
            .iter()
            .copied()
            .map(|x| (x, self.def_of(x).lp_pc.chaos))
            .filter(|&(x, h)| {
                matches!(h, ChaosHook::PossibilityStorm | ChaosHook::FirstSpellEachTurn)
                    && !self.lost_abilities(x)
            })
            .collect();
        for (s, h) in hooks {
            let k = self.obj(s).controller;
            let fires = match h {
                ChaosHook::PossibilityStorm => from_hand,
                _ => first && k == p,
            };
            if fires {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(0),
                    extra: Some(card),
                    about: Some(p),
                    amount: mv,
                    ..Game::casting(s, k)
                });
            }
        }
    }

    /// A free-cast window closes: Rashmi's card, if not cast, goes into its owner's hand.
    pub(super) fn lppc_free_casts_closing(&mut self) {
        if let Some(c) = self.lppc.rashmi_card.take() {
            self.free_casts.retain(|&x| x != c);
            self.obj_mut(c).cast_free = false;
            if self.obj(c).zone == Zone::Library {
                self.move_to(c, Zone::Hand);
            }
        }
    }

    /// Attacks declared: Struggle for Project Purity (Enclave) triggers for each player whose
    /// creatures attack its controller (trigger 1; `amount` the creatures attacking them, not
    /// their planeswalkers).
    pub(super) fn lppc_attacked_you(&mut self) {
        let a = self.active;
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let multi = self.multi_combat_now();
        let at_you = |k: PlayerId| -> i32 {
            c.attackers
                .iter()
                .filter(|&&x| !c.at_planeswalker.iter().any(|e| e.0 == x))
                .filter(|&&x| {
                    if multi {
                        c.attacked.iter().any(|e| e.0 == x && e.1 == k)
                    } else {
                        self.defender() == k
                    }
                })
                .count() as i32
        };
        let mut pushes = Vec::new();
        for &s in &self.battlefield {
            let o = self.obj(s);
            if self.def_of(s).lp_pc.chaos == ChaosHook::AttackedYou
                && o.chosen_mode == Some(1)
                && o.controller != a
                && !self.lost_abilities(s)
            {
                let n = at_you(o.controller);
                if n > 0 {
                    pushes.push((s, o.controller, n));
                }
            }
        }
        for (s, k, n) in pushes {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(1),
                amount: n,
                ..Game::casting(s, k)
            });
        }
    }

    /// Averna: cascade exiled `rest` and found `hit` for `p`. With lands among `rest` (and the
    /// hit), `p` may first put one onto the battlefield tapped; returns true if asked (the cascade
    /// finishes in `lppc_averna_done`).
    pub(super) fn lppc_averna_cascade(&mut self, p: PlayerId, rest: &[ObjId], hit: Option<ObjId>) -> bool {
        let has = self
            .permanents(p)
            .any(|x| self.def_of(x).lp_pc.chaos == ChaosHook::Averna && !self.lost_abilities(x));
        let lands: Vec<ObjId> = rest.iter().copied().filter(|&c| self.types_of(c).land).collect();
        if !has || lands.is_empty() {
            return false;
        }
        self.lppc.averna = Some((p, rest.to_vec(), hit));
        self.ask(p, Decision::ExiledToBattlefield { cards: lands });
        true
    }

    /// Averna's choice: `land` onto the battlefield tapped (or none); then the cascade goes on: the
    /// rest to the bottom in a random order, and the hit offered free.
    pub(super) fn lppc_averna_done(&mut self, land: Option<ObjId>) {
        let Some((p, mut rest, hit)) = self.lppc.averna.take() else {
            return;
        };
        if let Some(c) = land {
            rest.retain(|&x| x != c);
            self.move_to(c, Zone::Battlefield);
            self.obj_mut(c).tapped = true;
        }
        for &c in &rest {
            self.move_to(c, Zone::Library);
        }
        self.put_among_rest(p, rest, false);
        if let Some(c) = hit {
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = p;
            self.free_casts_to_bottom = true;
        }
        if self.decision.is_none() && !self.is_over() {
            self.continue_resolving();
        }
    }

    /// Risky Move's flip (CR 705): lost, opponent `q` gains control of `c` if it's still there.
    pub(super) fn lppc_risky_flip(&mut self, c: ObjId, zcc: u32, q: PlayerId) {
        if !self.flip_coin() && self.obj(c).zcc == zcc {
            self.lppd_give_control(c, q); // the one control setter (game/lp_pd.rs)
        }
    }

    fn lppc_sacrifice_self(&mut self, src: ObjId, p: PlayerId) {
        self.move_to(src, Zone::Graveyard);
        self.sacrificed(src, p);
    }

    /// A `Decision::May` was answered: `No` runs `LpPcState::on_no` (if set) in place of the rest
    /// of the ability. Returns whether it did.
    pub(super) fn lppc_may_answered(&mut self, yes: bool) -> bool {
        let Some(e) = self.lppc.on_no.take() else {
            return false;
        };
        if yes {
            return false;
        }
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
            r.remaining.push_front(e);
        }
        true
    }

    /// Lupine Prototype, Relic Golem: whether `id` may attack or block now.
    pub(super) fn lppc_fights_ok(&self, id: ObjId) -> bool {
        let x = self.def_of(id).lp_pc;
        if x.fights_only_if_a_hand_is_empty && !self.seats().any(|q| self.players[q].hand.is_empty()) {
            return false;
        }
        let n = x.fights_only_if_opponent_graveyard_at_least as usize;
        if n > 0 {
            let p = self.obj(id).controller;
            if !self.opponents(p).any(|q| self.players[q].graveyard.len() >= n) {
                return false;
            }
        }
        true
    }

    /// Woolly Razorback: while it has an ice counter.
    fn lppc_iced(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.kind_counters > 0
            && o.zone == Zone::Battlefield
            && self
                .def_of(id)
                .lp_pc
                .defender_no_combat_damage_while_kind_counters
    }

    /// Woolly Razorback's defender.
    pub(super) fn lppc_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        if self.lppc_iced(id) {
            k.with(Keywords::DEFENDER)
        } else {
            k
        }
    }

    /// Woolly Razorback: "prevent all combat damage it would deal".
    pub(super) fn lppc_no_combat_damage(&self, id: ObjId) -> bool {
        self.lppc_iced(id)
    }

    /// Nyxathid's -1/-1 for each card in the chosen player's hand (both power and toughness).
    pub(super) fn lppc_pt_bonus(&self, id: ObjId) -> i32 {
        if !self.def_of(id).lp_pc.minus_per_card_in_chosen_opponents_hand {
            return 0;
        }
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return 0;
        }
        self.lppc
            .chosen_opponent
            .iter()
            .find(|e| e.0 == id && e.1 == o.zcc)
            .map_or(0, |e| -(self.players[e.2].hand.len() as i32))
    }

    /// Nyxathid entering: "choose an opponent". Two players: the opponent; more: its controller
    /// is asked (`Decision::ChooseOpponent`, game/mp_pc.rs).
    pub(super) fn lppc_entered(&mut self, id: ObjId) {
        if self.def_of(id).lp_pc.day_as_it_enters && self.lppc.night.is_none() {
            self.lppc.night = Some(false); // The Celestus: it becomes day
        }
        if !self.def_of(id).lp_pc.minus_per_card_in_chosen_opponents_hand {
            return;
        }
        let (p, zcc) = (self.obj(id).controller, self.obj(id).zcc);
        if self.n_players() > 2 {
            self.choices_due.push((
                p,
                AfterChoice::MpPc(super::mp_pc::MpPcChoice::ChosenOpponent(id, zcc)),
            ));
        } else {
            let q = self.next_seat(p);
            self.lppc_choose_opponent(id, zcc, q);
        }
    }

    pub(super) fn lppc_choose_opponent(&mut self, id: ObjId, zcc: u32, q: PlayerId) {
        self.lppc.chosen_opponent.retain(|e| e.0 != id);
        self.lppc.chosen_opponent.push((id, zcc, q));
    }

    /// Disguise: a face-down Hunted Bonebrute has ward {2} (CR 702.168b).
    pub(super) fn lppc_disguise_ward(&self, id: ObjId) -> Option<ManaCost> {
        let o = self.obj(id);
        (o.face_down && self.defs[o.def].lp_pc.disguise).then(|| ManaCost {
            generic: 2,
            ..ManaCost::default()
        })
    }

    /// A historic spell (CR 700.6): artifact, legendary or Saga.
    pub(super) fn lppc_historic(&self, card: ObjId) -> bool {
        let t = self.types_of(card);
        t.artifact || t.legendary || self.has_subtype(card, "Saga")
    }

    /// Airbend `c` (a permanent): exile it; its owner may cast it for {2} while it stays there.
    fn lppc_airbend(&mut self, c: ObjId) {
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        self.move_to(c, Zone::Exile);
        let o = self.obj(c);
        if o.zone == Zone::Exile && !self.is_token(c) {
            let (zcc, owner) = (o.zcc, o.owner);
            self.lppc.airbent.retain(|e| e.0 != c);
            self.lppc.airbent.push((c, zcc));
            let o = self.obj_mut(c);
            o.playable = Some((owner, u32::MAX));
            o.playable_cast_only = true;
        }
    }

    /// The cost of casting `c` if it's an airbent card in exile (or a spell cast from there): {2}
    /// rather than its mana cost (CR 118.9 alternative cost; X is 0, CR 107.3b).
    pub(super) fn lppc_airbend_cost(&self, c: ObjId) -> Option<ManaCost> {
        if self.lppc.airbent.is_empty() {
            return None;
        }
        let o = self.obj(c);
        self.lppc
            .airbent
            .iter()
            .any(|&(x, z)| {
                x == c && ((o.zone == Zone::Exile && o.zcc == z) || (o.zone == Zone::Stack && o.zcc == z + 1))
            })
            .then(|| ManaCost {
                generic: 2,
                ..ManaCost::default()
            })
    }

    /// Avatar's Wrath: whether `p` may cast spells only from their hand now.
    pub(super) fn lppc_cast_only_from_hand(&self, p: PlayerId) -> bool {
        self.lppc.hand_only.iter().any(|&caster| caster != p)
    }

    /// Day becomes night (`true`) or night becomes day: "whenever day becomes night or night
    /// becomes day" triggers (CR 726.2). From neither, it just becomes that.
    pub(super) fn lppc_set_night(&mut self, night: bool) {
        let before = self.lppc.night;
        self.lppc.night = Some(night);
        if before.is_some() && before != Some(night) {
            for q in self.apnap() {
                self.fire(q, When::LpPcDayNightChanges, None);
            }
        }
    }

    /// CR 726.3a, as a turn begins: day becomes night if the previous turn's active player cast no
    /// spells that turn (`spells`); night becomes day if they cast two or more.
    pub(super) fn lppc_day_night_turn(&mut self, spells: u32) {
        match self.lppc.night {
            Some(false) if spells == 0 => self.lppc_set_night(true),
            Some(true) if spells >= 2 => self.lppc_set_night(false),
            _ => {}
        }
    }
}
