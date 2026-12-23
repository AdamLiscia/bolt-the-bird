//! Cards push 4, core lane addcost: extra and alternative costs of casting a spell (CR 118.8,
//! 118.9, 601.2b, 601.2f-h). A card's pieces are [`W4cAddcostExt`] (`ManaExt::w4c_addcost`):
//!
//! - [`W4cAdditional`]: objects paid as an additional cost ([`W4cObjects`]: sacrifice, tap, return,
//!   discard, exile from your graveyard; N of them or X), a must, "or pay {..}", or a kicker.
//!   `Action::CastWith` names the first object, and more are picked after it. A cast that names
//!   none (from a graveyard, for an effect) picks them all.
//! - `half`: the same for a card's Adventure or Omen half. `flashback_objects`, `flashback_life`:
//!   what a flashback cost has besides mana. `escalate`: paid for each mode past the first.
//! - `web_slinging` (CR 702.188): `Action::CastWith` naming the tapped creature to return.
//! - `kicker_x` ("Kicker {X}. X can't be 0."): `Action::CastX`, the plain cast is unkicked.
//!   `kicked_from`: the modes from this one on are the kicked ones (their price in `mode_costs`).
//! - `strive`: more for each target beyond the first. `flash_more`: `Action::CastKicked`, offered
//!   only when the card couldn't be cast then otherwise.
//! - `life_instead`: a permanent that lets you cast one spell each of your turns for life;
//!   `Action::CastWith` names the permanent. `tax_in_life`: the commander tax, paid in life.
//! - `Activated::w4c_ninjutsu`: ninjutsu (CR 702.49) from the hand or the command zone.
//!   `Activated::w4c_sacrifice_enchantment`: "Sacrifice another enchantment" in its cost.
//!
//! Costs are locked in before any is paid (CR 601.2f), then paid with the mana (CR 601.2h):
//! creatures tapped first, so they can't also make its mana. Only objects that leave the rest of
//! the cost payable are offered. Choices are `Decision::LpPbAsk` with `LpPbWhy::W4cAddcostPick`.
//! Every hook sits behind [`W4cAddcostState::on`], set only by a card with a piece of this lane.

use super::w4c_castcost::{W4cCastcostExt, W4cCastcostState};
use super::*;
use crate::card::CardDef;

/// Permanents a cost of this lane may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPermanents {
    Creature,
    /// A creature of this color (0-4, WUBRG).
    CreatureOfColor(u8),
    Artifact,
    ArtifactOrCreature,
    CreatureOrPlaneswalker,
    Land,
    Nonland,
    /// A creature with flying.
    Flier,
    LegendaryCreature,
    /// A permanent with this subtype.
    Subtype(&'static str),
}

/// A card revealed from hand as a cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCards {
    Creature,
    Subtype(&'static str),
}

/// What is done with each object to pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPay {
    Sacrifice(W4cPermanents),
    /// Tap an untapped one. Not a {T} cost, so summoning sickness doesn't matter (CR 302.6).
    Tap(W4cPermanents),
    /// Return one you control to its owner's hand.
    Return(W4cPermanents),
    /// Web-slinging: return a tapped creature you control to its owner's hand.
    ReturnTappedCreature,
    /// Discard a card (`land`: a land card).
    Discard {
        land: bool,
    },
    /// Exile a card from your graveyard.
    ExileFromGraveyard,
    /// Exile a creature card from your graveyard.
    ExileCreatureFromGraveyard,
    /// Exile a permanent you control.
    ExilePermanent(W4cPermanents),
    /// Reveal a card from your hand; it stays there.
    Reveal(W4cCards),
    /// Remove a +1/+1 counter from a creature you control (the same one may be picked again).
    RemoveCounter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCount {
    N(u8),
    /// X, chosen as the spell is cast (`Action::CastX`).
    X,
}

/// `count` objects, each paid as `pay` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cObjects {
    pub pay: W4cPay,
    pub count: W4cCount,
}

impl W4cObjects {
    pub const fn new(pay: W4cPay, n: u8) -> W4cObjects {
        W4cObjects {
            pay,
            count: W4cCount::N(n),
        }
    }

    pub const fn x(pay: W4cPay) -> W4cObjects {
        W4cObjects {
            pay,
            count: W4cCount::X,
        }
    }
}

/// "As an additional cost to cast this spell, ..."
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cAdditional {
    #[default]
    None,
    Must(W4cObjects),
    /// "[objects] or pay {..}": naming no object pays the mana.
    Or(W4cObjects, ManaCost),
    /// "Kicker—[objects]".
    Kicker(W4cObjects),
    /// "You may [objects]", for something the card itself says.
    May(W4cObjects),
}

/// Spells a `life_instead` permanent is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cSpells {
    Enchantment,
}

/// A card's pieces of this lane (see [`crate::card::ManaExt::w4c_addcost`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cAddcostExt {
    pub additional: W4cAdditional,
    /// The Adventure or Omen half's own additional cost.
    pub half: Option<W4cObjects>,
    /// The flashback cost's objects ("Flashback—Tap three untapped white creatures you control.").
    pub flashback_objects: Option<W4cObjects>,
    /// The flashback cost's life ("Flashback—{1}{U}, Pay 3 life.").
    pub flashback_life: i32,
    pub web_slinging: Option<ManaCost>,
    /// The permanent has X = the returned creature's mana value if it was cast by web-slinging.
    pub web_returned_x: bool,
    pub kicker_x: bool,
    /// Escalate's cost, once for each mode chosen beyond the first (CR 702.120).
    pub escalate: Option<W4cPay>,
    /// With `escalate`: how many of the printed modes each of `CardDef::modes` is.
    pub modes_chosen: Vec<u8>,
    pub kicked_from: Option<u8>,
    /// Strive: this much more for each target beyond the first.
    pub strive: Option<ManaCost>,
    /// "You may cast this spell as though it had flash if you pay {..} more to cast it."
    pub flash_more: Option<ManaCost>,
    /// "Once during each of your turns, you may cast [a spell] by paying life equal to its mana
    /// value rather than paying its mana cost."
    pub life_instead: Option<W4cSpells>,
    /// "Rather than pay {2} for each previous time you've cast this spell from the command zone
    /// this game, pay 2 life that many times."
    pub tax_in_life: bool,
    /// Lane castcost's pieces (game/w4c_castcost.rs).
    pub castcost: W4cCastcostExt,
}

/// This lane's effects ([`Effect::LaneW4cAddcost`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAddcostEffect {
    /// "If the discarded card wasn't a land card, ...": the card discarded as this spell's cost.
    IfNonlandDiscarded(&'static [Effect]),
    /// "You may cast an artifact spell from your hand or graveyard by paying life equal to its mana
    /// value rather than paying its mana cost."
    CastArtifactForLife,
    /// Ninjutsu's effect, from the hand or the command zone (CR 702.49a, 702.49d).
    CommanderNinjutsu,
    /// "Reveal the top card of your library and put that card into your hand. Each opponent loses
    /// life equal to that card's mana value."
    RevealTopToHandOpponentsLoseManaValue,
    /// "Target player gains X life, where X is the greatest power among creatures they control."
    TargetGainsGreatestPower(u8),
    /// "If that artifact is an Equipment, attach it to this creature."
    AttachSlotToSourceIfEquipment(u8),
    /// "Destroy all tapped creatures."
    DestroyAllTappedCreatures,
    /// "You lose X life."
    YouLoseXLife,
    /// "This creature gets +X/+0 until end of turn", X the ability's.
    SourceGetsPowerX,
    /// "Create a [token] that's tapped and attacking": its controller chooses which player or
    /// planeswalker it's attacking (CR 508.4).
    CreateTokenAttacking {
        def: usize,
    },
    /// Never scripted: that choice for the token just created.
    ChooseAttacked(ObjId),
    /// `from` deals damage equal to its power to `to`, twice that if the spell was kicked.
    BiteTwiceIfKicked {
        from: u8,
        to: u8,
    },
    /// "Rather than pay the mana cost of the next spell you cast this turn, you may pay life equal to
    /// that spell's mana value." (This and the rest: game/w4c_castcost.rs.)
    NextSpellForLife,
    /// "You may pay {X}. If you do, search your library for a [subtype] card with mana value X or
    /// less, put that card onto the battlefield, then shuffle."
    MayPayXSearch(&'static str),
    /// Replicate's copies of the source spell (`W4cCastcostExt::replicate`).
    ReplicateCopies,
    /// This many copies of the source spell, for an ability another permanent gave it.
    CopyThisSpell(u8),
    /// X damage to each creature without flying you don't control.
    DamageXToOthersCreaturesWithoutFlying,
    ExileAllCreaturesAndGraveyards,
    /// "Put [this spell] on the bottom of its owner's library."
    SpellToBottomOfLibrary,
    /// One token, or as many as the toughness of the creature sacrificed for the source's emerge
    /// cost, if that was paid.
    CreateTokenOrToughnessIfEmerged {
        def: usize,
    },
    /// The source gets +X/+X until end of turn, X the power of the card exiled with it.
    SourceGetsExiledCardsPower,
    /// A card at random exiled with the source goes to its owner's hand. `died`: on its dies trigger.
    RandomExiledCardToHand {
        died: bool,
    },
}

/// What `LpPbWhy::W4cAddcostPick` asks. Those answered with `Pick` name the next object for the cost
/// of the spell (or ability) `source`, and there is no way to stop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cAddcostAsk {
    /// `Pick` the next permanent to sacrifice.
    Sacrifice,
    /// `Pick` the next untapped permanent to tap.
    Tap,
    /// `Pick` the next permanent to return to its owner's hand.
    ReturnToHand,
    /// `Pick` the next card to discard.
    Discard,
    /// `Pick` the next card in your graveyard to exile.
    ExileFromGraveyard,
    /// Which web-slinging cost to pay: `Mode(0)` the card's own, `Mode(1)` the {G}{W}{U} another
    /// permanent gives it.
    WebSlingingCost,
    /// `Pick` the next permanent to exile.
    ExilePermanent,
    /// `Pick` the card to reveal from hand.
    Reveal,
    /// `Pick` the creature to remove the next +1/+1 counter from.
    RemoveCounter,
    /// `Yes`: pay life equal to the spell's mana value rather than its mana cost. `No`: pay mana.
    LifeInstead,
    /// `Yes`: pay {0} rather than the spell's mana cost. `No`: don't.
    ZeroInstead,
    /// Which kickers to pay: `Mode(0)` none, `Mode(1)` the first, `Mode(2)` the second, `Mode(3)`
    /// both.
    Kickers,
    /// `Amount` of extra mana to pay for that many +1/+1 counters.
    MoreMana,
    /// `Amount` of times to pay the replicate cost another permanent gives the spell.
    Replicate,
    /// `Pick` a creature to sacrifice for casualty another permanent gives the spell, or `No`.
    Casualty,
    /// `Pick` a creature to tap for conspire another permanent gives the spell, or `No`; then the
    /// second creature.
    Conspire,
    /// On `source`'s trigger: `Amount(x)` pays {X}, `No` doesn't pay.
    PayX,
    /// How to pay the additional costs of the spell `source`, cast from a graveyard (or exile) with
    /// another card's permission, whose action doesn't say: `Pick` the first object to pay with,
    /// `Amount` of times to pay or of objects, or `No`: no object (its other cost, or none).
    AdditionalCost,
}

/// A choice in progress.
#[derive(Clone, Debug)]
struct Picking {
    card: ObjId,
    mode: CastMode,
    pay: W4cPay,
    need: u8,
    chosen: Vec<ObjId>,
    web: bool,
}

/// What was paid for a spell: the card and its zone-change count on the stack.
#[derive(Clone, Copy, Debug)]
struct Paid {
    card: ObjId,
    zcc: u32,
    web: bool,
    /// The toughness of the creature sacrificed for its emerge cost, as it last existed.
    emerged: Option<i32>,
    /// The kickers paid (1 the first, 2 the second).
    kicks: u8,
    /// A Dragon card was revealed, or its caster controlled a Dragon.
    dragon: bool,
}

/// A ninjutsu cost paid.
#[derive(Clone, Copy, Debug)]
struct Ninja {
    card: ObjId,
    zcc: u32,
    /// The planeswalker or battle the returned creature was attacking.
    walker: Option<ObjId>,
    /// The player it was attacking (or whose planeswalker it was).
    player: PlayerId,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cAddcostState {
    /// A card with one of this lane's pieces is in the game (never cleared).
    pub on: bool,
    picking: Option<Picking>,
    /// The objects picked for the spell being cast, until its costs are paid.
    picked: Option<(ObjId, Vec<ObjId>)>,
    /// The power of the creature sacrificed for it, as it last existed (CR 608.2h).
    power: i32,
    toughness: i32,
    /// The spell being cast with `flash_more` paid.
    flash: Option<ObjId>,
    /// The spell being cast by web-slinging for the cost another permanent gives.
    web_granted: Option<ObjId>,
    /// (the `life_instead` permanent, its zone-change count, the turn it was used).
    life_used: Vec<(ObjId, u32, u32)>,
    /// The cards castable for life in the free-cast window open now (`CastArtifactForLife`).
    life_window: Vec<ObjId>,
    /// The turn and step it opened in.
    life_window_at: Option<(u32, Step)>,
    paid: Vec<Paid>,
    ninjas: Vec<Ninja>,
    pub(super) castcost: W4cCastcostState,
}

/// `CastMode::mode` for a cast with `flash_more` paid, only while it's being offered.
const FLASH_MODE: u8 = 250;

fn w4ac_ext(d: &CardDef) -> &W4cAddcostExt {
    &d.mana_ext.w4c_addcost
}

fn w4ac_uses(d: &CardDef) -> bool {
    let effect = |e: &Effect| matches!(e, Effect::LaneW4cAddcost(_));
    *w4ac_ext(d) != W4cAddcostExt::default()
        || d.activated.iter().any(|a| a.w4c_ninjutsu)
        || d.activated
            .iter()
            .any(|a| a.w4c_exile_x_graveyard || a.ability.effects.iter().any(effect))
        || d.zones.w3c_e.ways.iter().any(|w| w.w4c_sacrifice > 0)
        || d.triggers.iter().any(|t| t.ability.effects.iter().any(effect))
}

impl Game {
    /// Turns the lane's hooks on for a game with one of its cards.
    pub(super) fn w4ac_note_def(&mut self, def: usize) {
        if !self.w4ac.on {
            let d = &self.defs[def];
            self.w4ac.on = w4ac_uses(d) || d.back.as_deref().is_some_and(w4ac_uses);
        }
    }

    // ------------------------------------------------------------------ what a cast costs

    /// The permanent whose `life_instead` the cast of `c` "with" `extra` uses.
    fn w4ac_life_source(&self, c: ObjId, mode: CastMode) -> Option<ObjId> {
        let x = mode.extra?;
        let own = w4ac_ext(self.def_of(c));
        // `extra` is something else to a spell with a cost of its own that names an object.
        (own.additional == W4cAdditional::None
            && own.web_slinging.is_none()
            && self.def_of(c).extra_cost.is_none()
            && !(mode.alt || mode.kicked || mode.flashback || mode.mode.is_some())
            && self.obj(x).zone == Zone::Battlefield
            && self.w4ac_life_covers(x, c))
        .then_some(x)
    }

    fn w4ac_life_covers(&self, x: ObjId, c: ObjId) -> bool {
        match w4ac_ext(self.def_of(x)).life_instead {
            Some(W4cSpells::Enchantment) => self.def_of(c).types.enchantment,
            None => false,
        }
    }

    /// The mana value of the spell `c` cast whole with X 0 (CR 202.3e, 107.3b): of its left half
    /// for a split card, the only half this lane casts.
    pub(super) fn w4ac_spell_mv(&self, c: ObjId) -> i32 {
        let d = self.def_of(c);
        d.subsystems.left_cost.unwrap_or(d.cost).mana_value() as i32
    }

    /// The commander tax of `c` (CR 903.8) if it's paid in life: as much life as mana.
    pub(super) fn w4ac_life_tax(&self, c: ObjId) -> u8 {
        if !w4ac_ext(self.def_of(c)).tax_in_life {
            return 0;
        }
        let o = self.obj(c);
        match o.zone {
            Zone::Command => o.command_zone_casts.saturating_mul(2),
            Zone::Stack if o.from_command => o.commander_tax,
            _ => 0,
        }
    }

    /// Whether `c` is cast (or could be, now) through [`W4cAddcostEffect::CastArtifactForLife`].
    fn w4ac_life_window(&self, c: ObjId) -> bool {
        self.obj(c).cast_free
            && self.w4ac.life_window_at == Some((self.turn, self.step))
            && self.w4ac.life_window.contains(&c)
    }

    /// The life this lane has the cast of `c` in `mode` pay.
    fn w4ac_life(&self, c: ObjId, mode: CastMode) -> i32 {
        let mut n = self.w4ac_life_tax(c) as i32;
        if mode.flashback {
            n += w4ac_ext(self.def_of(c)).flashback_life;
        }
        if (self.w4ac_life_window(c) && !mode.alt && !mode.flashback)
            || self.w4ac_life_source(c, mode).is_some()
        {
            n += self.w4ac_spell_mv(c);
        }
        n + self.w4cc_life(c, mode)
    }

    /// Whether `mode` casts `c` by web-slinging with the card's own ability.
    fn w4ac_webs(&self, c: ObjId, mode: CastMode) -> bool {
        w4ac_ext(self.def_of(c)).web_slinging.is_some()
            && mode.extra.is_some()
            && !mode.flashback
            && !mode.alt
    }

    /// Whether `mode` casts `c` for one of this lane's own alternative costs.
    pub(super) fn w4ac_other_cost(&self, c: ObjId, mode: CastMode) -> bool {
        self.w4ac_webs(c, mode) || self.w4ac_life_window(c) || self.w4ac_life_source(c, mode).is_some()
    }

    /// The objects the cast of `c` in `mode` has to pay with, and how many.
    fn w4ac_due(&self, c: ObjId, mode: CastMode) -> Option<(W4cPay, u8)> {
        let e = w4ac_ext(self.def_of(c));
        let count = |o: W4cObjects| {
            let n = match o.count {
                W4cCount::N(n) => n,
                W4cCount::X => mode.x,
            };
            (n > 0).then_some((o.pay, n))
        };
        if mode.mode == Some(OMEN_MODE) {
            return e.half.and_then(count);
        }
        let flash = mode.mode == Some(FLASH_MODE) || self.w4ac.flash == Some(c);
        if let Some(o) = self.w4cc_due(c, mode, flash) {
            return count(o);
        }
        if self.w4ac_webs(c, mode) {
            return Some((W4cPay::ReturnTappedCreature, 1));
        }
        if let (true, Some(o)) = (mode.flashback, e.flashback_objects) {
            return count(o);
        }
        if let (Some(pay), Some(m)) = (e.escalate, mode.mode) {
            let n = e.modes_chosen.get(m as usize).map_or(0, |n| n.saturating_sub(1));
            return (n > 0).then_some((pay, n));
        }
        match e.additional {
            // CR 118.8, 702.34a: an additional cost is paid with a flashback cost too.
            W4cAdditional::Must(o) => count(o),
            W4cAdditional::Or(o, _) | W4cAdditional::Kicker(o) | W4cAdditional::May(o)
                if mode.extra.is_some() =>
            {
                count(o)
            }
            _ => None,
        }
    }

    /// `cost`, the mana a cast of `c` starts from, with this lane's changes (CR 601.2f: before
    /// other increases and reductions). `free`: something lets `p` cast it without paying its mana
    /// cost.
    pub(super) fn w4ac_cost(
        &self,
        (p, c): (PlayerId, ObjId),
        mode: CastMode,
        targets: &[Chosen],
        cost: ManaCost,
        free: bool,
    ) -> ManaCost {
        let cost = if self.w4cc_not_for_mana(c) {
            ManaCost::default()
        } else {
            cost
        };
        let e = w4ac_ext(self.def_of(c));
        if mode.mode == Some(OMEN_MODE) {
            return cost;
        }
        let mut cost = cost;
        // An X of an additional cost isn't the mana cost's: chosen for a spell cast without paying
        // its mana cost too (CR 107.3b, 118.8).
        let o = self.obj(c);
        let in_hand = o.zone == Zone::Hand || (o.zone == Zone::Stack && o.from_hand);
        let free = free
            || o.cast_free
            || (in_hand
                && (self.lppa.cast_from_hand_free[p]
                    || self.permanents(p).any(|x| self.def_of(x).free_from_hand)));
        let free = free && mode.x > 0 && self.def_of(c).cost.x == 0 && !mode.alt && !mode.flashback;
        if free || self.w4ac_life_source(c, mode).is_some() {
            cost = ManaCost::default();
        } else if self.w4ac_webs(c, mode) {
            cost = match self.w4ac.web_granted {
                Some(x) if x == c => WEB_GRANTED,
                _ => e.web_slinging.expect("web-slinging"),
            };
        }
        if let (W4cAdditional::Or(_, m), None) = (e.additional, mode.extra) {
            cost = add_costs(&cost, &m);
        }
        if let Some(s) = e.strive {
            for _ in 1..targets.len() {
                cost = add_costs(&cost, &s);
            }
        }
        if e.kicker_x && !mode.flashback {
            cost.generic = cost.generic.saturating_add(mode.x);
        }
        if let Some(f) = e.flash_more {
            if mode.mode == Some(FLASH_MODE) || self.w4ac.flash == Some(c) {
                cost = add_costs(&cost, &f);
            }
        }
        self.w4cc_cost(c, mode, cost)
    }

    // ------------------------------------------------------------------ objects to pay with

    fn w4ac_is(&self, x: ObjId, k: W4cPermanents) -> bool {
        let t = self.types_of(x);
        match k {
            W4cPermanents::Creature => t.creature,
            W4cPermanents::CreatureOfColor(k) => t.creature && self.colors_of(x)[k as usize],
            W4cPermanents::Artifact => t.artifact,
            W4cPermanents::ArtifactOrCreature => t.artifact || t.creature,
            W4cPermanents::CreatureOrPlaneswalker => t.creature || t.planeswalker,
            W4cPermanents::Land => t.land,
            W4cPermanents::Nonland => !t.land,
            W4cPermanents::Flier => t.creature && self.keywords(x).has(Keywords::FLYING),
            W4cPermanents::LegendaryCreature => t.creature && t.legendary,
            W4cPermanents::Subtype(s) => self.has_subtype(x, s),
        }
    }

    fn w4ac_card_is(&self, x: ObjId, k: W4cCards) -> bool {
        let d = self.def_of(x);
        match k {
            W4cCards::Creature => d.types.creature,
            W4cCards::Subtype(sub) => d.changeling || d.subtypes.iter().any(|s| s == sub),
        }
    }

    /// Every object `p` could pay with for `card`, one at a time.
    pub(super) fn w4ac_objects(&self, p: PlayerId, card: ObjId, pay: W4cPay) -> Vec<ObjId> {
        let on_board = |f: &dyn Fn(ObjId) -> bool| -> Vec<ObjId> {
            self.permanents(p).filter(|&x| x != card && f(x)).collect()
        };
        match pay {
            W4cPay::Sacrifice(k) => on_board(&|x| {
                self.w4ac_is(x, k) && !self.cant_be_sacrificed(x) && !self.w4cc_spoken_for(card, x)
            }),
            W4cPay::Tap(k) => on_board(&|x| self.w4ac_is(x, k) && !self.obj(x).tapped),
            W4cPay::Return(k) => on_board(&|x| self.w4ac_is(x, k) && !self.w4cc_spoken_for(card, x)),
            W4cPay::ReturnTappedCreature => on_board(&|x| {
                self.types_of(x).creature && self.obj(x).tapped && !self.w4cc_spoken_for(card, x)
            }),
            W4cPay::Discard { land } => self.players[p]
                .hand
                .iter()
                .copied()
                .filter(|&x| x != card && (!land || self.def_of(x).types.land))
                .collect(),
            W4cPay::ExilePermanent(k) => on_board(&|x| self.w4ac_is(x, k) && !self.w4cc_spoken_for(card, x)),
            W4cPay::Reveal(k) => self.players[p]
                .hand
                .iter()
                .copied()
                .filter(|&x| x != card && self.w4ac_card_is(x, k))
                .collect(),
            W4cPay::RemoveCounter => self.w4cc_counter_creatures(p, &[]),
            W4cPay::ExileCreatureFromGraveyard => self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|&x| x != card && self.def_of(x).types.creature)
                .collect(),
            W4cPay::ExileFromGraveyard => self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|&x| x != card)
                .collect(),
        }
    }

    /// Whether paying with `x` keeps it from making mana for the same spell: it's tapped, or making
    /// mana would sacrifice it too (a Treasure).
    fn w4ac_paid_first(&self, pay: W4cPay, x: ObjId) -> bool {
        matches!(pay, W4cPay::Tap(_)) || (self.obj(x).zone == Zone::Battlefield && self.sacs_for_mana(x))
    }

    /// Whether `p` can pay the mana (and life) of `c` in `mode` with `used` paying its objects.
    fn w4ac_mana_ok(&self, p: PlayerId, c: ObjId, mode: CastMode, pay: W4cPay, used: &[ObjId]) -> bool {
        let first: Vec<ObjId> = used
            .iter()
            .copied()
            .filter(|&x| self.w4ac_paid_first(pay, x))
            .collect();
        let from_graveyard = matches!(
            pay,
            W4cPay::ExileFromGraveyard | W4cPay::ExileCreatureFromGraveyard
        );
        if first.is_empty() && !from_graveyard {
            return self.mode_affordable_now(p, c, mode);
        }
        let mut g = self.clone();
        for x in first {
            g.obj_mut(x).tapped = true;
        }
        if from_graveyard {
            g.players[p].graveyard.retain(|x| !used.contains(x)); // not delved too
        }
        g.mode_affordable_now(p, c, mode)
    }

    /// Whether `chosen` can be made up to `need` objects with the rest of the cost still payable.
    fn w4ac_completable(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        (pay, need): (W4cPay, u8),
        chosen: &[ObjId],
    ) -> bool {
        if pay == W4cPay::RemoveCounter {
            // Mana comes first (CR 601.2g), so which creatures lose counters doesn't change it.
            let taken = |x: &ObjId| chosen.iter().filter(|c| *c == x).count() as i32;
            return chosen.iter().all(|x| self.obj(*x).counters >= taken(x))
                && chosen.len() + self.w4cc_counters_left(p, chosen, usize::MAX).len() >= need as usize
                && self.mode_affordable_now(p, c, mode);
        }
        let all = self.w4ac_objects(p, c, pay);
        if chosen.iter().any(|x| !all.contains(x)) || all.len() < need as usize {
            return false;
        }
        let from_graveyard = matches!(
            pay,
            W4cPay::ExileFromGraveyard | W4cPay::ExileCreatureFromGraveyard
        );
        if from_graveyard {
            let others = self.players[p].graveyard.iter().filter(|&&x| x != c).count();
            if others < need as usize + self.w4cc_escape_takes(c) {
                return false; // (none of them pays for both)
            }
        }
        if !self.w4ac_mana_ok(p, c, mode, pay, chosen) {
            return false;
        }
        let sources: Vec<ObjId> = self.untapped_sources(p).into_iter().map(|s| s.0).collect();
        let mut rest: Vec<ObjId> = all.into_iter().filter(|x| !chosen.contains(x)).collect();
        rest.sort_by_key(|&x| (self.w4ac_paid_first(pay, x), sources.contains(&x)));
        let mut v = chosen.to_vec();
        self.w4ac_complete(p, c, mode, (pay, need), &mut v, &rest)
    }

    fn w4ac_complete(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        due: (W4cPay, u8),
        v: &mut Vec<ObjId>,
        rest: &[ObjId],
    ) -> bool {
        if v.len() >= due.1 as usize {
            return self.w4ac_mana_ok(p, c, mode, due.0, v);
        }
        let mut tried: Vec<usize> = Vec::new();
        for (i, &x) in rest.iter().enumerate() {
            if rest.len() - i < due.1 as usize - v.len() {
                return false;
            }
            // Two of the same card do the same for the mana, unless one of them is changed.
            let def = self.obj(x).def;
            if self.obj(x).attached_to.is_none() && tried.contains(&def) && !self.w4ac_changed(x) {
                continue;
            }
            if !self.w4ac_changed(x) {
                tried.push(def);
            }
            v.push(x);
            let ok = self.w4ac_complete(p, c, mode, due, v, &rest[i + 1..]);
            v.pop();
            if ok {
                return true;
            }
        }
        false
    }

    /// Whether `x` may differ from another object with its card definition as a source of mana.
    fn w4ac_changed(&self, x: ObjId) -> bool {
        let o = self.obj(x);
        o.zone == Zone::Battlefield
            && (o.counters != 0
                || o.tapped
                || o.since_turn == self.turn
                || !o.type_changes.is_empty()
                || self
                    .battlefield
                    .iter()
                    .any(|&a| self.obj(a).attached_to.is_some_and(|t| t.0 == x)))
    }

    /// The objects `p` may pick next.
    fn w4ac_options(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        due: (W4cPay, u8),
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        if due.0 == W4cPay::RemoveCounter {
            return self.w4cc_counter_creatures(p, chosen);
        }
        self.w4ac_objects(p, c, due.0)
            .into_iter()
            .filter(|x| !chosen.contains(x))
            .filter(|&x| {
                let mut v = chosen.to_vec();
                v.push(x);
                self.w4ac_completable(p, c, mode, due, &v)
            })
            .collect()
    }

    /// A cast in progress was called off, or a new one begins: nothing is picked for it.
    pub(super) fn w4ac_forget(&mut self) {
        self.w4ac.picked = None;
        self.w4cc_forget(); // game/w4c_castcost.rs
    }

    /// Whether `x` is picked for the cost of the spell `card` being cast: one object pays once (CR
    /// 601.2h), so no other cost of it, like delve, may use it.
    pub(super) fn w4ac_picked_for(&self, card: ObjId, x: ObjId) -> bool {
        let picked = self.w4ac.picked.as_ref();
        picked.is_some_and(|(c, v)| *c == card && v.contains(&x))
    }

    /// How many cards of `p`'s graveyard other costs of the spell `card` take: those picked, and
    /// those Underworld Breach's escape still has to exile.
    pub(super) fn w4ac_reserved(&self, p: PlayerId, card: ObjId) -> usize {
        let escape = self.w4cc_escape_takes(card);
        if self.w4ac.picked.is_none() {
            return escape;
        }
        let cards = self.players[p].graveyard.iter();
        cards.filter(|&&x| self.w4ac_picked_for(card, x)).count() + escape
    }

    /// `mode_affordable` for a cast this lane adds objects or life to; `None` for any other.
    pub(super) fn w4ac_affordable(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Option<bool> {
        if let Some(ok) = self.w4cc_affordable(p, c, mode) {
            return Some(ok);
        }
        let due = self.w4ac_due(c, mode);
        let life = self.w4ac_life(c, mode);
        if due.is_none() && life == 0 {
            return None;
        }
        if self.players[p].life < life {
            return Some(false); // CR 119.4
        }
        let Some(due) = due else {
            return Some(self.mode_affordable_now(p, c, mode));
        };
        let chosen: Vec<ObjId> = match &self.w4ac.picked {
            Some((x, v)) if *x == c => v.clone(),
            _ => mode.extra.into_iter().collect(),
        };
        let ok = |g: &Game| g.w4ac_completable(p, c, mode, due, &chosen);
        Some(
            ok(self) || (self.w4ac_webs(c, mode) && self.w4ac_with_granted_web(p, c).is_some_and(|g| ok(&g))),
        )
    }

    /// The game with `c`'s web-slinging priced as the {G}{W}{U} another permanent gives it.
    fn w4ac_with_granted_web(&self, p: PlayerId, c: ObjId) -> Option<Game> {
        if self.w4ac.web_granted.is_some() {
            return None;
        }
        self.grpd_web_cost(p, c)?;
        let mut g = self.clone();
        g.w4ac.web_granted = Some(c);
        Some(g)
    }

    // ------------------------------------------------------------------ the actions offered

    /// The ways to cast `c` this lane adds to its plain ones.
    fn w4ac_added_modes(&self, p: PlayerId, c: ObjId) -> Vec<(Action, CastMode)> {
        let e = w4ac_ext(self.def_of(c));
        let own_x = self.def_of(c).cost.x > 0; // then the card's own `CastX` modes choose it
        let mut v = Vec::new();
        let named = |v: &mut Vec<(Action, CastMode)>, pay: W4cPay, kicked: bool| {
            for x in self.w4ac_objects(p, c, pay) {
                let mode = CastMode {
                    kicked,
                    ..CastMode::with(x)
                };
                v.push((Action::CastWith(c, x), mode));
            }
        };
        match e.additional {
            W4cAdditional::Must(W4cObjects {
                pay,
                count: W4cCount::X,
            }) if !own_x => {
                let most = self.w4ac_objects(p, c, pay).len().min(30) as u8;
                for x in 0..=most {
                    let mode = CastMode {
                        x,
                        ..CastMode::default()
                    };
                    if self.w4ac_x_targets_ok(p, c, x) {
                        v.push((Action::CastX(c, x), mode));
                    }
                }
            }
            W4cAdditional::Must(_) if own_x => {}
            W4cAdditional::Must(o) | W4cAdditional::Or(o, _) | W4cAdditional::May(o) => {
                named(&mut v, o.pay, false)
            }
            W4cAdditional::Kicker(o) => named(&mut v, o.pay, true),
            W4cAdditional::None => {}
        }
        if e.kicker_x {
            let mana = self.untapped_sources(p).len()
                + self.players[p].pool.len()
                + self.convoke_sources(p, None, PayFor::Spell(c)).len();
            for x in 1..=mana.min(30) as u8 {
                let mode = CastMode {
                    x,
                    ..CastMode::default()
                };
                v.push((Action::CastX(c, x), mode));
            }
        }
        // CR 118.9a: one alternative cost, so not while it's cast without paying its mana cost.
        if !self.obj(c).cast_free {
            if e.web_slinging.is_some() {
                named(&mut v, W4cPay::ReturnTappedCreature, false);
            }
            if p == self.active {
                for x in self.permanents(p) {
                    let used = (x, self.obj(x).zcc, self.turn);
                    if self.w4ac_life_source(c, CastMode::with(x)).is_some()
                        && !self.lost_abilities(x)
                        && !self.w4ac.life_used.contains(&used)
                    {
                        v.push((Action::CastWith(c, x), CastMode::with(x)));
                    }
                }
            }
        }
        self.w4cc_added_modes(p, c, &mut v);
        if self.w4ac_flash_more(c) && matches!(self.pending, Pending::Priority(_)) {
            let mode = CastMode {
                mode: Some(FLASH_MODE),
                ..CastMode::default()
            };
            v.push((Action::CastKicked(c), mode));
        }
        v
    }

    /// "Destroy X target ...": X different targets have to be there (CR 601.2c).
    pub(super) fn w4ac_x_targets_ok(&self, p: PlayerId, c: ObjId, x: u8) -> bool {
        let Some(a) = self.def_of(c).spell.as_ref().filter(|a| a.targets_exactly_x) else {
            return true;
        };
        let item = StackItem {
            x: x.max(1),
            ..Game::casting(c, p)
        };
        let f = &a.targets[0];
        let legal = self
            .candidates(f, p)
            .into_iter()
            .filter(|&t| self.slot_ok(&item, f, t))
            .count();
        legal.min(a.targets.len()) >= x as usize
    }

    /// Adds this lane's ways to cast `c` to `v`, and takes out the plain cast of a spell that has
    /// to name an object.
    pub(super) fn w4ac_modes(
        &self,
        p: PlayerId,
        c: ObjId,
        from_graveyard: bool,
        v: &mut Vec<(Action, CastMode)>,
    ) {
        self.w4cc_drop_modes(p, c, v);
        // Not in a miracle or madness window, or by flashback: those casts pick as they're made.
        if from_graveyard
            || v.is_empty()
            || self.madness_casts.contains(&c)
            || self.lpns.miracle_casts.contains(&c)
        {
            return;
        }
        if self.w4ac_life_window(c) {
            // Only the spell itself for life: no {X} (CR 107.3b), no other alternative cost, and not
            // an Adventure or Omen half, which isn't the spell the effect allows.
            v.retain(|(_, m)| m.x == 0 && !m.alt && m.mode != Some(OMEN_MODE));
        }
        let added = self.w4ac_added_modes(p, c);
        if let W4cAdditional::Must(_) = w4ac_ext(self.def_of(c)).additional {
            v.retain(|(a, _)| *a != Action::Cast(c));
        }
        for m in added {
            if !v.iter().any(|(a, _)| *a == m.0) || m.1.mode == Some(FLASH_MODE) {
                v.push(m);
            }
        }
    }

    /// In the offer of casts: whether to leave out `mode`, `timely` saying whether `c` could be cast
    /// now without `flash_more`.
    pub(super) fn w4ac_untimely(&self, c: ObjId, mode: CastMode, timely: bool) -> bool {
        self.w4ac_flash_more(c) && (mode.mode == Some(FLASH_MODE)) == timely
    }

    pub(super) fn w4ac_flash_more(&self, c: ObjId) -> bool {
        let e = w4ac_ext(self.def_of(c));
        e.flash_more.is_some() || e.castcost.flash_objects.is_some()
    }

    /// Strive: only targets that leave the spell payable (CR 601.2f).
    pub(super) fn w4ac_target_options(&self, c: &Choosing, options: &mut Vec<Target>) {
        let it = &c.item;
        if c.cast
            && matches!(w4ac_ext(self.def_of(it.source)).additional, W4cAdditional::Must(o) if o.count == W4cCount::X)
            && it.targets.len() >= it.x as usize
        {
            options.clear(); // "X target ...": no more than X
        }
        if !c.cast || w4ac_ext(self.def_of(it.source)).strive.is_none() {
            return;
        }
        let mode = w4ac_mode_of(it);
        options.retain(|&t| {
            let mut targets = it.targets.clone();
            targets.push(match t {
                Target::Player(q) => Chosen::Player(q),
                Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
            });
            let cost = self.spell_cost(it.controller, it.source, mode, &targets);
            self.can_pay_for(it.controller, &cost, None, pay_for_spell(it.source, mode.mode))
        });
    }

    // ------------------------------------------------------------------ casting

    /// The way `a` casts a spell, if it's one this lane adds.
    pub(super) fn w4ac_takes(&self, p: PlayerId, a: Action) -> Option<CastMode> {
        let (Action::CastWith(c, _) | Action::CastKicked(c) | Action::CastX(c, _)) = a else {
            return None;
        };
        let mode = self.w4ac_added_modes(p, c).into_iter().find(|m| m.0 == a)?.1;
        if mode.mode == Some(FLASH_MODE) {
            // The same action is offspring's (CR 702.175) when the card could be cast now anyway.
            let mut g = self.clone();
            g.w4ac.on = false;
            let plain = g.priority_actions(p);
            if plain.contains(&Action::Cast(c)) || plain.contains(&a) {
                return None;
            }
        } else if self.cast_modes_base(p, c, false).iter().any(|m| m.0 == a) {
            return None; // the card's own way, as before
        }
        Some(mode)
    }

    /// Casts `a`'s spell in the `mode` `w4ac_takes` gave.
    pub(super) fn w4ac_begin(&mut self, p: PlayerId, a: Action, mode: CastMode) {
        let (Action::CastWith(c, _) | Action::CastKicked(c) | Action::CastX(c, _)) = a else {
            unreachable!("{a:?} isn't one of lane addcost's casts");
        };
        self.w4ac.web_granted = None;
        self.w4ac_forget();
        if mode.mode == Some(FLASH_MODE) {
            self.w4ac.flash = Some(c);
            return self.cast(p, c, CastMode::default());
        }
        if self.w4ac_webs(c, mode) {
            if let (Some(due), Some(g)) = (self.w4ac_due(c, mode), self.w4ac_with_granted_web(p, c)) {
                let chosen: Vec<ObjId> = mode.extra.into_iter().collect();
                let own = self.w4ac_completable(p, c, mode, due, &chosen);
                let granted = g.w4ac_completable(p, c, mode, due, &chosen);
                if own && granted {
                    self.w4ac.picking = Some(Picking {
                        card: c,
                        mode,
                        pay: due.0,
                        need: due.1,
                        chosen,
                        web: true,
                    });
                    return self.w4ac_ask(p, c, W4cAddcostAsk::WebSlingingCost);
                }
                if granted {
                    self.w4ac.web_granted = Some(c);
                }
            }
        }
        self.cast(p, c, mode)
    }

    pub(super) fn w4ac_ask(&mut self, p: PlayerId, source: ObjId, ask: W4cAddcostAsk) {
        self.ask(
            p,
            Decision::LpPbAsk {
                source,
                player: p,
                why: LpPbWhy::W4cAddcostPick(ask),
            },
        );
    }

    /// As `card` begins to be cast (CR 601.2b): asks for the objects of its cost that aren't named
    /// yet. True if it asked; the cast goes on once they are.
    pub(super) fn w4ac_offer(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        if self.w4cc_offer(p, card, mode) {
            return true; // game/w4c_castcost.rs
        }
        let picked = self.w4ac.picked.take().filter(|e| e.0 == card);
        let Some(due) = self.w4ac_due(card, mode) else {
            return false;
        };
        let mut chosen = picked.map_or_else(|| mode.extra.into_iter().collect(), |e| e.1);
        if chosen.len() < due.1 as usize {
            let options = if due.0 == W4cPay::RemoveCounter {
                self.w4cc_counters_left(p, &chosen, due.1 as usize - chosen.len())
            } else {
                self.w4ac_options(p, card, mode, due, &chosen)
            };
            if options.len() + chosen.len() > due.1 as usize {
                self.w4ac.picking = Some(Picking {
                    card,
                    mode,
                    pay: due.0,
                    need: due.1,
                    chosen,
                    web: false,
                });
                let ask = match due.0 {
                    W4cPay::Sacrifice(_) => W4cAddcostAsk::Sacrifice,
                    W4cPay::Tap(_) => W4cAddcostAsk::Tap,
                    W4cPay::Return(_) | W4cPay::ReturnTappedCreature => W4cAddcostAsk::ReturnToHand,
                    W4cPay::Discard { .. } => W4cAddcostAsk::Discard,
                    W4cPay::ExileFromGraveyard | W4cPay::ExileCreatureFromGraveyard => {
                        W4cAddcostAsk::ExileFromGraveyard
                    }
                    W4cPay::ExilePermanent(_) => W4cAddcostAsk::ExilePermanent,
                    W4cPay::Reveal(_) => W4cAddcostAsk::Reveal,
                    W4cPay::RemoveCounter => W4cAddcostAsk::RemoveCounter,
                };
                self.w4ac_ask(p, card, ask);
                return true;
            }
            chosen.extend(options); // all that's left has to be used: nothing to choose
        }
        self.w4ac.picked = Some((card, chosen));
        false
    }

    pub(super) fn w4ac_legal(&self, p: PlayerId) -> Vec<Action> {
        if let Some(v) = self.w4cc_legal(p) {
            return v;
        }
        let Some(k) = &self.w4ac.picking else {
            return Vec::new();
        };
        if k.web {
            return vec![Action::Mode(0), Action::Mode(1)];
        }
        self.w4ac_options(p, k.card, k.mode, (k.pay, k.need), &k.chosen)
            .into_iter()
            .map(Action::Pick)
            .collect()
    }

    pub(super) fn w4ac_decide(&mut self, p: PlayerId, a: Action) {
        if self.w4cc_decide(p, a) {
            return;
        }
        let Some(mut k) = self.w4ac.picking.take() else {
            return self.give_priority(p);
        };
        match a {
            Action::Mode(m) => self.w4ac.web_granted = (m == 1).then_some(k.card),
            Action::Pick(x) => k.chosen.push(x),
            _ => unreachable!("legal action {a:?} unhandled for a cost of lane addcost"),
        }
        self.w4ac.picked = Some((k.card, k.chosen));
        self.cast(p, k.card, k.mode);
    }

    /// Before the spell's mana is paid: what can't also make that mana (`w4ac_paid_first`).
    pub(super) fn w4ac_pay_first(&mut self, item: &StackItem) {
        let (p, card) = (item.controller, item.source);
        self.w4cc_pay_first(item);
        let Some((pay, _)) = self.w4ac_due(card, w4ac_mode_of(item)) else {
            return;
        };
        let picked = match &self.w4ac.picked {
            Some((c, v)) if *c == card => v.clone(),
            _ => return,
        };
        let (first, later): (Vec<ObjId>, Vec<ObjId>) =
            picked.into_iter().partition(|&x| self.w4ac_paid_first(pay, x));
        self.w4ac.picked = Some((card, later));
        self.w4ac.power = 0;
        self.w4ac.toughness = 0;
        self.w4ac_pay_with(p, pay, &first);
    }

    /// Once the mana is paid: the rest of this lane's costs, and what the spell remembers of them.
    pub(super) fn w4ac_pay(&mut self, item: &mut StackItem) {
        let (p, card) = (item.controller, item.source);
        let mode = w4ac_mode_of(item);
        let e = w4ac_ext(self.def_of(card)).clone();
        let zcc = self.obj(card).zcc;
        let life = self.w4ac_life(card, mode);
        let web = self.w4ac_webs(card, mode);
        self.w4ac.paid.retain(|x| x.card != card);
        self.w4ac.paid.push(Paid {
            card,
            zcc,
            web,
            emerged: None,
            kicks: 0,
            dragon: false,
        });
        let emerges = self.w4cc_emerges(card, mode);
        let mut revealed = false;
        if let Some(x) = self.w4ac_life_source(card, mode) {
            let (z, turn) = (self.obj(x).zcc, self.turn);
            self.w4ac.life_used.retain(|u| u.2 == turn);
            self.w4ac.life_used.push((x, z, turn));
            item.extra = None;
        }
        if let Some((pay, _)) = self.w4ac_due(card, mode) {
            let picked = self
                .w4ac
                .picked
                .take()
                .filter(|k| k.0 == card)
                .map(|k| k.1)
                .unwrap_or_default();
            if web && e.web_returned_x {
                // CR 608.2h: the creature as it was on the battlefield.
                let mv = picked.first().map_or(0, |&x| self.def_of(x).cost.mana_value());
                item.x = mv.min(u8::MAX as u32) as u8;
                self.obj_mut(card).x = item.x;
            }
            if let W4cPay::Discard { .. } = pay {
                // Kept on the stack entry, so a copy of the spell has it too (CR 707.10).
                item.amount = picked.iter().filter(|&&x| !self.def_of(x).types.land).count() as i32;
            }
            if let (W4cPay::Reveal(_), Some(&x)) = (pay, picked.first()) {
                item.amount = self.def_of(x).cost.mana_value() as i32; // {X} is 0 (CR 202.3e)
                revealed = true;
            }
            self.w4ac_pay_with(p, pay, &picked);
            self.w4cc_link_exiled(card, &picked);
            if let W4cPay::Sacrifice(_) = pay {
                item.amount = self.w4ac.power;
            }
            if emerges {
                let toughness = self.w4ac.toughness;
                if let Some(e) = self.w4ac.paid.last_mut() {
                    e.emerged = Some(toughness);
                }
            }
            item.extra = None;
        }
        if life > 0 {
            self.pay_life(p, life);
        }
        let kicked = (e.kicker_x && !mode.flashback && mode.x > 0)
            || matches!((e.kicked_from, mode.mode), (Some(k), Some(m)) if m != OMEN_MODE && m >= k);
        if kicked {
            item.kicked = true;
            self.obj_mut(card).kicked = true;
        }
        let (kicks, dragon) = self.w4cc_paid(p, item, revealed);
        if let Some(e) = self.w4ac.paid.last_mut() {
            (e.kicks, e.dragon) = (kicks, dragon);
        }
        self.w4ac.picked = None;
        self.w4ac.flash = None;
        self.w4ac.web_granted = None;
        self.w4ac.life_window_at = None;
    }

    fn w4ac_pay_with(&mut self, p: PlayerId, pay: W4cPay, objects: &[ObjId]) {
        for &x in objects {
            let zone = self.obj(x).zone;
            match pay {
                W4cPay::Sacrifice(_) if zone == Zone::Battlefield => {
                    if self.types_of(x).creature {
                        self.w4ac.power = self.power(x);
                        self.w4ac.toughness = self.toughness(x);
                    }
                    self.move_to(x, Zone::Graveyard);
                    self.sacrificed(x, p);
                }
                W4cPay::Tap(_) if zone == Zone::Battlefield => self.become_tapped(x),
                W4cPay::Return(_) | W4cPay::ReturnTappedCreature if zone == Zone::Battlefield => {
                    self.move_to(x, Zone::Hand)
                }
                W4cPay::Discard { .. } if zone == Zone::Hand => self.move_to(x, Zone::Graveyard),
                W4cPay::ExileFromGraveyard | W4cPay::ExileCreatureFromGraveyard
                    if zone == Zone::Graveyard =>
                {
                    self.move_to(x, Zone::Exile)
                }
                W4cPay::ExilePermanent(_) if zone == Zone::Battlefield => self.move_to(x, Zone::Exile),
                W4cPay::RemoveCounter if zone == Zone::Battlefield => self.obj_mut(x).counters -= 1,
                _ => {}
            }
        }
    }

    /// "When this enters, if it was kicked, ... X": its triggers have the X its kicker was paid with.
    pub(super) fn w4ac_trigger_x(&mut self, id: ObjId) {
        if w4ac_ext(self.def_of(id)).kicker_x {
            let x = self.obj(id).x;
            for t in self.triggered.iter_mut().filter(|t| t.source == id) {
                t.x = x;
            }
        }
    }

    /// Whether `n` or more creatures entered under `p`'s control this turn.
    pub(super) fn w4ac_creatures_entered(&self, p: PlayerId, n: u8) -> bool {
        let (turn, k) = self.creatures_entered[p];
        turn == self.turn && k >= n as u32
    }

    /// Whether the permanent `id` was cast by web-slinging: on the battlefield, or (for its trigger
    /// on the stack) just gone from there.
    pub(super) fn w4ac_web_slung(&self, id: ObjId) -> bool {
        self.w4ac_paid_for(id).is_some_and(|e| e.web)
    }

    /// What was paid for the spell the permanent `id` was: on the battlefield, or just gone.
    fn w4ac_paid_for(&self, id: ObjId) -> Option<&Paid> {
        let o = self.obj(id);
        let since = match o.zone {
            Zone::Battlefield => 1..=1,
            Zone::Stack => 0..=0,
            _ => 1..=2, // countered, or gone from the battlefield
        };
        self.w4ac
            .paid
            .iter()
            .find(|e| e.card == id && since.contains(&o.zcc.wrapping_sub(e.zcc)))
    }

    /// The token `id`, about to enter, copies the spell `from`: what was paid for it too, but it
    /// wasn't cast by web-slinging.
    pub(super) fn w4ac_copy_paid(&mut self, from: ObjId, id: ObjId) {
        let zcc = self.obj(id).zcc;
        if let Some(e) = self.w4ac.paid.iter().find(|e| e.card == from).copied() {
            self.w4ac.paid.push(Paid {
                card: id,
                zcc,
                web: false,
                ..e
            });
        }
    }

    /// Whether the permanent `id` was kicked with its first (0) or second (1) kicker.
    pub(super) fn w4ac_kicked_with(&self, id: ObjId, kicker: u8) -> bool {
        self.w4ac_paid_for(id)
            .is_some_and(|e| e.kicks & (1 << kicker) != 0)
    }

    /// Whether `id`'s caster revealed a Dragon card or controlled a Dragon as they cast it.
    pub(super) fn w4ac_dragon(&self, id: ObjId) -> bool {
        self.w4ac_paid_for(id).is_some_and(|e| e.dragon)
    }

    /// The toughness of the creature sacrificed for `id`'s emerge cost, if that was paid.
    pub(super) fn w4ac_emerged(&self, id: ObjId) -> Option<i32> {
        self.w4ac_paid_for(id).and_then(|e| e.emerged)
    }

    // ------------------------------------------------------------------ ninjutsu

    /// Ninjutsu's cost: return `attacker`, after noting what it was attacking (CR 702.49c).
    pub(super) fn w4ac_pay_ninjutsu(&mut self, card: ObjId, attacker: ObjId) {
        let walker = self
            .combat
            .as_ref()
            .and_then(|c| c.at_planeswalker.iter().find(|e| e.0 == attacker))
            .map(|e| e.1);
        let ninja = Ninja {
            card,
            zcc: self.obj(card).zcc,
            walker,
            player: self.defending_player(attacker),
        };
        self.w4ac.ninjas.push(ninja);
        if let Some(c) = self.combat.as_mut() {
            c.at_planeswalker.retain(|&(a, _)| a != attacker);
        }
        self.move_to(attacker, Zone::Hand);
    }

    fn w4ac_ninjutsu(&mut self, item: &StackItem) {
        let (p, src) = (item.controller, item.source);
        let Some(i) = self.w4ac.ninjas.iter().rposition(|e| e.card == src) else {
            return;
        };
        let n = self.w4ac.ninjas.remove(i);
        let o = self.obj(src);
        // CR 702.49a, 702.49d, 400.7: still that card, in the hand or the command zone.
        if !matches!(o.zone, Zone::Hand | Zone::Command) || o.zcc != n.zcc || o.owner != p {
            return;
        }
        self.put_onto_battlefield_attacking(src, p);
        if self.obj(src).zone != Zone::Battlefield {
            return;
        }
        let multi = self.multi_combat_now();
        let Some(c) = self.combat.as_mut().filter(|c| c.attackers.contains(&src)) else {
            return;
        };
        if let Some(w) = n.walker {
            c.at_planeswalker.push((src, w));
        }
        if multi {
            c.attacked.retain(|e| e.0 != src);
            c.attacked.push((src, n.player)); // CR 702.49c: the same player
        }
    }

    /// The ways to activate ability `n` of `id`, one of this lane's with an object in its cost.
    pub(super) fn w4ac_activations(&self, p: PlayerId, id: ObjId, n: usize) -> Vec<Action> {
        let a = self.activated_of(id, n);
        let objects: Vec<ObjId> = if a.w4c_ninjutsu {
            self.lpcl_ninjutsu_returns(p)
        } else {
            self.permanents(p)
                .filter(|&x| x != id && self.types_of(x).enchantment && !self.cant_be_sacrificed(x))
                .filter(|&x| {
                    !self.sacs_for_mana(x) || self.can_pay_for(p, &a.mana, Some(x), PayFor::Ability(id))
                })
                .collect()
        };
        objects
            .into_iter()
            .map(|x| Action::ActivateWith(id, n, x))
            .collect()
    }

    // ------------------------------------------------------------------ effects

    pub(super) fn w4ac_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cAddcostEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cAddcostEffect::IfNonlandDiscarded(then) => {
                if item.amount > 0 {
                    if let Some(r) = self.resolving.as_mut() {
                        for &e in then.iter().rev() {
                            r.remaining.push_front(e);
                        }
                    }
                }
            }
            W4cAddcostEffect::CastArtifactForLife => {
                let cards: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .chain(self.players[p].graveyard.iter())
                    .copied()
                    .filter(|&c| self.def_of(c).types.artifact && !self.def_of(c).types.land)
                    .collect();
                if cards.is_empty() {
                    return;
                }
                for &c in &cards {
                    self.obj_mut(c).cast_free = true;
                    self.free_casts.push(c);
                }
                self.w4ac.life_window = cards;
                self.w4ac.life_window_at = Some((self.turn, self.step));
                self.free_casts_one = true;
                self.free_caster = p;
            }
            W4cAddcostEffect::CommanderNinjutsu => self.w4ac_ninjutsu(item),
            W4cAddcostEffect::RevealTopToHandOpponentsLoseManaValue => {
                let Some(&top) = self.players[p].library.last() else {
                    return;
                };
                let mv = self.def_of(top).cost.mana_value() as i32;
                self.move_to(top, Zone::Hand);
                if mv > 0 {
                    for q in self.opponents(p) {
                        self.lose_life(q, mv);
                    }
                }
            }
            W4cAddcostEffect::TargetGainsGreatestPower(slot) => {
                if let (Some(&Chosen::Player(q)), Some(true)) =
                    (item.targets.get(slot as usize), legal.get(slot as usize))
                {
                    let x = self.creatures(q).map(|c| self.power(c)).max().unwrap_or(0);
                    if x > 0 {
                        self.gain_life(q, x);
                    }
                }
            }
            W4cAddcostEffect::AttachSlotToSourceIfEquipment(slot) => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.still_same_source(item)
                    && self.has_subtype(x, "Equipment")
                    && self.lpf_can_attach(x, src, p)
                {
                    let zcc = self.obj(src).zcc;
                    self.obj_mut(x).attached_to = Some((src, zcc));
                }
            }
            W4cAddcostEffect::DestroyAllTappedCreatures => {
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && self.obj(x).tapped && !self.phased_out_now(x))
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            W4cAddcostEffect::YouLoseXLife => {
                if item.x > 0 {
                    self.lose_life(p, item.x as i32);
                }
            }
            W4cAddcostEffect::SourceGetsPowerX => {
                if self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield {
                    let zcc = self.obj(src).zcc;
                    self.until_eot.push(Modifier {
                        obj: src,
                        zcc,
                        power: item.x as i32,
                        toughness: 0,
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W4cAddcostEffect::CreateTokenAttacking { def } => {
                self.create_token(p, def);
                let made = self.last_created.clone();
                for &id in &made {
                    self.obj_mut(id).tapped = true;
                    if let Some(c) = self.combat.as_mut() {
                        c.attackers.push(id); // not declared: no "attacks" triggers (CR 508.4)
                    }
                    self.mppa_token_attacks(id, item);
                }
                if let Some(r) = self.resolving.as_mut() {
                    for &id in made.iter().rev() {
                        let ask = W4cAddcostEffect::ChooseAttacked(id);
                        r.remaining.push_front(Effect::LaneW4cAddcost(ask));
                    }
                }
            }
            W4cAddcostEffect::ChooseAttacked(attacker) => {
                // Each player or planeswalker, and `No`: with only one, there's nothing to choose.
                if self.lppa_reselect_actions(attacker).len() > 2 {
                    self.ask(p, Decision::LpPaReselectAttack { attacker });
                }
            }
            W4cAddcostEffect::BiteTwiceIfKicked { from, to } => {
                let (Some(a), Some(b)) = (
                    Game::slot_object(item, legal, from),
                    Game::slot_object(item, legal, to),
                ) else {
                    return;
                };
                let n = self.power(a) * if item.kicked { 2 } else { 1 };
                if n > 0 {
                    self.deal_damage(a, Target::Object(b), n);
                }
            }
            e => self.w4cc_effect(item, e),
        }
    }
}

/// Amazing Spider-Man's web-slinging cost (game/gr_pd.rs), {G}{W}{U}.
const WEB_GRANTED: ManaCost = ManaCost {
    generic: 0,
    colored: [1, 1, 0, 0, 1],
    hybrid: [0; 10],
    x: 0,
    twobrid: [0; 5],
    colorless: 0,
};

/// The way a spell on the stack is being cast.
fn w4ac_mode_of(item: &StackItem) -> CastMode {
    CastMode {
        x: item.x,
        alt: item.alt,
        kicked: item.kicked,
        flashback: item.flashback,
        extra: item.extra,
        mode: item.mode,
    }
}
