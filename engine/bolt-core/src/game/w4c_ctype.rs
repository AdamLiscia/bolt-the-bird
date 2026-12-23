//! Push 4 core, lane ctype: three small pieces.
//!
//! - **Choose, then act** ([`W4cCtypeThen`]): a creature type chosen as a spell or ability resolves
//!   (`Decision::ChooseCreatureType`), and Cloud Key's card type (`Decision::W4cCtypeCardType`, however
//!   it entered).
//! - **Votes** ([`W4cCtypeVote`], CR 701.38): each player in turn order. A secret council's votes stay
//!   in [`W4cCtypeState`], never in a decision, and lane MD's `SecretVote` says who has voted
//!   (game/mp_md.rs); they're revealed together after the last one. "You may vote an additional
//!   time" (Tivit) still counts only in Tivit's own vote: there's no flag another vote could read.
//! - **"Whenever players finish voting"** (Erestor, Model of Unity; [`W4cCtypeExt::finished_voting`]):
//!   every vote in the engine, this lane's and the older cards', notes who voted for what
//!   ([`Game::w4cct_voted`]) and says when it's over ([`Game::w4cct_finished`]). The trigger's
//!   `amount` keeps, by seat, which opponents agreed and disagreed with its controller. Two votes
//!   are missing, as the engine never holds them: a planechase vote (it changes nothing without a
//!   planar deck) and one there was nothing to vote for in (Council's Judgment, Trap the
//!   Trespassers, Custodi Squire).
//! - **"That ability triggers an additional time"** ([`W4cCtypeDoubler`], CR 603.2d): added to what
//!   the other doublers give, once per doubler, and only for the permanent's own abilities. Where
//!   the engine creates a delayed or reflexive trigger, an emblem's, or one an effect granted to
//!   another object, it marks it ([`Game::w4cct_apart`]). So a "when this dies" or "deals combat
//!   damage" trigger granted to another creature isn't doubled, even if that creature is legendary
//!   or a Ninja; granted attack triggers are (their `extra` names the creature).
//!   A doubler that leaves at the same time as others still counts for their own abilities (CR
//!   603.10a), whichever the engine moves first. It doesn't for a permanent that stays and sees them
//!   leave: a limit the older doublers share.
//!
//! Before each question [`W4cCtypeEffect::Continue`] is queued in front of the resolving entry's
//! other effects, so a voter who leaves the game while voting (CR 800.4a) is passed over.
//!
//! [`W4cCtypeState::on`] is set once a card with a [`W4cCtypeExt`] exists (or Elrond's creatures get
//! their restriction). Until then no hook outside this file does anything.

use super::*;
use crate::effect::LpPbEffect;

/// Every creature type (CR 205.3m).
const CREATURE_TYPES: &str =
    "Advisor, Aenar, Aetherborn, Alien, Ally, Andorian, Android, Angel, Antelope, Ape, Archer, \
    Archon, Armadillo, Army, Artificer, Assassin, Assembly-Worker, Astartes, Atog, Aurochs, \
    Avatar, Azra, Badger, Bajoran, Balloon, Barbarian, Bard, Basilisk, Bat, Bear, Beast, Beaver, \
    Beeble, Beholder, Berserker, Betazoid, Bird, Bison, Blinkmoth, Boar, Bolian, Borg, Brikar, \
    Bringer, Brushwagg, C'tan, Caitian, Camarid, Camel, Capybara, Cardassian, Caribou, Carrier, \
    Cat, Centaur, Child, Chimera, Citizen, Cleric, Clown, Cockatrice, Construct, Coward, Coyote, \
    Crab, Crocodile, Custodes, Cyberman, Cyclops, Dalek, Dauthi, Demigod, Demon, Denobulan, \
    Deserter, Detective, Devil, Dinosaur, Djinn, Doctor, Dog, Dragon, Drake, Dreadnought, Drix, \
    Drone, Druid, Dryad, Dwarf, Echidna, Edosian, Efreet, Egg, El-Aurian, Elder, Eldrazi, \
    Elemental, Elephant, Elf, Elk, Employee, Eternal, Excalbian, Eye, Faerie, Ferengi, Ferret, \
    Fish, Flagbearer, Fox, Fractal, Frog, Fungus, Gamer, Gamma, Gargoyle, Germ, Giant, Giraffe, \
    Gith, Glimmer, Gnoll, Gnome, Goat, Goblin, God, Golem, Gorgon, Gorn, Graveborn, Gremlin, \
    Griffin, Guest, Hag, Halfling, Hamster, Harpy, Hedgehog, Hellion, Hero, Hippo, Hippogriff, \
    Hirogen, Homarid, Homunculus, Horror, Horse, Human, Hydra, Hyena, Illusion, Illyrian, Imp, \
    Incarnation, Inhuman, Inkling, Inquisitor, Insect, Jackal, Jellyfish, Jem'Hadar, Juggernaut, \
    Kangaroo, Kavu, Kelpien, Kirin, Kithkin, Klingon, Knight, Kobold, Kor, Kraken, Kree, \
    Kwejian, Lamia, Lammasu, Lanthanite, Leech, Lemur, Leviathan, Lhurgoyf, Licid, Lizard, \
    Llama, Lobster, Manticore, Masticore, Medusan, Melkotian, Mercenary, Merfolk, Metathran, \
    Minion, Minotaur, Mite, Mole, Monger, Mongoose, Monk, Monkey, Moogle, Moonfolk, Mount, \
    Mouse, Mutant, Myr, Mystic, Na'kuhl, Nautilus, Necron, Nephilim, Nightmare, Nightstalker, \
    Ninja, Noble, Noggle, Nomad, Nymph, Ocampa, Octopus, Officer, Ogre, Ooze, Orb, Orc, Orgg, \
    Orion, Otter, Ouphe, Ox, Oyster, Pangolin, Peasant, Pegasus, Pentavite, Performer, Pest, \
    Phelddagrif, Phoenix, Phyrexian, Pilot, Pincher, Pirate, Plant, Platypus, Porcupine, Possum, \
    Praetor, Primarch, Prism, Processor, Q, Qu, Rabbit, Raccoon, Ranger, Rat, Rebel, Reflection, \
    Rhino, Rigger, Robot, Rogue, Romulan, Sable, Salamander, Samurai, Sand, Saproling, Satyr, \
    Scarecrow, Scientist, Scion, Scorpion, Scout, Sculpture, Seal, Serf, Serpent, Servo, Shade, \
    Shaman, Shapeshifter, Shark, Sheep, Shi'ar, Siren, Skeleton, Skrull, Skunk, Slith, Sliver, \
    Sloth, Slug, Snail, Snake, Soldier, Soltari, Sorcerer, Spawn, Specter, Spellshaper, Sphinx, \
    Spider, Spike, Spirit, Splinter, Sponge, Spy, Squid, Squirrel, Starfish, Surrakar, Survivor, \
    Symbiote, Synth, Talaxian, Talosian, Tamarian, Tellarite, Tentacle, Tetravite, Thalakos, \
    Tholian, Thopter, Thrull, Tiefling, Time Lord, Tosk, Toy, Treefolk, Tribble, Trill, \
    Trilobite, Triskelavite, Troll, Turtle, Tyranid, Unicorn, Utrom, Vampire, Varmint, \
    Vau-N'Akat, Vedalken, Villain, Volver, Vorta, Vulcan, Wall, Walrus, Warlock, Warrior, \
    Weasel, Weird, Werewolf, Whale, Wizard, Wolf, Wolverine, Wombat, Worm, Wraith, Wurm, Xindi, \
    Yeti, Zombie, Zubera";

/// This lane's static abilities on a card (`LpPbExt::w4c_ctype`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCtypeExt {
    pub doubles: Option<W4cCtypeDoubler>,
    /// Cloud Key: "As this enters, choose artifact, creature, enchantment, instant, or sorcery.
    /// Spells you cast of the chosen type cost {N} less to cast."
    pub card_type_discount: u8,
    /// "Whenever players finish voting": the card's trigger with this number.
    pub finished_voting: Option<usize>,
}

/// Whose triggered abilities trigger an additional time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCtypeDoubler {
    /// "If a creature attacking causes a triggered ability of a permanent you control to trigger"
    /// (Isshin): anyone's creature, only conditions about attacking.
    CreatureAttacking,
    /// "If a triggered ability of a legendary creature you control triggers" (Annie Joins Up).
    LegendaryCreature,
    /// "... of a [subtype] creature you control ...", itself included (Splinter, Radical Rat).
    SubtypeCreature(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCtypeEffect {
    /// "Choose a creature type", then this.
    ChooseType(W4cCtypeThen),
    Vote(W4cCtypeVote),
    /// Erestor: "each opponent who voted for a choice you voted for creates a Treasure token" (its
    /// card definition).
    AgreeingOpponentsCreate(usize),
    /// Erestor: "you scry X, where X is the number of opponents who voted for a choice you didn't
    /// vote for".
    ScryDisagreeingOpponents,
    /// Model of Unity: "you and each opponent who voted for a choice you voted for may scry N".
    AgreeingMayScry(u8),
    /// Goes on with the vote, or what follows from it, in progress (never in a script).
    Continue,
}

/// How a vote for no creature is revealed (Vault 11).
const NO_CREATURE: &str = "no creature";

/// Until end of turn, permanents of the chosen type get this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cCtypeThen {
    /// Creatures you control; otherwise permanents you control other than the source.
    pub creatures: bool,
    pub power: i32,
    pub toughness: i32,
    pub keywords: Keywords,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cCtypeVote {
    /// Split Decision, about the spell in slot 0.
    DenialOrDuplication,
    /// Magister of Worth.
    GraceOrCondemnation,
    /// Plea for Power.
    TimeOrKnowledge,
    /// Elrond of the White Council (secret).
    FellowshipOrAid,
    /// Trap the Trespassers (secret): a creature you don't control.
    CreatureToTrap,
    /// Council's Judgment: a nonland permanent you don't control.
    PermanentToExile,
    /// Sail into the West.
    ReturnOrEmbark,
    /// Fateful Tempest.
    PastOrPresent,
    /// Trial of a Time Lord.
    InnocentOrGuilty,
    /// Vault 11: Voter's Dilemma (secret): up to one creature.
    UpToOneCreature,
    /// Custodi Squire: an artifact, creature, or enchantment card in your graveyard.
    CardInYourGraveyard,
}

impl W4cCtypeVote {
    fn secret(self) -> bool {
        matches!(
            self,
            W4cCtypeVote::FellowshipOrAid | W4cCtypeVote::CreatureToTrap | W4cCtypeVote::UpToOneCreature
        )
    }

    /// Everyone must vote for a permanent or card, so without any there's no vote.
    fn for_an_object(self) -> bool {
        matches!(
            self,
            W4cCtypeVote::CreatureToTrap | W4cCtypeVote::PermanentToExile | W4cCtypeVote::CardInYourGraveyard
        )
    }

    /// The card's two words, `Mode(0)` and `Mode(1)`.
    fn words(self) -> [&'static str; 2] {
        match self {
            W4cCtypeVote::DenialOrDuplication => ["denial", "duplication"],
            W4cCtypeVote::GraceOrCondemnation => ["grace", "condemnation"],
            W4cCtypeVote::TimeOrKnowledge => ["time", "knowledge"],
            W4cCtypeVote::FellowshipOrAid => ["fellowship", "aid"],
            W4cCtypeVote::ReturnOrEmbark => ["return", "embark"],
            W4cCtypeVote::PastOrPresent => ["past", "present"],
            W4cCtypeVote::InnocentOrGuilty => ["innocent", "guilty"],
            W4cCtypeVote::CreatureToTrap
            | W4cCtypeVote::PermanentToExile
            | W4cCtypeVote::UpToOneCreature
            | W4cCtypeVote::CardInYourGraveyard => ["", ""],
        }
    }
}

/// What several players are asked in turn order after a vote (CR 101.4: the active player first).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Each {
    /// Model of Unity: you may scry this many.
    MayScry(u8),
    /// Sail into the West: "returns up to two cards from their graveyard to their hand".
    ReturnTwo,
    /// Sail into the West: "may discard their hand and draw seven cards".
    MayDrawSeven,
}

#[derive(Clone, Debug)]
struct EachAsk {
    what: Each,
    caster: PlayerId,
    source: ObjId,
    /// Still to be asked.
    left: Vec<PlayerId>,
    /// Who said yes ([`Each::MayDrawSeven`]: they all do it together after the last answer).
    yes: Vec<PlayerId>,
}

/// A vote in progress.
#[derive(Clone, Debug)]
struct Ballot {
    kind: W4cCtypeVote,
    /// Whose spell or ability it is.
    caster: PlayerId,
    source: ObjId,
    /// Still to be asked, in order: to vote, then (Elrond) to choose a creature.
    left: Vec<PlayerId>,
    /// Votes so far: for the card's first and second word.
    words: [Vec<PlayerId>; 2],
    /// Votes so far for permanents or cards (with their zone-change counts), one entry per vote.
    objects: Vec<(ObjId, u32)>,
    /// The votes are counted; Elrond's fellowship voters are choosing creatures (`objects`).
    giving: bool,
}

/// This lane's state on [`Game`].
#[derive(Clone, Debug, Default)]
pub struct W4cCtypeState {
    pub on: bool,
    ballot: Option<Ballot>,
    each: Option<EachAsk>,
    /// Trial of a Time Lord: cards just put on the bottom of their owner's library, two or more
    /// each, for that owner to order.
    to_bottom: Vec<(PlayerId, Vec<ObjId>)>,
    /// The vote in progress, whichever card's: its source, the voter and the choice, one entry per
    /// vote. Never shown (a secret vote's are here too). Kept only while `on`.
    votes: Vec<(ObjId, PlayerId, SecretChoice)>,
    /// The creature type being chosen: for which source, then what.
    type_then: Option<(ObjId, W4cCtypeThen)>,
    /// Cloud Keys' chosen card types (0 artifact, 1 creature, 2 enchantment, 3 instant, 4 sorcery).
    card_types: Vec<(ObjId, u32, u8)>,
    /// Who gets priority once a Cloud Key's type is chosen.
    card_type_then: PlayerId,
    /// "This creature can't attack its owner."
    spares_owner: Vec<(ObjId, u32)>,
    /// The parts of `Game::triggered` that creatures attacking caused.
    attack_ranges: Vec<(usize, usize)>,
    /// Permanents that left since waiting triggers were last looked at: each with its controller
    /// and how many doublers it had then (leaving looks back in time, CR 603.10a).
    left: Vec<(ObjId, PlayerId, usize)>,
    /// Doublers that left in the event going on (one effect, or one look at state-based actions),
    /// each with its controller: what leaves after them left at the same time.
    left_doublers: Vec<(PlayerId, W4cCtypeDoubler)>,
    /// What entered since a player last got priority: a Cloud Key among them chooses its type.
    entered: Vec<ObjId>,
    /// Trigger numbers (by card definition) that aren't the card's own abilities
    /// ([`Game::w4cct_apart`]).
    apart: Vec<(usize, usize)>,
}

impl W4cCtypeState {
    /// `Game::triggered` was emptied: what indexes it is too.
    pub(super) fn triggers_cleared(&mut self) {
        self.attack_ranges.clear();
        self.left.clear();
        self.left_doublers.clear();
    }

    /// What leaves from now on doesn't leave at the same time as what already did.
    pub(super) fn new_event(&mut self) {
        self.left_doublers.clear();
    }
}

impl Game {
    /// An object is now card `def` (`Game::note_def_gates`).
    pub(super) fn w4cct_note_def(&mut self, def: usize) {
        self.w4cct.on |= self.defs[def].lp_pb.w4c_ctype != W4cCtypeExt::default();
    }

    pub(super) fn w4cct_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cCtypeEffect) {
        let (p, src) = (item.controller, item.source);
        match e {
            W4cCtypeEffect::ChooseType(then) => {
                let options = self.w4cct_type_options(p, src, then);
                self.w4cct.type_then = None;
                if !options.is_empty() {
                    self.w4cct.type_then = Some((src, then));
                    self.ask(p, Decision::ChooseCreatureType { card: src, options });
                }
            }
            W4cCtypeEffect::Vote(kind) => {
                if kind.for_an_object() && self.w4cct_candidates(p, kind).is_empty() {
                    return; // nothing to vote for
                }
                self.w4cct.each = None;
                self.w4cct.to_bottom.clear();
                let left: Vec<PlayerId> = std::iter::once(p).chain(self.opponents(p)).collect();
                if kind.secret() {
                    self.mpmd_open(src, left.clone()); // game/mp_md.rs
                }
                self.w4cct.ballot = Some(Ballot {
                    kind,
                    caster: p,
                    source: src,
                    left,
                    words: [Vec::new(), Vec::new()],
                    objects: Vec::new(),
                    giving: false,
                });
                self.w4cct_continue(item, legal);
            }
            W4cCtypeEffect::AgreeingOpponentsCreate(def) => {
                for q in self.w4cct_opponents_who(item, true) {
                    self.create_token(q, def);
                }
            }
            W4cCtypeEffect::ScryDisagreeingOpponents => {
                let n = self.w4cct_opponents_who(item, false).len() as u8;
                if n > 0 {
                    self.scry_now(p, n);
                }
            }
            W4cCtypeEffect::AgreeingMayScry(n) => {
                let agree = self.w4cct_opponents_who(item, true);
                let who = self.apnap().filter(|q| *q == p || agree.contains(q)).collect();
                self.w4cct_each_of(item, Each::MayScry(n), who);
            }
            W4cCtypeEffect::Continue if self.w4cct.each.is_some() => self.w4cct_ask_each(item),
            W4cCtypeEffect::Continue if !self.w4cct.to_bottom.is_empty() => {
                let (q, cards) = self.w4cct.to_bottom.remove(0);
                self.w4cct_queue_continue();
                self.bottom_in_order(q, cards);
            }
            W4cCtypeEffect::Continue => self.w4cct_continue(item, legal),
        }
    }

    /// The resolving entry comes back to this lane before its other effects.
    fn w4cct_queue_continue(&mut self) {
        if let Some(r) = self.resolving.as_mut() {
            r.remaining
                .push_front(Effect::LaneW4cCtype(W4cCtypeEffect::Continue));
        }
    }

    // ---- choose, then act ----

    /// The creature types `p` may name, at most 64 (a decision's limit): first those the permanents
    /// `then` could affect have now (a type an effect gave, a Kindred permanent's), the commonest
    /// first; then those of `p`'s Kindred cards and the others they know of. Another type would do
    /// nothing. An object with every creature type counts with its printed ones and Shapeshifter.
    fn w4cct_type_options(&self, p: PlayerId, src: ObjId, then: W4cCtypeThen) -> Vec<String> {
        const MAX: usize = 64;
        let mut counts: Vec<(&str, usize)> = CREATURE_TYPES.split(", ").map(|t| (t, 0)).collect();
        for x in self.permanents(p) {
            if !self.w4cct_then_affects(x, src, then) {
                continue;
            }
            let mut has: Vec<bool> = counts.iter().map(|e| self.has_subtype(x, e.0)).collect();
            if has.iter().all(|&h| h) {
                let printed = &self.def_of(x).subtypes;
                has = counts
                    .iter()
                    .map(|e| e.0 == "Shapeshifter" || printed.iter().any(|s| s == e.0))
                    .collect();
            }
            for (e, h) in counts.iter_mut().zip(has) {
                e.1 += usize::from(h);
            }
        }
        counts.retain(|e| e.1 > 0);
        counts.sort_by_key(|e| std::cmp::Reverse(e.1)); // stable: ties stay alphabetical
        let now = counts.into_iter().map(|e| e.0.to_string());
        let kindred = self
            .objects
            .iter()
            .filter(|o| o.owner == p && o.zone != Zone::Gone && self.def_of(o.id).lp_pa.kindred)
            .flat_map(|o| self.def_of(o.id).subtypes.iter().cloned());
        let mut options: Vec<String> = Vec::new();
        for t in now.chain(kindred).chain(self.creature_types_known_to(p)) {
            if options.len() < MAX && !NONCREATURE_SUBTYPES.contains(&t.as_str()) && !options.contains(&t) {
                options.push(t);
            }
        }
        options.sort();
        options
    }

    /// Whether `then`, from the source `src`, is about its controller's permanent `x` if that has the
    /// chosen type.
    fn w4cct_then_affects(&self, x: ObjId, src: ObjId, then: W4cCtypeThen) -> bool {
        if then.creatures {
            self.types_of(x).creature
        } else {
            x != src
        }
    }

    /// `card`'s creature type `t` was chosen; false if this lane didn't ask.
    pub(super) fn w4cct_type_chosen(&mut self, card: ObjId, t: &str) -> bool {
        let Some((_, then)) = self.w4cct.type_then.take_if(|e| e.0 == card) else {
            return false;
        };
        let Some(p) = self.resolving.as_ref().map(|r| r.item.controller) else {
            return false;
        };
        let affected: Vec<ObjId> = self
            .permanents(p)
            .filter(|&x| self.w4cct_then_affects(x, card, then) && self.has_subtype(x, t))
            .collect();
        for obj in affected {
            let zcc = self.obj(obj).zcc;
            self.until_eot.push(Modifier {
                obj,
                zcc,
                power: then.power,
                toughness: then.toughness,
                keywords: then.keywords,
                dies: None,
            });
        }
        true
    }

    /// `id` just entered the battlefield, perhaps to become a copy of a Cloud Key as it did.
    pub(super) fn w4cct_entered(&mut self, id: ObjId) {
        self.w4cct.entered.push(id);
    }

    /// The first Cloud Key that entered and has no type asks its controller; then priority goes to
    /// `then`. A permanent that became a copy of one later (Mirage Mirror) has no type: "as this
    /// enters" is over.
    pub(super) fn w4cct_ask_card_type(&mut self, then: PlayerId) -> bool {
        let key = self.battlefield.iter().copied().find(|&x| {
            self.def_of(x).lp_pb.w4c_ctype.card_type_discount > 0
                && self.w4cct.entered.contains(&x)
                && !self.has_left(self.obj(x).controller)
                && self.w4cct_card_type(x).is_none()
        });
        let Some(card) = key else {
            self.w4cct.entered.clear(); // the "enters as a copy" choices came before this
            return false;
        };
        self.w4cct.card_type_then = then;
        self.ask(self.obj(card).controller, Decision::W4cCtypeCardType { card });
        true
    }

    pub(super) fn w4cct_card_type_chosen(&mut self, card: ObjId, t: u8) {
        let zcc = self.obj(card).zcc;
        self.w4cct.card_types.retain(|e| e.0 != card);
        self.w4cct.card_types.push((card, zcc, t));
        self.give_priority(self.w4cct.card_type_then);
    }

    fn w4cct_card_type(&self, key: ObjId) -> Option<u8> {
        let zcc = self.obj(key).zcc;
        let found = self.w4cct.card_types.iter().find(|e| e.0 == key && e.1 == zcc);
        found.map(|e| e.2)
    }

    /// How much less the spell `c`, cast with `mode`, costs because of `key`.
    pub(super) fn w4cct_discount(&self, key: ObjId, c: ObjId, mode: CastMode) -> usize {
        let less = self.def_of(key).lp_pb.w4c_ctype.card_type_discount as usize;
        if less == 0 {
            return 0;
        }
        let d = self.def_of(c);
        let t = d.types;
        let mut is = [t.artifact, t.creature, t.enchantment, t.instant, t.sorcery];
        if mode.mode == Some(OMEN_MODE) && !d.zones.room {
            // The instant or sorcery half (an Omen, an Adventure, a split card).
            let instant = d.omen.as_ref().is_some_and(|o| o.instant);
            is = [false, false, false, instant, !instant];
        } else if mode.alt && d.mana_ext.bestow {
            is = [false, false, true, false, false]; // CR 702.103b: an Aura, not a creature
        } else if self.obj(c).face_down || (mode.alt && d.morph.is_some() && d.alt_cost.is_none()) {
            is = [false, true, false, false, false]; // CR 708.4: a 2/2 creature and nothing else
        }
        match self.w4cct_card_type(key) {
            Some(k) if is.get(k as usize) == Some(&true) => less,
            _ => 0,
        }
    }

    /// Takes out attacks at an owner Elrond's creatures can't attack.
    pub(super) fn w4cct_filter(&self, v: &mut Vec<Action>) {
        let Pending::DeclareAttackers(p) = self.pending else {
            return;
        };
        if self.w4cct.spares_owner.is_empty() {
            return;
        }
        let before = v.len();
        v.retain(|&a| !self.w4cct_attack_barred(a));
        if v.len() < before && !v.contains(&Action::FinishAttacks) {
            // CR 508.1d: a creature with nothing left to attack doesn't have to.
            let forced = self.must_attack_turn[p] == self.turn && self.turn > 0;
            let owed = v.iter().any(|&a| match a {
                Action::Attack(c) | Action::AttackPlayer(c, _) | Action::AttackPlaneswalker(c, _) => {
                    forced || self.def_of(c).must_attack || self.is_goaded(c) || self.mpmb_must_attack(c)
                }
                _ => false,
            });
            if !owed {
                v.push(Action::FinishAttacks);
            }
        }
    }

    /// "This creature can't attack its owner" (their planeswalkers and battles it can).
    pub(super) fn w4cct_attack_barred(&self, a: Action) -> bool {
        let (c, q) = match a {
            _ if self.w4cct.spares_owner.is_empty() => return false,
            Action::Attack(c) if !self.attacking_planeswalker => (c, self.defender()),
            Action::AttackPlayer(c, q) => (c, q),
            _ => return false,
        };
        let o = self.obj(c);
        o.owner == q && self.w4cct.spares_owner.contains(&(c, o.zcc)) && !self.lost_abilities(c)
    }

    // ---- votes ----

    /// `p` voted for `c` in the vote the resolving spell or ability holds. Called by every card
    /// with a vote; does nothing without a card of this lane that needs it.
    #[inline]
    pub(super) fn w4cct_voted(&mut self, p: PlayerId, c: SecretChoice) {
        if self.w4cct.on {
            if let Some(r) = self.resolving.as_ref() {
                self.w4cct.votes.push((r.item.source, p, c));
            }
        }
    }

    /// [`Game::w4cct_voted`] for the votes asked as `Decision::LpPbAsk`: Travel Through Caradhras,
    /// Círdan (game/pd_vote.rs) and Tivit (game/gr_pd.rs). Any other question is ignored.
    pub(super) fn w4cct_voted_ask(&mut self, p: PlayerId, why: LpPbWhy, a: Action) {
        let word = |yes, no| SecretChoice::Word(if a == Action::Yes { yes } else { no });
        match (why, a) {
            (LpPbWhy::VoteRedhornOrMoria, _) => self.w4cct_voted(p, word("Redhorn Pass", "Mines of Moria")),
            (LpPbWhy::GrPdEvidence, _) => self.w4cct_voted(p, word("evidence", "bribery")),
            (LpPbWhy::SecretVotePlayer, Action::ChoosePlayer(q)) => {
                self.w4cct_voted(p, SecretChoice::Player(q));
            }
            _ => {}
        }
    }

    /// Players finished voting: "whenever players finish voting" (Erestor, Model of Unity) triggers,
    /// with the seats of the opponents who voted for a choice its controller voted for in bits
    /// `0..8` of `amount`, and of those who voted for one its controller didn't in bits `8..16`. With
    /// additional votes an opponent can be both.
    pub(super) fn w4cct_finished(&mut self) {
        if !self.w4cct.on {
            return;
        }
        let source = self.resolving.as_ref().map(|r| r.item.source);
        let mut votes = std::mem::take(&mut self.w4cct.votes);
        votes.retain(|v| Some(v.0) == source);
        for x in self.battlefield.clone() {
            let Some(n) = self.def_of(x).lp_pb.w4c_ctype.finished_voting else {
                continue;
            };
            if self.lost_abilities(x) {
                continue;
            }
            let c = self.obj(x).controller;
            let mine: Vec<SecretChoice> = votes.iter().filter(|v| v.1 == c).map(|v| v.2).collect();
            let mut amount = 0;
            for &(_, q, choice) in votes.iter().filter(|v| v.1 != c) {
                amount |= 1 << if mine.contains(&choice) { q } else { q + 8 };
            }
            self.triggered.push(StackItem {
                kind: StackKind::Trigger(n),
                amount,
                ..Game::casting(x, c)
            });
        }
    }

    /// The opponents still in the game, in APNAP order, who voted for a choice `item`'s controller
    /// voted for (`agree`), or for one they didn't.
    fn w4cct_opponents_who(&self, item: &StackItem, agree: bool) -> Vec<PlayerId> {
        let bits = if agree { item.amount } else { item.amount >> 8 };
        self.apnap()
            .filter(|&q| q != item.controller && bits & (1 << q) != 0)
            .collect()
    }

    /// Asks `left`, in order, about `what`.
    fn w4cct_each_of(&mut self, item: &StackItem, what: Each, left: Vec<PlayerId>) {
        self.w4cct.each = Some(EachAsk {
            what,
            caster: item.controller,
            source: item.source,
            left,
            yes: Vec::new(),
        });
        self.w4cct_ask_each(item);
    }

    /// Asks the next player, or, after the last, does what's left to do.
    fn w4cct_ask_each(&mut self, item: &StackItem) {
        loop {
            let Some(e) = self.w4cct.each.as_mut() else {
                return;
            };
            if e.left.is_empty() {
                break;
            }
            let (q, what, source) = (e.left.remove(0), e.what, e.source);
            if self.has_left(q) {
                continue; // CR 800.4a
            }
            let d = match what {
                Each::MayScry(n) => Decision::W4cCtypeMayScry { source, n },
                Each::ReturnTwo if self.players[q].graveyard.is_empty() => continue,
                Each::ReturnTwo => Decision::W4cCtypeReturnFromGraveyard { source, left: 2 },
                Each::MayDrawSeven => Decision::W4cCtypeMayDiscardHandDrawSeven { source },
            };
            self.w4cct_queue_continue();
            return self.ask(q, d);
        }
        let Some(e) = self.w4cct.each.take() else {
            return;
        };
        match e.what {
            Each::MayScry(_) => {}
            Each::ReturnTwo => {
                // "Then you exile Sail into the West" (a copy just ceases to exist).
                if item.kind == StackKind::Spell && self.obj(item.source).zone == Zone::Stack {
                    self.move_to(item.source, Zone::Exile);
                }
            }
            Each::MayDrawSeven => {
                for &q in &e.yes {
                    for c in self.players[q].hand.clone() {
                        self.move_to(c, Zone::Graveyard);
                    }
                }
                for &q in &e.yes {
                    for _ in 0..7 {
                        self.draw(q);
                    }
                }
            }
        }
    }

    /// What can be voted for in `p`'s vote now.
    fn w4cct_candidates(&self, p: PlayerId, kind: W4cCtypeVote) -> Vec<ObjId> {
        if kind == W4cCtypeVote::CardInYourGraveyard {
            let cards = self.players[p].graveyard.iter().copied();
            return cards
                .filter(|&c| {
                    let t = self.def_of(c).types;
                    t.artifact || t.creature || t.enchantment
                })
                .collect();
        }
        self.battlefield
            .iter()
            .copied()
            .filter(|&x| kind == W4cCtypeVote::UpToOneCreature || self.obj(x).controller != p)
            .filter(|&x| {
                let t = self.types_of(x);
                if kind == W4cCtypeVote::PermanentToExile {
                    !t.land
                } else {
                    t.creature
                }
            })
            .collect()
    }

    /// Asks the next voter (or, for Elrond, chooser), or does what was voted for.
    fn w4cct_continue(&mut self, item: &StackItem, legal: &[bool]) {
        let p = item.controller;
        loop {
            let Some(b) = self.w4cct.ballot.as_mut() else {
                return;
            };
            if b.left.is_empty() {
                break;
            }
            let (q, kind, source, giving) = (b.left.remove(0), b.kind, b.source, b.giving);
            if self.has_left(q) {
                continue; // CR 800.4a
            }
            let d = match kind {
                _ if giving => {
                    let from: Vec<ObjId> = self.creatures(q).collect();
                    if from.is_empty() {
                        continue;
                    }
                    Decision::W4cCtypeGiveCreature { from }
                }
                W4cCtypeVote::DenialOrDuplication => Decision::W4cCtypeVoteDenialOrDuplication { source },
                W4cCtypeVote::GraceOrCondemnation => Decision::W4cCtypeVoteGraceOrCondemnation { source },
                W4cCtypeVote::TimeOrKnowledge => Decision::W4cCtypeVoteTimeOrKnowledge { source },
                W4cCtypeVote::FellowshipOrAid => Decision::W4cCtypeVoteFellowshipOrAid { source },
                W4cCtypeVote::CreatureToTrap | W4cCtypeVote::PermanentToExile => {
                    let from = self.w4cct_candidates(p, kind);
                    if from.is_empty() {
                        continue;
                    }
                    Decision::W4cCtypeVotePermanent { source, from }
                }
                W4cCtypeVote::ReturnOrEmbark => Decision::W4cCtypeVoteReturnOrEmbark { source },
                W4cCtypeVote::PastOrPresent => Decision::W4cCtypeVotePastOrPresent { source },
                W4cCtypeVote::InnocentOrGuilty => Decision::W4cCtypeVoteInnocentOrGuilty { source },
                W4cCtypeVote::UpToOneCreature => {
                    let from = self.w4cct_candidates(p, kind);
                    if from.is_empty() {
                        continue; // they can only vote for none
                    }
                    Decision::W4cCtypeVoteUpToOneCreature { source, from }
                }
                W4cCtypeVote::CardInYourGraveyard => {
                    let from = self.w4cct_candidates(p, kind);
                    if from.is_empty() {
                        continue;
                    }
                    Decision::W4cCtypeVoteCardInGraveyard { source, from }
                }
            };
            self.w4cct_queue_continue();
            return self.ask(q, d);
        }
        self.mpmd_reveal(); // every secret vote at once (nothing if it was open)
        let Some(mut b) = self.w4cct.ballot.take() else {
            return;
        };
        if !b.giving {
            self.w4cct_finished();
        }
        let first_wins = b.words[0].len() > b.words[1].len();
        match b.kind {
            W4cCtypeVote::DenialOrDuplication => {
                let e = if first_wins {
                    Effect::Counter(0)
                } else {
                    Effect::CopyTargetSpell(0)
                };
                self.run_effect(item, legal, e);
            }
            W4cCtypeVote::TimeOrKnowledge => {
                let e = if first_wins {
                    Effect::ExtraTurn
                } else {
                    Effect::Draw { who: Who::You, n: 3 }
                };
                self.run_effect(item, legal, e);
            }
            W4cCtypeVote::GraceOrCondemnation if first_wins => {
                let cards: Vec<ObjId> = self
                    .apnap()
                    .flat_map(|q| self.players[q].graveyard.clone())
                    .filter(|&c| self.def_of(c).types.creature)
                    .collect();
                for &c in &cards {
                    self.move_to(c, Zone::Battlefield);
                }
                self.entered_together(&cards);
            }
            W4cCtypeVote::GraceOrCondemnation => {
                let o = self.obj(item.source);
                let me = item.source_zcc.is_none_or(|z| z == o.zcc).then_some(item.source);
                let doomed: Vec<ObjId> = self
                    .battlefield
                    .iter()
                    .copied()
                    .filter(|&x| Some(x) != me && self.types_of(x).creature)
                    .collect();
                for x in doomed {
                    self.destroy(x);
                }
            }
            W4cCtypeVote::CreatureToTrap => {
                for (x, n) in self.w4cct_tally(&b.objects) {
                    if !self.cant_have_counters(x) {
                        let q = self.obj(x).controller;
                        let n = n as i32 * self.doubling(q);
                        self.obj_mut(x).stun += n;
                        self.counters_placed(q, n);
                        self.counter_put_on(x);
                    }
                    self.become_tapped(x);
                }
            }
            W4cCtypeVote::PermanentToExile => {
                for x in self.w4cct_most_voted(&b.objects, Zone::Battlefield) {
                    self.move_to(x, Zone::Exile);
                }
            }
            W4cCtypeVote::CardInYourGraveyard => {
                for x in self.w4cct_most_voted(&b.objects, Zone::Graveyard) {
                    self.move_to(x, Zone::Hand);
                }
            }
            W4cCtypeVote::FellowshipOrAid if !b.giving => {
                // "Starting with the player whose turn it is", one creature per fellowship vote.
                b.giving = true;
                b.left = self.apnap().filter(|q| b.words[0].contains(q)).collect();
                self.w4cct.ballot = Some(b);
                self.w4cct_continue(item, legal);
            }
            W4cCtypeVote::FellowshipOrAid => {
                for (x, _) in self.w4cct_tally(&b.objects) {
                    self.lppd_give_control(x, p); // game/lp_pd.rs
                    let e = (x, self.obj(x).zcc);
                    self.w4cct.on = true;
                    if !self.w4cct.spares_owner.contains(&e) {
                        self.w4cct.spares_owner.push(e);
                    }
                }
                for _ in 0..b.words[1].len() {
                    for x in self.creatures(p).collect::<Vec<_>>() {
                        self.add_counters(x, 1);
                    }
                }
            }
            W4cCtypeVote::ReturnOrEmbark => {
                let what = if first_wins {
                    Each::ReturnTwo
                } else {
                    Each::MayDrawSeven
                };
                let who = self.apnap().collect();
                self.w4cct_each_of(item, what, who);
            }
            W4cCtypeVote::PastOrPresent => {
                // "Milled this way" finds a card in whatever public zone it went to (CR 701.17c).
                let milled = self.mill(p, b.words[0].len());
                let total: i32 = milled
                    .into_iter()
                    .filter(|&c| !matches!(self.obj(c).zone, Zone::Library | Zone::Hand))
                    .map(|c| self.def_of(c).cost.mana_value() as i32)
                    .sum();
                if total > 0 {
                    for q in self.opponents(p) {
                        self.deal_damage(item.source, Target::Player(q), total);
                    }
                }
                let play = LpPbEffect::ExileTopPlayableUntilYourNextTurn {
                    creature_subtype: None,
                };
                for _ in 0..b.words[1].len() {
                    self.run_effect(item, legal, Effect::LaneLpPb(play));
                }
            }
            W4cCtypeVote::InnocentOrGuilty => {
                if b.words[1].len() > b.words[0].len() {
                    self.w4cct_exiled_to_bottom(item);
                }
            }
            W4cCtypeVote::UpToOneCreature if b.objects.is_empty() => {
                for q in self.apnap().collect::<Vec<_>>() {
                    self.draw(q);
                }
            }
            W4cCtypeVote::UpToOneCreature => {
                for x in self.w4cct_most_voted(&b.objects, Zone::Battlefield) {
                    self.destroy(x);
                }
            }
        }
    }

    /// Trial of a Time Lord: "the owner of each card exiled with this Saga puts that card on the
    /// bottom of their library". They no longer come back when the Saga leaves; if it already left,
    /// they already did.
    fn w4cct_exiled_to_bottom(&mut self, item: &StackItem) {
        let src = item.source;
        let zcc = item.source_zcc.unwrap_or(self.obj(src).zcc);
        let cards: Vec<ObjId> = self
            .links
            .iter()
            .filter(|l| l.0 == src && l.1 == zcc && self.obj(l.2).zone == Zone::Exile)
            .map(|l| l.2)
            .collect();
        self.links.retain(|l| !(l.0 == src && l.1 == zcc));
        for q in self.apnap().collect::<Vec<_>>() {
            let mut theirs: Vec<ObjId> = cards
                .iter()
                .copied()
                .filter(|&c| self.obj(c).owner == q)
                .collect();
            for &c in &theirs {
                self.put_on_bottom(c);
            }
            theirs.retain(|&c| self.obj(c).zone == Zone::Library);
            if theirs.len() > 1 {
                self.w4cct.to_bottom.push((q, theirs)); // in any order (CR 401.4)
            }
        }
        if !self.w4cct.to_bottom.is_empty() {
            self.w4cct_queue_continue();
        }
    }

    /// The permanents or cards with the most votes or tied for most, those still where they were, in
    /// `zone`.
    /// One that has gone keeps its votes, so the next one down doesn't move up.
    fn w4cct_most_voted(&self, votes: &[(ObjId, u32)], zone: Zone) -> Vec<ObjId> {
        let count = |v: &(ObjId, u32)| votes.iter().filter(|w| *w == v).count();
        let most = votes.iter().map(count).max().unwrap_or(0);
        let mut out = Vec::new();
        for v in votes {
            // Any zone change raises the count.
            let o = self.obj(v.0);
            let here = o.zone == zone && o.zcc == v.1;
            if here && count(v) == most && !out.contains(&v.0) {
                out.push(v.0);
            }
        }
        out
    }

    /// Each permanent voted for that's still there, with its votes.
    fn w4cct_tally(&self, votes: &[(ObjId, u32)]) -> Vec<(ObjId, usize)> {
        let mut out: Vec<(ObjId, usize)> = Vec::new();
        for &(x, zcc) in votes {
            let o = self.obj(x);
            if o.zone != Zone::Battlefield || o.zcc != zcc {
                continue;
            }
            match out.iter_mut().find(|e| e.0 == x) {
                Some(e) => e.1 += 1,
                None => out.push((x, 1)),
            }
        }
        out
    }

    pub(super) fn w4cct_legal(&self, d: &Decision) -> Vec<Action> {
        let picks = |v: &[ObjId]| -> Vec<Action> {
            let picks = v.iter().copied().map(Action::Pick);
            picks.chain([Action::No]).collect()
        };
        match d {
            Decision::W4cCtypeVoteUpToOneCreature { from, .. } => picks(from),
            Decision::W4cCtypeReturnFromGraveyard { .. } => self
                .pending
                .player()
                .map_or(vec![Action::No], |q| picks(&self.players[q].graveyard)),
            Decision::W4cCtypeMayScry { .. } | Decision::W4cCtypeMayDiscardHandDrawSeven { .. } => {
                vec![Action::Yes, Action::No]
            }
            Decision::W4cCtypeCardType { .. } => (0..5).map(Action::Mode).collect(),
            Decision::W4cCtypeVotePermanent { from, .. }
            | Decision::W4cCtypeVoteCardInGraveyard { from, .. }
            | Decision::W4cCtypeGiveCreature { from } => from.iter().copied().map(Action::Pick).collect(),
            _ => vec![Action::Mode(0), Action::Mode(1)],
        }
    }

    /// `p` answered one of this lane's decisions (all but `W4cCtypeCardType`).
    pub(super) fn w4cct_decide(&mut self, p: PlayerId, d: Decision, a: Action) {
        match (d, a) {
            (Decision::W4cCtypeVoteUpToOneCreature { .. }, Action::No) => {
                // No vote for a choice; the others only learn it at the reveal.
                self.mpmd_voted(p, SecretChoice::Word(NO_CREATURE));
            }
            (Decision::W4cCtypeReturnFromGraveyard { source, left }, Action::Pick(c)) => {
                self.move_to(c, Zone::Hand);
                if left > 1 && !self.players[p].graveyard.is_empty() {
                    let left = left - 1;
                    self.ask(p, Decision::W4cCtypeReturnFromGraveyard { source, left });
                }
            }
            (Decision::W4cCtypeMayScry { n, .. }, Action::Yes) => self.scry_now(p, n),
            (Decision::W4cCtypeMayDiscardHandDrawSeven { .. }, Action::Yes) => {
                if let Some(e) = self.w4cct.each.as_mut() {
                    e.yes.push(p);
                }
            }
            (_, Action::Pick(c)) => {
                let zcc = self.obj(c).zcc;
                let Some(b) = self.w4cct.ballot.as_mut() else {
                    return;
                };
                b.objects.push((c, zcc));
                let (secret, giving) = (b.kind.secret(), b.giving);
                if !giving {
                    self.w4cct_voted(p, SecretChoice::Object(c));
                    if secret {
                        self.mpmd_voted(p, SecretChoice::Object(c));
                    }
                }
            }
            (_, Action::Mode(m)) => {
                let Some(b) = self.w4cct.ballot.as_mut() else {
                    return;
                };
                b.words[usize::from(m == 1)].push(p);
                let (secret, word) = (b.kind.secret(), b.kind.words()[usize::from(m == 1)]);
                self.w4cct_voted(p, SecretChoice::Word(word));
                if secret {
                    self.mpmd_voted(p, SecretChoice::Word(word));
                }
            }
            _ => {}
        }
    }

    /// Players left the game: a vote ends with its caster, whose spell or ability left with them
    /// (CR 800.4a). A secret one closes unrevealed.
    pub(super) fn w4cct_left(&mut self, who: &[PlayerId]) {
        self.w4cct.each.take_if(|e| who.contains(&e.caster));
        if let Some(b) = self.w4cct.ballot.take_if(|b| who.contains(&b.caster)) {
            if b.kind.secret() {
                self.mpmd_close(); // game/mp_md.rs
            }
            self.w4cct.votes.clear(); // players never finished voting
        }
    }

    /// The secret votes of players other than `viewer`, which they can't know, become random ones that
    /// player could have cast (`Game::determinize`, for search). Uses random numbers of its own, so the
    /// game's stay as they were. Only for this lane's votes.
    pub(super) fn w4cct_guess_votes(&mut self, viewer: PlayerId, seed: u64) {
        let (Some(vote), Some(b)) = (self.mpmd.vote.as_ref(), self.w4cct.ballot.as_ref()) else {
            return;
        };
        if b.source != vote.source || b.giving || !b.kind.secret() {
            return;
        }
        let (source, kind) = (b.source, b.kind);
        let mut options: Vec<SecretChoice> = if kind == W4cCtypeVote::FellowshipOrAid {
            kind.words().map(SecretChoice::Word).to_vec()
        } else {
            let from = self.w4cct_candidates(b.caster, kind);
            from.into_iter().map(SecretChoice::Object).collect()
        };
        if kind == W4cCtypeVote::UpToOneCreature {
            options.push(SecretChoice::Word(NO_CREATURE));
        }
        if options.is_empty() {
            return; // all that was voted for has left the game
        }
        let mut rng = Rng::new(seed ^ 0x5EC2_E7BA_1107);
        let mut choices = vote.choices.clone();
        for e in choices.iter_mut().filter(|e| e.0 != viewer) {
            e.1 = options[rng.below(options.len())];
        }
        // The same votes in each of the three places that keep them.
        let mut words = [Vec::new(), Vec::new()];
        let mut objects = Vec::new();
        for &(q, c) in &choices {
            match c {
                SecretChoice::Object(x) => {
                    let mine = b.objects.iter().find(|e| q == viewer && e.0 == x);
                    objects.push(mine.copied().unwrap_or((x, self.obj(x).zcc)));
                }
                SecretChoice::Word(w) => {
                    if let Some(i) = kind.words().iter().position(|&x| x == w) {
                        words[i].push(q);
                    }
                }
                _ => {}
            }
        }
        if self.w4cct.on {
            self.w4cct.votes.retain(|v| v.0 != source);
            for &(q, c) in choices.iter().filter(|e| e.1 != SecretChoice::Word(NO_CREATURE)) {
                self.w4cct.votes.push((source, q, c));
            }
        }
        if let Some(b) = self.w4cct.ballot.as_mut() {
            (b.words, b.objects) = (words, objects);
        }
        if let Some(v) = self.mpmd.vote.as_mut() {
            v.choices = choices;
        }
    }

    /// The question being asked is over without an answer; the game goes on.
    fn w4cct_question_gone(&mut self) {
        self.decision = None;
        if self.resolving.is_some() {
            self.continue_resolving();
        }
        if let Some(q) = self.pending.player() {
            if self.has_left(q) {
                self.give_priority(q); // on to the next player, as `after_concede`
            }
        }
    }

    /// After a concession, with the vote still going on: what left the game with that player can't be
    /// voted for, or given, any more (CR 800.4a), and a permanent that went back to its owner may
    /// count now. A question with nothing left to name goes.
    fn w4cct_options_left(&mut self) {
        let (Some(q), Some(b)) = (self.pending.player(), self.w4cct.ballot.as_ref()) else {
            return;
        };
        let now: Vec<ObjId> = if b.giving {
            self.creatures(q).collect()
        } else {
            self.w4cct_candidates(b.caster, b.kind)
        };
        let gone = now.is_empty();
        match self.decision.as_mut() {
            Some(
                Decision::W4cCtypeVotePermanent { from, .. }
                | Decision::W4cCtypeVoteUpToOneCreature { from, .. }
                | Decision::W4cCtypeGiveCreature { from },
            ) => *from = now,
            _ => return,
        }
        if gone {
            self.w4cct_question_gone();
        }
    }

    /// After a concession: another player is still being asked about a vote that ended with its
    /// caster. The question goes, and the game goes on.
    pub(super) fn w4cct_vote_dropped(&mut self) {
        if self.w4cct.ballot.is_some() {
            return self.w4cct_options_left();
        }
        let ours = matches!(
            self.decision,
            Some(
                Decision::W4cCtypeVoteDenialOrDuplication { .. }
                    | Decision::W4cCtypeVoteGraceOrCondemnation { .. }
                    | Decision::W4cCtypeVoteTimeOrKnowledge { .. }
                    | Decision::W4cCtypeVoteFellowshipOrAid { .. }
                    | Decision::W4cCtypeVotePermanent { .. }
                    | Decision::W4cCtypeGiveCreature { .. }
                    | Decision::W4cCtypeVoteReturnOrEmbark { .. }
                    | Decision::W4cCtypeVotePastOrPresent { .. }
                    | Decision::W4cCtypeVoteInnocentOrGuilty { .. }
                    | Decision::W4cCtypeVoteUpToOneCreature { .. }
                    | Decision::W4cCtypeVoteCardInGraveyard { .. }
                    | Decision::W4cCtypeMayScry { .. }
                    | Decision::W4cCtypeReturnFromGraveyard { .. }
                    | Decision::W4cCtypeMayDiscardHandDrawSeven { .. }
            )
        );
        if !ours || self.w4cct.each.is_some() {
            return;
        }
        if let Some(r) = self.resolving.as_mut() {
            r.remaining.clear();
        }
        self.w4cct_question_gone();
    }

    // ---- "that ability triggers an additional time" ----

    /// The trigger just created, `src`'s number `n`, isn't an ability `src` itself has: it's delayed
    /// or reflexive (CR 603.7, 603.12, 603.2d), an emblem's, or granted to another object. Called
    /// where the engine creates it. The mark is on the card's trigger number, not on the
    /// `StackItem`: a number is only ever the one or the other. Not for an ability printed on the
    /// card that the engine merely fires from its own hook (Share the Spoils' "When they do").
    #[inline]
    pub(super) fn w4cct_apart(&mut self, src: ObjId, n: usize) {
        if self.w4cct.on {
            let e = (self.obj(src).def, n);
            if !self.w4cct.apart.contains(&e) {
                self.w4cct.apart.push(e);
            }
        }
    }

    /// Whether `src`'s trigger `n` has been marked by [`Game::w4cct_apart`] (for tests).
    pub fn w4c_ctype_is_apart(&self, src: ObjId, n: usize) -> bool {
        self.w4cct.apart.contains(&(self.obj(src).def, n))
    }

    /// The triggers waiting since `from` were caused by a creature attacking.
    #[inline]
    pub(super) fn w4cct_attacking(&mut self, from: usize) {
        if self.w4cct.on && from < self.triggered.len() {
            self.w4cct.attack_ranges.push((from, self.triggered.len()));
        }
    }

    /// `id` is about to leave the battlefield.
    pub(super) fn w4cct_leaving(&mut self, id: ObjId) {
        let n = self.w4cct_doublers_of(id);
        if n > 0 {
            let q = self.obj(id).controller;
            self.w4cct.left.push((id, q, n));
        }
        if let Some(d) = self.def_of(id).lp_pb.w4c_ctype.doubles {
            if !self.lost_abilities(id) {
                self.w4cct.left_doublers.push((self.obj(id).controller, d));
            }
        }
    }

    /// How many doublers cover any triggered ability of the permanent `x`, those that left at the
    /// same time as `x` is leaving included.
    fn w4cct_doublers_of(&self, x: ObjId) -> usize {
        let p = self.obj(x).controller;
        let covers = |d: W4cCtypeDoubler| {
            let t = self.types_of(x);
            match d {
                W4cCtypeDoubler::LegendaryCreature => t.legendary && t.creature,
                W4cCtypeDoubler::SubtypeCreature(s) => t.creature && self.has_subtype(x, s),
                W4cCtypeDoubler::CreatureAttacking => false,
            }
        };
        let here = self.permanents(p).filter(|&d| {
            let doubles = self.def_of(d).lp_pb.w4c_ctype.doubles;
            doubles.is_some_and(covers) && !self.lost_abilities(d)
        });
        let left = self.w4cct.left_doublers.iter();
        here.count() + left.filter(|e| e.0 == p && covers(e.1)).count()
    }

    /// The waiting triggers `from..to` (each looked at once, without other doublers' copies made
    /// while looking) trigger again, once for each doubler of this lane.
    pub(super) fn w4cct_double(&mut self, from: usize, to: usize) {
        self.w4cct.new_event(); // what's still here didn't leave with them
        let isshins: Vec<PlayerId> = self
            .battlefield
            .iter()
            .copied()
            .filter(|&d| {
                let e = &self.def_of(d).lp_pb.w4c_ctype;
                e.doubles == Some(W4cCtypeDoubler::CreatureAttacking) && !self.lost_abilities(d)
            })
            .map(|d| self.obj(d).controller)
            .collect();
        for i in from..to.min(self.triggered.len()) {
            let item = self.triggered[i].clone();
            let c = item.controller;
            let Some(x) = self.w4cct_ability_of(&item) else {
                continue;
            };
            let here = self.obj(x).zone == Zone::Battlefield;
            let mine = here && self.obj(x).controller == c;
            let mut n = 0;
            if mine && self.w4cct.attack_ranges.iter().any(|&(a, b)| a <= i && i < b) {
                n += isshins.iter().filter(|&&q| q == c).count();
            }
            if mine {
                n += self.w4cct_doublers_of(x);
            } else if !here {
                let e = self.w4cct.left.iter().rev().find(|e| e.0 == x && e.1 == c);
                n += e.map_or(0, |e| e.2);
            }
            for _ in 0..n {
                self.triggered.push(item.clone());
            }
        }
        self.triggered_scanned = self.triggered.len();
        self.w4cct.triggers_cleared();
    }

    /// The object whose own triggered ability `t` is: its source, or the creature an effect gave
    /// "whenever this creature attacks" to. `None` for a delayed or reflexive trigger (CR 603.2d),
    /// an emblem's, a dungeon's, the Ring's, the monarch's or the initiative's.
    fn w4cct_ability_of(&self, t: &StackItem) -> Option<ObjId> {
        let n = match t.kind {
            StackKind::Trigger(n) => n,
            StackKind::Ward { .. }
            | StackKind::WardLife { .. }
            | StackKind::WardDiscard { .. }
            | StackKind::WardSacrifice { .. }
            | StackKind::Offspring
            | StackKind::SacrificeWhenTargeted { .. }
            | StackKind::Undying
            | StackKind::UpkeepTokenCopy { .. }
            | StackKind::Myriad => return Some(t.source),
            _ => return None,
        };
        if self.w4c_ctype_is_apart(t.source, n) {
            return None;
        }
        let d = self.def_of(t.source);
        let when = d.triggers.get(n).map(|tr| tr.when);
        if let Some(c) = t.extra {
            let granted = when == Some(When::OtherCreatureAttacksGranted)
                || self
                    .granted_attack
                    .iter()
                    .any(|e| e.0 == c && e.2 == t.source && e.3 == n && e.4 == self.turn);
            if granted {
                return Some(c);
            }
        }
        if d.lp_pa.grants_dethrone_trigger == Some(n) {
            // Marchesa: the attacking creature's own ability.
            return t.targets.iter().find_map(|c| match *c {
                Chosen::Object(x, _) => Some(x),
                _ => None,
            });
        }
        Some(t.source)
    }
}
