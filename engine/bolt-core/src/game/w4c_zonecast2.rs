//! Push 4 core, lane zonecast2: "the next spell you cast this turn has cascade", and more ways to
//! cast or play cards on top of lane E's (game/w3c_e.rs).
//!
//! - **The next spell** ([`W4cZonecast2Effect::NextSpellCascades`]): an entry per resolved ability.
//!   The next matching spell uses up every entry that matches it, each giving it one more cascade
//!   (CR 702.85c), as Yidris's do (game/lp_pb.rs): the granting card's own `When::Never` trigger
//!   with the plain `Effect::Cascade`. A spell cast during a resolution or off cascade counts too
//!   (CR 601.2).
//! - **Ways** ([`W4zc2From`], [`W4zc2Cards`], [`W4zc2While`] and `W3cEWay`'s `free`, `any_color` and
//!   `sacrifice_land`): your hand or the top of your library, one player's graveyard, the cards you
//!   exiled with a fetch counter, or the cards one effect exiled.
//! - **Casts during a resolution** ([`Open`]), where lane E's `CastNow` doesn't reach: a card in a
//!   hand, the top of a library, or one card for each player; paid for with energy or a fixed cost;
//!   and what the ability does once its player has cast the card or not.
//! - **Permissions**: cards playable during any turn their holder attacked with a commander
//!   (Neriv); an attacking player's top card (Cunning Rhetoric); a card its owner chose from their
//!   hand (Fiend of the Shadows). Each stays with the player it was given to.
//! - **Cards other lanes parked**: permissions that last while a permanent remains (The Day of the
//!   Doctor), that end the links of Hostage Taker, that cost the card's owner life (The Ruinous
//!   Powers) or have undaunted (Durnan); spells exiled as they resolve (River Song's Diary); an entry
//!   replaced by exile (Primeval Spawn); one spell for each card type (Aminatou's Augury).
//! - **A land played with one of those ways from another player's graveyard** enters under the
//!   control of the player who plays it (CR 110.2a).
//!
//! Every hook in game.rs is behind [`W4cZonecast2State::on`], set once a card with
//! [`W4cZonecast2Ext`] is in the game or one of this lane's effects resolves. The land rule is behind
//! `W3cEState::on` instead, since any of lane E's ways can reach it.

use super::w3c_e::{W3cECards, W3cEFrom, W3cEMana, W3cEPlay, W3cEUntil, W3cEWay, W3cEWho};
use super::*;
use crate::effect::{W3cCEffect, W3cSpell, W3cTimes, Who};

/// A card's pieces of this lane ([`crate::card::ManaExt::w4c_zonecast2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cZonecast2Ext {
    /// Turns the lane's hooks on; every card with something of the lane sets it.
    pub on: bool,
    /// The index of the `When::Never` trigger with `Effect::Cascade` that
    /// `W4cZonecast2Effect::NextSpellCascades` gives the next spell.
    pub cascade: Option<usize>,
    /// "You may play an additional land on each of your turns" with at least this many of its own
    /// kind of counters (station's charge counters).
    pub extra_land_at: Option<i32>,
    /// The index of the `When::Never` trigger that goes off "whenever an opponent attacks you and/or
    /// one or more planeswalkers you control": once for each such declaration, about that opponent.
    pub attacked: Option<usize>,
    /// The index of the `When::Never` trigger that goes off "whenever a player casts an instant or
    /// sorcery spell from their hand".
    pub from_hand: Option<usize>,
    /// The index of the `When::Never` trigger that goes off "when you cast a spell this way", for a
    /// card exiled by `W4cZonecast2Effect::RandomOpponentsTopToPlay`: its amount is the spell's mana
    /// value, and it's about the spell's owner.
    pub cast_this_way: Option<usize>,
    /// "If this creature would enter and it wasn't cast or no mana was spent to cast it, exile it
    /// instead." So a token copy of it never enters, nor does a permanent entering as a copy of it.
    pub enters_only_for_mana: bool,
    /// Its mana ability makes {C}{C} instead of {C} while you have the initiative.
    pub two_with_initiative: bool,
}

/// Which spell "the next spell" is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2Spells {
    Any,
    Creature,
    Noncreature,
}

/// Where a way's cards are (`W3cEFrom::W4zc2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2From {
    /// Your hand or the top of your library.
    HandOrTop,
    /// This player's graveyard.
    GraveyardOf(PlayerId),
    /// Exile: the cards you exiled that have fetch counters on them.
    Fetched,
    /// Exile: the cards one effect exiled together.
    Batch(u32),
    /// Your graveyard: the artifact and Human cards with mana value up to the number of quest counters
    /// on the permanent the way is printed on.
    QuestGraveyard,
    /// Exile: the cards you may play from there.
    PlayableFromExile,
}

/// Which cards a way covers (`W3cECards::W4zc2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2Cards {
    /// A land card put into a graveyard from a library this turn.
    LandMilledThisTurn,
    /// A card its owner surveilled this turn: put into the graveyard by surveilling, not otherwise.
    SurveilledThisTurn,
    /// A land card (to play), or a noncreature card (to cast).
    LandOrNoncreature,
    ArtifactInstantOrSorcery,
}

/// What `LpPbWhy::W4cZonecast2` asks: `Pick` a card, or `Yes` or `No`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2Why {
    /// An instant or sorcery card in this player's graveyard (Summon: Esper Valigarmanda).
    ExileFromGraveyard(PlayerId),
    /// A card in the asked player's own hand, which the ability's controller may then play (Fiend of
    /// the Shadows).
    ExileFromHand,
    /// `Pick` a land card among those exiled to put onto the battlefield, or `No` (Aminatou's Augury).
    PutLand,
    /// `Yes`: discard three cards; `No`: the spell's controller may cast a spell free (Great
    /// Intelligence's Plan).
    Villainous,
    /// `Pick` another Doctor, up to three, or `No` more (The Day of the Doctor).
    ChooseDoctor,
    /// Exile all other creatures, for 13 damage to you?
    ExileOthers,
    /// `Pick` which of the permanents that would each exile the resolving spell with themselves does
    /// (two River Song's Diaries). Asked of the spell's controller (CR 616.1).
    ExiledWithWhich,
}

/// "As long as ..." on a card's own way (`W3cEWhile::W4zc2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2While {
    /// It has at least this many of its own kind of counters.
    SourceKindCounters(i32),
    /// It's your turn.
    YourTurn,
}

/// "If ..." of a triggered ability (`Condition::W4cZonecast2`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4zc2If {
    /// It escaped ("escapes with ...").
    Escaped,
    /// This many cards or more are exiled with it.
    ExiledWithAtLeast(u8),
}

/// Lane zonecast2's effects ([`crate::Effect::LaneW4cZonecast2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cZonecast2Effect {
    /// "The next [such] spell you cast this turn has cascade."
    NextSpellCascades(W4zc2Spells),
    /// "You may cast a creature spell from that player's graveyard this turn, and you may spend mana
    /// as though it were mana of any color to cast that spell", the damaged player's.
    CreatureSpellFromDamagedPlayersGraveyard,
    /// "Exile the top card of each player's library and put a fetch counter on each of them. Put a
    /// +1/+1 counter on [the source] for each noncreature card exiled this way."
    FetchTopOfEachLibrary,
    /// "Each opponent exiles the top card of their library. You may cast spells from among those
    /// cards this turn", for life equal to the spell's mana value rather than its mana cost.
    CastOpponentsTopsForLife,
    /// "If X is [this] or more, you may cast a [subtype] spell from your hand without paying its mana
    /// cost."
    CastFromHandFreeIfX { at_least: u8, sub: &'static str },
    /// "Exile an instant or sorcery card from each graveyard", with the source.
    ExileInstantOrSorceryFromEachGraveyard,
    /// "If you cast it from your hand, exile cards from the top of your library until you exile a
    /// nonland card. You may cast that card by paying an amount of {E} equal to its mana value rather
    /// than paying its mana cost."
    ExileUntilNonlandCastForEnergy,
    /// "Exile [the graveyard card in this slot]. If you do, copy it. You may cast the copy by paying
    /// {N} rather than paying its mana cost."
    ExileCastCopyFor { slot: u8, generic: u8 },
    /// "Exile cards from the top of your library until you exile a nonland card. You may cast the
    /// exiled card without paying its mana cost if it's a spell with mana value less than or equal to
    /// [the source's] power. Put the exiled cards not cast this way on the bottom of your library in a
    /// random order."
    ExileUntilNonlandFreeUpToPower,
    /// "Each player mills that many cards. For each player, you may cast a card that player milled this
    /// way without paying its mana cost."
    EachPlayerMillsCastOneOfEach,
    /// "Reveal the top card of your library. You may play that card without paying its mana cost. If you
    /// don't, exile it."
    PlayTopFreeOrExile,
    /// "[The player in this slot] may cast a spell from their hand without paying its mana cost. If they
    /// do, you copy that spell. You may choose new targets for the copy. If they don't, you draw a
    /// card."
    TargetCastsFreeYouCopyOrDraw { slot: u8 },
    /// "Exile a number of cards from the top of your library equal to the number of differently named
    /// tokens you control. During any turn you attacked with a commander, you may play those cards."
    ExilePerTokenNamePlayOnCommanderTurns,
    /// "Exile the top card of that player's library. You may play that card for as long as it remains
    /// exiled, and you may spend mana as though it were mana of any color to cast it."
    ExileThatPlayersTopToPlay,
    /// "That player exiles a card from their hand. You may play that card for as long as it remains
    /// exiled", the damaged player.
    DamagedPlayerExilesFromHandToPlay,
    /// After `Effect::ExileUntilSourceLeaves`: "You may cast that card for as long as it remains
    /// exiled, and mana of any type can be spent to cast that spell."
    CastExiledUntilSourceLeaves { slot: u8 },
    /// "Exile the top card of each player's library. Until end of turn, you may play one of those cards.
    /// If you cast a spell this way, pay life equal to its mana value rather than paying its mana cost."
    PlayOneTopOfEachForLife,
    /// "Look at that player's hand. You may cast a spell from among those cards without paying its mana
    /// cost", the damaged player's.
    CastFromDamagedPlayersHand,
    /// "[The player in this slot] exiles cards from the top of their library until they exile a nonland
    /// card. Until end of turn, you may cast that card without paying its mana cost."
    TargetExilesUntilNonlandToCastFree { slot: u8 },
    /// "Exile it instead of putting it into a graveyard as it resolves", the trigger's spell, with the
    /// source.
    ExileSpellAsItResolves,
    /// "Choose one of [the cards exiled with the source] at random. You may cast it without paying its
    /// mana cost."
    CastRandomExiledWithSource,
    /// "Exile cards from the top of your library until you exile a legendary card. You may play that card
    /// for as long as [the source] remains on the battlefield. Put the rest of those exiled cards on the
    /// bottom of your library in a random order."
    ExileUntilLegendaryPlayWhileSourceRemains,
    /// "Choose up to three Doctors. You may exile all other creatures. If you do, [the source] deals 13
    /// damage to you."
    ChooseDoctorsExileOthers,
    /// "Choose an opponent at random. Exile the top card of that player's library. Until end of turn, you
    /// may play that card and you may spend mana as though it were mana of any color to cast it."
    RandomOpponentsTopToPlay,
    /// "Its owner loses life equal to its mana value": `W4cZonecast2Ext::cast_this_way`'s.
    OwnerLosesLife,
    /// Before `Effect::LookAtTop` with `LookTo::PlayFromExile`.
    NoteExile,
    /// After it: the card exiled since `NoteExile` may be cast for as long as it remains exiled, with
    /// undaunted, and not otherwise.
    CastExiledWithUndaunted,
    /// "The owner of [the permanent in this slot] shuffles it into their library, then exiles the top
    /// card of their library. If it's a land card, they put it onto the battlefield. Otherwise, they may
    /// cast it without paying its mana cost."
    SwapForTopCard { slot: u8 },
    /// "Exile cards from the top of your library until you exile a nonland card. You may cast that card
    /// without paying its mana cost."
    ExileUntilNonlandCastFree,
    /// "Exile the top [cards] of your library. You may cast any number of spells with total mana value
    /// [mv] or less from among them without paying their mana costs."
    ExileTopCastFreeUpTo { cards: u8, mv: u8 },
    /// "[The player in slot 0] faces a villainous choice — They discard three cards, or you may cast a
    /// spell from your hand without paying its mana cost."
    VillainousDiscardOrCastFree,
    /// "Exile the top [n] cards of your library. You may put a land card from among them onto the
    /// battlefield. Until end of turn, for each nonland card type, you may cast a spell of that type from
    /// among the exiled cards without paying its mana cost."
    ExileTopCastOneOfEachType(u8),
}

/// A window to cast or play cards as this lane's ability resolves. It uses the engine's free-cast
/// window (`Pending::FreeCast`), where `Action::PassPriority` is "don't".
#[derive(Clone, Debug)]
struct Open {
    player: PlayerId,
    /// Each with its zone-change count.
    cards: Vec<(ObjId, u32)>,
    kind: Kind,
    /// The cards cast so far.
    cast: Vec<ObjId>,
}

#[derive(Clone, Debug)]
enum Kind {
    Plain,
    /// The spell costs energy equal to its mana value.
    Energy,
    /// The top card of a library, lands too; exiled if it isn't played.
    PlayOrExile,
    /// One card for each player: whose each card is, as `Open::cards`.
    OnePerPlayer(Vec<PlayerId>),
    /// The ability's controller copies the spell, or draws a card if none was cast.
    CopyOrDraw(Box<StackItem>),
    /// Any number, with total mana value up to this.
    TotalMv(u32),
}

/// A choice being made (`LpPbWhy::W4cZonecast2`).
#[derive(Clone, Debug)]
enum Ask {
    /// The graveyards still to choose from, and the cards chosen: all are exiled together.
    EachGraveyard {
        player: PlayerId,
        source: (ObjId, u32),
        left: Vec<PlayerId>,
        picked: Vec<ObjId>,
    },
    /// Who may play the card.
    FromHand { taker: PlayerId },
    PutLand {
        player: PlayerId,
        cards: Vec<(ObjId, u32)>,
    },
    /// Who may cast a spell if the asked player doesn't discard.
    Villainous { caster: PlayerId },
    /// The Doctors chosen so far.
    Doctors {
        player: PlayerId,
        source: ObjId,
        chosen: Vec<ObjId>,
    },
    /// The resolving spell, exiled with the permanent picked.
    ExiledWithWhich { spell: ObjId },
}

/// The game before the last action, kept only while a permanent that action put onto the battlefield
/// may still turn out to have entered as a copy (`Game::w4zc2_never_entered`).
#[derive(Clone, Debug)]
struct Rewind {
    start: Box<Game>,
    /// The actions since, each with what it answered.
    steps: Vec<(Pending, Option<Decision>, Action)>,
    /// Those permanents, with their zone-change counts there.
    waiting: Vec<(ObjId, u32)>,
    /// How many events those actions have reported.
    told: usize,
}

/// The next spell this player casts this turn has cascade.
#[derive(Clone, Copy, Debug)]
struct Next {
    player: PlayerId,
    turn: u32,
    spells: W4zc2Spells,
    /// The card whose trigger the cascade is.
    source: ObjId,
}

#[derive(Clone, Debug, Default)]
pub struct W4cZonecast2State {
    pub on: bool,
    next: Vec<Next>,
    /// Surveils being answered (the same decision also asks about cards merely looked at).
    surveilling: u32,
    /// Cards surveilled into a graveyard: (the card, its zone-change count there, the turn).
    surveilled: Vec<(ObjId, u32, u32)>,
    /// Exiled cards with a fetch counter: (the card, its zone-change count, who exiled it).
    fetched: Vec<(ObjId, u32, PlayerId)>,
    /// `W4zc2From::Batch`es: (number, the card, its zone-change count, the turn).
    batches: Vec<(u32, ObjId, u32, u32)>,
    batch_count: u32,
    open: Option<Open>,
    ask: Option<Ask>,
    /// Spells of the lane's cards cast from hand: (the card, its zone-change count as the permanent).
    from_hand: Vec<(ObjId, u32)>,
    /// Copies of cards that cost this much generic mana rather than their mana cost.
    priced: Vec<(ObjId, u8)>,
    /// Who last attacked with a commander, and the turn.
    commander_attack: Option<(PlayerId, u32)>,
    /// Cards playable during turns this player attacked with a commander, with their zone-change
    /// counts in exile.
    vanguard: Vec<(ObjId, u32, PlayerId)>,
    /// Spells to be exiled as they resolve: (the spell, its zone-change count on the stack, the
    /// permanent it's exiled with, that one's zone-change count).
    inscribed: Vec<(ObjId, u32, ObjId, u32)>,
    /// Cards playable while a permanent remains on the battlefield: (that permanent, its zone-change
    /// count, the card, its zone-change count in exile, who may play it).
    while_there: Vec<(ObjId, u32, ObjId, u32, PlayerId)>,
    /// Cards whose owner loses life if they're cast: (the card, its zone-change count in exile, who may
    /// play it, the source, the turn).
    tolls: Vec<(ObjId, u32, PlayerId, ObjId, u32)>,
    /// The cards in exile as `NoteExile` resolved.
    noted_exile: Vec<ObjId>,
    /// Exiled cards cast with undaunted, with their zone-change counts in exile.
    undaunted: Vec<(ObjId, u32)>,
    /// Permanents that escaped, with their zone-change counts on the battlefield.
    escaped: Vec<(ObjId, u32)>,
    /// `W4zc2From::Batch`es with one spell for each nonland card type: (number, turn, the types of each
    /// spell cast so far).
    by_type: Vec<(u32, u32, Vec<u8>)>,
    /// Token copies exiled instead of entering, until the effect that made them is done.
    turned_away: Vec<ObjId>,
    /// The game has a card that enters only when cast for mana, and one that may enter as a copy.
    enters_for_mana_seen: bool,
    copier_seen: bool,
    rewind: Option<Rewind>,
    /// Cards that will be exiled instead of entering: (the card, its zone-change count until then, the
    /// cards exiled as it would have entered: The Mimeoplasm's).
    never_enters: Vec<(ObjId, u32, Vec<ObjId>)>,
}

/// The cost with mana spent as though it were mana of any color: any mana pays its colored pips; {C}
/// still needs colorless mana.
pub(super) fn any_color_cost(mut cost: ManaCost) -> ManaCost {
    cost.generic +=
        cost.colored.iter().sum::<u8>() + cost.hybrid.iter().sum::<u8>() + cost.twobrid.iter().sum::<u8>();
    cost.colored = [0; 5];
    cost.hybrid = [0; 10];
    cost.twobrid = [0; 5];
    cost
}

/// The nonland card types of a card, a bit each. Kindred isn't kept by the loader, so it isn't one.
fn nonland_types(t: Types) -> u8 {
    let all = [
        t.artifact,
        t.creature,
        t.enchantment,
        t.instant,
        t.sorcery,
        t.planeswalker,
        t.battle,
    ];
    let bit = |(k, on): (usize, &bool)| (*on as u8) << k;
    all.iter().enumerate().map(bit).sum()
}

/// Whether each of these cards can count for a different one of its types.
fn one_for_each_type(cards: &[u8], used: u8) -> bool {
    let Some((&types, rest)) = cards.split_first() else {
        return true;
    };
    (0..8)
        .map(|k| 1u8 << k)
        .any(|t| types & !used & t != 0 && one_for_each_type(rest, used | t))
}

/// Whether a permanent with this definition may enter as a copy of something.
fn may_enter_as_copy(d: &CardDef) -> bool {
    d.enter_as_copy
        || d.gr_pc.w3c_c.enter.is_some()
        || d.gr_pd.enter_as_copy_of_died_this_turn
        || d.lp_p.enters_as_copy_of_graveyard_creature
        || d.zones.enters_as_copy_of_exiled_graveyard_creature
}

impl Game {
    pub(super) fn w4zc2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4zc2.on |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.mana_ext.w4c_zonecast2 != W4cZonecast2Ext::default());
        self.w4zc2.enters_for_mana_seen |= d.mana_ext.w4c_zonecast2.enters_only_for_mana;
        self.w4zc2.copier_seen |= may_enter_as_copy(d);
    }

    pub(super) fn w4zc2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cZonecast2Effect) {
        self.w4zc2.on = true;
        let p = item.controller;
        let src = item.source;
        let turn = self.turn;
        match e {
            W4cZonecast2Effect::NextSpellCascades(spells) => {
                self.w4zc2.next.retain(|e| e.turn == turn);
                self.w4zc2.next.push(Next {
                    player: p,
                    turn,
                    spells,
                    source: src,
                });
            }
            W4cZonecast2Effect::CreatureSpellFromDamagedPlayersGraveyard => {
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::GraveyardOf(self.damaged_player(item))),
                    cards: W3cECards::Creature,
                    any_color: true,
                    ..W3cEWay::NONE
                };
                self.w3ce_give_turn_way(p, way, true);
            }
            W4cZonecast2Effect::FetchTopOfEachLibrary => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let seats: Vec<PlayerId> = self.seats().collect();
                let cards = self.w3ce_exile_tops(&seats);
                let mut noncreature = 0;
                for &c in &cards {
                    let z = self.obj(c).zcc;
                    self.w4zc2.fetched.push((c, z, p));
                    noncreature += !self.def_of(c).types.creature as i32;
                }
                let o = self.obj(src);
                if noncreature > 0 && o.zone == Zone::Battlefield && o.zcc == zcc {
                    self.add_counters(src, noncreature);
                }
            }
            W4cZonecast2Effect::CastOpponentsTopsForLife => {
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                let cards = self.w3ce_exile_tops(&opponents);
                let n = self.w4zc2_batch(&cards);
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::Batch(n)),
                    alternative: true,
                    life_for_mana: true,
                    ..W3cEWay::NONE
                };
                self.w3ce_give_turn_way(p, way, false);
            }
            W4cZonecast2Effect::CastFromHandFreeIfX { at_least, sub } => {
                if item.x >= at_least {
                    let mut cards = self.w4zc2_nonland(&self.players[p].hand);
                    cards.retain(|&c| self.has_subtype(c, sub));
                    self.w4zc2_open(p, cards, true, Kind::Plain);
                }
            }
            W4cZonecast2Effect::ExileInstantOrSorceryFromEachGraveyard => {
                self.w3ce.on = true;
                let n = self.n_players();
                let all: Vec<PlayerId> = self.seats().collect();
                self.w4zc2.ask = Some(Ask::EachGraveyard {
                    player: p,
                    source: (src, item.source_zcc.unwrap_or(self.obj(src).zcc)),
                    left: (0..n).map(|k| (p + k) % n).filter(|q| all.contains(q)).collect(),
                    picked: Vec::new(),
                });
                self.w4zc2_next_graveyard();
            }
            W4cZonecast2Effect::ExileUntilNonlandCastForEnergy => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                if !self.w4zc2.from_hand.contains(&(src, zcc)) {
                    return;
                }
                let (_, card) = self.w3ce_exile_until_nonland(p);
                let cards = card.into_iter().collect();
                self.w4zc2_open(p, cards, true, Kind::Energy);
            }
            W4cZonecast2Effect::ExileCastCopyFor { slot, generic } => {
                let card = Game::slot_object(item, legal, slot);
                let Some(card) = card.filter(|&c| self.obj(c).zone == Zone::Graveyard) else {
                    return;
                };
                self.move_to(card, Zone::Exile);
                if self.obj(card).zone != Zone::Exile {
                    return; // "If you do"
                }
                let def = self.obj(card).def;
                let copy = self.add_card(p, def, Zone::Exile);
                self.obj_mut(copy).card_copy = true;
                self.w4zc2.priced = vec![(copy, generic)];
                self.w4zc2_open(p, vec![copy], true, Kind::Plain);
            }
            W4cZonecast2Effect::ExileUntilNonlandFreeUpToPower => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let o = self.obj(src);
                let power = if o.zone == Zone::Battlefield && o.zcc == zcc {
                    self.power(src)
                } else {
                    o.last_power
                };
                let (exiled, card) = self.w3ce_exile_until_nonland(p);
                let mut cards: Vec<ObjId> = card.into_iter().collect();
                cards.retain(|&c| self.def_of(c).cost.mana_value() as i32 <= power);
                self.w3ce_offer(p, (src, zcc), cards, exiled);
            }
            W4cZonecast2Effect::EachPlayerMillsCastOneOfEach => {
                let (mut cards, mut whose) = (Vec::new(), Vec::new());
                let seats: Vec<PlayerId> = self.seats().collect();
                for q in seats {
                    let milled = self.mill(q, item.amount.max(0) as usize);
                    for c in self.w4zc2_nonland(&milled) {
                        // A public zone it went to instead counts too (CR 400.7j).
                        if matches!(self.obj(c).zone, Zone::Graveyard | Zone::Exile) {
                            cards.push(c);
                            whose.push(q);
                        }
                    }
                }
                self.w4zc2_open(p, cards, false, Kind::OnePerPlayer(whose));
            }
            W4cZonecast2Effect::PlayTopFreeOrExile => {
                let top = self.players[p].library.last().copied();
                self.w4zc2_open(p, top.into_iter().collect(), true, Kind::PlayOrExile);
            }
            W4cZonecast2Effect::TargetCastsFreeYouCopyOrDraw { slot } => {
                let q = match item.targets.get(slot as usize) {
                    Some(&Chosen::Player(q)) if legal[slot as usize] => q,
                    _ => return,
                };
                let cards = self.w4zc2_nonland(&self.players[q].hand);
                if cards.is_empty() {
                    let draw = Effect::Draw { who: Who::You, n: 1 };
                    return self.run_effect(item, legal, draw);
                }
                self.w4zc2_open(q, cards, true, Kind::CopyOrDraw(Box::new(item.clone())));
            }
            W4cZonecast2Effect::ExilePerTokenNamePlayOnCommanderTurns => {
                let mut names: Vec<&str> = self
                    .permanents(p)
                    .filter(|&x| self.is_token(x))
                    .map(|x| self.def_of(x).name.as_str())
                    .collect();
                names.sort_unstable();
                names.dedup();
                let n = names.len();
                let cards = self.w3ce_exile_tops(&vec![p; n]);
                for &c in &cards {
                    let zcc = self.obj(c).zcc;
                    self.w4zc2.vanguard.push((c, zcc, p));
                }
                if self.w4zc2.commander_attack == Some((p, turn)) {
                    self.w3ce_allow(p, &cards, W3cEPlay::play(W3cEUntil::EndOfTurn));
                }
            }
            W4cZonecast2Effect::ExileThatPlayersTopToPlay => {
                let q = item.about.unwrap_or(self.active);
                let cards = self.w3ce_exile_tops(&[q]);
                let play = W3cEPlay {
                    mana: W3cEMana::AnyColor,
                    ..W3cEPlay::play(W3cEUntil::WhileExiled)
                };
                self.w3ce_allow(p, &cards, play);
            }
            W4cZonecast2Effect::DamagedPlayerExilesFromHandToPlay => {
                let q = self.damaged_player(item);
                self.w4zc2.ask = Some(Ask::FromHand { taker: p });
                match self.players[q].hand.as_slice() {
                    [] => self.w4zc2.ask = None,
                    &[c] => self.w4zc2_decide(W4zc2Why::ExileFromHand, Action::Pick(c)),
                    _ => self.w4zc2_ask(q, src, W4zc2Why::ExileFromHand),
                }
            }
            W4cZonecast2Effect::CastExiledUntilSourceLeaves { slot } => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let card = Game::slot_object(item, legal, slot);
                // Not exiled if the source had already left (CR 610.3c).
                if let Some(c) = card.filter(|&c| !self.is_token(c) && self.links.contains(&(src, zcc, c))) {
                    let play = W3cEPlay::cast(W3cEUntil::WhileExiled).mana(W3cEMana::AnyType);
                    self.w3ce_allow(p, &[c], play);
                }
            }
            W4cZonecast2Effect::PlayOneTopOfEachForLife => {
                let seats: Vec<PlayerId> = self.seats().collect();
                let cards = self.w3ce_exile_tops(&seats);
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::Batch(self.w4zc2_batch(&cards))),
                    lands: true,
                    alternative: true,
                    life_for_mana: true,
                    ..W3cEWay::NONE
                };
                self.w3ce_give_turn_way(p, way, true);
            }
            W4cZonecast2Effect::CastFromDamagedPlayersHand => {
                let q = self.damaged_player(item);
                let cards = self.w4zc2_nonland(&self.players[q].hand);
                self.w4zc2_open(p, cards, true, Kind::Plain);
            }
            W4cZonecast2Effect::TargetExilesUntilNonlandToCastFree { slot } => {
                for q in self.players_for(item, legal, Who::TargetPlayer(slot)) {
                    let (_, card) = self.w3ce_exile_until_nonland(q);
                    let cards: Vec<ObjId> = card.into_iter().collect();
                    let play = W3cEPlay::cast(W3cEUntil::EndOfTurn).mana(W3cEMana::Free);
                    self.w3ce_allow(p, &cards, play);
                }
            }
            W4cZonecast2Effect::ExileSpellAsItResolves => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                if let Some(spell) = item.extra.filter(|&c| self.obj(c).zone == Zone::Stack) {
                    let entry = (spell, self.obj(spell).zcc, src, zcc);
                    self.w4zc2.inscribed.push(entry);
                }
            }
            W4cZonecast2Effect::CastRandomExiledWithSource => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let cards = self.w4zc2_exiled_with(src, zcc);
                if !cards.is_empty() {
                    let card = cards[self.rng.below(cards.len())];
                    let cards = self.w4zc2_nonland(&[card]);
                    self.w4zc2_open(p, cards, true, Kind::Plain);
                }
            }
            W4cZonecast2Effect::ExileUntilLegendaryPlayWhileSourceRemains => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let (mut rest, mut found) = (Vec::new(), None);
                while found.is_none() && !self.players[p].library.is_empty() {
                    for c in self.w3ce_exile_tops(&[p]) {
                        if self.def_of(c).types.legendary {
                            found = Some(c);
                        } else {
                            rest.push((c, self.obj(c).zcc));
                        }
                    }
                }
                // Gone already: the permission never starts (CR 611.2b).
                let there = self.obj(src).zone == Zone::Battlefield && self.obj(src).zcc == zcc;
                if let Some(c) = found.filter(|_| there) {
                    self.w3ce_allow(p, &[c], W3cEPlay::play(W3cEUntil::WhileExiled));
                    let entry = (src, zcc, c, self.obj(c).zcc, p);
                    self.w4zc2.while_there.push(entry);
                }
                self.w3ce_bottom(p, rest);
            }
            W4cZonecast2Effect::ChooseDoctorsExileOthers => {
                self.w4zc2_next_doctor(p, src, Vec::new());
            }
            W4cZonecast2Effect::RandomOpponentsTopToPlay => {
                let who = self.w3ce_who(item, legal, W3cEWho::RandomOpponent);
                let cards = self.w3ce_exile_tops(&who);
                let play = W3cEPlay::play(W3cEUntil::EndOfTurn).mana(W3cEMana::AnyColor);
                self.w3ce_allow(p, &cards, play);
                self.w4zc2.tolls.retain(|e| e.4 == turn);
                for c in cards {
                    let entry = (c, self.obj(c).zcc, p, src, turn);
                    self.w4zc2.tolls.push(entry);
                }
            }
            W4cZonecast2Effect::OwnerLosesLife => {
                if let Some(q) = item.about {
                    self.lose_life(q, item.amount);
                }
            }
            W4cZonecast2Effect::NoteExile => self.w4zc2.noted_exile = self.exile.clone(),
            W4cZonecast2Effect::CastExiledWithUndaunted => {
                let before = std::mem::take(&mut self.w4zc2.noted_exile);
                let new: Vec<ObjId> = self
                    .exile
                    .iter()
                    .copied()
                    .filter(|c| !before.contains(c))
                    .collect();
                for &c in &new {
                    self.obj_mut(c).playable = None;
                    let entry = (c, self.obj(c).zcc);
                    self.w4zc2.undaunted.push(entry);
                }
                self.w3ce_allow(p, &new, W3cEPlay::cast(W3cEUntil::WhileExiled));
            }
            W4cZonecast2Effect::SwapForTopCard { slot } => {
                let Some(x) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                let q = self.obj(x).owner;
                self.move_to(x, Zone::Library);
                self.shuffle_library(q);
                for c in self.w3ce_exile_tops(&[q]) {
                    if self.def_of(c).types.land {
                        self.move_to_under(c, q);
                    } else {
                        self.w4zc2_open(q, vec![c], true, Kind::Plain);
                    }
                }
            }
            W4cZonecast2Effect::ExileUntilNonlandCastFree => {
                let (_, card) = self.w3ce_exile_until_nonland(p);
                self.w4zc2_open(p, card.into_iter().collect(), true, Kind::Plain);
            }
            W4cZonecast2Effect::ExileTopCastFreeUpTo { cards, mv } => {
                let exiled = self.w3ce_exile_tops(&vec![p; cards as usize]);
                let cards = self.w4zc2_nonland(&exiled);
                self.w4zc2_open(p, cards, false, Kind::TotalMv(mv as u32));
            }
            W4cZonecast2Effect::VillainousDiscardOrCastFree => {
                for q in self.players_for(item, legal, Who::TargetPlayer(0)) {
                    self.w4zc2.ask = Some(Ask::Villainous { caster: p });
                    self.w4zc2_ask(q, src, W4zc2Why::Villainous);
                }
            }
            W4cZonecast2Effect::ExileTopCastOneOfEachType(n) => {
                let cards = self.w3ce_exile_tops(&vec![p; n as usize]);
                let batch = self.w4zc2_batch(&cards);
                self.w4zc2.by_type.retain(|e| e.1 == turn);
                self.w4zc2.by_type.push((batch, turn, Vec::new()));
                let way = W3cEWay {
                    from: W3cEFrom::W4zc2(W4zc2From::Batch(batch)),
                    alternative: true,
                    free: true,
                    ..W3cEWay::NONE
                };
                self.w3ce_give_turn_way(p, way, false);
                let lands: Vec<(ObjId, u32)> = cards
                    .into_iter()
                    .filter(|&c| self.def_of(c).types.land)
                    .map(|c| (c, self.obj(c).zcc))
                    .collect();
                if !lands.is_empty() {
                    self.w4zc2.ask = Some(Ask::PutLand {
                        player: p,
                        cards: lands,
                    });
                    self.w4zc2_ask(p, src, W4zc2Why::PutLand);
                }
            }
        }
    }

    /// The number of a new `W4zc2From::Batch` of these exiled cards, for this turn.
    fn w4zc2_batch(&mut self, cards: &[ObjId]) -> u32 {
        let turn = self.turn;
        self.w4zc2.batch_count += 1;
        let n = self.w4zc2.batch_count;
        self.w4zc2.batches.retain(|e| e.3 == turn);
        for &c in cards {
            let z = self.obj(c).zcc;
            self.w4zc2.batches.push((n, c, z, turn));
        }
        n
    }

    /// The cards still in exile that were exiled with this object.
    fn w4zc2_exiled_with(&self, src: ObjId, zcc: u32) -> Vec<ObjId> {
        let with = self.exiled_with.iter().filter(|e| (e.0, e.1) == (src, zcc));
        with.filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
            .collect()
    }

    // ----- Choices -----

    fn w4zc2_ask(&mut self, player: PlayerId, source: ObjId, why: W4zc2Why) {
        let why = LpPbWhy::W4cZonecast2(why);
        self.ask(player, Decision::LpPbAsk { source, player, why });
    }

    /// The legal answers to this lane's choices.
    pub(super) fn w4zc2_legal(&self, player: PlayerId, why: W4zc2Why) -> Vec<Action> {
        let picks = |cards: Vec<ObjId>| cards.into_iter().map(Action::Pick);
        let or_no = |cards: Vec<ObjId>| -> Vec<Action> { picks(cards).chain([Action::No]).collect() };
        match why {
            W4zc2Why::ExileFromGraveyard(q) => picks(self.w4zc2_instants_and_sorceries(q)).collect(),
            W4zc2Why::ExileFromHand => picks(self.players[player].hand.clone()).collect(),
            W4zc2Why::PutLand => match &self.w4zc2.ask {
                Some(Ask::PutLand { cards, .. }) => or_no(cards.iter().map(|e| e.0).collect()),
                _ => vec![Action::No],
            },
            W4zc2Why::ChooseDoctor => match &self.w4zc2.ask {
                Some(Ask::Doctors { chosen, .. }) => or_no(self.w4zc2_doctors(chosen)),
                _ => vec![Action::No],
            },
            W4zc2Why::Villainous | W4zc2Why::ExileOthers => vec![Action::Yes, Action::No],
            W4zc2Why::ExiledWithWhich => match self.w4zc2.ask {
                Some(Ask::ExiledWithWhich { spell }) => picks(self.w4zc2_exilers(spell)).collect(),
                _ => Vec::new(),
            },
        }
    }

    /// The Doctors on the battlefield but for these.
    fn w4zc2_doctors(&self, chosen: &[ObjId]) -> Vec<ObjId> {
        let doctor = |&c: &ObjId| self.has_subtype(c, "Doctor") && !chosen.contains(&c);
        self.battlefield.iter().copied().filter(doctor).collect()
    }

    /// Asks for another Doctor, up to three; then whether to exile all other creatures.
    fn w4zc2_next_doctor(&mut self, player: PlayerId, source: ObjId, chosen: Vec<ObjId>) {
        let more = chosen.len() < 3 && !self.w4zc2_doctors(&chosen).is_empty();
        self.w4zc2.ask = Some(Ask::Doctors {
            player,
            source,
            chosen,
        });
        let why = if more {
            W4zc2Why::ChooseDoctor
        } else {
            W4zc2Why::ExileOthers
        };
        self.w4zc2_ask(player, source, why);
    }

    pub(super) fn w4zc2_decide(&mut self, why: W4zc2Why, a: Action) {
        let Some(mut ask) = self.w4zc2.ask.take() else {
            return;
        };
        match (&mut ask, a) {
            (Ask::EachGraveyard { picked, .. }, Action::Pick(card)) => {
                picked.push(card);
                self.w4zc2.ask = Some(ask);
                self.w4zc2_next_graveyard();
            }
            (&mut Ask::FromHand { taker }, Action::Pick(card)) => {
                self.move_to(card, Zone::Exile);
                self.w3ce_allow(taker, &[card], W3cEPlay::play(W3cEUntil::WhileExiled));
            }
            (&mut Ask::PutLand { player, .. }, Action::Pick(card)) => self.move_to_under(card, player),
            (&mut Ask::ExiledWithWhich { spell }, Action::Pick(x)) => {
                self.w4zc2.inscribed.retain(|e| e.0 != spell || e.2 == x);
            }
            (Ask::Villainous { .. }, Action::Yes) => {
                let who = Who::TargetPlayer(0);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::Discard { who, n: 3 });
                }
            }
            (&mut Ask::Villainous { caster }, Action::No) => {
                let cards = self.w4zc2_nonland(&self.players[caster].hand);
                self.w4zc2_open(caster, cards, true, Kind::Plain);
            }
            (
                Ask::Doctors {
                    player,
                    source,
                    chosen,
                },
                Action::Pick(card),
            ) => {
                let (player, source) = (*player, *source);
                let mut chosen = std::mem::take(chosen);
                chosen.push(card);
                self.w4zc2_next_doctor(player, source, chosen);
            }
            (Ask::Doctors { player, source, .. }, Action::No) => {
                // `No` more Doctors, or not exiling the others: the question asked tells them apart.
                let (player, source) = (*player, *source);
                if why == W4zc2Why::ChooseDoctor {
                    self.w4zc2.ask = Some(ask);
                    self.w4zc2_ask(player, source, W4zc2Why::ExileOthers);
                }
            }
            (
                Ask::Doctors {
                    player,
                    source,
                    chosen,
                },
                Action::Yes,
            ) => {
                let others: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|c| self.types_of(*c).creature && !chosen.contains(c))
                    .collect();
                for c in others {
                    self.move_to(c, Zone::Exile);
                }
                self.deal_damage(*source, Target::Player(*player), 13);
            }
            _ => {}
        }
    }

    fn w4zc2_instants_and_sorceries(&self, q: PlayerId) -> Vec<ObjId> {
        let wanted = |c: ObjId| self.def_of(c).types.instant || self.def_of(c).types.sorcery;
        let graveyard = self.players[q].graveyard.iter().copied();
        graveyard.filter(|&c| wanted(c)).collect()
    }

    /// Asks about the next graveyard with a choice; after the last, exiles the chosen cards.
    fn w4zc2_next_graveyard(&mut self) {
        let Some(Ask::EachGraveyard {
            player,
            source,
            mut left,
            mut picked,
        }) = self.w4zc2.ask.take()
        else {
            return;
        };
        while !left.is_empty() {
            let q = left.remove(0);
            match self.w4zc2_instants_and_sorceries(q).as_slice() {
                [] => {}
                &[c] => picked.push(c),
                _ => {
                    self.w4zc2.ask = Some(Ask::EachGraveyard {
                        player,
                        source,
                        left,
                        picked,
                    });
                    return self.w4zc2_ask(player, source.0, W4zc2Why::ExileFromGraveyard(q));
                }
            }
        }
        for c in picked {
            self.move_to(c, Zone::Exile);
            let o = self.obj(c);
            if o.zone == Zone::Exile {
                let link = (source.0, source.1, c, o.zcc);
                self.exiled_with.push(link);
            }
        }
    }

    // ----- Casts during a resolution -----

    fn w4zc2_nonland(&self, cards: &[ObjId]) -> Vec<ObjId> {
        let nonland = |&c: &ObjId| !self.def_of(c).types.land;
        cards.iter().copied().filter(nonland).collect()
    }

    /// As the ability resolves, `p` may cast these cards without paying their mana costs: `one` of
    /// them, or as `kind` says. The window opens once the ability's effects are done.
    fn w4zc2_open(&mut self, p: PlayerId, cards: Vec<ObjId>, one: bool, kind: Kind) {
        if cards.is_empty() {
            return;
        }
        for &c in &cards {
            self.obj_mut(c).cast_free = true;
        }
        self.w4zc2.open = Some(Open {
            player: p,
            cards: cards.iter().map(|&c| (c, self.obj(c).zcc)).collect(),
            kind,
            cast: Vec::new(),
        });
        self.free_casts = cards;
        self.free_caster = p;
        self.free_casts_one = one;
    }

    /// Zones the open window also takes cards from: the top of a library, for one of the lane's ways
    /// or Djinn of Wishes; graveyards, for The Ur-Sphinx.
    pub(super) fn w4zc2_window_zone(&self, z: Zone) -> bool {
        if !self.w4zc2.on {
            return false;
        }
        match self.w4zc2.open.as_ref().map(|w| &w.kind) {
            Some(Kind::PlayOrExile) => z == Zone::Library,
            Some(Kind::OnePerPlayer(_)) => z == Zone::Graveyard,
            Some(_) => false,
            None => z == Zone::Library && self.w4zc2_library_window(),
        }
    }

    /// The open window lets `p` play this library card as a land: on their turn, with a land play
    /// left (CR 305.2, 305.3).
    pub(super) fn w4zc2_window_land(&self, p: PlayerId, c: ObjId) -> bool {
        let open = self.w4zc2.open.as_ref();
        let d = self.def_of(c);
        let back_land = d.modal_back && d.back.as_ref().is_some_and(|b| b.types.land);
        open.is_some_and(|w| matches!(w.kind, Kind::PlayOrExile) && w.cards.contains(&(c, self.obj(c).zcc)))
            && (d.types.land || back_land)
            && p == self.active
            && self.land_play_left(p)
    }

    /// Drops what the open window doesn't allow: X above 0 and other alternative costs (CR 107.3b,
    /// 118.9a), a second card of one player's, a spell there isn't the energy for.
    pub(super) fn w4zc2_window_filter(&self, p: PlayerId, v: &mut Vec<Action>) {
        let Some(w) = self.w4zc2.open.as_ref().filter(|w| w.player == p) else {
            return;
        };
        let place = |c: ObjId| w.cards.iter().position(|&e| e == (c, self.obj(c).zcc));
        v.retain(|a| {
            let c = match *a {
                Action::CastX(_, 1..) | Action::CastAlternative(_) => return false,
                Action::Cast(c)
                | Action::CastKicked(c)
                | Action::CastWith(c, _)
                | Action::CastModal(c, _)
                | Action::CastX(c, _)
                | Action::PlayLand(c) => c,
                _ => return true,
            };
            let Some(k) = place(c) else {
                return false; // it moved: another object now (CR 400.7)
            };
            match &w.kind {
                Kind::Energy => self.players[p].energy >= self.def_of(c).cost.mana_value(),
                Kind::OnePerPlayer(whose) => {
                    let used = |x: &ObjId| w.cards.iter().position(|e| e.0 == *x).map(|i| whose[i]);
                    !w.cast.iter().any(|x| used(x) == Some(whose[k]))
                }
                Kind::TotalMv(most) => {
                    let mv = |x: ObjId| self.def_of(x).cost.mana_value();
                    w.cast.iter().map(|&x| mv(x)).sum::<u32>() + mv(c) <= *most
                }
                Kind::Plain | Kind::PlayOrExile | Kind::CopyOrDraw(_) => true,
            }
        });
    }

    /// `p` casts the card, still where it was: noted if it's from the open window, and its energy
    /// paid.
    pub(super) fn w4zc2_window_cast(&mut self, p: PlayerId, card: ObjId) {
        let zcc = self.obj(card).zcc;
        let mana_value = self.def_of(card).cost.mana_value();
        let open = self.w4zc2.open.as_mut();
        let Some(w) = open.filter(|w| w.player == p && w.cards.contains(&(card, zcc))) else {
            return;
        };
        w.cast.push(card);
        let energy = matches!(w.kind, Kind::Energy);
        if self.obj(card).owner != p {
            self.obj_mut(card).from_hand = false; // not from `p`'s own hand (Silent-Blade Oni)
        }
        if energy {
            let energy = &mut self.players[p].energy;
            *energy = energy.saturating_sub(mana_value); // CR 107.14
        }
    }

    /// The generic mana that's paid for the card rather than its mana cost, on top of nothing: it's
    /// cast as a free spell otherwise, with X 0.
    pub(super) fn w4zc2_price(&self, c: ObjId) -> u8 {
        self.w4zc2.priced.iter().find(|e| e.0 == c).map_or(0, |e| e.1)
    }

    /// The window closed. True if the ability went on resolving, which gives priority itself.
    pub(super) fn w4zc2_window_closed(&mut self) -> bool {
        self.w3ce_free_again();
        let Some(w) = self.w4zc2.open.take() else {
            return false;
        };
        match w.kind {
            Kind::Plain | Kind::Energy | Kind::OnePerPlayer(_) | Kind::TotalMv(_) => false,
            Kind::PlayOrExile => {
                for (c, zcc) in w.cards {
                    if self.obj(c).zone == Zone::Library && self.obj(c).zcc == zcc {
                        self.move_to(c, Zone::Exile);
                    }
                }
                false
            }
            Kind::CopyOrDraw(mut item) => {
                let then = match w.cast.first() {
                    Some(&spell) => {
                        item.extra = Some(spell);
                        Effect::LaneW3cC(W3cCEffect::CopySpell {
                            of: W3cSpell::Extra,
                            n: W3cTimes::N(1),
                            rider: None,
                            gains: None,
                        })
                    }
                    None => Effect::Draw { who: Who::You, n: 1 },
                };
                let legal = vec![true; item.targets.len()];
                self.resolving = Some(Resolving {
                    item: *item,
                    legal,
                    remaining: VecDeque::from([then]),
                    acts: true,
                });
                self.continue_resolving();
                true
            }
        }
    }

    // ----- Attacks -----

    /// Attackers were declared (CR 508.1, 508.3).
    pub(super) fn w4zc2_attackers_declared(&mut self) {
        let (p, turn) = (self.active, self.turn);
        let Some(combat) = self.combat.as_ref() else {
            return;
        };
        let attackers = combat.attackers.clone();
        let battle = |a: ObjId| {
            let at = combat.at_planeswalker.iter().find(|e| e.0 == a);
            at.is_some_and(|e| self.types_of(e.1).battle)
        };
        let attacked: Vec<PlayerId> = attackers
            .iter()
            .filter(|&&a| !battle(a))
            .map(|&a| self.defending_player(a))
            .collect();
        for k in self
            .opponents(p)
            .filter(|k| attacked.contains(k))
            .collect::<Vec<_>>()
        {
            for x in self.permanents(k).collect::<Vec<_>>() {
                let trigger = self.def_of(x).mana_ext.w4c_zonecast2.attacked;
                if let (Some(n), false) = (trigger, self.lost_abilities(x)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        about: Some(p),
                        ..Game::casting(x, k)
                    });
                }
            }
        }
        if attackers.iter().any(|&a| self.is_commander(a)) {
            self.w4zc2.commander_attack = Some((p, turn));
            let there = |g: &Game, c: ObjId, z: u32| g.obj(c).zone == Zone::Exile && g.obj(c).zcc == z;
            let mut kept = std::mem::take(&mut self.w4zc2.vanguard);
            kept.retain(|e| there(self, e.0, e.1));
            let mine: Vec<ObjId> = kept.iter().filter(|e| e.2 == p).map(|e| e.0).collect();
            self.w4zc2.vanguard = kept;
            if !mine.is_empty() {
                self.w3ce_allow(p, &mine, W3cEPlay::play(W3cEUntil::EndOfTurn));
            }
        }
    }

    // ----- The next spell -----

    /// `p` cast the spell: every "next spell" entry it matches is used up, for one cascade each.
    /// `creature`: whether it was cast as a creature spell; `types` and `mv`: the spell's.
    pub(super) fn w4zc2_spell_cast(
        &mut self,
        p: PlayerId,
        card: ObjId,
        creature: bool,
        types: Types,
        mv: u32,
    ) {
        let turn = self.turn;
        self.w4zc2_cast_from_exile(p, card, mv);
        let o = self.obj(card);
        if o.from_hand && (types.instant || types.sorcery) {
            for x in self.battlefield.clone() {
                let trigger = self.def_of(x).mana_ext.w4c_zonecast2.from_hand;
                if let (Some(n), false) = (trigger, self.lost_abilities(x)) {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(card),
                        ..Game::casting(x, self.obj(x).controller)
                    });
                }
            }
        }
        let o = self.obj(card);
        if o.from_hand && self.def_of(card).mana_ext.w4c_zonecast2.on {
            let entry = (card, o.zcc + 1);
            self.w4zc2.from_hand.retain(|e| e.0 != card);
            self.w4zc2.from_hand.push(entry);
        }
        let next = std::mem::take(&mut self.w4zc2.next);
        for e in next {
            if e.turn != turn {
                continue;
            }
            let matches = e.player == p
                && match e.spells {
                    W4zc2Spells::Any => true,
                    W4zc2Spells::Creature => creature,
                    W4zc2Spells::Noncreature => !creature,
                };
            if !matches {
                self.w4zc2.next.push(e);
                continue;
            }
            let cascade = |x: ObjId| self.def_of(x).mana_ext.w4c_zonecast2.cascade;
            // A copy that has left the battlefield is its own card again: a card with the ability
            // carries the trigger then.
            let source = Some(e.source)
                .filter(|&x| cascade(x).is_some())
                .or_else(|| self.objects.iter().map(|o| o.id).find(|&x| cascade(x).is_some()));
            let Some((source, n)) = source.and_then(|x| Some((x, cascade(x)?))) else {
                continue;
            };
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                ..Game::casting(source, p)
            });
        }
    }

    /// `p` cast the spell from exile: what this lane keeps about the exiled card.
    fn w4zc2_cast_from_exile(&mut self, p: PlayerId, card: ObjId, mv: u32) {
        let o = self.obj(card);
        if !o.from_exile {
            return;
        }
        let (turn, zcc, owner) = (self.turn, o.zcc.saturating_sub(1), o.owner);
        self.links.retain(|e| e.2 != card); // nothing for Hostage Taker to give back any more
        let batches = &self.w4zc2.batches;
        let types = nonland_types(self.def_of(card).types);
        let mut by_type = std::mem::take(&mut self.w4zc2.by_type);
        for e in &mut by_type {
            if batches.contains(&(e.0, card, zcc, turn)) {
                e.2.push(types);
            }
        }
        self.w4zc2.by_type = by_type;
        let toll = self
            .w4zc2
            .tolls
            .iter()
            .position(|e| (e.0, e.1, e.2, e.4) == (card, zcc, p, turn));
        let Some(source) = toll.map(|k| self.w4zc2.tolls.remove(k).3) else {
            return;
        };
        let trigger = |x: ObjId| self.def_of(x).mana_ext.w4c_zonecast2.cast_this_way;
        // As for the next spell's cascade: the trigger of a copy that has left is found on a card with it.
        let source = Some(source)
            .filter(|&x| trigger(x).is_some())
            .or_else(|| self.objects.iter().map(|o| o.id).find(|&x| trigger(x).is_some()));
        if let Some((x, n)) = source.and_then(|x| Some((x, trigger(x)?))) {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(card),
                amount: mv as i32,
                about: Some(owner),
                ..Game::casting(x, p)
            });
        }
    }

    /// The permanents that would each exile this spell with themselves as it resolves.
    fn w4zc2_exilers(&self, spell: ObjId) -> Vec<ObjId> {
        let zcc = self.obj(spell).zcc;
        let mut v = Vec::new();
        for e in &self.w4zc2.inscribed {
            if (e.0, e.1) == (spell, zcc) && !v.contains(&e.2) {
                v.push(e.2);
            }
        }
        v
    }

    /// The resolving item's effects are done, and it's about to leave the stack. If more than one
    /// permanent would exile the spell with itself, its controller chooses which (CR 616.1). True if
    /// asked: `continue_resolving` comes back here after the answer.
    pub(super) fn w4zc2_effects_done(&mut self) -> bool {
        self.w4zc2_forget_turned_away();
        let Some(r) = &self.resolving else {
            return false;
        };
        let (spell, controller) = (r.item.source, r.item.controller);
        let d = self.def_of(spell);
        let bought_back = r.item.kicked && (d.buyback_sacrifice.is_some() || d.zones.buyback_mana);
        if !r.acts
            || r.item.kind != StackKind::Spell
            || bought_back
            || self.obj(spell).zone != Zone::Stack
            || self.w4zc2_exilers(spell).len() < 2
        {
            return false;
        }
        self.w4zc2.ask = Some(Ask::ExiledWithWhich { spell });
        self.w4zc2_ask(controller, spell, W4zc2Why::ExiledWithWhich);
        self.decision.is_some()
    }

    /// The instant or sorcery spell is exiled with a permanent instead of going to a graveyard as it
    /// resolves: the only one that would, or the one chosen (`w4zc2_effects_done`).
    pub(super) fn w4zc2_exiled_as_it_resolves(&mut self, spell: ObjId) -> bool {
        let zcc = self.obj(spell).zcc;
        let entry = self.w4zc2.inscribed.iter().find(|e| (e.0, e.1) == (spell, zcc));
        let Some(&(_, _, x, xz)) = entry else {
            return false;
        };
        self.w4zc2.inscribed.retain(|e| e.0 != spell);
        self.move_to(spell, Zone::Exile);
        let o = self.obj(spell);
        if o.zone == Zone::Exile {
            let link = (x, xz, spell, o.zcc);
            self.exiled_with.push(link);
        }
        true
    }

    // ----- Entering and leaving -----

    /// The card would enter the battlefield, and is exiled instead: it wasn't cast, or for no mana.
    /// So is one that would enter as a copy of such a card (`w4zc2_never_entered`).
    pub(super) fn w4zc2_exiled_instead(&mut self, id: ObjId) -> bool {
        let o = self.obj(id);
        let mut away = self.def_of(id).mana_ext.w4c_zonecast2.enters_only_for_mana
            && (o.zone != Zone::Stack || o.mana_spent == 0);
        let (key, token) = ((id, o.zcc), o.copy_token);
        let answered = self.w4zc2.never_enters.iter().position(|e| (e.0, e.1) == key);
        if let Some(i) = answered {
            away = true;
            for c in self.w4zc2.never_enters.remove(i).2 {
                if self.obj(c).zone == Zone::Graveyard {
                    self.move_to(c, Zone::Exile);
                }
            }
        }
        if away && token {
            self.w4zc2.turned_away.push(id);
        }
        away
    }

    /// `create_token` would make a copy of such a card: a token is never cast, so it's put into exile
    /// instead and ceases to exist. Nothing is made.
    pub(super) fn w4zc2_no_token(&self, def: usize) -> bool {
        self.defs[def].mana_ext.w4c_zonecast2.enters_only_for_mana
    }

    /// The effect that made tokens is done with them. Those exiled instead weren't created: no later
    /// effect finds them, and they aren't attacking.
    pub(super) fn w4zc2_forget_turned_away(&mut self) {
        if self.w4zc2.turned_away.is_empty() {
            return;
        }
        let away = std::mem::take(&mut self.w4zc2.turned_away);
        self.last_created.retain(|x| !away.contains(x));
        if let Some(c) = self.combat.as_mut() {
            c.attackers.retain(|x| !away.contains(x));
            c.at_planeswalker.retain(|e| !away.contains(&e.0));
            c.attacked.retain(|e| !away.contains(&e.0));
        }
        if self.decision.is_some() {
            self.w4zc2.turned_away = away; // the effect goes on with the answer
        }
    }

    // A permanent that may enter as a copy is asked about only once it's there. If it then turns out to
    // be a copy of a card that enters only when cast for mana, it never entered: nothing may have
    // counted it entering, or count it leaving. So the game goes back to before the action that put it
    // there, which is done again with that card exiled instead. The game's random numbers go back too,
    // so all else happens as it did.

    /// An action begins. In a game with both kinds of cards, the game as it is now is kept.
    pub(super) fn w4zc2_before_action(&mut self, action: Action) {
        if !self.w4zc2.enters_for_mana_seen || !self.w4zc2.copier_seen {
            return;
        }
        let step = (self.pending, self.decision.clone(), action);
        if let Some(r) = self.w4zc2.rewind.as_mut().filter(|r| !r.waiting.is_empty()) {
            r.steps.push(step);
            return;
        }
        self.w4zc2.rewind = None;
        let start = Box::new(self.clone());
        self.w4zc2.rewind = Some(Rewind {
            start,
            steps: vec![step],
            waiting: Vec::new(),
            told: 0,
        });
    }

    /// The events so far are reported: the action is done. The kept game goes, unless it may be needed.
    pub(super) fn w4zc2_action_done(&mut self) {
        let told = self.events.len();
        let settled = matches!(self.pending, Pending::Priority(_) | Pending::GameOver);
        if let Some(r) = self.w4zc2.rewind.as_mut() {
            r.told += told;
            if settled || r.waiting.is_empty() {
                self.w4zc2.rewind = None;
            }
        }
    }

    /// The game is about to be imagined with other hidden cards: the kept game has the real ones.
    pub(super) fn w4zc2_forget_rewind(&mut self) {
        self.w4zc2.rewind = None;
    }

    /// A permanent entered. One that may enter as a copy, and wasn't cast for mana, is still to answer.
    pub(super) fn w4zc2_entered(&mut self, id: ObjId, from: Zone) {
        let o = self.obj(id);
        let entered = (id, o.zcc);
        let for_mana = from == Zone::Stack && o.mana_spent > 0;
        if for_mana || !may_enter_as_copy(self.def_of(id)) {
            return;
        }
        if let Some(r) = self.w4zc2.rewind.as_mut() {
            r.waiting.push(entered);
        }
    }

    /// `card`, on the battlefield, is answered to have entered as a copy of what `a` picks. If that's
    /// a card that enters only when cast for mana, and `card` wasn't, it's exiled instead and never
    /// entered. True if so: the game has gone on from there.
    pub(super) fn w4zc2_never_entered(&mut self, card: ObjId, a: Action) -> bool {
        let o = self.obj(card);
        let entered = (card, o.zcc);
        let of = match a {
            Action::Pick(of) if !self.obj(of).face_down && self.w4zc2_no_token(self.obj(of).def) => Some(of),
            _ => None,
        };
        if of.is_none() || o.zone != Zone::Battlefield || (o.was_cast && o.mana_spent > 0) {
            if let Some(r) = self.w4zc2.rewind.as_mut() {
                r.waiting.retain(|&w| w != entered);
            }
            return false;
        }
        let guard = self.cast_guard;
        let kept = self.w4zc2.rewind.take();
        let Some(r) = kept.filter(|r| r.waiting.contains(&entered) && r.start.cast_guard == guard) else {
            // An imagined game, begun after the card entered: it leaves again, and nothing triggers.
            self.triggered.retain(|t| {
                let target = |c: &Chosen| matches!(c, Chosen::Object(x, _) if *x == card);
                t.source != card && t.extra != Some(card) && !t.targets.iter().any(target)
            });
            let n = self.triggered.len();
            self.move_to(card, Zone::Exile);
            self.triggered.truncate(n);
            if self.end_turn {
                self.end_the_turn();
            } else {
                self.give_priority(self.active);
            }
            return true;
        };
        // The Mimeoplasm exiled two cards as it would have entered.
        let mut with = Vec::new();
        if self
            .def_of(card)
            .zones
            .enters_as_copy_of_exiled_graveyard_creature
        {
            for (_, d, a) in &r.steps {
                if let (Some(Decision::EnterAsCopy { card: c }), &Action::Pick(x)) = (d, a) {
                    if *c == card {
                        with.push(x);
                    }
                }
            }
        }
        *self = *r.start;
        self.w4zc2.never_enters.push((card, entered.1 - 1, with));
        // The same actions but for this answer, as long as they still answer the same questions.
        let mut said = Vec::new();
        for (i, (pending, decision, action)) in r.steps[..r.steps.len() - 1].iter().enumerate() {
            if i > 0 && (self.pending != *pending || self.decision != *decision) {
                break;
            }
            match self.apply(*action) {
                Ok(events) => said.extend(events),
                Err(_) => break,
            }
        }
        // What was reported before isn't reported again; only that the card isn't there after all.
        let mut events = vec![Event::Moved {
            card,
            from: Zone::Battlefield,
            to: self.obj(card).zone,
        }];
        events.extend(said.into_iter().skip(r.told));
        if let Some(r) = self.w4zc2.rewind.as_mut() {
            r.told = r.told.saturating_sub(events.len()); // about to be counted again
        }
        self.events = events;
        true
    }

    /// The permanent left the battlefield: cards playable while it remained there no longer are.
    pub(super) fn w4zc2_left_battlefield(&mut self, id: ObjId, zcc: u32) {
        let all = std::mem::take(&mut self.w4zc2.while_there);
        let (over, kept): (Vec<_>, Vec<_>) = all.into_iter().partition(|e| (e.0, e.1) == (id, zcc));
        self.w4zc2.while_there = kept;
        for (_, _, card, z, p) in over {
            self.w3ce_revoke(p, card, z);
        }
    }

    /// The permanent spell is cast with an escape cost that exiles these cards: once it's on the
    /// battlefield, with that zone-change count, they're exiled with it.
    pub(super) fn w4zc2_escaped(&mut self, permanent: (ObjId, u32), exiled: &[ObjId]) {
        if !self.w4zc2.on {
            return;
        }
        self.w4zc2.escaped.retain(|e| e.0 != permanent.0);
        self.w4zc2.escaped.push(permanent);
        for &c in exiled {
            let o = self.obj(c);
            if o.zone == Zone::Exile {
                let link = (permanent.0, permanent.1, c, o.zcc);
                self.exiled_with.push(link);
            }
        }
    }

    /// `Condition::W4cZonecast2`, for the permanent or, if it has left, as it last was there.
    pub(super) fn w4zc2_condition(&self, if_: W4zc2If, x: ObjId) -> bool {
        let o = self.obj(x);
        let zcc = o.zcc.saturating_sub((o.zone != Zone::Battlefield) as u32);
        match if_ {
            W4zc2If::Escaped => self.w4zc2.escaped.contains(&(x, zcc)),
            W4zc2If::ExiledWithAtLeast(n) => self.w4zc2_exiled_with(x, zcc).len() >= n as usize,
        }
    }

    /// How much mana the permanent makes for `p`, `n` without this lane.
    pub(super) fn w4zc2_mana(&self, p: PlayerId, id: ObjId, n: usize) -> usize {
        let two = self.def_of(id).mana_ext.w4c_zonecast2.two_with_initiative;
        if two && self.initiative.is_some_and(|(q, _)| q == p) {
            n.max(2)
        } else {
            n
        }
    }

    /// Undaunted on a card exiled with it: {1} less for each opponent `p` has.
    pub(super) fn w4zc2_undaunted(&self, card: ObjId, zcc: u32, p: PlayerId) -> u8 {
        if self.w4zc2.undaunted.contains(&(card, zcc)) {
            self.opponents(p).count() as u8
        } else {
            0
        }
    }

    // ----- Ways -----

    /// The mana value of an artifact or Human card fits the quest counters on one of `p`'s permanents
    /// with that way, with `x` for its {X}.
    pub(super) fn w4zc2_quest_x(&self, p: PlayerId, c: ObjId, x: u8) -> bool {
        let cost = self.def_of(c).cost;
        let mv = cost.mana_value() + x as u32 * cost.x as u32;
        let quest = |g: &W3cEWay| g.from == W3cEFrom::W4zc2(W4zc2From::QuestGraveyard);
        self.permanents(p).any(|g| {
            self.def_of(g).zones.w3c_e.ways.iter().any(quest) && self.obj(g).quest as i64 >= mv as i64
        })
    }

    /// The cards where a way of this lane finds them; `src`: the permanent it's printed on.
    pub(super) fn w4zc2_from(&self, p: PlayerId, from: W4zc2From, src: Option<(ObjId, u32)>) -> Vec<ObjId> {
        let there = |c: ObjId, z: u32| self.obj(c).zone == Zone::Exile && self.obj(c).zcc == z;
        match from {
            W4zc2From::HandOrTop => {
                let q = &self.players[p];
                q.hand.iter().chain(q.library.last()).copied().collect()
            }
            W4zc2From::GraveyardOf(q) => self.players[q].graveyard.clone(),
            W4zc2From::Fetched => {
                let mine = self.w4zc2.fetched.iter().filter(|e| e.2 == p);
                mine.filter(|e| there(e.0, e.1)).map(|e| e.0).collect()
            }
            W4zc2From::Batch(n) => {
                let batch = self.w4zc2.batches.iter().filter(|e| e.0 == n);
                let mut cards: Vec<ObjId> = batch.filter(|e| there(e.1, e.2)).map(|e| e.1).collect();
                if let Some(e) = self.w4zc2.by_type.iter().find(|e| e.0 == n) {
                    // A card with more than one type counts for whichever leaves the others most room.
                    cards.retain(|&c| {
                        let mut all = e.2.clone();
                        all.push(nonland_types(self.def_of(c).types));
                        one_for_each_type(&all, 0)
                    });
                }
                cards
            }
            W4zc2From::QuestGraveyard => {
                let quest = src.map_or(0, |(x, _)| self.obj(x).quest) as i64;
                let fits = |&c: &ObjId| {
                    let d = self.def_of(c);
                    (d.types.artifact || self.has_subtype(c, "Human")) && d.cost.mana_value() as i64 <= quest
                };
                self.players[p].graveyard.iter().copied().filter(fits).collect()
            }
            W4zc2From::PlayableFromExile => {
                let may = |&c: &ObjId| {
                    let play = self.obj(c).playable;
                    play.is_some_and(|(q, until)| q == p && self.turn <= until) || self.w3ce_permits(p, c)
                };
                self.exile.iter().copied().filter(may).collect()
            }
        }
    }

    /// Whether the card is one of these.
    pub(super) fn w4zc2_matches(&self, cards: W4zc2Cards, c: ObjId) -> bool {
        let t = self.def_of(c).types;
        let o = self.obj(c);
        match cards {
            W4zc2Cards::LandMilledThisTurn => t.land && o.milled_turn == self.turn,
            W4zc2Cards::SurveilledThisTurn => self.w4zc2.surveilled.contains(&(c, o.zcc, self.turn)),
            W4zc2Cards::LandOrNoncreature => t.land || !t.creature,
            W4zc2Cards::ArtifactInstantOrSorcery => t.artifact || t.instant || t.sorcery,
        }
    }

    /// Whether the way's "as long as" holds, for the permanent it's printed on.
    pub(super) fn w4zc2_while(&self, while_: W4zc2While, src: Option<ObjId>) -> bool {
        match while_ {
            W4zc2While::SourceKindCounters(n) => src.is_some_and(|x| self.obj(x).kind_counters >= n),
            W4zc2While::YourTurn => src.is_some_and(|x| self.obj(x).controller == self.active),
        }
    }

    /// The lands a way's "by sacrificing a land" can take.
    pub(super) fn w4zc2_lands(&self, p: PlayerId) -> Vec<ObjId> {
        self.permanents(p)
            .filter(|&x| self.types_of(x).land && !self.cant_be_sacrificed(x))
            .collect()
    }

    /// The land the way's cost takes is sacrificed as the spell is paid for. It may have been tapped
    /// for that mana first; if its own mana ability already sacrificed it, the cost can't be paid.
    pub(super) fn w4zc2_sacrifice_land(&mut self, p: PlayerId, land: ObjId) {
        let o = self.obj(land);
        if o.zone != Zone::Battlefield || o.controller != p {
            self.pay_failed = Some(format!("{land:?}, the land to sacrifice, is gone"));
            return;
        }
        self.move_to(land, Zone::Graveyard);
        self.sacrificed(land, p);
    }

    /// The way the card is being cast with lets any color of mana pay for it.
    pub(super) fn w4zc2_any_color(&self, c: ObjId) -> bool {
        self.w3ce_way_on(c).is_some_and(|w| w.any_color)
    }

    /// The open window is the one to cast the top card of a library with a way.
    pub(super) fn w4zc2_library_window(&self) -> bool {
        let top = |&c: &ObjId| self.obj(c).zone == Zone::Library && self.w3ce_way_window(c);
        self.free_casts.iter().any(top)
    }

    /// The land `p` is playing from another player's graveyard, with a way of lane E's or this
    /// lane's: the player who plays a land controls it (CR 110.2a, 305.1).
    pub(super) fn w4zc2_land_under_you(&self, p: PlayerId, c: ObjId) -> bool {
        let o = self.obj(c);
        self.w3ce.on
            && o.owner != p
            && o.zone == Zone::Graveyard
            && o.playable.is_some_and(|(q, until)| q == p && until == self.turn)
    }

    /// Additional lands `p` may play each turn from permanents with enough counters.
    pub(super) fn w4zc2_extra_lands(&self, p: PlayerId) -> u8 {
        if !self.w4zc2.on {
            return 0;
        }
        let enough = |x: ObjId| {
            let at = self.def_of(x).mana_ext.w4c_zonecast2.extra_land_at;
            at.is_some_and(|n| self.obj(x).kind_counters >= n) && !self.lost_abilities(x)
        };
        self.permanents(p).filter(|&x| enough(x)).count() as u8
    }

    // ----- Surveil -----

    /// A surveil's cards are about to be asked about.
    pub(super) fn w4zc2_surveil(&mut self) {
        self.w4zc2.surveilling += 1;
    }

    /// One of those cards was answered; `last`: none is left.
    pub(super) fn w4zc2_surveil_answered(&mut self, c: ObjId, last: bool) {
        let turn = self.turn;
        let o = self.obj(c);
        if self.w4zc2.surveilling > 0 && o.zone == Zone::Graveyard {
            let entry = (c, o.zcc, turn);
            self.w4zc2.surveilled.retain(|e| e.2 == turn);
            self.w4zc2.surveilled.push(entry);
        }
        if last {
            self.w4zc2.surveilling = self.w4zc2.surveilling.saturating_sub(1);
        }
    }
}
