//! Cards push 4, core lane casttrig: "whenever [a player] casts [a spell]" with one general filter
//! ([`W4cCasttrigSpell`]), and one way to run triggered abilities of cards in a graveyard
//! ([`W4cCasttrigFrom::Graveyard`]) for casts, deaths, life gained, second draws and end steps. Every
//! hook sits behind `W4cCasttrigState::on`, set by `Game::w4ccasttrig_note_def` when a card with one of
//! this lane's triggers is added to the game, so a game without one runs exactly as before.
//!
//! - **"You"** is the permanent's controller, or the owner of the card in the graveyard.
//! - **Casting, not copying** (CR 601.2i): checked once, as the spell has been cast. Mana value counts
//!   the X chosen (CR 202.3e); a split, Omen or prototyped spell is what was cast.
//! - **Known cap, mana spent**: the engine's `mana_spent`, which `min_mana_spent`, `underpaid` and
//!   [`W4cCasttrigAmount::ManaSpent`] read, is wrong for some spells. It counts what convoke, improvise
//!   and K'rrik's life paid (lane bugs3 fixes that at the source; the test for it, kept out of the tests
//!   file until bugs3 is merged, is `casttrig_convoke_test.rs` in the lane tools' `pieces` folder). It
//!   also counts two for a {2/W} paid with one white mana, and leaves out what another player paid
//!   through assist (CR 702.132a); no lane has those two yet. Nothing changes here once it's right.
//! - **What the ability learns**: the spell in `extra`, the caster in `about` ("that player"), a number
//!   in `amount` ([`W4cCasttrigAmount`]).
//! - **Deaths** use the creature as it last existed (CR 603.10a). A card that reaches the graveyard in
//!   the same event wasn't there before it, so it doesn't trigger. Events are told apart by a counter
//!   that moves on with each effect and each round of state-based actions.
//! - **A card that left the graveyard** is a new object (CR 400.7): [`W4cCasttrigEffect::ReturnSource`]
//!   and [`W4cCasttrigEffect::ExileSourceOrStop`] don't find it again.

use super::*;
use crate::effect::{LpDEffect, W3cHKinds};
use crate::mana::PAIRS;

/// Where the card with the ability is as it triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigFrom {
    Battlefield,
    Graveyard,
}

/// A trigger of this lane: the event, and where it's watched from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCasttrigWhen {
    pub from: W4cCasttrigFrom,
    pub event: W4cCasttrigEvent,
}

impl W4cCasttrigWhen {
    /// "Whenever [who] casts [spell], ..." on a permanent.
    pub const fn casts(spell: W4cCasttrigSpell) -> When {
        When::W4cCasttrig(W4cCasttrigWhen {
            from: W4cCasttrigFrom::Battlefield,
            event: W4cCasttrigEvent::Casts(spell),
        })
    }

    /// The event, watched by a card in its owner's graveyard.
    pub const fn in_graveyard(event: W4cCasttrigEvent) -> When {
        When::W4cCasttrig(W4cCasttrigWhen {
            from: W4cCasttrigFrom::Graveyard,
            event,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigEvent {
    Casts(W4cCasttrigSpell),
    /// "Whenever a [subtype] you control dies": a creature, as it last existed.
    CreatureOfYoursDies(&'static str),
    /// "Whenever an opponent gains life": `amount` is how much, `about` who.
    OpponentGainsLife,
    /// "Whenever an opponent draws their second card each turn": `about` is who.
    OpponentDrawsSecond,
    /// "At the beginning of your end step".
    YourEndStep,
    /// "When enchanted player loses the game": `amount` is the source's own-kind counters then. Only
    /// a permanent's; with two players the game is over instead.
    EnchantedPlayerLoses,
    /// "Whenever you cast an instant or sorcery spell that targets only [this] or activate an ability
    /// that targets only [this]", once each turn: what [`W4cCasttrigEffect::CopyCause`] copies.
    YouAimAtOnlyThis,
    /// "At the beginning of combat on your turn, if [this many] or more creatures died this turn".
    /// Once so it stays so: nothing to check again as it resolves.
    YourCombatAfterDeaths(u8),
}

/// Who casts, seen from the ability's "you".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigWho {
    You,
    Opponent,
    Anyone,
    /// The player the source (an Aura) enchants.
    EnchantedPlayer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigKind {
    Any,
    Creature,
    Noncreature,
    Artifact,
    Instant,
    InstantOrSorcery,
    Enchantment,
}

/// What the spell targets, seen from the ability's "you".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigTargets {
    Any,
    OneOrMore,
    /// "that targets a creature you control"
    YourCreature,
    /// "that targets an opponent or a creature an opponent controls"
    OpponentOrTheirCreature,
    /// "that targets a modified permanent you control" (CR 700.9)
    YourModified,
}

/// The number the ability learns as it triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigAmount {
    /// How many targets were chosen, one chosen twice counted twice (CR 115.3).
    Targets,
    /// The X chosen for its mana cost.
    X,
    /// How many colors it is.
    Colors,
    /// How much mana was spent to cast it.
    ManaSpent,
}

/// Which spells, cast by whom. Every part must fit; [`W4cCasttrigSpell::by`] starts from "a spell".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCasttrigSpell {
    pub who: W4cCasttrigWho,
    pub kind: W4cCasttrigKind,
    /// Has this subtype, or "" for any.
    pub subtype: &'static str,
    pub min_mana_value: u8,
    pub max_mana_value: Option<u8>,
    /// Is one or more of these colors (0-4, WUBRG); none for any spell.
    pub colors: &'static [u8],
    pub multicolored: bool,
    /// Is the color chosen for the source.
    pub chosen_color: bool,
    /// Is a commander its caster owns.
    pub commander: bool,
    /// Has {X} in its mana cost.
    pub has_x: bool,
    pub targets: W4cCasttrigTargets,
    pub amount: W4cCasttrigAmount,
    /// Has cascade, printed or given to it as it's cast.
    pub cascade: bool,
    /// "if at least [this much] mana was spent to cast it"
    pub min_mana_spent: u8,
    /// "if the amount of mana spent to cast it was less than its mana value"
    pub underpaid: bool,
    /// Was cast from its caster's hand.
    pub from_hand: bool,
    /// The first spell its caster cast this turn that every other part fits.
    pub first: bool,
}

impl W4cCasttrigSpell {
    pub const fn by(who: W4cCasttrigWho) -> W4cCasttrigSpell {
        W4cCasttrigSpell {
            who,
            kind: W4cCasttrigKind::Any,
            subtype: "",
            min_mana_value: 0,
            max_mana_value: None,
            colors: &[],
            multicolored: false,
            chosen_color: false,
            commander: false,
            has_x: false,
            targets: W4cCasttrigTargets::Any,
            amount: W4cCasttrigAmount::Targets,
            cascade: false,
            min_mana_spent: 0,
            underpaid: false,
            from_hand: false,
            first: false,
        }
    }

    /// `by`, of this kind.
    pub const fn of(who: W4cCasttrigWho, kind: W4cCasttrigKind) -> W4cCasttrigSpell {
        W4cCasttrigSpell {
            kind,
            ..W4cCasttrigSpell::by(who)
        }
    }
}

/// Where a card goes from the graveyard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigTo {
    Hand,
    Battlefield,
    BattlefieldTapped,
}

/// This lane's effects ([`Effect::LaneW4cCasttrig`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCasttrigEffect {
    /// "Return this card from your graveyard to ...", if it's still there.
    ReturnSource(W4cCasttrigTo),
    /// "Exile this card from your graveyard. If you do, ...": the rest only happens if it was there.
    ExileSourceOrStop,
    /// `amount` +1/+1 counters on each token the last effect created.
    CountersOnCreated,
    /// "If [the trigger's number] is `n` or more, `then`. Otherwise, `otherwise`."
    IfAtLeast {
        n: i32,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// This much damage to "that player", whoever it is: `Recipient::OpponentThatPlayer` is always the
    /// opponent with two players.
    DamageThatPlayer(i32),
    /// Copy the spell or ability [`W4cCasttrigEvent::YouAimAtOnlyThis`] triggered for, even if it has
    /// left the stack; you may choose new targets for the copy (CR 707.10c).
    CopyCause,
    /// "Search your library and/or graveyard for a card named [one of these], reveal it, and put it into
    /// your hand. If you search your library this way, shuffle." Asks whether to search the library
    /// ([`LpPbWhy::SearchLibraryToo`]).
    SearchNamed(&'static [&'static str]),
    /// The graveyard's part of it, once the library was searched (`library`) or not: nothing if a card
    /// was found there. Declining is having searched only the library.
    OrFromGraveyard {
        names: &'static [&'static str],
        library: bool,
    },
    /// "Untap each creature you control with a counter on it."
    UntapYoursWithCounters,
}

#[derive(Clone, Debug, Default)]
pub struct W4cCasttrigState {
    /// A card with one of this lane's triggers is in the game.
    pub on: bool,
    /// The subtypes a "dies" trigger in the game asks about.
    pub subtypes: Vec<&'static str>,
    /// Counts events: effects, and rounds of state-based actions.
    pub tick: u32,
    /// The event each card with a "dies" trigger last reached a graveyard in: (card, zcc, tick).
    pub arrived: Vec<(ObjId, u32, u32)>,
    /// The creature now going from the battlefield to a graveyard, and those of `subtypes` it had.
    pub dying: Option<(ObjId, Vec<&'static str>)>,
    /// The spells cast in turn `casts_turn`, in order.
    pub(super) casts: Vec<Cast>,
    pub casts_turn: u32,
    /// What each "aim at only this" source is to copy, as it was: (the source, its zcc, the item). A
    /// source that left and came back is another object, with its own (CR 400.7).
    pub causes: Vec<(ObjId, u32, StackItem)>,
    /// The names being searched for, while the player is asked whether to search the library.
    pub search: Option<&'static [&'static str]>,
    /// The cards with those names in the library as it's searched.
    pub looked: Vec<ObjId>,
}

/// An ability that watches: whose it is, the card, the trigger's index, the trigger.
type Watcher = (PlayerId, ObjId, usize, W4cCasttrigWhen);

/// A spell as it was cast.
#[derive(Clone, Debug)]
pub(super) struct Cast {
    card: ObjId,
    by: PlayerId,
    types: Types,
    /// It isn't an Omen half, which has none of the card's creature types.
    subtypes: bool,
    mana_value: u32,
    has_x: bool,
    x: u8,
    colors: [bool; 5],
    commander: bool,
    targets: Vec<Chosen>,
    cascade: bool,
    mana_spent: u32,
    from_hand: bool,
}

/// The colors of a mana cost (CR 105.2).
fn cost_colors(c: &ManaCost) -> [bool; 5] {
    let mut out = [false; 5];
    for (k, on) in out.iter_mut().enumerate() {
        let mut hybrid = PAIRS.iter().zip(c.hybrid);
        *on = c.colored[k] > 0 || c.twobrid[k] > 0 || hybrid.any(|(&(a, b), n)| n > 0 && (a == k || b == k));
    }
    out
}

impl Game {
    pub(super) fn w4ccasttrig_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let mut subs = Vec::new();
        let mut on = false;
        for t in d.triggers.iter().chain(d.back.iter().flat_map(|b| &b.triggers)) {
            if let When::W4cCasttrig(w) = t.when {
                on = true;
                if let W4cCasttrigEvent::CreatureOfYoursDies(s) = w.event {
                    subs.push(s);
                }
            }
        }
        self.w4ccasttrig.on |= on;
        for s in subs {
            if !self.w4ccasttrig.subtypes.contains(&s) {
                self.w4ccasttrig.subtypes.push(s);
            }
        }
    }

    /// Every ability of this lane that works now: permanents' in battlefield order, then the
    /// graveyards' in seat order. Players who left have neither.
    fn w4ccasttrig_watchers(&self) -> Vec<Watcher> {
        let mut out = Vec::new();
        let mut look = |p: PlayerId, x: ObjId, from: W4cCasttrigFrom| {
            for (n, t) in self.def_of(x).triggers.iter().enumerate() {
                if let When::W4cCasttrig(w) = t.when {
                    if w.from == from {
                        out.push((p, x, n, w));
                    }
                }
            }
        };
        for &x in &self.battlefield {
            if !self.lost_abilities(x) {
                look(self.obj(x).controller, x, W4cCasttrigFrom::Battlefield);
            }
        }
        for p in self.seats() {
            for &x in &self.players[p].graveyard {
                look(p, x, W4cCasttrigFrom::Graveyard);
            }
        }
        out
    }

    /// The ability triggers, if its intervening "if" holds (CR 603.4).
    fn w4ccasttrig_push(&mut self, w: Watcher, extra: Option<ObjId>, about: Option<PlayerId>, amount: i32) {
        let (p, x, n, when) = w;
        if !self.condition_holds(&self.def_of(x).triggers[n].ability, p, x) {
            return;
        }
        let fixed =
            when.from == W4cCasttrigFrom::Graveyard || when.event == W4cCasttrigEvent::YouAimAtOnlyThis;
        self.triggered.push(StackItem {
            kind: StackKind::Trigger(n),
            extra,
            about,
            amount,
            // The card as it is now, even if it leaves before this is on the stack.
            source_zcc: fixed.then_some(self.obj(x).zcc),
            ..Game::casting(x, p)
        });
    }

    /// Whether the waiting trigger is of a card in a graveyard: not one of a permanent its
    /// controller controls, so nothing makes it trigger an additional time.
    pub(super) fn w4ccasttrig_not_a_permanents(&self, item: &StackItem) -> bool {
        let StackKind::Trigger(n) = item.kind else {
            return false;
        };
        let when = self.def_of(item.source).triggers.get(n).map(|t| t.when);
        matches!(when, Some(When::W4cCasttrig(w)) if w.from == W4cCasttrigFrom::Graveyard)
    }

    // ---- Casting ----

    /// `item` was cast (CR 601.2i).
    pub(super) fn w4ccasttrig_spell_cast(&mut self, item: &StackItem) {
        let cast = self.w4ccasttrig_cast(item);
        if self.w4ccasttrig.casts_turn != self.turn {
            self.w4ccasttrig.casts_turn = self.turn;
            self.w4ccasttrig.casts.clear();
        }
        let earlier = self.w4ccasttrig.casts.clone();
        self.w4ccasttrig.casts.push(cast.clone());
        if cast.types.instant || cast.types.sorcery {
            self.w4ccasttrig_aimed(item);
        }
        for w in self.w4ccasttrig_watchers() {
            let W4cCasttrigEvent::Casts(s) = w.3.event else {
                continue;
            };
            let same = |c: &Cast| c.by == cast.by && self.w4ccasttrig_fits(c, s, w.0, w.1);
            if self.w4ccasttrig_fits(&cast, s, w.0, w.1) && !(s.first && earlier.iter().any(same)) {
                let amount = match s.amount {
                    W4cCasttrigAmount::Targets => cast.targets.len() as i32,
                    W4cCasttrigAmount::X => i32::from(cast.x),
                    W4cCasttrigAmount::Colors => cast.colors.iter().filter(|&&c| c).count() as i32,
                    W4cCasttrigAmount::ManaSpent => cast.mana_spent as i32,
                };
                self.w4ccasttrig_push(w, Some(cast.card), Some(cast.by), amount);
            }
        }
    }

    /// Whether `card`, being cast by `p` with these types, has cascade (CR 702.85): printed, or given by
    /// something, which is a cascade ability waiting that is about this spell. Two of those only turn
    /// out to have given it as they resolve ("the first spell ..."): asked here as they ask then.
    fn w4ccasttrig_cascade(&self, p: PlayerId, card: ObjId, types: Types) -> bool {
        let cascade = |a: &Ability| a.effects.contains(&Effect::Cascade);
        let own = |w: When| matches!(w, When::CastThisSpell | When::YouCastThis);
        let triggers = &self.def_of(card).triggers;
        let given = |i: &StackItem| {
            matches!(i.kind, StackKind::Trigger(_)) && i.extra == Some(card) && {
                let a = self.ability_of(i);
                cascade(a)
                    && a.effects.iter().all(|e| match e {
                        Effect::StopUnlessFirstTreasureSpellThisTurn => {
                            self.treasure_mana_spent(card)
                                && !self.treasure_spell_turn.contains(&(i.source, self.turn))
                        }
                        Effect::LaneLpD(LpDEffect::StopUnlessFirstSpellCastFromExileThisTurn) => {
                            self.lp_d.first_exile_cast[p] == (self.turn, Some(card))
                        }
                        _ => true,
                    })
            }
        };
        // Quandrix, the Proof's triggers just after this is asked, for the same spells (CR 601.2i: at
        // the same time).
        let quandrix = |x: ObjId| {
            !self.lost_abilities(x)
                && self
                    .def_of(x)
                    .triggers
                    .iter()
                    .any(|t| t.when == When::YouCastInstantOrSorceryFromHand && cascade(&t.ability))
        };
        triggers.iter().any(|t| own(t.when) && cascade(&t.ability))
            || self.triggered.iter().any(given)
            || ((types.instant || types.sorcery)
                && self.obj(card).from_hand
                && self.permanents(p).any(quandrix))
    }

    fn w4ccasttrig_cast(&self, item: &StackItem) -> Cast {
        let (card, by) = (item.source, item.controller);
        let d = self.def_of(card);
        let split = d.subsystems.split_card;
        let half = d.omen.as_ref().filter(|_| item.mode == Some(OMEN_MODE) && !split);
        let small = d.mana_ext.prototype.filter(|_| item.alt);
        let cost = match (half, small) {
            (Some(o), _) => o.cost,
            (_, Some((cost, ..))) => cost,
            _ => self.cast_mana_cost(item), // a split card's half, or both fused
        };
        let mut colors = self.colors_of(card);
        // All false: something makes every spell colorless (Mycosynth Lattice), or it has none.
        if colors != [false; 5] {
            if let Some((_, _, _, c)) = small {
                colors = c;
            } else if half.is_some() || split || d.zones.room {
                colors = cost_colors(&cost);
            }
        }
        Cast {
            card,
            by,
            types: self.w3ck_cast_types(card, item.mode),
            subtypes: half.is_none() || d.zones.room,
            mana_value: cost.mana_value() + u32::from(cost.x) * u32::from(item.x),
            has_x: cost.x > 0,
            x: item.x,
            colors,
            commander: self.is_commander(card) && self.obj(card).owner == by,
            targets: item.targets.clone(),
            cascade: self.w4ccasttrig_cascade(by, card, self.w3ck_cast_types(card, item.mode)),
            mana_spent: self.obj(card).mana_spent,
            from_hand: self.obj(card).from_hand,
        }
    }

    /// Whether the cast is what `source`'s ability, `you`'s, looks for.
    fn w4ccasttrig_fits(&self, c: &Cast, s: W4cCasttrigSpell, you: PlayerId, source: ObjId) -> bool {
        let who = match s.who {
            W4cCasttrigWho::You => c.by == you,
            W4cCasttrigWho::Opponent => c.by != you,
            W4cCasttrigWho::Anyone => true,
            W4cCasttrigWho::EnchantedPlayer => self.obj(source).enchanted_player == Some(c.by),
        };
        let t = c.types;
        let kind = match s.kind {
            W4cCasttrigKind::Any => true,
            W4cCasttrigKind::Creature => t.creature,
            W4cCasttrigKind::Noncreature => !t.creature,
            W4cCasttrigKind::Artifact => t.artifact,
            W4cCasttrigKind::Instant => t.instant,
            W4cCasttrigKind::InstantOrSorcery => t.instant || t.sorcery,
            W4cCasttrigKind::Enchantment => t.enchantment,
        };
        let creature = |x: ObjId| self.obj(x).zone == Zone::Battlefield && self.types_of(x).creature;
        let targets = match s.targets {
            W4cCasttrigTargets::Any => true,
            W4cCasttrigTargets::OneOrMore => !c.targets.is_empty(),
            W4cCasttrigTargets::YourCreature => c.targets.iter().any(|t| match *t {
                Chosen::Object(x, _) => creature(x) && self.obj(x).controller == you,
                Chosen::Player(_) => false,
            }),
            W4cCasttrigTargets::OpponentOrTheirCreature => c.targets.iter().any(|t| match *t {
                Chosen::Object(x, _) => creature(x) && self.obj(x).controller != you,
                Chosen::Player(q) => q != you,
            }),
            W4cCasttrigTargets::YourModified => c.targets.iter().any(|t| match *t {
                Chosen::Object(x, _) => self.obj(x).controller == you && self.lph_is_modified(x),
                Chosen::Player(_) => false,
            }),
        };
        let chosen = self.obj(source).chosen_color;
        who && kind
            && targets
            && (s.subtype.is_empty() || (c.subtypes && self.has_subtype(c.card, s.subtype)))
            && c.mana_value >= u32::from(s.min_mana_value)
            && s.max_mana_value.is_none_or(|n| c.mana_value <= u32::from(n))
            && (s.colors.is_empty() || s.colors.iter().any(|&k| c.colors[k as usize]))
            && (!s.multicolored || c.colors.iter().filter(|&&k| k).count() > 1)
            && (!s.chosen_color || chosen.is_some_and(|k| c.colors[k as usize]))
            && (!s.commander || c.commander)
            && (!s.has_x || c.has_x)
            && (!s.cascade || c.cascade)
            && c.mana_spent >= u32::from(s.min_mana_spent)
            && (!s.underpaid || c.mana_spent < c.mana_value)
            && (!s.from_hand || c.from_hand)
    }

    /// `item`, an instant or sorcery spell just cast or an ability just activated: triggers the
    /// permanents of its controller that are all it targets. Copies are neither cast nor activated.
    pub(super) fn w4ccasttrig_aimed(&mut self, item: &StackItem) {
        for w in self.w4ccasttrig_watchers() {
            let zcc = self.obj(w.1).zcc;
            let this = Chosen::Object(w.1, zcc);
            if w.3.event == W4cCasttrigEvent::YouAimAtOnlyThis
                && w.0 == item.controller
                && !item.targets.is_empty()
                && item.targets.iter().all(|&t| t == this)
                && self.first_trigger_this_turn(w.1, w.2)
            {
                self.w4ccasttrig.causes.retain(|e| (e.0, e.1) != (w.1, zcc));
                self.w4ccasttrig.causes.push((w.1, zcc, item.clone()));
                self.w4ccasttrig_push(w, Some(item.source), None, 0);
            }
        }
    }

    // ---- Zone changes ----

    /// `id` is about to go from the battlefield to a graveyard.
    pub(super) fn w4ccasttrig_dying(&mut self, id: ObjId) {
        let had = if self.types_of(id).creature {
            let subs = self.w4ccasttrig.subtypes.iter().copied();
            subs.filter(|s| self.has_subtype(id, s)).collect()
        } else {
            Vec::new()
        };
        self.w4ccasttrig.dying = Some((id, had));
    }

    /// `id` just moved to a graveyard; `last` controlled it if it was a permanent.
    pub(super) fn w4ccasttrig_to_graveyard(&mut self, id: ObjId, from: Zone, last: PlayerId) {
        let watches = self.def_of(id).triggers.iter().any(|t| {
            matches!(t.when, When::W4cCasttrig(w)
                if matches!(w.event, W4cCasttrigEvent::CreatureOfYoursDies(_)))
        });
        if watches {
            let entry = (id, self.obj(id).zcc, self.w4ccasttrig.tick);
            self.w4ccasttrig.arrived.retain(|e| e.0 != id);
            self.w4ccasttrig.arrived.push(entry);
        }
        if from != Zone::Battlefield {
            return;
        }
        let Some((_, had)) = self.w4ccasttrig.dying.take().filter(|d| d.0 == id) else {
            return;
        };
        if had.is_empty() {
            return;
        }
        for w in self.w4ccasttrig_watchers() {
            let now = (w.1, self.obj(w.1).zcc, self.w4ccasttrig.tick);
            let fits = matches!(w.3.event, W4cCasttrigEvent::CreatureOfYoursDies(s) if had.contains(&s));
            if fits && w.0 == last && !self.w4ccasttrig.arrived.contains(&now) {
                self.w4ccasttrig_push(w, Some(id), None, 0);
            }
        }
    }

    // ---- Players and steps ----

    /// `p` gained `n` life, more than none.
    pub(super) fn w4ccasttrig_gained_life(&mut self, p: PlayerId, n: i32) {
        for w in self.w4ccasttrig_watchers() {
            if w.3.event == W4cCasttrigEvent::OpponentGainsLife && w.0 != p {
                self.w4ccasttrig_push(w, None, Some(p), n);
            }
        }
    }

    /// `p` drew their second card this turn.
    pub(super) fn w4ccasttrig_second_draw(&mut self, p: PlayerId) {
        for w in self.w4ccasttrig_watchers() {
            if w.3.event == W4cCasttrigEvent::OpponentDrawsSecond && w.0 != p {
                self.w4ccasttrig_push(w, None, Some(p), 0);
            }
        }
    }

    /// The beginning of combat on `p`'s turn.
    pub(super) fn w4ccasttrig_combat(&mut self, p: PlayerId) {
        let (turn, died) = self.creatures_died;
        let died = if turn == self.turn { died } else { 0 };
        for w in self.w4ccasttrig_watchers() {
            let enough =
                matches!(w.3.event, W4cCasttrigEvent::YourCombatAfterDeaths(n) if died >= u32::from(n));
            if enough && w.0 == p {
                self.w4ccasttrig_push(w, None, None, 0);
            }
        }
    }

    /// The beginning of `p`'s end step.
    pub(super) fn w4ccasttrig_end_step(&mut self, p: PlayerId) {
        for w in self.w4ccasttrig_watchers() {
            if w.3.event == W4cCasttrigEvent::YourEndStep && w.0 == p {
                self.w4ccasttrig_push(w, None, None, 0);
            }
        }
    }

    /// `who` lost the game, which goes on; their objects are still here.
    pub(super) fn w4ccasttrig_players_lost(&mut self, who: &[PlayerId]) {
        for w in self.w4ccasttrig_watchers() {
            let host = self.obj(w.1).enchanted_player;
            if w.3.event == W4cCasttrigEvent::EnchantedPlayerLoses
                && host.is_some_and(|q| who.contains(&q))
                && !who.contains(&w.0)
            {
                let n = self.w3ch_count_on(w.1, W3cHKinds::OWN);
                self.w4ccasttrig_push(w, None, None, n);
            }
        }
    }

    /// CR 704.5m: this lane's Auras whose enchanted player has left go to the graveyard.
    pub(super) fn w4ccasttrig_auras_on_no_one(&self, dies: &mut Vec<ObjId>) {
        for &x in &self.battlefield {
            let mine = self.def_of(x).triggers.iter().any(|t| {
                matches!(t.when, When::W4cCasttrig(w) if w.event == W4cCasttrigEvent::EnchantedPlayerLoses)
            });
            let gone = self.obj(x).enchanted_player.is_some_and(|q| self.has_left(q));
            if mine && gone && !dies.contains(&x) {
                dies.push(x);
            }
        }
    }

    // ---- Effects ----

    /// Runs `effects` next, before the rest of the resolving ability.
    fn w4ccasttrig_next(&mut self, effects: &'static [Effect]) {
        if let Some(r) = self.resolving.as_mut() {
            for &e in effects.iter().rev() {
                r.remaining.push_front(e);
            }
        }
    }

    /// The answer to [`W4cCasttrigEffect::SearchNamed`]'s question. The library is searched first, with
    /// the engine's own search (what changes or watches searches applies); the graveyard is public.
    pub(super) fn w4ccasttrig_search(&mut self, p: PlayerId, library: bool) {
        let Some(names) = self.w4ccasttrig.search.take() else {
            return;
        };
        let what = SearchFor::Named(names);
        self.w4ccasttrig.looked = if library {
            self.library_matches(p, what)
        } else {
            Vec::new()
        };
        if let Some(r) = self.resolving.as_mut() {
            let rest = W4cCasttrigEffect::OrFromGraveyard { names, library };
            r.remaining.push_front(Effect::LaneW4cCasttrig(rest));
            if library {
                r.remaining.push_front(Effect::Search {
                    what,
                    to: SearchTo::Hand,
                    n: 1,
                    kicked_n: None,
                });
            }
        }
    }

    pub(super) fn w4ccasttrig_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCasttrigEffect) {
        let there = self.obj(item.source).zone == Zone::Graveyard && self.still_same_source(item);
        match e {
            W4cCasttrigEffect::ReturnSource(to) if there => {
                let back = match to {
                    W4cCasttrigTo::Hand => Effect::ReturnSelfToHand,
                    W4cCasttrigTo::Battlefield => Effect::ReturnSelfFromGraveyard,
                    W4cCasttrigTo::BattlefieldTapped => Effect::ReturnSelfTapped,
                };
                self.run_effect(item, legal, back);
            }
            W4cCasttrigEffect::ReturnSource(_) => {}
            W4cCasttrigEffect::ExileSourceOrStop if there => self.move_to(item.source, Zone::Exile),
            W4cCasttrigEffect::ExileSourceOrStop => {
                if let Some(r) = self.resolving.as_mut() {
                    r.remaining.clear();
                }
            }
            W4cCasttrigEffect::CountersOnCreated => {
                if item.amount > 0 {
                    for t in self.last_created.clone() {
                        self.add_counters(t, item.amount);
                    }
                }
            }
            W4cCasttrigEffect::IfAtLeast { n, then, otherwise } => {
                self.w4ccasttrig_next(if item.amount >= n { then } else { otherwise });
            }
            W4cCasttrigEffect::DamageThatPlayer(amount) => {
                let q = self.that_player(item);
                if self.has_left(q) {
                    return; // no one to damage (CR 800.4a)
                }
                let hit = Effect::Damage {
                    amount,
                    kicked: None,
                    to: Recipient::Seat(q as u8),
                };
                self.run_effect(item, legal, hit);
            }
            W4cCasttrigEffect::CopyCause => {
                let mut causes = self.w4ccasttrig.causes.iter();
                let mine = causes.find(|e| (e.0, Some(e.1)) == (item.source, item.source_zcc));
                let Some(cause) = mine.map(|e| e.2.clone()) else {
                    return;
                };
                let (p, card, spell) = (item.controller, cause.source, cause.kind == StackKind::Spell);
                self.pending_copies.push(StackItem {
                    kind: if spell { StackKind::SpellCopy } else { cause.kind },
                    controller: p,
                    source_zcc: if spell { None } else { cause.source_zcc },
                    ..cause
                });
                if spell {
                    self.copied_or_cast_instant_sorcery(p, card);
                }
            }
            W4cCasttrigEffect::SearchNamed(names) => {
                self.w4ccasttrig.search = Some(names);
                let (p, source) = (item.controller, item.source);
                let ask = Decision::LpPbAsk {
                    source,
                    player: p,
                    why: LpPbWhy::SearchLibraryToo,
                };
                self.ask(p, ask);
            }
            W4cCasttrigEffect::OrFromGraveyard { names, library } => {
                let looked = std::mem::take(&mut self.w4ccasttrig.looked);
                if looked.iter().any(|&c| self.obj(c).zone != Zone::Library) {
                    return; // found in the library
                }
                let p = item.controller;
                let graveyard = self.players[p].graveyard.iter().copied();
                let cards: Vec<ObjId> = graveyard
                    .filter(|&c| names.contains(&self.def_of(c).name.as_str()))
                    .collect();
                if cards.len() == 1 && !library {
                    // Only the graveyard was searched, a public zone: it's found (CR 701.23b).
                    self.move_to(cards[0], Zone::Hand);
                } else if !cards.is_empty() {
                    let pick = Decision::LookPick {
                        cards,
                        pick: Pick::Any,
                        to: LookTo::Hand,
                        rest: None,
                    };
                    self.ask(p, pick);
                }
            }
            W4cCasttrigEffect::UntapYoursWithCounters => {
                let mine: Vec<ObjId> = self
                    .permanents(item.controller)
                    .filter(|&x| self.types_of(x).creature && self.w3ch_count_on(x, W3cHKinds::Any) > 0)
                    .collect();
                for x in mine {
                    self.untap_by_effect(x);
                }
            }
        }
    }
}
