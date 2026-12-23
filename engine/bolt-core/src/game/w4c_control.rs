//! Push 4 core, lane control: changing control, and what a stolen permanent then becomes or may
//! not do.
//!
//! - Control effects (CR 108.4, 613.1b, layer 2): [`W4cControlEffect::Gain`], who gains control of
//!   what and until when. Each is kept, in timestamp order, in [`W4cControlState::entries`]: a
//!   permanent's controller is the newest effect's player, else who controlled it before the oldest
//!   one (CR 613.7). An effect that ends never restarts, and one that ends under a newer one changes
//!   nothing. The older engine lists (`Game::control_until_eot` and the others) are read as part of
//!   the same order: what is in them when a lane effect starts is older, what comes later is newer.
//!   Every change goes through `Game::lppd_give_control` (summoning sickness, CR 302.6; removal
//!   from combat, CR 506.4). The owner never changes.
//! - What it does to them: [`W4cControlEffect::Each`] with a [`W4cControlDo`].
//! - "If they do": [`W4cControlEffect::IfGained`]. "You may have that player gain control. If you
//!   don't, convert it.": [`W4cControlEffect::OfferSource`], asked as [`W4cControlAsk`].
//! - Triggers: "when you lose control of it" ([`W4cControlEffect::WhenLost`]), "whenever an opponent
//!   gains control of a permanent from you" (`When::W4cControlOpponentGainsFromYou`), and delayed
//!   ones at a step ([`W4cControlEffect::At`]; CR 603.7).
//! - Converting: living metal (CR 702.161), More Than Meets the Eye (CR 702.162),
//!   [`W4cControlEffect::Convert`] (CR 701.28).
//!
//! Everything is behind [`W4cControlState::on`], set only by a card def with one of these pieces
//! ([`W4cControlExt`]), so a game without these cards runs exactly as before.

use super::*;

/// A card's pieces from this lane (`ManaExt::w4c_control`). Every card of the lane has at least one
/// set: it's what turns the lane on in a game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cControlExt {
    /// It has one of this lane's effects, triggers or conditions.
    pub effects: bool,
    /// An Aura's "You control enchanted permanent." (Confiscate)
    pub controls_attached: bool,
    /// An Aura that can enchant any permanent, enchantments and battles too (CR 303.4d).
    pub enchants_permanent: bool,
    /// "This permanent can't be sacrificed."
    pub cant_be_sacrificed: bool,
    /// What it's attached to can't be sacrificed (Assault Suit).
    pub attached_cant_be_sacrificed: bool,
    /// Living metal (CR 702.161a): a creature too during its controller's turn.
    pub living_metal: bool,
    /// More Than Meets the Eye (CR 702.162a), on the front face: its cost to cast it converted.
    pub converted_cast: Option<ManaCost>,
    /// Its mana ability's delayed trigger at the beginning of the next end step: the number of the
    /// `When::Never` trigger (Rainbow Vale).
    pub tapped_for_mana_then: Option<usize>,
    /// The combat damage creatures of this type deal to players is remembered for the turn
    /// ([`W4cControlCheck::ControllerHitByPirates`]).
    pub counts_hits_by: Option<&'static str>,
    /// "You may choose not to untap [this] during your untap step." (Rubinia Soulsinger)
    pub may_stay_tapped: bool,
}

/// What an effect is about. Only permanents still on the battlefield as the same object (CR 400.7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlWhat {
    /// The target in this slot, if still legal.
    Slot(u8),
    /// Every target still legal.
    AllSlots,
    Source,
    /// What the source is attached to, or was as it left the battlefield (CR 608.2h).
    Attached,
    /// The object a delayed trigger is about ([`W4cControlEffect::At`], [`W4cControlEffect::WhenLost`]).
    Extra,
}

/// Who gains control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlTo {
    You,
    /// "That player" at the beginning of a player's step.
    ActivePlayer,
    /// The player the trigger's combat damage was dealt to.
    DamagedPlayer,
    /// "An opponent", not a target: you choose on resolution.
    AnOpponent,
    /// The target player in this slot.
    PlayerInSlot(u8),
}

/// How long control lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlUntil {
    Forever,
    EndOfTurn,
    EndOfYourNextTurn,
    /// Until end of turn; until the end of your next turn if you control a permanent of this type
    /// with greater mana value than it (Evil's Thrall).
    EndOfYourNextTurnIfGreater(&'static str),
    /// "For as long as [the source] remains on the battlefield." Nothing happens if it's gone.
    WhileSourceOnBattlefield,
    /// "For as long as you control [the source]."
    WhileYouControlSource,
    /// "For as long as you control [the source] and [it] remains tapped."
    WhileYouControlSourceTapped,
    EndOfCombat,
}

/// What happens to each of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlDo {
    Untap,
    Tap,
    /// Until end of turn.
    Gains(Keywords),
    /// These creature types in addition to its other types until end of turn.
    AlsoTypes(&'static [&'static str]),
    CantBeSacrificedThisTurn,
    /// Until the end of your next turn.
    CantBeSacrificedUntilEndOfYourNextTurn,
    /// "It doesn't untap during its controller's untap step for as long as you control [the source]."
    HeldWhileYouControlSource,
    /// +power/+toughness until end of turn.
    Pump(i32, i32),
    /// Until your next turn (CR 701.15a).
    Goad,
    /// For as long as the player who controls it now does (Vislor Turlough).
    GoadWhileTheyControl,
    PlusCounters(i32),
    /// The same, put there by "that player" at the beginning of a player's step (CR 122.6): what
    /// changes how many looks at who puts them.
    PlusCountersByActivePlayer(i32),
    /// It loses all abilities, and it can't attack or block, for as long as the source remains on
    /// the battlefield (Opportunistic Dragon).
    SuppressWhileSource,
    /// The same, for as long as the source remains tapped (Immovable Rod).
    SuppressWhileSourceTapped,
    /// Attached to the creature in this slot, if it can be.
    AttachToSlot(u8),
    /// Unattached, if it's attached to a creature you control.
    UnattachFromYours,
    /// You sacrifice it if you control it, and gain life equal to its toughness if you do.
    SacrificeGainToughness,
}

/// When a delayed trigger triggers: the beginning of that step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlAt {
    NextCombatThisTurn,
    EndOfThisCombat,
    NextEndStep,
}

/// This lane's effects ([`Effect::LaneW4cControl`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlEffect {
    Gain {
        what: W4cControlWhat,
        to: W4cControlTo,
        until: W4cControlUntil,
    },
    /// "If you (they) do, ...": the rest happens only if the last `Gain` did something.
    IfGained,
    /// The same, and the source converts otherwise (Slicer).
    IfGainedElseConvert,
    /// "You may have that player gain control of [the source]. If you don't, convert it."
    OfferSource,
    Each(W4cControlWhat, W4cControlDo),
    /// "Each player gains control of all creatures they own."
    OwnersRegainCreatures,
    /// "Each player gains control of all nontoken permanents they own."
    OwnersRegainNontokens,
    /// "Choose a player or planeswalker [the active player] is attacking. [The source] is attacking
    /// that player or planeswalker." (Tahngarth, First Mate)
    SourceJoinsAttack,
    /// "When you lose control of it, ...": the source's trigger number `trigger`, with it as
    /// [`W4cControlWhat::Extra`].
    WhenLost {
        what: W4cControlWhat,
        trigger: usize,
        this_turn: bool,
    },
    /// "At the beginning of ..., ...": the source's trigger number `trigger`, once, with it as
    /// [`W4cControlWhat::Extra`].
    At {
        when: W4cControlAt,
        what: W4cControlWhat,
        trigger: usize,
    },
    /// The source converts if this face is still up: an ability that triggered from a face doesn't
    /// convert it once it has converted since (CR 701.28f).
    Convert {
        from_back: bool,
    },
    /// "Exile this, then return it to the battlefield transformed under your control."
    ExileReturnTransformedYours,
    /// Return the card that died (`extra`, a ghostform trigger) under your control with this many
    /// +1/+1 counters on it.
    ReturnDiedWithCounters(i32),
    /// A +1/+1 counter on each token just created for each permanent you own that your opponents
    /// control (Iroh, Tea Master).
    CountersOnCreatedPerOwnedAway,
    /// "Each opponent sacrifices a nontoken permanent of their choice."
    EachOpponentSacrificesNontoken,
    /// The next of those players chooses; after the last, all are sacrificed (CR 101.4).
    NextSacrificesNontoken,
    /// "You may exile a card from your hand. If you do, ..." (the rest).
    MayExileFromHand,
}

/// This lane's conditions (`Condition::W4cControl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlIf {
    /// You control this many permanents you don't own.
    YouControlNotOwned(u8),
    CastNoncreatureThisTurn,
    SourceTapped,
}

/// This lane's target restrictions (`LpPdCheck::W4cControl`). Small ones only: every `Filter` holds
/// one, so a payload here makes all effects and card definitions bigger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlCheck {
    HumanOrArtifact,
    /// A player other than the source's owner, in `Game::slot_ok` (Crown of Doom).
    NotSourcesOwner,
    /// Controlled by a player who was dealt combat damage by this many Pirates this turn (Admiral
    /// Beckett Brass, whose [`W4cControlExt::counts_hits_by`] is "Pirate").
    ControllerHitByPirates(u8),
    /// Nonattacking (Domineering Will).
    NotAttacking,
}

/// This lane's questions (`LpPbWhy::W4cControlPick`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlAsk {
    /// Slicer, Hired Muscle: `Yes`, that player gains control of the source; `No`, it converts.
    HandOverOrConvert,
    /// The Wrath of Khan III: `Pick`, the nontoken permanent of theirs this opponent sacrifices.
    SacrificeNontoken,
    /// The Wrath of Khan II: `Pick`, the card exiled from hand; `No`, none (and no card drawn).
    ExileFromHand,
    /// Rubinia Soulsinger, as your untap step begins: `Yes`, the source untaps; `No`, it stays tapped.
    UntapSource,
    /// Tahngarth, First Mate: what the source is attacking: `ChoosePlayer`, that player; `Pick`,
    /// that planeswalker.
    JoinAttackOn,
}

/// When a control effect ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cControlEnds {
    Never,
    /// In the cleanup step (CR 514.2).
    EndOfTurn,
    /// In the cleanup step of this player's first turn after this one.
    EndOfTurnOf(PlayerId, u32),
    /// Once this object isn't on the battlefield.
    OnBattlefield(ObjId, u32),
    /// Once this player doesn't control this object.
    Controls(ObjId, u32, PlayerId),
    /// The same, or once it's untapped.
    ControlsTapped(ObjId, u32, PlayerId),
    /// At end of combat (CR 511.2).
    EndOfCombat,
    /// Once this Aura isn't attached to it; its player is the Aura's controller.
    Attached(ObjId, u32),
    /// Once it has no shield counter (Shield Broker).
    Shielded,
}

/// One control effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cControlEntry {
    pub x: ObjId,
    pub zcc: u32,
    pub to: PlayerId,
    pub ends: W4cControlEnds,
    /// Made by another part of the engine just now; it may be about to say it's temporary.
    pub outside: bool,
}

/// "When you lose control of it."
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cControlLost {
    pub x: ObjId,
    pub zcc: u32,
    pub p: PlayerId,
    pub source: ObjId,
    pub trigger: usize,
    pub this_turn: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cControlState {
    /// Whether any object of this game has been a card of this lane. Never cleared.
    pub on: bool,
    /// Every control effect of a permanent this lane has touched, oldest first.
    pub entries: Vec<W4cControlEntry>,
    /// (permanent, its zcc, who controls it without those effects).
    pub base: Vec<(ObjId, u32, PlayerId)>,
    /// The lane is changing control itself.
    applying: bool,
    /// Whether the last `Gain` did something.
    gained: bool,
    /// (permanent, its zcc, the turn it can't be sacrificed).
    pub kept: Vec<(ObjId, u32, u32)>,
    /// (permanent, its zcc, a player, a turn): it can't be sacrificed until the end of that player's
    /// first turn after that one.
    pub kept_until: Vec<(ObjId, u32, PlayerId, u32)>,
    /// (permanent, its zcc, the source, its zcc, its controller): it doesn't untap in its
    /// controller's untap step.
    pub held: Vec<(ObjId, u32, ObjId, u32, PlayerId)>,
    /// This untap step's answers to `UntapSource`: (permanent, it stays tapped).
    pub untap_answers: Vec<(ObjId, bool)>,
    /// (creature, its zcc, who has to control it, who goaded it).
    pub goaded_while: Vec<(ObjId, u32, PlayerId, PlayerId)>,
    /// (permanent, its zcc, the source, its zcc): no abilities, can't attack or block.
    /// The last one: only while the source is tapped.
    pub suppressed: Vec<(ObjId, u32, ObjId, u32, bool)>,
    pub lost: Vec<W4cControlLost>,
    /// Delayed triggers: when, the turn it has to be (if any), and the entry.
    pub delayed: Vec<(W4cControlAt, Option<u32>, StackItem)>,
    /// (a source that looks at what it's attached to, its zcc, that, its zcc), as last seen.
    pub attached: Vec<(ObjId, u32, ObjId, u32)>,
    /// `When::W4cControlOpponentGainsFromYou` is in this game.
    gains_watched: bool,
    /// Who controlled what (permanent, its zcc, player) as last looked.
    seen: Vec<(ObjId, u32, PlayerId)>,
    /// The types of [`W4cControlExt::counts_hits_by`] in this game.
    hit_types: Vec<&'static str>,
    /// `NextSacrificesNontoken`: who has still to choose, and what was chosen (player, permanent).
    choosing: Vec<PlayerId>,
    chosen: Vec<(PlayerId, ObjId)>,
    /// (type, creature, its zcc, the player it dealt combat damage, the turn).
    pub hits: Vec<(&'static str, ObjId, u32, PlayerId, u32)>,
}

impl Game {
    pub(super) fn w4c_control_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let e = &f.mana_ext.w4c_control;
            if **e == W4cControlExt::default() {
                continue;
            }
            self.w4cl.on = true;
            self.w4cl.gains_watched |= f
                .triggers
                .iter()
                .any(|t| t.when == When::W4cControlOpponentGainsFromYou);
            if let Some(s) = e.counts_hits_by {
                if !self.w4cl.hit_types.contains(&s) {
                    self.w4cl.hit_types.push(s);
                }
            }
        }
    }

    /// Whether `x` is on the battlefield as the object with `zcc` (phased out or not).
    fn w4c_control_here(&self, x: ObjId, zcc: u32) -> bool {
        self.obj(x).zone == Zone::Battlefield && self.obj(x).zcc == zcc
    }

    /// The step every control change outside [`Game::lppd_give_control`] goes through (the older
    /// effects that set `controller` themselves, and their ends), just before it: if `q` isn't the
    /// permanent's controller already, it's removed from combat (CR 506.4). For every game, not only
    /// those with a card of this lane; outside combat it does nothing. The same removal as
    /// `lppd_give_control`'s: what one does about creatures it blocked (CR 509.1h), so must the other.
    pub(super) fn w4c_control_out_of_combat(&mut self, x: ObjId, q: PlayerId) {
        if self.obj(x).controller == q {
            return;
        }
        if let Some(c) = self.combat.as_mut() {
            c.attackers.retain(|&a| a != x);
            c.w4bugs_removed(x); // what it blocked stays blocked (CR 509.1h)
            c.w4sb_not_attacked(x); // what attacks it attacks nothing (CR 506.4c)
            c.blocks.retain(|b| b.0 != x && b.1 != x);
            c.at_planeswalker.retain(|e| e.0 != x);
            c.attacked.retain(|e| e.0 != x);
            c.unblocked_damage.retain(|&a| a != x);
        }
    }

    // ---- control effects ----

    /// The player `x`'s recorded effects give it to: the newest's, else who had it before them.
    fn w4c_control_top(&self, x: ObjId) -> Option<PlayerId> {
        let zcc = self.obj(x).zcc;
        let newest = self.w4cl.entries.iter().rfind(|e| e.x == x && e.zcc == zcc);
        let base = self.w4cl.base.iter().find(|b| b.0 == x && b.1 == zcc);
        newest.map(|e| e.to).or(base.map(|b| b.2))
    }

    /// The older engine lists' effects on `x`: who had it before, who it gives it to (where the
    /// list says) and when it ends.
    fn w4c_control_outside(&self, x: ObjId) -> Vec<(PlayerId, Option<PlayerId>, W4cControlEnds)> {
        use W4cControlEnds as E;
        let zcc = self.obj(x).zcc;
        let mine = |a: ObjId, z: u32| a == x && z == zcc;
        let mut v = Vec::new();
        for &(a, z, src, sz, p, before) in &self.lppa.control_while_on_battlefield {
            if mine(a, z) {
                v.push((before, Some(p), E::OnBattlefield(src, sz)));
            }
        }
        for &(a, z, p, before) in &self.control_while_shielded {
            if mine(a, z) {
                v.push((before, Some(p), E::Shielded));
            }
        }
        for &(a, z, src, sz, p, before) in &self.control_while {
            if mine(a, z) {
                let aura = self.obj(src).zcc == sz && self.def_of(src).controls_enchanted;
                let ends = if aura {
                    E::Attached(src, sz)
                } else {
                    E::Controls(src, sz, p)
                };
                v.push((before, Some(p), ends));
            }
        }
        for &(a, z, before, p, turn) in &self.control_until_your_next_turn {
            if mine(a, z) {
                v.push((before, Some(p), E::EndOfTurnOf(p, turn)));
            }
        }
        for &(a, z, before) in &self.control_until_eot {
            if mine(a, z) {
                v.push((before, None, E::EndOfTurn));
            }
        }
        v
    }

    /// Takes the older lists' effects on `x` into the record, as older than what comes next.
    fn w4c_control_take_in(&mut self, x: ObjId) {
        let left = self.w4c_control_outside(x);
        if left.is_empty() {
            return;
        }
        let zcc = self.obj(x).zcc;
        // Each gives it to who the next one had it from: back from its controller now.
        let mut cur = self.obj(x).controller;
        let mut chain = Vec::new();
        let listed: Vec<W4cControlListed> = left
            .iter()
            .enumerate()
            .map(|(i, &(before, to, ends))| {
                let list = match ends {
                    W4cControlEnds::OnBattlefield(..) => 0,
                    W4cControlEnds::Shielded => 1,
                    W4cControlEnds::Attached(..) | W4cControlEnds::Controls(..) => 2,
                    W4cControlEnds::EndOfTurnOf(..) => 3,
                    _ => 4,
                };
                (list, i, before, to)
            })
            .collect();
        for i in W4cControlState::order(&listed, cur, self.obj(x).owner) {
            let (before, to, ends) = left[i];
            chain.push(W4cControlEntry {
                x,
                zcc,
                to: to.unwrap_or(cur),
                ends,
                outside: false,
            });
            cur = before;
        }
        if !self.w4cl.base.iter().any(|b| b.0 == x && b.1 == zcc) {
            self.w4cl.base.push((x, zcc, cur));
        }
        self.w4cl.entries.extend(chain.into_iter().rev());
        self.control_until_eot.retain(|e| e.0 != x);
        self.control_while.retain(|e| e.0 != x);
        self.control_until_your_next_turn.retain(|e| e.0 != x);
        self.control_while_shielded.retain(|e| e.0 != x);
        self.lppa.control_while_on_battlefield.retain(|e| e.0 != x);
    }

    /// Makes `x`'s controller what the record says, after it changed from giving it to `was`. A newer
    /// effect of the older lists stays in force: only who it falls back to changes.
    fn w4c_control_resync(&mut self, x: ObjId, was: PlayerId) {
        let Some(top) = self.w4c_control_top(x) else {
            return;
        };
        let zcc = self.obj(x).zcc;
        if self.w4c_control_outside(x).is_empty() {
            if self.obj(x).controller != top {
                self.w4c_control_sweep();
                self.w4cl.applying = true;
                self.lppd_give_control(x, top);
                self.w4cl.applying = false;
                self.w4c_control_sweep();
            }
        } else if was != top {
            let hit = |a: ObjId, z: u32, before: PlayerId| a == x && z == zcc && before == was;
            let slot = self
                .lppa
                .control_while_on_battlefield
                .iter_mut()
                .filter(|e| hit(e.0, e.1, e.5))
                .map(|e| &mut e.5)
                .chain(
                    self.control_while_shielded
                        .iter_mut()
                        .filter(|e| hit(e.0, e.1, e.3))
                        .map(|e| &mut e.3),
                )
                .chain(
                    self.control_while
                        .iter_mut()
                        .filter(|e| hit(e.0, e.1, e.5))
                        .map(|e| &mut e.5),
                )
                .chain(
                    self.control_until_your_next_turn
                        .iter_mut()
                        .filter(|e| hit(e.0, e.1, e.2))
                        .map(|e| &mut e.2),
                )
                .chain(
                    self.control_until_eot
                        .iter_mut()
                        .filter(|e| hit(e.0, e.1, e.2))
                        .map(|e| &mut e.2),
                )
                .next();
            if let Some(before) = slot {
                *before = top;
            }
        }
        if !self.w4cl.entries.iter().any(|e| e.x == x && e.zcc == zcc) {
            self.w4cl.base.retain(|b| b.0 != x);
        }
    }

    /// `to` gains control of `x`: the newest effect, even if they control it already. False if
    /// nothing happens: it isn't there, or `to` has left the game.
    fn w4c_control_gain(&mut self, x: ObjId, to: PlayerId, ends: W4cControlEnds) -> bool {
        if self.obj(x).zone != Zone::Battlefield || self.phased_out_now(x) || self.has_left(to) {
            return false;
        }
        self.w4c_control_take_in(x);
        let (zcc, now) = (self.obj(x).zcc, self.obj(x).controller);
        if !self.w4cl.base.iter().any(|b| b.0 == x && b.1 == zcc) {
            self.w4cl.base.push((x, zcc, now));
        }
        let was = self.w4c_control_top(x).unwrap_or(now);
        if ends == W4cControlEnds::Never {
            // The same effect again: only the newest can matter.
            self.w4cl
                .entries
                .retain(|e| !(e.x == x && e.to == to && e.ends == ends));
        }
        self.w4cl.entries.push(W4cControlEntry {
            x,
            zcc,
            to,
            ends,
            outside: false,
        });
        self.w4c_control_resync(x, was);
        true
    }

    /// Hook of `Game::lppd_give_control`: another part of the engine is about to give `x` to `q`.
    pub(super) fn w4c_control_given(&mut self, x: ObjId, q: PlayerId) {
        if self.w4cl.applying {
            return;
        }
        self.w4c_control_sweep(); // who had it until now
        let zcc = self.obj(x).zcc;
        if !self.w4cl.entries.iter().any(|e| e.x == x && e.zcc == zcc) {
            return;
        }
        self.w4c_control_take_in(x);
        self.w4cl.entries.push(W4cControlEntry {
            x,
            zcc,
            to: q,
            ends: W4cControlEnds::Never,
            outside: true,
        });
    }

    /// Ends the effects `ended` picks and puts each permanent where it now belongs.
    fn w4c_control_end(&mut self, ended: impl Fn(&Game, &W4cControlEntry) -> bool) -> bool {
        let gone: Vec<bool> = self.w4cl.entries.iter().map(|e| ended(self, e)).collect();
        if !gone.contains(&true) {
            return false;
        }
        let mut touched: Vec<(ObjId, PlayerId)> = Vec::new();
        for (e, _) in self.w4cl.entries.iter().zip(&gone).filter(|g| *g.1) {
            if !touched.iter().any(|t| t.0 == e.x) {
                let was = self.w4c_control_top(e.x).unwrap_or(e.to);
                touched.push((e.x, was));
            }
        }
        let mut i = 0;
        self.w4cl.entries.retain(|_| {
            i += 1;
            !gone[i - 1]
        });
        for (x, was) in touched {
            self.w4c_control_resync(x, was);
        }
        true
    }

    /// Whether `e`'s "for as long as" is over (CR 611.2b; a source that phased out can't be seen,
    /// CR 702.26f).
    fn w4c_control_over(&self, e: &W4cControlEntry) -> bool {
        let there = |s: ObjId, z: u32| self.w4c_control_here(s, z) && !self.phased_out_now(s);
        match e.ends {
            W4cControlEnds::Never
            | W4cControlEnds::EndOfTurn
            | W4cControlEnds::EndOfCombat
            | W4cControlEnds::EndOfTurnOf(..) => false,
            W4cControlEnds::ControlsTapped(s, z, p) => {
                !there(s, z) || self.obj(s).controller != p || !self.obj(s).tapped
            }
            W4cControlEnds::OnBattlefield(s, z) => !there(s, z),
            W4cControlEnds::Controls(s, z, p) => !there(s, z) || self.obj(s).controller != p,
            W4cControlEnds::Attached(a, z) => {
                !there(a, z)
                    || self.obj(a).attached_to != Some((e.x, e.zcc))
                    || self.obj(a).controller != e.to
            }
            W4cControlEnds::Shielded => self.obj(e.x).shield_counters == 0,
        }
    }

    /// Hook of `Game::aura_control`: whether the Aura `a`'s control of `x` is in the record already
    /// (then a newer effect may have it).
    pub(super) fn w4c_control_aura_counted(&self, a: ObjId, x: ObjId) -> bool {
        let ends = W4cControlEnds::Attached(a, self.obj(a).zcc);
        let (zcc, p) = (self.obj(x).zcc, self.obj(a).controller);
        self.w4cl
            .entries
            .iter()
            .any(|e| e.x == x && e.zcc == zcc && e.ends == ends && e.to == p)
    }

    /// Hook of `Game::aura_control`, for every game: whether the Aura `a`'s control of `x` for its
    /// controller is in the older list already. If somebody else has `x` even so, a newer effect
    /// gives it to them (CR 613.7).
    pub(super) fn w4c_control_aura_listed(&self, a: ObjId, x: ObjId) -> bool {
        let entry = (x, self.obj(x).zcc, a, self.obj(a).zcc, self.obj(a).controller);
        self.control_while
            .iter()
            .any(|e| (e.0, e.1, e.2, e.3, e.4) == entry)
    }

    /// Hook of `Game::state_based_actions`, for every game, after `aura_control`: an Aura with "you
    /// control enchanted ..." that's another player's now (Steal Enchantment, or its end) takes what
    /// it's on along at once, with nobody else having it in between.
    pub(super) fn w4c_control_auras_follow(&mut self) {
        for _ in 0..8 {
            self.w4c_control_lasting_ends();
            if self.control_while.is_empty() {
                return;
            }
            // Control of such an Aura that's over: it goes back first.
            let back = self.control_while.iter().position(|&(x, zcc, src, sz, p, _)| {
                self.def_of(x).controls_enchanted
                    && self.w4c_control_here(x, zcc)
                    && !(self.w4c_control_here(src, sz) && self.obj(src).controller == p)
            });
            if let Some(i) = back {
                let (x, _, _, _, _, before) = self.control_while.remove(i);
                let turn = self.turn;
                let o = self.obj_mut(x);
                o.controller = before;
                o.since_turn = turn;
            }
            let moved = self.control_while.iter().any(|&(x, zcc, src, sz, p, _)| {
                self.w4c_control_here(x, zcc)
                    && self.w4c_control_here(src, sz)
                    && self.obj(src).controller != p
                    && self.obj(src).attached_to == Some((x, zcc))
                    && self.def_of(src).controls_enchanted
                    && !self.lost_abilities(src)
                    && !self.w4c_control_aura_listed(src, x)
            });
            if moved {
                self.aura_control();
            } else if back.is_none() {
                return;
            }
        }
    }

    /// Hook at the head of the state-based actions loop: what depends on the board now.
    pub(super) fn w4c_control_watch(&mut self) {
        let here: Vec<bool> = self
            .w4cl
            .entries
            .iter()
            .map(|e| self.w4c_control_here(e.x, e.zcc))
            .collect();
        let mut i = 0;
        self.w4cl.entries.retain(|_| {
            i += 1;
            here[i - 1]
        });
        let based = std::mem::take(&mut self.w4cl.base);
        self.w4cl.base = based
            .into_iter()
            .filter(|b| self.w4c_control_here(b.0, b.1))
            .collect();
        self.w4c_control_outside_changes();
        // An Aura that changed controller: the same effect (its timestamp is the Aura's, CR 613.7),
        // for its new controller.
        for i in 0..self.w4cl.entries.len() {
            let e = self.w4cl.entries[i];
            if let W4cControlEnds::Attached(a, z) = e.ends {
                let now = self.obj(a).controller;
                if self.w4c_control_here(a, z)
                    && self.obj(a).attached_to == Some((e.x, e.zcc))
                    && now != e.to
                    && !self.has_left(now)
                {
                    let was = self.w4c_control_top(e.x).unwrap_or(e.to);
                    self.w4cl.entries[i].to = now;
                    self.w4c_control_resync(e.x, was);
                }
            }
        }
        // One ending can end another (control of the source itself).
        while self.w4c_control_end(Game::w4c_control_over) {}
        // "You control enchanted permanent."
        for a in self.battlefield.clone() {
            if !self.def_of(a).mana_ext.w4c_control.controls_attached {
                continue;
            }
            let (p, az) = (self.obj(a).controller, self.obj(a).zcc);
            if let Some((x, z)) = self.obj(a).attached_to {
                let new = self.w4c_control_here(x, z) && !self.phased_out_now(x);
                if new && !self.w4c_control_aura_counted(a, x) {
                    self.w4c_control_gain(x, p, W4cControlEnds::Attached(a, az));
                }
            }
        }
        for a in self.battlefield.clone() {
            if *self.def_of(a).mana_ext.w4c_control == W4cControlExt::default() {
                continue;
            }
            let az = self.obj(a).zcc;
            self.w4cl.attached.retain(|e| e.0 != a);
            if let Some((x, z)) = self.obj(a).attached_to {
                self.w4cl.attached.push((a, az, x, z));
            }
        }
        let held = std::mem::take(&mut self.w4cl.held);
        self.w4cl.held = held.into_iter().filter(|h| self.w4c_control_holds(h)).collect();
        self.w4c_control_suppressed_watch();
        self.w4c_control_sweep();
    }

    /// Control changes other parts of the engine made since the last look, for permanents with a
    /// record: a temporary one is in its own list; a permanent one goes in the record.
    fn w4c_control_outside_changes(&mut self) {
        let mut xs: Vec<ObjId> = self.w4cl.entries.iter().map(|e| e.x).collect();
        xs.sort_unstable_by_key(|x| x.0);
        xs.dedup();
        for x in xs {
            let zcc = self.obj(x).zcc;
            let temporary = !self.w4c_control_outside(x).is_empty();
            if let Some(i) = self.w4cl.entries.iter().rposition(|e| e.x == x && e.zcc == zcc) {
                if self.w4cl.entries[i].outside {
                    if temporary {
                        self.w4cl.entries.remove(i);
                    } else {
                        self.w4cl.entries[i].outside = false;
                    }
                }
            }
            let now = self.obj(x).controller;
            if !temporary && self.w4c_control_top(x) != Some(now) {
                self.w4cl.entries.push(W4cControlEntry {
                    x,
                    zcc,
                    to: now,
                    ends: W4cControlEnds::Never,
                    outside: false,
                });
            }
        }
    }

    /// Hook of `Game::finish_cleanup`: "until end of turn" ends (CR 514.2).
    pub(super) fn w4c_control_turn_ends(&mut self) {
        let (active, turn) = (self.active, self.turn);
        self.w4c_control_outside_changes();
        self.w4c_control_end(|_, e| match e.ends {
            W4cControlEnds::EndOfTurn | W4cControlEnds::EndOfCombat => true,
            W4cControlEnds::EndOfTurnOf(p, t) => p == active && turn > t,
            _ => false,
        });
        self.w4c_control_sweep();
        self.w4cl.lost.retain(|l| !l.this_turn);
        self.w4cl.kept_until.retain(|k| !(k.2 == active && turn > k.3));
    }

    /// Hook of `Game::remove_left_players` (CR 800.4a): effects giving a player who left control of
    /// something end, so the newest of the others applies; with none, its owner has it.
    pub(super) fn w4c_control_players_left(&mut self, who: &[PlayerId]) {
        for i in 0..self.w4cl.base.len() {
            let (x, _, p) = self.w4cl.base[i];
            if who.contains(&p) {
                self.w4cl.base[i].2 = self.obj(x).owner;
            }
        }
        // An Aura somebody else owns stays: its effect isn't one that gave them control for good, it
        // follows the Aura's controller, at its own place among the others (CR 613.7).
        let stays = |g: &Game, e: &W4cControlEntry| match e.ends {
            W4cControlEnds::Attached(a, _) => !who.contains(&g.obj(a).owner),
            _ => false,
        };
        self.w4c_control_end(|g, e| who.contains(&e.to) && !stays(g, e));
        for i in 0..self.w4cl.entries.len() {
            let e = self.w4cl.entries[i];
            let W4cControlEnds::Attached(a, _) = e.ends else {
                continue;
            };
            if !who.contains(&e.to) {
                continue;
            }
            // Who has the Aura now: as the record says (it's up to date), else its owner.
            let now = self.obj(a).controller;
            let to = if who.contains(&now) {
                self.obj(a).owner
            } else {
                now
            };
            let was = self.w4c_control_top(e.x).unwrap_or(e.to);
            self.w4cl.entries[i].to = to;
            self.w4c_control_resync(e.x, was);
        }
        self.w4cl.lost.retain(|l| !who.contains(&l.p));
        self.w4cl.delayed.retain(|d| !who.contains(&d.2.controller));
    }

    /// The older lists' effects on `x`, by list, each list oldest first.
    fn w4c_control_lists(&self, x: ObjId) -> Vec<W4cControlListed> {
        let here = (x, self.obj(x).zcc);
        let mut v: Vec<W4cControlListed> = Vec::new();
        for (i, e) in self.lppa.control_while_on_battlefield.iter().enumerate() {
            if (e.0, e.1) == here {
                v.push((0, i, e.5, Some(e.4)));
            }
        }
        for (i, e) in self.control_while_shielded.iter().enumerate() {
            if (e.0, e.1) == here {
                v.push((1, i, e.3, Some(e.2)));
            }
        }
        for (i, e) in self.control_while.iter().enumerate() {
            if (e.0, e.1) == here {
                v.push((2, i, e.5, Some(e.4)));
            }
        }
        for (i, e) in self.control_until_your_next_turn.iter().enumerate() {
            if (e.0, e.1) == here {
                v.push((3, i, e.2, Some(e.3)));
            }
        }
        for (i, e) in self.control_until_eot.iter().enumerate() {
            if (e.0, e.1) == here {
                v.push((4, i, e.2, None));
            }
        }
        v
    }

    /// The effects `left` on `x`, oldest first, as (list, place in it, who it gives it to), and who
    /// has it without them.
    fn w4c_control_chain(
        &self,
        x: ObjId,
        left: &[W4cControlListed],
    ) -> (Vec<(u8, usize, PlayerId)>, PlayerId) {
        let o = self.obj(x);
        let mut cur = o.controller;
        let mut chain = Vec::new();
        for i in W4cControlState::order(left, cur, o.owner) {
            let (list, at, before, to) = left[i];
            chain.push((list, at, to.unwrap_or(cur)));
            cur = before;
        }
        chain.reverse();
        (chain, cur)
    }

    /// Who the effect at place `at` of `list` falls back to.
    fn w4c_control_list_before(&mut self, list: u8, at: usize, q: PlayerId) {
        match list {
            0 => self.lppa.control_while_on_battlefield[at].5 = q,
            1 => self.control_while_shielded[at].3 = q,
            2 => self.control_while[at].5 = q,
            3 => self.control_until_your_next_turn[at].2 = q,
            _ => self.control_until_eot[at].2 = q,
        }
    }

    /// Takes these (list, place in it) out of the older lists.
    fn w4c_control_unlist(&mut self, mut over: Vec<(u8, usize)>) {
        over.sort_unstable();
        for (list, at) in over.into_iter().rev() {
            match list {
                0 => {
                    self.lppa.control_while_on_battlefield.remove(at);
                }
                1 => {
                    self.control_while_shielded.remove(at);
                }
                2 => {
                    self.control_while.remove(at);
                }
                3 => {
                    self.control_until_your_next_turn.remove(at);
                }
                _ => {
                    self.control_until_eot.remove(at);
                }
            }
        }
    }

    /// Hook of `Game::finish_cleanup`, for every game, before the older lists' effects that end now
    /// hand anything back. Of two or more on one permanent, each ending one hands it to whoever the
    /// effects that stay give it to, the newest first (CR 613.7), else to who had it before them all;
    /// if that's its controller already, it hands back nothing. One alone is left as it is.
    pub(super) fn w4c_control_cleanup_order(&mut self) {
        let (active, turn) = (self.active, self.turn);
        let ends = |e: &(ObjId, u32, PlayerId, PlayerId, u32)| e.3 == active && turn > e.4;
        let longer = self.control_until_your_next_turn.iter().filter(|e| ends(e));
        let mut xs: Vec<ObjId> = longer.map(|e| e.0).collect();
        xs.extend(self.control_until_eot.iter().map(|e| e.0));
        xs.sort_unstable_by_key(|x| x.0);
        xs.dedup();
        for x in xs {
            let left = self.w4c_control_lists(x);
            if left.len() < 2 || self.obj(x).zone != Zone::Battlefield {
                continue;
            }
            let (chain, mut under) = self.w4c_control_chain(x, &left);
            let mut ending: Vec<(u8, usize)> = Vec::new();
            for (list, at, to) in chain {
                if list == 4 || (list == 3 && ends(&self.control_until_your_next_turn[at])) {
                    ending.push((list, at));
                } else {
                    self.w4c_control_list_before(list, at, under);
                    under = to;
                }
            }
            if under == self.obj(x).controller {
                self.w4c_control_unlist(ending);
            } else {
                for (list, at) in ending {
                    self.w4c_control_list_before(list, at, under);
                }
            }
        }
    }

    /// Hook of `Game::state_based_actions`, for every game, before the older lists' lasting effects
    /// that are over hand anything back: where another temporary effect is on the same permanent, the
    /// one that's over is just taken out, and the permanent is whoever's the others say (CR 613.7).
    /// One alone is left as it is.
    pub(super) fn w4c_control_lasting_ends(&mut self) {
        let mut over: Vec<(u8, usize)> = Vec::new();
        let mut xs: Vec<ObjId> = Vec::new();
        for (i, &(x, zcc, ..)) in self.control_while_shielded.iter().enumerate() {
            if self.w4c_control_here(x, zcc) && self.obj(x).shield_counters == 0 {
                over.push((1, i));
                xs.push(x);
            }
        }
        for (i, &(x, zcc, src, sz, p, _)) in self.control_while.iter().enumerate() {
            let on = self.w4c_control_here(src, sz) && self.obj(src).controller == p;
            if self.w4c_control_here(x, zcc) && !on {
                over.push((2, i));
                xs.push(x);
            }
        }
        for (i, &(x, zcc, src, sz, ..)) in self.lppa.control_while_on_battlefield.iter().enumerate() {
            if self.w4c_control_here(x, zcc) && !self.w4c_control_here(src, sz) {
                over.push((0, i));
                xs.push(x);
            }
        }
        if xs.is_empty() {
            return;
        }
        xs.sort_unstable_by_key(|x| x.0);
        xs.dedup();
        let mut out: Vec<(u8, usize)> = Vec::new();
        for x in xs {
            let left = self.w4c_control_lists(x);
            if left.len() < 2 {
                continue;
            }
            let (chain, mut under) = self.w4c_control_chain(x, &left);
            for (list, at, to) in chain {
                if over.contains(&(list, at)) {
                    out.push((list, at));
                } else {
                    self.w4c_control_list_before(list, at, under);
                    under = to;
                }
            }
            if self.obj(x).controller != under {
                self.w4c_control_out_of_combat(x, under); // CR 506.4
                let turn = self.turn;
                let o = self.obj_mut(x);
                o.controller = under;
                o.since_turn = turn; // CR 302.6
            }
        }
        self.w4c_control_unlist(out); // last: the places above are from before
    }

    /// Hook of `Game::remove_left_players`, for every game, not only those with a card of this lane:
    /// in the older lists of temporary control effects, those giving a player who left control end,
    /// and the others fall back to whoever has it without them (CR 800.4a, 800.4b), its owner at
    /// last. Phased-out permanents too. (Control taken for good by an older effect isn't in any
    /// list: only who had it just before each of the others is known.)
    pub(super) fn w4c_control_lists_left(&mut self, who: &[PlayerId]) {
        let gone = |q: PlayerId| who.contains(&q);
        let phased = self.phased_out.iter().map(|e| e.0);
        for x in self.battlefield.iter().copied().chain(phased).collect::<Vec<_>>() {
            let (owner, now) = (self.obj(x).owner, self.obj(x).controller);
            if gone(owner) {
                continue; // it leaves too
            }
            let left = self.w4c_control_lists(x);
            let touched = |e: &W4cControlListed| gone(e.2) || e.3.is_some_and(gone);
            if left.is_empty() || !(gone(now) || left.iter().any(touched)) {
                continue;
            }
            let (chain, cur) = self.w4c_control_chain(x, &left);
            let mut under = if gone(cur) { owner } else { cur };
            let mut over: Vec<(u8, usize)> = Vec::new();
            for (list, at, to) in chain {
                if gone(to) {
                    over.push((list, at));
                    continue;
                }
                self.w4c_control_list_before(list, at, under);
                under = to;
            }
            self.w4c_control_unlist(over);
            if gone(now) {
                self.w4c_control_out_of_combat(x, under); // CR 506.4
                let turn = self.turn;
                let o = self.obj_mut(x);
                o.controller = under;
                o.since_turn = turn; // CR 302.6
            }
        }
    }

    /// Hook of `Game::remove_left_players`, for every game: phased-out permanents a leaving player
    /// controlled but doesn't own are their owners' now (CR 800.4a; phasing out changes nobody's
    /// control, CR 702.26d).
    pub(super) fn w4c_control_phased_left(&mut self, who: &[PlayerId]) {
        for (x, _) in self.phased_out.clone() {
            let (now, owner) = (self.obj(x).controller, self.obj(x).owner);
            if who.contains(&now) && !who.contains(&owner) {
                let turn = self.turn;
                let o = self.obj_mut(x);
                o.controller = owner;
                o.since_turn = turn; // CR 302.6
            }
        }
    }

    /// Hook of `Game::mpmc_passed_left_seats`, for every game: the turn of `q`, who left, would have
    /// begun, so what phased out under their control phases in during the next untap step (CR
    /// 702.26n): `to`'s, whose turn it is instead.
    pub(super) fn w4c_control_phased_passed(&mut self, q: PlayerId, to: PlayerId) {
        for e in self.phased_out.iter_mut().filter(|e| e.1 == q) {
            e.1 = to;
        }
    }

    // ---- what follows from who controls what ----

    /// Looks at who controls what now: "when you lose control of it", "goaded for as long as they
    /// control it", and "whenever an opponent gains control of a permanent from you", which looks
    /// back at who controlled its source (CR 603.10a).
    fn w4c_control_sweep(&mut self) {
        let mut fired: Vec<StackItem> = Vec::new();
        for l in std::mem::take(&mut self.w4cl.lost) {
            if self.w4c_control_here(l.x, l.zcc) && self.obj(l.x).controller == l.p {
                self.w4cl.lost.push(l);
            } else {
                fired.push(StackItem {
                    kind: StackKind::Trigger(l.trigger),
                    extra: Some(l.x),
                    amount: l.zcc as i32,
                    ..Game::casting(l.source, l.p)
                });
            }
        }
        for g in std::mem::take(&mut self.w4cl.goaded_while) {
            let (x, zcc, holder, by) = g;
            if self.w4c_control_here(x, zcc) && self.obj(x).controller == holder {
                self.w4cl.goaded_while.push(g);
            } else if let Some(i) = self.goaded.iter().position(|&e| e == (x, zcc, u32::MAX, by)) {
                self.goaded.remove(i);
            }
        }
        if self.w4cl.gains_watched {
            let now: Vec<(ObjId, u32, PlayerId)> = self
                .battlefield
                .iter()
                .map(|&x| (x, self.obj(x).zcc, self.obj(x).controller))
                .collect();
            let before = std::mem::replace(&mut self.w4cl.seen, now);
            for &(x, zcc, from) in &before {
                if !self.w4c_control_here(x, zcc) || self.obj(x).controller == from || self.has_left(from) {
                    continue;
                }
                for &(s, sz, p) in &before {
                    if p != from || !self.w4c_control_here(s, sz) || self.lost_abilities(s) {
                        continue;
                    }
                    for (n, t) in self.def_of(s).triggers.iter().enumerate() {
                        if t.when == When::W4cControlOpponentGainsFromYou {
                            fired.push(StackItem {
                                kind: StackKind::Trigger(n),
                                ..Game::casting(s, p)
                            });
                        }
                    }
                }
            }
        }
        self.triggered.extend(fired);
    }

    /// Ends "loses all abilities and can't attack or block" with its source.
    fn w4c_control_suppressed_watch(&mut self) {
        for e in std::mem::take(&mut self.w4cl.suppressed) {
            let (x, zcc, src, sz, tapped) = e;
            if !self.w4c_control_here(x, zcc) {
                continue;
            }
            let on = !tapped || self.obj(src).tapped;
            if on && self.w4c_control_here(src, sz) && !self.phased_out_now(src) {
                self.w4cl.suppressed.push(e);
                continue;
            }
            let mine = W4cControlState::suppression(zcc);
            let changes = &mut self.obj_mut(x).type_changes;
            if let Some(i) = changes.iter().position(|c| *c == mine) {
                changes.remove(i);
            }
        }
    }

    /// Hook of `Game::enchanted_doesnt_untap`: it stays tapped in its controller's untap step.
    pub(super) fn w4c_control_held(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.controller == self.active
            && (self
                .w4cl
                .held
                .iter()
                .any(|h| h.0 == id && h.1 == o.zcc && self.w4c_control_holds(h))
                || self.w4cl.untap_answers.contains(&(id, true)))
    }

    /// "For as long as you control [the source]."
    fn w4c_control_holds(&self, h: &(ObjId, u32, ObjId, u32, PlayerId)) -> bool {
        let &(x, zcc, src, sz, p) = h;
        self.w4c_control_here(x, zcc)
            && self.w4c_control_here(src, sz)
            && !self.phased_out_now(src)
            && self.obj(src).controller == p
    }

    /// Hook at the top of `Game::enter`: as the untap step begins, the active player says which of
    /// their tapped "you may choose not to untap" permanents untap (CR 502.3). True if asking: the
    /// step begins again with the answer.
    pub(super) fn w4c_control_untap_asks(&mut self) -> bool {
        let a = self.active;
        if self.no_active_player() || self.skip_next_untap[a] || self.lppa_skip_untap() {
            return false;
        }
        // Those phasing in this step untap in it too (CR 502.1).
        let back = self.phased_out.iter().filter(|e| e.1 == a).map(|e| e.0);
        let next = self.permanents(a).chain(back).find(|&x| {
            let o = self.obj(x);
            self.def_of(x).mana_ext.w4c_control.may_stay_tapped
                && o.tapped
                && !o.skip_untap
                && !self.lost_abilities(x)
                && !self.w4cl.untap_answers.iter().any(|u| u.0 == x)
        });
        if let Some(x) = next {
            self.step = Step::Untap;
            self.w4c_control_ask(a, x, W4cControlAsk::UntapSource);
        }
        next.is_some()
    }

    /// Hook of `Game::decide`: the answer, which isn't part of anything resolving.
    pub(super) fn w4c_control_untap_answer(&mut self, x: ObjId, a: Action) {
        self.w4cl.untap_answers.push((x, a == Action::No));
        self.enter(Step::Untap);
    }

    /// Hook of `Game::slot_ok`: the target restriction that depends on the source.
    pub(super) fn w4c_control_slot_ok(&self, item: &StackItem, f: &Filter, t: Target) -> bool {
        f.lp_pd_check != crate::effect::LpPdCheck::W4cControl(W4cControlCheck::NotSourcesOwner)
            || t != Target::Player(self.obj(item.source).owner)
    }

    /// Hook of the declaration of attackers, once they're declared: "whenever an opponent attacks
    /// with one or more creatures"; and which object each "a creature attacks you" is about.
    pub(super) fn w4c_control_attacks_declared(&mut self, before: usize) {
        for i in before..self.triggered.len() {
            let t = &self.triggered[i];
            let StackKind::Trigger(n) = t.kind else { continue };
            let d = self.def_of(t.source);
            let mine = d.mana_ext.w4c_control.effects
                && d.triggers
                    .get(n)
                    .is_some_and(|t| t.when == When::LpNCreatureAttacksYou);
            if let (true, Some(x)) = (mine, t.extra) {
                self.triggered[i].amount = self.obj(x).zcc as i32;
            }
        }
        if self.combat.as_ref().is_some_and(|c| !c.attackers.is_empty()) {
            for q in self.opponents(self.active) {
                self.fire(q, When::W4cControlOpponentAttacks, None);
            }
        }
    }

    /// Hook at the top of `Game::enter`, `next` being the step that begins: as the combat phase ends,
    /// so does control "until end of combat" (CR 511.2: not as the end of combat step begins).
    pub(super) fn w4c_control_combat_left(&mut self, next: Step) {
        let combat = |s: Step| {
            matches!(
                s,
                Step::BeginCombat
                    | Step::DeclareAttackers
                    | Step::DeclareBlockers
                    | Step::FirstStrikeDamage
                    | Step::CombatDamage
                    | Step::EndCombat
            )
        };
        // From the last step to another combat phase's first, too.
        if !combat(self.step) || (self.step != Step::EndCombat && combat(next)) {
            return;
        }
        self.w4c_control_outside_changes();
        self.w4c_control_end(|_, e| e.ends == W4cControlEnds::EndOfCombat);
        self.w4c_control_sweep();
    }

    /// What the active player's creatures are attacking: players, then planeswalkers.
    fn w4c_control_attacked(&self) -> Vec<Action> {
        let Some(c) = self.combat.as_ref() else {
            return Vec::new();
        };
        let mut players: Vec<PlayerId> = Vec::new();
        let mut walkers: Vec<ObjId> = Vec::new();
        for &a in &c.attackers {
            if let Some(&(_, w)) = c.at_planeswalker.iter().find(|e| e.0 == a) {
                let there = self.obj(w).zone == Zone::Battlefield
                    && self.types_of(w).planeswalker
                    && !c.not_attacked.contains(&w);
                if there && !walkers.contains(&w) {
                    walkers.push(w);
                }
            } else {
                let q = self.defending_player(a);
                if !players.contains(&q) {
                    players.push(q);
                }
            }
        }
        let players = players.into_iter().map(Action::ChoosePlayer);
        players.chain(walkers.into_iter().map(Action::Pick)).collect()
    }

    /// `x` is attacking what `goal` says (CR 508.4).
    fn w4c_control_joins(&mut self, x: ObjId, goal: Action) {
        let (q, walker) = match goal {
            Action::ChoosePlayer(q) => (q, None),
            Action::Pick(w) => (self.obj(w).controller, Some(w)),
            _ => return,
        };
        if self.obj(x).zone != Zone::Battlefield
            || !self.types_of(x).creature
            || self.obj(x).controller != self.active
        {
            return;
        }
        let multi = self.multi_combat_now();
        if let Some(c) = self.combat.as_mut() {
            if c.attackers.contains(&x) {
                return;
            }
            c.attackers.push(x);
            if multi {
                c.attacked.push((x, q));
            }
            if let Some(w) = walker {
                c.at_planeswalker.push((x, w));
            }
        }
    }

    /// Hook of `attack_candidates` and `can_block`: it can't attack or block.
    pub(super) fn w4c_control_cant_fight(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w4cl.suppressed.iter().any(|e| e.0 == id && e.1 == zcc)
    }

    /// Hook of `Game::unsacrificeable`.
    pub(super) fn w4c_control_unsacrificeable(&self, id: ObjId) -> bool {
        let zcc = self.obj(id).zcc;
        self.w4cl.kept.contains(&(id, zcc, self.turn))
            || self.w4cl.kept_until.iter().any(|k| k.0 == id && k.1 == zcc)
            || (self.def_of(id).mana_ext.w4c_control.cant_be_sacrificed && !self.lost_abilities(id))
            || self.battlefield.iter().any(|&a| {
                self.obj(a).attached_to == Some((id, zcc))
                    && self.def_of(a).mana_ext.w4c_control.attached_cant_be_sacrificed
                    && !self.lost_abilities(a)
            })
    }

    /// Hook of `Game::types_of`: living metal (CR 702.161a). A type-changing effect (layer 4), so
    /// losing abilities (layer 6) doesn't stop it (CR 613.6).
    pub(super) fn w4c_control_living_metal(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.def_of(id).mana_ext.w4c_control.living_metal
            && o.zone == Zone::Battlefield
            && self.active == o.controller
    }

    /// Hook of `Game::combat_damage`: who was hit by what this step.
    pub(super) fn w4c_control_combat_damage(&mut self, events_before: usize) {
        let turn = self.turn;
        self.w4cl.hits.retain(|h| h.4 == turn);
        let mut new = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage {
                source,
                target: Target::Player(q),
                amount,
            } = *e
            {
                for &s in self.w4cl.hit_types.iter().filter(|_| amount > 0) {
                    if self.types_of(source).creature && self.has_subtype(source, s) {
                        new.push((s, source, self.obj(source).zcc, q, turn));
                    }
                }
            }
        }
        for h in new {
            if !self.w4cl.hits.contains(&h) {
                self.w4cl.hits.push(h);
            }
        }
        self.w4c_control_hit_triggers(events_before);
    }

    /// "Whenever one or more [subtype]s you control deal combat damage to a player": once for each
    /// player damaged this step (CR 603.2c), about them.
    fn w4c_control_hit_triggers(&mut self, events_before: usize) {
        let mut hits: Vec<(ObjId, PlayerId)> = Vec::new();
        for e in &self.events[events_before..] {
            if let Event::Damage {
                source,
                target: Target::Player(q),
                amount,
            } = *e
            {
                if amount > 0 {
                    hits.push((source, q));
                }
            }
        }
        let mut fired: Vec<StackItem> = Vec::new();
        for &x in self.battlefield.iter().filter(|&&x| !self.lost_abilities(x)) {
            let p = self.obj(x).controller;
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                let When::W4cControlYourSubtypeHitsPlayer(sub) = t.when else {
                    continue;
                };
                for q in self.seats() {
                    let hit = |&(s, at): &(ObjId, PlayerId)| {
                        at == q && self.obj(s).controller == p && self.has_subtype(s, sub)
                    };
                    if hits.iter().any(hit) {
                        fired.push(StackItem {
                            kind: StackKind::Trigger(n),
                            about: Some(q),
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
        self.triggered.extend(fired);
    }

    /// `LpPdCheck::W4cControl`.
    pub(super) fn w4c_control_target_ok(&self, check: W4cControlCheck, x: ObjId) -> bool {
        match check {
            W4cControlCheck::NotSourcesOwner => true, // `w4c_control_slot_ok`
            W4cControlCheck::NotAttacking => !self.combat.as_ref().is_some_and(|k| k.attackers.contains(&x)),
            W4cControlCheck::HumanOrArtifact => self.types_of(x).artifact || self.has_subtype(x, "Human"),
            W4cControlCheck::ControllerHitByPirates(n) => {
                let q = self.obj(x).controller;
                let hits = self.w4cl.hits.iter();
                hits.filter(|h| h.0 == "Pirate" && h.3 == q && h.4 == self.turn)
                    .count()
                    >= n as usize
            }
        }
    }

    /// `Condition::W4cControl`.
    pub(super) fn w4c_control_if(&self, c: W4cControlIf, p: PlayerId, src: ObjId) -> bool {
        match c {
            W4cControlIf::YouControlNotOwned(n) => {
                self.permanents(p).filter(|&x| self.obj(x).owner != p).count() >= n as usize
            }
            W4cControlIf::CastNoncreatureThisTurn => {
                let (turn, n) = self.noncreature_casts[p];
                turn == self.turn && n > 0
            }
            W4cControlIf::SourceTapped => self.obj(src).zone == Zone::Battlefield && self.obj(src).tapped,
        }
    }

    // ---- delayed triggers ----

    /// Hook of the untap step, for every game, before anything in it: whether the active player skips
    /// it (Stasis, Savor the Moment). Then nothing of it happens: nothing phases in (CR 702.26m) or
    /// untaps, whoever's, and what waits for a player's next untap step goes on waiting (CR 614.10a).
    /// Only what the engine does here because the turn began is done.
    pub(super) fn w4c_control_untap_step_skipped(&mut self) -> bool {
        let a = self.active;
        if !self.skip_next_untap[a] && (self.lppa.watch.is_empty() || !self.lppa_skip_untap()) {
            return false;
        }
        self.skip_next_untap[a] = false;
        self.lppa.combat_damage_draws.retain(|e| e.4 != a); // Tamiyo: "until your next turn"
        self.players[a].lands_played = 0;
        true
    }

    /// Hook of `Game::enter`: this step's delayed triggers, once each.
    pub(super) fn w4c_control_step(&mut self, step: Step) {
        let turn = self.turn;
        if step != Step::Untap {
            self.w4cl.untap_answers.clear();
        }
        for d in std::mem::take(&mut self.w4cl.delayed) {
            let at = match d.0 {
                W4cControlAt::NextCombatThisTurn => Step::BeginCombat,
                W4cControlAt::EndOfThisCombat => Step::EndCombat,
                W4cControlAt::NextEndStep => Step::End,
            };
            if d.1.is_some_and(|t| t != turn) {
                continue;
            }
            if at == step {
                self.triggered.push(d.2);
            } else {
                self.w4cl.delayed.push(d);
            }
        }
    }

    /// Hook of the two ways a permanent is tapped for mana: `p` did, for `id`'s mana ability.
    pub(super) fn w4c_control_tapped_for_mana(&mut self, p: PlayerId, id: ObjId) {
        if let Some(n) = self.def_of(id).mana_ext.w4c_control.tapped_for_mana_then {
            if self.lost_abilities(id) {
                return; // tapped for mana it was given
            }
            let item = StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(self.obj(id).zcc),
                ..Game::casting(id, p)
            };
            self.w4cl.delayed.push((W4cControlAt::NextEndStep, None, item));
        }
    }

    // ---- More Than Meets the Eye ----

    /// `c`'s cost cast converted, on its front face.
    fn w4c_control_convert_cost(&self, c: ObjId) -> Option<ManaCost> {
        self.defs[self.obj(c).def].mana_ext.w4c_control.converted_cast
    }

    /// Hook of `Game::spell_cost`: `c` is being cast converted (back face up away from the
    /// battlefield happens no other way for these cards).
    pub(super) fn w4c_control_converted_cost(&self, c: ObjId) -> Option<ManaCost> {
        let o = self.obj(c);
        (o.transformed && o.zone != Zone::Battlefield)
            .then(|| self.w4c_control_convert_cost(c))
            .flatten()
    }

    /// Hook of the priority actions: whether `p`, who may cast `c` from where it is, may cast it
    /// converted (CR 702.162a): as the spell its back face is, for that alternative cost.
    pub(super) fn w4c_control_convert_castable(&self, p: PlayerId, c: ObjId, sorcery_timing: bool) -> bool {
        let o = self.obj(c);
        if self.w4c_control_convert_cost(c).is_none()
            || o.transformed
            || o.face_down
            || self.lppc_airbend_cost(c).is_some()
        {
            return false; // CR 118.9a: one alternative cost
        }
        let mut h = self.clone();
        h.obj_mut(c).transformed = true;
        let d = h.def_of(c);
        let timing = sorcery_timing
            || h.flash_all(p)
            || d.keywords.has(Keywords::FLASH)
            || h.colorless_or_artifact_flash(p, c)
            || (!d.types.creature && h.lppd_noncreature_flash(p));
        timing
            && !(!d.types.creature && h.g9_cant_cast_noncreature(p))
            && !(d.types.creature && h.lppd_cant_cast_creatures(p))
            && !(h.lppb.lock_seen && h.lppb_spell_locked_as(p, d.types.creature))
            && h.mode_affordable(p, c, CastMode::default())
    }

    /// Whether `Action::CastModal(c, 1)` casts `c` converted.
    pub(super) fn w4c_control_casts_converted(&self, c: ObjId) -> bool {
        self.obj(c).zone != Zone::Battlefield && self.w4c_control_convert_cost(c).is_some()
    }

    pub(super) fn w4c_control_cast_converted(&mut self, p: PlayerId, c: ObjId) {
        self.obj_mut(c).transformed = true;
        self.cast(p, c, CastMode::default());
    }

    // ---- effects ----

    fn w4c_control_objects(&self, item: &StackItem, legal: &[bool], what: W4cControlWhat) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = match what {
            W4cControlWhat::Slot(n) => Game::slot_object(item, legal, n).into_iter().collect(),
            W4cControlWhat::AllSlots => (0..item.targets.len())
                .filter_map(|n| Game::slot_object(item, legal, n as u8))
                .collect(),
            W4cControlWhat::Source => Some(item.source)
                .filter(|_| self.still_same_source(item))
                .into_iter()
                .collect(),
            W4cControlWhat::Attached => {
                let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                let now = self
                    .obj(item.source)
                    .attached_to
                    .filter(|_| self.w4c_control_here(item.source, zcc));
                let last = || {
                    let seen = self.w4cl.attached.iter();
                    seen.rev()
                        .find(|e| e.0 == item.source && e.1 == zcc)
                        .filter(|_| !self.w4c_control_here(item.source, zcc))
                        .map(|e| (e.2, e.3))
                };
                now.or_else(last)
                    .filter(|&(x, z)| self.obj(x).zcc == z)
                    .map(|e| e.0)
                    .into_iter()
                    .collect()
            }
            W4cControlWhat::Extra => item
                .extra
                .filter(|&x| self.obj(x).zcc == item.amount as u32)
                .into_iter()
                .collect(),
        };
        v.retain(|&x| self.obj(x).zone == Zone::Battlefield && !self.phased_out_now(x));
        v
    }

    /// The rest of the resolving ability doesn't happen.
    fn w4c_control_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    fn w4c_control_convert(&mut self, item: &StackItem, legal: &[bool], from_back: bool) {
        let src = item.source;
        if self.still_same_source(item)
            && self.obj(src).zone == Zone::Battlefield
            && !self.phased_out_now(src)
            && self.obj(src).transformed == from_back
        {
            self.run_effect(item, legal, Effect::TransformSelf);
        }
    }

    /// `until` as an effect on `x` by `item` that starts now; `None` if it's over already.
    fn w4c_control_ends(&self, item: &StackItem, x: ObjId, until: W4cControlUntil) -> Option<W4cControlEnds> {
        let (p, src) = (item.controller, item.source);
        let there = self.still_same_source(item)
            && self.obj(src).zone == Zone::Battlefield
            && !self.phased_out_now(src);
        let sz = self.obj(src).zcc;
        Some(match until {
            W4cControlUntil::Forever => W4cControlEnds::Never,
            W4cControlUntil::EndOfTurn => W4cControlEnds::EndOfTurn,
            W4cControlUntil::EndOfYourNextTurn => W4cControlEnds::EndOfTurnOf(p, self.turn),
            W4cControlUntil::EndOfYourNextTurnIfGreater(sub) => {
                // An embalmed or eternalized token has no mana cost (CR 702.128a, 702.129a, 202.3a).
                let mv = |v: ObjId| match self.obj(v).eternalized {
                    true => 0,
                    false => self.def_of(v).cost.mana_value(),
                };
                let greater = self
                    .permanents(p)
                    .any(|v| self.has_subtype(v, sub) && mv(v) > mv(x));
                if greater {
                    W4cControlEnds::EndOfTurnOf(p, self.turn)
                } else {
                    W4cControlEnds::EndOfTurn
                }
            }
            W4cControlUntil::WhileSourceOnBattlefield if there => W4cControlEnds::OnBattlefield(src, sz),
            W4cControlUntil::WhileYouControlSource if there && self.obj(src).controller == p => {
                W4cControlEnds::Controls(src, sz, p)
            }
            W4cControlUntil::WhileYouControlSourceTapped
                if there && self.obj(src).controller == p && self.obj(src).tapped =>
            {
                W4cControlEnds::ControlsTapped(src, sz, p)
            }
            W4cControlUntil::EndOfCombat => W4cControlEnds::EndOfCombat,
            W4cControlUntil::WhileYouControlSourceTapped => return None,
            W4cControlUntil::WhileSourceOnBattlefield | W4cControlUntil::WhileYouControlSource => {
                return None
            }
        })
    }

    pub(super) fn w4c_control_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cControlEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cControlEffect::Gain { what, to, until } => {
                self.w4cl.gained = false;
                let xs = self.w4c_control_objects(item, legal, what);
                if xs.is_empty() {
                    return;
                }
                let to = match to {
                    W4cControlTo::You => Some(p),
                    W4cControlTo::ActivePlayer => Some(self.active),
                    W4cControlTo::DamagedPlayer => Some(self.damaged_player(item)),
                    W4cControlTo::AnOpponent => self.effect_opponent(p, Effect::LaneW4cControl(e)),
                    W4cControlTo::PlayerInSlot(n) => self
                        .players_for(item, legal, Who::TargetPlayer(n))
                        .first()
                        .copied(),
                };
                let Some(to) = to else {
                    return; // asked (this runs again with the answer), or there's nobody
                };
                for x in xs {
                    if let Some(ends) = self.w4c_control_ends(item, x, until) {
                        self.w4cl.gained |= self.w4c_control_gain(x, to, ends);
                    }
                }
            }
            W4cControlEffect::IfGained => {
                if !self.w4cl.gained {
                    self.w4c_control_stop();
                }
            }
            W4cControlEffect::IfGainedElseConvert => {
                if !self.w4cl.gained {
                    self.w4c_control_stop();
                    self.w4c_control_convert(item, legal, false);
                }
            }
            W4cControlEffect::OfferSource => {
                if self
                    .w4c_control_objects(item, legal, W4cControlWhat::Source)
                    .is_empty()
                {
                    self.w4c_control_stop(); // it's gone: nothing to have or to convert
                } else if self.no_active_player() {
                    self.w4c_control_stop();
                    self.w4c_control_convert(item, legal, false);
                } else {
                    self.w4c_control_ask(p, src, W4cControlAsk::HandOverOrConvert);
                }
            }
            W4cControlEffect::Each(what, does) => {
                for x in self.w4c_control_objects(item, legal, what) {
                    self.w4c_control_do(item, legal, x, does);
                }
            }
            W4cControlEffect::SourceJoinsAttack => {
                for x in self.w4c_control_objects(item, legal, W4cControlWhat::Source) {
                    match self.w4c_control_attacked()[..] {
                        [] => {}
                        [goal] => self.w4c_control_joins(x, goal), // no choice to make
                        _ => self.w4c_control_ask(p, x, W4cControlAsk::JoinAttackOn),
                    }
                }
            }
            W4cControlEffect::OwnersRegainCreatures | W4cControlEffect::OwnersRegainNontokens => {
                let creatures = e == W4cControlEffect::OwnersRegainCreatures;
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| {
                        if creatures {
                            self.types_of(x).creature
                        } else {
                            !self.is_token(x)
                        }
                    })
                    .collect();
                for x in all {
                    let o = self.obj(x);
                    let (owner, zcc) = (o.owner, o.zcc);
                    if o.controller != owner
                        || self.w4cl.entries.iter().any(|e| e.x == x && e.zcc == zcc)
                        || !self.w4c_control_outside(x).is_empty()
                    {
                        self.w4c_control_gain(x, owner, W4cControlEnds::Never);
                    }
                }
            }
            W4cControlEffect::WhenLost {
                what,
                trigger,
                this_turn,
            } => {
                for x in self.w4c_control_objects(item, legal, what) {
                    if self.obj(x).controller == p {
                        self.w4cl.lost.push(W4cControlLost {
                            x,
                            zcc: self.obj(x).zcc,
                            p,
                            source: src,
                            trigger,
                            this_turn,
                        });
                    }
                }
            }
            W4cControlEffect::At { when, what, trigger } => {
                let turn = (when != W4cControlAt::NextEndStep).then_some(self.turn);
                for x in self.w4c_control_objects(item, legal, what) {
                    let later = StackItem {
                        kind: StackKind::Trigger(trigger),
                        extra: Some(x),
                        amount: self.obj(x).zcc as i32,
                        source_zcc: item.source_zcc,
                        ..Game::casting(src, p)
                    };
                    self.w4cl.delayed.push((when, turn, later));
                }
            }
            W4cControlEffect::Convert { from_back } => self.w4c_control_convert(item, legal, from_back),
            W4cControlEffect::ExileReturnTransformedYours => {
                if self
                    .w4c_control_objects(item, legal, W4cControlWhat::Source)
                    .is_empty()
                {
                    return;
                }
                self.move_to(src, Zone::Exile);
                // CR 712.14: only a double-faced card can return transformed; CR 111.8: a token can't at all.
                if self.obj(src).zone == Zone::Exile
                    && !self.is_token(src)
                    && self.defs[self.obj(src).def].back.is_some()
                {
                    self.obj_mut(src).transformed = true;
                    self.move_to_under(src, p);
                    if self.obj(src).zone != Zone::Battlefield {
                        self.obj_mut(src).transformed = false;
                    }
                }
            }
            W4cControlEffect::ReturnDiedWithCounters(n) => {
                let Some(c) = item.extra else {
                    return;
                };
                let zcc = item.amount as u32;
                if self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc == zcc {
                    // "enters with" (CR 122.6): counted as it enters, for the object it becomes.
                    self.sacrifice_enter_counters.push((c, zcc + 1, 0, n));
                    self.move_to_under(c, p);
                    self.sacrifice_enter_counters
                        .retain(|e| e.0 != c || e.1 != zcc + 1);
                }
            }
            W4cControlEffect::CountersOnCreatedPerOwnedAway => {
                let n = self
                    .battlefield
                    .iter()
                    .filter(|&&x| self.obj(x).owner == p && self.obj(x).controller != p)
                    .count();
                for t in self.last_created.clone() {
                    self.add_counters(t, n as i32);
                }
            }
            W4cControlEffect::EachOpponentSacrificesNontoken => {
                self.w4cl.choosing = self.apnap().filter(|&q| q != p).collect();
                self.w4cl.chosen.clear();
                self.w4c_control_next_sacrifice();
            }
            W4cControlEffect::NextSacrificesNontoken => self.w4c_control_next_sacrifice(),
            W4cControlEffect::MayExileFromHand => {
                if self.players[p].hand.is_empty() {
                    self.w4c_control_stop();
                } else {
                    self.w4c_control_ask(p, src, W4cControlAsk::ExileFromHand);
                }
            }
        }
    }

    fn w4c_control_ask(&mut self, player: PlayerId, source: ObjId, ask: W4cControlAsk) {
        let why = LpPbWhy::W4cControlPick(ask);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// The nontoken permanents `q` can sacrifice.
    fn w4c_control_nontokens(&self, q: PlayerId) -> Vec<ObjId> {
        self.permanents(q)
            .filter(|&x| !self.is_token(x) && !self.cant_be_sacrificed(x))
            .collect()
    }

    fn w4c_control_next_sacrifice(&mut self) {
        while !self.w4cl.choosing.is_empty() {
            let q = self.w4cl.choosing.remove(0);
            if self.has_left(q) {
                continue;
            }
            match self.w4c_control_nontokens(q)[..] {
                [] => {}
                [x] => self.w4cl.chosen.push((q, x)), // no choice to make
                _ => {
                    if let Some(r) = self.resolving.as_mut() {
                        let next = W4cControlEffect::NextSacrificesNontoken;
                        r.remaining.push_front(Effect::LaneW4cControl(next));
                    }
                    let src = self.resolving.as_ref().map_or(ObjId(0), |r| r.item.source);
                    return self.w4c_control_ask(q, src, W4cControlAsk::SacrificeNontoken);
                }
            }
        }
        let mut chosen = std::mem::take(&mut self.w4cl.chosen);
        chosen.retain(|&(q, x)| self.obj(x).zone == Zone::Battlefield && self.obj(x).controller == q);
        for &(_, x) in &chosen {
            self.move_to(x, Zone::Graveyard);
        }
        for (q, x) in chosen {
            self.sacrificed(x, q);
        }
    }

    fn w4c_control_do(&mut self, item: &StackItem, legal: &[bool], x: ObjId, does: W4cControlDo) {
        let (p, src, turn) = (item.controller, item.source, self.turn);
        let zcc = self.obj(x).zcc;
        match does {
            W4cControlDo::Untap => self.untap_by_effect(x),
            W4cControlDo::Tap => self.become_tapped(x),
            W4cControlDo::Gains(keywords) => self.until_eot.push(Modifier {
                obj: x,
                zcc,
                power: 0,
                toughness: 0,
                keywords,
                dies: None,
            }),
            W4cControlDo::AlsoTypes(subtypes) => {
                let change = TypeChange {
                    turn,
                    subtypes,
                    ..TypeChange::default()
                };
                self.add_type_change(x, change);
            }
            W4cControlDo::CantBeSacrificedThisTurn => {
                self.w4cl.kept.retain(|k| k.2 == turn);
                self.w4cl.kept.push((x, zcc, turn));
            }
            W4cControlDo::CantBeSacrificedUntilEndOfYourNextTurn => {
                self.w4cl.kept_until.push((x, zcc, p, turn));
            }
            W4cControlDo::HeldWhileYouControlSource => {
                let h = (x, zcc, src, item.source_zcc.unwrap_or(self.obj(src).zcc), p);
                if self.w4c_control_holds(&h) {
                    self.w4cl.held.push(h);
                }
            }
            W4cControlDo::Pump(power, toughness) => self.until_eot.push(Modifier {
                obj: x,
                zcc,
                power,
                toughness,
                keywords: Keywords::NONE,
                dies: None,
            }),
            W4cControlDo::Goad => {
                let until = self.next_turn_of(p);
                self.goaded.push((x, zcc, until, p));
            }
            W4cControlDo::GoadWhileTheyControl => {
                let holder = self.obj(x).controller;
                self.goaded.push((x, zcc, u32::MAX, p));
                self.w4cl.goaded_while.push((x, zcc, holder, p));
            }
            W4cControlDo::PlusCounters(n) => self.add_counters(x, n),
            W4cControlDo::PlusCountersByActivePlayer(n) => {
                // `Game::counter_putter` is the controller of what's resolving: not here.
                let q = self.active;
                let before = self
                    .resolving
                    .as_mut()
                    .map(|r| std::mem::replace(&mut r.item.controller, q));
                self.add_counters(x, n);
                if let (Some(r), Some(p)) = (self.resolving.as_mut(), before) {
                    r.item.controller = p;
                }
            }
            W4cControlDo::SuppressWhileSource | W4cControlDo::SuppressWhileSourceTapped => {
                let tapped = does == W4cControlDo::SuppressWhileSourceTapped;
                if self.still_same_source(item)
                    && (!tapped || self.obj(src).tapped)
                    && self.obj(src).zone == Zone::Battlefield
                    && !self.phased_out_now(src)
                {
                    let sz = self.obj(src).zcc;
                    self.w4cl.suppressed.push((x, zcc, src, sz, tapped));
                    self.add_type_change(x, W4cControlState::suppression(zcc));
                }
            }
            W4cControlDo::AttachToSlot(n) => {
                if let Some(c) = Game::slot_object(item, legal, n) {
                    if self.lpf_can_attach(x, c, p) {
                        let cz = self.obj(c).zcc;
                        self.obj_mut(x).attached_to = Some((c, cz));
                    }
                }
            }
            W4cControlDo::UnattachFromYours => {
                if let Some((c, z)) = self.obj(x).attached_to {
                    if self.w4c_control_here(c, z) && self.obj(c).controller == p && self.types_of(c).creature
                    {
                        self.obj_mut(x).attached_to = None;
                    }
                }
            }
            W4cControlDo::SacrificeGainToughness => {
                if self.obj(x).controller == p && !self.cant_be_sacrificed(x) {
                    let toughness = self.toughness(x); // as it last existed (CR 608.2h)
                    self.move_to(x, Zone::Graveyard);
                    self.sacrificed(x, p);
                    if toughness > 0 {
                        self.gain_life(p, toughness);
                    }
                }
            }
        }
    }

    // ---- questions ----

    pub(super) fn w4c_control_legal(&self, player: PlayerId, ask: W4cControlAsk) -> Vec<Action> {
        let picks = match ask {
            W4cControlAsk::HandOverOrConvert | W4cControlAsk::UntapSource => vec![Action::Yes, Action::No],
            W4cControlAsk::JoinAttackOn => self.w4c_control_attacked(),
            W4cControlAsk::SacrificeNontoken => self
                .w4c_control_nontokens(player)
                .into_iter()
                .map(Action::Pick)
                .collect(),
            W4cControlAsk::ExileFromHand => {
                let hand = self.players[player].hand.iter().copied();
                hand.map(Action::Pick).chain([Action::No]).collect()
            }
        };
        if picks.is_empty() {
            return vec![Action::No]; // a player left since it was asked, and all there was to pick
        }
        picks
    }

    /// Hook of `Game::after_concede`: the player asked `UntapSource` left. Nothing is resolving; the
    /// untap step goes on, for the others' permanents that untap in it. True if that was the question.
    pub(super) fn w4c_control_untap_asked_left(&mut self) -> bool {
        let asked = matches!(
            self.decision,
            Some(Decision::LpPbAsk {
                why: LpPbWhy::W4cControlPick(W4cControlAsk::UntapSource),
                ..
            })
        );
        if asked {
            self.decision = None;
            self.enter(Step::Untap);
        }
        asked
    }

    pub(super) fn w4c_control_decide(
        &mut self,
        source: ObjId,
        player: PlayerId,
        ask: W4cControlAsk,
        a: Action,
    ) {
        match ask {
            W4cControlAsk::UntapSource => {} // `w4c_control_untap_answer`
            W4cControlAsk::JoinAttackOn => self.w4c_control_joins(source, a),
            W4cControlAsk::SacrificeNontoken => {
                if let Action::Pick(x) = a {
                    self.w4cl.chosen.push((player, x));
                }
            }
            W4cControlAsk::ExileFromHand => match a {
                Action::Pick(c) => {
                    self.move_to(c, Zone::Exile);
                }
                _ => self.w4c_control_stop(),
            },
            W4cControlAsk::HandOverOrConvert => {
                if a != Action::Yes {
                    let r = self.resolving.as_mut().expect("resolving");
                    r.remaining.clear();
                    let convert = W4cControlEffect::Convert { from_back: false };
                    r.remaining.push_front(Effect::LaneW4cControl(convert));
                }
            }
        }
    }
}

/// An effect in one of the older lists of temporary control effects: (list, place in it, who had the
/// permanent before, who it gives it to where the list says).
type W4cControlListed = (u8, usize, PlayerId, Option<PlayerId>);

impl W4cControlState {
    /// The order of one permanent's effects, newest first, as places in `left`. Each list is in order
    /// itself; between them, each effect gives it to who the next newer one had it from, from its
    /// controller `now` back, if possible to its owner.
    fn order(left: &[W4cControlListed], now: PlayerId, owner: PlayerId) -> Vec<usize> {
        fn go(
            left: &[W4cControlListed],
            cur: PlayerId,
            first: Option<PlayerId>,
            path: &mut Vec<usize>,
        ) -> bool {
            if path.len() == left.len() {
                return first.is_none_or(|q| q == cur);
            }
            for list in 0..=4 {
                let last = (0..left.len())
                    .rev()
                    .find(|i| left[*i].0 == list && !path.contains(i));
                let Some(i) = last.filter(|&i| left[i].3.is_none_or(|to| to == cur)) else {
                    continue;
                };
                path.push(i);
                if go(left, left[i].2, first, path) {
                    return true;
                }
                path.pop();
            }
            false
        }
        let mut path = Vec::new();
        if left.len() <= 8 && (go(left, now, Some(owner), &mut path) || go(left, now, None, &mut path)) {
            return path;
        }
        // Something no list knows of happened in between: as far as they fit.
        let (mut rest, mut cur): (Vec<usize>, PlayerId) = ((0..left.len()).collect(), now);
        while !rest.is_empty() {
            let i = rest
                .iter()
                .rposition(|&i| left[i].3 == Some(cur))
                .or_else(|| rest.iter().rposition(|&i| left[i].3.is_none()))
                .unwrap_or(rest.len() - 1);
            let i = rest.remove(i);
            path.push(i);
            cur = left[i].2;
        }
        path
    }

    /// "It loses all abilities", until its source is gone.
    fn suppression(zcc: u32) -> TypeChange {
        TypeChange {
            zcc,
            turn: u32::MAX,
            lose_abilities: true,
            ..TypeChange::default()
        }
    }
}
