//! Push 5 core, lane cnt2: counts and count-driven effects that parked demand cards asked for.
//! Every piece is an additive enum variant read only by a card that uses it, and the few hooks in
//! shared code run only in games with such a card (`W5cCnt2State::on`), so no existing card or game
//! changes; every choice is the player's, through decisions that already exist (targets,
//! `Decision::Search`, the mana color choice).
//!
//! - **Counts** ([`W3cACount::W5cCnt2`] with a [`W5cCnt2Count`]), usable by every lane-A count user
//!   (damage, draw, tokens, counters, pump, statics, `cda`, mana):
//!   - `OpponentsWithMoreCardsInHand`: "each opponent who has more cards in hand than you";
//!   - `GreatestCommanderMv { controlled }`: "the greatest mana value among commanders you control"
//!     (`true`: your commanders on the battlefield or on the stack under your control) / "among your
//!     commanders" (`false`: the commanders you own, wherever they are);
//!   - `MulticoloredPermanents`: "each multicolored permanent you control";
//!   - `MostCreaturesSharingAType`: "the greatest number of creatures you control that have a
//!     creature type in common" (changeling: every creature type, CR 702.73a).
//! - **Effects** ([`Effect::LaneW5cCnt2`] with a [`W5cCnt2Effect`]), each count taken as it resolves:
//!   - `Earthbend { slot, count }`: "earthbend X" (core lane PA's earthbend with N the count);
//!   - `SearchBasicsTapped(count)`: "search your library for up to X basic land cards, put them onto
//!     the battlefield tapped, then shuffle";
//!   - `Investigate { def, count }`: "investigate once for each ..." (each one a real investigate);
//!   - `LifeBecomesHalfStarting`: "your life total becomes half your starting life total, rounded
//!     up" (CR 119.5: you gain or lose the difference);
//!   - `ShuffleNonlandGraveyardGainLife`: "Shuffle all nonland cards from your graveyard into your
//!     library. You gain life equal to the number of cards shuffled into your library this way.";
//!   - `RevealUntilCreatureCards(count)`: "reveal cards from the top of your library until you
//!     reveal that many creature cards. Put all creature cards revealed this way onto the
//!     battlefield, then shuffle the rest of the revealed cards into your library." They enter
//!     together (CR 603.6a): `entered_together`, and each one's plain "another creature /
//!     permanent you control enters" abilities see those put there before it.
//! - **Card text** ([`W5cCnt2Ext`] on `LpPbExt::w5c_cnt2`; its hooks run only in games with such a
//!   card, `W5cCnt2State::on`):
//!   - `enters_kind_counters`: "This artifact enters with a number of [kind] counters on it equal
//!     to [count]" (counted as it enters, with it on the battlefield);
//!   - `immune_to_combat_damage`: "Prevent all combat damage that would be dealt to [this]".
//! - **Trigger** ([`When::LaneW5cCnt2`], same gate): `SubtypeYouControlDies(sub)`: "Whenever a
//!   [subtype] you control dies", this permanent included, read as it last existed, with the
//!   creature that died as the triggering object (so "its power" is its last-known power); the
//!   subtype is looked up before the creature moves (an effect's "becomes a Mutant" included).
//!   Its power as it died is kept on the trigger, read by the count `DiedPower` (a creature back
//!   on the battlefield by then, from undying, is a new object: CR 400.7). This permanent's own
//!   such ability doesn't trigger when it had lost its abilities as it died.
//! - **Scope** (`Scope::W5cCnt2YourArtifactCreaturesOrSubtype`): "Artifact creatures and Heroes you
//!   control", each creature once.
//! - **Target check** (`LpPdCheck::W5cCnt2LandCreatureOrNonbasicLand`, on a land filter): "target
//!   land creature or nonbasic land".
//!
//! Caps: `MostCreaturesSharingAType` tries the creature types your creatures print or were given
//! by an effect (`lpv_creature_types`), each checked with the full subtype read; a type that only
//! a static ability grants and that no creature of yours prints or was given isn't tried.

use super::*;
use crate::effect::LpPaEffect;
use crate::game::w3c_a::W3cACount;

/// The lane's counts (`W3cACount::W5cCnt2`), for the player "you".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCnt2Count {
    /// How many opponents (still in the game) have more cards in hand than you.
    OpponentsWithMoreCardsInHand,
    /// The greatest mana value among your commanders: `true` those you control (on the
    /// battlefield, or a spell on the stack), `false` those you own wherever they are. 0 with none.
    GreatestCommanderMv { controlled: bool },
    /// Multicolored permanents you control.
    MulticoloredPermanents,
    /// The greatest number of creatures you control that share a creature type.
    MostCreaturesSharingAType,
    /// The greatest number of creatures a player (still in the game) controls.
    GreatestCreaturesAPlayerControls,
    /// In a `W5cCnt2When::SubtypeYouControlDies` trigger: the power of the creature that died, as
    /// it last existed on the battlefield (CR 608.2h), kept on the trigger as it triggered, so a
    /// creature back on the battlefield by then (undying) is still read as it died (CR 400.7).
    DiedPower,
}

/// The lane's text on a card (`LpPbExt::w5c_cnt2`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W5cCnt2Ext {
    /// "This artifact enters with a number of [its kind of] counters on it equal to [count]."
    pub enters_kind_counters: Option<W3cACount>,
    /// "Prevent all combat damage that would be dealt to [this permanent]."
    pub immune_to_combat_damage: bool,
}

impl W5cCnt2Ext {
    fn any(&self) -> bool {
        self.enters_kind_counters.is_some() || self.immune_to_combat_damage
    }
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cCnt2State {
    /// A card with `W5cCnt2Ext` text or a [`W5cCnt2When`] trigger is in the game.
    pub on: bool,
    /// The creature dying right now had lost its abilities on the battlefield (checked before it
    /// moves), so its own `W5cCnt2When` abilities don't trigger.
    pub dying_without_abilities: Option<ObjId>,
}

/// The lane's triggers ([`When::LaneW5cCnt2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCnt2When {
    /// "Whenever a [subtype] you control dies" (this one included when it's that subtype), with
    /// the creature that died as the triggering object.
    SubtypeYouControlDies(&'static str),
}

/// The lane's effects ([`Effect::LaneW5cCnt2`]). Each count is taken as the effect runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cCnt2Effect {
    /// Earthbend X on the land in target slot `slot`, X the count (at most 255).
    Earthbend { slot: u8, count: &'static W3cACount },
    /// Search your library for up to X basic land cards, onto the battlefield tapped, then shuffle.
    SearchBasicsTapped(&'static W3cACount),
    /// Investigate X times (`def`: the Clue).
    Investigate { def: usize, count: &'static W3cACount },
    /// Your life total becomes half your starting life total, rounded up.
    LifeBecomesHalfStarting,
    /// Shuffle all nonland cards from your graveyard into your library; gain that much life.
    ShuffleNonlandGraveyardGainLife,
    /// Reveal from the top until X creature cards; those onto the battlefield, the rest shuffled in.
    RevealUntilCreatureCards(&'static W3cACount),
}

impl Game {
    pub(super) fn w5ccnt2_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w5ccnt2.on |= std::iter::once(d).chain(d.back.as_deref()).any(|f| {
            f.lp_pb.w5c_cnt2.any() || f.triggers.iter().any(|t| matches!(t.when, When::LaneW5cCnt2(_)))
        });
    }

    /// A creature `id` that `p` controlled died: `W5cCnt2When::SubtypeYouControlDies` abilities of
    /// `p`'s permanents (and of `id` itself) trigger when it was that subtype as it last existed,
    /// with it as the triggering object (`extra`: its last-known power and so on).
    pub(super) fn w5ccnt2_creature_died(&mut self, id: ObjId, p: PlayerId) {
        let had = |g: &Game, s: &str| {
            g.def_of(id).subtypes.iter().any(|x| x == s) || g.obj(id).last_subtypes.contains(&s)
        };
        let own = self.w5ccnt2.dying_without_abilities.take() != Some(id);
        let watchers: Vec<ObjId> = std::iter::once(id)
            .filter(|_| own)
            .chain(self.permanents(p).filter(|&x| !self.lost_abilities(x)))
            .collect();
        let power = self.obj(id).last_power;
        for x in watchers {
            let whens: Vec<When> = self.def_of(x).triggers.iter().map(|t| t.when).collect();
            for (n, w) in whens.into_iter().enumerate() {
                if let When::LaneW5cCnt2(W5cCnt2When::SubtypeYouControlDies(sub)) = w {
                    if had(self, sub) {
                        self.triggered.push(StackItem {
                            kind: StackKind::Trigger(n),
                            extra: Some(id),
                            amount: power, // `W5cCnt2Count::DiedPower`
                            ..Game::casting(x, p)
                        });
                    }
                }
            }
        }
    }

    /// `cards` were put onto the battlefield at once, one by one (CR 603.6a): the shared
    /// `entered_together`, then each one's "whenever another creature / permanent you control
    /// enters" abilities trigger for those moved before it too (each moved later already saw it).
    fn w5ccnt2_entered_together(&mut self, cards: &[ObjId]) {
        self.entered_together(cards);
        for (i, &d) in cards.iter().enumerate() {
            if self.obj(d).zone != Zone::Battlefield || self.lost_abilities(d) {
                continue;
            }
            let p = self.obj(d).controller;
            let whens: Vec<When> = self.def_of(d).triggers.iter().map(|t| t.when).collect();
            for &x in &cards[..i] {
                let o = self.obj(x);
                if o.zone != Zone::Battlefield || o.controller != p {
                    continue;
                }
                let creature = self.types_of(x).creature;
                let artifact = self.types_of(x).artifact;
                let token = self.is_token(x);
                for (n, &w) in whens.iter().enumerate() {
                    let sees = match w {
                        When::AnotherPermanentYouControlEnters => true,
                        When::AnotherCreatureOrArtifactYouControlEnters => creature || artifact,
                        When::AnotherCreatureYouControlEnters => creature,
                        When::AnotherNontokenCreatureYouControlEnters => creature && !token,
                        _ => false,
                    };
                    // Soulbond's pairing is an intervening "if" (as in the shared enter path).
                    let pairs = self.def_of(d).triggers[n]
                        .ability
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::SoulbondPairWith(_)));
                    let paired = self.paired_partner(d).is_some() || self.paired_partner(x).is_some();
                    if !sees || (pairs && paired) {
                        continue;
                    }
                    let before = self.triggered.len();
                    self.triggered.push(StackItem {
                        kind: StackKind::Trigger(n),
                        extra: (w == When::AnotherPermanentYouControlEnters).then_some(x),
                        ..Game::casting(d, p)
                    });
                    self.fill_triggering(before, x);
                }
            }
        }
    }

    /// `W5cCnt2Ext::enters_kind_counters` as `id` enters (it's on the battlefield).
    pub(super) fn w5ccnt2_enter_kind_counters(&mut self, id: ObjId, controller: PlayerId) {
        let Some(c) = self.def_of(id).lp_pb.w5c_cnt2.enters_kind_counters else {
            return;
        };
        let n = self.w3ca_count_now(&c, controller, id).max(0);
        if n > 0 {
            self.obj_mut(id).kind_counters += n;
            self.counters_placed(controller, n);
        }
    }

    /// `W5cCnt2Ext::immune_to_combat_damage`: combat damage to `target` is prevented.
    pub(super) fn w5ccnt2_immune(&self, target: Target) -> bool {
        match target {
            Target::Object(id) => {
                self.obj(id).zone == Zone::Battlefield
                    && self.def_of(id).lp_pb.w5c_cnt2.immune_to_combat_damage
                    && !self.lost_abilities(id)
            }
            Target::Player(_) => false,
        }
    }

    /// The mana value of `id`, X included while it's a spell on the stack (CR 202.3e).
    fn w5ccnt2_mana_value(&self, id: ObjId) -> i32 {
        let cost = self.def_of(id).cost;
        let x = self
            .items
            .iter()
            .chain(self.resolving.as_ref().map(|r| &r.item))
            .find(|i| matches!(i.kind, StackKind::Spell | StackKind::SpellCopy) && i.source == id)
            .map_or(0, |i| u32::from(i.x));
        (cost.mana_value() + cost.x as u32 * x) as i32
    }

    /// `W3cACount::W5cCnt2` for player `you`.
    pub(super) fn w5ccnt2_count(&self, c: W5cCnt2Count, you: PlayerId, item: Option<&StackItem>) -> i32 {
        match c {
            W5cCnt2Count::OpponentsWithMoreCardsInHand => {
                let mine = self.players[you].hand.len();
                self.opponents(you)
                    .filter(|&q| self.players[q].hand.len() > mine)
                    .count() as i32
            }
            W5cCnt2Count::GreatestCommanderMv { controlled } => self
                .objects
                .iter()
                .filter(|o| self.is_commander(o.id))
                .filter(|o| {
                    if controlled {
                        matches!(o.zone, Zone::Battlefield | Zone::Stack) && o.controller == you
                    } else {
                        o.owner == you
                    }
                })
                .map(|o| self.w5ccnt2_mana_value(o.id))
                .max()
                .unwrap_or(0),
            W5cCnt2Count::MulticoloredPermanents => self
                .permanents(you)
                .filter(|&x| self.colors_of(x).iter().filter(|&&c| c).count() >= 2)
                .count() as i32,
            W5cCnt2Count::MostCreaturesSharingAType => {
                let creatures: Vec<ObjId> = self.creatures(you).collect();
                let every = |x: ObjId| {
                    self.def_of(x).changeling
                        || self.obj(x).copy_changeling
                        || self.type_changes(x).any(|c| c.all_creature_types)
                };
                let mut types: Vec<&str> = creatures
                    .iter()
                    .flat_map(|&x| self.lpv_creature_types(x))
                    .collect();
                types.sort_unstable();
                types.dedup();
                let all = creatures.iter().filter(|&&x| every(x)).count();
                types
                    .iter()
                    .map(|t| {
                        creatures
                            .iter()
                            .filter(|&&x| every(x) || self.has_subtype(x, t))
                            .count()
                    })
                    .max()
                    .unwrap_or(0)
                    .max(all) as i32
            }
            W5cCnt2Count::GreatestCreaturesAPlayerControls => {
                self.seats().map(|q| self.creatures(q).count()).max().unwrap_or(0) as i32
            }
            W5cCnt2Count::DiedPower => item.map_or(0, |i| i.amount),
        }
    }

    /// `Scope::W5cCnt2YourArtifactCreaturesOrSubtype`: an artifact creature, or a creature with
    /// this subtype (`id` already known to be a creature its controller controls).
    pub(super) fn w5ccnt2_artifact_or_subtype(&self, id: ObjId, sub: &str) -> bool {
        self.types_of(id).artifact || self.w3ck_lord_subtype(id, sub)
    }

    /// `LpPdCheck::W5cCnt2LandCreatureOrNonbasicLand`.
    pub(super) fn w5ccnt2_land_creature_or_nonbasic(&self, x: ObjId) -> bool {
        let t = self.types_of(x);
        t.land && (t.creature || !t.basic)
    }

    pub(super) fn w5ccnt2_effect(&mut self, item: &StackItem, legal: &[bool], e: W5cCnt2Effect) {
        let p = item.controller;
        match e {
            W5cCnt2Effect::Earthbend { slot, count } => {
                let n = self.w3ca_count_item(*count, item, legal).min(255) as u8;
                self.run_effect(item, legal, Effect::LaneLpPa(LpPaEffect::Earthbend { slot, n }));
            }
            W5cCnt2Effect::SearchBasicsTapped(count) => {
                let n = self.w3ca_count_item(*count, item, legal).min(255) as u8;
                if n > 0 {
                    let search = Effect::Search {
                        what: SearchFor::BasicLand,
                        to: SearchTo::Battlefield { tapped: true },
                        n,
                        kicked_n: None,
                    };
                    self.run_effect(item, legal, search);
                }
            }
            W5cCnt2Effect::Investigate { def, count } => {
                let n = self.w3ca_count_item(*count, item, legal).min(255) as u8;
                if n > 0 {
                    self.run_effect(item, legal, Effect::Investigate { def, n });
                }
            }
            W5cCnt2Effect::LifeBecomesHalfStarting => {
                let half = self.starting_life / 2 + self.starting_life % 2;
                let now = self.players[p].life;
                if half > now {
                    self.gain_life(p, half - now);
                } else if half < now {
                    self.lose_life(p, now - half);
                }
            }
            W5cCnt2Effect::ShuffleNonlandGraveyardGainLife => {
                let cards: Vec<ObjId> = self.players[p]
                    .graveyard
                    .iter()
                    .copied()
                    .filter(|&c| !self.types_of(c).land)
                    .collect();
                for &c in &cards {
                    self.move_to(c, Zone::Library);
                }
                let n = cards
                    .iter()
                    .filter(|&&c| self.obj(c).zone == Zone::Library)
                    .count() as i32;
                self.shuffle_library(p);
                if n > 0 {
                    self.gain_life(p, n);
                }
            }
            W5cCnt2Effect::RevealUntilCreatureCards(count) => {
                let want = self.w3ca_count_item(*count, item, legal).max(0) as usize;
                // The top of the library is its last card.
                let mut found = Vec::new();
                for &c in self.players[p].library.iter().rev() {
                    if found.len() >= want {
                        break;
                    }
                    if self.types_of(c).creature {
                        found.push(c);
                    }
                }
                found.retain(|&c| self.obj(c).zone == Zone::Library);
                for &c in &found {
                    self.move_to(c, Zone::Battlefield);
                }
                self.w5ccnt2_entered_together(&found);
                self.shuffle_library(p);
            }
        }
    }
}
