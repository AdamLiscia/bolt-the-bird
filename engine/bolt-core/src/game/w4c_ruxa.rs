//! Push 4 lane "ruxa": which cards and creatures have no abilities (Ruxa, Patient Professor).
//!
//! **A card's own abilities:** [`CardDef::w4c_ruxa_no_abilities`]. It has two halves, and a card
//! needs both:
//! - `ManaExt::w4c_ruxa_rules_text`: bolt-cards sets it from the card's text, so an ability the
//!   engine keeps nowhere (devoid, partner) counts too. Reminder text isn't rules text (CR 207.2a).
//! - The definition is a bare one: with the characteristics that aren't abilities taken out (name,
//!   cost, types, colors, power, toughness), nothing is left. That's what tells for tokens, which have
//!   no text of their own here, and for a mana ability from a basic land type (Dryad Arbor, CR 305.6).
//!
//! The other half of a card isn't its ability: an Adventure or Omen spell and a back face are other
//! characteristics (CR 715.4, 712.8a), so they don't count for the creature on the front.
//!
//! **Abilities it has from elsewhere:** [`Game::w4c_ruxa_has_no_abilities`] asks, after its own:
//! - `Game::keywords`, for every keyword the engine keeps as a bit, printed or given. Two bits are
//!   also set by effects that give no ability ("can't be blocked this turn", "can't block this
//!   turn"), so those two count only when printed. A suspected creature has menace (CR 701.60c).
//! - [`GRANTS`]: every permanent whose text says that creatures *have* an ability that isn't such a
//!   bit: "Enchanted creature has ward {2}", "Creatures you control have '{T}: Add {G}.'". The
//!   engine carries those out in many different places, some of them the same as for abilities of
//!   the Aura itself, so the table goes by the card's name.
//! - `Game::w4c_ruxa_gained`: abilities creatures *gain* from something that resolved, in the lists
//!   where the engine keeps them.
//!
//! A new card "[creatures] have [ability]" needs a row in [`GRANTS`]; the test
//! `every_card_that_gives_creatures_abilities_is_known` names the ones that are missing. A new list
//! of gained abilities needs a line in `w4c_ruxa_gained`.
//!
//! Limits:
//! - An ability given by another permanent or until end of turn counts even if the creature lost all
//!   its abilities later: the engine doesn't keep that order, and carries the given ability out.
//! - An ability that depends on power ("as long as its power is 4 or greater, it has trample") is
//!   asked with the power before Ruxa's bonus while that bonus is worked out, so a 3/3 could end up
//!   with both. (No card in the pool says it of creatures without abilities.)
//!
//! In a filter: `W3cECards::CreatureWithoutAbilities` ("creature card with no abilities").

use super::*;

impl CardDef {
    /// Whether this card has no abilities of its own, printed or from a basic land type.
    pub fn w4c_ruxa_no_abilities(&self) -> bool {
        // Quick answers for nearly every card.
        if self.mana_ext.w4c_ruxa_rules_text
            || !self.triggers.is_empty()
            || !self.activated.is_empty()
            || !self.statics.is_empty()
            || self.keywords != Keywords::NONE
            || self.mana.is_some()
        {
            return false;
        }
        self.w4c_ruxa_bare()
    }

    /// Whether nothing is left of this definition once everything that isn't an ability is out. A
    /// field added to `CardDef` later counts as an ability unless it's named here.
    #[inline(never)]
    fn w4c_ruxa_bare(&self) -> bool {
        let mut d = Box::new(self.clone());
        d.name = String::new();
        d.cost = ManaCost::default();
        d.types = Types::default();
        d.subtypes = Vec::new();
        (d.power, d.toughness) = (0, 0);
        d.colors = [false; 5];
        d.color_identity = [false; 5];
        d.token = false;
        d.phyrexian = [0; 5]; // pips of the mana cost
        d.mana_ext.phyrexian_hybrid = [0; 10];
        d.lp_pa.kindred = false; // a card type
        if !d.prepare.card {
            (d.omen, d.adventure) = (None, false);
        }
        (d.back, d.modal_back) = (None, false);
        *d == CardDef::default()
    }
}

/// Whose creatures a card of [`GRANTS`] gives an ability, seen from that permanent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Whose {
    /// The one it's attached to.
    Attached,
    /// Both creatures of a soulbond pair it's in.
    Paired,
    /// Permanents its controller controls.
    Yours,
    YourOthers,
    /// Permanents its controller owns.
    OwnedByYou,
    Everyones,
    EveryonesOthers,
    /// Creature cards in its controller's graveyard.
    YourGraveyard,
}

/// Which of those.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Any,
    Subtypes(&'static [&'static str]),
    Artifacts,
    NonlegendaryArtifacts,
    Enchantments,
    Legendary,
    Commanders,
    Tokens,
    Nontokens,
    WarriorTokens,
    WithCounter,
    Flying,
    BlueOrBlack,
}

/// Since when, or as long as what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum While {
    Always,
    YourTurn,
    YourEndStep,
    ClassLevel(u8),
    /// Level counters.
    KindCounters(i32),
    /// Lieutenant.
    YouControlYourCommander,
}

/// "[Creatures] have [an ability that isn't a `Keywords` bit]", by the name of the card (or face, or
/// token) that says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cRuxaGrant {
    pub card: &'static str,
    pub whose: Whose,
    pub which: Which,
    pub when: While,
}

const fn on_attached(card: &'static str) -> W4cRuxaGrant {
    W4cRuxaGrant {
        card,
        whose: Whose::Attached,
        which: Which::Any,
        when: While::Always,
    }
}

/// Every card in the pool that gives creatures such an ability while it's on the battlefield.
#[rustfmt::skip]
pub const GRANTS: &[W4cRuxaGrant] = &[
    // "Enchanted creature has ...", "Equipped creature has ...".
    on_attached("Bear Umbra"),
    on_attached("Benevolent Blessing"),
    on_attached("Black Mage's Rod"),
    on_attached("Blade of Selves"),
    on_attached("Chains of Custody"),
    on_attached("Cho-Manno's Blessing"),
    on_attached("Commander's Plate"),
    on_attached("Corrupted Conscience"),
    on_attached("Dragonfire Blade"),
    on_attached("Dwarven Mattock"),
    on_attached("Eldrazi Conscription"),
    on_attached("Falcon's Wing Harness"),
    on_attached("Fishing Pole"),
    on_attached("Flickering Ward"),
    on_attached("Gauntlets of Light"),
    on_attached("Grafted Exoskeleton"),
    on_attached("Hardlight Containment"),
    on_attached("Heliod's Punishment"),
    on_attached("Kaldra Compleat"),
    on_attached("Katilda's Rising Dawn"),
    on_attached("Lavaspur Boots"),
    on_attached("Light of Promise"),
    on_attached("Mask of Law and Grace"),
    on_attached("Medic's Kitesail"),
    on_attached("Necrogen Communion"),
    on_attached("Octopus Umbra"),
    on_attached("Paladin's Arms"),
    on_attached("Paradise Mantle"),
    on_attached("Phyresis"),
    on_attached("Presence of Gond"),
    on_attached("Prosthetic Injector"),
    on_attached("Red Mage's Rapier"),
    on_attached("Ringing Strike Mastery"),
    on_attached("Royal Role"),
    on_attached("Sage's Nouliths"),
    on_attached("Security Bypass"),
    on_attached("Sheltered by Ghosts"),
    on_attached("Shield of Duty and Reason"),
    on_attached("Spirit Mantle"),
    on_attached("Sunbond"),
    on_attached("Super Strength"),
    on_attached("Sword of Feast and Famine"),
    on_attached("Sword of Fire and Ice"),
    on_attached("Sword of Forge and Frontier"),
    on_attached("Sword of Hearth and Home"),
    on_attached("Sword of Light and Shadow"),
    on_attached("Sword of Truth and Justice"),
    on_attached("Sword of Wealth and Power"),
    on_attached("The Masamune"),
    on_attached("The Reaver Cleaver"),
    on_attached("Thief's Knife"),
    on_attached("Thornbite Staff"),
    on_attached("Trailblazer's Boots"),
    on_attached("Trusty Boomerang"),
    on_attached("Umbral Mantle"),
    on_attached("Unquestioned Authority"),
    on_attached("Vibranium Strike Gauntlets"),
    on_attached("Viridian Longbow"),
    on_attached("Ward of Lights"),
    on_attached("Web-Shooters"),
    on_attached("Well Rested"),
    on_attached("White Mage's Staff"),
    on_attached("Winged Boots"),
    on_attached("Wizard's Staff"),
    // The rest: a pair, "creatures you control have ...", graveyards.
    W4cRuxaGrant { card: "Deadeye Navigator", whose: Whose::Paired, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Mirage Phalanx", whose: Whose::Paired, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Tandem Lookout", whose: Whose::Paired, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Breathkeeper Seraph", whose: Whose::Paired, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Helm of the Ghastlord", whose: Whose::Attached, which: Which::BlueOrBlack, when: While::Always },
    W4cRuxaGrant { card: "Akroma's Memorial", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Citanul Hierophants", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Cryptolith Rite", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Danny Pink", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Elven Chorus", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Enduring Vitality", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Kira, Great Glass-Spinner", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Phenax, God of Deception", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Serra's Emissary", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Sorcerer Class", whose: Whose::Yours, which: Which::Any, when: While::ClassLevel(2) },
    W4cRuxaGrant { card: "Rishkar, Peema Renegade", whose: Whose::Yours, which: Which::WithCounter, when: While::Always },
    W4cRuxaGrant { card: "Jubilant Skybonder", whose: Whose::Yours, which: Which::Flying, when: While::Always },
    W4cRuxaGrant { card: "Rhythm of the Wild", whose: Whose::Yours, which: Which::Nontokens, when: While::Always },
    W4cRuxaGrant { card: "Elder Arthur Maxson", whose: Whose::Yours, which: Which::Tokens, when: While::Always },
    W4cRuxaGrant { card: "Jaheira, Friend of the Forest", whose: Whose::Yours, which: Which::Tokens, when: While::Always },
    W4cRuxaGrant { card: "Springleaf Parade", whose: Whose::Yours, which: Which::Tokens, when: While::Always },
    W4cRuxaGrant { card: "Zurgo, Thunder's Decree", whose: Whose::Yours, which: Which::WarriorTokens, when: While::YourEndStep },
    W4cRuxaGrant { card: "Antagonist Incorporator", whose: Whose::Yours, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Elder Owyn Lyons", whose: Whose::Yours, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Hive Mind Coprocessor", whose: Whose::Yours, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Gourmand's Talent", whose: Whose::Yours, which: Which::Artifacts, when: While::YourTurn },
    W4cRuxaGrant { card: "Cybermen Squadron", whose: Whose::Yours, which: Which::NonlegendaryArtifacts, when: While::Always },
    W4cRuxaGrant { card: "Codsworth, Handy Helper", whose: Whose::Yours, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Brightcap Badger // Fungus Frolic", whose: Whose::Yours, which: Which::Subtypes(&["Fungus", "Saproling"]), when: While::Always },
    W4cRuxaGrant { card: "The Odd Acorn Gang", whose: Whose::Yours, which: Which::Subtypes(&["Squirrel"]), when: While::Always },
    W4cRuxaGrant { card: "Great Divide Guide", whose: Whose::Yours, which: Which::Subtypes(&["Ally"]), when: While::Always },
    W4cRuxaGrant { card: "Titan of Eternal Fire", whose: Whose::Yours, which: Which::Subtypes(&["Human"]), when: While::Always },
    W4cRuxaGrant { card: "Manaweft Sliver", whose: Whose::Yours, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Hollowhead Sliver", whose: Whose::Yours, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Spiteful Sliver", whose: Whose::Yours, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Capricious Sliver", whose: Whose::Yours, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Joraga Treespeaker", whose: Whose::Yours, which: Which::Subtypes(&["Elf"]), when: While::KindCounters(5) },
    W4cRuxaGrant { card: "Giant Ankheg", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Hexing Squelcher", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Marchesa, the Black Rose", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Star Whale", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Storvald, Frost Giant Jarl", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Tam, Mindful First-Year", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Bronze Guardian", whose: Whose::YourOthers, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Colonel Autumn", whose: Whose::YourOthers, which: Which::Legendary, when: While::Always },
    W4cRuxaGrant { card: "Karumonix, the Rat King", whose: Whose::YourOthers, which: Which::Subtypes(&["Rat"]), when: While::Always },
    W4cRuxaGrant { card: "Rith, Liberated Primeval", whose: Whose::YourOthers, which: Which::Subtypes(&["Dragon"]), when: While::Always },
    W4cRuxaGrant { card: "Sokka, Tenacious Tactician", whose: Whose::YourOthers, which: Which::Subtypes(&["Ally"]), when: While::Always },
    W4cRuxaGrant { card: "Spider-Punk", whose: Whose::YourOthers, which: Which::Subtypes(&["Spider"]), when: While::Always },
    W4cRuxaGrant { card: "Svyelun of Sea and Sky", whose: Whose::YourOthers, which: Which::Subtypes(&["Merfolk"]), when: While::Always },
    W4cRuxaGrant { card: "Agent of the Iron Throne", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Dungeon Delver", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Far Traveler", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Master Chef", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Passionate Archaeologist", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Gemhide Sliver", whose: Whose::Everyones, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Kataki, War's Wage", whose: Whose::Everyones, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Grothama, All-Devouring", whose: Whose::EveryonesOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Ygra, Eater of All", whose: Whose::EveryonesOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Young Deathclaws", whose: Whose::YourGraveyard, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Underworld Breach", whose: Whose::YourGraveyard, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Six", whose: Whose::YourGraveyard, which: Which::Any, when: While::YourTurn },
    W4cRuxaGrant { card: "Solemn Doomguide", whose: Whose::YourGraveyard, which: Which::Subtypes(&["Cleric", "Rogue", "Warrior", "Wizard"]), when: While::Always },
    W4cRuxaGrant { card: "Graywater's Fixer", whose: Whose::YourGraveyard, which: Which::Subtypes(&["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"]), when: While::Always },
    W4cRuxaGrant { card: "Sliver Gravemother", whose: Whose::YourGraveyard, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Wire Surgeons", whose: Whose::YourGraveyard, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "The Master of Keys", whose: Whose::YourGraveyard, which: Which::Enchantments, when: While::Always },
    // Cards of the other push 4 lanes, not scripted in this one.
    on_attached("Astrologian's Planisphere"),
    on_attached("Biorganic Carapace"),
    on_attached("Careful Cultivation"),
    on_attached("Combat Research"),
    on_attached("Dancer's Chakrams"),
    on_attached("Fallen Ideal"),
    on_attached("Psychic Paper"),
    on_attached("Snake Umbra"),
    W4cRuxaGrant { card: "Behind the Scenes", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Legion Loyalty", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Massacre Girl, Known Killer", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Wondrous Crucible", whose: Whose::Yours, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Cathedral Acolyte", whose: Whose::Yours, which: Which::WithCounter, when: While::Always },
    W4cRuxaGrant { card: "Uncivil Unrest", whose: Whose::Yours, which: Which::Nontokens, when: While::Always },
    W4cRuxaGrant { card: "Flowering of the White Tree", whose: Whose::Yours, which: Which::Legendary, when: While::Always },
    W4cRuxaGrant { card: "Locutus of Borg", whose: Whose::Yours, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Ragost, Deft Gastronaut", whose: Whose::Yours, which: Which::Artifacts, when: While::Always },
    W4cRuxaGrant { card: "Merchant of Truth", whose: Whose::Yours, which: Which::Subtypes(&["Clue"]), when: While::Always },
    W4cRuxaGrant { card: "Radagast, Wizard of Wilds", whose: Whose::Yours, which: Which::Subtypes(&["Beast", "Bird"]), when: While::Always },
    W4cRuxaGrant { card: "Saruman, the White Hand", whose: Whose::Yours, which: Which::Subtypes(&["Goblin", "Orc"]), when: While::Always },
    W4cRuxaGrant { card: "A Realm Reborn", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Adriana, Captain of the Guard", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Pontiff of Blight", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Titania, Proud Pummeler", whose: Whose::YourOthers, which: Which::Any, when: While::Always },
    W4cRuxaGrant { card: "Skyhunter Strike Force", whose: Whose::YourOthers, which: Which::Any, when: While::YouControlYourCommander },
    W4cRuxaGrant { card: "Cayth, Famed Mechanist", whose: Whose::YourOthers, which: Which::Nontokens, when: While::Always },
    W4cRuxaGrant { card: "Feline Sovereign", whose: Whose::YourOthers, which: Which::Subtypes(&["Cat"]), when: While::Always },
    W4cRuxaGrant { card: "Herald of Hoofbeats", whose: Whose::YourOthers, which: Which::Subtypes(&["Knight"]), when: While::Always },
    W4cRuxaGrant { card: "Folk Hero", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Haunted One", whose: Whose::OwnedByYou, which: Which::Commanders, when: While::Always },
    W4cRuxaGrant { card: "Crypt Sliver", whose: Whose::Everyones, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Hibernation Sliver", whose: Whose::Everyones, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Necrotic Sliver", whose: Whose::Everyones, which: Which::Subtypes(&["Sliver"]), when: While::Always },
    W4cRuxaGrant { card: "Goblin King", whose: Whose::EveryonesOthers, which: Which::Subtypes(&["Goblin"]), when: While::Always },
    W4cRuxaGrant { card: "Zombie Master", whose: Whose::EveryonesOthers, which: Which::Subtypes(&["Zombie"]), when: While::Always },
];

fn grants_of(name: &str) -> impl Iterator<Item = &'static W4cRuxaGrant> + '_ {
    GRANTS.iter().filter(move |g| g.card == name)
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cRuxaState {
    /// Some object has been a card with `ManaExt::w4c_ruxa_professor`. Nothing below is kept before.
    pub on: bool,
    /// The definitions objects have had (sorted), and of those the ones without abilities (front
    /// faces) and the ones with a row in [`GRANTS`] (either face).
    seen: Vec<usize>,
    plain: Vec<usize>,
    granters: Vec<usize>,
    /// Permanents that kept an ability they gained as spells, or that the way they were cast gave
    /// them: (the permanent, its zone-change count on the battlefield).
    marks: Vec<(ObjId, u32)>,
}

thread_local! {
    /// Whether Ruxa's bonus is being worked out on this thread: a power asked for on the way is the
    /// one before the bonus (an ability can depend on power, and the bonus on that ability).
    static IN_BONUS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Left (on unwind too) when dropped.
struct InBonus;

impl InBonus {
    fn enter() -> Option<InBonus> {
        IN_BONUS.with(|b| if b.replace(true) { None } else { Some(InBonus) })
    }
}

impl Drop for InBonus {
    fn drop(&mut self) {
        IN_BONUS.with(|b| b.set(false));
    }
}

impl Game {
    /// Sets the gate for a Ruxa, and sorts the definitions once there is one (`note_def_gates`).
    pub(super) fn w4c_ruxa_note_def(&mut self, def: usize) {
        if !self.w4c_ruxa.on {
            let d = &self.defs[def];
            if !d.mana_ext.w4c_ruxa_professor {
                return;
            }
            self.w4c_ruxa.on = true;
            for i in 0..self.objects.len() {
                let o = &self.objects[i];
                let (now, printed) = (o.def, o.printed_def);
                self.w4c_ruxa_sort(now);
                if let Some(d) = printed {
                    self.w4c_ruxa_sort(d);
                }
            }
        }
        self.w4c_ruxa_sort(def);
    }

    fn w4c_ruxa_sort(&mut self, def: usize) {
        let Err(at) = self.w4c_ruxa.seen.binary_search(&def) else {
            return;
        };
        self.w4c_ruxa.seen.insert(at, def);
        let d = &self.defs[def];
        let plain = d.w4c_ruxa_no_abilities();
        let gives = |d: &CardDef| grants_of(&d.name).next().is_some();
        let grants = gives(d) || d.back.as_ref().is_some_and(|b| gives(b));
        let into = |v: &mut Vec<usize>| {
            if let Err(at) = v.binary_search(&def) {
                v.insert(at, def);
            }
        };
        if plain {
            into(&mut self.w4c_ruxa.plain);
        }
        if grants {
            into(&mut self.w4c_ruxa.granters);
        }
    }

    /// Whether the card or permanent `id` has no abilities now, its own or from anything else. Zones
    /// it's asked for: the battlefield and graveyards.
    pub fn w4c_ruxa_has_no_abilities(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let lost = self.lost_abilities(id);
        if !lost && (!self.w4c_ruxa_own_none(id) || self.w4c_ruxa_copy_has(id)) {
            return false;
        }
        if o.zone == Zone::Battlefield {
            // A basic land type's mana ability (CR 305.6), its own type or one it's given.
            const LAND_TYPES: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
            let land = self.types_of(id).land && LAND_TYPES.iter().any(|t| self.has_subtype(id, t));
            if self.blood_mooned(id)
                || self.toxic_land(id)
                || (land && !lost)
                || self.forest_granted(o.controller, id)
            {
                return false;
            }
            // Printed ones are its own; given, they're no abilities ("can't be blocked this turn").
            let effects = Keywords::UNBLOCKABLE.with(Keywords::CANT_BLOCK);
            if self.keywords(id).without(effects) != Keywords::NONE {
                return false;
            }
        }
        !self.w4c_ruxa_granted(id) && !self.w4c_ruxa_gained(id)
    }

    /// Whether its own card has no abilities.
    fn w4c_ruxa_own_none(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if self.w4c_ruxa.on && !o.face_down && !o.transformed && o.w3cc.form == 0 {
            return self.w4c_ruxa.plain.binary_search(&o.def).is_ok();
        }
        self.def_of(id).w4c_ruxa_no_abilities()
    }

    /// Whether a permanent gives `id` one of the abilities in [`GRANTS`].
    fn w4c_ruxa_granted(&self, id: ObjId) -> bool {
        self.battlefield.iter().any(|&a| {
            let o = self.obj(a);
            if self.w4c_ruxa.on && o.w3cc.form == 0 && self.w4c_ruxa.granters.binary_search(&o.def).is_err() {
                return false;
            }
            if o.face_down {
                return false;
            }
            let mut rows = grants_of(&self.def_of(a).name).peekable();
            rows.peek().is_some() && !self.lost_abilities(a) && rows.any(|g| self.w4c_ruxa_gives(a, g, id))
        })
    }

    /// Whether the permanent `a` with the row `g` gives `id` its ability now.
    fn w4c_ruxa_gives(&self, a: ObjId, g: &W4cRuxaGrant, id: ObjId) -> bool {
        let (o, x) = (self.obj(a), self.obj(id));
        let p = o.controller;
        let in_play = x.zone == Zone::Battlefield;
        let whose = match g.whose {
            Whose::Attached => in_play && o.attached_to == Some((id, x.zcc)),
            Whose::Paired => {
                let pair = self.paired_partner(a);
                in_play && pair.is_some_and(|b| a == id || b == id) && !o.lost_soulbond && !x.lost_soulbond
            }
            Whose::Yours => in_play && x.controller == p,
            Whose::YourOthers => in_play && x.controller == p && a != id,
            Whose::OwnedByYou => in_play && x.owner == p,
            Whose::Everyones => in_play,
            Whose::EveryonesOthers => in_play && a != id,
            Whose::YourGraveyard => x.zone == Zone::Graveyard && x.owner == p,
        };
        if !whose {
            return false;
        }
        let when = match g.when {
            While::Always => true,
            While::YourTurn => self.active == p,
            While::YourEndStep => self.active == p && self.step == Step::End,
            While::ClassLevel(n) => self.class_level(a) >= n,
            While::KindCounters(n) => o.kind_counters >= n,
            While::YouControlYourCommander => self.lpj_controls_commander(p),
        };
        if !when {
            return false;
        }
        match g.which {
            Which::Any => true,
            Which::Subtypes(subs) => subs.iter().any(|s| self.has_subtype(id, s)),
            Which::Artifacts => self.types_of(id).artifact,
            Which::NonlegendaryArtifacts => self.types_of(id).artifact && !self.types_of(id).legendary,
            Which::Enchantments => self.types_of(id).enchantment,
            Which::Legendary => self.types_of(id).legendary,
            Which::Commanders => self.is_commander(id),
            Which::Tokens => self.is_token(id),
            Which::Nontokens => !self.is_token(id),
            Which::WarriorTokens => self.is_token(id) && self.has_subtype(id, "Warrior"),
            Which::WithCounter => self.has_counter(id),
            Which::Flying => self.keywords(id).has(Keywords::FLYING),
            Which::BlueOrBlack => self.colors_of(id)[1] || self.colors_of(id)[2],
        }
    }

    /// Whether `id` has gained an ability that isn't a `Keywords` bit from something that resolved, in
    /// each list where the engine keeps such abilities.
    fn w4c_ruxa_gained(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        let (zcc, turn) = (o.zcc, self.turn);
        let this_turn = |c: ObjId, z: u32, t: u32| c == id && z == zcc && t == turn;
        if o.zone == Zone::Graveyard {
            return self.w3ce_card_gained(id); // Desdemona's escape
        }
        if o.zone != Zone::Battlefield {
            return false;
        }
        // "When this creature dies, ...", "whenever this creature deals combat damage", "attacks" (and
        // annihilator, firebending), "becomes tapped"; the fight ability of The Grand Evolution.
        self.modifiers(id).any(|m| m.dies.is_some())
            || self
                .granted_combat_damage
                .iter()
                .chain(&self.granted_attack)
                .chain(&self.granted_tapped)
                .any(|e| this_turn(e.0, e.1, e.4))
            || self.granted_fight.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.lppa.not_dead.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.lppa.knack.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.lppd.sokratic.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.grpc.afterlife.iter().any(|e| this_turn(e.0, e.1, e.2))
            // Protection, hexproof from a color, infect, toxic.
            || self.protection_grants.iter().any(|e| this_turn(e.0, e.1, e.3))
            || self.type_protection_grants.iter().any(|e| this_turn(e.0, e.1, e.3))
            || self.colorless_protection_grants.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.hexproof_from_colors_eot.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.infect_until_eot.iter().any(|e| this_turn(e.0, e.1, e.2))
            || self.toxic_until_eot.iter().any(|e| this_turn(e.0, e.1, e.2))
            // For as long as it stays: decayed, Olivia, The Book of Exalted Deeds, Serra Paragon,
            // Rivaz (its spell's zone-change count), the marks below.
            || o.decayed
            || o.exile_without_legendary_vampire == Some(zcc)
            || self.lpa_enlightened(id)
            || self.grpd.paragon.iter().any(|m| m.card == id && m.on_battlefield == Some(zcc))
            || self.lppa.rivaz_cast.iter().any(|e| e.0 == id && e.1 + 1 == zcc)
            || self.w4c_ruxa.marks.contains(&(id, zcc))
            // Suspected (CR 701.60c), cloaked and disguised (ward {2}).
            || self.lpo_suspected(id)
            || self.lpo_cloak_ward(id).is_some()
            || self.lppc_disguise_ward(id).is_some()
    }

    /// Whether `id` is a copy "except it has [an ability]" that its definition doesn't show: Phantasmal
    /// Image, Progenitor Mimic, Flesh Duplicate, Omni-Changeling, Delina's tokens, and the cards that
    /// keep an ability of their own. (Core lane C's copies are definitions of their own.)
    fn w4c_ruxa_copy_has(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        if o.zone != Zone::Battlefield {
            return false;
        }
        o.sacrifice_when_targeted == Some(o.zcc)
            || o.upkeep_copy_token == Some(o.zcc)
            || o.copy_changeling
            || (o.exile_end_combat && o.not_legendary)
            || self.grpc.vanishing.contains(&(id, o.zcc))
            || self.copy_printed(id).is_some_and(|d| {
                d.copy_keeps_abilities || d.lp_p.lazav || d.activated.iter().any(|a| a.copy_only)
            })
    }

    /// `id` keeps an ability the lists above don't: remember it, as the object it is now.
    pub(super) fn w4c_ruxa_mark(&mut self, id: ObjId) {
        let entry = (id, self.obj(id).zcc);
        self.w4c_ruxa_mark_as(entry);
    }

    fn w4c_ruxa_mark_as(&mut self, entry: (ObjId, u32)) {
        let objects = &self.objects;
        // Zone-change counts only grow: an older one is an object that's gone.
        self.w4c_ruxa
            .marks
            .retain(|e| objects[e.0 .0 as usize].zcc <= e.1);
        if !self.w4c_ruxa.marks.contains(&entry) {
            self.w4c_ruxa.marks.push(entry);
        }
    }

    /// `p` casts `card`, now on the stack: an ability a creature spell gains as it's cast stays with
    /// the creature it becomes (CR 400.7a): offspring (Zinnia), cascade (Yidris).
    pub(super) fn w4c_ruxa_cast(&mut self, p: PlayerId, card: ObjId) {
        let d = self.def_of(card);
        if !d.types.creature {
            return;
        }
        let offspring = d.offspring.is_none() && self.offspring_cost(p, card).is_some();
        let cascade = self.obj(card).from_hand
            && self
                .lppb
                .cascade_turns
                .iter()
                .any(|&(q, t, _)| q == p && t == self.turn);
        if offspring || cascade {
            let zcc = self.obj(card).zcc + 1; // as a permanent
            self.w4c_ruxa_mark_as((card, zcc));
        }
    }

    /// How many Ruxas `p` controls that have their abilities.
    fn w4c_ruxa_count(&self, p: PlayerId) -> usize {
        self.permanents(p)
            .filter(|&x| self.def_of(x).mana_ext.w4c_ruxa_professor && !self.lost_abilities(x))
            .count()
    }

    /// "Creatures you control with no abilities get +1/+1."
    pub(super) fn w4c_ruxa_bonus(&self, id: ObjId) -> i64 {
        if self.obj(id).zone != Zone::Battlefield || !self.types_of(id).creature {
            return 0;
        }
        let n = self.w4c_ruxa_count(self.obj(id).controller);
        if n == 0 {
            return 0;
        }
        let Some(_level) = InBonus::enter() else {
            return 0;
        };
        if self.w4c_ruxa_has_no_abilities(id) {
            n as i64
        } else {
            0
        }
    }

    /// `unblocked_damage_candidates` in a game with Ruxa: the active player's blocked attackers that
    /// Ruxa (no abilities) or Zilortha (non-Human) lets assign this step's damage as though unblocked.
    pub(super) fn w4c_ruxa_unblocked(&self, combat: &Combat, first_strike: bool) -> Vec<ObjId> {
        let p = self.active;
        let ruxa = self.w4c_ruxa_count(p) > 0;
        let zilortha = self
            .permanents(p)
            .any(|x| self.def_of(x).zones.nonhuman_assign_as_unblocked && !self.lost_abilities(x));
        combat
            .attackers
            .iter()
            .copied()
            .filter(|&a| {
                combat.is_blocked(a)
                    && self.obj(a).controller == p
                    && self.types_of(a).creature
                    && self.combat_damage_amount(a) > 0
                    && self.deals_damage_now(a, first_strike)
                    && ((zilortha && !self.has_subtype(a, "Human"))
                        || (ruxa && self.w4c_ruxa_has_no_abilities(a)))
            })
            .collect()
    }
}
