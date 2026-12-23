//! Push 3 core lane G: coin flips (CR 705), dice (CR 706), random picks and clash (CR 701.30).
//!
//! Everything random comes from the game's own seeded RNG (`Game::rng`), drawn only while one of
//! this lane's effects (or a card watching flips and rolls, `W3cGState::on`) resolves, so a game
//! without these cards draws exactly the numbers it always drew.
//!
//! - Effects are built from branches: a flip or a roll puts the effects of its outcome at the
//!   front of the resolving ability's queue, so an outcome may ask for choices like any effect.
//! - A flip or roll fires `When::W3cG` triggers for every player's permanents.
//! - Krark's Thumb (`W3cGExt::two_coins`): two coins for each one, and the flipper keeps one
//!   (asked only when they differ). Barbarian Class (`W3cGExt::extra_die`): one more die, the
//!   lowest ignored (an ignored roll never happened, CR 706.6).
//! - With such a card in the game, the older flips and rolls (Mana Crypt, Pair o' Dice Lost ...)
//!   go through the same machinery (`Game::w3cg_older`), so they're seen, replaced and chosen too.
//! - "Flip until you lose" stops after [`MAX_FLIPS`] flips, so no game can hang.
//! - Random picks are appended to the resolving entry as extra target slots, so every effect that
//!   works on a slot works on them ("choose ... at random" isn't targeting).

use super::*;
use crate::effect::{LpPaEffect, LpPbEffect, SubsystemEffect};

/// Most coins one "flip until you lose a flip" goes through (one in 2^200 runs would be longer,
/// one in 10^25 with Krark's Thumb).
pub const MAX_FLIPS: u32 = 200;

/// The largest number offered for "choose a number" of flips (Squee's Revenge: two cards for each,
/// more than any library holds).
pub const MAX_CHOSEN_FLIPS: u8 = 99;

/// A list of effects run in order (an outcome's branch).
pub type Fx = &'static [Effect];

/// What a d20 table adds to the roll (CR 706.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGPlus {
    Nothing,
    /// "... and add the number of cards in your hand" (Diviner's Portent).
    CardsInHand,
    /// "... and add the number of creature cards in your graveyard that were put there from the
    /// battlefield this turn" (Revivify).
    CreaturesDiedToYourGraveyard,
    /// "... and add the total mana value of those cards": the targets (Song of Inspiration).
    TargetsManaValue,
    /// The amount: "... and add the toughness of the creature you sacrificed this way".
    Amount,
}

/// A number of the resolving entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGNum {
    X,
    Amount,
    N(u8),
}

/// Lane G's intervening conditions ([`Condition::W3cG`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGCond {
    /// This many creature cards are exiled with the source.
    CreatureCardsExiledWithSource(u8),
    /// This many creature cards with this subtype are in your graveyard.
    CreatureCardsInGraveyardOf(&'static str, u8),
}

/// Which cards a random pick is among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGCard {
    Any,
    Creature,
    Instant,
    InstantOrSorcery,
    Land,
    Nonland,
    Permanent,
    /// A creature card with this subtype.
    CreatureOf(&'static str),
}

/// What `W3cGEffect::PickRandom` picks among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGPool {
    /// Your opponents still in the game.
    Opponents,
    /// Every player still in the game.
    Players,
    /// Your graveyard.
    YourGraveyard(W3cGCard),
    /// The graveyard of the player in this slot.
    SlotGraveyard(u8, W3cGCard),
    /// Every creature on the battlefield.
    Creatures,
    /// The entry's own targets that are still legal.
    Targets,
    /// The cards in the first so many slots that are in a graveyard and in no later slot.
    GraveyardSlots(u8, W3cGCard),
    /// The cards in the first so many slots that are in exile ("from among those cards").
    ExiledSlots(u8, W3cGCard),
}

/// Lane G's effects ([`Effect::LaneW3cG`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGEffect {
    /// "Flip a coin. If you win the flip, `win`. If you lose the flip, `lose`."
    Flip { win: Fx, lose: Fx },
    /// The same, flipped by each player of `who` ("that player flips a coin").
    PlayerFlips { who: Who, win: Fx, lose: Fx },
    /// "Flip a coin until you lose a flip" (`may_stop`: "or choose to stop flipping"), then `then`
    /// with the flips won as the amount and X (0 with `may_stop` if a flip was lost).
    FlipUntilLose { may_stop: bool, then: Fx },
    /// "Choose a number. Flip a coin that many times or until you lose a flip": `then` with the
    /// number as the amount if every flip was won.
    FlipChosenNumber { then: Fx },
    /// "Flip `n` coins": `then` with the number of heads as the amount. No one wins or loses these
    /// (CR 705.2).
    FlipHeads { n: u8, then: Fx },
    /// "Flip a coin for each opponent you have": for each, `win` or `lose` about that opponent
    /// (`Who::ThatPlayer`, `Recipient::OpponentThatPlayer`).
    FlipForEachOpponent { win: Fx, lose: Fx },
    /// "Destroy [slot 1] unless you pay {3} and repeat this process" (Crooked Scales, whole).
    CrookedScales,
    /// Rolls `n` dice with `sides` sides, then `then` with the total as X and the amount.
    Roll { n: u8, sides: u32, then: Fx },
    /// A results table: one die plus `plus`; the last row whose minimum is reached runs. The total
    /// is the amount (X stays the spell's own).
    RollTable {
        sides: u32,
        plus: W3cGPlus,
        rows: &'static [(u32, Fx)],
    },
    /// Lane fight2: "Roll two d`sides` and ignore the lower roll", then the row as `RollTable`.
    RollTwoHigher { sides: u32, rows: &'static [(u32, Fx)] },
    /// "Roll two d`sides` and choose one result": X is the chosen result, the amount the other.
    RollTwoChoose { sides: u32, then: Fx },
    /// "Clash with an opponent" (`defending`: with the defending player), then `win` if you won.
    /// "That player" of `win` is the other clashing player.
    Clash { defending: bool, win: Fx },
    /// Picks up to `n` different ones at random into the target slots `at`, `at + 1` ... (the
    /// missing ones illegal). A picked player is also "that player".
    PickRandom { pool: W3cGPool, n: u8, at: u8 },
    /// You choose one of `pool` into slot `at` ("a creature card", without targeting; `optional`:
    /// "you may"). With none to choose, the slot is illegal.
    Choose { pool: W3cGPool, at: u8, optional: bool },
    /// "For each opponent, choose a nonland permanent that player controls": each choice becomes
    /// the next target slot. `done` is how many opponents were already seen to (start with 0).
    ChooseNonlandOfEachOpponent { done: u8 },
    /// Scry this many.
    Scry(W3cGNum),
    /// X becomes this number, for the effects after it.
    SetX(W3cGNum),
    /// The source's power and toughness are doubled until end of turn (CR 701.10b).
    DoublePtSelf,
    /// The player dealt damage loses half their life (`up`: rounded up).
    DamagedPlayerLosesHalf { up: bool },
    /// This much damage to the controller of the permanent in `slot` (its last one).
    DamageSlotController { slot: u8, n: i32 },
    /// "Return that spell to its owner's hand" (the trigger's spell).
    ReturnTriggeringSpellToHand,
    /// The card in graveyard `slot` onto the battlefield under your control with X +1/+1 counters.
    ReanimateWithXCounters(u8),
    /// "Destroy each creature with power greater than or equal to X."
    DestroyCreaturesPowerAtLeastX,
    /// Search for up to this many basic lands, onto the battlefield tapped.
    BasicsTapped(W3cGNum),
    /// "You may cast a spell with mana value [at most this] from your hand without paying its mana
    /// cost" (`instant_or_sorcery`: only one of those).
    MayCastFromHandFree { max: W3cGNum, instant_or_sorcery: bool },
    /// "Reveal cards from the top of your library until you reveal a creature card with mana value
    /// X. Put it onto the battlefield and the rest on the bottom in a random order."
    RevealUntilCreatureMvX,
    /// "Return all creature cards in your graveyard that were put there from the battlefield this
    /// turn" to your hand or to the battlefield.
    ReturnCreaturesDiedThisTurn { battlefield: bool },
    /// Returns the targets to their owners' hands; with `gain` you gain life equal to their total
    /// mana value.
    ReturnTargetsToHand { gain: bool },
    /// Maddening Hex: the amount in damage to that player, then it's attached to another one of
    /// your opponents at random.
    HexThenMove,
    /// Chaos Dragon: each player rolls a d20, and the source can't attack the opponents who had the
    /// highest result.
    EachRollsHighestNotAttacked,
    /// Territorial Hellkite: an opponent at random it didn't attack during your last combat.
    AttacksRandomNotLastCombat,
    /// +1/+1 for each card type among cards in your graveyard, until end of turn.
    PumpSelfPerCardTypeInGraveyard,
    /// The first `targets` slots not picked again in a slot from `targets` on go to the bottom of
    /// their owners' libraries.
    UnpickedToBottom { targets: u8 },
    /// Crystalline Giant: a kind of counter at random the source doesn't have.
    RandomKindOfCounter,
    /// Alexander, Ship's Fool.
    EachRevealsDrawsRandomOpponentDamage,
    /// The effects, if the trigger's spell has at least this mana value.
    IfSpellMvAtLeast(u32, Fx),
    /// "Destroy all other creatures" than the one in the slot.
    DestroyCreaturesExcept(u8),
    /// Tibalt's Trickery, whole (the spell is in slot 0).
    Trickery,
    /// Luck Bobblehead: X six-sided dice, X the Bobbleheads you control; a tapped `def` for each
    /// even result; exactly seven 6s win the game.
    LuckDice { def: usize },
    /// "Roll the planar die": no planar deck in these games, so its result does nothing, but it's
    /// a die roll.
    PlanarDie,
    /// Pollen Lullaby: "creatures that player controls don't untap during the player's next untap
    /// step".
    ThatPlayersCreaturesStayTapped,
    /// "You may put that creature on top of its owner's library instead."
    MayTopInstead(u8),
    /// "Return a card exiled with it at random to its owner's hand."
    RandomExiledWithSourceToHand,
    /// The effects, if the amount is at least this.
    IfAmountAtLeast(i32, Fx),
    /// The effects, once for each point of the amount.
    PerAmount(Fx),
    /// The effects, if the object in the slot is a creature card, else the others.
    IfSlotCreatureCard(u8, Fx, Fx),
    /// "This creature attacks [the player in the slot] this combat if able."
    AttacksSlotPlayer(u8),
    /// "Destroy all nonland permanents."
    DestroyAllNonland,
    /// The amount in damage to the slot's target, or with `None` to "that player".
    AmountDamageToThatPlayer,
    /// The player in `slot` chooses one of `pool` into slot `at` ("that player exiles a card from
    /// their graveyard").
    SlotPlayerChooses { slot: u8, pool: W3cGPool, at: u8 },
    /// Sin, Spira's Punishment, whole: a random permanent card of your graveyard exiled, a tapped
    /// token copy of it, and again if it's a land card.
    ExileRandomPermanentTokenCopy,
    /// Exile this many cards from the top of your library with the source, into slots 0, 1 ...
    ExileTopWithSource(u8),
    /// The card in the slot from exile onto the battlefield under your control.
    ExiledSlotOntoBattlefield(u8),
    /// A token `def` with a +1/+1 counter for each creature card in the first `n` slots.
    TokenWithCounterPerCreatureSlot { def: usize, n: u8 },
    /// "Put all permanent cards exiled with [the source] onto the battlefield."
    ExiledWithSourceOntoBattlefield,
    /// "Each player sacrifices a nontoken creature of their choice": you choose first (`asked`
    /// players have chosen, start with 0), all are sacrificed together, and the cards are then in
    /// slots 0, 1 ... The amount is the toughness of yours.
    EachSacrificesNontokenCreature { asked: u8 },
    /// Truth or Consequences, whole; `asked` players have voted (start with 0).
    TruthOrConsequences { asked: u8 },
    /// Continues a clash: the next card to put on the top or the bottom, or the result.
    ClashNext,
    /// Makes "that player" this seat for the effects after it (the engine's own).
    About(u8),
    /// "Clash with an opponent. If you win, repeat this process" (Hoarder's Greed): `again` is the
    /// whole process, this effect included, so it refers to itself.
    ClashRepeat { defending: bool, again: W3cGAgain },
}

/// The effects a clash repeats when won. They contain the clash itself, so Debug and equality stop
/// here (by address) instead of recursing forever.
#[derive(Clone, Copy)]
pub struct W3cGAgain(pub Fx);

impl std::fmt::Debug for W3cGAgain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "W3cGAgain({} effects)", self.0.len())
    }
}

impl PartialEq for W3cGAgain {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for W3cGAgain {}

/// "Whenever ..." about flips, rolls and clashes ([`When::W3cG`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cGWhen {
    /// "Whenever a player wins a coin flip" (that player is `about`).
    PlayerWinsFlip,
    /// "Whenever you win a coin flip".
    YouWinFlip,
    /// "Whenever you lose a coin flip".
    YouLoseFlip,
    /// "Whenever you roll one or more dice".
    YouRollDice,
    /// "Whenever you roll a die's highest natural result", once for each such die.
    YouRollHighest,
    /// "Whenever you win a clash".
    YouWinClash,
    /// "Whenever enchanted player casts a noncreature spell" (that player is `about`).
    EnchantedPlayerCastsNoncreature,
}

/// How a modal trigger's mode is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cGModes {
    /// By its controller, as usual.
    #[default]
    Chosen,
    /// "Choose one at random".
    Random,
    /// "Choose one at random. If you discarded a card this turn, you choose one instead."
    RandomUnlessDiscarded,
}

/// Lane G's card data ([`crate::card::LpPbExt::w3c_g`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W3cGExt {
    /// "If you would flip a coin, instead flip two coins and ignore one." (Krark's Thumb)
    pub two_coins: bool,
    /// "If you would roll one or more dice, instead roll that many dice plus one and ignore the
    /// lowest roll." (Barbarian Class)
    pub extra_die: bool,
    /// How its modal triggers' modes are chosen.
    pub modes: W3cGModes,
    /// The triggers (by number) whose targets are "chosen at random".
    pub random_targets: &'static [usize],
    /// "... that this creature didn't attack during your last combat" (Territorial Hellkite).
    pub remembers_attacks: bool,
    /// Activated abilities (by number) with "Activate only if ...".
    /// "As this enters, roll X d[this]. It enters with a number of +1/+1 counters on it equal to
    /// the total of those results." 0: no.
    pub enters_with_x_dice: u32,
    pub activate_only_if: Option<(usize, W3cGCond)>,
}

/// What lane G asks ([`Decision::LaneW3cG`]).
#[derive(Clone, Debug, PartialEq)]
pub enum W3cGAsk {
    /// Krark's Thumb, the coins differ: `Yes` keeps the one that wins the flip (or shows heads),
    /// `No` the other.
    KeepCoin,
    /// `Yes` flips again, `No` stops with `wins` flips won.
    FlipAgain { wins: u32 },
    /// "Choose a number": `Amount(0..=max)`.
    HowManyFlips { max: u8 },
    /// "Choose one result": `Mode(i)` for `rolls[i]`; the other result is used second.
    ChooseRoll { rolls: Vec<u32>, then: Fx },
    /// Pick one of these for slot `at` (or `No` for none, if `optional`).
    PickFor {
        from: Vec<Chosen>,
        at: u8,
        optional: bool,
    },
    /// `Yes`: the creature in `slot` goes on top of its owner's library instead of to their hand.
    TopInstead { slot: u8 },
    /// `Yes` pays {3} and repeats the process, `No` doesn't (Crooked Scales).
    PayToRepeat,
    /// A secret vote: `Mode(0)` truth, `Mode(1)` consequences. The votes so far aren't shown.
    TruthOrConsequences,
}

/// What the flip being made is for.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FlipTask {
    Branch {
        win: Fx,
        lose: Fx,
    },
    UntilLose {
        may_stop: bool,
        then: Fx,
        wins: u32,
    },
    Number {
        n: u32,
        left: u32,
        then: Fx,
    },
    Heads {
        left: u8,
        heads: i32,
        then: Fx,
    },
    Opponents {
        left: u8,
        won: u8,
        win: Fx,
        lose: Fx,
    },
    /// An older effect that flips one coin itself: run with the coin already known.
    Older(Effect),
    /// Mirror March: a copy of the slot for each flip won.
    Copies {
        slot: u8,
        wins: u32,
    },
    Scales,
}

/// A clash in progress (CR 701.30).
#[derive(Clone, Debug, PartialEq)]
struct Clash {
    /// The revealed cards still to be put on the top or bottom, in APNAP order.
    left: Vec<(PlayerId, ObjId)>,
    winner: Option<PlayerId>,
    you_won: W3cGAgain,
}

/// A creature's attack requirement or restriction for one combat (CR 508.1c-d).
#[derive(Clone, Copy, Debug, PartialEq)]
struct AttackRule {
    creature: ObjId,
    zcc: u32,
    turn: u32,
    combat: u8,
    /// It attacks this player if able.
    must: Option<PlayerId>,
    /// It can't attack these players (a bit per seat) or planeswalkers they control.
    barred: u8,
}

/// Lane G's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cGState {
    /// A card that watches or replaces flips, rolls and clashes, or whose modes or targets are
    /// chosen at random, was ever in this game (the gate of every hook on older paths).
    pub on: bool,
    /// The last flips and rolls, newest last (1 for a coin won or showing heads, 0 for the other;
    /// a die's natural result): for tests and viewers. At most 32 are kept.
    pub last: Vec<u32>,
    flip: Option<(PlayerId, FlipTask)>,
    clash: Option<Clash>,
    clash_asked: bool,
    rules: Vec<AttackRule>,
    /// Each player's previous and current combat, as (turn, combat of the turn).
    combats: Seats<[(u32, u8); 2]>,
    /// (creature, its zcc, turn, combat, the player it attacked), for cards that ask.
    attacked: Vec<(ObjId, u32, u32, u8, PlayerId)>,
    /// Players whose creatures don't untap during their next untap step (a bit per seat).
    pub(super) stay_tapped: u8,
    /// The secret votes so far: truth, consequences.
    votes: [u32; 2],
    /// Set while an older effect runs with its flip or roll already decided.
    replaying: bool,
}

impl W3cGState {
    /// Whether any attack rule was ever made (the gate of `Game::w3cg_attack_filter`).
    pub(super) fn on_attack(&self) -> bool {
        !self.rules.is_empty()
    }
}

impl Game {
    /// Restarts the game's random numbers from `seed`, so a test can force a flip, a roll or a
    /// pick: the next draws are exactly `Rng::new(seed)`'s.
    pub fn w3cg_seed(&mut self, seed: u64) {
        self.rng = Rng::new(seed);
    }

    /// Sets the gate for a card in the game (`Game::note_def_gates`).
    pub(super) fn w3cg_note_def(&mut self, def: usize) {
        if self.w3cg.on {
            return;
        }
        let d = &self.defs[def];
        self.w3cg.on = std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            let x = &f.lp_pb.w3c_g;
            x.two_coins
                || x.extra_die
                || x.modes != W3cGModes::Chosen
                || !x.random_targets.is_empty()
                || x.remembers_attacks
                || x.activate_only_if.is_some()
                || x.enters_with_x_dice > 0
                || f.triggers.iter().any(|t| matches!(t.when, When::W3cG(_)))
        });
    }

    // ---- the resolving entry ----

    /// Puts `fx` at the front of the resolving entry's queue.
    fn w3cg_push(&mut self, fx: Fx) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in fx.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    fn w3cg_push_one(&mut self, e: W3cGEffect) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.push_front(Effect::LaneW3cG(e));
        }
    }

    fn w3cg_set_amount(&mut self, n: i32) {
        if let Some(r) = self.resolving.as_mut() {
            r.item.amount = n;
        }
    }

    /// X and the amount of the effects that follow.
    fn w3cg_set_x(&mut self, x: u32, amount: u32) {
        if let Some(r) = self.resolving.as_mut() {
            r.item.x = x.min(255) as u8;
            r.item.amount = amount.min(i32::MAX as u32) as i32;
        }
    }

    fn w3cg_note(&mut self, n: u32) {
        if self.w3cg.last.len() >= 32 {
            self.w3cg.last.remove(0);
        }
        self.w3cg.last.push(n);
    }

    fn w3cg_fire(&mut self, p: PlayerId, when: W3cGWhen) {
        if self.w3cg.on {
            self.fire(p, When::W3cG(when), None);
        }
    }

    // ---- coins ----

    /// Player `p` flips a coin for `task` (CR 705.1), asking which coin to keep with Krark's Thumb.
    fn w3cg_flip(&mut self, p: PlayerId, task: FlipTask) {
        let thumbs = if self.w3cg.on {
            self.permanents(p)
                .filter(|&x| self.def_of(x).lp_pb.w3c_g.two_coins && !self.lost_abilities(x))
                .count()
                .min(6)
        } else {
            0
        };
        // Each Thumb doubles the coins (CR 616.1: each replacement applies once).
        let coins: Vec<bool> = (0..1usize << thumbs).map(|_| self.rng.below(2) == 0).collect();
        self.w3cg.flip = Some((p, task));
        if coins.iter().all(|&c| c == coins[0]) {
            self.w3cg_flipped(coins[0]);
        } else {
            self.ask(p, Decision::LaneW3cG(W3cGAsk::KeepCoin));
            if self.decision.is_none() {
                self.w3cg_flipped(coins[0]); // no one to ask (they left the game)
            }
        }
    }

    /// The flip being made came up `won`.
    fn w3cg_flipped(&mut self, won: bool) {
        let Some((p, task)) = self.w3cg.flip.take() else {
            return;
        };
        self.w3cg_note(won as u32);
        if !matches!(task, FlipTask::Heads { .. }) {
            if won {
                self.w3cg_fire(p, W3cGWhen::YouWinFlip);
                for q in self.apnap() {
                    let n = self.triggered.len();
                    self.w3cg_fire(q, W3cGWhen::PlayerWinsFlip);
                    for t in &mut self.triggered[n..] {
                        t.about = Some(p);
                    }
                }
            } else {
                self.w3cg_fire(p, W3cGWhen::YouLoseFlip);
            }
        }
        match task {
            FlipTask::Branch { win, lose } => self.w3cg_push(if won { win } else { lose }),
            FlipTask::UntilLose { may_stop, then, wins } => {
                let wins = wins + won as u32;
                if won && wins < MAX_FLIPS {
                    let task = FlipTask::UntilLose { may_stop, then, wins };
                    if !may_stop {
                        return self.w3cg_flip(p, task);
                    }
                    self.w3cg.flip = Some((p, task));
                    self.ask(p, Decision::LaneW3cG(W3cGAsk::FlipAgain { wins }));
                    if self.decision.is_some() {
                        return;
                    }
                    self.w3cg.flip = None;
                }
                // "If you lose a flip, [this] has no effect."
                let n = if may_stop && !won { 0 } else { wins };
                self.w3cg_set_x(n, n);
                self.w3cg_push(then);
            }
            FlipTask::Number { n, left, then } => {
                if won && left > 1 {
                    let left = left - 1;
                    return self.w3cg_flip(p, FlipTask::Number { n, left, then });
                }
                if won {
                    self.w3cg_set_x(n, n);
                    self.w3cg_push(then);
                }
            }
            FlipTask::Heads { left, heads, then } => {
                let heads = heads + won as i32;
                if left > 1 {
                    let left = left - 1;
                    return self.w3cg_flip(p, FlipTask::Heads { left, heads, then });
                }
                self.w3cg_set_amount(heads);
                self.w3cg_push(then);
            }
            FlipTask::Opponents {
                left,
                won: mask,
                win,
                lose,
            } => {
                // `left` counts the opponents still to flip for; the coins go to them in turn order.
                let opponents: Vec<PlayerId> = self.opponents(p).collect();
                let i = opponents.len().saturating_sub(left as usize);
                let mask = mask | ((won as u8) << i);
                if left > 1 {
                    let left = left - 1;
                    let won = mask;
                    return self.w3cg_flip(p, FlipTask::Opponents { left, won, win, lose });
                }
                for (i, &q) in opponents.iter().enumerate().rev() {
                    self.w3cg_push(if mask & (1 << i) != 0 { win } else { lose });
                    self.w3cg_push_one(W3cGEffect::About(q as u8));
                }
            }
            FlipTask::Older(e) => self.w3cg_replay(2, &[if won { 1 } else { 2 }], e),
            FlipTask::Copies { slot, wins } => {
                let wins = wins + won as u32;
                // Mirror March's own limit, as in `Effect::CoinFlipCopiesExileAtEnd`.
                if won && wins < 50 {
                    return self.w3cg_flip(p, FlipTask::Copies { slot, wins });
                }
                if let Some((item, legal)) =
                    self.resolving.as_ref().map(|r| (r.item.clone(), r.legal.clone()))
                {
                    self.copies_exile_at_end(&item, &legal, slot, wins);
                }
            }
            FlipTask::Scales => {
                if won {
                    const WIN: Fx = &[Effect::Destroy(0)];
                    self.w3cg_push(WIN);
                } else {
                    self.w3cg_scales_lost(p);
                }
            }
        }
    }

    /// Crooked Scales, the flip lost: "destroy target creature you control unless you pay {3} and
    /// repeat this process".
    fn w3cg_scales_lost(&mut self, p: PlayerId) {
        if self.can_pay_for(p, &W3CG_THREE, None, PayFor::Other) {
            self.ask(p, Decision::LaneW3cG(W3cGAsk::PayToRepeat));
            if self.decision.is_some() {
                return;
            }
        }
        const LOSE: Fx = &[Effect::Destroy(1)];
        self.w3cg_push(LOSE);
    }

    // ---- dice ----

    /// Player `p` rolls `n` dice with `sides` sides (CR 706): the results that count, in the order
    /// rolled.
    fn w3cg_roll(&mut self, p: PlayerId, n: usize, sides: u32) -> Vec<u32> {
        if n == 0 {
            return Vec::new();
        }
        let extra = if self.w3cg.on {
            self.permanents(p)
                .filter(|&x| self.def_of(x).lp_pb.w3c_g.extra_die && !self.lost_abilities(x))
                .count()
        } else {
            0
        };
        let mut rolls: Vec<u32> = (0..n + extra).map(|_| self.roll_die(sides)).collect();
        for _ in 0..extra {
            // An ignored roll never happened (CR 706.6).
            if let Some(i) = (0..rolls.len()).min_by_key(|&i| rolls[i]) {
                rolls.remove(i);
            }
        }
        for &r in &rolls {
            self.w3cg_note(r);
        }
        self.w3cg_fire(p, W3cGWhen::YouRollDice);
        for &r in &rolls {
            if r == sides {
                self.w3cg_fire(p, W3cGWhen::YouRollHighest);
            }
        }
        rolls
    }

    /// Delina's roll (`Game::delina_roll`, outside `run_effect`) as one of this lane's. Returns
    /// whether it ran.
    pub(super) fn w3cg_delina(&mut self, p: PlayerId, target: ObjId) -> bool {
        if self.w3cg.replaying {
            return false;
        }
        let rolls = self.w3cg_roll(p, 1, 20);
        self.w3cg_loaded(20, &rolls, |g| g.delina_roll(p, target));
        true
    }

    // ---- older flips and rolls ----

    /// With a card of this lane in the game: runs `e`, an older effect that flips or rolls, through
    /// this lane's flips and rolls. Returns whether it did.
    pub(super) fn w3cg_older(&mut self, item: &StackItem, legal: &[bool], e: Effect) -> bool {
        if self.w3cg.replaying {
            return false;
        }
        let p = item.controller;
        let in_graveyard = self.obj(item.source).zone == Zone::Graveyard;
        let (n, sides) = match e {
            Effect::Subsystem(
                SubsystemEffect::FlipCoinLoseDamageYou(_)
                | SubsystemEffect::FlipCoinLoseDamageYouElseContinue(_),
            ) => {
                self.w3cg_flip(p, FlipTask::Older(e));
                return true;
            }
            Effect::FlipGainControlOfSpellOrCounter(slot) => {
                if Game::slot_object(item, legal, slot).is_some() {
                    self.w3cg_flip(p, FlipTask::Older(e));
                }
                return true;
            }
            Effect::CoinFlipCopiesExileAtEnd(slot) => {
                self.w3cg_flip(p, FlipTask::Copies { slot, wins: 0 });
                return true;
            }
            Effect::Subsystem(
                SubsystemEffect::RollDieCreateTokens { sides, .. }
                | SubsystemEffect::RollDiePutTargetBeneathTop { sides, .. },
            ) => (1, sides),
            Effect::LaneLpA(crate::effect::LpAEffect::RollD4ReturnSourceOn1) if in_graveyard => (1, 4),
            Effect::LaneLpPa(LpPaEffect::RollDieDraw(sides)) => (1, sides),
            Effect::LaneLpPb(LpPbEffect::G13(crate::effect::G13Effect::PairODice)) => (2, 6),
            Effect::WandOfWonder | Effect::RollD20ReanimateTotalManaValue => (1, 20),
            Effect::RollTwoDiceDamageEachCreatureAndTokens { sides, .. } => (2, sides),
            _ => return false,
        };
        let rolls = self.w3cg_roll(p, n, sides);
        self.w3cg_replay(sides, &rolls, e);
        true
    }

    /// Runs `e` with the numbers it draws first already decided (`Game::w3cg_loaded`).
    fn w3cg_replay(&mut self, sides: u32, rolls: &[u32], e: Effect) {
        let Some((item, legal)) = self.resolving.as_ref().map(|r| (r.item.clone(), r.legal.clone())) else {
            return;
        };
        self.w3cg_loaded(sides, rolls, |g| g.run_effect(&item, &legal, e));
    }

    /// Runs `f`, whose first random draws come out as `rolls` on `sides`-sided dice (a coin has two
    /// sides, 1 the winning one). The game's own RNG goes on from where it was.
    fn w3cg_loaded(&mut self, sides: u32, rolls: &[u32], f: impl FnOnce(&mut Game)) {
        let mut seed = self.rng.next_u64();
        let own = self.rng.clone();
        let n = sides.max(1) as usize;
        // One seed in sides^rolls gives these numbers (at most a few hundred on the dice in print).
        while !{
            let mut r = Rng::new(seed);
            rolls.iter().all(|&want| r.below(n) as u32 + 1 == want)
        } {
            seed = seed.wrapping_add(1);
        }
        self.rng = Rng::new(seed);
        self.w3cg.replaying = true;
        f(self);
        self.w3cg.replaying = false;
        self.rng = own;
    }

    // ---- random picks ----

    fn w3cg_card_ok(&self, c: ObjId, what: W3cGCard) -> bool {
        let t = self.def_of(c).types;
        match what {
            W3cGCard::Any => true,
            W3cGCard::Creature => t.creature,
            W3cGCard::Instant => t.instant,
            W3cGCard::InstantOrSorcery => t.instant || t.sorcery,
            W3cGCard::Land => t.land,
            W3cGCard::Nonland => !t.land,
            W3cGCard::Permanent => t.is_permanent(),
            W3cGCard::CreatureOf(sub) => t.creature && self.has_subtype(c, sub),
        }
    }

    fn w3cg_pool(&self, item: &StackItem, legal: &[bool], pool: W3cGPool) -> Vec<Chosen> {
        let object = |c: ObjId| Chosen::Object(c, self.obj(c).zcc);
        let cards = |q: PlayerId, what: W3cGCard| -> Vec<Chosen> {
            self.players[q]
                .graveyard
                .iter()
                .copied()
                .filter(|&c| self.w3cg_card_ok(c, what))
                .map(object)
                .collect()
        };
        match pool {
            W3cGPool::Opponents => self.opponents(item.controller).map(Chosen::Player).collect(),
            W3cGPool::Players => self.apnap().map(Chosen::Player).collect(),
            W3cGPool::YourGraveyard(what) => cards(item.controller, what),
            W3cGPool::SlotGraveyard(slot, what) => self
                .players_for(item, legal, Who::TargetPlayer(slot))
                .into_iter()
                .flat_map(|q| cards(q, what))
                .collect(),
            W3cGPool::Creatures => self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.types_of(x).creature)
                .map(object)
                .collect(),
            W3cGPool::GraveyardSlots(n, what) => (0..n)
                .filter_map(|i| Game::slot_object(item, legal, i))
                .filter(|&c| self.obj(c).zone == Zone::Graveyard && self.w3cg_card_ok(c, what))
                .filter(|&c| {
                    !(n..item.targets.len() as u8).any(|i| Game::slot_object(item, legal, i) == Some(c))
                })
                .map(object)
                .collect(),
            W3cGPool::ExiledSlots(n, what) => (0..n)
                .filter_map(|i| Game::slot_object(item, legal, i))
                .filter(|&c| self.obj(c).zone == Zone::Exile && self.w3cg_card_ok(c, what))
                .map(object)
                .collect(),
            W3cGPool::Targets => item
                .targets
                .iter()
                .zip(legal)
                .filter(|(_, &ok)| ok)
                .map(|(&t, _)| t)
                .collect(),
        }
    }

    /// `n` different ones of `from` at random (all of them if there are no more), in random order.
    fn w3cg_sample<T>(&mut self, mut from: Vec<T>, n: usize) -> Vec<T> {
        let mut out = Vec::new();
        while out.len() < n && !from.is_empty() {
            let i = if from.len() == 1 {
                0
            } else {
                self.rng.below(from.len())
            };
            out.push(from.remove(i));
        }
        out
    }

    /// The next trigger waiting to go on the stack, readied (`w3cg_prepare_trigger`). False: it
    /// leaves the queue instead.
    pub(super) fn w3cg_prepare_next_trigger(&mut self) -> bool {
        let Some(mut item) = self.triggered.first().cloned() else {
            return true;
        };
        let ready = self.w3cg_prepare_trigger(&mut item);
        if ready {
            self.triggered[0] = item;
        } else {
            self.triggered.remove(0);
            self.triggered_scanned = self.triggered_scanned.saturating_sub(1);
        }
        ready
    }

    /// A trigger about to go on the stack: a mode "chosen at random" (among those with legal
    /// targets, CR 700.2) and targets "chosen at random" (among the legal ones) are picked now.
    /// False: it has none to pick and leaves the stack (CR 603.3d).
    fn w3cg_prepare_trigger(&mut self, item: &mut StackItem) -> bool {
        let StackKind::Trigger(n) = item.kind else {
            return true;
        };
        let ext = &self.def_of(item.source).lp_pb.w3c_g;
        let random_target = ext.random_targets.contains(&n);
        let random_mode = match ext.modes {
            W3cGModes::Chosen => false,
            W3cGModes::Random => true,
            W3cGModes::RandomUnlessDiscarded => !self.discarded_this_turn(item.controller),
        };
        let ability = self.ability_of(item).clone();
        if random_mode && item.mode.is_none() && !ability.modes.is_empty() {
            if !self.condition_holds(&ability, item.controller, item.source) {
                return true; // its own check drops it
            }
            let open: Vec<usize> = (0..ability.modes.len())
                .filter(|&m| self.trigger_can_target(item, &ability.modes[m]))
                .collect();
            let Some(&m) = self.w3cg_sample(open, 1).first() else {
                return false;
            };
            item.mode = Some(m as u8);
            self.events.push(Event::Triggered { source: item.source });
        }
        if random_target {
            while let Some(f) = self.ability_of(item).targets.get(item.targets.len()).copied() {
                let open: Vec<Target> = self
                    .candidates(&f, item.controller)
                    .into_iter()
                    .filter(|&t| self.slot_ok(item, &f, t))
                    .collect();
                let Some(&t) = self.w3cg_sample(open, 1).first() else {
                    return false;
                };
                item.targets.push(match t {
                    Target::Player(q) => Chosen::Player(q),
                    Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
                });
            }
        }
        true
    }

    /// Whether `p` has discarded a card this turn.
    fn discarded_this_turn(&self, p: PlayerId) -> bool {
        let (turn, n) = self.discarded_turn[p];
        turn == self.turn && n > 0
    }

    // ---- attacks ----

    /// Adds an attack rule for `c` for the current combat, in place of its earlier one.
    fn w3cg_attack_rule(&mut self, c: ObjId, must: Option<PlayerId>, barred: u8) {
        let (turn, combat, zcc) = (self.turn, self.combats_this_turn, self.obj(c).zcc);
        self.w3cg
            .rules
            .retain(|r| (r.turn, r.combat) == (turn, combat) && r.creature != c);
        self.w3cg.rules.push(AttackRule {
            creature: c,
            zcc,
            turn,
            combat,
            must,
            barred,
        });
    }

    /// The attack moves with this lane's rules applied: a creature that must attack a player it can
    /// attack without paying (CR 508.1d) attacks no one else, and combat can't start without it; a
    /// creature that can't attack a player has no such move.
    pub(super) fn w3cg_attack_filter(&self, v: &mut Vec<Action>) {
        let now = (self.turn, self.combats_this_turn);
        let rules: Vec<AttackRule> = self
            .w3cg
            .rules
            .iter()
            .copied()
            .filter(|r| (r.turn, r.combat) == now && r.zcc == self.obj(r.creature).zcc)
            .collect();
        if rules.is_empty() {
            return;
        }
        let multi = self.multi_combat_now();
        let one_defender = if multi { None } else { Some(self.defender()) };
        // (the creature, the player attacked, whether it's the player themselves)
        let of = |a: &Action| -> Option<(ObjId, PlayerId, bool)> {
            match *a {
                Action::Attack(c) => one_defender.map(|q| (c, q, true)),
                Action::AttackPlayer(c, q) => Some((c, q, true)),
                Action::AttackPlaneswalker(c, w) => Some((c, self.attacked_through(w), false)),
                _ => None,
            }
        };
        for r in rules {
            if r.barred != 0 {
                let had = v.iter().any(|a| of(a).is_some_and(|m| m.0 == r.creature));
                v.retain(|a| {
                    of(a).is_none_or(|(c, q, player)| {
                        let walker = !player
                            && matches!(*a, Action::AttackPlaneswalker(_, w) if self.types_of(w).battle);
                        c != r.creature || walker || r.barred & (1 << q) == 0
                    })
                });
                let left = |c: ObjId| v.iter().any(|a| of(a).is_some_and(|m| m.0 == c));
                // Its own "attacks each combat if able" asks nothing more once it can't.
                if had && !left(r.creature) && !v.contains(&Action::FinishAttacks) {
                    let p = self.active;
                    let forced = self.must_attack_turn[p] == self.turn;
                    let other = self.creatures(p).any(|c| {
                        c != r.creature
                            && (self.def_of(c).must_attack
                                || forced
                                || self.is_goaded(c)
                                || self.mpmb_must_attack(c))
                            && left(c)
                    });
                    if !other {
                        v.push(Action::FinishAttacks);
                    }
                }
            }
            if let Some(q) = r.must {
                let free = {
                    let f = |g: &Game| {
                        g.attack_tax(q, false) == 0 && g.lptax_attack_pips(self.active, false) == 0
                    };
                    if multi {
                        self.as_defender(q, f)
                    } else {
                        f(self)
                    }
                };
                let can = v.iter().any(|a| of(a) == Some((r.creature, q, true)));
                if can && free {
                    v.retain(|a| match of(a) {
                        Some(m) => m.0 != r.creature || m == (r.creature, q, true),
                        None => *a != Action::FinishAttacks,
                    });
                }
            }
        }
    }

    // ---- clash ----

    /// Clash (CR 701.30): `p` and `q` each reveal the top card of their library, then each puts it
    /// on the top or the bottom, in APNAP order.
    fn w3cg_clash(&mut self, p: PlayerId, q: PlayerId, you_won: W3cGAgain) {
        let top = |g: &Game, x: PlayerId| g.players[x].library.last().copied();
        let mv = |g: &Game, c: Option<ObjId>| c.map(|c| g.def_of(c).cost.mana_value());
        let (a, b) = (top(self, p), top(self, q));
        let (ma, mb) = (mv(self, a), mv(self, b));
        // CR 701.30d: a player wins if their card's mana value is greater than each other revealed
        // card's; with no card revealed they can't win.
        let winner = match (ma, mb) {
            (Some(x), Some(y)) if x > y => Some(p),
            (Some(x), Some(y)) if y > x => Some(q),
            (Some(_), None) => Some(p),
            (None, Some(_)) => Some(q),
            _ => None,
        };
        let left: Vec<(PlayerId, ObjId)> = self
            .apnap()
            .filter_map(|x| {
                if x == p {
                    a.map(|c| (x, c))
                } else if x == q {
                    b.map(|c| (x, c))
                } else {
                    None
                }
            })
            .collect();
        self.w3cg.clash = Some(Clash {
            left,
            winner,
            you_won,
        });
        if let Some(r) = self.resolving.as_mut() {
            r.item.about = Some(q);
        }
        self.w3cg_push_one(W3cGEffect::ClashNext);
    }

    fn w3cg_clash_next(&mut self, item: &StackItem) {
        let Some(k) = self.w3cg.clash.as_mut() else {
            return;
        };
        if !k.left.is_empty() {
            let (x, card) = k.left.remove(0);
            self.w3cg_push_one(W3cGEffect::ClashNext);
            // `Yes` the top, `No` the bottom.
            return self.ask(x, Decision::Tuck { card });
        }
        let Some(k) = self.w3cg.clash.take() else {
            return;
        };
        if let Some(w) = k.winner {
            self.w3cg_fire(w, W3cGWhen::YouWinClash);
            if w == item.controller {
                self.w3cg_push(k.you_won.0);
            }
        }
    }

    // ---- effects ----

    pub(super) fn w3cg_effect(&mut self, item: &StackItem, legal: &[bool], e: W3cGEffect) {
        let p = item.controller;
        let src = item.source;
        match e {
            W3cGEffect::Flip { win, lose } => self.w3cg_flip(p, FlipTask::Branch { win, lose }),
            W3cGEffect::PlayerFlips { who, win, lose } => {
                if let Some(&q) = self.players_for(item, legal, who).first() {
                    self.w3cg_flip(q, FlipTask::Branch { win, lose });
                }
            }
            W3cGEffect::FlipUntilLose { may_stop, then } => self.w3cg_flip(
                p,
                FlipTask::UntilLose {
                    may_stop,
                    then,
                    wins: 0,
                },
            ),
            W3cGEffect::FlipChosenNumber { then } => {
                self.w3cg.flip = Some((p, FlipTask::Number { n: 0, left: 0, then }));
                let max = MAX_CHOSEN_FLIPS;
                self.ask(p, Decision::LaneW3cG(W3cGAsk::HowManyFlips { max }));
            }
            W3cGEffect::FlipHeads { n, then } => {
                if n > 0 {
                    self.w3cg_flip(
                        p,
                        FlipTask::Heads {
                            left: n,
                            heads: 0,
                            then,
                        },
                    );
                }
            }
            W3cGEffect::FlipForEachOpponent { win, lose } => {
                let left = self.opponents(p).len() as u8;
                if left > 0 {
                    self.w3cg_flip(
                        p,
                        FlipTask::Opponents {
                            left,
                            won: 0,
                            win,
                            lose,
                        },
                    );
                }
            }
            W3cGEffect::CrookedScales => self.w3cg_flip(p, FlipTask::Scales),
            W3cGEffect::Roll { n, sides, then } => {
                let total: u32 = self.w3cg_roll(p, n as usize, sides).iter().sum();
                self.w3cg_set_x(total, total);
                self.w3cg_push(then);
            }
            W3cGEffect::RollTable { sides, plus, rows } => {
                let plus = match plus {
                    W3cGPlus::Nothing => 0,
                    W3cGPlus::CardsInHand => self.players[p].hand.len() as u32,
                    W3cGPlus::CreaturesDiedToYourGraveyard => self.w3cg_died_to_graveyard(p).len() as u32,
                    W3cGPlus::TargetsManaValue => (0..item.targets.len())
                        .filter_map(|i| Game::slot_object(item, legal, i as u8))
                        .map(|c| self.def_of(c).cost.mana_value())
                        .sum(),
                    W3cGPlus::Amount => item.amount.max(0) as u32,
                };
                let total = plus + self.w3cg_roll(p, 1, sides)[0];
                self.w3cg_set_amount(total as i32);
                if let Some(row) = rows.iter().rev().find(|r| r.0 <= total) {
                    self.w3cg_push(row.1);
                }
            }
            W3cGEffect::RollTwoHigher { sides, rows } => {
                let extra = self
                    .permanents(p)
                    .filter(|&x| self.def_of(x).lp_pb.w3c_g.extra_die && !self.lost_abilities(x))
                    .count();
                // An ignored roll never happened (CR 706.6): only the highest counts.
                let roll = (0..2 + extra).map(|_| self.roll_die(sides)).max().unwrap_or(1);
                self.w3cg_note(roll);
                self.w3cg_fire(p, W3cGWhen::YouRollDice);
                if roll == sides {
                    self.w3cg_fire(p, W3cGWhen::YouRollHighest);
                }
                self.w3cg_set_amount(roll as i32);
                if let Some(row) = rows.iter().rev().find(|r| r.0 <= roll) {
                    self.w3cg_push(row.1);
                }
            }
            W3cGEffect::RollTwoChoose { sides, then } => {
                let rolls = self.w3cg_roll(p, 2, sides);
                if rolls[0] != rolls[1] {
                    let r = rolls.clone();
                    self.ask(p, Decision::LaneW3cG(W3cGAsk::ChooseRoll { rolls: r, then }));
                    if self.decision.is_some() {
                        return;
                    }
                }
                self.w3cg_set_x(rolls[0], rolls[1]);
                self.w3cg_push(then);
            }
            W3cGEffect::Clash { .. } | W3cGEffect::ClashRepeat { .. } => {
                let (defending, win) = match e {
                    W3cGEffect::Clash { defending, win } => (defending, W3cGAgain(win)),
                    W3cGEffect::ClashRepeat { defending, again } => (defending, again),
                    _ => unreachable!(),
                };
                let q = if defending {
                    Some(self.damaged_player(item))
                } else if self.opponents(p).len() <= 1 {
                    self.opponents(p).next()
                } else if std::mem::take(&mut self.w3cg.clash_asked) {
                    self.chosen_player.take()
                } else {
                    // Runs again with the answer (`chosen_player`).
                    self.w3cg_push_one(e);
                    self.w3cg.clash_asked = true;
                    let purpose = PlayerPurpose::Opponent;
                    self.ask(p, Decision::ChooseOpponent { purpose });
                    return;
                };
                if let Some(q) = q.filter(|&q| q != p && !self.has_left(q)) {
                    self.w3cg_clash(p, q, win);
                }
            }
            W3cGEffect::ClashNext => self.w3cg_clash_next(item),
            W3cGEffect::PickRandom { pool, n, at } => {
                let from = self.w3cg_pool(item, legal, pool);
                let picked = self.w3cg_sample(from, n as usize);
                for i in 0..n {
                    self.w3cg_set_slot(at + i, picked.get(i as usize).copied());
                }
            }
            W3cGEffect::Choose { pool, at, optional } => {
                let from = self.w3cg_pool(item, legal, pool);
                self.w3cg_choose(p, from, at, optional);
            }
            W3cGEffect::SlotPlayerChooses { slot, pool, at } => {
                let from = self.w3cg_pool(item, legal, pool);
                match self.players_for(item, legal, Who::TargetPlayer(slot)).first() {
                    Some(&q) => self.w3cg_choose(q, from, at, false),
                    None => self.w3cg_set_slot(at, None),
                }
            }
            W3cGEffect::ExileRandomPermanentTokenCopy => {
                let from = self.w3cg_pool(item, legal, W3cGPool::YourGraveyard(W3cGCard::Permanent));
                let Some(&Chosen::Object(c, _)) = self.w3cg_sample(from, 1).first() else {
                    return;
                };
                let def = self.obj(c).def;
                let types = self.defs[def].types;
                self.move_to(c, Zone::Exile);
                let mut made = Vec::new();
                for _ in 0..self.token_doubling(p) * self.creature_token_tripling(p, types.creature) {
                    let id = self.add_card(p, def, Zone::Hand);
                    self.obj_mut(id).copy_token = true;
                    self.move_to(id, Zone::Battlefield);
                    if self.obj(id).zone == Zone::Battlefield {
                        self.obj_mut(id).tapped = true;
                        made.push(id);
                    }
                }
                self.last_created = made;
                if types.land {
                    self.w3cg_push_one(e); // one card fewer in the graveyard each time
                }
            }
            W3cGEffect::ExileTopWithSource(n) => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                for at in 0..n {
                    let c = self.players[p].library.last().copied();
                    if let Some(c) = c {
                        self.move_to(c, Zone::Exile);
                        let z = self.obj(c).zcc;
                        self.exiled_with.push((src, zcc, c, z));
                    }
                    self.w3cg_set_slot(at, c.map(|c| Chosen::Object(c, self.obj(c).zcc)));
                }
            }
            W3cGEffect::ExiledSlotOntoBattlefield(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Exile {
                        self.move_to_under(c, p);
                    }
                }
            }
            W3cGEffect::TokenWithCounterPerCreatureSlot { def, n } => {
                let pool = W3cGPool::ExiledSlots(n, W3cGCard::Creature);
                let counters = self.w3cg_pool(item, legal, pool).len() as i32;
                self.create_token(p, def);
                if counters > 0 {
                    for x in self.last_created.clone() {
                        self.add_counters(x, counters);
                    }
                }
            }
            W3cGEffect::ExiledWithSourceOntoBattlefield => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                for c in self.w3cg_exiled_with(src, zcc) {
                    if self.w3cg_card_ok(c, W3cGCard::Permanent) {
                        self.move_to_under(c, p);
                    }
                }
            }
            W3cGEffect::EachSacrificesNontokenCreature { asked } => {
                let players: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
                if let Some(&q) = players.get(asked as usize) {
                    self.w3cg_push_one(W3cGEffect::EachSacrificesNontokenCreature { asked: asked + 1 });
                    let from: Vec<Chosen> = self
                        .permanents(q)
                        .filter(|&x| self.types_of(x).creature && !self.is_token(x))
                        .filter(|&x| !self.cant_be_sacrificed(x))
                        .map(|x| Chosen::Object(x, self.obj(x).zcc))
                        .collect();
                    return self.w3cg_choose(q, from, asked, false);
                }
                let yours = Game::slot_object(item, legal, 0).map_or(0, |x| self.toughness(x));
                self.w3cg_set_amount(yours);
                for (at, &q) in players.iter().enumerate() {
                    let at = at as u8;
                    if let Some(x) = Game::slot_object(item, legal, at) {
                        self.move_to(x, Zone::Graveyard);
                        self.sacrificed(x, q);
                        let there = self.obj(x).zone == Zone::Graveyard;
                        self.w3cg_set_slot(at, there.then_some(Chosen::Object(x, self.obj(x).zcc)));
                    }
                }
            }
            W3cGEffect::TruthOrConsequences { asked } => {
                if asked == 0 {
                    self.w3cg.votes = [0, 0];
                }
                let next = std::iter::once(p).chain(self.opponents(p)).nth(asked as usize);
                if let Some(q) = next {
                    self.w3cg_push_one(W3cGEffect::TruthOrConsequences { asked: asked + 1 });
                    return self.ask(q, Decision::LaneW3cG(W3cGAsk::TruthOrConsequences));
                }
                let [truth, consequences] = self.w3cg.votes;
                self.w3cg_set_x(truth, 3 * consequences);
                const RESULT: Fx = &[
                    Effect::DrawX,
                    Effect::LaneW3cG(W3cGEffect::PickRandom {
                        pool: W3cGPool::Opponents,
                        n: 1,
                        at: 0,
                    }),
                    Effect::LaneW3cG(W3cGEffect::AmountDamageToThatPlayer),
                ];
                self.w3cg_push(RESULT);
            }
            W3cGEffect::ChooseNonlandOfEachOpponent { done } => {
                let Some(q) = self.opponents(p).nth(done as usize) else {
                    return;
                };
                self.w3cg_push_one(W3cGEffect::ChooseNonlandOfEachOpponent { done: done + 1 });
                let from: Vec<Chosen> = self
                    .permanents(q)
                    .filter(|&x| !self.types_of(x).land)
                    .map(|x| Chosen::Object(x, self.obj(x).zcc))
                    .collect();
                let at = item.targets.len() as u8;
                self.w3cg_choose(p, from, at, false);
            }
            W3cGEffect::Scry(n) => {
                let n = self.w3cg_num(item, n);
                if n > 0 {
                    self.run_effect(item, legal, Effect::Scry { n: n.min(255) as u8 });
                }
            }
            W3cGEffect::SetX(n) => {
                let n = self.w3cg_num(item, n);
                if let Some(r) = self.resolving.as_mut() {
                    r.item.x = n.min(255) as u8;
                }
            }
            W3cGEffect::DoublePtSelf => {
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let (power, toughness) = (self.power(src), self.toughness(src));
                    self.w3cg_pump(src, power, toughness);
                }
            }
            W3cGEffect::DamagedPlayerLosesHalf { up } => {
                let q = self.damaged_player(item);
                let life = self.players[q].life;
                if life > 0 && !self.has_left(q) {
                    self.lose_life(q, (life + up as i32) / 2);
                }
            }
            W3cGEffect::DamageSlotController { slot, n } => {
                // Its controller, or the last one it had (CR 608.2h).
                if let Some(x) = Game::slot_object(item, legal, slot) {
                    let q = self.obj(x).controller;
                    if !self.has_left(q) {
                        self.deal_damage(src, Target::Player(q), n);
                    }
                }
            }
            W3cGEffect::ReturnTriggeringSpellToHand => {
                let at = item.extra.and_then(|c| {
                    self.items
                        .iter()
                        .position(|i| i.kind == StackKind::Spell && i.source == c)
                });
                if let Some(i) = at {
                    // Cast with flashback or jump-start: exiled instead (CR 702.34a, 702.133a).
                    let spell = self.items.remove(i);
                    let exiled = spell.flashback || self.w3ce_exiled_leaving_stack(spell.source);
                    self.move_to(spell.source, if exiled { Zone::Exile } else { Zone::Hand });
                }
            }
            W3cGEffect::ReanimateWithXCounters(slot) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    if self.obj(c).zone == Zone::Graveyard {
                        self.move_to_under(c, p);
                        if self.obj(c).zone == Zone::Battlefield {
                            self.add_counters(c, item.x as i32);
                        }
                    }
                }
            }
            W3cGEffect::DestroyCreaturesPowerAtLeastX => self.run_effect(
                item,
                legal,
                Effect::DestroyAllCreaturesPowerAtLeast(item.x as i32),
            ),
            W3cGEffect::BasicsTapped(n) => {
                let n = self.w3cg_num(item, n);
                if n > 0 {
                    let search = Effect::Search {
                        what: crate::effect::SearchFor::BasicLand,
                        to: crate::effect::SearchTo::Battlefield { tapped: true },
                        n: n.min(255) as u8,
                        kicked_n: None,
                    };
                    self.run_effect(item, legal, search);
                } else {
                    self.shuffle_library(p);
                }
            }
            W3cGEffect::MayCastFromHandFree {
                max,
                instant_or_sorcery,
            } => {
                let max = self.w3cg_num(item, max);
                let cards: Vec<ObjId> = self.players[p]
                    .hand
                    .iter()
                    .copied()
                    .filter(|&c| {
                        let t = self.types_of(c);
                        !t.land
                            && self.def_of(c).cost.mana_value() <= max
                            && (!instant_or_sorcery || t.instant || t.sorcery)
                    })
                    .collect();
                if !cards.is_empty() {
                    for &c in &cards {
                        self.obj_mut(c).cast_free = true;
                    }
                    self.free_casts.extend(cards);
                    self.free_caster = p;
                    self.free_casts_one = true;
                }
            }
            W3cGEffect::RevealUntilCreatureMvX => {
                let mut rest = Vec::new();
                let mut found = None;
                while let Some(c) = self.players[p].library.pop() {
                    if self.types_of(c).creature && self.def_of(c).cost.mana_value() == item.x as u32 {
                        found = Some(c);
                        break;
                    }
                    rest.push(c);
                }
                if let Some(c) = found {
                    self.players[p].library.push(c);
                    self.move_to(c, Zone::Battlefield);
                }
                self.rng.shuffle(&mut rest);
                for c in rest {
                    self.players[p].library.insert(0, c);
                }
            }
            W3cGEffect::ReturnCreaturesDiedThisTurn { battlefield } => {
                for c in self.w3cg_died_to_graveyard(p) {
                    if battlefield {
                        self.move_to_under(c, p);
                    } else {
                        self.move_to(c, Zone::Hand);
                    }
                }
            }
            W3cGEffect::ReturnTargetsToHand { gain } => {
                let cards: Vec<ObjId> = (0..item.targets.len())
                    .filter_map(|i| Game::slot_object(item, legal, i as u8))
                    .collect();
                let mv: u32 = cards.iter().map(|&c| self.def_of(c).cost.mana_value()).sum();
                for c in cards {
                    self.move_to(c, Zone::Hand);
                }
                if gain && mv > 0 {
                    self.gain_life(p, mv as i32);
                }
            }
            W3cGEffect::HexThenMove => {
                let q = self.that_player(item);
                if item.amount > 0 && !self.has_left(q) {
                    self.deal_damage(src, Target::Player(q), item.amount);
                }
                if self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    let on = self.obj(src).enchanted_player;
                    let others: Vec<PlayerId> = self.opponents(p).filter(|&o| Some(o) != on).collect();
                    if let Some(&o) = self.w3cg_sample(others, 1).first() {
                        self.obj_mut(src).enchanted_player = Some(o);
                    }
                }
            }
            W3cGEffect::EachRollsHighestNotAttacked => {
                let rolls: Vec<(PlayerId, u32)> =
                    self.apnap().map(|q| (q, self.w3cg_roll(q, 1, 20)[0])).collect();
                let best = rolls.iter().map(|r| r.1).max().unwrap_or(0);
                let barred = rolls
                    .iter()
                    .filter(|r| r.1 == best && r.0 != p)
                    .fold(0u8, |m, r| m | 1 << r.0);
                if barred != 0 && self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.w3cg_attack_rule(src, None, barred);
                }
            }
            W3cGEffect::AttacksRandomNotLastCombat => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                let zcc = self.obj(src).zcc;
                let (turn, combat) = self.w3cg.combats[p][0];
                let from: Vec<PlayerId> = self
                    .opponents(p)
                    .filter(|&q| !self.w3cg.attacked.contains(&(src, zcc, turn, combat, q)))
                    .collect();
                match self.w3cg_sample(from, 1).first() {
                    Some(&q) => self.w3cg_attack_rule(src, Some(q), 0),
                    None => self.become_tapped(src),
                }
            }
            W3cGEffect::PumpSelfPerCardTypeInGraveyard => {
                let n = self.graveyard_card_types(p) as i32;
                if n > 0 && self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.w3cg_pump(src, n, n);
                }
            }
            W3cGEffect::UnpickedToBottom { targets } => {
                let n = targets as usize;
                for i in 0..n {
                    let Some(c) = Game::slot_object(item, legal, i as u8) else {
                        continue;
                    };
                    let picked =
                        (n..item.targets.len()).any(|j| Game::slot_object(item, legal, j as u8) == Some(c));
                    if !picked {
                        self.run_effect(item, legal, Effect::ToLibrary(i as u8, false));
                    }
                }
            }
            W3cGEffect::RandomKindOfCounter => {
                if self.obj(src).zone != Zone::Battlefield || !self.still_same_source(item) {
                    return;
                }
                const KINDS: [Keywords; 9] = [
                    Keywords::FLYING,
                    Keywords::FIRST_STRIKE,
                    Keywords::DEATHTOUCH,
                    Keywords::HEXPROOF,
                    Keywords::LIFELINK,
                    Keywords::MENACE,
                    Keywords::REACH,
                    Keywords::TRAMPLE,
                    Keywords::VIGILANCE,
                ];
                let o = self.obj(src);
                let mut kinds: Vec<Option<Keywords>> = KINDS
                    .into_iter()
                    .filter(|&k| !o.keyword_counters.has(k))
                    .map(Some)
                    .collect();
                if o.counters <= 0 {
                    kinds.push(None);
                }
                match self.w3cg_sample(kinds, 1).first() {
                    Some(&Some(k)) => self.run_effect(item, legal, Effect::KeywordCounterSelf(k)),
                    Some(None) => self.add_counters(src, 1),
                    None => {}
                }
            }
            W3cGEffect::EachRevealsDrawsRandomOpponentDamage => {
                let seats: Vec<PlayerId> = self.apnap().collect();
                let x = seats
                    .iter()
                    .filter_map(|&q| self.players[q].library.last())
                    .map(|&c| self.def_of(c).cost.mana_value())
                    .max()
                    .unwrap_or(0);
                for q in seats {
                    self.draw(q);
                }
                let from: Vec<PlayerId> = self.opponents(p).collect();
                if let Some(&q) = self.w3cg_sample(from, 1).first() {
                    if x > 0 {
                        self.deal_damage(src, Target::Player(q), x as i32);
                    }
                }
            }
            W3cGEffect::IfSpellMvAtLeast(n, fx) => {
                if item.extra.is_some_and(|c| self.w3cg_spell_mv(c) >= n) {
                    self.w3cg_push(fx);
                }
            }
            W3cGEffect::DestroyCreaturesExcept(slot) => {
                let keep = Game::slot_object(item, legal, slot);
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| self.types_of(x).creature && Some(x) != keep)
                    .collect();
                for x in all {
                    self.destroy(x);
                }
            }
            W3cGEffect::Trickery => self.w3cg_trickery(item, legal),
            W3cGEffect::LuckDice { def } => {
                let n = self
                    .permanents(p)
                    .filter(|&x| self.has_subtype(x, "Bobblehead"))
                    .count();
                let rolls = self.w3cg_roll(p, n, 6);
                for _ in 0..rolls.iter().filter(|&&r| r % 2 == 0).count() {
                    self.create_token(p, def);
                    for x in self.last_created.clone() {
                        self.obj_mut(x).tapped = true;
                    }
                }
                if rolls.iter().filter(|&&r| r == 6).count() == 7 {
                    self.run_effect(item, legal, Effect::WinTheGame);
                }
            }
            W3cGEffect::PlanarDie => {
                // Its symbols aren't numbers: no result to compare or to be the highest.
                let _ = self.rng.below(6);
                self.w3cg_fire(p, W3cGWhen::YouRollDice);
            }
            W3cGEffect::ThatPlayersCreaturesStayTapped => {
                self.w3cg.stay_tapped |= 1 << self.that_player(item);
            }
            W3cGEffect::MayTopInstead(slot) => {
                if Game::slot_object(item, legal, slot).is_some_and(|x| self.obj(x).zone == Zone::Battlefield)
                {
                    self.ask(p, Decision::LaneW3cG(W3cGAsk::TopInstead { slot }));
                }
            }
            W3cGEffect::RandomExiledWithSourceToHand => {
                let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
                let from = self.w3cg_exiled_with(src, zcc);
                if let Some(&c) = self.w3cg_sample(from, 1).first() {
                    self.move_to(c, Zone::Hand);
                }
            }
            W3cGEffect::IfAmountAtLeast(n, fx) => {
                if item.amount >= n {
                    self.w3cg_push(fx);
                }
            }
            W3cGEffect::PerAmount(fx) => {
                for _ in 0..item.amount.clamp(0, 1000) {
                    self.w3cg_push(fx);
                }
            }
            W3cGEffect::IfSlotCreatureCard(slot, yes, no) => {
                if let Some(c) = Game::slot_object(item, legal, slot) {
                    let fx = if self.def_of(c).types.creature { yes } else { no };
                    self.w3cg_push(fx);
                }
            }
            W3cGEffect::AttacksSlotPlayer(slot) => {
                let q = self
                    .players_for(item, legal, Who::TargetPlayer(slot))
                    .first()
                    .copied();
                if q.is_some() && self.obj(src).zone == Zone::Battlefield && self.still_same_source(item) {
                    self.w3cg_attack_rule(src, q, 0);
                }
            }
            W3cGEffect::DestroyAllNonland => {
                let all: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| !self.types_of(x).land)
                    .collect();
                for x in all {
                    self.destroy(x);
                }
            }
            W3cGEffect::AmountDamageToThatPlayer => {
                let q = self.that_player(item);
                if item.amount > 0 && !self.has_left(q) {
                    self.deal_damage(src, Target::Player(q), item.amount);
                }
            }
            W3cGEffect::About(q) => {
                if let Some(r) = self.resolving.as_mut() {
                    r.item.about = Some(q as PlayerId);
                }
            }
        }
    }

    fn w3cg_num(&self, item: &StackItem, n: W3cGNum) -> u32 {
        match n {
            W3cGNum::X => item.x as u32,
            W3cGNum::Amount => item.amount.max(0) as u32,
            W3cGNum::N(n) => n as u32,
        }
    }

    /// `x` gets +`power`/+`toughness` until end of turn.
    fn w3cg_pump(&mut self, x: ObjId, power: i32, toughness: i32) {
        let zcc = self.obj(x).zcc;
        self.until_eot.push(Modifier {
            obj: x,
            zcc,
            power,
            toughness,
            keywords: Keywords::NONE,
            dies: None,
        });
    }

    /// Puts what was picked into the resolving entry's slot `at` (`None`: an illegal slot).
    fn w3cg_set_slot(&mut self, at: u8, t: Option<Chosen>) {
        let Some(r) = self.resolving.as_mut() else {
            return;
        };
        let none = Chosen::Object(r.item.source, u32::MAX);
        let n = at as usize + 1;
        if r.item.targets.len() < n {
            r.item.targets.resize(n, none);
        }
        if r.legal.len() < r.item.targets.len() {
            r.legal.resize(r.item.targets.len(), false);
        }
        if let Some(Chosen::Player(q)) = t {
            r.item.about = Some(q);
        }
        r.legal[at as usize] = t.is_some();
        r.item.targets[at as usize] = t.unwrap_or(none);
    }

    fn w3cg_choose(&mut self, p: PlayerId, from: Vec<Chosen>, at: u8, optional: bool) {
        if from.len() == 1 && !optional {
            return self.w3cg_set_slot(at, from.first().copied()); // nothing to choose
        }
        self.w3cg_set_slot(at, None);
        if !from.is_empty() {
            self.ask(p, Decision::LaneW3cG(W3cGAsk::PickFor { from, at, optional }));
        }
    }

    /// The mana value of a spell on the stack, or the one it had (its X counted, CR 202.3e).
    fn w3cg_spell_mv(&self, c: ObjId) -> u32 {
        let x = self
            .items
            .iter()
            .rev()
            .find(|i| i.source == c && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
            .map(|i| i.x as u32)
            .or_else(|| {
                self.cast_snapshots
                    .iter()
                    .rev()
                    .find(|s| s.source == c)
                    .map(|s| s.x as u32)
            });
        let cost = self.def_of(c).cost;
        cost.mana_value() + cost.x as u32 * x.unwrap_or(0)
    }

    /// Neverwinter Hydra's dice, as `x` enters.
    pub(super) fn w3cg_entered(&mut self, x: ObjId) {
        let sides = self.def_of(x).lp_pb.w3c_g.enters_with_x_dice;
        if sides > 0 {
            let (p, n) = (self.obj(x).controller, self.obj(x).x as usize);
            let total: u32 = self.w3cg_roll(p, n, sides).iter().sum();
            self.enter_add_counters(x, total as i32);
        }
    }

    /// The cards still exiled with `src` (as the object it was at `zcc`).
    fn w3cg_exiled_with(&self, src: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|e| (e.0, e.1) == (src, zcc))
            .filter(|e| self.obj(e.2).zone == Zone::Exile && self.obj(e.2).zcc == e.3)
            .map(|e| e.2)
            .collect()
    }

    /// "Activate only if ..." of ability `n` of `x`.
    pub(super) fn w3cg_may_activate(&self, p: PlayerId, x: ObjId, n: usize) -> bool {
        match self.def_of(x).lp_pb.w3c_g.activate_only_if {
            Some((k, c)) if k == n => self.w3cg_condition(c, p, x),
            _ => true,
        }
    }

    pub(super) fn w3cg_condition(&self, c: W3cGCond, p: PlayerId, src: ObjId) -> bool {
        match c {
            W3cGCond::CreatureCardsExiledWithSource(n) => {
                self.w3cg_exiled_with(src, self.obj(src).zcc)
                    .into_iter()
                    .filter(|&c| self.def_of(c).types.creature)
                    .count()
                    >= n as usize
            }
            W3cGCond::CreatureCardsInGraveyardOf(sub, n) => {
                self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.w3cg_card_ok(c, W3cGCard::CreatureOf(sub)))
                    .count()
                    >= n as usize
            }
        }
    }

    /// Tibalt's Trickery.
    fn w3cg_trickery(&mut self, item: &StackItem, legal: &[bool]) {
        let Some(spell) = Game::slot_object(item, legal, 0) else {
            return;
        };
        let Some(q) = self
            .items
            .iter()
            .find(|i| i.source == spell && matches!(i.kind, StackKind::Spell | StackKind::SpellCopy))
            .map(|i| i.controller)
        else {
            return;
        };
        let name = self.def_of(spell).name.clone();
        self.run_effect(item, legal, Effect::Counter(0));
        let n = self.rng.below(3) + 1;
        self.mill(q, n);
        let mut rest = Vec::new();
        let mut hit = None;
        while let Some(&c) = self.players[q].library.last() {
            self.move_to(c, Zone::Exile);
            if !self.def_of(c).types.land && self.def_of(c).name != name {
                hit = Some(c);
                break;
            }
            rest.push(c);
        }
        rest.retain(|&c| self.obj(c).zone == Zone::Exile);
        for &c in &rest {
            self.move_to(c, Zone::Library);
        }
        self.put_among_rest(q, rest, false);
        if let Some(c) = hit.filter(|&c| self.obj(c).zone == Zone::Exile) {
            // As cascade: cast it now, or it goes to the bottom too.
            self.obj_mut(c).cast_free = true;
            self.free_casts.push(c);
            self.free_caster = q;
            self.free_casts_to_bottom = true;
        }
    }

    // ---- hooks on older paths, each behind `W3cGState::on` ----

    /// `p` cast a noncreature spell: Curses on them (`W3cGWhen::EnchantedPlayerCastsNoncreature`).
    pub(super) fn w3cg_noncreature_cast(&mut self, p: PlayerId) {
        let curses: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| self.obj(x).enchanted_player == Some(p))
            .collect();
        for x in curses {
            let n = self.triggered.len();
            self.fire_source(x, When::W3cG(W3cGWhen::EnchantedPlayerCastsNoncreature));
            for t in &mut self.triggered[n..] {
                t.about = Some(p);
            }
        }
    }

    /// The active player's combat phase begins.
    pub(super) fn w3cg_combat_began(&mut self) {
        let now = (self.turn, self.combats_this_turn);
        let c = &mut self.w3cg.combats[self.active];
        if c[1] != now {
            *c = [c[1], now];
        }
    }

    /// Attackers were declared: remembers who attacked whom, for the cards that ask.
    pub(super) fn w3cg_attacks_declared(&mut self) {
        let Some(c) = self.combat.as_ref() else {
            return;
        };
        let (turn, combat) = (self.turn, self.combats_this_turn);
        let new: Vec<_> = c
            .attackers
            .iter()
            .copied()
            .filter(|&a| self.def_of(a).lp_pb.w3c_g.remembers_attacks)
            .filter(|&a| !c.at_planeswalker.iter().any(|e| e.0 == a))
            .map(|a| (a, self.obj(a).zcc, turn, combat, self.defending_player(a)))
            .collect();
        for e in new {
            self.w3cg.attacked.retain(|o| o.0 != e.0);
            self.w3cg.attacked.push(e);
        }
    }

    /// `a`'s untap step: creatures that don't untap in it (Pollen Lullaby).
    pub(super) fn w3cg_untap_step(&mut self, a: PlayerId) {
        if self.w3cg.stay_tapped & (1 << a) == 0 {
            return;
        }
        self.w3cg.stay_tapped &= !(1 << a);
        for x in self.creatures(a).collect::<Vec<_>>() {
            self.obj_mut(x).skip_untap = true;
        }
    }

    /// Creature cards in `p`'s graveyard that were put there from the battlefield this turn.
    fn w3cg_died_to_graveyard(&self, p: PlayerId) -> Vec<ObjId> {
        self.players[p]
            .graveyard
            .iter()
            .copied()
            .filter(|&c| {
                let o = self.obj(c);
                self.def_of(c).types.creature && o.graveyard_turn == self.turn && o.graveyard_from_battlefield
            })
            .collect()
    }

    // ---- decisions ----

    pub(super) fn w3cg_legal(&self, k: &W3cGAsk) -> Vec<Action> {
        match k {
            W3cGAsk::KeepCoin
            | W3cGAsk::FlipAgain { .. }
            | W3cGAsk::TopInstead { .. }
            | W3cGAsk::PayToRepeat => vec![Action::Yes, Action::No],
            W3cGAsk::PickFor { from, optional, .. } => from
                .iter()
                .map(|c| match *c {
                    Chosen::Player(q) => Action::ChoosePlayer(q),
                    Chosen::Object(x, _) => Action::Pick(x),
                })
                .chain(optional.then_some(Action::No))
                .collect(),
            W3cGAsk::HowManyFlips { max } => (0..=*max).map(Action::Amount).collect(),
            W3cGAsk::TruthOrConsequences => vec![Action::Mode(0), Action::Mode(1)],
            W3cGAsk::ChooseRoll { rolls, .. } => (0..rolls.len() as u8).map(Action::Mode).collect(),
        }
    }

    pub(super) fn w3cg_decide(&mut self, p: PlayerId, k: W3cGAsk, a: Action) {
        match k {
            W3cGAsk::KeepCoin => self.w3cg_flipped(a == Action::Yes),
            W3cGAsk::FlipAgain { wins } => {
                let Some((q, task)) = self.w3cg.flip.take() else {
                    return;
                };
                if a == Action::Yes {
                    self.w3cg_flip(q, task);
                } else if let FlipTask::UntilLose { then, .. } = task {
                    self.w3cg_set_x(wins, wins);
                    self.w3cg_push(then);
                }
            }
            W3cGAsk::HowManyFlips { .. } => {
                let (Some((q, FlipTask::Number { then, .. })), Action::Amount(n)) =
                    (self.w3cg.flip.take(), a)
                else {
                    return;
                };
                let n = n as u32;
                if n > 0 {
                    self.w3cg_flip(q, FlipTask::Number { n, left: n, then });
                } // zero flips, all won: two cards for each is none
            }
            W3cGAsk::ChooseRoll { rolls, then } => {
                let i = if a == Action::Mode(1) { 1 } else { 0 };
                self.w3cg_set_x(rolls[i], rolls[1 - i]);
                self.w3cg_push(then);
            }
            W3cGAsk::PickFor { from, at, .. } => {
                let t = from.into_iter().find(|c| match *c {
                    Chosen::Player(q) => a == Action::ChoosePlayer(q),
                    Chosen::Object(x, _) => a == Action::Pick(x),
                });
                self.w3cg_set_slot(at, t);
            }
            W3cGAsk::TopInstead { slot } => {
                if a == Action::Yes {
                    if let Some((item, legal)) =
                        self.resolving.as_ref().map(|r| (r.item.clone(), r.legal.clone()))
                    {
                        self.run_effect(&item, &legal, Effect::ToLibrary(slot, true));
                        // "Instead": the effects after this one don't move it again.
                        self.w3cg_set_slot(slot, None);
                    }
                }
            }
            W3cGAsk::TruthOrConsequences => {
                self.w3cg.votes[(a == Action::Mode(1)) as usize] += 1;
            }
            W3cGAsk::PayToRepeat => {
                if a == Action::Yes && self.can_pay_for(p, &W3CG_THREE, None, PayFor::Other) {
                    self.pay_mana(p, &W3CG_THREE, None);
                    self.w3cg_push_one(W3cGEffect::CrookedScales);
                } else {
                    const LOSE: Fx = &[Effect::Destroy(1)];
                    self.w3cg_push(LOSE);
                }
            }
        }
    }
}

/// {3} (Crooked Scales).
const W3CG_THREE: ManaCost = ManaCost {
    generic: 3,
    colored: [0; 5],
    hybrid: [0; 10],
    x: 0,
    twobrid: [0; 5],
    colorless: 0,
};

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::card::CardDef;
    use crate::Color;

    const FLIPS: Fx = &[Effect::LaneW3cG(W3cGEffect::FlipForEachOpponent {
        win: &[Effect::Draw { who: Who::You, n: 1 }],
        lose: &[Effect::Damage {
            amount: 3,
            kicked: None,
            to: Recipient::OpponentThatPlayer,
        }],
    })];
    const HIT: Effect = Effect::Damage {
        amount: 2,
        kicked: None,
        to: Recipient::Target(0),
    };
    const RANDOM: Fx = &[
        Effect::LaneW3cG(W3cGEffect::PickRandom {
            pool: W3cGPool::Opponents,
            n: 1,
            at: 0,
        }),
        HIT,
    ];
    const CHOSEN: Fx = &[
        Effect::LaneW3cG(W3cGEffect::Choose {
            pool: W3cGPool::Opponents,
            at: 0,
            optional: false,
        }),
        HIT,
    ];
    const ROW1: Fx = &[Effect::GainLife { who: Who::You, n: 1 }];
    const ROW2: Fx = &[Effect::GainLife { who: Who::You, n: 2 }];
    const ROW3: Fx = &[Effect::GainLife { who: Who::You, n: 3 }];
    const TABLE: Fx = &[Effect::LaneW3cG(W3cGEffect::RollTable {
        sides: 20,
        plus: W3cGPlus::Nothing,
        rows: &[(1, ROW1), (10, ROW2), (20, ROW3)],
    })];
    const UNTIL: Fx = &[Effect::LaneW3cG(W3cGEffect::FlipUntilLose {
        may_stop: false,
        then: &[Effect::LaneW3cG(W3cGEffect::PerAmount(ROW1))],
    })];

    /// Four seats (or `n`), seat 0's main phase, a free sorcery with `fx` in its hand.
    fn game(n: usize, fx: Fx) -> (Game, ObjId) {
        let spell = CardDef::spell("Test", "{0}", false, Ability::new(vec![], fx.to_vec()));
        let boss = CardDef::creature("Boss", "{9}", 1, 1, Keywords::NONE);
        let defs = Arc::new(vec![CardDef::basic_land("Plains", Color::White), boss, spell]);
        let deck = [0usize; 40];
        let decks: Vec<&[usize]> = vec![&deck; n];
        let bosses: Vec<&[usize]> = vec![&[1]; n];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &bosses, options, 1, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            g.apply(Action::PassPriority).unwrap();
        }
        let c = g.add_card(0, 2, Zone::Hand);
        (g, c)
    }

    fn force(g: &mut Game, draws: &[(usize, usize)]) {
        let seed = (0..10_000_000)
            .find(|&s| {
                let mut r = Rng::new(s);
                draws.iter().all(|&(n, want)| r.below(n) == want)
            })
            .expect("a seed");
        g.w3cg_seed(seed);
    }

    /// Casts the spell and passes until it has resolved or asks something.
    fn cast(g: &mut Game, c: ObjId) {
        g.apply(Action::Cast(c)).unwrap();
        while !g.items.is_empty() && matches!(g.pending, Pending::Priority(_)) {
            g.apply(Action::PassPriority).unwrap();
        }
    }

    fn lives(g: &Game) -> Vec<i32> {
        (0..g.n_players as usize).map(|p| g.players[p].life).collect()
    }

    #[test]
    fn a_coin_for_each_opponent_is_about_that_opponent() {
        let (mut g, c) = game(4, FLIPS);
        let hand = g.players[0].hand.len();
        force(&mut g, &[(2, 1), (2, 0), (2, 1)]);
        cast(&mut g, c);
        assert_eq!(lives(&g), vec![40, 37, 40, 37]);
        assert_eq!(g.players[0].hand.len(), hand - 1 + 1);
        assert_eq!(g.w3cg.last, vec![0, 1, 0]);
    }

    #[test]
    fn a_random_opponent_is_any_of_them_and_only_that_one() {
        for k in 0..3 {
            let (mut g, c) = game(4, RANDOM);
            force(&mut g, &[(3, k)]);
            cast(&mut g, c);
            let mut want = vec![40; 4];
            want[k + 1] = 38;
            assert_eq!(lives(&g), want);
        }
        let (mut g, c) = game(2, RANDOM);
        cast(&mut g, c);
        assert_eq!(lives(&g), vec![40, 38]);
    }

    #[test]
    fn a_chosen_opponent_is_the_players_choice() {
        let (mut g, c) = game(4, CHOSEN);
        cast(&mut g, c);
        assert_eq!(g.pending, Pending::Decide(0));
        let all: Vec<Action> = (1..4).map(Action::ChoosePlayer).collect();
        assert_eq!(g.legal_actions(), all);
        g.apply(Action::ChoosePlayer(2)).unwrap();
        assert_eq!(lives(&g), vec![40, 40, 38, 40]);
    }

    #[test]
    fn a_table_runs_the_row_of_its_range() {
        for (roll, gain) in [(1, 1), (9, 1), (10, 2), (19, 2), (20, 3)] {
            let (mut g, c) = game(2, TABLE);
            force(&mut g, &[(20, roll - 1)]);
            cast(&mut g, c);
            assert_eq!(g.players[0].life, 40 + gain, "rolled {roll}");
        }
    }

    #[test]
    fn flips_go_on_until_one_is_lost_and_end_at_the_cap() {
        let (mut g, c) = game(2, UNTIL);
        force(&mut g, &[(2, 0), (2, 0), (2, 0), (2, 1)]);
        cast(&mut g, c);
        assert_eq!(g.players[0].life, 43);
        // The cap: a win that would be one flip too many ends the run.
        let (mut g, c) = game(2, &[]);
        g.apply(Action::Cast(c)).unwrap();
        let task = FlipTask::UntilLose {
            may_stop: false,
            then: &[],
            wins: MAX_FLIPS - 1,
        };
        force(&mut g, &[(2, 0)]);
        let left = g.rng.clone();
        g.w3cg_flip(0, task);
        let mut one = left;
        one.next_u64();
        assert_eq!(g.w3cg.last, vec![1], "no flip after the last one");
        assert_eq!(g.rng.next_u64(), one.next_u64(), "one draw");
    }
}
