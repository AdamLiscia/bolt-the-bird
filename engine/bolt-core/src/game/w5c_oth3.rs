//! Push 5 core, lane oth3: pieces for parked cards whose park reasons sit together: restricted
//! mana and mana that stays, and a few target checks. Nothing here is read by a card that doesn't
//! opt in, so no existing card or game changes; every choice is the player's, through decisions
//! that already exist (`Decision::ManaOfOneColor`, answered with `Mode`).
//!
//! - **Restricted mana of given colors** ([`W5cOth3Effect::AddMana`]): "Add {U}{R}. Spend this
//!   mana only to ..." — one mana for each entry of `colors` (WUBRG bits: one bit a fixed color,
//!   all five "any color", none `{C}`), kept apart from the pool in game/restricted_mana.rs like
//!   Crucible of the Spirit Dragon's. Colorless restricted mana also pays `{C}` pips (CR 107.4c).
//!   What it may pay for is any existing [`RestrictedManaUse`] or one of this lane's
//!   ([`RestrictedManaUse::W5cOth3`] with a [`W5cOth3Use`]):
//!   - an instant or sorcery spell; an artifact spell; an artifact spell or any activated ability; an artifact spell or an
//!     ability of an artifact source; a planeswalker spell; a spell with mana value 5 or greater
//!     or with {X} in its mana cost; your commander;
//!   - a spell cast from a graveyard; from exile; not from your hand (the zone it was cast from,
//!     `Object::graveyard_origin` / `from_exile` / `from_hand`, set as it's cast);
//!   - only activated abilities ("Spend this mana only to activate abilities"). Turning a
//!     face-down permanent face up is a special action (CR 702.37e, 701.40b), not an ability, so
//!     it never pays for that;
//!   - anything but generic mana ("This mana can't be spent to pay generic mana costs"): colored,
//!     hybrid and monocolored-hybrid pips only.
//! - **One color, chosen** ([`W5cOth3Effect::AddOneColor`], [`W5cOth3Effect::AddOneColorPerKindCounters`]):
//!   "Add two mana of any one color. Spend this mana only ..." / "Choose a color. Add one mana of
//!   that color for each charge counter on this. Spend this mana only ...": the player picks the
//!   color with `Decision::ManaOfOneColor`, then that much restricted mana of it is added.
//! - **Mana that stays until end of turn** (CR 106.4's exception; game/grow9.rs keeps it as Radha's):
//!   [`W5cOth3Effect::AddKeptAnyColor`] ("add one mana of any color. Until end of turn, you don't
//!   lose this mana as steps and phases end.") and [`W5cOth3Effect::AddKeptOneColorAmount`] ("add
//!   that much mana of any one color", the trigger's amount, the color through
//!   `Decision::ManaOfOneColor`).
//! - **Target checks** ([`W5cOth3Only`] in `Filter::w5c_oth3`, read in `Game::filter_extras_ok`, so
//!   a target is checked as it's chosen and again on resolution): a card of any of several kinds
//!   ("creature or Food card", "artifact, instant, or sorcery card": `W5cSmallKinds`), a card with
//!   mana value N or greater, a nonenchantment permanent, "artifact or tapped creature".

use super::*;
use crate::effect::RestrictedManaUse;
use crate::game::w5c_small::W5cSmallKinds;

/// What this lane's restricted mana may pay for ([`RestrictedManaUse::W5cOth3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth3Use {
    /// "Spend this mana only to cast instant and sorcery spells." (Abstract Paintmage; an
    /// Adventure's or Omen's instant or sorcery half too, as Great Hall of the Biblioplex's)
    InstantSorcerySpell,
    /// "Spend this mana only to cast an artifact spell." (Castle Doom)
    ArtifactSpell,
    /// "... to cast an artifact spell or activate an ability." (Guidelight Optimizer)
    ArtifactSpellOrAnyAbility,
    /// "... to cast an artifact spell or activate an ability of an artifact source." (Ambulatory
    /// Reactor)
    ArtifactSpellOrArtifactAbility,
    /// "... to cast a planeswalker spell." (Gideon's Memorial)
    PlaneswalkerSpell,
    /// "... to cast spells with mana value 5 or greater or spells with {X} in their mana costs."
    /// (Troyan, Gutsy Explorer)
    MvFiveOrXSpell,
    /// "... to cast your commander." (Queen's Diamond)
    YourCommander,
    /// "... to cast a spell from your graveyard." (Lord of the Forsaken)
    SpellFromGraveyard,
    /// "... to cast spells from exile." (Interdimensional Web Watch)
    SpellFromExile,
    /// "This mana can't be spent to cast spells from your hand." (Heartwood Crafter)
    NotSpellFromHand,
    /// "Spend this mana only to activate abilities." (Cryptic Trilobite)
    AnyAbility,
    /// "This mana can't be spent to pay generic mana costs." (Jegantha, the Wellspring)
    NotGeneric,
}

/// A target check ([`Filter::w5c_oth3`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W5cOth3Only {
    /// No check (every existing filter).
    #[default]
    Any,
    /// A card or permanent of any of these kinds ("creature or Food card").
    Kinds(W5cSmallKinds),
    /// Mana value at least this ("card with mana value 4 or greater").
    MvAtLeast(u8),
    /// Not an enchantment ("nonenchantment creature").
    Nonenchantment,
    /// An artifact, or a tapped creature ("artifact or tapped creature").
    ArtifactOrTappedCreature,
}

/// The lane's effects ([`Effect::LaneW5cOth3`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W5cOth3Effect {
    /// One restricted mana for each entry of `colors` (WUBRG bits; 0: `{C}`; 31: any color).
    AddMana {
        colors: &'static [u8],
        use_: RestrictedManaUse,
    },
    /// `n` restricted mana of one color the player chooses.
    AddOneColor { n: u8, use_: RestrictedManaUse },
    /// One restricted mana of a chosen color for each of the source's own kind of counter.
    AddOneColorPerKindCounters(RestrictedManaUse),
    /// `n` mana of any color that stays until end of turn.
    AddKeptAnyColor(u8),
    /// The trigger's amount of mana of one chosen color, staying until end of turn.
    AddKeptOneColorAmount,
}

/// What a `Decision::ManaOfOneColor` this lane asked adds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    Restricted(RestrictedManaUse),
    Kept,
}

/// The lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W5cOth3State {
    /// The color question this lane asked: (source, what it adds).
    pub(super) asked: Option<(ObjId, Asked)>,
}

/// Bits of a color mask as the five WUBRG flags.
fn mask_of(bits: u8) -> [bool; 5] {
    std::array::from_fn(|k| bits >> k & 1 == 1)
}

impl Game {
    /// Whether this lane's `use_` mana may pay for `spell`.
    pub(super) fn w5co3_mana_ok(&self, p: PlayerId, use_: W5cOth3Use, spell: PayFor) -> bool {
        let ability = |s: ObjId| !self.obj(s).face_down; // not turning it face up
        match (use_, spell) {
            (W5cOth3Use::NotGeneric, _) => true,
            (W5cOth3Use::InstantSorcerySpell, PayFor::Spell(c)) => {
                let t = self.def_of(c).types;
                t.instant || t.sorcery
            }
            (W5cOth3Use::InstantSorcerySpell, PayFor::OmenSpell(c)) => !self.def_of(c).zones.room,
            (W5cOth3Use::ArtifactSpell, PayFor::Spell(c)) => self.types_of(c).artifact,
            (
                W5cOth3Use::ArtifactSpellOrAnyAbility | W5cOth3Use::ArtifactSpellOrArtifactAbility,
                PayFor::Spell(c),
            ) => self.types_of(c).artifact,
            (W5cOth3Use::ArtifactSpellOrAnyAbility | W5cOth3Use::AnyAbility, PayFor::Ability(s)) => {
                ability(s)
            }
            (W5cOth3Use::ArtifactSpellOrArtifactAbility, PayFor::Ability(s)) => {
                ability(s) && self.types_of(s).artifact
            }
            (W5cOth3Use::PlaneswalkerSpell, PayFor::Spell(c)) => self.types_of(c).planeswalker,
            (W5cOth3Use::MvFiveOrXSpell, PayFor::Spell(c)) => {
                let d = self.def_of(c);
                d.cost.x > 0 || self.w3ca_mv(c) >= 5
            }
            (W5cOth3Use::MvFiveOrXSpell, PayFor::OmenSpell(c)) => self
                .def_of(c)
                .omen
                .as_ref()
                .is_some_and(|o| o.cost.x > 0 || o.cost.mana_value() >= 5),
            (W5cOth3Use::YourCommander, PayFor::Spell(c)) => {
                self.is_commander(c) && self.obj(c).owner == self.obj(c).controller
            }
            // "from your graveyard": `p` (the one paying) owns the card.
            (W5cOth3Use::SpellFromGraveyard, PayFor::Spell(c) | PayFor::OmenSpell(c)) => {
                self.w5co3_cast_from(c, Zone::Graveyard) && self.obj(c).owner == p
            }
            // A prepared permanent's copy is made in exile only to be cast (game/prepare.rs).
            (W5cOth3Use::SpellFromExile, PayFor::Spell(c) | PayFor::OmenSpell(c)) => {
                self.w5co3_cast_from(c, Zone::Exile)
                    && !(self.obj(c).card_copy && self.def_of(c).prepare.card)
            }
            (W5cOth3Use::NotSpellFromHand, PayFor::Spell(c) | PayFor::OmenSpell(c)) => {
                !self.w5co3_cast_from(c, Zone::Hand)
            }
            // Only casting spells from hand is barred: abilities and other costs may use it (CR 106.6).
            (W5cOth3Use::NotSpellFromHand, PayFor::Ability(_) | PayFor::Other) => true,
            _ => false,
        }
    }

    /// Whether spell `c` is (being) cast from `zone`: on the stack, the zone it was cast from (set as
    /// it's cast); elsewhere (offering the cast, before it moves), the zone it's in now.
    fn w5co3_cast_from(&self, c: ObjId, zone: Zone) -> bool {
        let o = self.obj(c);
        match (o.zone, zone) {
            (Zone::Stack, Zone::Graveyard) => o.graveyard_origin,
            (Zone::Stack, Zone::Exile) => o.from_exile,
            (Zone::Stack, Zone::Hand) => o.from_hand,
            (now, _) => now == zone,
        }
    }

    /// Whether restricted mana of `use_` can't pay generic mana.
    pub(super) fn w5co3_no_generic(use_: RestrictedManaUse) -> bool {
        use_ == RestrictedManaUse::W5cOth3(W5cOth3Use::NotGeneric)
    }

    /// Whether object `id` passes `only`.
    pub(super) fn w5co3_target_ok(&self, only: W5cOth3Only, id: ObjId) -> bool {
        match only {
            W5cOth3Only::Any => true,
            W5cOth3Only::Kinds(k) => k.matches(self.def_of(id)),
            W5cOth3Only::MvAtLeast(n) => self.w3ca_mv(id) >= n as i32,
            W5cOth3Only::Nonenchantment => !self.types_of(id).enchantment,
            W5cOth3Only::ArtifactOrTappedCreature => {
                let t = self.types_of(id);
                t.artifact || (t.creature && self.obj(id).tapped)
            }
        }
    }

    pub(super) fn w5co3_effect(&mut self, item: &StackItem, e: W5cOth3Effect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W5cOth3Effect::AddMana { colors, use_ } => {
                for &bits in colors {
                    self.add_restricted_mana(p, use_, mask_of(bits), 1); // game/restricted_mana.rs
                }
            }
            W5cOth3Effect::AddOneColor { n, use_ } => self.w5co3_ask(p, src, n, Asked::Restricted(use_)),
            W5cOth3Effect::AddOneColorPerKindCounters(use_) => {
                let n = self.obj(src).kind_counters.clamp(0, 255) as u8;
                self.w5co3_ask(p, src, n, Asked::Restricted(use_));
            }
            W5cOth3Effect::AddKeptAnyColor(n) => {
                self.g9_add_kept(p, ManaSource::of(&crate::Color::ALL), n as u32)
            }
            W5cOth3Effect::AddKeptOneColorAmount => {
                let n = item.amount.clamp(0, 255) as u8;
                self.w5co3_ask(p, src, n, Asked::Kept);
            }
        }
    }

    /// Asks `p` for the color of `n` mana (none asked for no mana).
    fn w5co3_ask(&mut self, p: PlayerId, src: ObjId, n: u8, what: Asked) {
        if n == 0 {
            return;
        }
        self.w5co3.asked = Some((src, what));
        self.ask(p, Decision::ManaOfOneColor { source: src, n });
    }

    /// The color this lane asked for: adds the mana. Returns whether it was this lane's question.
    pub(super) fn w5co3_answered(&mut self, p: PlayerId, d: &Decision, a: Action) -> bool {
        let (Decision::ManaOfOneColor { source, n }, Action::Mode(i)) = (d, a) else {
            return false;
        };
        let Some((src, what)) = self.w5co3.asked.filter(|e| e.0 == *source) else {
            return false;
        };
        let _ = src;
        self.w5co3.asked = None;
        let k = i as usize % 5;
        match what {
            Asked::Restricted(use_) => {
                let mut mask = [false; 5];
                mask[k] = true;
                self.add_restricted_mana(p, use_, mask, *n as u32);
            }
            Asked::Kept => self.g9_add_kept(p, ManaSource::of(&[crate::Color::ALL[k]]), *n as u32),
        }
        true
    }
}
