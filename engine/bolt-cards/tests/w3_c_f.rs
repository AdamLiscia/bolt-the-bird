//! Cards push 3, lane C_F (keyword triggers). Scripts in src/scripts/w3_c_f.rs. Helpers copied
//! from tests/w2_l8.rs.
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
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&Action::FinishAttacks) => {
                Action::FinishAttacks
            }
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g), // a creature that has to attack, too
        };
        act(g, a);
    }
}

/// Plays on to seat `q`'s next turn, at its first main phase with priority: turns are played
/// through, as `start_turn` would skip the cleanup step that ends "until end of turn" effects.
fn turn_of(g: &mut Game, q: usize) {
    let now = g.turn;
    advance(g, |g| {
        (g.turn > now && g.active == q && g.step == Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
    let seats = g.n_players() as u32;
    assert_eq!(
        (g.turn + seats - 3) % seats,
        q as u32,
        "turn {} isn't seat {q}'s",
        g.turn
    );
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

#[test]
fn every_lane_w3_c_f_card_is_supported() {
    for name in bolt_cards::scripts::W3_C_F_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// The far opponent: seat 1 of two, seat 2 of four (not next to player 0).
fn far(n: usize) -> usize {
    if n == 2 {
        1
    } else {
        2
    }
}

/// Casts `card` paying its squad cost `n` times, answering with `f`, and resolves everything.
fn squad_with(g: &mut Game, card: ObjId, n: u8, f: impl FnMut(&Game) -> Action) {
    act(g, Action::CastX(card, n));
    run(g, f);
}

/// Passes to the active player's declare attackers step.
fn to_attacks(g: &mut Game) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
}

/// Attacks `q` with each of `who`, then finishes declaring.
fn attack(g: &mut Game, who: &[ObjId], q: usize) {
    to_attacks(g);
    for &c in who {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

// ---- Squad ----

#[test]
fn arco_flagellant_brings_a_copy_per_payment_at_2_and_4_seats() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = hand(&mut g, 0, "Arco-Flagellant");
        squad_with(&mut g, c, 3, first);
        assert_eq!(tokens(&g, 0, "Arco-Flagellant").len(), 3, "{n} seats");
        // Pay 3 life: indestructible.
        let k = life(&g)[0];
        act(&mut g, Action::Activate(c, 0));
        settle(&mut g);
        assert_eq!(life(&g)[0], k - 3);
        assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
        assert!(!g
            .keywords(tokens(&g, 0, "Arco-Flagellant")[0])
            .has(Keywords::INDESTRUCTIBLE));
    }
}

#[test]
fn squad_unpaid_brings_nothing() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Arco-Flagellant");
    squad_with(&mut g, c, 0, first);
    assert_eq!(named(&g, 0, "Arco-Flagellant"), vec![c]);
}

#[test]
fn squad_is_offered_only_as_often_as_it_can_be_paid() {
    let mut g = game_with(2, 1); // five lands: {2}{B} and one {2}
    let c = hand(&mut g, 0, "Arco-Flagellant");
    let l = g.legal_actions();
    assert!(l.contains(&Action::CastX(c, 1)));
    assert!(!l.contains(&Action::CastX(c, 2)));
}

#[test]
fn a_blinked_squad_creature_brings_nothing_again() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Arco-Flagellant");
    squad_with(&mut g, c, 1, first);
    let e = hand(&mut g, 0, "Ephemerate");
    cast_with(&mut g, e, pick(vec![Target::Object(c)]));
    assert_eq!(tokens(&g, 0, "Arco-Flagellant").len(), 1);
}

#[test]
fn a_squad_creature_killed_in_response_still_brings_its_copies() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Gary Clone");
    act(&mut g, Action::CastX(c, 2));
    while g.obj(c).zone == Zone::Stack {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.items.len(), 1, "the squad trigger waits");
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    run(&mut g, pick(vec![Target::Object(c)]));
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Gary Clone").len(), 2);
}

#[test]
fn squad_under_torpor_orb_brings_nothing() {
    let mut g = game2();
    put(&mut g, 1, "Torpor Orb");
    let c = hand(&mut g, 0, "Gary Clone");
    squad_with(&mut g, c, 2, first);
    assert_eq!(named(&g, 0, "Gary Clone"), vec![c]);
}

#[test]
fn gary_clone_pumps_every_gary_clone_you_control() {
    let mut g = game2();
    let a = put(&mut g, 0, "Gary Clone");
    let b = put(&mut g, 0, "Gary Clone");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Gary Clone");
    attack(&mut g, &[a], 1);
    settle(&mut g);
    let p: Vec<i32> = [a, b, bear, theirs].iter().map(|&c| g.power(c)).collect();
    assert_eq!(p, [2, 2, 2, 1]);
}

#[test]
fn imperial_hullbreachers_battle_cry_pumps_the_other_attackers() {
    let mut g = game2();
    let c = put(&mut g, 0, "Imperial Hullbreachers");
    let bear = put(&mut g, 0, "Grizzly Bears");
    let home = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[c, bear], 1);
    settle(&mut g);
    assert_eq!((g.power(c), g.power(bear), g.power(home)), (2, 3, 2));
    let mut g = game2();
    let h = hand(&mut g, 0, "Imperial Hullbreachers");
    squad_with(&mut g, h, 1, first);
    let t = tokens(&g, 0, "Imperial Hullbreachers");
    assert_eq!(t.len(), 1);
    assert!(g.keywords(t[0]).has(Keywords::FLYING));
}

#[test]
fn powder_ganger_and_its_copies_each_destroy_an_artifact() {
    let mut g = game2();
    let a = put(&mut g, 1, "Sol Ring");
    let b = put(&mut g, 1, "Manalith");
    let c = hand(&mut g, 0, "Powder Ganger");
    let mut left = vec![b, a];
    squad_with(&mut g, c, 1, |g| match left.pop() {
        Some(x) if object_targets(g).contains(&x) => Action::Target(Target::Object(x)),
        _ => first(g),
    });
    assert_eq!((g.obj(a).zone, g.obj(b).zone), (Zone::Graveyard, Zone::Graveyard));
    // "Up to one": with none chosen it still resolves.
    let d = hand(&mut g, 0, "Powder Ganger");
    squad_with(&mut g, d, 0, first);
    assert_eq!(g.obj(d).zone, Zone::Battlefield);
}

#[test]
fn securitron_squadron_puts_a_counter_on_each_creature_token() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Securitron Squadron");
    squad_with(&mut g, c, 1, first);
    let t = tokens(&g, 0, "Securitron Squadron")[0];
    // The original's trigger and the token's own both see the token enter.
    assert_eq!((g.obj(c).counters, g.obj(t).counters), (0, 2));
    // A nontoken creature gets nothing.
    let bear = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bear, first);
    assert_eq!(g.obj(bear).counters, 0);
}

#[test]
fn sicarian_infiltrator_draws_for_each_one() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Sicarian Infiltrator");
    let h = hand_len(&g, 0);
    squad_with(&mut g, c, 2, first);
    assert_eq!(hand_len(&g, 0), h - 1 + 3);
}

#[test]
fn space_marine_devastator_destroys_up_to_one_artifact_or_enchantment() {
    let mut g = game2();
    let a = put(&mut g, 1, "Mass Hysteria");
    let c = hand(&mut g, 0, "Space Marine Devastator");
    squad_with(&mut g, c, 1, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Graveyard);
    assert_eq!(named(&g, 0, "Space Marine Devastator").len(), 2);
}

#[test]
fn ultramarines_honour_guard_pump_each_other() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Ultramarines Honour Guard");
    squad_with(&mut g, c, 2, first);
    let all = named(&g, 0, "Ultramarines Honour Guard");
    assert_eq!(all.len(), 3);
    for x in all {
        assert_eq!((g.power(x), g.toughness(x)), (4, 4));
    }
}

#[test]
fn vanguard_suppressor_draws_on_combat_damage() {
    for n in [2, 4] {
        let mut g = multi(n);
        let c = put(&mut g, 0, "Vanguard Suppressor");
        attack(&mut g, &[c], far(n));
        let (hands, mut want): (Vec<usize>, _) = ((0..n).map(|p| hand_len(&g, p)).collect(), life(&g));
        advance(&mut g, |g| g.step == Step::Main2);
        want[far(n)] -= 3;
        assert_eq!(life(&g), want, "{n} seats");
        let now: Vec<usize> = (0..n).map(|p| hand_len(&g, p)).collect();
        assert_eq!(now[0], hands[0] + 1);
        assert_eq!(now[1..], hands[1..]);
    }
}

#[test]
fn wasteland_raider_makes_each_player_sacrifice_a_creature() {
    for n in [2, 4] {
        let mut g = multi(n);
        let bears: Vec<ObjId> = (0..n).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
        let kept: Vec<ObjId> = (1..n).map(|p| put(&mut g, p, "Alpine Grizzly")).collect();
        let c = hand(&mut g, 0, "Wasteland Raider");
        squad_with(&mut g, c, 0, |g| {
            let l = g.legal_actions();
            bears
                .iter()
                .map(|&b| Action::Pick(b))
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        });
        for &b in &bears {
            assert_eq!(g.obj(b).zone, Zone::Graveyard, "{n} seats");
        }
        for &b in &kept {
            assert_eq!(g.obj(b).zone, Zone::Battlefield, "one each");
        }
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
    }
}

#[test]
fn zephyrim_can_pay_squad_with_its_miracle_cost() {
    let mut g = game_with(2, 1); // five lands: miracle {1}{W} and one squad {2}
    let z = g.add_card(0, cid("Zephyrim"), Zone::Library);
    let mut guard = 0; // on through the opponent's turn to the draw step
    while g.obj(z).zone != Zone::Battlefield || !g.items.is_empty() {
        guard += 1;
        assert!(guard < 400, "stuck at {:?} {:?}", g.pending, g.decision);
        let l = g.legal_actions();
        let a = [Action::CastAlternative(z), Action::Yes, Action::Amount(1)]
            .into_iter()
            .find(|a| l.contains(a))
            .unwrap_or(if matches!(g.pending, Pending::Priority(_)) {
                Action::PassPriority
            } else {
                l[0]
            });
        act(&mut g, a);
    }
    assert_eq!(tokens(&g, 0, "Zephyrim").len(), 1);
    // Cast normally for {3}{W} it has squad too.
    let mut g = game2();
    let z = hand(&mut g, 0, "Zephyrim");
    squad_with(&mut g, z, 2, first);
    assert_eq!(tokens(&g, 0, "Zephyrim").len(), 2);
}

// ---- The hooks and existing cards ----

/// A game of random existing cards (none of this lane's) played by a seeded picker, with this
/// lane's gate as it is (`on` false) or forced open; what was offered and done at each step.
fn played(n: usize, seed: u64, on: bool) -> Vec<String> {
    let pool = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W3_C_F_SCRIPTED;
    let cards: Vec<usize> = (0..pool.defs.len())
        .filter(|&i| pool.supported[i] && !pool.defs[i].token && !mine.contains(&pool.defs[i].name.as_str()))
        .collect();
    let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(cid);
    let mut x = seed;
    let mut roll = |k: usize| {
        x = x
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (x >> 33) as usize % k
    };
    let decks: Vec<Vec<usize>> = (0..n)
        .map(|_| {
            (0..99)
                .map(|i| {
                    if i % 5 < 2 {
                        lands[roll(5)]
                    } else {
                        cards[roll(cards.len())]
                    }
                })
                .collect()
        })
        .collect();
    let decks: Vec<&[usize]> = decks.iter().map(|d| d.as_slice()).collect();
    let cmd = vec![vec![cid("Bello, Bard of the Brambles")]; n];
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [true; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(pool.defs.clone(), &decks, &cmd, options, seed, 0);
    g.multi_combat = n > 2;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            put(&mut g, p, land);
            put(&mut g, p, land);
        }
    }
    assert!(!g.w3cf.on, "no existing card opens the gate");
    g.w3cf.on = on;
    let mut log = Vec::new();
    while !g.is_over() && log.len() < 700 {
        let l = g.legal_actions();
        // Rather act than pass, or the game is all passing.
        let mut a = l[roll(l.len())];
        if a == Action::PassPriority {
            a = l[roll(l.len())];
        }
        log.push(format!("{:?} {:?} {l:?} {a:?} {:?}", g.pending, g.step, life(&g)));
        if g.apply(a).is_err() {
            log.push("refused".into()); // an unpayable announcement, rolled back
        }
    }
    log
}

#[test]
fn existing_cards_play_the_same_with_the_hooks_on() {
    for n in [2, 4] {
        for seed in 1..=6 {
            let (off, on) = (played(n, seed, false), played(n, seed, true));
            assert!(off.len() > 100, "{n} seats, seed {seed}: {}", off.len());
            for (i, (a, b)) in off.iter().zip(&on).enumerate() {
                assert_eq!(a, b, "{n} seats, seed {seed}, step {i}");
            }
            assert_eq!(off.len(), on.len());
        }
    }
}

#[test]
fn only_this_lanes_cards_open_its_gate() {
    let pool = set("CMD").unwrap();
    let mine = bolt_cards::scripts::W3_C_F_SCRIPTED;
    let mut g = game_with(2, 0);
    for i in (0..pool.defs.len()).filter(|&i| !mine.contains(&pool.defs[i].name.as_str())) {
        g.add_card(0, i, Zone::Library);
    }
    assert!(!g.w3cf.on);
    g.add_card(0, cid(mine[0]), Zone::Library);
    assert!(g.w3cf.on);
}
