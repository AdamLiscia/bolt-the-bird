//! Cards push 4, core lane actcost3: precon cards with this lane's costs.
//! Scripts in src/scripts/w4_c_actcost3.rs; the engine piece is bolt-core/src/game/w4c_actcost3.rs.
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

/// The Xs ability `n` of `id` can be activated with now.
fn xs(g: &Game, id: ObjId, n: usize) -> Vec<u8> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateX { id: i, n: k, x, .. } if (i, k) == (id, n) => Some(x),
            _ => None,
        })
        .collect()
}

/// Activates ability `n` of `id` with this X; what the cost takes is asked next.
fn start_x(g: &mut Game, id: ObjId, n: usize, x: u8) {
    let victim = None;
    act(g, Action::ActivateX { id, n, victim, x });
}

/// The objects offered by the question being asked.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_by_key(|x| x.0);
    v
}

fn target(x: ObjId) -> Action {
    Action::Target(Target::Object(x))
}

const SEAT2: Action = Action::Target(Target::Player(2));

const fn at_player(p: usize) -> Action {
    Action::Target(Target::Player(p))
}

fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Passes priority until something is asked, a window opens or the stack is empty.
fn until_asked(g: &mut Game) {
    while matches!(g.pending, Pending::Priority(_)) && !(g.items.is_empty() && g.triggered.is_empty()) {
        act(g, Action::PassPriority);
    }
}

/// Seat `p` attacks seat `q` with `a` this turn, and nobody blocks: up to the damage's first question or
/// the second main phase.
fn hits(g: &mut Game, p: usize, a: ObjId, q: usize) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(s) if s == p));
    let attack = if g.n_players() > 2 {
        Action::AttackPlayer(a, q)
    } else {
        Action::Attack(a)
    };
    act(g, attack);
    act(g, Action::FinishAttacks);
    advance(g, |g| {
        matches!(g.pending, Pending::Decide(_)) || (g.step == Step::Main2 && g.items.is_empty())
    });
}

#[test]
fn every_lane_w4_c_actcost3_card_is_supported() {
    for &name in bolt_cards::scripts::W4_C_ACTCOST3_SCRIPTED {
        supported(name);
    }
    // Known limits, parked:
    // Gix, Yawgmoth Praetor: [needs:land-play] Scorched Ruins and Lake of the Dead have their own
    // land-play code (`play_scorched_ruins`, `lpr_play_lake`): played from Gix's window, they close it and
    // enter under their owner's control instead of the player's (CR 305.1).
    // Gix, Yawgmoth Praetor: [needs:last-controller] if the creature left the battlefield before the
    // trigger resolves, its owner may be asked instead of its last controller (CR 608.2h). Branch
    // core-w4-bugs-c (895524f8) records the last controller; use that once it is merged.
}

#[test]
fn gix_lets_the_creatures_controller_pay_life_to_draw() {
    for n in [2, 4] {
        let mut g = multi(n);
        put(&mut g, 0, "Gix, Yawgmoth Praetor");
        let bears = put(&mut g, 0, "Grizzly Bears");
        hits(&mut g, 0, bears, n - 1);
        assert_eq!(g.pending, Pending::Decide(0));
        assert_eq!(sorted_answers(&g), vec![Action::Yes, Action::No]);
        let (mine, cards) = (life(&g)[0], hand_len(&g, 0));
        let mut declined = g.clone();
        act(&mut declined, Action::No);
        assert_eq!((life(&declined)[0], hand_len(&declined, 0)), (mine, cards));
        act(&mut g, Action::Yes);
        assert_eq!((life(&g)[0], hand_len(&g, 0)), (mine - 1, cards + 1));
    }
}

fn sorted_answers(g: &Game) -> Vec<Action> {
    let mut v = g.legal_actions();
    v.sort_by_key(|a| *a != Action::Yes);
    v
}

#[test]
fn gix_counts_other_players_creatures_hitting_your_opponents() {
    let mut g = multi(4);
    put(&mut g, 0, "Gix, Yawgmoth Praetor");
    let first_one = put(&mut g, 1, "Grizzly Bears");
    let second = put(&mut g, 2, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    hits(&mut g, 1, first_one, 2);
    assert_eq!(g.pending, Pending::Decide(1), "the creature's controller decides");
    let (theirs, cards) = (life(&g)[1], hand_len(&g, 1));
    act(&mut g, Action::Yes);
    assert_eq!((life(&g)[1], hand_len(&g, 1)), (theirs - 1, cards + 1));
    turn_of(&mut g, 5, 2);
    hits(&mut g, 2, second, 0);
    assert_eq!(g.step, Step::Main2, "seat 0 isn't its own opponent");
}

/// Discards `cards` to exile that many of seat `q`'s library; the play window is open then.
fn gix_exiles(g: &mut Game, gix: ObjId, cards: &[ObjId], q: usize) {
    start_x(g, gix, 0, cards.len() as u8);
    for &c in cards {
        act(g, Action::Pick(c));
    }
    act(g, at_player(q));
    until_asked(g);
}

#[test]
fn gix_plays_lands_and_spells_from_the_exiled_cards() {
    for n in [2, 4] {
        let q = n - 1;
        let mut g = multi(n);
        let gix = put(&mut g, 0, "Gix, Yawgmoth Praetor");
        let held: Vec<ObjId> = (0..4).map(|_| hand(&mut g, 0, "Plains")).collect();
        let deeper = on_top(&mut g, q, "Serra Angel");
        let second_land = on_top(&mut g, q, "Forest");
        let bears = on_top(&mut g, q, "Grizzly Bears");
        let stone = on_top(&mut g, q, "Mind Stone");
        let land = on_top(&mut g, q, "Forest");
        assert_eq!(xs(&g, gix, 0).len(), hand_len(&g, 0) + 1);
        gix_exiles(&mut g, gix, &held, q);
        assert!(held.iter().all(|&c| at(&g, c) == Zone::Graveyard));
        assert_eq!(at(&g, deeper), Zone::Library, "only the top four");
        assert_eq!(g.pending, Pending::FreeCast(0));
        for a in [Action::PlayLand(land), Action::Cast(stone), Action::Cast(bears)] {
            assert!(can(&g, a), "{a:?}");
        }
        let untapped = |g: &Game| g.permanents(0).filter(|&x| !ob(g, x).tapped).count();
        let before = untapped(&g);
        act(&mut g, Action::PlayLand(land));
        assert_eq!(ob(&g, land).controller, 0, "whoever plays a land controls it");
        assert_eq!(g.pending, Pending::FreeCast(0), "the others may still be played");
        assert!(!can(&g, Action::PlayLand(second_land)), "one land each turn");
        act(&mut g, Action::Cast(bears));
        act(&mut g, Action::Cast(stone));
        settle(&mut g);
        assert_eq!(untapped(&g), before + 3, "for no mana");
        for x in [bears, stone] {
            assert_eq!((at(&g, x), ob(&g, x).controller), (Zone::Battlefield, 0));
        }
        // It stays exiled, and isn't playable later.
        assert_eq!(at(&g, second_land), Zone::Exile);
        g.players[0].lands_played = 0;
        assert!(!can(&g, Action::PlayLand(second_land)));
    }
}

#[test]
fn gix_plays_no_land_on_another_players_turn() {
    let mut g = multi(4);
    let gix = put(&mut g, 0, "Gix, Yawgmoth Praetor");
    let held = [hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Plains")];
    others_turn(&mut g);
    let bears = on_top(&mut g, 3, "Grizzly Bears");
    let land = on_top(&mut g, 3, "Forest");
    gix_exiles(&mut g, gix, &held, 3);
    assert_eq!(g.pending, Pending::FreeCast(0));
    assert!(!can(&g, Action::PlayLand(land)) && can(&g, Action::Cast(bears)));
    act(&mut g, Action::PassPriority);
    settle(&mut g);
    assert_eq!([at(&g, bears), at(&g, land)], [Zone::Exile; 2]);
    assert!(!can(&g, Action::Cast(bears)), "only as the ability resolves");
}

/// A choice made as the land enters comes before the rest of the window.
#[test]
fn gix_goes_on_after_a_land_that_asks_as_it_enters() {
    let mut g = game2();
    let gix = put(&mut g, 0, "Gix, Yawgmoth Praetor");
    let held = [hand(&mut g, 0, "Plains"), hand(&mut g, 0, "Plains")];
    let bears = on_top(&mut g, 1, "Grizzly Bears");
    let land = on_top(&mut g, 1, "Secluded Courtyard");
    gix_exiles(&mut g, gix, &held, 1);
    act(&mut g, Action::PlayLand(land));
    assert_eq!(g.pending, Pending::Decide(0));
    let a = first(&g);
    act(&mut g, a);
    assert_eq!(g.pending, Pending::FreeCast(0));
    act(&mut g, Action::Cast(bears));
    settle(&mut g);
    assert_eq!(at(&g, bears), Zone::Battlefield);
    assert_eq!(ob(&g, land).controller, 0);
}

/// A window for one card (Evercoat Ursine) still closes with a land play, with a lane card in the game.
#[test]
fn evercoat_ursines_window_still_closes_with_a_land() {
    let mut g = game2();
    put(&mut g, 0, "Gix, Yawgmoth Praetor");
    let lands: Vec<ObjId> = (0..6).map(|_| on_top(&mut g, 0, "Forest")).collect();
    let ursine = hand(&mut g, 0, "Evercoat Ursine");
    cast_with(&mut g, ursine, first);
    g.objects[ursine.0 as usize].since_turn = 0;
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(0)));
    act(&mut g, Action::Attack(ursine));
    act(&mut g, Action::FinishAttacks);
    // Its damage also triggers Gix, which asks first or second.
    let mut guard = 0;
    while !lands.iter().any(|&c| can(&g, Action::PlayLand(c))) {
        guard += 1;
        assert!(guard < 60, "no window: {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(&g),
        };
        act(&mut g, a);
    }
    let land = lands
        .iter()
        .copied()
        .find(|&c| can(&g, Action::PlayLand(c)))
        .unwrap();
    act(&mut g, Action::PlayLand(land));
    assert!(!matches!(g.pending, Pending::FreeCast(_)));
    assert_eq!(at(&g, land), Zone::Battlefield);
}

#[test]
fn gluttonous_troll_brings_food_and_eats() {
    for n in [2, 4] {
        let mut g = multi(n);
        let ring = put(&mut g, 0, "Sol Ring");
        let troll = hand(&mut g, 0, "Gluttonous Troll");
        cast_with(&mut g, troll, first);
        let food = tokens(&g, 0, "Food");
        assert_eq!(food.len(), n - 1, "one for each opponent");
        let mut all = food.clone();
        all.push(ring);
        assert_eq!(
            sorted(offered(&g, troll, 0)),
            sorted(all),
            "no land, and not itself"
        );
        use_ability(&mut g, troll, 0, Some(food[0]), vec![]);
        assert_eq!(pt(&g, troll), (5, 5));
        assert_eq!(tokens(&g, 0, "Food").len(), n - 2);
        turn_of(&mut g, 4, 1);
        assert_eq!(pt(&g, troll), (3, 3));
    }
}

#[test]
fn necron_overlord_taps_x_artifacts_and_pays_x() {
    for n in [2, 4] {
        let mut g = multi(n);
        let overlord = put(&mut g, 0, "Necron Overlord");
        let stones: Vec<ObjId> = (0..3).map(|_| put(&mut g, 0, "Mind Stone")).collect();
        put(&mut g, 1, "Mind Stone");
        assert_eq!(
            xs(&g, overlord, 0),
            vec![0, 1, 2, 3],
            "not itself: it pays with {T}"
        );
        let lands = |g: &Game| {
            g.permanents(0)
                .filter(|&x| g.types_of(x).land && !ob(g, x).tapped)
                .count()
        };
        let before = (life(&g), lands(&g));
        start_x(&mut g, overlord, 0, 2);
        act(&mut g, Action::Pick(stones[0]));
        act(&mut g, Action::Pick(stones[2]));
        act(&mut g, at_player(n - 1));
        settle(&mut g);
        assert_eq!(
            stones.iter().map(|&x| ob(&g, x).tapped).collect::<Vec<_>>(),
            [true, false, true]
        );
        assert_eq!(lands(&g), before.1 - 2, "X is in the mana cost too");
        let mut after = before.0;
        after[n - 1] -= 2;
        assert_eq!(life(&g), after);
    }
}

#[test]
fn belisarius_cawl_taps_artifacts_for_a_warrior() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cawl = put(&mut g, 0, "Belisarius Cawl");
        let one = put(&mut g, 0, "Mind Stone");
        put(&mut g, 1, "Mind Stone");
        assert!(offered(&g, cawl, 0).is_empty(), "two, besides its own {T}");
        let two = put(&mut g, 0, "Sol Ring");
        assert_eq!(sorted(offered(&g, cawl, 0)), vec![one, two]);
        use_ability(&mut g, cawl, 0, Some(one), vec![Action::Pick(two)]);
        assert!(ob(&g, one).tapped && ob(&g, two).tapped && ob(&g, cawl).tapped);
        let made = tokens(&g, 0, "Astartes Warrior");
        assert_eq!(made.len(), 1);
        assert_eq!(pt(&g, made[0]), (2, 2));
        assert!(g.keywords(made[0]).has(Keywords::VIGILANCE));
    }
}

#[test]
fn belisarius_cawl_looks_at_x_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let cawl = put(&mut g, 0, "Belisarius Cawl");
        let creatures = [put(&mut g, 0, "Grizzly Bears"), put(&mut g, 0, "Serra Angel")];
        let deeper = on_top(&mut g, 0, "Mind Stone");
        let stone = on_top(&mut g, 0, "Mind Stone");
        let bears = on_top(&mut g, 0, "Grizzly Bears");
        assert_eq!(xs(&g, cawl, 1), vec![0, 1, 2]);
        start_x(&mut g, cawl, 1, 2);
        for c in creatures {
            act(&mut g, Action::Pick(c));
        }
        until_asked(&mut g);
        let Some(Decision::LookPick { cards, .. }) = g.decision.clone() else {
            panic!("{:?}", g.decision);
        };
        assert_eq!(sorted(cards), sorted(vec![stone, bears]));
        assert!(can(&g, Action::No) && !can(&g, Action::Pick(bears)));
        act(&mut g, Action::Pick(stone));
        settle(&mut g);
        assert_eq!(at(&g, stone), Zone::Hand);
        assert_eq!(g.players[0].library[0], bears);
        assert_eq!(g.players[0].library.last(), Some(&deeper));
        assert!(creatures.iter().all(|&c| ob(&g, c).tapped));
    }
}

#[test]
fn tawnos_copies_tokens_and_exiled_cards() {
    for n in [2, 4] {
        let mut g = multi(n);
        let tawnos = put(&mut g, 0, "Tawnos, Solemn Survivor");
        put(&mut g, 0, "Mind Stone");
        // No artifact token: no target, and the rest still happens.
        let milled = g.players[0].graveyard.len();
        use_ability(&mut g, tawnos, 0, None, vec![]);
        assert_eq!(g.players[0].graveyard.len(), milled + 2);
        for _ in 0..2 {
            let troll = hand(&mut g, 0, "Gluttonous Troll");
            cast_with(&mut g, troll, first);
        }
        let food = tokens(&g, 0, "Food");
        assert_eq!(food.len(), 2 * (n - 1));
        g.objects[tawnos.0 as usize].tapped = false;
        act(&mut g, Action::Activate(tawnos, 0));
        assert_eq!(
            sorted(object_targets(&g)),
            sorted(food.clone()),
            "not the Mind Stone"
        );
        run(&mut g, seq(vec![target(food[0])]));
        assert_eq!(tokens(&g, 0, "Food").len(), food.len() + 1);
        // The second ability.
        g.objects[tawnos.0 as usize].tapped = false;
        assert!(offered(&g, tawnos, 1).is_empty(), "no artifact or creature card");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        graveyard(&mut g, 1, "Grizzly Bears");
        use_ability(
            &mut g,
            tawnos,
            1,
            Some(food[0]),
            vec![Action::Pick(food[1]), Action::Pick(bears)],
        );
        assert_eq!(at(&g, bears), Zone::Exile);
        assert_eq!(tokens(&g, 0, "Food").len(), food.len() - 1);
        let copy = tokens(&g, 0, "Grizzly Bears");
        assert_eq!(copy.len(), 1);
        assert_eq!(pt(&g, copy[0]), (2, 2));
        let t = g.types_of(copy[0]);
        assert!(t.artifact && t.creature && g.has_subtype(copy[0], "Bear"));
    }
}

#[test]
fn kitt_kanto_pumps_and_goads_for_the_player_whose_turn_it_is() {
    for n in [2, 4] {
        let mut g = multi(n);
        let kitt = hand(&mut g, 0, "Kitt Kanto, Mayhem Diva");
        cast_with(&mut g, kitt, first);
        let citizen = tokens(&g, 0, "Citizen");
        assert_eq!(citizen.len(), 1);
        assert_eq!(g.colors_of(citizen[0]), [true, false, false, false, true]);
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let last = put(&mut g, n - 1, "Serra Angel");
        // Your own turn: your creatures.
        advance(&mut g, |g| !picks(g).is_empty());
        assert_eq!((g.turn, g.step), (3, Step::BeginCombat));
        assert_eq!(sorted(picks(&g)), sorted(vec![kitt, citizen[0]]));
        let mut own = g.clone();
        act(&mut own, Action::Pick(kitt));
        act(&mut own, Action::Pick(citizen[0]));
        assert_eq!(sorted(object_targets(&own)), sorted(vec![kitt, citizen[0]]));
        // Not this time; on the next player's turn, that player's creatures.
        act(&mut g, Action::No);
        assert!(!ob(&g, kitt).tapped);
        advance(&mut g, |g| !picks(g).is_empty());
        assert_eq!((g.turn, g.active), (4, 1));
        act(&mut g, Action::Pick(kitt));
        act(&mut g, Action::Pick(citizen[0]));
        assert!(ob(&g, kitt).tapped && ob(&g, citizen[0]).tapped);
        let want = if n == 2 { vec![theirs, last] } else { vec![theirs] };
        assert_eq!(sorted(object_targets(&g)), want);
        act(&mut g, target(theirs));
        until_asked(&mut g);
        assert_eq!(pt(&g, theirs), (4, 4));
        assert!(g.keywords(theirs).has(Keywords::TRAMPLE));
        assert!(!g.keywords(last).has(Keywords::TRAMPLE));
        // Goaded: it has to attack.
        advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(1)));
        assert!(!can(&g, Action::FinishAttacks));
    }
}
