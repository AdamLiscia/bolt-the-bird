//! Push 4 core, lane restrict: rules on attacking, blocking, casting and drawing.
//!
//! One rule is a [`W4cRestrictRule`]. A permanent has it as a static ability ([`W4cRestrictExt::rules`], each
//! with a [`W4cRestrictWhen`]), or an effect makes it for a while ([`W4cRestrictEffect::Rule`], with a
//! [`W4cRestrictUntil`]). Such an effect changes the rules of the game, so it also covers creatures that
//! weren't there yet (CR 611.2c). "You" is the permanent's controller, or the effect's.
//!
//! - Restrictions (CR 508.1c, 509.1b): `CantAttack`, `CantAttackAlone`, `CantBlock`,
//!   `CantBeBlockedBy` (skulk and horsemanship are keywords here), `BlockersAtMost`,
//!   `BlockedByAllOrNone`, `AttackTax`. Read by `attack_candidates`, `can_block`, `min_blockers`
//!   and `attack_tax`.
//! - Requirements (CR 508.1d, 509.1c): `MustAttack` (with a [`W4cRestrictGoal`]), `MustBlock`,
//!   `AllMustBlock`. While one is live, `Game::w4rs_attack_actions` / `Game::w4rs_block_actions` list
//!   the declarations: a requirement never overrides a restriction, and nobody has to pay to meet
//!   one.
//! - `BlocksExtra`: a blocker of several attackers divides its damage (CR 510.1d;
//!   [`W4cRestrictAsk::BlockerDamage`]).
//! - Casting, drawing and the rest: `CantCast`, `DrawAtMost`, `CreaturesStayInGraveyards`,
//!   `NoLegendRule`, `CantBeYourOpponentsTarget`.
//!
//! Everything is behind [`W4cRestrictState::on`], set only by a card def with one of these pieces
//! or by one of these effects, so a game without these cards runs exactly as before.

use super::*;

// Lane restrict2: more of these rules. A child module, so it reads this one's private parts.
#[path = "w4c_restrict2.rs"]
pub mod w4c_restrict2;
use w4c_restrict2::W4cRestrict2Effect;
// Lane fight2: more again.
#[path = "w4c_fight2.rs"]
pub mod w4c_fight2;
use w4c_fight2::W4cFight2Effect;

/// Creatures (or other objects) a rule is about: whose, and which of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cRestrictWho {
    pub whose: W4cRestrictWhose,
    pub which: W4cRestrictWhich,
}

impl W4cRestrictWho {
    pub const THIS: W4cRestrictWho = W4cRestrictWho::all(W4cRestrictWhose::This);
    pub const YOURS: W4cRestrictWho = W4cRestrictWho::all(W4cRestrictWhose::Yours);
    pub const OPPONENTS: W4cRestrictWho = W4cRestrictWho::all(W4cRestrictWhose::Opponents);
    pub const ANYONES: W4cRestrictWho = W4cRestrictWho::all(W4cRestrictWhose::Anyone);

    pub const fn all(whose: W4cRestrictWhose) -> W4cRestrictWho {
        W4cRestrictWho {
            whose,
            which: W4cRestrictWhich::Any,
        }
    }

    pub const fn that(whose: W4cRestrictWhose, which: W4cRestrictWhich) -> W4cRestrictWho {
        W4cRestrictWho { whose, which }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictWhose {
    /// The source; for an effect's rule, the object it was made about ([`W4cRestrictOn`]).
    This,
    Yours,
    /// Yours, except the source.
    OtherYours,
    Opponents,
    Anyone,
    /// This player's.
    Player(u8),
    /// Enchanted by an Aura you control (Eriette of the Charmed Apple).
    EnchantedByYourAura,
    /// The creature the source is attached to.
    Attached,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictWhich {
    Any,
    PowerAtLeast(i32),
    /// Power greater than the number of cards in your hand (Ensnaring Bridge).
    PowerAboveYourHand,
    /// With a counter of any kind.
    WithCounter,
    Subtype(&'static str),
    Flying,
    Token,
    Creature,
    /// Controlled by a player who cast a spell this turn (Angelic Arbiter).
    ControllerCastSpell,
    PowerAtMost(i32),
    /// This color, WUBRG index.
    Color(u8),
    With(Keywords),
    /// With this name.
    Named(&'static str),
    /// With none of these keywords ("without flying or reach").
    WithNone(Keywords),
}

/// The creatures a [`W4cRestrictRule::CantBeBlockedBy`] keeps from blocking.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictBlockers {
    Any,
    PowerAtLeast(i32),
    PowerAtMost(i32),
    /// Creatures without this keyword ("except by creatures with haste").
    Without(Keywords),
    /// Creatures with this keyword (Wall Crawl: defender).
    With(Keywords),
    /// Creatures your opponents control.
    YourOpponents,
    /// This color, WUBRG index.
    Color(u8),
    Subtype(&'static str),
    /// Creatures that aren't artifacts ("except by artifact creatures").
    NotArtifact,
    /// Any creature, as long as defending player controls a permanent with this subtype (landwalk).
    AnyIfDefenderControls(&'static str),
    /// Any creature, unless the attacker attacks its owner or a permanent its owner controls (Become
    /// the Pilot).
    AnyUnlessAttackingItsOwner,
    /// "Except by Spirits".
    NotSubtype(&'static str),
    /// Creatures the monarch controls (Azure Fleet Admiral).
    TheMonarchs,
    /// Any creature, as long as defending player controls the most creatures or is tied for the most
    /// (Hooded Horror).
    AnyIfDefenderHasMost,
}

/// Whom a [`W4cRestrictRule::CantAttack`] or [`W4cRestrictRule::CantBlock`] protects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictWhom {
    Anyone,
    /// You and planeswalkers you control; for blocks, creatures you control.
    You,
}

/// What a [`W4cRestrictRule::MustAttack`] requires.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictGoal {
    /// Attack.
    Any,
    /// Attack a player other than you.
    NotYou,
    /// Attack an opponent with the most life among your opponents.
    MostLifeOpponent,
    /// Attack the planeswalker the rule comes from.
    Source,
    /// Attack this player ([`W4cRestrictEffect::TokensAttackEachOpponent`]).
    Player(u8),
    /// Attack "that player", the one the trigger is about: only in an effect, which makes it `Player`.
    ThatPlayer,
    /// Attack the player in this target slot: only in an effect, which makes it `Player`.
    SlotPlayer(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictPlayers {
    Each,
    YourOpponents,
    /// Each opponent who attacked with a creature this turn (Angelic Arbiter).
    OpponentsWhoAttacked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictSpells {
    Any,
    FromGraveyards,
    /// With the same name as the card exiled with the source (Exclusion Ritual).
    NamedAsExiled,
}

/// One rule (see the module's head).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictRule {
    CantAttack(W4cRestrictWho, W4cRestrictWhom),
    CantAttackAlone(W4cRestrictWho),
    MustAttack(W4cRestrictWho, W4cRestrictGoal),
    /// "Can attack players who attacked you during their last turn as though it didn't have
    /// defender." (Weathered Sentinels)
    AttacksPastDefenderWhoAttackedYou,
    /// "Creatures can't attack you unless their controller pays {N} for each of those creatures."
    AttackTax(u8),
    CantBlock(W4cRestrictWho, W4cRestrictWhom),
    /// "Can block only creatures with flying."
    BlocksOnlyFliers(W4cRestrictWho),
    CantBeBlockedBy(W4cRestrictWho, W4cRestrictBlockers),
    /// Skulk (CR 702.118): can't be blocked by creatures with greater power.
    Skulk(W4cRestrictWho),
    /// Horsemanship (CR 702.31): can't be blocked except by creatures with horsemanship.
    Horsemanship(W4cRestrictWho),
    BlockersAtMost(W4cRestrictWho, u8),
    /// "Can't be blocked unless all creatures defending player controls block it."
    BlockedByAllOrNone(W4cRestrictWho),
    /// "All creatures able to block [it] do so."
    AllMustBlock(W4cRestrictWho),
    /// "Block this turn if able."
    MustBlock(W4cRestrictWho),
    /// "You choose how your opponents' creatures block." (Brutal Hordechief)
    YouChooseOpponentsBlocks,
    BlocksExtra(W4cRestrictWho, u8),
    DrawAtMost(W4cRestrictPlayers, u32),
    CantCast(W4cRestrictPlayers, W4cRestrictSpells),
    /// "Creature cards in graveyards can't enter the battlefield."
    CreaturesStayInGraveyards,
    NoLegendRule(W4cRestrictWho),
    /// "Can't be the target of spells or abilities your opponents control."
    CantBeYourOpponentsTarget(W4cRestrictWho),
    /// "[These] can't block [those]."
    CantBlockThese(W4cRestrictWho, W4cRestrictWho),
    /// "Can't attack its owner": planeswalkers its owner controls can still be attacked.
    CantAttackOwner(W4cRestrictWho),
    /// "Can't attack that player": their planeswalkers can still be attacked.
    CantAttackPlayer(W4cRestrictWho, u8),
    /// "Creatures can't attack planeswalkers you control unless their controller pays {n} for each".
    AttackTaxWalkers(u8),
    /// "Can't attack you or planeswalkers you control unless its controller pays {1} for each counter
    /// on it" (Nils).
    AttackTaxPerCounter(W4cRestrictWho),
    /// "Each player may attack only the nearest opponent" to the left, or to the right (`true`), "and
    /// planeswalkers controlled by that opponent."
    AttackNearestOnly(bool),
    /// "Must be blocked by exactly one creature if able."
    BlockedByExactlyOne(W4cRestrictWho),
    /// "Can't attack unless defending player controls" a permanent with this subtype.
    NeedsDefenderToControl(W4cRestrictWho, &'static str),
    /// "Must attack with at least one creature each combat if able."
    OneMustAttack(W4cRestrictPlayers),
    /// "Can attack as though it didn't have defender."
    IgnoresDefender(W4cRestrictWho),
    /// "Assigns combat damage equal to its toughness rather than its power."
    AssignsByToughness(W4cRestrictWho),
}

/// When a permanent's rule applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictWhen {
    Always,
    If(W4cRestrictHolds),
    Unless(W4cRestrictHolds),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictHolds {
    /// You control another creature with power N or greater.
    AnotherWithPower(i32),
    /// You control this many creatures or more (the source too).
    CreaturesAtLeast(u8),
    /// You control a 1/1 creature.
    ControlOneOne,
    /// The source's power is N or greater.
    PowerAtLeast(i32),
    /// There are N or more cards with this subtype in your graveyard.
    InYourGraveyard(&'static str, u8),
    /// You control a creature with this name.
    ControlNamed(&'static str),
    /// You've drawn N or more cards this turn.
    DrewThisTurn(u32),
    /// The source is attached to a creature.
    AttachedToCreature,
    YourTurn,
    /// The source is attached to a creature and it's your turn (Conqueror's Flail).
    AttachedOnYourTurn,
    DuringCombat,
}

/// A card's lane pieces (see [`crate::card::ManaExt::w4c_restrict`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cRestrictExt {
    /// The permanent's static abilities.
    pub rules: Vec<(W4cRestrictWhen, W4cRestrictRule)>,
    /// The card makes such rules as it resolves, or has a trigger only this lane fires.
    pub effects: bool,
    /// "Where X is the number of [subtype]s you control as you activate this ability": which ability.
    pub activation_x: Option<(u8, &'static str)>,
    /// "Cast this spell only before combat or during combat before blockers are declared."
    pub cast_before_blocks: bool,
}

/// The object an effect's rule is about ([`W4cRestrictWhose::This`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictOn {
    Nothing,
    Source,
    Slot(u8),
    /// The creature one of lane restrict2's triggers is about.
    EventCreature,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictUntil {
    EndOfTurn,
    YourNextTurn,
    /// During the next turn of the player in this slot.
    TargetsNextTurn(u8),
    /// For as long as you control the source.
    YouControlSource,
    EndOfYourNextTurn,
}

/// The lane's effects ([`Effect::LaneW4cRestrict`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictEffect {
    /// Makes the rule for a while.
    Rule {
        rule: W4cRestrictRule,
        on: W4cRestrictOn,
        until: W4cRestrictUntil,
    },
    /// The active player searches their library for a card, puts it into their hand, then shuffles
    /// (Mornsong Aria).
    ActivePlayerSearches,
    /// Exiles the target; it's "the exiled card" of the source from now on.
    ExileWithSource(u8),
    /// "For each opponent, create N [tokens] that attack that opponent this turn if able. They gain
    /// haste until end of turn."
    TokensAttackEachOpponent { def: usize, n: u8 },
    /// "Defending player loses N life", the player the creature in `extra` attacks (CR 508.5).
    DefenderOfExtraLoses(i32),
    /// Prevent all damage that would be dealt to the source this turn (Gideon Jura).
    PreventDamageToSource,
    /// Lane restrict2's effects (game/w4c_restrict2.rs).
    Two(W4cRestrict2Effect),
    /// Lane fight2's effects (game/w4c_fight2.rs).
    Fight2(W4cFight2Effect),
}

/// What `LpPbWhy::W4cRestrictPick` asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cRestrictAsk {
    /// CR 510.1d: the source blocks several creatures. `Amount(n)`: n of its combat damage goes to
    /// the attacker [`Game::w4rs_damage_to`] names; the last one gets the rest.
    BlockerDamage,
    /// `Mode(kind)`: the kind of counter (`Game::w3ch_counters`' number) that moves off `source`.
    CounterToMove,
    /// "Choose any number of creatures" (Berserker's Frenzy): `Pick` one more, or `No` to stop.
    CreaturesToBlock,
    /// "Choose left or right" (Teyo): `Yes` is left (the next player in turn order), `No` right.
    LeftOrRight,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum W4cRestrictEnds {
    Turn(u32),
    NextTurnOf(PlayerId),
    DuringNextTurnOf(PlayerId),
    WhileYouControlSource,
    /// Until the end of this player's next turn: live already.
    ThroughNextTurnOf(PlayerId),
    /// Its creature's controller's next combat phase: not live until that begins and makes it `Combat`.
    NextCombat,
    /// That combat of that turn (`Game::combats_this_turn`).
    Combat(u32, u8),
}

/// A rule an effect made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct W4cRestrictTurnRule {
    rule: W4cRestrictRule,
    source: (ObjId, u32),
    p: PlayerId,
    object: Option<(ObjId, u32)>,
    ends: W4cRestrictEnds,
    /// Odric's choice of blocks was already made for this combat (turn, combat): this rule is newer.
    after_odric: Option<(u32, u8)>,
}

/// A rule in force: a static ability's or an effect's.
#[derive(Clone, Copy, Debug)]
struct W4cRestrictLive {
    rule: W4cRestrictRule,
    source: ObjId,
    source_zcc: u32,
    p: PlayerId,
    object: Option<(ObjId, u32)>,
    after_odric: Option<(u32, u8)>,
}

/// Blockers dividing their combat damage in one damage step.
#[derive(Clone, Debug, Default)]
struct W4cRestrictSplit {
    /// Each blocker still to divide: its damage left, and the attackers it blocks still to be given
    /// some.
    todo: Vec<(ObjId, i32, Vec<ObjId>)>,
    /// (blocker, attacker, damage).
    done: Vec<(ObjId, ObjId, i32)>,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cRestrictState {
    /// A card with one of the lane's pieces is in the game, or an effect made a rule (never cleared).
    pub on: bool,
    turn_rules: Vec<W4cRestrictTurnRule>,
    /// (source, its zcc, the card exiled with it, its zcc in exile).
    exiled: Vec<(ObjId, u32, ObjId, u32)>,
    split: Option<W4cRestrictSplit>,
    /// (blocker, its zcc, attacker, its zcc, turn): it blocks that attacker this turn if able.
    pairs: Vec<(ObjId, u32, ObjId, u32, u32)>,
    /// Whose counter moves from where to where, while its kind is asked.
    moving: Option<(PlayerId, ObjId, ObjId)>,
    /// Who may draw a card, and how many they had drawn this turn before.
    asked_draw: Option<(PlayerId, u32)>,
    /// Who picks creatures that block if able, for which spell, and those picked (Berserker's Frenzy).
    picking: Option<(PlayerId, ObjId, Vec<ObjId>)>,
    /// Who chooses left or right, for which source and its zcc.
    turning: Option<(PlayerId, ObjId, u32)>,
    /// The player each Aura enchanted as it last left the battlefield.
    enchanted: Vec<(ObjId, PlayerId)>,
    /// (creature, its zcc, who can't sacrifice it, on which turn).
    kept: Vec<(ObjId, u32, PlayerId, u32)>,
}

/// One way for a creature to attack.
#[derive(Clone, Copy, Debug)]
struct W4cRestrictAttack {
    c: ObjId,
    action: Action,
    free: bool,
    score: u32,
}

/// A defending player's blocks to work out (CR 509.1b-c).
#[derive(Clone, Debug, Default)]
struct W4cRestrictBlocks {
    /// (creature, how many it can block, its "blocks if able" requirements).
    blockers: Vec<(ObjId, i64, i64)>,
    /// (attacker, fewest blockers, most blockers, its "must be blocked" requirements).
    attackers: Vec<(ObjId, i64, i64, i64)>,
    /// Each attacker's "must be blocked by exactly one creature" requirements.
    exact: Vec<i64>,
    /// (blocker, attacker, "blocks it if able" requirements).
    edges: Vec<(usize, usize, i64)>,
    /// The most creatures that can block (Silent Arbiter, Mirri).
    most: Option<usize>,
}

/// Bigger than any sum of requirements: a block that must be in the answer.
const FIXED: i64 = 1 << 40;
/// Bigger than any sum of requirements, for the blockers a blocked attacker needs.
const NEEDED: i64 = 1 << 20;
/// How many partial answers the block solver looks at before it settles for its best.
const MAX_BLOCK_NODES: u32 = 512;

impl W4cRestrictRule {
    fn is_draw(self) -> bool {
        matches!(self, W4cRestrictRule::DrawAtMost(..))
    }
}

// ---------------------------------------------------------------- the rules in force

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4rs_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let e = &f.mana_ext.w4c_restrict;
            self.w4rs.on |= e.effects || !e.rules.is_empty();
        }
    }

    /// The rules in force that `want` picks, statics in battlefield order, then effects.
    fn w4rs_rules(&self, want: impl Fn(W4cRestrictRule) -> bool) -> Vec<W4cRestrictLive> {
        let mut v = Vec::new();
        for &x in &self.battlefield {
            let rules = &self.def_of(x).mana_ext.w4c_restrict.rules;
            if rules.is_empty() || !rules.iter().any(|r| want(r.1)) || self.lost_abilities(x) {
                continue;
            }
            for &(when, rule) in rules {
                if want(rule) && self.w4rs_when(when, x) {
                    v.push(W4cRestrictLive {
                        rule,
                        source: x,
                        source_zcc: self.obj(x).zcc,
                        p: self.obj(x).controller,
                        object: None,
                        after_odric: None,
                    });
                }
            }
        }
        for t in &self.w4rs.turn_rules {
            let live = match t.ends {
                W4cRestrictEnds::Turn(n) => n == self.turn,
                W4cRestrictEnds::NextTurnOf(_) => true,
                W4cRestrictEnds::DuringNextTurnOf(_) => false,
                W4cRestrictEnds::WhileYouControlSource => self.w4rs_still_controls(t),
                W4cRestrictEnds::ThroughNextTurnOf(_) => true,
                W4cRestrictEnds::NextCombat => false,
                W4cRestrictEnds::Combat(n, k) => (n, k) == (self.turn, self.combats_this_turn),
            };
            if live && want(t.rule) {
                v.push(W4cRestrictLive {
                    rule: t.rule,
                    source: t.source.0,
                    source_zcc: t.source.1,
                    p: t.p,
                    object: t.object,
                    after_odric: t.after_odric,
                });
            }
        }
        v
    }

    fn w4rs_still_controls(&self, t: &W4cRestrictTurnRule) -> bool {
        let o = self.obj(t.source.0);
        o.zone == Zone::Battlefield && o.zcc == t.source.1 && o.controller == t.p
    }

    fn w4rs_when(&self, when: W4cRestrictWhen, x: ObjId) -> bool {
        match when {
            W4cRestrictWhen::Always => true,
            W4cRestrictWhen::If(h) => self.w4rs_holds(h, x),
            W4cRestrictWhen::Unless(h) => !self.w4rs_holds(h, x),
        }
    }

    fn w4rs_holds(&self, h: W4cRestrictHolds, x: ObjId) -> bool {
        let p = self.obj(x).controller;
        match h {
            W4cRestrictHolds::AnotherWithPower(n) => self.creatures(p).any(|c| c != x && self.power(c) >= n),
            W4cRestrictHolds::CreaturesAtLeast(n) => self.creatures(p).count() >= n as usize,
            W4cRestrictHolds::ControlOneOne => self
                .creatures(p)
                .any(|c| self.power(c) == 1 && self.toughness(c) == 1),
            W4cRestrictHolds::PowerAtLeast(n) => self.power(x) >= n,
            W4cRestrictHolds::InYourGraveyard(sub, n) => {
                self.players[p]
                    .graveyard
                    .iter()
                    .filter(|&&c| self.has_subtype(c, sub))
                    .count()
                    >= n as usize
            }
            W4cRestrictHolds::ControlNamed(name) => self.creatures(p).any(|c| self.name_of(c) == name),
            W4cRestrictHolds::DrewThisTurn(n) => self.draws_this_turn[p] >= n,
            W4cRestrictHolds::AttachedToCreature => self.w4rs_attached(x),
            W4cRestrictHolds::YourTurn => self.active == p,
            W4cRestrictHolds::AttachedOnYourTurn => self.active == p && self.w4rs_attached(x),
            W4cRestrictHolds::DuringCombat => self.w4rs2_in_combat_phase(),
        }
    }

    fn w4rs_attached(&self, x: ObjId) -> bool {
        self.obj(x).attached_to.is_some_and(|(c, z)| {
            let o = self.obj(c);
            o.zcc == z && o.zone == Zone::Battlefield && self.types_of(c).creature
        })
    }

    /// Whether rule `r` is about `id`, as `who` says.
    fn w4rs_in(&self, r: &W4cRestrictLive, who: W4cRestrictWho, id: ObjId) -> bool {
        let o = self.obj(id);
        let whose = match who.whose {
            W4cRestrictWhose::This => match r.object {
                Some((x, z)) => x == id && o.zcc == z,
                None => r.source == id && o.zcc == r.source_zcc,
            },
            W4cRestrictWhose::Yours => o.controller == r.p,
            W4cRestrictWhose::OtherYours => o.controller == r.p && id != r.source,
            W4cRestrictWhose::Opponents => o.controller != r.p,
            W4cRestrictWhose::Anyone => true,
            W4cRestrictWhose::Player(q) => o.controller == q as PlayerId,
            W4cRestrictWhose::Attached => self.obj(r.source).attached_to == Some((id, o.zcc)),
            W4cRestrictWhose::EnchantedByYourAura => self
                .permanents(r.p)
                .any(|a| self.obj(a).attached_to == Some((id, o.zcc)) && self.has_subtype(a, "Aura")),
        };
        whose
            && match who.which {
                W4cRestrictWhich::Any => true,
                W4cRestrictWhich::PowerAtLeast(n) => self.power(id) >= n,
                W4cRestrictWhich::PowerAboveYourHand => self.power(id) > self.players[r.p].hand.len() as i32,
                W4cRestrictWhich::WithCounter => self.w4rs_has_counter(id),
                W4cRestrictWhich::Subtype(sub) => self.has_subtype(id, sub),
                W4cRestrictWhich::Flying => self.keywords(id).has(Keywords::FLYING),
                W4cRestrictWhich::Token => self.is_token(id),
                W4cRestrictWhich::Creature => self.types_of(id).creature,
                W4cRestrictWhich::ControllerCastSpell => self.spells_cast[o.controller] > 0,
                W4cRestrictWhich::PowerAtMost(n) => self.power(id) <= n,
                W4cRestrictWhich::Color(c) => self.colors_of(id)[c as usize],
                W4cRestrictWhich::With(k) => self.keywords(id).has(k),
                W4cRestrictWhich::Named(name) => self.def_of(id).name == name,
                W4cRestrictWhich::WithNone(k) => {
                    let has = self.keywords(id);
                    !Keywords::ALL.iter().any(|(one, _)| k.has(*one) && has.has(*one))
                }
            }
    }

    /// A counter of any kind, the ones only some lanes keep included.
    fn w4rs_has_counter(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        self.has_counter(id)
            || self.removable_counters(id) > 0
            || self.vows.iter().any(|&(c, z, _)| c == id && z == o.zcc)
            || self.lpo.duty.iter().any(|&(c, z, _)| c == id && z == o.zcc)
            || o.corpse_counter
            || o.lore > 0
    }

    /// Whether some rule in force that `want` picks (giving whom it's about) is about `id`.
    fn w4rs_any(&self, id: ObjId, want: impl Fn(W4cRestrictRule) -> Option<W4cRestrictWho>) -> bool {
        self.w4rs_rules(|r| want(r).is_some())
            .iter()
            .any(|r| want(r.rule).is_some_and(|who| self.w4rs_in(r, who, id)))
    }

    fn w4rs_player(&self, r: &W4cRestrictLive, who: W4cRestrictPlayers, q: PlayerId) -> bool {
        match who {
            W4cRestrictPlayers::Each => true,
            W4cRestrictPlayers::YourOpponents => q != r.p,
            W4cRestrictPlayers::OpponentsWhoAttacked => q != r.p && self.attacked_this_turn[q],
        }
    }

    /// `StaticCondition::W4cRestrictNotInCombat`: `x` isn't attacking or blocking (Tromokratis).
    pub(super) fn w4rs_not_in_combat(&self, x: ObjId) -> bool {
        !self
            .combat
            .as_ref()
            .is_some_and(|c| c.attackers.contains(&x) || c.is_blocking(x))
    }
}

// ---------------------------------------------------------------- making and ending rules

impl Game {
    pub(super) fn w4rs_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cRestrictEffect) {
        let p = item.controller;
        self.w4rs.on = true;
        match e {
            W4cRestrictEffect::Rule { rule, on, until } => {
                let Some(rule) = self.w4rs2_aim(item, legal, rule) else {
                    return; // the target player is illegal
                };
                let object = match on {
                    W4cRestrictOn::Nothing => None,
                    W4cRestrictOn::Source => Some(item.source),
                    W4cRestrictOn::EventCreature => match self.w4rs2_event(item) {
                        Some(x) => Some(x),
                        None => return,
                    },
                    W4cRestrictOn::Slot(n) => match Game::slot_object(item, legal, n) {
                        Some(x) => Some(x),
                        None => return, // CR 608.2b
                    },
                };
                let source_zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                if on == W4cRestrictOn::Source && source_zcc != self.obj(item.source).zcc {
                    return; // a new object now (CR 400.7)
                }
                let ends = match until {
                    W4cRestrictUntil::EndOfTurn => W4cRestrictEnds::Turn(self.turn),
                    W4cRestrictUntil::YourNextTurn => W4cRestrictEnds::NextTurnOf(p),
                    W4cRestrictUntil::TargetsNextTurn(n) => match item.targets.get(n as usize) {
                        Some(&Chosen::Player(q)) if legal[n as usize] => W4cRestrictEnds::DuringNextTurnOf(q),
                        _ => return,
                    },
                    W4cRestrictUntil::YouControlSource => W4cRestrictEnds::WhileYouControlSource,
                    W4cRestrictUntil::EndOfYourNextTurn => W4cRestrictEnds::ThroughNextTurnOf(p),
                };
                let t = W4cRestrictTurnRule {
                    rule,
                    source: (item.source, source_zcc),
                    p,
                    object: object.map(|x| (x, self.obj(x).zcc)),
                    ends,
                    after_odric: self.lppa.block_chooser.map(|(_, turn, k)| (turn, k)),
                };
                if until == W4cRestrictUntil::YouControlSource && !self.w4rs_still_controls(&t) {
                    return; // CR 611.2b: the duration ended before it began
                }
                self.w4rs.turn_rules.push(t);
            }
            W4cRestrictEffect::Two(e) => self.w4rs2_effect(item, legal, e),
            W4cRestrictEffect::Fight2(e) => self.w4f2_effect(item, legal, e),
            W4cRestrictEffect::ActivePlayerSearches => {
                if self.no_active_player() {
                    return;
                }
                let theirs = StackItem {
                    controller: self.active,
                    ..item.clone()
                };
                let search = Effect::Search {
                    what: SearchFor::Any,
                    to: SearchTo::Hand,
                    n: 1,
                    kicked_n: None,
                };
                self.run_effect(&theirs, legal, search);
            }
            W4cRestrictEffect::ExileWithSource(n) => {
                let Some(x) = Game::slot_object(item, legal, n) else {
                    return;
                };
                self.move_to(x, Zone::Exile);
                let source_zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
                if self.obj(x).zone == Zone::Exile {
                    let zcc = self.obj(x).zcc;
                    self.w4rs.exiled.push((item.source, source_zcc, x, zcc));
                }
            }
            W4cRestrictEffect::DefenderOfExtraLoses(n) => {
                if let Some(a) = item.extra {
                    self.lose_life(self.defending_player(a), n);
                }
            }
            W4cRestrictEffect::PreventDamageToSource => {
                let (src, turn) = (item.source, self.turn);
                let zcc = self.obj(src).zcc;
                if self.obj(src).zone == Zone::Battlefield && item.source_zcc.unwrap_or(zcc) == zcc {
                    self.damage_shields_on.push((src, zcc, i32::MAX, turn));
                }
            }
            W4cRestrictEffect::TokensAttackEachOpponent { def, n } => {
                let turn = self.turn;
                for q in self.opponents(p) {
                    let from = self.battlefield.len();
                    for _ in 0..n {
                        self.create_token(p, def);
                    }
                    for x in self.battlefield[from.min(self.battlefield.len())..]
                        .iter()
                        .copied()
                    {
                        if !self.is_token(x) || self.obj(x).controller != p {
                            continue;
                        }
                        let zcc = self.obj(x).zcc;
                        self.w4rs.turn_rules.push(W4cRestrictTurnRule {
                            rule: W4cRestrictRule::MustAttack(
                                W4cRestrictWho::THIS,
                                W4cRestrictGoal::Player(q as u8),
                            ),
                            source: (item.source, self.obj(item.source).zcc),
                            p,
                            object: Some((x, zcc)),
                            ends: W4cRestrictEnds::Turn(turn),
                            after_odric: None,
                        });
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
    }

    /// `x` has this rule for this combat, from the effect of `item`.
    fn w4rs_this_combat(&mut self, item: &StackItem, rule: W4cRestrictRule, x: ObjId) {
        self.w4rs.turn_rules.push(W4cRestrictTurnRule {
            rule,
            source: (item.source, self.obj(item.source).zcc),
            p: item.controller,
            object: Some((x, self.obj(x).zcc)),
            ends: W4cRestrictEnds::Combat(self.turn, self.combats_this_turn),
            after_odric: None,
        });
    }

    /// A turn begins (`Game::begin_next_turn`): `active`'s, after `before`'s. "Until your next turn"
    /// ends, also for a player who left as their turn would have begun (CR 800.4m).
    pub(super) fn w4rs_turn_began(&mut self, before: PlayerId, active: PlayerId) {
        let mut passed = vec![active];
        if self.n_players() > 2 && !self.in_extra_turn {
            let n = self.n_players();
            for k in 1..n {
                let q = if self.lppc.reversed {
                    (before + n - k) % n
                } else {
                    (before + k) % n
                };
                if q == active {
                    break;
                }
                if self.has_left(q) {
                    passed.push(q);
                }
            }
        }
        let turn = self.turn;
        for t in &mut self.w4rs.turn_rules {
            if t.ends == W4cRestrictEnds::DuringNextTurnOf(active) {
                t.ends = W4cRestrictEnds::Turn(turn);
            }
            if t.ends == W4cRestrictEnds::ThroughNextTurnOf(active) {
                t.ends = W4cRestrictEnds::Turn(turn);
            }
        }
        self.w4rs.turn_rules.retain(|t| match t.ends {
            W4cRestrictEnds::Turn(n) => n == turn,
            W4cRestrictEnds::NextTurnOf(q) | W4cRestrictEnds::DuringNextTurnOf(q) => !passed.contains(&q),
            W4cRestrictEnds::WhileYouControlSource => true,
            W4cRestrictEnds::ThroughNextTurnOf(q) => !passed.contains(&q),
            W4cRestrictEnds::Combat(n, _) => n == turn,
            W4cRestrictEnds::NextCombat => true,
        });
        self.w4rs.pairs.retain(|e| e.4 == turn);
        self.w4rs.moving = None;
        self.w4rs.kept.retain(|e| e.3 == turn);
        self.w4rs.split = None;
    }

    /// Before each state-based check: "for as long as you control" ends for good (CR 611.2b).
    pub(super) fn w4rs_watch(&mut self) {
        if self
            .w4rs
            .turn_rules
            .iter()
            .any(|t| t.ends == W4cRestrictEnds::WhileYouControlSource)
        {
            let keep: Vec<bool> = self
                .w4rs
                .turn_rules
                .iter()
                .map(|t| t.ends != W4cRestrictEnds::WhileYouControlSource || self.w4rs_still_controls(t))
                .collect();
            let mut keep = keep.into_iter();
            self.w4rs.turn_rules.retain(|_| keep.next().unwrap_or(true));
        }
    }

    /// A creature is about to die (`Game::move_to`, still on the battlefield): "Whenever an attacking
    /// creature dies" looks back (CR 603.10a), so the source itself counts.
    pub(super) fn w4rs_dying(&mut self, id: ObjId) {
        let attacking = self.combat.as_ref().is_some_and(|c| c.attackers.contains(&id));
        if !attacking || !self.types_of(id).creature {
            return;
        }
        let mut found = Vec::new();
        for &x in &self.battlefield {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if t.when == When::W4cRestrictAttackingCreatureDies && !self.lost_abilities(x) {
                    found.push((x, n, self.obj(x).controller));
                }
            }
        }
        for (x, n, p) in found {
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                extra: Some(id),
                ..Game::casting(x, p)
            });
        }
    }
}

// ---------------------------------------------------------------- casting, drawing, the rest

impl Game {
    /// `p` can't cast spells at all now (`Game::cant_cast_now`).
    pub(super) fn w4rs_cant_cast(&self, p: PlayerId) -> bool {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::CantCast(_, W4cRestrictSpells::Any)))
            .iter()
            .any(|r| matches!(r.rule, W4cRestrictRule::CantCast(who, _) if self.w4rs_player(r, who, p)))
    }

    /// `p` can't cast spells from `zone` (`Game::cast_zone_blocked`).
    pub(super) fn w4rs_zone_blocked(&self, p: PlayerId, zone: Zone) -> bool {
        zone == Zone::Graveyard
            && self
                .w4rs_rules(|r| matches!(r, W4cRestrictRule::CantCast(_, W4cRestrictSpells::FromGraveyards)))
                .iter()
                .any(|r| matches!(r.rule, W4cRestrictRule::CantCast(who, _) if self.w4rs_player(r, who, p)))
    }

    /// The names nobody (or not `p`) may cast (Exclusion Ritual).
    fn w4rs_banned_names(&self, p: PlayerId) -> Vec<String> {
        let mut v = Vec::new();
        for r in
            self.w4rs_rules(|r| matches!(r, W4cRestrictRule::CantCast(_, W4cRestrictSpells::NamedAsExiled)))
        {
            if !matches!(r.rule, W4cRestrictRule::CantCast(who, _) if self.w4rs_player(&r, who, p)) {
                continue;
            }
            for &(s, sz, c, cz) in &self.w4rs.exiled {
                let o = self.obj(c);
                if (s, sz) == (r.source, r.source_zcc) && o.zone == Zone::Exile && o.zcc == cz {
                    v.push(self.def_of(c).name.clone());
                }
            }
        }
        v
    }

    /// `p` can't cast the card `c` as its front face (`Game::paradigm_offer`,
    /// `castable_while_searching`).
    pub(super) fn w4rs_name_banned(&self, p: PlayerId, c: ObjId) -> bool {
        self.w4f2_too_late(c) || self.w4rs_banned_names(p).contains(&self.def_of(c).name)
    }

    /// Takes the casts of a banned name out of `v`. A spell has only the name of the half or face
    /// it's cast as (CR 709.3b, 715.3b, 712.11b).
    pub(super) fn w4rs_drop_banned(&self, p: PlayerId, v: &mut Vec<Action>) {
        self.w4f2_drop_late(v); // Berserker's Frenzy (game/w4c_fight2.rs)
        let names = self.w4rs_banned_names(p);
        if names.is_empty() {
            return;
        }
        v.retain(|a| {
            let (c, back) = match *a {
                Action::Cast(c)
                | Action::CastKicked(c)
                | Action::CastWith(c, _)
                | Action::CastFlashback(c)
                | Action::CastAlternative(c)
                | Action::CastX(c, _)
                | Action::CastFromGraveyard(c)
                | Action::CastFromGraveyardAs(c, _)
                | Action::CastHarmonize(c, _) => (c, false),
                Action::CastModal(c, n) => (c, n == 1 && self.casts_back_face(c)),
                // An Omen, adventure or aftermath half has its own name, which no permanent has.
                _ => return true,
            };
            let d = self.def_of(c);
            let name = match (back, d.back.as_ref()) {
                (true, Some(b)) => &b.name,
                _ => &d.name,
            };
            !names.contains(name)
        });
    }

    /// `p` can't draw a card now (CR 121.3).
    pub(super) fn w4rs_cant_draw(&self, p: PlayerId) -> bool {
        self.w4rs_rules(W4cRestrictRule::is_draw).iter().any(|r| {
            matches!(r.rule, W4cRestrictRule::DrawAtMost(who, n)
                if self.w4rs_player(r, who, p) && self.draws_this_turn[p] >= n)
        })
    }

    /// `id` is a creature card in a graveyard that can't enter (Kunoros).
    pub(super) fn w4rs_stays_in_graveyard(&self, id: ObjId) -> bool {
        self.obj(id).zone == Zone::Graveyard
            && self.def_of(id).types.creature
            && !self
                .w4rs_rules(|r| r == W4cRestrictRule::CreaturesStayInGraveyards)
                .is_empty()
    }

    /// The legend rule doesn't apply to `id` (`Game::legend_rule_losers`).
    pub(super) fn w4rs_no_legend_rule(&self, id: ObjId) -> bool {
        self.w4rs_any(id, |r| match r {
            W4cRestrictRule::NoLegendRule(who) => Some(who),
            _ => None,
        })
    }

    /// `id` can't be the target of `controller`'s spells and abilities (`Game::target_ok`).
    pub(super) fn w4rs_untargetable(&self, id: ObjId, controller: PlayerId) -> bool {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::CantBeYourOpponentsTarget(_)))
            .iter()
            .any(|r| {
                matches!(r.rule, W4cRestrictRule::CantBeYourOpponentsTarget(who)
                    if r.p != controller && self.w4rs_in(r, who, id))
            })
    }
}

// ---------------------------------------------------------------- attacking

impl Game {
    /// `Game::attack_candidates`' hook: `id` can't attack `Game::defender` (CR 508.1c). While a
    /// battle is there, "can't attack you" waits for `w4rs_attack_ways`: a battle isn't you.
    pub(super) fn w4rs_cant_attack(&self, id: ObjId) -> bool {
        let q = self.defender();
        if self.w4rs2_cant_attack_here(id) {
            return true; // Slipstream Eel (game/w4c_restrict2.rs)
        }
        let battle = self.w4rs_battle_in_play();
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::CantAttack(..)))
            .iter()
            .any(|r| match r.rule {
                W4cRestrictRule::CantAttack(who, W4cRestrictWhom::Anyone) => self.w4rs_in(r, who, id),
                W4cRestrictRule::CantAttack(who, W4cRestrictWhom::You) => {
                    q == r.p && !battle && self.w4rs_in(r, who, id)
                }
                _ => false,
            })
    }

    fn w4rs_battle_in_play(&self) -> bool {
        self.battlefield.iter().any(|&b| self.types_of(b).battle)
    }

    fn w4rs_cant_attack_you(&self, id: ObjId, q: PlayerId) -> bool {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::CantAttack(_, W4cRestrictWhom::You)))
            .iter()
            .any(|r| {
                q == r.p && matches!(r.rule, W4cRestrictRule::CantAttack(who, _) if self.w4rs_in(r, who, id))
            })
    }

    /// `Game::attack_candidates`' hook: `k` without defender for a creature that can attack
    /// `Game::defender` as though it didn't have it.
    pub(super) fn w4rs_attack_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        if k.has(Keywords::DEFENDER) && self.w4rs2_ignores_defender(id) {
            return k.without(Keywords::DEFENDER); // Wakestone Gargoyle (game/w4c_restrict2.rs)
        }
        if k.has(Keywords::DEFENDER) && self.w4rs_past_defender(id, self.defender()) {
            return k.without(Keywords::DEFENDER);
        }
        k
    }

    /// Weathered Sentinels: `q` attacked `id`'s controller during `q`'s last turn (declared an
    /// attacker attacking them, not a planeswalker: CR 508.1b; `LpUState` keeps track).
    fn w4rs_past_defender(&self, id: ObjId, q: PlayerId) -> bool {
        let you = self.obj(id).controller;
        let last = self.lpu.turn_began[q];
        last != 0
            && self.lpu.attacked_player_turn[q] == last
            && (self.n_players() == 2 || self.lpu.attacked_whom.contains(&(q, you, last)))
            && self
                .w4rs_rules(|r| r == W4cRestrictRule::AttacksPastDefenderWhoAttackedYou)
                .iter()
                .any(|r| r.source == id)
    }

    /// The attack tax these rules put on each creature attacking `defender` (`Game::attack_tax`).
    pub(super) fn w4rs_attack_tax(&self, defender: PlayerId, at_planeswalker: bool) -> u32 {
        if at_planeswalker {
            return self.w4f2_walker_tax(defender); // Onakke Oathkeeper (game/w4c_fight2.rs)
        }
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::AttackTax(_)))
            .iter()
            .filter(|r| r.p == defender)
            .map(|r| match r.rule {
                W4cRestrictRule::AttackTax(n) => n as u32,
                _ => 0,
            })
            .sum()
    }

    /// Whether this lane lists the attacks (`w4rs_attack_actions`): a requirement of its own, or a
    /// restriction that depends on what's attacked or on the other attackers.
    pub(super) fn w4rs_steers_attacks(&self) -> bool {
        let battle = self.w4rs_battle_in_play();
        !self
            .w4rs_rules(|r| match r {
                W4cRestrictRule::MustAttack(..)
                | W4cRestrictRule::CantAttackAlone(_)
                | W4cRestrictRule::AttacksPastDefenderWhoAttackedYou => true,
                W4cRestrictRule::OneMustAttack(_) | W4cRestrictRule::CantAttackOwner(_) => true,
                W4cRestrictRule::CantAttackPlayer(..) => true,
                W4cRestrictRule::AttackTaxPerCounter(_) => true,
                W4cRestrictRule::CantAttack(_, W4cRestrictWhom::You) => battle,
                _ => false,
            })
            .is_empty()
    }

    fn w4rs_cant_attack_alone(&self, id: ObjId) -> bool {
        self.w4rs_any(id, |r| match r {
            W4cRestrictRule::CantAttackAlone(who) => Some(who),
            _ => None,
        })
    }

    /// Every way for each of `p`'s creatures to attack now, with how many requirements it obeys
    /// (CR 508.1d) and whether it's free, in the order `Game::legal_actions` lists attacks.
    fn w4rs_attack_ways(&self, p: PlayerId) -> Vec<W4cRestrictAttack> {
        let multi = self.multi_combat_now();
        let players: Vec<PlayerId> = if multi {
            self.opponents(p).collect()
        } else {
            vec![self.defender()]
        };
        let must = self.w4rs_rules(|r| matches!(r, W4cRestrictRule::MustAttack(..)));
        let mut v = Vec::new();
        for q in players {
            self.as_defender(q, |g| {
                let walkers: Vec<ObjId> = g
                    .permanents(q)
                    .filter(|&w| g.types_of(w).planeswalker && !g.lpcl_cant_be_attacked(w))
                    .collect();
                let battles: Vec<ObjId> = g
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&b| {
                        g.battle_protector(b)
                            .is_some_and(|r| r != p && (r == q || !multi))
                    })
                    .filter(|&b| !g.lppd_battle_barred(p, b))
                    .collect();
                let life_free = g.g5_life_tax() == 0;
                let payable = [g.attack_tax_payable(p, false), g.attack_tax_payable(p, true)];
                let free = [false, true]
                    .map(|w| life_free && g.attack_tax(q, w) == 0 && g.lptax_attack_pips(p, w) == 0);
                let full = g.lppb_attack_you_full(q); // Crawlspace (CR 508.1c)
                for c in g.attack_candidates(p) {
                    let not_you = g.w4rs_cant_attack_you(c, q);
                    let full = full || g.w4rs2_cant_attack_player(c, q); // game/w4c_restrict2.rs
                    let score = |obj: Option<ObjId>| g.w4rs_attack_score(p, c, q, obj, &must);
                    // Nils: a tax of the creature's own (game/w4c_fight2.rs).
                    let own = g.w4f2_creature_tax(c, q);
                    let payable = if own > 0 {
                        [false, true].map(|w| g.w4f2_payable(p, own, w))
                    } else {
                        payable
                    };
                    let free = free.map(|f| f && own == 0);
                    if payable[0] && !full && !not_you {
                        v.push(W4cRestrictAttack {
                            c,
                            action: if multi {
                                Action::AttackPlayer(c, q)
                            } else {
                                Action::Attack(c)
                            },
                            free: free[0],
                            score: score(None),
                        });
                    }
                    // "Can attack players ... as though it didn't have defender": players only.
                    let players_only = g.keywords(c).has(Keywords::DEFENDER)
                        && g.obj(c).defender_ignored_turn != g.turn
                        && g.w4rs_past_defender(c, q);
                    let players_only = players_only && !g.w4rs2_ignores_defender(c);
                    if players_only {
                        continue;
                    }
                    if payable[1] && !not_you {
                        v.extend(walkers.iter().map(|&w| W4cRestrictAttack {
                            c,
                            action: Action::AttackPlaneswalker(c, w),
                            free: free[1],
                            score: score(Some(w)),
                        }));
                    }
                    v.extend(battles.iter().map(|&b| W4cRestrictAttack {
                        c,
                        action: Action::AttackPlaneswalker(c, b),
                        free: true,
                        score: score(Some(b)),
                    }));
                }
            });
        }
        v
    }

    /// How many requirements `c` obeys attacking player `q` (`obj`: a planeswalker or battle
    /// instead). Every "attacks if able" and every "attacks [someone] if able" is one.
    fn w4rs_attack_score(
        &self,
        p: PlayerId,
        c: ObjId,
        q: PlayerId,
        obj: Option<ObjId>,
        must: &[W4cRestrictLive],
    ) -> u32 {
        let mut n = 0;
        n += u32::from(self.def_of(c).must_attack && !self.lost_abilities(c));
        n += u32::from(self.must_attack_turn[p] == self.turn && self.turn > 0);
        n += u32::from(self.mpmb_must_attack(c));
        n += u32::from(self.w3cf.on && obj.is_none() && self.w4rs2_encored(p, c, q)); // encore
        if self.is_goaded(c) {
            // CR 701.15b: attacks if able, and a player other than each goading player if able.
            n += 1;
            let mut by = self.goaders(c);
            by.sort_unstable();
            by.dedup();
            n += by.iter().filter(|&&g| obj.is_none() && g != q).count() as u32;
        }
        for r in must {
            let W4cRestrictRule::MustAttack(who, goal) = r.rule else {
                continue;
            };
            if !self.w4rs_in(r, who, c) {
                continue;
            }
            let obeyed = match goal {
                W4cRestrictGoal::Any => true,
                W4cRestrictGoal::NotYou => obj.is_none() && q != r.p,
                W4cRestrictGoal::MostLifeOpponent => {
                    let most = self.opponents(r.p).map(|x| self.players[x].life).max();
                    obj.is_none() && q != r.p && Some(self.players[q].life) == most
                }
                W4cRestrictGoal::Source => obj == Some(r.source) && self.obj(r.source).zcc == r.source_zcc,
                W4cRestrictGoal::Player(x) => obj.is_none() && q == x as PlayerId,
                W4cRestrictGoal::ThatPlayer | W4cRestrictGoal::SlotPlayer(_) => false, // never in force
            };
            n += u32::from(obeyed);
        }
        n
    }

    /// The legal declarations for `p` while this lane steers attacks (CR 508.1c-d): each creature's
    /// ways that obey as many requirements as it can without paying, and FinishAttacks once no
    /// creature still has to attack.
    pub(super) fn w4rs_attack_actions(&self, p: PlayerId) -> Vec<Action> {
        let ways = self.w4rs_attack_ways(p);
        let declared = self
            .combat
            .as_ref()
            .map(|c| c.attackers.clone())
            .unwrap_or_default();
        let mut creatures: Vec<ObjId> = Vec::new();
        for w in &ways {
            if !creatures.contains(&w.c) {
                creatures.push(w.c);
            }
        }
        // Nobody has to pay to meet a requirement (CR 508.1d).
        let best = |c: ObjId| {
            ways.iter()
                .filter(|w| w.c == c && w.free)
                .map(|w| w.score)
                .max()
                .unwrap_or(0)
        };
        let is_free = |c: ObjId| ways.iter().any(|w| w.c == c && w.free);
        let needs_company: Vec<ObjId> = creatures
            .iter()
            .copied()
            .filter(|&c| self.w4rs_cant_attack_alone(c))
            .collect();
        // With nobody declared, a creature that can't attack alone is offered only when another such
        // creature can surely join it; with anyone else, that one is declared first (all attack at
        // once, CR 508.1a).
        let can_start = |c: ObjId| {
            !needs_company.contains(&c)
                || !declared.is_empty()
                || (is_free(c) && needs_company.iter().any(|&d| d != c && is_free(d)))
        };
        // One attacker at most (Silent Arbiter, or a creature that only attacks alone): it has to
        // obey as many requirements as the best declaration does.
        let arbiter = self.silent_arbiter() && declared.is_empty();
        let only_alone = |c: ObjId| self.def_of(c).mana_ext.attacks_only_alone;
        let together: u32 = creatures
            .iter()
            .copied()
            .filter(|&c| !only_alone(c))
            .map(best)
            .sum();
        let alone = creatures
            .iter()
            .copied()
            .filter(|&c| (arbiter || only_alone(c)) && !needs_company.contains(&c))
            .map(best)
            .max()
            .unwrap_or(0);
        let enough = |w: &W4cRestrictAttack| {
            if !declared.is_empty() {
                true
            } else if arbiter {
                w.score >= alone && !needs_company.contains(&w.c)
            } else if only_alone(w.c) {
                w.score >= together.max(alone)
            } else {
                together >= alone
            }
        };
        let mut v: Vec<Action> = ways
            .iter()
            .filter(|w| w.score >= best(w.c) && can_start(w.c) && enough(w))
            .map(|w| w.action)
            .collect();
        let lonely = declared.len() == 1 && self.w4rs_cant_attack_alone(declared[0]);
        let required = creatures.iter().any(|&c| {
            best(c) > 0
                && (!needs_company.contains(&c)
                    || !declared.is_empty()
                    || (!arbiter && creatures.iter().any(|&d| d != c && !only_alone(d) && is_free(d))))
        });
        let required = required
            || (declared.is_empty()
                && self.w4rs2_one_must_attack(p)
                && ways.iter().any(|w| w.free && can_start(w.c)));
        if (!lonely && !required) || v.is_empty() {
            v.push(Action::FinishAttacks);
        }
        v
    }
}

// ---------------------------------------------------------------- blocking

impl Game {
    fn w4rs_has_skulk(&self, id: ObjId) -> bool {
        self.w4rs_any(id, |r| match r {
            W4cRestrictRule::Skulk(who) => Some(who),
            _ => None,
        })
    }

    fn w4rs_has_horsemanship(&self, id: ObjId) -> bool {
        self.w4rs_any(id, |r| match r {
            W4cRestrictRule::Horsemanship(who) => Some(who),
            _ => None,
        })
    }

    /// `Game::can_block`'s hook (CR 509.1b).
    #[inline(never)]
    pub(super) fn w4rs_cant_block(&self, blocker: ObjId, attacker: ObjId) -> bool {
        let q = self.obj(attacker).controller;
        if self.w4rs_has_skulk(attacker) && self.power(blocker) > self.power(attacker) {
            return true;
        }
        if self.w4rs_has_horsemanship(attacker) && !self.w4rs_has_horsemanship(blocker) {
            return true;
        }
        if self.w4rs2_cant_block(blocker, attacker) {
            return true; // game/w4c_restrict2.rs
        }
        let stopped = self
            .w4rs_rules(|r| {
                matches!(
                    r,
                    W4cRestrictRule::CantBlock(..)
                        | W4cRestrictRule::BlocksOnlyFliers(_)
                        | W4cRestrictRule::CantBeBlockedBy(..)
                )
            })
            .iter()
            .any(|r| match r.rule {
                W4cRestrictRule::CantBlock(who, whom) => {
                    (whom == W4cRestrictWhom::Anyone || q == r.p) && self.w4rs_in(r, who, blocker)
                }
                W4cRestrictRule::BlocksOnlyFliers(who) => {
                    self.w4rs_in(r, who, blocker) && !self.keywords(attacker).has(Keywords::FLYING)
                }
                W4cRestrictRule::CantBeBlockedBy(who, by) => {
                    self.w4rs_in(r, who, attacker)
                        && match by {
                            W4cRestrictBlockers::Any => true,
                            W4cRestrictBlockers::PowerAtLeast(n) => self.power(blocker) >= n,
                            W4cRestrictBlockers::PowerAtMost(n) => self.power(blocker) <= n,
                            W4cRestrictBlockers::Without(k) => !self.keywords(blocker).has(k),
                            W4cRestrictBlockers::With(k) => self.keywords(blocker).has(k),
                            W4cRestrictBlockers::YourOpponents => self.obj(blocker).controller != r.p,
                            W4cRestrictBlockers::Color(c) => self.colors_of(blocker)[c as usize],
                            W4cRestrictBlockers::Subtype(sub) => self.has_subtype(blocker, sub),
                            W4cRestrictBlockers::NotSubtype(sub) => !self.has_subtype(blocker, sub),
                            W4cRestrictBlockers::NotArtifact => !self.types_of(blocker).artifact,
                            W4cRestrictBlockers::AnyIfDefenderControls(sub) => self
                                .permanents(self.defending_player(attacker))
                                .any(|x| self.has_subtype(x, sub)),
                            W4cRestrictBlockers::AnyUnlessAttackingItsOwner => {
                                !self.w4rs2_attacks_its_owner(attacker)
                            }
                            W4cRestrictBlockers::TheMonarchs => {
                                self.monarch.is_some_and(|m| m.0 == self.obj(blocker).controller)
                            }
                            W4cRestrictBlockers::AnyIfDefenderHasMost => {
                                self.w4rs2_defender_has_most_creatures(attacker)
                            }
                        }
                }
                _ => false,
            });
        if stopped {
            return true;
        }
        let Some(most) = self.w4rs_blockers_at_most(attacker) else {
            return false;
        };
        if self.min_blockers(attacker) > most {
            return true; // menace and "no more than one": it can't be blocked
        }
        self.combat
            .as_ref()
            .is_some_and(|c| c.blockers_of(attacker).filter(|&b| b != blocker).count() >= most)
    }

    fn w4rs_blockers_at_most(&self, a: ObjId) -> Option<usize> {
        self.w4rs_rules(|r| matches!(r, W4cRestrictRule::BlockersAtMost(..)))
            .iter()
            .filter_map(|r| match r.rule {
                W4cRestrictRule::BlockersAtMost(who, n) if self.w4rs_in(r, who, a) => Some(n as usize),
                _ => None,
            })
            .min()
    }

    /// `Game::min_blockers`' hook: `n`, or every creature the defending player controls
    /// (Tromokratis; with one that can't block it, it can't be blocked at all).
    pub(super) fn w4rs_min_blockers(&self, a: ObjId, n: usize) -> usize {
        let all = self.w4rs_any(a, |r| match r {
            W4cRestrictRule::BlockedByAllOrNone(who) => Some(who),
            _ => None,
        });
        if all {
            n.max(self.creatures(self.defending_player(a)).count())
        } else {
            n
        }
    }

    /// Whether this lane lists the blocks (`w4rs_block_actions`).
    pub(super) fn w4rs_steers_blocks(&self) -> bool {
        if self.w4rs2_pairs_live() {
            return true; // Grappling Hook (game/w4c_restrict2.rs)
        }
        !self
            .w4rs_rules(|r| {
                matches!(
                    r,
                    W4cRestrictRule::AllMustBlock(_)
                        | W4cRestrictRule::MustBlock(_)
                        | W4cRestrictRule::BlocksExtra(..)
                        | W4cRestrictRule::BlockedByExactlyOne(_)
                )
            })
            .is_empty()
    }

    /// `Game::lppa_block_declarer`'s hook: who chooses how defending player `d`'s creatures block.
    /// The newest such effect decides (CR 613.7), so Odric's choice for this combat stands unless
    /// this one came after it.
    pub(super) fn w4rs_block_chooser(&self, d: PlayerId) -> Option<PlayerId> {
        let now = (self.turn, self.combats_this_turn);
        let odric = self
            .lppa
            .block_chooser
            .is_some_and(|(_, turn, k)| (turn, k) == now);
        let r = self
            .w4rs_rules(|r| r == W4cRestrictRule::YouChooseOpponentsBlocks)
            .into_iter()
            .rfind(|r| r.p != d && !self.has_left(r.p))?;
        (!odric || r.after_odric == Some(now)).then_some(r.p)
    }

    /// The blocks `p` can declare in `combat`, with every requirement on them.
    fn w4rs_blocks(&self, p: PlayerId, combat: &Combat) -> W4cRestrictBlocks {
        let lures = self.w4rs_rules(|r| matches!(r, W4cRestrictRule::AllMustBlock(_)));
        let musts = self.w4rs_rules(|r| matches!(r, W4cRestrictRule::MustBlock(_)));
        let extras = self.w4rs_rules(|r| matches!(r, W4cRestrictRule::BlocksExtra(..)));
        let turn = self.turn;
        // `can_block` counts these limits from the blocks so far: ask it with none declared.
        let counted = !combat.blocks.is_empty()
            && (!self.lppa.one_blocker.is_empty()
                || !self
                    .w4rs_rules(|r| matches!(r, W4cRestrictRule::BlockersAtMost(..)))
                    .is_empty()
                || combat
                    .attackers
                    .iter()
                    .any(|&a| self.def_of(a).zones.lph_max_one_blocker));
        let bare = counted.then(|| {
            let mut g = self.clone();
            if let Some(c) = g.combat.as_mut() {
                c.blocks.clear();
            }
            g
        });
        let g = bare.as_ref().unwrap_or(self);
        let khans = self.lppd_block_requirements(combat);
        // Nobody has to pay to meet a requirement (CR 509.1c).
        let taxed = self.lptax_block_tax(combat) > 0;
        let weigh = |n: i64| if taxed { 0 } else { n };
        let mut s = W4cRestrictBlocks::default();
        for b in self.creatures(p).filter(|&b| !self.obj(b).tapped) {
            let more: i64 = extras
                .iter()
                .map(|r| match r.rule {
                    W4cRestrictRule::BlocksExtra(who, n) if self.w4rs_in(r, who, b) => n as i64,
                    _ => 0,
                })
                .sum();
            let must = musts
                .iter()
                .filter(|r| matches!(r.rule, W4cRestrictRule::MustBlock(who) if self.w4rs_in(r, who, b)))
                .count() as i64
                + i64::from(khans.iter().any(|e| e.0 == b));
            s.blockers.push((b, 1 + more, weigh(must)));
        }
        let ids: Vec<ObjId> = s.blockers.iter().map(|b| b.0).collect();
        for &a in combat.attackers.iter().filter(|&&a| self.blocks_for(p, a)) {
            let zcc = self.obj(a).zcc;
            let min = self.min_blockers(a) as i64;
            let one = self.def_of(a).zones.lph_max_one_blocker && !self.lost_abilities(a);
            let most = if one {
                1
            } else {
                self.w4rs_blockers_at_most(a).map_or(i64::MAX, |n| n as i64)
            };
            let wanted = self
                .must_be_blocked
                .iter()
                .any(|&(c, z, t)| (c, z, t) == (a, zcc, turn))
                || (self.grpc.on && self.grpc7_lured(a));
            let lured = lures
                .iter()
                .filter(|r| matches!(r.rule, W4cRestrictRule::AllMustBlock(who) if self.w4rs_in(r, who, a)))
                .count() as i64;
            let j = s.attackers.len();
            s.attackers.push((a, min, most, weigh(i64::from(wanted))));
            s.exact.push(weigh(self.w4f2_exactly_one(a)));
            if most < min {
                continue;
            }
            for (i, &b) in ids.iter().enumerate() {
                if !g.can_block(b, a) && !combat.blocks.contains(&(b, a)) {
                    continue;
                }
                let bz = self.obj(b).zcc;
                let pairs = self
                    .lpcl
                    .must_block
                    .iter()
                    .filter(|&&(x, xz, y, yz, t, k)| {
                        (x, xz, y, yz, t, k) == (b, bz, a, zcc, turn, self.combats_this_turn)
                    })
                    .count() as i64;
                let pairs = pairs + self.w4rs2_pairs(b, a); // game/w4c_restrict2.rs
                s.edges.push((i, j, weigh(lured + pairs)));
            }
        }
        let others = combat.blocks.iter().any(|&(b, _)| self.obj(b).controller != p);
        if self.silent_arbiter() {
            s.most = Some(usize::from(!others));
        } else if self.lppa.one_blocker.iter().any(|&(m, t)| t == turn && m != p) {
            s.most = Some(1); // Mirri
        }
        s
    }

    /// `p`'s blocks in `combat` as edges of `s`.
    fn w4rs_declared(&self, p: PlayerId, combat: &Combat, s: &W4cRestrictBlocks) -> Vec<usize> {
        combat
            .blocks
            .iter()
            .filter(|e| self.obj(e.0).controller == p)
            .filter_map(|&(b, a)| {
                s.edges
                    .iter()
                    .position(|&(i, j, _)| s.blockers[i].0 == b && s.attackers[j].0 == a)
            })
            .collect()
    }

    /// The legal blocks for `p` while this lane steers them, as `Game::block_actions` lists them: a
    /// block that keeps to the restrictions, ResetBlocks, and FinishBlocks once the declaration
    /// obeys as many requirements as any could (CR 509.1c).
    pub(super) fn w4rs_block_actions(&self, p: PlayerId) -> Vec<Action> {
        let combat = self.combat.as_ref().expect("blocks happen in combat");
        let s = self.w4rs_blocks(p, combat);
        let now = self.w4rs_declared(p, combat, &s);
        let used = |i: usize| now.iter().filter(|&&e| s.edges[e].0 == i).count() as i64;
        let on = |j: usize| now.iter().filter(|&&e| s.edges[e].1 == j).count() as i64;
        let blocking = (0..s.blockers.len()).filter(|&i| used(i) > 0).count();
        let goal = s.best(&[]).unwrap_or(0);
        let past_cap = self.block_resets_this_step() >= MAX_BLOCK_RESETS;
        let mut v = Vec::new();
        for (e, &(i, j, _)) in s.edges.iter().enumerate() {
            let (b, cap, _) = s.blockers[i];
            let (a, min, most, _) = s.attackers[j];
            let new = used(i) == 0;
            let fits = !now.contains(&e)
                && used(i) < cap
                && on(j) < most
                && (!new || s.most.is_none_or(|m| blocking < m))
                && self.lptax_blocks_payable(combat, &combat.blocks, u32::from(new));
            // CR 702.111b: the first of several blockers only with enough others.
            let others = s
                .edges
                .iter()
                .enumerate()
                .filter(|&(f, &(k, l, _))| l == j && f != e && !now.contains(&f) && used(k) < s.blockers[k].1)
                .count() as i64;
            let company = on(j) + 1 + others >= min && (min <= 1 || s.most.is_none());
            if !fits || !company {
                continue;
            }
            if past_cap {
                let mut with = now.clone();
                with.push(e);
                if s.best(&with).is_none_or(|n| n < goal) {
                    continue;
                }
            }
            v.push(Action::Block {
                blocker: b,
                attacker: a,
            });
        }
        let legal = (0..s.attackers.len()).all(|j| {
            let n = on(j);
            n == 0 || n >= s.attackers[j].1
        }) && s.value(&now) >= goal
            && self.lptax_blocks_payable(combat, &combat.blocks, 0);
        let stuck = || !legal && s.best(&now).is_none_or(|n| n < goal);
        if !now.is_empty() && (!past_cap || stuck()) {
            v.push(Action::ResetBlocks);
        }
        if legal || v.is_empty() {
            v.push(Action::FinishBlocks);
        }
        v
    }
}

/// An arc of [`W4cRestrictBlocks::flow`]; arc `x ^ 1` is its reverse.
struct Arc {
    to: usize,
    cap: i64,
    gain: i64,
}

struct Net {
    arcs: Vec<Arc>,
    out: Vec<Vec<usize>>,
}

impl Net {
    fn add(&mut self, a: usize, b: usize, cap: i64, gain: i64) -> usize {
        let x = self.arcs.len();
        self.out[a].push(x);
        self.out[b].push(x + 1);
        self.arcs.push(Arc {
            to: b,
            cap: cap.max(0),
            gain,
        });
        self.arcs.push(Arc {
            to: a,
            cap: 0,
            gain: -gain,
        });
        x
    }
}

impl W4cRestrictBlocks {
    /// How many requirements the blocks `set` obey.
    fn value(&self, set: &[usize]) -> i64 {
        let pairs: i64 = set.iter().map(|&e| self.edges[e].2).sum();
        let blockers: i64 = (0..self.blockers.len())
            .filter(|&i| set.iter().any(|&e| self.edges[e].0 == i))
            .map(|i| self.blockers[i].2)
            .sum();
        let attackers: i64 = (0..self.attackers.len())
            .filter(|&j| set.iter().any(|&e| self.edges[e].1 == j))
            .map(|j| self.attackers[j].3)
            .sum();
        let exact: i64 = (0..self.attackers.len())
            .filter(|&j| set.iter().filter(|&&e| self.edges[e].1 == j).count() == 1)
            .map(|j| self.exact[j])
            .sum();
        pairs + blockers + attackers + exact
    }

    /// The most requirements a legal declaration containing `fixed` can obey; `None` if there's no
    /// such declaration.
    fn best(&self, fixed: &[usize]) -> Option<i64> {
        if let Some(most) = self.most {
            return self.best_of_few(fixed, most);
        }
        let mut state = vec![None; self.attackers.len()];
        let mut ones = vec![None; self.attackers.len()];
        for &e in fixed {
            state[self.edges[e].1] = Some(true);
        }
        let (mut best, mut nodes) = (None, 0);
        self.search(fixed, &mut state, &mut ones, &mut best, &mut nodes);
        best
    }

    /// `best` with at most one creature blocking (0 or 1: Silent Arbiter, Mirri).
    fn best_of_few(&self, fixed: &[usize], most: usize) -> Option<i64> {
        let mut best = fixed.is_empty().then_some(0);
        if most == 0 {
            return best;
        }
        for i in 0..self.blockers.len() {
            let mine: Vec<usize> = (0..self.edges.len())
                .filter(|&e| self.edges[e].0 == i && self.attackers[self.edges[e].1].1 <= 1)
                .collect();
            if mine.is_empty() || fixed.iter().any(|e| !mine.contains(e)) {
                continue;
            }
            let mut set = fixed.to_vec();
            let mut rest: Vec<usize> = mine.into_iter().filter(|e| !fixed.contains(e)).collect();
            rest.sort_by_key(|&e| {
                let j = self.edges[e].1;
                -(self.edges[e].2 + self.attackers[j].3 + self.exact[j])
            });
            while (set.len() as i64) < self.blockers[i].1 && !rest.is_empty() {
                set.push(rest.remove(0));
            }
            let n = self.value(&set);
            best = Some(best.map_or(n, |b: i64| b.max(n)));
        }
        best
    }

    /// Branch and bound over the attackers that need several blockers: the relaxed answer (`flow`)
    /// is best if every blocked attacker has enough; else one that hasn't is blocked by enough, or
    /// by none.
    /// `ones`: whether each attacker that wants exactly one blocker gets no more than that
    /// (`Some(true)`), goes without that requirement (`Some(false)`), or either way.
    fn search(
        &self,
        fixed: &[usize],
        state: &mut [Option<bool>],
        ones: &mut [Option<bool>],
        best: &mut Option<i64>,
        nodes: &mut u32,
    ) {
        *nodes += 1;
        if *nodes > MAX_BLOCK_NODES {
            return;
        }
        let Some((value, on)) = self.flow(fixed, state, ones) else {
            return;
        };
        if best.is_some_and(|b| b >= value) {
            return;
        }
        let crowded =
            (0..self.attackers.len()).find(|&j| ones[j].is_none() && self.exact[j] > 0 && on[j] > 1);
        if let Some(j) = crowded {
            for one in [true, false] {
                ones[j] = Some(one);
                self.search(fixed, state, ones, best, nodes);
            }
            ones[j] = None;
            return;
        }
        let short = (0..self.attackers.len())
            .find(|&j| state[j].is_none() && on[j] > 0 && on[j] < self.attackers[j].1);
        let Some(j) = short else {
            *best = Some(value);
            return;
        };
        for open in [true, false] {
            state[j] = Some(open);
            self.search(fixed, state, ones, best, nodes);
        }
        state[j] = None;
    }

    /// The most requirements obeyed with each attacker blocked (`Some(true)`: by enough), not blocked
    /// (`Some(false)`) or either way, ignoring how many blockers the last kind needs; and how many
    /// block each. A flow from blockers to attackers, one block a unit, by best augmenting paths:
    /// each creature's first block and each attacker's first blockers are worth the most, so the
    /// gains fall and this is exact.
    fn flow(
        &self,
        fixed: &[usize],
        state: &[Option<bool>],
        ones: &[Option<bool>],
    ) -> Option<(i64, Vec<i64>)> {
        let (nb, na) = (self.blockers.len(), self.attackers.len());
        let (from, to) = (nb + na, nb + na + 1);
        let mut net = Net {
            arcs: Vec::new(),
            out: vec![Vec::new(); nb + na + 2],
        };
        for (i, &(_, cap, must)) in self.blockers.iter().enumerate() {
            net.add(from, i, 1, must);
            net.add(from, i, cap - 1, 0);
        }
        let mut needed = 0;
        let mut ends: Vec<Vec<usize>> = Vec::new();
        for (j, &(_, min, most, wanted)) in self.attackers.iter().enumerate() {
            let one = ones[j] == Some(true);
            let most = most.min(if one { 1 } else { nb as i64 });
            let wanted = wanted + if ones[j] == Some(false) { 0 } else { self.exact[j] };
            let parts = match state[j] {
                Some(false) => vec![],
                Some(true) if most < min => return None,
                Some(true) => {
                    needed += min;
                    vec![(1, NEEDED + wanted), (min - 1, NEEDED), (most - min, 0)]
                }
                None => vec![(most.min(1), wanted), (most - 1, 0)],
            };
            ends.push(
                parts
                    .into_iter()
                    .map(|(cap, gain)| net.add(nb + j, to, cap, gain))
                    .collect(),
            );
        }
        for (e, &(i, j, w)) in self.edges.iter().enumerate() {
            let must = if fixed.contains(&e) { FIXED } else { 0 };
            net.add(i, nb + j, 1, w + must);
        }
        let Net { mut arcs, out } = net;
        let mut total = 0;
        loop {
            // Bellman-Ford for the path that gains the most.
            let mut gain = vec![i64::MIN; nb + na + 2];
            let mut by = vec![usize::MAX; nb + na + 2];
            gain[from] = 0;
            for _ in 0..nb + na + 2 {
                let mut changed = false;
                for (a, from_here) in out.iter().enumerate() {
                    if gain[a] == i64::MIN {
                        continue;
                    }
                    for &x in from_here {
                        let arc = &arcs[x];
                        if arc.cap > 0 && gain[a] + arc.gain > gain[arc.to] {
                            gain[arc.to] = gain[a] + arc.gain;
                            by[arc.to] = x;
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            if gain[to] <= 0 {
                break;
            }
            total += gain[to];
            let mut n = to;
            while n != from {
                let x = by[n];
                arcs[x].cap -= 1;
                arcs[x ^ 1].cap += 1;
                n = arcs[x ^ 1].to;
            }
        }
        let value = total - FIXED * fixed.len() as i64 - NEEDED * needed;
        let on = ends
            .iter()
            .map(|e| e.iter().map(|&x| arcs[x ^ 1].cap).sum())
            .collect();
        (value >= 0).then_some((value, on))
    }
}

// ---------------------------------------------------------------- one blocker, several attackers

impl Game {
    /// Before combat damage is dealt: asks each controller of a creature blocking several attackers
    /// how it divides its damage (CR 510.1d). False once there's nothing to ask.
    pub(super) fn w4rs_ask_blocker_damage(&mut self, first_strike: bool) -> bool {
        if self.w4rs.split.is_none() {
            let Some(combat) = self.combat.clone() else {
                return false;
            };
            let mut split = W4cRestrictSplit::default();
            for &(b, _) in &combat.blocks {
                if split.todo.iter().any(|t| t.0 == b) {
                    continue;
                }
                let attackers: Vec<ObjId> = combat
                    .blocks
                    .iter()
                    .filter(|e| e.0 == b && self.obj(e.1).zone == Zone::Battlefield)
                    .map(|e| e.1)
                    .collect();
                let damage = self.combat_damage_amount(b);
                if attackers.len() > 1
                    && damage > 0
                    && self.obj(b).zone == Zone::Battlefield
                    && self.deals_damage_now(b, first_strike)
                {
                    split.todo.push((b, damage, attackers));
                }
            }
            if split.todo.is_empty() {
                return false;
            }
            self.w4rs.split = Some(split);
        }
        let next = self.w4rs.split.as_ref().and_then(|s| s.todo.first()).map(|t| t.0);
        let Some(b) = next else {
            return false; // all divided: `w4rs_split_damage` uses the answers
        };
        let player = self.obj(b).controller;
        if self.has_left(player) {
            self.w4rs.split = None;
            return false;
        }
        self.ask(
            player,
            Decision::LpPbAsk {
                source: b,
                player,
                why: LpPbWhy::W4cRestrictPick(W4cRestrictAsk::BlockerDamage),
            },
        );
        true
    }

    /// For [`W4cRestrictAsk::BlockerDamage`]: the attacker being given damage, and how much of the
    /// blocker's damage is left.
    pub fn w4rs_damage_to(&self) -> Option<(ObjId, i32)> {
        let t = self.w4rs.split.as_ref()?.todo.first()?;
        Some((*t.2.first()?, t.1))
    }

    pub(super) fn w4rs_legal(&self, ask: W4cRestrictAsk) -> Vec<Action> {
        match ask {
            W4cRestrictAsk::BlockerDamage => {
                let left = self.w4rs_damage_to().map_or(0, |t| t.1.clamp(0, 255));
                (0..=left as u8).map(Action::Amount).collect()
            }
            W4cRestrictAsk::CounterToMove => match self.w4rs.moving {
                Some((_, a, b)) => self.w4rs2_movable(a, b).into_iter().map(Action::Mode).collect(),
                None => Vec::new(),
            },
            W4cRestrictAsk::CreaturesToBlock => self.w4f2_pickable(),
            W4cRestrictAsk::LeftOrRight => vec![Action::Yes, Action::No],
        }
    }

    pub(super) fn w4rs_decide(&mut self, a: Action) {
        if self.w4f2_decide(a) {
            return; // Berserker's Frenzy (game/w4c_fight2.rs)
        }
        if self.w4rs2_decide(a) {
            return; // a counter to move (game/w4c_restrict2.rs)
        }
        let n = match a {
            Action::Amount(n) => n as i32,
            _ => 0,
        };
        if let Some(s) = self.w4rs.split.as_mut() {
            if let Some(t) = s.todo.first_mut() {
                let b = t.0;
                let to = t.2.remove(0);
                s.done.push((b, to, n));
                t.1 -= n;
                if t.2.len() == 1 || t.1 == 0 {
                    s.done.extend(t.2.iter().enumerate().map(|(k, &x)| {
                        let rest = if k == 0 { t.1 } else { 0 };
                        (b, x, rest)
                    }));
                    s.todo.remove(0);
                }
            }
        }
        // The first-strike step comes before the regular one, in the same combat.
        self.ask_unblocked_damage(Vec::new(), self.step == Step::FirstStrikeDamage);
    }

    /// `Game::combat_damage`'s hook: each divided blocker's damage as its controller chose, instead
    /// of all of it to every attacker it blocks.
    pub(super) fn w4rs_split_damage(&mut self, assigned: &mut Vec<(ObjId, Target, i32)>) {
        let Some(s) = self.w4rs.split.take() else {
            return;
        };
        for e in assigned.iter_mut() {
            if let Target::Object(x) = e.1 {
                if let Some(d) = s.done.iter().find(|d| (d.0, d.1) == (e.0, x)) {
                    e.2 = d.2;
                }
            }
        }
        assigned.retain(|e| e.2 > 0);
    }
}
