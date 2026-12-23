//! Push 4 core, lane GYRETURN. Scripts in src/scripts/w4_c_gyreturn.rs, engine in bolt-core/src/game/w4c_gyreturn.rs.
//! Helpers copied from tests/w3_s18.rs.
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

#[test]
fn every_lane_w4_c_gyreturn_card_is_supported() {
    for name in bolt_cards::scripts::W4_C_GYRETURN_SCRIPTED {
        supported(name);
    }
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

fn counters(g: &Game, id: ObjId) -> i32 {
    g.objects[id.0 as usize].counters
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

fn t(id: ObjId) -> Vec<Target> {
    vec![Target::Object(id)]
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

/// Passes to the declare attackers step, then attacks each `(creature, seat)`, stopping there.
fn declare(g: &mut Game, attacks: &[(ObjId, usize)]) {
    advance_to_attacks(g);
    for &(c, q) in attacks {
        let a = if g.multi_combat {
            Action::AttackPlayer(c, q)
        } else {
            Action::Attack(c)
        };
        act(g, a);
    }
    act(g, Action::FinishAttacks);
}

fn advance_to_attacks(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// `declare`, unblocked, answering with `f`, up to Main2.
fn attack(g: &mut Game, attacks: &[(ObjId, usize)], mut f: impl FnMut(&Game) -> Action) {
    declare(g, attacks);
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => f(g),
        };
        act(g, a);
    }
}

fn murder(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_eq!(g.obj(victim).zone, Zone::Graveyard);
}

/// To the end step of seat 0's turn, everything there resolved.
fn end_step(g: &mut Game) {
    advance(g, |g| {
        g.step == Step::End && g.items.is_empty() && g.triggered.is_empty()
    });
}

// ---------------------------------------------------------------- this lane's helpers

/// A creature that came in this turn (summoning sick).
fn fresh(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = put(g, p, name);
    g.objects[id.0 as usize].since_turn = g.turn;
    id
}

fn has(g: &Game, id: ObjId, k: Keywords) -> bool {
    g.keywords(id).has(k)
}

/// Activates `id`'s one ability that's legal now, answering with `f`, and resolves everything.
fn use_it(g: &mut Game, id: ObjId, f: impl FnMut(&Game) -> Action) {
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::Activate(x, _) | Action::ActivateWith(x, ..) if *x == id))
        .unwrap_or_else(|| panic!("no ability of {}", g.def_of(id).name));
    act(g, a);
    run(g, f);
}

/// The cards offered by `Pick` now.
fn picks(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Pick(x) => Some(x),
            _ => None,
        })
        .collect()
}

fn blockers_step(g: &mut Game) {
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// The rest of combat with no more blocks, up to Main2.
fn finish_combat(g: &mut Game) {
    while g.step != Step::Main2 {
        let a = match g.pending {
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

fn block(blocker: ObjId, attacker: ObjId) -> Action {
    Action::Block { blocker, attacker }
}

/// Four seats in one combat, nobody with lands (but `k` of each).
fn four(k: usize) -> Game {
    let mut g = game_with(4, k);
    g.multi_combat = true;
    g
}

fn ok(g: &Game) {
    g.check_invariants().unwrap_or_else(|e| panic!("{e}"));
}

// ---------------------------------------------------------------- this lane's helpers

/// Sorted, for comparing.
fn sorted(mut v: Vec<ObjId>) -> Vec<ObjId> {
    v.sort_unstable_by_key(|x| x.0);
    v
}

/// Answers targets with `want`, "you may" with yes, anything else with the first legal action.
fn yes_and(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    let mut p = pick(want);
    move |g: &Game| {
        if can(g, Action::Yes) {
            Action::Yes
        } else {
            p(g)
        }
    }
}

/// Passes until seat `p` is asked for a target.
fn until_target(g: &mut Game, p: usize) {
    advance(g, |g| g.pending == Pending::ChooseTarget(p));
}

/// Destroys `victim` with Murder, wherever it goes.
fn kill(g: &mut Game, victim: ObjId) {
    let m = hand(g, 0, "Murder");
    cast_with(g, m, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

fn disenchant(g: &mut Game, victim: ObjId) {
    let c = hand(g, 0, "Disenchant");
    cast_with(g, c, pick(t(victim)));
    assert_ne!(g.obj(victim).zone, Zone::Battlefield);
}

// ---------------------------------------------------------------- special returns

/// Seat 0 with Excava and a graveyard, four seats, its attack trigger asking for a target.
fn excava() -> (Game, ObjId, ObjId) {
    let mut g = four(5);
    let e = put(&mut g, 0, "Excava, the Risen Past");
    let ring = graveyard(&mut g, 0, "Sol Ring");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    for no in ["Rancor", "Doubling Season", "Murder", "Serra Angel"] {
        graveyard(&mut g, 0, no); // an Aura, too dear, an instant, too dear
    }
    graveyard(&mut g, 2, "Sol Ring");
    declare(&mut g, &[(e, 2)]);
    until_target(&mut g, 0);
    assert_eq!(sorted(object_targets(&g)), sorted(vec![ring, bears]));
    (g, ring, bears)
}

#[test]
fn excava_returns_an_artifact_as_a_flying_spirit_that_is_exiled_when_it_dies() {
    let (mut g, ring, _) = excava();
    put(&mut g, 0, "Impact Tremors");
    let before = life(&g);
    act(&mut g, Action::Target(Target::Object(ring)));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Battlefield);
    assert_eq!((g.obj(ring).controller, pt(&g, ring)), (0, (1, 1)));
    let ty = g.types_of(ring);
    assert!(ty.creature && ty.artifact, "in addition to its other types");
    assert!(g.has_subtype(ring, "Spirit") && has(&g, ring, Keywords::FLYING));
    assert!(g.obj(ring).finality);
    for q in 1..4 {
        assert_eq!(life(&g)[q], before[q] - 1, "a creature entered (Impact Tremors)");
    }
    finish_combat(&mut g);
    let at = g.turn;
    turn_of(&mut g, at + 4, 0);
    assert_eq!(pt(&g, ring), (1, 1), "for as long as it stays");
    kill(&mut g, ring);
    assert_eq!(g.obj(ring).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn excavas_target_is_optional_and_a_creature_becomes_1_1() {
    let (mut g, ring, bears) = excava();
    act(&mut g, Action::No);
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);

    let (mut g, _, bears) = excava();
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    assert_eq!(pt(&g, bears), (1, 1));
    assert!(g.has_subtype(bears, "Spirit") && g.has_subtype(bears, "Bear"));
    ok(&g);
}

/// Seat 0's next upkeep at `n` seats with Forum Filibuster, its "when you do" asking for a target.
fn filibuster(n: usize, more: &[&str]) -> (Game, Vec<ObjId>) {
    let mut g = if n == 4 { four(5) } else { game_n(n) };
    put(&mut g, 0, "Forum Filibuster");
    for x in more {
        put(&mut g, 0, x);
    }
    let cards: Vec<ObjId> = ["Rancor", "Bonesplitter", "Curse of Opulence"]
        .into_iter()
        .map(|c| graveyard(&mut g, 0, c))
        .collect();
    graveyard(&mut g, 0, "Sol Ring");
    graveyard(&mut g, 1, "Rancor");
    let turn = g.turn;
    until_target(&mut g, 0);
    assert_eq!((g.turn, g.step), (turn + n as u32, Step::Upkeep));
    assert_eq!(sorted(object_targets(&g)), sorted(cards.clone()));
    (g, cards)
}

#[test]
fn forum_filibuster_returns_an_aura_or_equipment_attached_to_the_new_token() {
    for (k, want) in [(0, (4, 1)), (1, (4, 1))] {
        let (mut g, cards) = filibuster(4, &[]);
        let inkling = tokens(&g, 0, "Inkling")[0];
        assert_eq!(pt(&g, inkling), (2, 1));
        assert!(has(&g, inkling, Keywords::FLYING));
        act(&mut g, Action::Target(Target::Object(cards[k])));
        settle(&mut g);
        let zcc = g.obj(inkling).zcc;
        assert_eq!(g.obj(cards[k]).attached_to, Some((inkling, zcc)));
        assert_eq!(pt(&g, inkling), want);
        ok(&g);
    }
}

#[test]
fn forum_filibuster_leaves_a_card_that_cannot_go_on_the_token_and_the_target_is_optional() {
    let (mut g, cards) = filibuster(4, &[]);
    act(&mut g, Action::Target(Target::Object(cards[2])));
    settle(&mut g);
    assert_eq!(
        g.obj(cards[2]).zone,
        Zone::Graveyard,
        "enchant player (CR 303.4i)"
    );

    let (mut g, cards) = filibuster(4, &[]);
    act(&mut g, Action::No);
    settle(&mut g);
    assert!(cards.iter().all(|&c| g.obj(c).zone == Zone::Graveyard));
    assert_eq!(tokens(&g, 0, "Inkling").len(), 1);
    ok(&g);
}

#[test]
fn forum_filibuster_with_its_token_gone() {
    for (k, zone) in [(0, Zone::Graveyard), (1, Zone::Battlefield)] {
        let (mut g, cards) = filibuster(2, &[]);
        let inkling = tokens(&g, 0, "Inkling")[0];
        act(&mut g, Action::Target(Target::Object(cards[k])));
        let m = hand(&mut g, 0, "Murder");
        act(&mut g, Action::Cast(m));
        run(&mut g, pick(t(inkling)));
        assert!(tokens(&g, 0, "Inkling").is_empty());
        assert_eq!(g.obj(cards[k]).zone, zone, "an Aura stays, an Equipment enters");
        assert_eq!(g.obj(cards[k]).attached_to, None);
        ok(&g);
    }
}

#[test]
fn w4c_gyreturn_host_decision_is_reached_and_answered() {
    let (mut g, cards) = filibuster(2, &["Anointed Procession"]);
    let made = tokens(&g, 0, "Inkling");
    assert_eq!(made.len(), 2);
    act(&mut g, Action::Target(Target::Object(cards[1])));
    while !matches!(g.pending, Pending::Decide(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(g.pending, Pending::Decide(0));
    match &g.decision {
        Some(Decision::W4cGyreturnHost { card, hosts }) => {
            assert_eq!((*card, sorted(hosts.clone())), (cards[1], sorted(made.clone())));
        }
        d => panic!("{d:?}"),
    }
    let legal = g.legal_actions();
    assert_eq!(legal.len(), 2);
    for a in &legal {
        match a {
            Action::Pick(x) => assert!(made.contains(x)),
            a => panic!("{a:?}"),
        }
    }
    act(&mut g, Action::Pick(made[1]));
    settle(&mut g);
    assert_eq!(g.obj(cards[1]).attached_to, Some((made[1], g.obj(made[1]).zcc)));
    assert_eq!((pt(&g, made[0]), pt(&g, made[1])), ((2, 1), (4, 1)));
    ok(&g);
}

#[test]
fn forum_filibusters_host_is_asked_of_a_player_who_concedes() {
    let (mut g, cards) = filibuster(4, &["Anointed Procession"]);
    act(&mut g, Action::Target(Target::Object(cards[1])));
    while !matches!(g.decision, Some(Decision::W4cGyreturnHost { .. })) {
        act(&mut g, Action::PassPriority);
    }
    g.concede(0);
    let at = g.turn;
    turn_of(&mut g, at + 1, 1);
    assert!(tokens(&g, 0, "Inkling").is_empty());
    ok(&g);
}

#[test]
fn venerable_warsingers_target_is_limited_by_the_damage_to_that_player() {
    for (grown, yes) in [(0, true), (2, true), (0, false)] {
        let mut g = four(5);
        let w = put(&mut g, 0, "Venerable Warsinger");
        g.objects[w.0 as usize].counters = grown;
        let bears = graveyard(&mut g, 0, "Grizzly Bears"); // 2
        let angel = graveyard(&mut g, 0, "Serra Angel"); // 5
        graveyard(&mut g, 0, "Sol Ring");
        graveyard(&mut g, 2, "Grizzly Bears");
        declare(&mut g, &[(w, 2)]);
        until_target(&mut g, 0);
        assert_eq!(life(&g)[2], 40 - 3 - grown);
        let legal = if grown == 0 {
            vec![bears]
        } else {
            vec![bears, angel]
        };
        assert_eq!(sorted(object_targets(&g)), sorted(legal.clone()));
        let card = *legal.last().expect("one");
        act(&mut g, Action::Target(Target::Object(card)));
        run(
            &mut g,
            |g: &Game| if yes { yes_or_first(g) } else { no_or_first(g) },
        );
        let zone = if yes { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(card).zone, zone);
        ok(&g);
    }
}

// ---------------------------------------------------------------- "one or more" combat damage

#[test]
fn inspired_skypainter_is_prepared_as_it_enters_and_by_tokens_only() {
    let mut g = four(5);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sky = hand(&mut g, 0, "Inspired Skypainter");
    cast_with(&mut g, sky, first);
    assert!(g.is_prepared(sky));
    act(&mut g, Action::CastOmen(sky));
    run(&mut g, pick(t(bears)));
    assert!(!g.is_prepared(sky));
    let copy = tokens(&g, 0, "Grizzly Bears")[0];
    assert!(has(&g, copy, Keywords::HASTE) && !has(&g, bears, Keywords::HASTE));
    attack(&mut g, &[(copy, 3), (bears, 1)], first);
    assert!(g.is_prepared(sky));
    assert_eq!((life(&g)[1], life(&g)[3]), (38, 38));
    ok(&g);

    let mut g = four(5);
    let bears = put(&mut g, 0, "Grizzly Bears");
    let sky = put(&mut g, 0, "Inspired Skypainter");
    attack(&mut g, &[(bears, 1), (sky, 2)], first);
    assert!(!g.is_prepared(sky), "no token among them");
}

#[test]
fn primo_enters_with_twice_x_counters() {
    let mut g = game2();
    let primo = hand(&mut g, 0, "Primo, the Unbounded");
    act(&mut g, Action::CastX(primo, 2));
    settle(&mut g);
    assert_eq!((counters(&g, primo), pt(&g, primo)), (4, (4, 4)));

    let mut g = game2();
    put(&mut g, 0, "Hardened Scales");
    let primo = hand(&mut g, 0, "Primo, the Unbounded");
    act(&mut g, Action::CastX(primo, 2));
    settle(&mut g);
    assert_eq!(counters(&g, primo), 5, "all of them at once");
}

#[test]
fn primo_makes_one_fractal_for_each_player_damaged_by_base_power_zero_creatures() {
    // (where Ornithopter attacks, the Fractals' counters)
    for (seat, fractals) in [(1, vec![7]), (3, vec![3, 4])] {
        let mut g = four(0);
        let primo = put(&mut g, 0, "Primo, the Unbounded");
        g.objects[primo.0 as usize].counters = 4;
        let thopter = put(&mut g, 0, "Ornithopter");
        g.objects[thopter.0 as usize].counters = 3;
        let memnite = put(&mut g, 0, "Memnite"); // base power 1
        attack(&mut g, &[(primo, 1), (thopter, seat), (memnite, seat)], first);
        let mut made: Vec<i32> = tokens(&g, 0, "Fractal").iter().map(|&x| g.power(x)).collect();
        made.sort_unstable();
        assert_eq!(made, fractals);
        ok(&g);
    }
    let mut g = four(0);
    let primo = put(&mut g, 0, "Primo, the Unbounded");
    g.objects[primo.0 as usize].counters = 4;
    let bears = put(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(bears, 1)], first);
    assert!(tokens(&g, 0, "Fractal").is_empty(), "base power 2");
}

// ---------------------------------------------------------------- cards exiled with a permanent

#[test]
fn hofri_copies_a_dead_creature_and_the_token_gives_the_card_back() {
    let mut g = game_with(4, 9);
    g.multi_combat = true;
    put(&mut g, 0, "Hofri Ghostforge");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let stolen = put(&mut g, 2, "Serra Angel");
    g.objects[stolen.0 as usize].controller = 0;
    let theirs = put(&mut g, 1, "Memnite");
    assert_eq!(pt(&g, bears), (2, 2), "not a Spirit");
    kill(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Exile);
    let copy = tokens(&g, 0, "Grizzly Bears")[0];
    assert!(g.has_subtype(copy, "Spirit") && g.has_subtype(copy, "Bear"));
    assert_eq!(pt(&g, copy), (3, 3));
    assert!(has(&g, copy, Keywords::TRAMPLE) && has(&g, copy, Keywords::HASTE));
    kill(&mut g, theirs);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "not yours");
    kill(&mut g, copy);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert!(tokens(&g, 0, "Grizzly Bears").is_empty(), "a token isn't copied");

    let at = g.turn;
    turn_of(&mut g, at + 4, 0);
    kill(&mut g, stolen);
    assert_eq!(g.obj(stolen).zone, Zone::Exile);
    let angel = tokens(&g, 0, "Serra Angel")[0];
    kill(&mut g, angel);
    assert_eq!(g.obj(stolen).zone, Zone::Graveyard);
    assert!(g.players[2].graveyard.contains(&stolen), "its owner's");
    ok(&g);
}

#[test]
fn hofri_with_a_commander_that_dies() {
    for command_zone in [true, false] {
        let mut g = game_with(4, 9);
        g.multi_combat = true;
        put(&mut g, 0, "Hofri Ghostforge");
        let c = g.commanders[0].expect("a commander");
        cast_with(&mut g, c, first);
        assert_eq!(g.obj(c).zone, Zone::Battlefield);
        let m = hand(&mut g, 0, "Murder");
        let mut answer = pick(t(c));
        cast_with(&mut g, m, |g: &Game| match &g.decision {
            Some(Decision::CommanderToCommandZone { .. }) if command_zone => Action::Yes,
            Some(Decision::CommanderToCommandZone { .. }) => Action::No,
            _ => answer(g),
        });
        let copies = tokens(&g, 0, "Bello, Bard of the Brambles").len();
        if command_zone {
            assert_eq!((g.obj(c).zone, copies), (Zone::Command, 0), "it wasn't exiled");
        } else {
            assert_eq!((g.obj(c).zone, copies), (Zone::Exile, 1));
        }
        ok(&g);
    }
}

#[test]
fn hofris_two_tokens_share_one_exiled_card() {
    let mut g = game_with(2, 9);
    put(&mut g, 0, "Hofri Ghostforge");
    put(&mut g, 0, "Anointed Procession");
    let bears = put(&mut g, 0, "Grizzly Bears");
    kill(&mut g, bears);
    let copies = tokens(&g, 0, "Grizzly Bears");
    assert_eq!(copies.len(), 2);
    kill(&mut g, copies[0]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    kill(&mut g, copies[1]);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    ok(&g);
}

/// Quintorius has exiled Divination; it's seat 0's next turn, with a Spirit to sacrifice.
fn quintorius(n: usize) -> (Game, ObjId, ObjId, ObjId) {
    let mut g = if n == 4 { four(5) } else { game_n(n) };
    let q = put(&mut g, 0, "Quintorius, Loremaster");
    let card = graveyard(&mut g, 0, "Divination");
    let opt = graveyard(&mut g, 0, "Opt");
    graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Plains");
    graveyard(&mut g, 1, "Divination");
    let turn = g.turn;
    until_target(&mut g, 0);
    assert_eq!((g.turn, g.step), (turn, Step::End));
    assert_eq!(sorted(object_targets(&g)), sorted(vec![card, opt]));
    act(&mut g, Action::Target(Target::Object(card)));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Exile);
    let spirit = tokens(&g, 0, "Spirit")[0];
    assert_eq!(pt(&g, spirit), (3, 2));
    turn_of(&mut g, turn + n as u32, 0);
    assert!(!can(&g, Action::Cast(card)), "only once chosen");
    (g, q, card, spirit)
}

/// Sacrifices the Spirit to choose `card`, the only card exiled with Quintorius.
fn choose_exiled(g: &mut Game, q: ObjId, card: ObjId, spirit: ObjId) {
    g.add_card(0, cid("Opt"), Zone::Exile); // not exiled with Quintorius
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, _, v) if (*x, *v) == (q, spirit)))
        .expect("the ability");
    act(g, a);
    run(g, |g: &Game| {
        assert_eq!(object_targets(g), vec![card]);
        Action::Target(Target::Object(card))
    });
    assert!(tokens(g, 0, "Spirit").is_empty());
}

#[test]
fn quintorius_casts_an_exiled_card_free_and_it_goes_to_the_bottom_of_the_library() {
    let (mut g, q, card, spirit) = quintorius(4);
    choose_exiled(&mut g, q, card, spirit);
    let untapped = |g: &Game| g.permanents(0).filter(|&x| !g.obj(x).tapped).count();
    let (lands, cards) = (untapped(&g), hand_len(&g, 0));
    act(&mut g, Action::Cast(card));
    settle(&mut g);
    assert_eq!(untapped(&g), lands, "free");
    assert_eq!(hand_len(&g, 0), cards + 2);
    assert_eq!(g.obj(card).zone, Zone::Library);
    assert_eq!(g.players[0].library.first(), Some(&card), "the bottom");
    // Any other spell still goes to the graveyard.
    let other = hand(&mut g, 0, "Divination");
    cast_with(&mut g, other, first);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn quintoriuss_card_goes_to_the_bottom_when_countered_too() {
    let (mut g, q, card, spirit) = quintorius(2);
    choose_exiled(&mut g, q, card, spirit);
    let no = hand(&mut g, 1, "Counterspell");
    act(&mut g, Action::Cast(card));
    act(&mut g, Action::PassPriority);
    act(&mut g, Action::Cast(no));
    run(&mut g, pick(t(card)));
    assert_eq!(g.players[0].library.first(), Some(&card));
    assert_eq!(g.obj(no).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn quintoriuss_permission_ends_with_the_turn_and_the_card_can_be_chosen_again() {
    let (mut g, q, card, spirit) = quintorius(2);
    choose_exiled(&mut g, q, card, spirit);
    let turn = g.turn;
    // Its end step exiles Opt and makes another Spirit.
    turn_of(&mut g, turn + 2, 0);
    assert_eq!(g.obj(card).zone, Zone::Exile);
    assert!(!can(&g, Action::Cast(card)));
    let spirit = tokens(&g, 0, "Spirit")[0];
    let a = g
        .legal_actions()
        .into_iter()
        .find(|a| matches!(a, Action::ActivateWith(x, _, v) if (*x, *v) == (q, spirit)))
        .expect("the ability");
    act(&mut g, a);
    assert!(object_targets(&g).contains(&card));
    run(&mut g, pick(t(card)));
    assert!(can(&g, Action::Cast(card)));
    ok(&g);
}

// ---------------------------------------------------------------- finality counters

#[test]
fn relentless_x_atm092_comes_back_tapped_once() {
    let mut g = four(5);
    let x = graveyard(&mut g, 0, "Relentless X-ATM092");
    use_it(&mut g, x, first);
    assert_eq!(g.obj(x).zone, Zone::Battlefield);
    assert!(g.obj(x).tapped && g.obj(x).finality);
    kill(&mut g, x);
    assert_eq!(g.obj(x).zone, Zone::Exile);
    ok(&g);
}

#[test]
fn from_the_rubble_returns_a_creature_card_of_the_chosen_type() {
    let mut g = four(5);
    let r = put(&mut g, 0, "From the Rubble");
    g.objects[r.0 as usize].chosen_type = Some("Bear".to_string());
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 0, "Elvish Visionary");
    graveyard(&mut g, 3, "Grizzly Bears");
    until_target(&mut g, 0);
    assert_eq!(g.step, Step::End);
    assert_eq!(object_targets(&g), vec![bears]);
    act(&mut g, Action::Target(Target::Object(bears)));
    settle(&mut g);
    assert_eq!((g.obj(bears).zone, pt(&g, bears)), (Zone::Battlefield, (2, 2)));
    assert!(g.obj(bears).finality);
    ok(&g);
}

#[test]
fn winter_soldier_comes_back_and_may_take_an_equipment() {
    for take in [true, false] {
        let mut g = four(5);
        let w = graveyard(&mut g, 0, "Winter Soldier, Icy Assassin");
        let axe = put(&mut g, 0, "Bonesplitter");
        put(&mut g, 1, "Bonesplitter");
        use_it(&mut g, w, |g: &Game| {
            assert_eq!(picks(g), vec![axe]);
            if take {
                Action::Pick(axe)
            } else {
                Action::No
            }
        });
        assert!(g.obj(w).finality);
        assert_eq!(pt(&g, w), if take { (6, 2) } else { (2, 2) });
        ok(&g);
    }
}

#[test]
fn winter_soldiers_second_activation_attaches_nothing() {
    let mut g = four(5);
    let w = graveyard(&mut g, 0, "Winter Soldier, Icy Assassin");
    let axe = put(&mut g, 0, "Bonesplitter");
    for _ in 0..2 {
        let a = g
            .legal_actions()
            .into_iter()
            .find(|a| matches!(a, Action::Activate(x, _) if *x == w));
        act(&mut g, a.expect("his ability"));
    }
    let mut asked = 0;
    run(&mut g, |g: &Game| {
        assert_eq!(picks(g), vec![axe]);
        asked += 1;
        Action::No
    });
    assert_eq!(asked, 1, "the second one finds another object");
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
    assert_eq!(g.obj(axe).attached_to, None);
    ok(&g);
}

#[test]
fn gastal_thrillroller_is_exiled_even_when_it_is_no_creature() {
    let mut g = four(5);
    let v = graveyard(&mut g, 0, "Gastal Thrillroller");
    let cards = hand_len(&g, 0);
    use_it(&mut g, v, first);
    assert_eq!(hand_len(&g, 0), cards - 1, "a card was discarded");
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    assert!(g.types_of(v).creature && g.obj(v).finality);
    let turn = g.turn;
    turn_of(&mut g, turn + 4, 0);
    assert!(!g.types_of(v).creature);
    disenchant(&mut g, v);
    assert_eq!(g.obj(v).zone, Zone::Exile);
    // A permanent without the counter goes to the graveyard as ever.
    let ring = put(&mut g, 0, "Sol Ring");
    disenchant(&mut g, ring);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    ok(&g);
}

#[test]
fn wolfbat_comes_back_on_its_owners_second_draw() {
    for yes in [true, false] {
        let mut g = four(5); // seat 0 drew for the turn
        let bat = graveyard(&mut g, 0, "Wolfbat");
        let theirs = graveyard(&mut g, 1, "Wolfbat");
        let d = hand(&mut g, 0, "Divination");
        cast_with(
            &mut g,
            d,
            |g: &Game| if yes { yes_or_first(g) } else { no_or_first(g) },
        );
        let zone = if yes { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!((g.obj(bat).zone, g.obj(bat).finality), (zone, yes));
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
        ok(&g);
    }
}

#[test]
fn grim_reaper_returns_a_creature_attacking_whom_you_choose() {
    let mut g = four(5);
    let r = put(&mut g, 0, "Grim Reaper, Lethal Legionnaire");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    graveyard(&mut g, 2, "Serra Angel");
    let mut answer = yes_and(t(bears));
    attack(&mut g, &[(r, 2)], |g: &Game| {
        if can(g, Action::ChoosePlayer(3)) {
            Action::ChoosePlayer(3)
        } else {
            answer(g)
        }
    });
    assert_eq!(life(&g), vec![40, 40, 37, 38]);
    assert!(g.obj(bears).tapped && g.obj(bears).finality);
    ok(&g);

    let mut g = four(5);
    let r = put(&mut g, 0, "Grim Reaper, Lethal Legionnaire");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    attack(&mut g, &[(r, 2)], no_or_first);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "not paid");
}

#[test]
fn grim_reapers_creature_may_attack_a_planeswalker() {
    for n in [2, 4] {
        for at_walker in [true, false] {
            let mut g = if n == 4 { four(5) } else { game2() };
            let r = put(&mut g, 0, "Grim Reaper, Lethal Legionnaire");
            let bears = graveyard(&mut g, 0, "Grizzly Bears");
            let jace = put(&mut g, n - 1, "Jace, the Mind Sculptor");
            g.objects[jace.0 as usize].loyalty = 3;
            put(&mut g, 0, "Jace, the Mind Sculptor"); // never yours
            let mut want = life(&g);
            want[1] -= 3;
            want[n - 1] -= if at_walker { 0 } else { 2 };
            let mut answer = yes_and(t(bears));
            let mut asked = 0;
            attack(&mut g, &[(r, 1)], |g: &Game| match &g.decision {
                Some(Decision::W4cGyreturnAttacks { attacker }) => {
                    asked += 1;
                    assert_eq!((g.pending, *attacker), (Pending::Decide(0), bears));
                    let mut all: Vec<Action> = (1..n).map(Action::ChoosePlayer).collect();
                    all.push(Action::Pick(jace));
                    assert_eq!(g.legal_actions(), all);
                    if at_walker {
                        Action::Pick(jace)
                    } else {
                        Action::ChoosePlayer(n - 1)
                    }
                }
                _ => answer(g),
            });
            assert_eq!((asked, life(&g)), (1, want), "{n} seats");
            assert_eq!(g.obj(jace).loyalty, if at_walker { 1 } else { 3 });
            ok(&g);
        }
    }
}

#[test]
fn olivias_creature_may_attack_a_planeswalker_too() {
    let mut g = four(5);
    let o = put(&mut g, 0, "Olivia, Crimson Bride");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let jace = put(&mut g, 2, "Jace, the Mind Sculptor");
    g.objects[jace.0 as usize].loyalty = 5;
    let before = life(&g);
    let mut answer = yes_and(t(angel));
    attack(&mut g, &[(o, 1)], |g: &Game| {
        if can(g, Action::Pick(jace)) {
            Action::Pick(jace)
        } else {
            answer(g)
        }
    });
    assert_eq!(g.obj(jace).loyalty, 1);
    assert_eq!(life(&g)[2..], before[2..]);
    assert!(life(&g)[1] < before[1]);
    ok(&g);
}

#[test]
fn the_game_goes_on_when_the_player_choosing_the_attack_concedes() {
    let mut g = four(5);
    let r = put(&mut g, 0, "Grim Reaper, Lethal Legionnaire");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    put(&mut g, 3, "Jace, the Mind Sculptor");
    declare(&mut g, &[(r, 2)]);
    let mut answer = yes_and(t(bears));
    while !matches!(g.decision, Some(Decision::W4cGyreturnAttacks { .. })) {
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            _ => answer(&g),
        };
        act(&mut g, a);
    }
    g.concede(0);
    let at = g.turn;
    turn_of(&mut g, at + 1, 1);
    assert_eq!(life(&g)[1..], [40, 40, 40]);
    ok(&g);
}

// ---------------------------------------------------------------- cards that were here before

#[test]
fn existing_cards_keep_working_beside_this_lanes() {
    // Coastal Piracy triggers once for each creature, whatever this lane's triggers do.
    let mut g = four(0);
    put(&mut g, 0, "Coastal Piracy");
    let primo = put(&mut g, 0, "Primo, the Unbounded");
    g.objects[primo.0 as usize].counters = 1;
    let bears = put(&mut g, 0, "Grizzly Bears");
    let cards = hand_len(&g, 0);
    attack(&mut g, &[(primo, 1), (bears, 2)], yes_or_first);
    assert_eq!(hand_len(&g, 0), cards + 2);

    // Animate Dead's creature is itself, with no finality counter.
    let mut g = game2();
    put(&mut g, 0, "Excava, the Risen Past");
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Animate Dead");
    cast_with(&mut g, a, pick(t(bears)));
    assert_eq!(pt(&g, bears), (1, 2));
    assert!(!g.obj(bears).finality && !g.has_subtype(bears, "Spirit"));
    kill(&mut g, bears);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    ok(&g);
}

// ---------------------------------------------------------------- parked
//
// Eiganjo Dynastorian: waits for lane bugs8 (core-w4-bugs8, game/w4c_bugs8.rs), whose
//   `Game::w4c_bugs8_returns` lets you choose what each returning Aura enchants (CR 303.4f). It is
//   called by `LpPbEffect::ReturnAllEnchantmentCardsFromGraveyard` there, so once that is merged the
//   script in src/scripts/w4_c_gyreturn.rs and this test only need uncommenting (no core change).
//
// #[test]
// fn eiganjo_dynastorian_returns_auras_attached_to_what_you_choose() {
//     let mut g = four(5);
//     let e = put(&mut g, 0, "Eiganjo Dynastorian");
//     let bears = put(&mut g, 0, "Grizzly Bears");
//     let theirs = put(&mut g, 2, "Serra Angel");
//     let anthem = graveyard(&mut g, 0, "Impact Tremors");
//     let rancor = graveyard(&mut g, 0, "Rancor");
//     let curse = graveyard(&mut g, 0, "Curse of Opulence");
//     let ring = graveyard(&mut g, 0, "Sol Ring");
//     let other = graveyard(&mut g, 1, "Rancor");
//     attack(&mut g, &[(e, 1)], first);
//     assert!(!g.is_prepared(e), "one attacker");
//     let turn = g.turn;
//     turn_of(&mut g, turn + 4, 0);
//     attack(&mut g, &[(e, 1), (bears, 2)], first);
//     assert!(g.is_prepared(e));
//     act(&mut g, Action::CastOmen(e));
//     let mut asked = Vec::new();
//     run(&mut g, |g: &Game| match &g.decision {
//         Some(Decision::AuraEntersAttachedTo { aura, .. }) => {
//             assert_eq!(g.pending, Pending::Decide(0));
//             asked.push(*aura);
//             if *aura == rancor {
//                 assert_eq!(sorted(picks(g)), sorted(vec![e, bears, theirs]));
//                 Action::Pick(theirs)
//             } else {
//                 assert!((0..4).all(|q| can(g, Action::ChoosePlayer(q))));
//                 Action::ChoosePlayer(3)
//             }
//         }
//         d => panic!("{d:?}"),
//     });
//     assert_eq!(sorted(asked), sorted(vec![rancor, curse]));
//     assert_eq!(g.obj(anthem).zone, Zone::Battlefield);
//     assert_eq!(g.obj(rancor).attached_to, Some((theirs, g.obj(theirs).zcc)));
//     assert_eq!((g.obj(rancor).controller, g.obj(curse).enchanted_player), (0, Some(3)));
//     assert_eq!(g.obj(ring).zone, Zone::Graveyard, "not an enchantment");
//     assert_eq!(g.obj(other).zone, Zone::Graveyard, "not yours");
//     ok(&g);
// }
