//! Cards push 4, core lane actcost: cards with unusual ability costs or payments made on resolution.
//! Scripts in src/scripts/w4_c_actcost.rs; the engine piece's own tests are bolt-core/tests/w4c_actcost.rs.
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

fn ob(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    &g.objects[id.0 as usize]
}

/// Gives these answers in order, each as soon as it's legal; the first legal one meanwhile.
fn seq(want: Vec<Action>) -> impl FnMut(&Game) -> Action {
    let mut want: std::collections::VecDeque<Action> = want.into();
    move |g: &Game| {
        let l = g.legal_actions();
        match want.front() {
            Some(a) if l.contains(a) => want.pop_front().unwrap(),
            _ => l[0],
        }
    }
}

/// Activates ability `n` of `id`, naming `first` if the cost has objects, answers, and resolves it.
fn use_ability(g: &mut Game, id: ObjId, n: usize, first: Option<ObjId>, answers: Vec<Action>) {
    act(
        g,
        match first {
            Some(x) => Action::ActivateWith(id, n, x),
            None => Action::Activate(id, n),
        },
    );
    run(g, seq(answers));
}

/// What's offered to pay the first part of ability `n` of `id`.
fn offered(g: &Game, id: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(i, k, x) if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn at(g: &Game, id: ObjId) -> Zone {
    ob(g, id).zone
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

/// Seat 0 attacks seat `q` with these creatures; stops with the attack triggers waiting.
fn attack(g: &mut Game, q: usize, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    for &a in attackers {
        act(
            g,
            if g.n_players() > 2 {
                Action::AttackPlayer(a, q)
            } else {
                Action::Attack(a)
            },
        );
    }
    act(g, Action::FinishAttacks);
}

/// Seat 0 with priority on someone else's turn.
fn others_turn(g: &mut Game) {
    advance(g, |g| g.active != 0 && g.pending == Pending::Priority(0));
}

#[test]
fn every_lane_w4_c_actcost_card_is_supported() {
    // Waiting for push 3's merge (still claimed): Multani, Yavimaya's Avatar and Towering Titan
    // (counts), Metalwork Colossus (cast cost), Halo Fountain and Glass-Cast Heart (tokens), Moxite
    // Refinery (counters).
    for &name in bolt_cards::scripts::W4_C_ACTCOST_SCRIPTED {
        supported(name);
    }
}

#[test]
fn millikin_mills_for_mana() {
    let mut g = game2();
    let m = put(&mut g, 0, "Millikin");
    let library = g.players[0].library.len();
    act(&mut g, Action::Activate(m, 0));
    assert!(ob(&g, m).tapped && g.items.is_empty(), "a mana ability: no stack");
    assert_eq!(g.players[0].library.len(), library - 1);
    assert_eq!(g.players[0].graveyard.len(), 1);
    assert_eq!(g.players[0].pool.len(), 1);

    let mut g = game2();
    let m = put(&mut g, 0, "Millikin");
    g.players[0].library.clear();
    assert!(!can(&g, Action::Activate(m, 0)), "no card to mill (CR 701.17b)");
}

#[test]
fn mount_doom_destroys_all_but_two_creatures() {
    let mut g = game2();
    let doom = put(&mut g, 0, "Mount Doom");
    put(&mut g, 0, "Sol Ring");
    assert!(offered(&g, doom, 2).is_empty(), "Sol Ring isn't legendary");
    let mox = put(&mut g, 0, "Mox Amber");
    let mine: Vec<ObjId> = (0..2).map(|_| put(&mut g, 0, "Grizzly Bears")).collect();
    let theirs: Vec<ObjId> = (0..2).map(|_| put(&mut g, 1, "Serra Angel")).collect();
    assert_eq!(offered(&g, doom, 2), vec![mox]);
    use_ability(
        &mut g,
        doom,
        2,
        Some(mox),
        vec![Action::Pick(mine[0]), Action::Pick(theirs[1])],
    );
    assert_eq!((at(&g, doom), at(&g, mox)), (Zone::Graveyard, Zone::Graveyard));
    assert_eq!(
        (at(&g, mine[0]), at(&g, theirs[1])),
        (Zone::Battlefield, Zone::Battlefield)
    );
    assert_eq!(
        (at(&g, mine[1]), at(&g, theirs[0])),
        (Zone::Graveyard, Zone::Graveyard)
    );

    let mut g = game2();
    let doom = put(&mut g, 0, "Mount Doom");
    use_ability(&mut g, doom, 0, None, vec![Action::Mode(1)]);
    assert_eq!((life(&g), g.players[0].pool.len()), (vec![39, 40], 1));
}

#[test]
fn mount_doom_at_four_seats() {
    let mut g = multi(4);
    let doom = put(&mut g, 0, "Mount Doom");
    use_ability(&mut g, doom, 1, None, vec![]);
    assert_eq!(life(&g), vec![40, 39, 39, 39]);
    let doom = put(&mut g, 0, "Mount Doom");
    let mox = put(&mut g, 0, "Mox Amber");
    let bears: Vec<ObjId> = (0..4).map(|p| put(&mut g, p, "Grizzly Bears")).collect();
    use_ability(
        &mut g,
        doom,
        2,
        Some(mox),
        vec![Action::Pick(bears[2]), Action::No],
    );
    let left: Vec<bool> = bears.iter().map(|&b| at(&g, b) == Zone::Battlefield).collect();
    assert_eq!(left, vec![false, false, true, false]);
}

#[test]
fn marwyn_sacrifices_an_artifact_or_land() {
    let mut g = game2();
    let m = put(&mut g, 0, "Marwyn, the Clearcutter");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let forest = named(&g, 0, "Forest")[0];
    let can_pay = offered(&g, m, 0);
    assert!(can_pay.contains(&ring) && can_pay.contains(&forest));
    assert!(!can_pay.contains(&bears) && !can_pay.contains(&m));
    let n = hand_len(&g, 0);
    use_ability(&mut g, m, 0, Some(forest), vec![]);
    assert_eq!((at(&g, forest), hand_len(&g, 0)), (Zone::Graveyard, n + 1));
}

#[test]
fn rust_harvester_grows_then_hits_any_target() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let r = put(&mut g, 0, "Rust Harvester");
        graveyard(&mut g, 0, "Grizzly Bears");
        assert!(offered(&g, r, 0).is_empty());
        let ring = graveyard(&mut g, 0, "Sol Ring");
        use_ability(&mut g, r, 0, Some(ring), vec![Action::Target(Target::Player(q))]);
        assert_eq!((at(&g, ring), pt(&g, r)), (Zone::Exile, (2, 2)));
        let want: Vec<i32> = (0..seats).map(|p| if p == q { 38 } else { 40 }).collect();
        assert_eq!(life(&g), want);
    }
}

#[test]
fn postmortem_professor_returns_and_drains() {
    let mut g = game2();
    let p = graveyard(&mut g, 0, "Postmortem Professor");
    graveyard(&mut g, 0, "Grizzly Bears");
    assert!(offered(&g, p, 0).is_empty(), "no instant or sorcery card");
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    use_ability(&mut g, p, 0, Some(bolt), vec![]);
    assert_eq!((at(&g, p), at(&g, bolt)), (Zone::Battlefield, Zone::Exile));

    let mut g = multi(4);
    let p = put(&mut g, 0, "Postmortem Professor");
    attack(&mut g, 2, &[p]);
    settle(&mut g);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn earthrumbler_becomes_a_creature_until_end_of_turn() {
    let mut g = game2();
    let e = put(&mut g, 0, "Earthrumbler");
    graveyard(&mut g, 0, "Lightning Bolt");
    assert!(offered(&g, e, 0).is_empty());
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    use_ability(&mut g, e, 0, Some(bears), vec![]);
    assert!(g.types_of(e).creature && g.types_of(e).artifact);
    assert_eq!((at(&g, bears), pt(&g, e)), (Zone::Exile, (7, 6)));
    turn_of(&mut g, 4, 1);
    assert!(!g.types_of(e).creature);
}

#[test]
fn solitary_cell_exiles_and_discards_a_legendary_card() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let bears = put(&mut g, q, "Grizzly Bears");
        let angel = put(&mut g, q, "Serra Angel");
        let c = hand(&mut g, 0, "Solitary Cell");
        cast_with(&mut g, c, |g| {
            assert!(!object_targets(g).contains(&angel), "mana value 5");
            pick(vec![Target::Object(bears)])(g)
        });
        assert_eq!(at(&g, bears), Zone::Exile);
        hand(&mut g, 0, "Sol Ring");
        assert!(offered(&g, c, 0).is_empty());
        let mox = hand(&mut g, 0, "Mox Amber");
        let n = hand_len(&g, 0);
        use_ability(&mut g, c, 0, Some(mox), vec![]);
        assert_eq!((at(&g, mox), hand_len(&g, 0)), (Zone::Graveyard, n));
        g.move_card(c, Zone::Graveyard);
        assert_eq!(at(&g, bears), Zone::Battlefield);
    }
}

#[test]
fn radiant_lotus_gives_a_player_three_mana_for_each_artifact() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let lotus = put(&mut g, 0, "Radiant Lotus");
        let ring = put(&mut g, 0, "Sol Ring");
        let thopter = put(&mut g, 0, "Ornithopter");
        assert_eq!(offered(&g, lotus, 0), vec![lotus, ring, thopter]);
        use_ability(
            &mut g,
            lotus,
            0,
            Some(ring),
            vec![
                Action::Pick(thopter),
                Action::Yes,
                Action::Target(Target::Player(q)),
                Action::Mode(3),
            ],
        );
        assert_eq!(
            (at(&g, ring), at(&g, thopter)),
            (Zone::Graveyard, Zone::Graveyard)
        );
        assert!(at(&g, lotus) == Zone::Battlefield && ob(&g, lotus).tapped);
        let pools: Vec<usize> = (0..seats).map(|p| g.players[p].pool.len()).collect();
        assert_eq!(
            pools,
            (0..seats).map(|p| if p == q { 6 } else { 0 }).collect::<Vec<_>>()
        );
        assert!(g.players[q]
            .pool
            .iter()
            .all(|m| m.colors == [false, false, false, true, false]));
    }
}

#[test]
fn basri_is_exerted_for_a_cat_and_protects_cats_when_cycled() {
    let mut g = game2();
    let b = put(&mut g, 0, "Basri, Tomorrow's Champion");
    use_ability(&mut g, b, 0, None, vec![]);
    let cat = tokens(&g, 0, "Cat")[0];
    assert!(g.keywords(cat).has(Keywords::LIFELINK));
    let c = hand(&mut g, 0, "Basri, Tomorrow's Champion");
    let n = hand_len(&g, 0);
    use_ability(&mut g, c, 1, None, vec![]);
    assert_eq!((at(&g, c), hand_len(&g, 0)), (Zone::Graveyard, n));
    assert!(g.keywords(cat).has(Keywords::HEXPROOF) && g.keywords(cat).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(b).has(Keywords::HEXPROOF));
    turn_of(&mut g, 5, 0);
    assert!(
        ob(&g, b).tapped,
        "exerted: it doesn't untap in your next untap step"
    );
    assert!(!g.keywords(cat).has(Keywords::HEXPROOF));
    turn_of(&mut g, 7, 0);
    assert!(!ob(&g, b).tapped);
}

#[test]
fn katara_water_tribes_hope_waterbends_for_x() {
    let mut g = game2();
    let k = hand(&mut g, 0, "Katara, Water Tribe's Hope");
    cast_with(&mut g, k, first);
    let ally = tokens(&g, 0, "Ally")[0];
    let x = |x| Action::ActivateX {
        id: k,
        n: 0,
        victim: None,
        x,
    };
    // Twenty lands, Katara and the Ally can pay for 22.
    assert!(!can(&g, x(0)) && can(&g, x(1)) && can(&g, x(22)) && !can(&g, x(23)));
    let theirs = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, x(4));
    run(
        &mut g,
        seq(vec![Action::Pick(k), Action::Pick(ally), Action::Yes]),
    );
    assert!(ob(&g, k).tapped && ob(&g, ally).tapped);
    let tapped_lands = g
        .permanents(0)
        .filter(|&l| g.types_of(l).land && ob(&g, l).tapped)
        .count();
    assert_eq!(tapped_lands, 7, "five for Katara, two for X");
    assert_eq!(
        (pt(&g, k), pt(&g, ally), pt(&g, theirs)),
        ((4, 4), (4, 4), (2, 2))
    );
    others_turn(&mut g);
    assert_eq!(pt(&g, k), (3, 3));
    assert!(!can(&g, x(1)), "only during your turn");
}

#[test]
fn katara_bending_prodigy_grows_when_tapped() {
    let mut g = game2();
    let k = put(&mut g, 0, "Katara, Bending Prodigy");
    let n = hand_len(&g, 0);
    use_ability(&mut g, k, 0, None, vec![Action::Pick(k), Action::Yes]);
    assert_eq!((hand_len(&g, 0), ob(&g, k).tapped), (n + 1, true));
    turn_of(&mut g, 4, 1);
    assert_eq!(ob(&g, k).counters, 1);
    turn_of(&mut g, 6, 1);
    assert_eq!(ob(&g, k).counters, 1, "untapped at the end of turn 5");
}

#[test]
fn flexible_waterbender_becomes_5_2() {
    let mut g = game2();
    let w = put(&mut g, 0, "Flexible Waterbender");
    g.objects[w.0 as usize].counters = 1;
    use_ability(&mut g, w, 0, None, vec![Action::Yes]);
    assert_eq!(pt(&g, w), (6, 3), "base 5/2 and a counter");
    assert!(!ob(&g, w).tapped, "paid with mana alone");
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, w), (3, 6));
}

#[test]
fn foggy_swamp_vinebender_grows_on_your_turn() {
    let mut g = game2();
    let v = put(&mut g, 0, "Foggy Swamp Vinebender");
    use_ability(&mut g, v, 0, None, vec![Action::Yes]);
    assert_eq!(pt(&g, v), (5, 4));
    others_turn(&mut g);
    assert!(!can(&g, Action::Activate(v, 0)));
}

#[test]
fn geyser_leaper_loots() {
    let mut g = game2();
    let l = put(&mut g, 0, "Geyser Leaper");
    let n = hand_len(&g, 0);
    use_ability(&mut g, l, 0, None, vec![Action::Yes]);
    assert_eq!((hand_len(&g, 0), g.players[0].graveyard.len()), (n, 1));
}

#[test]
fn giant_koi_cant_be_blocked_and_cycles_for_an_island() {
    let mut g = game2();
    let k = put(&mut g, 0, "Giant Koi");
    use_ability(&mut g, k, 0, None, vec![Action::Yes]);
    assert!(g.keywords(k).has(Keywords::UNBLOCKABLE));
    let c = hand(&mut g, 0, "Giant Koi");
    let island = g.add_card(0, cid("Island"), Zone::Library);
    use_ability(&mut g, c, 1, None, vec![Action::Pick(island)]);
    assert_eq!((at(&g, c), at(&g, island)), (Zone::Graveyard, Zone::Hand));
    turn_of(&mut g, 4, 1);
    assert!(!g.keywords(k).has(Keywords::UNBLOCKABLE));
}

#[test]
fn invasion_submersible_stays_a_creature_and_exhausts() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let s = hand(&mut g, 0, "Invasion Submersible");
    cast_with(&mut g, s, pick(vec![Target::Object(ring)]));
    assert_eq!(at(&g, ring), Zone::Hand);
    assert!(!g.types_of(s).creature);
    use_ability(&mut g, s, 0, None, vec![Action::Yes]);
    assert!(g.types_of(s).creature && g.types_of(s).artifact);
    assert_eq!(pt(&g, s), (3, 3));
    turn_of(&mut g, 5, 0);
    assert!(g.types_of(s).creature, "no duration");
    assert!(!can(&g, Action::Activate(s, 0)), "exhausted");
}

#[test]
fn water_tribe_rallier_finds_a_small_creature() {
    let mut g = game2();
    let r = put(&mut g, 0, "Water Tribe Rallier");
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let angel = g.add_card(0, cid("Serra Angel"), Zone::Library);
    act(&mut g, Action::Activate(r, 0));
    act(&mut g, Action::Yes);
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(angel)), "power 4");
        seq(vec![Action::Pick(bears)])(g)
    });
    assert_eq!((at(&g, bears), at(&g, angel)), (Zone::Hand, Zone::Library));
}

#[test]
fn aangs_iceberg_gives_back_what_it_exiled() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let i = hand(&mut g, 0, "Aang's Iceberg");
    cast_with(&mut g, i, pick(vec![Target::Object(bears)]));
    assert_eq!(at(&g, bears), Zone::Exile);
    act(&mut g, Action::Activate(i, 0));
    let mut scried = false;
    run(&mut g, |g| {
        scried |= g.pending == Pending::Decide(0) && at(g, i) == Zone::Graveyard;
        yes_or_first(g)
    });
    assert!(scried);
    assert_eq!((at(&g, i), at(&g, bears)), (Zone::Graveyard, Zone::Battlefield));
}

#[test]
fn waterbending_lesson_discards_unless_you_waterbend() {
    for (pay, kept) in [(Action::Yes, 3), (Action::No, 2)] {
        let mut g = game2();
        let l = hand(&mut g, 0, "Waterbending Lesson");
        let n = hand_len(&g, 0) - 1;
        cast_with(&mut g, l, seq(vec![pay]));
        assert_eq!(hand_len(&g, 0), n + kept);
    }
}

#[test]
fn ulamogs_dreadsire_wants_a_real_permanent() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Ulamog's Dreadsire");
    use_ability(&mut g, mine, 0, None, vec![]);
    let eldrazi = tokens(&g, 0, "Eldrazi")[0];
    assert_eq!(pt(&g, eldrazi), (10, 10));
    let theirs = put(&mut g, 1, "Ulamog's Dreadsire");
    let ring = put(&mut g, 0, "Sol Ring");
    let mut h = g.clone();
    let m = hand(&mut g, 0, "Murder");
    let mut asked = false;
    cast_with(&mut g, m, |g| {
        if let Some(Decision::PayWardSacrifice { .. }) = g.decision {
            asked = true;
            // Not the token (mana value 0) or the lands.
            assert!(!can(g, Action::Pick(eldrazi)) && !can(g, Action::Pick(named(g, 0, "Forest")[0])));
            assert!(can(g, Action::Pick(mine)));
            return Action::Pick(ring);
        }
        pick(vec![Target::Object(theirs)])(g)
    });
    assert!(asked);
    assert_eq!((at(&g, ring), at(&g, theirs)), (Zone::Graveyard, Zone::Graveyard));

    // With nothing to sacrifice but a token and lands, the spell is countered.
    h.move_card(mine, Zone::Graveyard);
    h.move_card(ring, Zone::Graveyard);
    let m = hand(&mut h, 0, "Murder");
    cast_with(&mut h, m, pick(vec![Target::Object(theirs)]));
    assert_eq!((at(&h, m), at(&h, theirs)), (Zone::Graveyard, Zone::Battlefield));
}

#[test]
fn raubahns_ward_reads_his_power_as_it_resolves() {
    let mut g = game2();
    let r = put(&mut g, 1, "Raubahn, Bull of Ala Mhigo");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(r)));
    let mut dead = g.clone();
    g.objects[r.0 as usize].counters = 1; // 3/3 by the time ward resolves
    let mut no = g.clone();
    run(&mut g, yes_or_first);
    assert_eq!((life(&g), at(&g, r)), (vec![37, 40], Zone::Graveyard));
    run(&mut no, no_or_first);
    assert_eq!((life(&no), at(&no, r)), (vec![40, 40], Zone::Battlefield));

    // He's gone before ward resolves: his power as he left, 2 (CR 608.2h).
    let murder = hand(&mut dead, 1, "Murder");
    act(&mut dead, Action::PassPriority);
    act(&mut dead, Action::Cast(murder));
    act(&mut dead, Action::Target(Target::Object(r)));
    run(&mut dead, yes_or_first);
    assert_eq!((life(&dead), at(&dead, r)), (vec![38, 40], Zone::Graveyard));
}

#[test]
fn raubahn_hands_equipment_to_an_attacker() {
    let mut g = game2();
    let r = put(&mut g, 0, "Raubahn, Bull of Ala Mhigo");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Llanowar Elves");
    let axe = put(&mut g, 0, "Bonesplitter");
    attack(&mut g, 1, &[r, bears]);
    assert!(!object_targets(&g).contains(&idle));
    run(&mut g, pick(vec![Target::Object(bears), Target::Object(axe)]));
    assert_eq!(ob(&g, axe).attached_to.map(|e| e.0), Some(bears));
    assert_eq!(pt(&g, bears), (4, 2));
}

#[test]
fn miara_pays_mana_and_life_for_a_card() {
    let mut g = game2();
    put(&mut g, 0, "Miara, Thorn of the Glade");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let mut no = g.clone();
    let mut poor = g.clone();
    let n = hand_len(&g, 0) - 1;
    cast_with(
        &mut g,
        bolt,
        seq(vec![Action::Target(Target::Object(elves)), Action::Yes]),
    );
    assert_eq!((life(&g), hand_len(&g, 0)), (vec![39, 40], n + 1));
    cast_with(
        &mut no,
        bolt,
        seq(vec![Action::Target(Target::Object(elves)), Action::No]),
    );
    assert_eq!((life(&no), hand_len(&no, 0)), (vec![40, 40], n));
    // {1} without the mana: no choice, and no life paid.
    let red = named(&poor, 0, "Mountain")[0];
    let lands: Vec<ObjId> = poor
        .permanents(0)
        .filter(|&l| poor.types_of(l).land && l != red)
        .collect();
    for l in lands {
        poor.objects[l.0 as usize].tapped = true;
    }
    cast_with(&mut poor, bolt, pick(vec![Target::Object(elves)]));
    assert_eq!((life(&poor), hand_len(&poor, 0)), (vec![40, 40], n));
}

#[test]
fn tranquil_frillback_chooses_as_many_modes_as_it_paid_for() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let ring = put(&mut g, q, "Sol Ring");
        put(&mut g, q, "Grizzly Bears");
        for p in 0..seats {
            graveyard(&mut g, p, "Grizzly Bears");
        }
        let f = hand(&mut g, 0, "Tranquil Frillback");
        let mut paid = false;
        let mut chose = false;
        cast_with(&mut g, f, |g| {
            if !paid {
                paid = true;
                assert!(can(g, Action::Mode(3)) && !can(g, Action::Mode(0)) && can(g, Action::No));
                return Action::Mode(2);
            }
            if !chose {
                chose = true;
                assert!(can(g, Action::Mode(0)) && !can(g, Action::Mode(7)), "up to two");
                return Action::Mode(3); // the artifact and the graveyard
            }
            pick(vec![Target::Object(ring), Target::Player(q)])(g)
        });
        // Destroyed, then exiled with the rest of its owner's graveyard.
        assert_eq!(at(&g, ring), Zone::Exile);
        for p in 0..seats {
            assert_eq!(g.players[p].graveyard.is_empty(), p == q, "{p}");
        }
        assert_eq!(life(&g), vec![40; seats]);
    }
}

#[test]
fn killer_service_trades_a_token_for_a_rhino() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let k = hand(&mut g, 0, "Killer Service");
        cast_with(&mut g, k, first);
        let foods = tokens(&g, 0, "Food");
        assert_eq!(foods.len(), seats - 1);
        advance(&mut g, |g| matches!(g.pending, Pending::Decide(0)));
        assert!(!can(&g, Action::Pick(k)), "not a token");
        let mut no = g.clone();
        act(&mut g, Action::Pick(foods[0]));
        settle(&mut g);
        let rhino = tokens(&g, 0, "Rhino Warrior")[0];
        assert_eq!((pt(&g, rhino), tokens(&g, 0, "Food").len()), ((4, 4), seats - 2));
        act(&mut no, Action::No);
        settle(&mut no);
        assert_eq!(tokens(&no, 0, "Food").len(), seats - 1);
        assert!(tokens(&no, 0, "Rhino Warrior").is_empty());
    }
}

#[test]
fn flameblast_dragon_pays_x_as_the_trigger_resolves() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let d = put(&mut g, 0, "Flameblast Dragon");
        attack(&mut g, q, &[d]);
        act(&mut g, Action::Target(Target::Player(q)));
        let mut no = g.clone();
        run(&mut g, seq(vec![Action::Mode(6)]));
        let want: Vec<i32> = (0..seats).map(|p| if p == q { 34 } else { 40 }).collect();
        assert_eq!(life(&g), want);
        let tapped = |g: &Game| g.permanents(0).filter(|&l| l != d && ob(g, l).tapped).count();
        assert_eq!(tapped(&g), 7, "{{6}}{{R}}");
        run(&mut no, seq(vec![Action::No]));
        assert_eq!((life(&no), tapped(&no)), (vec![40; seats], 0));
    }
}

#[test]
fn command_bridge_taps_something_or_goes() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Command Bridge");
    act(&mut g, Action::PlayLand(b));
    let mut no = g.clone();
    let mut bare = g.clone();
    let forest = named(&g, 0, "Forest")[0];
    run(&mut g, |g| {
        assert!(!can(g, Action::Pick(b)), "it entered tapped");
        Action::Pick(forest)
    });
    assert!(ob(&g, forest).tapped && at(&g, b) == Zone::Battlefield);
    run(&mut no, no_or_first);
    assert_eq!(at(&no, b), Zone::Graveyard);
    let all: Vec<ObjId> = bare.permanents(0).collect();
    for x in all {
        bare.objects[x.0 as usize].tapped = true;
    }
    settle(&mut bare);
    assert_eq!(at(&bare, b), Zone::Graveyard, "nothing untapped");
}

#[test]
fn ravenous_rotbelly_makes_each_opponent_match() {
    for seats in [2, 4] {
        let mut g = multi(seats);
        let ghoul = put(&mut g, 0, "Diregraf Ghoul");
        let crawler = put(&mut g, 0, "Gravecrawler");
        let elves = put(&mut g, 0, "Llanowar Elves");
        for p in 1..seats {
            for _ in 0..3 {
                put(&mut g, p, "Grizzly Bears");
            }
        }
        let r = hand(&mut g, 0, "Ravenous Rotbelly");
        cast_with(&mut g, r, |g| {
            assert!(!can(g, Action::Pick(elves)));
            [Action::Pick(ghoul), Action::Pick(crawler), Action::Yes]
                .into_iter()
                .find(|&a| can(g, a))
                .unwrap_or_else(|| first(g))
        });
        assert_eq!(
            (at(&g, ghoul), at(&g, crawler), at(&g, r)),
            (Zone::Graveyard, Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(at(&g, elves), Zone::Battlefield);
        for p in 1..seats {
            assert_eq!(named(&g, p, "Grizzly Bears").len(), 1, "seat {p}");
        }
    }
}

#[test]
fn bullseye_trades_an_artifact_or_a_nonland_card_for_damage() {
    for (seats, q) in [(2, 1), (4, 2)] {
        let mut g = multi(seats);
        let ring = put(&mut g, 0, "Sol Ring");
        let forest = hand(&mut g, 0, "Forest");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let b = hand(&mut g, 0, "Bullseye, Death Dealer");
        act(&mut g, Action::Cast(b));
        let mut asked = false;
        run(&mut g, |g| {
            if !asked {
                asked = true;
                assert!(can(g, Action::Pick(ring)) && !can(g, Action::Pick(forest)));
                assert!(can(g, Action::No));
                return Action::Pick(bears);
            }
            pick(vec![Target::Player(q)])(g) // chosen after the card was discarded
        });
        assert_eq!(
            (at(&g, bears), at(&g, ring)),
            (Zone::Graveyard, Zone::Battlefield)
        );
        assert_eq!(g.players[q].life, 38);
        g.objects[b.0 as usize].since_turn = 0;
        assert_eq!(offered(&g, b, 0), vec![ring]);
        use_ability(&mut g, b, 0, Some(ring), vec![Action::Target(Target::Player(q))]);
        let want: Vec<i32> = (0..seats).map(|p| if p == q { 36 } else { 40 }).collect();
        assert_eq!((at(&g, ring), life(&g)), (Zone::Graveyard, want));
    }
}

#[test]
fn ice_cream_kitty_eats_a_creature_or_token() {
    let mut g = game2();
    let k = put(&mut g, 0, "Ice Cream Kitty");
    let ring = put(&mut g, 0, "Sol Ring");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let s = hand(&mut g, 0, "Killer Service");
    cast_with(&mut g, s, first);
    let food = tokens(&g, 0, "Food")[0];
    let can_pay = offered(&g, k, 0);
    assert!(can_pay.contains(&bears) && can_pay.contains(&food));
    assert!(!can_pay.contains(&k) && !can_pay.contains(&ring));
    let n = hand_len(&g, 0);
    use_ability(&mut g, k, 0, Some(food), vec![]);
    assert_eq!((hand_len(&g, 0), tokens(&g, 0, "Food").len()), (n + 1, 0));
    use_ability(&mut g, k, 1, None, vec![]);
    assert_eq!((at(&g, k), life(&g)), (Zone::Graveyard, vec![43, 40]));
}

#[test]
fn urban_retreat_comes_from_hand_for_a_tapped_creature() {
    let mut g = game2();
    let u = hand(&mut g, 0, "Urban Retreat");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(offered(&g, u, 0).is_empty(), "nothing tapped");
    g.objects[bears.0 as usize].tapped = true;
    use_ability(&mut g, u, 0, Some(bears), vec![]);
    assert_eq!((at(&g, u), at(&g, bears)), (Zone::Battlefield, Zone::Hand));
    assert!(ob(&g, u).tapped);
}

#[test]
fn page_discards_a_namesake_for_an_instant_or_sorcery() {
    let mut g = game2();
    let p = put(&mut g, 0, "Page, Loose Leaf");
    hand(&mut g, 0, "Sol Ring");
    assert!(offered(&g, p, 0).is_empty());
    let twin = hand(&mut g, 0, "Page, Loose Leaf");
    let deep = g.add_card(0, cid("Shock"), Zone::Library);
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    let n = g.players[0].library.len();
    use_ability(&mut g, p, 0, Some(twin), vec![]);
    assert_eq!((at(&g, twin), at(&g, bolt)), (Zone::Graveyard, Zone::Hand));
    let library = &g.players[0].library;
    assert_eq!(
        (library.len(), library[0]),
        (n - 1, bears),
        "the rest on the bottom"
    );
    assert_eq!(library.last(), Some(&deep));
}

#[test]
fn sunforger_comes_off_to_cast_an_instant_from_the_library() {
    let mut g = game2();
    let s = put(&mut g, 0, "Sunforger");
    let bears = put(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(s, 0)), "not attached");
    let zcc = ob(&g, bears).zcc;
    g.objects[s.0 as usize].attached_to = Some((bears, zcc));
    assert_eq!(pt(&g, bears), (6, 2));
    let bolt = g.add_card(0, cid("Lightning Bolt"), Zone::Library);
    let murder = g.add_card(0, cid("Murder"), Zone::Library);
    let n = g.players[0].library.len();
    act(&mut g, Action::Activate(s, 0));
    assert_eq!(
        (ob(&g, s).attached_to, pt(&g, bears)),
        (None, (2, 2)),
        "a cost: paid at once"
    );
    let mut searched = false;
    let mut window = |g: &mut Game, cast: bool| {
        let mut guard = 0;
        while !g.items.is_empty() || !matches!(g.pending, Pending::Priority(_)) {
            guard += 1;
            assert!(guard < 50, "stuck at {:?}", g.pending);
            let a = match g.pending {
                Pending::Priority(_) => Action::PassPriority,
                Pending::FreeCast(_) if !cast => Action::PassPriority,
                Pending::FreeCast(_) => Action::Cast(bolt),
                Pending::ChooseTarget(_) => Action::Target(Target::Player(1)),
                _ if can(g, Action::Pick(bolt)) => {
                    searched = true;
                    assert!(!can(g, Action::Pick(murder)), "black");
                    Action::Pick(bolt)
                }
                _ => first(g),
            };
            act(g, a);
        }
    };
    let mut no = g.clone();
    let tapped = |g: &Game| g.permanents(0).filter(|&l| ob(g, l).tapped).count();
    window(&mut g, true);
    assert_eq!((life(&g), at(&g, bolt)), (vec![40, 37], Zone::Graveyard));
    assert_eq!(
        (g.players[0].library.len(), tapped(&g)),
        (n - 1, 2),
        "{{R}}{{W}} and nothing for the Bolt"
    );
    window(&mut no, false);
    assert_eq!(
        (life(&no), at(&no, bolt), no.players[0].library.len()),
        (vec![40, 40], Zone::Library, n)
    );
    assert!(searched);
}

/// The lane's hook where a free-cast window on a library card closes leaves other cards' alone.
#[test]
fn descendants_path_still_bottoms_a_card_that_isnt_cast() {
    let mut g = game2();
    let m = put(&mut g, 0, "Millikin");
    assert!(can(&g, Action::Activate(m, 0)), "the lane's hooks are on");
    put(&mut g, 0, "Descendants' Path");
    put(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    let bears = g.add_card(0, cid("Grizzly Bears"), Zone::Library);
    advance(&mut g, |g| matches!(g.pending, Pending::FreeCast(0)));
    act(&mut g, Action::PassPriority);
    assert_eq!(g.players[0].library[0], bears);
}
