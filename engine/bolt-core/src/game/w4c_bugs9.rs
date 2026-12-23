//! Push 4 core, lane bugs9: storm's count, cards exiled with a permanent, conspire on every cast.

use super::*;

/// Every subtype a card can have that isn't a creature type, from the Comprehensive Rules of
/// November 6, 2026 (CR 205.3g-205.3k, 205.3q). Planar and dungeon cards aren't in the engine.
const W4C_BUGS9_OTHER_SUBTYPES: [&str; 147] = [
    // Artifact types (CR 205.3g).
    "Attraction",
    "Blood",
    "Bobblehead",
    "Book",
    "Clue",
    "Communicator",
    "Contraption",
    "Equipment",
    "Food",
    "Fortification",
    "Gold",
    "Heartwood",
    "Incubator",
    "Infinity",
    "Junk",
    "Lander",
    "Map",
    "Mutagen",
    "Powerstone",
    "Spacecraft",
    "Stone",
    "Treasure",
    "Vehicle",
    "Vibranium",
    // Enchantment types (CR 205.3h).
    "Aura",
    "Background",
    "Cartouche",
    "Case",
    "Class",
    "Curse",
    "Plan",
    "Role",
    "Room",
    "Rune",
    "Saga",
    "Shard",
    "Shrine",
    // Land types (CR 205.3i).
    "Cave",
    "Desert",
    "Forest",
    "Gate",
    "Island",
    "Lair",
    "Locus",
    "Mine",
    "Mountain",
    "Plains",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Swamp",
    "Tower",
    "Town",
    "Urza's",
    // Spell types (CR 205.3k).
    "Adventure",
    "Arcane",
    "Lesson",
    "Omen",
    "Trap",
    // The battle type (CR 205.3q).
    "Siege",
    // Planeswalker types (CR 205.3j).
    "Ajani",
    "Aminatou",
    "Angrath",
    "Arlinn",
    "Arzakon",
    "Ashiok",
    "Bahamut",
    "Basri",
    "Bolas",
    "Calix",
    "Chandra",
    "Comet",
    "Dack",
    "Dakkon",
    "Daretti",
    "Davriel",
    "Dellian",
    "Dihada",
    "Domri",
    "Dovin",
    "Dyfed",
    "Ellywick",
    "Elminster",
    "Elspeth",
    "Estrid",
    "Feroz",
    "Freyalise",
    "Garruk",
    "Gideon",
    "Greensleeves",
    "Grist",
    "Guff",
    "Huatli",
    "Jace",
    "Jared",
    "Jaya",
    "Jeska",
    "Kaito",
    "Karn",
    "Kasmina",
    "Kaya",
    "Kiora",
    "Koth",
    "Liliana",
    "Lolth",
    "Lukka",
    "Minsc",
    "Mordenkainen",
    "Nahiri",
    "Narset",
    "Niko",
    "Nissa",
    "Nixilis",
    "Oko",
    "Quintorius",
    "Ral",
    "Rowan",
    "Saheeli",
    "Samut",
    "Sarkhan",
    "Serra",
    "Sifa",
    "Sivitri",
    "Sorin",
    "Szat",
    "Tamiyo",
    "Tasha",
    "Teferi",
    "Teyo",
    "Tezzeret",
    "Thomil",
    "Tibalt",
    "Tyvar",
    "Ugin",
    "Urza",
    "Venser",
    "Vivien",
    "Vraska",
    "Vronos",
    "Will",
    "Windgrace",
    "Worzel",
    "Wrenn",
    "Xenagos",
    "Yanggu",
    "Yanling",
    "Zariel",
];

/// Whether "every creature type" (changeling, CR 702.73a; Maskwood Nexus, Mutavault) includes
/// subtype `s`: creature types only.
pub(super) fn w4c_bugs9_creature_type(s: &str) -> bool {
    !W4C_BUGS9_OTHER_SUBTYPES.contains(&s)
}

/// A creature type no card names: only what is every creature type has it.
pub(super) const W4C_BUGS9_ANY: &str = "any creature type";

/// What `Game::w4c_bugs9_is` looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum W4cBugs9As {
    /// A permanent, or a card in any other zone.
    Card,
    /// A permanent, asked by a static ability: without the subtypes other statics give it, so
    /// statics don't read each other in a loop.
    Static,
    /// A permanent put into a graveyard from the battlefield, as it last existed there (CR 603.10a).
    LastExisted,
    /// A spell cast, or being cast, by a player in a mode (`OMEN_MODE`: its Omen or Adventure).
    Spell { by: PlayerId, mode: Option<u8> },
}

/// Lane bugs9's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cBugs9State {
    /// The cast starting now has had its chance to conspire.
    pub conspire_settled: bool,
    /// Some object has been a Maskwood Nexus or Stalactite Dagger (`Game::note_def_gates`).
    pub every_type_seen: bool,
    /// What was every creature type when it was last put into a graveyard from the battlefield.
    pub died_every: Vec<ObjId>,
    /// Lands (with their zone-change counts) whose last "becomes a creature" made them Elementals
    /// only: `Object::animated` alone means all creature types (Soulstone Sanctuary).
    pub elementals: Vec<(ObjId, u32)>,
}

impl Game {
    /// Spells cast this turn before the one just cast, by every player, also one who has left the
    /// game since (CR 702.40a).
    pub(super) fn w4c_bugs9_earlier_spells(&self) -> i32 {
        self.spells_cast.iter().sum::<u32>().saturating_sub(1) as i32
    }

    /// `card` was just exiled with the item's source (CR 607.2a), for good: unlike `Game::links`,
    /// nothing brings it back when the source leaves the battlefield.
    pub(super) fn w4c_bugs9_exiled_with(&mut self, item: &StackItem, card: ObjId) {
        let zcc = item.source_zcc.unwrap_or(self.obj(item.source).zcc);
        let entry = (item.source, zcc, card, self.obj(card).zcc);
        self.exiled_with.push(entry);
    }

    /// The cards still exiled with `source`, the object with this zone-change count.
    pub(super) fn w4c_bugs9_cards_exiled_with(&self, source: ObjId, zcc: u32) -> Vec<ObjId> {
        self.exiled_with
            .iter()
            .filter(|&&(s, z, c, cz)| {
                (s, z) == (source, zcc) && self.obj(c).zone == Zone::Exile && self.obj(c).zcc == cz
            })
            .map(|e| e.2)
            .collect()
    }

    /// A cast of a card with conspire that no `Action::CastWith` was offered for (another cost,
    /// another zone, a free cast): asks for the creatures, since conspire is an additional cost of
    /// any cast (CR 702.78a). `No` casts it without. True: the answer casts it.
    pub(super) fn w4c_bugs9_asks_conspire(&mut self, p: PlayerId, card: ObjId, mode: CastMode) -> bool {
        // (`extra` is what marks the spell as conspired: a cast that uses it already can't be.)
        if std::mem::take(&mut self.w4c_bugs9.conspire_settled)
            || !self.s16_conspires(card)
            || mode.extra.is_some()
            || self.w4c_bugs9_conspire_options(p, card, mode, &[]).is_empty()
        {
            return false;
        }
        self.ask(
            p,
            Decision::PayWithObjects {
                source: card,
                cost: s16::ObjectsCost::W4cBugs9Conspire(mode),
                chosen: Vec::new(),
                need: 2,
            },
        );
        true
    }

    /// The creatures `p` could tap next to conspire `card` cast in `mode`: untapped, sharing a color
    /// with it, leaving its cost payable and, for the first, leaving a second to tap.
    pub(super) fn w4c_bugs9_conspire_options(
        &self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        chosen: &[ObjId],
    ) -> Vec<ObjId> {
        let colors = self.colors_of(card);
        let sources = self.untapped_sources(p);
        let payable = |tapped: &[ObjId]| {
            if !sources.iter().any(|s| tapped.contains(&s.0)) {
                return true;
            }
            let mut g = self.clone();
            for &t in tapped {
                g.obj_mut(t).tapped = true;
            }
            g.mode_affordable(p, card, mode)
        };
        let shares: Vec<ObjId> = self
            .creatures(p)
            .filter(|&c| c != card && !chosen.contains(&c) && !self.obj(c).tapped)
            .filter(|&c| (0..5).any(|k| colors[k] && self.colors_of(c)[k]))
            .collect();
        let fits = |&c: &ObjId| match chosen.first() {
            Some(&first) => payable(&[first, c]),
            None => shares.iter().any(|&d| d != c && payable(&[c, d])),
        };
        shares.iter().copied().filter(fits).collect()
    }

    /// Answers `w4c_bugs9_asks_conspire`: two picks tap them and conspire; `No` casts without.
    pub(super) fn w4c_bugs9_conspire_answered(
        &mut self,
        p: PlayerId,
        card: ObjId,
        mode: CastMode,
        mut chosen: Vec<ObjId>,
        a: Action,
    ) {
        let mut mode = mode;
        if let Action::Pick(x) = a {
            chosen.push(x);
            if chosen.len() < 2 {
                self.ask(
                    p,
                    Decision::PayWithObjects {
                        source: card,
                        cost: s16::ObjectsCost::W4cBugs9Conspire(mode),
                        chosen,
                        need: 2,
                    },
                );
                return;
            }
            for &c in &chosen {
                self.become_tapped(c);
            }
            mode.extra = Some(chosen[0]);
        }
        self.w4c_bugs9.conspire_settled = true;
        self.cast(p, card, mode);
    }

    /// Whether `c` has subtype `sub` where it is now: printed, or as every creature type, which
    /// changeling gives in every zone (CR 702.73a), and Maskwood Nexus gives its controller's
    /// creature spells and the creature cards its controller owns.
    pub(super) fn w4c_bugs9_is(&self, c: ObjId, what: W4cBugs9As, sub: &str) -> bool {
        let (o, d) = (self.obj(c), self.def_of(c));
        let (changeling, creature, player) = match what {
            W4cBugs9As::Card if o.zone == Zone::Battlefield => return self.has_subtype(c, sub),
            W4cBugs9As::Static => {
                return self.has_base_subtype(c, sub)
                    || (w4c_bugs9_creature_type(sub) && self.w4c_bugs9_static_every(c));
            }
            W4cBugs9As::LastExisted => {
                if o.last_subtypes.contains(&sub) {
                    return true;
                }
                (self.w4c_bugs9.died_every.contains(&c), false, o.owner)
            }
            W4cBugs9As::Card => (d.changeling, d.types.creature, o.owner),
            W4cBugs9As::Spell { by, mode } => {
                let creature = self.w3ck_cast_types(c, mode).creature;
                (d.changeling && mode != Some(OMEN_MODE), creature, by)
            }
        };
        let every = || {
            changeling
                || (creature
                    && self.permanents(player).any(|x| {
                        self.def_of(x).your_creatures_every_creature_type && !self.lost_abilities(x)
                    }))
        };
        d.subtypes.iter().any(|s| s == sub) || (w4c_bugs9_creature_type(sub) && every())
    }

    /// `id` just became a creature by an effect that doesn't end: an Elemental and nothing else
    /// (`only`), or every creature type.
    pub(super) fn w4c_bugs9_animated(&mut self, id: ObjId, only: bool) {
        let key = (id, self.obj(id).zcc);
        self.w4c_bugs9.elementals.retain(|&(x, _)| x != id);
        if only {
            self.w4c_bugs9.elementals.push(key);
        }
    }

    /// Whether `id` was animated as an Elemental only.
    pub(super) fn w4c_bugs9_only_elemental(&self, id: ObjId) -> bool {
        self.w4c_bugs9.elementals.contains(&(id, self.obj(id).zcc))
    }

    /// `No` to conspire's second creature: `card` is cast without it (CR 702.78a, "you may").
    pub(super) fn w4c_bugs9_cast_without_conspire(&mut self, p: PlayerId, card: ObjId) {
        self.w4c_bugs9.conspire_settled = true;
        self.cast(p, card, CastMode::default());
    }

    /// `w4c_bugs9_is` for a permanent, or a card that isn't a spell.
    pub(super) fn w4c_bugs9_card(&self, c: ObjId, sub: &str) -> bool {
        self.w4c_bugs9_is(c, W4cBugs9As::Card, sub)
    }

    /// `id` is about to be put into a graveyard from the battlefield: notes whether it's every
    /// creature type there (`W4cBugs9As::LastExisted`).
    pub(super) fn w4c_bugs9_dying(&mut self, id: ObjId) {
        let every = self.has_subtype(id, W4C_BUGS9_ANY);
        self.w4c_bugs9.died_every.retain(|&x| x != id);
        if every {
            self.w4c_bugs9.died_every.push(id);
        }
    }

    /// `w4c_bugs9_is` for what died, as it last existed.
    pub(super) fn w4c_bugs9_was(&self, id: ObjId, sub: &str) -> bool {
        self.w4c_bugs9_is(id, W4cBugs9As::LastExisted, sub)
    }

    /// `w4c_bugs9_is` for `c` as a spell `p` casts or could cast (not its Omen or Adventure half).
    pub(super) fn w4c_bugs9_spell(&self, p: PlayerId, c: ObjId, sub: &str) -> bool {
        self.w4c_bugs9_is(c, W4cBugs9As::Spell { by: p, mode: None }, sub)
    }

    /// Whether the creature spell `spell` of `p`'s shares a creature type with their commander
    /// `cmdr`, in any zone.
    pub(super) fn w4c_bugs9_shares_with_commander(&self, p: PlayerId, spell: ObjId, cmdr: ObjId) -> bool {
        let own = |c: ObjId| {
            let subs = self.def_of(c).subtypes.iter().map(String::as_str);
            subs.filter(|s| w4c_bugs9_creature_type(s)).collect::<Vec<&str>>()
        };
        if self.w4c_bugs9_card(cmdr, W4C_BUGS9_ANY) {
            return self.w4c_bugs9_spell(p, spell, W4C_BUGS9_ANY) || !own(spell).is_empty();
        }
        own(cmdr).into_iter().any(|s| self.w4c_bugs9_spell(p, spell, s))
    }

    /// Whether the card `c`, in a library, shares a creature type with something of these printed
    /// types, or of every type (`every`).
    pub(super) fn w4c_bugs9_card_shares(&self, c: ObjId, every: bool, types: &[String]) -> bool {
        let own = |v: &[String]| v.iter().any(|s| w4c_bugs9_creature_type(s));
        if every {
            return self.w4c_bugs9_card(c, W4C_BUGS9_ANY) || own(&self.def_of(c).subtypes);
        }
        let mut types = types.iter().filter(|s| w4c_bugs9_creature_type(s));
        types.any(|s| self.w4c_bugs9_card(c, s))
    }

    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4c_bugs9_note(&mut self, def: usize) {
        let d = &self.defs[def];
        self.w4c_bugs9.every_type_seen |= std::iter::once(d)
            .chain(d.back.as_deref())
            .any(|f| f.your_creatures_every_creature_type || f.attached_all_creature_types);
    }

    /// `w4c_bugs9_is` for a permanent, asked by a static ability.
    pub(super) fn w4c_bugs9_static(&self, id: ObjId, sub: &str) -> bool {
        self.w4c_bugs9_is(id, W4cBugs9As::Static, sub)
    }

    /// Whether `id` is every creature type by changeling, Maskwood Nexus or Stalactite Dagger, asked
    /// by a static ability. Not once an effect made it only another type (Oko, Noggle the Mind;
    /// CR 205.1b) or it's bestowed (CR 702.103b).
    pub(super) fn w4c_bugs9_static_every(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        (self.def_of(id).changeling
            || o.copy_changeling
            || (self.w4c_bugs9.every_type_seen && self.maskwood_every_type(id)))
            && !o.bestowed
            && !self.type_changes(id).any(|c| c.creature_form.is_some())
            && self.attached_creature_type(id).is_none()
    }
}
