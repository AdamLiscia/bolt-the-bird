//! Push 4 core piece fenric: a permanent that gets a new name from an effect (The Curse of Fenric).
//! Everything is behind `W4cFenricState::on`, set as the first permanent gets the name.
//!
//! "Becomes a 6/6 legendary Horror creature named Fenric and loses all abilities" is Oko's type
//! change (`TypeChange::creature_form`) plus a form of core lane C (game/w3c_c.rs): the object's own
//! values with the new name, supertype and types. `def_of` reads forms, so everything that asks for a
//! name gets the new one. The form is one of lane C's "gained" ones, so a copy of Fenric has the
//! original values (CR 707.2). When the permanent becomes a copy of something else or stops being one,
//! the form is made again from what it is then: the name comes after copy effects (CR 613.1).

use super::*;

/// The name the effect gives.
pub const FENRIC: &str = "Fenric";

/// This lane's effects ([`Effect::LaneW4cFenric`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cFenricEffect {
    /// Destroy the targets. For each creature destroyed this way, its controller creates a `token`.
    DestroyForTokens { token: usize },
    /// The permanent in `slot` becomes a 6/6 legendary Horror creature named Fenric and loses all
    /// abilities, for as long as it stays.
    BecomeFenric { slot: u8 },
}

/// The lane's state. Empty in a game where nothing has become Fenric.
#[derive(Clone, Debug, Default)]
pub struct W4cFenricState {
    pub on: bool,
    /// The permanents named Fenric: (permanent, its zcc).
    named: Vec<(ObjId, u32)>,
}

/// What the effect changes of the values underneath.
fn fenric(d: &mut CardDef) {
    d.name = FENRIC.to_string();
    d.types = Types {
        creature: true,
        legendary: true,
        basic: d.types.basic, // supertypes stay (CR 205.1b)
        snow: d.types.snow,
        ..Types::default()
    };
    d.subtypes = vec!["Horror".to_string()];
}

/// A face-down permanent named Fenric.
fn face_down_fenric() -> &'static CardDef {
    static D: std::sync::OnceLock<CardDef> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let mut d = face_down_def().clone();
        fenric(&mut d);
        d
    })
}

impl Game {
    pub(super) fn w4c_fenric_effect(&mut self, item: &StackItem, legal: &[bool], e: W4cFenricEffect) {
        match e {
            W4cFenricEffect::DestroyForTokens { token } => {
                let doomed: Vec<(ObjId, u32, PlayerId)> = (0..item.targets.len())
                    .filter_map(|n| Game::slot_object(item, legal, n as u8))
                    .map(|x| (x, self.obj(x).zcc, self.obj(x).controller))
                    .collect();
                let mut theirs = vec![0; self.n_players()];
                for (x, zcc, controller) in doomed {
                    if self.obj(x).zone != Zone::Battlefield || self.obj(x).zcc != zcc {
                        continue;
                    }
                    self.destroy(x);
                    if self.obj(x).zcc != zcc {
                        theirs[controller] += 1; // not indestructible, regenerated or shielded
                    }
                }
                let n = self.n_players();
                for p in (0..n).map(|i| (self.active + i) % n).collect::<Vec<_>>() {
                    for _ in 0..theirs[p] {
                        self.create_token(p, token);
                    }
                }
            }
            W4cFenricEffect::BecomeFenric { slot } => {
                let Some(id) = Game::slot_object(item, legal, slot) else {
                    return;
                };
                if self.obj(id).zone != Zone::Battlefield {
                    return;
                }
                let change = TypeChange {
                    turn: u32::MAX,
                    base_pt: Some((6, 6)),
                    lose_abilities: true,
                    creature: true,
                    creature_form: Some("Horror"),
                    ..TypeChange::default()
                };
                self.add_type_change(id, change);
                let zcc = self.obj(id).zcc;
                self.w4c_fenric.on = true;
                self.w4c_fenric.named.retain(|e| e.0 != id);
                self.w4c_fenric.named.push((id, zcc));
                self.w4c_fenric_again(id);
            }
        }
    }

    /// Whether an effect named the permanent `id` Fenric.
    pub(super) fn w4c_fenric_named(&self, id: ObjId) -> bool {
        let o = self.obj(id);
        o.zone == Zone::Battlefield && self.w4c_fenric.named.contains(&(id, o.zcc))
    }

    /// `id` is another card's copy now, or its own card again: the effect still applies to it.
    pub(super) fn w4c_fenric_again(&mut self, id: ObjId) {
        if self.w4c_fenric_named(id) {
            self.w3cc_show_changed(id, fenric);
            self.resync_static_source(id);
        }
    }

    /// `id` has left the battlefield: it's itself again.
    pub(super) fn w4c_fenric_left(&mut self, id: ObjId) {
        if self.w4c_fenric.named.iter().any(|e| e.0 == id) {
            self.w4c_fenric.named.retain(|e| e.0 != id);
            self.w3cc_show_unchanged(id);
        }
    }

    /// What `id`, face down, is with this effect.
    pub(super) fn w4c_fenric_face_down(&self, id: ObjId) -> Option<&'static CardDef> {
        self.w4c_fenric_named(id).then(face_down_fenric)
    }

    /// The copiable values of `id`, face down: no name (CR 708.2).
    pub(super) fn w4c_fenric_face_down_copied(&self, id: ObjId) -> CardDef {
        if self.w4c_fenric_named(id) {
            face_down_def().clone()
        } else {
            self.def_of(id).clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect::{LpPdSlot, W3cOnly};
    use crate::{Controller, Trigger};
    use std::sync::Arc;

    const LAND: usize = 0;
    const BEAR: usize = 1;
    const WALL: usize = 2; // indestructible
    const MUTANT: usize = 3; // the token
    const CURSE: usize = 4;
    const GOLEM: usize = 5; // an artifact creature, 3/3, flying
    const BEAST: usize = 6; // a 5/5 token

    /// The first and second of "target ... another target" (`Filter::lp_pd_pair`).
    const FIRST: u8 = 0x12;
    const SECOND: u8 = 0x02;

    fn op(e: W4cFenricEffect) -> Vec<Effect> {
        vec![Effect::LaneW4cFenric(e)]
    }

    /// The Curse of Fenric, as its script has it.
    fn curse() -> CardDef {
        let mut d = CardDef::creature("Curse", "{2}{G}{W}", 0, 0, Keywords::NONE);
        d.types.creature = false;
        d.types.enchantment = true;
        d.subtypes = vec!["Saga".to_string()];
        let each = Filter {
            lp_pd_slot: LpPdSlot::EachUpTo,
            ..Filter::CREATURE
        };
        let mut one = Ability::new(
            vec![each; MAX_SEATS],
            op(W4cFenricEffect::DestroyForTokens { token: MUTANT }),
        );
        one.min_targets = Some(0);
        let nontoken = Filter {
            nontoken: true,
            ..Filter::CREATURE
        };
        let two = Ability::new(vec![nontoken], op(W4cFenricEffect::BecomeFenric { slot: 0 }));
        let mutant = Filter {
            subtype: Some("Mutant"),
            lp_pd_pair: FIRST,
            ..Filter::CREATURE
        };
        let named = Filter {
            w3cc: W3cOnly::W4cFenric,
            lp_pd_pair: SECOND,
            ..Filter::CREATURE
        };
        let three = Ability::new(vec![mutant, named], vec![Effect::FightBetween { a: 0, b: 1 }]);
        for (n, ability) in [(1, one), (2, two), (3, three)] {
            d.triggers.push(Trigger {
                when: When::Chapter(n),
                ability,
            });
        }
        d
    }

    /// Four seats in seat 3's turn 2, each with a library of lands.
    fn game() -> Game {
        let k = Keywords::NONE;
        let mut mutant = CardDef::creature("Mutant", "", 3, 3, Keywords::DEATHTOUCH);
        mutant.subtypes = vec!["Mutant".to_string()];
        mutant.token = true;
        let mut beast = CardDef::creature("Beast", "", 5, 5, k);
        beast.token = true;
        let mut golem = CardDef::creature("Golem", "{3}", 3, 3, Keywords::FLYING);
        golem.types.artifact = true;
        golem.subtypes = vec!["Golem".to_string()];
        let defs = Arc::new(vec![
            CardDef::basic_land("Plains", crate::Color::White),
            CardDef::creature("Bear", "{1}{W}", 2, 2, k),
            CardDef::creature("Wall", "{1}{W}", 0, 4, Keywords::INDESTRUCTIBLE),
            mutant,
            curse(),
            golem,
            beast,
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
        g.start_turn(2, 3);
        g
    }

    fn put(g: &mut Game, p: PlayerId, def: usize) -> ObjId {
        g.add_card(p, def, Zone::Battlefield)
    }

    fn act(g: &mut Game, a: Action) {
        g.apply(a)
            .unwrap_or_else(|e| panic!("{e}; {:?} legal: {:?}", g.pending, g.legal_actions()));
    }

    /// Seat 0's turn begins with `curse` at `lore`, so its next chapter goes on the stack in the main
    /// phase. Each target is the first of `want` that's legal; without one, choosing stops. Returns
    /// what was offered for each target, and whether the chapter went on the stack.
    fn chapter(g: &mut Game, curse: ObjId, lore: u8, want: &[ObjId]) -> (Vec<Vec<ObjId>>, bool) {
        g.obj_mut(curse).lore = lore;
        g.start_turn(3, 0);
        while g.step != Step::Main1 {
            act(g, Action::PassPriority);
        }
        let (mut offered, mut seen) = (Vec::new(), false);
        for _ in 0..100 {
            seen |= !g.items.is_empty();
            if let Pending::ChooseTarget(_) = g.pending {
                let legal = g.legal_actions();
                offered.push(
                    legal
                        .iter()
                        .filter_map(|a| match a {
                            Action::Target(Target::Object(x)) => Some(*x),
                            _ => None,
                        })
                        .collect(),
                );
                let pick = want
                    .iter()
                    .map(|&x| Action::Target(Target::Object(x)))
                    .find(|a| legal.contains(a));
                let stop = legal.iter().copied().find(|a| !matches!(a, Action::Target(_)));
                act(g, pick.or(stop).expect("a wanted target or a stop"));
            } else if g.items.is_empty() && g.triggered.is_empty() {
                break;
            } else {
                act(g, Action::PassPriority);
            }
        }
        assert!(g.items.is_empty(), "stuck at {:?}", g.pending);
        (offered, seen)
    }

    fn become_fenric(g: &mut Game, id: ObjId) {
        let item = StackItem {
            targets: vec![Chosen::Object(id, g.obj(id).zcc)],
            ..Game::casting(id, 0)
        };
        g.w4c_fenric_effect(&item, &[true], W4cFenricEffect::BecomeFenric { slot: 0 });
    }

    fn mutants(g: &Game) -> Vec<usize> {
        (0..4)
            .map(|p| g.permanents(p).filter(|&x| g.def_of(x).name == "Mutant").count())
            .collect()
    }

    #[test]
    fn chapter_one_takes_one_creature_of_each_player_and_pays_its_controller() {
        let mut g = game();
        let c = put(&mut g, 0, CURSE);
        let mine = put(&mut g, 0, BEAR);
        let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 1, BEAR));
        let wall = put(&mut g, 2, WALL);
        let far = put(&mut g, 3, BEAR);
        let (offered, _) = chapter(&mut g, c, 0, &[mine, a, b, wall, far]);
        assert_eq!(offered[0].len(), 5);
        assert!(!offered[1].contains(&mine), "one for each player");
        assert!(!offered[2].contains(&b), "one for each player");
        for x in [mine, a, far] {
            assert_eq!(g.obj(x).zone, Zone::Graveyard);
        }
        assert_eq!(
            (g.obj(b).zone, g.obj(wall).zone),
            (Zone::Battlefield, Zone::Battlefield)
        );
        // The indestructible one wasn't destroyed: nothing for seat 2.
        assert_eq!(mutants(&g), [1, 1, 0, 1]);
        let t = g.permanents(3).find(|&x| g.is_token(x)).expect("a token");
        assert!(g.keywords(t).has(Keywords::DEATHTOUCH) && g.power(t) == 3);
    }

    #[test]
    fn chapter_one_may_take_some_or_none() {
        let mut g = game();
        let c = put(&mut g, 0, CURSE);
        let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 2, BEAR));
        chapter(&mut g, c, 0, &[b]);
        assert_eq!(
            (g.obj(a).zone, g.obj(b).zone),
            (Zone::Battlefield, Zone::Graveyard)
        );
        assert_eq!(mutants(&g), [0, 0, 1, 0]);

        let mut g = game();
        let c = put(&mut g, 0, CURSE);
        let a = put(&mut g, 1, BEAR);
        chapter(&mut g, c, 0, &[]);
        assert_eq!(g.obj(a).zone, Zone::Battlefield);
        assert_eq!(mutants(&g), [0; 4]);
    }

    #[test]
    fn chapter_two_makes_a_nontoken_creature_fenric() {
        let mut g = game();
        let c = put(&mut g, 0, CURSE);
        let golem = put(&mut g, 2, GOLEM);
        let beast = put(&mut g, 3, BEAST);
        g.obj_mut(golem).counters = 1;
        let (offered, _) = chapter(&mut g, c, 1, &[golem]);
        assert!(offered.iter().all(|o| !o.contains(&beast)), "nontoken");
        assert_eq!(
            (g.name_of(golem), g.def_of(golem).name.as_str()),
            (FENRIC, FENRIC)
        );
        assert_eq!((g.power(golem), g.toughness(golem)), (7, 7), "and its counter");
        assert!(!g.keywords(golem).has(Keywords::FLYING));
        let t = g.types_of(golem);
        assert!(t.creature && t.legendary && !t.artifact);
        assert!(g.has_subtype(golem, "Horror") && !g.has_subtype(golem, "Golem"));
        // For as long as it stays, and no longer.
        g.start_turn(4, 1);
        assert_eq!((g.name_of(golem), g.obj(golem).controller), (FENRIC, 2));
        g.move_to(golem, Zone::Graveyard);
        assert_eq!(g.def_of(golem).name, "Golem");
        g.move_to(golem, Zone::Battlefield);
        assert_eq!((g.name_of(golem), g.power(golem)), ("Golem", 3));
        assert!(g.types_of(golem).artifact && !g.types_of(golem).legendary);
    }

    #[test]
    fn the_legend_rule_knows_the_name() {
        let mut g = game();
        let (a, b) = (put(&mut g, 1, BEAR), put(&mut g, 1, GOLEM));
        let theirs = put(&mut g, 2, BEAR);
        become_fenric(&mut g, a);
        become_fenric(&mut g, theirs);
        assert!(g.legend_rule_losers().is_empty(), "two players' Fenrics");
        become_fenric(&mut g, b);
        assert_eq!(g.legend_rule_losers(), [a]);
    }

    #[test]
    fn a_copy_of_fenric_is_the_card() {
        let mut g = game();
        let golem = put(&mut g, 2, GOLEM);
        become_fenric(&mut g, golem);
        let t = g.token_copy_of(3, golem).expect("a token");
        assert_eq!((g.name_of(t), g.power(t)), ("Golem", 3));
        assert!(g.keywords(t).has(Keywords::FLYING) && !g.types_of(t).legendary);
        assert_eq!(g.name_of(golem), FENRIC);
    }

    #[test]
    fn fenric_stays_fenric_as_a_copy() {
        // It becomes a copy after it got the name.
        let mut g = game();
        let bear = put(&mut g, 1, BEAR);
        let golem = put(&mut g, 2, GOLEM);
        become_fenric(&mut g, bear);
        g.become_copy(bear, GOLEM);
        assert_eq!((g.name_of(bear), g.power(bear)), (FENRIC, 6));
        g.move_to(bear, Zone::Graveyard);
        assert_eq!(g.def_of(bear).name, "Bear");
    }

    #[test]
    fn a_copy_that_ends_is_still_fenric() {
        // With and without core lane C's own list of copies in use as the copy begins.
        for listed in [false, true] {
            let mut g = game();
            if listed {
                let other = put(&mut g, 1, WALL);
                become_fenric(&mut g, other);
            }
            let golem = put(&mut g, 2, GOLEM);
            let zcc = g.obj(golem).zcc;
            g.copy_until_eot.push((golem, zcc, GOLEM));
            g.become_copy(golem, BEAR);
            assert_eq!(g.name_of(golem), "Bear");
            become_fenric(&mut g, golem);
            g.finish_cleanup();
            assert_eq!((g.name_of(golem), g.power(golem)), (FENRIC, 6), "{listed}");
            assert_eq!(g.obj(golem).def, GOLEM, "{listed}");
            g.move_to(golem, Zone::Graveyard);
            assert_eq!(g.def_of(golem).name, "Golem", "{listed}");
        }
    }

    #[test]
    fn a_face_down_creature_can_be_fenric() {
        let mut g = game();
        let golem = put(&mut g, 2, GOLEM);
        g.obj_mut(golem).face_down = true;
        assert_eq!(g.name_of(golem), "");
        become_fenric(&mut g, golem);
        assert_eq!((g.name_of(golem), g.power(golem)), (FENRIC, 6));
        assert!(g.types_of(golem).legendary);
        g.obj_mut(golem).face_down = false;
        assert_eq!((g.name_of(golem), g.power(golem)), (FENRIC, 6));
    }

    #[test]
    fn chapter_three_fights_a_creature_named_fenric() {
        let mut g = game();
        let c = put(&mut g, 0, CURSE);
        let mutant = put(&mut g, 3, MUTANT);
        let bear = put(&mut g, 1, BEAR);
        let golem = put(&mut g, 2, GOLEM);
        become_fenric(&mut g, golem);
        let (offered, _) = chapter(&mut g, c, 2, &[mutant, golem]);
        assert!(offered.iter().all(|o| !o.contains(&bear)));
        assert!(offered
            .iter()
            .all(|o| !(o.contains(&mutant) && o.contains(&golem))));
        // 3 damage with deathtouch, and 6 back.
        assert_eq!(g.obj(golem).zone, Zone::Graveyard);
        assert_eq!(mutants(&g), [0; 4]);
        assert_eq!(g.obj(bear).zone, Zone::Battlefield);
        assert_eq!(g.obj(c).zone, Zone::Graveyard, "sacrificed after III");
    }

    #[test]
    fn chapter_three_needs_both() {
        for with_mutant in [true, false] {
            let mut g = game();
            let c = put(&mut g, 0, CURSE);
            let golem = put(&mut g, 2, GOLEM);
            if with_mutant {
                put(&mut g, 3, MUTANT); // and nothing named Fenric
            } else {
                become_fenric(&mut g, golem);
            }
            let (_, seen) = chapter(&mut g, c, 2, &[]);
            assert!(!seen, "no legal targets");
            assert_eq!(g.obj(golem).zone, Zone::Battlefield);
            assert_eq!(g.obj(c).zone, Zone::Graveyard);
        }
    }

    #[test]
    fn the_effect_is_no_larger_than_the_others() {
        assert!(std::mem::size_of::<W4cFenricEffect>() <= 16);
    }
}
