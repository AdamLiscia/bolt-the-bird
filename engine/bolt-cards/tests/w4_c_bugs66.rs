//! Push 4 core, lane bugs66: `Effect::SacrificeSource` and `Effect::ExileSelfReturn`. Helpers copied
//! from tests/w3_c_k.rs.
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

/// The seat that acts in response, by the number of seats: not seat 0's neighbour with four.
fn other_seat(seats: usize) -> usize {
    if seats == 2 {
        1
    } else {
        2
    }
}

// ---- "Sacrifice this" finds only the object its ability came from (CR 400.7) ----

#[test]
fn a_blinked_creature_is_not_sacrificed_by_its_old_ability() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        let ball = put(&mut g, 0, "Ball Lightning");
        let flicker = hand(&mut g, who, "Flicker of Fate");
        advance(&mut g, |g| {
            g.step == Step::End && !g.items.is_empty() && g.pending == Pending::Priority(who)
        });
        // Nobody answers: it's sacrificed.
        let mut h = g.clone();
        settle(&mut h);
        assert_eq!(h.obj(ball).zone, Zone::Graveyard, "{seats} seats");
        cast_with(&mut g, flicker, pick(vec![obj(ball)]));
        assert_eq!(g.obj(ball).zone, Zone::Battlefield, "{seats} seats: a new object");
        assert_eq!(g.obj(ball).controller, 0);
        // Its own ability takes it at the next end step.
        let turn = g.turn;
        advance(&mut g, |g| {
            g.turn == turn + 1 && g.step == Step::End && !g.items.is_empty()
        });
        settle(&mut g);
        assert_eq!(g.obj(ball).zone, Zone::Graveyard, "{seats} seats");
    }
}

#[test]
fn a_blinked_hideout_searches_once() {
    // "Sacrifice it. When you do, search": the first ability sacrifices nothing.
    for seats in [2, 4] {
        for name in [
            "Brokers Hideout",
            "Riveteers Overlook",
            "Cabaretti Courtyard",
            "Obscura Storefront",
            "Maestros Theater",
        ] {
            let mut g = multi(seats);
            let elf = put(&mut g, 0, "Llanowar Elves");
            let land = hand(&mut g, 0, name);
            let flicker = hand(&mut g, 0, "Ghostly Flicker");
            let before = life(&g);
            act(&mut g, Action::PlayLand(land));
            advance(&mut g, |g| {
                !g.items.is_empty() && g.pending == Pending::Priority(0)
            });
            let mut h = g.clone();
            settle(&mut h);
            assert_eq!(h.obj(land).zone, Zone::Graveyard, "{name}");
            assert_eq!(life(&h)[0], before[0] + 1, "{name}");
            cast_with(&mut g, flicker, pick(vec![obj(land), obj(elf)]));
            assert_eq!(g.obj(land).zone, Zone::Graveyard, "{name}: its new ability's");
            assert_eq!(life(&g)[0], before[0] + 1, "{name}, {seats} seats");
            assert_eq!(life(&g)[1..], before[1..]);
        }
    }
}

#[test]
fn a_blinked_angelic_renewal_returns_nothing() {
    // "You may sacrifice this enchantment. If you do, ...".
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        let renewal = put(&mut g, 0, "Angelic Renewal");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let murder = hand(&mut g, 0, "Murder");
        let flicker = hand(&mut g, who, "Flicker of Fate");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(elf)));
        advance(&mut g, |g| {
            g.obj(elf).zone == Zone::Graveyard && !g.items.is_empty() && g.pending == Pending::Priority(who)
        });
        let mut h = g.clone();
        run(&mut h, yes_or_first);
        assert_eq!(h.obj(elf).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(h.obj(renewal).zone, Zone::Graveyard);
        act(&mut g, Action::Cast(flicker));
        act(&mut g, Action::Target(obj(renewal)));
        run(&mut g, yes_or_first);
        assert_eq!(g.obj(renewal).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(
            g.obj(elf).zone,
            Zone::Graveyard,
            "{seats} seats: it wasn't sacrificed"
        );
    }
}

#[test]
fn a_blinked_promise_of_bunrei_makes_no_spirits() {
    // Lane B's `W3cBAct::SacrificeSource`.
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        let promise = put(&mut g, 0, "Promise of Bunrei");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let murder = hand(&mut g, 0, "Murder");
        let flicker = hand(&mut g, who, "Flicker of Fate");
        act(&mut g, Action::Cast(murder));
        act(&mut g, Action::Target(obj(elf)));
        advance(&mut g, |g| {
            g.obj(elf).zone == Zone::Graveyard && !g.items.is_empty() && g.pending == Pending::Priority(who)
        });
        let mut h = g.clone();
        settle(&mut h);
        assert_eq!(tokens(&h, 0, "Spirit").len(), 4, "{seats} seats");
        cast_with(&mut g, flicker, pick(vec![obj(promise)]));
        assert_eq!(g.obj(promise).zone, Zone::Battlefield, "{seats} seats");
        assert!(tokens(&g, 0, "Spirit").is_empty(), "{seats} seats");
    }
}

#[test]
fn a_blinked_claim_the_kingdom_gives_nothing() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        let claim = put(&mut g, 0, "Claim the Kingdom");
        let elf = put(&mut g, 0, "Llanowar Elves");
        g.objects[claim.0 as usize].kind_counters = 3;
        let land = hand(&mut g, 0, "Forest");
        let flicker = hand(&mut g, who, "Flicker of Fate");
        act(&mut g, Action::PlayLand(land));
        advance(&mut g, |g| {
            g.obj(claim).kind_counters == 4 && !g.items.is_empty() && g.pending == Pending::Priority(who)
        });
        let mut h = g.clone();
        settle(&mut h);
        assert_eq!(h.obj(claim).zone, Zone::Graveyard, "{seats} seats");
        assert!(h.keywords(elf).has(Keywords::INDESTRUCTIBLE));
        cast_with(&mut g, flicker, pick(vec![obj(claim)]));
        assert_eq!(g.obj(claim).zone, Zone::Battlefield, "{seats} seats");
        assert!(
            !g.keywords(elf).has(Keywords::INDESTRUCTIBLE),
            "{seats} seats: it wasn't sacrificed"
        );
    }
}

#[test]
fn a_blinked_death_to_our_enemies_deals_no_damage() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        let plan = put(&mut g, 0, "Death to Our Enemies");
        g.objects[plan.0 as usize].kind_counters = 3;
        let bauble = hand(&mut g, 0, "Mishra's Bauble");
        let flicker = hand(&mut g, who, "Flicker of Fate");
        let before = life(&g);
        act(&mut g, Action::Cast(bauble));
        advance(&mut g, |g| {
            g.obj(plan).kind_counters == 4 && !g.items.is_empty() && g.pending == Pending::Priority(who)
        });
        let mut h = g.clone();
        run(&mut h, pick(vec![Target::Player(who)]));
        assert_eq!(h.obj(plan).zone, Zone::Graveyard, "{seats} seats");
        assert!(life(&h)[who] < before[who], "{seats} seats");
        act(&mut g, Action::Cast(flicker));
        act(&mut g, Action::Target(obj(plan)));
        run(&mut g, pick(vec![Target::Player(who)]));
        assert_eq!(g.obj(plan).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(life(&g), before, "{seats} seats: it wasn't sacrificed");
    }
}

#[test]
fn a_blinked_sanctum_of_ugin_finds_nothing() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let sanctum = put(&mut g, 0, "Sanctum of Ugin");
        let elf = put(&mut g, 0, "Llanowar Elves");
        let skite = g.add_card(0, cid("Spellskite"), Zone::Library);
        let dust = hand(&mut g, 0, "All Is Dust");
        let flicker = hand(&mut g, 0, "Ghostly Flicker");
        let find = |g: &Game| {
            let l = g.legal_actions();
            [Action::Yes, Action::Pick(skite)]
                .into_iter()
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        };
        act(&mut g, Action::Cast(dust));
        assert_eq!(g.items.len(), 2, "the spell and Sanctum's ability");
        let mut h = g.clone();
        run(&mut h, find);
        assert_eq!(h.obj(sanctum).zone, Zone::Graveyard, "{seats} seats");
        assert_eq!(h.obj(skite).zone, Zone::Hand);
        act(&mut g, Action::Cast(flicker));
        act(&mut g, Action::Target(obj(sanctum)));
        act(&mut g, Action::Target(obj(elf)));
        run(&mut g, find);
        assert_eq!(g.obj(sanctum).zone, Zone::Battlefield, "{seats} seats");
        assert_eq!(
            g.obj(skite).zone,
            Zone::Library,
            "{seats} seats: it wasn't sacrificed"
        );
    }
}

#[test]
fn a_hideouts_sacrifice_counts_once() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        put(&mut g, 0, "Mayhem Devil");
        let land = hand(&mut g, 0, "Brokers Hideout");
        let before = life(&g);
        act(&mut g, Action::PlayLand(land));
        run(&mut g, pick(vec![Target::Player(who)]));
        assert_eq!(g.obj(land).zone, Zone::Graveyard);
        assert_eq!(life(&g)[who], before[who] - 1, "{seats} seats: Mayhem Devil once");
    }
}

// ---- "Exile this, then return it": a token doesn't come back (CR 111.8) ----

#[test]
fn a_token_that_exiles_itself_does_not_return() {
    for seats in [2, 4] {
        let who = other_seat(seats);
        let mut g = multi(seats);
        let miner = put(&mut g, 0, "Aethergeode Miner");
        let copy = hand(&mut g, 0, "Echocasting Symposium");
        cast_with(&mut g, copy, pick(vec![Target::Player(who), obj(miner)]));
        let token = tokens(&g, who, "Aethergeode Miner")[0];
        g.players[0].energy = 2;
        g.players[who].energy = 2;
        advance(&mut g, |g| g.pending == Pending::Priority(who));
        act(&mut g, Action::Activate(token, 0));
        settle(&mut g);
        assert_eq!(g.obj(token).zone, Zone::Gone, "{seats} seats");
        assert!(named(&g, who, "Aethergeode Miner").is_empty(), "{seats} seats");
        assert_eq!(g.players[who].energy, 0);
        // The card itself comes back, as a new object.
        advance(&mut g, |g| g.pending == Pending::Priority(0));
        let zcc = g.obj(miner).zcc;
        act(&mut g, Action::Activate(miner, 0));
        settle(&mut g);
        assert_eq!(g.obj(miner).zone, Zone::Battlefield, "{seats} seats");
        assert_ne!(g.obj(miner).zcc, zcc);
    }
}
