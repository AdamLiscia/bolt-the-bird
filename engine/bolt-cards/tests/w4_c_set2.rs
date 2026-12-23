//! Cards push 4, lane set2. Scripts in src/scripts/w4_c_set2.rs. Helpers copied from tests/w4_c_p4.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{
    Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Pick, Step, Target, W4cP4Ask, Zone,
};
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
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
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

// ---- lane p4's own helpers ----

/// Puts these cards on top of `p`'s library, the first one on top.
fn top(g: &mut Game, p: usize, names: &[&str]) -> Vec<ObjId> {
    let mut v: Vec<ObjId> = names
        .iter()
        .rev()
        .map(|n| g.add_card(p, cid(n), Zone::Library))
        .collect();
    v.reverse();
    v
}

fn zone(g: &Game, c: ObjId) -> Zone {
    g.obj(c).zone
}

/// How many of these are in this zone.
fn count(g: &Game, cards: &[ObjId], z: Zone) -> usize {
    cards.iter().filter(|&&c| zone(g, c) == z).count()
}

/// The bottom `n` cards of `p`'s library, sorted.
fn bottom(g: &Game, p: usize, n: usize) -> Vec<ObjId> {
    sorted(&g.players[p].library[..n])
}

fn sorted(v: &[ObjId]) -> Vec<ObjId> {
    let mut v = v.to_vec();
    v.sort_by_key(|c| c.0);
    v
}

fn offered(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(c) => Some(c),
            _ => None,
        })
        .collect()
}

fn asks(g: &Game) -> Option<W4cP4Ask> {
    match g.decision {
        Some(Decision::LookPick {
            pick: Pick::W4cP4(q), ..
        }) => Some(q),
        _ => None,
    }
}

/// Picks the first of these cards that's offered, then `No` if allowed; `Yes` to a yes-or-no question.
fn names<'a>(want: &'a [&'a str]) -> impl FnMut(&Game) -> Action + 'a {
    move |g: &Game| {
        let l = g.legal_actions();
        let named = |n: &str| {
            l.iter()
                .copied()
                .find(|a| matches!(*a, Action::Pick(c) if g.def_of(c).name == n))
        };
        want.iter()
            .find_map(|n| named(n))
            .or_else(|| [Action::Yes, Action::No].into_iter().find(|a| l.contains(a)))
            .unwrap_or(l[0])
    }
}

/// Attacks these players with these creatures this turn (no blocks), then plays on to the second main
/// phase, answering targets and decisions with `f`.
fn attack_with(g: &mut Game, attackers: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    let me = g.active;
    advance(g, |g| g.pending == Pending::DeclareAttackers(me));
    for &(a, q) in attackers {
        let how = if g.n_players() > 2 {
            Action::AttackPlayer(a, q)
        } else {
            Action::Attack(a)
        };
        act(g, how);
    }
    act(g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

/// A planeswalker for `p` with this much loyalty, its abilities usable this turn.
fn walker(g: &mut Game, p: usize, name: &str, loyalty: i32) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].loyalty = loyalty;
    id
}

fn lands_tapped(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// The first `Activate` or `ActivateWith` of ability `n` of `x`.
fn activate(g: &mut Game, x: ObjId, n: usize) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(*a, Action::Activate(c, k) | Action::ActivateWith(c, k, _) if (c, k) == (x, n)))
        .unwrap_or_else(|| panic!("ability {n} of {} isn't offered", g.def_of(x).name));
    act(g, a);
}

fn can_activate(g: &Game, x: ObjId, n: usize) -> bool {
    g.legal_actions()
        .iter()
        .any(|a| matches!(*a, Action::Activate(c, k) | Action::ActivateWith(c, k, _) if (c, k) == (x, n)))
}

// ---- lane set2's own helpers ----

fn pt(g: &Game, x: ObjId) -> (i32, i32) {
    (g.power(x), g.toughness(x))
}

fn counters(g: &Game, x: ObjId) -> i32 {
    g.obj(x).counters
}

/// Counters of the permanent's own named kind (eyeball, study).
fn own(g: &Game, x: ObjId) -> i32 {
    g.obj(x).kind_counters
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Player 0 kills a creature with toughness 2 or less; `f` answers everything but the target.
fn shock(g: &mut Game, x: ObjId, mut f: impl FnMut(&Game) -> Action) {
    let c = hand(g, 0, "Shock");
    cast_with(g, c, |g| match g.pending {
        Pending::ChooseTarget(_) => Action::Target(obj(x)),
        _ => f(g),
    });
}

/// The Xs ability `n` of `x` can be activated with.
fn xs(g: &Game, x: ObjId, n: usize) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id, n: m, x: k, .. } if (id, m) == (x, n) => Some(k),
            _ => None,
        })
        .collect()
}

/// The cards the look being asked about shows.
fn shown(g: &Game) -> Vec<ObjId> {
    match &g.decision {
        Some(Decision::LookPick { cards, .. }) => cards.clone(),
        d => panic!("no look: {d:?}"),
    }
}

/// Whether what `viewer` is given to think about (`Game::determinize`) always has the true card in
/// `c`'s place, over many guesses.
fn knows(g: &Game, viewer: usize, c: ObjId) -> bool {
    (1..=20).all(|seed| {
        let mut guess = g.clone();
        guess.determinize(viewer, seed);
        guess.def_of(c).name == g.def_of(c).name
    })
}

#[test]
fn every_lane_set2_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_SET2_SCRIPTED {
        supported(name);
    }
    // Transmogrifying Wand: [needs:token=ox_2_4_white] 2/4 white Ox creature; the script waits outside the repo
}

// ---- lane p4's looks ----

#[test]
fn jar_of_eyeballs_counts_your_dead_and_digs_that_deep() {
    let mut g = game_n(4);
    let j = put(&mut g, 0, "Jar of Eyeballs");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    shock(&mut g, theirs, first);
    assert_eq!((zone(&g, theirs), own(&g, j)), (Zone::Graveyard, 0), "not yours");
    shock(&mut g, mine, first);
    assert_eq!(own(&g, j), 2);
    let t = top(&mut g, 0, &["Murder", "Opt", "Sol Ring", "Forest"]);
    assert_eq!(xs(&g, j, 0), [2], "all of them");
    let dig = |x| Action::ActivateX {
        id: j,
        n: 0,
        victim: None,
        x,
    };
    act(&mut g, dig(2));
    assert_eq!((own(&g, j), g.obj(j).tapped), (0, true), "the cost");
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(asks(g), Some(W4cP4Ask::ToHand));
        assert_eq!(shown(g), t[..2], "X cards");
        assert!(!can(g, Action::No), "one of them must be taken");
        // Only the player looking knows them.
        assert!(t[..2].iter().all(|&c| knows(g, 0, c)));
        assert!((1..4).all(|q| t[..2].iter().all(|&c| !knows(g, q, c))));
        Action::Pick(t[1])
    });
    assert_eq!(asked, 1);
    assert_eq!(zone(&g, t[1]), Zone::Hand);
    assert_eq!(g.players[0].library[0], t[0], "the rest on the bottom");
    assert_eq!(g.players[0].library.last(), Some(&t[2]));
    // With no counters X is 0: it can be activated, and looks at nothing.
    g.objects[j.0 as usize].tapped = false;
    assert_eq!(xs(&g, j, 0), [0]);
    act(&mut g, dig(0));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(g.players[0].library.last(), Some(&t[2]));
}

#[test]
fn jar_of_eyeballs_puts_the_rest_on_the_bottom_in_your_order() {
    let mut g = game2();
    let j = put(&mut g, 0, "Jar of Eyeballs");
    g.objects[j.0 as usize].kind_counters = 3;
    let t = top(&mut g, 0, &["Murder", "Opt", "Sol Ring"]);
    act(
        &mut g,
        Action::ActivateX {
            id: j,
            n: 0,
            victim: None,
            x: 3,
        },
    );
    run(&mut g, names(&["Opt", "Sol Ring", "Murder"]));
    assert_eq!(zone(&g, t[1]), Zone::Hand);
    // Sol Ring was put on the bottom first, then Murder under it.
    assert_eq!(g.players[0].library[..2], [t[0], t[2]]);
}

#[test]
fn free_the_fae_must_take_an_instant_sorcery_or_faerie() {
    let mut g = game2();
    let v = hand(&mut g, 0, "Picklock Prankster // Free the Fae");
    let t = top(
        &mut g,
        0,
        &[
            "Bear Cub",
            "Thornwind Faeries",
            "Murder",
            // Ruling (2023-09-01): "Adventurer cards aren't instant or sorcery cards while they're in
            // your graveyard."
            "Bilbo Baggins, Burglar // Take a Glance",
            "Opt",
        ],
    );
    act(&mut g, Action::CastOmen(v));
    let mut asked = 0;
    run(&mut g, |g| {
        asked += 1;
        assert_eq!(asks(g), Some(W4cP4Ask::ToHand));
        assert_eq!(count(g, &t[..4], Zone::Graveyard), 4, "milled first");
        assert_eq!(sorted(&offered(g)), sorted(&t[1..3]));
        assert!(!can(g, Action::No), "not optional");
        Action::Pick(t[1])
    });
    assert_eq!((asked, zone(&g, t[1])), (1, Zone::Hand));
    assert_eq!(count(&g, &t[..4], Zone::Graveyard), 3);
    assert_eq!(zone(&g, t[4]), Zone::Library);
    assert_eq!(zone(&g, v), Zone::Exile, "on an adventure");
    cast_with(&mut g, v, first);
    assert_eq!(zone(&g, v), Zone::Battlefield);
    assert!(g.keywords(v).has(Keywords::FLYING) && g.keywords(v).has(Keywords::VIGILANCE));

    // Nothing to take: only the mill.
    let mut g = game2();
    let v = hand(&mut g, 0, "Picklock Prankster // Free the Fae");
    let t = top(&mut g, 0, &["Bear Cub", "Forest", "Sol Ring", "Bear Cub"]);
    act(&mut g, Action::CastOmen(v));
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(count(&g, &t, Zone::Graveyard), 4);
}

#[test]
fn boromir_finds_a_human_or_artifact_as_he_enters_and_attacks() {
    let cards = [
        "Elvish Warrior",
        "Sol Ring",
        "Murder",
        "Yotian Medic",
        "Shock",
        "Forest",
        "Ornithopter",
    ];
    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let b = hand(&mut g, 0, "Boromir, Gondor's Hope");
    let mut asked = 0;
    cast_with(&mut g, b, |g| {
        asked += 1;
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(shown(g), t[..6]);
        assert_eq!(sorted(&offered(g)), sorted(&[t[1], t[3]]));
        assert!(can(g, Action::No), "you may");
        assert!(!knows(g, 1, t[2]), "only you see them");
        Action::Pick(t[3])
    });
    assert_eq!((asked, zone(&g, t[3])), (1, Zone::Hand), "only one");
    assert_eq!(bottom(&g, 0, 5), sorted(&[t[0], t[1], t[2], t[4], t[5]]));
    assert_eq!(g.players[0].library.last(), Some(&t[6]));

    // Attacking the player across the table; declining puts all six on the bottom.
    let mut g = multi(4);
    let b = put(&mut g, 0, "Boromir, Gondor's Hope");
    let t = top(&mut g, 0, &cards);
    attack_with(&mut g, &[(b, 2)], names(&[]));
    assert_eq!(life(&g), [40, 40, 37, 40]);
    assert_eq!(bottom(&g, 0, 6), sorted(&t[..6]));
    let mut g = multi(4);
    let b = put(&mut g, 0, "Boromir, Gondor's Hope");
    let t = top(&mut g, 0, &cards);
    attack_with(&mut g, &[(b, 2)], names(&["Sol Ring"]));
    assert_eq!(count(&g, &t, Zone::Hand), 1);
    assert_eq!(zone(&g, t[1]), Zone::Hand);
}

#[test]
fn deploy_the_gatewatch_puts_up_to_two_planeswalkers() {
    let cards = [
        "Jace Beleren",
        "Murder",
        "Garruk Wildspeaker",
        "Forest",
        "Chandra, Novice Pyromancer",
        "Shock",
        "Bear Cub",
        "Kiora, Behemoth Beckoner",
    ];
    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let d = hand(&mut g, 0, "Deploy the Gatewatch");
    let mut seen = Vec::new();
    cast_with(&mut g, d, |g| {
        assert_eq!(asks(g), Some(W4cP4Ask::ToBattlefield));
        assert!(can(g, Action::No), "up to two");
        seen.push(offered(g).len());
        Action::Pick(*offered(g).last().unwrap())
    });
    assert_eq!(seen, [3, 2], "three planeswalkers in the top seven; two at most");
    assert_eq!(zone(&g, t[4]), Zone::Battlefield);
    assert_eq!(zone(&g, t[2]), Zone::Battlefield);
    assert!(g.obj(t[4]).loyalty > 0 && g.obj(t[2]).loyalty > 0);
    assert_eq!(bottom(&g, 0, 5), sorted(&[t[0], t[1], t[3], t[5], t[6]]));
    assert_eq!(g.players[0].library.last(), Some(&t[7]));

    let mut g = game2();
    let t = top(&mut g, 0, &cards);
    let d = hand(&mut g, 0, "Deploy the Gatewatch");
    cast_with(&mut g, d, no_or_first);
    assert_eq!(count(&g, &t, Zone::Library), 8);
}

#[test]
fn glint_raker_grows_with_your_best_artifact_and_digs_by_its_damage() {
    let cards = [
        "Murder",
        "Memnite",
        "Forest",
        "Sol Ring",
        "Bear Cub",
        "Ornithopter",
    ];
    // Power 1 + 4 (Ur-Golem's Eye); an opponent's artifacts don't count.
    let set_up = || {
        let mut g = multi(4);
        let r = put(&mut g, 0, "Glint Raker");
        assert_eq!(pt(&g, r), (1, 3), "no artifacts");
        put(&mut g, 0, "Sol Ring");
        assert_eq!(pt(&g, r), (2, 3));
        put(&mut g, 2, "Darksteel Colossus");
        put(&mut g, 0, "Ur-Golem's Eye");
        assert_eq!(pt(&g, r), (5, 3));
        let t = top(&mut g, 0, &cards);
        (g, r, t)
    };
    let (mut g, r, t) = set_up();
    let mut asked = 0;
    attack_with(&mut g, &[(r, 2)], |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        if asks(g).is_none() {
            return Action::Yes; // "you may reveal"
        }
        asked += 1;
        assert_eq!(sorted(&offered(g)), sorted(&[t[1], t[3]]), "five cards");
        assert!(!can(g, Action::No), "having revealed, you put one there");
        Action::Pick(t[3])
    });
    assert_eq!(life(&g), [40, 40, 35, 40]);
    assert_eq!((asked, zone(&g, t[3])), (1, Zone::Hand));
    assert_eq!(count(&g, &t, Zone::Graveyard), 4);
    assert_eq!(zone(&g, t[5]), Zone::Library);

    let (mut g, r, t) = set_up();
    attack_with(&mut g, &[(r, 2)], no_or_first);
    assert_eq!(count(&g, &t, Zone::Library), 6, "declined");
}

#[test]
fn harper_recruiter_takes_one_for_each_class() {
    let mut g = multi(4);
    let h = put(&mut g, 0, "Harper Recruiter");
    let t = top(
        &mut g,
        0,
        &[
            "Yotian Medic",
            "Triton Shorestalker",
            "Elvish Warrior",
            "Azure Mage",
        ],
    );
    attack_with(&mut g, &[(h, 2)], |g| {
        assert_eq!(g.pending, Pending::Decide(0));
        assert!(can(g, Action::No), "you may");
        assert!(!knows(g, 2, t[3]), "only you see them");
        Action::Pick(offered(g)[0])
    });
    assert_eq!(
        count(&g, &t, Zone::Hand),
        4,
        "a Cleric, a Rogue, a Warrior and a Wizard"
    );
    assert_eq!(life(&g), [40, 40, 37, 40]);

    // Samut is a Warrior and a Cleric: with her as the Cleric one more Warrior fits, not two.
    let mut g = multi(4);
    let h = put(&mut g, 0, "Harper Recruiter");
    let t = top(
        &mut g,
        0,
        &[
            "Samut, Hazoret's Champion",
            "Elvish Warrior",
            "Highborn Vampire",
            "Murder",
        ],
    );
    let mut seen = Vec::new();
    attack_with(&mut g, &[(h, 2)], |g| {
        seen.push(offered(g).len());
        Action::Pick(offered(g)[0])
    });
    assert_eq!(seen, [3, 2]);
    assert_eq!(count(&g, &t, Zone::Hand), 2);
    assert_eq!(bottom(&g, 0, 2), sorted(&t[2..]));
}

#[test]
fn time_lord_regeneration_finds_the_next_time_lord() {
    let mut g = game_n(4);
    let susan = put(&mut g, 0, "Susan Foreman");
    put(&mut g, 0, "Bear Cub");
    put(&mut g, 2, "The Fifth Doctor");
    let r = hand(&mut g, 0, "Time Lord Regeneration");
    act(&mut g, Action::Cast(r));
    run(&mut g, |g| {
        assert_eq!(object_targets(g), [susan], "a Time Lord you control");
        first(g)
    });
    let t = top(
        &mut g,
        0,
        &[
            "Murder",
            "Elvish Warrior",
            "Dr. Pulaski, Cynical Clinician",
            "The Second Doctor",
            "Opt",
        ],
    );
    shock(&mut g, susan, first);
    assert_eq!(zone(&g, susan), Zone::Graveyard);
    assert_eq!(
        zone(&g, t[3]),
        Zone::Battlefield,
        "a Doctor alone isn't a Time Lord"
    );
    assert_eq!(g.obj(t[3]).controller, 0);
    assert_eq!(bottom(&g, 0, 3), sorted(&t[..3]));
    assert_eq!(g.players[0].library.last(), Some(&t[4]));

    // Only until end of turn.
    let mut g = game2();
    let susan = put(&mut g, 0, "Susan Foreman");
    let r = hand(&mut g, 0, "Time Lord Regeneration");
    cast_with(&mut g, r, first);
    turn_of(&mut g, 5, 0);
    let t = top(&mut g, 0, &["The Second Doctor"]);
    shock(&mut g, susan, first);
    assert_eq!(
        (zone(&g, susan), zone(&g, t[0])),
        (Zone::Graveyard, Zone::Library)
    );
}

#[test]
fn time_lord_regeneration_works_for_whoever_controlled_the_creature_last() {
    // CR 109.5: "For a triggered ability, this is the controller of the object when the ability triggered".
    let mut g = game_n(4);
    let susan = put(&mut g, 0, "Susan Foreman");
    turn_of(&mut g, 5, 2);
    let r = hand(&mut g, 0, "Time Lord Regeneration");
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    cast_with(&mut g, r, pick(vec![obj(susan)]));
    assert_eq!(
        (g.turn, g.step, g.pending),
        (5, Step::Main1, Pending::Priority(2))
    );
    let z = hand(&mut g, 2, "Zealous Conscripts");
    cast_with(&mut g, z, pick(vec![obj(susan)]));
    assert_eq!(g.obj(susan).controller, 2);
    let mine = top(&mut g, 0, &["Murder", "The Second Doctor"]);
    let theirs = top(&mut g, 2, &["Murder", "The Fifth Doctor", "Opt"]);
    while g.pending != Pending::Priority(0) {
        act(&mut g, Action::PassPriority);
    }
    shock(&mut g, susan, first);
    assert_eq!((zone(&g, susan), g.obj(susan).owner), (Zone::Graveyard, 0));
    assert_eq!(count(&g, &mine, Zone::Library), 2, "not the caster's library");
    assert_eq!(
        (zone(&g, theirs[1]), g.obj(theirs[1]).controller),
        (Zone::Battlefield, 2)
    );
    assert_eq!(bottom(&g, 2, 1), [theirs[0]]);
    assert_eq!(g.players[2].library.last(), Some(&theirs[2]));
}

#[test]
fn sly_instigator_goads_and_nothing_blocks_until_your_next_turn() {
    let mut g = multi(4);
    let s = put(&mut g, 0, "Sly Instigator");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 2, "Grizzly Bears");
    put(&mut g, 3, "Elvish Warrior"); // a possible blocker
    act(&mut g, Action::Activate(s, 0));
    run(&mut g, |g| {
        let l = object_targets(g);
        assert!(l.contains(&c) && !l.contains(&mine) && !l.contains(&s));
        Action::Target(obj(c))
    });
    let holds = |g: &Game| g.is_goaded(c) && g.keywords(c).has(Keywords::UNBLOCKABLE);
    assert!(holds(&g) && g.obj(s).tapped);
    turn_of(&mut g, 4, 1);
    assert!(holds(&g));
    turn_of(&mut g, 5, 2);
    advance(&mut g, |g| g.pending == Pending::DeclareAttackers(2));
    assert!(
        !can(&g, Action::AttackPlayer(c, 0)),
        "not the player who goaded it"
    );
    assert!(can(&g, Action::AttackPlayer(c, 1)) && can(&g, Action::AttackPlayer(c, 3)));
    assert!(!can(&g, Action::FinishAttacks), "it must attack");
    act(&mut g, Action::AttackPlayer(c, 3));
    act(&mut g, Action::FinishAttacks);
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 200, "stuck at {:?}", g.pending);
        let a = if matches!(g.pending, Pending::DeclareBlockers(_)) {
            assert_eq!(g.legal_actions(), [Action::FinishBlocks], "it can't be blocked");
            Action::FinishBlocks
        } else {
            Action::PassPriority
        };
        act(&mut g, a);
    }
    assert_eq!(life(&g), [40, 40, 40, 38]);
    turn_of(&mut g, 6, 3);
    assert!(holds(&g), "still, on the last opponent's turn");
    turn_of(&mut g, 7, 0);
    assert!(!g.is_goaded(c) && !g.keywords(c).has(Keywords::UNBLOCKABLE));
}

#[test]
fn artificer_class_levels_up() {
    // Level 1: two Islands, then more, so the discount shows in what can be cast.
    let mut g = game_with(4, 0);
    put(&mut g, 0, "Artificer Class");
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    let (a, b) = (
        hand(&mut g, 0, "Jar of Eyeballs"),
        hand(&mut g, 0, "Jar of Eyeballs"),
    );
    let bear = hand(&mut g, 0, "Merchant of Secrets"); // {2}{U}, no artifact
    assert!(can(&g, Action::Cast(a)), "{{3}} for {{2}}");
    assert!(!can(&g, Action::Cast(bear)));
    cast_with(&mut g, a, first);
    for _ in 0..2 {
        put(&mut g, 0, "Island");
    }
    assert!(!can(&g, Action::Cast(b)), "only the first each turn");
    put(&mut g, 0, "Island");
    assert!(can(&g, Action::Cast(b)));
    for _ in 0..2 {
        put(&mut g, 2, "Island");
    }
    let theirs = hand(&mut g, 2, "Jar of Eyeballs");
    turn_of(&mut g, 5, 2);
    assert!(!can(&g, Action::Cast(theirs)), "yours only");

    // Level 2 and level 3.
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Artificer Class");
    put(&mut g, 2, "Sol Ring");
    put(&mut g, 0, "Memnite");
    let t = top(&mut g, 0, &["Murder", "Forest", "Ornithopter", "Opt"]);
    assert!(!can_activate(&g, c, 1), "level 2 comes first");
    activate(&mut g, c, 0);
    run(&mut g, |g| panic!("asked {:?}", g.decision));
    assert_eq!(zone(&g, t[2]), Zone::Hand);
    assert_eq!(bottom(&g, 0, 2), sorted(&t[..2]));
    assert_eq!(g.players[0].library.last(), Some(&t[3]));
    let mut level2 = g.clone();
    turn_of(&mut level2, 4, 1);
    assert!(tokens(&level2, 0, "Memnite").is_empty(), "not at level 2");
    activate(&mut g, c, 1);
    settle(&mut g);
    turn_of(&mut g, 4, 1);
    assert_eq!(tokens(&g, 0, "Memnite").len(), 1, "a copy of your artifact");
    assert!(tokens(&g, 0, "Sol Ring").is_empty());
    turn_of(&mut g, 7, 0);
    assert_eq!(tokens(&g, 0, "Memnite").len(), 1, "your end step only");
}

#[test]
fn artificer_class_makes_its_copy_even_if_it_left() {
    // CR 113.7a: "Destruction or removal of the source after that time won't affect the ability."
    let mut g = game_n(4);
    let c = put(&mut g, 0, "Artificer Class");
    put(&mut g, 0, "Memnite");
    top(&mut g, 0, &["Ornithopter"]); // for level 2
    for n in 0..2 {
        activate(&mut g, c, n);
        settle(&mut g);
    }
    advance(&mut g, |g| {
        g.step == Step::End && !g.items.is_empty() && g.pending == Pending::Priority(1)
    });
    assert_eq!((g.turn, g.items.len()), (3, 1), "the copy trigger");
    assert!(tokens(&g, 0, "Memnite").is_empty());
    let d = hand(&mut g, 1, "Disenchant");
    cast_with(&mut g, d, pick(vec![obj(c)]));
    assert_eq!(zone(&g, c), Zone::Graveyard);
    assert_eq!(tokens(&g, 0, "Memnite").len(), 1);
}

// ---- lane p910's triggers ----

#[test]
fn mccoy_grows_your_team_for_each_doctor() {
    let mut g = game_with(4, 8);
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let m = hand(&mut g, 0, "McCoy, Not a Bricklayer");
    cast_with(&mut g, m, first);
    let all = |g: &Game| [mine, m, theirs].map(|x| counters(g, x));
    assert_eq!(all(&g), [1, 1, 0]);
    let late = put(&mut g, 0, "Elvish Warrior");
    let lifelink = |g: &Game, x: ObjId| g.keywords(x).has(Keywords::LIFELINK);
    assert!(lifelink(&g, mine) && lifelink(&g, m));
    assert!(!lifelink(&g, late) && !lifelink(&g, theirs));
    g.objects[theirs.0 as usize].counters = 1;
    assert!(!lifelink(&g, theirs), "creatures you control");
    g.objects[theirs.0 as usize].counters = 0;
    let bear = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, bear, first);
    assert_eq!(all(&g), [1, 1, 0], "not a Doctor");
    let p = hand(&mut g, 0, "Dr. Pulaski, Cynical Clinician");
    cast_with(&mut g, p, first);
    assert_eq!(all(&g), [2, 2, 0]);
    assert_eq!(
        (counters(&g, p), counters(&g, late)),
        (1, 1),
        "each creature you control"
    );
    assert!(lifelink(&g, late));
    // An opponent's Doctor.
    turn_of(&mut g, 5, 2);
    let p = hand(&mut g, 2, "Dr. Pulaski, Cynical Clinician");
    cast_with(&mut g, p, first);
    assert_eq!(all(&g), [2, 2, 0]);
}

#[test]
fn sam_kirk_investigates_opponents_creature_spells() {
    let mut g = game_n(4);
    put(&mut g, 0, "Sam Kirk, Xenoanthropologist");
    let clues = |g: &Game| [0, 1, 2, 3].map(|q| tokens(g, q, "Clue").len());
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(clues(&g), [0; 4], "your own spell");
    turn_of(&mut g, 5, 2);
    let r = hand(&mut g, 2, "Sol Ring");
    cast_with(&mut g, r, first);
    assert_eq!(clues(&g), [0; 4], "no creature spell");
    let b = hand(&mut g, 2, "Grizzly Bears");
    act(&mut g, Action::Cast(b));
    // Ruling (2026-10-07): the ability "resolves before the spell that caused it to trigger".
    let mut guard = 0;
    while clues(&g) == [0; 4] {
        guard += 1;
        assert!(guard < 20, "no Clue");
        act(&mut g, Action::PassPriority);
    }
    assert_eq!((clues(&g), zone(&g, b)), ([1, 0, 0, 0], Zone::Stack));
    settle(&mut g);
    assert_eq!((clues(&g), zone(&g, b)), ([1, 0, 0, 0], Zone::Battlefield));
}

/// Seat `p` casts a new `name` with this X; everything resolves.
fn cast_x(g: &mut Game, p: usize, name: &str, x: u8) -> ObjId {
    let c = hand(g, p, name);
    act(g, Action::CastX(c, x));
    settle(g);
    c
}

#[test]
fn lattice_library_makes_fractals_as_large_as_its_study() {
    let mut g = game_with(2, 8);
    let l = cast_x(&mut g, 0, "Lattice Library", 3);
    assert_eq!(own(&g, l), 3);
    let sizes =
        |g: &Game| -> Vec<(i32, i32)> { tokens(g, 0, "Fractal").into_iter().map(|t| pt(g, t)).collect() };
    assert_eq!(sizes(&g), [(3, 3)]);
    let t = tokens(&g, 0, "Fractal")[0];
    assert_eq!(counters(&g, t), 3);
    assert_eq!(g.def_of(t).colors, [false, true, false, false, true]);
    // Ruling (2026-03-20): Lattice Library itself was this turn's first spell with {X}.
    cast_x(&mut g, 0, "Secure the Wastes", 1);
    assert_eq!(sizes(&g).len(), 1);
    turn_of(&mut g, 4, 1);
    cast_x(&mut g, 1, "Secure the Wastes", 1);
    assert_eq!(sizes(&g).len(), 1, "an opponent's spell");
    turn_of(&mut g, 5, 0);
    let b = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, b, first);
    assert_eq!(sizes(&g).len(), 1, "no {{X}}");
    // Ruling: the ability "resolves before the spell that caused it to trigger".
    let s = hand(&mut g, 0, "Secure the Wastes");
    act(&mut g, Action::CastX(s, 2));
    let mut guard = 0;
    while sizes(&g).len() == 1 {
        guard += 1;
        assert!(guard < 20, "no Fractal");
        act(&mut g, Action::PassPriority);
    }
    assert_eq!((sizes(&g), zone(&g, s)), (vec![(3, 3), (3, 3)], Zone::Stack));
    settle(&mut g);
    cast_x(&mut g, 0, "Secure the Wastes", 1);
    assert_eq!(sizes(&g).len(), 2, "the first each turn");
}

#[test]
fn lattice_library_counts_its_study_as_it_last_existed() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Lattice Library");
    act(&mut g, Action::CastX(l, 2));
    let mut guard = 0;
    while zone(&g, l) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(&mut g, Action::PassPriority);
    }
    assert!(tokens(&g, 0, "Fractal").is_empty(), "its trigger is on the stack");
    let d = hand(&mut g, 0, "Disenchant");
    cast_with(&mut g, d, pick(vec![obj(l)]));
    assert_eq!((zone(&g, l), own(&g, l)), (Zone::Graveyard, 0));
    let t = tokens(&g, 0, "Fractal");
    assert_eq!((t.len(), pt(&g, t[0])), (1, (2, 2)));
}

/// Casts Lattice Library with this X and stops with its enters trigger on the stack.
fn library_entering(g: &mut Game, x: u8) -> ObjId {
    let l = hand(g, 0, "Lattice Library");
    act(g, Action::CastX(l, x));
    let mut guard = 0;
    while zone(g, l) != Zone::Battlefield || g.pending != Pending::Priority(0) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
    assert!(tokens(g, 0, "Fractal").is_empty(), "its trigger is on the stack");
    l
}

#[test]
fn lattice_library_that_came_back_isnt_the_one_that_triggered() {
    // CR 400.7: a new object with no memory of the old one; CR 608.2h: "the effect uses the object's
    // last known information".
    let mut g = game_with(2, 8);
    let l = library_entering(&mut g, 3);
    let f = hand(&mut g, 0, "Flicker of Fate");
    cast_with(&mut g, f, pick(vec![obj(l)]));
    assert_eq!(
        (zone(&g, l), own(&g, l)),
        (Zone::Battlefield, 0),
        "a new Library, X = 0"
    );
    let t = tokens(&g, 0, "Fractal");
    assert_eq!(t.len(), 1, "the new one's own Fractal is a 0/0 and died");
    assert_eq!(pt(&g, t[0]), (3, 3), "the old one's three counters");
}

#[test]
fn lattice_library_asks_about_mirrormind_crown() {
    // "You may instead create that many tokens that are copies of equipped creature": the counters go on
    // what was created.
    for (answer, name, size) in [(Action::Yes, "Bear Cub", (5, 5)), (Action::No, "Fractal", (3, 3))] {
        let mut g = game_n(4);
        let bear = put(&mut g, 0, "Bear Cub");
        let crown = put(&mut g, 0, "Mirrormind Crown");
        let z = g.obj(bear).zcc;
        g.objects[crown.0 as usize].attached_to = Some((bear, z));
        library_entering(&mut g, 3);
        let mut asked = 0;
        run(&mut g, |g| {
            asked += 1;
            assert!(matches!(
                g.decision,
                Some(Decision::MirrormindCopies { player: 0, .. })
            ));
            assert_eq!(g.pending, Pending::Decide(0));
            answer
        });
        assert_eq!(asked, 1);
        let made: Vec<ObjId> = g.permanents(0).filter(|&x| g.is_token(x)).collect();
        assert_eq!(made.len(), 1);
        assert_eq!(g.def_of(made[0]).name, name);
        assert_eq!((counters(&g, made[0]), pt(&g, made[0])), (3, size));
        assert_eq!((counters(&g, bear), pt(&g, bear)), (0, (2, 2)));
    }
}

#[test]
fn lattice_library_with_no_study_counters() {
    let mut g = game2();
    let l = cast_x(&mut g, 0, "Lattice Library", 0);
    assert_eq!((zone(&g, l), own(&g, l)), (Zone::Battlefield, 0));
    assert!(tokens(&g, 0, "Fractal").is_empty(), "a 0/0 with no counters dies");
}
