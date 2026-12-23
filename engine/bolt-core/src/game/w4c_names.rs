//! Push 4 core piece names: what a permanent is called and what creature type it has because of an
//! effect: The Curse of Fenric (game/w4c_fenric.rs), Witness Protection and Psychic Paper.
//!
//! Each effect on a permanent is a [`Mark`], in timestamp order. `Game::w4c_fenric_again` makes the
//! permanent's form (core lane C's "gained" forms, game/w3c_c.rs) from what it is as a card or copy
//! with its marks in that order, so everything that reads `def_of` sees the name, and copies don't
//! have it (CR 707.2). The marks of an attached permanent last while it's attached and has its
//! abilities: [`Game::w4c_names_sync`] compares them with the battlefield before each effect and each
//! check of state-based actions, and a permanent that leaves takes its marks along at once.
//!
//! Psychic Paper's choice ("as this Equipment becomes attached") is asked before anyone gets priority,
//! as other "as this enters" choices are: a creature card name (`Decision::PickOneOf` among cards, as
//! Phyrexian Revoker), then a creature type (`Decision::ChooseCreatureType`). Until it's answered the
//! creature keeps its own name.

use super::*;

/// How a permanent names what it's attached to (`CardDef::zones.w4c_names`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W4cNames {
    #[default]
    None,
    /// "Is a ... Citizen creature ... named Legitimate Businessperson" (Witness Protection). The
    /// colors, base power and toughness and the lost abilities are its `Static`.
    Businessperson,
    /// "Its name and creature type are the last chosen name and creature type" (Psychic Paper).
    Chosen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Fenric,
    Businessperson,
    Chosen,
}

/// One effect that names the permanent `id`.
#[derive(Clone, Debug)]
struct Mark {
    id: ObjId,
    zcc: u32,
    kind: Kind,
    /// The attached permanent it comes from; `None`: for as long as `id` stays.
    by: Option<(ObjId, u32)>,
    name: String,
    /// The creature type it has.
    sub: String,
    /// How many "becomes a [subtype] creature" effects (`TypeChange::creature_form`) came before it.
    forms: usize,
}

/// The last choice for a Psychic Paper: (it, its zcc), what it was attached to, the name and the type.
#[derive(Clone, Debug)]
struct Choice {
    by: (ObjId, u32),
    host: (ObjId, u32),
    name: String,
    sub: String,
}

/// The choice being made; `then` gets priority afterwards.
#[derive(Clone, Debug)]
struct Asking {
    by: (ObjId, u32),
    host: (ObjId, u32),
    name: String,
    then: PlayerId,
}

/// The lane's state. Empty in a game without its cards.
#[derive(Clone, Debug, Default)]
pub struct W4cNamesState {
    /// A card with `W4cNames` is in the game.
    pub watch: bool,
    marks: Vec<Mark>,
    choices: Vec<Choice>,
    asking: Option<Asking>,
    /// What a marked permanent is while it's face down.
    down: Vec<(ObjId, u32, Arc<CardDef>)>,
}

/// `d` with the effects of these marks, the oldest first.
fn dress(d: &mut CardDef, marks: &[Mark]) {
    for m in marks {
        d.name.clone_from(&m.name);
        d.changeling = false;
        if m.kind == Kind::Chosen {
            d.subtypes.retain(|s| NONCREATURE_SUBTYPES.contains(&s.as_str()));
        } else {
            // "It loses all other card types"; supertypes stay (CR 205.1b).
            d.types = Types {
                creature: true,
                legendary: d.types.legendary || m.kind == Kind::Fenric,
                basic: d.types.basic,
                snow: d.types.snow,
                ..Types::default()
            };
            d.subtypes.clear();
            d.creature_unless_devotion = None;
        }
        d.subtypes.push(m.sub.clone());
    }
}

impl Game {
    pub(super) fn w4c_names_note_def(&mut self, def: usize) {
        if self.defs[def].zones.w4c_names != W4cNames::None {
            self.w4c_names.watch = true;
        }
    }

    /// The marks on the permanent `id`, the oldest first.
    fn w4c_names_marks(&self, id: ObjId) -> impl DoubleEndedIterator<Item = &Mark> + '_ {
        let o = self.obj(id);
        let here = o.zone == Zone::Battlefield;
        self.w4c_names
            .marks
            .iter()
            .filter(move |m| here && m.id == id && m.zcc == o.zcc)
    }

    /// The name an effect gives the permanent `id`.
    pub(super) fn w4c_names_name(&self, id: ObjId) -> Option<&str> {
        self.w4c_names_marks(id).next_back().map(|m| m.name.as_str())
    }

    /// Whether an effect made the permanent `id` Fenric, who is legendary under any later name too.
    pub(super) fn w4c_names_legendary(&self, id: ObjId) -> bool {
        self.w4c_names_marks(id).any(|m| m.kind == Kind::Fenric)
    }

    fn w4c_names_forms(&self, id: ObjId) -> usize {
        self.type_changes(id)
            .filter(|c| c.creature_form.is_some())
            .count()
    }

    /// The one creature type an effect here leaves the permanent `id`, or a later "becomes a [subtype]
    /// creature" (Oko).
    pub(super) fn w4c_names_type(&self, id: ObjId) -> Option<&str> {
        let m = self.w4c_names_marks(id).next_back()?;
        if m.kind == Kind::Fenric || self.w4c_names_forms(id) > m.forms {
            return self.type_changes(id).filter_map(|c| c.creature_form).last();
        }
        Some(&m.sub)
    }

    /// Whether `id` became a creature with a base power and toughness (Fenric, Oko's Elk) after
    /// Witness Protection was attached to it, so those apply instead of 1/1 (CR 613.7).
    pub(super) fn w4c_names_later_pt(&self, id: ObjId) -> bool {
        self.w4c_names_marks(id)
            .any(|m| m.kind == Kind::Businessperson && self.w4c_names_forms(id) > m.forms)
    }

    /// What `id`, face down, is with its marks.
    pub(super) fn w4c_names_face_down(&self, id: ObjId) -> Option<&CardDef> {
        let zcc = self.obj(id).zcc;
        let down = self.w4c_names.down.iter().find(|e| e.0 == id && e.1 == zcc);
        down.map(|e| &*e.2)
    }

    pub(super) fn w4c_names_become_fenric(&mut self, id: ObjId) {
        self.w4c_names
            .marks
            .retain(|m| m.id != id || m.kind != Kind::Fenric);
        let name = w4c_fenric::FENRIC.to_string();
        self.w4c_names_mark(id, Kind::Fenric, None, name, "Horror".to_string());
    }

    fn w4c_names_mark(&mut self, id: ObjId, kind: Kind, by: Option<(ObjId, u32)>, name: String, sub: String) {
        let (zcc, forms) = (self.obj(id).zcc, self.w4c_names_forms(id));
        self.w4c_names.marks.push(Mark {
            id,
            zcc,
            kind,
            by,
            name,
            sub,
            forms,
        });
        self.w4c_fenric.on = true;
        self.w4c_fenric_again(id);
    }

    /// The marks on `id` changed, or what's under them did (it became a copy, or stopped being one).
    pub(super) fn w4c_fenric_again(&mut self, id: ObjId) {
        let (zone, zcc) = (self.obj(id).zone, self.obj(id).zcc);
        if zone != Zone::Battlefield {
            return;
        }
        let marks: Vec<Mark> = self.w4c_names_marks(id).cloned().collect();
        let known = self.w4c_names.down.iter().any(|e| e.0 == id);
        self.w4c_names.down.retain(|e| e.0 != id);
        if !marks.is_empty() {
            self.w3cc_show_changed(id, &|d| dress(d, &marks));
            let mut down = self.face_down_def_of(id).clone();
            dress(&mut down, &marks);
            self.w4c_names.down.push((id, zcc, Arc::new(down)));
        } else if known {
            self.w3cc_show_unchanged(id);
        } else {
            return; // never marked
        }
        self.resync_static_source(id);
    }

    /// `id` has left the battlefield: it's itself again, and so is what it named.
    pub(super) fn w4c_fenric_left(&mut self, id: ObjId) {
        if self.w4c_names.marks.iter().any(|m| m.id == id) {
            self.w4c_names.marks.retain(|m| m.id != id);
            self.w4c_names.down.retain(|e| e.0 != id);
            self.w3cc_show_unchanged(id);
        }
        self.w4c_names_end(|_, m| m.by.is_some_and(|b| b.0 == id));
    }

    /// Ends the marks `done` picks.
    fn w4c_names_end(&mut self, done: impl Fn(&Game, &Mark) -> bool) {
        let (ended, kept): (Vec<Mark>, Vec<Mark>) = std::mem::take(&mut self.w4c_names.marks)
            .into_iter()
            .partition(|m| done(self, m));
        self.w4c_names.marks = kept;
        for m in ended {
            self.w4c_fenric_again(m.id);
        }
    }

    /// Whether the attached permanent a mark comes from is still attached there, with its ability.
    fn w4c_names_ended(&self, m: &Mark) -> bool {
        let Some((a, zcc)) = m.by else {
            return false;
        };
        let (o, h) = (self.obj(a), self.obj(m.id));
        let attached = o.zone == Zone::Battlefield
            && o.zcc == zcc
            && o.attached_to == Some((m.id, m.zcc))
            && h.zone == Zone::Battlefield
            && h.zcc == m.zcc;
        !attached || self.def_of(a).zones.w4c_names == W4cNames::None || self.lost_abilities(a)
    }

    /// The permanents that name what they're attached to and have no mark there yet: each with its zcc
    /// and what it's attached to.
    fn w4c_names_unmarked(&self) -> Vec<(ObjId, u32, W4cNames, (ObjId, u32))> {
        let mut v = Vec::new();
        for &a in &self.battlefield {
            let kind = self.def_of(a).zones.w4c_names;
            if kind == W4cNames::None || self.lost_abilities(a) {
                continue;
            }
            let zcc = self.obj(a).zcc;
            let Some(host) = self.obj(a).attached_to else {
                continue;
            };
            let h = self.obj(host.0);
            let here = h.zone == Zone::Battlefield && h.zcc == host.1 && !self.phased_out_now(host.0);
            if here && !self.w4c_names.marks.iter().any(|m| m.by == Some((a, zcc))) {
                v.push((a, zcc, kind, host));
            }
        }
        v
    }

    /// Brings the marks in line with what's attached now.
    pub(super) fn w4c_names_sync(&mut self) {
        if self.w4c_names.marks.iter().any(|m| self.w4c_names_ended(m)) {
            self.w4c_names_end(Game::w4c_names_ended);
        }
        for (a, zcc, kind, host) in self.w4c_names_unmarked() {
            let by = (a, zcc);
            if kind == W4cNames::Businessperson {
                let (name, sub) = ("Legitimate Businessperson".to_string(), "Citizen".to_string());
                self.w4c_names_mark(host.0, Kind::Businessperson, Some(by), name, sub);
                continue;
            }
            // Attached all along, but phased out or without its ability for a while.
            let choices = self.w4c_names.choices.iter();
            let chosen = choices.filter(|c| c.by == by && c.host == host).last().cloned();
            if let Some(c) = chosen {
                self.w4c_names_mark(host.0, Kind::Chosen, Some(by), c.name, c.sub);
            }
        }
    }

    /// Before `p` gets priority: asks for the name of what a Psychic Paper has become attached to.
    /// True if asked.
    pub(super) fn w4c_names_before_priority(&mut self, p: PlayerId) -> bool {
        if self.is_over() {
            return false;
        }
        self.w4c_names_sync();
        for (a, zcc, _, host) in self.w4c_names_unmarked() {
            let q = self.obj(a).controller;
            let cards = self.w4c_names_cards(q);
            if cards.is_empty() {
                continue;
            }
            self.w4c_names.asking = Some(Asking {
                by: (a, zcc),
                host,
                name: String::new(),
                then: p,
            });
            let to_hand = false;
            self.ask(q, Decision::PickOneOf { cards, to_hand });
            if self.decision.is_some() {
                return true;
            }
            self.w4c_names.asking = None;
        }
        false
    }

    /// The name on the card `c`, whatever it is now.
    fn w4c_names_card(&self, c: ObjId) -> &CardDef {
        let o = self.obj(c);
        &self.defs[o.printed_def.unwrap_or(o.def)]
    }

    /// The creature cards `q` may name, one for each name: those everyone sees on the battlefield, in
    /// the command zone and in graveyards. With none there, `q`'s own.
    fn w4c_names_cards(&self, q: PlayerId) -> Vec<ObjId> {
        let graveyards = self.players.iter().flat_map(|pl| pl.graveyard.iter());
        let seen: Vec<ObjId> = self
            .battlefield
            .iter()
            .chain(&self.command)
            .chain(graveyards)
            .copied()
            .collect();
        let hand = self.players[q].hand.iter();
        let own: Vec<ObjId> = hand.chain(&self.players[q].library).copied().collect();
        for list in [seen, own] {
            let mut names: Vec<&str> = Vec::new();
            let mut cards = Vec::new();
            for c in list {
                let d = self.w4c_names_card(c);
                let name = d.name.as_str();
                let card = !self.is_token(c) && !self.obj(c).face_down;
                if card && d.types.creature && !names.contains(&name) {
                    names.push(name);
                    cards.push(c);
                }
            }
            if !cards.is_empty() {
                return cards;
            }
        }
        Vec::new()
    }

    /// Whether a Psychic Paper's choice is being made.
    pub(super) fn w4c_names_asking(&self) -> bool {
        self.w4c_names.asking.is_some()
    }

    /// The name on `c` was chosen; the creature type is next: one on that card, or one the player's own
    /// creatures have.
    pub(super) fn w4c_names_picked(&mut self, c: ObjId) {
        let d = self.w4c_names_card(c);
        let (name, mut options) = (d.name.clone(), d.subtypes.clone());
        let Some(asking) = self.w4c_names.asking.as_mut() else {
            return;
        };
        asking.name = name;
        let (card, then) = (asking.by.0, asking.then);
        let q = self.obj(card).controller;
        for t in self.creature_types_known_to(q) {
            if !options.contains(&t) {
                options.push(t);
            }
        }
        options.retain(|s| !NONCREATURE_SUBTYPES.contains(&s.as_str()));
        if options.is_empty() {
            options.push("Human".to_string()); // no creature type in sight
        }
        options.truncate(64);
        self.ask(q, Decision::ChooseCreatureType { card, options });
        if self.decision.is_none() {
            self.w4c_names.asking = None;
            self.give_priority(then);
        }
    }

    /// The creature type was chosen too: the Paper has both now.
    pub(super) fn w4c_names_type_picked(&mut self, sub: String) {
        let Some(asking) = self.w4c_names.asking.take() else {
            return;
        };
        self.w4c_names.choices.retain(|c| c.by.0 != asking.by.0);
        self.w4c_names.choices.push(Choice {
            by: asking.by,
            host: asking.host,
            name: asking.name,
            sub,
        });
        self.w4c_names_sync();
        self.give_priority(asking.then);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const HERO: usize = 2; // a legendary Human, 2/3
    const QUEEN: usize = 3; // a legendary Elf, 3/2
    const GOLEM: usize = 4; // an artifact creature, 3/3, flying
    const PAPER: usize = 5;
    const WITNESS: usize = 6;

    const LB: &str = "Legitimate Businessperson";

    /// Four seats at seat 0's first main phase on turn 3, each with a library of lands.
    fn game() -> Game {
        let creature = |name: &str, p, t, k, sub: &str| {
            let mut d = CardDef::creature(name, "{1}{W}", p, t, k);
            d.subtypes = vec![sub.to_string()];
            d
        };
        let k = Keywords::NONE;
        let mut hero = creature("Hero", 2, 3, k, "Human");
        hero.types.legendary = true;
        let mut queen = creature("Queen", 3, 2, k, "Elf");
        queen.types.legendary = true;
        let mut golem = creature("Golem", 3, 3, Keywords::FLYING, "Golem");
        golem.types.artifact = true;
        let mut paper = creature("Paper", 0, 0, k, "Equipment");
        paper.types = Types {
            artifact: true,
            ..Types::default()
        };
        paper.zones.w4c_names = W4cNames::Chosen;
        let mut witness = creature("Witness", 0, 0, k, "Aura");
        witness.types = Types {
            enchantment: true,
            ..Types::default()
        };
        witness.aura = true;
        witness.spell = Some(Ability::new(vec![Filter::CREATURE], vec![]));
        witness.zones.w4c_names = W4cNames::Businessperson;
        witness.statics.push(Static {
            subtype: None,
            lose_abilities: true,
            base_pt: Some((1, 1)),
            protection: [false; 5],
            scale: None,
            scope: Scope::Attached,
            your_turn_only: false,
            condition: None,
            power: 0,
            toughness: 0,
            keywords: k,
            set_colors: Some([true, false, false, false, true]),
            becomes_land: false,
        });
        let land = CardDef::basic_land("Plains", crate::Color::White);
        let bear = creature("Bear", 2, 2, k, "Bear");
        let defs = Arc::new(vec![land, bear, hero, queen, golem, paper, witness]);
        let deck = [LAND; 40];
        let decks: Vec<&[usize]> = vec![&deck; 4];
        let cmd: Vec<&[usize]> = vec![&[BEAR]; 4];
        let options = CommanderOptions {
            starting_life: 40,
            auto_command_zone: [false; MAX_SEATS],
        };
        let mut g = Game::new_commander_seats(defs, &decks, &cmd, options, 1, 0);
        g.auto_pass = false;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            act(&mut g, Action::PassPriority);
        }
        g
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn act(g: &mut Game, a: Action) {
        g.apply(a)
            .unwrap_or_else(|e| panic!("{e}; {:?} legal: {:?}", g.pending, g.legal_actions()));
    }

    /// `what` is attached to `host` now, and seat 0 is about to get priority.
    fn attach(g: &mut Game, what: ObjId, host: ObjId) {
        g.obj_mut(what).attached_to = Some((host, g.obj(host).zcc));
        g.give_priority(0);
    }

    /// Answers a Paper's two questions.
    fn choose(g: &mut Game, card: ObjId, sub: &str) {
        act(g, Action::Pick(card));
        let n = g.creature_type_options().iter().position(|s| s == sub);
        act(g, Action::Mode(n.expect("the type is offered") as u8));
    }

    fn fenric(g: &mut Game, id: ObjId) {
        let item = StackItem {
            targets: vec![Chosen::Object(id, g.obj(id).zcc)],
            ..Game::casting(id, 0)
        };
        let e = w4c_fenric::W4cFenricEffect::BecomeFenric { slot: 0 };
        g.run_effect(&item, &[true], Effect::LaneW4cFenric(e));
    }

    #[test]
    fn a_paper_gives_the_chosen_name_and_type() {
        let mut g = game();
        let golem = put(&mut g, 0, GOLEM);
        let hero = put(&mut g, 2, HERO);
        let paper = put(&mut g, 1, PAPER);
        attach(&mut g, paper, golem);
        assert_eq!(g.pending, Pending::Decide(1), "its controller chooses");
        assert_eq!(g.name_of(golem), "Golem", "not before the choice");
        choose(&mut g, hero, "Human");
        assert_eq!(g.pending, Pending::Priority(0));
        assert_eq!(
            (g.name_of(golem), g.def_of(golem).name.as_str()),
            ("Hero", "Hero")
        );
        assert!(g.has_subtype(golem, "Human") && !g.has_subtype(golem, "Golem"));
        // Nothing else changes.
        assert_eq!((g.power(golem), g.toughness(golem)), (3, 3));
        assert!(g.keywords(golem).has(Keywords::FLYING));
        let t = g.types_of(golem);
        assert!(t.artifact && t.creature && !t.legendary);
        // Not asked again while it stays there.
        g.give_priority(0);
        assert_eq!(g.pending, Pending::Priority(0));
    }

    #[test]
    fn a_paper_that_moves_or_leaves_ends_the_name() {
        let mut g = game();
        let (bear, golem) = (put(&mut g, 0, BEAR), put(&mut g, 0, GOLEM));
        let (hero, queen) = (put(&mut g, 2, HERO), put(&mut g, 3, QUEEN));
        let paper = put(&mut g, 0, PAPER);
        attach(&mut g, paper, bear);
        choose(&mut g, hero, "Human");
        attach(&mut g, paper, golem);
        assert_eq!(g.name_of(bear), "Bear");
        assert!(g.has_subtype(bear, "Bear") && !g.has_subtype(bear, "Human"));
        choose(&mut g, queen, "Elf");
        assert_eq!((g.name_of(bear), g.name_of(golem)), ("Bear", "Queen"));
        assert!(g.has_subtype(golem, "Elf"));
        g.move_to(paper, Zone::Graveyard);
        assert_eq!(g.name_of(golem), "Golem", "at once");
        assert!(g.has_subtype(golem, "Golem") && !g.has_subtype(golem, "Elf"));
    }

    #[test]
    fn the_legend_rule_knows_two_papers() {
        let mut g = game();
        let (hero, queen) = (put(&mut g, 0, HERO), put(&mut g, 0, QUEEN));
        let theirs = put(&mut g, 2, HERO);
        let bear = put(&mut g, 3, BEAR);
        let (a, b) = (put(&mut g, 0, PAPER), put(&mut g, 0, PAPER));
        attach(&mut g, a, hero);
        choose(&mut g, bear, "Bear");
        assert_eq!(
            (g.obj(hero).zone, g.obj(queen).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
        attach(&mut g, b, queen);
        choose(&mut g, bear, "Bear");
        let left = [hero, queen]
            .iter()
            .filter(|&&x| g.obj(x).zone == Zone::Battlefield)
            .count();
        assert_eq!(left, 1, "both were legendary Bears of seat 0's");
        assert_eq!(
            (g.obj(theirs).zone, g.obj(bear).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
    }

    #[test]
    fn a_copy_of_a_renamed_creature_has_its_own_name() {
        for def in [PAPER, WITNESS] {
            let mut g = game();
            let golem = put(&mut g, 0, GOLEM);
            let hero = put(&mut g, 2, HERO);
            let a = put(&mut g, 0, def);
            attach(&mut g, a, golem);
            if def == PAPER {
                choose(&mut g, hero, "Human");
            }
            assert_ne!(g.name_of(golem), "Golem");
            let t = g.token_copy_of(3, golem).expect("a token");
            assert_eq!((g.name_of(t), g.power(t)), ("Golem", 3));
            assert!(g.has_subtype(t, "Golem") && g.types_of(t).artifact);
            assert!(g.keywords(t).has(Keywords::FLYING));
        }
    }

    #[test]
    fn a_witness_is_a_businessperson_while_its_attached() {
        let mut g = game();
        let golem = put(&mut g, 2, GOLEM);
        let w = put(&mut g, 0, WITNESS);
        attach(&mut g, w, golem);
        assert_eq!((g.name_of(golem), g.power(golem)), (LB, 1));
        assert!(g.has_subtype(golem, "Citizen") && !g.has_subtype(golem, "Golem"));
        assert!(!g.types_of(golem).artifact, "it loses all other card types");
        g.move_to(w, Zone::Graveyard);
        assert_eq!((g.name_of(golem), g.power(golem)), ("Golem", 3));
        assert!(g.types_of(golem).artifact && g.has_subtype(golem, "Golem"));
    }

    #[test]
    fn fenric_goes_into_witness_protection() {
        let mut g = game();
        let golem = put(&mut g, 2, GOLEM);
        fenric(&mut g, golem);
        let w = put(&mut g, 1, WITNESS);
        attach(&mut g, w, golem);
        assert_eq!((g.name_of(golem), g.power(golem), g.toughness(golem)), (LB, 1, 1));
        assert!(g.types_of(golem).legendary, "supertypes stay");
        assert!(g.has_subtype(golem, "Citizen") && !g.has_subtype(golem, "Horror"));
        g.move_to(w, Zone::Graveyard);
        assert_eq!((g.name_of(golem), g.power(golem)), ("Fenric", 6));
        assert!(g.has_subtype(golem, "Horror") && !g.has_subtype(golem, "Citizen"));
        g.move_to(golem, Zone::Graveyard);
        assert_eq!(g.def_of(golem).name, "Golem");
    }

    #[test]
    fn a_protected_witness_becomes_fenric() {
        let mut g = game();
        let golem = put(&mut g, 2, GOLEM);
        let w = put(&mut g, 1, WITNESS);
        attach(&mut g, w, golem);
        fenric(&mut g, golem);
        assert_eq!(
            (g.name_of(golem), g.power(golem), g.toughness(golem)),
            ("Fenric", 6, 6)
        );
        assert!(g.types_of(golem).legendary);
        assert!(g.has_subtype(golem, "Horror") && !g.has_subtype(golem, "Citizen"));
        assert_eq!(
            g.colors_of(golem),
            [true, false, false, false, true],
            "Fenric names no color"
        );
        assert!(!g.keywords(golem).has(Keywords::FLYING));
        g.move_to(w, Zone::Graveyard);
        assert_eq!((g.name_of(golem), g.power(golem)), ("Fenric", 6));
    }

    #[test]
    fn a_face_down_creature_is_named_too() {
        let mut g = game();
        let golem = put(&mut g, 2, GOLEM);
        g.obj_mut(golem).face_down = true;
        let w = put(&mut g, 0, WITNESS);
        attach(&mut g, w, golem);
        assert_eq!((g.name_of(golem), g.power(golem)), (LB, 1));
        g.move_to(w, Zone::Graveyard);
        assert_eq!((g.name_of(golem), g.power(golem)), ("", 2));
    }

    #[test]
    fn the_names_offered_are_public_creature_cards() {
        let mut g = game();
        let golem = put(&mut g, 0, GOLEM);
        let hero = put(&mut g, 1, HERO);
        let again = put(&mut g, 2, HERO);
        let down = put(&mut g, 3, QUEEN);
        g.obj_mut(down).face_down = true;
        let hidden = g.add_card(2, QUEEN, Zone::Hand);
        let w = put(&mut g, 0, WITNESS);
        attach(&mut g, w, hero);
        let paper = put(&mut g, 0, PAPER);
        attach(&mut g, paper, golem);
        let l = g.legal_actions();
        assert!(l.contains(&Action::Pick(hero)) && l.contains(&Action::Pick(golem)));
        for x in [again, down, hidden, paper] {
            assert!(!l.contains(&Action::Pick(x)), "{x:?}");
        }
        // The name on the card, not the one it has now.
        choose(&mut g, hero, "Human");
        assert_eq!((g.name_of(hero), g.name_of(golem)), (LB, "Hero"));
    }
}
