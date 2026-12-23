//! Push 4, core lane bugs7: a choice never shows the order of a library. The engine piece is
//! bolt-core/src/game/w4c_bugs7.rs. Helpers copied from tests/w3_c_c.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::act;

fn obj(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) | Pending::FreeCast(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// The seat across the table: seat 1 of two, seat 2 of four.
fn seat(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// `v` in another order, the same one for the same `seed`.
fn mixed(v: &[ObjId], seed: u64) -> Vec<ObjId> {
    let mut v = v.to_vec();
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    for i in (1..v.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.swap(i, (x % (i as u64 + 1)) as usize);
    }
    v
}

/// Passes until `p` has priority, then plays `cast`, and passes until something is asked.
fn until_asked(g: &mut Game, p: usize, cast: Action, asked: impl Fn(&Decision) -> bool) {
    while g.pending != Pending::Priority(p) {
        act(g, Action::PassPriority);
    }
    act(g, cast);
    for _ in 0..60 {
        if g.decision.as_ref().is_some_and(&asked) {
            return;
        }
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
    panic!("not asked: {:?} {:?}", g.pending, g.decision);
}

// ---- Demonic Consultation ----

const DECK: [&str; 7] = [
    "Sol Ring",
    "Llanowar Elves",
    "Sol Ring",
    "Grizzly Bears",
    "Elvish Visionary",
    "Sol Ring",
    "Llanowar Elves",
];

fn naming(d: &Decision) -> bool {
    matches!(d, Decision::NameCardInLibrary { .. })
}

/// `p` has cast Demonic Consultation with `DECK` and Plains in the library, in the order `order`
/// makes of it, and is asked for a name. Also the cards of `DECK`.
fn consultation(n: usize, p: usize, order: impl Fn(&[ObjId]) -> Vec<ObjId>) -> (Game, Vec<ObjId>) {
    supported("Demonic Consultation");
    let mut g = multi(n);
    let deck: Vec<ObjId> = DECK
        .iter()
        .map(|c| g.add_card(p, cid(c), Zone::Library))
        .collect();
    let c = hand(&mut g, p, "Demonic Consultation");
    let now = order(&g.players[p].library);
    g.players[p].library = now;
    until_asked(&mut g, p, Action::Cast(c), naming);
    assert_eq!(g.pending, Pending::Decide(p));
    (g, deck)
}

#[test]
fn consultations_names_dont_show_the_librarys_order() {
    for n in [2, 4] {
        for p in [0, seat(n)] {
            let (g, deck) = consultation(n, p, |v| v.to_vec());
            let list = g.legal_actions();
            for seed in 1..6 {
                let (other, _) = consultation(n, p, |v| mixed(v, seed));
                assert_ne!(other.players[p].library, g.players[p].library, "another order");
                assert_eq!(other.legal_actions(), list, "{n} seats, seat {p}, shuffle {seed}");
            }
            // One option per name, by name, and a name that isn't in the library.
            let names: Vec<&str> = list
                .iter()
                .filter_map(|a| match a {
                    Action::Pick(c) => Some(g.def_of(*c).name.as_str()),
                    _ => None,
                })
                .collect();
            assert_eq!(
                names,
                [
                    "Elvish Visionary",
                    "Grizzly Bears",
                    "Llanowar Elves",
                    "Plains",
                    "Sol Ring"
                ]
            );
            assert_eq!(list.last(), Some(&Action::No));
            assert_eq!(list.len(), names.len() + 1);
            // Which of several copies stands for the name says nothing about where they are.
            assert!(list.contains(&Action::Pick(deck[0])) && list.contains(&Action::Pick(deck[1])));
        }
    }
}

#[test]
fn a_card_put_back_doesnt_show_where_it_went() {
    for n in [2, 4] {
        let p = seat(n);
        let mut lists = Vec::new();
        for bottom in [false, true] {
            supported("Demonic Consultation");
            let mut g = multi(n);
            for c in DECK {
                g.add_card(p, cid(c), Zone::Library);
            }
            let back = hand(&mut g, p, "Elvish Mystic");
            g.move_card(back, Zone::Library);
            if bottom {
                let lib = &mut g.players[p].library;
                lib.retain(|&x| x != back);
                lib.insert(0, back);
            }
            let c = hand(&mut g, p, "Demonic Consultation");
            until_asked(&mut g, p, Action::Cast(c), naming);
            assert!(g.legal_actions().contains(&Action::Pick(back)));
            lists.push(g.legal_actions());
        }
        assert_eq!(lists[0], lists[1], "{n} seats");
    }
}

#[test]
fn consultation_finds_the_first_copy_of_the_name() {
    for n in [2, 4] {
        for p in [0, seat(n)] {
            // From the top: seven Plains, the third Sol Ring, the first one, the rest.
            let (mut g, deck) = consultation(n, p, |v| {
                let (cards, mut lib) = (v[v.len() - DECK.len()..].to_vec(), v.to_vec());
                lib.retain(|x| !cards.contains(x));
                let top = lib.split_off(lib.len() - 7);
                lib.extend([cards[1], cards[2], cards[3], cards[4], cards[6]]);
                lib.extend([cards[0], cards[5]]);
                lib.extend(top);
                lib
            });
            let before = g.players[p].library.len();
            let option = g
                .legal_actions()
                .into_iter()
                .find(|a| matches!(a, Action::Pick(c) if g.def_of(*c).name == "Sol Ring"));
            act(&mut g, option.expect("Sol Ring"));
            run(&mut g, first);
            assert_eq!(g.obj(deck[5]).zone, Zone::Hand, "the first one revealed");
            assert_eq!(g.obj(deck[0]).zone, Zone::Library);
            assert_eq!(g.players[p].library.len(), before - 8);
            // A name that isn't there: everything is exiled.
            let (mut g, _) = consultation(n, p, |v| v.to_vec());
            act(&mut g, Action::No);
            assert!(g.players[p].library.is_empty());
        }
    }
}

// ---- Searches that listed the library after its shuffle ----

const SEARCHES: [&str; 2] = [
    "Finale of Devastation",
    "Invasion of Ikoria // Zilortha, Apex of Ikoria",
];

fn searching(d: &Decision) -> bool {
    matches!(d, Decision::LookPick { .. })
}

/// Player 0's library cards in the order the question lists them.
fn listed(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) if g.obj(c).zone == Zone::Library => Some(c),
            _ => None,
        })
        .collect()
}

#[test]
fn a_search_of_library_and_graveyard_shuffles_afterwards() {
    for name in SEARCHES {
        supported(name);
        for n in [2, 4] {
            for pick in ["library", "graveyard", "nothing"] {
                let mut g = multi(n);
                let lions = g.add_card(0, cid("Savannah Lions"), Zone::Library);
                for c in [
                    "Llanowar Elves",
                    "Grizzly Bears",
                    "Elvish Mystic",
                    "Savannah Lions",
                ] {
                    g.add_card(0, cid(c), Zone::Library);
                }
                let bears = graveyard(&mut g, 0, "Grizzly Bears");
                let before = mixed(&g.players[0].library, 3);
                g.players[0].library = before.clone();
                let c = hand(&mut g, 0, name);
                until_asked(&mut g, 0, Action::CastX(c, 2), searching);
                let what = format!("{name}, {n} seats, {pick}");
                assert_eq!(listed(&g).len(), 5, "{what}");
                assert!(g.legal_actions().contains(&Action::Pick(bears)), "{what}");
                assert_eq!(g.players[0].library, before, "{what}: not shuffled yet");
                let (a, found) = match pick {
                    "library" => (Action::Pick(lions), Some(lions)),
                    "graveyard" => (Action::Pick(bears), Some(bears)),
                    _ => (Action::No, None),
                };
                act(&mut g, a);
                run(&mut g, first);
                if let Some(f) = found {
                    assert_eq!(g.obj(f).zone, Zone::Battlefield, "{what}");
                }
                let left: Vec<ObjId> = before.iter().copied().filter(|&x| Some(x) != found).collect();
                let now = g.players[0].library.clone();
                assert_ne!(
                    now, left,
                    "{what}: \"if you search your library this way, shuffle\""
                );
                let sorted = |mut v: Vec<ObjId>| {
                    v.sort_by_key(|c| c.0);
                    v
                };
                assert_eq!(sorted(now), sorted(left), "{what}: the same cards");
            }
        }
    }
}

#[test]
fn a_search_that_finds_nothing_shuffles_too() {
    for name in SEARCHES {
        for n in [2, 4] {
            let mut g = multi(n);
            let before = g.players[0].library.clone();
            let c = hand(&mut g, 0, name);
            act(&mut g, Action::CastX(c, 2));
            run(&mut g, |g: &Game| {
                assert!(!g.decision.as_ref().is_some_and(searching), "nothing to find");
                first(g)
            });
            assert_ne!(g.players[0].library, before, "{name}, {n} seats");
        }
    }
}

#[test]
fn aven_mindcensors_four_cards_are_those_on_top_before_the_shuffle() {
    supported("Aven Mindcensor");
    for name in SEARCHES {
        for n in [2, 4] {
            let mut g = multi(n);
            put(&mut g, seat(n), "Aven Mindcensor");
            let deep = g.add_card(0, cid("Llanowar Elves"), Zone::Library);
            for _ in 0..4 {
                g.add_card(0, cid("Plains"), Zone::Library);
            }
            let top = g.add_card(0, cid("Savannah Lions"), Zone::Library);
            let before = g.players[0].library.clone();
            let c = hand(&mut g, 0, name);
            until_asked(&mut g, 0, Action::CastX(c, 2), searching);
            assert_eq!(listed(&g), [top], "{name}, {n} seats");
            act(&mut g, Action::No);
            run(&mut g, first);
            assert_ne!(g.players[0].library, before, "{name}, {n} seats: shuffled");
            assert_eq!(g.obj(deep).zone, Zone::Library);
        }
    }
}
