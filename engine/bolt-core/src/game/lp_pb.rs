//! Lane PB: the pieces DonSpider's The Lich King (NL 138) and Spr3adsh33t's Wheel of Snakes (NL 82)
//! need. Each is reached only through its own effect, variant or flag, so every other card plays as
//! before. "Each player" runs from the controller in turn order and "each opponent" over the
//! opponents still in the game (game/seats.rs), so all of it is correct at any number of seats.
//!
//! - Wheels: discard hands and draw the greatest number discarded (Windfall, Jace's Archivist),
//!   discard and draw that many (Incendiary Command), shuffle hands in and draw that many (Molten
//!   Psyche), shuffle hands and graveyards in and draw seven (Day's Undoing, Echo of Eons,
//!   Memory). Discarding is a card going from hand to graveyard (CR 701.9), so Megrim, Waste Not
//!   and the rest see each card.
//! - Solphim's doubling of noncombat damage to opponents and their permanents (CR 614.1a), a
//!   factor of `Game::damage_doubling`.
//! - Hour of Devastation's "lose indestructible until end of turn" for the creatures on the
//!   battlefield as it resolves (CR 611.2c), read by `Game::keywords`.
//! - Nightscape Familiar's discount for blue and red spells (CR 601.2f).
//! - Sosuke's "destroy that creature at end of combat": a delayed triggered ability (CR 603.7)
//!   for each creature a Warrior you control dealt combat damage to, put on the stack at the
//!   beginning of the end of combat step.
//! - Part 3 (mana dorks): mana that can be spent only on some spells or abilities (CR 106.6),
//!   [`LpPbExt::mana_only_for`], a filter on the sources that may pay.

use super::*;
use crate::card::{LpPbGrant, LpPbManaUse};
use crate::effect::LpPbEffect;
use crate::game::LpPbWhy;

/// Lane PB's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct LpPbState {
    /// Hour of Devastation: (creature, its zcc, the turn) that lost indestructible until end of
    /// turn.
    pub lose_indestructible: Vec<(ObjId, u32, u32)>,
    /// Sosuke's delayed triggers waiting for the end of combat: (Sosuke, its trigger index, the
    /// creature, its zcc).
    pub destroy_at_end_of_combat: Vec<(ObjId, usize, ObjId, u32)>,
    /// Whether any object of this game has been a card with [`LpPbExt::grants_mana`] (either
    /// face): the O(1) gate on the per-source grant scans. Set by [`Game::lppb_note_def`] as
    /// objects are created or take on another card's definition; never cleared.
    pub grants_seen: bool,
    /// The same gate for [`LpPbExt::blue_red_spell_discount`] (Nightscape Familiar).
    pub discount_seen: bool,
    /// Yidris: (player, turn, Yidris) for each resolved "they gain cascade" this turn.
    pub cascade_turns: Vec<(PlayerId, u32, ObjId)>,
    /// Wheel of Misfortune / Diminishing Returns: the resolving spell's number round.
    pub numbers: Option<LpPbNumbers>,
    /// Khorvath's Fury: the players still to classify, and the foes so far.
    pub fury: Option<(Vec<PlayerId>, Vec<PlayerId>)>,
    /// Sycorax Commander: the opponents still to face the villainous choice.
    pub villains: Vec<PlayerId>,
    /// A card with Crawlspace's attack cap was ever in this game (gates the per-attack scan).
    pub crawl_seen: bool,
    /// A card with Keranos's first-draw reveal was ever in this game (gates the per-draw scan).
    pub reveal_seen: bool,
    /// O(1) gates for the other per-event scans: Solphim, "players can't gain life", Folio of
    /// Fancies, Gond Gate, `LpPbYouCastMvAtLeast` triggers, Sosuke's Warrior hits.
    pub doubling_seen: bool,
    pub no_gain_seen: bool,
    pub no_max_hand_seen: bool,
    pub gond_seen: bool,
    pub cast_mv_seen: bool,
    pub warrior_hits_seen: bool,
    /// Assist: (spell, generic mana another player paid for it) while it's being cast.
    pub assist_credit: Vec<(ObjId, u8)>,
    /// Assist: (caster, spell) while the chosen helper picks an amount.
    pub assist_pending: Option<(PlayerId, ObjId)>,
    /// Lane PD (game/pd_vote.rs): the vote being taken.
    pub pd_vote: Option<super::pd_vote::PdVote>,
    /// Lane PD: the last finished vote's results, read by the effects after it.
    pub pd_result: super::pd_vote::PdVote,
    /// Lane PD: the Travel Through Caradhras whose Mines of Moria returns are being asked (no
    /// stopping early while it resolves).
    pub pd_moria: Option<ObjId>,
    /// Ojer Axonil was ever in this game (gates its damage replacement and Temple of Power's count).
    pub ojer_seen: bool,
    /// Temple of Power: (player, turn, noncombat damage their red sources dealt that turn).
    pub red_noncombat: Vec<(PlayerId, u32, i32)>,
    /// Cipher (CR 702.99): (creature, its zcc, encoded card, the card's zcc in exile).
    pub ciphers: Vec<(ObjId, u32, ObjId, u32)>,
    /// Guild Summit: (the subtype, permanents tapped so far) while its controller taps.
    pub tapping: Option<(&'static str, u8)>,
    /// Nine-Fingers Keene: the cards being looked at.
    pub keene: Vec<ObjId>,
    /// Sanctum of All: the Shrine subtypes being searched for, while its controller says whether
    /// the library is searched too.
    pub search_subs: Option<&'static [&'static str]>,
    /// A card with an extra or widened restricted mana ability (Overgrown Zealot, Primal Beyond)
    /// was ever in this game (gates `lppb_extra_sources`).
    pub widen_seen: bool,
    /// A card with sneak was ever in this game (gates `lppb_sneak_actions`).
    pub sneak_seen: bool,
    /// A Rest in Peace / Leyline / Rule of Law / Deafening Silence / Archon of Emeria card was ever
    /// in this game (gates `lppb_exiled_instead`, `lppb_spell_locked`, `lppb_enters_tapped`).
    pub lock_seen: bool,
    /// An Elrond / The Great Goblin / Ultron card was ever in this game (gates their event hooks).
    pub events_seen: bool,
    /// Elrond's "only once each turn": (Elrond, the turn it last triggered).
    pub elrond_used: Vec<(ObjId, u32)>,
    /// Harnessed permanents (The Soul Stone): (permanent, its zcc).
    pub harnessed: Vec<(ObjId, u32)>,
    /// Shuri: "except it isn't legendary" until end of turn: (permanent, zcc, turn).
    pub nonlegendary: Vec<(ObjId, u32, u32)>,
    /// Cards with mayhem discarded: (card, its zcc in the graveyard, the turn).
    pub mayhem: Vec<(ObjId, u32, u32)>,
    /// Aminatou's −6 asked `LpPbWhy::LeftOrRight` (Order of Succession asks it too).
    pub rotating: bool,
    /// The last turn a permanent left the battlefield (Sarevok, Deathbringer; pool-grow).
    pub left_battlefield_turn: u32,
    /// A Sarevok ("if no permanents left the battlefield this turn") was ever in this game (gates
    /// the store into `left_battlefield_turn`).
    pub leave_seen: bool,
    /// A Winter Moon was ever in this game (gates its untap-step check).
    pub moon_seen: bool,
    /// A Scavenger's Talent, a Tifa or a Wedding Ring was ever in this game (gates their hooks).
    pub talent_seen: bool,
    pub tifa_seen: bool,
    pub wedding_seen: bool,
    /// pool-grow round 5 (game/grow5.rs).
    pub g5: super::grow5::G5State,
    /// pool-grow round 9 (game/grow9.rs).
    pub g9: super::grow9::G9State,
    /// pool-grow round 13 (game/grow13.rs).
    pub g13: super::grow13::G13State,
    /// Scavenger's Talent: the permanents chosen so far to sacrifice.
    pub talent: Vec<ObjId>,
    /// The power of the creature last sacrificed to `Decision::SacrificeAnother`, as it last
    /// existed on the battlefield (Ziatora; pool-grow).
    pub sacrificed_power: i32,
    /// Noncreature spells each player has cast: (turn, count) (Deafening Silence).
    pub noncreature_cast: [(u32, u32); crate::game::MAX_SEATS],
    /// "When you spend this mana" sources' mana paid for a spell: (source, spell), until the spell
    /// is cast (`lppb_spell_cast`).
    pub spent: Vec<(ObjId, ObjId)>,
    /// Chocobo Camp: (player, turn, +1/+1 counters) for their next Bird creature spell this turn.
    pub next_bird: Vec<(PlayerId, u32, i32)>,
    /// Aven Mindcensor: the searching player and the top four cards of their library as the search
    /// began (CR 701.19: the search is one action, so the set is fixed for all of its picks).
    pub censor_top: Option<(PlayerId, Vec<ObjId>)>,
    /// Set while a library-search decision is being answered, so a re-ask of the same search keeps
    /// `censor_top`.
    pub censor_continuing: bool,
}

/// A round of numbers chosen one player at a time (APNAP), each unseen by the others until all
/// are chosen (CR 101.4: choices in APNAP order; the hidden answers make it simultaneous).
#[derive(Clone, Debug)]
pub struct LpPbNumbers {
    /// The spell asking (`Decision::ChooseNumber`'s `card`).
    pub card: ObjId,
    /// `None`: Wheel of Misfortune; `Some(n)`: "draws up to n cards".
    pub up_to: Option<u8>,
    /// Players still to choose, in order.
    pub left: Vec<PlayerId>,
    /// (player, number) so far.
    pub chosen: Vec<(PlayerId, u8)>,
}

impl Game {
    /// You, then each opponent in turn order.
    fn lppb_each_player(&self, p: PlayerId) -> Vec<PlayerId> {
        std::iter::once(p).chain(self.opponents(p)).collect()
    }

    pub(super) fn lppb_effect(&mut self, item: &StackItem, legal: &[bool], e: LpPbEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            LpPbEffect::DiscardHandsDrawGreatest | LpPbEffect::DiscardHandsDrawThatMany => {
                let players = self.lppb_each_player(p);
                let mut counts = Vec::new();
                for &q in &players {
                    let hand = self.players[q].hand.clone();
                    counts.push(hand.len());
                    for c in hand {
                        self.move_to(c, Zone::Graveyard); // discarded (CR 701.9)
                    }
                }
                let greatest = counts.iter().copied().max().unwrap_or(0);
                for (i, &q) in players.iter().enumerate() {
                    let n = if e == LpPbEffect::DiscardHandsDrawGreatest {
                        greatest
                    } else {
                        counts[i]
                    };
                    for _ in 0..n {
                        self.draw(q);
                    }
                }
            }
            LpPbEffect::ShuffleHandsDrawThatMany => {
                let players = self.lppb_each_player(p);
                let mut counts = Vec::new();
                for &q in &players {
                    let hand = self.players[q].hand.clone();
                    counts.push(hand.len());
                    for c in hand {
                        self.move_to(c, Zone::Library);
                    }
                    self.shuffle_library(q);
                }
                for (i, &q) in players.iter().enumerate() {
                    for _ in 0..counts[i] {
                        self.draw(q);
                    }
                }
            }
            LpPbEffect::MetalcraftDamagePerCardsDrawn => {
                let artifacts = self.permanents(p).filter(|&x| self.types_of(x).artifact).count();
                if artifacts >= 3 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        let n = self.cards_drawn_this_turn_by(q) as i32;
                        if n > 0 {
                            self.deal_damage(src, Target::Player(q), n);
                        }
                    }
                }
            }
            LpPbEffect::ShuffleHandsAndGraveyardsDrawSeven => {
                let players = self.lppb_each_player(p);
                for &q in &players {
                    let cards: Vec<ObjId> = self.players[q]
                        .hand
                        .iter()
                        .chain(self.players[q].graveyard.iter())
                        .copied()
                        .filter(|&c| c != src) // the resolving spell isn't in the graveyard yet
                        .collect();
                    for c in cards {
                        self.move_to(c, Zone::Library);
                    }
                    self.shuffle_library(q);
                }
                for &q in &players {
                    for _ in 0..7 {
                        self.draw(q);
                    }
                }
            }
            LpPbEffect::EndTheTurnIfYours => {
                if self.active == p {
                    self.run_effect(item, legal, Effect::EndTheTurn);
                }
            }
            LpPbEffect::HourOfDevastation => {
                let turn = self.turn;
                let creatures: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature)
                    .collect();
                for &c in &creatures {
                    let zcc = self.obj(c).zcc;
                    self.lppb.lose_indestructible.push((c, zcc, turn));
                }
                let hit: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        self.types_of(x).creature
                            || (self.types_of(x).planeswalker && !self.has_subtype(x, "Bolas"))
                    })
                    .collect();
                for x in hit {
                    self.deal_damage(src, Target::Object(x), 5);
                }
            }
            LpPbEffect::DamageActivePlayerHandMinusFour => {
                let a = self.active;
                let n = self.players[a].hand.len() as i32 - 4;
                if n > 0 {
                    self.deal_damage(src, Target::Player(a), n);
                }
            }
            LpPbEffect::LoseTwoUnlessPayTwo { you } => {
                let payer = if you { p } else { self.that_player(item) };
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::LoseLife {
                        who: Who::Seat(payer as u8),
                        n: 2,
                    });
                }
                let cost = ManaCost {
                    generic: 2,
                    ..ManaCost::default()
                };
                self.ask(payer, Decision::PayToStop { cost });
            }
            LpPbEffect::YouMay => self.ask(p, Decision::May),
            LpPbEffect::WasteNot { zombie } => {
                let card = match item.targets.first() {
                    Some(&Chosen::Object(id, _)) => id,
                    _ => return,
                };
                let t = self.types_of(card);
                if t.creature {
                    self.create_token(p, zombie);
                } else if t.land {
                    for _ in 0..2 {
                        self.players[p].pool.push(ManaSource::of(&[crate::Color::Black]));
                    }
                } else {
                    self.draw(p);
                }
            }
            LpPbEffect::ThatPlayerDrawsSeven => {
                let q = self.that_player(item);
                for _ in 0..7 {
                    self.draw(q);
                }
            }
            LpPbEffect::FeveredVisions => {
                let a = self.active;
                self.draw(a);
                if a != p && self.players[a].hand.len() >= 4 {
                    self.deal_damage(src, Target::Player(a), 2);
                }
            }
            LpPbEffect::EachOpponentLosesPerTappedCreature => {
                let n = self.creatures(p).filter(|&c| self.obj(c).tapped).count() as i32;
                if n > 0 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        self.lose_life(q, n);
                    }
                }
            }
            LpPbEffect::EachOpponentMillsHandSize => {
                for q in self.opponents(p).collect::<Vec<_>>() {
                    let n = self.players[q].hand.len();
                    self.mill(q, n);
                }
            }
            LpPbEffect::VialSmasher => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                if opponents.is_empty() {
                    return;
                }
                // "Choose an opponent at random": the game's random choice, not a player's.
                let q = opponents[self.rng.below(opponents.len())];
                let amount = item.amount;
                if amount <= 0 {
                    return;
                }
                if self.permanents(q).any(|x| self.types_of(x).planeswalker) {
                    self.ask(
                        p,
                        Decision::LpPbPlayerOrPlaneswalker {
                            source: src,
                            player: q,
                            amount,
                        },
                    );
                } else {
                    self.deal_damage(src, Target::Player(q), amount);
                }
            }
            LpPbEffect::ExileThenControllerManifests(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(id).controller;
                    self.move_to(id, Zone::Exile);
                    if let Some(top) = self.players[q].library.last().copied() {
                        self.manifest(q, top);
                    }
                }
            }
            LpPbEffect::BolasUltimate(slot) => {
                let n = slot as usize;
                if !legal.get(n).copied().unwrap_or(false) {
                    return;
                }
                let (target, q) = match item.targets.get(n) {
                    Some(&Chosen::Player(q)) => (Target::Player(q), q),
                    Some(&Chosen::Object(id, _)) => (Target::Object(id), self.obj(id).controller),
                    None => return,
                };
                self.deal_damage(src, target, 7);
                if let Some(r) = self.resolving.as_mut() {
                    let who = Who::Seat(q as u8);
                    r.remaining.push_front(Effect::SacrificePermanents { who, n: 7 });
                    r.remaining.push_front(Effect::Discard { who, n: 7 });
                }
            }
            LpPbEffect::YouAndDamagedPlayerDrawAmount => {
                let q = self.damaged_player(item);
                let n = item.amount.max(0);
                for who in [p, q] {
                    for _ in 0..n {
                        self.draw(who);
                    }
                }
            }
            LpPbEffect::SlotPlayerWheels(slot) => {
                if !legal.get(slot as usize).copied().unwrap_or(false) {
                    return;
                }
                if let Some(&Chosen::Player(q)) = item.targets.get(slot as usize) {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard);
                    }
                    for _ in 0..7 {
                        self.draw(q);
                    }
                }
            }
            LpPbEffect::SecondFromTop(slot) => {
                if let Some(id) = Game::slot_object(item, legal, slot) {
                    if let Some(pos) = self
                        .items
                        .iter()
                        .position(|i| i.kind == StackKind::Spell && i.source == id)
                    {
                        self.items.remove(pos);
                    }
                    let owner = self.obj(id).owner;
                    self.move_to(id, Zone::Library);
                    let lib = &mut self.players[owner].library;
                    let n = lib.len();
                    if n >= 2 && lib[n - 1] == id {
                        lib.swap(n - 1, n - 2); // the top is the end
                    }
                }
            }
            LpPbEffect::YourCreaturesBaseXEot => {
                let x = item.x as i32;
                let turn = self.turn;
                for c in self.creatures(p).collect::<Vec<_>>() {
                    let change = TypeChange {
                        turn,
                        base_pt: Some((x, x)),
                        ..TypeChange::default()
                    };
                    self.add_type_change(c, change);
                }
            }
            LpPbEffect::AddAnyColorsPerCount(count) => {
                let n = self.lppb_mana_count(count, p, src);
                let all = ManaSource::of(&crate::Color::ALL);
                self.players[p].pool.extend(std::iter::repeat_n(all, n));
            }
            LpPbEffect::AddColorlessPerCount(count) => {
                let n = self.lppb_mana_count(count, p, src);
                let c = ManaSource {
                    colorless: true,
                    ..ManaSource::default()
                };
                self.players[p].pool.extend(std::iter::repeat_n(c, n));
            }
            LpPbEffect::GainLifePerSubtypeOnBattlefield(sub) => {
                let n = self
                    .battlefield
                    .iter()
                    .filter(|&&x| self.has_subtype(x, sub))
                    .count();
                if n > 0 {
                    self.gain_life(p, n as i32);
                }
            }
            LpPbEffect::ReanimateWithMinusCounter(slot) => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone == Zone::Graveyard {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield && !self.cant_have_counters(c) {
                        let n = self.minus_counters_for(c, 1);
                        self.obj_mut(c).counters -= n; // a -1/-1 counter (CR 122.1)
                        self.w4c_gaps1_minus_put(c, n);
                    }
                }
            }
            LpPbEffect::ReanimateIfSubtype {
                slot,
                subtype,
                counters,
                tokens,
            } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.move_to_under(c, p);
                // "If it's an [subtype]": the permanent it became (CR 400.7: a new object).
                if self.obj(c).zone == Zone::Battlefield && self.has_subtype(c, subtype) {
                    self.add_counters(c, counters);
                    if let Some((def, n)) = tokens {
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
            LpPbEffect::CascadeYourHandSpellsThisTurn => {
                let turn = self.turn;
                self.lppb.cascade_turns.retain(|&(_, t, _)| t == turn);
                self.lppb.cascade_turns.push((p, turn, src));
            }
            LpPbEffect::WellOfIdeasDraw => {
                let a = self.active;
                for _ in 0..if a == p { 2 } else { 1 } {
                    self.draw(a);
                }
            }
            LpPbEffect::EachPlayerDiscardsHand => {
                for q in self.lppb_each_player(p) {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard); // discarded (CR 701.9)
                    }
                }
            }
            LpPbEffect::DamageActivePlayerUnlessCommander(n) => {
                let a = self.active;
                if !self.lpj_controls_commander(a) {
                    self.deal_damage(src, Target::Player(a), n);
                }
            }
            LpPbEffect::ActivePlayerLosesHalfLife => {
                let a = self.active;
                let life = self.players[a].life;
                if life > 0 {
                    self.lose_life(a, (life + 1) / 2); // rounded up
                }
            }
            LpPbEffect::SourceDamageSlotAmount(slot) => {
                let t = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal.get(slot as usize).copied().unwrap_or(true) => {
                        Target::Player(q)
                    }
                    _ => match Game::slot_object(item, legal, slot) {
                        Some(x) => Target::Object(x),
                        None => return,
                    },
                };
                if item.amount > 0 {
                    self.deal_damage(src, t, item.amount);
                }
            }
            LpPbEffect::PerSubtypeYouControl { sub, mult, e } => {
                let n = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count();
                let x = (n * mult as usize).min(u8::MAX as usize) as u8;
                let e = match *e {
                    Effect::Draw { who, .. } => Effect::Draw { who, n: x },
                    Effect::GainLife { who, .. } => Effect::GainLife { who, n: x as i32 },
                    Effect::Discard { who, .. } => Effect::Discard { who, n: x },
                    Effect::Mill { who, .. } => Effect::Mill { who, n: x },
                    Effect::Counters { slot, .. } => Effect::Counters { slot, n: x as i32 },
                    Effect::AddManaOneColor(_) => Effect::AddManaOneColor(x),
                    other => other,
                };
                let with_x = StackItem { x, ..item.clone() };
                self.run_effect(&with_x, legal, e);
            }
            LpPbEffect::SubtypeFromLibraryOrGraveyard(subs) => {
                // "your library and/or graveyard": the player chooses whether the library is
                // searched; only then is it shuffled.
                self.lppb.search_subs = Some(subs);
                self.ask(
                    p,
                    Decision::LpPbAsk {
                        source: src,
                        player: p,
                        why: LpPbWhy::SearchLibraryToo,
                    },
                );
            }
            LpPbEffect::ShuffleYourLibrary => self.shuffle_library(p),
            LpPbEffect::ExileThatPlayersTopCastThisTurnAnyColor => {
                let q = self.that_player(item);
                if let Some(&c) = self.players[q].library.last() {
                    self.move_to(c, Zone::Exile);
                    // "cast": a land can't be (CR 305.9).
                    if self.obj(c).zone == Zone::Exile && !self.def_of(c).types.land {
                        let turn = self.turn;
                        let o = self.obj_mut(c);
                        o.playable = Some((p, turn));
                        o.any_color_mana = true;
                    }
                }
            }
            LpPbEffect::GrowLoseHalfLife(who) => {
                for q in self.players_for(item, legal, who) {
                    let life = self.players[q].life;
                    if life > 0 {
                        self.lose_life(q, (life + 1) / 2); // rounded up
                    }
                }
            }
            LpPbEffect::GrowDestroyAllTappedCreatures => {
                let tapped: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.obj(x).tapped)
                    .collect();
                for x in tapped {
                    self.destroy(x);
                }
            }
            LpPbEffect::GrowRevealTopLandTappedElseDraw => {
                if let Some(&top) = self.players[p].library.last() {
                    if self.def_of(top).types.land {
                        self.move_to(top, Zone::Battlefield);
                        if self.obj(top).zone == Zone::Battlefield {
                            self.obj_mut(top).tapped = true;
                        }
                    } else {
                        self.draws_with_dredge(vec![(p, 1)], false);
                    }
                }
            }
            LpPbEffect::GrowTokensPerSacrificedPower { def } => {
                let n = self.lppb.sacrificed_power.clamp(0, 30) as u8;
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
            LpPbEffect::GrowCounterOntoVigilanceTrample => {
                let mine: Vec<ObjId> = self.creatures(p).collect();
                match mine.len() {
                    0 => {}
                    1 => self.grow_counter_onto(mine[0]),
                    _ => self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::GrowCounterOnto,
                        },
                    ),
                }
            }
            LpPbEffect::GrowDestroyAllChosenArtifactOrEnchantment => self.ask(
                p,
                Decision::LpPbAsk {
                    source: src,
                    player: p,
                    why: LpPbWhy::GrowArtifactOrEnchantment,
                },
            ),
            LpPbEffect::GrowDrawGreatestPower => {
                let n = self
                    .creatures(p)
                    .map(|c| self.power(c))
                    .max()
                    .unwrap_or(0)
                    .clamp(0, 60);
                for _ in 0..n {
                    self.draw(p);
                }
            }
            LpPbEffect::GrowTalentSacrificeThreeReturn => {
                self.lppb.talent.clear();
                if self.grow_talent_options(src, p).len() >= 3 {
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::GrowTalentSacrifice,
                        },
                    );
                }
            }
            LpPbEffect::GrowMelee => {
                // CR 702.121a: opponents attacked (directly: a planeswalker or battle is not its
                // controller or protector attacked).
                let mut attacked: Vec<PlayerId> = Vec::new();
                if let Some(c) = self.combat.as_ref() {
                    for &a in &c.attackers {
                        if self.obj(a).controller != p || c.at_planeswalker.iter().any(|e| e.0 == a) {
                            continue;
                        }
                        let q = self.defending_player(a);
                        if q != p && !attacked.contains(&q) {
                            attacked.push(q);
                        }
                    }
                }
                let n = attacked.len() as i32;
                if n > 0 && self.obj(src).zone == Zone::Battlefield {
                    let zcc = self.obj(src).zcc;
                    self.until_eot.push(Modifier {
                        obj: src,
                        zcc,
                        power: n,
                        toughness: n,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            LpPbEffect::GrowUntapCreaturesExtraCombatIfFirst => {
                for c in self.creatures(p).collect::<Vec<_>>() {
                    self.untap_by_effect(c);
                }
                if self.active == p && self.combats_this_turn <= 1 {
                    self.combats_after_this_phase = self.combats_after_this_phase.saturating_add(1);
                }
            }
            LpPbEffect::GrowTargetPlayerCopiesSource(slot) => {
                if let (Some(&Chosen::Player(q)), true) = (
                    item.targets.get(slot as usize),
                    legal.get(slot as usize).copied().unwrap_or(false),
                ) {
                    let def = self.obj(src).def;
                    self.last_created.clear();
                    for _ in 0..self.token_doubling(q) {
                        let id = self.add_card(q, def, Zone::Hand);
                        self.obj_mut(id).copy_token = true;
                        self.move_to(id, Zone::Battlefield);
                        self.last_created.push(id);
                    }
                }
            }
            LpPbEffect::G5(g) => self.g5_effect(item, legal, g),
            LpPbEffect::G9(g) => self.g9_effect(item, legal, g), // game/grow9.rs
            LpPbEffect::G13(g) => self.g13_effect(item, legal, g), // game/grow13.rs
            LpPbEffect::GrowReflexiveSacrificedPower(n) => {
                let amount = self.lppb.sacrificed_power.max(0);
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n as usize),
                    amount,
                    ..Game::casting(src, p)
                });
                self.w4cct_apart(src, n as usize); // reflexive
            }
            LpPbEffect::AminatouRotate => {
                if self.n_players() > 2 {
                    self.lppb.rotating = true;
                    let why = LpPbWhy::LeftOrRight;
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why,
                        },
                    );
                } else {
                    self.lppb_rotate(src, true); // two seats: left and right are the same player
                }
            }
            LpPbEffect::Harness => {
                if self.obj(src).zone == Zone::Battlefield && !self.lppb_harnessed(src) {
                    let zcc = self.obj(src).zcc;
                    self.lppb.harnessed.push((src, zcc));
                }
            }
            LpPbEffect::TokenCopyOfExtraRobot => {
                if let Some(a) = item.extra.filter(|&a| self.obj(a).zone == Zone::Battlefield) {
                    for _ in 0..self.token_doubling(p) {
                        if let Some(t) = self.token_copy_of(p, a) {
                            if !self.types_of(t).creature {
                                self.add_type_change(
                                    t,
                                    TypeChange {
                                        turn: u32::MAX,
                                        creature: true,
                                        base_pt: Some((2, 2)),
                                        subtypes: &["Robot", "Villain"],
                                        ..TypeChange::default()
                                    },
                                );
                            }
                        }
                    }
                }
            }
            LpPbEffect::SlotBecomesCopyEot {
                to,
                of,
                artifact,
                nonlegendary,
            } => {
                let (t, o) = (
                    Game::slot_object(item, legal, to),
                    Game::slot_object(item, legal, of),
                );
                if let (Some(t), Some(o)) = (t, o) {
                    if t != o
                        && self.obj(t).zone == Zone::Battlefield
                        && self.obj(o).zone == Zone::Battlefield
                    {
                        let (zcc, before, def) = (self.obj(t).zcc, self.obj(t).def, self.obj(o).def);
                        self.copy_until_eot.push((t, zcc, before));
                        self.become_copy(t, def);
                        if artifact {
                            let turn = self.turn;
                            self.add_type_change(
                                t,
                                TypeChange {
                                    turn,
                                    artifact: true,
                                    ..TypeChange::default()
                                },
                            );
                        }
                        if nonlegendary {
                            let turn = self.turn;
                            self.lppb.nonlegendary.push((t, zcc, turn));
                        }
                    }
                }
            }
            LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype } => {
                if let Some(&c) = self.players[p].library.last() {
                    self.move_to(c, Zone::Exile);
                    let ok = creature_subtype
                        .is_none_or(|sub| self.def_of(c).types.creature && self.has_subtype(c, sub));
                    if ok && self.obj(c).zone == Zone::Exile {
                        let until = self.next_turn_of(p);
                        self.obj_mut(c).playable = Some((p, until));
                    }
                }
            }
            LpPbEffect::SwarmToken { insect } => {
                let lands = self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.def_of(c).types.land)
                    .count();
                if lands >= 7 && self.obj(src).zone == Zone::Battlefield {
                    let zcc = self.obj(src).zcc;
                    self.tapped_token_copies(p, vec![(src, zcc)]);
                } else {
                    self.create_token(p, insect);
                    for t in self.last_created.clone() {
                        self.obj_mut(t).tapped = true;
                    }
                }
            }
            LpPbEffect::TapAnyNumberOfSubtypeDraw(sub) => {
                self.lppb.tapping = Some((sub, 0));
                self.lppb_tap_next(src, p);
            }
            LpPbEffect::WinIfSubtypeDifferentNames(sub, n) => {
                let mut names: Vec<&str> = self
                    .permanents(p)
                    .filter(|&x| self.has_subtype(x, sub))
                    .map(|x| self.def_of(x).name.as_str())
                    .collect();
                names.sort_unstable();
                names.dedup();
                if names.len() >= n as usize {
                    self.win_game(p);
                }
            }
            LpPbEffect::PdVoteRedhornOrMoria
            | LpPbEffect::PdRedhornSearch
            | LpPbEffect::PdMoriaReturn
            | LpPbEffect::PdSecretCouncilVote
            | LpPbEffect::PdSecretCouncilDraw
            | LpPbEffect::PdSecretCouncilPut(_) => self.pdv_effect(item, legal, e), // game/pd_vote.rs
            LpPbEffect::KeeneLook => {
                let lib = &self.players[p].library;
                self.lppb.keene = lib.iter().rev().take(9).copied().collect();
                if self
                    .lppb
                    .keene
                    .iter()
                    .any(|&c| self.def_of(c).subtypes.iter().any(|s| s == "Gate"))
                {
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::KeeneGate,
                        },
                    );
                } else {
                    self.lppb_keene_rest(p);
                }
            }
            LpPbEffect::ReturnTargetsAnimatedIfX { min_x } => {
                let cards: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .collect();
                for &c in &cards {
                    if self.obj(c).zone != Zone::Graveyard {
                        continue;
                    }
                    self.move_to_under(c, p);
                    if item.x >= min_x && self.obj(c).zone == Zone::Battlefield {
                        // CR 205.1b: a 4/4 creature in addition to its other types.
                        self.obj_mut(c).eot_creature = Some((u32::MAX, 4, 4, "", crate::Keywords::NONE));
                    }
                }
                self.entered_together(&cards);
            }
            LpPbEffect::Cipher => {
                // CR 702.99a: only the spell card itself, while it's still on the stack.
                let card = self.obj(src);
                if item.kind == StackKind::Spell
                    && !card.card_copy
                    && card.zone == Zone::Stack
                    && self.creatures(p).next().is_some()
                {
                    self.ask(
                        p,
                        Decision::LpPbAsk {
                            source: src,
                            player: p,
                            why: LpPbWhy::CipherOnto,
                        },
                    );
                }
            }
            LpPbEffect::CastCipherCopy => {
                if self.obj(src).zone == Zone::Exile {
                    let def = self.obj(src).def;
                    let copy = self.add_card(p, def, Zone::Exile);
                    let o = self.obj_mut(copy);
                    o.card_copy = true;
                    o.cast_free = true;
                    self.free_casts.push(copy);
                    self.free_caster = p;
                }
            }
            LpPbEffect::JoinForcesDraw => {
                // CR 101.4: starting with you, in turn order.
                self.ask_pay_any_amount(p, crate::effect::LPPB_JOIN_FORCES_DRAW, Vec::new());
            }
            LpPbEffect::FriendOrFoeFury => {
                let order = self.lppb_each_player(p);
                self.lppb.fury = Some((order, Vec::new()));
                self.lppb_fury_next(src, p);
            }
            LpPbEffect::VillainousDiscardOrDamage => {
                self.lppb.villains = self.opponents(p).collect();
                self.lppb_villain_next(src);
            }
            LpPbEffect::ActivePlayerSacrificesCreatureOrDamage(n) => {
                let a = self.active;
                if self.creatures(a).next().is_some() {
                    self.ask(
                        a,
                        Decision::LpPbAsk {
                            source: src,
                            player: a,
                            why: LpPbWhy::SacrificeOrDamage,
                        },
                    );
                } else {
                    self.deal_damage(src, Target::Player(a), n);
                }
            }
            LpPbEffect::SecretNumbersWheel => {
                let left: Vec<PlayerId> = self.apnap().collect();
                self.mpmd_open(src, left.clone()); // hidden until revealed together (game/mp_md.rs)
                self.lppb.numbers = Some(LpPbNumbers {
                    card: src,
                    up_to: None,
                    left,
                    chosen: Vec::new(),
                });
                self.lppb_number_next();
            }
            LpPbEffect::EachPlayerDrawsUpTo(n) => {
                let left: Vec<PlayerId> = self.apnap().collect();
                self.lppb.numbers = Some(LpPbNumbers {
                    card: src,
                    up_to: Some(n),
                    left,
                    chosen: Vec::new(),
                });
                self.lppb_number_next();
            }
            LpPbEffect::ShuffleHandGraveyardExileTen => {
                for q in self.lppb_each_player(p) {
                    let cards: Vec<ObjId> = self.players[q]
                        .hand
                        .iter()
                        .chain(self.players[q].graveyard.iter())
                        .copied()
                        .collect();
                    for c in cards {
                        self.move_to(c, Zone::Library);
                    }
                    self.shuffle_library(q);
                }
                for _ in 0..10 {
                    if let Some(&c) = self.players[p].library.last() {
                        self.move_to(c, Zone::Exile);
                    }
                }
            }
            LpPbEffect::CreateTokensPerSubtype { def, sub } => {
                let n = self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count();
                for _ in 0..n {
                    self.create_token(p, def);
                }
            }
            LpPbEffect::DestroySlotToughnessAtMostX(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.toughness(c) <= item.x as i32 {
                        self.run_effect(item, legal, Effect::Destroy(slot));
                    }
                }
            }
            LpPbEffect::EachOpponentLosesXYouGainX => {
                let x = item.x as i32;
                if x > 0 {
                    for q in self.opponents(p).collect::<Vec<_>>() {
                        self.lose_life(q, x);
                    }
                    self.gain_life(p, x);
                }
            }
            LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).types.enchantment)
                    .collect();
                for c in cards {
                    if self.def_of(c).aura {
                        continue; // nothing chosen to enchant: it stays (simplified, CR 303.4g)
                    }
                    self.move_to_under(c, p);
                }
            }
            LpPbEffect::EnchantedMustBeBlocked => {
                if let Some((c, _)) = self.obj(src).attached_to {
                    let entry = (c, self.obj(c).zcc, self.turn);
                    self.must_be_blocked.push(entry);
                }
            }
            LpPbEffect::EnchantedControllerLosesYouGain(n) => {
                if let Some((c, _)) = self.obj(src).attached_to {
                    let q = self.obj(c).controller;
                    self.lose_life(q, n);
                    self.gain_life(p, n);
                }
            }
            LpPbEffect::AttackersAtYourOpponentsGetTwo => {
                let attacking: Vec<ObjId> = match &self.combat {
                    Some(c) => c.attackers.clone(),
                    None => return,
                };
                for a in attacking {
                    let defender = self.defending_player(a);
                    if defender != p && self.obj(a).zone == Zone::Battlefield {
                        let zcc = self.obj(a).zcc;
                        self.until_eot.push(Modifier {
                            obj: a,
                            zcc,
                            power: 2,
                            toughness: 0,
                            keywords: Keywords::NONE,
                            dies: None,
                        });
                    }
                }
            }
        }
    }

    /// `Decision::LpPbPlayerOrPlaneswalker`: `Pick` a planeswalker of `player`'s, or `No` for the
    /// player.
    pub(super) fn lppb_decide(&mut self, _p: PlayerId, d: Decision, a: Action) {
        if let Decision::LpPbAsk { source, player, why } = d {
            if Game::grpd_why(why) {
                return self.grpd_answer(source, player, why, a); // pool-grow round 3 (game/gr_pd.rs)
            }
            match why {
                LpPbWhy::GrPdMayDraw
                | LpPbWhy::GrPdGluntchCounters
                | LpPbWhy::GrPdGluntchDraw
                | LpPbWhy::GrPdGluntchTreasures
                | LpPbWhy::GrPdGluntchCreature
                | LpPbWhy::GrPdMoney
                | LpPbWhy::GrPdFriends
                | LpPbWhy::GrPdEvidence
                | LpPbWhy::GrPdVoteAgain
                | LpPbWhy::GrPdElspethPick
                | LpPbWhy::GrPdTransmuteSacrifice
                | LpPbWhy::GrPdTransmuteSearch
                | LpPbWhy::GrPdTransmutePay
                | LpPbWhy::GrPdAttachAura
                | LpPbWhy::GrPdDuneblastKeep
                | LpPbWhy::GrPdKarnExiled
                | LpPbWhy::GrPdVivienSacrifice
                | LpPbWhy::GrPdVivienMilled
                | LpPbWhy::GrPdEachSacrifice
                | LpPbWhy::GrPdRecruitDiscard
                | LpPbWhy::GrPdBarrowMill
                | LpPbWhy::GrPdBarrowTake
                | LpPbWhy::GrPdFaramirOpponent
                | LpPbWhy::GrPdInvokeDespair
                | LpPbWhy::GrPdKillingWave
                | LpPbWhy::GrPdMasteryCopy
                | LpPbWhy::GrPdTeferiReturn
                | LpPbWhy::GrPdThoughtLash
                | LpPbWhy::GrPdZenosPick
                | LpPbWhy::GrPdShinryuOpponent
                | LpPbWhy::GrPdCourtDiscard => {} // answered above
                LpPbWhy::FriendOrFoe => {
                    if a == Action::No {
                        if let Some((_, foes)) = self.lppb.fury.as_mut() {
                            foes.push(player);
                        }
                    }
                    let caster = _p;
                    self.lppb_fury_next(source, caster);
                }
                LpPbWhy::VillainousChoice => {
                    if a == Action::Yes {
                        // Discard the hand, then draw that many minus one.
                        let hand = self.players[player].hand.clone();
                        let n = hand.len();
                        for c in hand {
                            self.move_to(c, Zone::Graveyard);
                        }
                        for _ in 0..n.saturating_sub(1) {
                            self.draw(player);
                        }
                    } else {
                        let n = self.players[player].hand.len() as i32;
                        if n > 0 {
                            self.deal_damage(source, Target::Player(player), n);
                        }
                    }
                    self.lppb_villain_next(source);
                }
                LpPbWhy::AssistWho => {} // answered before resolution (`lppb_assist_chosen`)
                LpPbWhy::SearchLibraryToo => {
                    let subs = self.lppb.search_subs.take().unwrap_or(&[]);
                    let library = a == Action::Yes;
                    let zones: Vec<ObjId> = if library {
                        self.players[player]
                            .library
                            .iter()
                            .chain(&self.players[player].graveyard)
                            .copied()
                            .collect()
                    } else {
                        self.players[player].graveyard.clone()
                    };
                    let cards: Vec<ObjId> = zones
                        .into_iter()
                        .filter(|&c| {
                            self.def_of(c)
                                .subtypes
                                .iter()
                                .any(|s| subs.iter().any(|t| s == t))
                        })
                        .collect();
                    if library {
                        // "If you search your library this way, shuffle", after the card is put.
                        if let Some(r) = self.resolving.as_mut() {
                            r.remaining
                                .push_front(Effect::LaneLpPb(LpPbEffect::ShuffleYourLibrary));
                        }
                    }
                    if !cards.is_empty() {
                        let pick = Pick::SubtypesAny(subs);
                        self.ask(
                            player,
                            Decision::LookPick {
                                cards,
                                pick,
                                to: LookTo::Battlefield,
                                rest: None,
                            },
                        );
                    }
                }
                LpPbWhy::VoteRedhornOrMoria | LpPbWhy::SecretVotePlayer => {
                    self.pdv_voted(source, player, why, a) // lane PD (game/pd_vote.rs)
                }
                // Order of Succession (lane PC, game/lp_pc_l.rs).
                // Aminatou's −6 (`lppb.rotating`) or Order of Succession (lane PC, game/lp_pc_l.rs).
                LpPbWhy::LeftOrRight if std::mem::take(&mut self.lppb.rotating) => {
                    self.lppb_rotate(source, a == Action::Yes)
                }
                LpPbWhy::LeftOrRight => self.lpl_succession(player, a == Action::Yes),
                LpPbWhy::TapToDraw => match a {
                    Action::Pick(c) => {
                        self.become_tapped(c);
                        if let Some(t) = self.lppb.tapping.as_mut() {
                            t.1 = t.1.saturating_add(1);
                        }
                        self.lppb_tap_next(source, player);
                    }
                    _ => {
                        let (_, n) = self.lppb.tapping.take().unwrap_or(("", 0));
                        for _ in 0..n {
                            self.draw(player);
                        }
                    }
                },
                LpPbWhy::KeeneGate => {
                    if let Action::Pick(c) = a {
                        self.lppb.keene.retain(|&x| x != c);
                        self.move_to(c, Zone::Battlefield);
                    }
                    self.lppb_keene_rest(player);
                }
                LpPbWhy::CipherOnto => {
                    if let Action::Pick(c) = a {
                        if self.obj(source).zone == Zone::Stack && self.obj(c).zone == Zone::Battlefield {
                            self.move_to(source, Zone::Exile);
                            let (cz, kz) = (self.obj(c).zcc, self.obj(source).zcc);
                            self.lppb.ciphers.push((c, cz, source, kz));
                        }
                    }
                }
                LpPbWhy::G5Pick => self.g5_decide(source, player, a),
                LpPbWhy::G13Pick => self.g13_decide(a), // game/grow13.rs
                LpPbWhy::W3cFPick(_) => self.w3cf_decide(a), // game/w3c_f.rs
                LpPbWhy::W3cHPick(_) => self.w3ch_decide(a), // game/w3c_h.rs
                LpPbWhy::W4cOnes2Pick(ask) => self.w4c_ones2_decide(source, player, ask, a), // game/w4c_ones2.rs
                LpPbWhy::W4cControlPick(ask) => self.w4c_control_decide(source, player, ask, a), // game/w4c_control.rs
                LpPbWhy::W4cOneoff2Pick(k) => self.w4c_oneoff2_answer(k, source, player, a),
                LpPbWhy::W4cEachpickPick(k) => self.w4c_eachpick_answer(k, player, a),
                LpPbWhy::W4cGaps1Pick(k) => self.w4c_gaps1_answer(k, player, a),
                LpPbWhy::W4cMassOddOrEven => self.w4cmass.chosen_odd = Some(a == Action::Mode(1)),
                LpPbWhy::W4cBatchPick(ask) => self.w4cbatch_answer(source, player, ask, a), // game/w4c_batch.rs
                LpPbWhy::W4cRestrictPick(_) => self.w4rs_decide(a), // game/w4c_restrict.rs
                LpPbWhy::W4cFill4Pick(ask) => self.w4c_fill4_decide(player, ask, a), // game/w4c_fill4.rs
                LpPbWhy::GrowCounterOnto => {
                    if let Action::Pick(c) = a {
                        self.grow_counter_onto(c);
                    }
                }
                LpPbWhy::GrowArtifactOrEnchantment => {
                    let artifact = a == Action::Yes;
                    let doomed: Vec<ObjId> = self
                        .battlefield
                        .iter()
                        .copied()
                        .filter(|&x| {
                            let t = self.types_of(x);
                            if artifact {
                                t.artifact
                            } else {
                                t.enchantment
                            }
                        })
                        .collect();
                    for x in doomed {
                        self.destroy(x);
                    }
                }
                LpPbWhy::GrowTalentSacrifice => match a {
                    Action::Pick(c) => {
                        self.lppb.talent.push(c);
                        if self.lppb.talent.len() < 3 {
                            self.ask(
                                player,
                                Decision::LpPbAsk {
                                    source,
                                    player,
                                    why: LpPbWhy::GrowTalentSacrifice,
                                },
                            );
                        } else {
                            for c in std::mem::take(&mut self.lppb.talent) {
                                if self.obj(c).zone == Zone::Battlefield {
                                    self.move_to(c, Zone::Graveyard);
                                    self.sacrificed(c, player);
                                }
                            }
                            let cards = self.grow_talent_creature_cards(player);
                            match cards.len() {
                                0 => {}
                                1 => self.grow_talent_return(cards[0], player),
                                _ => self.ask(
                                    player,
                                    Decision::LpPbAsk {
                                        source,
                                        player,
                                        why: LpPbWhy::GrowTalentReturn,
                                    },
                                ),
                            }
                        }
                    }
                    _ => self.lppb.talent.clear(), // not sacrificing: nothing returns
                },
                LpPbWhy::GrowTalentReturn => {
                    if let Action::Pick(c) = a {
                        self.grow_talent_return(c, player);
                    }
                }
                LpPbWhy::SacrificeOrDamage => match a {
                    Action::Pick(c) if self.obj(c).zone == Zone::Battlefield => {
                        self.move_to(c, Zone::Graveyard);
                        self.sacrificed(c, player);
                    }
                    _ => self.deal_damage(source, Target::Player(player), 2), // Mogis's 2
                },
            }
            return;
        }
        if let Decision::LpPbPlayerOrPlaneswalker {
            source,
            player,
            amount,
        } = d
        {
            let target = match a {
                Action::Pick(pw) => Target::Object(pw),
                _ => Target::Player(player),
            };
            self.deal_damage(source, target, amount);
        }
    }

    /// The legal answers to lane PB's decisions.
    pub(super) fn lppb_legal(&self, d: &Decision) -> Vec<Action> {
        match d {
            Decision::LpPbAsk { player, why, .. } if Game::grpd_why(*why) => {
                self.grpd_legal(*player, *why) // pool-grow round 3 (game/gr_pd.rs)
            }
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cOneoff2Pick(k),
            } => self.w4c_oneoff2_legal(*k, *source, *player), // game/w4c_oneoff2.rs
            Decision::LpPbAsk {
                source,
                player,
                why: LpPbWhy::W4cEachpickPick(k),
            } => self.w4c_eachpick_legal(*k, *source, *player), // game/w4c_eachpick.rs
            Decision::LpPbAsk {
                player,
                why: LpPbWhy::W4cGaps1Pick(k),
                ..
            } => self.w4c_gaps1_legal(*k, *player), // game/w4c_gaps1.rs
            Decision::LpPbAsk { player, why, .. } => match why {
                LpPbWhy::GrPdMayDraw
                | LpPbWhy::GrPdGluntchCounters
                | LpPbWhy::GrPdGluntchDraw
                | LpPbWhy::GrPdGluntchTreasures
                | LpPbWhy::GrPdGluntchCreature
                | LpPbWhy::GrPdMoney
                | LpPbWhy::GrPdFriends
                | LpPbWhy::GrPdEvidence
                | LpPbWhy::GrPdVoteAgain
                | LpPbWhy::GrPdElspethPick
                | LpPbWhy::GrPdTransmuteSacrifice
                | LpPbWhy::GrPdTransmuteSearch
                | LpPbWhy::GrPdTransmutePay
                | LpPbWhy::GrPdAttachAura
                | LpPbWhy::GrPdDuneblastKeep
                | LpPbWhy::GrPdKarnExiled
                | LpPbWhy::GrPdVivienSacrifice
                | LpPbWhy::GrPdVivienMilled
                | LpPbWhy::GrPdEachSacrifice
                | LpPbWhy::GrPdRecruitDiscard
                | LpPbWhy::GrPdBarrowMill
                | LpPbWhy::GrPdBarrowTake
                | LpPbWhy::GrPdFaramirOpponent
                | LpPbWhy::GrPdInvokeDespair
                | LpPbWhy::GrPdKillingWave
                | LpPbWhy::GrPdMasteryCopy
                | LpPbWhy::GrPdTeferiReturn
                | LpPbWhy::GrPdThoughtLash
                | LpPbWhy::GrPdZenosPick
                | LpPbWhy::GrPdShinryuOpponent
                | LpPbWhy::GrPdCourtDiscard => Vec::new(), // above
                LpPbWhy::SacrificeOrDamage => self
                    .creatures(*player)
                    .map(Action::Pick)
                    .chain(std::iter::once(Action::No))
                    .collect(),
                LpPbWhy::FriendOrFoe
                | LpPbWhy::VillainousChoice
                | LpPbWhy::SearchLibraryToo
                | LpPbWhy::VoteRedhornOrMoria
                | LpPbWhy::LeftOrRight
                | LpPbWhy::GrowArtifactOrEnchantment => vec![Action::Yes, Action::No],
                LpPbWhy::GrowCounterOnto => self.creatures(*player).map(Action::Pick).collect(),
                LpPbWhy::G5Pick => self.g5_legal(*player),
                LpPbWhy::G13Pick => self.g13_legal(),
                LpPbWhy::W3cFPick(_) => self.w3cf_legal(),
                LpPbWhy::W3cHPick(_) => self.w3ch_legal(),
                LpPbWhy::W4cOnes2Pick(ask) => self.w4c_ones2_legal(d, *player, *ask), // game/w4c_ones2.rs
                LpPbWhy::W4cControlPick(ask) => self.w4c_control_legal(*player, *ask), // game/w4c_control.rs
                LpPbWhy::W4cOneoff2Pick(_) | LpPbWhy::W4cEachpickPick(_) | LpPbWhy::W4cGaps1Pick(_) => {
                    Vec::new() // above
                }
                LpPbWhy::W4cMassOddOrEven => vec![Action::Mode(0), Action::Mode(1)],
                LpPbWhy::W4cBatchPick(ask) => self.w4cbatch_legal(*player, *ask),
                LpPbWhy::W4cRestrictPick(ask) => self.w4rs_legal(*ask), // game/w4c_restrict.rs
                LpPbWhy::W4cFill4Pick(ask) => self.w4c_fill4_legal(*ask), // game/w4c_fill4.rs
                LpPbWhy::GrowTalentReturn => self
                    .grow_talent_creature_cards(*player)
                    .into_iter()
                    .map(Action::Pick)
                    .collect(),
                LpPbWhy::GrowTalentSacrifice => {
                    let Decision::LpPbAsk { source, .. } = d else {
                        unreachable!()
                    };
                    self.grow_talent_options(*source, *player)
                        .into_iter()
                        .filter(|c| !self.lppb.talent.contains(c))
                        .map(Action::Pick)
                        .chain(std::iter::once(Action::No))
                        .collect()
                }
                LpPbWhy::SecretVotePlayer => {
                    self.pdv_players().into_iter().map(Action::ChoosePlayer).collect()
                }
                LpPbWhy::TapToDraw => {
                    let sub = self.lppb.tapping.map_or("", |t| t.0);
                    self.permanents(*player)
                        .filter(|&x| !self.obj(x).tapped && self.has_subtype(x, sub))
                        .map(Action::Pick)
                        .chain(std::iter::once(Action::No))
                        .collect()
                }
                LpPbWhy::KeeneGate => self
                    .lppb
                    .keene
                    .iter()
                    .copied()
                    .filter(|&c| self.def_of(c).subtypes.iter().any(|s| s == "Gate"))
                    .map(Action::Pick)
                    .chain(std::iter::once(Action::No))
                    .collect(),
                LpPbWhy::CipherOnto => self
                    .creatures(*player)
                    .map(Action::Pick)
                    .chain(std::iter::once(Action::No))
                    .collect(),
                LpPbWhy::AssistWho => {
                    let Decision::LpPbAsk { source, .. } = d else {
                        unreachable!()
                    };
                    let (generic, need) = self.lppb_assist_need(*player, *source);
                    let mut v: Vec<Action> = self
                        .opponents(*player)
                        .filter(|&q| self.lppb_payable_generic(q, generic) >= need.max(1))
                        .map(Action::ChoosePlayer)
                        .collect();
                    if need == 0 {
                        v.push(Action::No);
                    }
                    v
                }
            },
            Decision::LpPbPlayerOrPlaneswalker { player, .. } => self
                .permanents(*player)
                .filter(|&x| self.types_of(x).planeswalker)
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Wheel and Deal: a player already chosen for another of the spell's slots can't be chosen
    /// again (one "target" word, CR 115.3).
    pub(super) fn lppb_player_taken(&self, item: &StackItem, q: PlayerId) -> bool {
        self.def_of(item.source).lp_pb.distinct_player_targets && item.targets.contains(&Chosen::Player(q))
    }

    /// Folio of Fancies: "Players have no maximum hand size."
    pub(super) fn lppb_players_no_max_hand_size(&self) -> bool {
        self.lppb.no_max_hand_seen
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_pb.players_no_max_hand_size && !self.lost_abilities(x))
    }

    /// Kederekt Parasite: "if you control a red permanent".
    pub(super) fn lppb_controls_red(&self, p: PlayerId) -> bool {
        self.permanents(p).any(|x| self.colors_of(x)[3])
    }

    /// Solphim: 2 per Solphim the source's controller controls, for noncombat damage to an
    /// opponent or a permanent an opponent controls.
    #[inline]
    pub(super) fn lppb_doubling(&self, source: ObjId, target: Target) -> i32 {
        if !self.lppb.doubling_seen || self.in_combat_damage {
            return 1;
        }
        let c = self.obj(source).controller;
        let to_opponent = match target {
            Target::Player(q) => q != c,
            Target::Object(id) => self.obj(id).controller != c,
        };
        if !to_opponent {
            return 1;
        }
        let n = self
            .permanents(c)
            .filter(|&x| {
                self.def_of(x).lp_pb.doubles_noncombat_damage_to_opponents && !self.lost_abilities(x)
            })
            .count();
        1 << n.min(10)
    }

    /// Hour of Devastation: the creatures that lost indestructible this turn.
    pub(super) fn lppb_keywords_lost(&self, id: ObjId, k: Keywords) -> Keywords {
        if self.lppb.lose_indestructible.is_empty() {
            return k;
        }
        let o = self.obj(id);
        if self.lppb.lose_indestructible.iter().any(|&(x, zcc, turn)| {
            x == id && zcc == o.zcc && turn == self.turn && o.zone == Zone::Battlefield
        }) {
            return k.without(Keywords::INDESTRUCTIBLE);
        }
        k
    }

    /// Nightscape Familiar: the discount for a blue or red spell `p` casts.
    pub(super) fn lppb_spell_discount(&self, p: PlayerId, def: &CardDef) -> u8 {
        if !self.lppb.discount_seen || !(def.colors[1] || def.colors[3]) {
            return 0; // no Nightscape Familiar in this game, or not a blue or red spell
        }
        self.permanents(p)
            .filter(|&x| !self.lost_abilities(x))
            .map(|x| self.def_of(x).lp_pb.blue_red_spell_discount)
            .sum()
    }

    /// Sosuke: each creature a Warrior dealt combat damage to in this step, for each Sosuke its
    /// controller controls.
    pub(super) fn lppb_combat_damage(&mut self, events_before: usize) {
        if !self.lppb.warrior_hits_seen {
            return;
        }
        let mut hits: Vec<(ObjId, usize, ObjId, u32)> = Vec::new();
        for e in &self.events[events_before..] {
            let Event::Damage {
                source,
                target: Target::Object(id),
                amount,
            } = *e
            else {
                continue;
            };
            if amount <= 0 || !self.types_of(id).creature || !self.has_subtype(source, "Warrior") {
                continue;
            }
            let c = self.obj(source).controller;
            for s in self.permanents(c) {
                if self.lost_abilities(s) {
                    continue;
                }
                if let Some(n) = self.def_of(s).lp_pb.warrior_hits_destroy_trigger {
                    let zcc = self.obj(id).zcc;
                    if !hits.iter().any(|h| h.0 == s && h.2 == id && h.3 == zcc) {
                        hits.push((s, n, id, zcc));
                    }
                }
            }
        }
        self.lppb.destroy_at_end_of_combat.extend(hits);
    }

    /// The end of combat step begins: Sosuke's delayed triggers (CR 603.7, 511.2).
    pub(super) fn lppb_end_of_combat(&mut self) {
        for (s, n, id, zcc) in std::mem::take(&mut self.lppb.destroy_at_end_of_combat) {
            let controller = self.obj(s).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                targets: vec![Chosen::Object(id, zcc)],
                ..Game::casting(s, controller)
            });
            self.w4cct_apart(s, n); // delayed
        }
    }

    /// Spells `p` casts: Vial Smasher's "Whenever you cast your first spell each turn" (the spell's
    /// mana value as `amount`, the spell as `extra`), Spider Manifestation's "a spell with mana
    /// value 4 or greater" and Lullmage's Familiar's "a kicked spell".
    pub(super) fn lppb_spell_cast(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        if self.lppb.lock_seen && !self.def_of(card).types.creature {
            let turn = self.turn;
            let e = &mut self.lppb.noncreature_cast[p];
            *e = if e.0 == turn { (turn, e.1 + 1) } else { (turn, 1) };
        }
        if !self.lppb.spent.is_empty() {
            self.lppb_spend_triggers(card, mv);
        }
        if !self.lppb.next_bird.is_empty() {
            self.lppb_next_bird(p, card);
        }
        if self.lppb.g5.cast_seen {
            self.g5_spell_cast(p, card, mv); // Imoti, Kolaghan, Helga (game/grow5.rs)
        }
        if self.lppb.g9.cast_seen {
            self.g9_spell_cast(p, card); // Magebane, Ruric Thar, Nullstone (game/grow9.rs)
        }
        if self.lppb.g13.cast_seen {
            self.g13_spell_cast(p, card); // Bloodbond March (game/grow13.rs)
        }
        if !self.lppb.assist_credit.is_empty() {
            self.lppb.assist_credit.retain(|e| e.0 != card); // the cost is paid
        }
        let mut big: Vec<u32> = self
            .permanents(p)
            .filter(|_| self.lppb.cast_mv_seen)
            .filter_map(|x| {
                self.def_of(x).triggers.iter().find_map(|t| match t.when {
                    When::LpPbYouCastMvAtLeast(n) => Some(n),
                    _ => None,
                })
            })
            .collect();
        big.sort_unstable();
        big.dedup(); // one event: each such trigger once (CR 603.2)
        for n in big {
            if mv >= n {
                self.fire(p, When::LpPbYouCastMvAtLeast(n), None);
            }
        }
        if self.obj(card).kicked {
            self.fire(p, When::LpPbYouCastKicked, None);
        }
        if !self.obj(card).from_hand {
            let before = self.triggered.len();
            self.fire(p, When::LpPbYouCastNotFromHand, None);
            for t in &mut self.triggered[before..] {
                t.amount = mv as i32;
            }
        }
        // Yidris: spells cast from your hand this turn gain cascade, once per resolved trigger.
        let turn = self.turn;
        let yidris: Vec<ObjId> = self
            .lppb
            .cascade_turns
            .iter()
            .filter(|&&(q, t, _)| q == p && t == turn)
            .map(|&(_, _, y)| y)
            .collect();
        if self.obj(card).from_hand {
            for y in yidris {
                if let Some(n) = self.def_of(y).lp_pb.cascade_trigger {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        ..Game::casting(y, p)
                    });
                    self.w4cct_apart(y, n); // granted
                }
            }
        }
        if self.spells_cast[p] != 1 {
            return;
        }
        let before = self.triggered.len();
        self.fire(p, When::LpPbYouCastFirstSpellEachTurn, None);
        for t in &mut self.triggered[before..] {
            t.extra = Some(card);
            t.amount = mv as i32;
        }
    }

    /// Roar of Resistance: "Whenever one or more creatures attack", for each player's.
    pub(super) fn lppb_attacks_declared(&mut self) {
        let seats: Vec<PlayerId> = self.apnap().collect();
        for p in seats {
            self.fire(p, When::LpPbCreaturesAttack, None);
        }
    }

    /// Whether `src`'s mana may pay for `spell` under its "Spend this mana only to ..." (CR 106.6):
    /// a spell by its types and subtypes, an ability by its source. Unrestricted sources: always.
    pub(super) fn lppb_mana_may_pay(&self, src: ObjId, spell: PayFor) -> bool {
        let Some(only) = self.def_of(src).lp_pb.mana_only_for else {
            return true;
        };
        match (only, spell) {
            (LpPbManaUse::ArtifactSpellsOrAbilities, PayFor::Spell(c) | PayFor::Ability(c)) => {
                self.types_of(c).artifact
            }
            (LpPbManaUse::SubtypeSpellsOrAbilities(sub), PayFor::Spell(c) | PayFor::Ability(c)) => {
                self.has_subtype(c, sub)
            }
            (LpPbManaUse::NoncreatureSpells, PayFor::Spell(c)) => !self.def_of(c).types.creature,
            // Gwenna, Eyes of Gaea: creature spells, or abilities of creature sources.
            (LpPbManaUse::CreatureSpellsOrAbilities, PayFor::Spell(c) | PayFor::Ability(c)) => {
                self.types_of(c).creature
            }
            (LpPbManaUse::ElementalOrChandraPlaneswalkerSpell, PayFor::Spell(c)) => {
                self.has_subtype(c, "Elemental")
                    || (self.types_of(c).planeswalker && self.has_subtype(c, "Chandra"))
            }
            _ => false,
        }
    }

    /// The lane's mana counts ([`ManaCount`]'s `LpPb` variants) for `p`.
    pub(super) fn lppb_mana_count(&self, count: crate::effect::ManaCount, p: PlayerId, src: ObjId) -> usize {
        use crate::effect::ManaCount;
        match count {
            ManaCount::LpPbCreatureCardsInYourGraveyard => self.players[p]
                .graveyard
                .iter()
                .filter(|&&x| self.def_of(x).types.creature)
                .count(),
            ManaCount::LpPbYourCreaturesWithDefender => self
                .creatures(p)
                .filter(|&c| self.keywords(c).has(Keywords::DEFENDER))
                .count(),
            ManaCount::LpPbCardsDrawnThisTurn => self.draws_this_turn[p] as usize,
            ManaCount::LpPbOtherYouControlSubtype(sub) => self
                .permanents(p)
                .filter(|&x| x != src && self.has_subtype(x, sub))
                .count(),
            _ => 0,
        }
    }

    /// The mana ability a lane-PB grant gives `id` (no mana ability of its own), if any.
    pub(super) fn lppb_granted_mana(&self, p: PlayerId, id: ObjId) -> Option<ManaSource> {
        if !self.lppb.grants_seen {
            return None; // no grant card in this game
        }
        let creature = self.types_of(id).creature;
        let granted = |x: ObjId, g: LpPbGrant| -> bool {
            match g {
                LpPbGrant::YourCreaturesGreen => creature && self.obj(x).controller == p,
                LpPbGrant::YourSubtypeAnyColor(sub) => {
                    creature && self.obj(x).controller == p && self.has_subtype(id, sub)
                }
                LpPbGrant::EverySubtypeAnyColor(sub) => self.has_subtype(id, sub),
                LpPbGrant::YourLandsAndSubtypeAnyColor(sub) => {
                    self.obj(x).controller == p && self.has_subtype(id, sub)
                }
            }
        };
        let mut out: Option<ManaSource> = None;
        for &x in &self.battlefield {
            let Some(g) = self.def_of(x).lp_pb.grants_mana else {
                continue;
            };
            if self.lost_abilities(x) || !granted(x, g) {
                continue;
            }
            let m = match g {
                LpPbGrant::YourCreaturesGreen => ManaSource::of(&[crate::Color::Green]),
                _ => ManaSource::of(&crate::Color::ALL),
            };
            let o = out.get_or_insert_with(ManaSource::default);
            o.colors.iter_mut().zip(m.colors).for_each(|(a, b)| *a |= b);
        }
        out
    }

    /// Great Divide Guide: `p`'s lands have "{T}: Add one mana of any color."
    pub(super) fn lppb_lands_any_color(&self, p: PlayerId) -> bool {
        self.lppb.grants_seen
            && self.permanents(p).any(|x| {
                matches!(
                    self.def_of(x).lp_pb.grants_mana,
                    Some(LpPbGrant::YourLandsAndSubtypeAnyColor(_))
                ) && !self.lost_abilities(x)
            })
    }

    /// Havoc Festival: "Players can't gain life."
    #[inline]
    pub(super) fn lppb_players_cant_gain_life(&self) -> bool {
        self.lppb.no_gain_seen
            && self
                .battlefield
                .iter()
                .any(|&x| self.def_of(x).lp_pb.players_cant_gain_life && !self.lost_abilities(x))
    }

    /// Permanents `p` controls with subtype `sub`, saturated for a cost reduction.
    pub(super) fn lppb_subtype_count(&self, p: PlayerId, sub: &str) -> u8 {
        self.permanents(p)
            .filter(|&x| self.has_subtype(x, sub))
            .count()
            .min(u8::MAX as usize) as u8
    }

    /// The mana the Gates `p` controls other than `except` could produce (CR 106.7), {C} only for
    /// "any type" (Plaza of Harmony), not "any color" (Gond Gate).
    pub(super) fn lppb_gates_could_produce(&self, p: PlayerId, except: ObjId, any_type: bool) -> ManaSource {
        let mut m = ManaSource::default();
        for g in self
            .permanents(p)
            .filter(|&x| x != except && self.types_of(x).land && self.has_subtype(x, "Gate"))
        {
            let gm = self.land_could_produce(g);
            for (c, has) in m.colors.iter_mut().zip(gm.colors) {
                *c |= has;
            }
            m.colorless |= any_type && gm.colorless;
        }
        m
    }

    /// Gond Gate: "Gates you control enter untapped."
    pub(super) fn lppb_gates_enter_untapped(&self, id: ObjId, p: PlayerId) -> bool {
        self.lppb.gond_seen
            && self.has_subtype(id, "Gate")
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.gates_enter_untapped && !self.lost_abilities(x))
    }

    /// Crawlspace: two creatures are already attacking `q` (the player, not their planeswalkers
    /// or battles) while `q` controls one (CR 508.1c).
    #[inline]
    pub(super) fn lppb_attack_you_full(&self, q: PlayerId) -> bool {
        self.lppb.crawl_seen && self.lppb_attack_you_full_scan(q)
    }

    fn lppb_attack_you_full_scan(&self, q: PlayerId) -> bool {
        if !self
            .permanents(q)
            .any(|x| self.def_of(x).lp_pb.at_most_two_attack_you && !self.lost_abilities(x))
        {
            return false;
        }
        let Some(c) = self.combat.as_ref() else {
            return false;
        };
        c.attackers
            .iter()
            .filter(|&&a| !c.at_planeswalker.iter().any(|e| e.0 == a) && self.defending_player(a) == q)
            .count()
            >= 2
    }

    /// Keranos: `p` drew `card`, their first draw of their own turn: it's revealed (CR 701.20).
    #[inline]
    pub(super) fn lppb_first_draw(&mut self, p: PlayerId, card: ObjId) {
        if self.lppb.reveal_seen {
            self.lppb_first_draw_scan(p, card);
        }
    }

    fn lppb_first_draw_scan(&mut self, p: PlayerId, card: ObjId) {
        let when = if self.types_of(card).land {
            When::LpPbFirstDrawRevealedLand
        } else {
            When::LpPbFirstDrawRevealedNonland
        };
        if self
            .permanents(p)
            .any(|x| self.def_of(x).triggers.iter().any(|t| t.when == when))
        {
            let _ = card; // the reveal is public; no event kind for it yet
            self.fire(p, when, None);
        }
    }

    /// Join forces (an ability word, CR 207.2c): every player draws the total paid.
    pub(super) fn lppb_join_forces_draw(&mut self, paid: &[(PlayerId, u8)]) {
        let total: u32 = paid.iter().map(|&(_, n)| n as u32).sum();
        let first = paid.first().map(|e| e.0).unwrap_or(self.active);
        for q in self.lppb_each_player(first) {
            for _ in 0..total {
                self.draw(q);
            }
        }
    }

    /// Khorvath's Fury: ask the caster about the next player, or finish (friends wheel first,
    /// then the damage to foes, as written).
    fn lppb_fury_next(&mut self, src: ObjId, caster: PlayerId) {
        let Some((left, _)) = self.lppb.fury.as_mut() else {
            return;
        };
        if !left.is_empty() {
            let q = left.remove(0);
            self.ask(
                caster,
                Decision::LpPbAsk {
                    source: src,
                    player: q,
                    why: LpPbWhy::FriendOrFoe,
                },
            );
            return;
        }
        let (_, foes) = self.lppb.fury.take().expect("fury");
        let friends: Vec<PlayerId> = self
            .lppb_each_player(caster)
            .into_iter()
            .filter(|q| !foes.contains(q))
            .collect();
        let counts: Vec<(PlayerId, usize)> =
            friends.iter().map(|&q| (q, self.players[q].hand.len())).collect();
        for &(q, _) in &counts {
            for c in self.players[q].hand.clone() {
                self.move_to(c, Zone::Graveyard);
            }
        }
        for &(q, n) in &counts {
            for _ in 0..n + 1 {
                self.draw(q);
            }
        }
        for q in foes {
            let n = self.players[q].hand.len() as i32;
            if n > 0 && !self.players[q].lost {
                self.deal_damage(src, Target::Player(q), n);
            }
        }
    }

    /// Sycorax Commander: the next opponent faces the villainous choice.
    fn lppb_villain_next(&mut self, src: ObjId) {
        while !self.lppb.villains.is_empty() {
            let q = self.lppb.villains.remove(0);
            if !self.players[q].lost {
                self.ask(
                    q,
                    Decision::LpPbAsk {
                        source: src,
                        player: q,
                        why: LpPbWhy::VillainousChoice,
                    },
                );
                return;
            }
        }
    }

    /// Asks the next player of the number round, or finishes it.
    fn lppb_number_next(&mut self) {
        let Some(r) = self.lppb.numbers.as_mut() else {
            return;
        };
        if !r.left.is_empty() {
            let q = r.left.remove(0);
            let card = r.card;
            let max = match r.up_to {
                Some(n) => n,
                // "a number 0 or greater": any number above every life total acts as that one
                // (it kills whoever chose it alone, and is still the highest), so up to the
                // highest life total + 1, at most 255.
                None => {
                    let top = self.seats().map(|x| self.players[x].life).max().unwrap_or(0);
                    (top.max(0) + 1).min(255) as u8
                }
            };
            self.ask(q, Decision::ChooseNumber { card, min: 0, max });
            return;
        }
        let r = self.lppb.numbers.take().expect("numbers");
        if r.up_to.is_none() && self.mpmd_is_open(r.card) {
            self.mpmd_reveal(); // Wheel of Misfortune: "reveal those numbers simultaneously"
        }
        match r.up_to {
            Some(_) => {
                for (q, n) in r.chosen {
                    for _ in 0..n {
                        self.draw(q);
                    }
                }
            }
            None => {
                let hi = r.chosen.iter().map(|e| e.1).max().unwrap_or(0);
                let lo = r.chosen.iter().map(|e| e.1).min().unwrap_or(0);
                if hi > 0 {
                    for &(q, n) in &r.chosen {
                        if n == hi {
                            self.deal_damage(r.card, Target::Player(q), hi as i32);
                        }
                    }
                }
                let wheel: Vec<PlayerId> = r.chosen.iter().filter(|e| e.1 != lo).map(|e| e.0).collect();
                for &q in &wheel {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
                for &q in &wheel {
                    for _ in 0..7 {
                        self.draw(q);
                    }
                }
            }
        }
    }

    /// `Decision::ChooseNumber` answered: part of a lane-PB round (then true), else false.
    pub(super) fn lppb_number_answered(&mut self, card: ObjId, p: PlayerId, n: u8) -> bool {
        if let Some((caster, spell)) = self.lppb.assist_pending {
            if spell == card {
                // Assist: the helper pays first (CR 702.132a), then the caster casts it.
                self.lppb.assist_pending = None;
                if n > 0 {
                    let cost = ManaCost {
                        generic: n,
                        ..ManaCost::default()
                    };
                    self.pay_mana(p, &cost, None);
                }
                self.lppb.assist_credit.retain(|e| e.0 != card);
                self.lppb.assist_credit.push((card, n));
                self.cast(caster, card, CastMode::default());
                return true;
            }
        }
        match self.lppb.numbers.as_mut() {
            Some(r) if r.card == card => {
                r.chosen.push((p, n));
                if r.up_to.is_none() {
                    self.mpmd_voted(p, SecretChoice::Number(n));
                }
                self.lppb_number_next();
                true
            }
            _ => false,
        }
    }

    /// An object is now card `def` (created, or a copy/meld/become, through
    /// `Game::note_def_gates`): sets the [`LpPbState`] O(1) gates for either face.
    pub(super) fn lppb_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let st = &mut self.lppb;
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let x = &f.lp_pb;
            st.grants_seen |= x.grants_mana.is_some();
            st.discount_seen |= x.blue_red_spell_discount != 0;
            st.crawl_seen |= x.at_most_two_attack_you;
            st.doubling_seen |= x.doubles_noncombat_damage_to_opponents;
            st.no_gain_seen |= x.players_cant_gain_life;
            st.no_max_hand_seen |= x.players_no_max_hand_size;
            st.gond_seen |= x.gates_enter_untapped;
            st.warrior_hits_seen |= x.warrior_hits_destroy_trigger.is_some();
            st.ojer_seen |= x.noncombat_damage_at_least_power;
            st.widen_seen |= x.face_up_extra_any || x.any_color_for_subtype.is_some() || x.basics_cc_for_x;
            st.sneak_seen |= x.sneak.is_some();
            st.lock_seen |= x.all_graveyard_exiled
                || x.opponents_cards_exiled
                || x.one_spell_each_turn
                || x.one_noncreature_spell_each_turn
                || x.opponents_nonbasics_enter_tapped
                || x.graveyard_library_cage
                || x.opponents_search_top_four;
            st.events_seen |= x.on_creature_ability
                || x.counters_on_subtypes.is_some()
                || x.another_dies_subtypes.is_some()
                || x.on_nontoken_artifact
                || x.on_creature_hits_player;
            st.moon_seen |= x.untap_one_nonbasic_land;
            st.talent_seen |= x.dies_once_each_turn;
            st.tifa_seen |= x.power7_hits_trigger.is_some();
            st.wedding_seen |= x.wedding_ring;
            st.g5.traitors_seen |= x.g5_on_other_land_played.is_some();
            st.g5.kw_seen |= x.g5_hexproof_entered_turn;
            st.g5.guildpact_seen |= x.g5_nonland_all_colors;
            st.g5.miracle_seen |= x.g5_miracle_grant.is_some();
            st.g5.alt_seen |= x.g5_warp_grant || x.g5_alt_wubrg;
            super::grow13::g13_note(&mut st.g13, f); // pool-grow r13 (game/grow13.rs)

            // pool-grow r9 (game/grow9.rs)
            st.g9.kw_seen |= x.g9_opp_lose != crate::Keywords::NONE
                || f.loyalty_abilities.iter().any(|(_, a)| {
                    a.effects
                        .iter()
                        .any(|e| matches!(e, Effect::Emblem(crate::effect::EmblemKind::G9DomriRade)))
                });
            st.g9.flash_seen |= x.g9_first_creature_flash || x.g9_green_creature_flash;
            st.g9.nikya_seen |= x.g9_cant_cast_noncreature;
            st.g9.visitor_seen |= x.g9_artifact_tokens_instead.is_some();
            st.g9.ward_seen |= x.g9_others_ward > 0;
            match x.g9_hook {
                Some((crate::card::G9Hook::ArtifactCreaturesAttack, _)) => st.g9.attack_seen = true,
                Some((crate::card::G9Hook::OpponentActivatesCreatureOrLand, _)) => st.g9.activate_seen = true,
                Some(_) => st.g9.cast_seen = true,
                None => {}
            }
            match x.g5_hook {
                Some((crate::card::G5Hook::NoncombatDamaged, _)) => st.g5.damage_seen = true,
                Some(_) => st.g5.cast_seen = true,
                None => {}
            }
            for t in &f.triggers {
                st.leave_seen |= matches!(t.ability.condition, Some(Condition::GrowNoPermanentLeftThisTurn));
                st.cast_mv_seen |= matches!(t.when, When::LpPbYouCastMvAtLeast(_));
                st.reveal_seen |= matches!(
                    t.when,
                    When::LpPbFirstDrawRevealedLand | When::LpPbFirstDrawRevealedNonland
                );
            }
        }
    }

    /// The most generic mana `q` could pay now, up to `cap`.
    fn lppb_payable_generic(&self, q: PlayerId, cap: u8) -> u8 {
        let mut k = 0;
        while k < cap {
            let cost = ManaCost {
                generic: k + 1,
                ..ManaCost::default()
            };
            if !self.can_pay_for(q, &cost, None, PayFor::Other) {
                break;
            }
            k += 1;
        }
        k
    }

    /// Assist: of `generic` mana, the most another player could pay for `c` (0 without assist).
    #[inline]
    pub(super) fn lppb_assist_available(&self, p: PlayerId, c: ObjId, generic: u8) -> u8 {
        if !self.def_of(c).lp_pb.assist || generic == 0 || self.lppb_assist_credit(c) > 0 {
            return 0;
        }
        self.opponents(p)
            .map(|q| self.lppb_payable_generic(q, generic))
            .max()
            .unwrap_or(0)
    }

    /// What another player already paid for `c` (assist).
    pub(super) fn lppb_assist_credit(&self, c: ObjId) -> u8 {
        self.lppb
            .assist_credit
            .iter()
            .find(|e| e.0 == c)
            .map_or(0, |e| e.1)
    }

    /// Assist: (the spell's generic mana, the least of it a helper must pay so `p` can pay the
    /// rest).
    fn lppb_assist_need(&self, p: PlayerId, c: ObjId) -> (u8, u8) {
        let cost = self.spell_cost(p, c, CastMode::default(), &[]);
        let generic = cost.generic;
        let spell = pay_for_spell(c, None);
        let need = (0..=generic)
            .find(|&k| {
                let mut rest = cost;
                rest.generic -= k;
                self.can_pay_for(p, &rest, None, spell)
            })
            .unwrap_or(generic);
        (generic, need)
    }

    /// Assist: cast `c` the plain way, unless another player could help pay (CR 702.132a).
    pub(super) fn lppb_asks_assist(&self, p: PlayerId, c: ObjId) -> bool {
        if !self.def_of(c).lp_pb.assist || self.lppb_assist_credit(c) > 0 {
            return false;
        }
        let generic = self.spell_cost(p, c, CastMode::default(), &[]).generic;
        generic > 0 && self.opponents(p).any(|q| self.lppb_payable_generic(q, 1) > 0)
    }

    /// Assist: the caster chose a helper (`ChoosePlayer`), or no one (`No`).
    pub(super) fn lppb_assist_chosen(&mut self, p: PlayerId, c: ObjId, a: Action) {
        let Action::ChoosePlayer(q) = a else {
            return self.cast(p, c, CastMode::default());
        };
        let (generic, need) = self.lppb_assist_need(p, c);
        let max = self.lppb_payable_generic(q, generic);
        self.lppb.assist_pending = Some((p, c));
        self.ask(
            q,
            Decision::ChooseNumber {
                card: c,
                min: need,
                max,
            },
        );
    }
    /// Ojer Axonil: `amount` of damage `source` would deal to `target`, raised to the greatest power
    /// among the Ojer Axonils its controller controls if `source` is red, the damage is noncombat
    /// and `target` is an opponent.
    ///
    /// CR 616.1: with other replacements (Solphim, Torbran, Gisela, the doublers) the affected
    /// player orders them. Each of the others only raises the amount, so "Ojer last" always gives
    /// that player the least damage (max(g(a), P) <= g(max(a, P))); like the counter replacements
    /// (game/lp_hs.rs), the engine takes that order without asking. Alone, there's nothing to order.
    #[inline]
    pub(super) fn lppb_at_least_power(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        if !self.lppb.ojer_seen || self.in_combat_damage || amount <= 0 {
            return amount;
        }
        self.lppb_at_least_power_scan(source, target, amount)
    }

    fn lppb_at_least_power_scan(&self, source: ObjId, target: Target, amount: i32) -> i32 {
        let c = self.obj(source).controller;
        let Target::Player(q) = target else {
            return amount;
        };
        if q == c || !self.colors_of(source)[3] {
            return amount;
        }
        self.permanents(c)
            .filter(|&x| self.def_of(x).lp_pb.noncombat_damage_at_least_power && !self.lost_abilities(x))
            .map(|x| self.power(x))
            .fold(amount, i32::max)
    }

    /// Temple of Power's count: `source` dealt `amount` damage (after every replacement).
    #[inline]
    pub(super) fn lppb_note_damage(&mut self, source: ObjId, amount: i32) {
        if self.lppb.ojer_seen && amount > 0 && !self.in_combat_damage && self.colors_of(source)[3] {
            let (c, turn) = (self.obj(source).controller, self.turn);
            let v = &mut self.lppb.red_noncombat;
            v.retain(|e| e.1 == turn);
            match v.iter_mut().find(|e| e.0 == c) {
                Some(e) => e.2 += amount,
                None => v.push((c, turn, amount)),
            }
        }
    }

    /// Noncombat damage `p`'s red sources dealt this turn (Temple of Power).
    pub(super) fn lppb_red_noncombat_this_turn(&self, p: PlayerId) -> i32 {
        let turn = self.turn;
        self.lppb
            .red_noncombat
            .iter()
            .find(|e| e.0 == p && e.1 == turn)
            .map_or(0, |e| e.2)
    }

    /// Cipher (CR 702.99a): each creature with a card encoded on it that dealt combat damage to a
    /// player triggers that card's granted ability, controlled by the creature's controller. The
    /// link ends once the creature or the card leaves (CR 702.99c: zcc checked lazily here).
    #[inline]
    pub(super) fn lppb_cipher_hits(&mut self, hit_player: &[(ObjId, i32)]) {
        if !self.lppb.ciphers.is_empty() {
            self.lppb_cipher_hits_scan(hit_player);
        }
    }

    fn lppb_cipher_hits_scan(&mut self, hit_player: &[(ObjId, i32)]) {
        let live = |g: &Game, e: &(ObjId, u32, ObjId, u32)| {
            g.obj(e.0).zone == Zone::Battlefield
                && g.obj(e.0).zcc == e.1
                && g.obj(e.2).zone == Zone::Exile
                && g.obj(e.2).zcc == e.3
        };
        let links = std::mem::take(&mut self.lppb.ciphers);
        let links: Vec<_> = links.into_iter().filter(|e| live(self, e)).collect();
        for &(creature, _, card, _) in &links {
            if !hit_player.iter().any(|h| h.0 == creature && h.1 > 0) {
                continue;
            }
            let Some(n) = self
                .def_of(card)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbEncodedCreatureHit)
            else {
                continue;
            };
            let controller = self.obj(creature).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                ..Game::casting(card, controller)
            });
            self.w4cct_apart(card, n); // granted
        }
        self.lppb.ciphers = links;
    }

    /// Guild Summit: ask for the next untapped permanent to tap, or draw for those tapped.
    fn lppb_tap_next(&mut self, src: ObjId, p: PlayerId) {
        let Some((sub, n)) = self.lppb.tapping else {
            return;
        };
        if self
            .permanents(p)
            .any(|x| !self.obj(x).tapped && self.has_subtype(x, sub))
        {
            self.ask(
                p,
                Decision::LpPbAsk {
                    source: src,
                    player: p,
                    why: LpPbWhy::TapToDraw,
                },
            );
            return;
        }
        self.lppb.tapping = None;
        for _ in 0..n {
            self.draw(p);
        }
    }

    /// Nine-Fingers Keene: the rest of the looked-at cards to the hand (nine or more Gates) or the
    /// bottom of the library in a random order.
    fn lppb_keene_rest(&mut self, p: PlayerId) {
        let rest: Vec<ObjId> = std::mem::take(&mut self.lppb.keene)
            .into_iter()
            .filter(|&c| self.obj(c).zone == Zone::Library)
            .collect();
        let to_hand = self.lppb_subtype_count(p, "Gate") >= 9;
        self.put_among_rest(p, rest, to_hand);
    }

    /// Nardole: every counter on `id`, of any kind.
    pub(super) fn lppb_counters_on(&self, id: ObjId) -> usize {
        let o = self.obj(id);
        (o.counters.unsigned_abs() + o.kind_counters.max(0) as u32 + o.shield_counters as u32) as usize
    }

    /// Primal Beyond: any color as well, when its restricted ability may pay for `spell`.
    #[inline]
    pub(super) fn lppb_widen_source(&self, id: ObjId, m: ManaSource, spell: PayFor) -> (ObjId, ManaSource) {
        if !self.lppb.widen_seen {
            return (id, m);
        }
        match self.def_of(id).lp_pb.any_color_for_subtype {
            Some(sub) if matches!(spell, PayFor::Spell(c) | PayFor::Ability(c) if self.has_subtype(c, sub)) =>
            {
                let mut any = ManaSource::of(&crate::Color::ALL);
                any.colorless = m.colorless;
                (id, any)
            }
            _ => (id, m),
        }
    }

    /// Overgrown Zealot: paying to turn a face-down permanent face up (CR 702.37e, 701.40b), its
    /// two-mana ability's second mana. Nexos: paying a cost with {X}, each basic land's second {C}
    /// (its granted "{T}: Add {C}{C}"; the land's own entry stands for the first).
    pub(super) fn lppb_extra_sources(
        &self,
        p: PlayerId,
        exclude: Option<ObjId>,
        spell: PayFor,
    ) -> Vec<(ObjId, ManaSource)> {
        if !self.lppb.widen_seen {
            return Vec::new();
        }
        let x_cost = match spell {
            PayFor::Spell(c) => self.def_of(c).cost.x > 0,
            PayFor::Ability(c) => self.def_of(c).activated.iter().any(|a| a.mana.x > 0),
            _ => false,
        };
        if x_cost
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.basics_cc_for_x && !self.lost_abilities(x))
        {
            let cc = ManaSource {
                colorless: true,
                ..ManaSource::default()
            };
            return self
                .permanents(p)
                .filter(|&x| Some(x) != exclude && self.types_of(x).basic && self.can_tap(x))
                .map(|x| (x, cc))
                .collect();
        }
        let PayFor::Ability(c) = spell else {
            return Vec::new();
        };
        if !self.obj(c).face_down {
            return Vec::new();
        }
        self.permanents(p)
            .filter(|&x| Some(x) != exclude && self.def_of(x).lp_pb.face_up_extra_any)
            .filter(|&x| self.can_tap(x) && !self.lost_abilities(x))
            .map(|x| (x, ManaSource::of(&crate::Color::ALL)))
            .collect()
    }

    /// Scaled Nurturer, Gilanra: `source`'s mana paid for `spell` (CR 106.6).
    #[inline]
    pub(super) fn lppb_note_spent(&mut self, source: ObjId, spell: PayFor) {
        if let (Some(_), PayFor::Spell(c)) = (self.def_of(source).lp_pb.spend_trigger, spell) {
            if !self.lppb.spent.contains(&(source, c)) {
                self.lppb.spent.push((source, c));
            }
        }
    }

    /// The spend triggers for `card`, now cast with mana value `mv`.
    fn lppb_spend_triggers(&mut self, card: ObjId, mv: u32) {
        let mine: Vec<ObjId> = self
            .lppb
            .spent
            .iter()
            .filter(|e| e.1 == card)
            .map(|e| e.0)
            .collect();
        self.lppb.spent.retain(|e| e.1 != card);
        for src in mine {
            let Some(want) = self.def_of(src).lp_pb.spend_trigger else {
                continue;
            };
            let ok = match want {
                crate::card::LpPbSpend::DragonCreatureSpell => {
                    self.def_of(card).types.creature && self.has_subtype(card, "Dragon")
                }
                crate::card::LpPbSpend::SpellMvAtLeast(n) => mv >= n,
            };
            let Some(n) = self
                .def_of(src)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbManaSpent)
            else {
                continue;
            };
            if ok {
                let controller = self.obj(src).controller;
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    ..Game::casting(src, controller)
                });
                self.w4cct_apart(src, n); // delayed
            }
        }
    }

    /// Chocobo Camp: tapped for mana.
    #[inline]
    pub(super) fn lppb_tapped_for_mana(&mut self, p: PlayerId, id: ObjId) {
        if self.lppb.events_seen && self.types_of(id).creature {
            self.lppb_creature_ability(p, id); // Elrond: a creature's mana ability too
        }
        if self.def_of(id).lp_pb.next_bird_counter && !self.lost_abilities(id) {
            let turn = self.turn;
            self.lppb.next_bird.retain(|e| e.1 == turn);
            match self.lppb.next_bird.iter_mut().find(|e| e.0 == p) {
                Some(e) => e.2 += 1,
                None => self.lppb.next_bird.push((p, turn, 1)),
            }
        }
    }

    /// Chocobo Camp: `p` cast `card`; if it's a Bird creature spell, it enters with the counters.
    fn lppb_next_bird(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        self.lppb.next_bird.retain(|e| e.1 == turn);
        if !(self.def_of(card).types.creature && self.has_subtype(card, "Bird")) {
            return;
        }
        if let Some(i) = self.lppb.next_bird.iter().position(|e| e.0 == p) {
            let (_, _, n) = self.lppb.next_bird.remove(i);
            let zcc = self.obj(card).zcc + 1;
            self.spell_enters_with_counters.push((card, zcc, n));
        }
    }

    /// Nexos: how many more mana `p` has for a cost with {X} (the most X can be).
    pub(super) fn lppb_x_extra(&self, p: PlayerId) -> usize {
        if !self.lppb.widen_seen
            || !self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.basics_cc_for_x && !self.lost_abilities(x))
        {
            return 0;
        }
        self.permanents(p)
            .filter(|&x| self.types_of(x).basic && self.can_tap(x))
            .count()
    }

    /// Sneak (CR 702.190a): during `p`'s own declare blockers step, each sneak card in hand may be
    /// cast for its sneak cost, one action per unblocked attacker to return.
    pub(super) fn lppb_sneak_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.lppb.sneak_seen || p != self.active || self.step != Step::DeclareBlockers {
            return;
        }
        let cards: Vec<ObjId> = self.players[p]
            .hand
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).lp_pb.sneak.is_some())
            .collect();
        if cards.is_empty() {
            return;
        }
        let back = self.lpcl_ninjutsu_returns(p);
        for c in cards {
            if let Some(ability) = &self.def_of(c).spell {
                if !self.trigger_can_target(&Game::casting(c, p), ability) {
                    continue;
                }
            }
            if !self.mode_affordable(
                p,
                c,
                CastMode {
                    alt: true,
                    ..CastMode::default()
                },
            ) {
                continue;
            }
            for &a in &back {
                if !v.contains(&Action::CastWith(c, a)) {
                    v.push(Action::CastWith(c, a));
                }
            }
        }
    }

    /// Whether `CastWith(c, _)` is a sneak cast (only offered during the declare blockers step).
    #[inline]
    pub(super) fn lppb_sneaks(&self, c: ObjId) -> bool {
        self.lppb.sneak_seen
            && self.step == Step::DeclareBlockers
            && self.obj(c).zone == Zone::Hand
            && self.def_of(c).lp_pb.sneak.is_some()
    }

    /// Sneak's cost: return `attacker` to its owner's hand (it leaves combat, CR 506.4).
    pub(super) fn lppb_pay_sneak(&mut self, attacker: ObjId) {
        if self.obj(attacker).zone == Zone::Battlefield {
            if let Some(c) = self.combat.as_mut() {
                c.at_planeswalker.retain(|&(a, _)| a != attacker);
            }
            self.move_to(attacker, Zone::Hand);
        }
    }

    /// The battlefield's lane-PB statics that read every permanent: (source, controller).
    fn lppb_locks(
        &self,
        want: fn(&crate::card::LpPbExt) -> bool,
    ) -> impl Iterator<Item = (ObjId, PlayerId)> + '_ {
        self.battlefield
            .iter()
            .copied()
            .filter(move |&x| want(&self.def_of(x).lp_pb) && !self.lost_abilities(x))
            .map(|x| (x, self.obj(x).controller))
    }

    /// Rest in Peace (any card or token); Leyline of the Void (a card headed to an opponent of its
    /// controller's graveyard). CR 614.1a.
    pub(super) fn lppb_exiled_instead(&self, id: ObjId, owner: PlayerId) -> bool {
        if self.lppb_locks(|x| x.all_graveyard_exiled).next().is_some() {
            return true;
        }
        !self.is_token(id)
            && self
                .lppb_locks(|x| x.opponents_cards_exiled)
                .any(|(_, q)| q != owner)
    }

    /// Rule of Law / Archon of Emeria: a second spell this turn; Deafening Silence: a second
    /// noncreature spell this turn. CR 101.2: the "can't" applies to every cast, free casts
    /// included (cascade, discover, "without paying its mana cost"): the main offer, free-cast
    /// windows (`free_cast_actions`) and the side windows (paradigm, Panglacial Wurm, disturb,
    /// modal backs) all check it, and `cant_cast_now` carries Rule of Law's half.
    #[inline]
    pub(super) fn lppb_spell_locked(&self, p: PlayerId, c: ObjId) -> bool {
        self.lppb.lock_seen && self.lppb_spell_locked_as(p, self.def_of(c).types.creature)
    }

    /// `lppb_spell_locked` for a cast offer: a back face cast (`CastModal(c, 1)`) is that face's
    /// spell (CR 712.11b).
    #[inline]
    pub(super) fn lppb_offer_locked(&self, p: PlayerId, a: &Action) -> bool {
        if !self.lppb.lock_seen {
            return false;
        }
        let (Action::Cast(c)
        | Action::CastKicked(c)
        | Action::CastWith(c, _)
        | Action::CastFlashback(c)
        | Action::CastModal(c, _)
        | Action::CastAlternative(c)
        | Action::CastX(c, _)
        | Action::CastFromGraveyard(c)
        | Action::CastFromGraveyardAs(c, _)
        | Action::CastHarmonize(c, _)
        | Action::CastOmen(c)) = *a
        else {
            return false;
        };
        let back = matches!(*a, Action::CastModal(_, 1)) && self.casts_back_face(c);
        let creature = match (back, self.def_of(c).back.as_ref()) {
            (true, Some(b)) => b.types.creature,
            _ => self.def_of(c).types.creature,
        };
        self.lppb_spell_locked_as(p, creature)
    }

    /// `lppb_spell_locked` for a spell whose types are known (a back face being cast).
    #[cold]
    pub(super) fn lppb_spell_locked_as(&self, p: PlayerId, creature: bool) -> bool {
        if !self.lppb.lock_seen {
            return false;
        }
        if self.lppb_one_spell_locked(p) {
            return true;
        }
        let (turn, n) = self.lppb.noncreature_cast[p];
        !creature
            && turn == self.turn
            && n >= 1
            && self
                .lppb_locks(|x| x.one_noncreature_spell_each_turn)
                .next()
                .is_some()
    }

    /// Rule of Law / Archon of Emeria: `p` has cast a spell this turn, so can't cast another
    /// (read by `cant_cast_now`, which every way of casting checks).
    #[inline]
    pub(super) fn lppb_one_spell_locked(&self, p: PlayerId) -> bool {
        self.lppb.lock_seen
            && self.spells_cast[p] >= 1
            && self.lppb_locks(|x| x.one_spell_each_turn).next().is_some()
    }

    /// Archon of Emeria: a nonbasic land entering under an opponent's control enters tapped.
    #[inline]
    pub(super) fn lppb_enters_tapped(&self, id: ObjId, controller: PlayerId) -> bool {
        self.lppb.lock_seen
            && self.types_of(id).land
            && !self.types_of(id).basic
            && self
                .lppb_locks(|x| x.opponents_nonbasics_enter_tapped)
                .any(|(_, q)| q != controller)
    }

    /// Grafdigger's Cage is on the battlefield.
    pub(super) fn lppb_cage_on(&self) -> bool {
        self.lppb_locks(|x| x.graveyard_library_cage).next().is_some()
    }

    /// Grafdigger's Cage: `id` is a creature card in a graveyard or library.
    pub(super) fn lppb_caged(&self, id: ObjId) -> bool {
        matches!(self.obj(id).zone, Zone::Graveyard | Zone::Library)
            && self.def_of(id).types.creature
            && self.lppb_cage_on()
    }

    /// The Soul Stone: `id` is harnessed (and still the same object).
    pub(super) fn lppb_harnessed(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.lppb.harnessed.contains(&(id, zcc))
    }

    /// Pushes trigger `n` of each of `p`'s permanents whose lane-PB flag `want` holds.
    fn lppb_push_triggers(
        &mut self,
        p: PlayerId,
        when: When,
        extra: Option<ObjId>,
        skip: Option<ObjId>,
    ) -> usize {
        let srcs: Vec<(ObjId, usize)> = self
            .permanents(p)
            .filter(|&x| Some(x) != skip && !self.lost_abilities(x))
            .filter_map(|x| {
                self.def_of(x)
                    .triggers
                    .iter()
                    .position(|t| t.when == when)
                    .map(|n| (x, n))
            })
            .collect();
        let k = srcs.len();
        for (x, n) in srcs {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra,
                ..Game::casting(x, p)
            });
        }
        k
    }

    /// Elrond: `p` activated an ability of `id` (a creature): once each turn per Elrond.
    pub(super) fn lppb_creature_ability(&mut self, p: PlayerId, id: ObjId) {
        if !self.types_of(id).creature || self.obj(id).controller != p {
            return;
        }
        let turn = self.turn;
        let elronds: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.def_of(x).lp_pb.on_creature_ability && !self.lost_abilities(x))
            .filter(|&x| !self.lppb.elrond_used.contains(&(x, turn)))
            .collect();
        for x in elronds {
            self.lppb.elrond_used.retain(|e| e.1 == turn);
            self.lppb.elrond_used.push((x, turn));
            if let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbCreatureAbilityActivated)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// The Great Goblin: counters were put on `id`; who put them is the resolving spell or
    /// ability's controller, else `id`'s controller (as `counters_placed`).
    pub(super) fn lppb_counters_put(&mut self, id: ObjId) {
        let owner = self.obj(id).controller;
        let p = self.resolving.as_ref().map_or(owner, |r| r.item.controller);
        if p != owner {
            return;
        }
        let watchers: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| {
                self.def_of(x)
                    .lp_pb
                    .counters_on_subtypes
                    .is_some_and(|subs| subs.iter().any(|s| self.has_subtype(id, s)))
                    && !self.lost_abilities(x)
            })
            .collect();
        for x in watchers {
            if let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbCountersOnSubtype)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// The Great Goblin: another creature `p` controlled died.
    pub(super) fn lppb_another_died(&mut self, p: PlayerId, id: ObjId) {
        let watchers: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| {
                x != id
                    && self
                        .def_of(x)
                        .lp_pb
                        .another_dies_subtypes
                        .is_some_and(|subs| subs.iter().any(|s| self.has_subtype(id, s)))
                    && !self.lost_abilities(x)
            })
            .collect();
        for x in watchers {
            if let Some(n) = self
                .def_of(x)
                .triggers
                .iter()
                .position(|t| t.when == When::LpPbAnotherSubtypeDies)
            {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    ..Game::casting(x, p)
                });
            }
        }
    }

    /// Ultron: another nontoken artifact `id` entered under `p`'s control.
    pub(super) fn lppb_artifact_entered(&mut self, p: PlayerId, id: ObjId) {
        if self.is_token(id) {
            return;
        }
        let _ = self.lppb_push_triggers(p, When::LpPbAnotherNontokenArtifactEnters, Some(id), Some(id));
    }

    /// Aminatou's −6 in direction `left`: each player gains control of the nonland permanents,
    /// other than Aminatou (`src`), that the next player that way controls, all at once (CR 613.1b;
    /// CR 302.6 for the new controllers). Every change goes through `lppd_give_control`.
    pub(super) fn lppb_rotate(&mut self, src: ObjId, left: bool) {
        let n = self.n_players();
        let mut gets: Vec<(ObjId, PlayerId)> = Vec::new();
        for q in (0..n).filter(|&q| !self.has_left(q)) {
            let from = self.lpl_neighbor(q, left);
            if from == q {
                continue;
            }
            gets.extend(
                self.permanents(from)
                    .filter(|&x| x != src && !self.types_of(x).land)
                    .map(|x| (x, q)),
            );
        }
        for (x, q) in gets {
            self.lppd_give_control(x, q);
        }
    }

    /// The power of `x`: on the battlefield its current power, elsewhere its card's (CR 208.3).
    pub(super) fn grow_power_of(&self, x: ObjId) -> i32 {
        if self.obj(x).zone == Zone::Battlefield {
            self.power(x)
        } else {
            self.def_of(x).power
        }
    }

    /// The least power among creature cards in `p`'s graveyard (Ruthless Technomancer's X).
    pub(super) fn grow_least_graveyard_creature_power(&self, p: PlayerId) -> Option<i32> {
        self.players[p]
            .graveyard
            .iter()
            .filter(|&&c| self.def_of(c).types.creature)
            .map(|&c| self.def_of(c).power)
            .min()
    }

    /// Season of Gathering: a +1/+1 counter on `c`, which gains vigilance and trample until end of
    /// turn.
    fn grow_counter_onto(&mut self, c: ObjId) {
        if self.obj(c).zone != Zone::Battlefield {
            return;
        }
        self.add_counters(c, 1);
        let zcc = self.obj(c).zcc;
        self.until_eot.push(Modifier {
            obj: c,
            zcc,
            power: 0,
            toughness: 0,
            keywords: Keywords::VIGILANCE.with(Keywords::TRAMPLE),
            dies: None,
        });
    }

    /// Scavenger's Talent: the other nonland permanents `p` could sacrifice.
    fn grow_talent_options(&self, src: ObjId, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| x != src && !self.types_of(x).land && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The creature cards in `p`'s graveyard.
    fn grow_talent_creature_cards(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| self.def_of(c).types.creature)
            .collect()
    }

    /// Scavenger's Talent: `c` returns to the battlefield under `p`'s control with a finality
    /// counter (CR 122.1h: if it would die, it's exiled instead).
    fn grow_talent_return(&mut self, c: ObjId, p: PlayerId) {
        if self.obj(c).zone != Zone::Graveyard {
            return;
        }
        self.obj_mut(c).controller = p;
        self.obj_mut(c).enters_with_finality = true;
        self.move_to(c, Zone::Battlefield);
        if self.obj(c).zone == Zone::Battlefield {
            self.obj_mut(c).finality = true;
        }
    }

    /// Scavenger's Talent: "This ability triggers only once each turn": of the triggers just fired
    /// (from `before`), keep a flagged source's first one this turn.
    pub(super) fn grow_dies_once_each_turn(&mut self, before: usize) {
        let turn = self.turn;
        let mut i = before;
        while i < self.triggered.len() {
            let src = self.triggered[i].source;
            if self.def_of(src).lp_pb.dies_once_each_turn {
                if self.obj(src).once_each_turn == turn {
                    self.triggered.remove(i);
                    continue;
                }
                self.obj_mut(src).once_each_turn = turn;
            }
            i += 1;
        }
    }

    /// Tifa, Martial Artist: creatures with power 7 or greater just dealt combat damage to
    /// players (`hit`: attacker, amount); her trigger once for each player so dealt damage
    /// (CR 603.2c).
    pub(super) fn grow_power7_hits(&mut self, hit: &[(ObjId, i32)]) {
        let tifas: Vec<(ObjId, usize)> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).lp_pb.power7_hits_trigger.map(|n| (x, n)))
            .collect();
        for (x, n) in tifas {
            let k = self.obj(x).controller;
            let mut players: Vec<PlayerId> = hit
                .iter()
                .filter(|&&(a, amount)| amount > 0 && self.obj(a).controller == k && self.power(a) >= 7)
                .map(|e| self.defending_player(e.0))
                .collect();
            players.sort_unstable();
            players.dedup();
            for q in players {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: (self.n_players() > 2).then_some(q),
                    ..Game::casting(x, k)
                });
            }
        }
    }

    /// Wedding Ring: `p` drew a card (`n` 1) or gained `amount` life (`n` 2). During `p`'s turn,
    /// if `p` controls an artifact named Wedding Ring, each Wedding Ring of an opponent of `p`
    /// triggers.
    pub(super) fn grow_wedding(&mut self, p: PlayerId, n: usize, amount: i32) {
        if p != self.active {
            return;
        }
        let ring = |g: &Self, x: ObjId| g.def_of(x).lp_pb.wedding_ring && g.types_of(x).artifact;
        if !self.permanents(p).any(|x| ring(self, x)) {
            return;
        }
        let rings: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| ring(self, x) && !self.lost_abilities(x))
            .filter(|&x| self.opponents(p).any(|q| q == self.obj(x).controller))
            .collect();
        for x in rings {
            let k = self.obj(x).controller;
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                amount,
                ..Game::casting(x, k)
            });
        }
    }

    /// Winter Moon is on the battlefield (with its abilities).
    pub(super) fn grow_moon_on(&self) -> bool {
        self.battlefield
            .iter()
            .any(|&x| self.def_of(x).lp_pb.untap_one_nonbasic_land && !self.lost_abilities(x))
    }

    /// Shuri's copy: not legendary this turn (`types_of` and the legend rule read it).
    #[inline]
    pub(super) fn lppb_not_legendary(&self, id: ObjId) -> bool {
        !self.lppb.nonlegendary.is_empty() && {
            let (zcc, turn) = (self.obj(id).zcc, self.turn);
            self.lppb.nonlegendary.contains(&(id, zcc, turn))
        }
    }

    /// Aven Mindcensor: `p`, an opponent of a Mindcensor's controller, searching a library picks
    /// only among the top four cards of it as the search began (`censor_top`; the library being
    /// searched is `p`'s own: every engine search is). Picks of cards outside the library are
    /// untouched.
    pub(super) fn lppb_mindcensor(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.lppb_censored(p) {
            return;
        }
        let top: Vec<ObjId> = match &self.lppb.censor_top {
            Some((q, top)) if *q == p => top.clone(),
            _ => self.players[p].library.iter().rev().take(4).copied().collect(),
        };
        v.retain(|a| match *a {
            Action::Pick(c) => self.obj(c).zone != Zone::Library || top.contains(&c),
            _ => true,
        });
    }

    /// An opponent of `p` controls an Aven Mindcensor.
    fn lppb_censored(&self, p: PlayerId) -> bool {
        self.lppb_locks(|x| x.opponents_search_top_four)
            .any(|(_, q)| q != p)
    }

    /// Aven Mindcensor: a library search starts for `p` (`ask`): note its top four, unless this
    /// is the same search asking for its next pick.
    #[cold]
    pub(super) fn lppb_search_asked(&mut self, p: PlayerId) {
        if self.lppb.censor_continuing && self.lppb.censor_top.as_ref().is_some_and(|(q, _)| *q == p) {
            return;
        }
        self.lppb.censor_top = self.lppb_censored(p).then(|| {
            let top = self.players[p].library.iter().rev().take(4).copied().collect();
            (p, top)
        });
    }

    /// Mayhem: `c`, in `p`'s graveyard, was discarded this turn (CR 702.187a).
    #[inline]
    pub(super) fn lppb_mayhem_ok(&self, p: PlayerId, c: ObjId) -> bool {
        !self.lppb.mayhem.is_empty() && {
            let o = self.obj(c);
            o.zone == Zone::Graveyard && o.owner == p && self.lppb.mayhem.contains(&(c, o.zcc, self.turn))
        }
    }

    /// Grenzo: each creature that dealt combat damage to a player triggers it once, about that
    /// player.
    pub(super) fn lppb_grenzo_hits(&mut self, hit_player: &[(ObjId, i32)]) {
        for &(a, amount) in hit_player {
            if amount <= 0 {
                continue;
            }
            let c = self.obj(a).controller;
            let q = self.defending_player(a);
            let srcs: Vec<(ObjId, usize)> = self
                .permanents(c)
                .filter(|&x| self.def_of(x).lp_pb.on_creature_hits_player && !self.lost_abilities(x))
                .filter_map(|x| {
                    self.def_of(x)
                        .triggers
                        .iter()
                        .position(|t| t.when == When::LpPbYourCreatureHitsPlayer)
                        .map(|n| (x, n))
                })
                .collect();
            for (x, n) in srcs {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    about: Some(q),
                    ..Game::casting(x, c)
                });
            }
        }
    }
}
