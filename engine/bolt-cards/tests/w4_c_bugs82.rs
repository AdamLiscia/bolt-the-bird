//! Push 4 core, lane bugs82: "whenever another [subtype] you control enters" sees the permanent as it
//! is on the battlefield. Engine in bolt-core/src/game/w4c_bugs82.rs. Helpers copied from w4_c_bugs67.rs.

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Game, ObjId, Pending, Step, Zone};
use common::{act, obj};

/// (seats, an opponent of seat 0): two players and four.
const TABLES: [(usize, usize); 2] = [(2, 1), (4, 3)];

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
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
    // Empty hands: no discards in cleanup steps, and hand sizes count what a test did.
    for p in 0..n {
        for c in std::mem::take(&mut g.players[p].hand) {
            g.objects[c.0 as usize].zone = Zone::Library;
            g.players[p].library.insert(0, c);
        }
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn zone(g: &Game, id: ObjId) -> Zone {
    g.obj(id).zone
}

/// Seat 0's basic lands untap, so that each spell a test casts can be paid for.
fn untap_basics(g: &mut Game) {
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        for id in named(g, 0, land) {
            g.objects[id.0 as usize].tapped = false;
        }
    }
}

/// Seat 0 casts `spell` at `t` and everything resolves, answering with `f`.
fn zap(g: &mut Game, spell: &str, t: ObjId, mut f: impl FnMut(&Game) -> Action) {
    untap_basics(g);
    let s = hand(g, 0, spell);
    act(g, Action::Cast(s));
    act(g, Action::Target(obj(t)));
    run(g, &mut f);
}

/// Seat 0 casts `name` from hand; the permanent it became.
fn cast(g: &mut Game, name: &str, f: impl FnMut(&Game) -> Action) -> ObjId {
    untap_basics(g);
    let c = hand(g, 0, name);
    cast_with(g, c, f);
    c
}

fn token_count(g: &Game, p: usize) -> usize {
    g.permanents(p).filter(|&x| g.is_token(x)).count()
}

fn plus(g: &Game, c: ObjId) -> i32 {
    g.obj(c).counters
}

// ---- Fault 1: the entering permanent's types as it is on the battlefield (CR 603.6a, 702.73a) ----

#[test]
fn a_changeling_entering_is_another_of_each_creature_type() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let zombie = put(&mut g, 0, "Champion of the Perished");
        let elf = put(&mut g, 0, "Marwyn, the Nurturer");
        let c = cast(&mut g, "Universal Automaton", first);
        assert_eq!(zone(&g, c), Zone::Battlefield);
        assert_eq!((plus(&g, zombie), plus(&g, elf)), (1, 1), "{n} seats");
        cast(&mut g, "Elvish Mystic", first);
        assert_eq!((plus(&g, zombie), plus(&g, elf)), (1, 2), "only an Elf");
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!((plus(&g, zombie), plus(&g, elf)), (1, 2), "neither");
    }
}

#[test]
fn another_players_changeling_isnt_one_you_control() {
    for (n, q) in TABLES {
        let mut g = multi(n);
        let zombie = put(&mut g, q, "Champion of the Perished");
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(plus(&g, zombie), 0, "{n} seats");
    }
}

#[test]
fn it_doesnt_trigger_for_itself() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Maskwood Nexus");
        let zombie = cast(&mut g, "Champion of the Perished", first);
        assert_eq!(plus(&g, zombie), 0, "{n} seats: another Zombie");
    }
}

#[test]
fn maskwood_nexus_makes_each_creature_you_control_enter_as_every_type() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Maskwood Nexus");
        let zombie = put(&mut g, 0, "Champion of the Perished");
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!(plus(&g, zombie), 1, "{n} seats");
        cast(&mut g, "Sol Ring", first);
        assert_eq!(plus(&g, zombie), 1, "not a creature");
    }
}

#[test]
fn a_changeling_is_a_nontoken_cat_but_a_token_isnt() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Arahbo, the First Fang");
        let automaton = cast(&mut g, "Universal Automaton", first);
        assert_eq!(token_count(&g, 0), 1, "{n} seats: a Cat, which makes no other");
        zap(&mut g, "Cackling Counterpart", automaton, first);
        assert_eq!(token_count(&g, 0), 2, "the copy is a token");
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!(token_count(&g, 0), 2);
    }
}

#[test]
fn a_changeling_is_a_dragon_that_returns_a_dragonstorm() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let storm = put(&mut g, 0, "Teeming Dragonstorm");
        cast(&mut g, "Grizzly Bears", first);
        assert_eq!(zone(&g, storm), Zone::Battlefield);
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(zone(&g, storm), Zone::Hand, "{n} seats");
    }
}

// ---- Fault 2: a permanent of that type that isn't a creature (CR 109.2, 308.2) ----

#[test]
fn a_noncreature_permanent_of_the_type_counts() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Obyra, Dreaming Duelist");
        let elf = put(&mut g, 0, "Marwyn, the Nurturer");
        let lost = |g: &Game| 40 * (n as i32 - 1) - life(g)[1..].iter().sum::<i32>();
        cast(&mut g, "Bitterblossom", first);
        assert_eq!(lost(&g), n as i32 - 1, "{n} seats: a Faerie enchantment");
        assert_eq!(plus(&g, elf), 0);
        cast(&mut g, "Morcant's Eyes", first);
        assert_eq!(plus(&g, elf), 1, "an Elf enchantment");
        cast(&mut g, "Firdoch Core", first);
        assert_eq!(plus(&g, elf), 2, "a changeling artifact");
        assert_eq!(lost(&g), 2 * (n as i32 - 1));
        cast(&mut g, "Sol Ring", first);
        assert_eq!((plus(&g, elf), lost(&g)), (2, 2 * (n as i32 - 1)));
    }
}

#[test]
fn a_noncreature_changeling_is_a_nontoken_cat() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Arahbo, the First Fang");
        cast(&mut g, "Firdoch Core", first);
        assert_eq!(token_count(&g, 0), 1, "{n} seats");
    }
}

// ---- Fault 3: a permanent that lost its abilities doesn't trigger (CR 113.10, 603.2) ----

#[test]
fn a_permanent_without_abilities_doesnt_see_what_enters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bare = put(&mut g, 0, "Champion of the Perished");
        let arahbo = put(&mut g, 0, "Arahbo, the First Fang");
        let other = put(&mut g, 0, "Champion of the Perished");
        zap(&mut g, "Reprobation", bare, first);
        zap(&mut g, "Reprobation", arahbo, first);
        cast(&mut g, "Universal Automaton", first);
        assert_eq!((plus(&g, bare), plus(&g, other)), (0, 1), "{n} seats");
        assert_eq!(token_count(&g, 0), 0, "nor does Arahbo");
    }
}

// ---- Fault 4: "this creature or another nontoken ..." is itself whether it's a token or not ----

#[test]
fn a_token_copy_triggers_for_itself() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let splicer = put(&mut g, 0, "Darksteel Splicer");
        zap(&mut g, "Cackling Counterpart", splicer, first);
        // The copy saw itself; the first saw a token. The Golems are tokens too.
        assert_eq!(named(&g, 0, "Darksteel Splicer").len(), 2);
        assert_eq!(token_count(&g, 0), 1 + (n - 1), "{n} seats");
    }
}

// ---- Faults 5 and 6: "whenever a [subtype] you control enters" ----

#[test]
fn an_angel_that_isnt_a_creature_enters() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        put(&mut g, 0, "Seraph Sanctuary"); // you gain 1 life
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(life(&g)[0], 41, "{n} seats");
        cast(&mut g, "Firdoch Core", first);
        assert_eq!(life(&g)[0], 42, "a changeling artifact is an Angel");
        cast(&mut g, "Bitterblossom", first);
        assert_eq!(life(&g)[0], 42, "a Faerie isn't");
        assert_eq!(life(&g)[1..], vec![40; n - 1]);
    }
}

#[test]
fn a_permanent_without_abilities_doesnt_see_an_angel() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let bishop = put(&mut g, 0, "Bishop of Wings"); // you gain 4 life
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(life(&g)[0], 44, "{n} seats");
        zap(&mut g, "Reprobation", bishop, first);
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(life(&g)[0], 44);
    }
}

// ---- Fault 7: "whenever another nontoken [subtype] you control enters" ----

#[test]
fn lathliss_without_abilities_makes_no_dragon() {
    for (n, _) in TABLES {
        let mut g = multi(n);
        let lathliss = put(&mut g, 0, "Lathliss, Dragon Queen");
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(token_count(&g, 0), 1, "{n} seats");
        zap(&mut g, "Reprobation", lathliss, first);
        cast(&mut g, "Universal Automaton", first);
        assert_eq!(token_count(&g, 0), 1);
    }
}
