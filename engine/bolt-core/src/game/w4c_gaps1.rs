//! Cards push 4, core lane gaps1: pieces for commanders and a few spells of the Commander precons
//! that no other lane had.
//!
//! - **Assimilate** (Star Trek; [`Game::w4c_gaps1_assimilate`]): a card is put onto the battlefield
//!   under your control with a +1/+1 counter on it. It's a Borg artifact creature and loses all other
//!   creature types, from the moment it enters: abilities that look at what entered see a Borg.
//! - **A free cast of the revealed top card** (Commander Spock): the card stays on top of the library
//!   while the player decides, and the rest of the ability goes on after the window closes.
//! - **What entered under your control this turn** ([`W4cGaps1If::AnotherEnteredThisTurn`]), as it was
//!   when it entered, still there or not.
//! - **-1/-1 counters put on a creature** ([`W4cGaps1When::MinusCountersPutOnCreature`]), however
//!   they were put there: an effect, a cost, damage or entering with them.
//! - Smaller ones, each named by its card below.
//!
//! Everything that watches the game is behind [`W4cGaps1State::on`], set when a card with one of these
//! pieces is in the game, so any other game runs exactly as before. Tests: bolt-cards
//! tests/w4_c_gaps1.rs.

use super::w3c_a::{W3cACount, W3cAStat};
use super::w3c_e::{W3cECards, W3cEEffect, W3cEN, W3cEPlay, W3cEUntil, W3cEWho};
use super::*;
use crate::effect::{Ability, W3cCEffect, W3cSpell, W3cTimes};

/// When one of this lane's abilities triggers ([`When::W4cGaps1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps1When {
    /// "Whenever one or more -1/-1 counters are put on a creature", anyone's: the creature is
    /// `StackItem::extra`, its controller `about`.
    MinusCountersPutOnCreature,
    /// Ward with a cost of this lane's: this permanent became the target of a spell or ability an
    /// opponent controls, `StackItem::extra` its source (CR 702.21a).
    Ward,
    /// "Whenever one or more tokens you control attack a player": once for each such player, `about`.
    TokensAttackAPlayer,
    /// Eminence: "Whenever you attack with one or more [subtype]s, if this is in the command zone or
    /// on the battlefield".
    EminenceAttackWith(&'static str),
    /// "Whenever you sacrifice a creature. This ability triggers only once each turn."
    YouSacrificeCreatureOnceEachTurn,
    /// "Whenever you cast an Artificer or artifact spell."
    YouCastSubtypeOrArtifact(&'static str),
}

/// This lane's conditions ([`Condition::W4cGaps1If`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps1If {
    /// "If another [Elf, Human] entered the battlefield under your control this turn": one of
    /// [`WATCHED`].
    AnotherEnteredThisTurn(&'static str),
    /// It's an opponent's turn.
    OpponentsTurn,
    /// The source is in the command zone or on the battlefield.
    InCommandZoneOrOnBattlefield,
}

/// The creature types [`W4cGaps1If::AnotherEnteredThisTurn`] can ask about.
const WATCHED: [&str; 2] = ["Elf", "Human"];

/// This lane's effects ([`Effect::LaneW4cGaps1`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps1Effect {
    /// Commander Spock: reveal the top card of your library; you may cast it free if its mana value
    /// is at most the number of differently named lands you control, or put a land onto the
    /// battlefield tapped; if it's still on top, draw a card.
    RevealTopCastOrPut,
    /// The end of that: the revealed card is still on top.
    DrawIfStillOnTop,
    /// The Borg Queen: the player in this slot exiles from the top until a creature card, which you
    /// assimilate; they put the rest on the bottom in a random order.
    AssimilateFromLibraryOf(u8),
    /// Worf: exile the top X cards of your library, X the opponents you attacked this turn; you may
    /// play them until the end of your next turn.
    ExileTopPerOpponentAttacked,
    /// Rootha: an X/X token of this definition, X the greatest mana value among the instant and
    /// sorcery spells you've cast this turn.
    TokenOfGreatestSpellCast(usize),
    /// Shiko and Narset: copy the trigger's spell if it targets a permanent or player, with new
    /// targets if you like; otherwise draw a card.
    CopySpellThatTargetsElseDraw,
    /// Neyali: exile the top card of your library; you may play it during any turn you attacked with
    /// a token.
    ExileTopPlayableWhenTokensAttacked,
    /// Satya: at the beginning of the next end step the source's trigger of this number happens for
    /// each token this just created.
    CreatedAtNextEndStep(usize),
    /// Satya: sacrifice the trigger's token unless you pay {E} equal to its mana value.
    SacrificeUnlessPayEnergyManaValue,
    /// Pantlaza: discover X, X the toughness of the trigger's object (as it last was).
    DiscoverToughness,
    /// Clavileño: the creature in this slot becomes a Demon in addition to its other types and gains
    /// the source's trigger of this number as a dies trigger, both for good.
    BecomesDemonGainsDies { slot: u8, trigger: usize },
    /// Admiral Brass: the card in this slot returns with a finality counter, base power and toughness
    /// this, and haste until end of turn.
    ReturnWithFinality { slot: u8, power: i32, toughness: i32 },
    /// Galadriel: will of the council, dominion or guidance.
    CouncilOfDominion,
    /// The rest of that, from this seat's vote on.
    CouncilVoteFrom(u8),
    /// Put a +1/+1 counter on your Ring-bearer.
    CounterOnRingBearer,
    /// Forget what was created before: `CreatedEnterAttacking` is about what comes next.
    ForgetCreated,
    /// Ghired: what this ability created enters tapped and attacking.
    CreatedEnterAttacking,
    /// Scrap Mastery.
    ExileAndReturnArtifacts,
    /// Grip of Phyresis: gain control of the Equipment in this slot, then create a token and attach
    /// that Equipment to it.
    TakeEquipmentOntoToken { slot: u8, def: usize },
    /// Ancient Excavation: draw cards equal to the number of cards in your hand, then discard a card
    /// for each card drawn.
    DrawHandSizeThenDiscardDrawn,
    /// The end of that.
    DiscardDrawn,
    /// If you control `n` or more of this subtype, draw a card.
    DrawIfYouControl { subtype: &'static str, n: u8 },
    /// If you control three or more creatures with different powers, draw a card (coven).
    DrawIfCoven,
    /// Heroes in a Half Shell: a +1/+1 counter on each of the creatures that dealt the damage.
    CounterOnEachOfThose,
    /// Auntie Ool's ward: counter the spell or ability unless its controller blights `n`.
    CounterUnlessBlight(u8),
    /// Auntie Ool: draw a card if you control the trigger's creature, else its controller loses 1
    /// life.
    DrawIfYoursElseLoseOne,
    /// Jace: the active player may pay {2}; if they don't, creatures they control can't attack Jaces
    /// you control this turn.
    ActiveMayPayOrCantAttackJaces,
    /// Put a card from your hand on the bottom of your library.
    HandCardToBottom,
    /// Reveal cards from the top of your library until a creature or planeswalker card; it goes onto
    /// the battlefield, the rest on the bottom in a random order.
    RevealUntilCreatureOrPlaneswalker,
}

/// What this lane asks ([`LpPbWhy::W4cGaps1Pick`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cGaps1Ask {
    /// `Yes` puts the revealed land onto the battlefield tapped, `No` leaves it.
    PutLand,
    /// `Yes` votes for dominion, `No` for guidance.
    Vote,
    /// `Pick` a creature to blight this much, `No`: the spell or ability is countered.
    Blight { n: u8, against: ObjId },
    /// `Yes` pays this much {E}, `No` sacrifices this token.
    PayEnergy { n: u32, token: ObjId },
    /// `Yes` pays {2}, `No`: this player's creatures can't attack the asker's Jaces this turn.
    PayTwo { jace: u8 },
    /// `Pick` a card of your hand to put on the bottom of your library.
    ToBottom,
    /// `Pick` the created token this Equipment is attached to.
    AttachTo(ObjId),
}

/// A permanent that entered this turn, as it did.
#[derive(Clone, Copy, Debug)]
struct Entered {
    turn: u32,
    id: ObjId,
    zcc: u32,
    player: PlayerId,
    is: [bool; WATCHED.len()],
}

/// "It gains 'When this creature dies, ...'", with no duration.
#[derive(Clone, Debug)]
struct GainedDies {
    creature: ObjId,
    zcc: u32,
    ability: Ability,
    /// What made it lose its abilities already then ([`Game::w4c_gaps1_losses`]).
    losses: Vec<(ObjId, u32)>,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cGaps1State {
    /// A card with one of this lane's pieces is in the game (never cleared).
    pub on: bool,
    /// Assimilated permanents: (card, its zone-change count).
    borgs: Vec<(ObjId, u32)>,
    /// The card entering assimilated right now.
    assimilating: Option<ObjId>,
    /// The card entering right now with a finality counter and this base power and toughness.
    returning: Option<(ObjId, i32, i32)>,
    /// Commander Spock's revealed card, with its zone-change count.
    revealed: Option<(ObjId, u32)>,
    /// The ability whose cast window is open, and the greatest mana value it allows.
    window: Option<(StackItem, u32)>,
    entered: Vec<Entered>,
    /// (turn, player, mana value) of each instant or sorcery spell cast this turn.
    casts: Vec<(u32, PlayerId, u32)>,
    /// Neyali's cards: (card, its zone-change count, who may play it).
    playable: Vec<(ObjId, u32, PlayerId)>,
    /// The last turn each player attacked with a token.
    token_attack: Seats<u32>,
    /// (source, ability, controller, token, its zone-change count) at the next end step.
    at_end: Vec<(ObjId, Ability, PlayerId, ObjId, u32)>,
    /// Creatures with a dies trigger for good.
    dies: Vec<GainedDies>,
    /// Votes for dominion and for guidance.
    votes: (u8, u8),
    /// `Game::draws_this_turn` before the draw.
    drawn_before: u32,
    /// (turn, whose creatures, whose Jaces) they can't attack.
    jaces: Vec<(u32, PlayerId, PlayerId)>,
    /// The tokens an Equipment may be attached to.
    made: Vec<ObjId>,
    /// "Whenever you sacrifice a creature" once each turn, of permanents that left: the permanent, its
    /// zone-change count there, the trigger's number and ability.
    left: Vec<(ObjId, u32, usize, Ability)>,
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4c_gaps1_note_def(&mut self, def: usize) {
        if self.w4c_gaps1.on {
            return;
        }
        let d = &self.defs[def];
        let mine = |a: &Ability| {
            matches!(a.condition, Some(Condition::W4cGaps1If(_)))
                || a.effects.iter().any(|e| matches!(e, Effect::LaneW4cGaps1(_)))
        };
        self.w4c_gaps1.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.triggers
                .iter()
                .any(|t| matches!(t.when, When::W4cGaps1(_)) || mine(&t.ability))
                || f.activated
                    .iter()
                    .any(|a| a.w4c_gaps1_exile_artifact_mv_x || mine(&a.ability))
                || f.spell.as_ref().is_some_and(mine)
        });
    }

    // ---- hooks ----

    /// `id` enters, before anything looks at it: an assimilated card is a Borg artifact creature
    /// from the start, with its counter.
    pub(super) fn w4c_gaps1_entering(&mut self, id: ObjId, to: Zone) {
        if let Some((_, power, toughness)) = self.w4c_gaps1.returning.take_if(|e| e.0 == id) {
            if to == Zone::Battlefield {
                self.w4c_gaps1_enters_returned(id, (power, toughness));
            }
        }
        if self.w4c_gaps1.assimilating != Some(id) {
            return;
        }
        self.w4c_gaps1.assimilating = None;
        if to != Zone::Battlefield {
            return;
        }
        let zcc = self.obj(id).zcc;
        self.w4c_gaps1.borgs.push((id, zcc));
        self.obj_mut(id).subtype_override = Some("Borg"); // remembered when it leaves
        self.add_type_change(
            id,
            TypeChange {
                turn: u32::MAX,
                artifact: true,
                ..TypeChange::default()
            },
        );
        self.enter_add_counters(id, 1);
    }

    /// Admiral Brass's card enters: "with a finality counter on it", and "it has base power and toughness
    /// 4/4" from the start (CR 611.2e).
    fn w4c_gaps1_enters_returned(&mut self, id: ObjId, base_pt: (i32, i32)) {
        self.add_type_change(
            id,
            TypeChange {
                turn: u32::MAX,
                base_pt: Some(base_pt),
                ..TypeChange::default()
            },
        );
        if !self.cant_have_counters(id) {
            self.obj_mut(id).finality = true;
            self.counters_placed(self.obj(id).controller, 1);
            self.counter_put_on(id);
        }
    }

    /// `id` entered the battlefield.
    pub(super) fn w4c_gaps1_entered(&mut self, id: ObjId) {
        let (turn, zcc, player) = (self.turn, self.obj(id).zcc, self.obj(id).controller);
        let mut is = [false; WATCHED.len()];
        for (k, s) in WATCHED.iter().enumerate() {
            is[k] = self.has_subtype(id, s);
        }
        self.w4c_gaps1.entered.retain(|e| e.turn == turn);
        self.w4c_gaps1.entered.push(Entered {
            turn,
            id,
            zcc,
            player,
            is,
        });
    }

    /// Whether `id` is an assimilated permanent.
    pub(super) fn w4c_gaps1_assimilated(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield && self.w4c_gaps1.borgs.contains(&(id, o.zcc))
    }

    /// Whether changeling, printed or copied, makes `id` every creature type. Not if it's assimilated:
    /// changeling applies first in its layer (CR 613.3, 702.73a), then it loses all other creature
    /// types. Whether it has lost its abilities is for the caller to ask.
    pub(super) fn w4c_gaps1_changeling(&self, id: ObjId) -> bool {
        (self.def_of(id).changeling || self.obj(id).copy_changeling) && !self.w4c_gaps1_assimilated(id)
    }

    /// For `id`, which just left the battlefield, if it was assimilated there: whether it had the
    /// creature type `s` (CR 603.10a). `None` for any other: its card says it.
    pub(super) fn w4c_gaps1_was_borg(&self, id: ObjId, s: &str) -> Option<bool> {
        let o = self.obj(id);
        let was = o.zone != Zone::Battlefield && o.zcc > 0 && self.w4c_gaps1.borgs.contains(&(id, o.zcc - 1));
        was.then(|| o.last_subtypes.contains(&s))
    }

    /// Whether `id` has the subtype `s`, if it's assimilated: Borg and what isn't a creature type.
    pub(super) fn w4c_gaps1_borg(&self, id: ObjId, s: &str) -> Option<bool> {
        if !self.w4c_gaps1_assimilated(id) {
            return None;
        }
        let o = self.obj(id);
        let printed = NONCREATURE_SUBTYPES.contains(&s) && self.def_of(id).subtypes.iter().any(|x| x == s);
        Some(s == "Borg" || printed || o.extra_subtypes.contains(&s))
    }

    /// `id`, controlled by `last`, died.
    pub(super) fn w4c_gaps1_died(&mut self, id: ObjId, last: PlayerId) {
        let was = self.obj(id).zcc.wrapping_sub(1);
        let mut gained: Vec<Ability> = Vec::new();
        self.w4c_gaps1.dies.retain(|e| {
            let its = e.creature == id && e.zcc == was;
            if its {
                gained.push(e.ability.clone());
            }
            !its
        });
        for ability in gained {
            self.w4c_gaps1_push_trigger(id, last, ability);
        }
    }

    /// The permanents whose effects make `id` lose all abilities now, with their zone-change counts:
    /// an Aura on it, Dress Down, Tishana's Tidebinder.
    fn w4c_gaps1_losses(&self, id: ObjId) -> Vec<(ObjId, u32)> {
        let zcc = self.obj(id).zcc;
        let dressed_down = self.lpc_dressed_down(id);
        let sources = self.static_sources.iter().copied();
        let mut v: Vec<(ObjId, u32)> = sources
            .filter(|&x| {
                let d = self.def_of(x);
                (dressed_down && d.mana_ext.creatures_lose_all_abilities)
                    || (self.obj(x).attached_to == Some((id, zcc))
                        && d.statics.iter().any(|s| s.lose_abilities))
            })
            .map(|x| (x, self.obj(x).zcc))
            .collect();
        if self.grpc.on && self.grpc11_tidebound(id) {
            let bound = self.grpc.tidebound.iter();
            v.extend(bound.filter(|e| (e.0, e.1) == (id, zcc)).map(|e| (e.2, e.3)));
        }
        v
    }

    /// Whether its creature lost all abilities after it gained this one (CR 613.7: in layer 6 the later
    /// effect wins). It became a Demon as it gained it, which dates it among the resolved effects.
    fn w4c_gaps1_lost_since(&self, e: &GainedDies) -> bool {
        let now = self.w4c_gaps1_losses(e.creature);
        let mut lost = now.iter().any(|x| !e.losses.contains(x));
        for c in self.type_changes(e.creature) {
            if c.turn == u32::MAX && c.subtypes == ["Demon"] {
                lost = now.iter().any(|x| !e.losses.contains(x)); // what came before doesn't count
            }
            lost |= c.lose_abilities;
        }
        lost
    }

    /// Trigger number `n` of the card the resolving `item` is an ability of: that text's, also if its
    /// source was a copy and has left (its own card doesn't have it).
    fn w4c_gaps1_sibling(&self, item: &StackItem, n: usize) -> Option<Ability> {
        let now = self.ability_of(item);
        let has = |d: &CardDef| d.triggers.iter().any(|t| t.ability.effects == now.effects);
        let here = self.def_of(item.source);
        let d = if has(here) {
            Some(here)
        } else {
            self.defs.iter().find(|&d| has(d))
        };
        d?.triggers.get(n).map(|t| t.ability.clone())
    }

    /// `n` -1/-1 counters were just put on `id`.
    pub(super) fn w4c_gaps1_minus_put(&mut self, id: ObjId, n: i32) {
        if !self.w4c_gaps1.on || n <= 0 || !self.types_of(id).creature {
            return;
        }
        let about = self.obj(id).controller;
        let before = self.triggered.len();
        for q in self.apnap().collect::<Vec<_>>() {
            self.fire(q, When::W4cGaps1(W4cGaps1When::MinusCountersPutOnCreature), None);
        }
        for t in &mut self.triggered[before..] {
            t.extra = Some(id);
            t.about = Some(about);
            t.amount = self.objects[id.0 as usize].zcc as i32;
        }
    }

    /// `id` became the target of `item`, which an opponent of its controller controls.
    pub(super) fn w4c_gaps1_targeted(&mut self, id: ObjId, item: &StackItem) {
        let before = self.triggered.len();
        self.fire_source(id, When::W4cGaps1(W4cGaps1When::Ward));
        for t in &mut self.triggered[before..] {
            t.extra = Some(item.source);
        }
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4c_gaps1_leaving(&mut self, id: ObjId) {
        let zcc = self.obj(id).zcc;
        if self.w4c_gaps1.dies.iter().any(|e| e.creature == id) {
            // An older object's entry goes too.
            let mut dies = std::mem::take(&mut self.w4c_gaps1.dies);
            dies.retain(|e| e.creature != id || (e.zcc == zcc && !self.w4c_gaps1_lost_since(e)));
            self.w4c_gaps1.dies = dies;
        }
        self.w4c_gaps1.left.retain(|e| e.0 != id);
        if !self.lost_abilities(id) {
            let when = When::W4cGaps1(W4cGaps1When::YouSacrificeCreatureOnceEachTurn);
            let own: Vec<_> = self
                .def_of(id)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == when)
                .map(|(n, t)| (id, zcc, n, t.ability.clone()))
                .collect();
            self.w4c_gaps1.left.extend(own);
        }
    }

    /// `p` sacrificed the creature `id`, which has left the battlefield.
    pub(super) fn w4c_gaps1_sacrificed_creature(&mut self, id: ObjId, p: PlayerId) {
        let before = self.triggered.len();
        let when = When::W4cGaps1(W4cGaps1When::YouSacrificeCreatureOnceEachTurn);
        self.fire(p, when, None);
        for t in self.triggered.split_off(before) {
            if let StackKind::Trigger(n) = t.kind {
                if self.first_trigger_this_turn(t.source, n) {
                    self.triggered.push(t);
                }
            }
        }
        // Its own, which look back (CR 603.10a): "once each turn" is for the permanent it was.
        let turn = self.turn;
        for (x, zcc, n, ability) in self.w4c_gaps1.left.clone() {
            let mark = (x, zcc, n, turn);
            if x == id && zcc + 1 == self.obj(id).zcc && !self.triggered_once_turn.contains(&mark) {
                self.triggered_once_turn.push(mark);
                self.w4c_gaps1_push_trigger(id, p, ability);
            }
        }
    }

    /// `item` was cast.
    pub(super) fn w4c_gaps1_cast(&mut self, item: &StackItem) {
        let (card, p, turn) = (item.source, item.controller, self.turn);
        // An Adventure or Omen is only what that half says (CR 716.3a).
        let t = self.w3ck_cast_types(card, item.mode);
        let d = self.def_of(card);
        let half =
            item.mode == Some(OMEN_MODE) && d.omen.is_some() && !d.zones.room && !d.subsystems.split_card;
        if t.instant || t.sorcery {
            let cost = match (&d.omen, item.mode) {
                (Some(o), Some(OMEN_MODE)) => o.cost,
                _ => d.cost,
            };
            let mv = cost.mana_value() + cost.x as u32 * item.x as u32;
            self.w4c_gaps1.casts.retain(|e| e.0 == turn);
            self.w4c_gaps1.casts.push((turn, p, mv));
        }
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) {
                continue;
            }
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::W4cGaps1(W4cGaps1When::YouCastSubtypeOrArtifact(s)) = w {
                    if t.artifact || (!half && self.has_subtype(card, s)) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(card),
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// The active player's attackers were declared.
    pub(super) fn w4c_gaps1_attackers_declared(&mut self) {
        let (p, turn) = (self.active, self.turn);
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let attackers = c.attackers.clone();
        let at_other: Vec<ObjId> = c.at_planeswalker.iter().map(|e| e.0).collect();
        let tokens: Vec<ObjId> = attackers.iter().copied().filter(|&a| self.is_token(a)).collect();
        if !tokens.is_empty() {
            self.w4c_gaps1.token_attack[p] = turn;
            for (card, zcc, q) in self.w4c_gaps1.playable.clone() {
                let o = self.obj_mut(card);
                if q == p && o.zone == Zone::Exile && o.zcc == zcc {
                    o.playable = Some((p, turn));
                    self.w4fc_allow(&[card], FreeLimit::ANY); // "that card": any half or face
                }
            }
            let hit: Vec<PlayerId> = tokens
                .iter()
                .filter(|a| !at_other.contains(a))
                .map(|&a| self.defending_player(a))
                .collect();
            for q in self.apnap().filter(|q| hit.contains(q)).collect::<Vec<_>>() {
                let before = self.triggered.len();
                self.fire(p, When::W4cGaps1(W4cGaps1When::TokensAttackAPlayer), None);
                for t in &mut self.triggered[before..] {
                    t.about = Some(q);
                }
            }
        }
        // Eminence: on the battlefield under your control, or yours in the command zone.
        let mut from: Vec<ObjId> = self.permanents(p).filter(|&x| !self.lost_abilities(x)).collect();
        let command = self.command.iter().copied();
        from.extend(command.filter(|&x| self.obj(x).owner == p && self.obj(x).zone == Zone::Command));
        for x in from {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::W4cGaps1(W4cGaps1When::EminenceAttackWith(s)) = w {
                    if attackers.iter().any(|&a| self.has_subtype(a, s)) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// The end step begins: this lane's delayed triggers (CR 603.7).
    pub(super) fn w4c_gaps1_end_step(&mut self) {
        for (source, ability, p, token, zcc) in std::mem::take(&mut self.w4c_gaps1.at_end) {
            self.w4c_gaps1_push_trigger(source, p, ability);
            if let Some(t) = self.triggered.last_mut() {
                (t.extra, t.amount) = (Some(token), zcc as i32);
            }
        }
    }

    /// Whether creatures `p` controls can't attack the planeswalker `w` this turn (Jace, Multiverse
    /// Architect; CR 508.1c).
    pub(super) fn w4c_gaps1_barred(&self, p: PlayerId, w: ObjId) -> bool {
        self.w4c_gaps1.on
            && self
                .w4c_gaps1
                .jaces
                .contains(&(self.turn, p, self.obj(w).controller))
            && self.has_subtype(w, "Jace")
    }

    pub(super) fn w4c_gaps1_condition(&self, c: W4cGaps1If, p: PlayerId, source: ObjId) -> bool {
        match c {
            W4cGaps1If::AnotherEnteredThisTurn(s) => {
                let k = WATCHED.iter().position(|w| *w == s);
                let k = k.expect("one of WATCHED");
                let o = self.obj(source);
                // The source itself, also once it has left (CR 400.7: a new object then).
                let me = if o.zone == Zone::Battlefield {
                    o.zcc
                } else {
                    o.zcc.wrapping_sub(1)
                };
                self.w4c_gaps1
                    .entered
                    .iter()
                    .any(|e| e.turn == self.turn && e.player == p && e.is[k] && (e.id, e.zcc) != (source, me))
            }
            W4cGaps1If::OpponentsTurn => self.active != p,
            W4cGaps1If::InCommandZoneOrOnBattlefield => {
                matches!(self.obj(source).zone, Zone::Command | Zone::Battlefield)
            }
        }
    }

    // ---- effects ----

    pub(super) fn w4c_gaps1_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cGaps1Effect) {
        let (src, p, turn) = (item.source, item.controller, self.turn);
        match e {
            W4cGaps1Effect::RevealTopCastOrPut => self.w4c_gaps1_reveal(item),
            W4cGaps1Effect::DrawIfStillOnTop => {
                let Some((c, zcc)) = self.w4c_gaps1.revealed.take() else {
                    return;
                };
                if self.players[p].library.last() == Some(&c) && self.obj(c).zcc == zcc {
                    self.draws_with_dredge(vec![(p, 1)], false);
                }
            }
            W4cGaps1Effect::AssimilateFromLibraryOf(slot) => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let mut rest = Vec::new();
                    let mut found = None;
                    while let Some(&c) = self.players[q].library.last() {
                        let creature = self.def_of(c).types.creature;
                        self.move_to(c, Zone::Exile);
                        if creature {
                            found = Some(c);
                            break;
                        }
                        rest.push(c);
                    }
                    if let Some(c) = found {
                        self.w4c_gaps1_assimilate(p, c);
                    }
                    rest.retain(|&c| self.obj(c).zone == Zone::Exile);
                    for &c in &rest {
                        self.move_to(c, Zone::Library);
                    }
                    self.put_among_rest(q, rest, false);
                }
            }
            W4cGaps1Effect::ExileTopPerOpponentAttacked => {
                let n = self.w3ca_count(W3cACount::OpponentsAttacked, &Game::w3ca_at(item, legal));
                if n > 0 {
                    let x = StackItem {
                        x: n.min(u8::MAX as i32) as u8,
                        ..item.clone()
                    };
                    let exile = W3cEEffect::ExileTop {
                        who: W3cEWho::Who(Who::You),
                        n: W3cEN::X,
                        play: Some(W3cEPlay::play(W3cEUntil::YourNextTurn)),
                        link: false,
                        face_down: false,
                    };
                    self.w3ce_effect(&x, legal, exile);
                }
            }
            W4cGaps1Effect::TokenOfGreatestSpellCast(def) => {
                let casts = self.w4c_gaps1.casts.iter();
                let mine = casts.filter(|e| e.0 == turn && e.1 == p).map(|e| e.2);
                let x = mine.max().unwrap_or(0);
                self.w4c_eachpick_sized_token(p, def, x as i32);
            }
            W4cGaps1Effect::CopySpellThatTargetsElseDraw => self.w4c_gaps1_copy_or_draw(item, legal),
            W4cGaps1Effect::ExileTopPlayableWhenTokensAttacked => {
                let Some(&c) = self.players[p].library.last() else {
                    return;
                };
                self.move_to(c, Zone::Exile);
                if self.obj(c).zone == Zone::Exile {
                    let zcc = self.obj(c).zcc;
                    self.w4c_gaps1.playable.push((c, zcc, p));
                    if self.w4c_gaps1.token_attack[p] == turn {
                        self.obj_mut(c).playable = Some((p, turn));
                        self.w4fc_allow(&[c], FreeLimit::ANY);
                    }
                }
            }
            W4cGaps1Effect::CreatedAtNextEndStep(n) => {
                let Some(ability) = self.w4c_gaps1_sibling(item, n) else {
                    return;
                };
                for t in self.last_created.clone() {
                    let zcc = self.obj(t).zcc;
                    self.w4c_gaps1.at_end.push((src, ability.clone(), p, t, zcc));
                }
            }
            W4cGaps1Effect::SacrificeUnlessPayEnergyManaValue => {
                let Some(t) = item.extra else { return };
                if self.obj(t).zone != Zone::Battlefield || self.obj(t).zcc as i32 != item.amount {
                    return;
                }
                let n = self.def_of(t).cost.mana_value();
                if self.players[p].energy >= n {
                    self.w4c_gaps1_question(src, p, W4cGaps1Ask::PayEnergy { n, token: t });
                } else {
                    self.sacrifice_chosen(p, &[t]);
                }
            }
            W4cGaps1Effect::DiscoverToughness => {
                let count = W3cACount::Extra(W3cAStat::Toughness);
                let x = self.w3ca_count(count, &Game::w3ca_at(item, legal));
                self.discover(p, x.max(0) as u32);
            }
            W4cGaps1Effect::BecomesDemonGainsDies { slot, trigger } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                self.add_type_change(
                    c,
                    TypeChange {
                        turn: u32::MAX,
                        subtypes: &["Demon"],
                        ..TypeChange::default()
                    },
                );
                if let Some(ability) = self.w4c_gaps1_sibling(item, trigger) {
                    let zcc = self.obj(c).zcc;
                    self.w4c_gaps1.dies.push(GainedDies {
                        creature: c,
                        zcc,
                        ability,
                        losses: self.w4c_gaps1_losses(c),
                    });
                }
            }
            W4cGaps1Effect::ReturnWithFinality {
                slot,
                power,
                toughness,
            } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(c).zone != Zone::Graveyard {
                    return;
                }
                self.w4c_gaps1.returning = Some((c, power, toughness));
                self.move_to_under(c, p);
                self.w4c_gaps1.returning = None;
                if self.obj(c).zone != Zone::Battlefield {
                    return;
                }
                let zcc = self.obj(c).zcc;
                self.until_eot.push(Modifier {
                    obj: c,
                    zcc,
                    power: 0,
                    toughness: 0,
                    keywords: Keywords::HASTE,
                    dies: None,
                });
            }
            W4cGaps1Effect::CouncilOfDominion => {
                self.w4c_gaps1.votes = (0, 0);
                self.w4c_gaps1_vote(src, p, Some(p));
            }
            W4cGaps1Effect::CouncilVoteFrom(q) => {
                let next = self.w4c_bugs11_after(p, q as PlayerId);
                self.w4c_gaps1_vote(src, p, next);
            }
            W4cGaps1Effect::CounterOnRingBearer => {
                if let Some(c) = self.ring_bearer(p) {
                    self.add_counters(c, 1);
                }
            }
            W4cGaps1Effect::ForgetCreated => self.last_created.clear(),
            W4cGaps1Effect::CreatedEnterAttacking => {
                for t in self.last_created.clone() {
                    self.w3cc_put_attacking(t, None);
                }
            }
            W4cGaps1Effect::ExileAndReturnArtifacts => self.w4c_gaps1_scrap_mastery(),
            W4cGaps1Effect::TakeEquipmentOntoToken { slot, def } => {
                let taken = Game::slot_object(item, legal, slot);
                if let Some(x) = taken {
                    self.lppd_give_control(x, p);
                }
                self.create_token(p, def);
                let mut made = self.last_created.clone();
                let Some(x) = taken else { return };
                made.retain(|&t| self.lpf_can_attach(x, t, p));
                match made[..] {
                    [] => {}
                    [t] => self.w4c_gaps1_attach(x, t),
                    _ => {
                        self.w4c_gaps1.made = made;
                        self.w4c_gaps1_question(src, p, W4cGaps1Ask::AttachTo(x));
                    }
                }
            }
            W4cGaps1Effect::DrawHandSizeThenDiscardDrawn => {
                let n = self.players[p].hand.len() as u32;
                self.w4c_gaps1.drawn_before = self.draws_this_turn[p];
                self.w4c_gaps1_queue(W4cGaps1Effect::DiscardDrawn);
                if n > 0 {
                    self.draws_with_dredge(vec![(p, n)], false);
                }
            }
            W4cGaps1Effect::DiscardDrawn => {
                let drawn = self.draws_this_turn[p].saturating_sub(self.w4c_gaps1.drawn_before);
                let n = (drawn as usize).min(self.players[p].hand.len());
                if n > 0 {
                    let who = Who::You;
                    let n = n.min(u8::MAX as usize) as u8;
                    self.run_effect(item, legal, Effect::Discard { who, n });
                }
            }
            W4cGaps1Effect::DrawIfYouControl { subtype, n } => {
                let have = self.permanents(p).filter(|&x| self.has_subtype(x, subtype));
                if have.count() >= n as usize {
                    self.draws_with_dredge(vec![(p, 1)], false);
                }
            }
            W4cGaps1Effect::DrawIfCoven => {
                let mut powers: Vec<i32> = self.creatures(p).map(|x| self.power(x)).collect();
                powers.sort_unstable();
                powers.dedup();
                if powers.len() >= 3 {
                    self.draws_with_dredge(vec![(p, 1)], false);
                }
            }
            W4cGaps1Effect::CounterOnEachOfThose => {
                let mut those: Vec<ObjId> = Vec::new();
                for h in self.w4cbatch_hits(item) {
                    let o = self.obj(h.creature);
                    if o.zone == Zone::Battlefield
                        && o.zcc == h.zcc
                        && !self.phased_out_now(h.creature)
                        && !those.contains(&h.creature)
                    {
                        those.push(h.creature);
                    }
                }
                for c in those {
                    self.add_counters(c, 1);
                }
            }
            W4cGaps1Effect::CounterUnlessBlight(n) => {
                let Some(against) = item.extra else { return };
                let theirs = self.items.iter().rev().find(|i| i.source == against);
                let Some(payer) = theirs.map(|i| i.controller) else {
                    return;
                };
                let ask = W4cGaps1Ask::Blight { n, against };
                if self.w4c_gaps1_legal(ask, payer).len() > 1 {
                    self.w4c_gaps1_question(src, payer, ask);
                } else {
                    self.counter_from(against);
                }
            }
            W4cGaps1Effect::DrawIfYoursElseLoseOne => {
                let Some(c) = item.extra else { return };
                let o = self.obj(c);
                let here = o.zone == Zone::Battlefield && o.zcc as i32 == item.amount;
                let Some(q) = (if here { Some(o.controller) } else { item.about }) else {
                    return;
                };
                if q == p {
                    self.draws_with_dredge(vec![(p, 1)], false);
                } else {
                    self.lose_life(q, 1);
                }
            }
            W4cGaps1Effect::ActiveMayPayOrCantAttackJaces => {
                let q = self.active;
                if q == p {
                    return;
                }
                if self.can_pay(q, &two(), None) {
                    self.w4c_gaps1_question(src, q, W4cGaps1Ask::PayTwo { jace: p as u8 });
                } else {
                    self.w4c_gaps1.jaces.push((turn, q, p));
                }
            }
            W4cGaps1Effect::HandCardToBottom => match self.players[p].hand[..] {
                [] => {}
                [c] => self.lppa_to_library_bottom(c),
                _ => self.w4c_gaps1_question(src, p, W4cGaps1Ask::ToBottom),
            },
            W4cGaps1Effect::RevealUntilCreatureOrPlaneswalker => {
                let mut rest = Vec::new();
                let mut found = None;
                for &c in self.players[p].library.iter().rev() {
                    let t = self.def_of(c).types;
                    if t.creature || t.planeswalker {
                        found = Some(c);
                        break;
                    }
                    rest.push(c);
                }
                if let Some(c) = found {
                    self.move_to_under(c, p);
                }
                self.put_among_rest(p, rest, false);
            }
        }
    }

    /// `p` assimilates the card `c`: onto the battlefield under their control with a +1/+1 counter;
    /// it's a Borg artifact creature and loses all other creature types.
    pub(super) fn w4c_gaps1_assimilate(&mut self, p: PlayerId, c: ObjId) {
        self.w4c_gaps1.on = true;
        self.w4c_gaps1.assimilating = Some(c);
        self.move_to_under(c, p);
        self.w4c_gaps1.assimilating = None;
    }

    /// `e` happens next, before the rest of what is resolving.
    fn w4c_gaps1_queue(&mut self, e: W4cGaps1Effect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW4cGaps1(e));
        }
    }

    fn w4c_gaps1_question(&mut self, source: ObjId, player: PlayerId, ask: W4cGaps1Ask) {
        let why = LpPbWhy::W4cGaps1Pick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    // ---- Commander Spock ----

    fn w4c_gaps1_reveal(&mut self, item: &StackItem) {
        let p = item.controller;
        let Some(&c) = self.players[p].library.last() else {
            return;
        };
        self.w4c_gaps1.revealed = Some((c, self.obj(c).zcc));
        if self.def_of(c).types.land {
            self.w4c_gaps1_queue(W4cGaps1Effect::DrawIfStillOnTop);
            self.w4c_gaps1_question(item.source, p, W4cGaps1Ask::PutLand);
            return;
        }
        let mut names: Vec<&str> = self
            .permanents(p)
            .filter(|&x| self.types_of(x).land)
            .map(|x| self.def_of(x).name.as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let most = names.len() as u32;
        // The window opens once this is done; the rest of the ability follows it
        // (`w4c_gaps1_window_closed`).
        self.w4c_gaps1.window = Some((item.clone(), most));
        self.w4fc_allow(&[c], FreeLimit::new(most, W3cECards::Any)); // a half or its back face too
        self.obj_mut(c).cast_free = true;
        self.free_casts = vec![c];
        self.free_caster = p;
        self.free_casts_one = true;
        self.free_casts_from_library = true;
    }

    /// Drops the casts Commander Spock's window doesn't allow: a greater mana value, an X other than
    /// 0 (CR 107.3b), or another alternative cost.
    pub(super) fn w4c_gaps1_filter(&self, v: &mut Vec<Action>) {
        let Some((_, most)) = self.w4c_gaps1.window else {
            return;
        };
        let Some((c, _)) = self.w4c_gaps1.revealed else {
            return;
        };
        let d = self.def_of(c);
        v.retain(|a| {
            let cost = match a {
                Action::CastX(_, 1..) | Action::CastAlternative(_) => return false,
                Action::CastOmen(_) => d.omen.as_ref().map_or(d.cost, |o| o.cost),
                Action::CastModal(_, 1) if self.casts_back_face(c) => {
                    d.back.as_ref().map_or(d.cost, |b| b.cost) // CR 712.8c
                }
                _ => d.subsystems.left_cost.unwrap_or(d.cost), // a split card's left half
            };
            cost.mana_value() <= most
        });
    }

    /// Its window closes: a card not cast stays where it is, and the ability goes on. True if it did.
    pub(super) fn w4c_gaps1_window_closed(&mut self) -> bool {
        let Some((item, _)) = self.w4c_gaps1.window.take() else {
            return false;
        };
        let on_top = |c| self.players[item.controller].library.last() == Some(&c);
        if !self.w4c_gaps1.revealed.is_some_and(|(c, _)| on_top(c)) {
            self.w4c_gaps1.revealed = None;
            return false; // cast
        }
        self.resolving = Some(Resolving {
            item,
            legal: Vec::new(),
            remaining: VecDeque::from([Effect::LaneW4cGaps1(W4cGaps1Effect::DrawIfStillOnTop)]),
            acts: true,
        });
        self.continue_resolving();
        true
    }

    /// Whether its window is open: a card not cast isn't put on the bottom.
    pub(super) fn w4c_gaps1_window(&self) -> bool {
        self.w4c_gaps1.window.is_some()
    }

    // ---- the longer effects ----

    fn w4c_gaps1_copy_or_draw(&mut self, item: &StackItem, legal: &[bool]) {
        let p = item.controller;
        let spell = item.extra.and_then(|c| {
            let here = self
                .items
                .iter()
                .rev()
                .find(|i| i.kind == StackKind::Spell && i.source == c);
            let cast = self.cast_snapshots.iter().rev().find(|i| i.source == c);
            here.or(cast).cloned()
        });
        let targets = spell.as_ref().is_some_and(|s| {
            s.targets.iter().any(|t| match *t {
                Chosen::Player(_) => true,
                Chosen::Object(x, zcc) => self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc,
            })
        });
        let Some(spell) = spell.filter(|_| targets) else {
            self.draws_with_dredge(vec![(p, 1)], false);
            return;
        };
        if self.items.iter().any(|i| i.source == spell.source) {
            let copy = W3cCEffect::CopySpell {
                of: W3cSpell::Extra,
                n: W3cTimes::N(1),
                rider: None,
                gains: None,
            };
            self.run_effect(item, legal, Effect::LaneW3cC(copy));
        } else {
            // It has left the stack: copied as it was cast (CR 707.10, 608.2h).
            let source = spell.source;
            self.pending_copies.push(StackItem {
                kind: StackKind::SpellCopy,
                controller: p,
                source_zcc: None,
                ..spell
            });
            self.copied_or_cast_instant_sorcery(p, source);
        }
    }

    /// Asks `q` and then the players after them for their votes; after the last, what they decided.
    fn w4c_gaps1_vote(&mut self, src: ObjId, p: PlayerId, mut q: Option<PlayerId>) {
        while let Some(r) = q {
            if !self.has_left(r) {
                self.w4c_gaps1_queue(W4cGaps1Effect::CouncilVoteFrom(r as u8));
                self.w4c_gaps1_question(src, r, W4cGaps1Ask::Vote);
                return;
            }
            q = self.w4c_bugs11_after(p, r);
        }
        let (dominion, guidance) = self.w4c_gaps1.votes;
        if dominion > guidance {
            self.w4c_gaps1_queue(W4cGaps1Effect::CounterOnRingBearer);
            self.ring_tempts(p);
        } else {
            self.draws_with_dredge(vec![(p, 1)], false);
        }
    }

    /// Scrap Mastery: each player exiles all artifact cards from their graveyard, then sacrifices all
    /// artifacts they control, then puts the cards exiled this way onto the battlefield.
    fn w4c_gaps1_scrap_mastery(&mut self) {
        let players: Vec<PlayerId> = self.apnap().collect();
        let mut exiled: Vec<(PlayerId, ObjId)> = Vec::new();
        for &q in &players {
            for c in self.players[q].graveyard.clone() {
                if self.def_of(c).types.artifact {
                    self.move_to(c, Zone::Exile);
                    if self.obj(c).zone == Zone::Exile {
                        exiled.push((q, c));
                    }
                }
            }
        }
        let mut doomed: Vec<(PlayerId, ObjId)> = Vec::new();
        for &q in &players {
            let theirs = self.permanents(q);
            doomed.extend(
                theirs
                    .filter(|&x| self.types_of(x).artifact && !self.cant_be_sacrificed(x))
                    .map(|x| (q, x)),
            );
        }
        self.w4cmass_leave(doomed.iter().map(|e| e.1).collect(), Zone::Graveyard);
        for (q, x) in doomed {
            self.sacrificed(x, q);
        }
        exiled.retain(|&(_, c)| self.obj(c).zone == Zone::Exile);
        self.w4cmass_enter_each(exiled.into_iter().map(|(q, c)| (c, q)).collect(), false);
    }

    fn w4c_gaps1_attach(&mut self, x: ObjId, to: ObjId) {
        let zcc = self.obj(to).zcc;
        self.obj_mut(x).attached_to = Some((to, zcc));
    }

    // ---- questions ----

    pub(super) fn w4c_gaps1_legal(&self, ask: W4cGaps1Ask, q: PlayerId) -> Vec<Action> {
        match ask {
            W4cGaps1Ask::PutLand
            | W4cGaps1Ask::Vote
            | W4cGaps1Ask::PayEnergy { .. }
            | W4cGaps1Ask::PayTwo { .. } => vec![Action::Yes, Action::No],
            W4cGaps1Ask::Blight { .. } => {
                let mut v: Vec<Action> = self
                    .creatures(q)
                    .filter(|&c| !self.cant_pay_minus_counters_on(c))
                    .map(Action::Pick)
                    .collect();
                v.push(Action::No);
                v
            }
            W4cGaps1Ask::ToBottom => self.players[q].hand.iter().copied().map(Action::Pick).collect(),
            W4cGaps1Ask::AttachTo(_) => self.w4c_gaps1.made.iter().copied().map(Action::Pick).collect(),
        }
    }

    pub(super) fn w4c_gaps1_answer(&mut self, ask: W4cGaps1Ask, q: PlayerId, a: Action) {
        let yes = a == Action::Yes;
        match ask {
            W4cGaps1Ask::PutLand => {
                if let (true, Some((c, _))) = (yes, self.w4c_gaps1.revealed) {
                    self.move_to_under(c, q);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).tapped = true;
                    }
                }
            }
            W4cGaps1Ask::Vote => {
                let v = &mut self.w4c_gaps1.votes;
                *(if yes { &mut v.0 } else { &mut v.1 }) += 1;
            }
            W4cGaps1Ask::Blight { n, against } => {
                if let Action::Pick(c) = a {
                    let n = self.minus_counters_for(c, self.vorinclex_scale(q, n as i32));
                    self.obj_mut(c).counters -= n;
                    self.w4c_gaps1_minus_put(c, n);
                } else {
                    self.counter_from(against);
                }
            }
            W4cGaps1Ask::PayEnergy { n, token } => {
                if yes {
                    self.players[q].energy -= n;
                } else {
                    self.sacrifice_chosen(q, &[token]);
                }
            }
            W4cGaps1Ask::PayTwo { jace } => {
                if yes {
                    self.pay_mana(q, &two(), None);
                } else {
                    let turn = self.turn;
                    self.w4c_gaps1.jaces.retain(|e| e.0 == turn);
                    self.w4c_gaps1.jaces.push((turn, q, jace as PlayerId));
                }
            }
            W4cGaps1Ask::ToBottom => {
                if let Action::Pick(c) = a {
                    self.lppa_to_library_bottom(c);
                }
            }
            W4cGaps1Ask::AttachTo(x) => {
                self.w4c_gaps1.made.clear();
                if let Action::Pick(t) = a {
                    self.w4c_gaps1_attach(x, t);
                }
            }
        }
    }

    /// Hidden cards an open effect refers to: they keep their identity in `determinize`.
    pub(super) fn w4c_gaps1_pinned(&self) -> impl Iterator<Item = ObjId> + '_ {
        self.w4c_gaps1.revealed.iter().map(|e| e.0)
    }

    /// The artifact cards of `p`'s graveyard that can be exiled to pay for ability `a` of `id`, each
    /// with X its mana value (Osgir, the Reconstructor).
    pub(super) fn w4c_gaps1_exile_costs(&self, p: PlayerId, id: ObjId, a: &Activated) -> Vec<(ObjId, u8)> {
        let cards = self.players[p].graveyard.iter().copied();
        cards
            .filter(|&c| self.def_of(c).types.artifact)
            .filter_map(|c| {
                let x = u8::try_from(self.def_of(c).cost.mana_value()).ok()?;
                let mut cost = a.mana;
                cost.x = 0;
                cost.generic = cost.generic.saturating_add(x);
                self.can_pay_for(p, &cost, a.tap.then_some(id), PayFor::Ability(id))
                    .then_some((c, x))
            })
            .collect()
    }
}

fn two() -> ManaCost {
    ManaCost {
        generic: 2,
        ..ManaCost::default()
    }
}
