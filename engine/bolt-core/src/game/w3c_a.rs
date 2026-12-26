//! Push 3 core, lane A: counts and scales ("equal to the number of", "for each", "X is ...").
//!
//! One count source, [`W3cACount`], and a few users of it, instead of a variant per card:
//! - [`W3cAEffect::Run`]: count, then do one thing that many times or with that much ([`W3cADo`]);
//! - [`Scale::W3cA`]: a static ability's +X/+Y per count;
//! - [`W3cAExt::cda`]: a `*` power and/or toughness (CR 604.3, layer 7a);
//! - [`W3cAExt::enters_counters`]: "enters with a +1/+1 counter on it for each ...".
//!
//! # When a count is taken
//! - **Effects: on resolution**, once, as that effect of the spell or ability runs (CR 608.2h). An
//!   earlier effect of the same resolution is already seen: "gain 2 life. Then ... X is the life you
//!   gained this turn" counts those 2. Text that uses one X twice ("you draw X cards and lose X
//!   life") counts it once with [`W3cAEffect::Keep`] and reads it back with [`W3cACount::Kept`].
//! - **Statics, `cda`: continuously**, each time power or toughness is read. Nothing is stored.
//! - **`enters_counters`: as the permanent enters** (a replacement effect, CR 614.1c), with the
//!   permanent itself on the battlefield: use `other` for "each other".
//! - **On cast or on activation: never.** "As you cast this spell" / "as you activate this ability"
//!   needs a stored number and isn't here. The exceptions carry a number fixed earlier:
//!   [`W3cACount::X`] (chosen on cast) and [`W3cACount::Amount`] (fixed as the trigger went on the
//!   stack).
//!
//! # Last-known information (CR 608.2h, 113.7a)
//! - `Source`, `Slot` and `Extra` read the object as it is now while it's still that object on the
//!   battlefield, else as it last existed there.
//! - Group counts (`Permanents`, `Greatest`, `Total`, ...) never use it: they see what's there now.
//! - `ThisWay*` reads what [`W3cAEffect::Destroy`], [`W3cAEffect::Exile`], `ExileCards` and `Mill`
//!   of this resolution moved, as each object was just before it moved.
//!
//! A negative count is 0 (CR 107.1b).

use super::*;

/// Whose permanents, cards or numbers. A player who has left the game is never included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cAWho {
    You,
    /// Each of your opponents.
    Opponents,
    /// Every player.
    Everyone,
    /// The player in target slot `n`, or the controller of the object in it (as it last existed, if
    /// this resolution moved it). Nobody if that target is illegal.
    Slot(u8),
    /// "That player" / "defending player": the player the trigger is about, else the player the
    /// attacking source attacks, else (two players) the opponent. Nobody if none of these says.
    About,
    /// The player the effect is being applied to right now ("each player loses life equal to the
    /// number of creatures **they** control"); for an effect on objects, each one's controller.
    Each,
    /// The active player.
    Active,
    /// The player the attacking object the effect is being applied to attacks ("each attacking
    /// creature gets +1/+0 for each nonbasic land defending player controls").
    DefendingIt,
}

/// Which permanents or cards count. All the conditions set must hold; the card types are "any of".
/// Built from [`W3cAWhat::ANY`] with struct update syntax.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W3cAWhat {
    pub land: bool,
    pub creature: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub planeswalker: bool,
    pub instant: bool,
    pub sorcery: bool,
    /// Any of these subtypes (none listed: any). Changelings and granted types count, except in a
    /// static ability or `cda`, which reads types without other statics' grants (as `Scale`'s
    /// other subtype counts do: reading them there would be circular).
    pub subtypes: &'static [&'static str],
    /// None of these subtypes ("each non-Giant creature").
    pub not_subtypes: &'static [&'static str],
    /// Not the source ("other").
    pub other: bool,
    pub token: bool,
    pub nontoken: bool,
    pub tapped: bool,
    pub attacking: bool,
    pub noncreature: bool,
    pub nonland: bool,
    pub nonbasic: bool,
    pub legendary: bool,
    /// Modified (CR 700.9).
    pub modified: bool,
    /// With one or more +1/+1 counters on it.
    pub plus_counter: bool,
    /// With all of these keywords. In a static ability: printed or until end of turn only.
    pub keywords: Option<Keywords>,
    pub max_power: Option<i32>,
    pub min_power: Option<i32>,
    /// It entered the battlefield this turn.
    pub entered_this_turn: bool,
    /// This color (WUBRG index).
    pub color: Option<u8>,
    /// Its owner is another player ("you control but don't own").
    pub not_owned: bool,
    /// Artifact, legendary or Saga (CR 700.6).
    pub historic: bool,
    pub basic: bool,
    pub battle: bool,
    pub nonartifact: bool,
    /// Both an artifact and a creature (the card types above are "any of").
    pub artifact_creature: bool,
    /// Equipped: an Equipment is attached to it.
    pub equipped: bool,
    pub named: Option<&'static str>,
    /// The snow supertype (CR 205.4g). Push 5 core, lane small3.
    pub snow: bool,
    /// Not snow ("all nonsnow creatures"). Push 5 core, lane small3.
    pub nonsnow: bool,
}

impl W3cAWhat {
    pub const ANY: W3cAWhat = W3cAWhat {
        land: false,
        creature: false,
        artifact: false,
        enchantment: false,
        planeswalker: false,
        instant: false,
        sorcery: false,
        subtypes: &[],
        not_subtypes: &[],
        other: false,
        token: false,
        nontoken: false,
        tapped: false,
        attacking: false,
        noncreature: false,
        nonland: false,
        nonbasic: false,
        legendary: false,
        modified: false,
        plus_counter: false,
        keywords: None,
        max_power: None,
        min_power: None,
        entered_this_turn: false,
        color: None,
        not_owned: false,
        historic: false,
        basic: false,
        battle: false,
        nonartifact: false,
        artifact_creature: false,
        equipped: false,
        named: None,
        snow: false,
        nonsnow: false,
    };
    pub const CREATURE: W3cAWhat = W3cAWhat {
        creature: true,
        ..W3cAWhat::ANY
    };
    pub const LAND: W3cAWhat = W3cAWhat {
        land: true,
        ..W3cAWhat::ANY
    };
    pub const ARTIFACT: W3cAWhat = W3cAWhat {
        artifact: true,
        ..W3cAWhat::ANY
    };
    pub const ENCHANTMENT: W3cAWhat = W3cAWhat {
        enchantment: true,
        ..W3cAWhat::ANY
    };
    pub const PLANESWALKER: W3cAWhat = W3cAWhat {
        planeswalker: true,
        ..W3cAWhat::ANY
    };

    /// Permanents or cards with this subtype.
    pub const fn sub(subtypes: &'static [&'static str]) -> W3cAWhat {
        W3cAWhat {
            subtypes,
            ..W3cAWhat::ANY
        }
    }

    /// "other": not the source.
    pub const fn other(self) -> W3cAWhat {
        W3cAWhat { other: true, ..self }
    }
}

/// A number an object has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cAStat {
    /// In a static ability or `cda`: base power (reading the whole of it there would be circular).
    Power,
    /// As `Power`.
    Toughness,
    /// X counts as the value chosen while it's a spell on the stack, else 0 (CR 202.3e).
    ManaValue,
    /// The number of its colors.
    Colors,
    /// The number of its colors if it's multicolored, else 0 ("each multicolored creature gets +1/+1
    /// for each of its colors").
    ColorsIfMulticolored,
    PlusCounters,
    MinusCounters,
    /// Every counter on it, of every numbered kind.
    AnyCounters,
    /// Counters of the card's own named kind (`Object::kind_counters`).
    KindCounters,
    QuestCounters,
    TimeCounters,
    LoreCounters,
    LoyaltyCounters,
}

/// A number the game can be asked for. See the module docs for when it's taken and for last-known
/// information.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cACount {
    Fixed(i32),
    /// The sum of these ("the number of artifacts you control plus the number of artifact cards in
    /// your graveyard").
    Sum(&'static [W3cACount]),
    /// `n` times that ("twice the number of").
    Times(i32, &'static W3cACount),
    /// The greatest of these ("or ..., whichever is greater").
    Max(&'static [W3cACount]),
    /// Half that, rounded up.
    HalfUp(&'static W3cACount),
    /// Half that, rounded down.
    HalfDown(&'static W3cACount),
    /// The first minus the second ("the number of cards in your hand minus 4"); it may be
    /// negative. Push 5 core, lane small.
    Minus(&'static W3cACount, &'static W3cACount),
    /// Domain: the number of basic land types among lands you control. Push 5 core, lane small.
    Domain,
    /// The spell's or ability's X, as chosen on cast or activation.
    X,
    /// "That many", "that much": the trigger's amount, fixed as it triggered.
    Amount,
    /// What [`W3cAEffect::Keep`] stored earlier in this resolution.
    Kept,

    /// Permanents on the battlefield now.
    Permanents(W3cAWho, W3cAWhat),
    /// The greatest of a number among those permanents (0 with none).
    Greatest(W3cAStat, W3cAWho, W3cAWhat),
    /// Its total among them.
    Total(W3cAStat, W3cAWho, W3cAWhat),
    /// How many different values it has among them ("each different power").
    Distinct(W3cAStat, W3cAWho, W3cAWhat),
    /// How many different names they have.
    DistinctNames(W3cAWho, W3cAWhat),
    /// The number of colors among them.
    ColorsAmong(W3cAWho, W3cAWhat),
    /// Cards in graveyards now (never tokens).
    Cards(W3cAWho, W3cAWhat),
    /// Cards they own in exile, face up ones only (a face-down card has no characteristics).
    ExiledCards(W3cAWho, W3cAWhat),
    /// The greatest of a number among those graveyard cards.
    GreatestCard(W3cAStat, W3cAWho, W3cAWhat),
    /// Its total among them.
    TotalCards(W3cAStat, W3cAWho, W3cAWhat),
    /// Card types among cards in their graveyards together.
    CardTypesInGraveyards(W3cAWho),
    /// Cards in their hands.
    Hand(W3cAWho),
    /// Devotion to these colors, WUBRG (CR 700.5).
    Devotion([bool; 5]),
    /// The number of creatures in your party (CR 700.8).
    Party,
    /// Your experience counters.
    Experience,

    /// The total number of rad counters these players have.
    RadCounters(W3cAWho),
    /// How many opponents you have (still in the game).
    OpponentCount,
    /// How many opponents control one or more of these.
    OpponentsControlling(W3cAWhat),
    /// How many opponents control more of these than you do.
    OpponentsControllingMore(W3cAWhat),
    /// How many opponents control fewer of these than you do.
    OpponentsControllingFewer(W3cAWhat),
    /// How many opponents have at least this many cards in hand.
    OpponentsWithHandAtLeast(u8),
    /// How many opponents you attacked this turn: a creature was declared attacking that player
    /// (not only a planeswalker, and not a creature put onto the battlefield attacking).
    OpponentsAttacked,

    /// Creatures attacking these players now (not their planeswalkers).
    AttackersOf(W3cAWho),
    /// Spells they've cast this turn, this one included.
    SpellsCast(W3cAWho),
    /// Instant and sorcery spells you've cast this turn other than this one (a copy wasn't cast).
    OtherInstantsSorceriesCast,

    /// Their life total now (it can be negative).
    LifeTotal(W3cAWho),
    /// Life gained this turn, all together.
    LifeGained(W3cAWho),
    /// Life lost this turn, all together (damage included; life gained doesn't make up for it).
    LifeLost(W3cAWho),
    /// Cards drawn this turn.
    Drawn(W3cAWho),
    /// Creatures that died this turn, by who controlled them as they died; `true`: nontoken only.
    CreaturesDied(W3cAWho, bool),
    /// Nontoken creatures put into **their** graveyards from the battlefield this turn (by owner).
    CreaturesPutIntoGraveyard(W3cAWho),
    /// Times they've cast a commander of theirs from the command zone this game.
    CommanderCasts(W3cAWho),

    /// The source of the ability or spell; last-known information once it's gone.
    Source(W3cAStat),
    /// The target in slot `n` (0 if it's illegal); last-known information once this resolution has
    /// moved it.
    Slot(u8, W3cAStat),
    /// The trigger's or cost's object (the creature that died, the spell that was cast, the
    /// permanent sacrificed or card discarded for the cost); last-known information once it isn't on
    /// the battlefield.
    Extra(W3cAStat),
    /// The object the effect is being applied to right now ("**its** power"), or the one a static
    /// ability applies to ("for each +1/+1 counter **on it**").
    It(W3cAStat),
    /// Permanents attached to the source now, anyone's.
    AttachedToSource(W3cAWhat),
    /// Permanents attached to the object the static ability applies to, anyone's.
    AttachedToIt(W3cAWhat),

    /// Objects this resolution destroyed, exiled or milled so far, by who controlled them (cards: by
    /// owner). `W3cAWhat` here reads only card types, subtypes, token and nontoken.
    ThisWay(W3cAWho, W3cAWhat),
    /// The damage this resolution's [`W3cADo::Damage`] and `DamageBy` really dealt so far.
    DamageDealtThisWay,
    /// The total of one of their numbers.
    ThisWayTotal(W3cAStat, W3cAWho),
    /// Push 5 core, lane std1: converge (game/w5c_std1.rs).
    W5cStd1(crate::game::w5c_std1::W5cStd1Count),
    /// Push 5 core, lane meta5: domain, history counts, 2^X, "for every N" (game/w5c_meta5.rs).
    W5cMeta5(crate::game::w5c_meta5::W5cMeta5Count),
    /// Push 5 core, lane post1: your speed (game/w5c_post1.rs).
    W5cPost1(crate::game::w5c_post1::W5cPost1Count),
    /// Push 5 core, lane mod2: domain, lands that could produce {C} (game/w5c_mod2.rs).
    W5cMod2(crate::game::w5c_mod2::W5cMod2Count),
    /// Push 5 core, lane cost1: creature types among your creatures, a capped count, a card left
    /// your graveyard this turn (game/w5c_cost1.rs).
    W5cCost1(crate::game::w5c_cost1::W5cCost1Count),
    /// Push 5 core, lane cnt1: federation, parley, hand and draw counts ... (game/w5c_cnt1.rs).
    W5cCnt1(crate::game::w5c_cnt1::W5cCnt1Count),
    /// Push 5 core, lane cnt2: hands, commanders, multicolored, shared types (game/w5c_cnt2.rs).
    W5cCnt2(crate::game::w5c_cnt2::W5cCnt2Count),
}

/// Which objects an effect is about. "Each" groups are fixed as the effect starts (CR 611.2c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cAOn {
    /// The source, if it's still the same object on the battlefield.
    Source,
    /// The target in slot `n`, if legal.
    Slot(u8),
    /// The trigger's object, if it's on the battlefield.
    Extra,
    /// The permanent the source is attached to.
    Host,
    /// Each of these permanents.
    Each(W3cAWho, W3cAWhat),
    /// Each of these permanents other than the target in slot `n` ("each other creature").
    EachBut(u8, W3cAWho, W3cAWhat),
    /// Each of these permanents whose number is less than the count ("with power less than
    /// [this]'s power").
    EachBelow(W3cAWho, W3cAWhat, W3cAStat, &'static W3cACount),
}

/// Where damage goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cATo {
    /// The target in slot `n`, player or permanent, if legal.
    Slot(u8),
    Players(W3cAWho),
    Objects(W3cAOn),
    /// Each of these players and each of these permanents they control; the count is that player's
    /// (`W3cAWho::Each`) for both.
    EachPlayerAndTheir(W3cAWho, W3cAWhat),
}

/// What [`W3cAEffect::Run`] does with its count, `n`. With `n` 0 or less nothing happens (except
/// `TokenXx`, which makes a 0/0, and `ReturnToHandAtMost`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cADo {
    /// The source deals `n` damage.
    Damage(W3cATo),
    /// This permanent (not the source of the ability) deals `n` damage; nothing if it's gone.
    DamageBy(W3cAOn, W3cATo),
    Draw(W3cAWho),
    GainLife(W3cAWho),
    LoseLife(W3cAWho),
    /// They mill `n` cards (seen by `ThisWay`).
    Mill(W3cAWho),
    /// They discard `n` cards, one player only: the player chooses.
    Discard(W3cAWho),
    /// They create `n` of this token.
    Tokens {
        who: W3cAWho,
        def: usize,
    },
    /// You create `n` of this token tapped. (Not "tapped and attacking": with three or more players
    /// you'd choose whom each one attacks, CR 508.4.)
    TokensTapped {
        def: usize,
    },
    /// You create one of this token as an `n`/`n`.
    TokenXx {
        def: usize,
    },
    /// `n` +1/+1 counters on each.
    Counters(W3cAOn),
    /// `n` -1/-1 counters on each.
    MinusCounters(W3cAOn),
    /// `power`*`n`/`toughness`*`n` until end of turn, fixed on resolution (CR 608.2h).
    Pump {
        on: W3cAOn,
        power: i32,
        toughness: i32,
    },
    /// You get `n` {E}.
    Energy,
    Scry,
    /// You proliferate `n` times.
    Proliferate,
    /// Return each of these permanents whose number is at most `n` to its owner's hand.
    ReturnToHandAtMost(W3cAStat, W3cAWho, W3cAWhat),
}

/// Which mana [`W3cAEffect::Mana`] adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cAMana {
    /// This color (WUBRG index).
    Color(u8),
    Colorless,
    /// Choose a color, asked as it resolves: all of it that color.
    OneColor,
}

impl W3cACount {
    /// This as a [`Scale`]. Shared like [`W3cAEffect::effect`]'s payload: held by value it would make
    /// every `Static`, and the stack frames of the layer code, several times larger.
    pub fn scale(self) -> Scale {
        static ALL: std::sync::Mutex<Vec<&'static W3cACount>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&c) = all.iter().find(|c| ***c == self) {
            return Scale::W3cA(c);
        }
        let c: &'static W3cACount = Box::leak(Box::new(self));
        all.push(c);
        Scale::W3cA(c)
    }
}

/// Lane A's effects ([`Effect::LaneW3cA`]). Every count is taken as the effect runs.
// Each different one is kept once behind a reference (`W3cAEffect::effect`), so its size doesn't matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cAEffect {
    /// Count, then do it. A count that depends on the player or object it's applied to
    /// (`W3cAWho::Each`, `W3cACount::It`) is taken for each of them before anything happens.
    Run(W3cACount, W3cADo),
    /// Add that much mana. An ability with it is a mana ability.
    Mana(W3cACount, W3cAMana),
    /// Count and remember it for `W3cACount::Kept` in the rest of this resolution.
    Keep(W3cACount),
    /// Destroy these (seen by `ThisWay` if they really were destroyed).
    Destroy(W3cAOn),
    /// Exile these permanents (seen by `ThisWay`).
    Exile(W3cAOn),
    /// Exile these cards from graveyards (seen by `ThisWay`).
    ExileCards(W3cAWho, W3cAWhat),
    /// They gain these keywords until end of turn.
    Grant(W3cAOn, Keywords),
}

impl W3cAEffect {
    /// This as an [`Effect`]. The payload is shared (each different one is kept once, for good), so
    /// `Effect` stays small and `Copy`.
    pub fn effect(self) -> Effect {
        static ALL: std::sync::Mutex<Vec<&'static W3cAEffect>> = std::sync::Mutex::new(Vec::new());
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&e) = all.iter().find(|e| ***e == self) {
            return Effect::LaneW3cA(e);
        }
        let e: &'static W3cAEffect = Box::leak(Box::new(self));
        all.push(e);
        Effect::LaneW3cA(e)
    }
}

/// Lane A's pieces of a [`CardDef`] (`CardDef::subsystems`'s `w3c_a`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cAExt {
    /// Characteristic-defining power and toughness (CR 604.3): what each `*` is, added to the
    /// printed number ("1+*": printed 1). It works in every zone, in layer 7a: an effect that sets
    /// base power and toughness wins, and it's gone while the object has lost its abilities.
    pub cda: Option<(Option<W3cACount>, Option<W3cACount>)>,
    /// "This creature enters with a +1/+1 counter on it for each ...": counted as it enters.
    pub enters_counters: Option<W3cACount>,
    /// "Other [these] you control enter with an additional +1/+1 counter for each ...": counted as
    /// each one enters.
    pub others_enter_counters: Option<(W3cAWhat, W3cACount)>,
    /// The card uses `W3cACount::CreaturesDied` or `CreaturesPutIntoGraveyard`: deaths are remembered
    /// in games with such a card, and only there.
    pub counts_deaths: bool,
}

/// An object this resolution destroyed, exiled or milled, as it was just before.
#[derive(Clone, Copy, Debug)]
pub struct W3cAMoved {
    pub id: ObjId,
    pub controller: PlayerId,
    pub types: Types,
    pub token: bool,
    pub power: i32,
    pub toughness: i32,
    pub mana_value: i32,
}

/// Lane A's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cAState {
    /// `W3cAEffect::Keep`'s number. Meaningful only within one resolution.
    pub kept: i32,
    /// Some object has been a card with an `enters_counters` or `others_enter_counters` (never
    /// cleared; `Game::note_def_gates`).
    pub enters: bool,
    /// Some object has been a card with `counts_deaths`.
    pub deaths: bool,
    /// The damage this resolution dealt so far.
    pub dealt: i32,
    /// What this resolution moved so far.
    pub moved: Vec<W3cAMoved>,
    /// Which resolution `kept` and `moved` belong to (`Game::resolutions_this_turn`, turn).
    pub resolution: (u32, u32),
    /// Creatures that died this turn: (turn, their controller as they died, whether a token, owner).
    pub died: Vec<(u32, PlayerId, bool, PlayerId)>,
}

/// How many kinds of keyword counters.
fn w3ca_keyword_count(k: Keywords) -> i32 {
    Keywords::ALL.iter().filter(|e| k.has(e.0)).count() as i32
}

/// What a count is relative to.
#[derive(Clone, Copy)]
struct At<'a> {
    you: PlayerId,
    source: ObjId,
    item: Option<(&'a StackItem, &'a [bool])>,
    each: Option<PlayerId>,
    it: Option<ObjId>,
    /// In a static ability or `cda`: only reads that can't depend on other statics.
    continuous: bool,
}

impl Game {
    fn w3ca_at<'a>(item: &'a StackItem, legal: &'a [bool]) -> At<'a> {
        At {
            you: item.controller,
            source: item.source,
            item: Some((item, legal)),
            each: None,
            it: None,
            continuous: false,
        }
    }

    fn w3ca_players(&self, who: W3cAWho, at: &At) -> Vec<PlayerId> {
        match who {
            W3cAWho::You => vec![at.you],
            W3cAWho::Opponents => self.opponents(at.you).collect(),
            W3cAWho::Everyone => std::iter::once(at.you).chain(self.opponents(at.you)).collect(),
            W3cAWho::Each => at.each.into_iter().collect(),
            W3cAWho::DefendingIt => {
                let combat = self.combat.as_ref();
                at.it
                    .filter(|x| combat.is_some_and(|c| c.attackers.contains(x)))
                    .map(|x| self.defending_player(x))
                    .into_iter()
                    .collect()
            }
            W3cAWho::Active => {
                if self.no_active_player() {
                    Vec::new()
                } else {
                    vec![self.active]
                }
            }
            W3cAWho::Slot(n) => {
                let Some((item, legal)) = at.item else {
                    return Vec::new();
                };
                if !legal.get(n as usize).copied().unwrap_or(false) {
                    return Vec::new();
                }
                match item.targets.get(n as usize) {
                    Some(&Chosen::Player(q)) => vec![q],
                    Some(&Chosen::Object(id, _)) => vec![self
                        .w3ca
                        .moved
                        .iter()
                        .find(|m| m.id == id)
                        .map_or(self.obj(id).controller, |m| m.controller)],
                    None => Vec::new(),
                }
            }
            W3cAWho::About => {
                if let Some(q) = at.item.and_then(|(i, _)| i.about) {
                    return vec![q];
                }
                let attacking = self
                    .combat
                    .as_ref()
                    .is_some_and(|c| c.attackers.contains(&at.source));
                if attacking {
                    vec![self.defending_player(at.source)]
                } else if self.n_players() == 2 {
                    self.opponents(at.you).collect()
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// Whether the permanent or card `id` is one of `what`.
    fn w3ca_is(&self, id: ObjId, what: &W3cAWhat, at: &At) -> bool {
        let t = self.types_of(id);
        let o = self.obj(id);
        let typed = what.land
            || what.creature
            || what.artifact
            || what.enchantment
            || what.planeswalker
            || what.instant
            || what.sorcery
            || what.battle;
        let type_ok = !typed
            || (what.land && t.land)
            || (what.creature && t.creature)
            || (what.artifact && t.artifact)
            || (what.enchantment && t.enchantment)
            || (what.planeswalker && t.planeswalker)
            || (what.instant && t.instant)
            || (what.sorcery && t.sorcery)
            || (what.battle && t.battle);
        type_ok
            && !(what.other && id == at.source)
            && !(what.noncreature && t.creature)
            && !(what.nonland && t.land)
            && !(what.nonbasic && t.basic)
            && (!what.legendary || t.legendary)
            && (!what.basic || t.basic)
            && !(what.nonartifact && t.artifact)
            && (!what.artifact_creature || (t.artifact && t.creature))
            && (!what.equipped || self.lpf_equipped(id))
            && what.named.is_none_or(|n| self.def_of(id).name == n)
            && (!what.snow || t.snow) // push 5 core, lane small3
            && !(what.nonsnow && t.snow)
            && (!what.token || self.is_token(id))
            && !(what.nontoken && self.is_token(id))
            && (!what.tapped || o.tapped)
            && !(what.plus_counter && o.counters <= 0)
            && !(what.entered_this_turn && o.entered_turn != self.turn)
            && !(what.not_owned && o.owner == o.controller)
            && (!what.attacking || self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id)))
            && (what.subtypes.is_empty() || what.subtypes.iter().any(|s| self.w3ca_subtype(id, s, at)))
            && !what.not_subtypes.iter().any(|s| self.w3ca_subtype(id, s, at))
            && !(what.historic && !(t.artifact || t.legendary || self.w3ca_subtype(id, "Saga", at)))
            && what.color.is_none_or(|c| self.colors_of(id)[c as usize])
            && what.keywords.is_none_or(|k| {
                if at.continuous {
                    self.modifiers(id)
                        .fold(self.def_of(id).keywords, |k, m| k.with(m.keywords))
                        .has(k)
                } else {
                    self.keywords(id).has(k)
                }
            })
            && what
                .max_power
                .is_none_or(|n| self.w3ca_now(id, W3cAStat::Power, at) <= n)
            && what
                .min_power
                .is_none_or(|n| self.w3ca_now(id, W3cAStat::Power, at) >= n)
            && (!what.modified || self.lph_is_modified(id))
    }

    fn w3ca_subtype(&self, id: ObjId, s: &str, at: &At) -> bool {
        if at.continuous {
            self.has_base_subtype(id, s)
        } else {
            self.has_subtype(id, s)
        }
    }

    /// The mana value of `id`, the X of a spell on the stack included (CR 202.3e).
    fn w3ca_mana_value(&self, id: ObjId) -> i32 {
        if self.obj(id).eternalized {
            return 0; // no mana cost
        }
        let cost = self.def_of(id).cost;
        let x = self
            .items
            .iter()
            .chain(self.resolving.as_ref().map(|r| &r.item))
            .find(|i| matches!(i.kind, StackKind::Spell | StackKind::SpellCopy) && i.source == id)
            .map_or(0, |i| i.x);
        (cost.mana_value() + cost.x as u32 * x as u32) as i32
    }

    /// One of the numbers of `id` as it is now, wherever it is.
    fn w3ca_now(&self, id: ObjId, stat: W3cAStat, at: &At) -> i32 {
        let o = self.obj(id);
        let whole = o.zone == Zone::Battlefield && !at.continuous;
        match stat {
            W3cAStat::Power if whole => self.power(id),
            W3cAStat::Power => self.base_pt(id).0,
            W3cAStat::Toughness if whole => self.toughness(id),
            W3cAStat::Toughness => self.base_pt(id).1,
            W3cAStat::ManaValue => self.w3ca_mana_value(id),
            W3cAStat::Colors => self.colors_of(id).iter().filter(|&&c| c).count() as i32,
            W3cAStat::ColorsIfMulticolored => {
                match self.colors_of(id).iter().filter(|&&c| c).count() as i32 {
                    0 | 1 => 0,
                    n => n,
                }
            }
            W3cAStat::PlusCounters => o.counters.max(0),
            W3cAStat::MinusCounters => (-o.counters).max(0),
            W3cAStat::AnyCounters => {
                self.counter_total(id)
                    + o.incubation.max(0)
                    + o.soul.max(0)
                    + o.fellowship.max(0)
                    + o.bait.max(0)
                    + o.quest.max(0)
                    + o.slime.max(0)
                    + i32::from(o.time_counters)
                    + i32::from(o.shield_counters)
                    + i32::from(o.lore)
                    + i32::from(o.finality)
                    + i32::from(o.decayed)
                    + w3ca_keyword_count(o.keyword_counters)
            }
            W3cAStat::KindCounters => o.kind_counters.max(0),
            W3cAStat::QuestCounters => o.quest.max(0),
            W3cAStat::TimeCounters => i32::from(o.time_counters),
            W3cAStat::LoreCounters => i32::from(o.lore),
            W3cAStat::LoyaltyCounters => o.loyalty.max(0),
        }
    }

    /// One of the numbers of `id` as it last existed on the battlefield.
    fn w3ca_last(&self, id: ObjId, stat: W3cAStat, at: &At) -> i32 {
        let o = self.obj(id);
        match stat {
            W3cAStat::Power => o.last_power,
            W3cAStat::Toughness => o.last_toughness,
            W3cAStat::PlusCounters => o.last_counters.0.max(0),
            W3cAStat::MinusCounters => (-o.last_counters.0).max(0),
            W3cAStat::AnyCounters => {
                o.last_counters.0.abs()
                    + o.last_counters.1.max(0)
                    + w3ca_keyword_count(o.last_counters.2)
                    + o.last_soul.max(0)
                    + o.last_revival.max(0)
                    + o.last_slime.max(0)
                    + o.kind_counters.max(0)
            }
            // `move_to` leaves these alone, so they're as they last were.
            W3cAStat::KindCounters
            | W3cAStat::LoyaltyCounters
            | W3cAStat::ManaValue
            | W3cAStat::Colors
            | W3cAStat::ColorsIfMulticolored
            // Cleared as it leaves: no card reads them afterwards, so none is stored.
            | W3cAStat::QuestCounters
            | W3cAStat::TimeCounters
            | W3cAStat::LoreCounters => self.w3ca_now(id, stat, at),
        }
    }

    /// `w3ca_now` while `current`, else `w3ca_last`.
    fn w3ca_stat(&self, id: ObjId, current: bool, stat: W3cAStat, at: &At) -> i32 {
        if current {
            self.w3ca_now(id, stat, at)
        } else {
            self.w3ca_last(id, stat, at)
        }
    }

    fn w3ca_permanents(&self, who: W3cAWho, what: &W3cAWhat, at: &At) -> Vec<ObjId> {
        self.w3ca_players(who, at)
            .into_iter()
            .flat_map(|q| self.permanents(q).collect::<Vec<_>>())
            .filter(|&x| self.w3ca_is(x, what, at))
            .collect()
    }

    fn w3ca_cards(&self, who: W3cAWho, what: &W3cAWhat, at: &At) -> Vec<ObjId> {
        self.w3ca_players(who, at)
            .into_iter()
            .flat_map(|q| self.players[q].graveyard.iter().copied())
            .filter(|&c| !self.is_token(c) && self.w3ca_is(c, what, at))
            .collect()
    }

    fn w3ca_attached_to(&self, x: ObjId, what: &W3cAWhat, at: &At) -> i32 {
        let zcc = self.obj(x).zcc;
        self.battlefield
            .iter()
            .filter(|&&a| self.obj(a).attached_to == Some((x, zcc)) && self.w3ca_is(a, what, at))
            .count() as i32
    }

    /// The number of creatures in `p`'s party (CR 700.8): the most of Cleric, Rogue, Warrior and
    /// Wizard that different creatures `p` controls can fill.
    fn w3ca_party(&self, p: PlayerId, at: &At) -> i32 {
        let mut reach = [false; 16];
        reach[0] = true;
        for c in self.creatures(p) {
            let roles: Vec<usize> = ["Cleric", "Rogue", "Warrior", "Wizard"]
                .iter()
                .enumerate()
                .filter(|(_, s)| self.w3ca_subtype(c, s, at))
                .map(|(i, _)| i)
                .collect();
            for set in (0..16usize).rev().filter(|&s| reach[s]).collect::<Vec<_>>() {
                for &r in &roles {
                    reach[set | 1 << r] = true;
                }
            }
        }
        (0..16usize)
            .filter(|&s| reach[s])
            .map(|s| s.count_ones() as i32)
            .max()
            .unwrap_or(0)
    }

    fn w3ca_moved_is(&self, m: &W3cAMoved, what: &W3cAWhat) -> bool {
        let t = m.types;
        let typed = what.land
            || what.creature
            || what.artifact
            || what.enchantment
            || what.planeswalker
            || what.instant
            || what.sorcery
            || what.battle;
        (!typed
            || (what.land && t.land)
            || (what.creature && t.creature)
            || (what.artifact && t.artifact)
            || (what.enchantment && t.enchantment)
            || (what.planeswalker && t.planeswalker)
            || (what.instant && t.instant)
            || (what.sorcery && t.sorcery)
            || (what.battle && t.battle))
            && !(what.noncreature && t.creature)
            && !(what.nonland && t.land)
            && (!what.token || m.token)
            && !(what.nontoken && m.token)
            && (what.subtypes.is_empty() || what.subtypes.iter().any(|s| self.has_subtype(m.id, s)))
    }

    /// The count, not yet clamped at 0.
    fn w3ca_count(&self, c: W3cACount, at: &At) -> i32 {
        let sum = |v: Vec<ObjId>, stat| -> i32 {
            v.into_iter()
                .map(|x| self.w3ca_now(x, stat, at))
                .fold(0i32, |a, b| a.saturating_add(b))
        };
        let greatest = |v: Vec<ObjId>, stat| -> i32 {
            v.into_iter()
                .map(|x| self.w3ca_now(x, stat, at))
                .max()
                .unwrap_or(0)
        };
        match c {
            W3cACount::Fixed(n) => n,
            W3cACount::Sum(cs) => cs
                .iter()
                .map(|&c| self.w3ca_count(c, at).max(0))
                .fold(0i32, |a, b| a.saturating_add(b)),
            W3cACount::Max(cs) => cs.iter().map(|&c| self.w3ca_count(c, at)).max().unwrap_or(0),
            W3cACount::Times(n, c) => self.w3ca_count(*c, at).saturating_mul(n),
            W3cACount::HalfUp(c) => {
                let n = self.w3ca_count(*c, at).max(0);
                n / 2 + n % 2
            }
            W3cACount::HalfDown(c) => self.w3ca_count(*c, at).max(0) / 2,
            W3cACount::Minus(a, b) => self.w3ca_count(*a, at).saturating_sub(self.w3ca_count(*b, at)),
            W3cACount::Domain => i32::from(self.lppa_domain(at.you)),
            W3cACount::X => at
                .item
                .map_or(i32::from(self.obj(at.source).x), |(i, _)| i32::from(i.x)),
            W3cACount::Amount => at.item.map_or(0, |(i, _)| i.amount),
            W3cACount::Kept => self.w3ca.kept,
            W3cACount::Permanents(who, what) => self.w3ca_permanents(who, &what, at).len() as i32,
            W3cACount::Greatest(stat, who, what) => greatest(self.w3ca_permanents(who, &what, at), stat),
            W3cACount::Total(stat, who, what) => sum(self.w3ca_permanents(who, &what, at), stat),
            W3cACount::Distinct(stat, who, what) => {
                let mut v: Vec<i32> = self
                    .w3ca_permanents(who, &what, at)
                    .into_iter()
                    .map(|x| self.w3ca_now(x, stat, at))
                    .collect();
                v.sort_unstable();
                v.dedup();
                v.len() as i32
            }
            W3cACount::DistinctNames(who, what) => {
                let found = self.w3ca_permanents(who, &what, at);
                let mut v: Vec<&str> = found
                    .iter()
                    .map(|&x| self.name_of(x))
                    .filter(|n| !n.is_empty()) // a face-down permanent has no name (CR 708.2a)
                    .collect();
                v.sort_unstable();
                v.dedup();
                v.len() as i32
            }
            W3cACount::ColorsAmong(who, what) => {
                let found = self.w3ca_permanents(who, &what, at);
                (0..5)
                    .filter(|&c| found.iter().any(|&x| self.colors_of(x)[c]))
                    .count() as i32
            }
            W3cACount::Cards(who, what) => self.w3ca_cards(who, &what, at).len() as i32,
            W3cACount::ExiledCards(who, what) => {
                let players = self.w3ca_players(who, at);
                self.objects
                    .iter()
                    .filter(|o| o.zone == Zone::Exile && players.contains(&o.owner))
                    .filter(|o| !self.is_token(o.id) && self.w3ca_is(o.id, &what, at))
                    .count() as i32
            }
            W3cACount::GreatestCard(stat, who, what) => greatest(self.w3ca_cards(who, &what, at), stat),
            W3cACount::TotalCards(stat, who, what) => sum(self.w3ca_cards(who, &what, at), stat),
            W3cACount::CardTypesInGraveyards(who) => {
                let types: Vec<Types> = self
                    .w3ca_cards(who, &W3cAWhat::ANY, at)
                    .into_iter()
                    .map(|x| self.types_of(x))
                    .collect();
                let has: [fn(&Types) -> bool; 8] = [
                    |t| t.land,
                    |t| t.creature,
                    |t| t.artifact,
                    |t| t.enchantment,
                    |t| t.instant,
                    |t| t.sorcery,
                    |t| t.planeswalker,
                    |t| t.battle,
                ];
                has.iter().filter(|f| types.iter().any(f)).count() as i32
            }
            W3cACount::Hand(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.players[q].hand.len() as i32)
                .sum(),
            W3cACount::Devotion(colors) => self.devotion(at.you, colors) as i32,
            W3cACount::Party => self.w3ca_party(at.you, at),
            W3cACount::Experience => self.grpd.experience[at.you].min(i32::MAX as u32) as i32,
            W3cACount::RadCounters(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.t8.rad[q].0)
                .sum(),
            W3cACount::OpponentCount => self.opponents(at.you).count() as i32,
            W3cACount::OpponentsControlling(what) => self
                .opponents(at.you)
                .filter(|&q| self.permanents(q).any(|x| self.w3ca_is(x, &what, at)))
                .count() as i32,
            W3cACount::OpponentsControllingMore(what) => {
                let n = |q: PlayerId| self.permanents(q).filter(|&x| self.w3ca_is(x, &what, at)).count();
                let yours = n(at.you);
                self.opponents(at.you).filter(|&q| n(q) > yours).count() as i32
            }
            W3cACount::OpponentsControllingFewer(what) => {
                let n = |q: PlayerId| self.permanents(q).filter(|&x| self.w3ca_is(x, &what, at)).count();
                let yours = n(at.you);
                self.opponents(at.you).filter(|&q| n(q) < yours).count() as i32
            }
            W3cACount::LifeTotal(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.players[q].life)
                .sum(),
            W3cACount::OpponentsWithHandAtLeast(n) => self
                .opponents(at.you)
                .filter(|&q| self.players[q].hand.len() >= n as usize)
                .count() as i32,
            W3cACount::OpponentsAttacked => {
                if self.n_players() == 2 {
                    i32::from(self.lpu.attacked_player_turn[at.you] == self.turn && self.turn > 0)
                } else {
                    self.lpu
                        .attacked_whom
                        .iter()
                        .filter(|e| e.0 == at.you && e.1 != at.you && e.2 == self.turn)
                        .count() as i32
                }
            }
            W3cACount::AttackersOf(who) => {
                let players = self.w3ca_players(who, at);
                self.combat.as_ref().map_or(0, |c| {
                    let direct = |x: &&ObjId| !c.at_planeswalker.iter().any(|e| e.0 == **x);
                    c.attackers
                        .iter()
                        .filter(direct)
                        .filter(|&&x| players.contains(&self.defending_player(x)))
                        .count() as i32
                })
            }
            W3cACount::SpellsCast(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.spells_cast[q] as i32)
                .sum(),
            W3cACount::OtherInstantsSorceriesCast => {
                let this = at.item.is_some_and(|(i, _)| i.kind == StackKind::Spell);
                self.instants_sorceries_cast[at.you] as i32 - i32::from(this)
            }
            W3cACount::LifeGained(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.life_gained_this_turn[q].max(0))
                .sum(),
            W3cACount::LifeLost(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.life_lost_now(q).max(0))
                .sum(),
            W3cACount::Drawn(who) => self
                .w3ca_players(who, at)
                .into_iter()
                .map(|q| self.cards_drawn_this_turn_by(q) as i32)
                .sum(),
            W3cACount::CreaturesDied(who, nontoken) => {
                let players = self.w3ca_players(who, at);
                self.w3ca
                    .died
                    .iter()
                    .filter(|d| d.0 == self.turn && players.contains(&d.1) && !(nontoken && d.2))
                    .count() as i32
            }
            W3cACount::CreaturesPutIntoGraveyard(who) => {
                let players = self.w3ca_players(who, at);
                let mine =
                    |d: &&(u32, PlayerId, bool, PlayerId)| d.0 == self.turn && !d.2 && players.contains(&d.3);
                self.w3ca.died.iter().filter(mine).count() as i32
            }
            W3cACount::CommanderCasts(who) => {
                let players = self.w3ca_players(who, at);
                self.objects
                    .iter()
                    .filter(|o| players.contains(&o.owner) && self.is_commander(o.id))
                    .map(|o| i32::from(o.command_zone_casts))
                    .sum()
            }
            W3cACount::Source(stat) => {
                let o = self.obj(at.source);
                let current = match at.item {
                    Some((item, _)) if self.w3ca_looks_back(item) => false,
                    Some((item, _)) => {
                        // A spell is its own source, on the stack.
                        matches!(item.kind, StackKind::Spell | StackKind::SpellCopy)
                            || (o.zone == Zone::Battlefield && item.source_zcc.is_none_or(|z| z == o.zcc))
                    }
                    None => true,
                };
                self.w3ca_stat(at.source, current, stat, at)
            }
            W3cACount::Slot(n, stat) => {
                let Some((item, legal)) = at.item else { return 0 };
                if !legal.get(n as usize).copied().unwrap_or(false) {
                    return 0;
                }
                match item.targets.get(n as usize) {
                    Some(&Chosen::Object(id, z)) => self.w3ca_stat(id, self.obj(id).zcc == z, stat, at),
                    Some(Chosen::Player(_)) | None => 0,
                }
            }
            W3cACount::Extra(stat) => at.item.and_then(|(i, _)| i.extra).map_or(0, |id| {
                let current = matches!(self.obj(id).zone, Zone::Battlefield | Zone::Stack);
                self.w3ca_stat(id, current, stat, at)
            }),
            W3cACount::It(stat) => at.it.map_or(0, |id| self.w3ca_now(id, stat, at)),
            W3cACount::AttachedToSource(what) => self.w3ca_attached_to(at.source, &what, at),
            W3cACount::AttachedToIt(what) => at.it.map_or(0, |x| self.w3ca_attached_to(x, &what, at)),
            W3cACount::ThisWay(who, what) => {
                let players = self.w3ca_players(who, at);
                self.w3ca
                    .moved
                    .iter()
                    .filter(|m| players.contains(&m.controller) && self.w3ca_moved_is(m, &what))
                    .count() as i32
            }
            W3cACount::DamageDealtThisWay => self.w3ca.dealt,
            W3cACount::W5cStd1(k) => self.w5cstd1_count(k, at.source, at.item.map(|(i, _)| i)),
            W3cACount::W5cMeta5(k) => {
                use crate::game::w5c_meta5::W5cMeta5Count as K;
                match k {
                    K::PowerOfTwo(c) => {
                        let n = self.w3ca_count(*c, at).max(0);
                        1i32 << n.min(30)
                    }
                    K::PerEvery(n, c) => self.w3ca_count(*c, at).max(0) / n.max(1),
                    K::Zero(c) => i32::from(self.w3ca_count(*c, at) <= 0),
                    K::Domain(who)
                    | K::Sacrificed(who)
                    | K::CreaturesLeft(who)
                    | K::Milled(who)
                    | K::LostLife(who)
                    | K::DiscardedThisWay { who, .. } => self
                        .w3ca_players(who, at)
                        .into_iter()
                        .map(|q| self.w5cm5_count_for(k, q))
                        .sum(),
                }
            }
            W3cACount::W5cPost1(k) => self.w5cp1_count(k, at.you), // game/w5c_post1.rs
            W3cACount::W5cMod2(k) => self.w5cmod2_count(k, at.you, at.source), // game/w5c_mod2.rs
            W3cACount::W5cCost1(k) => self.w5ccost1_count(k, at.you, at.source), // game/w5c_cost1.rs
            W3cACount::W5cCnt1(k) => {
                let (item, legal) = at.item.unzip();
                self.w5ccnt1_count(k, at.you, at.source, item, legal) // game/w5c_cnt1.rs
            }
            W3cACount::W5cCnt2(k) => self.w5ccnt2_count(k, at.you, at.item.map(|(i, _)| i)), // game/w5c_cnt2.rs
            W3cACount::ThisWayTotal(stat, who) => {
                let players = self.w3ca_players(who, at);
                self.w3ca
                    .moved
                    .iter()
                    .filter(|m| players.contains(&m.controller))
                    .map(|m| match stat {
                        W3cAStat::Power => m.power,
                        W3cAStat::Toughness => m.toughness,
                        W3cAStat::ManaValue => m.mana_value,
                        _ => self.w3ca_last(m.id, stat, at),
                    })
                    .sum()
            }
        }
    }

    /// Whether `item` triggered on its source leaving the battlefield ("when this creature dies").
    fn w3ca_looks_back(&self, item: &StackItem) -> bool {
        let StackKind::Trigger(n) = item.kind else {
            return false;
        };
        let when = self.def_of(item.source).triggers.get(n).map(|t| t.when);
        matches!(when, Some(When::Dies | When::LeavesBattlefield))
    }

    /// The objects `on` names now.
    fn w3ca_on(&self, on: W3cAOn, at: &At) -> Vec<ObjId> {
        let here = |id: ObjId| self.obj(id).zone == Zone::Battlefield;
        let Some((item, legal)) = at.item else {
            return Vec::new();
        };
        match on {
            W3cAOn::Source => {
                let same = item.source_zcc.is_none_or(|z| z == self.obj(at.source).zcc);
                Some(at.source).filter(|&x| here(x) && same).into_iter().collect()
            }
            W3cAOn::Slot(n) => match item.targets.get(n as usize) {
                Some(&Chosen::Object(id, z))
                    if legal.get(n as usize).copied().unwrap_or(false)
                        && self.obj(id).zcc == z
                        && here(id) =>
                {
                    vec![id]
                }
                _ => Vec::new(),
            },
            W3cAOn::Extra => item.extra.filter(|&x| here(x)).into_iter().collect(),
            W3cAOn::Host => self
                .obj(at.source)
                .attached_to
                .filter(|&(x, z)| self.obj(x).zcc == z && here(x))
                .map(|(x, _)| x)
                .into_iter()
                .collect(),
            W3cAOn::Each(who, what) => self.w3ca_permanents(who, &what, at),
            W3cAOn::EachBelow(who, what, stat, count) => {
                let n = self.w3ca_count(*count, at);
                let mut v = self.w3ca_permanents(who, &what, at);
                v.retain(|&x| self.w3ca_now(x, stat, at) < n);
                v
            }
            W3cAOn::EachBut(n, who, what) => {
                let but = match item.targets.get(n as usize) {
                    Some(&Chosen::Object(id, _)) => Some(id),
                    _ => None,
                };
                let mut v = self.w3ca_permanents(who, &what, at);
                v.retain(|&x| Some(x) != but);
                v
            }
        }
    }

    /// `kept` and `moved` belong to one resolution: cleared as another one first uses them.
    fn w3ca_fresh(&mut self) {
        let now = (self.resolutions_this_turn, self.turn);
        if self.w3ca.resolution != now {
            self.w3ca.resolution = now;
            self.w3ca.kept = 0;
            self.w3ca.dealt = 0;
            self.w3ca.moved.clear();
        }
    }

    fn w3ca_note(&self, id: ObjId, at: &At) -> W3cAMoved {
        W3cAMoved {
            id,
            controller: self.obj(id).controller,
            types: self.types_of(id),
            token: self.is_token(id),
            power: self.w3ca_now(id, W3cAStat::Power, at),
            toughness: self.w3ca_now(id, W3cAStat::Toughness, at),
            mana_value: self.w3ca_now(id, W3cAStat::ManaValue, at),
        }
    }

    pub(super) fn w3ca_effect(&mut self, item: &StackItem, legal: &[bool], e: &W3cAEffect) {
        self.w3ca_fresh();
        let at = Game::w3ca_at(item, legal);
        match *e {
            W3cAEffect::Keep(c) => self.w3ca.kept = self.w3ca_count(c, &at).max(0),
            W3cAEffect::Destroy(on) => {
                let hit = self.w3ca_on(on, &at);
                let notes: Vec<W3cAMoved> = hit.iter().map(|&x| self.w3ca_note(x, &at)).collect();
                for m in notes {
                    let zcc = self.obj(m.id).zcc;
                    if self.obj(m.id).zone != Zone::Battlefield {
                        continue; // an earlier one took it along
                    }
                    self.destroy(m.id);
                    if self.obj(m.id).zcc != zcc {
                        self.w3ca.moved.push(m);
                    }
                }
            }
            W3cAEffect::Exile(on) => {
                let hit = self.w3ca_on(on, &at);
                self.w3ca_exile(hit, &at);
            }
            W3cAEffect::ExileCards(who, what) => {
                let hit = self.w3ca_cards(who, &what, &at);
                self.w3ca_exile(hit, &at);
            }
            W3cAEffect::Grant(on, keywords) => {
                for x in self.w3ca_on(on, &at) {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: 0,
                        toughness: 0,
                        keywords,
                        dies: None,
                    });
                }
            }
            W3cAEffect::Mana(c, kind) => {
                let n = self.w3ca_count(c, &at).max(0) as usize;
                let m = match kind {
                    W3cAMana::Color(c) => ManaSource::of(&[crate::Color::ALL[c as usize]]),
                    W3cAMana::Colorless => ManaSource {
                        colorless: true,
                        ..ManaSource::default()
                    },
                    W3cAMana::OneColor => {
                        if n > 0 {
                            self.run_effect(item, legal, Effect::AddManaOneColor(n.min(255) as u8));
                        }
                        return;
                    }
                };
                let p = item.controller;
                self.players[p].pool.extend(std::iter::repeat_n(m, n));
            }
            W3cAEffect::Run(c, what) => self.w3ca_run(item, legal, c, what),
        }
    }

    fn w3ca_exile(&mut self, hit: Vec<ObjId>, at: &At) {
        let notes: Vec<W3cAMoved> = hit.iter().map(|&x| self.w3ca_note(x, at)).collect();
        for m in notes {
            let zcc = self.obj(m.id).zcc;
            self.move_to(m.id, Zone::Exile);
            if self.obj(m.id).zcc != zcc {
                self.w3ca.moved.push(m);
            }
        }
    }

    fn w3ca_run(&mut self, item: &StackItem, legal: &[bool], c: W3cACount, what: W3cADo) {
        let at = Game::w3ca_at(item, legal);
        let p = item.controller;
        let src = item.source;
        // Each count is taken before anything happens.
        let players = |g: &Game, who: W3cAWho| -> Vec<(PlayerId, i32)> {
            g.w3ca_players(who, &at)
                .into_iter()
                .map(|q| (q, g.w3ca_count(c, &At { each: Some(q), ..at })))
                .filter(|e| e.1 > 0)
                .collect()
        };
        let objects = |g: &Game, on: W3cAOn| -> Vec<(ObjId, i32)> {
            g.w3ca_on(on, &at)
                .into_iter()
                .map(|x| {
                    let of = At {
                        each: Some(g.obj(x).controller),
                        it: Some(x),
                        ..at
                    };
                    (x, g.w3ca_count(c, &of))
                })
                .filter(|e| e.1 > 0)
                .collect()
        };
        let n = |g: &Game| g.w3ca_count(c, &at).max(0);
        match what {
            W3cADo::Damage(to) | W3cADo::DamageBy(_, to) => {
                let by = match what {
                    W3cADo::DamageBy(on, _) => self.w3ca_on(on, &at),
                    _ => vec![src],
                };
                for s in by {
                    // "deals damage equal to its power": the damage's own source is "it" too.
                    let hits: Vec<(Target, i32)> = match to {
                        W3cATo::Slot(k) => {
                            let t = match item.targets.get(k as usize) {
                                _ if !legal.get(k as usize).copied().unwrap_or(false) => None,
                                Some(&Chosen::Player(q)) => Some(Target::Player(q)),
                                Some(&Chosen::Object(x, _)) => Some(Target::Object(x)),
                                None => None,
                            };
                            let each = match t {
                                Some(Target::Player(q)) => Some(q),
                                Some(Target::Object(x)) => Some(self.obj(x).controller),
                                None => None,
                            };
                            let of = At {
                                each,
                                it: Some(s),
                                ..at
                            };
                            let n = self.w3ca_count(c, &of);
                            t.into_iter().map(|t| (t, n)).collect()
                        }
                        W3cATo::Players(who) => players(self, who)
                            .into_iter()
                            .map(|(q, n)| (Target::Player(q), n))
                            .collect(),
                        W3cATo::EachPlayerAndTheir(who, which) => {
                            let mut hits: Vec<(Target, i32)> = players(self, who)
                                .into_iter()
                                .map(|(q, n)| (Target::Player(q), n))
                                .collect();
                            let theirs = objects(self, W3cAOn::Each(who, which));
                            hits.extend(theirs.into_iter().map(|(x, n)| (Target::Object(x), n)));
                            hits
                        }
                        W3cATo::Objects(on) => objects(self, on)
                            .into_iter()
                            .map(|(x, n)| (Target::Object(x), n))
                            .collect(),
                    };
                    for (t, n) in hits {
                        if n > 0 {
                            let before = self.events.len();
                            self.deal_damage(s, t, n);
                            let dealt = |e: &Event| match e {
                                Event::Damage { source, amount, .. } if *source == s => *amount,
                                _ => 0,
                            };
                            self.w3ca.dealt += self.events[before..].iter().map(dealt).sum::<i32>();
                        }
                    }
                }
            }
            W3cADo::Draw(who) => {
                let draws = players(self, who)
                    .into_iter()
                    .map(|(q, n)| (q, n as u32))
                    .collect();
                self.draws_with_dredge(draws, false);
            }
            W3cADo::GainLife(who) => {
                for (q, n) in players(self, who) {
                    self.gain_life(q, n);
                }
            }
            W3cADo::LoseLife(who) => {
                for (q, n) in players(self, who) {
                    self.lose_life(q, n);
                }
            }
            W3cADo::Mill(who) => {
                for (q, n) in players(self, who) {
                    for x in self.mill(q, n as usize) {
                        let m = W3cAMoved {
                            controller: q,
                            ..self.w3ca_note(x, &at)
                        };
                        self.w3ca.moved.push(m);
                    }
                }
            }
            W3cADo::Discard(who) => {
                if let Some(&(q, n)) = players(self, who).first() {
                    let discard = Effect::Discard {
                        who: Who::Seat(q as u8),
                        n: n.min(255) as u8,
                    };
                    self.run_effect(item, legal, discard);
                }
            }
            W3cADo::Tokens { who, def } => {
                for (q, n) in players(self, who) {
                    let make = Effect::CreateToken {
                        who: Who::Seat(q as u8),
                        def,
                        n: n.min(255) as u8,
                    };
                    self.run_effect(item, legal, make);
                    for _ in 255..n {
                        self.create_token(q, def);
                    }
                }
            }
            W3cADo::TokensTapped { def } => {
                let mut made = Vec::new();
                for _ in 0..n(self) {
                    self.create_token(p, def);
                    made.extend(self.last_created.iter().copied());
                }
                for &t in &made {
                    self.obj_mut(t).tapped = true;
                }
                self.last_created = made;
            }
            W3cADo::TokenXx { def } => {
                let n = n(self);
                self.create_token(p, def);
                for t in self.last_created.clone() {
                    self.obj_mut(t).copy_base_pt = Some((n, n));
                }
            }
            W3cADo::Counters(on) => {
                for (x, n) in objects(self, on) {
                    self.add_counters(x, n);
                }
            }
            W3cADo::MinusCounters(on) => {
                for (x, n) in objects(self, on) {
                    let n = self.minus_counters_for(x, n); // Vizier of Remedies
                    self.obj_mut(x).counters -= n;
                    self.counters_placed(p, n);
                }
            }
            W3cADo::Pump { on, power, toughness } => {
                for (x, n) in objects(self, on) {
                    let zcc = self.obj(x).zcc;
                    self.until_eot.push(Modifier {
                        obj: x,
                        zcc,
                        power: power.saturating_mul(n),
                        toughness: toughness.saturating_mul(n),
                        keywords: Keywords::NONE,
                        dies: None,
                    });
                }
            }
            W3cADo::Energy => {
                let n = n(self).min(255) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Energy(n));
                }
            }
            W3cADo::Scry => {
                let n = n(self).min(255) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Scry { n }); // scry 0 is no scry (CR 701.18b)
                }
            }
            W3cADo::Proliferate => {
                let n = n(self).min(255) as u8;
                if n > 0 {
                    self.ask_proliferate(p, n);
                }
            }
            W3cADo::ReturnToHandAtMost(stat, who, which) => {
                let n = n(self);
                let hit: Vec<ObjId> = self
                    .w3ca_permanents(who, &which, &at)
                    .into_iter()
                    .filter(|&x| self.w3ca_now(x, stat, &at) <= n)
                    .collect();
                for x in hit {
                    self.move_to(x, Zone::Hand);
                }
            }
        }
    }

    /// A count for a stack entry, taken now (game/w5c_std1.rs's effects); 0 or more.
    pub(super) fn w3ca_count_item(&self, c: W3cACount, item: &StackItem, legal: &[bool]) -> i32 {
        self.w3ca_count(c, &Game::w3ca_at(item, legal)).max(0)
    }

    /// A count for a stack entry, taken now (game/w5c_meta5.rs); 0 or more.
    pub(super) fn w3ca_count_w5cm5(&self, c: W3cACount, item: &StackItem, legal: &[bool]) -> i32 {
        self.w3ca_count(c, &Game::w3ca_at(item, legal)).max(0)
    }

    /// A count for an intervening "if" of `source`, controlled by `you` (game/w5c_meta5.rs).
    pub(super) fn w3ca_count_source(&self, c: W3cACount, you: PlayerId, source: ObjId) -> i32 {
        let at = At {
            you,
            source,
            item: None,
            each: None,
            it: None,
            continuous: false,
        };
        self.w3ca_count(c, &at).max(0)
    }

    /// The mana value of `id`, a spell's X included (game/w5c_meta5.rs).
    pub(super) fn w3ca_mv(&self, id: ObjId) -> i32 {
        self.w3ca_mana_value(id)
    }

    /// `Scale::W3cA`: the count for the static ability of `src` as it applies to `it`.
    pub(super) fn w3ca_scale(&self, c: &W3cACount, src: ObjId, it: ObjId) -> i32 {
        let at = At {
            you: self.obj(src).controller,
            source: src,
            item: None,
            each: Some(self.obj(it).controller),
            it: Some(it),
            continuous: true,
        };
        self.w3ca_count(*c, &at).max(0)
    }

    /// Push 5 core, lane small3: the count as it is now, for `you` with `source` (a condition
    /// checked on resolution or as a trigger fires; not in a static ability).
    pub(super) fn w3ca_count_now(&self, c: &W3cACount, you: PlayerId, source: ObjId) -> i32 {
        let at = At {
            you,
            source,
            item: None,
            each: Some(you),
            it: None,
            continuous: false,
        };
        self.w3ca_count(*c, &at).max(0)
    }

    /// Push 5 core, lane attack: the count for a stack entry, taken now (0 or more).
    pub(super) fn w3ca_count_for_w5ca(&self, c: W3cACount, item: &StackItem, legal: &[bool]) -> i32 {
        self.w3ca_count(c, &Game::w3ca_at(item, legal)).max(0)
    }

    /// Sets this lane's gates for card `def` and its back.
    pub(super) fn w3ca_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for e in std::iter::once(d)
            .chain(d.back.as_deref())
            .map(|d| &d.subsystems.w3c_a)
        {
            self.w3ca.enters |= e.enters_counters.is_some() || e.others_enter_counters.is_some();
            self.w3ca.deaths |= e.counts_deaths;
        }
    }

    /// `W3cAExt::cda` of `id`: its printed power and toughness with each `*` counted. `None` if it
    /// has none, or if a copy effect or its own stage sets them.
    pub(super) fn w3ca_cda(&self, id: ObjId) -> Option<(i32, i32)> {
        let d = self.def_of(id);
        let (p, t) = d.subsystems.w3c_a.cda?;
        let o = self.obj(id);
        if o.copy_base_pt.is_some() || d.stages[..o.stage as usize].iter().any(|s| s.base_pt.is_some()) {
            return None;
        }
        if self.lost_abilities(id) {
            return Some((d.power, d.toughness));
        }
        let n = |c: Option<W3cACount>| c.map_or(0, |c| self.w3ca_scale(&c, id, id));
        Some((d.power + n(p), d.toughness + n(t)))
    }

    /// The additional +1/+1 counters `id` enters with (`W3cAExt::enters_counters` and other
    /// permanents' `others_enter_counters`).
    pub(super) fn w3ca_enter_bonus(&self, id: ObjId, controller: PlayerId) -> i32 {
        if !self.w3ca.enters {
            return 0;
        }
        let at = |source| At {
            you: controller,
            source,
            item: None,
            each: Some(controller),
            it: Some(id),
            continuous: false,
        };
        let own = self
            .def_of(id)
            .subsystems
            .w3c_a
            .enters_counters
            .map_or(0, |c| self.w3ca_count(c, &at(id)).max(0));
        let others: i32 = self
            .permanents(controller)
            .filter(|&x| x != id)
            .filter_map(|x| {
                self.def_of(x)
                    .subsystems
                    .w3c_a
                    .others_enter_counters
                    .map(|e| (x, e))
            })
            .filter(|&(x, (what, _))| !self.lost_abilities(x) && self.w3ca_is(id, &what, &at(x)))
            .map(|(x, (_, c))| self.w3ca_count(c, &at(x)).max(0))
            .sum();
        own + others
    }

    /// A creature died: remembered for `W3cACount::CreaturesDied`.
    pub(super) fn w3ca_creature_died(&mut self, id: ObjId, controller: PlayerId) {
        if !self.w3ca.deaths {
            return;
        }
        let turn = self.turn;
        self.w3ca.died.retain(|d| d.0 == turn);
        let token = self.is_token(id);
        let owner = self.obj(id).owner;
        self.w3ca.died.push((turn, controller, token, owner));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CardDef, CommanderOptions};
    use std::sync::Arc;

    const LEADER: usize = 0;
    const BEAR: usize = 1; // 2/2
    const GIANT: usize = 2; // 5/6
    const SHOCK: usize = 3; // instant
    const GOYF: usize = 4; // */1+*: card types among all graveyards
    const TOKEN: usize = 5; // 1/1 token
    const GROWER: usize = 6; // enters with a +1/+1 counter for each other creature you control

    fn defs() -> Arc<Vec<CardDef>> {
        let mut goyf = CardDef::creature("Goyf", "{1}{G}", 0, 1, Keywords::NONE);
        let types = W3cACount::CardTypesInGraveyards(W3cAWho::Everyone);
        goyf.subsystems.w3c_a.cda = Some((Some(types), Some(types)));
        let mut token = CardDef::creature("Token", "", 1, 1, Keywords::NONE);
        token.token = true;
        let mut grower = CardDef::creature("Grower", "{G}", 1, 1, Keywords::NONE);
        grower.subsystems.w3c_a.enters_counters =
            Some(W3cACount::Permanents(W3cAWho::You, W3cAWhat::CREATURE.other()));
        let mut leader = CardDef::creature("Leader", "{9}", 1, 1, Keywords::NONE);
        leader.types.legendary = true;
        Arc::new(vec![
            leader,
            CardDef::creature("Bear", "{1}{G}", 2, 2, Keywords::NONE),
            CardDef::creature("Giant", "{4}{R}", 5, 6, Keywords::NONE),
            CardDef::spell("Shock", "{R}", true, Ability::new(vec![], vec![])),
            goyf,
            token,
            grower,
        ])
    }

    /// `n` seats, 40 life each, 30 Bears in each deck.
    fn game(n: usize) -> Game {
        let deck = vec![BEAR; 30];
        let decks: Vec<&[usize]> = (0..n).map(|_| deck.as_slice()).collect();
        let cmd: Vec<&[usize]> = (0..n).map(|_| [LEADER].as_slice()).collect();
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        Game::new_commander_seats(defs(), &decks, &cmd, options, 7, 0)
    }

    fn put(g: &mut Game, p: usize, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn life(g: &Game) -> Vec<i32> {
        (0..g.n_players()).map(|p| g.players[p].life).collect()
    }

    /// Runs `e` as an ability of `src` controlled by player 0, with these targets, all legal.
    fn run(g: &mut Game, src: ObjId, targets: Vec<Chosen>, about: Option<PlayerId>, e: W3cAEffect) {
        let legal = vec![true; targets.len()];
        let item = StackItem {
            kind: StackKind::Trigger(0),
            targets,
            about,
            ..Game::casting(src, 0)
        };
        g.w3ca_effect(&item, &legal, &e);
    }

    fn count(g: &mut Game, src: ObjId, targets: Vec<Chosen>, about: Option<PlayerId>, c: W3cACount) -> i32 {
        run(g, src, targets, about, W3cAEffect::Keep(c));
        g.w3ca.kept
    }

    const CREATURES: W3cAWhat = W3cAWhat::CREATURE;

    /// The layer code and effect resolution recurse with these in their stack frames.
    #[test]
    fn counts_do_not_enlarge_the_shared_types() {
        let count = std::mem::size_of::<W3cACount>();
        assert!(
            std::mem::size_of::<Scale>() <= 24 && count > 24,
            "a Scale holds a count by reference"
        );
        assert_eq!(std::mem::size_of_val(&CardDef::default().subsystems.w3c_a), 8);
        let c = W3cACount::Permanents(W3cAWho::You, CREATURES);
        assert_eq!(c.scale(), c.scale());
    }

    #[test]
    fn four_players_each_who_is_the_right_players() {
        let mut g = game(4);
        let src = put(&mut g, 0, BEAR);
        for (p, n) in [(1, 1), (2, 3), (3, 2)] {
            for _ in 0..n {
                put(&mut g, p, BEAR);
            }
        }
        let theirs = |who| W3cACount::Permanents(who, CREATURES);
        assert_eq!(count(&mut g, src, vec![], None, theirs(W3cAWho::You)), 1);
        assert_eq!(count(&mut g, src, vec![], None, theirs(W3cAWho::Opponents)), 6);
        assert_eq!(count(&mut g, src, vec![], None, theirs(W3cAWho::Everyone)), 7);
        assert_eq!(count(&mut g, src, vec![], Some(2), theirs(W3cAWho::About)), 3);
        // Nobody says which player: nobody, not a guess.
        assert_eq!(count(&mut g, src, vec![], None, theirs(W3cAWho::About)), 0);
        let two = vec![Chosen::Player(2)];
        assert_eq!(count(&mut g, src, two, None, theirs(W3cAWho::Slot(0))), 3);
        let of_three = g.permanents(3).next().expect("a bear");
        let three = vec![Chosen::Object(of_three, g.obj(of_three).zcc)];
        assert_eq!(count(&mut g, src, three, None, theirs(W3cAWho::Slot(0))), 2);
        let more = W3cACount::OpponentsControllingMore(CREATURES);
        assert_eq!(
            count(&mut g, src, vec![], None, more),
            2,
            "seats 2 and 3, not the tied seat 1"
        );
        assert_eq!(count(&mut g, src, vec![], None, W3cACount::OpponentCount), 3);
    }

    #[test]
    fn four_players_each_loses_life_by_their_own_count() {
        let mut g = game(4);
        let src = put(&mut g, 0, BEAR);
        put(&mut g, 2, BEAR);
        put(&mut g, 2, GIANT);
        put(&mut g, 3, BEAR);
        let own = W3cACount::Permanents(W3cAWho::Each, CREATURES);
        run(
            &mut g,
            src,
            vec![],
            None,
            W3cAEffect::Run(own, W3cADo::LoseLife(W3cAWho::Everyone)),
        );
        assert_eq!(life(&g), vec![39, 40, 38, 39]);
        // "Target player": only seat 2.
        let hit = W3cADo::Damage(W3cATo::Slot(0));
        let seat = vec![Chosen::Player(2)];
        run(&mut g, src, seat, None, W3cAEffect::Run(W3cACount::Fixed(4), hit));
        assert_eq!(life(&g), vec![39, 40, 34, 39]);
        // "That player" of a trigger about seat 3.
        let lose = W3cADo::LoseLife(W3cAWho::About);
        run(
            &mut g,
            src,
            vec![],
            Some(3),
            W3cAEffect::Run(W3cACount::Fixed(5), lose),
        );
        assert_eq!(life(&g), vec![39, 40, 34, 34]);
        let lost = W3cACount::LifeLost(W3cAWho::Opponents);
        assert_eq!(count(&mut g, src, vec![], None, lost), 12);
    }

    #[test]
    fn four_players_damage_to_each_player_and_their_creatures() {
        let mut g = game(4);
        let src = put(&mut g, 0, BEAR);
        let small = put(&mut g, 2, GIANT);
        put(&mut g, 2, GIANT);
        let own = W3cACount::Permanents(W3cAWho::Each, CREATURES);
        let to = W3cATo::EachPlayerAndTheir(W3cAWho::Everyone, CREATURES);
        run(
            &mut g,
            src,
            vec![],
            None,
            W3cAEffect::Run(own, W3cADo::Damage(to)),
        );
        assert_eq!(life(&g), vec![39, 40, 38, 40]);
        assert_eq!((g.obj(src).damage, g.obj(small).damage), (1, 2));
    }

    #[test]
    fn a_slot_uses_last_known_information_once_it_left() {
        let mut g = game(2);
        let src = put(&mut g, 0, BEAR);
        let giant = put(&mut g, 1, GIANT);
        g.obj_mut(giant).counters = 2;
        let slot = vec![Chosen::Object(giant, g.obj(giant).zcc)];
        let power = W3cACount::Slot(0, W3cAStat::Power);
        assert_eq!(count(&mut g, src, slot.clone(), None, power), 7);
        g.move_to(giant, Zone::Exile);
        assert_eq!(count(&mut g, src, slot.clone(), None, power), 7);
        // Back as a new object: the count is still about the one that left.
        g.move_to(giant, Zone::Battlefield);
        assert_eq!(count(&mut g, src, slot, None, power), 7);
        assert_eq!(g.power(giant), 5);
    }

    #[test]
    fn the_source_uses_last_known_information_once_it_left() {
        let mut g = game(2);
        let src = put(&mut g, 0, BEAR);
        g.obj_mut(src).counters = 3;
        let power = W3cACount::Source(W3cAStat::Power);
        assert_eq!(count(&mut g, src, vec![], None, power), 5);
        g.move_to(src, Zone::Graveyard);
        assert_eq!(count(&mut g, src, vec![], None, power), 5);
        let counters = W3cACount::Source(W3cAStat::PlusCounters);
        assert_eq!(count(&mut g, src, vec![], None, counters), 3);
    }

    #[test]
    fn this_way_counts_only_what_really_moved() {
        let mut g = game(4);
        let src = put(&mut g, 0, BEAR);
        put(&mut g, 2, BEAR);
        put(&mut g, 2, TOKEN);
        let tough = put(&mut g, 3, GIANT);
        g.w3ca.deaths = true;
        g.until_eot.push(Modifier {
            obj: tough,
            zcc: g.obj(tough).zcc,
            power: 0,
            toughness: 0,
            keywords: Keywords::INDESTRUCTIBLE,
            dies: None,
        });
        let all = W3cAOn::Each(W3cAWho::Opponents, CREATURES);
        run(&mut g, src, vec![], None, W3cAEffect::Destroy(all));
        let n = |who, what| W3cACount::ThisWay(who, what);
        assert_eq!(
            count(&mut g, src, vec![], None, n(W3cAWho::Everyone, W3cAWhat::ANY)),
            2
        );
        let token = W3cAWhat {
            token: true,
            ..CREATURES
        };
        assert_eq!(count(&mut g, src, vec![], None, n(W3cAWho::Opponents, token)), 1);
        assert_eq!(
            count(&mut g, src, vec![], Some(3), n(W3cAWho::About, W3cAWhat::ANY)),
            0
        );
        let died = W3cACount::CreaturesDied(W3cAWho::Opponents, true);
        assert_eq!(count(&mut g, src, vec![], None, died), 1, "the nontoken one");
        // Another resolution starts from nothing.
        g.resolutions_this_turn += 1;
        assert_eq!(
            count(&mut g, src, vec![], None, n(W3cAWho::Everyone, W3cAWhat::ANY)),
            0
        );
    }

    #[test]
    fn a_star_power_is_counted_continuously() {
        let mut g = game(4);
        let goyf = put(&mut g, 0, GOYF);
        assert_eq!((g.power(goyf), g.toughness(goyf)), (0, 1));
        g.add_card(3, SHOCK, Zone::Graveyard);
        assert_eq!((g.power(goyf), g.toughness(goyf)), (1, 2));
        g.add_card(1, BEAR, Zone::Graveyard);
        g.add_card(2, BEAR, Zone::Graveyard);
        assert_eq!((g.power(goyf), g.toughness(goyf)), (2, 3));
        assert_eq!(g.base_pt(goyf), (2, 3));
    }

    #[test]
    fn enters_with_counters_counts_the_others() {
        let mut g = game(4);
        put(&mut g, 0, BEAR);
        put(&mut g, 0, BEAR);
        put(&mut g, 2, BEAR);
        let c = g.add_card(0, GROWER, Zone::Hand);
        g.move_to(c, Zone::Battlefield);
        assert_eq!(g.obj(c).counters, 2);
    }

    #[test]
    fn negative_counts_do_nothing() {
        let mut g = game(2);
        let src = put(&mut g, 0, BEAR);
        let minus = W3cACount::Times(-3, &W3cACount::Fixed(1));
        run(
            &mut g,
            src,
            vec![],
            None,
            W3cAEffect::Run(minus, W3cADo::GainLife(W3cAWho::You)),
        );
        run(
            &mut g,
            src,
            vec![],
            None,
            W3cAEffect::Run(minus, W3cADo::LoseLife(W3cAWho::Everyone)),
        );
        assert_eq!(life(&g), vec![40, 40]);
        assert_eq!(
            count(&mut g, src, vec![], None, W3cACount::HalfUp(&W3cACount::Fixed(5))),
            3
        );
    }

    #[test]
    fn hooks_leave_other_cards_alone() {
        let mut g = game(4);
        let bear = put(&mut g, 0, BEAR);
        let giant = g.add_card(0, GIANT, Zone::Hand);
        g.move_to(giant, Zone::Battlefield);
        assert_eq!((g.w3ca.enters, g.w3ca.deaths), (false, false));
        // Base power and toughness, enters-with counters, and deaths.
        assert_eq!(
            (g.w3ca_cda(bear), g.base_pt(bear), g.base_pt(giant)),
            (None, (2, 2), (5, 6))
        );
        assert_eq!((g.w3ca_enter_bonus(giant, 0), g.obj(giant).counters), (0, 0));
        g.destroy(bear);
        assert!(g.w3ca.died.is_empty());
        // Mana abilities: an effect of this lane that isn't mana isn't one.
        let lose = W3cAEffect::Run(W3cACount::Fixed(1), W3cADo::LoseLife(W3cAWho::You));
        assert!(!Game::adds_mana(&lose.effect()));
        let mana = W3cAEffect::Mana(W3cACount::Fixed(1), W3cAMana::Colorless);
        assert!(Game::adds_mana(&mana.effect()));
    }
}
