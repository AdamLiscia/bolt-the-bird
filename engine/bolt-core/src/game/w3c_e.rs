//! Push 3 core, lane E: casting or playing cards from a graveyard or from exile.
//!
//! - **Permissions for exiled cards** ([`W3cEPlay`], given by [`W3cEEffect::ExileTop`] and others):
//!   who may play or cast a card, until when ([`W3cEUntil`], right at any number of players: a
//!   duration ends as the turn or step it names comes, never after a counted number of turns), what
//!   they pay ([`W3cEMana`]) and whether only one card of the batch may be played. Each is tied to
//!   the card's zone-change count, so it ends as the card leaves exile.
//! - **Ways to cast from a graveyard, or cards exiled with a permanent** ([`W3cEWay`], in
//!   [`W3cEExt::ways`]): granted escape and flashback, jump-start, "once during each of your
//!   turns", costs in exiled or discarded cards or life. A way with nothing to choose and no limit
//!   offers the card's ordinary cast actions. Any other is offered as
//!   `Action::CastFromGraveyardAs(card, W3CE_WAY + k)`: the player picks the cards it costs
//!   (`Decision::W3cE`), then casts it in any of its modes (a free-cast window that a pass
//!   leaves with nothing paid). The costs are paid with the mana.
//! - **Casts during a resolution** ([`W3cEEffect::CastNow`]): one or more spells from a graveyard or
//!   from among cards exiled with the source, free or paid for.
//! - **Granted graveyard abilities** (unearth, scavenge; [`W3cEExt::graveyard_abilities`]).
//!
//! Every hook in game.rs is behind [`W3cEState::on`], set once a card with a piece of this lane is in
//! the game, so other games are untouched.

use super::w4c_zonecast2::{W4zc2Cards, W4zc2From, W4zc2While};
use super::*;
use crate::effect::Who;

/// `Action::CastFromGraveyardAs`'s second number for the first of a card's ways; the k-th is
/// `W3CE_WAY + k`.
pub const W3CE_WAY: u8 = 32;

/// How long a permission lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEUntil {
    /// "This turn", "until end of turn".
    EndOfTurn,
    /// "Until the end of your next turn".
    YourNextTurn,
    /// "Until your next end step".
    YourNextEndStep,
    /// "For as long as it remains exiled".
    WhileExiled,
}

/// What casting a card with a permission costs. A land is played either way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cEMana {
    #[default]
    Normal,
    /// "You may spend mana as though it were mana of any color": {C} still needs colorless mana.
    AnyColor,
    /// "Mana of any type can be spent".
    AnyType,
    /// "Without paying its mana cost": {X} is 0, and no other alternative cost.
    Free,
}

/// Which cards a permission or way covers. A cast is never offered for a land.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cECards {
    #[default]
    Any,
    Creature,
    Noncreature,
    Artifact,
    Enchantment,
    Land,
    /// A permanent card (lands included, where a permission lets lands be played).
    Permanent,
    Instant,
    InstantOrSorcery,
    CreatureInstantSorceryOrPlaneswalker,
    /// A card with this subtype.
    Subtype(&'static str),
    /// A card with one of these subtypes.
    SubtypesAny(&'static [&'static str]),
    /// A creature card that's an artifact or has at most this mana value.
    CreatureArtifactOrMvAtMost(u8),
    /// A creature card with one of these subtypes.
    CreatureOfSubtypes(&'static [&'static str]),
    /// A card with this subtype, or a noncreature card.
    SubtypeOrNoncreature(&'static str),
    ArtifactCreature,
    /// A Vehicle or artifact creature card.
    VehicleOrArtifactCreature,
    /// A historic permanent card (artifact, legendary or Saga; CR 700.6), lands included.
    HistoricPermanent,
    Planeswalker,
    /// A card with a cycling ability.
    Cycling,
    /// A creature card put into the graveyard this turn from anywhere but the battlefield.
    CreatureNotFromBattlefieldThisTurn,
    /// A card milled this turn (put into the graveyard from a library).
    MilledThisTurn,
    /// Lane zonecast2's (game/w4c_zonecast2.rs).
    W4zc2(W4zc2Cards),
}

/// A permission for an exiled card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cEPlay {
    pub until: W3cEUntil,
    /// "Play": lands too. Otherwise only cast.
    pub lands: bool,
    pub mana: W3cEMana,
    pub cards: W3cECards,
    /// "You may play *a* card": the first one played from the batch ends it for the others.
    pub one: bool,
    /// "Spells you cast this way cost {N} less to cast."
    pub less: u8,
    /// Exiled face down (its holder may look at it).
    pub face_down: bool,
    /// The spell cast this way has affinity for artifacts.
    pub affinity: bool,
    /// The other cards looked at go to the graveyard, not the bottom (Thief of Sanity).
    pub rest_to_graveyard: bool,
}

impl W3cEPlay {
    /// "You may play [the cards] until ...".
    pub const fn play(until: W3cEUntil) -> W3cEPlay {
        W3cEPlay {
            until,
            lands: true,
            mana: W3cEMana::Normal,
            cards: W3cECards::Any,
            one: false,
            less: 0,
            face_down: false,
            affinity: false,
            rest_to_graveyard: false,
        }
    }

    /// "You may cast [the cards] until ...".
    pub const fn cast(until: W3cEUntil) -> W3cEPlay {
        W3cEPlay {
            lands: false,
            ..W3cEPlay::play(until)
        }
    }

    pub const fn mana(self, mana: W3cEMana) -> W3cEPlay {
        W3cEPlay { mana, ..self }
    }

    pub const fn only(self, cards: W3cECards) -> W3cEPlay {
        W3cEPlay { cards, ..self }
    }

    pub const fn one(self) -> W3cEPlay {
        W3cEPlay { one: true, ..self }
    }

    pub const fn face_down(self) -> W3cEPlay {
        W3cEPlay {
            face_down: true,
            ..self
        }
    }

    /// The other cards looked at go to their owner's graveyard.
    pub const fn rest_to_graveyard(self) -> W3cEPlay {
        W3cEPlay {
            rest_to_graveyard: true,
            ..self
        }
    }

    pub const fn less(self, less: u8) -> W3cEPlay {
        W3cEPlay { less, ..self }
    }
}

/// Where a way's cards are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cEFrom {
    /// The graveyard of the player who has the way.
    #[default]
    YourGraveyard,
    /// Any graveyard.
    AnyGraveyard,
    /// Only the card the way is printed on, from its owner's graveyard.
    ThisCard,
    /// Cards exiled with the permanent the way is printed on (`Game::exiled_with`).
    ExiledWith,
    /// Lane zonecast2's (game/w4c_zonecast2.rs).
    W4zc2(W4zc2From),
}

/// How often a way can be used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cEOnce {
    #[default]
    AnyTime,
    /// "Once each turn."
    EachTurn,
    /// "Once during each of your turns."
    EachYourTurn,
}

/// "As long as ..." on a card's own way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cEWhile {
    #[default]
    Always,
    /// You control at least `n` tapped permanents with one of these subtypes.
    TappedSubtypes(u8, &'static [&'static str]),
    /// You control a permanent of one of these colors (WUBRG).
    YouControlColor([bool; 5]),
    /// Lane zonecast2's (game/w4c_zonecast2.rs).
    W4zc2(W4zc2While),
}

/// A way to cast (or play) cards from a graveyard or from exile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W3cEWay {
    pub from: W3cEFrom,
    pub cards: W3cECards,
    /// Lands may be played this way too.
    pub lands: bool,
    pub once: W3cEOnce,
    pub while_: W3cEWhile,
    /// Paid rather than the mana cost (an alternative cost).
    pub mana: Option<ManaCost>,
    /// The way is itself an alternative cost (flashback, escape, "rather than paying its mana
    /// cost"), so no other alternative cost applies (CR 118.9a).
    pub alternative: bool,
    /// Rather than its mana cost, life equal to its mana value.
    pub life_for_mana: bool,
    /// Exile this many other cards from your graveyard; creature cards only with `exile_creatures`.
    pub exile: u8,
    pub exile_creatures: bool,
    /// Discard this many cards.
    pub discard: u8,
    /// Pay this much life.
    pub life: i32,
    /// "Then exile it": it goes to exile instead of anywhere else as it leaves the stack.
    pub exile_after: bool,
    /// It's a flashback cost (CR 702.34).
    pub flashback: bool,
    /// It's an escape cost (CR 702.138): the permanent escaped.
    pub escape: bool,
    /// The permanent enters tapped.
    pub enters_tapped: bool,
    /// The permanent gains "If this permanent would leave the battlefield, exile it instead of
    /// putting it anywhere else."
    pub exile_if_leaves: bool,
    /// Without paying its mana cost: {X} is 0, and no other alternative cost (lane zonecast2).
    pub free: bool,
    /// Mana may be spent as though it were mana of any color to cast it (lane zonecast2).
    pub any_color: bool,
    /// Sacrifice a land in addition to its other costs (lane zonecast2).
    pub sacrifice_land: bool,
}

impl W3cEWay {
    /// Granted escape: the card's mana cost, plus exiling `n` other cards from your graveyard.
    pub const fn escape(n: u8) -> W3cEWay {
        W3cEWay {
            exile: n,
            escape: true,
            alternative: true,
            ..W3cEWay::NONE
        }
    }

    /// Granted flashback, for `mana` or (`None`) the card's mana cost.
    pub const fn flashback(mana: Option<ManaCost>) -> W3cEWay {
        W3cEWay {
            mana,
            flashback: true,
            alternative: true,
            exile_after: true,
            ..W3cEWay::NONE
        }
    }

    /// Jump-start (CR 702.133): discarding a card in addition to its other costs, then exiled.
    pub const JUMP_START: W3cEWay = W3cEWay {
        from: W3cEFrom::ThisCard,
        discard: 1,
        exile_after: true,
        ..W3cEWay::NONE
    };

    /// "You may cast [cards] from your graveyard."
    pub const NONE: W3cEWay = W3cEWay {
        from: W3cEFrom::YourGraveyard,
        cards: W3cECards::Any,
        lands: false,
        once: W3cEOnce::AnyTime,
        while_: W3cEWhile::Always,
        mana: None,
        alternative: false,
        life_for_mana: false,
        exile: 0,
        exile_creatures: false,
        discard: 0,
        life: 0,
        exile_after: false,
        flashback: false,
        escape: false,
        enters_tapped: false,
        exile_if_leaves: false,
        free: false,
        any_color: false,
        sacrifice_land: false,
    };

    /// What a card it covers may be cast as (game/w4c_freecast.rs). An alternative cost (flashback,
    /// escape) is given to "cards"; the other ways let "spells" be cast.
    fn cast_limit(&self) -> FreeLimit {
        if self.alternative {
            FreeLimit::ANY
        } else {
            FreeLimit::spells(self.cards)
        }
    }

    /// Nothing to pay, track or do beyond casting it: offered as the card's ordinary actions.
    fn plain(&self) -> bool {
        *self
            == W3cEWay {
                from: self.from,
                cards: self.cards,
                lands: self.lands,
                while_: self.while_,
                ..W3cEWay::NONE
            }
    }
}

/// An activated ability cards in your graveyard have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEGranted {
    /// Unearth (CR 702.84) for this cost.
    Unearth(ManaCost),
    /// Scavenge (CR 702.97) for the card's mana cost.
    Scavenge,
}

/// A card's pieces of this lane ([`crate::CardDef::w3c_e`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cEExt {
    /// While it's on the battlefield (or, with `W3cEFrom::ThisCard`, in its owner's graveyard).
    pub ways: Vec<W3cEWay>,
    /// "... but not from anywhere else" (Haakon): never cast from another zone.
    pub only_from_graveyard: bool,
    /// "Each [card] in your graveyard has [ability]."
    pub graveyard_abilities: Vec<(W3cECards, W3cEGranted)>,
    /// "If a card that has a cycling ability would be put into your graveyard from anywhere and it
    /// wasn't cycled, exile it instead." (Abandoned Sarcophagus)
    pub exiles_uncycled: bool,
    /// "Spells can't be countered." (anyone's; Lier)
    pub spells_uncounterable: bool,
    /// "Spells your opponents cast from graveyards or from exile cost {N} more to cast."
    pub opponents_graveyard_exile_tax: u8,
    /// "Spells you cast but don't own cost {N} less to cast."
    pub not_owned_less: u8,
}

/// Whose library cards are exiled from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEWho {
    Who(Who),
    EachPlayer,
    /// "An opponent chosen at random."
    RandomOpponent,
    /// The player a "deals combat damage to a player" trigger is about.
    DamagedPlayer,
}

/// How many cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEN {
    Fixed(u8),
    X,
    /// The mana spent to cast the source.
    ManaSpent,
    /// This many plus the spells cast this turn, by every player.
    PlusSpellsCastThisTurn(u8),
}

/// Where `CastNow` finds its cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEPool {
    /// The card in this target slot, in a graveyard or exile.
    Slot(u8),
    YourGraveyard,
    AnyGraveyard,
    /// Cards exiled with the source.
    ExiledWithSource,
    /// The cards the last `ExileTop` of this resolution exiled.
    JustExiled,
    /// The source, in its owner's graveyard.
    Source,
    /// The top cards of your library, which you look at; those not cast go to the bottom of it in a
    /// random order.
    TopOfLibrary(u8),
}

/// A cap on the mana value of a `CastNow` spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEMv {
    Any,
    /// At most the ability's X.
    AtMostX,
    /// At most the number of permanents you control with this subtype.
    AtMostSubtypeYouControl(&'static str),
    /// At most the mana value the spell in slot 0 had as `W3cEEffect::CounterNoting` countered it.
    AtMostNoted,
    /// At most the greatest power among attacking creatures you control.
    AtMostGreatestAttackingPower,
}

/// What a grant to one or more graveyard cards gives, until end of turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEGrant {
    Way(W3cEWay),
    Ability(W3cEGranted),
}

/// Lane E's effects ([`crate::Effect::LaneW3cE`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEEffect {
    /// Exile the top `n` cards of each named library; you may play them as `play` says. With `link`
    /// they are also "exiled with" the source.
    ExileTop {
        who: W3cEWho,
        n: W3cEN,
        play: Option<W3cEPlay>,
        link: bool,
        face_down: bool,
    },
    /// Shuffle your library.
    Shuffle,
    /// Exile the card in `slot`; you may play it as `play` says.
    ExileSlot { slot: u8, play: W3cEPlay },
    /// Exile all creatures; you may play each card exiled this way (Heartless Conscription).
    ExileAllCreatures { play: W3cEPlay },
    /// Exile the top card of your library. If it's a land card, create a `def` token; otherwise you
    /// may play it as `play` says (Bruse Tarl, Roving Rancher).
    ExileTopTokenIfLand { def: usize, play: W3cEPlay },
    /// Look at the top `n` cards of slot `slot`'s player's library, exile one face down and put the
    /// rest on the bottom of that library in a random order (one card: no order to choose).
    LookExileOne { slot: u8, n: u8, play: W3cEPlay },
    /// Look at the top card of your library; `may`: you may exile it face down, else you do. It's
    /// exiled with the source.
    LookExileWithSource { may: bool },
    /// You may play cards exiled with the source as `play` says; `yours`: only cards you own.
    PlayExiledWithSource { play: W3cEPlay, yours: bool },
    /// Exile target player's graveyard (slot `slot`), "exiled with" the source.
    ExileGraveyardWithSource { slot: u8 },
    /// The graveyard card in `slot` (still there) gains `grant` until end of turn.
    GrantSlot { slot: u8, grant: W3cEGrant },
    /// Each of these cards in your graveyard gains the ability until end of turn.
    GrantYourGraveyard { cards: W3cECards, grant: W3cEGrant },
    /// The source, in your graveyard, gains `grant` until end of turn.
    GrantSource { grant: W3cEGrant },
    /// "You may cast [cards] from your graveyard this turn": `one` for "a [card]".
    PermitThisTurn { cards: W3cECards, one: bool },
    /// "You may cast a spell from among ...": as the ability resolves, `one` spell or any number
    /// (exiled cards only), `free` or for its mana cost (`any_type`: mana of any type).
    CastNow {
        pool: W3cEPool,
        cards: W3cECards,
        mv: W3cEMv,
        one: bool,
        free: bool,
        any_type: bool,
        after: W3cEAfter,
        /// With `JustExiled`: those not cast go to the bottom of your library in a random order.
        rest_to_bottom: bool,
        then: W3cEThen,
    },
    /// Counter the spell in `slot`, noting its mana value for `W3cEMv::AtMostNoted`.
    CounterNoting(u8),
    /// Counter the spell in `slot`. A permanent spell countered this way is exiled instead of
    /// going to its owner's graveyard, and you may cast that card as `play` says (Thranduil's
    /// Decree).
    CounterExilePermanent { slot: u8, play: W3cEPlay },
    /// Mill `n` cards. If a card with this subtype is milled this way, each opponent loses `life`
    /// life and you gain that much (Liliana, Untouched by Death).
    MillThenDrain { n: u8, sub: &'static str, life: i32 },
    /// The creature in `slot` gets -X/-X until end of turn, X the number of permanents you control
    /// with this subtype.
    MinusPerSubtype { slot: u8, sub: &'static str },
    /// The source gets +X/+X until end of turn, X the number of permanents you control with this
    /// subtype.
    PumpSelfPerSubtype(&'static str),
    /// Scavenge: +1/+1 counters on the creature in slot 0 equal to the source card's power.
    Scavenge,
    /// Draw `n` cards, or `from_graveyard` if this spell was cast from a graveyard.
    DrawMoreFromGraveyard { n: u8, from_graveyard: u8 },
    /// Create `n` tokens, or `from_graveyard` if this spell was cast from a graveyard.
    TokensMoreFromGraveyard { def: usize, n: u8, from_graveyard: u8 },
    /// Exile the spell in `slot`; it's "exiled with" the source.
    ExileSpellWithSource(u8),
    /// Exile the spell in `slot`. It becomes plotted (CR 702.170).
    PlotSpell(u8),
    /// Those players each exile cards from the top of their library until they exile one of `cards`
    /// (for `CastNow` with `JustExiled`).
    ExileUntil { who: W3cEWho, cards: W3cECards },
    /// Look at the top X cards of your library, X the total life your opponents lost this turn; exile
    /// one of them and put the rest on the bottom in a random order (Florian, Voldaren Scion).
    LookExileOneOpponentsLifeLost { play: W3cEPlay },
    /// The player who cast the trigger's spell exiles it. If they do, they may cast a spell from
    /// among other cards exiled with the source free (Knowledge Pool).
    ExileSpellCastAnother,
    /// Put X +1/+1 counters on the source and mill twice X cards, X as it was cast (The Master of
    /// Keys).
    CountersAndMillTwiceX,
    /// The player in `slot` sacrifices a creature or planeswalker they control with the greatest mana
    /// value among creatures and planeswalkers they control (their choice among ties).
    SacrificesGreatestMv { slot: u8 },
    /// The rest only if you have a card in hand (before "you may pay ... and discard a card").
    StopUnlessCardInHand,
}

/// Where a spell cast with `W3cEEffect::CastNow` goes if it would be put into a graveyard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cEAfter {
    #[default]
    Graveyard,
    Exile,
}

/// What a cast with `W3cEEffect::CastNow` also does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cEThen {
    #[default]
    Nothing,
    /// "If you cast a spell this way, put a +1/+1 counter on [the source]."
    CounterOnSource,
    /// "Do this only once each turn."
    OnceEachTurn,
}

/// Lane E's triggers ([`crate::When::LaneW3cE`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEWhen {
    /// "Whenever you cast a spell from your graveyard."
    YouCastFromYourGraveyard,
    /// "Whenever you cast a spell from anywhere other than your hand", from your graveyard.
    InGraveyardYouCastNotFromHand,
    /// "Whenever a player casts a spell from their hand": the spell is the trigger's `extra`, the
    /// player it's `about`.
    PlayerCastsFromHand,
    /// "Whenever a land you control enters from exile."
    LandYouControlEntersFromExile,
}

/// A permission held for one exiled card.
#[derive(Clone, Debug)]
struct Perm {
    card: ObjId,
    zcc: u32,
    player: PlayerId,
    /// The turn it was given.
    turn: u32,
    /// The cards one effect gave a permission to together.
    batch: u32,
    play: W3cEPlay,
}

/// One of a player's ways: from a permanent or graveyard card (`src`, its `n`-th way), or from an
/// effect this turn (`src` is `None`, `n` its number).
#[derive(Clone, Copy, Debug)]
struct WayRef {
    way: W3cEWay,
    src: Option<(ObjId, u32)>,
    n: u32,
    /// It covers only this card.
    only: Option<ObjId>,
    /// "A [card]": used up by one cast.
    single: bool,
}

/// A use of a way: the card, the way, and the cards its costs take, as they're chosen.
#[derive(Clone, Debug)]
struct Use {
    card: ObjId,
    /// The card's zone-change count: where it is while the costs are chosen, then as a spell.
    zcc: u32,
    player: PlayerId,
    from: WayRef,
    exile: Vec<ObjId>,
    discard: Vec<ObjId>,
    paid: bool,
    /// The land to sacrifice (lane zonecast2).
    land: Option<ObjId>,
}

/// While listing actions, on a copy: these cards may be cast this way.
#[derive(Clone, Debug)]
struct Trial {
    way: W3cEWay,
    cards: Vec<ObjId>,
}

/// A resolution's pending choice.
#[derive(Clone, Debug)]
enum Ask {
    /// Exile one of the cards face down; the rest go to the bottom of `owner`'s library.
    ExileOne {
        owner: PlayerId,
        cards: Vec<ObjId>,
        play: W3cEPlay,
    },
    /// Exile the card face down with the source, or not.
    MayExile { source: (ObjId, u32), card: ObjId },
}

/// An open cast window of this lane's.
#[derive(Clone, Debug)]
struct Window {
    cards: Vec<ObjId>,
    any_type: bool,
    after: W3cEAfter,
    then: W3cEThen,
    source: (ObjId, u32),
    /// Put on the bottom of `player`'s library in a random order as it closes, if still in exile.
    rest: Vec<(ObjId, u32)>,
    player: PlayerId,
    /// Opened from priority to cast a card with a way: `player` gets priority back.
    way: bool,
}

/// Something that happens to a card as it enters: (the card, its zone-change count on the
/// battlefield, tapped, exiled if it would leave).
type Ride = (ObjId, u32, bool, bool);

#[derive(Clone, Debug, Default)]
pub struct W3cEState {
    pub on: bool,
    perms: Vec<Perm>,
    batches: u32,
    trial: Option<Trial>,
    using: Option<Use>,
    /// Spells on the stack cast with a way.
    casting: Vec<Use>,
    /// Graveyard cards' grants this turn: (card, its zone-change count, the grant).
    grants: Vec<(ObjId, u32, W3cEGrant)>,
    /// "You may cast [cards] from your graveyard this turn": (player, the way's number, the way,
    /// only one card).
    turn_ways: Vec<(PlayerId, u32, W3cEWay, bool)>,
    turn_way_count: u32,
    /// Limited ways used: (source, its zone-change count, the way's number, the turn).
    used: Vec<(ObjId, u32, u32, u32)>,
    rides: Vec<Ride>,
    ask: Option<Ask>,
    window: Option<Window>,
    just_exiled: Vec<(ObjId, u32)>,
    noted_mv: u32,
    /// Spells cast with mana of any type: (the spell, its zone-change count on the stack).
    any_type: Vec<(ObjId, u32)>,
    /// Face-down exiled cards and who may look at them.
    looks: Vec<(ObjId, u32, PlayerId)>,
    /// A card's power as its graveyard ability was activated: (the card, the power).
    powers: Vec<(ObjId, i32)>,
    /// The card last discarded to cycle it, and its zone-change count in hand.
    cycling: Option<(ObjId, u32)>,
    /// A land being played with one of this lane's ways, and whether its player had used
    /// Muldrotha's land permission.
    land: Option<(ObjId, bool)>,
}

/// The granted abilities, made once for each kind and cost.
fn granted_ability(kind: W3cEGranted, cost: ManaCost) -> &'static Activated {
    type Made = std::sync::Mutex<Vec<(W3cEGranted, ManaCost, &'static Activated)>>;
    static MADE: std::sync::OnceLock<Made> = std::sync::OnceLock::new();
    let mut made = MADE
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(e) = made.iter().find(|e| e.0 == kind && e.1 == cost) {
        return e.2;
    }
    let mut a = Activated {
        mana: cost,
        from_graveyard: true,
        sorcery: true,
        ..Activated::default()
    };
    match kind {
        W3cEGranted::Unearth(_) => a.ability.effects = vec![Effect::Unearth],
        W3cEGranted::Scavenge => {
            a.exile_self = true;
            a.ability.targets = vec![crate::effect::Filter::CREATURE];
            a.ability.effects = vec![Effect::LaneW3cE(W3cEEffect::Scavenge)];
        }
    }
    let a: &'static Activated = Box::leak(Box::new(a));
    made.push((kind, cost, a));
    a
}

/// Every pip generic: "mana of any type can be spent".
fn any_type_cost(mut cost: ManaCost) -> ManaCost {
    let pips = cost.colored.iter().sum::<u8>()
        + cost.hybrid.iter().sum::<u8>()
        + cost.twobrid.iter().sum::<u8>()
        + cost.colorless;
    cost.generic = cost.generic.saturating_add(pips);
    cost.colored = [0; 5];
    cost.hybrid = [0; 10];
    cost.twobrid = [0; 5];
    cost.colorless = 0;
    cost
}

/// The card a casting action is for.
fn cast_card(a: &Action) -> Option<ObjId> {
    match *a {
        Action::Cast(c)
        | Action::CastKicked(c)
        | Action::CastWith(c, _)
        | Action::CastModal(c, _)
        | Action::CastX(c, _)
        | Action::CastAlternative(c) => Some(c),
        _ => None,
    }
}

impl Game {
    pub(super) fn w3ce_note_def(&mut self, def: usize) {
        if self.w3ce.on {
            return;
        }
        let d = &self.defs[def];
        self.w3ce.on = d.zones.w3c_e != W3cEExt::default()
            || d.back
                .as_ref()
                .is_some_and(|b| b.zones.w3c_e != W3cEExt::default())
            || d.triggers.iter().any(|t| matches!(t.when, When::LaneW3cE(_)));
    }

    /// Whether the card `c` is one of `cards`, by its printed characteristics.
    pub(super) fn w3ce_matches(&self, cards: W3cECards, c: ObjId) -> bool {
        let d = self.def_of(c);
        let t = d.types;
        let o = self.obj(c);
        let one_of = |subs: &[&str]| subs.iter().any(|s| self.has_subtype(c, s));
        match cards {
            W3cECards::Any => true,
            W3cECards::Creature => t.creature,
            W3cECards::Noncreature => !t.creature,
            W3cECards::Artifact => t.artifact,
            W3cECards::Enchantment => t.enchantment,
            W3cECards::Land => t.land,
            W3cECards::Permanent => t.is_permanent(),
            W3cECards::Planeswalker => t.planeswalker,
            W3cECards::Instant => t.instant,
            W3cECards::InstantOrSorcery => t.instant || t.sorcery,
            W3cECards::CreatureInstantSorceryOrPlaneswalker => {
                t.creature || t.instant || t.sorcery || t.planeswalker
            }
            W3cECards::Subtype(s) => self.has_subtype(c, s),
            W3cECards::SubtypesAny(subs) => one_of(subs),
            W3cECards::CreatureOfSubtypes(subs) => t.creature && one_of(subs),
            W3cECards::CreatureArtifactOrMvAtMost(n) => {
                t.creature && (t.artifact || d.cost.mana_value() <= n as u32)
            }
            W3cECards::SubtypeOrNoncreature(s) => !t.creature || self.has_subtype(c, s),
            W3cECards::ArtifactCreature => t.artifact && t.creature,
            W3cECards::VehicleOrArtifactCreature => {
                (t.artifact && t.creature) || self.has_subtype(c, "Vehicle")
            }
            W3cECards::HistoricPermanent => {
                t.is_permanent() && (t.artifact || t.legendary || self.has_subtype(c, "Saga"))
            }
            W3cECards::Cycling => d.activated.iter().any(|a| a.from_hand_discard),
            W3cECards::CreatureNotFromBattlefieldThisTurn => {
                t.creature && o.graveyard_turn == self.turn && !o.graveyard_from_battlefield
            }
            W3cECards::MilledThisTurn => o.milled_turn == self.turn,
            W3cECards::W4zc2(k) => self.w4zc2_matches(k, c), // game/w4c_zonecast2.rs
        }
    }

    /// `Filter::w3ce`: a graveyard card that's one of `cards`.
    pub(super) fn w3ce_target_ok(&self, cards: W3cECards, c: ObjId) -> bool {
        self.obj(c).zone == Zone::Graveyard && self.w3ce_matches(cards, c)
    }

    // ----- Permissions for exiled cards -----

    /// `p` may play the exiled cards as `play` says, from now.
    fn w3ce_permit(&mut self, p: PlayerId, cards: &[ObjId], play: W3cEPlay) {
        self.w3ce.on = true;
        self.w3ce.batches += 1;
        let batch = self.w3ce.batches;
        for &card in cards {
            if self.obj(card).zone != Zone::Exile {
                continue; // a commander that went to the command zone
            }
            let zcc = self.obj(card).zcc;
            if play.face_down {
                self.w3ce_face_down(p, card);
            }
            // "You may cast noncreature spells from among them": a half or face that is one will do
            // (game/w4c_freecast.rs).
            let limit = FreeLimit::spells(play.cards);
            let half = limit.what == play.cards && self.w4fc_any(card, limit);
            let fits = self.w3ce_matches(play.cards, card) && (play.lands || !self.def_of(card).types.land);
            if !fits && !half {
                continue;
            }
            self.w4fc_allow(&[card], limit);
            self.w3ce.perms.push(Perm {
                card,
                zcc,
                player: p,
                turn: self.turn,
                batch,
                play,
            });
            self.w3ce_sync(card);
        }
    }

    /// The exiled card is face down, and `p` may look at it.
    fn w3ce_face_down(&mut self, p: PlayerId, card: ObjId) {
        let zcc = self.obj(card).zcc;
        self.face_down_exiled.push((card, zcc));
        self.w3ce.looks.push((card, zcc, p));
        self.w4bugs_exiled_face_down(card, Some(p), None);
    }

    /// A card this lane exiled face down that `viewer` may not look at.
    pub(super) fn w3ce_hidden_from(&self, viewer: PlayerId, c: ObjId) -> bool {
        let zcc = self.obj(c).zcc;
        let mut lookers = self
            .w3ce
            .looks
            .iter()
            .filter(|e| e.0 == c && e.1 == zcc)
            .peekable();
        lookers.peek().is_some() && lookers.all(|e| e.2 != viewer)
    }

    /// Sets the exiled card's permission from the newest one that still holds.
    fn w3ce_sync(&mut self, card: ObjId) {
        let zcc = self.obj(card).zcc;
        if self.obj(card).zone != Zone::Exile {
            return;
        }
        let held = self
            .w3ce
            .perms
            .iter()
            .rev()
            .find(|e| e.card == card && e.zcc == zcc)
            .map(|e| (e.player, e.play));
        let o = self.obj_mut(card);
        o.playable = held.map(|(p, _)| (p, u32::MAX));
        o.playable_cast_only = held.is_some_and(|(_, play)| !play.lands);
        o.any_color_mana = held.is_some_and(|(_, play)| play.mana == W3cEMana::AnyColor);
        o.cast_free = held.is_some_and(|(_, play)| play.mana == W3cEMana::Free);
    }

    /// Ends the permissions `over` picks.
    fn w3ce_end_perms(&mut self, over: impl Fn(&Game, &Perm) -> bool) {
        let perms = std::mem::take(&mut self.w3ce.perms);
        let (done, keep): (Vec<_>, Vec<_>) = perms.into_iter().partition(|e| over(self, e));
        self.w3ce.perms = keep;
        for e in done {
            if self.obj(e.card).zcc == e.zcc {
                self.w3ce_sync(e.card);
            }
        }
    }

    /// The beginning of an end step: "until your next end step".
    pub(super) fn w3ce_end_step(&mut self) {
        let active = self.active;
        self.w3ce_end_perms(|_, e| e.play.until == W3cEUntil::YourNextEndStep && e.player == active);
    }

    /// The cleanup step: "until end of turn", "until the end of your next turn".
    pub(super) fn w3ce_cleanup(&mut self) {
        let (active, turn) = (self.active, self.turn);
        self.w3ce_end_perms(|g, e| {
            let o = g.obj(e.card);
            let held = match o.zone {
                Zone::Exile => o.zcc == e.zcc,
                Zone::Stack => o.zcc == e.zcc + 1,
                _ => false,
            };
            !held
                || match e.play.until {
                    W3cEUntil::EndOfTurn => true,
                    W3cEUntil::YourNextTurn => e.player == active && turn > e.turn,
                    W3cEUntil::YourNextEndStep | W3cEUntil::WhileExiled => false,
                }
        });
        self.w3ce.grants.clear();
        self.w3ce.turn_ways.clear();
        self.w3ce.just_exiled.clear();
        self.w3ce.used.retain(|e| e.3 == turn);
        let objects = &self.objects;
        let zcc = |c: ObjId| objects[c.0 as usize].zcc;
        self.w3ce.looks.retain(|e| zcc(e.0) == e.1);
        self.w3ce.casting.retain(|u| zcc(u.card) == u.zcc);
        self.w3ce.any_type.retain(|e| zcc(e.0) == e.1);
        self.w3ce.rides.retain(|e| zcc(e.0) <= e.1);
    }

    /// `p` plays or casts the card, still where it was: a land played with one of this lane's ways
    /// doesn't use Muldrotha's permission, and "you may play a card" from exile is used up for the
    /// others.
    pub(super) fn w3ce_played(&mut self, p: PlayerId, card: ObjId) {
        if let Some((_, used)) = self.w3ce.land.take_if(|e| e.0 == card) {
            self.graveyard_types_used[p][3] = used;
        }
        let zcc = self.obj(card).zcc;
        let one = self
            .w3ce
            .perms
            .iter()
            .rev()
            .find(|e| e.card == card && e.zcc == zcc && e.player == p)
            .filter(|e| e.play.one)
            .map(|e| e.batch);
        if let Some(batch) = one {
            self.w3ce_end_perms(|_, e| e.batch == batch && e.card != card);
        }
    }

    /// The permission the card is, or was, cast with: in exile, or the spell cast from there.
    fn w3ce_perm(&self, c: ObjId) -> Option<&Perm> {
        let o = self.obj(c);
        self.w3ce.perms.iter().rev().find(|e| {
            e.card == c
                && ((o.zone == Zone::Exile && o.zcc == e.zcc)
                    || (o.zone == Zone::Stack && o.from_exile && o.zcc == e.zcc + 1))
        })
    }

    // ----- Ways -----

    /// The ways `p` has now, in a fixed order.
    fn w3ce_ways(&self, p: PlayerId) -> Vec<WayRef> {
        let mut v = Vec::new();
        for x in self.permanents(p) {
            let ways = &self.def_of(x).zones.w3c_e.ways;
            if ways.is_empty() || self.lost_abilities(x) {
                continue;
            }
            for (n, &way) in ways.iter().enumerate() {
                if way.from != W3cEFrom::ThisCard {
                    v.push(WayRef {
                        way,
                        src: Some((x, self.obj(x).zcc)),
                        n: n as u32,
                        only: None,
                        single: false,
                    });
                }
            }
        }
        for &c in &self.players[p].graveyard {
            let zcc = self.obj(c).zcc;
            for (n, &way) in self.def_of(c).zones.w3c_e.ways.iter().enumerate() {
                if way.from == W3cEFrom::ThisCard {
                    v.push(WayRef {
                        way,
                        src: Some((c, zcc)),
                        n: n as u32,
                        only: Some(c),
                        single: false,
                    });
                }
            }
            for &(x, z, grant) in &self.w3ce.grants {
                if let (true, W3cEGrant::Way(way)) = (x == c && z == zcc, grant) {
                    v.push(WayRef {
                        way,
                        src: None,
                        n: 0,
                        only: Some(c),
                        single: false,
                    });
                }
            }
        }
        for &(q, n, way, single) in &self.w3ce.turn_ways {
            if q == p {
                v.push(WayRef {
                    way,
                    src: None,
                    n,
                    only: None,
                    single,
                });
            }
        }
        v.truncate((u8::MAX - W3CE_WAY) as usize);
        v
    }

    /// Whether `p` can use the way now, whatever card it's for.
    fn w3ce_usable(&self, p: PlayerId, r: &WayRef) -> bool {
        let unused = || {
            r.src
                .is_none_or(|(x, z)| !self.w3ce.used.contains(&(x, z, r.n, self.turn)))
        };
        let once = match r.way.once {
            W3cEOnce::AnyTime => true,
            W3cEOnce::EachTurn => unused(),
            W3cEOnce::EachYourTurn => self.active == p && unused(),
        };
        once && self.players[p].life >= r.way.life
            && match r.way.while_ {
                W3cEWhile::Always => true,
                W3cEWhile::TappedSubtypes(n, subs) => {
                    self.permanents(p)
                        .filter(|&x| self.obj(x).tapped && subs.iter().any(|s| self.has_subtype(x, s)))
                        .count()
                        >= n as usize
                }
                W3cEWhile::YouControlColor(colors) => self.permanents(p).any(|x| {
                    let own = self.colors_of(x);
                    (0..5).any(|k| colors[k] && own[k])
                }),
                W3cEWhile::W4zc2(k) => self.w4zc2_while(k, r.src.map(|e| e.0)), // game/w4c_zonecast2.rs
            }
    }

    /// The cards the way can be used for now, their extra costs included (mana isn't checked).
    fn w3ce_covered(&self, p: PlayerId, r: &WayRef) -> Vec<ObjId> {
        let cards = match (r.only, r.way.from) {
            (Some(c), _) => vec![c],
            (None, W3cEFrom::AnyGraveyard) => self
                .seats()
                .flat_map(|q| self.players[q].graveyard.clone())
                .collect(),
            (None, W3cEFrom::ExiledWith) => r.src.map_or_else(Vec::new, |s| self.w3ce_exiled_with(s)),
            (None, W3cEFrom::YourGraveyard | W3cEFrom::ThisCard) => self.players[p].graveyard.clone(),
            (None, W3cEFrom::W4zc2(from)) => self.w4zc2_from(p, from, r.src), // game/w4c_zonecast2.rs
        };
        // Lier's "instant and sorcery cards" and the like, offered as an action of their own, are cast as
        // any half or face that fits (game/w4c_freecast.rs). A way with nothing to pay or track adds to the
        // ordinary actions, which don't know which way allows a card: fronts only.
        let limit = r.way.cast_limit();
        let spells = (!r.way.plain() || r.single) && !r.way.alternative && limit.what == r.way.cards;
        // Lane zonecast2's ways say what the spell may be themselves (game/w4c_zonecast2.rs).
        let own = self.w4zc2_way_limit(p, &r.way, r.src);
        let (spells, limit) = (spells || own.is_some(), own.unwrap_or(limit));
        // "From among cards ... you've surveilled this turn": about the card, whatever it's cast as.
        let spells = spells && r.way.cards != W3cECards::W4zc2(W4zc2Cards::SurveilledThisTurn);
        cards
            .into_iter()
            .filter(|&c| {
                let d = self.def_of(c);
                let card = (r.way.lands || !d.types.land) && self.w3ce_matches(r.way.cards, c);
                let back = self.w3ce_plays_back(r, c); // lane zonecast2
                let card = card || back;
                (card || (spells && !d.types.land && self.w4fc_any(c, limit)))
                    && self.w3ce_exile_options(p, c, &r.way).len() >= r.way.exile as usize
                    && self.players[p].hand.len() >= r.way.discard as usize
                    && (!r.way.life_for_mana
                        || back
                        || own.is_some_and(|l| self.w4fc_any(c, l)) // lane zonecast2
                        || self.players[p].life >= r.way.life + d.cost.mana_value() as i32)
                    && (!r.way.sacrifice_land || !self.w4zc2_lands(p).is_empty())
            })
            .collect()
    }

    /// The cards still in exile exiled with this object.
    fn w3ce_exiled_with(&self, src: (ObjId, u32)) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = Vec::new();
        for &(x, z, c, cz) in &self.exiled_with {
            if (x, z) == src && self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz && !v.contains(&c) {
                v.push(c);
            }
        }
        v
    }

    /// The other cards in `p`'s graveyard the way's cost could exile.
    fn w3ce_exile_options(&self, p: PlayerId, card: ObjId, way: &W3cEWay) -> Vec<ObjId> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&x| x != card && (!way.exile_creatures || self.def_of(x).types.creature))
            .collect()
    }

    /// Whether a way with nothing to pay or track lets `p` cast (or play) the card: its ordinary
    /// actions are offered then.
    pub(super) fn w3ce_permits(&self, p: PlayerId, c: ObjId) -> bool {
        if let Some(t) = &self.w3ce.trial {
            return t.cards.contains(&c);
        }
        self.w3ce_ways(p).iter().any(|r| {
            r.way.plain() && !r.single && self.w3ce_usable(p, r) && self.w3ce_covered(p, r).contains(&c)
        })
    }

    /// The modal cards `p` may play as their land back: "you may play lands from among cards exiled with this
    /// enchantment" (Hedonist's Trove; CR 712.9).
    pub(super) fn w3ce_land_backs(&self, p: PlayerId) -> Vec<ObjId> {
        self.w3ce_ways(p)
            .into_iter()
            .filter(|r| {
                r.way.lands
                    && r.way.from == W3cEFrom::ExiledWith
                    && r.way.cards == W3cECards::Land
                    && self.w3ce_usable(p, r)
            })
            .filter_map(|r| r.src)
            .flat_map(|s| self.w3ce_exiled_with(s))
            .filter(|&c| self.w4b45_land_back(c))
            .collect()
    }

    /// Cards outside `p`'s own graveyard that `w3ce_permits` allows and nothing else lists.
    pub(super) fn w3ce_candidates(&self, p: PlayerId) -> Vec<ObjId> {
        let mut v: Vec<ObjId> = Vec::new();
        if let Some(t) = &self.w3ce.trial {
            v.extend(&t.cards);
        } else {
            for r in self.w3ce_ways(p) {
                let elsewhere = matches!(r.way.from, W3cEFrom::AnyGraveyard | W3cEFrom::ExiledWith);
                if elsewhere && r.way.plain() && !r.single && self.w3ce_usable(p, &r) {
                    v.extend(self.w3ce_covered(p, &r));
                }
            }
        }
        let mut seen = Vec::new();
        v.retain(|&c| {
            let own = self.obj(c).zone == Zone::Graveyard && self.obj(c).owner == p;
            let listed = self
                .obj(c)
                .playable
                .is_some_and(|(q, until)| q == p && self.turn <= until);
            let new = !own && !listed && !seen.contains(&c);
            seen.push(c);
            new
        });
        v
    }

    /// On the copy of the game where only some cards' casts are looked at: just those.
    pub(super) fn w3ce_trial_only(&self, candidates: &mut Vec<(ObjId, bool)>) {
        if let Some(t) = &self.w3ce.trial {
            candidates.retain(|e| t.cards.contains(&e.0));
        }
    }

    /// This lane's changes to the casts offered with priority.
    pub(super) fn w3ce_priority(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        self.w3ce_way_actions(p, sorcery_timing, v);
        self.w3ce_filter(p, v);
    }

    /// The ways with a cost, a limit or something to track, as `CastFromGraveyardAs` actions.
    fn w3ce_way_actions(&self, p: PlayerId, sorcery_timing: bool, v: &mut Vec<Action>) {
        if self.w3ce.trial.is_some() {
            return;
        }
        for (k, r) in self.w3ce_ways(p).iter().enumerate() {
            if (r.way.plain() && !r.single) || !self.w3ce_usable(p, r) {
                continue;
            }
            let cards = self.w3ce_covered(p, r);
            if cards.is_empty() {
                continue;
            }
            // The cards' own timing, targets and costs, priced this way, on a copy.
            let mut g = self.clone();
            g.w3ce.trial = Some(Trial {
                way: r.way,
                cards: cards.clone(),
            });
            if r.way.free {
                for &c in &cards {
                    g.obj_mut(c).cast_free = true; // lane zonecast2
                }
            }
            if !r.way.life_for_mana {
                g.w4fc_allow(&cards, r.way.cast_limit());
            }
            if let Some(limit) = self.w4zc2_way_limit(p, &r.way, r.src) {
                g.w4fc_allow(&cards, limit); // lane zonecast2
            }
            let casts = g.priority_actions(p);
            let casts = self.w4zc2_within_quest(&r.way, r.src, casts); // Arcade Gannon
            for &c in &cards {
                let ok = if self.def_of(c).types.land {
                    sorcery_timing && self.land_play_left(p)
                } else {
                    casts.contains(&Action::CastOmen(c))
                        || casts
                            .iter()
                            .any(|a| cast_card(a) == Some(c) && self.w3ce_way_allows(p, &r.way, &[], &[], a))
                };
                // Or played as its land back; which face is asked next (lane zonecast2).
                let ok = ok || (sorcery_timing && self.land_play_left(p) && self.w3ce_plays_back(r, c));
                if ok {
                    v.push(Action::CastFromGraveyardAs(c, W3CE_WAY + k as u8));
                }
            }
        }
    }

    /// Whether `p` could cast each of `cards`, where they are, as its front, its half and its back if they
    /// may be cast `way` as anything within `limit`: with each one's own timing, targets and costs.
    pub(super) fn w3ce_faces(
        &self,
        p: PlayerId,
        way: W3cEWay,
        cards: &[ObjId],
        limit: FreeLimit,
    ) -> Vec<(ObjId, [bool; 3])> {
        self.clone().w3ce_faces_on(p, way, cards, limit)
    }

    /// `w3ce_faces`, on a copy of the game already made.
    pub(super) fn w3ce_faces_on(
        self,
        p: PlayerId,
        way: W3cEWay,
        cards: &[ObjId],
        limit: FreeLimit,
    ) -> Vec<(ObjId, [bool; 3])> {
        let mut g = self;
        g.w3ce.on = true;
        g.w3ce.trial = Some(Trial {
            way,
            cards: cards.to_vec(),
        });
        g.w4fc_allow(cards, limit);
        let casts = g.priority_actions(p);
        cards
            .iter()
            .map(|&c| {
                let back = |a: &Action| *a == Action::CastModal(c, 1) && g.casts_back_face(c);
                let front = casts.iter().any(|a| cast_card(a) == Some(c) && !back(a));
                (
                    c,
                    [
                        front,
                        casts.contains(&Action::CastOmen(c)),
                        casts.iter().any(back),
                    ],
                )
            })
            .collect()
    }

    /// Whether these lists are being made for a way to cast something, on a copy.
    pub(super) fn w3ce_trying(&self) -> bool {
        self.w3ce.trial.is_some()
    }

    /// Whether this casting action goes with the way: no second alternative cost, no X without the
    /// mana cost, and enough cards for both the way's costs and the spell's own.
    fn w3ce_way_allows(
        &self,
        p: PlayerId,
        way: &W3cEWay,
        exile: &[ObjId],
        discard: &[ObjId],
        a: &Action,
    ) -> bool {
        match *a {
            Action::CastAlternative(_) => !way.alternative && !way.life_for_mana,
            Action::CastX(_, 1..) if way.free => false, // lane zonecast2
            Action::CastX(_, x) => x == 0 || !way.life_for_mana,
            Action::CastWith(_, x) if exile.contains(&x) || discard.contains(&x) => false,
            Action::CastWith(c, x) => match self.obj(x).zone {
                Zone::Hand => self.players[p].hand.len() > way.discard as usize,
                Zone::Graveyard => self.w3ce_exile_options(p, c, way).len() > way.exile as usize,
                _ => true,
            },
            _ => true,
        }
    }

    /// `Action::CastFromGraveyardAs(c, W3CE_WAY + k)`: for a spell, the cards the way costs are
    /// chosen, then how to cast it. `true` for a land: the caller plays it.
    pub(super) fn w3ce_use_way(&mut self, p: PlayerId, c: ObjId, tag: u8) -> bool {
        let ways = self.w3ce_ways(p);
        let Some(&from) = ways.get((tag - W3CE_WAY) as usize) else {
            self.give_priority(p);
            return false;
        };
        let zcc = self.obj(c).zcc;
        let used = Use {
            card: c,
            zcc,
            player: p,
            from,
            exile: Vec::new(),
            discard: Vec::new(),
            paid: false,
            land: None,
        };
        if self.def_of(c).types.land {
            self.w3ce_note_use(&used);
            self.w3ce_ride(&used, zcc + 1);
            return true;
        }
        self.w3ce.using = Some(used);
        self.w3ce_choose_costs();
        false
    }

    /// The action to apply: a land played with one of this lane's ways has its costs and limits seen
    /// to, then it's played as any land.
    pub(super) fn w3ce_land_action(&mut self, action: Action) -> Action {
        if !self.w3ce.on {
            return action;
        }
        let (c, tag) = match action {
            Action::PlayLand(c) => (c, None),
            Action::CastFromGraveyardAs(c, t) if t >= W3CE_WAY => (c, Some(t)),
            _ => return action,
        };
        let Some(p) = self.pending.player() else {
            return action;
        };
        // Lane zonecast2: a modal card's land back, from the window that asked which face; the way itself
        // (`tag`) only opens that window.
        if !self.def_of(c).types.land {
            if tag.is_some() {
                return action;
            }
            if let Some(u) = self.w3ce.using.take_if(|u| u.card == c) {
                self.w3ce_note_use(&u);
                self.w3ce_ride(&u, u.zcc + 1);
                self.w3ce.land = Some((c, self.graveyard_types_used[p][3]));
                if self.obj(c).owner != p {
                    self.obj_mut(c).playable = Some((p, self.turn)); // whoever plays it controls it
                }
                return action;
            }
        }
        // A modal double-faced card's land back too (CR 712.12): `PlayLand` plays that face.
        let d = self.def_of(c);
        let back = d.back.as_ref().filter(|_| tag.is_none() && d.modal_back);
        let land = d.types.land || back.is_some_and(|b| b.types.land);
        // Hedonist's Trove lets lands be played: `w3ce_permits` asks about the front, `w3ce_land_backs` the back.
        let permitted = || self.w3ce_permits(p, c) || self.w3ce_land_backs(p).contains(&c);
        if !land || (tag.is_none() && !permitted()) {
            return action;
        }
        if let Some(t) = tag {
            self.w3ce_use_way(p, c, t);
        }
        self.w3ce.land = Some((c, self.graveyard_types_used[p][3]));
        if self.obj(c).owner != p {
            self.obj_mut(c).playable = Some((p, self.turn)); // whoever plays it controls it
        }
        Action::PlayLand(c)
    }

    /// The options for the next card the way's costs take, and how many more they take.
    fn w3ce_cost_options(&self, u: &Use) -> (Vec<ObjId>, usize) {
        let need = u.from.way.exile as usize - u.exile.len();
        if need > 0 {
            let mut v = self.w3ce_exile_options(u.player, u.card, &u.from.way);
            v.retain(|c| !u.exile.contains(c));
            return (v, need);
        }
        let need = u.from.way.discard as usize - u.discard.len();
        if need == 0 && u.from.way.sacrifice_land && u.land.is_none() {
            return (self.w4zc2_lands(u.player), 1); // game/w4c_zonecast2.rs
        }
        let hand = self.players[u.player].hand.iter().copied();
        (hand.filter(|c| !u.discard.contains(c)).collect(), need)
    }

    /// Asks for the next card the way costs (all of them, when there's no choice), or opens the
    /// window to cast the spell.
    fn w3ce_choose_costs(&mut self) {
        let Some(mut u) = self.w3ce.using.take() else {
            return;
        };
        let (p, card) = (u.player, u.card);
        loop {
            let (options, need) = self.w3ce_cost_options(&u);
            if need == 0 {
                break;
            }
            if options.len() > need {
                self.w3ce.using = Some(u);
                return self.ask(
                    p,
                    Decision::W3cE {
                        source: card,
                        cost: true,
                    },
                );
            }
            if options.len() < need {
                return self.give_priority(p); // checked as it was offered
            }
            if u.exile.len() < u.from.way.exile as usize {
                u.exile.extend(options);
            } else if u.discard.len() == u.from.way.discard as usize {
                u.land = options.first().copied(); // lane zonecast2
            } else {
                u.discard.extend(options);
            }
        }
        if u.from.way.free {
            self.obj_mut(card).cast_free = true; // lane zonecast2
        }
        // Life for its mana value: the front's was looked at (`w3ce_covered`), so only the front.
        if !u.from.way.life_for_mana {
            let limit = u.from.way.cast_limit();
            self.w4fc_allow(&[card], limit);
            if self.w4fc_two_ways(card, limit) {
                // Each half's own timing: not a creature with its instant Adventure.
                for (c, faces) in self.w3ce_faces(p, u.from.way, &[card], limit) {
                    self.w4fc_only(c, faces);
                }
            }
        }
        // Lane zonecast2's own limits, life for a half's mana value too, with the same timing.
        if let Some(limit) = self.w4zc2_way_limit(p, &u.from.way, u.from.src) {
            self.w4fc_allow(&[card], limit);
            if self.w4fc_two_ways(card, limit) {
                for (c, faces) in self.w3ce_faces(p, u.from.way, &[card], limit) {
                    self.w4fc_only(c, faces);
                }
            }
        }
        self.w3ce.using = Some(u);
        self.w3ce.window = Some(Window {
            cards: vec![card],
            any_type: false,
            after: W3cEAfter::Graveyard,
            then: W3cEThen::Nothing,
            source: (card, 0),
            rest: Vec::new(),
            player: p,
            way: true,
        });
        self.free_casts = vec![card];
        self.free_caster = p;
        self.free_casts_one = true;
        self.lppc.must_free_cast = true;
        self.open_free_casts();
    }

    /// The answer to `Decision::W3cE` with `cost`: a card, or `No` to go back.
    pub(super) fn w3ce_cost_picked(&mut self, p: PlayerId, a: Action) {
        let (Action::Pick(c), Some(u)) = (a, self.w3ce.using.as_mut()) else {
            self.w3ce.using = None;
            return self.give_priority(p);
        };
        if u.exile.len() < u.from.way.exile as usize {
            u.exile.push(c);
        } else if u.discard.len() == u.from.way.discard as usize {
            u.land = Some(c); // lane zonecast2
        } else {
            u.discard.push(c);
        }
        self.w3ce_choose_costs();
    }

    /// The way pricing `c` now: one being listed, one being used, or the one it was cast with.
    fn w3ce_way_of(&self, c: ObjId) -> Option<&W3cEWay> {
        let zcc = self.obj(c).zcc;
        if let Some(t) = self.w3ce.trial.as_ref().filter(|t| t.cards.contains(&c)) {
            return Some(&t.way);
        }
        self.w3ce
            .using
            .iter()
            .chain(&self.w3ce.casting)
            .find(|u| u.card == c && u.zcc == zcc)
            .map(|u| &u.from.way)
    }

    /// What `c`'s way has its caster pay rather than its mana cost.
    pub(super) fn w3ce_base_cost(&self, c: ObjId) -> Option<ManaCost> {
        let way = self.w3ce_way_of(c)?;
        if way.life_for_mana {
            return Some(ManaCost::default());
        }
        way.mana
    }

    /// The spell's cost with this lane's changes.
    pub(super) fn w3ce_cost(&self, c: ObjId, mut cost: ManaCost) -> ManaCost {
        let o = self.obj(c);
        let window = self.w3ce.window.as_ref().filter(|_| o.zone != Zone::Stack);
        let mut any_type = self.w3ce.any_type.contains(&(c, o.zcc))
            || window.is_some_and(|w| w.any_type && w.cards.contains(&c));
        if let Some(e) = self.w3ce_perm(c) {
            cost.generic = cost.generic.saturating_sub(e.play.less);
            if e.play.affinity {
                let artifacts = self
                    .permanents(e.player)
                    .filter(|&x| self.types_of(x).artifact)
                    .count();
                cost.generic = cost.generic.saturating_sub(artifacts.min(255) as u8);
            }
            any_type |= e.play.mana == W3cEMana::AnyType;
            let less = self.w4zc2_undaunted(e.card, e.zcc, e.player); // game/w4c_zonecast2.rs
            cost.generic = cost.generic.saturating_sub(less);
        }
        let p = self.w3ce_caster(c);
        let from_there = match o.zone {
            Zone::Stack => o.graveyard_origin || o.from_exile,
            zone => matches!(zone, Zone::Graveyard | Zone::Exile),
        };
        for x in self.battlefield.iter().copied() {
            let e = &self.def_of(x).zones.w3c_e;
            if e.opponents_graveyard_exile_tax == 0 && e.not_owned_less == 0 || self.lost_abilities(x) {
                continue;
            }
            if self.obj(x).controller == p {
                if o.owner != p {
                    cost.generic = cost.generic.saturating_sub(e.not_owned_less);
                }
            } else if from_there {
                cost.generic = cost.generic.saturating_add(e.opponents_graveyard_exile_tax);
            }
        }
        if any_type {
            cost = any_type_cost(cost);
        }
        cost
    }

    /// Cards in the graveyard `card`'s way exiles, which delve can't.
    pub(super) fn w3ce_reserved(&self, card: ObjId) -> usize {
        let zcc = self.obj(card).zcc;
        if self.w3ce.trial.as_ref().is_some_and(|t| t.cards.contains(&card)) {
            return self.w3ce_way_of(card).map_or(0, |w| w.exile as usize);
        }
        self.w3ce
            .using
            .iter()
            .chain(&self.w3ce.casting)
            .find(|u| u.card == card && u.zcc == zcc && !u.paid)
            .map_or(0, |u| u.exile.len())
    }

    /// Drops the cards about to be exiled as part of a way's cost.
    pub(super) fn w3ce_not_spoken_for(&self, cards: &mut Vec<ObjId>) {
        cards.retain(|x| !self.w3ce.casting.iter().any(|u| !u.paid && u.exile.contains(x)));
    }

    /// The card is about to be put on the stack as `p` casts it. Whether it's exiled instead of
    /// going to a graveyard from there.
    pub(super) fn w3ce_cast(&mut self, p: PlayerId, card: ObjId) -> bool {
        let zcc = self.obj(card).zcc;
        let objects = &self.objects;
        self.w3ce
            .casting
            .retain(|u| objects[u.card.0 as usize].zcc == u.zcc);
        let mut exiled = false;
        if let Some(mut u) = self.w3ce.using.take_if(|u| u.card == card && u.zcc == zcc) {
            u.zcc = zcc + 1;
            exiled = u.from.way.exile_after;
            self.w3ce_note_use(&u);
            self.w3ce.casting.push(u);
        }
        let window = self
            .w3ce
            .window
            .as_ref()
            .filter(|w| !w.way && w.player == p && w.cards.contains(&card))
            .map(|w| (w.any_type, w.after, w.then, w.source));
        let Some((any_type, after, then, source)) = window else {
            return exiled;
        };
        if any_type {
            self.w3ce.any_type.push((card, zcc + 1));
        }
        match after {
            W3cEAfter::Graveyard => {}
            W3cEAfter::Exile => exiled = true,
        }
        match then {
            W3cEThen::Nothing => {}
            W3cEThen::CounterOnSource => {
                let o = self.obj(source.0);
                if o.zone == Zone::Battlefield && o.zcc == source.1 {
                    self.add_counters(source.0, 1);
                }
            }
            W3cEThen::OnceEachTurn => {
                self.w3ce.used.push((source.0, source.1, u32::MAX, self.turn));
            }
        }
        exiled
    }

    /// A limited way is used up.
    fn w3ce_note_use(&mut self, u: &Use) {
        if u.from.single {
            self.w3ce.turn_ways.retain(|e| e.1 != u.from.n);
        } else if let (Some((x, z)), false) = (u.from.src, u.from.way.once == W3cEOnce::AnyTime) {
            self.w3ce.used.push((x, z, u.from.n, self.turn));
        }
    }

    /// What the way does to the permanent as it enters, as that object.
    fn w3ce_ride(&mut self, u: &Use, zcc: u32) {
        let way = u.from.way;
        self.w3ce.rides.retain(|e| e.0 != u.card);
        self.w3ce
            .rides
            .push((u.card, zcc, way.enters_tapped, way.exile_if_leaves));
    }

    /// The spell's mana is paid; now the way's other costs (CR 601.2h).
    pub(super) fn w3ce_pay(&mut self, p: PlayerId, card: ObjId) {
        let zcc = self.obj(card).zcc;
        let Some(u) = self
            .w3ce
            .casting
            .iter_mut()
            .find(|u| u.card == card && u.zcc == zcc && !u.paid)
        else {
            return;
        };
        u.paid = true;
        let u = u.clone();
        let way = u.from.way;
        for &c in &u.exile {
            if self.obj(c).zone == Zone::Graveyard {
                self.move_to(c, Zone::Exile);
            }
        }
        for &c in &u.discard {
            if self.obj(c).zone == Zone::Hand {
                self.move_to(c, Zone::Graveyard); // discarded
            }
        }
        if let Some(land) = u.land {
            self.w4zc2_sacrifice_land(p, land); // game/w4c_zonecast2.rs
        }
        let mv = if way.life_for_mana {
            self.def_of(card).cost.mana_value() as i32
        } else {
            0
        };
        let mv = if way.life_for_mana && self.w4zc2.on {
            self.w4zc2_spell_mv(card) as i32 // the half that was cast (game/w4c_zonecast2.rs)
        } else {
            mv
        };
        if way.life + mv > 0 {
            self.pay_life(p, way.life + mv);
        }
        if way.escape {
            self.escaped.retain(|e| e.0 != card);
            self.escaped.push((card, zcc + 1));
            self.w4zc2_escaped((card, zcc + 1), &u.exile); // Skyway Robber (game/w4c_zonecast2.rs)
        }
        self.w3ce_ride(&u, zcc + 1);
    }

    /// A permanent has just entered: what the way it was cast or played with does to it.
    pub(super) fn w3ce_entered(&mut self, id: ObjId, from: Zone) {
        if from == Zone::Exile && self.types_of(id).land {
            let when = When::LaneW3cE(W3cEWhen::LandYouControlEntersFromExile);
            self.fire(self.obj(id).controller, when, None);
        }
        let zcc = self.obj(id).zcc;
        let Some(i) = self.w3ce.rides.iter().position(|e| e.0 == id && e.1 == zcc) else {
            return;
        };
        let (_, _, tapped, exiled) = self.w3ce.rides.remove(i);
        let o = self.obj_mut(id);
        o.tapped |= tapped;
        o.corpse_counter |= exiled;
    }

    /// Drops the casts this lane's permissions and ways don't allow.
    pub(super) fn w3ce_filter(&self, p: PlayerId, v: &mut Vec<Action>) {
        v.retain(|a| {
            let c = match *a {
                Action::CastFromGraveyard(c) | Action::CastOmen(c) | Action::CastFlashback(c) => c,
                _ => match cast_card(a) {
                    Some(c) => c,
                    None => return true,
                },
            };
            let o = self.obj(c);
            if self.def_of(c).zones.w3c_e.only_from_graveyard && o.zone != Zone::Graveyard {
                return false; // Haakon
            }
            // Prototyped isn't another cost (CR 719), in lane zonecast2's own windows.
            if matches!(*a, Action::CastAlternative(_)) && self.w4zc2_prototype(c) {
                return true;
            }
            if let Some(u) = self.w3ce.using.as_ref().filter(|u| u.card == c) {
                if !self.w4zc2_quest_x(&u.from.way, u.from.src, a) {
                    return false; // Arcade Gannon
                }
            }
            // Without paying its mana cost: X is 0 (CR 107.3b), and no other alternative cost.
            let window = self.w3ce.window.as_ref();
            let ours = window.is_some_and(|w| w.cards.contains(&c))
                || self.w3ce_perm(c).is_some()
                || o.plotted.is_some_and(|e| e.1 == o.zcc);
            if ours && o.cast_free && matches!(*a, Action::CastX(_, 1..) | Action::CastAlternative(_)) {
                return false;
            }
            // Nor a card exiled, a creature sacrificed or energy paid instead (game/w4c_facex.rs).
            if ours && o.cast_free && matches!(*a, Action::CastWith(_, x) if self.w4fx_paid_with(c, x)) {
                return false;
            }
            match self.w3ce.using.as_ref().filter(|u| u.card == c) {
                Some(u) => self.w3ce_way_allows(p, &u.from.way, &u.exile, &u.discard, a),
                None => true,
            }
        });
    }

    /// A cast window closed. The player who gets priority, if it was opened from priority.
    pub(super) fn w3ce_window_closed(&mut self) -> Option<PlayerId> {
        self.w3ce.using = None;
        let w = self.w3ce.window.take()?;
        self.w3ce_rest_to_bottom(w.player, w.rest);
        w.way.then_some(w.player)
    }

    fn w3ce_rest_to_bottom(&mut self, p: PlayerId, rest: Vec<(ObjId, u32)>) {
        let mut there = Vec::new();
        for (c, z) in rest {
            if matches!(self.obj(c).zone, Zone::Exile | Zone::Library) && self.obj(c).zcc == z {
                if self.obj(c).zone == Zone::Exile {
                    self.move_to(c, Zone::Library);
                }
                if self.obj(c).zone == Zone::Library {
                    there.push(c);
                }
            }
        }
        // Each goes to its owner's library, `p`'s first.
        let n = self.n_players();
        for q in (0..n).map(|k| (p + k) % n) {
            let theirs: Vec<ObjId> = there
                .iter()
                .copied()
                .filter(|&c| self.obj(c).owner == q)
                .collect();
            if !theirs.is_empty() {
                self.put_among_rest(q, theirs, false);
            }
        }
    }

    // ----- Triggers -----

    /// `p` cast the spell: "whenever you cast a spell from your graveyard" and the like.
    pub(super) fn w3ce_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let o = self.obj(card);
        let (grave, not_hand) = (o.graveyard_origin && o.owner == p, !o.from_hand);
        if grave {
            self.fire_with_extra(p, When::LaneW3cE(W3cEWhen::YouCastFromYourGraveyard), card);
        }
        if !not_hand {
            let when = When::LaneW3cE(W3cEWhen::PlayerCastsFromHand);
            for x in self.battlefield.clone() {
                let triggers = &self.def_of(x).triggers;
                let hits: Vec<usize> = (0..triggers.len())
                    .filter(|&n| triggers[n].when == when)
                    .collect();
                if hits.is_empty() || self.lost_abilities(x) {
                    continue;
                }
                let k = self.obj(x).controller;
                for n in hits {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n as _),
                        extra: Some(card),
                        about: Some(p),
                        ..Game::casting(x, k)
                    });
                }
            }
        }
        if not_hand {
            for c in self.players[p].graveyard.clone() {
                self.fire_source(c, When::LaneW3cE(W3cEWhen::InGraveyardYouCastNotFromHand));
            }
        }
    }

    // ----- Granted graveyard abilities -----

    /// The abilities granted to the card in its owner's graveyard, after all its others.
    pub(super) fn w3ce_granted_of(&self, id: ObjId) -> Vec<&'static Activated> {
        let mut v = Vec::new();
        let o = self.obj(id);
        if !self.w3ce.on || o.zone != Zone::Graveyard {
            return v;
        }
        let d = self.def_of(id);
        let ability = |kind: W3cEGranted| match kind {
            W3cEGranted::Unearth(cost) => Some(granted_ability(kind, cost)),
            // No mana cost: the scavenge cost can't be paid (CR 202.1b).
            W3cEGranted::Scavenge if d.zones.no_mana_cost => None,
            W3cEGranted::Scavenge => Some(granted_ability(kind, d.cost)),
        };
        for x in self.permanents(o.owner) {
            let given = &self.def_of(x).zones.w3c_e.graveyard_abilities;
            if given.is_empty() || self.lost_abilities(x) {
                continue;
            }
            for &(cards, kind) in given {
                if self.w3ce_matches(cards, id) {
                    v.extend(ability(kind));
                }
            }
        }
        for &(c, z, grant) in &self.w3ce.grants {
            if let (true, W3cEGrant::Ability(kind)) = (c == id && z == o.zcc, grant) {
                v.extend(ability(kind));
            }
        }
        v
    }

    /// Ability `n` of the card, the `k`-th after all it has otherwise: one granted to it here.
    pub(super) fn w3ce_activated(&self, id: ObjId, n: usize, k: usize) -> Option<&Activated> {
        match self.w3ce_granted_of(id).get(k) {
            Some(&a) => Some(a),
            None => self.w3ce_granted_was(id, n),
        }
    }

    /// The granted ability `n` was activated as, now that the card has left the graveyard or lost it.
    fn w3ce_granted_was(&self, id: ObjId, n: usize) -> Option<&Activated> {
        if n < self.def_of(id).activated.len() {
            return None;
        }
        let ours = |a: &Activated| {
            a.from_graveyard
                && a.ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::Unearth | Effect::LaneW3cE(W3cEEffect::Scavenge)))
        };
        self.activated_snapshots
            .iter()
            .find(|e| e.0 == id && e.1 == n && ours(&e.2))
            .map(|e| &e.2)
    }

    /// An ability of the card is being activated: its power now, for scavenge ("equal to the power
    /// of the card you exiled").
    pub(super) fn w3ce_note_power(&mut self, id: ObjId) {
        if self.obj(id).zone == Zone::Graveyard {
            let power = self.power(id);
            self.w3ce.powers.retain(|e| e.0 != id);
            self.w3ce.powers.push((id, power));
        }
    }

    /// The card is about to be discarded to cycle it.
    pub(super) fn w3ce_cycling(&mut self, id: ObjId) {
        self.w3ce.cycling = Some((id, self.obj(id).zcc));
    }

    /// Abandoned Sarcophagus: a card with cycling, headed for its owner's graveyard and not cycled,
    /// is exiled instead.
    pub(super) fn w3ce_exiled_instead(&self, id: ObjId, owner: PlayerId) -> bool {
        self.w3ce_matches(W3cECards::Cycling, id)
            && self.w3ce.cycling != Some((id, self.obj(id).zcc))
            && !self.is_token(id)
            && self
                .permanents(owner)
                .any(|x| self.def_of(x).zones.w3c_e.exiles_uncycled && !self.lost_abilities(x))
    }

    // ----- Effects -----

    fn w3ce_count(&self, item: &StackItem, n: W3cEN) -> usize {
        match n {
            W3cEN::Fixed(n) => n as usize,
            W3cEN::X => item.x as usize,
            W3cEN::ManaSpent => self.obj(item.source).mana_spent as usize,
            W3cEN::PlusSpellsCastThisTurn(n) => {
                n as usize
                    + (0..self.n_players())
                        .map(|q| self.spells_cast[q] as usize)
                        .sum::<usize>()
            }
        }
    }

    fn w3ce_players(&mut self, item: &StackItem, legal: &[bool], who: W3cEWho) -> Vec<PlayerId> {
        match who {
            W3cEWho::Who(w) => self.players_for(item, legal, w),
            W3cEWho::EachPlayer => self.seats().collect(),
            W3cEWho::DamagedPlayer => vec![self.damaged_player(item)],
            W3cEWho::RandomOpponent => {
                let all: Vec<PlayerId> = self.opponents(item.controller).collect();
                if all.is_empty() {
                    return Vec::new();
                }
                vec![all[self.rng.below(all.len())]]
            }
        }
    }

    /// Exiles the top card of `q`'s library, if it goes there.
    fn w3ce_exile_top(&mut self, q: PlayerId) -> Option<ObjId> {
        let c = *self.players[q].library.last()?;
        self.move_to(c, Zone::Exile);
        (self.obj(c).zone == Zone::Exile).then_some(c)
    }

    fn w3ce_link(&mut self, src: (ObjId, u32), c: ObjId) {
        let zcc = self.obj(c).zcc;
        self.exiled_with.push((src.0, src.1, c, zcc));
    }

    pub(super) fn w3ce_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cEEffect) {
        self.w3ce.on = true;
        let p = item.controller;
        let src = item.source;
        let source = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
        match e {
            W3cEEffect::ExileTop {
                who,
                n,
                play,
                link,
                face_down,
            } => {
                let n = self.w3ce_count(item, n);
                let mut cards = Vec::new();
                for q in self.w3ce_players(item, legal, who) {
                    for _ in 0..n {
                        if self.players[q].library.is_empty() {
                            break;
                        }
                        let Some(c) = self.w3ce_exile_top(q) else {
                            continue; // a commander
                        };
                        cards.push(c);
                        if link {
                            self.w3ce_link(source, c);
                        }
                        if face_down {
                            self.w3ce_face_down(p, c);
                        }
                    }
                }
                self.w3ce.just_exiled = cards.iter().map(|&c| (c, self.obj(c).zcc)).collect();
                if let Some(play) = play {
                    self.w3ce_permit(p, &cards, play);
                }
            }
            W3cEEffect::Shuffle => self.shuffle_library(p),
            W3cEEffect::CountersAndMillTwiceX => {
                let x = self.obj(src).x as usize;
                let there = self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == source.1;
                if x > 0 {
                    if there {
                        self.run_effect(item, legal, Effect::CountersSelf { n: x as i32 });
                    }
                    self.mill(p, 2 * x);
                }
            }
            W3cEEffect::SacrificesGreatestMv { slot } => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    if !self.greatest_mv_sacrifice_options(q).is_empty() {
                        self.ask(q, Decision::SacrificeGreatestMv);
                    }
                }
            }
            W3cEEffect::StopUnlessCardInHand => {
                if self.players[p].hand.is_empty() {
                    if let Some(r) = self.resolving.as_mut() {
                        r.remaining.clear();
                    }
                }
            }
            W3cEEffect::ExileSpellCastAnother => {
                let (Some(spell), Some(q)) = (item.extra, item.about) else {
                    return;
                };
                let at = |i: &StackItem| i.kind == StackKind::Spell && i.source == spell;
                let Some(pos) = self.items.iter().position(at) else {
                    return; // it has left the stack: the player doesn't exile it
                };
                self.items.remove(pos);
                self.move_to(spell, Zone::Exile);
                let mut others = self.w3ce_exiled_with(source);
                others.retain(|&c| c != spell && self.w4fc_any(c, FreeLimit::ANY));
                if self.obj(spell).zone == Zone::Exile {
                    self.w3ce_link(source, spell);
                }
                self.w3ce_offer_one(q, source, others, Vec::new());
            }
            W3cEEffect::ExileSpellWithSource(slot) => {
                if let Some(c) = self.w3ce_exile_spell(item, legal, slot) {
                    self.w3ce_link(source, c);
                }
            }
            W3cEEffect::PlotSpell(slot) => {
                if let Some(c) = self.w3ce_exile_spell(item, legal, slot) {
                    let turn = self.turn;
                    let o = self.obj_mut(c);
                    o.plotted = Some((turn, o.zcc));
                    o.cast_free = true; // as plotting it from hand does
                }
            }
            W3cEEffect::ExileUntil { who, cards } => {
                let mut exiled = Vec::new();
                for q in self.w3ce_players(item, legal, who) {
                    while !self.players[q].library.is_empty() {
                        let Some(c) = self.w3ce_exile_top(q) else {
                            continue; // a commander
                        };
                        exiled.push((c, self.obj(c).zcc));
                        if self.w3ce_matches(cards, c) {
                            break;
                        }
                    }
                }
                self.w3ce.just_exiled = exiled;
                self.w4fc.that_card = true;
            }
            W3cEEffect::LookExileOneOpponentsLifeLost { play } => {
                let lost = |q: PlayerId| match self.life_lost_turn[q] {
                    (t, n) if t == self.turn => n.max(0) as usize,
                    _ => 0,
                };
                let n = self.opponents(p).map(lost).sum();
                self.w3ce_look_one(p, src, p, n, play);
            }
            W3cEEffect::ExileSlot { slot, play } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.move_to(c, Zone::Exile);
                    self.w3ce_permit(p, &[c], play);
                }
            }
            W3cEEffect::ExileAllCreatures { play } => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&c| self.types_of(c).creature)
                    .collect();
                let cards: Vec<ObjId> = all.iter().copied().filter(|&c| !self.is_token(c)).collect();
                for c in all {
                    self.move_to(c, Zone::Exile);
                }
                self.w3ce_permit(p, &cards, play);
            }
            W3cEEffect::ExileTopTokenIfLand { def, play } => {
                if let Some(c) = self.w3ce_exile_top(p) {
                    if self.def_of(c).types.land {
                        let who = Who::You;
                        self.run_effect(item, legal, Effect::CreateToken { who, def, n: 1 });
                    } else {
                        self.w3ce_permit(p, &[c], play);
                    }
                }
            }
            W3cEEffect::LookExileOne { slot, n, play } => {
                let who = Who::TargetPlayer(slot);
                let Some(q) = self.players_for(item, legal, who).first().copied() else {
                    return;
                };
                self.w3ce_look_one(p, src, q, n as usize, play);
            }
            W3cEEffect::LookExileWithSource { may } => {
                let Some(&card) = self.players[p].library.last() else {
                    return;
                };
                if may {
                    self.w3ce.ask = Some(Ask::MayExile { source, card });
                    self.w3ce_ask(p, card);
                } else {
                    self.w3ce_exile_with(p, source, card);
                }
            }
            W3cEEffect::PlayExiledWithSource { play, yours } => {
                let mut cards = self.w3ce_exiled_with(source);
                cards.retain(|&c| !yours || self.obj(c).owner == p);
                self.w3ce_permit(p, &cards, play);
            }
            W3cEEffect::ExileGraveyardWithSource { slot } => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    for c in self.players[q].graveyard.clone() {
                        self.move_to(c, Zone::Exile);
                        if self.obj(c).zone == Zone::Exile {
                            self.w3ce_link(source, c);
                        }
                    }
                }
            }
            W3cEEffect::GrantSlot { slot, grant } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w3ce_grant(c, grant);
                }
            }
            W3cEEffect::GrantYourGraveyard { cards, grant } => {
                for c in self.players[p].graveyard.clone() {
                    if self.w3ce_matches(cards, c) {
                        self.w3ce_grant(c, grant);
                    }
                }
            }
            W3cEEffect::GrantSource { grant } => {
                if self.obj(src).zcc == source.1 {
                    self.w3ce_grant(src, grant);
                }
            }
            W3cEEffect::PermitThisTurn { cards, one } => {
                self.w3ce.turn_way_count += 1;
                let way = W3cEWay {
                    cards,
                    ..W3cEWay::NONE
                };
                let n = self.w3ce.turn_way_count;
                self.w3ce.turn_ways.push((p, n, way, one));
            }
            W3cEEffect::CastNow {
                pool,
                cards,
                mv,
                one,
                free,
                any_type,
                after,
                rest_to_bottom,
                then,
            } => {
                let rest = match pool {
                    W3cEPool::TopOfLibrary(n) => {
                        let library = self.players[p].library.iter().rev();
                        library.take(n as usize).map(|&c| (c, self.obj(c).zcc)).collect()
                    }
                    _ if rest_to_bottom => self.w3ce.just_exiled.clone(),
                    _ => Vec::new(),
                };
                let mark = (source.0, source.1, u32::MAX, self.turn);
                // "That card", "target instant card": the card is one of `cards`, cast in any of its
                // ways. "A spell from among them": the half or face being cast is (game/w4c_freecast.rs).
                let until = std::mem::take(&mut self.w4fc.that_card);
                let that_card =
                    matches!(pool, W3cEPool::Slot(_)) || (until && matches!(pool, W3cEPool::JustExiled));
                let spells = !that_card;
                let limit = if spells {
                    FreeLimit::new(self.w3ce_max_mv(item, mv), cards)
                } else {
                    FreeLimit::ANY
                };
                let castable = if then == W3cEThen::OnceEachTurn && self.w3ce.used.contains(&mark) {
                    Vec::new()
                } else {
                    self.w3ce_pool(item, legal, pool, cards, mv, spells)
                };
                if castable.is_empty() {
                    return self.w3ce_rest_to_bottom(p, rest);
                }
                for &c in &castable {
                    self.obj_mut(c).cast_free = free;
                }
                self.w4fc_allow(&castable, limit);
                self.free_casts = castable.clone();
                self.free_caster = p;
                self.free_casts_one = one;
                self.free_casts_from_library = matches!(pool, W3cEPool::TopOfLibrary(_));
                self.w3ce.window = Some(Window {
                    cards: castable,
                    any_type,
                    after,
                    then,
                    source,
                    rest,
                    player: p,
                    way: false,
                });
            }
            W3cEEffect::CounterNoting(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let x = self.obj(c).x as u32;
                    let cost = self.def_of(c).cost;
                    self.w3ce.noted_mv = cost.mana_value() + x * cost.x as u32;
                }
                self.run_effect(item, legal, Effect::Counter(slot));
            }
            W3cEEffect::CounterExilePermanent { slot, play } => {
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if !self.types_of(c).is_permanent() {
                    return self.run_effect(item, legal, Effect::Counter(slot));
                }
                self.run_effect(item, legal, Effect::CounterExile(slot));
                self.w3ce_permit(p, &[c], play);
            }
            W3cEEffect::MillThenDrain { n, sub, life } => {
                let milled = self.mill(p, n as usize);
                if milled.iter().any(|&c| self.has_subtype(c, sub)) {
                    let opponents: Vec<PlayerId> = self.opponents(p).collect();
                    for q in opponents {
                        self.lose_life(q, life);
                    }
                    self.gain_life(p, life);
                }
            }
            W3cEEffect::MinusPerSubtype { slot, sub } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    self.w3ce_pump(c, -self.w3ce_count_subtype(p, sub));
                }
            }
            W3cEEffect::PumpSelfPerSubtype(sub) => {
                if self.obj(src).zcc == source.1 {
                    self.w3ce_pump(src, self.w3ce_count_subtype(p, sub));
                }
            }
            W3cEEffect::Scavenge => {
                let noted = self.w3ce.powers.iter().find(|e| e.0 == src).map(|e| e.1);
                let power = noted.unwrap_or_else(|| self.power(src));
                if let (Some(c), true) = (Game::slot_object(item, legal, 0), power > 0) {
                    self.add_counters(c, power);
                }
            }
            W3cEEffect::DrawMoreFromGraveyard { n, from_graveyard } => {
                for _ in 0..self.w3ce_if_from_graveyard(src, n, from_graveyard) {
                    self.draw(p);
                }
            }
            W3cEEffect::TokensMoreFromGraveyard {
                def,
                n,
                from_graveyard,
            } => {
                let n = self.w3ce_if_from_graveyard(src, n, from_graveyard);
                let who = Who::You;
                self.run_effect(item, legal, Effect::CreateToken { who, def, n });
            }
        }
    }

    /// "If this spell was cast from a graveyard, ... instead."
    fn w3ce_if_from_graveyard(&self, spell: ObjId, n: u8, from_graveyard: u8) -> u8 {
        let o = self.obj(spell);
        if o.zone == Zone::Stack && o.graveyard_origin {
            from_graveyard
        } else {
            n
        }
    }

    fn w3ce_count_subtype(&self, p: PlayerId, sub: &str) -> i32 {
        self.permanents(p).filter(|&x| self.has_subtype(x, sub)).count() as i32
    }

    /// The creature gets +`n`/+`n` until end of turn.
    fn w3ce_pump(&mut self, c: ObjId, n: i32) {
        if self.obj(c).zone == Zone::Battlefield {
            let zcc = self.obj(c).zcc;
            self.until_eot.push(Modifier {
                obj: c,
                zcc,
                power: n,
                toughness: n,
                keywords: Keywords::NONE,
                dies: None,
            });
        }
    }

    /// "Spells can't be countered." (Lier)
    pub(super) fn w3ce_uncounterable(&self) -> bool {
        self.battlefield
            .iter()
            .any(|&x| self.def_of(x).zones.w3c_e.spells_uncounterable && !self.lost_abilities(x))
    }

    fn w3ce_grant(&mut self, c: ObjId, grant: W3cEGrant) {
        if self.obj(c).zone == Zone::Graveyard {
            let zcc = self.obj(c).zcc;
            self.w3ce.grants.push((c, zcc, grant));
        }
    }

    /// The nonland cards a `CastNow` offers.
    fn w3ce_pool(
        &self,
        item: &StackItem,
        legal: &[bool],
        pool: W3cEPool,
        cards: W3cECards,
        mv: W3cEMv,
        spells: bool,
    ) -> Vec<ObjId> {
        let p = item.controller;
        let src = item.source;
        let source = (src, item.source_zcc.unwrap_or(self.obj(src).zcc));
        let from: Vec<ObjId> = match pool {
            W3cEPool::Slot(n) => Game::slot_object(item, legal, n)
                .filter(|&c| matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile))
                .into_iter()
                .collect(),
            W3cEPool::YourGraveyard => self.players[p].graveyard.clone(),
            W3cEPool::AnyGraveyard => self
                .seats()
                .flat_map(|q| self.players[q].graveyard.clone())
                .collect(),
            W3cEPool::ExiledWithSource => self.w3ce_exiled_with(source),
            W3cEPool::JustExiled => self
                .w3ce
                .just_exiled
                .iter()
                .filter(|&&(c, z)| self.obj(c).zone == Zone::Exile && self.obj(c).zcc == z)
                .map(|e| e.0)
                .collect(),
            W3cEPool::TopOfLibrary(n) => {
                let library = self.players[p].library.iter().rev();
                library.take(n as usize).copied().collect()
            }
            W3cEPool::Source => Some(src)
                .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.obj(c).zcc == source.1)
                .into_iter()
                .collect(),
        };
        let max = self.w3ce_max_mv(item, mv);
        if spells {
            let limit = FreeLimit::new(max, cards);
            return from.into_iter().filter(|&c| self.w4fc_any(c, limit)).collect();
        }
        from.into_iter()
            .filter(|&c| {
                let d = self.def_of(c);
                !d.types.land && self.w3ce_matches(cards, c) && d.cost.mana_value() <= max
            })
            .collect()
    }

    /// The mana value `mv` allows.
    fn w3ce_max_mv(&self, item: &StackItem, mv: W3cEMv) -> u32 {
        let p = item.controller;
        match mv {
            W3cEMv::Any => u32::MAX,
            W3cEMv::AtMostX => item.x as u32,
            W3cEMv::AtMostSubtypeYouControl(s) => {
                self.permanents(p).filter(|&x| self.has_subtype(x, s)).count() as u32
            }
            W3cEMv::AtMostNoted => self.w3ce.noted_mv,
            W3cEMv::AtMostGreatestAttackingPower => self
                .permanents(p)
                .filter(|&x| {
                    self.combat.as_ref().is_some_and(|c| c.attackers.contains(&x))
                        && self.types_of(x).creature
                })
                .map(|x| self.power(x).max(0) as u32)
                .max()
                .unwrap_or(0),
        }
    }

    fn w3ce_ask(&mut self, p: PlayerId, source: ObjId) {
        self.ask(p, Decision::W3cE { source, cost: false });
    }

    /// The legal answers to this lane's decisions.
    pub(super) fn w3ce_legal(&self, cost: bool) -> Vec<Action> {
        if cost {
            let options = self.w3ce.using.as_ref().map(|u| self.w3ce_cost_options(u).0);
            return options
                .unwrap_or_default()
                .into_iter()
                .map(Action::Pick)
                .chain(std::iter::once(Action::No))
                .collect();
        }
        match &self.w3ce.ask {
            Some(Ask::ExileOne { cards, .. }) => cards.iter().copied().map(Action::Pick).collect(),
            Some(Ask::MayExile { .. }) | None => vec![Action::Yes, Action::No],
        }
    }

    /// An answer given as an effect resolves.
    pub(super) fn w3ce_answer(&mut self, p: PlayerId, a: Action) {
        match (self.w3ce.ask.take(), a) {
            (Some(Ask::ExileOne { owner, cards, play }), Action::Pick(c)) => {
                self.w3ce_exile_one(p, owner, &cards, c, play);
            }
            (Some(Ask::MayExile { source, card }), Action::Yes) => self.w3ce_exile_with(p, source, card),
            (Some(Ask::ExileOne { .. } | Ask::MayExile { .. }) | None, _) => {}
        }
    }

    /// As the ability resolves, `p` may cast one of these cards free; `rest` as `Window::rest`.
    fn w3ce_offer_one(
        &mut self,
        p: PlayerId,
        source: (ObjId, u32),
        cards: Vec<ObjId>,
        rest: Vec<(ObjId, u32)>,
    ) {
        if cards.is_empty() {
            return self.w3ce_rest_to_bottom(p, rest);
        }
        for &c in &cards {
            self.obj_mut(c).cast_free = true;
        }
        self.w4fc_allow(&cards, FreeLimit::ANY);
        self.free_casts = cards.clone();
        self.free_caster = p;
        self.free_casts_one = true;
        self.w3ce.window = Some(Window {
            cards,
            any_type: false,
            after: W3cEAfter::Graveyard,
            then: W3cEThen::Nothing,
            source,
            rest,
            player: p,
            way: false,
        });
    }

    /// `p` looks at the top `n` cards of `q`'s library and exiles one of them.
    pub(super) fn w3ce_look_one(&mut self, p: PlayerId, src: ObjId, q: PlayerId, n: usize, play: W3cEPlay) {
        let cards: Vec<ObjId> = self.players[q].library.iter().rev().take(n).copied().collect();
        match cards.as_slice() {
            [] => {}
            &[c] => self.w3ce_exile_one(p, q, &[c], c, play),
            _ => {
                let owner = q;
                self.w3ce.ask = Some(Ask::ExileOne { owner, cards, play });
                self.w3ce_ask(p, src);
            }
        }
    }

    /// Exiles the spell in `slot`. Its card, if it's one (not a copy) and it's in exile now.
    fn w3ce_exile_spell(&mut self, item: &StackItem, legal: &[bool], slot: u8) -> Option<ObjId> {
        let c = Game::slot_object(item, legal, slot)?;
        let at = |i: &StackItem| i.kind == StackKind::Spell && i.source == c;
        let pos = self.items.iter().position(at)?;
        self.items.remove(pos);
        self.move_to(c, Zone::Exile);
        (self.obj(c).zone == Zone::Exile && !self.is_token(c) && !self.obj(c).card_copy).then_some(c)
    }

    /// Who casts `c`, if it's cast from where it is, or is on the stack.
    fn w3ce_caster(&self, c: ObjId) -> PlayerId {
        let o = self.obj(c);
        if o.zone == Zone::Stack {
            return o.controller;
        }
        match (&self.w3ce.window, self.w3ce_perm(c)) {
            (Some(w), _) if w.cards.contains(&c) => w.player,
            (_, Some(e)) => e.player,
            _ if self.free_casts.contains(&c) => self.free_caster,
            _ => match o.playable {
                Some((q, until)) if self.turn <= until => q,
                _ => o.owner,
            },
        }
    }

    /// Exiles `c` face down for `p` to play; the other cards looked at go to the bottom.
    fn w3ce_exile_one(&mut self, p: PlayerId, owner: PlayerId, cards: &[ObjId], c: ObjId, play: W3cEPlay) {
        self.move_to(c, Zone::Exile);
        self.w3ce_permit(p, &[c], play);
        let rest: Vec<ObjId> = cards.iter().copied().filter(|&x| x != c).collect();
        if play.rest_to_graveyard {
            for x in rest {
                self.move_to(x, Zone::Graveyard);
            }
        } else if !rest.is_empty() {
            self.put_among_rest(owner, rest, false);
        }
    }

    fn w3ce_exile_with(&mut self, p: PlayerId, source: (ObjId, u32), card: ObjId) {
        self.move_to(card, Zone::Exile);
        if self.obj(card).zone == Zone::Exile {
            self.w3ce_link(source, card);
            self.w3ce_face_down(p, card);
        }
    }
}

/// What game/w4c_zonecast2.rs (push 4, lane zonecast2) needs of this lane's private state.
impl Game {
    /// `p` has the way until end of turn; `single`: for one card.
    pub(super) fn w3ce_give_turn_way(&mut self, p: PlayerId, way: W3cEWay, single: bool) {
        self.w3ce.on = true;
        self.w3ce.turn_way_count += 1;
        let n = self.w3ce.turn_way_count;
        self.w3ce.turn_ways.push((p, n, way, single));
    }

    /// Exiles the top card of each of these players' libraries. The cards now in exile.
    pub(super) fn w3ce_exile_tops(&mut self, players: &[PlayerId]) -> Vec<ObjId> {
        players.iter().filter_map(|&q| self.w3ce_exile_top(q)).collect()
    }

    /// The way pricing the card now, if any.
    pub(super) fn w3ce_way_on(&self, c: ObjId) -> Option<&W3cEWay> {
        self.w3ce_way_of(c)
    }

    /// Whether the open cast window is one to cast this card with a way.
    pub(super) fn w3ce_way_window(&self, c: ObjId) -> bool {
        let window = self.w3ce.window.as_ref();
        window.is_some_and(|w| w.way && w.cards.contains(&c))
    }

    /// The way lets `c`, a modal card with a nonland front, be played as its land back: "you may play lands
    /// ... from among" cards takes any face that fits. A way with nothing to pay or track adds to the
    /// ordinary actions instead, where the land back is a `PlayLand` already.
    fn w3ce_plays_back(&self, r: &WayRef, c: ObjId) -> bool {
        r.way.lands
            && (!r.way.plain() || r.single)
            && self.w4zc2_land_back(c)
            && match r.way.cards {
                W3cECards::Any | W3cECards::Land => true,
                W3cECards::W4zc2(W4zc2Cards::LandOrNoncreature) => true,
                W3cECards::W4zc2(W4zc2Cards::LandMilledThisTurn) => {
                    self.w3ce_matches(W3cECards::MilledThisTurn, c)
                }
                W3cECards::W4zc2(W4zc2Cards::SurveilledThisTurn) => self.w3ce_matches(r.way.cards, c),
                _ => false,
            }
    }

    /// The open window is a way's, for this card, and `p` may play its land back now (CR 305.1, 305.2).
    pub(super) fn w3ce_window_back(&self, p: PlayerId, c: ObjId) -> bool {
        let using = self.w3ce.using.as_ref().filter(|u| (u.card, u.player) == (c, p));
        using.is_some_and(|u| u.zcc == self.obj(c).zcc && self.w3ce_plays_back(&u.from, c))
            && p == self.active
            && matches!(self.step, Step::Main1 | Step::Main2)
            && self.items.is_empty()
            && self.land_play_left(p)
    }

    /// `p` may play the exiled cards as `play` says, from now.
    pub(super) fn w3ce_allow(&mut self, p: PlayerId, cards: &[ObjId], play: W3cEPlay) {
        self.w3ce_permit(p, cards, play);
    }

    /// `p` exiles cards from the top of their library until they exile a nonland card. The cards
    /// exiled, with their zone-change counts, and that card.
    pub(super) fn w3ce_exile_until_nonland(&mut self, p: PlayerId) -> (Vec<(ObjId, u32)>, Option<ObjId>) {
        let mut exiled = Vec::new();
        while !self.players[p].library.is_empty() {
            let Some(c) = self.w3ce_exile_top(p) else {
                continue; // a commander
            };
            exiled.push((c, self.obj(c).zcc));
            if !self.def_of(c).types.land {
                return (exiled, Some(c));
            }
        }
        (exiled, None)
    }

    /// `p` may cast one of these cards free, now; `rest` goes to the bottom of `p`'s library in a
    /// random order, but for what was cast.
    pub(super) fn w3ce_offer(
        &mut self,
        p: PlayerId,
        source: (ObjId, u32),
        cards: Vec<ObjId>,
        rest: Vec<(ObjId, u32)>,
    ) {
        self.w3ce.on = true;
        self.w3ce_offer_one(p, source, cards, rest);
    }

    /// These players, as lane E's effects find them.
    pub(super) fn w3ce_who(&mut self, item: &StackItem, legal: &[bool], who: W3cEWho) -> Vec<PlayerId> {
        self.w3ce_players(item, legal, who)
    }

    /// Those still in exile go to the bottom of `p`'s library in a random order.
    pub(super) fn w3ce_bottom(&mut self, p: PlayerId, rest: Vec<(ObjId, u32)>) {
        self.w3ce_rest_to_bottom(p, rest);
    }

    /// Ends `p`'s permission to play the card for as long as it remains exiled.
    pub(super) fn w3ce_revoke(&mut self, p: PlayerId, card: ObjId, zcc: u32) {
        self.w3ce_end_perms(|_, e| {
            (e.card, e.zcc, e.player) == (card, zcc, p) && e.play.until == W3cEUntil::WhileExiled
        });
    }

    /// Cards exiled with a permission to cast them free are free again once a window they were also
    /// in has closed.
    pub(super) fn w3ce_free_again(&mut self) {
        let free: Vec<(ObjId, W3cECards)> = self
            .w3ce
            .perms
            .iter()
            .filter(|e| e.play.mana == W3cEMana::Free && self.obj(e.card).zcc == e.zcc)
            .map(|e| (e.card, e.play.cards))
            .collect();
        for (c, cards) in free {
            self.w4fc_allow(&[c], FreeLimit::spells(cards)); // the window's limits ended with it
            self.w3ce_sync(c);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{Ability, CardDef, Color, Keywords};

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const ESCAPER: usize = 6;

    /// The turn-long, next-turn, next-end-step and while-exiled exilers are cards 2 to 5.
    fn game(n: usize) -> Game {
        let exiler = |until| {
            let effect = Effect::LaneW3cE(W3cEEffect::ExileTop {
                who: W3cEWho::EachPlayer,
                n: W3cEN::Fixed(1),
                play: Some(W3cEPlay::cast(until)),
                link: false,
                face_down: false,
            });
            CardDef::spell("Exiler", "{W}", true, Ability::new(vec![], vec![effect]))
        };
        let mut escaper = CardDef::creature("Escaper", "{1}{W}", 2, 2, Keywords::NONE);
        escaper.zones.w3c_e.ways = vec![W3cEWay {
            from: W3cEFrom::ThisCard,
            ..W3cEWay::escape(2)
        }];
        let defs = vec![
            CardDef::basic_land("Plains", Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, Keywords::NONE),
            exiler(W3cEUntil::EndOfTurn),
            exiler(W3cEUntil::YourNextTurn),
            exiler(W3cEUntil::YourNextEndStep),
            exiler(W3cEUntil::WhileExiled),
            escaper,
        ];
        let mut g = Game::empty(Arc::new(defs), 1, 0);
        g.n_players = n as u8;
        g.auto_pass = false;
        for p in 0..n {
            for _ in 0..4 {
                g.add_card(p, LAND, Zone::Battlefield);
            }
            for _ in 0..20 {
                g.add_card(p, BEAR, Zone::Library);
            }
        }
        g.start_turn(3, 0);
        to_main(&mut g, 3);
        g
    }

    /// Plays on, doing nothing, to the first main phase of `turn` or later.
    fn to_main(g: &mut Game, turn: u32) {
        while g.turn < turn || g.step != Step::Main1 || !matches!(g.pending, Pending::Priority(_)) {
            let legal = g.legal_actions();
            let a = [Action::PassPriority, Action::FinishAttacks, Action::FinishBlocks]
                .into_iter()
                .find(|a| legal.contains(a))
                .unwrap_or(legal[0]);
            g.apply(a).unwrap();
        }
    }

    /// Seat 0 casts an exiler: the card exiled from each library.
    fn exile(g: &mut Game, def: usize) -> Vec<ObjId> {
        let n = g.n_players();
        let c = g.add_card(0, def, Zone::Hand);
        g.apply(Action::Cast(c)).unwrap();
        for _ in 0..n {
            g.apply(Action::PassPriority).unwrap();
        }
        assert_eq!(g.exile.len(), n, "one card from each player");
        g.exile.clone()
    }

    #[test]
    fn permissions_last_as_long_as_they_say_at_two_and_four_seats() {
        for n in [2, 4] {
            for def in 2..6 {
                let mut g = game(n);
                let cards = exile(&mut g, def);
                let castable = |g: &Game| {
                    let legal = g.legal_actions();
                    cards
                        .iter()
                        .filter(|&&c| legal.contains(&Action::Cast(c)))
                        .count()
                };
                assert_eq!(castable(&g), n, "{n} seats, exiler {def}");
                for k in 1..n as u32 {
                    to_main(&mut g, 3 + k);
                    assert_eq!(castable(&g), 0, "another player's turn");
                    let held = g.obj(cards[0]).playable.is_some();
                    assert_eq!(
                        held,
                        def == 3 || def == 5,
                        "{n} seats, exiler {def}, {k} turns on"
                    );
                }
                to_main(&mut g, 3 + n as u32);
                assert_eq!(g.active, 0);
                let held = def == 3 || def == 5;
                assert_eq!(castable(&g), if held { n } else { 0 }, "your next turn");
                to_main(&mut g, 4 + n as u32);
                assert_eq!(g.obj(cards[0]).playable.is_some(), def == 5);
                to_main(&mut g, 3 + 2 * n as u32);
                assert_eq!(castable(&g), if def == 5 { n } else { 0 }, "the turn after");
            }
        }
    }

    #[test]
    fn a_next_end_step_that_has_begun_is_the_next_turns() {
        for n in [2, 4] {
            let mut g = game(n);
            while g.step != Step::End {
                let legal = g.legal_actions();
                let pass = legal.contains(&Action::PassPriority);
                g.apply(if pass {
                    Action::PassPriority
                } else {
                    Action::FinishAttacks
                })
                .unwrap();
            }
            let cards = exile(&mut g, 4);
            to_main(&mut g, 3 + n as u32);
            assert!(g.legal_actions().contains(&Action::Cast(cards[1])), "{n} seats");
            to_main(&mut g, 4 + n as u32);
            assert_eq!(g.obj(cards[1]).playable, None);
        }
    }

    #[test]
    fn a_permission_ends_when_the_card_leaves_exile() {
        let mut g = game(4);
        let cards = exile(&mut g, 5);
        g.move_to(cards[2], Zone::Graveyard);
        g.move_to(cards[2], Zone::Exile);
        to_main(&mut g, 7);
        let legal = g.legal_actions();
        assert!(!legal.contains(&Action::Cast(cards[2])));
        assert!(legal.contains(&Action::Cast(cards[1])));
    }

    #[test]
    fn an_escape_way_asks_for_each_card_and_can_be_called_off() {
        let mut g = game(4);
        let card = g.add_card(0, ESCAPER, Zone::Graveyard);
        g.add_card(0, BEAR, Zone::Graveyard);
        g.add_card(2, BEAR, Zone::Graveyard);
        let offered = |g: &Game| {
            let legal = g.legal_actions();
            legal
                .into_iter()
                .find(|a| matches!(a, Action::CastFromGraveyardAs(..)))
        };
        assert_eq!(offered(&g), None, "one other card of theirs");
        let fodder = [
            g.add_card(0, BEAR, Zone::Graveyard),
            g.add_card(0, BEAR, Zone::Graveyard),
        ];
        let way = offered(&g).unwrap();
        g.apply(way).unwrap();
        assert_eq!(
            g.decision,
            Some(Decision::W3cE {
                source: card,
                cost: true
            })
        );
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(g.legal_actions().len(), 4, "three cards, or no");
        g.apply(Action::No).unwrap();
        assert_eq!(g.pending, Pending::Priority(0));
        g.apply(way).unwrap();
        for c in fodder {
            g.apply(Action::Pick(c)).unwrap();
        }
        assert_eq!(g.legal_actions(), vec![Action::Cast(card)]);
        g.apply(Action::Cast(card)).unwrap();
        assert!(fodder.iter().all(|&c| g.obj(c).zone == Zone::Exile));
        assert_eq!(g.obj(card).zone, Zone::Stack);
    }
}
