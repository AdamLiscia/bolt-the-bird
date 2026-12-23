//! Lane PD: the pieces DonSpider's The Goat (NL 55) needs, a deck that gives its permanents away.
//! Each is reached only through its own data (`Effect::LaneLpPd`, `CardDef::lp_pd`,
//! `Filter::lp_pd_pair`), so every other card plays exactly as before.
//!
//! - Control changes (CR 108.4, 613.1b): `Game::lppd_give_control` and
//!   `Game::lppd_exchange_control` (CR 701.12b: nothing happens unless both are on the battlefield
//!   under different controllers). A permanent that changes controller is removed from combat
//!   (CR 506.4) and has summoning sickness for its new controller (CR 302.6). The newest control
//!   effect wins (CR 613.7), so older temporary control effects on it are dropped.
//! - "The player to your right" (Bucknard's Everfull Purse, Hithlain Rope): the previous player in
//!   turn order (CR 101.4: turns pass to the left).
//! - Paired targets (`Filter::lp_pd_pair`): "another target permanent that shares a type with it"
//!   (Legerdemain, Role Reversal), "two target creatures controlled by different players" (Modify
//!   Memory). The first slot only offers objects with a legal partner, so the second never has
//!   no choices.
//! - Statics: "You can't play lands." (Aggressive Mining, CR 305.2), "You can't cast creature
//!   spells." (Grid Monitor), noncreature spells as though they had flash (Valley Floodcaller),
//!   "Other creatures have base power and toughness 1/1." (Godhead of Awe, layer 7b), "This
//!   artifact can't be sacrificed." (Hithlain Rope), "enters under the control of an opponent of
//!   your choice" (Pendant of Prosperity, CR 614.12: with more than two players asked as it
//!   enters).
//! - "Until your next turn, those creatures can't block." (Taunt from the Rampart).
//! - Tataru Taru's intervening "if it isn't that player's turn", once each turn (CR 603.4).

use super::*;
use crate::effect::LpPdEffect;
use crate::LpPdExt;

/// Lane PD's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpPdState {
    /// Creatures that can't block until a turn begins: object, zone-change count, that turn's
    /// number (Taunt from the Rampart: "until your next turn").
    pub cant_block: Vec<(ObjId, u32, u32)>,
    /// Quest counters Yes Man had (object, count), kept so its leaves-the-battlefield trigger
    /// counts them (CR 603.10a: last known information).
    pub quest: Vec<(ObjId, i32)>,
    /// Tataru Taru's last trigger: object, zone-change count, turn ("only once each turn").
    pub triggered_turn: Vec<(ObjId, u32, u32)>,
    /// Some object of this game has been a card with Godhead of Awe's static (so base power and
    /// toughness look for it). Set by [`Game::lppd_note_def`]; never cleared.
    pub godhead: bool,
    /// The same gate for the per-player statics [`Game::lppd_has`] scans for (Aggressive Mining,
    /// Grid Monitor, Valley Floodcaller).
    pub has_seen: bool,
    /// Exhaust abilities activated (CR 702.177): object, zone-change count, ability number.
    pub exhausted: Vec<(ObjId, u32, usize)>,
    /// Statics this game has seen on the battlefield (`SEEN_*` bits): until one has, its checks
    /// cost nothing.
    pub seen: u8,
    /// "Can't attack [player] or permanents they control during their next turn": attacker,
    /// protected player, that turn's number (The Second Doctor).
    pub cant_attack: Vec<(PlayerId, PlayerId, u32)>,
    /// The Second Doctor's question in progress: the player asked and their draws this turn before.
    pub doctor_asked: Option<(PlayerId, u32)>,
    /// Creatures with Sokrates's granted replacement: object, zone-change count, the turn.
    pub sokratic: Vec<(ObjId, u32, u32)>,
    /// Khârn the Betrayer's last known controller: object, zone-change count, controller.
    pub betrayer_controller: Vec<(ObjId, u32, PlayerId)>,
    /// Entered with an "as this enters, choose" still to ask (`LpPdExt::as_enters_any_way`):
    /// object, zone-change count.
    pub enter_choices: Vec<(ObjId, u32)>,
    /// Who gets priority once that choice is made.
    pub enter_then: Option<PlayerId>,
    /// "The next spell you cast this turn has improvise" (Archway of Innovation): player, turn.
    pub improvise_next: Vec<(PlayerId, u32)>,
    /// More `SEEN2_*` bits (the final sweep's statics), like `seen`.
    pub seen2: u32,
    /// Leonin Arbiter: players who paid {2} to ignore it, and the turn they did.
    pub arbiter_paid: Vec<(PlayerId, u32)>,
    /// Leonin Arbiter: the search held while its player is asked whether to pay {2}.
    pub arbiter_wait: Option<(PlayerId, Decision)>,
    /// Leonin Arbiter: a search `p` didn't pay for (`Game::lppd_search_key`): its library cards
    /// aren't offered, so it finds nothing and still shuffles.
    pub arbiter_refused: Option<SearchKey>,
    /// A `Decision::LookPick` asked during this search is a library search (`Game::lppd_searching`;
    /// keyed, so it never applies to a later look).
    pub search_ctx: Option<SearchKey>,
    /// Kataki, War's Wage: artifacts still to ask "sacrifice this artifact unless you pay {1}".
    pub kataki_left: Vec<ObjId>,
    /// -0/-1 counters (Shield Sphere): object, zone-change count, how many.
    pub toughness_counters: Vec<(ObjId, u32, i32)>,
    /// Cards a `SearchTo::LpPdHold` search found, still in the library (Verdant Mastery).
    pub held: Vec<ObjId>,
}

/// One search: the searching player, the turn, and what's resolving (source, stack depth).
pub type SearchKey = (PlayerId, u32, Option<ObjId>, usize);

/// `LpPdState::seen2`: a Leonin Arbiter.
pub(super) const SEEN2_ARBITER: u32 = 1;
/// `LpPdState::seen2`: a Sanctum Prelate.
pub(super) const SEEN2_PRELATE: u32 = 2;
/// `LpPdState::seen2`: a Ratadrabik of Urborg.
pub(super) const SEEN2_RATADRABIK: u32 = 4;
/// `LpPdState::seen2`: a Gandalf the White.
pub(super) const SEEN2_GANDALF: u32 = 8;
/// `LpPdState::seen2`: a Tenuous Truce.
pub(super) const SEEN2_TRUCE: u32 = 16;
/// `LpPdState::seen2`: a permanent that can't block or be blocked by non-Spirits (Realm of Koh's
/// token).
pub(super) const SEEN2_SPIRIT_ONLY: u32 = 32;
/// `LpPdState::seen2`: Teysa Karlov.
pub(super) const SEEN2_TEYSA: u32 = 64;
/// `LpPdState::seen2`: Catalyst Stone.
pub(super) const SEEN2_CATALYST: u32 = 128;
/// `LpPdState::seen2`: Toxicrene.
pub(super) const SEEN2_TOXICRENE: u32 = 256;
/// `Game::damage_shields`' trigger number for Dark Sphere's shield: it prevents half the damage,
/// rounded down, and triggers nothing.
pub(super) const HALF_DAMAGE_SHIELD: usize = usize::MAX;

/// `LpPdState::seen`: a Soulless Jailer.
pub(super) const SEEN_JAILER: u8 = 1;
/// `LpPdState::seen`: a Pramikon, Sky Rampart.
pub(super) const SEEN_PRAMIKON: u8 = 2;
/// `LpPdState::seen`: "Players have no maximum hand size." (The Second Doctor)
pub(super) const SEEN_NO_MAX_HAND: u8 = 4;
/// `LpPdState::seen`: "has hexproof as long as it's untapped" (Sokrates).
pub(super) const SEEN_HEXPROOF_UNTAPPED: u8 = 8;
/// `LpPdState::seen`: Khârn the Betrayer.
pub(super) const SEEN_BETRAYER: u8 = 16;
/// A Confusion in the Ranks has been on the battlefield this game.
pub(super) const SEEN_CONFUSION: u8 = 64;

/// A choice lane PD asks for with `Game::opponent_then` (`AfterChoice::LpPd`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPdChoice {
    /// Pendant of Prosperity entered (object, zone-change count): the opponent who controls it.
    EntersUnder(ObjId, u32),
    /// Damage to Khârn the Betrayer was prevented (object, zone-change count): the opponent who
    /// gains control of it.
    Betrayed(ObjId, u32),
}

impl Game {
    fn lppd_slot_player(item: &StackItem, legal: &[bool], n: u8) -> Option<PlayerId> {
        match item.targets.get(n as usize) {
            Some(&Chosen::Player(q)) if legal[n as usize] => Some(q),
            _ => None,
        }
    }

    pub(super) fn lppd_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPdEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            LpPdEffect::GiveControl { player, perm } => {
                let q = Game::lppd_slot_player(item, legal, player);
                if let (Some(q), Some(x)) = (q, Game::slot_object(item, legal, perm)) {
                    self.lppd_give_control(x, q);
                }
            }
            LpPdEffect::GiveControlThenDraw { player, perm, n } => {
                let q = Game::lppd_slot_player(item, legal, player);
                if let (Some(q), Some(x)) = (q, Game::slot_object(item, legal, perm)) {
                    if self.lppd_give_control(x, q) {
                        for _ in 0..n {
                            self.draw(p);
                        }
                    }
                }
            }
            LpPdEffect::SourceToPlayerOnRight => {
                let q = self.lppd_player_on_right(p);
                self.lppd_give_control(src, q);
            }
            LpPdEffect::SourceToTargetWithCounter(slot) => {
                if let Some(q) = Game::lppd_slot_player(item, legal, slot) {
                    if self.lppd_give_control(src, q) {
                        self.lppd_add_kind_counter(src, q);
                    }
                }
            }
            LpPdEffect::FuseCounterDamageThenGive(slot) => {
                if self.obj(src).zone == Zone::Battlefield {
                    self.lppd_add_kind_counter(src, p);
                }
                if let Some(q) = Game::lppd_slot_player(item, legal, slot) {
                    let n = self.obj(src).kind_counters;
                    if n > 0 {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                    self.lppd_give_control(src, q);
                }
            }
            LpPdEffect::GiveSourceDrawTwoQuest(slot) => {
                if let Some(q) = Game::lppd_slot_player(item, legal, slot) {
                    if self.lppd_give_control(src, q) {
                        // "When they do" (a reflexive trigger, CR 603.12): resolved at once.
                        self.draw(p);
                        self.draw(p);
                        self.obj_mut(src).quest += 1;
                        let n = self.obj(src).quest;
                        self.lppd.quest.retain(|e| e.0 != src);
                        self.lppd.quest.push((src, n));
                    }
                }
            }
            LpPdEffect::Exchange { a, b } => {
                if let (Some(x), Some(y)) = (
                    Game::slot_object(item, legal, a),
                    Game::slot_object(item, legal, b),
                ) {
                    self.lppd_exchange_control(x, y);
                }
            }
            LpPdEffect::ExchangeDrawIfNeither { a, b, n } => {
                let (x, y) = (
                    Game::slot_object(item, legal, a),
                    Game::slot_object(item, legal, b),
                );
                if let (Some(x), Some(y)) = (x, y) {
                    self.lppd_exchange_control(x, y);
                }
                let mine = |g: &Game, o: Option<ObjId>| {
                    o.is_some_and(|o| g.obj(o).zone == Zone::Battlefield && g.obj(o).controller == p)
                };
                if !mine(self, x) && !mine(self, y) {
                    for _ in 0..n {
                        self.draw(p);
                    }
                }
            }
            LpPdEffect::SwapCreaturesUntilEot(slot) => {
                let Some(q) = Game::lppd_slot_player(item, legal, slot) else {
                    return;
                };
                let mine: Vec<ObjId> = self.creatures(p).collect();
                let theirs: Vec<ObjId> = self.creatures(q).collect();
                for &c in mine.iter().chain(&theirs) {
                    self.untap_by_effect(c);
                }
                for (list, from, to) in [(&mine, p, q), (&theirs, q, p)] {
                    for &c in list {
                        if self.lppd_give_control(c, to) {
                            let zcc = self.obj(c).zcc;
                            self.control_until_eot.push((c, zcc, from));
                            self.until_eot.push(Modifier {
                                obj: c,
                                zcc,
                                power: 0,
                                toughness: 0,
                                keywords: Keywords::HASTE,
                                dies: None,
                            });
                        }
                    }
                }
            }
            LpPdEffect::SacrificeAnotherArtifactElseTapLose(n) => {
                let options = self.sacrifice_another_options(p, src);
                match options.len() {
                    0 => {
                        if self.obj(src).zone == Zone::Battlefield {
                            self.obj_mut(src).tapped = true;
                        }
                        self.lose_life(p, n);
                    }
                    1 => {
                        self.move_to(options[0], Zone::Graveyard);
                        self.sacrificed(options[0], p);
                    }
                    _ => self.ask(p, Decision::SacrificeAnotherPermanent { keep: src }),
                }
            }
            LpPdEffect::GainAndDrawPerOwnedOpponentsControl => {
                let x = self
                    .battlefield
                    .iter()
                    .filter(|&&o| {
                        let ob = self.obj(o);
                        ob.owner == p && ob.controller != p
                    })
                    .count() as i32;
                if x > 0 {
                    self.gain_life(p, x);
                    for _ in 0..x {
                        self.draw(p);
                    }
                }
            }
            LpPdEffect::GoadOpponentsCreaturesCantBlock => {
                let until = self.next_turn_of(p);
                let theirs: Vec<ObjId> = self.opponents_creatures(p).collect();
                for c in theirs {
                    let zcc = self.obj(c).zcc;
                    self.goaded.push((c, zcc, until, p)); // CR 701.38
                    self.lppd.cant_block.push((c, zcc, until));
                }
            }
            LpPdEffect::DamageYouPerCounter => {
                let n = self.obj(src).kind_counters;
                if n > 0 {
                    self.deal_damage(src, Target::Player(p), n);
                }
            }
            LpPdEffect::RemoveCounter => {
                if self.obj(src).zone == Zone::Battlefield && self.obj(src).kind_counters > 0 {
                    self.obj_mut(src).kind_counters -= 1;
                }
            }
            LpPdEffect::OwnerDrawsMayPutLand => {
                let owner = self.obj(src).owner;
                if self.has_left(owner) {
                    return;
                }
                self.draw(owner);
                if self.players[owner]
                    .hand
                    .iter()
                    .any(|&x| self.def_of(x).types.land)
                {
                    self.ask(owner, Decision::LandFromHand);
                }
            }
            LpPdEffect::OwnerTappedTokensPerQuest { def } => {
                let owner = self.obj(src).owner;
                let n = self.lppd.quest.iter().find(|e| e.0 == src).map_or(0, |e| e.1);
                self.lppd.quest.retain(|e| e.0 != src);
                if self.has_left(owner) {
                    return;
                }
                for _ in 0..n {
                    self.create_token(owner, def);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).tapped = true;
                    }
                }
            }
            LpPdEffect::SourceToControllerOf(slot) => {
                if let Some(&Chosen::Object(c, _)) = item.targets.get(slot as usize) {
                    let q = self.obj(c).controller;
                    self.lppd_give_control(src, q);
                }
            }
            LpPdEffect::PumpAllAttackers(n) => {
                let attackers = self
                    .combat
                    .as_ref()
                    .map(|c| c.attackers.clone())
                    .unwrap_or_default();
                for c in attackers {
                    let zcc = self.obj(c).zcc;
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: n,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpPdEffect::YouLoseTheGame => {
                let protected = self.g5_cant_lose(p);
                if !protected && !self.players[p].lost && !self.has_left(p) {
                    self.lose_game_now(p);
                }
            }
            LpPdEffect::KindCounterSelfThenEachTargetDraws => {
                let mut n = 1;
                for (i, &c) in item.targets.iter().enumerate() {
                    if let (Chosen::Player(q), true) = (c, legal[i]) {
                        let before = self.players[q].hand.len();
                        self.t9.no_defer += 1; // counts the card drawn right away
                        self.draw(q);
                        self.t9.no_defer -= 1;
                        n += self.players[q].hand.len().saturating_sub(before) as i32;
                    }
                }
                if self.obj(src).zone == Zone::Battlefield {
                    let n = n * self.doubling(self.obj(src).controller);
                    self.obj_mut(src).kind_counters += n;
                    self.counters_placed(item.controller, n);
                }
            }
            LpPdEffect::DoctorMayDraw(k) => {
                let me = item.controller;
                if let Some((q, before)) = self.lppd.doctor_asked.take() {
                    if q != me && self.draws_this_turn[q] > before {
                        let until = self.next_turn_of(q);
                        let turn = self.turn;
                        self.lppd.cant_attack.retain(|e| e.2 >= turn);
                        self.lppd.cant_attack.push((q, me, until));
                    }
                }
                let seats: Vec<PlayerId> = std::iter::once(me).chain(self.opponents(me)).collect();
                if let Some(&q) = seats.get(k as usize) {
                    if !self.players[q].lost {
                        self.lppd.doctor_asked = Some((q, self.draws_this_turn[q]));
                        self.ask(q, Decision::MayDrawCard { source: src });
                    }
                }
            }
            LpPdEffect::SokraticDialogue(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let (zcc, turn) = (self.obj(x).zcc, self.turn);
                    self.lppd.sokratic.retain(|e| e.2 == turn);
                    self.lppd.sokratic.push((x, zcc, turn));
                }
            }
            LpPdEffect::CulturalExchange => {
                let (Some(x), Some(y)) = (
                    Game::lppd_slot_player(item, legal, 0),
                    Game::lppd_slot_player(item, legal, 1),
                ) else {
                    return;
                };
                self.lppd_exchange_ask(p, x, y, Vec::new(), Vec::new(), false);
            }
            LpPdEffect::AmassX { subtype, def } => {
                let n = item.x;
                self.run_effect(item, legal, Effect::Amass { subtype, n, def });
            }
            LpPdEffect::ExchangeSourceWith(slot) => {
                let src = item.source;
                if let Some(y) = Game::slot_object(item, legal, slot) {
                    // Only the permanent this ability came from, not a new object (CR 400.7).
                    if item.source_zcc.is_none_or(|z| self.obj(src).zcc == z) {
                        self.lppd_exchange_control(src, y);
                    }
                }
            }
            LpPdEffect::DrawSacrificedPower => {
                let n = item.extra.map_or(0, |v| self.obj(v).last_power).max(0);
                for _ in 0..n {
                    self.draw(p);
                }
            }
            LpPdEffect::DrawTwoThreeIfSacrificedLegendary => {
                let legendary = item.extra.is_some_and(|v| self.types_of(v).legendary);
                for _ in 0..if legendary { 3 } else { 2 } {
                    self.draw(p);
                }
            }
            LpPdEffect::SearchCreatureMvAtMostSourceX => {
                let x = self.obj(item.source).x as u32;
                let to = SearchTo::Battlefield { tapped: false };
                let what = SearchFor::CreatureMvAtMost(x);
                self.run_effect(
                    item,
                    legal,
                    Effect::Search {
                        what,
                        to,
                        n: 1,
                        kicked_n: None,
                    },
                );
            }
            LpPdEffect::ExileReturnWhenLeaves(slot) => {
                let src = item.source;
                let here = self.obj(src).zone == Zone::Battlefield
                    && item.source_zcc.is_none_or(|z| self.obj(src).zcc == z);
                if here {
                    self.run_effect(item, legal, Effect::ExileUntilSourceLeaves(slot));
                } else if let Some(x) = Game::slot_object(item, legal, slot) {
                    self.move_to(x, Zone::Exile);
                }
            }
            LpPdEffect::NextSpellImprovise => {
                let turn = self.turn;
                self.lppd.improvise_next.retain(|e| e.1 == turn);
                self.lppd.improvise_next.push((p, turn));
            }
            LpPdEffect::DamageSlotControllerPerYourSubtype { slot, subtype } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(x).controller;
                    let n = self
                        .permanents(p)
                        .filter(|&y| self.has_subtype(y, subtype))
                        .count() as i32;
                    if n > 0 {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            LpPdEffect::GateAttackersAtLeast(n) => {
                let attacking = self.combat.as_ref().map_or(0, |c| c.attackers.len());
                if attacking < n as usize {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                }
            }
            LpPdEffect::BlinkToOwnerWithCounter(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    if self.obj(x).zone == Zone::Battlefield {
                        self.move_to(x, Zone::Exile);
                        let owner = self.obj(x).owner;
                        self.move_to_under(x, owner);
                        if self.obj(x).zone == Zone::Battlefield {
                            self.add_counters(x, 1);
                        }
                    }
                }
            }
            LpPdEffect::AndSameName {
                slot,
                exile,
                tokens_of_controller,
            } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let name = self.name_of(x).to_string();
                    let q = self.obj(x).controller;
                    let others: Vec<ObjId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&y| y != x && self.name_of(y) == name)
                        .filter(|&y| {
                            if tokens_of_controller {
                                self.is_token(y) && self.obj(y).controller == q
                            } else {
                                self.types_of(y).enchantment
                            }
                        })
                        .collect();
                    for y in std::iter::once(x).chain(others) {
                        if self.obj(y).zone != Zone::Battlefield {
                            continue;
                        }
                        if exile {
                            self.move_to(y, Zone::Exile);
                        } else {
                            self.destroy(y);
                        }
                    }
                }
            }
            LpPdEffect::DestroyLandDamagePerGraveyardLands(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(x).controller;
                    self.destroy(x);
                    let n = self.players[q]
                        .graveyard
                        .iter()
                        .filter(|&&c| self.def_of(c).types.land)
                        .count() as i32;
                    if n > 0 {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            LpPdEffect::CounterUnlessPaysPlusPerSubtype { slot, n, subtype } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let spell = self
                        .items
                        .iter()
                        .rev()
                        .find(|i| i.kind == StackKind::Spell && i.source == id)
                        .map(|i| i.controller);
                    if let Some(payer) = spell {
                        if self.uncounterable(id) {
                            return;
                        }
                        let k = self
                            .permanents(p)
                            .filter(|&y| self.has_subtype(y, subtype))
                            .count();
                        let cost = crate::mana::ManaCost {
                            generic: n.saturating_add(k.min(255) as u8),
                            ..crate::mana::ManaCost::default()
                        };
                        self.ask(payer, Decision::PayOrCountered { cost, against: id });
                    }
                }
            }
            LpPdEffect::SacrificeUnlessPay(n) => {
                // CR 118.12: the controller may pay; if they don't, sacrifice the source.
                if self.obj(src).zone == Zone::Battlefield {
                    let cost = crate::mana::ManaCost {
                        generic: n,
                        ..crate::mana::ManaCost::default()
                    };
                    self.ask(item.controller, Decision::PayUpkeep { cost, source: src });
                }
            }
            LpPdEffect::SkipNextUntap(slot) => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    self.obj_mut(x).skip_untap = true;
                }
            }
            LpPdEffect::MillPerGraveyard(slot) => {
                if let Some(q) = Game::lppd_slot_player(item, legal, slot) {
                    let n = self.players[q].graveyard.len();
                    self.mill(q, n);
                }
            }
            LpPdEffect::TargetMay(slot) => match Game::lppd_slot_player(item, legal, slot) {
                Some(q) => self.ask(q, Decision::May),
                None => {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            },
            LpPdEffect::PumpUntapYourSubtypes(subs) => {
                let them: Vec<ObjId> = self
                    .creatures(p)
                    .filter(|&c| subs.iter().any(|s| self.has_subtype(c, s)))
                    .collect();
                for c in them {
                    let zcc = self.obj(c).zcc;
                    self.until_eot.push(Modifier {
                        obj: c,
                        zcc,
                        power: 1,
                        toughness: 1,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                    self.untap_by_effect(c);
                }
            }
            LpPdEffect::CreateTapped { def } => {
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).tapped = true;
                }
            }
            LpPdEffect::KatakiUpkeep => {
                let a = self.active;
                let arts: Vec<ObjId> = self
                    .permanents(a)
                    .filter(|&x| self.types_of(x).artifact)
                    .collect();
                self.lppd.kataki_left.extend(arts);
                self.lppd_kataki_next();
            }
            LpPdEffect::MinusToughnessCounterSelf => {
                if self.obj(src).zone == Zone::Battlefield {
                    let zcc = self.obj(src).zcc;
                    let c = &mut self.lppd.toughness_counters;
                    c.retain(|e| e.0 != src || e.1 == zcc);
                    match c.iter_mut().find(|e| e.0 == src) {
                        Some(e) => e.2 += 1,
                        None => c.push((src, zcc, 1)),
                    }
                    self.counters_placed(p, 1);
                }
            }
            LpPdEffect::RatadrabikCopy => {
                if let Some(dead) = item.extra {
                    self.lppd_ratadrabik_copy(p, dead);
                }
            }
            LpPdEffect::ReanimateWithCounters {
                slot,
                n,
                only_subtype,
            } => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Graveyard {
                        // "enters with" (CR 122.6): counted as it enters, for the object it becomes.
                        if only_subtype.is_none_or(|s| self.has_subtype(id, s)) {
                            let zcc = self.obj(id).zcc + 1;
                            self.sacrifice_enter_counters.push((id, zcc, 0, n));
                        }
                        self.move_to_under(id, p);
                    }
                }
            }
            LpPdEffect::ReanimateThenOneOneCopyIfNonlegendary(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Graveyard {
                    return;
                }
                self.move_to_under(id, p);
                if self.obj(id).zone == Zone::Battlefield && !self.types_of(id).legendary {
                    self.lppd_one_one_copy(p, id);
                }
            }
            LpPdEffect::MayCastFromHandFreeIfFullParty(max_mv) => {
                if self.lppd_party_size(p) == 4 {
                    self.run_effect(item, legal, Effect::MayCastFromHandFree { max_mv });
                }
            }
            LpPdEffect::ReanimateHasteReturnAtEnd(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Graveyard && self.def_of(id).types.creature {
                        self.move_to_under(id, p);
                        if self.obj(id).zone == Zone::Battlefield {
                            let o = self.obj_mut(id);
                            o.granted = o.granted.with(Keywords::HASTE);
                            let zcc = o.zcc;
                            self.return_to_hand_at_end.push((id, zcc));
                        }
                    }
                }
            }
            LpPdEffect::ConvergeSearchCreatureInstantSorcery => {
                let n = self.lppd_converge(src) as u32;
                let what = SearchFor::LpPdCreatureInstantSorceryMvAtMost(n);
                self.lppd_searching(p);
                self.ask(
                    p,
                    Decision::Search {
                        what,
                        to: SearchTo::LpPaHold,
                        left: 1,
                    },
                );
            }
            LpPdEffect::ExileFoundMayCastFree => {
                if let Some(c) = self.lppa.found.take() {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        self.obj_mut(c).cast_free = true;
                        self.free_casts.push(c);
                        self.free_caster = p;
                        self.free_casts_one = true;
                    }
                }
            }
            LpPdEffect::FoundLandBecomesFractal => {
                if let Some(c) = self.lppa.found.take() {
                    self.move_to(c, Zone::Battlefield);
                    if self.obj(c).zone == Zone::Battlefield {
                        let zcc = self.obj(c).zcc;
                        let o = self.obj_mut(c);
                        o.tapped = true;
                        o.type_changes.push(TypeChange {
                            zcc,
                            turn: u32::MAX,
                            creature: true,
                            base_pt: Some((0, 0)),
                            colors: Some([false, true, false, false, true]), // green and blue (WUBRG)
                            subtypes: &["Fractal"],
                            ..TypeChange::default()
                        });
                        let (t, n) = self.lpo.lands_entered[p];
                        let n = if t == self.turn { n as i32 } else { 1 };
                        self.add_counters(c, n);
                    }
                }
            }
            LpPdEffect::PreventHalfNextFromChosenSource => {
                let d = Decision::ChooseDamageSource {
                    card: src,
                    trigger: HALF_DAMAGE_SHIELD,
                };
                self.ask(p, d);
            }
            LpPdEffect::ColorsOfChoiceEot(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if self.obj(id).zone == Zone::Battlefield {
                        let d = Decision::LpPdColorsOfChoice {
                            target: id,
                            chosen: [false; 5],
                            next: 0,
                        };
                        self.ask(p, d);
                    }
                }
            }
            LpPdEffect::VerdantPlace => {
                let cards: Vec<ObjId> = std::mem::take(&mut self.lppd.held)
                    .into_iter()
                    .filter(|&c| self.obj(c).zone == Zone::Library)
                    .collect();
                // "if the {3}{G} cost was paid": the alternative cost (CR 118.9).
                let stage = if item.alt { 0 } else { 2 };
                self.lppd_verdant_next(p, cards, None, stage, 2);
            }
            LpPdEffect::YouAndEnchantedPlayerDraw => {
                self.draw(p);
                if let Some(q) = self.obj(src).enchanted_player.filter(|&q| !self.has_left(q)) {
                    self.draw(q);
                }
            }
        }
    }

    // ---- The final sweep's statics (each behind a `SEEN2_*` bit) ----

    /// Leonin Arbiter: this search, by `p`.
    pub(super) fn lppd_search_key(&self, p: PlayerId) -> SearchKey {
        let source = self.resolving.as_ref().map(|r| r.item.source);
        (p, self.turn, source, self.items.len())
    }

    /// A mixed library-and-graveyard effect is about to ask `p` a `Decision::LookPick` that is a
    /// library search (Leonin Arbiter).
    pub(super) fn lppd_searching(&mut self, p: PlayerId) {
        // Leonin Arbiter, and lane PB's Aven Mindcensor (`lock_seen`) reads it too.
        if self.lppd.seen2 & SEEN2_ARBITER != 0 || self.lppb.lock_seen || self.grpc.on {
            self.lppd.search_ctx = Some(self.lppd_search_key(p));
        }
    }

    /// Whose library decision `d`, asked of `p`, searches (CR 701.23): every library-search
    /// decision, the opponent's for Bribery, and an Aura or `LookPick` choice that searches.
    pub(super) fn lppd_searched_library(&self, p: PlayerId, d: &Decision) -> Option<PlayerId> {
        match d {
            Decision::Search { .. }
            | Decision::SearchMonoNames { .. }
            | Decision::HulkSearch { .. }
            | Decision::SearchToGraveyardCounter { .. }
            | Decision::BasicsTappedUpTo { .. }
            | Decision::SignalTheClans { .. }
            | Decision::SearchLibraryOrGraveyardInstantOrSorcery
            | Decision::SearchDifferentNames { .. }
            | Decision::LpHAppreciationSearch { .. }
            | Decision::LpGRealmsSearch { .. }
            | Decision::LpUScionSearch => Some(p),
            Decision::SearchOpponentLibraryCreature { opponent } => Some(*opponent),
            Decision::AttachAura { library: true, .. } => Some(p),
            Decision::LookPick { .. } if self.lppd.search_ctx == Some(self.lppd_search_key(p)) => Some(p),
            // Core lane bugs5: Intuition, Sarkhan, Remembrance, Doubling Chant, Transmute Artifact and
            // Praetor's Grasp (an opponent's library).
            Decision::LpPbAsk {
                why: LpPbWhy::G5Pick, ..
            } => {
                use super::grow5::G5PickKind as K;
                let k = self.lppb.g5.pick.as_ref()?;
                matches!(k.kind, K::LibraryToBattlefield | K::IntuitionSearch).then_some(p)
            }
            Decision::LpPbAsk {
                why: LpPbWhy::G13Pick,
                ..
            } => {
                use super::grow13::G13PickKind as K;
                let k = self.lppb.g13.pick.as_ref()?;
                matches!(k.kind, K::LibraryToHand | K::LibraryToBattlefield).then_some(p)
            }
            Decision::LpPbAsk {
                why: LpPbWhy::GrPdTransmuteSearch,
                ..
            } => Some(p),
            Decision::PickOneOf { .. } => match self.grpc.ask {
                Some(super::gr_pc::Ask11::Grasp(q)) => Some(q),
                _ => None,
            },
            _ => None,
        }
    }

    /// Leonin Arbiter (CR 701.23): before `p` searches, if an Arbiter is on the battlefield and
    /// `p` hasn't paid this turn, hold the search and ask `p` to pay {2} (`Decision::MayPay`). Paid:
    /// the search goes on, and `p` ignores Arbiters until end of turn. Not paid: the search is
    /// asked with no library card on offer, so it finds nothing; "then shuffle" still happens
    /// (the card's rulings), through the decision's own "find nothing" answer.
    pub(super) fn lppd_arbiter_stashes(&mut self, p: PlayerId, d: &Decision) -> bool {
        if self.lppd_searched_library(p, d).is_none() || self.lppd.arbiter_wait.is_some() {
            return false;
        }
        let turn = self.turn;
        if self.lppd.arbiter_paid.iter().any(|&(q, t)| q == p && t == turn) {
            return false;
        }
        if self.lppd.arbiter_refused == Some(self.lppd_search_key(p)) {
            return false; // the same search, asked again: still not paid for
        }
        let arbiter = self
            .battlefield
            .iter()
            .any(|&x| self.def_of(x).lp_pd.leonin_arbiter && !self.lost_abilities(x));
        if !arbiter {
            return false;
        }
        self.lppd.arbiter_wait = Some((p, d.clone()));
        let cost = ManaCost {
            generic: 2,
            ..ManaCost::default()
        };
        self.ask(p, Decision::MayPay { cost });
        true
    }

    /// The answer to Leonin Arbiter's {2} (after the payment, if paid): true if this `MayPay` was
    /// the Arbiter's. Either way the held search is asked now.
    pub(super) fn lppd_arbiter_answered(&mut self, paid: bool) -> bool {
        let Some((q, d)) = self.lppd.arbiter_wait.take() else {
            return false;
        };
        if paid {
            let turn = self.turn;
            self.lppd.arbiter_paid.retain(|e| e.1 == turn);
            self.lppd.arbiter_paid.push((q, turn));
            self.lppd.arbiter_refused = None;
        } else {
            self.lppd.arbiter_refused = Some(self.lppd_search_key(q));
        }
        self.ask(q, d);
        true
    }

    /// Leonin Arbiter: while an unpaid search is being asked, its library cards aren't choices.
    pub(super) fn lppd_arbiter_filter(&self, v: &mut Vec<Action>) {
        let Pending::Decide(p) = self.pending else {
            return;
        };
        let Some(d) = self.decision.as_ref() else {
            return;
        };
        if self.lppd.arbiter_refused != Some(self.lppd_search_key(p))
            || self.lppd_searched_library(p, d).is_none()
        {
            return;
        }
        v.retain(|a| !matches!(*a, Action::Pick(c) if self.obj(c).zone == Zone::Library));
        if v.is_empty() {
            v.push(Action::No);
        }
    }

    /// Sanctum Prelate: whether casting `c` with X = `x` is forbidden (any way it's cast, free casts
    /// included: CR 601.2, a spell that can't be cast isn't).
    pub(super) fn lppd_prelate_forbids(&self, c: ObjId, x: u8) -> bool {
        let d = self.def_of(c);
        self.lppd.seen2 & SEEN2_PRELATE != 0
            && !d.types.creature
            && self.lppd_prelate_locked(d.cost.mana_value() + u32::from(x) * u32::from(d.cost.x))
    }

    /// Kataki, War's Wage: asks about the next artifact still on the battlefield (its controller
    /// pays {1} or sacrifices it, `Decision::PayUpkeep`).
    pub(super) fn lppd_kataki_next(&mut self) {
        while !self.lppd.kataki_left.is_empty() {
            let x = self.lppd.kataki_left.remove(0);
            if self.obj(x).zone == Zone::Battlefield && self.types_of(x).artifact {
                let cost = ManaCost {
                    generic: 1,
                    ..ManaCost::default()
                };
                let q = self.obj(x).controller;
                self.ask(q, Decision::PayUpkeep { cost, source: x });
                return;
            }
        }
    }

    /// Shield Sphere's -0/-1 counters on `id` (as a toughness change).
    pub(super) fn lppd_toughness_counters(&self, id: ObjId) -> i32 {
        let zcc = self.obj(id).zcc;
        self.lppd
            .toughness_counters
            .iter()
            .filter(|e| e.0 == id && e.1 == zcc)
            .map(|e| -e.2)
            .sum()
    }

    /// Sanctum Prelate: whether a noncreature spell with mana value `mv` can't be cast.
    pub(super) fn lppd_prelate_locked(&self, mv: u32) -> bool {
        self.battlefield.iter().any(|&x| {
            self.def_of(x).lp_pd.sanctum_prelate
                && !self.lost_abilities(x)
                && self.obj(x).chosen_number.is_some_and(|n| u32::from(n) == mv)
        })
    }

    /// Gandalf the White: `p` may cast legendary and artifact spells as though they had flash.
    pub(super) fn lppd_gandalf_flash(&self, p: PlayerId, c: ObjId) -> bool {
        let t = &self.def_of(c).types;
        (t.legendary || t.artifact) && self.lppd_has(p, |e| e.gandalf)
    }

    /// Gandalf the White: `id` (a legendary permanent or an artifact) left the battlefield, so the
    /// triggers it caused (added since `before`) of permanents a Gandalf's controller controls
    /// trigger an additional time each (the leaving permanent's own included: CR 603.10a). Only the
    /// original instances (`before..end`) are copied, not another doubler's copies (The Masamune).
    pub(super) fn lppd_gandalf_leaving(&mut self, before: usize, end: usize, id: ObjId) {
        let t = self.types_of(id);
        if !(t.legendary || t.artifact || self.obj(id).left_as_artifact) || end == before {
            return;
        }
        let gandalfs: Vec<PlayerId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pd.gandalf && !self.lost_abilities(x))
            .map(|x| self.obj(x).controller)
            .collect();
        let new: Vec<StackItem> = self.triggered[before..end].to_vec();
        for p in gandalfs {
            for t in &new {
                let src = self.obj(t.source);
                if t.controller == p
                    && (t.source == id || src.zone == Zone::Battlefield && src.controller == p)
                {
                    self.triggered.push(t.clone());
                }
            }
        }
    }

    /// Ratadrabik of Urborg: another legendary creature `id` that `p` controlled died, so each
    /// Ratadrabik `p` controls triggers (its `When::Never` trigger, the dead creature as `extra`).
    pub(super) fn lppd_legend_died(&mut self, id: ObjId, p: PlayerId) {
        if !self.types_of(id).legendary {
            return;
        }
        let sources: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| x != id && self.def_of(x).lp_pd.ratadrabik && !self.lost_abilities(x))
            .collect();
        for x in sources {
            if let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|tr| tr.when == When::Never)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Coiling Rebirth: a token copy of `of` (its card, CR 707.2), except it's 1/1 (CR 707.9b: set
    /// as it's created).
    fn lppd_one_one_copy(&mut self, p: PlayerId, of: ObjId) {
        let def = self.obj(of).def;
        for _ in 0..self.token_doubling(p) {
            let id = self.add_card(p, def, Zone::Hand);
            let zcc = self.obj(id).zcc + 1;
            let o = self.obj_mut(id);
            o.copy_token = true;
            o.type_changes.push(TypeChange {
                zcc,
                turn: u32::MAX,
                base_pt: Some((1, 1)),
                ..TypeChange::default()
            });
            self.move_to(id, Zone::Battlefield);
        }
    }

    /// Converge (CR 207.2c): the number of colors of mana spent to cast `card`, from the mana
    /// that actually paid (`Game::colors_spent`).
    pub(super) fn lppd_converge(&self, card: ObjId) -> u8 {
        self.colors_spent(card).count_ones() as u8
    }

    /// Teysa Karlov: `id`, a creature, died, so the triggers it caused (`before..end`) of
    /// permanents a Teysa's controller controls trigger an additional time each (the dying
    /// creature's own included, CR 603.10a; one more per Teysa).
    pub(super) fn lppd_teysa_dying(&mut self, before: usize, end: usize, id: ObjId) {
        if !(self.types_of(id).creature || self.def_of(id).types.creature) || end == before {
            return;
        }
        let mut teysas: Vec<PlayerId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pd.teysa && !self.lost_abilities(x))
            .map(|x| self.obj(x).controller)
            .collect();
        if self.def_of(id).lp_pd.teysa {
            teysas.push(self.obj(id).controller); // Teysa herself dying (look back, CR 603.10a)
        }
        let new: Vec<StackItem> = self.triggered[before..end].to_vec();
        for p in teysas {
            for t in &new {
                let src = self.obj(t.source);
                if t.controller == p
                    && (t.source == id || src.zone == Zone::Battlefield && src.controller == p)
                {
                    self.triggered.push(t.clone());
                }
            }
        }
    }

    /// Catalyst Stone: how much a flashback cost `p` pays changes ({2} less per Stone they control,
    /// {2} more per Stone an opponent controls).
    pub(super) fn lppd_flashback_delta(&self, p: PlayerId) -> i32 {
        self.battlefield
            .iter()
            .filter(|&&x| self.def_of(x).lp_pd.catalyst_stone && !self.lost_abilities(x))
            .map(|&x| if self.obj(x).controller == p { -2 } else { 2 })
            .sum()
    }

    /// Orochi Merge-Keeper: modified (CR 700.9): a counter on it, or an Equipment or Aura its
    /// controller controls attached to it.
    pub(super) fn lppd_modified(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        self.obj(id).counters != 0
            || self.obj(id).kind_counters != 0
            || self.permanents(p).any(|x| {
                self.obj(x).attached_to.is_some_and(|a| a.0 == id)
                    && (self.has_subtype(x, "Equipment") || self.has_subtype(x, "Aura"))
            })
    }

    /// The answers to lane PD's round-6 decisions (`Decision::LpPdColorsOfChoice`,
    /// `Decision::LpPdVerdantPlace`).
    pub(super) fn lppd_r6_actions(&self, p: PlayerId, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpPdColorsOfChoice { chosen, next, .. } => {
                if *next == 4 && !chosen.iter().any(|&c| c) {
                    vec![Action::Yes] // at least one color
                } else {
                    vec![Action::Yes, Action::No]
                }
            }
            Decision::LpPdVerdantPlace { cards, stage: 1, .. } => {
                let _ = cards;
                self.opponents(p).map(Action::ChoosePlayer).collect()
            }
            Decision::LpPdVerdantPlace { cards, .. } => cards.iter().copied().map(Action::Pick).collect(),
            _ => Vec::new(),
        }
    }

    pub(super) fn lppd_colors_answer(
        &mut self,
        p: PlayerId,
        target: ObjId,
        mut chosen: [bool; 5],
        next: u8,
        a: Action,
    ) {
        if a == Action::Yes {
            chosen[next as usize] = true;
        }
        if next < 4 {
            let d = Decision::LpPdColorsOfChoice {
                target,
                chosen,
                next: next + 1,
            };
            return self.ask(p, d);
        }
        if self.obj(target).zone == Zone::Battlefield {
            // Layer 5 (CR 613.1e), until end of turn.
            let change = TypeChange {
                zcc: self.obj(target).zcc,
                turn: self.turn,
                colors: Some(chosen),
                ..TypeChange::default()
            };
            self.add_type_change(target, change);
        }
    }

    /// Verdant Mastery: ask the next placing, or place what has no choice left.
    fn lppd_verdant_next(
        &mut self,
        p: PlayerId,
        mut cards: Vec<ObjId>,
        card: Option<ObjId>,
        stage: u8,
        mine_left: u8,
    ) {
        cards.retain(|&c| self.obj(c).zone == Zone::Library);
        let opponents: Vec<PlayerId> = self.opponents(p).collect();
        match stage {
            0 if cards.is_empty() || opponents.is_empty() => {
                self.lppd_verdant_next(p, cards, None, 2, mine_left)
            }
            0 if cards.len() == 1 => {
                let c = cards.remove(0);
                self.lppd_verdant_next(p, cards, Some(c), 1, mine_left);
            }
            1 => match (card, opponents.as_slice()) {
                (Some(c), [q]) => {
                    self.lppd_verdant_put(c, *q);
                    self.lppd_verdant_next(p, cards, None, 2, mine_left);
                }
                (Some(_), _) => {
                    let d = Decision::LpPdVerdantPlace {
                        cards,
                        card,
                        stage: 1,
                        mine_left,
                    };
                    self.ask(p, d);
                }
                (None, _) => self.lppd_verdant_next(p, cards, None, 2, mine_left),
            },
            2 if cards.len() <= mine_left as usize => {
                for c in cards {
                    self.lppd_verdant_put(c, p); // no choice left: all of them
                }
            }
            2 if mine_left == 0 => {
                for c in cards {
                    self.move_to(c, Zone::Hand); // "the rest into your hand"
                }
            }
            _ => {
                let d = Decision::LpPdVerdantPlace {
                    cards,
                    card: None,
                    stage,
                    mine_left,
                };
                self.ask(p, d);
            }
        }
    }

    fn lppd_verdant_put(&mut self, c: ObjId, q: PlayerId) {
        self.move_to_under(c, q);
        if self.obj(c).zone == Zone::Battlefield {
            self.obj_mut(c).tapped = true;
        }
    }

    pub(super) fn lppd_verdant_answer(
        &mut self,
        p: PlayerId,
        mut cards: Vec<ObjId>,
        card: Option<ObjId>,
        stage: u8,
        mine_left: u8,
        a: Action,
    ) {
        match (stage, a) {
            (0, Action::Pick(c)) => {
                cards.retain(|&x| x != c);
                self.lppd_verdant_next(p, cards, Some(c), 1, mine_left);
            }
            (1, Action::ChoosePlayer(q)) => {
                if let Some(c) = card {
                    if self.obj(c).zone == Zone::Library {
                        self.lppd_verdant_put(c, q);
                    }
                }
                self.lppd_verdant_next(p, cards, None, 2, mine_left);
            }
            (_, Action::Pick(c)) => {
                cards.retain(|&x| x != c);
                if self.obj(c).zone == Zone::Library {
                    self.lppd_verdant_put(c, p);
                }
                self.lppd_verdant_next(p, cards, None, 2, mine_left.saturating_sub(1));
            }
            _ => {}
        }
    }

    /// Toxicrene: `id` is a land on the battlefield (its printed card) while a Toxicrene with its
    /// abilities is on the battlefield. Toxicrene isn't a land, so asking about it never recurses.
    pub(super) fn lppd_toxic_land(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && self.def_of(id).types.land
            && self
                .battlefield
                .iter()
                .any(|&x| x != id && self.def_of(x).lp_pd.toxicrene && self.ability_loss(x).is_none())
    }

    /// Graveyard Shift: how many different mana values are among cards in `p`'s graveyard.
    pub(super) fn lppd_graveyard_mana_values(&self, p: PlayerId) -> u8 {
        let mut seen: u64 = 0;
        for &c in &self.players[p].graveyard {
            seen |= 1 << self.def_of(c).cost.mana_value().min(63);
        }
        seen.count_ones() as u8
    }

    /// Ratadrabik's token: a copy of `dead`'s card (CR 707.2), not legendary, a 2/2 black Zombie
    /// in addition to its other colors and types (exceptions are copiable values, CR 707.9b).
    fn lppd_ratadrabik_copy(&mut self, p: PlayerId, dead: ObjId) {
        let def = self.obj(dead).def;
        let mut colors = self.defs[def].colors;
        colors[2] = true; // black (WUBRG)
        for _ in 0..self.token_doubling(p) {
            let id = self.add_card(p, def, Zone::Hand);
            // The exceptions are copiable values as it's created (CR 707.9b), so they hold as it
            // enters: for the object it becomes on the battlefield (zone-change count + 1).
            let zcc = self.obj(id).zcc + 1;
            let o = self.obj_mut(id);
            o.copy_token = true;
            o.not_legendary = true;
            o.type_changes.push(TypeChange {
                zcc,
                turn: u32::MAX,
                base_pt: Some((2, 2)),
                colors: Some(colors),
                subtypes: &["Zombie"],
                ..TypeChange::default()
            });
            self.move_to(id, Zone::Battlefield);
        }
    }

    /// Tenuous Truce: attackers were just declared. A Truce whose controller attacked its enchanted
    /// player (or their planeswalker), or whose enchanted player attacked its controller, triggers
    /// (its `When::Never` trigger: sacrifice it).
    pub(super) fn lppd_truce_attacks(&mut self) {
        let a = self.active;
        let defenders: Vec<PlayerId> = match self.combat.as_ref() {
            Some(c) if self.multi_combat_now() => c.attacked.iter().map(|e| e.1).collect(),
            _ => vec![self.defender()],
        };
        let truces: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pd.tenuous_truce && !self.lost_abilities(x))
            .collect();
        for x in truces {
            let (c, Some(q)) = (self.obj(x).controller, self.obj(x).enchanted_player) else {
                continue;
            };
            let war = (a == c && defenders.contains(&q)) || (a == q && defenders.contains(&c));
            if !war {
                continue;
            }
            if let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|tr| tr.when == When::Never)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, c)
                });
            }
        }
    }

    /// `q` gains control of permanent `x` (CR 108.4). False if it can't: not on the battlefield,
    /// already theirs, or `q` has left the game.
    pub(crate) fn lppd_give_control(&mut self, x: ObjId, q: PlayerId) -> bool {
        if self.obj(x).zone != Zone::Battlefield || self.obj(x).controller == q || self.has_left(q) {
            return false;
        }
        // CR 613.7: the newest control effect wins; an older one ending later mustn't undo it.
        self.control_until_eot.retain(|e| e.0 != x);
        self.control_while.retain(|e| e.0 != x);
        self.control_until_your_next_turn.retain(|e| e.0 != x);
        let turn = self.turn;
        let o = self.obj_mut(x);
        let from = o.controller;
        o.controller = q;
        o.since_turn = turn; // CR 302.6
        self.lppc_control_changed(x, from, q); // Risky Move's "when you gain control" (game/lp_pc.rs)
        if let Some(c) = self.combat.as_mut() {
            // CR 506.4: a permanent that changes controller is removed from combat.
            c.attackers.retain(|&a| a != x);
            c.blocks.retain(|b| b.0 != x && b.1 != x);
            c.at_planeswalker.retain(|e| e.0 != x);
            c.attacked.retain(|e| e.0 != x);
            c.unblocked_damage.retain(|&a| a != x);
        }
        true
    }

    /// Exchange control of `x` and `y` (CR 701.12b): only if both are on the battlefield under
    /// different controllers.
    pub(crate) fn lppd_exchange_control(&mut self, x: ObjId, y: ObjId) -> bool {
        let on = |g: &Game, o: ObjId| g.obj(o).zone == Zone::Battlefield;
        if x == y || !on(self, x) || !on(self, y) {
            return false;
        }
        let (a, b) = (self.obj(x).controller, self.obj(y).controller);
        if a == b {
            return false;
        }
        self.lppd_give_control(x, b);
        self.lppd_give_control(y, a);
        true
    }

    /// "The player to your right": the previous player still in the game in turn order (two
    /// players: the opponent).
    pub(crate) fn lppd_player_on_right(&self, p: PlayerId) -> PlayerId {
        self.opponents(p).last().unwrap_or(p)
    }

    /// A charge or fuse counter on `src` (doubled as counters are, CR 122.6).
    fn lppd_add_kind_counter(&mut self, src: ObjId, by: PlayerId) {
        let n = self.doubling(by);
        let before = self.obj(src).kind_counters;
        self.obj_mut(src).kind_counters += n;
        self.counters_placed(by, n);
        self.kind_counters_reached(src, before);
    }

    /// An object is now card `def` (created, or a copy/meld/become): notes it for the
    /// [`LpPdState`] gates.
    pub(super) fn lppd_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let (mut godhead, mut has) = (false, false);
        for e in std::iter::once(&d.lp_pd).chain(d.back.as_deref().map(|b| &b.lp_pd)) {
            godhead |= e.other_creatures_base_one_one;
            // every field `lppd_has` reads (Gandalf the White: lane PD's final sweep)
            has |= e.cant_play_lands || e.cant_cast_creature_spells || e.noncreature_flash || e.gandalf;
        }
        self.lppd.godhead |= godhead;
        self.lppd.has_seen |= has;
    }

    fn lppd_has(&self, p: PlayerId, f: impl Fn(&LpPdExt) -> bool) -> bool {
        self.lppd.has_seen
            && self
                .permanents(p)
                .any(|x| f(&self.def_of(x).lp_pd) && !self.lost_abilities(x))
    }

    /// Aggressive Mining: "You can't play lands."
    pub(super) fn lppd_cant_play_lands(&self, p: PlayerId) -> bool {
        self.lppd_has(p, |e| e.cant_play_lands)
    }

    /// Grid Monitor: "You can't cast creature spells."
    pub(super) fn lppd_cant_cast_creatures(&self, p: PlayerId) -> bool {
        self.lppd_has(p, |e| e.cant_cast_creature_spells)
    }

    /// Valley Floodcaller: "You may cast noncreature spells as though they had flash."
    pub(super) fn lppd_noncreature_flash(&self, p: PlayerId) -> bool {
        self.lppd_has(p, |e| e.noncreature_flash)
    }

    /// Godhead of Awe: "Other creatures have base power and toughness 1/1." (layer 7b)
    pub(super) fn lppd_base_one_one(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Battlefield
            && self.types_of(id).creature
            && self.battlefield.iter().any(|&g| {
                g != id && self.def_of(g).lp_pd.other_creatures_base_one_one && !self.lost_abilities(g)
            })
    }

    /// Hithlain Rope: "This artifact can't be sacrificed."
    pub(super) fn lppd_unsacrificeable(&self, id: ObjId) -> bool {
        self.def_of(id).lp_pd.cant_be_sacrificed && !self.lost_abilities(id)
    }

    /// Rust Elemental: its "sacrifice another" is another artifact.
    pub(super) fn lppd_sacrifice_another_ok(&self, keep: ObjId, x: ObjId) -> bool {
        !self.def_of(keep).lp_pd.sacrifice_another_is_artifact || self.types_of(x).artifact
    }

    /// Taunt from the Rampart: "Until your next turn, those creatures can't block."
    pub(super) fn lppd_cant_block(&self, c: ObjId) -> bool {
        let (zcc, turn) = (self.obj(c).zcc, self.turn);
        self.lppd
            .cant_block
            .iter()
            .any(|&(x, z, until)| x == c && z == zcc && turn < until)
    }

    /// Two-player relation of a paired target (`Filter::lp_pd_pair`'s low bits) between `x` and
    /// its partner `y`.
    fn lppd_related(&self, kind: u8, x: ObjId, y: ObjId) -> bool {
        let (a, b) = (self.types_of(x), self.types_of(y));
        match kind {
            1 => {
                (a.artifact && b.artifact)
                    || (a.creature && b.creature)
                    || (a.enchantment && b.enchantment)
                    || (a.land && b.land)
                    || (a.planeswalker && b.planeswalker)
                    || (a.battle && b.battle)
            }
            2 => (a.artifact && b.artifact) || (a.creature && b.creature),
            3 => self.obj(x).controller != self.obj(y).controller,
            4 => self.def_of(y).cost.mana_value() <= self.def_of(x).cost.mana_value(),
            5 => self.lppd_related(1, x, y) && self.obj(x).controller != self.obj(y).controller,
            _ => true,
        }
    }

    /// `Filter::lp_pd_pair` for target `x` of `item` (see the module doc).
    pub(super) fn lppd_pair_ok(&self, item: &StackItem, f: &Filter, x: ObjId) -> bool {
        let kind = f.lp_pd_pair & 0x0f;
        if f.lp_pd_pair & 0x10 == 0 {
            // The second of the pair: against the first target, once it's chosen.
            return match item.targets.first() {
                Some(&Chosen::Object(first, _)) if first != x => self.lppd_related(kind, first, x),
                Some(&Chosen::Object(..)) => false,
                _ => true,
            };
        }
        // The first: some candidate for the second slot pairs with it.
        let Some(&second) = self.ability_of(item).targets.get(1) else {
            return true;
        };
        let mut probe = item.clone();
        probe.targets = vec![Chosen::Object(x, self.obj(x).zcc)];
        self.candidates(&second, item.controller)
            .into_iter()
            .any(|t| matches!(t, Target::Object(y) if y != x && self.slot_ok(&probe, &second, t)))
    }

    /// Pendant of Prosperity entered: under an opponent of its controller's choice (two players: the
    /// opponent, at once; more: asked before the next priority, `Game::opponent_then_later`).
    pub(super) fn lppd_entered(&mut self, id: ObjId) {
        if self.lppd.seen & SEEN_CONFUSION != 0 {
            self.lppd_confusion_triggers(id);
        }
        if self.def_of(id).lp_pd.as_enters_any_way {
            let zcc = self.obj(id).zcc;
            self.lppd.enter_choices.push((id, zcc));
        }
        if !self.def_of(id).lp_pd.enters_under_chosen_opponent {
            return;
        }
        let (p, zcc) = (self.obj(id).controller, self.obj(id).zcc);
        self.opponent_then_later(p, AfterChoice::LpPd(LpPdChoice::EntersUnder(id, zcc)));
    }

    pub(super) fn lppd_after_choice(&mut self, q: PlayerId, c: LpPdChoice) {
        match c {
            LpPdChoice::Betrayed(id, zcc) => {
                if self.obj(id).zcc == zcc {
                    self.lppd_give_control(id, q);
                }
            }
            LpPdChoice::EntersUnder(id, zcc) => {
                if self.obj(id).zcc == zcc {
                    let turn = self.turn;
                    if self.obj(id).zone == Zone::Battlefield && !self.has_left(q) {
                        let o = self.obj_mut(id);
                        o.controller = q;
                        o.since_turn = turn;
                    }
                }
            }
        }
    }

    /// Tataru Taru: drop its `When::OpponentDraws` triggers (from `before` on) when the drawing
    /// player `p` is the active player, or it already triggered this turn.
    pub(super) fn lppd_filter_draw_triggers(&mut self, p: PlayerId, before: usize) {
        if self.triggered.len() <= before {
            return;
        }
        let turn = self.turn;
        let mut i = before;
        while i < self.triggered.len() {
            let src = self.triggered[i].source;
            if self.def_of(src).lp_pd.opponent_draws_off_turn_once {
                let zcc = self.obj(src).zcc;
                let done = self
                    .lppd
                    .triggered_turn
                    .iter()
                    .any(|&(x, z, t)| x == src && z == zcc && t == turn);
                if p == self.active || done {
                    self.triggered.remove(i);
                    continue;
                }
                self.lppd.triggered_turn.retain(|e| e.0 != src);
                self.lppd.triggered_turn.push((src, zcc, turn));
            }
            i += 1;
        }
    }

    /// Nine Lives: damage `amount` to player `q` is prevented by a Nine Lives they control, which
    /// gets an incarnation counter (CR 615); at nine it's exiled (its state trigger, CR 603.8,
    /// resolved at once). True if prevented.
    pub(super) fn lppd_nine_lives(&mut self, q: PlayerId) -> bool {
        let Some(n) = self
            .permanents(q)
            .find(|&x| self.def_of(x).lp_pd.prevents_damage_to_you_counting && !self.lost_abilities(x))
        else {
            return false;
        };
        self.lppd_add_kind_counter(n, q);
        if self.obj(n).kind_counters >= 9 && self.obj(n).zone == Zone::Battlefield {
            self.move_to(n, Zone::Exile);
        }
        true
    }

    /// "This land enters tapped unless you control a planeswalker." for `id` entering under `p`.
    pub(super) fn lppd_enters_tapped(&self, id: ObjId, p: PlayerId) -> bool {
        let e = &self.def_of(id).lp_pd;
        if let Some(sub) = e.enters_tapped_unless_reveal_or_control {
            // Temple of the Dragon Queen: revealed from hand, or one controlled.
            let revealed = self.players[p]
                .hand
                .iter()
                .any(|&x| x != id && self.def_of(x).subtypes.iter().any(|s| s == sub));
            let controlled = self.permanents(p).any(|x| x != id && self.has_subtype(x, sub));
            return !(revealed || controlled);
        }
        e.enters_tapped_unless_planeswalker
            && !self
                .permanents(p)
                .any(|x| x != id && self.types_of(x).planeswalker)
    }

    /// CR 700.8: how many creatures are in `p`'s party (up to one each of Cleric, Rogue, Warrior
    /// and Wizard, each a different creature; the largest such group).
    pub(super) fn lppd_party_size(&self, p: PlayerId) -> u8 {
        const ROLES: [&str; 4] = ["Cleric", "Rogue", "Warrior", "Wizard"];
        let masks: Vec<u8> = self
            .creatures(p)
            .map(|c| {
                ROLES
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| self.has_subtype(c, r))
                    .fold(0u8, |m, (i, _)| m | 1 << i)
            })
            .filter(|&m| m != 0)
            .collect();
        fn best(role: usize, masks: &mut Vec<u8>) -> u8 {
            if role == 4 {
                return 0;
            }
            let mut top = best(role + 1, masks); // the role left empty
            for i in 0..masks.len() {
                if masks[i] & (1 << role) != 0 {
                    let m = masks.remove(i);
                    top = top.max(1 + best(role + 1, masks));
                    masks.insert(i, m);
                }
            }
            top
        }
        let mut masks = masks;
        best(0, &mut masks)
    }

    /// Whether a creature is attacking `p` now (Heroic Return).
    pub(super) fn lppd_attacked_now(&self, p: PlayerId) -> bool {
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        if c.attackers.is_empty() || self.active == p {
            return false;
        }
        if self.multi_combat_now() {
            c.attacked.iter().any(|e| e.1 == p)
        } else {
            self.defender() == p
        }
    }

    /// Realm of Koh's Spirit: it can't block a non-Spirit, and a non-Spirit can't block it.
    pub(super) fn lppd_spirit_only_blocks(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let only = |x: ObjId| self.def_of(x).lp_pd.spirit_only_combat && !self.lost_abilities(x);
        (only(blocker) && !self.has_subtype(attacker, "Spirit"))
            || (only(attacker) && !self.has_subtype(blocker, "Spirit"))
    }

    /// Kefnet's, Hazoret's and Rhonas's Monuments: {1} off a creature spell `c` of their color for
    /// the permanent `x`'s controller.
    pub(super) fn lppd_spell_discount_from(&self, x: ObjId, c: ObjId, creature: bool) -> usize {
        match self.def_of(x).lp_pd.creature_spell_discount_color {
            Some(k) if creature && self.def_of(c).colors[k as usize] => 1,
            _ => 0,
        }
    }

    /// `Filter::lp_pd_check` for `x`, chosen by `p` (see `LpPdCheck`).
    pub(super) fn lppd_target_ok(&self, f: &Filter, p: PlayerId, x: ObjId) -> bool {
        use crate::effect::LpPdCheck as C;
        let on_stack = self.obj(x).zone == Zone::Stack;
        let none_of = |subs: &[&str]| !subs.iter().any(|s| self.has_subtype(x, s));
        let ty = self.types_of(x);
        let creature_here = !on_stack && ty.creature;
        match f.lp_pd_check {
            C::None | C::OrBattle => true,
            C::NonOutlaw => none_of(&["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"]),
            C::NotAngelDemonDevilDragon => none_of(&["Angel", "Demon", "Devil", "Dragon"]),
            C::NotVampireWerewolfZombie => none_of(&["Vampire", "Werewolf", "Zombie"]),
            C::TotalPowerToughnessAtMost5 => !creature_here || self.power(x) + self.toughness(x) <= 5,
            C::ToughnessAtMostYourGraveyard => {
                !creature_here || self.toughness(x) <= self.players[p].graveyard.len() as i32
            }
            C::PowerOrToughnessAtLeast4 => !creature_here || self.power(x) >= 4 || self.toughness(x) >= 4,
            C::InstantSpell => on_stack && ty.instant,
            C::CreatureSpellPowerOrToughnessAtMost2 => {
                on_stack && ty.creature && (self.def_of(x).power <= 2 || self.def_of(x).toughness <= 2)
            }
            C::InstantOrAuraSpell => on_stack && (ty.instant || self.has_subtype(x, "Aura")),
            C::ArtifactOrEnchantmentSpell => on_stack && (ty.artifact || ty.enchantment),
            C::W3cFSpellWithX => on_stack && self.def_of(x).cost.x > 0,
            C::W4cAtktrigHistoric => self.lppc_historic(x),
            C::LegendarySpell => !on_stack || ty.legendary,
            C::Multicolored => self.colors_of(x).iter().filter(|&&c| c).count() >= 2,
            C::NeitherOwnNorControl => self.obj(x).owner != p && self.obj(x).controller != p,
            C::RedOrGreen => {
                let c = self.colors_of(x);
                c[3] || c[4]
            }
            C::HasTapActivatedAbility => {
                let d = self.def_of(x);
                d.activated.iter().any(|a| a.tap) || (ty.creature && d.mana.is_some())
                // a dork's {T}: Add
            }
        }
    }

    // ---- per-player target slots (`Filter::lp_pd_slot`, CR 115.1, 601.2c, 608.2b) ----

    /// The player a slot target belongs to: a player itself, a permanent's or spell's controller,
    /// any other card's owner (a card in a graveyard: "from that player's graveyard").
    fn lppd_slot_player_of(&self, t: Target) -> PlayerId {
        match t {
            Target::Player(q) => q,
            Target::Object(x) => {
                let o = self.obj(x);
                match o.zone {
                    Zone::Battlefield | Zone::Stack => o.controller,
                    _ => o.owner,
                }
            }
        }
    }

    /// Whether `item`'s ability has per-player slots.
    fn lppd_has_slots(&self, item: &StackItem) -> bool {
        self.ability_of(item)
            .targets
            .iter()
            .any(|f| f.lp_pd_slot != crate::effect::LpPdSlot::None)
    }

    /// While choosing: whether `t` may fill the next slot of `item` (filter `f`): a player no
    /// earlier slot target belongs to (CR 115.3 for one word's targets; one per player).
    pub(super) fn lppd_slot_open(&self, item: &StackItem, f: &Filter, t: Target) -> bool {
        if f.lp_pd_slot == crate::effect::LpPdSlot::None {
            return true;
        }
        let q = self.lppd_slot_player_of(t);
        let filters = &self.ability_of(item).targets;
        !item.targets.iter().enumerate().any(|(i, &c)| {
            let slot = filters
                .get(i)
                .is_some_and(|g| g.lp_pd_slot != crate::effect::LpPdSlot::None);
            let t = match c {
                Chosen::Player(p) => Target::Player(p),
                Chosen::Object(x, _) => Target::Object(x),
            };
            slot && self.lppd_slot_player_of(t) == q
        })
    }

    /// The legal choices for the next slot of `item`, if it's a per-player slot: `None` otherwise.
    fn lppd_next_slot_options(&self, item: &StackItem) -> Option<usize> {
        let ability = self.ability_of(item);
        let &f = ability.targets.get(item.targets.len())?;
        if f.lp_pd_slot == crate::effect::LpPdSlot::None {
            return None;
        }
        let n = self
            .candidates(&f, item.controller)
            .into_iter()
            .filter(|&t| match t {
                Target::Object(x) => {
                    self.slot_ok(item, &f, t) && !item.targets.contains(&Chosen::Object(x, self.obj(x).zcc))
                }
                Target::Player(q) => !item.targets.contains(&Chosen::Player(q)),
            })
            .filter(|&t| self.lppd_slot_open(item, &f, t))
            .count();
        Some(n)
    }

    /// "for each [player], target ...": choosing can't stop while the next slot still has a legal
    /// choice (`LpPdSlot::Each`).
    pub(super) fn lppd_must_continue(&self, item: &StackItem, options_left: bool) -> bool {
        let f = self.ability_of(item).targets.get(item.targets.len());
        options_left && f.is_some_and(|f| f.lp_pd_slot == crate::effect::LpPdSlot::Each)
    }

    /// After a target is chosen: in a game of more than two players, remember whose it is
    /// (`StackItem::division`, unused by these never-divided abilities; 255 for other slots), so
    /// a target that changes hands to another player is illegal on resolution (CR 608.2b). Then
    /// whether choosing is over because the next per-player slot has no legal choice left.
    pub(super) fn lppd_target_chosen(&mut self) -> bool {
        let Some(c) = self.choosing.as_ref() else {
            return false;
        };
        if !self.lppd_has_slots(&c.item) {
            return false;
        }
        if self.n_players() > 2 {
            let i = c.item.targets.len() - 1;
            let filters = &self.ability_of(&c.item).targets;
            let slot = filters
                .get(i)
                .is_some_and(|g| g.lp_pd_slot != crate::effect::LpPdSlot::None);
            let who = match (slot, c.item.targets[i]) {
                (true, Chosen::Object(x, _)) => self.lppd_slot_player_of(Target::Object(x)) as u8,
                _ => 255,
            };
            self.choosing.as_mut().expect("choosing").item.division.push(who);
        }
        let c = self.choosing.as_ref().expect("choosing");
        self.lppd_next_slot_options(&c.item) == Some(0)
    }

    /// A target changed (CR 115.7): remember its new player.
    pub(super) fn lppd_target_changed(&mut self, n: usize, slot: usize) {
        let it = &self.items[n];
        if !self.lppd_has_slots(it) || it.division.len() <= slot || it.division[slot] == 255 {
            return;
        }
        if let Chosen::Object(x, _) = it.targets[slot] {
            let q = self.lppd_slot_player_of(Target::Object(x)) as u8;
            self.items[n].division[slot] = q;
        }
    }

    /// CR 608.2b: a per-player slot's object is still legal only while it belongs to the player it
    /// was chosen for ("that player controls").
    pub(super) fn lppd_slot_still_ok(&self, item: &StackItem, slot: usize, x: ObjId) -> bool {
        match item.division.get(slot) {
            Some(&q) if q != 255 && self.lppd_has_slots(item) => {
                self.lppd_slot_player_of(Target::Object(x)) == q as PlayerId
            }
            _ => true,
        }
    }

    // ---- exhaust (`Activated::exhaust`, CR 702.177) ----

    /// Whether exhaust ability `n` of `id` was already activated (by this object, CR 400.7).
    pub(super) fn lppd_exhausted(&self, id: ObjId, n: usize) -> bool {
        let zcc = self.obj(id).zcc;
        self.lppd.exhausted.contains(&(id, zcc, n))
    }

    /// Exhaust ability `n` of `id` is being activated: it can't be again (CR 702.177a).
    pub(super) fn lppd_exhaust(&mut self, id: ObjId, n: usize) {
        let zcc = self.obj(id).zcc;
        self.lppd.exhausted.retain(|&(x, z, _)| x != id || z == zcc);
        self.lppd.exhausted.push((id, zcc, n));
    }

    // ---- statics noted as they enter (`LpPdState::seen`) ----

    /// A card with definition `def` is entering the battlefield (either face).
    pub(super) fn lppd_note_entering(&mut self, def: usize) {
        let d = &self.defs[def];
        let faces = std::iter::once(d).chain(d.back.as_deref());
        let mut seen = 0;
        let mut seen2 = 0;
        for f in faces {
            if f.lp_pd.jailer {
                seen |= SEEN_JAILER;
            }
            if f.lp_pd.attack_nearest_only {
                seen |= SEEN_PRAMIKON;
            }
            if f.lp_pd.players_no_max_hand_size {
                seen |= SEEN_NO_MAX_HAND;
            }
            if f.lp_pd.hexproof_while_untapped {
                seen |= SEEN_HEXPROOF_UNTAPPED;
            }
            if f.lp_pd.betrayer {
                seen |= SEEN_BETRAYER;
            }
            if f.lp_pd.confusion_in_the_ranks {
                seen |= SEEN_CONFUSION;
            }
            let e = &f.lp_pd;
            for (on, bit) in [
                (e.leonin_arbiter, SEEN2_ARBITER),
                (e.sanctum_prelate, SEEN2_PRELATE),
                (e.ratadrabik, SEEN2_RATADRABIK),
                (e.gandalf, SEEN2_GANDALF),
                (e.tenuous_truce, SEEN2_TRUCE),
                (e.spirit_only_combat, SEEN2_SPIRIT_ONLY),
                (e.teysa, SEEN2_TEYSA),
                (e.catalyst_stone, SEEN2_CATALYST),
                (e.toxicrene, SEEN2_TOXICRENE),
            ] {
                if on {
                    seen2 |= bit;
                }
            }
        }
        self.lppd.seen |= seen;
        self.lppd.seen2 |= seen2;
    }

    // ---- Soulless Jailer ----

    fn lppd_jailer_out(&self) -> bool {
        self.lppd.seen & SEEN_JAILER != 0
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_pd.jailer && !self.lost_abilities(x) && !self.phased_out_now(x))
    }

    /// "Permanent cards in graveyards can't enter the battlefield": `id`, about to move from a
    /// graveyard to the battlefield, stays where it is (CR 614.17a: nothing happens instead).
    pub(super) fn lppd_jailed(&self, id: ObjId) -> bool {
        self.lppd.seen & SEEN_JAILER != 0
            && self.obj(id).zone == Zone::Graveyard
            && self.def_of(id).types.is_permanent()
            && self.lppd_jailer_out()
    }

    /// "Players can't cast noncreature spells from graveyards or exile."
    pub(super) fn lppd_jailer_blocks_cast(&self, c: ObjId) -> bool {
        self.lppd.seen & SEEN_JAILER != 0
            && matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile)
            && !self.def_of(c).types.creature
            && self.lppd_jailer_out()
    }

    // ---- per-player attack restrictions (Pramikon, Sky Rampart; The Second Doctor) ----

    /// The nearest opponent of `p` still in the game, to the left (next in turn order, CR 101.4)
    /// or to the right (previous).
    fn lppd_nearest_opponent(&self, p: PlayerId, right: bool) -> Option<PlayerId> {
        let mut opps = self.opponents(p);
        if right {
            opps.last()
        } else {
            opps.next()
        }
    }

    /// Whether `p`'s creatures can't attack `q` or `q`'s planeswalkers now (CR 508.1c: a
    /// restriction on attacking). A bit test and an empty-list check when nothing applies.
    pub(super) fn lppd_attack_barred(&self, p: PlayerId, q: PlayerId) -> bool {
        if !self.lppd.cant_attack.is_empty()
            && self
                .lppd
                .cant_attack
                .iter()
                .any(|&(a, d, t)| a == p && d == q && t == self.turn)
        {
            return true;
        }
        if self.lppd.seen & SEEN_PRAMIKON == 0 {
            return false;
        }
        self.battlefield.iter().any(|&x| {
            let o = self.obj(x);
            self.def_of(x).lp_pd.attack_nearest_only
                && !self.lost_abilities(x)
                && !self.phased_out_now(x)
                && o.chosen_mode
                    .is_some_and(|m| self.lppd_nearest_opponent(p, m == 1) != Some(q))
        })
    }

    /// Whether `p`'s creatures can't attack battle `b`: Pramikon allows only a player and their
    /// planeswalkers; The Second Doctor's "permanents you control" includes a battle.
    pub(super) fn lppd_battle_barred(&self, p: PlayerId, b: ObjId) -> bool {
        if self.lppd.cant_attack.is_empty() && self.lppd.seen & SEEN_PRAMIKON == 0 {
            return false;
        }
        let c = self.obj(b).controller;
        if self
            .lppd
            .cant_attack
            .iter()
            .any(|&(a, d, t)| a == p && d == c && t == self.turn)
        {
            return true;
        }
        self.lppd.seen & SEEN_PRAMIKON != 0
            && self.battlefield.iter().any(|&x| {
                self.def_of(x).lp_pd.attack_nearest_only
                    && !self.lost_abilities(x)
                    && !self.phased_out_now(x)
                    && self.obj(x).chosen_mode.is_some()
            })
    }

    /// The Second Doctor: "Players have no maximum hand size."
    pub(super) fn lppd_no_max_hand(&self) -> bool {
        self.lppd.seen & SEEN_NO_MAX_HAND != 0
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_pd.players_no_max_hand_size && !self.lost_abilities(x))
    }

    /// Whether any per-player attack restriction can apply (else every check below is free).
    fn lppd_attack_limits_live(&self) -> bool {
        !self.lppd.cant_attack.is_empty() || self.lppd.seen & SEEN_PRAMIKON != 0
    }

    /// Combat-lite (more than two players): the opponent attacked by default, the next one in
    /// turn order that `a` may attack (just the next one while no restriction applies).
    pub(super) fn lppd_default_attack_target(&self, a: PlayerId) -> PlayerId {
        let next = self.next_seat(a);
        if !self.lppd_attack_limits_live() || self.n_players() == 2 {
            return next;
        }
        self.opponents(a)
            .find(|&q| !self.lppd_attack_barred(a, q))
            .unwrap_or(next)
    }

    /// Combat-lite: point the defending player at one `a` may attack before asking whether `a`
    /// can attack at all (a no-op while no restriction applies).
    pub(super) fn lppd_open_attack_target(&mut self, a: PlayerId) {
        if self.lppd_attack_limits_live() && self.n_players() > 2 {
            self.attack_target = self.lppd_default_attack_target(a);
        }
    }

    /// Combat-lite: how many opponents `a` may attack (all of them while no restriction applies).
    pub(super) fn lppd_open_opponents(&self, a: PlayerId) -> usize {
        if !self.lppd_attack_limits_live() {
            return self.opponents(a).len();
        }
        self.opponents(a)
            .filter(|&q| !self.lppd_attack_barred(a, q))
            .count()
    }

    // ---- Sokrates, Athenian Teacher ----

    /// `k` plus hexproof while `id` (Sokrates) is untapped (layer 6). A bit test otherwise.
    pub(super) fn lppd_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        if self.lppd.seen & SEEN_HEXPROOF_UNTAPPED == 0 {
            return k;
        }
        let o = self.obj(id);
        if o.zone == Zone::Battlefield
            && !o.tapped
            && self.def_of(id).lp_pd.hexproof_while_untapped
            && !self.lost_abilities(id)
        {
            return k.with(Keywords::HEXPROOF);
        }
        k
    }

    /// Combat damage from `source` to player `p` (CR 615: a replacement): with Sokrates's granted
    /// ability it's prevented, and the source's controller and `p` each draw half, rounded down.
    pub(super) fn lppd_sokratic(&mut self, source: ObjId, p: PlayerId, amount: i32) -> bool {
        if self.lppd.sokratic.is_empty() {
            return false;
        }
        let (zcc, turn) = (self.obj(source).zcc, self.turn);
        if !self.lppd.sokratic.contains(&(source, zcc, turn)) {
            return false;
        }
        let n = (amount / 2) as usize;
        let me = self.obj(source).controller;
        for q in [me, p] {
            for _ in 0..n {
                self.draw(q);
            }
        }
        true
    }

    // ---- Khârn the Betrayer ----

    fn lppd_betrayer(&self, id: ObjId) -> bool {
        self.lppd.seen & SEEN_BETRAYER != 0
            && self.obj(id).zone == Zone::Battlefield
            && self.def_of(id).lp_pd.betrayer
            && !self.lost_abilities(id)
    }

    /// "If damage would be dealt to [this], prevent that damage and an opponent of your choice
    /// gains control of it." (CR 615): true if `id` is such a permanent; its controller chooses
    /// the opponent (two players: at once; more: before the next priority).
    pub(super) fn lppd_betrayed(&mut self, id: ObjId) -> bool {
        if !self.lppd_betrayer(id) {
            return false;
        }
        let (p, zcc) = (self.obj(id).controller, self.obj(id).zcc);
        self.opponent_then_later(p, AfterChoice::LpPd(LpPdChoice::Betrayed(id, zcc)));
        true
    }

    /// State check (before a player gets priority, CR 603.3): "When you lose control of [this]"
    /// triggers for the player who controlled it, once per change of controller while it stays
    /// on the battlefield.
    pub(super) fn lppd_betrayer_watch(&mut self) {
        if self.lppd.seen & SEEN_BETRAYER == 0 {
            return;
        }
        let mut seen = Vec::new();
        for &x in &self.battlefield {
            if self.def_of(x).lp_pd.betrayer {
                seen.push((x, self.obj(x).zcc, self.obj(x).controller));
            }
        }
        for &(x, zcc, now) in &seen {
            let before = self
                .lppd
                .betrayer_controller
                .iter()
                .find(|e| e.0 == x && e.1 == zcc)
                .map(|e| e.2);
            if let Some(was) = before.filter(|&was| was != now) {
                let n = self.def_of(x).triggers.iter().position(|t| t.when == When::Never);
                if let (Some(n), false) = (n, self.lost_abilities(x) || self.has_left(was)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        ..Game::casting(x, was)
                    });
                }
            }
        }
        self.lppd.betrayer_controller = seen;
    }

    /// "[This] attacks or blocks each combat if able": the blocking half, as "blocks [an
    /// attacker] if able" requirements (CR 509.1c) for each attacker it could block.
    pub(super) fn lppd_block_requirements(&self, combat: &Combat) -> Vec<(ObjId, ObjId)> {
        if self.lppd.seen & SEEN_BETRAYER == 0 {
            return Vec::new();
        }
        let defender = self.defender();
        let mut v = Vec::new();
        for &b in &self.battlefield {
            if self.lppd_betrayer(b) && self.obj(b).controller == defender && !self.obj(b).tapped {
                v.extend(combat.attackers.iter().map(|&a| (b, a)));
            }
        }
        v
    }

    // ---- Cultural Exchange ----

    fn lppd_exchange_options(
        &self,
        a: PlayerId,
        b: PlayerId,
        pa: &[ObjId],
        pb: &[ObjId],
        second: bool,
    ) -> Vec<ObjId> {
        if second {
            self.creatures(b).filter(|c| !pb.contains(c)).collect()
        } else if pa.len() < self.creatures(b).count() {
            self.creatures(a).filter(|c| !pa.contains(c)).collect()
        } else {
            Vec::new()
        }
    }

    /// Asks `p` for the next creature, or exchanges once both sides are chosen (CR 701.12a: the
    /// players exchange control of them, all at once).
    fn lppd_exchange_ask(
        &mut self,
        p: PlayerId,
        a: PlayerId,
        b: PlayerId,
        pa: Vec<ObjId>,
        pb: Vec<ObjId>,
        second: bool,
    ) {
        // First side: stop by itself once no more can be matched (or none are left to choose).
        let second =
            second || (!pa.is_empty() && self.lppd_exchange_options(a, b, &pa, &pb, false).is_empty());
        if pa.is_empty() && self.lppd_exchange_options(a, b, &pa, &pb, false).is_empty() {
            return; // nothing to exchange
        }
        if second && pb.len() >= pa.len() {
            for &x in &pa {
                self.lppd_give_control(x, b);
            }
            for &y in &pb {
                self.lppd_give_control(y, a);
            }
            return;
        }
        let d = Decision::ExchangeCreaturesPick {
            a,
            b,
            picked_a: pa,
            picked_b: pb,
            second,
        };
        self.ask(p, d);
    }

    pub(super) fn lppd_exchange_pick_actions(&self, d: &Decision) -> Vec<Action> {
        let Decision::ExchangeCreaturesPick {
            a,
            b,
            picked_a,
            picked_b,
            second,
        } = d
        else {
            return Vec::new();
        };
        let mut v: Vec<Action> = self
            .lppd_exchange_options(*a, *b, picked_a, picked_b, *second)
            .into_iter()
            .map(Action::Pick)
            .collect();
        if !*second {
            v.push(Action::No);
        }
        v
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lppd_exchange_pick(
        &mut self,
        p: PlayerId,
        a: PlayerId,
        b: PlayerId,
        mut pa: Vec<ObjId>,
        mut pb: Vec<ObjId>,
        second: bool,
        act: Action,
    ) {
        match (act, second) {
            (Action::Pick(c), false) => pa.push(c),
            (Action::Pick(c), true) => pb.push(c),
            _ => {
                if pa.is_empty() {
                    return; // chose none
                }
                return self.lppd_exchange_ask(p, a, b, pa, pb, true);
            }
        }
        self.lppd_exchange_ask(p, a, b, pa, pb, second);
    }

    // ---- "as this enters, choose" however it enters (CR 614.12) ----

    /// Before `p` gets priority: asks the next pending "as this enters" choice that no other path
    /// asked (an empty-list check otherwise). True if a decision is now pending.
    pub(super) fn lppd_ask_enter_choice(&mut self, p: PlayerId) -> bool {
        while let Some((x, zcc)) =
            (!self.lppd.enter_choices.is_empty()).then(|| self.lppd.enter_choices.remove(0))
        {
            let o = self.obj(x);
            if o.zcc != zcc || o.zone != Zone::Battlefield {
                continue;
            }
            let (d, q) = (self.def_of(x), o.controller);
            let ask = if d.enter_modes && o.chosen_mode.is_none() {
                Decision::ChooseEnterMode { card: x }
            } else if d.choose_color && o.chosen_color.is_none() {
                Decision::ChooseColor { card: x }
            } else {
                continue;
            };
            self.lppd.enter_then = Some(p);
            self.ask(q, ask);
            return true;
        }
        false
    }

    // ---- Archway of Innovation ----

    /// "The next spell you cast this turn has improvise" (CR 702.126) for `p`'s spell now being
    /// paid for. An empty-list check otherwise.
    #[inline]
    pub(super) fn lppd_improvise_next(&self, p: PlayerId) -> bool {
        !self.lppd.improvise_next.is_empty() && self.lppd.improvise_next.contains(&(p, self.turn))
    }

    /// `p` cast a spell: that was "the next spell" (the grant is used up).
    #[inline]
    pub(super) fn lppd_spell_cast(&mut self, p: PlayerId) {
        if !self.lppd.improvise_next.is_empty() {
            self.lppd.improvise_next.retain(|e| e.0 != p);
        }
    }

    // ---- Confusion in the Ranks ----

    #[cold]
    fn lppd_confusion_triggers(&mut self, id: ObjId) {
        let t = self.types_of(id);
        if !(t.artifact || t.creature || t.enchantment) {
            return;
        }
        let zcc = self.obj(id).zcc;
        let sources: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.def_of(x).lp_pd.confusion_in_the_ranks && !self.lost_abilities(x))
            .collect();
        for x in sources {
            let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|tr| tr.when == When::Never)
            else {
                continue;
            };
            let p = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: vec![Chosen::Object(id, zcc)],
                ..Game::casting(x, p)
            });
        }
    }

    /// Who chooses a trigger's targets: its controller (CR 603.3d), or for Confusion in the Ranks
    /// the controller of the permanent that entered (the ability's controller still controls it,
    /// so legality, hexproof included, is checked against them).
    #[inline]
    pub(super) fn lppd_target_chooser(&self, item: &StackItem) -> PlayerId {
        if self.lppd.seen & SEEN_CONFUSION != 0 && self.def_of(item.source).lp_pd.confusion_in_the_ranks {
            if let Some(&Chosen::Object(x, _)) = item.targets.first() {
                return self.obj(x).controller;
            }
        }
        item.controller
    }
}
