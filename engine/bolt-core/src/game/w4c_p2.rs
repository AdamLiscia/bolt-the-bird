//! Push 4 core, lane p2: giving other permanents (and cards in hand) abilities (CR 113.1c, 604.3,
//! 611.3, 613.1f): activated, triggered and mana abilities, and keywords that are such abilities
//! (melee, myriad, exalted, extort, fabricate, cycling).
//!
//! - [`W4cP2Ext::grants`]: a static ability, "[These] have [ability]", as [`W4cP2Grant`].
//! - [`W4cP2Effect::Give`] with [`W4cP2Ext::gifts`]: a resolved effect, "[These] gain [ability]" until
//!   end of turn, until your next turn or for as long as they stay ([`W4cP2Until`]).
//!
//! **How.** An object with a granted ability has its own changed copy of its card definition, with
//! the abilities added after its printed ones, and [`Game::def_of`] answers with it. So a granted
//! ability works wherever a printed one does: every trigger, `legal_actions`, the mana payer. The
//! object's controller controls the ability (CR 109.5, 603.3a), and {T} in it needs the object to be
//! free of summoning sickness (CR 302.6), as with its own. Two sources of one triggered ability are two
//! abilities (CR 702.83b, 702.101b, 702.121b). Copies read [`Object::def`], so a granted ability is
//! never copied (CR 707.2).
//!
//! [`Game::w4cp2_refresh`] works out who has what. It runs as a permanent has entered, between a
//! resolving ability's effects, in each pass of state-based actions, and as a step begins. It does
//! not run as a permanent leaves, so permanents that leave together still see each other's granted
//! abilities (CR 603.10a, 704.3).
//!
//! **Slots.** An added ability keeps its place in the list for as long as the object stays, and once
//! more after it moves. When it's lost its trigger becomes [`When::Never`] or its activation is
//! refused, so an ability already on the stack still resolves as itself (CR 113.7a).
//!
//! **"Loses all abilities".** In timestamp order (CR 613.7): an ability given before the loss is lost
//! with the rest, one given after it stays ([`W4cP2State::times`]). An object that has lost its abilities
//! and been given one since has a definition with only what it is and what it was given, and
//! `Game::lost_abilities` answers no for it.
//!
//! Everything is behind [`W4cP2State::on`], set only by a card with [`W4cP2Ext`]: without one, `def_of`
//! and every other hook do what they did.

use std::sync::Arc;

use super::w4c_borrow::W4cHome;
use super::*;
use crate::effect::Trigger;

/// An ability this lane can give.
#[derive(Clone, Debug, PartialEq)]
pub enum W4cP2Gives {
    Trigger(Box<Trigger>),
    /// Cycling is one of these, with `from_hand_discard`.
    Activated(Box<Activated>),
    /// "{T}: Add ..." : one mana of any of these, or (one color only) `amount` of it.
    Mana {
        source: ManaSource,
        amount: u8,
    },
    /// Myriad (CR 702.116), one instance.
    Myriad,
    /// A static ability, as an Equipment's "Equipped creature gets +2/+0."
    Static(Static),
    /// "Are [subtype]s in addition to their other types" (layer 4, so losing all abilities, layer 6,
    /// doesn't take it: CR 613.1d, 613.1f).
    Subtype(&'static str),
    /// A trigger of another card, with or without its own event (`live`), whose number the borrowed
    /// abilities use (lane borrow, game/w4c_borrow.rs).
    From {
        t: Box<Trigger>,
        home: W4cHome,
        live: bool,
    },
    /// A loyalty ability and its cost; `home` as an activated ability's (lane borrow).
    Loyalty {
        cost: i32,
        ability: Box<Ability>,
        home: Option<W4cHome>,
    },
}

impl W4cP2Gives {
    pub fn trigger(when: When, targets: Vec<Filter>, effects: Vec<Effect>) -> Arc<W4cP2Gives> {
        Arc::new(W4cP2Gives::Trigger(Box::new(Trigger {
            when,
            ability: Ability::new(targets, effects),
        })))
    }

    pub fn activated(a: Activated) -> Arc<W4cP2Gives> {
        Arc::new(W4cP2Gives::Activated(Box::new(a)))
    }

    /// "{T}: Add one mana of any color."
    pub fn any_color() -> Arc<W4cP2Gives> {
        Arc::new(W4cP2Gives::Mana {
            source: ManaSource::of(&crate::Color::ALL),
            amount: 1,
        })
    }
}

/// Which objects have an ability, from the side of the player whose permanent or effect gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cP2Who {
    /// Whose: "you control", "your opponents control", or anyone's ("All Slivers").
    pub controller: Controller,
    /// "Other": not the source.
    pub other: bool,
    pub creature: bool,
    pub artifact: bool,
    pub land: bool,
    pub legendary: bool,
    pub nontoken: bool,
    pub subtype: Option<&'static str>,
    /// "Commander creatures you own" (CR 903.3): yours by ownership, whoever controls them.
    pub commander_you_own: bool,
    /// "Enchanted creature", "Equipped creature": what the source is attached to.
    pub attached: bool,
    /// Cards in your hand, not permanents ("Each creature card in your hand").
    pub hand: bool,
}

impl W4cP2Who {
    /// "Creatures you control".
    pub const YOUR_CREATURES: W4cP2Who = W4cP2Who {
        controller: Controller::You,
        other: false,
        creature: true,
        artifact: false,
        land: false,
        legendary: false,
        nontoken: false,
        subtype: None,
        commander_you_own: false,
        attached: false,
        hand: false,
    };

    /// What the source is attached to, whoever controls it.
    pub const ATTACHED: W4cP2Who = W4cP2Who {
        controller: Controller::Any,
        creature: false,
        attached: true,
        ..W4cP2Who::YOUR_CREATURES
    };

    /// "Other creatures you control".
    pub const YOUR_OTHER_CREATURES: W4cP2Who = W4cP2Who {
        other: true,
        ..W4cP2Who::YOUR_CREATURES
    };

    /// "[Subtype]s you control" (permanents, not only creatures).
    pub const fn yours(sub: &'static str) -> W4cP2Who {
        W4cP2Who {
            creature: false,
            subtype: Some(sub),
            ..W4cP2Who::YOUR_CREATURES
        }
    }

    /// "All [subtype]s", whoever controls them.
    pub const fn all(sub: &'static str) -> W4cP2Who {
        W4cP2Who {
            controller: Controller::Any,
            ..W4cP2Who::yours(sub)
        }
    }

    /// "Commander creatures you own".
    pub const YOUR_COMMANDER_CREATURES: W4cP2Who = W4cP2Who {
        controller: Controller::Any,
        commander_you_own: true,
        ..W4cP2Who::YOUR_CREATURES
    };

    /// "Each creature card in your hand".
    pub const CREATURE_CARDS_IN_YOUR_HAND: W4cP2Who = W4cP2Who {
        hand: true,
        ..W4cP2Who::YOUR_CREATURES
    };

    /// "Each land card in your hand".
    pub const LAND_CARDS_IN_YOUR_HAND: W4cP2Who = W4cP2Who {
        creature: false,
        land: true,
        ..W4cP2Who::CREATURE_CARDS_IN_YOUR_HAND
    };
}

/// "[These] have [ability]", a permanent's static ability.
#[derive(Clone, Debug, PartialEq)]
pub struct W4cP2Grant {
    pub who: W4cP2Who,
    pub gives: Arc<W4cP2Gives>,
    /// Lieutenant: "As long as you control your commander, ...".
    pub if_you_control_your_commander: bool,
}

/// A card's lane p2 pieces (see [`crate::card::ManaExt::w4c_p2`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cP2Ext {
    pub grants: Vec<W4cP2Grant>,
    /// What this card's [`W4cP2Effect::Give`]s give, by the name the effect uses (the card's own name,
    /// so that it still resolves if its source has become something else).
    pub gifts: Vec<(&'static str, Arc<W4cP2Gives>)>,
    /// "Instant and sorcery spells you control have deathtouch." (Pestilent Spirit)
    pub spells_have_deathtouch: bool,
}

impl W4cP2Ext {
    /// Adds the static ability "[`who`] have [`gives`]".
    pub fn grant(&mut self, who: W4cP2Who, gives: Arc<W4cP2Gives>) {
        self.grants.push(W4cP2Grant {
            who,
            gives,
            if_you_control_your_commander: false,
        });
    }
}

/// Who a [`W4cP2Effect::Give`] gives its ability to. A group is fixed as it resolves (CR 611.2c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP2To {
    /// The permanent in this target slot.
    Slot(u8),
    /// Every target that's still legal ("any number of target creatures ... each").
    AllSlots,
    /// The source, if it's still the same object (CR 400.7).
    Source,
    Each(W4cP2Who),
}

/// How long a [`W4cP2Effect::Give`] lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP2Until {
    EndOfTurn,
    YourNextTurn,
    /// No duration: for as long as it stays on the battlefield (CR 611.2a, 400.7).
    Forever,
}

/// Lane p2's effects ([`Effect::LaneW4cP2`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP2Effect {
    /// "[These] gain [ability]": `gift` names one of [`W4cP2Ext::gifts`].
    Give {
        to: W4cP2To,
        gift: &'static str,
        until: W4cP2Until,
    },
    /// "[That player] loses the game." (CR 104.3e)
    LoseGame(Who),
    /// "[These] get +`power`/+`toughness` and gain [keywords] until end of turn."
    Pump {
        to: W4cP2To,
        power: i32,
        toughness: i32,
        keywords: Keywords,
    },
    /// "It and other creatures you control that share a creature type with it each get +`power`/+0 and
    /// gain [keywords] until end of turn." (Haunted One; "it" is the source)
    PumpSharingType { power: i32, keywords: Keywords },
    /// "Draw a card for each modified creature you control." (CR 700.9)
    DrawPerModified,
    /// "The next instant spell and the next sorcery spell you cast this turn each have cascade."
    NextInstantAndSorceryCascade,
    /// "Return this permanent to its owner's hand", if it's still the same object (CR 400.7).
    ReturnSource,
}

/// An ability a resolved effect gave.
#[derive(Clone, Debug)]
struct Given {
    id: ObjId,
    /// Where it was given: the battlefield, or the stack for a spell.
    zone: Zone,
    zcc: u32,
    gives: Arc<W4cP2Gives>,
    until: W4cP2Until,
    /// Whose effect it was, and the turn it began ("until your next turn").
    by: PlayerId,
    turn: u32,
    /// Its timestamp (CR 613.7b).
    time: u32,
}

/// Something whose timestamp matters: a permanent whose static ability gives or takes abilities (with
/// what it's attached to, as attaching makes a new one, CR 613.7e), or a loss of abilities `id` has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Timed {
    Static(ObjId, u32, Option<(ObjId, u32)>),
    /// A resolved effect made it lose its abilities, until `turn` (`TypeChange`): the nth such.
    Effect {
        id: ObjId,
        zcc: u32,
        turn: u32,
        nth: usize,
    },
    /// Tishana's Tidebinder (its number and zone-change count).
    Tidebinder {
        id: ObjId,
        zcc: u32,
        by: (ObjId, u32),
    },
}

/// An object's definition (`Object::def`), its face, whether it's face down, and its copy exceptions
/// (`w3c_c::W3cObj::form`).
type BaseKey = (usize, bool, bool, u32);

/// One added ability: its place in the list is kept while it's lost.
#[derive(Clone, Debug)]
pub(super) struct Slot {
    pub(super) gives: Arc<W4cP2Gives>,
    pub(super) live: bool,
}

/// An object's changed card definition.
#[derive(Clone, Debug)]
pub(super) struct Changed {
    /// Which definition it changes, to tell when the object has become something else.
    base: BaseKey,
    zcc: u32,
    /// It has lost its own abilities; what it was given since stays.
    stripped: bool,
    /// Where the added triggers and activated abilities begin.
    first_trigger: usize,
    first_activated: usize,
    pub(super) triggers: Vec<Slot>,
    pub(super) activated: Vec<Slot>,
    /// Loyalty abilities, after its own (lane borrow).
    loyalty: Vec<Slot>,
    first_loyalty: usize,
    /// Its mana ability with the added ones, if that changed it, and the amount of mana.
    pub(super) mana: Option<(ManaSource, u8)>,
    myriad: u8,
    statics: Vec<Static>,
    subtypes: Vec<&'static str>,
    pub(super) def: Arc<CardDef>,
}

impl Changed {
    /// Whether it has a trigger that an ability it borrowed names, perhaps later (a delayed one).
    fn lends_triggers(&self) -> bool {
        self.triggers
            .iter()
            .any(|s| matches!(&*s.gives, W4cP2Gives::From { .. }))
    }
}

/// Lane p2's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cP2State {
    /// Some object in the game has a lane p2 piece (never cleared).
    pub on: bool,
    /// By object number.
    pub(super) changed: Vec<Option<Box<Changed>>>,
    gifts: Vec<(&'static str, Arc<W4cP2Gives>)>,
    given: Vec<Given>,
    /// Dies triggers a copy was given (`Game::w4cp2_moved`), to trigger at the next refresh.
    late: Vec<StackItem>,
    /// When each of these was first seen (CR 613.7), and the last timestamp handed out.
    times: Vec<(Timed, u32)>,
    clock: u32,
    /// Smoldering Stagecoach: (player, turn, whether it's the next sorcery, else the next instant).
    cascades: Vec<(PlayerId, u32, bool)>,
    /// Some object has "instant and sorcery spells you control have deathtouch".
    deathtouch_seen: bool,
    /// "This ability triggers only once each turn": (source, its zone-change count, trigger, turn).
    triggered: Vec<(ObjId, u32, usize, u32)>,
}

/// What an object should have now.
#[derive(Clone, Debug, Default)]
pub(super) struct Wanted {
    pub(super) triggers: Vec<Arc<W4cP2Gives>>,
    pub(super) activated: Vec<Arc<W4cP2Gives>>,
    pub(super) loyalty: Vec<Arc<W4cP2Gives>>,
    pub(super) mana: Option<(ManaSource, u8)>,
    myriad: u8,
    statics: Vec<Static>,
    subtypes: Vec<&'static str>,
    stripped: bool,
}

/// `d` after it has lost all abilities: what it is stays (CR 613.1f takes only abilities).
fn stripped(d: &CardDef) -> CardDef {
    let mut e = CardDef::creature(&d.name, "", d.power, d.toughness, Keywords::NONE);
    e.cost = d.cost;
    e.types = d.types;
    e.subtypes = d.subtypes.clone();
    e.colors = d.colors;
    e.token = d.token;
    e.aura = d.aura;
    e.spell = d.spell.clone(); // what an Aura may enchant
    e.back = d.back.clone();
    e.triggers = d.triggers.clone();
    for t in &mut e.triggers {
        t.when = When::Never;
    }
    e.activated = d.activated.clone(); // refused by `Game::w4cp2_lost_activated`
    e
}

/// Whether the card's own mana ability, if it has one, is just "{T}: Add one of these" (or an amount
/// of one color): it can be joined with another like it, as one tap makes one or the other. Every
/// field `Game::untapped_sources`, `Game::tap_for_mana` and `Game::payment_sources` read from the
/// source's own definition is here.
pub(super) fn plain_mana(d: &CardDef) -> bool {
    let m = &d.mana_ext;
    !(d.sac_for_mana
        || d.filter_mana.is_some()
        || d.vivid_mana
        || d.mana_only_for_subtype.is_some()
        || d.any_color_for_chosen_type
        || d.mana_of_chosen_color
        || d.mana_per_subtype.is_some()
        || d.mana_only_if_you_control.is_some()
        || d.mana_equal_power
        || d.mana_only_for_creatures
        || d.mana_taps_creature
        || d.any_color_for_dragon_or_omen
        || d.mana_commander_identity
        || d.mana_opponent_land_colors
        || d.pain_colored
        || d.thriving_color.is_some()
        || d.paid_mana.is_some()
        || d.colored_mana_only_if_you_control.is_some()
        || d.mana_tap_damage > 0
        || d.mana_tap_life != 0
        || d.extra_color_if_you_control.is_some()
        || d.mana_own_land_colors
        || d.ferocious_mana_amount > 0
        || d.any_color_for_legendary
        || d.plaza_mana
        || d.mana_legendary_colors
        || d.mana_per_creature
        || d.mana_only_with_lands > 0
        || d.mana_per_enchantment
        || d.chosen_type_mana_uncounterable)
        && !(m.sac_mana_no_tap
            || m.colored_gives_opponent_life
            || m.pain_colors != [false; 5]
            || m.mana_life_cost != 0
            || m.tron_amount > 0
            || m.colors_if_you_control.iter().any(Option::is_some)
            || m.colorless_eldrazi_amount > 0
            || m.mana_per_kind_counter
            || m.colorless_spell_amount_with_lands.is_some()
            || m.colored_life_cost
            || m.colored_only_with_artifact
            || m.colored_removes_kind_counter
            || m.scry_if_commander_type_creature
            || m.mana_imprinted_colors
            || m.counter_mana_no_tap
            || m.any_color_with_kind_counter
            || m.any_color_for_subtype_creature.is_some()
            || m.mana_min_kind_counters > 0
            || m.choose_basic_land_type
            || m.mana_only_if_graveyard_subtype.is_some())
        && !(d.zones.mana_per_subtype_with_artifacts.is_some()
            || d.zones.mana_not_for_nonartifact_spells
            || d.zones.mana_two_if_imprinted
            || d.lp_r.mana_only_monocolored_chosen_color
            || d.lp_f.mana_only_aura_equipment
            || d.lp_pa.mana_uncounterable_instant_sorcery
            || d.lp_pa.color_of_your_permanents_mana
            || d.lp_pa.any_color_if_entered_this_turn
            || d.lp_pd.mana_greatest_power_entered_this_turn
            || d.lp_pd.mana_two_if_modified
            || d.lp_pb.mana_only_for.is_some()
            || d.lp_pb.mana_gate_types.is_some()
            || d.lp_pb.mana_per_counter
            || d.lp_gu.black_instead_if_land_played
            || d.gr_pd.commander_identity_mana
            || d.gr_pd.charge_free_color.is_some()
            || d.gr_pc.mana_only_with_artifacts > 0
            || d.gr_pc.mana_of_exiled_colors)
}

/// `Some` if one tap for one of two mana abilities is always as good as a tap of `a` or `b` could be:
/// one mana of either's colors, or the larger amount of the same single color.
fn join_mana(a: (ManaSource, u8), b: (ManaSource, u8)) -> Option<(ManaSource, u8)> {
    if a.1 <= 1 && b.1 <= 1 {
        let mut m = a.0;
        m.colorless |= b.0.colorless;
        for (c, has) in m.colors.iter_mut().zip(b.0.colors) {
            *c |= has;
        }
        return Some((m, 1));
    }
    let single = a.0.colors.iter().filter(|&&c| c).count() + a.0.colorless as usize == 1;
    (a.0 == b.0 && single).then_some((a.0, a.1.max(b.1)))
}

/// The same "{T}: Add ..." as activated abilities, for an object whose own mana ability it can't be
/// joined with.
pub(super) fn mana_as_activated(source: ManaSource, amount: u8) -> Vec<Arc<W4cP2Gives>> {
    let tap = |e: Effect| {
        W4cP2Gives::activated(Activated {
            tap: true,
            ability: Ability::new(Vec::new(), vec![e]),
            ..Activated::default()
        })
    };
    let n = amount.max(1);
    let mut v = Vec::new();
    if source.colors == [true; 5] && n == 1 {
        v.push(tap(Effect::AddManaAnyColor));
    } else {
        for c in crate::Color::ALL {
            if source.colors[c as usize] {
                v.push(tap(Effect::AddMana { color: c, n }));
            }
        }
    }
    if source.colorless {
        v.push(tap(Effect::AddColorless(n)));
    }
    v
}

impl Game {
    /// Card `def` is in the game (`Game::note_def_gates`).
    pub(super) fn w4cp2_note_def(&mut self, def: usize) {
        let defs = Arc::clone(&self.defs);
        let d = &defs[def];
        for f in std::iter::once(d).chain(d.back.as_deref()) {
            let ext = &f.mana_ext.w4c_p2;
            self.w4cp2.deathtouch_seen |= ext.spells_have_deathtouch;
            self.w4cp2.on |= !ext.grants.is_empty() || !ext.gifts.is_empty() || ext.spells_have_deathtouch;
            for g in &ext.gifts {
                if !self.w4cp2.gifts.iter().any(|x| x.0 == g.0) {
                    self.w4cp2.gifts.push(g.clone());
                }
            }
        }
    }

    /// `id`'s changed definition, if it has one for what it is now (`Game::def_of`).
    pub(super) fn w4cp2_def(&self, id: ObjId) -> Option<&CardDef> {
        let c = self.w4cp2.changed.get(id.0 as usize)?.as_deref()?;
        if c.base != self.w4cp2_base_key(id) {
            return None;
        }
        if self.w4cb.on {
            if let Some(d) = self.w4cb_probed(id) {
                return Some(d); // a borrowed mana ability is being looked at (game/w4c_borrow.rs)
            }
        }
        Some(&*c.def)
    }

    fn w4cp2_base_key(&self, id: ObjId) -> BaseKey {
        let o = self.obj(id);
        (o.def, o.transformed, o.face_down, o.w3cc.form)
    }

    /// Its definition without this lane's changes.
    pub(super) fn w4cp2_base(&self, id: ObjId) -> &CardDef {
        let o = self.obj(id);
        if o.face_down {
            return self.face_down_def_of(id);
        }
        if o.w3cc.form > 0 {
            return self.w3cc_def(id); // a copy with exceptions (game/w3c_c.rs)
        }
        let d = &self.defs[o.def];
        match &d.back {
            Some(back) if o.transformed => back,
            _ => d,
        }
    }

    /// Whether activated ability `n` of `id` is one it was given and has lost: it's kept only for what's
    /// on the stack (`Game::activations`).
    pub(super) fn w4cp2_lost_activated(&self, id: ObjId, n: usize) -> bool {
        let Some(Some(c)) = self.w4cp2.changed.get(id.0 as usize) else {
            return false;
        };
        if c.base != self.w4cp2_base_key(id) {
            return false;
        }
        n < c.first_activated && (c.stripped || n >= self.w4cp2_base(id).activated.len())
            || n >= c.first_activated && c.activated.get(n - c.first_activated).is_some_and(|s| !s.live)
    }

    pub(super) fn w4cp2_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cP2Effect) {
        match e {
            W4cP2Effect::Give { to, gift, until } => {
                let Some(gives) = self.w4cp2.gifts.iter().find(|g| g.0 == gift).map(|g| g.1.clone()) else {
                    return;
                };
                let p = item.controller;
                self.w4cp2.clock += 1;
                let time = self.w4cp2.clock;
                let ids = self.w4cp2_to(item, legal, to);
                for id in ids {
                    self.w4cp2.given.push(Given {
                        id,
                        zone: Zone::Battlefield,
                        zcc: self.obj(id).zcc,
                        gives: gives.clone(),
                        until,
                        by: p,
                        turn: self.turn,
                        time,
                    });
                }
            }
            W4cP2Effect::Pump {
                to,
                power,
                toughness,
                keywords,
            } => {
                for id in self.w4cp2_to(item, legal, to) {
                    self.w4cp2_pump(id, power, toughness, keywords);
                }
            }
            W4cP2Effect::PumpSharingType { power, keywords } => {
                let src = item.source;
                let here = self.still_same_source(item) && self.obj(src).zone == Zone::Battlefield;
                // If it has left, the types it had as it last existed (CR 608.2h).
                let ids: Vec<ObjId> = self
                    .creatures(item.controller)
                    .filter(|&c| c != src && self.lpv_shares_creature_type(c, src))
                    .chain(here.then_some(src))
                    .collect();
                for id in ids {
                    self.w4cp2_pump(id, power, 0, keywords);
                }
            }
            W4cP2Effect::DrawPerModified => {
                let n = self
                    .creatures(item.controller)
                    .filter(|&c| self.lph_is_modified(c))
                    .count();
                for _ in 0..n {
                    self.draw(item.controller);
                }
            }
            W4cP2Effect::NextInstantAndSorceryCascade => {
                let (p, turn) = (item.controller, self.turn);
                self.w4cp2.cascades.retain(|c| c.1 == turn);
                self.w4cp2.cascades.extend([(p, turn, false), (p, turn, true)]);
            }
            W4cP2Effect::ReturnSource => {
                if self.still_same_source(item) && self.obj(item.source).zone == Zone::Battlefield {
                    self.move_to(item.source, Zone::Hand);
                }
            }
            W4cP2Effect::LoseGame(who) => {
                for q in self.players_for(item, legal, who) {
                    // CR 104.3e. As `Decision::PayOrLoseGame`: state-based actions end the game.
                    if !self.g5_cant_lose(q) {
                        self.players[q].lost = true;
                    }
                }
            }
        }
    }

    /// The permanents `to` means as `item` resolves.
    pub(super) fn w4cp2_to(&self, item: &StackItem, legal: &[bool], to: W4cP2To) -> Vec<ObjId> {
        match to {
            W4cP2To::Slot(n) => Game::slot_object(item, legal, n).into_iter().collect(),
            W4cP2To::AllSlots => (0..item.targets.len() as u8)
                .filter_map(|n| Game::slot_object(item, legal, n))
                .collect(),
            W4cP2To::Source => Some(item.source)
                .filter(|&x| self.still_same_source(item) && self.obj(x).zone == Zone::Battlefield)
                .into_iter()
                .collect(),
            W4cP2To::Each(who) => self
                .battlefield
                .iter()
                .copied()
                .filter(|&x| self.w4cp2_is(who, item.controller, item.source, x))
                .collect(),
        }
    }

    fn w4cp2_pump(&mut self, id: ObjId, power: i32, toughness: i32, keywords: Keywords) {
        let zcc = self.obj(id).zcc;
        self.until_eot.push(Modifier {
            obj: id,
            zcc,
            power,
            toughness,
            keywords,
            dies: None,
        });
    }

    /// Whether `id` is an instant or sorcery spell dealing damage as it resolves, that has deathtouch
    /// from a permanent its controller controls (Pestilent Spirit; a copy of a spell is a spell too).
    fn w4cp2_deathtouch_spell(&self, id: ObjId) -> bool {
        if !self.w4cp2.deathtouch_seen {
            return false;
        }
        let Some(r) = self.resolving.as_ref().filter(|r| r.item.source == id) else {
            return false;
        };
        let t = self.def_of(id).types;
        matches!(r.item.kind, StackKind::Spell | StackKind::SpellCopy)
            && (t.instant || t.sorcery || r.item.mode == Some(OMEN_MODE))
            && self
                .permanents(r.item.controller)
                .any(|x| self.def_of(x).mana_ext.w4c_p2.spells_have_deathtouch && !self.lost_abilities(x))
    }

    /// `id`, now in `zone`, has `gives` for a while, with the timestamp `time`.
    pub(super) fn w4cp2_give(
        &mut self,
        id: ObjId,
        gives: Arc<W4cP2Gives>,
        until: W4cP2Until,
        by: PlayerId,
        time: u32,
    ) {
        let o = self.obj(id);
        let (zone, zcc, turn) = (o.zone, o.zcc, self.turn);
        self.w4cp2.given.push(Given {
            id,
            zone,
            zcc,
            gives,
            until,
            by,
            turn,
            time,
        });
    }

    /// The next timestamp (CR 613.7).
    pub(super) fn w4cp2_tick(&mut self) -> u32 {
        self.w4cp2.clock += 1;
        self.w4cp2.clock
    }

    /// Whether `x` is one of `who` for player `p` and permanent `source`.
    pub(super) fn w4cp2_is(&self, who: W4cP2Who, p: PlayerId, source: ObjId, x: ObjId) -> bool {
        let o = self.obj(x);
        let of = if who.hand { o.owner } else { o.controller };
        if o.zone != (if who.hand { Zone::Hand } else { Zone::Battlefield })
            || (who.other && x == source)
            || (who.attached && self.obj(source).attached_to != Some((x, o.zcc)))
            || !Game::controller_ok(who.controller, p, of)
            || (who.commander_you_own && (!self.is_commander(x) || o.owner != p))
            || (who.nontoken && self.is_token(x))
        {
            return false;
        }
        let t = self.types_of(x);
        (!who.creature || t.creature)
            && (!who.artifact || t.artifact)
            && (!who.land || t.land)
            && (!who.legendary || t.legendary)
            && who.subtype.is_none_or(|s| self.has_subtype(x, s))
    }

    /// Whether `id` has lost its abilities and been given one since (`Game::lost_abilities`).
    pub(super) fn w4cp2_outlasts(&self, id: ObjId) -> bool {
        let Some(Some(c)) = self.w4cp2.changed.get(id.0 as usize) else {
            return false;
        };
        c.stripped && c.zcc == self.obj(id).zcc && c.base == self.w4cp2_base_key(id)
    }

    /// The keywords of its own that `id` has: as `Game::keywords_inner` has it for an object that has lost
    /// its abilities.
    pub(super) fn w4cp2_own_keywords(&self, id: ObjId, k: Keywords) -> Keywords {
        if self.w4cp2_deathtouch_spell(id) {
            k.with(Keywords::DEATHTOUCH)
        } else if !self.w4cp2_outlasts(id) {
            k
        } else if self.lost_abilities_to_effect_only(id) {
            self.obj(id).keyword_counters
        } else {
            Keywords::NONE
        }
    }

    pub(super) fn w4cp2_static(&self, x: ObjId) -> Timed {
        let o = self.obj(x);
        Timed::Static(x, o.zcc, o.attached_to)
    }

    /// What makes `id` lose its abilities now, as `Game::lost_abilities` has it but one by one, and
    /// whether anything does. Blood Moon is in the second only: it works on what the land is (CR
    /// 305.7, layer 4), so it never takes a given ability.
    pub(super) fn w4cp2_losses(&self, id: ObjId) -> (Vec<Timed>, bool) {
        let o = self.obj(id);
        let mut v = Vec::new();
        if o.zone != Zone::Battlefield {
            return (v, false);
        }
        let from = |f: &dyn Fn(&CardDef) -> bool| -> Vec<Timed> {
            let sources = self.battlefield.iter().filter(|&&x| f(self.w4cp2_base(x)));
            sources.map(|&x| self.w4cp2_static(x)).collect()
        };
        if self.ability_loss(id).is_some() {
            let auras = from(&|d| d.statics.iter().any(|s| s.lose_abilities));
            v.extend(
                auras
                    .into_iter()
                    .filter(|t| matches!(t, Timed::Static(_, _, Some(to)) if *to == (id, o.zcc))),
            );
        }
        if self.toxic_land(id) {
            v.extend(from(&|d| d.lp_pd.toxicrene));
        }
        if self.lpc_dressed_down(id) {
            v.extend(from(&|d| d.mana_ext.creatures_lose_all_abilities));
        }
        let effects: Vec<u32> = self
            .type_changes(id)
            .filter(|c| c.lose_abilities)
            .map(|c| c.turn)
            .collect();
        for (k, &turn) in effects.iter().enumerate() {
            v.push(Timed::Effect {
                id,
                zcc: o.zcc,
                turn,
                nth: effects[..k].iter().filter(|&&t| t == turn).count(),
            });
        }
        if self.grpc.on {
            for &(x, zcc, tb, tbz) in &self.grpc.tidebound {
                let there = self.obj(tb).zone == Zone::Battlefield && self.obj(tb).zcc == tbz;
                if x == id && zcc == o.zcc && there {
                    v.push(Timed::Tidebinder {
                        id,
                        zcc,
                        by: (tb, tbz),
                    });
                }
            }
        }
        let any = !v.is_empty() || self.blood_mooned(id);
        (v, any)
    }

    pub(super) fn w4cp2_time(&self, t: Timed) -> u32 {
        self.w4cp2.times.iter().find(|e| e.0 == t).map_or(0, |e| e.1)
    }

    /// Gives each of `now` that has no timestamp the next one, and forgets those that are over.
    fn w4cp2_stamp(&mut self, now: &[Timed]) {
        let st = &mut self.w4cp2;
        st.times.retain(|e| now.contains(&e.0));
        for &t in now {
            if !st.times.iter().any(|e| e.0 == t) {
                st.clock += 1;
                st.times.push((t, st.clock));
            }
        }
    }

    /// "Until end of turn" ends (CR 514.2: `Game::finish_cleanup`).
    pub(super) fn w4cp2_cleanup(&mut self) {
        self.w4cp2.given.retain(|g| g.until != W4cP2Until::EndOfTurn);
        self.w4cp2_refresh();
    }

    /// An object has just moved, before the triggers of its move are looked for: what's on the
    /// battlefield (or in hand) now has its abilities as it enters (CR 603.6a, 611.3b). One that left
    /// is still seen as it last was (CR 603.10a), and so is everything that saw it leave.
    ///
    /// A copy, and a card with its back face up, is its own front again as it leaves, and
    /// `Game::zone_triggers_once` drops the dies triggers of what it was. Those it was given still trigger
    /// (CR 603.10a), so they're kept here until the next [`Game::w4cp2_refresh`]. `last`: who controlled it.
    pub(super) fn w4cp2_moved(&mut self, id: ObjId, from: Zone, to: Zone, last: PlayerId) {
        if from != Zone::Battlefield && to == Zone::Battlefield {
            self.w4cp2_refresh();
            return;
        }
        let o = self.obj(id);
        let zcc = o.zcc;
        if from != Zone::Battlefield || to != Zone::Graveyard || (o.printed_def.is_none() && !o.transformed) {
            return;
        }
        let Some(Some(c)) = self.w4cp2.changed.get(id.0 as usize) else {
            return;
        };
        if c.base != self.w4cp2_base_key(id) {
            return;
        }
        let dies: Vec<(usize, Ability)> = (c.first_trigger..c.def.triggers.len())
            .filter(|&n| c.def.triggers[n].when == When::Dies)
            .map(|n| (n, c.def.triggers[n].ability.clone()))
            .collect();
        let before = self.triggered.len();
        for (n, a) in dies {
            self.trigger_snapshots.push((id, zcc, n, a));
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                source_zcc: Some(zcc),
                ..Game::casting(id, last)
            });
        }
        self.suppress_zone_triggers(before, id, from, to); // Hushbringer
        let late = self.triggered.split_off(before);
        self.w4cp2.late.extend(late);
    }

    /// Works out which objects have which added abilities now, and changes their definitions.
    pub(super) fn w4cp2_refresh(&mut self) {
        let late = std::mem::take(&mut self.w4cp2.late);
        self.triggered.extend(late);
        let (turn, active) = (self.turn, self.active);
        // CR 611.2a, 400.7: the durations that are over.
        let mut given = std::mem::take(&mut self.w4cp2.given);
        given.retain(|g| {
            let o = self.obj(g.id);
            o.zone == g.zone
                && o.zcc == g.zcc
                && match g.until {
                    W4cP2Until::EndOfTurn => g.turn == turn,
                    W4cP2Until::YourNextTurn => active != g.by || turn <= g.turn,
                    W4cP2Until::Forever => true,
                }
        });
        self.w4cp2.given = given;

        let granters: Vec<ObjId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| !self.w4cp2_base(x).mana_ext.w4c_p2.grants.is_empty())
            .collect();
        // Timestamps: permanents before losses, so that of two things first seen together the loss is
        // the later (each effect of a resolving ability is looked at on its own).
        let mut now: Vec<Timed> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&x| {
                let d = self.w4cp2_base(x);
                !d.mana_ext.w4c_p2.grants.is_empty()
                    || !d.mana_ext.w4c_borrow.borrows.is_empty()
                    || d.statics.iter().any(|s| s.lose_abilities)
                    || d.lp_pd.toxicrene
                    || d.mana_ext.creatures_lose_all_abilities
            })
            .map(|x| self.w4cp2_static(x))
            .collect();
        for &x in &self.battlefield {
            for t in self.w4cp2_losses(x).0 {
                if !now.contains(&t) {
                    now.push(t);
                }
            }
        }
        self.w4cp2_stamp(&now);
        let granters: Vec<ObjId> = granters
            .into_iter()
            .filter(|&x| !self.w4cp2_losses(x).1)
            .collect();
        let mut all: Vec<(ObjId, Wanted)> = Vec::new();
        for &x in &self.battlefield {
            let w = self.w4cp2_wanted(&granters, x);
            all.push((x, w));
        }
        if self.w4cb.on {
            self.w4cb_borrow(&granters, &mut all); // game/w4c_borrow.rs
        }
        let hands = granters.iter().any(|&g| {
            self.w4cp2_base(g)
                .mana_ext
                .w4c_p2
                .grants
                .iter()
                .any(|k| k.who.hand)
        });
        if hands {
            for q in self.seats() {
                for &x in &self.players[q].hand {
                    all.push((x, self.w4cp2_wanted(&granters, x)));
                }
            }
        }
        let spells: Vec<ObjId> = self
            .w4cp2
            .given
            .iter()
            .filter(|g| g.zone == Zone::Stack)
            .map(|g| g.id)
            .collect();
        for x in spells {
            if !all.iter().any(|e| e.0 == x) {
                let w = self.w4cp2_wanted(&granters, x);
                all.push((x, w));
            }
        }
        // An object that has a changed definition and isn't where it was.
        for i in 0..self.w4cp2.changed.len() {
            let id = ObjId(i as u32);
            if self.w4cp2.changed[i].is_some() && !all.iter().any(|e| e.0 == id) {
                all.push((id, Wanted::default()));
            }
        }
        for (id, w) in all {
            let was_equipment = self.w4cp2_static_type(id, "Equipment");
            self.w4cp2_update(id, w);
            // Its static abilities may be others now, or it may have lost them (`stripped`).
            let on = self.obj(id).zone == Zone::Battlefield && !self.phased_out_now(id);
            if self.static_sources.contains(&id) != (on && !self.def_of(id).statics.is_empty()) {
                self.resync_static_source(id);
            }
            // CR 704.5n: an Equipment attached to a creature, no longer an Equipment, comes off.
            if was_equipment && !self.has_subtype(id, "Equipment") {
                self.obj_mut(id).attached_to = None;
            }
        }
        if self.w4cb.on {
            self.w4cb_make_forms(); // game/w4c_borrow.rs
        }
        // An activated ability remembered under a number that is now another's (`Game::ability_of`
        // looks there first), once nothing on the stack needs it.
        if !self.activated_snapshots.is_empty() {
            let mut snapshots = std::mem::take(&mut self.activated_snapshots);
            snapshots.retain(|e| {
                let Some(Some(c)) = self.w4cp2.changed.get(e.0 .0 as usize) else {
                    return true;
                };
                e.1 >= c.def.activated.len() || self.w4cp2_activated_in_use(e.0, e.1)
            });
            self.activated_snapshots = snapshots;
        }
    }

    /// Whether `id` has been made a `sub`.
    fn w4cp2_static_type(&self, id: ObjId, sub: &str) -> bool {
        let c = self.w4cp2.changed.get(id.0 as usize);
        c.is_some_and(|c| c.as_ref().is_some_and(|c| c.subtypes.contains(&sub)))
    }

    /// Whether activated ability `n` of `id` is on the stack, being activated or resolving.
    fn w4cp2_activated_in_use(&self, id: ObjId, n: usize) -> bool {
        let is = |i: &StackItem| i.source == id && i.kind == StackKind::Activated(n);
        self.items.iter().any(is)
            || self.resolving.as_ref().is_some_and(|r| is(&r.item))
            || self.choosing.as_ref().is_some_and(|c| is(&c.item))
    }

    /// The abilities `x` has from the statics of `granters` and from resolved effects.
    fn w4cp2_wanted(&self, granters: &[ObjId], x: ObjId) -> Wanted {
        self.w4cp2_wanted_with(granters, x, &[])
    }

    /// The same with the abilities it has borrowed, each with its timestamp (game/w4c_borrow.rs).
    pub(super) fn w4cp2_wanted_with(
        &self,
        granters: &[ObjId],
        x: ObjId,
        borrowed: &[(Arc<W4cP2Gives>, u32)],
    ) -> Wanted {
        let mut w = Wanted::default();
        let mut mana: Vec<(ManaSource, u8)> = Vec::new();
        let (losses, lost) = self.w4cp2_losses(x);
        // CR 613.7: only what was given after the last loss is left.
        let last_loss = losses.into_iter().map(|t| self.w4cp2_time(t)).max().unwrap_or(0);
        let zcc = self.obj(x).zcc;
        let statics = granters.iter().flat_map(|&g| {
            let p = self.obj(g).controller;
            let time = self.w4cp2_time(self.w4cp2_static(g));
            self.w4cp2_base(g)
                .mana_ext
                .w4c_p2
                .grants
                .iter()
                .filter(move |k| {
                    (!lost || time > last_loss || matches!(&*k.gives, W4cP2Gives::Subtype(_)))
                        && self.w4cp2_is(k.who, p, g, x)
                        && (!k.if_you_control_your_commander || self.lpj_controls_commander(p))
                })
                .map(|k| &k.gives)
        });
        let effects = self
            .w4cp2
            .given
            .iter()
            .filter(|g| g.id == x && g.zcc == zcc && (!lost || g.time > last_loss))
            .map(|g| &g.gives);
        let borrowed = borrowed.iter().filter(|b| !lost || b.1 > last_loss).map(|b| &b.0);
        for gives in statics.chain(effects).chain(borrowed) {
            match &**gives {
                W4cP2Gives::Trigger(_) => w.triggers.push(gives.clone()),
                W4cP2Gives::From { t, live, .. } => {
                    // A triggered ability it has twice (from two exiled cards) triggers twice.
                    let twice = *live && !w4c_borrow::while_animated(t);
                    if twice || !w.triggers.contains(gives) {
                        w.triggers.push(gives.clone());
                    }
                }
                W4cP2Gives::Loyalty { .. } => {
                    if !w.loyalty.contains(gives) {
                        w.loyalty.push(gives.clone());
                    }
                }
                W4cP2Gives::Activated(_) => w.activated.push(gives.clone()),
                W4cP2Gives::Mana { source, amount } => mana.push((*source, (*amount).max(1))),
                W4cP2Gives::Myriad => w.myriad += 1,
                W4cP2Gives::Static(st) => w.statics.push(*st),
                W4cP2Gives::Subtype(sub) => {
                    if !w.subtypes.contains(sub) {
                        w.subtypes.push(sub);
                    }
                }
            }
        }
        if !mana.is_empty() {
            let base = self.w4cp2_base(x);
            // Blood Moon's {R} is all the payer sees of such a land, so what it was given is beside it.
            let plain = !self.blood_mooned(x) && (lost || plain_mana(base));
            let own = base.mana.filter(|_| !lost);
            let mut now = own.map(|m| (m, base.mana_amount.max(1)));
            for m in mana {
                let joined = match now {
                    _ if !plain => None,
                    None => Some(m),
                    Some(own) => join_mana(own, m),
                };
                match joined {
                    Some(j) => {
                        now = Some(j);
                        w.mana = Some(j);
                    }
                    None => w.activated.extend(mana_as_activated(m.0, m.1)),
                }
            }
        }
        // The same activated ability twice is no more than once, unless it counts its activations.
        let mut kept: Vec<Arc<W4cP2Gives>> = Vec::new();
        for a in std::mem::take(&mut w.activated) {
            let W4cP2Gives::Activated(act) = &*a else { continue };
            let limited = act.once || act.once_each_turn || act.exhaust || act.w4c_borrow.limited();
            let own = !lost && self.w4cp2_base(x).activated.contains(act);
            if limited || !(own || kept.contains(&a)) {
                kept.push(a);
            }
        }
        w.activated = kept;
        let nothing = w.triggers.is_empty()
            && w.activated.is_empty()
            && w.loyalty.is_empty()
            && w.mana.is_none()
            && w.myriad == 0
            && w.statics.is_empty();
        w.stripped = lost && !nothing;
        w
    }

    /// Whether an ability of `id` is waiting, on the stack or resolving.
    fn w4cp2_in_use(&self, id: ObjId) -> bool {
        self.items.iter().chain(&self.triggered).any(|i| i.source == id)
            || self.resolving.as_ref().is_some_and(|r| r.item.source == id)
            || self.choosing.as_ref().is_some_and(|c| c.item.source == id)
            || self.mode_pending.as_ref().is_some_and(|m| m.0.source == id)
    }

    /// Gives `id` a changed definition with `want`, or puts its own back.
    fn w4cp2_update(&mut self, id: ObjId, want: Wanted) {
        let i = id.0 as usize;
        let (base, zcc) = (self.w4cp2_base_key(id), self.obj(id).zcc);
        let old = self.w4cp2.changed.get_mut(i).and_then(Option::take);
        // Once it has moved, what it had is gone unless something still uses it.
        let old = old.filter(|c| c.zcc == zcc || c.lends_triggers() || self.w4cp2_in_use(id));
        let none = want.triggers.is_empty()
            && want.activated.is_empty()
            && want.loyalty.is_empty()
            && want.mana.is_none()
            && want.myriad == 0
            && want.statics.is_empty()
            && want.subtypes.is_empty();
        if old.is_none() && none {
            return;
        }
        let same_place = old.as_ref().is_some_and(|c| c.zcc == zcc);
        let (mut triggers, mut activated, mut loyalty) = old
            .as_ref()
            .map(|c| (c.triggers.clone(), c.activated.clone(), c.loyalty.clone()))
            .unwrap_or_default();
        let changed_t = fill(&mut triggers, want.triggers, same_place);
        // The added abilities begin after those of either face, so turning over moves none of them.
        let printed = &self.defs[base.0];
        let own = self.w4cp2_base(id); // it may be a copy with exceptions
        let faces = || [printed, own].into_iter().chain(printed.back.as_deref());
        let mut first_t = faces().map(|f| f.triggers.len()).max().unwrap_or(0);
        let mut first_a = faces().map(|f| f.activated.len()).max().unwrap_or(0);
        let mut first_l = faces().map(|f| f.loyalty_abilities.len()).max().unwrap_or(0);
        if let Some(c) = &old {
            first_t = first_t.max(c.first_trigger);
            first_a = first_a.max(c.first_activated);
            first_l = first_l.max(c.first_loyalty);
        }
        // A new slot isn't given the number of a borrowed ability that's still on the stack.
        let taken = self
            .activated_snapshots
            .iter()
            .filter(|e| e.0 == id && self.w4cp2_activated_in_use(id, e.1))
            .map(|e| e.1 + 1)
            .max()
            .unwrap_or(0);
        if want.activated.len() > activated.len() {
            while first_a + activated.len() < taken {
                activated.push(Slot {
                    gives: W4cP2Gives::activated(Activated::default()),
                    live: false,
                });
            }
        }
        let changed_a = fill(&mut activated, want.activated, same_place);
        let changed_l = fill(&mut loyalty, want.loyalty, same_place);
        if let Some(c) = &old {
            if c.base == base
                && !changed_t
                && !changed_a
                && !changed_l
                && c.mana == want.mana
                && c.myriad == want.myriad
                && c.stripped == want.stripped
                && c.statics == want.statics
                && c.subtypes == want.subtypes
                && (same_place || none)
            {
                self.w4cp2.changed[i] = old; // as it was
                return;
            }
        }
        if let Some(c) = &old {
            if first_t > c.first_trigger || first_a > c.first_activated {
                self.w4cp2_renumbered(id, c, first_t - c.first_trigger);
            }
        }
        let mut d = match want.stripped {
            true => stripped(self.w4cp2_base(id)),
            false => self.w4cp2_base(id).clone(),
        };
        d.triggers.resize_with(first_t, || Trigger {
            when: When::Never,
            ability: Ability::default(),
        });
        d.activated.resize_with(first_a, Activated::default);
        // Where trigger `n` of the card an ability is borrowed from is in this one's list.
        let number = |home: W4cHome, n: usize| {
            let is = |s: &Slot| {
                matches!(&*s.gives, W4cP2Gives::From { home: h, .. }
                    if (h.def, h.back, h.n as usize) == (home.def, home.back, n))
            };
            let live = triggers.iter().position(|s| s.live && is(s));
            live.or_else(|| triggers.iter().position(is)).map(|k| first_t + k)
        };
        for s in &triggers {
            let mut t = match &*s.gives {
                W4cP2Gives::Trigger(t) => (**t).clone(),
                W4cP2Gives::From { t, home, .. } => {
                    let mut t = (**t).clone();
                    w4c_borrow::renumber(&mut t.ability, &|n| number(*home, n));
                    t
                }
                _ => continue,
            };
            if !s.live {
                t.when = When::Never;
            }
            d.triggers.push(t);
        }
        for s in &activated {
            if let W4cP2Gives::Activated(a) = &*s.gives {
                let mut a = (**a).clone();
                if let Some(home) = a.w4c_borrow.home {
                    w4c_borrow::renumber(&mut a.ability, &|n| number(home, n));
                }
                d.activated.push(a);
            }
        }
        if !loyalty.is_empty() {
            d.loyalty_abilities
                .resize_with(first_l, || (w4c_borrow::NO_LOYALTY, Ability::default()));
        }
        for s in &loyalty {
            if let W4cP2Gives::Loyalty { cost, ability, home } = &*s.gives {
                let mut a = (**ability).clone();
                if let Some(home) = *home {
                    w4c_borrow::renumber(&mut a, &|n| number(home, n));
                }
                let cost = if s.live { *cost } else { w4c_borrow::NO_LOYALTY };
                d.loyalty_abilities.push((cost, a));
            }
        }
        if let Some((m, n)) = want.mana {
            d.mana = Some(m);
            d.mana_amount = if n > 1 { n } else { 0 };
        }
        d.mana_ext.myriad += want.myriad;
        d.statics.extend(want.statics.iter().copied());
        for &sub in &want.subtypes {
            if !d.subtypes.iter().any(|s| s == sub) {
                d.subtypes.push(sub.to_string());
            }
        }
        if self.w4cp2.changed.len() <= i {
            self.w4cp2.changed.resize_with(i + 1, || None);
        }
        self.w4cp2.changed[i] = Some(Box::new(Changed {
            base,
            zcc,
            stripped: want.stripped,
            first_trigger: first_t,
            first_activated: first_a,
            triggers,
            activated,
            loyalty,
            first_loyalty: first_l,
            mana: want.mana,
            myriad: want.myriad,
            statics: want.statics,
            subtypes: want.subtypes,
            def: Arc::new(d),
        }));
    }

    /// `id` became a card with more abilities of its own, so the added ones have moved up: those on the
    /// stack are remembered as they were (`Game::ability_of` looks there first), and triggers still
    /// waiting move `by` too.
    fn w4cp2_renumbered(&mut self, id: ObjId, c: &Changed, by: usize) {
        let resolving = self.resolving.as_ref().map(|r| &r.item);
        let mut triggers = Vec::new();
        let mut activated = Vec::new();
        for i in self.items.iter().chain(resolving).filter(|i| i.source == id) {
            match (i.kind, i.source_zcc) {
                (StackKind::Trigger(n), Some(z)) if n >= c.first_trigger => {
                    if let Some(t) = c.def.triggers.get(n) {
                        triggers.push((id, z, n, t.ability.clone()));
                    }
                }
                (StackKind::Activated(n), _) if n >= c.first_activated => {
                    if let Some(a) = c.def.activated.get(n) {
                        activated.push((id, n, a.clone()));
                    }
                }
                _ => {}
            }
        }
        self.trigger_snapshots.extend(triggers);
        self.activated_snapshots.extend(activated);
        for i in &mut self.triggered {
            if let (StackKind::Trigger(n), None) = (i.kind, i.source_zcc) {
                if i.source == id && n >= c.first_trigger {
                    i.kind = StackKind::Trigger(n + by);
                }
            }
        }
    }

    /// `p` cast the spell `card`: "Whenever you cast a spell that shares a creature type with this
    /// creature" ([`When::W4cP2YouCastSharingTypeOnceEachTurn`]).
    pub(super) fn w4cp2_spell_cast(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        self.w4cp2_cascades(p, card);
        self.w4cp2.triggered.retain(|t| t.3 == turn);
        for x in self.permanents(p).collect::<Vec<_>>() {
            if self.lost_abilities(x) || !self.lpv_shares_creature_type(card, x) {
                continue;
            }
            let ns: Vec<usize> = self
                .def_of(x)
                .triggers
                .iter()
                .enumerate()
                .filter(|(_, t)| t.when == When::W4cP2YouCastSharingTypeOnceEachTurn)
                .map(|(n, _)| n)
                .collect();
            for n in ns {
                let key = (x, self.obj(x).zcc, n, turn);
                if self.w4cp2.triggered.contains(&key) {
                    continue;
                }
                self.w4cp2.triggered.push(key);
                self.triggered.push(StackItem {
                    kind: StackKind::Trigger(n),
                    extra: Some(card),
                    ..Game::casting(x, p)
                });
            }
        }
    }
}

impl Game {
    /// Smoldering Stagecoach: `card` may be the next instant or sorcery spell `p` casts this turn: it has
    /// cascade, once for each effect that said so (CR 702.85c).
    fn w4cp2_cascades(&mut self, p: PlayerId, card: ObjId) {
        let turn = self.turn;
        let t = self.def_of(card).types;
        let omen = self
            .items
            .iter()
            .any(|i| i.source == card && i.mode == Some(OMEN_MODE));
        let is = |sorcery: bool| if sorcery { t.sorcery || omen } else { t.instant };
        let before = self.w4cp2.cascades.len();
        self.w4cp2
            .cascades
            .retain(|c| c.0 != p || c.1 != turn || !is(c.2));
        let n = before - self.w4cp2.cascades.len();
        if n == 0 {
            return;
        }
        self.w4cp2.clock += 1;
        for _ in 0..n {
            self.w4cp2.given.push(Given {
                id: card,
                zone: Zone::Stack,
                zcc: self.obj(card).zcc,
                gives: W4cP2Gives::trigger(When::CastThisSpell, Vec::new(), vec![Effect::Cascade]),
                until: W4cP2Until::EndOfTurn,
                by: p,
                turn,
                time: self.w4cp2.clock,
            });
        }
        self.w4cp2_refresh(); // before `Game::finish_cast` looks for "when you cast this spell"
    }
}

/// Makes the live slots exactly `want`: an ability it already has keeps its slot, one it had here
/// before takes it up again (`same_place`), a new one goes at the end. Whether anything changed.
fn fill(slots: &mut Vec<Slot>, want: Vec<Arc<W4cP2Gives>>, same_place: bool) -> bool {
    let mut used = vec![false; slots.len()];
    let mut new = Vec::new();
    for w in want {
        let found = (0..slots.len())
            .filter(|&k| same_place && !used[k] && slots[k].gives == w)
            .max_by_key(|&k| slots[k].live);
        match found {
            Some(k) => used[k] = true,
            None => new.push(w),
        }
    }
    let mut changed = !new.is_empty();
    for (s, u) in slots.iter_mut().zip(used) {
        changed |= s.live != u;
        s.live = u;
    }
    slots.extend(new.into_iter().map(|gives| Slot { gives, live: true }));
    changed
}
