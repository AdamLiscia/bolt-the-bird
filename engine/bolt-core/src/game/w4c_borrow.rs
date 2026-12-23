//! Push 4 core, lane borrow: "has all activated abilities of ..." (CR 113.7, 602.1, 602.5, 613.1f):
//! Manascape Refractor, Agatha's Soul Cauldron, Marvin, Mairsil and their kin; "gains all activated
//! abilities of ..." until end of turn (Grell Philosopher); "all activated and triggered abilities"
//! (Idris, Koh); "all loyalty abilities" (Nicol Bolas).
//!
//! # Design
//!
//! **What a card says** is in [`W4cBorrowExt`] (`CardDef::mana_ext.w4c_borrow`): [`W4cBorrow`] is a
//! static ability, "[who] has all activated abilities of [from]". [`W4cBorrowEffect::Gain`] is a
//! resolved effect. A borrowed ability is an ability lane p2 gives (game/w4c_p2.rs): it's added to the
//! borrower's own changed definition, so `legal_actions`, the payer and the stack see it as they see a
//! printed one. **It is the borrower's** (CR 113.7): "this", {T}, "sacrifice this", counters and "only
//! once each turn" mean the borrower, and the borrower's controller activates it. No new `Action`: it is
//! `Action::Activate(borrower, n)` and its like.
//!
//! **Live.** [`Game::w4cb_borrow`] works the static ones out again in each `Game::w4cp2_refresh`, from
//! what the sources are at that time. A borrowed ability keeps its number while the borrower stays, and
//! one that is lost keeps it too (it can't be activated), so an ability on the stack resolves as itself
//! after its source has left (CR 113.7a). What a resolved effect gave is fixed as it resolved.
//!
//! **Two borrowers of each other** (Marvin and Drana and Linvala). All borrowing is in layer 6, and one
//! effect depends on another if the other changes what a source of the first has (CR 613.8a). Each
//! effect is applied exactly once, so nothing loops: first the ordinary grants and losses, which borrow
//! nothing; then always the oldest effect that depends on none that is still to come, where effects that
//! depend on each other in a circle ignore that (CR 613.8b: timestamp order). [`next_effect`]
//! is that choice. So of two in a circle the older sees the other's own abilities, and the younger
//! sees what the older has borrowed too.
//!
//! **What is an activated ability here.** The definition's `activated` entries that work on the
//! battlefield (not cycling, not "from your graveyard"), those a source was given or has borrowed, and
//! mana abilities. Loyalty abilities only where the text says so: they're activated abilities too (CR
//! 606.1), but one can be activated only if its cost can be paid with the permanent's loyalty, and
//! every borrower but Nicol Bolas has none.
//!
//! **Mana abilities** are mostly fields of a definition (`CardDef::mana` and some ninety more), not
//! `activated` entries:
//! 1. "{T}: Add [one of these]", or an amount of one color: lane p2's `W4cP2Gives::Mana`. The payer uses
//!    it as any other mana source.
//! 2. "{1}, {T}: Add {W}{U}" and "{1}: Add {A}, {B} or {C}": an activated ability with
//!    [`W4cBorrowEffect::Add`].
//! 3. The rest (Talismans, Command Tower, Gaea's Cradle, a Treasure, ...): an activated ability with
//!    [`W4cBorrowEffect::TapAs`], one for each kind of mana that has a cost of its own. As it's
//!    activated the borrower is, for that moment, a permanent whose mana fields are the other card's
//!    ([`Form`]; `Game::w4cb_probed` answers for it in `Game::def_of`), and `Game::tap_for_mana` taps it
//!    as it would tap that card. `legal_actions` asks `Game::untapped_sources` the same way.
//! With "only once each turn" (Mairsil) kind 1 is an activated ability as well: a mana source has no
//! count of its uses. One ability that this lane lends as several (a color each) has one limit
//! ([`W4cShared`]).
//! 4. "Spend this mana only ...": [`W4cBorrowEffect::Restricted`], kept in game/restricted_mana.rs.
//!
//! Kinds 2 to 4 are activated by the player before the spell is paid for, as given abilities are. What a
//! linked ability would name ("the chosen color", "the exiled card") is nothing for a borrower (CR
//! 607.2), so such an ability adds no mana and isn't offered.
//!
//! **Pieces kept beside an ability.** Some scripts keep a part of an activated ability in the
//! definition, by the ability's number (a named cost, "activate only if"), or have it name a trigger of
//! its own card by number (a reflexive or delayed trigger). [`W4cBorrowed::home`] says which card and
//! ability a borrowed one is, and `Game::w4cb_home` answers there; the named triggers are borrowed with
//! it (`W4cP2Gives::From`) and [`renumber`] writes in their new numbers.
//!
//! **For other lanes.** [`W4cBorrowFrom::LibraryTop`] is Conspicuous Snoop's. Havengul Lich's is
//! [`W4cBorrowEffect::Gain`] with [`W4cBorrowOf::Extra`], in a delayed trigger about the card.
//!
//! Everything is behind [`W4cBorrowState::on`], set only by a card with a [`W4cBorrowExt`]: without
//! one, every hook does what it did.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

use super::w4c_p2::{mana_as_activated, plain_mana, Wanted};
use super::*;
use crate::card::LpPbManaUse;
use crate::effect::{
    EmblemKind, GrowPcEffect, GrowPdEffect, LpNEffect, LpPaEffect, RestrictedManaUse, T8Effect, Trigger,
    W3cHEffect, W4cAtktrigEffect,
};
use crate::{W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who};

/// The cost of a loyalty ability that is lost: no loyalty pays it.
pub(super) const NO_LOYALTY: i32 = -1_000_000;

// ---- What a card says ----

/// A card's lane borrow pieces (see [`crate::card::ManaExt::w4c_borrow`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cBorrowExt {
    pub borrows: Vec<W4cBorrow>,
    /// "You may spend mana as though it were mana of any color to activate abilities of ..."
    pub any_color_for: W4cAnyColorFor,
    /// "Gets +X/+X, where X is the exiled card's mana value." (Idris)
    pub plus_linked_mana_value: bool,
    /// It has an effect of this lane.
    pub effects: bool,
}

/// Whose activation costs any mana pays as though it were of any color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cAnyColorFor {
    #[default]
    None,
    /// "this artifact's abilities" (Manascape Refractor)
    This,
    /// "abilities of creatures you control" (Agatha's Soul Cauldron)
    YourCreatures,
}

/// The mana that pays for one borrowed ability as though it were of any color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum W4cAnyColor {
    #[default]
    None,
    /// Any mana (Drana and Linvala).
    Any,
    /// Blue mana (Grell Philosopher).
    Blue,
}

/// "[`who`] has all activated abilities of [`from`]", a static ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cBorrow {
    pub who: W4cBorrowWho,
    pub from: W4cBorrowFrom,
    /// "All activated and triggered abilities".
    pub triggers: bool,
    /// "You may activate each of those abilities only once each turn." (Mairsil)
    pub once_each_turn: bool,
    /// "You may spend mana as though it were mana of any color to activate those abilities."
    pub any_color: W4cAnyColor,
}

impl W4cBorrow {
    /// "This has all activated abilities of `from`."
    pub const fn this(from: W4cBorrowFrom) -> W4cBorrow {
        W4cBorrow {
            who: W4cBorrowWho::This,
            from,
            triggers: false,
            once_each_turn: false,
            any_color: W4cAnyColor::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowWho {
    This,
    Each(W4cP2Who),
    /// "... with +1/+1 counters on them".
    EachWithPlusCounter(W4cP2Who),
}

/// Which cards of a zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowCard {
    Any,
    Artifact,
    Creature,
    Land,
    Subtype(&'static str),
}

/// Whose abilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowFrom {
    /// "all lands on the battlefield"
    Lands,
    /// "creatures you control that don't have the same name as this creature"
    YourCreaturesOtherName,
    /// "all creatures your opponents control"
    OpponentsCreatures,
    /// "all [...] cards exiled with it"
    ExiledWith(W4cBorrowCard),
    /// "all [...] cards in your graveyard"
    YourGraveyard(W4cBorrowCard),
    /// "all cards [you own] in exile with [this] counters on them"
    ExiledWithCounter { counter: &'static str, you_own: bool },
    /// "the last chosen card", or "the exiled card": each of them, if its other ability exiled more
    /// than one (CR 607.3; [`W4cBorrowState::linked`]).
    Linked,
    /// "all loyalty abilities of all other planeswalkers on the battlefield"
    OtherPlaneswalkersLoyalty,
    /// The top card of your library, if it's one of these (Conspicuous Snoop).
    LibraryTop(W4cBorrowCard),
}

/// One face of a card, or of a copy with exceptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct W4cFace {
    pub def: u32,
    /// Its copiable values, if they're not its card's: `W3cObj::form` (a copy "except ..."), else 0.
    pub form: u32,
    pub back: bool,
}

/// The card and ability a borrowed ability is printed on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct W4cHome {
    pub face: W4cFace,
    pub n: u16,
}

/// What a borrowed activated ability has besides its text (`Activated::w4c_borrow`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBorrowed {
    /// Only if something of it is kept beside it.
    pub home: Option<W4cHome>,
    /// "Activate only once each turn", printed on it: the borrower's own count for each ability.
    pub each_turn: bool,
    /// "Activate only once", printed on it.
    pub once: bool,
    /// The borrower may activate it only once each turn (Mairsil's text, no part of the ability).
    pub each_turn_here: bool,
    /// Which mana the borrower's controller may spend on it as though of any color.
    pub any_color: W4cAnyColor,
    /// One printed ability lent as several, "add {B}" and "add {G}", has one limit for all of them.
    pub shared: Option<W4cShared>,
}

/// Which ability of a card several borrowed ones are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cShared {
    /// The card it's borrowed from and its zone-change count (written by `Game::w4cb_limited`).
    card: (ObjId, u32),
    /// The place of the first of them among all that the card lends.
    first: usize,
}

impl W4cShared {
    fn at(first: usize) -> W4cShared {
        W4cShared {
            card: (ObjId(0), 0),
            first,
        }
    }
}

impl W4cBorrowed {
    pub(super) fn limited(&self) -> bool {
        self.each_turn || self.once || self.each_turn_here
    }
}

// ---- Effects ----

/// Whose abilities a [`W4cBorrowEffect::Gain`] gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowOf {
    /// The permanent or card in this target slot.
    Slot(u8),
    /// The object the trigger is about (`StackItem::extra`).
    Extra,
}

/// Which mana of a [`W4cBorrowEffect::TapAs`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTapFor {
    /// Whatever one tap makes.
    All,
    Colorless,
    /// Its colored mana, which costs something the colorless doesn't.
    Colored,
    /// This color (WUBRG), where one tap makes several of one color.
    One(u8),
}

impl W4cTapFor {
    /// What `Game::tap_for_mana` calls it.
    fn code(self) -> u8 {
        match self {
            W4cTapFor::One(c) => c,
            W4cTapFor::Colorless => 5,
            W4cTapFor::All => TAP_ALL,
            W4cTapFor::Colored => TAP_COLORED,
        }
    }
}

/// `Game::tap_for_mana`'s color: each mana as the source makes it.
pub(super) const TAP_ALL: u8 = 7;
/// The same without {C}.
pub(super) const TAP_COLORED: u8 = 8;

/// What a borrowed ability's restricted mana may be spent on (`RestrictedManaUse::W4cBorrow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowUse {
    CreatureSpell,
    SubtypeSpell(&'static str),
    SubtypeCreatureSpell(&'static str),
    /// Spells of the type and abilities of its permanents (Primal Beyond).
    SubtypeSpellOrAbility(&'static str),
    LegendarySpell,
    DragonOrOmenSpell,
    AuraOrEquipmentSpell,
    /// A Powerstone's: anything but a nonartifact spell.
    NotNonartifactSpell,
    ColorlessSpell,
    ColorlessEldrazi,
    Only(LpPbManaUse),
}

/// Lane borrow's effects ([`Effect::LaneW4cBorrow`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowEffect {
    /// "[These] gain all activated abilities of [that]", as they are now (CR 611.2c).
    Gain {
        to: W4cP2To,
        of: W4cBorrowOf,
        any_color: W4cAnyColor,
        until: W4cP2Until,
    },
    /// Exile every legal target; the cards are "exiled with" the source, and have a `counter`.
    ExileSlots { counter: Option<&'static str> },
    /// Exile the card in slot 0, with the source; if it's a creature card, the source's trigger number
    /// `trigger` triggers (Agatha's Soul Cauldron).
    ExileThenIfCreature { trigger: usize },
    /// "You may exile an artifact or creature card from your hand or graveyard and put a [counter]
    /// counter on it." (Mairsil)
    MayExileFromHandOrGraveyard { counter: &'static str },
    /// "You may exile it": the card the trigger is about (`Game::w4cb_died`), from the graveyard it
    /// went to, with the source (Koh).
    MayExileExtra,
    /// "Choose a creature card exiled with this": the linked card (Koh).
    ChooseExiledCreature,
    /// "Exile another artifact you control until this leaves the battlefield": a linked card (Idris).
    ExileYourArtifactUntilLeaves,
    /// "Each opponent exiles a card from their hand or a permanent they control." Each chooses in APNAP
    /// order, then all are exiled at once (CR 101.4; Nicol Bolas, Dragon-God).
    EachOpponentExilesHandOrPermanent,
    /// "Each opponent who doesn't control a legendary creature or planeswalker loses the game."
    OpponentsWithoutLegendaryLose,
    /// A borrowed mana ability, kind 3 above.
    TapAs { face: W4cFace, mana: W4cTapFor },
    /// Kind 2: each of these that isn't empty.
    Add([ManaSource; 2]),
    /// Opal Palace: one mana of a color in your commander's color identity.
    AddCommanderIdentity,
    /// Kind 4: `n` mana of any color of `colors` ({C} if there's none), if you control `lands` lands.
    Restricted {
        colors: [bool; 5],
        n: u8,
        use_: W4cBorrowUse,
        lands: u8,
    },
}

impl W4cBorrowEffect {
    /// Whether it makes its ability a mana ability (CR 605.1a).
    pub(super) fn adds_mana(&self) -> bool {
        matches!(
            self,
            W4cBorrowEffect::TapAs { .. }
                | W4cBorrowEffect::Add(_)
                | W4cBorrowEffect::AddCommanderIdentity
                | W4cBorrowEffect::Restricted { .. }
        )
    }
}

/// Which of the lane's questions a `Decision::LpPbAsk` is (`LpPbWhy::W4cBorrow`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cBorrowAsk {
    /// `Pick` the card to exile from hand or graveyard, or `No`.
    ExileFromHandOrGraveyard,
    /// `Pick` the card that died to exile it, or `No`.
    ExileDied,
    /// `Pick` a creature card exiled with the source.
    ExiledCreature,
    /// `Pick` another artifact you control to exile.
    YourArtifact,
    /// `Pick` a card of your hand or a permanent you control to exile.
    HandOrPermanent,
}

#[derive(Clone, Debug)]
struct Asking {
    ask: W4cBorrowAsk,
    /// The source and its zone-change count.
    src: (ObjId, u32),
    counter: Option<&'static str>,
    cards: Vec<(ObjId, u32)>,
    /// The players still to choose, and what's chosen so far.
    players: Vec<PlayerId>,
    chosen: Vec<ObjId>,
}

// ---- State ----

/// How an ability changes as it's borrowed (the key of [`W4cBorrowState::lent`] with the card).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Terms {
    triggers: bool,
    each_turn: bool,
    any_color: W4cAnyColor,
}

/// A limited ability was activated.
#[derive(Clone, Debug)]
struct Used {
    /// The borrower and its zone-change count.
    by: (ObjId, u32),
    n: usize,
    shared: Option<W4cShared>,
    /// "Activate only once": it counts in later turns too.
    once: bool,
    turn: u32,
}

type Lent = Arc<Vec<Arc<W4cP2Gives>>>;

/// A borrower's definition with another card's mana ability (kind 3).
#[derive(Clone, Debug)]
struct Form {
    id: ObjId,
    of: W4cFace,
    /// The definition it was made from.
    from: Arc<CardDef>,
    def: Arc<CardDef>,
}

/// [`Form`] number `n` stands for its object's definition (n + 1; 0 is none). Atomic (not a `Cell`) so
/// `Game` stays `Sync`; relaxed, single-threaded use, as `seats::DefenderProbe`.
#[derive(Debug, Default)]
struct FormProbe(AtomicUsize);

impl Clone for FormProbe {
    fn clone(&self) -> Self {
        FormProbe(AtomicUsize::new(self.0.load(Ordering::Relaxed)))
    }
}

/// Lane borrow's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBorrowState {
    /// Some card in the game has a lane borrow piece (never cleared).
    pub on: bool,
    /// Some card has [`W4cBorrowExt::any_color_for`].
    any_color_seen: bool,
    /// What each card face lends.
    lent: BTreeMap<(W4cFace, Terms), Lent>,
    forms: Vec<Form>,
    probe: FormProbe,
    /// Named counters on exiled cards: (card, its zone-change count, counter).
    pub counters: Vec<(ObjId, u32, &'static str)>,
    /// The card a permanent last chose, or each that it exiled: (permanent, its zone-change count, card,
    /// its count).
    pub linked: Vec<(ObjId, u32, ObjId, u32)>,
    /// Limited abilities activated.
    used: Vec<Used>,
    asking: Option<Asking>,
}

// ---- Abilities that name a trigger of their card by its number ----

enum Number<'a> {
    Wide(&'a mut usize),
    Narrow(&'a mut u8),
}

/// The trigger number in `e`, if it names one.
fn trigger_number(e: &mut Effect) -> Option<Number<'_>> {
    use Number::{Narrow, Wide};
    Some(match e {
        Effect::Reflexive(n)
        | Effect::DelayedOnAttackThisTurn(n)
        | Effect::DelayedOnNextAttackThisTurn(n)
        | Effect::CopyNextSpellThisTurn(n)
        | Effect::MayDiscardReflexiveIfNonland(n)
        | Effect::NextCreatureSpellThisTurn(n)
        | Effect::CopyNextInstantOrSorceryThisTurn(n)
        | Effect::GrantDiesTrigger { trigger: n, .. }
        | Effect::GrantDiesUnderYourControl { trigger: n, .. }
        | Effect::GrantCombatDamageTrigger { trigger: n, .. }
        | Effect::DelayedThisTurn { trigger: n, .. }
        | Effect::PreventNextFromChosenSource { trigger: n }
        | Effect::GrantTappedTrigger { trigger: n, .. }
        | Effect::CopyHasteDiesDrawSacrifice { trigger: n, .. }
        | Effect::DelayedWhenSlotToYourGraveyardThisTurn { trigger: n, .. }
        | Effect::DelayedAtYourNextUpkeep { trigger: n }
        | Effect::ExileTopFaceDownCreateLinkedToken { trigger: n, .. }
        | Effect::ExileTopPowerFourPlayableUntilNextEndStep { trigger: n }
        | Effect::DelayedWhenSlotDiesThisTurn { trigger: n, .. }
        | Effect::GrantAttackTrigger { trigger: n, .. }
        | Effect::ChooseCreatureCombatDamageTrigger { trigger: n }
        | Effect::Emblem(
            EmblemKind::OnAnySpellCast { trigger: n }
            | EmblemKind::Triggered { trigger: n, .. }
            | EmblemKind::OnYourColorSpellCast { trigger: n, .. },
        )
        | Effect::LaneLpPa(LpPaEffect::Reflexive(n) | LpPaEffect::WatchCombatDamage { trigger: n })
        | Effect::LaneLpN(LpNEffect::GetRad { trigger: n, .. })
        | Effect::LaneT8(
            T8Effect::ReflexiveWithDiscardedManaValue(n) | T8Effect::EachPlayerGetsXRad { trigger: n },
        )
        | Effect::GrowPd(GrowPdEffect::SlotCombatDamageTrigger { trigger: n, .. })
        | Effect::LaneW3cH(W3cHEffect::AtEndOfCombat(n))
        | Effect::LaneW4cAtktrig(
            W4cAtktrigEffect::DefendingPlayerGetsRad { trigger: n, .. }
            | W4cAtktrigEffect::SacrificeArtifactsThen(n)
            | W4cAtktrigEffect::WheneverACreatureBlocksThisTurn(n)
            | W4cAtktrigEffect::WheneverYoursAttackThisTurn(n),
        )
        | Effect::LaneW4cP1(
            crate::game::w4c_p1::W4cP1Effect::GrantTrigger { trigger: n, .. }
            | crate::game::w4c_p1::W4cP1Effect::AtNextEndStep(n),
        )
        | Effect::LaneW4cBorrow(W4cBorrowEffect::ExileThenIfCreature { trigger: n }) => Wide(n),
        Effect::GrowPd(GrowPdEffect::FaramirChoose { trigger } | GrowPdEffect::ZenosChoose { trigger })
        | Effect::GrowPc(
            GrowPcEffect::AfterlifeYourCreaturesEot { trigger }
            | GrowPcEffect::ExtraTurnThenLose { trigger }
            | GrowPcEffect::PumpPerDiscardDrawOnHit { trigger, .. }
            | GrowPcEffect::MayDiscardReflexive { trigger },
        ) => Narrow(trigger),
        _ => return None,
    })
}

/// Its effects, and those of its modes.
fn each_effect(a: &mut Ability, f: &mut dyn FnMut(&mut Effect)) {
    a.effects.iter_mut().for_each(&mut *f);
    for m in &mut a.modes {
        each_effect(m, f);
    }
}

/// Writes the new number of each trigger `a` names.
pub(super) fn renumber(a: &mut Ability, number: &dyn Fn(usize) -> Option<usize>) {
    each_effect(a, &mut |e| match trigger_number(e) {
        Some(Number::Wide(n)) => *n = number(*n).unwrap_or(*n),
        Some(Number::Narrow(n)) => {
            *n = number(*n as usize)
                .and_then(|k| u8::try_from(k).ok())
                .unwrap_or(*n)
        }
        None => {}
    });
}

/// The numbers of the triggers `a` names; none if it names one inside a list this lane can't write to
/// (the `&'static` lists of "if ..., [effects]"), and then it isn't borrowed.
fn trigger_numbers(a: &Ability) -> Option<Vec<usize>> {
    const NAMES: [&str; 5] = [
        "trigger: ",
        "Reflexive(",
        "AtEndOfCombat(",
        "AtNextEndStep(",
        "DelayedOn",
    ];
    let mut v = Vec::new();
    let mut hidden = false;
    each_effect(&mut a.clone(), &mut |e| match trigger_number(e) {
        Some(Number::Wide(n)) => v.push(*n),
        Some(Number::Narrow(n)) => v.push(*n as usize),
        None => {
            let text = format!("{e:?}");
            hidden |= NAMES.iter().any(|n| text.contains(n));
        }
    });
    (!hidden).then_some(v)
}

/// Whether this lane can lend `a`, an ability of a card (false: a limit, see [`trigger_numbers`]).
pub fn w4c_borrow_can_lend(a: &Ability) -> bool {
    trigger_numbers(a).is_some()
}

/// `d`'s triggers `ns`, those their own effects name, and so on.
fn with_named_triggers(d: &CardDef, mut ns: Vec<usize>) -> Vec<usize> {
    let mut i = 0;
    while i < ns.len() {
        let more = d.triggers.get(ns[i]).and_then(|t| trigger_numbers(&t.ability));
        for n in more.unwrap_or_default() {
            if !ns.contains(&n) {
                ns.push(n);
            }
        }
        i += 1;
    }
    ns
}

// ---- What a card lends ----

/// Whether activated ability `n` of `d` can be used by a permanent that has it on the battlefield.
fn works_there(d: &CardDef, n: usize) -> bool {
    let a = &d.activated[n];
    !(a.from_graveyard
        || a.from_hand_discard
        || a.from_hand_exile
        || a.from_command_zone
        || a.plot
        || a.foretell
        || a.forecast
        || a.lpcl_ninjutsu
        || a.copy_only
        || a.granted_to_attached
        || d.lp_pb.g13_from_hand == Some(n)
        // "Spend only mana of the chosen color to activate this ability": no color is chosen for it.
        || d.lp_r.abilities_chosen_color_mana_only)
}

/// Whether a part of activated ability `n` of `d` is kept in `d` beside it (see `Game::w4cb_home`).
fn kept_beside(d: &CardDef, n: usize) -> bool {
    d.gr_pc.activate_only_attacking == Some(n as u8)
        || d.gr_pc.craft_with_creatures == Some(n as u8)
        || d.gr_pc.activate_before_attackers
        || d.lp_gu.named_cost.is_some_and(|c| c.0 == n)
        || d.lp_pb.w3c_g.activate_only_if.is_some_and(|c| c.0 == n)
        || d.lp_pb.distinct_player_targets
        || d.lp_pb.g13_any_player_activates
        || (d.activated[n].forage && (d.lp_hz.forage_named || d.lp_pd.forage_cards_only))
}

/// `a` on these terms. What another lender said about it is no part of it.
fn on_terms(a: Activated, terms: Terms) -> Arc<W4cP2Gives> {
    on_shared_terms(a, terms, None)
}

/// `on_terms` for one of several that are one ability of the card.
fn on_shared_terms(mut a: Activated, terms: Terms, shared: Option<W4cShared>) -> Arc<W4cP2Gives> {
    let b = &mut a.w4c_borrow;
    b.each_turn |= a.once_each_turn;
    b.once |= a.once;
    b.each_turn_here = terms.each_turn;
    b.any_color = terms.any_color;
    b.shared = shared;
    a.once_each_turn = false;
    a.once = false;
    W4cP2Gives::activated(a)
}

/// Everything face `d` of card `home` lends. `skip`: activated abilities it doesn't have now.
fn lends(
    d: &CardDef,
    home: Option<W4cFace>,
    terms: Terms,
    skip: &dyn Fn(usize) -> bool,
    mana: bool,
) -> Vec<Arc<W4cP2Gives>> {
    let mut v = Vec::new();
    let mut named: Vec<usize> = Vec::new();
    let at = |n: usize| home.map(|face| W4cHome { face, n: n as u16 });
    for (n, a) in d.activated.iter().enumerate() {
        if skip(n) || !works_there(d, n) {
            continue;
        }
        let Some(numbers) = trigger_numbers(&a.ability) else {
            continue;
        };
        let mut a = a.clone();
        if !numbers.is_empty() || kept_beside(d, n) {
            let Some(home) = at(n) else { continue };
            a.w4c_borrow.home = Some(home);
        }
        named.extend(numbers);
        v.push(on_terms(a, terms));
    }
    let any = !v.is_empty();
    if mana {
        lend_mana(d, home, terms, &mut v);
    }
    for (n, t) in d.triggers.iter().enumerate() {
        let lent = terms.triggers || (any && while_animated(t));
        if !lent || t.when == When::Never {
            continue;
        }
        if let (Some(numbers), Some(home)) = (trigger_numbers(&t.ability), at(n)) {
            named.extend(numbers);
            v.push(Arc::new(W4cP2Gives::From {
                t: Box::new(t.clone()),
                home,
                live: true,
            }));
        }
    }
    v.extend(named_triggers(d, home, named, &v));
    v
}

/// "Until end of turn, this becomes a creature with '[trigger]'" (Raging Ravine): the trigger.
pub(super) fn while_animated(t: &Trigger) -> bool {
    t.ability.condition == Some(Condition::AnimatedByOwnAbility)
}

/// The triggers that abilities of `d` name, unless they're in `have`.
fn named_triggers(
    d: &CardDef,
    home: Option<W4cFace>,
    named: Vec<usize>,
    have: &[Arc<W4cP2Gives>],
) -> Vec<Arc<W4cP2Gives>> {
    let Some(face) = home else {
        return Vec::new();
    };
    let mut ns = with_named_triggers(d, named);
    ns.sort_unstable();
    ns.dedup();
    let given = |n: usize| {
        have.iter()
            .any(|g| matches!(&**g, W4cP2Gives::From { home, .. } if home.n as usize == n))
    };
    ns.into_iter()
        .filter(|&n| !given(n))
        .filter_map(|n| {
            Some(Arc::new(W4cP2Gives::From {
                t: Box::new(d.triggers.get(n)?.clone()),
                home: W4cHome { face, n: n as u16 },
                live: false,
            }))
        })
        .collect()
}

/// A mana ability of one effect of this lane.
fn mana_ability(cost: ManaCost, tap: bool, e: W4cBorrowEffect) -> Activated {
    Activated {
        mana: cost,
        tap,
        ability: Ability::new(Vec::new(), vec![Effect::LaneW4cBorrow(e)]),
        ..Activated::default()
    }
}

/// The mana abilities of `d` that are fields of its definition.
fn lend_mana(d: &CardDef, home: Option<W4cFace>, terms: Terms, v: &mut Vec<Arc<W4cP2Gives>>) {
    if let Some((cost, outs)) = d.paid_mana {
        let e = if d.gr_pd.commander_identity_mana {
            W4cBorrowEffect::AddCommanderIdentity
        } else {
            W4cBorrowEffect::Add(outs)
        };
        v.push(on_terms(mana_ability(cost, true, e), terms));
    }
    if let Some(colors) = d.filter_mana {
        let one = ManaSource {
            colors,
            colorless: false,
        };
        let cost = ManaCost {
            generic: 1,
            ..ManaCost::default()
        };
        let mut a = mana_ability(cost, false, W4cBorrowEffect::Add([one, ManaSource::default()]));
        a.once_each_turn = true;
        v.push(on_terms(a, terms));
    }
    let mut rest = d.clone();
    rest.paid_mana = None;
    rest.filter_mana = None;
    rest.gr_pd.commander_identity_mana = false;
    // What names a linked ability's choice or card: nothing here.
    if d.mana_of_chosen_color
        || d.mana_ext.choose_basic_land_type
        || d.mana_ext.mana_imprinted_colors
        || d.lp_r.mana_only_monocolored_chosen_color
    {
        return;
    }
    if d.any_color_for_chosen_type {
        rest.any_color_for_chosen_type = false; // only its {C}
        rest.chosen_type_mana_uncounterable = false;
    }
    if let Some(c) = rest.thriving_color.take() {
        rest.mana = Some(ManaSource::of(&[c]));
    }
    rest.zones.mana_two_if_imprinted = false; // Ugin's Labyrinth: its {C}
    rest.gr_pc.mana_of_exiled_colors = false; // Pit of Offerings: its {C}
    let own = d.mana.unwrap_or_default();
    let n = d.mana_amount.max(1);
    let restricted =
        |v: &mut Vec<Arc<W4cP2Gives>>, colors: [bool; 5], n: u8, use_: W4cBorrowUse, lands: u8| {
            let several = colors.iter().filter(|&&c| c).count() > 1;
            // "Two mana of any one color": an ability for each color.
            let masks: Vec<[bool; 5]> = if n > 1 && several {
                (0..5)
                    .filter(|&c| colors[c])
                    .map(|c| std::array::from_fn(|k| k == c))
                    .collect()
            } else {
                vec![colors]
            };
            let shared = (masks.len() > 1).then(|| W4cShared::at(v.len()));
            for colors in masks {
                let e = W4cBorrowEffect::Restricted {
                    colors,
                    n,
                    use_,
                    lands,
                };
                let a = mana_ability(ManaCost::default(), true, e);
                v.push(on_shared_terms(a, terms, shared));
            }
        };
    const ANY: [bool; 5] = [true; 5];
    // All its mana is restricted.
    let only = if d.mana_only_for_creatures {
        Some(W4cBorrowUse::CreatureSpell)
    } else if let Some(s) = d.mana_only_for_subtype {
        Some(W4cBorrowUse::SubtypeSpell(s))
    } else if d.zones.mana_not_for_nonartifact_spells {
        Some(W4cBorrowUse::NotNonartifactSpell)
    } else if d.lp_f.mana_only_aura_equipment {
        Some(W4cBorrowUse::AuraOrEquipmentSpell)
    } else {
        d.lp_pb.mana_only_for.map(W4cBorrowUse::Only)
    };
    if let Some(use_) = only {
        if !d.lp_pb.mana_per_counter {
            restricted(v, own.colors, n, use_, 0);
        }
        return;
    }
    // More than what anything may be paid with.
    if d.plaza_mana || d.any_color_for_legendary {
        restricted(v, ANY, 1, W4cBorrowUse::LegendarySpell, 0);
    }
    if d.any_color_for_dragon_or_omen {
        restricted(v, ANY, 1, W4cBorrowUse::DragonOrOmenSpell, 0);
    }
    if let Some(s) = d.mana_ext.any_color_for_subtype_creature {
        restricted(v, ANY, 1, W4cBorrowUse::SubtypeCreatureSpell(s), 0);
    }
    if let Some(s) = d.lp_pb.any_color_for_subtype {
        restricted(v, ANY, 1, W4cBorrowUse::SubtypeSpellOrAbility(s), 0);
    }
    if d.mana_ext.colorless_eldrazi_amount > 1 {
        let n = d.mana_ext.colorless_eldrazi_amount;
        restricted(v, [false; 5], n, W4cBorrowUse::ColorlessEldrazi, 0);
    }
    if let Some((n, lands)) = d.mana_ext.colorless_spell_amount_with_lands {
        restricted(v, [false; 5], n, W4cBorrowUse::ColorlessSpell, lands);
    }
    rest.any_color_for_legendary = false;
    rest.any_color_for_dragon_or_omen = false;
    rest.mana_ext.any_color_for_subtype_creature = None;
    rest.lp_pb.any_color_for_subtype = None;
    rest.mana_ext.colorless_eldrazi_amount = 0;
    rest.mana_ext.colorless_spell_amount_with_lands = None;
    if plain_mana(&rest) {
        if let Some(source) = rest.mana {
            v.push(Arc::new(W4cP2Gives::Mana { source, amount: n }));
        }
        return;
    }
    let Some(face) = home else { return };
    // "X mana of any one color" is one ability; "{T}: Add {U}. This deals 1 damage to you." isn't
    // the same one as "{T}: Add {W}.".
    let colors = (rest.mana_ext.pain_colors == [false; 5]).then(|| W4cShared::at(v.len()));
    let mut tap = |mana: W4cTapFor, shared: Option<W4cShared>| {
        let e = W4cBorrowEffect::TapAs { face, mana };
        // The tap, and everything else it costs, is in `Game::tap_for_mana`.
        let a = mana_ability(ManaCost::default(), false, e);
        v.push(on_shared_terms(a, terms, shared));
    };
    let m = &rest.mana_ext;
    let costly_colors = rest.pain_colored
        || m.colored_life_cost
        || m.colored_removes_kind_counter
        || m.colored_gives_opponent_life;
    let many = n > 1
        || rest.mana_per_subtype.is_some()
        || rest.mana_equal_power
        || rest.ferocious_mana_amount > 0
        || rest.mana_per_creature
        || rest.mana_per_enchantment
        || m.mana_per_kind_counter
        || rest.zones.mana_per_subtype_with_artifacts.is_some()
        || rest.lp_pd.mana_greatest_power_entered_this_turn
        || rest.lp_pd.mana_two_if_modified
        || rest.lp_pb.mana_per_counter;
    let one_kind = own.colors.iter().filter(|&&c| c).count() + own.colorless as usize <= 1;
    if m.pain_colors != [false; 5] || (many && !one_kind) {
        if own.colorless {
            tap(W4cTapFor::Colorless, None);
        }
        for c in (0..5).filter(|&c| own.colors[c as usize]) {
            tap(W4cTapFor::One(c), colors);
        }
    } else if costly_colors {
        if own.colorless {
            tap(W4cTapFor::Colorless, None);
        }
        tap(W4cTapFor::Colored, None);
        if let Some(c) = rest.gr_pd.charge_free_color {
            tap(W4cTapFor::One(c), None); // a Vivid land's own color needs no counter
        }
    } else {
        tap(W4cTapFor::All, None);
    }
}

/// `to` with the mana ability of `from`: every field `Game::single_sources`, `Game::untapped_sources`
/// and `Game::tap_for_mana` read from the source's own definition.
fn with_mana_of(to: &CardDef, from: &CardDef) -> CardDef {
    let mut e = to.clone();
    macro_rules! take {
        ($($($f:ident).+),* $(,)?) => { $( e.$($f).+.clone_from(&from.$($f).+); )* };
    }
    take!(
        mana,
        mana_amount,
        sac_for_mana,
        filter_mana,
        vivid_mana,
        mana_only_for_subtype,
        any_color_for_chosen_type,
        mana_of_chosen_color,
        mana_per_subtype,
        mana_only_if_you_control,
        mana_equal_power,
        mana_only_for_creatures,
        mana_taps_creature,
        any_color_for_dragon_or_omen,
        mana_commander_identity,
        mana_opponent_land_colors,
        pain_colored,
        thriving_color,
        paid_mana,
        colored_mana_only_if_you_control,
        mana_tap_damage,
        mana_tap_life,
        extra_color_if_you_control,
        mana_own_land_colors,
        ferocious_mana_amount,
        any_color_for_legendary,
        plaza_mana,
        mana_legendary_colors,
        mana_per_creature,
        mana_only_with_lands,
        mana_per_enchantment,
        chosen_type_mana_uncounterable,
        mana_ext.sac_mana_no_tap,
        mana_ext.colored_gives_opponent_life,
        mana_ext.pain_colors,
        mana_ext.mana_life_cost,
        mana_ext.tron_amount,
        mana_ext.colors_if_you_control,
        mana_ext.colorless_eldrazi_amount,
        mana_ext.mana_per_kind_counter,
        mana_ext.colorless_spell_amount_with_lands,
        mana_ext.colored_life_cost,
        mana_ext.colored_only_with_artifact,
        mana_ext.colored_removes_kind_counter,
        mana_ext.scry_if_commander_type_creature,
        mana_ext.mana_imprinted_colors,
        mana_ext.counter_mana_no_tap,
        mana_ext.any_color_with_kind_counter,
        mana_ext.any_color_for_subtype_creature,
        mana_ext.mana_min_kind_counters,
        mana_ext.choose_basic_land_type,
        mana_ext.mana_only_if_graveyard_subtype,
        zones.mana_per_subtype_with_artifacts,
        zones.mana_not_for_nonartifact_spells,
        zones.mana_two_if_imprinted,
        lp_r.mana_only_monocolored_chosen_color,
        lp_f.mana_only_aura_equipment,
        lp_pa.mana_uncounterable_instant_sorcery,
        lp_pa.color_of_your_permanents_mana,
        lp_pa.any_color_if_entered_this_turn,
        lp_pa.tap_damage_unless_subtype,
        lp_pd.mana_greatest_power_entered_this_turn,
        lp_pd.mana_two_if_modified,
        lp_pb.mana_only_for,
        lp_pb.mana_gate_types,
        lp_pb.mana_per_counter,
        lp_gu.black_instead_if_land_played,
        gr_pd.commander_identity_mana,
        gr_pd.charge_free_color,
        gr_pc.mana_only_with_artifacts,
        gr_pc.mana_of_exiled_colors,
    );
    e
}

// ---- The order of the borrowing effects ----

/// One static borrowing effect.
struct Borrowing {
    lender: ObjId,
    /// Its timestamp.
    time: u32,
    what: W4cBorrow,
    to: Vec<ObjId>,
    from: Vec<ObjId>,
}

/// Which of `left` applies next (CR 613.7, 613.8): the oldest that depends on no other but in a circle.
/// `deps` lists, for each effect, those it depends on.
fn next_effect(times: &[u32], deps: &[Vec<usize>]) -> usize {
    let n = times.len();
    // `reach[i]`: what effect `i` depends on, at however many removes.
    let reach: Vec<Vec<bool>> = (0..n)
        .map(|i| {
            let mut seen = vec![false; n];
            let mut todo = deps[i].clone();
            while let Some(j) = todo.pop() {
                if !seen[j] {
                    seen[j] = true;
                    todo.extend(&deps[j]);
                }
            }
            seen
        })
        .collect();
    let free = |&i: &usize| (0..n).all(|j| !reach[i][j] || reach[j][i]);
    (0..n)
        .filter(free)
        .min_by_key(|&i| (times[i], i))
        .expect("a circle nothing outside it holds up")
}

/// What an object has been given and has borrowed.
#[derive(Default)]
struct Has {
    activated: Vec<Arc<W4cP2Gives>>,
    triggers: Vec<Arc<W4cP2Gives>>,
    loyalty: Vec<Arc<W4cP2Gives>>,
    /// Its mana ability with those it was given joined in.
    mana: Option<(ManaSource, u8)>,
}

impl From<Wanted> for Has {
    fn from(w: Wanted) -> Has {
        Has {
            activated: w.activated,
            triggers: w.triggers,
            loyalty: w.loyalty,
            mana: w.mana,
        }
    }
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cb_note_def(&mut self, def: usize) {
        let defs = Arc::clone(&self.defs);
        let d = &defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let ext = &f.mana_ext.w4c_borrow;
            if *ext != W4cBorrowExt::default() {
                self.w4cb.on = true;
                self.w4cp2.on = true; // what gives the abilities
                self.w4cb.any_color_seen |= ext.any_color_for != W4cAnyColorFor::None;
            }
        }
    }

    // ---- Who borrows what ----

    /// Adds to `all` what each object borrows now. `granters`: lane p2's.
    pub(super) fn w4cb_borrow(&mut self, granters: &[ObjId], all: &mut [(ObjId, Wanted)]) {
        let mut left: Vec<Borrowing> = Vec::new();
        for &g in &self.battlefield {
            let borrows = &self.w4cp2_base(g).mana_ext.w4c_borrow.borrows;
            if borrows.is_empty() || self.w4cp2_losses(g).1 {
                continue;
            }
            for &what in borrows {
                let (to, from) = (self.w4cb_to(g, what.who), self.w4cb_from(g, what.from));
                if !to.is_empty() && !from.is_empty() {
                    left.push(Borrowing {
                        lender: g,
                        time: self.w4cp2_time(self.w4cp2_static(g)),
                        what,
                        to,
                        from,
                    });
                }
            }
        }
        let mut lent: BTreeMap<ObjId, Vec<(Arc<W4cP2Gives>, u32)>> = BTreeMap::new();
        while !left.is_empty() {
            let times: Vec<u32> = left.iter().map(|b| b.time).collect();
            let deps: Vec<Vec<usize>> = left
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    (0..left.len())
                        .filter(|&j| j != i && left[j].to.iter().any(|x| a.from.contains(x)))
                        .collect()
                })
                .collect();
            let b = left.remove(next_effect(&times, &deps));
            let terms = Terms {
                triggers: b.what.triggers,
                each_turn: b.what.once_each_turn,
                any_color: b.what.any_color,
            };
            for &s in &b.from {
                self.w4cb_remember(s, terms);
                let abilities = if b.what.from == W4cBorrowFrom::OtherPlaneswalkersLoyalty {
                    self.w4cb_loyalty_of(granters, s, &lent)
                } else {
                    let has = self.w4cb_has(granters, s, &lent);
                    self.w4cb_abilities(s, terms, has)
                };
                for &x in b.to.iter().filter(|&&x| x != s) {
                    let to = lent.entry(x).or_default();
                    to.extend(abilities.iter().map(|a| (a.clone(), b.time)));
                }
            }
            debug_assert!(self.obj(b.lender).zone == Zone::Battlefield);
        }
        for (x, borrowed) in lent {
            if let Some(e) = all.iter_mut().find(|e| e.0 == x) {
                e.1 = self.w4cp2_wanted_with(granters, x, &borrowed);
            }
        }
    }

    fn w4cb_to(&self, g: ObjId, who: W4cBorrowWho) -> Vec<ObjId> {
        let (who, counter) = match who {
            W4cBorrowWho::This => return vec![g],
            W4cBorrowWho::Each(who) => (who, false),
            W4cBorrowWho::EachWithPlusCounter(who) => (who, true),
        };
        let p = self.obj(g).controller;
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| self.w4cp2_is(who, p, g, x) && (!counter || self.obj(x).counters > 0))
            .collect()
    }

    fn w4cb_is(&self, c: ObjId, card: W4cBorrowCard) -> bool {
        let t = self.def_of(c).types;
        !self.obj(c).face_down
            && match card {
                W4cBorrowCard::Any => true,
                W4cBorrowCard::Artifact => t.artifact,
                W4cBorrowCard::Creature => t.creature,
                W4cBorrowCard::Land => t.land,
                W4cBorrowCard::Subtype(s) => self.has_subtype(c, s),
            }
    }

    fn w4cb_from(&self, g: ObjId, from: W4cBorrowFrom) -> Vec<ObjId> {
        let o = self.obj(g);
        let p = o.controller;
        match from {
            W4cBorrowFrom::Lands => self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.types_of(x).land)
                .collect(),
            W4cBorrowFrom::YourCreaturesOtherName => {
                let name = &self.w4cp2_base(g).name;
                self.creatures(p)
                    .filter(|&x| self.w4cp2_base(x).name != *name)
                    .collect()
            }
            W4cBorrowFrom::OpponentsCreatures => self.opponents(p).flat_map(|q| self.creatures(q)).collect(),
            W4cBorrowFrom::ExiledWith(card) => self
                .w4cb_exiled_with((g, o.zcc))
                .into_iter()
                .filter(|&c| self.w4cb_is(c, card))
                .collect(),
            W4cBorrowFrom::YourGraveyard(card) => self.players[p]
                .graveyard
                .iter()
                .copied()
                .filter(|&c| self.w4cb_is(c, card))
                .collect(),
            W4cBorrowFrom::ExiledWithCounter { counter, you_own } => self
                .w4cb
                .counters
                .iter()
                .filter(|e| e.2 == counter && self.w4cb_exiled(e.0, e.1))
                .map(|e| e.0)
                .filter(|&c| self.w4cb_is(c, W4cBorrowCard::Any) && (!you_own || self.obj(c).owner == p))
                .collect(),
            W4cBorrowFrom::Linked => self
                .w4cb_linked(g)
                .into_iter()
                .filter(|&c| self.w4cb_is(c, W4cBorrowCard::Any))
                .collect(),
            W4cBorrowFrom::OtherPlaneswalkersLoyalty => self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| x != g && self.types_of(x).planeswalker)
                .collect(),
            W4cBorrowFrom::LibraryTop(card) => self.players[p]
                .library
                .last()
                .copied()
                .filter(|&c| self.w4cb_is(c, card))
                .into_iter()
                .collect(),
        }
    }

    fn w4cb_exiled(&self, c: ObjId, zcc: u32) -> bool {
        self.obj(c).zone == Zone::Exile && self.obj(c).zcc == zcc
    }

    /// The cards still in exile that this permanent exiled.
    fn w4cb_exiled_with(&self, src: (ObjId, u32)) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|e| (e.0, e.1) == src && self.w4cb_exiled(e.2, e.3))
            .map(|e| e.2)
            .collect()
    }

    /// The card `g` chose last or the cards it exiled, those still in exile.
    fn w4cb_linked(&self, g: ObjId) -> Vec<ObjId> {
        let zcc = self.obj(g).zcc;
        let linked = self.w4cb.linked.iter();
        linked
            .filter(|e| (e.0, e.1) == (g, zcc) && self.w4cb_exiled(e.2, e.3))
            .map(|e| e.2)
            .collect()
    }

    // ---- What an object lends ----

    /// The card and face `s` is; none if it's face down (it has no abilities).
    fn w4cb_face(&self, s: ObjId) -> Option<W4cFace> {
        let o = self.obj(s);
        let mut face = W4cFace {
            def: o.def as u32,
            form: o.w3cc.form,
            back: false,
        };
        face.back = o.transformed && self.w4cb_front(face).back.is_some();
        (!o.face_down).then_some(face)
    }

    /// Works out what `s`'s card lends on these terms, once.
    fn w4cb_remember(&mut self, s: ObjId, terms: Terms) {
        let Some(face) = self.w4cb_face(s) else {
            return;
        };
        if self.w4cb.lent.contains_key(&(face, terms)) {
            return;
        }
        let d = self.w4cp2_base(s);
        let v = lends(d, Some(face), terms, &|_| false, true);
        self.w4cb.lent.insert((face, terms), Arc::new(v));
    }

    /// What `s` has besides its own abilities, `lent` so far.
    fn w4cb_has(
        &self,
        granters: &[ObjId],
        s: ObjId,
        lent: &BTreeMap<ObjId, Vec<(Arc<W4cP2Gives>, u32)>>,
    ) -> Has {
        if self.obj(s).zone != Zone::Battlefield {
            return Has::default();
        }
        let borrowed = lent.get(&s).map_or(&[][..], Vec::as_slice);
        self.w4cp2_wanted_with(granters, s, borrowed).into()
    }

    /// The same, as it is in its changed definition.
    fn w4cb_has_now(&self, s: ObjId) -> Has {
        let Some(Some(c)) = self.w4cp2.changed.get(s.0 as usize) else {
            return Has::default();
        };
        if self.w4cp2_def(s).is_none() {
            return Has::default();
        }
        let live = |v: &[super::w4c_p2::Slot]| -> Vec<Arc<W4cP2Gives>> {
            v.iter().filter(|x| x.live).map(|x| x.gives.clone()).collect()
        };
        Has {
            activated: live(&c.activated),
            triggers: live(&c.triggers),
            loyalty: Vec::new(),
            mana: c.mana,
        }
    }

    /// All activated abilities of `s` (and triggered ones, if `terms` say so).
    fn w4cb_abilities(&self, s: ObjId, terms: Terms, has: Has) -> Vec<Arc<W4cP2Gives>> {
        let v = self.w4cb_all_abilities(s, terms, has);
        match terms.each_turn {
            true => self.w4cb_limited(s, terms, v),
            false => v,
        }
    }

    /// "You may activate each of those abilities only once each turn", `v` of `s`: what has no count of
    /// its uses becomes an activated ability, and one ability lent as several has one limit.
    fn w4cb_limited(&self, s: ObjId, terms: Terms, v: Vec<Arc<W4cP2Gives>>) -> Vec<Arc<W4cP2Gives>> {
        let card = (s, self.obj(s).zcc);
        let mut out = Vec::new();
        for (first, g) in v.into_iter().enumerate() {
            match &*g {
                W4cP2Gives::Mana { source, amount } => {
                    // "{T}: Add {C}." and "{T}: Add one mana of any color." are two abilities.
                    let colors = Some(W4cShared { card, first });
                    for g in mana_as_activated(*source, *amount) {
                        let W4cP2Gives::Activated(a) = &*g else { continue };
                        let colorless = matches!(a.ability.effects.first(), Some(Effect::AddColorless(_)));
                        let shared = colors.filter(|_| !colorless);
                        out.push(on_shared_terms((**a).clone(), terms, shared));
                    }
                }
                W4cP2Gives::Activated(a) if a.w4c_borrow.shared.is_some() => {
                    let mut a = (**a).clone();
                    a.w4c_borrow.shared = a.w4c_borrow.shared.map(|s| W4cShared { card, ..s });
                    out.push(W4cP2Gives::activated(a));
                }
                _ => out.push(g),
            }
        }
        out
    }

    fn w4cb_all_abilities(&self, s: ObjId, terms: Terms, has: Has) -> Vec<Arc<W4cP2Gives>> {
        let d = self.w4cp2_base(s);
        let there = self.obj(s).zone == Zone::Battlefield;
        let lost = there && self.w4cp2_losses(s).1;
        let own_mana = has.mana.is_none();
        let mut v: Vec<Arc<W4cP2Gives>> = Vec::new();
        if !lost {
            let chapters = &d.subsystems;
            let by_chapter = !chapters.chapter_activated.is_empty() || chapters.chapter_mana.is_some();
            let face = self.w4cb_face(s);
            match face.and_then(|face| self.w4cb.lent.get(&(face, terms))) {
                Some(known) if own_mana && !by_chapter => v.extend(known.iter().cloned()),
                _ => {
                    // Urza's Saga has what its chapters gave it; as a card, nothing.
                    let skip = |n: usize| {
                        let listed = chapters.chapter_activated.iter().any(|c| c.1 == n);
                        listed && !(there && !self.lacks_chapter_activated(s, n))
                    };
                    let mana = own_mana
                        && (chapters.chapter_mana.is_none() || (there && !self.lacks_chapter_mana(s)));
                    v = lends(d, face, terms, &skip, mana);
                }
            }
        }
        if !there {
            return v;
        }
        for g in &has.activated {
            if let W4cP2Gives::Activated(a) = &**g {
                v.push(on_terms((**a).clone(), terms));
            }
        }
        for g in has.triggers {
            let part = matches!(&*g, W4cP2Gives::From { t, live, .. } if !live || while_animated(t));
            if part || terms.triggers {
                v.push(g);
            }
        }
        if let Some((source, amount)) = has.mana {
            v.push(Arc::new(W4cP2Gives::Mana { source, amount }));
        }
        let given = self
            .kept_activated(s)
            .chain(self.borrowed_activated(s))
            .chain(self.granted_fight_of(s))
            .chain(self.soulbond_granted_of(s));
        for a in given {
            if !a.from_graveyard && !a.granted_to_attached {
                v.push(on_terms(a.clone(), terms));
            }
        }
        for a in self.w3ce_granted_of(s) {
            if !a.from_graveyard {
                v.push(on_terms(a.clone(), terms));
            }
        }
        self.w4cb_given_mana(s, lost, terms, &mut v);
        v
    }

    /// The mana abilities `s` has from other permanents of earlier lanes, as `Game::single_sources`
    /// finds them.
    fn w4cb_given_mana(&self, s: ObjId, lost: bool, terms: Terms, v: &mut Vec<Arc<W4cP2Gives>>) {
        use crate::Color;
        let one = |m: ManaSource, amount: u8| Arc::new(W4cP2Gives::Mana { source: m, amount });
        let color = |c: Color| one(ManaSource::of(&[c]), 1);
        let any = || one(ManaSource::of(&Color::ALL), 1);
        let p = self.obj(s).controller;
        let t = self.types_of(s);
        if self.toxic_land(s) {
            v.push(any()); // Toxicrene
            return;
        }
        if self.blood_mooned(s) {
            v.push(color(Color::Red));
            if self.urborged(s) {
                v.push(color(Color::Black));
            }
            return;
        }
        if self.treasure_form(s) || (self.grpd.on && self.grpd_food_mana(s)) {
            v.push(on_terms(
                Activated {
                    tap: true,
                    sacrifice_self: true,
                    ability: Ability::new(Vec::new(), vec![Effect::AddManaAnyColor]),
                    ..Activated::default()
                },
                terms,
            ));
        }
        if lost {
            // Imprisoned in the Moon's {C}, Song of the Dryads' {G}.
            if let Some(land) = self.attached_static(s).filter(|a| a.becomes_land) {
                let basic = LAND_TYPES.iter().position(|&b| land.subtype == Some(b));
                v.push(basic.map_or_else(
                    || {
                        one(
                            ManaSource {
                                colorless: true,
                                ..ManaSource::default()
                            },
                            1,
                        )
                    },
                    |c| color(Color::ALL[c]),
                ));
            }
            return;
        }
        if t.land {
            let all = self
                .permanents(p)
                .any(|x| self.def_of(x).mana_ext.lands_tap_any_color && !self.lost_abilities(x))
                || self.lppb_lands_any_color(p)
                || (!self.lppa.watch.is_empty() && self.lppa_lands_any_color(p))
                || self.every_basic_type(s)
                || (self.grpd.on && self.grpd_land_any_color(s));
            if all {
                v.push(any());
            }
            if self.urborged(s) {
                v.push(color(Color::Black));
            }
            if self.liliana_swamp(p, s) {
                v.push(one(ManaSource::of(&[Color::Black]), 4));
            }
        }
        if self.forest_granted(p, s) {
            v.push(color(Color::Green));
        }
        if self.def_of(s).mana.is_some() {
            return; // as `Game::single_sources`: these are read only without a mana ability of its own
        }
        let yours = |f: &dyn Fn(&CardDef) -> bool| {
            self.permanents(p)
                .any(|x| f(self.def_of(x)) && !self.lost_abilities(x))
        };
        if (t.creature && yours(&|d| d.creatures_tap_any_color))
            || (t.creature && self.grpc.on && self.grpc11_mantled(s))
            || self.lpb_token_taps_any_color(p, s)
        {
            v.push(any());
        }
        if let Some(m) = self.lppb_granted_mana(p, s) {
            v.push(one(m, 1));
        }
        if self.taps_for_two_green_granted(p, s) {
            v.push(one(ManaSource::of(&[Color::Green]), 2));
        }
        let green = (self.is_token(s) && yours(&|d| d.tokens_tap_for_green))
            || yours(&|d| {
                d.your_subtypes_tap_for_green
                    .iter()
                    .any(|x| self.has_subtype(s, x))
            })
            || (t.creature && self.has_counter(s) && yours(&|d| d.counter_creatures_tap_for_green));
        if green {
            v.push(color(Color::Green));
        }
    }

    /// All loyalty abilities of planeswalker `s`.
    fn w4cb_loyalty_of(
        &self,
        granters: &[ObjId],
        s: ObjId,
        lent: &BTreeMap<ObjId, Vec<(Arc<W4cP2Gives>, u32)>>,
    ) -> Vec<Arc<W4cP2Gives>> {
        let d = self.w4cp2_base(s);
        let face = self.w4cb_face(s);
        let mut v = Vec::new();
        let mut named = Vec::new();
        if !self.w4cp2_losses(s).1 {
            for (n, (cost, a)) in d.loyalty_abilities.iter().enumerate() {
                let Some(numbers) = trigger_numbers(a) else {
                    continue;
                };
                let home = face
                    .filter(|_| !numbers.is_empty())
                    .map(|face| W4cHome { face, n: n as u16 });
                if home.is_none() && !numbers.is_empty() {
                    continue;
                }
                named.extend(numbers);
                v.push(Arc::new(W4cP2Gives::Loyalty {
                    cost: *cost,
                    ability: Box::new(a.clone()),
                    home,
                }));
            }
        }
        v.extend(named_triggers(d, face, named, &[]));
        let has = self.w4cb_has(granters, s, lent);
        v.extend(has.loyalty);
        v.extend(
            has.triggers
                .into_iter()
                .filter(|g| matches!(&**g, W4cP2Gives::From { live: false, .. })),
        );
        // Ichormoon Gauntlet: "Planeswalkers you control have ..."
        for x in self.permanents(self.obj(s).controller) {
            if !self.lost_abilities(x) {
                for (cost, a) in &self.def_of(x).your_planeswalkers_have_loyalty {
                    v.push(Arc::new(W4cP2Gives::Loyalty {
                        cost: *cost,
                        ability: Box::new(a.clone()),
                        home: None,
                    }));
                }
            }
        }
        v
    }

    // ---- Using them ----

    /// The definition and number to look under for what's kept beside ability `n` of `id`: those of the
    /// card it's borrowed from. An ability given by anything else has nothing kept.
    pub(super) fn w4cb_home(&self, id: ObjId, n: usize) -> (&CardDef, usize) {
        let d = self.def_of(id);
        if !self.w4cb.on || n < self.w4cp2_base(id).activated.len() {
            return (d, n);
        }
        match d.activated.get(n).map(|a| a.w4c_borrow.home) {
            Some(Some(h)) => (self.w4cb_face_def(h.face), h.n as usize),
            Some(None) => {
                static NOTHING: OnceLock<CardDef> = OnceLock::new();
                (NOTHING.get_or_init(CardDef::default), n)
            }
            None => (d, n),
        }
    }

    /// The definition to look in for what's kept beside `a`, an ability of `id`.
    pub(super) fn w4cb_home_of(&self, id: ObjId, a: &Activated) -> &CardDef {
        match a.w4c_borrow.home {
            Some(h) => self.w4cb_face_def(h.face),
            None => self.def_of(id),
        }
    }

    /// Whether `id` can be attached to something (CR 301.5, 301.6, 303.4).
    pub(super) fn w4cb_can_attach(&self, id: ObjId) -> bool {
        !self.w4cb.on
            || ["Equipment", "Aura", "Fortification"]
                .iter()
                .any(|s| self.has_subtype(id, s))
    }

    fn w4cb_front(&self, face: W4cFace) -> &CardDef {
        match face.form {
            0 => &self.defs[face.def as usize],
            form => self.w3cc_form_def(form), // a copy with exceptions (game/w3c_c.rs)
        }
    }

    fn w4cb_face_def(&self, face: W4cFace) -> &CardDef {
        let d = self.w4cb_front(face);
        d.back.as_deref().filter(|_| face.back).unwrap_or(d)
    }

    /// Whether any player may activate one of `x`'s borrowed abilities (Squallmonger's).
    pub(super) fn w4cb_any_player(&self, x: ObjId) -> bool {
        self.w4cb.on
            && self.def_of(x).activated.iter().any(|a| {
                let home = a.w4c_borrow.home;
                home.is_some_and(|h| self.w4cb_face_def(h.face).lp_pb.g13_any_player_activates)
            })
    }

    /// Whether `p` may activate ability `n` (`a`) of `id` as far as this lane knows: its limits, and
    /// whether a borrowed mana ability makes mana now.
    pub(super) fn w4cb_may(&self, p: PlayerId, id: ObjId, n: usize, a: &Activated) -> bool {
        let o = self.obj(id);
        if o.zone == Zone::Battlefield
            && o.controller != p
            && !self.w4cb_home(id, n).0.lp_pb.g13_any_player_activates
        {
            return false; // here for another ability that any player may activate
        }
        let b = &a.w4c_borrow;
        if b.limited() {
            let same = |u: &Used| u.n == n || (b.shared.is_some() && u.shared == b.shared);
            let used = |any_turn: bool| {
                let mut all = self.w4cb.used.iter();
                all.any(|u| u.by == (id, o.zcc) && same(u) && (any_turn || u.turn == self.turn))
            };
            if (b.once && used(true)) || ((b.each_turn || b.each_turn_here) && used(false)) {
                return false;
            }
        }
        match a.ability.effects.first() {
            Some(Effect::LaneW4cBorrow(W4cBorrowEffect::TapAs { face, mana })) => {
                self.w4cb_makes(p, id, *face, *mana)
            }
            Some(Effect::LaneW4cBorrow(W4cBorrowEffect::Restricted { lands, .. })) => {
                self.permanents(p).filter(|&x| self.types_of(x).land).count() >= *lands as usize
            }
            Some(Effect::LaneW4cBorrow(W4cBorrowEffect::AddCommanderIdentity)) => {
                self.grpd_palace_output(p) != ManaSource::default()
            }
            _ => true,
        }
    }

    /// The costs of ability `n` of `id` are being paid.
    pub(super) fn w4cb_paid(&mut self, id: ObjId, n: usize, a: &Activated) {
        if a.w4c_borrow.limited() {
            let mut used = std::mem::take(&mut self.w4cb.used);
            used.retain(|u| self.obj(u.by.0).zcc == u.by.1 && (u.once || u.turn == self.turn));
            self.w4cb.used = used;
            self.w4cb.used.push(Used {
                by: (id, self.obj(id).zcc),
                n,
                shared: a.w4c_borrow.shared,
                once: a.w4c_borrow.once,
                turn: self.turn,
            });
        }
    }

    /// `cost` of ability `a` of `source`, with what `p` may spend "as though it were mana of any color".
    pub(super) fn w4cb_cost(&self, p: PlayerId, source: ObjId, a: &Activated, cost: ManaCost) -> ManaCost {
        if !self.w4cb.on {
            return cost;
        }
        let of = |x: ObjId| self.def_of(x).mana_ext.w4c_borrow.any_color_for;
        let o = self.obj(source);
        let here = self.w4cb.any_color_seen && o.zone == Zone::Battlefield;
        let any = a.w4c_borrow.any_color == W4cAnyColor::Any
            || (here && of(source) == W4cAnyColorFor::This && !self.lost_abilities(source))
            || (here
                && o.controller == p
                && self.types_of(source).creature
                && self
                    .permanents(p)
                    .any(|x| of(x) == W4cAnyColorFor::YourCreatures && !self.lost_abilities(x)));
        if any {
            return Game::s13_colored_as_generic(cost);
        }
        let mut cost = cost;
        if a.w4c_borrow.any_color == W4cAnyColor::Blue {
            // Each colored pip is paid with its color or with blue.
            const BLUE: usize = crate::Color::Blue as usize;
            for c in (0..5).filter(|&c| c != BLUE) {
                cost.hybrid[crate::mana::pair_index(c, BLUE)] += cost.colored[c];
                cost.colored[c] = 0;
            }
        }
        cost
    }

    /// Idris: +X/+X.
    pub(super) fn w4cb_pt_bonus(&self, id: ObjId) -> i32 {
        if !self.w4cb.on
            || !self.def_of(id).mana_ext.w4c_borrow.plus_linked_mana_value
            || self.lost_abilities(id)
        {
            return 0;
        }
        // CR 607.3: of more than one exiled card, "the sum of the answers is used".
        let values = self.w4cb_linked(id).into_iter();
        values.map(|c| self.def_of(c).cost.mana_value() as i32).sum()
    }

    /// Whether `use_` mana may pay for `spell` (`Game::restricted_mana_ok`).
    pub(super) fn w4cb_use_ok(&self, use_: W4cBorrowUse, spell: PayFor) -> bool {
        let colorless = |x: ObjId| !self.colors_of(x).iter().any(|&b| b);
        match (use_, spell) {
            (W4cBorrowUse::CreatureSpell, PayFor::Spell(c)) => self.def_of(c).types.creature,
            (W4cBorrowUse::SubtypeSpell(s), PayFor::Spell(c)) => self.has_base_subtype(c, s),
            (W4cBorrowUse::SubtypeCreatureSpell(s), PayFor::Spell(c)) => {
                self.def_of(c).types.creature && self.has_base_subtype(c, s)
            }
            (W4cBorrowUse::SubtypeSpellOrAbility(s), PayFor::Spell(c) | PayFor::Ability(c)) => {
                self.has_subtype(c, s)
            }
            (W4cBorrowUse::LegendarySpell, PayFor::Spell(c)) => self.def_of(c).types.legendary,
            (W4cBorrowUse::DragonOrOmenSpell, PayFor::Spell(c)) => self.has_base_subtype(c, "Dragon"),
            (W4cBorrowUse::DragonOrOmenSpell, PayFor::OmenSpell(_)) => true,
            (W4cBorrowUse::AuraOrEquipmentSpell, PayFor::Spell(c)) => {
                self.has_base_subtype(c, "Aura") || self.has_base_subtype(c, "Equipment")
            }
            (W4cBorrowUse::NotNonartifactSpell, PayFor::Spell(c)) => self.def_of(c).types.artifact,
            (W4cBorrowUse::NotNonartifactSpell, PayFor::Ability(_) | PayFor::Other) => true,
            (W4cBorrowUse::ColorlessSpell, PayFor::Spell(c)) => colorless(c),
            (W4cBorrowUse::ColorlessEldrazi, PayFor::Spell(c)) => {
                colorless(c) && self.has_base_subtype(c, "Eldrazi")
            }
            (W4cBorrowUse::ColorlessEldrazi, PayFor::Ability(x)) => {
                colorless(x) && self.has_subtype(x, "Eldrazi")
            }
            (W4cBorrowUse::Only(only), _) => self.lppb_mana_use_ok(only, spell),
            _ => false,
        }
    }

    // ---- Tapping as another card (kind 3) ----

    /// The definition that stands for `id`'s while one of its borrowed mana abilities is looked at.
    pub(super) fn w4cb_probed(&self, id: ObjId) -> Option<&CardDef> {
        let k = self.w4cb.probe.0.load(Ordering::Relaxed).checked_sub(1)?;
        let f = self.w4cb.forms.get(k)?;
        (f.id == id).then_some(&*f.def)
    }

    fn w4cb_form(&self, id: ObjId, of: W4cFace) -> Option<usize> {
        self.w4cb.forms.iter().position(|f| (f.id, f.of) == (id, of))
    }

    /// Makes the [`Form`]s of the borrowers' definitions as they are now.
    pub(super) fn w4cb_make_forms(&mut self) {
        if self.w4cb.probe.0.load(Ordering::Relaxed) > 0 {
            return; // one of them is in use
        }
        let mut old = std::mem::take(&mut self.w4cb.forms);
        let mut forms: Vec<Form> = Vec::new();
        for (i, c) in self.w4cp2.changed.iter().enumerate() {
            let (id, Some(c)) = (ObjId(i as u32), c) else {
                continue;
            };
            for s in &c.activated {
                let W4cP2Gives::Activated(a) = &*s.gives else {
                    continue;
                };
                let Some(Effect::LaneW4cBorrow(W4cBorrowEffect::TapAs { face, .. })) =
                    a.ability.effects.first()
                else {
                    continue;
                };
                let of = *face;
                if forms.iter().any(|f| (f.id, f.of) == (id, of)) {
                    continue;
                }
                let same = |f: &Form| (f.id, f.of) == (id, of) && Arc::ptr_eq(&f.from, &c.def);
                forms.push(match old.iter().position(same) {
                    Some(k) => old.swap_remove(k),
                    None => Form {
                        id,
                        of,
                        from: c.def.clone(),
                        def: Arc::new(with_mana_of(&c.def, self.w4cb_face_def(of))),
                    },
                });
            }
        }
        self.w4cb.forms = forms;
    }

    /// Whether `id`, tapped as the card `of`, would make that mana now.
    fn w4cb_makes(&self, p: PlayerId, id: ObjId, of: W4cFace, mana: W4cTapFor) -> bool {
        let Some(k) = self.w4cb_form(id, of) else {
            return false;
        };
        let e = &self.w4cb.forms[k].def.mana_ext;
        if self.obj(id).tapped && !e.sac_mana_no_tap && !e.counter_mana_no_tap {
            return false;
        }
        let probe = &self.w4cb.probe.0;
        let before = probe.swap(k + 1, Ordering::Relaxed);
        // Not the memo of `source_memo`: that is what the borrower makes as itself.
        let made = self.untapped_sources_uncached(p);
        probe.store(before, Ordering::Relaxed);
        let made = made.into_iter().find(|s| s.0 == id).map(|s| s.1);
        made.is_some_and(|m| match mana {
            W4cTapFor::All => m.colorless || m.colors.iter().any(|&c| c),
            W4cTapFor::Colorless => m.colorless,
            W4cTapFor::Colored => m.colors.iter().any(|&c| c),
            W4cTapFor::One(c) => m.colors[c as usize],
        })
    }

    // ---- Effects ----

    pub(super) fn w4cb_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cBorrowEffect) {
        let p = item.controller;
        let src = (item.source, item.source_zcc.unwrap_or(self.obj(item.source).zcc));
        match e {
            W4cBorrowEffect::Gain {
                to,
                of,
                any_color,
                until,
            } => {
                let of = match of {
                    W4cBorrowOf::Slot(n) => Game::slot_object(item, legal, n),
                    W4cBorrowOf::Extra => item.extra,
                };
                let Some(of) = of else { return };
                let terms = Terms {
                    any_color,
                    ..Terms::default()
                };
                self.w4cb_remember(of, terms);
                let gives = self.w4cb_abilities(of, terms, self.w4cb_has_now(of));
                let time = self.w4cp2_tick();
                for x in self.w4cp2_to(item, legal, to) {
                    for g in &gives {
                        self.w4cp2_give(x, g.clone(), until, p, time);
                    }
                }
            }
            W4cBorrowEffect::ExileSlots { counter } => {
                for n in 0..item.targets.len() as u8 {
                    if let Some(c) = Game::slot_object(item, legal, n) {
                        self.w4cb_exile(src, c, counter);
                    }
                }
            }
            W4cBorrowEffect::ExileThenIfCreature { trigger } => {
                let Some(c) = Game::slot_object(item, legal, 0) else {
                    return;
                };
                if self.w4cb_exile(src, c, None) && self.def_of(c).types.creature {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(trigger),
                        ..Game::casting(item.source, p)
                    });
                }
            }
            W4cBorrowEffect::MayExileFromHandOrGraveyard { counter } => {
                let cards = self.players[p].hand.iter().chain(&self.players[p].graveyard);
                let cards = cards
                    .copied()
                    .filter(|&c| self.def_of(c).types.artifact || self.def_of(c).types.creature)
                    .collect();
                self.w4cb_ask(
                    p,
                    W4cBorrowAsk::ExileFromHandOrGraveyard,
                    src,
                    Some(counter),
                    cards,
                );
            }
            W4cBorrowEffect::MayExileExtra => {
                // Not if it has left that graveyard since, even if it's back (CR 400.7).
                let died = item.extra.filter(|&c| {
                    self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc as i32 == item.amount
                });
                let cards = died.into_iter().collect();
                self.w4cb_ask(p, W4cBorrowAsk::ExileDied, src, None, cards);
            }
            W4cBorrowEffect::ChooseExiledCreature => {
                let mut cards = self.w4cb_exiled_with(src);
                cards.retain(|&c| self.w4cb_is(c, W4cBorrowCard::Creature));
                self.w4cb_ask(p, W4cBorrowAsk::ExiledCreature, src, None, cards);
            }
            W4cBorrowEffect::ExileYourArtifactUntilLeaves => {
                // CR 610.3b: nothing is exiled if it has left already.
                if self.still_same_source(item) && self.obj(src.0).zone == Zone::Battlefield {
                    let cards = self
                        .permanents(p)
                        .filter(|&x| x != src.0 && self.types_of(x).artifact)
                        .collect();
                    self.w4cb_ask(p, W4cBorrowAsk::YourArtifact, src, None, cards);
                }
            }
            W4cBorrowEffect::EachOpponentExilesHandOrPermanent => {
                // CR 101.4: the active player first, whoever has the ability.
                let players = self.apnap().filter(|&q| q != p).collect();
                self.w4cb_exile_next(src, players, Vec::new());
            }
            W4cBorrowEffect::OpponentsWithoutLegendaryLose => {
                for q in self.opponents(p) {
                    let safe = self.permanents(q).any(|x| {
                        let t = self.types_of(x);
                        t.legendary && (t.creature || t.planeswalker)
                    });
                    // CR 104.3e. As `W4cP2Effect::LoseGame`.
                    if !safe && !self.g5_cant_lose(q) {
                        self.players[q].lost = true;
                    }
                }
            }
            W4cBorrowEffect::TapAs { face, mana } => {
                if let Some(k) = self.w4cb_form(item.source, face) {
                    let before = self.w4cb.probe.0.swap(k + 1, Ordering::Relaxed);
                    self.tap_for_mana_now(p, item.source, mana.code());
                    self.w4cb.probe.0.store(before, Ordering::Relaxed);
                }
            }
            W4cBorrowEffect::Add(outs) => {
                let made = outs.into_iter().filter(|m| *m != ManaSource::default());
                self.players[p].pool.extend(made);
            }
            W4cBorrowEffect::AddCommanderIdentity => {
                let m = self.grpd_palace_output(p);
                if m != ManaSource::default() {
                    self.players[p].pool.push(m);
                }
            }
            W4cBorrowEffect::Restricted { colors, n, use_, .. } => {
                self.add_restricted_mana(p, RestrictedManaUse::W4cBorrow(use_), colors, n as u32);
            }
        }
    }

    /// The triggers from `before` on are about `id`, which died: the card, and its zone-change count in
    /// the graveyard as their amount.
    pub(super) fn w4cb_died(&mut self, before: usize, id: ObjId) {
        let zcc = self.obj(id).zcc as i32;
        for t in &mut self.triggered[before..] {
            t.extra = Some(id);
            t.amount = zcc;
        }
    }

    /// Forgets the counters and links of cards that have left exile, and the links of permanents that
    /// have left the battlefield (CR 400.7): nothing finds them again.
    fn w4cb_prune(&mut self) {
        let mut counters = std::mem::take(&mut self.w4cb.counters);
        counters.retain(|e| self.w4cb_exiled(e.0, e.1));
        self.w4cb.counters = counters;
        let mut linked = std::mem::take(&mut self.w4cb.linked);
        linked.retain(|e| self.obj(e.0).zcc == e.1 && self.w4cb_exiled(e.2, e.3));
        self.w4cb.linked = linked;
    }

    /// How many limited abilities used, counters and links are remembered (tests).
    pub fn w4cb_remembered(&self) -> [usize; 3] {
        let b = &self.w4cb;
        [b.used.len(), b.counters.len(), b.linked.len()]
    }

    /// Exiles `c` with `src`, with a `counter` on it. Whether it went there.
    fn w4cb_exile(&mut self, src: (ObjId, u32), c: ObjId, counter: Option<&'static str>) -> bool {
        self.move_to(c, Zone::Exile);
        if self.obj(c).zone != Zone::Exile || self.is_token(c) {
            return false;
        }
        let zcc = self.obj(c).zcc;
        self.exiled_with.push((src.0, src.1, c, zcc));
        if let Some(counter) = counter {
            self.w4cb_prune();
            self.w4cb.counters.push((c, zcc, counter));
        }
        true
    }

    fn w4cb_ask(
        &mut self,
        player: PlayerId,
        ask: W4cBorrowAsk,
        src: (ObjId, u32),
        counter: Option<&'static str>,
        cards: Vec<ObjId>,
    ) {
        if cards.is_empty() {
            return;
        }
        let cards = cards.into_iter().map(|c| (c, self.obj(c).zcc)).collect();
        self.w4cb.asking = Some(Asking {
            ask,
            src,
            counter,
            cards,
            players: Vec::new(),
            chosen: Vec::new(),
        });
        self.ask(
            player,
            Decision::LpPbAsk {
                source: src.0,
                player,
                why: LpPbWhy::W4cBorrow(ask),
            },
        );
    }

    /// The next of `players` chooses what to exile; after the last, all of it is exiled.
    fn w4cb_exile_next(&mut self, src: (ObjId, u32), mut players: Vec<PlayerId>, chosen: Vec<ObjId>) {
        while !players.is_empty() {
            let q = players.remove(0);
            let cards: Vec<ObjId> = self.players[q]
                .hand
                .iter()
                .copied()
                .chain(self.permanents(q))
                .collect();
            if !cards.is_empty() {
                self.w4cb_ask(q, W4cBorrowAsk::HandOrPermanent, src, None, cards);
                if let Some(k) = &mut self.w4cb.asking {
                    k.players = players;
                    k.chosen = chosen;
                }
                return;
            }
        }
        for c in chosen {
            self.move_to(c, Zone::Exile);
        }
    }

    /// `LpPbWhy::W4cBorrow`'s answers.
    pub(super) fn w4cb_legal(&self) -> Vec<Action> {
        let Some(k) = &self.w4cb.asking else {
            return vec![Action::No];
        };
        let there = k.cards.iter().filter(|c| self.obj(c.0).zcc == c.1);
        let mut v: Vec<Action> = there.map(|c| Action::Pick(c.0)).collect();
        let may = matches!(
            k.ask,
            W4cBorrowAsk::ExileFromHandOrGraveyard | W4cBorrowAsk::ExileDied
        );
        if may || v.is_empty() {
            v.push(Action::No);
        }
        v
    }

    pub(super) fn w4cb_decide(&mut self, a: Action) {
        let (Some(mut k), Action::Pick(c)) = (self.w4cb.asking.take(), a) else {
            return;
        };
        match k.ask {
            W4cBorrowAsk::HandOrPermanent => {
                k.chosen.push(c);
                self.w4cb_exile_next(k.src, k.players, k.chosen);
            }
            W4cBorrowAsk::ExileFromHandOrGraveyard | W4cBorrowAsk::ExileDied => {
                self.w4cb_exile(k.src, c, k.counter);
            }
            W4cBorrowAsk::ExiledCreature => {
                self.w4cb_prune();
                let zcc = self.obj(c).zcc;
                self.w4cb.linked.retain(|e| (e.0, e.1) != k.src); // only "the last chosen card"
                self.w4cb.linked.push((k.src.0, k.src.1, c, zcc));
            }
            W4cBorrowAsk::YourArtifact => {
                if self.w4cb_exile(k.src, c, None) {
                    self.w4cb_prune();
                    let zcc = self.obj(c).zcc;
                    self.links.push((k.src.0, k.src.1, c));
                    self.w4cb.linked.push((k.src.0, k.src.1, c, zcc));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effects_apply_in_timestamp_order_unless_one_depends_on_another() {
        // None depends on another: the oldest.
        assert_eq!(next_effect(&[5, 3, 4], &[vec![], vec![], vec![]]), 1);
        // The oldest depends on the youngest, which depends on nothing.
        assert_eq!(next_effect(&[1, 2, 3], &[vec![2], vec![], vec![]]), 1);
        assert_eq!(next_effect(&[1, 3], &[vec![1], vec![]]), 1);
    }

    #[test]
    fn a_circle_goes_in_timestamp_order_and_what_depends_on_it_waits() {
        assert_eq!(next_effect(&[2, 1], &[vec![1], vec![0]]), 1);
        assert_eq!(next_effect(&[3, 2, 4], &[vec![1], vec![2], vec![0]]), 1);
        // 0 is the oldest, but it depends on the circle of 1 and 2 and isn't in it.
        assert_eq!(next_effect(&[1, 3, 2], &[vec![1], vec![2], vec![1]]), 2);
        // An effect never depends on itself for this.
        assert_eq!(next_effect(&[7], &[vec![0]]), 0);
    }

    #[test]
    fn a_named_trigger_gets_its_new_number() {
        let named = [Effect::Reflexive(2), Effect::Energy(3)];
        let mut a = Ability::new(Vec::new(), named.to_vec());
        assert_eq!(trigger_numbers(&a), Some(vec![2]));
        renumber(&mut a, &|n| Some(n + 5));
        assert_eq!(a.effects, vec![Effect::Reflexive(7), Effect::Energy(3)]);
    }
}
