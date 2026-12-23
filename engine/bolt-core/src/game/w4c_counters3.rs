//! Cards push 4, core lane counters3: permanents that enter with counters somebody else gives them,
//! state triggers on counters, and "for each kind of counter".
//!
//! Counters go on through `Game::w3ch_put` (game/w3c_h.rs), which asks game/w4c_doublers.rs how many,
//! or, for the +1/+1 counters a creature enters with, through the one event game.rs adds up. Choices
//! are `Decision::LpPbAsk` with `LpPbWhy::W4cCounters3`. A game without a card using this lane runs
//! as before (`W4cCounters3State::on`).
//!
//! Known limit: two differently named own kinds (`Object::kind_counters`) are told apart where they
//! are, but add up on a permanent that gets both.
//!
//! Known limit, yes/no storage after doubling: keyword, finality and decayed counters are counters
//! (CR 122.1b, 122.1h), so a doubler puts two of them, but an object only holds whether it has one.
//! How many were put is reported right; removing one of the two then takes the last one away.

use super::*;
use crate::effect::{T8Effect, W3cHKinds};

const OWN: u8 = 9;
// Counters an object only has or hasn't, as `Game::w3ch_counters` numbers them.
pub(super) const FINALITY: u8 = 20;
pub(super) const DECAYED: u8 = 21;
const KEYWORD: u8 = 32;
/// A flood counter (The Flood of Mars): one of `game/w4c_counters2.rs`'s named kinds, so it isn't taken
/// for a counter of the permanent's own kind.
pub const W4C_COUNTERS3_FLOOD: u8 = 93;
/// A necrodermis counter (The War in Heaven), another named kind.
pub const W4C_COUNTERS3_NECRODERMIS: u8 = 94;

/// The kinds of keyword counter (CR 122.1b) for each of `keywords`.
pub(super) fn keyword_kinds(keywords: Keywords) -> Vec<u8> {
    (0..Keywords::ALL.len())
        .filter(|&i| keywords.has(Keywords::ALL[i].0))
        .map(|i| KEYWORD + i as u8)
        .collect()
}

/// A card's static text in this lane.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cCounters3Ext {
    /// Turns the lane's hooks on; every card using the lane sets it.
    pub on: bool,
    /// "Enters with a number of [its own kind of] counters on it equal to the greatest number of
    /// creatures a player controls."
    pub enters_with_greatest_creatures: bool,
    /// "Colorless creatures you control enter with N additional +1/+1 counters on them."
    pub colorless_enter_plus: u8,
    /// "As long as this is in your graveyard, each [subtype] creature you control enters with an
    /// additional +1/+1 counter on it."
    pub graveyard_enter_plus: Option<&'static str>,
    /// "[Face-down | each other] creatures you control enter with a [keyword] counter on them."
    pub others_enter_with: Option<(W4cCounters3Whom, Keywords)>,
    /// "Enters with your choice of a ... counter on it."
    pub enters_with_choice: &'static [W3cHKinds],
    /// The X of its triggers is the X it was cast with (CR 107.3m).
    pub triggers_know_x: bool,
    /// "... an Equipment that was attached to" this: which ones were, as it left the battlefield.
    pub remembers_equipment: bool,
    /// Winding Constrictor: counters put on an artifact or creature you control, and counters you get,
    /// are that many plus one of each kind.
    pub your_counters_plus_one: bool,
    /// "If this creature was kicked, it enters with a +1/+1 counter on it for each nonbasic land your
    /// opponents control."
    pub kicked_plus_per_nonbasic: bool,
    /// "As this enters, remove all counters from any number of artifacts, creatures, and enchantments. It
    /// enters with X +1/+1 counters on it, where X is twice the number of counters removed this way."
    pub enters_taking_counters_twice: bool,
    /// "You gain life rather than lose life from radiation."
    pub radiation_heals: bool,
    /// "If damage would be dealt to this while it has a +1/+1 counter on it, prevent that damage,
    /// remove that many +1/+1 counters from it, then give each player a rad counter for each +1/+1
    /// counter removed this way." The card also has the rad trigger (`T8Effect::RadMill`).
    pub damage_becomes_rad: bool,
}

/// Whose entering a [`W4cCounters3Ext::others_enter_with`] changes, among its controller's others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3Whom {
    Creatures,
    FaceDownCreatures,
}

/// This lane's triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3When {
    /// "When this has no [its own kind of] counters on it": a state trigger (CR 603.8).
    HasNoOwnCounters,
    /// "Whenever a nontoken creature you control enters, if this has counters on it", itself
    /// included. `StackItem::extra` is that creature, the amount its zone-change count.
    NontokenCreatureEntersWhileCountered,
    /// "When this has N or fewer loyalty counters on it": a state trigger (CR 603.8).
    LoyaltyAtMost(i32),
    /// "Whenever you put one or more +1/+1 counters on another colorless creature", whoever controls it.
    YouPutPlusOnOtherColorless,
    /// "[These creature types] you control have 'Whenever this creature deals combat damage to a
    /// player'". `StackItem::about` is that player, `StackItem::extra` the creature. This card's own
    /// trigger stands in for the creature's: its controller is the same.
    YourTypeHitsPlayer(&'static [&'static str]),
}

/// This lane's effects (`Effect::LaneW4cCounters3`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3Effect {
    /// "Sacrifice this. If you do, create" a `def` token.
    SacrificeSourceThenToken { def: usize },
    /// "Manifest dread." (CR 701.62)
    ManifestDread,
    /// "For each kind of counter on target permanent or player, give that permanent or player another
    /// counter of that kind."
    AnotherOfEachKind { slot: u8 },
    /// "Create two `def` tokens. Then for each kind of counter among creatures you control, put a
    /// counter of that kind on either of those tokens."
    TwoTokensShareKinds { def: usize },
    /// "Create three tapped X/X `def` tokens, where X is the amount of life you gained this turn. Put a
    /// [keyword] counter on each of them."
    ThreeTappedLifeGainedTokens { def: usize, counter: Keywords },
    /// "Put `plus` +1/+1 counters and a [keyword] counter on that creature", the one manifested last.
    PutOnManifested { plus: i32, keyword: Keywords },
    /// "Turn that creature [`StackItem::extra`] face up or put a +1/+1 counter on it."
    TurnFaceUpOrPlus,
    /// "Put a [keyword] counter on each face-down creature you control."
    PutOnEachFaceDown(Keywords),
    /// "Move any number of counters from among creatures you control onto" the slot.
    MoveAnyOnto { slot: u8 },
    /// "Copy it [the source, a spell] for each kind of counter among permanents you control. You may
    /// choose new targets for the copies."
    CopySpellForEachKind,
    /// "Draw a card for each kind of counter on" the creature a `W4cCounters2Effect::GrantHitTrigger`
    /// trigger is about.
    DrawForEachKindOnEventObject,
    /// "Put [the source's] counters on [slot] and attach an Equipment that was attached to" the source
    /// "to that creature".
    HandOverTo { slot: u8 },
    /// "Mill `mill` cards, then return a permanent card with mana value `mv` or less from your
    /// graveyard to the battlefield."
    MillThenReturnPermanent { mill: u8, mv: u32 },
    /// "Put the same number of each kind of counter [as are on the source] on that creature."
    PutSameOnEntered,
    /// "Transform this", if it's still the same permanent (CR 701.27).
    TransformSource,
    /// "Sacrifice it and create a number of `def` tokens equal to its power."
    SacrificeSourceThenPowerTokens { def: usize },
    /// "Manifest a number of cards from the top of your library equal to the number of counters on" the
    /// source, as it last was on the battlefield.
    ManifestPerCounter,
    /// "Reveal the top `n` cards of your library. You may put a permanent card from among them onto the
    /// battlefield with a [keyword] counter on it. You may put a permanent card from among them into
    /// your hand. Put the rest into your graveyard."
    RevealTopFieldAndHand { n: u8, keyword: Keywords },
    /// "Exile it [`StackItem::extra`, the card that died] with a hit counter on it."
    ExileWithHitCounter,
    /// "You may remove a hit counter from a card that player owns in exile. If you do", the effects after
    /// this one.
    MayTakeHitCounter,
    /// "Put a flood counter on [slot]. If it's a creature, it becomes a copy of this creature. If it's a
    /// land, it becomes an Island in addition to its other types."
    Flood { slot: u8 },
    /// "Return each of [the target cards] to the battlefield with a [named kind, a code of
    /// `W4C_COUNTERS3_...`] counter on it. They're artifacts in addition to their other types."
    ReturnTargetsAsArtifacts { counter: u8 },
}

/// What `LpPbWhy::W4cCounters3` asks, with what each answer means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCounters3Ask {
    /// `Pick` the token that gets the counter of this kind (`Game::w3ch_counters`' numbers).
    TokenForKind(u8),
    /// `Mode(i)`: `source` enters with the i-th kind of counter its card lists.
    EnterCounter,
    /// `Mode(0)`: turn `source` face up; `Mode(1)`: put a +1/+1 counter on it.
    FaceUpOrCounter,
    /// `Pick` the Equipment to attach.
    WhichEquipment,
    /// `Pick` the card that returns to the battlefield.
    ReturnCard,
    /// `Pick` the revealed card to put onto the battlefield, or `No`.
    RevealedToField,
    /// `Pick` what the revealed Aura enters attached to.
    RevealedAuraHost,
    /// `Pick` the revealed card to put into your hand, or `No`.
    RevealedToHand,
    /// `Pick` the card in exile to remove a hit counter from, or `No`.
    HitCounter,
    /// `Pick` a permanent `source` takes all counters from as it enters, one at a time; `No`: no more.
    TakeCountersFrom,
}

/// A question of this lane in progress.
#[derive(Clone, Debug)]
pub enum W4cCounters3Pick {
    /// The first of `kinds` is asked about now.
    Tokens {
        player: PlayerId,
        src: ObjId,
        tokens: Vec<ObjId>,
        kinds: Vec<u8>,
        chosen: Vec<(ObjId, u8)>,
    },
    /// `then` gets priority next.
    Enter {
        id: ObjId,
        then: PlayerId,
    },
    FaceUp {
        player: PlayerId,
        id: ObjId,
    },
    Equipment {
        from: Vec<ObjId>,
        to: ObjId,
    },
    Return {
        from: Vec<ObjId>,
    },
    /// Of the revealed `cards`, one of `from` goes onto the battlefield.
    ToField {
        player: PlayerId,
        src: ObjId,
        cards: Vec<ObjId>,
        from: Vec<ObjId>,
        keyword: Keywords,
    },
    /// The Aura `aura` of the revealed `cards` enters attached to one of `hosts`.
    AuraHost {
        player: PlayerId,
        src: ObjId,
        cards: Vec<ObjId>,
        aura: ObjId,
        hosts: Vec<ObjId>,
        keyword: Keywords,
    },
    /// Of the revealed `cards`, one of `from` goes to the player's hand, the rest to the graveyard.
    ToHand {
        cards: Vec<ObjId>,
        from: Vec<ObjId>,
    },
    HitCounter {
        from: Vec<ObjId>,
    },
    /// `id` enters taking the counters of `chosen`; `then` gets priority next.
    Take {
        id: ObjId,
        then: PlayerId,
        chosen: Vec<ObjId>,
    },
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCounters3State {
    /// A card using this lane was added to the game.
    pub on: bool,
    pub pick: Option<W4cCounters3Pick>,
    /// Permanents whose damage became rad counters in the combat damage being dealt: all of that
    /// damage is prevented, not only what comes before the last counter is gone.
    combat_prevented: Vec<(ObjId, u32)>,
    /// Permanents whose "enters with your choice of a counter" is still to be asked.
    enter_choices: Vec<(ObjId, u32)>,
    /// The last card manifested, with its zone-change count then.
    pub(super) manifested: Option<(ObjId, u32)>,
    /// The Equipment attached to permanents as they left: (permanent, [Equipment, zone-change count]).
    equipment: Vec<(ObjId, Vec<(ObjId, u32)>)>,
    /// Cards exiled with a hit counter, with their zone-change count there; one entry per counter.
    hit: Vec<(ObjId, u32)>,
}

impl Game {
    /// Turns the lane's hooks on for a game with a card that uses it (`Game::note_def_gates`).
    pub(super) fn w4c_counters3_note(&mut self, def: usize) {
        let d = &self.defs[def];
        let on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w4c_counters3.on || f.triggers.iter().any(|t| matches!(t.when, When::W4cCounters3(_)))
        });
        self.w4cc3.on |= on;
    }

    // ---- counters an object only has or hasn't ----

    /// `by` puts a counter of each of `kinds` (finality, decayed, keyword counters) on `id` by an
    /// effect, all at once: how many that are, after the doublers and halvers. Reports nothing.
    pub(super) fn w4c_counters3_mark(&mut self, by: PlayerId, id: ObjId, kinds: &[u8]) -> i32 {
        if self.obj(id).zone != Zone::Battlefield || self.cant_have_counters(id) {
            return 0;
        }
        let n = self.w4c_doublers_effect_puts(by, id, 1);
        if n <= 0 {
            return 0; // half of one is none (an opponent's Vorinclex, Monstrous Raider)
        }
        for &k in kinds {
            if self.w4cc2.on {
                self.w4c_counters2_put_again(by, id, k, n);
            }
            let o = self.obj_mut(id);
            match k {
                FINALITY => o.finality = true,
                DECAYED => o.decayed = true,
                _ => {
                    let w = Keywords::ALL[(k - KEYWORD) as usize].0;
                    o.keyword_counters = o.keyword_counters.with(w);
                }
            }
        }
        n * kinds.len() as i32
    }

    /// `w4c_counters3_mark`, seen by "whenever you put counters" and "whenever counters are put on".
    pub(super) fn w4c_counters3_put_marks(&mut self, by: PlayerId, id: ObjId, kinds: &[u8]) -> i32 {
        let n = self.w4c_counters3_mark(by, id, kinds);
        if n > 0 {
            self.counters_placed(by, n);
            self.counter_put_on(id);
        }
        n
    }

    // ---- one more of each kind ----

    /// How many Winding Constrictors `q` controls.
    pub(super) fn w4c_counters3_constrictors(&self, q: PlayerId) -> i32 {
        if !self.w4cc3.on {
            return 0;
        }
        self.permanents(q)
            .filter(|&x| self.def_of(x).lp_pb.w4c_counters3.your_counters_plus_one && !self.lost_abilities(x))
            .count() as i32
    }

    /// How many more of each kind go on the permanent `x` when `putter` would put some there: one for
    /// each Lae'zel of `putter`'s, if it's their creature or planeswalker, and one for each Winding
    /// Constrictor of its controller's, if it's an artifact or creature, whoever puts them.
    pub(super) fn w4c_counters3_one_more(&self, putter: PlayerId, x: ObjId) -> i32 {
        let t = self.types_of(x);
        let coils = if t.artifact || t.creature {
            self.w4c_counters3_constrictors(self.obj(x).controller)
        } else {
            0
        };
        coils + self.s16_laezel_plus(putter, x)
    }

    // ---- entering ----

    /// `id` enters under `p`: its own counters of this lane go on, and how many +1/+1 counters it
    /// enters with besides (CR 614.1c), before any replacement of those.
    pub(super) fn w4c_counters3_enters(&mut self, id: ObjId, p: PlayerId) -> i32 {
        if self.def_of(id).lp_pb.w4c_counters3.enters_with_greatest_creatures {
            let most = self.seats().map(|q| self.creatures(q).count()).max();
            self.w3ch_put(p, id, OWN, most.unwrap_or(0) as i32);
        }
        let own = &self.def_of(id).lp_pb.w4c_counters3;
        if (!own.enters_with_choice.is_empty() || own.enters_taking_counters_twice)
            && !self.lost_abilities(id)
        {
            let zcc = self.obj(id).zcc;
            self.w4cc3.enter_choices.push((id, zcc));
        }
        if !self.types_of(id).creature {
            return 0;
        }
        let words: Vec<Keywords> = self
            .permanents(p)
            .filter(|&x| x != id && !self.lost_abilities(x))
            .filter_map(|x| self.def_of(x).lp_pb.w4c_counters3.others_enter_with)
            .filter(|(whom, _)| *whom == W4cCounters3Whom::Creatures || self.obj(id).face_down)
            .map(|(_, k)| k)
            .collect();
        for k in words {
            self.w4c_counters3_put_marks(p, id, &keyword_kinds(k));
        }
        let colorless = self.colors_of(id) == [false; 5];
        let here: i32 = self
            .permanents(p)
            .filter(|&x| x != id && colorless && !self.lost_abilities(x))
            .map(|x| i32::from(self.def_of(x).lp_pb.w4c_counters3.colorless_enter_plus))
            .sum();
        let there = self.players[p]
            .graveyard
            .iter()
            .filter_map(|&x| self.def_of(x).lp_pb.w4c_counters3.graveyard_enter_plus)
            .filter(|&sub| self.has_subtype(id, sub))
            .count() as i32;
        let kicked = if self.def_of(id).lp_pb.w4c_counters3.kicked_plus_per_nonbasic && self.obj(id).kicked {
            let lands = self.opponents_permanents(p).map(|x| self.types_of(x));
            lands.filter(|t| t.land && !t.basic).count() as i32
        } else {
            0
        };
        here + there + kicked
    }

    /// `id` entered under `c`: "whenever a nontoken creature you control enters, if this has counters
    /// on it". One whose own counter is still being chosen has it (CR 614.1c).
    pub(super) fn w4c_counters3_entered(&mut self, c: PlayerId, id: ObjId) {
        if !self.types_of(id).creature || self.is_token(id) {
            return;
        }
        let when = When::W4cCounters3(W4cCounters3When::NontokenCreatureEntersWhileCountered);
        let zcc = self.obj(id).zcc;
        for w in self.permanents(c).collect::<Vec<_>>() {
            let Some(n) = self.def_of(w).triggers.iter().position(|t| t.when == when) else {
                continue;
            };
            let key = (w, self.obj(w).zcc);
            let asks = w == id && !self.def_of(w).lp_pb.w4c_counters3.enters_with_choice.is_empty();
            let has = asks || !self.w3ch_counters(w).is_empty() || self.w4cc3.enter_choices.contains(&key);
            if has && !self.lost_abilities(w) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(id),
                    amount: zcc as i32,
                    ..Game::casting(w, c)
                });
            }
        }
    }

    /// Before `then` gets priority: asks which counter the next permanent enters with. True if a
    /// decision is now pending.
    pub(super) fn w4c_counters3_ask_enter_choice(&mut self, then: PlayerId) -> bool {
        while !self.w4cc3.enter_choices.is_empty() {
            let (id, zcc) = self.w4cc3.enter_choices.remove(0);
            let o = self.obj(id);
            if o.zone == Zone::Battlefield && o.zcc == zcc {
                let p = o.controller;
                if self.def_of(id).lp_pb.w4c_counters3.enters_taking_counters_twice {
                    if self.w4c_counters3_ask_take(id, then, Vec::new()) {
                        return true;
                    }
                    continue;
                }
                let pick = W4cCounters3Pick::Enter { id, then };
                self.w4c_counters3_ask(p, id, W4cCounters3Ask::EnterCounter, pick);
                return true;
            }
        }
        false
    }

    /// Asks which permanent `id` takes the counters of next (CR 614.12: what it takes from was there
    /// before it). False with none left to choose.
    fn w4c_counters3_ask_take(&mut self, id: ObjId, then: PlayerId, chosen: Vec<ObjId>) -> bool {
        if self.w4c_counters3_takeable(id, &chosen).is_empty() {
            return false;
        }
        let p = self.obj(id).controller;
        let pick = W4cCounters3Pick::Take { id, then, chosen };
        self.w4c_counters3_ask(p, id, W4cCounters3Ask::TakeCountersFrom, pick);
        true
    }

    /// The artifacts, creatures and enchantments with counters on them, but `id` and those `chosen`.
    fn w4c_counters3_takeable(&self, id: ObjId, chosen: &[ObjId]) -> Vec<ObjId> {
        let all = self.seats().flat_map(|q| self.permanents(q));
        all.filter(|&x| x != id && !chosen.contains(&x))
            .filter(|&x| {
                let t = self.types_of(x);
                (t.artifact || t.creature || t.enchantment) && !self.w3ch_counters(x).is_empty()
            })
            .collect()
    }

    /// The answer, outside any resolution; then the player who was about to get priority does.
    pub(super) fn w4c_counters3_enter_chosen(&mut self, a: Action) {
        let (id, then) = match self.w4cc3.pick.take() {
            Some(W4cCounters3Pick::Enter { id, then }) => (id, then),
            Some(W4cCounters3Pick::Take { id, then, mut chosen }) => {
                if let Action::Pick(x) = a {
                    chosen.push(x);
                    if self.w4c_counters3_ask_take(id, then, chosen.clone()) {
                        return;
                    }
                }
                let taken: i32 = chosen
                    .into_iter()
                    .map(|x| self.w3ch_remove_kinds(x, W3cHKinds::Any))
                    .sum();
                self.enter_add_counters(id, 2 * taken); // one event with its other ones (CR 122.6)
                (id, then)
            }
            _ => return,
        };
        let kinds = self.def_of(id).lp_pb.w4c_counters3.enters_with_choice;
        if let Action::Mode(i) = a {
            if let Some(k) = kinds.get(i as usize).and_then(|k| k.code()) {
                let p = self.obj(id).controller;
                if k == 0 {
                    self.enter_add_counters(id, 1); // one event with its other ones (CR 122.6)
                } else {
                    self.w3ch_put(p, id, k, 1);
                }
            }
        }
        if self.end_turn {
            self.end_the_turn();
        } else {
            self.give_priority(then);
        }
    }

    /// `id` is about to leave the battlefield: which Equipment is attached to it.
    pub(super) fn w4c_counters3_leaving(&mut self, id: ObjId) {
        if !self.def_of(id).lp_pb.w4c_counters3.remembers_equipment {
            return;
        }
        let on = Some((id, self.obj(id).zcc));
        let worn: Vec<(ObjId, u32)> = self
            .battlefield
            .iter()
            .filter(|&&e| self.obj(e).attached_to == on && self.has_subtype(e, "Equipment"))
            .map(|&e| (e, self.obj(e).zcc))
            .collect();
        self.w4cc3.equipment.retain(|e| e.0 != id);
        self.w4cc3.equipment.push((id, worn));
    }

    /// One or more +1/+1 counters were just put on the creature `id`, by an effect or as it entered (its
    /// controller puts those: CR 122.6a).
    pub(super) fn w4c_counters3_plus_put(&mut self, id: ObjId) {
        if self.colors_of(id) != [false; 5] {
            return;
        }
        let putter = self.counter_putter(self.obj(id).controller);
        let when = When::W4cCounters3(W4cCounters3When::YouPutPlusOnOtherColorless);
        for w in self.permanents(putter).collect::<Vec<_>>() {
            if w != id && !self.lost_abilities(w) && self.def_of(w).triggers.iter().any(|t| t.when == when) {
                self.fire_source(w, when);
            }
        }
    }

    /// The cards in exile with a hit counter on them.
    pub fn w4c_counters3_hit_cards(&self) -> impl Iterator<Item = ObjId> + '_ {
        let there =
            move |&&(c, zcc): &&(ObjId, u32)| self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc;
        self.w4cc3.hit.iter().filter(there).map(|e| e.0)
    }

    /// Each creature in `hits` dealt that much combat damage to a player.
    pub(super) fn w4c_counters3_hits(&mut self, hits: &[(ObjId, i32)]) {
        for &(a, amount) in hits {
            if amount <= 0 || self.lost_abilities(a) {
                continue;
            }
            let (c, q) = (self.obj(a).controller, self.defending_player(a));
            for w in self.permanents(c).collect::<Vec<_>>() {
                let found = self.def_of(w).triggers.iter().position(|t| match t.when {
                    When::W4cCounters3(W4cCounters3When::YourTypeHitsPlayer(types)) => {
                        types.iter().any(|t| self.has_subtype(a, t))
                    }
                    _ => false,
                });
                if let (Some(n), false) = (found, self.lost_abilities(w)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(a),
                        about: Some(q),
                        ..Game::casting(w, c)
                    });
                }
            }
        }
    }

    // ---- state triggers ----

    /// This lane's state triggers (CR 603.8): each triggers while its state is true, unless it's
    /// already waiting or on the stack.
    pub(super) fn w4c_counters3_state_triggers(&mut self) {
        for x in self.battlefield.clone() {
            let o = self.obj(x);
            let now = |when: When| match when {
                When::W4cCounters3(W4cCounters3When::HasNoOwnCounters) => o.kind_counters <= 0,
                When::W4cCounters3(W4cCounters3When::LoyaltyAtMost(k)) => o.loyalty <= k,
                _ => false,
            };
            let found = self.def_of(x).triggers.iter().enumerate();
            let Some((n, when)) = found.map(|(n, t)| (n, t.when)).find(|t| now(t.1)) else {
                continue;
            };
            let waiting = self
                .triggered
                .iter()
                .chain(self.items.iter())
                .any(|t| t.source == x && t.kind == StackKind::Trigger(n));
            if !waiting && !self.lost_abilities(x) {
                self.fire_source(x, when);
            }
        }
    }

    // ---- damage ----

    /// Combat damage is about to be dealt.
    pub(super) fn w4c_counters3_combat_damage(&mut self) {
        self.w4cc3.combat_prevented.clear();
    }

    /// Damage would be dealt to `id`: if it becomes rad counters, whether it's prevented. Damage that
    /// can't be prevented still takes the counters (CR 615.12).
    pub(super) fn w4c_counters3_damage(&mut self, id: ObjId, amount: i32) -> bool {
        if !self.def_of(id).lp_pb.w4c_counters3.damage_becomes_rad
            || self.obj(id).zone != Zone::Battlefield
            || self.lost_abilities(id)
        {
            return false;
        }
        let mill = Effect::LaneT8(T8Effect::RadMill);
        let trigger = self
            .def_of(id)
            .triggers
            .iter()
            .position(|t| t.ability.effects.contains(&mill));
        let key = (id, self.obj(id).zcc);
        let removed = self.w3ch_remove(id, 0, amount);
        if removed == 0 {
            return self.in_combat_damage && self.w4cc3.combat_prevented.contains(&key);
        }
        if self.in_combat_damage {
            self.w4cc3.combat_prevented.push(key);
        }
        let by = self.obj(id).controller;
        for q in self.apnap().collect::<Vec<_>>() {
            let n = self.w4c_doublers_player_puts(by, q, removed);
            if n > 0 {
                let r = &mut self.t8.rad[q];
                r.0 += n;
                if let Some(t) = trigger {
                    r.1 = Some((id, t));
                }
                self.w4c_doublers_report(by, n);
            }
        }
        true
    }

    /// Whether `p` gains the life radiation would have them lose.
    pub(super) fn w4c_counters3_radiation_heals(&self, p: PlayerId) -> bool {
        self.w4cc3.on
            && self
                .permanents(p)
                .any(|x| self.def_of(x).lp_pb.w4c_counters3.radiation_heals && !self.lost_abilities(x))
    }

    // ---- effects ----

    /// Whether the item's source is still the permanent whose ability this is (CR 400.7).
    fn w4c_counters3_source_here(&self, item: &StackItem) -> bool {
        let o = self.obj(item.source);
        o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc)
    }

    /// `n` separate `def` tokens for `p`, each perhaps doubled: all that were created.
    fn w4c_counters3_tokens(&mut self, p: PlayerId, def: usize, n: usize) -> Vec<ObjId> {
        let mut made = Vec::new();
        for _ in 0..n {
            self.create_token(p, def);
            made.extend(self.last_created.iter().copied());
        }
        self.last_created = made.clone();
        made
    }

    /// Each kind of counter among `from` once, with its number and, for a card's own kind, its name.
    pub(super) fn w4c_counters3_kinds_among(&self, from: &[ObjId]) -> Vec<(u8, String)> {
        let mut kinds: Vec<(u8, String)> = Vec::new();
        for &x in from {
            for (k, _) in self.w3ch_counters(x) {
                let name = if k == OWN {
                    self.w4c_counters2_label(x)
                } else {
                    String::new()
                };
                let kind = (k, name);
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
        }
        kinds
    }

    pub(super) fn w4c_counters3_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCounters3Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCounters3Effect::SacrificeSourceThenToken { def } => {
                // Only its controller can sacrifice it (CR 701.21a).
                if self.w4c_counters3_source_here(item) && self.obj(src).controller == p {
                    self.run_effect(item, legal, Effect::SacrificeSource);
                    if self.obj(src).zone != Zone::Battlefield {
                        self.create_token(p, def);
                    }
                }
            }
            W4cCounters3Effect::ManifestDread => {
                self.w4cc3.manifested = None; // an empty library leaves no "that creature"
                let cards: Vec<ObjId> = self.players[p].library.iter().rev().take(2).copied().collect();
                match cards[..] {
                    [] => {}
                    [c] => self.manifest(p, c),
                    _ => self.ask(p, Decision::ManifestDread { cards }),
                }
            }
            W4cCounters3Effect::AnotherOfEachKind { slot } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    for (k, _) in self.w3ch_counters(x) {
                        self.w3ch_put(p, x, k, 1);
                    }
                } else {
                    for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                        self.w4c_counters3_another_for_player(p, q, src);
                    }
                }
            }
            W4cCounters3Effect::TwoTokensShareKinds { def } => {
                let tokens = self.w4c_counters3_tokens(p, def, 2);
                let yours: Vec<ObjId> = self.creatures(p).collect();
                let kinds = self.w4c_counters3_kinds_among(&yours);
                self.w4cc3.pick = Some(W4cCounters3Pick::Tokens {
                    player: p,
                    src,
                    tokens,
                    kinds: kinds.into_iter().map(|k| k.0).collect(),
                    chosen: Vec::new(),
                });
                self.w4c_counters3_next();
            }
            W4cCounters3Effect::ThreeTappedLifeGainedTokens { def, counter } => {
                let x = self.life_gained_this_turn[p].max(0);
                let made = self.w4c_counters3_tokens(p, def, 3);
                for &t in &made {
                    let o = self.obj_mut(t);
                    o.copy_base_pt = Some((x, x));
                    o.tapped = true;
                }
                if let Some(k) = W3cHKinds::Keyword(counter).code() {
                    for t in made {
                        self.w3ch_put(p, t, k, 1);
                    }
                }
            }
            W4cCounters3Effect::PutOnManifested { plus, keyword } => {
                if let Some((x, zcc)) = self.w4cc3.manifested.take() {
                    if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc {
                        self.w3ch_put(p, x, 0, plus);
                        self.w4c_counters3_put_marks(p, x, &keyword_kinds(keyword));
                    }
                }
            }
            W4cCounters3Effect::TurnFaceUpOrPlus => {
                // The same object, not one that left and came back (`w3ch_hits` notes which it was).
                let here = |x: &ObjId| {
                    let o = self.obj(*x);
                    o.zone == Zone::Battlefield && o.zcc as i32 == item.amount
                };
                let Some(x) = item.extra.filter(here) else {
                    return;
                };
                if self.can_turn_face_up(x) {
                    let pick = W4cCounters3Pick::FaceUp { player: p, id: x };
                    self.w4c_counters3_ask(p, x, W4cCounters3Ask::FaceUpOrCounter, pick);
                } else {
                    self.w3ch_put(p, x, 0, 1); // the other can't be chosen (CR 608.2d)
                }
            }
            W4cCounters3Effect::PutOnEachFaceDown(k) => {
                let down: Vec<ObjId> = self.creatures(p).filter(|&x| self.obj(x).face_down).collect();
                for x in down {
                    self.w4c_counters3_put_marks(p, x, &keyword_kinds(k));
                }
            }
            W4cCounters3Effect::MoveAnyOnto { slot } => {
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let from: Vec<ObjId> = self.creatures(p).filter(|&c| c != x).collect();
                    self.w3ch_move_any_onto(p, x, from);
                }
            }
            W4cCounters3Effect::CopySpellForEachKind => {
                let yours: Vec<ObjId> = self.permanents(p).collect();
                let item = StackItem {
                    amount: self.w4c_counters3_kinds_among(&yours).len() as i32,
                    ..item.clone()
                };
                self.run_effect(&item, legal, Effect::CopySourceSpell { storm: true });
            }
            W4cCounters3Effect::DrawForEachKindOnEventObject => {
                let Some(x) = item.extra else {
                    return;
                };
                // As it is, or as it last was on the battlefield (CR 608.2h).
                let here = self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc as i32 == item.amount;
                let kinds = if here {
                    self.w3ch_counters(x)
                } else {
                    self.w3ch_last_counters(x)
                };
                if !kinds.is_empty() {
                    let n = kinds.len() as u8;
                    self.run_effect(item, legal, Effect::Draw { who: Who::You, n });
                }
            }
            W4cCounters3Effect::HandOverTo { slot } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                for (k, n) in self.w3ch_last_counters(src) {
                    self.w3ch_put(p, x, k, n);
                }
                let worn = self.w4cc3.equipment.iter().find(|e| e.0 == src);
                let worn: Vec<(ObjId, u32)> = worn.map_or(Vec::new(), |e| e.1.clone());
                let from: Vec<ObjId> = worn
                    .into_iter()
                    .filter(|&(e, zcc)| self.obj(e).zcc == zcc && self.lpf_can_attach(e, x, p))
                    .map(|e| e.0)
                    .collect();
                match from[..] {
                    [] => {}
                    [e] => self.w4c_counters3_attach(e, x),
                    _ => {
                        let pick = W4cCounters3Pick::Equipment { from, to: x };
                        self.w4c_counters3_ask(p, src, W4cCounters3Ask::WhichEquipment, pick);
                    }
                }
            }
            W4cCounters3Effect::MillThenReturnPermanent { mill, mv } => {
                self.mill(p, mill as usize);
                let from: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let d = self.def_of(c);
                        d.types.is_permanent() && d.cost.mana_value() <= mv
                    })
                    .collect();
                match from[..] {
                    [] => {}
                    [c] => self.w4c_counters3_return(c),
                    _ => {
                        let pick = W4cCounters3Pick::Return { from };
                        self.w4c_counters3_ask(p, src, W4cCounters3Ask::ReturnCard, pick);
                    }
                }
            }
            W4cCounters3Effect::PutSameOnEntered => {
                let kinds = if self.w4c_counters3_source_here(item) {
                    self.w3ch_counters(src)
                } else {
                    self.w3ch_last_counters(src)
                };
                if let Some(x) = item.extra {
                    if self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc as i32 == item.amount {
                        for (k, n) in kinds {
                            self.w3ch_put(p, x, k, n);
                        }
                    }
                }
            }
            W4cCounters3Effect::TransformSource => {
                if self.w4c_counters3_source_here(item) {
                    self.run_effect(item, legal, Effect::TransformSelf);
                }
            }
            W4cCounters3Effect::SacrificeSourceThenPowerTokens { def } => {
                // Its power just before, or as it last was on the battlefield (CR 608.2h). The tokens
                // come either way: it isn't "if you do".
                let power = if self.w4c_counters3_source_here(item) {
                    let power = self.power(src);
                    if self.obj(src).controller == p {
                        self.run_effect(item, legal, Effect::SacrificeSource);
                    }
                    power
                } else {
                    self.obj(src).last_power
                };
                if power > 0 {
                    let n = power.min(i32::from(u8::MAX)) as u8;
                    let who = Who::You;
                    self.run_effect(item, legal, Effect::CreateToken { who, def, n });
                }
            }
            W4cCounters3Effect::ManifestPerCounter => {
                let n: i32 = self.w3ch_last_counters(src).iter().map(|k| k.1).sum();
                for _ in 0..n {
                    // One at a time (CR 701.40e).
                    let Some(&c) = self.players[p].library.last() else {
                        break;
                    };
                    self.manifest(p, c);
                    if self.obj(c).zone == Zone::Library {
                        break; // it can't enter: the next one is the same card
                    }
                }
            }
            W4cCounters3Effect::RevealTopFieldAndHand { n, keyword } => {
                let library = self.players[p].library.iter().rev();
                let cards: Vec<ObjId> = library.take(n as usize).copied().collect();
                // An Aura that could enchant nothing can't be put there (CR 303.4g).
                let from: Vec<ObjId> = self
                    .w4c_counters3_revealed_permanents(&cards)
                    .into_iter()
                    .filter(|&c| !self.def_of(c).aura || !self.aura_hosts(c, p).is_empty())
                    .collect();
                if from.is_empty() {
                    self.w4c_counters3_revealed_to_hand(p, src, cards);
                } else {
                    let pick = W4cCounters3Pick::ToField {
                        player: p,
                        src,
                        cards,
                        from,
                        keyword,
                    };
                    self.w4c_counters3_ask(p, src, W4cCounters3Ask::RevealedToField, pick);
                }
            }
            W4cCounters3Effect::ExileWithHitCounter => {
                if let Some(c) = item.extra {
                    let o = self.obj(c);
                    if o.zone == Zone::Graveyard && o.zcc as i32 == item.amount {
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            let zcc = self.obj(c).zcc;
                            self.w4cc3.hit.push((c, zcc));
                        }
                    }
                }
            }
            W4cCounters3Effect::MayTakeHitCounter => {
                let from: Vec<ObjId> = self
                    .w4c_counters3_hit_cards()
                    .filter(|&c| item.about == Some(self.obj(c).owner))
                    .collect();
                if from.is_empty() {
                    self.resolving.as_mut().expect("resolving").remaining.clear();
                } else {
                    let pick = W4cCounters3Pick::HitCounter { from };
                    self.w4c_counters3_ask(p, src, W4cCounters3Ask::HitCounter, pick);
                }
            }
            W4cCounters3Effect::Flood { slot } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w3ch_put(p, x, W4C_COUNTERS3_FLOOD, 1);
                if self.types_of(x).creature {
                    // This creature as it is; once it's gone, the card that has this ability (it may
                    // have been a copy: CR 608.2h).
                    let floods = |d: &CardDef| {
                        let mut all = d.triggers.iter().flat_map(|t| t.ability.effects.iter());
                        all.any(|&f| f == Effect::LaneW4cCounters3(e))
                    };
                    let def = self.obj(src).def;
                    let gone = !floods(&self.defs[def]);
                    let of = if gone {
                        self.defs.iter().position(floods)
                    } else {
                        None
                    };
                    self.become_copy(x, of.unwrap_or(def));
                }
                if self.types_of(x).land && !self.obj(x).extra_subtypes.contains(&"Island") {
                    self.obj_mut(x).extra_subtypes.push("Island");
                }
            }
            W4cCounters3Effect::ReturnTargetsAsArtifacts { counter } => {
                let cards: Vec<ObjId> = (0..item.targets.len() as u8)
                    .filter_map(|n| Game::slot_object(item, legal, n))
                    .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.def_of(c).types.is_permanent())
                    .collect();
                for &c in &cards {
                    // An artifact already as it enters (CR 611.2e): written for the object it's about to
                    // be, as lane type's `ReturnAs`.
                    let change = TypeChange {
                        zcc: self.obj(c).zcc + 1,
                        turn: u32::MAX,
                        artifact: true,
                        ..TypeChange::default()
                    };
                    self.obj_mut(c).type_changes.push(change);
                    self.move_to_under(c, p);
                    let o = self.obj_mut(c);
                    if o.zone == Zone::Battlefield && o.zcc == change.zcc {
                        self.w3ch_put(p, c, counter, 1);
                    } else {
                        o.type_changes.retain(|t| *t != change); // it never entered
                    }
                }
                self.entered_together(&cards);
            }
        }
    }

    fn w4c_counters3_attach(&mut self, e: ObjId, to: ObjId) {
        let zcc = self.obj(to).zcc;
        let o = self.obj_mut(e);
        o.attached_to = Some((to, zcc));
        o.enchanted_player = None;
    }

    /// The card `c` returns from its owner's graveyard; an Aura's host is asked first (CR 303.4f).
    fn w4c_counters3_return(&mut self, c: ObjId) {
        let d = self.def_of(c);
        let (auras, others) = if d.aura || d.reanimating_aura {
            (vec![c], Vec::new())
        } else {
            (Vec::new(), vec![c])
        };
        self.lpt_graveyard_permanents_enter(auras, others, Vec::new(), false);
    }

    /// `by` gives the player `q` another counter of each kind they have.
    fn w4c_counters3_another_for_player(&mut self, by: PlayerId, q: PlayerId, src: ObjId) {
        let n = self.w4c_doublers_player_puts(by, q, 1);
        let put = self.w4c_counters3_more_of_each(q, n, Some(src));
        self.w4c_doublers_report(by, put);
    }

    /// The player `q` gets `n` more counters (already doubled or halved) of each kind they have (CR
    /// 122.1): poison, energy, experience, rad. How many that were in all; reports nothing.
    pub(super) fn w4c_counters3_more_of_each(&mut self, q: PlayerId, n: i32, src: Option<ObjId>) -> i32 {
        let mut put = 0;
        if n <= 0 {
            return put;
        }
        if self.players[q].poison > 0 {
            let had = self.players[q].poison;
            self.gain_poison(q, n, src);
            put += self.players[q].poison - had; // none for a player who can't get them
        }
        if self.players[q].energy > 0 {
            self.players[q].energy += n as u32;
            put += n;
        }
        if self.grpd.experience[q] > 0 {
            self.grpd.experience[q] += n as u32;
            put += n;
        }
        if self.t8.rad[q].0 > 0 {
            self.t8.rad[q].0 += n;
            put += n;
        }
        put
    }

    /// The permanent cards among the revealed `cards` that are still in the library.
    fn w4c_counters3_revealed_permanents(&self, cards: &[ObjId]) -> Vec<ObjId> {
        let there = cards
            .iter()
            .copied()
            .filter(|&c| self.obj(c).zone == Zone::Library);
        there.filter(|&c| self.def_of(c).types.is_permanent()).collect()
    }

    /// The second half of `RevealTopFieldAndHand`.
    fn w4c_counters3_revealed_to_hand(&mut self, p: PlayerId, src: ObjId, cards: Vec<ObjId>) {
        let from = self.w4c_counters3_revealed_permanents(&cards);
        if from.is_empty() {
            self.w4c_counters3_revealed_rest(cards);
        } else {
            let pick = W4cCounters3Pick::ToHand { cards, from };
            self.w4c_counters3_ask(p, src, W4cCounters3Ask::RevealedToHand, pick);
        }
    }

    /// "Put the rest into your graveyard."
    fn w4c_counters3_revealed_rest(&mut self, cards: Vec<ObjId>) {
        for c in cards {
            if self.obj(c).zone == Zone::Library {
                self.move_to(c, Zone::Graveyard);
            }
        }
    }

    /// Whether `id` is a land that became an Island in addition to its other types (CR 205.1b). That's an
    /// `Object::extra_subtypes`, which goes as it leaves the battlefield.
    pub(super) fn w4c_counters3_island(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.w4cc3.on
            && o.zone == Zone::Battlefield
            && o.subtype_override.is_none()
            && o.extra_subtypes.contains(&"Island")
            && self.types_of(id).land
    }

    /// `p`'s lands that became Islands in addition also have "{T}: Add {U}" (CR 305.6), in `out`, the
    /// untapped permanents that make mana. A Blood Moon that's there takes the ability away, whichever
    /// came first (as with the engine's other land types).
    pub(super) fn w4c_counters3_island_mana(&self, p: PlayerId, out: &mut Vec<(ObjId, ManaSource)>) {
        for id in self.permanents(p).filter(|&x| self.w4c_counters3_island(x)) {
            if self.blood_mooned(id) || self.lost_abilities(id) {
                continue;
            }
            if let Some(e) = out.iter_mut().find(|e| e.0 == id) {
                e.1.colors[crate::Color::Blue as usize] = true;
            } else if self.can_tap(id) && !self.activation_stopped(id) && !self.abolished(p, id) {
                out.push((id, ManaSource::of(&[crate::Color::Blue])));
            }
        }
    }

    // ---- the questions ----

    fn w4c_counters3_ask(
        &mut self,
        player: PlayerId,
        source: ObjId,
        ask: W4cCounters3Ask,
        pick: W4cCounters3Pick,
    ) {
        self.w4cc3.pick = Some(pick);
        let d = Decision::LpPbAsk {
            source,
            player,
            why: LpPbWhy::W4cCounters3(ask),
        };
        self.ask(player, d);
    }

    /// Asks about the next kind, or puts every counter chosen, all at once.
    fn w4c_counters3_next(&mut self) {
        let Some(W4cCounters3Pick::Tokens {
            player,
            src,
            tokens,
            kinds,
            chosen,
        }) = self.w4cc3.pick.clone()
        else {
            return;
        };
        if let (Some(&k), false) = (kinds.first(), tokens.is_empty()) {
            let d = Decision::LpPbAsk {
                source: src,
                player,
                why: LpPbWhy::W4cCounters3(W4cCounters3Ask::TokenForKind(k)),
            };
            self.ask(player, d);
            return;
        }
        self.w4cc3.pick = None;
        for (x, k) in chosen {
            self.w3ch_put(player, x, k, 1);
        }
    }

    /// `LpPbWhy::W4cCounters3`'s answers.
    pub(super) fn w4c_counters3_legal(&self) -> Vec<Action> {
        match self.w4cc3.pick.as_ref() {
            Some(W4cCounters3Pick::Tokens { tokens, .. }) => {
                tokens.iter().map(|&x| Action::Pick(x)).collect()
            }
            Some(W4cCounters3Pick::Enter { id, .. }) => {
                let n = self.def_of(*id).lp_pb.w4c_counters3.enters_with_choice.len();
                (0..n).map(|i| Action::Mode(i as u8)).collect()
            }
            Some(W4cCounters3Pick::FaceUp { .. }) => vec![Action::Mode(0), Action::Mode(1)],
            Some(W4cCounters3Pick::Equipment { from, .. } | W4cCounters3Pick::Return { from }) => {
                from.iter().map(|&x| Action::Pick(x)).collect()
            }
            Some(
                W4cCounters3Pick::ToField { from, .. }
                | W4cCounters3Pick::ToHand { from, .. }
                | W4cCounters3Pick::HitCounter { from },
            ) => {
                let picks = from.iter().map(|&x| Action::Pick(x));
                picks.chain([Action::No]).collect()
            }
            Some(W4cCounters3Pick::Take { id, chosen, .. }) => {
                let from = self.w4c_counters3_takeable(*id, chosen);
                from.into_iter().map(Action::Pick).chain([Action::No]).collect()
            }
            Some(W4cCounters3Pick::AuraHost { hosts, .. }) => {
                hosts.iter().map(|&x| Action::Pick(x)).collect()
            }
            None => vec![Action::No],
        }
    }

    pub(super) fn w4c_counters3_decide(&mut self, a: Action) {
        if let Some(W4cCounters3Pick::Tokens { kinds, chosen, .. }) = self.w4cc3.pick.as_mut() {
            if let (Action::Pick(x), false) = (a, kinds.is_empty()) {
                chosen.push((x, kinds.remove(0)));
            }
            return self.w4c_counters3_next();
        }
        match (self.w4cc3.pick.take(), a) {
            (Some(W4cCounters3Pick::FaceUp { id, .. }), Action::Mode(0)) => {
                self.obj_mut(id).face_down = false;
                self.resync_static_source(id);
                self.turned_face_up(id);
            }
            (Some(W4cCounters3Pick::FaceUp { player, id }), _) => self.w3ch_put(player, id, 0, 1),
            (Some(W4cCounters3Pick::Equipment { to, .. }), Action::Pick(e)) => {
                self.w4c_counters3_attach(e, to)
            }
            (Some(W4cCounters3Pick::Return { .. }), Action::Pick(c)) => self.w4c_counters3_return(c),
            (
                Some(W4cCounters3Pick::ToField {
                    player,
                    src,
                    cards,
                    keyword,
                    ..
                }),
                a,
            ) => {
                if let Action::Pick(c) = a {
                    if self.def_of(c).aura {
                        let hosts = self.aura_hosts(c, player);
                        let pick = W4cCounters3Pick::AuraHost {
                            player,
                            src,
                            cards,
                            aura: c,
                            hosts,
                            keyword,
                        };
                        return self.w4c_counters3_ask(player, src, W4cCounters3Ask::RevealedAuraHost, pick);
                    }
                    self.move_to_under(c, player);
                    self.w4c_counters3_put_marks(player, c, &keyword_kinds(keyword));
                }
                self.w4c_counters3_revealed_to_hand(player, src, cards);
            }
            (
                Some(W4cCounters3Pick::AuraHost {
                    player,
                    src,
                    cards,
                    aura,
                    keyword,
                    ..
                }),
                Action::Pick(x),
            ) => {
                let zcc = self.obj(x).zcc;
                if self.put_aura_attached(aura, x, zcc, player) {
                    self.w4c_counters3_put_marks(player, aura, &keyword_kinds(keyword));
                }
                self.w4c_counters3_revealed_to_hand(player, src, cards);
            }
            (Some(W4cCounters3Pick::HitCounter { .. }), Action::Pick(c)) => {
                if let Some(i) = self.w4cc3.hit.iter().position(|e| e.0 == c) {
                    self.w4cc3.hit.remove(i);
                }
            }
            (Some(W4cCounters3Pick::HitCounter { .. }), _) => {
                self.resolving.as_mut().expect("resolving").remaining.clear();
            }
            (Some(W4cCounters3Pick::ToHand { cards, .. }), a) => {
                if let Action::Pick(c) = a {
                    self.move_to(c, Zone::Hand);
                }
                self.w4c_counters3_revealed_rest(cards);
            }
            _ => {}
        }
    }
}
