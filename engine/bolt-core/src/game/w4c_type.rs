//! Push 4 core, lane type: effects that change what a permanent is (CR 613.1d-613.1f, 613.4b): card
//! types and subtypes, colors, base power and toughness, and losing abilities or one keyword.
//!
//! [`W4cTypeEffect::Become`] is a resolved effect: a [`W4cBecome`] says what changes, until end of
//! turn or for as long as the permanent stays. It's kept as a [`TypeChange`] with the parts that
//! struct lacks in [`W4cTypeChange`], so everything that reads type changes reads these too.
//!
//! [`W4cTypeExt::statics`] are continuous effects, plain data on the card, read live from the
//! battlefield. Those that take a land's or permanent's own abilities away with its types (a basic
//! land type, CR 305.7; "is a Treasure artifact") and "it's a land, not a creature" give the object
//! a changed copy of its definition instead ([`Form`]), which [`Game::def_of`] answers with, so
//! everything that reads the card sees them. A form changes the definition it's given.
//!
//! **Timestamps** (CR 613.7). While [`W4cTypeState::on`], every permanent, type change and
//! until-end-of-turn creature form has a stamp, given by [`Game::w4ty_tick`] when it's first seen (each
//! state-based check, and before one of this lane's effects applies). Within a layer the hooks
//! below compare this lane's stamps with the others', and answer only where this lane's change is
//! the one that counts; otherwise the engine's own answer stands.
//!
//! `on` is set the first time one of this lane's effects resolves. Until then nothing here runs, and
//! no order is lost: this lane's effect is newer than all that was there before it, and the order
//! among the others isn't this lane's to decide.

use std::cell::Cell;
use std::sync::Arc;

use super::*;

/// What a permanent becomes. The default changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cBecome {
    /// A creature in addition to its other types.
    pub creature: bool,
    /// An artifact in addition to its other types.
    pub artifact: bool,
    /// These subtypes in addition to its others.
    pub subtypes: &'static [&'static str],
    /// This creature type and no other ("becomes a blue Frog"). Its card types stay (CR 205.1b).
    pub only_creature_type: Option<&'static str>,
    pub all_creature_types: bool,
    pub no_creature_types: bool,
    /// These colors and no others.
    pub colors: Option<[bool; 5]>,
    /// These colors in addition to its others.
    pub add_colors: [bool; 5],
    pub base_pt: Option<W4cPt>,
    pub keywords: Keywords,
    pub lose_abilities: bool,
}

/// Where a base power and toughness comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cPt {
    Fixed(i32, i32),
    /// The source's power and toughness as this resolves (CR 608.2h), or as it last was.
    Source,
    /// The greatest mana value among your commanders, as this resolves.
    GreatestCommanderManaValue,
    /// It gains "This creature's power and toughness are each equal to the number of lands you
    /// control": counted continuously for its controller, and gone if it loses its abilities after.
    LandsYouControl,
    /// Its own mana value (a continuous effect's).
    ManaValue,
}

/// The parts of a [`TypeChange`] this lane adds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cTypeChange {
    /// It's one of this lane's.
    pub mine: bool,
    /// Its timestamp (CR 613.7b), for any type change; 0 before the next tick.
    pub stamp: u32,
    pub only_creature_type: Option<&'static str>,
    pub no_creature_types: bool,
    pub add_colors: [bool; 5],
    /// `Fixed` or `LandsYouControl`: the rest are worked out as the effect resolves.
    pub base_pt: Option<W4cPt>,
    pub keywords: Keywords,
    /// It ends as this player's next turn begins (with `TypeChange::turn` `u32::MAX`).
    pub until_turn_of: Option<u8>,
}

/// A continuous effect of a permanent. The card also needs a (neutral) `Static`, which is what
/// lists it among the engine's static sources.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cTypeStatic {
    pub of: W4cTypeOf,
    /// "As long as you control this many enchantments" (0: always).
    pub enchantments: u8,
    pub does: W4cTypeDoes,
}

/// What a [`W4cTypeStatic`] applies to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypeOf {
    This,
    /// Enchanted permanent, equipped creature.
    Attached,
    OtherCreatures,
    /// Each other non-Aura enchantment you control.
    OtherYourNonAuraEnchantments,
    NonbasicLands,
    /// Lands you control, and land cards you own that aren't on the battlefield. With `Become`, whose
    /// `subtypes` are nonbasic land types.
    YourLandsAnywhere,
    /// Nonlegendary creatures the player this enchants controls.
    EnchantedPlayersNonlegendaryCreatures,
    /// Creatures you control, creature spells you control, and creature cards you own that aren't on
    /// the battlefield.
    YourCreaturesAnywhere,
    /// Nonland permanents you control, permanent spells you control, and nonland permanent cards you
    /// own that aren't on the battlefield.
    YourNonlandsAnywhere,
    /// Creatures that aren't of this type, anyone's ("Non-Archon creatures").
    CreaturesWithout(&'static str),
    /// Other creatures you control.
    OtherYourCreatures,
    /// Creatures you control with +1/+1 counters on them.
    YourCreaturesWithPlusCounters,
}

/// What a [`W4cTypeStatic`] does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypeDoes {
    /// Of a [`W4cBecome`]: `creature`, `artifact`, `subtypes`, `no_creature_types` and `base_pt`
    /// (`Fixed` or `ManaValue`).
    Become(W4cBecome),
    /// They are this basic land type (CR 305.7), with `NonbasicLands`.
    BasicLand(&'static str),
    /// As long as it has a counter of its kind on it, it's a land and not a creature, with `This`.
    SlumberingLand,
    /// It's a Treasure artifact with that ability, and loses all other abilities, with `Attached`.
    Treasure,
    /// It's a colorless Clue artifact with that ability, and loses all other abilities, with
    /// `Attached`.
    Clue,
    LoseKeywords(Keywords),
    /// They are the source's chosen creature type in addition.
    ChosenCreatureType,
}

/// A card's lane type pieces (`ManaExt::w4c_type`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cTypeExt {
    pub statics: Vec<W4cTypeStatic>,
}

/// Which permanents change. A group is fixed as the effect resolves (CR 611.2c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypeWho {
    /// The target in this slot.
    Slot(u8),
    /// The source, if it's still the same object (CR 400.7).
    Source,
    /// Each creature the target player in this slot controls.
    CreaturesOfPlayer(u8),
    /// Each other permanent you control with this subtype.
    OtherYours(&'static str),
    /// Each permanent you control with this subtype, the source too (Vihaan, Goldwaker).
    Yours(&'static str),
    /// Each creature your opponents control.
    OpponentsCreatures,
    /// Each unblocked creature, anyone's.
    UnblockedCreatures,
}

/// Lane type's effects ([`Effect::LaneW4cType`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cTypeEffect {
    /// "[These] become ...": until end of turn, or (`for_good`) with no duration.
    Become {
        who: W4cTypeWho,
        how: W4cBecome,
        for_good: bool,
    },
    /// "Until your next turn, [these] become ...".
    BecomeUntilYourNextTurn { who: W4cTypeWho, how: W4cBecome },
    /// "Return target ... card to the battlefield [under your control]. It's a ...": it enters as that
    /// already (CR 611.2e).
    ReturnAs { slot: u8, how: W4cBecome },
    /// "Return target enchantment card from your graveyard to the battlefield": an Aura enters
    /// attached to what you choose, or stays where it is (CR 303.4f, 303.4g).
    ReturnEnchantment(u8),
}

/// A permanent's stamps.
#[derive(Clone, Copy, Debug, Default)]
struct Seen {
    /// Its zone-change count and face: a new object or face has a new timestamp (CR 613.7f, 613.7g).
    face: Option<(u32, bool, bool)>,
    /// So does an Aura or Equipment as it becomes attached (CR 613.7e).
    attached_to: Option<(ObjId, u32)>,
    stamp: u32,
    eot: Option<(u32, i32, i32, &'static str, Keywords)>,
    eot_stamp: u32,
    /// The stage it has reached and its "becomes a ... creature" form without a duration
    /// (`Object::stage`, `Object::animated`).
    form: (u8, Option<(i32, i32)>),
    form_stamp: u32,
}

/// Abilities an effect took from a permanent, for keywords given to it since (CR 613.7).
#[derive(Clone, Copy, Debug)]
struct Loss {
    id: ObjId,
    zcc: u32,
    /// A resolved effect's: until the end of this turn (`u32::MAX`: for good).
    turn: u32,
    /// A continuous effect's: its Aura or Equipment, for as long as it has this stamp.
    by: Option<ObjId>,
    stamp: u32,
    /// The keywords taken (None: every ability).
    only: Option<Keywords>,
    /// The until-end-of-turn effects on it that are older: how many, and of which turn.
    older: (u32, usize),
    /// The keywords it had just before.
    before: Keywords,
    granted: Keywords,
    counters: Keywords,
    next_turn: Keywords,
    emblems: usize,
}

/// A permanent this lane changed, as it was on the battlefield, while it leaves (CR 603.10a).
#[derive(Clone, Copy, Debug)]
struct Leaving {
    id: ObjId,
    types: Types,
    lost_abilities: bool,
}

/// A continuous effect of a permanent that has left since the last tick, so that what leaves with it
/// still sees it (CR 603.10a, 704.3).
#[derive(Clone, Copy, Debug)]
struct Ghost {
    id: ObjId,
    controller: PlayerId,
    attached_to: Option<(ObjId, u32)>,
    enchanted_player: Option<PlayerId>,
    stamp: u32,
    effect: W4cTypeStatic,
}

/// What a [`Form`] makes of a definition.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Reshape {
    slumbering: bool,
    /// Its land types are these basic ones, in WUBRG order (CR 305.7).
    basic: Option<[bool; 5]>,
    /// It's a Treasure artifact, or with `clue` a Clue one, and nothing else.
    treasure: bool,
    clue: bool,
    /// An artifact in addition.
    artifact: bool,
}

/// A permanent's changed definition.
#[derive(Clone, Debug)]
struct Form {
    /// The object it's for: its zone-change count, card and face.
    object: (u32, usize, bool, bool),
    reshape: Reshape,
    /// The definition it changes, kept to tell when that has changed. None: the card's own.
    given: Option<Box<CardDef>>,
    def: Arc<CardDef>,
}

/// What a player's spells and their cards off the battlefield are in addition (Encroaching Mycosynth,
/// Arcane Adaptation).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Elsewhere {
    /// Their permanent spells and nonland permanent cards are artifacts.
    artifacts: bool,
    /// Their creature spells and creature cards are these types.
    creatures: Vec<String>,
    /// Their land cards are these land types.
    lands: Vec<&'static str>,
}

/// A card's or spell's changed definition off the battlefield. It outlasts zone changes there, so
/// what looks at the card as it moves sees it.
#[derive(Clone, Debug)]
struct Away {
    /// The card and face.
    object: (usize, bool),
    /// Whose effect it is.
    by: PlayerId,
    def: Arc<CardDef>,
}

/// Lane type's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cTypeState {
    pub on: bool,
    /// Some card in the game has a continuous effect of this lane's.
    statics: bool,
    /// Some card in the game has one that gives types or base power and toughness to what it applies
    /// to (`Become`, `ChosenCreatureType`).
    gives: bool,
    /// Some card in the game has one that needs a `Form`.
    pub(super) forms_on: bool,
    /// By object number.
    forms: Vec<Option<Box<Form>>>,
    /// By player, if any player's is something.
    elsewhere: Vec<Elsewhere>,
    /// By object number.
    away: Vec<Option<Away>>,
    ghosts: Vec<Ghost>,
    /// The effects whose "as long as you control ... enchantments" holds.
    enough: Vec<(ObjId, W4cTypeStatic)>,
    clock: u32,
    seen: Vec<Seen>,
    /// The stamps of `lpn.toughness`'s entries, in its order (Tree of Perdition).
    trees: Vec<u32>,
    losses: Vec<Loss>,
    leaving: Vec<Leaving>,
}

thread_local! {
    /// The next `keywords` call answers without this lane's changes.
    static PLAIN: Cell<bool> = const { Cell::new(false) };
    /// The next `statics_on_giving` leaves out sources no newer than this stamp.
    static NEWER_THAN: Cell<u32> = const { Cell::new(0) };
}

/// The stamp the statics being asked for must be newer than (0: all of them). Taken, so that what
/// those statics ask in turn isn't filtered.
#[inline]
pub(super) fn take_newer_than() -> u32 {
    NEWER_THAN.with(|c| c.replace(0))
}

/// Subtypes that aren't creature types and aren't in `NONCREATURE_SUBTYPES` (CR 205.3g-205.3q).
const MORE_NONCREATURE_SUBTYPES: [&str; 26] = [
    "Attraction",
    "Background",
    "Blood",
    "Bobblehead",
    "Cartouche",
    "Case",
    "Contraption",
    "Fortification",
    "Gold",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Lesson",
    "Map",
    "Omen",
    "Plan",
    "Planet",
    "Powerstone",
    "Role",
    "Room",
    "Rune",
    "Spacecraft",
    "Stone",
    "Trap",
    "Adventure",
];

/// "Can't be blocked" and "can't block" from something else aren't abilities it has (CR 113.1).
fn not_abilities() -> Keywords {
    Keywords::UNBLOCKABLE.with(Keywords::CANT_BLOCK)
}

fn is_creature_type(s: &str) -> bool {
    !NONCREATURE_SUBTYPES.contains(&s) && !MORE_NONCREATURE_SUBTYPES.contains(&s)
}

/// Cards with `*` for power or toughness: their counting bonus is that `*` (CR 604.3), which a base
/// power and toughness set by an effect replaces (CR 613.4a, 613.4b). The last three are tokens.
/// `every_star_is_replaced_by_a_set_base` (bolt-cards/tests/w4_c_type.rs) finds a missing one.
const STARS: [&str; 61] = [
    "Adeline, Resplendent Cathar",
    "Ashaya, Soul of the Wild",
    "Barrowgoyf",
    "Beanstalk Giant // Fertile Footsteps",
    "Body of Knowledge",
    "Bronze Guardian",
    "Broodstar",
    "Brotherhood Vertibird",
    "Consuming Aberration",
    "Cruel Somnophage // Can't Wake Up",
    "Crusader of Odric",
    "Cultivator Colossus",
    "Dakkon Blackblade",
    "Darksteel Juggernaut",
    "Dungrove Elder",
    "Enigma Drake",
    "Esgaroth Garrison",
    "Filigree Attendant",
    "Geist-Honored Monk",
    "Greensleeves, Maro-Sorcerer",
    "Harmonious Grovestrider",
    "Haughty Djinn",
    "Jagged-Scar Archers",
    "Katilda, Dawnhart Martyr // Katilda's Rising Dawn",
    "Lhurgoyf",
    "Lord of Extinction",
    "Lumbering Worldwagon",
    "Lumra, Bellow of the Woods",
    "Malignus",
    "Master of Etherium",
    "Mirkwood Pathmaker",
    "Molimo, Maro-Sorcerer",
    "Mortivore",
    "Multani, Maro-Sorcerer",
    "Necrogoyf",
    "Nighthawk Scavenger",
    "Pack Rat",
    "Polygoyf",
    "Psychosis Crawler",
    "Sandman, Shifting Scoundrel",
    "Seraph of the Masses",
    "Serra Avatar",
    "Sewer Nemesis",
    "Silverwing Squadron",
    "Snow Villiers",
    "Soul of Eternity",
    "Spellheart Chimera",
    "Squawkroaster",
    "Suki, Kyoshi Warrior",
    "Tarmogoyf",
    "Tishana, Voice of Thunder",
    "Titania, Gaea Incarnate",
    "Uchuulon",
    "Ulvenwald Hydra",
    "Wayfaring Temple",
    "Wintermoor Commander",
    "Zendikar Incarnate",
    "Zurgo's Vanguard",
    // Tokens.
    "Avatar",
    "Spirit Cleric",
    "Treefolk",
];

/// Cards and a token (Minn's) that get +1/+0 "for each other" of their own kind, and are defined with
/// one power less than printed and +1/+0 for each of that kind, themselves included.
const COUNT_THEMSELVES: [&str; 4] = [
    "Boneclub Berserker",
    "Persistent Marshstalker",
    "Rat Colony",
    "Illusion",
];

/// `given` as `r` makes it. `printed` is the card's own definition: what `given` has beyond it was
/// given to it by something else, which a basic land type doesn't take away (CR 305.7).
fn reshaped(given: &CardDef, printed: &CardDef, r: Reshape) -> CardDef {
    let mut d = given.clone();
    if r.slumbering {
        d.types.land = true;
        d.types.creature = false;
    }
    d.types.artifact |= r.artifact;
    if r.basic.is_none() && !r.treasure {
        return d;
    }
    let mut e = CardDef::creature(&d.name, "", d.power, d.toughness, Keywords::NONE);
    e.cost = d.cost;
    e.types = d.types;
    e.subtypes = d.subtypes;
    e.colors = d.colors;
    e.color_identity = d.color_identity;
    e.token = d.token;
    e.aura = d.aura;
    e.spell = d.spell; // what an Aura may enchant
    e.back = d.back;
    // They keep their places, for one that's on the stack already (CR 113.7a).
    e.triggers = d.triggers;
    let kept = if r.treasure {
        usize::MAX
    } else {
        printed.triggers.len()
    };
    for t in e.triggers.iter_mut().take(kept) {
        t.when = When::Never;
    }
    e.activated = d.activated; // refused by `Game::w4ty_lost_activated`
    e.loyalty_abilities = d.loyalty_abilities; // only a planeswalker's
    if !given.statics.is_empty() {
        // Still among the static sources, with nothing to say.
        let kept = given.statics.iter().skip(printed.statics.len()).copied();
        e.statics = if r.treasure { Vec::new() } else { kept.collect() };
        e.statics.push(NOTHING_STATIC);
    }
    if let Some(basic) = r.basic {
        let land_type =
            |s: &String| LAND_TYPES.contains(&s.as_str()) || NONBASIC_LAND_TYPES.contains(&s.as_str());
        e.subtypes.retain(|s| !land_type(s));
        let mut m = ManaSource::default();
        for (i, t) in LAND_TYPES.iter().enumerate().filter(|&(i, _)| basic[i]) {
            e.subtypes.push(t.to_string());
            m.colors[i] = true;
        }
        e.mana = Some(m);
    }
    if r.treasure {
        // It loses its abilities in layer 6: what they do from layer 4 on goes on (CR 613.6).
        let own = d.mana_ext.w4c_type.statics.iter().copied();
        let own = own.filter(|s| !matches!(s.does, W4cTypeDoes::LoseKeywords(_)) && !only_base_pt(s.does));
        e.mana_ext.w4c_type.statics = own.collect();
        e.nonbasic_lands_are_mountains = d.nonbasic_lands_are_mountains;
        e.lands_are_swamps = d.lands_are_swamps;
        e.lands_are_forests = d.lands_are_forests;
        e.lands_every_basic_type = d.lands_every_basic_type;
        e.your_creatures_every_creature_type = d.your_creatures_every_creature_type;
        e.swamps_are_creatures = d.swamps_are_creatures;
        e.animates_big_noncreatures_your_turn = d.animates_big_noncreatures_your_turn;
        e.your_nontoken_creatures_are_forest_lands = d.your_nontoken_creatures_are_forest_lands;
        e.types = Types {
            artifact: true,
            legendary: e.types.legendary,
            basic: e.types.basic,
            snow: e.types.snow,
            ..Types::default()
        };
        e.subtypes = vec!["Treasure".to_string()];
        e.aura = false;
        e.mana = Some(ManaSource::of(&crate::Color::ALL));
        e.sac_for_mana = true;
    }
    if r.clue {
        e.subtypes = vec!["Clue".to_string()];
        e.colors = [false; 5];
        (e.mana, e.sac_for_mana) = (None, false);
        e.activated.push(w4c_last2::clue_ability()); // the last one
    }
    e
}

/// A static ability that does nothing.
const NOTHING_STATIC: Static = Static {
    scope: Scope::This,
    your_turn_only: false,
    condition: None,
    subtype: None,
    lose_abilities: false,
    base_pt: None,
    protection: [false; 5],
    scale: None,
    power: 0,
    toughness: 0,
    keywords: Keywords::NONE,
    set_colors: None,
    becomes_land: false,
};

/// Whether it sets base power and toughness and does nothing in layers 4 and 5: its source has already
/// lost it, where it loses its abilities (CR 613.6).
fn only_base_pt(does: W4cTypeDoes) -> bool {
    matches!(does, W4cTypeDoes::Become(h) if h == W4cBecome { base_pt: h.base_pt, ..W4cBecome::default() })
}

/// It makes what it's attached to an artifact of one kind and nothing else.
fn one_artifact(does: W4cTypeDoes) -> bool {
    matches!(does, W4cTypeDoes::Treasure | W4cTypeDoes::Clue)
}

impl Game {
    // ------------------------------------------------------------------ timestamps

    /// Stamps what's new since the last tick, in the battlefield's order.
    pub(super) fn w4ty_tick(&mut self) {
        for i in 0..self.battlefield.len() {
            let id = self.battlefield[i];
            let n = id.0 as usize;
            if self.w4ty.seen.len() <= n {
                self.w4ty
                    .seen
                    .resize(self.objects.len().max(n + 1), Seen::default());
            }
            let o = &self.objects[n];
            let face = Some((o.zcc, o.face_down, o.transformed));
            let (attached_to, eot, form) = (o.attached_to, o.eot_creature, (o.stage, o.animated));
            let unstamped = o.type_changes.iter().any(|c| c.w4c_type.stamp == 0);
            let mut s = self.w4ty.seen[n];
            if s.face != face || (attached_to.is_some() && s.attached_to != attached_to) {
                self.w4ty.clock += 1;
                s.stamp = self.w4ty.clock;
                if s.face.map(|f| f.0) != face.map(|f| f.0) {
                    (s.eot, s.form) = (None, (0, None));
                }
                s.face = face;
            }
            s.attached_to = attached_to;
            if s.eot != eot {
                self.w4ty.clock += 1;
                (s.eot, s.eot_stamp) = (eot, self.w4ty.clock);
            }
            if s.form != form {
                self.w4ty.clock += 1;
                (s.form, s.form_stamp) = (form, self.w4ty.clock);
            }
            self.w4ty.seen[n] = s;
            if unstamped {
                for c in &mut self.objects[n].type_changes {
                    if c.w4c_type.stamp == 0 {
                        self.w4ty.clock += 1;
                        c.w4c_type.stamp = self.w4ty.clock;
                    }
                }
            }
        }
        while self.w4ty.trees.len() < self.lpn.toughness.len() {
            self.w4ty.clock += 1;
            self.w4ty.trees.push(self.w4ty.clock);
        }
        if !self.w4ty.losses.is_empty() {
            let mut losses = std::mem::take(&mut self.w4ty.losses);
            losses.retain(|l| self.w4ty_loss_applies(l));
            self.w4ty.losses = losses;
        }
        if self.w4ty.statics {
            self.w4ty.ghosts.clear();
            self.w4ty_note_losses();
        }
        if self.w4ty.forms_on {
            self.w4ty_reshape();
        }
        if self.w4ty.statics {
            self.w4ty_count();
        }
    }

    /// A card definition is in the game: sets this lane's gates.
    pub(super) fn w4ty_note_def(&mut self, def: usize) {
        let d = &self.defs[def];
        let back = d.back.as_ref().map(|b| &b.mana_ext.w4c_type.statics);
        let mut forms = false;
        let mut any = false;
        let mut gives = false;
        for s in d
            .mana_ext
            .w4c_type
            .statics
            .iter()
            .chain(back.into_iter().flatten())
        {
            any = true;
            gives |= matches!(s.does, W4cTypeDoes::Become(_) | W4cTypeDoes::ChosenCreatureType);
            forms |= matches!(
                s.does,
                W4cTypeDoes::BasicLand(_)
                    | W4cTypeDoes::SlumberingLand
                    | W4cTypeDoes::Treasure
                    | W4cTypeDoes::Clue
            ) || matches!(
                s.of,
                W4cTypeOf::YourCreaturesAnywhere
                    | W4cTypeOf::YourNonlandsAnywhere
                    | W4cTypeOf::YourCreaturesWithPlusCounters
                    | W4cTypeOf::YourLandsAnywhere
            );
        }
        self.w4ty.on |= any;
        self.w4ty.statics |= any;
        self.w4ty.gives |= gives;
        self.w4ty.forms_on |= forms;
    }

    // ------------------------------------------------------------------ continuous effects

    /// This lane's continuous effects now. What takes a source's abilities away in layer 6 doesn't
    /// stop one that began in layer 4 (CR 613.6), so only a form (layer 4) does, by leaving the
    /// source's definition without it.
    fn w4ty_effects(&self) -> impl Iterator<Item = Ghost> + '_ {
        // Most permanents' cards have none, on either face: told from the card alone, since a copy's
        // `Object::def` is what it copies and a form only takes some away.
        let has = |d: &CardDef| !d.mana_ext.w4c_type.statics.is_empty();
        let mine = move |x: &&ObjId| {
            let d = &self.defs[self.obj(**x).def];
            has(d) || d.back.as_ref().is_some_and(|b| has(b))
        };
        let here = self.static_sources.iter().filter(mine).flat_map(move |&x| {
            self.def_of(x)
                .mana_ext
                .w4c_type
                .statics
                .iter()
                .map(move |&effect| {
                    let o = self.obj(x);
                    Ghost {
                        id: x,
                        controller: o.controller,
                        attached_to: o.attached_to,
                        enchanted_player: o.enchanted_player,
                        stamp: self.w4ty_stamp(x),
                        effect,
                    }
                })
        });
        here.chain(self.w4ty.ghosts.iter().copied())
    }

    /// The `Become` effects that apply to `id`, whose types are `t`, with their stamps.
    fn w4ty_becomes(&self, id: ObjId, t: Types) -> Vec<(u32, W4cBecome)> {
        self.w4ty_becomes_where(id, t, |_| true)
    }

    /// Those of them that `wanted` is true of, asked before whether they apply.
    fn w4ty_becomes_where(
        &self,
        id: ObjId,
        t: Types,
        wanted: impl Fn(&W4cBecome) -> bool,
    ) -> Vec<(u32, W4cBecome)> {
        let mut v = Vec::new();
        if !self.w4ty.gives || self.obj(id).zone != Zone::Battlefield {
            return v;
        }
        for g in self.w4ty_effects() {
            let W4cTypeDoes::Become(how) = g.effect.does else {
                continue;
            };
            if wanted(&how) && self.w4ty_applies(&g, id, t) {
                v.push((g.stamp, how));
            }
        }
        v
    }

    /// Whether `g` applies to `id`, a permanent whose types are `t`.
    fn w4ty_applies(&self, g: &Ghost, id: ObjId, t: Types) -> bool {
        let o = self.obj(id);
        let yours = g.controller == o.controller;
        let applies = match g.effect.of {
            W4cTypeOf::This => g.id == id,
            W4cTypeOf::Attached => g.attached_to == Some((id, o.zcc)),
            W4cTypeOf::OtherCreatures => g.id != id && t.creature,
            W4cTypeOf::OtherYourNonAuraEnchantments => {
                g.id != id
                    && yours
                    && t.enchantment
                    && !o.bestowed
                    && !self.def_of(id).subtypes.iter().any(|s| s == "Aura")
            }
            W4cTypeOf::NonbasicLands => false,
            W4cTypeOf::YourLandsAnywhere => yours && t.land,
            W4cTypeOf::EnchantedPlayersNonlegendaryCreatures => {
                g.enchanted_player == Some(o.controller) && t.creature && !t.legendary
            }
            W4cTypeOf::YourCreaturesAnywhere => yours && t.creature,
            W4cTypeOf::YourNonlandsAnywhere => yours && !t.land,
            W4cTypeOf::CreaturesWithout(s) => t.creature && !self.has_subtype(id, s),
            W4cTypeOf::OtherYourCreatures => g.id != id && yours && t.creature,
            W4cTypeOf::YourCreaturesWithPlusCounters => yours && t.creature && o.counters > 0,
        };
        applies && self.w4ty_enough(g) && !(only_base_pt(g.effect.does) && self.lost_abilities(g.id))
    }

    /// The creature type the source of `g` gives, if it gives a chosen one.
    fn w4ty_chosen(&self, g: &Ghost) -> Option<&str> {
        if g.effect.does != W4cTypeDoes::ChosenCreatureType {
            return None;
        }
        let o = self.obj(g.id);
        let last = o.last_chosen_type.as_deref();
        o.chosen_type
            .as_deref()
            .or(last.filter(|_| o.zone != Zone::Battlefield))
    }

    /// Whether this lane's "enchant nonland permanent" Aura may be attached to a permanent whose types
    /// are `t` (CR 303.4c).
    pub(super) fn w4ty_enchants(&self, aura: ObjId, t: Types) -> bool {
        let d = self.def_of(aura);
        let nonland = d.spell.as_ref().and_then(|s| s.targets.first());
        if self.last2_enchants_clue(aura) {
            return true; // In Too Deep
        }
        d.aura
            && !t.land
            && nonland.is_some_and(|f| f.nonland_permanents)
            && !d.mana_ext.w4c_type.statics.is_empty()
    }

    /// "As long as you control five or more enchantments", as last counted.
    fn w4ty_enough(&self, g: &Ghost) -> bool {
        g.effect.enchantments == 0 || self.w4ty.enough.contains(&(g.id, g.effect))
    }

    /// Counts them. It's done as things settle, not live, so enchantments that leave together were
    /// all still what this made them (CR 603.10a).
    fn w4ty_count(&mut self) {
        let enough = self
            .w4ty_effects()
            .filter(|g| g.effect.enchantments > 0)
            .filter(|g| {
                let theirs = self.permanents(g.controller);
                let n = theirs.filter(|&x| self.types_of(x).enchantment).count();
                n >= g.effect.enchantments as usize
            })
            .map(|g| (g.id, g.effect))
            .collect();
        self.w4ty.enough = enough;
    }

    /// Records what Auras and Equipment that have become attached take from their permanent.
    fn w4ty_note_losses(&mut self) {
        let mut new = Vec::new();
        for g in self.w4ty_effects() {
            let only = match g.effect.does {
                W4cTypeDoes::LoseKeywords(k) => Some(k),
                W4cTypeDoes::Treasure | W4cTypeDoes::Clue => None,
                _ => continue,
            };
            let Some((id, zcc)) = g.attached_to else {
                continue;
            };
            let known = |l: &Loss| l.by == Some(g.id) && l.stamp == g.stamp && l.id == id;
            if self.obj(id).zcc == zcc && !self.w4ty.losses.iter().any(known) {
                new.push((g.id, g.stamp, id, only));
            }
        }
        for (by, stamp, id, only) in new {
            let loss = self.w4ty_loss(id, Some(by), only, u32::MAX, stamp);
            self.w4ty.losses.push(loss);
        }
    }

    fn w4ty_loss_applies(&self, l: &Loss) -> bool {
        let o = self.obj(l.id);
        o.zcc == l.zcc
            && o.zone == Zone::Battlefield
            && (l.turn == u32::MAX || l.turn == self.turn)
            && l.by.is_none_or(|a| {
                self.obj(a).attached_to == Some((l.id, l.zcc))
                    && self.w4ty_stamp(a) == l.stamp
                    // One keyword: only a layer 6 effect, so it stops with its source's abilities.
                    && (l.only.is_none() || !self.lost_abilities(a))
            })
    }

    // ------------------------------------------------------------------ forms

    /// `id`'s changed definition.
    #[inline]
    pub(super) fn w4ty_def(&self, id: ObjId) -> Option<&CardDef> {
        if self.obj(id).zone == Zone::Battlefield {
            return self.w4ty_form(id).map(|f| &*f.def);
        }
        if self.w4ty.elsewhere.is_empty() {
            return None;
        }
        self.w4ty_away(id).map(|a| &*a.def)
    }

    /// `id`'s changed definition, not on the battlefield: a spell's by its controller, a card's by its
    /// owner.
    fn w4ty_away(&self, id: ObjId) -> Option<&Away> {
        let a = self.w4ty.away.get(id.0 as usize)?.as_ref()?;
        let o = self.obj(id);
        let by = if o.zone == Zone::Stack {
            o.controller
        } else {
            o.owner
        };
        (a.by == by && a.object == (o.def, o.transformed) && !o.face_down).then_some(a)
    }

    /// `id` is being cast by its controller.
    pub(super) fn w4ty_cast(&mut self, id: ObjId) {
        if !self.w4ty.elsewhere.is_empty() {
            self.w4ty_reshape_away(&[id]);
        }
    }

    /// Works out what every player's cards and spells are off the battlefield.
    fn w4ty_elsewhere(&mut self) {
        if !self.w4ty.gives {
            return; // nothing in the game reaches there
        }
        let mut now = vec![Elsewhere::default(); self.n_players()];
        for g in self.w4ty_effects() {
            let e = &mut now[g.controller];
            match g.effect.of {
                W4cTypeOf::YourNonlandsAnywhere => e.artifacts = true,
                W4cTypeOf::YourLandsAnywhere => {
                    if let W4cTypeDoes::Become(how) = g.effect.does {
                        e.lands.extend(how.subtypes);
                    }
                }
                W4cTypeOf::YourCreaturesAnywhere => {
                    e.creatures.extend(self.w4ty_chosen(&g).map(str::to_string));
                }
                _ => {}
            }
        }
        if now.iter().all(|e| *e == Elsewhere::default()) {
            if !self.w4ty.elsewhere.is_empty() {
                (self.w4ty.elsewhere, self.w4ty.away) = (Vec::new(), Vec::new());
            }
            return;
        }
        if self.w4ty.elsewhere != now {
            (self.w4ty.elsewhere, self.w4ty.away) = (now, Vec::new());
        }
        let ids: Vec<ObjId> = self
            .objects
            .iter()
            .filter(|o| o.zone != Zone::Battlefield && !o.face_down)
            .map(|o| o.id)
            .collect();
        self.w4ty_reshape_away(&ids);
    }

    fn w4ty_reshape_away(&mut self, ids: &[ObjId]) {
        if self.w4ty.away.len() < self.objects.len() {
            self.w4ty.away.resize(self.objects.len(), None);
        }
        // Copies of a card share its definition.
        let mut made: Vec<((usize, bool), PlayerId, Arc<CardDef>)> = Vec::new();
        for &id in ids {
            if self.w4ty_away(id).is_some() {
                continue;
            }
            let o = self.obj(id);
            let spell = o.zone == Zone::Stack;
            let by = if spell { o.controller } else { o.owner };
            let object = (o.def, o.transformed);
            let e = &self.w4ty.elsewhere[by];
            let printed = self.w4ty_printed(id);
            let t = printed.types;
            let artifact = e.artifacts && t.is_permanent() && (spell || !t.land) && !t.artifact;
            let creature = t.creature && !e.creatures.is_empty();
            let land = t.land && !spell && !e.lands.is_empty();
            // A token that has left isn't a card (CR 111.7).
            if !(artifact || creature || land) || (!spell && self.is_token(id)) {
                self.w4ty.away[id.0 as usize] = None;
                continue;
            }
            let known = made.iter().find(|m| m.0 == object && m.1 == by);
            let def = match known {
                Some(m) => m.2.clone(),
                None => {
                    let mut d = printed.clone();
                    d.types.artifact |= artifact;
                    if creature {
                        for s in &e.creatures {
                            if !d.subtypes.contains(s) {
                                d.subtypes.push(s.clone());
                            }
                        }
                    }
                    if land {
                        for s in &e.lands {
                            if !d.subtypes.iter().any(|x| x == s) {
                                d.subtypes.push(s.to_string());
                            }
                        }
                    }
                    let def = Arc::new(d);
                    made.push((object, by, def.clone()));
                    def
                }
            };
            self.w4ty.away[id.0 as usize] = Some(Away { object, by, def });
        }
    }

    #[inline]
    fn w4ty_form(&self, id: ObjId) -> Option<&Form> {
        let f = self.w4ty.forms.get(id.0 as usize)?.as_deref()?;
        let o = &self.objects[id.0 as usize];
        (o.zone == Zone::Battlefield && f.object == (o.zcc, o.def, o.face_down, o.transformed)).then_some(f)
    }

    /// Whether `id`'s land types are this lane's to say: Blood Moon's, Urborg's and Dryad of the
    /// Ilysian Grove's are in the form already, where they apply.
    pub(super) fn w4ty_basic(&self, id: ObjId) -> bool {
        self.w4ty_form(id).is_some_and(|f| f.reshape.basic.is_some())
    }

    /// The mana of a land whose basic land types are this lane's to say, also under the Aura that
    /// made it a land (Song of the Dryads). None: it's not one, or has lost even that.
    pub(super) fn w4ty_basic_mana(&self, id: ObjId) -> Option<ManaSource> {
        let f = self.w4ty_form(id).filter(|f| f.reshape.basic.is_some())?;
        let lost = self.type_changes(id).any(|c| c.lose_abilities)
            || self
                .attached_static(id)
                .is_some_and(|s| !s.becomes_land && s.lose_abilities);
        f.def.mana.filter(|_| !lost)
    }

    /// Whether activated ability `n` of `id` is one it has lost.
    pub(super) fn w4ty_lost_activated(&self, id: ObjId, n: usize) -> bool {
        self.w4ty_form(id).is_some_and(|f| {
            // A Clue's own ability is its last.
            (f.reshape.treasure && !(f.reshape.clue && n + 1 == f.def.activated.len()))
                || (f.reshape.basic.is_some() && n < self.w4ty_printed(id).activated.len())
        })
    }

    /// Whether activated ability `n` of `id` is the one a Clue form gave it, and nothing newer has
    /// taken it: what lost its abilities before still gets this one (CR 613.7).
    pub(super) fn w4ty_clue_ability(&self, id: ObjId, n: usize) -> bool {
        self.w4ty_form(id)
            .is_some_and(|f| f.reshape.clue && n + 1 == f.def.activated.len())
            && self
                .w4ty_one_artifact(id)
                .is_some_and(|(at, _)| !self.w4ty_lost_after(id, at))
    }

    /// The stamp of the newest effect that makes `id` an artifact of one kind, and whether that's a
    /// Clue.
    fn w4ty_one_artifact(&self, id: ObjId) -> Option<(u32, bool)> {
        let here = Some((id, self.obj(id).zcc));
        self.w4ty_effects()
            .filter(|g| one_artifact(g.effect.does) && g.attached_to == here)
            .map(|g| (g.stamp, g.effect.does == W4cTypeDoes::Clue))
            .max()
    }

    /// The definition of `id`'s card, before anyone's changes.
    fn w4ty_printed(&self, id: ObjId) -> &CardDef {
        let o = self.obj(id);
        let d = &self.defs[o.def];
        match &d.back {
            Some(back) if o.transformed => back,
            _ => d,
        }
    }

    /// `id` is entering the battlefield: what it is as it enters (CR 614.12).
    pub(super) fn w4ty_enters(&mut self, id: ObjId) {
        if self.w4ty.forms_on {
            self.w4ty_reshape_these(&[id], true);
        }
        if self.w4ty.statics {
            self.w4ty_count();
        }
    }

    /// Works out every permanent's form.
    fn w4ty_reshape(&mut self) {
        let ids = self.battlefield.clone();
        self.w4ty_reshape_these(&ids, false);
        self.w4ty_elsewhere();
    }

    fn w4ty_reshape_these(&mut self, ids: &[ObjId], entering: bool) {
        if self.w4ty.forms.len() < self.objects.len() {
            self.w4ty.forms.resize(self.objects.len(), None);
        }
        let slumbers = |g: &Game, x: ObjId| {
            let printed = g.w4ty_printed(x);
            let has = |s: &W4cTypeStatic| s.does == W4cTypeDoes::SlumberingLand;
            printed.mana_ext.w4c_type.statics.iter().any(has)
                && !g.obj(x).face_down
                && (g.obj(x).kind_counters > 0 || (entering && printed.zones.enters_with_kind_counters > 0))
        };
        // Read with every form off, so that what's there now is worked out from the cards.
        self.w4ty.forms_on = false;
        let effects: Vec<Ghost> = self.w4ty_effects().collect();
        if effects.is_empty() && !ids.iter().any(|&x| slumbers(self, x)) {
            // Nothing to change: no form at all.
            let mut changed = false;
            for x in ids {
                changed |= self.w4ty.forms[x.0 as usize].take().is_some();
            }
            self.w4ty.forms_on = true;
            if changed {
                self.recount_ability_loss();
            }
            return;
        }
        let artifacts = effects
            .iter()
            .any(|g| matches!(g.effect.does, W4cTypeDoes::Become(how) if how.artifact));
        let moon = self
            .battlefield
            .iter()
            .any(|&m| self.def_of(m).nonbasic_lands_are_mountains && self.ability_loss(m).is_none());
        let nonbasic = |g: &Game, x: ObjId| {
            let t = g.types_of(x);
            (t.land || slumbers(g, x)) && !t.basic
        };
        // Harbinger of the Seas: not one that is itself a nonbasic land under a Blood Moon, or a
        // basic land type (Song of the Dryads), which has lost the ability in layer 4 (CR 305.7).
        let harbingers: Vec<Ghost> = effects
            .iter()
            .copied()
            .filter(|g| matches!(g.effect.does, W4cTypeDoes::BasicLand(_)))
            .filter(|g| {
                self.attached_static(g.id)
                    .is_none_or(|s| !s.becomes_land || s.subtype.is_none())
                    && !(moon && nonbasic(self, g.id))
            })
            .collect();
        let mut wanted: Vec<(ObjId, Reshape)> = Vec::with_capacity(ids.len());
        for &x in ids {
            let mut r = Reshape {
                slumbering: slumbers(self, x),
                ..Reshape::default()
            };
            if effects.iter().any(|g| one_artifact(g.effect.does)) {
                let newest = self.w4ty_one_artifact(x);
                (r.treasure, r.clue) = (newest.is_some(), newest.is_some_and(|n| n.1));
            }
            // It's entering with counters or not yet a land: the land-changers don't apply before
            // it has them (CR 614.12).
            let settled = !(entering && r.slumbering);
            if settled && (!harbingers.is_empty() || (moon && r.slumbering)) && nonbasic(self, x) {
                r.basic = self.w4ty_basic_types(x, &harbingers, &nonbasic);
            }
            // An artifact now by one of this lane's effects: in the definition too, for all that reads
            // it there.
            if artifacts {
                let now = self.types_of(x);
                r.artifact = now.artifact
                    && !self.def_of(x).types.artifact
                    && self.w4ty_becomes(x, now).iter().any(|(_, how)| how.artifact);
            }
            wanted.push((x, r));
        }
        let mut changed = false;
        for (x, reshape) in wanted {
            let n = x.0 as usize;
            if reshape == Reshape::default() {
                changed |= self.w4ty.forms[n].take().is_some();
                continue;
            }
            let o = self.obj(x);
            let object = (o.zcc, o.def, o.face_down, o.transformed);
            let given = self.def_of(x);
            // The card's own needs no comparing: `object` has the card and the face.
            let given_own = std::ptr::eq(given, self.w4ty_printed(x));
            let same = self.w4ty.forms[n].as_ref().is_some_and(|f| {
                let given_same = match &f.given {
                    None => given_own,
                    Some(d) => !given_own && **d == *given,
                };
                f.object == object && f.reshape == reshape && given_same
            });
            if same {
                continue;
            }
            let def = Arc::new(reshaped(given, self.w4ty_printed(x), reshape));
            let form = Form {
                object,
                reshape,
                given: (!given_own).then(|| Box::new(given.clone())),
                def,
            };
            self.w4ty.forms[n] = Some(Box::new(form));
            changed = true;
        }
        self.w4ty.forms_on = true;
        if changed {
            self.recount_ability_loss();
        }
    }

    /// The basic land types of the nonbasic land `x` where a Harbinger of the Seas or a Blood Moon
    /// applies: the newest that sets them (CR 613.7), and what's newer that adds to them. None if
    /// the engine's own answer stands.
    fn w4ty_basic_types(
        &self,
        x: ObjId,
        harbingers: &[Ghost],
        nonbasic: &impl Fn(&Game, ObjId) -> bool,
    ) -> Option<[bool; 5]> {
        let index = |s: &str| LAND_TYPES.iter().position(|&t| t == s);
        let mut set: Option<(u32, usize)> = None;
        let mut take = |at: u32, i: Option<usize>| {
            if let Some(i) = i.filter(|_| set.is_none_or(|s| at >= s.0)) {
                set = Some((at, i));
            }
        };
        for g in harbingers {
            if let W4cTypeDoes::BasicLand(s) = g.effect.does {
                take(g.stamp, index(s));
            }
        }
        for &m in &self.battlefield {
            if m != x && self.def_of(m).nonbasic_lands_are_mountains && self.ability_loss(m).is_none() {
                take(self.w4ty_stamp(m), index("Mountain"));
            }
            // Song of the Dryads on what was a land already. On another permanent it's what makes it
            // one, so the others depend on it and come after (CR 613.8a).
            let here = self.obj(m).attached_to == Some((x, self.obj(x).zcc));
            if here && self.w4ty_printed(x).types.land {
                for s in self.def_of(m).statics.iter().filter(|s| s.becomes_land) {
                    take(self.w4ty_stamp(m), s.subtype.and_then(index));
                }
            }
        }
        let (at, i) = set?;
        let mut types = [false; 5];
        types[i] = true;
        let p = self.obj(x).controller;
        for &a in &self.battlefield {
            let d = self.def_of(a);
            let all = d.lands_every_basic_type && self.obj(a).controller == p;
            // A nonbasic land that says so (Urborg) has lost it: the newer effect depends on the
            // older's removing it (CR 613.8a).
            if !(all || d.lands_are_swamps || d.lands_are_forests)
                || self.w4ty_stamp(a) <= at
                || nonbasic(self, a)
                || self.ability_loss(a).is_some()
            {
                continue;
            }
            types[2] |= d.lands_are_swamps;
            types[4] |= d.lands_are_forests;
            if all {
                types = [true; 5];
            }
        }
        for c in self.type_changes(x).filter(|c| Game::change_stamp(c) > at) {
            for i in c.subtypes.iter().filter_map(|s| index(s)) {
                types[i] = true;
            }
        }
        Some(types)
    }

    /// `id` was just given an until-end-of-turn creature form: a new timestamp, even if the form is
    /// the one it had.
    pub(super) fn w4ty_formed(&mut self, id: ObjId) {
        self.w4ty_tick();
        self.w4ty.clock += 1;
        let clock = self.w4ty.clock;
        if let Some(s) = self.w4ty.seen.get_mut(id.0 as usize) {
            s.eot_stamp = clock;
        }
    }

    /// The timestamp of a permanent's static abilities (CR 613.7a). One not seen yet is the newest.
    pub(super) fn w4ty_stamp(&self, id: ObjId) -> u32 {
        let o = self.obj(id);
        match self.w4ty.seen.get(id.0 as usize) {
            Some(s)
                if s.face == Some((o.zcc, o.face_down, o.transformed))
                    && (o.attached_to.is_none() || s.attached_to == o.attached_to) =>
            {
                s.stamp
            }
            _ => u32::MAX,
        }
    }

    /// The timestamp of `id`'s creature form until end of turn (`Game::eot_creature`).
    fn w4ty_eot_stamp(&self, id: ObjId) -> u32 {
        match self.w4ty.seen.get(id.0 as usize) {
            Some(s) if s.eot == self.obj(id).eot_creature => s.eot_stamp,
            _ => u32::MAX,
        }
    }

    /// The timestamp of `id`'s newest stage or lasting form.
    fn w4ty_form_stamp(&self, id: ObjId) -> u32 {
        let o = self.obj(id);
        match self.w4ty.seen.get(id.0 as usize) {
            Some(s) if s.form == (o.stage, o.animated) => s.form_stamp,
            _ => u32::MAX,
        }
    }

    fn change_stamp(c: &TypeChange) -> u32 {
        match c.w4c_type.stamp {
            0 => u32::MAX,
            s => s,
        }
    }

    /// The statics that apply to `id` (giving `sub`, if any) from sources newer than `after`.
    fn w4ty_statics_after(&self, id: ObjId, sub: Option<&str>, after: u32) -> Vec<Static> {
        NEWER_THAN.with(|c| c.set(after));
        self.statics_on_giving(id, sub).collect()
    }

    /// The Auras and Equipment attached to `id` that have their abilities.
    fn w4ty_attached(&self, id: ObjId) -> impl Iterator<Item = ObjId> + '_ {
        let here = Some((id, self.obj(id).zcc));
        self.battlefield
            .iter()
            .copied()
            .filter(move |&a| self.obj(a).attached_to == here && !self.lost_abilities(a))
    }

    // ------------------------------------------------------------------ effects

    pub(super) fn w4ty_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cTypeEffect) {
        self.w4ty.on = true;
        self.w4ty_tick();
        match e {
            W4cTypeEffect::Become { who, how, for_good } => {
                let change = self.w4ty_change(item, how, for_good);
                self.w4ty_become(item, legal, who, how, change);
            }
            W4cTypeEffect::BecomeUntilYourNextTurn { who, how } => {
                self.last2.until_turn = true;
                let mut change = self.w4ty_change(item, how, true);
                change.w4c_type.until_turn_of = Some(item.controller as u8);
                self.w4ty_become(item, legal, who, how, change);
            }
            W4cTypeEffect::ReturnAs { slot, how } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Graveyard {
                    return;
                }
                // CR 611.2e: it's already changed as it enters, so abilities that look at what
                // enters see it. It's written for the object it's about to be.
                let zcc = self.obj(id).zcc + 1;
                let change = TypeChange {
                    zcc,
                    ..self.w4ty_change(item, how, true)
                };
                self.obj_mut(id).type_changes.push(change);
                self.move_to_under(id, item.controller);
                let o = self.obj_mut(id);
                if o.zone != Zone::Battlefield || o.zcc != zcc {
                    o.type_changes.retain(|c| *c != change); // it never entered
                }
            }
            W4cTypeEffect::ReturnEnchantment(slot) => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone == Zone::Graveyard {
                    let (auras, others) = if self.def_of(id).aura {
                        (vec![id], vec![])
                    } else {
                        (vec![], vec![id])
                    };
                    self.lpt_graveyard_permanents_enter(auras, others, vec![], false);
                }
            }
        }
    }

    /// The permanent that `id`, a spell on the stack, becomes is `how` until end of turn (CR 400.7a):
    /// written for the object it's about to be, as `ReturnAs`.
    pub(super) fn w4ty_becomes_later(&mut self, item: &StackItem, id: ObjId, how: W4cBecome) {
        self.w4ty.on = true;
        self.w4ty_tick();
        let change = TypeChange {
            zcc: self.obj(id).zcc + 1,
            ..self.w4ty_change(item, how, false)
        };
        self.obj_mut(id).type_changes.push(change);
    }

    /// Each of `ids` loses `keywords` until end of turn; what gives them one later still does
    /// (CR 613.7).
    pub(super) fn w4ty_lose_keywords(&mut self, ids: &[ObjId], keywords: Keywords) {
        self.w4ty.on = true;
        self.w4ty_tick();
        self.w4ty.clock += 1;
        let (turn, stamp) = (self.turn, self.w4ty.clock);
        for &id in ids {
            let loss = self.w4ty_loss(id, None, Some(keywords), turn, stamp);
            self.w4ty.losses.push(loss);
        }
    }

    /// `change`, made of `how`, on each of `who`: a group is the ones there now (CR 611.2c).
    fn w4ty_become(
        &mut self,
        item: &StackItem,
        legal: &[bool],
        who: W4cTypeWho,
        how: W4cBecome,
        change: TypeChange,
    ) {
        let ids: Vec<ObjId> = match who {
            W4cTypeWho::Slot(n) => Game::slot_object(item, legal, n).into_iter().collect(),
            W4cTypeWho::Source => {
                let same = item.source_zcc.is_none_or(|z| z == self.obj(item.source).zcc);
                same.then_some(item.source).into_iter().collect()
            }
            W4cTypeWho::CreaturesOfPlayer(n) => self
                .players_for(item, legal, Who::TargetPlayer(n))
                .into_iter()
                .flat_map(|p| self.creatures(p))
                .collect(),
            W4cTypeWho::OtherYours(sub) => self
                .permanents(item.controller)
                .filter(|&x| x != item.source && self.has_subtype(x, sub))
                .collect(),
            W4cTypeWho::Yours(sub) => self
                .permanents(item.controller)
                .filter(|&x| self.has_subtype(x, sub))
                .collect(),
            W4cTypeWho::OpponentsCreatures => self
                .opponents(item.controller)
                .flat_map(|q| self.creatures(q))
                .collect(),
            W4cTypeWho::UnblockedCreatures => self.last2_unblocked(),
        };
        for &id in &ids {
            if self.obj(id).zone == Zone::Battlefield {
                if how.lose_abilities {
                    self.w4ty_lose(id, change.turn, change.w4c_type.stamp);
                }
                self.add_type_change(id, change);
            }
        }
    }

    /// `how` as a type change made now: amounts are worked out once (CR 608.2h, 611.2d).
    fn w4ty_change(&mut self, item: &StackItem, how: W4cBecome, for_good: bool) -> TypeChange {
        let base_pt = how.base_pt.map(|pt| match pt {
            W4cPt::Source => {
                let o = self.obj(item.source);
                let same = item.source_zcc.is_none_or(|z| z == o.zcc);
                let (p, t) = if same && o.zone == Zone::Battlefield {
                    (self.power(item.source), self.toughness(item.source))
                } else {
                    (o.last_power, o.last_toughness)
                };
                W4cPt::Fixed(p, t)
            }
            W4cPt::GreatestCommanderManaValue => {
                let p = item.controller;
                let mv = [self.commanders[p], self.partners[p]]
                    .into_iter()
                    .flatten()
                    .map(|c| self.w4ty_mana_value(c))
                    .max()
                    .unwrap_or(0) as i32;
                W4cPt::Fixed(mv, mv)
            }
            pt => pt,
        });
        debug_assert!(base_pt != Some(W4cPt::ManaValue), "a continuous effect's");
        self.w4ty.clock += 1;
        TypeChange {
            turn: if for_good { u32::MAX } else { self.turn },
            colors: how.colors,
            artifact: how.artifact,
            creature: how.creature,
            subtypes: how.subtypes,
            all_creature_types: how.all_creature_types,
            lose_abilities: how.lose_abilities,
            w4c_type: W4cTypeChange {
                mine: true,
                stamp: self.w4ty.clock,
                only_creature_type: how.only_creature_type,
                no_creature_types: how.no_creature_types,
                add_colors: how.add_colors,
                base_pt,
                keywords: how.keywords,
                until_turn_of: None,
            },
            ..TypeChange::default()
        }
    }

    /// An object's mana value (CR 202.3): X counts only on the stack (CR 202.3e).
    fn w4ty_mana_value(&self, id: ObjId) -> u32 {
        let o = self.obj(id);
        if o.eternalized {
            return 0; // no mana cost
        }
        let cost = &self.def_of(id).cost;
        let x = if o.zone == Zone::Stack { o.x as u32 } else { 0 };
        cost.mana_value() + cost.x as u32 * x
    }

    /// Before `id` loses all abilities: what other effects gave it until end of turn goes with
    /// them, and what lasts longer is recorded, to come back when the loss ends.
    fn w4ty_lose(&mut self, id: ObjId, turn: u32, stamp: u32) {
        let zcc = self.obj(id).zcc;
        let before = self.keywords(id).without(not_abilities());
        if let Some(ms) = self.until_eot.0.get_mut(&id) {
            for m in ms.iter_mut().filter(|m| m.zcc == zcc) {
                m.keywords = m.keywords.without(m.keywords.without(not_abilities()));
                m.dies = None;
            }
        }
        let now = self.turn;
        self.protection_grants
            .retain(|g| !(g.0 == id && g.1 == zcc && g.3 == now));
        self.type_protection_grants
            .retain(|g| !(g.0 == id && g.1 == zcc && g.3 == now));
        self.colorless_protection_grants
            .retain(|g| !(g.0 == id && g.1 == zcc && g.2 == now));
        self.infect_until_eot.retain(|g| !(g.0 == id && g.1 == zcc));
        self.toxic_until_eot.retain(|g| !(g.0 == id && g.1 == zcc));
        let loss = Loss {
            before,
            ..self.w4ty_loss(id, None, None, turn, stamp)
        };
        self.w4ty.losses.push(loss);
    }

    /// A loss of `only` (None: every ability) from `id` as it begins.
    fn w4ty_loss(&self, id: ObjId, by: Option<ObjId>, only: Option<Keywords>, turn: u32, stamp: u32) -> Loss {
        PLAIN.with(|c| c.set(true));
        let before = self.keywords(id).without(not_abilities());
        let o = self.obj(id);
        Loss {
            id,
            zcc: o.zcc,
            turn,
            by,
            stamp,
            only,
            older: (self.turn, self.modifiers(id).count()),
            before,
            granted: o.granted,
            counters: o.keyword_counters,
            next_turn: self.w4ty_next_turn_keywords(id),
            emblems: self.emblems.len(),
        }
    }

    fn w4ty_next_turn_keywords(&self, id: ObjId) -> Keywords {
        let zcc = self.obj(id).zcc;
        self.until_your_next_turn
            .iter()
            .filter(|e| e.0 == id && e.1 == zcc)
            .fold(Keywords::NONE, |k, e| k.with(e.2))
    }

    // ------------------------------------------------------------------ layer 4

    /// `types_of`, with `t` what the rest of the engine makes of it.
    pub(super) fn w4ty_types(&self, id: ObjId, t: Types) -> Types {
        if !self.w4ty.leaving.is_empty() && self.obj(id).zone != Zone::Battlefield {
            if let Some(l) = self.w4ty.leaving.iter().rfind(|l| l.id == id) {
                return l.types; // CR 603.10a: as it last was
            }
        }
        let mut t = t;
        if self.w4ty.forms_on && self.w4ty_form(id).is_some_and(|f| f.reshape.treasure) {
            // The older effects that made it a creature are gone with its other types (CR 613.7).
            let at = self
                .w4ty_effects()
                .filter(|g| one_artifact(g.effect.does))
                .filter(|g| g.attached_to == Some((id, self.obj(id).zcc)))
                .map(|g| g.stamp)
                .max()
                .unwrap_or(0);
            t.creature = self
                .type_changes(id)
                .any(|c| (c.creature || c.creature_form.is_some()) && Game::change_stamp(c) > at)
                || (self.eot_creature(id).is_some() && self.w4ty_eot_stamp(id) > at)
                || (self.obj(id).animated.is_some() && self.w4ty_form_stamp(id) > at)
                || self.bello_animates(id);
        }
        if self.w4ty.gives {
            // Only those that give a card type: one for "non-Archon creatures" asks for the creature
            // types, which may ask for the card types.
            let how = self.w4ty_becomes_where(id, t, |h| h.creature || h.artifact);
            if !t.creature {
                // A god's or an impending creature's own "isn't a creature" is as old as it is: a
                // newer effect makes it one, an older one doesn't (CR 613.7).
                let not_yet = self.def_of(id).types.creature;
                t.creature = how
                    .iter()
                    .any(|(at, how)| how.creature && !(not_yet && self.w4ty_stamp(id) > *at));
            }
            if !t.artifact {
                // Not one that has since become an Elk and nothing else (Oko).
                let elk = |c: &TypeChange, at: u32| c.creature_form.is_some() && Game::change_stamp(c) > at;
                t.artifact = how
                    .iter()
                    .any(|(at, how)| how.artifact && !self.type_changes(id).any(|c| elk(c, *at)));
            }
        }
        t
    }

    /// Whether `id` has the subtype `s`, where this lane decides it. Without `statics`, types from
    /// static abilities are left out (`has_base_subtype`).
    pub(super) fn w4ty_subtype(&self, id: ObjId, s: &str, statics: bool) -> Option<bool> {
        let o = self.obj(id);
        if o.bestowed || o.zone != Zone::Battlefield {
            return None;
        }
        // Dune Chanter's Deserts, unless something newer says what land types it has (CR 305.7).
        if self.w4ty.gives && NONBASIC_LAND_TYPES.contains(&s) {
            let at = self.w4ty_static_subtype(id, s);
            if at.is_some_and(|at| at > self.w4ty_land_types_set(id)) {
                return Some(true);
            }
        }
        if self.w4ty.forms_on {
            if let Some(f) = self.w4ty_form(id) {
                if f.reshape.treasure && !is_creature_type(s) {
                    return Some(s == if f.reshape.clue { "Clue" } else { "Treasure" });
                }
                if let Some(basic) = f.reshape.basic {
                    if let Some(i) = LAND_TYPES.iter().position(|&t| t == s) {
                        return Some(basic[i]);
                    }
                    if NONBASIC_LAND_TYPES.contains(&s) {
                        return Some(false);
                    }
                }
            }
        }
        let continuous = if self.w4ty.gives && is_creature_type(s) {
            self.w4ty_static_subtype(id, s)
        } else {
            None
        };
        if continuous.is_none() && !self.w4ty.statics && !self.type_changes(id).any(|c| c.w4c_type.mine) {
            return None;
        }
        if !is_creature_type(s) {
            // "All creature types" isn't every subtype.
            let extra = MORE_NONCREATURE_SUBTYPES.contains(&s)
                && self
                    .type_changes(id)
                    .any(|c| c.w4c_type.mine && c.all_creature_types);
            return extra
                .then(|| self.def_of(id).subtypes.iter().any(|x| x == s) || o.extra_subtypes.contains(&s));
        }
        // The newest effect that takes its creature types away, and the one it leaves.
        let mut cut: Option<(u32, Option<&str>, bool)> = None;
        let mut take = |at: u32, only: Option<&'static str>, mine: bool| {
            if cut.is_none_or(|c| at >= c.0) {
                cut = Some((at, only, mine));
            }
        };
        for c in self.type_changes(id) {
            let at = Game::change_stamp(c);
            if c.w4c_type.no_creature_types || c.w4c_type.only_creature_type.is_some() {
                take(at, c.w4c_type.only_creature_type, true);
            } else if c.creature_form.is_some() || c.treasure_form {
                take(at, c.creature_form, false);
            }
        }
        for a in self.w4ty_attached(id) {
            let d = self.def_of(a);
            if d.enchanted_creature_type_becomes.is_some() {
                take(self.w4ty_stamp(a), d.enchanted_creature_type_becomes, false);
            } else if let Some(st) = d.statics.iter().find(|st| st.lose_abilities) {
                if st.becomes_land {
                    take(self.w4ty_stamp(a), None, false);
                } else if st.base_pt.is_some() || st.set_colors.is_some() {
                    take(self.w4ty_stamp(a), Some("Citizen"), false); // Witness Protection
                }
            }
        }
        if self.w4ty.statics {
            for g in self.w4ty_effects() {
                if one_artifact(g.effect.does) && g.attached_to == Some((id, o.zcc)) {
                    take(g.stamp, None, true);
                }
                // Curse of Conformity.
                if matches!(g.effect.does, W4cTypeDoes::Become(h) if h.no_creature_types)
                    && self.w4ty_applies(&g, id, self.types_of(id))
                {
                    take(g.stamp, None, true);
                }
            }
        }
        if let Some(at) = continuous.filter(|&at| cut.is_none_or(|c| at > c.0)) {
            debug_assert!(at > 0);
            return Some(true);
        }
        let (after, only, mine) = cut?;
        let gives = |c: &&TypeChange| c.all_creature_types || c.subtypes.contains(&s);
        let ours = continuous.is_some() || self.type_changes(id).any(|c| c.w4c_type.mine && gives(&c));
        if !mine && !ours {
            return None; // someone else's cut, and nothing of this lane's to add to it
        }
        let added = self
            .type_changes(id)
            .filter(gives)
            .any(|c| Game::change_stamp(c) > after)
            || (self.eot_creature(id).is_some_and(|e| e.3 == s) && self.w4ty_eot_stamp(id) > after)
            || (statics && self.w4ty_static_type_after(id, s, after));
        Some(added || only == Some(s))
    }

    /// The stamp of the newest effect that sets the land types of the land `id`, taking its others
    /// away (CR 305.7): Blood Moon, Harbinger of the Seas, Song of the Dryads. 0: none does.
    fn w4ty_land_types_set(&self, id: ObjId) -> u32 {
        let nonbasic = !self.types_of(id).basic;
        let here = Some((id, self.obj(id).zcc));
        let mut newest = 0;
        for &m in self.battlefield.iter().filter(|&&m| m != id) {
            let d = self.def_of(m);
            let moon = nonbasic && d.nonbasic_lands_are_mountains && self.ability_loss(m).is_none();
            if moon || (self.obj(m).attached_to == here && d.statics.iter().any(|s| s.becomes_land)) {
                newest = newest.max(self.w4ty_stamp(m));
            }
        }
        for g in self.w4ty_effects() {
            if nonbasic && g.id != id && matches!(g.effect.does, W4cTypeDoes::BasicLand(_)) {
                newest = newest.max(g.stamp);
            }
        }
        newest
    }

    /// The stamp of the newest of this lane's continuous effects that gives `id` the subtype `s`.
    fn w4ty_static_subtype(&self, id: ObjId, s: &str) -> Option<u32> {
        // Asked without its types first: most creature types are nobody's to give.
        let gives = |g: &Ghost| {
            matches!(g.effect.does, W4cTypeDoes::Become(h) if h.subtypes.contains(&s))
                || self.w4ty_chosen(g) == Some(s)
        };
        if !self.w4ty_effects().any(|g| gives(&g)) {
            return None;
        }
        let t = self.types_of(id);
        self.w4ty_effects()
            .filter(|g| gives(g) && self.w4ty_applies(g, id, t))
            .map(|g| g.stamp)
            .max()
    }

    /// Whether a static ability newer than `after` gives `id` the creature type `s`.
    fn w4ty_static_type_after(&self, id: ObjId, s: &str, after: u32) -> bool {
        let o = self.obj(id);
        !self.w4ty_statics_after(id, Some(s), after).is_empty()
            || self.w4ty_attached(id).any(|a| {
                let d = self.def_of(a);
                (d.lp_b.equipped_subtype == Some(s) || d.attached_all_creature_types)
                    && self.w4ty_stamp(a) > after
            })
            || (self.types_of(id).creature
                && self.permanents(o.controller).any(|x| {
                    self.def_of(x).your_creatures_every_creature_type
                        && !self.lost_abilities(x)
                        && self.w4ty_stamp(x) > after
                }))
    }

    /// `Game::lpv_creature_types`, with `v` its answer.
    pub(super) fn w4ty_creature_types<'a>(&'a self, id: ObjId, mut v: Vec<&'a str>) -> Vec<&'a str> {
        for c in self.type_changes(id).filter(|c| c.w4c_type.mine) {
            v.extend(c.subtypes.iter().copied().chain(c.w4c_type.only_creature_type));
        }
        for (_, how) in self.w4ty_becomes(id, self.types_of(id)) {
            v.extend(how.subtypes);
        }
        if self.w4ty.gives && self.obj(id).zone == Zone::Battlefield {
            let t = self.types_of(id);
            for &x in &self.static_sources {
                let of = &self.def_of(x).mana_ext.w4c_type.statics;
                if of.iter().any(|s| s.does == W4cTypeDoes::ChosenCreatureType)
                    && self.obj(x).controller == self.obj(id).controller
                    && t.creature
                {
                    v.extend(self.obj(x).chosen_type.as_deref());
                }
            }
        }
        v.retain(|s| is_creature_type(s) && self.has_base_subtype(id, s));
        v
    }

    /// The subtypes a permanent enters with, `printed` and this lane's (CR 603.6a, 611.2e).
    pub(super) fn w4ty_entering_subtypes(&self, id: ObjId, mut printed: Vec<String>) -> Vec<String> {
        for s in self.w4ty_creature_types(id, Vec::new()) {
            if !printed.iter().any(|p| p == s) {
                printed.push(s.to_string());
            }
        }
        // Its land types from these too (Dune Chanter).
        if self.w4ty.gives {
            for (_, how) in self.w4ty_becomes(id, self.types_of(id)) {
                for &s in how.subtypes.iter().filter(|&s| NONBASIC_LAND_TYPES.contains(s)) {
                    if !printed.iter().any(|p| p == s) && self.has_base_subtype(id, s) {
                        printed.push(s.to_string());
                    }
                }
            }
        }
        printed
    }

    /// Whether `id` has every creature type, where `every` says it does or did.
    pub(super) fn w4ty_every(&self, id: ObjId, every: bool) -> bool {
        // No creature type has this name, so only "every creature type" answers for it.
        every && self.w4ty_subtype(id, "every creature type", false) != Some(false)
    }

    /// Whether `a` and `b` share a creature type this lane gave one of them.
    pub(super) fn w4ty_share_type(&self, a: ObjId, b: ObjId) -> bool {
        [a, b].into_iter().any(|x| {
            self.w4ty_creature_types(x, Vec::new())
                .iter()
                .any(|s| self.has_subtype(a, s) && self.has_subtype(b, s))
        })
    }

    // ------------------------------------------------------------------ layer 5

    /// `id`'s colors, where this lane decides them.
    pub(super) fn w4ty_colors(&self, id: ObjId) -> Option<[bool; 5]> {
        let o = self.obj(id);
        if o.zone == Zone::Stack {
            return self.rest2_spell_colors(id); // game/w4c_rest2.rs
        }
        let colored =
            |c: &TypeChange| c.w4c_type.mine && (c.colors.is_some() || c.w4c_type.add_colors != [false; 5]);
        let clue = if self.w4ty.forms_on && self.w4ty_form(id).is_some_and(|f| f.reshape.clue) {
            self.w4ty_one_artifact(id)
        } else {
            None
        };
        if clue.is_none() && !self.type_changes(id).any(colored) {
            return None;
        }
        // The newest effect that sets its colors.
        let mut set: Option<(u32, [bool; 5])> = None;
        let mut take = |at: u32, c: [bool; 5]| {
            if set.is_none_or(|s| at >= s.0) {
                set = Some((at, c));
            }
        };
        if let Some((at, _)) = clue {
            take(at, [false; 5]); // "a colorless Clue artifact"
        }
        for c in self.type_changes(id) {
            if let Some(colors) = c.colors {
                take(Game::change_stamp(c), colors);
            }
        }
        for a in self.w4ty_attached(id) {
            let d = self.def_of(a);
            let from_static = d
                .statics
                .iter()
                .find(|s| s.lose_abilities)
                .and_then(|s| s.set_colors);
            if let Some(c) = d.attached_colors_become.or(from_static) {
                take(self.w4ty_stamp(a), c);
            }
        }
        let belled = self.belled(id);
        for &x in &self.battlefield {
            let d = self.def_of(x);
            if d.lp_pa.mycosynth && self.lppa_lattice_on() {
                take(self.w4ty_stamp(x), [false; 5]);
            }
            if belled && d.swamps_are_creatures && !self.lost_abilities(x) {
                take(self.w4ty_stamp(x), [false, false, true, false, false]);
            }
            if d.lp_pb.g5_nonland_all_colors
                && self.obj(x).controller == o.controller
                && self.g5_all_colors(id)
                && !self.lost_abilities(x)
            {
                take(self.w4ty_stamp(x), [true; 5]);
            }
        }
        let d = self.def_of(id);
        let printed = match (o.prototyped, d.mana_ext.prototype) {
            _ if o.eternalized => [false, false, true, false, false],
            (true, Some((_, _, _, c))) => c,
            _ => d.colors,
        };
        let (after, mut colors) = set.unwrap_or((0, printed));
        for c in self.type_changes(id).filter(|c| Game::change_stamp(c) > after) {
            for (has, add) in colors.iter_mut().zip(c.w4c_type.add_colors) {
                *has |= add;
            }
        }
        Some(colors)
    }

    // ------------------------------------------------------------------ layer 6

    /// Whether `id` lost all its abilities to something newer than `after`.
    fn w4ty_lost_after(&self, id: ObjId, after: u32) -> bool {
        let o = self.obj(id);
        self.type_changes(id)
            .any(|c| c.lose_abilities && Game::change_stamp(c) > after)
            || self
                .w4ty
                .losses
                .iter()
                .any(|l| l.id == id && l.only.is_none() && l.stamp > after && self.w4ty_loss_applies(l))
            || self.static_sources.iter().any(|&a| {
                let d = self.def_of(a);
                self.w4ty_stamp(a) > after
                    && ((self.obj(a).attached_to == Some((id, o.zcc))
                        && d.statics.iter().any(|s| s.lose_abilities))
                        || (d.mana_ext.creatures_lose_all_abilities && self.lpc_dressed_down(id)))
            })
            || (self.grpc.on
                && self.grpc.tidebound.iter().any(|&(x, zcc, by, _)| {
                    x == id && zcc == o.zcc && self.w4ty_stamp(by) > after && self.grpc11_tidebound(id)
                }))
    }

    /// `keywords`, where this lane decides it.
    pub(super) fn w4ty_keywords(&self, id: ObjId) -> Option<Keywords> {
        if PLAIN.with(|c| c.replace(false)) {
            return None;
        }
        let losses = || {
            self.w4ty
                .losses
                .iter()
                .filter(move |l| l.id == id && self.w4ty_loss_applies(l))
        };
        let gives = |c: &&TypeChange| c.w4c_type.keywords != Keywords::NONE;
        if losses().next().is_none() && !self.type_changes(id).any(|c| gives(&c)) {
            return None;
        }
        PLAIN.with(|c| c.set(true));
        let mut k = self.keywords(id);
        for l in losses() {
            let newer = self.w4ty_keywords_since(id, l);
            let old = self
                .statics_on(id)
                .fold(l.before.with(self.def_of(id).keywords), |k, s| {
                    k.with(s.keywords.without(not_abilities()))
                });
            let gone = old.without(newer);
            k = k.without(match l.only {
                Some(only) => only.without(only.without(gone)),
                None => gone,
            });
        }
        for c in self.type_changes(id).filter(gives) {
            let at = Game::change_stamp(c);
            if !self.w4ty_lost_after(id, at) {
                let taken = losses().filter(|l| l.stamp > at).filter_map(|l| l.only);
                k = k.with(taken.fold(c.w4c_type.keywords, |k, only| k.without(only)));
            }
        }
        Some(k)
    }

    /// The keywords `id` was given after `l`.
    fn w4ty_keywords_since(&self, id: ObjId, l: &Loss) -> Keywords {
        let o = self.obj(id);
        let mut k = o
            .granted
            .without(l.granted)
            .with(o.keyword_counters.without(l.counters))
            .with(self.w4ty_next_turn_keywords(id).without(l.next_turn));
        // A resolved loss of every ability has left the older ones none (`w4ty_lose`), but for "can't
        // block" and the like. One of some keywords only hasn't.
        let older = if (l.by.is_some() || l.only.is_some()) && l.older.0 == self.turn {
            l.older.1
        } else {
            0
        };
        k = self.modifiers(id).skip(older).fold(k, |k, m| k.with(m.keywords));
        if let Some(e) = self.eot_creature(id) {
            if self.w4ty_eot_stamp(id) > l.stamp {
                k = k.with(e.4);
            }
        }
        for &(p, kind, _) in self.emblems.get(l.emblems..).unwrap_or(&[]) {
            if p == o.controller && self.types_of(id).creature {
                k = k.with(match kind {
                    EmblemKind::ElspethAnthem => Keywords::FLYING,
                    EmblemKind::GarrukAnthem => Keywords::TRAMPLE,
                    EmblemKind::VivienAnthem => Keywords::VIGILANCE
                        .with(Keywords::TRAMPLE)
                        .with(Keywords::INDESTRUCTIBLE),
                    _ => Keywords::NONE,
                });
            }
        }
        self.w4ty_statics_after(id, None, l.stamp)
            .iter()
            .fold(k, |k, s| k.with(s.keywords))
    }

    /// CR 603.10a: `id`, no longer on the battlefield, had lost its abilities there.
    pub(super) fn w4ty_left_lost(&self, id: ObjId) -> bool {
        !self.w4ty.leaving.is_empty()
            && self.obj(id).zone != Zone::Battlefield
            && self
                .w4ty
                .leaving
                .iter()
                .rfind(|l| l.id == id)
                .is_some_and(|l| l.lost_abilities)
    }

    /// `id` is leaving the battlefield: keeps what it is there, if this lane changed it.
    pub(super) fn w4ty_leaves(&mut self, id: ObjId) {
        if self.w4ty.statics || self.type_changes(id).any(|c| c.w4c_type.mine) {
            let stripped = |f: &Form| f.reshape.treasure || f.reshape.basic.is_some();
            let lost_abilities = self.type_changes(id).any(|c| c.w4c_type.mine && c.lose_abilities)
                || (self.w4ty.forms_on && self.w4ty_form(id).is_some_and(stripped));
            let o = self.obj(id);
            let (controller, attached_to, stamp) = (o.controller, o.attached_to, self.w4ty_stamp(id));
            let enchanted_player = o.enchanted_player;
            let statics = self.def_of(id).mana_ext.w4c_type.statics.clone();
            self.w4ty.ghosts.extend(statics.into_iter().map(|effect| Ghost {
                id,
                controller,
                attached_to,
                enchanted_player,
                stamp,
                effect,
            }));
            let types = self.types_of(id);
            let changed = self.type_changes(id).any(|c| c.w4c_type.mine)
                || (self.w4ty.forms_on && self.w4ty_form(id).is_some())
                || !self.w4ty_becomes(id, types).is_empty();
            if changed {
                self.w4ty.leaving.push(Leaving {
                    id,
                    types,
                    lost_abilities,
                });
            }
        }
    }

    /// `id` has left, and what its leaving triggers has triggered.
    pub(super) fn w4ty_left(&mut self, id: ObjId) {
        if let Some(i) = self.w4ty.leaving.iter().rposition(|l| l.id == id) {
            self.w4ty.leaving.remove(i);
        }
    }

    // ------------------------------------------------------------------ layer 7b

    /// `id`'s base power and toughness, where this lane's is the newest (CR 613.4b, 613.7).
    pub(super) fn w4ty_base(&self, id: ObjId) -> Option<(i32, i32)> {
        let mut mine: Option<(u32, (i32, i32))> = None;
        for c in self.type_changes(id) {
            let Some(pt) = c.w4c_type.base_pt else { continue };
            let at = Game::change_stamp(c);
            if mine.is_some_and(|m| m.0 > at) {
                continue;
            }
            let pt = match pt {
                W4cPt::Fixed(p, t) => (p, t),
                W4cPt::LandsYouControl => {
                    if self.w4ty_lost_after(id, at) {
                        continue; // the ability that says so is gone
                    }
                    let p = self.obj(id).controller;
                    let n = self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32;
                    (n, n)
                }
                W4cPt::Source | W4cPt::GreatestCommanderManaValue | W4cPt::ManaValue => continue, // never kept
            };
            mine = Some((at, pt));
        }
        if self.w4ty.gives {
            for (at, how) in self.w4ty_becomes(id, self.types_of(id)) {
                let pt = match how.base_pt {
                    Some(W4cPt::Fixed(p, t)) => (p, t),
                    Some(W4cPt::ManaValue) => {
                        let n = self.w4ty_mana_value(id) as i32;
                        (n, n)
                    }
                    _ => continue,
                };
                if mine.is_none_or(|m| at >= m.0) {
                    mine = Some((at, pt));
                }
            }
        }
        let (at, (p, t)) = mine?;
        if self.w4ty_others_base_after(id, at) {
            return None;
        }
        // Toughness alone: Tree of Perdition's exchange, Maha.
        let o = self.obj(id);
        let mut toughness = (at, t);
        for (i, e) in self.lpn.toughness.iter().enumerate() {
            let when = self.w4ty.trees.get(i).copied().unwrap_or(u32::MAX);
            if e.0 == id && e.1 == o.zcc && when >= toughness.0 {
                toughness = (when, e.2);
            }
        }
        for x in self.opponents_permanents(o.controller) {
            if self.def_of(x).opponents_creatures_base_toughness_one
                && self.w4ty_stamp(x) >= toughness.0
                && !self.lost_abilities(x)
            {
                toughness = (self.w4ty_stamp(x), 1);
            }
        }
        Some((p, toughness.1))
    }

    /// Whether something of the engine's sets `id`'s base power and toughness, newer than `after`.
    fn w4ty_others_base_after(&self, id: ObjId, after: u32) -> bool {
        if self
            .type_changes(id)
            .any(|c| c.base_pt.is_some() && Game::change_stamp(c) > after)
        {
            return true;
        }
        // Crewing makes a Vehicle a creature and sets nothing (CR 702.122a).
        if self.eot_creature(id).is_some_and(|e| e.3 != "Vehicle") && self.w4ty_eot_stamp(id) > after {
            return true;
        }
        // A stage it reached, or a form it took for good.
        let o = self.obj(id);
        let staged = o.animated.is_some()
            || self.def_of(id).stages[..o.stage as usize]
                .iter()
                .any(|s| s.base_pt.is_some());
        if staged && self.w4ty_form_stamp(id) > after {
            return true;
        }
        if self
            .w4ty_attached(id)
            .any(|a| self.w4ty_stamp(a) > after && self.def_of(a).statics.iter().any(|s| s.base_pt.is_some()))
        {
            return true;
        }
        // Its own "has base power and toughness", or a level (CR 711.2), as old as it is.
        let d = self.def_of(id);
        let own = d
            .statics
            .iter()
            .filter(|s| s.scope == Scope::This && !s.lose_abilities && s.base_pt.is_some())
            .any(|s| !s.your_turn_only || self.active == o.controller)
            || d.mana_ext
                .level_pt
                .iter()
                .any(|e| e.0 > 0 && o.kind_counters >= e.0 as i32);
        if own && self.w4ty_stamp(id) > after && !self.lost_abilities(id) {
            return true;
        }
        if self.bello_for(id).is_some_and(|b| self.w4ty_stamp(b) > after) {
            return true;
        }
        let you = self.obj(id).controller;
        self.battlefield.iter().any(|&x| {
            let d = self.def_of(x);
            let yours = self.obj(x).controller == you;
            let sets = (d.lp_pd.other_creatures_base_one_one && x != id)
                || (d.gr_pc.your_creatures_base_six && yours)
                || (d.lp_pb.g13_gallery && yours && self.door_applies(x, 1))
                || (d.swamps_are_creatures && self.belled(id));
            sets && self.w4ty_stamp(x) > after && !self.lost_abilities(x)
        })
    }

    /// What `power` and `toughness` count for `id`'s `*` (CR 613.4a), to take off where this lane
    /// sets its base power and toughness (CR 613.4b).
    pub(super) fn w4ty_star(&self, id: ObjId) -> (i32, i32) {
        let d = self.def_of(id);
        let itself = COUNT_THEMSELVES.contains(&d.name.as_str());
        if !(itself || STARS.contains(&d.name.as_str())) || self.w4ty_base(id).is_none() {
            return (0, 0);
        }
        if itself {
            // The others are a bonus on top (CR 613.4c); it isn't.
            let counted = self.statics_on(id).any(|s| {
                let kind = match s.scale {
                    Some(Scale::PerYouControlSubtype(kind)) => Some(kind),
                    _ => None,
                };
                s.scope == Scope::This && kind.is_some_and(|k| self.has_base_subtype(id, k))
            });
            // As much for itself as for each other one (Boneclub Berserker: 2).
            let each = |s: &&Static| {
                s.scope == Scope::This && matches!(s.scale, Some(Scale::PerYouControlSubtype(_)))
            };
            let each = d.statics.iter().find(each).map_or(0, |s| s.power);
            return (if counted { each } else { 0 }, 0);
        }
        let p = self.obj(id).controller;
        let mut both = 0;
        if self.grpd.on {
            both += self.grpd12_pt_bonus(id); // Barrowgoyf
        }
        if d.pt_opponents_graveyards {
            both += self
                .opponents(p)
                .map(|q| self.players[q].graveyard.len() as i32)
                .sum::<i32>();
        }
        if d.pt_lands {
            both += self.permanents(p).filter(|&x| self.types_of(x).land).count() as i32;
        }
        if d.pt_hand_size {
            both += self.players[p].hand.len() as i32;
        }
        if d.pt_half_highest_opponent_life {
            let life = self.opponents(p).map(|q| self.players[q].life).max();
            both += (life.unwrap_or(0).max(0) + 1) / 2;
        }
        if d.lp_q.pt_controller_life {
            both += self.players[p].life;
        }
        if d.pt_per_graveyard_creature {
            both += self.players[p]
                .graveyard
                .iter()
                .filter(|&&c| self.types_of(c).creature)
                .count() as i32;
        }
        let (mut power, mut toughness) = (both + self.lpv_power_bonus(id), both);
        for s in self.statics_on(id) {
            if s.scope == Scope::This && s.scale.is_some() {
                power += s.power;
                toughness += s.toughness;
            }
        }
        (power, toughness)
    }
}
