//! Push 4 core, lane p4: the top cards of a library ([`Effect::LaneW4cP4`]).
//!
//! One effect, [`W4cP4Effect::Look`], covers "look at / reveal / mill the top N cards" and "reveal
//! cards until ...", then taking every matching card, any number, up to N, exactly N or one of them.
//! A [`W4cP4Look`] says:
//! - `who`: whose library, and who chooses;
//! - `from`: how many cards ([`W4cP4From::Top`]) or what to stop at ([`W4cP4From::Until`]);
//! - `how`: looked at (only the chooser sees them), revealed, or milled;
//! - `takes`: what is taken and where it goes, one [`W4cP4Take`] after another, each perhaps only if
//!   nothing was taken before it ("If you don't, ...", [`W4cP4When`]);
//! - `rest`: where the others go.
//!
//! After it, [`W4cP4Effect::OnlyIf`] and [`W4cP4Effect::TokenPerCardBinned`] read what happened.
//!
//! # Rules
//! - A library with fewer cards: as many as there are (CR 609.3; 701.17b for mill).
//! - Every choice is the player's: `Decision::LookPick` ([`Pick::W4cP4`], which names the question; `No`
//!   stops, offered unless more must be taken), one card at a time, and nothing moves until the
//!   choice is complete. Nothing is asked when only one answer is possible, except that a player
//!   looking at cards privately is always shown them.
//! - Cards put onto the battlefield enter together (CR 603.6a: each sees the others enter), tapped as
//!   they enter if they enter tapped (CR 614.1c). An Aura's controller first chooses what it will
//!   enchant from what's there already (CR 303.4f); one that can enchant nothing isn't put (303.4g).
//! - A card that didn't get where it was going (Grafdigger's Cage, an Aura as above) is one of the
//!   rest, and wasn't taken.
//! - "In any order" is the player's choice (`Decision::BottomOrder`); "in a random order" uses the
//!   game's seeded RNG.
//! - A milled card can be taken from whichever public zone it went to (CR 701.17c).
//!
//! Hooks in game.rs run only in a game with a card that needs them ([`W4cP4State::on`], set by
//! `w4p4_note_def`), or while one of this lane's effects is waiting for an answer.

use super::*;

/// A number, counted as the effect runs (CR 608.2h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4Count {
    Fixed(u8),
    /// The X chosen for the spell or ability.
    X,
    XPlusOne,
    /// "That many": the trigger's amount.
    Amount,
    /// The number of lands you control.
    YourLands,
    /// Your life total.
    YourLife,
    /// The power of the creature whose entering triggered this
    /// ([`When::W4cP4CreatureYouControlEnters`]), as it last existed if it's gone.
    EnteringPower,
    /// The loyalty counters on the source, as it last existed if it's gone.
    SourceLoyalty,
    /// What lane A's `Keep` stored earlier in this resolution ("that many", of what was just exiled).
    Kept,
    /// The mana value of the creature just sacrificed (`W4cLooks2Effect::MaySacrificeCreature`).
    SacrificedManaValue,
    /// How many permanents `W4cLooks2Effect::SacrificeX` sacrificed.
    SacrificedX,
}

/// Which cards match, by what's printed on them. Types anything adds to cards in a library count too
/// for subtypes ([`Game::has_subtype`]), as does changeling for creature types (CR 702.73a).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4Match {
    Any,
    Land,
    Creature,
    Artifact,
    Enchantment,
    Planeswalker,
    Instant,
    Sorcery,
    /// A permanent card (CR 110.4a).
    Permanent,
    Legendary,
    Subtype(&'static str),
    /// The creature type chosen for the source.
    SourceChosenType,
    ManaValueAtMost(W4cP4Count),
    /// Shares a creature type with the creature [`W4cP4Effect::MaySacrificeOneThatHit`] sacrificed, or
    /// the one `W4cLooks2Effect::NoteTypesOfAttacker` noted.
    SharesTypeWithSacrificed,
    Not(&'static W4cP4Match),
    All(&'static [W4cP4Match]),
    AnyOf(&'static [W4cP4Match]),
    /// Shares a card type with the permanent `W4cRevealEffect::PutOnBottomNotingTypes` moved.
    SharesCardTypeWithBottomed,
    /// A card with doctor's companion (CR 702.124m).
    DoctorsCompanion,
    /// No colors (CR 105.2c).
    Colorless,
    /// A card with this keyword. Hexproof: or "hexproof from [quality]" (CR 702.11).
    Keyword(Keywords),
    /// The creature type `W4cLooks2Effect::ChooseCreatureType` chose.
    ChosenType,
    /// "The chosen cards": those an earlier take chose ([`W4cP4To::Choose`]) that aren't dealt with.
    Chosen,
}

/// Whose library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4Who {
    You,
    /// Whoever controlled the permanent [`W4cP4Effect::PutOnBottomOfLibrary`] moved.
    ItsController,
}

/// How many cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4From {
    /// The top N.
    Top(W4cP4Count),
    /// From the top until N matching cards have been seen.
    Until(W4cP4Match, W4cP4Count),
    /// No library cards: the player's hand (Dream Cache).
    YourHand,
}

/// Who sees the cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4How {
    /// Only the player looking.
    Look,
    /// Everyone.
    Reveal,
    /// They go to the graveyard first (CR 701.17a).
    Mill,
}

/// How many matching cards are taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4HowMany {
    All,
    AnyNumber,
    UpTo(u8),
    /// This many, or all of them if there are fewer.
    Exactly(u8),
    /// This many, or the second number if the spell was kicked.
    ExactlyOrKicked(u8, u8),
    /// "A [this], a [that], and/or a [...]": up to one card for each (a card that is several of them
    /// counts for one), and at least `least` cards if there are that many.
    OneForEach {
        kinds: &'static [W4cP4Match],
        least: u8,
    },
    /// "A card with [this], a card with [that], and so on": different cards for as many of these as
    /// possible. The player picks what each card is chosen for, so only the cards are asked.
    OneForEachMust(&'static [W4cP4Match]),
    /// Any number with total mana value at most this.
    AnyNumberTotalManaValue(u8),
    /// This many (or all there are), or none; the take after it is what happens with none.
    ExactlyOrNone(u8),
}

/// Where the cards taken go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4To {
    Hand,
    Battlefield,
    BattlefieldTapped,
    /// The top of the library. Several go there one at a time, each on top of the last.
    Top,
    /// The bottom of the library, one at a time, each under the last.
    Bottom,
    /// Nowhere yet: they're "the chosen cards" ([`W4cP4Match::Chosen`]) of the takes after this.
    Choose,
}

/// The question a `Decision::LookPick` of this lane asks ([`Pick::W4cP4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4Ask {
    /// "Choose a card to put into your hand."
    ToHand,
    /// "Choose a card to put onto the battlefield."
    ToBattlefield,
    /// "Choose a card to put onto the battlefield tapped."
    ToBattlefieldTapped,
    /// "Choose a card to put onto the battlefield, or none to put a card into your hand instead."
    ToBattlefieldElseHand,
    /// "Choose a card to put onto the battlefield tapped, or none to put a card into your hand
    /// instead."
    ToBattlefieldTappedElseHand,
    /// "Choose the card to put on top of your library."
    ToTop,
    /// "Choose a card with a listed keyword none of your chosen cards is chosen for."
    ForAKeyword,
    /// "Choose a card from your hand to put on top of your library, or none to put cards on the bottom
    /// instead."
    HandToTopElseBottom,
    /// "Choose a card from your hand to put on top of your library."
    HandToTop,
    /// "Choose a card from your hand to put on the bottom of your library."
    HandToBottom,
    /// "You looked at these cards. There is nothing to take." The only answer is `No`.
    NothingToTake,
}

/// Where the rest go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4Rest {
    BottomRandom,
    /// The bottom, in the order the player chooses.
    BottomAnyOrder,
    Graveyard,
    /// They stay where they are.
    Stay,
    /// Shuffled into the library.
    Shuffle,
    /// "Put that card onto the battlefield and the rest on the bottom ... in a random order", with
    /// [`W4cP4From::Until`] one card: that card isn't one of the rest even if it couldn't enter.
    BottomRandomButFound,
    /// "Put that card onto the battlefield and all other cards revealed this way into your graveyard",
    /// likewise.
    GraveyardButFound,
}

/// Whether a take happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4When {
    Always,
    /// Only if the X of the spell or ability is at least this.
    XAtLeast(u8),
    /// "If you don't put [a card there], ...": only if no take before it moved a card.
    NoneTaken,
    /// Only if no card was chosen for a take before it.
    NoneChosen,
}

/// One "take these, put them there".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP4Take {
    pub what: W4cP4Match,
    pub n: W4cP4HowMany,
    pub to: W4cP4To,
    pub when: W4cP4When,
}

impl W4cP4Take {
    pub const fn new(n: W4cP4HowMany, what: W4cP4Match, to: W4cP4To) -> W4cP4Take {
        W4cP4Take {
            what,
            n,
            to,
            when: W4cP4When::Always,
        }
    }

    /// "If you don't, put [n] [what] [to]."
    pub const fn otherwise(n: W4cP4HowMany, what: W4cP4Match, to: W4cP4To) -> W4cP4Take {
        W4cP4Take {
            what,
            n,
            to,
            when: W4cP4When::NoneTaken,
        }
    }
}

/// See the module docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cP4Look {
    pub who: W4cP4Who,
    pub from: W4cP4From,
    pub how: W4cP4How,
    pub takes: &'static [W4cP4Take],
    pub rest: W4cP4Rest,
}

/// What the last [`W4cP4Effect::Look`] of this resolution did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4If {
    /// A matching card was taken.
    Took(W4cP4Match),
    /// No card was taken.
    TookNone,
}

/// Lane p4's effects ([`Effect::LaneW4cP4`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP4Effect {
    Look(&'static W4cP4Look),
    /// The next step of the look in progress. Only the engine queues this.
    Continue,
    /// The rest of the ability happens only if this holds.
    OnlyIf(W4cP4If),
    /// Create this token for each card the last look put into a graveyard.
    TokenPerCardBinned(usize),
    /// Put the permanent in the slot on the bottom of its owner's library, and remember who
    /// controlled it ([`W4cP4Who::ItsController`]).
    PutOnBottomOfLibrary(u8),
    /// Exile all creatures you control. At the beginning of the next end step, the source's trigger
    /// of this index (written with `When::Never`) happens, its amount how many were exiled.
    ExileYourCreaturesThenAtEndStep {
        trigger: usize,
    },
    /// "You may sacrifice one of them. If you do, ...": one of the creatures that dealt the damage
    /// ([`When::W4cP4YourCreaturesHitPlayer`]). The rest happens only if one is sacrificed.
    MaySacrificeOneThatHit,
    /// "Until end of turn, whenever a creature you control deals combat damage to a player, ...": the
    /// source's trigger of this index (written with `When::Never`), once for each.
    WheneverYoursHitThisTurn {
        trigger: usize,
    },
    /// "Put a loyalty counter on [this]": nothing if it left since, even if it's back (CR 400.7).
    LoyaltyCounterOnSource,
    /// The permanent in the slot gains these keywords until your next turn.
    GrantUntilYourNextTurn {
        slot: u8,
        keywords: Keywords,
    },
    /// Gain control of all nonland permanents until end of turn. Untap them. They gain haste until
    /// end of turn.
    ControlNonlandsUntapHaste,
}

/// Lane p4's pieces of a card (`ManaExt::w4c_p4`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cP4Ext {
    /// A planeswalker with starting loyalty X (CR 306.5b): the X it was cast with, else 0. Its
    /// `CardDef::loyalty` is `Some(0)`.
    pub enters_with_x_loyalty: bool,
    /// "X can't be greater than the number of players in the game." (Open the Way)
    pub x_at_most_players: bool,
    /// The card has "Doctor's companion": set from its text for every card, scripted or not. It turns no
    /// hook on.
    pub doctors_companion: bool,
}

/// A look in progress.
#[derive(Clone, Debug)]
pub struct W4cP4Now {
    look: &'static W4cP4Look,
    /// The spell or ability doing it.
    item: StackItem,
    player: PlayerId,
    /// Every card looked at, from the top down.
    cards: Vec<ObjId>,
    /// The index in `takes` now.
    at: usize,
    /// The matching cards for this take, and those chosen so far.
    offer: Vec<ObjId>,
    chosen: Vec<ObjId>,
    least: usize,
    most: usize,
    /// Whether this take's choice is complete.
    decided: bool,
    /// Whether any take so far had a card chosen, and whether the player was asked anything.
    chose: bool,
    asked: bool,
    /// Auras about to enter that were dealt with, and what they'll enchant.
    auras: Vec<ObjId>,
    hosts: Vec<(ObjId, Chosen)>,
    /// The Aura a player is being chosen for.
    asked_player_for: Option<ObjId>,
    /// The cards that got where they were going.
    taken: Vec<ObjId>,
}

/// Objects a trigger is about, with their zone-change counts, under a number (the trigger's amount)
/// and the turn it was noted.
type W4cP4About = (i32, u32, Vec<(ObjId, u32)>);

/// The creatures one player controls (first) that dealt combat damage to a player (second).
type W4cP4Hits = (PlayerId, PlayerId, Vec<(ObjId, u32)>);

/// Lane p4's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cP4State {
    /// Some object in the game has been a card with one of this lane's `When`s or `W4cP4Ext` fields.
    /// Never cleared.
    pub on: bool,
    now: Option<W4cP4Now>,
    /// What the last look took, and how many cards it put into a graveyard.
    taken: Vec<ObjId>,
    binned: usize,
    /// [`W4cP4Who::ItsController`].
    its_controller: Option<PlayerId>,
    /// While `MaySacrificeOneThatHit` waits for an answer: its source and amount (which trigger), and
    /// the creatures that could be sacrificed.
    may_sacrifice: Option<(ObjId, i32, Vec<ObjId>)>,
    /// The cards, by owner and definition, that share a creature type with the creature just sacrificed.
    /// Not by object: a guess (`Game::determinize`) deals the hidden ones anew.
    pub(super) sharing: Vec<(PlayerId, usize)>,
    about: Vec<W4cP4About>,
    next_about: i32,
    /// Delayed "at the beginning of the next end step" triggers: (source, trigger, controller,
    /// amount).
    at_end_step: Vec<(ObjId, usize, PlayerId, i32)>,
    /// "Until end of turn, whenever a creature you control deals combat damage to a player": (source,
    /// its zone-change count, trigger, controller, turn).
    hits_this_turn: Vec<(ObjId, u32, usize, PlayerId, u32)>,
    /// Lane reveal (game/w4c_reveal.rs).
    pub reveal: w4c_reveal::W4cRevealState,
    /// Lane looks2 (game/w4c_looks2.rs).
    pub looks2: w4c_looks2::W4cLooks2State,
}

/// Subtypes that aren't creature types, beyond `NONCREATURE_SUBTYPES`.
const W4C_P4_NOT_CREATURE_TYPES: [&str; 2] = ["Spacecraft", "Planet"];

fn creature_type(sub: &str) -> bool {
    !NONCREATURE_SUBTYPES.contains(&sub) && !W4C_P4_NOT_CREATURE_TYPES.contains(&sub)
}

impl Game {
    // ---- numbers and matches ----

    fn w4p4_count(&self, item: &StackItem, n: W4cP4Count) -> usize {
        let p = item.controller;
        let n: i32 = match n {
            W4cP4Count::Fixed(n) => n as i32,
            W4cP4Count::X => item.x as i32,
            W4cP4Count::XPlusOne => item.x as i32 + 1,
            W4cP4Count::Amount => item.amount,
            W4cP4Count::YourLands => self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32,
            W4cP4Count::YourLife => self.players[p].life,
            W4cP4Count::EnteringPower => match self.w4p4_about(item.amount).first() {
                Some(&(c, zcc)) if self.obj(c).zone == Zone::Battlefield && self.obj(c).zcc == zcc => {
                    self.power(c)
                }
                // CR 608.2h: as it last existed on the battlefield.
                Some(&(c, _)) => self.obj(c).last_power,
                None => 0,
            },
            W4cP4Count::SourceLoyalty => self.obj(item.source).loyalty,
            W4cP4Count::Kept => self.w3ca.kept,
            W4cP4Count::SacrificedManaValue => self.w4p4.looks2.sacrificed_mana_value,
            W4cP4Count::SacrificedX => self.w4p4.looks2.sacrificed,
        };
        n.max(0) as usize // CR 107.1b
    }

    pub(super) fn w4p4_is(&self, c: ObjId, sub: &str) -> bool {
        let printed = self.def_of(c).subtypes.iter().any(|s| s == sub);
        printed || (creature_type(sub) && self.has_subtype(c, sub))
    }

    pub(super) fn w4p4_matches(&self, item: &StackItem, c: ObjId, m: W4cP4Match) -> bool {
        let d = self.def_of(c);
        match m {
            W4cP4Match::Any => true,
            W4cP4Match::Land => d.types.land,
            W4cP4Match::Creature => d.types.creature,
            W4cP4Match::Artifact => d.types.artifact,
            W4cP4Match::Enchantment => d.types.enchantment,
            W4cP4Match::Planeswalker => d.types.planeswalker,
            W4cP4Match::Instant => d.types.instant,
            W4cP4Match::Sorcery => d.types.sorcery,
            W4cP4Match::Permanent => d.types.is_permanent(),
            W4cP4Match::Legendary => d.types.legendary,
            W4cP4Match::Subtype(sub) => self.w4p4_is(c, sub),
            W4cP4Match::SourceChosenType => {
                let o = self.obj(item.source);
                // As it last existed on the battlefield if it left (CR 608.2h).
                let t = o.chosen_type.as_deref().or(o.last_chosen_type.as_deref());
                t.is_some_and(|t| self.w4p4_is(c, t))
            }
            // A card's mana value counts its X as 0 (CR 202.3e).
            W4cP4Match::ManaValueAtMost(n) => d.cost.mana_value() as usize <= self.w4p4_count(item, n),
            W4cP4Match::SharesTypeWithSacrificed => {
                let o = self.obj(c);
                self.w4p4.sharing.contains(&(o.owner, o.def))
            }
            W4cP4Match::Not(m) => !self.w4p4_matches(item, c, *m),
            W4cP4Match::All(ms) => ms.iter().all(|&m| self.w4p4_matches(item, c, m)),
            W4cP4Match::AnyOf(ms) => ms.iter().any(|&m| self.w4p4_matches(item, c, m)),
            W4cP4Match::SharesCardTypeWithBottomed => self.w4c_reveal_shares_card_type(c),
            W4cP4Match::DoctorsCompanion => d.mana_ext.w4c_p4.doctors_companion,
            W4cP4Match::Colorless => self.colors_of(c) == [false; 5],
            W4cP4Match::Keyword(k) => self.w4c_looks2_has_keyword(c, k),
            W4cP4Match::ChosenType => {
                let t = self.w4p4.looks2.chosen_type.as_deref();
                t.is_some_and(|t| self.w4p4_is(c, t))
            }
            W4cP4Match::Chosen => self.w4p4.looks2.chosen.contains(&c),
        }
    }

    // ---- the effects ----

    pub(super) fn w4p4_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP4Effect) {
        let p = item.controller;
        match e {
            W4cP4Effect::Look(look) => self.w4p4_look(item, look),
            W4cP4Effect::Continue => self.w4p4_step(),
            W4cP4Effect::OnlyIf(cond) => {
                let taken = &self.w4p4.taken;
                let holds = match cond {
                    W4cP4If::TookNone => taken.is_empty(),
                    W4cP4If::Took(m) => taken.iter().any(|&c| self.w4p4_matches(item, c, m)),
                };
                if !holds {
                    self.w4p4_stop();
                }
            }
            W4cP4Effect::TokenPerCardBinned(def) => {
                let n = self.w4p4.binned.min(u8::MAX as usize) as u8;
                if n > 0 {
                    let tokens = Effect::CreateToken {
                        who: Who::You,
                        def,
                        n,
                    };
                    self.run_effect(item, legal, tokens);
                }
            }
            W4cP4Effect::PutOnBottomOfLibrary(slot) => {
                self.w4p4.its_controller = None;
                let Some(c) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                self.w4p4.its_controller = Some(self.obj(c).controller);
                let token = self.is_token(c) || self.obj(c).card_copy;
                self.put_on_bottom(c);
                if token && self.obj(c).zone == Zone::Library {
                    self.move_to(c, Zone::Gone); // it's no card to reveal (CR 111.7)
                }
            }
            W4cP4Effect::ExileYourCreaturesThenAtEndStep { trigger } => {
                let mut n = 0;
                for c in self.creatures(p).collect::<Vec<_>>() {
                    if self.obj(c).zone != Zone::Battlefield {
                        continue; // gone with another one
                    }
                    self.move_to(c, Zone::Exile);
                    // A token was exiled too, wherever it is now (CR 111.7).
                    n += i32::from(self.obj(c).zone != Zone::Battlefield);
                }
                self.w4p4.at_end_step.push((item.source, trigger, p, n));
            }
            W4cP4Effect::MaySacrificeOneThatHit => {
                self.w4p4.sharing.clear();
                let hit = self.w4p4_about(item.amount);
                let mine: Vec<ObjId> = hit
                    .iter()
                    .filter(|&&(c, zcc)| {
                        let o = self.obj(c);
                        o.zone == Zone::Battlefield && o.zcc == zcc && o.controller == p
                    })
                    .map(|&(c, _)| c)
                    .filter(|&c| !self.cant_be_sacrificed(c))
                    .collect();
                self.w4p4_may_sacrifice(item, mine);
            }
            W4cP4Effect::WheneverYoursHitThisTurn { trigger } => {
                let (src, turn) = (item.source, self.turn);
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                self.w4p4.hits_this_turn.retain(|e| e.4 == turn);
                self.w4p4.hits_this_turn.push((src, zcc, trigger, p, turn));
            }
            W4cP4Effect::LoyaltyCounterOnSource => {
                let src = item.source;
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let n = (1 + self.s16_laezel_plus(p, src)) * self.doubling(self.obj(src).controller);
                    let n = self.vorinclex_scale(p, n);
                    self.obj_mut(src).loyalty += n;
                    self.counters_placed(p, n);
                }
            }
            W4cP4Effect::GrantUntilYourNextTurn { slot, keywords } => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let zcc = self.obj(c).zcc;
                    self.until_your_next_turn.push((c, zcc, keywords, p));
                }
            }
            W4cP4Effect::ControlNonlandsUntapHaste => {
                // The set is fixed as it resolves (CR 611.2c).
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land)
                    .collect();
                for &x in &all {
                    let (before, zcc) = (self.obj(x).controller, self.obj(x).zcc);
                    if self.lppd_give_control(x, p) {
                        self.control_until_eot.push((x, zcc, before));
                    }
                }
                for &x in &all {
                    self.untap_by_effect(x);
                }
                for x in all {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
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

    /// "You may sacrifice [one of these]. If you do, ...": the rest of the ability happens only then.
    pub(super) fn w4p4_may_sacrifice(&mut self, item: &StackItem, cards: Vec<ObjId>) {
        let p = item.controller;
        if cards.is_empty() || self.has_left(p) {
            self.w4p4_stop();
        } else {
            self.w4p4.may_sacrifice = Some((item.source, item.amount, cards));
            self.ask(p, Decision::May);
        }
    }

    /// The rest of the resolving ability doesn't happen.
    pub(super) fn w4p4_stop(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
    }

    // ---- the look ----

    fn w4p4_look(&mut self, item: &StackItem, look: &'static W4cP4Look) {
        self.w4p4.now = None;
        self.w4p4.taken.clear();
        self.w4p4.binned = 0;
        self.w4c_looks2_look_begins();
        let player = match look.who {
            W4cP4Who::You => item.controller,
            W4cP4Who::ItsController => match self.w4p4.its_controller {
                Some(q) => q,
                None => return,
            },
        };
        if self.has_left(player) {
            return;
        }
        let cards = match look.from {
            W4cP4From::Top(n) => {
                let n = self.w4p4_count(item, n);
                if look.how == W4cP4How::Mill {
                    self.mill(player, n)
                } else {
                    let lib = &self.players[player].library;
                    lib.iter().rev().take(n).copied().collect()
                }
            }
            W4cP4From::Until(m, n) => {
                let mut left = self.w4p4_count(item, n);
                let mut seen = Vec::new();
                for &c in self.players[player].library.iter().rev() {
                    if left == 0 {
                        break;
                    }
                    seen.push(c);
                    left -= usize::from(self.w4p4_matches(item, c, m));
                }
                seen
            }
            W4cP4From::YourHand => self.players[player].hand.clone(),
        };
        self.w4p4.now = Some(W4cP4Now {
            look,
            item: item.clone(),
            player,
            cards,
            at: 0,
            offer: Vec::new(),
            chosen: Vec::new(),
            least: 0,
            most: 0,
            decided: false,
            chose: false,
            asked: false,
            auras: Vec::new(),
            hosts: Vec::new(),
            asked_player_for: None,
            taken: Vec::new(),
        });
        self.w4p4_take_begins();
        self.w4p4_step();
    }

    /// Whether `c`, one of the look's cards, is still where the look left it.
    fn w4p4_still_there(&self, look: &W4cP4Look, c: ObjId) -> bool {
        let zone = self.obj(c).zone;
        if look.from == W4cP4From::YourHand {
            zone == Zone::Hand
        } else if look.how == W4cP4How::Mill {
            // CR 701.17c: a milled card is found in the public zone it went to.
            matches!(zone, Zone::Graveyard | Zone::Exile | Zone::Command)
        } else {
            zone == Zone::Library
        }
    }

    fn w4p4_take_happens(now: &W4cP4Now, when: W4cP4When) -> bool {
        match when {
            W4cP4When::Always => true,
            W4cP4When::XAtLeast(n) => now.item.x >= n,
            W4cP4When::NoneTaken => now.taken.is_empty(),
            W4cP4When::NoneChosen => !now.chose,
        }
    }

    /// Whether `cards` can each be a different one of `kinds`.
    pub(super) fn w4p4_one_for_each(
        &self,
        item: &StackItem,
        cards: &[ObjId],
        kinds: &[W4cP4Match],
        used: u32,
    ) -> bool {
        let Some((&c, rest)) = cards.split_first() else {
            return true;
        };
        kinds.iter().enumerate().any(|(i, &k)| {
            used & (1 << i) == 0
                && self.w4p4_matches(item, c, k)
                && self.w4p4_one_for_each(item, rest, kinds, used | (1 << i))
        })
    }

    /// Sets up the look's current take (skipping one that doesn't happen).
    fn w4p4_take_begins(&mut self) {
        let Some(mut now) = self.w4p4.now.take() else {
            return;
        };
        while let Some(t) = now.look.takes.get(now.at) {
            if Game::w4p4_take_happens(&now, t.when) {
                break;
            }
            now.at += 1;
        }
        if let Some(t) = now.look.takes.get(now.at) {
            now.offer = now
                .cards
                .iter()
                .copied()
                .filter(|&c| !now.taken.contains(&c) && self.w4p4_still_there(now.look, c))
                .filter(|&c| self.w4p4_matches(&now.item, c, t.what))
                .collect();
            let all = now.offer.len();
            (now.least, now.most) = match t.n {
                W4cP4HowMany::All => (all, all),
                W4cP4HowMany::AnyNumber => (0, all),
                W4cP4HowMany::UpTo(n) => (0, n as usize),
                W4cP4HowMany::Exactly(n) => (n as usize, n as usize),
                W4cP4HowMany::ExactlyOrKicked(n, k) => {
                    let n = if now.item.kicked { k } else { n };
                    (n as usize, n as usize)
                }
                W4cP4HowMany::OneForEach { kinds, least } => (least as usize, kinds.len()),
                W4cP4HowMany::OneForEachMust(kinds) => {
                    let n = self.w4c_looks2_most_filled(&now.item, &now.offer, kinds);
                    (n, n)
                }
                W4cP4HowMany::AnyNumberTotalManaValue(_) => (0, all),
                W4cP4HowMany::ExactlyOrNone(n) => (n as usize, n as usize),
            };
            now.least = now.least.min(all);
            now.most = now.most.min(all);
            now.chosen.clear();
            now.decided = now.most == 0;
            let private = now.look.how == W4cP4How::Look;
            // All of them: no choice (but a card that stays in the library is still shown).
            let in_order = matches!(t.to, W4cP4To::Top | W4cP4To::Bottom);
            if all > 0 && now.least == all && !(private && in_order) {
                now.chosen = now.offer.clone();
                now.decided = true;
            }
            // Nothing to take: the player looking is still shown the cards (only `No`), unless
            // they were already, or a later take shows them.
            if all == 0 && private && !now.cards.is_empty() {
                now.decided = now.asked || now.at + 1 < now.look.takes.len();
            }
        }
        self.w4p4.now = Some(now);
    }

    /// Goes on with the look until something must be asked, or to its end.
    fn w4p4_step(&mut self) {
        loop {
            let Some(now) = self.w4p4.now.as_ref() else {
                return;
            };
            if self.has_left(now.player) {
                self.w4p4.now = None;
                return;
            }
            let Some(take) = now.look.takes.get(now.at).copied() else {
                return self.w4p4_rest();
            };
            if !now.decided {
                return self.w4p4_ask_pick(take.to);
            }
            if self.w4p4_asks_aura_host(take.to) {
                return;
            }
            self.w4p4_put(take.to);
            if let Some(now) = self.w4p4.now.as_mut() {
                now.at += 1;
            }
            self.w4p4_take_begins();
        }
    }

    fn w4p4_ask_pick(&mut self, to: W4cP4To) {
        let Some(now) = self.w4p4.now.as_ref() else {
            return;
        };
        let cards: Vec<ObjId> = now
            .cards
            .iter()
            .copied()
            .filter(|&c| !now.taken.contains(&c) && !now.chosen.contains(&c))
            .filter(|&c| self.w4p4_still_there(now.look, c))
            .collect();
        let must = match now.look.takes.get(now.at).map(|t| t.n) {
            Some(W4cP4HowMany::ExactlyOrNone(_)) if now.chosen.is_empty() => false,
            _ => now.chosen.len() < now.least,
        };
        let rest = must.then_some(LookRest::W4cP4Must);
        // "If you don't, ... into your hand": what `No` leads to, while nothing is chosen yet.
        let next = now.look.takes.get(now.at + 1).map(|t| t.when);
        let or_hand =
            matches!(next, Some(W4cP4When::NoneTaken | W4cP4When::NoneChosen)) && now.chosen.is_empty();
        let (ask, to) = match to {
            W4cP4To::Hand => (W4cP4Ask::ToHand, LookTo::Hand),
            W4cP4To::Battlefield if or_hand => (W4cP4Ask::ToBattlefieldElseHand, LookTo::Battlefield),
            W4cP4To::Battlefield => (W4cP4Ask::ToBattlefield, LookTo::Battlefield),
            W4cP4To::BattlefieldTapped if or_hand => {
                (W4cP4Ask::ToBattlefieldTappedElseHand, LookTo::BattlefieldTapped)
            }
            W4cP4To::BattlefieldTapped => (W4cP4Ask::ToBattlefieldTapped, LookTo::BattlefieldTapped),
            W4cP4To::Top if now.look.from == W4cP4From::YourHand && or_hand => {
                (W4cP4Ask::HandToTopElseBottom, LookTo::Top)
            }
            W4cP4To::Top if now.look.from == W4cP4From::YourHand => (W4cP4Ask::HandToTop, LookTo::Top),
            W4cP4To::Top => (W4cP4Ask::ToTop, LookTo::Top),
            // `LookTo` has no value for the bottom; the question says it.
            W4cP4To::Bottom => (W4cP4Ask::HandToBottom, LookTo::Top),
            W4cP4To::Choose => (W4cP4Ask::ForAKeyword, LookTo::Hand),
        };
        let ask = if now.offer.is_empty() {
            W4cP4Ask::NothingToTake
        } else {
            ask
        };
        let p = now.player;
        if let Some(now) = self.w4p4.now.as_mut() {
            now.asked = true;
        }
        self.ask(
            p,
            Decision::LookPick {
                cards,
                pick: Pick::W4cP4(ask),
                to,
                rest,
            },
        );
    }

    /// The cards of the look going on, chosen or not, if `viewer` knows them: the player looking, or
    /// everyone if they're revealed (CR 701.20a). They keep their identity in `determinize`.
    pub(super) fn w4p4_pinned(&self, viewer: PlayerId) -> Vec<ObjId> {
        let resolving = self.resolving.as_ref().map(|r| r.item.source);
        let now = self.w4p4.now.as_ref().filter(|n| {
            // Checked against what's resolving, as `w4p4_sacrificing`.
            resolving == Some(n.item.source) && (n.player == viewer || n.look.how == W4cP4How::Reveal)
        });
        now.map(|n| n.cards.clone()).unwrap_or_default()
    }

    /// [`Pick::W4cP4`]: whether `c` may be picked now.
    pub(super) fn w4p4_offered(&self, c: ObjId) -> bool {
        let Some(now) = self.w4p4.now.as_ref() else {
            return false;
        };
        let Some(take) = now.look.takes.get(now.at) else {
            return false;
        };
        // Matched again: a simulation may have dealt these cards anew (`Game::determinize`).
        if !now.offer.contains(&c) || now.chosen.contains(&c) || !self.w4p4_matches(&now.item, c, take.what) {
            return false;
        }
        match take.n {
            W4cP4HowMany::OneForEach { kinds, .. } => {
                let with: Vec<ObjId> = now.chosen.iter().copied().chain([c]).collect();
                self.w4p4_one_for_each(&now.item, &with, kinds, 0)
            }
            W4cP4HowMany::OneForEachMust(kinds) => {
                let with: Vec<ObjId> = now.chosen.iter().copied().chain([c]).collect();
                self.w4p4_one_for_each(&now.item, &with, kinds, 0)
            }
            W4cP4HowMany::AnyNumberTotalManaValue(n) => {
                let with = now.chosen.iter().chain([&c]);
                let total: u32 = with.map(|&x| self.def_of(x).cost.mana_value()).sum();
                total <= u32::from(n)
            }
            _ => true,
        }
    }

    /// The answer to this lane's `Decision::LookPick`.
    pub(super) fn w4p4_picked(&mut self, a: Action) {
        if let Some(now) = self.w4p4.now.as_mut() {
            match a {
                Action::Pick(c) => {
                    now.chosen.push(c);
                    now.decided = now.chosen.len() >= now.most;
                }
                _ => now.decided = true,
            }
        }
        let offer = self
            .w4p4
            .now
            .as_ref()
            .map(|n| n.offer.clone())
            .unwrap_or_default();
        let more = offer.into_iter().any(|c| self.w4p4_offered(c));
        if let Some(now) = self.w4p4.now.as_mut() {
            now.decided |= !more;
        }
        self.w4p4_step();
    }

    // ---- onto the battlefield ----

    /// Asks what the next Aura about to enter will enchant (CR 303.4f). False once none is left to ask
    /// about.
    fn w4p4_asks_aura_host(&mut self, to: W4cP4To) -> bool {
        if !matches!(to, W4cP4To::Battlefield | W4cP4To::BattlefieldTapped) {
            return false;
        }
        let Some(mut now) = self.w4p4.now.take() else {
            return false;
        };
        if let Some(aura) = now.asked_player_for.take() {
            if let Some(q) = self.chosen_player.take() {
                now.hosts.push((aura, Chosen::Player(q)));
            }
        }
        let p = now.player;
        for c in now.chosen.clone() {
            if now.auras.contains(&c) || !self.w4p4_aura_card(c) {
                continue;
            }
            now.auras.push(c);
            let players = self.w4p4_aura_players(c, p);
            if let [q] = players[..] {
                now.hosts.push((c, Chosen::Player(q)));
                continue;
            }
            if !players.is_empty() {
                now.asked_player_for = Some(c);
                self.w4p4.now = Some(now);
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.push_front(Effect::LaneW4cP4(W4cP4Effect::Continue));
                }
                let purpose = PlayerPurpose::Player;
                self.ask(
                    p,
                    if players.contains(&p) {
                        Decision::ChoosePlayer { purpose }
                    } else {
                        Decision::ChooseOpponent { purpose }
                    },
                );
                return true;
            }
            match self.aura_hosts(c, p)[..] {
                [] => {} // CR 303.4g: it isn't put onto the battlefield
                [x] => {
                    let zcc = self.obj(x).zcc;
                    now.hosts.push((c, Chosen::Object(x, zcc)));
                }
                _ => {
                    self.w4p4.now = Some(now);
                    let ask = Decision::AuraEntersAttachedTo {
                        aura: c,
                        auras: Vec::new(),
                        rest: Vec::new(),
                    };
                    self.ask(p, ask);
                    return true;
                }
            }
        }
        self.w4p4.now = Some(now);
        false
    }

    fn w4p4_aura_card(&self, c: ObjId) -> bool {
        let d = self.def_of(c);
        d.aura || d.reanimating_aura
    }

    /// The players the Aura card `aura` ("enchant player", "enchant opponent") could enchant under
    /// `p`'s control: none for any other Aura.
    fn w4p4_aura_players(&self, aura: ObjId, p: PlayerId) -> Vec<PlayerId> {
        let Some(f) = self.def_of(aura).spell.as_ref().and_then(|s| s.targets.first()) else {
            return Vec::new();
        };
        if !f.players {
            return Vec::new();
        }
        let f = Filter {
            triggering: true, // not targeted
            ..*f
        };
        self.apnap()
            .filter(|&q| self.target_ok(&f, p, Target::Player(q)))
            .collect()
    }

    /// Whether `Decision::AuraEntersAttachedTo` is this lane's.
    pub(super) fn w4p4_placing_aura(&self, aura: ObjId) -> bool {
        // Checked against what's resolving, as `w4p4_sacrificing`.
        self.w4p4.now.as_ref().is_some_and(|n| {
            let r = self.resolving.as_ref();
            n.auras.last() == Some(&aura) && r.is_some_and(|r| r.item.source == n.item.source)
        })
    }

    /// `host` was chosen for `aura`.
    pub(super) fn w4p4_aura_host(&mut self, aura: ObjId, host: ObjId) {
        let zcc = self.obj(host).zcc;
        if let Some(now) = self.w4p4.now.as_mut() {
            now.hosts.push((aura, Chosen::Object(host, zcc)));
        }
        self.w4p4_step();
    }

    /// Moves this take's cards.
    fn w4p4_put(&mut self, to: W4cP4To) {
        let Some(mut now) = self.w4p4.now.take() else {
            return;
        };
        let p = now.player;
        let mut chosen = std::mem::take(&mut now.chosen);
        let hosts = std::mem::take(&mut now.hosts);
        now.auras.clear();
        now.chose |= !chosen.is_empty();
        if let Some(take) = now.look.takes.get(now.at) {
            // Always true in a game; a simulation may have dealt these cards anew.
            chosen.retain(|&c| self.w4p4_matches(&now.item, c, take.what));
        }
        self.w4p4.now = Some(now);
        self.w4c_looks2_dealt_with(&chosen);
        let taken: Vec<ObjId> = match to {
            W4cP4To::Hand => {
                for &c in &chosen {
                    self.move_to(c, Zone::Hand);
                }
                let there = |&c: &ObjId| self.obj(c).zone == Zone::Hand;
                chosen.into_iter().filter(there).collect()
            }
            W4cP4To::Top => {
                for &c in &chosen {
                    if self.obj(c).zone != Zone::Library {
                        self.move_to(c, Zone::Library);
                    }
                    let lib = &mut self.players[p].library;
                    if let Some(pos) = lib.iter().position(|&x| x == c) {
                        let card = lib.remove(pos);
                        lib.push(card);
                    }
                }
                chosen
            }
            W4cP4To::Bottom => {
                for &c in &chosen {
                    self.put_on_bottom(c);
                }
                chosen
            }
            W4cP4To::Choose => {
                self.w4p4.looks2.chosen = chosen;
                Vec::new()
            }
            W4cP4To::Battlefield | W4cP4To::BattlefieldTapped => {
                self.w4p4_enter(p, chosen, &hosts, to == W4cP4To::BattlefieldTapped)
            }
        };
        if let Some(now) = self.w4p4.now.as_mut() {
            now.taken.extend(taken);
        }
    }

    /// Puts `cards` onto the battlefield under `p`'s control at the same time. Returns those that
    /// entered.
    fn w4p4_enter(
        &mut self,
        p: PlayerId,
        mut cards: Vec<ObjId>,
        hosts: &[(ObjId, Chosen)],
        tapped: bool,
    ) -> Vec<ObjId> {
        // The engine moves them one by one. What changes how others enter doesn't apply to what
        // enters with it (CR 614.12: Grumgully's counters), so it moves last; what stops or doubles
        // enters triggers does see those (Yarok, Torpor Orb), so it moves first.
        cards.sort_by_key(|&c| self.w4p4_enter_order(c));
        if tapped {
            self.grpd.enter_tapped.extend(&cards); // tapped as they enter (CR 614.1c)
        }
        let mut entered = Vec::new();
        for &c in &cards {
            match hosts.iter().find(|h| h.0 == c).map(|h| h.1) {
                Some(Chosen::Object(x, zcc)) => {
                    self.put_aura_attached(c, x, zcc, p);
                }
                Some(Chosen::Player(q)) => {
                    self.move_to_under(c, p);
                    if self.obj(c).zone == Zone::Battlefield {
                        self.obj_mut(c).enchanted_player = Some(q);
                    }
                }
                None if self.w4p4_aura_card(c) => {}
                None => self.move_to_under(c, p),
            }
            if self.obj(c).zone == Zone::Battlefield {
                entered.push(c);
            }
        }
        if tapped {
            self.grpd.enter_tapped.retain(|c| !cards.contains(c));
        }
        self.entered_together(&entered);
        self.w4p4_see_each_other(&entered);
        entered
    }

    fn w4p4_enter_order(&self, c: ObjId) -> u8 {
        let d = self.def_of(c);
        if d.entering_triggers_again.is_some() || d.suppresses_triggers.is_some() {
            0
        } else if d.other_subtype_enter_bonus.is_some()
            || d.subtype_enters_with_counter.is_some()
            || d.other_non_subtype_enters_with_counter.is_some()
            || d.your_nontoken_creatures_have_riot
        {
            2
        } else {
            1
        }
    }

    /// Puts these creature cards onto the battlefield at the same time, each under its player's control
    /// (game/w4c_reveal.rs).
    pub(super) fn w4p4_enter_under(&mut self, mut cards: Vec<(ObjId, PlayerId)>) {
        cards.sort_by_key(|&(c, _)| self.w4p4_enter_order(c)); // as in `w4p4_enter`
        let mut entered = Vec::new();
        for (c, p) in cards {
            self.move_to_under(c, p);
            if self.obj(c).zone == Zone::Battlefield {
                entered.push(c);
            }
        }
        self.entered_together(&entered);
        self.w4p4_see_each_other(&entered);
    }

    /// The cards the last look took (game/w4c_reveal.rs).
    pub(super) fn w4p4_last_taken(&self) -> Vec<ObjId> {
        self.w4p4.taken.clone()
    }

    /// CR 603.6a: permanents that enter at the same time each see the others enter. As `entered` were
    /// moved one by one, those moved earlier have already triggered for the later ones; this adds the
    /// later ones' triggers for the earlier. Which those are is read off a copy of the game where each
    /// earlier one enters again with all of them there.
    fn w4p4_see_each_other(&mut self, entered: &[ObjId]) {
        let watches = |g: &Game, c: ObjId| !g.def_of(c).triggers.is_empty() && !g.lost_abilities(c);
        if !entered.iter().skip(1).any(|&c| watches(self, c)) {
            return;
        }
        let mut then = self.clone();
        let start = then.triggered.len();
        for (i, &x) in entered.iter().enumerate() {
            let later = &entered[i + 1..];
            if !later.iter().any(|&c| watches(self, c)) || then.obj(x).zone != Zone::Battlefield {
                continue;
            }
            then.obj_mut(x).counters = 0; // it gets the counters it enters with again
            let (from, p) = (then.triggered.len(), then.obj(x).controller);
            then.zone_triggers(x, Zone::Library, Zone::Battlefield, p);
            let new = then.triggered.split_off(from.min(then.triggered.len()));
            then.triggered
                .extend(new.into_iter().filter(|t| later.contains(&t.source)));
        }
        let start = start.min(then.triggered.len());
        self.triggered.extend(then.triggered.drain(start..));
        // "This ability triggers only once each turn": used up by those triggers too.
        for e in then.triggered_once_turn {
            if entered.contains(&e.0) && !self.triggered_once_turn.contains(&e) {
                self.triggered_once_turn.push(e);
            }
        }
        self.w4p4.about = then.w4p4.about;
        self.w4p4.next_about = then.w4p4.next_about;
    }

    // ---- the rest ----

    fn w4p4_rest(&mut self) {
        let Some(now) = self.w4p4.now.take() else {
            return;
        };
        let p = now.player;
        let rest: Vec<ObjId> = now
            .cards
            .iter()
            .copied()
            .filter(|&c| !now.taken.contains(&c) && self.w4p4_still_there(now.look, c))
            .filter(|c| !self.w4p4.looks2.dealt_with.contains(c)) // chosen, so not one of the rest
            .collect();
        self.w4p4.looks2.seen = now.cards.len();
        // The card found is the last one revealed.
        let found = now.cards.last().copied().filter(|&c| match now.look.from {
            W4cP4From::Until(m, _) => self.w4p4_matches(&now.item, c, m),
            W4cP4From::Top(_) | W4cP4From::YourHand => false,
        });
        self.w4p4.taken = now.taken;
        match now.look.rest {
            W4cP4Rest::BottomRandom => self.put_among_rest(p, rest, false),
            W4cP4Rest::BottomAnyOrder => self.bottom_in_order(p, rest),
            W4cP4Rest::Graveyard => {
                for c in rest {
                    self.move_to(c, Zone::Graveyard);
                    self.w4p4.binned += usize::from(self.obj(c).zone == Zone::Graveyard);
                }
            }
            W4cP4Rest::Stay => {}
            W4cP4Rest::Shuffle => self.shuffle_library(p),
            W4cP4Rest::BottomRandomButFound => {
                let rest = rest.into_iter().filter(|&c| Some(c) != found).collect();
                self.put_among_rest(p, rest, false);
            }
            W4cP4Rest::GraveyardButFound => {
                for c in rest.into_iter().filter(|&c| Some(c) != found) {
                    self.move_to(c, Zone::Graveyard);
                    self.w4p4.binned += usize::from(self.obj(c).zone == Zone::Graveyard);
                }
            }
        }
    }

    // ---- "you may sacrifice one of them" ----

    /// Whether `Decision::May` or `SacrificeOneOf` is this lane's.
    pub(super) fn w4p4_sacrificing(&self) -> bool {
        if self.w4c_looks2_sacrificing() {
            return true;
        }
        // Checked against what's resolving: a player who left mid-question leaves it unanswered.
        self.w4p4.may_sacrifice.as_ref().is_some_and(|m| {
            let r = self.resolving.as_ref();
            r.is_some_and(|r| (r.item.source, r.item.amount) == (m.0, m.1))
        })
    }

    /// The answer to it.
    pub(super) fn w4p4_sacrifice_answer(&mut self, p: PlayerId, a: Action) {
        if self.w4c_looks2_sacrificing() {
            return self.w4c_looks2_sacrifice_picked(p, a);
        }
        let Some((source, amount, cards)) = self.w4p4.may_sacrifice.take() else {
            return;
        };
        let c = match (a, &cards[..]) {
            (Action::Pick(c), _) | (Action::Yes, &[c]) => c,
            (Action::Yes, _) => {
                let ask = Decision::SacrificeOneOf { cards: cards.clone() };
                self.w4p4.may_sacrifice = Some((source, amount, cards));
                return self.ask(p, ask);
            }
            _ => return self.w4p4_stop(),
        };
        // Its creature types and mana value as it last existed on the battlefield (CR 608.2h).
        self.w4p4_note_sharing(p, c);
        self.w4c_looks2_note_mana_value(c);
        self.move_to(c, Zone::Graveyard);
        self.sacrificed(c, p);
    }

    /// Compares creature `c` with `p`'s cards now ([`W4cP4Match::SharesTypeWithSacrificed`]).
    pub(super) fn w4p4_note_sharing(&mut self, p: PlayerId, c: ObjId) {
        self.w4p4.sharing = self.w4p4_sharing_with(p, c);
    }

    /// The cards `p` owns, wherever they are, that share a creature type with creature `c` as it is now.
    pub(super) fn w4p4_sharing_with(&self, p: PlayerId, c: ObjId) -> Vec<(PlayerId, usize)> {
        let plain = |o: &Object| !o.face_down && !matches!(o.zone, Zone::Battlefield | Zone::Stack);
        let typed = self.w4p4_shares_creature_type(c, c); // it has a creature type at all
        let (mut seen, mut sharing) = (Vec::new(), Vec::new());
        // A card outside the battlefield is asked itself. One that's only there may have other types
        // there than it would have in the library: its printed ones.
        for outside in [true, false] {
            for o in self
                .objects
                .iter()
                .filter(|o| o.owner == p && plain(o) == outside)
            {
                if seen.contains(&o.def) {
                    continue;
                }
                seen.push(o.def);
                let d = &self.defs[o.def];
                let printed = |s: &String| creature_type(s) && self.has_subtype(c, s);
                let shares = if outside {
                    self.w4p4_shares_creature_type(c, o.id)
                } else {
                    (d.changeling && typed) || d.subtypes.iter().any(printed)
                };
                if shares {
                    sharing.push((p, o.def));
                }
            }
        }
        sharing
    }

    fn w4p4_shares_creature_type(&self, a: ObjId, b: ObjId) -> bool {
        let both = |s: &str| self.has_subtype(a, s) && self.has_subtype(b, s);
        // A Spacecraft that became a creature has no creature type to share, even with a changeling.
        let untyped = |x: ObjId| {
            let types = &self.def_of(x).subtypes;
            !types.is_empty()
                && !types.iter().any(|s| creature_type(s))
                && self.obj(x).extra_subtypes.is_empty()
        };
        let printed = |x: ObjId| {
            let types = &self.def_of(x).subtypes;
            types.iter().any(|s| creature_type(s) && both(s))
        };
        printed(a) || printed(b) || (!untyped(a) && !untyped(b) && self.lpv_shares_creature_type(a, b))
    }

    // ---- hooks ----

    /// An object is now card `def`: turns the hooks on for a card that needs them.
    pub(super) fn w4p4_note_def(&mut self, def: usize) {
        let hits = |e: &Effect| matches!(e, Effect::LaneW4cP4(W4cP4Effect::WheneverYoursHitThisTurn { .. }));
        let needs = |d: &crate::card::CardDef| {
            let ext = &d.mana_ext.w4c_p4;
            ext.enters_with_x_loyalty
                || ext.x_at_most_players
                || d.loyalty_abilities.iter().any(|a| a.1.effects.iter().any(hits))
                || d.triggers.iter().any(|t| {
                    matches!(
                        t.when,
                        When::W4cP4CreatureYouControlEnters | When::W4cP4YourCreaturesHitPlayer
                    )
                })
        };
        let d = &self.defs[def];
        self.w4p4.on |= needs(d) || d.back.as_deref().is_some_and(needs);
        self.w4c_reveal_note_def(def);
        self.w4c_looks2_note_def(def);
    }

    /// Whether `card` can't be cast with this X ("X can't be greater than the number of players in
    /// the game": players who left don't count, CR 800.4a).
    pub(super) fn w4p4_x_too_big(&self, card: ObjId, x: u8) -> bool {
        self.def_of(card).mana_ext.w4c_p4.x_at_most_players && x as usize > self.live_players()
    }

    /// Records what a trigger is about; its amount is the number returned.
    fn w4p4_note_about(&mut self, objects: Vec<(ObjId, u32)>) -> i32 {
        let turn = self.turn;
        self.w4p4.about.retain(|e| e.1 + 1 >= turn); // a trigger never waits longer
        self.w4p4.next_about += 1;
        self.w4p4.about.push((self.w4p4.next_about, turn, objects));
        self.w4p4.next_about
    }

    fn w4p4_about(&self, number: i32) -> Vec<(ObjId, u32)> {
        let e = self.w4p4.about.iter().find(|e| e.0 == number);
        e.map(|e| e.2.clone()).unwrap_or_default()
    }

    /// `id` just entered the battlefield.
    pub(super) fn w4p4_entered(&mut self, id: ObjId) {
        let p = self.obj(id).controller;
        if self.def_of(id).mana_ext.w4c_p4.enters_with_x_loyalty {
            // CR 107.3m: the X it was cast with, 0 if it wasn't cast. The same replacements as for a
            // printed number.
            let x = self.obj(id).x as i32;
            if x > 0 {
                let l = (x + self.s16_laezel_plus(p, id)) * self.doubling(p);
                let l = self.vorinclex_scale(p, l);
                self.obj_mut(id).loyalty = l;
                self.counters_placed(p, l);
            }
        }
        if self.types_of(id).creature {
            let from = self.triggered.len();
            self.fire(p, When::W4cP4CreatureYouControlEnters, None);
            if self.triggered.len() > from {
                let zcc = self.obj(id).zcc;
                let number = self.w4p4_note_about(vec![(id, zcc)]);
                for t in &mut self.triggered[from..] {
                    t.amount = number;
                    t.extra = Some(id);
                }
            }
        }
    }

    /// Combat damage was dealt (the events since `events_before`); `hits` are the creatures that
    /// dealt some to a player.
    pub(super) fn w4p4_combat_hits(&mut self, events_before: usize, hits: &[(ObjId, i32)]) {
        // Once for each player dealt damage by a player's creatures (CR 603.2c), and the creatures.
        let mut groups: Vec<W4cP4Hits> = Vec::new();
        for e in &self.events[events_before..] {
            let Event::Damage {
                source,
                target: Target::Player(q),
                amount,
            } = *e
            else {
                continue;
            };
            if amount <= 0 || !hits.iter().any(|h| h.0 == source) || !self.types_of(source).creature {
                continue;
            }
            let (by, zcc) = (self.obj(source).controller, self.obj(source).zcc);
            match groups.iter_mut().find(|g| (g.0, g.1) == (by, q)) {
                Some(g) if g.2.contains(&(source, zcc)) => {}
                Some(g) => g.2.push((source, zcc)),
                None => groups.push((by, q, vec![(source, zcc)])),
            }
        }
        for (by, q, creatures) in groups {
            // "Until end of turn, whenever a creature you control deals combat damage to a player":
            // once for each creature.
            for (src, src_zcc, n, who, turn) in self.w4p4.hits_this_turn.clone() {
                if who != by || turn != self.turn {
                    continue;
                }
                for &(a, _) in &creatures {
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: Some(a),
                        about: Some(q),
                        source_zcc: Some(src_zcc),
                        ..Game::casting(src, who)
                    });
                }
            }
            // "Whenever one or more creatures you control deal combat damage to a player".
            let from = self.triggered.len();
            self.fire(by, When::W4cP4YourCreaturesHitPlayer, None);
            if self.triggered.len() > from {
                let number = self.w4p4_note_about(creatures);
                for t in &mut self.triggered[from..] {
                    t.amount = number;
                    t.about = Some(q);
                }
            }
        }
    }

    /// An end step begins: this lane's delayed triggers for "the next end step" (CR 603.7, 513.1).
    /// Nothing unless `ExileYourCreaturesThenAtEndStep` left one.
    pub(super) fn w4p4_end_step(&mut self) {
        self.w4c_reveal_end_step();
        for (source, n, p, amount) in std::mem::take(&mut self.w4p4.at_end_step) {
            if !self.has_left(p) {
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    amount,
                    ..Game::casting(source, p)
                });
            }
        }
    }
}
