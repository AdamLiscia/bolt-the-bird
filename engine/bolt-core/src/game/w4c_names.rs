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
    /// The Equipment that already gave `id` a creature type then (Black Mage's Rod), each with its zcc.
    older: Vec<(ObjId, u32)>,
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

/// The name of a permanent that is `d`: a double-faced card's front, and a creature with an Adventure or
/// an Omen, have only their own half's (CR 712.6c, 715.4); `CardDef::name` has both.
pub(super) fn own_name(d: &CardDef) -> &str {
    let half = d.back.is_some() || (d.omen.is_some() && d.types.creature);
    match d.name.split_once(" // ") {
        Some((name, _)) if half => name,
        _ => &d.name,
    }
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
        let m = self.w4c_names_marks(id).next_back()?;
        // The definitions of two-part cards have both names, and a mark's name is compared with theirs.
        m.name.split(" // ").next()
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

    /// Whether an Equipment attached to `id` after the last effect here makes it an `s` "in addition to
    /// its other types" (CR 613.7e).
    pub(super) fn w4c_names_later_type(&self, id: ObjId, s: &str) -> bool {
        let Some(m) = self.w4c_names_marks(id).next_back() else {
            return false;
        };
        self.battlefield.iter().any(|&a| {
            let by = (a, self.obj(a).zcc);
            self.def_of(a).lp_b.equipped_subtype == Some(s)
                && self.w4c_names_attached(by, (id, m.zcc))
                && !m.older.contains(&by)
                && !self.lost_abilities(a)
        })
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
        let on_it = self.battlefield.iter().map(|&a| (a, self.obj(a).zcc));
        let older = on_it
            .filter(|&a| self.w4c_names_attached(a, (id, zcc)))
            .filter(|a| self.def_of(a.0).lp_b.equipped_subtype.is_some())
            .collect();
        self.w4c_names.marks.push(Mark {
            id,
            zcc,
            kind,
            by,
            name,
            sub,
            forms,
            older,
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
        // Attached again later, a Paper asks again, also for the same creature.
        let mut choices = std::mem::take(&mut self.w4c_names.choices);
        choices.retain(|c| self.w4c_names_attached(c.by, c.host));
        self.w4c_names.choices = choices;
        let mut marks = std::mem::take(&mut self.w4c_names.marks);
        for m in &mut marks {
            let host = (m.id, m.zcc);
            m.older.retain(|&e| self.w4c_names_attached(e, host));
        }
        self.w4c_names.marks = marks;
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

    /// The creature on the card `c`, whatever it is now: its front, or its back if only that is one
    /// (CR 201.4d) or it's turned to it.
    fn w4c_names_face(&self, c: ObjId) -> Option<&CardDef> {
        let o = self.obj(c);
        let d = &self.defs[o.printed_def.unwrap_or(o.def)];
        let back = d.back.as_deref().filter(|b| b.types.creature);
        let turned = o.zone == Zone::Battlefield && o.transformed;
        if d.types.creature && !(turned && back.is_some()) {
            Some(d)
        } else {
            back
        }
    }

    /// The creature cards `q` may name, one for each name: those everyone sees on the battlefield, in
    /// the command zone and in graveyards. With none there, `q`'s own, by name: the order of a library is
    /// hidden (`determinize` shuffles it, too).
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
        let mut own: Vec<ObjId> = hand.chain(&self.players[q].library).copied().collect();
        own.sort_by_key(|&c| (self.w4c_names_face(c).map(|d| d.name.as_str()), c.0));
        for list in [seen, own] {
            let mut names: Vec<&str> = Vec::new();
            let mut cards = Vec::new();
            for c in list {
                let Some(d) = self.w4c_names_face(c) else {
                    continue;
                };
                let name = d.name.as_str();
                let card = !self.is_token(c) && !self.obj(c).face_down;
                if card && !names.contains(&name) {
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

    /// The player who was choosing left the game: nobody is asked any more. Who would have got priority
    /// after the choice, if one was being made.
    pub(super) fn w4c_names_drop_question(&mut self) -> Option<PlayerId> {
        self.w4c_names.asking.take().map(|a| a.then)
    }

    /// Whether `by` (with its zcc) is attached to `host` (with its zcc).
    fn w4c_names_attached(&self, by: (ObjId, u32), host: (ObjId, u32)) -> bool {
        let o = self.obj(by.0);
        o.zone == Zone::Battlefield && o.zcc == by.1 && o.attached_to == Some(host)
    }

    /// The name on `c` was chosen; the creature type is next: one on that card, or one the player's own
    /// creatures have.
    pub(super) fn w4c_names_picked(&mut self, c: ObjId) {
        let Some(mut asking) = self.w4c_names.asking.take() else {
            return;
        };
        let (card, then) = (asking.by.0, asking.then);
        let face = self.w4c_names_face(c);
        let Some(d) = face.filter(|_| self.w4c_names_attached(asking.by, asking.host)) else {
            return self.give_priority(then); // its owner, or the creature's, left the game meanwhile
        };
        let mut options = d.subtypes.clone();
        asking.name.clone_from(&d.name);
        self.w4c_names.asking = Some(asking);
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
    const ROD: usize = 7; // an Equipment that makes a Wizard
    const TWINS: usize = 8; // a creature, and another on its back
    const SIEGE: usize = 9; // an enchantment with a creature on its back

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
        let mut rod = paper.clone();
        rod.name = "Rod".to_string();
        rod.zones.w4c_names = W4cNames::None;
        rod.lp_b.equipped_subtype = Some("Wizard");
        let mut twins = creature("Day // Night", 1, 1, k, "Elf");
        twins.back = Some(Box::new(creature("Night", 4, 4, k, "Demon")));
        let mut siege = creature("Siege // Beast", 0, 0, k, "Battle");
        siege.types = witness.types;
        siege.subtypes.clear();
        siege.back = Some(Box::new(creature("Beast", 5, 5, k, "Beast")));
        let defs = Arc::new(vec![
            land, bear, hero, queen, golem, paper, witness, rod, twins, siege,
        ]);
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

    #[test]
    fn a_player_who_leaves_while_choosing_is_no_longer_asked() {
        for named in [false, true] {
            let mut g = game();
            let golem = put(&mut g, 0, GOLEM);
            let hero = put(&mut g, 2, HERO);
            let paper = put(&mut g, 1, PAPER);
            attach(&mut g, paper, golem);
            if named {
                act(&mut g, Action::Pick(hero)); // on to the creature type
            }
            assert_eq!(g.pending, Pending::Decide(1));
            g.concede(1);
            assert!(!g.w4c_names_asking(), "named: {named}");
            assert_eq!(g.pending, Pending::Priority(0));
            assert_eq!(g.name_of(golem), "Golem");
            // The next choice of a card is its own.
            let card = g.add_card(2, BEAR, Zone::Graveyard);
            g.resolving = Some(Resolving {
                item: StackItem {
                    kind: StackKind::Offspring,
                    ..Game::casting(card, 2)
                },
                legal: Vec::new(),
                remaining: VecDeque::new(),
                acts: true,
            });
            let cards = vec![card];
            g.ask(2, Decision::PickOneOf { cards, to_hand: true });
            act(&mut g, Action::Pick(card));
            assert_eq!(g.obj(card).zone, Zone::Hand);
        }
    }

    #[test]
    fn a_player_who_leaves_takes_the_paper_another_player_chooses_for() {
        let mut g = game();
        let golem = put(&mut g, 0, GOLEM);
        let hero = put(&mut g, 2, HERO);
        let paper = put(&mut g, 1, PAPER);
        g.obj_mut(paper).controller = 3;
        attach(&mut g, paper, golem);
        assert_eq!(g.pending, Pending::Decide(3));
        g.concede(1);
        assert_eq!(g.pending, Pending::Decide(3), "still seat 3's to answer");
        act(&mut g, Action::Pick(hero));
        assert_eq!(g.pending, Pending::Priority(0));
        assert!(!g.w4c_names_asking());
        assert_eq!(g.name_of(golem), "Golem");
    }

    #[test]
    fn a_paper_attached_to_the_same_creature_again_asks_again() {
        let mut g = game();
        let golem = put(&mut g, 0, GOLEM);
        let (hero, queen) = (put(&mut g, 2, HERO), put(&mut g, 3, QUEEN));
        let paper = put(&mut g, 0, PAPER);
        attach(&mut g, paper, golem);
        choose(&mut g, hero, "Human");
        g.obj_mut(paper).attached_to = None;
        g.give_priority(0);
        assert_eq!((g.pending, g.name_of(golem)), (Pending::Priority(0), "Golem"));
        attach(&mut g, paper, golem);
        assert_eq!((g.pending, g.name_of(golem)), (Pending::Decide(0), "Golem"));
        choose(&mut g, queen, "Elf");
        assert_eq!(g.name_of(golem), "Queen");
    }

    #[test]
    fn equipment_attached_later_adds_its_creature_type() {
        for def in [PAPER, WITNESS] {
            let mut g = game();
            let golem = put(&mut g, 0, GOLEM);
            let hero = put(&mut g, 2, HERO);
            let (rod, a) = (put(&mut g, 0, ROD), put(&mut g, 0, def));
            attach(&mut g, rod, golem);
            assert!(g.has_subtype(golem, "Wizard") && g.has_subtype(golem, "Golem"));
            attach(&mut g, a, golem);
            if def == PAPER {
                choose(&mut g, hero, "Human");
            }
            let only = if def == PAPER { "Human" } else { "Citizen" };
            assert!(
                g.has_subtype(golem, only) && !g.has_subtype(golem, "Wizard"),
                "older"
            );
            g.obj_mut(rod).attached_to = None;
            g.give_priority(0);
            attach(&mut g, rod, golem);
            assert!(
                g.has_subtype(golem, only) && g.has_subtype(golem, "Wizard"),
                "newer"
            );
            assert!(!g.has_subtype(golem, "Golem"));
        }
    }

    #[test]
    fn a_two_part_cards_name_is_one_of_its_two() {
        let mut g = game();
        let golem = put(&mut g, 0, GOLEM);
        let (twins, siege) = (put(&mut g, 2, TWINS), put(&mut g, 3, SIEGE));
        assert_eq!((g.name_of(twins), g.name_of(siege)), ("Day", "Siege"));
        let paper = put(&mut g, 0, PAPER);
        attach(&mut g, paper, golem);
        choose(&mut g, twins, "Elf");
        assert_eq!(g.name_of(golem), "Day");
        assert_eq!(g.def_of(golem).name, g.def_of(twins).name, "the same name");
        // The back face, if that's the creature on the card or the face it shows.
        for (card, sub, name) in [(siege, "Beast", "Beast"), (twins, "Demon", "Night")] {
            g.obj_mut(twins).transformed = card == twins;
            g.obj_mut(paper).attached_to = None;
            g.give_priority(0);
            attach(&mut g, paper, golem);
            choose(&mut g, card, sub);
            assert_eq!(g.name_of(golem), name);
            assert!(g.has_subtype(golem, sub));
        }
    }

    #[test]
    fn a_players_own_library_is_offered_by_name_and_keeps_its_order_hidden() {
        let mut g = game();
        g.command.clear();
        let golem = put(&mut g, 0, GOLEM);
        let host = g.token_copy_of(0, golem).expect("a token");
        g.move_to(golem, Zone::Exile);
        // From the bottom up; the last one is the next draw.
        for def in [HERO, BEAR, QUEEN, BEAR, HERO] {
            g.add_card(0, def, Zone::Library);
        }
        let paper = put(&mut g, 0, PAPER);
        attach(&mut g, paper, host);
        assert_eq!(g.pending, Pending::Decide(0));
        let picks = |g: &Game| -> Vec<ObjId> {
            let l = g.legal_actions().into_iter();
            l.filter_map(|a| if let Action::Pick(c) = a { Some(c) } else { None })
                .collect()
        };
        let offered = picks(&g);
        let names: Vec<&str> = offered.iter().map(|&c| g.def_of(c).name.as_str()).collect();
        assert_eq!(names, ["Bear", "Hero", "Queen"]);
        // A player's imagined games have the same choices, and don't know where those cards are.
        let place = |g: &Game, c: ObjId| g.players[0].library.iter().position(|&x| x == c);
        let mut places = Vec::new();
        for seed in 0..12 {
            let mut h = g.clone();
            h.determinize(0, seed);
            assert_eq!(picks(&h), offered);
            assert!(offered.iter().all(|&c| h.def_of(c).name == g.def_of(c).name));
            places.push(place(&h, offered[2]));
        }
        assert!(places.iter().any(|p| *p != places[0]), "{places:?}");
    }
}
