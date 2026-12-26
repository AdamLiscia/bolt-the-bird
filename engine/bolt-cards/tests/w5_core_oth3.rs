//! Push 5 core, lane oth3 (bolt-core game/w5c_oth3.rs): the pieces, each on a small made-up card
//! appended to the CMD pool. The cards themselves are tested in tests/w5_oth3.rs.
#![allow(dead_code, clippy::needless_range_loop)]

mod common;

use std::sync::Arc;

use bolt_cards::set;
use bolt_core::effect::{Filter, RestrictedManaUse};
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Ability, Action, CardDef, CommanderOptions, Decision, Effect, Game, Keywords, ObjId, Pending, Step,
    W5cOth3Effect, W5cOth3Only, W5cOth3Use, Zone,
};
use common::act;

// Made-up cards, appended to the pool in this order.
const NOGEN: usize = 0; // artifact: {T}: add {C}{R}, not for generic mana
const PIP: usize = 1; // creature costing {C}
const BIGX: usize = 2; // artifact: {T}: add {G}, only for mana value 5+ or {X} spells
const XSPELL: usize = 3; // creature costing {X}{G}
const CMDR: usize = 4; // artifact: {T}: add {R}{G} and one of any color, only for your commander
const KEEP: usize = 5; // artifact: {T}: add one mana of any color that stays until end of turn
const EMPTY: usize = 6; // artifact: {T}: one color per kind counter, for your commander

fn font(name: &str, effect: Effect) -> CardDef {
    let mut d = CardDef::creature(name, "{1}", 0, 0, Keywords::NONE);
    d.types.creature = false;
    d.types.artifact = true;
    d.activated.push(bolt_core::card::Activated {
        tap: true,
        ability: Ability::new(vec![], vec![effect]),
        ..Default::default()
    });
    d
}

fn add(colors: &'static [u8], u: W5cOth3Use) -> Effect {
    Effect::LaneW5cOth3(W5cOth3Effect::AddMana {
        colors,
        use_: RestrictedManaUse::W5cOth3(u),
    })
}

fn extra_defs() -> Vec<CardDef> {
    let k = Keywords::NONE;
    vec![
        font("Nogen Font", add(&[0, 1 << 3], W5cOth3Use::NotGeneric)),
        CardDef::creature("Pip Bear", "{C}", 1, 1, k),
        font("Big Font", add(&[1 << 4], W5cOth3Use::MvFiveOrXSpell)),
        CardDef::creature("X Bear", "{X}{G}", 0, 0, k),
        font(
            "Commander Font",
            add(&[1 << 3, 1 << 4, 31], W5cOth3Use::YourCommander),
        ),
        font(
            "Keep Font",
            Effect::LaneW5cOth3(W5cOth3Effect::AddKeptAnyColor(1)),
        ),
        font(
            "Empty Font",
            Effect::LaneW5cOth3(W5cOth3Effect::AddOneColorPerKindCounters(
                RestrictedManaUse::W5cOth3(W5cOth3Use::YourCommander),
            )),
        ),
    ]
}

struct T {
    g: Game,
    base: usize,
}

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

/// An `n`-seat Commander game on the CMD pool plus the made-up cards, at player 0's first main
/// phase on turn 3, with no lands.
fn game_n(n: usize) -> T {
    let mut defs: Vec<CardDef> = (*set("CMD").unwrap().defs).clone();
    let base = defs.len();
    defs.extend(extra_defs());
    let plains = vec![cid("Plains"); 60];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(Arc::new(defs), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    T { g, base }
}

impl T {
    fn put(&mut self, p: usize, name: &str) -> ObjId {
        let id = self.g.add_card(p, cid(name), Zone::Battlefield);
        self.g.objects[id.0 as usize].since_turn = 0;
        id
    }
    fn put_x(&mut self, p: usize, x: usize) -> ObjId {
        let id = self.g.add_card(p, self.base + x, Zone::Battlefield);
        self.g.objects[id.0 as usize].since_turn = 0;
        id
    }
    fn hand(&mut self, p: usize, name: &str) -> ObjId {
        self.g.add_card(p, cid(name), Zone::Hand)
    }
    fn hand_x(&mut self, p: usize, x: usize) -> ObjId {
        self.g.add_card(p, self.base + x, Zone::Hand)
    }
    fn legal(&self, a: Action) -> bool {
        self.g.legal_actions().contains(&a)
    }
    fn restricted(&self, p: usize) -> u32 {
        self.g.rmana.pool.iter().filter(|e| e.0 == p).map(|e| e.3).sum()
    }
    fn settle(&mut self) {
        let mut guard = 0;
        while !self.g.items.is_empty()
            || !self.g.triggered.is_empty()
            || matches!(self.g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
        {
            guard += 1;
            assert!(guard < 300, "stuck at {:?}", self.g.pending);
            let a = match self.g.pending {
                Pending::ChooseTarget(_) | Pending::Decide(_) => self.g.legal_actions()[0],
                _ => Action::PassPriority,
            };
            act(&mut self.g, a);
        }
    }
}

#[test]
fn colorless_restricted_mana_pays_a_c_pip_but_not_generic_when_it_cant() {
    let mut t = game_n(2);
    let f = t.put_x(0, NOGEN);
    let pip = t.hand_x(0, PIP);
    let ring = t.hand(0, "Sol Ring");
    let bolt = t.hand(0, "Lightning Bolt");
    act(&mut t.g, Action::Activate(f, 0));
    assert_eq!(t.restricted(0), 2);
    assert!(t.legal(Action::Cast(pip)), "{{C}} is not generic");
    assert!(t.legal(Action::Cast(bolt)), "{{R}}");
    assert!(!t.legal(Action::Cast(ring)), "{{1}} is generic");
    act(&mut t.g, Action::Cast(pip));
    t.settle();
    assert_eq!(t.restricted(0), 1, "the {{C}} paid it");
}

#[test]
fn mana_value_five_or_x_counts_the_x_symbol() {
    let mut t = game_n(2);
    let f = t.put_x(0, BIGX);
    let x = t.hand_x(0, XSPELL);
    let elves = t.hand(0, "Llanowar Elves");
    act(&mut t.g, Action::Activate(f, 0));
    assert!(t.legal(Action::CastX(x, 0)), "{{X}} in its mana cost");
    assert!(!t.legal(Action::Cast(elves)), "mana value 1");
}

#[test]
fn commander_mana_casts_your_commander_only() {
    let mut t = game_n(2);
    let f = t.put_x(0, CMDR);
    let ring = t.hand(0, "Sol Ring");
    let bello =
        t.g.command
            .iter()
            .copied()
            .find(|&c| t.g.objects[c.0 as usize].owner == 0)
            .expect("commander");
    assert!(!t.legal(Action::Cast(bello)));
    act(&mut t.g, Action::Activate(f, 0));
    assert!(t.legal(Action::Cast(bello)), "{{1}}{{R}}{{G}}");
    assert!(!t.legal(Action::Cast(ring)));
}

#[test]
fn kept_mana_stays_through_the_turn_and_empties_at_its_end() {
    let mut t = game_n(2);
    let f = t.put_x(0, KEEP);
    act(&mut t.g, Action::Activate(f, 0));
    assert_eq!(t.g.players[0].pool.len(), 1);
    while t.g.step != Step::Main2 {
        let a = match t.g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            _ => Action::PassPriority,
        };
        act(&mut t.g, a);
    }
    assert_eq!(t.g.players[0].pool.len(), 1, "kept across steps and phases");
    while t.g.turn == 3 {
        let a = match t.g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => t.g.legal_actions()[0],
        };
        act(&mut t.g, a);
    }
    assert!(t.g.players[0].pool.is_empty(), "gone at end of turn");
}

#[test]
fn one_color_per_counter_asks_nothing_with_no_counters() {
    let mut t = game_n(2);
    let f = t.put_x(0, EMPTY);
    act(&mut t.g, Action::Activate(f, 0));
    assert!(t.g.decision.is_none(), "no mana, no color to choose");
    assert_eq!(t.restricted(0), 0);
    let mut t = game_n(2);
    let f = t.put_x(0, EMPTY);
    t.g.objects[f.0 as usize].kind_counters = 2;
    act(&mut t.g, Action::Activate(f, 0));
    assert!(matches!(
        t.g.decision,
        Some(Decision::ManaOfOneColor { n: 2, .. })
    ));
    act(&mut t.g, Action::Mode(0));
    assert_eq!(t.restricted(0), 2);
}

#[test]
fn the_filter_check_is_off_by_default() {
    assert_eq!(Filter::ANY.w5c_oth3, W5cOth3Only::Any);
    assert_eq!(Filter::CREATURE.w5c_oth3, W5cOth3Only::Any);
}
