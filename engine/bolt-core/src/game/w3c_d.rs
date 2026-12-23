//! Push 3 core, lane D: cost reductions and discounts (CR 118.7, 601.2f, 702.41, 702.125).
//!
//! - [`W3cDExt::reduction`]: "This spell costs {N} less to cast if ..." / "for each ...".
//! - [`W3cDExt::spell_costs`]: a permanent's "[Spells] [you / your opponents / anyone] cast cost
//!   {N} less (or more) to cast".
//! - [`W3cDState::turn_changes`] with [`W3cDEffect::SpellsThisTurnLess`]: the same for this turn, or
//!   for the next such spell only.
//!
//! - [`Activated::w3c_d_less`]: "This ability costs {N} less to activate ...".
//! - [`W3cDExt::ability_costs`]: a permanent's "[Abilities] cost {N} less (or more) to activate".
//!
//! - [`W3cDExt::alt_if`] and [`W3cDExt::alt_sacrifice`]: when the card's `alt_cost` may be paid, and
//!   what is sacrificed for it (CR 118.9).
//!
//! An amount is a [`W3cDAmount`], which reads a [`W3cDCond`] or a [`W3cDCount`]; the spells are a
//! [`W3cDSpells`]. A reduction takes generic mana only (CR 118.7a, 118.7c), after every increase (CR
//! 601.2f). Everything is behind [`W3cDState::on`], so a game without these cards computes its
//! costs exactly as before.

use super::*;

/// How much a lane D cost change is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDAmount {
    /// {N}.
    Flat(u8),
    /// {N} if the condition holds, else nothing.
    If(W3cDCond, u8),
    /// {N} for each.
    Per(W3cDCount, u8),
}

/// "... if ..." (see [`W3cDAmount::If`]). "You" is the player casting the spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDCond {
    /// You have N or more instant and/or sorcery cards in your graveyard (Octavia, Living Thesis).
    InstantsSorceriesInYourGraveyard(u8),
    /// There are N or more creature cards total in all graveyards (Avatar of Woe).
    CreatureCardsInAllGraveyards(u8),
    /// You control a creature with flying (Winged Words).
    CreatureWithFlying,
    /// You control a creature with power N or greater (Bolt Bend).
    CreatureWithPower(i32),
    /// A player's life total is at most half their starting life total (Game Over).
    PlayerAtHalfLife,
    /// It targets a creature that was dealt damage this turn (Bitter Downfall).
    TargetsDamagedCreature,
    /// A player attacked you during their last turn (Avenge).
    PlayerAttackedYouLastTurn,
    /// You control your commander (Convergence of Dominion).
    YouControlYourCommander,
    /// It's your turn (Mine Collapse).
    YourTurn,
    /// An opponent had N or more creatures enter under their control this turn (Whiplash Trap).
    OpponentHadCreaturesEnter(u8),
    /// An opponent controls a permanent with the first subtype and you control one with the second
    /// (Mogg Salvage).
    OpponentAndYouControl(&'static str, &'static str),
    /// You've cast a noncreature spell this turn (Traxos, Academy Guardian).
    YouCastNoncreatureThisTurn,
    /// There are N or more nonland permanents on the battlefield (Hour of Revelation).
    NonlandPermanents(u8),
    /// You have N or fewer cards in hand (Arm-Mounted Anchor).
    CardsInYourHandAtMost(u8),
    /// It targets an attacking creature (Ephara's Dispersal).
    TargetsAttackingCreature,
    /// It targets a legendary creature (Price of Fame).
    TargetsLegendaryCreature,
    /// It targets a permanent with this subtype you control (Savage Stomp).
    TargetsYour(&'static str),
}

/// "... for each ..." (see [`W3cDAmount::Per`]). "You" is the player casting the spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDCount {
    /// Each opponent (undaunted, CR 702.125).
    Opponents,
    /// Each different mana value among instant and sorcery cards in your graveyard (Eris).
    InstantSorceryManaValuesInYourGraveyard,
    /// Each permanent you control of this kind (affinity, CR 702.41).
    YouControl(W3cDPermanents),
    /// Each counter among players and permanents (Lumbering Megasloth).
    CountersAmongPlayersAndPermanents,
    /// Each opponent you attacked this turn (Fast Forward).
    OpponentsYouAttackedThisTurn,
    /// Each 1 life you gained this turn (Ezzaroot Channeler).
    LifeYouGainedThisTurn,
    /// Each 1 life you lost this turn (Rowan, Scion of War).
    LifeYouLostThisTurn,
    /// Each 1 life your opponents have lost this turn (Rakdos, Lord of Riots).
    LifeOpponentsLostThisTurn,
    /// Each experience counter you have (Mizzix of the Izmagnus).
    YourExperienceCounters,
    /// Each +1/+1 counter on the permanent the change comes from (Zimone, Infinite Analyst).
    PlusCountersOnSource,
    /// The power of the creature it targets (Belt of Giant Strength).
    PowerOfTarget,
    /// Each instant and sorcery card in your graveyard (Pteramander).
    InstantsSorceriesInYourGraveyard,
    /// Each land card in your graveyard (Rumbleweed).
    LandCardsInYourGraveyard,
    /// Each creature that died this turn (Blood for the Blood God!).
    CreaturesDiedThisTurn,
    /// Each other artifact you control (Tamiyo's Logbook).
    OtherArtifactsYouControl,
    /// Each creature attacking you, not a planeswalker or battle (Sentry Bot).
    CreaturesAttackingYou,
    /// Each counter this resolution removed (Mutated Cultist; `W3cHState::removed`).
    CountersRemoved,
    /// The total mana value of the noncreature enchantments you control (Nyxborn Behemoth).
    ManaValueOfYourNoncreatureEnchantments,
}

/// Permanents a lane D count counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDPermanents {
    Artifacts,
    Planeswalkers,
    /// Modified creatures (CR 700.9).
    ModifiedCreatures,
    Subtype(&'static str),
    /// Legendary creatures and legendary planeswalkers (Mobilized District).
    LegendaryCreaturesAndPlaneswalkers,
}

/// Which spells a lane D cost change is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDSpells {
    Any,
    Creature,
    Noncreature,
    /// Spells of the first color, the second or both (0-4, WUBRG).
    EitherColor(u8, u8),
    InstantOrSorcery,
    Enchantment,
    Artifact,
    ArtifactOrEnchantment,
    ArtifactCreature,
    Planeswalker,
    Subtype(&'static str),
    /// Face-down creature spells (Kadena).
    FaceDownCreature,
    /// Spells with {X} in their mana costs.
    WithX,
    /// Spells you cast but don't own.
    NotOwned,
    /// Spells cast from a graveyard or from exile (Doc Aurlock).
    FromGraveyardOrExile,
    /// Spells cast from anywhere other than your hand.
    NotFromHand,
    /// Spells that target the permanent the change comes from (Elderwood Scion).
    TargetsSource,
    /// Spells that target a permanent with this subtype the change's controller controls (Kopala).
    TargetsYour(&'static str),
    /// Aura spells that target the permanent the change's source is attached to (Strong Back).
    AuraTargetingAttached,
}

/// Whose spells a permanent's lane D cost change is about, from its controller's side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDWhose {
    You,
    Opponents,
    Anyone,
}

/// "[Spells] [whose] cast cost {N} less (`more`: more) to cast", a permanent's static ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cDSpellCost {
    pub whose: W3cDWhose,
    pub spells: W3cDSpells,
    pub amount: W3cDAmount,
    pub more: bool,
    /// "The first [such] spell you cast each turn".
    pub first_each_turn: bool,
}

impl W3cDSpellCost {
    /// "[Spells] you cast cost {N} less to cast."
    pub const fn less(spells: W3cDSpells, amount: W3cDAmount) -> W3cDSpellCost {
        W3cDSpellCost {
            whose: W3cDWhose::You,
            spells,
            amount,
            more: false,
            first_each_turn: false,
        }
    }

    /// "[Spells] your opponents cast cost {N} more to cast."
    pub const fn opponents_more(spells: W3cDSpells, amount: W3cDAmount) -> W3cDSpellCost {
        W3cDSpellCost {
            whose: W3cDWhose::Opponents,
            spells,
            amount,
            more: true,
            first_each_turn: false,
        }
    }
}

/// Which activated abilities a lane D cost change is about. Special actions (plot, foretell,
/// suspend) aren't activated abilities (CR 116.2): only [`W3cDAbilities::Plotting`] is about one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDAbilities {
    /// Every one that isn't a mana ability, loyalty abilities included (Suppression Field).
    NonMana,
    /// Cycling and typecycling abilities (Fluctuator).
    Cycling,
    /// Those of artifacts (Forensic Gadgeteer).
    OfArtifacts,
    /// Those of permanents with this subtype that target the permanent the change comes from
    /// (Bladegraft Aspirant).
    OfSubtypeTargetingSource(&'static str),
    /// Those of cards in a graveyard (Convergence of Dominion).
    OfGraveyardCards,
    /// Those that target a permanent with this subtype the change's controller controls (Kopala).
    TargetsYour(&'static str),
    /// Plotting a card from hand (Doc Aurlock).
    Plotting,
    /// The first one you activate during your turn that targets a creature you control (Professor
    /// Hojo).
    FirstTargetingYourCreature,
    /// Equip abilities that target the permanent the change's source is attached to (Strong Back).
    EquipTargetingAttached,
}

/// "[Abilities] [whose] activate cost {N} less (`more`: more) to activate", a permanent's static
/// ability.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cDAbilityCost {
    pub whose: W3cDWhose,
    pub abilities: W3cDAbilities,
    pub amount: W3cDAmount,
    pub more: bool,
    /// "This effect can't reduce the mana in that cost to less than one mana."
    pub keeps_one: bool,
}

impl W3cDAbilityCost {
    /// "[Abilities] you activate cost {N} less to activate."
    pub const fn less(abilities: W3cDAbilities, amount: W3cDAmount) -> W3cDAbilityCost {
        W3cDAbilityCost {
            whose: W3cDWhose::You,
            abilities,
            amount,
            more: false,
            keeps_one: false,
        }
    }

    /// "[Abilities] [whose] activate cost {N} more to activate."
    pub const fn more(whose: W3cDWhose, abilities: W3cDAbilities, n: u8) -> W3cDAbilityCost {
        W3cDAbilityCost {
            whose,
            abilities,
            amount: W3cDAmount::Flat(n),
            more: true,
            keeps_one: false,
        }
    }
}

/// A card's lane D pieces (see [`crate::card::ManaExt::w3c_d`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cDExt {
    /// "This spell costs {N} less to cast ...".
    pub reduction: Option<W3cDAmount>,
    /// The permanent's static changes to what spells cost.
    pub spell_costs: Vec<W3cDSpellCost>,
    /// The permanent's static changes to what activated abilities cost.
    pub ability_costs: Vec<W3cDAbilityCost>,
    /// With `CardDef::alt_cost`: "If ..., you may pay [it] rather than pay this spell's mana cost."
    pub alt_if: Option<W3cDCond>,
    /// With `CardDef::alt_cost` ({0}): "you may sacrifice a [subtype] rather than pay this spell's
    /// mana cost": cast with `Action::CastWith` naming the permanent.
    pub alt_sacrifice: Option<&'static str>,
}

/// Lane D's effects ([`Effect::LaneW3cD`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cDEffect {
    /// "[Spells] you cast this turn cost {X} less to cast" (`next`: only the next such spell). The
    /// amount is counted as the effect resolves with `fixed` ("where X is ... as this ability
    /// resolves"), else as each spell is cast ("has affinity for ...").
    SpellsThisTurnLess {
        spells: W3cDSpells,
        amount: W3cDAmount,
        next: bool,
        fixed: bool,
    },
}

/// A cost change for one turn ([`W3cDEffect::SpellsThisTurnLess`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cDTurnChange {
    pub player: PlayerId,
    pub turn: u32,
    pub source: ObjId,
    pub spells: W3cDSpells,
    pub amount: W3cDAmount,
    pub next: bool,
}

/// What a spell is as it's cast, for [`W3cDSpells`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct W3cDSpell {
    card: ObjId,
    types: Types,
    face_down: bool,
    /// An adventure, Omen or split half: it doesn't have the card's subtypes.
    half: bool,
    x: bool,
    colors: [bool; 5],
    /// An Aura spell, one cast bestowed included (CR 702.103b).
    aura: bool,
}

/// Lane D's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W3cDState {
    /// Some object in the game has a lane D cost piece (never cleared), or an effect made a turn
    /// change.
    pub on: bool,
    /// This turn's cost changes from resolved effects.
    pub turn_changes: Vec<W3cDTurnChange>,
    /// The spells cast this turn (player, turn, spell), for "the first ... each turn".
    casts: Vec<(PlayerId, u32, W3cDSpell)>,
    /// Some object in the game has a lane D alternative cost (never cleared).
    pub alts: bool,
    /// Some object in the game changes what activated abilities cost (never cleared).
    pub abilities: bool,
    /// While an ability with targets is paid for (or priced): its source and those targets.
    paying: Option<(ObjId, Vec<Chosen>)>,
}

thread_local! {
    /// How many choices this thread's target searches have looked at (`W3cDState::take_steps`).
    static STEPS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

impl W3cDState {
    /// How many choices this thread's target searches looked at since the last call, for tests.
    pub fn take_steps(&self) -> u64 {
        STEPS.take()
    }
}

/// What a whole choice of targets needs besides a payable cost.
type W3cDFits<'a> = &'a dyn Fn(&[Chosen]) -> bool;

/// A search through the targets an ability can still be given, for one whose cost depends on them. It
/// looks at every combination, except those that can't cost less than what's asked for or found.
struct W3cDSearch<'a> {
    /// The ability, with the targets chosen so far.
    item: StackItem,
    slots: &'a [Filter],
    /// How many targets were chosen before the search.
    from: usize,
    required: usize,
    /// For each slot from `from` on: its candidates and what each takes off the cost, most first.
    lists: Vec<Vec<(Target, Chosen, u32)>>,
    /// Every candidate once, most taken off first.
    all: Vec<(Chosen, u32)>,
    price: &'a dyn Fn(&[Chosen]) -> ManaCost,
    /// Stop at the first combination with a cost this accepts, and take no other. None: the cheapest.
    enough: Option<&'a dyn Fn(&ManaCost) -> bool>,
    /// What else a whole combination needs. Nothing is skipped for it, so such a search ends after
    /// `left` steps.
    fits: Option<W3cDFits<'a>>,
    left: u32,
    best: Option<(u32, Vec<Chosen>)>,
}

impl W3cDSearch<'_> {
    /// The most the targets still to choose can take off. Each discount counts once however many
    /// targets give it, so this is never too small.
    fn still_off(&self) -> u32 {
        let have = &self.item.targets;
        let left = self.slots.len() - have.len();
        let by_slot: u32 = self.lists[have.len() - self.from..]
            .iter()
            .filter_map(|l| l.iter().find(|e| !have.contains(&e.1)).map(|e| e.2))
            .sum();
        let by_target: u32 = self
            .all
            .iter()
            .filter(|e| !have.contains(&e.0))
            .take(left)
            .map(|e| e.1)
            .sum();
        by_slot.min(by_target)
    }

    /// Goes through the choices from here on; true once nothing better can be found.
    fn run(&mut self, g: &Game) -> bool {
        STEPS.set(STEPS.get() + 1);
        let k = self.item.targets.len();
        let now = (self.price)(&self.item.targets);
        let better = self.best.as_ref().is_none_or(|b| now.mana_value() < b.0);
        if self.fits.is_some() {
            self.left -= 1;
            if self.left == 0 {
                return true;
            }
        }
        if k >= self.required
            && self.enough.map_or(better, |e| e(&now))
            && self.fits.is_none_or(|f| f(&self.item.targets))
        {
            self.best = Some((now.mana_value(), self.item.targets.clone()));
            if self.enough.is_some() {
                return true;
            }
        }
        if k == self.slots.len() {
            return false;
        }
        let mut least = now;
        least.generic -= self.still_off().min(now.generic as u32) as u8;
        let hopeless = match self.enough {
            Some(e) => !e(&least),
            None => self.best.as_ref().is_some_and(|b| b.0 <= least.mana_value()),
        };
        if hopeless {
            return false;
        }
        let same_word = Game::same_word_slots(self.slots, k);
        for n in 0..self.lists[k - self.from].len() {
            let (t, chosen, _) = self.lists[k - self.from][n];
            if same_word
                .iter()
                .any(|&i| self.item.targets.get(i) == Some(&chosen))
                || !g.slot_ok(&self.item, &self.slots[k], t)
            {
                continue;
            }
            self.item.targets.push(chosen);
            let done = self.run(g);
            self.item.targets.pop();
            if done {
                return true;
            }
            if self.enough.is_none() && self.best.as_ref().is_some_and(|b| b.0 <= least.mana_value()) {
                return false; // nothing from here on costs less
            }
        }
        false
    }
}

/// The colors of the mana symbols in a mana cost (CR 202.2).
fn w3cd_cost_colors(cost: &ManaCost) -> [bool; 5] {
    let mut v: [bool; 5] = std::array::from_fn(|i| cost.colored[i] > 0 || cost.twobrid[i] > 0);
    for (k, &(a, b)) in crate::mana::PAIRS.iter().enumerate() {
        if cost.hybrid[k] > 0 {
            (v[a], v[b]) = (true, true);
        }
    }
    v
}

impl W3cDSpells {
    /// Whether a spell's being one of these depends on its targets.
    fn by_target(self) -> bool {
        matches!(
            self,
            W3cDSpells::TargetsSource | W3cDSpells::TargetsYour(_) | W3cDSpells::AuraTargetingAttached
        )
    }
}

impl W3cDAmount {
    /// Whether the amount depends on the spell's targets.
    fn by_target(self) -> bool {
        matches!(
            self,
            W3cDAmount::If(
                W3cDCond::TargetsDamagedCreature
                    | W3cDCond::TargetsAttackingCreature
                    | W3cDCond::TargetsLegendaryCreature
                    | W3cDCond::TargetsYour(_),
                _
            ) | W3cDAmount::Per(W3cDCount::PowerOfTarget, _)
        )
    }
}

/// A cost change worked out for one spell: the reductions still to apply. With no lane D card in the
/// game it's all zeros and changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct W3cDChange {
    more: u32,
    less: u32,
    /// The generic mana before the increases `Game::spell_cost` adds last.
    before: u8,
}

/// The reductions `Game::spell_cost` takes before it adds the last increases (Defense Grid, Thalia,
/// Tithe Taker, Grand Arbiter). CR 601.2f: they come after every increase, so what they'd take beyond
/// the generic mana there is so far is kept for those. While they're taken the cost has `spare`
/// generic mana more than it really does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct W3cDLate {
    spare: u8,
    over: u8,
}

impl W3cDLate {
    pub(super) fn start(cost: &mut ManaCost) -> W3cDLate {
        let spare = 100u8.min(u8::MAX - cost.generic);
        cost.generic += spare;
        W3cDLate { spare, over: 0 }
    }

    /// Back to the real cost (once).
    pub(super) fn settle(&mut self, cost: &mut ManaCost) {
        self.over += self.spare.saturating_sub(cost.generic);
        cost.generic = cost.generic.saturating_sub(self.spare);
        self.spare = 0;
    }
}

impl W3cDChange {
    /// What the older reductions didn't use goes to the increases made since (all the generic mana
    /// there is now, or they'd have used it), and then to the ones still to come.
    pub(super) fn owe(&mut self, late: W3cDLate, cost: &mut ManaCost) {
        self.less = self.less.saturating_add(late.over as u32);
        let n = self.less.min(cost.generic as u32);
        cost.generic -= n as u8;
        self.less -= n;
    }

    /// CR 601.2f: the increases, then the reductions, from the generic mana only. What's left of the
    /// reductions stays, for [`W3cDChange::take_from_later`].
    fn apply(&mut self, cost: &mut ManaCost) {
        cost.generic = (cost.generic as u32 + self.more).min(255) as u8;
        self.more = 0;
        let n = self.less.min(cost.generic as u32);
        cost.generic -= n as u8;
        self.less -= n;
    }

    /// More increases come next (Thalia, Grand Arbiter: `Game::spell_cost` adds them last).
    pub(super) fn mark(&mut self, cost: &ManaCost) {
        self.before = cost.generic;
    }

    /// The generic mana those increases added can be reduced by what's left too.
    pub(super) fn take_from_later(&mut self, cost: &mut ManaCost) {
        if self.less == 0 {
            return;
        }
        let n = self.less.min(cost.generic.saturating_sub(self.before) as u32);
        cost.generic -= n as u8;
        self.less -= n;
    }
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w3cd_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            self.w3cd.on |= f.mana_ext.w3c_d.reduction.is_some() || !f.mana_ext.w3c_d.spell_costs.is_empty();
            self.w3cd.alts |= f.mana_ext.w3c_d.alt_if.is_some() || f.mana_ext.w3c_d.alt_sacrifice.is_some();
            self.w4c_reduce.on |= f.triggers.iter().any(|t| t.when == When::W4cReduceTargeted);
            self.w3cd.abilities |= !f.mana_ext.w3c_d.ability_costs.is_empty()
                || f.activated.iter().any(|a| a.w3c_d_less.is_some());
        }
    }

    pub(super) fn w3cd_effect(&mut self, item: &StackItem, e: W3cDEffect) {
        let p = item.controller;
        match e {
            W3cDEffect::SpellsThisTurnLess {
                spells,
                amount,
                next,
                fixed,
            } => {
                let amount = if fixed {
                    let n = self.w3cd_amount(p, amount, item.source, &[]);
                    W3cDAmount::Flat(n.min(255) as u8)
                } else {
                    amount
                };
                let turn = self.turn;
                self.w3cd.on = true;
                self.w3cd.turn_changes.retain(|c| c.turn == turn);
                self.w3cd.turn_changes.push(W3cDTurnChange {
                    player: p,
                    turn,
                    source: item.source,
                    spells,
                    amount,
                    next,
                });
            }
        }
    }

    /// Whether one of these targets is a permanent `is` holds for.
    fn w3cd_targets_a(&self, targets: &[Chosen], is: impl Fn(ObjId) -> bool) -> bool {
        targets.iter().any(|t| match *t {
            Chosen::Object(x, z) => {
                let o = self.obj(x);
                o.zone == Zone::Battlefield && o.zcc == z && is(x)
            }
            Chosen::Player(_) => false,
        })
    }

    /// Whether one of these targets is what `source` is attached to.
    fn w3cd_targets_attached(&self, source: ObjId, targets: &[Chosen]) -> bool {
        self.obj(source)
            .attached_to
            .is_some_and(|(x, z)| targets.contains(&Chosen::Object(x, z)))
    }

    /// `amount` for player `p`, from permanent (or spell) `source`, with these targets.
    fn w3cd_amount(&self, p: PlayerId, amount: W3cDAmount, source: ObjId, targets: &[Chosen]) -> u32 {
        match amount {
            W3cDAmount::Flat(n) => n as u32,
            W3cDAmount::If(cond, n) => {
                if self.w3cd_condition(p, cond, targets) {
                    n as u32
                } else {
                    0
                }
            }
            W3cDAmount::Per(count, n) => self
                .w3cd_count(p, count, source, targets)
                .saturating_mul(n as u32),
        }
    }

    fn w3cd_condition(&self, p: PlayerId, cond: W3cDCond, targets: &[Chosen]) -> bool {
        match cond {
            W3cDCond::InstantsSorceriesInYourGraveyard(n) => {
                self.w3cd_instants_sorceries(p).count() >= n as usize
            }
            W3cDCond::CreatureCardsInAllGraveyards(n) => {
                self.seats()
                    .flat_map(|q| self.players[q].graveyard.iter())
                    .filter(|&&c| self.def_of(c).types.creature)
                    .count()
                    >= n as usize
            }
            W3cDCond::CreatureWithFlying => self.creatures(p).any(|c| self.keywords(c).has(Keywords::FLYING)),
            W3cDCond::CreatureWithPower(n) => self.creatures(p).any(|c| self.power(c) >= n),
            W3cDCond::PlayerAtHalfLife => self
                .seats()
                .any(|q| !self.players[q].lost && self.players[q].life * 2 <= self.starting_life),
            W3cDCond::TargetsDamagedCreature => targets.iter().any(|t| match *t {
                Chosen::Object(x, z) => {
                    let o = self.obj(x);
                    o.zone == Zone::Battlefield
                        && o.zcc == z
                        && self.types_of(x).creature
                        && (o.damage > 0
                            || (o.damage_by.0 == self.turn && o.damage_by.1.iter().any(|&n| n > 0)))
                }
                Chosen::Player(_) => false,
            }),
            W3cDCond::YouCastNoncreatureThisTurn => {
                self.noncreature_casts[p].0 == self.turn && self.noncreature_casts[p].1 > 0
            }
            W3cDCond::PlayerAttackedYouLastTurn => self.opponents(p).any(|q| {
                let last = self.lpu.turn_began[q];
                last > 0
                    && if self.n_players() == 2 {
                        self.lpu.attacked_player_turn[q] == last
                    } else {
                        self.lpu.attacked_whom.contains(&(q, p, last))
                    }
            }),
            W3cDCond::YouControlYourCommander => self.lpj_controls_commander(p),
            W3cDCond::YourTurn => p == self.active,
            W3cDCond::OpponentHadCreaturesEnter(n) => self.opponents(p).any(|q| {
                let (turn, entered) = self.creatures_entered[q];
                turn == self.turn && entered >= n as u32
            }),
            W3cDCond::OpponentAndYouControl(theirs, yours) => {
                self.opponents_permanents(p).any(|x| self.has_subtype(x, theirs))
                    && self.permanents(p).any(|x| self.has_subtype(x, yours))
            }
            W3cDCond::TargetsAttackingCreature => self.w3cd_targets_a(targets, |x| {
                self.combat.as_ref().is_some_and(|c| c.attackers.contains(&x))
            }),
            W3cDCond::TargetsLegendaryCreature => self.w3cd_targets_a(targets, |x| {
                let t = self.types_of(x);
                t.creature && t.legendary
            }),
            W3cDCond::TargetsYour(sub) => self.w3cd_targets_a(targets, |x| {
                self.obj(x).controller == p && self.has_subtype(x, sub)
            }),
            W3cDCond::NonlandPermanents(n) => {
                self.battlefield
                    .iter()
                    .filter(|&&x| !self.types_of(x).land)
                    .count()
                    >= n as usize
            }
            W3cDCond::CardsInYourHandAtMost(n) => self.players[p].hand.len() <= n as usize,
        }
    }

    fn w3cd_instants_sorceries(&self, p: PlayerId) -> impl Iterator<Item = ObjId> + '_ {
        self.players[p].graveyard.iter().copied().filter(|&c| {
            let t = self.def_of(c).types;
            t.instant || t.sorcery
        })
    }

    fn w3cd_count(&self, p: PlayerId, count: W3cDCount, source: ObjId, targets: &[Chosen]) -> u32 {
        let n = match count {
            W3cDCount::Opponents => self.opponents(p).count(),
            W3cDCount::InstantSorceryManaValuesInYourGraveyard => {
                let mut v: Vec<u32> = self
                    .w3cd_instants_sorceries(p)
                    .map(|c| self.def_of(c).cost.mana_value())
                    .collect();
                v.sort_unstable();
                v.dedup();
                v.len()
            }
            W3cDCount::YouControl(kind) => self
                .permanents(p)
                .filter(|&x| match kind {
                    W3cDPermanents::Artifacts => self.types_of(x).artifact,
                    W3cDPermanents::Planeswalkers => self.types_of(x).planeswalker,
                    W3cDPermanents::ModifiedCreatures => self.types_of(x).creature && self.w3cd_modified(x),
                    W3cDPermanents::Subtype(sub) => self.has_subtype(x, sub),
                    W3cDPermanents::LegendaryCreaturesAndPlaneswalkers => {
                        let t = self.types_of(x);
                        t.legendary && (t.creature || t.planeswalker)
                    }
                })
                .count(),
            W3cDCount::CountersAmongPlayersAndPermanents => {
                let players: u64 = self
                    .seats()
                    .map(|q| {
                        let pl = &self.players[q];
                        pl.poison.max(0) as u64
                            + pl.energy as u64
                            + self.grpd.experience[q] as u64
                            + self.t8.rad[q].0.max(0) as u64
                    })
                    .sum();
                let permanents: u64 = self.battlefield.iter().map(|&x| self.w3cd_counters_on(x)).sum();
                (players + permanents) as usize
            }
            W3cDCount::OpponentsYouAttackedThisTurn => {
                if self.n_players() == 2 {
                    usize::from(self.turn > 0 && self.lpu.attacked_player_turn[p] == self.turn)
                } else {
                    self.opponents(p)
                        .filter(|&q| self.lpu.attacked_whom.contains(&(p, q, self.turn)))
                        .count()
                }
            }
            W3cDCount::LifeYouGainedThisTurn => self.life_gained_this_turn[p].max(0) as usize,
            W3cDCount::LifeYouLostThisTurn => match self.life_lost_turn[p] {
                (turn, n) if turn == self.turn => n.max(0) as usize,
                _ => 0,
            },
            W3cDCount::LifeOpponentsLostThisTurn => self
                .opponents(p)
                .filter(|&q| self.life_lost_turn[q].0 == self.turn)
                .map(|q| self.life_lost_turn[q].1.max(0) as usize)
                .sum(),
            W3cDCount::YourExperienceCounters => self.grpd.experience[p] as usize,
            W3cDCount::PlusCountersOnSource => self.obj(source).counters.max(0) as usize,
            W3cDCount::InstantsSorceriesInYourGraveyard => self.w3cd_instants_sorceries(p).count(),
            W3cDCount::LandCardsInYourGraveyard => self.players[p]
                .graveyard
                .iter()
                .filter(|&&c| self.def_of(c).types.land)
                .count(),
            W3cDCount::CreaturesDiedThisTurn => match self.creatures_died {
                (turn, n) if turn == self.turn => n as usize,
                _ => 0,
            },
            W3cDCount::CreaturesAttackingYou => self.combat.as_ref().map_or(0, |c| {
                c.attackers
                    .iter()
                    .filter(|&&x| !c.at_planeswalker.iter().any(|e| e.0 == x))
                    .filter(|&&x| self.defending_player(x) == p)
                    .count()
            }),
            W3cDCount::CountersRemoved => self.w3ch.removed.max(0) as usize,
            W3cDCount::ManaValueOfYourNoncreatureEnchantments => self
                .permanents(p)
                .filter(|&x| self.types_of(x).enchantment && !self.types_of(x).creature)
                .map(|x| self.w3ca_mana_value(x).max(0) as usize)
                .sum(),
            W3cDCount::OtherArtifactsYouControl => self
                .permanents(p)
                .filter(|&x| x != source && self.types_of(x).artifact)
                .count(),
            W3cDCount::PowerOfTarget => match targets.first() {
                Some(&Chosen::Object(x, z)) if self.obj(x).zcc == z => self.power(x).max(0) as usize,
                _ => 0,
            },
        };
        n.min(u32::MAX as usize) as u32
    }

    /// Every counter on the permanent `id`, of any kind.
    fn w3cd_counters_on(&self, id: ObjId) -> u64 {
        let o = self.obj(id);
        self.removable_counters(id).max(0) as u64
            + Keywords::ALL
                .iter()
                .filter(|(k, _)| o.keyword_counters.has(*k))
                .count() as u64
            + u64::from(o.finality)
            + u64::from(o.decayed)
            + if self.types_of(id).battle {
                o.defense.max(0) as u64
            } else {
                0
            }
    }

    /// CR 700.9: a counter on it, equipped, or enchanted by an Aura its controller controls.
    fn w3cd_modified(&self, id: ObjId) -> bool {
        self.w3cd_counters_on(id) > 0 || self.lph_is_modified(id)
    }

    /// What `c` is as a spell cast in `mode`.
    fn w3cd_spell(&self, c: ObjId, mode: CastMode) -> W3cDSpell {
        let d = self.def_of(c);
        let mut s = W3cDSpell {
            card: c,
            types: d.types,
            face_down: false,
            half: false,
            x: d.cost.x > 0,
            colors: self.colors_of(c),
            aura: self.has_base_subtype(c, "Aura") || (mode.alt && d.mana_ext.bestow),
        };
        if mode.mode == Some(OMEN_MODE) {
            s.half = true;
            let o = d.omen.as_ref();
            s.x = o.is_some_and(|o| o.cost.x > 0);
            s.colors = o.map_or([false; 5], |o| w3cd_cost_colors(&o.cost));
            s.types = if d.zones.room {
                Types {
                    enchantment: true,
                    ..Types::default()
                }
            } else {
                Types {
                    instant: o.is_some_and(|o| o.instant),
                    sorcery: o.is_some_and(|o| !o.instant),
                    ..Types::default()
                }
            };
        } else if self.obj(c).face_down || (mode.alt && d.morph.is_some() && d.alt_cost.is_none()) {
            // CR 708.4: a 2/2 creature spell with no name, mana cost, subtypes or color.
            s.face_down = true;
            s.colors = [false; 5];
            s.x = false;
            s.types = Types {
                creature: true,
                ..Types::default()
            };
        }
        s
    }

    /// Whether the spell `s` cast by `p` with these targets is one of `spells`, from the permanent
    /// `source` (its controller is "you").
    fn w3cd_is(
        &self,
        p: PlayerId,
        s: &W3cDSpell,
        spells: W3cDSpells,
        source: ObjId,
        targets: &[Chosen],
    ) -> bool {
        let (t, o) = (s.types, self.obj(s.card));
        match spells {
            W3cDSpells::Any => true,
            W3cDSpells::Creature => t.creature,
            W3cDSpells::Noncreature => !t.creature,
            W3cDSpells::EitherColor(a, b) => s.colors[a as usize] || s.colors[b as usize],
            W3cDSpells::InstantOrSorcery => t.instant || t.sorcery,
            W3cDSpells::Enchantment => t.enchantment,
            W3cDSpells::Artifact => t.artifact,
            W3cDSpells::ArtifactOrEnchantment => t.artifact || t.enchantment,
            W3cDSpells::ArtifactCreature => t.artifact && t.creature,
            W3cDSpells::Planeswalker => t.planeswalker,
            W3cDSpells::Subtype(sub) => !s.half && !s.face_down && self.has_base_subtype(s.card, sub),
            W3cDSpells::FaceDownCreature => s.face_down,
            W3cDSpells::WithX => s.x,
            W3cDSpells::NotOwned => o.owner != p,
            W3cDSpells::FromGraveyardOrExile => {
                matches!(o.zone, Zone::Graveyard | Zone::Exile)
                    || (o.zone == Zone::Stack && (o.graveyard_origin || o.from_exile))
            }
            W3cDSpells::NotFromHand => !(o.zone == Zone::Hand || (o.zone == Zone::Stack && o.from_hand)),
            W3cDSpells::AuraTargetingAttached => {
                s.aura && !s.half && !s.face_down && self.w3cd_targets_attached(source, targets)
            }
            W3cDSpells::TargetsSource => {
                let z = self.obj(source).zcc;
                targets.contains(&Chosen::Object(source, z))
            }
            W3cDSpells::TargetsYour(sub) => {
                let you = self.obj(source).controller;
                targets.iter().any(|t| match *t {
                    Chosen::Object(x, _) => {
                        let o = self.obj(x);
                        o.zone == Zone::Battlefield && o.controller == you && self.has_subtype(x, sub)
                    }
                    Chosen::Player(_) => false,
                })
            }
        }
    }

    /// The permanents' cost changes that could be about a spell `p` casts, with their sources.
    fn w3cd_statics(&self, p: PlayerId) -> impl Iterator<Item = (ObjId, W3cDSpellCost)> + '_ {
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| !self.def_of(x).mana_ext.w3c_d.spell_costs.is_empty() && !self.lost_abilities(x))
            .flat_map(|x| {
                self.def_of(x)
                    .mana_ext
                    .w3c_d
                    .spell_costs
                    .iter()
                    .map(move |s| (x, *s))
            })
            .filter(move |&(x, s)| {
                let you = self.obj(x).controller == p;
                match s.whose {
                    W3cDWhose::You => you,
                    W3cDWhose::Opponents => !you,
                    W3cDWhose::Anyone => true,
                }
            })
    }

    /// This turn's cost changes for `p`'s spells.
    fn w3cd_turn_changes(&self, p: PlayerId) -> impl Iterator<Item = &W3cDTurnChange> + '_ {
        self.w3cd
            .turn_changes
            .iter()
            .filter(move |c| c.player == p && c.turn == self.turn)
    }

    /// `Game::spell_cost`: lane D's changes, made to `cost`. Returns what's left of the reductions.
    pub(super) fn w3cd_change_cost(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        targets: &[Chosen],
        cost: &mut ManaCost,
    ) -> W3cDChange {
        if !self.w3cd.on {
            return W3cDChange::default();
        }
        let mut change = self.w3cd_spell_change(p, c, mode, targets);
        change.apply(cost);
        change
    }

    /// What lane D's pieces change in the cost of `c`, cast by `p` in `mode` with these targets.
    fn w3cd_spell_change(&self, p: PlayerId, c: ObjId, mode: CastMode, targets: &[Chosen]) -> W3cDChange {
        let mut change = W3cDChange::default();
        if !self.w3cd.on {
            return change;
        }
        let spell = self.w3cd_spell(c, mode);
        if let Some(amount) = self.def_of(c).mana_ext.w3c_d.reduction {
            if !spell.half && !spell.face_down {
                change.less += self.w3cd_amount(p, amount, c, targets);
            }
        }
        for (x, s) in self.w3cd_statics(p) {
            let first = || {
                !self
                    .w3cd
                    .casts
                    .iter()
                    .any(|(q, t, k)| *q == p && *t == self.turn && self.w3cd_is(p, k, s.spells, x, &[]))
            };
            if self.w3cd_is(p, &spell, s.spells, x, targets) && (!s.first_each_turn || first()) {
                let n = self.w3cd_amount(p, s.amount, x, targets);
                if s.more {
                    change.more = change.more.saturating_add(n);
                } else {
                    change.less = change.less.saturating_add(n);
                }
            }
        }
        for t in self.w3cd_turn_changes(p) {
            if self.w3cd_is(p, &spell, t.spells, t.source, targets) {
                let n = self.w3cd_amount(p, t.amount, t.source, targets);
                change.less = change.less.saturating_add(n);
            }
        }
        change
    }

    /// Whether what lane D's pieces do to `c`'s cost depends on its targets.
    pub(super) fn w3cd_priced_by_target(&self, p: PlayerId, c: ObjId) -> bool {
        self.w3cd.on
            && (self
                .def_of(c)
                .mana_ext
                .w3c_d
                .reduction
                .is_some_and(W3cDAmount::by_target)
                || self
                    .w3cd_statics(p)
                    .any(|(_, s)| s.spells.by_target() || s.amount.by_target())
                || self
                    .w3cd_turn_changes(p)
                    .any(|t| t.spells.by_target() || t.amount.by_target()))
    }

    /// The largest X to offer for `c`: `max`, the mana `p` has, and what lane D's pieces take off.
    pub(super) fn w3cd_x_max(&self, p: PlayerId, c: ObjId, max: u8) -> u8 {
        if !self.w3cd.on {
            return max;
        }
        let by_target = self
            .w3cd_statics(p)
            .filter(|(_, s)| s.spells.by_target() && !s.more)
            .map(|(x, s)| self.w3cd_amount(p, s.amount, x, &[]))
            .fold(0u32, u32::saturating_add);
        let less = self.w3cd_spell_change(p, c, CastMode::default(), &[]).less;
        let less = less.saturating_add(by_target);
        (max as u32 + less).min(30).max(max as u32) as u8
    }

    /// `Game::lifted_for_pricing` for a card with a lane D reduction and none of the older ones: the
    /// game with it on the stack, as it is when its cost is locked in (CR 601.2a, 601.2f).
    pub(super) fn w3cd_lifted_for_pricing(&self, p: PlayerId, c: ObjId) -> Option<Game> {
        if !self.w3cd.on
            || self.obj(c).zone == Zone::Stack
            || self.def_of(c).mana_ext.w3c_d.reduction.is_none()
        {
            return None;
        }
        let mut h = self.clone();
        let (owner, zone) = (h.obj(c).owner, h.obj(c).zone);
        let citadel = self.citadel_top(p, c);
        let o = h.obj_mut(c);
        o.from_hand = zone == Zone::Hand;
        o.from_command = zone == Zone::Command;
        o.from_exile = zone == Zone::Exile;
        o.graveyard_origin = zone == Zone::Graveyard;
        o.commander_tax = o.command_zone_casts.saturating_mul(2);
        o.citadel_cast = citadel;
        h.zone_list(owner, zone).retain(|&x| x != c);
        h.obj_mut(c).zone = Zone::Stack;
        Some(h)
    }

    /// The target choices for the spell being cast, when lane D's pieces price it by its targets:
    /// drops those it can't be paid for with. Returns whether `p` may stop choosing.
    pub(super) fn w3cd_target_options(
        &self,
        c: &Choosing,
        options: &mut Vec<Target>,
        can_stop: bool,
    ) -> bool {
        if !c.cast && self.w3cd.abilities {
            return self.w3cd_ability_target_options(c, options, can_stop);
        }
        let ability = self.ability_of(&c.item);
        let exactly_x = ability.targets_exactly_x && self.w3ck_players_must_differ(&c.item);
        if c.cast && (ability.targets_one_plus_kicks || exactly_x) {
            // Comet Storm, Firestorm: only a target that leaves enough others for its kicks or its X.
            let n = if exactly_x {
                c.item.x as usize
            } else {
                1 + self.times_kicked(c.item.source) as usize
            };
            options.retain(|&t| {
                let mut so_far = c.item.targets.clone();
                so_far.push(self.w3cd_chosen(t));
                self.w3cd_kick_targets_from(&c.item, so_far, n)
            });
            return can_stop;
        }
        let (p, card) = (c.item.controller, c.item.source);
        let delved = c.cast && self.obj(card).delve > 0 && self.w3cd_any_by_target(p, card);
        if !c.cast || !(delved || self.w3cd_priced_by_target(p, card)) {
            return can_stop;
        }
        options.retain(|&t| {
            let mut so_far = c.item.targets.clone();
            so_far.push(match t {
                Target::Player(q) => Chosen::Player(q),
                Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
            });
            self.w3cd_payable_with(&c.item, so_far, false)
        });
        can_stop && self.w3cd_payable_with(&c.item, c.item.targets.clone(), true)
    }

    /// The targets to finish `item`'s with (its chosen ones first): with `enough`, the first whole
    /// combination it accepts the cost of; without, the cheapest one. None if there's none. `less` is
    /// what those targets take off the cost.
    fn w3cd_find_targets(
        &self,
        item: &StackItem,
        ability: &Ability,
        price: &dyn Fn(&[Chosen]) -> ManaCost,
        less: &dyn Fn(&[Chosen]) -> u32,
        enough: Option<&dyn Fn(&ManaCost) -> bool>,
        fits: Option<W3cDFits>,
    ) -> Option<Vec<Chosen>> {
        let slots = &ability.targets;
        let required = ability.min_targets.unwrap_or(slots.len()).min(slots.len());
        let from = item.targets.len().min(slots.len());
        let before = less(&item.targets);
        let mut lists: Vec<Vec<(Target, Chosen, u32)>> = Vec::new();
        for k in from..slots.len() {
            if k > from && slots[k] == slots[k - 1] {
                lists.push(lists[k - from - 1].clone());
                continue;
            }
            let mut list: Vec<(Target, Chosen, u32)> = self
                .candidates(&slots[k], item.controller)
                .into_iter()
                .map(|t| {
                    let chosen = match t {
                        Target::Player(q) => Chosen::Player(q),
                        Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
                    };
                    let mut with = item.targets.clone();
                    with.push(chosen);
                    (t, chosen, less(&with).saturating_sub(before))
                })
                .collect();
            if list.is_empty() && k < required {
                return None;
            }
            list.sort_by_key(|e| std::cmp::Reverse(e.2));
            lists.push(list);
        }
        let mut all: Vec<(Chosen, u32)> = Vec::new();
        for &(_, chosen, off) in lists.iter().flatten() {
            if off > 0 && !all.iter().any(|e| e.0 == chosen) {
                all.push((chosen, off));
            }
        }
        all.sort_by_key(|e| std::cmp::Reverse(e.1));
        let mut search = W3cDSearch {
            item: item.clone(),
            slots,
            from,
            required,
            lists,
            all,
            price,
            enough,
            fits,
            left: 2000,
            best: None,
        };
        search.run(self);
        search.best.map(|b| b.1)
    }

    /// What these targets, and everything else, take off the cost of the spell `c`. The older
    /// reductions that read the target count in full, so it's never too little.
    fn w3cd_spell_less(&self, p: PlayerId, c: ObjId, mode: CastMode, targets: &[Chosen]) -> u32 {
        let older = match self.def_of(c).reduction {
            Some(
                Reduction::IfTargetsTapped(n)
                | Reduction::IfTargetsItemTargetingYourCreaturePowerAtLeast(_, n)
                | Reduction::LpPaIfTargetsBlueSpell(n),
            ) if !targets.is_empty() => n as u32,
            _ => 0,
        };
        self.w3cd_spell_change(p, c, mode, targets)
            .less
            .saturating_add(older)
    }

    fn w3cd_ability_off(&self, p: PlayerId, source: ObjId, a: &Activated, targets: &[Chosen]) -> u32 {
        let own = a
            .w3c_d_less
            .map_or(0, |n| self.w3cd_amount(p, n, source, targets));
        self.w3cd_ability_statics(p, source, a, targets)
            .into_iter()
            .filter(|(c, _)| !c.more)
            .fold(own, |sum, (_, n)| sum.saturating_add(n))
    }

    fn w3cd_chosen(&self, t: Target) -> Chosen {
        match t {
            Target::Player(q) => Chosen::Player(q),
            Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
        }
    }

    /// Whether `c` (Comet Storm: "another target for each time this spell was kicked"), its kicks
    /// chosen, has `n` different targets it can be paid for with. Any other spell: true.
    pub(super) fn w3cd_kick_targets(&self, p: PlayerId, c: ObjId, mode: CastMode, n: usize) -> bool {
        let item = StackItem {
            x: mode.x,
            alt: mode.alt,
            kicked: mode.kicked,
            flashback: mode.flashback,
            extra: mode.extra,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        let kicks = self.w3cd_spell_ability(c, mode);
        !kicks.is_some_and(|a| a.targets_one_plus_kicks) || self.w3cd_kick_targets_from(&item, Vec::new(), n)
    }

    /// Whether `c` (Firestorm: "each of X targets") has `x` different targets it can be paid for with.
    pub(super) fn w3cd_x_targets(&self, p: PlayerId, c: ObjId, x: u8) -> bool {
        let item = StackItem {
            x,
            ..Game::casting(c, p)
        };
        self.w3cd_kick_targets_from(&item, Vec::new(), x as usize)
    }

    /// The same with the targets chosen so far. Every target has the same filter and must be different,
    /// so what's left to choose is only how many and at what cost: from each possible next target, the
    /// cheapest one after another.
    fn w3cd_kick_targets_from(&self, item: &StackItem, targets: Vec<Chosen>, n: usize) -> bool {
        let (p, c) = (item.controller, item.source);
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let Some(ability) = self.w3cd_spell_ability(c, mode) else {
            return false;
        };
        let Some(filter) = ability.targets.first().filter(|_| n <= ability.targets.len()) else {
            return false;
        };
        let left: Vec<Chosen> = self
            .candidates(filter, p)
            .into_iter()
            .filter(|&t| self.slot_ok(item, filter, t))
            .filter(|&t| !matches!(t, Target::Player(q) if self.protects_from_chosen_type(q, c)))
            .map(|t| self.w3cd_chosen(t))
            .filter(|t| !targets.contains(t))
            .collect();
        let need = n.saturating_sub(targets.len());
        if left.len() < need {
            return false;
        }
        let price = |t: &[Chosen]| self.spell_cost(p, c, mode, t);
        let pays = |t: &[Chosen]| {
            self.can_pay_for(
                p,
                &price(t),
                self.harmonize_creature(c, mode),
                pay_for_spell(c, mode.mode),
            )
        };
        if need == 0 || !(self.targeted_tax_possible(p) || self.w3cd_priced_by_target(p, c)) {
            return pays(&targets);
        }
        let mut seen = Vec::new(); // the kinds of next target already tried
        left.iter().any(|&next| {
            let mut all = targets.clone();
            all.push(next);
            let kind = match next {
                Chosen::Object(x, _) => Some((self.def_of(x).name.as_str(), self.obj(x).controller)),
                Chosen::Player(_) => None,
            };
            let kind = (price(&all).mana_value(), kind);
            if seen.contains(&kind) {
                return false;
            }
            seen.push(kind);
            while all.len() < n {
                let mut with = all.clone();
                let best = left.iter().filter(|t| !all.contains(t)).min_by_key(|&&t| {
                    with.push(t);
                    let cost = price(&with).mana_value();
                    with.pop();
                    cost
                });
                let Some(&best) = best else {
                    return false;
                };
                all.push(best);
            }
            pays(&all)
        })
    }

    /// Whether an older reduction lowers `c`'s cost for its target, so a tax for another target (Charix,
    /// Jubilant Skybonder) needs each target priced.
    pub(super) fn w3cd_older_by_target(&self, c: ObjId) -> bool {
        matches!(
            self.def_of(c).reduction,
            Some(
                Reduction::IfTargetsTapped(_)
                    | Reduction::IfTargetsItemTargetingYourCreaturePowerAtLeast(..)
                    | Reduction::LpPaIfTargetsBlueSpell(_)
            )
        )
    }

    /// Whether anything makes what `c` costs depend on its targets.
    pub(super) fn w3cd_any_by_target(&self, p: PlayerId, c: ObjId) -> bool {
        self.w3cd_older_by_target(c)
            || matches!(
                self.def_of(c).reduction,
                Some(Reduction::MoreIfTargetsSubtype(..))
            )
            || self.w3cd_priced_by_target(p, c)
            || self.targeted_tax_possible(p)
    }

    /// How many cards `p` can exile with delve for `c`, whose cost depends on its targets: asked before
    /// they're chosen (CR 702.66a), so each count is one some whole choice of targets can be paid for with.
    pub(super) fn w3cd_delve_counts(&self, p: PlayerId, c: ObjId, mode: CastMode) -> Vec<u8> {
        let item = StackItem {
            x: mode.x,
            alt: mode.alt,
            kicked: mode.kicked,
            flashback: mode.flashback,
            extra: mode.extra,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        // More than the generic mana can't be exiled; 20 is beyond what any targets add to it.
        let most = self.spell_cost(p, c, mode, &[]).generic.saturating_add(20);
        (0..=self.delve_available(p, c).min(most))
            .filter(|&n| self.w3cd_delve_works(&item, Vec::new(), n, false))
            .collect()
    }

    /// Whether `item` can be paid for with `n` cards exiled with delve, each of them paying for {1}, and
    /// these targets (`stop`: no more than these).
    fn w3cd_delve_works(&self, item: &StackItem, targets: Vec<Chosen>, n: u8, stop: bool) -> bool {
        let (p, c) = (item.controller, item.source);
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let (mut with, mut fewer) = (self.clone(), self.clone());
        with.obj_mut(c).delve = n;
        fewer.obj_mut(c).delve = n.saturating_sub(1);
        let price = |t: &[Chosen]| with.spell_cost(p, c, mode, t);
        let fits = |t: &[Chosen]| {
            n == 0
                || fewer.spell_cost(p, c, mode, t).mana_value() > with.spell_cost(p, c, mode, t).mana_value()
        };
        let exclude = with.harmonize_creature(c, mode);
        let pays = |cost: &ManaCost| with.can_pay_for(p, cost, exclude, pay_for_spell(c, mode.mode));
        if stop {
            return pays(&price(&targets)) && fits(&targets);
        }
        let none = Ability::new(Vec::new(), Vec::new());
        let ability = with.w3cd_spell_ability(c, mode).unwrap_or(&none);
        let less = |t: &[Chosen]| with.w3cd_spell_less(p, c, mode, t);
        let it = StackItem {
            targets,
            ..item.clone()
        };
        with.w3cd_find_targets(&it, ability, &price, &less, Some(&pays), Some(&fits))
            .is_some()
    }

    /// `Game::mode_affordable_now` for a spell whose cost depends on its targets: whether some legal
    /// targets leave it payable.
    pub(super) fn w3cd_affordable_for_targets(
        &self,
        p: PlayerId,
        c: ObjId,
        mode: CastMode,
        exclude: Option<ObjId>,
    ) -> bool {
        let price = |targets: &[Chosen]| {
            let mut cost = self.spell_cost(p, c, mode, targets);
            cost.generic = cost.generic.saturating_sub(self.delve_available(p, c));
            cost.generic = cost
                .generic
                .saturating_sub(self.lpc_blue_discount_available(p, c));
            cost.generic = cost
                .generic
                .saturating_sub(self.lppb_assist_available(p, c, cost.generic));
            cost
        };
        let none = Ability::new(Vec::new(), Vec::new());
        let ability = self.w3cd_spell_ability(c, mode).unwrap_or(&none);
        let item = StackItem {
            x: mode.x,
            alt: mode.alt,
            kicked: mode.kicked,
            flashback: mode.flashback,
            extra: mode.extra,
            mode: mode.mode,
            ..Game::casting(c, p)
        };
        let less = |t: &[Chosen]| self.w3cd_spell_less(p, c, mode, t);
        let pays = |cost: &ManaCost| self.can_pay_for(p, cost, exclude, pay_for_spell(c, mode.mode));
        self.w3cd_find_targets(&item, ability, &price, &less, Some(&pays), None)
            .is_some()
    }

    /// The ability the spell `c` has when cast in `mode`, an Omen half's included.
    fn w3cd_spell_ability(&self, c: ObjId, mode: CastMode) -> Option<&Ability> {
        if mode.mode == Some(OMEN_MODE) {
            return self.def_of(c).omen.as_ref().map(|o| &o.spell);
        }
        self.spell_ability_for(c, mode)
    }

    /// While choosing the spell `item`'s targets, when its cost depends on them: whether it can
    /// still be paid with `targets` as those chosen so far, whatever is chosen after them (CR
    /// 601.2c, 601.2f). With `stop`, those are all of them.
    fn w3cd_payable_with(&self, item: &StackItem, targets: Vec<Chosen>, stop: bool) -> bool {
        let mode = CastMode {
            x: item.x,
            alt: item.alt,
            kicked: item.kicked,
            flashback: item.flashback,
            extra: item.extra,
            mode: item.mode,
        };
        let (p, c) = (item.controller, item.source);
        if self.obj(c).delve > 0 {
            return self.w3cd_delve_works(item, targets, self.obj(c).delve, stop);
        }
        let price = |t: &[Chosen]| self.spell_cost(p, c, mode, t);
        let less = |t: &[Chosen]| self.w3cd_spell_less(p, c, mode, t);
        let exclude = self.harmonize_creature(c, mode);
        let pays = |cost: &ManaCost| self.can_pay_for(p, cost, exclude, pay_for_spell(c, mode.mode));
        if stop {
            return pays(&price(&targets));
        }
        let it = StackItem {
            targets,
            ..item.clone()
        };
        self.w3cd_find_targets(&it, self.ability_of(item), &price, &less, Some(&pays), None)
            .is_some()
    }

    /// `p` cast the spell `item`: "the next spell" changes it used are gone, and it counts for "the
    /// first ... each turn".
    pub(super) fn w3cd_spell_cast(&mut self, item: &StackItem) {
        if !self.w3cd.on {
            return;
        }
        let (p, turn) = (item.controller, self.turn);
        let mode = CastMode {
            alt: item.alt,
            mode: item.mode,
            ..CastMode::default()
        };
        let spell = self.w3cd_spell(item.source, mode);
        let mut changes = std::mem::take(&mut self.w3cd.turn_changes);
        changes.retain(|t| {
            t.turn == turn
                && !(t.next && t.player == p && self.w3cd_is(p, &spell, t.spells, t.source, &item.targets))
        });
        self.w3cd.turn_changes = changes;
        self.w3cd.casts.retain(|c| c.1 == turn);
        self.w3cd.casts.push((p, turn, spell));
    }
    // ---- Alternative costs ----

    /// The ways to cast `c`, whose own alternative cost is a lane D one: only while its condition
    /// holds, and one for each permanent that can be sacrificed for it (CR 118.9). The cost itself is
    /// `CardDef::alt_cost`, so nothing else is paid for it.
    pub(super) fn w3cd_alt_modes(&self, p: PlayerId, c: ObjId, v: &mut Vec<(Action, CastMode)>) {
        if !self.w3cd.alts {
            return;
        }
        let ext = &self.def_of(c).mana_ext.w3c_d;
        if ext.alt_if.is_none() && ext.alt_sacrifice.is_none() {
            return;
        }
        let allowed = ext.alt_if.is_none_or(|cond| self.w3cd_condition(p, cond, &[]));
        if allowed && ext.alt_sacrifice.is_none() {
            return;
        }
        v.retain(|(a, _)| !matches!(a, Action::CastAlternative(_)));
        let (true, Some(sub)) = (allowed, ext.alt_sacrifice) else {
            return;
        };
        for x in self.permanents(p) {
            if self.has_subtype(x, sub) && !self.cant_be_sacrificed(x) {
                v.push((Action::CastWith(c, x), Game::w3cd_alt_with(x)));
            }
        }
    }

    /// Whether casting `c` "with" a permanent is sacrificing it for a lane D alternative cost.
    pub(super) fn w3cd_alt_sacrifices(&self, c: ObjId) -> bool {
        self.w3cd.alts && self.def_of(c).mana_ext.w3c_d.alt_sacrifice.is_some()
    }

    pub(super) fn w3cd_alt_with(x: ObjId) -> CastMode {
        CastMode {
            alt: true,
            ..CastMode::with(x)
        }
    }

    // ---- Activated abilities ----

    /// Whether `a` of `source` is one of `abilities`, from the permanent `from`.
    fn w3cd_ability_is(
        &self,
        source: ObjId,
        a: &Activated,
        abilities: W3cDAbilities,
        from: ObjId,
        targets: &[Chosen],
    ) -> bool {
        // Suspend is scripted as a plot with its own effect.
        let special = a.plot || a.foretell;
        if let W3cDAbilities::Plotting = abilities {
            let suspend = a
                .ability
                .effects
                .iter()
                .any(|e| matches!(e, Effect::SuspendSource(_)));
            return a.plot && !suspend;
        }
        if special {
            return false;
        }
        let mana = a.ability.targets.is_empty() && a.ability.effects.iter().any(Game::adds_mana);
        match abilities {
            W3cDAbilities::NonMana => !mana,
            W3cDAbilities::Cycling => W3cDAbilityCost::is_cycling(self.def_of(source), a),
            W3cDAbilities::OfArtifacts => {
                self.obj(source).zone == Zone::Battlefield && self.types_of(source).artifact
            }
            W3cDAbilities::OfSubtypeTargetingSource(sub) => {
                self.obj(source).zone == Zone::Battlefield
                    && self.has_subtype(source, sub)
                    && targets.contains(&Chosen::Object(from, self.obj(from).zcc))
            }
            W3cDAbilities::OfGraveyardCards => self.obj(source).zone == Zone::Graveyard,
            W3cDAbilities::TargetsYour(sub) => {
                let you = self.obj(from).controller;
                targets.iter().any(|t| match *t {
                    Chosen::Object(x, _) => {
                        let o = self.obj(x);
                        o.zone == Zone::Battlefield && o.controller == you && self.has_subtype(x, sub)
                    }
                    Chosen::Player(_) => false,
                })
            }
            W3cDAbilities::EquipTargetingAttached => {
                self.obj(source).zone == Zone::Battlefield
                    && self.lpf_is_equip(source, a)
                    && self.w3cd_targets_attached(from, targets)
            }
            W3cDAbilities::FirstTargetingYourCreature => {
                let you = self.obj(from).controller;
                self.w4c_reduce_first(you) && self.w4c_reduce_own_creature(you, targets)
            }
            W3cDAbilities::Plotting => false,
        }
    }

    /// The permanents' changes to what `a` of `source` costs `p` with these targets, as (change,
    /// amount).
    fn w3cd_ability_statics(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        targets: &[Chosen],
    ) -> Vec<(W3cDAbilityCost, u32)> {
        let mut v = Vec::new();
        for &x in &self.battlefield {
            let costs = &self.def_of(x).mana_ext.w3c_d.ability_costs;
            if costs.is_empty() || self.lost_abilities(x) {
                continue;
            }
            let you = self.obj(x).controller == p;
            for c in costs {
                let whose = match c.whose {
                    W3cDWhose::You => you,
                    W3cDWhose::Opponents => !you,
                    W3cDWhose::Anyone => true,
                };
                if whose && self.w3cd_ability_is(source, a, c.abilities, x, targets) {
                    v.push((*c, self.w3cd_amount(p, c.amount, x, targets)));
                }
            }
        }
        v
    }

    fn w3cd_ability_increase(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        mut cost: ManaCost,
        targets: &[Chosen],
    ) -> ManaCost {
        for (c, n) in self.w3cd_ability_statics(p, source, a, targets) {
            if c.more {
                cost.generic = (cost.generic as u32 + n).min(255) as u8;
            }
        }
        cost
    }

    /// CR 601.2f, 602.2b: the player may apply reductions in any order, so the ones that keep one mana
    /// come first.
    fn w3cd_ability_reduce(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        mut cost: ManaCost,
        targets: &[Chosen],
    ) -> ManaCost {
        let (mut keeps, mut less) = (0u32, 0u32);
        for (c, n) in self.w3cd_ability_statics(p, source, a, targets) {
            if c.more {
                continue;
            }
            let sum = if c.keeps_one { &mut keeps } else { &mut less };
            *sum = sum.saturating_add(n);
        }
        if let Some(amount) = a.w3c_d_less {
            less = less.saturating_add(self.w3cd_amount(p, amount, source, targets));
        }
        let room = cost.mana_value().saturating_sub(1);
        cost.generic -= keeps.min(room).min(cost.generic as u32) as u8;
        cost.generic -= less.min(cost.generic as u32) as u8;
        cost
    }

    /// Whether what `a` costs `p` depends on its targets.
    fn w3cd_ability_priced_by_target(&self, a: &Activated) -> bool {
        self.w3cd.abilities
            && !a.ability.targets.is_empty()
            && (a.w3c_d_less.is_some_and(W3cDAmount::by_target)
                || self.battlefield.iter().any(|&x| {
                    self.def_of(x).mana_ext.w3c_d.ability_costs.iter().any(|c| {
                        matches!(
                            c.abilities,
                            W3cDAbilities::OfSubtypeTargetingSource(_)
                                | W3cDAbilities::TargetsYour(_)
                                | W3cDAbilities::FirstTargetingYourCreature
                                | W3cDAbilities::EquipTargetingAttached
                        ) || c.amount.by_target()
                    })
                }))
    }

    /// The targets `a` of `source` is priced with: those chosen, while it's being paid for; before
    /// that, the cheapest legal ones (whether it can be activated at all).
    fn w3cd_ability_targets(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        cost: &ManaCost,
    ) -> Vec<Chosen> {
        let attached = |x: ObjId| {
            let z = self.obj(source).zcc;
            self.obj(x).attached_to == Some((source, z))
        };
        if let Some((s, t)) = &self.w3cd.paying {
            if *s == source || attached(*s) {
                return t.clone(); // an Aura's or Equipment's granted ability is the creature's
            }
        }
        if !self.w3cd_ability_priced_by_target(a) {
            return Vec::new();
        }
        let number = |x: ObjId| {
            let own = self.def_of(x).activated.len();
            let n = own + self.kept_activated(x).count() + self.borrowed_activated(x).count();
            (0..n).find(|&n| self.activated_of(x, n) == a)
        };
        let found = std::iter::once(source)
            .chain(self.battlefield.iter().copied().filter(|&x| attached(x)))
            .find_map(|x| number(x).map(|n| (x, StackKind::Activated(n))))
            .or_else(|| {
                let list = self.loyalty_list(source);
                let n = list.iter().position(|(_, l)| *l == a.ability)?;
                Some((source, StackKind::Loyalty(n)))
            });
        let Some((id, kind)) = found else {
            return Vec::new();
        };
        let item = StackItem {
            kind,
            ..Game::casting(id, p)
        };
        let price = |t: &[Chosen]| {
            let c = self.w3cd_ability_increase(p, source, a, *cost, t);
            self.w3cd_ability_reduce(p, source, a, c, t)
        };
        let less = |t: &[Chosen]| self.w3cd_ability_off(p, source, a, t);
        self.w3cd_find_targets(&item, &a.ability, &price, &less, None, None)
            .unwrap_or_default()
    }

    /// `Game::s13_ability_cost`: lane D's increases.
    pub(super) fn w3cd_ability_more(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        cost: ManaCost,
    ) -> ManaCost {
        if !self.w3cd.abilities {
            return cost;
        }
        let targets = self.w3cd_ability_targets(p, source, a, &cost);
        self.w3cd_ability_increase(p, source, a, cost, &targets)
    }

    /// `Game::s13_ability_cost`: lane D's reductions, after every increase.
    pub(super) fn w3cd_ability_less(
        &self,
        p: PlayerId,
        source: ObjId,
        a: &Activated,
        cost: ManaCost,
    ) -> ManaCost {
        if !self.w3cd.abilities {
            return cost;
        }
        let targets = self.w3cd_ability_targets(p, source, a, &cost);
        self.w3cd_ability_reduce(p, source, a, cost, &targets)
    }

    /// The targets of the ability about to be paid for (a loyalty ability's tax is paid now).
    pub(super) fn w3cd_note_ability_targets(&mut self, item: &StackItem) {
        // A triggered ability comes here too, but nothing is paid for it.
        if !self.w3cd.abilities || !matches!(item.kind, StackKind::Activated(_) | StackKind::Loyalty(_)) {
            return;
        }
        self.w3cd.paying = Some((item.source, item.targets.clone()));
        self.w4c_reduce_paying(item);
        if let StackKind::Loyalty(n) = item.kind {
            self.w3cd_pay_loyalty_tax(item.controller, item.source, n);
        }
    }

    pub(super) fn w3cd_ability_paid(&mut self) {
        self.w3cd.paying = None;
        self.w4c_reduce_paid();
    }

    /// Whether `p` can pay for ability `n` of `id` with this victim, X and (if chosen) these targets.
    fn w3cd_ability_payable(
        &self,
        p: PlayerId,
        id: ObjId,
        n: usize,
        victim: Option<ObjId>,
        x: u8,
        targets: Option<Vec<Chosen>>,
    ) -> bool {
        let a = self.activated_of(id, n);
        let bill = |g: &Game| {
            let (cost, exclude, source, life) = g.activation_bill(p, id, a, victim, x, None);
            g.players[p].life >= life && g.can_pay_for(p, &cost, exclude, PayFor::Ability(source))
        };
        let Some(targets) = targets else {
            // An equip cost some other creature lowers too (`Game::lpf_equip_cost`) is priced here with
            // the best of each: then one creature has to be enough.
            let equip = self.lpf_is_equip(id, a) && self.lpf_equip_cost_by_target(p);
            if !bill(self) || !equip || !self.w3cd_ability_priced_by_target(a) {
                return bill(self);
            }
            let item = StackItem {
                kind: StackKind::Activated(n),
                ..Game::casting(id, p)
            };
            return a.ability.targets.first().is_none_or(|f| {
                self.candidates(f, p).into_iter().any(|t| match t {
                    Target::Object(c) if self.slot_ok(&item, f, t) => {
                        let one = vec![Chosen::Object(c, self.obj(c).zcc)];
                        self.w3cd_ability_payable(p, id, n, victim, x, Some(one))
                    }
                    _ => false,
                })
            });
        };
        let mut h = self.clone();
        h.lpf.equip_target = match targets.first() {
            Some(&Chosen::Object(t, _)) => Some(t),
            _ => None,
        };
        h.w3cd.paying = Some((id, targets));
        bill(&h)
    }

    /// `w3cd_target_options` for an activated ability.
    fn w3cd_ability_target_options(&self, c: &Choosing, options: &mut Vec<Target>, can_stop: bool) -> bool {
        let (p, id) = (c.item.controller, c.item.source);
        let loyalty;
        let (a, pay) = match (c.item.kind, c.pay) {
            (StackKind::Activated(n), Some((_, victim))) => (self.activated_of(id, n), Some((n, victim))),
            (StackKind::Loyalty(_), _) if c.loyalty.is_some() => {
                loyalty = Activated {
                    ability: self.ability_of(&c.item).clone(),
                    ..Activated::default()
                };
                (&loyalty, None)
            }
            _ => return can_stop,
        };
        if !self.w3cd_ability_priced_by_target(a) {
            return can_stop;
        }
        let price = |t: &[Chosen]| {
            let cost = self.w3cd_ability_increase(p, id, a, a.mana, t);
            self.w3cd_ability_reduce(p, id, a, cost, t)
        };
        let less = |t: &[Chosen]| self.w3cd_ability_off(p, id, a, t);
        let payable = |t: Vec<Chosen>| match pay {
            Some((n, victim)) => self.w3cd_ability_payable(p, id, n, victim, c.item.x, Some(t)),
            None => self.can_pay_for(p, &price(&t), None, PayFor::Ability(id)),
        };
        options.retain(|&t| {
            let mut it = c.item.clone();
            it.targets.push(match t {
                Target::Player(q) => Chosen::Player(q),
                Target::Object(x) => Chosen::Object(x, self.obj(x).zcc),
            });
            self.w3cd_find_targets(&it, &a.ability, &price, &less, None, None)
                .is_some_and(payable)
        });
        can_stop && payable(c.item.targets.clone())
    }

    /// `p`'s offers to activate abilities, with lane D's changes to their costs: those `v` priced
    /// without them (the ones that name a cost's object, or X) that can't be paid for go, larger X's
    /// that can come in, and a tax on loyalty abilities counts.
    pub(super) fn w3cd_ability_actions(&self, p: PlayerId, v: &mut Vec<Action>) {
        if !self.w3cd.abilities {
            return;
        }
        let own = |id: ObjId, n: usize| !self.obj(id).face_down && n < self.def_of(id).activated.len();
        v.retain(|a| match *a {
            Action::Activate(id, n) if own(id, n) => self.w3cd_ability_payable(p, id, n, None, 0, None),
            Action::ActivateWith(id, n, c) if own(id, n) => {
                self.w3cd_ability_payable(p, id, n, Some(c), 0, None)
            }
            Action::ActivateX { id, n, victim, x } if own(id, n) => {
                self.w3cd_ability_payable(p, id, n, victim, x, None)
            }
            Action::Loyalty(id, n) => {
                let tax = self.w3cd_loyalty_tax(p, id, n);
                tax.generic == 0 || self.can_pay_for(p, &tax, None, PayFor::Ability(id))
            }
            _ => true,
        });
        // {X} in the cost: the X's the mana alone doesn't reach.
        let mut last: Vec<(ObjId, usize, Option<ObjId>, u8)> = Vec::new();
        for a in v.iter() {
            if let Action::ActivateX { id, n, victim, x } = *a {
                match last.iter_mut().find(|e| (e.0, e.1, e.2) == (id, n, victim)) {
                    Some(e) => e.3 = e.3.max(x),
                    None => last.push((id, n, victim, x)),
                }
            }
        }
        for (id, n, victim, top) in last {
            let a = self.activated_of(id, n);
            let ab = &a.ability;
            if !own(id, n) || a.mana.x == 0 || a.life_x {
                continue;
            }
            for x in top + 1..=30 {
                if !self.w3cd_ability_payable(p, id, n, victim, x, None) {
                    break;
                }
                let item = StackItem {
                    kind: StackKind::Activated(n),
                    x,
                    ..Game::casting(id, p)
                };
                let enough = !ab.targets_exactly_x
                    || self
                        .candidates(&ab.targets[0], p)
                        .into_iter()
                        .filter(|&t| self.slot_ok(&item, &ab.targets[0], t))
                        .count()
                        >= x as usize;
                if enough && (ab.targets_exactly_x || self.trigger_can_target(&item, ab)) {
                    v.push(Action::ActivateX { id, n, victim, x });
                }
            }
        }
    }

    /// What loyalty ability `n` of `id` costs `p` in mana (they're activated abilities, CR 606.2): at
    /// the targets chosen, or the cheapest.
    fn w3cd_loyalty_tax(&self, p: PlayerId, id: ObjId, n: usize) -> ManaCost {
        let Some((_, ability)) = self.loyalty_list(id).into_iter().nth(n) else {
            return ManaCost::default();
        };
        let a = Activated {
            ability,
            ..Activated::default()
        };
        self.w3cd_ability_more(p, id, &a, ManaCost::default())
    }

    pub(super) fn w3cd_pay_loyalty_tax(&mut self, p: PlayerId, id: ObjId, n: usize) {
        if !self.w3cd.abilities {
            return;
        }
        let tax = self.w3cd_loyalty_tax(p, id, n);
        self.w3cd_ability_paid();
        if tax.generic > 0 {
            self.pay_mana_for(p, &tax, None, PayFor::Ability(id));
        }
    }
}

impl W3cDAbilityCost {
    /// Whether an activated ability is cycling or typecycling (CR 702.29): [`Activated::cycling`].
    pub fn is_cycling(_card: &CardDef, a: &Activated) -> bool {
        a.cycling
    }
}
