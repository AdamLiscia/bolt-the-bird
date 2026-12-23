//! Cards push 3, desktop lane D4. Scripts in src/scripts/w3_d4.rs. Helpers copied from
//! tests/w2_l8.rs.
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

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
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

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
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

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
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

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
    });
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn grave_len(g: &Game, p: usize) -> usize {
    g.players[p].graveyard.len()
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

/// Goes to the declare attackers step and attacks with `who`; its attack triggers wait.
fn attack(g: &mut Game, who: &[ObjId]) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "no attack: {:?}", g.pending);
        let a = if g.pending == Pending::Priority(0) || g.pending == Pending::Priority(1) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
    for &c in who {
        act(g, Action::Attack(c));
    }
    act(g, Action::FinishAttacks);
}

/// Finishes combat without blocks (the first legal answer to anything asked).
fn finish_combat(g: &mut Game) {
    advance(g, |g| g.step == Step::Main2);
}

/// Yes when it's offered, else the first target offered of `want`, else the first legal action.
fn yes_pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if g.legal_actions().contains(&Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

#[test]
fn every_lane_w3_d4_card_is_supported() {
    // Parked, in list order:
    for name in bolt_cards::scripts::W3_D4_SCRIPTED {
        supported(name);
    }
}

#[test]
fn spearbreaker_behemoth_protects_only_power_five() {
    let mut g = game2();
    let s = put(&mut g, 0, "Spearbreaker Behemoth");
    let small = put(&mut g, 0, "Grizzly Bears");
    let big = put(&mut g, 1, "Void Beckoner");
    act(&mut g, Action::Activate(s, 0));
    let t = object_targets(&g);
    assert!(t.contains(&big) && t.contains(&s) && !t.contains(&small));
    run(&mut g, pick(vec![Target::Object(big)]));
    assert!(g.keywords(big).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn pridemalkin_counters_and_tramples() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Grizzly Bears");
    let p = hand(&mut g, 0, "Pridemalkin");
    cast_with(&mut g, p, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
    assert!(!g.keywords(other).has(Keywords::TRAMPLE), "no counter");
}

#[test]
fn flayed_one_mills_three() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Flayed One");
    cast_with(&mut g, f, first);
    assert_eq!(grave_len(&g, 0), 3);
    assert_eq!(grave_len(&g, 1), 0);
    assert!(g.keywords(f).has(Keywords::LIFELINK));
}

#[test]
fn rolling_temblor_spares_fliers_and_flashes_back() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let bird = put(&mut g, 1, "Birds of Paradise");
    let c = hand(&mut g, 0, "Rolling Temblor");
    cast_with(&mut g, c, first);
    assert_eq!(zone(&g, b), Zone::Graveyard);
    assert_eq!(zone(&g, bird), Zone::Battlefield);
    let b2 = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::CastFlashback(c));
    settle(&mut g);
    assert_eq!(zone(&g, b2), Zone::Graveyard);
    assert_eq!(zone(&g, c), Zone::Exile);
}

#[test]
fn hall_of_oracles_needs_a_spell_cast_this_turn() {
    let mut g = game2();
    let h = put(&mut g, 0, "Hall of Oracles");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.legal_actions().contains(&Action::Activate(h, 0)));
    let c = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, c, first);
    assert!(
        !g.legal_actions().contains(&Action::Activate(h, 0)),
        "a creature spell"
    );
    let r = hand(&mut g, 0, "Goblin Rally");
    cast_with(&mut g, r, first);
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 3);
    assert!(g.obj(h).tapped);
}

#[test]
fn soaring_seacliff_gives_flying() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let l = hand(&mut g, 0, "Soaring Seacliff");
    act(&mut g, Action::PlayLand(l));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.obj(l).tapped);
    assert!(g.keywords(b).has(Keywords::FLYING));
}

#[test]
fn withered_wretch_exiles_a_graveyard_card() {
    let mut g = game2();
    let w = put(&mut g, 0, "Withered Wretch");
    let x = graveyard(&mut g, 1, "Goblin Rally");
    let y = graveyard(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(w, 0));
    assert_eq!(object_targets(&g).len(), 2, "any graveyard");
    run(&mut g, pick(vec![Target::Object(x)]));
    assert_eq!(zone(&g, x), Zone::Exile);
    assert_eq!(zone(&g, y), Zone::Graveyard);
}

#[test]
fn merfolk_windrobber_mills_and_sacrifices_at_eight() {
    let mut g = game2();
    let m = put(&mut g, 0, "Merfolk Windrobber");
    for _ in 0..7 {
        graveyard(&mut g, 1, "Grizzly Bears");
    }
    assert!(
        !g.legal_actions().contains(&Action::Activate(m, 0)),
        "seven cards"
    );
    attack(&mut g, &[m]);
    finish_combat(&mut g);
    assert_eq!(grave_len(&g, 1), 8);
    assert_eq!(grave_len(&g, 0), 0);
    let n = hand_len(&g, 0);
    act(&mut g, Action::Activate(m, 0));
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), n + 1);
    assert_eq!(zone(&g, m), Zone::Graveyard);
}

#[test]
fn endless_cockroaches_return_when_they_die() {
    let mut g = game2();
    let e = put(&mut g, 0, "Endless Cockroaches");
    let c = hand(&mut g, 1, "Endless Cockroaches");
    let s = hand(&mut g, 0, "Savage Twister");
    act(&mut g, Action::CastX(s, 1));
    settle(&mut g);
    assert_eq!(zone(&g, e), Zone::Hand);
    assert_eq!(zone(&g, c), Zone::Hand);
}

#[test]
fn dunes_of_the_dead_leaves_a_zombie() {
    let mut g = game2();
    let d = put(&mut g, 0, "Dunes of the Dead");
    let s = hand(&mut g, 0, "Stone Rain");
    cast_with(&mut g, s, pick(vec![Target::Object(d)]));
    assert_eq!(zone(&g, d), Zone::Graveyard);
    let z = tokens(&g, 0, "Zombie");
    assert_eq!(z.len(), 1);
    assert_eq!(g.power(z[0]), 2);
}

#[test]
fn venom_sliver_gives_your_slivers_deathtouch() {
    let mut g = game2();
    let v = put(&mut g, 0, "Venom Sliver");
    let mine = put(&mut g, 0, "Sliver Hivelord");
    let theirs = put(&mut g, 1, "Sliver Hivelord");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(g.keywords(v).has(Keywords::DEATHTOUCH));
    assert!(g.keywords(mine).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(theirs).has(Keywords::DEATHTOUCH));
    assert!(!g.keywords(b).has(Keywords::DEATHTOUCH));
}

#[test]
fn maverick_thopterist_improvises_two_thopters() {
    let mut g = game_with(2, 1);
    let m = hand(&mut g, 0, "Maverick Thopterist");
    let rock = put(&mut g, 0, "Tormod's Crypt");
    let lands: Vec<_> = named(&g, 0, "Plains");
    for l in lands {
        g.objects[l.0 as usize].tapped = true;
    }
    // Four lands and one artifact for {3}{U}{R}.
    cast_with(&mut g, m, first);
    assert!(g.obj(rock).tapped, "tapped for improvise");
    let t = tokens(&g, 0, "Thopter");
    assert_eq!(t.len(), 2);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn sliver_hivelord_makes_your_slivers_indestructible() {
    let mut g = game2();
    let h = put(&mut g, 0, "Sliver Hivelord");
    let v = put(&mut g, 0, "Venom Sliver");
    let theirs = put(&mut g, 1, "Venom Sliver");
    let c = hand(&mut g, 0, "Savage Twister");
    act(&mut g, Action::CastX(c, 5));
    settle(&mut g);
    assert_eq!(zone(&g, h), Zone::Battlefield);
    assert_eq!(zone(&g, theirs), Zone::Graveyard);
    // Damage doesn't destroy it (CR 702.12b); its toughness stays above 0.
    assert_eq!(zone(&g, v), Zone::Battlefield);
}

#[test]
fn skorpekh_lord_leads_artifact_creatures_and_unearths() {
    let mut g = game2();
    let a = put(&mut g, 0, "Flayed One");
    let b = put(&mut g, 0, "Grizzly Bears");
    let s = graveyard(&mut g, 0, "Skorpekh Lord");
    assert_eq!(g.power(a), 4);
    act(&mut g, Action::Activate(s, 0));
    settle(&mut g);
    assert_eq!(zone(&g, s), Zone::Battlefield);
    assert!(g.keywords(s).has(Keywords::HASTE));
    assert_eq!(g.power(s), 3, "others only");
    assert_eq!(g.power(a), 5);
    assert!(g.keywords(a).has(Keywords::MENACE));
    assert_eq!(g.power(b), 2, "not an artifact");
    advance(&mut g, |g| g.turn > 3);
    assert_eq!(zone(&g, s), Zone::Exile);
}

#[test]
fn stingerfling_spider_may_kill_a_flier() {
    for yes in [true, false] {
        let mut g = game2();
        let bird = put(&mut g, 1, "Birds of Paradise");
        let bear = put(&mut g, 1, "Grizzly Bears");
        let s = hand(&mut g, 0, "Stingerfling Spider");
        act(&mut g, Action::Cast(s));
        run(&mut g, |g: &Game| {
            assert!(!object_targets(g).contains(&bear));
            if yes {
                yes_pick(vec![Target::Object(bird)])(g)
            } else {
                no_or_first(g)
            }
        });
        assert_eq!(zone(&g, bird) == Zone::Graveyard, yes);
    }
}
