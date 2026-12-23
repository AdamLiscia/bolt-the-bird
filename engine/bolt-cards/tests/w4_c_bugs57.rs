//! Push 4 core, lane bugs57: after a face-down pile is shuffled, nothing says which card is which.
//! Engine: bolt-core/src/game/w4c_bugs57.rs. Helpers copied from tests/pg_grow_r12_pd.rs.
//! Players are given each object's id (`observation`, the event log), and ids are kept across zones, so
//! the shuffle has to change which card is behind which id.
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
use common::{act, obj, resolve_all};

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
            for _ in 0..5 {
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

fn game2() -> Game {
    game_n(2)
}

fn game4() -> Game {
    game_n(4)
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

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> usize {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .count()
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

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The players offered as targets now.
fn player_targets(g: &Game) -> Vec<usize> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Player(q)) => Some(q),
            _ => None,
        })
        .collect()
}

fn decision(g: &Game) -> Decision {
    g.decision
        .clone()
        .unwrap_or_else(|| panic!("no decision: {:?}", g.pending))
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// What casting `card` taps (its mana cost after reductions and taxes), resolved with `first`.
fn cost_paid(g: &mut Game, card: ObjId) -> usize {
    let before = tapped(g, card_owner(g, card));
    let p = card_owner(g, card);
    cast_with(g, card, first);
    tapped(g, p) - before
}

fn card_owner(g: &Game, c: ObjId) -> usize {
    g.obj(c).owner
}

fn ask_why(g: &Game) -> Option<String> {
    match g.decision.clone() {
        Some(Decision::LpPbAsk { why, .. }) => Some(format!("{why:?}")),
        _ => None,
    }
}

fn advance_to_main(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::Main1 && matches!(g.pending, Pending::Priority(_))
    });
}

fn answer(g: &mut Game, a: Action) {
    act(g, a);
}

/// The card behind `id`.
fn card(g: &Game, id: ObjId) -> usize {
    g.obj(id).def
}

const PILE: [&str; 8] = [
    "Grizzly Bears",
    "Serra Angel",
    "Llanowar Elves",
    "Shivan Dragon",
    "Ball Lightning",
    "Goblin Chieftain",
    "Wall of Omens",
    "Elvish Visionary",
];

/// Seat 0 casts Ghastly Conscription on seat `q` and it resolves (all of the stack above it does).
fn conscript(g: &mut Game, q: usize) {
    let gc = hand(g, 0, "Ghastly Conscription");
    let below = g.items.len();
    act(g, Action::Cast(gc));
    act(g, Action::Target(Target::Player(q)));
    while g.items.len() > below {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => no_or_first(g),
        };
        act(g, a);
    }
}

fn sorted(mut v: Vec<usize>) -> Vec<usize> {
    v.sort_unstable();
    v
}

/// "Exile all creature cards from target player's graveyard in a face-down pile, shuffle that pile, then
/// manifest those cards": the graveyard was public, and the ids it showed no longer tell the cards.
#[test]
fn ghastly_conscription_mixes_the_cards_behind_the_ids() {
    for n in [2, 4] {
        let q = if n == 2 { 1 } else { 2 };
        let mut g = multi(n);
        let ids: Vec<ObjId> = PILE.iter().map(|c| graveyard(&mut g, q, c)).collect();
        let opt = graveyard(&mut g, q, "Opt");
        let others: Vec<ObjId> = (0..n)
            .filter(|&p| p != q)
            .map(|p| graveyard(&mut g, p, "Grizzly Bears"))
            .collect();
        let before: Vec<usize> = ids.iter().map(|&c| card(&g, c)).collect();
        conscript(&mut g, q);
        let after: Vec<usize> = ids.iter().map(|&c| card(&g, c)).collect();
        assert_ne!(before, after, "{n} seats");
        assert_eq!(sorted(before), sorted(after), "the same cards");
        for &c in &ids {
            let o = g.obj(c);
            assert!(o.face_down && o.zone == Zone::Battlefield);
            assert_eq!((o.controller, o.owner), (0, q));
            assert_eq!((g.power(c), g.toughness(c)), (2, 2));
            assert!(g.keywords(c) == Keywords::NONE);
        }
        let hidden: Vec<ObjId> = g.hidden_face_down(q).iter().map(|s| s.0).collect();
        assert!(
            ids.iter().all(|c| hidden.contains(c)),
            "their owner can't tell either"
        );
        assert_eq!((g.obj(opt).zone, card(&g, opt)), (Zone::Graveyard, cid("Opt")));
        for c in others {
            assert_eq!(
                (g.obj(c).zone, card(&g, c)),
                (Zone::Graveyard, cid("Grizzly Bears"))
            );
        }
    }
}

/// A card turned face up is the one that's there now, with its own cost, keywords and statics.
#[test]
fn a_mixed_card_turned_face_up_is_itself() {
    let mut moved = false;
    for k in 3..=PILE.len() {
        let mut g = game2();
        let knight = put(&mut g, 0, "Knight Exemplar");
        for _ in 0..3 {
            put(&mut g, 0, "Plains");
        }
        let was = graveyard(&mut g, 1, "Knight Exemplar");
        for c in &PILE[..k] {
            graveyard(&mut g, 1, c);
        }
        conscript(&mut g, 1);
        let mine: Vec<ObjId> = g.permanents(0).filter(|&x| g.obj(x).face_down).collect();
        assert_eq!(mine.len(), k + 1);
        let now: Vec<ObjId> = mine
            .into_iter()
            .filter(|&x| card(&g, x) == cid("Knight Exemplar"))
            .collect();
        assert_eq!(now.len(), 1);
        moved |= now[0] != was;
        assert_eq!(g.power(knight), 2);
        act(&mut g, Action::Activate(now[0], 0));
        assert!(!g.obj(now[0]).face_down && g.def_of(now[0]).name == "Knight Exemplar");
        assert!(g.keywords(now[0]).has(Keywords::FIRST_STRIKE));
        // "Other Knight creatures you control get +1/+1 and have indestructible."
        for x in [knight, now[0]] {
            assert_eq!(g.power(x), 3, "each pumps the other");
            assert!(g.keywords(x).has(Keywords::INDESTRUCTIBLE));
        }
    }
    assert!(moved, "in none of the piles it changed places");
}

/// An ability on the stack exists independently of its source (CR 113.7a): Wurmcoil Engine's trigger
/// still makes its two Wurms when the card behind its source's id is another.
#[test]
fn a_trigger_on_the_stack_keeps_its_ability() {
    for n in [2, 4] {
        let q = if n == 2 { 1 } else { 2 };
        let mut moved = false;
        for k in 3..=PILE.len() {
            let mut g = multi(n);
            put(&mut g, 0, "Leyline of Anticipation"); // flash
            for _ in 0..3 {
                put(&mut g, 0, "Swamp");
            }
            let wurm = put(&mut g, q, "Wurmcoil Engine");
            for c in &PILE[..k] {
                graveyard(&mut g, q, c);
            }
            let murder = hand(&mut g, 0, "Murder");
            act(&mut g, Action::Cast(murder));
            act(&mut g, Action::Target(Target::Object(wurm)));
            while g.obj(wurm).zone == Zone::Battlefield {
                act(&mut g, Action::PassPriority);
            }
            while !matches!(g.pending, Pending::Priority(0)) {
                let a = first(&g);
                act(&mut g, a);
            }
            assert_eq!(g.items.len(), 1, "the dies trigger");
            conscript(&mut g, q);
            assert_eq!(g.items.len(), 1);
            assert!(g.obj(wurm).face_down);
            moved |= card(&g, wurm) != cid("Wurmcoil Engine");
            settle(&mut g);
            for p in 0..n {
                let made = g.permanents(p).filter(|&x| g.is_token(x)).count();
                assert_eq!(made, if p == q { 2 } else { 0 }, "seat {p} of {n}, {k} cards");
            }
        }
        assert!(moved, "in none of the piles it changed places");
    }
}

/// A commander is known by its id (its damage and tax are), so it stays out of the mixing.
#[test]
fn a_commander_in_the_pile_stays_itself() {
    for n in [2, 4] {
        let q = if n == 2 { 1 } else { 2 };
        let mut g = multi(n);
        let ids: Vec<ObjId> = PILE.iter().map(|c| graveyard(&mut g, q, c)).collect();
        let boss = graveyard(&mut g, q, "Wurmcoil Engine");
        g.commanders[q] = Some(boss);
        let before: Vec<usize> = ids.iter().map(|&c| card(&g, c)).collect();
        conscript(&mut g, q);
        assert_eq!(card(&g, boss), cid("Wurmcoil Engine"));
        assert!(g.is_commander(boss));
        let after: Vec<usize> = ids.iter().map(|&c| card(&g, c)).collect();
        assert_ne!(before, after, "the others still mix");
        assert_eq!(sorted(before), sorted(after));
    }
}
